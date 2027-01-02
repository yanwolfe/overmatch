//! Bounded contact: a group of contact points returns, over a physics step, at most an impulse
//! its writer names, summed over the points along their leans; and the points of a budget do, on
//! the bodies closing through them, at most a work its writer names, in place of Avian's rigid
//! contact, which returns whatever impulse stops the approach. A writer names groups and budgets
//! in [`Bounds`] after the narrow phase and before Avian prepares the step's contact constraints
//! (`SolverSystems::PrepareContactConstraints`). The store is cleared at the start of every
//! physics step, so nothing named outlives its step; what the points returned and did over the
//! step ([`Bounds::returned`], [`Bounds::work`]) reads until the next step starts.
//!
//! **Impulse.** The solve bounds one point at a time: the fork's `ContactNormalPart::max_impulse`
//! (its `OVERMATCH_PATCH.md`, "Bounded contact") holds a point's accumulated impulse, which is
//! what one substep applies (the warm start reapplies the whole of it,
//! `SolverConfig::warm_start_coefficient` 1). So a group's bound is dealt to its points before
//! every substep ([`deal`]), by what a solve found each to need (the fork's `wanted`): no point
//! goes short while another is returned more than it for its weight ([`shares`]). A group is one of
//! two things, and they need differently. A *strength* ([`Bounds::group`]) lets go past its bound:
//! its points need what holds the bodies apart, which the last solve finds, and none weighs more
//! than another. A *load* ([`Bounds::load`]) is a law's, which says where it presses: its points
//! need what their overlap asks for, which the substep's biased solve finds ([`ask`]), and share by
//! the law's weights. The last solve would leave each needing what it holds, so at rest the load
//! would stay split however it came to be, and a hull on it at whatever pitch it arrived. A
//! strength's sharing is per point, not per body: past the bound a body that presses hard through
//! few points, beside one that presses through many, goes short though the bound could hold it
//! alone. The points' bounds always sum to the group's, whatever the split, so the group returns at
//! most its bound over the step and Coulomb friction, which the solve clamps to the normal impulse,
//! at most its coefficient times that. A point in several groups takes the least of them, and needs
//! of each no more than the others let it have, so what it cannot use goes to the group's other
//! points.
//!
//! **Work.** The work an impulse `p` does over a substep on bodies closing at a point at `c0`
//! before the substep's forces and `c1` after its last solve is `p · ½(c0 + c1)`: the bodies'
//! kinetic-energy change is each impulse on them times the mean of the speeds across it, so the
//! speeds carry every other point, body and force. [`account`] sums it over a budget's points,
//! signed, after every substep; the sum floored at nothing is the budget's count for the
//! substep, taken from what the budget has left and given to the points that did positive work
//! by their share of it ([`Bounds::work`]). Inside a solve the fork's limiter hook ([`limit`])
//! cuts a point whose impulse does more than its budget has left after the budget's other
//! points' work this substep, each at its last solve: with `u` the closing speed there less
//! the point's own impulse and `K` its inverse effective mass, `p` ends the solve closing at
//! `u − pK`, so it does `½ p (c0 + u − pK)`, and the cut is to that solved for `p` ([`cap`]).
//! An impulse that does less is left alone: a body the contact stops did what it had. The relax
//! solve, the substep's last, cuts only a rise, and never under what the point held entering
//! it: a presser solved before the point in that solve found its impulse against the hold, and
//! no later solve would take back what letting go sends on; [`account`] counts what it keeps
//! past the budget. A budget whose count has reached its work has nothing left: from the next
//! substep on, its points are cut to nothing in both solves whatever work they would do, so it
//! returns nothing for the rest of the step. A budget is one dynamic body's, and its cell lives
//! on that solver body, which has one writer at a time (the fork's `OVERMATCH_PATCH.md`,
//! "Bounded contact"). What the form leaves over is the design narrative's
//! ("Residuals of the form", `.agents/scratch/strength-limited-contact-design-2026-11-21.md`).
//!
//! A manifold point in no group and no budget is Avian's rigid contact bit for bit, and may
//! still be read ([`Bounds::read`]).
//!
//! Who relies on it: the game's building model (`construction::breakage::bounded`), where a
//! block of standing cells returns no more than its bonds can, wherever a body presses it,
//! until the body has done the work its bonds take; a loose chunk breaking under a press
//! (`debris::press`); and a loose body under a track, whose rows return the belt's load on it
//! (`track::contact::run_face`).

use avian3d::collision::contact_types::ContactId;
use avian3d::dynamics::integrator::IntegrationSystems;
use avian3d::dynamics::solver::constraint_graph::ConstraintGraph;
use avian3d::dynamics::solver::contact::{ContactConstraint, ContactNormalPart, NORMAL_LIMIT};
use avian3d::dynamics::solver::schedule::{SolverSystems, SubstepSolverSystems};
use avian3d::dynamics::solver::solver_body::{SolverBodies, SolverBody, SolverBodyIndex};
use avian3d::prelude::*;
use bevy::platform::collections::{HashMap, HashSet};
use bevy::prelude::*;
use bevy::tasks::{ComputeTaskPool, ParallelSlice};
use std::ops::Range;

/// One contact point: its contact pair, manifold and point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct At {
    pub contact: ContactId,
    pub manifold: usize,
    pub point: usize,
}

/// One point of a group, and its lean: the share of its normal impulse that counts against the
/// group's (positive).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Member {
    pub at: At,
    pub lean: f32,
}

/// A [`Member`] by index, and its weight against the group's others: one for a strength's.
#[derive(Debug, Clone, Copy)]
struct Joined {
    at: Located,
    lean: f32,
    weight: f32,
}

/// A read point by index: its manifold's place in [`Bounds::manifolds`] and its point there.
/// Both hold until the next step's [`clear_bounds`]: read manifolds are only appended until
/// then, and a manifold that grows moves its records, not its place.
#[derive(Debug, Clone, Copy)]
struct Located {
    manifold: usize,
    point: usize,
}

#[derive(Debug)]
struct Group {
    /// Its members, in [`Bounds::members`].
    members: Range<usize>,
    /// Whether it is a load, not a strength (the module doc).
    load: bool,
    /// The most its points return between them over the step, each times its lean, N·s, and over
    /// the last substep.
    most: f32,
    dealt: f32,
}

