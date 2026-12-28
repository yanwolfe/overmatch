# Shells on walls: the planned effect

Subject: the game's damage model for buildings (cells, joints, loads, dust), game state only. Nothing here is built. Numbers are DERIVED by the model in `tmp/art/houses-break/planned/` unless labelled.

**Answer.** A clean 10 cm entry is right. A clean 10 cm exit is not: brick has nothing behind its back face and pulls apart about 40 times more easily than it crushes, so the back should burst open about 35 cm wide and throw some 12 kg of brick.

## 1. The missing truth: the back face is free

`holes_of` turns a line's energy into a channel, volume = energy / crush energy, with one radius all the way through. That is right deep in the wall. Near the back, the nose only has to pull the brick off, and the row already states that strength (2.14 MPa dynamic pull against 86 MPa crush).

**Law A, the free face.** A push F at depth h under a free face reaches a point r off its axis as

σ(r) = F·h / (2π (h² + r²)^1.5)

This is the mean Law 2 (`scab`) already uses. Where σ beats the dynamic pull, the matter between there and the nose comes off.

- **Shape.** The opening is widest from depth h\* = 0.44·√(F/2πσ_t), where R = 0.62·√(F/2πσ_t).
- **Speed.** Each ring takes the push that arrives after it has parted, over its own mass, never faster than the nose.
- **Spin.** Half the change of speed across the brick.
- **What stays** takes the rest of the push (Law B).

One law for every push: a round's line, casing fragments, airblast. It corrects `scab` three ways:

1. Lines and casing reach it. Today only the airblast does.
2. Its footprint is where the stress passes the gate, not F/σ.
3. A long push takes the whole thickness. Today's factor `min(1, 2L/λ)` says a long push never breaks the back.

### Walls, 88 mm solid at 770 m/s

| Wall | Front | Back | Leaves the back | Shell after |
|-|-|-|-|-|
| One brick, 0.25 m | 10 cm | 36 cm | 12.5 kg at 8 m/s | 734 m/s |
| Two bricks, 0.51 m | 10 cm | 35 cm, last 28 cm | 12 kg at 9 m/s | 695 |
| Log 0.22 m | 10 cm | 35 cm across the grain, 10 cm along | 3 kg at 37 m/s | 735 |
| Board 25 mm | 10 cm | 25 cm across the grain, 10 cm along | 0.2 kg | 766 |
| Clay on wattle, today's force | 10 cm | 12 cm | 0.1 kg | 769 |
| Clay, force with its own density | 9 cm | about 80 cm | 50 kg at 4 m/s | 733 |
| One brick, 70° off square | 10 cm | 20 cm | 2 kg | 661 |
| One brick, spent shell at 150 m/s | 9 cm, blind | 31 cm | 8 kg | stops inside |

- **Wood** splits along the grain with no rule for wood: its row has two pull strengths.
- **Glancing.** Only the push square to the face counts. A shell that never nears the back leaves a groove.
- **Stopping inside.** No tunnel, but the back still bursts, and the wall takes all the momentum (1,500 N·s): a slow shell shoves harder than a fast one.

**One input is wrong.** The march scales the inertia part of its force by the row's strength; the design doc ("Kinetic rounds") uses the row's own density, not built. For clay that decides between a 12 cm and an 80 cm back; brick would open 55 cm. The three cases keep today's force. Correct it before the clay hut, as its own change: it alters how far rounds carry through walls.

## 2. The explosive shell

### At the face

The filler bursts 0.18 m outside the face. The wall takes 918 N·s of airblast and 2,086 N·s of casing, half of it inside a 0.25 m circle, over about 0.3 ms.

- **Opening:** right through over 0.33 m², the back face broken over 1.2 m² (radius 0.72 m, cut off by the window).
- **Thrown inward:** 306 kg at 3–8 m/s, plus 23 kg of dust. That carries 1,370 of the 3,000 N·s.
- **The rest** opens the joints round the pier and shifts it about 7 cm inward. It stays, as does the roof.
- **The nose piece** (4.4 kg) flies on: 10/35 cm in the far wall.

### Through an open window

Today's impact fuze does this in play. In at the window nearest the recorded line, burst 0.18 m before the far wall.

- **Far wall:** right through over 0.30 m², outer face broken over 0.88 m²; 252 kg goes outdoors at 3–7 m/s.
- **The rest** shifts that pier 12 cm outward, half its thickness; it only just stays.
- **Roof:** no casing reaches it; airblast gives 38 N·s per m², gas 58 (8.9 kPa for 19 ms). Two thirds of it (663 kg) leaves at 3–4 m/s and rises 0.2–0.4 m.
- **Other walls:** cracked corners; they stand.
- **A shut room:** gas 260; the whole roof goes.

