//! What moves on the tank on view: its turret and gun as the player lays them, its hatches, breech and
//! engine at a button, and one shot.
//!
//! Where the turret, the gun and its barrel turn and slide is the sheet's. All else rides on the joints that
//! `<tank>.inside.ron` writes ([`Moving`]), but for the shell in the gun ([`InGun`]).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use bevy::prelude::*;
use bevy::world_serialization::{WorldInstanceReady, WorldInstanceSpawner};
use serde::Deserialize;

use super::inside::{self, Hung, Insides, Stowed};
use super::{Opening, Viewed, look};
use crate::keyed_map::KeyedMap;
use crate::kind::Kind;

/// What a joint follows.
#[derive(Deserialize, Clone)]
enum Driver {
    /// Degrees the turret stands to the left.
    Traverse,
    /// Degrees the gun points up.
    Elevation,
    /// Metres the barrel stands back.
    Recoil,
    /// The breech, from 0 shut to 1 open.
    Breech,
    /// From 0 to 1 pulled.
    Trigger,
    /// Turns of the crank.
    Engine,
    /// The engine's turns a minute.
    Revs,
    /// A hatch by its name, from 0 shut to 1 open.
    Lid(String),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct MovingFile {
    /// Each joint that the inside's drawing has and the tank's own model has not.
    joints: KeyedMap<JointFile>,
    lids: Lids,
    /// What a shot moves, by seconds since.
    shot: Shot,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct JointFile {
    moves: Way,
    /// Nodes of the tank's own model that ride on it, of every year that has them.
    takes: BTreeSet<String>,
    /// The hatch that is only open with what hangs here taken off.
    off: Option<String>,
}

/// How a joint moves in its own frame, and how far for each unit of what it follows.
#[derive(Deserialize, Clone)]
enum Way {
    /// By degrees about an axis.
    Turns(Axis, Vec<(Driver, f32)>),
    /// By metres along one.
    Slides(Axis, Vec<(Driver, f32)>),
    Stays,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(try_from = "(f32, f32, f32)")]
struct Axis(Dir3);

impl TryFrom<(f32, f32, f32)> for Axis {
    type Error = &'static str;

    fn try_from(axis: (f32, f32, f32)) -> Result<Self, Self::Error> {
        (Dir3::new(axis.into()).map(Self)).map_err(|_| "an axis has a direction")
    }
}

/// How far a hatch can open beside the gun. One that nothing holds is not here.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Lids {
    /// Degrees the gun points up, ascending: a row of each table.
    heights: Vec<f32>,
    /// Of each hatch: a number, from 0 shut to 1 open, for each 72nd of the turret's circle to the left.
    free: KeyedMap<Vec<Vec<f32>>>,
}

const TURNS: usize = 72;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Shot {
    /// The barrel's, in shares of the sheet's `max_length`.
    recoil: Curve,
    breech: Curve,
    /// `None` for a gun fired otherwise.
    trigger: Option<Curve>,
}

/// Straight from each point to the next: seconds, ascending, and how far.
#[derive(Deserialize)]
#[serde(try_from = "Vec<(f32, f32)>")]
struct Curve(Vec<(f32, f32)>);

impl TryFrom<Vec<(f32, f32)>> for Curve {
    type Error = &'static str;

    fn try_from(points: Vec<(f32, f32)>) -> Result<Self, Self::Error> {
        let ascends = points.is_sorted_by(|before, after| before.0 < after.0);
        if points.len() < 2 || !ascends {
            return Err("a curve has two points or more, each later than the one before it");
        }
        Ok(Self(points))
    }
}

impl Curve {
    fn at(&self, seconds: f32) -> f32 {
        let next = self.0.partition_point(|point| point.0 < seconds);
        let next = next.clamp(1, self.0.len() - 1);
        let ((from, one), (to, other)) = (self.0[next - 1], self.0[next]);
        one.lerp(other, ((seconds - from) / (to - from)).clamp(0.0, 1.0))
    }

    fn ends(&self) -> f32 {
        self.0[self.0.len() - 1].0
    }

