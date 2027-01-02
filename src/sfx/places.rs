//! Where on a tank each of its sounds is made, read from its sheet and its model. Which sound has
//! which place is the table of `.agents/docs/design/sound.md`, "Where a sound is made".

use bevy::prelude::*;

use super::graph::Through;
use super::mix::mix;
use crate::bake::NodeGeometry;
use crate::damage::{CrewStation, FunctionRole};
use crate::kind::Kind;
use crate::sight::SightMode;
use crate::spec::{SideNodes, first_station};

/// Where one of a tank's sounds comes from.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Source {
    /// A place in the hull's frame, m.
    Hull(Vec3),
    /// What turns the turret, wherever the turret is ([`traverse_gear`]).
    TraverseGear,
    /// No place: a weight or a shake, whose low notes no ear can place.
    AllRound,
}

/// How one of a tank's sounds is heard.
#[derive(Clone, Copy)]
pub(super) struct Heard {
    pub from: Source,
    /// What its own crew's seat and the camera beside it let through.
    pub seat: Through,
    /// Through the steel around the player another's loses what this one of its sounds does.
    pub beside: Through,
    /// The hull answers it, if it is the player's own.
    pub in_the_room: bool,
}

impl Heard {
    /// dB, and the highest note let through in Hz, `inside` a tank or not, which is its `own` or not.
    pub(super) fn let_through(&self, own: bool, inside: bool) -> (f32, f32) {
        let of = |view: SightMode, through: Through| {
            let (db, hz) = through(mix().seats.of(view));
            (db.0, hz.0)
        };
        let outside = of(SightMode::ThirdPerson, self.seat);
        match (own, inside) {
            (_, false) => outside,
            (true, true) => of(SightMode::Gunner, self.seat),
            (false, true) => {
                let (out_db, _) = of(SightMode::ThirdPerson, self.beside);
                let (in_db, in_hz) = of(SightMode::Gunner, self.beside);
                (outside.0 + in_db - out_db, outside.1.min(in_hz))
            }
        }
    }
}

/// A node of its model. The bake refuses a name that the model lacks.
fn node<'a>(kind: &'a Kind, name: &str) -> &'a NodeGeometry {
    let model = kind.body().geometry();
    &model.nodes[model.by_name[name]]
}

/// Where the model has a part that is heard from its origin, in the hull's frame.
pub(super) fn origin(kind: &Kind, name: &str) -> Vec3 {
    node(kind, name).root_position
}

/// The left one and the right one of the parts a sheet names, or the only one twice.
pub(super) fn pair(kind: &Kind, names: &[String]) -> [Vec3; 2] {
    let of_two = names.iter().map(|name| origin(kind, name));
    let mut places: Vec<_> = of_two.collect();
    places.sort_by(|one, other| one.x.total_cmp(&other.x));
    [places[0], places[places.len() - 1]]
}

/// The middle of what does `function` in the tank, in the hull's frame.
fn middle_of(kind: &Kind, function: FunctionRole) -> Vec3 {
    let middles: Vec<Vec3> = (kind.sheet().of_function(function))
        .map(|name| {
            let part = node(kind, name);
            part.root_position + part.root_rotation * part.middle()
        })
        .collect();
    // The sheet is refused if its drive lacks its engine or its gearbox.
    middles.iter().sum::<Vec3>() / middles.len() as f32
}

pub(super) fn engine(kind: &Kind) -> Vec3 {
    middle_of(kind, FunctionRole::Engine)
}

pub(super) fn gearbox(kind: &Kind) -> Vec3 {
    middle_of(kind, FunctionRole::Transmission)
}

/// The left sprocket's axle and the right one's.
pub(super) fn sprockets(kind: &Kind) -> [Vec3; 2] {
    let SideNodes { left, right } = &kind.sheet().track.sprocket.nodes;
    [left, right].map(|name| origin(kind, name))
}

/// The middle of the gear that turns the turret, in the turret's own frame.
pub(super) fn traverse_gear(kind: &Kind) -> Vec3 {
    kind.sheet().turret.traverse_gear.beside_node()
}

/// The part that is the breech of a tank's gun that is fed by shells, and its middle in its own frame.
pub(super) fn breech(kind: &Kind) -> (&str, Vec3) {
    let name = (kind.sheet().of_function(FunctionRole::Breech))
        .next()
        .expect("the sheet is refused if it has such a gun and no breech");
    (name, node(kind, name).middle())
}

