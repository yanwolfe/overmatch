//! A tank as the closed bodies a shot meets and a picture of it shows, posed as a record has it, in the
//! record's frame: what the picture's rays are cast against ([`super::rays`]), and what the stage draws
//! ([`super::form`]). The game's damage model, game state only.

use bevy::math::Affine3A;
use bevy::prelude::*;

use crate::bake::MeshGeometry;
use crate::ballistics::{self, Plug, VolumeMaterial};
use crate::damage_cam::{Stance, shapes};
use crate::kind::Kind;
use crate::kind::words::Spot;
use crate::spec::VolumeSpec;
use crate::substances::SubstanceRegistry;
use crate::tank::proxy_of;
use crate::tank_viewer::{Block, hit_look};

/// What a body is in the tank.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Part {
    /// Its main armour.
    Armour,
    /// Covers and guards on the armour or before it.
    External,
    /// The running gear, its tracks among it.
    Gear,
    Module,
    Crew,
    /// A shell in its rack.
    Shell,
    /// What no round meets: a fender, a tool box.
    Dressing,
}

impl Part {
    /// Whether it is of what closes the tank in.
    pub(super) fn is_hull(self) -> bool {
        matches!(self, Self::Armour | Self::External | Self::Gear)
    }

    /// What of the damage model it is.
    pub(super) fn block(self) -> Block {
        match self {
            Self::Armour | Self::External | Self::Dressing => Block::Armour,
            Self::Gear => Block::Gear,
            Self::Module => Block::Module,
            Self::Crew => Block::Crew,
            Self::Shell => Block::Shell,
        }
    }
}

/// One closed body: a primitive of a node, a track, a shell in its place.
pub(super) struct Body<'k> {
    /// Its place among those of its kind, the same however the tank stands.
    pub(super) number: usize,
    /// Its node, or a track's or a shell's own name.
    pub(super) node: &'k str,
    /// The component whose HP pool it shares; `None` for what has none.
    pub(super) component: Option<&'k str>,
    pub(super) part: Part,
    /// Whether one sees it from outside.
    pub(super) is_outside: bool,
    /// Whether it wears no paint: rubber, and the tracks.
    pub(super) is_bare: bool,
    /// What it is made of, by its name in the registry; `None` for what no round meets.
    pub(super) matter: Option<&'k str>,
    pub(super) mesh: &'k MeshGeometry,
    /// From its mesh's frame to the record's.
    pub(super) stands: Affine3A,
}

impl Body<'_> {
    /// Its corners in the record's frame.
    pub(super) fn corners(&self) -> impl Iterator<Item = Vec3> + '_ {
        (self.mesh.positions.iter()).map(|&at| self.stands.transform_point3(at.into()))
    }
}

/// What a round so `wide` met of `bodies` as it came to them at `entry` along the unit `along` ([`ballistics::plug`]).
pub(super) fn plug(
    bodies: &[&Body],
    (entry, along): (Vec3, Vec3),
    wide: f32,
    fitted: f32,
) -> Option<Plug> {
    /// Resolution, metres: no tank is as long.
    const FAR: f32 = 20.0;
    let substances = SubstanceRegistry::shipped_static();
    let solid = |body: &&Body| {
        let (_, turned, at) = body.stands.to_scale_rotation_translation();
        let matter = body.matter.expect("a round meets matter");
        ballistics::Body {
            shape: ballistics::Shape::at(body.mesh, at, turned),
            material: (VolumeMaterial::of(substances, matter))
                .expect("a kind is refused with a volume of a matter that is not in the registry"),
        }
    };
    let solid: Vec<_> = bodies.iter().map(solid).collect();
    let line = Ray3d::new(entry, Dir3::new(along).expect("a round went somewhere"));
    ballistics::plug(&solid.iter().collect::<Vec<_>>(), line, wide, fitted, FAR)
}

/// Where the words of `kind` have the volume `node`: with its piece, or where its whole component is. `None` for what is
/// no volume and in no piece.
pub(super) fn spot(kind: &Kind, node: &str) -> Option<Spot> {
    let (words, year) = (kind.words(), kind.id().year);
    words.volume(year, node).or_else(|| {
        let (whole, _) = kind.sheet().volume_on(node)?;
        words.volume(year, whole)
    })
}

