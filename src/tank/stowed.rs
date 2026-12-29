//! The game's damage model: the shells in a tank's racks as the bodies a round and its debris meet.
//! Every place of the sheet has one from spawn, with an HP pool, in the tank's armour set; [`lay`]
//! keeps the set to the places where a shell lies ([`WeaponGate`]), and [`crate::damage`] decides
//! what becomes of a shell whose pool is emptied. The law: `.agents/docs/design/loading.md`.

use avian3d::prelude::Collider;
use bevy::prelude::*;

use super::loading::WeaponGate;
use crate::bake::{ColliderCache, MeshGeometry};
use crate::ballistics::armour_set::{ArmourPart, ArmourSet, PartSource, Role};
use crate::ballistics::box_classes::BoxClasses;
use crate::ballistics::{BallisticSurfaces, BallisticVolume, ComponentHealth, ComponentVolume};
use crate::damage::{Ammo, TankVolumes, VolumeOf};
use crate::spec::TankSpec;

/// Resolution: the sides of a shell's body. Its girth is the round one's whatever their number, so
/// as many lines meet it; eight keep every face within 5 % of the round one (DERIVED: π/(n·tan(π/n))
/// is 0.948) at 28 triangles, and a rack is up to a hundred of them.
const SIDES: u32 = 8;

/// A kind's places for shells.
pub(crate) struct StowedShells {
    /// By the places' numbers ([`super::loading::PlaceGroup`]).
    shells: Vec<StowedShell>,
    /// One for each length.
    bodies: Vec<ShellForm>,
    /// What a shell is to a round; `None` for a tank without a gun loaded by shells.
    matter: Option<BallisticVolume>,
}

/// A shell in its place.
pub(crate) struct StowedShell {
    /// What a record, a trace and a picture know it by.
    pub(crate) name: String,
    /// The node that carries it.
    pub(crate) on: String,
    /// The node's member id ([`super::template`]).
    carrier: usize,
    /// Its base there, and its length along X.
    pub(crate) stands: Transform,
    body: usize,
}

/// The name of the shell in place `number`.
pub(crate) fn shell_name(number: usize) -> String {
    format!("Shell_{number:02}")
}

struct ShellForm {
    long: f32,
    mesh: MeshGeometry,
    collider: Collider,
    surfaces: BallisticSurfaces,
}

impl StowedShells {
    /// The places of `spec`, `member` a node's member id and `matter` a substance as a round
    /// reads it.
    pub(super) fn new(
        spec: &TankSpec,
        member: impl Fn(&str) -> usize,
        matter: impl Fn(&str) -> BallisticVolume,
    ) -> Self {
        let mut bodies: Vec<ShellForm> = Vec::new();
        let Some((body, places)) = spec.racks() else {
            return Self {
                shells: Vec::new(),
                bodies,
                matter: None,
            };
        };
        let shells = (places.iter().enumerate())
            .map(|(number, place)| {
                let of_its_length = bodies.iter().position(|form| form.long == place.long);
                let form = of_its_length.unwrap_or_else(|| {
                    let mesh = prism(body.radius.0.0, place.long);
                    bodies.push(ShellForm {
                        long: place.long,
                        collider: mesh.trimesh_collider(),
                        surfaces: mesh.surfaces(),
                        mesh,
                    });
                    bodies.len() - 1
                });
                StowedShell {
                    name: shell_name(number),
                    on: place.on.clone(),
                    carrier: member(&place.on),
                    stands: place.stands,
                    body: form,
                }
            })
            .collect();
        Self {
            shells,
            bodies,
            matter: Some(matter(&body.substance)),
        }
    }

    /// By the places' numbers.
    pub(crate) fn shells(&self) -> &[StowedShell] {
        &self.shells
    }

    /// The body of `shell`, one of these, from its base along X.
    pub(crate) fn mesh(&self, shell: &StowedShell) -> &MeshGeometry {
        &self.bodies[shell.body].mesh
    }

    /// The middle of `shell`, one of these, from its base along X.
    pub(crate) fn middle(&self, shell: &StowedShell) -> Vec3 {
        Vec3::X * self.bodies[shell.body].long / 2.0
    }

