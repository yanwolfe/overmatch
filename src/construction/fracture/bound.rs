//! The game's building model (game state only): what a standing cell returns to a body that
//! presses it. Bonds hold up to a force and let go after a work, so a cell answers with at most
//! `F` ([`Price::force`]) until the bodies pressing it have done `W` on it ([`Standing::work`]);
//! its bonds are then spent and it is loose rubble. Nothing here predicts a path: the cells are the
//! ones the narrow phase found pressed, with their members' runs ([`Standing::blocks`]). The design
//! narrative is `.agents/scratch/strength-limited-contact-design-2026-11-21.md`, "As built".
//!
//! Pure functions of one structure's state ([`Standing`]); `breakage::bounded` hands the
//! result to the solver's contacts and frees what gave.

use bevy::math::DVec3;

use super::bondsolve::{JointStrength, joint_normal, pair_friction};
use super::{Block, Grain, Rows, Side, State, Structure};

/// A neighbour is behind a cell along a push when the push closes their joint more than it
/// slides along it. DERIVED: cos 45°, where the two modes of one rigid translation are equal.
const BEHIND: f64 = std::f64::consts::FRAC_1_SQRT_2;

/// Resolution: sideways directions within about 8 degrees (cos) are priced as one side to shed
/// through, since each side priced costs a plug and a boundary sum. The faces of one wall plane
/// differ by rounding only, far inside it; the angle itself is not measured.
const SAME_SIDE: f64 = 0.99;

/// Resolution: the most sine of the angle between a seam's normal and its member's grain that
/// reads as a section ([`section`]). The bake writes a cut's normal to a millionth of a unit
/// (`tools/src/construction.rs`, `canon`), so a cut square to its grain reads at most about 1e-6
/// rad off it (DERIVED: half a millionth on each of three components); this holds that a hundred
/// times over and reads a seam a degree off as oblique.
const SECTION_TILT: f64 = 1e-4;

/// One joint as the chunk on one of its sides meets it.
struct Face {
    joint: usize,
    /// The chunk across; none across a ground joint.
    across: Option<usize>,
    /// Unit, toward this side's chunk.
    toward: DVec3,
}

/// What one joint holds by, whatever its state.
struct Bond {
    /// m².
    area: f64,
    friction: f64,
    /// Its strength intact, then cracked.
    strength: [JointStrength; 2],
    /// A seam's fracture and shear energies, J/m²; none for a rest.
    energy: Option<[f64; 2]>,
    /// Whether it is a section ([`section`]).
    section: bool,
}

/// Joint `j` of `structure` as its side `c` meets it.
fn face(structure: &Structure, j: usize, c: usize) -> Face {
    let joint = &structure.joints[j];
    let toward_a = joint_normal(structure, joint);
    Face {
        joint: j,
        across: joint.across(c),
        toward: if joint.a == c { toward_a } else { -toward_a },
    }
}

/// What joint `j` of `structure` holds by.
fn bond(structure: &Structure, j: usize) -> Bond {
    let joint = &structure.joints[j];
    Bond {
        area: f64::from(joint.area),
        friction: pair_friction(structure, joint),
        strength: [false, true].map(|cracked| JointStrength::of(structure, joint, cracked)),
        energy: (joint.seam()).map(|seam| [seam.fracture_energy, seam.shear.energy].map(f64::from)),
        section: section(structure, j),
    }
}

/// Whether joint `j` of `structure` is a section: a seam inside one element whose normal is the
/// grain its chunks are laid along. Bending parts a section long before a plug could slide off it,
/// so the block law moves a member's run whole ([`Standing::joins`]), and the kernel, which bends
/// it (`parts::Kernel::hold`), is a section's only asker.
fn section(structure: &Structure, j: usize) -> bool {
    let joint = &structure.joints[j];
    match (joint.b, structure.chunks[joint.a].material.grain) {
        (Side::Chunk(b), Grain::Laid { axis, .. }) => {
            joint.seam().is_some()
                && structure.part_of[joint.a] == structure.part_of[b]
                && (joint_normal(structure, joint).cross(axis.as_dvec3())).length() <= SECTION_TILT
        }
        // The ground, and matter alike every way, have no section.
        (Side::Ground, _) | (_, Grain::None) => false,
        (_, Grain::Unlaid(_)) => {
            panic!("a construction's chunks are laid by their elements at load (`Material::laid`)")
        }
    }
}

