"""Added and removed lines, production against test, per commit range (renames followed)."""
import difflib
import re
import subprocess
import sys

ROOT = "."  # the bay root


def git(*args):
    return subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True).stdout


def show(rev, path):
    if path is None:
        return ""
    return git("show", f"{rev}:{path}")


TEST_FILE = re.compile(r"(^|/)(tests?\.rs|tests/|headless_test|.*_tests?\.rs)")


def split(path, text):
    """(production lines, test lines)."""
    lines = text.splitlines()
    if path is None:
        return [], []
    if (path.startswith(("src/tests/", "src/headless_test")) or path.endswith("/tests.rs")
            or "/tests/" in path
            or path in ("src/track/drive_fixture.rs", "src/track/sim/cost_probe.rs",
                        "src/track_sandbox/bed.rs")):
        return [], lines
    for i, line in enumerate(lines):
        if line.strip() == "#[cfg(test)]" and i + 1 < len(lines) and re.match(r"\s*(pub(\(\w+\))? )?mod \w+", lines[i + 1]):
            return lines[:i], lines[i:]
    return lines, []


def count(a, b):
    add = rem = 0
    for d in difflib.unified_diff(a, b, lineterm="", n=0):
        if d.startswith("+++") or d.startswith("---") or d.startswith("@@"):
            continue
        if d.startswith("+"):
            add += 1
        elif d.startswith("-"):
            rem += 1
    return add, rem


def measure(base, tip):
    pairs = []
    for line in git("diff", "--name-status", "-M", base, tip, "--", "src", "scripts").splitlines():
        parts = line.split("\t")
        status = parts[0]
        if status.startswith("R"):
            pairs.append((parts[1], parts[2]))
        elif status == "A":
            pairs.append((None, parts[1]))
        elif status == "D":
            pairs.append((parts[1], None))
        else:
            pairs.append((parts[1], parts[1]))
    totals = {"prod": [0, 0], "test": [0, 0]}
    for old, new in pairs:
        po, to = split(old, show(base, old))
        pn, tn = split(new, show(tip, new))
        for key, a, b in (("prod", po, pn), ("test", to, tn)):
            add, rem = count(a, b)
            totals[key][0] += add
            totals[key][1] += rem
    return totals


if __name__ == "__main__":
    for base, tip, label in [
        ("561d6605e", "5a9e560f8", "tripwires"),
        ("5a9e560f8", "6f318a78c", "move"),
        ("6f318a78c", "535ff168d", "core cut"),
        ("535ff168d", "704cbf122", "sandbox"),
        ("704cbf122", "35fe1001e", "pass moves"),
        ("35fe1001e", "8e189ac07", "prose"),
        ("580a42da5", "8f3f12075", "lens round 1"),
        ("6f318a78c", "8e189ac07", "slice without tripwires and move"),
        ("6f318a78c", "8f3f12075", "slice without tripwires and move, round 1 included"),
        ("561d6605e", "8f3f12075", "slice, round 1 included"),
    ]:
        t = measure(base, tip)
        print(f"{label}: production +{t['prod'][0]} -{t['prod'][1]}; tests +{t['test'][0]} -{t['test'][1]}")
