//! How a loose bit moves by itself, in the game's environment destruction (game state only, view only):
//! a box under gravity whose corners meet the fine rubble, the ground and the whole pieces, and which meets
//! others as large as it side on side ([`super::stack`]). It lands with
//! its substance's restitution and friction, turns as its inertia has it, and rests as it comes to lie.
//! Where it comes down does not depend on how long the frames are: it falls as a thrown thing does, and
//! each step ends where a corner first meets something ([`Scene::goes`]).
//! The law and the page it was judged on: `.agents/scratch/crushed-rubble-into-the-game-2027-01-01.md`.
//!
//! What it passes through all the same: [`super::stack`]. Lumps ([`super::bodies`]) go through bits at rest, which
//! are then let go ([`super::held`]) and are put out of their bricks.

use bevy::prelude::*;

use super::fine::Floor;
use super::motion::{BEARING_COS, Bounds, Site, Step, slope};
use super::stack::{Footing, Other};
use super::{Crumb, Place, Rest};
use crate::track::derive::G;

/// Resolution: one step of a bit, s, and the most a frame takes: a longer frame has longer steps.
const STEP_S: f32 = 1.0 / 120.0;
const STEPS: f32 = 8.0;
/// Resolution: how many times a frame a step may end early, where the bit meets something. What is left of
/// the frame after as many is lost: it lies in a corner by then.
const MEETS: usize = 4;
/// Resolution: how often the step in which a bit comes down on another is halved to where it meets it: to a
/// few millimetres.
const HALVES: usize = 5;
/// Resolution: how often a step goes over its contacts. Each settles what the others changed.
const TURNS: usize = 4;
/// Resolution: how far out along a bit's half sides the corners are that meet things: a broken one's are
/// gone.
const CORNER: f32 = 0.92;
/// Resolution: a contact that closes slower than this is no blow: it does not bounce, m/s.
const BLOW_M_S: f32 = 0.5;
/// Resolution: how deep a corner may stand in something for good, m; what is deeper is put out by this
/// share of it a second, and no faster than that: one born in a mound rises out of it and is not thrown.
const SLOP_M: f32 = 0.004;
/// Resolution: how deep one at rest may still stand in what it lies on, m.
pub(super) const RESTS_M: f32 = 2.0 * SLOP_M;
const EASES_PER_S: f32 = 10.0;
const EASE_M_S: f32 = 0.3;
/// Resolution: a corner deeper than this in a whole piece came there with the piece, not by a fall, m: it
/// is not met, and the bit falls out of it.
const INSIDE_M: f32 = 0.12;
/// Resolution: a bit slower than this, m/s, its turning at its farthest corner with it, and no longer being
/// put out of what it lies on, for so long, s, is at rest.
const CALM_M_S: f32 = 0.12;
const CALM_S: f32 = 0.12;
/// Resolution: and so is one that has lain in touch for so long, s: rocking on two corners, it would for
/// ever. One slower than a blow has not left what it touched, and one faster loses that time again as it falls. One
/// that then still stands in another at rest comes up out of it first.
const TOUCHED_S: f32 = 3.0;
/// Resolution: the fastest a bit turns, rad/s: 13° a step.
pub(super) const SPIN_RAD_S: f32 = 28.0;

/// How a bit moves by itself.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Flight {
    pub(super) velocity: Vec3,
    /// Its turning, rad/s, world.
    pub(super) spin: Vec3,
    /// How long it has been calm, and in touch with something that does not go by itself, s.
    pub(super) calm_s: f32,
    pub(super) touched_s: f32,
}

impl Flight {
    pub(super) fn of(velocity: Vec3, spin: Vec3) -> Self {
        Self {
            velocity,
            spin,
            ..default()
        }
    }

    /// It went for `dt` s in touch with nothing but what goes by itself.
    fn lies_loose(&mut self, dt: f32) {
        if self.velocity.length() > BLOW_M_S {
            self.touched_s = (self.touched_s - dt).max(0.0);
        } else if self.touched_s > 0.0 {
            self.touched_s += dt;
        }
    }
}