/// The work one dynamic body's points may do between them over the step, J.
#[derive(Debug)]
struct Budget {
    body: Entity,
    /// Its points, in [`Bounds::budgeted`].
    points: Range<usize>,
    work: f32,
}

/// What a point's groups dealt it for a substep, N·s: the least, the group that dealt it, and the
/// least of the others'.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Deal {
    least: f32,
    by: usize,
    others: f32,
}

impl Deal {
    /// A point no group bounds.
    const RIGID: Self = Self {
        least: f32::INFINITY,
        by: usize::MAX,
        others: f32::INFINITY,
    };

    /// Group `group` dealt it `impulse`. No order of the groups changes what it holds: of two that
    /// deal the same, each reads the other's.
    fn take(&mut self, group: usize, impulse: f32) {
        if impulse < self.least {
            *self = Self {
                least: impulse,
                by: group,
                others: self.least,
            };
        } else {
            self.others = self.others.min(impulse);
        }
    }

    /// The most the groups but `group` let it hold.
    fn without(&self, group: usize) -> f32 {
        if self.by == group {
            self.others
        } else {
            self.least
        }
    }
}

/// One read point: this substep's deal; the normal impulse it has returned over the step, N·s, and
/// what the step's last solve found for it before its bound; what the last biased solve did, for a
/// load's point ([`ask`]); its share of its budget's count, J; whether a budget holds it, and
/// whether that budget cut the last solve ([`cut`]).
#[derive(Debug, Clone, Copy)]
struct Record {
    deal: Deal,
    returned: f32,
    wanted: f32,
    asked: f32,
    work: f32,
    budgeted: bool,
    cut: bool,
}

/// A read manifold: its prepared constraint and its points' records.
#[derive(Debug)]
struct Manifold {
    /// Colour and index in it; `None` for a manifold the step prepared no constraint for.
    slot: Option<(usize, usize)>,
    /// Where its points' records start in [`Bounds::points`], and how many.
    first: usize,
    len: usize,
}

impl Manifold {
    fn records(&self) -> Range<usize> {
        self.first..self.first + self.len
    }

    /// Where the record of its point `point` is in [`Bounds::points`].
    fn record(&self, point: usize) -> usize {
        assert!(point < self.len, "{READ}");
        self.first + point
    }

    fn constraint<'a>(&self, constraints: &'a ConstraintGraph) -> Option<&'a ContactConstraint> {
        let (color, index) = self.slot?;
        let color = constraints.colors.get(color).expect(PREPARED);
        Some(color.contact_constraints.get(index).expect(PREPARED))
    }

    fn constraint_mut<'a>(
        &self,
        constraints: &'a mut ConstraintGraph,
    ) -> Option<&'a mut ContactConstraint> {
        let (color, index) = self.slot?;
        let color = constraints.colors.get_mut(color).expect(PREPARED);
        Some(color.contact_constraints.get_mut(index).expect(PREPARED))
    }
}

/// A slot [`locate`] found names its constraint until the step ends: Avian pushes the step's
/// contact constraints only in `prepare_contact_constraints`
/// (`vendor/avian3d-0.8.0-overmatch/src/dynamics/solver/plugin.rs`), before [`locate`], and every
/// writer after it edits them in place.
const PREPARED: &str =
    "a contact constraint keeps its slot from its preparation to the next step's";

/// How far the step has come: its points are named, then [`locate`] finds their constraints,
/// then [`account`] opens the first substep and [`deal`] deals it.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Phase {
    #[default]
    Naming,
    Located,
    Opened,
    Dealt,
}

/// This step's groups and budgets, in the order their writers named them, and every point it
/// reads. A named point is held by index ([`Located`]), so the systems inside the step reach
/// its constraint and its record without a lookup. The storage is kept from step to step.
#[derive(Resource, Default, Debug)]
pub struct Bounds {
    groups: Vec<Group>,
    budgets: Vec<Budget>,
    /// Every group's members, group by group in the order named.
    members: Vec<Joined>,
    /// Every budget's points, budget by budget in the order named.
    budgeted: Vec<Located>,
    /// Each read manifold's place in `manifolds`, by its contact pair's id and its index there.
    places: HashMap<(u32, usize), usize>,
    /// The read manifolds, in the order first read.
    manifolds: Vec<Manifold>,
    points: Vec<Record>,
    phase: Phase,
}

/// A point is read by the step that names it and until the next step starts.
const READ: &str = "the point was read in the last physics step";

impl Bounds {
    /// Reads what `at` returns and does over the step (its groups' [`Self::returned`],
    /// [`Self::work`]); it stays rigid unless a group or a budget bounds it.
    pub fn read(&mut self, at: At) {
        self.place(at);
    }

    /// Reads `at` ([`Self::read`]) and returns where it is.
    fn place(&mut self, at: At) -> Located {
        assert!(
            self.phase == Phase::Naming,
            "a point is named before `locate` finds the step's constraints: {at:?}, named later, \
             would find none and stay rigid"
        );
        let Self {
            places,
            manifolds,
            points: records,
            ..
        } = self;
        let place = *places
            .entry((at.contact.0, at.manifold))
            .or_insert_with(|| {
                manifolds.push(Manifold {
                    slot: None,
                    first: records.len(),
                    len: 0,
                });
                manifolds.len() - 1
            });
        let manifold = &mut manifolds[place];
        if manifold.len <= at.point {
            if manifold.records().end != records.len() {
                // Another manifold's records follow: this one's move to the end to grow.
                records.extend_from_within(manifold.records());
                manifold.first = records.len() - manifold.len;
            }
            manifold.len = at.point + 1;
            records.resize(
                manifold.records().end,
                Record {
                    deal: Deal::RIGID,
                    returned: 0.0,
                    wanted: 0.0,
                    asked: 0.0,
                    work: 0.0,
                    budgeted: false,
                    cut: false,
                },
            );
        }
        Located {
            manifold: place,
            point: at.point,
        }
    }

    /// Bounds the sum of `members`' normal impulses, each times its lean, at `most` N·s over the
    /// step, as a strength (the module doc), and reads each ([`Self::read`]); returns the group's
    /// index for [`Self::returned`].
    pub fn group(&mut self, members: Vec<Member>, most: f32) -> usize {
        self.name(false, members.into_iter().map(|member| (member, 1.0)), most)
    }

