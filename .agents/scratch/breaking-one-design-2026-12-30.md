# Everything that breaks: one design (2026-12-30)

The game's houses, trees, fences and a tank's outside parts coming apart; game state only. A design on paper, read against the code at f4606a796. It answers `breaking-one-design-facts-2026-12-29.md`.

**Labels.** MEASURED names its run, issue or paper. READ is in today's code or data. DERIVED is worked by hand, here unless a paper is named. ASSUMED has no source. Nothing here was run.

## 1. The page

**One account and four laws.** Every plan is one of them read at another place, or data.

**The account.** A joint has a strength and a work over its area, both from data. It gives only when it is asked past its strength by something that also brings the work. Each joint keeps one number, `spent`, the share of its work that is paid. It softens straight to zero over its opening length, 2 × work ÷ strength, so it holds strength × √(1 − spent) (DERIVED: the simplest shape whose area is the work). At 1 it is open.

| Law | Truth | Reads | Writes | In the tick |
|---|---|---|---|---|
| **Give** | Between a pusher and the ground the weakest surface gives: no harder than its joints hold along the push, no further than their unpaid work | the step's contact points and belts; each joint's price along the push | the solver's bounds (force, work), then `spent` on that surface | inside the step, before the solve; its account right after |
| **Take** | What a round, a fragment, a burst or a track crushes is gone, for every reader; its volume goes on as dust, chips or fill | a load's energy over the crushing energy; a held press over the crushing strength | a chunk's volume and holes, crushed and dust records | after the step, first |
| **Carry** | What stands is in balance under everything that lasts longer than a step | weights; the force each contact and belt held through the step; a blow scaled to its energy; joints at their strength left, less their holes | `spent`, worst joint first, one stage a tick | after Take |
| **Part** | What no unspent joint ties to the ground is a body, and the same laws go on judging it. A joint whose opening is long goes along as a tie, paying out with the distance | `spent`, connectivity, opening lengths | bodies, ties, crack and part records | after Carry; ties inside the next solve |

A moving piece is judged by the same Carry (READ, `debris::crumble`). The tick keeps today's order (READ, `breakage.rs`, `bounded.rs`, `debris.rs`): step with Give's bounds → Give's account → Take → Carry → Part → landings of moving pieces → colliders → record.

Give and Carry may read the same contact: Give bounds the step, Carry judges what the held force does to everything else. Both write the same `spent`, so nothing is paid twice.

**What arrives is not a law of breaking.** A contact brings a blow with its work, and a force held through the step (READ, `ContactGroup::held`: the least a point carried in every substep, so a spike is no press). Shells laws A, C and E and the long filler shape what a round or a burst brings; none adds a way to break.

## 2. Every row of the facts page

