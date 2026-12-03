"""make_workloads.py: the three workloads this re-run adds beside `scripts/aws/drive/`, written into
`workloads/`. Game state only.

- `e4x-shuttle-30-fell-6`: the earlier reports' off-plan workload by their recipe,
  `e4-shuttle-30-fell-3` with `e1-fell-6`'s six houses in its one event.
- `plain-rest-1` and `plain-drive-1`: one client's tank on open ground for 60 s, at the first spawn
  pose of `e4-shuttle-2`, its turret sweeping as in every workload here; `Idle` (never drives) or
  `e4-shuttle-2`'s shuttle. Nothing is felled; the event names `e4-shuttle-2`'s three houses far
  past the observation so the recorder reads them.
"""

import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
DRIVE = ROOT / "scripts" / "aws" / "drive"
OUT = Path(__file__).resolve().parent / "workloads"


def load(name: str) -> dict:
    return json.loads((DRIVE / f"{name}.json").read_text())


def write(name: str, workload: dict) -> None:
    (OUT / f"{name}.json").write_text(json.dumps(workload, indent=2) + "\n")


def main() -> None:
    OUT.mkdir(exist_ok=True)
    e4x = load("e4-shuttle-30-fell-3")
    e1 = load("e1-fell-6")
    e4x["what"] = ("off-plan, the six-house pile beside the target match: e4-shuttle-30's 30 tanks while "
                   "e1-fell-6's six village houses, 650 m away, are felled at once at 10 s")
    e4x["events"] = e1["events"]
    write("e4x-shuttle-30-fell-6", e4x)

    two = load("e4-shuttle-2")
    first_pose = re.search(r"spawn_poses: \[(\(at: \([^)]*\), rot: \([^)]*\)\))", two["server_script"])[1]
    script = re.sub(r"spawn_poses: \[.*\]\)$", f"spawn_poses: [{first_pose}])", two["server_script"])
    for name, drive, what in (
        ("plain-rest-1", "Idle", "one tank at rest: never drives"),
        ("plain-drive-1", "Shuttle(reach_m: 20, hold_m_s: 4.17)", "one tank shuttles 20 m out and back at 15 km/h"),
    ):
        write(name, {
            "what": f"plain driving, {what}, its turret sweeping, on open ground 117 m or more from any map "
                    "object for 60 s, nothing felled",
            "clients": 1,
            "bots": 0,
            "server_script": re.sub(r"drive: Shuttle\([^)]*\)", f"drive: {drive}", script),
            "events": two["events"],
            "expect_falls": False,
            "observe_s": 60,
        })


if __name__ == "__main__":
    main()