The shipped 0.1 s `delay` only leaves a solid shell's holes: it bursts about 75 m behind the house.

## 3. The laws

| | Law | Replaces or completes |
|---|---|---|
| A | Free face: what the push pulls harder than the row holds comes off the back | Completes Law 2; `holes_of` keeps the channel |
| B | A blow pays the push law's account: ½J²/M pays the joint's bonds, then its rub; a cell leaves only when both are paid | Replaces "J over a tick" in `loads_of` (a StandIn) |
| C | No push is lost with the matter that carried it | Corrects two inputs: the casing ring starts at the filler, and dusted or scabbed matter keeps its momentum |
| D | Room gas: energy over the volume the burst's rays see, vented through the openings they find | New. Later: it matters in shut rooms |

**Beside the push law.** B uses its `spent`, `slid` and clamp per joint. Cells whose joints hold move as one, so only motion across a joint pays. In the solid case the pier cell gets 265 N·s = 103 J, pays 16 J of bonds, then slides 8 mm against 10 kN of clamp and stays. Without the rub it would fly out.

**Numbers.** No new authored number. Inputs are existing rows.

- StandIn: brick's crush factor; clay's dynamic pull, taken from brick.
- Unknown: how long a fragment takes to stop (I use the spread of arrivals); chipping of the front face; the filler's density and energy.
- Recalled: 0.6 for flow through a window. It needs a source before D is built.

## 4. Believable ranges

| Case | Believable | Absurd, too little | Absurd, too much |
|---|---|---|---|
| Solid, one brick | back 15–70 cm; 2–50 kg at 3–25 m/s | the same clean hole both sides (today) | the pier gone |
| Explosive at the face | 0.2–1.2 m²; 5–20 m/s at the centre, dropping at the rim; wall stands | a 9 cm hole and nothing freed (the page's recording) | the whole wall gone; cells above 30 m/s |
| Explosive through the window | far wall as above; roof boards off, partly or all; other walls stand | roof untouched | all four walls flat from one 88 mm |

## 5. Cost and wire

- **Tick (DERIVED, not measured).** A: a closed form per crossing; a burst adds one sum over rays already traced and one root per struck wall. B: 6–60 joints. Both are small beside the 4,096-ray trace and the part solve.
- **Wire.** A hole grows from 14 to 17 bytes: back radius (2) and speed (1). The client derives the cone. A burst at the face costs one hole a cell, here four: 68 bytes. `Dust` gains a launch speed. Cracks are today's events.
- **Bodies.** None new: the client draws the thrown bricks from the hole's numbers.

## 6. The three changes of 2026-11-19, today

1. **One origin for both burst fields: not done.** `throw_burst` still starts the ring at the tip. It is C here.
2. **Blow judged at cell scale by relative speed: not done.** `loads_of` still divides by the step. It is B here.
3. **Merge reads separation: moot;** the merge is gone.

Landed instead: the fractured zone, irregular 0.8 m cells, client crumbs. The design doc's Law 3 is marked built, but is not in `src`.

## 7. Against my own law

**Worst case: the opening is only drawn.** Holes are view-only: rounds, colliders and support ignore them. With 0.33 m² open, the next shell bursts on absent brick, and a cell two thirds gone still bears as a whole one. So A must not land alone: a round must skip matter inside a hole wider than itself, and a cell must bear with the share it has left. That holes are only drawn is the owner's decision (`construction-destruction.md`, "A hole is a negative volume, drawn only"), so this needs their word, once they have seen the page.

**Weakest number: the 0.72 m,** at the top of its range. The law treats a sharp blow with a static spread of stress. At the rim the stress only just beats the pull, and loose brick wedged by its neighbours may hang where the model drops it. Judge it by eye.

**Where Yan would say "that looks wrong".**
- **From the gunner's seat nothing changes.** The solid shell's entry is still a neat 10 cm circle; the wide side is seen only from inside or behind the house. Real brick also chips at the front (recalled); no law here covers it.
- **A pier with a doorway-sized hole stands**, moved 7 cm inward. Neither this nor the push law models toppling.
- **The roof lifts as two slabs.**

## 8. Order

C, then B with the push law, then A together with rounds reading holes. Then own density. D last.

**On the page.** The recorded house is a lane's bake (git `d2ac990ed`, 98 cells), not main's (184); the JSON uses its cell numbers. On main's bake the openings are the same and the pier shifts 10 cm instead of 7.

**Assumed.** The recorded line of fire, levelled; 770 and 820 m/s; the casing ring filled evenly. **Check:** the recording shows 5 cm channel radii and about 691 m/s after both walls; the model gives 5.1 cm and 697.
