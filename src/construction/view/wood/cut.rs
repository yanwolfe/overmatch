//! The cut of drawn wood: the bake runs it and ships what it deals out ([`bake`]).
//!
//! The bake cut each length of a solid limb into the cells of its sites, and parted a limb's lengths
//! on the planes its bends lie on. [`Cells`] is that cut again as functions of a point, which deal out
//! the space round a limb with no gap and no overlap, so bark standing off its solid belongs to the
//! chunk beneath it. Between two cells of a length it is the plane their solids meet on, long along the
//! grain. Between two lengths, across the grain, the drawn wood tears instead, bark and all ([`Bend`]),
//! so a chunk's splinters reach past the end of its solid. Under the ground a tree's trunk is torn the same
//! way, as its roots break when it comes out.
//!
//! - **Bark**: a chunk's share of the limb's drawn triangles, cut where they cross from cell to cell,
//!   each new corner between its edge's two in all it holds.
//! - **Lids**: walls to the open air over the limb's open rims (its foot in its bearer, a tip, the gap
//!   left for a limb it bears), the heel a limb shows when it breaks off.
//! - **Walls**: the section of the closed limb between two cells.
//!
//! Each shell of a limb's bark, a knob's beside the trunk's it stands in, is closed by itself, and a
//! scrap of bark that bounds no wood stays bark.

use super::*;
use crate::construction::drawn::Outline;
use crate::construction::fracture::{Joint, plane_axes};
use crate::construction::view::relief::Facet;

/// The `sheaths` of a kind dealt out to its chunks, `cuts` being how the bake cut each of its elements into
/// those, and `sources` their hash. Refuses, by the part's name, what [`framed`] and [`Cells::resolve`]
/// refuse.
pub(super) fn pieces(
    sheaths: &[Sheath],
    cuts: &[ElementCut],
    sources: String,
    (asset, layout): (&ConstructionAsset, &Layout),
) -> Result<Pieces, String> {
    let mut pieces = Pieces {
        sources,
        ..Default::default()
    };
    for sheath in sheaths {
        let named = |error| format!("near wood of {:?}: {error}", sheath.part);
        let drawn = framed(sheath.patch, NEAR_SHARE_MIN).map_err(named)?;
        let cells = Cells::resolve(sheath, cuts, layout)
            .map_err(|error| named(format!("held: {error}")))?;
        cells.cut(&drawn, air(asset, layout), &mut pieces);
    }
    Ok(pieces)
}

/// How high `p` stands over `plane`, whose xyz need not be unit: under it at 0 or less.
fn height(plane: Vec4, p: Vec3) -> f32 {
    plane.truncate().dot(p) + plane.w
}

/// Drawn wood that planes cut.
trait Cuttable: Clone {
    /// What of it lies under `plane`; `None` where it has none.
    fn under(self, plane: Vec4) -> Option<Self>;
    /// Its corners.
    fn places(&self) -> impl Iterator<Item = Vec3>;
}

/// What of `wood` lies under every one of `planes`.
fn within<T: Cuttable>(wood: T, planes: &[Vec4]) -> Option<T> {
    (planes.iter()).try_fold(wood, |wood, &plane| wood.under(plane))
}

/// Resolution: least cosine between a limb's grain and the normal of a plane two of its lengths meet on.
/// Its torn cut is a height along the grain over that plane, stretched by one over this at most.
const BEND_LEAN_MIN: f32 = 0.5;

/// Where a length of a limb ends and the next one begins, or, under the ground, where its roots broke.
#[derive(Debug, Clone, PartialEq)]
struct Bend {
    /// The plane their solids meet on, the next length above it.
    plane: Vec4,
    /// The limb's other ones.
    beside: Vec<Vec4>,
    /// How the wood tears there.
    tear: Field,
}

impl Bend {
    /// The cut there through the wood `pieces`, each its places ([`Field::facets`]).
    fn facets(&self, pieces: impl Iterator<Item = impl Iterator<Item = Vec3>>) -> Vec<Facet> {
        self.tear.facets(self.plane, &self.beside, pieces)
    }