/// A structure with its joints' facts, which only [`Built::new`] and [`Built::sited`] derive: the
/// table a pricing reads is its structure's. A baked joint's facts are its kind's, which neither
/// state nor site changes: its chunks keep their side of its plane on a site, a footed chunk's part
/// lying inside its whole chunk.
pub(crate) struct Built {
    structure: Structure,
    /// Per chunk, where its baked joints' faces start in `faces`; their count last.
    first: std::sync::Arc<[usize]>,
    /// Each chunk's baked joints as it meets them, in its incident joints' order, then each seam
    /// foot's, the last of its chunk's faces.
    faces: Rows<Face>,
    /// Per joint, what it holds by.
    bonds: Rows<Bond>,
}

impl Built {
    pub(crate) fn new(structure: Structure) -> Self {
        let baked = structure.joints.baked();
        let mut first = Vec::with_capacity(structure.chunks.len() + 1);
        let mut faces = Vec::with_capacity(2 * baked.len());
        let incident = super::incident(structure.chunks.len(), baked.iter());
        for (c, incident) in incident.iter().enumerate() {
            first.push(faces.len());
            faces.extend(incident.iter().map(|&j| face(&structure, j, c)));
        }
        first.push(faces.len());
        let bonds: Vec<Bond> = (0..baked.len()).map(|j| bond(&structure, j)).collect();
        Self::with_feet(structure, first.into(), &faces.into(), &bonds.into())
    }

    /// The same kind on a site whose ground makes `ground` of it ([`Structure::sited`]): the
    /// kind's rows and their facts are shared, the seam feet's facts the site's.
    pub(crate) fn sited(&self, ground: super::Ground) -> Self {
        let structure = self.structure.sited(ground);
        Self::with_feet(structure, self.first.clone(), &self.faces, &self.bonds)
    }

    /// `structure` with its kind's facts, `first`, `faces` and `bonds`, and its seam feet's own.
    fn with_feet(
        structure: Structure,
        first: std::sync::Arc<[usize]>,
        faces: &Rows<Face>,
        bonds: &Rows<Bond>,
    ) -> Self {
        let feet = structure.joints.baked().len()..structure.joints.len();
        Self {
            faces: faces.with_own(
                (feet.clone())
                    .map(|j| face(&structure, j, structure.joints[j].a))
                    .collect(),
            ),
            bonds: bonds.with_own(feet.map(|j| bond(&structure, j)).collect()),
            first,
            structure,
        }
    }

    /// The faces of chunk `c`, each with its number.
    fn faces(&self, c: usize) -> impl Iterator<Item = (usize, &Face)> {
        let baked = &self.faces.baked()[self.first[c]..self.first[c + 1]];
        let foot = self.structure.foot(c).map(|j| {
            let f = self.faces.baked().len() + j - self.bonds.baked().len();
            (f, &self.faces[f])
        });
        (self.first[c]..).zip(baked).chain(foot)
    }

    /// Whether joint `j` is a section ([`section`]).
    pub(crate) fn section(&self, j: usize) -> bool {
        self.bonds[j].section
    }

    /// The number the record gives law joint `j` (`breakage::RecordJoint`).
    pub(crate) fn wire(&self, j: usize) -> u16 {
        let baked = self.structure.joints.baked().len();
        let wire = if j < baked {
            j
        } else {
            baked + self.structure.joints[j].a
        };
        u16::try_from(wire).expect("`Layout::of` refuses a kind whose record joints pass 16 bits")
    }

    /// The same rows where the soil holds whole the chunks `buried` marks ([`Structure::burying`]).
    #[cfg(test)]
    pub(crate) fn burying(&self, buried: &[bool]) -> Self {
        self.sited(super::Ground::burying(buried))
    }
}

impl std::ops::Deref for Built {
    type Target = Structure;

    fn deref(&self) -> &Structure {
        &self.structure
    }
}

/// The facts are a function of the structure.
impl PartialEq for Built {
    fn eq(&self, other: &Self) -> bool {
        self.structure == other.structure
    }
}

impl std::fmt::Debug for Built {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.structure.fmt(f)
    }
}

