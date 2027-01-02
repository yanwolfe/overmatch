//! The Gunner's station of one tank: the sight as it hangs on the gun, built from the sheet, the
//! model and the instrument's file. Building it is the gate: what [`GunnerView::shipped`] refuses,
//! no tank loads with.

use std::f32::consts::{FRAC_PI_2, PI};
use std::sync::Arc;

use bevy::prelude::*;

use super::model::Weapon;
use crate::bake::TankGeometry;
use crate::damage::Requirement;
use crate::firecontrol::RangeTable;
use crate::firecontrol::lay::SightLine;
use crate::rounds::Round;
use crate::sight::instrument::{Instrument, InstrumentRegistry};
use crate::spec::{GunnerSpec, TankSpec, Trigger, WeaponSpec};

/// The view through the Gunner's sight.
#[derive(Clone)]
pub struct GunnerView {
    pub(crate) sight: SightLine,
    pub(crate) instrument: Arc<Instrument>,
    /// The `Primary` weapon's first round, which the set range is for.
    pub(crate) main: RangeTable,
    /// The radius of what of that round meets a wall, m.
    pub(crate) main_radius: f32,
    /// The first round of the weapon beside the gun, for an instrument with a scale for it.
    pub(crate) coaxial: Option<RangeTable>,
    pub requires: Requirement,
}

/// Why a sheet's Gunner cannot aim through their sight.
pub(crate) struct GunnerFault {
    /// The sheet's field at fault.
    pub(crate) field: String,
    pub(crate) evidence: String,
    pub(crate) repair: &'static str,
}

impl GunnerView {
    /// The mark's angle below the zero line at the set range `range_m` (radians).
    pub(crate) fn superelevation(&self, range_m: f32) -> f32 {
        self.main.superelevation(range_m)
    }

    /// How far from the glass's axis the mouse takes the point the mark is meant for, and the most the
    /// view takes the gun to have left to turn (radians).
    pub(crate) fn reach(&self) -> f32 {
        cursor_reach(&self.instrument)
    }

    /// `gunner`'s sight on the model `geometry`, whose nodes carry every name the sheet declares.
    pub(crate) fn shipped(
        spec: &TankSpec,
        gunner: &GunnerSpec,
        geometry: &TankGeometry,
    ) -> Result<Self, GunnerFault> {
        Self::of(spec, gunner, geometry, InstrumentRegistry::shipped())
    }

