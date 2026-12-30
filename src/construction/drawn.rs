//! `assets/constructions/<id>/<id>.view.glb`: the shapes a construction is drawn in where it is not
//! drawn as its hulls. View only: the server opens none. The one definition of the format: the bake
//! writes it ([`write`]) and the game reads it ([`read`]), both through these types. What a prop's
//! script draws, or a tree's, comes to the bake in the same format
//! (`tools/constructions/<id>.drawn.glb`), less what the bake adds.
//!
//! # The file
//!
//! A binary glTF of one scene in the construction frame, metres, every node at the origin, every column
//! finite f32 and every index u32. Its root nodes:
//!
//! - `near` and `far`, the two shapes: a child for each part, under the key the dressing hangs and
//!   clothes it by, with `TEXCOORD_0` in metres of the picture it wears, u to the right and v down. `far`
//!   states in its extras how far it strays from `near` (`gap_m`); a tree's bake measures that and adds it.
//! - `twigs`, the kites over both: a child for each limb, four corners a kite, `TEXCOORD_0` in the twig
//!   picture and `_BASE` the point it grows from, which the bake moves into the solid that carries it.
//! - `cut`, which the bake adds: the near parts that break with their solid, dealt out to its chunks
//!   ([`Pieces`]), and in its extras the hash of what they were cut from (`sources`). `bark` has the
//!   number of its chunk at each corner (`_CHUNK`). `walls` has at each corner the wall's own number and
//!   those of the two chunks it parts (`_WALL`), and the normal of the bark its edge to the next corner
//!   runs along, zero inside the wood (`_BARK`).
//!
//! Room for more: a further far shape joins as one more root node with a `gap_m` of its own, a part under
//! one key in every far shape that draws it, which the dressing clothes once; and a prop's own picture sheet
//! states how many metres it spans, as a bark does, so that `TEXCOORD_0` over it is in metres too.

use std::collections::BTreeMap;

use bevy::math::{Mat4, Vec2, Vec3, Vec4};
use gltf::accessor::{DataType, Item, Iter};
use gltf::json::accessor::{ComponentType, GenericComponentType, Type};
use gltf::json::extras::{Extras, RawValue};
use gltf::json::validation::Checked::{self, Valid};
use gltf::json::validation::USize64;
use gltf::json::{self, Index};
use gltf::mesh::{Mode, Semantic};
use serde::{Deserialize, Serialize};

use crate::geometry_lod::certificate;

/// The shapes a construction is drawn in (module doc).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Drawn {
    pub near: BTreeMap<String, Patch>,
    pub far: BTreeMap<String, Patch>,
    /// How far the far shape strays from the near one, m; `None` in a tree's authored file, whose bake
    /// measures it.
    pub gap_m: Option<f32>,
    pub kites: Vec<Kite>,
}

/// The drawn faces of one part.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Patch {
    /// Each a place, its unit normal and its place in the picture it wears, m. Where two parts meet both have
    /// one normal, so that light runs on across the join. A limb's round closes without a seam where it spans
    /// whole repeats of the bark's picture.
    pub corners: Vec<([f32; 3], [f32; 3], [f32; 2])>,
    /// Each three of the corners, counter-clockwise seen from outside.
    pub triangles: Vec<[u32; 3]>,
}

/// One kite of twigs: four corners in order, and each one's place in the twig picture.
#[derive(Debug, Clone, PartialEq)]
pub struct Kite {
    /// The limb it grows from.
    pub limb: String,
    /// The point it grows from.
    pub base: [f32; 3],
    pub corners: [[f32; 3]; 4],
    pub uv: [[f32; 2]; 4],
}

/// What holds a part of the near shape, as the dressing states it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum HeldBy {
    /// It is the skin of the component of its name, and breaks with that one's chunks.
    Cut,
    /// It goes whole, with the chunk that holds this point.
    Hung([f32; 3]),
}

/// How the bake cut an element into its chunks, for its drawn wood to be cut the same way.
#[derive(Debug, Clone, PartialEq)]
pub struct ElementCut {
    /// How many times as long along the grain as across it a chunk was cut.
    pub stretch: f32,
    /// The point each chunk was cut about, in the chunks' order.
    pub sites: Vec<[f32; 3]>,
}

/// The near parts that break with their solid, dealt out to its chunks. A number names, in this order, a
/// law chunk, the ground under a component, which keeps the ends of its roots, or the open air.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Pieces {
    /// The hash of what they were cut from.
    pub(crate) sources: String,
    /// By the number that holds it, the bark it draws.
    pub(crate) bark: BTreeMap<usize, Surface>,
    pub(crate) walls: Vec<Wall>,
}

