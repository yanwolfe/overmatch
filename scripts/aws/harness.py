#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# dependencies = []
# ///
"""One measured Overmatch dedicated server on AWS EC2 in Singapore, loaded by a bot battle and real
headless clients from a second machine; one cost table and two timing tables; teardown with proof.

    scripts/aws/harness.py run --tag v0.7.0-alpha.19 --server-type c7a.large \\
        --client-type c7a.large --bots 26 --clients 4 --window-s 60 --out DIR
    scripts/aws/harness.py build --builder-type c7a.xlarge --out tmp/hosted-price/build
    scripts/aws/harness.py drive --archives tmp/hosted-price/build --server-type c7a.large \\
        --client-type c7a.large --workload scripts/aws/drive/house-and-hall.json --out DIR
    scripts/aws/harness.py build --builder-type c7a.xlarge --out tmp/profile/build --profiled
    scripts/aws/harness.py drive --perf --archives tmp/profile/build ... --out DIR
    scripts/aws/harness.py session --server-type c7a.large --client-type c7a.large --arm before=DIR \\
        --arm after=DIR --workload scripts/aws/drive/house-and-hall.json --rounds 2 --out DIR
    scripts/aws/harness.py teardown

BUILD makes the two archives of this checkout's commit that no release holds: one machine, no
server, builds the dedicated server and the client by the release's own recipe
(`.github/actions/build-server`, `release.yml` build-client) from the tracked files this operator
uploads, and the operator fetches the archives and their checksums. It refuses a checkout with
uncommitted changes, so the archives are a commit's. `--profiled` builds the server for a sampling
profiler instead (`build-remote.sh` says how it differs from the release's); its user is `drive
--perf`.

DRIVE prices one drive workload (`scripts/aws/drive/`, read by `drive_price.py`, which owns what a
workload is and what is read from it) on a server with the hosted allocation to itself: the same
two machines as RUN, booted without an archive; the operator uploads each its BUILD archive and
`deliver` verifies and unpacks it, and `bring-map` puts the workload's own copy of the played map over
the build's (`drive_price.placed`). So a build that plays another map than this checkout's is refused
before anything is created (`plays_this_map`). The server runs the workload's levers and the harness
script of its `--trajectory` (`drive_price.trajectory`); every client starts at once on the second
machine, maintaining its input slot, so the
server's two CPUs carry the server, journald and the 1 Hz sampler and nothing of the clients.
From the last input slot the operator leaves the server alone for the observation, then reads
its journal once. The report adds what only the machine can say: each CPU's busy share and the
steal over the observation, and journald's CPU, which the tick recorder's row per tick costs
beside the server. `--perf`, on a `--profiled` build, also records a sampling profile of every CPU
of the server machine with Linux perf from before the clients start to the observation's end, and
keeps its samples as text (`drive-machine.sh` owns the recording); its user is the tick-cost
profile, `.agents/scratch/hosted-profile-2026-11-29.md`.

SESSION prices builds against each other: every `--arm` (a name and a BUILD's folder) drives every
trajectory of every `--workload` (`drive_price.trajectories` names each), `--rounds` times, one
drive after another on one pair of machines, so the arms of a round share a host and whatever that
host's neighbours do. The order of the arms turns by one each
workload and each round, so no arm always runs first. Each drive is DRIVE's, on a fresh server
process and fresh clients, and lands in `OUT/<workload>/<arm>-<n>/` with its tick rows and each
second's constructions and loose-piece records (`ticks.json.gz`, `tick_record`): a workload whose
server drives its tanks (`server_drives`, src/net/harness.rs)
steps the same world in every arm that changes no result, so two drives are compared tick by tick.
A drive that fails is reported and the session goes on; teardown follows the last. Its user is the
hosted re-price, `.agents/scratch/hosted-reprice-2026-11-30.md`.

RUN, in order (progress on stderr, the tables on stdout):
  1. Preflight, creating nothing: the settings; the AWS sign-in; the release's two `.sha256` files by
     explicit tag (a bad tag stops here; pre-releases have no `latest`); at that tag, its timing
     tastes (`assets/net_timing.ron`; a release before the tick stamp stops here) and its battle mode
     (`assets/modes/battle.ron`), for the tanks its clients bring, a window no shorter than the view
     and uplink windows and windows that fit the first combat; Canonical's Ubuntu 26.04
     amd64 image from its public SSM parameter, checked to be the public AWS-listed image of that
     name (the release needs glibc 2.43, so Amazon Linux 2023 cannot run it); both machine types
     (x86_64, not burstable) and their vCPUs, beside every instance already running, against the
     region's quota; that no harness resource is left; the zones that offer both types; that the
     operator's public address can be read.
  2. Two security groups: server (UDP PORT from the client group only) and client, SSH into both
     as THE RESULTS CHANNEL says.
  3. Both machines, in the first zone with capacity for both (`launch`), booting `machine.sh` as user-data (its header lists the boot steps),
     rendered locally by Node through the backend's shared comment stripper, launched
     with shutdown behaviour `terminate` and powering themselves off at the run's cap. A machine
     that boots without a network is rebooted once (REACH_TIMEOUT_S).
  4. Cold start per machine: launch call to kernel start to each boot step to server listening.
  5. Clients, one at a time, each started once the one before holds its input slot: a client
     without one 20 s after launch exits (src/net/harness.rs, WATCHDOG_SLACK), and a cold client
     loading beside others is slower. The first client's connection opens combat.
  6. WINDOWS windows. The server prints one `server_stats` line per window (its
     OVERMATCH_SERVER_STATS_S is the window length), so each line's percentiles are the window's
     own. A window counts once it starts WARMUP_S after the last slot, ends inside the first combat,
     and has every client connected at its close. A 1 Hz sampler on each machine adds machine busy
     and steal, and each client's CPU and resident memory, read over the same window.
  7. The tables, then teardown (always, a failure included), then the proof, then the run's folder
     goes (STATE).

THE TIMING TABLES read the two measured records of net timing slice 0, which print without a lever
of their own: each client's view clock (src/net/view_clock.rs), inside its once-a-second
`client_jitter` line, and each server link's input-gap census (src/net/input_gap.rs), inside the
window's `server_stats` line. Each table's legend says what every column counts and over what span.
Each counted window's `server_stats` line and every `client_jitter` line is parsed once into what the
tables read; a field that is absent or of another kind is refused with its path, and a window its
client lines cover too little of is refused (COVERAGE).

THE RECIPE. "The same battle" is the same recipe, never the same outcome: release tag, bot count,
client count, client script (`machine.sh` CLIENT_SCRIPT) and both machine types. Contact solve order
follows entity allocation, which client join timing moves, so knockouts and rounds differ between
runs: read the spread over the windows, never one window.

TEARDOWN is by tag, in every zone. Every resource carries Project=overmatch, Purpose=harness and Run=<run id>. A run
terminates its own machines, deletes its own groups, then proves region-wide that nothing tagged
Purpose=harness is left: instances not terminated, volumes, network interfaces, security groups, key
pairs. `teardown` does the same for every harness resource; its user is an operator whose run was
interrupted, since a run refuses to start while any is left. A machine whose operator vanished still
powers off at its cap and is terminated.

THE RESULTS CHANNEL is SSH as `ubuntu` with a key generated locally per run, its public half in the
user-data: no EC2 key pair, IAM role or standing resource to create, tag and delete. SSH is open
only to the operator's current public address: every call to a machine reads it again first and moves
the rule if it changed (`SshAccess`), and a transfer whose connection is cut starts again.

OUT: every command but `teardown` requires `--out`, made and proved writable before anything is
paid for; what a caller keeps is written there and on stdout, all of it through `scrub`: the report
and its numbers, the journals (gzipped), a drive's tick rows and profile, and as they are a drive's two
map files and a build's archives. A
drive keeps its server journal as soon as it is read, a run its journals once its windows are
counted: a refusal after that (a drive with no whole observation, a client's missing records)
leaves them, and a run refused while counting its windows leaves none.

STATE: $TMPDIR/overmatch-aws-harness/<run id>/, directory 700, files 600, never in the repo: only
what the run needs to reach its machines (the key, known hosts, each machine's user-data, a build's
uploaded sources), the ids and the run's log. Once teardown has proved that no harness resource is
left, the folder goes, the key first, whether the work succeeded or failed. A folder whose teardown
did not prove clean stays and the run names it: its key and ids reach whatever may be left, and the
operator deletes it once `teardown`, which works by tag and reads no folder, proves clean.

AWS: only `aws --profile overmatch --region ap-southeast-1`, CLOUDFLARE_GLOBAL_KEY removed from its
environment. An expired sign-in stops the run before anything is created.

Exit status: 0 measured, nothing left; 1 a failure, its cause printed (after teardown once anything
exists); 2 a malformed setting; 3 harness resources may be left (run `teardown`).
"""

from __future__ import annotations

import argparse
import gzip
import hashlib
import io
import ipaddress
import json
import math
import os
import re
import secrets
import shlex
import shutil
import signal
import statistics
import subprocess
import sys
import tarfile
import time
import traceback
from dataclasses import dataclass, field
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(ROOT / "scripts" / "perf"))
from collapse import client_tank, dealt_tank, lineup  # noqa: E402
from online_cost import ANSI, MalformedRecord, fmt, jitter_object, stats_object  # noqa: E402

sys.path.insert(0, str(HERE))
import drive_price  # noqa: E402

PROFILE = "overmatch"
REGION = "ap-southeast-1"
RELEASES = "https://github.com/yanwolfe/overmatch/releases/download"
SOURCES = "https://raw.githubusercontent.com/vikng-dev/overmatch"
# The timing tastes' one owner (src/net/timing.rs `Timing::shipped`), compiled into the release.
NET_TIMING = "assets/net_timing.ron"
# The battle mode's one owner (src/battle_mode.rs), compiled into the release: its combat length.
BATTLE_MODE = "assets/modes/battle.ron"
TRIPLE = "x86_64-unknown-linux-gnu"
# The server's UDP port: src/net/server.rs PORT, fixed, no lever.
PORT = drive_price.ENDPOINT[1]
AMI_PARAMETER = "/aws/service/canonical/ubuntu/server/26.04/stable/current/amd64/hvm/ebs-gp3/ami-id"
AMI_NAME = re.compile(r"ubuntu/images/hvm-ssd-gp3/ubuntu-[a-z]+-26\.04-amd64-server-[0-9.]+")
# The account's Running On-Demand Standard (A, C, D, H, I, M, R, T, Z) instance quota here, vCPUs.
QUOTA_VCPUS = 5
STANDARD_FAMILIES = frozenset("acdhimrtz")
TAGS = {"Project": "overmatch", "Purpose": "harness"}
# Resolution: the fewest windows a spread is read from.
WINDOWS = 8
# Resolution: after the last client's slot, so its tank's spawn and the joins sit outside every window.
WARMUP_S = 30
# Resolution: launch to listening or ready, ten times the ~30 s this boot takes on c7a (MEASURED by
# this harness).
BOOT_TIMEOUT_S = 300
# Resolution: launch (or reboot) to the first SSH answer, six times the ~19 s it takes (MEASURED). Past
# it the machine booted without a network: the image's cloud-init (26.2) ran its local stage before the
# network card's driver was up ("The instance must have at least one eligible NIC" on the console), so
# it fetched neither the network setup nor the user-data. That is the race canonical/cloud-init issue
# 6697 reports, fixed upstream after 26.2; its recovery is a reboot, so such a machine is rebooted once.
# MEASURED with cloud-init 26.2: c7a.large lost the race in 1 boot of 11, c7a.medium in 4 of 4 (its
# reboot included), so no 1-vCPU c7a can serve here.
REACH_TIMEOUT_S = 120
# Resolution: start to input slot, per client; a client exits at 20 s without one, so this only
# bounds a client that is still starting.
SLOT_TIMEOUT_S = 60
# Resolution: the cap's allowance after the last window, for collection and teardown.
COLLECT_S = 300
# Resolution: an archive's upload to its machine, every start of it; the client's is about 150 MB.
UPLOAD_TIMEOUT_S = 1800
# Resolution: starts of one transfer whose connection keeps being cut. UPLOAD_TIMEOUT_S bounds slow
# ones; this ends the quick failures of a machine that is gone.
TRANSFER_STARTS = 5
# Resolution: how long the operator's address is asked for: the change of network that moves it also
# leaves the operator offline for a while.
ADDRESS_TIMEOUT_S = 120
# Resolution: after the last input slot, the recorder's admission and the journal's last lines.
DRIVE_SLACK_S = 20
# Resolution: a build's cap. Cold, the release profile's two binaries took about an hour on four
# vCPUs (thin LTO in one codegen unit is one thread's work for most of it).
BUILD_TIMEOUT_S = 150 * 60
# Resolution: the builder's disk, GiB: the image's 8 do not hold a toolchain, two release builds
# and their archives.
BUILDER_DISK_GB = 40
# Resolution: a load client outlives the runner's observation and exits within a day if abandoned.
CLIENT_SECONDS = 24 * 60 * 60
# Resolution: perf samples per second and CPU: a prime, so the sampling never locks to the simulation
# tick or the 1 Hz samplers; about 30,000 samples per CPU in a minute.
PERF_HZ = 499
# Resolution: perf's packages from the distribution's mirror.
PERF_INSTALL_TIMEOUT_S = 600
# Resolution: round trips for the clock offset; the shortest bounds the error.
ECHOES = 8
# Resolution: a sampled interval must span this share of its window to stand for it.
COVERAGE = 0.8

