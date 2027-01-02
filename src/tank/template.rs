//! A tank kind's construction template: what every instance of the kind has in common, prepared
//! once as the kind is built ([`Kind`](crate::kind::Kind)). A spawn ([`super::spawn`]) then only
//! allocates the instance's entities and inserts these values with the instance's links
//! ([`Body::assemble`]); the pose, identity and owner its caller gives the root are all
//! that differ between instances. Built from data alone, never from a loaded asset (ADR-0014). A
//! kind whose template cannot be built is refused here, at load, naming its file.
//!
//! The template names the entities one instance creates by member id, their index in creation
//! order: [`ROOT`], then each node in [`Body::nodes`] order, then each armour volume or crew box
//! primitive in volume order, then each shell by its place's number, then each track's strip.
//! Nothing names a collision proxy's or a track's contact colliders, which are created after them.

use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;

use avian3d::prelude::{AngularInertia, Collider, CollisionLayers, Friction, LayerMask};
use bevy::prelude::*;

use super::air::Air;
use super::belt::Belts;
use super::gunner::GunnerView;
use super::integrity::authored_attachment;
use super::loading::{WeaponGate, WeaponGateState};
use super::model::{
    CommanderView, FuzePicks, Gun, GunBarrel, Hull, HullBody, Muzzle, Rig, Roadwheel, TankRoot,
    TankServos, TankSim, TankViews, TrackSide, Turret, TurretBody, Weapon, WeaponFuzes,
    WeaponIndex, WeaponSlots, WeaponState, explicit_mass,
};
use super::servo::{OverDeck, ServoCommand, ServoIndex, ServoMechanism, ServoRest, ServoSpec};
use super::shell_load::ShellLoad;
use super::stowed::StowedShells;
use super::view::SimParts;
use crate::Layer;
use crate::bake::{MeshGeometry, TankBlueprint, TankGeometry, hull_corners};
use crate::ballistics::armour_set::{ArmourTemplate, Node, PartSource, Role};
use crate::ballistics::{
    ArmorVolume, BallisticSurfaces, BallisticVolume, ComponentHealth, ComponentVolume,
    ExternalArmour, VolumeMaterial, WitnessVolume,
};
use crate::damage::{Crewman, TankCapabilities, VolumeOf};
use crate::shooting::{BreechBlock, RecoilParams};
use crate::spec::{ComponentSpec, TankSpec, Trigger, VolumeSpec, WeaponSpec};
use crate::substances::Matter;
use crate::track::contact::bump_stop::TrackColliders;
use crate::track::driver::DriverSense;
use crate::track::sim::{DriveSignal, EngineRun, TankTransmission, TrackGripElements};
use crate::track::transmission::TransmissionParams;

/// The root's member id.
const ROOT: usize = 0;

/// One tank kind's construction, shared by every instance of it.
pub(crate) struct Body {
    geometry: Arc<TankGeometry>,
    /// The nominal transmission the sheet's admission parsed ([`TankBlueprint`]).
    transmission: Arc<TransmissionParams>,
    track_colliders: TrackColliders,
    authority: AuthorityState,
    /// The nodes the body spawns: the used nodes and their ancestor chains, in extraction
    /// (parent-first) order. The centre-of-mass node is absent: its position is data, applied to
    /// the root, and nothing addresses it as an entity.
    nodes: Vec<NodeEntry>,
    /// In the name-sorted order [`ServoIndex`] numbers them.
    servos: Vec<ServoEntry>,
    /// In the name-sorted order [`WeaponIndex`] numbers them.
    weapons: Vec<WeaponEntry>,
    /// In the extractor's name-sorted order.
    volumes: Vec<VolumeEntry>,
    stowed: StowedShells,
    belts: Belts,
    armour: ArmourTemplate,
    proxies: Vec<ProxyEntry>,
    /// Each road wheel station and its side, in the bake's order.
    roadwheels: Vec<(usize, TrackSide)>,
    hull: usize,
    turret: usize,
    turret_body: TurretBody,
    gunner_yaw: usize,
    /// The Gunner's Pitch servo, anchor of the gun chain.
    gun: usize,
    /// The single `Primary` weapon's muzzle: the rig's main bore.
    muzzle: usize,
    root: RootBody,
    /// DERIVED ([`Self::contact_radius`]).
    contact_radius: f32,
    /// DERIVED ([`Self::bounds`]).
    bounds: [Vec3; 2],
    /// DERIVED ([`Self::collision_solids`]).
    collision_solids: Vec<CollisionSolid>,
    /// Asked by [`Self::air_at`].
    pub(super) air: Vec<Air>,
}

/// One convex solid of a tank's collision construction: the hull it collides with, and where that stands
/// about the root at its authored pose. Moved by its pose, never built anew from moved corners: by their
/// rounding alone the collision library leaves a hull of many nearly flat corners, a belt's side plate,
/// open at one place and not at another 2 cm off, and refuses it.
pub(crate) struct CollisionSolid {
    pub(crate) hull: Collider,
    pub(crate) pose: Isometry3d,
}

impl CollisionSolid {
    /// Its corners about the root.
    pub(crate) fn corners(&self) -> impl Iterator<Item = Vec3> + '_ {
        let scale = self.hull.scale();
        (hull_corners(&self.hull).iter()).map(move |&corner| self.pose * (scale * corner))
    }
}

/// The authority root's simulation state at spawn.
struct AuthorityState {
    /// Pre-sized at force resolution (`track::sim::TrackGripElements` owns the fixed-size
    /// invariant), never an empty vector awaiting a first-tick resize.
    grip: TrackGripElements,
    /// Only `engine.idle_rpm` reaches it (the crank seed); the geometry-coupled params (gears,
    /// kappa, sprocket radius) live in the kind's `Drivetrain`, built on the measured `RigGeom`.
    transmission: TankTransmission,
    engine: EngineRun,
    /// The Driver's ledger, empty: nothing has been felt before the first tick. It averages one
    /// shift cut, a gearbox datum the nominal params carry.
    sense: DriverSense,
    /// The rounds on its spare belts.
    spare: u32,
    /// Every round on its fuze's default mode.
    fuzes: WeaponFuzes,
    servos: TankServos,
}

struct NodeEntry {
    name: Name,
    /// Its local rest pose, as authored.
    transform: Transform,
    /// Its parent's member id; a child of the loader's scene wrapper hangs under the root.
    parent: usize,
}

struct ServoEntry {
    node: usize,
    spec: ServoSpec,
    /// Spawn data, never a first-tick capture.
    rest: ServoRest,
    /// `None` for every servo but a gunner's Pitch servo.
    deck: Option<OverDeck>,
}

struct WeaponEntry {
    muzzle: usize,
    barrel: Option<BarrelEntry>,
    /// Its breech block's node, and where the block stands there.
    block: Option<(usize, BreechBlock)>,
    /// The weapon as every instance carries it but for [`Weapon::barrel`], the instance's barrel
    /// entity.
    weapon: Weapon,
}

/// A weapon's recoiling barrel node, and its recoil where the weapon reciprocates; the rest is
/// authored data.
struct BarrelEntry {
    node: usize,
    recoil: Option<RecoilParams>,
}

/// The game's damage model: one ballistic volume, or more of one ([`classify_volume`]).
struct VolumeEntry {
    node: usize,
    /// Its armour lies outside the main armour (`VolumeSpec::External`), marked on whatever carries
    /// the volume.
    external: bool,
    matter: VolumeMatter,
}