/// Drawn faces with the frame of their picture.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Surface {
    pub(crate) corners: Vec<Corner>,
    pub(crate) triangles: Vec<[u32; 3]>,
}

/// A corner of drawn wood.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Corner {
    pub(crate) at: Vec3,
    pub(crate) normal: Vec3,
    /// Which way the picture runs to its right, and in `w` which way it runs up.
    pub(crate) tangent: Vec4,
    pub(crate) uv: Vec2,
}

/// The bare wood between two chunks, seen where one is drawn without the other, or between one and the
/// open air, over an end its bark leaves open.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Wall {
    /// The ground's number comes first and the air's last.
    pub(crate) chunks: [usize; 2],
    /// Unit, from the first to the second.
    pub(crate) normal: Vec3,
    /// Counter-clockwise about `normal`.
    pub(crate) outline: Outline,
    pub(crate) triangles: Vec<[usize; 3]>,
}

/// A loop's corners in order, each with the outward normal of the bark its edge to the next one runs
/// along, `None` inside the wood.
pub(crate) type Outline = Vec<(Vec3, Option<Vec3>)>;

/// What `far` states of itself.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FarExtras {
    gap_m: f32,
}

/// What `cut` states of itself.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CutExtras {
    sources: String,
}

/// The sha256 of `bytes`, as the files that name others by it state it.
pub fn sha256(bytes: &[u8]) -> String {
    certificate::sha256(bytes).expect("bytes in memory are read to their end")
}

// ---- Reading ----

/// The shapes a file holds, and its cut pieces where it has them. Refuses what is no such file (module
/// doc), naming the node and what to give it.
pub(crate) fn read(bytes: &[u8]) -> Result<(Drawn, Option<Pieces>), String> {
    let gltf::Gltf { document, blob } =
        gltf::Gltf::from_slice(bytes).map_err(|error| format!("it is no binary glTF: {error}"))?;
    let blob = blob.ok_or("it is no binary glTF: it has no binary chunk")?;
    let mut roots = BTreeMap::new();
    for node in document.scenes().flat_map(|scene| scene.nodes()) {
        named(&mut roots, &node, node.clone())?;
    }
    let near = shape(&mut roots, "near", &blob)?;
    let far = roots.get("far");
    let gap_m = match far.and_then(|far| far.extras().as_ref()) {
        Some(extras) => Some(stated::<FarExtras>("far", extras)?.gap_m),
        None => None,
    };
    let far = shape(&mut roots, "far", &blob)?;
    let mut kites = Vec::new();
    if let Some(twigs) = roots.remove("twigs") {
        for (limb, node) in children(&twigs)? {
            kites.extend(
                kites_of(&limb, &node, &blob)
                    .map_err(|error| format!("twigs of {limb:?}: {error}"))?,
            );
        }
    }
    let pieces = match roots.remove("cut") {
        Some(node) => Some(pieces_of(&node, &blob)?),
        None => None,
    };
    if let Some(name) = roots.keys().next() {
        return Err(format!(
            "{name:?}: name each root node `near`, `far`, `twigs` or `cut`"
        ));
    }
    let drawn = Drawn {
        near,
        far,
        gap_m,
        kites,
    };
    Ok((drawn, pieces))
}

impl Drawn {
    /// The shapes of a file no bake has cut yet. Refuses what [`read`] refuses, and a cut.
    pub fn read(bytes: &[u8]) -> Result<Self, String> {
        match read(bytes)? {
            (drawn, None) => Ok(drawn),
            (_, Some(_)) => Err("cut: leave it out; the bake cuts the near parts".into()),
        }
    }

    /// What it costs to draw near and far, in triangles, and the gap between the two. A kite is two
    /// triangles.
    pub fn cost(&self) -> String {
        let wood = |shape: &BTreeMap<String, Patch>| -> usize {
            shape.values().map(|patch| patch.triangles.len()).sum()
        };
        let (near, far, twigs) = (wood(&self.near), wood(&self.far), 2 * self.kites.len());
        let most = (self.near.iter())
            .max_by_key(|(_, patch)| patch.triangles.len())
            .map_or_else(String::new, |(name, patch)| {
                format!(", {} on {name}", patch.triangles.len())
            });
        let gap =
            (self.gap_m).map_or_else(|| "no gap yet".into(), |gap| format!("a gap of {gap} m"));
        format!(
            "drawn near in {} triangles ({twigs} of twigs, {near} of wood{most}), far in {} ({far} of \
             wood), {gap}",
            twigs + near,
            twigs + far,
        )
    }
}

