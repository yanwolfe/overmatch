//! Every crumb there is, found by what carries it: a frame visits the crumbs on and near what moves,
//! however many lie elsewhere. And the one budget they all share: what has lain farthest and longest melts
//! while there is still room ([`Crumbs::review`]), and once there is none gives its place to a new one
//! ([`Crumbs::make_room`]).

use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use super::bodies::Body;
use super::draw::Records;
use super::fine::Floor;
use super::flight::Flight;
use super::matter::Budget;
use super::{Crumb, Laid, Melting, Part, Place};
use crate::fill::NODE;

/// Resolution: the side of a terrain square, m: a belt's own width spans one or two, so it is
/// handed few crumbs it does not meet.
const SQUARE_M: f32 = 1.0;
/// Resolution: how often what is drawn, and how finely, is weighed again, s.
pub(super) const REVIEW_S: f32 = 0.25;
/// Resolution: the share of the budget kept free for what breaks next: 768 bits of the least (DERIVED),
/// which is more than one break takes.
const SPARE: usize = 8;
/// Resolution: how long a bit that came loose is the last to be saved on, s.
pub(super) const FRESH_S: f32 = 2.0;
/// Resolution: a bit this old melts as soon as a new one twice as far away, s.
const OLD_S: f32 = 30.0;
/// Resolution: how long one takes to melt into what it lies on, s: too slow to be seen to move.
pub(super) const MELTS_S: f32 = 1.5;
/// Resolution: how much larger in view another must be to take a crumb's near form from it, so that two
/// alike do not change places at every review.
const STAYS: f32 = 1.25;

/// Resolution: how many times nearer a loose bit must lie to outlast one of a bed as old. Where a bed is gone
/// the mound is bare, and where a loose one is there is another under it.
const BEDS_LAST: f32 = 4.0;

