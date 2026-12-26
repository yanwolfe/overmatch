"""Sizes read off scans, models and drawings. One command per step, in the order they are used:

    bl.sh measure.py <command> [names] --settings S.toml --sources DIR --out DIR

import   each model file to triangles (DIR/<name>.npz)
look     the raw model from four sides: read `nose_deg` and `metres_per_unit` off it
wheels   where the wheels stand in the raw model: read `guess` off the best line
frame    circles fitted to every tyre: true scale, level across, origin, and how far each axle gap is off
planes   each plate's angle, and how far six patches of it disagree. A level plate gives `pitch` and `roll`: right when it then reads 0
edges    where plates end, where two plates meet, and the lengths between
circles  round things: ring, idler, sprocket
widths   a part's width at stations along the tank: a warped scan shows here
turn     how far a scan's turret is turned
slices   the turret cut level at set heights: widths, how far the scans differ, and a picture; --drawing lays a sheet under it
audit    how clean a mesh is: loose pieces, open edges, doubled triangles
sheet    a drawing: --circle x y r gives a drawn circle's centre and its two diameters, --row / --col the ink along a line

`names` are sources from the settings; none means all. Our own part can be one, to be measured like the rest:
`file = "hull.blend:Tank"` and `true_size = true`. Printed sizes are millimetres and degrees, MEASURED on the scaled model.
"""
import sys
from pathlib import Path
sys.dont_write_bytecode = True; sys.path.insert(0, str(Path(__file__).resolve().parent))
from tanklib import *

say = lambda *a: print('#', *a, flush=True)


def do_import(t, names, a):
    for k in names:
        clear(); f = str(t.files / t.sources[k]['file']); ours(f, bpy.context.scene.collection) if '.blend:' in f else bpy.ops.import_scene.gltf(filepath=f, merge_vertices=False); bpy.context.view_layer.update(); V, T, M, mats, off = [], [], [], [], 0
        for o in [o for o in bpy.data.objects if o.type == 'MESH']:
            me = o.data; n = len(me.vertices); co = np.empty(n * 3, np.float32); me.vertices.foreach_get('co', co); W = np.array(o.matrix_world); V.append(co.reshape(-1, 3) @ W[:3, :3].T + W[:3, 3])
            me.calc_loop_triangles(); m = len(me.loop_triangles); x = np.empty(m * 3, np.int32); me.loop_triangles.foreach_get('vertices', x); T.append(x.reshape(-1, 3) + off); off += n
            x = np.empty(m, np.int32); me.loop_triangles.foreach_get('material_index', x); M.append(x + len(mats)); mats += [q.name if q else '' for q in me.materials] or ['']
        V = np.concatenate(V).astype(np.float64); T = np.concatenate(T); np.savez(t.out / f'{k}.npz', V=V, T=T, M=np.concatenate(M), mats=np.array(mats)); say(k, len(T), 'triangles, file units from', V.min(0), 'to', V.max(0))


def do_look(t, names, a):
    for k in names:
        clear(); V, T, M, _ = t.raw(k); mesh(k, V, T, (.6, .62, .6)); lo, hi = np.percentile(V, .02, 0), np.percentile(V, 99.98, 0); c, w = (lo + hi) / 2, (hi - lo).max() * 1.4; workbench((1400, 1000))
        for v, d, up in (('from_plus_x', (1, 0, 0), (0, 0, 1)), ('from_minus_y', (0, -1, 0), (0, 0, 1)), ('from_above', (0, 0, 1), (0, 1, 0)), ('three_quarter', (1, -1, .6), (0, 0, 1))): shot(camera(v, c, d, w, up), t.out / f'look_{k}_{v}.png')


