//! What goes on for as long as things break: rubble pushed along and coming down, a crown in the air
//! and on the ground, what lies under the belts. All of it on one construction is one sound at one
//! place, made of loops ([`Bed`](super::law::Bed)) by a [`BedsNode`]; the [`LOUDEST`] are heard.

use std::collections::VecDeque;

use bevy::ecs::entity::EntityHashMap;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy_seedling::prelude::{AudioSample, Connect, SpatialBasicNode, SpatialListener3D};
use firewheel::collector::ArcGc;
use firewheel::diff::{Diff, Patch};
use firewheel::dsp::volume::db_to_amp;
use firewheel::event::ProcEvents;
use firewheel::node::{
    AudioNode, AudioNodeInfo, AudioNodeProcessor, ConstructProcessorContext, EmptyConfig,
    NodeError, ProcBuffers, ProcExtra, ProcInfo, ProcessStatus,
};

use super::super::clips::{Clips, to_gather};
use super::super::graph::{Desk, OPEN_HZ, placed};
use super::super::mix::mix;
use super::super::synth::{Clip, InSteps, Loop, STEP, TOLD_FOLLOWS_S, gives, goes, passes};
use super::TICK_S;
use super::law::{BEDS, Power};
use crate::flow::MatchResourceExt;
use crate::sight::SightMode;

/// Resolution: constructions heard to go on breaking at once, a bound on what they cost.
const LOUDEST: usize = 4;
/// Resolution: steps whose sound is on its way, 2 s of them: from 680 m off, where the loudest is
/// 34 dB under what it is close by (DERIVED).
const ON_THE_WAY: usize = 64;
/// Resolution: a step goes on for this long if none follows it, s, so that a world that stands still
/// falls silent.
const LASTS_S: f32 = 0.15;
/// Resolution: how long a bed that has lost its place has to fade, s, before another takes its node.
const FADES_S: f32 = 1.0;
/// Resolution: how fast the place of the sound follows the middle of what goes on, s.
const MOVES_S: f32 = 0.2;
/// Resolution: under this share of its level a bed is silent, 80 dB down.
const SILENT: f32 = 1e-4;

/// The beds follow what [`super::hear`] took in.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct Follows;

pub(super) fn plugin(app: &mut App) {
    app.init_match_resource::<Sites>().add_systems(
        Update,
        (
            fit.run_if(to_gather::<Fitted>),
            follow.run_if(resource_exists::<Fitted>),
        )
            .chain()
            .in_set(Follows),
    );
}

/// What went on at one construction in a step.
#[derive(Default)]
pub(super) struct GoesOn {
    /// W, and the sum of the places weighted by it.
    powers: Vec<(Power, f32, Vec3)>,
    /// The fastest that anything was dragged.
    mps: f32,
}

impl GoesOn {
    pub(super) fn add(&mut self, power: Power, watts: f32, at: Vec3) {
        if watts <= 0.0 {
            return;
        }
        match self.powers.iter_mut().find(|(has, ..)| *has == power) {
            Some((_, sum, places)) => {
                *sum += watts;
                *places += at * watts;
            }
            None => self.powers.push((power, watts, at * watts)),
        }
    }

    pub(super) fn dragged_at(&mut self, mps: f32) {
        self.mps = self.mps.max(mps);
    }

    /// How much of one power, and where the middle of it is.
    pub(super) fn of(&self, power: Power) -> Option<(f32, Vec3)> {
        let (_, watts, places) = *self.powers.iter().find(|(has, ..)| *has == power)?;
        Some((watts, places / watts))
    }

    fn step(&self) -> Option<Step> {
        let watts: f32 = self.powers.iter().map(|(_, watts, _)| watts).sum();
        let places: Vec3 = self.powers.iter().map(|(.., places)| places).sum();
        (watts > 0.0).then(|| Step {
            watts: (mix().breaking.beds.0.each_ref()).map(|bed| {
                (bed.follows.iter())
                    .filter_map(|&power| self.of(power))
                    .map(|(watts, _)| watts)
                    .sum()
            }),
            mps: self.mps,
            at: places / watts,
        })
    }
}

/// One step of a construction's beds.
#[derive(Clone, Copy)]
struct Step {
    watts: [f32; BEDS],
    mps: f32,
    at: Vec3,
}

/// What goes on at each construction, the last step first; `None` is a step in which nothing did.
#[derive(Resource, Default)]
struct Sites {
    of: EntityHashMap<VecDeque<Option<Step>>>,
    /// When the last step was told, s.
    told_s: f32,
}

/// Where the steps go.
#[derive(SystemParam)]
pub(super) struct Told<'w> {
    sites: ResMut<'w, Sites>,
    time: Res<'w, Time>,
}

impl Told<'_> {
    /// The next step.
    pub(super) fn take(&mut self, mut goes_on: EntityHashMap<GoesOn>) {
        let sites = &mut *self.sites;
        sites.told_s = self.time.elapsed_secs();
        for &fresh in goes_on.keys() {
            sites.of.entry(fresh).or_default();
        }
        sites.of.retain(|site, steps| {
            let step = goes_on.remove(site).and_then(|goes_on| goes_on.step());
            steps.push_front(step);
            steps.truncate(ON_THE_WAY);
            steps.iter().any(Option::is_some)
        });
    }
}

