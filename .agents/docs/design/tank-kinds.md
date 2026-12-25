# A tank carries its kind: the design for more than one kind of tank (#267)

Status: ACCEPTED by the owner 2026-12-25, the split in section 2 in particular. Section 5 says which
steps are built. Subject: a video game's code and data. Lines are at `9328df57d`. MEASURED = read or
counted in the source; DERIVED = worked out here.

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
pub(crate) struct Kind(Arc<KindData>);          // private field; not Clone
impl Kind {
    pub(crate) fn id(&self) -> &str;            // the folder name
    pub(crate) fn file(&self) -> &str;          // the name a shot record gives the vehicle
    pub(crate) fn place(&self) -> u8;           // the wire's number for it
    pub(crate) fn sheet(&self) -> &TankSpec;
    pub(crate) fn body(&self) -> &Body;         // geometry, spawn table, stance
    pub(crate) fn drivetrain(&self) -> &Drivetrain;
    pub(crate) fn running_gear(&self) -> &RunningGear;  // belt geometry and support law
    pub(crate) fn spawn<B: Bundle>(&self, commands: &mut Commands, root: B) -> Entity;
    pub(crate) fn share(&self) -> Kind;         // for another holder: a lineup, a root
    #[cfg(any(feature = "dev_ui", test))]       // users: track_sandbox, tests
    pub(crate) fn retuned(&self, edit: impl FnOnce(&mut TankSpec)) -> Result<Kind, Vec<Finding>>;
}
#[derive(Resource)]
pub(crate) struct Kinds(Vec<Kind>);             // private field
impl Kinds {
    pub(crate) fn load(root: &Path) -> Result<Self, Vec<Finding>>;   // every folder, before any schedule
    pub(crate) fn named(&self, id: &str) -> Result<&Kind, UnknownKind>;
    pub(crate) fn of_sheet(&self, file: &str) -> Option<&Kind>;      // the vehicle a shot record names
    pub(crate) fn shot_vocabulary(&self) -> ShotVocabulary;          // the words shot records are told in
}
// src/kind/look.rs, client only
#[derive(Component)] #[component(immutable)]
pub(crate) struct Look(Arc<KindLook>);          // scene, shoe, detail levels, livery
#[derive(Component)]
pub(crate) struct ViewGlb(Handle<Gltf>);        // the file a root shows; private field
#[derive(Resource)]
pub(crate) struct Looks(Vec<Asked>);
impl Looks {
    pub(crate) fn ask(&mut self, kind: &Kind, ..);           // the one asker, before the first frame
    pub(crate) fn view(&self, kind: &Kind) -> ViewGlb;
}
// src/battle_mode.rs
#[derive(Resource)]
pub(crate) struct Lineup(Vec<Kind>);            // the kinds this app deals, in order
impl Lineup {
    pub(crate) fn named(field: &str, ids: impl IntoIterator<Item = &str>, kinds: &Kinds) -> Self;
    pub(crate) fn deal(&self, nth: usize) -> &Kind;
}
```

- `build.rs` indexes the sheets as it already indexes rounds and guns (`build.rs:30`); the sim glb is
  read from disk as today. One private function builds a kind in one order: certificate, sheet,
  geometry, running gear, drivetrain on the measured radii, support law, spawn table, aim chain.
- `Kind` on the server holds everything the sim reads; `Look` needs loaded assets and never feeds it.
- **What stops "ask the world".** The per-kind types are no resources, so `Res<..>` of one does not
  compile, and no constant or macro names a tank. `Kinds` offers no first, only or iterator of kinds: a
  kind comes from a tank, from a name in data, or from the lineup. `of_sheet` and `shot_vocabulary` both
  answer to a name in data, the one a shot's record holds, and hand out no "the" kind.
- **What stops a tank of no kind.** `TrackGripElements` and `NetTank`, which only a tank holds, check
  for the kind as they are added (`kind::admit_tank`) and panic without one. A hook, not a required
  component: a constructor that panics leaves Bevy a half-written row.
- **What stops a second asker for a view glb.** Bevy loads the whole file again for a label asked for
  before the file has landed. So `Looks::ask` alone asks, a root carries `ViewGlb`, and it takes
  its `Look` with the scene once the file has landed.
- **What stops a file read in a match.** A client asks for the views and sounds of its lineup's kinds
  before the first frame, and takes no tank of another kind.
- The lineup (which kinds a Battle deals, in order) is a line in `assets/modes/battle.ron`. Each
  sandbox's data file has a `tank` line, and its lineup deals that kind alone; `bitprobe` and the
  ballistic fuzzer take the folder as a required argument. None has a default.

## 2. Mechanisms

What varies between these two tanks is how they steer, how the turret is powered, and what is known of
their brakes. Those are types. Engine and gearbox are the same machine with other numbers, and no law
branches on them, so they are not. The running gear is a list of wheels each on its own spring in both;
which end drives is read off where the sprocket sits, not authored twice.

- **Steering**: steering gears, or a clutch and a brake a side. Each orders the shared hardware, and one
  assembler turns that order into rows without asking which mechanism wrote it. Built; the types and
  laws are in [Steering mechanisms](track-model/transmission-design.md#steering-mechanisms).
- **Brakes**: rated by a slope, or by their own force (below).
- **Turret power**: a share of the engine's, or an electric motor's own, stated inside a powered servo
  drive. Built; the law is in
  [Powered servo drive](armor-penetration-and-damage.md#7c-powered-servo-drive-257).

### Brakes: a hole all three designs shared

Sizing side brakes from the rated slope is right where steering has its own gears. On a lever tank
the side brake *is* the steering. DERIVED with a planar two-belt model (32 t,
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

- `Kind` itself replicates, as its place among the folders, at the highest rule priority. Its read function
  stores the kind in Replicon's per-entity storage; `ServoAngles` and `TankTransmission` are then
  admitted against that kind, and `NetTank` is refused without one. An entity's components land in one
  insertion, so a client holds a tank with its kind or no tank. A kind the client's lineup does not
  deal, another kind for a tank that has one, no kind yet, a wrong count, an angle past the stops, a
  gear off the ladder or the wrong steering variant are typed refusals that end the match with their
  cause.
- Read in `bevy_replicon-0.45.5`, not run: rules are kept in priority order (`rules.rs:984`; among
  equal priorities the order is not the registration's, so the kind's is strictly the highest), one
  entity's components are written and applied in that order (`replicated_archetypes.rs`, `client.rs`),
  storage is per entity and dropped with it (`client.rs:201`), an immutable component can be written
  (`receive_fns.rs:81`). A test pins the order; if it breaks, every join fails loudly.
- The handshake covers every kind's id, sheet and sim glb, and no mode data: two builds of one version
  whose `battle.ron` differ connect, and the refusal above names the cause. Each life is a new root
  and states its kind.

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

1. Built. The track ordered by position; the drive end read off the sprocket.
2. Built ([the transmission design](track-model/transmission-design.md#steering-mechanisms)).
   Steering, brakes and `Turn` as types. Two users on the day: the Tiger sheet and the side-clutch
   fixture.
3. Built. The kind: every reader, the wire, the look. One merge, because an earlier cut needs a
   temporary "the only kind", which is the thing being removed. 159 lines in 57 files named a
   single-tank value before it (MEASURED by one designer's grep).
4. The T-34-85 folder with a crude model and the electric turret drive
   ([the damage design, section 7c](armor-penetration-and-damage.md#7c-powered-servo-drive-257)) are
   built: every build reads both folders. The lineup's second line and bots of both kinds are not.

## 6. Weakest points

- `Kind` names parts owned by `track`, `tank` and `bake`: a new per-kind part edits it.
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

**What learns of a new kind.** Its folder and, for a Battle to deal it, a line in the lineup. Cargo
watches the sheets it knows, not `assets/` for a new folder, so an incremental build also needs
`build.rs` touched; the load gate says so.

**What learns of a new per-kind part**, outside the module that owns it:

| Place | Why it stays |
|---|---|
| `KindData` and `Kind::build` (`src/kind.rs`) | The one order the parts are built in; a missing one does not compile |
| `KindLook` (`src/kind/look.rs`), for a part of the look | The same, once the view glb has landed |
| A read function in `net::tank_wire` and its rule in `net::protocol`, for replicated state only some kinds can be in | The wire admits the state against the tank's kind before anything reads it |
| `ShotVocabulary`, for a name a shot record holds | A record outlives its tank and is told in names |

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