/// The game's damage model: what a volume's node and its primitives' parts carry.
enum VolumeMatter {
    /// One substance, on the node, over `parts` parts.
    Single {
        /// Its HP pool and facets; `None` for armour, which has nothing to lose.
        component: Option<ComponentSpec>,
        substance: NodeSubstance,
        parts: usize,
    },
    /// Several, armour only: each primitive's part, in creation order, a volume of its own
    /// substance.
    Split(Vec<BallisticVolume>),
    /// `parts` parts of a component that stands on another node ([`VolumeSpec::PartOf`]). They
    /// name it, and the node here is no volume.
    PartOf { parts: usize },
}

enum NodeSubstance {
    Hard(BallisticVolume),
    /// A crew box's (ADR-0040): its parts are crew box parts of the set.
    Witness(WitnessVolume),
}

/// One collision proxy node's convex hulls, every primitive's in order, and its friction.
struct ProxyEntry {
    node: usize,
    colliders: Vec<Collider>,
    friction: Friction,
}

/// The root's authored body.
struct RootBody {
    hull: HullBody,
    mass: f32,
    angular_inertia: AngularInertia,
    centre_of_mass: Vec3,
    capabilities: TankCapabilities,
    views: TankViews,
    /// Every local recoil/tracer slot, in weapon slot order.
    sim: TankSim,
}

impl Body {
    /// Prepare the kind `blueprint` describes, its track shapes `track_colliders` and `belts`. Every
    /// refusal names the blueprint's file.
    pub(crate) fn new(
        blueprint: &TankBlueprint,
        track_colliders: TrackColliders,
        belts: Belts,
    ) -> Self {
        let (file, geometry, spec) = (&blueprint.file, &*blueprint.geometry, &*blueprint.spec);
        let rig = resolve_rig_nodes(file, geometry, spec);
        let needed = needed_nodes(geometry, &rig);
        // Geometry index to member id.
        let mut member: Vec<Option<usize>> = vec![None; geometry.nodes.len()];
        let mut nodes = Vec::new();
        for (index, node) in geometry.nodes.iter().enumerate().skip(1) {
            if !needed.contains(&index) {
                continue;
            }
            // Parent 0 is the loader's scene-wrapper node — identity transform while bevy_gltf's
            // coordinate conversion stays off (shadow-pinned), so folding it into the root is
            // pose-neutral.
            let parent = match node.parent {
                Some(0) | None => ROOT,
                Some(parent) => {
                    member[parent].expect("extraction order puts parents before children")
                }
            };
            nodes.push(NodeEntry {
                name: Name::new(node.name.clone()),
                transform: node.transform,
                parent,
            });
            member[index] = Some(nodes.len());
        }
        let at = |index: usize| member[index].expect("a needed node is a member");

        let servos = rig
            .servo_entries
            .iter()
            .zip(&rig.servo_nodes)
            .map(|(&(name, servo), &index)| ServoEntry {
                node: at(index),
                spec: servo.clone(),
                rest: ServoRest(geometry.nodes[index].transform.rotation),
                deck: (spec.gunner.as_ref().filter(|gunner| gunner.pitch == *name))
                    .zip(geometry.deck_stop.clone())
                    .map(|(gunner, stop)| OverDeck {
                        turret: (rig.servo_entries.iter())
                            .position(|(name, _)| **name == gunner.yaw)
                            .expect("the sheet's validate() declares the gunner's servos"),
                        stop,
                    }),
            })
            .collect();
        let weapons: Vec<_> = rig
            .weapon_entries
            .iter()
            .zip(&rig.weapon_nodes)
            .map(|(&(name, weapon), nodes)| {
                let built = Weapon::of_sheet(spec, name, weapon).unwrap_or_else(|err| {
                    panic!(
                        "{file}: weapon `{name}`: {err} — the spec's validate() resolves every \
                         round"
                    )
                });
                WeaponEntry {
                    muzzle: at(nodes.muzzle),
                    barrel: nodes.barrel.map(|index| BarrelEntry {
                        node: at(index),
                        recoil: weapon.recoil.map(|spring| RecoilParams {
                            rest: geometry.nodes[index].transform.translation,
                            spring,
                        }),
                    }),
                    block: (nodes.block.zip(weapon.block())).map(|(index, block)| {
                        let shut = geometry.nodes[index].transform.translation;
                        (at(index), BreechBlock::new(shut, block))
                    }),
                    weapon: built,
                }
            })
            .collect();

        // The parts, numbered after the nodes, each with its node's index in `nodes`.
        let mut parts = Vec::new();
        // The extractor's list, name-sorted: volumes have no wire index, but a stable order of
        // creation is part of deterministic spawn.
        let volumes = (geometry.ballistic_volumes.iter())
            .map(|&index| {
                let first = 1 + nodes.len() + parts.len();
                let node = &geometry.nodes[index];
                let name = node.name.as_str();
                // None is main armour, which is most of the tank.
                let whole = spec.volume_on(name);
                let facets = whole.map(|(_, facets)| facets);
                let ids = (
                    at(index),
                    at(whole.map_or(index, |(whole, _)| geometry.by_name[whole])),
                );
                let (volume, shapes) = classify_volume(file, name, facets, node, ids, first);
                for (id, (shape, surfaces, role)) in (first..).zip(shapes) {
                    parts.push((id, at(index) - 1, shape, surfaces, role));
                }
                volume
            })
            .collect();
        let stowed = StowedShells::new(spec, |node| at(geometry.by_name[node]), hard_matter);
        let armour = armour_template(&rig, &nodes, &at, &parts, &stowed, &belts);
        let turret_body = TurretBody {
            mass: spec.turret.mass.0,
            angular_inertia: spec.turret.angular_inertia(),
            centre_of_mass: armour
                .mass_centre(at(rig.turret), &|node| nodes[node - 1].transform)
                .expect("the turret node is a frame of the tank's armour set"),
        };
        let assembly = &geometry.nodes[rig.turret];
        let centre_of_mass = geometry.nodes[rig.center_of_mass].root_position;
        let angular_inertia = spec.hull_angular_inertia();
        let hull_body = HullBody::new(
            file,
            spec.mass,
            centre_of_mass,
            angular_inertia,
            turret_body,
            Transform::from_translation(assembly.root_position)
                .with_rotation(assembly.root_rotation),
        );

        let proxies = geometry
            .collision_proxies
            .iter()
            .map(|&index| {
                let node = &geometry.nodes[index];
                assert!(
                    !node.primitives.is_empty(),
                    "{file}: collision proxy `{}` captured no mesh data",
                    node.name
                );
                ProxyEntry {
                    node: at(index),
                    colliders: node
                        .primitives
                        .iter()
                        .flat_map(|primitive| proxy_hulls(&node.name, primitive))
                        .collect(),
                    friction: proxy_friction(spec, &node.name),
                }
            })
            .collect();

        let params = &*blueprint.transmission;
        let transmission = TankTransmission::from_spec(params);
        let resolution = crate::track::contact::forces::CONTACT_RESOLUTION;
        let authority = AuthorityState {
            grip: TrackGripElements::for_links(resolution.stations, resolution.lateral_points),
            transmission,
            engine: EngineRun::idling(params),
            sense: DriverSense::for_cut(params.shift_ticks),
            spare: spec.spare_rounds(),
            fuzes: WeaponFuzes {
                weapons: (weapons.iter())
                    .map(|entry| FuzePicks::of(&entry.weapon.rounds))
                    .collect(),
            },
            servos: TankServos::for_count(spec.servos.len()),
        };
        let collision_solids = collision_solids(geometry, &track_colliders);
        let bounds = (collision_solids.iter().flat_map(CollisionSolid::corners))
            .fold([Vec3::INFINITY, Vec3::NEG_INFINITY], |[low, high], at| {
                [low.min(at), high.max(at)]
            });
        let root = RootBody {
            hull: hull_body,
            mass: spec.mass,
            angular_inertia,
            centre_of_mass,
            // Per-tank capability requirements (design §7b) — read by `track::sim::drive_target`.
            capabilities: TankCapabilities {
                requirements: spec.capabilities.clone(),
                drive_controls: spec.drive_controls.clone(),
            },
            views: views(file, spec, geometry, assembly.root_position, bounds[1].y),
            sim: TankSim {
                weapons: vec![WeaponState::default(); rig.weapon_entries.len()],
            },
        };
        let air = Air::all(geometry, spec, |index| member[index].is_some());
        let contact_radius = contact_radius(geometry, &track_colliders);
        Self {
            geometry: Arc::clone(&blueprint.geometry),
            transmission: Arc::clone(&blueprint.transmission),
            track_colliders,
            authority,
            nodes,
            servos,
            weapons,
            volumes,
            stowed,
            belts,
            armour,
            proxies,
            roadwheels: geometry
                .roadwheels
                .iter()
                .map(|&(index, side)| (at(index), side))
                .collect(),
            hull: at(rig.hull),
            turret: at(rig.turret),
            turret_body,
            gunner_yaw: at(rig.gunner_yaw),
            gun: at(rig.gunner_pitch),
            muzzle: at(rig.primary_muzzle),
            root,
            contact_radius,
            bounds,
            collision_solids,
            air,
        }
    }

