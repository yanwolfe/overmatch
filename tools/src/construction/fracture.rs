//! The common cutter: one convex piece into convex chunks that tile it, by the [`Pattern`] its
//! construction data names. Nothing here reads what a piece is made of: the pattern, its scale and
//! its stretch are how a break looks and how finely the laws resolve it, never how strong anything
//! is (strength is the material's row and the attachments' list). Every cut is a plane through the
//! piece's [`Polyhedron`], so two chunks either side of one cut share its plane exactly.
//!
//! # Planar: cells through the depth
//!
//! StandIn for a rate-dependent fracture law of masonry the game does not have: under a slow load
//! a crack steps along the mortar joints, under an impulsive one (a burst, a ram) it runs through
//! the units as readily, so the cut owes nothing to the courses. One candidate site per square of
//! a grid `pitch_m` on a side across [`Planar::depth`], drawn uniformly inside its square from a
//! stream seeded by the asset, the piece and the square, kept with chance `keep_share`; a site
//! outside the piece is dropped. Every site lies on the piece's mid-depth plane, so every cut, the
//! plane bisecting two sites, runs through the piece's whole depth. A dropped site's square goes
//! to its neighbours, which makes the few large chunks; two sites drawn close make small ones.
//!
//! # Cells: Voronoi cells stretched along the grain
//!
//! One site per cell of a grid `size_m` across the grain and `size_m × stretch` along it, drawn
//! uniformly inside its grid cell from a stream seeded by the asset, the piece and the grid cell; a
//! site outside the piece is dropped. Distance along the grain counts `1 / stretch` of distance
//! across it, so a chunk runs about `stretch` times longer along the grain. The grain is the
//! piece's surface frame's ([`grain`]).
//!
//! # Lengths: a member cut across its grain
//!
//! A member breaks across its grain into lengths, so its pieces are a chain. Its length `L`, the
//! run inside it of the line through its centroid along the grain ([`grain`]), takes
//! `n = round(L / pitch_m)` pieces, at least one; one site lies on that run in each `n`-th of it,
//! drawn uniformly over the `wander` share of its `n`-th about the `n`-th's middle from a stream
//! seeded by the asset, the piece and the index. Every cut, the plane bisecting two sites, lies
//! square to the grain through the whole section, halfway between them: at `wander` 1 a piece runs
//! 0.5 to 1.5 of `L / n` along that line, whatever its member's ends are cut to. An upright piece
//! has no grain to cut across.
//!
//! # All three
//!
//! Each chunk is the part of the piece nearer its site than any other site ([`voronoi`]); a piece
//! holding fewer than two sites is one chunk. A site whose cell would hold a crease ([`creased`])
//! is dropped and its matter goes to its neighbours, and so is a planar or length site whose cell
//! would hold a sliver ([`SLIVER_M`]). Stretched cells keep their slivers: a Euclidean corner
//! distance is no distance in their metric, and dropping by it would break their affine law (a
//! stretched piece's cells are its unstretched cells, stretched), which holds up to a crease.

use glam::DVec3;
use overmatch::construction::schema::SurfaceFrame;
use serde::Deserialize;

use super::geom::{Facet, Polyhedron, plane_basis};
use super::spec::{Choice, Piece};

/// A deterministic stream: splitmix64 over a seed folded from text by FNV-1a, so the same names
/// draw the same numbers on every platform.
pub struct Stream(u64);

