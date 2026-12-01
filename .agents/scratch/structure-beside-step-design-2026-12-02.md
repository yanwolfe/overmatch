# The structure stage beside the physics step: paper design (2026-12-02)

Subject: the game's building-destruction model, game state only. A building is cells joined by
bonds; a structure stage decides which bonds hold; blocks and loose pieces are rigid bodies.

Written from the code and the earlier measurements; nothing was built or run. Pins: Bevy 0.20.1 and
`vendor/avian3d-0.8.0-overmatch`; engine facts were read in those sources and in the cargo
registry's `bevy_tasks-0.20.1`, `bevy_ecs-0.20.1`, `async-executor-1.14.0`, `async-task-4.7.1`.
Every number is MEASURED (by the document named) or DERIVED (inputs beside it). Measurement
sources, all in `.agents/scratch/`: `hosted-profile-32hz-2026-12-01.md` (*profile*),
`hall-fall-spike-design-2026-12-02.md` (*spike design*), `solve-reuse-counts-2026-12-01.md`
(*counts*), `sched-batch-measure-2026-12-01.md` (*batch*).

Terms. *Owner*: an entity holding a `Breakage`. *Placed*: a standing construction (no `Piece`).
*Moving*: a loose piece. *The check*: `fracture::parts::Assessment::advance`, the stiffness solve
and bond verdict that is nearly all of the structure stage. *A cause*: a change to a placed owner
that arrives during a tick from outside its own check: cells freed by contact
(`breakage::bounded::release`) or a round's deposit.

## Decision summary

**Recommendation.** Run each placed owner's check one stage ahead, as a detached job: launched
when tick N's check commits, running on the second core through the publish, the sleep and all of
tick N+1's physics step, and joined in tick N+1 at the place the check runs today. A placed
owner's check reads nothing from the physics step (section 1), so on a tick with no cause the
job's result is the inline check's result. What happens on a tick with a cause is the one choice:

- **Exact rule (candidate A1).** Drop the job's result and run the check inline as today.
  Bit-identical. Saves nothing on a tick with a cause.
- **Late-cause rule (candidate B).** Commit the job's result against live state and hand the cause
  to the next job. Same laws; the check answers a cause one tick (31.25 ms) later. Saves on every
  tick.

Decision: build the stage ahead; choose the rule by one count taken before building. I expect the
count to show contact freeing cells of the hall in most of the fall's ticks, so I expect the
late-cause rule to be the one that removes the spike, and that rule needs the owner's yes.

**Class.** A1: exact. B: same law, one edge (cause to check) one tick late, on placed
constructions only. Neither adds a number, a threshold, a limit or a rule for one building.

**Forecast for the spike tick** (DERIVED; table and inputs under B). The spike design forecasts 33
to 38 ms after force-first, the seam split and the block cache. With the check ahead:

| job's thread | spike tick, ms |
|---|---:|
| yields to the tick's own threads (recommended) | 22 to 29 |
| competes at equal weight | 26 to 32 |
| ideal packing of the tick's CPU on two cores | 20.6 to 23.8 |

Applied to the tick as measured today (48.0 to 48.1 ms, MEASURED, profile): about 33 to 37 ms.
With lane A (the factor by node blocks) as well: still 22 to 29, because once the check is off the
tick's path its length no longer sets the tick; lane A and this design do not add at the spike.
Under the exact rule a tick with a cause stays at 33 to 38 plus 0.5 to 1.5 ms of contention. Mean
tick with the hall awake: 13.7 to 13.9 ms (MEASURED, profile) becomes 11.4 to 12.1.

**Count and measure first**, in this order; none needs the design built.

1. On the local fall world (its fall ticks reproduce the hosted counts: MEASURED, counts): in each
   of the 8 fall ticks, does `release` free cells of the hall (`bounded::BoundAccount::freed` names
   its construction)? This picks the rule.
2. On the host, beside the unchanged server during the fall: a thread that spins under the
   candidate thread policy. Read the step's and the seam's wall with and without it, and the
   spinner's thread-CPU per tick. This prices contention and shows whether the idle core time the
   forecast uses (12.3 to 15.7 core-ms a tick, DERIVED) can be reached.
