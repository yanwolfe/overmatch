//! The game's damage-model record admission: local files and received explanations share these
//! semantic invariants before presentation reads them. Synthetic clips may omit dose placement,
//! vehicle identity and how its parts stood; their numeric and path contracts remain the same.

use std::collections::{BTreeMap, BTreeSet};

use super::{MERGED_M, PathPoint, PenetrationReport, RoundEnd, ShotVerdict};
use crate::ballistics::spall_cone::FieldDescriptor;
use bevy::prelude::*;

/// A parsed record that cannot be presented as the game state it claims.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidationError {
    Number(&'static str),
    Direction(&'static str),
    Path(&'static str),
    Pool(String),
    Reference(String),
    Round(String),
    Field(&'static str),
    Vehicle(String),
    Servo(String),
    Barrel(String),
    Block(String),
}

impl std::fmt::Display for ValidationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Number(field) => write!(f, "{field}: supply a finite value in its stated domain"),
            Self::Direction(field) => write!(f, "{field}: supply a finite unit direction"),
            Self::Path(reason) => write!(f, "path: {reason}"),
            Self::Pool(name) => write!(
                f,
                "component {name:?}: keep held/taken within its positive HP pool"
            ),
            Self::Reference(name) => write!(
                f,
                "component {name:?}: declare the component and its dose placement"
            ),
            Self::Round(key) => write!(
                f,
                "round {key:?}: supply a registered round key; only synthetic local clips may name an unregistered round"
            ),
            Self::Field(reason) => write!(f, "field: {reason}"),
            Self::Vehicle(why) => write!(
                f,
                "vehicle: {why}; a simulated record names its vehicle, a tank and its year"
            ),
            Self::Servo(name) => write!(
                f,
                "servo {name:?}: name every servo the vehicle declares, and no other; only a synthetic clip shows a servo at rest"
            ),
            Self::Barrel(name) => write!(
                f,
                "barrel {name:?}: name every recoiling barrel the vehicle declares, and no other; only a synthetic clip shows one at battery"
            ),
            Self::Block(name) => write!(f, "breech block {name:?}: name one the vehicle declares"),
        }
    }
}

impl std::error::Error for ValidationError {}

fn number(value: f32, domain: bool, field: &'static str) -> Result<(), ValidationError> {
    if value.is_finite() && domain {
        Ok(())
    } else {
        Err(ValidationError::Number(field))
    }
}

fn point(value: [f32; 3], field: &'static str) -> Result<(), ValidationError> {
    number(value[0], value.into_iter().all(f32::is_finite), field)
}

fn direction(value: [f32; 3], field: &'static str) -> Result<(), ValidationError> {
    let vector = Vec3::from(value);
    // DERIVED slack: the wire's octahedral decode normalizes in f32; this permits its rounding,
    // while refusing a zero direction or a vector whose magnitude carries scale.
    if vector.is_finite() && (vector.length_squared() - 1.0).abs() <= 32.0 * f32::EPSILON {
        Ok(())
    } else {
        Err(ValidationError::Direction(field))
    }
}

fn ordered(times: impl Iterator<Item = f32>, field: &'static str) -> Result<(), ValidationError> {
    let mut previous = f32::NEG_INFINITY;
    for time in times {
        number(time, time >= previous, field)?;
        previous = time;
    }
    Ok(())
}

/// Resolution: the most points a path may have: seven times those of the longest recorded, and as many as the picture of a
/// hit has room to draw (`pen_cam::light`).
pub(super) const MOST_POINTS: usize = 128;

/// Admit a report read from a file or off the wire, before any view constructs a plan from it.
pub(super) fn admit(report: &PenetrationReport) -> Result<(), ValidationError> {
    if report.path.len() > MOST_POINTS {
        return Err(ValidationError::Path(
            "supply no more points than a picture has room for",
        ));
    }
    check(report)
}