/// Enter `node`'s `value` under its name. Refuses a node with none, one whose name is taken, and one that
/// moves its corners.
fn named<T>(into: &mut BTreeMap<String, T>, node: &gltf::Node, value: T) -> Result<(), String> {
    let name = (node.name()).ok_or_else(|| format!("node {} has no name", node.index()))?;
    if node.transform().matrix() != Mat4::IDENTITY.to_cols_array_2d() {
        return Err(format!(
            "{name:?} is moved, turned or scaled: apply that to its corners"
        ));
    }
    match into.insert(name.to_owned(), value) {
        Some(_) => Err(format!("{name:?} is the name of two nodes; make them one")),
        None => Ok(()),
    }
}

/// The children of `group` by their names.
fn children<'a>(group: &gltf::Node<'a>) -> Result<BTreeMap<String, gltf::Node<'a>>, String> {
    let mut found = BTreeMap::new();
    for node in group.children() {
        named(&mut found, &node, node.clone())?;
    }
    Ok(found)
}

/// What the node `name` states in its `extras`.
fn stated<T: serde::de::DeserializeOwned>(name: &str, extras: &RawValue) -> Result<T, String> {
    serde_json::from_str(extras.get()).map_err(|error| format!("{name}: extras: {error}"))
}

/// The parts of the shape `name`, taken from `roots`; none where the file leaves it out.
fn shape(
    roots: &mut BTreeMap<String, gltf::Node>,
    name: &str,
    blob: &[u8],
) -> Result<BTreeMap<String, Patch>, String> {
    let Some(group) = roots.remove(name) else {
        return Ok(BTreeMap::new());
    };
    (children(&group)?.into_iter())
        .map(|(part, node)| {
            let patch = patch_of(&node, blob)
                .map_err(|error| format!("{name} wood of {part:?}: {error}"))?;
            Ok((part, patch))
        })
        .collect()
}

fn patch_of(node: &gltf::Node, blob: &[u8]) -> Result<Patch, String> {
    let mesh = Mesh::of(node, blob)?;
    let normals = mesh.column::<[f32; 3]>(Semantic::Normals)?;
    let uvs = mesh.column::<[f32; 2]>(Semantic::TexCoords(0))?;
    Ok(Patch {
        corners: (mesh.places.iter().zip(normals).zip(uvs))
            .map(|((&at, normal), uv)| (at, normal, uv))
            .collect(),
        triangles: mesh.triangles,
    })
}

fn kites_of(limb: &str, node: &gltf::Node, blob: &[u8]) -> Result<Vec<Kite>, String> {
    let mesh = Mesh::of(node, blob)?;
    let uvs = mesh.column::<[f32; 2]>(Semantic::TexCoords(0))?;
    let bases = mesh.column::<[f32; 3]>(Semantic::Extras("BASE".into()))?;
    let (corners, []) = mesh.places.as_chunks::<4>() else {
        return Err("give each kite four corners".into());
    };
    Ok((corners.iter().zip(uvs.as_chunks::<4>().0))
        .zip(bases.iter().step_by(4))
        .map(|((&corners, &uv), &base)| Kite {
            limb: limb.to_owned(),
            base,
            corners,
            uv,
        })
        .collect())
}

fn pieces_of(node: &gltf::Node, blob: &[u8]) -> Result<Pieces, String> {
    let extras = (node.extras().as_ref()).ok_or("cut: its extras state no `sources`")?;
    let CutExtras { sources } = stated("cut", extras)?;
    let mut pieces = Pieces {
        sources,
        ..Default::default()
    };
    for (name, node) in children(node)? {
        let read = match name.as_str() {
            "bark" => bark_of(&node, blob).map(|bark| pieces.bark = bark),
            "walls" => walls_of(&node, blob).map(|walls| pieces.walls = walls),
            _ => Err("name it `bark` or `walls`".into()),
        };
        read.map_err(|error| format!("cut: {name:?}: {error}"))?;
    }
    Ok(pieces)
}

fn bark_of(node: &gltf::Node, blob: &[u8]) -> Result<BTreeMap<usize, Surface>, String> {
    let mesh = Mesh::of(node, blob)?;
    let normals = mesh.column::<[f32; 3]>(Semantic::Normals)?;
    let tangents = mesh.column::<[f32; 4]>(Semantic::Tangents)?;
    let uvs = mesh.column::<[f32; 2]>(Semantic::TexCoords(0))?;
    let chunks = (mesh.column::<f32>(Semantic::Extras("CHUNK".into()))?)
        .into_iter()
        .map(number)
        .collect::<Result<Vec<_>, _>>()?;
    let mut bark = BTreeMap::<usize, Surface>::new();
    // Each corner's place among its chunk's.
    let mut own = Vec::with_capacity(chunks.len());
    for (v, &chunk) in chunks.iter().enumerate() {
        let corners = &mut bark.entry(chunk).or_default().corners;
        own.push(corners.len() as u32);
        corners.push(Corner {
            at: mesh.places[v].into(),
            normal: normals[v].into(),
            tangent: tangents[v].into(),
            uv: uvs[v].into(),
        });
    }
    for triangle in mesh.triangles {
        let [chunk, other, third] = triangle.map(|v| chunks[v as usize]);
        if chunk != other || chunk != third {
            return Err(format!("the triangle {triangle:?} lies in two chunks"));
        }
        let surface = (bark.get_mut(&chunk)).expect("each corner's chunk is entered");
        surface.triangles.push(triangle.map(|v| own[v as usize]));
    }
    Ok(bark)
}

