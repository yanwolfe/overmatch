"""The hull and running gear of a T-34-85, Factory No. 183, January to April 1945: the worked example of a tank part built as a script.

    bl.sh t34_85/build_hull.py --out hull.blend

Refuses to write over a file that is there: once a hand has shaped a part in it, that file is the source and this script is history.
No turret and no gun: the ring's middle is marked by `Turret_Yaw`.
Millimetres and degrees below; the file is in metres, nose along +Y, ground at Z = 0, Y = 0 midway between the first and fifth axle.
`h` is always depth below the hull roof.
W = written on a drawing or in a manual, M = measured with measure.py, S = three scans agree on it or give the range shown,
OPEN = the sources do not settle it and this is a choice.
"""
import argparse, sys
from pathlib import Path
sys.dont_write_bytecode = True; HERE = Path(__file__).resolve().parent; sys.path.insert(0, str(HERE.parent))
from solids import *

p = argparse.ArgumentParser(); p.add_argument('--out', required=True, type=Path); OUT = p.parse_args(sys.argv[sys.argv.index('--') + 1:]).out.resolve()
assert not OUT.exists(), f'{OUT.name} is there already, perhaps with hand work in it: give another name'
LIBRARY = next(q / 'assets/materials/materials.blend' for q in HERE.parents if (q / 'assets/materials/materials.blend').is_file())      # the game's substances

# ------------------------------------------------------------------------------------------------ sizes: one value each
# How high the hull rides. OPEN: the manuals and two armies' measurements say 400, and 400 + 1154 is the written roof
# height 1554. The three scanned museum tanks sit lower on old springs: their roofs are near 1515. Set 361 for that.
BELLY = 400
HULL_DEPTH = 1154        # W; S: the scans' lower bow plates end 1158 to 1173 below the roof
STERN_Y = -2946          # OPEN: the hull's length over plates. The scans give 2928, 2940 and 2970; with the nose: 5791
NOSE_Y = 2845            # M, the tip of the joining beam: 2836 on the scan that has it, 2858 where the drawn plate's own plane would end
NOSE_H = 828             # S: 828, 829, 830
ROOF_FRONT_Y = 1489      # M
BOW_ANGLE = 60           # W, M: both bow plates, from vertical
BEAM_TOP_S = 1475        # W, bow plate 34-28-376: where the plate ends and the beam's strip begins, along the slope
BEAM_FOOT_H = 915        # S: where the lower bow plate begins on the one scan that has the beam
BOW_FOOT_Y = 2385        # S: 2377 to 2402, where the lower bow plate meets the belly
STERN_H = 680            # S: 672, 681, 691
STERN_ANGLE, STERN_LOW_ANGLE = 47.7, 45     # M
SIDE_LEAN = 40.5         # M: 40 to 41
UPPER_HALF, UPPER_HALF_AT = 1300, 425       # M: 2600 across, measured 425 below the roof
SPONSON_H = 450          # M on the base
LOWER_HALF = 923         # W 1846
PLATE, THIN = 45, 20     # W: bow, sides and stern; roof, deck and floor
RING_R = 800             # W 1600 clear
TURRET_BEHIND_AXLE = 1257                   # M
FENDER_HALF, FENDER_FRONT_Y, FENDER_REAR_Y, FENDER_H = 1500, 3097, -3003, 440   # W 3000 and 6100; M height
AXLE_GAPS = (935, 1030, 870, 870)           # W
WHEEL_R, TYRE_W, TYRE_GAP = 415, 150, 50    # W 830 and 150; the gap from a drawing
TRACK_X, SHOE_W, PITCH, SHOES = 1225, 500, 172, 72                              # W 2450, 500, 172, 72
SHOE_THICK, PIN_UP = 35, 14                 # M on the base: tyre to ground, pin line to ground. The later plan's section of a shoe has 23 from pin line to running face, here 21
SPROCKET_Y, SPROCKET_Z, SPROCKET_R = -2607, 600, 317    # W, M; OPEN: 634 across in one manual, 634 or 650 in another. The shoes lie on this rim
IDLER_Z, IDLER_R = 600, 250                 # W. The idler's Y is adjustable on the tank: here it is what makes 72 shoes fit
CRANK_Y, CRANK_H = 2612.5, 828              # W: 760 ahead of the first axle, 326 above the belly
ARM_REACH, ARM_RISE = 425, 65               # W: arm 430 long
HATCH_THICK = 75         # OPEN: driver's hatch casting, no source in the folder states it
DRIVE_WALL = 25          # OPEN: final drive housing, no source in the folder states it
DRIVE_R, DRIVE_X = 295, 690                 # M on the base: the housing's radius and its inner end
ARM_PIN, FIRST_ARM_PIN, CRANK_PIN = 46, 48.5, 56     # the shafts through the side plate. The arms: W, worn-out limits 91.5 and 96.5; the crank: OPEN
CUT = 3                  # air round everything that passes through a plate
RAIL_STAND = 45          # OPEN: 58 on the base, about 40 on the later plan; the right front fuel tank leaves 57
SAG = 10                 # top run between two wheels, by eye

ROOF = BELLY + HULL_DEPTH
RING_Y = 3705 / 2 - TURRET_BEHIND_AXLE
AXLES = [3705 / 2 - sum(AXLE_GAPS[:i]) for i in range(5)]
AXLE_Z = SHOE_THICK + WHEEL_R
assert abs(sum(AXLE_GAPS) - 3705) < 1e-6 and bpy.app.background, 'background only: never inside an open Blender'


# ------------------------------------------------------------------------------------------------ scene
for o in list(bpy.data.objects): bpy.data.objects.remove(o)
for c in list(bpy.data.collections): bpy.data.collections.remove(c)
scene = bpy.context.scene; scene.name = 'Tank'; scene.unit_settings.system = 'METRIC'; scene.unit_settings.scale_length = 1
def coll(name, parent): c = bpy.data.collections.new(name); parent.children.link(c); return c
TANK = coll('Tank', scene.collection); BALL, DECOR, RIG, GEAR = (coll(n, TANK) for n in ('Ballistic', 'Decor', 'Rig', 'RunningGear')); LAID = coll('Track_Laid_Out', TANK)

# Substances come from the game's own library, so armour is armour by its material; everything that is only for show wears a local one.
bpy.context.preferences.filepaths.save_version = 0
bpy.ops.wm.save_as_mainfile(filepath=str(OUT))      # a relative link needs the file to have a place first
WANT = ['RHA', 'Cast', 'MildSteel', 'Rubber', 'GunSteel']
with bpy.data.libraries.load(str(LIBRARY), link=True, relative=True) as (src, dst): dst.materials = [m for m in WANT if m in src.materials]
MATS.update({m.name: m for m in dst.materials}); assert sorted(MATS) == sorted(WANT)
for name, rgb, metal, rough in (('Mat_Sheet_Steel', (.20, .25, .15), 0, .6), ('Mat_Fittings', (.13, .15, .11), 0, .55), ('Mat_Track_Steel', (.16, .13, .11), .6, .55), ('Mat_Glass', (.75, .85, .9), 0, .1), ('Mat_Wood', (.33, .22, .12), 0, .8), ('Mat_Bare_Steel', (.30, .30, .31), .8, .4)):
    m = bpy.data.materials.new(name); m.diffuse_color = (*rgb, 1); m.use_nodes = True; b = m.node_tree.nodes['Principled BSDF']; b.inputs['Base Color'].default_value = (*rgb, 1); b.inputs['Metallic'].default_value = metal; b.inputs['Roughness'].default_value = rough; MATS[name] = m

HULL = place('Hull', None, RIG, (0, 0, 0)); HULL.empty_display_size = .5
RING = place('Turret_Yaw', None, RIG, (0, RING_Y, ROOF), HULL); RING.empty_display_size = .8; RING.empty_display_type = 'CIRCLE'
armour = lambda name, part, mat='RHA', **k: emit(name, part, BALL, [mat], parent=k.pop('parent', HULL), **k)
decor = lambda name, part, mats=('Mat_Fittings',), **k: emit(name, part, DECOR, list(mats), parent=HULL, **k)
def both(fn, name, part, *a, **k): return fn(name + '_R', part, *a, **k), fn(name + '_L', part.mirror(), *a, **k)

# ------------------------------------------------------------------------------------------------ the hull's planes
W3 = lambda x, y, h: Vector((x, y, ROOF - h))
SLANT = tan(SIDE_LEAN); ROOF_HALF = UPPER_HALF - UPPER_HALF_AT * SLANT; WALL = PLATE / cos(SIDE_LEAN)   # WALL: the leaning side plate cut level
xo = lambda h: ROOF_HALF + h * SLANT; xi = lambda h: xo(h) - WALL
IN = LOWER_HALF - PLATE
yb = lambda h: ROOF_FRONT_Y + h * tan(BOW_ANGLE); BCUT = PLATE / cos(BOW_ANGLE); ybi = lambda h: yb(h) - BCUT          # upper bow plate, outer and inner face
yl = lambda h: BOW_FOOT_Y + (HULL_DEPTH - h) * tan(BOW_ANGLE); yli = lambda h: yl(h) - BCUT                             # lower bow plate
STERN_ROOF_Y = STERN_Y + STERN_H * tan(STERN_ANGLE); ys = lambda h: STERN_ROOF_Y - h * tan(STERN_ANGLE); SCUT = PLATE / cos(STERN_ANGLE); ysi = lambda h: ys(h) + SCUT
yr = lambda h: STERN_Y + (h - STERN_H) * tan(STERN_LOW_ANGLE); yri = lambda h: yr(h) + PLATE / cos(STERN_LOW_ANGLE)
FLOOR_H = SPONSON_H - THIN                          # top face of the sponson floor
EAR_B = FLOOR_H - PLATE * sin(BOW_ANGLE); EAR_S = FLOOR_H - PLATE * sin(STERN_ANGLE)     # where the wide part of each end plate stops, outer face
BOW = Frame(W3(0, ROOF_FRONT_Y, 0), (1, 0, 0), (0, sin(BOW_ANGLE), -cos(BOW_ANGLE)))
STERN = Frame(W3(0, STERN_ROOF_Y, 0), (-1, 0, 0), (0, -sin(STERN_ANGLE), -cos(STERN_ANGLE)))
STERN_LOW = Frame(W3(0, STERN_Y, STERN_H), (-1, 0, 0), (0, sin(STERN_LOW_ANGLE), -cos(STERN_LOW_ANGLE)))
SIDE = Frame(W3(ROOF_HALF, 0, 0), (0, -1, 0), (sin(SIDE_LEAN), 0, -cos(SIDE_LEAN)))      # right side; a runs aft, b down the slope
TOP = Frame(W3(0, 0, 0), (1, 0, 0), (0, 1, 0)); LOW = Frame((LOWER_HALF, 0, 0), (0, 1, 0), (0, 0, 1))   # roof plane; right lower side, a forward, b up
side = lambda y, d, c=0: SIDE.P(-y, d, c)
swap = lambda pts: [(-a, b) for a, b in pts]

