# A second tank: what the game assumes, what a tank costs, which one, and the first step

Research only; no code was changed or run. The subject is a video game: its state, data and assets,
and its damage model where crew are HP pools at stations. Lines are at `a160fadd9`. **MEASURED** =
counted or read here. **DERIVED** = worked out here from code or measurements. **EXCERPT** = seen only
in a web search result, not on the page itself.

## Short answer

- Swapping the whole game to another vehicle is one literal (`src/assets.rs:158`). **Two kinds in one
  match is impossible today**: the drivetrain, the belt, the shoe, the certificate and the spawn
  template are each one resource for the match, and nothing on the wire says what a tank is.
- Most of what is *per tank* is already generic. What is missing is the word "which".
- Pick: **T-34-85**. First step: two kinds in one match, the second a crude but correctly
  proportioned T-34-85, driven by bots against the Tiger.
- Scope: `PRODUCT.md` puts more tanks after early access (#196), and #267 carries the owner's
  2026-11-03 ruling "a later task, after early access". Doing this now reverses that ruling.

## 1. What the game assumes about one tank type

Tracked in #267 (open). It counted `TankBlueprint` in 27 files; it is 30 now (MEASURED). Also touched:
#273 (turret rotation tied to engine power), #231, #185, #153, #177 (all open).

### Would refuse to start, or drop the player

| What | Where | What happens with a second kind |
|---|---|---|
| Servo poses on the wire | `src/net/servo_wire.rs:12-62` | One slot count and one set of stops per match. A pose of another count, or outside the Tiger's stops, drops the **client** from the match. The same count inside the stops passes unseen. |
| View against blueprint | `src/bake.rs:1703` | Every tank scene is compared with the one blueprint: panics on a node the Tiger lacks. |
| **Drive sprocket at the rear** | `src/track/route.rs:41`, `src/track/rig_geom.rs:67` | See below. Refused, with a message that names neither the file nor the cause. |
| Fixed node names | `Hull`, `Center_Of_Mass`, `Link`, `Link_Box`, `Pin_Start`, `Pin_End` | Refused by name. Fine as a contract. |
| Seats and views | `src/spec.rs:1550` and the view checks | Needs a Gunner view and a Commander view, exactly one `Primary` weapon, yaw and pitch servos, one box per seat. Fits a five-man turreted tank; a casemate vehicle is refused. |
| Client and server built for different tanks | `src/bake.rs:437` | Refused at the handshake. Right, but the digest covers only the selected tank. |

**The rear sprocket, checked.** The loop builder takes the first circle as the sprocket *and* as the
front of the track. I ported it to a short script and exchanged the Tiger's own two end wheels:

| Layout | Loop | Signed area | Existing geometry checks | Support area on flat ground, per side |
|---|---|---|---|---|
| Tiger as shipped | 12.39 m | +5.24 m² | pass | 0.687 m² |
| Sprocket at the rear, today's order | 12.53 m | **−3.71 m²** (inside out) | **pass** | **0** |
| Same wheels, ordered front to rear | 12.40 m | +5.24 m² | pass | 0.690 m² |

DERIVED from the port, not from the Rust code. So `RigGeom::validate` accepts an inside-out track; the
support calibration then stops the game with "the rest pose must intrude into its own droop envelope"
(`src/track/contact/envelope.rs:176`). The third row says the fix is small: order by position, and
carry which end drives. `architecture.md:1564` already names this debt. Readers of the
order: `route.rs:41`, `wrap.rs:627`, `rig_geom.rs:580` and `wrap_radii`, `view.rs:891`.

### Would silently use the Tiger's value

The dangerous list: each of these looks like it works.

| What | Where | Effect on a second kind |
|---|---|---|
| **Drivetrain and support law** (`TrackGear`) | built `src/track/sim.rs:618`; read `sim.rs:976`, `src/track/contact.rs:574`, `src/tank/battle.rs:557` | It drives with the Tiger's engine, gears, belt loop, wheel travel, spring rate, grip and weight. |
| **No kind on the wire** (`NetTank`) | `src/net/protocol.rs:124`, `src/net/rig.rs:33` | Every client draws a Tiger for every tank. Weapon, crew and part indices are read against the Tiger's lists. |
| Spawn template | `src/net/server.rs:956`, `:1071`, `:1341` | Players and bots all spawn from one template. Join carries no choice. |
| Belt geometry (`RigGeom`) | `src/track/view.rs:425`, `src/track_prints.rs:369` | Tiger wheel circles, pitch, track prints and ground pressure. |
| Track shoe (`LinkTemplate`) | `src/track/link_view.rs:772` | Searches every name in the world for the pins; the last found wins, for every tank. |
| Belt meshes | `src/track/belt_draw.rs:363` | Keyed by link count only: two shoes with equal counts share a mesh. |
| Level-of-detail certificate | `src/geometry_lod.rs:176`, `:230` | Loaded for one tank. The other draws full detail at every range: a cost, not a refusal. |
| Livery | `src/tank_surface.rs:90` | The Tiger's paint and camouflage on everything. |
| Driving HUD | `src/drive_hud.rs:324` | Gear and rpm from the Tiger's gearbox. |
| Shot vocabulary | `src/damage_cam/delivery.rs:61` | A one-item list; a struck second kind has no name in the record. The function already takes several. |
| Rig admission | `src/net/rig_admission.rs:15` | Checks the one blueprint; a second kind goes unchecked. |
| Shared taste | `assets/ui/camera.ron`, `assets/ui/graticule.ron`, nameplate height in `src/hud.rs`, switch distances in `scripts/lod/config.py:148` | One camera distance, one sight picture, one plate height; distances quoted in the Tiger's optic. |
| Offline scenes | `src/tank/scenario.rs:613`, `src/sandbox.rs:77` | Named and embedded Tiger. Harmless. |

### Already generic

- `TankTemplate` prepares any sheet and the spawn functions take it as an argument
  (`src/tank/template.rs:53`, `src/tank/spawn.rs:130`, `:170`).
- Guns, rounds, armour substances, visuals and sounds are named data. Cast armour already exists.
- The shot recording and the penetration camera load any vehicle by file
  (`src/damage_cam/shapes.rs:89`). Nameplate text, crew bar and range table come from the tank's
  sheet. The scoreboard never names a tank.
- The asset build, its checks and the push hook find vehicles by folder and are tested on a fixture
  vehicle that is not a Tiger (`.agents/blender/fixture_tank.py`).
- Side clutches and brakes, the T-34's steering, are already admitted, as a test fixture on the
  Tiger's running gear (`src/track/drive_fixture.rs:289`). Nobody has driven it in play.

**Tests.** Most Tiger mentions are labelled fixture data. `second_spec_drives_against_the_observed_contact_load`
(`src/track/sim.rs:3740`) *replaces* the one tank, so it says nothing of two side by side.

### What the data cannot say yet

| Missing word | Needed by |
|---|---|
| Which end drives | T-34, Churchill |
| Return rollers | Sherman, Panzer IV |
| Two wheels sharing one spring (a bogie); today one ride frequency serves all wheels, each alone | Sherman, Panzer IV |
| Steering tied to track speed rather than to the engine. Equal radii in every gear would imitate it on the move, but would grant an engine-driven turn on the spot the vehicle never had (DERIVED) | Sherman |
| Turret drive from an electric supply; `Powered` takes a share of the engine (#273) | T-34, Sherman |
| Two shoe shapes alternating in one track | T-34 |
| Stabiliser | Sherman (elevation only) |
| One person holding two roles: authorable by naming the seat twice, but nothing costs them time | T-34-76 |

## 2. What a tank is made of here

| File in `assets/tiger_1/` | Made how | Commits touching it (MEASURED) |
|---|---|---|
| `tiger_1.blend` (63 MB): 87 nodes, hull and turret plates, crew and module boxes, 8 wheels a side, one shoe with pin markers, 2 colliders, 3 shadow shapes | by hand | 22 |
| `tiger_1.tank.ron` (456 lines) | by hand | 87 |
| `tiger_1.livery.ron`, `cc.txt` (licences) | by hand | 2, 4 |
| `tiger_1.glb` (67 MB), `tiger_1.sim.glb`, `tiger_1.lod.json` | built by one command | 38, 5, 26 |

The sheet holds: weight and its distribution; turret; track (pitch planes, 97 links, sprocket, idler,
engine curve, 8 forward and 4 reverse gears, steering radii, brakes, suspension); 4 servos; armour,
module, crew and ammunition volumes; colliders; 16 wheel stations; 3 weapons; 2 views; capabilities.
Outside the folder a second tank also needs its gun file, its round files and a firing sound. The
Tiger authors no engine sound, so every tank is silent today. Textures are shared by material.

**Effort, from the log (MEASURED, by commit subject):**

- 151 commits touch the folder; 122 touch the model or the sheet.
- 44 touch the model, and **17 of those are repairs or re-exports**: scale, rotation dust, stray
  edges, a flipped texture axis, a lost shoe placement. The build now refuses most of these at the
  door, so a second tank should meet them as messages, not as rounds.
- 78 touch only the sheet, mostly because a law grew and needed a new number. A second tank starts
  after that growth.
- 9 subjects name a review round; more reviews live in scratch notes, so this is a floor.
- The sheet still labels **37 values `Unknown`** and 4 `StandIn`, against 6 `Measured` and 4
  `Derived`. The Tiger is not fully sourced either; a second tank may start as honestly rough.

A cold build of the Tiger's detail levels is "over an hour" (`scripts/tank/build.py:97`), most of it
one ornate mesh. A crude model should not pay that (DERIVED).

## 3. Which tank teaches most

All four were mass-produced with their weapon mounted, so all pass the `PRODUCT.md` inclusion rule.

| | Tiger I (in game) | **T-34-85** | M4A3(76)W HVSS | Panther G | Churchill |
|---|---|---|---|---|---|
| Weight | 57 t | 32 t [1] | 33.7 t [2] | 44.8 t [5] | not sourced here |
| Ground pressure | 107 kPa DERIVED | 83 kPa (0.85 kg/cm²) [3] | 76 kPa (11.0 psi) [2] | 87 kPa [5] | not sourced here |
| Drive end | front | **rear** [4] | front [2] | front | rear, by its layout [6] |
| Wheels per side | 8, overlapped, own springs | 5 large, own springs [4] | **3 bogies (6 axles), 5 return rollers** [2] | 8, interleaved, torsion bars [5] | 11 small, about 9 bearing [6] |
| Steering | geared, two radii per gear | **side clutches and brakes** [4] | **controlled differential, one 62 ft circle** [2] | one radius per gear [5] | triple differential [6] |
| Gearbox | 8 + 4 | 5 forward [1] | 5 + 1 [2] | 7 + 1 [5] | 4 or 5 [6] |
| Turret drive | engine | **electric or hand** [4] | **hydraulic, 15 s a turn** [2] | engine | not sourced here |
| Crew | 5 | 5; the 76 mm T-34 has **4** [1][4] | 5 [2] | 5 | 5 |
| Armour form | flat, rolled | sloped, cast turret | sloped, cast turret [2] | sloped, rolled | flat, thick |
| Stabiliser | no | no | **elevation only** [2] | no | no |
| New words the data needs | — | drive end, electric turret, two shoes | rollers, bogies, new steering, electric turret, stabiliser | none | drive end, wheels hung high |

Cells without a number are general knowledge, to be sourced before they enter a sheet.

- **Panther G teaches least.** Front drive, the same wheel idea, the same steering family: it would run
  on nearly every Tiger assumption and look like a success.
- **Sherman teaches most and has by far the best open sources**: a US Army manual in full text plus a
  data sheet with gear ratios, shoe count and traverse rate. It would load today, and look wrong until
  three running-gear ideas exist.
- **Churchill** shares the rear drive, but its data was the hardest to find.
- **T-34-85 is the pick.** It breaks the two deepest assumptions (front drive, engine-geared steering)
  for one small geometry change, needs no return rollers or bogies, and reads as a different tank at any
  range: sloped hull, five big wheels, cast turret. It drives differently too: lighter, and turning by
  braking a track, with no engine-driven turn on the spot. Its armour is ordinary data. Sources are
  good but in Russian. The Sherman is the right **third** tank.

The drivetrain was first tuned on T-34 numbers, and moving to the Tiger exposed three faults
(`HQ.md:1773`). That is the best local evidence that a second vehicle finds what review does not.

## 4. The smallest honest first step

**Two kinds in one match; the second a crude T-34-85.**

1. **Make the kind a value.** A list of tank ids replaces the one literal. Per kind: sheet, template,
   drivetrain, belt geometry, shoe, certificate, livery. `NetTank` carries the kind; every reader in
   section 1 asks the tank, not the world. This is #267, and it is nearly all of the work.
2. **Order the track by position** and carry which end drives.
3. **A crude T-34-85 through the normal build**: flat plates at true angles, five wheels, one shoe
   shape, one gun, the right weight, wheel positions, gears and side clutches. Unsourced values
   labelled `Unknown`. Turret drive as a labelled stand-in.
4. **A match of Tigers against T-34s**, the kind chosen by a server setting or the battle script.

What to look for: does each tank drive at its own speed and turn its own way, does the belt fit its own
wheels, does the client stay connected when the other kind's turret moves, does the penetration camera
name and draw the right vehicle.

**Rejected: a Tiger with a changed sheet as the second kind.** It is cheaper, but every silent fault in
section 1 would still look right, which is the thing we need to see. The rougher and more different
the second vehicle, the better the test.

**What should wait:** choosing a tank in the lobby or Garage; textures, markings and detail; the second
shoe shape; engine sound; per-tank camera and sight pictures; balance; return rollers, bogies and the
stabiliser (they arrive with a Sherman); the T-34-76's shared crew role.

## Sources

Read directly:
- [2] M4A3(76)W HVSS data sheet: https://www.theshermantank.com/wp-content/uploads/M4A3E8-76-Spec-Sheet.pdf
  (secondary; no source credited). Bogie, roller and shoe counts agree with US War Department TM 9-759, 15 September 1944,
  pars. 124 and 132: https://archive.org/details/TM9-759-TankMediumM4A39-15-1944
- [4] T-34 (76 mm) service manual, Moscow 1942, English translation:
  https://www.allworldwars.com/T-34%20Tank%20Service%20Manual.html. The chassis is the T-34-85's
  ancestor; carry-over of each value is an assumption to check. It gives no weight, ratios or speeds.

EXCERPT only, to be opened before any number enters a sheet:
- [1] Victory Museum, Moscow (opened since: 32 t, crew of five, five gears; 55 rounds, of them 36 high-explosive, 14 armour-piercing, 5 sub-calibre): https://victorymuseum.ru/external-navigation/bronetekhnika/38127/
- [3] Muzeum Gryf (0.85 kg/cm², 3 850 mm "track length"): https://muzeumgryf.pl/en/eksponaty/t-3485-en/. DERIVED
  check: 32 t over two 500 mm × 3 850 mm tracks is 82 kPa, which agrees.
- [5] Panther: https://tanks-encyclopedia.com/ww2/germany/panzer-v_panther.php (secondary)
- [6] Churchill: https://www.historyofwar.org/articles//weapons_churchill_infantry_tank_IV.html and Wikipedia (secondary)
- Soviet T-34 manual, 1944 (track pitch 172 mm, width 500 mm): https://www.valka.cz/attachments/78/T-34-manual.pdf
  (did not answer when fetched). The best next read, with the Ministry of Defence's T-34-85 manual of
  1963, on military-references.com.
- Alternating shoes, 36 with a guide horn and 36 without: https://blefru.narod.ru/tank/t3485/t3485o.htm; the 1942
  manual [4] also puts horns on alternate links.

Open: sources disagree on when the five-speed gearbox became standard; no source found here gives the
T-34-85's wheel spacing or speeds in each gear.
