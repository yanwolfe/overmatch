//! A tank's sharp edges, listed by triangle, and the plate of each (`<tank>.edges.bin`,
//! `scripts/tank/edges.py`), as the shader reads them (`assets/shaders/tank_edges.wesl`): the file's plates,
//! rows, entries and edges in one buffer of the kind, and for each primitive an [`Edges`] in its row of the
//! rest table.

use std::collections::HashMap;
use std::path::Path;

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::ShaderType;
use bevy::render::storage::ShaderBuffer;

use crate::geometry_lod::certificate::Certificate;
use crate::geometry_lod::chain_key;

/// Where one primitive's part of the table lies (`Edges` in the shader).
#[derive(ShaderType, Reflect, Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Edges {
    corner: Vec3,
    step: f32,
    row: u32,
    entry: u32,
    edge: u32,
    /// How often a hand or a boot is on the part, `0..=1`.
    handled: f32,
}

impl Edges {
    /// The same edges on a part handled so often.
    pub(super) fn handled(self, handled: f32) -> Self {
        Self { handled, ..self }
    }
}

/// A read file.
pub(crate) struct EdgeFile {
    /// By primitive, meshes in the view file's order, and how many triangles each has.
    records: Vec<(Edges, u32)>,
    table: Vec<[u32; 4]>,
}

/// Bytes of a section's lane, which every section is filled up to.
const LANE: usize = 16;
/// Lanes of the counts, and of a record.
const COUNTS: usize = 2;
const RECORD: usize = 2;

impl EdgeFile {
    /// The file at `path`, whose bytes the certificate has named. Panics on one that is not laid out as
    /// the build writes it.
    pub(super) fn read(path: &Path) -> Self {
        (std::fs::read(path).map_err(|error| error.to_string()))
            .and_then(|bytes| Self::parse(&bytes))
            .unwrap_or_else(|error| panic!("{}: {error}", path.display()))
    }

    pub(super) fn parse(bytes: &[u8]) -> Result<Self, String> {
        let (lanes, []) = bytes.as_chunks::<LANE>() else {
            return Err(format!("{} bytes are no whole lanes", bytes.len()));
        };
        let lanes: Vec<[u32; 4]> = (lanes.iter())
            .map(|lane| {
                let word = |at: usize| [lane[at], lane[at + 1], lane[at + 2], lane[at + 3]];
                [0, 4, 8, 12].map(|at| u32::from_le_bytes(word(at)))
            })
            .collect();
        let Some((counts, _)) = lanes.split_first_chunk::<COUNTS>() else {
            return Err("it is shorter than its counts".to_owned());
        };
        let [[records, plates, rows, entries], [edges, ..]] = *counts;
        // Where each section begins in the table, in lanes: the plates first, so that a plate's
        // number is its lane.
        let rows_at = plates;
        let entries_at = rows_at + rows.div_ceil(2);
        let edges_at = entries_at + entries.div_ceil(8);
        let table_at = COUNTS + RECORD * records as usize;
        let holds = table_at + (edges_at + edges) as usize;
        if lanes.len() != holds {
            return Err(format!(
                "it has {} lanes and its counts say {holds}",
                lanes.len()
            ));
        }
        let record = |lanes: &[[u32; 4]]| {
            let [x, y, z, step] = lanes[0].map(f32::from_bits);
            let [row, triangles, edge, _] = lanes[1];
            let edges = Edges {
                corner: Vec3::new(x, y, z),
                step,
                row: 2 * rows_at + row,
                entry: 8 * entries_at,
                edge: edges_at + edge,
                handled: 0.0,
            };
            (edges, triangles)
        };
        Ok(Self {
            records: (lanes[COUNTS..table_at].chunks(RECORD))
                .map(record)
                .collect(),
            table: lanes[table_at..].to_vec(),
        })
    }

    /// The edges of primitive `nth` of the view file, which has `triangles`.
    fn of(&self, nth: usize, triangles: usize) -> Edges {
        let &(edges, listed) = (self.records.get(nth))
            .expect("the certificate names both files, made from one source");
        assert_eq!(
            listed as usize, triangles,
            "primitive {nth} of a view file and the edges made from it"
        );
        edges
    }

    /// What every surface of the kind binds.
    pub(super) fn buffer(self) -> ShaderBuffer {
        ShaderBuffer::new(self.table, RenderAssetUsages::RENDER_WORLD)
    }
}