# ------------------------------------------------------------------------------------------------ armour: bow
beam_h, beam_y = BEAM_TOP_S * cos(BOW_ANGLE), yb(BEAM_TOP_S * cos(BOW_ANGLE)); down = PLATE * sin(BOW_ANGLE); back = PLATE * cos(BOW_ANGLE)
HATCH = dict(a=-254.5, b=509.5, w=543, l=651, r0=40, r1=127, seg=5)             # W, bow plate 34-28-376
HMG_X, HMG_B = 543, 690
outer = [W3(s * x, y, h) for s, x, y, h in ((-1, xo(0), yb(0), 0), (1, xo(0), yb(0), 0), (1, xo(EAR_B), yb(EAR_B), EAR_B), (1, IN, yb(EAR_B), EAR_B), (1, IN, beam_y, beam_h), (-1, IN, beam_y, beam_h), (-1, IN, yb(EAR_B), EAR_B), (-1, xo(EAR_B), yb(EAR_B), EAR_B))]
inner = [W3(s * x, y, h) for s, x, y, h in ((-1, xo(0), ybi(0), 0), (1, xo(0), ybi(0), 0), (1, xo(FLOOR_H), ybi(FLOOR_H), FLOOR_H), (1, IN, ybi(FLOOR_H), FLOOR_H), (1, IN, beam_y - back, beam_h + down), (-1, IN, beam_y - back, beam_h + down), (-1, IN, ybi(FLOOR_H), FLOOR_H), (-1, xo(FLOOR_H), ybi(FLOOR_H), FLOOR_H))]
thru = lambda fr, q: ([fr.P(a, b, 0) for a, b in q], [fr.P(a, b, -PLATE) for a, b in q])
armour('Hull_Bow_Upper', slab(outer, inner, [thru(BOW, round_rect(**HATCH, grow=-10)), thru(BOW, ring_pts(HMG_X, HMG_B, 112, 20))]))
foot = yl(BEAM_FOOT_H); nose = [(beam_y, beam_h), (NOSE_Y, NOSE_H), (foot, BEAM_FOOT_H), (foot - back, BEAM_FOOT_H - down), (beam_y - back, beam_h + down)]
armour('Hull_Bow_Beam', slab([W3(IN, y, h) for y, h in nose], [W3(-IN, y, h) for y, h in nose]))
low = [(foot, BEAM_FOOT_H), (BOW_FOOT_Y, HULL_DEPTH), (yli(HULL_DEPTH), HULL_DEPTH), (foot - back, BEAM_FOOT_H - down)]
armour('Hull_Bow_Lower', slab([W3(IN, y, h) for y, h in low], [W3(-IN, y, h) for y, h in low]))
# ---- stern: the upper plate sits on the lower one in a level butt joint
corner = lambda: [(1, IN, STERN_H), (-1, IN, STERN_H)]
HATCH_S, PIPE_X = (0, 462, 275), 491
outer = [W3(s * x, ys(h), h) for s, x, h in ((-1, xo(0), 0), (1, xo(0), 0), (1, xo(EAR_S), EAR_S), (1, IN, EAR_S), (1, IN, STERN_H), (-1, IN, STERN_H), (-1, IN, EAR_S), (-1, xo(EAR_S), EAR_S))]
inner = [W3(s * x, ysi(h), h) for s, x, h in ((-1, xo(0), 0), (1, xo(0), 0), (1, xo(FLOOR_H), FLOOR_H), (1, IN, FLOOR_H), (1, IN, STERN_H), (-1, IN, STERN_H), (-1, IN, FLOOR_H), (-1, xo(FLOOR_H), FLOOR_H))]
armour('Hull_Stern_Upper', slab(outer, inner, [thru(STERN, ring_pts(0, HATCH_S[1], HATCH_S[2] - 10, 32))] + [thru(STERN, ring_pts(s * PIPE_X, 430, 62, 12)) for s in (1, -1)]))
# the lower stern plate, both its lower corners cut away for the final drive housings: the cut follows the housing's rounded inner end
HOLE = DRIVE_R + CUT; NECK = [(DRIVE_X - 3, 218), (DRIVE_X + 13, 273), (DRIVE_X + 52, HOLE)]                             # half width, radius about the drive's axis
def stern_low(c):
    r_ = Vector((0, SPROCKET_Y, SPROCKET_Z)) - STERN_LOW.o; ba, ca = r_.dot(STERN_LOW.v), r_.dot(STERN_LOW.n)
    level = lambda h: (STERN_H - h - STERN_LOW.n.z * c) / STERN_LOW.v.z; cut = lambda r: ba - math.sqrt(r * r - (ca - c) ** 2)
    half = [(IN, level(STERN_H)), (IN, cut(HOLE))] + [(x, cut(r)) for x, r in reversed(NECK)] + [(NECK[0][0], level(HULL_DEPTH))]
    return [STERN_LOW.P(a, b, c) for a, b in half + [(-a, b) for a, b in reversed(half)]]
armour('Hull_Stern_Lower', slab(stern_low(0), stern_low(-PLATE)))
# ---- sides, sponsons, floor, roof
line = [(ybi(0), 0), (ybi(FLOOR_H), FLOOR_H), (ybi(FLOOR_H), SPONSON_H), (ysi(FLOOR_H), SPONSON_H), (ysi(FLOOR_H), FLOOR_H), (ysi(0), 0)]
both(armour, 'Hull_Side_Upper', slab([W3(xo(h), y, h) for y, h in line], [W3(xi(h), y, h) for y, h in line]))
PIVOTS = [(y + ARM_REACH, AXLE_Z + ARM_RISE, ARM_PIN if i else FIRST_ARM_PIN) for i, y in enumerate(AXLES)]; CRANK = (CRANK_Y, ROOF - CRANK_H, CRANK_PIN)
def drive_cut():
    """The round bite out of the side plate's rear lower corner, from the stern edge over the top to the belly, as (y, h)."""
    p, q = STERN_Y - SPROCKET_Y, ROOF - STERN_H - SPROCKET_Z; t = (q - p - math.sqrt((q - p) ** 2 - 2 * (p * p + q * q - HOLE ** 2))) / 2
    a0 = math.degrees(math.atan2(q - t, p + t)); a1 = -math.degrees(math.asin((SPROCKET_Z - BELLY) / HOLE)); return [(SPROCKET_Y + HOLE * cos(a0 + (a1 - a0) * i / 22), ROOF - SPROCKET_Z - HOLE * sin(a0 + (a1 - a0) * i / 22)) for i in range(23)]
line = [(ysi(FLOOR_H), FLOOR_H), (ys(EAR_S), EAR_S), (STERN_Y, STERN_H), *drive_cut(), (BOW_FOOT_Y, HULL_DEPTH), (foot, BEAM_FOOT_H), (NOSE_Y, NOSE_H), (beam_y, beam_h), (yb(EAR_B), EAR_B), (ybi(FLOOR_H), FLOOR_H)]
bores = [[(a, ROOF - b) for a, b in ring_pts(y, z, r + CUT, 20)] for y, z, r in PIVOTS + [CRANK]]
both(armour, 'Hull_Side_Lower', slab([W3(LOWER_HALF, y, h) for y, h in line], [W3(IN, y, h) for y, h in line], [([W3(LOWER_HALF, *p) for p in b], [W3(IN, *p) for p in b]) for b in bores]))
f, r = ybi(FLOOR_H), ysi(FLOOR_H)
both(armour, 'Hull_Sponson_Floor', slab([W3(LOWER_HALF, f, FLOOR_H), W3(xi(FLOOR_H), f, FLOOR_H), W3(xi(FLOOR_H), r, FLOOR_H), W3(LOWER_HALF, r, FLOOR_H)], [W3(LOWER_HALF, f, SPONSON_H), W3(xi(SPONSON_H), f, SPONSON_H), W3(xi(SPONSON_H), r, SPONSON_H), W3(LOWER_HALF, r, SPONSON_H)]))
def flo(h, x0):                                               # its rear corners give way to the final drive housings as well
    e = SPROCKET_Y + math.sqrt(HOLE ** 2 - (ROOF - h - SPROCKET_Z) ** 2); half = [(IN, yli(h)), (IN, e), (DRIVE_X + 54, e), (x0, yri(h))]; return [W3(a, b, h) for a, b in half + [(-a, b) for a, b in reversed(half)]]
armour('Hull_Floor', slab(flo(HULL_DEPTH - THIN, DRIVE_X - 6), flo(HULL_DEPTH, DRIVE_X + 22)))
# the roof ends behind the ring in an angled edge that the engine deck's sloping front stands on
DECK_C, DECK_S, DECK_X0, DECK_X1, DECK_H, LAP = -290, -165, 390, 607, 130, 32       # M on the base: foot of the deck's front, its corners, its rise
def roof(h): x = xi(h); return [W3(a, b, h) for a, b in ((-x, ybi(h)), (x, ybi(h)), (x, DECK_S - LAP), (DECK_X1 + LAP * .4, DECK_S - LAP), (DECK_X0 + LAP * .4, DECK_C - LAP), (-DECK_X0 - LAP * .4, DECK_C - LAP), (-DECK_X1 - LAP * .4, DECK_S - LAP), (-x, DECK_S - LAP))]
hole = ring_pts(0, RING_Y, RING_R, 64)
armour('Hull_Roof', slab(roof(0), roof(THIN), [([W3(a, b, 0) for a, b in hole], [W3(a, b, THIN) for a, b in hole])]))

# ------------------------------------------------------------------------------------------------ armour: engine deck, 20 mm, slopes at 45 degrees
DX, DJ, DR = ROOF_HALF - 7, -1545, STERN_ROOF_Y + 9          # half width at the foot; joint between the two covers; rear end
GX0, GX1, GY0 = 303, 497, -470                               # the long grilles beside the engine hatch
L = math.hypot(DECK_X1 - DECK_X0, DECK_S - DECK_C); dx, dy = (DECK_X1 - DECK_X0) / L, (DECK_S - DECK_C) / L          # the angled piece of the front
qx, qy = DECK_X1 + dy * DECK_H, DECK_S - dx * DECK_H; t1 = (DECK_S - DECK_H - qy) / dy; t0 = (DECK_C - DECK_H - qy) / dy
p0, p1 = qx + dx * t0, qx + dx * t1                          # where the angled piece meets the flat top
U1, U2, SG0, SG1 = .18, .74, -350, -1440                     # the side grille's place in the outer slope
yf = lambda u: DECK_S - DECK_H * u; ox = lambda u: DX - DECK_H * u; H = -DECK_H
v = [(GX0, DECK_C, 0), (DECK_X0, DECK_C, 0), (DECK_X1, DECK_S, 0), (GX0, DECK_C - DECK_H, H), (p0, DECK_C - DECK_H, H), (p1, DECK_S - DECK_H, H), (GX0, GY0, H), (GX1, GY0, H), (GX1, DJ, H)]
rows = []
for u in (0, U1, U2, 1): rows.append(list(range(len(v), len(v) + 4))); v += [(ox(u), y, -DECK_H * u) for y in (yf(u), SG0, SG1, DJ)]
fc = [(0, 1, 4, 3), (1, 2, 5, 4), (2, rows[0][0], rows[1][0], rows[2][0], rows[3][0], 5), (3, 4, 5, *rows[3], 8, 7, 6)]
fc += [(rows[i][j], rows[i][j + 1], rows[i + 1][j + 1], rows[i + 1][j]) for i in range(3) for j in range(3) if not (i == 1 and j == 1)]
both(armour, 'Hull_Deck_Side', thicken([W3(*p) for p in v], fc, THIN, (0, 1, 1), [(W3(0, 0, 0), (0, 0, 1))]), sharp=20)
EH = dict(a=0, b=-944, w=488, l=880, r0=45, r1=45, seg=4)    # the engine hatch, M on the base
hatch_hole = [W3(a, b, H) for a, b in round_rect(**EH, grow=-10)]; top = [W3(-GX0, DECK_C - DECK_H, H), W3(GX0, DECK_C - DECK_H, H), W3(GX0, GY0, H), W3(GX0, DJ, H), W3(-GX0, DJ, H), W3(-GX0, GY0, H)]
vs = top + hatch_hole + [W3(-GX0, DECK_C, 0), W3(GX0, DECK_C, 0)]; n = len(vs)
armour('Hull_Deck_Centre', thicken(vs, [(n - 2, n - 1, 1, 0)] + fill(top, [hatch_hole]), THIN, (0, 1, 1), [(W3(0, 0, 0), (0, 0, 1))]), sharp=20)
DECKTOP = Frame(W3(0, 0, H), (1, 0, 0), (0, 1, 0))
armour('Engine_Hatch', lid(DECKTOP, round_rect(**EH), round_rect(**EH, grow=-13), 8, THIN - 8))
# the fan cover: flat, then rounding down to the stern plate; its middle is an opening under wire mesh
MX, M0, M1 = 717, -1585, -2069
prof = [(DJ, 130), (M0, 130), (-1934, 130), (-2009, 114), (M1, 88), (-2139, 48), (DR, 0)]                                 # M on the base, moved back 19 to our stern
v = [W3(s * x, y, -z * k) for y, z in prof for s, x, k in ((-1, DX, 0), (-1, DX - z, 1), (-1, MX, 1), (1, MX, 1), (1, DX - z, 1), (1, DX, 0))]; fc = []
for i in range(len(prof) - 1): fc += [(i * 6 + j, i * 6 + j + 1, i * 6 + 7 + j, i * 6 + 6 + j) for j in range(5) if not (j == 2 and M1 <= prof[i + 1][0] and prof[i][0] <= M0)]
armour('Hull_Deck_Fan_Cover', thicken(v, fc, THIN, (-1, 0, 1), [(W3(0, 0, 0), (0, 0, 1)), (W3(0, DJ, 0), (0, 1, 0))]), sharp=26)

