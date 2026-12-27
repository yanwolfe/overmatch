//! One frame's laying of a tank's gun: what the two views' commits ask of the controlled tank's
//! gunner, and what stands in for a gunner where a script aims.
//!
//! Every pose here is the simulation's, never `GlobalTransform`, which belongs to the drawn frame.

use avian3d::prelude::{Position, Rotation};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::command::AimIntent;
use crate::damage::LaunchedTurret;
use crate::firecontrol::{
    lay::{Lay, within_reach},
    lob,
};
use crate::tank::{
    Controlled, DeckStop, GunnerView, OverDeck, Rig, ServoIndex, ServoRest, ServoSpec,
    StreamedServoPose, TankServos, TankViews, controlled_one, registered_angle, rig_world_pose,
    servo_aim_frame, shortest_angle,
};

/// Where each tank's hull stands.
#[derive(SystemParam)]
pub(crate) struct HullPoses<'w, 's> {
    roots: Query<'w, 's, (&'static Position, &'static Rotation)>,
    pub(super) parents: Query<'w, 's, &'static ChildOf>,
    pub(super) locals: Query<'w, 's, &'static Transform>,
}

impl HullPoses<'_, '_> {
    /// `tank`'s hull in the world.
    pub(crate) fn world(&self, tank: Entity, rig: &Rig) -> Isometry3d {
        let (position, rotation) = self
            .roots
            .get(tank)
            .expect("an assembled tank carries its physics pose");
        let hull = self.under(tank, position.0, rotation.0, rig);
        assert!(
            hull.rotation.is_finite() && hull.translation.is_finite(),
            "a tank's hull stands at a finite pose"
        );
        hull
    }

    /// `tank`'s hull, with the tank's root standing at the given pose.
    fn under(&self, tank: Entity, position: Vec3, rotation: Quat, rig: &Rig) -> Isometry3d {
        let (position, rotation) = rig_world_pose(
            rig.hull,
            tank,
            position,
            rotation,
            &self.parents,
            &self.locals,
        )
        .expect("a tank's hull stays under its root with complete local transforms");
        Isometry3d::new(position, rotation)
    }
}

/// Where a tank's servos stand: the slot each servo entity holds, and the root's servo state those
/// slots address.
#[derive(SystemParam)]
struct LiveServos<'w, 's> {
    slots: Query<'w, 's, &'static ServoIndex>,
    states: Query<'w, 's, &'static TankServos>,
    streamed: Query<'w, 's, &'static StreamedServoPose>,
}

impl LiveServos<'_, '_> {
    fn angle(&self, tank: Entity, servo: Entity) -> f32 {
        let slot = self
            .slots
            .get(servo)
            .expect("every declared rig servo receives its index at complete spawn");
        let angle = registered_angle(tank, slot.0, &self.states, &self.streamed, None);
        assert!(
            angle.is_finite(),
            "the live servo state holds finite angles"
        );
        angle
    }
}

/// The controlled tank's gunner, as this frame's aim commit finds them.
#[derive(SystemParam)]
pub(crate) struct GunnerPost<'w, 's> {
    controlled: Query<'w, 's, (Entity, &'static Rig, Option<&'static TankViews>), With<Controlled>>,
    servos: LiveServos<'w, 's>,
    rests: Query<'w, 's, &'static ServoRest>,
    specs: Query<'w, 's, (&'static ServoSpec, Option<&'static OverDeck>)>,
    launched: Query<'w, 's, (), With<LaunchedTurret>>,
    pub(crate) hulls: HullPoses<'w, 's>,
}

