//! What stands in the outside camera's way, and how the camera gets out of it.
//!
//! The camera stands on one line ([`Line`]): from the orbit's pivot, close over the turret's roof, back
//! along the view axis. A place on it is its distance behind the pivot (m), less than zero ahead of it.
//! Moving on that line turns neither the look nor the aim, which is picked from the pivot on
//! ([`OrbitCamera::past_pivot`](super::OrbitCamera::past_pivot)).
//!
//! Two laws place it, and neither asks what a thing is:
//!
//! * SIGHT: it stands no farther back than from where the player sees the tank ([`seen_from`]), and
//!   follows that place in quickly and out slowly ([`Room`]).
//! * ROOM: its ball touches nothing solid ([`stand`]). The ground and the map's edge have no far side,
//!   so it follows them at once both ways, as the look tips.
//!
//! Neither writes the wheel's distance, which stays the farthest the camera stands.
//!
//! A frame casts [`SAMPLES`] rays and sweeps the ball along the line twice, against the terrain layer. The
//! loose pieces, as they are drawn, and the tanks are hulls tested here, since a net client has no
//! colliders of theirs in that layer.

use avian3d::prelude::{SpatialQuery, SpatialQueryFilter};
use bevy::ecs::entity::EntityHashMap;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::{
    HIDDEN_SHARE, HIDDEN_WAIT_S, ORBIT_FAR, ORBIT_ZOOM_GLIDE, PIVOT_AHEAD, RETURN_PER_S,
    SEEN_HOLD_S,
};
use crate::Layer;
use crate::construction::view::DrawnPieces;
use crate::kind::Kind;
use crate::tank::Tank;
use crate::track::oracle::HullField;
use crate::world::{NoFarSide, terrain_met};

/// Resolution: how finely the picture of the tank is sampled, across and up. A thing thinner than a
/// column's share of it hides one column at most, which [`HIDDEN_SHARE`] lets pass; whatever hides one
/// whole row is over it.
const COLUMNS: usize = 4;
const ROWS: usize = 3;
const SAMPLES: usize = COLUMNS * ROWS;

/// How many samples may be hidden.
const HIDDEN: usize = (HIDDEN_SHARE * SAMPLES as f32) as usize;
const _: () = assert!(
    ROWS <= HIDDEN && HIDDEN < COLUMNS,
    "assets/ui/camera.ron: hidden_share: author a share that lets one column of the samples pass, \
     and not one row"
);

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
    /// How far back the player still sees the tank.
    pub(super) seen: f32,
    /// How far back the ground and the map's edge let the ball go.
    pub(super) ground: f32,
    /// The stretches in which the ball touches something else.
    pub(super) solids: Vec<[f32; 2]>,
}

#[derive(SystemParam)]
pub(super) struct Surroundings<'w, 's> {
    spatial: SpatialQuery<'w, 's>,
    no_far_side: Query<'w, 's, (), NoFarSide>,
    pieces: DrawnPieces<'w, 's>,
    tanks: Query<'w, 's, (Entity, &'static Transform, &'static Kind), With<Tank>>,
    hulls: Local<'s, HullField>,
}

