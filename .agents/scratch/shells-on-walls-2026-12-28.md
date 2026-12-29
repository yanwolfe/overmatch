# Shells on walls: the planned effect

Subject: the game's damage model for buildings (cells, joints, loads, dust), game state only. Nothing here is built. Numbers are DERIVED by the model in `tmp/art/houses-break/planned/` unless labelled.

**Answer.** A clean entry is right. A clean exit is not: brick has nothing behind its back face and pulls apart about 40 times more easily than it crushes. The back should burst open about 55 cm wide and throw some 25 kg of brick.

## 1. The missing truth: the back face is free

`holes_of` cuts a channel with one radius all the way through. Near the back, though, the nose only has to pull the brick off, and the row already states that strength (2.14 MPa dynamic pull against 86 MPa crush).

**Law A, the free face.** A push F at depth h under a free face reaches a point r off its axis as

σ(r) = F·h / (2π (h² + r²)^1.5)

This is the mean Law 2 (`scab`) already uses. Where σ beats the dynamic pull, the matter between there and the nose comes off.

- **Reach.** No ring breaks farther out than the push's own wave has run (the row's wave speed).
- **Rim.** The wall that stays gets no more than the opening's rim can hold: the pull strength over the opening, while the push lasts. The loose matter takes the rest, never faster than the nose.

It serves every push: a round's line, casing fragments, airblast. Lines and casing thus enter `scab`, and its `min(1, 2L/λ)` goes.

**The force is corrected.** Today's march scales the inertia part of its force by the row's strength. The design doc ("Kinetic rounds") uses the row's own density; all cases now do. In brick it grows from 1.1 to 2.8 MN. The channel must then hold only the strength part, which makes it calibre-wide; today's energy rule would cut over 70 cm in clay.

### Walls, 88 mm solid at 770 m/s, 9 cm entry

| Wall | Back | Leaves the back | Shell after |
|-|-|-|-|
| One brick, 0.25 m | 54 cm, last 19 cm | 25 kg at 22 m/s | 684 m/s |
| Two bricks, 0.51 m | 51 cm, last 39 cm | 39 kg at 28 m/s | 598 |
| Log 0.22 m | 31 cm across the grain, 11 along | 0.8 kg of splinters, 230 m/s | 731 |
| Board 25 mm | 12 cm | splinters | 766 |
| Clay on wattle, 0.18 m | 37 cm | 2.6 kg at 79 m/s | 733 |
| One brick, 70° off square | 29 cm | 8 kg at 84 m/s | 526 |
| Two bricks, spent shell at 220 m/s | 12 cm | 1 kg | stops inside |

**No wall turns absurd.** Clay did (82 cm) until the reach rule: the shell outruns clay's wave. The fast splinters are upper estimates: the march's force does not drop once the matter ahead is loose. Rounds will lose more speed in houses than today.

**Solid case.** Near wall as in the table; far wall 51 cm, 20 kg at 23 m/s, shell at 601 m/s after it. The piers shift 1 and 3 cm and stand.

## 2. The explosive shell

**What flies on (Law E).** *The filler breaks up the steel round it; what lies ahead of the filler flies on whole.* Today `Parts::of` assumes a 65 mm cavity and calls the leftover the nose: 4.4 of 9.3 kg. Author what lies ahead of the filler (mass and width) instead; the cavity follows. Built with #616, from sectioned drawings of all three shells; the numbers below are the paper's, and the shipped ones stand in the design doc, 5a.

- **8.8 cm Sprgr.:** the fuze, 0.44 kg (Measured, `tiger-ammo-history.md`). The casing becomes 7.65 kg, the mean cavity 53 mm.
- **8.8 cm Pzgr. 39:** 6.97 kg of solid nose, today's number (Derived from an assumed cavity length).
- **85 mm:** the KTM-1's mass is missing; 0.44 kg stands in.
- StandIn: the fuze's width, 42 mm. A sectioned drawing would settle it, the cavity and `filler_setback` (kept at 0.178 m).

**Casing:** 7.65 kg at 803 m/s sideways (was 3.68 at 1,124). A fragment also keeps the shell's flight, which today's push of 2E/v_s drops. On the near wall the casing's push rises from 2,086 to 6,037 N·s: about 4,200 from the mass, the rest from the flight. It is about 1,370 fragments of 5.6 g (Derived), each cutting 9 mm wide and 6 cm deep.

### At the face

- **Opening:** right through over 0.19 m², back face broken over 1.0 m² (cut off by the window).
- **Thrown inward:** 241 kg at 17–43 m/s, plus 11 kg of dust.
- **The pier** shifts 2 cm and stands, as does the roof.
- **The fuze** digs 20 cm into the 25 cm wall and goes with the bricks.
- **Far wall:** no shell hole, no fuze, no fragment. About 120 kg of the thrown bricks strike it with 2,800 N·s.

### Through an open window

Today's impact fuze does this in play: in at the nearest window, burst 0.18 m before the far wall.

