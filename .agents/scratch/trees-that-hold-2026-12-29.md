# Trees that hold: roots, brush and the push (2026-12-29)

How the game's trees break, for the one design for everything that breaks. Code lines are on `lane/new-map`. MEASURED = read in a source or a recording; DERIVED = worked out from such numbers; EXCERPT = I saw only an abstract or a quotation.

## Answer

- **Why trees shatter and cost nothing.** The push law asks what it takes to *shift* a piece, never what it takes to *turn* it, and tearing the foot open costs 1 J/m². The real figure is 2 to 15 kJ/m² (DERIVED).
- **Same truths as a house:** a push has a lever arm; timber snaps along its length; a piece leaves with all it carries; a bond is paid for over its area.
- **New truths:** earth held by roots is a substance with weight, and lets go over a long opening, not at once; fine brush is a substance with mass, reach and a small strength.
- **Decision.** Every section of the stem, and the edge of the root plate, is asked what it bears against turning; the weakest gives. The tree goes over as **one body** with its earth on it, and its fine limbs are a few **brush tufts** on that body.

- **Drawn as a hand model** on the breaking page (one upright plane, tank and plate as bodies; DERIVED). Three things came out otherwise than by hand below, and the drawing wins: the bow meets the stem at 0.8 m, not 1.2; a 57 t tank **stops on the root plate** of a 74 cm lime from 10 and 20 km/h when it meets the stem near its middle (30 km/h is open, and in the track line it keeps going: see *The tree in the track line*), because it stands on what it must lift; it drives on only over a stem under about 60 cm. A 45 cm lime costs it 4 of 20 km/h.

## Today

MEASURED from the recordings: Tiger, 57 t, about 20 km/h.

| | Fruit | Willow | Poplar | Lime |
|---|---|---|---|---|
| Server's mass | 286 kg | 993 kg | 1,888 kg | 2,616 kg |
| Breaks at | 0.7 m, forks, then foot | 0.55 m, then foot | 2.15 m and foot | 0.5 to 1.8 m, then foot |
| Tank's speed in the blow | −0.06 m/s | −0.06 | −0.22 | −0.53 (of 5.6) |
| Bodies | 3 | 4 | 20 | 40 |
| Fastest spin, rad/s | 33 | 6.7 | 47 | 57 |
| Pushed or carried furthest | 39 m | 40 m | 31 m | 26 m |
| Limbs the server lacks (DERIVED) | 97 kg, 26 % | 30 kg, 3 % | 589 kg, 24 % | 126 kg, 5 % |

Every foot lets go within 0.1 s. In the first three, the furthest piece is still moving when the recording ends. The laws at work:
- **Foot:** `src/construction/attachments.rs:70` turns 146.4 N·m per kg into a pull strength; `assets/materials/attachments.ron:298` gives 1 J/m² to open, 1 MPa and 1 J/m² to slide (stand-ins).
- **Push:** `src/construction/fracture/bound.rs:439`, `:520`, `:598` add up straight-line resistance. Contacts never load the structure check (`breakage.rs:43`), so only gravity asks the foot's moment.
- **Loose pieces:** gravity and friction 0.5 (`materials.ron:606`, `ground_types.ron:12`); I found no damping or rolling resistance in the game's code.
- **Limbs under 15 cm** are drawn only (`solid_from_m` in each `.tree.ron`).

## What real trees do

- **Peak moment:** 26 to 44 kNm per m³ of diameter² × height (MEASURED, 66 spruces, 14 to 69 cm, Lundström 2007). Most broadleaves lie at 25 to 50 (Detter 2023; only 3 limes, 3 *Prunus*). Wet, gleyed soil holds 22 to 32 % less than drained (Nicoll 2006, Sitka spruce).
- **Past the peak:** it comes at 3 to 5° for big trees, 20° or more for small ones. Resistance then sinks slowly to **half** and stays there (Lundström, fig. 7). That is the "deep roots" feeling.
- **Snap or tear out:** in unfrozen soil 78 of 95 pulled trees tore out, 17 snapped (Peltola 2000, EXCERPT). Frozen ground holds about 2.5 times more, and then stems snap.
- **Plate:** birches of 22 to 26 cm, radius 1.1 to 1.3 m, depth 0.7 m (Krišāns 2022); spruce radius about 3 diameters.
- **Tanks:** planning limits for stands are 15 to 25 cm (FM 5-33). The US Army's model gives a mean push of 2.62·d³ N (d in cm); the test plot I saw ends at 18 cm.
- **Crown on the ground:** a full tree drags 8 to 49 % harder than a limbed one (Bennett 1962).

**By hand (DERIVED), before the drawing.** Push height 1.2 m is assumed, the engine and the tank's weight on the plate are left out, so the speeds after the blow are too high for the lime. The game's thinnest fruit trunk I measured is 41 cm, so the 20 cm tree is invented: 5 m, 120 kg.

