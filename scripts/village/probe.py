#!/usr/bin/env python3
"""Writes this experiment's readings into a checkout's Rust: `probe.py TREE [--bake] [--awake]`. Never committed.

Every edit names text that occurs exactly once, so a tree it does not fit is refused, naming the edit.
The game prints its readings as `village {json}` lines beside its own log:
  read_kinds     every construction file read and checked, ms (twice per start: the handshake loads the
                 map again)
  clearance      no two placed solids overlap, ms
  place          every construction sited and queued, ms; `sites`, per kind: [sites sharing the kind's
                 rest state, sites solving their own, ms over the first, ms over the second, sites whose
                 ground lies within 1 mm of level, within 2 cm, the farthest from level, m]
  world_again    the next Battle's world: ms to clear the old one, ms in all
With `--awake` also `awake.rs`: what keeps the rubble awake. `VILLAGE_STILL_AIM_S` then holds every
scripted gun where it points from that second on.
"""
import sys
from pathlib import Path

CONSTRUCTION, BREAKAGE, SCATTER = "src/construction.rs", "src/construction/breakage.rs", "src/scatter.rs"
WORLD, HARNESS, MODE = "src/world.rs", "src/net/harness.rs", "src/battle_mode.rs"
CLIENT = "src/net/construction.rs"
NET, STATS, BELTS = "src/net/mod.rs", "src/net/server_stats.rs", "src/track/contact.rs"
SPEC, BAKE = "tools/src/construction/spec.rs", "tools/src/construction.rs"

GAME = [
    (CONSTRUCTION, """        let mut library = Self::default();
        for id in ids {
""", """        let mut library = Self::default();
        let village = std::time::Instant::now();
        for id in ids {
"""),
    (CONSTRUCTION, """            library.kinds.insert(id.to_owned(), Arc::new(kind));
        }
        library
""", """            library.kinds.insert(id.to_owned(), Arc::new(kind));
        }
        println!(
            "village {}",
            serde_json::json!({"part": "read_kinds", "ms": village.elapsed().as_secs_f64() * 1e3})
        );
        library
"""),
    (BREAKAGE, """    fn sited(kind: &ConstructionKind, site: Site) -> Result<Self, Unsited> {
""", """    fn sited(kind: &ConstructionKind, site: Site) -> Result<Self, Unsited> {
        let village = std::time::Instant::now();
"""),
    (BREAKAGE, """            live.assessment = Assessed::new(kind.equilibrium.clone());
            return Ok(live);
""", """            live.assessment = Assessed::new(kind.equilibrium.clone());
            village_site(kind, site, true, village);
            return Ok(live);
"""),
    (BREAKAGE, """        live.assessment = Assessed::new(equilibrium);
        Ok(live)
""", """        live.assessment = Assessed::new(equilibrium);
        village_site(kind, site, false, village);
        Ok(live)
"""),
    (BREAKAGE, """impl Live {
    /// `kind` on level ground at its frame's grade.
""", """pub(crate) static VILLAGE: std::sync::Mutex<BTreeMap<String, [f64; 7]>> =
    std::sync::Mutex::new(BTreeMap::new());

fn village_site(kind: &ConstructionKind, site: Site, shares: bool, since: std::time::Instant) {
    let ms = since.elapsed().as_secs_f64() * 1e3;
    let off = (kind.layout.blocks.iter())
        .flat_map(|block| block.points.iter())
        .map(|&p| (site.depth(p) - Site::Level.depth(p)).abs())
        .fold(0.0_f32, f32::max);
    let mut sites = VILLAGE
        .lock()
        .expect("no site panics while it holds the count");
    let row = sites.entry(kind.asset.id.clone()).or_default();
    let own = usize::from(!shares);
    row[own] += 1.0;
    row[2 + own] += ms;
    row[4] += f64::from(u8::from(off <= 0.001));
    row[5] += f64::from(u8::from(off <= 0.02));
    row[6] = row[6].max(f64::from(off));
}

impl Live {
    /// `kind` on level ground at its frame's grade.
"""),
    (SCATTER, """    clearance::check(manifest, grid);
    let view = view_assets
""", """    let village = std::time::Instant::now();
    clearance::check(manifest, grid);
    println!(
        "village {}",
        serde_json::json!({"part": "clearance", "ms": village.elapsed().as_secs_f64() * 1e3})
    );
    let view = view_assets
"""),
    (SCATTER, """    fn construct(&self, commands: &mut Commands) -> Vec<Transform> {
""", """    fn construct(&self, commands: &mut Commands) -> Vec<Transform> {
        let village = std::time::Instant::now();
        (crate::construction::breakage::VILLAGE.lock())
            .expect("no site panics while it holds the count")
            .clear();
"""),
    (SCATTER, """        info!(
            "scatter: {} instances placed on the live surface""", """        let sites = (crate::construction::breakage::VILLAGE.lock())
            .expect("no site panics while it holds the count")
            .clone();
        println!(
            "village {}",
            serde_json::json!({
                "part": "place",
                "ms": village.elapsed().as_secs_f64() * 1e3,
                "sites": sites,
            })
        );
        info!(
            "scatter: {} instances placed on the live surface"""),
    (WORLD, """pub(crate) fn reconstruct(world: &mut World) {
    let roots: Vec<Entity> = world
""", """pub(crate) fn reconstruct(world: &mut World) {
    let village = std::time::Instant::now();
    let roots: Vec<Entity> = world
"""),
    (WORLD, """    if let Some(mut record) = world.get_resource_mut::<crate::construction::breakage::Record>() {
        *record = crate::construction::breakage::Record {
""", """    let cleared = village.elapsed();
    if let Some(mut record) = world.get_resource_mut::<crate::construction::breakage::Record>() {
        *record = crate::construction::breakage::Record {
"""),
    (WORLD, """    crate::vfx::reconstruct_world(world);
}
""", """    crate::vfx::reconstruct_world(world);
    println!(
        "village {}",
        serde_json::json!({
            "part": "world_again",
            "cleared_ms": cleared.as_secs_f64() * 1e3,
            "ms": village.elapsed().as_secs_f64() * 1e3,
        })
    );
}
"""),
    # A player who joins while the script drives stands still, where the script would end the server.
    (HARNESS, """        let sim = drive.driver(tank).unwrap_or_else(refuse_start);
""", """        let Ok(sim) = drive.driver(tank) else {
            *parsed = ParsedTankCommand::hold();
            *raw = parsed.command();
            continue;
        };
"""),
    (HARNESS, """            (self.drivers.get(index))
                .expect(
                    "a tank given no driver exits the server (`drive_from_server`, `refuse_start`)",
                )
                .lost()
""", """            (self.drivers.get(index)).is_some_and(SimulateInput::lost)
"""),
    # A Battle as short as the runner asks, on both peers.
    (MODE, """    pub(crate) fn shipped() -> Self {
        Self::parse(BATTLE_RON)
    }
""", """    pub(crate) fn shipped() -> Self {
        let mut mode = Self::parse(BATTLE_RON);
        if let Ok(combat_s) = std::env::var("VILLAGE_COMBAT_S") {
            mode.combat = Duration::from_secs(combat_s.parse().expect("whole seconds"));
            mode.late_join = mode.late_join.min(mode.combat);
            mode.results = Duration::from_secs(5);
        }
        mode
    }
"""),
    # What of the broken world a client holds, whenever that changes.
    (CLIENT, """                .before(super::client::RefusalHandling)
                .before(ReplicaSet),
        );
}
""", """                .before(super::client::RefusalHandling)
                .before(ReplicaSet),
        )
        .add_systems(Update, village_held);
}

fn village_held(
    pieces: Query<(), With<Piece>>,
    record: Option<Res<Record>>,
    mut last: Local<(usize, usize)>,
) {
    let entries = record.map_or(0, |record| record.entries.len());
    let held = (pieces.iter().count(), entries);
    if *last != held {
        *last = held;
        info!("village holds {} pieces {} entries", held.0, held.1);
    }
}
"""),
]