impl GunnerPost<'_, '_> {
    /// `None` before spawn and between possessions, when no tank is controlled, and for a tank whose
    /// turret is gone.
    pub(crate) fn laying(&self) -> Option<Laying<'_>> {
        let (tank, rig, views) = controlled_one(self.controlled.single())?;
        // The game's damage model: a launched turret takes the gunner's servos with it, and a frame
        // can end between the launch and the knockout taking the player's device away.
        if self.launched.contains(rig.turret) {
            return None;
        }
        let gunner = &views
            .expect("a controlled tank carries its spawn-built TankViews")
            .gunner;
        let servo = |servo| {
            self.specs
                .get(servo)
                .expect("the rig's gunner servos are declared ones")
        };
        let rest = self
            .rests
            .get(rig.gunner_yaw)
            .expect("a declared servo has its spawn-built rest");
        // Both frames under a root at the origin, so where the hull stands leaves no rounding in
        // the answer.
        let hull = self.hulls.under(tank, Vec3::ZERO, Quat::IDENTITY, rig);
        let (position, rotation) = servo_aim_frame(
            rig.gunner_yaw,
            tank,
            Vec3::ZERO,
            Quat::IDENTITY,
            rest,
            &self.hulls.parents,
            &self.hulls.locals,
        );
        let (yaw, _) = servo(rig.gunner_yaw);
        let (pitch, deck) = servo(rig.gun);
        Some(Laying {
            tank,
            rig,
            gunner,
            aim_frame: hull.inverse() * Isometry3d::new(position, rotation),
            present: Lay {
                yaw: self.servos.angle(tank, rig.gunner_yaw),
                pitch: self.servos.angle(tank, rig.gun),
            },
            yaw,
            pitch,
            deck: deck.map(|deck| &deck.stop),
        })
    }
}

/// One tank's sight and gun, with every point and ray in its hull's frame.
pub(crate) struct Laying<'a> {
    pub(crate) tank: Entity,
    pub(crate) rig: &'a Rig,
    pub(crate) gunner: &'a GunnerView,
    /// The aim frame (`firecontrol::lay`) on the hull.
    aim_frame: Isometry3d,
    /// Where the gun stands now.
    pub(crate) present: Lay,
    yaw: &'a ServoSpec,
    pitch: &'a ServoSpec,
    /// `None` for a gun whose model has no barrel to meet its deck.
    deck: Option<&'a DeckStop>,
}

/// The drawn gun's way to the mark on a point: turns of its two servos, yaw and pitch (radians).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Way {
    /// To where the gun comes to rest.
    pub(crate) left: Vec2,
    /// From there on, which the servos' stops or the tank's own deck deny it.
    pub(crate) denied: Vec2,
}

