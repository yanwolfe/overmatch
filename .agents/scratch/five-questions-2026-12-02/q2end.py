"""q2end.py DRIVE_DIR... : each hall drive's targets at its last tick line (falls, frozen pieces,
chunks standing, sleeping pieces), and the tick of its first line with a fall. Game state only."""

import gzip
import json
import sys
from pathlib import Path

for folder in sys.argv[1:]:
    lines = json.load(gzip.open(Path(folder) / "ticks.json.gz", "rt"))
    first = next(line["ticks"][0]["tick"] for line in lines if any(t["falls"] for t in line["targets"]))
    end = lines[-1]
    print(f"{Path(folder).parent.name}/{Path(folder).name}: first fall line at tick {first}; last tick "
          f"{end['ticks'][-1]['tick']}: "
          + "; ".join(f"{t['id']} falls {t['falls']} frozen {t['frozen']} chunks {t['chunks']} sleeping {t['sleeping']}"
                      for t in end["targets"]))