    pub(crate) fn views(&self) -> &TankViews {
        &self.root.views
    }

    pub(crate) fn stowed(&self) -> &StowedShells {
        &self.stowed
    }

    pub(crate) fn belts(&self) -> &Belts {
        &self.belts
    }

    /// The model's nodes and the surfaces the simulation reads of them.
    pub(crate) fn geometry(&self) -> &TankGeometry {
        &self.geometry
    }

    /// Travel limits in assembled [`ServoIndex`] order; `None` denotes continuous travel.
    pub(crate) fn servo_travel_limits(
        &self,
    ) -> impl ExactSizeIterator<Item = Option<(f32, f32)>> + '_ {
        self.servos.iter().map(|servo| servo.spec.travel_limits())
    }

    pub(crate) fn track_colliders(&self) -> &TrackColliders {
        &self.track_colliders
    }

    /// DERIVED conservative body radius in metres, from declared collision proxies and prepared
    /// track shapes. Each ancestor contributes its translation and largest scale to a sphere;
    /// rotations preserve that sphere, including arbitrary servo angles.
    pub(crate) fn contact_radius(&self) -> f32 {
        self.contact_radius
    }

    /// DERIVED: the root-local box, by its low and its high corner, about the tank's collision
    /// construction at its authored pose.
    pub(crate) fn bounds(&self) -> [Vec3; 2] {
        self.bounds
    }

    /// DERIVED: how high (m) the tank's collision construction reaches over its root, at its
    /// authored pose.
    pub(crate) fn height(&self) -> f32 {
        self.bounds[1].y
    }

    /// DERIVED: how the tank stands over the ground it spawns on, posed by `rotation`: the stance
    /// enclosing its collision construction ([`Self::collision_solids`]). Collision geometry alone: it
    /// is what meets the ground.
    pub(crate) fn stance(&self, rotation: Quat) -> crate::terrain_grid::Stance {
        crate::terrain_grid::Stance::enclosing(self.collision_points(rotation))
    }

    /// DERIVED: the convex solids of the tank's collision construction: the declared proxies' hulls, then
    /// the track shapes it stands on, the rest belt's ground face among them (`TrackColliders::stands_on`).
    pub(crate) fn collision_solids(&self) -> &[CollisionSolid] {
        &self.collision_solids
    }

    /// The corners of every one of [`Self::collision_solids`], posed by `rotation`.
    pub(crate) fn collision_points(&self, rotation: Quat) -> impl Iterator<Item = Vec3> + '_ {
        (self.collision_solids.iter())
            .flat_map(CollisionSolid::corners)
            .map(move |point| rotation * point)
    }

    /// Spawn-time wire pose, from the same initial mechanism state as `authority_state`.
    pub(crate) fn initial_servo_angles(&self) -> Vec<f32> {
        self.authority
            .servos
            .states
            .iter()
            .map(|state| state.current())
            .collect()
    }

    /// Its weapons in slot order, each but for its barrel entity.
    pub(crate) fn weapons(&self) -> impl ExactSizeIterator<Item = &Weapon> {
        self.weapons.iter().map(|entry| &entry.weapon)
    }

    /// What each weapon starts a life with, for a root a test puts on the wire by hand.
    #[cfg(test)]
    pub(crate) fn weapon_state(&self, load: &ShellLoad) -> (WeaponGate, WeaponFuzes) {
        (self.gate(load), self.authority.fuzes.clone())
    }

    /// Its guns as a life begins, with `load` for shells.
    pub(crate) fn gate(&self, load: &ShellLoad) -> WeaponGate {
        let weapons =
            (self.weapons()).map(|gun| WeaponGateState::stowed(&gun.fire_cycle, load.counts()));
        WeaponGate {
            weapons: weapons.collect(),
            spare: self.authority.spare,
        }
    }

    /// The authority root's simulation state, inserted with `Tank` before the root can replicate
    /// or simulate. The glb is a view and never initializes replicated state.
    pub(crate) fn authority_state(&self, load: &ShellLoad) -> impl Bundle {
        let state = &self.authority;
        (
            state.grip.clone(),
            state.transmission,
            state.engine,
            state.sense.clone(),
            // The shaped drive signal starts at rest, as the command does.
            DriveSignal::default(),
            // Replicated client attachment must preserve the arriving authority value.
            self.gate(load),
            state.fuzes.clone(),
            state.servos.clone(),
            ServoMechanism::new(&self.transmission),
        )
    }

    /// Assemble one instance's simulation body under `root`, in one command batch, in the order
    /// its members are numbered. The GLB scene is not consulted.
    pub(super) fn assemble(&self, commands: &mut Commands, root: Entity) {
        let mut members = Vec::with_capacity(1 + self.nodes.len());
        members.push(root);
        for node in &self.nodes {
            let parent = members[node.parent];
            members.push(
                commands
                    .spawn((node.name.clone(), node.transform, ChildOf(parent)))
                    .id(),
            );
        }
        for (slot, servo) in self.servos.iter().enumerate() {
            commands.entity(members[servo.node]).insert((
                servo.spec.clone(),
                ServoCommand::default(),
                ServoIndex(slot),
                TankRoot(root),
                servo.spec.role,
                servo.rest,
            ));
            if let Some(deck) = &servo.deck {
                commands.entity(members[servo.node]).insert(deck.clone());
            }
        }
        for (slot, weapon) in self.weapons.iter().enumerate() {
            commands.entity(members[weapon.muzzle]).insert((
                Muzzle,
                TankRoot(root),
                WeaponIndex(slot),
                Weapon {
                    barrel: weapon.barrel.as_ref().map(|barrel| members[barrel.node]),
                    ..weapon.weapon.clone()
                },
            ));
            if let Some(barrel) = &weapon.barrel {
                let entity = members[barrel.node];
                commands
                    .entity(entity)
                    .insert((GunBarrel, WeaponIndex(slot), TankRoot(root)));
                if let Some(recoil) = barrel.recoil {
                    commands.entity(entity).insert(recoil);
                }
            }
            if let Some((node, block)) = weapon.block {
                (commands.entity(members[node])).insert((block, WeaponIndex(slot), TankRoot(root)));
            }
        }
        for volume in &self.volumes {
            let node = members[volume.node];
            let mut entity = commands.entity(node);
            // A part is the primitive's identity; its shape and surfaces live in the set alone.
            match &volume.matter {
                VolumeMatter::Single {
                    component,
                    substance,
                    parts,
                } => {
                    entity.insert(VolumeOf(root));
                    if let Some(component) = component {
                        if let Some(crew) = component.crew {
                            // Seat role + its native occupant (topology B): `home == seat` at
                            // spawn, so competence is 1.0 until a backfill swap moves an occupant
                            // to a foreign seat.
                            entity.insert((crew, Crewman { home: crew }));
                        }
                        if let Some(function) = component.function {
                            entity.insert((function.role, function.supply));
                        }
                        // Damageable (module/crew): an HP pool the march depletes.
                        entity.insert((ComponentVolume, ComponentHealth::full(component.hp)));
                    } else {
                        // Pure armour: resists + shadows spall, nothing to lose.
                        entity.insert(ArmorVolume);
                        if volume.external {
                            entity.insert(ExternalArmour);
                        }
                    }
                    match substance {
                        NodeSubstance::Hard(volume) => entity.insert(volume.clone()),
                        NodeSubstance::Witness(volume) => entity.insert(volume.clone()),
                    };
                    for _ in 0..*parts {
                        members.push(commands.spawn((ChildOf(node), Transform::IDENTITY)).id());
                    }
                }
                VolumeMatter::PartOf { parts } => {
                    for _ in 0..*parts {
                        members.push(commands.spawn((ChildOf(node), Transform::IDENTITY)).id());
                    }
                }
                VolumeMatter::Split(parts) => {
                    entity.insert((VolumeOf(root), ArmorVolume));
                    for shard in parts {
                        let mut part = commands.spawn((ChildOf(node), Transform::IDENTITY));
                        // The primitive IS the volume here ([`classify_volume`]): it carries the
                        // factor the walk reads and the ownership the impulse path resolves.
                        part.insert((shard.clone(), VolumeOf(root)));
                        if volume.external {
                            part.insert(ExternalArmour);
                        }
                        members.push(part.id());
                    }
                }
            }
        }
        self.stowed.spawn(commands, root, &mut members);
        self.belts.spawn(commands, root, &mut members);
        self.armour.instantiate(&members).insert(commands, root);
        for proxy in &self.proxies {
            spawn_proxy_parts(
                commands,
                members[proxy.node],
                &proxy.colliders,
                proxy.friction,
            );
        }
        // The track view reads the stations' side and pose; the belt force model uses the BAKED
        // rest circles, so articulation is view-only. A station is also its wheel's ballistic
        // volume (pure armour, no `hp`), so no damage path can despawn one out from under the
        // track rig.
        for &(node, side) in &self.roadwheels {
            commands.entity(members[node]).insert(Roadwheel { side });
        }
        commands.entity(members[self.hull]).insert(Hull);
        commands.entity(members[self.gun]).insert(Gun);
        commands
            .entity(members[self.turret])
            .insert((Turret, self.turret_body));
        let body = &self.root;
        commands.entity(root).insert((
            explicit_mass(body.mass, body.centre_of_mass, body.angular_inertia),
            body.hull,
            body.capabilities.clone(),
            body.views.clone(),
            Visibility::Inherited,
            // Readiness and belt supply live in `WeaponGate`; servo state lives in the root's
            // `TankServos` on the authority or `StreamedServoPose` on a replica.
            body.sim.clone(),
            Rig {
                hull: members[self.hull],
                turret: members[self.turret],
                gunner_yaw: members[self.gunner_yaw],
                gun: members[self.gun],
                muzzle: members[self.muzzle],
            },
            WeaponSlots(
                (self.weapons.iter())
                    .map(|weapon| members[weapon.muzzle])
                    .collect(),
            ),
            SimParts(
                self.nodes
                    .iter()
                    .zip(&members[1..])
                    .map(|(node, &entity)| (node.name.as_str().to_owned(), entity))
                    .collect(),
            ),
        ));

        // UNIT SCALE AT THE ROOT, BIT-EXACTLY (§13.6). `bake::manifold_gate` refuses an authored
        // scale other than 1 and `ballistics::collect` refuses a collider that reaches the world at
        // one, but the collector only judges a CANDIDATE: a scaled root moves and shrinks every
        // collider's world AABB, so the swept query can miss the armour entirely and leave nothing
        // to refuse. The root bundle is arbitrary caller data, so this is where that seam closes —
        // before the first corridor, by name, on the whole hierarchy at once.
        commands.queue(move |world: &mut World| {
            let scale = world.get::<Transform>(root).map_or(Vec3::ONE, |t| t.scale);
            assert_eq!(
                scale.to_array().map(f32::to_bits),
                [1.0f32.to_bits(); 3],
                "tank root {root} was spawned at scale {scale:?}, not 1 — armour is certified in \
                 the buffer it was authored in and reaches the world through an unscaled hierarchy"
            );
        });
    }
}

