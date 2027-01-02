//! How a loose bit moves by itself, in the game's environment destruction (game state only, view only):
//! a box under gravity whose corners meet the fine rubble, the ground and the whole pieces. It lands with
//! its substance's restitution and friction, turns as its inertia has it, and rests as it comes to lie.
//! The law and the page it was judged on: `.agents/scratch/crushed-rubble-into-the-game-2027-01-01.md`.
//!
//! Bits do not meet each other, nor the lumps among them ([`super::bodies`]): where many come to lie
//! they stand in each other, which a heap of broken brick hides.

use bevy::prelude::*;

use super::motion::{BEARING_COS, Bounds, Site, Step, slope};
use super::{Crumb, Place, Rest, matter};
use crate::fill::ShownGround;
use crate::track::derive::G;

/// Resolution: one step of a bit, s, and the most a frame takes: a longer frame has longer steps.
const STEP_S: f32 = 1.0 / 120.0;
const STEPS: f32 = 4.0;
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
const RESTS_M: f32 = 2.0 * SLOP_M;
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
/// ever.
const TOUCHED_S: f32 = 3.0;
/// Resolution: the fastest a bit turns, rad/s: 13° a step.
pub(super) const SPIN_RAD_S: f32 = 28.0;

/// What loose things come down on: the fine rubble, a bed of loose bricks under the surface that tracks
/// run on, or the terrain where that is higher.
#[derive(Clone, Copy)]
pub(super) struct Floor<'a>(pub(super) ShownGround<'a>);

impl Floor<'_> {
    pub(super) fn height_at(&self, at: Vec2) -> f32 {
        (self.rubble(at)).map_or_else(|| self.terrain(at), |(height, _)| height)
    }

    pub(super) fn terrain(&self, at: Vec2) -> f32 {
        self.0.terrain.height_at(at.x, at.y)
    }

    /// The height of the fine rubble at `at` and its normal, where it stands over the terrain.
    pub(super) fn rubble(&self, at: Vec2) -> Option<(f32, Vec3)> {
        let (surface, rise) = self.0.rubble.facet(at)?;
        let height = surface - matter::look().bed_m;
        (height > self.terrain(at)).then(|| (height, Vec3::new(-rise.x, 1.0, -rise.y).normalize()))
    }

    pub(super) fn contains(&self, at: Vec2) -> bool {
        self.0.contains(at)
    }
}

/// How a bit moves by itself.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Flight {
    pub(super) velocity: Vec3,
    /// Its turning, rad/s, world.
    pub(super) spin: Vec3,
    /// How long it has been calm, and in touch with something, s.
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
struct Contact {
    /// From the bit's middle.
    from: Vec3,
    normal: Vec3,
    deep: f32,
    /// How what it stands in moves there.
    under: Vec3,
    /// The site and chunk that is; `None` is the ground.
    on: Option<(usize, usize)>,
    /// How fast it goes along the normal before it is met, m/s; and what it has been pushed and held back
    /// by since, a kilogram of the bit.
    came: f32,
    pushed: f32,
    held: f32,
}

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