/// Every body of a tank of `kind` that stands so, a shell in each place of its racks.
pub(super) fn of<'k>(kind: &'k Kind, stance: &Stance) -> Vec<Body<'k>> {
    let (sheet, geometry, body) = (kind.sheet(), kind.body().geometry(), kind.body());
    let stands = shapes::nodes(kind, stance);
    let mut all = Vec::new();
    let mut add = |node, component, part, is_outside, is_bare, mesh: &'k MeshGeometry, stands| {
        let matter = mesh.substance.as_ref().map(|matter| &*matter.name);
        // A track's own mesh names none.
        let track = (part == Part::Gear).then_some(&*sheet.track.substance);
        all.push(Body {
            number: all.len(),
            node,
            component,
            part,
            is_outside,
            is_bare,
            matter: matter.or(track),
            mesh,
            stands,
        });
    };
    for &at in &geometry.ballistic_volumes {
        let node = &geometry.nodes[at];
        let (whole, volume) = (sheet.volume_on(&node.name))
            .expect("a kind's ballistic nodes are the volumes its sheet declares");
        let (part, component) = match Block::of(kind, &node.name) {
            Block::Crew => (Part::Crew, Some(whole)),
            Block::Module => (Part::Module, Some(whole)),
            Block::Shell => (Part::Shell, Some(whole)),
            Block::Gear => (Part::Gear, None),
            Block::Armour if matches!(volume, VolumeSpec::MainArmour) => (Part::Armour, None),
            Block::Armour => (Part::External, None),
        };
        let is_outside = part.is_hull() || proxy_of(kind, &node.name).is_none();
        for mesh in &node.primitives {
            let matter = mesh.substance.as_ref().expect("a round meets matter");
            let is_bare = matter.name == hit_look().tank.bare.0;
            add(
                &*node.name,
                component,
                part,
                is_outside,
                is_bare,
                mesh,
                stands[at],
            );
        }
    }
    let root = shapes::hull_from_root(geometry);
    for track in body.belts().strips() {
        add(track.name, None, Part::Gear, true, true, &track.mesh, root);
    }
    let stowed = body.stowed();
    for shell in stowed.shells() {
        let on = stands[geometry.by_name[&shell.on]];
        let place = on * shell.stands.compute_affine();
        let name = &*shell.name;
        add(
            name,
            Some(name),
            Part::Shell,
            false,
            false,
            stowed.mesh(shell),
            place,
        );
    }
    for (at, mesh) in kind.dressing() {
        let node = &*geometry.nodes[*at].name;
        add(node, None, Part::Dressing, true, false, mesh, stands[*at]);
    }
    all
}

#[cfg(test)]
mod zz {
    use super::*;
    fn next(seed: &mut u64) -> f32 { *seed ^= *seed << 13; *seed ^= *seed >> 7; *seed ^= *seed << 17; (*seed >> 40) as f32 / (1u64 << 24) as f32 }

    #[test]
    fn zz_every_body_is_walked() {
        let mut seed = 7u64;
        for kind in crate::kind::shipped().iter() {
            let all = of(kind, &default());
            let mut names: Vec<&str> = all.iter().filter(|b| b.matter.is_some()).map(|b| b.node).collect();
            names.sort(); names.dedup();
            for name in names {
                let bodies: Vec<&Body> = all.iter().filter(|b| b.node == name).collect();
                let (mut some, mut none, mut panics) = (0, 0, 0);
                let mut said = String::new();
                for _ in 0..120 {
                    let b = bodies[(next(&mut seed) * bodies.len() as f32) as usize % bodies.len()];
                    let n = b.mesh.indices.len() / 3;
                    let t = (next(&mut seed) * n as f32) as usize % n;
                    let c = |k: usize| b.stands.transform_point3(Vec3::from(b.mesh.positions[b.mesh.indices[3 * t + k] as usize]));
                    let (p, q, r) = (c(0), c(1), c(2));
                    let (mut u, mut v) = (next(&mut seed), next(&mut seed));
                    if u + v > 1.0 { u = 1.0 - u; v = 1.0 - v; }
                    let at = p + (q - p) * u + (r - p) * v;
                    let Some(n) = (q - p).cross(r - p).try_normalize() else { continue };
                    let side = n.any_orthonormal_vector();
                    let along = (-n + (side * (next(&mut seed) - 0.5) + n.cross(side) * (next(&mut seed) - 0.5)) * 3.0).normalize();
                    for (wide, fitted) in [(0.088, 0.0), (0.037, 0.0), (1e-3, 0.0), (0.075, 0.03)] {
                        let got = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| plug(&bodies, (at, along), wide, fitted).map(|p| (p.matter, p.thick, p.beyond(0.01)))));
                        match got {
                            Ok(Some((m, t, b))) if m.is_finite() && t.is_finite() && b <= m + 1e-5 => some += 1,
                            Ok(Some(x)) => { panics += 1; said = format!("{x:?}"); }
                            Ok(None) => none += 1,
                            Err(e) => { panics += 1; said = e.downcast_ref::<String>().cloned().unwrap_or_default(); }
                        }
                    }
                }
                if none + panics > 0 { println!("ZZ {} {name}: {some} told, {none} none, {panics} panics {}", kind.sheet().display_name, said.chars().take(200).collect::<String>()); }
            }
            println!("ZZ {} done", kind.sheet().display_name);
        }
    }

    #[test]
    fn zz_within() {
        for kind in crate::kind::shipped().iter() {
            for body in of(kind, &default()) {
                if !matches!(body.part, Part::Crew | Part::Module | Part::Shell | Part::Gear) { continue; }
                let n = body.mesh.positions.len() as f32;
                let mid = body.mesh.positions.iter().map(|&p| body.stands.transform_point3(Vec3::from(p))).sum::<Vec3>() / n;
                let is = shapes::is_within(kind, &default(), mid);
                if is == (body.part == Part::Gear) { println!("ZZW {} {:?} {}: {is} at {mid}", kind.sheet().display_name, body.part, body.node); }
            }
        }
    }
}
