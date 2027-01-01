//! What stands in the outside camera's way, and how the camera gets out of it.
//!
//! The camera stands on one line ([`Line`]): from the orbit's pivot, close over the turret's roof, back
//! along the view axis. A place on it is its distance behind the pivot (m), less than zero ahead of it.
//! Moving on that line turns neither the look nor the aim, which is picked from the pivot on
//! ([`OrbitCamera::past_pivot`](super::OrbitCamera::past_pivot)).
//!
//! One thing is in its way, and the law asks of nothing what it is ([`Surroundings::along`]): what hides
//! the tank from the player, and what holds more of the line than the camera steps past unnoticed
//! ([`STEP_PAST`]), a roof along the look or a wall met end-on. The camera stands before it, and one
//! remembered distance follows that place, in quickly and out slowly ([`Room`]); nothing else writes it.
//! What is not in its way (a post, a beam, a wall crossed, its own tank) it only never stands in
//! ([`Met::stand`]). The ground, the rubble shown on it and the map's edge have no far side, so it
//! follows them at once both ways, as the look tips. The wheel's distance stays the farthest it stands.
//!
//! A frame sweeps the ball along the line twice, lays it against what stands at either end, and casts
//! [`SAMPLES`] rays, up to [`LOOKS`] times as many while the tank is hidden, all in the terrain layer.
//! The loose pieces, as they are drawn, and the tanks are hulls tested here, and the rubble is the
//! surface shown, since a net client has no colliders of theirs in that layer.

use avian3d::prelude::{Collider, SpatialQuery, SpatialQueryFilter};
use bevy::ecs::entity::EntityHashMap;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::shape::{Aabb3d, RayCast3d};

use super::{
    COME_IN_PER_S, HIDDEN_SHARE, HIDDEN_WAIT_S, ORBIT_FAR, PIVOT_AHEAD, RETURN_PER_S, SEEN_HOLD_S,
    STEP_PAST,
};
use crate::Layer;
use crate::construction::view::DrawnPieces;
use crate::fill::ShownFill;
use crate::kind::Kind;
use crate::tank::Tank;
use crate::track::oracle::HullField;
use crate::world::{NoFarSide, rubble_met, terrain_met};

/// Resolution: how finely the picture of the tank is sampled, across and up, each sample standing for as
/// much of it. A post hides one column at most and a beam one row, which [`HIDDEN_SHARE`] lets pass; two
/// of either are over it. What stands low behind the tank reaches the second row at 3/10 of the picture.
const COLUMNS: usize = 4;
const ROWS: usize = 5;
const SAMPLES: usize = COLUMNS * ROWS;

/// How many samples may be hidden.
const HIDDEN: usize = (HIDDEN_SHARE * SAMPLES as f32) as usize;
const _: () = assert!(
    ROWS <= HIDDEN && COLUMNS <= HIDDEN && HIDDEN < 2 * ROWS && HIDDEN < 2 * COLUMNS,
    "assets/ui/camera.ron: hidden_share: author a share that lets one column or one row of the \
     samples pass, and not two"
);

/// Resolution: how many times a frame the tank is looked for, each time from where the last look's ways
/// to it are free, which bounds what a frame casts. Just beside a wall along the look the third look is
/// the first to see it.
const LOOKS: usize = 3;

/// Resolution: how near (m) to where its way ends the remembered distance is there. An easing never
/// arrives: in `f32` it stops short by some of its last digits, and the camera would never rest.
const THERE: f32 = 1e-3;

/// The line the camera stands on.
#[derive(Clone, Copy)]
pub(super) struct Line {
    pub(super) pivot: Vec3,
    pub(super) back: Dir3,
    /// The radius (m) of the camera's own ball ([`super::eye_ball`]).
    pub(super) ball: f32,
}

impl Line {
    pub(super) fn at(&self, behind: f32) -> Vec3 {
        self.pivot + self.back * behind
    }

    /// How far behind the pivot `place` lies.
    fn behind(&self, place: Vec3) -> f32 {
        (place - self.pivot).dot(*self.back)
    }
}