    /// Their parts of the armour set, numbered from member `first`, `node` the set's index of a
    /// member's node. None is there until [`lay`] lays it.
    pub(super) fn parts(
        &self,
        first: usize,
        node: impl Fn(usize) -> usize,
    ) -> impl Iterator<Item = PartSource<'_>> {
        (first..).zip(&self.shells).map(move |(id, shell)| {
            let body = &self.bodies[shell.body];
            PartSource {
                id,
                node: Some(node(shell.carrier)),
                pose: shell.stands,
                shape: &body.collider,
                surfaces: Some(&body.surfaces),
                role: Role::Armour(id),
                there: false,
            }
        })
    }

    /// Spawn them for the tank `root`, whose nodes `members` holds, and add them to it.
    pub(super) fn spawn(&self, commands: &mut Commands, root: Entity, members: &mut Vec<Entity>) {
        let Some(matter) = &self.matter else {
            return;
        };
        let pool = ComponentHealth::full(BoxClasses::shipped().shell_hp());
        for (number, shell) in self.shells.iter().enumerate() {
            let shell = (
                Name::new(shell.name.clone()),
                ChildOf(members[shell.carrier]),
                shell.stands,
                VolumeOf(root),
                Ammo(number),
                ComponentVolume,
                pool,
                matter.clone(),
            );
            members.push(commands.spawn(shell).id());
        }
    }
}

/// A closed prism of [`SIDES`] sides from the origin along X, as long as `long` and as far round as
/// a cylinder of `radius`, wound outward.
fn prism(radius: f32, long: f32) -> MeshGeometry {
    let turn = std::f32::consts::TAU / SIDES as f32;
    let corner = radius * (turn / 2.0) / (turn / 2.0).sin();
    let ring = |x: f32| {
        (0..SIDES).map(move |nth| {
            let (sin, cos) = (turn * nth as f32).sin_cos();
            [x, corner * cos, corner * sin]
        })
    };
    // Corner `n` of the base, and of the nose.
    let nose = |nth: u32| SIDES + nth;
    let ends =
        (1..SIDES - 1).flat_map(|nth| [[0, nth + 1, nth], [nose(0), nose(nth), nose(nth + 1)]]);
    let sides = (0..SIDES).flat_map(|nth| {
        let next = (nth + 1) % SIDES;
        [[nth, next, nose(next)], [nth, nose(next), nose(nth)]]
    });
    MeshGeometry {
        positions: ring(0.0).chain(ring(long)).collect(),
        indices: ends.chain(sides).flatten().collect(),
        substance: None,
        colliders: ColliderCache::default(),
    }
}

