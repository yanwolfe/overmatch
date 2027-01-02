//! Every crumb there is, found by what carries it: a frame visits the crumbs on and near what moves,
//! however many lie elsewhere. And the one budget they all share. NONE GOES WHILE IT STANDS OUT: what would
//! be missed least at rest sinks away long before there is no room ([`Crumbs::review`]), and what breaks
//! meanwhile takes what room there is ([`Crumbs::room`]).

use bevy::platform::collections::{HashMap, HashSet};
use bevy::prelude::*;

use super::bodies::Body;
use super::draw::Records;
use super::fine::Floor;
use super::flight::{Flight, RESTS_M};
use super::matter::Budget;
use super::stack::Other;
use super::{Crumb, Laid, Part, Place};
use crate::fill::NODE;

/// Resolution: the side of a terrain square, m: a belt's own width spans one or two, so it is
/// handed few crumbs it does not meet.
const SQUARE_M: f32 = 1.0;
/// Resolution: how often what is drawn, and how finely, is weighed again, s.
pub(super) const REVIEW_S: f32 = 0.25;
/// Resolution: of the eighths of a budget, how many may stay, and how many only lumps and the least that a
/// break is owed take. What stays is what sinks when more breaks, so the two eighths between them are what a
/// house may shed before the first of it has sunk: 2,048 bits at the least (DERIVED).
const AT_REST: usize = 5;
const OWED: usize = 1;
/// Resolution: how long a bit that came loose is the last to be saved on, s.
pub(super) const FRESH_S: f32 = 2.0;
/// Resolution: one this old is missed as little as a new one twice as far away, and an older one no less, s:
/// what lies before the eye stays, however long it has.
const OLD_S: f32 = 30.0;
/// Resolution: how many times nearer a loose bit must lie to outlast one of a bed as old. Where a bed is gone
/// the mound is bare, and where a loose one is there is another under it.
const BEDS_LAST: f32 = 2.0;
/// Resolution: how fast one sinks into what it lies on, m/s: too slow to be seen to move. A brick that lies
/// flat on the ground is gone in a second (DERIVED).
pub(super) const SINKS_M_S: f32 = 0.06;
/// Resolution: how much larger in view another must be to take a crumb's near form from it, so that two
/// alike do not change places at every review.
const STAYS: f32 = 1.25;

/// How little one that lies `away` m from the eye would be missed, `age_s` after it came loose, and whether
/// it is `laid` in a bed: the more the less.
fn spared(away: f32, age_s: f32, laid: bool) -> f32 {
    let missed = if laid { BEDS_LAST } else { 1.0 };
    away * (1.0 + (age_s / OLD_S).min(1.0)) / missed
}

fn square(at: Vec3) -> IVec2 {
    (at.xz() / SQUARE_M).floor().as_ivec2()
}

/// What carries a crumb.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Bed {
    /// Nothing: it moves by itself, or it melts.
    Air,
    Melting,
    /// A site and its chunk.
    Chunk(usize, usize),
    /// One square of the terrain: what came to rest on it, and what the rubble on it brought up.
    Ground(IVec2),
    Laid(IVec2),
    /// The body of this number.
    Body(u32),
}

impl Bed {
    /// What carries `crumb`; nothing carries a lost one.
    fn of(crumb: &Crumb) -> Option<Self> {
        match crumb.place {
            Place::Air(_) => Some(Self::Air),
            Place::Melting(_) => Some(Self::Melting),
            Place::Part(part) => Some(Self::Body(part.body)),
            Place::On(rest) => Some(Self::Chunk(rest.site, rest.chunk)),
            Place::Ground(_) => Some(Self::Ground(square(crumb.at))),
            Place::Laid(_) => Some(Self::Laid(square(crumb.at))),
            Place::Lost => None,
        }
    }

    /// The square of the terrain `at` is over, as what comes to rest on it is filed.
    pub(super) fn under(at: Vec3) -> Self {
        Self::Ground(square(at))
    }