SIGN_IN = re.compile(
    r"token has expired|sso session .*expired|error loading sso token|refresh failed|"
    r"security token included in the request is expired|unable to locate credentials",
    re.IGNORECASE,
)
# The service's code in the AWS CLI's message; the CLI may print more lines after that one.
AWS_CODE = re.compile(r"An error occurred \(([\w.]+)\)")
# EC2's code for a zone without room for a machine type; an account's quota has other codes.
NO_CAPACITY = "InsufficientInstanceCapacity"
SCRUB = (
    (re.compile(r"arn:aws[\w-]*:[^\s\"',)]*"), "<arn>"),
    (re.compile(r"\b(?:i|sg|sgr|vol|eni|ami|subnet|vpc|r|key|snap|igw|rtb|acl|eipalloc)-[0-9a-f]{8,17}\b"), "<id>"),
    (re.compile(r"\b(?:ip|ec2)-\d{1,3}-\d{1,3}-\d{1,3}-\d{1,3}\b"), "<host>"),
    (re.compile(r"(?<![\d.])(?:\d{1,3}\.){3}\d{1,3}(?![\d.])"), "<ip>"),
    (re.compile(r"(?<![\w:])[0-9a-fA-F]{1,4}(?::[0-9a-fA-F]{0,4}){4,7}(?![\w:])"), "<ip>"),
    (re.compile(r"(?<!\d)\d{12}(?!\d)"), "<account>"),
    (re.compile(rf"\b{REGION}[a-z]\b"), "<zone>"),
)
JOURNAL_LINE = re.compile(r"^\[\s*(\d+\.\d+)\]\s")
BATTLE = re.compile(r"server: Battle (\d+) (\w+)")
SETTINGS_MARK = "# @settings\n"


class Refused(Exception):
    """One failure with one cause the operator reads: an AWS error, a bad tag, a checksum mismatch,
    an expired sign-in, or a machine or the release not doing its part."""


class AwsError(Refused):
    """A refused AWS call; `code` is the service's, empty where the CLI printed none."""

    def __init__(self, message: str, code: str):
        super().__init__(message)
        self.code = code


class NoCapacity(Refused):
    """The zone asked has no room for one machine type; another zone may."""

    def __init__(self, kind: str):
        super().__init__(f"no capacity for {kind} in the zone asked")


class Interrupted(Exception):
    """A signal ends the whole session and reaches teardown."""


def make_key(state: Path) -> str:
    subprocess.run(["ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-C", "overmatch-harness",
                    "-f", str(state / "key")], check=True, capture_output=True)
    (state / "key.pub").chmod(0o600)
    write_private(state / "known_hosts", "")
    return (state / "key.pub").read_text().strip()


def build_record(folder: Path) -> dict:
    try:
        record = json.loads((folder / "build.json").read_text())
        record["commit"], record["server"]
        return record
    except (OSError, ValueError, KeyError, TypeError) as error:
        raise Refused(f"{folder} holds no build.json of a `harness.py build`: {error}") from error


def rounded(value, digits: int):
    return json.loads(json.dumps(value), parse_float=lambda number: round(float(number), digits))


def scrub(text: str) -> str:
    for pattern, mask in SCRUB:
        text = pattern.sub(mask, text)
    return text


# The running run's log file, beside stderr; empty outside a run.
LOG: list[Path] = []


def say(message: str) -> None:
    """One progress line on stderr and in the run's log. A log write that fails (a full disk) is
    reported on stderr and ends the log, so logging never stops a teardown."""
    line = scrub(message)
    print(line, file=sys.stderr, flush=True)
    for path in list(LOG):
        try:
            with path.open("a") as log:
                log.write(line + "\n")
        except OSError as error:
            LOG.remove(path)
            print(f"run log not written from here on: {error.strerror or error}", file=sys.stderr, flush=True)


def write_private(path: Path, text: str) -> None:
    fd = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    with os.fdopen(fd, "w") as out:
        out.write(text)


def aws(*args: str) -> dict:
    env = {key: value for key, value in os.environ.items() if key != "CLOUDFLARE_GLOBAL_KEY"}
    env["AWS_PAGER"] = ""
    argv = ["aws", "--profile", PROFILE, "--region", REGION, "--output", "json", *args]
    try:
        run = subprocess.run(argv, env=env, capture_output=True, text=True, timeout=180)
    except OSError as error:
        raise Refused(f"{' '.join(argv)}: {error}; install the AWS CLI and make `aws` executable on PATH") from error
    except subprocess.TimeoutExpired as error:
        raise Refused(f"aws {' '.join(args[:2])}: no answer in 180 s") from error
    if run.returncode != 0:
        lines = run.stderr.strip().splitlines()
        detail = next(filter(AWS_CODE.search, lines), lines[-1] if lines else f"exit {run.returncode}")
        if SIGN_IN.search(run.stderr):
            raise Refused(f"the AWS sign-in is missing or expired ({detail}); run "
                          f"`aws sso login --profile {PROFILE}` and run again")
        code = AWS_CODE.search(run.stderr)
        raise AwsError(f"aws {' '.join(args[:2])}: {detail}", code.group(1) if code else "")
    return json.loads(run.stdout) if run.stdout.strip() else {}


def fetch(url: str, what: str) -> str:
    run = subprocess.run(["curl", "-fsSL", "--max-time", "60", url], capture_output=True, text=True)
    if run.returncode != 0:
        raise Refused(f"cannot fetch {what} ({run.stderr.strip() or f'curl exit {run.returncode}'})")
    return run.stdout


def tag_list(run_id: str, role: str) -> list[dict[str, str]]:
    values = TAGS | {"Run": run_id, "Role": role, "Name": f"harness-{role}-{run_id}"}
    return [{"Key": key, "Value": value} for key, value in values.items()]


def tag_specs(run_id: str, role: str, *resource_types: str) -> str:
    return json.dumps([{"ResourceType": kind, "Tags": tag_list(run_id, role)} for kind in resource_types])


def harness_filters(run_id: str | None) -> list[str]:
    filters = [f"Name=tag:{key},Values={value}" for key, value in TAGS.items()]
    return filters + ([f"Name=tag:Run,Values={run_id}"] if run_id else [])


def live_instances(*filters: str) -> list[dict]:
    states = "Name=instance-state-name,Values=pending,running,stopping,stopped,shutting-down"
    reservations = aws("ec2", "describe-instances", "--filters", states, *filters)["Reservations"]
    return [instance for reservation in reservations for instance in reservation["Instances"]]


# ------------------------------------------------------------------------------------- settings


@dataclass(frozen=True)
class Settings:
    tag: str
    server_type: str
    client_type: str
    bots: int
    clients: int
    window_s: int
    # A drive run: the workload (`drive_price.load`) and the folder of BUILD's archives.
    workload: dict | None = None
    archives: Path | None = None
    perf: bool = False  # a drive run that records a sampling profile of the server machine
    session_s: int = 0  # a session: everything its drives can take, s


def release_tag(value: str) -> str:
    if not re.fullmatch(r"v\d+\.\d+\.\d+(?:-[0-9A-Za-z.]+)?", value):
        raise argparse.ArgumentTypeError(f"'{value}' is not a release tag like v0.7.0-alpha.18")
    return value


def machine_type(value: str) -> str:
    if not re.fullmatch(r"[a-z][a-z0-9-]*\.[a-z0-9]+", value):
        raise argparse.ArgumentTypeError(f"'{value}' is not an EC2 instance type")
    if value[0] not in STANDARD_FAMILIES:
        raise argparse.ArgumentTypeError(f"'{value}' is outside the standard families the quota covers")
    return value


def count(least: int):
    def parse(value: str) -> int:
        if not value.isdigit() or int(value) < least:
            raise argparse.ArgumentTypeError(f"wants an integer of at least {least}, got '{value}'")
        return int(value)
    return parse


def combat_s(text: str, where: str) -> float:
    """The first combat's length, `combat_s: <seconds>` in the battle mode's data."""
    found = re.search(r"\bcombat_s:\s*(\d+(?:\.\d+)?)", text)
    if not found:
        raise Refused(f"{where} has no combat_s")
    return float(found.group(1))


def cap_min(s: Settings) -> int:
    """Minutes from boot to the machine's own power-off: everything the run can take, in order."""
    if s.session_s:
        span = BOOT_TIMEOUT_S + s.session_s + COLLECT_S
    elif s.workload:
        span = (BOOT_TIMEOUT_S + 2 * UPLOAD_TIMEOUT_S + SLOT_TIMEOUT_S + s.workload["observe_s"] + DRIVE_SLACK_S
                + COLLECT_S)
    else:
        span = BOOT_TIMEOUT_S + s.clients * SLOT_TIMEOUT_S + WARMUP_S + (WINDOWS + 2) * s.window_s + COLLECT_S
    return math.ceil(span / 60)


@dataclass(frozen=True)
class NetTiming:
    """The release's timing tastes, as its `Timing` reads them: seconds."""
    view_window_s: float
    uplink_window_s: float
    stale_floor_s: float
    stale_ceil_s: float


def net_timing(text: str, where: str) -> NetTiming:
    """Each field's number from `<field>: (<number>, <label>)`; the release itself refuses to start on
    a nonpositive or reversed one."""
    values = {}
    for name in NetTiming.__dataclass_fields__:
        found = re.search(rf"\b{name}:\s*\(\s*(\d+(?:\.\d+)?(?:[eE][+-]?\d+)?)\s*,", text)
        if not found:
            raise Refused(f"{where} has no {name}")
        values[name] = float(found.group(1))
    return NetTiming(**values)


# ------------------------------------------------------------------------------------ preflight


@dataclass(frozen=True)
class Plan:
    cloud: Cloud
    archives: dict[str, tuple[str, str]]  # role: (url, checksum line); no url: the operator uploads it
    timing: NetTiming | None  # a drive run reads no timing table
    combat_s: float
    script: str
    uploads: dict[str, Path] | None = None  # role: the local archive a drive run delivers
    tanks: list[str] | None = None  # what each client of a measured release brings


@dataclass(frozen=True)
class Cloud:
    """Where a run's machines go, checked before anything is created."""
    image: str
    root_device: str
    vpc: str
    subnets: tuple[str, ...]  # one in each zone that offers every type, in the order they are asked


def machine_script() -> str:
    try:
        return subprocess.run(["node", str(ROOT / "backend/scripts/strip-shell-comments.mjs")],
                              input=(HERE / "machine.sh").read_text(), text=True, capture_output=True, check=True).stdout
    except OSError as error:
        raise Refused(f"render machine.sh: {error}; install Node and check the script path") from error
    except subprocess.CalledProcessError as error:
        raise Refused("machine.sh embedding refused: fix unsupported shell syntax using the stripper tests") from error


def archive(tag: str, role: str) -> tuple[str, str]:
    """The role's archive URL and its `sha256sum` line, read from the release (release.yml names)."""
    name = f"overmatch-server-{tag}-{TRIPLE}.tar.gz" if role == "server" else f"overmatch-{tag}-{TRIPLE}.tar.gz"
    checksum = f"{name}.sha256" if role == "server" else f"overmatch-{tag}-{TRIPLE}.sha256"
    line = fetch(f"{RELEASES}/{tag}/{checksum}", f"{checksum} from release {tag}: is the tag published?").strip()
    found = re.fullmatch(r"([0-9a-f]{64}) [ *](\S+)", line)
    if not found or found.group(2) != name:
        raise Refused(f"release {tag}: {checksum} is not one sha256sum line for {name}")
    return f"{RELEASES}/{tag}/{name}", f"{found.group(1)}  {name}"


def tagged_source(tag: str, path: str, absent: str) -> tuple[str, str]:
    """A repository file at the release's own tag, and its name for messages; `absent` asks why the
    tag might lack it."""
    where = f"{path} at {tag}"
    return fetch(f"{SOURCES}/{tag}/{path}", f"{where}: {absent}"), where


def preflight(s: Settings) -> Plan:
    script = machine_script()
    aws("sts", "get-caller-identity")
    archives = {role: archive(s.tag, role) for role in ("server", "client")}
    timing = net_timing(*tagged_source(s.tag, NET_TIMING, "does the release carry the tick stamp and "
                                       "input-gap records?"))
    mode, where = tagged_source(s.tag, BATTLE_MODE, "does the tag carry the battle mode?")
    combat = combat_s(mode, where)
    try:
        tanks = [dealt_tank(mode, nth) for nth in range(s.clients)]
    except ValueError as error:
        raise Refused(f"{where}: {error}; measure a later release") from error
    longest = max(timing.view_window_s, timing.uplink_window_s)
    if s.window_s < longest:
        raise Refused(f"a {s.window_s} s window is shorter than the release's {longest:g} s timing windows "
                      f"({NET_TIMING} at {s.tag}): its timing histograms would reach before the window")
    if WARMUP_S + (WINDOWS + 1) * s.window_s > combat:
        raise Refused(f"{WINDOWS} windows of {s.window_s} s do not fit one {combat:.0f} s combat "
                      f"({BATTLE_MODE} at {s.tag})")
    place = cloud([s.server_type, s.client_type])
    return Plan(place, archives,
                timing, combat, script, tanks=tanks)


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as file:
        while block := file.read(1 << 20):
            digest.update(block)
    return digest.hexdigest()


def git(*args: str) -> str:
    done = subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True)
    if done.returncode != 0:
        raise Refused(f"git {args[0]}: {done.stderr.strip()[-200:]}")
    return done.stdout


# What a build compiles or packs: a difference here between the built commit and this checkout
# means the archives are another game's.
SHIPPED = ("src", "vendor", "assets", "Cargo.toml", "Cargo.lock", "build.rs", "rust-toolchain.toml")
ARCHIVES = {"server": "overmatch-server.tar.gz", "client": "overmatch-client.tar.gz"}


def preflight_drive(s: Settings) -> Plan:
    script = machine_script()
    aws("sts", "get-caller-identity")
    record = build_record(s.archives)
    built, server_build = record["commit"], record["server"]
    if s.perf and server_build != "profiled":
        raise Refused(f"the server in {s.archives} is a {server_build} build, without the symbols and frame "
                      "pointers a profile reads; run `scripts/aws/harness.py build --profiled`")
    diff = subprocess.run(["git", "diff", "--quiet", built, "HEAD", "--", *SHIPPED], cwd=ROOT,
                          capture_output=True, text=True)
    if diff.returncode == 1:
        raise Refused(f"the archives are of commit {built[:10]}, whose shipped sources differ from this "
                      "checkout's HEAD; build again")
    if diff.returncode != 0:
        raise Refused(f"cannot compare the archive's shipped sources: git diff exit {diff.returncode}: {diff.stderr.strip()}")
    plays_this_map(built, f"the archives' commit {built[:10]}")
    archives, uploads = build_archives(s.archives)
    combat = fits_combat(s.workload)
    place = cloud([s.server_type, s.client_type])
    return Plan(place, archives,
                None, combat, script, uploads)