    /// The parts of `wood` before it and those past it: `wood` itself where all of it lies on one side.
    fn part<T: Cuttable>(&self, wood: T) -> [Vec<T>; 2] {
        let (mut before, mut past) = (Vec::new(), Vec::new());
        for Facet { column, face } in self.facets(std::iter::once(wood.places())) {
            let Some(cut) = within(wood.clone(), &column) else {
                continue; // The facet cuts none of it.
            };
            before.extend(cut.clone().under(face));
            past.extend(cut.under(-face));
        }
        if past.is_empty() {
            before = vec![wood];
        } else if before.is_empty() {
            past = vec![wood];
        }
        [before, past]
    }
}

/// Which chunk of a solid limb each point round it belongs to: that of the first length it lies before
/// the bend of, whose cell there is the highest.
#[derive(Debug, Clone, PartialEq)]
struct Cells {
    /// Between each length, foot first, and the next.
    bends: Vec<Bend>,
    /// Per length, each of its law chunks and its cell: a function of a point ([`height`]) that is the
    /// highest of the length's where the chunk's site `s` is the nearest, `2 p·Ms − s·Ms` in the cut's
    /// metric `M`, which counts `1 / stretch²` of a square along the grain. Where the ground keeps the
    /// ends of its roots, the first is one cell, numbered past the law's chunks by the limb's component.
    lengths: Vec<Vec<(usize, Vec4)>>,
}

impl Cells {
    /// Those of the component under `sheath`, each of its elements cut into its chunks as `cuts` has it.
    /// Refuses a cut whose sites are not one in each chunk of its element, in their order, two lengths that
    /// follow each other and do not meet, or meet along their grain, and one that roots along it
    /// ([`BEND_LEAN_MIN`]) or ends on the ground.
    fn resolve(sheath: &Sheath, cuts: &[ElementCut], layout: &Layout) -> Result<Self, String> {
        let (elements, grain) = (&sheath.elements, sheath.grain);
        let mut lengths: Vec<Vec<_>> = (elements.iter().enumerate())
            .map(|(i, &e)| {
                let ElementCut { stretch, sites } = &cuts[e];
                let chunks = layout.chunks_of(e);
                let own = |(c, &site): (usize, &[f32; 3])| {
                    let site = Vec3::from_array(site);
                    site.is_finite() && outside(&layout.blocks[c], site) <= PLANE_TOLERANCE_M
                };
                if chunks.len() != sites.len() || !chunks.clone().zip(sites).all(own) {
                    return Err(format!(
                        "its length {i} is cut about {} sites, not one in each of its {} chunks",
                        sites.len(),
                        chunks.len()
                    ));
                }
                let shrink = 1.0 / (stretch * stretch) - 1.0;
                let cell = |&site: &[f32; 3]| {
                    let site = Vec3::from_array(site);
                    let metric = site + grain * (shrink * grain.dot(site));
                    (2.0 * metric).extend(-site.dot(metric))
                };
                Ok((chunks.zip(sites.iter().map(cell))).collect::<Vec<_>>())
            })
            .collect::<Result<_, String>>()?;
        let mut planes: Vec<Vec4> = (elements.windows(2).enumerate())
            .map(|(i, pair)| {
                let element = |c: usize| usize::from(layout.element_of[c]);
                let meets = |joint: &&Joint| match joint.b {
                    Side::Chunk(b) => {
                        let ends = [element(joint.a), element(b)];
                        ends == [pair[0], pair[1]] || ends == [pair[1], pair[0]]
                    }
                    Side::Ground => false,
                };
                let joint = (layout.joints.iter().find(meets)).ok_or_else(|| {
                    format!("no joint holds its length {i} to the next: bake it again")
                })?;
                let next = &layout.element_blocks[pair[1]].points;
                let middle = next.iter().sum::<Vec3>() / next.len() as f32;
                // A joint's normal runs from its lower chunk, whichever length that is of.
                let up = if (middle - joint.centroid).dot(joint.normal) < 0.0 {
                    -joint.normal
                } else {
                    joint.normal
                };
                if up.dot(grain).abs() < BEND_LEAN_MIN {
                    return Err(format!(
                        "its length {i} meets the next along their grain; bend the limb less there, or \
                         grow what lies past the bend as a limb of its own"
                    ));
                }
                Ok(up.extend(-up.dot(joint.centroid)))
            })
            .collect::<Result<_, String>>()?;
        let mut tears = vec![sheath.tear; planes.len()];
        if sheath.roots {
            let low_m = (sheath.patch.corners.iter())
                .fold(f32::INFINITY, |low, corner| low.min(corner.0[1]));
            // Halfway down to its end, so that its roots break under the ground and above that end.
            let half_m = -0.5 * low_m;
            if half_m <= 0.0 {
                return Err(
                    "it roots and its wood ends on the ground: put `foundation_y_m` under 0 and draw \
                     the limb down to it"
                        .into(),
                );
            }
            if Vec3::Y.dot(grain).abs() < BEND_LEAN_MIN {
                return Err("it roots along its grain; stand its first length steeper".into());
            }
            lengths.insert(
                0,
                vec![(layout.blocks.len() + sheath.component, Vec4::ZERO)],
            );
            planes.insert(0, Vec3::Y.extend(half_m));
            tears.insert(0, sheath.tear.held_to(half_m));
        }
        let bends = (0..planes.len())
            .map(|i| Bend {
                plane: planes[i],
                beside: [&planes[..i], &planes[i + 1..]].concat(),
                tear: tears[i],
            })
            .collect();
        Ok(Self { bends, lengths })
    }

