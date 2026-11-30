# The three round tests that fail at 32 Hz: diagnosis (2026-12-01)

Subject: the game's damage model, game state only. A round is a line marched through plates; it
passes on, skids off or stops in one. Base: `lane/agent-aa6ffe1bab82f9db3` at `f0fcd6da` (32 Hz × 6).
Every number is MEASURED (a probe run in this lane, at 32 Hz × 6 and at 64 Hz × 6 by a temporary
edit of `sim_tick::SIM_STEP`, reverted) or DERIVED (inputs stated). Probes and mutant switches were
temporary and are not in the tree.

| Test | Class | Cause | Done |
|---|---|---|---|
| `recording_tests::a_moving_face_decides_a_skid_in_its_own_frame` | (c) fault in the law | a strike's push took its lever against the body's pose at the step's end | fixed exactly, with a new test |
| `recording_tests::relative_rest_still_discovers_a_separate_plate_in_the_same_tick` | (b) fixture | exact rest held only by f32 cancellation at the old step | restated in the carrier's rest frame; design question left in backlog sim-step-33 |
| `contact_classes::a_volley_along_a_long_face_flies_out` | (b) fixture | a 24-round replay through tick-dependent flight into a 0.37 mm target | replaced by the frozen contact it was recorded to reach |

## 4. The skid along a moving face

**Invariant.** A strike is decided on the struck face: verdict, speed kept and way out depend on the
relative velocity alone. A player's shot at a driving tank relies on it.

**Cause.** The skid itself is frame-invariant at 32 Hz: the bounce mark's striking speed, shock and
way out match the resting face (MEASURED). What differs is the push on the struck body. Playback
handed Avian the strike's world point as it stood at the strike's moment
(`src/ballistics/resolve/playback.rs:634` and `:693`, before this lane through
`resolve.rs::apply_bounce`), and Avian takes the lever from the body's centre of mass after the step
(`vendor/avian3d-0.8.0-overmatch/src/dynamics/rigid_body/forces/query_data.rs:433`). The march walks
the completed step (`src/ballistics.rs`, "walks the completed physics interval"), so by then the
body has moved on and the lever is short by its travel from the strike to the step's end.

DERIVED: lever error = body velocity × (tick − strike time). The fixture's axis reaches its turn
5.826 m into its approach at 773 m/s, 7.537 ms into the tick; the face moves 20 m/s along itself.

| | lever error, DERIVED | lever x, MEASURED | spin about Y, DERIVED `error × J / I` | spin, MEASURED |
|---|---|---|---|---|
| 32 Hz | 20 × (31.25 − 7.537) ms = 0.4743 m | −0.474261 m (0 at rest) | 0.4743 × 2040.68 N s / 1e5 kg m² = 9.678e-3 rad/s | −9.678172e-3 |
| 64 Hz | 20 × (15.625 − 7.537) ms = 0.1618 m | −0.16176 m | 3.301e-3 rad/s | −3.301014e-3 |

