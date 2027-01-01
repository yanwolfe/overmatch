//! The dust and mud on a shown tank: what it takes up from the ground it drives on, in that ground's
//! colour, and how that dries. View only: each client dirties the tanks it shows by itself, and two of them
//! agree again after some three times `Pace::lost_m`, for the ground alone says where it ends. Design:
//! `.agents/docs/design/tank-surfaces.md`.
//!
//! - [`Dirt`] goes on a tank with its scene (`kind::look::show_scenes`), as its livery starts it.
//! - [`take_up`] moves it as the belts run, on a battlefield; what the painted ground gives is asked in one
//!   place, [`crate::terrain_blend::soil`], and crushed rubble gives what its own ground type does.
//! - `crate::contact_shade` writes it and the kind's [`gear`] into the tank's record, and
//!   `assets/shaders/tank_dirt.wesl` draws both on the tank's surfaces and belts: where dirt lies follows
//!   from how much there is, how near the belts are and how open the place is.

use std::collections::HashMap;

use bevy::prelude::*;
use bevy::render::render_resource::ShaderType;
use serde::Deserialize;

use crate::fill::ShownFill;
use crate::ground_types::GroundTypes;
use crate::kind::Kind;
use crate::provenance::Sourced;
use crate::tank_surface::{positive, share};
use crate::terrain_blend::{Soil, soil};
use crate::track::side::Side;
use crate::track::sim::TrackDrive;
use crate::track_prints::PrintDepths;

/// How fast dirt comes, goes and dries, and how much of the wet mud on a tank has.
#[derive(Resource, Deserialize)]
#[serde(deny_unknown_fields)]
struct Pace {
    gained_m: Sourced<f32>,
    lost_m: Sourced<f32>,
    dries_s: Sourced<f32>,
    dried: Sourced<f32>,
}

impl Pace {
    /// The shipped file. Panics on one that does not load: required, in-repo data (ADR-0011).
    fn shipped() -> Self {
        const PATH: &str = "assets/materials/dirt.ron";
        let text = include_str!("../assets/materials/dirt.ron");
        let read = || -> Result<Self, String> {
            let pace: Self = crate::provenance::from_shipped_str(PATH, text)?;
            positive("gained_m", pace.gained_m.0)?;
            positive("lost_m", pace.lost_m.0)?;
            positive("dries_s", pace.dries_s.0)?;
            share("dried", pace.dried.0)?;
            Ok(pace)
        };
        read().unwrap_or_else(|error| panic!("{PATH}: {error}"))
    }
}

/// What lies on a shown tank.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub(crate) struct Dirt {
    soil: Soil,
    /// How much of `soil.mud` is still wet, never more than there is.
    water: f32,
}

impl Dirt {
    /// What a tank of `kind` comes with.
    pub(crate) fn of(kind: &Kind) -> Self {
        Self {
            soil: kind.livery().dirt,
            water: 0.0,
        }
    }

    /// This dirt with `share` of its mud wet.
    #[cfg(test)]
    pub(crate) fn soaked(self, share: f32) -> Self {
        Self {
            water: self.soil.mud.w * share,
            ..self
        }
    }

    /// This dirt after its tank ran `metres` of belt over ground that gives `ground`, in `seconds`.
    fn after(self, ground: &Soil, metres: f32, seconds: f32, pace: &Pace) -> Self {
        let moved = |now: f32, then: f32| {
            let over = if then > now {
                pace.gained_m.0
            } else {
                pace.lost_m.0
            };
            1.0 - (-metres / over).exp()
        };
        let Soil { dust, mud, wet_mud } = self.soil;
        let of_mud = moved(mud.w, ground.mud.w);
        Self {
            soil: Soil {
                dust: dust.lerp(ground.dust, moved(dust.w, ground.dust.w)),
                mud: mud.lerp(ground.mud, of_mud),
                wet_mud: wet_mud.lerp(ground.wet_mud, of_mud),
            },
            // At a pace of its own: fresh mud wets a tank whose dry mud is falling off.
            water: self
                .water
                .lerp(ground.mud.w, moved(self.water, ground.mud.w))
                * (-seconds / pace.dries_s.0).exp(),
        }
    }

