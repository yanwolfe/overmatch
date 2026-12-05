import re, difflib, sys
A = re.compile(r"\x1b\[[0-9;]*m")
def ls(p):
    out=[]
    for l in open(p, errors="replace"):
        l=A.sub("", l.rstrip())
        if re.search(r"\d{4}-\d\d-\d\dT", l) or "filtered out" in l or "running for over" in l or l.startswith("thread '"):
            continue
        out.append(l)
    return out
a_lab, b_lab = sys.argv[1], sys.argv[2]
for name in sys.argv[3:]:
    a, b = ls(f"tmp/compare/{a_lab}-{name}.log"), ls(f"tmp/compare/{b_lab}-{name}.log")
    d = [x for x in difflib.unified_diff(a, b, lineterm="", n=0) if not x.startswith(("@@","---","+++"))]
    print(f"{a_lab} -> {b_lab} {name}: {len(a)}/{len(b)} lines, differing {len(d)}")
    for x in d[:20]:
        print("  ", x[:300])