/// What a bit may meet in a frame.
#[derive(Clone, Copy)]
pub(super) struct Scene<'a> {
    pub(super) sites: &'a [Site],
    pub(super) floor: Floor<'a>,
    pub(super) step: Step,
    /// How long a bit in touch with something may take to find its rest, s.
    pub(super) touched_s: f32,
}

/// How long a bit may take to find its rest while `free` of the room for those that move is left, s: the
/// more there are the sooner each is laid down where it has come to, so that what breaks next has room.
pub(super) fn settles_s(free: f32) -> f32 {
    TOUCHED_S * free
}

/// A corner of a bit that stands in something.
pub(super) struct Contact {
    /// From the bit's middle.
    pub(super) from: Vec3,
    pub(super) normal: Vec3,
    deep: f32,
    /// How what it stands in moves there.
    under: Vec3,
    /// What that is, or what it lies on, where it is another `bit`.
    on: Footing,
    bit: bool,
    /// The share of what parts them that the other takes.
    yields: f32,
    /// How fast it goes along the normal before it is met, m/s; and what it has been pushed and held back
    /// by since, a kilogram of the bit.
    came: f32,
    pushed: f32,
    held: f32,
}

impl Contact {
    /// Whether what it stands in goes by itself.
    fn moves(&self) -> bool {
        self.on.goes().is_some()
    }

    /// Whether it stands too deep in another to stay there; two loose ones part as they go.
    fn sticks(&self) -> bool {
        self.bit && !matches!(self.on, Footing::Moving(_)) && self.deep > RESTS_M
    }
}

/// What is near a bit that moves: the chunks, the normal of the ground if that is, and other bits.
pub(super) type Near<'a> = (&'a [(usize, usize)], Option<Vec3>, &'a [Other]);

/// How near a face the middle of a bit at rest may lie, its least half side `half`, m: one that is nearer has
/// been moved onto.
pub(super) fn lies_off(half: f32) -> f32 {
    CORNER * half - RESTS_M
}

/// The inverse of a box's angular inertia a kilogram along its own axes, m⁻², its half sides `half`.
pub(super) fn unspin(half: Vec3) -> Vec3 {
    let square = half * half;
    3.0 / (Vec3::splat(square.element_sum()) - square)
}

/// The corners that meet things of a bit of half sides `half`, turned by `turn`, from its middle.
fn corners(half: Vec3, turn: Quat) -> [Vec3; 8] {
    std::array::from_fn(|corner| {
        let side = |bit: usize| if corner & bit == 0 { -CORNER } else { CORNER };
        turn * (half * Vec3::new(side(1), side(2), side(4)))
    })
}