    /// The share of its mud that is wet. Resolution: in steps no eye tells apart, so that the record of a
    /// tank that stands and dries is written now and then and not every frame.
    fn wet(&self) -> f32 {
        const STEPS: f32 = 255.0;
        if self.soil.mud.w > 0.0 {
            (self.water / self.soil.mud.w * STEPS).round() / STEPS
        } else {
            0.0
        }
    }

    /// Its dust, its mud and its wet mud as the shader reads them: rgb the soil's own colour, dry and then
    /// wet, a how much of it there is, and of the wet mud the share of the mud that is.
    pub(crate) fn lies(&self) -> [Vec4; 3] {
        let Soil { dust, mud, wet_mud } = self.soil;
        let own = |soil: Vec3, much: f32| if much > 0.0 { soil / much } else { Vec3::ZERO };
        [
            own(dust.xyz(), dust.w).extend(dust.w),
            own(mud.xyz(), mud.w).extend(mud.w),
            own(wet_mud, mud.w).extend(self.wet()),
        ]
    }
}

/// Mounted by `kind::look::plugin`, whose tanks it dirties. A tank in the Garage has no [`TrackDrive`] and
/// a sandbox no painted ground, so a tank there stays as it came.
pub(crate) fn plugin(app: &mut App) {
    app.insert_resource(Pace::shipped())
        .init_resource::<ShownFill>();
    app.add_systems(Update, take_up.run_if(resource_exists::<PrintDepths>));
}

fn take_up(
    table: Res<GroundTypes>,
    painted: Res<PrintDepths>,
    rubble: Res<ShownFill>,
    pace: Res<Pace>,
    time: Res<Time>,
    mut tanks: Query<(&TrackDrive, &GlobalTransform, &mut Dirt)>,
) {
    let seconds = time.delta_secs();
    for (belts, stands, mut dirt) in &mut tanks {
        let [left, right] = belts.sides.map(|side| side.speed.abs());
        let at = stands.translation().xz();
        let ground = if rubble.0.facet(at).is_some() {
            // It stood in a wall until now, so none of it lies wet.
            Soil::of(table.get(&table.rubble.value), 0.0)
        } else {
            soil(&table, &painted, at)
        };
        let after = dirt.after(&ground, left.max(right) * seconds, seconds, &pace);
        dirt.set_if_neq(after);
    }
}

/// Resolution: corners the shader keeps of a belt's line. MEASURED against the whole line on both tanks: the
/// reach of what the belts throw is off by 0.02 of 1 on average, by 0.22 at worst.
const CORNERS: usize = 8;

/// Where a kind's belts lie at rest, in the hull's frame, m, as `Gear` in `assets/shaders/contact.wesl` says
/// of each number.
#[derive(ShaderType, Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Gear {
    turret: Vec3,
    middle_z: f32,
    line: [Vec4; CORNERS / 2],
    middle_x: f32,
    half_width: f32,
    top: f32,
    half_length: f32,
    outer: f32,
    inner: f32,
    ground: f32,
    dried: f32,
}

/// The belts of `kind`. One side stands for both: a side's wheels stand a few centimetres off the other's.
pub(crate) fn gear(kind: &Kind) -> Gear {
    let (sheet, nodes) = (kind.sheet(), kind.body().geometry());
    let turret = nodes.nodes[nodes.by_name[&sheet.turret.node]].root_position;
    let running = kind.running_gear();
    let (rig, line) = (running.geometry(), running.rest_line(Side::Right));
    let (low, high) = (line.iter()).fold((Vec2::MAX, Vec2::MIN), |(low, high), &corner| {
        (low.min(corner), high.max(corner))
    });
    let shoe = &rig.model;
    let corners = cut_to(line);
    let pair = |nth: usize| {
        let ([a, b], _) = corners[nth * 2..]
            .split_first_chunk()
            .expect("the corners come in pairs");
        Vec4::new(a.x, a.y, b.x, b.y)
    };
    Gear {
        turret,
        middle_z: low.midpoint(high).x,
        line: std::array::from_fn(pair),
        middle_x: shoe.link_center_x,
        half_width: shoe.width / 2.0,
        top: high.y,
        half_length: (high.x - low.x) / 2.0,
        outer: shoe.pin_to_outer,
        inner: shoe.pin_to_inner,
        ground: -rig.hull_rest_y,
        dried: Pace::shipped().dried.0,
    }
}