| Row | Becomes |
|---|---|
| A wall carries what rests on it | Carry hears the held force of contacts. Today it hears none (READ, test `a_standing_structure_hears_no_contact`) |
| Timber snaps along its length | No law of its own: Carry bends a member under a held press (the chunk-scale solve already bends a chain, READ `parts::kernel`); Give prices a section by its bending |
| A piece leaves only with all it carries | Give's surface: what hangs on the pressed piece by stronger joints is on its side of the cut |
| A push has a lever arm | The joint's price: shift or turn, whichever is less. Carry has moments at every interface (READ); it never heard a push |
| A bond part-way open still holds | The account, and Part's tie |
| Wall and gable one body, asked again | Carry: a chunk-scale set ends where the joint kind changes, not at an element's edge, and is asked when its own load changes |
| A cracked seat bears at its edge | **Not built.** Between two bodies the solver is that law. Inside standing matter it is the dry-bed law (#445, push paper §10): 6 to 300 solves a tick in the port (MEASURED there). Section 8 |
| Lime mortar; ceiling clay; doors, lintels, floor; a board ends; rooted earth; brush | Data: a joint kind, a substance row, a cut length |
| A hole is real | Take |
| A long filler near the face | What arrives: two lengths on the shell's sheet |
| An outside part by its own fastening | The account on one joint, no body (section 5) |
| What breaks says its volume | Take: every removal records a volume; the view draws that, never its own |
| Roofing steel | **Left out**: neither picture needs it |

Also left out: gas in a shut room (shells D); the push law's drag, `slid` and clamp rules; a body for every limb; thrown bricks that push.

## 3. The five answers

1. **One law at several places:** the table above; the code that goes is counted in section 4.
2. **One joint, one break?** Yes for buildings, trees, fences and poles: one `Joint` whose kind resolves to a seam or a rest (READ, `attachments.rs`), one account. The root plate's moment per kilogram and equal-share footprint, a second way to state a foot, go. Three places differ, each for a reason. A track shoe is an HP pool: its pull never decides (running-gear paper). An outside part uses the same row and account but is one bit on the tank: nobody can act on a fallen mudguard. Inside one chunk the law runs in closed form (`debris::press`): a body per brick is not affordable.
3. **Order:** section 6. 4. **Cost:** section 7. 5. **Expectations:** sections 4 to 6.

## 4. The laws

### The account

- **Numbers:** none new; strengths, works and friction are READ in `materials.ron` and `attachments.ron` with their jobs. The straight softening's one check: Lundström's roots hold half their peak where his tests end (trees paper).
- **Opening lengths** (DERIVED from the rows): mortar 29 µm; wood along the grain 1.7 mm; a stake in mud 3 cm; nails 4 cm; a pole in mud 15 cm; roots 0.4 to 3 m (trees paper's 10 kPa, 2 to 15 kJ/m²).
- **A blow brings at most its energy:** its force field is scaled until the strain it stores is what it brought (READ, `share_held`: a landing does this already). A round at a fence post can give the wall 76 J against 282 J for its five feet (DERIVED, #575): they hold. Today 70 of 75 pieces leave.
- **Deletes:** `Live::work` and `taken` (work per cell, any direction); `paid_for`, the all-or-nothing gate in `bonded_verdict`; "a blow is its mean force over one tick" in `loads_of`, the first stand-in of #430; the energy a landing drops when its next crack is too dear.
- **Absurd:** a joint opened by less energy than its work; a tank held by a block whose bonds are nearly paid while it pushes harder than what is left.

### Give

- **A joint's price along a push**, all from its row and polygon. Pulled open: tensile strength × area. Shifted: cohesion × area + friction × the weight on it. Turned: bending strength × section modulus ÷ the distance from the push's line. Pressed shut: the weaker side's crushing strength × area.
- **The surface** is the cheapest cut through joints between the pressed cells and the ground. The block returns that force until the cut's unpaid bond work is done; then everything on the pusher's side is loose where it stands. A joint pressed shut is priced, not paid: what stands behind is asked when the push reaches it.
- **Checks** (DERIVED). A 3.2 m length of the town house's plate (0.2 m thick READ, 0.15 m high ASSUMED): two sections at 25 kN each and 106 kN of bed, against 396 kN of bed for all 12 m: the length goes alone. A 74 cm trunk: the section under the bow holds about 3.6 MN, the foot 210 to 350 kN: the tree goes whole, at its foot. A fence board: section 1.67 kN, nails 10.5 kN (READ, `bound.rs`): it snaps (#453).
- **Numbers:** none new authored. Brick's crushing strength in a wall is Unknown: the row holds the unit's 36.5 MPa. Resolution: one generation of blocks a step, as today. Gone: `BEHIND`, `SAME_SIDE`, κ = 1, friction × plug depth.
- **Deletes** in `fracture/bound.rs`, about 410 of 777 lines (COUNTED from function spans): `Plug`, `Scratch`, `Way`, `joins`, `walk`, `parting`, `holding`, `price`, `through`, `shear_out`, `sides`, `least_side`, `shed`, `ways`, `give_along`; about 220 come (ESTIMATE). `settle` in `breakage/bounded.rs` (68 lines) shrinks to the account. `Bond::Section`'s special reading, `Way` in `net/ram.rs`, about 370 test lines (push paper's count).
- **Absurd:** a level push lifts a roof in the tick of contact; a trunk cut through at bumper height; a whole plate or roof slope leaves with one pressed block; a hull at full throttle stands against a stub under 2 m.

### Take

- A hole takes its volume from the chunk's mass, its shadow from each joint of the chunk (the section left bears) and the matter from a round's path: a round wholly inside an opening meets nothing. **The collider stays the whole chunk until the chunk goes:** a hull cannot fit through a 55 cm hole, so nobody can tell.
- The back of a wall is the scab law read for every push, a round's line included (shells A). A crushed chunk's volume stays as fill (`park/fill-shown-now`) or as drawn chips of the recorded volume.
- **Numbers:** StandIn: brick's crush factor, clay's dynamic pull (shells paper). Measured: the filler from 0.12 to 0.38 m behind the tip (#602).
- **Deletes:** "no law, collider or mass reads a hole"; `HOLES_PER_CHUNK` as a cap on what is true (the law reads sums; the drawn list may stay capped); `scab`'s `min(1, 2L/λ)`; a chip count set by eye.
- **Absurd:** a second round bursts on brick that is not there; a pier holed three times side by side stands; chips drawn at ten times the hole.

### Carry

- **Numbers:** none new. Stay: `LOAD_TOLERANCE`; one stage a tick (StandIn, #430). New Resolution: among joints over their strength, one opens only if no worse one shares a part with it (push paper, rule I).
- **Deletes:** the 45-line test and its paragraph in the design doc; opening every face at once (#445); a set ending at a seam of its own substance.
- **Absurd:** a piece at rest on nothing; a house at rest that loses a joint; pieces still coming loose 5 s after the last touch.

### Part

- A piece leaves when its joints are paid. Paid in place, the pusher overlaps what it pushes by work ÷ force: under 1 mm in brick, 0.6 m in roots (DERIVED). Where that would pass the solver's touching distance (Resolution, READ `touching_distance`), the piece leaves at once and each joint with work left goes along as a tie: it pulls with its strength left and is paid by the distance its faces part. Shorter openings are debited at once (READ, `debit_work`).
- A lasting force over a joint's strength starts it opening. A short opening is done inside the step, today's whole crack; a long one becomes a tie.
- **Deletes:** `RootPlate` and `Bond::AreaShare` (28 uses) and the root rows' three stand-ins, once rooted earth is baked matter on a stated seam.
- **Absurd:** a tree in the air with nothing under it; a tie that pulls after its work is paid.

## 5. By hand

**1. Corner drive, town house, today's mortar.** Give: the plate over the corner goes by one length; about three rafters lose their foot. Carry: a gable cut loose rests on a wall stub and presses two end rafters with 107 and 104 kN (MEASURED, #413); a rafter's nails and roof load hold about 9 kN (DERIVED, #413): the rafters go, the gable comes down, the roof to the next gable with it. A gable still bonded reaches 5 m over nothing, asks 0.17 to 0.27 MPa of its 0.69 (DERIVED, #413) and **stands**. That looks wrong and no law is at fault: the row holds a bending test's 0.69 MPa as mortar's pull. In lime (0.05 MPa) it comes down; 126 to 133 of 159 t stay (DERIVED, #413).

**2. With doors and lintels: why a slope slid in 4 of 6.** As run, the 12 m plate was one timber that a push takes whole (`joins`), so rafters parted 12 m from the tank, and the support solve opened 202 joints in the next tick. Here the plate goes by its 3.2 m length and joints open worst first: three or four footless rafters, no sliding slope. If it slides only with lintels, their redrawn cracks are the cause: the bake, not a law.

**3. Shot, shell, second round** (shells paper, DERIVED there). Solid 88 mm through one brick: 9 cm in, 54 cm out, 25 kg at 22 m/s; the wall stands. Explosive at the face: 0.19 m² right through, 1.0 m² of back face, 241 kg thrown; the pier stands. Today it crushes 16 to 19 l, all by fragments (MEASURED, #602): the long filler is the missing fact. The second round, wholly inside the opening, meets nothing. A pier 1 m wide then bears on about half and stands; two more holes beside the first and it goes. **Unexpected** (shells paper): 120 kg of thrown brick reaches the far wall with 2,800 N·s and pushes nothing, being drawn only. The missing truth: thrown matter is itself something that arrives. Not built.

**4. The 74 cm lime** (trees paper's figures). Give: the cut is the foot, 210 to 350 kN at the bow's 0.8 m. It leaves as one body with its near earth, tied by the roots' 135 to 224 kJ. Centre line: both tracks stand on earth the tree must lift; it stops the tank at 10 and at 20 km/h, belly on the root block. Track line: the belt climbs stem and plate, the hull rolls about 27° and drives on. From about 60° its own weight beats roots and plate. Limbs that land part by Carry on the moving piece; Take crushes brush. **Unexpected, two.** Earth under the ground line cannot leave today (READ: "the laws free no buried chunk"): the missing truth is that matter under the ground line leaves with its piece, and the ground it came out of does not meet it. And at 30 km/h the paper's own foot ploughs 11 m: what holds a root block against sliding in wet loam has no number.

**5. A fence post under a track.** A stake on the valley's `staked_in_mud` holds 0.15 kN pushed at the ground, and 135 J over a 3 cm opening (DERIVED from the row, 5 × 5 cm). The cut is its foot; it leaves at once, its tie pays out as it leans, it lies down and is driven over. The tank loses under 1 mm/s. **Unexpected:** on wet earth the post is not what gives. Under one side of a T-34-85 (157 kN) a 13.6 cm post holds 381 kN across the grain, and the earth under it 7 to 10 kN (DERIVED, from 20 kPa of shear strength, a guess): the first wheel treads it in. The missing fact is what the ground bears (#635), not the wood. On a hard road a tank climbs over it, and that is true.

**6. A mudguard struck** (2 mm sheet, 16 kg, eight bolts: 160 kN, 0.8 kJ, all ASSUMED; the list has no bolted row). A solid shot through it leaves 17 N·s, of which the part can take 9 J: holed, stays. A burst that gives it 210 N·s brings 1.4 kJ: it comes off. Same row, same account; the result is one bit, the falling piece is drawn.

**7. A tank resting on a pile.** Brick chunks under the track are asked by the held press, give and are crushed (READ, `debris::press`); their volume stays as fill and carries the track: 1 to 3 % of it would still let a track drop 15 cm, against 39 to 76 % today (#431). A stump is pressed shut down to the ground and holds; the tank may rest on it, rarely. At rest the held force does not change, so Carry solves nothing.

## 6. Landings

Each is playable alone. "Before" is what is measured before the next starts.

| | Landing | One would see | Deletes | Before the next |
|---|---|---|---|---|
| 0 | A roof sheet's landing, 160 to 860 ms today, mended | no stall as a roof lands | whatever repeats the solve | the landing inside one tick |
| 1 | **Carry hears** held forces, opens worst first, asks a set when its load changes | gable and roof over a lost corner come down in a second or two; no chimney top hangs | the 45-line test, all-at-once opening | cracked joints still bearing at a drive's end; held force over weight for pieces at rest; mean and worst tick |
| 2 | **Give by the cheapest surface**, the account by joint | no roof shoved off in one piece (5 of 9 lost roofs on main, MEASURED); a plate goes by its length; no tank left held by a block whose bonds it has paid (2 of 20 village drives, MEASURED) | section 4 | before building: the logged presses of 35 drives replayed with the new price, as the push paper did |
| 3 | **A blow by its energy** | one round no longer fells a board wall | section 4 | a burst still throws a 5 kg tile |
| 4 | Data: masonry one set, lime, ceiling clay, doors and lintels, boards with ends | a lost corner costs the gable, the roof to the next gable, half a ton of ceiling | sets ending at their own substance | the factoring of a damaged masonry set, in ms |
| 5 | **Holes are real**, the back face, the long filler | a second round flies through; a pier gives after several | section 4 | an ordinary fight and one wall hit many times, priced |
| 6 | **Ties**, rooted earth, brush | the lime as approved | `RootPlate`, `AreaShare` | ties alive at once |
| 7 | The floor | a 57 t tank drops 7 cm into the room | nothing | |
| 8 | Outside parts (#593, on hold) | a burst strips a mudguard | nothing | |

Crushed brick as fill (#431) is in flight beside these and needs none of them.

**Written before any run.** Landing 1, three corner starts: believable 100 to 145 of 159 t in place; absurd, nothing above the lost corner comes down, or under 53 t stays. Village house and hall: nothing more falls than today (their stubs bear 3.5 to 45 times what lies on them, DERIVED #413). Landing 2: a hull at a crawl against a long wall's end stands still or breaks blocks off it; absurd ends as in section 4. Later landings: the papers' own tables.

## 7. Cost on two cores (31.25 ms tick, mean bar 18.75 ms)

MEASURED today: mean 3.9 ms in the hall's rams; worst 14.5 ms in village houses, 13.5 to 16.0 in the town house (6 to 10 of it the support check), 28.1 with five houses at once. One pass of the check is about 0.6 ms.

DERIVED from those:

- **Carry hears:** one or two passes a tick for an owner while a push on it changes, 0.6 to 1.2 ms; nothing for what rests. The probe's worst tick did not rise (13 to 22 ms against 17 to 22, dev build, #413).
- **Give:** one cut a pressed block in place of up to 14 priced ways (MEASURED ledger, push paper): no worse.
- **A blow by its energy, ties, outside parts:** a scale factor, tens of constraints, a closed form.
- **Holes:** a refactor a hole. Unpriced; its own gate.
- **Boards with ends:** two to three times the roof's pieces, so landing 0 comes first.
- **The one that worries me most: asking masonry again at chunk scale.** "Every wall asked again when its load changes" cost 20 to 84 ms in the probe's worst tick (dev build, #413), and one set for a house's masonry is larger. A fixture wall of 139 chunks costs 3.7 M operations an event (design doc); the town house's masonry is about 300 (DERIVED from the recipe), so 12 to 17 M: 6 to 8 ms at #452's rate, itself DERIVED. It lands with lime, where it first matters, behind its own measurement.

**Wrecks (#631).** A wreck is a heavy body with a dead engine, and the laws name no kind of body, so they carry it as they are: walls and trees land on it (Carry on the moving piece), it pushes standing matter (Give), and where it rests on a floor or a stump Carry hears its weight. Thirty at rest: asleep they are in no solve, Give walks only active pairs (READ, `iter_active_touching`), and an unchanged held force is inside `LOAD_TOLERANCE`: nothing is solved. Their cost is what the client draws and a late joiner is sent: #631's own paper.

**Sound (#223).** `Record`, `Breakage`, `StepShown` and `BreakShown` tell the same things, with two changes. A tied joint is recorded cracked when its piece leaves and parted when the tie is paid: two moments sound already hears, its energy now over that span. A hole gains a back radius and a speed; its front radius stays its energy (#602). `spent` under 1 stays on the server.

## 8. Rejected, and least sure

- **The support check as the only judge, the solver's bound from it.** The first joint to reach its strength is not what lets a block move away, and a chunk-scale column a pressed block a step is ms each.
- **Every pressed block a body on solver joints.** Truest, but mortar opens over 29 µm. Kept where the opening is long: the tie.
- **The parked push law as built.** Its direction and account stay; its fixed pressed block gives way to the cut. Drag, `slid` and leaving over the clamp go: a paid block is a body, and its clamp is the solver's friction.
- **The dry-bed law (§10).** A block whose bonds a push has paid leaves at rest, as on main; what stood on it is judged without it and, once loose, rests on it as a body. A StandIn, named. The probe found 0 to 10 cracked joints still bearing a drive, none in a wall, and letting them go moved nothing (MEASURED, #413); if landing 1 shows many, this is the next law.

**Least sure.** The cut is new and unrun: its replay comes before its build. The held reading was run (READ in the probe's code, 30 December): the arm "every loose piece's force" of #413 passed exactly what each contact held through the step, and 12, 61 and 61 t stayed, with the hall and the village house losing more than today. That arm opened every failing joint at once and did not hear the tank or its belts. The solver squeezes a wedged piece with more than its weight (417 kN for a 98 kN gable, MEASURED #413), and Carry will hear the squeeze. Whether the fork's solver can hold a tie of bounded force is unchecked; no engine API is taken from memory. A ductile joint between two pieces that both stay is judged brittle.

**For the owner.** Lime mortar for the town house: it reverses "village bricks use cement-lime", and without it a bonded gable stands 5 m over nothing. The floor's height, two steps or three. Whether a hull at a crawl may be stopped by a long wall met end on.

## 9. Read by the orchestrator, 30 December

Accepted as the one design, and approved by the owner on 30 December ("Yes, build it this way"). Notes for whoever builds:

- **Lime is not asked now.** #413 measured lime together with resting weight heard at 68, 96 and 82 of 159 t in place, against the 126 to 133 t reckoned here. The question goes to the owner at landing 4, with drives in both mortars to compare, not before.
- **A hull stopped by a long wall met end on, at a crawl, is fair.** The owner has said that a tank may stall against a load greater than its push. No question.
- **Before landing 2, say how the cheapest cut is found.** A joint's price depends on the cut it is part of: friction asks what weight the cut leaves on it, turning asks about which line. So it is no plain smallest cut in a graph. Name the search, its bound a pressed block, and a case where it finds a cut that is not the cheapest.
- **Landing 0 was mended before this was written:** #452 replaced the solver of a landing's stop on 29 December (MEASURED on the bench: the 160-block sheet 282 ms before, 1.75 after). Five hall drives on two cores close it.
- **Landing 1 is not built before one probe:** the held force again, now with the worst joint first, and a line for each joint that opens: by which verdict, asked how much, bearing how much, and how much of what pressed on it was clamp and not weight or knock. If it is the clamp, the load to pass on is the least set of contact forces that balances the piece (#413).
- **Sleeping bodies and belts give no contact reading** (READ): Carry keeps a sleeper's last force awake, and takes a belt's share from its own bound.
- **Landing 1 is also the test of the design's least sure part**, the held force. Its believable and absurd ends stand in section 6. If a run lands at an absurd end, the reading is wrong and the design comes back here; no factor on the force.
- **Take's held press is one law for all matter**, standing or loose, with or without units: strength times the area pressed, paid over how far it sinks, down to the fill it becomes. Its paper is with the props (crushed straw, wagon halves, fence webs; brick never comes near it). Today a chunk without units is asked nothing (READ, `debris/press.rs`).
- **One more missing truth: what the ground bears** (#635). A lying post, a root block pushed at 30 km/h (section 5.4) and the feet of fences and poles all ask for it. It is no part of landings 0 to 5; landing 6 needs it for the root block.