impl Scene<'_> {
    /// How far from its middle `crumb`, in `flight`, may meet something in this frame, m.
    pub(super) fn meets_within(&self, crumb: &Crumb, flight: &Flight) -> f32 {
        let dt = self.step.dt;
        crumb.half.length() + (flight.velocity.length() + G * dt) * dt
    }

    /// Moves `crumb`, in `flight`, through this frame among the `others` near it, as they are at its start: the
    /// fastest it came down on something, m/s, and none where nothing was struck.
    pub(super) fn fly(&self, crumb: &mut Crumb, mut flight: Flight, others: &mut [Other]) -> f32 {
        let dt = self.step.dt;
        let steps = (dt / STEP_S).round().clamp(1.0, STEPS);
        let reach = crumb.half.length();
        let within = self.meets_within(crumb, &flight);
        let mut about = Bounds::default();
        about.grow(crumb.at, within);
        let near: Vec<(usize, usize)> = (self.sites.iter().enumerate())
            .flat_map(|(s, site)| site.near(&about).map(move |c| (s, c)))
            .filter(|&(s, c)| !self.sites[s].gone(c))
            .filter(|&(s, c)| self.sites[s].nearest(c, crumb.at).0 < within)
            .collect();
        let mut struck: f32 = 0.0;
        let mut left = dt;
        let (mut borne, mut calm) = (false, false);
        for _ in 0..steps as usize + MEETS {
            let h = left.min(dt / steps);
            if h <= 0.0 {
                break;
            }
            let came = flight.velocity;
            flight.velocity.y -= G * h;
            let lies = self.lies(crumb, flight.velocity.length() * h);
            let late = self.is_late(&flight);
            let near: Near = (&near, lies, &*others);
            let mut contacts = self.contacts(crumb, flight, near);
            borne = contacts.iter().any(|contact| !contact.moves());
            if contacts.is_empty() {
                flight.calm_s = 0.0;
                let mean = Flight {
                    velocity: came.midpoint(flight.velocity),
                    ..flight
                };
                let went = h * self.goes(crumb, &mean, h, near);
                flight.velocity = came - Vec3::Y * G * went;
                flight.lies_loose(went);
                left -= went;
                others.iter_mut().for_each(|other| other.go(went));
                continue;
            }
            let grounded = contacts.iter().any(|contact| contact.on == Footing::Floor);
            let covered = crumb.at.y + reach < self.floor.height_at(crumb.at.xz());
            // A piece came down on it, with no way out from under that: none found, where it is late.
            let stuck = grounded || (late && contacts.iter().any(Contact::sticks));
            let pressed = |contact: &Contact| contact.normal.y < -BEARING_COS;
            if covered || (stuck && contacts.iter().any(pressed)) {
                crumb.place = Place::Lost;
                return struck;
            }
            for contact in contacts.iter().filter(|contact| contact.came < -BLOW_M_S) {
                let onto = contact.under - flight.velocity;
                struck = struck.max(onto.dot(contact.normal) * (1.0 - contact.yields));
            }
            // What comes up out of another is not where a brick can be: rubbing on those beside it would wedge it there.
            let rubs = if late && contacts.iter().any(Contact::sticks) {
                0.0
            } else {
                crumb.matter.friction
            };
            settle(crumb, &mut flight, &mut contacts, rubs, h);
            let speed = flight.velocity.length() + flight.spin.length() * reach;
            calm = speed < CALM_M_S && contacts.iter().all(|contact| contact.deep < RESTS_M);
            if !calm {
                flight.calm_s = 0.0;
            }
            // It rests in no other, and on none that goes; but two loose ones do not wait for each other for ever.
            let waits = |contact: &Contact| {
                let bears = contact.normal.y > BEARING_COS;
                let goes = match contact.on {
                    Footing::Floor | Footing::Chunk(..) => false,
                    Footing::Moving(_) => !late,
                    Footing::Held(_) => true,
                };
                contact.sticks() || bears && goes
            };
            if borne && (flight.calm_s > CALM_S || late) && !contacts.iter().any(waits) {
                self.rest(crumb, &contacts);
                return struck;
            }
            // Once what it stands in holds it up: it would sink by a step's fall first.
            let went = h * self.goes(crumb, &flight, h, near);
            left -= went;
            others.iter_mut().for_each(|other| other.go(went));
            if borne {
                flight.touched_s += went;
            } else {
                flight.lies_loose(went);
            }
            flight.calm_s += if calm { went } else { 0.0 };
        }
        // It lies where it met things for what is left.
        if borne {
            flight.touched_s += left;
            flight.calm_s += if calm { left } else { 0.0 };
        }
        crumb.place = Place::Air(flight);
        struck
    }

    /// Whether one in `flight` has taken as long as it may to find its rest.
    fn is_late(&self, flight: &Flight) -> bool {
        flight.touched_s > self.touched_s
    }

    /// The normal of the ground under `crumb`, where it may meet that within `way` m.
    pub(super) fn lies(&self, crumb: &Crumb, way: f32) -> Option<Vec3> {
        let height = |at: Vec2| self.floor.height_at(at);
        let over = crumb.at.y - height(crumb.at.xz());
        // The ground may come up to meet it as fast as it goes.
        (over < crumb.half.length() + 2.0 * way).then(|| slope(height, crumb.at.xz()))
    }

    /// Moves `crumb` as `flight` does for `h` s, but no farther than to where it first stands [`SLOP_M`] deep in
    /// something near: the share of `h` it went.
    fn goes(&self, crumb: &mut Crumb, flight: &Flight, h: f32, (near, lies, others): Near) -> f32 {
        let after = |share: f32| {
            let turned = Quat::from_scaled_axis(flight.spin * h * share) * crumb.turn;
            (crumb.at + flight.velocity * h * share, turned.normalize())
        };
        let (at, turn) = after(1.0);
        let mut share: f32 = 1.0;
        if near.is_empty() && lies.is_none() && others.is_empty() {
            (crumb.at, crumb.turn) = (at, turn);
            return share;
        }
        let over = |at: Vec3| at.y - self.floor.height_at(at.xz());
        let stands = lies.map(|normal| (normal, over(crumb.at), over(at)));
        let corners = corners(crumb.half, crumb.turn).into_iter();
        for (from, to) in corners.zip(self::corners(crumb.half, turn)) {
            if let Some((normal, before, after)) = stands {
                let gap = |from: Vec3, over: f32| (from + Vec3::Y * over).dot(normal) + SLOP_M;
                let (before, after) = (gap(from, before), gap(to, after));
                if before > 0.0 && after < 0.0 {
                    share = share.min(before / (before - after));
                }
            }
            for &(s, c) in near {
                let meets = self.sites[s].enters(c, (crumb.at + from, at + to), SLOP_M);
                share = share.min(meets.unwrap_or(1.0));
            }
        }
        for other in others {
            let clear = |share: f32| other.deep(crumb, after(share), h * share) <= SLOP_M;
            if clear(share) || !clear(0.0) {
                continue;
            }
            let mut before = 0.0;
            for _ in 0..HALVES {
                let half = f32::midpoint(before, share);
                if clear(half) {
                    before = half;
                } else {
                    share = half;
                }
            }
        }
        (crumb.at, crumb.turn) = after(share);
        share
    }

    /// Where `crumb` stands in something near.
    pub(super) fn contacts(
        &self,
        crumb: &Crumb,
        flight: Flight,
        (near, lies, others): Near,
    ) -> Vec<Contact> {
        let reach = crumb.half.length();
        let corners = corners(crumb.half, crumb.turn);
        let mut contacts = Vec::new();
        let mut meet = |from: Vec3, normal: Vec3, deep: f32, on: Footing, yields: Option<f32>| {
            let under = match on {
                Footing::Floor => Vec3::ZERO,
                Footing::Chunk(s, c) => self.sites[s].velocity(c, crumb.at + from, self.step),
                Footing::Moving(velocity) | Footing::Held(velocity) => velocity,
            };
            let goes = flight.velocity + flight.spin.cross(from) - under;
            contacts.push(Contact {
                from,
                normal,
                deep,
                under,
                on,
                bit: yields.is_some(),
                yields: yields.unwrap_or(0.0),
                came: goes.dot(normal),
                pushed: 0.0,
                held: 0.0,
            });
        };
        if let Some(normal) = lies {
            let over = crumb.at.y - self.floor.height_at(crumb.at.xz());
            for from in corners {
                let gap = (from + Vec3::Y * over).dot(normal);
                if gap < 0.0 {
                    meet(from, normal, -gap, Footing::Floor, None);
                }
            }
        }
        for &(s, c) in near {
            if self.sites[s].nearest(c, crumb.at).0 > reach {
                continue;
            }
            for from in corners {
                let (gap, normal) = self.sites[s].nearest(c, crumb.at + from);
                if (-INSIDE_M..0.0).contains(&gap) {
                    meet(from, normal, -gap, Footing::Chunk(s, c), None);
                }
            }
        }
        let late = self.is_late(&flight);
        for other in others {
            let Some((out, patch)) = other.stands(crumb) else {
                continue;
            };
            let deepest = patch.iter().map(|&(_, deep)| deep).fold(0.0, f32::max);
            if late && !matches!(other.on, Footing::Moving(_)) && deepest > RESTS_M {
                // As a whole, whatever else it lies on.
                meet(Vec3::ZERO, Vec3::Y, other.rises(crumb), other.on, Some(0.0));
                continue;
            }
            let yields = Some(other.yields(crumb, out));
            for (corner, deep) in patch {
                meet(corner - crumb.at, out, deep, other.on, yields);
            }
        }
        contacts
    }

    /// Lays a crumb down as it is, on the contact that bears it most.
    fn rest(&self, crumb: &mut Crumb, contacts: &[Contact]) {
        let bearing = (contacts.iter().filter(|contact| !contact.moves()))
            .max_by(|a, b| a.normal.y.total_cmp(&b.normal.y));
        let floor = self.floor.height_at(crumb.at.xz());
        let chunk = bearing.and_then(|contact| match contact.on {
            Footing::Chunk(site, chunk) => Some((contact.normal, site, chunk)),
            _ => None,
        });
        crumb.place = chunk.map_or(Place::Ground(floor), |(normal, site, chunk)| {
            let frame = self.sites[site].frame(chunk);
            let (off, _) = self.sites[site].nearest(chunk, crumb.at);
            let back = frame.rotation.inverse();
            Place::On(Rest {
                site,
                chunk,
                at: frame.inverse_transform_point(crumb.at).into(),
                normal: back * normal,
                turn: back * crumb.turn,
                off,
            })
        });
    }
}