    fn of(
        spec: &TankSpec,
        gunner: &GunnerSpec,
        geometry: &TankGeometry,
        instruments: &InstrumentRegistry,
    ) -> Result<Self, GunnerFault> {
        let pivot = pivot(spec, gunner, geometry)?;
        let pitch = geometry.by_name[&gunner.pitch];
        let (primary, weapon) = spec
            .weapons
            .iter()
            .find(|(_, weapon)| weapon.trigger == Trigger::Primary)
            .expect("the sheet's validate() pairs a gunner with a Primary weapon");
        let bore = bore(primary, weapon, pitch, geometry)?;

        let instrument = instruments
            .get(&gunner.sight.instrument)
            .map_err(|evidence| GunnerFault {
                field: "gunner.sight.instrument".into(),
                evidence,
                repair: "name an instrument of `assets/sights/`, or add its file",
            })?;
        let (main, round) = range_table(spec, (primary, weapon), instrument.scale_end_m())?;
        let coaxial = instrument
            .coaxial_end_m()
            .map(|end| Ok(range_table(spec, coaxial(spec, pitch, geometry)?, end)?.0))
            .transpose()?;

        let lens = &gunner.sight.lens;
        let look = crate::sight::look::get();
        let sight = SightLine::new(
            pivot,
            Vec3::new(
                bore.x - lens.left_m.0,
                bore.y + lens.up_m.0,
                -lens.ahead_m.0,
            ),
            bore,
            look.lined_up_at_m.0,
            instrument.axis_below_zero(),
        );
        // The superelevation grows with the range, so the mark stands farthest from the glass's
        // centre at one end of the wheel or the other. The cursor's bound relies on this.
        let reach = cursor_reach(&instrument);
        let mut mark_off_axis = 0.0_f32;
        for range in [0.0, instrument.scale_end_m()] {
            let stands = sight.mark_above_axis(main.superelevation(range)).abs();
            mark_off_axis = mark_off_axis.max(stands);
            if stands > reach {
                return Err(GunnerFault {
                    field: "gunner.sight.instrument".into(),
                    evidence: format!(
                        "with {primary:?}'s first round at {range} m, the mark of {:?} stands \
                         {:.2} degrees from the glass's centre, past the cursor's reach",
                        gunner.sight.instrument,
                        stands.to_degrees(),
                    ),
                    repair: "end the instrument's main scale nearer, or give the tank an \
                             instrument whose glass holds its gun's whole scale",
                });
            }
        }
        // The mouse asks for lays past the gun's stops: by the reach in yaw, and in pitch by the
        // mark's own place in the glass more. One past the vertical, or past the seam behind a yaw
        // servo with stops, reads back as a lay on the other side, and the turret swings round to it.
        let ends = |servo: &String, endless| {
            (spec.servos[servo].travel_limits()).map_or(endless, |(min, max)| max.max(-min))
        };
        for (servo, ends, turns_round_at, past) in [
            (
                &gunner.pitch,
                ends(&gunner.pitch, FRAC_PI_2),
                FRAC_PI_2,
                reach + mark_off_axis,
            ),
            (&gunner.yaw, ends(&gunner.yaw, 0.0), PI, reach),
        ] {
            if ends + past >= turns_round_at {
                return Err(GunnerFault {
                    field: format!("servos[{servo:?}].travel"),
                    evidence: format!(
                        "the gun turns to {:.1} degrees and the cursor of {:?} asks for {:.1} more, \
                         which reads as a lay on the other side",
                        ends.to_degrees(),
                        gunner.sight.instrument,
                        past.to_degrees(),
                    ),
                    repair: "give the tank an instrument with a narrower glass; no sight here aims \
                             a gun that points straight up, or one whose stops nearly meet behind it",
                });
            }
        }
        Ok(Self {
            sight,
            instrument,
            main,
            main_radius: round.penetrator.caliber / 2.0,
            coaxial,
            requires: gunner.requires.clone(),
        })
    }

    /// A sight looked through at any time, for a round `main` is the table of. Fixture: 88 mm wide.
    #[cfg(test)]
    pub(crate) fn test(sight: SightLine, instrument: Instrument, main: RangeTable) -> Self {
        Self {
            sight,
            instrument: Arc::new(instrument),
            main,
            main_radius: 0.044,
            coaxial: None,
            requires: Vec::new(),
        }
    }
}

fn cursor_reach(instrument: &Instrument) -> f32 {
    (crate::sight::look::get().cursor_reach_fraction.0 * (instrument.field() / 2.0).tan()).atan()
}

/// `weapon`'s first round and its table, for a scale that ends at `end_m`.
fn range_table(
    spec: &TankSpec,
    (name, weapon): (&str, &WeaponSpec),
    end_m: f32,
) -> Result<(RangeTable, Round), GunnerFault> {
    let mut weapon = Weapon::of_sheet(spec, name, weapon)
        .unwrap_or_else(|err| panic!("weapon `{name}`: {err}, yet the sheet's validate() passed"));
    let round = weapon.rounds.swap_remove(0).round;
    let table = RangeTable::for_weapon(round.muzzle_speed, round.drag_k, end_m);
    if table.reach() >= end_m {
        return Ok((table, round));
    }
    Err(GunnerFault {
        field: "gunner.sight.instrument".into(),
        evidence: format!(
            "its scale ends at {end_m} m and {name:?}'s first round reaches {} m",
            table.reach()
        ),
        repair: "end the scale where the weapon still reaches, or stow a round that reaches it",
    })
}