/// The nodes stand.
#[derive(Resource)]
struct Fitted;

/// On a node: where it is heard from, and what it sounds.
#[derive(Component)]
struct Slot {
    place: Entity,
    site: Option<Entity>,
    /// When it last had something to sound, s.
    heard_s: f32,
}

/// Makes the nodes, once the last of the loops has loaded.
fn fit(
    clips: Res<Clips>,
    samples: Res<Assets<AudioSample>>,
    desk: Res<Desk>,
    view: Res<SightMode>,
    mut commands: Commands,
) {
    let law = &mix().breaking;
    let loops = (law.beds.0.iter()).map(|bed| {
        let (tape, take) = bed.tape;
        let clip = &tape.takes(&clips).all()[take - 1];
        Some(samples.get(clip)?.get())
    });
    let Some(loops) = loops.collect::<Option<Vec<Clip>>>() else {
        return; // They still load.
    };
    let loops = ArcGc::new(loops);
    for _ in 0..LOUDEST {
        let place = placed(law.near_m.0.0, law.far_falls.0.0);
        let place = commands.spawn((place, Transform::default())).id();
        commands.entity(place).connect(desk.breaking);
        let node = BedsNode {
            loops: loops.clone(),
            watts: [0.0; BEDS],
            mps: 0.0,
            inside: *view == SightMode::Gunner,
        };
        let slot = Slot {
            place,
            site: None,
            heard_s: 0.0,
        };
        (commands.spawn((node, slot))).connect_with(place, &[(0, 0), (0, 1)]);
    }
    commands.insert_resource(Fitted);
}

/// Gives each node the step whose sound now arrives.
fn follow(
    time: Res<Time>,
    view: Res<SightMode>,
    sites: Res<Sites>,
    ears: Query<&GlobalTransform, With<SpatialListener3D>>,
    mut slots: Query<(&mut BedsNode, &mut Slot)>,
    mut places: Query<(&mut Transform, &mut SpatialBasicNode)>,
) {
    let (law, now_s) = (mix(), time.elapsed_secs());
    let ears = (ears.single()).expect("the player's camera wears the one pair of ears");
    let off_m = |at: Vec3| {
        let off_m = at.distance(ears.translation());
        off_m.max(law.breaking.near_m.0.0)
    };
    let mut arrives: Vec<(f32, Entity, Step)> = (sites.of.iter())
        .filter(|_| now_s - sites.told_s < LASTS_S)
        .filter_map(|(&site, steps)| {
            let nearest = steps.iter().flatten().next()?;
            let way_s = off_m(nearest.at) / law.gun.sound_speed_mps.0.0;
            let step = (*steps.get((way_s / TICK_S) as usize)?)?;
            let watts: f32 = step.watts.iter().sum();
            Some((watts / off_m(step.at).powi(2), site, step))
        })
        .collect();
    arrives.sort_unstable_by(|(one, ..), (other, ..)| other.total_cmp(one));
    arrives.truncate(LOUDEST);
    let has_one: Vec<Entity> = slots.iter().filter_map(|(_, slot)| slot.site).collect();
    let mut fresh = (arrives.iter())
        .map(|&(_, site, _)| site)
        .filter(|site| !has_one.contains(site));
    for (mut node, mut slot) in &mut slots {
        node.inside = *view == SightMode::Gunner;
        let starts = slot.site.is_none();
        if starts {
            slot.site = fresh.next();
        }
        let step = (arrives.iter()).find(|(_, site, _)| Some(*site) == slot.site);
        let Some((.., step)) = step else {
            node.watts = [0.0; BEDS];
            if now_s - slot.heard_s > FADES_S {
                slot.site = None;
            }
            continue;
        };
        (node.watts, node.mps, slot.heard_s) = (step.watts, step.mps, now_s);
        let (mut at, mut place) = (places.get_mut(slot.place)).expect("`fit` made both");
        let moves = if starts {
            1.0
        } else {
            1.0 - (-time.delta_secs() / MOVES_S).exp()
        };
        at.translation = at.translation.lerp(step.at, moves);
        place.muffle_cutoff_hz = (law.air_dulls_hz_m.0.0 / off_m(at.translation)).min(OPEN_HZ);
    }
}

#[derive(Component, Diff, Patch, Clone)]
pub(in crate::sfx) struct BedsNode {
    /// In the order of the mix's.
    #[diff(skip)]
    loops: ArcGc<Vec<Clip>>,
    watts: [f32; BEDS],
    mps: f32,
    inside: bool,
}

impl AudioNode for BedsNode {
    type Configuration = EmptyConfig;

    fn info(&self, _config: &Self::Configuration) -> Result<AudioNodeInfo, NodeError> {
        Ok(gives::<1>("breaking"))
    }

    fn construct_processor(
        &self,
        _config: &Self::Configuration,
        _cx: ConstructProcessorContext,
    ) -> Result<impl AudioNodeProcessor, NodeError> {
        Ok(Playing::new(self.clone()))
    }
}