/// The closed `line` cut to its [`CORNERS`] that say most: the corner that spans the smallest triangle with
/// its neighbours goes first.
fn cut_to(line: &[Vec2]) -> [Vec2; CORNERS] {
    let mut corners = line[1..].to_vec(); // The first is the last again.
    while corners.len() > CORNERS {
        let count = corners.len();
        let spans = |nth: usize| {
            let (before, after) = (
                corners[(nth + count - 1) % count],
                corners[(nth + 1) % count],
            );
            (corners[nth] - before).perp_dot(after - before).abs()
        };
        let least = (0..count).min_by(|&a, &b| spans(a).total_cmp(&spans(b)));
        corners.remove(least.expect("there are corners left"));
    }
    corners
        .try_into()
        .expect("a belt wraps its wheels in arcs of many corners")
}

/// What turns on a tank of `kind`, by its node: its hub in the hull's frame and the radius its belt runs
/// on, m.
pub(crate) fn wheels(kind: &Kind) -> HashMap<&str, Vec4> {
    let (sheet, geometry) = (kind.sheet(), kind.body().geometry());
    let rig = kind.running_gear().geometry();
    let (sprocket, idler) = (&sheet.track.sprocket.nodes, &sheet.track.idler.nodes);
    let mut wheels = HashMap::new();
    let mut add = |node, pins: f32| {
        let hub = geometry.nodes[geometry.by_name[node]].root_position;
        wheels.insert(node, hub.extend(pins - rig.model.pin_to_inner));
    };
    for (side, circles) in rig.rest.iter() {
        for (nodes, (_, pins)) in [(sprocket, circles.sprocket()), (idler, circles.idler())] {
            add([&*nodes.left, &*nodes.right][side.index()], pins);
        }
        for (station, &(_, pins)) in rig.stations.get(side).iter().zip(circles.road_wheels()) {
            add(&*sheet.roadwheels[station.row].node, pins);
        }
    }
    wheels
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bevy::time::TimeUpdateStrategy;

    use super::*;
    use crate::track::sim::TrackDriveSide;

    /// A ground that gives `dust` and `mud`, of two colours.
    fn gives(dust: f32, mud: f32) -> Soil {
        Soil {
            dust: Vec4::new(0.4, 0.3, 0.2, 1.0) * dust,
            mud: Vec4::new(0.1, 0.2, 0.3, 1.0) * mud,
            wet_mud: Vec3::new(0.05, 0.05, 0.1) * mud,
        }
    }

    fn far(dirt: Dirt, other: Dirt) -> f32 {
        let (one, two) = (dirt.soil, other.soil);
        (one.dust.distance(two.dust) + one.mud.distance(two.mud))
            .max((dirt.water - other.water).abs())
            .max(one.wet_mud.distance(two.wet_mud))
    }

    /// THE GROUND ALONE SAYS HOW DIRTY A TANK ENDS, in that ground's colour and at any frame rate: each
    /// client dirties the tanks it shows by itself, so one that met a tank late, or draws slowly, would
    /// else show another tank than its neighbour for good. Mutants: a share of the metres in place of
    /// their exponent, which counts frames; the colour of the first ground kept; water that comes at the
    /// pace the mud goes.
    #[test]
    fn two_clients_end_with_one_dirt() {
        let pace = Pace::shipped();
        let clean = Dirt {
            soil: gives(0.0, 0.0),
            water: 0.0,
        };
        let filthy = Dirt {
            soil: gives(1.0, 1.0),
            water: 1.0,
        };
        let ground = gives(0.6, 0.3);
        let drive = |mut dirt: Dirt, frames: usize, metres: f32| {
            for _ in 0..frames {
                let step = metres / frames as f32;
                dirt = dirt.after(&ground, step, step / 10.0, &pace);
            }
            dirt
        };
        let long = pace.lost_m.0 * 8.0;
        let (late, early) = (drive(clean, 500, long), drive(filthy, 500, long));
        assert!(far(late, early) < 0.01, "{late:?} {early:?}");
        assert!(late.soil.dust.distance(ground.dust) < 0.01, "{late:?}");
        assert!(late.soil.mud.distance(ground.mud) < 0.01, "{late:?}");
        let short = pace.gained_m.0;
        let (slow, fast) = (drive(clean, 20, short), drive(clean, 2000, short));
        assert!(far(slow, fast) < 0.01, "{slow:?} {fast:?}");
    }

    /// A TANK THAT DRIVES GETS DIRTY, either way, and one that stands does not: the plugin alone tells the
    /// two apart. On crushed rubble it is with what the rubble gives, not with the mud under it. Mutants:
    /// the system left out; the speed's sign kept, which cleans a tank as it backs; the painted ground
    /// asked wherever the tank stands.
    #[test]
    fn a_tank_that_drives_gets_dirty_and_one_that_stands_does_not() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, plugin));
        app.insert_resource(GroundTypes::load_shipped());
        // Fixture: soft ground everywhere, a quarter of a second a frame.
        app.insert_resource(PrintDepths::painted_everywhere(Vec3::Z));
        app.insert_resource(ShownFill(crate::fill::Surface::specimen()));
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            250,
        )));
        let clean = Dirt {
            soil: gives(0.0, 0.0),
            water: 0.0,
        };
        // Fixture: a metre off the rubble's one cell, and on it.
        let [off, on] = [1.0, 0.1].map(|at| GlobalTransform::from_xyz(at, 0.0, at));
        let tanks = [(0.0, off), (8.0, off), (-8.0, off), (8.0, on)];
        let [stood, drove, backed, crossed] = tanks.map(|(speed, stands)| {
            let side = TrackDriveSide { speed, phase: 0.0 };
            let belts = TrackDrive { sides: [side; 2] };
            app.world_mut().spawn((belts, stands, clean)).id()
        });
        for _ in 0..10 {
            app.update();
        }
        let dirt = |tank| *app.world().get::<Dirt>(tank).expect("it was given");
        assert_eq!(dirt(stood), clean);
        assert!(dirt(drove).soil.mud.w > 0.05, "{:?}", dirt(drove));
        assert_eq!(dirt(backed), dirt(drove));
        assert!(
            dirt(crossed).soil.mud.w < 0.5 * dirt(drove).soil.mud.w,
            "{:?}",
            dirt(crossed)
        );
        assert!(dirt(crossed).soil.dust.w > 0.05, "{:?}", dirt(crossed));
    }

    /// MUD DRIES WHERE THE TANK STANDS and dirt does not come or go there, and no more of the mud is wet
    /// than there is: the shader reads the share. The colours of wet and dry soil keep their places meanwhile.
    /// Mutants: water that stays when its mud falls off; the wet colour moved at the dust's pace.
    #[test]
    fn mud_dries_and_stays() {
        let pace = Pace::shipped();
        let clean = Dirt {
            soil: gives(0.0, 0.0),
            water: 0.0,
        };
        assert_eq!(clean.wet(), 0.0);
        let mut dirt = clean;
        for ground in [gives(0.1, 0.8), gives(0.9, 0.1), gives(0.0, 0.0)] {
            for _ in 0..100 {
                dirt = dirt.after(&ground, 1.0, 0.1, &pace);
                assert!((0.0..=1.0 + 1e-5).contains(&dirt.wet()), "{dirt:?}");
                let wet = gives(0.0, dirt.soil.mud.w).wet_mud;
                assert!(dirt.soil.wet_mud.distance(wet) < 1e-6, "{dirt:?}");
            }
        }
        let stood = dirt.after(&gives(1.0, 1.0), 0.0, pace.dries_s.0 * 10.0, &pace);
        assert_eq!(stood.soil, dirt.soil);
        assert!(
            stood.wet() < 0.001 && dirt.wet() > 0.1,
            "{dirt:?} {stood:?}"
        );
    }

    /// Every colour the shader is told is a soil's own, dry and wet, whatever the amount, and none is told
    /// where there is no dirt: a colour times its amount darkens the tank as it gets dirty, and 0 / 0 draws
    /// black. Mutant: the wet colour told as wet as the mud is, which the shader then mixes a second time.
    #[test]
    fn the_shader_is_told_the_soil_s_own_colours() {
        let near = |one: Vec4, other: Vec4| assert!(one.distance(other) < 1e-6, "{one} {other}");
        let dusty = Dirt {
            soil: gives(0.25, 0.0),
            water: 0.0,
        };
        let [dust, mud, wet_mud] = dusty.lies();
        near(dust, Vec4::new(0.4, 0.3, 0.2, 0.25));
        assert_eq!([mud, wet_mud], [Vec4::ZERO; 2]);
        for water in [0.0, 0.5] {
            let soil = gives(0.0, 0.5);
            let [_, mud, wet_mud] = Dirt { soil, water }.lies();
            near(mud, Vec4::new(0.1, 0.2, 0.3, 0.5));
            near(wet_mud, Vec4::new(0.05, 0.05, 0.1, water / 0.5));
        }
    }

    /// The corners that say most are kept: the shader takes the belt for them. Fixture: an octagon with
    /// two more corners on each side of it, closed as a rest line is. Mutant: the greatest one dropped.
    #[test]
    fn the_belt_keeps_the_corners_that_say_most() {
        let corner = |nth: usize| Vec2::from_angle(nth as f32 * std::f32::consts::FRAC_PI_4);
        let line: Vec<Vec2> = (0..CORNERS)
            .flat_map(|nth| [0.0, 0.3, 0.7].map(|way| corner(nth).lerp(corner(nth + 1), way)))
            .chain([corner(0)])
            .collect();
        let kept = cut_to(&line);
        for nth in 0..CORNERS {
            let found = kept.iter().any(|kept| kept.distance(corner(nth)) < 1e-5);
            assert!(found, "{nth} of {kept:?}");
        }
    }

    /// EVERY WHEEL KNOWS ITS HUB AND WHERE ITS BELT RUNS. The shader lays a wheel's dirt round its hub
    /// as if it stood on the ground, so a road wheel at rest must: on its shoe, and that on the ground.
    /// Mutants: the pins' radius for the tread's, another wheel's node.
    #[test]
    fn a_road_wheel_stands_on_its_shoe_on_the_ground() {
        for kind in crate::kind::shipped_kinds() {
            let (wheels, sheet) = (wheels(kind), kind.sheet());
            assert_eq!(wheels.len(), sheet.roadwheels.len() + 4, "{}", kind.id());
            let gear = gear(kind);
            for wheel in &sheet.roadwheels {
                let hub = wheels[wheel.node.as_str()];
                let over = hub.y - gear.ground - (hub.w + gear.inner + gear.outer);
                // Believable: a wheel modelled a finger's width off its belt.
                assert!(over.abs() < 0.02, "{} {}: {over} m", kind.id(), wheel.node);
            }
        }
    }

    /// WHAT LIES ON A TANK, WHAT TAKES ITS PAINT OFF AND WHAT ROUNDS LEAVE ARE WGSL. Nothing but a client
    /// that draws tells a shader that does not compile, and every tank is then missing. The modules' own
    /// text, their imports taken out.
    #[test]
    fn the_laws_of_dirt_wear_and_marks_are_valid() {
        use wgpu::naga;

        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&crate::vfx::gpu_layout_tests::surface_laws())
        .expect("the law validates");
    }
}
