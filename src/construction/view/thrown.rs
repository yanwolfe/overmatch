//! What an opening throws out of the back of a wall, in the game's environment destruction (game state
//! only), view only: how much, from where and how fast, read from the record's own entries
//! ([`Broke::Hole`], [`Broke::Dust`]) and told to what draws it: the units it was laid of ([`CameLoose`]),
//! and its dust, with the splinters of what is laid of none ([`ThrownOut`]).
//!
//! What a round crushed in its channel is not thrown, nor what the entry rounds to no speed.
//! ACCEPTED: each player's machine throws its own. They push nothing, add no ground and agree on no
//! place, and a player who joins late finds none.

use bevy::prelude::*;

use super::DrawnPieces;
use super::crumbs::{BreakShown, Broke, CameLoose};
use crate::construction::ConstructionKind;
use crate::construction::breakage::Breakage;
use crate::construction::hole::Solid;
use crate::substances::{SubstanceRegistry, SurfaceFeedback};
use crate::vfx::ThrownOut;

/// How far aside a unit goes over how far on: as an opening widens, a metre aside a metre deep
/// ([`crate::construction::fracture::opening::flare`]).
const SPREADS: f32 = 1.0;

/// What leaves a wall, and how far about there the opening it left by reaches, m.
#[derive(Clone, Copy, Debug)]
struct Lost {
    out: ThrownOut,
    reach: f32,
}

impl Lost {
    /// What `broke` threw out of its chunk, in the construction's frame, as the chunk that it is of; `None`
    /// where nothing flies.
    fn of(broke: &Broke, breakage: &Breakage) -> Option<(usize, Self)> {
        let (kind, live) = (&*breakage.kind, &breakage.live);
        let (c, at, reach, velocity, m3) = match *broke {
            Broke::Hole(c, hole, (middle, took)) if hole.speed > 0 => {
                let centroid = kind.baked_centroid(c);
                let crushed = hole.crushed(centroid, &kind.layout.blocks[c]);
                let crushed = crushed.map_or(0.0, |(_, m3)| m3);
                let solid = hole.solid(centroid);
                let axis = solid.axis.as_vec3();
                let deep = (middle - solid.from.as_vec3()).dot(axis);
                let at = middle + axis * (hole.long() - deep);
                let velocity = axis * f32::from(hole.speed);
                (c, at, solid.back as f32, velocity, took - crushed)
            }
            Broke::Dust(c, velocity) => {
                let way = velocity.try_normalize()?;
                let (centroid, block) = (kind.baked_centroid(c), &kind.layout.blocks[c]);
                let holes: Vec<Solid> = (live.holes[c].iter())
                    .map(|hole| hole.solid(centroid))
                    .collect();
                let gone: f32 = (holes.iter().enumerate())
                    .filter_map(|(k, hole)| hole.takes(block, &holes[..k]))
                    .map(|(_, m3)| m3)
                    .sum();
                let deep = (block.points.iter())
                    .map(|&p| (p - centroid).dot(way))
                    .fold(0.0, f32::max);
                let reach = (block.max - block.min).length() / 2.0;
                let left = live.structure.chunks[c].volume - gone;
                (c, centroid + way * deep, reach, velocity, left)
            }
            Broke::Hole(..) | Broke::Joint(..) | Broke::Chunk(..) => return None,
        };
        let material = &live.structure.chunks[c].material;
        let out = ThrownOut {
            at,
            velocity,
            m3,
            chips: material.units.is_none(),
            feedback: feedback(kind, c),
        };
        (m3 > 0.0).then_some((c, Self { out, reach }))
    }

    /// Its units, as close together as they were laid and clear of the wall, `of` the chunk they are of.
    fn units(&self, of: (Entity, usize)) -> CameLoose {
        let (at, velocity, m3) = (self.out.at, self.out.velocity, self.out.pieces_m3());
        let reach = (3.0 * m3 / (4.0 * std::f32::consts::PI)).cbrt();
        CameLoose {
            of,
            at: at + velocity.normalize() * reach,
            reach,
            m3,
            velocity,
            spreads: SPREADS,
        }
    }

    /// The two as one, where they are of one matter and leave side by side, the same way: as all does of one
    /// opening, whatever chunks it was cut in.
    fn with(&self, other: &Self) -> Option<Self> {
        let (one, two) = (self.out, other.out);
        let beside = one.at.distance(two.at) < self.reach + other.reach;
        if !beside || one.feedback != two.feedback || one.velocity.dot(two.velocity) <= 0.0 {
            return None;
        }
        let m3 = one.m3 + two.m3;
        let share = two.m3 / m3;
        Some(Self {
            out: ThrownOut {
                at: one.at.lerp(two.at, share),
                velocity: one.velocity.lerp(two.velocity, share),
                m3,
                ..one
            },
            reach: self.reach.max(other.reach),
        })
    }
}

fn feedback(kind: &ConstructionKind, c: usize) -> SurfaceFeedback {
    let element = &kind.asset.elements[usize::from(kind.layout.element_of[c])];
    SubstanceRegistry::shipped_static()
        .hard(&kind.asset.materials[usize::from(element.material)])
        .expect("an admitted construction's material is a hard substance")
        .feedback
}

