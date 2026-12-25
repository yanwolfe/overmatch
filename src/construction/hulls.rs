//! Each element's and each chunk's collision hulls, built once when their kind is admitted, and
//! each footed chunk's part's when its site is (the game's environment destruction): a standing
//! element and a standing or departing chunk clone them. A spawn builds only its own site's footed
//! parts, and a collapse none.

use avian3d::dynamics::rigid_body::mass_properties::bevy_heavy::{
    ComputeMassProperties3d, MassProperties3d,
};
use avian3d::prelude::*;
use bevy::prelude::*;

use super::fracture::sections::Sections;
use super::fracture::{Block, Material, Structure};
use super::schema::ConstructionAsset;

/// Per element of a kind: its standing solid in the construction frame, its authored hull. A clone
/// shares that hull. An instance whose rotation rounds its scale off one also holds its own scaled
/// copy ([`posed`]), which contacts read: its points moved, no hull computed.
#[derive(Debug, Clone)]
pub(crate) struct Elements(Vec<Collider>);

impl Elements {
    /// Refuses an element whose hull is no body the solver can weigh and turn; the caller names the
    /// asset file.
    pub(crate) fn new(asset: &ConstructionAsset) -> Result<Self, String> {
        (asset.elements.iter().enumerate())
            .map(|(e, element)| {
                let field = format!("elements[{e}].hull");
                super::breakage::solid_collider(asset, &field, &element.points(), element.material)
            })
            .collect::<Result<Vec<_>, _>>()
            .map(Self)
    }
}

impl std::ops::Deref for Elements {
    type Target = [Collider];

    fn deref(&self) -> &[Collider] {
        &self.0
    }
}

/// Always equal: a function of the asset's elements, which a kind compares beside it.
impl PartialEq for Elements {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// Per chunk of a kind, or per footed part of a site in slot order (`fracture::Footing::Footed`).
#[derive(Debug, Clone, Default)]
pub(crate) struct Hulls {
    /// Its contact hull about its centroid ([`super::breakage::contact_collider`]), what a freed
    /// chunk meets other bodies with.
    contact: Vec<Collider>,
    /// Its occupied hull about its centroid and that hull's mass properties at its material's
    /// density.
    occupied: Vec<(Collider, MassProperties3d)>,
    /// What a press on it alone is read against ([`sections`]).
    sections: Vec<Option<Sections>>,
}

/// The occupied hull of `block` about `centroid`, and its mass properties at `density`.
pub(crate) fn occupied(
    block: &Block,
    centroid: Vec3,
    density: f32,
) -> (Collider, MassProperties3d) {
    let points: Vec<Vec3> = (block.points.iter())
        .map(|point| *point - centroid)
        .collect();
    let centred = Collider::convex_hull(&points)
        .expect("a law block's corners bound a solid the collision library hulls about any origin");
    let props = centred.mass_properties(density);
    (centred, props)
}

/// A chunk whose section across a principal axis is a sliver, so no press on it can be read.
#[derive(Debug)]
pub(crate) struct Sliver;

/// The sections across `block`'s principal axes, `props` its occupied hull's; none where no press
/// breaks a chunk of `material` whole ([`Material::units`]).
pub(crate) fn sections(
    block: &Block,
    props: &MassProperties3d,
    material: &Material,
) -> Result<Option<Sections>, Sliver> {
    if material.units.is_none() {
        return Ok(None);
    }
    let frame = props.local_inertial_frame.as_dquat();
    Sections::of(block, frame).map(Some).ok_or(Sliver)
}

/// Two kinds' hulls are one when their occupied masses are: both are functions of the kind's
/// blocks and structure, which a kind compares beside them.
impl PartialEq for Hulls {
    fn eq(&self, other: &Self) -> bool {
        let masses = |hulls: &Self| -> Vec<MassProperties3d> {
            hulls.occupied.iter().map(|(_, props)| *props).collect()
        };
        masses(self) == masses(other)
    }
}

/// Resolution: the subdivision detail Avian's insertion hook scales a collider with.
const SCALE_DETAIL: u32 = 10;

/// `collider` at the scale Avian's insertion hook gives it on a body turned by `rotation`: the
/// world pose's rotation-only scale, quaternion-to-matrix rounding included.
pub(crate) fn posed(mut collider: Collider, rotation: Quat) -> Collider {
    let scale = GlobalTransform::from(Transform::from_rotation(rotation)).scale();
    collider.set_scale(scale, SCALE_DETAIL);
    // `set_scale` logs and keeps the old scale when it fails.
    assert_eq!(
        collider.scale(),
        scale,
        "a convex hull rescales by its rotation's rounding"
    );
    collider
}

impl Hulls {
    /// Refuses a joint on no face of its chunks, a contact hull that cannot be built or a chunk a
    /// press cannot be read on; the caller names the asset file.
    pub(crate) fn new(blocks: &[Block], structure: &Structure) -> Result<Self, String> {
        let incident = super::fracture::incident(blocks.len(), structure.joints.iter());
        let mut contact = Vec::with_capacity(blocks.len());
        let mut occupied = Vec::with_capacity(blocks.len());
        let mut sections = Vec::with_capacity(blocks.len());
        for (c, (block, chunk)) in blocks.iter().zip(structure.chunks.iter()).enumerate() {
            let joints = incident[c].iter().map(|&j| (j, &structure.joints[j]));
            let faces = super::breakage::joint_faces(block, joints).map_err(|j| {
                format!(
                    "joint {j} lies on no face of chunk {c}, so freed the chunk would meet its \
                     neighbour there with no contact gap: each joint between chunks must lie on a \
                     face of both"
                )
            })?;
            let hull = super::breakage::contact_collider(block, &faces, chunk.centroid)
                .ok_or_else(|| {
                    format!(
                        "chunk {c} leaves no solid once its joint faces stand {} m back for \
                         contact: it must be thicker across its joints",
                        super::breakage::LOOSE_GAP_M
                    )
                })?;
            contact.push(hull);
            let hull = self::occupied(block, chunk.centroid, chunk.material.density);
            let across = self::sections(block, &hull.1, &chunk.material).map_err(|Sliver| {
                format!(
                    "chunk {c} is a sliver across its middle, so no press on it can be read: it \
                     must be a solid of some thickness along every axis"
                )
            })?;
            occupied.push(hull);
            sections.push(across);
        }
        Ok(Self {
            contact,
            occupied,
            sections,
        })
    }