/// A weapon's nodes, `N` a geometry index or one not found yet. `barrel` and `block` are `None` on
/// a weapon that has none, never for a name not found.
struct WeaponNodes<N> {
    muzzle: N,
    barrel: Option<usize>,
    block: Option<usize>,
}

/// Every spec-declared node resolved to a geometry index, in the deterministic sorted orders the
/// wire indices are assigned from. Produced by [`resolve_rig_nodes`], which asserts the rig
/// contract before returning — so every field here is a node that exists.
struct RigNodes<'a> {
    servo_entries: Vec<(&'a String, &'a ServoSpec)>,
    servo_nodes: Vec<usize>,
    weapon_entries: Vec<(&'a String, &'a WeaponSpec)>,
    weapon_nodes: Vec<WeaponNodes<usize>>,
    /// The Gunner's Pitch servo, anchor of the gun chain.
    gunner_pitch: usize,
    gunner_yaw: usize,
    hull: usize,
    center_of_mass: usize,
    /// Structural assembly root declared by `TurretSpec::node`, independently of the optic chain.
    turret: usize,
    /// The single `Primary` weapon's muzzle — the rig's main bore.
    primary_muzzle: usize,
    /// The nodes that carry racks.
    rack_nodes: Vec<usize>,
}

/// Resolve every spec-declared node name against the extracted geometry, fail-fast: a single
/// assertion names `file` and ALL missing nodes at once rather than panicking on the first.
/// Index-bearing collections are sorted here because wire-derived indices must never depend on
/// `HashMap` iteration order.
fn resolve_rig_nodes<'a>(
    file: &str,
    geometry: &'a TankGeometry,
    spec: &'a TankSpec,
) -> RigNodes<'a> {
    let mut servo_entries: Vec<_> = spec.servos.iter().collect();
    servo_entries.sort_by_key(|(node, _)| node.as_str());
    let mut weapon_entries: Vec<_> = spec.weapons.iter().collect();
    weapon_entries.sort_by_key(|(name, _)| name.as_str());

    let mut missing: Vec<String> = Vec::new();
    let mut resolve = |name: &str| -> Option<usize> {
        let found = geometry.by_name.get(name).copied();
        if found.is_none() {
            missing.push(name.to_string());
        }
        found
    };
    let servo_nodes: Vec<Option<usize>> = servo_entries
        .iter()
        .map(|(node, _)| resolve(node))
        .collect();
    let weapon_nodes: Vec<WeaponNodes<Option<usize>>> = weapon_entries
        .iter()
        .map(|(_, weapon)| WeaponNodes {
            muzzle: resolve(&weapon.muzzle),
            barrel: weapon.barrel.as_deref().and_then(&mut resolve),
            block: (weapon.block()).and_then(|block| resolve(&block.node)),
        })
        .collect();
    // A declared component whose node is not a ballistic volume is a facet
    // hung on something the march will never meet — silently inert, so it fails here by name.
    let mut inert: Vec<&str> = spec
        .volumes
        .keys()
        .map(String::as_str)
        .filter(|name| !geometry.is_ballistic(name))
        .collect();
    inert.sort_unstable();
    assert!(
        inert.is_empty(),
        "{file}: `volumes` declares entries on nodes that are not ballistic volumes (no primitive \
         of theirs wears a registry substance material, so the march can never reach them): \
         {inert:?} — give each a substance material in the model or remove its entry"
    );
    let (gunner_yaw, gunner_pitch) = match &spec.gunner {
        Some(gunner) => (resolve(&gunner.yaw), resolve(&gunner.pitch)),
        None => (None, None),
    };
    let racks: BTreeSet<&str> = (spec.racks().into_iter())
        .flat_map(|(_, places)| places)
        .map(|place| place.on.as_str())
        .collect();
    let rack_nodes: Vec<Option<usize>> = racks.into_iter().map(&mut resolve).collect();
    let turret_index = resolve(&spec.turret.node);
    let hull_index = resolve("Hull");
    let com_index = resolve("Center_Of_Mass");

    // The single `Primary` weapon supplies the rig's main bore (`Rig.muzzle`) — what the bore HUD
    // reads and LMB fires. Trigger never speaks to aiming; the chain handles come from the
    // gunner's station above.
    let primary_muzzle_index = weapon_entries
        .iter()
        .zip(&weapon_nodes)
        .find(|((_, weapon), _)| weapon.trigger == Trigger::Primary)
        .and_then(|(_, nodes)| nodes.muzzle);

    // Contract: declared nodes, the main-bore chain, a collider, and roadwheels on both tracks.
    if primary_muzzle_index.is_none() {
        missing.push("<a Primary weapon>".into());
    }
    if gunner_pitch.is_none() {
        missing.push("<a Pitch servo above the Primary weapon's muzzle>".into());
    }
    // The declared lists resolved at extraction (a missing name fails there, naming it), so these
    // only restate the structural minimum the assembler needs.
    if geometry.collision_proxies.is_empty() {
        missing.push("<a declared collision proxy>".into());
    }
    for side in [TrackSide::Left, TrackSide::Right] {
        if !geometry.roadwheels.iter().any(|&(_, s)| s == side) {
            missing.push(format!("<a declared {side:?} roadwheel>"));
        }
    }
    assert!(
        missing.is_empty(),
        "{file}: the tank model is missing required rig nodes: {missing:?} — add them to the \
         model, or name the model's own nodes in the sheet"
    );

    let checked = |index: Option<usize>| index.expect("contract checked");
    RigNodes {
        servo_entries,
        servo_nodes: servo_nodes.into_iter().map(checked).collect(),
        weapon_entries,
        weapon_nodes: (weapon_nodes.into_iter())
            .map(|nodes| WeaponNodes {
                muzzle: checked(nodes.muzzle),
                barrel: nodes.barrel,
                block: nodes.block,
            })
            .collect(),
        gunner_pitch: checked(gunner_pitch),
        gunner_yaw: checked(gunner_yaw),
        hull: checked(hull_index),
        center_of_mass: checked(com_index),
        turret: checked(turret_index),
        primary_muzzle: checked(primary_muzzle_index),
        rack_nodes: rack_nodes.into_iter().map(checked).collect(),
    }
}

