//! A tank kind's running gear, measured and checked as the kind is built.
//!
//! `build` resolves the sheet's axle nodes and contact dimensions, measures the listed shoes
//! off the sim artifact, and refuses an infeasible rig. Every side keeps its own stations, pin
//! plane and droop bound.
//!
//! Each side's wheels are one [`WrapCircles`]: pin-line circles front to rear, the sprocket at
//! either end. Tread radii and pin-to-face offsets are separate physical facts.
//! `hard_stop_polyline` encloses the compressed outer shoe surface for rigid bottoming.

use std::path::Path;

use bevy::math::{Affine3A, Dir3, Vec2, Vec3};

use crate::bake::TankBlueprint;
use crate::tank::TrackSide;
use crate::track::route::build_route;
use crate::track::side::{PerSide, Side};

use super::circles::{
    EndWheel, Lift, Nested, NotAnEnd, SprungWheel, Travel, TravelFault, WrapCircles, WrapRole,
};
use super::derive::{self, SuspensionParams};
use super::marker_model::DerivedModel;

/// Width-independent edge load share; [`RigGeom::grip_columns`] derives the strip's second moment.
pub(crate) const EDGE_COLUMN_SHARE: f32 = 1.0 / 6.0;
/// Centre share: total load stays one, matching the single-column flat-ground model.
pub(crate) const CENTER_COLUMN_SHARE: f32 = 1.0 - 2.0 * EDGE_COLUMN_SHARE;
/// StandIn for a drape solved from the return run's true arc length: how much of its material
/// length the built rest loop may fail to take up. The sag comes from a small-slack formula
/// ([`super::route::sag_depth`]) and lies on the wheels under it, so a belt with many spare links is
/// built shorter than it is: at this share, each shoe by a two-hundredth of its pitch.
const LOOP_CLOSURE_SHARE: f32 = 0.005;

/// How high the SPRUNG road wheels stand on their arms when the belt envelope is built. Sprocket and
/// idler are hull-fixed in every pose.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Pose {
    /// The loaded rest pose Blender models — wheels where the tank's weight settles them.
    Rest,
    /// Fully extended: wheels lowered by the static deflection. The soft (droop) datum.
    Droop,
    /// Fully compressed: wheels raised by the bump-stop. The hard (bottoming) datum.
    Compression,
}

/// Spring-requested and chain-permitted droop. The inextensible loop may go taut before full
/// static deflection; the HUD carries both to show how much droop the chain removes.
/// [`RigGeom::circles`] lowers the belly by `effective` for [`Pose::Droop`].
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct DroopTravel {
    /// Spring static deflection `g/(2πf)²` (m) — the free-extension droop the springs alone reach.
    /// UNCLAMPED: this is what the loop is being measured against, not what it permits.
    pub spring: f32,
    /// The droop actually reachable (m) = `min(spring, chain-bind droop)`. Equals `spring` when the
    /// chain still has slack at full droop ([`DroopLimiter::Spring`]); strictly less when the chain
    /// goes taut mid-stroke ([`DroopLimiter::Chain`]); `0` when the loop is too short to reach even
    /// the loaded rest pose.
    pub effective: f32,
}

impl DroopTravel {
    /// True when the inextensible loop bound the droop before the springs reached free extension —
    /// the belly is being held up by the track, not the springs.
    pub fn chain_limited(&self) -> bool {
        self.effective < self.spring
    }
}

/// A suspension that one running gear can follow: its knobs, and the travel they give each side's
/// road wheels. [`RigGeom::ride`] alone makes one, so whatever poses a wheel holds a travel its arm
/// reaches.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Ride {
    params: SuspensionParams,
    /// The springs' own: their static deflection down, the bump stop up.
    sprung: PerSide<Travel>,
    /// With the belt on, which may go taut before the springs are out ([`chain_droop`]).
    belted: PerSide<Travel>,
}

impl Ride {
    pub(crate) fn params(&self) -> &SuspensionParams {
        &self.params
    }

    /// How far `side`'s road wheels travel with the belt on.
    pub(crate) fn travel(&self, side: Side) -> Travel {
        *self.belted.get(side)
    }

    /// The droop of the side that hangs lower, the common calibration/readout scale. Each side's
    /// actual motion is its own [`Self::travel`].
    pub(crate) fn droop(&self) -> DroopTravel {
        Side::ALL
            .map(|side| DroopTravel {
                spring: self.sprung.get(side).droop(),
                effective: self.travel(side).droop(),
            })
            .into_iter()
            .max_by(|a, b| a.effective.total_cmp(&b.effective))
            .expect("a rig has two sides")
    }
}

/// One tank kind's derived running gear, read by everything downstream through the kind.
#[derive(Clone)]
pub(crate) struct RigGeom {
    /// Shoe pins, pitch and face datums measured from the sim glb; missing markers abort the build.
    /// Station construction and contact radii come from the blueprint, not the shoes.
    pub model: DerivedModel,
    /// Per-side REST-pose circles, at the PIN-LINE radius the route wraps, not the visible tread.
    pub rest: PerSide<WrapCircles>,
    /// The declared road wheels, front→rear as in [`Self::rest`].
    pub stations: PerSide<Vec<RoadStation>>,
    /// Actual hull-local pin planes; the two sides' may be asymmetric.
    pub pin_planes: PerSide<f32>,
    /// Usable inward articulation including the authored connector/contact clearance (rad).
    inward_articulation: f32,
    /// Height of the hull/model origin above flat ground at rest (m) = −(min y of the rest
    /// envelope). Spawn the body at this y and the rest track just kisses the ground.
    pub hull_rest_y: f32,
    /// Sprocket tooth count (authored) — sets the chord-exact pitch radius.
    pub teeth: u32,
    /// Links in the loop (authored/tuned) — with `pitch` this IS the material loop length.
    pub link_count: usize,
    /// Link pitch (m), measured off the shoes' pin markers.
    pub pitch: f32,
    /// Plate thickness (m) = `pin_to_inner + pin_to_outer`, measured, no mid-plate assumption.
    pub thickness: f32,
    /// Half the separation of the two authored pin planes (m), the drivetrain's steering lever.
    /// Actual contact and draw placements use `side_plane_x`.
    pub plane_x: f32,
}

/// A running gear that cannot be measured off its model, or that the authored loop or suspension
/// cannot support. Each names the sheet field or node to correct; the caller names the sheet.
#[derive(Debug)]
pub(crate) enum RigFault {
    MissingAxle {
        field: &'static str,
        node: String,
    },
    /// This sprocket or idler stands at neither end of its side.
    InnerEndWheel {
        side: Side,
        field: &'static str,
        node: String,
    },
    ScaledParent {
        node: String,
        scale: Vec3,
    },
    /// `field` names `node`, and this ancestor of it moves by itself, so the node would move twice.
    MovingParent {
        field: String,
        node: String,
        ancestor: String,
    },
    AxleFrame {
        node: String,
        fault: super::gear_phase::GearFrameFault,
    },
    NonfiniteAxle {
        field: String,
        node: String,
    },
    /// The drive the sheet declares cannot turn the measured gear.
    Drive(bevy::prelude::BevyError),
    PinChord {
        side: Side,
        role: WrapRole,
        radius: f32,
        pitch: f32,
    },
    Articulation {
        side: Side,
        role: WrapRole,
        required: f32,
        available: f32,
    },
    NonfiniteGeometry {
        side: Side,
    },
    /// An arm that ends inside the travel: `row` of the sheet's `roadwheels`, how far the arm
    /// carries its axle down and up from rest, and how far the suspension asks for (m).
    ArmReach {
        side: Side,
        row: usize,
        reach: [f32; 2],
        asked: [f32; 2],
    },
    /// Neighbours that swing past each other within the travel, each with the field that places it.
    CrossingWheels {
        side: Side,
        front: (WrapRole, String),
        rear: (WrapRole, String),
    },
    NestedWheels {
        side: Side,
        wheels: Nested,
    },
    ZeroFootprint {
        side: Side,
    },
    TooFewTeeth(u32),
    LinkAddress(usize),
    ShortLoop {
        side: Side,
        links: usize,
        minimum: usize,
    },
    LongLoop {
        side: Side,
        links: usize,
        maximum: usize,
    },
    InsufficientTravel {
        side: Side,
        metres: f32,
    },
}

/// The sheet field that sizes a wheel's circle, for a refusal to name.
fn size_field(role: WrapRole) -> &'static str {
    match role {
        WrapRole::End(EndWheel::Sprocket) => "track.sprocket.teeth",
        WrapRole::End(EndWheel::Idler) => "track.idler.radius",
        WrapRole::RoadWheel(_) => {
            "roadwheels[].tread.radius (the wheel's number counts from the front, not by row)"
        }
    }
}

impl std::fmt::Display for RigFault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingAxle { field, node } => write!(
                f,
                "{field} names missing node {node}; restore the axle node or update its construction reference"
            ),
            Self::InnerEndWheel { side, field, node } => write!(
                f,
                "{field} names {node}, which stands at neither end of the {side:?} track; move its axle node ahead of or behind every other wheel of that side, or name the wheel that stands there"
            ),
            Self::ScaledParent { node, scale } => write!(
                f,
                "running-gear parent `{node}` carries scale {scale:?}; apply ancestor scale before export so the rigid sim pose and wheel pose share one frame"
            ),
            Self::MovingParent {
                field,
                node,
                ancestor,
            } => write!(
                f,
                "{field}: {node} hangs under {ancestor}, which moves by itself and would carry it a second time; parent {node} to a frame that stands still on the hull"
            ),
            Self::AxleFrame { node, fault } => write!(f, "running-gear node {node}: {fault}"),
            Self::NonfiniteAxle { field, node } => write!(
                f,
                "{field}: the position of {node} must be finite; repair the node transform"
            ),
            Self::Drive(error) => write!(
                f,
                "{}; correct the running-gear construction facts",
                error.to_string().trim_end()
            ),
            Self::PinChord {
                side,
                role,
                radius,
                pitch,
            } => write!(
                f,
                "track: {side:?} {role} pin radius {radius} m cannot carry a {pitch} m chord; correct its contact radius or the pin markers"
            ),
            Self::Articulation {
                side,
                role,
                required,
                available,
            } => write!(
                f,
                "track.link_angle.inward_deg: {side:?} {role} demands {} degrees but the authored usable articulation is {} degrees; correct the contact geometry or usable articulation",
                required.to_degrees(),
                available.to_degrees()
            ),
            Self::NonfiniteGeometry { side } => write!(
                f,
                "track: the {side:?} route is not finite; correct the axle transforms, contact radii and pin markers"
            ),
            Self::ArmReach {
                side,
                row,
                reach: [down, up],
                asked: [droop, bump_stop],
            } => write!(
                f,
                "roadwheels[{row}].arm: this {side:?} arm carries its axle less than {down} m below rest and {up} m above it, and the suspension asks for {droop} m and {bump_stop} m; move the arm's pivot farther ahead of or behind the axle, or correct track.suspension.ride_frequency or track.suspension.bump_stop"
            ),
            Self::CrossingWheels {
                side,
                front: (front, front_field),
                rear: (rear, rear_field),
            } => write!(
                f,
                "{front_field}, {rear_field}: within the suspension's travel the {side:?} {front} and {rear} come level fore and aft, and the belt loses their order; move their axles or their arms' pivots apart, or correct track.suspension.ride_frequency or track.suspension.bump_stop"
            ),
            Self::NestedWheels {
                side,
                wheels: Nested { outer, inner },
            } => write!(
                f,
                "track: within the suspension's travel the {side:?} {outer} circle contains the {inner} circle, and no belt goes round both; correct {} or {}, or move their axle nodes apart",
                size_field(*outer),
                size_field(*inner)
            ),
            Self::ZeroFootprint { side } => write!(
                f,
                "roadwheels: the {side:?} longitudinal centre span must be finite and positive; declare at least two longitudinally separated stations and correct their axle transforms"
            ),
            Self::TooFewTeeth(teeth) => write!(
                f,
                "track.sprocket.teeth: {teeth} cannot form a pin polygon; author at least three teeth"
            ),
            Self::LinkAddress(count) => write!(
                f,
                "track.link_count: {count} exceeds the belt table address; author at most {} links",
                super::belt_draw::MAX_BELT_LINKS
            ),
            Self::ShortLoop {
                side,
                links,
                minimum,
            } => write!(
                f,
                "track.link_count: {links} cannot wrap the {side:?} compressed running gear; author at least {minimum} links"
            ),
            Self::LongLoop {
                side,
                links,
                maximum,
            } => write!(
                f,
                "track.link_count: {links} leaves more slack than the {side:?} return run takes up; author at most {maximum} links"
            ),
            Self::InsufficientTravel { side, metres } => write!(
                f,
                "track.link_count/track.suspension.ride_frequency: the {side:?} belt has {metres} m of droop, below the contact law's {} m domain; author a longer loop or a lower ride frequency",
                super::contact::envelope::MIN_ENVELOPE_TRAVEL
            ),
        }
    }
}
impl std::error::Error for RigFault {}

