//! The node that makes a turning turret's sound out of loops: what drives it, the teeth of its gearing
//! and the ring under it.

use bevy::prelude::Component;
use firewheel::collector::ArcGc;
use firewheel::diff::{Diff, Patch};
use firewheel::event::ProcEvents;
use firewheel::node::{
    AudioNode, AudioNodeInfo, AudioNodeProcessor, ConstructProcessorContext, EmptyConfig,
    NodeError, ProcBuffers, ProcExtra, ProcInfo, ProcessStatus,
};

use super::super::mix::{TurretMix, mix};
use super::super::synth::{Clip, InSteps, Loop, STEP, TOLD_FOLLOWS_S, gives, goes};
use crate::tank::Motor;

/// What the node gives, by port: the drive and the teeth, the same in either ear, and the ring.
const PORTS: usize = 3;
/// Resolution: degrees/s. What it follows it never quite reaches: under this the turret stands.
const STILL_DEG_S: f32 = 0.001;

/// The recordings, each a loop.
pub(in crate::sfx) struct Recorded {
    pub electric: Clip,
    pub oil: Clip,
    pub pump: Clip,
    pub teeth: Clip,
    pub ring: Clip,
}

/// What one turret's sound is made of.
pub(in crate::sfx) struct Make {
    pub recorded: ArcGc<Recorded>,
    /// None on a turret turned by hand.
    pub motor: Option<Motor>,
    pub idle_rpm: f32,
    pub governed_rpm: f32,
}

#[derive(Component, Diff, Patch, Clone)]
pub(in crate::sfx) struct TurretNode {
    #[diff(skip)]
    pub make: ArcGc<Make>,
    /// How fast it turns, degrees/s, either way.
    pub deg_s: f32,
    /// The crank's.
    pub rpm: f32,
}

impl AudioNode for TurretNode {
    type Configuration = EmptyConfig;

    fn info(&self, _config: &Self::Configuration) -> Result<AudioNodeInfo, NodeError> {
        Ok(gives::<PORTS>("turret"))
    }

    fn construct_processor(
        &self,
        _config: &Self::Configuration,
        _cx: ConstructProcessorContext,
    ) -> Result<impl AudioNodeProcessor, NodeError> {
        Ok(Turret::new(self.clone(), &mix().turret))
    }
}

struct Turret {
    node: TurretNode,
    mix: &'static TurretMix,
    deg_s: f32,
    rpm: f32,
    drive: Loop,
    pump: Loop,
    teeth: Loop,
    ring: Loop,
}

impl Turret {
    fn new(node: TurretNode, mix: &'static TurretMix) -> Self {
        Self {
            deg_s: node.deg_s,
            rpm: node.rpm,
            drive: Loop::default(),
            pump: Loop::default(),
            teeth: Loop::default(),
            ring: Loop::default(),
            node,
            mix,
        }
    }
}

impl InSteps<PORTS> for Turret {
    fn rests(&self) -> bool {
        self.node.deg_s < STILL_DEG_S && self.deg_s == 0.0
    }

    fn step(&mut self, frames: usize) -> [[f32; STEP]; PORTS] {
        let follows = goes(frames, TOLD_FOLLOWS_S);
        self.deg_s += (self.node.deg_s - self.deg_s) * follows;
        self.rpm += (self.node.rpm - self.rpm) * follows;
        if self.node.deg_s < STILL_DEG_S && self.deg_s < STILL_DEG_S {
            self.deg_s = 0.0;
        }
        let (law, make, deg_s) = (self.mix, &*self.node.make, self.deg_s);
        let recorded = &*make.recorded;

        let mut ports = [[0.0; STEP]; PORTS];
        let [left, right, ring] = &mut ports;
        let out = &mut left[..frames];
        match make.motor {
            Some(Motor::Electric) => {
                let (speed, level) = law.electric.0.at(deg_s);
                self.drive.add(&recorded.electric, speed, level, out);
            }
            Some(Motor::OnTheCrank) => {
                // No oil flows from a crank that stands.
                let flows = (self.rpm / make.idle_rpm).min(1.0);
                let (speed, level) = law.oil.0.at(deg_s);
                self.drive.add(&recorded.oil, speed, level * flows, out);
                let pump = &law.pump.0;
                let speed = pump.pace(self.rpm / make.governed_rpm);
                let level = pump.loud(deg_s) * flows;
                self.pump.add(&recorded.pump, speed, level, out);
            }
            None => {}
        }
        let (speed, level) = law.teeth.0.at(deg_s);
        self.teeth.add(&recorded.teeth, speed, level, out);
        *right = *left;
        let (speed, level) = law.ring.0.at(deg_s);
        (self.ring).add(&recorded.ring, speed, level, &mut ring[..frames]);
        ports
    }
}