/// What every report holds to, the authority's own among them, which is not sent without it. How long its path is is not
/// among it: whoever receives one too long goes without its picture, and no match ends for it.
pub(super) fn check(report: &PenetrationReport) -> Result<(), ValidationError> {
    if !report.synthetic
        && crate::rounds::RoundRegistry::shipped()
            .get(&report.round)
            .is_err()
    {
        return Err(ValidationError::Round(report.round.clone()));
    }
    let projectile = &report.projectile;
    number(
        projectile.caliber_mm,
        projectile.caliber_mm > 0.0,
        "projectile.caliber_mm",
    )?;
    number(
        projectile.mass_kg,
        projectile.mass_kg > 0.0,
        "projectile.mass_kg",
    )?;
    number(
        projectile.speed_mps,
        projectile.speed_mps > 0.0,
        "projectile.speed_mps",
    )?;
    for &angle in report.stance.servo_deg.values() {
        number(angle, true, "servo_deg")?;
    }
    for &back in report.stance.recoil_m.values() {
        number(back, back >= 0.0, "recoil_m")?;
    }
    point(report.origin, "origin")?;
    if let Some(muzzle) = report.muzzle {
        point(muzzle, "muzzle")?;
    }
    point(report.impact.point, "impact.point")?;
    direction(report.impact.normal, "impact.normal")?;
    direction(report.impact.incoming, "impact.incoming")?;
    number(
        report.impact.incidence_deg,
        (0.0..=180.0).contains(&report.impact.incidence_deg),
        "impact.incidence_deg",
    )?;
    check_path(report)?;
    check_pools(report)?;
    let law = |field: FieldDescriptor| {
        (field.check())
            .map_err(|_| ValidationError::Field("descriptor is outside its law's domain"))
    };
    for exit in &report.spall {
        number(exit.t, true, "spall.t")?;
        point(exit.origin, "spall.origin")?;
        direction(exit.axis, "spall.axis")?;
        law(exit.field())?;
        number(exit.energy, exit.energy >= 0.0, "spall.energy")?;
    }
    // The picture draws neighbouring exits as one, with the energy of all.
    let thrown = report.spall.iter().map(|exit| exit.energy).sum();
    let strength = crate::ballistics::spall_cone::field_strength(thrown);
    number(strength, true, "spall.energy, of all exits")?;
    if let Some(burst) = &report.burst {
        number(burst.t, true, "burst.t")?;
        point(burst.point, "burst.point")?;
        number(burst.speed_mps, burst.speed_mps >= 0.0, "burst.speed_mps")?;
        number(
            burst.sideways_mps,
            burst.sideways_mps > 0.0,
            "burst.sideways_mps",
        )?;
        number(burst.nose_kg, burst.nose_kg > 0.0, "burst.nose_kg")?;
        if let Some(field) = &burst.field {
            super::check_burst_field(field.field).map_err(ValidationError::Field)?;
            law(field.field)?;
            direction(field.axis, "burst.field.axis")?;
            number(
                field.strength,
                field.strength >= 0.0,
                "burst.field.strength",
            )?;
            for fragment in &field.fragments {
                point(fragment.end, "fragment.end")?;
                number(
                    fragment.strength,
                    fragment.strength >= 0.0,
                    "fragment.strength",
                )?;
            }
        }
    }
    if !report.synthetic
        && let Some(unresolved) = report.unresolved().into_iter().next()
    {
        return Err(ValidationError::Reference(unresolved));
    }
    Ok(())
}

/// The game's damage model: a simulated local record names every servo and every recoiling barrel its
/// vehicle's sheet declares, and no other of those or of its breech blocks, as the codec's vocabulary
/// requires of every sent and received record. Only a synthetic clip may omit one, to show it at its
/// authored rest.
/// The file edge ([`PenetrationReport::load`]) is the one local gate that resolves the vehicle.
pub(super) fn check_stance(report: &PenetrationReport) -> Result<(), ValidationError> {
    if report.synthetic {
        return Ok(());
    }
    let vehicle = report
        .vehicle
        .as_deref()
        .ok_or_else(|| ValidationError::Vehicle("none is named".to_owned()))?;
    let spec = crate::kind::sheet_named(vehicle).map_err(ValidationError::Vehicle)?;
    // The one that only the sheet or only the record names.
    let odd = |named: &BTreeMap<String, f32>, declared: BTreeSet<&String>| {
        let named: BTreeSet<_> = named.keys().collect();
        declared
            .symmetric_difference(&named)
            .next()
            .copied()
            .cloned()
    };
    let stance = &report.stance;
    if let Some(servo) = odd(&stance.servo_deg, spec.servos.keys().collect()) {
        return Err(ValidationError::Servo(servo));
    }
    if let Some(barrel) = odd(&stance.recoil_m, spec.barrels().collect()) {
        return Err(ValidationError::Barrel(barrel));
    }
    let mut open = stance.open_blocks.iter();
    match open.find(|name| spec.blocks().all(|block| block.node != **name)) {
        Some(block) => Err(ValidationError::Block(block.clone())),
        None => Ok(()),
    }
}

