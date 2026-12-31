# Everything that breaks: one design (2026-12-30)

The game's houses, trees, fences and a tank's outside parts coming apart; game state only. A design on paper, read against the code at f4606a796. It answers `breaking-one-design-facts-2026-12-29.md`. Carry was run after the design was approved: `what-stays-up-2026-12-30.md`, "the paper" below. Nothing else here was run.

**Labels.** MEASURED names its run, issue or paper. READ is in today's code or data. DERIVED is worked by hand, here unless a paper is named. ASSUMED has no source.

## 1. The page

**One account and four laws.** Every plan is one of them read at another place, or data.

**The account.** A joint has a strength and a work over its area, both from data. It gives only when it is asked past its strength by something that also brings the work. Each joint keeps one number, `spent`, the share of its work that is paid. It softens straight to zero over its opening length, 2 × work ÷ strength, so it holds strength × √(1 − spent) (DERIVED: the simplest shape whose area is the work). At 1 it is open.

| Law | Truth | Reads | Writes | In the tick |
|---|---|---|---|---|
| **Give** | Between a pusher and the ground the weakest surface gives: no harder than its joints hold along the push, no further than their unpaid work | the step's contact points and belts; each joint's price along the push | the solver's bounds (force, work), then `spent` on that surface | inside the step, before the solve; its account right after |
| **Take** | What a round, a fragment, a burst or a track crushes is gone, for every reader; its volume goes on as dust, chips or fill | a load's energy over the crushing energy; a held press over the crushing strength | a chunk's volume and holes, crushed and dust records | after the step, first |
| **Carry** | What stands is in balance under everything that lasts longer than a step: forces exist in its joints, each within what its joint bears, that hold every block | weights; the force each contact and belt held through the step; joints at their strength left, less their holes | the blocks that must move are let go: `spent` on each joint that ties them to what stays. The rest is asked again | asked beside the tick; its answer enters after Take |
| **Part** | What no unspent joint ties to the ground is a body, and the same laws go on judging it. A joint whose opening is long goes along as a tie, paying out with the distance | `spent`, connectivity, opening lengths | bodies, ties, crack and part records | after Carry; ties inside the next solve |

The tick keeps today's order (READ, `breakage.rs`, `bounded.rs`, `debris.rs`): step with Give's bounds → Give's account → Take → Carry → Part → landings of moving pieces → colliders → record. An answer of Carry's takes a tick's length or more (section 7), so it is asked beside the tick, on a copy of an owner's state and loads taken at Carry's place in that order, and its answer enters at the same place in the first tick after it ends. A moving piece keeps today's law for its flight and its landing (READ, `debris::crumble`, `Assessment::advance`): section 8.

Give and Carry may read the same contact: Give bounds the step, Carry judges what the held force does to everything else. Both write the same `spent`, so nothing is paid twice.

**What arrives is not a law of breaking.** A contact brings a blow with its work, and a force held through the step (READ, `ContactGroup::held`: the least a point carried in every substep, so a spike is no press). Shells laws A, C and E and the long filler shape what a round or a burst brings; none adds a way to break.

## 2. Every row of the facts page