/// Whoever loads a gun.
pub(super) struct Loader<'a> {
    /// The part that is their body.
    pub part: &'a str,
    /// Its middle, and the floor under that, in its own frame.
    pub middle: Vec3,
    pub feet: Vec3,
}

impl<'a> Loader<'a> {
    /// `None` of a gun that loads itself.
    pub(super) fn of(kind: &'a Kind, weapon: &str) -> Option<Self> {
        let station = first_station(&kind.sheet().weapons[weapon].load)?;
        let part = seat(kind, station);
        let (low, high) = bounds(upright(node(kind, part)));
        let middle = low.midpoint(high);
        let [middle, feet] = [middle, middle.with_y(low.y)].map(|at| its_own(kind, part, at));
        Some(Self { part, middle, feet })
    }
}

/// The sheet is refused if it names somebody it has no seat for.
pub(super) fn seat(kind: &Kind, station: CrewStation) -> &str {
    let mut seats = (kind.sheet()).components(move |component| component.crew == Some(station));
    (seats.next()).expect("whom a sheet's requirement names has a seat in it")
}

/// The corners of a part about its origin, as it stands in a tank at rest.
fn upright(part: &NodeGeometry) -> impl Iterator<Item = Vec3> {
    (part.primitives.iter())
        .flat_map(|of_it| &of_it.positions)
        .map(|&corner| part.root_rotation * Vec3::from(corner))
}

/// A place about a part's origin, as it stands in a tank at rest, in the part's own frame.
fn its_own(kind: &Kind, part: &str, at: Vec3) -> Vec3 {
    node(kind, part).root_rotation.inverse() * at
}

fn bounds(corners: impl Iterator<Item = Vec3>) -> (Vec3, Vec3) {
    corners.fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(low, high), at| {
        (low.min(at), high.max(at))
    })
}

/// The part that is the body of whoever is at the sight, and the place between their ears in its own
/// frame. `None` on a tank without a sight.
pub(super) fn head(kind: &Kind) -> Option<(&str, Vec3)> {
    let gunner = kind.sheet().gunner.as_ref()?;
    let station = (gunner.station()).expect("the sheet is refused if its sight needs nobody");
    let part = seat(kind, station);
    let body = || upright(node(kind, part));
    let (_, crown) = bounds(body());
    let ears = crown.y - mix().ears_under_crown_m.0.0;
    // A body is one shape: its head is what is over the ears.
    let (low, high) = bounds(body().filter(|at| at.y >= ears));
    let between = low.midpoint(high).with_y(ears);
    Some((part, its_own(kind, part, between)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kind::shipped_kinds;

    /// THE EARS IN THE SIGHT ARE IN THE HEAD OF WHOEVER IS AT IT, a hand's breadth under its crown.
    /// Mutants: the seat's middle, its node's origin, a place over the shoulders' middle where the body
    /// leans.
    #[test]
    fn the_ears_are_in_the_gunners_head() {
        for kind in shipped_kinds() {
            let (part, ears) = head(kind).expect("a shipped tank has a sight");
            let part = node(kind, part);
            let ears = part.root_rotation * ears;
            let (_, crown) = bounds(upright(part));
            let under_m = crown.y - ears.y;
            assert!((0.1..0.16).contains(&under_m), "{}: {under_m}", kind.id());
            // All of a head is within so much of the middle between its ears.
            let over = |at: &Vec3| at.y > ears.y;
            let wide = (upright(part).filter(over))
                .map(|at| at.xz().distance(ears.xz()))
                .fold(0.0, f32::max);
            assert!((0.05..0.15).contains(&wide), "{}: {wide}", kind.id());
        }
    }

    /// Another's fans and gear are no clearer through the steel around the player than what stands beside
    /// them. A mutant that hears them as its own crew do.
    #[test]
    fn steel_dulls_another_tank() {
        let heard = crate::sfx::engine::heard(shipped_kinds().next().unwrap());
        for part in heard {
            let (_, through_steel_hz) = (part.beside)(mix().seats.of(SightMode::Gunner));
            let (db, hz) = part.let_through(false, true);
            assert!(hz <= through_steel_hz.0);
            assert!(db < part.let_through(false, false).0);
        }
    }
}