fn check_path(report: &PenetrationReport) -> Result<(), ValidationError> {
    if report.path.len() < 2 {
        return Err(ValidationError::Path("supply at least one timed segment"));
    }
    if report.path[0].point != report.origin {
        return Err(ValidationError::Path("the first point must equal origin"));
    }
    ordered(report.path.iter().map(|p| p.t), "path.t")?;
    ordered(report.plates.iter().map(|p| p.t), "plates.t")?;
    ordered(report.ricochets.iter().map(|p| p.t), "ricochets.t")?;
    ordered(report.consequences.iter().map(|p| p.t), "consequences.t")?;
    for node in &report.path {
        point(node.point, "path.point")?;
    }
    let origin = Vec3::from(report.origin);
    let is_there = |node: &PathPoint| Vec3::from(node.point).distance(origin) < MERGED_M;
    if report.path.iter().all(is_there) {
        return Err(ValidationError::Path("the path must go somewhere"));
    }
    if report.impact.verdict == ShotVerdict::Ricochet && report.ricochets.is_empty() {
        return Err(ValidationError::Path(
            "a shot that bounced names its bounce",
        ));
    }
    for plate in &report.plates {
        point(plate.entry, "plate.entry")?;
        if let Some(exit) = plate.exit {
            point(exit, "plate.exit")?;
        } else if !matches!(report.end, RoundEnd::Rest { .. }) {
            // Overlapping armour volumes can each hold the round, and a perforated plate inside
            // one can follow it in path order, so a retaining plate need not be the last.
            return Err(ValidationError::Path(
                "a plate can hold the round only where the round rests",
            ));
        }
        for (value, field) in [
            (plate.chord_mm, "plate.chord_mm"),
            (plate.cost_mm, "plate.cost_mm"),
            (plate.steel_equiv_mm, "plate.steel_equiv_mm"),
            (plate.factor, "plate.factor"),
        ] {
            number(value, value >= 0.0, field)?;
        }
    }
    for bounce in &report.ricochets {
        point(bounce.point, "ricochet.point")?;
        direction(bounce.normal, "ricochet.normal")?;
        direction(bounce.incoming, "ricochet.incoming")?;
        direction(bounce.outgoing, "ricochet.outgoing")?;
    }
    // DERIVED: two independently mm-quantized copies differ by at most sqrt(3) mm,
    // plus the f32 coordinates' rounding. Geometry checks admit that wire bound.
    let within = |a: Vec3, b: Vec3| {
        a.distance(b) <= 0.002 + 8.0 * f32::EPSILON * a.abs().max(b.abs()).max_element()
    };
    // A burst starts a leg of the path, so it is one of its nodes.
    let on_path = |point: [f32; 3]| {
        report
            .path
            .iter()
            .any(|p| within(Vec3::from(p.point), Vec3::from(point)))
    };
    // A departure lies on the path, a node or between two. The authority's records put each
    // tank's departure on a node; a record read from the wire or a local file meets the
    // geometric contract alone.
    let on_line = |point: [f32; 3]| {
        let point = Vec3::from(point);
        report.path.windows(2).any(|pair| {
            let (a, b) = (Vec3::from(pair[0].point), Vec3::from(pair[1].point));
            let span = b - a;
            let along = span.length_squared();
            let s = if along > 0.0 {
                ((point - a).dot(span) / along).clamp(0.0, 1.0)
            } else {
                0.0
            };
            within(a + span * s, point)
        })
    };
    let first = report.path[0].t;
    let last = report.path[report.path.len() - 1].t;
    // DERIVED: separately rounded microsecond timestamps can straddle a boundary by one quantum.
    for time in report
        .plates
        .iter()
        .map(|p| p.t)
        .chain(report.ricochets.iter().map(|p| p.t))
    {
        if time < first - 2.0e-6 || time > last + 2.0e-6 {
            return Err(ValidationError::Path(
                "plate and bounce times must lie within the path",
            ));
        }
    }
    match &report.end {
        RoundEnd::Left { at } if !on_line(*at) => {
            return Err(ValidationError::Path(
                "the departure point must lie on the path",
            ));
        }
        RoundEnd::Rest { volume }
            if !volume.is_empty()
                && report.component(volume).is_none()
                && !report
                    .plates
                    .iter()
                    .any(|p| p.name == *volume && p.exit.is_none()) =>
        {
            return Err(ValidationError::Path(
                "end.volume must name a declared component or retaining plate",
            ));
        }
        _ => {}
    }
    if let Some(burst) = &report.burst
        && !on_path(burst.point)
    {
        return Err(ValidationError::Path(
            "the burst point must be a path point",
        ));
    }
    Ok(())
}