    /// The parts of `wood` on each length of the limb, by its index, the bend `on` left out: what lies on
    /// that one has the length before it on its other side.
    fn along<T: Cuttable>(&self, wood: T, on: Option<usize>) -> Vec<(usize, T)> {
        let (mut dealt, mut rest) = (Vec::new(), vec![wood]);
        for (i, bend) in self.bends.iter().enumerate() {
            if Some(i) == on {
                continue;
            }
            for wood in std::mem::take(&mut rest) {
                let [before, past] = bend.part(wood);
                dealt.extend(before.into_iter().map(|part| (i, part)));
                rest.extend(past);
            }
        }
        dealt.extend(rest.into_iter().map(|part| (self.bends.len(), part)));
        dealt
    }

    /// The planes a point of the `k`-th cell of length `i` lies under, that parting it from the
    /// `other`-th left out.
    fn sides(&self, i: usize, k: usize, other: Option<usize>) -> Vec<Vec4> {
        let cells = &self.lengths[i];
        (0..cells.len())
            .filter(|&o| o != k && Some(o) != other)
            .map(|o| cells[o].1 - cells[k].1)
            .collect()
    }

    /// Cut the limb `drawn` into `pieces`, `air` being the number of the open air there.
    fn cut(&self, drawn: &Surface, air: usize, pieces: &mut Pieces) {
        for shell in shells(drawn) {
            for face in &shell {
                let face = face.map(|v| drawn.corners[v as usize]).to_vec();
                self.deal(face, |c, part| {
                    convex(pieces.bark.entry(c).or_default(), &part)
                });
            }
            let Some(solid) = Solid::of(drawn, &shell) else {
                continue; // A scrap of bark, which bounds no wood.
            };
            for lid in &solid.lids {
                self.deal(lid.clone(), |c, part| {
                    pieces.walls.extend(part.walls([c, air]))
                });
            }
            pieces.walls.extend(self.walls(&solid));
        }
    }

    /// Give each cell's chunk its part of `wood`, a convex polygon.
    fn deal<T: Cuttable>(&self, wood: T, mut give: impl FnMut(usize, T)) {
        for (i, part) in self.along(wood, None) {
            let cells = &self.lengths[i];
            let places: Vec<Vec3> = part.places().collect();
            let heights: Vec<Vec<f32>> = (cells.iter())
                .map(|&(_, cell)| places.iter().map(|&at| height(cell, at)).collect())
                .collect();
            let highest: Vec<usize> = (0..places.len())
                .map(|v| {
                    (0..cells.len())
                        .max_by(|&a, &b| heights[a][v].total_cmp(&heights[b][v]))
                        .expect("a length has a chunk")
                })
                .collect();
            // A cell lower than one other at every corner holds nothing of the part.
            let lower = |k: usize, o: usize| {
                (heights[k].iter())
                    .zip(&heights[o])
                    .all(|(own, other)| own < other)
            };
            let near: Vec<usize> = (0..cells.len())
                .filter(|&k| !highest.iter().any(|&o| lower(k, o)))
                .collect();
            for &k in &near {
                let sides: Vec<Vec4> = (near.iter().filter(|&&o| o != k))
                    .map(|&o| cells[o].1 - cells[k].1)
                    .collect();
                if let Some(mine) = within(part.clone(), &sides) {
                    give(cells[k].0, mine);
                }
            }
        }
    }

