"""keys.py DRIVE_DIR: the shape of one drive's kept rows (the tick row's keys, a stats line's
targets and piece records), to read the fields by name. Game state only."""

import sys
from pathlib import Path

import capread as c


def shape(value, depth=0):
    if isinstance(value, dict):
        return {k: shape(v, depth + 1) for k, v in value.items()} if depth < 3 else "{...}"
    if isinstance(value, list):
        return [shape(value[0], depth + 1)] if value else []
    return type(value).__name__


d = c.Drive(Path(sys.argv[1]))
row = max(d.rows, key=lambda r: r["awake"])
print("tick row:", shape(row))
line = d.lines[len(d.lines) // 2]
print("line keys:", list(line))
print("target:", line["targets"][0] if line["targets"] else None)
print("pieces keys:", list(line["pieces"]))
for key in ("records", "episodes"):
    print(key, line["pieces"][key][:2])
print("results keys:", list(d.result))