def build_archives(folder: Path) -> tuple[dict[str, tuple[str, str]], dict[str, Path]]:
    """A BUILD folder's archives as a plan holds them: per role, no url with the checksum line, and
    the local file."""
    archives, uploads = {}, {}
    for role, name in ARCHIVES.items():
        uploads[role] = folder / name
        if not uploads[role].is_file():
            raise Refused(f"{uploads[role]} is missing; run `scripts/aws/harness.py build` first")
        archives[role] = ("", f"{sha256(uploads[role])}  {name}")
    return archives, uploads


def fits_combat(workload: dict) -> float:
    combat = combat_s((ROOT / BATTLE_MODE).read_text(), BATTLE_MODE)
    if workload["observe_s"] + DRIVE_SLACK_S > combat:
        raise Refused(f"a {workload['observe_s']} s observation does not fit one {combat:.0f} s combat")
    return combat


@dataclass(frozen=True)
class Arm:
    """One build a session drives: its name, the commit BUILD recorded, and its archives."""
    name: str
    commit: str
    archives: dict[str, tuple[str, str]]
    uploads: dict[str, Path]


def arm(text: str) -> Arm:
    name, _, folder = text.partition("=")
    if not re.fullmatch(r"[a-z0-9][a-z0-9-]*", name) or not folder:
        raise Refused(f"--arm wants NAME=FOLDER, the name in lower-case letters, digits and dashes; got '{text}'")
    record = build_record(Path(folder))
    commit, server_build = record["commit"], record["server"]
    if server_build != "release":
        raise Refused(f"the server in {folder} is a {server_build} build; a session prices release builds")
    return Arm(name, commit, *build_archives(Path(folder)))


@dataclass(frozen=True)
class Drive:
    """One drive of a session: its arm, its workload, and where its readings go."""
    arm: Arm
    workload: dict
    out: Path
    round: int


def session_drives(arms: list[Arm], workloads: list[tuple[str, dict]], rounds: int, out: Path) -> list[Drive]:
    """Every arm on every workload, `rounds` times; the arms' order turns by one each workload and
    each round. A drive takes the first number its arm has not used under `out`."""
    drives, taken = [], set()
    for turn in range(rounds):
        for index, (name, workload) in enumerate(workloads):
            for k in range(len(arms)):
                each = arms[(k + index + turn) % len(arms)]
                n = 1
                while (out / name / f"{each.name}-{n}").exists() or (name, each.name, n) in taken:
                    n += 1
                taken.add((name, each.name, n))
                drives.append(Drive(each, workload, out / name / f"{each.name}-{n}", turn + 1))
    return drives


def fields_the_clients(each: Arm, clients: int) -> None:
    """Refuse an arm whose build does not field a tank the session's client scripts name. They are this
    checkout's for every arm, and a client refuses such a script only on the machine rented for it."""
    where = f"arm {each.name}: {BATTLE_MODE} at {each.commit[:10]}"
    try:
        fielded = {f"{tank}/{year}" for tank, years in lineup(git("show", f"{each.commit}:{BATTLE_MODE}"))
                   for year in years}
    except ValueError as error:
        raise Refused(f"{where}: {error}; build the arm from a later commit") from error
    missing = sorted({client_tank(k) for k in range(clients)} - fielded)
    if missing:
        raise Refused(f"{where} does not field {', '.join(missing)}, which this checkout's scripts bring; "
                      "build the arm from a commit that does")


def plays_this_map(commit: str, where: str) -> None:
    """Refuse a build whose map is not this checkout's: a workload's houses stand in a copy of this
    checkout's, which takes the place of the build's own on the rented machines. How the sky looks
    (`view/`) may differ: no server reads it."""
    land = drive_price.ground.played()
    try:
        theirs = drive_price.ground.map_id(git("show", f"{commit}:src/map.rs"))
    except ValueError as error:
        raise Refused(f"{where}: {error}") from error
    if theirs != land.name:
        raise Refused(f"{where} plays the map {theirs}, and this checkout {land.name}; a workload's houses stand on this checkout's")
    folder = f"assets/maps/{land.name}"
    if changed := git("diff", "--name-only", commit, "--", folder, f":(exclude){folder}/view").split():
        raise Refused(f"{where} has another {land.name} than this checkout: {', '.join(changed)}")


def preflight_session(s: Settings, drives: list[Drive]) -> Plan:
    if s.session_s > CLIENT_SECONDS:
        raise Refused(f"session {s.session_s} s exceeds the client script cap {CLIENT_SECONDS} s")
    for drive in drives:
        fields_the_clients(drive.arm, drive.workload["clients"])
    for each in {drive.arm.name: drive.arm for drive in drives}.values():
        plays_this_map(each.commit, f"arm {each.name}")
    script = machine_script()
    aws("sts", "get-caller-identity")
    combat = min(fits_combat(drive.workload) for drive in drives)
    place = cloud([s.server_type, s.client_type])
    return Plan(place,
                drives[0].arm.archives, None, combat, script)


def cloud(kinds: list[str]) -> Cloud:
    """The image, the machine types against the quota, no harness resource left, the zones that
    offer every type, and that the operator's address can be read; creates nothing."""
    image_id = aws("ssm", "get-parameter", "--name", AMI_PARAMETER)["Parameter"]["Value"]
    images = aws("ec2", "describe-images", "--owners", "amazon", "--image-ids", image_id)["Images"]
    if len(images) != 1:
        raise Refused(f"{AMI_PARAMETER} names no public AWS-listed image")
    image = images[0]
    if not (AMI_NAME.fullmatch(image["Name"]) and image["Architecture"] == "x86_64"
            and image["State"] == "available" and image["Public"]):
        raise Refused(f"{AMI_PARAMETER} names {image['Name']} ({image['Architecture']}, {image['State']}), "
                      "not an available public Ubuntu 26.04 amd64 server image")

    types = aws("ec2", "describe-instance-types", "--instance-types", *sorted(set(kinds)))["InstanceTypes"]
    vcpus = {}
    for kind in types:
        name = kind["InstanceType"]
        if "x86_64" not in kind["ProcessorInfo"]["SupportedArchitectures"]:
            raise Refused(f"{name} is not x86_64; the release is {TRIPLE}")
        if kind["BurstablePerformanceSupported"]:
            raise Refused(f"{name} is burstable: it would measure its CPU credits, not the server")
        vcpus[name] = kind["VCpuInfo"]["DefaultVCpus"]
    live = [i for i in live_instances() if i["State"]["Name"] != "stopped" and i["InstanceType"][0] in STANDARD_FAMILIES]
    used = sum(i["CpuOptions"]["CoreCount"] * i["CpuOptions"]["ThreadsPerCore"] for i in live)
    wanted = sum(vcpus[kind] for kind in kinds)
    if used + wanted > QUOTA_VCPUS:
        raise Refused(f"the run needs {wanted} vCPUs beside {used} running, over the region's {QUOTA_VCPUS}")

    left = proof()
    if any(left[kind] for kind in HARNESS_KINDS):
        raise Refused(f"harness resources from an earlier run are left ({proof_line(left)}); "
                      "run `scripts/aws/harness.py teardown`")

    vpcs = aws("ec2", "describe-vpcs", "--filters", "Name=is-default,Values=true")["Vpcs"]
    if len(vpcs) != 1:
        raise Refused(f"{REGION} has {len(vpcs)} default VPCs, not one")
    vpc = vpcs[0]["VpcId"]
    subnets = aws("ec2", "describe-subnets", "--filters", f"Name=vpc-id,Values={vpc}",
                  "Name=default-for-az,Values=true")["Subnets"]
    offers = aws("ec2", "describe-instance-type-offerings", "--location-type", "availability-zone",
                 "--filters", f"Name=instance-type,Values={','.join(sorted(set(kinds)))}")["InstanceTypeOfferings"]
    zones = {zone for zone in {o["Location"] for o in offers}
             if {o["InstanceType"] for o in offers if o["Location"] == zone} == set(kinds)}
    usable = sorted((sn["AvailabilityZone"], sn["SubnetId"]) for sn in subnets if sn["AvailabilityZone"] in zones)
    if not usable:
        raise Refused(f"no zone in {REGION} offers {' and '.join(sorted(set(kinds)))}")
    operator_cidr()
    return Cloud(image["ImageId"], image["RootDeviceName"], vpc, tuple(subnet for _, subnet in usable))


# ------------------------------------------------------------------------------------- machines


# ssh's status for its own failure (no connection, no key yet); any other is the remote command's.
SSH_FAILED = 255


def operator_cidr() -> str:
    """The operator's public address now, asked for until ADDRESS_TIMEOUT_S."""
    deadline = time.time() + ADDRESS_TIMEOUT_S
    while True:
        try:
            address = fetch("https://checkip.amazonaws.com", "the operator's public address").strip()
            return f"{ipaddress.IPv4Address(address)}/32"
        except ValueError as error:
            raise Refused("the operator's public address is not one IPv4 address") from error
        except Refused:
            if time.time() > deadline:
                raise
            time.sleep(3)


def create_group(role: str, run_id: str, vpc: str) -> str:
    """A security group that lets nothing in."""
    return aws("ec2", "create-security-group", "--group-name", f"harness-{role}-{run_id}",
               "--description", f"Overmatch measurement harness, {role}", "--vpc-id", vpc,
               "--tag-specifications", tag_specs(run_id, role, "security-group"))["GroupId"]


def ingress(change: str, group: str, rule: dict) -> None:
    """`authorize` or `revoke` one inbound rule."""
    aws("ec2", f"{change}-security-group-ingress", "--group-id", group, "--ip-permissions", json.dumps([rule]))


@dataclass
class SshAccess:
    """SSH into a run's security groups: open to the operator's public address, and to no other."""
    groups: list[str]
    open_to: str | None = None  # what every group lets in, alone; None while that is not known
    asked: set[str] = field(default_factory=set)  # every address a group may still let in

    def follow(self) -> None:
        """Move every group to the operator's address of now. A move that failed part-way is done
        again whole by the next call: a rule already open or already closed is no error."""
        here = operator_cidr()
        if here == self.open_to:
            return
        if self.open_to:
            say("the operator's address changed: moving SSH to the new one")
        self.open_to = None
        self.asked.add(here)
        for group in self.groups:
            try:
                ingress("authorize", group, ssh_from(here))
            except AwsError as error:
                if error.code != "InvalidPermission.Duplicate":
                    raise
            for gone in self.asked - {here}:
                # In a default VPC, the only kind `cloud` admits, EC2 lets an absent rule be revoked.
                ingress("revoke", group, ssh_from(gone))
        self.open_to, self.asked = here, {here}


def ssh_from(cidr: str) -> dict:
    return {"IpProtocol": "tcp", "FromPort": 22, "ToPort": 22, "IpRanges": [{"CidrIp": cidr}]}


@dataclass
class Machine:
    role: str
    state_dir: Path
    instance_id: str
    launched_at: float  # operator clock, just before the launch call
    access: SshAccess
    public_ip: str = ""
    private_ip: str = ""
    boot_at: float = 0.0  # operator clock at the machine's kernel start
    boot_error: float = 0.0  # half the shortest offset round trip
    phases: dict[str, float] = field(default_factory=dict)
    rebooted: bool = False  # after a boot without a network (REACH_TIMEOUT_S)

    def reach(self) -> list[str]:
        """The ssh options of one remote call, once SSH is open to where the operator is now. Every
        call to a machine takes its options here, so none can skip that."""
        self.access.follow()
        return ["-i", str(self.state_dir / "key"), "-o", "IdentitiesOnly=yes", "-o", "BatchMode=yes",
                "-o", "StrictHostKeyChecking=accept-new", "-o", f"UserKnownHostsFile={self.state_dir / 'known_hosts'}",
                "-o", "ConnectTimeout=10", "-o", "ServerAliveInterval=15", "-o", "LogLevel=ERROR"]

    def argv(self) -> list[str]:
        return ["ssh", *self.reach(), f"ubuntu@{self.public_ip}", "sudo", "-n", "/usr/local/bin/om-harness"]

    def shell(self, command: str, timeout: int = 120) -> subprocess.CompletedProcess:
        """`command` as `ubuntu`, outside om-harness: the builder's channel."""
        try:
            return subprocess.run(["ssh", *self.reach(), f"ubuntu@{self.public_ip}", command],
                                  capture_output=True, text=True, timeout=timeout)
        except subprocess.TimeoutExpired as error:
            raise Refused(f"{self.role} machine: no answer over SSH in {timeout} s") from error

    def transfer(self, what: str, program: list[str], *rest: str) -> bytes:
        """The output of a `program` (ssh or scp) that moves a file's worth of data, started again
        whole when its connection is cut: only for a command that is harmless to repeat."""
        deadline = time.time() + UPLOAD_TIMEOUT_S
        for start in range(1, TRANSFER_STARTS + 1):
            try:
                done = subprocess.run([*program, *self.reach(), *rest], capture_output=True,
                                      timeout=max(1, deadline - time.time()))
            except subprocess.TimeoutExpired as error:
                raise Refused(f"{self.role} machine: {what} took over {UPLOAD_TIMEOUT_S} s") from error
            if done.returncode == 0:
                return done.stdout
            why = done.stderr.decode(errors="replace").strip()[-300:]
            # MEASURED, OpenSSH 10.5: a cut upload ends scp with status 1 and these words, a cut
            # download or a connection never made with ssh's own status.
            if done.returncode != SSH_FAILED and "lost connection" not in why:
                raise Refused(f"{self.role} machine: {what} ended {done.returncode}: {why}")
            say(f"{self.role}: {what} was cut, start {start} of at most {TRANSFER_STARTS}")
        raise Refused(f"{self.role} machine: {what} was cut {TRANSFER_STARTS} times: {why}")

    def copy(self, source: str, target: str) -> None:
        """One file by scp; either end may be `:<path>` on the machine, in `ubuntu`'s home when relative."""
        ends = [f"ubuntu@{self.public_ip}{end}" if end.startswith(":") else end for end in (source, target)]
        self.transfer("a copy", ["scp", "-q"], *ends)

    @staticmethod
    def drive_command(command: tuple[str, ...]) -> str:
        """`drive-machine.sh` as root; the operator uploaded the script beside its archive."""
        return "sudo -n bash drive-machine.sh " + " ".join(map(shlex.quote, command))

    def drive(self, *command: str, timeout: int = 120) -> str:
        done = self.shell(self.drive_command(command), timeout)
        if done.returncode != 0:
            raise Refused(f"{self.role} machine: drive `{command[0]}` failed: {done.stderr.strip()[-300:]}")
        return done.stdout

    def drive_gz(self, *command: str) -> str:
        """A `drive-machine.sh` command's gzipped output, as text: a drive run's journal holds a row
        per tick, a profile's text a call chain per sample."""
        packed = self.transfer(f"`{command[0]}`", ["ssh"], f"ubuntu@{self.public_ip}", self.drive_command(command))
        try:
            return gzip.decompress(packed).decode(errors="replace")
        except (OSError, EOFError) as error:
            raise Refused(f"{self.role} machine: the output of `{command[0]}` arrived cut short ({error})") from error

    def run(self, *command: str) -> subprocess.CompletedProcess:
        try:
            return subprocess.run([*self.argv(), *map(shlex.quote, command)], capture_output=True, text=True,
                                  timeout=120)
        except subprocess.TimeoutExpired as error:
            raise Refused(f"{self.role} machine: `{command[0]}` over SSH gave no answer in 120 s") from error

    def ssh(self, *command: str) -> str:
        done = self.run(*command)
        if done.returncode != 0:
            raise Refused(f"{self.role} machine: `{command[0]}` over SSH failed: {done.stderr.strip()[-300:]}")
        return done.stdout

    def tail(self, unit: str) -> str:
        return "\n".join(self.ssh("journal", unit).splitlines()[-25:])


