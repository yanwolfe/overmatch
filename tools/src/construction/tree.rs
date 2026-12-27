//! The tree form: a [`Tree`] spec (`tools/constructions/<id>.tree.ron`), grown by a script, to its
//! [`Construction`] and its [`Dressing`], what the game draws of it. The script says what bears
//! what; the planes limbs meet on are laid here, so two solids that meet share one plane exactly
//! and none reaches into another.
//!
//! A limb is a chain of round sections. One [`Tree::solid_from_m`] thick or more at its foot is a
//! component of the construction, one convex length between each two sections:
//!
//! - **A bend.** Two lengths of one limb meet on the plane halving the angle between them. They
//!   share one grain, the line from the limb's foot to its tip, so the wood's own seam holds them.
//! - **A limb on another's side** ([`On::Side`]). It is cut by the plane of the face it leaves
//!   through; its convex bearer lies wholly behind that plane, whatever the angle.
//! - **A fork** ([`On::End`]). The stem ends flat, the arms stand on that end, and two arms that
//!   meet are parted by the plane midway between them.
//!
//! A union so laid holds by the area the two limbs share, so one that shares too little of the limb's
//! own section ([`UNION_SHARE_MIN`]) is refused: its bearer bends, ends or tapers away where it leaves.
//! Limbs that meet anywhere else are refused by name. A thinner limb makes no solid: its twigs hang
//! from the limb that bears it.
//!
//! What the eye sees of a tree is drawn wood, not these solids: a [`Patch`] of every solid limb and of
//! any thinner one, in a near shape and a far one. The script grows both; how far apart they are is
//! measured here ([`Tree::gap`]), and the game draws the far one of a whole tree from where that no
//! longer shows. A broken tree draws the near one, each limb's cut as its solid is ([`Held`]).
//!
//! The construction frame of [`overmatch::construction::schema`]: `+Y` up, the origin on the
//! ground point. No trigonometry, as [`super::geom`].

use std::collections::BTreeMap;
use std::f64::consts::{FRAC_1_SQRT_2, PI, SQRT_2};
use std::path::Path;

use glam::{DVec2, DVec3};
use overmatch::construction::schema::SurfaceFrame;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::fracture::{self, Cells, Pattern};
use super::geom::{Polyhedron, WELD_M, plane_basis};
use super::spec::{self, Choice, Construction, Join, Piece};
use super::{PLANE_M, canon, canon3, contact};

/// One grown tree.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tree {
    pub id: String,
    /// The scripts that grew it, by path under the repository root, each with its sha256 at the
    /// time ([`Self::check_grown`]).
    pub grown_by: BTreeMap<String, String>,
    /// The foundation plane's height, m: every limb on the ground stands on it.
    pub foundation_y_m: f64,
    pub foundation_attachment: String,
    /// The wood, a key of `assets/materials/materials.ron`.
    pub material: String,
    /// The attachment kind holding a limb to its bearer and one arm of a fork to the other.
    pub union: String,
    /// The least thickness at its foot that makes a limb solid, m. A taste, with a price: a round
    /// passes through a thinner limb and a tank under or through it without pushing it, while each
    /// length of a solid one is a collider on the server. At 0.15 a map of 653 broadleaved trees
    /// stands about 4,700 of them, and about 8,100 with every limb solid (DERIVED, one length a
    /// limb).
    pub solid_from_m: Choice<f64>,
    /// How every length is cut.
    pub cut: Cells,
    /// The kind's bark, a pack under `assets/` without its endings, and the tints over it: at the
    /// ground and at the top of the near wood, blended by height between.
    pub bark: String,
    pub bark_foot_srgb: Choice<[f32; 3]>,
    pub bark_top_srgb: Choice<[f32; 3]>,
    /// The picture its kites are cut along, under `assets/` without its ending, and their colour.
    pub twigs: String,
    pub twig_srgb: Choice<[f32; 3]>,
    /// Each after the limb that bears it.
    pub limbs: Vec<Limb>,
    /// The wood as it is drawn near the eye: every solid limb and any thinner one.
    pub near: Vec<Patch>,
    /// The wood as it is drawn far from the eye. One limb's patch may run on through another's, and a
    /// thin limb may be left out.
    pub far: Vec<Patch>,
    /// Drawn alike over both.
    pub kites: Vec<Kite>,
}

/// One limb, a trunk included.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Limb {
    /// Unique within the tree: a solid limb's part and component, and the name its joins hold it
    /// by.
    pub name: String,
    pub on: On,
    /// Its sections from foot to tip, two or more; the first of a limb on another's side lies
    /// inside that limb.
    pub rings: Vec<Ring>,
}