fn check_pools(report: &PenetrationReport) -> Result<(), ValidationError> {
    let mut names = std::collections::BTreeSet::new();
    for component in &report.components {
        let capacity = component
            .count
            .checked_mul(crate::ballistics::POOL_UNITS_PER_HP);
        if component.count == 0
            || capacity.is_none_or(|capacity| component.held > capacity)
            || !names.insert(&component.name)
        {
            return Err(ValidationError::Pool(component.name.clone()));
        }
    }
    let mut doses = std::collections::BTreeSet::new();
    for dose in &report.doses {
        let Some(component) = report.component(&dose.volume) else {
            return Err(ValidationError::Reference(dose.volume.clone()));
        };
        if dose.taken > component.held
            || dose
                .shown_taken
                .is_some_and(|shown| shown > component.shown())
            || !doses.insert(&dose.volume)
        {
            return Err(ValidationError::Pool(dose.volume.clone()));
        }
        number(dose.line, dose.line >= 0.0, "dose.line")?;
        number(dose.field, dose.field >= 0.0, "dose.field")?;
        if let Some(entry) = dose.entered {
            point(entry, "dose.entered")?;
        }
        if let Some(t) = dose.field_at {
            number(t, true, "dose.field_at")?;
        }
    }
    for consequence in &report.consequences {
        if report.component(&consequence.volume).is_none() {
            return Err(ValidationError::Reference(consequence.volume.clone()));
        }
    }
    Ok(())
}

/// Local record input is refused at parsing/admission, before a plan can be constructed.
#[derive(Debug)]
pub enum ReportLoadError {
    Parse(ron::error::SpannedError),
    Invalid(ValidationError),
}

impl std::fmt::Display for ReportLoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Parse(error) => error.fmt(f),
            Self::Invalid(error) => error.fmt(f),
        }
    }
}
impl std::error::Error for ReportLoadError {}

#[cfg(test)]
mod tests {
    use super::*;