    /// The squares of the terrain within `reach` of `at`, as `bed` names them.
    pub(super) fn squares(
        bed: fn(IVec2) -> Self,
        at: Vec3,
        reach: f32,
    ) -> impl Iterator<Item = Self> {
        let (low, high) = (square(at - reach), square(at + reach));
        (low.x..=high.x).flat_map(move |x| (low.y..=high.y).map(move |z| bed(IVec2::new(x, z))))
    }
}

/// Every crumb there is.
#[derive(Default)]
pub(super) struct Crumbs {
    /// A lost one's place is the next one's.
    pub(super) all: Vec<Crumb>,
    lost: Vec<usize>,
    /// The index of each crumb something carries, once, under that. [`Self::wake`] hands it out, and
    /// whoever took it files it again.
    beds: HashMap<Bed, Vec<usize>>,
    pub(super) records: Records,
    /// The longest half side of any crumb shed, m.
    pub(super) reach: f32,
    /// Running time, and when it was last reviewed, s.
    pub(super) clock_s: f32,
    reviewed_s: f32,
    /// Where they are seen from.
    pub(super) eye: Vec3,
    /// How little the one that would be missed least of what stays would be, as [`spared`] has it, when last
    /// reviewed.
    least: f32,
}

impl Crumbs {
    /// How many there are.
    pub(super) fn count(&self) -> usize {
        self.all.len() - self.lost.len()
    }

    /// How many move by themselves.
    pub(super) fn flying(&self) -> usize {
        self.on(Bed::Air)
    }

    /// How many `bed` carries.
    pub(super) fn on(&self, bed: Bed) -> usize {
        self.beds.get(&bed).map_or(0, Vec::len)
    }

    /// How many more `budget` has room for.
    pub(super) fn room(&self, budget: &Budget) -> usize {
        budget.bits().saturating_sub(self.count())
    }

    /// And how many of those are owed to no one.
    pub(super) fn spare(&self, budget: &Budget) -> usize {
        (self.room(budget)).saturating_sub(budget.bits() / 8 * OWED)
    }

    /// Whether a bed of `more` bits, `away` m from the eye, is laid: where it may stay, or else would be missed
    /// more than what lies somewhere at rest, which then sinks for it.
    pub(super) fn lays(&self, more: usize, away: f32, budget: &Budget) -> bool {
        let stays = self.count() + more <= budget.bits() / 8 * AT_REST;
        more <= self.spare(budget) && (stays || spared(away, 0.0, true) < self.least)
    }

    /// This crumb, here: the one way small rubble comes into being. Whether `budget` has room for it.
    pub(super) fn shed(&mut self, mut crumb: Crumb, budget: &Budget) -> bool {
        if self.room(budget) == 0 {
            return false;
        }
        self.reach = self.reach.max(crumb.half.max_element());
        crumb.born_s = self.clock_s;
        let i = self.lost.pop().unwrap_or(self.all.len());
        let near = self.records.taken_near() < budget.near;
        crumb.record = self.records.take(i, near);
        if i == self.all.len() {
            self.all.push(crumb);
        } else {
            self.all[i] = crumb;
        }
        self.file(i);
        true
    }

    /// Those that came up by `node`.
    fn bed_of(&self, node: IVec2) -> impl Iterator<Item = usize> {
        let at = (node.as_vec2() * NODE).extend(0.0).xzy();
        (Bed::squares(Bed::Laid, at, NODE / 2.0))
            .flat_map(|bed| self.beds.get(&bed).into_iter().flatten().copied())
            .filter(move |&i| matches!(self.all[i].place, Place::Laid(laid) if laid.node == node))
    }

    /// Whether a bed lies by `node`.
    pub(super) fn has_bed(&self, node: IVec2) -> bool {
        self.bed_of(node).next().is_some()
    }