| Row | Becomes |
|---|---|
| A wall carries what rests on it | Carry hears the held force of contacts. Today it hears none (READ, test `a_standing_structure_hears_no_contact`) |
| Timber snaps along its length | No law of its own: Carry bends a member under a held press, its sections being joints read at their rim (READ, `bondsolve::Patch`); Give prices a section by its bending |
| A piece leaves only with all it carries | Give's surface: what hangs on the pressed piece by stronger joints is on its side of the cut |
| A push has a lever arm | The joint's price: shift or turn, whichever is less. Carry has moments at every joint; it never heard a push |
| A bond part-way open still holds | The account, and Part's tie |
| Wall and gable one body, asked again | Carry: the question is put to every block of an owner at once, so no set ends anywhere; an owner is asked again when its state or its load changes |
| A cracked seat bears at its edge | Carry: a spent joint between two blocks that stay is a dry face. It is pushed anywhere inside its corners, holds by friction on that push and never pulls. Between two bodies the solver is that law |
| Lime mortar; ceiling clay; doors, lintels, floor; a board ends; rooted earth; brush | Data: a joint kind, a substance row, a cut length. The mortar is decided: section 4 |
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
- **The village brick's mortar** is the owner's choice (section 9): an old weak mortar that crushes at 1.0 MPa. A joint bears a pull of 0.03 MPa and a slide of 0.055 MPa (MEASURED: Almesfer, Dizhur, Lumantarna and Ingham 2014, on 98 brick buildings; the paper, section 3). Today's row holds 0.69 and 0.165. The row goes in with landing 1, and every other number of it that a joint reads is brought to the same mortar.
- **Opening lengths** (DERIVED from the rows): mortar 0.7 mm, its opening work staying at 10 J/m² (29 µm in today's row); wood along the grain 1.7 mm; a stake in mud 3 cm; nails 4 cm; a pole in mud 15 cm; roots 0.4 to 3 m (trees paper's 10 kPa, 2 to 15 kJ/m²).
- **A blow brings at most its energy.** A landing does this already: its force field is scaled until the strain it stores is what the blow brought (READ, `share_held`). Carry's question stores no strain, so for what stands the rule is stated anew before landing 3 (section 8). A round at a fence post can give the wall 76 J against 282 J for its five feet (DERIVED, #575): they hold. Today 70 of 75 pieces leave.
- **Deletes:** `Live::work` and `taken` (work per cell, any direction); `paid_for`, the all-or-nothing gate in `bonded_verdict`; "a blow is its mean force over one tick" in `loads_of`, the first stand-in of #430; the energy a landing drops when its next crack is too dear.
- **Absurd:** a joint opened by less energy than its work; a tank held by a block whose bonds are nearly paid while it pushes harder than what is left.

### Give

- **A joint's price along a push**, all from its row and polygon. Pulled open: tensile strength × area. Shifted: cohesion × area + friction × the weight on it. Turned: bending strength × section modulus ÷ the distance from the push's line. Pressed shut: the weaker side's crushing strength × area.
- **The surface** is the cheapest cut through joints between the pressed cells and the ground. The block returns that force until the cut's unpaid bond work is done; then everything on the pusher's side is loose where it stands. A joint pressed shut is priced, not paid: what stands behind is asked when the push reaches it.
- **Checks** (DERIVED). A 3.2 m length of the town house's plate (0.2 m thick READ, 0.15 m high ASSUMED): two sections at 25 kN each and 35 kN of bed, against 132 kN of bed for all 12 m: the length goes alone. A 74 cm trunk: the section under the bow holds about 3.6 MN, the foot 210 to 350 kN: the tree goes whole, at its foot. A fence board: section 1.67 kN, nails 10.5 kN (READ, `bound.rs`): it snaps (#453).
- **Numbers:** none new authored. Brick's crushing strength in a wall has no field: the row holds the unit's 36.5 MPa, and the mortar's source gives the wall 11 MPa (DERIVED from its relation of unit, mortar and wall). Resolution: one generation of blocks a step, as today. Gone: `BEHIND`, `SAME_SIDE`, κ = 1, friction × plug depth.
- **Deletes** in `fracture/bound.rs`, about 410 of 777 lines (COUNTED from function spans): `Plug`, `Scratch`, `Way`, `joins`, `walk`, `parting`, `holding`, `price`, `through`, `shear_out`, `sides`, `least_side`, `shed`, `ways`, `give_along`; about 220 come (ESTIMATE). `settle` in `breakage/bounded.rs` (68 lines) shrinks to the account. `Bond::Section`'s special reading, `Way` in `net/ram.rs`, about 370 test lines (push paper's count).
- **Absurd:** a level push lifts a roof in the tick of contact; a trunk cut through at bumper height; a whole plate or roof slope leaves with one pressed block; a hull at full throttle stands against a stub under 2 m.

### Take