/// What bears a limb.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub enum On {
    /// The ground, its first section's centre on the foundation plane.
    Ground,
    /// The side of the limb named.
    Side(String),
    /// The far end of the limb named, beside any other arm there. A thin arm beside a much thicker
    /// one is better a limb on the side of the thick one, which then runs on.
    End(String),
}

/// A round section: its centre and its radius, m.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct Ring(pub DVec3, pub f64);

/// One limb's drawn wood.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Patch {
    pub limb: String,
    pub corners: Vec<Corner>,
    /// Each three corners, counter-clockwise seen from outside.
    pub triangles: Vec<[usize; 3]>,
}

/// A corner of drawn wood: its place, m; its unit normal, one and the same on both patches where two
/// limbs meet, so that light runs on across the join; and its place in the bark's picture, in metres
/// of bark, u to the right and v down. A limb's round closes without a seam where it spans whole
/// repeats of the picture.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct Corner(pub DVec3, pub DVec3, pub [f64; 2]);

/// One kite of twigs: the limb it grows from, where on it, its corners, and each corner's place in
/// the twig picture.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kite {
    pub limb: String,
    pub foot: DVec3,
    pub corners: [DVec3; 4],
    pub uv: [[f64; 2]; 4],
}

/// What the game draws of a tree over its construction: `<id>.dressing.ron`, in the shape the game
/// reads, whose load gate admits it before it is written ([`super::admitted`]).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Dressing {
    /// Always `None`: a tree wears the bark its crown brings.
    skin: Option<()>,
    crown: Crown,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
enum Crown {
    Twigs {
        bark: String,
        bark_foot_srgb: Choice<[f32; 3]>,
        bark_top_srgb: Choice<[f32; 3]>,
        picture: String,
        srgb: Choice<[f32; 3]>,
        gap_m: f32,
        stretch: f32,
        near: Vec<HeldPatch>,
        far: Vec<DrawnPatch>,
        kites: Vec<HungKite>,
    },
}

/// A [`Patch`] of the near wood and what holds it, which it falls and breaks with.
#[derive(Debug, Clone, PartialEq, Serialize)]
struct HeldPatch {
    held: Held,
    wood: DrawnPatch,
}

/// What of the construction holds a limb's drawn wood.
#[derive(Debug, Clone, PartialEq, Serialize)]
enum Held {
    /// A solid limb's own chunks: per length, foot first, the site each is cut about, in their order
    /// ([`fracture::sited_cells`]). The game deals the drawn wood out by the nearest site under
    /// `stretch`, as the solid was cut.
    Cut(Vec<Vec<[f32; 3]>>),
    /// The chunk of the solid limb that bears a thinner one, by a point in it.
    Hung([f32; 3]),
}

/// A [`Patch`], its corners as the bake writes them.
#[derive(Debug, Clone, PartialEq, Serialize)]
struct DrawnPatch {
    limb: String,
    corners: Vec<([f32; 3], [f32; 3], [f32; 2])>,
    triangles: Vec<[usize; 3]>,
}

/// A [`Kite`] hung from a point of a solid limb.
#[derive(Debug, Clone, PartialEq, Serialize)]
struct HungKite {
    base: [f32; 3],
    corners: [[f32; 3]; 4],
    uv: [[f32; 2]; 4],
}

/// Resolution: how far a length runs past the plane it is then cut on, m, so that no corner of its
/// end lies on that plane; the cut takes all of it off.
const PAST_M: f64 = 1.0e-3;

/// Resolution: how far inside a solid the point lies that a kite or a thin limb hangs from, m: past
/// the writer's rounding, far below a limb's thickness.
const SEAT_M: f64 = 1.0e-3;

/// Resolution: the least share of its own section a limb's union may keep. A limb no thicker than a
/// straight bearer keeps 0.45 or more on the one flat face it leaves through, whichever way it
/// points (MEASURED over 16 bearings, level to 65 degrees up); a bend of the bearer nearer than the
/// limb's radius to where it leaves can take nearly all of it.
const UNION_SHARE_MIN: f64 = 0.4;

/// Resolution: the share of a limb's wood that must lie within the gap of the other shape's
/// ([`Tree::gap`]). The rest is its tip and the foot its bearer buries, where the distance between two
/// surfaces says little of the outline the eye sees.
const GAP_SHARE: f64 = 0.9;

/// A plane's outward unit normal and its offset, what [`Polyhedron::clip`] keeps the back of.
type Plane = (DVec3, f64);

/// The other side of a plane.
fn back((normal, offset): Plane) -> Plane {
    (-normal, -offset)
}

impl Ring {
    /// How far a corner of the solid's section lies from its centre: the octagon of the round
    /// section's own area, so a limb weighs what its round one does. Its corners stand 5 % of the
    /// radius out of the circle and its sides 3 % in (DERIVED).
    fn reach(self) -> f64 {
        self.1 * (PI / (2.0 * SQRT_2)).sqrt()
    }