AWAKE = [
    (NET, "mod contact_census;\n", "mod contact_census;\npub(crate) mod village_awake;\n"),
    (STATS, "    super::contact_census::install(app);\n",
     "    super::contact_census::install(app);\n    super::village_awake::install(app);\n"),
    (BELTS, """    tank.pass.0 = Phase::Settled { step, rest };
""", """    tank.pass.0 = Phase::Settled { step, rest };
    crate::net::village_awake::verdict(
        tank.entity,
        grip_slides,
        contacts()
            .filter(|contact| contact.collider.is_some_and(|c| !solids.fixed(c)))
            .count(),
    );
"""),
    (HARNESS, """                let theta = rate_rad_s * t as f32 * crate::sim_tick::SIM_STEP.dt();
""", """                static STILL: OnceLock<u32> = OnceLock::new();
                let still = *STILL.get_or_init(|| {
                    std::env::var("VILLAGE_STILL_AIM_S")
                        .map_or(u32::MAX, |s| 32 * s.parse::<u32>().expect("whole seconds"))
                });
                let theta = rate_rad_s * t.min(still) as f32 * crate::sim_tick::SIM_STEP.dt();
"""),
]

# The bake's two pitches and its file rule, from the runner.
TOOLS = [
    (SPEC, """                    BUILDING_PITCH_M,
                    Job::Resolution(""", """                    village_pitch("VILLAGE_MASONRY_M", BUILDING_PITCH_M),
                    Job::Resolution("""),
    (SPEC, """                    TIMBER_PITCH_M,
                    Job::Resolution(""", """                    village_pitch("VILLAGE_TIMBER_M", TIMBER_PITCH_M),
                    Job::Resolution("""),
    (SPEC, """impl From<&BuildingCut> for PartCut {
""", """fn village_pitch(name: &str, shipped: f64) -> f64 {
    std::env::var(name).map_or(shipped, |m| m.parse().expect("a pitch in metres"))
}

impl From<&BuildingCut> for PartCut {
"""),
    (BAKE, "pub const BAKED_BYTES_MAX: usize = 1_000_000;", "pub const BAKED_BYTES_MAX: usize = 8_000_000;"),
]


def main() -> None:
    root = Path(sys.argv[1])
    awake = "--awake" in sys.argv[2:]
    edits = GAME + (TOOLS if "--bake" in sys.argv[2:] else []) + (AWAKE if awake else [])
    texts: dict[str, str] = {}
    for number, (name, old, new) in enumerate(edits):
        text = texts.get(name) or (root / name).read_text()
        if text.count(old) != 1:
            sys.exit(f"probe.py: edit {number}, {name}: its text occurs {text.count(old)} times, not once:\n{old}")
        texts[name] = text.replace(old, new)
    for name, text in texts.items():
        (root / name).write_text(text)
    if awake:
        (root / "src/net/village_awake.rs").write_text(Path(__file__).with_name("awake.rs").read_text())
    print(f"probe.py: {len(edits)} edits in {len(texts)} files of {root}")


main()