impl Laying<'_> {
    /// The lay that puts the mark on `point` with the range set at `range_m`.
    pub(crate) fn lay_for(&self, point: Vec3, range_m: f32) -> Option<Lay> {
        self.solved(point, range_m).map(|(lay, _)| lay)
    }

    /// Where the gun must look for the mark to lie on `point`. `None` holds the gun: no lay puts
    /// the mark there.
    pub(crate) fn gun_point(&self, point: Vec3, range_m: f32) -> Option<Vec3> {
        self.solved(point, range_m)
            .map(|(_, look_at)| self.aim_frame * look_at)
    }

    fn solved(&self, point: Vec3, range_m: f32) -> Option<(Lay, Vec3)> {
        self.gunner.sight.lay_for(
            self.aim_frame.inverse() * point,
            self.gunner.superelevation(range_m),
        )
    }

    /// The mark's line of sight with the gun at `lay`.
    pub(crate) fn mark(&self, lay: Lay, range_m: f32) -> Ray3d {
        let ray = (self.gunner.sight).mark(lay, self.gunner.superelevation(range_m));
        Ray3d::new(self.aim_frame * ray.origin, self.aim_frame * ray.direction)
    }

    /// The way of the gun, drawn at `drawn` in the hull's frame, to the mark on `point`. A point no
    /// lay reaches holds the gun, and denies it the whole turn there.
    pub(crate) fn way(&self, drawn: Quat, point: Vec3, range_m: f32) -> Way {
        let from = self.drawn(drawn);
        let whole = |to: Lay| {
            Vec2::new(
                self.yaw.way_to(to.yaw, from.yaw),
                self.pitch.way_to(to.pitch, from.pitch),
            )
        };
        let Some(wanted) = self.lay_for(point, range_m) else {
            let to = Lay::along(self.aim_frame.inverse() * point);
            // Nearly over or under the turret a turn of it brings the bore hardly nearer.
            let denied = whole(to) * Vec2::new(to.pitch.cos(), 1.0);
            return Way {
                left: Vec2::ZERO,
                denied,
            };
        };
        let left = self.turn(from, wanted);
        Way {
            left,
            denied: whole(wanted) - left,
        }
    }

    /// The lay of a gun drawn at `drawn` in the hull's frame, on the yaw servo's side of the seam
    /// behind it, where a stop may stand.
    fn drawn(&self, drawn: Quat) -> Lay {
        let lay = Lay::along(self.aim_frame.rotation.inverse() * drawn * Vec3::NEG_Z);
        Lay {
            yaw: self.present.yaw + shortest_angle(lay.yaw - self.present.yaw),
            ..lay
        }
    }

    /// The turn, in the gun's own frame, that takes the view `share` of the way from the gun, drawn
    /// at `drawn` in the hull's frame, to where the gun comes to rest for the mark on `point`.
    ///
    /// Worked on the two servos' angles, each the way its servo turns, so the view leads on both by
    /// the same share, never swings through the hull, and holds no state to lag or overshoot. It leads
    /// no farther than that share of the glass's reach, so a gun with long to turn never leaves the
    /// player without the glass.
    pub(crate) fn lead(&self, drawn: Quat, point: Vec3, range_m: f32, share: f32) -> Quat {
        let left = self.way(drawn, point, range_m).left;
        // The line held to the reach is the glass's axis, not the mark.
        let turn = within_reach(left, 0.0, self.gunner.reach());
        let drawn = self.drawn(drawn);
        drawn.rotation().inverse() * drawn.turned(share * turn).rotation()
    }

    /// `lay` turned by the mouse, `turn` radians right and down, and kept inside the glass. The
    /// servos' stops do not hold it: it is where the player wants the mark, and the gun goes as far
    /// toward it as it can.
    pub(crate) fn steered(&self, lay: Lay, turn: Vec2, range_m: f32) -> Lay {
        let mark = (self.gunner.sight).mark_above_axis(self.gunner.superelevation(range_m));
        let wanted = lay.turned(-turn);
        let turn = Vec2::new(
            self.yaw.way_to(wanted.yaw, self.present.yaw),
            self.pitch.way_to(wanted.pitch, self.present.pitch),
        );
        self.present
            .turned(within_reach(turn, mark, self.gunner.reach()))
    }

    /// The turn, yaw and pitch, from `from` to where the servos come to rest when sent to `to`.
    fn turn(&self, from: Lay, to: Lay) -> Vec2 {
        let yaw = self.yaw.turn_to(to.yaw, from.yaw);
        let held_up =
            (self.deck).map_or(to.pitch, |deck| to.pitch.max(deck.lowest(from.yaw + yaw)));
        Vec2::new(yaw, self.pitch.turn_to(held_up, from.pitch))
    }
}

/// Aims a tank for a script, which states a place and a range and looks through no sight.
#[derive(SystemParam)]
pub(crate) struct ScriptedLay<'w, 's> {
    tanks: Query<'w, 's, (&'static Rig, &'static TankViews)>,
    hulls: HullPoses<'w, 's>,
}

