//! What a kind drawn in limbs draws, whole and broken: the wood its dressing holds ([`Wood`]) and
//! never a hull. Each corner has a normal and a place in the bark of its own, so light and bark run on
//! where two limbs meet; the bark is the kind's own ([`OwnSurface`]), tinted by the height it grew at
//! ([`BarkTint`]).
//!
//! **Whole**, it has a near shape and as many far ones as its view file holds ([`Far`]), under the same
//! kites, so its twigs hide the same share of what is behind them in all. One entity draws one of them by its
//! mesh handle ([`select_shapes`]): the coarsest whose difference from the near one is under a pixel in the
//! player's view, through a sight as without one.
//!
//! **Broken**, from its first swapped element on, it and each piece of it draw what their chunks hold of
//! the near one ([`Wood::part`]), at every distance, so the bark, the limbs and the twigs a player saw
//! stay where they were and are cut where the tree broke. A crack is dark where it meets the bark. A
//! hole, cut in its chunk's hull, opens in the bark ([`Solid::through`]); one through a chunk that only
//! holds thin limbs, as a fence's web does, is not drawn, since its wall would stand in the air between
//! them. Bare wood, in a hole as where the tree broke, is the kind's own, freshly split
//! (`construction_wood.wesl`).
//!
//! # The cut
//!
//! The bake deals the limbs that break with their solid out to its chunks ([`cut`]) and ships the pieces
//! in the kind's view file ([`Pieces`]) with the hash of what they were cut from ([`sources`]), so no map
//! load cuts any, and a file whose sources have changed is refused. A chunk draws ([`Cut`]):
//!
//! - **its skin**: its share of the limb's bark;
//! - **its walls**: bare wood, the section of the closed limb between it and another chunk, or the
//!   ground, drawn by either of the two while the other is not drawn with it, or its share of an end the
//!   bark leaves open, drawn always.
//!
//! Together they close, so a broken limb shows no inside. What a rooted trunk's tear leaves below it is the
//! ground's, drawn while a chunk stands over it: on a slope a stump's foot shows down to where the ground
//! is lowest, and the tear may lie above that. A part that is no solid's skin goes whole with the chunk it
//! hangs from.

use super::super::attachments::Attachments;
use super::super::drawn::{self, Pieces, Wall, far_name, sha256};
use super::relief::Field;
use super::*;

mod cut;

/// The wood a kind is drawn in.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Wood {
    pub(super) near: Vec<Limb>,
    /// From the finest to the coarsest.
    pub(super) far: Vec<Far>,
    pub(super) cut: Cut,
}

/// A shape that stands in for the near one.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Far {
    pub(super) faces: Faces,
    /// How far it strays from the near one to the eye, m, as the bake measured it.
    pub(super) gap_m: f32,
}

impl Far {
    /// Those of a view file, each part in what it `wears` by its key. Refuses what [`Faces::wood`] refuses.
    pub(super) fn all(
        shapes: &[drawn::Far],
        wears: impl Fn(&str) -> Wear,
    ) -> Result<Vec<Self>, String> {
        (shapes.iter().enumerate())
            .map(|(k, far)| {
                let parts = (far.parts.iter()).map(|(part, patch)| (&**part, patch, wears(part)));
                Ok(Self {
                    faces: Faces::wood(&far_name(k), FAR_SHARE_MIN, parts)?,
                    gap_m: far.gap_m.0,
                })
            })
            .collect()
    }
}

/// One part of the near wood and the chunks that hold it.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Limb {
    faces: Faces,
    held: Held,
}

#[derive(Debug, Clone, PartialEq)]
enum Held {
    /// It is dealt out to the chunks of its solid ([`Cut`]).
    Cut,
    Hung(usize),
}

impl Wood {
    /// The near shape of a whole tree.
    pub(super) fn near(&self) -> Faces {
        let mut faces = Faces::default();
        for limb in &self.near {
            faces.append(&limb.faces);
        }
        faces
    }