    /// [`Self::group`] as a load (the module doc), each member beside its weight against the
    /// others: at least zero, their scale of no matter. One of no weight has only what the others
    /// leave.
    pub fn load(&mut self, members: Vec<(Member, f32)>, most: f32) {
        self.name(true, members.into_iter(), most);
    }

    fn name(
        &mut self,
        load: bool,
        members: impl Iterator<Item = (Member, f32)>,
        most: f32,
    ) -> usize {
        assert!(
            most >= 0.0 && most.is_finite(),
            "a group's bound of {most} N·s is negative, NaN or no bound: it pushes, bears \
             nothing, or has no share to deal"
        );
        let first = self.members.len();
        for (Member { at, lean }, weight) in members {
            assert!(
                lean > 0.0,
                "a group's members lean its way: {at:?} leans {lean}"
            );
            assert!(
                weight >= 0.0 && weight.is_finite(),
                "a member's weight is a share of its group's bound: {at:?} weighs {weight}"
            );
            let at = self.place(at);
            self.members.push(Joined { at, lean, weight });
        }
        self.groups.push(Group {
            members: first..self.members.len(),
            load,
            most,
            dealt: 0.0,
        });
        self.groups.len() - 1
    }

    /// Bounds the work `points`, all of dynamic body `body`, do between them over the step at
    /// `work` J, and reads each ([`Self::read`]). A point is in one budget.
    pub fn budget(&mut self, body: Entity, points: impl IntoIterator<Item = At>, work: f32) {
        assert!(
            work >= 0.0 && work.is_finite(),
            "a budget of {work} J is negative, NaN or infinite"
        );
        let first = self.budgeted.len();
        for at in points {
            let located = self.place(at);
            let record = self.manifolds[located.manifold].record(at.point);
            assert!(
                !std::mem::replace(&mut self.points[record].budgeted, true),
                "a point is in one budget: {at:?} is in a second, {body:?}'s"
            );
            self.budgeted.push(located);
        }
        self.budgets.push(Budget {
            body,
            points: first..self.budgeted.len(),
            work,
        });
    }

    /// Counts the work `points`, all of dynamic body `body`, do between them over the step
    /// ([`Self::work`]), and limits none of it: a budget no step spends.
    pub fn count(&mut self, body: Entity, points: impl IntoIterator<Item = At>) {
        self.budget(body, points, f32::MAX);
    }

    fn record_of(&self, located: Located) -> &Record {
        &self.points[self.manifolds[located.manifold].record(located.point)]
    }

    fn record(&self, at: At) -> &Record {
        let &manifold = (self.places.get(&(at.contact.0, at.manifold))).expect(READ);
        self.record_of(Located {
            manifold,
            point: at.point,
        })
    }

    /// A budget's point's share of the work its budget's points did over the last step on the
    /// bodies closing through them, J, never negative (the module doc): the shares of a budget's
    /// points sum to its count. Nothing for a point in no budget. Restitution's increment, which
    /// no pair of speeds spans, is not in it.
    pub fn work(&self, at: At) -> f32 {
        self.record(at).work
    }

    /// What group `group`'s points returned between them over the last step, each times its
    /// lean, N·s: the operator's reading.
    pub fn returned(&self, group: usize) -> f32 {
        (self.members[self.groups[group].members.clone()].iter())
            .map(|member| self.record_of(member.at).returned * member.lean)
            .sum()
    }

    /// Whether the last step ended with group `group`'s points needing more than it had for them,
    /// or a budget of theirs keeping one from what it needed: what pressed them was not held.
    pub fn short(&self, group: usize) -> bool {
        let Group { members, dealt, .. } = &self.groups[group];
        let members = &self.members[members.clone()];
        let records = || (members.iter()).map(|m| (self.record_of(m.at), m.lean));
        let needs =
            records().map(|(record, lean)| record.wanted.min(record.deal.without(group)) * lean);
        records().any(|(record, _)| record.cut) || needs.sum::<f32>() > *dealt
    }
}

pub(super) fn plugin(app: &mut App) {
    NORMAL_LIMIT.get_or_init(|| limit);
    app.init_resource::<Bounds>();
    app.get_schedule_mut(PhysicsSchedule)
        .expect("avian_ext::plugin is added after Avian's PhysicsPlugins")
        .add_systems((
            clear_bounds.in_set(PhysicsStepSystems::First),
            locate
                .after(SolverSystems::PrepareContactConstraints)
                .before(SolverSystems::PreSubstep),
            // The last substep's work, before restitution moves the bodies.
            account
                .after(SolverSystems::Substep)
                .before(SolverSystems::PostSubstep),
            read_bounds
                .after(SolverSystems::Restitution)
                .before(SolverSystems::Finalize),
        ));
    app.get_schedule_mut(SubstepSchedule)
        .expect("avian_ext::plugin is added after Avian's PhysicsPlugins")
        .add_systems((
            // After the last substep's last solve and before this one's forces.
            account.before(IntegrationSystems::Velocity),
            // Before the warm start reapplies what each point carries.
            deal.after(IntegrationSystems::Velocity)
                .before(SubstepSolverSystems::WarmStart),
            // The relax solve overwrites what the biased one found.
            ask.after(SubstepSolverSystems::SolveConstraints)
                .before(SubstepSolverSystems::Relax),
        ));
}

fn clear_bounds(mut bounds: ResMut<Bounds>) {
    bounds.groups.clear();
    bounds.budgets.clear();
    bounds.members.clear();
    bounds.budgeted.clear();
    bounds.places.clear();
    bounds.manifolds.clear();
    bounds.points.clear();
    bounds.phase = Phase::Naming;
}

/// The floats a budget keeps on its solver body (`SolverBody::limit_scratch`): the work it has
/// left at the substep's start, J, and what its points do this substep, each at its last solve.
const CELL: usize = 2;

/// The work `body`'s first budget had left at the start of the substep, J ([`CELL`]).
#[cfg(test)]
pub(crate) fn left(body: &SolverBody) -> f32 {
    body.limit_scratch[0]
}