    /// File crumb `i` under what carries it now; a lost one makes room for another.
    pub(super) fn file(&mut self, i: usize) {
        if let Some(bed) = Bed::of(&self.all[i]) {
            self.beds.entry(bed).or_default().push(i);
            return;
        }
        if let Some(record) = self.all[i].record.take() {
            self.records.give(record);
        }
        self.lost.push(i);
    }

    /// Move `bed`'s crumbs into `awake`, each to be filed again.
    pub(super) fn wake(&mut self, bed: Bed, awake: &mut Vec<usize>) {
        if let Some(lying) = self.beds.get_mut(&bed) {
            awake.append(lying);
        }
    }

    /// The bits `beds` carry that others lie on, as far as they reach `within` m of `at`.
    pub(super) fn lying(
        &self,
        beds: impl Iterator<Item = Bed>,
        (at, within): (Vec3, f32),
    ) -> impl Iterator<Item = (usize, Other)> {
        beds.flat_map(move |bed| self.beds.get(&bed).into_iter().flatten())
            .map(move |&i| (i, &self.all[i]))
            .filter(move |(_, crumb)| crumb.at.distance(at) < within + crumb.half.length())
            .filter_map(|(i, crumb)| Some((i, Other::at_rest(crumb)?)))
    }

    /// The bits `body` holds.
    pub(super) fn held_by(&self, body: &Body) -> &[usize] {
        (self.beds.get(&Bed::Body(body.id))).map_or(&[], Vec::as_slice)
    }

    /// Lets go of what `beds` carry that lay over one gone from `at`, which reached so far from there, m: it
    /// comes to rest again where it is held.
    pub(super) fn let_fall(&mut self, beds: impl Iterator<Item = Bed>, (at, reach): (Vec3, f32)) {
        let over = (self.lying(beds, (at, reach)))
            .map(|(i, _)| i)
            .filter(|&i| self.all[i].at.y > at.y)
            .collect();
        self.let_go(over);
    }

    /// Lets go of what `beds` carry that lay on `body`, which moved in these `dt` s, or that it came to stand in.
    pub(super) fn give_way(&mut self, beds: impl Iterator<Item = Bed>, body: &Body, dt: f32) {
        let about = (body.drawn.translation.into(), body.reach());
        let held: Vec<Other> = (self.held_by(body).iter())
            .filter_map(|&i| Other::held(&self.all[i], body))
            .collect();
        let met = (self.lying(beds, about))
            .map(|(i, _)| i)
            .filter(|&i| held.iter().any(|brick| brick.nears(&self.all[i], dt)))
            .collect();
        self.let_go(met);
    }

    /// Lets go of those of `lifted` that came to stand in another at rest: the floor rose more under the one than
    /// under the other.
    pub(super) fn lift_apart(&mut self, lifted: &[usize]) {
        let stuck = (lifted.iter().copied())
            .filter(|&i| {
                let crumb = &self.all[i];
                let Some(own) = Other::at_rest(crumb) else {
                    return false;
                };
                let (at, reach) = (crumb.at, crumb.half.length());
                let beds = Bed::squares(Bed::Ground, at, reach + self.reach);
                (self.lying(beds, (at, reach))).any(|(k, other)| {
                    // The shorter way apart of the two: neither goes down.
                    let its = own.deep(&self.all[k], (self.all[k].at, self.all[k].turn), 0.0);
                    k != i && other.deep(crumb, (at, crumb.turn), 0.0).min(its) > RESTS_M
                })
            })
            .collect();
        self.let_go(stuck);
    }