3. The check's share of the stage (what stays on the tick's path), and the bytes and time of one
   `Assessment` clone for the hall at the fall.

**The owner's question.** May the support check answer a plug that contact freed, or a round's
blow, one tick (31 ms) after it lands instead of in the same tick, so that the check runs beside
the next physics step? Recommendation: yes. If count 1 finds a cause in fewer than half of the
fall's ticks, the exact rule keeps the fall on the wall clock and the question lapses (DERIVED: a
tick with a cause runs 2 to 8 ms over budget, every other tick 2 to 9 ms under).

## 1. The tick as the code has it

### Order

Threads: Bevy runs an exclusive system on the thread that runs the schedule (main) and every other
system on a compute worker; the scheduling thread does not take pool tasks
(`bevy_ecs-0.20.1/src/schedule/executor/multi_threaded.rs`: `spawn_on_scope` for exclusive
systems, `scope.spawn` for the rest, `scope_with_executor(false, ..)`).

| # | stage (`path::symbol`) | thread | ECS access | reads from earlier in the tick | writes for later |
|---|---|---|---|---|---|
| 1 | `FixedUpdate`: `state::sim_plugin` chain `SimPhase::DrivingForces`, `WeaponFire`, `Recoil` | workers | forces on hulls | nothing | forces for the step |
| 2 | `FixedPostUpdate`, `BeltSet`: `breakage::bounded::bound_belts`, before `PhysicsSystems::Prepare` | worker | `Res<ContactTransfers>`, placed owners `&mut Breakage` | staged belt forces | `Pressed` belt entries, limits on the staged forces |
| 3 | `PhysicsSystems::StepSimulation`: Avian `schedule::run_physics_schedule` | main | `&mut World` | 1, 2, last tick's 6 | poses, velocities, `ContactGraph`, `ContactTransfers` |
| 3a | inside 3, `PhysicsStepSystems::Solver`, after `SolverSystems::PrepareSolverBodies`, before `PrepareContactConstraints`: `bounded::bound_contacts` (seam pricing) | main, pool scopes | `Res<ContactGraph>`, placed owners `&mut Breakage` (`Without<Piece>`), `ResMut<Bounds>`, `ResMut<Pressed>` | this step's narrow phase; each owner's `live.state`, `live.work`, `live.assessment` (`bounded::standing`, `parts::Gravity::get`) | `Bounds` (read by the solver's reaction bound), `Pressed`, the `live.gravity` cache |
| 4 | `PhysicsSystems::Writeback`, `SimPhase::ColliderPoses`, `SimPhase::ProjectileMarch`, `DamageConsequences`, `SimPhase::RecordedConsequences` (`ballistics::sim_plugin` chain) | workers | | poses | a round's deposits into `breakage::Queue` (`read_shell`) |
| 5 | `LawSet`: `bounded::release` | worker | `Res<Bounds>`, `ResMut<Pressed>`, placed owners `&mut Breakage`, velocities, `ResMut<Record>`, `ResMut<Queue>`, `Commands` | `Bounds`, `Pressed`, velocities after the step | `live.work`; where a block's bonds are spent, `cut` (bond flags, fate, record entries), prepared departures, and `RawDeposit { changed: [root] }` in the queue |
| 6 | `LawSet`: `breakage::apply_deposits`, after 5 and a command flush | worker, pool scopes | `ResMut<Queue>`, every owner `&mut Breakage`, `ResMut<Record>`, `SpatialQuery`, children, `Forces`, `Commands` | the queue; for a moving owner its body's pose and spin (`owner_motion`) | intake, then **the structure stage** (`evaluate_owner` per owner, one pool task each), then the commit in entity order: impulses on moving bodies, `Record.entries`, `PendingSplit`, rehomed colliders, new bodies |
| 7 | `LandingSet`: `debris::crumble::crumble_landings`; then `breakage::refit_systems` | workers | moving owners `&mut Breakage`; `Changed<Breakage>` | `ContactTransfers`; 6's changes | collider changes |
| 8 | `SplitSet`: `breakage::split_groups`; `SimPhase::Publish` (`net::construction::publish_record`); replication | workers | | 6, 7 | the wire |
| 9 | `net::server_runner`: one admitted tick per `app.update()`, sleep until the next is due, no sleep when behind | main | | | |

`apply_deposits` puts an owner in the tick's batch when the queue names it, when its assessment
`needs_tick()`, or (moving) when its spin changed. Where this differs from the order the question
assumed: seam pricing runs inside the physics step, and the structure stage runs after the step.

### The chain at the hall's fall

Per fall tick (MEASURED, profile, two runs): tick 47.96 and 48.14 ms at 1.12 and 1.13 CPUs busy;
seam `bound_us` 17.0 to 17.1 wall, 19.5 to 19.6 CPU; `structure_us` 15.9 to 16.1 wall, 16.2 to 16.3
CPU, so the stage is one thread; Avian's step less the seam 10.6 to 10.7; the rest 4.3 to 4.4. One
thread works in 86 to 88 % of instants, both in 10.4 %. No round is fired in this drive
(`scripts/aws/drive/house-and-hall.json`).

The chain is: step N (reads stage N-1's bodies and state) → `release` N (reads the solve) → stage
N (reads the cut) → step N+1.

### Which edges are data and which are schedule order

| edge | what it carries | kind |
|---|---|---|
| e1: stage N-1 → step N | departed bodies and their colliders; `live.state` and `live.assessment` for the seam | data, across the tick |
| e2: step N → `release` N | `Bounds`, `Pressed`, velocities | data |
| e3: `release` N → stage N | the cut: bond flags and fates, announced through the queue | data **only on a tick where a block's bonds are spent on that owner** |
| e3r: march N → stage N | a round's deposit on that owner | data only when a round lands on it |
| e4: stage N-1 → stage N | the owner's own `Live` | data, across the tick |
| e5: stage N → refit, publish N | departures, record entries | data |
| step N → placed owner's stage N | nothing | **schedule order only** |
| step N → moving owner's stage N | the body's spin and pose; the stage writes impulses to the body | data |

The placed owner's row rests on three code facts: `breakage::owner_motion` gives a placed owner
`ReleasedMotion::at_rest`; the module doc of `construction/breakage.rs` states the invariant ("No
contact loads a placed construction's structure check"); and `run_laws` takes only the owner's
`Live`, the tick's loads and holes, spin and step. Between two of its checks a placed owner's
`Live` has three writers: `release` (`live.work` always, which the check does not read; state only
inside `cut`, which queues the owner), `bounded::standing` (`live.gravity`, a cache the check does
not read), and `apply_deposits` itself. (DERIVED from reading the writers; the design asserts it,
below.)

### What the chain allows

On a tick where e3 is live, step N → cut → check N → step N+1 is a serial path through data. No
exact arrangement runs that tick's check beside either step; only the rest (4.3 to 4.4 ms) can
overlap it. The exact floor on such a tick is therefore seam + step + check, 29 to 33 ms after the
three changes, plus the part of the rest on the path (DERIVED from the spike design's rows). Two
things lower it: a shorter stage (the spike design's lanes), or one edge delivered a tick late.
On a tick where e3 and e3r are absent, check N depends only on e4 and can run beside step N
exactly.

## 2. Engine facts that bind every candidate

- **The step cannot be overlapped by the scheduler.** `run_physics_schedule` is an exclusive
  system; `PhysicsSchedule` and `SubstepSchedule` run on `SingleThreadedExecutor`
  (`vendor/avian3d-0.8.0-overmatch/src/schedule/mod.rs`). Work beside it must be a `'static` task
  on data it owns.
- **The step does not hold the pool's workers.** Its parallel loops are short scopes on
  `ComputeTaskPool` (`utils::par_for_each`, called from the narrow phase, the solver's colours and
  the integrator). Main blocks in each scope; workers sleep between scopes.
- **A scope's caller runs pool tasks.** `TaskPool::scope` calls `scope_with_executor_inner(true,
  ..)`: the calling thread ticks the pool's global executor until its own tasks are done, and "can
  run tasks unrelated to the scope" (`bevy_tasks-0.20.1/src/task_pool.rs`). So a job detached on
  `ComputeTaskPool` can be picked up by main inside a physics scope and run to its end there: the
  result is right and the overlap is lost. Main ticks only the pools' thread-local executors
  otherwise (`usages.rs::tick_global_task_pools_on_main_thread`), so a job on
  `AsyncComputeTaskPool` runs only on that pool's thread.
- **The vendored engine already does this.** `collider_tree/optimization.rs::optimize_trees`
  detaches one task beside the narrow phase and solver; `finish_optimize_trees` claims the jobs
  the task has not reached, runs them itself, and `block_on`s the rest. The game does not override
  `ColliderTreeOptimization` (no match in `src`).
- **Tasks.** `TaskPool::spawn` returns a `Task<T>`; `block_on(task)` joins; a task's panic is
  rethrown at the join (`async-executor` builds tasks with `propagate_panic(true)`), so a broken
  invariant in a job still stops the server; a dropped `Task` is cancelled, and a poll already
  running completes.
- **Pools and policy on the host.** Compute workers equal the cores (2) and enter `SCHED_BATCH`;
  async compute and IO have one thread each at the default policy and are idle in the profile
  (`net::server_host::task_pool_options`, MEASURED idle: profile). Batch cut main's preemptions
  from 43.5 to 1.2 a tick (MEASURED, batch), because a waking batch thread does not preempt a
  running one (the kernel rule that document cites).
- **The recorder.** Leaf brackets are timed on the process CPU clock and `cost::phases::Phases`
  requires them inside their phase. A background job's CPU would be charged to whatever phase is
  open on main. The job must time itself (wall and thread CPU) and return the figures with its
  result.

## 3. Candidates

### A1. The check one stage ahead, exact rule

**Mechanism** (shared with B).

- *Launch*, at the tail of `apply_deposits`, per placed owner of the tick's batch, when
  `Signature::of(structure, state)` differs from the assessment's, or `needs_tick()` holds, or
  (B only) loads are waiting. The snapshot is `Arc` clones of `live.structure` and
  `live.assessment` and a clone of `live.state`. The pending `Task` lives in a server-only
  resource keyed by entity; nothing is attached to a replicated entity after spawn (ADR-0014).
  The world reset clears the resource.
- *Job*: `Arc::make_mut` on the assessment (a deep copy, paid on the job's thread, needed because
  the seam reads the committed assessment during the step), then `advance`. It returns the
  assessment, the state's `cracked` and `separated` flags, the failures, the column count, its
  factor counts and its own timings. `advance` and `holes` take the pool for their inner parallel
  calls as a parameter, so the job's parts run on the job's thread and never inside a physics
  scope. Those calls map independent parts and commit in part order, so the pool does not change
  a bit (DERIVED from the three call sites in `parts.rs`); at the spike the stage is 1.01 CPUs
  (MEASURED, profile), so nothing is lost there.
- *Join*, inside the existing per-owner `par_iter_many_unique_mut` of `apply_deposits` (on a
  compute worker; main is waiting on that system either way): `block_on` the task, or claim and
  run a job no thread has started, as Avian's `finish_optimize_trees` does. The join never skips
  a job: the result is a function of the
  snapshot alone, so no outcome depends on when the job finished.
- *Commit, exact rule*: an owner the queue names this tick drops the result and calls `run_laws`
  as today. Any other owner asserts that the live signature and HP pool equal the snapshot's (a
  missed writer panics, ADR-0011), installs the assessment and flags, and runs the unchanged tail
  of `run_laws` (groups, fates, swaps, events, `departure_loads`) and `evaluate_owner`'s
  departures.
- Moving owners keep `run_laws` in one call. An owner with no pending result runs inline.
- *Thread*: the async-compute pool's one thread, entered under Linux `SCHED_IDLE` by the same
  `on_thread_spawn` hook that puts compute workers under batch. The arm to compare on the host is
  `ComputeTaskPool::spawn`, Avian's own way; the lane keeps one.

**Class.** Exact.

**Saving.** On a tick with no cause, the figures under B. On a tick with a cause, none: the tick
is today's plus the contention the unused job caused during the step, 0.5 to 1.5 ms (DERIVED, an
assumed 3 to 7 % of the tick's 18 to 24 ms outside the stage; count 2 measures it). The spike
therefore depends on count 1.

**Perceptible.** Nothing. **Proof.** Once, in the lane's report: over the house-and-hall drive,
run the job and the inline check on the same snapshot at every launch and compare outputs bit for
bit; then delete the comparison. The record of the drive must equal `main`'s entry for entry if
two runs of one build already agree. One test: a cause between launch and join leaves the result
unused (a mutant that uses it changes the record).

**Size.** 350 to 550 changed lines in 6 to 8 files (DERIVED by enumeration:
`construction/breakage.rs`, `construction/fracture/parts.rs`, `cost/stages.rs`, `cost/phases.rs`,
`net/server_host.rs`, the world reset, `construction/breakage/tests.rs`).

**Risks.** The spike is not removed if causes are frequent. Two arrangements of one check (ahead
for placed, inline for moving and for a tick with a cause). The assessment clone each tick
(count 3).

### B. The check one stage ahead, late-cause rule

**Mechanism.** A1's launch, job and join, with one commit path whether or not a cause intervened:

1. `fracture::strike` and the holes on live state: a round's marks land on its own tick.
2. OR the job's `cracked` and `separated` into the live flags. Bonds do not heal, so the union is
   a legal state.
3. Events only for flags this commit newly sets (replicas apply a repeated `Crack` or `Separate`
   idempotently: `breakage::Shape::apply`).
4. Departing groups are `fracture::loose_groups(structure, live state)`, never the job's
   `support`, which may name cells the cut already took. An assert requires every departing cell
   to be standing.
5. `departure_loads` and the departures as today; install the job's assessment.
6. Launch the next job with this tick's loads. The launch predicate reads the signature from live
   state, so a cut can never go unanswered because something forgot it.

With no cause this is today's result: the same flags on the same base, and `loose_groups` is the
function `advance` itself calls. A placed owner with no pending result has nothing to commit from
a job and never runs inline: its first answer comes at the next tick, like any other.

**A structure that changed between read and commit** is therefore not detected and repaired; the
commit never trusts the snapshot's view of who stands. The stale assessment is a case the code
already names: `advance` rebuilds on a signature mismatch, and `parts::Gravity`'s doc states that
"the state can run one stage ahead" of the field.

**What is late.** The check's answer (overload cracks, and the groups they free) to a cause: cells
freed by contact, a round's blow. A fall begun by a cause starts one tick later and then keeps
today's pace of one stage a tick; nothing accumulates.

**What is not late.** The freed plug's own departure and whatever it alone held up (`cut`); a
round's wear, dust, holes and cracks; every moving owner's check; crumbling; each later stage of a
cascade relative to the one before it.

**What can go wrong beyond lateness.**

- A verdict on a state one cut old: a bond the cut would have relieved can crack, and a bond the
  cut overloads waits a tick. Both are the law applied to a state the structure held a tick
  earlier; it is the order of `release` and the check within a tick, swapped.
- For the one step after a cause, the seam's preload reads a field that still carries the freed
  cells' weight on the interfaces below (`Gravity`'s stated convention). Today the same-tick check
  refreshes it first.
- The delay falls on placed constructions only. The reason is where the input comes from (a moving
  owner's check reads this step's spin), but it coincides with a body kind. State it to the owner.
- The one-stage-per-tick pace is itself a `StandIn` (`advance`'s doc); this moves one edge by one
  unit of that stand-in. If the owner reads it as a grace period for the bonds beside a freed
  plug, A1 is the fallback.

**Saving, spike tick, ms** (DERIVED):

| | today's order | job yields | job at equal weight |
|---|---:|---:|---:|
| seam, wall | 6 to 9.5 | same | 7.7 to 11.5 |
| Avian's step | 10.6 to 10.7 | same | 13.4 to 14.3 |
| structure on the tick's path | 12.2 to 13.2 | 0.5 to 2.0 | 0.5 to 2.0 |
| the rest | 4.3 to 4.4 | same | same |
| snapshot, join, merge | | 0.1 to 0.3 | 0.1 to 0.3 |
| shared cache and memory | | 0.5 to 1.5 | in the rows above |
| wait at the join | | 0 to 1 | 0 |
| **tick** | **33 to 38** | **22 to 29** | **26 to 32** |

Inputs. Column 1: the spike design's forecast. Path remainder 0.5 to 2.0: the stage outside
`refactor` is 1.3 to 2.5 ms (MEASURED, profile samples, via the spike design), of which settle and
`holes` move with the job and the departures stay; split unknown (count 3). Idle core time with
the stage gone: seam 1.0 to 3.4 core-ms (CPU 11.0 to 15.6 over its wall), step 7.0 to 7.9 (CPU
13.5 to 14.2 over 10.6 to 10.7, from the tick's 53.7 to 54.4 CPU ms less the two leaves and the
rest at one thread), rest 4.3 to 4.4: 12.3 to 15.7 in all, against the job's 10.5 to 13.4
(the stage's 12.3 to 13.4 CPU less the remainder, plus a clone assumed at 0.2 to 0.5). Where it
does not fit, the join waits. Equal weight: a waking batch worker cannot displace the job's
thread, so Avian's short scopes are served by main alone (its second-core work, 2.8 to 3.6 ms,
turns serial) and the seam's three threads get 1.5 cores of 2 (+1.7 to 2.0). This column saves 5
to 7 ms, close to the earlier "3 to 6". Snapshot: the hall has 1,007 chunks and 1,513 joints between elements
(MEASURED counts, spike design), so its `State` is tens of kilobytes and tens of microseconds to
copy.

**Mean tick** (DERIVED). Hall awake: 13.7 to 13.9 less the structure solve's 2.33 to 2.37 wall
(both MEASURED, profile) plus 0.1 to 0.5 kept and added: 11.4 to 12.1. Junction rubble, 25.6 to
26.2 ms with 1.59 to 1.66 of structure (MEASURED, profile): at most the placed owners' share of
that, which is not counted. A tick with no ticking owner launches nothing.

**Perceptible.** Today the world falls 166 to 183 ms behind the wall clock at the fall (MEASURED,
reprice, via the spike design); under this forecast no fall tick is over budget. The 31 ms itself
is one tick. To show it: a labelled side-by-side clip of the fall with the tick counter burned in;
from the record, the ticks between a cause's entry and the check's next entry on that owner (0
today, 1 after); and, as observations only, chunks fallen and piece count, which already move
between builds (186, 293, 304 and 315 of 1,007 chunks: MEASURED, spike design).

**Proof.** A1's bit comparison on ticks with no cause. Three tests, each naming its invariant: no
cell leaves in two bodies when a cut and a pending result free the same cells (mutant: use the
job's `support`); a cut with no further input is answered at the next commit (mutant: drop the
signature term from the launch predicate); a job claimed inline and a job detached give the same
record (mutant: skip an unfinished job). Then the host, same drive and recorder: fall-tick wall,
the job's wall and thread CPU, join wait, the share of instants with both cores working (10.4 %
today), the step's wall against 10.6 to 10.7.

**Size.** A1's, with the merge in place of the drop: 400 to 600 lines, 6 to 8 files (DERIVED).

**Risks.** The thread policy is the forecast's largest uncertainty (4 ms between the columns).
That a waking batch thread displaces a running `SCHED_IDLE` thread is recalled from the kernel's
fair-class wake-up check, not verified here; count 2 settles it. On a host limited by quota
rather than by cores (the Edgegap case in `server_host.rs`), contention becomes quota: the tick
would use 1.6 to 1.9 of 2.0 CPUs (DERIVED: 41.1 to 47.6 CPU ms over 22 to 29). Two assessments are
alive per ticking placed owner. The parallel-work lens names "a private CPU pool or waits" and
"keep same-update completion unless the owner changes gameplay timing": the pool is Bevy's, the
wait shortens the critical path, and the timing is the owner's question.

**Against the standing bans.** No bond or contact stops answering: contacts and the seam are
untouched and every state change launches a check. No tuned number: none is added. No size or
count limit: one job per owner at any size, and the join always waits. No rule by building or
body type: see the third bullet above. No damping, decay, threshold or grace period: see the
fourth.

### Other exact candidates

| | mechanism | saving, spike | why not |
|---|---|---|---|
| A2 | launch the check right after `release` (the cut known), join before the next tick's `bound_belts` | at most the rest that follows `release`, 2 to 3 ms (DERIVED: part of 4.3 to 4.4); on on-time ticks the check hides in the sleep | the serial path of section 1 is unchanged; record entries publish a tick later unless publish waits |
| A3 | `crumble_landings` beside the placed owners' stage (split the `Breakage` query by `Piece`) | at most the crumble's wall, inside the rest; not counted | under 0.5 ms assumed; not a lane |
| E1 | the job also computes the next `Gravity` preload; exact because `Gravity::get` is keyed on revision and signature | at most 0.56 ms (DERIVED ceiling, counts) | a rider on A1 or B, about 40 lines, if the seam's serial prefix shows on the host |
| E2 | after in-step parting (proposed in `in-step-parting-design-2026-12-01.md`), a tick with a cause could launch its check when the last substep's parting is known | at most the step's tail, not measured | depends on a design not landed |

### C. Splitting one building's stage

Ceiling at most 35 % of the elimination, 0.7 to 1 ms after lane A (DERIVED, spike design,
candidate B there). Nothing more was found: the stage's other parts are solved apart already
(`holes`, the preload), and with the check off the tick's path a split buys only a shorter wait at
the join.

### D. Other serial work beside the stage

Nothing sizeable. The rest is 4.3 to 4.4 ms in all, and its larger parts follow the stage by data
(refit of its departures, publish). What remains serial on the tick's path after B is inside the
step: the seam's prefix and gather (3.1 to 4.7 CPU ms, DERIVED, spike design) and Avian's own
serial share (7.0 to 7.9 ms of its wall, DERIVED above). Moving those means changing the engine's
schedule.

### E. Rejected

- **Next tick's narrow phase during this tick's stage.** Exact only with a second pass over every
  pair touching a changed collider; splits Avian's step across the tick, a divergence against the
  engine's direction. Ceiling 5.0 to 5.7 CPU ms (DERIVED: 9.4 to 10.5 % of samples, profile).
- **Moving owners ahead too.** Their check would read last tick's spin: late for every piece, for
  at most their share of 1.59 to 1.66 ms.
- **Delay the other edge (stage → step).** Cells the state has released would stand as colliders
  for one more step: contacts answered by matter that has left.
- **Commit whenever the job happens to finish.** The outcome would depend on the wall clock.

## 4. What could not be determined

1. How many fall ticks carry a cause on the hall (count 1). It decides the rule.
2. How the host's scheduler treats a fourth runnable thread under each policy (count 2). Kernel
   behaviour here is from memory.
3. The check's share of `evaluate_owner`, and the size of the hall's `Assessment` (count 3). If
   the clone is large, the escape is E1 plus moving the assessment into the job; not designed.
4. The placed owners' share of `structure_us` in the junction rubble.
5. The host's price of the three changes the forecast starts from (the spike design's own first
   unknown).
6. Whether one build's drive repeats bit for bit; it decides which form A1's proof takes.
7. Whether anything on the server uses `AsyncComputeTaskPool` at run time. The game does not (no
   match in `src`); engine and network crates were not searched.

## 5. Earlier claims checked and found wrong, incomplete or stale

- **Spike design, owner's list item 1: "Saves 3 to 6 ms (ideal ... 7 to 12)".** Close to what a
  job thread at equal weight gives (5 to 7). With a yielding thread the same derivation gives 8
  to 11 (33 to 38 against 22 to 29), pending count 2.
- **Same item: "every crack and departure 31 ms later, uniformly".** Too broad. Late are only the
  check's answers to a cause, on placed constructions; B lists what stays on time. And a tick with
  no cause can run ahead exactly (A1), which the item and the amendment ("a uniform one-tick
  delay") do not consider.
- **Profile: "The tick would then be about 33 ms ... (DERIVED, a ceiling)".** It spreads the seam
  and the structure stage over two cores and leaves the idle core time under Avian's step and the
  rest uncounted. Packing all of that tick's CPU gives 26.9 to 27.2 ms (DERIVED: 53.7 to 54.4 CPU
  ms over two).
- **`net/server_host.rs` module doc: "the scheduling thread does not steal compute tasks".** True
  of the schedule executor; incomplete. Inside any `TaskPool::scope` the caller runs pool tasks,
  and in the physics step that caller is main.
- **`.agents/lenses/parallel-work.md`, Sources.** Cites `bevy_ecs-0.19.1` and
  `vendor/avian3d-0.7.0-child-pose`; the pins are 0.20.1 and `vendor/avian3d-0.8.0-overmatch`,
  and the 0.7.0 directory is gone. Its line citations are unchecked against the pins.
- **`construction/breakage.rs` module doc: "respecting [`owner_batches`]".** No such symbol; that
  line is its only match in `src`.
- **Profile: the seam "splits by body" (`in_shares`).** Superseded: the seam split's `claimed`
  units replaced it.

---

# After the second mind's review (decided; these override the text above)

Verdict: measure first, then build B (the late-cause rule) with the changes below. Paths are under
`src/construction/`.

**The central claim holds, with one gap.** A placed owner's `Assessment::advance` reads
`Live::structure`, `state`, `assessment`, loads, a zero spin (`breakage.rs::owner_motion`) and the
step. Between launch and join its `Live` has four writers: `bounded::standing` (`gravity`) and
`bounded::settle` (`work`), which `advance` never reads; `bounded::cut`, always queued
(`RawDeposit::changed`); and deposits, always in `taken`. `crumble_landings` writes pieces only.
The gap: A1's launch predicate is not main's. `run_laws` marks `support` fallen after `refactor`
took the signature, so after a zero-blow deposit frees a group the signature term launches a check
main never runs. Launch on `needs_tick()` alone.

**The block cache** (landed after this design was written). `Arc::make_mut` empties both caches,
but `keep` refills them within a tick, so only each tick's first factorization would go cold: 1 of
3.5 at the fall, 1.1 to 1.2 ms (DERIVED, counts). Move both caches into the job's copy and back at
the join: the seam reads neither (`Gravity` has its own) and hits are keyed by bits, so it stays
exact. Under B the job can own the assessment uncopied behind a committed view.

**Forecast (DERIVED).** Path 22.0 to 28.4 ms plus a join wait of max(0, J − η·I − sleep), with J
10.5 to 13.4 ms warm, I 12.6 to 15.2 core-ms idle (recomputed), and η unmeasured. 22 to 29 ms
holds only warm, with η above 0.75 and a job thread that yields within microseconds. The host
kernel has `CONFIG_PREEMPT_LAZY` (MEASURED, batch): a wake-up displaces a user-space thread only
at the next 1 ms tick (recalled, unverified), so expect 26 to 32 ms, and up to 33 cold. Only the
cache was double counted. If the thread does not yield: A2 with lane A, exact, 24 to 33 ms.
No reorder of the schedule overlaps the exclusive step.

**A builder's brief must carry.**
- `TaskPool::scope` runs the pool's executor on its caller (`bevy_tasks` 0.20.1,
  `task_pool.rs`): the job never touches `ComputeTaskPool` (`Assessment::holes` does today).
- `block_on` parks without ticking: add a claim flag (as `OptimizationJob::try_run` does).
- A1 on a cause tick: join, take the caches, then run inline (a dropped task hides its panic).
- B: drop failures already set live before `departure_loads`; name the outcome for a blow on a
  cell a cut frees first.
- Record queue-named owners explicitly; assert every pending result is joined each stage.

**Count and measure first.** Count 1 beside each tick's `structure_us`, on both drives; the
clone's bytes and time; on the host, a user-space spinner under each thread policy, taken with the
re-price of the three changes.

**The owner's question, reworded** (outcomes change too, not only timing): may a standing building
decide what else breaks one tick (31 ms) after rubble or a round hits it? The hit's own marks land
at once, and which pieces fall may differ.