- A hole takes its volume from the chunk's mass, its shadow from each joint of the chunk (the section left bears) and the matter from a round's path: a round wholly inside an opening meets nothing. **The collider stays the whole chunk until the chunk goes:** a hull cannot fit through a 55 cm hole, so nobody can tell.
- The back of a wall is the scab law read for every push, a round's line included (shells A). A crushed chunk's volume stays as fill (`park/fill-shown-now`) or as drawn chips of the recorded volume.
- **Numbers:** StandIn: brick's crush factor, clay's dynamic pull (shells paper). Measured: the filler from 0.12 to 0.38 m behind the tip (#602).
- **Deletes:** "no law, collider or mass reads a hole"; `HOLES_PER_CHUNK` as a cap on what is true (the law reads sums; the drawn list may stay capped); `scab`'s `min(1, 2L/λ)`; a chip count set by eye.
- **Absurd:** a second round bursts on brick that is not there; a pier holed three times side by side stands; chips drawn at ten times the hole.

### Carry

- **The question:** can the joints, each within what it bears, hold the blocks? Among all forces the joints can bear, the blocks take the motion nearest to free fall that those bounds allow (Gauss' least constraint). That motion is unique; the forces are not, and nothing reads them. No stiffness enters, so no joint is asked for more than it bears, and one state has one answer whatever the order of its joints.
- **What a joint bears.** A whole bond: any push; a pull up to its tensile strength, read at its rim as today's law reads it (READ, `bondsolve::Patch`); a slide up to cohesion × area; a twist up to cohesion × area × the root of its face's polar moment over its area. A dry face (a rest, or a spent joint between two blocks that stay): a push anywhere inside its corners, friction on that push, no pull. A contact's or a belt's held force is a load on its block.
- **The rule.** A block that must move is let go: `spent` goes on each joint that ties it to what stays, and Part makes bodies of what is loose. Blocks that must move faster than 0.05 g go first; if there are none, every block that moves at all. One round an asking: the owner is asked again from its new state, hearing what the pieces let go now press with. A bond spent this way does not bear on as a dry face for the block it let go.
- **Beside the tick.** An owner is asked when its state or its loads have changed and no asking of it is out, one asking at a time, oldest change first. While an answer is out the owner stands as last judged; Give and Take go on every tick, so no push waits for Carry. An answer is laid on the blocks that still stand. A solve that does not end is *open*: nothing is let go, the server logs it, and the owner is asked again at its next change. An untouched construction is asked once, before play: one that cannot hold itself is refused.
- **A blow is not put to the question:** it does not last a step. What it does to what stands is Take's, the cracks its energy opens (READ, `fracture::crack`) and Give's. Its push on the whole waits for landing 3 (section 8).
- **Numbers:** none authored. Resolution: the acceleration that counts as none, 1e-4 g (five times over what an ended solve leaves on a held block, fifty under the motion 5 % past a limit, MEASURED); the 0.05 g that lets the fastest go first; a friction cone as a pyramid of eight edges and a slide's circle as four spans; the solver's step counts. Stays: `LOAD_TOLERANCE`. The stages of a collapse follow one another as fast as answers end: a StandIn for the structure's own response, as one stage a tick is today (#430).
- **Measured** (the paper: the town house, 503 blocks, 1,647 joints). Hand cases to three or four digits: a wall hung between smooth ledges comes down at 1.137 times its weight, as beam bending says. Two step schedules that share no step name the same blocks. A Rust crate names the reference script's blocks at all 203 recorded states in two mortars. Section 5.1 holds what the house does; section 7 the cost.
- **Deletes:** the 45-line test and its paragraph in the design doc; for what stands, the support check's verdicts on springs (a face lifted, tipped or slipped, a bond cracked, one stage a tick) and its load gate; opening every face at once (#445); a set ending at a seam of its own substance. Stay: the rim reading; `loose_groups`; the spring field itself, which Give's preload and a moving piece still read (section 8).
- **Absurd:** a piece at rest on nothing; a house at rest that loses a joint; pieces still coming loose 5 s after the last touch.

### Part

- A piece leaves when its joints are paid. Paid in place, the pusher overlaps what it pushes by work ÷ force: under 1 mm in brick, 0.6 m in roots (DERIVED). Where that would pass the solver's touching distance (Resolution, READ `touching_distance`), the piece leaves at once and each joint with work left goes along as a tie: it pulls with its strength left and is paid by the distance its faces part. Shorter openings are debited at once (READ, `debit_work`).
- A lasting force over a joint's strength starts it opening. A short opening is done inside the step, today's whole crack; a long one becomes a tie.
- **Deletes:** `RootPlate` and `Bond::AreaShare` (28 uses) and the root rows' three stand-ins, once rooted earth is baked matter on a stated seam.
- **Absurd:** a tree in the air with nothing under it; a tie that pulls after its work is paid.

## 5. By hand

**1. The town house after a tank, in the chosen mortar** (MEASURED, the paper, section 3: Carry's question under the house's own weight; the tank is the box its hull clears, and a block more than half inside is gone). Untouched, the house bears 3.8 times its weight before a first block moves. A corner clipped, 3.9 t taken: 3.2 times, nothing comes down. An end wall gone: its gable follows, 11.2 t, and the roof stays. Driven through from side to side where the cross wall stands: the cross gable, the rest of the cross wall and the blocks over both holes, 18.3 t. Driven through from end to end: both chimney stacks, their feet taken, 10.5 t. A house cracked through as the trial's corner drive left it (890 of 1,593 bonds whole) loses 16.6 t: the gable over the corner, a chimney top, roof boards. Today's mortar holds every one of these gables, the end wall's at 2.7 times its weight. Two things are not in these tons. Give: the plate over the corner goes by one length and about three rafters lose their foot (DERIVED). And what the loose pieces press with: laid on as loads, the pieces a tank touches bring down 0.2 t more at a clipped corner and 25.6 t more side to side.

**2. With doors and lintels: why a slope slid in 4 of 6.** As run, the 12 m plate was one timber that a push takes whole (`joins`), so rafters parted 12 m from the tank, and the support solve opened 202 joints in the next tick. Here the plate goes by its 3.2 m length, so three or four rafters lose their foot and no more; what then comes down is Carry's answer, not asked for this case. If a slope slides only with lintels, their redrawn cracks are the cause: the bake, not a law.

**3. Shot, shell, second round** (shells paper, DERIVED there). Solid 88 mm through one brick: 9 cm in, 54 cm out, 25 kg at 22 m/s; the wall stands. Explosive at the face: 0.19 m² right through, 1.0 m² of back face, 241 kg thrown; the pier stands. Today it crushes 16 to 19 l, all by fragments (MEASURED, #602): the long filler is the missing fact. The second round, wholly inside the opening, meets nothing. A pier 1 m wide then bears on about half and stands; two more holes beside the first and it goes. These were reckoned in the replaced mortar, whose back face parts at a dynamic pull of 2.14 MPa; the chosen row gives 0.093 MPa, so they are reckoned again before landing 5. **Unexpected** (shells paper): 120 kg of thrown brick reaches the far wall with 2,800 N·s and pushes nothing, being drawn only. The missing truth: thrown matter is itself something that arrives. Not built.

**4. The 74 cm lime** (trees paper's figures). Give: the cut is the foot, 210 to 350 kN at the bow's 0.8 m. It leaves as one body with its near earth, tied by the roots' 135 to 224 kJ. Centre line: both tracks stand on earth the tree must lift; it stops the tank at 10 and at 20 km/h, belly on the root block. Track line: the belt climbs stem and plate, the hull rolls about 27° and drives on. From about 60° its own weight beats roots and plate. Limbs that land part by the landing's law; Take crushes brush. **Unexpected, two.** Earth under the ground line cannot leave today (READ: "the laws free no buried chunk"): the missing truth is that matter under the ground line leaves with its piece, and the ground it came out of does not meet it. And at 30 km/h the paper's own foot ploughs 11 m: what holds a root block against sliding in wet loam has no number.

**5. A fence post under a track.** A stake on the valley's `staked_in_mud` holds 0.15 kN pushed at the ground, and 135 J over a 3 cm opening (DERIVED from the row, 5 × 5 cm). The cut is its foot; it leaves at once, its tie pays out as it leans, it lies down and is driven over. The tank loses under 1 mm/s. **Unexpected:** on wet earth the post is not what gives. Under one side of a T-34-85 (157 kN) a 13.6 cm post holds 381 kN across the grain, and the earth under it 7 to 10 kN (DERIVED, from 20 kPa of shear strength, a guess): the first wheel treads it in. The missing fact is what the ground bears (#635), not the wood. On a hard road a tank climbs over it, and that is true.

**6. A mudguard struck** (2 mm sheet, 16 kg, eight bolts: 160 kN, 0.8 kJ, all ASSUMED; the list has no bolted row). A solid shot through it leaves 17 N·s, of which the part can take 9 J: holed, stays. A burst that gives it 210 N·s brings 1.4 kJ: it comes off. Same row, same account; the result is one bit, the falling piece is drawn.

**7. A tank resting on a pile.** Brick chunks under the track are asked by the held press, give and are crushed (READ, `debris::press`); their volume stays as fill and carries the track: 1 to 3 % of it would still let a track drop 15 cm, against 39 to 76 % today (#431). A stump is pressed shut down to the ground and holds; the tank may rest on it, rarely. At rest the held force does not change, so Carry asks nothing.

## 6. Landings

Each is playable alone. "Before" is what is measured before the next starts.

| | Landing | One would see | Deletes | Before the next |
|---|---|---|---|---|
| 0 | A roof sheet's landing, 160 to 860 ms today, mended | no stall as a roof lands | whatever repeats the solve | the landing inside one tick |
| 1 | **Carry asks**, among every block, whether the joints can hold them, and hears held forces; the village brick's mortar | a gable follows the end wall under it; a house driven through from side to side loses its cross gable; a clipped corner brings nothing down; no chimney top hangs | the 45-line test, the support check's verdicts on what stands | spent joints still bearing at a drive's end; held force over weight for pieces at rest; an answer's ms and how many ticks late it enters; mean and worst tick |
| 2 | **Give by the cheapest surface**, the account by joint | no roof shoved off in one piece (5 of 9 lost roofs on main, MEASURED); a plate goes by its length; no tank left held by a block whose bonds it has paid (2 of 20 village drives, MEASURED) | section 4 | before building: the logged presses of 35 drives replayed with the new price, as the push paper did |
| 3 | **A blow by its energy** | one round no longer fells a board wall | section 4 | a burst still throws a 5 kg tile |
| 4 | Data: ceiling clay, doors and lintels, boards with ends | half a ton of ceiling comes down with what carried it; a board ends where it is cut | nothing | an answer's ms with a roof's boards as pieces |
| 5 | **Holes are real**, the back face, the long filler | a second round flies through; a pier gives after several | section 4 | an ordinary fight and one wall hit many times, priced |
| 6 | **Ties**, rooted earth, brush | the lime as approved | `RootPlate`, `AreaShare` | ties alive at once |
| 7 | The floor | a 57 t tank drops 7 cm into the room | nothing | |
| 8 | Outside parts (#593, on hold) | a burst strips a mudguard | nothing | |

Crushed brick as fill (#431) is in flight beside these and needs none of them.

**The bar** is the expectation list at the top of the facts page: what has lost its support comes down within a second or two, what still has support stays, nothing leaves that was not touched and has not lost its support, and a tank gets through or stalls against a load greater than its push. Today's game and a count of roofs or tons are references, never a bar; section 5.1's tons are such references. Landing 1, absurd: an untouched house loses a block; a block leaves far from every touch with its support whole; a drive leaves under a third of a house standing. The village house and the hall were not asked in the chosen mortar: their first drives are observations. Landing 2: a hull at a crawl against a long wall's end stands still or breaks blocks off it; absurd ends as in section 4. Later landings: the papers' own tables.

## 7. Cost on two cores (31.25 ms tick, mean bar 18.75 ms)

MEASURED today: mean 3.9 ms in the hall's rams; worst 14.5 ms in village houses, 13.5 to 16.0 in the town house (6 to 10 of it the support check), 28.1 with five houses at once. One pass of the check is about 0.6 ms.

- **Carry** (MEASURED, the paper, section 4: hosted runners of three processor kinds, one thread, the town house's 2,976 unknowns in f64, the step's matrix factored by 6 × 6 blocks in a least-fill order found once a house, built for AVX2). A step: 1.0 to 1.8 ms. An answer from the last answer: 26 to 46 ms at the median, 61 to 105 at nine in ten, 1.4 to 2.5 s at most (2 of 229 rounds, which start from nothing). The untouched house from nothing: 76 to 128 ms. Without AVX2 1.3 to 1.5 times slower. Every solve of the 203 recorded states ended; right past a limit, 5 of 2,754 askings did not. On half a core beside the tick: 5 to 9 changed houses a second; one house hears 2 to 3 ticks after its change at the median, 4 to 7 at nine in ten, 2.9 to 5 s at worst; the last of five houses changed at once after 11 to 18 ticks. Nothing for what rests. What of today's 6 to 10 ms stays in the tick for Give's preload is not measured.
- **Give:** one cut a pressed block in place of up to 14 priced ways (MEASURED ledger, push paper): no worse.
- **Ties, outside parts:** tens of constraints, a closed form. **A blow by its energy:** unpriced until its rule is stated for the question.
- **Holes:** a refactor a hole. Unpriced; its own gate.
- **Boards with ends:** two to three times the roof's pieces, so landing 0 comes first, and Carry's answer grows with the blocks: its own measurement, landing 4.

**Wrecks (#631).** A wreck is a heavy body with a dead engine, and the laws name no kind of body, so they carry it as they are: walls and trees land on it, it pushes standing matter (Give), and where it rests on a floor or a stump Carry hears its weight. Thirty at rest: asleep they are in no solve, Give walks only active pairs (READ, `iter_active_touching`), and an unchanged held force is inside `LOAD_TOLERANCE`: nothing is asked. Their cost is what the client draws and a late joiner is sent: #631's own paper.

**Sound (#223).** `Record`, `Breakage`, `StepShown` and `BreakShown` tell the same things, with two changes. A tied joint is recorded cracked when its piece leaves and parted when the tie is paid: two moments sound already hears, its energy now over that span. A hole gains a back radius and a speed; its front radius stays its energy (#602). `spent` under 1 stays on the server.

## 8. Rejected, and least sure

- **Carry as the only judge, the solver's bound from it.** An answer takes 26 to 46 ms (MEASURED); a step needs its bound inside the step.
- **Every pressed block a body on solver joints.** Truest, but mortar opens over less than a millimetre. Kept where the opening is long: the tie.
- **The parked push law as built.** Its direction and account stay; its fixed pressed block gives way to the cut. Drag, `slid` and leaving over the clamp go: a paid block is a body, and its clamp is the solver's friction.
- **Joints opened one by one on a field of springs**, all at once (#445) or the worst first (tried 30 December). Springs pick one set of forces among many, an opened face is gone for good, and a joint over its strength hands on its whole load: one state gives 10, 87 or 33 t by the order of opening (MEASURED, the paper, section 1).
- **A bond spent in an answer bearing on as a dry face in the same answer.** Any squeeze counts for friction, so the spent bond holds more than the whole one: two chimney stacks with their feet gone stood (MEASURED, the paper).
- **The question asked part by part**: a factor of 2.7 for more code, and near a limit it named 15 t of other blocks. **f32:** one state names 65 other blocks. **The interior point alone:** it ends, and leaves up to 3.7e-3 g on held blocks (all MEASURED, the paper).
- **A blow put to the question as a force.** It does not last a step, and an owner under fire would be asked every tick at an answer's 26 to 46 ms.

**Least sure.**

- **The held force** was the trial's undoing and is still unrun under the question. On springs, hearing every loose piece's force left 12, 61 and 61 of the town house's 159 t in place (MEASURED, #413). The solver squeezes a wedged piece with more than its weight (417 kN for a 98 kN gable, MEASURED #413), and Carry will hear the squeeze. If the squeeze is what brings blocks down, the load to pass on is the least set of contact forces that balances the piece (#413). Sleeping bodies and belts give no contact reading (READ): Carry keeps a sleeper's last force awake, and takes a belt's share from its own bound.
- **The tank.** In every measured case the tank is a box that takes blocks away. What its hull and belts hold against standing blocks was never put to the question.
- **The slide.** The row's 0.055 MPa is the source's laboratory line; for slide tested in the wall its authors propose 0.1 MPa, at which the end wall's gable would hang (DERIVED from the columns asked, not run). And one joint has two prices for a slide: Give adds friction on the weight that presses it, as the source's own law does, while Carry's whole bond bears its cohesion alone, as measured.
- **A spent joint's friction** is the brick row's 0.65, as run. The guideline built on the same tests gives a very soft joint 0.3 (READ: New Zealand's assessment guideline for existing buildings, part C8, July 2017, Table C8.4).
- **Lateness.** An answer enters ticks after its change, at a tick the machine's speed sets, so a drive no longer repeats tick for tick. At its worst (2.9 to 5 s) it is past "a second or two" and at this design's own absurd end.
- **Two laws for one joint.** What stands is judged by the question; a moving piece, in flight and as it lands, is still judged on springs, and Give's preload still reads the weight springs put on a joint. The question's forces are not unique, so it cannot hand Give that weight.
- **A blow.** Until landing 3 a burst's or a round's push moves nothing that stands, and landing 3's rule, written for a field of springs, has to be stated for a question that stores no strain.
- **The acceleration that counts as none.** Two cells of the paper's table hang on it: at 1e-6 g a gable goes that 1e-4 g holds.
- **The mortar's opening work** was never tested at a bond this weak: its 0.7 mm is the row's work over the chosen pull.
- **Give.** The cut is new and unrun: its replay comes before its build. Whether the fork's solver can hold a tie of bounded force is unchecked; no engine API is taken from memory. A ductile joint between two pieces that both stay is judged brittle.

**For the owner.** The floor's height, two steps or three.

## 9. Decided

- **30 December, the owner:** this is the one design ("Yes, build it this way").
- **31 December, the owner: the village brick's mortar** is the old weak one, 1.0 MPa of crushing strength by Almesfer and others (2014): pull 0.03 MPa, slide 0.055 MPa. Chosen from a picture of the town house after a tank in today's mortar and in this one. It replaces "village bricks use cement-lime" (2 December).
- **31 December: Carry is built anew** as section 4 states it. The trial of 30 December, held forces heard on springs with the worst joint opened first, did not land: of three corner drives one looked right, in one a gable still hung, in one an untouched wall came loose.
- **Landing 1 starts with a recording:** the tank's contacts in a drive through a house in the chosen mortar, and the question put to the recorded states. If that shows what the paper did not foresee, building stops and the design comes back here.
- **Landing 1 is also the test of the design's least sure part**, the held force. If a run lands at an absurd end, the reading is wrong and the design comes back here; no factor on the force.
- **A hull stopped by a long wall met end on, at a crawl, is fair.** The owner has said that a tank may stall against a load greater than its push.
- **Before landing 2, say how the cheapest cut is found.** A joint's price depends on the cut it is part of: friction asks what weight the cut leaves on it, turning asks about which line. So it is no plain smallest cut in a graph. Name the search, its bound a pressed block, and a case where it finds a cut that is not the cheapest.
- **Landing 0 is mended:** #452 replaced the solver of a landing's stop on 29 December (MEASURED on the bench: the 160-block sheet 282 ms before, 1.75 after; five hall drives on two cores, a landing at most 1.8 ms).
- **Take's held press is one law for all matter**, standing or loose, with or without units: strength times the area pressed, paid over how far it sinks, down to the fill it becomes. Its paper is with the props (crushed straw, wagon halves, fence webs; brick never comes near it). Today a chunk without units is asked nothing (READ, `debris/press.rs`).
- **One more missing truth: what the ground bears** (#635). A lying post, a root block pushed at 30 km/h (section 5.4) and the feet of fences and poles all ask for it. It is no part of landings 0 to 5; landing 6 needs it for the root block.
