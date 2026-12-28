//! The bake's construction data, read by the bake only; the game never sees it. Three authored
//! forms resolve to one [`Construction`], the common cutter's input:
//!
//! - `tools/constructions/<id>.building.ron`, a [`super::building::Building`]: walls, members and
//!   roofs, laid out and fitted to each other.
//! - `tools/constructions/<id>.pieces.ron`, a [`ConstructionSpec`]: convex pieces stated
//!   outright.
//! - `tools/constructions/<id>.tree.ron`, a [`super::tree::Tree`]: a grown tree's limbs
//!   ([`super::tree`]), the one form whose dressing the bake writes too.
//!
//! A piece names its material (a key of `assets/materials/materials.ron`), its surface frame, its
//! run, its component and its cut [`Pattern`], and the joins name the attachment kind between
//! components (`assets/materials/attachments.ron`). A `.pieces.ron` states each outright. In a
//! building the frame and the run follow from the part's cut and the way it is laid, and the
//! components from what giving way leaves joined.

use glam::{DVec2, DVec3};
use overmatch::construction::attachments::Attachments;
use overmatch::construction::schema::{self, SurfaceFrame};
use serde::{Deserialize, Serialize};

use super::fracture::{Pattern, Planar};
use super::geom::Polyhedron;

/// A cut parameter and its job, authored `(value, Taste("…"))` or `(value, Resolution("…"))`: how
/// a break looks or how finely the laws resolve it. A strength claim does not parse here; that
/// belongs to a material's row.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct Choice<T>(pub T, pub Job);

/// What a [`Choice`] does, with its non-blank reason.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub enum Job {
    /// A look; names the effect.
    Taste(String),
    /// How finely or stably a law reads the result; gives the cost or stability reason.
    Resolution(String),
    /// A test's inline data; refused in a shipped spec ([`Shipped`]).
    #[cfg(test)]
    Fixture(String),
}

#[cfg(test)]
thread_local! {
    static SHIPPED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// While held, specs read on this thread are shipped files, whose `Fixture` labels are refused in
/// the test build as in every other: [`super::read_spec`] holds one.
pub(super) struct Shipped {
    #[cfg(test)]
    was: bool,
}

impl Shipped {
    pub(super) fn enter() -> Self {
        Self {
            #[cfg(test)]
            was: SHIPPED.replace(true),
        }
    }
}

#[cfg(test)]
impl Drop for Shipped {
    fn drop(&mut self) {
        SHIPPED.set(self.was);
    }
}

impl<T> Choice<T> {
    /// Refuses a blank reason, and a fixture's in a shipped spec, naming `field`.
    pub fn check(&self, field: &str) -> Result<(), String> {
        let note = match &self.1 {
            Job::Taste(note) | Job::Resolution(note) => note,
            #[cfg(test)]
            Job::Fixture(_) if SHIPPED.get() => {
                return Err(format!(
                    "{field}: Fixture is a test's label; a shipped spec names its Taste or \
                     Resolution"
                ));
            }
            #[cfg(test)]
            Job::Fixture(note) => note,
        };
        if note.trim().is_empty() {
            return Err(format!("{field}: its Taste or Resolution names no reason"));
        }
        Ok(())
    }
}

/// One construction as the cutter reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct Construction {
    pub id: String,
    /// The foundation plane's height, m: every downward chunk face on it is an anchor.
    pub foundation_y: f64,
    /// The attachment kind holding every anchor.
    pub foundation_attachment: String,
    /// In emission order: the written elements' order.
    pub pieces: Vec<Piece>,
    pub joins: Vec<Join>,
}

/// One piece: a written element, cut by its pattern into the chunks that tile it.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    /// Unique within the construction; seeds its cut's draws.
    pub name: String,
    pub part: String,
    /// The component it is part of: chunks inside one hold by their material's seam.
    pub component: String,
    /// A key of `assets/materials/materials.ron`.
    pub material: String,
    pub surface_frame: SurfaceFrame,
    /// What the bake writes as [`overmatch::construction::schema::Element::run`].
    pub run: DVec2,
    pub solid: Polyhedron,
    pub pattern: Pattern,
}

/// What holds every joint between an element of one of `parts` and an element of the other (in
/// either order) where the two lie in different components: the attachment kind `by` names
/// (`assets/materials/attachments.ron`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Join {
    pub parts: (String, String),
    pub by: String,
}

impl Join {
    /// Whether this join holds the pair of part names `(a, b)`, in either order.
    pub fn joins(&self, (a, b): (&str, &str)) -> bool {
        (self.parts.0 == a && self.parts.1 == b) || (self.parts.0 == b && self.parts.1 == a)
    }
}

/// Refuses an anchor or join kind the shared list does not hold and a pair of part names joined twice.
pub(super) fn check_holds(foundation_attachment: &str, joins: &[Join]) -> Result<(), String> {
    Attachments::shipped_static()
        .holds_anchor(foundation_attachment)
        .map_err(|err| format!("foundation_attachment: {err}"))?;
    for (k, join) in joins.iter().enumerate() {
        if join.parts.0.trim().is_empty() || join.parts.1.trim().is_empty() {
            return Err(format!("joins[{k}].parts: author two non-blank part names"));
        }
        if joins[..k]
            .iter()
            .any(|other| other.joins((&join.parts.0, &join.parts.1)))
        {
            return Err(format!("the join of {:?} is stated twice", join.parts));
        }
        Attachments::shipped_static()
            .holds(&join.by)
            .map_err(|err| format!("the join of {:?}, by: {err}", join.parts))?;
    }
    Ok(())
}