impl ScriptedLay<'_, '_> {
    /// `aim` raised by what the main gun's first round drops over `range_m`, in the hull's own
    /// plane of elevation.
    pub(crate) fn raised(&self, tank: Entity, aim: AimIntent, range_m: f32) -> AimIntent {
        let (rig, views) = self
            .tanks
            .get(tank)
            .expect("a script aims an assembled tank");
        let superelevation = views.gunner.superelevation(range_m);
        match aim {
            AimIntent::HullLocal(point) => AimIntent::HullLocal(lob(point, superelevation)),
            AimIntent::World(point) => {
                let hull = self.hulls.world(tank, rig);
                AimIntent::World(hull * lob(hull.inverse() * point, superelevation))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use bevy::ecs::system::RunSystemOnce;

    use super::*;
    use crate::firecontrol::{RangeTable, lay::SightLine};
    use crate::sight::instrument::Instrument;
    use crate::tank::ServoRole;

    /// The mouse's bound follows the replica's live lay. A replica vector missing a declared slot
    /// must fail rather than bound the aim against an angle it does not hold.
    #[test]
    #[should_panic(
        expected = "every registered servo slot belongs to its selected mechanism state"
    )]
    fn an_incomplete_replica_servo_vector_refuses_the_lay() {
        let mut world = World::new();
        let tank = world.spawn(StreamedServoPose(Vec::new())).id();
        let servo = world.spawn(ServoIndex(0)).id();
        world
            .run_system_once(move |live: LiveServos| live.angle(tank, servo))
            .expect("the fixture supplies every system resource");
    }

    /// The view leads the drawn gun toward the wanted lay by one share on both servos, the short way
    /// round, and no farther than the gun can follow. At no share it stands on the gun, at the whole
    /// share it stands at the lay. Mutants: a lead from the simulation's gun, which jerks the picture;
    /// a naive turn across the seam, which swings it through the hull; the point's own bearing for the
    /// lay, or a lay past the travel or under the deck, which leave the glass off centre at rest; the
    /// deck where the gun stands for the deck where it goes.
    #[test]
    fn the_view_leads_the_drawn_gun_by_one_share() {
        let rig = placeholder_rig();
        let gunner = GunnerView::test(
            SightLine::new(
                Vec3::new(0.05, 0.4, -1.0),
                Vec3::new(-0.4, 0.05, -0.2),
                Vec2::ZERO,
                1000.0,
                0.04,
            ),
            Instrument::test(16.0, 0.04_f32.to_degrees(), 4000.0),
            RangeTable::test_fixed(0.02),
        );
        let yaw = ServoSpec::test_continuous(ServoRole::Yaw, 1.0);
        let drawn = Lay {
            yaw: std::f32::consts::PI - 0.02,
            pitch: 0.01,
        };
        let asked = Lay {
            yaw: drawn.yaw + 0.06,
            pitch: 0.05,
        };
        // Fixture deck: it holds the gun up at the lay asked for, and nowhere near where it stands.
        let deck = DeckStop::test(|yaw| {
            let near = shortest_angle(yaw - asked.yaw).abs() < 0.03;
            if near { 0.07 } else { -0.1 }
        });
        // Fixture travels: one that holds the lay asked for, one that ends short of it, one that ends
        // where the gun stands, and the first again over the deck.
        for (stop, deck, climb) in [
            (0.1_f32, None, 0.04),
            (0.03, None, 0.02),
            (0.01, None, 0.0),
            (0.1, Some(&deck), 0.06),
        ] {
            let pitch = ServoSpec::test_limited(ServoRole::Pitch, 1.0, -8.0, stop.to_degrees());
            // Fixture: an aim frame turned and set off on its hull, and a simulated gun elsewhere.
            let laying = Laying {
                tank: Entity::PLACEHOLDER,
                rig: &rig,
                gunner: &gunner,
                aim_frame: Isometry3d::new(Vec3::new(0.1, 1.8, 0.3), Quat::from_rotation_z(0.05)),
                present: Lay {
                    yaw: 0.0,
                    pitch: 0.0,
                },
                yaw: &yaw,
                pitch: &pitch,
                deck,
            };
            let point = laying.mark(asked, 800.0).get_point(900.0);
            let gun = laying.aim_frame.rotation * drawn.rotation();
            for share in [0.0, 0.8, 1.0] {
                let led = Lay::along(
                    laying.aim_frame.rotation.inverse()
                        * gun
                        * laying.lead(gun, point, 800.0, share)
                        * Vec3::NEG_Z,
                );
                let turned =
                    Vec2::new(shortest_angle(led.yaw - drawn.yaw), led.pitch - drawn.pitch);
                assert!(
                    turned.distance(share * Vec2::new(0.06, climb)) < 1e-5,
                    "with a stop at {stop}, at {share} the view turned {turned}"
                );
            }
        }
    }

    /// A slow turret takes many seconds to bring the gun to a far point, and the player must see the
    /// glass all the while: its centre stands off the view's by at most the view's share of the
    /// glass's reach, wherever the point lies, and by the whole share of any smaller turn. Mutants: a
    /// lead with no bound, which leaves the screen black; one bounded from the simulation's gun, or
    /// for the mark, which stands off the glass's centre; no lead for a far point.
    #[test]
    fn the_view_never_loses_the_glass() {
        const FIELD: f32 = 16.0;
        /// Fixture: a mark well above the glass's centre.
        const AXIS_BELOW: f32 = 0.05;
        let rig = placeholder_rig();
        let sight = SightLine::new(
            Vec3::new(0.05, 0.4, -1.0),
            Vec3::new(-0.4, 0.05, -0.2),
            Vec2::ZERO,
            1000.0,
            AXIS_BELOW,
        );
        let gunner = GunnerView::test(
            sight,
            Instrument::test(FIELD, AXIS_BELOW.to_degrees(), 4000.0),
            RangeTable::test_fixed(0.01),
        );
        let laying = Laying {
            tank: Entity::PLACEHOLDER,
            rig: &rig,
            gunner: &gunner,
            aim_frame: Isometry3d::new(Vec3::new(0.1, 1.8, 0.3), Quat::from_rotation_z(0.05)),
            present: Lay {
                yaw: 0.0,
                pitch: 0.0,
            },
            yaw: &ServoSpec::test_continuous(ServoRole::Yaw, 1.0),
            pitch: &ServoSpec::test_limited(ServoRole::Pitch, 1.0, -40.0, 40.0),
            deck: None,
        };
        let drawn = Lay {
            yaw: 0.4,
            pitch: 0.02,
        };
        let gun = laying.aim_frame.rotation * drawn.rotation();
        let look = crate::sight::look::get();
        let share = look.gunner_blend.0;
        for yaw in [-3.0, -0.6, -0.1, 0.0, 0.05, 1.5, 3.0] {
            for pitch in [-0.3, -0.05, 0.0, 0.3] {
                let turn = Vec2::new(yaw, pitch);
                let asked = Lay {
                    yaw: drawn.yaw + turn.x,
                    pitch: drawn.pitch + turn.y,
                };
                let point = laying.mark(asked, 800.0).get_point(900.0);
                let led = gun * laying.lead(gun, point, 800.0, share);

                let [seen, centre] = [led, gun].map(|gun| gun * *sight.axis());
                let off = seen.cross(centre).length() / seen.dot(centre);
                let radius = (FIELD.to_radians() / 2.0).tan();
                assert!(
                    off <= share * look.cursor_reach_fraction.0 * radius + 1e-5,
                    "asked {turn} away, the glass stands {} of its radius off",
                    off / radius
                );

                let led = Lay::along(laying.aim_frame.rotation.inverse() * led * Vec3::NEG_Z);
                let turned =
                    Vec2::new(shortest_angle(led.yaw - drawn.yaw), led.pitch - drawn.pitch);
                let bound = turn.clamp_length_max(gunner.reach());
                assert!(
                    turned.distance(share * bound) < 1e-5,
                    "asked {turn} away, the view turned {turned}"
                );
            }
        }
    }

    /// A scripted round lands at the range its script states only while its aim stands higher by what
    /// the round falls, in the hull's own plane of elevation, whichever frame names the place. Mutants:
    /// an aim lowered; a world point raised about the world's up, or about its origin.
    #[test]
    fn a_scripts_aim_is_raised_in_the_hulls_frame() {
        let mut world = World::new();
        // Fixture: a hull rolled and turned, far from the world's origin, and a place off its nose.
        let at = Vec3::new(137.0, 4.0, -512.0);
        let turned = Quat::from_euler(EulerRot::YXZ, 0.35, 0.0, 0.45);
        let point = Vec3::new(90.0, 20.0, -600.0);
        let tank = world
            .spawn((Position(at), Rotation(turned), Transform::IDENTITY))
            .id();
        crate::tests::rig_on(&mut world, tank);
        let raised = world
            .run_system_once(move |lay: ScriptedLay| {
                [
                    AimIntent::HullLocal(point),
                    AimIntent::World(at + turned * point),
                ]
                .map(|aim| lay.raised(tank, aim, 800.0))
            })
            .unwrap();
        let [AimIntent::HullLocal(local), AimIntent::World(place)] = raised else {
            panic!("a raised aim keeps its frame: {raised:?}");
        };
        // Slack: `f32` roundings at a kilometre from the origin.
        assert!(place.distance(at + turned * local) < 1e-2, "{raised:?}");
        let climbed = |role: ServoRole| role.toward(local) - role.toward(point);
        assert!(climbed(ServoRole::Yaw).abs() < 1e-5, "{raised:?}");
        assert!(
            (climbed(ServoRole::Pitch) - crate::tests::FALL).abs() < 1e-5,
            "{raised:?}"
        );
    }

    fn placeholder_rig() -> Rig {
        Rig {
            hull: Entity::PLACEHOLDER,
            turret: Entity::PLACEHOLDER,
            gunner_yaw: Entity::PLACEHOLDER,
            gun: Entity::PLACEHOLDER,
            muzzle: Entity::PLACEHOLDER,
        }
    }

    /// A servo with stops turns to a point behind it on the side the point's bearing reads, never
    /// through the seam, though its other stop may stand nearer the point. A view that takes the short
    /// way round looks away from where the gun goes, and jumps across once the gun has gone far enough.
    /// Mutant: the short way round, held to the stops after.
    #[test]
    fn the_view_leads_a_stopped_gun_the_way_it_turns() {
        let rig = placeholder_rig();
        let deg = f32::to_radians;
        // Fixture sight and glass, wide enough that the whole turn is within its reach.
        let gunner = GunnerView::test(
            SightLine::new(Vec3::ZERO, Vec3::ZERO, Vec2::ZERO, 1000.0, 0.0),
            Instrument::test(90.0, 0.0, 4000.0),
            RangeTable::test_fixed(0.0),
        );
        // Fixture: a gun standing off its travel's middle, and points on either side of the seam.
        let drawn = Lay {
            yaw: deg(10.0),
            pitch: 0.0,
        };
        let laying = Laying {
            tank: Entity::PLACEHOLDER,
            rig: &rig,
            gunner: &gunner,
            aim_frame: Isometry3d::IDENTITY,
            present: drawn,
            yaw: &ServoSpec::test_limited(ServoRole::Yaw, 1.0, -15.0, 15.0),
            pitch: &ServoSpec::test_limited(ServoRole::Pitch, 1.0, -8.0, 15.0),
            deck: None,
        };
        for (bearing, turn) in [(-175.0, -25.0), (175.0, 5.0)] {
            let point = Quat::from_rotation_y(deg(bearing)) * Vec3::new(0.0, 0.0, -900.0);
            let led = drawn.rotation() * laying.lead(drawn.rotation(), point, 800.0, 1.0);
            let turned = Lay::along(led * Vec3::NEG_Z).yaw - drawn.yaw;
            assert!(
                (turned - deg(turn)).abs() < 1e-5,
                "toward {bearing} degrees the view turned {} degrees",
                turned.to_degrees()
            );
        }
    }

    /// With the gun at its stops the mouse takes the wanted lay on past them, as far as the glass
    /// reaches, and the view stays centred on the gun; wound back inside the travel, the gun turns
    /// again. Mutants: a lay held to the travel, which sticks the mouse where the gun stops; a bound
    /// on the bore instead of the mark; a view that leads toward the lay the gun cannot reach.
    #[test]
    fn the_mouse_goes_on_past_the_guns_stops() {
        /// Fixture (rad): the superelevation of the range set.
        const SET_DOWN: f32 = 0.02;
        let rig = placeholder_rig();
        let deg = f32::to_radians;
        // Fixture sight, travels and lays.
        let gunner = GunnerView::test(
            SightLine::new(Vec3::ZERO, Vec3::ZERO, Vec2::ZERO, 1000.0, 0.0),
            Instrument::test(60.0, 0.0, 4000.0),
            RangeTable::test_fixed(SET_DOWN),
        );
        let present = Lay {
            yaw: deg(15.0),
            pitch: deg(-8.0),
        };
        let laying = Laying {
            tank: Entity::PLACEHOLDER,
            rig: &rig,
            gunner: &gunner,
            aim_frame: Isometry3d::IDENTITY,
            present,
            yaw: &ServoSpec::test_limited(ServoRole::Yaw, 1.0, -15.0, 15.0),
            pitch: &ServoSpec::test_limited(ServoRole::Pitch, 1.0, -8.0, 15.0),
            deck: None,
        };
        let off = |lay: Lay| Vec2::new(lay.yaw - present.yaw, lay.pitch - present.pitch);
        let view = |lay: Lay| {
            let point = laying.mark(lay, 800.0).get_point(900.0);
            let led = present.rotation() * laying.lead(present.rotation(), point, 800.0, 1.0);
            off(Lay::along(led * Vec3::NEG_Z))
        };
        // Left and down, past both stops.
        let nudge = Vec2::new(-1.0, 1.0) * deg(3.0);

        let mut lay = present;
        for nudges in [1.0, 2.0] {
            lay = laying.steered(lay, nudge, 800.0);
            assert!(off(lay).distance(-nudge * nudges) < 1e-5, "{lay:?}");
            assert!(view(lay).length() < 1e-5, "{lay:?}: {}", view(lay));
        }
        let far = laying.steered(lay, nudge * 100.0, 800.0);
        let mark = off(far) - Vec2::new(0.0, SET_DOWN);
        assert!((mark.length() - gunner.reach()).abs() < 1e-5, "{far:?}");

        let back = laying.steered(lay, -nudge * 3.0, 800.0);
        assert!(view(back).distance(nudge) < 1e-5, "{back:?}");
    }

    /// The signs tell a gun that is still coming from one that can come no nearer, and which way it is
    /// held, by these two turns. Mutants: the way measured from the simulation's gun; a stop or the
    /// deck left out, so the gun never seems to arrive; the turn denied measured from the gun and not
    /// from where it rests; a point under the turret taken for a turn aside.
    #[test]
    fn the_way_left_ends_where_the_gun_is_denied() {
        let rig = placeholder_rig();
        let deg = f32::to_radians;
        let gunner = GunnerView::test(
            SightLine::new(Vec3::ZERO, Vec3::ZERO, Vec2::ZERO, 1000.0, 0.0),
            Instrument::test(60.0, 0.0, 4000.0),
            RangeTable::test_fixed(0.0),
        );
        // Fixture: a deck that holds the gun level on the right of its travel.
        let deck = DeckStop::test(|yaw| if yaw > deg(180.0) { 0.0 } else { deg(-8.0) });
        let laying = Laying {
            tank: Entity::PLACEHOLDER,
            rig: &rig,
            gunner: &gunner,
            aim_frame: Isometry3d::IDENTITY,
            present: Lay {
                yaw: 0.0,
                pitch: 0.0,
            },
            yaw: &ServoSpec::test_limited(ServoRole::Yaw, 1.0, -15.0, 15.0),
            pitch: &ServoSpec::test_limited(ServoRole::Pitch, 1.0, -8.0, 15.0),
            deck: Some(&deck),
        };
        let drawn = Lay {
            yaw: deg(5.0),
            pitch: deg(2.0),
        };
        // The lay asked for, the way left and the way denied, in degrees.
        for (asked, left, denied) in [
            ((10.0, -3.0), (5.0, -5.0), (0.0, 0.0)),
            ((25.0, -12.0), (10.0, -10.0), (10.0, -4.0)),
            ((-10.0, -6.0), (-15.0, -2.0), (0.0, -6.0)),
        ] {
            let [asked, left, denied] =
                [asked, left, denied].map(|(yaw, pitch)| Vec2::new(deg(yaw), deg(pitch)));
            let lay = Lay {
                yaw: asked.x,
                pitch: asked.y,
            };
            let point = laying.mark(lay, 800.0).get_point(900.0);
            let way = laying.way(drawn.rotation(), point, 800.0);
            assert!(
                way.left.distance(left) < 1e-5 && way.denied.distance(denied) < 1e-5,
                "asked for {asked}: {way:?}"
            );
        }

        // Under the turret, nearer its axis than the lens is: no lay looks there.
        let lens_aside = GunnerView::test(
            SightLine::new(
                Vec3::ZERO,
                Vec3::new(-0.4, 0.0, 0.0),
                Vec2::ZERO,
                1000.0,
                0.0,
            ),
            Instrument::test(60.0, 0.0, 4000.0),
            RangeTable::test_fixed(0.0),
        );
        let laying = Laying {
            gunner: &lens_aside,
            ..laying
        };
        let under = laying.way(drawn.rotation(), Vec3::new(0.1, -3.0, 0.0), 800.0);
        assert_eq!(under.left, Vec2::ZERO);
        assert!(under.denied.y < -under.denied.x.abs(), "{under:?}");
    }
}
