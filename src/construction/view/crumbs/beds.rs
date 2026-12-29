//! Every crumb there is, found by what carries it: a frame visits the crumbs on and near what moves,
//! however many lie elsewhere.

use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use super::draw::{BATCH, BATCHES};
use super::{CAPACITY, Crumb, Place};
use crate::vfx::RubbleDust;

/// Resolution: the side of a terrain square, m: a belt's own width spans one or two, so it is
/// handed few crumbs it does not meet.
const SQUARE_M: f32 = 1.0;
/// Resolution: how many crumbs stay when room is made: the rest of the table holds what a village
/// house crushed to the last chunk breaks into (DERIVED about 1,600), so the whole is filed anew once
/// a house, not once a chunk.
const KEPT: usize = CAPACITY - 4 * BATCH;

fn square(at: Vec3) -> IVec2 {
    (at.xz() / SQUARE_M).floor().as_ivec2()
}

/// What carries a crumb.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Bed {
    Air,
    /// A site and its chunk.
    Chunk(usize, usize),
    /// One square of the terrain.
    Ground(IVec2),
}

impl Bed {
    /// What carries `crumb`; nothing carries a lost one.
    fn of(crumb: &Crumb) -> Option<Self> {
        match crumb.place {
            Place::Air(_) => Some(Self::Air),
            Place::On(rest) => Some(Self::Chunk(rest.site, rest.chunk)),
            Place::Ground => Some(Self::Ground(square(crumb.at))),
            Place::Lost => None,
        }
    }

    /// The squares of the terrain within `reach` of `at`.
    pub(super) fn ground(at: Vec3, reach: f32) -> impl Iterator<Item = Self> {
        let (low, high) = (square(at - reach), square(at + reach));
        (low.x..=high.x)
            .flat_map(move |x| (low.y..=high.y).map(move |z| Self::Ground(IVec2::new(x, z))))
    }
}

/// Every crumb there is, crumb `i` drawn by record `i`.
#[derive(Default)]
pub(super) struct Crumbs {
    pub(super) all: Vec<Crumb>,
    /// The index of each crumb something carries, once, under that. [`Self::wake`] hands it out, and
    /// whoever took it files it again.
    beds: HashMap<Bed, Vec<usize>>,
    /// The batches holding a record that draws differently than it did.
    pub(super) stale: [bool; BATCHES],
    /// The longest half side of any crumb shed, m.
    pub(super) reach: f32,
}

impl Crumbs {
    /// This crumb, here: the one way small rubble comes into being. Nothing lays one crumb on another:
    /// the upper would hang when the lower went.
    pub(super) fn shed(&mut self, crumb: Crumb) {
        let i = self.all.len();
        self.reach = self.reach.max(crumb.half.x);
        self.all.push(crumb);
        self.file(i);
        self.redraw(i);
    }

    /// File crumb `i` under what carries it now.
    pub(super) fn file(&mut self, i: usize) {
        if let Some(bed) = Bed::of(&self.all[i]) {
            self.beds.entry(bed).or_default().push(i);
        }
    }

    /// Move `bed`'s crumbs into `awake`, each to be filed again.
    pub(super) fn wake(&mut self, bed: Bed, awake: &mut Vec<usize>) {
        if let Some(lying) = self.beds.get_mut(&bed) {
            awake.append(lying);
        }
    }

    /// Record `i` draws differently than it did.
    pub(super) fn redraw(&mut self, i: usize) {
        // Room is made for one past the table before it is drawn.
        if let Some(stale) = self.stale.get_mut(i / BATCH) {
            *stale = true;
        }
    }

    /// Once the table is over full, keep the [`KEPT`] crumbs nearest `eye` and raise the dust the
    /// others held. The rest keep their order, so what was shed together shares a batch still.
    pub(super) fn make_room(
        &mut self,
        eye: impl FnOnce() -> Vec3,
        raise: &mut impl FnMut(RubbleDust),
    ) {
        if self.all.len() <= CAPACITY {
            return;
        }
        let eye = eye();
        let far = |crumb: &Crumb| match crumb.place {
            Place::Lost => f32::INFINITY,
            _ => crumb.at.distance_squared(eye),
        };
        let mut reach: Vec<f32> = self.all.iter().map(far).collect();
        let (_, &mut edge, _) = reach.select_nth_unstable_by(KEPT, f32::total_cmp);
        self.all.retain_mut(|crumb| {
            let kept = far(crumb) < edge;
            if !kept && let Some(dust) = crumb.dust() {
                raise(dust);
            }
            kept
        });
        self.beds.clear();
        for i in 0..self.all.len() {
            self.file(i);
        }
        self.stale.fill(true);
    }
}

#[cfg(test)]
mod tests {
    use super::super::matter;
    use super::*;

    /// MAKING ROOM KEEPS THE NEAREST, EACH FILED ONCE UNDER WHAT CARRIES IT, and raises what the
    /// others held of dust. A crumb filed under the index it had before is moved by another's shoe,
    /// and one filed nowhere is never visited again.
    #[test]
    fn making_room_keeps_the_nearest_filed_and_raises_the_others_dust() {
        let matter = matter::matter("Brick").expect("the shipped brick sheds rubble");
        let mut crumbs = Crumbs::default();
        // Fixture: one past the room there is, the farthest first, a metre apart.
        for i in (0..=CAPACITY).rev() {
            crumbs.shed(Crumb {
                of: (Entity::PLACEHOLDER, 0),
                matter,
                stands_for_kg: 0.0,
                half: Vec3::splat(0.05),
                colour: [0.0; 3],
                dust_m3: 0.001,
                at: Vec3::X * i as f32,
                turn: Quat::IDENTITY,
                place: Place::Ground,
            });
        }
        let mut raised = 0;
        crumbs.make_room(|| Vec3::ZERO, &mut |_: RubbleDust| raised += 1);
        assert_eq!(raised, CAPACITY + 1 - KEPT);
        assert_eq!(crumbs.all.len(), KEPT);
        assert!(crumbs.all.iter().all(|crumb| crumb.at.x < KEPT as f32));
        let mut filed: Vec<usize> = Vec::new();
        for (bed, lying) in &crumbs.beds {
            assert!((lying.iter()).all(|&i| Bed::of(&crumbs.all[i]) == Some(*bed)));
            filed.extend(lying);
        }
        filed.sort_unstable();
        assert!(filed.into_iter().eq(0..KEPT));
    }
}