    /// The near wood of those chunks of `kind` that `tags`, per law chunk, gives a hole tag, drawn
    /// together: about the origin `fallen` of a fallen piece, or, for `None`, where they stand, on the
    /// roots the ground holds.
    pub(super) fn part(
        &self,
        kind: &ConstructionKind,
        tags: &[Option<f32>],
        fallen: Option<Vec3>,
    ) -> Faces {
        let cut = &self.cut;
        let offset = fallen.unwrap_or(Vec3::ZERO);
        let chunks = tags.len();
        let mut tags = tags.to_vec();
        // Past the ground's numbers, the open air's: nothing draws it.
        tags.resize(cut.skins.len() + 1, None);
        if fallen.is_none() {
            for wall in &cut.walls {
                let [ground, over] = wall.chunks;
                if ground >= chunks && tags[over].is_some() {
                    tags[ground] = Some(0.0);
                }
            }
        }
        let mut faces = Faces::default();
        for (skin, tag) in cut.skins.iter().zip(&tags) {
            if let &Some(tag) = tag {
                faces.placed(skin, (offset, tag));
            }
        }
        for limb in &self.near {
            if let Held::Hung(owner) = limb.held
                && tags[owner].is_some()
            {
                faces.placed(&limb.faces, (offset, 0.0));
            }
        }
        let looks: Vec<ElementLook> = (0..kind.layout.element_blocks.len())
            .map(|e| ElementLook::of(kind, e))
            .collect();
        for wall in &cut.walls {
            let (side, tag) = match wall.chunks.map(|c| tags[c]) {
                [Some(tag), None] => (0, tag),
                [None, Some(tag)] => (1, tag),
                _ => continue, // Neither is drawn here, or both are and hide it.
            };
            // The elements of one limb share one look, so the ground under it may wear any of theirs.
            let [one, other] = wall.chunks;
            let element = match one.min(other).checked_sub(chunks) {
                None => usize::from(kind.layout.element_of[one.min(other)]),
                Some(component) => (kind.asset.elements.iter())
                    .position(|element| usize::from(element.component) == component)
                    .expect("a component under which the ground keeps roots has an element"),
            };
            draw(wall, &mut faces, &looks[element], side, (offset, tag));
        }
        faces
    }
}

impl Limb {
    /// The part `part`, which draws `faces`, held as the dressing states. Refuses, by its name, what
    /// [`holder`] refuses.
    pub(super) fn resolve(
        part: &str,
        faces: Faces,
        held: HeldBy,
        layout: &Layout,
    ) -> Result<Self, String> {
        let held = match held {
            HeldBy::Cut => Held::Cut,
            HeldBy::Hung(at) => {
                let name = format!("near wood of {part:?}");
                Held::Hung(holder(&name, at.into(), layout)?)
            }
        };
        Ok(Self { faces, held })
    }
}

/// A near part that breaks with the component of its name, and what its cut reads of that one.
pub(super) struct Sheath<'a> {
    part: &'a str,
    patch: &'a Patch,
    component: usize,
    /// The component's elements, foot first: its lengths.
    elements: Vec<usize>,
    /// The one line their fibres follow, unit.
    grain: Vec3,
    /// How its wood tears between two of them.
    tear: Field,
    /// Whether the ground holds its foot by roots, which break under it.
    roots: bool,
}

impl<'a> Sheath<'a> {
    /// Those among the parts `near`. Refuses, by the part's name, one with shades, which its pieces would not keep,
    /// one that names no component, or one whose elements do not lie along one grain, and what
    /// [`Field::of_limb`] refuses.
    pub(super) fn all(
        near: &[(&'a str, &'a Patch, HeldBy)],
        asset: &ConstructionAsset,
        layout: &Layout,
    ) -> Result<Vec<Self>, String> {
        (near.iter())
            .filter(|(.., held)| *held == HeldBy::Cut)
            .map(|&(part, patch, _)| {
                Self::of(part, patch, asset, layout)
                    .map_err(|error| format!("near wood of {part:?}: held: {error}"))
            })
            .collect()
    }