fn walls_of(node: &gltf::Node, blob: &[u8]) -> Result<Vec<Wall>, String> {
    let mesh = Mesh::of(node, blob)?;
    let normals = mesh.column::<[f32; 3]>(Semantic::Normals)?;
    let bark = mesh.column::<[f32; 3]>(Semantic::Extras("BARK".into()))?;
    let numbers = mesh.column::<[f32; 3]>(Semantic::Extras("WALL".into()))?;
    let mut walls: Vec<Wall> = Vec::new();
    // Each corner's wall and its place in that one's outline.
    let mut own = Vec::with_capacity(numbers.len());
    for (v, [wall, one, other]) in numbers.into_iter().enumerate() {
        let (wall, one, other) = (number(wall)?, number(one)?, number(other)?);
        if wall == walls.len() {
            walls.push(Wall {
                chunks: [one, other],
                normal: normals[v].into(),
                outline: Vec::new(),
                triangles: Vec::new(),
            });
        }
        if walls.len().checked_sub(1) != Some(wall) {
            return Err(format!(
                "wall {wall}: number them in the order of their corners"
            ));
        }
        let outline = &mut walls[wall].outline;
        own.push((wall, outline.len()));
        let bark = Vec3::from(bark[v]);
        outline.push((mesh.places[v].into(), (bark != Vec3::ZERO).then_some(bark)));
    }
    for triangle in mesh.triangles {
        let corners = triangle.map(|v| own[v as usize]);
        let [(wall, _), (other, _), (third, _)] = corners;
        if wall != other || wall != third {
            return Err(format!("the triangle {triangle:?} lies in two walls"));
        }
        walls[wall].triangles.push(corners.map(|(_, k)| k));
    }
    Ok(walls)
}

/// The number of a chunk or a wall that a column states as `value`. Refuses one that is none, which a cast
/// would turn into another's.
fn number(value: f32) -> Result<usize, String> {
    if value >= 0.0 && value.fract() == 0.0 {
        Ok(value as usize)
    } else {
        Err(format!("{value} is the number of no chunk or wall"))
    }
}

/// What a column of f32 holds of one corner.
trait Entry: Item {
    fn finite(&self) -> bool;
}

impl Entry for f32 {
    fn finite(&self) -> bool {
        self.is_finite()
    }
}

impl<const N: usize> Entry for [f32; N]
where
    [f32; N]: Item,
{
    fn finite(&self) -> bool {
        self.iter().all(|x| x.is_finite())
    }
}

/// A node's mesh as it is read.
struct Mesh<'a> {
    primitive: gltf::Primitive<'a>,
    blob: &'a [u8],
    places: Vec<[f32; 3]>,
    triangles: Vec<[u32; 3]>,
}

impl<'a> Mesh<'a> {
    /// Refuses a node with others under it, which nothing reads, and one of no mesh, or of a mesh that is
    /// not the triangles of corners it has.
    fn of(node: &gltf::Node<'a>, blob: &'a [u8]) -> Result<Self, String> {
        if let Some(under) = node.children().next() {
            return Err(format!(
                "a node {:?} hangs under it: put its triangles in the part's own mesh",
                under.name().unwrap_or_default()
            ));
        }
        let mut primitives = node.mesh().into_iter().flat_map(|mesh| mesh.primitives());
        let (Some(primitive), None) = (primitives.next(), primitives.next()) else {
            return Err("give the node one mesh of one primitive".into());
        };
        let places = column(&primitive, &Semantic::Positions, blob)?;
        let indices = (primitive.indices())
            .filter(|_| primitive.mode() == Mode::Triangles)
            .and_then(|accessor| values::<u32>(accessor, DataType::U32, blob));
        let triangles = match indices.as_deref().map(<[u32]>::as_chunks::<3>) {
            Some((triangles, [])) => triangles.to_vec(),
            _ => return Err("index its triangles by u32".into()),
        };
        let held = |triangle: &[u32; 3]| triangle.iter().all(|&v| (v as usize) < places.len());
        if let Some(k) = triangles.iter().position(|triangle| !held(triangle)) {
            return Err(format!("triangles[{k}]: name three of its corners"));
        }
        Ok(Self {
            primitive,
            blob,
            places,
            triangles,
        })
    }