/// How little one that lies `away` m from the eye would be missed, `age_s` after it came loose, and whether
/// it is `laid` in a bed: the more the less.
fn spared(away: f32, age_s: f32, laid: bool) -> f32 {
    let missed = if laid { BEDS_LAST } else { 1.0 };
    away * (1.0 + age_s / OLD_S) / missed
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

/// One that may go.
#[derive(Clone, Copy)]
struct Goes {
    when: When,
    /// As [`spared`] has it.
    spared: f32,
    crumb: usize,
    /// That one's number: another may have its place by now.
    id: u32,
}

/// What goes before what, the last first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum When {
    Fresh,
    AtRest,
    Melting,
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
    /// How many were ever shed.
    made: u32,
    /// Those that would go, the first last. One that has moved on since it was ranked is passed over.
    going: Vec<Goes>,
    /// The nodes whose bed is gone since this was last read.
    pub(super) bared: Vec<IVec2>,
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

    /// This crumb, here: the one way small rubble comes into being. Whether `budget` has room for it, or
    /// another could make some.
    pub(super) fn shed(&mut self, mut crumb: Crumb, budget: &Budget) -> bool {
        if !self.make_room(1, None, budget) {
            return false;
        }
        self.reach = self.reach.max(crumb.half.max_element());
        (crumb.born_s, crumb.id) = (self.clock_s, self.made);
        self.made += 1;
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

    /// Whether `budget` has room for `more`, once what melts and then what would be missed least at rest have
    /// given theirs, at once. To a bed `away` m from the eye nothing gives it that would be missed more.
    pub(super) fn make_room(&mut self, more: usize, away: Option<f32>, budget: &Budget) -> bool {
        let missed = away.map(|away| spared(away, 0.0, true));
        while self.count() + more > budget.bits() {
            let Some(goes) = self.first_to_go(budget) else {
                return false; // All there are move.
            };
            if missed.is_some_and(|missed| goes.when != When::Melting && goes.spared <= missed) {
                return false;
            }
            for i in self.with_its_bed(goes.crumb) {
                self.unfile(i);
                self.all[i].place = Place::Lost;
                self.file(i);
            }
        }
        true
    }

    /// The one that would be missed least.
    fn first_to_go(&mut self, budget: &Budget) -> Option<Goes> {
        for again in [false, true] {
            if again {
                self.rank(budget);
            }
            while let Some(&goes) = self.going.last() {
                let crumb = &self.all[goes.crumb];
                if crumb.id == goes.id
                    && (crumb.rests() || matches!(crumb.place, Place::Melting(_)))
                {
                    return Some(goes);
                }
                self.going.pop();
            }
        }
        None
    }

    /// Ranks those that may go, as many as the next breaks could ask for.
    fn rank(&mut self, budget: &Budget) {
        self.going.clear();
        for (i, crumb) in self.all.iter().enumerate() {
            let age_s = self.clock_s - crumb.born_s;
            let when = match crumb.place {
                Place::Melting(_) => When::Melting,
                _ if !crumb.rests() => continue,
                _ if age_s < FRESH_S => When::Fresh,
                _ => When::AtRest,
            };
            self.going.push(Goes {
                when,
                spared: spared(
                    crumb.at.distance(self.eye),
                    age_s,
                    matches!(crumb.place, Place::Laid(_)),
                ),
                crumb: i,
                id: crumb.id,
            });
        }
        let first =
            |a: &Goes, b: &Goes| (b.when.cmp(&a.when)).then_with(|| b.spared.total_cmp(&a.spared));
        let most = budget.bits() / SPARE + self.on(Bed::Melting);
        if most < self.going.len() {
            self.going.select_nth_unstable_by(most, first);
            self.going.truncate(most);
        }
        self.going.sort_unstable_by(|a, b| first(b, a));
    }

    /// Crumb `i`, and where it is of a bed all that came up by its node: a bed goes whole, and the fine rubble
    /// comes up in its place.
    fn with_its_bed(&mut self, i: usize) -> Vec<usize> {
        let Place::Laid(Laid { node, .. }) = self.all[i].place else {
            return vec![i];
        };
        self.bared.push(node);
        self.bed_of(node).collect()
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

    /// Now and then, keeps what is drawn within `budget`; whether now. What looks largest from the eye has the
    /// near forms, what came loose last before all. Of what lies at rest, past the room kept for what
    /// breaks next, the farthest and the oldest melt into what they lie on.
    pub(super) fn review(&mut self, budget: &Budget, floor: Floor) -> bool {
        if self.clock_s - self.reviewed_s < REVIEW_S {
            return false;
        }
        self.reviewed_s = self.clock_s;
        self.going.clear();
        let stays = self.count() - self.on(Bed::Melting);
        let over = stays.saturating_sub(budget.bits() - budget.bits() / SPARE);
        if over > 0 {
            self.rank(budget);
            let mut melted = 0;
            for goes in std::mem::take(&mut self.going).into_iter().rev() {
                if melted >= over {
                    break;
                }
                // Another of its bed may have taken it along.
                if goes.when == When::AtRest && self.all[goes.crumb].rests() {
                    for i in self.with_its_bed(goes.crumb) {
                        self.melt(i, floor);
                        melted += 1;
                    }
                }
            }
        }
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
        true
    }

    /// Takes crumb `i` from what carries it; whoever did files it again.
    fn unfile(&mut self, i: usize) {
        let bed = Bed::of(&self.all[i]).expect("only what something carries is taken from it");
        let lying = (self.beds.get_mut(&bed)).expect("each is filed under its bed");
        let at = (lying.iter()).position(|&one| one == i);
        lying.swap_remove(at.expect("each is filed once"));
    }

    /// Lets crumb `i`, at rest, sink into what it lies on.
    fn melt(&mut self, i: usize, floor: Floor) {
        self.unfile(i);
        let crumb = &mut self.all[i];
        let reach = crumb.half.length();
        // On a chunk it goes into that; on the ground all that is over the fine rubble goes with it.
        let over = (crumb.at.y - floor.height_at(crumb.at.xz())).clamp(0.0, reach);
        crumb.place = Place::Melting(Melting {
            m_s: (over + reach) / MELTS_S,
            left_s: MELTS_S,
        });
        self.file(i);
    }
}

#[cfg(test)]
mod tests {
    use super::super::fine::Fine;
    use super::super::matter;
    use super::*;
    use crate::settings::RubbleDetail;
    use crate::terrain_grid::{FIXTURE_EXTENT, HeightGrid};

    /// WHAT LIES FARTHEST MAKES ROOM, WITHOUT A JUMP, AND WHAT CAME LOOSE LAST DOES NOT. Mutants: one taken
    /// away at once; the nearest melted; one that has just come loose melted; a crumb left filed where it
    /// lay, which is then moved twice.
    #[test]
    fn the_farthest_at_rest_melts_and_the_fresh_stays() {
        let matter = matter::matter("Brick").expect("the shipped brick sheds rubble");
        let budget = matter::budget(RubbleDetail::Low);
        let ground = HeightGrid::new(vec![0.0; 4].into(), 2, FIXTURE_EXTENT);
        let fine = Fine::default();
        let mut crumbs = Crumbs::default();
        let lie = |crumbs: &mut Crumbs, away: f32| {
            let crumb = Crumb::fixture(matter, Vec3::new(away, 0.05, 0.0), Place::Ground(0.0));
            crumbs.shed(crumb, budget)
        };
        // Fixture: as many as there is room for, a hand apart, and the last few fresh and farthest.
        let fresh = 10;
        for i in 0..budget.bits() {
            if i == budget.bits() - fresh {
                crumbs.clock_s += 2.0 * FRESH_S;
            }
            assert!(lie(&mut crumbs, i as f32 * 0.1));
        }
        assert!(crumbs.review(budget, fine.floor(&ground)));
        let melting = |crumb: &Crumb| matches!(crumb.place, Place::Melting(_));
        let melts: Vec<f32> = (crumbs.all.iter().filter(|crumb| melting(crumb)))
            .map(|crumb| crumb.at.x)
            .collect();
        assert!(!melts.is_empty() && crumbs.count() == budget.bits());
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
        assert!(filed.into_iter().eq(0..budget.bits()));
        // What is nearest, and what is fresh, is drawn in its near form, and no more than there is room for.
        let near = |crumb: &Crumb| (crumb.record).is_some_and(|at| crumbs.records.near(at));
        assert_eq!(
            crumbs.all.iter().filter(|crumb| near(crumb)).count(),
            budget.near
        );
        assert!(near(&crumbs.all[0]) && near(&crumbs.all[budget.bits() - 1]));
    }

    /// A MOUND KEEPS ITS BRICKS WHILE THERE ARE LOOSE ONES TO GIVE: a stretch of it gone bare reads as a slab,
    /// and one brick fewer on top of it is not missed. Mutant: what is laid ranked with what is loose.
    #[test]
    fn a_bed_outlasts_what_lies_loose_on_it() {
        let matter = matter::matter("Brick").expect("the shipped brick sheds rubble");
        let budget = matter::budget(RubbleDetail::Low);
        let mut crumbs = Crumbs::default();
        // Fixture: full, a bed of four bits and four loose on it at each node of a row 10 m and more away.
        let nodes = budget.bits() / 8;
        for i in 0..budget.bits() {
            let node = IVec2::new((i / 8) as i32, 40);
            let laid = Laid {
                node,
                from: 0.0,
                to: 0.0,
                lies: 0.0,
            };
            let place = if i % 2 == 0 {
                Place::Laid(laid)
            } else {
                Place::Ground(0.0)
            };
            let at = (node.as_vec2() * NODE).extend(0.0).xzy();
            assert!(crumbs.shed(Crumb::fixture(matter, at, place), budget));
        }
        crumbs.clock_s += 2.0 * FRESH_S;
        for _ in 0..nodes {
            let loose = Crumb::fixture(matter, Vec3::Y, Place::falling(Vec3::ZERO));
            assert!(crumbs.shed(loose, budget));
        }
        assert!(crumbs.bared.is_empty(), "{:?}", crumbs.bared);
    }

    /// WHAT COMES LOOSE FINDS ROOM IN THE FRAME IT DOES, HOWEVER MUCH LIES ABOUT, AT EVERY LEVEL: a wall that
    /// broke into nothing once enough had broken would look like a fault. What would be missed least goes
    /// for it, a bed whole and told of, so that the fine rubble comes up there. Mutants: a full budget
    /// refuses; the nearest given up; one bit taken out of a bed; a bed gone that nobody is told of; one
    /// laid farther off than all there are.
    #[test]
    fn what_comes_loose_takes_the_place_of_what_would_be_missed_least() {
        let matter = matter::matter("Brick").expect("the shipped brick sheds rubble");
        for detail in RubbleDetail::ORDER {
            let budget = matter::budget(detail);
            let mut crumbs = Crumbs::default();
            // Fixture: full of beds of four bits, one at each node of a row that leads away from the eye.
            let nodes = budget.bits() / 4;
            for i in 0..budget.bits() {
                let node = IVec2::X * (i / 4) as i32;
                let laid = Laid {
                    node,
                    from: 0.0,
                    to: 0.0,
                    lies: 0.0,
                };
                let at = (node.as_vec2() * NODE).extend(0.0).xzy();
                assert!(crumbs.shed(Crumb::fixture(matter, at, Place::Laid(laid)), budget));
            }
            crumbs.clock_s += 2.0 * FRESH_S;
            let farther = 2.0 * nodes as f32 * NODE;
            assert!(!crumbs.make_room(4, Some(farther), budget), "{detail:?}");
            assert_eq!(crumbs.count(), budget.bits(), "{detail:?}");
            // Fixture: two short of what 25 beds make room for.
            for _ in 0..98 {
                let loose = Crumb::fixture(matter, Vec3::Y, Place::falling(Vec3::ZERO));
                assert!(crumbs.shed(loose, budget), "{detail:?}: no room");
                assert!(crumbs.count() <= budget.bits(), "{detail:?}");
            }
            let mut bared: Vec<i32> = crumbs.bared.iter().map(|node| node.x).collect();
            bared.sort_unstable();
            let farthest = (nodes - 25) as i32..nodes as i32;
            assert!(bared.into_iter().eq(farthest.clone()), "{detail:?}");
            for x in 0..nodes as i32 {
                let beds = crumbs.bed_of(IVec2::X * x).count();
                let gone = farthest.contains(&x);
                assert_eq!(beds, if gone { 0 } else { 4 }, "{detail:?}: node {x}");
            }
        }
    }
}