def do_wheels(t, names, a):
    lo_r, hi_r = t.radius * .87, t.radius * 1.16; w = t.s['wheels']['tyre_width'] / 1000; sep = .6 * -np.diff(t.axles).max() * len(t.axles) / t.row
    for k in [k for k in names if k in t.others]:
        V, T, _, _ = t.raw(k); V = V @ t.rough(k).T; P, N, A = facets(*tri(V, T)); lo, hi = np.percentile(P, [.5, 99.5], 0); q = (np.abs(N[:, 0]) < .5) & (P[:, 2] < lo[2] + 1.8); P, N, A = P[q], N[q], A[q]; N2 = N[:, 1:] / np.linalg.norm(N[:, 1:], axis=1)[:, None]; best = []
        for x in np.arange(lo[0], hi[0], w * 2 / 3):
            i = np.abs(P[:, 0] - x) < w * 2 / 3
            if i.sum() < 300: continue
            for r in np.arange(lo_r, hi_r, .01):
                p = peaks(hough_arc(P[i][:, 1:], N2[i], A[i], r, lo[1:] - .2, np.array([hi[1], lo[2] + 1.6]), w), lo[1:] - .2, t.row, sep); best.append((p[:, 2].sum(), x, r, p[np.argsort(-p[:, 0])]))
        best.sort(key=lambda b: -b[0]); seen = []; say(k, f'rough size {hi - lo} m; the best strips (a score of {t.row} would be {t.row} whole treads)')
        for s, x, r, p in best:
            side = x > (lo[0] + hi[0]) / 2                    # one line for each side and each row of wheels
            if len(seen) < 8 and not any(side == q and np.abs(p[:, 0] - o).max() < .03 for q, o in seen): seen.append((side, p[:, 0])); say(f'  score {s:.2f} x {x:.2f} radius {r:.2f}  axles, front first {np.array2string(p[:, 0], precision=3)}  height {np.array2string(p[:, 1], precision=2)}')


def do_frame(t, names, a):
    frames = t.stored('frames.json'); n = len(t.axles); last = n - 1
    for k in names:
        if t.sources[k].get('true_size'): S = np.eye(4); S[2, 3] = -t.ground; frames[k] = dict(S=S.tolist(), scale=1.); say(f'{k}: true size already'); continue
        V0, T, _, _ = t.raw(k); g = t.sources[k]['guess']; ys = g['axles']; s = t.length / (ys[0] - ys[-1]); S = np.eye(4); S[:3, :3] = t.rough(k) * s; S[:3, 3] = [-g['middle'] * s, -(ys[0] + ys[-1]) / 2 * s, t.radius - g['height'] * s]; prev = None
        for it in range(8):
            V = V0 @ S[:3, :3].T + S[:3, 3]; P, N, A = tri(V, T); res = {}
            for sd in (-1, 1):
                for w, y in enumerate(t.axles):
                    c, r = (prev[sd, w][1:3], prev[sd, w][3]) if it >= 2 else (np.array([y, t.radius]), t.radius); tol = .05 if it < 3 else .02
                    i = (sd * P[:, 0] > t.tyre[w, 0]) & (sd * P[:, 0] < t.tyre[w, 1]) & (np.abs(P[:, 1] - c[0]) < .5) & (np.abs(P[:, 2] - c[1]) < .5) & (np.abs(N[:, 0]) < .35)
                    p, m, ar = P[i], N[i], A[i]; d = p[:, 1:] - c; rr = np.linalg.norm(d, axis=1); j = (np.abs(rr - r) < tol) & ((d * m[:, 1:]).sum(1) / rr > (.9 if it < 3 else .96))
                    assert j.sum() > 20, f'{k}: no tread found at axle {w + 1}, side {sd}: check the guess and tyre_x'
                    ew, arc = even_arc(d[j], ar[j]); cy, cz, r2, sp = fit_circle(p[j][:, 1:], ew, tol=.003)
                    q = (sd * P[:, 0] > t.face[w, 0]) & (sd * P[:, 0] < t.face[w, 1]) & (np.abs(np.hypot(P[:, 1] - cy, P[:, 2] - cz) - (r2 - .03)) < .02) & (sd * N[:, 0] > .85); xf = np.nan      # the tyre's outer face gives its place sideways
                    if A[q].sum() > 1e-4: o = np.argsort(P[q, 0]); cw = np.cumsum(A[q][o]); xf = P[q, 0][o][np.searchsorted(cw, cw[-1] / 2)]
                    res[sd, w] = (xf, cy, cz, r2, sp, arc)
            L, R = (np.array([res[sd, w][:3] for w in range(n)]) for sd in (-1, 1)); ok = np.isfinite(L[:, 0]) & np.isfinite(R[:, 0]); lat = (R - L)[ok].mean(0); dirs = []
            assert ok.sum() > 1, f'{k}: the tyres have no outer face within face_x'
            for C in (L, R): C = C[np.isfinite(C[:, 0])]; u = np.linalg.svd(C - C.mean(0))[2][0]; dirs.append(u * np.sign(u[1]))
            lon = dirs[0] + dirs[1]; lon /= np.linalg.norm(lon); skew = 90 - np.degrees(np.arccos(lat @ lon / np.linalg.norm(lat))); lat = lat - (lat @ lon) * lon; lat /= np.linalg.norm(lat); F = np.array([lat, lon, np.cross(lat, lon)])
            cL, cR = L @ F.T, R @ F.T; wb = np.array([cL[0, 1] - cL[last, 1], cR[0, 1] - cR[last, 1]]); f = t.length / wb.mean()
            mid = np.array([np.nanmean(np.r_[cL[ok, 0], cR[ok, 0]]), (cL[0, 1] + cL[last, 1] + cR[0, 1] + cR[last, 1]) / 4, np.mean([cL[:, 2], cR[:, 2]])]); G = np.eye(4); G[:3, :3] = f * F; G[:3, 3] = [-mid[0] * f, -mid[1] * f, np.median([v[3] for v in res.values()]) * f - mid[2] * f]; S = G @ S; change = np.abs(G - np.eye(4)).max()
            prev = {q: (0, *((np.nan_to_num(np.array(v[:3])) @ F.T * f + G[:3, 3])[1:]), v[3] * f) for q, v in res.items()}
        scale = float(np.linalg.det(S[:3, :3]) ** (1 / 3)); frames[k] = dict(S=S.tolist(), scale=scale); want = -np.diff(t.axles) * 1000
        say(f'{k}: metres per file unit {scale:.6f}; first to last axle left {wb[0] * f * 1000:.0f}, right {wb[1] * f * 1000:.0f}; axles off square {skew:.2f}; last step {change:.5f}')
        for nm, sd in (('left', -1), ('right', 1)): v = np.array([res[sd, w] for w in range(n)]); gaps = -np.diff(v[:, 1]) * 1000; say(f'  {nm:5s} gaps {gaps} off by {gaps - want}  across {v[:, 3] * 2000}  spread {v[:, 4] * 1000}  degrees of tread {v[:, 5]}')
    t.store('frames.json', frames)