/// The geometry indices of every node the body spawns ([`Body::nodes`]).
fn needed_nodes(geometry: &TankGeometry, nodes: &RigNodes) -> HashSet<usize> {
    let mut needed: HashSet<usize> = HashSet::new();
    let mut include = |mut index: usize| {
        while index != 0 && needed.insert(index) {
            index = geometry.nodes[index].parent.unwrap_or(0);
        }
    };
    for &index in &nodes.servo_nodes {
        include(index);
    }
    for weapon in &nodes.weapon_nodes {
        include(weapon.muzzle);
        weapon.barrel.into_iter().for_each(&mut include);
        weapon.block.into_iter().for_each(&mut include);
    }
    for &index in &geometry.ballistic_volumes {
        include(index);
    }
    for &(index, _) in &geometry.roadwheels {
        include(index);
    }
    for &index in &geometry.collision_proxies {
        include(index);
    }
    for &index in &nodes.rack_nodes {
        include(index);
    }
    include(nodes.hull);
    include(nodes.turret);
    needed
}

/// One armour volume or crew box primitive's shape, surfaces and role.
type PartShape = (Collider, BallisticSurfaces, Role<usize>);

/// The game's damage model: ballistic volume `name`, member `node` with its parts numbered from
/// member `first`, as the template spawns it (the volume bundle, design
/// `armor-penetration-and-damage.md` §12: composition, not a `kind` enum — the substance carries
/// resistance, optional facets layer roles on top), and a query-only trimesh shape per captured
/// primitive, built once from the extracted buffers ([`MeshGeometry::trimesh_collider`]: the exact
/// parry construction avian's `TrimeshFromMesh` performs, design §7.1). The shape lives in the
/// tank's armour set, never in physics, so it never perturbs the body — watertight solids may be
/// concave, fine for the march's raycast (ADR-0008).
///
/// The extracted buffers are node-LOCAL, and each primitive's entity sits under its volume's node
/// at an IDENTITY local transform. The set composes the node's chain rigidly, and a ballistic
/// volume's chain is unit-scale by contract (`bake::manifold_gate`, asserted again where the set
/// links it), so the shape the walk meets is the buffer the gate certified.
///
/// # Where the factor lands, and why it is not always the node
///
/// A `BallisticVolume` is the unit the walk reads a factor from AND the entity damage is addressed
/// to (`ballistics::walk`'s `VolumeTable`, `resolve`'s deposits), so those two must be the same
/// entity. That works exactly while a node is ONE substance, which is every part of this tank but
/// the road wheels — §13.7 authors a mixed-substance part as one object holding one closed shell
/// per substance region, and the wheel is `MildSteel` bodies + `Rubber` rims in a single object.
///
/// So: a single-substance node carries `BallisticVolume` itself. A mixed-substance node hands the
/// role down to its per-primitive part entities — one glTF primitive is one material by
/// construction, so each is a volume of exactly one substance, and the walk (which already tracks
/// presence per primitive) sees two honest volumes instead of one averaged lie.
///
/// A witness node (ADR-0040) carries `WitnessVolume` instead of `BallisticVolume`, and its
/// primitives are its set's crew box parts: no walk reads them; the witness pass does. It is never
/// split — L2.WITNESS_ROLE certifies a witness node crew, and L2.COMPONENT_SUBSTANCE certifies a
/// crew volume one substance.
///
/// `whole` is the member that `node`'s parts name as their volume: the node itself, or the
/// component it is more of ([`VolumeSpec::PartOf`]), whose `facets` these are.
///
/// The cost is that a mixed node cannot address damage: `hp` lives on the node, the deposits name
/// the shard. L2.COMPONENT_SUBSTANCE refuses such an asset at admission. Lifting it means keying
/// the walk's factor table per primitive instead of per volume — a §13 core change.
fn classify_volume(
    file: &str,
    name: &str,
    facets: Option<&VolumeSpec>,
    geometry: &crate::bake::NodeGeometry,
    (node, whole): (usize, usize),
    first: usize,
) -> (VolumeEntry, Vec<PartShape>) {
    let groups = geometry.substance_groups();
    // The extractor only lists a node here if a primitive of its wears a substance.
    assert!(
        !groups.is_empty(),
        "{file}: ballistic volume `{name}` captured no substance primitive"
    );
    let component = facets.and_then(VolumeSpec::component);
    // `Some` for a node of one substance, which the node carries.
    let single = (groups.len() == 1).then(|| {
        let (substance, primitives) = groups.iter().next().expect("exactly one group");
        let resolved = primitives[0]
            .substance
            .as_ref()
            .expect("grouped by substance");
        match resolved.matter {
            Matter::Hard {
                factor,
                debris_ratio,
            } => NodeSubstance::Hard(hard_substance(
                &resolved.name,
                resolved.id,
                factor,
                debris_ratio,
            )),
            Matter::Witness => NodeSubstance::Witness(WitnessVolume {
                substance: (*substance).to_owned(),
            }),
        }
    });
    assert!(
        single.is_some() || component.is_none(),
        "{file}: L2.COMPONENT_SUBSTANCE certified component volume `{name}` one substance, yet it \
         wears {}",
        groups.len()
    );
    let mut shards = Vec::new();
    let mut shapes = Vec::new();
    for primitives in groups.values() {
        for primitive in primitives {
            // The certificate names the model, not the sheet: a part the sheet has declared a volume
            // since comes here unproven (ADR-0035), and the collider's own panic would not name it.
            if let Some(fault) = primitive.malformed_indices() {
                panic!(
                    "{file}: the mesh of ballistic volume `{name}` is malformed: {fault}. The asset \
                     door refuses it: mend it in the .blend and build the tank again"
                );
            }
            // The volume a part belongs to: the one its node is of, or (split) the primitive itself.
            let role = match &single {
                Some(NodeSubstance::Witness(_)) => Role::CrewBox(whole),
                Some(NodeSubstance::Hard(_)) => Role::Armour(whole),
                None => {
                    let resolved = primitive.substance.as_ref().expect("grouped by substance");
                    let Matter::Hard {
                        factor,
                        debris_ratio,
                    } = resolved.matter
                    else {
                        unreachable!(
                            "L2.WITNESS_ROLE and L2.COMPONENT_SUBSTANCE: a witness node is one \
                             substance"
                        )
                    };
                    shards.push(hard_substance(
                        &resolved.name,
                        resolved.id,
                        factor,
                        debris_ratio,
                    ));
                    Role::Armour(first + shapes.len())
                }
            };
            shapes.push((primitive.trimesh_collider(), primitive.surfaces(), role));
        }
    }
    let matter = match single {
        Some(_) if whole != node => VolumeMatter::PartOf {
            parts: shapes.len(),
        },
        Some(substance) => VolumeMatter::Single {
            component: component.cloned(),
            substance,
            parts: shapes.len(),
        },
        None => VolumeMatter::Split(shards),
    };
    let volume = VolumeEntry {
        node,
        external: matches!(facets, Some(VolumeSpec::External)),
        matter,
    };
    (volume, shapes)
}