    /// These, at rest, move by themselves from now on, and so does what lies on them: one at rest over one that moves
    /// would be met as what that lies under.
    fn let_go(&mut self, mut lying: Vec<usize>) {
        while let Some(i) = lying.pop() {
            let Some(other) = Other::at_rest(&self.all[i]) else {
                continue; // It lay on two of them.
            };
            let (at, reach) = (self.all[i].at, self.all[i].half.length());
            let own = Bed::of(&self.all[i]).filter(|bed| matches!(bed, Bed::Chunk(..)));
            let beds = Bed::squares(Bed::Ground, at, reach + self.reach).chain(own);
            let over = (self.lying(beds, (at, reach)))
                .map(|(k, _)| k)
                .filter(|&k| self.all[k].at.y > at.y && other.nears(&self.all[k], 0.0));
            lying.extend(over);
            self.unfile(i);
            self.all[i].place = Place::falling(Vec3::ZERO);
            self.file(i);
        }
    }

    /// Crumb `i` is drawn differently than it was.
    pub(super) fn redraw(&mut self, i: usize) {
        if let Some(record) = self.all[i].record {
            self.records.redraw(record);
        }
    }

    /// Move `body`'s bricks with it.
    pub(super) fn carry(&mut self, body: &Body) {
        let bed = Bed::Body(body.id);
        let own = self.beds.remove(&bed).unwrap_or_default();
        for &i in &own {
            let crumb = &mut self.all[i];
            let Place::Part(part) = crumb.place else {
                unreachable!("only its own bricks are filed under a body");
            };
            crumb.at = body.drawn * part.at;
            crumb.turn = body.drawn.rotation * part.turn;
            self.redraw(i);
        }
        if !own.is_empty() {
            self.beds.insert(bed, own);
        }
    }

    /// `body` is no more: its bricks over the fine rubble go as `leaves` says, and the rest of it is that.
    pub(super) fn loosen(
        &mut self,
        body: &Body,
        floor: Floor,
        mut leaves: impl FnMut(&Crumb) -> Flight,
    ) {
        for i in self.beds.remove(&Bed::Body(body.id)).unwrap_or_default() {
            let crumb = &mut self.all[i];
            let brick = matches!(crumb.place, Place::Part(Part { brick: true, .. }));
            crumb.place = if brick && crumb.at.y > floor.height_at(crumb.at.xz()) {
                Place::Air(leaves(crumb))
            } else {
                Place::Lost
            };
            crumb.born_s = self.clock_s;
            self.redraw(i);
            self.file(i);
        }
    }

    /// What `bed` carries is drawn no more.
    pub(super) fn hide(&mut self, bed: Bed) {
        for i in self.beds.remove(&bed).unwrap_or_default() {
            self.all[i].place = Place::Lost;
            self.file(i);
        }
    }

    /// Whether it is time to weigh again what is drawn.
    pub(super) fn is_due(&mut self) -> bool {
        let due = self.clock_s - self.reviewed_s >= REVIEW_S;
        if due {
            self.reviewed_s = self.clock_s;
        }
        due
    }