impl Surroundings<'_, '_> {
    /// What the line of the camera behind the tank `own`, turned as `look`, meets.
    pub(super) fn along(&mut self, own: Entity, line: Line, look: Quat) -> Met {
        let (_, own_at, own_kind) = (self.tanks.get(own))
            .expect("the controlled tank carries its kind and its pose from spawn");

        // The ball there and back: a thing's near side, and its far side.
        let whole = PIVOT_AHEAD + ORBIT_FAR;
        let sweep = |from: f32, toward: Dir3| {
            terrain_met(
                &self.spatial,
                line.ball,
                Ray3d::new(line.at(from), toward),
                whole,
            )
        };
        // A ball that starts in a thing leaves it unmet, or meets it at once.
        let mut far_sides: EntityHashMap<f32> = (sweep(ORBIT_FAR, -line.back).iter())
            .filter(|hit| hit.distance > 0.0 && !self.no_far_side.contains(hit.entity))
            .map(|hit| (hit.entity, ORBIT_FAR - hit.distance))
            .collect();
        let mut ground = ORBIT_FAR;
        let mut solids = Vec::new();
        for hit in sweep(-PIVOT_AHEAD, line.back) {
            let near = hit.distance - PIVOT_AHEAD;
            if self.no_far_side.contains(hit.entity) {
                ground = ground.min(near.max(0.0));
            } else {
                let far = far_sides.remove(&hit.entity).unwrap_or(f32::INFINITY);
                solids.push([near, far]);
            }
        }
        solids.extend(far_sides.values().map(|&far| [-PIVOT_AHEAD, far]));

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
        let seen = seen_from(picture(own_kind, own_at, line.pivot, look).map(|place| {
            let (toward, length) = Dir3::new_and_length(eye - place).ok()?;
            let terrain = self.spatial.cast_ray(
                place,
                toward,
                length,
                true,
                &SpatialQueryFilter::from_mask(Layer::Terrain),
            );
            let loose = (self.hulls).stretches(place, *toward, length, 0.0);
            (terrain.map(|hit| hit.distance).into_iter())
                .chain(loose.map(|[near, _]| near.max(0.0)))
                .reduce(f32::min)
                .map(|met| line.behind(place + toward * met))
        }));

        // The own tank hides nothing of itself, but the camera may not stand in it.
        push_box(&mut self.hulls, own_kind, own_at);
        let start = line.at(-PIVOT_AHEAD);
        solids.extend(
            (self.hulls.stretches(start, *line.back, whole, line.ball))
                .map(|stretch| stretch.map(|at| at - PIVOT_AHEAD)),
        );
        Met {
            seen,
            ground,
            solids,
        }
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

/// Places spread evenly over what the player looks at: the tank as wide as they see it, and the view
/// over it up to the pivot, which the middle of the screen passes through. They stand upright in the
/// tank's middle, so that what lies against its sides is before them and the ground is not.
fn picture(kind: &Kind, at: &Transform, pivot: Vec3, look: Quat) -> [Vec3; SAMPLES] {
    let [low, _] = kind.body().bounds();
    let over = at.compute_affine().inverse().transform_point3(pivot);
    let foot = at.transform_point(over.with_y(low.y));
    let across = look * Vec3::X;
    let (left, right) = kind
        .body()
        .collision_points(at.rotation)
        .map(|point| (at.translation + point - foot).dot(across))
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(left, right), x| {
            (left.min(x), right.max(x))
        });
    let share = |nth: usize, of: usize| (nth as f32 + 0.5) / of as f32;
    std::array::from_fn(|n| {
        let (column, row) = (n % COLUMNS, n / COLUMNS);
        foot.lerp(pivot, share(row, ROWS)) + across * left.lerp(right, share(column, COLUMNS))
    })
}

/// How far behind the pivot the camera sees all but [`HIDDEN`] of the samples, each `cut` off from it at
/// the nearest thing in between, or `None` for one that is free. Never less than nothing: from the
/// pivot itself the camera looks past whatever stands behind it.
fn seen_from(cut: [Option<f32>; SAMPLES]) -> f32 {
    let mut cut = cut.map(|cut| cut.unwrap_or(ORBIT_FAR));
    cut.sort_unstable_by(f32::total_cmp);
    cut[HIDDEN].clamp(0.0, ORBIT_FAR)
}

/// The place nearest to `want`, from there on in, that lies in none of `solids`: the ball may stand
/// behind a thing, only never in it. A thing around every place down to the last one searched,
/// [`PIVOT_AHEAD`] of the pivot, leaves it there.
pub(super) fn stand(want: f32, mut solids: Vec<[f32; 2]>) -> f32 {
    // From the farthest near side in, so that no place it moves to lies in one already passed.
    solids.sort_unstable_by(|a, b| b[0].total_cmp(&a[0]));
    (solids.iter()).fold(
        want,
        |at, &[near, far]| {
            if near < at && at < far { near } else { at }
        },
    )
}

/// How far behind the pivot what hides the tank lets the camera stand, as it follows [`Met::seen`].
#[derive(Clone, Copy)]
pub(super) struct Room {
    /// The tank it was made for: another one's begins anew.
    pub(super) tank: Entity,
    pub(super) back: f32,
    /// How long the tank has been hidden from there, up to [`HIDDEN_WAIT_S`]; what flies past adds to it
    /// and takes it off again.
    hidden_s: f32,
    /// How long it has been in sight since, up to [`SEEN_HOLD_S`].
    seen_s: f32,
}

impl Room {
    pub(super) fn new(tank: Entity, seen: f32) -> Self {
        Self {
            tank,
            back: seen,
            hidden_s: 0.0,
            seen_s: 0.0,
        }
    }