/// The walk's reading of hard substance `name`, `substance` in the registry, its matter's `factor`
/// and `debris_ratio`.
fn hard_substance(
    name: &str,
    substance: crate::substances::SubstanceId,
    factor: f32,
    debris_ratio: f32,
) -> BallisticVolume {
    BallisticVolume {
        material: VolumeMaterial {
            substance,
            feedback: crate::substances::SubstanceRegistry::shipped_static()
                .hard(name)
                .expect("the bake certified the volume's hard substance")
                .feedback,
            factor,
            debris_ratio,
        },
        substance: name.to_owned(),
    }
}

/// The walk's reading of a body the sheet names the `substance` of: a shell, a track.
pub(super) fn hard_matter(substance: &str) -> BallisticVolume {
    const CERTIFIED: &str = "the bake certified the sheet's hard substances (`L2.SPEC`)";
    let registry = crate::substances::SubstanceRegistry::shipped_static();
    let hard = registry.hard(substance).expect(CERTIFIED);
    let id = registry.id(substance).expect(CERTIFIED);
    hard_substance(substance, id, hard.factor(), hard.debris_ratio)
}

/// The tank's armour set ([`ArmourTemplate`]): its nodes, the frames among them (each servo, each
/// recoiling barrel, each breech block, and the turret assembly a launch detaches), its volumes'
/// primitives, `parts` as `(member id, node index in nodes, shape, surfaces, role)`, the shells
/// in its racks and its tracks.
fn armour_template(
    rig: &RigNodes,
    nodes: &[NodeEntry],
    at: &dyn Fn(usize) -> usize,
    parts: &[(usize, usize, Collider, BallisticSurfaces, Role<usize>)],
    stowed: &StowedShells,
    belts: &Belts,
) -> ArmourTemplate {
    let frames: HashSet<usize> =
        rig.servo_nodes
            .iter()
            .copied()
            .chain(rig.weapon_entries.iter().zip(&rig.weapon_nodes).filter_map(
                |((_, weapon), nodes)| nodes.barrel.filter(|_| weapon.recoil.is_some()),
            ))
            .chain(rig.weapon_nodes.iter().filter_map(|nodes| nodes.block))
            .chain([rig.turret])
            .map(at)
            .collect();
    let armour_nodes: Vec<Node> = nodes
        .iter()
        .enumerate()
        .map(|(index, node)| Node {
            name: node.name.as_str(),
            id: index + 1,
            parent: (node.parent != ROOT).then(|| node.parent - 1),
            transform: node.transform,
            frame: frames.contains(&(index + 1)),
        })
        .collect();
    let volumes = (parts.iter()).map(|(id, node, shape, surfaces, role)| PartSource {
        id: *id,
        node: Some(*node),
        pose: Transform::IDENTITY,
        shape,
        surfaces: Some(surfaces),
        role: *role,
        there: true,
    });
    let first_shell = 1 + nodes.len() + parts.len();
    let shells = stowed.parts(first_shell, |member| member - 1);
    let tracks = belts.parts(first_shell + stowed.shells().len());
    ArmourTemplate::build(ROOT, &armour_nodes, volumes.chain(shells).chain(tracks))
}

/// Collision proxy `node_name`'s hulls for `primitive`: one convex hull per loose part, on the
/// Vehicle layer once spawned ([`MeshGeometry::convex_hull_colliders`]). Collision-only: they
/// contribute no mass (the root authors its own).
fn proxy_hulls(node_name: &str, primitive: &MeshGeometry) -> Vec<Collider> {
    primitive.convex_hull_colliders().unwrap_or_else(|| {
        panic!(
            "collision proxy `{node_name}`: the bake gate certifies every proxy's hulls \
             (declared_roles_resolve)"
        )
    })
}

/// The friction collision proxy `node`'s hulls carry: the substance the sheet's `colliders` entry
/// names. Both panics are bugs: the bake's proxies are the sheet's `colliders`, and the bake
/// refuses a sheet whose collider substance the registry gives no friction for
/// (`bake::collider_substances`, `L2.SPEC`).
pub(crate) fn proxy_friction(spec: &TankSpec, node: &str) -> Friction {
    let collider = spec
        .colliders
        .iter()
        .find(|collider| collider.node == node)
        .unwrap_or_else(|| {
            panic!("collision proxy `{node}` is not declared in `colliders`, yet the bake made it")
        });
    crate::substances::SubstanceRegistry::shipped_static()
        .contact_friction(&collider.substance)
        .unwrap_or_else(|err| {
            panic!("collision proxy `{node}`: {err}, yet the bake certified its sheet")
        })
}

/// One child collider under `parent` per hull in `colliders`, carrying `friction`: all parts of a
/// proxy ride the same body.
fn spawn_proxy_parts(
    commands: &mut Commands,
    parent: Entity,
    colliders: &[Collider],
    friction: Friction,
) {
    for collider in colliders {
        commands.spawn((
            ChildOf(parent),
            // ADR-0015 shields this authored local pose from position sync.
            authored_attachment(Transform::IDENTITY),
            collider.clone(),
            CollisionLayers::new([Layer::Vehicle], LayerMask::ALL),
            // Its substance's, like every collider's: the belt model owns the hull's grip
            // wherever the belts carry the load, and the proxies sit clear of the ground there.
            friction,
        ));
    }
}