/// Nominal weight over both tracks' footprint, kPa. Construction is admitted before spawn.
pub(crate) fn ground_pressure_kpa(mass_kg: f32, track_width_m: f32, contact_length_m: f32) -> f32 {
    assert!(
        mass_kg.is_finite()
            && mass_kg >= 0.0
            && track_width_m.is_finite()
            && track_width_m > 0.0
            && contact_length_m.is_finite()
            && contact_length_m > 0.0,
        "ground pressure requires finite nonnegative mass and positive footprint dimensions from admitted construction"
    );
    mass_kg * crate::track::derive::G / (2.0 * track_width_m * contact_length_m) / 1000.0
}

/// Nominal footprint uses shoe width and the mean span of both road-wheel centre sets.
/// The sim stores this pressure at spawn; view-only prints consume the same construction.
pub(crate) fn tank_ground_pressure_kpa(geom: &RigGeom) -> f32 {
    let length = 0.5
        * (road_wheel_span(geom.stations.get(Side::Left))
            + road_wheel_span(geom.stations.get(Side::Right)));
    ground_pressure_kpa(geom.model.mass, geom.model.width, length)
}

/// The centre of mass's height (m) over flat ground at rest: the `Center_Of_Mass` node over the
/// rest belt's outer face, which sits [`RigGeom::hull_rest_y`] below the model origin.
pub(crate) fn com_rest_height_m(geometry: &crate::bake::TankGeometry, geom: &RigGeom) -> f32 {
    let com = geometry
        .by_name
        .get("Center_Of_Mass")
        .expect("playable-sheet admission requires the Center_Of_Mass node");
    geom.hull_rest_y + geometry.nodes[*com].root_position.y
}

/// An empty or coincident station set has no longitudinal footprint and fails rig admission.
pub(crate) fn road_wheel_span(stations: &[RoadStation]) -> f32 {
    let (front, rear) = road_wheel_reach(stations);
    rear - front
}

/// The hull-local `z` of the foremost and the rearmost road-wheel axle.
pub(crate) fn road_wheel_reach(stations: &[RoadStation]) -> (f32, f32) {
    stations.iter().fold(
        (f32::INFINITY, f32::NEG_INFINITY),
        |(low, high), station| (low.min(station.centre.z), high.max(station.centre.z)),
    )
}

impl RigGeom {
    /// Measure both sides' running gear off the sim artifact `glb` as `blueprint`'s sheet declares
    /// it, admitted for the sheet's own suspension, with the transmission and reflected belt
    /// inertia admitted on the measured radii.
    pub(crate) fn build(
        blueprint: &TankBlueprint,
        glb: &Path,
    ) -> Result<
        (
            Self,
            Ride,
            super::transmission::TransmissionParams,
            crate::spec::ReflectedBeltInertia,
        ),
        RigFault,
    > {
        // The module's only file read. Mass supplies nominal ground pressure as well as readouts;
        // geometry still comes only from the sim artifact.
        let track = &blueprint.spec.track;
        let model = DerivedModel::build(blueprint.spec.mass, &track.shoes, glb);
        let teeth = track.sprocket.teeth;
        let gear = |side: Side| -> Result<_, RigFault> {
            // The sheet's field and node name for an end wheel, as every refusal quotes them.
            let declared = |wheel| {
                let (field, nodes) = match wheel {
                    EndWheel::Sprocket => ("track.sprocket.nodes", &track.sprocket.nodes),
                    EndWheel::Idler => ("track.idler.nodes", &track.idler.nodes),
                };
                let name = match side {
                    Side::Left => &nodes.left,
                    Side::Right => &nodes.right,
                };
                (field, name)
            };
            let centre = |wheel| -> Result<Vec2, RigFault> {
                let (field, name) = declared(wheel);
                let index = *(blueprint.geometry.by_name.get(name)).ok_or_else(|| {
                    RigFault::MissingAxle {
                        field,
                        node: name.clone(),
                    }
                })?;
                let at = axle_position(blueprint, index, field)?;
                Ok(Vec2::new(at.z, at.y))
            };
            let sprocket = (
                centre(EndWheel::Sprocket)?,
                derive::sprocket_pitch_radius(model.pitch, teeth),
            );
            let idler = (
                centre(EndWheel::Idler)?,
                derive::pin_line_radius(track.idler.radius.get(side), model.pin_to_inner),
            );
            side_gear(&model, sprocket, idler, road_stations(blueprint, side)?).map_err(
                |NotAnEnd(wheel)| {
                    let (field, node) = declared(wheel);
                    RigFault::InnerEndWheel {
                        side,
                        field,
                        node: node.clone(),
                    }
                },
            )
        };
        let gear = PerSide::new(gear(Side::Left)?, gear(Side::Right)?);
        let planes = track.pin_plane_x;
        let geom = Self::assemble(
            model,
            gear,
            PerSide::new(planes.left, planes.right),
            track.link_angle.inward_deg.to_radians(),
            teeth,
            track.link_count,
        );
        let ride = geom.admit(track.suspension.params())?;
        let (transmission, inertia) = track
            .transmission_params(
                &blueprint.spec.roadwheels,
                geom.wrap_radii(),
                geom.plane_x,
                blueprint.spec.mass,
            )
            .map_err(RigFault::Drive)?;
        Ok((geom, ride, transmission, inertia))
    }

    /// The radii the belt turns its wrapped wheels at: each side's rest sprocket and idler
    /// pin-line circles. One sprocket radius serves both sides: the teeth and the measured pitch
    /// are common to both.
    pub(crate) fn wrap_radii(&self) -> crate::spec::WrapRadii {
        let idler = |side| self.rest.get(side).idler().1;
        crate::spec::WrapRadii {
            sprocket: self.rest.get(Side::Right).sprocket().1,
            idler: crate::spec::SideValues {
                left: idler(Side::Left),
                right: idler(Side::Right),
            },
        }
    }

    /// What a kind's running gear must do before the kind exists, a tuned one's included: follow the
    /// suspension `params`, wrap both sides and supply the contact law's minimum travel.
    pub(crate) fn admit(&self, params: SuspensionParams) -> Result<Ride, RigFault> {
        if self.link_count > super::belt_draw::MAX_BELT_LINKS {
            return Err(RigFault::LinkAddress(self.link_count));
        }
        if self.teeth < 3 {
            return Err(RigFault::TooFewTeeth(self.teeth));
        }
        for side in Side::ALL {
            let rest = self.rest.get(side);
            let sized = |radius: f32| radius.is_finite() && radius > 0.0;
            if !self.hull_rest_y.is_finite() || !rest.iter().all(|&(_, radius)| sized(radius)) {
                return Err(RigFault::NonfiniteGeometry { side });
            }
            let span = road_wheel_span(self.stations.get(side));
            if !span.is_finite() || span <= 0.0 {
                return Err(RigFault::ZeroFootprint { side });
            }
            for demand in self.wrap_demands(side) {
                if demand.pin_radius < self.pitch * 0.5 {
                    return Err(RigFault::PinChord {
                        side,
                        role: demand.role,
                        radius: demand.pin_radius,
                        pitch: self.pitch,
                    });
                }
                if demand.joint_angle > self.inward_articulation {
                    return Err(RigFault::Articulation {
                        side,
                        role: demand.role,
                        required: demand.joint_angle,
                        available: self.inward_articulation,
                    });
                }
            }
        }
        let ride = self.ride(params)?;
        for side in Side::ALL {
            let rest = self.rest.get(side);
            if !build_route(rest, self.belt_len()).total().is_finite() {
                return Err(RigFault::NonfiniteGeometry { side });
            }
            let window = window_of(rest, self.pitch, self.link_count, *ride.sprung.get(side));
            if window.limiter == DroopLimiter::Impossible {
                return Err(RigFault::ShortLoop {
                    side,
                    links: self.link_count,
                    minimum: window.n_min,
                });
            }
            if self.link_count > window.n_max {
                return Err(RigFault::LongLoop {
                    side,
                    links: self.link_count,
                    maximum: window.n_max,
                });
            }
            let metres = ride.travel(side).droop();
            if metres < super::contact::envelope::MIN_ENVELOPE_TRAVEL {
                return Err(RigFault::InsufficientTravel { side, metres });
            }
        }
        Ok(ride)
    }