def facing(lean, faces):
    """A plate's outward direction: `lean` from vertical, + = looks up; `faces` = front, rear, right, left or up."""
    c, s = np.cos(np.radians(lean)), np.sin(np.radians(lean)); return np.array(dict(front=(0, c, s), rear=(0, -c, s), right=(c, 0, s), left=(-c, 0, s), up=(0, 0, 1.))[faces])


def do_planes(t, names, a):
    got = t.stored('planes.json'); table = {}
    for k in names:
        V, T, _, _ = t.placed(k, level=True); T = t.surface(k, V, T); got[k] = {}
        for nm, p in t.s['plates'].items():
            n0 = facing(p.get('lean', 90), p['faces']); P, area = sample(V, T, np.array(p['box']) / 1000, n0, 20); tol = .004 if t.sources[k]['scan'] else .003
            if len(P) < 2000: say(k, nm, 'too few points'); continue
            m, d = plane(P, n0, tol); pa = patches(P, m, d, tol); lean = lambda q: float(np.degrees(np.arcsin(np.clip(q[2], -1, 1)))); got[k][nm] = dict(n=m.tolist(), d=float(d))
            if p['faces'] == 'up': tip = lambda q: np.degrees(np.arctan2(-q[1], q[2])); say(f'{k:8s}{nm:14s} nose up {tip(m):5.2f}, patches differ by {np.std([tip(q) for q in pa]) if pa else np.nan:.2f}, left side up {np.degrees(np.arctan2(m[0], m[2])):5.2f}, height at Y = 0 {d / m[2] * 1000:.0f}')
            else: sp = np.std([lean(q) for q in pa]) if pa else np.nan; say(f'{k:8s}{nm:14s} {lean(m):6.2f} from vertical, patches differ by {sp:.2f}, area {area:.2f} m2'); table.setdefault(nm, {})[k] = f'{lean(m):.1f}±{sp:.1f}'
    say('from vertical ', *(f'{k:>12s}' for k in names))
    for nm, r in table.items(): say(f'{nm:14s}', *(f'{r.get(k, "-"):>12s}' for k in names))
    for nm, (p, q) in t.s.get('corners', {}).items():
        v = {k: np.degrees(np.arccos(np.dot(got[k][p]['n'], got[k][q]['n']))) for k in names if p in got[k] and q in got[k]}; say(f'{nm + " together":14s}', *(f'{v[k]:12.1f}' if k in v else f'{"-":>12s}' for k in names))
    say('a pair together needs no levelling: settle it first, then each plate'); t.store('planes.json', got)


