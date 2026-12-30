//! The game's damage model: each track as a round and its debris meet it, one closed strip of the
//! shoes' steel along the belt's rest line of pins. The strip never moves: the server knows no other
//! course, and which shoe lies at a place of it is the belt's phase alone
//! ([`crate::track::contact::forces::material_link`]). The law:
//! `.agents/docs/design/armor-penetration-and-damage.md`, "The tracks".

use avian3d::prelude::Collider;
use bevy::prelude::*;

use super::template::hard_matter;
use crate::bake::{ColliderCache, MeshGeometry};
use crate::ballistics::armour_set::{PartSource, Role};
use crate::ballistics::{ArmorVolume, BallisticSurfaces, BallisticVolume, ExternalArmour};
use crate::damage::VolumeOf;
use crate::spec::TrackSpec;
use crate::substances::SubstanceRegistry;
use crate::track::running_gear::RunningGear;
use crate::track::side::{PerSide, Side};

/// A track's strip on a tank. The shoe a round strikes moves on, and a mark would stay behind on
/// the strip, so a strike on one leaves none ([`crate::hull_marks`]).
#[derive(Component)]
pub(crate) struct TrackBelt;

/// Both tracks of a kind.
pub(crate) struct Belts {
    strips: PerSide<BeltStrip>,
    /// What a shoe is to a round.
    matter: BallisticVolume,
}

/// One side's track, in the root's frame, which the running gear is measured in.
pub(crate) struct BeltStrip {
    /// What a record, a trace and a picture know it by.
    pub(crate) name: &'static str,
    pub(crate) mesh: MeshGeometry,
    collider: Collider,
    surfaces: BallisticSurfaces,
}

/// The name of `side`'s strip.
pub(crate) fn belt_name(side: Side) -> &'static str {
    match side {
        Side::Left => "Track_L",
        Side::Right => "Track_R",
    }
}

/// Shoes no strip can be made of.
#[derive(Debug)]
pub(crate) enum BeltFault {
    /// The track's substance states no density.
    Weightless { substance: String },
    /// The strip is so thick that it folds over itself where the belt bends.
    Folded { side: Side, plate_m: f32 },
}

impl std::fmt::Display for BeltFault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Weightless { substance } => write!(
                f,
                "track.substance {substance:?} states no density, so a shoe's mass says nothing of \
                 the steel a round meets; give its row the facts of its metal"
            ),
            Self::Folded { side, plate_m } => write!(
                f,
                "track.shoes: spread over its width and pitch a shoe's mass is a plate of {:.0} mm, \
                 which folds over itself on the way round the {side:?} track's wheels; correct the \
                 shoes' mass",
                plate_m * 1e3
            ),
        }
    }
}

impl Belts {
    /// The belts of `gear`, of the shoes `track` declares.
    pub(crate) fn new(track: &TrackSpec, gear: &RunningGear) -> Result<Self, BeltFault> {
        let density = (SubstanceRegistry::shipped_static().hard(&track.substance))
            .expect("the bake certified the track's hard substance (`L2.SPEC`)")
            .density()
            .ok_or_else(|| BeltFault::Weightless {
                substance: track.substance.clone(),
            })?;
        let geometry = gear.geometry();
        // DERIVED: a shoe's mass as one plate over the face it shows, the mean of the shoes the belt
        // repeats. The model's own shoe is solid where the real one is hollow.
        let plate_m = track.link_mass() / (geometry.model.width * geometry.pitch * density as f32);
        let strip = |side| -> Result<BeltStrip, BeltFault> {
            let [(inboard, _), _, (outboard, _)] = geometry.grip_columns(side);
            let across = [inboard.min(outboard), inboard.max(outboard)];
            let mesh = strip(gear.rest_line(side), plate_m, across)
                .ok_or(BeltFault::Folded { side, plate_m })?;
            Ok(BeltStrip {
                name: belt_name(side),
                collider: mesh.trimesh_collider(),
                surfaces: mesh.surfaces(),
                mesh,
            })
        };
        Ok(Self {
            strips: PerSide::new(strip(Side::Left)?, strip(Side::Right)?),
            matter: hard_matter(&track.substance),
        })
    }

    pub(crate) fn strips(&self) -> std::slice::Iter<'_, BeltStrip> {
        self.strips.values()
    }

    /// Their parts of the armour set, numbered from member `first`.
    pub(super) fn parts(&self, first: usize) -> impl Iterator<Item = PartSource<'_>> {
        (first..).zip(self.strips()).map(|(id, strip)| PartSource {
            id,
            node: None,
            pose: Transform::IDENTITY,
            shape: &strip.collider,
            surfaces: Some(&strip.surfaces),
            role: Role::Armour(id),
            there: true,
        })
    }

    /// Spawn them for the tank `root`, and add them to its `members`.
    pub(super) fn spawn(&self, commands: &mut Commands, root: Entity, members: &mut Vec<Entity>) {
        for strip in self.strips() {
            let strip = (
                Name::new(strip.name),
                ChildOf(root),
                Transform::IDENTITY,
                VolumeOf(root),
                (ArmorVolume, ExternalArmour, TrackBelt),
                self.matter.clone(),
            );
            members.push(commands.spawn(strip).id());
        }
    }
}

