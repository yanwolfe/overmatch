# Loose pieces under a press: what a loose piece of a building returns to the body that presses it (#661)

Game state only: the boards, posts, blocks and rubble of a building in the video game, and the tank hull that presses them. Written on main `75103da40`; the files of section 1 are `park/rubble-fine`'s line for line. Numbers are MEASURED (the hosted shed drive, `tmp/orchestrator/village-shed/s5.txt`, `park/village-shed` `c6eb759b7`; or the paper named), DERIVED (worked here, with two throwaway scripts of a second each: `plug.py` restates `fracture::bound`'s plug law and asks it of the shed's bake, so it is my reading of the law and not the law; `wedge.py` is the shed between bow and earth), READ (code or a source) or ASSUMED. Nothing was compiled or run in the game.

## The answer

1. **Missing:** a loose piece's joints are asked only after the step, about a push the solver has already passed through the piece as one rigid body.
2. **Taken: Give asks a loose piece as it asks what stands.** The same plug law, unchanged, with the piece's other contacts as its ground. The shed's pressed blocks return at most 204 kN where they passed 2.77 MN, and the bow gains 0.03 m/s (0.35 by force alone, before the work runs out) where it gained 4.37.
3. **Price:** 20 to 40 µs for each body on each pressed piece each step, before any answer is kept: under 0.5 ms for what a tank meets. How many there are while a house falls is not measured and may cost milliseconds, so the first step is a recording.
4. **Not cured here:** a lone chunk of wood. It has no joint; what it returns is Take's held press and what the ground bears (#635), both owed already. Its mass alone gives the bow 0.02 to 0.11 m/s.
5. **The standing wall's law is not touched** and need not change.

## 1 What happens now, in the order of one step (READ)