impl Scene<'_> {
    /// Moves `crumb`, in `flight`, through this frame: the fastest it came down on something, m/s, and none
    /// where nothing was struck.
    pub(super) fn fly(&self, crumb: &mut Crumb, mut flight: Flight) -> f32 {
        let dt = self.step.dt;
        let steps = (dt / STEP_S).round().clamp(1.0, STEPS);
        let h = dt / steps;
        let reach = crumb.half.length();
        let way = (flight.velocity.length() + G * dt) * dt;
        let mut about = Bounds::default();
        about.grow(crumb.at, reach + way);
        let near: Vec<(usize, usize)> = (self.sites.iter().enumerate())
            .flat_map(|(s, site)| site.near(&about).map(move |c| (s, c)))
            .filter(|&(s, c)| !self.sites[s].gone(c))
            .filter(|&(s, c)| self.sites[s].nearest(c, crumb.at).0 < reach + way)
            .collect();
        // The plane of the ground under it, for all of a frame: a bit is smaller than what the ground turns
        // in, and goes no farther.
        let height = |at: Vec2| self.floor.height_at(at);
        let lies = (crumb.at.y - height(crumb.at.xz()) < 2.0 * reach + way)
            .then(|| slope(height, crumb.at.xz()));
        let mut struck: f32 = 0.0;
        for _ in 0..steps as usize {
            flight.velocity.y -= G * h;
            let moves = |crumb: &mut Crumb, flight: &Flight| {
                crumb.at += flight.velocity * h;
                crumb.turn = (Quat::from_scaled_axis(flight.spin * h) * crumb.turn).normalize();
            };
            let mut contacts = self.contacts(crumb, flight, (&near, lies));
            if contacts.is_empty() {
                (flight.calm_s, flight.touched_s) = (0.0, 0.0);
                moves(crumb, &flight);
                continue;
            }
            let grounded = contacts.iter().any(|contact| contact.on.is_none());
            let bears = |contact: &Contact| contact.normal.y < -BEARING_COS;
            let covered = crumb.at.y + reach < self.floor.height_at(crumb.at.xz());
            if covered || (grounded && contacts.iter().any(bears)) {
                crumb.place = Place::Lost; // Rubble ran over it, or a piece came down on it.
                return struck;
            }
            for contact in contacts.iter().filter(|contact| contact.came < -BLOW_M_S) {
                let onto = contact.under - flight.velocity;
                struck = struck.max(onto.dot(contact.normal));
            }
            settle(crumb, &mut flight, &mut contacts, h);
            flight.touched_s += h;
            let speed = flight.velocity.length() + flight.spin.length() * reach;
            let out = contacts.iter().all(|contact| contact.deep < RESTS_M);
            flight.calm_s = if speed < CALM_M_S && out {
                flight.calm_s + h
            } else {
                0.0
            };
            if flight.calm_s > CALM_S || flight.touched_s > self.touched_s {
                self.rest(crumb, &contacts);
                return struck;
            }
            // Once what it stands in holds it up: it would sink by a step's fall first.
            moves(crumb, &flight);
        }
        crumb.place = Place::Air(flight);
        struck
    }

    /// Where `crumb` stands in one of the chunks `near`, or in the ground, whose normal is `lies` where it
    /// is as near.
    fn contacts(
        &self,
        crumb: &Crumb,
        flight: Flight,
        (near, lies): (&[(usize, usize)], Option<Vec3>),
    ) -> Vec<Contact> {
        let reach = crumb.half.length();
        let corners: [Vec3; 8] = std::array::from_fn(|corner| {
            let side = |bit: usize| if corner & bit == 0 { -CORNER } else { CORNER };
            crumb.turn * (crumb.half * Vec3::new(side(1), side(2), side(4)))
        });
        let mut contacts = Vec::new();
        let mut meet = |from: Vec3, normal: Vec3, deep: f32, on: Option<(usize, usize)>| {
            let under = on.map_or(Vec3::ZERO, |(s, c)| {
                self.sites[s].velocity(c, crumb.at + from, self.step)
            });
            let goes = flight.velocity + flight.spin.cross(from) - under;
            contacts.push(Contact {
                from,
                normal,
                deep,
                under,
                on,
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
                    meet(from, normal, -gap, None);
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
                    meet(from, normal, -gap, Some((s, c)));
                }
            }
        }
        contacts
    }

    /// Lays a crumb down as it is, on the contact that bears it most.
    fn rest(&self, crumb: &mut Crumb, contacts: &[Contact]) {
        let bearing = (contacts.iter())
            .max_by(|a, b| a.normal.y.total_cmp(&b.normal.y))
            .expect("nothing comes to rest on nothing");
        let floor = self.floor.height_at(crumb.at.xz());
        crumb.place = bearing.on.map_or(Place::Ground(floor), |(site, chunk)| {
            let frame = self.sites[site].frame(chunk);
            let back = frame.rotation.inverse();
            Place::On(Rest {
                site,
                chunk,
                at: frame.inverse_transform_point(crumb.at).into(),
                normal: back * bearing.normal,
                turn: back * crumb.turn,
            })
        });
    }
}

/// THE CONTACT. Takes out of `flight` what goes into what its contacts stand in, gives back the
/// bounce, and holds back what slides as far as friction reaches.
fn settle(crumb: &Crumb, flight: &mut Flight, contacts: &mut [Contact], h: f32) {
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
            let more = (wanted - goes(flight).dot(normal)) / gives(normal);
            let more = more.max(-contact.pushed);
            contact.pushed += more;
            flight.velocity += normal * more;
            flight.spin += turns(from, normal * more);
            let slides = goes(flight).reject_from_normalized(normal);
            let far = slides.length();
            if far > 1e-4 {
                let way = slides / far;
                let most = (crumb.matter.friction * contact.pushed - contact.held).max(0.0);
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
    use super::super::matter;
    use super::*;
    use crate::fill::ShownFill;
    use crate::terrain_grid::{FIXTURE_EXTENT, HeightGrid};

    /// A BIT THAT FALLS COMES TO LIE ON THE GROUND, NOT IN IT, AT REST WITHIN SECONDS, as it happened to
    /// land: one that hangs, sinks, or trembles for ever shows that it is no brick, and one that is laid
    /// flat as it lands that a script moved it. Mutants: no push out of the ground; its turning left
    /// out of the contact; no friction.
    #[test]
    fn a_thrown_bit_comes_to_rest_on_the_ground() {
        let matter = matter::matter("Brick").expect("the shipped brick sheds rubble");
        let ground = HeightGrid::new(vec![0.0; 4].into(), 2, FIXTURE_EXTENT);
        let bare = ShownFill::default();
        let scene = Scene {
            sites: &[],
            floor: Floor(ShownGround {
                terrain: &ground,
                rubble: &bare.0,
            }),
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
                struck = struck.max(scene.fly(&mut crumb, flight));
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
}
