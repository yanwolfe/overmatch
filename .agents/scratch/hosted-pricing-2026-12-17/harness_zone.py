"""scripts/aws/harness.py with its zone moved from the first that offers the types to the
HARNESS_ZONE_INDEX-th, for a capacity shortfall in the first, and its transport made to outlive
this machine's egress address changing (ipwatch.py reopens SSH to the new one): a failed
copy or download is retried, an SSH call that could not connect is retried, and an archive one
arm already sent is copied on the machine. Operator-only; never committed."""
import os
import shlex
import sys
import time
from dataclasses import replace
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "scripts" / "aws"))
import harness  # noqa: E402

INDEX = int(os.environ["HARNESS_ZONE_INDEX"])
first = harness.cloud


def cloud(kinds):
    chosen = first(kinds)
    subnets = harness.aws("ec2", "describe-subnets", "--filters", f"Name=vpc-id,Values={chosen.vpc}",
                          "Name=default-for-az,Values=true")["Subnets"]
    offers = harness.aws("ec2", "describe-instance-type-offerings", "--location-type", "availability-zone",
                         "--filters", f"Name=instance-type,Values={','.join(sorted(set(kinds)))}")["InstanceTypeOfferings"]
    zones = {zone for zone in {o["Location"] for o in offers}
             if {o["InstanceType"] for o in offers if o["Location"] == zone} == set(kinds)}
    usable = sorted((sn["AvailabilityZone"], sn["SubnetId"]) for sn in subnets if sn["AvailabilityZone"] in zones)
    zone, subnet = usable[INDEX]
    harness.say(f"zone override: zone {INDEX + 1} of the {len(usable)} that offer the types")
    return replace(chosen, zone=zone, subnet=subnet)


harness.cloud = cloud

CONNECT = ("Operation timed out", "Connection timed out", "Connection refused", "No route to host",
           "Network is unreachable", "kex_exchange_identification", "Connection closed by")
TRIES, PAUSE_S = 8, 20


def connect_retried(call):
    def wrapped(self, *args, **kwargs):
        for attempt in range(1, TRIES + 1):
            done = call(self, *args, **kwargs)
            if done.returncode == 255 and any(text in done.stderr for text in CONNECT) and attempt < TRIES:
                harness.say(f"{self.role}: SSH could not connect, retry {attempt} in {PAUSE_S} s")
                time.sleep(PAUSE_S)
                continue
            return done
    return wrapped


def refused_retried(call, retry_on):
    def wrapped(self, *args, **kwargs):
        for attempt in range(1, TRIES + 1):
            try:
                return call(self, *args, **kwargs)
            except harness.Refused as error:
                if attempt == TRIES or not retry_on(str(error)):
                    raise
                harness.say(f"{self.role}: transfer failed ({str(error)[-90:]}), retry {attempt} in {PAUSE_S} s")
                time.sleep(PAUSE_S)
    return wrapped


harness.Machine.shell = connect_retried(harness.Machine.shell)
harness.Machine.run = connect_retried(harness.Machine.run)
harness.Machine.copy = refused_retried(harness.Machine.copy, lambda error: "copy" in error)
harness.Machine.drive_gz = refused_retried(harness.Machine.drive_gz,
                                           lambda error: "ended 255" in error or "cut short" in error)
sent: dict[tuple[str, str], str] = {}


def upload(machines, uploads, name):
    for machine in machines:
        key = (machine.role, str(Path(uploads[machine.role]).resolve()))
        if key in sent:
            done = machine.shell(f"cp {shlex.quote(sent[key])} {shlex.quote(name)}")
            if done.returncode:
                raise harness.Refused(f"{machine.role} machine: copying {sent[key]} to {name} failed")
            harness.say(f"{machine.role}: {name} copied from {sent[key]} on the machine")
            continue
        started = time.time()
        machine.copy(str(uploads[machine.role]), f":{name}")
        sent[key] = name
        harness.say(f"{machine.role}: {name} uploaded in {time.time() - started:.0f} s")


harness.upload = upload
sys.exit(harness.main())