/// THE CONTACT. Takes out of `flight` what goes into what its contacts stand in, gives back the
/// bounce, and holds back what slides as far as a friction of `rubs` reaches.
fn settle(crumb: &Crumb, flight: &mut Flight, contacts: &mut [Contact], rubs: f32, h: f32) {
    let shed = &crumb.matter.shed;
    let unspin = unspin(crumb.half);
    let (turn, back) = (crumb.turn, crumb.turn.inverse());
    // What a push of `by` at `from` its middle turns it by.
    let turns = |from: Vec3, by: Vec3| turn * (unspin * (back * from.cross(by)));
    for _ in 0..TURNS {
        for contact in &mut *contacts {
            let (from, normal) = (contact.from, contact.normal);
            let goes = |flight: &Flight| flight.velocity + flight.spin.cross(from) - contact.under;
            // How far a unit push at the contact along `way` moves it there.
            let gives = |way: Vec3| 1.0 + turns(from, way).cross(from).dot(way);
            let wanted = if contact.came < -BLOW_M_S {
                -shed.restitution * contact.came
            } else {
                ((contact.deep - SLOP_M).max(0.0) * EASES_PER_S).min(EASE_M_S)
            };
            let wanted = wanted.lerp(contact.came.min(wanted), contact.yields);
            let more = (wanted - goes(flight).dot(normal)) / gives(normal);
            let more = more.max(-contact.pushed);
            contact.pushed += more;
            flight.velocity += normal * more;
            flight.spin += turns(from, normal * more);
            let slides = goes(flight).reject_from_normalized(normal);
            let far = slides.length();
            if far > 1e-4 {
                let way = slides / far;
                let most = (rubs * contact.pushed - contact.held).max(0.0);
                let holds = (far / gives(way)).min(most);
                contact.held += holds;
                flight.velocity -= way * holds;
                flight.spin += turns(from, way * -holds);
            }
        }
    }
    // Broken edges catch in what they roll over.
    flight.spin *= (1.0 - shed.bites_per_s * h).max(0.0);
    flight.spin = flight.spin.clamp_length_max(SPIN_RAD_S);
}