/// Both player views, the Commander's about `pivot` and, at its nearest, over the `roof` of the box about
/// the tank ([`Body::bounds`]). The bake builds the Gunner's as its gate (`bake::aim_chain_contract`).
fn views(
    file: &str,
    spec: &TankSpec,
    geometry: &TankGeometry,
    pivot: Vec3,
    roof: f32,
) -> TankViews {
    let gunner = spec
        .gunner
        .as_ref()
        .expect("resolve_rig_nodes admits a tank with its Gunner's station");
    let commander = &spec.commander;
    let eyes = Vec3::new(
        -commander.eyes.left_m.0,
        commander.eyes.up_m.0,
        -commander.eyes.ahead_m.0,
    );
    assert!(
        eyes.is_finite() && pivot.y + eyes.y > roof,
        "{file}: commander.eyes: {eyes} beside the turret's node at {pivot} is not over the tank's roof, \
         {roof} m up; author the eyes of a commander with their head out of the hatch"
    );
    TankViews {
        gunner: GunnerView::shipped(spec, gunner, geometry).unwrap_or_else(|fault| {
            panic!(
                "{file}: {}: {}, yet the bake certified it",
                fault.field, fault.evidence
            )
        }),
        commander: CommanderView {
            fov: commander.field_deg.0.to_radians(),
            pivot,
            eyes,
            requires: commander.requires.clone(),
        },
    }
}

/// [`Body::contact_radius`].
fn contact_radius(geometry: &TankGeometry, track_colliders: &TrackColliders) -> f32 {
    let mut radius = track_colliders.contact_radius();
    for &index in &geometry.collision_proxies {
        let node = &geometry.nodes[index];
        let mut proxy = node
            .primitives
            .iter()
            .flat_map(|primitive| &primitive.positions)
            .map(|point| Vec3::from(*point).length())
            .fold(0.0, f32::max);
        let mut ancestor = Some(index);
        while let Some(index) = ancestor {
            let node = &geometry.nodes[index];
            proxy = transformed_radius(proxy, &node.transform);
            ancestor = node.parent;
        }
        radius = radius.max(proxy);
    }
    assert!(
        radius.is_finite() && radius > 0.0,
        "the eager bake certifies finite, nonempty tank collision geometry"
    );
    radius
}

/// DERIVED triangle-inequality bound for a sphere through one authored local transform.
fn transformed_radius(radius: f32, transform: &Transform) -> f32 {
    transform.translation.length() + transform.scale.abs().max_element() * radius
}