/// Throws what was first shown to leave a wall this frame.
pub(super) fn throw(
    mut breaks: MessageReader<BreakShown>,
    constructions: Query<(&Breakage, &Transform)>,
    pieces: DrawnPieces,
    mut units: MessageWriter<CameLoose>,
    mut commands: Commands,
) {
    let mut openings: Vec<Lost> = Vec::new();
    for shown in breaks.read().filter(|shown| !shown.late()) {
        let Ok((breakage, stands)) = constructions.get(shown.construction) else {
            continue; // Gone with its world since.
        };
        let Some((c, mut lost)) = Lost::of(&shown.broke, breakage) else {
            continue;
        };
        let frame = (pieces.frame(shown.construction, c)).unwrap_or(stands.to_isometry());
        lost.out.at = frame * lost.out.at;
        lost.out.velocity = frame.rotation * lost.out.velocity;
        if !lost.out.chips {
            units.write(lost.units((shown.construction, c)));
        }
        let one = (openings.iter_mut()).find_map(|one| one.with(&lost).map(|both| (one, both)));
        match one {
            Some((one, both)) => *one = both,
            None => openings.push(lost),
        }
    }
    for Lost { out, .. } in openings {
        commands.trigger(out);
    }
}

#[cfg(test)]
mod tests {
    use bevy::ecs::system::RunSystemOnce;

    use super::*;
    use crate::construction::hole::Cut;
    use crate::construction::tests::shipped_library;

    #[derive(Resource, Default)]
    struct Told(Vec<ThrownOut>);

    /// WHAT LEAVES A WALL IS WHAT IT LOST, ONCE: what an opening through a wall of many chunks throws is the
    /// matter it took but for what a round crushed, one cloud at the opening's back, at its speed; and a wall
    /// laid of bricks gives all but the cloud's powder as bricks, from behind the wall, and no splinters. Of what
    /// broke long ago nothing flies. Mutants: a cloud a chunk; a round's own dust thrown with the bricks; the powder
    /// thrown as bricks once more; bricks that start in the wall or leave by the front. Fixture: a burst's breach and a round's hole through the
    /// shipped brick wall.
    #[test]
    fn an_opening_throws_what_it_took_as_one() {
        let kind = shipped_library().get("wall_brick").expect("it is shipped");
        for (front, back, speed, burst) in [(0.26, 0.7, 12.0, true), (0.05, 0.3, 13.0, false)] {
            let cut = Cut {
                from: Vec3::new(0.5, 1.5, -0.125),
                to: Vec3::new(0.5, 1.5, 0.125),
                front,
                back,
                speed,
                burst,
            };
            let mut took = 0.0;
            let mut broke = Vec::new();
            for (c, block) in kind.layout.blocks.iter().enumerate() {
                let centroid = kind.baked_centroid(c);
                let hole = cut.hole(centroid).expect("it opens");
                if let Some(of_it) = hole.solid(centroid).takes(block, &[]) {
                    took += of_it.1 - hole.crushed(centroid, block).map_or(0.0, |(_, m3)| m3);
                    broke.push(Broke::Hole(c, hole, of_it));
                }
            }
            assert!(broke.len() > 1, "the fixture crosses chunks");
            let thrown = |age_ticks: f64| {
                let mut world = World::new();
                world.init_resource::<Messages<BreakShown>>();
                world.init_resource::<Messages<CameLoose>>();
                world.init_resource::<Told>();
                world.add_observer(|out: On<ThrownOut>, mut told: ResMut<Told>| told.0.push(*out));
                let breakage = Breakage::new(kind.clone(), 3);
                let construction = world.spawn((breakage, Transform::IDENTITY)).id();
                for broke in broke.clone() {
                    world.write_message(BreakShown {
                        construction,
                        broke,
                        age_ticks,
                    });
                }
                world.run_system_once(throw).expect("it runs");
                let units: Vec<CameLoose> = world
                    .resource_mut::<Messages<CameLoose>>()
                    .drain()
                    .collect();
                (units, std::mem::take(&mut world.resource_mut::<Told>().0))
            };
            let (units, clouds) = thrown(0.0);
            let [cloud] = clouds[..] else {
                panic!("one cloud an opening: {clouds:?}");
            };
            assert!((cloud.m3 / took - 1.0).abs() < 1e-3, "{cloud:?} of {took}");
            assert!((cloud.velocity - Vec3::Z * speed).length() < 0.01 * speed);
            assert!(
                (cloud.at.z - cut.to.z).abs() < 0.01,
                "{cloud:?} at its back"
            );
            assert!(cloud.at.distance(cut.to) < back, "{cloud:?} in it");
            assert!(!cloud.chips, "bricks are no splinters");
            let loose: f32 = units.iter().map(|units| units.m3).sum();
            let pieces = cloud.pieces_m3();
            assert!(pieces < cloud.m3, "a cloud of something");
            assert!((loose / pieces - 1.0).abs() < 1e-3, "{loose} of {pieces}");
            for units in &units {
                let clear = units.at.z - units.reach - cut.to.z;
                assert!(clear > -0.01, "{units:?} starts in the wall");
                assert!(units.velocity.z > 0.0, "{units:?}");
            }
            let (units, clouds) = thrown(1e6);
            assert!(units.is_empty() && clouds.is_empty());
        }
    }
}