    /// When it first and last stands at its highest.
    fn tops(&self) -> (f32, f32) {
        let top = self.0.iter().map(|point| point.1).fold(f32::MIN, f32::max);
        let mut at = (self.0.iter().filter(|point| point.1 == top)).map(|point| point.0);
        let first = at.next().expect("the highest is one of its points");
        (first, at.next_back().unwrap_or(first))
    }
}

impl Shot {
    /// How much of its way into the gun the next shell still has before it, `since` seconds after the shot: it is
    /// seated as the breech starts to shut, having gone in during the last `share` of the time that stood open.
    /// `None` before it sets out.
    fn shell(&self, since: f32, share: f32) -> Option<f32> {
        let (opens, shuts) = self.breech.tops();
        let left = (shuts - since) / ((shuts - opens) * share);
        (left <= 1.0).then_some(left.max(0.0))
    }
}

impl Lids {
    /// How far `lid` can open with the turret and the gun so, by the strictest of the numbers round there.
    fn free(&self, lid: &str, traverse: f32, elevation: f32) -> f32 {
        let Some(rows) = self.free.0.get(lid) else {
            return 1.0;
        };
        let last = rows.len() - 1;
        let over = self.heights.partition_point(|&height| height < elevation);
        let under = self.heights.partition_point(|&height| height <= elevation);
        let turn = traverse.rem_euclid(360.0) / 360.0 * TURNS as f32;
        let turns = [turn.floor(), turn.ceil()].map(|turn| turn as usize % TURNS);
        (rows[under.saturating_sub(1)..=over.min(last)].iter())
            .flat_map(|row| turns.map(|turn| row[turn]))
            .fold(1.0, f32::min)
    }
}

/// What moves inside a tank, whatever its year.
pub(super) struct Moving {
    joints: BTreeMap<String, Follows>,
    /// By joint, what of the tank's own model rides on it and how that stands there.
    taken: HashMap<String, Vec<(String, Transform)>>,
    hatches: BTreeSet<String>,
    lids: Lids,
    shot: Shot,
}

impl Moving {
    /// Refuses what does not fit the tank's own `model` and the `drawing` of its inside. A node of the
    /// drawing that draws nothing is a joint: the model's own, or one the file tells of.
    pub(super) fn read(
        file: MovingFile,
        model: &gltf::Document,
        drawing: &gltf::Document,
    ) -> Result<Self, String> {
        let (outside, inside) = (inside::places(model), inside::places(drawing));
        let told = |name: &str| file.joints.0.contains_key(name) || outside.contains_key(name);
        let mut bare = (drawing.nodes().filter(|node| node.mesh().is_none()))
            .map(|node| node.name().unwrap_or_default());
        if let Some(node) = bare.find(|name| !told(name)) {
            return Err(format!(
                "the drawing hangs things on {node:?}, which the tank's own model has not, nor `moving.joints`"
            ));
        }
        let (mut joints, mut taken) = (BTreeMap::new(), HashMap::new());
        let (mut hatches, mut ridden) = (BTreeSet::new(), HashSet::new());
        for (node, JointFile { moves, takes, off }) in file.joints.0 {
            let refuse = |why: &str| Err(format!("moving.joints[{node:?}]: {why}"));
            let Some(stands) = inside.get(&*node) else {
                return refuse("the drawing has no such node");
            };
            if outside.contains_key(&*node) {
                return refuse("the tank's own model has it, and the sheet moves it");
            }
            if let Way::Turns(_, by) | Way::Slides(_, by) = &moves {
                hatches.extend(by.iter().filter_map(|(driver, _)| match driver {
                    Driver::Lid(lid) => Some(lid.clone()),
                    _ => None,
                }));
            }
            let mut rides = Vec::new();
            for rider in takes {
                let Some(own) = outside.get(&*rider) else {
                    return refuse(&format!("the tank's own model has no {rider:?} to take"));
                };
                rides.push((
                    rider.clone(),
                    Transform::from_matrix(stands.inverse() * *own),
                ));
                if !ridden.insert(rider) {
                    return refuse("another joint takes a node of this one too");
                }
            }
            joints.insert(node.clone(), Follows { moves, off });
            taken.insert(node, rides);
        }
        let off = joints.values().filter_map(|joint| joint.off.as_ref());
        let held = file.lids.free.0.keys();
        if let Some(lid) = off.chain(held).find(|lid| !hatches.contains(*lid)) {
            return Err(format!("moving: no joint opens a hatch {lid:?}"));
        }
        let heights = &file.lids.heights;
        let is_whole = |rows: &Vec<Vec<_>>| {
            !rows.is_empty()
                && rows.len() == heights.len()
                && rows.iter().all(|row| row.len() == TURNS)
        };
        if !heights.is_sorted() || !file.lids.free.0.values().all(is_whole) {
            return Err(format!(
                "moving.lids: a table has a row of {TURNS} for each height, ascending"
            ));
        }
        Ok(Self {
            joints,
            taken,
            hatches,
            lids: file.lids,
            shot: file.shot,
        })
    }