    /// The section's eight corners, counter-clockwise about `u × v`.
    fn corners(self, (u, v): (DVec3, DVec3)) -> [DVec3; 8] {
        const H: f64 = FRAC_1_SQRT_2;
        [
            (1.0, 0.0),
            (H, H),
            (0.0, 1.0),
            (-H, H),
            (-1.0, 0.0),
            (-H, -H),
            (0.0, -1.0),
            (H, -H),
        ]
        .map(|(x, y)| self.0 + (u * x + v * y) * self.reach())
    }

    /// This section moved along unit `out`, its radius growing by `slope` a metre, until every
    /// corner lies past the plane of outward unit `normal` through its centre. Refuses a plane it
    /// never passes.
    fn past(self, out: DVec3, normal: DVec3, slope: f64) -> Result<Self, String> {
        let cos = normal.dot(out);
        let rise = self.reach() * (1.0 - cos * cos).max(0.0).sqrt() / cos;
        let left = 1.0 - slope * rise / self.1;
        let run = rise / left + PAST_M;
        let radius = self.1 + slope * run;
        if cos > 0.0 && left > 0.0 && radius > 0.0 {
            Ok(Self(self.0 + out * run, radius))
        } else {
            Err(format!(
                "at {} it turns or tapers too sharply for its {} m radius: add a section, or ease \
                 the turn",
                self.0, self.1
            ))
        }
    }
}

/// The convex solid between two sections square to `u × v`, which runs from `near` to `far`.
fn frustum(near: Ring, far: Ring, basis: (DVec3, DVec3)) -> Polyhedron {
    let corners = [near.corners(basis), far.corners(basis)].concat();
    let n = corners.len() / 2;
    let mut faces: Vec<Vec<usize>> = vec![(n..2 * n).collect(), (0..n).rev().collect()];
    faces.extend((0..n).map(|k| {
        let next = (k + 1) % n;
        vec![k, next, n + next, n + k]
    }));
    Polyhedron::from_faces(corners, faces)
}

/// The basis `(u, v)` of the plane square to unit `from`, carried to the plane square to unit `to`
/// by the least turn between them, so a limb's sides run on through its bends untwisted.
fn turned((u, v): (DVec3, DVec3), from: DVec3, to: DVec3) -> (DVec3, DVec3) {
    let turn = |w: DVec3| w - (from + to) * (w.dot(to) / (1.0 + from.dot(to)));
    (turn(u), turn(v))
}

impl Limb {
    /// Refuses a limb with no name, fewer than two sections, one that is no circle, or two in one
    /// place.
    fn check(&self) -> Result<(), String> {
        if self.name.trim().is_empty() {
            return Err("author a non-blank name".into());
        }
        if self.rings.len() < 2 {
            return Err("rings: author two sections or more, foot to tip".into());
        }
        for (i, ring) in self.rings.iter().enumerate() {
            if !(ring.0.is_finite() && ring.1.is_finite() && ring.1 > 0.0) {
                return Err(format!(
                    "rings[{i}]: author a finite centre and a positive radius"
                ));
            }
        }
        match (self.rings.windows(2)).position(|pair| pair[0].0.distance(pair[1].0) <= WELD_M) {
            Some(i) => Err(format!("rings[{i}] and the next share one centre")),
            None => Ok(()),
        }
    }

    /// The unit direction of its `i`-th length.
    fn axis(&self, i: usize) -> DVec3 {
        (self.rings[i + 1].0 - self.rings[i].0).normalize()
    }

    /// The plane its last length ends on, square to it.
    fn end(&self) -> Plane {
        let normal = self.axis(self.rings.len() - 2);
        (normal, normal.dot(self.rings[self.rings.len() - 1].0))
    }

    /// The line its fibres follow, foot to tip, as the element states it.
    fn grain(&self) -> [f32; 3] {
        canon3((self.rings[self.rings.len() - 1].0 - self.rings[0].0).normalize())
    }

    /// The centres its `i`-th length runs between, less its foot, which lies in its bearer.
    fn clear(&self, i: usize) -> impl Iterator<Item = DVec3> + Clone {
        self.rings[i.max(1)..=i + 1].iter().map(|ring| ring.0)
    }