# ------------------------------------------------------------------------------------------------ grilles
def grille(fr, l, w, bars, cross, edge=12):
    """A flat grating in its own frame: edge ring, bars along it, cross bars under them."""
    p = prism(fr, [(0, 0), (l, 0), (l, w), (0, w)], -10, 0, [[(edge, edge), (l - edge, edge), (l - edge, w - edge), (edge, w - edge)]])
    for i in range(bars): b = edge + (w - 2 * edge) * (i + 1) / (bars + 1); p.join(box(fr, edge, l - edge, b - 3, b + 3, -5, -1))
    for i in range(cross): a = edge + (l - 2 * edge) * (i + 1) / (cross + 1); p.join(box(fr, a - 4, a + 4, edge, w - edge, -10, -5))
    return p
def slats(fr, l, w, n, c, mat=0):
    """Tilted shutters under a grating, so that nothing looks through it."""
    p = Part()
    for i in range(n):
        b = w * (i + .5) / n; k = w / n * .8; f2 = Frame(fr.P(0, b, c), fr.u, fr.v * cos(35) - fr.n * sin(35)); p.join(box(f2, 2, l - 2, -k, k, -3, 3, mat))
    return p
g = Frame(W3(GX0, GY0, H), (0, -1, 0), (1, 0, 0)); g = g if g.n.z > 0 else Frame(W3(GX1, GY0, H), (0, -1, 0), (-1, 0, 0))
both(decor, 'Deck_Grille_Inner', grille(g, GY0 - DJ, GX1 - GX0, 6, 6)); both(decor, 'Deck_Louvres_Inner', slats(g, GY0 - DJ, GX1 - GX0, 5, -48), ('Mat_Sheet_Steel',))
o = W3(ox(U1), SG0, -DECK_H * U1); g = Frame(o, (0, -1, 0), (-1, 0, 1)); w = DECK_H * math.sqrt(2) * (U2 - U1)
if g.n.x < 0: g = Frame(W3(ox(U1), SG1, -DECK_H * U1), (0, 1, 0), (-1, 0, 1))
both(decor, 'Deck_Grille_Outer', grille(g, SG0 - SG1, w, 4, 6)); both(decor, 'Deck_Louvres_Outer', slats(g, SG0 - SG1, w, 3, -40), ('Mat_Sheet_Steel',))
def along(y):                                                 # the fan cover's height above the roof at y
    for (a, z0), (b, z1) in zip(prof, prof[1:]):
        if b <= y <= a: return z0 + (z1 - z0) * (a - y) / (a - b)
bend = [M0, -1934, -2009, M1]
def strip(x0, x1, up, dn, y0=M0, y1=M1):
    ys_ = [y0] + [y for y in bend[1:-1] if y1 < y < y0] + [y1]; v = [W3(x, y, -along(y) - c) for y in ys_ for x, c in ((x0, up), (x1, up), (x1, dn), (x0, dn))]
    return Part().add(v, [[i * 4 + k, i * 4 + (k + 1) % 4, i * 4 + 4 + (k + 1) % 4, i * 4 + 4 + k] for i in range(len(ys_) - 1) for k in range(4)] + [[0, 1, 2, 3], [len(v) - 4 + k for k in range(4)]])
mesh = many(*[strip(x - 2, x + 2, -4, -8, M0 - 2, M1 + 8) for x in np.arange(-MX + 24, MX - 20, 39)], *[strip(-MX + 1, MX - 1, -8, -12, y + 2, y - 2) for y in np.arange(M0 - 28, M1 + 20, -39)])
decor('Deck_Fan_Mesh', mesh)
decor('Deck_Fan_Mesh_Frame', many(*[strip(x - 14, x + 14, 4, -2.5, M0 - 2, M1 + 6) for x in (-430, -143, 143, 430)], *[strip(x - 14, x + 14, 4, .2) for x in (-MX - 14, MX + 14)], strip(-MX - 28, MX + 28, 5, .2, M0 + 12, M0 - 4), strip(-MX - 28, MX + 28, 5, .2, M1 + 4, M1 - 16)), ('Mat_Sheet_Steel',))
g = Frame(W3(-MX, M1 + 19, -52), (1, 0, 0), (0, 1, 0)); decor('Deck_Fan_Shutters', slats(g, 2 * MX, M0 - M1 - 23, 7, 0), ('Mat_Sheet_Steel',))

# ------------------------------------------------------------------------------------------------ driver's hatch and hull machine gun
f0, p_ = round_rect(**HATCH), round_rect(**HATCH, grow=-13); body = lid(BOW, f0, p_, 30, HATCH_THICK - 30)
armour('Driver_Hatch', body, 'Cast')
hx, hy = HATCH['a'], HATCH['b'] - HATCH['l'] / 2
def pod(fr, a, b, w, l, c0, c1, r=24):
    lo, hi = round_rect(a, b, w, l, r, r, 3), round_rect(a, b, w - 30, l - 34, r * .7, r * .7, 3); return slab([fr.P(*q, c1) for q in hi], [fr.P(*q, c0) for q in lo])
armour('Driver_Hatch_Periscope_Covers', many(*[pod(BOW, hx + s * 125, hy + 118, 218, 168, 30, 88) for s in (1, -1)]), 'Cast')
def knuckles(fr, a0, a1, b, r, c, n, gap=2.5, k=8):
    p, w = Part(), (a1 - a0) / n
    for i in range(n): p.join(revolve([(0, a0 + i * w + gap / 2), (r, a0 + i * w + gap / 2), (r, a0 + (i + 1) * w - gap / 2), (0, a0 + (i + 1) * w - gap / 2)], fr.P(0, b, c), fr.u, even(k, 22.5)))
    return p
decor('Driver_Hatch_Hinge', many(knuckles(BOW, hx - 250, hx + 250, hy - 20, 17, 17, 7), box(BOW, hx - 268, hx + 268, hy - 64, hy - 38, 0, 16, bevel=(4, 30))))
decor('Driver_Hatch_Locks', many(*[revolve([(0, 0), (20, 0), (20, 8), (13, 13), (0, 13)], BOW.P(hx + s * 196, hy + 585, 30), BOW.n, even(10)) for s in (1, -1)]))
wedge = lambda fr, a0, a1, b0, b1, c, k: slab([fr.P(a, b, c) for a, b in ((a0 + k, b0 + k), (a1 - k, b0 + k), (a1 - k, b1 - k), (a0 + k, b1 - k))], [fr.P(a, b, 0) for a, b in ((a0, b0), (a1, b0), (a1, b1), (a0, b1))])
decor('Hull_Splash_Strips', many(wedge(BOW, -578, 70, 856, 919, 24, 20), wedge(BOW, -317, 317, 33, 115, 38, 22)), ('Mat_Sheet_Steel',))   # W, 34-28-376
# the housing: from the drawn outline on the plate up to a round mouth that looks forward and a little up
# half width about the gun, distance down the plate; M on 34-28-376
half = [(0, 249), (50, 256), (100, 283), (147, 340), (180, 385), (204, 427), (225, 514), (236, 602), (243, 690), (243, 750), (232, 790), (205, 812), (160, 819), (80, 819), (0, 819)]
loop = half + [(-a, b) for a, b in half[-2:0:-1]]
def resample(pts, n):
    P = [Vector(p) for p in pts + pts[:1]]; S = [0]
    for a, b in zip(P, P[1:]): S.append(S[-1] + (b - a).length)
    out, i = [], 0
    for k in range(n):
        s = S[-1] * k / n
        while S[i + 1] < s: i += 1
        out.append(P[i].lerp(P[i + 1], (s - S[i]) / (S[i + 1] - S[i])))
    return out
TILT, MOUTH, OPEN, BALL_R, NM = 31, 140, 99, 108, 28                       # M on the base: the mouth looks 31 degrees up, 280 across
GUN = Vector((HMG_X, 2120, ROOF - 292)); face = Vector((0, cos(TILT), sin(TILT))); upm = Vector((0, -sin(TILT), cos(TILT))); mouth = BOW.P(HMG_X, 697, 119)
seat = GUN + face * (mouth - GUN).dot(face)                    # where the gun's ball looks through the mouth
def shell(loop, o, r, bulge, K=7):
    """Rings of points from a loop on the plate to a circle of radius r about o: straight along the top, bulging at the sides."""
    A = [BOW.P(HMG_X + a, b) for a, b in resample(loop, NM)]; Q = [o + (Vector((1, 0, 0)) * sin(360 * i / NM) + upm * cos(360 * i / NM)) * r for i in range(NM)]; out = []
    for k in range(K):
        t = k / (K - 1)
        for i, (p, q) in enumerate(zip(A, Q)):
            c = cos(360 * i / NM); m = p.lerp(q, .5) + (BOW.n * 14 if c > 0 else BOW.v * 6); m = (p.lerp(q, .1) + BOW.n * bulge).lerp(m, abs(c) ** 1.5); out.append(p * (1 - t) ** 2 + m * 2 * t * (1 - t) + q * t * t)
    return out
inset = [(a * .85, 289 + (b - 249) * 515 / 570) for a, b in loop]; A, B = shell(loop, mouth, MOUTH, 125), shell(inset, seat, OPEN, 100); n = len(A)
fc = [(k * NM + i, k * NM + (i + 1) % NM, (k + 1) * NM + (i + 1) % NM, (k + 1) * NM + i) for k in range(6) for i in range(NM)]; fc += [tuple(n + q for q in reversed(f)) for f in fc]
fc += [(k + i, k + (i + 1) % NM, n + k + (i + 1) % NM, n + k + i) for k in (0, n - NM) for i in range(NM)]
armour('Hull_MG_Mantlet', Part().add(A + B, fc), 'Cast', sharp=45)
yaw = place('Hull_MG_Yaw', None, RIG, GUN, HULL); pitch = place('Hull_MG_Pitch', None, RIG, GUN, yaw); yaw.empty_display_size = pitch.empty_display_size = .15
armour('Hull_MG_Ball', revolve([(BALL_R * sin(a), -BALL_R * cos(a)) for a in range(0, 151, 15)] + [(46, 112), (36, 120), (0, 120)], GUN, (0, 1, 0), even(20)), 'Cast', origin=GUN, parent=pitch)
armour('Hull_MG_Barrel', revolve([(10, 120), (24, 120), (24, 261), (20, 268), (10, 268), (8, 266), (8, 122)], GUN, (0, 1, 0), even(12), closed=True), 'GunSteel', origin=GUN, parent=pitch)
muz = place('Hull_MG_Muzzle', None, RIG, GUN + Vector((0, 268, 0)), pitch); muz.empty_display_size = .1