/// [`Body::collision_solids`].
fn collision_solids(
    geometry: &TankGeometry,
    track_colliders: &TrackColliders,
) -> Vec<CollisionSolid> {
    let proxies = geometry.collision_proxies.iter().flat_map(|&index| {
        let node = &geometry.nodes[index];
        (node.primitives.iter())
            .flat_map(move |primitive| proxy_hulls(&node.name, primitive))
            .map(move |mut hull| {
                // A convex hull has no curve to subdivide.
                hull.set_scale(node.root_scale, 0);
                CollisionSolid {
                    hull,
                    pose: Isometry3d::new(node.root_position, node.root_rotation),
                }
            })
    });
    let tracks = (track_colliders.stands_on()).map(|hull| CollisionSolid {
        hull: hull.clone(),
        pose: Isometry3d::IDENTITY,
    });
    proxies.chain(tracks).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::track::rig_geom::{fixture_geometry, fixture_sheet};

    /// Build the body a sheet file named `fixture.tank.ron` holding `spec`, an edit of the fixture
    /// kind's sheet, would give that kind's model.
    fn body_on(spec: TankSpec) -> Body {
        let gear = crate::kind::fixture().running_gear();
        let colliders = TrackColliders::new(gear, spec.track.friction());
        let belts = Belts::new(&spec.track, gear).expect("the fixture kind's own track");
        let geometry = fixture_geometry(&fixture_sheet());
        let blueprint = TankBlueprint::new(
            "fixture.tank.ron".into(),
            crate::bake::TankAsset::fixture(spec, geometry),
        );
        Body::new(&blueprint, colliders, belts)
    }

    /// The outside camera's nearest place is at the commander's eyes: a sheet that has them in the tank is
    /// refused as it is loaded, by its file and field.
    #[test]
    #[should_panic(expected = "fixture.tank.ron: commander.eyes")]
    fn eyes_under_the_roof_are_refused() {
        let mut spec = fixture_sheet();
        spec.commander.eyes.up_m.0 = 0.0;
        body_on(spec);
    }

    /// A structural node and a yaw actuator are distinct roles. Complete construction
    /// must resolve the sheet's handles separately even when the shipped fixture shares them.
    #[test]
    fn rig_resolution_keeps_assembly_and_gunner_yaw_separate() {
        let mut spec = fixture_sheet();
        let mut geometry = fixture_geometry(&spec);
        // Fixture construction adds an independent assembly, without assuming the fixture
        // kind's hull or any existing node is separate from its declared yaw.
        let name = "FixtureAssembly";
        assert!(!geometry.by_name.contains_key(name));
        geometry.by_name.insert(name.into(), geometry.nodes.len());
        geometry.nodes.push(crate::bake::NodeGeometry {
            name: name.into(),
            parent: Some(geometry.by_name["Hull"]),
            transform: Transform::IDENTITY,
            root_position: Vec3::ZERO,
            root_rotation: Quat::IDENTITY,
            root_scale: Vec3::ONE,
            primitives: Vec::new(),
        });
        spec.turret.node = name.into();
        let nodes = resolve_rig_nodes("fixture", &geometry, &spec);
        assert_eq!(nodes.turret, geometry.by_name[&spec.turret.node]);
        let gunner = spec.gunner.as_ref().unwrap();
        assert_eq!(nodes.gunner_yaw, geometry.by_name[&gunner.yaw]);
        assert_ne!(nodes.turret, nodes.gunner_yaw);
    }

    /// A tank kind whose sheet names a node its model lacks is refused when its template is built,
    /// at load, naming its file and the node; a template deferring resolution to spawn lets a
    /// server start and fail at its first join. Fixture: the shipped sheet with a servo renamed to
    /// a node no model holds.
    #[test]
    #[should_panic(expected = "fixture.tank.ron: the tank model is missing required rig nodes")]
    fn a_kind_naming_a_missing_node_is_refused_when_its_template_is_built() {
        let mut spec = fixture_sheet();
        let servo = spec
            .servos
            .keys()
            .next()
            .expect("the fixture tank has a servo")
            .clone();
        let entry = spec.servos.remove(&servo).expect("listed above");
        spec.servos.insert("FixtureMissingNode".into(), entry);
        body_on(spec);
    }

    /// A volume whose triangles name vertices it does not have stops the start naming the sheet and
    /// the part: the author of a sheet newer than its model's certificate has nothing else to go by
    /// (ADR-0035).
    #[test]
    #[should_panic(
        expected = "fixture.tank.ron: the mesh of ballistic volume `Plate` is malformed: triangle 0"
    )]
    fn a_volume_with_a_triangle_past_its_vertices_is_named() {
        let mut geometry = fixture_geometry(&fixture_sheet());
        let volume = geometry.ballistic_volumes[0];
        let node = &mut geometry.nodes[volume];
        for primitive in &mut node.primitives {
            primitive.indices[0] = u32::MAX;
        }
        classify_volume("fixture.tank.ron", "Plate", None, node, (1, 1), 1);
    }

    /// The game's damage model: the spawned rest-pose assembly and admitted hull must rebuild
    /// the full vehicle. Wreck physics relies on template admission using the actual assembly
    /// frame and vehicle centre, rather than identity or zero in their place.
    #[test]
    fn spawned_rest_bodies_rebuild_the_full_vehicle() {
        use avian3d::prelude::{CenterOfMass, Mass};
        use bevy::ecs::system::SystemState;
        use bevy::transform::helper::TransformHelper;

        let mut world = World::new();
        let root = world.spawn(Transform::IDENTITY).id();
        crate::kind::fixture()
            .body()
            .assemble(&mut world.commands(), root);
        world.flush();
        let turret = world.get::<Rig>(root).unwrap().turret;
        let mut transforms = SystemState::<TransformHelper>::new(&mut world);
        let rest = transforms
            .get(&world)
            .unwrap()
            .compute_global_transform(turret)
            .unwrap()
            .compute_transform();
        let assembly = *world.get::<TurretBody>(turret).unwrap();
        let mass = world.get::<Mass>(root).unwrap().0;
        let centre = world.get::<CenterOfMass>(root).unwrap().0;
        let full = world
            .get::<AngularInertia>(root)
            .unwrap()
            .tensor()
            .to_mat3();
        let (hull_mass, hull_centre, hull_inertia) =
            world.get::<HullBody>(root).unwrap().properties();
        let assembly_centre = rest.transform_point(assembly.centre_of_mass);
        let hull_moment = hull_mass * hull_centre;
        let assembly_moment = assembly.mass * assembly_centre;
        let vehicle_moment = mass * centre;
        // Resolution: absolute floors in kg, kg m and kg m² plus relative f32 allowance for
        // frame composition, principal-axis diagonalization and cancellation of summands.
        assert!((hull_mass + assembly.mass - mass).abs() <= 1e-5 + mass.abs() * 1e-5);
        assert!(
            (hull_moment + assembly_moment - vehicle_moment).length()
                <= 1e-5
                    + (hull_moment.length() + assembly_moment.length() + vehicle_moment.length())
                        * 1e-5
        );
        let hull = hull_inertia
            .tensor()
            .shifted(hull_mass, hull_centre - centre)
            .to_mat3();
        let assembly = assembly
            .angular_inertia
            .tensor()
            .rotated(rest.rotation)
            .shifted(assembly.mass, assembly_centre - centre)
            .to_mat3();
        let scale: f32 = [hull, assembly, full]
            .into_iter()
            .flat_map(|tensor| tensor.to_cols_array())
            .map(f32::abs)
            .sum();
        for error in (hull + assembly - full).to_cols_array() {
            assert!(error.abs() <= 1e-3 + scale * 1e-5, "inertia error {error}");
        }
    }

    /// The game's damage model: an invalid rest-pose mass split is refused by template build,
    /// before the first spawn. Fixture: a finite positive full-vehicle box too small to contain
    /// the assembly's inertia at rest.
    #[test]
    #[should_panic(expected = "fixture.tank.ron: mass/inertia_extents full-vehicle box")]
    fn an_impossible_rest_pose_is_refused_at_template_build() {
        let mut spec = fixture_sheet();
        spec.inertia_extents = (0.01, 0.01, 0.01);
        body_on(spec);
    }

    /// Spawn clearance must enclose constructed points at any rotation, including mirrored and
    /// nonuniform scale. Fixtures vary translation, scale and orientation independently; omitting
    /// either construction term breaks the bound on a transformed point.
    #[test]
    fn construction_radius_encloses_rotated_scaled_and_offset_points() {
        for translation in [Vec3::ZERO, Vec3::new(8.0, -3.0, 4.0)] {
            for scale in [Vec3::ONE, Vec3::new(-3.0, 0.5, 2.0)] {
                for angle in [0.0, 0.7, 2.1] {
                    let transform = Transform {
                        translation,
                        scale,
                        rotation: Quat::from_rotation_y(angle) * Quat::from_rotation_x(angle),
                    };
                    for point in [Vec3::X, Vec3::Y, Vec3::Z, Vec3::new(3.0, -4.0, 2.0)] {
                        assert!(
                            transform.transform_point(point).length()
                                <= transformed_radius(point.length(), &transform) + 1e-5
                        );
                    }
                }
            }
        }
    }

    fn tetra(offset: f32) -> MeshGeometry {
        MeshGeometry {
            positions: vec![
                [offset, 0.0, 0.0],
                [offset + 1.0, 0.0, 0.0],
                [offset, 1.0, 0.0],
                [offset, 0.0, 1.0],
            ],
            indices: vec![0, 2, 1, 0, 1, 3, 0, 3, 2, 1, 2, 3],
            substance: None,
            colliders: Default::default(),
        }
    }

    /// Invariant: every loose part of one proxy primitive is a child collider of the same node
    /// entity, so the parts move as one body. The tank body's collision shape relies on it.
    #[test]
    fn the_parts_of_one_proxy_share_one_parent() {
        let mut primitive = tetra(0.0);
        let far = tetra(5.0);
        primitive.positions.extend(far.positions);
        primitive.indices.extend(far.indices.iter().map(|i| i + 4));

        let mut world = World::new();
        let node = world.spawn_empty().id();
        let mut commands = world.commands();
        spawn_proxy_parts(
            &mut commands,
            node,
            &proxy_hulls("proxy", &primitive),
            crate::substances::contact_friction(0.5),
        );
        world.flush();

        let parents: Vec<Entity> = world
            .query::<(&Collider, &ChildOf)>()
            .iter(&world)
            .map(|(_, child_of)| child_of.parent())
            .collect();
        assert_eq!(parents, vec![node, node]);
    }

    /// THE SPAWN STANCE COVERS THE GROUND CONTACT. Under any spawn turn, the stance a tank spawns
    /// under reaches past every road-contact cylinder of its running gear and down to its rest
    /// belt's ground face, so the spawn rule's footprint samples all the ground the tank stands on
    /// and its lowest point starts clear of it. A stance of the hull's proxies alone, of track
    /// shapes cut short of the rest belt, or of another pose than the spawn's, fails here.
    #[test]
    fn the_spawn_stance_covers_the_running_gears_ground_contact() {
        let kind = crate::kind::fixture();
        let geom = kind.running_gear().geometry();
        // Resolution: f32 rounding of root-frame coordinates a few metres out.
        const ROUNDING_M: f32 = 1e-4;
        // FIXTURE DATA: spawn turns about the vertical.
        for yaw in [0.0_f32, 0.6, 2.5] {
            let stance = kind.body().stance(Quat::from_rotation_y(yaw));
            assert!(
                stance.depth_m >= geom.hull_rest_y - ROUNDING_M,
                "turn {yaw}: the stance hangs {} m, short of the rest belt's {} m",
                stance.depth_m,
                geom.hull_rest_y
            );
            for side in crate::track::side::Side::ALL {
                for station in geom.stations.get(side) {
                    let (centre, tread) = (station.centre, &station.tread);
                    for &(start, end) in &tread.spans {
                        // The cylinder's farthest rim from the vertical axis: its farther face, at
                        // the axle's height, fore or aft of the centre.
                        let lateral = (centre.x + start).abs().max((centre.x + end).abs());
                        let reach = lateral.hypot(centre.z.abs() + tread.radius);
                        assert!(
                            stance.reach_m >= reach - ROUNDING_M,
                            "turn {yaw}: a road wheel at {centre} reaches {reach} m, past the \
                             stance's {} m",
                            stance.reach_m
                        );
                    }
                }
            }
        }
    }
}