/// The closed `line` of the side plane, `(z, y)` counter-clockwise and back at its first point, as a
/// plate `plate_m` thick about it and as wide as `across`, low and high `x`, wound outward; `None`
/// where the plate folds over itself.
fn strip(line: &[Vec2], plate_m: f32, across: [f32; 2]) -> Option<MeshGeometry> {
    let line = &line[..line.len() - 1];
    let count = line.len();
    let along = |at: usize| (line[(at + 1) % count] - line[at % count]).normalize();
    let outward = |tangent: Vec2| Vec2::new(tangent.y, -tangent.x);
    // Each point's step to the plate's outer face, half a plate off both of its edges.
    let steps: Vec<Vec2> = (0..count)
        .map(|at| {
            let (before, after) = (outward(along(at + count - 1)), outward(along(at)));
            (before + after) / (1.0 + before.dot(after)) * (plate_m / 2.0)
        })
        .collect();
    let [inner, outer] =
        [-1.0_f32, 1.0].map(|way| (line.iter().zip(&steps)).map(move |(at, step)| at + step * way));
    let [inner, outer]: [Vec<Vec2>; 2] = [inner.collect(), outer.collect()];
    let runs_on = |face: &[Vec2]| {
        (0..count).all(|at| (face[(at + 1) % count] - face[at]).dot(along(at)) > 0.0)
    };
    if !(runs_on(&inner) && runs_on(&outer)) {
        return None;
    }
    // Four corners a point: the inner face's at low and at high `x`, then the outer face's.
    let positions = (inner.iter().zip(&outer))
        .flat_map(|(inner, outer)| {
            [inner, outer]
                .into_iter()
                .flat_map(|at| across.map(|x| [x, at.y, at.x]))
        })
        .collect();
    let indices = (0..count as u32)
        .flat_map(|at| {
            let next = (at + 1) % count as u32;
            let [inner_low, inner_high, outer_low, outer_high] =
                [0, 1, 2, 3].map(|corner| [4 * at + corner, 4 * next + corner]);
            // From one long edge to the other, outward on the left hand of the way there.
            let face =
                |[a, a_next]: [u32; 2], [b, b_next]: [u32; 2]| [a, b, b_next, a, b_next, a_next];
            [
                face(outer_low, outer_high),
                face(inner_high, inner_low),
                face(inner_low, outer_low),
                face(outer_high, inner_high),
            ]
            .into_iter()
            .flatten()
        })
        .collect();
    Some(MeshGeometry {
        positions,
        indices,
        substance: None,
        colliders: ColliderCache::default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::track::route::polyline_len;

    /// A strip is what the walk can pair a round's entry and exit on, and weighs what the shoes round
    /// the loop do, so a round pays for the steel the sheet gives them. Mutants: a face wound inward,
    /// a shoe's mass spread over another area.
    #[test]
    fn a_belt_is_one_closed_plate_as_heavy_as_its_shoes() {
        for kind in crate::kind::shipped_kinds() {
            let (track, gear) = (&kind.sheet().track, kind.running_gear());
            let registry = SubstanceRegistry::shipped_static();
            let density = registry.hard(&track.substance).unwrap().density().unwrap() as f32;
            for (side, strip) in Side::ALL.into_iter().zip(kind.body().belts().strips()) {
                let id = kind.id();
                crate::bake::manifold_gate(strip.name, 0, &strip.mesh, Vec3::ONE)
                    .unwrap_or_else(|found| panic!("{id}: {found:?}"));
                let corner = |at: u32| Vec3::from(strip.mesh.positions[at as usize]);
                let volume: f32 = (strip.mesh.indices.as_chunks::<3>().0.iter())
                    .map(|[a, b, c]| corner(*a).dot(corner(*b).cross(corner(*c))) / 6.0)
                    .sum();
                let shoes = polyline_len(gear.rest_line(side)) / gear.geometry().pitch;
                let (weighs, expected) = (volume * density, shoes * track.link_mass());
                assert!(
                    (weighs / expected - 1.0).abs() < 1e-3,
                    "{id}, {}: {weighs} kg for shoes of {expected} kg",
                    strip.name
                );
            }
        }
    }

    /// A plate thicker than its bends allow is refused, not laid through itself: the walk would pair
    /// the faces of another place.
    #[test]
    fn a_plate_that_folds_over_itself_is_refused() {
        let corners = [(0.0, 0.0), (0.2, 0.0), (0.2, 0.2), (0.0, 0.2), (0.0, 0.0)];
        let line = corners.map(Vec2::from);
        assert!(strip(&line, 0.15, [0.0, 1.0]).is_some());
        assert!(strip(&line, 0.25, [0.0, 1.0]).is_none());
    }
}