/// One bed, as it plays.
#[derive(Default)]
struct Plays {
    watts: f32,
    tape: Loop,
    /// Two poles of a filter.
    low: [f32; 2],
}

struct Playing {
    node: BedsNode,
    mps: f32,
    beds: [Plays; BEDS],
}

impl Playing {
    fn new(node: BedsNode) -> Self {
        Self {
            mps: node.mps,
            beds: std::array::from_fn(|_| Plays::default()),
            node,
        }
    }
}

impl InSteps<1> for Playing {
    fn rests(&self) -> bool {
        self.node.watts == [0.0; BEDS] && self.beds.iter().all(|bed| bed.watts == 0.0)
    }

    fn step(&mut self, frames: usize) -> [[f32; STEP]; 1] {
        self.mps += (self.node.mps - self.mps) * goes(frames, TOLD_FOLLOWS_S);
        let view = if self.node.inside {
            SightMode::Gunner
        } else {
            SightMode::ThirdPerson
        };
        let (all_db, all_hz) = mix().seats.of(view).breaking;
        let mut out = [0.0; STEP];
        let laws = mix().breaking.beds.0.iter().zip(&**self.node.loops);
        for (((law, tape), bed), &told) in laws.zip(&mut self.beds).zip(&self.node.watts) {
            if told == 0.0 && bed.watts == 0.0 {
                continue;
            }
            let (up_s, down_s) = law.follows_s;
            let follows_s = if told > bed.watts { up_s } else { down_s };
            bed.watts += (told - bed.watts) * goes(frames, follows_s.0);
            if told == 0.0 && law.loud(bed.watts) < SILENT {
                bed.watts = 0.0;
            }
            let (db, hz) = law.seats.of(view);
            let level = law.loud(bed.watts) * db_to_amp(db + all_db.0);
            let mut alone = [0.0; STEP];
            (bed.tape).add(tape, law.paced(self.mps), level, &mut alone[..frames]);
            let hz = hz.min(all_hz.0);
            let through = if hz < OPEN_HZ { passes(hz) } else { 1.0 };
            for (out, sample) in out.iter_mut().zip(&alone[..frames]) {
                bed.low[0] += through * (sample - bed.low[0]);
                bed.low[1] += through * (bed.low[0] - bed.low[1]);
                *out += bed.low[1];
            }
        }
        [out]
    }
}

impl AudioNodeProcessor for Playing {
    fn events(&mut self, _info: &ProcInfo, events: &mut ProcEvents, _extra: &mut ProcExtra) {
        for patch in events.drain_patches::<BedsNode>() {
            self.node.apply(patch);
        }
    }

    fn process(
        &mut self,
        info: &ProcInfo,
        buffers: ProcBuffers,
        _extra: &mut ProcExtra,
    ) -> ProcessStatus {
        self.block(info, buffers)
    }
}

#[cfg(test)]
mod tests {
    use bevy::ecs::system::RunSystemOnce;

    use super::super::super::studio::{Studio, peak, peaks};
    use super::super::law::Stuff;
    use super::*;

    /// Every bed of the mix has its take in the register. One that has none stops a person's game while
    /// it loads, and no run that nobody sits at.
    #[test]
    fn every_bed_has_its_recording() {
        let clips = Clips::of(|_| Handle::default());
        for bed in &mix().breaking.beds.0 {
            let (tape, take) = bed.tape;
            let takes = tape.takes(&clips).all().len();
            assert!((1..=takes).contains(&take), "{tape:?}: {take} of {takes}");
        }
    }

    /// WHAT GOES ON IS HEARD FROM ITS PLACE, ONCE ITS SOUND HAS COME THE WAY, AND NO LONGER THAN THE WORLD
    /// MOVES. Mutants: a sound at once from 170 m off, one from the world's origin, a wall that grinds
    /// on for as long as the link is lost.
    #[test]
    fn what_goes_on_is_heard_from_its_place() {
        let mut studio = Studio::sounding(100);
        studio.app.world_mut().run_system_once(fit).unwrap();
        let mut grinds = |seconds: f32| {
            let mut heard = Vec::new();
            for _ in 0..(seconds / TICK_S) as usize {
                let tells = |mut told: Told| {
                    let mut goes_on = GoesOn::default();
                    let power = Power::Dragged(Stuff::Masonry);
                    goes_on.add(power, 1e6, Vec3::X * 170.0);
                    told.take(EntityHashMap::from_iter([(Entity::PLACEHOLDER, goes_on)]));
                };
                studio.app.world_mut().run_system_once(tells).unwrap();
                heard.extend(studio.roll(TICK_S));
            }
            heard
        };
        // Its way takes half a second.
        assert_eq!(peak(&grinds(0.4)), 0.0);
        grinds(0.4);
        let [left, right] = peaks(&grinds(0.2));
        assert!(right > 1.2 * left && left > 1e-4, "{left}, {right}");
        // The slower of its two loops has faded for good after 3.5 s (DERIVED).
        studio.roll(LASTS_S + 4.0);
        assert_eq!(peak(&studio.roll(0.2)), 0.0);
    }
}