impl Stream {
    /// The stream named by `parts`, each part's bytes then a separator folded in.
    pub fn new(parts: &[&str]) -> Self {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for part in parts {
            for &byte in part.as_bytes().iter().chain(&[0xff]) {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
        Self(hash)
    }

    /// The next draw, uniform on `[0, 1)` with 53 bits.
    pub fn unit(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^= z >> 31;
        (z >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// How a piece is cut (module doc). Named by construction data, never inferred from the piece's
/// material, kind or fastening.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub enum Pattern {
    Planar(Planar),
    Cells(Cells),
    Lengths(Lengths),
    /// One chunk: a lump of loose matter, which nothing parts but what crushes it.
    Whole,
}

/// Cells through the depth (module doc): appearance and resolution, never strength.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Planar {
    /// The axis every cut runs along: a wall's thickness, unit.
    pub depth: DVec3,
    /// The site grid's square, m.
    pub pitch_m: Choice<f64>,
    /// The share of squares that keep their site, in `(0, 1]`.
    pub keep_share: Choice<f64>,
}

/// Voronoi cells stretched along the grain (module doc): appearance and resolution, never strength.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cells {
    /// A cell's size across the grain, m.
    pub size_m: Choice<f64>,
    /// A cell's length along the grain over its size across it.
    pub stretch: Choice<f64>,
}

/// A member cut across its grain (module doc): resolution and look, never strength.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lengths {
    /// The length a piece runs, m, before a member's length is shared among its pieces.
    pub pitch_m: Choice<f64>,
    /// The share of its `n`-th a site may lie in, in `[0, 1]`.
    pub wander: Choice<f64>,
}

/// The axis a piece's grain runs along: its surface frame's grain, or `+Y` for an upright frame,
/// whose image runs up the construction.
pub fn grain(frame: SurfaceFrame) -> DVec3 {
    match frame {
        SurfaceFrame::Upright => DVec3::Y,
        SurfaceFrame::Grain([x, y, z]) => DVec3::new(x.into(), y.into(), z.into()).normalize(),
    }
}

/// How far an authored axis may sit from unit length (Resolution: far above a decimal's f64
/// rounding, far below any visible skew of the cut).
const UNIT: f64 = 1.0e-9;

/// Refuses a value of that name that is not finite and above zero.
pub(super) fn positive(name: &str, value: f64) -> Result<(), String> {
    (value.is_finite() && value > 0.0)
        .then_some(())
        .ok_or_else(|| format!("{name} {value} is not finite and positive"))
}

impl Pattern {
    /// Refuses a pattern that cuts nothing finite or states a value with no reason, naming the
    /// field.
    pub fn check(&self) -> Result<(), String> {
        match self {
            Self::Planar(planar) => planar.check(),
            Self::Cells(cells) => cells.check(),
            Self::Lengths(lengths) => lengths.check(),
            Self::Whole => Ok(()),
        }
    }

