import sys, os
sys.path.insert(0, os.path.dirname(__file__))
from load import load

T = load(sys.argv[1])
every = int(sys.argv[2]) if len(sys.argv) > 2 else 32
for e, rs in T.items():
    print('tank', e, rs[0]['pos'])
    for r in rs[::every]:
        print(f"t={r['t']:6.2f} d={r['d']:6.2f} lv={r['lv']} cmd={r['cmd'][0]:.2f} belt={r['belt']} g={r['gear']} rev={r['rev']} rpm={r['rpm']:.0f} clr={r['clear']:.3f} ypr={r['ypr']} nh={len(r['hull'])} p0={r['chain'][0]['n'] if r['chain'] else 0}")
