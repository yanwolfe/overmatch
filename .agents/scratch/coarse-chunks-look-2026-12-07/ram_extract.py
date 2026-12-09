"""The ram check's record, cut from a server log (the game's destruction model, game state only):

python3 ram_extract.py <server log> > ram-<label>.jsonl

One line per `server_stats` line once the recorder runs: `elapsed_s`, the recorder's census of
house_0026 (`target`: chunks, fallen, awake, sleeping, frozen loose pieces), the server's
cumulative `construction` counts, its `debris` (live, sleeping, frozen loose pieces) and the
period's ticks as [tick, x, z, forward_m_s, tick_us, physics_us] of the one tank."""
import json
import sys

for line in open(sys.argv[1], errors='replace'):
    if not line.startswith('server_stats '):
        continue
    d = json.loads(line.split(' ', 1)[1])
    load = d.get('loadtest')
    if not load or load.get('elapsed_s') is None:
        continue
    ticks = []
    for t in load['ticks']:
        tank = t['tanks_at'][0]
        ticks.append([t['tick'], round(tank['at_m'][0], 3), round(tank['at_m'][2], 3),
                      round(tank['forward_m_s'], 3), round(t['tick_us']), round(t['physics_us'])])
    print(json.dumps({'elapsed_s': round(load['elapsed_s'], 3), 'target': load['targets'][0],
                      'construction': d['construction'], 'debris': d['debris'], 'ticks': ticks},
                     separators=(',', ':')))