# ------------------------------------------------------------------------------------------------ stern fittings
armour('Stern_Access_Hatch', lid(STERN, ring_pts(0, HATCH_S[1], HATCH_S[2], 32), ring_pts(0, HATCH_S[1], HATCH_S[2] - 13, 32), 8, PLATE - 8))
hv = HATCH_S[1]
decor('Stern_Hatch_Fittings', many(*[prism(STERN, ring_pts(232 * sin(a), hv - 232 * cos(a), 15, 6), 8, 19) for a in (0, 45, 90, 135, 225, 270, 315)],
      rail(lambda a, c: STERN.P(a, hv - 130, c + 8), -85, 85, 45, 7, 14), box(STERN, -54, 54, hv + 222, hv + 272, 8, 20), box(STERN, -54, 54, hv + 296, hv + 345, 0, 12), knuckles(STERN, -54, 54, hv + 284, 12, 12, 4)))
def exhaust(s):
    a0, v0, vb = s * PIPE_X, 406, 676; ho = [(a0 + 143 * cos(t), v0 + 143 * sin(t)) for t in range(180, 361, 20)]
    fl = prism(STERN, ho + [(a0 + 143, vb), (a0 - 143, vb)], 0, 14, [ring_pts(a0, 430, 62, 12)])
    def shell(ra, rb, back):
        g = []
        for b, k in [(v0 - back * sin(t), cos(t)) for t in (90, 67.5, 45, 22.5, 0)] + [(560, 1), (696, 1)]: g.append([STERN.P(a0 + ra * k * cos(t), b, 14 + rb * k * sin(t)) for t in range(0, 181, 20)])
        return g
    A, B = shell(98, 140, 112), shell(80, 122, 94); m, n = len(A), len(A[0]); v = [p for r in A for p in r] + [p for r in B for p in r]; q = m * n
    f = [(i * n + j, i * n + j + 1, (i + 1) * n + j + 1, (i + 1) * n + j) for i in range(m - 1) for j in range(n - 1)]; f += [tuple(q + k for k in reversed(x)) for x in f]
    f += [(i * n + j, (i + 1) * n + j, q + (i + 1) * n + j, q + i * n + j) for i in range(m - 1) for j in (0, n - 1)] + [((m - 1) * n + j, (m - 1) * n + j + 1, q + (m - 1) * n + j + 1, q + (m - 1) * n + j) for j in range(n - 1)]
    return fl.join(Part().add(v, f))
for s, k in ((-1, 'R'), (1, 'L')):                            # the stern frame's U runs to the left
    armour('Exhaust_Cover_' + k, exhaust(s), 'Cast', sharp=40)
    decor('Exhaust_Pipe_' + k, revolve([(50, 480), (56, 480), (56, 786), (50, 786)], STERN.P(s * PIPE_X, 0, 77), STERN.v, even(16), closed=True), ('Mat_Track_Steel',))
    decor('Exhaust_Bolts_' + k, many(*[prism(STERN, ring_pts(s * PIPE_X + a, b, 14, 6), 14, 25) for a, b in ((-120, 470), (-120, 610), (120, 470), (120, 610), (0, 280))]))
f2 = 1 / cos(STERN_ANGLE); spots = [(1178, 349), (1103, 277), (1031, 196), (959, 113), (895, 40), (1001, 349), (835, 349), (835, 452), (835, 547), (835, 633), (693, 633), (334, 638), (168, 638)]
decor('Hull_Stern_Bolts', many(*[bolt(STERN, s * a, h * f2, 18, 13) for a, h in spots for s in (1, -1)], bolt(STERN, 0, 638 * f2, 18, 13)))
e = STERN_H * f2
hinge = lambda s: many(box(STERN, s * 604 - 50, s * 604 + 50, e - 112, e - 16, 0, 12), box(STERN_LOW, s * 604 - 50, s * 604 + 50, 16, 100, 0, 12), revolve([(0, -56), (17, -56), (17, 56), (0, 56)], W3(-s * 604, STERN_Y - 13, STERN_H), (1, 0, 0), even(10)))
decor('Hull_Stern_Hinges', many(hinge(1), hinge(-1)))
decor('Deck_Hinges', many(*[many(box(DECKTOP, x - 52, x + 52, DJ + 4, DJ + 42, 0, 9), box(DECKTOP, x - 52, x + 52, DJ - 27, DJ - 4, 0, 9), knuckles(DECKTOP, x - 52, x + 52, DJ, 9, 9, 3)) for x in (-560, 0, 560)],
      *[many(box(DECKTOP, x - 32, x + 32, -1398, -1360, 8, 15), box(DECKTOP, x - 32, x + 32, -1424, -1408, 0, 9), revolve([(0, x - 32), (8, x - 32), (8, x + 32), (0, x + 32)], W3(0, -1403, H - 12), (1, 0, 0), even(8))) for x in (-165, 165)],
      *[box(STERN, s * 600 - 195, s * 600 + 195, 10, 45, 0, 9) for s in (1, -1)], *[box(DECKTOP, a, b, DJ - 13, DJ + 13, 0, 5) for a, b in ((-790, -616), (-504, -56), (56, 504), (616, 790))]))
decor('Deck_Handles', many(*[rail(lambda a, c, x=x: W3(x, a, H - c), -921, -1424, 82, 9, 40) for x in (-642, 642)]))

# ------------------------------------------------------------------------------------------------ tow hooks, spare shoes, lamp, rails, small things on the hull
hook = [(-62, 14), (-28, 34), (-22, 66), (-40, 92), (-72, 98), (-104, 88), (-128, 118), (-96, 140), (-42, 150), (14, 138), (66, 104), (112, 60), (140, 34), (72, 14)]
def tow_hook(fr, a, b, d=1):                                 # d = 1 opens up the plate, -1 down it
    f2 = Frame(fr.P(a, b, 0), fr.v * d, fr.n); return many(box(fr, a - 54, a + 54, *sorted((b - 76 * d, b + 84 * d)), 0, 14, bevel=(5, 30)), prism(f2, hook, -24, 24, bevel=(10, 30)))
def latch(fr, a, b):                                          # keeps a cable in the hook: two angle brackets, a pin between them, a lever on the pin
    p = Part()
    for q in (1, -1): p.join(prism(Frame(fr.P(a, b + 38 * q, 0), fr.u * q, fr.n), [(34, 0), (78, 0), (78, 9), (44, 9), (44, 46), (34, 46)], 0, 76))
    return p.join(tube([fr.P(a - 52, b, 32), fr.P(a + 52, b, 32)], 8)).join(box(fr, a - 13, a + 13, b - 58, b + 72, 24, 40, bevel=(5, 30)))
for s, k in ((1, 'R'), (-1, 'L')):
    decor('Tow_Hook_Front_' + k, many(tow_hook(BOW, s * 542, 1266), latch(BOW, s * 542, 1042)), sharp=40)
    decor('Tow_Hook_Rear_' + k, many(tow_hook(STERN_LOW, -s * 484, 268, -1), latch(STERN_LOW, -s * 484, 478)), sharp=40)
decor('Hull_Bow_Plugs', many(*[revolve([(0, 0), (36, 0), (34, 10), (20, 18), (0, 20)], BOW.P(s * 756, 1304), BOW.n, even(12)) for s in (1, -1)]))
rails = lambda: many(*[rail(lambda a, c: side(a, 118, c), y0, y1, RAIL_STAND) for y0, y1 in ((1352, 845), (775, 268), (198, -309), (-379, -886))])
both(decor, 'Grab_Rails', rails())
both(decor, 'Hull_Ring_Guard', wedge(SIDE, -936, -287, 6, 104, 22, 14), ('Mat_Sheet_Steel',))
plates = many(*[prism(TOP, [(s * a, b) for a, b in q], 0, 12) for s in (1, -1) for q in ([(868, 1392), (695, 1392), (695, 1300), (740, 1225), (868, 1225)], [(868, -15), (868, 205), (790, 205), (700, 90), (700, -15)], [(805 + 58 * cos(t), 1130 + 84 * sin(t)) for t in range(0, 360, 30)])])
decor('Roof_Cover_Plates', plates, ('Mat_Sheet_Steel',))
LX, LY, LH = -1142, 1640, 95                                  # M on the later plan: left side only
c = W3(LX, LY, LH)
decor('Headlight', many(revolve([(0, -96), (38, -90), (68, -66), (85, -22), (90, 26), (90, 48), (0, 48)], c, (0, 1, 0), even(20)), revolve([(0, 48), (84, 48), (84, 50), (48, 59), (0, 63)], c, (0, 1, 0), even(20), mat=1)), ('Mat_Fittings', 'Mat_Glass'))
lam = lambda y, d, c: Vector((-side(y, d, c).x, y, side(y, d, c).z))
decor('Headlight_Bracket', many(tube([W3(LX - 8, LY - 14, 226), W3(LX, LY - 14, 178)], 15), tube([lam(1585, 268, 14), lam(1520, 120, 14), lam(1478, 30, 14), lam(1470, 12, 11.5)], 11)))

# ------------------------------------------------------------------------------------------------ fenders: 4 mm sheet
FT, FI, FL = 4, 887, LOWER_HALF + 2; KNEE, TIPH = 2790, 730   # sheet; inner edge M on the later plan; its edge beside the hull side; the bend and the tip's depth, M on the base
fend = lambda *a, **k: both(decor, *a, ('Mat_Sheet_Steel',), **k)
x0, x1 = xo(FENDER_H + FT) + .5, FENDER_HALF; f0, r0 = ybi(FLOOR_H) + 6, -2650
fend('Fender_Middle', thicken([W3(x0, f0, FENDER_H), W3(x1 - 5, f0, FENDER_H), W3(x1, f0, FENDER_H + 26), W3(x0, r0, FENDER_H), W3(x1 - 5, r0, FENDER_H), W3(x1, r0, FENDER_H + 26)], [(0, 1, 4, 3), (1, 2, 5, 4)], FT, (0, 0, 1), [(W3(0, f0, 0), (0, 1, 0)), (W3(0, r0, 0), (0, 1, 0))]))
yc = yb(FENDER_H) + 10; tip = (FENDER_FRONT_Y, TIPH)
v = [W3(x, y, h) for x, y, h in ((FL, f0 + 1, FENDER_H), (x1, f0 + 1, FENDER_H), (FL, yc, FENDER_H), (FI, yc, FENDER_H), (FI, KNEE, FENDER_H), (x1, KNEE, FENDER_H), (FI, *tip), (x1, *tip), (x1, f0 + 1, FENDER_H + 26), (x1, KNEE - 10, FENDER_H + 26), (x1, FENDER_FRONT_Y - 19, TIPH + 18),
     (FI, beam_y + 6, beam_h), (FI, NOSE_Y + 10, NOSE_H))]