/// What the camera's line meets, up to the farthest the wheel lets it stand.
pub(super) struct Met {
    /// How far back what is in the camera's way lets it stand.
    pub(super) way: f32,
    /// How far back it stands in none of that: from `way` to here the tank is only hidden.
    wall: f32,
    /// The stretches in which the ball touches what is not in its way: what it steps past, its own tank,
    /// and the ground, from where that stops it on.
    posts: Vec<[f32; 2]>,
}

impl Met {
    /// Where the camera stands that its dolly and its [`Room`] leave at `wish`: there, or before what
    /// stands there. Where nothing is free down to [`PIVOT_AHEAD`] of the pivot, it stands there.
    pub(super) fn stand(&self, wish: f32) -> f32 {
        before(&self.posts, wish).max(-PIVOT_AHEAD)
    }
}

#[derive(SystemParam)]
pub(super) struct Surroundings<'w, 's> {
    spatial: SpatialQuery<'w, 's>,
    no_far_side: Query<'w, 's, (), NoFarSide>,
    rubble: Res<'w, ShownFill>,
    pieces: DrawnPieces<'w, 's>,
    tanks: Query<'w, 's, (Entity, &'static Transform, &'static Kind), With<Tank>>,
    hulls: Local<'s, HullField>,
}

impl Surroundings<'_, '_> {
    /// What the line of the camera behind the tank `own` meets.
    pub(super) fn along(&mut self, own: Entity, line: Line) -> Met {
        let (_, own_at, own_kind) = (self.tanks.get(own))
            .expect("the controlled tank carries its kind and its pose from spawn");

        // The ball there and back: a thing's near side, and its far side.
        let whole = PIVOT_AHEAD + ORBIT_FAR;
        let sweep = |from: f32, toward: Dir3| {
            let ray = Ray3d::new(line.at(from), toward);
            terrain_met(&self.spatial, line.ball, ray, whole)
        };
        let terrain = SpatialQueryFilter::from_mask(Layer::Terrain);
        let touching = |at: f32| {
            let ball = Collider::sphere(line.ball);
            (self.spatial).shape_intersections(&ball, line.at(at), Quat::IDENTITY, &terrain)
        };
        let from_pivot = Ray3d::new(line.pivot, line.back);
        let mut ground =
            rubble_met(&self.rubble, line.ball, from_pivot, ORBIT_FAR).unwrap_or(ORBIT_FAR);
        let mut sides: EntityHashMap<[Option<f32>; 2]> = default();
        // What the ball is in at an end has no side there, whatever the sweep from that end says of it.
        for entity in touching(-PIVOT_AHEAD) {
            sides.entry(entity).or_default()[NEAR] = Some(f32::NEG_INFINITY);
        }
        for entity in touching(ORBIT_FAR) {
            sides.entry(entity).or_default()[FAR] = Some(f32::INFINITY);
        }
        for hit in sweep(-PIVOT_AHEAD, line.back) {
            let near = hit.distance - PIVOT_AHEAD;
            if self.no_far_side.contains(hit.entity) {
                ground = ground.min(near.max(0.0));
            }
            sides.entry(hit.entity).or_default()[NEAR].get_or_insert(near);
        }
        for hit in sweep(ORBIT_FAR, -line.back) {
            sides.entry(hit.entity).or_default()[FAR].get_or_insert(ORBIT_FAR - hit.distance);
        }
        // A thing with one side alone is an edge that the ball grazes: one sweep's rounding touches it and
        // the other's does not, so there is nothing of it to stand in.
        let mut things: Vec<[f32; 2]> = (sides.iter())
            .filter(|&(&entity, _)| !self.no_far_side.contains(entity))
            .filter_map(|(_, &[near, far])| Some([near?, far?]))
            .collect();

        let start = line.at(-PIVOT_AHEAD);
        let touched = |hulls: &HullField, stretches: &mut Vec<[f32; 2]>| {
            let met = hulls.stretches(start, *line.back, whole, line.ball);
            stretches.extend(met.map(|stretch| stretch.map(|at| at - PIVOT_AHEAD)));
        };
        // The own tank is never in the way, and hides nothing of itself.
        let mut posts = vec![[ground, f32::INFINITY]];
        self.hulls.clear();
        push_box(&mut self.hulls, own_kind, own_at);
        touched(&self.hulls, &mut posts);

        let eye = line.at(ground);
        let middle = line.pivot.midpoint(eye);
        let reach = line.pivot.distance(eye) / 2.0 + own_kind.body().contact_radius();
        self.hulls.clear();
        self.pieces.near(middle, reach, &mut self.hulls);
        for (tank, at, kind) in &self.tanks {
            let near = reach + kind.body().contact_radius();
            if tank != own && at.translation.distance(middle) <= near {
                push_box(&mut self.hulls, kind, at);
            }
        }
        touched(&self.hulls, &mut things);

        // Joined where they overlap, nearest first: a wall is as long as its pieces together.
        things.sort_unstable_by(|a, b| a[NEAR].total_cmp(&b[NEAR]));
        let mut runs: Vec<[f32; 2]> = Vec::new();
        for [near, far] in things {
            match runs.last_mut() {
                Some(run) if near <= run[FAR] => run[FAR] = run[FAR].max(far),
                _ => runs.push([near, far]),
            }
        }
        // In the way by its length: what reaches behind the pivot and holds more of the line, as far as
        // the line goes, than the camera steps past. The ball's own size across does not count: the
        // thinnest wire holds that much.
        let long = |[near, far]: &[f32; 2]| {
            let held = far.min(ORBIT_FAR) - near.max(-PIVOT_AHEAD);
            *far > 0.0 && held > STEP_PAST + 2.0 * line.ball
        };
        let wall = (runs.iter().find(|run| long(run)))
            .map_or(ORBIT_FAR, |run| run[NEAR].max(-PIVOT_AHEAD));
        posts.extend(runs.into_iter().filter(|run| !long(run)));

        let places = picture(own_kind, own_at, line);
        let look = |from: f32| {
            hidden(places.map(|place| {
                let (toward, length) = Dir3::new_and_length(line.at(from) - place).ok()?;
                let solid = (self.spatial).cast_ray(place, toward, length, true, &terrain);
                let loose = (self.hulls).stretches(place, *toward, length, 0.0);
                (solid.map(|hit| hit.distance).into_iter())
                    .chain(loose.map(|[near, _]| near.max(0.0)))
                    .chain(self.rubble.0.cast(place, *toward, length))
                    .reduce(f32::min)
                    .map(|met| line.behind(place + toward * met))
            }))
        };
        // The tank is looked for from the farthest place the camera could stand, and while it is hidden,
        // from where the ways to it say they are free: beside a wall they tell of a place that it is
        // hidden from too.
        let mut way = wall;
        for _ in 0..LOOKS {
            let Some(cut) = look(before(&posts, way)) else {
                break;
            };
            way = before(&posts, cut.min(way));
        }
        Met { way, wall, posts }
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

/// Places spread evenly over what the player looks at: the tank's outline as the camera sees it along its
/// line, and the view over it up to the pivot, which the middle of the screen passes through. Each is
/// where the sight meets the box about the tank, so that what lies on its decks is no more in the way
/// than they are; over the box, where it passes the pivot.
fn picture(kind: &Kind, at: &Transform, line: Line) -> [Vec3; SAMPLES] {
    let to_tank = at.rotation.inverse();
    let pivot = to_tank * (line.pivot - at.translation);
    // Never from under its tracks, where the ground is.
    let mut along = to_tank * -*line.back;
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
    let share = |nth: usize, of: usize| (nth as f32 + 0.5) / of as f32;
    std::array::from_fn(|n| {
        let x = left.lerp(right, share(n % COLUMNS, COLUMNS));
        // No line from corner to corner leaves the outline, and its edge is such lines.
        let [foot, top] = spread(corners.iter().flat_map(|from| {
            (corners.iter())
                .filter(move |to| from.x <= x && x < to.x)
                .map(move |to| from.y.lerp(to.y, (x - from.x) / (to.x - from.x)))
        }));
        let y = foot.lerp(top.max(0.0), share(n / COLUMNS, ROWS));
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

/// From a place that more than [`HIDDEN`] of the samples are hidden from, how far behind the pivot the
/// way to them is free again, as what has `cut` each off tells, or `None` for a sample in sight. Never
/// less than nothing: from the pivot itself the camera looks past whatever stands behind it.
fn hidden(cut: [Option<f32>; SAMPLES]) -> Option<f32> {
    let mut cut = cut.map(|cut| cut.unwrap_or(f32::INFINITY));
    cut.sort_unstable_by(f32::total_cmp);
    (cut[HIDDEN] < f32::INFINITY).then_some(cut[HIDDEN].max(0.0))
}

/// The sides of a stretch, by their index in it.
const NEAR: usize = 0;
const FAR: usize = 1;

/// The place nearest to `at` toward the pivot that lies in none of `posts`: the ball stands before a
/// thing, never in it, and only its dolly or its [`Room`] carries it past.
fn before(posts: &[[f32; 2]], mut at: f32) -> f32 {
    while let Some([near, _]) = posts.iter().find(|[near, far]| *near < at && at < *far) {
        at = *near;
    }
    at
}

/// How far behind the pivot what is in the camera's way lets it stand, as it follows [`Met::way`].
#[derive(Clone, Copy)]
pub(super) struct Room {
    /// The tank it was made for: another one's begins anew.
    pub(super) tank: Entity,
    pub(super) back: f32,
    /// How long the way has ended nearer than that, up to [`HIDDEN_WAIT_S`]; what flies past adds to it
    /// and takes it off again.
    hidden_s: f32,
    /// How long it has gone on farther since, up to [`SEEN_HOLD_S`].
    seen_s: f32,
}

impl Room {
    pub(super) fn new(tank: Entity, way: f32) -> Self {
        Self {
            tank,
            back: way,
            hidden_s: 0.0,
            seen_s: 0.0,
        }
    }

    /// `dt` seconds on, with `met` in the way. In once the way has ended nearer for the wait, so that a
    /// look swept past a wall's end moves nothing: at once out of what it would stand in, which outruns
    /// an easing as it comes nearer, and quickly on to where the tank is in sight. Out slowly, once the
    /// way has gone on farther for the hold without a break, so that a house's rooms do not pump it.
    /// Within [`THERE`] of where the way ends the camera is there, and resting there counts toward
    /// neither: however long a wall stands, the hold begins when it is gone.
    pub(super) fn follow(&mut self, met: &Met, dt: f32) {
        let way = met.way;
        if (way - self.back).abs() < THERE {
            self.back = way;
        }
        let per_s = if way < self.back {
            self.hidden_s = (self.hidden_s + dt).min(HIDDEN_WAIT_S);
            self.seen_s = 0.0;
            (self.hidden_s >= HIDDEN_WAIT_S).then_some(COME_IN_PER_S)
        } else {
            self.hidden_s = (self.hidden_s - dt).max(0.0);
            self.seen_s = if way > self.back {
                (self.seen_s + dt).min(SEEN_HOLD_S)
            } else {
                0.0
            };
            (self.seen_s >= SEEN_HOLD_S).then_some(RETURN_PER_S)
        };
        if let Some(per_s) = per_s {
            let from = self.back.min(met.wall);
            self.back = from + (way - from) * super::eased(per_s, dt);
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
        ORBIT_ZOOM_SPEED, OrbitCamera, eye_ball, orbit_body, orbit_eye, orbit_pivot,
        place_orbit_camera,
    };
    use super::*;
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
    const SETTLED: f32 = 8.0;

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
            let scroll = |bed: &mut Self, units: f32| {
                let world = bed.app.world_mut();
                world.resource_mut::<AccumulatedMouseScroll>().delta.y = units;
            };
            scroll(self, units);
            self.frame(Vec3::ZERO);
            scroll(self, 0.0);
        }

        /// The line the camera stands on behind the tank `at`.
        fn line(&self, at: Vec3) -> Line {
            let world = self.app.world();
            let Projection::Perspective(lens) = world.get::<Projection>(self.camera).unwrap()
            else {
                panic!("the outside camera's lens is a perspective one");
            };
            let views = world.get::<TankViews>(self.tank).unwrap();
            Line {
                pivot: orbit_pivot(&Transform::from_translation(at), views.commander.pivot),
                back: world.get::<Transform>(self.camera).unwrap().back(),
                ball: eye_ball(lens),
            }
        }

        /// A place before the given `sample` of the tank at the origin, on its way to the eye.
        fn before(&self, sample: usize) -> Vec3 {
            let line = self.line(Vec3::ZERO);
            let places = picture(crate::kind::fixture(), &Transform::IDENTITY, line);
            places[sample].lerp(line.at(ORBIT_FAR), 0.4)
        }

        fn stand(&mut self, centre: Vec3, size: Vec3) -> Entity {
            stand_box(self.app.world_mut(), centre, size)
        }

        /// One frame with the tank `at`: how far behind its pivot the camera stands, and where. It
        /// stands on its line, and the aim is picked from the pivot on, or from the camera ahead of it.
        fn frame(&mut self, at: Vec3) -> (f32, Vec3) {
            let world = self.app.world_mut();
            world.get_mut::<Transform>(self.tank).unwrap().translation = at;
            (world.resource_mut::<Time>()).advance_by(Duration::from_secs_f32(FRAME));
            self.app.update();
            let world = self.app.world();
            let pivot = self.line(at).pivot;
            let body = world.get::<Transform>(self.camera).unwrap();
            let behind = (pivot - body.translation).dot(*body.forward());
            let orbit = world.get::<OrbitCamera>(self.camera).unwrap();
            let aim = orbit.past_pivot(Ray3d::new(body.translation, body.forward()));
            let from = pivot + body.forward() * (-behind).max(0.0);
            assert!(
                body.translation.distance(pivot - body.forward() * behind) < SAME
                    && aim.origin.distance(from) < SAME
                    && aim.direction == body.forward(),
                "{behind} m behind {pivot} the camera stands at {} and aims from {}",
                body.translation,
                aim.origin
            );
            assert!(behind > -PIVOT_AHEAD - SAME, "{behind} m behind the pivot");
            // What is in the way is no word of the wheel's.
            assert!((orbit.target_zoom - self.wheel).abs() < SAME);
            (behind, body.translation)
        }

        /// The farthest the camera steps at once: past what it steps past, and its own size across.
        fn step(&self) -> f32 {
            STEP_PAST + 2.0 * self.line(Vec3::ZERO).ball
        }

        /// How far behind its pivot the camera stands on each frame of `seconds`.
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

    /// The player loses sight of the tank for no longer than a moment, and the camera moves for nothing
    /// less: it comes in front of a wall, a heap of drawn pieces and another tank, the last two without a
    /// collider, and stays where it was for a thin post, a few bricks, rubble on the tank's own deck, and
    /// a wall that is gone before the wait is over. Once the way is free it holds, however long it has
    /// rested and though it went out to where it rests, then goes back, slower than it came.
    /// Mutants: pieces or tanks left out; any hidden sample enough; the samples in the tank's middle; the
    /// wait or the hold skipped; the hold counted while the camera rests where its way ends; a camera
    /// that never arrives there; the way out at the way in's pace.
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
        // Before one column of the samples.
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
        let mut went = Vec::new();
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
            bed.app.world_mut().despawn(standing);
            went = bed.wait(SETTLED);
            let held = &went[..(SEEN_HOLD_S / 2.0 / FRAME) as usize];
            let rests = held.iter().all(|at| (at - near).abs() < SAME);
            assert!(rests && went_out(&went), "from {nearer:?}: {went:?}");
        }
        // For how many frames it goes until half of the way is behind it.
        let half_way = |stood: &[f32]| {
            let (from, to) = (stood[0], stood[stood.len() - 1]);
            let gone = |share: f32| {
                (stood.iter()).position(|at| (at - from).abs() > (to - from).abs() * share)
            };
            gone(0.5).unwrap() - gone(0.01).unwrap()
        };
        let (came, went) = (half_way(&came), half_way(&went));
        assert!(
            went > 2 * came,
            "half of the way in {came} frames, out {went}"
        );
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
                    let stood = bed.wait(SEEN_HOLD_S);
                    let (behind, eye) = bed.frame(Vec3::ZERO);
                    let holds = if hides {
                        eye.z < face
                    } else {
                        stood.iter().all(|at| (at - ORBIT_FAR).abs() < SAME)
                    };
                    assert!(
                        holds,
                        "shipped tank {n}, {height} m high {gap} m behind it, yaw {yaw}: {behind} m"
                    );
                }
            }
        }
    }