/// Finds each read manifold's prepared constraint, bounded or not, and gives each budget its
/// cell on its body and each of its points the cell's token: the cell's index on the body, and
/// in the low bit which of the constraint's bodies holds it. A body's cells are this step's
/// from its first budget on, appended on one thread in the order its budgets were named (a walk
/// of the size [`account`] bounds), so each of a body's budgets has a cell of its own; a body no
/// budget names keeps floats no token points at.
pub(crate) fn locate(
    mut bounds: ResMut<Bounds>,
    mut constraints: ResMut<ConstraintGraph>,
    mut bodies: ResMut<SolverBodies>,
    mut named: Local<HashSet<SolverBodyIndex>>,
) {
    bounds.phase = Phase::Located;
    if bounds.manifolds.is_empty() {
        return;
    }
    named.clear();
    let Bounds {
        places, manifolds, ..
    } = &*bounds;
    let colors: Vec<(usize, &_)> = constraints.colors.iter().enumerate().collect();
    let found = colors.par_splat_map(ComputeTaskPool::get(), None, |_, colors| {
        let mut found = Vec::new();
        for &(color, constraints) in colors {
            for (index, constraint) in constraints.contact_constraints.iter().enumerate() {
                let key = (constraint.contact_id.0, constraint.manifold_index);
                if let Some(&place) = places.get(&key) {
                    assert!(
                        manifolds[place].len <= constraint.points.len(),
                        "a writer bounds points its manifold holds: manifold {} of {:?} holds {}, \
                         {} were read",
                        constraint.manifold_index,
                        constraint.contact_id,
                        constraint.points.len(),
                        manifolds[place].len
                    );
                    found.push((place, (color, index)));
                }
            }
        }
        found
    });
    for (place, slot) in found.into_iter().flatten() {
        bounds.manifolds[place].slot = Some(slot);
    }
    let Bounds {
        budgets,
        budgeted,
        manifolds,
        ..
    } = &*bounds;
    for budget in budgets {
        // The cell's index on its body, once a point's constraint has named the body.
        let mut cell = None;
        for &located in &budgeted[budget.points.clone()] {
            let Some(constraint) = manifolds[located.manifold].constraint_mut(&mut constraints)
            else {
                continue; // No constraint: the point returns nothing.
            };
            let indices = [constraint.body_index1, constraint.body_index2];
            let side = (indices.iter())
                .position(|&index| bodies.get_entity(index) == Some(budget.body))
                .expect("a budget's body is a body of each of its points' constraints");
            let cell = *cell.get_or_insert_with(|| {
                let scratch = &mut (bodies.get_mut(indices[side]))
                    .expect("the body was found at this index")
                    .limit_scratch;
                if named.insert(indices[side]) {
                    scratch.clear();
                }
                scratch.extend([budget.work, 0.0]);
                scratch.len() / CELL - 1
            });
            let part = &mut constraint.points[located.point].normal_part;
            // A point of no effective mass moves nothing and does no work.
            if part.effective_mass > 0.0 {
                // `u32::MAX` names no limiter (`ContactNormalPart::limit`).
                part.limit = u32::try_from(cell << 1 | side)
                    .ok()
                    .filter(|&token| token < u32::MAX)
                    .expect("a body has at most 2^31 - 1 cells, one per budget naming it");
            }
        }
    }
}

/// The least accumulated impulse of a point that does `left` J over the substep: the lesser
/// root of `½ p (sum − p k) = left`, `sum` the closing speed before the substep's forces plus
/// the closing speed now less the point's own impulse, m/s, and `k` the point's inverse
/// effective mass. Asked only where some impulse does more, so the root is real.
fn cap(left: f32, sum: f32, k: f32) -> f32 {
    if left <= 0.0 {
        return 0.0;
    }
    // `(sum − √root) / 2k`, in the form that keeps its digits as `k` goes to nothing.
    4.0 * left / (sum + (sum * sum - 8.0 * k * left).max(0.0).sqrt())
}

/// The fork's normal limiter (`NORMAL_LIMIT`), for a point [`locate`] gave a budget's token: a
/// solve, the biased one if `biased`, found the point's impulse, `increment` more than it held,
/// the bodies closing at `closing` m/s there before it; returns the increment the budget lets the
/// point keep, by the module doc's law. `ContactNormalPart::limit_state` is the point's closing
/// speed before the substep's forces and the work it does this substep as of its last solve.
fn limit(
    part: &mut ContactNormalPart,
    body1: &mut SolverBody,
    body2: &mut SolverBody,
    closing: f32,
    increment: f32,
    biased: bool,
) -> f32 {
    let body = if part.limit & 1 == 0 { body1 } else { body2 };
    let cell = (part.limit >> 1) as usize * CELL;
    let [before, work] = part.limit_state;
    let left = body.limit_scratch[cell] - (body.limit_scratch[cell + 1] - work);
    let k = part.effective_mass.recip();
    let (found, held) = (part.impulse, part.impulse - increment);
    let sum = before + closing + held * k;
    let does = |impulse: f32| 0.5 * impulse * (sum - impulse * k);
    let spent = body.limit_scratch[cell] <= 0.0;
    if spent || does(found) > left {
        let to = if spent { 0.0 } else { cap(left, sum, k) };
        // The root lies under `found`, where the `min` holds it against rounding.
        part.impulse = if biased { to } else { to.max(held) }.min(found);
        part.total_impulse -= found - part.impulse;
    }
    let did = does(part.impulse);
    body.limit_scratch[cell + 1] += did - work;
    part.limit_state = [before, did];
    part.impulse - held
}

/// Whether a budget cut `part`'s last solve ([`limit`]): it holds less than the solve found and its
/// bound let through.
fn cut(part: &ContactNormalPart) -> bool {
    part.impulse < part.wanted.min(part.max_impulse)
}

/// What `part` needs of the groups it is in by its last solve, N·s: what that found for it, or
/// what it holds where its budget is what keeps it there, for no group's bound would give it more.
fn need(part: &ContactNormalPart) -> f32 {
    if cut(part) { part.impulse } else { part.wanted }
}

/// The bodies' closing speed at point `at` of `constraint`, m/s.
fn closing(constraint: &ContactConstraint, at: usize, bodies: &SolverBodies) -> f32 {
    let point = &constraint.points[at];
    // A static body has no solver body and does not move.
    let velocity = |index, anchor| {
        (bodies.get(index)).map_or(Vec3::ZERO, |body| body.velocity_at_point(anchor))
    };
    let relative = velocity(constraint.body_index2, point.anchor2)
        - velocity(constraint.body_index1, point.anchor1);
    -relative.dot(constraint.normal)
}