    /// Its column `semantic`, one entry a corner.
    fn column<T: Entry>(&self, semantic: Semantic) -> Result<Vec<T>, String> {
        let column = column(&self.primitive, &semantic, self.blob)?;
        if column.len() != self.places.len() {
            return Err(format!("{}: one entry a corner", semantic.to_string()));
        }
        Ok(column)
    }
}

/// `primitive`'s column `semantic`. Refuses one that is not of finite f32.
fn column<T: Entry>(
    primitive: &gltf::Primitive,
    semantic: &Semantic,
    blob: &[u8],
) -> Result<Vec<T>, String> {
    let column: Vec<T> = (primitive.get(semantic))
        .and_then(|accessor| values(accessor, DataType::F32, blob))
        .ok_or_else(|| format!("{}: give it as f32", semantic.to_string()))?;
    match column.iter().position(|entry| !entry.finite()) {
        Some(v) => Err(format!(
            "{}[{v}]: give it a finite value",
            semantic.to_string()
        )),
        None => Ok(column),
    }
}

/// `accessor`'s values; `None` where it has none, holds others than `T`s of `component`, or runs past `blob`.
fn values<T: Item>(accessor: gltf::Accessor, component: DataType, blob: &[u8]) -> Option<Vec<T>> {
    let sound = accessor.count() > 0
        && accessor.data_type() == component
        && accessor.size() == size_of::<T>();
    let values = sound.then(|| Iter::<T>::new(accessor, |_| Some(blob)))??;
    Some(values.collect())
}

// ---- Writing ----

/// The file of `drawn` and `pieces`: one value, one file, byte for byte. What is empty is left out.
pub(crate) fn write(drawn: &Drawn, pieces: Option<&Pieces>) -> Vec<u8> {
    let mut file = File::default();
    let mut roots = Vec::new();
    let far = drawn.gap_m.map(|gap_m| FarExtras { gap_m });
    for (name, shape, extras) in [
        ("near", &drawn.near, None),
        ("far", &drawn.far, far.as_ref().map(extras)),
    ] {
        let parts = (shape.iter())
            .map(|(part, patch)| file.patch(part, patch))
            .collect();
        roots.push(file.group(name, extras, parts));
    }
    if !drawn.kites.is_empty() {
        let mut limbs = BTreeMap::<&str, Vec<&Kite>>::new();
        for kite in &drawn.kites {
            limbs.entry(&kite.limb).or_default().push(kite);
        }
        let limbs = (limbs.into_iter())
            .map(|(limb, kites)| file.kites(limb, &kites))
            .collect();
        roots.push(file.group("twigs", None, limbs));
    }
    if let Some(pieces) = pieces {
        let mut parts = Vec::new();
        if !pieces.bark.is_empty() {
            parts.push(file.bark(&pieces.bark));
        }
        if !pieces.walls.is_empty() {
            parts.push(file.walls(&pieces.walls));
        }
        let sources = CutExtras {
            sources: pieces.sources.clone(),
        };
        roots.push(file.group("cut", Some(extras(&sources)), parts));
    }
    file.finish(roots)
}

fn extras(value: &impl Serialize) -> Box<RawValue> {
    let text = serde_json::to_string(value).expect("a node's extras serialize");
    RawValue::from_string(text).expect("what serde_json wrote is JSON")
}

/// Places in a mesh `first` corners on.
fn after(first: usize, triangle: [u32; 3]) -> [u32; 3] {
    triangle.map(|v| u32::try_from(first).expect("a view file's corners fit u32") + v)
}

type Column = (Checked<Semantic>, Index<json::Accessor>);

/// A file as it is written: its document, and the bytes of its one buffer.
#[derive(Default)]
struct File {
    root: json::Root,
    bytes: Vec<u8>,
}

impl File {
    fn patch(&mut self, name: &str, patch: &Patch) -> Index<json::Node> {
        let corners = &patch.corners;
        let columns = vec![
            self.places(corners.iter().map(|corner| corner.0)),
            self.column(Semantic::Normals, corners.iter().map(|corner| corner.1)),
            self.column(
                Semantic::TexCoords(0),
                corners.iter().map(|corner| corner.2),
            ),
        ];
        self.mesh(name, columns, &patch.triangles)
    }