    /// Its lengths, foot first, each cut on the planes it shares with its neighbours; the first on
    /// `foot`, outward from it, where its bearer's plane is known before its solids are. Refuses a
    /// bend of a right angle or more, whose halving plane would cut a spike, and a first length that
    /// does not pass `foot`.
    fn lengths(&self, foot: Option<Plane>) -> Result<Vec<Polyhedron>, String> {
        let last = self.rings.len() - 2;
        let mut basis = plane_basis(self.axis(0));
        let mut start = foot;
        let mut lengths = Vec::with_capacity(last + 1);
        for i in 0..=last {
            let (near, far, axis) = (self.rings[i], self.rings[i + 1], self.axis(i));
            let slope = (far.1 - near.1) / near.0.distance(far.0);
            let end = if i == last {
                self.end()
            } else {
                let next = self.axis(i + 1);
                if axis.dot(next) <= 0.0 {
                    return Err(format!(
                        "at rings[{}] it turns by a right angle or more: ease the turn over more \
                         sections",
                        i + 1
                    ));
                }
                let normal = (axis + next).normalize();
                (normal, normal.dot(far.0))
            };
            let near = match start {
                Some((normal, _)) => near.past(-axis, normal, -slope)?,
                None => near,
            };
            let whole = frustum(near, far.past(axis, end.0, slope)?, basis);
            let cut = (start.into_iter().chain([end]))
                .try_fold(whole, |solid, (normal, offset)| solid.clip(normal, offset))
                .ok_or_else(|| {
                    format!(
                        "nothing is left of its length from rings[{i}] between the planes it ends \
                         on: set the next section further out"
                    )
                })?;
            lengths.push(cut);
            if i < last {
                basis = turned(basis, axis, self.axis(i + 1));
                start = Some(back(end));
            }
        }
        Ok(lengths)
    }

    /// The plane midway between this arm of a fork and `other`, outward from this one: through the
    /// middle of their feet, square to the line between the points as far out on each one's first
    /// length as the shorter runs.
    fn parting(&self, other: &Self) -> Plane {
        let [a, b] = [self, other].map(|limb| limb.rings[0].0);
        let run = [self, other]
            .map(|limb| limb.rings[0].0.distance(limb.rings[1].0))
            .into_iter()
            .fold(f64::INFINITY, f64::min);
        let normal = ((b + other.axis(0) * run) - (a + self.axis(0) * run)).normalize();
        (normal, normal.dot((a + b) * 0.5))
    }
}

impl Patch {
    /// Refuses a patch with no triangle, and a triangle of corners it does not have.
    fn check(&self) -> Result<(), String> {
        if self.triangles.is_empty() {
            return Err("triangles: draw one or more".into());
        }
        let held = |triangle: &[usize; 3]| triangle.iter().all(|&v| v < self.corners.len());
        match self.triangles.iter().position(|triangle| !held(triangle)) {
            Some(k) => Err(format!("triangles[{k}]: name three of its corners")),
            None => Ok(()),
        }
    }

    /// Its triangles' corners, m.
    fn faces(&self) -> impl Iterator<Item = [DVec3; 3]> {
        (self.triangles.iter()).map(|triangle| triangle.map(|v| self.corners[v].0))
    }
}

impl Dressing {
    /// What its drawing costs near and far, in triangles, and the gap between the two, for the bake to
    /// print. A kite is two triangles.
    pub fn drawn(&self) -> String {
        let Crown::Twigs {
            gap_m,
            near,
            far,
            kites,
            ..
        } = &self.crown;
        let twigs = 2 * kites.len();
        let near: Vec<&DrawnPatch> = near.iter().map(|limb| &limb.wood).collect();
        let wood = |patches: &[&DrawnPatch]| -> usize {
            patches.iter().map(|patch| patch.triangles.len()).sum()
        };
        let far = wood(&far.iter().collect::<Vec<_>>());
        let most = (near.iter())
            .max_by_key(|patch| patch.triangles.len())
            .map_or_else(String::new, |patch| {
                format!(", {} on {}", patch.triangles.len(), patch.limb)
            });
        format!(
            "drawn near in {} triangles ({twigs} of twigs, {} of wood{most}), far in {} ({} of \
             wood), a gap of {gap_m} m",
            twigs + wood(&near),
            wood(&near),
            twigs + far,
            far,
        )
    }
}

/// The distance from `p` to the triangle `[a, b, c]`, m; NaN for one with no area.
fn off([a, b, c]: [DVec3; 3], p: DVec3) -> f64 {
    let sides = [(a, b), (b, c), (c, a)];
    let normal = (b - a).cross(c - a);
    if (sides.iter()).all(|&(from, to)| (to - from).cross(p - from).dot(normal) >= 0.0) {
        return (p - a).dot(normal).abs() / normal.length();
    }
    sides
        .map(|(from, to)| {
            let along = to - from;
            let share = (p - from).dot(along) / along.length_squared();
            p.distance(from + along * share.clamp(0.0, 1.0))
        })
        .into_iter()
        .fold(f64::INFINITY, f64::min)
}