/// Before the march: an armour set holds the shells of the places its tank's gate says are taken. A
/// shell laid in a place has a full pool, and a place without one an empty pool: a round plays a
/// path decided at its first contact, over several ticks if it takes them, and one that was to meet
/// a shell gone since takes nothing there.
pub(crate) fn lay(
    mut tanks: Query<(&WeaponGate, &TankVolumes, &mut ArmourSet), Changed<WeaponGate>>,
    mut shells: Query<(&Ammo, &ArmourPart, &mut ComponentHealth)>,
) {
    for (gate, volumes, mut set) in &mut tanks {
        let Some(supply) = gate.shells() else {
            continue; // A tank whose guns are all fed from belts.
        };
        let mut shells = shells.iter_many_mut(volumes.iter()).matched();
        while let Some((ammo, part, mut pool)) = shells.fetch_next() {
            let lies = supply.lies_in(ammo.0);
            set.put(part, lies);
            match (lies, pool.is_empty()) {
                (true, true) => pool.refill(),
                (false, false) => pool.drain(),
                (true, false) | (false, true) => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use avian3d::prelude::{Position, Rotation};
    use bevy::ecs::system::RunSystemOnce;
    use bevy::transform::helper::TransformHelper;

    use super::*;
    use crate::ballistics::armour_set::LiveArmour;
    use crate::kind::{Kind, shipped_kinds};
    use crate::tank::shell_load::ShellLoad;

    /// A tank of `kind` with its usual shells, laid.
    fn stowed(kind: &Kind) -> (World, Entity) {
        let mut world = World::new();
        let load = ShellLoad::usual(kind.sheet());
        let tank = kind.spawn_with(&mut world.commands(), &load, Transform::IDENTITY);
        world.flush();
        (world.entity_mut(tank)).insert((Position::default(), Rotation::default()));
        world.run_system_once(lay).unwrap();
        (world, tank)
    }

    /// The places' shells, by number.
    fn shells(world: &mut World) -> Vec<Entity> {
        let mut shells: Vec<_> = (world.query::<(&Ammo, Entity)>().iter(world))
            .map(|(ammo, shell)| (ammo.0, shell))
            .collect();
        shells.sort_unstable();
        shells.into_iter().map(|(_, shell)| shell).collect()
    }

    /// A line meets a shell where one lies and nothing where none does: in every place of every
    /// kind, as the tank goes into battle and after a shell is lost. The danger of a rack relies on
    /// it: a tank with fewer shells has fewer to hit. A mutant that never takes a shell out of the
    /// set, or leaves it as the tank spawned, fails.
    #[test]
    fn a_line_meets_the_shells_that_lie_there_and_no_other() {
        for kind in shipped_kinds() {
            let (mut world, tank) = stowed(kind);
            let shells = shells(&mut world);
            let gate = world.get::<WeaponGate>(tank).unwrap().clone();
            let place = (0..shells.len())
                .find(|&place| gate.shells().is_some_and(|supply| supply.lies_in(place)))
                .expect("a kind goes into battle with a shell in its racks");
            for lost in [false, true] {
                if lost {
                    let gate = gate.lost(place, |_| 0).expect("one lies there");
                    world.entity_mut(tank).insert(gate);
                    world.run_system_once(lay).unwrap();
                }
                let looked = shells.clone();
                let stowed = kind.body().stowed();
                let middles = stowed.shells().iter().map(|shell| stowed.middle(shell));
                let middles: Vec<_> = middles.collect();
                let met = world
                    .run_system_once(move |poses: TransformHelper, armour: LiveArmour| {
                        (looked.iter().zip(&middles))
                            .map(|(&shell, &middle)| {
                                let at = poses.compute_global_transform(shell).unwrap();
                                let across = Ray3d::new(at.transform_point(middle), at.up());
                                // From its axis outward: the first thing met is its own side.
                                let hit = armour.cast_ray(across, 1.0, |_| true);
                                hit.is_some_and(|hit| hit.volume == shell)
                            })
                            .collect::<Vec<_>>()
                    })
                    .unwrap();
                let supply = world.get::<WeaponGate>(tank).unwrap().shells().unwrap();
                let lies: Vec<bool> = (0..shells.len()).map(|n| supply.lies_in(n)).collect();
                assert_eq!(met, lies, "{}, one lost: {lost}", kind.id());
                assert_eq!(lies[place], !lost);
            }
        }
    }

    /// A shell laid where another was reduced or lost has a full pool, and one that stays where it
    /// lies keeps what it has. The danger of a refilled rack relies on it. A mutant that refills no
    /// pool, every pool at any change of the gate, or none but a lost shell's fails.
    #[test]
    fn a_shell_laid_where_another_was_reduced_has_a_full_pool() {
        for kind in shipped_kinds() {
            let (mut world, tank) = stowed(kind);
            let shells = shells(&mut world);
            let gate = world.get::<WeaponGate>(tank).unwrap().clone();
            let supply = gate.shells().expect("a kind has a gun loaded by shells");
            let mut lying = (0..shells.len()).filter(|&place| supply.lies_in(place));
            let mut next = || {
                lying
                    .next()
                    .expect("a kind goes into battle with three shells")
            };
            let (relaid, replaced, stays) = (next(), next(), next());
            let full = *world.get::<ComponentHealth>(shells[stays]).unwrap();
            for (place, held) in [(relaid, 1), (replaced, 0), (stays, 1)] {
                let mut pool = world.get_mut::<ComponentHealth>(shells[place]).unwrap();
                pool.set_held(held);
            }
            // The first is taken away, and one laid there again; the gate shows the second's place
            // taken throughout, for one that is lost and another laid between two marches.
            let away = gate.lost(relaid, |_| 0).expect("one lies there");
            for gate in [away, gate] {
                world.entity_mut(tank).insert(gate);
                world.run_system_once(lay).unwrap();
            }
            let held = |place: usize| world.get::<ComponentHealth>(shells[place]).unwrap().held();
            assert_eq!(
                [held(relaid), held(replaced), held(stays)],
                [full.held(), full.held(), 1],
                "{}",
                kind.id()
            );
        }
    }

    /// A shell's body faces outward and is as far round as the shell, so as many lines from all
    /// sides meet it as meet the round one. A mutant that winds a face inward or puts the corners on
    /// the shell's own radius fails. Fixture radius and length.
    #[test]
    fn a_shells_body_is_closed_and_as_far_round_as_the_shell() {
        let (radius, long) = (0.05, 0.9);
        let body = prism(radius, long);
        let at = |corner: u32| Vec3::from(body.positions[corner as usize]);
        let volume: f32 = (body.indices.as_chunks::<3>().0.iter())
            .map(|face| at(face[0]).dot(at(face[1]).cross(at(face[2]))) / 6.0)
            .sum();
        let side = at(0).distance(at(1));
        let round = std::f32::consts::TAU * radius;
        assert!((side * SIDES as f32 - round).abs() < 1e-5, "side {side}");
        // Each side's triangle reaches in to the axis.
        let inward = at(0).midpoint(at(1)).length();
        let solid = round * inward / 2.0 * long;
        assert!(
            (volume - solid).abs() < 1e-5 * solid.max(1.0),
            "{volume} against {solid}"
        );
    }
}