fc = [(0, 1, 5, 4, 3, 2), (4, 5, 7, 6), (1, 8, 9, 5), (5, 9, 10, 7), (3, 4, 6, 12, 11)]
fend('Fender_Front', thicken(v, fc, FT, (0, 0, 1), [(W3(0, f0 + 1, 0), (0, 1, 0))]), sharp=20)
fend('Fender_Front_Ridge', prism(Frame((0, 0, 0), (0, 1, 0), (0, 0, 1)), [(KNEE - 46, ROOF - FENDER_H), (KNEE - 6, ROOF - FENDER_H), (KNEE - 16, ROOF - FENDER_H + 14), (KNEE - 36, ROOF - FENDER_H + 14)], 1270, x1))
wide = lambda q: slab([W3(FL, y, h) for y, h in q], [W3(xo(h) - 1, y, h) for y, h in q])      # closes the step between the wide plates' cut edges and the fender
fend('Fender_Seals', many(wide([(yb(EAR_B) + 1, EAR_B + 1), (yb(EAR_B) + 70, FENDER_H - .5), (ybi(FLOOR_H) + 1, FENDER_H - .5), (ybi(FLOOR_H) + 1, FLOOR_H + 1)]), wide([(ys(EAR_S) - 1, EAR_S + 1), (ys(EAR_S) - 65, FENDER_H - .5), (ysi(FLOOR_H) - 1, FENDER_H - .5), (ysi(FLOOR_H) - 1, FLOOR_H + 1)])))
st = [(-2650, 0), (-2735, 9), (-2795, 26), (-2850, 47), (-2900, 74), (-2952, 104), (FENDER_REAR_Y, 135)]; RI = 895
yq = -2705; hq = FENDER_H + 9 * (-2650 - yq) / 85
v = [W3(FL, -2651, FENDER_H), W3(x1, -2651, FENDER_H), W3(FL, yq, hq), W3(RI, yq, hq), W3(x1, yq, hq)]; fc = [(0, 1, 4, 3, 2)]; a, b = 3, 4
for y, d in st[1:]: k = len(v); v += [W3(RI, y, FENDER_H + d), W3(x1, y, FENDER_H + d)]; fc.append((a, b, k + 1, k)); a, b = k, k + 1
k = len(v); v += [W3(RI, -2890, STERN_H - 56 + 4)]; fc.append((3, *range(5, k, 2), k))
fend('Fender_Rear', thicken(v, fc, FT, (0, 0, 1), [(W3(0, -2651, 0), (0, 1, 0))]), sharp=30)

# ------------------------------------------------------------------------------------------------ what the tank carries outside
FZ = ROOF - FENDER_H                                          # the fenders' top
# side fuel tanks: two on the right, one on the left behind. Ends and straps M on the later plan; section M on two scans: x 1225 to 1240, 25 to 60 below the roof, r 178 to 186
TANK_X, TANK_H, TANK_R, TANK_L = 1238, 45, 181, 1004
TANKS = (('R_Front', 1, -333, (-600, -1072)), ('R_Rear', 1, -1346, (-1610, -2092)), ('L_Rear', -1, -1353, (-1617, -2094)))
SECT = Frame(W3(ROOF_HALF, 0, 0), SIDE.v, SIDE.n)             # across the leaning side: a down the slope, b off it, c aft
rel = W3(TANK_X, 0, TANK_H) - SECT.o; TA, TB = rel.dot(SECT.u), rel.dot(SECT.v)
def band(pts, out, y0, y1, t, mat=0):
    """A flat strap along pts in SECT, t thick on the side of `out`."""
    n = len(pts); V = [SECT.P(a + u * k, b + v * k, c) for (a, b), (u, v) in zip(pts, out) for k, c in ((0, y0), (t, y0), (t, y1), (0, y1))]
    return Part().add(V, [(i * 4 + k, i * 4 + (k + 1) % 4, i * 4 + 4 + (k + 1) % 4, i * 4 + 4 + k) for i in range(n - 1) for k in range(4)] + [(0, 1, 2, 3), tuple(len(V) - 4 + k for k in range(4))], mat)
def fuel_tank(y, grips):
    c = W3(TANK_X, y, TANK_H); p = revolve([(0, 7), (166, 7), (169, 0), (TANK_R, 0), (TANK_R, TANK_L), (169, TANK_L), (166, TANK_L - 7), (0, TANK_L - 7)], c, (0, -1, 0), even(40))
    p.join(revolve([(0, TANK_R - 6), (32, TANK_R - 6), (32, TANK_R + 9), (20, TANK_R + 11), (20, TANK_R + 20), (0, TANK_R + 20)], c + Vector((0, -TANK_L / 2, 0)), (0, 0, 1), even(16)))
    for e, d in [((-7, 1), (-TANK_L + 7, -1))[i] for i in grips]: p.join(tube([c + Vector((x, e + d * q, 0)) for x, q in ((-66, 0), (-66, 24), (-56, 34), (56, 34), (66, 24), (66, 0))], 7))      # a handle in each end
    return p
def tank_rest(ys_):
    """Under each strap a strip on the slope with a saddle and two lugs; a rod joins the strips."""
    p, R, w = Part(), TANK_R + .5, 20
    arc_ = [(TA + R * sin(t), TB - R * cos(t)) for t in range(36, -33, -6)]
    for y in ys_:
        f = Frame(SECT.P(0, 0, -y), SECT.u, SECT.v); p.join(prism(f, [(6, 0), (2 * TA - 6, 0), (2 * TA - 6, 10), (arc_[0][0], 10), *arc_, (arc_[-1][0], 10), (6, 10)], -w, w))
        for a in (28, 2 * TA - 28): p.join(prism(f, [(a - 16, 10), (a + 16, 10), (a + 12, 40), (a - 12, 40)], -w + 4, w - 4)).join(revolve([(0, -w - 6), (8, -w - 6), (8, w + 6), (0, w + 6)], f.P(a, 27), f.n, even(8)))
    return p.join(tube([SECT.P(94, 20, -ys_[0] - 80), SECT.P(94, 20, -ys_[1] + 80)], 10))
def tank_straps(ys_):
    p, R = Part(), TANK_R + 1; L0 = (28, 38); d = math.hypot(TA - L0[0], TB - L0[1]); a0 = math.degrees(math.atan2(TB - L0[1], TA - L0[0])) + math.degrees(math.asin(R / d)); t0 = a0 + 90
    ring_ = [(cos(t0 + (90 - t0) * 2 * i / 24), sin(t0 + (90 - t0) * 2 * i / 24)) for i in range(25)]; run = [L0] + [(TA + R * u, TB + R * v) for u, v in ring_] + [(2 * TA - L0[0], L0[1])]
    for y in ys_: p.join(band(run, [ring_[0]] + ring_ + [ring_[-1]], -y - 18, -y + 18, 4))
    return p
for k, s, y, ys_ in TANKS:                                   # the two on the right stand end to end: no handles between them
    m = (lambda p: p) if s > 0 else (lambda p: p.mirror())
    decor('Fuel_Tank_' + k, m(fuel_tank(y, {'R_Front': (0,), 'R_Rear': (1,)}.get(k, (0, 1)))), ('Mat_Sheet_Steel',)); decor('Fuel_Tank_Brackets_' + k, m(tank_rest(ys_))); decor('Fuel_Tank_Straps_' + k, m(tank_straps(ys_)))

# stowage boxes on the fenders, clear of the foot of the leaning side. Left, the gun's tools: ends M on the later plan, height M there and on the base.
# Right, under the fuel tanks: ends M on hull plan 34-28-143-5, height M on the base
BX0, BX1 = 1318, 1484
def stowage(y0, y1, z1, lid_, hinges, latches, handles):
    f = Frame((0, 0, 0), (0, 1, 0), (0, 0, 1)); p = many(box(f, y0, y1, FZ + 3, z1 - lid_, BX0, BX1), box(f, y0 - 3, y1 + 3, z1 - lid_, z1, BX0 - 3, BX1 + 3, bevel=(4, 30)))
    for y in (y0 + 90, y1 - 90): p.join(box(f, y - 25, y + 25, FZ, FZ + 3, BX0 + 4, BX1 - 4))                                  # skids
    for y in hinges: p.join(revolve([(0, y - 26), (6, y - 26), (6, y + 26), (0, y + 26)], (BX0 - 9, 0, z1 - lid_), (0, 1, 0), even(8))).join(box(f, y - 26, y + 26, z1 - lid_ - 44, z1 - lid_ - 5, BX0 - 3, BX0))
    for y in latches: p.join(box(f, y - 17, y + 17, z1 - lid_ - 62, z1 - lid_ - 6, BX1, BX1 + 5)).join(tube([(BX1 + 8, y - 11, z1 - lid_ - 40), (BX1 + 8, y - 11, z1 - 4), (BX1 - 2, y - 11, z1 + 3), (BX1 - 2, y + 11, z1 + 3), (BX1 + 8, y + 11, z1 - 4), (BX1 + 8, y + 11, z1 - lid_ - 40)], 2.5, 6))
    for e, d in ((y0, -1), (y1, 1)):
        if handles: zq = FZ + .55 * (z1 - FZ); p.join(tube([(x, e + d * q, zq - dz) for x, q, dz in ((1350, 0, 0), (1350, 14, 0), (1352, 20, 6), (1360, 22, 34), (1442, 22, 34), (1450, 20, 6), (1452, 14, 0), (1452, 0, 0))], 5))
        for x in (BX0 + 34, BX1 - 34): p.join(prism(Frame((x, e, FZ), (0, d, 0), (0, 0, 1)), [(0, 0), (38, 0), (38, 5), (5, 5), (5, 40), (0, 40)], -16, 16)).join(prism(TOP_AT(x, e + d * 22, FZ + 5), ring_pts(0, 0, 9, 6), 0, 9))
    return p
TOP_AT = lambda x, y, z: Frame((x, y, z), (1, 0, 0), (0, 1, 0))
decor('Stowage_Box_L', stowage(600, 1862, ROOF - 266, 26, (660, 1231, 1802), (782, 1680), True).mirror(), ('Mat_Sheet_Steel',))
decor('Stowage_Box_R', stowage(-1853, -880, FZ + 104, 18, (-1740, -990), (-1688, -1066), False), ('Mat_Sheet_Steel',))

# the two-man saw on the left side: M on the later plan. A wooden guard in two halves covers the teeth, as on 34-28-143-5
SY0, SY1, SYM = -152, 840, 344; low_ = lambda y: 471 - 89 * abs(y - SYM) / (SY1 - SYM)            # its ends, its middle, its lower edge
LSIDE = Frame(Vector((-SIDE.o.x, 0, SIDE.o.z)), (0, 1, 0), Vector((-SIDE.v.x, 0, SIDE.v.z))); assert LSIDE.n.x < 0             # left side: a forward, b down the slope, c off it
blade = prism(LSIDE, [(SY0, 322), (SYM, 322), (SY1, 322), (SY1, low_(SY1)), (SYM, low_(SYM)), (SY0, low_(SY0))], 12, 15); wood = Part()
for a, b in ((SY0 + 18, SYM - 3), (SYM + 3, SY1 - 18)): wood.join(prism(LSIDE, [(a, low_(a) - 16), (b, low_(b) - 16), (b, low_(b) + 14), (a, low_(a) + 14)], 6, 11, mat=1)).join(prism(LSIDE, [(a, low_(a) - 16), (b, low_(b) - 16), (b, low_(b) + 14), (a, low_(a) + 14)], 16, 21, mat=1))
for y in (SY0 - 12, SY1 + 12):
    wood.join(revolve([(0, 218), (13, 219), (17, 228), (16, 290), (13, 318), (0, 318)], LSIDE.P(y, 0, 24), LSIDE.v, even(12), mat=1))
    blade.join(revolve([(0, 318), (16, 318), (16, 392), (0, 392)], LSIDE.P(y, 0, 24), LSIDE.v, even(12)))
decor('Saw', blade.join(wood), ('Mat_Bare_Steel', 'Mat_Wood'))
decor('Saw_Clips', many(*[prism(Frame(LSIDE.P(y, 0, 0), LSIDE.v, LSIDE.n), [(286, 0), (318, 0), (318, 17), (338, 17), (338, 21), (312, 21), (312, 5), (286, 5)], -20, 20) for y in (60, 640)],
      *[prism(Frame(LSIDE.P(y, 0, 0), LSIDE.v, LSIDE.n), [(low_(y) + 20, 0), (low_(y) + 52, 0), (low_(y) + 52, 5), (low_(y) + 25, 5), (low_(y) + 25, 27), (low_(y) + 2, 27), (low_(y) + 2, 23), (low_(y) + 20, 23)], -20, 20) for y in (60, 640)]))