    /// The walls between the chunks of the limb closed as `solid`.
    fn walls(&self, solid: &Solid) -> Vec<Wall> {
        let mut walls = Vec::new();
        for (i, cells) in self.lengths.iter().enumerate() {
            for (a, &(one, cell)) in cells.iter().enumerate() {
                for (b, &(other, next)) in cells.iter().enumerate().skip(a + 1) {
                    let section = Section::of(solid, next - cell);
                    let Some(between) = within(section, &self.sides(i, a, Some(b))) else {
                        continue; // Two cells that do not meet.
                    };
                    for (length, part) in self.along(between, None) {
                        if length == i {
                            walls.extend(part.walls([one, other]));
                        }
                    }
                }
            }
        }
        for (i, bend) in self.bends.iter().enumerate() {
            let sides = solid.sides.iter();
            let pieces = sides.map(|(side, _)| side.map(|p| solid.places[p]).into_iter());
            for facet in bend.facets(pieces) {
                let section = Section::of(solid, facet.face);
                let Some(cut) = within(section, &facet.column) else {
                    continue; // The limb does not reach under the facet.
                };
                for (k, part) in self.along(cut, Some(i)) {
                    if k < i {
                        continue; // It lies on an earlier length, which the bend does not end.
                    }
                    for (a, &(one, _)) in self.lengths[i].iter().enumerate() {
                        let Some(own) = within(part.clone(), &self.sides(i, a, None)) else {
                            continue;
                        };
                        for (b, &(other, _)) in self.lengths[k].iter().enumerate() {
                            if let Some(wall) = within(own.clone(), &self.sides(k, b, None)) {
                                walls.extend(wall.walls([one, other]));
                            }
                        }
                    }
                }
            }
        }
        walls
    }
}

impl Corner {
    /// The corner a `share` of the way to `other`, of one face with it and so of one hand.
    fn toward(self, other: Self, share: f32) -> Self {
        // Halfway between two opposite directions there is none: this corner's stands.
        let normal = (self.normal.lerp(other.normal, share)).normalize_or(self.normal);
        let right = (self.tangent.truncate()).lerp(other.tangent.truncate(), share);
        let right =
            (right.reject_from_normalized(normal)).normalize_or(normal.any_orthonormal_vector());
        Self {
            at: self.at.lerp(other.at, share),
            normal,
            tangent: right.extend(self.tangent.w),
            uv: self.uv.lerp(other.uv, share),
        }
    }
}

/// Add the convex polygon `corners`, counter-clockwise seen from outside, to `surface`.
fn convex(surface: &mut Surface, corners: &[Corner]) {
    let first = u32::try_from(surface.corners.len()).expect("a limb's corners fit u32");
    surface.corners.extend(corners);
    (surface.triangles)
        .extend((2..corners.len() as u32).map(|k| [first, first + k - 1, first + k]));
}

/// The share of the way from an edge's end at height `from` over a plane to its end at `to`, on the
/// other side, where it crosses.
fn crossing(from: f32, to: f32) -> f32 {
    from / (from - to)
}

/// A convex polygon of a limb's drawn faces, each of its corners once.
impl Cuttable for Vec<Corner> {
    fn under(self, plane: Vec4) -> Option<Self> {
        let heights: Vec<f32> = (self.iter())
            .map(|corner| height(plane, corner.at))
            .collect();
        if heights.iter().all(|&h| h <= 0.0) {
            return Some(self);
        }
        let mut part = Vec::with_capacity(self.len() + 1);
        for k in 0..self.len() {
            let next = (k + 1) % self.len();
            if heights[k] <= 0.0 {
                part.push(self[k]);
            }
            // An edge that ends on the plane does not cross it: that corner is the part's already.
            if heights[k] * heights[next] < 0.0 {
                // One place whichever way the edge is walked: the face beyond it walks it back.
                let ends = if self[k].at.to_array() <= self[next].at.to_array() {
                    [k, next]
                } else {
                    [next, k]
                };
                let share = crossing(heights[ends[0]], heights[ends[1]]);
                part.push(self[ends[0]].toward(self[ends[1]], share));
            }
        }
        (part.len() > 2).then_some(part)
    }

    fn places(&self) -> impl Iterator<Item = Vec3> {
        self.iter().map(|corner| corner.at)
    }
}

