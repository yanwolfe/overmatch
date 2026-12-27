# Tank versions: how one tank's data holds its years (#515)

26 December 2026. A video game's asset data and loading, game state only. Paper: nothing was compiled or run. Code READ on `main` at `651a8ae1c` and at the tips of three lanes still in work: the sights (#495), the garage room (#490), the new Tiger (#485, landed since).

## For the owner

**What the player gets.** You own a T-34-85 and choose which year you drive. The 1944 one has the two-leaf cupola hatch, a smooth left side of the turret, the older gun sleeve, round front fenders and no smoke canisters. The 1945 one is today's. Both turn their turret with the motor. Everyone in the match sees the year you brought, and shells meet only the plates that year has.

**What it lets us do cheaply.** Everything the years share is written once, so a corrected engine figure or a repaired hull reaches all of them. A new year is the few parts that differ, in the same model file, and a few dozen lines of data. A copied tank would be 306 lines and a 26 MB model (READ), and the copies would drift apart. The 1943 gun needs parts and data, and no new system.

**What it cannot do**
- Mix years: no 1945 hatch on a 1944 turret. Researching single modules, if you want it later, is a separate design.
- Change the year during a Battle.
- Hold a tank with another lower hull or turret ring. By your rule that is another tank, and a person decides it.
- Make smoke and periscopes work (they do nothing yet), or show the Tiger's Zimmerit, which is a surface and not a part.