# two tow cables on the right fender, an eye at each end: places M on the later plan, eye and rope M there and on 34-28-143-5
ROPE, EYE_W, LOOP = 14, 58, 17                                # rope radius; the eye's loop: half width and thickness, to the middle of its bar
def cable_end(f):
    """In f: a runs to the tip, b across, c off the surface. The rope comes in at a = 0."""
    oct_ = lambda a, w, h: [f.P(a, b, c) for b, c in ((-w, -h * .5), (-w * .75, -h), (w * .75, -h), (w, -h * .5), (w, h * .5), (w * .75, h), (-w * .75, h), (-w, h * .5))]
    p = slab(oct_(150, 54, 17), oct_(20, 27, 22)); p.join(revolve([(0, 0), (22, 0), (24, 4), (24, 16), (22, 20), (0, 20)], f.o, f.u, even(16)))
    half = [(138, 34), (190, 42), (240, 53), (275, 57.5), (301, EYE_W)]; return p.join(tube([f.P(a, -b) for a, b in half] + [f.P(301 + EYE_W * cos(t), EYE_W * sin(t)) for t in range(-75, 76, 15)] + [f.P(a, b) for a, b in reversed(half)], LOOP, 10))
TILT_B = 24.5
ENDS = {'Outer': (Frame((1415, 1724, FZ + 25), (0, 1, 0), (-1, 0, 0)), Frame((1470, -2199, FZ + 77), (0, -1, 0), (0, 0, 1))),
        'Inner': (Frame(side(1724, 505, 25), (0, 1, 0), SIDE.v), Frame((1339, -2199, FZ + 47), (0, -1, 0), (cos(TILT_B), 0, -sin(TILT_B))))}
over = lambda x: [(x, -720, FZ + 15), (x, -775, FZ + 32), (x, -825, FZ + 88), (x, -866, FZ + 122), (x, -920, FZ + 126), (x, -1366, FZ + 126), (x, -1800, FZ + 126), (x, -1880, FZ + 125)]        # up over the box and along it
WAY = {'Outer': [(1429, 1590, FZ + 17), (1450, 1500, FZ + 15), (1468, 1410, FZ + 15), (1474, 1310, FZ + 15), (1474, 300, FZ + 15)] + over(1472)[:-1] + [(1471, -1890, FZ + 124), (1470, -2010, FZ + 104), (1470, -2100, FZ + 84)],
       'Inner': [(1297, 1600, FZ + 53), (1316, 1510, FZ + 31), (1331, 1420, FZ + 17), (1337, 1330, FZ + 15), (1337, 300, FZ + 15)] + over(1342)[:-1] + [(1341, -1890, FZ + 123), (1340, -2000, FZ + 88), (1339, -2100, FZ + 56)]}
for k in ('Outer', 'Inner'):
    a, b = ENDS[k]; way = [a.P(10, 0), a.P(-40, 0)] + [Vector(q) for q in WAY[k]] + [b.P(-40, 0), b.P(10, 0)]
    fine = [way[0]]                                           # rounded: a point a third of the way along each side of a corner
    for p, q, r in zip(way, way[1:], way[2:]): c0, c1 = min(60, (q - p).length / 3), min(60, (r - q).length / 3); fine += [q + (p - q).normalized() * c0, q + (r - q).normalized() * c1]
    decor('Tow_Cable_' + k, many(cable_end(a), cable_end(b)).join(tube(fine + [way[-1]], ROPE, 10, mat=1)), ('Mat_Fittings', 'Mat_Bare_Steel'), sharp=40)
clip = lambda x, y: tube([(x + 20 * a, y, FZ + 15 + b) for a, b in [(-1, -15)] + [(cos(t), 20 * sin(t)) for t in range(180, -1, -30)] + [(1, -15)]], 4)
stud = lambda f, a, h: many(revolve([(0, 0), (9, 0), (9, h + 10), (0, h + 10)], f.P(a, 0, -25), f.n, even(10)), prism(Frame(f.P(a, 0, -25), f.v, f.n.cross(f.v)), round_rect(0, 0, 128, 34, 8, 8, 2), h, h + 6), prism(Frame(f.P(a, 0, -25), f.v, f.n.cross(f.v)), ring_pts(0, 0, 15, 6), h + 6, h + 16))
fa, fb = ENDS['Outer'][0], ENDS['Inner'][0]; fa = Frame(fa.o, fa.u, fa.v if fa.n.z > 0 else -fa.v); fb = Frame(fb.o, fb.u, fb.v if fb.n.x > 0 else -fb.v)
decor('Tow_Cable_Clips', many(*[clip(a + (b - a) * max(0, 300 - y) / 1020, y) for a, b in ((1474, 1472), (1337, 1342)) for y in (1210, 620, 30, -560)], stud(fa, 285, 45), stud(fb, 285, 45)))

# ------------------------------------------------------------------------------------------------ track shoes (own frame: pin to pin along +Y, wheels on the +Z side)
ZI, ZO = SHOE_THICK - PIN_UP, -PIN_UP                         # running face and tread, from the pin line
EYE = [(8, ZI - .5), (-1, 18.5), (-9, 13), (-14, 5), (-15, -2), (-12, -9), (-5, -13), (4, ZO)]     # rounded eye round the pin
E9 = [-250, -195, -139, -84, -28, 28, 84, 139, 195, 250]      # nine fingers: the horned shoe has the odd five, the plain one the even four
def shoe(horned):
    p, gap, wall = Part(), 1.5, 6; own = range(0, 9, 2) if horned else range(1, 9, 2); fing = [(E9[i] + (gap if i else 0), E9[i + 1] - (gap if i < 8 else 0)) for i in own]
    xs = sorted({-250., 250.} | {x for q in fing for x in q} | {x for a, b in zip(E9, E9[1:]) for x in (a + wall + gap, b - wall - gap)}); ys_ = [19, 32, 79, 93, 140, 153]
    pocket = lambda x, j: j in (1, 3) and any(a + wall < x < b - wall for a, b in zip(E9, E9[1:]))
    hx_, hy_ = (E9[4] + gap, E9[5] - gap), (32, 140); ishorn = lambda x, y: horned and hx_[0] < x < hx_[1] and hy_[0] < y < hy_[1]
    V, F, key = [], [], {}
    def P(x, y, z):
        k = (round(x, 3), round(y, 3), round(z, 3))
        if k not in key: key[k] = len(V); V.append(k)
        return key[k]
    n, m = len(xs) - 1, len(ys_) - 1; zo = lambda i, j: ZO + 9 if pocket((xs[i] + xs[i + 1]) / 2, j) else ZO
    for i in range(n):
        for j in range(m):
            a, b, c, d = xs[i], xs[i + 1], ys_[j], ys_[j + 1]; z = zo(i, j); F.append((P(a, c, z), P(b, c, z), P(b, d, z), P(a, d, z)))
            if not ishorn((a + b) / 2, (c + d) / 2): F.append((P(a, c, ZI), P(b, c, ZI), P(b, d, ZI), P(a, d, ZI)))
            if i < n - 1 and zo(i + 1, j) != z: F.append((P(b, c, z), P(b, d, z), P(b, d, zo(i + 1, j)), P(b, c, zo(i + 1, j))))
            if j < m - 1 and zo(i, j + 1) != z: F.append((P(a, d, z), P(b, d, z), P(b, d, zo(i, j + 1)), P(a, d, zo(i, j + 1))))
            if i in (0, n - 1): x = xs[0] if i == 0 else xs[-1]; F.append((P(x, c, ZI), P(x, d, ZI), P(x, d, z), P(x, c, z)))
        for y, flip in ((ys_[0], lambda t: t), (ys_[-1], lambda t: PITCH - t)):
            a, b = xs[i], xs[i + 1]; g = next((q for q in fing if q[0] - .01 <= a and b <= q[1] + .01), None)
            if not g: F.append((P(a, y, ZI), P(b, y, ZI), P(b, y, ZO), P(a, y, ZO))); continue
            arc = [(y, ZI)] + [(flip(t), z) for t, z in EYE] + [(y, ZO)]; F += [(P(a, *r), P(b, *r), P(b, *q), P(a, *q)) for r, q in zip(arc, arc[1:])]
            for x in (a, b):
                if x in g: F.append(tuple(P(x, *r) for r in arc))
    if horned:
        hxs = [x for x in xs if hx_[0] <= x <= hx_[1]]; hys = [y for y in ys_ if hy_[0] <= y <= hy_[1]]
        rim = [(x, hys[0]) for x in hxs] + [(hxs[-1], y) for y in hys[1:-1]] + [(x, hys[-1]) for x in reversed(hxs)] + [(hxs[0], y) for y in reversed(hys[1:-1])]; last = [P(x, y, ZI) for x, y in rim]
        for z, kx, y0, y1 in ((55, .80, 38, 134), (104, .58, 56, 116), (146, .44, 70, 102), (155, .22, 78, 94)):
            now = [P(x * kx, y0 + (y - 32) / 108 * (y1 - y0), z) for x, y in rim]; F += [(last[i], last[(i + 1) % len(rim)], now[(i + 1) % len(rim)], now[i]) for i in range(len(rim))]; last = now
        F.append(tuple(last))
    p.add(V, F, 0, tidy=True)
    if horned:                                                # the pins' ends, seen on the shoe whose eyes reach the edge
        for y in (0, PITCH): p.join(revolve([(0, 250), (11, 250), (11, 256), (0, 256)], (0, y, 0), (1, 0, 0), even(8))).join(revolve([(0, -258), (12, -258), (12, -250), (0, -250)], (0, y, 0), (1, 0, 0), even(8)))
    return p
SHOE_H, SHOE_P = shoe(True), shoe(False)
# five spare shoes on the bow, plain and horned in turn, bolted through the plain ones; W, 34-28-376
spare = Part()
for i in range(5):
    m = Matrix((-BOW.v, BOW.u, BOW.n)).transposed().to_4x4(); m.translation = BOW.P((i - 2.5) * PITCH, 1215, 12 + PIN_UP); spare.join(SHOE_H if i % 2 else SHOE_P, m)
    if i % 2 == 0: spare.join(many(*[many(prism(BOW, ring_pts((i - 2) * PITCH, 1215 + s * 195, 15, 6), 12 + SHOE_THICK, 60), prism(BOW, ring_pts((i - 2) * PITCH, 1215 + s * 195, 18, 8), 0, 12)) for s in (1, -1)]))
decor('Spare_Shoes', spare, ('Mat_Track_Steel',), sharp=40)