    fn kites(&mut self, limb: &str, kites: &[&Kite]) -> Index<json::Node> {
        let bases = kites.iter().flat_map(|kite| [kite.base; 4]);
        let columns = vec![
            self.places(kites.iter().flat_map(|kite| kite.corners)),
            self.column(
                Semantic::TexCoords(0),
                kites.iter().flat_map(|kite| kite.uv),
            ),
            self.column(Semantic::Extras("BASE".into()), bases),
        ];
        let triangles: Vec<[u32; 3]> = (0..kites.len())
            .flat_map(|k| [[0, 1, 2], [0, 2, 3]].map(|triangle| after(4 * k, triangle)))
            .collect();
        self.mesh(limb, columns, &triangles)
    }

    fn bark(&mut self, bark: &BTreeMap<usize, Surface>) -> Index<json::Node> {
        let corners = || bark.values().flat_map(|surface| &surface.corners);
        let chunks = (bark.iter())
            .flat_map(|(&chunk, surface)| surface.corners.iter().map(move |_| [chunk as f32]));
        let columns = vec![
            self.places(corners().map(|corner| corner.at.to_array())),
            self.column(
                Semantic::Normals,
                corners().map(|corner| corner.normal.to_array()),
            ),
            self.column(
                Semantic::Tangents,
                corners().map(|corner| corner.tangent.to_array()),
            ),
            self.column(
                Semantic::TexCoords(0),
                corners().map(|corner| corner.uv.to_array()),
            ),
            self.column(Semantic::Extras("CHUNK".into()), chunks),
        ];
        let (mut triangles, mut first) = (Vec::new(), 0);
        for surface in bark.values() {
            triangles.extend(
                surface
                    .triangles
                    .iter()
                    .map(|&triangle| after(first, triangle)),
            );
            first += surface.corners.len();
        }
        self.mesh("bark", columns, &triangles)
    }

    fn walls(&mut self, walls: &[Wall]) -> Index<json::Node> {
        let corners = || {
            (walls.iter().enumerate())
                .flat_map(|(w, wall)| wall.outline.iter().map(move |corner| (w, wall, corner)))
        };
        let numbers = corners().map(|(w, wall, _)| [w, wall.chunks[0], wall.chunks[1]]);
        let bark = corners().map(|(.., &(_, bark))| bark.unwrap_or(Vec3::ZERO).to_array());
        let columns = vec![
            self.places(corners().map(|(.., &(at, _))| at.to_array())),
            self.column(
                Semantic::Normals,
                corners().map(|(_, wall, _)| wall.normal.to_array()),
            ),
            self.column(Semantic::Extras("BARK".into()), bark),
            self.column(
                Semantic::Extras("WALL".into()),
                numbers.map(|numbers| numbers.map(|number| number as f32)),
            ),
        ];
        let (mut triangles, mut first) = (Vec::new(), 0);
        for wall in walls {
            let own = |triangle: &[usize; 3]| after(first, triangle.map(|v| v as u32));
            triangles.extend(wall.triangles.iter().map(own));
            first += wall.outline.len();
        }
        self.mesh("walls", columns, &triangles)
    }

    fn places(&mut self, places: impl Iterator<Item = [f32; 3]> + Clone) -> Column {
        let bound = |of: fn(f32, f32) -> f32| {
            (places.clone())
                .reduce(|a, b| std::array::from_fn(|k| of(a[k], b[k])))
                .map(|at| json::Value::from(at.to_vec()))
        };
        let bounds = [bound(f32::min), bound(f32::max)];
        self.floats(Semantic::Positions, places, bounds)
    }

    fn column<const N: usize>(
        &mut self,
        semantic: Semantic,
        values: impl Iterator<Item = [f32; N]>,
    ) -> Column {
        self.floats(semantic, values, [None, None])
    }

    fn floats<const N: usize>(
        &mut self,
        semantic: Semantic,
        values: impl Iterator<Item = [f32; N]>,
        bounds: [Option<json::Value>; 2],
    ) -> Column {
        let from = self.bytes.len();
        (self.bytes).extend(values.flatten().flat_map(f32::to_le_bytes));
        let shape = [Type::Scalar, Type::Vec2, Type::Vec3, Type::Vec4][N - 1];
        let accessor = self.accessor(from, (ComponentType::F32, shape, N), bounds);
        (Valid(semantic), accessor)
    }