/// The distance within which [`GAP_SHARE`] of the area of `faces` lies from `others`, m, read at the
/// middles of its triangles' sides.
fn strayed(faces: impl Iterator<Item = [DVec3; 3]>, others: &[[DVec3; 3]]) -> f64 {
    let mut parts: Vec<(f64, f64)> = faces
        .flat_map(|[a, b, c]| {
            let area = (b - a).cross(c - a).length();
            [(a, b), (b, c), (c, a)].map(|(from, to)| (from.midpoint(to), area))
        })
        .map(|(at, area)| {
            let nearest = (others.iter()).map(|&face| off(face, at));
            (nearest.fold(f64::INFINITY, f64::min), area)
        })
        .collect();
    parts.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut left = GAP_SHARE * parts.iter().map(|part| part.1).sum::<f64>();
    (parts.iter())
        .find(|part| {
            left -= part.1;
            left <= 0.0
        })
        .map_or(0.0, |part| part.0)
}

/// `length`, whose axis runs through the points `clear`, cut clear of the convex `body` by the plane
/// of the one face of it that leaves most, of those every point lies in front of; `None` where
/// there is none.
fn clear_of(
    length: &Polyhedron,
    clear: impl Iterator<Item = DVec3> + Clone,
    body: &Polyhedron,
) -> Option<Polyhedron> {
    (body.faces.iter())
        .filter(|face| (clear.clone()).all(|p| face.normal.dot(p) > face.offset))
        .filter_map(|face| length.clip(-face.normal, -face.offset))
        .max_by(|a, b| a.volume().total_cmp(&b.volume()))
}

/// The area `a`'s faces lie against `b`'s over, m², as [`contact::joints`] reads it.
fn shared(a: &[Polyhedron], b: &[Polyhedron]) -> f64 {
    (a.iter())
        .flat_map(|one| b.iter().map(move |other| [one.clone(), other.clone()]))
        .flat_map(|pair| contact::joints(&pair))
        .map(|joint| joint.area)
        .sum()
}

/// The point of `lengths` what grows at `foot` hangs from: of each, the first point
/// [`SEAT_M`] inside on the way from `foot` to its middle; of these the nearest to `foot`.
fn seat(lengths: &[Polyhedron], foot: DVec3) -> DVec3 {
    lengths
        .iter()
        .map(|length| {
            let middle = length.centroid();
            let share = length.faces.iter().fold(0.0, |share: f64, face| {
                let out = face.normal.dot(foot) - face.offset + SEAT_M;
                if out > 0.0 {
                    share.max(out / face.normal.dot(foot - middle))
                } else {
                    share
                }
            });
            foot + (middle - foot) * share
        })
        .min_by(|a, b| a.distance(foot).total_cmp(&b.distance(foot)))
        .expect("a solid limb has a length")
}

impl Tree {
    /// Parse a tree's text, refusing one whose limbs' sections, drawn wood or cut are unusable, a value
    /// with no reason, and two limbs of one name.
    pub fn from_ron(text: &str) -> Result<Self, String> {
        let tree: Self = ron::from_str(text).map_err(|err| err.to_string())?;
        tree.solid_from_m.check("solid_from_m")?;
        tree.bark_foot_srgb.check("bark_foot_srgb")?;
        tree.bark_top_srgb.check("bark_top_srgb")?;
        tree.twig_srgb.check("twig_srgb")?;
        tree.cut.check().map_err(|err| format!("cut: {err}"))?;
        if !tree.foundation_y_m.is_finite() {
            return Err(format!(
                "foundation_y_m {} is not finite",
                tree.foundation_y_m
            ));
        }
        for (k, limb) in tree.limbs.iter().enumerate() {
            limb.check()
                .map_err(|err| format!("limbs[{k}] ({}): {err}", limb.name))?;
            if tree.limbs[..k].iter().any(|other| other.name == limb.name) {
                return Err(format!("limbs[{k}] ({}): its name is taken", limb.name));
            }
        }
        for (shape, patches) in [("near", &tree.near), ("far", &tree.far)] {
            for (k, patch) in patches.iter().enumerate() {
                (patch.check()).map_err(|err| format!("{shape}[{k}] ({}): {err}", patch.limb))?;
            }
        }
        Ok(tree)
    }

    /// Refuses a tree that names no script, and one a script of which, under the repository `root`,
    /// is gone or is no longer the one that grew it: the shape would then answer to nothing in the
    /// repository. A script's fits may differ in their last digits between machines, so the tree is
    /// never grown again to compare.
    pub fn check_grown(&self, root: &Path) -> Result<(), String> {
        if self.grown_by.is_empty() {
            return Err("grown_by: name each script that grew it, with its sha256".into());
        }
        for (script, grown) in &self.grown_by {
            let bytes = std::fs::read(root.join(script))
                .map_err(|err| format!("grown_by: {script} cannot be read: {err}"))?;
            let now: String = (Sha256::digest(&bytes).iter())
                .map(|byte| format!("{byte:02x}"))
                .collect();
            if now != *grown {
                return Err(format!(
                    "grown_by: {script} has changed since it grew this tree (sha256 {now} now, \
                     {grown} then): grow the tree again"
                ));
            }
        }
        Ok(())
    }

