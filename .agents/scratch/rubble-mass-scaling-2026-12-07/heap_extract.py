"""The heap runs' SOFTRUN records as JSONL, from the probe's log:
python3 heap_extract.py LOG OUT.jsonl

Every field is kept as the probe printed it, but the throw step's pair list, which is reduced to its
eight hardest pairs by step impulse so each file stays under 1 MB."""
import json
import sys

sys.path.insert(0, '.agents/scratch/track-contact-slice-2-2026-12-05')
from probe_table import load  # noqa: E402

rows = load(sys.argv[1])
with open(sys.argv[2], 'w') as out:
    for row in sorted(rows, key=lambda r: (r['case'], r['seed'])):
        throw = row.get('throw')
        if throw:
            throw['pairs'] = sorted(throw['pairs'], key=lambda p: -p['step_n'])[:8]
        out.write(json.dumps(row) + '\n')
print(len(rows), 'records')