/// Between substeps, and after the last: counts the work each budget's points did over the
/// substep that ended (the module doc), takes the count from the budget and gives it to the
/// points; then opens the next substep, each point at its closing speed before the substep's
/// forces and at the work its carried impulse does if the bodies keep that speed, which its
/// first solve corrects. Each budget commits to its own cell alone ([`locate`]), so two budgets
/// of one body commit in either order.
///
/// The budgets are walked on one thread. A body's budgets share its `limit_scratch` (a body
/// pressing several blocks holds a budget for each, `breakage::bounded`), so a split is by body;
/// and a call is small. In the junction rubble on the two-core host, a form of this module that
/// found each point by lookup cost 1.16 to 1.31 ms (DERIVED from a 3.5 to 3.7 % share MEASURED
/// by sampling) of a 25.6 to 26.2 ms tick (MEASURED by the recorder;
/// `.agents/scratch/hosted-profile-32hz-2026-12-01.md`), which bounds this one but for [`ask`],
/// which that form had not (DERIVED): about 0.1 ms a call over 13 calls a step, six substeps
/// giving six of [`deal`] and seven of this (DERIVED). A call of this walks about 740 points
/// against [`deal`]'s 4,882 group members (means in the junction rubble on the local drive,
/// MEASURED, `.agents/scratch/reaction-bound-table-report.md`), so it is under the mean: about
/// 50 µs a core at most, split over two (DERIVED), the size of region the idle-core design gives as
/// not paying for its wake there, 16 to 50 µs (DERIVED,
/// `.agents/scratch/idle-core-design-2026-12-01.md`).
fn account(
    mut bounds: ResMut<Bounds>,
    mut constraints: ResMut<ConstraintGraph>,
    mut bodies: ResMut<SolverBodies>,
    mut works: Local<Vec<(usize, f32)>>,
) {
    let Bounds {
        budgets,
        budgeted,
        manifolds,
        points,
        phase,
        ..
    } = &mut *bounds;
    let opened = match *phase {
        // The step's first substep: no solve yet to count.
        Phase::Located => {
            *phase = Phase::Opened;
            false
        }
        Phase::Dealt => true,
        Phase::Naming | Phase::Opened => panic!(
            "a step's first `account` follows `locate`, and each later one a `deal`: found \
             {phase:?}"
        ),
    };
    for budget in budgets.iter() {
        // Each point's record and the work it did over the substep that ended, signed.
        works.clear();
        let (mut did, mut drawn) = (0.0, 0.0);
        let mut cell = None;
        for &located in &budgeted[budget.points.clone()] {
            let manifold = &manifolds[located.manifold];
            let Some(constraint) = manifold.constraint_mut(&mut constraints) else {
                continue; // No constraint: the point returned nothing.
            };
            let at = At {
                contact: constraint.contact_id,
                manifold: constraint.manifold_index,
                point: located.point,
            };
            let speed = closing(constraint, at.point, &bodies);
            assert!(
                speed.is_finite(),
                "a solver body's velocity is finite: {at:?} closes at {speed} m/s"
            );
            let indices = [constraint.body_index1, constraint.body_index2];
            let part = &mut constraint.points[at.point].normal_part;
            if part.limit == u32::MAX {
                continue; // No effective mass: no work.
            }
            if opened {
                let work = part.impulse * 0.5 * (part.limit_state[0] + speed);
                assert!(
                    work.is_finite(),
                    "a point's work is finite: {at:?} did {work} J"
                );
                let record = manifold.record(located.point);
                points[record].cut = cut(part);
                works.push((record, work));
                did += work;
            }
            let carried = part.impulse * speed.max(0.0);
            part.limit_state = [speed, carried];
            drawn += carried;
            cell = Some((
                indices[(part.limit & 1) as usize],
                (part.limit >> 1) as usize,
            ));
        }
        let Some((body, cell)) = cell else {
            continue; // No point of it has a constraint this step.
        };
        let scratch = &mut (bodies.get_mut(body))
            .expect("`locate` found the body at this index")
            .limit_scratch[cell * CELL..][..CELL];
        // The floor and its grain: the design narrative, "Work".
        let count = did.max(0.0);
        if count > 0.0 {
            let positive: f32 = works.iter().map(|&(_, work)| work.max(0.0)).sum();
            for &(record, work) in works.iter() {
                points[record].work += count * work.max(0.0) / positive;
            }
        }
        scratch[0] -= count;
        scratch[1] = drawn;
    }
}

/// What a point asks of its group's bound over a substep, against it (its impulse times its lean),
/// and its weight there ([`Bounds::load`]).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Claim {
    need: f32,
    weight: f32,
}

/// What a group's points may return of its `bound` over a substep, by what each claims of it.
/// Where the needs fit, each point gets its own and its weight's part of what is left; else each
/// gets its own up to one [`level`] times its weight, and the points of no weight get what the
/// others leave, each its own up to one level of theirs. They sum to the bound whatever the split.
fn shares(claims: &[Claim], bound: f32) -> impl Iterator<Item = f32> + '_ {
    let total: f32 = claims.iter().map(|claim| claim.need).sum();
    let fits = total <= bound;
    let spare = bound - total;
    let weights: f32 = claims.iter().map(|claim| claim.weight).sum();
    let (mut most, mut rest) = (0.0, 0.0);
    if !fits {
        most = level(claims.iter().copied(), bound);
        if claims.iter().any(|claim| claim.weight == 0.0) {
            let taken: f32 = (claims.iter())
                .map(|claim| claim.need.min(most * claim.weight))
                .sum();
            let left = (claims.iter().filter(|claim| claim.weight == 0.0)).map(|claim| Claim {
                weight: 1.0,
                ..*claim
            });
            rest = level(left, bound - taken);
        }
    }
    claims.iter().map(move |&Claim { need, weight }| {
        if fits && weights > 0.0 {
            need + spare * weight / weights
        } else if fits {
            need + spare / claims.len() as f32
        } else if weight > 0.0 {
            need.min(most * weight)
        } else {
            need.min(rest)
        }
    })
}