    /// The tree as a construction, its pieces in the limbs' order, and its dressing. Refuses a limb
    /// no limb before it bears, a solid one on a bearer too thin to be solid or whose foot stands
    /// off it, a bend of a right angle or more, limbs that cross, a union too small to stand for a
    /// limb's own section, a kite or drawn wood of no limb, a solid limb the near wood leaves out or
    /// draws twice, and an attachment kind the shared list does not hold.
    pub fn resolve(&self) -> Result<(Construction, Dressing), String> {
        let bearers = self.bearers()?;
        let mut solids = (self.limbs.iter().enumerate())
            .map(|(k, limb)| {
                self.lay(limb, bearers[k])
                    .map_err(|err| format!("limbs[{k}] ({}): {err}", limb.name))
            })
            .collect::<Result<Vec<_>, String>>()?;
        self.part_arms(&mut solids)?;
        self.clear_sides(&bearers, &mut solids)?;
        self.check_unions(&bearers, &solids)?;
        let pieces = self.pieces(&solids)?;
        spec::check_disjoint(&pieces)?;
        let joins = self.joins(&bearers, &solids);
        spec::check_holds(&self.foundation_attachment, &joins)?;
        let dressing = self.dressing(&bearers, &solids, &pieces)?;
        let construction = Construction {
            id: self.id.clone(),
            foundation_y: self.foundation_y_m,
            foundation_attachment: self.foundation_attachment.clone(),
            pieces,
            joins,
        };
        Ok((construction, dressing))
    }

    /// Whether `limb` is thick enough at its foot to be solid.
    fn solid(&self, limb: &Limb) -> bool {
        2.0 * limb.rings[0].1 >= self.solid_from_m.0
    }

    /// Per limb, the index of the one that bears it, `None` on the ground. What bears a solid limb,
    /// and what stands on the ground, is solid itself.
    fn bearers(&self) -> Result<Vec<Option<usize>>, String> {
        let bearer = |k: usize, limb: &Limb| {
            let thin = format!("under solid_from_m, {} m, at its foot", self.solid_from_m.0);
            let name = match &limb.on {
                On::Ground if self.solid(limb) => return Ok(None),
                On::Ground => return Err(format!("it stands on the ground and is {thin}")),
                On::Side(name) | On::End(name) => name,
            };
            let b = (self.limbs[..k].iter().position(|other| other.name == *name)).ok_or_else(
                || format!("on: no limb before it is named {name:?}; list each after its bearer"),
            )?;
            if self.solid(limb) && !self.solid(&self.limbs[b]) {
                return Err(format!("it is solid, and its bearer {name} is {thin}"));
            }
            Ok(Some(b))
        };
        (self.limbs.iter().enumerate())
            .map(|(k, limb)| {
                bearer(k, limb).map_err(|err| format!("limbs[{k}] ({}): {err}", limb.name))
            })
            .collect()
    }

    /// `limb`'s lengths before they are cut clear of any other limb's but the end or the ground it
    /// stands on; none where it is not solid.
    fn lay(&self, limb: &Limb, bearer: Option<usize>) -> Result<Vec<Polyhedron>, String> {
        if !self.solid(limb) {
            return Ok(Vec::new());
        }
        let ground = (DVec3::Y, self.foundation_y_m);
        // The plane it stands on, facing up the limb, and how far off it its foot may lie.
        let stand = match (&limb.on, bearer) {
            (On::Ground, _) => Some((ground, PLANE_M)),
            (On::End(_), Some(b)) => Some((self.limbs[b].end(), f64::INFINITY)),
            _ => None,
        };
        if let Some(((normal, offset), behind)) = stand {
            let [foot, next] = [0, 1].map(|i| normal.dot(limb.rings[i].0) - offset);
            if foot > PLANE_M || foot < -behind || next <= 0.0 {
                return Err(
                    "it does not stand on what bears it: set its first section on the foundation \
                     plane, or on or inside its bearer's end, and its next one past that"
                        .into(),
                );
            }
        }
        limb.lengths(stand.map(|(plane, _)| back(plane)))
    }