    /// The player never looks out of the ground, their own tank or a wall that their line crosses: driving
    /// under what is left of a wall, whichever way they look across it, and looking up from behind, the
    /// near plane's ball touches none of them. The ground stops the camera, and lets it go, on the frame
    /// the look tips.
    /// Mutants: the ball's own size left out; a place in the wall that stands ahead of the pivot not
    /// looked for, or one farther ahead taken; the own tank left out; the ground.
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
            // Fixture: 3 m of a wall, from just over the tank's roof up.
            let (centre, size) = (Vec3::new(0.0, high.y + 1.6, 0.0), Vec3::new(16.0, 3.0, 0.3));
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
                    !walled || off(eye, centre, size) >= least,
                    "in the wall: {case}"
                );
                let own = off(eye - at, low.midpoint(high), high - low);
                assert!(own >= least, "in the tank: {case}");
            }
        }

        // Brought in by a wall, the camera is in a beam that runs along its line from 3 m behind the pivot
        // to 3 m ahead of it; it goes no farther ahead than it may (`Bed::frame`).
        let mut bed = Bed::new(0.0, 0.0);
        let pivot = bed.line(Vec3::ZERO).pivot;
        bed.stand(pivot, Vec3::new(0.3, 0.3, 6.0));
        bed.stand(Vec3::Z * (pivot.z + 2.9), Vec3::new(20.0, 16.0, 0.3));
        let stood = bed.wait(SETTLED);
        assert!(
            (stood.last().unwrap() + PIVOT_AHEAD).abs() < SAME,
            "in a beam: {stood:?}"
        );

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
            let line = bed.line(Vec3::ZERO);
            let ridge = || Surface::ridge([CREST, CREST + 1.0], line.pivot.y, 0.5);
            let heap = ridge();
            let over = |eye: Vec3| {
                (heap.facet(eye.xz())).map_or(f32::INFINITY, |(top, rise)| {
                    (eye.y - top) / (1.0 + rise.length_squared()).sqrt()
                })
            };
            let end = line.at(ORBIT_FAR);
            assert!(
                end.z > CREST && over(end) > line.ball,
                "fixture: the line is free again behind the heap"
            );
            bed.frame(Vec3::ZERO);
            bed.app.insert_resource(ShownFill(ridge()));
            for step in 0..=40_u8 {
                let (behind, eye) = bed.frame(Vec3::NEG_Z * 0.25 * f32::from(step));
                // An eighth of the ball may dip in ([`rubble_met`]); slack: the cast's rounding.
                assert!(
                    eye.z < CREST && over(eye) > line.ball * 7.0 / 8.0 - SAME,
                    "{pitch} up, step {step}: {behind} m behind, at {eye}, {} m over it",
                    over(eye)
                );
            }
        }

        // Close behind the tank and as high, steep, so that the camera looks down over it.
        let [_, high] = crate::kind::fixture().body().bounds();
        let mut bed = Bed::new(0.0, -20.0);
        let line = bed.line(Vec3::ZERO);
        let heap = ShownFill(Surface::ridge([high.z + 1.5, high.z + 2.0], high.y, 8.0));
        let back = Ray3d::new(line.pivot, line.back);
        assert!(
            rubble_met(&heap, line.ball, back, ORBIT_FAR).is_none(),
            "fixture: the line passes over it"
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
        // Fixture: where the dolly is quick, and where it is so slow that it is in the post for frames, a
        // thin one: so close before the eye a thick one hides the tank.
        for (at, thick) in [(9.0, 0.1), (9.0, 0.4), (16.0, 0.1)] {
            let mut bed = Bed::new(0.0, -8.0);
            bed.turn_wheel(1.0);
            bed.wait(SETTLED);
            post(&mut bed, Vec3::Z * at, thick);
            bed.turn_wheel(0.0);
            // Sooner than the hold: nothing has hidden the tank.
            let went = bed.wait(SEEN_HOLD_S / 2.0);
            assert!(went_out(&went), "{thick} m thick, {at} m back: {went:?}");
        }

        for thick in [0.1, 0.4] {
            let mut bed = Bed::new(0.0, -8.0);
            bed.turn_wheel((ORBIT_FAR - 9.0) / (ORBIT_FAR - super::super::ORBIT_NEAR));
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
                let line = bed.line(TANK);
                // A post whose corner the ball touches, 9 m back.
                let right = line.back.cross(Vec3::Y).normalize() * -1.0;
                let corner = line.at(9.0) + right * line.ball;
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

    /// On sloped ground too the picture begins above it, and the ground puts the outside camera where it
    /// puts the kill cam ([`orbit_body`]), unless that is in the own tank.
    /// Mutants: the ground let go; the ground told from where the sweep begins, ahead of the pivot.
    #[test]
    fn sloped_ground_holds_the_camera_as_it_holds_the_kill_cam() {
        let (mut app, grid) = crate::world::tests::banks_and_a_rut();
        let world = app.world_mut();
        world.init_resource::<AccumulatedMouseScroll>();
        world.init_resource::<SightMode>();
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
                    if off.max_element() < ball + SAME || kill_cam.z > 4.0 {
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

    /// Under a roof the camera stays under it, though the far end of its line lies over it and the ways from
    /// there to the tank meet the roof farther back than the line does.
    /// Mutant: the place those ways tell of taken without a look from there.
    #[test]
    fn the_camera_stays_under_the_roof_that_the_tank_is_under() {
        // Fixture: a hall 16 m long with a hole as of a tank in either end, at 4 m/s.
        const SPEED: f32 = 4.0;
        const LENGTH: f32 = 16.0;
        let [low, high] = crate::kind::fixture().body().bounds();
        let mut bed = Bed::new(0.0, -8.0);
        let roof = bed.line(Vec3::ZERO).pivot.y + 0.35;
        let middle = -LENGTH / 2.0;
        bed.stand(
            Vec3::new(0.0, roof + 0.05, middle),
            Vec3::new(9.0, 0.1, LENGTH),
        );
        for x in [-4.5, 4.5] {
            bed.stand(
                Vec3::new(x, roof / 2.0, middle),
                Vec3::new(0.3, roof, LENGTH),
            );
        }
        for z in [0.0, -LENGTH] {
            for x in [low.x - 1.6, high.x + 1.6] {
                bed.stand(Vec3::new(x, roof / 2.0, z), Vec3::new(2.8, roof, 0.3));
            }
            let foot = high.y + 0.1;
            bed.stand(
                Vec3::new(0.0, (foot + roof) / 2.0, z),
                Vec3::new(high.x - low.x + 0.4, roof - foot, 0.3),
            );
        }
        let mut z = 8.0;
        while z > 3.0 - LENGTH {
            let (behind, eye) = bed.frame(Vec3::Z * z);
            // From when the tank is in it.
            assert!(
                z > -5.0 || eye.y < roof,
                "at {z}: {behind} m behind, {} m over the roof",
                eye.y - roof
            );
            z -= SPEED * FRAME;
        }
    }

    /// From room to room of a house the camera comes closer, but for its step before a wall that passes
    /// over it, and it goes back out once, behind the house.
    /// Mutants: no hold; a hold that the next wall does not begin anew.
    #[test]
    fn a_house_does_not_pump_the_camera() {
        // Fixture: three walls 5 m apart, each with a hole a tank wide, at 4 m/s.
        const SPEED: f32 = 4.0;
        const WALLS: [f32; 3] = [0.0, -5.0, -10.0];
        let [low, high] = crate::kind::fixture().body().bounds();
        let mut bed = Bed::new(0.0, -8.0);
        for z in WALLS {
            let side = Vec3::new(6.0, 8.0, 0.3);
            for x in [low.x - 0.2 - side.x / 2.0, high.x + 0.2 + side.x / 2.0] {
                bed.stand(Vec3::new(x, side.y / 2.0, z), side);
            }
            let (foot, top) = (high.y + 0.2, 8.0);
            let over = Vec3::new(high.x - low.x + 0.4, top - foot, 0.3);
            bed.stand(
                Vec3::new((low.x + high.x) / 2.0, (foot + top) / 2.0, z),
                over,
            );
        }
        let mut z = 8.0;
        let mut nearest = f32::INFINITY;
        // Until the last wall has passed the camera too.
        while z > WALLS[2] - 5.0 {
            let (behind, _) = bed.frame(Vec3::Z * z);
            assert!(
                behind <= nearest + bed.step(),
                "at {z}: {nearest} m, then {behind} m"
            );
            nearest = nearest.min(behind);
            z -= SPEED * FRAME;
        }
        assert!(nearest < 3.0, "in the house it stood {nearest} m off");
        // Fixture: beyond the wheel's reach of the last wall.
        let went: Vec<f32> = (0..(3.0 * ORBIT_FAR / SPEED / FRAME) as usize)
            .map(|frame| bed.frame(Vec3::Z * (z - SPEED * FRAME * frame as f32)).0)
            .collect();
        assert!(went_out(&went), "behind the house: {went:?}");
    }

    /// What the camera's line runs in for longer than a step is in its way while the look rests on it, and
    /// moves it no farther than a step while the look sweeps past, at 120 degrees a second: a wall of
    /// pieces that runs straight back from behind the tank. Just beside it, where it hides half of the tank
    /// from far back, the camera comes in to where the tank is in sight.
    /// Mutants: such a wall stood before at once, as a post is, or never in the way; each piece taken alone;
    /// the place that the first look's ways tell of taken without a look from there, or the second's.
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
                bed.wait(2.0 * SEEN_HOLD_S);
                let (behind, eye) = bed.frame(Vec3::ZERO);
                assert!(eye.z < face, "{case}: {behind} m back, past its end");
            }
        }

        // Fixture: 3.5 degrees beside it, where the ball clears its end.
        let mut bed = bed(3.5);
        bed.wait(SETTLED);
        let (behind, eye) = bed.frame(Vec3::ZERO);
        let wall = Aabb3d::new(Vec3::new(0.0, 8.0, face + 2.75), Vec3::new(0.15, 8.0, 2.75));
        let line = bed.line(Vec3::ZERO);
        let cut = picture(crate::kind::fixture(), &Transform::IDENTITY, line).map(|place| {
            let way = Ray3d::new(place, Dir3::new(eye - place).unwrap());
            RayCast3d::from_ray(way, place.distance(eye)).aabb_intersection_at(&wall)
        });
        assert!(hidden(cut).is_none(), "{behind} m back: {cut:?}");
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
            let ball = bed.line(Vec3::ZERO).ball;
            let within = (0..(seconds / FRAME) as usize).filter(|&frame| {
                let gone = frame as f32 * FRAME;
                bed.look(turn * gone, -8.0);
                let (_, eye) = bed.frame(Vec3::Z * speed * gone);
                // Slack: the sweep's own tolerance.
                off(eye, centre, size) < ball - 2e-3
            });
            let within = within.count() as f32 * FRAME;
            assert!(
                within <= HIDDEN_WAIT_S + FRAME,
                "turning {turn} degrees a second, backing at {speed} m/s: in it {within} s"
            );
        }
    }
}