impl AudioNodeProcessor for Turret {
    fn events(&mut self, _info: &ProcInfo, events: &mut ProcEvents, _extra: &mut ProcExtra) {
        for patch in events.drain_patches::<TurretNode>() {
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
pub(super) mod fixture {
    use super::*;
    use crate::sfx::synth::clip;

    pub(in super::super) fn tone() -> Clip {
        let wave = |n: u16| (f32::from(n) / 100.0 * std::f32::consts::TAU).sin();
        clip((0..100).map(wave).collect())
    }

    /// Recordings of silence, but for what `heard` puts in their place.
    pub(in super::super) fn recorded(heard: impl FnOnce(&mut Recorded)) -> ArcGc<Recorded> {
        let silence = || clip(vec![0.0]);
        let mut recorded = Recorded {
            electric: silence(),
            oil: silence(),
            pump: silence(),
            teeth: silence(),
            ring: silence(),
        };
        heard(&mut recorded);
        ArcGc::new(recorded)
    }
}

#[cfg(test)]
mod tests {
    use super::fixture::recorded;
    use super::*;
    use crate::sfx::synth::clip;

    const IDLE_RPM: f32 = 600.0;

    type Of = fn(&mut Recorded) -> &mut Clip;
    /// Every loop, and the motor it sounds under.
    const LOOPS: [(Of, Motor); 5] = [
        (|all| &mut all.electric, Motor::Electric),
        (|all| &mut all.oil, Motor::OnTheCrank),
        (|all| &mut all.pump, Motor::OnTheCrank),
        (|all| &mut all.teeth, Motor::Electric),
        (|all| &mut all.ring, Motor::Electric),
    ];

    /// A step of a turret that has turned at `deg_s` for a while, silent but for `sound` in the place
    /// `of` one recording.
    fn heard(
        motor: Option<Motor>,
        (of, sound): (Of, Vec<f32>),
        (deg_s, rpm): (f32, f32),
    ) -> [[f32; STEP]; PORTS] {
        let make = Make {
            recorded: recorded(|recorded| *of(recorded) = clip(sound)),
            motor,
            idle_rpm: IDLE_RPM,
            governed_rpm: 3.0 * IDLE_RPM,
        };
        let node = TurretNode {
            make: ArcGc::new(make),
            deg_s,
            rpm,
        };
        let mut turret = Turret::new(node, &mix().turret);
        turret.step(STEP);
        turret.step(STEP)
    }

    /// How loud each port is.
    fn loud(motor: Option<Motor>, of: Of, turns: (f32, f32)) -> [f32; PORTS] {
        heard(motor, (of, vec![1.0; 100]), turns).map(|port| port[0])
    }

    /// How loud a loop is under its own motor, and how many of its samples it plays in one.
    fn plays((of, motor): (Of, Motor), turns: (f32, f32)) -> (f32, f32) {
        let level = loud(Some(motor), of, turns).into_iter().fold(0.0, f32::max);
        let rises = (0..1000_u16).map(f32::from).collect();
        let rise = (heard(Some(motor), (of, rises), turns).iter())
            .map(|port| port[1] - port[0])
            .fold(0.0, f32::max);
        (level, rise / level)
    }

    /// A turret sounds by what turns it: no motor on one that only a hand turns, and none that lives
    /// on oil while the engine stands. The teeth and the ring sound under each. Mutants: the motors
    /// swapped, an oil drive that needs no engine, a ring heard with the drive.
    #[test]
    fn a_turret_sounds_by_what_turns_it() {
        let [electric, oil, pump, (teeth, _), (ring, _)] = LOOPS;
        for motor in [None, Some(Motor::Electric), Some(Motor::OnTheCrank)] {
            for rpm in [0.0, IDLE_RPM] {
                for (of, its) in [electric, oil, pump] {
                    let [left, right, under] = loud(motor, of, (10.0, rpm));
                    let runs = its == Motor::Electric || rpm > 0.0;
                    assert_eq!(left > 0.0, motor == Some(its) && runs, "{motor:?}, {rpm}");
                    assert_eq!((left, under), (right, 0.0));
                }
                let [left, right, under] = loud(motor, teeth, (10.0, rpm));
                assert!(left > 0.0 && left == right && under == 0.0);
                let [left, right, under] = loud(motor, ring, (10.0, rpm));
                assert!(left == 0.0 && right == 0.0 && under > 0.0);
            }
        }
    }

    /// The faster it turns the louder all of it is, from nothing, and the higher all of it but the
    /// pump. Mutants: a level of its own at rest, one pitch at any speed.
    #[test]
    fn a_faster_turret_is_louder_and_higher() {
        for (nth, of) in LOOPS.into_iter().enumerate() {
            let still = loud(Some(of.1), of.0, (0.0, IDLE_RPM));
            assert_eq!(still, [0.0; PORTS]);
            let [slow, fast] = [1.0, 10.0].map(|deg_s| plays(of, (deg_s, IDLE_RPM)));
            assert!(0.0 < slow.0 && slow.0 < fast.0, "{nth}: {slow:?}, {fast:?}");
            let higher = fast.1 - slow.1 > 1e-3;
            assert_eq!(higher, nth != 2, "{nth}: {slow:?}, {fast:?}");
        }
    }

    /// The pump goes round with the crank, and gives what the turret takes, whatever the revs. Mutants:
    /// a pump that keeps its pitch, an oil drive that grows louder with the throttle.
    #[test]
    fn the_pump_turns_with_the_crank() {
        let [_, oil, pump, ..] = LOOPS;
        for (of, by_the_crank) in [(oil, false), (pump, true)] {
            let [idles, revs] = [1.0, 3.0].map(|turns| plays(of, (10.0, turns * IDLE_RPM)));
            assert!((idles.0 - revs.0).abs() < 1e-3, "{idles:?}, {revs:?}");
            assert_eq!(revs.1 - idles.1 > 1e-3, by_the_crank, "{idles:?}, {revs:?}");
        }
    }
}