# ------------------------------------------------------------------------------------------------ wheels
def spoked(n, hub, rim, face, cone, groove, ribs, small, large, rib_w, phase=0, mirror_ribs=True):
    """One casting: a hub, a web that parts into two dished discs, two rims, and ribs and holes in each disc.
    hub = (radius, end), rim = (inner r, outer r, near x, far x), face = (r of the split, x), cone = x of the disc's outer face at the rim,
    groove = (floor r, floor x, x of the disc's inner face at the rim), ribs = free edge x at five radii from hub to rim,
    small, large = (centre r, hole r) or None. x counts from the wheel's own middle plane. Same shape on both sides."""
    R0, HXE = hub; R4, RO, XI, XR = rim; R2, xw = face; Rg, xg0, xg4 = groove; R1 = (R0 + R2) / 2; R3 = (R2 + R4) / 2; step = 360 / n; RR = (R0, R1, R2, R3, R4); V, F, key = [], [], {}
    xf = lambda r: xw if r <= R2 else xw + (cone - xw) * (r - R2) / (R4 - R2); xg = lambda r: xg0 + (xg4 - xg0) * (r - Rg) / (R4 - Rg); dl = lambda r: math.degrees(math.asin(rib_w / 2 / r))
    def P(x, r, t):
        c = (x, r * cos(t + phase), r * sin(t + phase)); k = tuple(round(q, 3) for q in c)
        if k not in key: key[k] = len(V); V.append(c)
        return key[k]
    ang3 = lambda r, k: (k * step + dl(r), (k + .5) * step, (k + 1) * step - dl(r))
    def ang5(r, k): a, m, b = ang3(r, k); return a, (a + m) / 2, m, (m + b) / 2, b
    full3 = lambda r: [t for k in range(n) for t in ang3(r, k)]; full5 = lambda r: [t for k in range(n) for t in ang5(r, k)]
    def band(A, x0, r0, B, x1, r1):
        for i in range(len(A)): j = (i + 1) % len(A); F.append((P(x0, r0, A[i]), P(x0, r0, A[j]), P(x1, r1, B[j]), P(x1, r1, B[i])))
    def around(loop, hole): F.extend((loop[i], loop[(i + 1) % len(loop)], hole[(i + 1) % len(loop)], hole[i]) for i in range(len(loop)))
    def hole_pts(cr, hr, k, x, locals_):
        out = []
        for l in locals_:
            a, r = hr * cos(l), cr + hr * sin(l); rr = math.hypot(a, r); out.append(P(x(rr) if callable(x) else x, rr, (k + .5) * step - math.degrees(math.atan2(a, r))))
        return out
    eight, ten = (225, 270, 315, 0, 45, 90, 135, 180), (222, 270, 318, 2, 42, 66, 90, 114, 138, 178); ends = {}
    for s in (1, -1):
        for k in range(n):
            a0, m0, b0 = ang3(R0, k); a1, m1, b1 = ang3(R1, k); a2, m2, b2 = ang3(R2, k); a3, m3, b3 = ang3(R3, k); q = ang5(R4, k)
            # the flat middle; angles grow against the hole's local direction, so b is on its left
            loop = [P(s * xw, R0, b0), P(s * xw, R0, m0), P(s * xw, R0, a0), P(s * xw, R1, a1), P(s * xw, R2, a2), P(s * xw, R2, m2), P(s * xw, R2, b2), P(s * xw, R1, b1)]
            if small: h = hole_pts(small[0], small[1], k, s * xw, eight); around(loop, h); ends.setdefault(k, []).append(h)
            else: c = P(s * xw, R1, m1); F.extend(((loop[0], loop[1], c, loop[7]), (loop[1], loop[2], loop[3], c), (c, loop[3], loop[4], loop[5]), (loop[7], c, loop[5], loop[6])))
            # the dished disc, outer and inner face, and its hole
            X = lambda r: s * xf(r); G = lambda r: s * xg(r); rg = max(R3, Rg + 1)
            lo = [P(s * xw, R2, b2), P(s * xw, R2, m2), P(s * xw, R2, a2), P(X(R3), R3, a3), *[P(s * cone, R4, t) for t in q], P(X(R3), R3, b3)]
            g3 = ang3(Rg, k); li = [P(s * xg0, Rg, g3[2]), P(s * xg0, Rg, g3[1]), P(s * xg0, Rg, g3[0]), P(G(R3), R3, a3), *[P(s * xg4, R4, t) for t in q], P(G(R3), R3, b3)]
            ho, hi = hole_pts(large[0], large[1], k, X, ten), hole_pts(large[0], large[1], k, G, ten); around(lo, ho); around(li, hi); around(ho, hi)
            na = ang3(Rg, k + 1)[0], ang3(R3, k + 1)[0], ang5(R4, k + 1)[0]
            F.append((P(s * xg0, Rg, g3[2]), P(s * xg0, Rg, na[0]), P(G(R3), R3, na[1]), P(G(R3), R3, b3))); F.append((P(G(R3), R3, b3), P(G(R3), R3, na[1]), P(s * xg4, R4, na[2]), P(s * xg4, R4, q[4])))
            # hub and rim between the ribs
            F.extend((P(s * xw, R0, t), P(s * xw, R0, u), P(s * ribs[0], R0, u), P(s * ribs[0], R0, t)) for t, u in ((a0, m0), (m0, b0))); F.extend((P(s * cone, R4, t), P(s * cone, R4, u), P(s * ribs[4], R4, u), P(s * ribs[4], R4, t)) for t, u in zip(q, q[1:]))
            # the rib between this sector and the next
            web = [(P(s * xf(r), r, ang3(r, k)[2]), P(s * xf(r), r, ang3(r, k + 1)[0])) for r in RR]; free = [(P(s * x, r, ang3(r, k)[2]), P(s * x, r, ang3(r, k + 1)[0])) for r, x in zip(RR, ribs)]
            for j in range(4):
                for i in (0, 1): F.append((web[j][i], web[j + 1][i], free[j + 1][i], free[j][i]))
                F.append((free[j][0], free[j][1], free[j + 1][1], free[j + 1][0]))
        band(full3(R0), s * ribs[0], R0, full3(R0), s * HXE, R0); F.append(tuple(P(s * HXE, R0, t) for t in full3(R0)))
        A = full5(R4); band(A, s * ribs[4], R4, A, s * XR, R4); band(A, s * XR, R4, A, s * XR, RO); band(A, s * XR, RO, A, s * XI, RO); band(A, s * XI, RO, A, s * XI, R4); band(A, s * XI, R4, A, s * xg4, R4)
    band(full3(Rg), xg0, Rg, full3(Rg), -xg0, Rg)
    for h in ends.values(): around(h[0], h[1])
    return V, F, [t + phase for t in full5(R4)]
def ring_x(profile, angles, x, mat): return revolve(profile, (x, 0, 0), (1, 0, 0), angles, mat, closed=True)
dome = lambda x, r, l, s: revolve([(0, s * x), (r, s * x), (r, s * (x + l * .2)), (r * .82, s * (x + l * .68)), (r * .5, s * (x + l * .92)), (0, s * (x + l))], (0, 0, 0), (1, 0, 0), even(20))
move = lambda p, d: Part().join(p, Matrix.Translation(Vector(d)))
near, far = TYRE_GAP / 2, TYRE_GAP / 2 + TYRE_W
V, F, A = spoked(12, (112, 128), (318, 338, near, far), (200, 12), 105, (214, 8, 88), (116, 84, 68, 92, 158), (156, 13), (262, 31), 10)
wheel = Part().add(V, F, 0)
for s in (1, -1): wheel.join(ring_x([(338, s * near), (338, s * far), (398, s * (far - 3)), (WHEEL_R, s * (far - 16)), (WHEEL_R, s * (near + 16)), (398, s * (near + 3))], A, 0, 1))
wheel.join(dome(128, 78, 66, 1))
for k, s in (('L', -1), ('R', 1)):
    p = wheel if s > 0 else wheel.mirror()
    for i, y in enumerate(AXLES):
        if i == 0: first = emit(f'Wheel_{k}_0', p, GEAR, ['MildSteel', 'Rubber'], origin=(0, 0, 0), mesh_name='Wheel_' + k); first.location = Vector((s * TRACK_X, y, AXLE_Z)) / 1000
        else: place(f'Wheel_{k}_{i}', first.data, GEAR, (s * TRACK_X, y, AXLE_Z))

# ------------------------------------------------------------------------------------------------ the track's path: pins 172 apart round sprocket, belly run, idler and wheel tops
# On sprocket and idler a shoe lies flat on the rim at its middle, so its pins stand further out. For the sprocket that gives 28.6 degrees a shoe; the later plan draws about 28.
# The six rollers push one horn at a time, with room between them: 12 shoes a turn is an average the slipping shoes keep, not a circle of radius 332 that the pins lie on.
INNER = SHOE_THICK - PIN_UP; lying = lambda r: math.hypot(r + INNER, PITCH / 2); R_PIN_S, RI_, RW = lying(SPROCKET_R), lying(IDLER_R), WHEEL_R + INNER
def tangent(c0, r0, c1, r1):
    """Outer tangent from circle 0 to circle 1, both kept on its left: returns the two touching points."""
    c0, c1 = np.array(c0, float), np.array(c1, float); d = c1 - c0; L_ = np.hypot(*d); d /= L_; k = (r0 - r1) / L_; q = np.array((d[1], -d[0])); n_ = d * k + q * math.sqrt(1 - k * k); return c0 + n_ * r0, c1 + n_ * r1
def arc(c, r, p, q):
    a0 = math.atan2(p[1] - c[1], p[0] - c[0]); a1 = math.atan2(q[1] - c[1], q[0] - c[0])
    while a1 < a0 - 1e-9: a1 += 2 * math.pi
    m = max(2, int((a1 - a0) / rad(1)) + 1); return [(c[0] + r * math.cos(a0 + (a1 - a0) * i / m), c[1] + r * math.sin(a0 + (a1 - a0) * i / m)) for i in range(m + 1)]
def path(idler_y):
    """Counter-clockwise in (y, z) seen from the right: along the ground forward, round the idler, back over the wheel tops, round the sprocket."""
    S, I, W1, W5 = (SPROCKET_Y, SPROCKET_Z), (idler_y, IDLER_Z), (AXLES[0], AXLE_Z), (AXLES[4], AXLE_Z); RT = RW + 2       # a straight shoe over a round tyre: a little air on top,
    G1, G5 = (AXLES[0] + 16, AXLE_Z), (AXLES[4] - 16, AXLE_Z)                                                                  # and a wider corner under the end wheels
    a, b = tangent(G5, RW, G1, RW); c, d = tangent(G1, RW, I, RI_); e, g_ = tangent(I, RI_, W1, RT); h, i = tangent(W5, RT, S, R_PIN_S); j, k = tangent(S, R_PIN_S, G5, RW); top = AXLE_Z + RT
    pts = [tuple(a)] + arc(G1, RW, b, c) + arc(I, RI_, d, e) + [tuple(g_)]
    for y0, y1 in zip(AXLES, AXLES[1:]): pts += [(y0 + (y1 - y0) * t / 12, top - SAG * 4 * (t / 12) * (1 - t / 12)) for t in range(13)]
    return pts + arc(S, R_PIN_S, i, j) + arc(G5, RW, k, a), g_
def lay(idler_y, start):
    P_, _ = path(idler_y); Q = [np.array(p) for p in P_]; Q = [q for i, q in enumerate(Q) if i == 0 or np.hypot(*(q - Q[i - 1])) > .01]; n = len(Q); pins, seg, pos = [], 0, 0.; at = np.array(start, float)
    # begin at the point of the path nearest to `start`, then step chord by chord
    best = min(((np.hypot(*(Q[i] + (Q[(i + 1) % n] - Q[i]) * t - at)), i, t) for i in range(n) for t in np.linspace(0, 1, 21)[:-1])); i, t = best[1], best[2]; p = Q[i] + (Q[(i + 1) % n] - Q[i]) * t; pins.append(p); travelled = 0
    for _ in range(SHOES):
        while True:
            a, b = Q[i % n], Q[(i + 1) % n]
            if np.hypot(*(b - p)) >= PITCH: break
            i += 1; t = 0
        lo, hi = t, 1.
        for _k in range(40): m = (lo + hi) / 2; lo, hi = (m, hi) if np.hypot(*(a + (b - a) * m - p)) < PITCH else (lo, m)
        t = hi; q = a + (b - a) * t; p = q; pins.append(q)
    return pins
def gap(idler_y):
    pins = lay(idler_y, (0, PIN_UP)); return pins[-1][0] - pins[0][0]       # on the ground run: positive = the chain laps itself, too long for the path