- **Far wall:** takes 1,143 fragments and the fuze. Right through over 0.17 m², outer face broken over 0.74 m²; 194 kg goes outdoors at 18–46 m/s. The pier shifts 3 cm and stands.
- **Roof:** no fragment reaches it; airblast 35 N·s per m², gas 50. Two thirds of it (663 kg) leaves at 2–3 m/s and rises 0.1–0.3 m.
- **Other walls:** cracked corners; they stand. In a shut room the gas gives 240 and the whole roof goes.

The shipped 0.1 s `delay` only leaves a solid shell's holes: it bursts about 75 m behind the house.

### Inside a tank, by Law E

- Ring: twice the mass, 29 % slower, 6 % more energy, so about 6 % more HP emitted.
- Direction: at full speed the ring's middle leans forward, from 54° to 44° off the flight line; at rest it stays flat.
- The 4.4 kg lump behind the ring is gone; 0.44 kg flies on. The Pzgr. 39 does not change.

## 3. The laws

| | Law | Replaces or completes |
|-|-|-|
| A | Free face: what the push pulls harder than the row holds comes off the back | Completes Law 2; `holes_of` keeps the channel |
| B | A blow pays the push law's account: ½J²/M pays bonds, then rub | Replaces "J over a tick" in `loads_of` (a StandIn) |
| C | No push is lost with the matter that carried it | The ring starts at the filler and keeps the shell's flight; dusted or scabbed matter keeps its momentum |
| D | Room gas: energy over the volume the burst's rays see, vented through its openings | New |
| E | What lies ahead of the filler flies on whole; the rest of the steel is casing | Replaces the leftover nose in `Parts::of` |

**Numbers.** One `Unknown` (the cavity) gives way to one `Measured` (the fuze's mass) and one StandIn (its width). StandIn also: brick's crush factor; clay's dynamic pull; blunt fragments. Unknown: front-face chipping; the filler's density and energy. Recalled: 0.6 for flow through a window.

## 4. Believable ranges

| Case | Believable | Absurd, too little | Absurd, too much |
|-|-|-|-|
| Solid, one brick | back 15–70 cm; 2–50 kg at 3–25 m/s | the same clean hole both sides (today) | the pier gone |
| Explosive at the face | 0.2–1.2 m²; 5–45 m/s; wall stands | a 9 cm hole and nothing freed (today) | the whole wall gone; bricks above 75 m/s |
| Explosive through the window | far wall as above; roof boards off, partly or all | roof untouched | all four walls flat |

The solid case lies near the top. I raised the explosive speeds from 20 to 45 m/s: the old ceiling rested on a push that left out the shell's own 7,600 N·s.

## 5. Cost and wire

- **Tick (DERIVED, not measured).** A: a closed form per crossing; a burst adds one sum over rays already traced and one root per struck wall. B: 6–60 joints. Both are small beside the 4,096-ray trace and the part solve.
- **Wire.** A hole grows from 14 to 17 bytes: back radius (2) and speed (1). The client derives the cone. A burst at the face costs one hole a cell, here four: 68 bytes. `Dust` gains a launch speed. Cracks are today's events.
- **Bodies.** None new: the client draws the thrown bricks from the hole's numbers.

## 6. The three changes of 2026-11-19, today

1. **One origin for both burst fields: not done** (`throw_burst`). It is C here.
2. **Blow judged at cell scale: not done** (`loads_of`). It is B here.
3. **Merge reads separation: moot;** the merge is gone.

Landed instead: the fractured zone, 0.8 m cells, client crumbs. The design doc's Law 3 is marked built, but is not in `src`.

## 7. Against my own law

**Worst case: the opening is only drawn.** Holes are view-only: rounds, colliders and support ignore them. With 0.19 m² open, the next shell bursts on absent brick, and a cell half gone still bears as a whole one. So A must not land alone: a round must skip matter inside a hole wider than itself, and a cell must bear with the share it has left. That holes are only drawn is the owner's decision (`construction-destruction.md`, "A hole is a negative volume, drawn only"), so this needs their word after the page.

**Weakest link: the rim rule decides whether the pier stands.** With it the pier slides 2–3 cm. If the push spread as through whole brick, it would slide 31 cm at the face and 46 through the window, more than the wall's thickness, and fall. The truth lies between.

**Bricks that hit the far wall push nothing**, since the client only draws them: 2,800 N·s that Law C says must not be lost.

**Where Yan would say "that looks wrong".**
- **From the gunner's seat nothing changes.** The solid shell's entry is still a neat circle; the wide side is seen only from behind. Real brick also chips at the front (recalled).
- **A pier with a hole a metre wide stands.** Neither this nor the push law models toppling.

## 8. Order

C and E, then B with the push law, then A with own density and rounds reading holes. D last.

**Assumed.** The recorded line of fire, levelled; 770 and 820 m/s. **Check:** with today's force the model gave the recording's 5 cm channel radii, and 697 m/s after both walls against about 691.
