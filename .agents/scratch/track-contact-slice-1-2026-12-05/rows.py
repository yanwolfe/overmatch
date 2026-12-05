import re
import subprocess

ROOT = "."  # the bay root
BASE = "561d6605e"
out = subprocess.run(["git", "diff", "--name-only", "-M", BASE], cwd=ROOT, capture_output=True, text=True).stdout
changed = set(out.split())
# also old paths of moved files
out2 = subprocess.run(["git", "diff", "--name-status", "-M", BASE], cwd=ROOT, capture_output=True, text=True).stdout
for line in out2.splitlines():
    parts = line.split("\t")
    if parts[0].startswith("R"):
        changed.add(parts[1])
        changed.add(parts[2])
changed |= {"src/headless_test.rs", ".agents/docs/design/track-model/track-contact.md", "src/net/physics.rs"}
backlog = open(f"{ROOT}/.agents/lenses/backlog.md").read()
for line in backlog.splitlines():
    if not line.startswith("| ") or line.startswith("| id") or line.startswith("|---"):
        continue
    files = set(re.findall(r"`((?:src|scripts|assets|tools|\.agents)/[^`:]+?)(?:::[^`]*)?`", line))
    hit = sorted(f for f in files if f in changed or any(c.startswith(f.rstrip("/") + "/") for c in changed))
    if hit:
        rid = line.split("|")[1].strip()
        print(rid, hit)