    /// The next footed part's, in slot order: its contact hull, its occupied hull with its mass
    /// properties, and its [`sections`].
    pub(crate) fn push(
        &mut self,
        contact: Collider,
        occupied: (Collider, MassProperties3d),
        sections: Option<Sections>,
    ) {
        self.contact.push(contact);
        self.occupied.push(occupied);
        self.sections.push(sections);
    }

    pub(crate) fn contact(&self, chunk: usize) -> &Collider {
        &self.contact[chunk]
    }

    /// Chunk `chunk`'s occupied hull and its mass properties, in the centroid frame.
    pub(crate) fn occupied(&self, chunk: usize) -> &(Collider, MassProperties3d) {
        &self.occupied[chunk]
    }

    /// Chunk `chunk`'s [`sections`].
    pub(crate) fn sections(&self, chunk: usize) -> Option<&Sections> {
        self.sections[chunk].as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::construction::fracture::{Bond, Chunk, Joint, Material, Side};

    /// Fixture: a row of unit-section brick slabs along x, `widths` m thick, each joined to the
    /// next on their shared face; `off_face` moves the joint after slab `a` to `at`.
    fn slab_row(widths: &[f32], off_face: Option<(usize, Vec3)>) -> (Vec<Block>, Structure) {
        let material =
            Material::shipped("Brick", crate::construction::schema::SurfaceFrame::Upright);
        let (mut blocks, mut chunks, mut joints, mut x) = (Vec::new(), Vec::new(), Vec::new(), 0.0);
        for (c, &width) in widths.iter().enumerate() {
            let points = [x, x + width]
                .into_iter()
                .flat_map(|x| {
                    [-0.5, 0.5]
                        .into_iter()
                        .flat_map(move |y| [-0.5, 0.5].map(move |z| Vec3::new(x, y, z)))
                })
                .collect::<Vec<_>>();
            blocks.push(Block::hull(points).unwrap());
            chunks.push(Chunk {
                volume: width,
                mass: width * material.density,
                centroid: Vec3::new(x + width / 2.0, 0.0, 0.0),
                material,
            });
            x += width;
            if c > 0 {
                let centroid = match off_face {
                    Some((a, at)) if a + 1 == c => at,
                    _ => Vec3::new(x - width, 0.0, 0.0),
                };
                joints.push(Joint {
                    a: c - 1,
                    b: Side::Chunk(c),
                    area: 1.0,
                    centroid,
                    normal: Vec3::X,
                    bond: Bond::Bonded(material.seam),
                });
            }
        }
        (blocks, Structure::fixture(chunks, joints))
    }

    /// The game's environment destruction: the load gate refuses a joint between chunks that lies
    /// on no face of one of them, naming the joint and the chunk, since its contact hull could not
    /// stand back there; and a chunk thinner than its two setbacks, naming the chunk and what must
    /// change.
    /// Mutants: silently skip the unmatched joint, or build no contact hull for the sliver.
    #[test]
    fn the_load_gate_refuses_a_joint_off_its_faces_and_a_chunk_its_setbacks_consume() {
        let (blocks, structure) = slab_row(&[0.5, 0.5], None);
        Hulls::new(&blocks, &structure).expect("joints on shared faces are admitted");
        // Fixture: the joint's centroid inside slab 0, on no face of either slab.
        let (blocks, structure) = slab_row(&[0.5, 0.5], Some((0, Vec3::new(0.25, 0.0, 0.0))));
        let refusal = Hulls::new(&blocks, &structure).unwrap_err();
        assert!(
            refusal.contains("joint 0")
                && refusal.contains("chunk 0")
                && refusal.contains("must lie on a face"),
            "{refusal}"
        );
        // Fixture: a sliver between jointed slabs, thinner than its two face setbacks.
        let sliver = 1.5 * super::super::breakage::LOOSE_GAP_M;
        assert!(sliver < 2.0 * super::super::breakage::LOOSE_GAP_M);
        let (blocks, structure) = slab_row(&[0.5, sliver, 0.5], None);
        let refusal = Hulls::new(&blocks, &structure).unwrap_err();
        assert!(
            refusal.contains("chunk 1") && refusal.contains("thicker"),
            "{refusal}"
        );
    }
}