    /// The joint that the node `name` of the drawing is, standing at `rest`.
    pub(super) fn joint(&self, name: &str, rest: Transform) -> Option<Joint> {
        let follows = self.joints.get(name)?.clone();
        Some(Joint { rest, follows })
    }

    /// What of the tank's own model rides on the joint `name`, and how it stands there.
    pub(super) fn rides(&self, name: &str) -> impl Iterator<Item = &(String, Transform)> {
        self.taken.get(name).into_iter().flatten()
    }
}

/// On a node that moves.
#[derive(Component, Clone)]
pub(super) struct Joint {
    /// How it stands in its parent with everything at rest.
    pub(super) rest: Transform,
    follows: Follows,
}

#[derive(Clone)]
struct Follows {
    moves: Way,
    off: Option<String>,
}

impl Joint {
    /// One of the sheet's.
    fn of(rest: Transform, moves: Way) -> Self {
        let follows = Follows { moves, off: None };
        Self { rest, follows }
    }

    fn at(&self, stance: &Stance) -> Transform {
        let far = |by: &[(Driver, f32)]| -> f32 {
            by.iter()
                .map(|(driver, each)| stance.of(driver) * each)
                .sum()
        };
        let moved = match &self.follows.moves {
            Way::Turns(axis, by) => {
                let turned = Quat::from_axis_angle(*axis.0, far(by).to_radians());
                Transform::from_rotation(turned)
            }
            Way::Slides(axis, by) => Transform::from_translation(axis.0 * far(by)),
            Way::Stays => Transform::IDENTITY,
        };
        self.rest * moved
    }
}

/// On the shell in the gun: how it stands on the muzzle's node once it is seated, from its base along X.
#[derive(Component)]
#[require(Transform)]
pub(super) struct InGun(pub(super) Transform);

impl InGun {
    /// How it stands with the share `left` of its way in before it: straight behind its seat and turned about
    /// that, its base up.
    fn at(&self, left: f32) -> Transform {
        let look = &look::get().moving;
        let tipped = Quat::from_rotation_z(-(look.shell_tipped_degrees.0 * left).to_radians());
        let behind = Transform::from_xyz(-look.shell_from_m.0.0 * left, 0.0, 0.0);
        self.0 * Transform::from_rotation(tipped) * behind
    }
}

/// How everything stands that moves.
#[derive(Default)]
struct Stance {
    traverse: f32,
    elevation: f32,
    recoil: f32,
    breech: f32,
    trigger: f32,
    crank: f32,
    revs: f32,
    lids: HashMap<String, f32>,
    /// How much of its way into the gun the next shell has before it; `None` from a shot until it sets out.
    shell: Option<f32>,
}

impl Stance {
    fn of(&self, driver: &Driver) -> f32 {
        match driver {
            Driver::Traverse => self.traverse,
            Driver::Elevation => self.elevation,
            Driver::Recoil => self.recoil,
            Driver::Breech => self.breech,
            Driver::Trigger => self.trigger,
            Driver::Engine => self.crank,
            Driver::Revs => self.revs,
            Driver::Lid(lid) => self.lid(lid),
        }
    }