@dataclass
class BootState:
    phases: dict[str, float]
    failed: str | None
    unit: str | None
    listening: float | None


def boot_state(text: str) -> BootState:
    phases, failed, unit, listening = {}, None, None, None
    for words in map(str.split, text.splitlines()):
        match words:
            case ["failed", step, _]:
                failed = step
            case ["unit", state]:
                unit = state
            case ["listening", at]:
                listening = float(at)
            case [step, at]:
                phases[step] = float(at)
            case _:
                raise Refused(f"unreadable boot state line {' '.join(words)!r}")
    return BootState(phases, failed, unit, listening)


FAILED_STEP = {
    "guard": "scheduling its own power-off failed",
    "self": "installing om-harness failed",
    "key": "installing the SSH key failed",
    "packages": "installing libasound2t64 failed",
    "download": "downloading the release archive failed",
    "verify": "checksum mismatch: the archive does not match the release's .sha256",
    "unpack": "unpacking the archive failed",
    "start": "starting the server unit failed",
}


def user_data(role: str, s: Settings, plan: Plan, public_key: str) -> str:
    url, checksum = plan.archives[role]
    values = {"ROLE": role, "CAP_MIN": cap_min(s), "PUBKEY": public_key, "ARCHIVE_URL": url, "ARCHIVE_SHA256": checksum}
    if role == "server":
        values |= {"BOTS": s.bots, "STATS_S": s.window_s}
    script = plan.script
    assert script.count(SETTINGS_MARK) == 1, "machine.sh holds exactly one settings mark"
    block = "".join(f"{key}={shlex.quote(str(value))}\n" for key, value in values.items())
    return script.replace(SETTINGS_MARK, block, 1)


@dataclass(frozen=True)
class Order:
    """One machine to launch."""
    role: str
    kind: str
    group: str
    user_data: str
    disk: dict = field(default_factory=dict)  # added to its root volume's settings


def launch(orders: list[Order], place: Cloud, access: SshAccess, run_id: str, state: Path) -> list[Machine]:
    """The ordered machines, running, together in the first zone with capacity for them all. What a
    zone gave before it refused is terminated before the next is asked: the quota holds one set."""
    kinds = " and ".join(sorted({order.kind for order in orders}))
    for zone, subnet in enumerate(place.subnets, 1):
        machines: list[Machine] = []
        try:
            for order in orders:
                machines.append(launch_machine(order, place, subnet, access, run_id, state))
                write_private(state / "ids.json", json.dumps({
                    "groups": {each.role: each.group for each in orders},
                    "instances": {machine.role: machine.instance_id for machine in machines}}))
            wait_running(machines)
            return machines
        except NoCapacity as error:
            say(f"{error}, {zone} of {len(place.subnets)} that offer {kinds}")
            terminate([machine.instance_id for machine in machines])
    raise Refused(f"no zone has capacity: all {len(place.subnets)} that offer {kinds} refused; run again "
                  "later or with another machine type")


def launch_machine(order: Order, place: Cloud, subnet: str, access: SshAccess, run_id: str, state: Path) -> Machine:
    data = state / f"{order.role}.user-data"
    write_private(data, order.user_data)
    ebs = {"DeleteOnTermination": True, "VolumeType": "gp3"} | order.disk
    launched_at = time.time()
    try:
        out = aws("ec2", "run-instances", "--image-id", place.image, "--instance-type", order.kind, "--count", "1",
                  "--instance-initiated-shutdown-behavior", "terminate",
                  "--metadata-options", "HttpTokens=required,HttpEndpoint=enabled,HttpPutResponseHopLimit=1",
                  "--block-device-mappings", json.dumps([{"DeviceName": place.root_device, "Ebs": ebs}]),
                  "--network-interfaces", json.dumps([{"DeviceIndex": 0, "SubnetId": subnet, "Groups": [order.group],
                                                       "AssociatePublicIpAddress": True, "DeleteOnTermination": True}]),
                  "--user-data", f"file://{data}",
                  "--tag-specifications", tag_specs(run_id, order.role, "instance", "volume", "network-interface"))
    except AwsError as error:
        if error.code == NO_CAPACITY:
            raise NoCapacity(order.kind) from error
        raise
    say(f"{order.role}: launched {order.kind}")
    return Machine(order.role, state, out["Instances"][0]["InstanceId"], launched_at, access)


def wait_running(machines: list[Machine]) -> None:
    deadline = time.time() + BOOT_TIMEOUT_S
    while True:
        found = aws("ec2", "describe-instances", "--instance-ids", *(m.instance_id for m in machines))
        instances = {i["InstanceId"]: i for r in found["Reservations"] for i in r["Instances"]}
        for machine in machines:
            instance = instances[machine.instance_id]
            if instance["State"]["Name"] in ("shutting-down", "terminated", "stopping", "stopped"):
                reason = instance.get("StateReason", {})
                if reason.get("Code") == f"Server.{NO_CAPACITY}":  # accepted, then ended for want of room
                    raise NoCapacity(instance["InstanceType"])
                raise Refused(f"{machine.role} machine is {instance['State']['Name']}: "
                              f"{reason.get('Message', 'no reason given')}")
            machine.public_ip = instance.get("PublicIpAddress", "")
            machine.private_ip = instance.get("PrivateIpAddress", "")
        if all(instances[m.instance_id]["State"]["Name"] == "running" and m.public_ip for m in machines):
            return
        if time.time() > deadline:
            raise Refused(f"the machines were not running {BOOT_TIMEOUT_S} s after launch")
        time.sleep(2)


def wait_booted(machines: list[Machine], delivered: bool = False) -> None:
    """Until the server listens and the client machine is ready, or a boot step fails. A machine
    whose archive the operator delivers (`delivered`) is booted once it is ready."""
    deadline = time.time() + BOOT_TIMEOUT_S
    waiting = list(machines)
    last: dict[str, str] = {}
    reach_by = {m.role: m.launched_at + REACH_TIMEOUT_S for m in machines}
    while waiting:
        for machine in list(waiting):
            done = machine.run("state")
            unreachable = done.returncode == SSH_FAILED
            if unreachable and machine.role not in last and time.time() > reach_by[machine.role]:
                if machine.rebooted:
                    raise Refused(f"{machine.role} machine never answered SSH, after its launch or after a reboot: "
                                  "two boots without a network (see REACH_TIMEOUT_S); run again")
                aws("ec2", "reboot-instances", "--instance-ids", machine.instance_id)
                machine.rebooted, reach_by[machine.role] = True, time.time() + REACH_TIMEOUT_S
                say(f"{machine.role}: no SSH {REACH_TIMEOUT_S} s after launch, a boot without a network; rebooted it")
                continue
            if unreachable:  # sshd or the key is not up yet: the boot is still under way
                continue
            if done.returncode != 0:
                raise Refused(f"{machine.role} machine: `state` failed: {done.stderr.strip()[-300:]}")
            state = boot_state(done.stdout)
            machine.phases = state.phases
            if state.failed:
                raise Refused(f"{machine.role} machine: boot step `{state.failed}`: {FAILED_STEP[state.failed]}")
            latest = max(state.phases, key=state.phases.get, default="ssh")
            if last.get(machine.role) != latest:
                say(f"{machine.role}: {latest}")
                last[machine.role] = latest
            if (machine.role == "client" or delivered) and "ready" in state.phases:
                waiting.remove(machine)
            elif machine.role == "server" and state.listening is not None:
                machine.phases["listening"] = state.listening
                waiting.remove(machine)
            elif machine.role == "server" and "started" in state.phases and state.unit in ("failed", "inactive"):
                raise Refused(f"the server unit is {state.unit}:\n{machine.tail('overmatch-server')}")
        if waiting and time.time() > deadline:
            raise Refused(f"{', '.join(m.role for m in waiting)} not ready {BOOT_TIMEOUT_S} s after launch "
                          f"(last step: {', '.join(last.get(m.role, 'no SSH') for m in waiting)})")
        if waiting:
            time.sleep(2)