/// The edges of every shape of a view file's parts.
pub(super) struct Listed<'a> {
    file: &'a EdgeFile,
    certificate: &'a Certificate,
    /// Each mesh's first primitive among all of the file, and its first one's triangles.
    meshes: HashMap<&'a str, (usize, usize)>,
}

/// The triangles of a primitive.
fn triangles(primitive: &gltf::Primitive) -> usize {
    (primitive.indices()).map_or(0, |indices| indices.count() / 3)
}

impl<'a> Listed<'a> {
    pub(super) fn of(
        document: &'a gltf::Document,
        file: &'a EdgeFile,
        certificate: &'a Certificate,
    ) -> Self {
        let mut first = 0;
        let mut meshes = HashMap::new();
        for mesh in document.meshes() {
            let mut primitives = mesh.primitives();
            let count = primitives.len();
            let own = primitives
                .next()
                .map_or(0, |primitive| triangles(&primitive));
            meshes.insert(mesh.name().unwrap_or_default(), (first, own));
            first += count;
        }
        Self {
            file,
            certificate,
            meshes,
        }
    }

    /// Those of `primitive` of `mesh`, then those of its far shapes, nearest first, and how far each shape
    /// lies off the near one at most, m.
    pub(super) fn shapes(
        &self,
        mesh: &gltf::Mesh,
        primitive: &gltf::Primitive,
    ) -> Vec<(Edges, f32)> {
        let name = mesh.name().unwrap_or_default();
        let (first, _) = self.meshes[name];
        let near = (self.file).of(first + primitive.index(), triangles(primitive));
        let chain = (self.certificate.chains).get(&chain_key(name, primitive.index()));
        let far = (chain.into_iter().flat_map(|chain| &chain.rungs)).map(|rung| {
            let &(first, triangles) = (self.meshes.get(rung.mesh.as_str())).unwrap_or_else(|| {
                panic!(
                    "the certificate names the far shape `{}` of `{name}` and the view file holds \
                         none: rebuild the tank",
                    rung.mesh
                )
            });
            (self.file.of(first, triangles), rung.deviation_mm / 1000.0)
        });
        std::iter::once((near, 0.0)).chain(far).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// THE SHADER FINDS A TRIANGLE'S OWN EDGES AND ITS PLATE: row to entry to edge, and row to plate, as
    /// `to_edge` and `plate_of` in `tank_edges.wesl` walk them. The build checks the file and not where this
    /// module says its sections begin. Fixture: two primitives, one edge and one plate each. Mutant: a
    /// section's start off by a lane, or counted in another section's size.
    #[test]
    fn a_row_leads_to_its_own_edge_and_plate() {
        let lanes: [[u32; 4]; 14] = [
            [2, 2, 3, 9],
            [2, 0, 0, 0],
            // Two triangles of the first primitive, one of the second.
            [0, 0, 0, 1f32.to_bits()],
            [0, 2, 0, 1],
            [0, 0, 0, 1f32.to_bits()],
            [2, 1, 1, 1],
            [33; 4],
            [44; 4],
            // Rows: the first entry and how many, and the plate.
            [1 << 24, 0, 0, 0],
            [8 | 1 << 24, 1, 0, 0],
            // Entries: each names the first edge of its mesh.
            [0; 4],
            [0; 4],
            [11; 4],
            [22; 4],
        ];
        let words = lanes.as_flattened().iter();
        let bytes: Vec<u8> = words.flat_map(|word| word.to_le_bytes()).collect();
        let file = EdgeFile::parse(&bytes).expect("it is laid out as the build writes it");
        let edge_and_plate = |nth: usize, triangle: u32| {
            let edges = file.of(nth, [2, 1][nth]);
            let row = (edges.row + triangle) as usize;
            let [list, plate] = [0, 1].map(|word| file.table[row / 2][2 * (row % 2) + word]);
            let entry = edges.entry + (list & 0x00ff_ffff);
            let two = file.table[entry as usize / 8][entry as usize / 2 % 4];
            let edge = edges.edge + (two >> (16 * (entry % 2)) & 0xffff);
            [edge, plate].map(|lane| file.table[lane as usize])
        };
        let led = [edge_and_plate(0, 0), edge_and_plate(1, 0)];
        assert_eq!(led, [[[11; 4], [33; 4]], [[22; 4], [44; 4]]]);
    }
}