def do_edges(t, names, a):
    PJ = t.stored('planes.json')
    for k in names:
        V, T, _, _ = t.placed(k, level=True); E = {}
        for nm, e in t.s.get('edges', {}).items():
            box = np.array(e['box']) / 1000; p = PJ[k][e['plate']]; m = np.array(p['n']); up = 1 if e['end'] == 'top' else -1; P, _ = sample(V, T, box, m, 14, 200000); q = P[np.abs(P @ m - p['d']) < .008]; z = []
            for x in np.arange(box[0, 0], box[0, 1], .05):         # from the plate's middle outward, until 12 mm hold no surface
                s = q[(q[:, 0] >= x) & (q[:, 0] < x + .05)][:, 2]
                if len(s) < 200: continue
                h, b = np.histogram(s, np.arange(box[2, 0], box[2, 1], .006)); full = h > .15 * np.median(h[h > 0]); i = np.searchsorted(b, np.median(s))
                while 0 <= i + up < len(h) and (full[i + up] or (0 <= i + 2 * up < len(h) and full[i + 2 * up])): i += up
                z.append((b[i] + b[i + 1]) / 2)
            if not z: say(k, nm, 'no surface'); continue
            z = np.array(z); ok = np.abs(z - np.median(z)) < .015
            if not ok.any(): say(f'{k:8s}{nm:18s} no edge: the strips all differ'); continue
            zz = np.median(z[ok]); E[nm] = ((p['d'] - m[2] * zz) / m[1] * 1000, zz * 1000); say(f'{k:8s}{nm:18s} Y {E[nm][0]:6.0f}  Z {E[nm][1]:5.0f}  strips that agree {ok.mean():.2f}')
        C = {}
        for nm, (p, q) in t.s.get('corners', {}).items():
            if p in PJ[k] and q in PJ[k]: C[nm] = np.linalg.solve([PJ[k][p]['n'][1:], PJ[k][q]['n'][1:]], [PJ[k][p]['d'], PJ[k][q]['d']]) * 1000; say(f'{k:8s}{nm:18s} Y {C[nm][0]:6.0f}  Z {C[nm][1]:5.0f}  where the two plates meet')
        for nm, (p, q) in t.s.get('lengths', {}).items():
            D = {**E, **C}
            if p in D and q in D: say(f'{k:8s}{nm:18s} {np.hypot(D[p][0] - D[q][0], D[p][1] - D[q][1]):.0f} long')