    /// Keeps what is drawn within `budget`. What looks largest from the eye has the near forms, what came
    /// loose last before all. Past what may stay, what would be missed least goes: at rest it sinks into what it
    /// lies on, and a bed goes whole, as the fine rubble comes up over it: the nodes of those. What still flies or
    /// has just come loose goes at a later review, and what a body holds goes with that, but nothing nearer in their
    /// place. It does by the nodes that are `bare` already.
    pub(super) fn review(&mut self, budget: &Budget, bare: impl Fn(IVec2) -> bool) -> Vec<IVec2> {
        let mut all = Vec::new();
        for (i, crumb) in self
            .all
            .iter()
            .enumerate()
            .filter(|(_, crumb)| !matches!(crumb.place, Place::Melting(_) | Place::Lost))
        {
            let laid = match crumb.place {
                Place::Laid(laid) => Some(laid.node),
                _ => None,
            };
            if laid.is_some_and(&bare) {
                continue;
            }
            let age_s = self.clock_s - crumb.born_s;
            let spared = spared(crumb.at.distance(self.eye), age_s, laid.is_some());
            all.push((spared, i));
        }
        let over = all.len().saturating_sub(budget.bits() / 8 * AT_REST);
        let first = |a: &(f32, usize), b: &(f32, usize)| b.0.total_cmp(&a.0);
        if over > 0 {
            all.select_nth_unstable_by(over, first);
        }
        all[..over].sort_unstable_by(first);
        let mut bared: HashSet<IVec2> = HashSet::default();
        let now = self.clock_s;
        let (mut gone, mut going) = (0, all.iter());
        while gone < over
            && let Some(&(_, i)) = going.next()
        {
            let waits = |crumb: &Crumb| !crumb.rests() || now - crumb.born_s < FRESH_S;
            match self.all[i].place {
                _ if waits(&self.all[i]) => gone += 1,
                Place::Laid(Laid { node, .. }) => {
                    if bared.insert(node) {
                        let bed = self.bed_of(node).filter(|&i| !waits(&self.all[i]));
                        gone += bed.count();
                    }
                }
                _ => {
                    self.melt(i);
                    gone += 1;
                }
            }
        }
        self.least = going.fold(0.0, |least, &(spared, _)| spared.max(least));
        let mut seen = Vec::new();
        for (i, crumb) in self.all.iter().enumerate() {
            if matches!(crumb.place, Place::Lost) {
                continue;
            }
            let had = crumb.record.is_some_and(|record| self.records.near(record));
            let looks = if self.clock_s - crumb.born_s < FRESH_S {
                f32::INFINITY
            } else {
                crumb.half.x / crumb.at.distance(self.eye).max(1.0)
            };
            seen.push((if had { looks * STAYS } else { looks }, i));
        }
        let near = budget.near.min(seen.len());
        if near < seen.len() {
            seen.select_nth_unstable_by(near, |a, b| b.0.total_cmp(&a.0));
        }
        // Those that change give theirs back first, so that there is one for each.
        let changes: Vec<(usize, bool)> = (seen.iter().enumerate())
            .map(|(rank, &(_, i))| (i, rank < near))
            .filter(|&(i, near)| {
                (self.all[i].record).is_none_or(|record| self.records.near(record) != near)
            })
            .collect();
        for &(i, _) in &changes {
            if let Some(record) = self.all[i].record.take() {
                self.records.give(record);
            }
        }
        for (i, near) in changes {
            self.all[i].record = self.records.take(i, near);
        }
        bared.into_iter().collect()
    }

    /// Lets what the fine rubble did not cover of the bed by `node` sink, once that has come up there.
    pub(super) fn melt_bed(&mut self, node: IVec2) {
        let bed: Vec<usize> = self.bed_of(node).collect();
        for i in bed {
            self.melt(i);
        }
    }

    /// Takes crumb `i` from what carries it; whoever did files it again.
    fn unfile(&mut self, i: usize) {
        let bed = Bed::of(&self.all[i]).expect("only what something carries is taken from it");
        let lying = (self.beds.get_mut(&bed)).expect("each is filed under its bed");
        let at = (lying.iter()).position(|&one| one == i);
        lying.swap_remove(at.expect("each is filed once"));
    }

    /// Lets crumb `i`, at rest, sink into the chunk that carries it, or the ground.
    pub(super) fn melt(&mut self, i: usize) {
        self.unfile(i);
        let crumb = &mut self.all[i];
        crumb.place = Place::Melting(match crumb.place {
            Place::On(rest) => crumb.at.y - rest.off,
            _ => f32::NEG_INFINITY,
        });
        self.file(i);
    }
}

#[cfg(test)]
mod tests {
    use super::super::matter;
    use super::*;
    use crate::settings::RubbleDetail;