    /// Cut every two arms of one fork whose lengths meet on the plane midway between them. Refuses
    /// arms that cross it where they meet.
    fn part_arms(&self, solids: &mut [Vec<Polyhedron>]) -> Result<(), String> {
        for b in 0..self.limbs.len() {
            for a in 0..b {
                let (one, other) = (&self.limbs[a], &self.limbs[b]);
                if !matches!(one.on, On::End(_)) || one.on != other.on {
                    continue;
                }
                let plane = one.parting(other);
                let behind = |limb: &Limb, i: usize, (normal, offset): Plane| {
                    limb.clear(i).all(|p| normal.dot(p) < offset)
                };
                for i in 0..solids[a].len() {
                    for j in 0..solids[b].len() {
                        if !solids[a][i].meets(&solids[b][j]) {
                            continue;
                        }
                        let (near, far) = (plane, back(plane));
                        let parted = (behind(one, i, near) && behind(other, j, far))
                            .then(|| {
                                let left = solids[a][i].clip(near.0, near.1)?;
                                Some((left, solids[b][j].clip(far.0, far.1)?))
                            })
                            .flatten();
                        let Some((left, right)) = parted else {
                            return Err(format!(
                                "limbs[{b}] ({}) crosses limbs[{a}] ({}), an arm of the same fork: \
                                 spread them",
                                other.name, one.name
                            ));
                        };
                        solids[a][i] = left;
                        solids[b][j] = right;
                    }
                }
            }
        }
        Ok(())
    }

    /// Cut each limb on another's side clear of it ([`clear_of`]), in order, so a bearer is cut
    /// before what it bears. Refuses one whose foot stands off its bearer and one that turns back
    /// into it.
    fn clear_sides(
        &self,
        bearers: &[Option<usize>],
        solids: &mut [Vec<Polyhedron>],
    ) -> Result<(), String> {
        for (k, limb) in self.limbs.iter().enumerate() {
            let (On::Side(name), Some(b)) = (&limb.on, bearers[k]) else {
                continue;
            };
            let (before, rest) = solids.split_at_mut(k);
            let (bearer, lengths) = (&before[b], &mut rest[0]);
            let foot = limb.rings[0].0;
            let holds = |body: &Polyhedron| {
                (body.faces.iter()).all(|face| face.normal.dot(foot) <= face.offset + PLANE_M)
            };
            if !lengths.is_empty() && !bearer.iter().any(holds) {
                return Err(format!(
                    "limbs[{k}] ({}): its foot {foot} stands off {name}: start it inside",
                    limb.name
                ));
            }
            for (i, length) in lengths.iter_mut().enumerate() {
                for body in bearer {
                    if body.meets(length) {
                        *length = clear_of(length, limb.clear(i), body).ok_or_else(|| {
                            format!(
                                "limbs[{k}] ({}): its length from rings[{i}] does not leave {name}: \
                                 set its sections past the foot outside",
                                limb.name
                            )
                        })?;
                    }
                }
            }
        }
        Ok(())
    }

    /// Refuses a limb whose union with its bearer is under [`UNION_SHARE_MIN`] of its section.
    fn check_unions(
        &self,
        bearers: &[Option<usize>],
        solids: &[Vec<Polyhedron>],
    ) -> Result<(), String> {
        for (k, limb) in self.limbs.iter().enumerate() {
            let Some(b) = bearers[k].filter(|_| !solids[k].is_empty()) else {
                continue;
            };
            let radius = limb.rings[0].1;
            let share = shared(&solids[b], &solids[k]) / (PI * radius * radius);
            if share < UNION_SHARE_MIN {
                return Err(format!(
                    "limbs[{k}] ({}): its union with {} is {share:.2} of its own section, under \
                     {UNION_SHARE_MIN}: keep where it leaves its bearer a radius clear of the \
                     bearer's bends and ends",
                    limb.name, self.limbs[b].name
                ));
            }
        }
        Ok(())
    }

    /// Every solid limb's lengths as pieces, in the limbs' order.
    fn pieces(&self, solids: &[Vec<Polyhedron>]) -> Result<Vec<Piece>, String> {
        let mut pieces = Vec::new();
        for (limb, lengths) in self.limbs.iter().zip(solids) {
            if lengths.is_empty() {
                continue;
            }
            let grain = limb.grain();
            let surface_frame = SurfaceFrame::Grain(grain);
            spec::check_frame(&limb.name, surface_frame)?;
            let level = DVec2::new(grain[0].into(), grain[2].into());
            pieces.extend(lengths.iter().enumerate().map(|(i, solid)| Piece {
                name: format!("{}.{i}", limb.name),
                part: limb.name.clone(),
                component: limb.name.clone(),
                material: self.material.clone(),
                surface_frame,
                run: level.try_normalize().unwrap_or(DVec2::X),
                solid: solid.clone(),
                pattern: Pattern::Cells(self.cut.clone()),
            }));
        }
        Ok(pieces)
    }

    /// Each solid limb to its bearer, and each two arms of a fork that touch.
    fn joins(&self, bearers: &[Option<usize>], solids: &[Vec<Polyhedron>]) -> Vec<Join> {
        let join = |a: usize, b: usize| Join {
            parts: (self.limbs[a].name.clone(), self.limbs[b].name.clone()),
            by: self.union.clone(),
        };
        let mut joins = Vec::new();
        for (k, limb) in self.limbs.iter().enumerate() {
            if solids[k].is_empty() {
                continue;
            }
            joins.extend(bearers[k].map(|b| join(b, k)));
            if let On::End(_) = limb.on {
                joins.extend(
                    (0..k)
                        .filter(|&a| {
                            self.limbs[a].on == limb.on && shared(&solids[a], &solids[k]) > 0.0
                        })
                        .map(|a| join(a, k)),
                );
            }
        }
        joins
    }

