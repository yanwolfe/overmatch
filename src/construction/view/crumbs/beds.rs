//! Every crumb there is, found by what carries it: a frame visits the crumbs on and near what moves,
//! however many lie elsewhere.

use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use super::bodies::Body;
use super::draw::{BATCH, BATCHES};
use super::{CAPACITY, Crumb, Part, Place};
use crate::fill::ShownGround;

/// Resolution: the side of a terrain square, m: a belt's own width spans one or two, so it is
/// handed few crumbs it does not meet.
const SQUARE_M: f32 = 1.0;
/// Resolution: how many crumbs stay when room is made: the rest of the table holds what some 30 chunks
/// of a village house break into (DERIVED, from the count at [`CAPACITY`]), so the whole is filed anew
/// twice a house, not once a chunk.
const KEPT: usize = CAPACITY - 4 * BATCH;

fn square(at: Vec3) -> IVec2 {
    (at.xz() / SQUARE_M).floor().as_ivec2()
}

/// What carries a crumb; the air, one that runs out too.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Bed {
    Air,
    /// A site and its chunk.
    Chunk(usize, usize),
    /// One square of the terrain.
    Ground(IVec2),
    /// The body of this number.
    Body(u32),
}

impl Bed {
    /// What carries `crumb`; nothing carries a lost one.
    fn of(crumb: &Crumb) -> Option<Self> {
        match crumb.place {
            Place::Air(_) | Place::Out(_) => Some(Self::Air),
            Place::Part(part) => Some(Self::Body(part.body)),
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

    /// `body` is crushed: its bricks over the rubble fall, and the rest of it is rubble.
    pub(super) fn loosen(&mut self, body: &Body, ground: ShownGround) {
        for i in self.beds.remove(&Bed::Body(body.id)).unwrap_or_default() {
            let crumb = &mut self.all[i];
            let brick = matches!(crumb.place, Place::Part(Part { brick: true, .. }));
            crumb.place = if brick && crumb.at.y > ground.height_at(crumb.at.xz()) {
                Place::falling(body.velocity_at(crumb.at))
            } else {
                Place::Lost
            };
            self.file(i);
            self.redraw(i);
        }
    }

    /// What `bed` carries is drawn no more.
    pub(super) fn hide(&mut self, bed: Bed) {
        for i in self.beds.remove(&bed).unwrap_or_default() {
            self.all[i].place = Place::Lost;
            self.redraw(i);
        }
    }

    /// Once the table is over full, keep the [`KEPT`] crumbs nearest `eye`. They keep their order, so
    /// what was shed together shares a batch still.
    pub(super) fn make_room(&mut self, eye: impl FnOnce() -> Vec3) {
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
        self.all.retain(|crumb| far(crumb) < edge);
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

    /// MAKING ROOM KEEPS THE NEAREST, EACH FILED ONCE UNDER WHAT CARRIES IT. A crumb filed under the index it had before is moved by another's shoe,
    /// and one filed nowhere is never visited again.
    #[test]
    fn making_room_keeps_the_nearest_filed() {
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
                at: Vec3::X * i as f32,
                turn: Quat::IDENTITY,
                place: Place::Ground,
            });
        }
        crumbs.make_room(|| Vec3::ZERO);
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