    /// A crumb at rest on the ground, or one of the bed by its node, `away` m along x.
    fn lie(crumbs: &mut Crumbs, budget: &Budget, away: f32, laid: bool) {
        let matter = matter::matter("Brick").expect("the shipped brick sheds rubble");
        let at = Vec3::X * away;
        let place = if laid {
            Place::Laid(Laid {
                node: (at.xz() / NODE).round().as_ivec2(),
                from: 0.0,
                to: 0.0,
                lies: 0.0,
            })
        } else {
            Place::Ground(0.0)
        };
        assert!(crumbs.shed(Crumb::fixture(matter, at, place), budget));
    }

    fn melting(crumb: &Crumb) -> bool {
        matches!(crumb.place, Place::Melting(_))
    }

    /// WHAT LIES FARTHEST SINKS WHILE THERE IS STILL ROOM, AND WHAT CAME LOOSE LAST DOES NOT. Mutants: one
    /// taken away at once; the nearest molten; one that has just come loose molten, or a nearer one in its
    /// place; a crumb left filed where it lay, which is then moved twice; a review that starts at a full budget.
    #[test]
    fn the_farthest_at_rest_melts_and_the_fresh_stays() {
        let budget = matter::budget(RubbleDetail::Low);
        let mut crumbs = Crumbs::default();
        // Fixture: a little less than there is room for, a hand apart, and the last few fresh and farthest.
        let (fresh, all) = (10, budget.bits() - 100);
        for i in 0..all {
            if i == all - fresh {
                crumbs.clock_s += 2.0 * FRESH_S;
            }
            lie(&mut crumbs, budget, i as f32 * 0.1, false);
        }
        assert!(crumbs.review(budget, |_| false).is_empty());
        let melts: Vec<f32> = (crumbs.all.iter().filter(|crumb| melting(crumb)))
            .map(|crumb| crumb.at.x)
            .collect();
        assert_eq!(melts.len(), all - budget.bits() / 8 * AT_REST - fresh);
        assert_eq!(crumbs.count(), all);
        let nearest = melts.iter().copied().fold(f32::INFINITY, f32::min);
        for crumb in &crumbs.all {
            let young = crumbs.clock_s - crumb.born_s < FRESH_S;
            assert!(melting(crumb) != (young || crumb.at.x < nearest));
        }
        let mut filed: Vec<usize> = Vec::new();
        for (bed, lying) in &crumbs.beds {
            assert!((lying.iter()).all(|&i| Bed::of(&crumbs.all[i]) == Some(*bed)));
            filed.extend(lying);
        }
        filed.sort_unstable();
        assert!(filed.into_iter().eq(0..all));
        // What is nearest, and what is fresh, is drawn in its near form, and no more than there is room for.
        let near = |crumb: &Crumb| (crumb.record).is_some_and(|at| crumbs.records.near(at));
        assert_eq!(
            crumbs.all.iter().filter(|crumb| near(crumb)).count(),
            budget.near
        );
        assert!(near(&crumbs.all[0]) && near(&crumbs.all[all - 1]));
    }

    /// WHAT LIES BEFORE THE EYE STAYS, HOWEVER LONG IT HAS, WHEN A HOUSE FALLS FAR OFF. Mutants: an age that
    /// counts without limit; a bed that far off missed like one before the eye.
    #[test]
    fn what_has_lain_near_for_long_outlasts_what_is_new_far_off() {
        let budget = matter::budget(RubbleDetail::Low);
        let mut crumbs = Crumbs::default();
        // Fixture: for an hour half of what there is room for, loose, 15 m away, then as much at 100 m, of a
        // bed.
        let half = budget.bits() / 2;
        for _ in 0..half {
            lie(&mut crumbs, budget, 15.0, false);
        }
        crumbs.clock_s += 3600.0;
        for i in 0..half {
            lie(&mut crumbs, budget, 100.0 + i as f32 * 0.01, true);
        }
        crumbs.clock_s += 2.0 * FRESH_S;
        let bared = crumbs.review(budget, |_| false);
        assert!(!bared.is_empty() && !crumbs.all.iter().any(melting));
    }