/// The matter one way of giving moves, as its force was summed.
#[derive(Default)]
struct Plug {
    /// Ordered once walked ([`Standing::parting`]).
    cells: Vec<usize>,
    /// Its boundary: indices into its structure's faces ([`Built`]), in the order its force
    /// summed them.
    faces: Vec<usize>,
    /// The way it leaves: unit once walked, zero before.
    slide: DVec3,
}

/// One worker's reusable walk storage. DERIVED: once marks cover an owner's chunks, a walk
/// costs its plug; it clears every mark it sets, even on a grounded exit. Borrowed only around
/// pricing that dispatches nothing; a waiting pool thread runs other tasks.
#[derive(Default)]
pub(crate) struct Scratch {
    /// Per chunk: in the plug being walked. All false between walks.
    inside: Vec<bool>,
    open: Vec<usize>,
    /// The plug walked last.
    walked: Plug,
    /// The shear-out candidate, kept while sideways candidates are walked.
    through: Plug,
    /// The side of least force a shed has found so far.
    least: Plug,
    sides: Vec<DVec3>,
}

impl Scratch {
    /// The ordered plug left by a priced way, until that way is priced again or a giving starts
    /// ([`Self::opens`]).
    pub(crate) fn leaves(&self, way: Way) -> &[usize] {
        let leaves = match way {
            Way::ShearOut => &self.through.cells,
            Way::Shed => &self.least.cells,
        };
        assert!(
            !leaves.is_empty(),
            "a priced way's plug holds its pressed cells, and `blocks` yields no empty block"
        );
        leaves
    }

    /// Starts a giving to `push`, forgetting the last one's plugs: whether any way is open, which
    /// none is when the push leans no normal impulse its way.
    fn opens(&mut self, push: Push) -> bool {
        self.through.cells.clear();
        self.least.cells.clear();
        push.lean > 0.0
    }

    fn given(&self, way: Way, push: Push, price: Price) -> Yield {
        Yield {
            way,
            push,
            price,
            leaves: self.leaves(way).to_vec(),
        }
    }
}

/// What one way of giving holds, N, and the work it takes before it lets go, J.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Price {
    pub force: f64,
    pub work: f64,
}

impl Price {
    /// Whether bonds that have taken `taken` J are spent: the work has reached theirs. The
    /// remainder rounding leaves: the design narrative, "What rounding leaves".
    pub(crate) fn spent(&self, taken: f64) -> bool {
        taken >= self.work
    }

    /// The work the bonds still take, J, having taken `taken`.
    pub(crate) fn left(&self, taken: f64) -> f64 {
        (self.work - taken).max(0.0)
    }
}

/// The work the bonds of `cells` have taken, J, `work` their structure's per chunk
/// ([`Standing::work`]). Work is one scalar per cell, whoever did it and along whichever way:
/// every way a block gives is charged with all of it, so a way may part on work done along
/// another, or by another body. That is a simplification; its measured cost is in the design
/// narrative (the module doc).
pub(crate) fn taken(work: &[f64], cells: &[usize]) -> f64 {
    cells.iter().map(|&c| work[c]).sum()
}

/// The give cells priced at `price` have left, m, their bonds having taken `taken` J: the
/// distance over which they still return their strength.
fn give_left(price: Price, taken: f64) -> f64 {
    price.left(taken) / price.force
}

/// Whether a belt closing at `closing` m/s on cells priced at `price` crosses the give they have
/// left ([`give_left`]) within a step of `dt` s, if it keeps that speed. Cells that hold nothing
/// have no give to cross. A belt's force is staged before the step, so its start speed is the
/// only one its bound can read; a solver point's work is bounded inside the solve
/// (`avian_ext::reaction_bound`) and reads no speed here.
pub(crate) fn crosses(price: Price, taken: f64, closing: f64, dt: f64) -> bool {
    price.force > 0.0 && closing * dt > give_left(price, taken)
}

/// The impulse cells priced at `price` return over a step of `dt` s to a belt closing on them at
/// `closing` m/s, N·s, their bonds having taken `taken` J already: their strength for the step,
/// or for the time the body takes to do the work left, whichever is shorter ([`crosses`]). The
/// second holds no `dt`, which is what makes a fast body's loss independent of the step.
pub(crate) fn reaction(price: Price, taken: f64, closing: f64, dt: f64) -> f64 {
    if price.force <= 0.0 {
        return 0.0; // Nothing holds it.
    }
    price.force
        * if crosses(price, taken, closing, dt) {
            give_left(price, taken) / closing
        } else {
            dt
        }
}