/// The most any of `claims` gets of a `bound` they pass between them, per unit of its weight, where
/// each gets its own up to that and they get the bound together: what the needs under it leave,
/// shared by the rest. Where those of some weight all have their own, the last level that gave it.
fn level(claims: impl Iterator<Item = Claim> + Clone, bound: f32) -> f32 {
    let mut level = 0.0;
    loop {
        let (mut left, mut over) = (bound, 0.0);
        for Claim { need, weight } in claims.clone() {
            if need <= level * weight {
                left -= need;
            } else {
                over += weight;
            }
        }
        // It only rises, by a need it passes each time; at the last one rounding may pass them all.
        let next = if over > 0.0 { left / over } else { level };
        if next <= level {
            return level;
        }
        level = next;
    }
}

/// Adds what each of `manifold`'s points carries to what it has returned, and keeps what the last
/// solve found for it; nothing for a manifold the step prepared no constraint for.
fn add_returned(manifold: &Manifold, records: &mut [Record], constraints: &ConstraintGraph) {
    let Some(constraint) = manifold.constraint(constraints) else {
        return;
    };
    for (record, point) in records[manifold.records()]
        .iter_mut()
        .zip(&constraint.points)
    {
        record.returned += point.normal_part.impulse;
        record.wanted = point.normal_part.wanted;
    }
}

/// Between a substep's two solves: keeps what the biased one found each point of a load to need,
/// its overlap's ask (the module doc). On one thread, though nothing ties one load to another: a
/// call walks at most one load for each loose body, side and tank, and tests each named group once
/// (DERIVED). Its price is not measured, and is in none this module cites (#416).
fn ask(mut bounds: ResMut<Bounds>, constraints: Res<ConstraintGraph>) {
    let Bounds {
        groups,
        members,
        manifolds,
        points,
        ..
    } = &mut *bounds;
    for group in groups.iter().filter(|group| group.load) {
        for &Joined { at, .. } in &members[group.members.clone()] {
            let manifold = &manifolds[at.manifold];
            // The step solves no point without a constraint.
            if let Some(constraint) = manifold.constraint(&constraints) {
                points[manifold.record(at.point)].asked =
                    need(&constraint.points[at.point].normal_part);
            }
        }
    }
}

/// Before each substep's solve: deals every group's bound over one substep to its points (the
/// module doc) and cuts what a point carries to its bound. In the step's first substep, which
/// follows no solve, a point needs what it carries from the step before. Another writer of the
/// substep's constraints orders itself against this system. A point in several groups takes the
/// least of their deals, which no order of the groups changes: what the others let it have is read
/// from the last substep's.
///
/// The groups are walked on one thread. Only that least ties them: a split would deal each group
/// apart and take the least per point after, and whether it pays is open. A call walks about
/// 4,882 group members and 1,358 constraint points (means in the junction rubble, MEASURED,
/// `.agents/scratch/reaction-bound-table-report.md`); were the module's whole price there
/// ([`account`]) this system's six calls a step, a call would take up to 0.22 ms, about 110 µs a
/// core split over two (DERIVED), above the region size [`account`] cites as not paying. Its
/// hosted price per call is not measured (#416).
pub(crate) fn deal(
    mut bounds: ResMut<Bounds>,
    mut constraints: ResMut<ConstraintGraph>,
    substeps: Res<SubstepCount>,
    mut claims: Local<Vec<Claim>>,
    mut deals: Local<Vec<Deal>>,
) {
    let dealt = match bounds.phase {
        Phase::Opened => false,
        Phase::Dealt => true,
        Phase::Naming | Phase::Located => panic!(
            "`deal` runs after `account` opens the substep: found {:?}",
            bounds.phase
        ),
    };
    bounds.phase = Phase::Dealt;
    if bounds.manifolds.is_empty() {
        return;
    }
    let Bounds {
        groups,
        members,
        manifolds,
        points,
        ..
    } = &mut *bounds;
    let substep = (substeps.0 as f32).recip();
    if dealt {
        for manifold in manifolds.iter() {
            add_returned(manifold, points, &constraints); // What the last substep applied.
        }
    }
    deals.clear();
    deals.resize(points.len(), Deal::RIGID);
    for (index, group) in groups.iter_mut().enumerate() {
        let members = &members[group.members.clone()];
        claims.clear();
        claims.extend(members.iter().map(|&Joined { at, lean, weight }| {
            let manifold = &manifolds[at.manifold];
            let need = match manifold.constraint(&constraints) {
                None => 0.0, // The step solves no such point.
                Some(constraint) => {
                    let record = &points[manifold.record(at.point)];
                    let needs = if group.load && dealt {
                        record.asked
                    } else {
                        need(&constraint.points[at.point].normal_part)
                    };
                    needs.min(record.deal.without(index)) * lean
                }
            };
            Claim { need, weight }
        }));
        group.dealt = group.most * substep;
        for (member, share) in members.iter().zip(shares(&claims, group.dealt)) {
            let record = manifolds[member.at.manifold].record(member.at.point);
            deals[record].take(index, share / member.lean);
        }
    }
    for (record, &deal) in points.iter_mut().zip(&*deals) {
        record.deal = deal;
    }
    for manifold in manifolds.iter() {
        let Some(constraint) = manifold.constraint_mut(&mut constraints) else {
            continue;
        };
        for (point, record) in (constraint.points.iter_mut()).zip(&points[manifold.records()]) {
            point.normal_part.max_impulse = record.deal.least;
            point.normal_part.impulse = point.normal_part.impulse.min(record.deal.least);
        }
    }
}