    /// A MOUND KEEPS ITS BRICKS WHILE THERE ARE LOOSE ONES TO GIVE: a stretch of it gone bare reads as a slab,
    /// and one brick fewer on top of it is not missed. Mutant: what is laid ranked with what is loose.
    #[test]
    fn a_bed_outlasts_what_lies_loose_on_it() {
        let budget = matter::budget(RubbleDetail::Low);
        let mut crumbs = Crumbs::default();
        // Fixture: full, from 10 m away to as far again, every other one loose.
        for i in 0..budget.bits() {
            let away = 10.0 * (1.0 + i as f32 / budget.bits() as f32);
            lie(&mut crumbs, budget, away, i % 2 == 0);
        }
        crumbs.clock_s += 2.0 * FRESH_S;
        assert!(crumbs.review(budget, |_| false).is_empty());
        assert!(crumbs.all.iter().any(melting));
    }

    /// A BED GOES WHOLE, THE FARTHEST FIRST, AND STANDS UNTIL THE FINE RUBBLE HAS COME UP OVER IT: bricks that
    /// sink before leave a dip a tank would be seen through. Mutants: its bricks molten at once; one taken out
    /// of it; those on their way out not counted so, and as many more chosen at the next review.
    #[test]
    fn a_bed_goes_whole_and_stands_until_it_is_covered() {
        for detail in RubbleDetail::ORDER {
            let budget = matter::budget(detail);
            let mut crumbs = Crumbs::default();
            // Fixture: full of beds of four bits, one at each node of a row that leads away from the eye.
            let nodes = budget.bits() / 4;
            for i in 0..budget.bits() {
                lie(&mut crumbs, budget, (i / 4) as f32 * NODE, true);
            }
            crumbs.clock_s += 2.0 * FRESH_S;
            let mut bared = crumbs.review(budget, |_| false);
            bared.sort_unstable_by_key(|node| node.x);
            let first = nodes - bared.len();
            let farthest = (first..nodes).map(|x| IVec2::X * x as i32);
            assert!(bared.iter().copied().eq(farthest), "{detail:?}");
            assert!(first * 4 <= budget.bits() / 8 * AT_REST, "{detail:?}");
            assert!(!crumbs.all.iter().any(melting), "{detail:?}");
            let again = crumbs.review(budget, |node| bared.contains(&node));
            assert!(again.is_empty(), "{detail:?}: {} more", again.len());
            for &node in &bared {
                crumbs.melt_bed(node);
                assert!(!crumbs.has_bed(node), "{detail:?}");
            }
            let molten = crumbs.all.iter().filter(|crumb| melting(crumb)).count();
            assert_eq!(molten, 4 * bared.len(), "{detail:?}");
        }
    }

    /// WHERE THERE IS LITTLE ROOM A BED IS LAID ONLY IF IT WOULD BE MISSED MORE THAN WHAT LIES SOMEWHERE, AND
    /// NEVER IN THE ROOM THE NEXT BREAK IS OWED. Mutants: the nearest and the farthest alike; that room taken.
    #[test]
    fn a_bed_far_off_takes_no_room_from_a_nearer_one() {
        let budget = matter::budget(RubbleDetail::Low);
        let mut crumbs = Crumbs::default();
        // Fixture: as many as may stay, loose, 20 m away.
        for _ in 0..budget.bits() / 8 * AT_REST {
            assert!(crumbs.lays(1, 1000.0, budget));
            lie(&mut crumbs, budget, 20.0, false);
        }
        crumbs.clock_s += 2.0 * FRESH_S;
        crumbs.review(budget, |_| false);
        assert!(crumbs.lays(1, 10.0, budget) && !crumbs.lays(1, 1000.0, budget));
        while crumbs.lays(1, 10.0, budget) {
            lie(&mut crumbs, budget, 10.0, true);
        }
        assert_eq!(crumbs.room(budget), budget.bits() / 8 * OWED);
    }
}