    /// What was written since `from`, as entries of `width` components each.
    fn accessor(
        &mut self,
        from: usize,
        (component, shape, width): (ComponentType, Type, usize),
        [min, max]: [Option<json::Value>; 2],
    ) -> Index<json::Accessor> {
        let length = self.bytes.len() - from;
        let buffer_view = self.root.push(json::buffer::View {
            buffer: Index::new(0),
            byte_length: USize64::from(length),
            byte_offset: Some(USize64::from(from)),
            byte_stride: None,
            extensions: None,
            extras: None,
            name: None,
            target: None,
        });
        self.root.push(json::Accessor {
            buffer_view: Some(buffer_view),
            byte_offset: None,
            count: USize64::from(length / (4 * width)),
            component_type: Valid(GenericComponentType(component)),
            extensions: None,
            extras: None,
            type_: Valid(shape),
            min,
            max,
            name: None,
            normalized: false,
            sparse: None,
        })
    }

    fn mesh(
        &mut self,
        name: &str,
        columns: Vec<Column>,
        triangles: &[[u32; 3]],
    ) -> Index<json::Node> {
        let from = self.bytes.len();
        let indices = triangles.iter().flatten();
        self.bytes.extend(indices.flat_map(|v| v.to_le_bytes()));
        let form = (ComponentType::U32, Type::Scalar, 1);
        let indices = self.accessor(from, form, [None, None]);
        let mesh = self.root.push(json::Mesh {
            extensions: None,
            extras: None,
            name: None,
            primitives: vec![json::mesh::Primitive {
                attributes: columns.into_iter().collect(),
                extensions: None,
                extras: None,
                indices: Some(indices),
                material: None,
                mode: Valid(Mode::Triangles),
                targets: None,
            }],
            weights: None,
        });
        self.root.push(json::Node {
            mesh: Some(mesh),
            name: Some(name.to_owned()),
            ..Default::default()
        })
    }

    fn group(
        &mut self,
        name: &str,
        extras: Extras,
        children: Vec<Index<json::Node>>,
    ) -> Index<json::Node> {
        self.root.push(json::Node {
            children: (!children.is_empty()).then_some(children),
            extras,
            name: Some(name.to_owned()),
            ..Default::default()
        })
    }

