//! Every crumb there is, found by what carries it: a frame visits the crumbs on and near what moves,
//! however many lie elsewhere. And the one budget they all share ([`Crumbs::review`]).

use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use super::bodies::Body;
use super::draw::Records;
use super::flight::{Flight, Floor};
use super::matter::Budget;
use super::{Crumb, Melting, Part, Place};

/// Resolution: the side of a terrain square, m: a belt's own width spans one or two, so it is
/// handed few crumbs it does not meet.
const SQUARE_M: f32 = 1.0;
/// Resolution: how often what is drawn, and how finely, is weighed again, s.
const REVIEW_S: f32 = 0.25;
/// Resolution: the share of the budget kept free for what breaks next: some ten chunks' bits at the
/// least budget, and thirty at the largest.
const SPARE: usize = 8;
/// Resolution: how long a bit that came loose is the last to be saved on, s.
pub(super) const FRESH_S: f32 = 2.0;
/// Resolution: a bit this old melts as soon as a new one twice as far away, s.
const OLD_S: f32 = 30.0;
/// Resolution: how long one takes to melt into what it lies on, s: too slow to be seen to move.
const MELTS_S: f32 = 1.5;
/// Resolution: how much larger in view another must be to take a crumb's near form from it, so that two
/// alike do not change places at every review.
const STAYS: f32 = 1.25;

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

    /// This crumb, here: the one way small rubble comes into being. Whether `budget` has room for it.
    pub(super) fn shed(&mut self, mut crumb: Crumb, budget: &Budget) -> bool {
        if self.count() >= budget.bits() {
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

    /// Now and then, keeps what is drawn within `budget`, seen from `eye`. What looks largest from there
    /// has the near forms, what came loose last before all. Of what lies at rest, past the room
    /// kept for what breaks next, the farthest and the oldest melt into what they lie on.
    pub(super) fn review(&mut self, budget: &Budget, eye: Vec3, floor: Floor) {
        if self.clock_s - self.reviewed_s < REVIEW_S {
            return;
        }
        self.reviewed_s = self.clock_s;
        let clock_s = self.clock_s;
        let mut melting = 0;
        // How large each looks; and of those that may melt, how little it would be missed.
        let (mut seen, mut spared) = (Vec::new(), Vec::new());
        for (i, crumb) in self.all.iter().enumerate() {
            let away = crumb.at.distance(eye).max(1.0);
            let age_s = clock_s - crumb.born_s;
            let fresh = age_s < FRESH_S;
            match crumb.place {
                Place::Lost => continue,
                Place::Melting(_) => melting += 1,
                Place::On(_) | Place::Ground(_) | Place::Laid(_) if !fresh => {
                    spared.push((away * (1.0 + age_s / OLD_S), i));
                }
                _ => {}
            }
            let had = crumb.record.is_some_and(|record| self.records.near(record));
            let looks = if fresh {
                f32::INFINITY
            } else {
                crumb.half.x / away
            };
            seen.push((if had { looks * STAYS } else { looks }, i));
        }
        let farthest = |a: &(f32, usize), b: &(f32, usize)| b.0.total_cmp(&a.0);
        let over = (self.count() - melting).saturating_sub(budget.bits() - budget.bits() / SPARE);
        let melts = over.min(spared.len());
        if melts > 0 {
            spared.select_nth_unstable_by(melts - 1, farthest);
        }
        for &(_, i) in &spared[..melts] {
            self.melt(i, floor);
        }
        let near = budget.near.min(seen.len());
        if near < seen.len() {
            seen.select_nth_unstable_by(near, farthest);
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
    }

    /// Lets crumb `i`, at rest, sink into what it lies on.
    fn melt(&mut self, i: usize, floor: Floor) {
        let bed = Bed::of(&self.all[i]).expect("one at rest lies on something");
        let lying = self
            .beds
            .get_mut(&bed)
            .expect("each is filed under its bed");
        let at = (lying.iter())
            .position(|&one| one == i)
            .expect("each is filed once");
        lying.swap_remove(at);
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
    use super::super::matter;
    use super::*;
    use crate::fill::{ShownFill, ShownGround};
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
        let bare = ShownFill::default();
        let floor = Floor(ShownGround {
            terrain: &ground,
            rubble: &bare.0,
        });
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
        assert!(!lie(&mut crumbs, 0.0), "past the budget");
        crumbs.review(budget, Vec3::ZERO, floor);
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
}
