"""Whether two runs of one start are the same game state (the game's environment destruction model,
game state only): every decimal number of each probe line and each trace line, in order. Ticks and
entity indices, integers, are each run's own and are not compared; the audit's lines (`audit`,
`removed`, `retired`) exist only in a build that has it and are skipped.

python3 read_same.py <probe a> <probe b> <trace a> <trace b>
"""
import re
import sys

DECIMAL = re.compile(r'-?\d+\.\d+(?:e-?\d+)?')
AUDIT = ('"audit"', '"removed"', '"retired"')


def decimals(path):
    return [DECIMAL.findall(line) for line in open(path) if not any(k in line for k in AUDIT)]


for kind, a, b in (('probe', sys.argv[1], sys.argv[2]), ('trace', sys.argv[3], sys.argv[4])):
    x, y = decimals(a), decimals(b)
    differ = sum(1 for p, q in zip(x, y) if p != q) + abs(len(x) - len(y))
    print(f'{kind}: lines {len(x)} and {len(y)}, decimals {sum(map(len, x))}, lines that differ {differ}')
