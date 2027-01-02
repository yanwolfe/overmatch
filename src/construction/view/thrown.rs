//! What an opening throws out of the back of a wall, in the game's environment destruction (game state
//! only), view only: how much, from where and how fast, read from the record's own entries
//! ([`Broke::Hole`], [`Broke::Dust`]) and told to what draws it ([`ThrownOut`]).
//!
//! What a round crushed in its channel is not thrown, nor what the entry rounds to no speed.
//! ACCEPTED: each player's machine throws its own. They push nothing, add no ground and agree on no
//! place, and a player who joins late finds none.

use bevy::prelude::*;

use super::DrawnPieces;
use super::crumbs::{BreakShown, Broke};
use crate::construction::ConstructionKind;
use crate::construction::breakage::Breakage;
use crate::construction::hole::Solid;
use crate::substances::{SubstanceRegistry, SurfaceFeedback};
use crate::vfx::ThrownOut;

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
            Broke::Hole(c, hole) if hole.speed > 0 => {
                let (centroid, block) = (kind.baked_centroid(c), &kind.layout.blocks[c]);
                let solid = hole.solid(centroid);
                let (middle, took) = solid.takes(block, &breakage.lost_before(c, hole))?;
                let crushed = hole.crushed(centroid, block).map_or(0.0, |(_, m3)| m3);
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
    use super::*;
    use crate::construction::hole::Cut;
    use crate::construction::tests::shipped_library;

    /// WHAT LEAVES A WALL IS WHAT IT LOST, ONCE: what an opening through a wall of many chunks throws is the
    /// matter it took but for what the round crushed, as one thing at the opening's back, at its speed.
    /// Mutants: a cloud a chunk; a round's own dust thrown with the bricks; what a hole before took,
    /// thrown again; one that leaves by the front. Fixture: a burst's breach, and a round's hole in its
    /// edge, through the shipped brick wall.
    #[test]
    fn an_opening_throws_what_it_took_as_one() {
        let kind = shipped_library().get("wall_brick").expect("it is shipped");
        let cut = |x: f32, (front, back): (f32, f32), speed: f32, burst: bool| Cut {
            from: Vec3::new(x, 1.5, -0.125),
            to: Vec3::new(x, 1.5, 0.125),
            front,
            back,
            speed,
            burst,
        };
        let breach = cut(0.5, (0.26, 0.7), 12.0, true);
        let round = cut(1.2, (0.05, 0.3), 13.0, false);
        let mut breakage = Breakage::new(kind.clone(), 3);
        for (cut, before) in [(&breach, &[][..]), (&round, &[&breach][..])] {
            let (mut chunks, mut all): (usize, Option<Lost>) = (0, None);
            let mut took = 0.0;
            for c in 0..kind.layout.blocks.len() {
                let (centroid, block) = (kind.baked_centroid(c), &kind.layout.blocks[c]);
                let hole = cut.hole(centroid).expect("it opens");
                breakage.live.holes[c].push(hole);
                let before: Vec<Solid> = before.iter().map(|cut| cut.solid()).collect();
                if let Some((_, m3)) = cut.solid().takes(block, &before) {
                    took += m3 - hole.crushed(centroid, block).map_or(0.0, |(_, m3)| m3);
                }
                let Some((_, lost)) = Lost::of(&Broke::Hole(c, hole), &breakage) else {
                    continue;
                };
                chunks += 1;
                all = Some(all.map_or(lost, |all| all.with(&lost).expect("one opening's")));
            }
            let all = all.expect("it took something").out;
            assert!(chunks > 1, "the fixture crosses chunks");
            assert!((all.m3 / took - 1.0).abs() < 0.02, "{} of {took}", all.m3);
            assert!((all.velocity - Vec3::Z * cut.speed).length() < 0.01 * cut.speed);
            assert!((all.at.z - cut.to.z).abs() < 0.01, "{} at its back", all.at);
            assert!(all.at.distance(cut.to) < cut.back, "{} in it", all.at);
        }
    }
}
