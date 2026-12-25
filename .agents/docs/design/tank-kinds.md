# A tank carries its kind: the design for more than one kind of tank (#267)

Status: ACCEPTED by the owner 2026-12-25, the split in section 2 in particular. Of section 5, step 2 is
built, and its narrative is in [the transmission design](track-model/transmission-design.md#steering-mechanisms).
Subject: a video game's code and data. Lines are at `9328df57d`. MEASURED = read or counted in the
source; DERIVED = worked out here.

Three designs were written independently, from three starting points (the smallest interface; the
systems that read a tank's facts; the data and the mechanisms), then compared. They agreed on the
core. This is the one design taken from them, with what each lost and why.

## The design

1. At startup the game turns every tank folder it ships into one finished, read-only **kind**.
2. Every tank carries its kind from the batch that creates it. There is no "the tank" to ask.
3. A mechanism that differs between tanks is a type whose variants list only their own numbers.
4. A tank states its kind first on the wire; what follows is checked against that kind.
5. A new tank is a new folder. A wrong fact stops the game before play, naming file, field and fix.

## 1. The kind

```rust
// src/kind.rs
#[derive(Component)] #[component(immutable)]
pub(crate) struct Kind(Arc<KindData>);          // private field; not publicly Clone
impl Kind {
    pub(crate) fn id(&self) -> &str;            // the folder name
    pub(crate) fn file(&self) -> &str;          // the name a shot record gives the vehicle
    pub(crate) fn sheet(&self) -> &TankSpec;
    pub(crate) fn body(&self) -> &Body;         // geometry, spawn table, stance
    pub(crate) fn drivetrain(&self) -> &Drivetrain;
    pub(crate) fn running_gear(&self) -> &RunningGear;  // belt geometry and support law
    pub(crate) fn spawn<B: Bundle>(&self, commands: &mut Commands, root: B) -> Entity;
    #[cfg(any(feature = "dev_ui", test))]       // users: track_sandbox, tests
    pub(crate) fn retuned(&self, edit: impl FnOnce(&mut TankSpec)) -> Result<Kind, Vec<Finding>>;
}
#[derive(Resource)]
pub(crate) struct Kinds { /* private */ }
impl Kinds {
    pub(crate) fn load(root: &Path) -> Result<Self, Vec<Finding>>;   // every folder, before any schedule
    pub(crate) fn named(&self, id: &str) -> Result<&Kind, UnknownKind>;
    pub(crate) fn sheets(&self) -> impl Iterator<Item = (&str, &TankSpec)>;  // load gates only
    pub(crate) fn digest(&self) -> u64;
}
#[derive(Component)] #[component(immutable)]
pub(crate) struct Look(Arc<KindLook>);          // client only: scene, shoe, detail levels, livery
```

- `build.rs` indexes the sheets as it already indexes rounds and guns (`build.rs:30`); the sim glb is
  read from disk as today. One private function builds a kind in one order: certificate, sheet,
  geometry, running gear, drivetrain on the measured radii, support law, spawn table, aim chain.
- `Kind` on the server holds everything the sim reads; `Look` needs loaded assets and never feeds it.
- **What stops "ask the world".** The per-kind types lose `Resource`, so `Res<..>` of one does not
  compile. `tank_id!`, `tank_file!`, `TANK_ID` and `selected_spec()` go. `Kinds` offers no first, only
  or iterator of kinds: a kind comes from a tank, from a name in data, or from the wire.
- The lineup (which kinds a Battle deals, in order) is a line in `assets/modes/battle.ron`.

## 2. Mechanisms

What varies between these two tanks is how they steer, how the turret is powered, and what is known of
their brakes. Those are types. Engine and gearbox are the same machine with other numbers, and no law
branches on them, so they are not. The running gear is a list of wheels each on its own spring in both;
which end drives is read off where the sprocket sits, not authored twice.

```rust
pub enum SteeringSpec {
    Geared { radii, reverse_radii, capacity, radius_rounding_share, neutral_hold },
    ClutchBrake { clutch_capacity, clutch_free_at },
}
pub enum BrakeRating { RatedSlope(deg), Capacity(newtons) }
enum PowerSource { Engine { share }, Electric { power_w } }    // inside a Powered servo drive

/// What steering orders of the shared hardware this interval. One assembler turns it into rows and
/// never asks which mechanism wrote it.
struct SteerOrder { path: DrivePath, brake: [f32; 2], crank: Option<f32> }
/// A tied path has no side clutch to state, a sided one no tie.
enum DrivePath { Tied { ratio, capacity_n, mean_stop_n }, Sided { capacity_n, clutch: [f32; 2] } }
/// Replicated.
pub enum SteerState { Geared { detent: Option<Detent>, neutral_hold: bool }, ClutchBrake { lever: f32 } }
/// What the HUD reads. A radius can only come out of `Geared`.
pub enum Turn { Straight, Radius { detent, metres }, Lever { side, clutch, brake } }
```

- **The solver keeps** crank and two belts, bounded rows, engine and governor, launch, gear ladder,
  park and service brake. The list of couplings goes with the refusals of its nonsense: a path is one of
  two shapes, and the assembler knows no other.
- **The Driver** asks the mechanism for the crank's load in a turn, the tied belt difference, and
  whether the tank turns at rest on engine power. For levers the crank carries the whole outer belt and
  at most what the slipping inner clutch still passes.
- **The main clutch above two side clutches**: the crank's existing impulse limit already sums both side
  rows, so its bounds tighten to the main clutch's rating. No second limit.
- **Lever law**: over travel up to `clutch_free_at` the inner clutch lets go, over the rest its brake
  comes on.

### Brakes: a hole all three designs shared

Side brakes are sized from the rated slope (`spec.rs:991`). That is right where steering has its own
gears. On a lever tank the side brake *is* the steering. DERIVED with a planar two-belt model (32 t,
grip 0.6, 3.85 m contact, outer belt on 295 kW, full lever held; not the game's solver):

| Side brake | From 50 km/h, after 2 s | From 15 km/h, after 2 s |
|---|---|---|
| 0.25 of weight (a 30 degree slope) | 7 degrees | 31 degrees |
| 0.35 of weight (a 45 degree slope) | 73 degrees, sliding sideways | 65 degrees |
| 0.50 of weight | 93 degrees, sliding sideways | 69 degrees |

So a lever tank states its brake's own capacity, and that one number is most of how it handles. It
needs a source, or an owner's taste. A held key reaches full lever in 0.25 s
(`assets/input/drive.ron`, `rise_per_second` 4), so a strong brake makes a held key at speed a
handbrake turn. First build: the key moves the lever that yaws the hull its way, nothing
cleverer. The owner judges by driving.

## 3. The wire

- `Kind` itself replicates, as its place in the roster, at the highest rule priority. Its read function
  stores the kind in Replicon's per-entity storage; `ServoAngles` and `TankTransmission` are then
  admitted against that kind. No kind yet, a wrong count, an angle past the stops, a gear off the
  ladder or the wrong steering variant are typed refusals that end the match with their cause.
- Read in `bevy_replicon-0.45.5`, not run: rules are kept in priority order (`rules.rs:984`), one
  entity's components are written and applied in that order (`replicated_archetypes.rs`, `client.rs`),
  storage is per entity and dropped with it (`client.rs:201`), an immutable component can be written
  (`receive_fns.rs:81`). A test pins the order; if it breaks, every join fails loudly.
- The handshake covers every kind's id, sheet and sim glb. Each life is a new root and states its kind.

## 4. What each design lost

- **Kind id repeated in every pose message**: bytes per pose for a fact the entity's storage holds.
- **A marker with an id beside a local kind**: two components for one fact.
- **A whole transmission per type** (`transmission: Geared(..)`): repeats engine, gearbox and brakes in
  each variant, and a third steering would copy them again.
- **`coupling` rows written by each variant**: every mechanism would then know the solver.
- **An authored `drive_end`**: a second owner of what the model shows.
- **View facts in per-kind tables beside the kind**: a second route a reader must know.
- **A kind as an entity or a Bevy asset**: `Single` or `iter().next()` asks the world again; an asset is
  an `Option` on every read.
- **A lineup in an environment variable**: the game mode owns eligible content (`PRODUCT.md`).

## 5. Landing order

1. The track ordered by position; the drive end read off the sprocket.
2. Steering, brakes and `Turn` as types. Two users on the day: the Tiger sheet and the side-clutch
   fixture.
3. The kind, with one kind in it: every reader, the wire, the look. One merge, because an earlier cut
   needs a temporary "the only kind", which is the thing being removed. 159 lines in 57 files name a
   single-tank value today (MEASURED by one designer's grep).
4. The T-34-85 folder with a crude model, the electric turret drive, the lineup, bots of both kinds.

## 6. Weakest points

- `Kind` names parts owned by `track`, `tank` and `bake`: a new per-kind part edits it.
- Step 3 is wide. It promises no behaviour change and compares one drive before and after.
- The electric turret has no battery or generator behind it: it turns with the engine out of action.
  The question of tying turrets to engine power (#273) stays open; this design only lets each tank say
  where its power comes from.
- Every T-34 number is a placeholder labelled `Unknown` until a source is read.

## 7. More types will come, and each one tests the boundaries

The owner, 2026-12-25: "this is just the beginning. the more types we add, the more we stress the
boundaries of where the modules and interfaces sit." So a type is judged by what its next variant
costs, not by whether two variants fit.

**The measure.** A new variant is its own file, its line in the enum, and its data. Every other place
that has to learn of it is a leak: the interface is in the wrong spot or too narrow. Each landing lists
the places outside the mechanism's own module that name a variant, with the reason each one stays. A
leak is fixed by moving the boundary, never by adding an arm at the reader.

**Where the next types would press** (reasoned on paper; none is built before a tank in the game uses it):

| A later tank brings | It presses on | What the design has to hold |
|---|---|---|
| Steering through a controlled differential | `SteerOrder` | A tie between the belts whose brake may slip; the order may need a capacity per tie |
| A fluid coupling or torque converter | the main clutch, common today | Engine-to-gearbox coupling becomes a type; `gearbox` must not own the launch law |
| Wheels in pairs on one spring | `RunningGear`, a list of single wheels | The suspension element becomes the unit, and wheels hang from it |
| Belt return rollers | the ordered circles of a side | A role for a circle that carries the belt and no weight |
| A gun in the hull, no turret | the aim chain | A chain of any length; no reader asks for "the turret" by position |

A lane that touches one of these places keeps the way open where that costs nothing, and reports where
it could not. It builds nothing for them.