**Answered by the owner:** every player may pick every year, with nothing to unlock. The hand-cranked turret of the first 1944 tanks is left out: the crank turns a turret only when its motor is out of action (#560).

## For the builder

**The decision.** Design B is the base: a version is a whole `Kind`, joined at load from a shared sheet and the **fits** of its year. A fit is one make of something that differs, and the sheet alone says which years have it. From A come parts named by node with everything under them, a typed kind id, and a livery by year. New here: one top node per fit, so nothing is stamped into the model.

### The data: `assets/t_34_85/t_34_85.tank.ron`

```ron
TankSheet(
    versions: [1944, 1945],      // rising; 1943 joins with its gun
    varies: {                    // in each row, every year has exactly one fit
        "Cupola lid": [
            (years: [1944], parts: ["Cupola_Two_Leaf"], volumes: {
                "Commander_Cupola_Roof_Two_Leaf": (main: true), "Commander_Hatch_Front_Two_Leaf": (main: true),
                "Commander_Hatch_Rear_Two_Leaf":  (main: true), "Periscope_Commander_Two_Leaf":   (main: true) }),
            (years: [1945], parts: ["Cupola_One_Piece"], volumes: { /* today's three rows, renamed */ }),
        ],
        "Front fenders":   [(years: [1944], parts: ["Fenders_Rounded"]), (years: [1945], parts: ["Fenders_Angular"])],
        "Smoke canisters": [(years: [1944]), (years: [1945], parts: ["Smoke_Canisters"])],      // 1944: none, said aloud
    },
    shared: ( display_name: "T-34-85", mass: 32_000.0, /* today's sheet, less the rows above */ ),
)
```

### Decisions

1. **The join** (new `src/spec/versions.rs`): a version is `shared` plus the one fit of each row that lists its year. Maps unite, and a key stated twice is refused, so nothing overrides anything. It yields one complete `TankSpec` per year and the `parts` that year lacks. Readers of `TankSpec` do not change.
2. **What a fit may state** grows only with a user. First `parts` and `volumes`. With the Tiger's years `engine` (out of `track.powertrain.transmission`), `gunner` (#495 replaces `views` and `gunner_yaw` with it; the sight is inside) and the running gear: `roadwheels`, the idler and the link count, since 1944's idler is 600 mm against 700 and moves the track's path. With the 1943 gun `weapons` and `shadow_proxies`. `stowage` leaves the weapon row when the sub-calibre round has numbers. Mass stays shared until a source gives two.
   `engine` and `gunner` are single values: from that step `shared` is a file type of its own in which they may be absent, and only the join makes a `TankSpec`. The row needs no second way of saying it, because a fit states a thing under the sheet's own name for it and in the sheet's own type, and one rule holds for all: every value is stated once, by `shared` or by one fit of the year. The Tiger's 1943 engine, with `engine` moved up to the top of the sheet and gone from `shared`:
   `"Engine": [(years: [1942], engine: (idle_rpm: .., torque_curve: ..)),        // HL 210`
   `           (years: [1943, 1944], engine: (idle_rpm: .., torque_curve: ..))]  // HL 230`
3. **Presence.** `parts` names top nodes. A year lacks every fit's `parts` that its own fits do not name, with all that hangs below. Any other node is in every year. Names are never parsed.
4. **The build.** One blend, view glb, sim glb and `lod.json` hold all years; `build.py` and `asset_door.py` do not change. `canon_lists` (`src/bake.rs:999`) hands the Blender pass every year's node references and all `parts`. None of it reaches an artifact, so moving a fit between years re-exports nothing.
5. **The server.** `capture_tank_geometry` (`src/bake.rs:1052`) skips a lacking part before reading its mesh, so no entity, collider or volume of it exists. Only the file's bytes are read, at startup.
6. **The client.** `make_looks` (`src/kind/look.rs:230`) copies the loaded scene per year (`WorldAsset::clone_with`, READ on docs.rs for 0.20.1) and removes the lacking parts by the join's list, not by the captured geometry, so the shadow compare stays an independent check. The surface tables are keyed by scene (`src/tank_surface.rs`), so it must be a copy, not a despawn after landing.
   `ViewGlb` holds a `Kind`: `shown_by` (`:133`) searches by file handle and would give two years the first one's look. Each year reads its folder's certificate, hash and view file again: one owner per look, for some milliseconds more at startup.
7. **Fingerprint.** `content_digest` (`src/kind.rs:333`) does not change: it folds the whole sheet and sim file, so peers that differ in any year refuse each other.
8. **Name.** `Kind::id()` returns `KindId { tank, year }`, written `t_34_85/1945` in dev files, harness scripts and shot records. The lineup and `garage.ron` hold the two apart, since each lists years under a tank. A folder lookup takes `tank`, so a missed use does not compile.
9. **Wire.** Still one byte, `Kind::place`, now counted over years (tanks in byte order, years rising) and set at load. `JoinBattle`, `Loadout::admit` and `tank_wire.rs` stay. An impossible pair cannot be sent.
10. **Lineup.** `battle.ron` lists tanks, each with the years it fields: `[(tank: "tiger_1", years: [1942]), (tank: "t_34_85", years: [1945, 1944])]`. The first year is the one a tank opens on, and a year can be held back. A bot is dealt a tank first, then one of its years, so a tank with more years does not come more often. A tank or a year listed twice is refused.
11. **Picker.** One row steps the tanks, a second one the years of the tank shown; a tank of one year has no second row. `garage.ron` holds the tank and the year picked for each tank. A tank with no year picked opens on the first its lineup entry names; a picked year that is no longer fielded says so until the player changes something.
12. **Livery** (`<id>.livery.ron`) stays one per tank until the Tiger of 1942, whose factory coat differed (READ, `factory-and-field-paint-2026-12-26.md`). Then it is a list by years, under the same rule.

**The 1943 gun** sits 45 mm lower (READ), so it has its own pitch node, and mantlet, breech, sight and coaxial gun hang from it: one fit whose top node is that pitch frame. Today's gun rows move from `shared` to the fit of 1944 and 1945 unchanged. The turret front is a second row, with its own casting. The crew stays at three while the sources disagree.

**When it is another tank:** another lower hull or turret ring (accepted rule). A fit has no field for the ring's node, the pin planes or the hull's collider. Asking for one is the moment a person decides.

### What is refused

| Fault | Caught by |
|---|---|
| A year in two fits of a row (two makes in one place), in none, or not in `versions`; a fit without years; years not rising; a key, a row name or a top node stated twice | the join, `L2.SPEC`, before Blender opens |
| `parts` names no object; a part no year uses, or one the sheet forgot | `L1.FIT_PARTS`: an object is in the collection `Fits` exactly when it is, or hangs below, a node some fit names |
| A year whose sheet names a part it lacks, or whose fit hangs from one | `L2.SPEC`, run per year, naming the year |
| A year's armour drawn but not declared | #501, run per year; it lands first |
| More than 256 kinds; a name without a year, or a year the tank lacks | the load gate, listing the names there are |

All but the two `L1` rows run again at every start of the game. `build.rs` only embeds the text, so a bad sheet compiles and stops at the door, in CI's tests and at startup.
**Not caught:** parts of two different rows that overlap, and a fit given to the wrong year. Both need an eye on the rendered years.

### Landing order

It starts after #485, #490's first part, #495 and #501 land: they rewrite the same files.

1. **One lane, one merge, so `varies` has a user on its first day:** the id, the sheet and join, the capture, the look, `L1.FIT_PARTS`, the T-34-85 of 1944. Proof:
   - The joined Tiger and 1945 sheets equal today's but for the new names, compared once, in the report.
   - A fixture tank of two years: neither geometry holds a node only the other has (mutant: the skip left out). One test per refusal of the join; two for `L1.FIT_PARTS`, an object in `Fits` unnamed and a named one outside it.
   - The shadow compare passes for both years in `src/headless_test/warm_up.rs`. That test also reads the scene's file path, which a copied scene does not have.
   - Over real UDP two clients bring 1944 and 1945, and each gets its own (extends `ticketed_players_reach_the_match_over_real_udp`).
   - The startup log's "tank kinds read and checked" time. The aim was at most about 20 ms more for a year, or one read shared by a folder's years. It is missed: MEASURED on a busy M4, four starts, 171 to 225 ms for three kinds; in two of their logs the second year of the T-34-85 adds 55 and 66 ms. DERIVED from the same two logs: 15 to 30 ms go to reading a year and laying out its running gear, the rest to its colliders and body, which are its own. So a shared read alone would not reach the aim, and it is not built. Building the kinds side by side would; open.
   - Every fielded year is reachable in the Garage, and the next start brings the last pick.
2. **The Tiger's three years**, listed part by part in [tiger-versions-2026-12-26.md](tiger-versions-2026-12-26.md). Livery by year.
   - Today's body is called **1942** from step 1 on. It is a real Tiger of May or June 1943, a month no year wants; with the 650 hp engine (650 hp at 3,000 rpm, READ; its torque curve still needs a source) it is one of December 1942, and nothing is modelled.
   - 1943 is the redesigned turret of July: walls, roof and cupola are new armour with their own ray check. Proof: hull and running gear of the joined sheets of 1942 and 1943 do not differ.
   - 1944 (April) adds the thick roof, the one-eyed sight, the small muzzle brake, steel wheels and the small idler: `engine`, `gunner` and the running gear become fits here at the latest.
3. **T-34-85 of 1943,** when a source for its gun and turret front exists. Proof: the joined sheets of 1944 and 1945 do not change.

**Deleted:** `Kinds::of_sheet` and its test twin; the search in `Kind::place` and its `const` assert; the look-up by glb handle; `TankSpec(` as the file's outer form; every tank name without a year in data and scripts; the years in part and collection names.

### The modeller changes now, before more years are made

The working file names everything by year (READ, the modeller's `years.py` and `build_inside.py`): `Commander_Hatch_1945`, `Turret_Drive_Look_1944`, collections `Year_1944` and `Machinery_1945`. A year in a name turns false once two years share the part, as 1943 and 1944 share the hand crank.
1. **Names say what a part is, not when.** The lid `_Two_Leaf` or `_One_Piece`, the fenders `_Rounded` or `_Angular`, the turret drive `_Hand` or `_Motor`; the canisters need no ending. `_Look` comes last: `Turret_Drive_Motor_Look`.
2. **One top node per fit and per frame it moves with:** an empty at its parent's origin, unturned and unscaled, named for the fit (`Cupola_Two_Leaf` under `Turret_Yaw`, `Fenders_Rounded` under `Hull`). Everything of the fit hangs from it: bolts, hinges, glass, wire, and each `_Look` beside its volume. A gun's pitch node is its own top node. Wheels: the moving nodes (`Wheel_L_0`) are frames and stay shared, the make hangs below each. A fit that is one mesh on its frame needs no empty; the mesh is the top node.
3. **One collection `Fits`** holds all of these and nothing shared; below it, one collection per fit for showing and hiding. `Year_*` and the `Machinery` collections by year go; `New_On_Both` joins the shared body.
4. **Save with every collection ticked.** What the exporter does with an excluded one is not verified. The Tiger follows the same four rules when its years are made.

### Rejected

- **A folder per year:** copies every shared fact, and the copies drift. **A glb per year:** 26 MB more for a lid and two fenders.
- **Later years override earlier values:** two owners of one value, and the reader must know which wins. **A "by year" wrapper on any value:** every type and reader would carry it.
- **Year collections checked against the sheet (A):** the year gets two owners. **The fit's name stamped into the glb (B):** a new export option and a new reader for what the node tree already says.
- **Every part listed by name (A):** six siblings for one lid today, and each new bolt edits the sheet.
- **The lineup names tanks and fields all their years (A):** cannot hold a year back. **It lists each version by itself:** a tank of two years would be dealt twice as often as one of a single year, unless that one were listed twice.
- **Kind and year as two values on the wire:** allows pairs that do not exist. **A version component on a tank:** something could change it on a living one (ADR-0014).

**Weakest point:** nobody can read one year whole, since it lies across `shared` and every row. If a fit must restate much to change one value, that value needs a row of its own.