/// The first piece whose interior meets an earlier one's (at the clip's weld resolution), and that
/// one: each form refuses the pair, since a chunk's mass and the contact search's joints count each
/// volume and each interface once. Shared faces, edges and corners are allowed.
pub(super) fn overlapping(pieces: &[Piece]) -> Option<(usize, usize)> {
    (pieces.iter().enumerate()).find_map(|(k, piece)| {
        (pieces[..k].iter())
            .position(|other| other.solid.meets(&piece.solid))
            .map(|j| (k, j))
    })
}

/// `tools/constructions/<id>.pieces.ron`: convex pieces stated outright, authored
/// `Construction(..)`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename = "Construction", deny_unknown_fields)]
pub struct ConstructionSpec {
    pub id: String,
    pub foundation_y_m: f64,
    pub foundation_attachment: String,
    pub pieces: Vec<PieceSpec>,
    pub joins: Vec<Join>,
}

/// One authored convex piece ([`Piece`]).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PieceSpec {
    pub name: String,
    pub part: String,
    pub component: String,
    pub material: String,
    pub surface_frame: SurfaceFrame,
    /// [`Piece::run`].
    pub run: DVec2,
    /// Construction frame, m.
    pub corners: Vec<DVec3>,
    /// Corner indices, counter-clockwise seen from outside; together a closed convex solid.
    pub faces: Vec<Vec<usize>>,
    pub pattern: Pattern,
}

/// How far a piece's run may lean along its planar cut's depth, as the cosine between them
/// (Resolution, for the reason `fracture::UNIT` gives).
pub(super) const SQUARE: f64 = 1.0e-9;

impl ConstructionSpec {
    /// Parse a construction's text and resolve it, refusing what [`Self::resolve`] refuses.
    pub fn from_ron(text: &str) -> Result<Construction, String> {
        ron::from_str::<Self>(text)
            .map_err(|err| err.to_string())?
            .resolve()
    }

    /// The construction its pieces state, refusing a piece whose name repeats, whose index leaves
    /// its corners, whose solid is no closed convex cell at `tolerance` m ([`Polyhedron::certify`]),
    /// whose frame, run or pattern is unusable or whose run is not square to its planar cut's
    /// depth, overlapping interiors (at the clip's weld resolution), and an attachment kind the
    /// shared list does not hold. Shared boundaries are allowed.
    pub fn resolve(self) -> Result<Construction, String> {
        check_holds(&self.foundation_attachment, &self.joins)?;
        if !self.foundation_y_m.is_finite() {
            return Err(format!(
                "foundation_y_m {} is not finite",
                self.foundation_y_m
            ));
        }
        let mut pieces = Vec::with_capacity(self.pieces.len());
        for (k, piece) in self.pieces.into_iter().enumerate() {
            let what = format!("pieces[{k}] ({})", piece.name);
            if pieces.iter().any(|other: &Piece| other.name == piece.name) {
                return Err(format!("{what}: its name is taken"));
            }
            if piece.part.trim().is_empty() {
                return Err(format!("{what}.part: author a non-blank part name"));
            }
            if !piece.surface_frame.is_valid() {
                return Err(format!(
                    "{what}.surface_frame: author Upright or a finite unit Grain direction"
                ));
            }
            let [x, z] = super::written_run(piece.run);
            if !schema::is_unit(glam::Vec3::new(x, 0.0, z)) {
                return Err(format!(
                    "{what}.run {}: author a unit direction in plan, (x, z)",
                    piece.run
                ));
            }
            piece
                .pattern
                .check()
                .map_err(|err| format!("{what}.pattern: {err}"))?;
            if let Pattern::Planar(Planar { depth, .. }) = piece.pattern
                && DVec3::new(piece.run.x, 0.0, piece.run.y).dot(depth).abs() > SQUARE
            {
                return Err(format!(
                    "{what}.run {}: it leans along the depth {depth} its Planar cut runs through; \
                     author the run square to that depth, the way the element is laid",
                    piece.run
                ));
            }
            if piece
                .faces
                .iter()
                .flatten()
                .any(|&i| i >= piece.corners.len())
            {
                return Err(format!("{what}: a face names a corner past corners"));
            }
            let solid = Polyhedron::from_faces(piece.corners, piece.faces);
            solid
                .certify(super::PLANE_M)
                .map_err(|err| format!("{what}: no closed convex solid ({err})"))?;
            pieces.push(Piece {
                name: piece.name,
                part: piece.part,
                component: piece.component,
                material: piece.material,
                surface_frame: piece.surface_frame,
                run: piece.run,
                solid,
                pattern: piece.pattern,
            });
        }
        if let Some((k, j)) = overlapping(&pieces) {
            return Err(format!(
                "pieces[{k}] ({}) overlaps pieces[{j}] ({}): author disjoint interiors; shared \
                 boundaries are allowed",
                pieces[k].name, pieces[j].name
            ));
        }
        Ok(Construction {
            id: self.id,
            foundation_y: self.foundation_y_m,
            foundation_attachment: self.foundation_attachment,
            pieces,
            joins: self.joins,
        })
    }
}