/// How pressed cells give.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Way {
    /// The pressed cells and the matter behind them part from the rest at their boundary and
    /// leave through the free face behind.
    ShearOut,
    /// The pressed cells, and the matter beside them, leave sideways through a free face the
    /// push runs along: a leaf pressed along its own plane sheds its pressed layer.
    Shed,
}

/// One direction a body pushes pressed cells in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Push {
    /// Unit, in the structure's frame.
    pub along: DVec3,
    /// The body's speed along it where it presses, at the step's start, m/s.
    pub closing: f64,
    /// The contact normal's part along it: the share of a normal impulse that moves the cells
    /// this way. A face slid along has none, and no bound binds it.
    pub lean: f64,
}

/// One way pressed cells give to a body along one push.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Yield {
    pub way: Way,
    pub push: Push,
    pub price: Price,
    /// The cells that leave if it gives, ordered.
    pub leaves: Vec<usize>,
}

/// How pressed cells give to a belt: the way, the most they return along the push this step,
/// N·s ([`reaction`]), and whether the belt crosses the give they have left within the step
/// ([`crosses`]).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Rationed {
    pub given: Yield,
    pub impulse: f64,
    pub crossing: bool,
}

/// One structure as the law reads it: its graph with its joints' facts, its live state, its kind's
/// whole chunk shapes (a footed chunk's is its part's, [`Structure::block`]), its gravity preload
/// per joint (N, tension positive; `parts::Gravity`), and the work each chunk's bonds have taken
/// from the bodies that pressed it, J.
#[derive(Clone, Copy)]
pub(crate) struct Standing<'a> {
    pub structure: &'a Built,
    pub state: &'a State,
    pub shapes: &'a [Block],
    pub preload: &'a [f64],
    pub work: &'a [f64],
}