    /// This gear on the suspension `params`: every arm reaches the springs' whole travel, the wheels
    /// keep their order and none swallows another in it, and the belt holds back what it must. The
    /// gear's sizes are admitted first ([`Self::admit`]); whether its belt fits is asked after, by
    /// [`Self::link_window`] too.
    pub(crate) fn ride(&self, params: SuspensionParams) -> Result<Ride, RigFault> {
        // The springs' own droop: how much of it the chain permits is measured on the loop that
        // this travel wraps.
        let asked = [
            derive::static_deflection(params.ride_frequency),
            params.bump_stop,
        ];
        let sprung = |side: Side| -> Result<Travel, RigFault> {
            let rest = self.rest.get(side);
            let travel = (rest.travel(asked[0], asked[1])).map_err(|fault| match fault {
                TravelFault::Reach { station, down, up } => RigFault::ArmReach {
                    side,
                    row: self.stations.get(side)[station].row,
                    reach: [down, up],
                    asked,
                },
                TravelFault::Crossing { front, rear } => RigFault::CrossingWheels {
                    side,
                    front: (front, self.place_field(side, front)),
                    rear: (rear, self.place_field(side, rear)),
                },
            })?;
            match rest.nested_end(travel) {
                Some(wheels) => Err(RigFault::NestedWheels { side, wheels }),
                None => Ok(travel),
            }
        };
        let sprung = PerSide::new(sprung(Side::Left)?, sprung(Side::Right)?);
        let belted = |side: Side| {
            let travel = *sprung.get(side);
            travel.belted(chain_droop(
                self.rest.get(side),
                self.pitch,
                self.link_count,
                travel,
            ))
        };
        Ok(Ride {
            params,
            sprung,
            belted: PerSide::new(belted(Side::Left), belted(Side::Right)),
        })
    }

    /// The sheet field that says where a wheel of `side` stands and swings, for a refusal to name.
    fn place_field(&self, side: Side, role: WrapRole) -> String {
        match role {
            WrapRole::End(EndWheel::Sprocket) => "track.sprocket.nodes".to_owned(),
            WrapRole::End(EndWheel::Idler) => "track.idler.nodes".to_owned(),
            WrapRole::RoadWheel(station) => {
                format!("roadwheels[{}].arm", self.stations.get(side)[station].row)
            }
        }
    }

    /// DERIVED projection of the declared road-contact cylinders onto a hull-local direction.
    /// Station positions, tread radii and lateral intervals define this footprint; the inertia
    /// box describes mass distribution and supplies no contact extent.
    pub(crate) fn contact_extent(&self, axis: Dir3) -> (f32, f32) {
        let axis = *axis;
        let mut low = f32::INFINITY;
        let mut high = f32::NEG_INFINITY;
        for side in Side::ALL {
            for RoadStation { centre, tread, .. } in self.stations.get(side) {
                let radial = tread.radius * axis.y.hypot(axis.z);
                for &(start, end) in &tread.spans {
                    let (a, b) = (axis.x * start, axis.x * end);
                    low = low.min(centre.dot(axis) + a.min(b) - radial);
                    high = high.max(centre.dot(axis) + a.max(b) + radial);
                }
            }
        }
        assert!(
            low.is_finite() && high.is_finite() && low < high,
            "admitted contact cylinders have a finite positive footprint in every direction"
        );
        (low, high)
    }

    /// Pure assembly from measurements, construction and authored counts; no file or ECS.
    fn assemble(
        model: DerivedModel,
        gear: PerSide<(WrapCircles, Vec<RoadStation>)>,
        pin_planes: PerSide<f32>,
        inward_articulation: f32,
        teeth: u32,
        link_count: usize,
    ) -> Self {
        let [(left, left_stations), (right, right_stations)] = gear.0;
        let rest = PerSide::new(left, right);
        Self {
            hull_rest_y: hull_rest_y(&rest, &model),
            teeth,
            link_count,
            pitch: model.pitch,
            thickness: model.pin_to_inner + model.pin_to_outer,
            plane_x: (pin_planes.0[1] - pin_planes.0[0]) * 0.5,
            pin_planes,
            inward_articulation,
            model,
            rest,
            stations: PerSide::new(left_stations, right_stations),
        }
    }

    /// A side's circles in `pose`: the road wheels at rest, or at either end of their travel with
    /// the belt on.
    pub(crate) fn circles(&self, side: Side, pose: Pose, ride: &Ride) -> WrapCircles {
        posed(self.rest.get(side), pose, ride.travel(side))
    }

    pub(crate) fn side_plane_x(&self, side: Side) -> f32 {
        *self.pin_planes.get(side)
    }

    /// Inextensible material loop length (m), independent of pose; the premise of [`LinkWindow`].
    pub(crate) fn belt_len(&self) -> f32 {
        self.pitch * self.link_count as f32
    }

    /// First pin at belt phase 0 (`TrackDrive`): side-plane angle (rad, `atan2(y, z)`) of
    /// [`WrapCircles::phase_origin`] about the sprocket centre. The drawn loop starts there
    /// (`wrap::finish_side`), `resample` places station 0 at its offset, and `phase_decompose`
    /// reduces phase modulo one pitch, so the teeth phase-lock to the drawn pins rather than only
    /// rate-lock. The force stations ride a rigid ring whose start no force reads.
    pub(crate) fn belt_origin_angle(&self, side: Side) -> f32 {
        let circles = self.rest.get(side);
        (circles.phase_origin() - circles.sprocket().0).to_angle()
    }

    /// Maximum roadwheel pin-line radius (m), for conservative probe bounds and diagnostics.
    #[cfg(test)]
    pub(crate) fn wheel_pin_radius(&self) -> f32 {
        self.rest
            .values()
            .flat_map(WrapCircles::road_wheels)
            .map(|(_, radius)| *radius)
            .fold(0.0, f32::max)
    }

    #[cfg(feature = "dev_ui")]
    pub(crate) fn wheel_count(&self, side: Side) -> usize {
        self.stations.get(side).len()
    }

    /// Taut pose perimeter (m), measuring the hull rather than belt slack; [`window_of`] owns
    /// the zero-length construction.
    #[cfg(any(feature = "dev_ui", test))]
    pub(crate) fn taut_perimeter(&self, side: Side, pose: Pose, ride: &Ride) -> f32 {
        build_route(&self.circles(side, pose, ride), 0.0).total()
    }

    /// Outer shoe face at full compression, in `(z, y)`, extruded by [`super::contact::bump_stop`].
    /// Road wheels stand at the bump stop; hull-fixed end wheels have no travel and meet
    /// the world rigidly from first touch. Measured `pin_to_outer` carries the pin line to
    /// the only radial face the world can touch. The convex, closed CCW envelope bounds the
    /// compressed wheel circles within the route's arc-chord sagitta, but for a wheel the route itself
    /// cuts (`route::sag_span`).
    pub(crate) fn hard_stop_polyline(&self, side: Side, ride: &Ride) -> Vec<Vec2> {
        let outer = self
            .circles(side, Pose::Compression, ride)
            .grown(self.model.pin_to_outer);
        convex_hull_ccw(build_route(&outer, 0.0).pts)
    }

    /// Hull-local `x` and load share, inboard → centre → outboard. Width enters only here and
    /// [`Self::link_center_x`], through the true [`DerivedModel::lateral_min`]/[`DerivedModel::lateral_max`]
    /// rather than `plane_x ± width/2`: a shoe need not be centred on its pins, and a symmetric
    /// placement would shift both edges by its bias, over-reporting contact on one side and
    /// under-reporting the overhang that catches rut lips on the other.
    ///
    /// DERIVED Simpson shares reproduce a uniform strip's second moment:
    /// `2·w_e·(w/2)² = w²/12` → `w_e = 1/6`. Translation moves all columns without changing that
    /// shape or its shares.
    pub(crate) fn grip_columns(&self, side: Side) -> [(f32, f32); 3] {
        // The sheet places the shoes independently on each pin plane. The left side's mirror
        // preserves inboard-to-outboard column order.
        let at = |x: f32| self.side_plane_x(side) + side.sign() * (x - self.model.plane_x);
        [
            (at(self.model.lateral_min), EDGE_COLUMN_SHARE),
            (at(self.model.link_center_x), CENTER_COLUMN_SHARE),
            (at(self.model.lateral_max), EDGE_COLUMN_SHARE),
        ]
    }

    /// Columns relative to this side's pin plane, applied along one hull-frame lateral axis by
    /// [`crate::track::contact::forces::ForceParams::columns`]. Not `−w/2, 0, +w/2`: the centre retains shoe bias.
    pub(crate) fn grip_column_offsets(&self, side: Side) -> [(f32, f32); 3] {
        let median_x = self.side_plane_x(side);
        self.grip_columns(side).map(|(x, w)| (x - median_x, w))
    }

    /// Terrain-sampling offsets for wrap conform and wheel probes; only the force law uses weights.
    pub(crate) fn grip_stations(&self, side: Side) -> [f32; 3] {
        self.grip_column_offsets(side).map(|(x, _)| x)
    }

    /// Native shoe centre offset from its own pin plane, independent of track placement.
    /// The shoes' frame and hull-local placements share this construction datum.
    pub(crate) fn shoe_center_offset(&self) -> f32 {
        self.model.link_center_x - self.model.plane_x
    }

    /// Hull-local shoe centre; `side_plane_x` places the pin line carrying its two-dimensional route.
    pub(crate) fn link_center_x(&self, side: Side) -> f32 {
        self.side_plane_x(side) + side.sign() * self.shoe_center_offset()
    }

    /// Where this rig's `link_count` sits in the feasible window on the suspension `ride`.
    /// Right-side diagnostic for the sandbox panel. Admission validates both sides independently.
    #[cfg(any(feature = "dev_ui", test))]
    pub(crate) fn link_window(&self, ride: &Ride) -> LinkWindow {
        let side = Side::Right;
        window_of(
            self.rest.get(side),
            self.pitch,
            self.link_count,
            *ride.sprung.get(side),
        )
    }

    /// Per-circle hinge demand, front→rear, compared directly with authored usable articulation.
    /// Pose changes centres, not radii, so demands are pose-independent.
    pub(crate) fn wrap_demands(&self, side: Side) -> Vec<WrapDemand> {
        self.rest
            .get(side)
            .roles()
            .map(|(role, (_, pin_radius))| WrapDemand {
                role,
                pin_radius,
                joint_angle: derive::wrap_joint_angle(self.pitch, pin_radius),
            })
            .collect()
    }

    /// The TIGHTEST wrap on a side — the one circle the hinge limit actually has to clear.
    #[cfg(test)]
    pub(crate) fn worst_wrap_demand(&self, side: Side) -> WrapDemand {
        self.wrap_demands(side)
            .into_iter()
            .max_by(|a, b| a.joint_angle.total_cmp(&b.joint_angle))
            .expect("a side always has at least a sprocket and an idler")
    }
}

/// How far ONE joint must fold to wrap a given circle. The demand side of the hinge budget; see
/// [`derive::wrap_joint_angle`] for the chord relation — the supply side is the authored
/// `track.link_angle.inward_deg`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct WrapDemand {
    pub role: WrapRole,
    /// The PIN-LINE radius the belt's pins ride (not the visible tread).
    pub pin_radius: f32,
    /// Required hinge fold per joint (rad), always INWARD — every wrap curves toward the wheels.
    pub joint_angle: f32,
}

/// `rest` in `pose`, its road wheels at that end of `travel`.
fn posed(rest: &WrapCircles, pose: Pose, travel: Travel) -> WrapCircles {
    let lift = match pose {
        Pose::Rest => Lift::REST,
        Pose::Droop => travel.at(-travel.droop()),
        Pose::Compression => travel.at(travel.rise()),
    };
    rest.lifted(|_| lift)
}

