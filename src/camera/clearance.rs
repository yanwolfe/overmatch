//! What stands in the outside camera's way, and how the camera gets out of it.
//!
//! The camera stands on one path ([`Path`]), and a place on it is how far back along the look it lies (m):
//! from behind the tank straight in to [`ORBIT_BEND`], and from there on a bend down to the commander's
//! eyes, their head out of the hatch, its nearest place, 0.
//!
//! It goes to the farthest place on that path, no farther than the wheel's and before what hides the tank,
//! from which no more than [`CLEAR`] of it is hidden, and rests there until more than [`HIDDEN`] is
//! ([`Surroundings::along`]); one remembered distance follows it there ([`Room`]). The law asks of
//! nothing what it is. What holds more of the path than the camera steps past unnoticed ([`STEP_PAST`]),
//! a roof along the look or a wall met end-on, ends the path before it; in anything shorter (a post, a
//! beam, a wall crossed, its own tank) the camera only never stands ([`Met::stand`]). The ground, the
//! rubble shown on it and the map's edge have no far side, so they hold it and let it go at once, as the
//! look tips. At the commander's eyes nothing more is asked: the camera is there when it finds the tank
//! in sight from no place farther back, as under a floor that hangs just over its roof.
//!
//! A frame sweeps the ball along each [`Leg`] of the path twice, lays it against what stands at the
//! legs' ends, and looks for the tank with [`SAMPLES`] rays a look: once while it is in sight from the
//! farthest place, and at most [`LOOKS`] times, 160 rays. They meet the terrain layer; the loose pieces,
//! as they are drawn, and the tanks are hulls tested here, and the rubble is the surface shown, since a
//! net client has no colliders of theirs in that layer.

use avian3d::prelude::{Collider, SpatialQuery, SpatialQueryFilter};
use bevy::ecs::entity::EntityHashMap;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::shape::{Aabb3d, RayCast3d};

use super::{
    CLEAR_SHARE, FOLLOW_PER_S, HIDDEN_SHARE, HIDDEN_WAIT_S, ORBIT_BEND, ORBIT_FAR, STEP_PAST,
};
use crate::Layer;
use crate::construction::view::DrawnPieces;
use crate::fill::ShownFill;
use crate::kind::Kind;
use crate::tank::{CommanderView, Rig, Tank, rig_world_pose};
use crate::track::oracle::HullField;
use crate::world::{NoFarSide, rubble_met, terrain_met};

/// Resolution: how many places of the tank's picture are looked for, each standing for as much of it
/// ([`picture`]).
const SAMPLES: usize = 20;

/// How many of them may be hidden from where the camera rests, and from where it goes to.
const HIDDEN: usize = (HIDDEN_SHARE * SAMPLES as f32) as usize;
const CLEAR: usize = (CLEAR_SHARE * SAMPLES as f32) as usize;
const _: () = assert!(
    CLEAR <= HIDDEN && HIDDEN < SAMPLES,
    "assets/ui/camera.ron: clear_share, hidden_share: author shares less than the whole, the first no greater"
);

/// Resolution: how many times a frame the tank is looked for at most: from the farthest place, from where
/// the camera rests, and then by turns from before what the last look met and from halfway there. Before
/// it the camera never stands between two boards that the tank is in sight through for a moment; under a
/// floor along the path that place creeps, and halfway is the first to see the tank.
const LOOKS: usize = 8;

/// Resolution: the straight legs that stand for the bend when the ball is swept along it. DERIVED: it
/// leaves them by 1 in `4 BENT_LEGS^2` of the way from the pivot to the commander's eyes, 3 cm, and the
/// ball swept along them is larger by that.
const BENT_LEGS: usize = 4;

/// The path the camera stands on, this frame.
#[derive(Clone, Copy)]
pub(super) struct Path {
    /// The orbit's pivot, over the turret's roof.
    pub(super) pivot: Vec3,
    /// The commander's eyes ([`Surroundings::eyes`]).
    pub(super) eyes: Vec3,
    pub(super) back: Dir3,
    /// The radius (m) of the camera's own ball ([`super::eye_ball`]).
    pub(super) ball: f32,
}

impl Path {
    /// What the camera turns about and looks through from `behind` it: the pivot, which slides to the
    /// commander's eyes over the bend. It slides off at no pace, so the path has no corner there and the
    /// camera no jump in speed.
    pub(super) fn centre(&self, behind: f32) -> Vec3 {
        let bent = (1.0 - behind / ORBIT_BEND).max(0.0);
        self.pivot.lerp(self.eyes, bent * bent)
    }

    pub(super) fn at(&self, behind: f32) -> Vec3 {
        self.centre(behind) + self.back * behind
    }

    /// From how far behind its centre the camera stands beside `place`: to the first order on the bend,
    /// where its centre has gone some of the way.
    fn beside(&self, place: Vec3) -> f32 {
        let along = (place - self.pivot).dot(*self.back);
        (along - (self.centre(along) - self.pivot).dot(*self.back)).max(0.0)
    }

    /// The path's legs, from the commander's eyes out. One whose ends meet holds nothing, and is none.
    fn legs(&self) -> Vec<Leg> {
        let bent = |leg: usize| ORBIT_BEND * leg as f32 / BENT_LEGS as f32;
        let bent_ball = bent_ball(self.ball, self.pivot.distance(self.eyes));
        (0..BENT_LEGS)
            .map(|leg| ([bent(leg), bent(leg + 1)], bent_ball))
            .chain([([ORBIT_BEND, ORBIT_FAR], self.ball)])
            .filter_map(|(ends, ball)| {
                let places = ends.map(|end| self.at(end));
                let (toward, length) = Dir3::new_and_length(places[FAR] - places[NEAR]).ok()?;
                Some(Leg {
                    ends,
                    places,
                    toward,
                    length,
                    ball,
                })
            })
            .collect()
    }
}

/// The radius (m) of the ball swept along the bend for the camera's own `ball`, with the commander's eyes
/// `off` the pivot ([`BENT_LEGS`]).
fn bent_ball(ball: f32, off: f32) -> f32 {
    ball + off / (4 * BENT_LEGS * BENT_LEGS) as f32
}

/// A straight leg of the path: how far behind the camera's centre its ends lie, and where they are.
struct Leg {
    ends: [f32; 2],
    places: [Vec3; 2],
    toward: Dir3,
    length: f32,
    /// The radius (m) of the ball swept along it.
    ball: f32,
}

impl Leg {
    /// How far behind its centre the camera is once it has `gone` so far (m) along the leg, which ends
    /// where it ends.
    fn behind(&self, gone: f32) -> f32 {
        self.ends[NEAR].lerp(self.ends[FAR], (gone / self.length).clamp(0.0, 1.0))
    }
}

/// What the camera's path meets.
pub(super) struct Met {
    /// The farthest place found that the tank is in sight from.
    far: f32,
    /// The nearest stretch that holds more of the path than the camera steps past.
    wall: [f32; 2],
    /// The stretches in which the ball touches what is not in its way: what it steps past, its own tank,
    /// and the ground, from where that stops it on.
    posts: Vec<[f32; 2]>,
}

impl Met {
    /// Where the camera stands that its [`Room`] leaves at `wish`: there, or before what stands there.
    pub(super) fn stand(&self, wish: f32) -> f32 {
        before(&self.posts, wish)
    }
}

#[derive(SystemParam)]
pub(super) struct Surroundings<'w, 's> {
    spatial: SpatialQuery<'w, 's>,
    no_far_side: Query<'w, 's, (), NoFarSide>,
    rubble: Res<'w, ShownFill>,
    pieces: DrawnPieces<'w, 's>,
    tanks: Query<'w, 's, (Entity, &'static Transform, &'static Kind, &'static Rig), With<Tank>>,
    parents: Query<'w, 's, &'static ChildOf>,
    locals: Query<'w, 's, &'static Transform>,
    hulls: Local<'s, HullField>,
}

impl Surroundings<'_, '_> {
    /// The eyes of the commander of the tank `own` ([`CommanderView::eyes`]), on its turret as it is
    /// drawn, or how far the camera's `ball` comes to them from the `pivot`: a tank that lies on its
    /// turret has them under the ground. In the game's damage model a turret can be launched off its
    /// tank: then they are where it was built.
    pub(super) fn eyes(
        &mut self,
        own: Entity,
        view: &CommanderView,
        pivot: Vec3,
        ball: f32,
    ) -> Vec3 {
        let (_, at, kind, rig) = self.own(own);
        let (at, kind) = (*at, kind.share());
        let eyes = (self.on(own, rig.turret, view.eyes))
            .unwrap_or_else(|| at.transform_point(view.pivot + view.eyes));
        let Ok((toward, length)) = Dir3::new_and_length(eyes - pivot) else {
            return eyes;
        };
        let (way, ball) = (Ray3d::new(pivot, toward), bent_ball(ball, length));
        self.hulls.clear();
        push_box(&mut self.hulls, &kind, &at);
        let tank = self.hulls.stretches(pivot, *toward, length, ball);
        let ground = terrain_met(&self.spatial, ball, way, length);
        let comes = (tank.map(|[near, _]| near.max(0.0)))
            .chain(rubble_met(&self.rubble, ball, way, length))
            .chain(
                (ground.iter())
                    .filter(|hit| self.no_far_side.contains(hit.entity))
                    .map(|hit| hit.distance),
            )
            .fold(length, f32::min);
        way.get_point(comes)
    }

    /// Where the tank `own` has the place `local` on its hull.
    pub(super) fn on_hull(&self, own: Entity, local: Vec3) -> Vec3 {
        let (_, _, _, rig) = self.own(own);
        self.on(own, rig.hull, local)
            .expect("a tank's hull stays under its root with complete local transforms")
    }

    /// Where the tank `own` has the place `local` on its `node` as it is drawn; `None` for a node that
    /// hangs on it no more.
    fn on(&self, own: Entity, node: Entity, local: Vec3) -> Option<Vec3> {
        let (_, at, _, _) = self.own(own);
        let (parents, locals) = (&self.parents, &self.locals);
        let (place, turn) =
            rig_world_pose(node, own, at.translation, at.rotation, parents, locals)?;
        Some(place + turn * local)
    }