    /// `dt` seconds on, with the tank in sight from no farther back than `seen`. In as quickly as the
    /// wheel's own dolly once the tank has been hidden for the wait; out slowly, and only after it has been
    /// in sight without a break for the hold, so that a house's rooms do not pump it.
    pub(super) fn follow(&mut self, seen: f32, dt: f32) {
        let per_s = if seen < self.back {
            self.hidden_s = (self.hidden_s + dt).min(HIDDEN_WAIT_S);
            self.seen_s = 0.0;
            (self.hidden_s >= HIDDEN_WAIT_S).then_some(ORBIT_ZOOM_GLIDE)
        } else {
            self.hidden_s = (self.hidden_s - dt).max(0.0);
            self.seen_s = (self.seen_s + dt).min(SEEN_HOLD_S);
            (self.seen_s >= SEEN_HOLD_S).then_some(RETURN_PER_S)
        };
        if let Some(per_s) = per_s {
            self.back += (seen - self.back) * super::eased(per_s, dt);
        }
    }

    /// The camera has had to come in to `at`, out of a thing it would stand in: it goes back out of
    /// there slowly too.
    pub(super) fn cut_to(&mut self, at: f32) {
        self.back = self.back.min(at.max(0.0));
        self.seen_s = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use avian3d::collider_tree::ColliderTrees;
    use bevy::input::mouse::AccumulatedMouseScroll;

    use super::super::{OrbitCamera, eye_ball, orbit_eye, orbit_pivot, place_orbit_camera};
    use super::*;
    use crate::construction::view::drawn_box;
    use crate::sight::SightMode;
    use crate::tank::{Controlled, TankViews};
    use crate::tests::stand_box;
    use crate::track::terrain::FieldSurface;
    use crate::view::PlayerView;

    /// Fixture: a frame (s).
    const FRAME: f32 = 1.0 / 60.0;

    /// Fixture: a tank of a shipped kind at the world's origin, facing -Z, on ground level with its
    /// tracks, and the outside camera behind it.
    struct Bed {
        app: App,
        tank: Entity,
        camera: Entity,
    }

    fn turned(yaw: f32, pitch: f32) -> Quat {
        Quat::from_euler(EulerRot::YXZ, yaw.to_radians(), pitch.to_radians(), 0.0)
    }

    impl Bed {
        /// The camera looks `yaw` to the left of the tank's front and `pitch` up (degrees).
        fn new(yaw: f32, pitch: f32) -> Self {
            let mut app = App::new();
            app.init_resource::<ColliderTrees>()
                .init_resource::<AccumulatedMouseScroll>()
                .init_resource::<Time>()
                .init_resource::<SightMode>()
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
            let tank = crate::kind::fixture()
                .spawn(&mut world.commands(), (Controlled, Transform::IDENTITY));
            world.flush();
            let ground = stand_box(world, Vec3::NEG_Y, Vec3::new(200.0, 2.0, 200.0));
            world.entity_mut(ground).insert(FieldSurface);
            Self { app, tank, camera }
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
            let pivot = orbit_pivot(
                &Transform::from_translation(at),
                world.get::<TankViews>(self.tank).unwrap().commander.pivot,
            );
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
            // What hides the tank is no word of the wheel's.
            assert_eq!(orbit.radius(), ORBIT_FAR);
            (behind, body.translation)
        }

        /// How far behind its pivot the camera stands on each frame of `seconds`.
        fn wait(&mut self, seconds: f32) -> Vec<f32> {
            let frames = (seconds / FRAME).ceil() as usize;
            (0..frames).map(|_| self.frame(Vec3::ZERO).0).collect()
        }
    }

    /// Slack (m) for `f32` roundings of places told from one another.
    const SAME: f32 = 1e-3;

    /// The player loses sight of the tank for no longer than a moment, and the camera moves for nothing
    /// less: it comes in front of a wall, a heap of drawn pieces and another tank, the last two without a
    /// collider, and stays where it was for a thin post, a few bricks, and a wall that is gone before the
    /// wait is over. Once the way is free it holds, then goes back, slower than it came.
    /// Mutants: pieces or tanks left out; any hidden sample enough; the wait or the hold skipped; the way
    /// out at the way in's pace.
    #[test]
    fn the_camera_comes_in_for_what_hides_the_tank_alone() {
        // Fixture: how far behind the tank it all stands (m), and what is ample time to settle (s).
        const AT: f32 = 9.0;
        const SETTLED: f32 = 8.0;
        let bed = || Bed::new(0.0, -8.0);
        let is_far = |at: &f32| (at - ORBIT_FAR).abs() < SAME;
        let stays = |mut bed: Bed, what: &str| {
            let stood = bed.wait(SETTLED);
            assert!(stood.iter().all(is_far), "{what}: {stood:?}");
        };

        stays(bed(), "nothing");
        // Before one column of the samples.
        let mut post = bed();
        post.stand(Vec3::new(0.2, 5.0, AT), Vec3::new(0.1, 10.0, 0.1));
        stays(post, "a post");
        // Each before one sample.
        let mut bricks = bed();
        for (x, y) in [(-0.57, 3.75), (0.2, 5.1), (0.57, 4.45)] {
            let centre = Vec3::new(x, y, AT);
            let half = Vec3::new(0.15, 0.1, 0.1);
            let world = bricks.app.world_mut();
            drawn_box(
                world,
                (centre - half, centre + half),
                (Vec3::ZERO, Transform::IDENTITY),
            );
        }
        stays(bricks, "three bricks");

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

        let mut heap = bed();
        heap.frame(Vec3::ZERO);
        drawn_box(
            heap.app.world_mut(),
            (Vec3::new(-8.0, 0.0, AT), Vec3::new(8.0, 7.0, AT + 3.0)),
            (Vec3::ZERO, Transform::IDENTITY),
        );
        let stood = heap.wait(SETTLED);
        assert!(
            (AT - 1.5..AT).contains(stood.last().unwrap()),
            "a heap: {stood:?}"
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

        let mut bed = bed();
        bed.frame(Vec3::ZERO);
        let standing = bed.stand(Vec3::Z * AT, wall);
        let came = bed.wait(SETTLED);
        let near = *came.last().unwrap();
        assert!((AT - 1.5..AT).contains(&near), "a wall: {came:?}");
        bed.app.world_mut().despawn(standing);
        let went = bed.wait(SETTLED);
        let held = (SEEN_HOLD_S / 2.0 / FRAME) as usize;
        assert!(
            went[..held].iter().all(|at| (at - near).abs() < SAME),
            "{went:?}"
        );
        assert!(
            went.windows(2).all(|pair| pair[1] > pair[0] - SAME),
            "{went:?}"
        );
        assert!(went.last().unwrap() > &(ORBIT_FAR - 0.1), "{went:?}");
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

    /// The player never looks out of a wall, the ground or their own tank: driving under what is left of
    /// a wall, whichever way they look across it, and looking up from behind, the near plane's ball touches
    /// none of them. The ground stops the camera, and lets it go, on the frame the look tips.
    /// Mutants: the ball's own size left out; a place in the wall that stands ahead of the pivot not
    /// looked for; the own tank left out; the ground.
    #[test]
    fn the_camera_stands_in_nothing_solid() {
        let ball = eye_ball(&PerspectiveProjection {
            fov: crate::kind::fixture().body().views().commander.fov,
            ..default()
        });
        // How far `eye` is from the box about `centre`.
        let off = |eye: Vec3, centre: Vec3, size: Vec3| {
            ((eye - centre).abs() - size / 2.0).max(Vec3::ZERO).length()
        };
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

        // The look tips up and back within a tenth of a second, and no wait holds the camera.
        let mut bed = Bed::new(0.0, -8.0);
        for pitch in [-8.0, 10.0, 35.0, 10.0, -8.0] {
            bed.app
                .world_mut()
                .get_mut::<Transform>(bed.camera)
                .unwrap()
                .rotation = turned(0.0, pitch);
            let (behind, eye) = bed.frame(Vec3::ZERO);
            assert!(
                eye.y >= ball - 2e-3 && (pitch > 0.0 || (behind - ORBIT_FAR).abs() < SAME),
                "tipped to {pitch}: {behind} m, {eye}"
            );
        }
    }

    /// From room to room of a house the camera only comes closer, and it goes back once, behind the
    /// house. Mutants: no hold; the camera going back from the far side of a wall it was in.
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
        while z > WALLS[2] - 1.0 {
            let (behind, _) = bed.frame(Vec3::Z * z);
            // Ahead of the pivot it steps out of a wall and back.
            let behind = behind.max(0.0);
            assert!(
                behind <= nearest + 1e-3,
                "at {z}: {nearest} m, then {behind} m"
            );
            nearest = nearest.min(behind);
            z -= SPEED * FRAME;
        }
        assert!(nearest < 3.0, "in the house it stood {nearest} m off");
        // Fixture: beyond the wheel's reach of the last wall.
        while z > WALLS[2] - 3.0 * ORBIT_FAR {
            let (behind, _) = bed.frame(Vec3::Z * z);
            assert!(
                behind.max(0.0) >= nearest - 1e-3,
                "at {z}: {nearest} m, then {behind} m"
            );
            nearest = behind.max(0.0);
            z -= SPEED * FRAME;
        }
        assert!(nearest > ORBIT_FAR - 0.1, "it is back at {nearest} m");
    }
}