| | 20 cm fruit | 70 cm lime (`linden_1`, 11.7 m) |
|---|---|---|
| Foot bears / stem bears | 5 to 9 / 43 kNm | 170 to 280 / 1,170 kNm |
| Root work to lie flat | 4 to 7 kJ | 135 to 224 kJ; its own fall pays 53 |
| Mass the bow feels in the blow | small | 17 t |
| 57 t, from 10 km/h | 9 | 7.7 after the blow, then 0 to 5 |
| 57 t, from 30 km/h | nearly 30 | 23, then 21 to 22 |
| 32 t, from 10 / 30 km/h | 8 / nearly 30 | 6.5, then stops / 19, then 15 to 18 |

At that height a 57 t tank's engine can push 385 kNm on turf, enough for this lime, and 186 on mud, perhaps not; a 32 t tank 216 and 104.

**So a slow push low on a sound stem tears out the roots.** A stem snaps when a fast hit leaves the crown's inertia holding the top, at a fork, where a shell has thinned it, or in frozen ground. None of this needs a rule.

## Proposal 1: the foot

1. **Plate.** Bake 4 to 6 sectors of "rooted earth" round the foot as ordinary chunks, joined to the trunk and anchored to the ground. Lime: about 5 m³, 9 t. 20 cm tree: 0.5 m³, 0.9 t.
2. **Holding.** Gravity gives its weight; its edge pulls with order 10 kPa (DERIVED, 6 to 14) while the gap opens. The moment per tree becomes a *check* against the sources, not an input.
3. **Turning.** At the peak the tree becomes one body hinged at the foot, and the edge goes on resisting. Near-side sectors lift with the trunk; far-side ones are pressed down and stay.
4. **After.** The plate stands on edge at the trunk's end. Players' machines draw the pit and torn roots from the record of which sectors left. The server's ground stays flat, and turning sectors do not collide with it.

This asks the common design for something it lacks: **a bond that can be part-way open.** Nails drawing out of timber would use it too.

## Proposal 2: the crown, four ways

Fruit / lime. Bytes to each player if every body moves: 28 a pose, 32 poses a second.

| Way | Extra bodies | Extra hulls | Extra kB/s | Verdict |
|---|---|---|---|---|
| A. Rigid hulls round the limbs | 0 | 5 / 8 | 0 | props a tank up, cannot be pressed |
| **B. Brush tufts that yield** | **0** | **5 / 8** | **0; 1 byte per tuft when pressed** | **chosen** |
| C. Every limb a jointed body | 24 / 78 | 24 / 78 | 22 / 70 | for players' machines only |
| D. Damping numbers | 0 | 0 | 0 | refused: hides missing mass |

A tuft is one hull round the fine limbs of one solid limb, on that limb's body, with their true mass; at most 4 contacts each, so 20 / 32.

- **Spin.** Fine limbs raise a fruit arm's inertia about its length 10 to 37 times, a lime arm's 13 to 18 times (DERIVED from the limb lists). The same blow turns the fruit arm at 1 to 3 rad/s, not 33, and side limbs 1 to 3 m long stop it rolling.
- **Landing.** Bending the lime's fine limbs over takes about 44 kJ; its fall brings 53. About 4 % of the bending is elastic, so it rebounds a little and lies still.
- **Pressing.** The lime's fine limbs together carry about 20 kN, order 1 kPa over the crown; a track presses near 100. A tuft goes flat, stays flat, and pins its limb to the ground.

**The server owns** trunk, solid limbs, sectors, and each tuft's mass and pressed state. **Players' machines draw** twigs bending and snapping, dust, crumbs and the pit. I expect a lime to go from 40 moving bodies to 1 to 5: about 36 kB/s down to 1 to 4.5.

## What the player should see (57 t tank)

| | 20 cm fruit | 70 cm lime |
|---|---|---|
| **10 km/h** | 0 s: leans, earth cracks on the tank's side. 0.5 s: at 45°, plate edge lifting. 1 to 3 s: crown crushed under the tracks. 5 s: flat and still. | 0 s: a heavy check. 1 s: leaning a few degrees, tank almost stopped. 3 to 6 s: on turf it goes down at walking pace, a wall of earth rising; on mud it may stay leaning. |
| **30 km/h** | 0 s: a knock. 0.2 s: foot or stem gives, crown drops over the bow. 1 s: driven over. 3 s: still. | 0.1 s: a hard blow, 30 to 23 km/h. 0.5 s: roots tearing, stem may crack. 1.5 s: down, one small rebound. 4 s: still. |

**Absurd ends, written before any run:** a 20 cm tree stops the tank, or falls unnoticed; the lime is run down at 10 km/h with no visible slowing, or stands unmoved at 30; a limb still turns faster than once a second, one second after landing; a piece is pushed more than about 10 m; a torn-out tree has no earth on its roots; a felled crown lifts a track off the ground.

## The tree in the track line

DERIVED, from a second hand model (`tmp/art/houses-break/planned/track.mjs`): the tank is a free body on two belts and 16 wheels, with roll, pitch and yaw; the driver steers for straight ahead; the plate tips over whichever edge it is pushed, so the tree picks its own direction. 57 t, 74 cm lime, turf.

