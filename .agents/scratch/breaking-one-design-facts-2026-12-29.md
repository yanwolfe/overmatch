# One design for everything that breaks: what it starts from

The game's model of how buildings, trees and outside parts break; game state only. The owner's worry (28 December): "we're stacking custom systems without integrating them properly, such as the breaking external components, or destruction of materials". The promise: before any new kind of breaking is built, all plans are checked against each other once. This page lists what is known; the design decides.

## What we expect, of anything that breaks

- What has lost its support comes down, within a second or two. What still has support stays.
- Nothing leaves that was not touched and has not lost its support.
- A tank gets through, or stalls against a load greater than its push.
- Today's game and a count of roofs or tons are references, never a bar.

Two pictures the owner has said yes to; the design must be able to give both:

- **The town house under the push law** (29 December, "i like the structural collapse").
- **The 74 cm lime** (30 December, "Yes, trees go like this"): the roots let go, it goes over by its own weight, the limbs meet the ground, bend and part, the trunk rests on them. In the track line the tank drives on; on the centre line the root block stops it (`trees-that-hold-2026-12-29.md`).

## Truths that are missing, each found by evidence

| Missing truth | Seen where | Evidence |
|---|---|---|
| A wall carries what has come to rest on it, with its true weight, not the solver's squeeze | The town house's gable hangs over a lost corner | #413, #575; push-law paper, section 10 |
| Timber snaps along its length | A 16 m wall plate sweeps the rafters off | Push-law paper, section 11 |
| A piece leaves only when the push reaches what it takes to move it with all it carries | Rafters leave at 5 kN where the law reckons hundreds. With doors and lintels in the town house a whole roof slope slides off in 4 of 6 corner drives, without them in 0 of 6: rafters part 12 m from the tank, and 202 joints open in the next tick | Push-law paper, section 11; the drives are hosted, 29 December. The lintels also redraw the walls' cracks, so timber or cracks is open: lintels with today's cracks would tell |
| Wall and gable are one body of masonry, asked again when their load changes; a cracked seat bears at its edge | The gable's check asks 14 to 21 times too much | #413 |
| Lime mortar, a joint kind of its own | A house like the town house was probably laid in it | #413; needs the row above first, and the owner's word: it reverses "village bricks use cement-lime" |
| A hole is real: rounds pass, the section left bears | Shells through walls | #602; shells-on-walls paper, law C first (law E, what flies on after a burst, is on main since #616) |
| A filler is long, and begins near the face | One explosive shell at brick crushes 16 to 19 l, all by fragments; the airblast alone crushes nothing at a touched face (49 MPa against 86): the game puts the blast in one sphere at the filler's middle, 0.25 m behind the tip, where the filler begins at 0.12 m | #602, MEASURED 30 December; gap in `construction-destruction.md` |
| A push has a lever arm: it is asked what it takes to turn a piece, not only to shift it | Trees go at the foot for nothing; walls slide where they should tip | `trees-that-hold-2026-12-29.md`; it changes how every house breaks |
| A bond can be part-way open and still hold | Roots still hold about half their peak where the pulling tests end (12 to 46°), then less and less as each draws out; past about 60° the tree goes over by its own weight. Nails draw out of timber the same way | same paper |
| Rooted earth is a substance with weight; fine brush is one with mass, reach and a small strength | A tree sits on the ground, its limbs spin and slide like sticks | same paper; today 1 J/m2 to tear a foot open, 2 to 15 kJ/m2 in the field |
| Roof, ceiling and floor boards are separate, not one stiff sheet | The ceiling stays up over the lost corner | #413 |
| A board ends: real ones are 4 to 6 m (ASSUMED), their ends over different rafters, held there by nails alone | Each roof strip of the town house is one 12 m timber, 0.75 m wide, that parts only at a cut through whole wood every 3.2 m or so, so a slope comes down in long straight strips. The owner on them, 29 December: "i just would like to know if they hold up naturally like this". A nailed joint at the cuts that are there needs no further piece | `town_house.building.ron`, `timber`, `Boards` |
| Roofing steel lies over the boards, ties them and tears | It is only a picture on the wood; no part of the building | the same file: Brick and Wood alone |
| A ceiling carries its clay: 50 to 70 kg/m2, about five times our bare boards | The ceiling over a lost corner stays up as a sheet | `house-floors-and-doors-2026-12-29.md`, section 3; data, once the Clay row lands |
| An outside part comes off by its own fastening | Marks paper, landing c, on hold | #593 |
| What breaks says how much left as chips and dust, and what is drawn takes its volume from that | A shell's effect at a wall throws chips by eye: about 65 litres off brick, 16 off wood (DERIVED, the clod law of the wall's burst run in a script), beside whatever pieces the breaking itself lets fall: counted twice, or not at all | #626 for open ground; for walls nothing is measured yet: the hole's volume against the chips' |

A floor and a door add no row: a floor waits for timber that snaps, resting weight heard, separate boards and the lever arm; doors and lintels are data for the joints there are (`house-floors-and-doors-2026-12-29.md`). Neither ties the walls, so neither makes more or less of a house come down.

Costs that already show: a sheet of 160 roof-board blocks breaking up as it lands takes 160 to 860 ms in one tick.

## What the design has to answer

1. Which of these are one law read at different places, and which code goes when it is said once?
2. Do buildings, trees, fences and a tank's outside parts use one kind of joint and one kind of break? Where not, why?
3. The order of landings, each playable by itself, each with what it deletes.
4. What each costs in the tick on two cores, and what is measured before the next one starts.
5. What we expect to see at each step, with absurd ends, written down before the run.