/// The triangles of `bark` by the shells they make: those of one are joined by edges they share.
fn shells(bark: &Surface) -> Vec<Vec<[u32; 3]>> {
    let faces = &bark.triangles;
    // Per triangle, one of its own shell, up to the one that stands for all of it.
    let mut joined: Vec<usize> = (0..faces.len()).collect();
    fn standing(joined: &[usize], mut k: usize) -> usize {
        while joined[k] != k {
            k = joined[k];
        }
        k
    }
    let mut first = BTreeMap::new();
    for (k, face) in faces.iter().enumerate() {
        let places = face.map(|v| relief::key(bark.corners[v as usize].at));
        for (p, q) in edges(places) {
            let other = *first.entry((p.min(q), p.max(q))).or_insert(k);
            let (one, other) = (standing(&joined, k), standing(&joined, other));
            joined[one.max(other)] = one.min(other);
        }
    }
    let mut shells: BTreeMap<usize, Vec<[u32; 3]>> = BTreeMap::new();
    for (k, &face) in faces.iter().enumerate() {
        shells.entry(standing(&joined, k)).or_default().push(face);
    }
    shells.into_values().collect()
}

/// A shell of a limb's bark, closed: a lid of bare wood lies over each rim no two of its triangles share.
struct Solid {
    /// A triangle each.
    lids: Vec<Section>,
    /// The places its corners lie in, each once ([`relief::key`]; the bake writes no −0).
    places: Vec<Vec3>,
    /// The closed surface: each triangle's `places`, counter-clockwise seen from outside, and its
    /// outward normal where it is bark.
    sides: Vec<([usize; 3], Option<Vec3>)>,
}

/// Leave `from` by one of the `ways` out of it, each taken once.
fn leave<K: Ord, V>(ways: &mut BTreeMap<K, Vec<V>>, from: K) -> V {
    let out = (ways.get_mut(&from)).expect("a closed line leaves each place it comes to");
    let to = out.pop().expect("a place all left is taken out");
    if out.is_empty() {
        ways.remove(&from);
    }
    to
}

impl Solid {
    /// The `shell` of `bark` with its lids: about each rim a fan from its middle, so a rim off one plane
    /// closes too. `None` for a flat one, which bounds no wood: its lid would be its own back,
    /// and show through it.
    fn of(bark: &Surface, shell: &[[u32; 3]]) -> Option<Self> {
        let mut named = BTreeMap::new();
        let mut places: Vec<Vec3> = Vec::new();
        let corners: Vec<usize> = (bark.corners.iter())
            .map(|&Corner { at, .. }| {
                *named.entry(relief::key(at)).or_insert_with(|| {
                    places.push(at);
                    places.len() - 1
                })
            })
            .collect();
        let mut sides = Vec::new();
        // Per edge, lower place first: how many more triangles run along it than back.
        let mut open: BTreeMap<(usize, usize), i32> = BTreeMap::new();
        let mut bark_m2 = 0.0;
        for face in shell {
            let face = face.map(|v| corners[v as usize]);
            let [a, b, c] = face.map(|p| places[p]);
            let out = (b - a).cross(c - a);
            bark_m2 += out.length() / 2.0;
            sides.push((face, Some(out.normalize())));
            for (p, q) in edges(face) {
                *open.entry((p.min(q), p.max(q))).or_default() += if p < q { 1 } else { -1 };
            }
        }
        // A lid's edge runs back along the bark's.
        let mut ways: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for ((p, q), more) in open {
            let (from, to) = if more > 0 { (q, p) } else { (p, q) };
            for _ in 0..more.abs() {
                ways.entry(from).or_default().push(to);
            }
        }
        let mut lids = Vec::new();
        while let Some((&first, _)) = ways.first_key_value() {
            let mut rim = vec![first];
            loop {
                let next = leave(&mut ways, rim[rim.len() - 1]);
                if next == first {
                    break;
                }
                rim.push(next);
            }
            let middle = places.len();
            places.push(rim.iter().map(|&p| places[p]).sum::<Vec3>() / rim.len() as f32);
            for (k, &p) in rim.iter().enumerate() {
                let lid = [middle, p, rim[(k + 1) % rim.len()]];
                sides.push((lid, None));
                let [a, b, c] = lid.map(|p| places[p]);
                // One with no area closes the surface and draws nothing.
                if let Some(normal) = (b - a).cross(c - a).try_normalize() {
                    lids.push(Section {
                        normal,
                        loops: vec![[a, b, c].map(|at| (at, None)).into()],
                    });
                }
            }
        }
        let from = places[sides[0].0[0]];
        let volume_m3 = (sides.iter())
            .map(|(side, _)| side.map(|p| places[p] - from))
            .map(|[a, b, c]| a.dot(b.cross(c)) / 6.0)
            .sum::<f32>();
        (volume_m3 > PLANE_TOLERANCE_M * bark_m2).then_some(Self {
            lids,
            places,
            sides,
        })
    }
}