/// After the step's last solve: what the last substep and restitution applied
/// ([`Bounds::returned`]). One walk a step of the read manifolds' points, the walk [`deal`] makes
/// twice a call (once in the step's first).
fn read_bounds(mut bounds: ResMut<Bounds>, constraints: Res<ConstraintGraph>) {
    let Bounds {
        manifolds, points, ..
    } = &mut *bounds;
    for manifold in manifolds.iter() {
        add_returned(manifold, points, &constraints);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    /// A group reads, and a budget holds, exactly the points its writer named, however groups
    /// and budgets interleave and wherever a growing manifold moves its records: the systems
    /// inside the step reach a group's or a budget's points by its range alone, so a stray range
    /// deals one block's bound to another's points or counts another's work against it (the
    /// game's building model, `breakage::bounded`). Fixture: two contact pairs; a group on the
    /// first, a budget on the second, then a group on both whose point grows the first pair's
    /// manifold past the second's records, so its records move, then a second budget; each point
    /// returns a distinct power of two. Mutants: a group's range counted from after its points;
    /// a budget's range counted in the groups' members; a budget's range counted from the start.
    #[test]
    fn each_group_and_budget_holds_the_points_its_writer_named() {
        let at = |contact, point| At {
            contact: ContactId(contact),
            manifold: 0,
            point,
        };
        let member = |at, lean| Member { at, lean };
        let mut bounds = Bounds::default();
        let first = bounds.group(vec![member(at(1, 0), 1.0), member(at(1, 1), 0.5)], 1.0);
        bounds.budget(Entity::PLACEHOLDER, [at(2, 0), at(2, 1)], 1.0);
        let second = bounds.group(vec![member(at(2, 1), 1.0), member(at(1, 3), 0.25)], 1.0);
        bounds.budget(Entity::PLACEHOLDER, [at(1, 2)], 1.0);
        let returns = |n: u32| (1_u32 << n) as f32;
        let points = [at(1, 0), at(1, 1), at(1, 2), at(1, 3), at(2, 0), at(2, 1)];
        for (n, at) in (0..).zip(points) {
            let place = bounds.places[&(at.contact.0, at.manifold)];
            let record = bounds.manifolds[place].record(at.point);
            bounds.points[record].returned = returns(n);
        }
        assert_eq!(bounds.returned(first), returns(0) + 0.5 * returns(1));
        assert_eq!(bounds.returned(second), returns(5) + 0.25 * returns(3));
        let budgeted = |budget: usize| -> Vec<f32> {
            (bounds.budgeted[bounds.budgets[budget].points.clone()].iter())
                .map(|&located| bounds.record_of(located).returned)
                .collect()
        };
        assert_eq!(budgeted(0), [returns(4), returns(5)]);
        assert_eq!(budgeted(1), [returns(2)]);
    }

    /// A point is named before [`locate`] finds the step's constraints: one named after has no
    /// slot, so it would stay rigid with no failure, and the block it bounds would return more
    /// than its bonds (the game's building model). Fixture: `locate` run over a store with
    /// nothing named, then a point named. Mutant: `locate` setting its phase only once it has
    /// points.
    #[test]
    #[should_panic(expected = "before `locate`")]
    fn a_point_named_after_locate_is_a_bug() {
        let mut world = World::new();
        world.init_resource::<Bounds>();
        world.init_resource::<ConstraintGraph>();
        world.init_resource::<SolverBodies>();
        world.run_system_once(locate).unwrap();
        world.resource_mut::<Bounds>().read(At {
            contact: ContactId(1),
            manifold: 0,
            point: 0,
        });
    }

    /// A slot [`locate`] found that the constraint graph no longer holds is a bug, never a
    /// point with no constraint: a point so skipped is never dealt its bound, so its block
    /// returns more than its bonds unseen (the game's building model). Fixture: a group
    /// of one point whose manifold was found at a slot of an empty graph. Mutant: an unresolved
    /// slot read as no constraint.
    #[test]
    #[should_panic(expected = "keeps its slot")]
    fn a_slot_the_graph_no_longer_holds_is_a_bug() {
        let mut bounds = Bounds::default();
        let at = At {
            contact: ContactId(1),
            manifold: 0,
            point: 0,
        };
        let member = Member { at, lean: 1.0 };
        bounds.group(vec![member], 1.0);
        bounds.manifolds[0].slot = Some((0, 0));
        bounds.phase = Phase::Opened;
        let mut world = World::new();
        world.insert_resource(bounds);
        world.init_resource::<ConstraintGraph>();
        world.insert_resource(SubstepCount(6));
        world.run_system_once(deal).unwrap();
    }

    const MASS: f32 = 2.0;
    const BEFORE: f32 = 2.0;

    /// Fixture: a point of effective mass [`MASS`] kg whose bodies closed at [`BEFORE`] m/s
    /// before the substep, alone in a budget with `left` J at the substep's start. A solve, the
    /// biased one if `biased`, found `found` N·s where the point held `held`, the bodies closing
    /// at `closing` m/s before it; returns the increment [`limit`] applies and the impulse it
    /// keeps.
    fn solve(held: f32, found: f32, closing: f32, left: f32, biased: bool) -> (f32, f32) {
        use avian3d::dynamics::solver::softness_parameters::SoftnessCoefficients;
        let softness = SoftnessCoefficients {
            bias: 0.0,
            mass_scale: 1.0,
            impulse_scale: 0.0,
        };
        let mut part = ContactNormalPart {
            impulse: found,
            total_impulse: found,
            effective_mass: MASS,
            softness,
            max_impulse: f32::INFINITY,
            limit: 0,
            limit_state: [BEFORE, 0.0],
            wanted: found,
        };
        let mut body = SolverBody {
            limit_scratch: vec![left, 0.0],
            ..default()
        };
        let other = &mut SolverBody::default();
        let applied = limit(&mut part, &mut body, other, closing, found - held, biased);
        (applied, part.impulse)
    }

    /// Where a point's impulse would do more work than its budget has left, a relax solve takes
    /// back no hold: it cuts only a rise, never under what the point held entering it, and a
    /// rise past the hold does no more than is left; a biased solve cuts to the impulse that
    /// does what is left, under the hold included. The game's building model relies on the hold
    /// (`breakage::bounded`; its reason, the module doc's **Work**). Fixture ([`solve`]): a point
    /// rising from 1 to 3 N·s at 1.5 m/s before the solve (3.75 J) on budgets of 2 J (the cut
    /// above the hold), 1 J (under it) and 10 J (no cut), and falling from 3 to 1 N·s at 0.5 m/s
    /// (1.75 J) on 1 J.
    /// Mutants: the flag ignored, either way; a rise in a relax solve left whole.
    #[test]
    fn a_relax_solve_takes_nothing_back() {
        // Resolution: the root and the work are a dozen f32 operations on numbers under 8.
        let rounding = 12.0 * 8.0 * f32::EPSILON;
        // The law (module doc): `p` ends the solve closing at the speed before it, less what
        // the point's impulse moves.
        let does =
            |p: f32, held: f32, closing: f32| 0.5 * p * (BEFORE + closing + (held - p) / MASS);
        for (held, found, closing, left) in [
            (1.0, 3.0, 1.5, 2.0),
            (1.0, 3.0, 1.5, 1.0),
            (1.0, 3.0, 1.5, 10.0),
            (3.0, 1.0, 0.5, 1.0),
        ] {
            for biased in [true, false] {
                let (applied, kept) = solve(held, found, closing, left, biased);
                let work = does(kept, held, closing);
                let case = format!("held {held}, found {found}, left {left}, biased {biased}");
                assert!(kept <= found, "{case}: kept {kept}");
                if does(found, held, closing) <= left {
                    assert_eq!(kept, found, "{case}");
                } else if biased {
                    assert!(
                        (work - left).abs() < rounding,
                        "{case}: kept {kept} does {work}"
                    );
                } else {
                    assert!(
                        applied >= found.min(held) - held
                            && (kept <= held || work < left + rounding),
                        "{case}: applied {applied}, kept {kept} does {work}"
                    );
                }
            }
        }
    }

    /// A budget that opened the substep with nothing left has its points cut to nothing by the
    /// biased solve, whatever work they would do, so the relax solve behind it holds nothing:
    /// a budget whose count has reached its work returns nothing for the rest of the step. The
    /// game's building model relies on it (`breakage::bounded`): a block whose bonds have done
    /// their work parts at the step's end and holds nothing until then. Fixture ([`solve`]): a
    /// point pushing its bodies apart, 1 N·s rising to 3 N·s at 3 m/s apart before the solve, so
    /// that what it found does −3 J, under what is left; and its relax solve, which finds 3 N·s
    /// where the biased one left nothing; on budgets of nothing and of 1 J under it. Mutant: the
    /// spent check dropped (the push does less than is left and is kept, and the relax solve
    /// keeps its hold).
    #[test]
    fn a_spent_budget_holds_nothing() {
        for left in [0.0, -1.0] {
            for (held, biased) in [(1.0, true), (0.0, false)] {
                let (applied, kept) = solve(held, 3.0, -3.0, left, biased);
                assert!(
                    kept == 0.0 && applied == -held,
                    "left {left}, held {held}, biased {biased}: applied {applied}, kept {kept}"
                );
            }
        }
    }

    /// The points' bounds sum to the group's, whatever the split, so a group never returns more
    /// than its bound in a substep; and a point goes short of its need only where none gets more
    /// than it for its weight, one of no weight only where no other goes past its need. Relied on
    /// by the game's building model: a block's points return its bonds' bound between them, and a
    /// body beside a heavier press is held while each of its points needs no more than the heavier
    /// one's get (`debris::press`); and by its tracks, whose rows on a loose body return the belt's
    /// whole load on it, what one clear of the belt leaves with the rest
    /// (`track::contact::run_face`). What no point needs goes by weight, so a load lands where its
    /// law presses it before any solve has asked; a body the law does not load, a bound of nothing
    /// over points of no weight, is returned nothing. Fixture: what four points need of a bound of
    /// 8, even, weighted and with one of no weight. Mutants: a spare split by weights that sum to
    /// none, whose share is no number and bounds nothing; what is left handed whole to each short
    /// point (the sum passes the bound); the spare shared evenly whatever the weights; every point
    /// cut alike past the bound (one that needs little goes short beside one that gets more); the
    /// level left where the first pass puts it, or what the weighted points leave kept from the one
    /// of none (the sum falls short); the weights ignored.
    #[test]
    fn a_groups_bound_is_dealt_whole_and_no_point_goes_short_beside_one_that_gets_more() {
        let bound = 8.0_f32;
        let rounding = 8.0 * bound * f32::EPSILON;
        for weights in [
            [1.0, 1.0, 1.0, 1.0],
            [3.0, 1.0, 1.0, 1.0],
            [0.0, 2.0, 1.0, 1.0],
        ] {
            for needs in [
                [0.0, 0.0, 0.0, 0.0],
                [6.0, 0.0, 0.0, 0.0],
                [4.0, 4.0, 0.0, 0.0],
                [9.0, 3.0, 0.0, 0.0],
                [900.0, 900.0, 0.1, 0.0],
                [900.0, 3.0, 2.0, 0.1],
                [5.0, 5.0, 5.0, 5.0],
            ] {
                let claims: Vec<Claim> = (needs.into_iter().zip(weights))
                    .map(|(need, weight)| Claim { need, weight })
                    .collect();
                let dealt: Vec<f32> = shares(&claims, bound).collect();
                let sum: f32 = dealt.iter().sum();
                assert!(
                    (sum - bound).abs() < rounding,
                    "{claims:?}: {dealt:?} sum to {sum}"
                );
                if needs.iter().sum::<f32>() <= bound {
                    let spare = bound - needs.iter().sum::<f32>();
                    for (claim, dealt) in claims.iter().zip(&dealt) {
                        let part = spare * claim.weight / weights.iter().sum::<f32>();
                        assert!(
                            (dealt - claim.need - part).abs() < rounding,
                            "{claims:?} fit the bound with {spare} to spare: {dealt:?}"
                        );
                    }
                    continue;
                }
                let most = (claims.iter().zip(&dealt))
                    .filter(|(claim, _)| claim.weight > 0.0)
                    .map(|(claim, dealt)| dealt / claim.weight)
                    .fold(0.0, f32::max);
                let short = |claim: &Claim, dealt: f32| dealt < claim.need - rounding;
                let weighted_short = (claims.iter().zip(&dealt))
                    .any(|(claim, &dealt)| claim.weight > 0.0 && short(claim, dealt));
                for (claim, &dealt) in claims.iter().zip(&dealt) {
                    if claim.weight > 0.0 {
                        assert!(
                            !short(claim, dealt) || dealt >= most * claim.weight - rounding,
                            "{claims:?}: {claim:?} is dealt {dealt} beside {most} a weight"
                        );
                    } else {
                        assert!(
                            !weighted_short || dealt <= rounding,
                            "{claims:?}: {claim:?} is dealt {dealt} beside one that goes short"
                        );
                    }
                }
            }
        }
        for needs in [[0.0; 4], [6.0, 0.0, 3.0, 0.1]] {
            let claims = needs.map(|need| Claim { need, weight: 0.0 });
            let dealt: Vec<f32> = shares(&claims, 0.0).collect();
            assert_eq!(dealt, [0.0; 4], "{claims:?} share a bound of nothing");
        }
    }
}