#[cfg(test)]
mod tests {
    use super::super::fine::Fine;
    use super::super::forms::Cut;
    use super::super::matter;
    use super::*;
    use crate::terrain_grid::{FIXTURE_EXTENT, HeightGrid};
    use crate::vfx::ViewRng;

    /// A BIT THAT FALLS COMES TO LIE ON THE GROUND, NOT IN IT, AT REST WITHIN SECONDS, as it happened to
    /// land: one that hangs, sinks, or trembles for ever shows that it is no brick, and one that is laid
    /// flat as it lands that a script moved it. Mutants: no push out of the ground; its turning left
    /// out of the contact; no friction.
    #[test]
    fn a_thrown_bit_comes_to_rest_on_the_ground() {
        let matter = matter::matter("Brick").expect("the shipped brick sheds rubble");
        let ground = HeightGrid::new(vec![0.0; 4].into(), 2, FIXTURE_EXTENT);
        let fine = Fine::default();
        let scene = Scene {
            sites: &[],
            floor: fine.floor(&ground),
            // Fixture: a frame at 60 Hz.
            step: Step {
                now: 1,
                dt: 1.0 / 60.0,
            },
            touched_s: settles_s(1.0),
        };
        for k in 0..24 {
            let turned = k as f32;
            // Fixture: a brick let go a metre up, each turned, thrown and spun its own way.
            let mut crumb = Crumb::fixture(matter, Vec3::Y, Place::Lost);
            crumb.turn = Quat::from_euler(EulerRot::XYZ, turned, 2.0 * turned, 0.5 * turned);
            let velocity = Quat::from_rotation_y(turned) * Vec3::new(2.0, 1.0, 0.0);
            let spin = Quat::from_rotation_x(turned) * (Vec3::Z * 9.0);
            crumb.place = Place::Air(Flight::of(velocity, spin));
            let (mut struck, mut frames) = (0.0_f32, 0);
            while let Place::Air(flight) = crumb.place {
                struck = struck.max(scene.fly(&mut crumb, flight, &mut []));
                frames += 1;
                // An absurd end: a brick let go from a table lies still long before this.
                assert!(frames < 60 * 8, "throw {k} still moves at {}", crumb.at);
            }
            assert!(matches!(crumb.place, Place::Ground(_)), "throw {k}");
            assert!(struck > 2.0, "throw {k} landed at {struck} m/s");
            let lowest = (0..8)
                .map(|corner| {
                    let side = |bit: usize| if corner & bit == 0 { -CORNER } else { CORNER };
                    let out = Vec3::new(side(1), side(2), side(4));
                    (crumb.at + crumb.turn * (crumb.half * out)).y
                })
                .fold(f32::INFINITY, f32::min);
            assert!(
                lowest.abs() < 0.01,
                "throw {k} lies {lowest} m off the ground"
            );
        }
    }