| Speed | Stem 0.29 m off the middle | Stem in the track line, 1.41 m |
|---|---|---|
| 10 km/h | stops, 8 of 8 variations | gets past in 7 of 11, at about 2 km/h and swinging 18 to 52° towards the tree; stops on mud, at 32 t, with softer bark or a weaker bite on it |
| 20 km/h | stops, 8 of 8 | **keeps going, 11 of 11**, slowest 6 to 8 km/h |
| 30 km/h | open: past in 5 of 8, after swinging 18 to 61° | keeps going, 11 of 11, slowest 12 to 17 km/h |

The 45 cm lime in the track line at 20 km/h: over in 11 of 11, never under 15. At 20 km/h the change lies near 1 m off the middle: from 1.1 m outwards the tank always gets over; at 0.9 m and less it stops or crawls past at about 1 km/h.

- **Why.** First touch is the track over its drive wheel, 0.8 m up: the same height as the bow, so the roots tear as before. Then the running belt pulls itself up the stem and the root plate, 1.3 m high. That rolls the hull about 28° (42° at 32 t), which lifts the belly clear: it touches for one instant, against 300 to 450 kN resting on it on the centre line. The far track stays on the ground and goes on pushing.
- **Aside.** At 20 km/h the yaw stays under 10° (18° on mud, or at 32 t), because both belts turn at one speed and the driver corrects. The tree falls ahead and somewhat to the outside, since the track presses the plate there.
- **Correction.** The flat model could not swing round, so its stop at 30 km/h on the centre line does not hold. Its stops at 10 and 20 do.
- **Free in the game:** each link's load and grip, a shoe face that moves and rubs (`src/track/contact/`), equal and opposite force on loose bodies, roll, yaw, and steering that sets both belts' speeds. Climbing and tipping need no new law.
- **Not free:** the foot asked for its *moment*; the plate as chunks that carry the tank's weight against their own roots; stem and plate as one body that tips over any edge.
- **Not in the model:** thick arms and mudguards against the hull; the crew's reaction to a 28° roll. ASSUMED: steel links on bark 0.6 (0.45 to 0.8 tried), 8 t of turning parts.

## New numbers

| Number | Job | Source |
|---|---|---|
| Plate radius and depth, by diameter | Measured | Krišāns, Lundström; carried over to lime and fruit |
| Pull of rooted earth, order 10 kPa | Derived | Lundström's half-peak; for wet loam Unknown |
| Density of rooted wet loam, 1.7 t/m³ | Unknown | my assumption; needs a soil handbook |
| A tuft's mass, strength, bending work | Derived | the tree's limb list and green-wood rows |
| Brush grip, 1.1 to 1.5 × bare wood | Measured | Bennett |
| Tufts per tree (8), pressing steps (4) | Resolution | contacts and bytes |

They delete the foot's three stand-ins and the 146.4 N·m/kg row.

## From others

Stillpine, a small felling game, drops one trunk body whose branches are "springs and drag, not shapes": copy the single body, not its hinge that lets go at a fixed 62°. Quigley 2018 moves ten thousand jointed branches in real time: right for players' machines only. War Thunder players report felled trees that differ between machines (EXCERPT), so the server must own the trunk.

## First step to show

On the breaking page, beside today's lime: a planned take at 10 and 30 km/h with lever arm, plate and tufts; then the 20 cm fruit tree. In the game the **lever arm** lands first, because houses need it as much.

## Weakest points

1. **The tank stands on the plate it must lift.** In the drawing that holds: the plate lifts the bow 0.3 to 0.4 m, the belly comes to rest on the root block, and at 10 km/h the tree stays leaning at 67°. Whether a player accepts that a thick tree ends a drive is the owner's call. **At 30 km/h the drawing is wrong:** the foot ploughs 11 m through the ground (4 to 15 with varied inputs), past the absurd end of 10 m. What holds a root block against sliding in wet loam (150 kPa here, ASSUMED) is the missing number.
2. **This lime does not fall by itself.** It is squat: its weight turns with at most 53 kNm against 85 to 140 still held by the roots, so it goes down only as far as the tank pushes it. That may look odd.
3. **70 cm rests on spruce.** The army model stretched to 70 cm gives 1.6 MJ; a formula from 9 broken firs gives 0.7 MJ (Dorren & Berger 2006, EXCERPT), near the 0.8 MJ the tank loses in the 30 km/h blow here.
4. **The lever arm changes how every house breaks**; it cannot land as a tree feature.
5. **Tufts that yield inside one step** are untried; a stiff first contact could bump a tank.

**Sources:** Lundström 2007, Plant Soil 300:35; 2008, J. Exp. Bot. 59:2513 (frozen soil) · Detter 2023, Forests 14:533 · Nicoll 2006, thesis, Edinburgh · Krišāns 2022, Plants 11:1509 · Bennett 1962, fao.org/4/52298e · NRMM, TARADCOM 12503; ERDC TR-09-6 · FM 5-33, table 6-1 · Quigley 2018, Real-time Interactive Tree Animation · github.com/janole/stillpine, PR 93.