/// A triangle's edges, each from its corner to the next.
fn edges<T: Copy>([a, b, c]: [T; 3]) -> [(T, T); 3] {
    [(a, b), (b, c), (c, a)]
}

/// What a plane cuts of a closed limb: loops that together bound wood on their left.
#[derive(Clone)]
struct Section {
    /// Unit, up from the plane.
    normal: Vec3,
    loops: Vec<Outline>,
}

impl Section {
    /// `solid` cut by `plane`. A place on the plane counts as under it, for every triangle that meets
    /// there, so the loops close whatever touches the plane.
    fn of(solid: &Solid, plane: Vec4) -> Self {
        let heights: Vec<f32> = (solid.places.iter()).map(|&p| height(plane, p)).collect();
        // From each edge a side comes down through to that it goes up through, and that side's bark.
        let mut ways: BTreeMap<(usize, usize), Vec<_>> = BTreeMap::new();
        for &(face, bark) in &solid.sides {
            let (mut down, mut up) = (None, None);
            for (p, q) in edges(face) {
                let edge = (p.min(q), p.max(q));
                match (heights[p] > 0.0, heights[q] > 0.0) {
                    (true, false) => down = Some(edge),
                    (false, true) => up = Some(edge),
                    _ => {}
                }
            }
            if let Some((down, up)) = down.zip(up) {
                ways.entry(down).or_default().push((up, bark));
            }
        }
        let at = |(p, q): (usize, usize)| {
            solid.places[p].lerp(solid.places[q], crossing(heights[p], heights[q]))
        };
        let mut loops = Vec::new();
        while let Some((&first, _)) = ways.first_key_value() {
            let mut outline = Vec::new();
            let mut edge = first;
            loop {
                let (next, bark) = leave(&mut ways, edge);
                outline.push((at(edge), bark));
                edge = next;
                if edge == first {
                    break;
                }
            }
            loops.push(outline);
        }
        Self {
            normal: plane.truncate().normalize(),
            loops,
        }
    }

    /// The walls it makes between `chunks`, the first under its plane, an outline each. A loop that turns
    /// clockwise bounds air, as where the plane grazes a groove of the bark: the section is parted
    /// through its middle, so that no outline runs round it.
    fn walls(self, chunks: [usize; 2]) -> impl Iterator<Item = Wall> {
        let normal = self.normal;
        let (u, v) = plane_axes(normal);
        let mut parts = vec![self.clone()];
        for outline in &self.loops {
            let from = outline[0].0;
            let round: Vec3 = (outline.iter().zip(outline.iter().cycle().skip(1)))
                .map(|((p, _), (q, _))| (p - from).cross(q - from))
                .sum();
            if round.dot(normal) < 0.0 {
                let middle = outline.iter().map(|&(p, _)| p).sum::<Vec3>() / outline.len() as f32;
                let line = u.extend(-u.dot(middle));
                parts = (parts.into_iter())
                    .flat_map(|part| [part.clone().under(line), part.under(-line)])
                    .flatten()
                    .collect();
            }
        }
        let loops = parts.into_iter().flat_map(|part| part.loops);
        loops.filter_map(move |outline| {
            let next = |k: usize| outline[(k + 1) % outline.len()].0;
            let outline: Outline = (outline.iter().enumerate())
                .filter(|&(k, &(at, _))| at.distance(next(k)) >= CRACK_EDGE_MIN_M)
                .map(|(_, &corner)| corner)
                .collect();
            let flat: Vec<Vec2> = (outline.iter())
                .map(|&(at, _)| Vec2::new(at.dot(u), at.dot(v)))
                .collect();
            let triangles = filled(&flat);
            (!triangles.is_empty()).then_some(Wall {
                chunks,
                normal,
                outline,
                triangles,
            })
        })
    }
}

impl Cuttable for Section {
    fn under(mut self, plane: Vec4) -> Option<Self> {
        self.loops = under(self.loops, self.normal, plane);
        (!self.loops.is_empty()).then_some(self)
    }