/// The Pitch servo's pivot in the Yaw servo's rest frame. The lay is worked out from two angles
/// alone, so nothing between the two servos may turn or move.
fn pivot(
    spec: &TankSpec,
    gunner: &GunnerSpec,
    geometry: &TankGeometry,
) -> Result<Vec3, GunnerFault> {
    let fault = |evidence, repair| GunnerFault {
        field: "gunner.pitch".into(),
        evidence,
        repair,
    };
    let (yaw, pitch) = (
        geometry.by_name[&gunner.yaw],
        geometry.by_name[&gunner.pitch],
    );
    if pose_under(geometry, pitch, yaw).is_none() {
        return Err(GunnerFault {
            field: "gunner.yaw / gunner.pitch".into(),
            ..fault(
                "the declared yaw is not an ancestor of the Gunner's pitch servo".into(),
                "parent the Gunner's pitch under its declared yaw, or select its actual yaw servo",
            )
        });
    }
    let mut pivot = Vec3::ZERO;
    let mut index = pitch;
    while index != yaw {
        let node = &geometry.nodes[index];
        if turned(node.transform.rotation) {
            return Err(fault(
                format!("{:?} is turned at rest against its parent", node.name),
                "apply the rotation in the model, down from the Gunner's yaw servo to the pitch \
                 servo, so that both turn about the axes of one frame",
            ));
        }
        if index != pitch && spec.articulated_nodes().any(|moving| moving == node.name) {
            return Err(fault(
                format!(
                    "{:?} moves between the Gunner's yaw and pitch servos",
                    node.name
                ),
                "parent the pitch servo under the yaw servo with only fixed nodes between them",
            ));
        }
        pivot += node.transform.translation;
        index = node.parent.expect("the yaw servo stands above the pitch");
    }
    Ok(pivot)
}

/// Where the bore of `weapon` passes the pivot of the servo `pitch`, right and up of it.
fn bore(
    name: &str,
    weapon: &WeaponSpec,
    pitch: usize,
    geometry: &TankGeometry,
) -> Result<Vec2, GunnerFault> {
    let fault = |evidence, repair| GunnerFault {
        field: format!("weapons[{name:?}].muzzle"),
        evidence,
        repair,
    };
    let muzzle = geometry.by_name[&weapon.muzzle];
    let pose = pose_under(geometry, muzzle, pitch).ok_or_else(|| {
        fault(
            "it does not hang under the Gunner's pitch servo".into(),
            "parent the main gun under gunner.pitch, or name the servo that lays it",
        )
    })?;
    if (pose.rotation * Vec3::NEG_Z).distance(Vec3::NEG_Z) > TURN_SLACK {
        return Err(fault(
            "its bore is not parallel to the pitch servo's -Z axis".into(),
            "point the muzzle node's -Z along the pitch servo's in the model",
        ));
    }
    Ok(pose.translation.xy())
}

/// The one `Secondary` weapon that hangs under the servo `pitch`.
fn coaxial<'a>(
    spec: &'a TankSpec,
    pitch: usize,
    geometry: &TankGeometry,
) -> Result<(&'a str, &'a WeaponSpec), GunnerFault> {
    let mut beside: Vec<_> = spec
        .weapons
        .iter()
        .filter(|(_, weapon)| {
            weapon.trigger == Trigger::Secondary
                && pose_under(geometry, geometry.by_name[&weapon.muzzle], pitch).is_some()
        })
        .map(|(name, weapon)| (name.as_str(), weapon))
        .collect();
    if let [only] = beside[..] {
        return Ok(only);
    }
    beside.sort_unstable_by_key(|(name, _)| *name);
    let names: Vec<_> = beside.iter().map(|(name, _)| name).collect();
    Err(GunnerFault {
        field: "gunner.sight.instrument".into(),
        evidence: format!(
            "it has a scale for the weapon beside the gun, and the Secondary weapons under \
             gunner.pitch are {names:?}"
        ),
        repair: "hang one Secondary weapon under gunner.pitch, or name an instrument without \
                 that scale",
    })
}