    fn own(&self, own: Entity) -> (Entity, &Transform, &Kind, &Rig) {
        (self.tanks.get(own))
            .expect("the controlled tank carries its kind, rig and pose from spawn")
    }

    /// What the `path` of the camera behind the tank `own` meets, with the `wheel` letting it go so far
    /// back, and `rests` back a place that it may keep though more is hidden from there than from where it
    /// goes to.
    pub(super) fn along(&mut self, own: Entity, path: Path, wheel: f32, rests: f32) -> Met {
        let (_, own_at, own_kind, _) = self.own(own);
        let (own_at, own_kind) = (*own_at, own_kind.share());
        let legs = path.legs();

        let terrain = SpatialQueryFilter::from_mask(Layer::Terrain);
        let mut ground = ORBIT_FAR;
        let mut things: Vec<[f32; 2]> = Vec::new();
        for leg in &legs {
            let ball = Collider::sphere(leg.ball);
            // The ball there and back: a thing's near side, and its far side.
            let mut sides: EntityHashMap<[Option<f32>; 2]> = default();
            for (side, toward) in [(NEAR, leg.toward), (FAR, -leg.toward)] {
                let from = leg.places[side];
                let behind = |gone: f32| {
                    leg.behind(if side == NEAR {
                        gone
                    } else {
                        leg.length - gone
                    })
                };
                // What the ball is in at an end is there, whatever the sweep from that end says of it.
                let (spatial, still) = (&self.spatial, Quat::IDENTITY);
                for entity in spatial.shape_intersections(&ball, from, still, &terrain) {
                    sides.entry(entity).or_default()[side] = Some(behind(0.0));
                }
                for hit in terrain_met(spatial, leg.ball, Ray3d::new(from, toward), leg.length) {
                    if side == NEAR && self.no_far_side.contains(hit.entity) {
                        ground = ground.min(behind(hit.distance));
                    }
                    (sides.entry(hit.entity).or_default()[side])
                        .get_or_insert(behind(hit.distance));
                }
            }
            // A thing with one side alone is an edge that the ball grazes: one sweep's rounding touches it
            // and the other's does not, so there is nothing of it to stand in.
            things.extend(
                (sides.iter())
                    .filter(|&(&entity, _)| !self.no_far_side.contains(entity))
                    .filter_map(|(_, &[near, far])| Some([near?, far?])),
            );
            let out = Ray3d::new(leg.places[NEAR], leg.toward);
            if let Some(gone) = rubble_met(&self.rubble, leg.ball, out, leg.length) {
                ground = ground.min(leg.behind(gone));
            }
        }

        let touched = |hulls: &HullField, stretches: &mut Vec<[f32; 2]>| {
            for leg in &legs {
                let (from, toward) = (leg.places[NEAR], *leg.toward);
                let met = hulls.stretches(from, toward, leg.length, leg.ball);
                stretches.extend(met.map(|stretch| stretch.map(|gone| leg.behind(gone))));
            }
        };
        // The own tank is never in the way, and hides nothing of itself.
        let mut own_tank = Vec::new();
        self.hulls.clear();
        push_box(&mut self.hulls, &own_kind, &own_at);
        touched(&self.hulls, &mut own_tank);
        let mut posts = joined(own_tank);
        posts.push([ground, f32::INFINITY]);

        let eye = path.at(ground);
        let middle = path.pivot.midpoint(eye);
        let reach = path.pivot.distance(eye) / 2.0 + own_kind.body().contact_radius();
        self.hulls.clear();
        self.pieces.near(middle, reach, &mut self.hulls);
        for (tank, at, kind, _) in &self.tanks {
            let near = reach + kind.body().contact_radius();
            if tank != own && at.translation.distance(middle) <= near {
                push_box(&mut self.hulls, kind, at);
            }
        }
        touched(&self.hulls, &mut things);

        let runs = joined(things);
        // In the way by its length: what holds more of the path than the camera steps past. The ball's
        // own size across does not count: the thinnest wire holds that much.
        let long = |[near, far]: &[f32; 2]| far - near > STEP_PAST + 2.0 * path.ball;
        let wall = (runs.iter().copied().find(long)).unwrap_or([ORBIT_FAR, f32::INFINITY]);
        posts.extend(
            (runs.into_iter().filter(|run| !long(run))).map(|[near, far]| {
                // What the path ends in has no far side on it.
                let ends = far >= ORBIT_FAR;
                [near, if ends { f32::INFINITY } else { far }]
            }),
        );

        let places = picture(&own_kind, &own_at, path);
        let stand = |wish: f32| before(&posts, wish);
        // Of the places hidden from `from`, where the camera has all but `most` in sight again, as what cuts
        // them off tells; `None` when no more are hidden.
        let look = |from: f32, most: usize| {
            let eye = path.at(from);
            let cut_off = places.iter().filter_map(|&place| {
                let (toward, length) = Dir3::new_and_length(eye - place).ok()?;
                let solid = (self.spatial).cast_ray(place, toward, length, true, &terrain);
                let loose = (self.hulls).stretches(place, *toward, length, 0.0);
                (solid.map(|hit| hit.distance).into_iter())
                    .chain(loose.map(|[near, _]| near.max(0.0)))
                    .chain(self.rubble.0.cast(place, *toward, length))
                    .reduce(f32::min)
                    .map(|met| path.beside(place + toward * met))
            });
            let mut cut_off: Vec<f32> = cut_off.collect();
            cut_off.sort_unstable_by(f32::total_cmp);
            cut_off.get(most).copied()
        };
        let mut far = wheel.min(wall[NEAR]);
        if let Some(cut) = look(stand(far), CLEAR) {
            let mut lost = stand(cut.min(far));
            let rests = stand(rests.min(far));
            far = look(rests, HIDDEN).map_or(rests, |_| 0.0);
            for n in 2..LOOKS {
                let from = if n % 2 == 0 {
                    lost
                } else {
                    stand(far.midpoint(lost))
                };
                if from > far {
                    match look(from, CLEAR) {
                        Some(cut) => lost = stand(cut.min(from)),
                        None => far = from,
                    }
                }
            }
        }
        Met { far, wall, posts }
    }
}

/// Push the box about a tank of `kind` that stands `at`: its hull and its turret as built, without the
/// barrel.
fn push_box(hulls: &mut HullField, kind: &Kind, at: &Transform) {
    let [low, high] = kind.body().bounds();
    let faces = Vec3::AXES
        .map(|axis| [(axis, axis.dot(high)), (-axis, -axis.dot(low))])
        .concat();
    let about = (low.midpoint(high), low.distance(high) / 2.0);
    hulls.push(&faces, about, at);
}

/// Places spread evenly over what the player looks at: the tank's outline as the camera sees it along the
/// look, and the view over it up to the pivot, which the middle of the screen passes through. Each is
/// where the sight meets the box about the tank, so that what lies on its decks is no more in the way
/// than they are; over the box, where it passes the pivot.
///
/// They stand in no rows: steps of one and two powers of 0.7549 down the sides of the picture (the R2
/// sequence, whose base solves x^3 + x^2 = 1). A thin thing hides 4 of 20 at most, whichever way it lies
/// (DERIVED), where a grid of 4 by 5 loses 5 to one upright post and 10 to two of a fence.
fn picture(kind: &Kind, at: &Transform, path: Path) -> [Vec3; SAMPLES] {
    const STEP: f32 = 0.754_877_7;
    let to_tank = at.rotation.inverse();
    let pivot = to_tank * (path.pivot - at.translation);
    // Never from under its tracks, where the ground is.
    let mut along = to_tank * -*path.back;
    along.y = along.y.min(0.0);
    let view = Transform::from_translation(pivot).looking_to(along, to_tank * Vec3::Y);

    let [low, high] = kind.body().bounds();
    let tank = Aabb3d::from_min_max(low, high);
    // In the view's own frame, as all that follows but for the box.
    let corners: [Vec3; 8] = std::array::from_fn(|n| {
        let pick = |axis: usize| [low, high][(n >> axis) & 1][axis];
        view.rotation.inverse() * (Vec3::from_array([0, 1, 2].map(pick)) - pivot)
    });
    let clear = corners.iter().map(|at| at.length()).fold(0.0, f32::max);
    let [left, right] = spread(corners.iter().map(|at| at.x));
    std::array::from_fn(|n| {
        let share = |step: f32| (0.5 + n as f32 * step).fract();
        let x = left.lerp(right, share(STEP));
        // No line from corner to corner leaves the outline, and its edge is such lines.
        let [foot, top] = spread(corners.iter().flat_map(|from| {
            (corners.iter())
                .filter(move |to| from.x <= x && x < to.x)
                .map(move |to| from.y.lerp(to.y, (x - from.x) / (to.x - from.x)))
        }));
        let y = foot.lerp(top.max(0.0), share(STEP * STEP));
        let sight = Ray3d::new(view.transform_point(Vec3::new(x, y, clear)), view.forward());
        let met = RayCast3d::from_ray(sight, 2.0 * clear).aabb_intersection_at(&tank);
        at.transform_point(sight.get_point(met.unwrap_or(clear)))
    })
}

/// The least and the greatest of `values`.
fn spread(values: impl Iterator<Item = f32>) -> [f32; 2] {
    values.fold(
        [f32::INFINITY, f32::NEG_INFINITY],
        |[least, most], value| [least.min(value), most.max(value)],
    )
}

/// The sides of a stretch, by their index in it.
const NEAR: usize = 0;
const FAR: usize = 1;

/// `stretches` joined where they meet, nearest first: a wall is as long as its pieces together.
fn joined(mut stretches: Vec<[f32; 2]>) -> Vec<[f32; 2]> {
    stretches.sort_unstable_by(|a, b| a[NEAR].total_cmp(&b[NEAR]));
    stretches.dedup_by(|next, run| {
        let meets = next[NEAR] <= run[FAR];
        if meets {
            run[FAR] = run[FAR].max(next[FAR]);
        }
        meets
    });
    stretches
}

/// The place nearest to `at` on the way in that lies in none of `posts`: the ball stands before a
/// thing, never in it, and only its [`Room`] carries it past.
fn before(posts: &[[f32; 2]], mut at: f32) -> f32 {
    while let Some([near, _]) = posts.iter().find(|[near, far]| *near < at && at < *far) {
        at = *near;
    }
    at
}

/// Where the camera rests, and the one distance that follows it there.
#[derive(Clone, Copy)]
pub(super) struct Room {
    /// The tank it was made for: another one's begins anew.
    pub(super) tank: Entity,
    pub(super) rests: f32,
    pub(super) back: f32,
    /// How long the tank has been hidden from where it rests, up to [`HIDDEN_WAIT_S`]; what flies past
    /// adds to it and takes it off again.
    hidden_s: f32,
}

impl Room {
    pub(super) fn new(tank: Entity, met: &Met) -> Self {
        Self {
            tank,
            rests: met.far,
            back: met.far,
            hidden_s: 0.0,
        }
    }

