# The whole codebase: the few patterns worth acting on (2026-12-27)

Subject: the source code of a video game. Anything about damage, crew or rounds is game state only.
Tree: `0b54d99eb`. Six readers proposed 21 patterns, each was tested by a sceptic, and this note weighs them. It is the companion of `simplify-2026-12-27.md` (this week's landings, #566) and repeats none of it.

**Labels.** MEASURED = counted or timed; "recounted" = counted again for this note, otherwise a reader's or tester's count. DERIVED = worked out from such numbers or from code. READ = seen in source or in an issue. GUESS = neither. Nothing was built or run.

**The measure.** No players yet; the goal is an early access with 30 tanks in one Battle (#196); speed of development outweighs stability, debt outweighs both; a platform is drift.

## Verdict

- No single idea halves this codebase, and nobody found a wrong foundation. The five below take out about 15,000 lines (DERIVED), of which about 11,000 are Rust: 3 % of the 383,092 lines under `src` (MEASURED).
- The biggest cut is also the least risky: tools and prototypes that have answered their question.
- Only one of the five is mainly about speed (item 3), and it must be priced before it is built.

## The pattern behind the patterns

**One founding choice explains five of the 21.** In July a player's machine was built as a second copy of the server's simulation, so that it could predict and be corrected. Prediction ended on 15 August (ADR-0037), rightly. The clean-up took the predicting. It did not take what predicting had needed:

| Made for the predicting copy | Date (MEASURED, git) | Item |
|---|---|---|
| `ClientReplica`, which switches the server's laws off one by one on a client: 20 run conditions (recounted), 25 switches in all | 7 July | 5 |
| Physics bodies attached to a replicated tank, an open row in `ARCHITECTURE.md`'s debt ledger | 13 July | 5 |
| The machine gun's shot starts, sent as up to three copies that may be lost | 14 July | 4 |
| Crew state rebuilt on the client into the server's own form | 11 July | rides along |
| The proof that a Mac and a Linux server compute equal bits, made against a storm of corrections (ADR-0028) | 21 July | 1 |

**The same habit without the client explains six more: the reason went, the machinery stayed.**

- Rubble is frozen by our own code because Avian 0.7 kept resting pairs busy. Avian 0.8 does not (item 2).
- The wall prototype was made before houses broke in the game (item 1).
- The tree's Blender pipeline was made when the model file was the shipped tree (item 1).
- A sweep's answer has been written down since 3 November; the sweep is still kept up (item 1).
- Whole-game tests queue one at a time because of a 65 MB model read twice; the files are 8 and 6 MB now, and the simulation does not read them.
- Every collider keeps a history of poses that moving tank armour needed; armour left the colliders in November.

**A smaller habit explains five:** one thing stated twice, with a test that both agree (number rules, wire types, shader laws, model files). #566 has begun on it; no project is needed.

**So this is not a design fault but a missing question.** "Commit to one path" deletes the losing alternative. It does not ask what else stood on the old reason. Proposed, as one more sentence of that rule and no new gate: *when a reason goes, what stood on it goes in the same change, or is listed on an issue.*

## The five, in order

| | Idea | Goes away | Faster | When |
|---|---|---|---|---|
| 1 | Tools that have answered leave | about 11,000 lines | builds a little, tree-wide edits | now, in four parts |
| 2 | Rubble rests once | about 2,700 lines, 13 % of the Avian fork | server, a little | with the hosted run #431 asks for first |
| 3 | One drawing per moving part of a tank | few lines; two thirds of a tank's drawn pieces | the client at 30 tanks | price at the next quiet hour; build before step 3 of #523 |
| 4 | A machine gun's shot is announced like the main gun's | 700 to 850 lines | the network | any time; `src/net/shot_transport.rs` is free |
| 5 | The player's machine asks the world, it does not simulate it | 200 to 400 lines, one open debt | client frames and loading, unknown | price with 3; build with the client half of #431 |

### 1. Tools that have answered their question leave

**For the owner.** We built many instruments to answer one question each. The answers are written down, and the instruments still have to be mended with every change. Git keeps them if a question comes back.

**For the builder.** A measuring test stays only while a tracked command runs it or an open issue it names needs it: `#[ignore = "run by scripts/track-scorecard"]`, `#[ignore = "#260"]`. One line in the `testing` lens says so.

| Part | Lines | Who and when |
|---|---|---|
| a. `src/ballistics/contact_classes.rs` with its test-only hooks in the shipped march (`src/ballistics.rs:2149`, `:3620`, `resolve.rs:728`). Its live test `a_ring_sample_along_a_long_face_restarts_on_its_own_line` moves beside the walk; `crew_sweep.rs` stays | 3,068 in the file (recounted), about 2,900 go (DERIVED) | free now |
| b. `mutants.yml` (no run ever), `aws/perf_read.py`, `track/fix_idler_manifold.py`, `shot/run-combat-start.py`, and `track/analyze_transmission.py` with its cases in `scripts/test_trace_timing.py` | 1,182 (recounted) | free now |
| c. The wall prototype: `src/sandbox/wall.rs`, `src/sandbox/wall/`, `scene.range_wall`, its data. The capture's `wall:` cue already fires a round or sets off a charge at a real house, on the server too | 3,171 (recounted) | after the owner's word |
| d. The bit probe: `src/bitprobe.rs`, its binary, scripts and workflow. Its two small counters move to `src/track` as test code; the 145 lines that name the feature (recounted) become `cfg(test)`, and every build command loses a flag | 1,809 (recounted) | the driving work's next gap: the hooks are in its files |
| e. The tree's Blender pipeline: `scripts/prop` but for `ron.py` (three other scripts read it), `assets/trees`, the tree lane of the hooks. The fir's two text files stay as authored data; nothing is ported | 1,938 (recounted) | the map work, once the valley has landed, with #548 |

- **Faster:** about 2 % less Rust to build and test (DERIVED). The real gain is work: 84 commits since October touched the wall prototype, 41 the probe (MEASURED).
- **Danger:** players notice nothing. The wall's crack and heat colours exist only there. The bit probe has had no run since 16 November (recounted), compares one driving tank only, and its Mac half has no workflow; the scalar-math pin and its test stay and protect what clients derive.
- **Not in this list, on purpose:** the track probes (driving work is open), `bevy_mesh_removal_lifecycle.rs` (a guard on the engine patch: switch it on), `swept_ccd_probe.rs` (#371), `run-night-battery.sh`, `verify-shader-compile.sh`.
- **First slice:** a and b, one lane. **Kills it:** an open issue names a run of the sweep in the coming weeks.
- **Owner's questions:** do you still open the wall in the sandbox? Later, apart: `PRODUCT.md` still promises replays computed again from inputs on any machine. May a replay be the recorded stream instead?

### 2. Rubble rests once

**For the owner.** When a pile comes to rest, the physics engine puts it to sleep. We then do it a second time, with code of our own that turns sleeping pieces into fixed ground and back. That was needed with the old engine. The new one solves it, and we switched its solution off.

**For the builder.** One rest state, the engine's:
```rust
// fork: upstream's own predicate again
|_, other| is_other_body_asleep(other)
// game: a reader asks Has<Sleeping>; there is no Frozen, FrozenIslands, Loads or Reach
```

- **Goes away:** `src/debris/freeze.rs` 2,087 lines, most of `headless_test/frozen_rubble.rs` 498 (both recounted), seven `stationary_*` tests; in the fork 164 lines (12 + 78 + 74, MEASURED in its patch record), 13 % of its 1,246. #449 closes by itself, two rows of #384 too.
- **Faster:** the server, by at most about 0.4 ms of a 31 ms tick (DERIVED). Its parts: 0.07 to 0.14 ms for pairs the engine would drop (one run, 16 November) and at most 0.12 ms each for freezing and thawing (17 December, both MEASURED). It may come out at zero, because nobody has measured what a sleeping piece costs beside a frozen one. It does not touch the real cost of rubble, which is awake pieces.
- **Danger:**
  - It was half decided the other way. On 16 November the engine's solution failed three small witness tests and was refused (#384). That weighed a dozen lines, not the 2,600 the refusal keeps alive. The witnesses show a contact found one step late, not a hanging piece (READ).
  - The visible fault would be a piece left hanging when its support goes.
  - It closes the way to #379's redesign, which builds on the freeze. That redesign could take out at most a quarter of the awake pieces in the one run that counted them (MEASURED), and #431 changes what lies under a tank. Say so on #379.
  - No wire or asset change. An exception to ADR-0014 goes.
- **First slice:** the engine's rule restored, the freeze not mounted, the miss cache on and off, in the three scenes of #431's step 0 with three nudged starts each, plus one new scene: a support shot away under a sleeping heap. If it holds, the same lane deletes everything.
- **Kills it:** a piece asleep over nothing; more awake pieces than today; a mean tick worse by more than the spread between runs (0.14 ms, MEASURED).
- **When:** in the hosted session #431 needs anyway, and before #431 puts pieces on its new surface, or the freeze must first learn what that surface is. `src/debris` belongs to no running work.

### 3. One drawing per moving part of a tank

**For the owner.** A Tiger is drawn as 253 separate pieces, though only about 43 things on it move (MEASURED). The engine walks over every piece every frame. Pieces that never move against each other should be one. You decided this on 30 October (#158). It waited for two other things, both long done, and the new models made it four times worse: 62 pieces then, 258 now (MEASURED).

**For the builder.** Same decision, another place: not in the tank build, as #158 says, but **once per kind when its model lands**, in `make_looks`. The reason for the build was far shapes of the merged bodies, and bodies have none any more: only wheels and shoes do (MEASURED in both certificates, recounted).
```rust
// src/kind/look.rs
KindLook {
    scene: merged,   // one mesh per (moving node, material, patterned), in the moving node's frame
    parts: landed,   // the file's own scene, whole: the X-ray and the corner view read this one
    shoes, chains, surfaces,
}
```
- `Mesh::transformed_by` and `Mesh::merge` do the work (READ, docs.rs for Bevy 0.20.1). Shipped files, exporter, certificate and ADR-0035 stay as they are.
- A year's missing parts leave the scene before the merge, so #515 is untouched. The livery's unpainted parts stay data.
- Left single: wheels and shoes, wood and rope (their grain needs a frame of its own), crew boxes, colliders, shadow stand-ins. Today's materials and shader stay.
- Hit marks hang on the moving part, with the struck part's rest pose from the simulation's data. The X-ray on a live tank hides the merged meshes and shows the parts, as the owner chose in the audit of #158, until #558 replaces it. The check of view against simulation runs on `parts`, once per kind.

- **Goes away:** few lines, GUESS 100 to 300. What goes is pieces: a Tiger 253 to about 90, a T-34-85 199 to about 70 (MEASURED twice, 85 and 93, 65 and 74, depending on what counts as moving); 30 tanks from about 6,800 to about 2,400 (DERIVED).
- **Faster:** the client's processor side at 30 tanks. In October walking the pieces cost 8.9 + 4.1 + 3.2 ms summed over all threads (DERIVED then; other work has landed since). GUESS 1 to 2 ms of real time. This morning's crowd took 14.0 ms a frame at LOW on an M4 (MEASURED, hidden window); the goal is 8.3. The graphics card may be the limit there, and then nobody sees this gain until shadows are cheaper.
- **Danger:** nothing should look different. Eleven readers of single parts are named in #158's audit. Merging must stay under the 20 ms startup line per kind, or it moves into the tank build after all.
- **First slice, a price before a build:** a throwaway client that merges hull and turret only, against today's, 30 tanks, at half render scale so that the graphics card does not hide it. Repair the frame scripts first (#520: they would refuse every run, READ).
- **Kills it:** less than 0.5 ms gained at 30 tanks.
- **When:** after #566's surface lane (A1, B1, B2, written and not yet merged), before step 3 of #523. That step packs a tank's slot, a turret bit and a rest row into every piece's tag; with merged parts nearly every rest row is the identity, and #523's own first saving ("hull and turret skip the tank's record") comes for free.

### 4. A machine gun's shot is announced like the main gun's

**For the owner.** The main gun's shot reaches you by a road that repeats what gets lost. The machine gun's start takes another road: three copies thrown, hope one arrives. Its flight already takes the safe road. So we keep a whole second system to protect the least important part.

**For the builder.** Every weapon's `FireEvent` goes on `OutcomeChannel`, one small message each, as the cannon's does today. Damage receipts and explanations keep their own private channels (ADR-0021).

- **Goes away:** `FireChannel`, `FireVisualBatch`, `FireVisualFact`, `DeliveryClass`, the visual queue with its copies, expiry, limits and counters: 400 to 450 lines (DERIVED), 8 of 15 transport tests, the saturation part of `shot_loss.rs`. Together GUESS 700 to 850. `SeenShots` goes only if a test shows the safe road never delivers twice.
- **Faster:** the network: one copy instead of up to three, to each player, from every machine gun in the battle.
- **Danger:** on a bad line a flash may come late instead of not at all. The wire changes, so server and client deploy together.
- **The decision that exists.** None of the readers met #390, ready since 17 November: automatic fire as two safe messages, "started" and "stopped", the client working out the rounds between. Its aim is "a burst can arrive late; it cannot arrive with holes". The plain form above meets that aim by deleting only, and each round's direction has to be sent anyway. Recommendation: do the plain form as #390's first step, measure the bytes, and build start and stop only if they are still too many. That changes the owner's words, so ask.
- **First slice:** the whole of it, one lane. **Kills it:** at 10 % loss with 30 tanks firing, more starts miss their moment than today, or the backlog of repeats does not settle.
- **When:** any time; no running work is in these files. Best in one wire change with the first step of #562.

### 5. The player's machine asks the world, it does not simulate it

**For the owner.** Your machine runs the server's physics engine with nothing for it to do: every body on it is held still. What it really needs are answers: where does my sight meet something, how close may the camera come to the ground.

**For the builder.** One query module; whether a machine is the authority is then decided where its parts are mounted.
```rust
/// What a view may ask of the drawn world. No physics engine behind it.
#[derive(SystemParam)]
pub(crate) struct Sightline { /* HeightGrid, #431's Fill, standing chunks, LiveArmour, the map's edge */ }
fn aim(&self, ray: Ray3d, max: f32, own: Entity) -> f32;
fn ground_ball(&self, radius: f32, ray: Ray3d, max: f32) -> f32;
```

- **Goes away:** `physics_plugins()` on the client, colliders built from the record there, the static body and track colliders of a replicated tank, the ADR-0014 exception and its row in the debt ledger, those of the 25 switches whose law then has nothing to run on. GUESS 200 to 400 lines. Splitting `SimPlugin` as such deletes nothing and is not proposed; for the switches that stay, one named condition in place of 20 spelled out.
- **Faster:** the client on frames that carry a tick, and loading. **Unknown:** the client's tick has never been measured (READ, `performance-target-research.md`).
- **Danger:** a mark that jumps at a wall's edge if the two answers differ. Four cases need an answer of their own: the invisible walls at the map's edge, the church (one plain block), rounds crossing trees and fences, the test course without a height map. The network library's physics plugin also carries poses and orders the frame; that part must be replaced and was not traced to the end.
- **First slice:** a price only, in the same night run as item 3: the online client with 30 tanks, with and without its physics step.
- **Kills it:** under 0.2 ms on frames with a tick. Then the engine stays and only the named condition is worth writing.
- **When:** #431's client half already asks that "the free camera's ground stop and the aim ray read ground plus fill through the same functions" (READ, its design). That is this module. Write it there, once, after the aiming work has landed.

## How this fits the running work

| Now, side by side | Waits |
|---|---|
| 1a and 1b (`src/ballistics`, `scripts`), 4 (`src/net`) | 1c for the owner's word; 1d for driving; 1e for the map |
| Prices of 3 and 5: one quiet night, after #520 | 3 for #566's surfaces, then before step 3 of #523 |
| 2 as an arm of #431's first hosted run (`src/debris`, fork) | 5 for aiming, then with #431's drawing step |

At most three builders, one compile at a time. Items 1a and 4 share no file.

## Rides along, no project

| What | Gain | Goes with |
|---|---|---|
| Numbers that check themselves where they are read | 800 to 1,200 lines (GUESS) | already #566 B4; each look file as a lane edits it. The physical tables keep their code |
| Three slowest whole-game drives: the one that only observes moves to the scorecard, the other two drive fewer grounds; no queue for boots that load no view | 4 to 6 min a run (DERIVED) | driving's next lane |
| `Dead`, which always equals an empty HP pool, goes; a crew swap names stations, not entities | part of 290 lines | next change to crew state (#560, #565) |
| A collider's motion from its body's pose, then one collider fewer per loose chunk | 250 to 350 lines (GUESS) | next lane in `ballistics/motion.rs` |
| No model re-export when only Rust or a tank sheet changed; the contract runs on the tracked models | 11 of 28 pushes in December (MEASURED) | next lane in `scripts/hooks` |
| A software graphics driver on CI and one shared helper: 10 ignored shader tests run | tests that guard | #558; first check that the driver works there |
| What the viewer shows is one component on the tank's root, materials follow from it | a rule, one sentence | write it into #558 |
| The church as a construction | `vfx/scatter_hit.rs` | the map, if the valley has such a block |
| One plugin for what both client roots mount; one on/off type and one slider helper in the settings | 70 to 100 and about 100 lines (DERIVED) | whoever edits them next |

## What fell, and why

- **One scene file instead of sandboxes and offline game** (two proposals): the offline game holds time still until the scene stands, which gave one identical picture in five runs against two or three (MEASURED), and looks are judged by pictures here; the server's script cannot yet time shots per tank.
- **A hash of the source instead of the pinned wire:** today 21 commits in a month break the meeting of client and server. A hash of `src` would break it at nearly all of the 482 that touched source or the engine forks; of the network files and everything serialised, 287; of only the 30 files that define a wire type, 187 (all recounted, since 27 November). That kills client-only releases against a running server.
- **All of a tick's shots in one message:** one lost fragment holds up every shot, and private receipts would share a message with public shots.
- **Belts reading rubble by samples:** three exceptions, no measured gain, and the 26 December review says to stop redesigning that contact. Look again after #431.
- **One tank material with a part table in the shader:** item 3 brings most of the gain without it.
- **The see-through tank as its own project:** #558 already orders it, browser pages first.
- **Settings as a table of rows:** about 9 of 22 rows do not fit, and a forgotten row would no longer stop the build.
- **Splitting the simulation in two by role, for its own sake:** moves lines, deletes none.
- **Crew state as one component on the root:** 250 lines saved across 27 files; its first step repeats the split that caused the swap fault of July.
- **Rewriting the tree generator in Rust:** the fir would change shape, and #548 brings the recipe for new trees anyway.
- **Recorded hashes instead of re-exporting models:** the owner decided the other way on 27 October, and the reason stands.
- **A bench with watchers for drive tests; one test that spoils every data file:** new frameworks, and the second only tests the parser again.
- **Splitting the crate:** 3.8 % of the source (DERIVED); too little to bring builds under the memory limit.

## Right as it is

- **Laws and data:** one authoritative timeline; tanks as data; the construction record that every client derives from; tank armour as closed meshes with a walk of its own, buildings as convex pieces (only 51 of the Tiger's 211 shells are convex, MEASURED).
- **Physics:** the building solve on two levels (a hall as one graph costs about 148 million multiplications a solve, DERIVED); belts as one pass outside the solver; the fork's form of small hooks with laws on our side. Contact reduction stays, but its 2,800 lines have never had a hosted run with and without.
- **Drawing:** belts, small rubble and constructions as few entities with a table; the life of effects; render layers in one place; the warm-up; terrain shadow bound per material.
- **Shape of the program:** ordering (about one constraint per system, no new phase framework needed); input; screen state; the server's composition; files beside the program digested in the handshake.
- **Data and tools:** small data files parsed at first use; provenance labels; tools depending on the game and never the reverse; the bake test that bakes again and compares; one feature set; the build queue and its log.
- **Tests:** single tests are mostly good (about 50 of 70 read hold a real law). Full drives catch what nothing else does. Do not cull one by one.

One stale number to correct in passing: a note of 10 December gives 100 and 458 chunks for house and hall; the shipped files hold 184 and 873 (MEASURED).

## What nobody read

- **Destruction depth:** 40,219 lines of construction, debris and contact, read in outline or in part. Whether the solve on parts alone would look the same is open; it needs its own reader and side-by-side clips.
- **The dev instruments inside:** `sandbox`, `track_sandbox` (its fate is question C1 of the companion note), `dev_capture`, the network harnesses, the recorders (7,359 lines, MEASURED; one recorder instead of many is a hunch without evidence), about 9,100 lines of performance scripts.
- **Laws:** transmission internals, route and wrap, `walk.rs`, `resolve.rs`, dose and potency, `crumble.rs`, `press.rs`, `bondsolve.rs`; the parry patches.
- **Client:** sound, garage, lobby screens, `view_clock`, terrain and scatter rendering, most of the screens and bars.
- **Tools:** the tank exporter's laws, `backend/`, the Blender add-on, the texture encoders.
- **Prose:** 19,000 lines of design documents and the ADR bodies.
- **Never measured, and it matters here:** the online client's tick, a sleeping piece beside a frozen one, the client at 30 tanks since October by cause.