    /// At rest none is told of: they are shut.
    fn lid(&self, lid: &str) -> f32 {
        self.lids.get(lid).copied().unwrap_or(0.0)
    }
}

/// What the player has the tank on view do.
#[derive(Resource, Default)]
pub(super) struct Motion {
    /// Degrees to the left.
    pub(super) traverse: f32,
    /// Degrees up. The gun stands higher where the hull holds it up.
    pub(super) elevation: f32,
    pub(super) hatches: bool,
    pub(super) breech: bool,
    pub(super) engine: bool,
    /// Seconds since the shot, while it still moves something.
    shot: Option<f32>,
    /// How far the hatches and the breech have come on their way.
    opened: (f32, f32),
    stance: Stance,
}

impl Motion {
    pub(super) fn fire(&mut self) {
        self.shot = Some(0.0);
    }

    pub(super) fn is_firing(&self) -> bool {
        self.shot.is_some()
    }

    /// `seconds` on. No hatch opens before the inside that shows behind it hangs in the tank.
    fn pass(&mut self, seconds: f32, kind: &Kind, moving: &Moving, is_hung: bool) {
        let look = &look::get().moving;
        let step = |opened: &mut f32, to: bool, pace: f32| {
            let most = pace * seconds;
            *opened += (f32::from(to) - *opened).clamp(-most, most);
        };
        let stance = &mut self.stance;
        stance.traverse = self.traverse;
        let stop = kind.body().geometry().deck_stop.as_ref();
        let lowest = stop.map(|stop| stop.lowest(self.traverse.to_radians()).to_degrees());
        stance.elevation = lowest.map_or(self.elevation, |lowest| lowest.max(self.elevation));
        let engine = &kind.sheet().track.powertrain.transmission.engine;
        stance.revs = if self.engine { engine.idle_rpm.0 } else { 0.0 };
        if self.engine {
            stance.crank += look.engine_turns_per_s.0.0 * seconds;
        }
        let (hatches, breech) = (&mut self.opened.0, &mut self.opened.1);
        step(hatches, self.hatches && is_hung, look.hatches_per_s.0.0);
        step(breech, self.breech, look.breech_per_s.0.0);
        for lid in &moving.hatches {
            // It gives way to the gun at once, and opens again at its pace.
            let free = moving.lids.free(lid, stance.traverse, stance.elevation);
            let most = stance.lid(lid) + look.hatches_per_s.0.0 * seconds;
            (stance.lids).insert(lid.clone(), hatches.min(free).min(most));
        }
        let shot = &moving.shot;
        self.shot = (self.shot.map(|since| since + seconds)).filter(|since| {
            let ends = [&shot.recoil, &shot.breech].map(Curve::ends);
            *since < ends[0].max(ends[1])
        });
        let by_shot = |curve: &Curve| self.shot.map_or(0.0, |since| curve.at(since));
        let recoil = kind.sheet().main_gun().recoil;
        // A gun without one has a barrel that stays.
        stance.recoil = recoil.map_or(0.0, |recoil| by_shot(&shot.recoil) * recoil.max_length);
        stance.breech = breech.max(by_shot(&shot.breech));
        stance.trigger = shot.trigger.as_ref().map_or(0.0, by_shot);
        stance.shell = match self.shot {
            None => Some(0.0),
            Some(since) => shot.shell(since, look.shell_in_share.0.0),
        };
    }
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Motion>()
        .add_observer(bind)
        .add_systems(
            SpawnScene,
            (pass, (stand, load))
                .chain()
                .after(Stowed)
                .in_set(Moved)
                .run_if(any_with_component::<Viewed>),
        );
}

/// Everything stands as this frame draws it.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct Moved;

/// The degrees between which the turret stands, full left and full right.
pub(super) fn traverse(kind: &Kind) -> (f32, f32) {
    let (right, left) = travel(kind, &gunner(kind).yaw).unwrap_or((-180.0, 180.0));
    (left, right)
}

/// The degrees between which the gun points, full down and full up.
pub(super) fn elevation(kind: &Kind) -> (f32, f32) {
    travel(kind, &gunner(kind).pitch).expect("the gunner's gate refuses a gun without stops")
}

fn gunner(kind: &Kind) -> &crate::spec::GunnerSpec {
    (kind.sheet().gunner.as_ref())
        .expect("`Kind::build` admits only a tank with a gunner's yaw and pitch")
}

/// Degrees; `None` for a servo that goes all round.
fn travel(kind: &Kind, servo: &str) -> Option<(f32, f32)> {
    let (min, max) = kind.sheet().servos[servo].travel_limits()?;
    Some((min.to_degrees(), max.to_degrees()))
}

/// Give the turret, the gun, its barrel and its breech block their joints as the tank's own drawing
/// lands.
fn bind(
    ready: On<WorldInstanceReady>,
    scenes: Res<WorldInstanceSpawner>,
    tanks: Query<&Kind, With<Viewed>>,
    nodes: Query<(&Name, &Transform), Without<Mesh3d>>,
    mut commands: Commands,
) {
    let Ok(kind) = tanks.get(ready.entity) else {
        return; // A scene that stands elsewhere.
    };
    let (gunner, gun) = (gunner(kind), kind.sheet().main_gun());
    for entity in scenes.iter_instance_entities(ready.instance_id) {
        let Ok((name, &rest)) = nodes.get(entity) else {
            continue; // A mesh.
        };
        let servo = |driver| {
            let axis = kind.sheet().servos[name.as_str()].role().axis();
            let axis = Axis(Dir3::new(axis).expect("a servo turns about a unit axis"));
            Joint::of(rest, Way::Turns(axis, vec![(driver, 1.0)]))
        };
        let joint = match name.as_str() {
            name if name == gunner.yaw => servo(Driver::Traverse),
            name if name == gunner.pitch => servo(Driver::Elevation),
            name if gun.barrel.as_ref().is_some_and(|barrel| barrel == name) => Joint::of(
                rest,
                Way::Slides(Axis(Dir3::Z), vec![(Driver::Recoil, 1.0)]),
            ),
            name if gun.block().is_some_and(|block| block.node == name) => {
                let opens = gun.block().expect("this arm's").opens.0;
                let (way, far) = Dir3::new_and_length(opens).expect("a block's way open is one");
                Joint::of(rest, Way::Slides(Axis(way), vec![(Driver::Breech, far)]))
            }
            _ => continue,
        };
        commands.entity(entity).insert(joint);
    }
}

fn pass(
    time: Res<Time>,
    tanks: Query<(&Kind, Has<Hung>), With<Viewed>>,
    insides: Res<Insides>,
    mut motion: ResMut<Motion>,
    mut opening: ResMut<Opening>,
) {
    let Some((kind, is_hung)) = tanks.iter().next() else {
        return; // It has just gone.
    };
    let moving = &insides.of(kind).moving;
    motion.pass(time.delta_secs(), kind, moving, is_hung);
    let ajar = motion.hatches || motion.stance.lids.values().any(|&lid| lid > 0.0);
    if opening.ajar != ajar {
        opening.ajar = ajar;
    }
}

fn stand(motion: Res<Motion>, mut joints: Query<(&Joint, &mut Transform, &mut Visibility)>) {
    let stance = &motion.stance;
    for (joint, mut stands, mut visibility) in &mut joints {
        stands.set_if_neq(joint.at(stance));
        if let Some(lid) = &joint.follows.off {
            visibility.set_if_neq(if stance.lid(lid) > 0.0 {
                Visibility::Hidden
            } else {
                Visibility::Inherited
            });
        }
    }
}

fn load(motion: Res<Motion>, mut shells: Query<(&InGun, &mut Transform, &mut Visibility)>) {
    let left = motion.stance.shell;
    for (shell, mut stands, mut visibility) in &mut shells {
        visibility.set_if_neq(if left.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        stands.set_if_neq(shell.at(left.unwrap_or(0.0)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A hatch never opens into the gun: between two numbers of its table the stricter holds, over all the
    /// turret's circle and past the table's ends. Fixture: a hatch free but for one heading, 355 degrees, and
    /// there held at half with the gun level and at 0.8 with it 10 degrees up. Mutants: the nearest number, a
    /// mean of two, a circle that ends at its last number, a height past the table that is free.
    #[test]
    fn a_hatch_opens_no_further_than_the_gun_beside_it_lets_it() {
        let row = |held: f32| {
            let mut row = vec![1.0; TURNS];
            row[TURNS - 1] = held;
            row
        };
        let lids = Lids {
            heights: vec![0.0, 10.0],
            free: KeyedMap(BTreeMap::from([("hatch".into(), vec![row(0.5), row(0.8)])])),
        };
        let free = |traverse, elevation| lids.free("hatch", traverse, elevation);
        for (traverse, elevation, share) in [
            (-5.0, 0.0, 0.5),
            (-1.0, 0.0, 0.5),
            (351.0, 5.0, 0.5),
            (-5.0, 10.0, 0.8),
            (-5.0, 20.0, 0.8),
            (-5.0, -5.0, 0.5),
            (0.0, 0.0, 1.0),
            (90.0, 5.0, 1.0),
        ] {
            assert_eq!(free(traverse, elevation), share, "{traverse}, {elevation}");
        }
        assert_eq!(lids.free("another", -5.0, 0.0), 1.0, "nothing holds it");
    }

    /// The next shell goes in through an open breech: one on its way before it is open or after it starts to shut
    /// goes through the block. Fixture: a breech open from 1 to 3 s. Mutants: seated as the breech is shut, a start
    /// counted from the shot, a shell that stays in the gun as it fires.
    #[test]
    fn the_next_shell_goes_in_while_the_breech_is_open() {
        let curve = |points: &[(f32, f32)]| Curve(points.to_vec());
        let shot = Shot {
            recoil: curve(&[(0.0, 0.0), (1.0, 0.0)]),
            breech: curve(&[(0.5, 0.0), (1.0, 1.0), (3.0, 1.0), (4.0, 0.0)]),
            trigger: None,
        };
        let left = |since| shot.shell(since, 0.5);
        assert_eq!([left(0.0), left(1.0), left(1.9)], [None; 3]);
        assert_eq!(left(2.5), Some(0.5), "half the way in half its time");
        assert_eq!([left(3.0), left(3.5)], [Some(0.0); 2], "seated");
    }

    /// The next shell comes in over the guard behind the breech: one whose base hangs, or that sets out ahead of its
    /// seat, goes through steel. Mutants: either sign turned.
    #[test]
    fn the_next_shell_comes_in_from_behind_and_above() {
        let nose_ahead = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        let shell = InGun(Transform::from_rotation(nose_ahead));
        let base = shell.at(1.0).translation;
        assert!(
            base.z > 0.0 && base.y > 0.0,
            "a muzzle looks along -Z: {base}"
        );
        assert_eq!(shell.at(0.0), shell.0, "seated");
    }

    /// A joint of the drawing that neither the tank's own model has nor the file tells of stops the start: one
    /// renamed in the model alone would leave what hangs on it standing still as the turret turns. Fixtures.
    /// Mutants: a bare node let through, a joint of the file nobody drew.
    #[test]
    fn a_joint_nobody_knows_is_refused() {
        let document = |names: [&str; 2]| {
            let nodes = names
                .map(|name| format!(r#"{{"name":"{name}"}}"#))
                .join(",");
            let scenes = r#"[{"nodes":[0,1]}]"#;
            let json =
                format!(r#"{{"asset":{{"version":"2.0"}},"scenes":{scenes},"nodes":[{nodes}]}}"#);
            gltf::Gltf::from_slice(json.as_bytes()).unwrap().document
        };
        let model = document(["Hull", "Turret"]);
        let drawing = document(["Turret", "Crank"]);
        let read = |joints: &[&str]| {
            let still = |joint: &&str| format!("{joint:?}: (moves: Stays, takes: [], off: None)");
            let joints = joints.iter().map(still).collect::<Vec<_>>().join(", ");
            let shot = "(recoil: [(0.0, 0.0), (1.0, 0.0)], breech: [(0.0, 0.0), (1.0, 0.0)], trigger: None)";
            let file =
                format!("(joints: {{{joints}}}, lids: (heights: [0.0], free: {{}}), shot: {shot})");
            let file = ron::de::from_str(&file).expect("a file of the right shape");
            Moving::read(file, &model, &drawing).err()
        };
        assert_eq!(read(&["Crank"]), None);
        for (joints, faulty) in [
            (&[][..], "Crank"),
            (&["Crank", "Fan"][..], "Fan"),
            (&["Crank", "Turret"][..], "Turret"),
        ] {
            let refused = read(joints).expect(faulty);
            assert!(refused.contains(faulty), "{refused}");
        }
    }
}