/// Ride height: what touches flat ground is the OUTER FACE of the rest belt — the pin route's
/// lowest point plus the measured `pin_to_outer` (never thickness/2: the pin does not run
/// mid-plate). Built taut (`belt_len = 0`) — slack only ever sags the TOP run, never the belly, so
/// the datum stays independent of the link count.
fn hull_rest_y(rest: &PerSide<WrapCircles>, model: &DerivedModel) -> f32 {
    let belly_y = rest
        .values()
        .flat_map(|circles| build_route(circles, 0.0).pts)
        .map(|p| p.y)
        .fold(f32::INFINITY, f32::min);
    -belly_y + model.pin_to_outer
}

/// Resolve and certify the full authored frame of an axle or an arm before publishing any running
/// gear. `field` is the sheet field that names the node.
fn axle_position(blueprint: &TankBlueprint, index: usize, field: &str) -> Result<Vec3, RigFault> {
    let nodes = &blueprint.geometry.nodes;
    let node = &nodes[index];
    let mut parent = Affine3A::IDENTITY;
    let mut cursor = node.parent;
    while let Some(index) = cursor {
        let ancestor = &nodes[index];
        let scale = ancestor.transform.scale;
        if scale.to_array().map(f32::to_bits) != [1.0_f32.to_bits(); 3] {
            return Err(RigFault::ScaledParent {
                node: ancestor.name.clone(),
                scale,
            });
        }
        // Each is posed from the hull, by its own law.
        if (blueprint.spec.articulated_nodes()).any(|moving| moving == ancestor.name) {
            return Err(RigFault::MovingParent {
                field: field.to_owned(),
                node: node.name.clone(),
                ancestor: ancestor.name.clone(),
            });
        }
        parent = ancestor.transform.compute_affine() * parent;
        cursor = ancestor.parent;
    }
    super::gear_phase::GearFrame::new(node.transform, parent).map_err(|fault| {
        RigFault::AxleFrame {
            node: node.name.clone(),
            fault,
        }
    })?;
    if !node.root_position.is_finite() {
        return Err(RigFault::NonfiniteAxle {
            field: field.to_owned(),
            node: node.name.clone(),
        });
    }
    // The bake's rigid composition is the one axle position. The parent gate above establishes
    // its unit-scale invariant before the view's full affine frame can be used for posing.
    Ok(node.root_position)
}

/// One declared road wheel.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct RoadStation {
    /// Its row in the sheet's `roadwheels`: how a scene node or a carrier, addressed by its
    /// declaration, finds its station.
    pub row: usize,
    /// Its hull-local axle, keeping the node's own lateral `x` rather than the track's median plane.
    pub centre: Vec3,
    /// What its swing arm turns about, in the side plane `(z, y)`: the arm node's own origin.
    pivot: Vec2,
    pub tread: crate::spec::WheelTread,
}

/// One side's road wheels in declaration order, each composed through the full authored parent
/// chain; scaled construction groups refuse before running gear is published.
fn road_stations(blueprint: &TankBlueprint, side: Side) -> Result<Vec<RoadStation>, RigFault> {
    blueprint
        .spec
        .roadwheels
        .iter()
        .enumerate()
        .filter(|(_, wheel)| wheel.side == track_side(side))
        .map(|(row, wheel)| {
            let origin = |node: &str, field: &str| {
                let index = *blueprint
                    .geometry
                    .by_name
                    .get(node)
                    .expect("the bake resolves every node a road wheel declares");
                axle_position(blueprint, index, &format!("roadwheels[{row}].{field}"))
            };
            let pivot = origin(&wheel.arm, "arm")?;
            Ok(RoadStation {
                row,
                centre: origin(&wheel.node, "node")?,
                pivot: Vec2::new(pivot.z, pivot.y),
                tread: wheel.tread.clone(),
            })
        })
        .collect()
}

/// Order one side's wheels, each road wheel at the pin-line radius of its own tread.
fn side_gear(
    model: &DerivedModel,
    sprocket: (Vec2, f32),
    idler: (Vec2, f32),
    stations: Vec<RoadStation>,
) -> Result<(WrapCircles, Vec<RoadStation>), NotAnEnd> {
    let wheels = stations
        .into_iter()
        .map(|station| {
            let wheel = SprungWheel {
                axle: Vec2::new(station.centre.z, station.centre.y),
                radius: derive::pin_line_radius(station.tread.radius, model.pin_to_inner),
                pivot: station.pivot,
            };
            (wheel, station)
        })
        .collect();
    WrapCircles::front_to_rear(sprocket, idler, wheels)
}

fn track_side(side: Side) -> TrackSide {
    match side {
        Side::Left => TrackSide::Left,
        Side::Right => TrackSide::Right,
    }
}