    /// The place in `limbs` of the one called `name`.
    fn named(&self, name: &str) -> Result<usize, String> {
        (self.limbs.iter().position(|limb| limb.name == name))
            .ok_or_else(|| format!("no limb is named {name:?}"))
    }

    /// How far apart the near and the far shape are to the eye, m: the most any limb of either strays
    /// from the other shape ([`strayed`]), but no more than its own thickness, which is all the eye
    /// misses of a limb the other shape leaves out. Refuses drawn wood of no limb.
    fn gap(&self) -> Result<f64, String> {
        let mut gap: f64 = 0.0;
        for (shape, patches, others) in [
            ("near", &self.near, &self.far),
            ("far", &self.far, &self.near),
        ] {
            let others: Vec<[DVec3; 3]> = others.iter().flat_map(Patch::faces).collect();
            for (k, patch) in patches.iter().enumerate() {
                let limb =
                    (self.named(&patch.limb)).map_err(|err| format!("{shape}[{k}].limb: {err}"))?;
                let thickness = 2.0 * self.limbs[limb].rings[0].1;
                gap = gap.max(strayed(patch.faces(), &others).min(thickness));
            }
        }
        Ok(gap)
    }

    /// The bark, the drawn wood, and the kites; the near wood of each limb and each kite held by the
    /// solid limb that carries it, `pieces` being the solids' lengths.
    fn dressing(
        &self,
        bearers: &[Option<usize>],
        solids: &[Vec<Polyhedron>],
        pieces: &[Piece],
    ) -> Result<Dressing, String> {
        // The point of a solid limb that what grows at `foot` on `limb` hangs from.
        let hung = |mut limb: usize, mut foot: DVec3| {
            while solids[limb].is_empty() {
                foot = self.limbs[limb].rings[0].0;
                limb = bearers[limb]
                    .expect("`bearers` refuses a limb on the ground that is not solid");
            }
            canon3(seat(&solids[limb], foot))
        };
        let kites = (self.kites.iter().enumerate())
            .map(|(k, kite)| {
                let limb =
                    (self.named(&kite.limb)).map_err(|err| format!("kites[{k}].limb: {err}"))?;
                Ok(HungKite {
                    base: hung(limb, kite.foot),
                    corners: kite.corners.map(canon3),
                    uv: kite.uv.map(|at| at.map(canon)),
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        for (k, limb) in self.limbs.iter().enumerate() {
            let patches = (self.near.iter())
                .filter(|patch| patch.limb == limb.name)
                .count();
            if !solids[k].is_empty() && patches != 1 {
                return Err(format!(
                    "limbs[{k}] ({}): it is solid, and {patches} patches of the near wood draw it: \
                     draw it in one, which breaks where the limb does",
                    limb.name
                ));
            }
        }
        let drawn = |patch: &Patch| DrawnPatch {
            limb: patch.limb.clone(),
            corners: (patch.corners.iter())
                .map(|&Corner(at, normal, uv)| (canon3(at), canon3(normal), uv.map(canon)))
                .collect(),
            triangles: patch.triangles.clone(),
        };
        let sites = |piece: &Piece| -> Vec<[f32; 3]> {
            (fracture::sited_cells(piece, &self.id, &self.cut).into_iter())
                .map(|(site, _)| canon3(site))
                .collect()
        };
        let gap_m = canon(self.gap()?);
        let near = (self.near.iter())
            .map(|patch| {
                let limb = self.named(&patch.limb)?;
                let held = if solids[limb].is_empty() {
                    Held::Hung(hung(limb, self.limbs[limb].rings[0].0))
                } else {
                    let lengths = pieces.iter().filter(|piece| piece.component == patch.limb);
                    Held::Cut(lengths.map(sites).collect())
                };
                Ok(HeldPatch {
                    held,
                    wood: drawn(patch),
                })
            })
            .collect::<Result<_, String>>()?;
        Ok(Dressing {
            skin: None,
            crown: Crown::Twigs {
                bark: self.bark.clone(),
                bark_foot_srgb: self.bark_foot_srgb.clone(),
                bark_top_srgb: self.bark_top_srgb.clone(),
                picture: self.twigs.clone(),
                srgb: self.twig_srgb.clone(),
                gap_m,
                stretch: canon(self.cut.stretch.0),
                near,
                far: self.far.iter().map(drawn).collect(),
                kites,
            },
        })
    }
}

#[cfg(test)]
pub(super) mod tests;