    fn of(
        part: &'a str,
        patch: &'a Patch,
        asset: &ConstructionAsset,
        layout: &Layout,
    ) -> Result<Self, String> {
        if !(patch.shades.is_empty() && patch.skies.is_empty()) {
            return Err("it has shades: hang it, or leave `_SHADE` and `_SKY` out".into());
        }
        let component = (asset.components.iter())
            .position(|name| name == part)
            .ok_or("no component of the construction has its name")?;
        let elements: Vec<usize> = (0..asset.elements.len())
            .filter(|&e| usize::from(asset.elements[e].component) == component)
            .collect();
        let foot = &asset.elements[*elements.first().ok_or("its component has no element")?];
        let SurfaceFrame::Grain(grain) = foot.surface_frame else {
            return Err("its component has no grain to be cut along".into());
        };
        if (elements.iter()).any(|&e| asset.elements[e].surface_frame != foot.surface_frame) {
            return Err("its component lies along more grains than one".into());
        }
        let grain = Vec3::from_array(grain).normalize();
        let chunks = layout.chunks_of(elements[0]);
        let hold = (asset.anchors.iter()).find(|anchor| chunks.contains(&(anchor.chunk as usize)));
        let roots = match hold {
            Some(anchor) => {
                let hold = &asset.attachments[usize::from(anchor.attachment)];
                Attachments::shipped_static().roots(hold)?
            }
            None => false,
        };
        Ok(Self {
            part,
            patch,
            component,
            elements,
            grain,
            tear: Field::of_limb(&asset.materials[usize::from(foot.material)], grain)?,
            roots,
        })
    }
}

/// The number of the open air among a kind's [`Pieces`].
fn air(asset: &ConstructionAsset, layout: &Layout) -> usize {
    layout.blocks.len() + asset.components.len()
}

/// The hash of what a kind's `sheaths` are cut from: the text of its `construction`, each part as it is
/// drawn, and how its wood tears. How the bake cut the solids ([`ElementCut`]) comes in by that text, all the
/// game has of it: the chunks' hulls are the cells the drawn wood is dealt out to, so another cut is another
/// text.
fn sources(construction: &str, sheaths: &[Sheath]) -> String {
    let mut bytes = construction.as_bytes().to_vec();
    for sheath in sheaths {
        let Sheath { tear, roots, .. } = sheath;
        bytes.extend(format!("{} {tear:?} {roots}", sheath.part).as_bytes());
        for (at, normal, uv) in &sheath.patch.corners {
            let numbers = at.iter().chain(normal).chain(uv);
            bytes.extend(numbers.flat_map(|number| number.to_le_bytes()));
        }
        let corners = sheath.patch.triangles.iter().flatten();
        bytes.extend(corners.flat_map(|v| v.to_le_bytes()));
    }
    sha256(&bytes)
}

/// The pieces the bake ships of a kind's `sheaths`, `cuts` being how it cut each of the elements; `None`
/// where every part of the kind goes whole. Refuses what [`cut::pieces`] refuses.
pub(super) fn dealt(
    sheaths: &[Sheath],
    cuts: &[ElementCut],
    construction: &str,
    asset: &ConstructionAsset,
    layout: &Layout,
) -> Result<Option<Pieces>, String> {
    if sheaths.is_empty() {
        return Ok(None);
    }
    let sources = sources(construction, sheaths);
    cut::pieces(sheaths, cuts, sources, (asset, layout)).map(Some)
}

/// The near wood of a kind's solid limbs dealt out to its chunks (module doc).
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Cut {
    /// Per law chunk, its bark, tagged to read no hole; then per component, that of the roots the ground
    /// holds of it.
    skins: Vec<Faces>,
    walls: Vec<Wall>,
}