def measure_boot_clock(machine: Machine) -> None:
    """The operator-clock time of the machine's kernel start, from the shortest of ECHOES round trips
    that each read the machine's boot clock; the first, which carries the SSH handshake, never wins."""
    echo = subprocess.Popen([*machine.argv(), "uptime-echo"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                            stderr=subprocess.PIPE, text=True)
    best = None
    for _ in range(ECHOES):
        sent = time.time()
        echo.stdin.write("\n")
        echo.stdin.flush()
        reading = echo.stdout.readline()
        got = time.time()
        if not reading.strip():
            raise Refused(f"{machine.role} machine: the clock echo ended early")
        if best is None or got - sent < best[0]:
            best = (got - sent, (sent + got) / 2 - float(reading))
    echo.stdin.close()
    echo.wait(timeout=60)
    machine.boot_error, machine.boot_at = best[0] / 2, best[1]


def start_clients(client: Machine, server: Machine, tanks: list[str]) -> None:
    for nth, tank in enumerate(tanks):
        k = str(nth + 1)
        client.ssh("start-client", k, f"{server.private_ip}:{PORT}", str(CLIENT_SECONDS), tank)
        deadline = time.time() + SLOT_TIMEOUT_S
        while True:
            state = dict(line.split(maxsplit=1) for line in client.ssh("client-state", k).splitlines())
            if "slot" in state:
                break
            if state.get("unit") not in ("active", "activating"):
                raise Refused(f"client {k} ended without an input slot:\n{client.tail(f'om-client-{k}')}")
            if time.time() > deadline:
                raise Refused(f"client {k} had no input slot {SLOT_TIMEOUT_S} s after its start")
            time.sleep(1)
        say(f"client {k}: input slot")


# -------------------------------------------------------------------------------------- reading


class Fields:
    """A record's JSON object, read once at its edge: a field that is absent or of another kind is
    refused with its dotted path, never met later as a KeyError."""

    def __init__(self, value: dict, where: str):
        self.value, self.where = value, where

    def get(self, path: str, *kinds: type):
        value = self.value
        for key in path.split("."):
            if not isinstance(value, dict) or key not in value:
                raise Refused(f"{self.where}: no `{path}`")
            value = value[key]
        if isinstance(value, bool) or not isinstance(value, kinds):
            raise Refused(f"{self.where}: `{path}` is {json.dumps(value)[:60]}, not "
                          f"{' or '.join(kind.__name__ for kind in kinds)}")
        return value

    def num(self, path: str) -> float:
        value = float(self.get(path, int, float))
        if not math.isfinite(value):  # Python's JSON reads NaN and Infinity; the release prints neither
            raise Refused(f"{self.where}: `{path}` is {value}, not a finite number")
        return value

    def maybe_num(self, path: str) -> float | None:
        return None if self.get(path, int, float, type(None)) is None else self.num(path)

    def count(self, path: str) -> int:
        return self.get(path, int)

    def at(self, path: str) -> Fields:
        return Fields(self.get(path, dict), f"{self.where} `{path}`")

    def each(self, path: str) -> list[Fields]:
        items = self.get(path, list)
        if not all(isinstance(item, dict) for item in items):
            raise Refused(f"{self.where}: `{path}` holds a value that is not an object")
        return [Fields(item, f"{self.where} `{path}[{i}]`") for i, item in enumerate(items)]


@dataclass(frozen=True)
class Histogram:
    """A timing record's samples (src/net/timing.rs `histogram`): nearest-rank p50, p95 and max,
    and counts in tick-wide bins, the last open-ended."""
    n: int
    p50_ms: float
    p95_ms: float
    max_ms: float
    bin_ms: float
    bins: tuple[int, ...]

    def first_from(self, bound_ms: float) -> int | None:
        """The first bin wholly at or above bound_ms; None when the open-ended last bin straddles it."""
        first = math.ceil(bound_ms / self.bin_ms)
        return first if first < len(self.bins) else None


def histogram(fields: Fields, path: str) -> Histogram | None:
    """None: the record held no sample (null, as src/net/timing.rs prints an empty one). Refused
    unless it is n > 0 samples in nonnegative counts over bins of positive width."""
    if fields.get(path, dict, type(None)) is None:
        return None
    h = fields.at(path)
    n, bin_ms, bins = h.count("n"), h.num("bin_ms"), h.get("bins", list)
    counts = all(isinstance(b, int) and not isinstance(b, bool) and b >= 0 for b in bins)
    if not (n > 0 and bin_ms > 0 and counts and sum(bins) == n):
        raise Refused(f"{h.where}: n {n}, bin_ms {bin_ms:g} and bins {bins} are not n > 0 samples counted "
                      "in bins of positive width")
    return Histogram(n, h.num("p50"), h.num("p95"), h.num("max"), bin_ms, tuple(bins))


@dataclass(frozen=True)
class Arrival:
    """One connected link's input-gap record at a stats line (src/net/input_gap.rs)."""
    state: str  # live, stale or awaiting_first_arrival
    gaps: Histogram | None  # over the uplink window before the line; None: no arrival in it
    threshold_ms: float  # the would-be stale threshold S at the line
    stale_arrivals: int  # this and declarations: since the previous line
    declarations: int


@dataclass(frozen=True)
class Inputs:
    link: str
    arrival: Arrival


def inputs(row: Fields) -> Inputs:
    arrival = Arrival(
        row.get("arrival.state", str), histogram(row, "arrival.gap_ms"), row.num("arrival.stale_threshold_ms"),
        row.count("arrival.stale_arrivals"), row.count("arrival.stale_declarations"))
    return Inputs(row.get("link", str), arrival)


@dataclass(frozen=True)
class Stats:
    """What the tables read of a counted window's `server_stats` line (src/net/server_stats.rs). A
    field such a line leaves null (no tick, no send, no platform reading) is refused."""
    tanks: int
    parted_tanks: int  # their combatants have gone on without them; they lie on the map
    projectiles: int
    tick_ms: tuple[float, float, float, float]  # p50, p95, p99, max
    overruns: int
    discarded_ms: float
    cpu_pct: float
    rss_mb: float
    send_p95_us: float
    link_kb_per_s: tuple[float, ...]
    inputs: tuple[Inputs, ...]


def stats(row: Fields) -> Stats:
    """Refused unless `inputs` holds one connected entry for each connected `send_clients` link, as
    the server builds both from one census: a missing one would drop its link from the gaps table."""
    sent = row.each("send_clients")
    census = tuple(map(inputs, row.each("inputs")))
    links = sorted(link.get("link", str) for link in sent)
    connected = sorted(entry.link for entry in census)
    if len(set(links)) != len(links) or connected != links:
        raise Refused(f"{row.where}: `inputs` holds connected entries for {connected}, not one for each "
                      f"`send_clients` link {links}")
    return Stats(row.count("tanks"), row.count("parted_tanks"), row.count("projectiles"),
                 tuple(row.num(f"tick_us.{p}") / 1e3 for p in ("p50", "p95", "p99", "max")),
                 row.count("overruns"), row.num("wall.discarded_ms"), row.num("cpu_pct"), row.num("rss_mb"),
                 row.num("send_us.p95"), tuple(link.num("bytes_per_s") / 1e3 for link in sent), census)


@dataclass
class ServerLog:
    combat_open: float | None
    combat_end: float | None
    stats: list[tuple[float, Fields]]  # (kernel time of the line, its object)


def server_log(text: str) -> ServerLog:
    combat_open = combat_end = None
    lines = []
    for line in text.splitlines():
        stamp = JOURNAL_LINE.match(line)
        if not stamp:
            continue
        at = float(stamp.group(1))
        clean = ANSI.sub("", line)
        battle = BATTLE.search(clean)
        if battle and battle.group(2) == "Combat" and combat_open is None:
            combat_open = at
        elif battle and battle.group(2) == "Results" and combat_open is not None and combat_end is None:
            combat_end = at
        try:
            row = stats_object(clean)
        except MalformedRecord as error:
            raise Refused(f"the server journal: {error}") from error
        if row is not None:
            lines.append((at, Fields(row, f"the server journal: the server_stats record at {at:.1f} s")))
    return ServerLog(combat_open, combat_end, lines)


@dataclass
class Window:
    start: float  # server kernel time
    end: float
    row: Stats


def pick_windows(log: ServerLog, clients: int, measure_from: float) -> tuple[list[Window], dict[str, int]]:
    """The first WINDOWS stats lines that count, and why each earlier or later one did not."""
    chosen, skipped = [], {}
    for at, row in log.stats:
        start = at - row.num("period_s")
        reason = None
        if start < measure_from:
            reason = "before the warmup ended"
        elif log.combat_end is not None and at > log.combat_end:
            reason = "after combat"
        elif row.count("clients") != clients or len(row.get("send_clients", list)) != clients:
            reason = f"not {clients} clients connected"
        if reason:
            skipped[reason] = skipped.get(reason, 0) + 1
        elif len(chosen) < WINDOWS:
            chosen.append(Window(start, at, stats(row)))
    return chosen, skipped


# The `view_clock.completion` counts, each since the previous line (src/net/view_clock.rs).
COMPLETION = ("completed_ticks", "late_ticks", "evicted_incomplete", "completed_without_stamp", "unmapped_stamps",
              "receipt_overflow")


@dataclass(frozen=True)
class Jitter:
    """What the tables read of one `client_jitter` line (src/net/frontier.rs), its `view_clock`
    included (src/net/view_clock.rs)."""
    at: float  # the client machine's kernel time, at the end of the line's period
    period_s: float
    held_ms: float  # of the period's frames, those whose target exhausted the completed tick buffer
    applied_above_latest_x_ms: float | None  # None: no view epoch or no retained lateness sample
    intervals: Histogram | None  # stamp intervals in the view window before the line; None: under two stamps
    target_minus_applied_ms: float | None  # None: no completed stamp pair yet
    target_above_x_ms: float | None
    completion: tuple[int, ...]  # COMPLETION
    worst_lag_ms: float
    cuts: int


def jitter(text: str, client: int) -> list[Jitter]:
    """Client k's `client_jitter` lines; one that does not parse or lacks a field is refused, never
    skipped."""
    out = []
    for line in text.splitlines():
        stamp = JOURNAL_LINE.match(line)
        if not stamp:
            continue
        try:
            found = jitter_object(line)
        except MalformedRecord as error:
            raise Refused(f"client {client}: {error}") from error
        if found is None:
            continue
        row = Fields(found, f"client {client}: a client_jitter record")
        view = row.at("view_clock")
        out.append(Jitter(float(stamp.group(1)), row.num("period_s"), row.num("holds.ms"),
                          view.maybe_num("applied_above_latest_x_ms"), histogram(view, "stamp_interval_ms"),
                          view.maybe_num("target_minus_applied_ms"), view.maybe_num("target_above_latest_x_ms"),
                          tuple(view.count(f"completion.{name}") for name in COMPLETION),
                          view.num("completion.worst_lag_ms"), view.count("cuts")))
    return out


def client_lines(records: list[Jitter], start: float, end: float, client: int) -> list[Jitter]:
    """Client k's lines over one window of its machine's clock, covering COVERAGE of it; less
    coverage is refused, so a release without the line reads as no reading."""
    inside = [r for r in records if start < r.at <= end]
    covered = sum(r.period_s for r in inside)
    if covered < COVERAGE * (end - start):
        raise Refused(f"client {client}'s client_jitter lines cover {covered:.0f} s of a {end - start:.0f} s "
                      "window: no client reading (does this release print client_jitter?)")
    return inside


@dataclass
class Sample:
    at: float  # the machine's kernel time
    units: dict[str, tuple[int | None, int | None]]  # unit: (cpu usec, rss kB)
    cpu: list[int]  # /proc/stat cpu: user nice system idle iowait irq softirq steal …
    cores: dict[str, list[int]] = field(default_factory=dict)  # cpu<n>: the same fields, where sampled


def samples(text: str) -> list[Sample]:
    out = []
    # Complete lines only: the sampler may be mid-line when the file is read.
    for line in text.split("\n")[:-1]:
        words = line.split()
        at, rest = float(words[0]), words[1:]
        split = rest.index("cpu")
        units = {}
        for word in rest[:split]:
            unit, values = word.split("=")
            cpu, rss = values.split(",")
            units[unit] = (None if cpu == "-" else int(cpu), None if rss == "-" else int(rss))
        fields: dict[str, list[int]] = {}
        for word in rest[split:]:
            if word.startswith("cpu"):
                name = word
                fields[name] = []
            else:
                fields[name].append(int(word))
        out.append(Sample(at, units, fields.pop("cpu"), fields))
    return out


@dataclass
class Interval:
    first: Sample
    last: Sample
    inside: list[Sample]

    def busy_pct(self) -> float:
        """Share of all the machine's CPUs not idle (idle + iowait), and of them stolen."""
        delta = [b - a for a, b in zip(self.first.cpu[:8], self.last.cpu[:8])]
        return 100.0 * (1 - (delta[3] + delta[4]) / sum(delta))

    def steal_pct(self) -> float:
        delta = [b - a for a, b in zip(self.first.cpu[:8], self.last.cpu[:8])]
        return 100.0 * delta[7] / sum(delta)

    def core_busy_pct(self) -> dict[str, float]:
        """Each CPU's share not idle, as `busy_pct` reads the whole machine's."""
        out = {}
        for name, first in self.first.cores.items():
            delta = [b - a for a, b in zip(first[:8], self.last.cores[name][:8])]
            out[name] = 100.0 * (1 - (delta[3] + delta[4]) / sum(delta))
        return out

    def cpu_pct(self, unit: str) -> float:
        """The unit's CPU over the interval, % of one core."""
        first, last = self.first.units[unit][0], self.last.units[unit][0]
        if first is None or last is None:
            raise Refused(f"{unit} has no CPU sample at an edge of a measured window")
        return (last - first) / (self.last.at - self.first.at) / 1e4

    def rss_mb(self, unit: str) -> float:
        values = [s.units[unit][1] for s in self.inside if s.units.get(unit, (None, None))[1] is not None]
        if not values:
            raise Refused(f"{unit} has no memory sample in a measured window")
        return statistics.median(values) / 1024


def interval(series: list[Sample], start: float, end: float) -> Interval:
    inside = [s for s in series if start <= s.at <= end]
    if len(inside) < 2 or inside[-1].at - inside[0].at < COVERAGE * (end - start):
        raise Refused(f"the samples cover too little of a window ({len(inside)} samples)")
    return Interval(inside[0], inside[-1], inside)


COLUMNS = ["win", "at_s", "tanks", "parted", "proj", "p50_ms", "p95_ms", "p99_ms", "max_ms", "overrun",
           "drop_ms", "srv_cpu%", "srv_mb", "srv_busy%", "steal%", "send_p95_us", "link_kB/s", "link_max_kB/s",
           "stale_decl", "stale_arr", "held_ms", "cli_busy%", "cli_cpu%", "cli_cpu_max%", "cli_mb"]


def window_cells(index: int, window: Window, combat_open: float, server: Interval, client: Interval,
                 lines: list[list[Jitter]]) -> list[float | None]:
    row = window.row
    units = [f"om-client-{k}" for k in range(1, len(lines) + 1)]
    cpu = [client.cpu_pct(u) for u in units]
    return [index, window.start - combat_open, row.tanks, row.parted_tanks, row.projectiles, *row.tick_ms,
            row.overruns, row.discarded_ms, row.cpu_pct, row.rss_mb, server.busy_pct(), server.steal_pct(), row.send_p95_us,
            statistics.median(row.link_kb_per_s), max(row.link_kb_per_s),
            sum(link.arrival.declarations for link in row.inputs),
            sum(link.arrival.stale_arrivals for link in row.inputs),
            max(sum(line.held_ms for line in own) for own in lines), client.busy_pct(), statistics.median(cpu),
            max(cpu), statistics.median(client.rss_mb(u) for u in units)]


def median(values: list[float]) -> float | None:
    return statistics.median(values) if values else None  # None: no sample


CLIENT_COLUMNS = ["cli", "win", "lines", "int_n", "int_p50", "int_p95", "int_max", "int_2T+", "tgt_n",
                  "tgt-applied_p50", "tgt-applied_min", "tgt-applied_max", "tgt-x_p50", "delta-x_ms", "cuts", "done", "late",
                  "late_max_ms", "evicted", "no_stamp", "unmapped", "overflow"]


def tiles(lines: list[Jitter], start: float, view_window_s: float) -> list[Histogram]:
    """The stamp-interval histograms of lines at least a view window apart, the first a view window
    after the window's start. Each holds the intervals of the view window before its line, so
    together they count each interval inside the window at most once."""
    out, edge = [], start + view_window_s
    for line in lines:
        if line.at >= edge:
            edge = line.at + view_window_s
            if line.intervals:
                out.append(line.intervals)
    return out


def client_cells(client: int, index: int, lines: list[Jitter], start: float,
                 timing: NetTiming) -> list[float | None]:
    taken = tiles(lines, start, timing.view_window_s)
    target = [line.target_minus_applied_ms for line in lines if line.target_minus_applied_ms is not None]
    totals = [sum(column) for column in zip(*(line.completion for line in lines))]
    return [client, index, len(lines), sum(h.n for h in taken), median([h.p50_ms for h in taken]),
            median([h.p95_ms for h in taken]), max((h.max_ms for h in taken), default=None),
            sum(sum(h.bins[2:]) for h in taken),  # bins 2 and up: two ticks or more
            len(target), median(target), min(target, default=None), max(target, default=None),
            median([line.target_above_x_ms for line in lines if line.target_above_x_ms is not None]),
            median([line.applied_above_latest_x_ms for line in lines if line.applied_above_latest_x_ms is not None]), sum(line.cuts for line in lines), totals[0], totals[1],
            max(line.worst_lag_ms for line in lines), *totals[2:]]


SERVER_COLUMNS = ["link", "win", "state", "gap_n", "gap_p50", "gap_p95", "gap_max", "gaps>=floor", "gaps>=ceil",
                  "S_ms", "stale_arr", "stale_decl"]


def server_cells(link: str, index: int, arrival: Arrival, timing: NetTiming) -> list[float | str | None]:
    gaps = arrival.gaps
    if gaps is None:
        census = [0, None, None, None, 0, 0]
    else:
        firsts = [gaps.first_from(bound_s * 1e3) for bound_s in (timing.stale_floor_s, timing.stale_ceil_s)]
        census = [gaps.n, gaps.p50_ms, gaps.p95_ms, gaps.max_ms,
                  *(None if first is None else sum(gaps.bins[first:]) for first in firsts)]
    return [link, index, arrival.state, *census, arrival.threshold_ms, arrival.stale_arrivals, arrival.declarations]


def bin_edge(sample: Histogram | None, bound_s: float) -> str:
    """Where the bins counted against bound_s begin, for the legend."""
    if sample is None:
        return "none recorded"
    first = sample.first_from(bound_s * 1e3)
    if first is None:
        return f"unknown: the open-ended bin from {(len(sample.bins) - 1) * sample.bin_ms:g} ms straddles it"
    return f"from {first * sample.bin_ms:g} ms"


def cell(value: float | str | None) -> str:
    return "-" if value is None else value if isinstance(value, str) else fmt(value)


def table(header: list[str], rows: list[list], labels: int) -> tuple[str, dict]:
    """The rows, then their median, min and max (DERIVED) over every row's number in each column
    after the first `labels`: the printed table and its `results.json` entry."""
    spread = {}
    for name, pick in (("median", statistics.median), ("min", min), ("max", max)):
        numbers = [[v for v in column if isinstance(v, (int, float))] for column in list(zip(*rows))[labels:]]
        spread[name] = [pick(column) if column else None for column in numbers]
    printed = [[cell(v) for v in row] for row in rows]
    printed += [[name] + [""] * (labels - 1) + [cell(v) for v in values] for name, values in spread.items()]
    widths = [max(len(c) for c in column) for column in zip(header, *printed)]
    text = "\n".join("  ".join(c.rjust(w) for c, w in zip(line, widths)) for line in [header, *printed])
    return text, {"columns": header, "rows": rows, "spread": spread}


def cold_start(machine: Machine) -> str:
    """Seconds since the launch call at each boot step: kernel start, then the boot's own marks. A
    rebooted machine's marks are of its second boot, so they are no cold-start sample."""
    steps = [("kernel", 0.0)] + sorted(machine.phases.items(), key=lambda item: item[1])
    marks = ", ".join(f"{name} {machine.boot_at + at - machine.launched_at:.1f}" for name, at in steps)
    kind = "boot after a reboot, not a cold-start sample" if machine.rebooted else "cold start"
    return f"{machine.role} {kind}, s since the launch call (±{machine.boot_error:.2f}): {marks}"


def report(s: Settings, server: Machine, client: Machine, host: dict[str, str], log: ServerLog,
           windows: list[Window], server_samples: list[Sample], client_samples: list[Sample],
           client_journals: list[str], timing: NetTiming) -> tuple[str, dict]:
    """The printed report, scrubbed, and its numbers for `results.json`."""
    # Server kernel time to client kernel time, through the operator's clock.
    to_client = server.boot_at - client.boot_at
    records = [jitter(journal, k) for k, journal in enumerate(client_journals, 1)]
    spans = [(i, w, w.start + to_client, w.end + to_client) for i, w in enumerate(windows, 1)]
    inside = [[client_lines(own, start, end, k) for k, own in enumerate(records, 1)] for _, _, start, end in spans]
    main, main_json = table(COLUMNS, [window_cells(i, w, log.combat_open, interval(server_samples, w.start, w.end),
                                                   interval(client_samples, start, end), inside[i - 1])
                                      for i, w, start, end in spans], 2)
    views, views_json = table(CLIENT_COLUMNS, [client_cells(k, i, inside[i - 1][k - 1], start, timing)
                                               for k in range(1, s.clients + 1) for i, _, start, _ in spans], 2)
    # Each connected link at each line, links in first-seen order.
    arrivals = {(link.link, i): link.arrival for i, w in enumerate(windows, 1) for link in w.row.inputs}
    links = list(dict.fromkeys(link for link, _ in arrivals))
    gaps, gaps_json = table(SERVER_COLUMNS, [server_cells(link, i, arrivals[link, i], timing) for link in links
                                             for i in range(1, len(windows) + 1) if (link, i) in arrivals], 3)
    # Every gap histogram has the same tick-wide bins.
    sample = next((a.gaps for a in arrivals.values() if a.gaps), None)
    edges = ", ".join(bin_edge(sample, bound_s) for bound_s in (timing.stale_floor_s, timing.stale_ceil_s))
    lines = [
        f"recipe: release {s.tag}; server {s.server_type} ({host['cpus']} CPUs, {host['model']}); "
        f"client machine {s.client_type}; {s.bots} bots + {s.clients} clients; "
        f"{len(windows)} windows of {s.window_s} s from {WARMUP_S} s after the last slot",
        f"net timing ({NET_TIMING} at {s.tag}): view window {timing.view_window_s:g} s, uplink window "
        f"{timing.uplink_window_s:g} s, stale floor {timing.stale_floor_s * 1e3:g} ms, ceiling "
        f"{timing.stale_ceil_s * 1e3:g} ms",
        cold_start(server),
        cold_start(client),
        "",
        main,
        "",
        "Window cells are MEASURED: one server_stats line each (tick percentiles over the window's own ticks, "
        "*_ms; srv_cpu% of one core; link_* the per-link payload kB/s the server queued, IP/UDP headers "
        "excluded; stale_decl and stale_arr sum each connected link's stale declarations and stale arrivals "
        "since the preceding stats line), the clients' client_jitter lines "
        "(held_ms: the largest per-client sum of frames held at the newest completed tick), and the 1 Hz samplers "
        "(*_busy% and steal% of the whole machine; cli_cpu% of one core per client; *_mb resident). "
        "median/min/max rows are DERIVED across the windows. at_s: window start, s after combat opened.",
        "",
        "View clock, per client and window (src/net/view_clock.rs, in the client_jitter lines):",
        views,
        "",
        "lines: the window's client_jitter lines. int_*: intervals between the server frame-start stamps of "
        f"consecutively completed stamped ticks, MEASURED, from lines at least the {timing.view_window_s:g} s view "
        "window apart, whose histograms count each interval inside the window at most once: int_n their count, "
        "int_max the largest, int_2T+ those of two ticks or more (a tick that never completed, or a long server "
        "frame); int_p50 and int_p95 the median of those histograms' nearest-rank p50 and p95 (DERIVED). "
        "tgt-applied_*: the delay target minus the paced delta, with the clock "
        "offset cancelled (negative: the paced delta is above target), DERIVED by the client at each of "
        "the tgt_n lines that had one; median, min and max over them. tgt-x_p50: the target above the newest "
        "sampled tick's lateness (DERIVED), median over the lines. delta-x_ms: applied delta above the newest completed tick's lateness, "
        "MEASURED, median over the lines. cuts: typed continuity jumps summed over the lines. "
        "done, late, evicted, no_stamp, unmapped, overflow: whole-tick "
        "completion counts summed over the lines, MEASURED: ticks completed; completed in a later frame than "
        "their stamp arrived (late_max_ms the longest such wait); stamps whose tick never completed within the "
        "receipt horizon; completions without a retained stamp; stamps without a checkpoint mapping; stamps a "
        "full receipt queue dropped. median/min/max rows: DERIVED over every client and window.",
        "",
        "Input gaps, per server link and window (src/net/input_gap.rs, the server_stats line's inputs[].arrival):",
        gaps,
        "",
        "gap_*: input arrival gaps (the silence before each arrival, at most one tick charged per empty server "
        f"receive), MEASURED over the {timing.uplink_window_s:g} s uplink window before the window's line only: "
        "gap_n their count, p50, p95, max nearest rank; gaps>=floor and gaps>=ceil those in the tick-wide bins "
        f"wholly at or above the floor and the ceiling ({edges}). "
        "S_ms: the would-be stale threshold, clamp(largest gap + one tick, floor, ceiling), DERIVED by the server "
        "at the line. stale_arr: arrivals after a silence above S; stale_decl: silences that crossed S; both "
        "MEASURED over the whole window. state: the link's at the line. median/min/max rows: DERIVED over every "
        "link and window.",
    ]
    results = {"settings": s.__dict__, "host": host, "net_timing": timing.__dict__, "windows": main_json,
               "view_clock": views_json, "input_gaps": gaps_json,
               "cold_start": {m.role: {"launch_to_kernel_s": m.boot_at - m.launched_at, "error_s": m.boot_error,
                                       "phases_s": m.phases, "rebooted": m.rebooted} for m in (server, client)}}
    return scrub("\n".join(lines)), results


# ------------------------------------------------------------------------------------------ run


def measure(s: Settings, plan: Plan, run_id: str, state: Path, out: Path) -> None:
    server, client, host = boot_pair(s, plan, run_id, state)
    for machine in (server, client):
        say(cold_start(machine))

    start_clients(client, server, plan.tanks)
    # The last slot on the server's clock, late by at most one poll and a round trip.
    measure_from = time.time() - server.boot_at
    server.ssh("sample", "overmatch-server")
    client.ssh("sample", *(f"om-client-{k}" for k in range(1, s.clients + 1)))

    deadline = None
    while True:
        log = server_log(server.ssh("journal", "overmatch-server"))
        if log.combat_open is None:
            raise Refused("combat did not open although every client holds its slot")
        deadline = deadline or server.boot_at + log.combat_open + plan.combat_s + s.window_s
        windows, skipped = pick_windows(log, s.clients, max(measure_from, log.combat_open) + WARMUP_S)
        if len(windows) == WINDOWS:
            break
        if time.time() > deadline:
            raise Refused(f"only {len(windows)} of {WINDOWS} windows counted by the end of combat; skipped: {skipped}")
        say(f"windows: {len(windows)} of {WINDOWS}")
        time.sleep(min(30, s.window_s / 2))

    keep_gz(out, "server.journal", server.ssh("journal", "overmatch-server"))
    client_journals = [client.ssh("journal", f"om-client-{k}") for k in range(1, s.clients + 1)]
    for k, journal in enumerate(client_journals, 1):
        keep_gz(out, f"client-{k}.journal", journal)
    server_samples, client_samples = server.ssh("samples"), client.ssh("samples")
    text, results = report(s, server, client, host, log, windows, samples(server_samples), samples(client_samples),
                           client_journals, plan.timing)
    print(text, flush=True)
    keep(out, text, results)


def keep(out: Path, text: str, results: dict) -> None:
    """The report and its numbers, scrubbed, in the caller's folder: what outlives the run."""
    out.mkdir(parents=True, exist_ok=True)
    (out / "report.txt").write_text(text + "\n")
    # Three decimals: a long fraction's digits read as an account number to the scrub.
    (out / "results.json").write_text(scrub(json.dumps(rounded(results, 3), indent=1)) + "\n")


def keep_gz(out: Path, name: str, text: str) -> None:
    out.mkdir(parents=True, exist_ok=True)
    with gzip.open(out / f"{name}.gz", "wt") as kept:
        kept.write(scrub(text))


# ---------------------------------------------------------------------------------------- drive


def wait_listening(server: Machine) -> None:
    deadline = time.time() + BOOT_TIMEOUT_S
    while True:
        state = dict(line.split(maxsplit=1) for line in server.drive("server-state").splitlines())
        if "listening" in state:
            return
        if state.get("unit") in ("failed", "inactive") or time.time() > deadline:
            raise Refused(f"the delivered server is not listening (unit {state.get('unit')}):\n"
                          f"{server.tail('overmatch-server')}")
        time.sleep(2)


def start_script_clients(client: Machine, server: Machine, scripts: list[str]) -> None:
    """Every client at once, so tanks that each drive at their own building stand in combat
    within seconds of each other. The client machine needs a CPU for each: MEASURED on two CPUs,
    eight loading together, and a fifth beside four that play, outlast the client's own 20 s
    launch watchdog."""
    for k, script in enumerate(scripts, 1):
        client.drive("start-script", str(k), f"{server.private_ip}:{PORT}", drive_price.b64(script + "\n"))
    deadline = time.time() + SLOT_TIMEOUT_S
    waiting = [str(k) for k in range(1, len(scripts) + 1)]
    while waiting:
        for k in list(waiting):
            state = dict(line.split(maxsplit=1) for line in client.drive("script-state", k).splitlines())
            if "slot" in state:
                waiting.remove(k)
                say(f"client {k}: input slot")
            elif state.get("unit") not in ("active", "activating"):
                raise Refused(f"client {k} ended without an input slot:\n{client.tail(f'om-client-{k}')}")
        if waiting and time.time() > deadline:
            raise Refused(f"clients {', '.join(waiting)} had no input slot {SLOT_TIMEOUT_S} s after their start")
        if waiting:
            time.sleep(1)


def drive_report(s: Settings, host: dict[str, str], result: dict, server: Interval, client: Interval,
                 built: str) -> tuple[str, dict]:
    """The workload's readings with what only the machines can say, scrubbed, and its numbers."""
    units = [f"om-client-{k}" for k in range(1, s.clients + 1)]
    machine = {
        "busy_pct": server.core_busy_pct(), "steal_pct": server.steal_pct(),
        "server_cpu_pct": server.cpu_pct("overmatch-server"), "journald_cpu_pct": server.cpu_pct("systemd-journald"),
        "client_machine_busy_pct": client.busy_pct(), "client_cpu_pct": [client.cpu_pct(unit) for unit in units],
    }
    lines = [
        f"recipe: commit {built[:10]} built by `harness.py build`; server {s.server_type} ({host['cpus']} CPUs, "
        f"{host['model']}); client machine {s.client_type}, every client on it",
        drive_price.render(result, machine),
        f"over the observation, from the 1 Hz samplers, MEASURED, % of one core: the server unit "
        f"{machine['server_cpu_pct']:.0f}; journald beside it on the server's CPUs {machine['journald_cpu_pct']:.1f}; "
        f"each client " + ", ".join(f"{cpu:.0f}" for cpu in machine["client_cpu_pct"]) +
        f"; the client machine busy {machine['client_machine_busy_pct']:.0f} % of all its CPUs",
    ]
    return scrub("\n".join(lines)), {"settings": {"server_type": s.server_type, "client_type": s.client_type,
                                                    "commit": built}, "host": host, "machine": machine} | result


def boot_pair(s: Settings, plan: Plan, run_id: str, state: Path) -> tuple[Machine, Machine, dict[str, str]]:
    """Boot both machines and read their clocks; drive runs deliver their archives afterward."""
    public_key = make_key(state)
    groups = {role: create_group(role, run_id, plan.cloud.vpc) for role in ("client", "server")}
    ingress("authorize", groups["server"], {"IpProtocol": "udp", "FromPort": PORT, "ToPort": PORT,
                                            "UserIdGroupPairs": [{"GroupId": groups["client"]}]})
    access = SshAccess(list(groups.values()))
    access.follow()
    orders = [Order(role, kind, groups[role], user_data(role, s, plan, public_key))
              for role, kind in (("server", s.server_type), ("client", s.client_type))]
    machines = server, client = launch(orders, plan.cloud, access, run_id, state)
    wait_booted(machines, delivered=bool(s.workload or s.session_s))
    for machine in machines:
        measure_boot_clock(machine)
        if s.workload or s.session_s:
            machine.copy(str(HERE / "drive-machine.sh"), ":drive-machine.sh")
    return server, client, dict(line.split(maxsplit=1) for line in server.ssh("host").splitlines())


def upload(machines: list[Machine], uploads: dict[str, Path], name: str) -> None:
    for machine in machines:
        started = time.time()
        machine.copy(str(uploads[machine.role]), f":{name}")
        say(f"{machine.role}: {name} uploaded in {time.time() - started:.0f} s")


def measure_drive(s: Settings, plan: Plan, run_id: str, state: Path, out: Path) -> None:
    server, client, host = boot_pair(s, plan, run_id, state)
    upload([server, client], plan.uploads, "archive.tar.gz")
    built = build_record(s.archives)["commit"]
    one_drive(s, s.workload, server, client, host, "archive.tar.gz", plan.archives, built, out)


def measure_session(s: Settings, plan: Plan, drives: list[Drive], run_id: str, state: Path) -> None:
    server, client, host = boot_pair(s, plan, run_id, state)
    for each in {drive.arm.name: drive.arm for drive in drives}.values():
        upload([server, client], each.uploads, f"{each.name}.tar.gz")
    failed, cleanup_failed = [], []
    for index, drive in enumerate(drives, 1):
        where = f"{drive.out.parent.name}/{drive.out.name}"
        say(f"drive {index} of {len(drives)}: {where}, commit {drive.arm.commit[:10]}")
        try:
            one_drive(s, drive.workload, server, client, host, f"{drive.arm.name}.tar.gz", drive.arm.archives,
                      drive.arm.commit, drive.out, drive.round, drive.arm.name)
        except Refused as error:
            failed.append(where)
            say(f"drive {where} FAILED: {error}")
            # Whatever the failed drive left running ends before the next starts.
            for machine, command in ((client, ("stop-clients", str(s.clients))), (server, ("stop-server",))):
                try:
                    machine.drive(*command)
                except Refused as cleanup_error:
                    cleanup_failed.append(f"{where}: {command[0]}: {cleanup_error}")
            if cleanup_failed:
                break  # An unconfirmed stop cannot share the next drive's observation.
    if failed:
        cleanup = "; cleanup failed: " + "; ".join(cleanup_failed) if cleanup_failed else ""
        raise Refused(f"{len(failed)} of {len(drives)} drives failed: {', '.join(failed)}{cleanup}")


def bring_map(workload: dict, machines: tuple[Machine, ...], out: Path) -> None:
    """The played map with the workload's houses, over the delivered build's own on each machine, and kept
    in `out`: the drive's price holds for this map alone."""
    out.mkdir(parents=True, exist_ok=True)
    kept = out / "map.tar.gz"
    with tarfile.open(kept, "w:gz") as pack:
        for name, text in workload["map_files"].items():
            entry = tarfile.TarInfo(f"assets/maps/{workload['map']}/{name}")
            entry.size = len(text.encode())
            pack.addfile(entry, io.BytesIO(text.encode()))
    for machine in machines:
        machine.copy(str(kept), ":map.tar.gz")
        machine.drive("bring-map", "map.tar.gz")


def one_drive(s: Settings, workload: dict, server: Machine, client: Machine, host: dict[str, str], archive: str,
              archives: dict[str, tuple[str, str]], built: str, out: Path,
              round_number: int | None = None, arm_name: str | None = None) -> None:
    """One workload on the pair's machines from the uploaded `archive`: a fresh server process and
    fresh clients, the observation, and its readings, scrubbed, into `out`."""
    for machine in (server, client):
        machine.drive("deliver", archive, archives[machine.role][1].split()[0])
    bring_map(workload, (server, client), out)
    if s.perf:
        say("server: " + server.drive("perf-install", timeout=PERF_INSTALL_TIMEOUT_S).strip().splitlines()[-1])
    # The server reads its script where `drive-machine.sh` writes it.
    levers = drive_price.shell_assignments(drive_price.server_levers(workload, "/var/lib/om-harness/server.ron"))
    server.drive("start-server", drive_price.b64(levers), drive_price.b64(workload["server_script"] + "\n"))
    wait_listening(server)
    server.ssh("sample", "overmatch-server", "systemd-journald")
    profile = {}
    if s.perf:
        profile["threads-before.txt"] = server.drive("threads")
        server.drive("perf-start", str(PERF_HZ))
    start_script_clients(client, server, drive_price.client_scripts(workload, DRIVE_SLACK_S + COLLECT_S))
    client.ssh("sample", *(f"om-client-{k}" for k in range(1, s.clients + 1)))
    # The server is left alone from here: no command reaches it until the observation is over.
    wait = workload["observe_s"] + DRIVE_SLACK_S
    say(f"observing {workload['observe_s']} s; the server's journal is read in {wait} s")
    time.sleep(wait)
    ended = [k for k in range(1, s.clients + 1) if "unit active" not in client.ssh("client-state", str(k))]
    # The observation is over: the server ends, so the journal's read has the machine to itself
    # (one read failed, silently, beside a server still stepping a thousand loose pieces).
    if s.perf:
        server.drive("perf-stop", timeout=180)
        profile["threads-after.txt"] = server.drive("threads")
    client.drive("stop-clients", str(s.clients))
    server.drive("stop-server")
    journal = server.drive_gz("journal-gz", "overmatch-server")
    keep_gz(out, "server.journal", journal)
    if s.perf:
        profile["perf.script"] = server.drive_gz("perf-text-gz")
        profile["perf.symbols"] = server.drive_gz("perf-symbols-gz")
    server_samples, client_samples = server.ssh("samples"), client.ssh("samples")
    try:
        result = drive_price.analyse(journal, workload)
    except drive_price.Invalid as error:
        raise Refused(f"the server's journal does not read as a drive of its workload: {error}") from error
    if ended:
        result["valid"] = False
        result["invalid"].append(f"clients {ended} had ended by the observation's end")
    start, end = result["span_kernel_s"]
    to_client = server.boot_at - client.boot_at
    text, results = drive_report(s, host, result, interval(samples(server_samples), start, end),
                                 interval(samples(client_samples), start + to_client, end + to_client), built)
    # session-read pairs recorded round_number/arm_name; folder names may be offset by old runs.
    if round_number is not None:
        results.update(round=round_number, arm=arm_name)
    print(text, flush=True)
    keep(out, text, results)
    # The tick rows are kept for every drive: drives of one server-driven workload step one
    # world, so two of them are compared tick by tick.
    for name, text in (profile | {"ticks.json": tick_record(journal)}).items():
        keep_gz(out, name, text)
    if not result["valid"]:
        raise Refused("invalid drive: " + "; ".join(result["invalid"]))


def tick_record(journal: str) -> str:
    """What places a profile's samples on the recorder's clock and inside a tick, and what the world
    held each second: each stats line's monotonic stamp and recorder time, its tick rows, its named
    constructions (`targets`) and its loose-piece records (`pieces`). Six decimals: a tick is placed
    to the microsecond, and a longer fraction's digits read as an account number to the scrub; so
    would a piece's entity bits, so each piece is renumbered by first appearance, one number per
    piece across the lines."""
    numbers: dict[int, int] = {}

    def renumbered(records: list[dict]) -> list[dict]:
        return [record | {"piece": numbers.setdefault(record["piece"], len(numbers))} for record in records]

    lines = []
    for stamp, row in drive_price.stats_rows(journal):
        load = row.get("loadtest")
        if load is None or load["elapsed_s"] is None:
            continue
        pieces = load["pieces"]
        lines.append({"stamp_s": stamp, "elapsed_s": load["elapsed_s"], "ticks": load["ticks"],
                      "targets": load["targets"],
                      "pieces": pieces | {key: renumbered(pieces[key]) for key in ("records", "episodes")}})
    return json.dumps(rounded(lines, 6))


# ---------------------------------------------------------------------------------------- build

BUILDER_BOOT = """#!/bin/bash
shutdown -h +{cap_min}
install -d -m 700 -o ubuntu -g ubuntu /home/ubuntu/.ssh
printf '%s\\n' {key} >>/home/ubuntu/.ssh/authorized_keys
chown ubuntu:ubuntu /home/ubuntu/.ssh/authorized_keys
chmod 600 /home/ubuntu/.ssh/authorized_keys
"""
# Left out of a build's sources: Blender sources (the release prunes them), agent notes, the
# backend's own code beside the contract files the crate embeds.
UNBUILT = (".agents/", ".claude/", ".github/", "upstream/")


def server_assets(destination: Path) -> None:
    done = subprocess.run(["bash", "scripts/ci/server-assets.sh", str(destination)], cwd=ROOT, capture_output=True, text=True)
    if done.returncode != 0:
        raise Refused(f"server asset allowlist failed: {done.stderr.strip() or done.stdout.strip()}")


def source_archive(state: Path) -> tuple[Path, str]:
    """This checkout's commit as one archive of its tracked files, and the commit. Refused with
    uncommitted changes, or where an asset is still its LFS pointer."""
    if git("status", "--porcelain").strip():
        raise Refused("the checkout has uncommitted changes: a build is a commit's; commit first")
    commit = git("rev-parse", "HEAD").strip()
    tracked = [name for name in git("ls-files", "-z").split("\0") if name]
    packed = [name for name in tracked if not name.endswith((".blend", ".blend1")) and not name.startswith(UNBUILT)
              and (not name.startswith("backend/") or name.startswith("backend/contract/"))]
    for name in packed:
        if name.startswith("assets/"):
            with (ROOT / name).open("rb") as file:
                if file.read(24).startswith(b"version https://git-lfs"):
                    raise Refused(f"{name} is an LFS pointer in this checkout: run `git lfs pull` first")
    archive = state / "src.tar.gz"
    with tarfile.open(archive, "w:gz", compresslevel=1) as tar:
        for name in packed:
            tar.add(ROOT / name, arcname=name, recursive=False)
        listing = state / "server-assets.txt"
        server_assets(listing)
        tar.add(listing, arcname="server-assets.txt")
    return archive, commit


def wait_ssh(machine: Machine) -> None:
    """Until the builder answers SSH; one reboot after a boot without a network (REACH_TIMEOUT_S)."""
    reach_by = machine.launched_at + REACH_TIMEOUT_S
    while machine.shell("true", 30).returncode != 0:
        if time.time() > reach_by:
            if machine.rebooted:
                raise Refused("the builder never answered SSH, after its launch or after a reboot; run again")
            aws("ec2", "reboot-instances", "--instance-ids", machine.instance_id)
            machine.rebooted, reach_by = True, time.time() + REACH_TIMEOUT_S
            say(f"builder: no SSH {REACH_TIMEOUT_S} s after launch, a boot without a network; rebooted it")
        time.sleep(3)


def read_checksums(builder: Machine) -> dict[str, str]:
    checksums = builder.shell("cat out/SHA256SUMS")
    if checksums.returncode != 0:
        raise Refused(f"cannot read builder checksums, exit {checksums.returncode}: {checksums.stderr.strip()[-300:]}")
    try:
        sums = dict(reversed(line.split()) for line in checksums.stdout.splitlines())
    except ValueError as error:
        raise Refused("builder checksum file is malformed: wants SHA256 and archive name per line") from error
    if any(not re.fullmatch(r"[0-9a-f]{64}", sums.get(name, "")) for name in ARCHIVES.values()):
        raise Refused("builder checksum file lacks a SHA256 for each server and client archive")
    return sums


def poll_build(builder: Machine) -> None:
    """A detached build has a wall deadline even when every SSH poll fails."""
    deadline, last, failure, printed = time.time() + BUILD_TIMEOUT_S, "", None, None
    while True:
        time.sleep(30)
        if time.time() > deadline:
            raise Refused(f"the build was not done {BUILD_TIMEOUT_S} s after its start; last line: {last[:300]}"
                          + (f"; its last poll failed: {failure}" if failure else ""))
        try:
            seen = builder.shell("cat build.status 2>/dev/null; echo ---; tail -n 1 build.log",
                                 timeout=max(1, min(120, math.ceil(deadline - time.time()))))
            failure = f"exit {seen.returncode}: {seen.stderr.strip()[-300:]}" if seen.returncode else None
        except Refused as error:
            failure = str(error)
        if failure is not None:
            if failure != printed:
                say(f"builder: a build poll failed, {failure}")
                printed = failure
            continue  # The detached build runs until the deadline even without SSH.
        printed = None
        status, _, tail = seen.stdout.partition("---\n")
        if tail.strip() != last:
            last = tail.strip()
            say(f"builder: {last[:160]}")
        if status.strip():
            if status.strip() != "0":
                raise Refused(f"the build failed:\n{builder.shell('tail -n 40 build.log').stdout}")
            break


def build(kind: str, server_build: str, place: Cloud, run_id: str, state: Path, out: Path) -> None:
    source, commit = source_archive(state)
    say(f"build: commit {commit[:10]}, sources {source.stat().st_size / 1e6:.0f} MB")
    public_key = make_key(state)
    group = create_group("builder", run_id, place.vpc)
    access = SshAccess([group])
    access.follow()
    boot = BUILDER_BOOT.format(cap_min=math.ceil((BUILD_TIMEOUT_S + BOOT_TIMEOUT_S + COLLECT_S) / 60),
                               key=shlex.quote(public_key))
    builder, = launch([Order("builder", kind, group, boot, {"VolumeSize": BUILDER_DISK_GB})], place, access, run_id, state)
    wait_ssh(builder)
    started = time.time()
    builder.copy(str(source), ":src.tar.gz")
    builder.copy(str(HERE / "build-remote.sh"), ":build-remote.sh")
    say(f"builder: sources uploaded in {time.time() - started:.0f} s")
    # Detached: a dropped SSH session must not end an hour's build.
    done = builder.shell(f"nohup sh -c 'bash build-remote.sh {server_build} >build.log 2>&1; echo $? >build.status' "
                         ">/dev/null 2>&1 </dev/null &")
    if done.returncode != 0:
        raise Refused(f"the build did not start: {done.stderr.strip()[-300:]}")
    poll_build(builder)
    say(f"builder: built in {time.time() - started:.0f} s")
    out.mkdir(parents=True, exist_ok=True)
    sums = read_checksums(builder)
    for name in ARCHIVES.values():
        builder.copy(f":out/{name}", str(out / name))
        if sha256(out / name) != sums.get(name):
            raise Refused(f"{name} arrived with another checksum than the builder's")
    (out / "build.json").write_text(json.dumps({"commit": commit, "builder_type": kind, "server": server_build,
                                                "sha256": {name: sums[name] for name in ARCHIVES.values()}}, indent=1) + "\n")
    say(f"build: archives of commit {commit[:10]} in {out}")


# ------------------------------------------------------------------------------------- teardown

HARNESS_KINDS = ("instances", "volumes", "network interfaces", "security groups", "key pairs")


def proof() -> dict[str, int]:
    """Region-wide counts of what is tagged for this harness, and for reference of everything live."""
    tagged = harness_filters(None)
    return {
        "instances": len(live_instances(*tagged)),
        "volumes": len(aws("ec2", "describe-volumes", "--filters", *tagged)["Volumes"]),
        "network interfaces": len(aws("ec2", "describe-network-interfaces", "--filters", *tagged)["NetworkInterfaces"]),
        "security groups": len(aws("ec2", "describe-security-groups", "--filters", *tagged)["SecurityGroups"]),
        "key pairs": len(aws("ec2", "describe-key-pairs", "--filters", *tagged)["KeyPairs"]),
        "live instances, any tag": len(live_instances()),
        "volumes, any tag": len(aws("ec2", "describe-volumes")["Volumes"]),
    }


def proof_line(counts: dict[str, int]) -> str:
    return ", ".join(f"{kind} {n}" for kind, n in counts.items())


SIGNALS = (signal.SIGINT, signal.SIGTERM, signal.SIGHUP)


def teardown(run_id: str | None) -> bool:
    """Terminate, then delete, the run's harness resources (every run's without an id), then prove
    region-wide that no harness resource is left. True when none is. Signals wait until it returns."""
    previous = {signum: signal.signal(signum, signal.SIG_IGN) for signum in SIGNALS}
    try:
        return remove_and_prove(run_id)
    finally:
        for signum, handler in previous.items():
            signal.signal(signum, handler)


def terminate(ids: list[str]) -> None:
    """End these machines and wait until none is live: they hold quota and security groups until then."""
    if not ids:
        return
    aws("ec2", "terminate-instances", "--instance-ids", *ids)
    deadline = time.time() + 600
    while live_instances(f"Name=instance-id,Values={','.join(ids)}"):
        if time.time() > deadline:
            raise Refused("the machines were not terminated 600 s after the request")
        time.sleep(3)


def remove_and_prove(run_id: str | None) -> bool:
    filters = harness_filters(run_id)
    try:
        ids = [i["InstanceId"] for i in live_instances(*filters)]
        terminate(ids)
        say(f"teardown: {len(ids)} machines terminated")
        groups = aws("ec2", "describe-security-groups", "--filters", *filters)["SecurityGroups"]
        # The server group's game rule names the client group, so the server group goes first.
        groups.sort(key=lambda g: {t["Key"]: t["Value"] for t in g.get("Tags", [])}.get("Role") != "server")
        for group in groups:
            deadline = time.time() + 180
            while True:
                try:
                    aws("ec2", "delete-security-group", "--group-id", group["GroupId"])
                    break
                except AwsError as error:  # a terminated machine's interface can hold it for a while
                    if error.code != "DependencyViolation" or time.time() > deadline:
                        raise
                    time.sleep(5)
        say(f"teardown: {len(groups)} security groups deleted")
    except Refused as error:
        say(f"teardown: {error}")
    deadline = time.time() + 180
    while True:
        try:
            counts = proof()
        except Refused as error:
            say(f"teardown: no proof ({error}); HARNESS RESOURCES MAY BE LEFT: run scripts/aws/harness.py teardown")
            return False
        clean = not any(counts[kind] for kind in HARNESS_KINDS)
        if clean or time.time() > deadline:  # a terminated machine's volume can take a while to go
            break
        time.sleep(5)
    say(f"proof, region-wide, tagged Purpose=harness: {proof_line(counts)}")
    if not clean:
        say("HARNESS RESOURCES ARE LEFT: run scripts/aws/harness.py teardown")
    return clean


def interrupted(signum, _frame):
    raise Interrupted(f"interrupted by signal {signum}")


def cmd_run(s: Settings, out: Path) -> int:
    plan = preflight(s)
    return with_teardown(
        lambda run_id, state: measure(s, plan, run_id, state, out),
        f"{s.server_type} server, {s.client_type} client machine, {s.bots} bots, {s.clients} clients, "
        f"{WINDOWS} windows of {s.window_s} s, cap {cap_min(s)} min")


def cmd_drive(s: Settings, out: Path) -> int:
    plan = preflight_drive(s)
    return with_teardown(
        lambda run_id, state: measure_drive(s, plan, run_id, state, out),
        f"drive, {s.server_type} server, {s.client_type} client machine, {s.clients} clients, "
        f"{s.workload['bots']} scripted server tanks, {s.workload['observe_s']} s observed, cap {cap_min(s)} min")


def cmd_session(s: Settings, drives: list[Drive]) -> int:
    plan = preflight_session(s, drives)
    return with_teardown(
        lambda run_id, state: measure_session(s, plan, drives, run_id, state),
        f"session, {s.server_type} server, {s.client_type} client machine, {len(drives)} drives, cap {cap_min(s)} min")


def cmd_build(kind: str, server_build: str, out: Path) -> int:
    aws("sts", "get-caller-identity")
    place = cloud([kind])
    return with_teardown(lambda run_id, state: build(kind, server_build, place, run_id, state, out),
                         f"build on one {kind}, the server {server_build}")


def writable(out: Path) -> None:
    try:
        out.mkdir(parents=True, exist_ok=True)
        probe = out / f".writable-{secrets.token_hex(4)}"
        probe.write_text("")
        probe.unlink()
    except OSError as error:
        raise Refused(f"--out {out} is not a writable folder: {error.strerror or error}") from error


def discard(state: Path) -> None:
    """A proven teardown's run folder goes, the private key first, so a deletion that fails partway
    never leaves the key behind."""
    try:
        # A run refused before it launched anything made no key.
        (state / "key").unlink(missing_ok=True)
        shutil.rmtree(state)
    except OSError as error:
        say(f"run folder not deleted ({error}): delete {state} by hand")


def with_teardown(work, what: str) -> int:
    """`work(run_id, state)` under the run's log and signals, then teardown and its proof, always;
    then the run's folder goes, unless the proof failed."""
    run_id = time.strftime("%Y%m%dt%H%M%Sz", time.gmtime()) + "-" + secrets.token_hex(2)
    base = Path(os.environ.get("TMPDIR") or "/tmp") / "overmatch-aws-harness"
    base.mkdir(mode=0o700, parents=True, exist_ok=True)
    state = base / run_id
    state.mkdir(mode=0o700)
    write_private(state / "run.log", "")
    LOG[:] = [state / "run.log"]
    say(f"run {run_id}: {what}; state in {state}")
    previous = {signum: signal.signal(signum, interrupted) for signum in SIGNALS}
    status = 1
    try:
        work(run_id, state)
        status = 0
    except (Refused, Interrupted) as error:
        say(f"FAILED: {error}")
    except Exception:
        say(f"FAILED, a harness bug:\n{traceback.format_exc()}")
    finally:
        for signum in SIGNALS:
            signal.signal(signum, signal.SIG_IGN)
        clean = teardown(run_id)
        LOG.clear()
        if clean:
            discard(state)
        else:
            say(f"state kept in {state}: its key and ids reach what may be left; delete it once "
                "scripts/aws/harness.py teardown proves clean")
        for signum, handler in previous.items():
            signal.signal(signum, handler)
    return status if clean else 3


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest="cmd", required=True)
    run = sub.add_parser("run", help="one measured run")
    run.add_argument("--tag", required=True, type=release_tag, help="the release, e.g. v0.7.0-alpha.18")
    run.add_argument("--server-type", required=True, type=machine_type)
    run.add_argument("--client-type", required=True, type=machine_type)
    run.add_argument("--bots", required=True, type=count(0))
    run.add_argument("--clients", required=True, type=count(1), help="combat opens only on a connected client")
    run.add_argument("--window-s", required=True, type=count(10), help="one stats window, seconds")
    run.add_argument("--out", required=True, type=Path, help="where the report, its numbers and the journals go")
    drive = sub.add_parser("drive", help="one priced drive workload on a build's archives")
    drive.add_argument("--archives", required=True, type=Path, help="the folder a `build` filled")
    drive.add_argument("--server-type", required=True, type=machine_type)
    drive.add_argument("--client-type", required=True, type=machine_type)
    drive.add_argument("--workload", required=True, type=Path, help="scripts/aws/drive/<name>.json")
    drive.add_argument("--trajectory", type=count(0), default=0,
                       help="which of the workload's `nudges_m` (default 0, unnudged); a session drives all")
    drive.add_argument("--out", required=True, type=Path,
                       help="where the report, its numbers, the journal, tick rows and profile go")
    drive.add_argument("--perf", action="store_true",
                       help="record a sampling profile of the server machine (a `build --profiled` server)")
    session = sub.add_parser("session", help="several builds on several drive workloads, on one pair of machines")
    session.add_argument("--arm", required=True, action="append", help="NAME=FOLDER, a name and a `build`'s folder")
    session.add_argument("--workload", required=True, action="append", type=Path)
    session.add_argument("--rounds", required=True, type=count(1), help="drives of each arm on each workload")
    session.add_argument("--server-type", required=True, type=machine_type)
    session.add_argument("--client-type", required=True, type=machine_type)
    session.add_argument("--out", required=True, type=Path, help="OUT/<workload>/<arm>-<n>/ keeps each drive")
    build_ = sub.add_parser("build", help="this checkout's commit as server and client archives")
    build_.add_argument("--builder-type", required=True, type=machine_type)
    build_.add_argument("--out", required=True, type=Path, help="where the archives and build.json go")
    build_.add_argument("--profiled", action="store_const", const="profiled", default="release", dest="server_build",
                        help="the server with symbols and frame pointers, for `drive --perf`")
    sub.add_parser("teardown", help="remove every harness resource, then prove none is left")
    args = parser.parse_args(argv)
    try:
        if args.cmd == "teardown":
            return 0 if teardown(None) else 3
        writable(args.out)
        if args.cmd == "build":
            return cmd_build(args.builder_type, args.server_build, args.out)
        if args.cmd == "session":
            try:
                workloads = [each for path in args.workload
                             for each in drive_price.trajectories(path.stem, drive_price.load(path))]
            except drive_price.Invalid as error:
                raise Refused(str(error)) from error
            arms = [arm(text) for text in args.arm]
            if len({each.name for each in arms}) != len(arms) or len({name for name, _ in workloads}) != len(workloads):
                raise Refused("a session names each arm and each workload once")
            if len({workload["clients"] for _, workload in workloads}) != 1:
                raise Refused("a session's workloads share one count of clients")
            drives = session_drives(arms, workloads, args.rounds, args.out)
            # Resolution: an arm's two uploads, and a drive's delivery, start and journal read.
            span = len(arms) * 600 + sum(SLOT_TIMEOUT_S + drive.workload["observe_s"] + DRIVE_SLACK_S + 180
                                         for drive in drives)
            workload = workloads[0][1]
            return cmd_session(Settings("", args.server_type, args.client_type, 0, workload["clients"],
                                        1, session_s=span), drives)
        if args.cmd == "drive":
            try:
                workload = drive_price.trajectory(drive_price.load(args.workload), args.trajectory)
            except drive_price.Invalid as error:
                raise Refused(str(error)) from error
            return cmd_drive(Settings("", args.server_type, args.client_type, 0, workload["clients"], 1,
                                      workload, args.archives, args.perf), args.out)
        return cmd_run(Settings(args.tag, args.server_type, args.client_type, args.bots, args.clients, args.window_s),
                       args.out)
    except Refused as error:
        say(f"refused: {error}")
        return 1


if __name__ == "__main__":
    sys.exit(main())