    /// `dt` seconds on, with `met` on the path: it goes farther out at once, and nearer when the tank has
    /// been hidden for the wait, so that a look swept past a wall's end moves nothing. The distance eases
    /// there; coming in, it is at once out of a wall that it stands in, which coming nearer would outrun
    /// the easing.
    pub(super) fn follow(&mut self, met: &Met, dt: f32) {
        // A post it rests before may come nearer by a hair, which hides nothing.
        let nearer = met.far < met.stand(self.rests);
        let waits = if nearer { dt } else { -dt };
        self.hidden_s = (self.hidden_s + waits).clamp(0.0, HIDDEN_WAIT_S);
        if !nearer || self.hidden_s >= HIDDEN_WAIT_S {
            self.rests = met.far;
        }
        self.back += (self.rests - self.back) * super::eased(FOLLOW_PER_S, dt);
        if self.back > self.rests {
            self.back = before(&[met.wall], self.back);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use avian3d::collider_tree::ColliderTrees;
    use bevy::camera::CameraProjection;
    use bevy::ecs::system::RunSystemOnce;
    use bevy::input::mouse::AccumulatedMouseScroll;

    use super::super::{
        AIM_HELD_FROM, ORBIT_ZOOM_SPEED, OrbitCamera, eye_ball, orbit_body, orbit_eye, orbit_pivot,
        place_orbit_camera,
    };
    use super::*;
    use crate::aim::CommittedAim;
    use crate::construction::view::drawn_box;
    use crate::fill::Surface;
    use crate::sight::SightMode;
    use crate::tank::{Controlled, TankViews};
    use crate::tests::stand_box;
    use crate::track::terrain::FieldSurface;
    use crate::view::PlayerView;

    /// Fixture: a frame (s).
    const FRAME: f32 = 1.0 / 60.0;

    /// Fixture: ample time (s) for the camera to settle.
    const SETTLED: f32 = 2.0;

    /// Fixture: a moment (s), in which the camera has come back out once nothing stops it.
    const MOMENT: f32 = 0.35;

    /// Fixture: a tank of a shipped kind at the world's origin, facing -Z, on ground level with its
    /// tracks, and the outside camera behind it.
    struct Bed {
        app: App,
        tank: Entity,
        camera: Entity,
        /// How far in the wheel is turned, from 0 to 1.
        wheel: f32,
    }

    fn turned(yaw: f32, pitch: f32) -> Quat {
        Quat::from_euler(EulerRot::YXZ, yaw.to_radians(), pitch.to_radians(), 0.0)
    }

    impl Bed {
        /// The camera looks `yaw` to the left of the tank's front and `pitch` up (degrees).
        fn new(yaw: f32, pitch: f32) -> Self {
            Self::of(crate::kind::fixture(), yaw, pitch)
        }

        /// Behind a tank of `kind`.
        fn of(kind: &Kind, yaw: f32, pitch: f32) -> Self {
            let mut app = App::new();
            app.init_resource::<ColliderTrees>()
                .init_resource::<AccumulatedMouseScroll>()
                .init_resource::<Time>()
                .init_resource::<SightMode>()
                .init_resource::<CommittedAim>()
                .init_resource::<ShownFill>()
                .add_systems(Update, orbit_eye.pipe(place_orbit_camera));
            let world = app.world_mut();
            let camera = world
                .spawn((
                    PlayerView,
                    OrbitCamera::default(),
                    Transform::from_rotation(turned(yaw, pitch)),
                    Projection::default(),
                ))
                .id();
            let tank = kind.spawn(&mut world.commands(), (Controlled, Transform::IDENTITY));
            world.flush();
            let ground = stand_box(world, Vec3::NEG_Y, Vec3::new(200.0, 2.0, 200.0));
            world.entity_mut(ground).insert(FieldSurface);
            Self {
                app,
                tank,
                camera,
                wheel: 0.0,
            }
        }

        /// The player looks `yaw` to the left of the tank's front and `pitch` up (degrees).
        fn look(&mut self, yaw: f32, pitch: f32) {
            let world = self.app.world_mut();
            world.get_mut::<Transform>(self.camera).unwrap().rotation = turned(yaw, pitch);
        }

        /// The player turns the wheel until it is `wheel` of the way in.
        fn turn_wheel(&mut self, wheel: f32) {
            let units = (wheel - self.wheel) / ORBIT_ZOOM_SPEED;
            self.wheel = wheel;
            self.scroll(units);
        }

        /// One frame in which the wheel turns `units` inward.
        fn scroll(&mut self, units: f32) {
            let turned = |bed: &mut Self, units: f32| {
                let world = bed.app.world_mut();
                world.resource_mut::<AccumulatedMouseScroll>().delta.y = units;
            };
            turned(self, units);
            self.frame(Vec3::ZERO);
            turned(self, 0.0);
        }

        /// The player comes back out of the sight.
        fn leave_sight(&mut self) {
            let world = self.app.world_mut();
            world.resource_mut::<SightMode>().set_changed();
        }

        /// The path the camera stands on behind the tank `at`.
        fn path(&self, at: Vec3) -> Path {
            let world = self.app.world();
            let Projection::Perspective(lens) = world.get::<Projection>(self.camera).unwrap()
            else {
                panic!("the outside camera's lens is a perspective one");
            };
            let view = &world.get::<TankViews>(self.tank).unwrap().commander;
            let turret = world.get::<Rig>(self.tank).unwrap().turret;
            let turned = world.get::<Transform>(turret).unwrap().rotation;
            Path {
                pivot: orbit_pivot(&Transform::from_translation(at), view.pivot),
                eyes: at + view.pivot + turned * view.eyes,
                back: world.get::<Transform>(self.camera).unwrap().back(),
                ball: eye_ball(lens),
            }
        }

        /// A place before the given `sample` of the tank at the origin, on its way to the eye.
        fn before(&self, sample: usize) -> Vec3 {
            let path = self.path(Vec3::ZERO);
            let places = picture(crate::kind::fixture(), &Transform::IDENTITY, path);
            places[sample].lerp(path.at(ORBIT_FAR), 0.4)
        }

        /// How many samples of the tank `at` the `boxes`, each about its centre, hide from `eye`.
        fn hidden(&self, at: Vec3, eye: Vec3, boxes: &[(Vec3, Vec3)]) -> usize {
            let places = picture(
                crate::kind::fixture(),
                &Transform::from_translation(at),
                self.path(at),
            );
            let cut_off = |&&place: &&Vec3| {
                let way = Ray3d::new(place, Dir3::new(eye - place).unwrap());
                let way = RayCast3d::from_ray(way, place.distance(eye));
                boxes.iter().any(|&(centre, size)| {
                    way.aabb_intersection_at(&Aabb3d::new(centre, size / 2.0))
                        .is_some()
                })
            };
            places.iter().filter(cut_off).count()
        }

        fn stand(&mut self, centre: Vec3, size: Vec3) -> Entity {
            stand_box(self.app.world_mut(), centre, size)
        }

        fn advance(&mut self) {
            let world = self.app.world_mut();
            (world.resource_mut::<Time>()).advance_by(Duration::from_secs_f32(FRAME));
            self.app.update();
        }

        /// One frame with the tank `at`: how far back on its path the camera stands, and where. It stands
        /// on that, and the aim is picked from the centre it turns about on.
        fn frame(&mut self, at: Vec3) -> (f32, Vec3) {
            let world = self.app.world_mut();
            world.get_mut::<Transform>(self.tank).unwrap().translation = at;
            self.advance();
            let world = self.app.world();
            let path = self.path(at);
            let body = world.get::<Transform>(self.camera).unwrap();
            let orbit = world.get::<OrbitCamera>(self.camera).unwrap();
            let behind = orbit.behind;
            let aim = orbit.past_centre(Ray3d::new(body.translation, body.forward()));
            assert!(
                (0.0..=ORBIT_FAR).contains(&behind)
                    && body.translation.distance(path.at(behind)) < SAME
                    && aim.origin.distance(path.centre(behind)) < SAME
                    && aim.direction == body.forward(),
                "{behind} m back the camera stands at {} and aims from {}",
                body.translation,
                aim.origin
            );
            // What is in the way is no word of the wheel's.
            assert!((orbit.zoom - self.wheel).abs() < SAME);
            (behind, body.translation)
        }

        /// The tank on its `way` past the `boxes`, a place a frame: the longest it was hidden by them (s), how
        /// far back the camera stood on each frame, and where it ends.
        fn drive(
            &mut self,
            way: impl Iterator<Item = Vec3>,
            boxes: &[(Vec3, Vec3)],
        ) -> (f32, Vec<f32>, Vec3) {
            for &(centre, size) in boxes {
                self.stand(centre, size);
            }
            let (mut lost, mut longest, mut went, mut last) =
                (0.0, 0.0_f32, Vec::new(), Vec3::ZERO);
            for at in way {
                let (behind, eye) = self.frame(at);
                let hidden = self.hidden(at, eye, boxes) > HIDDEN;
                lost = if hidden { lost + FRAME } else { 0.0 };
                longest = longest.max(lost);
                went.push(behind);
                last = eye;
            }
            (longest, went, last)
        }

        /// The farthest the camera steps at once: past what it steps past, and its own size across.
        fn step(&self) -> f32 {
            STEP_PAST + 2.0 * self.path(Vec3::ZERO).ball
        }

        /// How far back the camera stands on each frame of `seconds`.
        fn wait(&mut self, seconds: f32) -> Vec<f32> {
            let frames = (seconds / FRAME).ceil() as usize;
            (0..frames).map(|_| self.frame(Vec3::ZERO).0).collect()
        }
    }

    /// Slack (m) for `f32` roundings of places told from one another.
    const SAME: f32 = 1e-3;

    /// How far `eye` is from the box about `centre`.
    fn off(eye: Vec3, centre: Vec3, size: Vec3) -> f32 {
        ((eye - centre).abs() - size / 2.0).max(Vec3::ZERO).length()
    }

    /// Whether the camera went nowhere but out, to the far end of the wheel.
    fn went_out(went: &[f32]) -> bool {
        went.windows(2).all(|pair| pair[1] > pair[0] - SAME)
            && went.last().unwrap() > &(ORBIT_FAR - 0.1)
    }

    /// With no more of the tank hidden than may be, the camera is back from the sight where it was before;
    /// with more, it is in before what hides the tank on the first frame.
    /// Mutants: a cut that forgets how much may be hidden; one to the wheel's place, hidden or not.
    #[test]
    fn the_sight_and_back_leaves_the_camera_where_it_was() {
        let mut bed = Bed::new(0.0, -8.0);
        let (_, stood) = bed.frame(Vec3::ZERO);
        let low = wall_about_as_high_as_may_be();
        bed.stand(low.0, low.1);
        bed.leave_sight();
        for _ in 0..2 {
            let (behind, eye) = bed.frame(Vec3::ZERO);
            assert!(eye.distance(stood) < SAME, "{behind} m behind");
        }

        let high = wall(16.0, 4.0);
        bed.stand(high.0, high.1);
        bed.leave_sight();
        let (behind, eye) = bed.frame(Vec3::ZERO);
        let hidden = bed.hidden(Vec3::ZERO, eye, &[low, high]);
        assert!(hidden <= HIDDEN, "{hidden} hidden from {behind} m");
    }

    /// With no more of the tank hidden than may be, the wheel in and back out leaves the camera where it
    /// was, and a turn at the wheel's stop has it back out there from what it came in for. Behind a wall
    /// that hides the tank the wheel takes it on no frame.
    /// Mutants: a turn of the wheel that forgets how much may be hidden; one that counts only as the wheel's
    /// place moves; one that has the camera rest at the wheel's place, hidden or not.
    #[test]
    fn the_wheel_in_and_back_leaves_the_camera_where_it_was() {
        let low = wall_about_as_high_as_may_be();
        let high = wall(16.0, 6.0);
        let in_to = |behind: f32| 1.0 - behind / ORBIT_FAR;
        let mut bed = Bed::new(0.0, -8.0);
        let (_, stood) = bed.frame(Vec3::ZERO);
        bed.stand(low.0, low.1);
        bed.turn_wheel(in_to(4.0));
        bed.wait(SETTLED);
        bed.turn_wheel(0.0);
        bed.wait(SETTLED);
        let (behind, eye) = bed.frame(Vec3::ZERO);
        assert!(eye.distance(stood) < SAME, "{behind} m behind");

        let house = bed.stand(high.0, high.1);
        bed.wait(SETTLED);
        bed.app.world_mut().despawn(house);
        let (behind, _) = bed.frame(Vec3::ZERO);
        assert!(behind < 6.0, "fixture: it came in, to {behind} m");
        bed.scroll(-1.0);
        bed.wait(SETTLED);
        let (behind, eye) = bed.frame(Vec3::ZERO);
        assert!(eye.distance(stood) < SAME, "{behind} m behind");

        bed.stand(high.0, high.1);
        bed.turn_wheel(in_to(4.0));
        bed.wait(SETTLED);
        bed.turn_wheel(0.0);
        for _ in 0..30 {
            let (behind, eye) = bed.frame(Vec3::ZERO);
            let hidden = bed.hidden(Vec3::ZERO, eye, &[high]);
            assert!(hidden <= HIDDEN, "{hidden} hidden from {behind} m");
        }
    }

    /// The player loses sight of the tank for no longer than a moment, and the camera moves for nothing
    /// less: it comes in front of a wall, a heap of drawn pieces and another tank, the last two without a
    /// collider, and stays where it was for a thin post, a few bricks, rubble on the tank's own deck, and
    /// a wall that is gone before the wait is over. Once the way is free it goes back at once, and the next
    /// wall waits as the first did.
    /// Mutants: pieces or tanks left out; any hidden sample enough; the samples in the tank's middle; the
    /// wait skipped, or held against the way out; a wait that one wall has served counted for the next.
    #[test]
    fn the_camera_comes_in_for_what_hides_the_tank_alone() {
        // Fixture: how far behind the tank it all stands (m).
        const AT: f32 = 9.0;
        let bed = || Bed::new(0.0, -8.0);
        let is_far = |at: &f32| (at - ORBIT_FAR).abs() < SAME;
        let stays = |mut bed: Bed, what: &str| {
            let stood = bed.wait(SETTLED);
            assert!(stood.iter().all(is_far), "{what}: {stood:?}");
        };

        stays(bed(), "nothing");
        // Before one of the samples.
        let mut post = bed();
        let column = post.before(1).with_y(5.0);
        post.stand(column, Vec3::new(0.1, 10.0, 0.1));
        stays(post, "a post");
        // Each before one sample.
        let mut bricks = bed();
        for centre in [0, 6, 11].map(|sample| bricks.before(sample)) {
            let half = Vec3::new(0.15, 0.1, 0.1);
            let world = bricks.app.world_mut();
            drawn_box(
                world,
                (centre - half, centre + half),
                (Vec3::ZERO, Transform::IDENTITY),
            );
        }
        stays(bricks, "three bricks");
        // On its rear deck, under its roof, seen from higher and higher.
        let [low, high] = crate::kind::fixture().body().bounds();
        for pitch in [-15.0, -30.0, -45.0] {
            let mut rubble = Bed::new(0.0, pitch);
            drawn_box(
                rubble.app.world_mut(),
                (
                    low * Vec3::new(0.9, 0.0, 0.0) + high * Vec3::new(0.0, 0.6, 0.4),
                    high * 0.9,
                ),
                (Vec3::ZERO, Transform::IDENTITY),
            );
            stays(rubble, "rubble on its rear deck");
        }

        let wall = Vec3::new(20.0, 16.0, 0.3);
        let mut passing = bed();
        passing.frame(Vec3::ZERO);
        let gone = passing.stand(Vec3::Z * AT, wall);
        let stood = passing.wait(HIDDEN_WAIT_S / 2.0);
        assert!(
            stood.iter().all(is_far),
            "before the wait is over: {stood:?}"
        );
        passing.app.world_mut().despawn(gone);
        stays(passing, "a wall that flies past");

        // Thin enough to step past: in the way by what it hides alone, which the camera glides in for.
        let mut heap = bed();
        heap.frame(Vec3::ZERO);
        drawn_box(
            heap.app.world_mut(),
            (Vec3::new(-8.0, 0.0, AT), Vec3::new(8.0, 7.0, AT + 0.5)),
            (Vec3::ZERO, Transform::IDENTITY),
        );
        let came = heap.wait(SETTLED);
        assert!(
            (AT - 1.5..AT).contains(came.last().unwrap()),
            "a heap: {came:?}"
        );

        // Looking level, or the camera would see over it.
        let mut other = Bed::new(0.0, 0.0);
        other.frame(Vec3::ZERO);
        let world = other.app.world_mut();
        crate::kind::fixture().spawn(
            &mut world.commands(),
            Transform::from_translation(Vec3::Z * AT),
        );
        world.flush();
        let stood = other.wait(SETTLED);
        assert!(stood.last().unwrap() < &AT, "another tank: {stood:?}");

        // The camera rests where its way ends: before a wall from the first frame, and gone out to that
        // wall from a nearer one.
        for nearer in [None, Some(AT - 2.0)] {
            let mut bed = bed();
            if let Some(at) = nearer {
                let first = bed.stand(Vec3::Z * at, wall);
                bed.wait(SETTLED);
                bed.app.world_mut().despawn(first);
            }
            let standing = bed.stand(Vec3::Z * AT, wall);
            let near = *bed.wait(SETTLED).last().unwrap();
            assert!((AT - 1.5..AT).contains(&near), "a wall: {near} m");

            let nearer = bed.stand(Vec3::Z * (AT - 3.0), wall);
            let stood = bed.wait(HIDDEN_WAIT_S / 2.0);
            let waits = stood.iter().all(|at| (at - near).abs() < SAME);
            assert!(waits, "a nearer wall, from {near} m: {stood:?}");
            let came = *bed.wait(SETTLED).last().unwrap();
            assert!(came < AT - 3.0, "a nearer wall: {came} m");
            bed.app.world_mut().despawn(nearer);
            bed.app.world_mut().despawn(standing);
            let went = bed.wait(MOMENT);
            assert!(went_out(&went), "from {nearer:?}: {went:?}");

            bed.stand(Vec3::Z * AT, wall);
            let stood = bed.wait(HIDDEN_WAIT_S / 2.0);
            let waits = stood.iter().all(|at| at > &(ORBIT_FAR - 0.1));
            assert!(waits, "the next wall: {stood:?}");
        }
    }

    /// The camera glides in to a thick thing that it stands clear beyond, and is out of it in one step.
    /// Mutant: the camera cut from far beyond a thing to before it.
    #[test]
    fn the_camera_glides_in_from_beyond_a_thick_thing() {
        // Fixture: 9 m back, 3 m thick.
        let (near, far) = (9.0, 12.0);
        let mut bed = Bed::new(0.0, -8.0);
        bed.frame(Vec3::ZERO);
        let (centre, size) = (Vec3::new(0.0, 8.0, 10.5), Vec3::new(20.0, 16.0, far - near));
        bed.stand(centre, size);
        let came = bed.wait(SETTLED);
        let frames = came.iter().filter(|&&at| at > far && at < ORBIT_FAR - SAME);
        assert!(frames.count() >= 2, "{came:?}");
        let crossing = came.iter().filter(|&&at| at > near && at < far);
        assert_eq!(crossing.count(), 0, "{came:?}");
        assert!(came.last().unwrap() < &near, "{came:?}");
    }

    /// Fixture: a wall across, `high` high, `at` behind the tank's middle (m).
    fn wall(high: f32, at: f32) -> (Vec3, Vec3) {
        (Vec3::new(0.0, high / 2.0, at), Vec3::new(16.0, high, 0.3))
    }

    /// Fixture: the highest wall 6 m behind the tank's middle that hides no more of it than may be from
    /// the far end of the path, seen from 8 degrees up, and more than it goes back out to.
    fn wall_about_as_high_as_may_be() -> (Vec3, Vec3) {
        let bed = Bed::new(0.0, -8.0);
        let far = bed.path(Vec3::ZERO).at(ORBIT_FAR);
        let low = (0..400_u16)
            .map(|cm| wall(f32::from(cm) / 100.0, 6.0))
            .take_while(|&low| bed.hidden(Vec3::ZERO, far, &[low]) <= HIDDEN)
            .last()
            .expect("a wall hides more of the tank the higher it is");
        assert!(bed.hidden(Vec3::ZERO, far, &[low]) > CLEAR);
        low
    }

    /// What hides about as much of the tank as may be sends the camera neither in nor back out to there: it
    /// stays far out, and before it once it has come in, until that is gone too.
    /// Mutant: one share for both ways.
    #[test]
    fn what_hides_about_as_much_as_may_be_moves_the_camera_neither_way() {
        let bed = || Bed::new(0.0, -8.0);
        let low = wall_about_as_high_as_may_be();
        let mut out = bed();
        out.frame(Vec3::ZERO);
        out.stand(low.0, low.1);
        let stood = out.wait(SETTLED);
        assert!(
            stood.iter().all(|at| (at - ORBIT_FAR).abs() < SAME),
            "{stood:?}"
        );

        let mut came = bed();
        let standing = came.stand(low.0, low.1);
        let (centre, size) = wall(16.0, 4.0);
        let high = came.stand(centre, size);
        came.wait(SETTLED);
        came.app.world_mut().despawn(high);
        let stood = came.wait(SETTLED);
        assert!(stood.iter().all(|&at| at < 6.0), "{stood:?}");
        came.app.world_mut().despawn(standing);
        assert!(went_out(&came.wait(MOMENT)));
    }

    /// Low rubble close behind a tank hides its tracks, less than the picture may lose, and the camera
    /// stays out; a wall as high as the tank brings it in before the wall. Mutants: one row of the samples
    /// over what may be hidden; nothing ever hiding the tank.
    #[test]
    fn low_rubble_behind_any_tank_leaves_the_camera_out() {
        for (n, kind) in crate::kind::shipped_kinds().enumerate() {
            let [_, high] = kind.body().bounds();
            // Fixture: how high it stands, and how far behind the tank (m).
            for (height, gap, hides) in [(0.9, 0.0, false), (1.2, 1.0, false), (high.y, 1.0, true)]
            {
                for yaw in [0.0, 30.0] {
                    let mut bed = Bed::of(kind, yaw, -8.0);
                    let face = high.z + gap;
                    bed.stand(
                        Vec3::new(0.0, height / 2.0, face + 0.15),
                        Vec3::new(16.0, height, 0.3),
                    );
                    let stood = bed.wait(SETTLED);
                    let (_, eye) = bed.frame(Vec3::ZERO);
                    let holds = if hides {
                        eye.z < face
                    } else {
                        stood.iter().all(|at| (at - ORBIT_FAR).abs() < SAME)
                    };
                    assert!(
                        holds,
                        "shipped tank {n}, {height} m high {gap} m behind it, yaw {yaw}: {stood:?}"
                    );
                }
            }
        }
    }

    /// The player never looks out of the ground, their own tank or a wall that their way crosses: driving
    /// under what is left of a wall, whichever way they look across it, and looking up from behind, the
    /// near plane's ball touches none of them. Only as the wall passes over the commander's head, where
    /// nothing nearer is left, is the camera in it. The ground stops the camera, and lets it go, on the
    /// frame the look tips.
    /// Mutants: the ball's own size left out; the own tank left out; the ground.
    #[test]
    fn the_camera_stands_in_nothing_solid() {
        let ball = eye_ball(&PerspectiveProjection {
            fov: crate::kind::fixture().body().views().commander.fov,
            ..default()
        });
        let [low, high] = crate::kind::fixture().body().bounds();
        let looks = [-45.0, 0.0, 45.0, 135.0, 180.0]
            .into_iter()
            .flat_map(|yaw| [-20.0, 0.0, 20.0].map(|pitch| (yaw, pitch, true)))
            .chain([0.0, 90.0, 180.0].map(|yaw| (yaw, 70.0, false)));
        for (yaw, pitch, walled) in looks {
            let mut bed = Bed::new(yaw, pitch);
            // Fixture: 3 m of a wall, from just over the tank's roof up, so thin that the camera steps past
            // it however it crosses it.
            let (centre, size) = (Vec3::new(0.0, high.y + 1.6, 0.0), Vec3::new(16.0, 3.0, 0.2));
            if walled {
                bed.stand(centre, size);
            }
            for frame in 0..240 {
                let at = Vec3::Z * (12.0 - 6.0 * frame as f32 * FRAME);
                let (behind, eye) = bed.frame(at);
                let case = format!("yaw {yaw}, pitch {pitch}, tank at {at}: {behind} m, {eye}");
                // Slack: the sweep's own tolerance.
                let least = ball - 2e-3;
                assert!(eye.y >= least, "in the ground: {case}");
                assert!(
                    !walled || behind == 0.0 || off(eye, centre, size) >= least,
                    "in the wall: {case}"
                );
                let own = off(eye - at, low.midpoint(high), high - low);
                assert!(own >= least, "in the tank: {case}");
            }
        }

        // The look tips up and back within a tenth of a second, and no wait holds the camera.
        let mut bed = Bed::new(0.0, -8.0);
        for pitch in [-8.0, 10.0, 35.0, 10.0, -8.0] {
            bed.look(0.0, pitch);
            let (behind, eye) = bed.frame(Vec3::ZERO);
            assert!(
                eye.y >= ball - 2e-3 && (pitch > 0.0 || (behind - ORBIT_FAR).abs() < SAME),
                "tipped to {pitch}: {behind} m, {eye}"
            );
        }
    }

    /// Rubble is ground to the camera: from the frame a heap stands behind the tank it stands before that,
    /// its ball out of the rubble, and never beyond the heap, where the line is free again; and a heap
    /// that the line passes over brings it in where that hides the tank.
    /// Mutants: the line blind to rubble; the ball's own size left out; rubble that hides nothing.
    #[test]
    fn a_heap_behind_the_tank_holds_the_camera_before_it() {
        // Fixture: from where on, behind the tank's middle, it is as high as the pivot (m).
        const CREST: f32 = 12.0;
        for pitch in [0.0, 5.0] {
            let mut bed = Bed::new(0.0, pitch);
            let path = bed.path(Vec3::ZERO);
            let ridge = || Surface::ridge([CREST, CREST + 1.0], path.pivot.y, 0.5);
            let heap = ridge();
            let over = |eye: Vec3| {
                (heap.facet(eye.xz())).map_or(f32::INFINITY, |(top, rise)| {
                    (eye.y - top) / (1.0 + rise.length_squared()).sqrt()
                })
            };
            let end = path.at(ORBIT_FAR);
            assert!(
                end.z > CREST && over(end) > path.ball,
                "fixture: the way is free again behind the heap"
            );
            bed.frame(Vec3::ZERO);
            bed.app.insert_resource(ShownFill(ridge()));
            for step in 0..=40_u8 {
                let (behind, eye) = bed.frame(Vec3::NEG_Z * 0.25 * f32::from(step));
                // An eighth of the ball may dip in ([`rubble_met`]); slack: the cast's rounding.
                assert!(
                    eye.z < CREST && over(eye) > path.ball * 7.0 / 8.0 - SAME,
                    "{pitch} up, step {step}: {behind} m behind, at {eye}, {} m over it",
                    over(eye)
                );
            }
        }

        // Close behind the tank and as high, steep, so that the camera looks down over it.
        let [_, high] = crate::kind::fixture().body().bounds();
        let mut bed = Bed::new(0.0, -20.0);
        let path = bed.path(Vec3::ZERO);
        let heap = ShownFill(Surface::ridge([high.z + 1.5, high.z + 2.0], high.y, 8.0));
        let back = Ray3d::new(path.pivot, path.back);
        assert!(
            rubble_met(&heap, path.ball, back, ORBIT_FAR).is_none(),
            "fixture: the way passes over it"
        );
        bed.app.insert_resource(heap);
        let (behind, eye) = bed.frame(Vec3::ZERO);
        assert!(eye.z < high.z + 1.5, "{behind} m behind, at {eye}");
    }

    /// A post on the camera's line is never in its way: the wheel takes the camera on out past one, and
    /// where it stops the camera in one, the camera stands before it.
    /// Mutants: a post taken for what is in the way; the camera left standing in one.
    #[test]
    fn nothing_thin_keeps_the_camera_from_going_back_out() {
        let post = |bed: &mut Bed, at: Vec3, thick: f32| {
            bed.stand(at.with_y(5.0), Vec3::new(thick, 10.0, thick));
        };
        // Fixture: where the camera goes out quickly, and where so slowly that it is in the post for frames,
        // a thin one: so close before the eye a thick one hides the tank.
        for (at, thick) in [(9.0, 0.1), (9.0, 0.4), (14.0, 0.1)] {
            let mut bed = Bed::new(0.0, -8.0);
            bed.turn_wheel(1.0);
            bed.wait(SETTLED);
            post(&mut bed, Vec3::Z * at, thick);
            bed.turn_wheel(0.0);
            // No slower than with nothing there.
            let went = bed.wait(MOMENT);
            assert!(went_out(&went), "{thick} m thick, {at} m back: {went:?}");
        }

        for thick in [0.1, 0.4] {
            let mut bed = Bed::new(0.0, -8.0);
            bed.turn_wheel(1.0 - 9.0 / ORBIT_FAR);
            bed.wait(SETTLED);
            let (behind, eye) = bed.frame(Vec3::ZERO);
            post(&mut bed, eye, thick);
            let stood = bed.wait(SETTLED);
            let before = stood.last().unwrap() < &(behind - thick / 2.0);
            assert!(
                before,
                "the wheel stopped in it, {thick} m thick: {stood:?}"
            );
        }
    }

    /// An edge that the ball only grazes, where the one sweep's rounding meets it and the other's does
    /// not, moves the camera nowhere, before it or behind it.
    /// Mutant: a thing that one sweep alone has met taken for one without an end.
    #[test]
    fn a_grazed_edge_moves_the_camera_nowhere() {
        // Fixture: where the tank stands (m), off the origin as on a map.
        const TANK: Vec3 = Vec3::new(70.0, 0.0, 40.0);
        for yaw in [0.0, 30.0] {
            for wheel in [0.0, 1.0] {
                let mut bed = Bed::new(yaw, -8.0);
                bed.turn_wheel(wheel);
                bed.wait(SETTLED);
                let path = bed.path(TANK);
                // A post whose corner the ball touches, 9 m back.
                let right = path.back.cross(Vec3::Y).normalize() * -1.0;
                let corner = path.at(9.0) + right * path.ball;
                let size = Vec3::new(0.3, 10.0, 0.3);
                let centre =
                    corner + Vec3::new(right.x.signum(), 0.0, right.z.signum()) * size / 2.0;
                bed.stand(centre.with_y(5.0), size);
                let (stood, _) = bed.frame(TANK - right * 0.01);
                for step in -100..=100 {
                    let (behind, _) = bed.frame(TANK + right * (step as f32 * 1e-5));
                    assert!(
                        (behind - stood).abs() < SAME,
                        "yaw {yaw}, step {step}: from {stood} m to {behind} m"
                    );
                }
            }
        }
    }

    /// A tank beside a row of posts keeps the camera out beyond it: they hide their own share of the tank
    /// and no more, wherever along them it stops.
    /// Mutant: samples in rows, which posts as far apart take whole.
    #[test]
    fn a_row_of_posts_moves_the_camera_nowhere() {
        // Fixture: 10 cm posts, 6 m high and a metre apart, 6 m off the tank.
        let mut bed = Bed::new(90.0, -8.0);
        for post in 0..40_u8 {
            let at = Vec3::new(6.0, 3.0, 20.0 - f32::from(post));
            bed.stand(at, Vec3::new(0.1, 6.0, 0.1));
        }
        for stop in 0..20_u8 {
            let at = Vec3::NEG_Z * f32::from(stop) / 20.0;
            for _ in 0..(2.0 * HIDDEN_WAIT_S / FRAME) as u8 {
                let (behind, _) = bed.frame(at);
                assert!((behind - ORBIT_FAR).abs() < SAME, "at {at}: {behind} m");
            }
        }
    }

    /// A row of boards with gaps between them that goes by close before the camera has it stand before them,
    /// with the tank in sight, and not where the next board covers it again.
    /// Mutant: the search not told where the thing that hides the tank stands, so that it tries places
    /// between two boards.
    #[test]
    fn boards_that_go_by_bring_the_camera_in_before_them() {
        // Fixture: boards 1.5 m wide and 0.3 m deep, 0.6 m apart, 10 m behind a tank at 5.5 m/s.
        let mut bed = Bed::new(90.0, -5.0);
        let boards: Vec<_> = (0..24_u8)
            .map(|board| {
                let at = Vec3::new(10.15, 6.0, 8.0 - 2.1 * f32::from(board));
                (at, Vec3::new(0.3, 12.0, 1.5))
            })
            .collect();
        for &(centre, size) in &boards {
            bed.stand(centre, size);
        }
        let hidden = (0..200_u8).filter(|&frame| {
            let at = Vec3::NEG_Z * 5.5 * FRAME * f32::from(frame);
            let (_, eye) = bed.frame(at);
            bed.hidden(at, eye, &boards) > HIDDEN
        });
        let hidden = hidden.count() as f32 * FRAME;
        assert!(hidden < HIDDEN_WAIT_S + MOMENT, "hidden for {hidden} s");
    }

    /// A floor that hangs behind the tank, with the camera's path over it or into its edge, and a pillar
    /// before the place that the wheel sets, have the camera where the tank is in sight.
    /// Mutants: the search given up where nothing stands on the path; never a look from halfway; the tank
    /// looked for from the far end of the path and not from the wheel's place.
    #[test]
    fn what_hides_the_tank_from_beside_the_path_brings_the_camera_in() {
        // Fixture: how high the floor hangs, how far behind the tank's middle it begins, and from how far
        // back at least the tank is in sight under it (m).
        for (high, from, least) in [
            (3.3, 5.2, 4.0),
            (3.6, 5.2, 4.0),
            (4.0, 5.2, 4.0),
            (3.6, 3.0, 1.5),
        ] {
            for pitch in [0.0, -2.0, -4.0] {
                let mut bed = Bed::new(0.0, pitch);
                let floor = (
                    Vec3::new(0.0, high + 0.1, from + 4.65),
                    Vec3::new(8.0, 0.2, 9.3),
                );
                bed.stand(floor.0, floor.1);
                bed.wait(SETTLED);
                let (behind, eye) = bed.frame(Vec3::ZERO);
                let hidden = bed.hidden(Vec3::ZERO, eye, &[floor]);
                assert!(
                    hidden <= HIDDEN && behind > least,
                    "{high} m up, {pitch} up: {hidden} hidden from {behind} m"
                );
            }
        }

        let mut bed = Bed::new(0.0, -8.0);
        bed.turn_wheel(1.0 - 9.0 / ORBIT_FAR);
        bed.wait(SETTLED);
        let (wheel, _) = bed.frame(Vec3::ZERO);
        let pillar = (Vec3::new(0.0, 5.0, 8.0), Vec3::new(0.6, 10.0, 0.6));
        bed.stand(pillar.0, pillar.1);
        let from = bed.path(Vec3::ZERO).at(wheel);
        assert!(
            bed.hidden(Vec3::ZERO, from, &[pillar]) > HIDDEN,
            "fixture: a pillar close before the eye"
        );
        bed.wait(SETTLED);
        let (behind, eye) = bed.frame(Vec3::ZERO);
        let hidden = bed.hidden(Vec3::ZERO, eye, &[pillar]);
        assert!(hidden <= HIDDEN, "{hidden} hidden from {behind} m");
    }

    /// Parked with the edge of a floor behind it, the camera comes to rest: where it stands turns the look,
    /// and never moves the path that it stands on.
    /// Mutant: a path that runs back along the look.
    #[test]
    fn the_camera_comes_to_rest_behind_a_parked_tank() {
        // Fixture: how high a floor hangs, how far behind the tank's middle its edge is and how long it is
        // (m), and the look up (degrees), which send the mutant in and out on each frame. The edge goes by
        // steps of 2 cm: the bands are 4 cm wide and more.
        for (high, middle, long, pitch) in [
            (4.28, -0.33, 4.0, -3.0),
            (3.89, 1.16, 2.0, 3.0),
            (4.42, 2.2, 2.0, -3.0),
        ] {
            for edge in (-7..=7_i8).map(|step| middle + f32::from(step) / 50.0) {
                let mut bed = Bed::new(0.0, pitch);
                let path = bed.path(Vec3::ZERO);
                let aim = path.pivot - path.back * AIM_HELD_FROM;
                let tank = bed.tank;
                (bed.app.world_mut().resource_mut::<CommittedAim>()).set(tank, aim);
                let centre = Vec3::new(0.0, high + 0.1, edge + long / 2.0);
                bed.stand(centre, Vec3::new(8.0, 0.2, long));
                bed.wait(1.0);
                let stood = bed.wait(0.5);
                let (least, most) = (stood.iter())
                    .fold((ORBIT_FAR, 0.0_f32), |(least, most), &at| {
                        (least.min(at), most.max(at))
                    });
                assert!(
                    most - least < 0.1,
                    "a floor {high} m up from {edge} m on, {pitch} up: {stood:?}"
                );
            }
        }
    }

    /// Leaving the sight leaves the very point aimed at under the mark, however near it is and however
    /// close to the commander's eyes the camera comes out.
    /// Mutants: the point taken for one farther off, as it is while the camera slides; the look taken from
    /// the pivot alone.
    #[test]
    fn leaving_the_sight_keeps_the_point_aimed_at() {
        // Fixture: aims off the pivot (m), and the sight looking elsewhere.
        for aim in [Vec3::new(3.0, -4.0, -20.0), Vec3::new(-9.0, -1.0, 4.0)] {
            for wheel in [0.0, 0.9, 1.0] {
                let mut bed = Bed::new(0.0, -8.0);
                bed.turn_wheel(wheel);
                bed.wait(SETTLED);
                let aim = bed.path(Vec3::ZERO).pivot + aim;
                let tank = bed.tank;
                let world = bed.app.world_mut();
                world.resource_mut::<CommittedAim>().set(tank, aim);
                bed.leave_sight();
                bed.look(70.0, 10.0);
                bed.frame(Vec3::ZERO);
                let at = bed.app.world().get::<Transform>(bed.camera).unwrap();
                let off = at.forward().cross(aim - at.translation).length();
                assert!(off < SAME, "{aim}, the wheel {wheel} in: {off} m off");
            }
        }
    }

    /// Behind a tank that lies on its roof or its side the camera is over the ground and out of the tank,
    /// wherever the wheel puts it.
    /// Mutants: the path begun at the commander's eyes, which are in the ground; its near end held by the
    /// ground alone, in the tank.
    #[test]
    fn the_camera_is_over_the_ground_behind_an_overturned_tank() {
        let [low, high] = crate::kind::fixture().body().bounds();
        // Fixture: how it lies, touching the ground.
        for (roll, lies) in [(180.0_f32, high.y), (90.0, -low.x), (-90.0, high.x)] {
            for (yaw, pitch) in [(0.0, -8.0), (0.0, 0.0), (90.0, -20.0), (200.0, 10.0)] {
                for wheel in [0.0, 0.8, 1.0] {
                    let mut bed = Bed::new(yaw, pitch);
                    let pose = Transform::from_xyz(0.0, lies, 0.0)
                        .with_rotation(Quat::from_rotation_z(roll.to_radians()));
                    bed.turn_wheel(wheel);
                    *bed.app.world_mut().get_mut::<Transform>(bed.tank).unwrap() = pose;
                    for _ in 0..60 {
                        bed.advance();
                    }
                    let world = bed.app.world();
                    let ball = bed.path(Vec3::ZERO).ball;
                    let eye = world.get::<Transform>(bed.camera).unwrap().translation;
                    let own = pose.compute_affine().inverse().transform_point3(eye);
                    let own = off(own, low.midpoint(high), high - low);
                    // Slack: the sweep's own tolerance.
                    let least = ball - 2e-3;
                    assert!(
                        eye.y >= least && own >= least,
                        "rolled {roll}, yaw {yaw}, pitch {pitch}, the wheel {wheel} in: at {eye}, {own} m off the tank"
                    );
                }
            }
        }
    }

    /// The camera's path is one smooth curve: straight in along the look, and on down to the commander's
    /// eyes with no corner and no jump in pace, where it leaves the straight or after.
    /// Mutants: a bend that leaves the straight at a pace of its own; one that ends elsewhere.
    #[test]
    fn the_path_bends_to_the_commanders_eyes_without_a_corner() {
        // Resolution: how far along the path its pace is told from (m).
        const APART: f32 = 0.05;
        for (yaw, pitch) in [(0.0, -8.0), (120.0, 20.0), (-60.0, -50.0)] {
            let path = Bed::new(yaw, pitch).path(Vec3::ZERO);
            assert!(path.at(0.0).distance(path.eyes) < SAME);
            let pace = |from: f32| (path.at(from + APART) - path.at(from)) / APART;
            // DERIVED: how fast the pace of a bend changes that begins with the straight's.
            let turns = 2.0 * path.eyes.distance(path.pivot) / (ORBIT_BEND * ORBIT_BEND);
            for step in 0..(ORBIT_FAR / APART) as u16 - 2 {
                let from = f32::from(step) * APART;
                let change = pace(from + APART).distance(pace(from));
                assert!(change < turns * APART + SAME, "{from} m back: {change}");
            }
            assert!(pace(ORBIT_BEND).distance(*path.back) < SAME);
        }
    }

    /// What is under the mark stays there as the wheel takes the camera in to the commander's eyes and out
    /// again, and as the turret turns under it there, wherever the turret points: the aim, picked anew each
    /// frame, is the same place, and the look turns by the parallax alone. Of a place nearer than it is
    /// held from the look turns no more than for one that far.
    /// Mutants: the look left as it was; its turn taken from the pivot and not from the last frame's
    /// centre; the camera placed on the look as it was before the turn.
    #[test]
    fn the_aim_stays_under_the_mark_as_the_camera_slides() {
        for off in [6.0, AIM_HELD_FROM * 1.1, 600.0] {
            for (yaw, turret_yaw) in [(0.0, 0.0), (0.0, 90.0), (140.0, -30.0)] {
                let mut bed = Bed::new(yaw, 1.0);
                let turret = bed.app.world().get::<Rig>(bed.tank).unwrap().turret;
                let turn = |bed: &mut Bed, degrees: f32| {
                    let world = bed.app.world_mut();
                    world.get_mut::<Transform>(turret).unwrap().rotation =
                        Quat::from_rotation_y(degrees.to_radians());
                };
                turn(&mut bed, turret_yaw);
                let path = bed.path(Vec3::ZERO);
                let (ahead, apart) = (-*path.back, path.eyes.distance(path.pivot));
                let pick = |bed: &mut Bed| {
                    bed.frame(Vec3::ZERO);
                    let world = bed.app.world_mut();
                    let at = world.get::<Transform>(bed.camera).unwrap();
                    let look = Ray3d::new(at.translation, at.forward());
                    let look = world
                        .get::<OrbitCamera>(bed.camera)
                        .unwrap()
                        .past_centre(look);
                    // Fixture: a wall square to the first look.
                    let gap = (path.pivot + ahead * off - look.origin).dot(ahead);
                    let aim = look.get_point(gap / look.direction.dot(ahead));
                    (world.resource_mut::<CommittedAim>()).set(bed.tank, aim);
                    (aim, look.direction)
                };
                let (aim, look) = pick(&mut bed);
                let check = |bed: &mut Bed, what: &str| {
                    let (now, toward) = pick(bed);
                    let case = format!("{off} m off, yaw {yaw}, turret {turret_yaw}, {what}");
                    // Slack: `f32` roundings of two hundred frames' turns.
                    let moved = now.distance(aim);
                    assert!(off < AIM_HELD_FROM || moved < 1e-2, "{case}: {moved} m");
                    let turned = toward.angle_between(*look);
                    let most = 2.0 * apart / off.max(AIM_HELD_FROM);
                    assert!(turned < most, "{case}: {turned} rad");
                };
                bed.turn_wheel(1.0);
                for _ in 0..90 {
                    check(&mut bed, "on the way in");
                }
                for degree in 0..60_u8 {
                    turn(&mut bed, turret_yaw + f32::from(degree));
                    check(&mut bed, "the turret turning");
                }
                bed.turn_wheel(0.0);
                for _ in 0..90 {
                    check(&mut bed, "on the way out");
                }
            }
        }
    }

    /// From the commander's eyes the player looks past the hatch, the cupola and the gun and never out of
    /// them: however the turret is turned and the look, the near plane's ball is clear of all the tank's
    /// steel. Mutant: eyes on a sheet that lie in the cupola.
    #[test]
    fn the_commanders_eyes_are_clear_of_the_tanks_steel() {
        for kind in crate::kind::shipped_kinds() {
            let (body, sheet) = (kind.body(), kind.sheet());
            let view = &body.views().commander;
            // Fixture: a wide screen, whose near plane reaches farther than a narrow one's.
            let ball = eye_ball(&PerspectiveProjection {
                fov: view.fov,
                aspect_ratio: 21.0 / 9.0,
                ..default()
            });
            let geometry = body.geometry();
            let turret = geometry.by_name[&sheet.turret.node];
            let pivot = geometry.nodes[turret].root_position;
            for (index, node) in geometry.nodes.iter().enumerate() {
                let on_turret = std::iter::successors(Some(index), |&at| geometry.nodes[at].parent)
                    .any(|at| at == turret);
                // What the turret carries turns with the eyes.
                let turns = if on_turret { 1 } else { 24 };
                let steel = (node.primitives.iter()).filter(|part| part.substance.is_some());
                for part in steel.map(|part| part.trimesh_collider()) {
                    for turn in 0..turns {
                        let turned = Quat::from_rotation_y((turn as f32 * 15.0).to_radians());
                        let eyes = pivot + turned * view.eyes;
                        let (place, facing) = (node.root_position, node.root_rotation);
                        let off = part.distance_to_point(place, facing, eyes, true);
                        let (tank, name) = (&sheet.display_name, &node.name);
                        assert!(off > ball, "{tank}: {name} is {off} m from the eyes");
                    }
                }
            }
        }
    }

    /// On sloped ground too the picture begins above it, and short of the bend the ground puts the outside
    /// camera where it puts the kill cam ([`orbit_body`]), unless that is in the own tank.
    /// Mutant: the ground let go.
    #[test]
    fn sloped_ground_holds_the_camera_as_it_holds_the_kill_cam() {
        let (mut app, grid) = crate::world::tests::banks_and_a_rut();
        let world = app.world_mut();
        world.init_resource::<AccumulatedMouseScroll>();
        world.init_resource::<SightMode>();
        world.init_resource::<CommittedAim>();
        world.init_resource::<ShownFill>();
        let camera = world
            .spawn((
                PlayerView,
                OrbitCamera::default(),
                Transform::IDENTITY,
                Projection::default(),
            ))
            .id();
        let kind = crate::kind::fixture();
        let tank = kind.spawn(&mut world.commands(), (Controlled, Transform::IDENTITY));
        world.flush();
        let [low, high] = kind.body().bounds();
        let turret = kind.body().views().commander.pivot;

        let mut alike = 0;
        // On the floor, on each bank, and before the rut.
        for (x, z) in [(0.0, -8.0), (-14.0, -8.0), (14.0, -8.0), (0.5, 0.0)] {
            let rise = (grid.height_at(x + 1.0, z) - grid.height_at(x - 1.0, z)) / 2.0;
            let up = Vec3::new(-rise, 1.0, 0.0).normalize();
            let stands = Transform::from_xyz(x, grid.height_at(x, z), z)
                .with_rotation(Quat::from_rotation_arc(Vec3::Y, up));
            *world.get_mut::<Transform>(tank).unwrap() = stands;
            let pivot = orbit_pivot(&stands, turret);
            for turn in 0..24_u8 {
                for pitch in [-30.0, -8.0, 5.0, 20.0, 35.0, 60.0, 85.0] {
                    let look = turned(f32::from(turn) * 15.0, pitch);
                    world.get_mut::<Transform>(camera).unwrap().rotation = look;
                    // Run anew, it finds the sight mode changed, and cuts to where the camera may stand.
                    (world.run_system_once(orbit_eye.pipe(place_orbit_camera))).unwrap();
                    let eye = world.get::<Transform>(camera).unwrap().translation;
                    let Projection::Perspective(lens) = world.get::<Projection>(camera).unwrap()
                    else {
                        panic!("the outside camera's lens is a perspective one");
                    };
                    let (lens, ball) = (lens.clone(), eye_ball(lens));
                    let case = format!("from ({x}, {z}), turned {turn} x 15, {pitch} up");
                    for corner in &lens.get_frustum_corners(-lens.near, -lens.far)[..4] {
                        let corner = eye + look * Vec3::from(*corner);
                        let above = corner.y - grid.height_at(corner.x, corner.z);
                        // Slack: the sweep's own tolerance.
                        assert!(above > -2e-3, "{case}: a corner stands at {above}");
                    }

                    let forward = Dir3::new(look * Vec3::NEG_Z).unwrap();
                    let kill_cam = (world.run_system_once(move |spatial: SpatialQuery| {
                        orbit_body(pivot, forward, ORBIT_FAR, |ray, max| {
                            let bare = ShownFill::default();
                            crate::world::ground_distance(&spatial, &bare, ball, ray, max)
                        })
                    }))
                    .unwrap();
                    let own = stands.compute_affine().inverse().transform_point3(kill_cam);
                    let off = (own - low.midpoint(high)).abs() - (high - low) / 2.0;
                    // From within the rut its edge hides the tank.
                    let bent = kill_cam.distance(pivot) < ORBIT_BEND;
                    if off.max_element() < ball + SAME || kill_cam.z > 4.0 || bent {
                        continue;
                    }
                    assert!(
                        eye.distance(kill_cam) < 1e-2,
                        "{case}: at {eye}, the kill cam at {kill_cam}"
                    );
                    alike += usize::from(kill_cam.distance(pivot) < ORBIT_FAR - SAME);
                }
            }
        }
        assert!(alike > 20, "the ground holds {alike} views");
    }

    /// A hall that the tank drives into hides it for no longer than a moment, and the camera comes in under
    /// its roof, though the far end of its path lies over that and the ways from there to the tank meet the
    /// roof farther back than the path does; and so it does under a floor that hangs lower than the pivot,
    /// close over the commander's head.
    /// Mutant: a path that ends at the pivot.
    #[test]
    fn the_camera_comes_in_under_the_roof_that_the_tank_is_under() {
        // Fixture: a hall 16 m long with a hole as of a tank in either end, at 4 m/s.
        const SPEED: f32 = 4.0;
        const LENGTH: f32 = 16.0;
        let [low, high] = crate::kind::fixture().body().bounds();
        let path = Bed::new(0.0, -8.0).path(Vec3::ZERO);
        for roof in [path.pivot.y + 0.35, path.eyes.y + path.ball + 0.05] {
            let middle = -LENGTH / 2.0;
            let mut boxes = vec![(
                Vec3::new(0.0, roof + 0.05, middle),
                Vec3::new(9.0, 0.1, LENGTH),
            )];
            for x in [-4.5, 4.5] {
                let side = Vec3::new(0.3, roof, LENGTH);
                boxes.push((Vec3::new(x, roof / 2.0, middle), side));
            }
            for z in [0.0, -LENGTH] {
                for x in [low.x - 1.6, high.x + 1.6] {
                    boxes.push((Vec3::new(x, roof / 2.0, z), Vec3::new(2.8, roof, 0.3)));
                }
                let foot = high.y + 0.1;
                let over = Vec3::new(high.x - low.x + 0.4, roof - foot, 0.3);
                boxes.push((Vec3::new(0.0, (foot + roof) / 2.0, z), over));
            }
            let way = (0..((11.0 + LENGTH - 6.0) / SPEED / FRAME) as u16)
                .map(|frame| Vec3::Z * (8.0 - SPEED * FRAME * f32::from(frame)));
            let (longest, _, eye) = Bed::new(0.0, -8.0).drive(way, &boxes);
            assert!(
                longest < HIDDEN_WAIT_S + MOMENT,
                "a roof {roof} m up: unseen for {longest} s"
            );
            assert!(eye.y < roof, "a roof {roof} m up: at {eye}");
        }
    }

    /// Driven through, a house takes the tank out of the player's sight for no longer than the camera waits
    /// and then needs to come in, it takes the camera in and out again once a wall at most, and behind the
    /// house the camera is back at once.
    /// Mutants: a wall that hides the tank left standing between them; a camera that stays in when the last
    /// wall is behind it.
    #[test]
    fn a_house_hides_the_tank_for_no_longer_than_a_moment() {
        // Fixture: three walls 5 m apart, each with a hole a tank wide, at 4 m/s.
        const SPEED: f32 = 4.0;
        const WALLS: [f32; 3] = [0.0, -5.0, -10.0];
        let [low, high] = crate::kind::fixture().body().bounds();
        let mut bed = Bed::new(0.0, -8.0);
        let mut boxes = Vec::new();
        for z in WALLS {
            let side = Vec3::new(6.0, 8.0, 0.3);
            for x in [low.x - 0.2 - side.x / 2.0, high.x + 0.2 + side.x / 2.0] {
                boxes.push((Vec3::new(x, side.y / 2.0, z), side));
            }
            let (foot, top) = (high.y + 0.2, 8.0);
            let over = Vec3::new(high.x - low.x + 0.4, top - foot, 0.3);
            let centre = Vec3::new((low.x + high.x) / 2.0, (foot + top) / 2.0, z);
            boxes.push((centre, over));
        }
        let way = (0..((8.0 - WALLS[2] + 2.0 * ORBIT_FAR) / SPEED / FRAME) as u16)
            .map(|frame| Vec3::Z * (8.0 - SPEED * FRAME * f32::from(frame)));
        let (longest, went, _) = bed.drive(way, &boxes);
        assert!(longest < HIDDEN_WAIT_S + MOMENT, "unseen for {longest} s");

        // Where it turns back in, having gone out by more than a step since it last turned.
        let (mut trips, mut nearest, mut out) = (0, ORBIT_FAR, 0.0_f32);
        for &at in &went {
            if at < out - bed.step() {
                trips += 1;
                (nearest, out) = (at, 0.0);
            }
            nearest = nearest.min(at);
            if at > nearest + bed.step() {
                out = out.max(at);
            }
        }
        assert!(trips <= WALLS.len(), "{trips} trips: {went:?}");
        assert!(went.last().unwrap() > &(ORBIT_FAR - 0.1), "{went:?}");
    }

    /// What the camera's path runs in for longer than a step is in its way while the look rests on it, and
    /// moves it no farther than a step while the look sweeps past, at 120 degrees a second: a wall of
    /// pieces that runs straight back from behind the tank. Just beside it, where it hides half of the tank
    /// from far back, the camera comes in to where the tank is in sight.
    /// Mutants: such a wall stood before at once, as a post is, or never in the way; each piece taken alone;
    /// the place nearest to it taken, where it is hidden too.
    #[test]
    fn a_wall_along_the_look_is_in_the_way_only_while_the_look_rests_on_it() {
        // Fixture: 5.5 m long, from 2 m behind the tank, each piece shorter than a step.
        let [_, high] = crate::kind::fixture().body().bounds();
        let face = high.z + 2.0;
        let bed = |yaw: f32| {
            let mut bed = Bed::new(yaw, -8.0);
            for piece in 0..11_u8 {
                let centre = Vec3::new(0.0, 8.0, face + 0.25 + 0.5 * f32::from(piece));
                bed.stand(centre, Vec3::new(0.3, 16.0, 0.5));
            }
            bed
        };
        for wheel in [0.0, 0.5, 0.7, 1.0] {
            // Fixture: where within a frame's turn the look meets the wall (degrees).
            for phase in [0.0, 0.5, 1.0, 1.5] {
                let case = format!("the wheel {wheel} in, from {phase} off");
                let mut bed = bed(phase - 30.0);
                bed.turn_wheel(wheel);
                let before = *bed.wait(SETTLED).last().unwrap();
                for frame in 1..=30_u8 {
                    bed.look(phase - 30.0 + 120.0 * FRAME * f32::from(frame), -8.0);
                    let (behind, _) = bed.frame(Vec3::ZERO);
                    let step = (behind - before).abs();
                    assert!(step < bed.step(), "{case}, frame {frame}: {step} m");
                }
                bed.look(0.0, -8.0);
                bed.wait(SETTLED);
                let (behind, eye) = bed.frame(Vec3::ZERO);
                assert!(eye.z < face, "{case}: {behind} m back, past its end");
            }
        }

        // Fixture: 3.5 degrees beside it, where the ball clears its end.
        let mut bed = bed(3.5);
        bed.wait(SETTLED);
        let (behind, eye) = bed.frame(Vec3::ZERO);
        let wall = (Vec3::new(0.0, 8.0, face + 2.75), Vec3::new(0.3, 16.0, 5.5));
        let hidden = bed.hidden(Vec3::ZERO, eye, &[wall]);
        assert!(hidden <= HIDDEN, "{behind} m back: {hidden}");
    }

    /// A wall in the camera's way that keeps coming nearer, as the look turns onto it or the tank backs to
    /// it, has the camera's ball in it for the wait at most: then the camera stands before it, however
    /// fast it comes.
    /// Mutant: the camera eased out of a wall, which one that comes on outruns.
    #[test]
    fn a_wall_that_comes_nearer_has_the_camera_in_it_no_longer_than_the_wait() {
        let [_, high] = crate::kind::fixture().body().bounds();
        // Fixture: a wall 0.25 m thick along the tank, 2.5 m off its side, that the look turns onto at 15
        // degrees a second, and one 0.9 m thick across, 22 m behind it, that it backs to at 3 m/s: the
        // wall, the turn, the speed and for how long (s).
        let beside = (
            Vec3::new(high.x + 2.5, 8.0, 4.0),
            Vec3::new(0.25, 16.0, 30.0),
        );
        let behind = (
            Vec3::new(0.0, 8.0, high.z + 22.45),
            Vec3::new(20.0, 16.0, 0.9),
        );
        for ((centre, size), turn, speed, seconds) in [
            (beside, 15.0, 0.0, 40.0 / 15.0),
            (behind, 0.0, 3.0, 20.0 / 3.0),
        ] {
            let mut bed = Bed::new(0.0, -8.0);
            bed.stand(centre, size);
            let ball = bed.path(Vec3::ZERO).ball;
            let within = (0..(seconds / FRAME) as usize).filter(|&frame| {
                let gone = frame as f32 * FRAME;
                bed.look(turn * gone, -8.0);
                let (_, eye) = bed.frame(Vec3::Z * speed * gone);
                // Slack: the sweep's own tolerance.
                off(eye, centre, size) < ball - 2e-3
            });
            let within = within.count() as f32 * FRAME;
            assert!(
                // The frames that it comes in on and goes out on may count beside the wait.
                within <= HIDDEN_WAIT_S + 2.0 * FRAME,
                "turning {turn} degrees a second, backing at {speed} m/s: in it {within} s"
            );
        }
    }
}