/// Resolution: how far an exported rotation's rounding may move a unit axis: 0.1 mrad, a tenth of a
/// metre at a kilometre.
const TURN_SLACK: f32 = 1e-4;

fn turned(rotation: Quat) -> bool {
    [Vec3::X, Vec3::Y, Vec3::Z]
        .iter()
        .any(|&axis| (rotation * axis).distance(axis) > TURN_SLACK)
}

/// `node`'s rest pose in the frame of `ancestor`; `None` where `ancestor` is not above it.
fn pose_under(geometry: &TankGeometry, node: usize, ancestor: usize) -> Option<Isometry3d> {
    let mut pose = Isometry3d::IDENTITY;
    let mut index = node;
    while index != ancestor {
        let node = &geometry.nodes[index];
        pose = node.transform.to_isometry() * pose;
        index = node.parent?;
    }
    Some(pose)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bake::NodeGeometry;
    use crate::tank::{ServoRole, ServoSpec};
    use crate::track::rig_geom::{fixture_geometry, fixture_sheet};

    /// Fixture: an instrument every fixture weapon and lens is admitted with.
    const PLAIN: &str = "plain";

    fn instruments() -> InstrumentRegistry {
        InstrumentRegistry::test([
            (PLAIN, Instrument::test(20.0, 1.0, 3000.0)),
            ("past the round", Instrument::test(20.0, 1.0, 100_000.0)),
            ("narrow", Instrument::test(2.0, 0.0, 3000.0)),
            ("two scales", Instrument::threaded()),
        ])
    }

    fn sheet() -> TankSpec {
        let mut spec = fixture_sheet();
        let gunner = spec.gunner.as_mut().expect("a playable sheet");
        gunner.sight.instrument = PLAIN.into();
        spec
    }

    fn view(spec: &TankSpec, geometry: &TankGeometry) -> Result<GunnerView, GunnerFault> {
        let gunner = spec.gunner.as_ref().expect("a playable sheet");
        GunnerView::of(spec, gunner, geometry, &instruments())
    }

    /// The lay is right for a gun only when the sheet's lens is taken from the bore: a mutant that
    /// takes it from the pivot aims every tank whose bore passes beside its pivot off by that much.
    #[test]
    fn the_lens_is_measured_from_the_bore() {
        let spec = sheet();
        let mut geometry = fixture_geometry(&fixture_sheet());
        let muzzle = geometry.by_name[&spec.main_gun().muzzle];
        let lens = |geometry: &TankGeometry| match view(&spec, geometry) {
            Ok(view) => view.sight.lens(),
            Err(fault) => panic!("{}: {}", fault.field, fault.evidence),
        };
        let before = lens(&geometry);
        // Fixture shift of the bore, right and up of where the model has it.
        let shift = Vec3::new(0.25, -0.125, 0.0);
        geometry.nodes[muzzle].transform.translation += shift;
        let moved = lens(&geometry) - before;
        assert!(moved.distance(shift) < 1e-6, "the lens moved by {moved}");
    }

    /// What the lay and the picture rely on is refused at the gate, by field: a mutant that drops
    /// one check loads its case, and the gun is laid beside the mark, the mark leaves the glass, or the
    /// turret swings round.
    #[test]
    fn a_sight_that_cannot_aim_its_gun_is_refused() {
        type Break = fn(&mut TankSpec, &mut TankGeometry);
        fn pitch(spec: &TankSpec, geometry: &TankGeometry) -> usize {
            geometry.by_name[&spec.gunner.as_ref().unwrap().pitch]
        }
        fn instrument(spec: &mut TankSpec, key: &str) {
            spec.gunner.as_mut().unwrap().sight.instrument = key.into();
        }
        let breaks: [(&str, &str, Break); 9] = [
            ("gunner.sight.instrument", "unknown", |spec, _| {
                instrument(spec, "none such");
            }),
            ("gunner.sight.instrument", "round reaches", |spec, _| {
                instrument(spec, "past the round");
            }),
            ("gunner.sight.instrument", "cursor's reach", |spec, _| {
                instrument(spec, "narrow");
            }),
            ("travel", "to 85.0 degrees", |spec, _| {
                let pitch = spec.gunner.as_ref().unwrap().pitch.clone();
                let steep = ServoSpec::test_limited(ServoRole::Pitch, 1.0, -5.0, 85.0);
                spec.servos.insert(pitch, steep);
            }),
            ("travel", "to 179.0 degrees", |spec, _| {
                let yaw = spec.gunner.as_ref().unwrap().yaw.clone();
                let round = ServoSpec::test_limited(ServoRole::Yaw, 1.0, -179.0, 179.0);
                spec.servos.insert(yaw, round);
            }),
            ("gunner.yaw", "ancestor", |spec, geometry| {
                let pitch = pitch(spec, geometry);
                geometry.nodes[pitch].parent = Some(0);
            }),
            ("gunner.pitch", "turned", |spec, geometry| {
                let pitch = pitch(spec, geometry);
                geometry.nodes[pitch].transform.rotation = Quat::from_rotation_z(0.01);
            }),
            ("gunner.pitch", "moves", |spec, geometry| {
                let pitch = pitch(spec, geometry);
                let between = NodeGeometry {
                    name: "Fixture_Between".into(),
                    parent: geometry.nodes[pitch].parent,
                    transform: Transform::IDENTITY,
                    root_position: Vec3::ZERO,
                    root_rotation: Quat::IDENTITY,
                    root_scale: Vec3::ONE,
                    primitives: Vec::new(),
                };
                geometry.nodes[pitch].parent = Some(geometry.nodes.len());
                spec.servos.insert(
                    between.name.clone(),
                    ServoSpec::test_continuous(ServoRole::Yaw, 1.0),
                );
                geometry.nodes.push(between);
            }),
            (".muzzle", "parallel", |spec, geometry| {
                for weapon in spec.weapons.values() {
                    let muzzle = geometry.by_name[&weapon.muzzle];
                    geometry.nodes[muzzle].transform.rotation = Quat::from_rotation_y(0.01);
                }
            }),
        ];
        for (field, evidence, breaks) in breaks {
            let mut spec = sheet();
            let mut geometry = fixture_geometry(&fixture_sheet());
            assert!(view(&spec, &geometry).is_ok(), "the fixture is admitted");
            breaks(&mut spec, &mut geometry);
            let fault = view(&spec, &geometry)
                .err()
                .unwrap_or_else(|| panic!("{field}: {evidence}: admitted"));
            assert!(
                fault.field.contains(field) && fault.evidence.contains(evidence),
                "{}: {}",
                fault.field,
                fault.evidence
            );
        }
    }

    /// An instrument's second scale is for the one weapon beside the gun: with none there, or two,
    /// its numbers would be another weapon's.
    #[test]
    fn a_second_scale_needs_one_weapon_beside_the_gun() {
        let geometry = fixture_geometry(&fixture_sheet());
        let mut spec = sheet();
        let gunner = spec.gunner.as_mut().expect("a playable sheet");
        gunner.sight.instrument = "two scales".into();
        let pitch = geometry.by_name[&gunner.pitch];
        assert!(view(&spec, &geometry).is_ok_and(|view| view.coaxial.is_some()));

        let refused = |spec: &TankSpec| {
            view(spec, &geometry).is_err_and(|fault| fault.evidence.contains("beside the gun"))
        };
        let (_, beside) = coaxial(&spec, pitch, &geometry)
            .ok()
            .expect("the fixture has one weapon beside its gun");
        let twin = beside.clone();
        let mut two = spec.clone();
        two.weapons.insert("Fixture_Twin".into(), twin);
        assert!(refused(&two));
        spec.weapons
            .retain(|_, weapon| weapon.trigger == Trigger::Primary);
        assert!(refused(&spec));
    }
}