The spin lifts the face's far end. At 32 Hz the round, skimming the face, is 19.64 m from the
centre 2.8 ms after the spin starts; the face closes on it there at 9.678e-3 × 19.64 − 0.0408
(the push's recoil) = 0.149 m/s (DERIVED), and the second bounce mark reads a closing speed of
0.1493 m/s (MEASURED, `incoming.z × speed_in`). The round grazes (zero shock), then crosses the
face's edge: a disc-mean chord of 27.5 mm over the last 0.36 m, 766.66 → 654.18 m/s in the world,
746.7 → 633.8 m/s in the face's frame (MEASURED). The 15 % is that crossing, and the crossing is
lawful for a face tilting into the round; the tilt is the fault.

**At 64 Hz** the same error exists at about a third the size (the two rows above) and the test's
bounce count hid it: no second contact in 8 ticks (MEASURED); the face's far end closes at no more
than 3.301e-3 × 20 − 0.0408 = 0.025 m/s (DERIVED). The error is linear in the tick: body speed ×
(tick − strike time), on average half a tick of travel.

**In play.** A hull at 11 m/s takes a hit's spin with a lever up to 0.34 m short along its motion at
32 Hz (0.17 m at 64 Hz) (DERIVED). The player would see a driving hull turn slightly differently
under a hit than a parked one, every hit on a moving tank; not the fixture's lost speed, which needs
a 20 m lever and a round skimming 40 m of plate.

**Fix (built).** `ProjectileMarchWorld::struck_place` (`src/ballistics.rs:2227`) carries the struck
point with the body from its pose at the effect's moment to its pose after the step, through the
body's captured interval; the march passes it to both pushes (`src/ballistics.rs:3122`). It is exact
for the motion the walk itself poses bodies by (lerp and slerp between the step's ends), rotation
included, and leaves an unmoved body's point bit for bit. No tuned number. After it, at 32 Hz the
moving face's lever reads −1.9e-6 m (MEASURED) and the skid test passes at 32 and at 64 Hz.

**New test.** `recording_tests::a_moving_body_takes_a_strikes_push_where_it_was_struck`
(`recording_tests.rs:4015`): the struck body's kick and spin under the same strike, moving or at
rest, agree to a lever of 0.1 mm. With the carry removed it fails (MEASURED at 32 Hz), as does the
skid test. `a_moving_face_decides_a_skid_in_its_own_frame` is unchanged.

**Remains.** At 32 Hz the second contact came when the face had risen 0.42 mm under a round the
skid leaves 1 mm clear (MEASURED mark positions). Which band reads that as touch was not traced; it
is likely the reopening band of #260's ignored `a_tick_boundary_does_not_turn_a_skid_into_entry`.

## 5. Relative rest

**Invariant.** A round at rest relative to the material holding it has no frame to decide a
crossing in; it is held for the tick, and another body can still meet it in the remaining seconds
(`src/ballistics.rs:3311` to `:3348`).

**Cause.** The branch tests exact f32 equality between the round's velocity and the carrier's
sampled motion, `(to − from) / dt` of the body's captured poses (`src/ballistics/motion.rs:400`).
The fixture's round shares its carrier's 640 m/s exactly, but the carrier's position is integrated
in six substeps and rounded at each. DERIVED: one ulp of position over a tick, 2^-18 m at 32 to 64 m
or 2^-19 m at 16 to 32 m, times 32 /s, is 1.22e-4 or 6.1e-5 m/s. The walk reads that as a crossing
of the carrier's steel at no speed, and the round lodges in the carrier.

MEASURED, the original fixture at carrier speeds that reach the plate in one tick:

| carrier m/s | 64 Hz | 32 Hz |
|---|---|---|
| 640 | exact, plate met | 1.22e-4 m/s, lodged |
| 600, 512, 500, 320 | exact, plate met | 6.1e-5 m/s, lodged |
| 256 | not reached in a tick | exact, plate met |

Exactness is rounding luck, not a property of either step; the sampling error is one ulp over the
tick, so it is larger per ulp at 64 Hz, where these speeds happened to round clean.

**Class (b), and a design question.** No fault a player can meet was found: a round with no
relative speed inside steel lodges, which is what near-rest does, and exact rest against a moving
carrier is not reachable in play except by coincidence. The test's claim (rest does not hide another
body's plate) is real for the branch as built, so it is restated where rest is exact by
construction: the round's step integrates exactly zero velocity, the carrier stands still, and the
separate plate comes to the round at a speed that closes its gap in a quarter of the owner's tick.
It passes at both steps; with the branch ending the tick instead of rediscovering it fails
(MEASURED). The discontinuity stays in backlog sim-step-33, rewritten: exact rest is held and meets
others, near-rest lodges. The proposed law is the near-rest limit (exact rest in resisting material
lodges; zero-resistance material passes on in both), which would retire the branch's rediscovery
and this test; #247 built that rediscovery on purpose, so it is the owner's call and is not patched.

## 6. The volley along a long face

**Invariant.** A corridor's membership is the parity of crossings behind its start on its own line
(`src/ballistics/resolve.rs:731`, `next_starts`); the witness is a ring sample that has run 4.06 m
inside one plate at 9e-5 rad to its face.

**Cause.** The fixture was two 12-round volleys flown 60 m at a hull that takes their impulses,
needing the last perforation to land in a sliver 9e-5 rad × 4.06 m = 0.37 mm wide. The flight's path
error is first order in the tick: over 0.078 s of flight, ½ g t Δdt = 6.0 mm between 64 and 32 Hz
(DERIVED). The replay reaches no disagreement at 32 Hz with or without the push fix, and still
reaches it at 64 Hz with the fix (MEASURED). It is a lost fixture, class (b); nothing was observed
to go wrong.

**Done.** A trace at 64 Hz read the hull's pose and the flight at the decision that disagrees. The
new fixture `a_ring_sample_along_a_long_face_restarts_on_its_own_line`
(`contact_classes.rs:3155`) stands the shipped hull at that pose and drives that flight through the
gate's own chain (`fuzz::drive_from`, split out of `fuzz::drive`), in one frozen scene with no step
taken. It reproduces the recorded next start bit for bit, (−0.0024669904, 1.8871679e-5,
−0.0026251818) from the anchor, at 64 and at 32 Hz (MEASURED). The replay and its data are deleted.

**Mutant.** With next starts looked up on the walked rays, the sample is read as out of the plate
its own line is still in and one crossing is decided where two are (MEASURED); the test asserts the
second. The panic the replay guarded against (`UnexpectedExit`) needs a later scene to find the
plate's far face; a frozen scene does not reach it, so the new test witnesses the membership, not
the panic.

**Remains.** The fixture is a pose of the shipped hull, as its predecessor was: a change to that
hull's armour can lose the sliver, and the test then fails on "must reach".

## Also closed

Backlog sim-step-01 and sim-step-02 are deleted (above). sim-step-25's part in
`recording_tests.rs` is closed: `an_approaching_face_is_met_before_the_next_start` asserted a setup
identity true by construction; the assertion is replaced by the comment stating the fixture.

## Proof

At 32 Hz × 6: `cargo fmt --all --check`; CI clippy; `serial-cargo check --no-default-features --bin
overmatch-server`; `serial-cargo test --lib --features dev_ui,bitprobe -- ballistics damage shooting
construction trees headless_test::drive_load`: 964 passed, 2 failed, 16 ignored. The two failures
are the step lane's items 1 and 2 (`a_body_pushed_out_held_or_resting_does_no_work`, 0.026 J;
`sensed_resistance_and_landing_gaps_on_the_course`), untouched here. No type in `WIRE_TYPE_DEFS`
changed. The full suite was not run.