def do_circles(t, names, a):
    for k in names:
        V, T, _, _ = t.placed(k); T = t.surface(k, V, T); P, N, A = tri(V, T)
        for nm, c in t.s.get('circles', {}).items():
            at = np.array(c['at']) / 1000; lo, hi = np.array(c['radius']) / 1000
            if c['axis'] == 'z':                                  # level cuts, one height at a time
                for z in np.arange(*np.array(c['heights']) / 1000):
                    S = cut(V, T, 2, z); m = S.mean(1)[:, :2]; L = np.linalg.norm(S[:, 1] - S[:, 0], axis=1); q, r = at, (lo + hi) / 2; arc = 0
                    for it in range(6):
                        i = np.abs(np.linalg.norm(m - q, axis=1) - r) < ((hi - lo) / 2 if it < 2 else .025)
                        if i.sum() < 30: arc = 0; break
                        w, arc = even_arc(m[i] - q, L[i], .02); x, y, r, sp = fit_circle(m[i], w); q = np.array([x, y])
                    if arc: say(f'{k:8s}{nm} at {z * 1000:.0f}: centre right {x * 1000:.0f}, ahead {y * 1000:.0f}, across {r * 2000:.0f}, spread {sp * 1000:.1f}, degrees {arc}')
            else:                                                 # seen from the side, left and right
                for sd in (-1, 1):
                    i = (sd * P[:, 0] > c['side'][0] / 1000) & (sd * P[:, 0] < c['side'][1] / 1000) & (np.hypot(P[:, 1] - at[0], P[:, 2] - at[1]) < hi + .25) & (np.abs(N[:, 0]) < .5); p, m, ar = P[i][:, 1:], N[i][:, 1:], A[i]; m = m / np.linalg.norm(m, axis=1)[:, None]; best = (0,)
                    if len(p) < 40: say(k, nm, 'no surface'); continue
                    for r in np.arange(lo, hi, .005):
                        for sg in (1, -1):                        # the rim's outside or its inside
                            H = hough_arc(p, sg * m, ar, r, at - .18, at + .18, .10); j = np.unravel_index(H.argmax(), H.shape)
                            if H.max() > best[0]: best = (H.max(), r, sg, at - .18 + (np.array(j) + .5) * .01)
                    _, r, sg, q = best; sp, arc = np.nan, 0
                    for it in range(6):
                        d = p - q; R = np.linalg.norm(d, axis=1); j = (np.abs(R - r) < .015) & (sg * (d * m).sum(1) / R > .93)
                        if j.sum() < 40: break
                        w, arc = even_arc(d[j], ar[j], .1); x, y, r, sp = fit_circle(p[j], w); q = np.array([x, y])
                    say(f'{k:8s}{nm} {"left" if sd < 0 else "right"}: ahead {q[0] * 1000:.0f}, above ground {q[1] * 1000:.0f}, across {r * 2000:.0f} ({"outside" if sg > 0 else "inside"} of the rim), spread {sp * 1000:.1f}, degrees {arc}')


def do_widths(t, names, a):
    f = np.linspace(0, 1, 9)[None, :, None]
    for k in names:
        V, T, _, _ = t.placed(k); q = .003 if t.sources[k]['scan'] else 0      # a scan's stray points do not count
        for nm, w in t.s.get('widths', {}).items():
            z0, z1 = np.array(w['heights']) / 1000; ys = np.arange(w['stations'][0], w['stations'][1] + 1, w['stations'][2]) / 1000; o = []
            for y in ys:
                S = np.concatenate([cut(V, T, 1, y + d) for d in (-.1, -.03, .03, .1)]); P = (S[:, None, 0] * (1 - f) + S[:, None, 1] * f).reshape(-1, 3); x = P[(P[:, 2] > z0) & (P[:, 2] < z1) & (np.abs(P[:, 0]) < w['within'] / 1000), 0]
                o.append(np.quantile(x, [q, 1 - q]) if len(x) else (np.nan, np.nan))
            o = np.array(o) * 1000; say(f'{k:8s}{nm} at Y {ys * 1000}'); say(f'          width {o[:, 1] - o[:, 0]}  left {o[:, 0]}  right {o[:, 1]}')


def do_turn(t, names, a):
    s = t.s['turret']; HS = np.array(s['turn_heights']) / 1000; g = 2 * s['gun_half_deg']; ths = np.arange(-8, 8.01, .1)
    for k in names:
        V, T = t.turret(k, turned=False); o = []
        for h in HS:
            R = polar(V, T, h, np.array(s['reach']) / 1000); f = np.arange(g, 160.)
            def gap(th): l = np.interp((90 + th + f) % 360, PHI, R, period=360); r = np.interp((90 + th - f) % 360, PHI, R, period=360); d = np.sort(np.abs(l - r)); return np.nanmean(d[:int(.8 * np.isfinite(d).sum())])
            c = [gap(x) for x in ths]; o.append((ths[int(np.argmin(c))], min(c) * 1000))
        say(f'{k}: turned left by {np.median([q[0] for q in o]):.1f} (so `yaw` is minus that); at each height', [f'{q[0]:.1f} leaving {q[1]:.0f} mm' for q in o])