lo, hi = 2480., 2700.; assert gap(lo) > 0 > gap(hi), (gap(lo), gap(hi))
for _ in range(40): mid = (lo + hi) / 2; lo, hi = (mid, hi) if gap(mid) > 0 else (lo, mid)
IDLER_Y = (lo + hi) / 2; pins = lay(IDLER_Y, (0, PIN_UP))[:SHOES]
on = [i for i in range(SHOES) if all(abs(math.hypot(pins[j % SHOES][0] - SPROCKET_Y, pins[j % SHOES][1] - SPROCKET_Z) - R_PIN_S) < 1 for j in (i, i + 1))]
ev = sorted((i for i in on if i % 2 == 0), key=lambda i: abs(i - sum(on) / len(on)))[0]; mid = (pins[ev] + pins[(ev + 1) % SHOES]) / 2; HORN_AT = math.degrees(math.atan2(mid[1] - SPROCKET_Z, mid[0] - SPROCKET_Y))   # even shoes carry the horn
meshes = {}
for k, s in (('L', -1), ('R', 1)):
    for i in range(SHOES):
        a, b = pins[i], pins[(i + 1) % SHOES]; Y = Vector((0, b[0] - a[0], b[1] - a[1])).normalized(); X = Vector((1, 0, 0)); Z = X.cross(Y); kind = 'Horned' if i % 2 == 0 else 'Plain'; name = f'Track_{k}_{i:02d}'
        if kind not in meshes: ob = emit(name, SHOE_H if kind == 'Horned' else SHOE_P, LAID, ['Mat_Track_Steel'], origin=(0, 0, 0), mesh_name='Link_' + kind, sharp=40); meshes[kind] = ob.data
        else: ob = bpy.data.objects.new(name, meshes[kind]); LAID.objects.link(ob)
        m = Matrix((X, Y, Z)).transposed().to_4x4(); m.translation = Vector((s * TRACK_X, a[0], a[1])) / 1000; ob.matrix_world = m

# ------------------------------------------------------------------------------------------------ idler, sprocket, arms, final drives
V, F, A = spoked(10, (86, 124), (232, IDLER_R, 45, 157), (116, 34), 106, (100, 20, 90), (112, 96, 86, 98, 146), None, (181, 24), 10)
idler = Part().add(V, F, 0).join(dome(124, 64, 48, 1))
V, F, A = spoked(6, (95, 106), (298, SPROCKET_R, 34, 100), (126, 66), 66, (126, 46, 46), (98, 93, 88, 86, 92), None, (212, 50), 12, phase=HORN_AT + 30)
sprocket = Part().add(V, F, 0).join(dome(106, 76, 36, 1))
for i in range(6): t = HORN_AT + 30 + 60 * i; sprocket.join(revolve([(0, -46), (34, -46), (34, 46), (0, 46)], (0, 266 * cos(t), 266 * sin(t)), (1, 0, 0), even(14)))
def stadium(y0, z0, r0, y1, z1, r1, n=8):
    a = math.degrees(math.atan2(z1 - z0, y1 - y0)); k = math.degrees(math.acos((r0 - r1) / math.hypot(y1 - y0, z1 - z0)))
    return [(y0 + r0 * cos(a + k + (360 - 2 * k) * i / n), z0 + r0 * sin(a + k + (360 - 2 * k) * i / n)) for i in range(n + 1)] + [(y1 + r1 * cos(a - k + 2 * k * i / n), z1 + r1 * sin(a - k + 2 * k * i / n)) for i in range(n + 1)]
X0 = Frame((0, 0, 0), (0, 1, 0), (0, 0, 1)); cyl = lambda y, z, r, a, b, n=20, r2=None: revolve([(0, a), (r, a), (r if r2 is None else r2, b), (0, b)], (0, y, z), (1, 0, 0), even(n))
# a shaft through its hole in the side plate, and the collar outside that covers the hole
journal = lambda y, z, r, c0, c1, end, n: revolve([(0, IN - 16), (r, IN - 16), (r, LOWER_HALF + .5), (c0, LOWER_HALF + .5), (c1, end), (0, end)], (0, y, z), (1, 0, 0), even(n))
for k, s in (('L', -1), ('R', 1)):
    m = (lambda p: p) if s > 0 else (lambda p: p.mirror())
    emit('Idler_' + k, m(idler), GEAR, ['MildSteel'], origin=(0, 0, 0)).location = Vector((s * TRACK_X, IDLER_Y, IDLER_Z)) / 1000
    emit('Sprocket_' + k, m(sprocket), GEAR, ['MildSteel'], origin=(0, 0, 0)).location = Vector((s * TRACK_X, SPROCKET_Y, SPROCKET_Z)) / 1000
    for i, y in enumerate(AXLES):
        *pv, pin = PIVOTS[i]; a = many(prism(X0, stadium(*pv, 64, y, AXLE_Z, 56), 958, 1030), journal(*pv, pin, 74, 74, 958, 20), cyl(*pv, 46, 1030, 1042, 12), cyl(y, AXLE_Z, 62, 1030, TRACK_X - 128, 20, 70))
        emit(f'Arm_{k}_{i}', m(a), GEAR, ['MildSteel'], origin=(s * 990, pv[0], pv[1]))
    cz = ROOF - CRANK_H
    crank = many(journal(*CRANK, 92, 84, 975, 24), prism(X0, stadium(CRANK_Y, cz, 70, IDLER_Y, IDLER_Z, 62), 975, 1036), cyl(IDLER_Y, IDLER_Z, 62, 1036, TRACK_X - 124, 20, 70))
    emit('Idler_Crank_' + k, m(crank), GEAR, ['MildSteel'], origin=(s * 975, CRANK_Y, cz))
    cup = [(62, DRIVE_X), (215, DRIVE_X), (270, 706), (DRIVE_R, 745), (DRIVE_R, 936), (205, 936), (190, 962), (132, 1008), (112, 1020), (112, TRACK_X - 106),
           (62, TRACK_X - 106), (62, 1012), (110, 984), (165, 942), (182, 936 - DRIVE_WALL), (270, 936 - DRIVE_WALL), (270, 752), (254, 730), (208, DRIVE_X + DRIVE_WALL), (62, DRIVE_X + DRIVE_WALL)]
    drive = revolve(cup, (0, SPROCKET_Y, SPROCKET_Z), (1, 0, 0), even(32), closed=True)
    emit('Final_Drive_Shaft_' + k, m(cyl(SPROCKET_Y, SPROCKET_Z, 60, DRIVE_X, TRACK_X - 106, 16)), GEAR, ['MildSteel'])
    armour('Final_Drive_' + k, m(drive), 'Cast', sharp=40)
    decor('Final_Drive_Bolts_' + k, m(many(*[revolve([(0, 936), (11, 936), (11, 946), (0, 946)], (0, SPROCKET_Y + 250 * cos(t), SPROCKET_Z + 250 * sin(t)), (1, 0, 0), even(6)) for t in even(18)])))
    st_ = many(*[box(Frame((0, y + 205, 730), (0, 1, 0), (0, 0, 1)), -58, 58, -62, 62, LOWER_HALF, 1000, bevel=(8, 30)) for y in AXLES])
    decor('Hull_Bump_Stops_' + k, m(st_))

# ------------------------------------------------------------------------------------------------ the note inside the file, checks, save
NOTE = f"""T-34-85, Factory No. 183 (Nizhny Tagil), January to April 1945: hull and running gear. No turret, no gun.
Made by a script, tools/tank-modelling/t34_85/build_hull.py. True size, metres, nose along +Y, ground at Z = 0.
After the first change by hand this file is the source: the script makes a new file and never this one again.

SOURCES AND CREDIT
Traced and measured from "T-34-85" by KCISA, https://sketchfab.com/3d-models/t-34-85-687b54c5b6a44a398e2db5afc565819c,
Creative Commons Attribution 4.0, http://creativecommons.org/licenses/by/4.0/ . Hull and running gear hold no face of it; places and shapes of fittings follow it, sizes were changed.
Measured from three scans, also CC BY 4.0, their makers named on their pages:
"tank T-34-85 raw scan", https://sketchfab.com/3d-models/tank-t-34-85-raw-scan-81c27bb3b22b4a0aa329175cd22d6976
"T-34/85 Tank", https://sketchfab.com/3d-models/t-3485-tank-980b9bf5fc95480bbea21605846a5597
"T-34-85", https://sketchfab.com/3d-models/t-34-85-71442c66ad92427c98a14ddd7206cc91
Factory drawings 34-28-376 (bow plate) and 34-28-143-5 (hull plan); the later plan of the tank of 1944 to 1945.

CHOSEN WHERE THE SOURCES ARE OPEN (each is one value at the top of the script)
Ride height: belly {BELLY} above ground, roof {ROOF}. The scanned museum tanks sit about 39 lower.
Hull length over plates: {NOSE_Y - STERN_Y}.
Driver's hatch: {HATCH_THICK} thick, and the final drive housing {DRIVE_WALL}: neither is from a source.
Sprocket: {2 * SPROCKET_R} across, the shoes lying on its rim, their pins {R_PIN_S:.0f} from its axis.
Two tow cables, both on the right fender, and a second box there under the fuel tanks: from the later plan and the factory's hull plan. The rope's lay is not modelled.
Not built: stern smoke canisters, horn, spare shoes and tools on the right fender, stowage inside.
Idler: {IDLER_Y - AXLES[0]:.0f} ahead of the first axle, which is where {SHOES} shoes close.

COLLECTIONS
Ballistic: closed plates and castings, each wearing a substance linked from assets/materials/materials.blend.
Decor: only for show. Rig: Hull, Turret_Yaw (the ring's middle, on the hull roof), hull machine gun pivots.
RunningGear: wheels share one mesh a side. Track_Laid_Out: 72 shoes a side made of two meshes, Link_Horned and Link_Plain; edit one, all follow.
"""
t = bpy.data.texts.new('Read_Me'); t.write(NOTE)
bpy.context.view_layer.update()
tris = lambda me: sum(len(p.vertices) - 2 for p in me.polygons); total = 0; uniq = {}
for c in TANK.children:
    obs = [o for o in c.objects if o.type == 'MESH']; n = sum(tris(o.data) for o in obs); total += n; print(f'# {c.name}: {len(c.objects)} objects, {n} triangles')
for me in bpy.data.meshes: uniq[me.name] = tris(me)
q = sum(len(p.vertices) == 4 for me in bpy.data.meshes for p in me.polygons); big = sum(len(p.vertices) > 4 for me in bpy.data.meshes for p in me.polygons); alln = sum(len(me.polygons) for me in bpy.data.meshes)
print(f'# total {total} triangles; different meshes {len(uniq)} with {sum(uniq.values())}; {100 * q / alln:.0f} % of their faces are quads, {big} have more than four corners')
print('# largest:', sorted(uniq.items(), key=lambda i: -i[1])[:14]); print(f'# idler y {IDLER_Y:.1f}, pins on sprocket {len(on)}, hull length {NOSE_Y - STERN_Y}, roof {ROOF_FRONT_Y - STERN_ROOF_Y:.0f} long')
for o in bpy.data.objects:
    if o.type == 'MESH' and not o.name.startswith('Track_') and (tuple(o.scale) != (1, 1, 1) or tuple(o.rotation_euler) != (0, 0, 0)): BAD.append(o.name + ': turned or scaled')

# ------------------------------------------------------------------------------------------------ how the file opens: the hull from the front right, solid shading, nothing selected
view = bpy.context.view_layer
for o in view.objects: o.select_set(False)
view.objects.active = None; view.active_layer_collection = view.layer_collection.children['Tank']
look = Vector((-.72, -1, -.52)).normalized()                  # from the right front, above
for scr in bpy.data.screens:                                  # only values inside each 3D view are set: no area or workspace is touched
    for area in scr.areas:
        if area.type != 'VIEW_3D': continue
        sp = area.spaces.active; r = sp.region_3d; r.view_perspective = 'PERSP'; r.view_rotation = look.to_track_quat('-Z', 'Y'); r.view_location = (0, .05, .8)
        big = max(area.width, area.height); r.view_distance = max(5 * big / area.width, 2.7 * big / area.height) / .72; sp.lens = 50;       # .72: half the view over the distance, at this lens
        sp.clip_start, sp.clip_end = .01, 200
        sp.shading.type = 'SOLID'; sp.shading.light = 'STUDIO'; sp.shading.color_type = 'MATERIAL'; sp.shading.show_cavity = True; sp.shading.show_xray = False
for b in BAD: print('# BAD', b)
print('#', len(BAD), 'faults'); bpy.ops.wm.save_as_mainfile(filepath=str(OUT), compress=True); print('# saved', OUT.stat().st_size // 1024, 'KB'); assert not BAD