    /// The game's damage-model local parser guards the presentation contract, even for synthetic
    /// clips. Synthetic clips may omit dose places, but cannot introduce invalid time or pool data.
    #[test]
    fn local_record_admission_refuses_invalid_semantics_and_keeps_synthetic_absences() {
        let base = crate::damage_cam::delivery::tests::report("s1_through_crew");
        let spoilers: &[fn(&mut PenetrationReport)] = &[
            |r| r.round = "<unregistered>".to_owned(),
            |r| r.projectile.mass_kg = 0.0,
            |r| r.projectile.caliber_mm = -1.0,
            |r| r.path[1].t = r.path[0].t - 1.0,
            |r| r.path[0].point[0] += 1.0,
            |r| {
                let last = *r.path.last().unwrap();
                r.path.resize(MOST_POINTS + 1, last);
            },
            |r| r.path.iter_mut().for_each(|node| node.point = r.origin),
            |r| {
                r.impact.verdict = ShotVerdict::Ricochet;
                r.ricochets.clear();
            },
            |r| r.components[0].held = u32::MAX,
            |r| r.doses[0].line = -1.0,
            |r| r.impact.incoming = [0.0; 3],
            |r| r.spall[0].ratio = -1.0,
            |r| r.end = RoundEnd::Left { at: [1000.0; 3] },
            |r| {
                r.plates[0].exit = None;
                r.end = RoundEnd::Left {
                    at: r.path[1].point,
                };
            },
        ];
        for spoil in spoilers {
            let mut report = base.clone();
            spoil(&mut report);
            let text = ron::ser::to_string(&report).unwrap();
            assert!(matches!(
                PenetrationReport::from_ron(&text),
                Err(ReportLoadError::Invalid(_))
            ));
        }
        let mut synthetic = base;
        synthetic.synthetic = true;
        synthetic.round = "<authored synthetic round>".to_owned();
        synthetic.vehicle = None;
        synthetic.stance = Default::default();
        for dose in &mut synthetic.doses {
            dose.entered = None;
            dose.field_at = None;
        }
        synthetic.spall.clear();
        let text = ron::ser::to_string(&synthetic).unwrap();
        assert!(PenetrationReport::from_ron(&text).is_ok());
    }

    /// `report` as the file edge admits it; `name` keeps the tests' files apart.
    fn through_a_file(name: &str, report: &PenetrationReport) -> Result<PenetrationReport, String> {
        let file = format!("overmatch-{name}-admission-{}.ron", std::process::id());
        let path = std::env::temp_dir().join(file);
        std::fs::write(&path, ron::ser::to_string(report).unwrap()).unwrap();
        let loaded = PenetrationReport::load(&path);
        std::fs::remove_file(path).unwrap();
        loaded
    }

    /// The game's damage-model file edge refuses a simulated record that omits a servo or a
    /// recoiling barrel its vehicle declares, or names one it does not: presentation would draw the
    /// omitted one at rest, where the shot never met it. The test crosses the actual file loader, so
    /// removing its admission call fails it. A synthetic clip keeps its explicit rest allowance.
    #[test]
    fn a_simulated_local_record_names_every_declared_servo_and_barrel() {
        let load = |report: &PenetrationReport| through_a_file("servo", report);
        let base = crate::damage_cam::delivery::tests::report("s1_through_crew");
        assert_eq!(load(&base), Ok(base.clone()));
        type Named = fn(&mut PenetrationReport) -> &mut BTreeMap<String, f32>;
        let kinds: [(&str, Named); 2] = [
            ("servo", |report| &mut report.stance.servo_deg),
            ("barrel", |report| &mut report.stance.recoil_m),
        ];
        for (what, named) in kinds {
            let mut missing = base.clone();
            let (omitted, _) = named(&mut missing)
                .pop_first()
                .expect("the corpus vehicle declares one");
            let refused = load(&missing).unwrap_err();
            assert!(
                refused.contains(&format!("{what} {omitted:?}")),
                "{refused}"
            );
            let mut extra = base.clone();
            named(&mut extra).insert("<undeclared>".to_owned(), 0.0);
            let refused = load(&extra).unwrap_err();
            assert!(
                refused.contains(&format!("{what} \"<undeclared>\"")),
                "{refused}"
            );
            missing.synthetic = true;
            assert!(load(&missing).is_ok(), "{what}");
        }
    }

    /// The game's damage-model record names as open only a breech block that its vehicle declares:
    /// another would be drawn nowhere, and the shot would seem to have met a shut one.
    #[test]
    fn a_record_opens_only_a_declared_block() {
        let mut report = crate::damage_cam::delivery::tests::report("s1_through_crew");
        let spec = crate::kind::fixture().sheet();
        let block = spec.blocks().next().expect("the fixture kind has a block");
        report.stance.open_blocks.insert(block.node.clone());
        let load = |report: &PenetrationReport| through_a_file("block", report);
        assert!(load(&report).is_ok());
        report.stance.open_blocks.insert("<undeclared>".to_owned());
        let refused = load(&report).expect_err("no such block");
        assert!(
            refused.contains("breech block \"<undeclared>\""),
            "{refused}"
        );
    }
}
