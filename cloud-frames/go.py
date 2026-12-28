#!/usr/bin/env python3
"""go.py <results folder>: the whole visit. One g4dn.xlarge is launched, given deliver/, watched, its results are fetched, and
it is terminated with a proof that nothing is left; whatever fails, the teardown runs. It spends money: about 0.94 USD, at most 2.30 (launch.md).

Everything it does to AWS is scripts/aws/harness.py's own functions: the key made for this one visit (given through
user-data, never registered with EC2), the security group open to the operator's address alone, the tags Project=overmatch and
Purpose=harness, shutdown behaviour `terminate`, the teardown and the region-wide proof. No IAM call is made.

If this program or its computer dies, the machine still powers itself off, and so ends, CAP_MIN after its boot; then
`python3 scripts/aws/harness.py teardown` removes the empty security group and proves the region clean.

A second word, `software`, is the rehearsal's (hosted/fake-cloud, hosted/rehearse.yml).
"""
import hashlib, shlex, sys, tarfile, time
from pathlib import Path

CLOUD_FRAMES = Path(__file__).resolve().parent
ROOT = next(p for p in CLOUD_FRAMES.parents if (p / "scripts/aws/harness.py").is_file())
sys.path.insert(0, str(ROOT / "scripts/aws"))
import harness as H  # noqa: E402

KIND = "g4dn.xlarge"
CAP_MIN = 180  # machine.sh holds the same number and arms it again at every boot
DISK_GB = 40
G_ALLOWANCE = "L-DB2E81BA"  # Running On-Demand G and VT instances, in vCPUs (EC2's quota page)
PACKED = "/opt/cloud-frames/results.tar.gz"


def allowance() -> int:
    try:
        return int(H.aws("service-quotas", "get-service-quota", "--service-code", "ec2", "--quota-code", G_ALLOWANCE)["Quota"]["Value"])
    except H.AwsError as error:
        H.say(f"the allowance for G machines could not be read ({error.code}); the launch itself will tell")
        return 4


def parcel(state: Path) -> Path:
    """deliver/ with this folder's machine.sh and read.py and what steps of their own bring (beside/), as one archive; refused
    when a client is not what its checksum says."""
    deliver, path = CLOUD_FRAMES / "deliver", state / "deliver.tar"
    clients = sorted(deliver.glob("client-*.tar.gz"))
    for client in clients:
        if hashlib.sha256(client.read_bytes()).hexdigest() != Path(f"{client}.sha256").read_text().split()[0]:
            raise H.Refused(f"{client.name} is not what its checksum says")
    with tarfile.open(path, "w") as tar:
        for file in (CLOUD_FRAMES / "machine.sh", CLOUD_FRAMES / "read.py", *sorted((CLOUD_FRAMES / "beside").glob("effects.*")), *clients, *(Path(f"{c}.sha256") for c in clients)):
            tar.add(file, arcname=file.name)
    H.say(f"to deliver: {path.stat().st_size / 1e6:.0f} MB, clients {', '.join(c.name[7:-7] for c in clients) or 'none'}")
    return path


def fetch(machine: H.Machine, out: Path) -> None:
    """The results so far. The machine replaces the archive whole, so a copy is never torn."""
    machine.copy(f":{PACKED}", str(out / "results.tar.gz"))
    with tarfile.open(out / "results.tar.gz") as tar:
        tar.extractall(out, filter="data")


def visit(place: H.Cloud, mode: str, run_id: str, state: Path, out: Path) -> None:
    archive = parcel(state)
    key = H.make_key(state)
    group = H.create_group("frames", run_id, place.vpc)
    access = H.SshAccess([group])
    access.follow()
    boot = H.BUILDER_BOOT.format(cap_min=CAP_MIN, key=shlex.quote(key))
    machine, = H.launch([H.Order("frames", KIND, group, boot, {"VolumeSize": DISK_GB})], place, access, run_id, state)
    H.wait_ssh(machine)
    H.say(f"SSH after {time.time() - machine.launched_at:.0f} s")
    machine.copy(str(archive), ":deliver.tar")
    done = machine.shell(f"mkdir -p in && tar -xf deliver.tar -C in && sudo -n bash in/machine.sh install {mode}")
    if done.returncode != 0:
        raise H.Refused(f"machine.sh did not start: {(done.stderr or done.stdout).strip()[-300:]}")
    H.say(f"delivered and started after {time.time() - machine.launched_at:.0f} s; from here on it needs nobody")
    said, fetched = "", 0.0
    while time.time() < machine.launched_at + CAP_MIN * 60:
        time.sleep(30)  # a look takes a little processor time from the game
        try:
            now = machine.shell("cat /opt/cloud-frames/state", 40).stdout.strip()
        except H.Refused:
            continue  # rebooting, or the line to it is down: the machine goes on by itself
        if not now or now == said:
            continue
        said = now
        H.say(f"{(time.time() - machine.launched_at) / 60:5.1f} min  {now}")
        _, step, how, *_ = now.split(" ") + [""]
        if step == "finish":
            fetch(machine, out)
            H.say(f"results in {out}")
            print((out / "results/summary.txt").read_text())
            if how != "done":
                raise H.Refused(f"the visit ended with {now}")
            return
        if how == "running" and time.time() - fetched > 120 and machine.shell(f"test -f {PACKED}").returncode == 0:
            fetch(machine, out)  # what is measured already is safe here, whatever happens next
            fetched = time.time()
    raise H.Refused(f"not finished {CAP_MIN} min after the launch; the results fetched so far are in {out}")


def main() -> int:
    if not 2 <= len(sys.argv) <= 3:
        sys.exit(__doc__)
    out, mode = Path(sys.argv[1]).resolve(), (sys.argv[2:] or ["card"])[0]
    try:
        H.writable(out)
        H.aws("sts", "get-caller-identity")
        # `cloud` holds a run against the standard families' quota; G machines have their own.
        H.STANDARD_FAMILIES, H.QUOTA_VCPUS = frozenset("g"), allowance()
        place = H.cloud([KIND])
    except H.Refused as error:
        H.say(f"REFUSED, nothing was launched: {error}")
        return 2
    return H.with_teardown(lambda run_id, state: visit(place, mode, run_id, state, out),
                           f"frame timings on one {KIND}, cap {CAP_MIN} min")


sys.exit(main())