impl Standing<'_> {
    /// Chunk `c`'s shape on its site.
    fn shape(&self, c: usize) -> &Block {
        self.structure.block(c, self.shapes)
    }

    /// Whether `face`, a face of a standing chunk, still presses it and what is across together:
    /// its joint has not separated and the chunk across, if any, stands.
    fn pressing(&self, face: &Face) -> bool {
        !self.state.separated[face.joint] && face.across.is_none_or(|d| self.state.standing(d))
    }

    /// Whether `face`, a face of a standing chunk that still presses ([`Self::pressing`]), joins
    /// that chunk's run: an uncracked section ([`Built::section`]) to matter that is no ground. A
    /// section to buried matter stays a face.
    fn joins(&self, face: &Face) -> bool {
        self.structure.section(face.joint)
            && !self.state.cracked[face.joint]
            && face.across.is_some_and(|d| !self.structure.buried(d))
    }

    /// The blocks a body pressing `cells` presses: `cells`, standing, with every chunk their runs
    /// join ([`Self::joins`]), split into the ordered sets the joints still pressing them together
    /// connect. A body that presses a length of a member presses its run, as one block that
    /// `breakage::bounded::settle` charges with the work all its lengths have taken ([`taken`]).
    pub(crate) fn blocks(&self, cells: &[usize]) -> Vec<Vec<usize>> {
        assert!(
            (cells.iter()).all(|&c| self.state.standing(c) && !self.structure.buried(c)),
            "a body presses only standing matter that is no ground: `bounded::cell` takes no \
             buried chunk"
        );
        let mut left: std::collections::BTreeSet<usize> = cells.iter().copied().collect();
        let mut open = cells.to_vec();
        while let Some(c) = open.pop() {
            for (_, face) in self.structure.faces(c) {
                if let Some(d) = face.across
                    && self.pressing(face)
                    && self.joins(face)
                    && left.insert(d)
                {
                    open.push(d);
                }
            }
        }
        let mut blocks = Vec::new();
        while let Some(first) = left.pop_first() {
            let mut block = vec![first];
            let mut open = vec![first];
            while let Some(c) = open.pop() {
                for (_, face) in self.structure.faces(c) {
                    if let Some(other) = face.across
                        && self.pressing(face)
                        && left.remove(&other)
                    {
                        block.push(other);
                        open.push(other);
                    }
                }
            }
            block.sort_unstable();
            blocks.push(block);
        }
        blocks
    }

    /// Walks the matter a push `along` on `pressed` moves into `scratch.walked`, unordered, and
    /// marks it in `scratch.inside`: joints between cells pressed together carry nothing, so the
    /// cells behind go with them, up to a free face, each with its run ([`Self::joins`]), so no
    /// plug parts a section. False when the push runs into the ground or buried matter, where the
    /// walk ends: nothing leaves that way.
    fn walk(&self, pressed: &[usize], along: DVec3, scratch: &mut Scratch) -> bool {
        let Scratch {
            inside,
            open,
            walked: Plug { cells, .. },
            ..
        } = scratch;
        inside.resize(inside.len().max(self.structure.chunks.len()), false);
        cells.clear();
        open.clear();
        open.extend_from_slice(pressed);
        for &c in pressed {
            assert!(
                self.state.standing(c) && !self.structure.buried(c),
                "a body presses only standing matter that is no ground: `bounded::cell` takes no \
                 buried chunk"
            );
            if !std::mem::replace(&mut inside[c], true) {
                cells.push(c);
            }
        }
        while let Some(c) = open.pop() {
            for (_, face) in self.structure.faces(c) {
                let behind = -face.toward.dot(along) > BEHIND;
                if !self.pressing(face) || !(behind || self.joins(face)) {
                    continue;
                }
                match face.across {
                    Some(d) if self.structure.buried(d) => return false,
                    Some(d) if !inside[d] => {
                        inside[d] = true;
                        cells.push(d);
                        open.push(d);
                    }
                    Some(_) => {}
                    None => return false,
                }
            }
        }
        true
    }

    /// The plug behind `pressed` along `slide`, left ordered in `scratch.walked`, and the force it
    /// holds against leaving that way ([`Self::holding`]). `None` when the slide runs into the
    /// ground or buried matter, and where [`Self::holding`] returns none.
    fn parting(
        &self,
        pressed: &[usize],
        slide: DVec3,
        push: Option<DVec3>,
        bound: f64,
        scratch: &mut Scratch,
    ) -> Option<f64> {
        let held = if self.walk(pressed, slide, scratch) {
            let Scratch { inside, walked, .. } = &mut *scratch;
            walked.cells.sort_unstable();
            walked.slide = slide;
            self.holding(walked, inside, push, bound)
        } else {
            None
        };
        for &c in &scratch.walked.cells {
            scratch.inside[c] = false;
        }
        held
    }

    /// What `plug`'s cells (ordered, and marked in `inside`) hold against leaving along its slide,
    /// N, summed over the joints on their boundary, whose faces it keeps in that order: each opens
    /// at its tensile strength and slides at its cohesion plus the friction of its gravity preload
    /// (`bondsolve::JointStrength`). With `push`, the cells leave sideways from it, and the joints
    /// it closes rub under it at their area-weighted friction (the push bears on them evenly; the
    /// StandIn below); `None` where they hold whatever it pushes with.
    ///
    /// `None` too once the sum passes `bound`, the least of the ways met before, and exactly so:
    /// every term is non-negative (`JointStrength::translation_resistance` asserts it) and the
    /// terms are added in one order whether or not the sum stops, so under IEEE rounding no
    /// partial sum exceeds the whole, and the division by `1 - μ` below, `μ` in `[0, 1)`, only
    /// raises it. Such a way could not have been chosen, since a later way displaces an earlier
    /// only by holding strictly less ([`Self::least_side`]).
    fn holding(
        &self,
        plug: &mut Plug,
        inside: &[bool],
        push: Option<DVec3>,
        bound: f64,
    ) -> Option<f64> {
        let mut force = 0.0;
        let (mut closed, mut rough) = (0.0, 0.0);
        plug.faces.clear();
        for &c in &plug.cells {
            for (f, face) in self.structure.faces(c) {
                let internal = face.across.is_some_and(|d| inside[d]);
                if internal || !self.pressing(face) {
                    continue;
                }
                let (j, normal) = (face.joint, face.toward);
                let Bond {
                    area,
                    friction,
                    ref strength,
                    ..
                } = self.structure.bonds[j];
                if push.is_some_and(|push| -normal.dot(push) > BEHIND) {
                    closed += area;
                    rough += area * friction;
                }
                force += strength[usize::from(self.state.cracked[j])].translation_resistance(
                    area,
                    normal,
                    plug.slide,
                    self.preload[j],
                );
                assert!(
                    force.is_finite(),
                    "a joint's bonds hold a finite force: joint {j} of cell {c} brings the \
                     boundary's to {force} N"
                );
                plug.faces.push(f);
                if force > bound {
                    return None;
                }
            }
        }
        if closed > 0.0 {
            let friction = rough / closed;
            assert!(
                friction >= 0.0,
                "a pair's friction is not negative: the substance gate refuses one that is \
                 ({friction})"
            );
            // StandIn for the law of how a push `P` on a block divides: the part `κ P` that
            // turns sideways, by the block's geometry and what backs it. Here `κ = 1`, the
            // whole push, which the closed joints rub at `μ P`, so the bonds' `R` is passed
            // at `P = R + μ P`, `R / (1 - μ)`. Past `μ = 1` this way is shut. What replaces
            // it: the statics of the pressed block on its backing (the contact's line of
            // action against the closed joints' reactions), which gives `κ` per block.
            if friction >= 1.0 {
                return None;
            }
            force /= 1.0 - friction;
            assert!(
                force.is_finite(),
                "a side's joints hold a finite force at friction {friction}"
            );
        }
        Some(force)
    }

    /// The price of `plug`, which holds `force` ([`Self::holding`]): that force, and the work its
    /// bonds take before it leaves, J, summed over its boundary in the order its force was: each
    /// joint spends its seam's fracture energy.
    fn price(&self, plug: &Plug, force: f64) -> Price {
        let slide = plug.slide;
        let reach =
            |c: &usize| (self.shape(*c).points.iter()).map(|point| point.as_dvec3().dot(slide));
        let (near, far) = (plug.cells.iter().flat_map(reach))
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), at| {
                (lo.min(at), hi.max(at))
            });
        let depth = far - near;
        let mut work = 0.0;
        for &f in &plug.faces {
            let face = &self.structure.faces[f];
            let (j, normal) = (face.joint, face.toward);
            let Bond {
                area,
                friction,
                energy,
                ..
            } = self.structure.bonds[j];
            let opening = normal.dot(slide).max(0.0);
            let sliding = normal.cross(slide).length();
            if let Some([fracture, shear]) = energy.filter(|_| !self.state.cracked[j]) {
                work += area * (fracture * opening + shear * sliding);
            }
            // StandIn for the law of what a standing neighbour bears on a plug sliding past
            // it, which the solver does not carry (a static neighbour bears on nothing): the
            // preload's friction over the plug's depth along the slide. What replaces it:
            // the normal force a rough joint returns against slip while its neighbours
            // confine it (a direct-shear test of the joint held at constant normal
            // stiffness), or a solve that carries the neighbours' bearing.
            work += friction * (-self.preload[j]).max(0.0) * sliding * depth;
            assert!(
                work.is_finite() && work >= 0.0,
                "a joint's bonds take a finite work: joint {j} brings the boundary's to {work} J"
            );
        }
        Price { force, work }
    }

    /// The shear-out's force ([`Self::shear_out`]), its plug left in `scratch.through`.
    fn through(&self, pressed: &[usize], along: DVec3, scratch: &mut Scratch) -> Option<f64> {
        let force = self.parting(pressed, along, None, f64::INFINITY, scratch)?;
        std::mem::swap(&mut scratch.walked, &mut scratch.through);
        Some(force)
    }

    /// What the plug behind `pressed` holds against leaving `along` ([`Self::holding`],
    /// [`Self::price`]), leaving the ordered plug in scratch. `None` when the push runs into the
    /// ground or buried matter.
    pub(crate) fn shear_out(
        &self,
        pressed: &[usize],
        along: DVec3,
        scratch: &mut Scratch,
    ) -> Option<Price> {
        let force = self.through(pressed, along, scratch)?;
        Some(self.price(&scratch.through, force))
    }

    /// The directions a push `along` may shed `pressed` in, into `sides`: along each pressed
    /// cell's face the push slides along, those within [`SAME_SIDE`] of one another as one.
    fn sides(&self, pressed: &[usize], along: DVec3, sides: &mut Vec<DVec3>) {
        sides.clear();
        for &c in pressed {
            for &(normal, _) in &self.shape(c).planes {
                let normal = normal.as_dvec3();
                if normal.dot(along).abs() >= BEHIND {
                    continue; // The push closes or opens this face more than it slides along it.
                }
                let side = (normal - along * normal.dot(along)).normalize();
                if !sides.iter().any(|known| known.dot(side) > SAME_SIDE) {
                    sides.push(side);
                }
            }
        }
    }

    /// The first side of least force a push `along` may shed `pressed` through
    /// ([`Self::sides`]), if it holds less than `bound`: its force, its plug left in
    /// `scratch.least`. A side displaces the least so far only by holding strictly less: the
    /// first of equals stays.
    fn least_side(
        &self,
        pressed: &[usize],
        along: DVec3,
        bound: f64,
        scratch: &mut Scratch,
    ) -> Option<f64> {
        self.sides(pressed, along, &mut scratch.sides);
        let mut least = None;
        for side in 0..scratch.sides.len() {
            let below = least.unwrap_or(bound);
            if let Some(force) =
                self.parting(pressed, scratch.sides[side], Some(along), below, scratch)
                && force < below
            {
                least = Some(force);
                std::mem::swap(&mut scratch.walked, &mut scratch.least);
            }
        }
        least
    }

    /// What `pressed` hold against being shed sideways by a push `along`, leaving the ordered
    /// plug in scratch: the first side of least force ([`Self::least_side`]), the joints the push
    /// closes rubbing under it ([`Self::holding`]). `None` when no side is open.
    pub(crate) fn shed(
        &self,
        pressed: &[usize],
        along: DVec3,
        scratch: &mut Scratch,
    ) -> Option<Price> {
        let force = self.least_side(pressed, along, f64::INFINITY, scratch)?;
        Some(self.price(&scratch.least, force))
    }

    /// Candidate prices in shear-out-first order, each priced in full; their cells stay in
    /// `through` and `least` until selection.
    fn ways(
        &self,
        pressed: &[usize],
        push: Push,
        scratch: &mut Scratch,
    ) -> impl Iterator<Item = (Way, Price)> + use<> {
        let open = scratch.opens(push).then(|| {
            let through = self.shear_out(pressed, push.along, scratch);
            let shed = self.shed(pressed, push.along, scratch);
            [(Way::ShearOut, through), (Way::Shed, shed)]
        });
        open.into_iter()
            .flatten()
            .filter_map(|(way, price)| price.map(|price| (way, price)))
    }

    /// How `pressed` (ordered) give to a body pushing them along `push`: the way that holds
    /// least, the first a rising force moves; the first of equals. A body reads that way's work
    /// alone, so the others are priced by force until they pass the least so far
    /// ([`Self::holding`]). `None` when no way is open along it.
    pub(crate) fn give_along(
        &self,
        pressed: &[usize],
        push: Push,
        scratch: &mut Scratch,
    ) -> Option<Yield> {
        let through = scratch
            .opens(push)
            .then(|| self.through(pressed, push.along, scratch))?;
        // The sides come after the shear-out, so a side is first only if it holds less.
        let bound = through.unwrap_or(f64::INFINITY);
        let (way, force, plug) = match self.least_side(pressed, push.along, bound, scratch) {
            Some(force) => (Way::Shed, force, &scratch.least),
            None => (Way::ShearOut, through?, &scratch.through),
        };
        Some(scratch.given(way, push, self.price(plug, force)))
    }

    /// How `pressed` (ordered) give to a belt pushing them along `push`: the way that returns
    /// the belt least this step ([`reaction`]), after the work their bonds have taken
    /// ([`taken`]); the first of equals. A reaction reads work, so the shear-out and the least
    /// side are both priced in full; only the sides drop one another ([`Self::shed`]). `None` when
    /// no way is open along it.
    pub(crate) fn give_to_belt(
        &self,
        pressed: &[usize],
        push: Push,
        dt: f64,
        scratch: &mut Scratch,
    ) -> Option<Rationed> {
        let taken = taken(self.work, pressed);
        (self.ways(pressed, push, scratch))
            .map(|(way, price)| (way, price, reaction(price, taken, push.closing, dt)))
            .min_by(|(_, _, a), (_, _, b)| a.total_cmp(b))
            .map(|(way, price, impulse)| Rationed {
                impulse,
                crossing: crosses(price, taken, push.closing, dt),
                given: scratch.given(way, push, price),
            })
    }
}

#[cfg(test)]
mod tests;