1. **Contacts** are found once a step, from the step's start poses (`bounded.rs:23–27`).
2. **`bound_contacts`** (`bounded.rs:559–654`; ordered `1073–1078`, before `PrepareContactConstraints`) walks every touching active pair (`gather`, `514–520`). `meet` keeps a point only on a placed owner: `Owners` is `Without<Piece>` (`138–148`) and `474–476` reads "A piece or any other body: ordinary contact"; `standing()` panics on a piece (`355–358`). A point on a loose piece gets no group and no budget.
3. **`press::name`** (`press.rs:416–452`, ordered `457–462`) bounds one kind of piece only: a lone chunk with sections that is already `Yielding`, at the points a moving body pushes down (`130–132`). `lone` (`299–305`) refuses a piece of several chunks, and only a material with units has sections (`hulls.rs:90`): brick. A lone chunk of wood is asked nothing (`press.rs:19–21`).
4. **The solve.** "A manifold point in no group and no budget is Avian's rigid contact bit for bit" (`reaction_bound.rs:51–52`): it returns whatever stops the approach, through every body in the chain, and the earth under the last is a rigid floor (#635).
5. **`release`** (`bounded.rs:828–883`) counts the step's work and frees plugs, of placed owners only.
6. **`press::read`** (`press.rs:309–382`, before the landings, `464–469`) reads what lone chunks with sections held; one past its strength yields from the next step: "The bound follows the load by a step" (`39–44`).
7. **`crumble_landings`** (`crumble.rs:804–935`) is the first to ask a piece of several chunks (`820`), and only one that was struck: closing faster than the rest speed, and moved (`463–465`). The blow the solver passed is put to the joints' field, up to 16 passes (`128`, `172–258`); what parts leaves the next tick (`913`).

**In the drive** (MEASURED). Tick 249: the standing shed returns the bow 3.8 kN s, level. Tick 250: 86 of the shed's 98 chunks come loose as one body of 2,570 kg, standing on two corner posts; the front and end posts stay in the earth. Tick 251: the bow's lower plate (normal 34° under level) presses it with 86.6 kN s, 2.77 MN, 72.8 kN s of it down; the earth returns 74.2 kN s up through the two posts; the hull loses 0.79 m/s and the bow leaves at 4.37 m/s. `crumble` then takes five end-wall boards off, 22.5 kg each: asked after the blow, the joints part at the wrong end. Tick 252: the bow lifts the shed by its back with 36.7 kN s.

**Why so much** (DERIVED, `wedge.py`). Plate friction 0.44 and earth friction 0.47 leave 0.16 of the plate's push to move the shed along, so bringing 2.57 t to 4.85 m/s takes 78 kN s: 6.3 times its momentum. With no earth under it the shed's mass alone still takes 15 to 21 kN s and lifts the bow at 0.5 to 1.2 m/s.

## 2 The missing truth

A piece that has come loose is still built: between the body pressing it and whatever holds it back (what it rests on, or its own mass, which no push brings to pace within a step except through its joints) the weakest surface through its joints gives, as it did while it stood. The game asks a loose piece's joints only after the step, about what the solver has already passed, and asks a lone chunk without units nothing, so for one step a loose piece returns whatever stops the hull.

The one design already says it: Give's sentence has no "standing" in it, and Part ends "the same laws go on judging it" (`breaking-one-design-2026-12-30.md`, section 4).

## 3 Three ways

**Way 1. Give asks the piece.** For a block B of a loose piece, pressed by a dynamic body along a (its travel and force relative to the piece, and each pressed face):

`J(B, a) ≤ dt · min over ways w of R_w`, `R_w = Σ r_j(w) over the joints on plug_w's rim, ÷ (1 − μ) for a way sideways`; `work on B ≤ min over w of (E_w − work done)`

Ways, plugs, `r_j` and `E_w` are `fracture::bound`'s as they are (`give_along`, `735–751`). A way is shut where its walk meets a face pushed back against it within 45°: for what stands the ground (`walk`, `468–475`), for a piece any other contact on it, by whatever body. That is the design's "a joint pressed shut is priced, not paid": what lies behind is asked when the push reaches it, as the piece's own presser. A plug that is the whole piece has no joint on its rim and names no bound: moving the piece is the solver's, so a free piece is shoved as today. No preload: a piece's joints carry an unknown press (StandIn; it gives sooner than the truth). Only a dynamic body pushes, as today, so a landing on the earth stays `crumble`'s.
- *Deletes:* `Without<Piece>`, the "ordinary contact" arm and the panic; the slice "Joints under a press" that `press-strength-design-2026-12-23.md` still owes (a field solve for each pressed group each step); `Live::work` being emptied when a group leaves (`breakage.rs:1002–1005`); any thought of a rule for sheds, posts or counts.
- *Hurts:* (a) piece on piece is asked too. The village mortar holds 6 kN pulled and 11 kN slid over one 0.8 × 0.25 m joint (DERIVED; 0.25 m ASSUMED), and the median load on a chunk when it gave was 9 to 17 kN (MEASURED, `rubble-too-fine-2027-01-02.md`, section 1): a piece with air behind the press will part under resting rubble, and a fallen house may keep fewer big pieces. (b) It inherits Give's known faults: the plug takes all behind within 45°, one generation a step, freed matter overlapped for a step. They are mended once, for both. (c) One budget a point (`reaction_bound.rs:365`) has to hold between two pieces and against `press::name`.
- *Price:* 2 to 4 units a body on a piece, at most 9.5 µs each (READ, `bounded.rs:403–407`, which says it overstates today's): 20 to 40 µs, beside the 36 µs an awake piece costs in all (MEASURED, rubble paper, section 5). A tank meets about a dozen loose chunks at a time (READ, `press.rs:413–415`): under 0.5 ms. A fall of three houses leaves 27 whole pieces a house on main and more since (MEASURED, rubble paper, sections 1 and 5); at 80 to 240 such pieces under two or three bodies each (ASSUMED) that is 3 to 29 ms on one core while they fall, if no answer is kept. Step 0 counts them.

**Way 2. The joints asked inside the step.** `J ≤ λ · J_rigid`, `λ = min over joints of s_j ÷ |f_j|`, f the piece's joint field under the substep's contact impulses and its own inertia (`Assessment::landing`), solved between substeps; a joint past its strength parts there.
- *Deletes:* `crumble`'s reading after the step for what a body struck (about half of its 949 lines, ESTIMATE).
- *Hurts:* a still field spreads a 31 ms blow over the whole piece, so joints far from the bow part with it (the five end-wall boards of tick 251); springs pick one set of forces among many, which is why Carry was built anew; parting inside the step was priced and turned down (2.8 to 4.8 ms a ramming tank, `strength-limited-contact-design-2026-11-21.md`, "What the tick decides").
- *Price:* one field of the piece each substep; a landing's is up to 1.8 ms (MEASURED, one design, section 9): fifty times Way 1.

**Way 3. Bound only the ends.** `F ≤ min(σ_crush · A_pressed, q_ground · A_rest)`: Take's held press, and what the ground bears.
- *Deletes:* nothing. *Needs:* a pressed area the solver's points do not give, and #635's number.
- *Hurts:* it does not cure. The shed stays rigid, and its mass alone returns 480 to 680 kN. It also lets pieces into what they rest on, which stays rigid today (`press.rs:25–26`).
- *Price:* a `min` a point. Both truths stay owed for the lone chunk, beside Way 1, not in its place.

| |Today|Way 1|Way 2|Way 3|
|---|---|---|---|---|
|**The shed** on two posts, bow at 4.9 m/s|2.77 MN; bow +4.37 m/s, hull −0.79 m/s (MEASURED)|Lowest board: 68 kN, 177 J, slid up off its nails. With the two posts between: 204 kN, 2.0 kJ. Bow +0.35 m/s by force alone, +0.03 by work. The whole shed: 13 to 23 kJ of the hull's 683 kJ, and 0.21 m/s to carry 2.6 t along (DERIVED)|The same nails first, the same order of force; 86 chunks and 280 joints solved a substep|480 to 680 kN, bow +0.5 to 1.2 m/s (DERIVED)|
|**A pile of bricks under a track**|Lone chunks by sections and bearing, beds rigid, rows return the belt's load (READ)|The same code on the same inputs. A piece of several lying on the pile is pressed onto what is under it: shut, rigid as today. Hollow beneath: a 0.8 m block leaves at 44 kN (DERIVED)|Every pressed piece of several solved each step|As today|
|**A gable across a hull**, 5 t (ASSUMED)|Lands rigid: at 5 m/s 25 kN s in one step, 800 kN, the hull pushed down at 0.44 m/s; crumbled after (DERIVED)|Each block on a hull edge returns at most 44 kN and is punched out; at rest 49 kN on three blocks lies|As Way 1, by field|Rigid|
|**A roof pressed from above** (the shed's planks)|Rigid: carries a tank over a hollow|On the heap: shut, carries. Hollow beneath: a rafter leaves at 75 kN, a plank at 197 kN (DERIVED)|As Way 1|Not asked: no units|
|**A fence** panel come loose|Rigid; light, harmless unless wedged|As it stood: a board leaves its rails at 10.5 kN (READ, `bound.rs:381–383`); its 1.67 kN section is asked by no law, standing or loose (#453)|Snaps at the section|Not asked|
|**A lone post or tie**, 29 to 67 kg|Rigid|Rigid: 0.33 kN s of its own, bow +0.02 m/s, +0.11 if wedged as the shed was. Under the bow plate it cannot lock (the plate's normal is 56° from plumb, the friction cones are 24° and 25° wide); under the belly it can: a stall, no hop (DERIVED)|Rigid|Bounded, once the area and the ground exist|

**How others bound it** (READ, searched for this paper). PhysX lets a callback set each contact point's greatest impulse before the solve ([`PxContactModifyCallback::setMaxImpulse`](https://github.com/NVIDIAGameWorks/PhysX/blob/4.1/physx/include/PxContactModifyCallback.h)). Havok's break-off utility "monitors and clips the impulse acting on a compound sub part" and breaks the part off past its limit ([`hkpBreakOffPartsUtil.h`, a 2009 SDK mirror](https://github.com/nitaigao/engine-game-factions/blob/master/etc/vendor/havok/Source/Physics/Utilities/Destruction/BreakOffParts/hkpBreakOffPartsUtil.h)). A Unity recipe predicts the impulse from momentum in that callback and switches the pair off past the object's tolerance ([forum](https://discussions.unity.com/t/experimental-contacts-modification-api/798637?page=9)). Way 1 is Havok's shape, with the limit derived from joints instead of authored, and work added.

## 4 The way I take: Way 1

It is the approved design's own sentence, one law for what stands and what is loose. It cures by a factor of a hundred where Way 3 cannot, at a fiftieth of Way 2's price. It calls `give_along` as it is: for a placed owner the new input, the rests, is empty.

**Landing**, one reader a step:

0. **Record, then replay; no law.** The shed capture writes, each tick, every touching pair of a dynamic body and a piece of several chunks, with its points and the piece's state; a reader in `tmp/` puts them to `give_along`. Drives: the shed, rubble-fine's fell, mid and side, one hall drive; three nudged starts each. It reports pairs and units a tick, the share that repeats the tick before, the prices, the ways shut by rests, and the blocks that would part under pieces alone. Go: the shed's first blocks in the class of 50 to 250 kN, and fell's worst tick dearer by under 1 ms at 9.5 µs a unit. Past that, step 4 comes before step 2. Recorder and reader are deleted when they report.
1. **The law reads a piece.** `fracture/bound.rs`: `Standing` takes the piece's rests (cell, and the way it is pushed back); `walk` ends at one as at a ground face. `breakage.rs`: a `Standing` of a `Hold::Moving` owner, no preload; a group that leaves keeps its cells' work.
2. **The step asks it**, in the same landing as step 1. `bounded.rs`: a piece of several chunks is an owner; every contact on it outside the pressed block is a rest; pushes are read relative to the piece where it is met (`pressing`, `289–351`, takes the owner as still). `release` parts a piece's plug through the pieces' own split (`PendingSplit`, `debris.rs`), with the piece's motion; `crumble` already skips a piece that splits this tick (`crumble.rs:801–803`). Between two owners of one point both groups are named (the point takes the least, `reaction_bound.rs:26–28`), one budget of the smaller work, and the side whose group ran short (`Bounds::short`) takes it. A belt's row on a piece keeps its load group (`run_face`) and takes the least of the two, as it does on a yielding chunk today.
3. **Measure, then the prose:** `press.rs:19–21`, `bounded.rs:1–6` and `crumble.rs`'s head say who asks a piece's joints and when; #661 closes; the press paper's slice is struck.
4. **Only if 0 or 3 asks for it: kept answers.** A block's price along a way is kept while the piece's state, the pressed cells, its rests and the way (`SAME_WAY`) hold. Resolution, no law; what stands takes it too.

**Tests, by invariant** (strengths read from their rows; a generic frame on two feet as fixture, no shed):

|Invariant|The mutant it catches|Who relies on it|
|---|---|---|
|Loose and touching nothing else, a block returns no more than the same block did standing, for the same push|a piece priced with the preload or the ground joints of its placed past|the hull: no jolt|
|A way that closes on a rest is shut; the same piece in the air is open|rests dropped: a panel lying under a hull is cut every step|a tank over rubble|
|A plug that is the whole piece names no bound: its points are Avian's, bit for bit|"no joint on the rim" read as a bound of nothing: the hull passes through|nothing phases|
|Paid once, parted once: a block whose cut is paid leaves the same tick with the piece's motion, its rim spent|fragments born at rest, as a standing plug is: they stop dead in flight|Part|
|One budget a point; only the side that ran short spends|the same joules paid to both sides|the account|
|Shipped plugin: over any step a loose piece returns a driven body no more than the bounds named for it (`Bounds::returned`)|a point left out of its group|#661|

**Measured before and after** (hosted, two cores, three nudged starts):
- The shed drive: the most the bow gains upward in a tick (4.37 m/s), the most the hull loses in a tick (0.79 m/s), nose-up by tick 260 (0.142 rad), ticks with over 5 kN s on a loose piece (2: ticks 251 and 252); frames of the passage, judged by eye.
- Fell, mid, side (rubble paper, section 5): whole pieces and rubble share, pieces awake 73 s on, houses at rest, the tick 20 to 30 s on (18 ms, 6 to 31) and in the last 10 s (6 ms, 4 to 16).
- A hall and a village house driven through: units a tick, mean and worst tick.

**Must not move.** A tank riding over rubble: lone chunks (`press.rs`), beds and fill, the belts' loads (`run_face`) and Give on what stands run the same code on the same inputs. Compared once in the report (how far the tank gets in mid and side, their rubble share, within the spread between starts), and no test is left behind. What may move, and is reported for the eye: pieces of several chunks with air behind the press.

## 5 What would prove me wrong

- **The replay of step 0 prices the shed's blocks outside 50 to 250 kN, or finds no way open at tick 251.** Then my reading of `walk` and `holding` is wrong, and this paper's shed column with it.
- **After step 2 the bow still gains over 0.5 m/s in a tick.** Then the force passes where no joint is: a lone chunk as a strut, or rests that shut every way. The missing truth is then Take's and the ground's, and this landing was the smaller half.
- **A fallen house keeps clearly fewer big pieces than rubble-fine's, or more of it turns to rubble.** Then the stand-in is too weak: the press's friction on the cut is a missing term. No factor on a strength.
- **Fell's tick rises by more than 1 ms with answers kept.** Then asking every pressed piece is too dear on two cores, and the question of which presses need asking comes back here, as a question of truth and not as a threshold.
- **A tank at a crawl cuts a loose shed it should shove.** Expected (DERIVED, on the same two posts): at 0.1 m/s the wedge asks 1.6 kN s and 80 J, under the lowest board's 177 J, and the shed is shoved whole; at 0.3 m/s 4.9 kN s and 730 J: that board goes and the posts (916 J each) shove the rest; at 5 m/s it is cut. A shed no tank can nudge whole, and one shoved whole at 5 m/s, are the two absurd ends.
- **Heaps that do not come to rest.** Asked in every step, lone chunks' sections kept three fallen houses awake some 10 s longer, at about 10 ms a tick (READ, `press.rs:43–44`); joints asked in every step may do the same. Rubble-fine's count of houses at rest shows it.