impl Cut {
    /// The `pieces` of a view file, their bark in what it is to `wear`. Refuses those of another
    /// `construction` or other `sheaths` than the kind's, a file without any that it needs, and a number
    /// past the kind's.
    pub(super) fn resolve(
        pieces: Option<Pieces>,
        sheaths: &[Sheath],
        (construction, wear): (&str, Wear),
        asset: &ConstructionAsset,
        layout: &Layout,
    ) -> Result<Self, String> {
        if sheaths.is_empty() {
            return Self::whole(pieces, asset, layout);
        }
        let mut cut = Self::whole(None, asset, layout)?;
        let pieces = match pieces {
            None => return Err("cut: it holds no cut of the near parts that break".into()),
            Some(pieces) if pieces.sources == sources(construction, sheaths) => pieces,
            Some(_) => return Err("cut: its sources have changed since it was cut".into()),
        };
        for (&chunk, bark) in &pieces.bark {
            let skin = (cut.skins.get_mut(chunk))
                .ok_or_else(|| format!("cut: bark: the kind has no chunk {chunk}"))?;
            skin.worn(bark, wear);
        }
        let numbers = pieces.walls.iter().flat_map(|wall| wall.chunks);
        if let Some(chunk) = numbers.max().filter(|&chunk| chunk > air(asset, layout)) {
            return Err(format!("cut: walls: the kind has no chunk {chunk}"));
        }
        cut.walls = pieces.walls;
        Ok(cut)
    }

    /// That of a kind whose every part goes whole. Refuses `pieces`.
    pub(super) fn whole(
        pieces: Option<Pieces>,
        asset: &ConstructionAsset,
        layout: &Layout,
    ) -> Result<Self, String> {
        if pieces.is_some() {
            return Err("cut: the dressing has no part break with its solid".into());
        }
        Ok(Self {
            skins: vec![Faces::default(); air(asset, layout)],
            walls: Vec::new(),
        })
    }

    /// Every corner chunk `c` draws, construction frame.
    pub(super) fn drawn(&self, c: usize) -> impl Iterator<Item = Vec3> + '_ {
        let skin = &self.skins[c].positions;
        let walls = (self.walls.iter()).filter(move |wall| wall.chunks.contains(&c));
        (skin.iter().map(|&at| Vec3::from_array(at)))
            .chain(walls.flat_map(|wall| wall.outline.iter().map(|&(at, _)| at)))
    }

    /// Whether a wall lies between chunks `a` and `b`, which hide it from each other where both are drawn.
    pub(super) fn walled(&self, a: usize, b: usize) -> bool {
        (self.walls.iter()).any(|wall| wall.chunks == [a, b] || wall.chunks == [b, a])
    }

    /// Where the walls between chunks `a` and `b` meet the bark: each edge, and the outward normal of
    /// the bark along it.
    pub(super) fn rims(
        &self,
        a: usize,
        b: usize,
    ) -> impl Iterator<Item = ((Vec3, Vec3), Vec3)> + '_ {
        (self.walls.iter())
            .filter(move |wall| wall.chunks == [a, b] || wall.chunks == [b, a])
            .flat_map(|wall| {
                let next = wall.outline.iter().cycle().skip(1);
                wall.outline.iter().zip(next)
            })
            .filter_map(|(&(p, bark), &(q, _))| Some(((p, q), bark?)))
            .filter(|((p, q), _)| p.distance(*q) >= CRACK_EDGE_MIN_M)
    }
}

/// Add `wall` as the `side`-th of its chunks, of its element's `look`, shows it, drawn `offset` back and
/// tagged `tag`.
fn draw(
    wall: &Wall,
    faces: &mut Faces,
    look: &ElementLook,
    side: usize,
    (offset, tag): (Vec3, f32),
) {
    let (n, triangles) = if side == 0 {
        (wall.normal, wall.triangles.clone())
    } else {
        let turned = wall.triangles.iter().map(|&[a, b, c]| [a, c, b]);
        (-wall.normal, turned.collect())
    };
    let vertices: Vec<(Vec3, Vec3)> = wall.outline.iter().map(|&(p, _)| (p, n)).collect();
    faces.polygon(n, &vertices, &triangles, look, offset, (tag, Skin::BARE));
}

#[cfg(test)]
pub(super) mod tests;