    /// How many times as long along the grain as across it a chunk is cut.
    pub(super) fn stretch(&self) -> f64 {
        match self {
            Self::Cells(cells) => cells.stretch.0,
            Self::Planar(_) | Self::Lengths(_) | Self::Whole => 1.0,
        }
    }
}

impl Lengths {
    /// Refuses a pitch that is not finite and positive, a wander outside `[0, 1]` or a value with
    /// no reason, naming the field.
    pub fn check(&self) -> Result<(), String> {
        self.pitch_m.check("Lengths pitch_m")?;
        self.wander.check("Lengths wander")?;
        positive("Lengths pitch_m", self.pitch_m.0)?;
        let wander = self.wander.0;
        (0.0..=1.0)
            .contains(&wander)
            .then_some(())
            .ok_or_else(|| format!("Lengths wander {wander} is not in [0, 1]"))
    }
}

impl Cells {
    /// Refuses a size or stretch that is not finite and positive or has no reason.
    pub fn check(&self) -> Result<(), String> {
        self.size_m.check("Cells size_m")?;
        self.stretch.check("Cells stretch")?;
        positive("Cells size_m", self.size_m.0)?;
        positive("Cells stretch", self.stretch.0)
    }
}

impl Planar {
    /// Refuses a depth that is no unit axis, a pitch that is not finite and positive, a share outside
    /// `(0, 1]` or a value with no reason, naming the field.
    pub fn check(&self) -> Result<(), String> {
        let depth = self.depth;
        if !(depth.is_finite() && (depth.length() - 1.0).abs() <= UNIT) {
            return Err(format!("Planar depth {depth} is not a unit axis"));
        }
        self.pitch_m.check("Planar pitch_m")?;
        self.keep_share.check("Planar keep_share")?;
        positive("Planar pitch_m", self.pitch_m.0)?;
        let share = self.keep_share.0;
        (share > 0.0 && share <= 1.0)
            .then_some(())
            .ok_or_else(|| format!("Planar keep_share {share} is not in (0, 1]"))
    }
}

/// The chunks of `piece`, in its pattern's grid order; `asset` and the piece's name seed every
/// draw. Refuses lengths cut across an upright piece, which has no grain, and a planar or length cut
/// of a piece that is itself a sliver ([`SLIVER_M`]): no chunk of it could be kept.
pub fn chunks(piece: &Piece, asset: &str) -> Result<Vec<Polyhedron>, String> {
    let sited = sited(piece, asset)?;
    Ok(sited.into_iter().map(|(_, chunk)| chunk).collect())
}

/// The [`chunks`] of `piece`, each with the site it is cut about; a piece left whole for want of a site
/// has its centroid.
pub(super) fn sited(piece: &Piece, asset: &str) -> Result<Vec<(DVec3, Polyhedron)>, String> {
    let solid = &piece.solid;
    let flawed = |cell: &Polyhedron| sliver(cell) || creased(solid, cell);
    let (mut sites, cells) = match &piece.pattern {
        Pattern::Lengths(_) if piece.surface_frame == SurfaceFrame::Upright => {
            return Err(format!(
                "{}: an Upright piece has no grain to cut lengths across; frame it Grain along the \
                 member, or cut it Planar",
                piece.name
            ));
        }
        Pattern::Planar(_) | Pattern::Lengths(_) if sliver(solid) => {
            return Err(format!(
                "{}: corners nearer than {SLIVER_M} m leave its cut no chunk to keep; widen the \
                 piece",
                piece.name
            ));
        }
        Pattern::Planar(planar) => kept_cells(
            planar_sites(piece, asset, planar),
            |sites| voronoi(solid, sites, |v| v),
            flawed,
        ),
        Pattern::Lengths(lengths) => kept_cells(
            length_sites(piece, asset, lengths),
            |sites| voronoi(solid, sites, |v| v),
            flawed,
        ),
        Pattern::Cells(rule) => kept_cells(
            cell_sites(piece, asset, rule),
            |sites| stretched(piece, sites, rule),
            |cell| creased(solid, cell),
        ),
        Pattern::Whole => (Vec::new(), vec![solid.clone()]),
    };
    if sites.is_empty() {
        sites.push(solid.centroid());
    }
    Ok(sites.into_iter().zip(cells).collect())
}

/// The sites of `piece`'s `rule` cut (module doc).
pub(super) fn cell_sites(piece: &Piece, asset: &str, rule: &Cells) -> Vec<DVec3> {
    let solid = &piece.solid;
    let (size, stretch) = (rule.size_m.0, rule.stretch.0);
    let grain = grain(piece.surface_frame);
    let (e1, e2) = plane_basis(grain);
    let axes = [(e1, size), (e2, size), (grain, size * stretch)];
    let [ri, rj, rl] = axes.map(|(axis, pitch)| squares(solid, axis, pitch));
    let mut sites = Vec::new();
    for i in ri {
        for j in rj.clone() {
            for l in rl.clone() {
                let cell = [i, j, l].map(|k| k.to_string());
                let mut stream =
                    Stream::new(&[asset, &piece.name, "cell", &cell[0], &cell[1], &cell[2]]);
                let site = [i, j, l]
                    .iter()
                    .zip(axes)
                    .map(|(&k, (axis, pitch))| axis * ((k as f64 + stream.unit()) * pitch))
                    .sum::<DVec3>();
                if inside(solid, site) {
                    sites.push(site);
                }
            }
        }
    }
    sites
}

/// The cells of `sites` in `piece`, stretched along its grain by `rule` (module doc).
pub(super) fn stretched(piece: &Piece, sites: &[DVec3], rule: &Cells) -> Vec<Polyhedron> {
    let grain = grain(piece.surface_frame);
    let shrink = 1.0 / (rule.stretch.0 * rule.stretch.0) - 1.0;
    voronoi(&piece.solid, sites, |v| v + grain * (shrink * grain.dot(v)))
}

/// The sites of `piece`'s `planar` cut, before any sliver's is dropped: in each grid square of
/// `pitch_m` across the depth, a point drawn in it on the solid's mid-depth plane, kept at
/// `keep_share` where it lies inside; `asset` and the piece's name seed every draw.
pub(super) fn planar_sites(piece: &Piece, asset: &str, planar: &Planar) -> Vec<DVec3> {
    let (solid, depth) = (&piece.solid, planar.depth);
    let (pitch, keep) = (planar.pitch_m.0, planar.keep_share.0);
    let (e1, e2) = plane_basis(depth);
    let (near, far) = solid.extent(depth);
    let mut sites = Vec::new();
    for i in squares(solid, e1, pitch) {
        for j in squares(solid, e2, pitch) {
            let square = [i, j].map(|k| k.to_string());
            let mut stream = Stream::new(&[asset, &piece.name, "planar", &square[0], &square[1]]);
            let site = e1 * ((i as f64 + stream.unit()) * pitch)
                + e2 * ((j as f64 + stream.unit()) * pitch)
                + depth * (0.5 * (near + far));
            if stream.unit() < keep && inside(solid, site) {
                sites.push(site);
            }
        }
    }
    sites
}

/// The sites of `piece`'s `lengths` cut (module doc), before any sliver's or crease's is dropped.
pub(super) fn length_sites(piece: &Piece, asset: &str, lengths: &Lengths) -> Vec<DVec3> {
    let solid = &piece.solid;
    let grain = grain(piece.surface_frame);
    let centre = solid.centroid();
    let (near, far) = run_through(solid, centre, grain);
    let count = ((far - near) / lengths.pitch_m.0).round().max(1.0) as usize;
    let share = (far - near) / count as f64;
    (0..count)
        .map(|k| {
            let mut stream = Stream::new(&[asset, &piece.name, "lengths", &k.to_string()]);
            let middle = k as f64 + 0.5 + lengths.wander.0 * (stream.unit() - 0.5);
            let site = centre + grain * (near + middle * share);
            inside(solid, site).then_some(site).expect(
                "a site drawn on the centroid line's run inside a convex piece is inside it",
            )
        })
        .collect()
}

/// Where the line through `p`, a point inside `solid`, along unit `axis` enters and leaves it, m
/// along `axis` from `p`.
fn run_through(solid: &Polyhedron, p: DVec3, axis: DVec3) -> (f64, f64) {
    (solid.faces.iter()).fold((f64::NEG_INFINITY, f64::INFINITY), |(near, far), face| {
        let lean = face.normal.dot(axis);
        let at = (face.offset - face.normal.dot(p)) / lean;
        if lean > 0.0 {
            (near, far.min(at))
        } else if lean < 0.0 {
            (near.max(at), far)
        } else {
            (near, far) // The line runs along this face.
        }
    })
}

/// Whether `p` lies strictly inside `solid`.
fn inside(solid: &Polyhedron, p: DVec3) -> bool {
    (solid.faces.iter()).all(|face| face.normal.dot(p) < face.offset)
}

/// The grid squares `[lo, hi)` along `axis` at `pitch` covering `solid`.
fn squares(solid: &Polyhedron, axis: DVec3, pitch: f64) -> std::ops::Range<i64> {
    let (lo, hi) = solid.extent(axis);
    (lo / pitch).floor() as i64..(hi / pitch).ceil() as i64
}

/// Resolution: two corners of one chunk closer than this (m) bound a sliver, dropped with its
/// site (module doc). A freed chunk's joint faces stand 1 mm back for contact
/// (`overmatch::construction::breakage::LOOSE_GAP_M`), which swallows a face a few of those
/// across; far below a chunk's size at any authored pitch.
pub const SLIVER_M: f64 = 5e-3;

/// The cells `cut` makes of `sites`, a site whose cell is `flawed` dropped, the first in order
/// first, until none is: the sites kept and their cells. The solid `cut` leaves whole at fewer than
/// two sites is not flawed.
fn kept_cells(
    mut sites: Vec<DVec3>,
    cut: impl Fn(&[DVec3]) -> Vec<Polyhedron>,
    flawed: impl Fn(&Polyhedron) -> bool,
) -> (Vec<DVec3>, Vec<Polyhedron>) {
    loop {
        let cells = cut(&sites);
        match cells.iter().position(&flawed) {
            None => return (sites, cells),
            Some(_) if sites.len() < 2 => {
                unreachable!("fewer than two sites leave the solid whole: no sliver, and no cut")
            }
            Some(k) => sites.remove(k),
        };
    }
}

/// Whether the collision library flattens two faces of unit normals `a` and `b` into one: where
/// their dot passes `1 − √ε` of f32 (parry3d 0.31.1, `ConvexPolyhedron::from_convex_mesh`, READ),
/// about 1.5°. The game rebuilds each chunk's hull through it
/// (`overmatch::construction::fracture::Block::hull`), so a joint on a face it flattened lies on
/// no face of that hull, which the load gate refuses (`overmatch::construction::hulls`).
fn flattened(a: DVec3, b: DVec3) -> bool {
    let apart = 1.0 - a.dot(b);
    apart * apart < f64::from(f32::EPSILON)
}

/// Whether `cell`, cut from `solid`, holds a crease: two faces the collision library flattens
/// ([`flattened`]), one of them a cut's. A face of `solid` keeps its plane through every cut
/// ([`Polyhedron::clip`]), so a face is a cut's where no face of `solid` holds its plane; two of
/// the solid's own are its author's.
pub(super) fn creased(solid: &Polyhedron, cell: &Polyhedron) -> bool {
    let own = |face: &Facet| {
        (solid.faces.iter()).any(|side| side.normal == face.normal && side.offset == face.offset)
    };
    let faces = &cell.faces;
    (0..faces.len()).any(|i| {
        faces[i + 1..].iter().any(|other| {
            flattened(faces[i].normal, other.normal) && !(own(&faces[i]) && own(other))
        })
    })
}

/// Whether two of `cell`'s corners lie nearer than [`SLIVER_M`].
pub(super) fn sliver(cell: &Polyhedron) -> bool {
    let corners = &cell.corners;
    (0..corners.len()).any(|i| {
        corners[i + 1..]
            .iter()
            .any(|q| corners[i].distance(*q) < SLIVER_M)
    })
}

/// The cells of `sites` in `solid` (module doc), in their order, by distance in the self-adjoint
/// linear `metric` `M`: a site `b` takes from `a`'s cell the half-space `M(b − a) · p > (b·Mb −
/// a·Ma) / 2`. `M(−v)` is `−M(v)` to the bit, so two neighbours cut on one plane, facing opposite
/// ways. Fewer than two sites leave the solid whole.
pub(super) fn voronoi(
    solid: &Polyhedron,
    sites: &[DVec3],
    metric: impl Fn(DVec3) -> DVec3,
) -> Vec<Polyhedron> {
    if sites.len() < 2 {
        return vec![solid.clone()];
    }
    let square = |v: DVec3| v.dot(metric(v));
    sites
        .iter()
        .enumerate()
        .map(|(k, &a)| {
            let mut others: Vec<(f64, DVec3)> = sites
                .iter()
                .enumerate()
                .filter(|&(m, _)| m != k)
                .map(|(_, &b)| (square(b - a), b))
                .collect();
            others.sort_by(|x, y| x.0.total_cmp(&y.0));
            let mut cell = solid.clone();
            for (apart, b) in others {
                // A site twice the cell's reach away or more is nearer no point of it than `a`.
                let reach = cell
                    .corners
                    .iter()
                    .map(|&p| square(p - a))
                    .fold(0.0, f64::max);
                if apart > 4.0 * reach {
                    break;
                }
                cell = cell
                    .clip(metric(b - a), 0.5 * (square(b) - square(a)))
                    .expect("a site lies strictly inside its own cell");
            }
            cell
        })
        .collect()
}