    fn places(&self) -> impl Iterator<Item = Vec3> {
        self.loops.iter().flatten().map(|&(at, _)| at)
    }
}

/// What of `loops`, in one plane of unit `normal` and bounding wood on their left, lies under `plane`:
/// the runs of them under it, joined along it where one leaves it and the next comes back. A corner
/// within [`PLANE_TOLERANCE_M`] of it lies on it and so under it, so an edge that runs along it stays the
/// bark's and no rounding makes it a cut.
fn under(loops: Vec<Outline>, normal: Vec3, plane: Vec4) -> Vec<Outline> {
    let on = PLANE_TOLERANCE_M * plane.truncate().length();
    let mut kept = Vec::new();
    let mut runs: Vec<Outline> = Vec::new();
    for outline in loops {
        let n = outline.len();
        let heights: Vec<f32> = (outline.iter())
            .map(|&(p, _)| height(plane, p))
            .map(|h| if h.abs() <= on { 0.0 } else { h })
            .collect();
        let out = |k: usize| heights[k % n] > 0.0;
        let Some(first) = (0..n).find(|&k| out(k) && !out(k + 1)) else {
            if !out(0) {
                kept.push(outline);
            }
            continue;
        };
        for k in first..first + n {
            let ((p, bark), next) = (outline[k % n], outline[(k + 1) % n]);
            let cross = || p.lerp(next.0, crossing(heights[k % n], heights[(k + 1) % n]));
            if out(k) && !out(k + 1) {
                runs.push(vec![(cross(), bark), next]);
            } else if !out(k) {
                let run = runs.last_mut().expect("the walk began where a run does");
                run.push(if out(k + 1) { (cross(), None) } else { next });
            }
        }
    }
    // Along the plane's line in the section, the ends of the runs come in pairs like brackets: wood
    // lies between a run that leaves it and one that comes.
    let along = normal.cross(plane.truncate());
    let mut ends: Vec<(f32, usize, bool)> = (runs.iter().enumerate())
        .flat_map(|(r, run)| {
            let [comes, leaves] = [run[0], run[run.len() - 1]].map(|(p, _)| p.dot(along));
            [(comes, r, true), (leaves, r, false)]
        })
        .collect();
    ends.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut follows = vec![0; runs.len()];
    let mut waiting: Vec<(usize, bool)> = Vec::new();
    for (_, r, comes) in ends {
        match waiting.pop_if(|&mut (_, other)| other != comes) {
            Some((other, _)) if comes => follows[other] = r,
            Some((other, _)) => follows[r] = other,
            None => waiting.push((r, comes)),
        }
    }
    let mut runs: Vec<Option<Outline>> = runs.into_iter().map(Some).collect();
    for first in 0..runs.len() {
        let Some(mut outline) = runs[first].take() else {
            continue; // It is joined to one before it.
        };
        let mut next = follows[first];
        while let Some(run) = runs[next].take() {
            outline.extend(run);
            next = follows[next];
        }
        kept.push(outline);
    }
    kept
}

/// Triangles over the polygon `corners`, counter-clockwise: ear by ear, the fattest that holds no other
/// corner first. One that crosses itself is filled too, as near as it can be: where no ear is clear the
/// fattest goes, and what turns clockwise, wood turned inside out, stays bare.
fn filled(corners: &[Vec2]) -> Vec<[usize; 3]> {
    let mut left: Vec<usize> = (0..corners.len()).collect();
    let mut triangles = Vec::new();
    while left.len() > 2 {
        let n = left.len();
        let ear = (0..n)
            .filter_map(|k| {
                let ear = [left[(k + n - 1) % n], left[k], left[(k + 1) % n]];
                let [a, b, c] = ear.map(|v| corners[v]);
                let turn = (b - a).perp_dot(c - b);
                let holds = |p: Vec2| {
                    [(a, b), (b, c), (c, a)]
                        .into_iter()
                        .all(|(from, to)| (to - from).perp_dot(p - from) > 0.0)
                };
                let clear = !(left.iter()).any(|v| !ear.contains(v) && holds(corners[*v]));
                let round = a.distance_squared(b) + b.distance_squared(c) + c.distance_squared(a);
                (turn > 0.0).then_some((clear, turn / round, k, ear))
            })
            .max_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        let Some((.., k, ear)) = ear else {
            break;
        };
        triangles.push(ear);
        left.remove(k);
    }
    triangles
}

#[cfg(test)]
mod tests;