    fn finish(mut self, nodes: Vec<Index<json::Node>>) -> Vec<u8> {
        self.root.push(json::Buffer {
            byte_length: USize64::from(self.bytes.len()),
            extensions: None,
            extras: None,
            name: None,
            uri: None,
        });
        let scene = self.root.push(json::Scene {
            extensions: None,
            extras: None,
            name: None,
            nodes,
        });
        self.root.scene = Some(scene);
        let document = self
            .root
            .to_vec()
            .expect("a view file's document serializes");
        gltf::binary::Glb {
            header: gltf::binary::Header {
                magic: *b"glTF",
                version: 2,
                length: 0, // `to_vec` writes the true one.
            },
            json: document.into(),
            bin: Some(self.bytes.into()),
        }
        .to_vec()
        .expect("a view file is written to memory")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fixture: a triangle at height `z`.
    fn patch(z: f32) -> Patch {
        let corner = |x: f32, y: f32| ([x, y, z], [0.0, 0.0, 1.0], [x, -y]);
        Patch {
            corners: vec![corner(0.0, 0.0), corner(1.0, 0.0), corner(0.0, 1.0)],
            triangles: vec![[0, 1, 2]],
        }
    }

    /// Fixture: one of everything a file holds, no two numbers of a kind alike.
    fn whole() -> (Drawn, Pieces) {
        let kite = |limb: &str, x: f32| Kite {
            limb: limb.into(),
            base: [x, 0.5, 0.25],
            corners: [0.0, 1.0, 2.0, 3.0].map(|y| [x, y, -y]),
            uv: [0.0, 0.25, 0.5, 0.75].map(|u| [u, 1.0 - u]),
        };
        let drawn = Drawn {
            near: [("bough".into(), patch(1.0)), ("trunk".into(), patch(2.0))].into(),
            far: [("trunk".into(), patch(3.0))].into(),
            gap_m: Some(0.125),
            kites: vec![kite("bough", 1.0), kite("bough", 2.0), kite("trunk", 3.0)],
        };
        let surface = |z: f32| Surface {
            corners: (patch(z).corners.into_iter())
                .map(|(at, normal, uv)| Corner {
                    at: at.into(),
                    normal: normal.into(),
                    tangent: Vec4::new(1.0, 0.0, 0.0, -1.0),
                    uv: uv.into(),
                })
                .collect(),
            triangles: vec![[0, 1, 2]],
        };
        let wall = |chunks: [usize; 2], z: f32| Wall {
            chunks,
            normal: Vec3::Z,
            outline: vec![
                (Vec3::new(0.0, 0.0, z), Some(Vec3::NEG_Y)),
                (Vec3::new(1.0, 0.0, z), None),
                (Vec3::new(0.0, 1.0, z), Some(Vec3::NEG_X)),
            ],
            triangles: vec![[0, 1, 2]],
        };
        let pieces = Pieces {
            sources: "a hash".into(),
            bark: [(0, surface(4.0)), (7, surface(5.0))].into(),
            walls: vec![wall([0, 7], 6.0), wall([8, 0], 7.0)],
        };
        (drawn, pieces)
    }

    /// WHAT THE BAKE WRITES IS WHAT THE GAME READS, every number as it was: a column taken for another, or
    /// a corner given to the piece beside it, would show on every tree of a map. What a script draws never
    /// passes for a cut.
    #[test]
    fn a_file_reads_back_as_it_was_written() {
        let (drawn, pieces) = whole();
        let authored = write(&drawn, None);
        assert_eq!(read(&authored), Ok((drawn.clone(), None)));
        let baked = write(&drawn, Some(&pieces));
        assert_eq!(read(&baked), Ok((drawn.clone(), Some(pieces))));
        assert_eq!(Drawn::read(&authored), Ok(drawn));
        assert!(
            Drawn::read(&baked)
                .unwrap_err()
                .contains("cut: leave it out")
        );
    }

    /// A FILE THAT IS NOT OF THIS FORMAT IS REFUSED BY THE NODE AT FAULT, before anything is drawn of it.
    /// Each case is the fixture's file with one name in its document changed or a node of it moved, one
    /// number in its columns changed, or its wood with one fault. Mutants: a node of another name passed over,
    /// which draws a tree without its far shape; a node's transform passed over, which draws a part where
    /// nobody put it; a node under a part passed over, which loses what it draws unsaid; a number cast as it
    /// comes, which deals bark to chunk 0.
    #[test]
    fn a_file_of_another_format_is_refused_naming_its_node() {
        let (drawn, pieces) = whole();
        let baked = write(&drawn, Some(&pieces));
        let refused = |bytes: &[u8]| read(bytes).unwrap_err();
        let error = refused(b"(coats: [], crown: Bare)");
        assert!(error.contains("no binary glTF"), "{error}");
        for (sound, fault, words) in [
            ("\"near\"", "\"nigh\"", "\"nigh\": name each root node"),
            (
                "\"near\"",
                "\"near\",\"translation\":[0.0,0.5,0.0]",
                "\"near\" is moved",
            ),
            (
                "\"bough\"",
                "\"bough\",\"scale\":[2.0,2.0,2.0]",
                "\"bough\" is moved",
            ),
            (
                "\"bough\"",
                "\"bough\",\"children\":[0]",
                "near wood of \"bough\": a node \"bough\" hangs under it",
            ),
            ("\"gap_m\"", "\"gap_x\"", "far: extras"),
            ("\"sources\"", "\"origins\"", "cut: extras"),
            (
                "\"bough\"",
                "\"trunk\"",
                "\"trunk\" is the name of two nodes",
            ),
            ("\"walls\"", "\"wells\"", "cut: \"wells\": name it"),
            ("\"_CHUNK\"", "\"_CHINK\"", "\"bark\": _CHUNK"),
        ] {
            let mut file = gltf::binary::Glb::from_slice(&baked).expect("a binary glTF");
            let document = std::str::from_utf8(&file.json).expect("a document is UTF-8");
            assert!(document.contains(sound), "premise: it says {sound}");
            file.json = document.replace(sound, fault).into_bytes().into();
            let error = refused(&file.to_vec().expect("written to memory"));
            assert!(error.contains(words), "{fault}: {error}");
        }
        for (sound, fault, words) in [
            (2.0, f32::NAN, "near wood of \"trunk\": POSITION[0]"),
            (4.0, f32::INFINITY, "cut: \"bark\": POSITION[0]"),
            (7.0, -7.0, "cut: \"bark\": -7 is the number of no chunk"),
            (8.0, 8.5, "cut: \"walls\": 8.5 is the number of no chunk"),
        ] {
            let mut file = gltf::binary::Glb::from_slice(&baked).expect("a binary glTF");
            let mut columns = file.bin.expect("its columns").into_owned();
            let (numbers, []) = columns.as_chunks_mut::<4>() else {
                panic!("premise: every column is of four bytes a number");
            };
            for number in numbers {
                if *number == f32::to_le_bytes(sound) {
                    *number = fault.to_le_bytes();
                }
            }
            file.bin = Some(columns.into());
            let error = refused(&file.to_vec().expect("written to memory"));
            assert!(error.contains(words), "{fault}: {error}");
        }
        let mut torn = drawn;
        torn.far.get_mut("trunk").unwrap().triangles[0][2] = 3;
        let error = refused(&write(&torn, None));
        let words = "far wood of \"trunk\": triangles[0]: name three of its corners";
        assert!(error.contains(words), "{error}");
    }
}