def slices(t, names):
    """The turret's level slices, without the places the settings say to ignore."""
    s = t.s['turret']; HS = np.array(s['heights']) / 1000; cs, sn = np.cos(np.radians(PHI)), np.sin(np.radians(PHI)); g = s['gun_half_deg']; PR = {}
    for k in names:
        V, T = t.turret(k); R = np.array([polar(V, T, h, np.array(s['reach']) / 1000) for h in HS]); R[:, (PHI > 90 - g) & (PHI < 90 + g)] = np.nan
        for q in s.get('ignore', ()):
            if k not in q.get('sources', names): continue
            for i in np.where(HS < q['below'] / 1000)[0]:
                x, y = R[i] * cs, R[i] * sn; drop = np.zeros(360, bool)
                if 'outside' in q: drop |= np.abs(x) > q['outside'] / 1000
                if 'behind' in q: drop |= y < -q['behind'] / 1000
                if 'bearings' in q: drop |= (PHI > q['bearings'][0]) & (PHI < q['bearings'][1])
                R[i][drop] = np.nan
        PR[k] = R
    return HS, PR, cs, sn


def do_slices(t, names, a):
    HS, PR, cs, sn = slices(t, names); say('height above the hull roof', HS * 1000)
    for k in names: x, y = PR[k] * cs, PR[k] * sn; say(f'{k:8s} width {(np.nanmax(x, 1) - np.nanmin(x, 1)) * 1000}'); say(f'         back {-np.nanmin(y, 1) * 1000}  front of the casting beside the gun {np.nanmax(y, 1) * 1000}')
    S = [PR[k] for k in names if k in t.scans]
    if len(S) > 1:
        two = np.isfinite(S).sum(0) >= 2; mean = np.where(two, np.nanmean(S, 0), np.nan); say('typical distance, scans from each other', np.nanmedian(np.where(two, np.nanmax(S, 0) - np.nanmin(S, 0), np.nan), 1) * 1000)
        for k in names:
            if k not in t.scans: say(f'typical distance, {k} from the middle of the scans', np.nanmedian(np.abs(PR[k] - mean), 1) * 1000)
    # the picture: one panel a height, seen from above, front at the top; a sheet cut at `height` lies under its own panel
    clear(); workbench((2400, 1500), flat=True); bpy.context.scene.render.film_transparent = False; bpy.context.scene.world.color = (1, 1, 1); per = -(-len(HS) // 2); reach = t.s['turret']['reach'][1] / 1000; px, py = reach * 1.7, reach * 2.05
    def ribbon(S, colour, w, z):
        S = S.reshape(-1, 2, 2); d = S[:, 1] - S[:, 0]; L = np.linalg.norm(d, axis=1); S, d = S[L > 1e-9], (d / np.where(L > 0, L, 1)[:, None])[L > 1e-9]; q = np.c_[-d[:, 1], d[:, 0]] * w / 2; P = np.stack([S[:, 0] + q, S[:, 1] + q, S[:, 1] - q, S[:, 0] - q], 1).reshape(-1, 2); b = np.arange(len(S))[:, None] * 4
        if len(S): mesh('line', np.c_[P, np.full(len(P), z)], np.vstack([b + [0, 2, 1], b + [0, 3, 2]]), colour)
    sheet = Drawing(t, a.drawing) if a.drawing else None
    for i, h in enumerate(HS):
        o = np.array([(i % per) * px, -(i // per) * py]); ribbon(np.array([[(-.05, 0), (.05, 0)], [(0, -.05), (0, .05)]]) + o, (.4, .4, .4), .01, 0)
        if sheet and abs(sheet.s['height'] / 1000 - h) < .001:
            r, c = np.where(sheet.dark > .4); W = sheet.world(c, r)[:, :2] / 1000 - np.array(t.s['ring']) / 1000 + o; e = sheet.mm / 2000; b = np.arange(len(W))[:, None]; m = len(W); mesh('ink', np.c_[np.vstack([W + q for q in ((-e, -e), (e, -e), (e, e), (-e, e))]), np.full(4 * m, -.1)], np.vstack([b + [0, m, 2 * m], b + [0, 2 * m, 3 * m]]), (.88, .45, .70))
        for z, k in enumerate(names): X = np.c_[PR[k][i] * cs, PR[k][i] * sn] + o; Y = np.roll(X, -1, 0); d = np.linalg.norm(Y - X, axis=1); j = np.isfinite(d) & (d < .12); ribbon(np.stack([X, Y], 1)[j], t.sources[k]['colour'], .012, .01 * (z + 1))
    n = -(-len(HS) // per); f = t.out / 'slices.png'; shot(camera('c', ((per - 1) * px / 2, -(n - 1) * py / 2, 0), (0, 0, 1), max(per * px, n * py * 1.6) * 1.02, (0, 1, 0)), f); say('picture', f.name, 'lowest slice first;', ', '.join(f'{k} {t.sources[k]["colour"]}' for k in names), ', sheet pink' if sheet else '')


def do_audit(t, names, a):
    for k in names:
        V, T, _, _ = t.raw(k); V = V * t.stored('frames.json')[k]['scale']; u, F = np.unique(np.round(V / 1e-4).astype(np.int64), axis=0, return_inverse=True); F = F.ravel()[T]; par = list(range(len(u)))
        def find(q):
            while par[q] != q: par[q] = par[par[q]]; q = par[q]
            return q
        for x, y, z in F.tolist(): r = find(x); par[find(y)] = r; par[find(z)] = r
        E = np.sort(np.vstack([F[:, [0, 1]], F[:, [1, 2]], F[:, [2, 0]]]), 1); ct = np.unique(E[E[:, 0] != E[:, 1]], axis=0, return_counts=True)[1]; dup = np.unique(np.sort(F, 1), axis=0, return_counts=True)[1]
        say(f'{k}: {len(T)} triangles, {len({find(x) for x in F[:, 0].tolist()})} loose pieces, {(ct == 1).sum()} open edges, {(ct > 2).sum()} edges shared by three or more faces, {(dup > 1).sum()} doubled triangles')


def do_sheet(t, names, a):
    D = darkness(t.files / a.file); say(a.file, f'{D.shape[1]} x {D.shape[0]} pixels')
    def runs(v): i = np.where(v > .45)[0]; return [(round(float(np.average(q, weights=v[q])), 1), len(q)) for q in np.split(i, np.where(np.diff(i) > 1)[0] + 1) if len(q)]
    if a.row is not None: say('ink along row', a.row, '(place, thickness)', runs(D[a.row]))
    if a.col is not None: say('ink down column', a.col, '(place, thickness)', runs(D[:, a.col]))
    if a.circle:
        cx, cy, r = a.circle; band = 5.
        for _ in range(4):                                        # the darkest pixel along each spoke, then an upright ellipse through them
            P = []
            for g in np.radians(np.arange(0, 360, 1.5)):
                s = np.arange(-band, band + .01, .25); x, y = cx + (r + s) * np.cos(g), cy + (r + s) * np.sin(g); i, j = np.round(y).astype(int), np.round(x).astype(int)
                if min(i.min(), j.min()) < 0 or i.max() >= D.shape[0] or j.max() >= D.shape[1]: continue
                v = D[i, j]
                if v.max() > .4: q = (v * s).sum() / v.sum() if band < 3 else s[v > .8 * v.max()].mean(); P.append((cx + (r + q) * np.cos(g), cy + (r + q) * np.sin(g)))
            P = np.array(P); w = np.ones(len(P))
            for _ in range(20): M = np.c_[P ** 2, P]; c = np.linalg.lstsq(M * w[:, None], w, rcond=None)[0]; e = M @ c - 1; w = 1 / (1 + (e / (1.5 * np.median(np.abs(e)) + 1e-9)) ** 2)
            cx, cy = -c[2] / 2 / c[0], -c[3] / 2 / c[1]; q = 1 + c[0] * cx ** 2 + c[1] * cy ** 2; rx, ry = np.sqrt(q / c[0]), np.sqrt(q / c[1]); r, band = (rx + ry) / 2, max(2.5, band * .7)
        say(f'circle: centre {cx:.1f}, {cy:.1f}; across {2 * rx:.1f}, down {2 * ry:.1f} pixels; down / across {ry / rx:.4f} (1 = the sheet is not stretched); spokes used {len(P)} of 240')


def options(p):
    p.add_argument('command', choices=[k[3:] for k in globals() if k.startswith('do_')]); p.add_argument('names', nargs='*'); p.add_argument('--drawing'); p.add_argument('--file'); p.add_argument('--row', type=int); p.add_argument('--col', type=int); p.add_argument('--circle', nargs=3, type=float)


a = arguments(options); t = Tank(a); globals()['do_' + a.command](t, a.names or list(t.sources), a)