/// The droop (m) the inextensible `link_count · pitch` loop permits within `travel`, the springs'
/// own. The taut wrap is the outline of the wheels' convex hull, so a loop that fits at rest and not
/// at the end of the travel is filled at a droop between: return the whole droop if it fits, zero if
/// even rest overruns the loop, else bisect until the wrap fills it, without a physical threshold.
/// As in [`window_of`], `belt_len = 0` keeps the return chord straight, measuring hull, not slack.
fn chain_droop(rest: &WrapCircles, pitch: f32, link_count: usize, travel: Travel) -> f32 {
    let spring = travel.droop();
    let belt_len = link_count as f32 * pitch;
    let wrap = |d: f32| build_route(&rest.lifted(|_| travel.at(-d)), 0.0).total();

    if wrap(spring) <= belt_len {
        return spring;
    }
    if wrap(0.0) >= belt_len {
        return 0.0;
    }
    // Resolution: `lo` fits, `hi` does not; DERIVED 48 halvings put a sub-metre bracket below f32
    // precision, with deterministic iteration count.
    let (mut lo, mut hi) = (0.0_f32, spring);
    for _ in 0..48 {
        let mid = 0.5 * (lo + hi);
        if wrap(mid) <= belt_len {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

/// The CCW convex hull of a point set (Andrew's monotone chain), returned CLOSED (last == first).
/// Collinear vertices are dropped. Used to turn the taut compression wrap into the clean convex
/// hard-stop boundary (see [`RigGeom::hard_stop_polyline`]); a degenerate (< 3 unique points) input
/// is returned as-is, which only a broken rig could produce.
fn convex_hull_ccw(mut pts: Vec<Vec2>) -> Vec<Vec2> {
    pts.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    pts.dedup();
    if pts.len() < 3 {
        return pts;
    }
    // Turn left (positive cross) to stay on the hull; pop right/collinear turns. Each chain starts
    // from an empty buffer: built into one shared buffer, the upper pass could pop back into the
    // lower chain and drop a lone rightmost apex.
    let cross = |o: Vec2, a: Vec2, b: Vec2| (a - o).perp_dot(b - o);
    let chain = |iter: &mut dyn Iterator<Item = Vec2>| {
        let mut out: Vec<Vec2> = Vec::new();
        for p in iter {
            while out.len() >= 2 && cross(out[out.len() - 2], out[out.len() - 1], p) <= 0.0 {
                out.pop();
            }
            out.push(p);
        }
        out.pop(); // the shared endpoint reappears as the next chain's start
        out
    };
    let mut hull = chain(&mut pts.iter().copied()); // lower chain, left → right
    hull.extend(chain(&mut pts.iter().rev().copied())); // upper chain, right → left
    if let Some(&first) = hull.first() {
        hull.push(first);
    }
    hull
}

// ---------------------------------------------------------------------------------------------
// The link-count / droop window
// ---------------------------------------------------------------------------------------------

/// What stops the suspension on the way DOWN.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum DroopLimiter {
    /// The loop is too short to wrap the fully compressed hull. An authoring bug, not a physical
    /// regime.
    Impossible,
    /// The chain goes taut part-way through the droop stroke and restrains the suspension. The
    /// track is the droop limiter — historically the normal case for a tensioned track.
    Chain,
    /// Springs reach full extension without chain restraint; excess loop length remains as sag.
    Spring,
}

/// The feasible link counts of a rig, `n_min..=n_max`, and what limits the droop at the authored
/// one.
///
/// See [`window_of`] for the physics; the counts here are reports (what you'd author), while
/// [`Self::limiter`] is decided by the exact loop length, not by the rounded counts.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct LinkWindow {
    /// `ceil(P_min / pitch)` — the fewest links that can wrap the FULLY COMPRESSED hull.
    pub n_min: usize,
    /// `round(P_droop / pitch)` — nearest link count to fill the fully drooped hull.
    pub n_droop: usize,
    /// The most links whose slack the rest gear's return run takes up ([`LOOP_CLOSURE_SHARE`]).
    pub n_max: usize,
    /// The current authored/tuned link count.
    pub n: usize,
    /// Which regime `n` lands in.
    pub limiter: DroopLimiter,
    /// `belt_len − P_rest` (m): slack at the loaded rest pose. Negative means the rest pose itself
    /// is unreachable — the chain holds the wheels off their settled position.
    pub slack_rest: f32,
}

/// Classify a loop length against one side's poses over the springs' own `travel`, each measured
/// taut (`belt_len = 0`): the hull, not the belt.
///
/// Inextensible `L = n · pitch` versus taut wheel-hull perimeter `P(pose)`: the belly lengthens it
/// as the road wheels droop, and wheels standing above the end wheels' tangent lengthen it as they
/// rise. `L < P(pose)` makes that pose unreachable; links cannot stretch to reach it.
///
///   * `L < P_min` → [`DroopLimiter::Impossible`]: the loop cannot wrap the fully compressed hull,
///     so the bump stop is out of reach. Author more links.
///   * `P_min ≤ L < P_droop` → [`DroopLimiter::Chain`]: reachable, and somewhere inside the travel
///     the chain goes taut and becomes the droop stop.
///   * `L ≥ P_droop` → [`DroopLimiter::Spring`]: full spring extension is reachable; any excess
///     loop length sags, up to [`LinkWindow::n_max`].
fn window_of(rest: &WrapCircles, pitch: f32, n: usize, travel: Travel) -> LinkWindow {
    assert!(
        pitch.is_finite() && pitch > 0.0,
        "the marker gate certifies a finite positive link pitch"
    );
    let wrap = |pose| build_route(&posed(rest, pose, travel), 0.0).total();
    let (p_min, p_rest, p_droop) = (wrap(Pose::Compression), wrap(Pose::Rest), wrap(Pose::Droop));
    // Up from a count the rest wrap pulls taut. Sag deepens with the root of slack, so a long
    // enough belt always falls short.
    let taken_up = |links: usize| {
        let belt_len = links as f32 * pitch;
        belt_len - build_route(rest, belt_len).total() <= LOOP_CLOSURE_SHARE * belt_len
    };
    let mut n_max = (p_rest / pitch) as usize;
    while taken_up(n_max + 1) {
        n_max += 1;
    }
    let belt_len = n as f32 * pitch;
    let limiter = if belt_len < p_min {
        DroopLimiter::Impossible
    } else if belt_len < p_droop {
        DroopLimiter::Chain
    } else {
        DroopLimiter::Spring
    };
    LinkWindow {
        n_min: (p_min / pitch).ceil().max(1.0) as usize,
        n_droop: (p_droop / pitch).round().max(1.0) as usize,
        n_max,
        n,
        limiter,
        slack_rest: belt_len - p_rest,
    }
}

/// The fixture kind's sheet, for a test that edits one.
#[cfg(test)]
pub(crate) fn fixture_sheet() -> crate::spec::TankSpec {
    crate::kind::fixture().sheet().clone()
}

/// The fixture kind's running gear, measured off its own model.
#[cfg(test)]
pub(crate) fn fixture_rig() -> RigGeom {
    crate::kind::fixture().running_gear().geometry().clone()
}

/// The suspension the fixture kind's sheet declares, on [`fixture_rig`].
#[cfg(test)]
pub(crate) fn fixture_ride() -> Ride {
    *crate::kind::fixture().running_gear().ride()
}

/// FIXTURE DATA: the shipped sheet with its end wheels exchanged: the sprocket on the rear axles,
/// the idler on the front ones, each keeping its own size.
#[cfg(test)]
pub(crate) fn rear_drive_sheet() -> crate::spec::TankSpec {
    let mut spec = fixture_sheet();
    let track = &mut spec.track;
    std::mem::swap(&mut track.sprocket.nodes, &mut track.idler.nodes);
    spec
}

/// The running gear `spec`, an edit of [`fixture_sheet`], declares over that kind's model.
#[cfg(test)]
pub(crate) fn rig_of(spec: crate::spec::TankSpec) -> RigGeom {
    (crate::kind::on_sheet(spec).running_gear().geometry()).clone()
}

/// The fixture kind's model.
#[cfg(test)]
fn fixture_model() -> std::path::PathBuf {
    crate::geometry_lod::certificate::member_path(
        &crate::assets::asset_root(),
        crate::kind::fixture().id(),
        crate::geometry_lod::certificate::TrioMember::Sim,
    )
}

/// The fixture kind's model as `spec` declares it.
#[cfg(test)]
pub(crate) fn fixture_geometry(spec: &crate::spec::TankSpec) -> crate::bake::TankGeometry {
    crate::bake::certify_sheet(
        &fixture_model(),
        spec.clone(),
        &crate::substances::SubstanceRegistry::shipped(),
    )
    .unwrap_or_else(|findings| panic!("{}", crate::bake::render(&findings)))
    .geometry
}

/// The running gear `spec` declares over `geometry`.
#[cfg(test)]
fn rig_on(
    spec: crate::spec::TankSpec,
    geometry: crate::bake::TankGeometry,
) -> Result<RigGeom, RigFault> {
    let blueprint = TankBlueprint::new(
        "fixture.tank.ron".into(),
        crate::bake::CertifiedAsset::fixture(spec, geometry),
    );
    RigGeom::build(&blueprint, &fixture_model()).map(|(geom, ..)| geom)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What running-gear admission says when it refuses `spec` over `geometry`.
    fn refusal(spec: crate::spec::TankSpec, geometry: crate::bake::TankGeometry) -> String {
        rig_on(spec, geometry)
            .err()
            .expect("running-gear admission refuses the fixture")
            .to_string()
    }

    /// Twice the signed area of a closed loop: positive when it runs counter-clockwise.
    fn twice_area(closed: &[Vec2]) -> f32 {
        closed.windows(2).map(|w| w[0].perp_dot(w[1])).sum()
    }

    /// Reflected inertia and drawn idler spin require rest sprocket/idler pin circles, including
    /// the idler's measured pin offset. Contact-only or roadwheel radii would give the wrong rate.
    #[test]
    fn wrap_radii_are_the_rest_sprocket_and_idler_pin_circles() {
        let rig = fixture_rig();
        let spec = fixture_sheet();
        let wrap = rig.wrap_radii();
        for side in Side::ALL {
            let rest = rig.rest.get(side);
            assert_eq!(wrap.sprocket, rest.sprocket().1);
            let idler = wrap.idler.get(side);
            assert_eq!(idler, rest.idler().1);
            assert_eq!(
                idler,
                derive::pin_line_radius(spec.track.idler.radius.get(side), rig.model.pin_to_inner)
            );
            assert!(idler > spec.track.idler.radius.get(side), "{side:?}");
        }
    }

    /// A sheet says which end drives by where its sprocket node stands, and nothing else about the
    /// loop changes: it winds the same way, so the contact law, the colliders and the drawn normals
    /// read its outside as outside, and admission accepts it. A mutant that takes the sprocket for
    /// the front builds the exchanged gear inside out.
    #[test]
    fn a_gear_driven_from_either_end_winds_the_same_way() {
        let (front, rear) = (fixture_rig(), rig_of(rear_drive_sheet()));
        for side in Side::ALL {
            for rig in [&front, &rear] {
                let belt = build_route(rig.rest.get(side), rig.belt_len()).pts;
                assert!(twice_area(&belt) > 0.0, "{side:?}");
            }
            assert_eq!(
                front.rest.get(side).sprocket(),
                front.rest.get(side).front()
            );
            assert_eq!(rear.rest.get(side).sprocket(), rear.rest.get(side).rear());
        }
        assert_eq!(front.wrap_radii().sprocket, rear.wrap_radii().sprocket);
    }

    /// A sprocket that is no end wheel has no loop: admission refuses the sheet before any body
    /// spawns, naming the field, the node and the fix. FIXTURE DATA: the shipped sheet
    /// with its left sprocket and one of its left road wheels exchanged.
    #[test]
    fn running_gear_admission_refuses_a_sprocket_between_road_wheels() {
        let mut spec = fixture_sheet();
        let wheel = (spec.roadwheels.iter_mut())
            .filter(|wheel| wheel.side == TrackSide::Left)
            .nth(1)
            .expect("the fixture sheet has several left road wheels");
        std::mem::swap(&mut wheel.node, &mut spec.track.sprocket.nodes.left);
        let node = spec.track.sprocket.nodes.left.clone();
        let geometry = fixture_geometry(&spec);
        let message = refusal(spec, geometry);
        for part in ["track.sprocket.nodes", node.as_str(), "move its axle node"] {
            assert!(message.contains(part), "{part}: {message}");
        }
    }

    /// No belt goes round a wheel that another holds inside it, in any pose the suspension reaches.
    /// A sheet and live tooth tuning both meet the same gate, and its refusal names both wheels
    /// and what sizes each. FIXTURE: a sprocket that holds the road wheel beside it only once their
    /// axles are nearly level, reached by the bump stroke from below or by the droop from above; a
    /// shorter stroke that stops short of it is admitted.
    #[test]
    fn a_wheel_that_swallows_another_within_the_travel_is_refused() {
        let stroke = |bump_stop, ride_frequency| SuspensionParams {
            bump_stop,
            ride_frequency,
            ..SuspensionParams::default()
        };
        for (end_y, clear, nested) in [
            (0.6, stroke(0.01, 1.2), stroke(0.2, 1.2)),
            (0.2, stroke(0.01, 3.0), stroke(0.01, 1.2)),
        ] {
            let rig = synthetic(69, 110, LEVEL, end_y, PLANES);
            rig.admit(clear)
                .expect("the shorter stroke keeps the wheels apart");
            let message = (rig.admit(nested))
                .expect_err("the longer stroke nests them")
                .to_string();
            for part in [
                "sprocket circle contains the road wheel 0 circle",
                "track.sprocket.teeth",
                "roadwheels[].tread.radius",
            ] {
                assert!(message.contains(part), "{part}: {message}");
            }
        }
    }

    /// Running-gear admission is the gate that refuses a construction the joint drive cannot
    /// represent, before any drivetrain exists. FIXTURE DATA: the shipped sheet with its left
    /// sprocket moment doubled. A mutant dropping the refusal turns both belts by one side's
    /// inertia.
    #[test]
    fn running_gear_admission_refuses_unequal_side_inertia() {
        let mut spec = fixture_sheet();
        spec.track.sprocket.spin_inertia_kgm2.0.left *= 2.0;
        let geometry = fixture_geometry(&spec);
        let message = refusal(spec, geometry);
        assert!(message.contains("differs by side"), "{message}");
    }

    /// Admission refuses a zero pressure denominator with the sheet field and the repair, before any
    /// body spawns. Tooling sheets may still parse with one wheel. Fixture: the shipped geometry
    /// with a single road station per side, or coincident stations.
    #[test]
    fn running_gear_admission_refuses_a_zero_footprint() {
        for single_station in [true, false] {
            let mut spec = fixture_sheet();
            if single_station {
                let first = Side::ALL.map(|side| {
                    spec.roadwheels
                        .iter()
                        .find(|wheel| wheel.side == track_side(side))
                        .unwrap()
                        .node
                        .clone()
                });
                spec.roadwheels.retain(|wheel| first.contains(&wheel.node));
            }
            spec.validate()
                .expect("structural sheets permit one wheel per side");
            let mut geometry = fixture_geometry(&spec);
            if !single_station {
                for &(index, _) in &geometry.roadwheels {
                    geometry.nodes[index].root_position.z = 0.0;
                }
            }
            let message = refusal(spec, geometry);
            assert!(
                message.contains("roadwheels") && message.contains("separated stations"),
                "{message}"
            );
        }
    }

    /// The sheet's own arms must carry its wheels through its own suspension's travel, in order:
    /// admission refuses the rest before any body poses a wheel, naming each arm by its row in the
    /// sheet and what to correct. A mutant that names a wheel by its place from the front, or drops
    /// either refusal, fails. FIXTURE DATA: the shipped geometry with one arm's pivot straight over
    /// its axle, or with one wheel and its arm moved onto another's axle.
    #[test]
    fn running_gear_admission_refuses_arms_that_cannot_follow_the_suspension() {
        let spec = fixture_sheet();
        let mut left = (spec.roadwheels.iter().enumerate())
            .filter(|(_, wheel)| wheel.side == TrackSide::Left)
            .map(|(row, _)| row);
        let mut row = || left.next().expect("the fixture has two left road wheels");
        let (moved, other) = (row(), row());
        for (onto_the_other, named) in [
            (false, vec![format!("roadwheels[{moved}].arm")]),
            (
                true,
                [moved, other]
                    .map(|row| format!("roadwheels[{row}].arm"))
                    .to_vec(),
            ),
        ] {
            let mut geometry = fixture_geometry(&spec);
            let place = |geometry: &crate::bake::TankGeometry, node: &String| {
                geometry.nodes[geometry.by_name[node]].root_position.z
            };
            let wheel = &spec.roadwheels[moved];
            let axle = place(&geometry, &wheel.node);
            let shifts = if onto_the_other {
                let shift = place(&geometry, &spec.roadwheels[other].node) - axle;
                vec![(&wheel.node, shift), (&wheel.arm, shift)]
            } else {
                vec![(&wheel.arm, axle - place(&geometry, &wheel.arm))]
            };
            for (node, shift) in shifts {
                let index = geometry.by_name[node];
                geometry.nodes[index].root_position.z += shift;
            }
            let message = refusal(spec.clone(), geometry);
            for part in named.iter().map(String::as_str).chain([
                "track.suspension.ride_frequency",
                "track.suspension.bump_stop",
            ]) {
                assert!(message.contains(part), "{part}: {message}");
            }
        }
    }

    /// Live count tuning uses the same address bound as file admission, before replacing a rig.
    #[test]
    fn live_rig_counts_cannot_exceed_the_table_address() {
        let mut rig = synthetic_rig(20, 85); // FIXTURE DATA: feasible construction.
        rig.link_count = super::super::belt_draw::MAX_BELT_LINKS + 1;
        assert!(matches!(
            rig.admit(SuspensionParams::default()),
            Err(RigFault::LinkAddress(_))
        ));
    }

    /// The 2D belt route cannot certify an axle's lateral position. Wheel posing and footprint
    /// projection rely on all three coordinates being finite, so admission refuses a node that is
    /// not, naming the field and the node. FIXTURE DATA: the shipped geometry with one
    /// axle's lateral coordinate lost.
    #[test]
    fn admission_refuses_a_nonfinite_lateral_axle() {
        let axles: [(&str, fn(&crate::spec::TankSpec) -> &String); 2] = [
            ("roadwheels[0].node", |spec| &spec.roadwheels[0].node),
            ("track.sprocket.nodes", |spec| {
                &spec.track.sprocket.nodes.left
            }),
        ];
        for (field, axle) in axles {
            let spec = fixture_sheet();
            let node = axle(&spec).clone();
            let mut geometry = fixture_geometry(&spec);
            let index = geometry.by_name[&node];
            geometry.nodes[index].root_position.x = f32::NAN;
            let message = refusal(spec, geometry);
            for part in [field, &node, "must be finite"] {
                assert!(message.contains(part), "{part}: {message}");
            }
        }
    }

    /// Scripted braking relies on declared contact geometry, including asymmetry and tread gaps.
    /// FIXTURE DATA: two synthetic stations with unequal radii and lateral intervals.
    #[test]
    fn the_contact_footprint_projects_declared_cylinders() {
        let mut rig = fixture_rig();
        let station = |centre, radius, spans| RoadStation {
            row: 0,
            centre,
            pivot: Vec2::ZERO,
            tread: crate::spec::WheelTread { radius, spans },
        };
        rig.stations = PerSide::new(
            vec![station(Vec3::new(-1.0, 0.5, -2.0), 0.5, vec![(-0.1, 0.2)])],
            vec![station(
                Vec3::new(2.0, 0.6, 3.0),
                1.0,
                vec![(-0.2, -0.1), (0.3, 0.4)],
            )],
        );
        assert_eq!(rig.contact_extent(Dir3::Z), (-2.5, 4.0));
        assert_eq!(rig.contact_extent(Dir3::X), (-1.1, 2.4));
        assert_eq!(rig.contact_extent(Dir3::NEG_Z), (-4.0, 2.5));
    }

    /// Axles and collider/armour placement rely on the same baked rigid frame. A scaled parent
    /// must refuse instead of letting the affine wheel pose disagree with that position.
    #[test]
    fn axle_placement_uses_the_baked_position_and_refuses_scaled_parents() {
        let spec = fixture_sheet();
        let geometry = fixture_geometry(&spec);
        let axle = geometry.roadwheels[0].0; // Fixture: any declared station, no asset-specific bound.
        let parent = geometry.nodes[axle]
            .parent
            .expect("a station belongs to its authored hierarchy");
        let mut blueprint = TankBlueprint::new(
            "fixture.tank.ron".into(),
            crate::bake::CertifiedAsset::fixture(spec, geometry),
        );
        assert_eq!(
            axle_position(&blueprint, axle, "roadwheels[0].node").unwrap(),
            blueprint.geometry.nodes[axle].root_position
        );
        std::sync::Arc::get_mut(&mut blueprint.geometry)
            .unwrap()
            .nodes[parent]
            .transform
            .scale = Vec3::splat(2.0);
        assert!(matches!(
            axle_position(&blueprint, axle, "roadwheels[0].node"),
            Err(RigFault::ScaledParent { .. })
        ));
    }

    /// The view poses each wheel and each arm from the hull, so one that hangs under the other would
    /// move twice: admission refuses the model, naming the field, what stands over it and the fix. A
    /// mutant that walks the wheels' ancestors alone fails. FIXTURE DATA: the shipped geometry with a
    /// wheel hung under its own arm, as a modeller would, or the arm under the wheel.
    #[test]
    fn a_wheel_or_an_arm_under_another_moving_part_is_refused() {
        let spec = fixture_sheet();
        let wheel = &spec.roadwheels[0];
        for (field, node, ancestor) in [
            ("roadwheels[0].node", &wheel.node, &wheel.arm),
            ("roadwheels[0].arm", &wheel.arm, &wheel.node),
        ] {
            let mut geometry = fixture_geometry(&spec);
            let [hung, over] = [node, ancestor].map(|name| geometry.by_name[name]);
            geometry.nodes[hung].parent = Some(over);
            let message = refusal(spec.clone(), geometry);
            for part in [field, node, ancestor, "parent"] {
                assert!(message.contains(part), "{part}: {message}");
            }
        }
    }

    /// Chain-limited droop is below spring deflection and its taut wrap fills `link_count · pitch`.
    /// Probe the highest Chain count (most remaining droop): `n_droop` rounds `P_droop / pitch`, so
    /// use it when rounded down, or `n_droop − 1` when rounded up.
    #[test]
    fn the_chain_clamp_shortens_the_droop_and_pins_the_wrap_to_the_loop() {
        let p = SuspensionParams {
            ride_frequency: 0.6,
            ..SuspensionParams::default()
        };
        let side = Side::Right; // The side the window reads.
        let ridden = |n: usize| {
            let rig = synthetic_rig(20, n);
            let ride = rig.ride(p).expect("the fixture's arms reach the droop");
            (rig, ride)
        };
        let window = |n: usize| {
            let (rig, ride) = ridden(n);
            rig.link_window(&ride)
        };
        let w = window(97);

        let n = if window(w.n_droop).limiter == DroopLimiter::Chain {
            w.n_droop
        } else {
            w.n_droop - 1
        };
        assert!(
            n >= w.n_min,
            "expected a chain-limited count to exist (n_min {} n_droop {})",
            w.n_min,
            w.n_droop,
        );
        assert_eq!(window(n).limiter, DroopLimiter::Chain);

        let (rig, ride) = ridden(n);
        let (sprung, belted) = (*ride.sprung.get(side), ride.travel(side));
        assert_eq!(sprung.droop(), derive::static_deflection(p.ride_frequency));
        // Strictly clamped, but the belly still reaches SOME droop at this count.
        assert!(
            belted.droop() > 0.0 && belted.droop() < sprung.droop(),
            "chain clamp should shorten the droop and leave some at n={n}: {belted:?}",
        );

        // The chain is taut at the clamped pose: its taut wrap equals the loop length exactly.
        let wrap = rig.taut_perimeter(side, Pose::Droop, &ride);
        assert!(
            (wrap - rig.belt_len()).abs() < 1e-4,
            "clamped droop wrap {wrap} must equal belt_len {}",
            rig.belt_len(),
        );

        // The drawn pose must use clamped travel, above the free spring-droop belly.
        let belly = |circles: &WrapCircles| {
            build_route(circles, 0.0)
                .pts
                .iter()
                .map(|q| q.y)
                .fold(f32::INFINITY, f32::min)
        };
        let clamped = rig.circles(side, Pose::Droop, &ride);
        let spring_pose = posed(rig.rest.get(side), Pose::Droop, sprung);
        assert!(
            belly(&clamped) > belly(&spring_pose),
            "clamped droop belly {} must sit above the spring-droop belly {}",
            belly(&clamped),
            belly(&spring_pose),
        );
    }

    /// The sim, the view and the scene binding each read a different fact of a road wheel, and all
    /// find it by station, so everything a station carries comes from one row of the sheet in every
    /// pose. FIXTURE DATA: unequal wheels, declared out of their order along the track, each on its
    /// own arm, and nonmirrored track planes; pairing sorted circles with declared treads or arms,
    /// copying one side, or mirroring a plane each breaks a different assertion.
    #[test]
    fn station_contacts_and_placements_survive_all_poses() {
        let planes = [-1.8, 1.1];
        let rig = synthetic(20, 110, UNEQUAL, 0.6, planes);
        let ride = (rig.ride(SuspensionParams::default())).expect("the fixture's arms reach it");
        for side in Side::ALL {
            let declared = UNEQUAL[side.index()];
            let stations = rig.stations.get(side);
            assert_eq!(stations.len(), declared.len());
            for pose in [Pose::Rest, Pose::Droop, Pose::Compression] {
                let posed = rig.circles(side, pose, &ride);
                for (&(centre, radius), station) in posed.road_wheels().iter().zip(stations) {
                    let (z, tread) = declared[station.row];
                    let (axle, pivot) = (
                        declared_axle(station.row, z),
                        declared_pivot(side, station.row, z),
                    );
                    let arm = Vec2::new(axle.z, axle.y).distance(pivot);
                    assert!(
                        (centre.distance(pivot) - arm).abs() < 1e-6,
                        "{side:?} {pose:?} row {}: {centre} is off its arm",
                        station.row
                    );
                    if pose == Pose::Rest {
                        assert_eq!(centre, Vec2::new(axle.z, axle.y));
                    }
                    assert_eq!(station.centre, axle);
                    assert_eq!(station.tread.radius, tread);
                    assert_eq!(radius, tread + rig.model.pin_to_inner);
                }
            }
        }
        assert_eq!(Side::ALL.map(|side| rig.side_plane_x(side)), planes);
        assert_eq!(
            rig.shoe_center_offset(),
            synthetic_rig(20, 110).shoe_center_offset(),
            "the same shoe keeps its local pin-to-centre datum when track planes move"
        );
        for side in Side::ALL {
            let shift = rig.side_plane_x(side) - side.sign() * rig.model.plane_x;
            assert_eq!(
                rig.link_center_x(side),
                side.sign() * rig.model.link_center_x + shift
            );
        }
    }

    /// Across Impossible → Spring, droop stays in `[0, spring]`: the chain stops the belly without
    /// pulling wheels above rest. Impossible counts overrun even rest and yield exactly zero;
    /// Spring counts retain full static deflection without chain limitation.
    #[test]
    fn the_clamped_droop_is_never_negative() {
        let ridden = |n: usize| {
            let rig = synthetic_rig(20, n);
            let ride = (rig.ride(SuspensionParams::default())).expect("the arms reach the droop");
            (rig.link_window(&ride), ride)
        };
        let base = synthetic_rig(20, 97);
        let (window, ride) = ridden(base.link_count);
        let sprung = posed(
            base.rest.get(Side::Right),
            Pose::Droop,
            *ride.sprung.get(Side::Right),
        );
        let spring_count = (build_route(&sprung, 0.0).total() / base.pitch).ceil() as usize;

        let mut spring_limited = 0;
        for n in window.n_min.saturating_sub(1)..=spring_count + 1 {
            let (window, ride) = ridden(n);
            let (droop, spring) = (
                ride.travel(Side::Right).droop(),
                ride.sprung.get(Side::Right).droop(),
            );
            if window.limiter == DroopLimiter::Spring {
                spring_limited += 1;
                assert_eq!(droop, spring, "spring-limited n={n} hangs on its springs");
            }
            assert!(
                (0.0..=spring).contains(&droop),
                "n={n}: droop {droop} outside the springs' own {spring}"
            );
        }

        assert!(spring_limited > 0, "the sweep must reach the Spring regime");

        // Below the feasible window the loop cannot wrap even the rest pose, so the clamp bottoms at
        // exactly zero rather than going negative.
        let (short, ride) = ridden(window.n_min - 1);
        assert_eq!(short.limiter, DroopLimiter::Impossible);
        assert_eq!(ride.travel(Side::Right).droop(), 0.0);
    }

    /// Synthetic circles with the road wheels clearly the lowest, so the belly and taut perimeter
    /// track the sprung wheels.
    fn gear() -> WrapCircles {
        WrapCircles::fixture(
            (Vec2::new(-2.0, 0.6), 0.39),
            &[-1.0, 0.0, 1.0].map(|z| (Vec2::new(z, 0.4), 0.5)),
            (Vec2::new(2.0, 0.6), 0.40),
        )
    }

    /// FIXTURE DATA: each side's road wheels as a sheet declares them, `(z, contact radius)` by row.
    type Declared = [[(f32, f32); 3]; 2];
    const LEVEL: Declared = [[(-1.0, 0.4), (0.0, 0.4), (1.0, 0.4)]; 2];
    const UNEQUAL: Declared = [
        [(1.0, 0.32), (-1.0, 0.47), (0.0, 0.40)],
        [(0.0, 0.45), (1.0, 0.36), (-1.0, 0.41)],
    ];
    /// FIXTURE DATA: mirrored pin planes, left then right (m).
    const PLANES: [f32; 2] = [-1.3, 1.3];

    fn synthetic_rig(teeth: u32, link_count: usize) -> RigGeom {
        synthetic(teeth, link_count, LEVEL, 0.6, PLANES)
    }

    /// FIXTURE DATA: the axle of a declared wheel, its lateral place telling the rows apart.
    fn declared_axle(row: usize, z: f32) -> Vec3 {
        Vec3::new(1.30 + 0.01 * row as f32, 0.40, z)
    }

    /// FIXTURE DATA: a declared wheel's arm turns about a point 1 m from its axle, behind it on the
    /// left side and ahead of it on the right, its height telling the rows apart.
    fn declared_pivot(side: Side, row: usize, z: f32) -> Vec2 {
        Vec2::new(z - side.sign(), 0.60 + 0.01 * row as f32)
    }

    /// Synthetic measurements and construction through production [`RigGeom::assemble`], without a
    /// glb read: the road wheels, the end axles' height (m) and the pin planes vary by fixture.
    fn synthetic(
        teeth: u32,
        link_count: usize,
        declared: Declared,
        end_y: f32,
        [left_plane, right_plane]: [f32; 2],
    ) -> RigGeom {
        let model = DerivedModel {
            pins: crate::track::marker_model::ShoePins {
                start: Vec3::Z * 0.065,
                end: Vec3::NEG_Z * 0.065,
            },
            pitch: 0.13,
            pin_to_inner: 0.025,
            pin_to_outer: 0.030,
            plane_x: 1.30,
            // FIXTURE: an ASYMMETRIC shoe, 0.72 wide, centred 0.02 outboard of the pin
            // plane. Anything that reconstructs the edges as `plane_x ± width/2` gets caught.
            width: 0.72,
            lateral_min: 0.96,
            lateral_max: 1.68,
            link_center_x: 1.32,
            mass: 57_000.0,
        };
        let sprocket = derive::sprocket_pitch_radius(model.pitch, teeth);
        let gear = Side::ALL.map(|side| {
            let stations = (declared[side.index()].into_iter().enumerate())
                .map(|(row, (z, radius))| RoadStation {
                    row,
                    centre: declared_axle(row, z),
                    pivot: declared_pivot(side, row, z),
                    tread: crate::spec::WheelTread {
                        radius,
                        spans: vec![(-0.1, 0.1)],
                    },
                })
                .collect();
            side_gear(
                &model,
                (Vec2::new(-2.0, end_y), sprocket),
                (Vec2::new(2.0, end_y), 0.4 + model.pin_to_inner),
                stations,
            )
            .expect("the fixture's end wheels stand at its ends")
        });
        RigGeom::assemble(
            model,
            PerSide(gear),
            PerSide::new(left_plane, right_plane),
            40.0_f32.to_radians(),
            teeth,
            link_count,
        )
    }

    /// The game and sandbox must refuse a loop outside the measured rig's domain before any
    /// body uses it. FIXTURE DATA: synthetic geometry, with a loop too short, one too long and a
    /// spring requesting less than the solver's minimum travel. Mutants accepting the short loop or
    /// the stiff spring reach play with an invented rigid support pad; one accepting the long loop
    /// draws and rides a belt shorter than its links.
    #[test]
    fn authored_loops_and_suspension_must_support_the_contact_law() {
        let valid = synthetic_rig(20, 85);
        let ride = (valid.admit(SuspensionParams::default())).expect("the fixture is feasible");
        let short = synthetic_rig(20, 3);
        assert!(matches!(
            short.admit(SuspensionParams::default()),
            Err(RigFault::ShortLoop { .. })
        ));
        let most = valid.link_window(&ride).n_max;
        for links in valid.link_count..=most {
            let rig = synthetic_rig(20, links);
            let built = build_route(rig.rest.get(Side::Right), rig.belt_len()).total();
            assert!(
                rig.belt_len() - built <= LOOP_CLOSURE_SHARE * rig.belt_len(),
                "{links} links build a {built} m loop of a {} m belt",
                rig.belt_len()
            );
            rig.admit(SuspensionParams::default())
                .expect("the return run takes up the slack of every count in the window");
        }
        let long = synthetic_rig(20, most + 1);
        let built = build_route(long.rest.get(Side::Right), long.belt_len()).total();
        assert!(
            long.belt_len() - built > LOOP_CLOSURE_SHARE * long.belt_len(),
            "the window ends short: {} links still build a {built} m loop",
            long.link_count
        );
        let message = long
            .admit(SuspensionParams::default())
            .expect_err("one link more is slack the return run cannot take up")
            .to_string();
        for part in ["track.link_count", &format!("at most {most} links")] {
            assert!(message.contains(part), "{part}: {message}");
        }
        let stiff = SuspensionParams {
            ride_frequency: 100.0,
            ..SuspensionParams::default()
        };
        assert!(matches!(
            valid.admit(stiff),
            Err(RigFault::InsufficientTravel { .. })
        ));
    }

    /// Synthetic demand coverage and radius/angle relations; shipped authored supply meets demand
    /// in [`the_authored_hinge_clears_every_wrap_the_running_gear_demands`].
    #[test]
    fn wrap_demands_cover_every_circle_and_the_tightest_one_wins() {
        let rig = synthetic_rig(20, 97);
        let demands = rig.wrap_demands(Side::Right);
        // One per circle, in route order.
        assert_eq!(
            demands.iter().map(|d| d.role).collect::<Vec<_>>(),
            [
                WrapRole::End(EndWheel::Sprocket),
                WrapRole::RoadWheel(0),
                WrapRole::RoadWheel(1),
                WrapRole::RoadWheel(2),
                WrapRole::End(EndWheel::Idler),
            ]
        );

        // Sprocket, seen two ways: its pin circle is chord-exact from the tooth count, so the wrap
        // it demands is exactly one tooth pitch — τ/teeth — with the radius cancelling out.
        let per_tooth = std::f32::consts::TAU / rig.teeth as f32;
        assert!((demands[0].joint_angle - per_tooth).abs() < 1e-5);

        // Smaller circles demand tighter folds: shrinking a wheel must increase demand.
        let worst = rig.worst_wrap_demand(Side::Right);
        let smallest = demands
            .iter()
            .min_by(|a, b| a.pin_radius.total_cmp(&b.pin_radius))
            .unwrap();
        assert_eq!(worst.role, smallest.role);
        assert!(demands.iter().all(|d| d.joint_angle <= worst.joint_angle));

        // Fewer teeth = smaller sprocket = a tighter wrap, and the demand follows the geometry
        // rather than a stored number.
        let coarse = synthetic_rig(12, rig.link_count);
        assert!(coarse.wrap_demands(Side::Right)[0].joint_angle > demands[0].joint_angle);
    }

    /// Usable articulation is the authored supply, including connector clearance. The asset
    /// gate must accept a joint slightly above its tightest demand and refuse one below it;
    /// adding a fixed multiplicative margin would reject the valid fixture.
    #[test]
    fn usable_articulation_is_compared_directly_with_each_wrap_demand() {
        let params = SuspensionParams::default();
        let mut rig = synthetic_rig(20, 85);
        let demand = rig.worst_wrap_demand(Side::Right).joint_angle;
        rig.inward_articulation = demand * 1.01; // DERIVED fixture: just above the required travel.
        rig.admit(params)
            .expect("the usable articulation clears every demanded wrap");
        rig.inward_articulation = demand * 0.99; // DERIVED fixture: just below the required travel.
        assert!(matches!(
            rig.admit(params),
            Err(RigFault::Articulation { .. })
        ));
    }

    /// Width's ONLY structural job: placing the three grip columns. They must land on the shoe's
    /// true faces and its own centre — not on the pin plane ± half a width — and they must mirror.
    #[test]
    fn grip_columns_sit_on_the_true_shoe_faces_not_the_pin_plane() {
        let rig = synthetic_rig(20, 97);
        let m = &rig.model;
        let right = rig.grip_columns(Side::Right);
        assert_eq!(
            right.map(|(x, _)| x),
            [m.lateral_min, m.link_center_x, m.lateral_max]
        );
        // The symmetric construction would have put them here — 20 mm out on BOTH edges.
        assert!((right[0].0 - (rig.plane_x - m.width / 2.0)).abs() > 0.019);
        assert!((right[2].0 - (rig.plane_x + m.width / 2.0)).abs() > 0.019);
        // The span is still exactly the width, and the centre is still the mid of the faces.
        assert!((right[2].0 - right[0].0 - m.width).abs() < 1e-6);
        assert!(((right[0].0 + right[2].0) * 0.5 - right[1].0).abs() < 1e-6);

        // Left mirrors the right, keeping the inboard→outboard order (so index 0 is the inboard
        // edge on both sides — |x| grows across the array).
        let left = rig.grip_columns(Side::Left);
        assert_eq!(left.map(|(x, _)| x), right.map(|(x, _)| -x));
        assert!(left[0].0.abs() < left[2].0.abs());

        // Weights are a property of the strip's shape, so the asymmetry leaves them alone.
        let total: f32 = right.iter().map(|(_, w)| w).sum();
        assert!((total - 1.0).abs() < 1e-6);
        assert_eq!(right[0].1, right[2].1);

        // The offset form is the same columns relative to the side's median plane — and the middle
        // offset is the shoe's outboard bias, not zero.
        for side in [Side::Left, Side::Right] {
            let median_x = side.plane_x(rig.plane_x);
            let cols = rig.grip_columns(side);
            for (i, (offset, w)) in rig.grip_column_offsets(side).into_iter().enumerate() {
                assert!((median_x + offset - cols[i].0).abs() < 1e-6);
                assert_eq!(w, cols[i].1);
            }
        }
        assert!(rig.grip_column_offsets(Side::Right)[1].0 > 0.01);
        assert!(rig.grip_column_offsets(Side::Left)[1].0 < -0.01);

        // Rendering datum: the shoe's centre, NOT the pin plane the route lives in.
        assert_eq!(rig.link_center_x(Side::Right), m.link_center_x);
        assert!((rig.link_center_x(Side::Right) - rig.plane_x).abs() > 0.01);
    }

    /// Least signed distance from `p` into a CLOSED CCW convex polygon (last vertex == first): the
    /// min over edges of the left-normal projection. Positive = strictly inside, ~0 = on an edge,
    /// negative = outside by that much. The shared instrument for the convexity/enclosure tests.
    fn inset(poly: &[Vec2], p: Vec2) -> f32 {
        let ring = &poly[..poly.len() - 1];
        (0..ring.len())
            .map(|i| {
                let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
                let e = b - a;
                (b - a).perp_dot(p - a) / e.length().max(1e-9)
            })
            .fold(f32::INFINITY, f32::min)
    }

    /// Dropping an extreme vertex dents the extruded hard stop by its arc sagitta. Fixture: convex
    /// pentagon with a lone rightmost apex and lower neighbour just left; sharing the lower chain's
    /// buffer lets the upper chain pop that apex.
    #[test]
    fn the_convex_hull_keeps_a_lone_extreme_apex() {
        let pts = vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(0.0, 1.0),
            Vec2::new(0.9, 0.0),
            Vec2::new(0.89, 1.0),
            Vec2::new(1.0, 0.5),
        ];
        let hull = convex_hull_ccw(pts.clone());
        assert_eq!(
            hull.len(),
            pts.len() + 1,
            "every point is a vertex, closed: {hull:?}"
        );
        for p in pts {
            assert!(
                inset(&hull, p) >= -1e-6,
                "{p} lies outside the hull {hull:?}"
            );
        }
    }

    /// The hard-stop collider requires a closed convex wrap. Normalising turns by edge lengths
    /// makes tolerance angular; DERIVED: 10 chords per `build_route` arc can leave sub-degree right
    /// turns at nearly collinear seams. Positive signed area verifies CCW winding.
    #[test]
    fn the_hard_stop_wrap_is_convex_and_closed() {
        let rig = fixture_rig();
        let ride = fixture_ride();
        for side in [Side::Left, Side::Right] {
            let poly = rig.hard_stop_polyline(side, &ride);
            assert!(poly.len() >= 4, "{side:?}: a wrap needs real extent");
            assert_eq!(
                poly.first(),
                poly.last(),
                "{side:?}: the wrap must close (first == last)"
            );

            let ring = &poly[..poly.len() - 1];
            let n = ring.len();
            let mut area = 0.0;
            for i in 0..n {
                let (a, b, c) = (ring[i], ring[(i + 1) % n], ring[(i + 2) % n]);
                area += a.perp_dot(b);
                let (e0, e1) = (b - a, c - b);
                // sin(turn): ≥ 0 for a left (convex) turn. Tolerance ≈ 1.7° of seam round-off.
                let sin_turn = e0.perp_dot(e1) / (e0.length() * e1.length()).max(1e-9);
                assert!(
                    sin_turn >= -0.03,
                    "{side:?}: non-convex turn at vertex {i} (sin {sin_turn})",
                );
            }
            assert!(area > 0.0, "{side:?}: the wrap must wind CCW (area {area})");
        }
    }

    /// The rigid stop follows the lowest compressed outer circle, whether a roadwheel or fixed
    /// gear limits it. A fixture requiring roadwheel limitation from every tank would reject
    /// valid drive-wheel-limited construction; the collider's consumers rely only on enclosure.
    #[test]
    fn the_hard_stop_belly_obeys_both_suspension_limiting_regimes() {
        let road_limited = synthetic_rig(20, 110);
        let fixed_limited = synthetic(20, 110, LEVEL, -0.2, PLANES); // Fixture end-axle height (m).
        for rig in [&road_limited, &fixed_limited] {
            for side in Side::ALL {
                let rest = rig.rest.get(side);
                for bump in [0.01, 0.5] {
                    // Fixture compression strokes (m), across the handoff.
                    let ride = (rig.ride(SuspensionParams {
                        bump_stop: bump,
                        ..SuspensionParams::default()
                    }))
                    .expect("the fixture's arms reach both strokes");
                    let expected = rest
                        .roles()
                        .map(|(role, (centre, radius))| {
                            let travel = match role {
                                WrapRole::RoadWheel(_) => bump,
                                WrapRole::End(_) => 0.0,
                            };
                            centre.y + travel - (radius + rig.model.pin_to_outer)
                        })
                        .fold(f32::INFINITY, f32::min);
                    // DERIVED worst chord sagitta: any wrap arc is at most a full revolution.
                    let max_radius = rest
                        .iter()
                        .map(|(_, radius)| radius + rig.model.pin_to_outer)
                        .fold(0.0, f32::max);
                    let half_segment =
                        std::f32::consts::PI / super::super::route::ARC_SEGMENTS as f32;
                    let sagitta = max_radius * (1.0 - half_segment.cos());
                    let actual = rig
                        .hard_stop_polyline(side, &ride)
                        .iter()
                        .map(|point| point.y)
                        .fold(f32::INFINITY, f32::min);
                    assert!(
                        actual >= expected - 1e-5 && actual <= expected + sagitta + 1e-5,
                        "the compressed outer circle envelope bounds the stop independently of route sampling"
                    );
                }
            }
        }
    }

    /// Bottoming must enclose every compressed outer shoe circle within arc-chord sagitta, a wheel
    /// standing above the end wheels included: there the return run lies on it.
    /// DERIVED: `build_route` uses 10 chords per arc, cutting inside smooth circles most at wide-sweep
    /// end arcs. The collider re-hulls these points, so its boundary is convex regardless.
    /// FIXTURE: the shipped gear, and one whose road wheels stand above its end wheels at rest.
    #[test]
    fn the_hard_stop_wrap_encloses_every_compression_circle() {
        let tall = LEVEL.map(|side| side.map(|(z, _)| (z, 0.7)));
        let tall = synthetic(20, 110, tall, 0.6, PLANES);
        let ride = (tall.ride(SuspensionParams::default())).expect("the fixture's arms reach it");
        for (rig, ride, side) in [(fixture_rig(), fixture_ride()), (tall, ride)]
            .iter()
            .flat_map(|(rig, ride)| Side::ALL.map(|side| (rig, ride, side)))
        {
            let outer_offset = rig.model.pin_to_outer;
            let poly = rig.hard_stop_polyline(side, ride);
            let circles = rig.circles(side, Pose::Compression, ride);
            // Chord sagitta bound: a wrap arc sweeps at most ~1.25π (an end circle wrapping its
            // outer end) over `route::ARC_SEGMENTS` segments — the production constant, so the
            // bound cannot drift from the discretisation it is bounding.
            let max_r = circles
                .iter()
                .map(|&(_, r)| r + outer_offset)
                .fold(0.0_f32, f32::max);
            let half_segment =
                1.25 * std::f32::consts::PI / (2.0 * crate::track::route::ARC_SEGMENTS as f32);
            let sagitta = max_r * (1.0 - half_segment.cos());
            for &(c, r) in circles.iter() {
                for k in 0..96 {
                    let dir = Vec2::from_angle(std::f32::consts::TAU * k as f32 / 96.0);
                    let inset_d = inset(&poly, c + (r + outer_offset) * dir);
                    assert!(
                        inset_d >= -sagitta - 1e-4,
                        "{side:?}: outer circle escaped past the arc sagitta (inset {inset_d}, \
                         sagitta {sagitta})",
                    );
                }
            }
        }
    }

    /// The springs' own travel of [`gear`] on `params`.
    fn sprung(params: &SuspensionParams) -> Travel {
        let droop = derive::static_deflection(params.ride_frequency);
        (gear().travel(droop, params.bump_stop)).expect("the fixture's arms reach its travel")
    }

    fn perimeter(pose: Pose, travel: Travel) -> f32 {
        let route = build_route(&posed(&gear(), pose, travel), 0.0);
        assert!(
            route.pts.iter().all(|p| p.x.is_finite() && p.y.is_finite()),
            "route must be finite"
        );
        route.total()
    }

    #[test]
    fn droop_drops_and_compression_lifts_the_belly() {
        let p = SuspensionParams::default();
        let belly = |pose| {
            build_route(&posed(&gear(), pose, sprung(&p)), 0.0)
                .pts
                .iter()
                .map(|q| q.y)
                .fold(f32::INFINITY, f32::min)
        };
        let (rest, droop, comp) = (
            belly(Pose::Rest),
            belly(Pose::Droop),
            belly(Pose::Compression),
        );
        assert!(droop < rest, "droop {droop} should sit below rest {rest}");
        assert!(
            comp > rest,
            "compression {comp} should sit above rest {rest}"
        );
        // The droop stroke is exactly the static deflection the wheels dropped by.
        let expected = derive::static_deflection(p.ride_frequency);
        assert!((rest - droop - expected).abs() < 1e-4);
    }

    #[test]
    fn window_classifies_the_three_regimes() {
        let travel = sprung(&SuspensionParams::default());
        let (p_min, p_rest, p_droop) = (
            perimeter(Pose::Compression, travel),
            perimeter(Pose::Rest, travel),
            perimeter(Pose::Droop, travel),
        );
        let pitch = 0.13;
        let w = |n: usize| window_of(&gear(), pitch, n, travel);

        // Too few links to wrap even the tightest hull: no reachable pose.
        let short = w((p_min / pitch).floor() as usize - 1);
        assert_eq!(short.limiter, DroopLimiter::Impossible);
        // Inside the window: the chain goes taut mid-travel and limits the droop.
        let mid = w((0.5 * (p_min + p_droop) / pitch).round() as usize);
        assert_eq!(mid.limiter, DroopLimiter::Chain);
        // Long enough to wrap the fully-drooped hull: the springs stop it first, slack remains.
        let long = w((p_droop / pitch).ceil() as usize + 1);
        assert_eq!(long.limiter, DroopLimiter::Spring);

        // The reported counts bracket the window, and `n_min` is exactly the first feasible count.
        assert!(mid.n_min <= mid.n_droop);
        assert_eq!(w(mid.n_min).limiter, DroopLimiter::Chain);
        assert_eq!(w(mid.n_min - 1).limiter, DroopLimiter::Impossible);
        // Slack at rest is the loop's excess over the rest wrap — negative below it.
        assert!((mid.slack_rest - (mid.n as f32 * pitch - p_rest)).abs() < 1e-4);
        assert!(short.slack_rest < 0.0);
        assert!(long.slack_rest > 0.0);
    }
}