    /// WHERE A BIT COMES TO LIE DOES NOT HANG ON HOW LONG THE FRAMES ARE, AND NONE IS LOST ON THE WAY: a chip
    /// falls through many times its own thickness in a frame, and one found under the floor counts as run
    /// over by rubble. Mutants: a step that goes on into the ground; what it falls in a step taken at the
    /// speed it ends with.
    #[test]
    fn a_bit_comes_to_lie_where_it_does_at_any_frame_rate() {
        let matter = matter::matter("Brick").expect("the shipped brick sheds rubble");
        let ground = HeightGrid::new(vec![0.0; 4].into(), 2, FIXTURE_EXTENT);
        let fine = Fine::default();
        for cut in [Cut::Chip, Cut::Shard, Cut::Bat, Cut::Whole] {
            // Fixture: 64 let go a storey up, all thrown one way, each turned and spun its own.
            let lies = [200.0, 60.0, 20.0, 4.0].map(|fps: f32| {
                let scene = Scene {
                    sites: &[],
                    floor: fine.floor(&ground),
                    step: Step {
                        now: 1,
                        dt: fps.recip(),
                    },
                    touched_s: settles_s(1.0),
                };
                let mut rng = ViewRng::seeded(7);
                let mut mean = Vec3::ZERO;
                for k in 0..64 {
                    let mut crumb = Crumb::fixture(matter, Vec3::Y * 3.0, Place::Lost);
                    (crumb.cut, crumb.half) = (cut, matter.bit(cut, &mut rng));
                    let mut any = || rng.range(-3.0, 3.0);
                    crumb.turn = Quat::from_euler(EulerRot::XYZ, any(), any(), any());
                    let spin = Vec3::new(any(), any(), any());
                    crumb.place = Place::Air(Flight::of(Vec3::X * 2.0, spin));
                    while let Place::Air(flight) = crumb.place {
                        scene.fly(&mut crumb, flight, &mut []);
                    }
                    assert!(
                        matches!(crumb.place, Place::Ground(_)),
                        "{cut:?} {k} at {fps} frames a second: {:?}",
                        crumb.place
                    );
                    mean += crumb.at / 64.0;
                }
                mean
            });
            // Believable: how it tumbles is another each time, so the mean of them within a hand or two.
            for at in &lies[1..] {
                assert!(at.distance(lies[0]) < 0.3, "{cut:?}: {lies:?}");
            }
        }
    }
}
