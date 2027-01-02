//! The game's damage model: public, timed paths, sampled without scene queries.
//! The authority exports its immutable stretches; replicas use their clock at the shared cursor.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use super::mechanism::{Mechanism, SolidShot, SolidShotState};
use super::{Impact, ImpactOutcome, ImpactSurface, Projectile, ShellPath, Shot};
use crate::ShotId;
use crate::hull_marks::PackedDirection;

/// The game's damage model: a constant-resistance stretch and its resolved clock (metres, m/s, s).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Span {
    pub(crate) from: Vec3,
    pub(crate) axis: Dir3,
    pub(crate) length: f64,
    pub(crate) before: f64,
    pub(crate) after: f64,
    pub(crate) seconds: f64,
}

impl Span {
    pub(crate) fn speed_at(&self, round: &SolidShot, fraction: f64) -> f64 {
        round.speed_between(self.before, self.after, fraction)
    }

    pub(crate) fn seconds_at(&self, round: &SolidShot, fraction: f64) -> f64 {
        if fraction <= 0.0 {
            return 0.0;
        }
        if fraction >= 1.0 {
            return self.seconds;
        }
        round.flight_time(
            SolidShotState { speed: self.before },
            SolidShotState {
                speed: self.speed_at(round, fraction),
            },
            self.length * fraction,
        )
    }

    pub(crate) fn at(&self, round: &SolidShot, seconds: f64) -> (Vec3, f32) {
        let fraction = if seconds >= self.seconds {
            1.0
        } else if seconds <= 0.0 {
            0.0
        } else {
            // DERIVED: bisection's interval is narrower than length / 2^48.
            let (mut lo, mut hi) = (0.0, 1.0);
            for _ in 0..48 {
                let mid = (lo + hi) * 0.5;
                if self.seconds_at(round, mid) < seconds {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            (lo + hi) * 0.5
        };
        (
            self.from + self.axis * (self.length * fraction) as f32,
            self.speed_at(round, fraction) as f32,
        )
    }
}

/// The game's damage model: the public effect at a path's end, never an armour test on a replica.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum PathImpact {
    Bounce {
        at: Vec3,
        normal: Vec3,
        direction: Vec3,
        ordinal: u32,
        feedback: crate::substances::SurfaceFeedback,
    },
    Through {
        at: Vec3,
        normal: Vec3,
        /// Outward from the face it left by, a hair behind [`FlightOutcome::resume`]: which way what it
        /// threw there flies, for the view that draws it (#638).
        exit_normal: PackedDirection,
        ordinal: u32,
        feedback: crate::substances::SurfaceFeedback,
    },
    Stopped {
        at: Vec3,
        normal: Vec3,
        ordinal: u32,
        feedback: crate::substances::SurfaceFeedback,
    },
    Ground {
        at: Vec3,
        normal: Vec3,
    },
    /// The round bursts here (`resume`) on a face it has not entered; [`FlightOutcome::burst`] says
    /// behind what.
    Burst(super::BurstFace),
}

/// The game's damage model: whether a round bursts where a stretch of its path ends, and behind
/// what: a closed hull lets light and smoke out only where it is open, which the burst's picture is to
/// show (#638).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PathBurst {
    None,
    Open,
    /// In a tank's box, behind main armour of that tank the round went through.
    InTank,
}

impl PathImpact {
    /// The face of hard matter that a round which bursts here bursts on or lies in.
    fn burst_face(&self) -> Option<super::BurstFace> {
        match *self {
            Self::Burst(face) => Some(face),
            Self::Stopped {
                normal, feedback, ..
            } => Some(super::BurstFace { normal, feedback }),
            Self::Bounce { .. } | Self::Through { .. } | Self::Ground { .. } => None,
        }
    }
}

/// The game's damage model: one immutable authority path, starting within a simulation tick.
#[derive(Event, Clone, Debug, Serialize, Deserialize)]
pub struct FlightOutcome {
    pub(crate) shot: ShotId,
    pub(crate) body: super::RoundBody,
    pub(crate) drag_k: f32,
    pub(crate) sequence: u32,
    pub(crate) tick: u32,
    pub(crate) fraction: f64,
    pub(crate) spans: Vec<Span>,
    pub(crate) carrier: Vec3,
    pub(crate) resume: Vec3,
    /// What the round flies on with; at the ground, which stops it, what it arrives with.
    pub(crate) velocity: Vec3,
    pub(crate) stopped: bool,
    pub(crate) impact: Option<PathImpact>,
    /// The round's burst where this stretch ends (`resume`). The stretch carries it, so a copy that
    /// retires at a stop has heard of the burst there.
    pub(crate) burst: PathBurst,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OutcomeError {
    Clock,
    Geometry,
    Speed,
    Capacity,
}

/// The game's damage model: network data checked once before any replica can sample it.
#[derive(Clone)]
pub(crate) struct ValidatedPath(FlightOutcome);

impl TryFrom<FlightOutcome> for ValidatedPath {
    type Error = OutcomeError;
    fn try_from(path: FlightOutcome) -> Result<Self, Self::Error> {
        path.validate()?;
        Ok(Self(path))
    }
}

impl std::ops::Deref for ValidatedPath {
    type Target = FlightOutcome;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl FlightOutcome {
    pub(crate) fn validate(&self) -> Result<(), OutcomeError> {
        if !self.fraction.is_finite()
            || !(0.0..1.0).contains(&self.fraction)
            || super::elapsed_ticks(self.tick, self.shot.fire_tick).is_none()
        {
            return Err(OutcomeError::Clock);
        }
        if self.spans.len() > super::resolve::MAX_STEP_CROSSINGS {
            return Err(OutcomeError::Capacity);
        }
        if !self.carrier.is_finite() || !self.resume.is_finite() || !self.velocity.is_finite() {
            return Err(OutcomeError::Geometry);
        }
        if !self.body.mass.is_finite()
            || self.body.mass <= 0.0
            || !self.body.caliber.is_finite()
            || self.body.caliber <= 0.0
            || !self.body.nose_factor.is_finite()
            || self.body.nose_factor <= 0.0
            || !self.drag_k.is_finite()
            || self.drag_k < 0.0
        {
            return Err(OutcomeError::Speed);
        }
        let mut duration = 0.0;
        for span in &self.spans {
            if !span.from.is_finite()
                || !span.axis.is_finite()
                || (span.axis.length_squared() - 1.0).abs() > 1.0e-3
                || !span.length.is_finite()
                || span.length <= 0.0
                || span.length > f64::from(f32::MAX)
            {
                return Err(OutcomeError::Geometry);
            }
            if !span.before.is_finite()
                || !span.after.is_finite()
                || span.before <= 0.0
                || span.after < 0.0
                || span.after > span.before
                || span.before > f64::from(f32::MAX)
            {
                return Err(OutcomeError::Speed);
            }
            if !span.seconds.is_finite() || span.seconds <= 0.0 {
                return Err(OutcomeError::Clock);
            }
            duration += span.seconds;
        }
        if !duration.is_finite() {
            return Err(OutcomeError::Clock);
        }
        if let Some(impact) = &self.impact {
            let (at, normal) = match impact {
                PathImpact::Bounce {
                    at,
                    normal,
                    direction,
                    ..
                } => {
                    if Dir3::new(*direction).is_err() {
                        return Err(OutcomeError::Geometry);
                    }
                    (at, normal)
                }
                PathImpact::Through { at, normal, .. }
                | PathImpact::Stopped { at, normal, .. }
                | PathImpact::Ground { at, normal } => (at, normal),
                PathImpact::Burst(face) => (&self.resume, &face.normal),
            };
            if !at.is_finite() || Dir3::new(*normal).is_err() {
                return Err(OutcomeError::Geometry);
            }
            if matches!(impact, PathImpact::Ground { .. }) && Dir3::new(self.velocity).is_err() {
                return Err(OutcomeError::Speed); // Only a round that moves meets the ground.
            }
            if matches!(impact, PathImpact::Burst(_)) && self.burst == PathBurst::None {
                return Err(OutcomeError::Geometry); // A face to burst on, and no burst.
            }
        }
        Ok(())
    }

    pub(crate) fn seconds(&self) -> f64 {
        self.spans.iter().map(|span| span.seconds).sum()
    }

    fn at(&self, round: &SolidShot, seconds: f64) -> (Vec3, Vec3) {
        let mut left = seconds;
        for span in &self.spans {
            if left < span.seconds {
                let (at, speed) = span.at(round, left);
                return (
                    at + self.carrier * seconds as f32,
                    span.axis * speed + self.carrier,
                );
            }
            left -= span.seconds;
        }
        (self.resume, self.velocity)
    }

    /// `burst` is the round's own, where this stretch ends in it.
    fn impact(
        &self,
        style: crate::rounds::ImpactStyle,
        burst: Option<super::burst::Burst>,
        commands: &mut Commands,
    ) {
        let Some(impact) = &self.impact else { return }; // A clear span changes no surface effect.
        let (position, normal, surface, outcome, ordinal) = match *impact {
            PathImpact::Bounce {
                at,
                normal,
                direction,
                ordinal,
                feedback,
            } => (
                at,
                normal,
                ImpactSurface::Material(feedback),
                ImpactOutcome::Ricochet { direction },
                Some(ordinal),
            ),
            PathImpact::Through {
                at,
                normal,
                ordinal,
                feedback,
                ..
            } => (
                at,
                normal,
                ImpactSurface::Material(feedback),
                ImpactOutcome::Through,
                Some(ordinal),
            ),
            PathImpact::Stopped {
                at,
                normal,
                ordinal,
                feedback,
            } => (
                at,
                normal,
                ImpactSurface::Material(feedback),
                ImpactOutcome::Stopped,
                Some(ordinal),
            ),
            PathImpact::Ground { at, normal } => (
                at,
                normal,
                ImpactSurface::Terrain {
                    arriving: self.velocity,
                    blast_j: burst.map_or(0.0, |burst| burst.blast),
                },
                ImpactOutcome::Struck,
                None,
            ),
            PathImpact::Burst(_) => return, // All there is to see is the burst.
        };
        commands.trigger(Impact {
            position,
            normal,
            style,
            surface,
            outcome,
        });
        if let Some(ordinal) = ordinal {
            commands.trigger(super::AuthorityOutcomeDrawn {
                shot: self.shot,
                ordinal,
            });
        }
    }
}

/// Replica sampling precedes transform propagation and every trail consumer.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct PathPresent;

/// The shared presentation cursor, published by the network adapter once per render frame.
#[derive(Resource, Default)]
pub(crate) struct PathClock {
    pub(crate) tick: u32,
    pub(crate) fraction: f64,
}

/// Replica state is constructed from fire data at birth; no loaded asset supplies flight state.
pub(crate) struct Replica {
    fire_tick: u32,
    /// The part of its step gone when the round left: its flight, which the authority counts from
    /// the step's start, is drawn from then on, contacts and all.
    into: f64,
    origin: Vec3,
    velocity: Vec3,
    outcomes: Vec<ValidatedPath>,
    /// How many outcomes are drawn. The channel keeps no order and the authority numbers a shot's
    /// outcomes from 0 without a gap, so each waits here for those before it.
    drawn: u32,
    cache: Option<FreeCache>,
    current: Option<u32>,
    last_age: Option<f64>,
    played: std::collections::BTreeSet<u32>,
}

struct FreeCache {
    source: Option<u32>,
    at: f64,
    axis: super::resolve::AxisStart,
    velocity: Vec3,
    stepped: bool,
}

impl Replica {
    pub(crate) fn born(
        fire_tick: u32,
        into: crate::sim_tick::StepPart,
        origin: Vec3,
        velocity: Vec3,
    ) -> Self {
        Self {
            fire_tick,
            into: into.fraction(),
            origin,
            velocity,
            outcomes: Vec::new(),
            drawn: 0,
            cache: None,
            current: None,
            last_age: None,
            played: default(),
        }
    }

    fn start(&self, outcome: &FlightOutcome) -> f64 {
        f64::from(outcome.tick.wrapping_sub(self.fire_tick)) + outcome.fraction
    }

    pub(crate) fn sample(
        &mut self,
        age: f64,
        dt: f32,
        drag: f32,
    ) -> Result<(Vec3, Vec3, bool), OutcomeError> {
        let latest = self
            .outcomes
            .iter()
            .filter(|outcome| self.start(outcome) <= age)
            .max_by_key(|outcome| outcome.sequence);
        let (source, start, origin, velocity, stepped, drag) = match latest {
            Some(outcome) => {
                let start = self.start(outcome);
                let duration = outcome.seconds();
                let round = super::bound(outcome.body);
                let elapsed = (age - start) * f64::from(dt);
                if elapsed < duration {
                    let (at, velocity) = outcome.at(&round, elapsed);
                    return Ok((at, velocity, false));
                }
                if outcome.stopped {
                    return Ok((outcome.resume, Vec3::ZERO, true));
                }
                (
                    Some(outcome.sequence),
                    start + duration / f64::from(dt),
                    outcome.resume,
                    outcome.velocity,
                    (start + duration / f64::from(dt)).fract() != 0.0,
                    outcome.drag_k,
                )
            }
            None => (None, 0.0, self.origin, self.velocity, false, drag),
        };
        let cache = self.cache.get_or_insert(FreeCache {
            source,
            at: start,
            axis: super::resolve::AxisStart {
                anchor: origin,
                origin: Vec3::ZERO,
            },
            velocity,
            stepped,
        });
        if cache.source != source || cache.at > age {
            *cache = FreeCache {
                source,
                at: start,
                axis: super::resolve::AxisStart {
                    anchor: origin,
                    origin: Vec3::ZERO,
                },
                velocity,
                stepped,
            };
        }
        if age.floor() - cache.at.floor() > f64::from(super::MAX_COSMETIC_CATCH_UP_TICKS) {
            return Err(OutcomeError::Capacity);
        }
        // Cache only tick boundaries. Render-frame partitioning never changes a fixed flight step.
        while cache.at.floor() + 1.0 <= age {
            if !cache.stepped {
                cache.velocity = super::freeflight_step(cache.velocity, drag, dt);
            }
            let next = cache.at.floor() + 1.0;
            cache.axis = cache.axis.rebased();
            cache.axis.origin += cache.velocity * ((next - cache.at) as f32 * dt);
            cache.at = next;
            cache.stepped = false;
        }
        let velocity = if cache.stepped {
            cache.velocity
        } else {
            super::freeflight_step(cache.velocity, drag, dt)
        };
        let axis = cache.axis.rebased();
        Ok((
            axis.anchor + (axis.origin + velocity * ((age - cache.at) as f32 * dt)),
            velocity,
            false,
        ))
    }
}

/// The game's damage model: replicas sample fire and server outcomes at the hulls' cursor.
/// A late outcome is applied on this pass, with no collision query or waiting state.
///
/// The authority lets a flight go untold once nothing solid lies ahead of it, so a copy flies on over
/// what is only drawn beyond the edge and ends here by itself, once everything solid is above it.
/// An outcome later than that draws nothing: a round that landed is this deep only when word of it
/// is late by the whole fall from the ground to the floor.
pub(crate) fn present(
    mut shells: Query<(
        Entity,
        &mut Projectile,
        &mut Transform,
        &mut ShellPath,
        &mut super::PenetrationMarks,
        Option<&Shot>,
    )>,
    clock: Res<PathClock>,
    fixed: Res<Time<Fixed>>,
    outcomes: Option<Res<super::SanctionedShots>>,
    map: Res<crate::map::MapManifest>,
    mut trace: Option<ResMut<crate::shot_trace::ShotTrace>>,
    mut commands: Commands,
) {
    let solids = map.solid_bounds();
    'shells: for (entity, mut projectile, mut transform, mut path, mut marks, shot) in &mut shells {
        let projectile = &mut *projectile;
        let drag = projectile.flying.drag_k;
        let Some(replica) = &mut projectile.replica else {
            continue;
        }; // Authority shells use playback.
        let Some(ticks) = super::elapsed_ticks(clock.tick, replica.fire_tick) else {
            continue;
        };
        let age = f64::from(ticks) + clock.fraction - replica.into;
        if age < 0.0 {
            continue;
        } // Fire is ahead of a cursor that stepped back.
        if let Some(buffer) = outcomes.as_deref()
            && let Some(shot) = shot
        {
            for outcome in buffer.paths(shot.0) {
                if !replica
                    .outcomes
                    .iter()
                    .any(|known| known.sequence == outcome.sequence)
                {
                    if replica.outcomes.len() >= super::resolve::MAX_STEP_CROSSINGS {
                        warn!(shot = ?shot.0, "client: public path history exceeded the cosmetic capacity");
                        commands.entity(entity).despawn();
                        continue 'shells;
                    }
                    replica.outcomes.push(outcome.clone());
                }
            }
        }
        replica.outcomes.sort_by_key(|outcome| outcome.sequence);
        let latest = replica
            .outcomes
            .iter()
            .filter(|outcome| replica.start(outcome) <= age)
            .max_by_key(|outcome| outcome.sequence);
        if latest.map(|outcome| outcome.sequence) != replica.current {
            if let Some(outcome) = latest
                && replica
                    .last_age
                    .is_some_and(|last| replica.start(outcome) < last)
            {
                path.begin_segment();
            }
            replica.current = latest.map(|outcome| outcome.sequence);
            if let Some(outcome) = latest
                && replica.played.insert(outcome.sequence)
            {
                crate::shot_trace::record(
                    &mut trace,
                    "path_play",
                    clock.tick,
                    outcome.shot,
                    || serde_json::json!({ "seq": outcome.sequence }),
                );
            }
        }
        replica.last_age = Some(age);
        let dt = fixed.timestep().as_secs_f32();
        while let Some(outcome) = replica.outcomes.get(replica.drawn as usize)
            && outcome.sequence == replica.drawn
            && replica.start(outcome) + outcome.seconds() / f64::from(dt) <= age
        {
            replica.drawn += 1;
            if let Some(PathImpact::Bounce { at, .. }) = outcome.impact {
                marks.ricochets.push(super::RicochetMark {
                    at,
                    path_index: path.points.len(),
                });
                path.points.push(outcome.resume);
            }
            crate::shot_trace::record(
                &mut trace,
                "path_done",
                clock.tick,
                outcome.shot,
                || serde_json::json!({ "seq": outcome.sequence }),
            );
            let bursts = outcome.burst != PathBurst::None;
            let burst = bursts.then(|| projectile.fuze.burst()).flatten();
            outcome.impact(projectile.impact_style, burst, &mut commands);
            if bursts {
                let Some(burst) = burst else {
                    warn!(shot = ?outcome.shot, "client: refused a burst this round does not carry");
                    continue;
                };
                projectile.fuze = super::burst::Fuze::Inert;
                projectile.impact_style = projectile.impact_style.of_piece(outcome.body.mass);
                commands.trigger(super::ShellBurst {
                    position: outcome.resume,
                    blast_j: burst.blast,
                    face: outcome.impact.as_ref().and_then(PathImpact::burst_face),
                });
            }
        }
        let (at, velocity, stopped) = match replica.sample(age, dt, drag) {
            Ok(sample) => sample,
            Err(error) => {
                warn!(
                    ?error,
                    "client: public path catch-up exceeded the cosmetic work horizon"
                );
                commands.entity(entity).despawn();
                continue;
            }
        };
        transform.translation = at;
        if let Ok(direction) = Dir3::new(velocity) {
            transform.look_to(direction, Vec3::Y);
        }
        if path.points.last().is_none_or(|last| *last != at) {
            path.points.push(at);
        }
        projectile.velocity = velocity;
        if stopped {
            // A stop waits for the outcomes before it as long as the buffer would take them in.
            if (replica.drawn as usize) < replica.outcomes.len() {
                let known = outcomes.as_deref().zip(shot);
                if known.is_some_and(|(buffer, shot)| buffer.has_shot(shot.0)) {
                    continue;
                }
                warn!(shot = ?shot.map(|shot| shot.0), seq = replica.drawn, "client: a public path never arrived");
            }
            commands.entity(entity).despawn();
        } else if solids.above(at, velocity) {
            commands.entity(entity).despawn();
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::ballistics::{SanctionedInsert, SanctionedShots, march_tests::FIXTURE_88};
    use std::time::Duration;

    const DT: f32 = crate::sim_tick::SIM_STEP.dt();

    pub(in crate::ballistics) fn shot() -> ShotId {
        ShotId {
            combatant: crate::CombatantId(7),
            weapon: 0,
            fire_tick: 100,
        }
    }

    fn material_path() -> FlightOutcome {
        let round = super::super::bound(FIXTURE_88);
        // Fixture data: a slow, long crossing whose playback spans several ticks.
        let (before, after, length) = (800.0, 200.0, 20.0);
        let seconds = round.flight_time(
            SolidShotState { speed: before },
            SolidShotState { speed: after },
            length,
        );
        FlightOutcome {
            shot: shot(),
            sequence: 0,
            tick: 101,
            fraction: 0.75,
            spans: vec![Span {
                from: Vec3::Z * 10.0,
                axis: Dir3::Z,
                length,
                before,
                after,
                seconds,
            }],
            carrier: Vec3::X * 3.0,
            resume: Vec3::Z * 30.0 + Vec3::X * (3.0 * seconds as f32),
            velocity: Vec3::Z * after as f32 + Vec3::X * 3.0,
            stopped: false,
            impact: None,
            burst: PathBurst::None,
            body: FIXTURE_88,
            drag_k: 0.0,
        }
    }

    /// The game's damage model: the public perforation must publish the exit body's drag, and the
    /// face it left by.
    /// A replica and the authority must coincide on later free-flight tick boundaries.
    /// Fixture: a kept carrier three times the core's calibre and four times its mass.
    #[test]
    fn replica_and_authority_share_the_core_drag_after_perforation() {
        use crate::ballistics::march_tests::{spawn_round, world_with_trimesh_plates};
        use crate::ballistics::{Projectile, Shot};
        #[derive(Resource, Default)]
        struct Paths(Vec<FlightOutcome>);
        let mut app = world_with_trimesh_plates(&[(Vec3::new(3.0, 0.05, 3.0), Vec3::Y * 50.0)]);
        app.insert_resource(crate::ShotClock(crate::sim_tick::SimTick::new(100)))
            .init_resource::<Paths>()
            .add_observer(|event: On<FlightOutcome>, mut paths: ResMut<Paths>| {
                paths.0.push(event.clone())
            });
        let origin = Vec3::Y * 51.0;
        let velocity = Vec3::NEG_Y * 800.0;
        let shell = spawn_round(&mut app, FIXTURE_88, origin, velocity);
        let drag = 0.001; // Fixture drag, per metre.
        {
            let mut projectile = app.world_mut().get_mut::<Projectile>(shell).unwrap();
            projectile.flying.mass = 4.0 * FIXTURE_88.mass;
            projectile.flying.caliber = 3.0 * FIXTURE_88.caliber;
            projectile.flying.drag_k = drag;
        }
        app.world_mut().entity_mut(shell).insert(Shot(shot()));
        app.update();
        let paths = &app.world().resource::<Paths>().0;
        let through = paths
            .iter()
            .find(|path| matches!(path.impact, Some(PathImpact::Through { .. })))
            .expect("the fixture perforates");
        let core_drag = app.world().get::<Projectile>(shell).unwrap().flying.drag_k;
        assert_eq!(
            through.drag_k, core_drag,
            "the exit leg publishes its own drag"
        );
        assert_ne!(core_drag, drag);
        let Some(PathImpact::Through { exit_normal, .. }) = through.impact else {
            unreachable!("found by it");
        };
        assert_eq!(exit_normal, PackedDirection::of(Dir3::NEG_Y));
        let mut replica = Replica::born(100, default(), origin, velocity);
        replica.outcomes.extend(
            paths
                .iter()
                .cloned()
                .map(|path| ValidatedPath::try_from(path).unwrap()),
        );
        let dt = app.world().resource::<Time>().delta_secs();
        for tick in 1..=5 {
            if tick > 1 {
                app.update();
            }
            let actual = app.world().get::<Transform>(shell).unwrap().translation;
            let (presented, _, stopped) = replica.sample(f64::from(tick), dt, drag).unwrap();
            assert!(!stopped);
            assert!(
                actual.distance(presented) < 0.002,
                "tick {tick}: authority {actual:?}, replica {presented:?}"
            );
        }
    }

    /// The game's damage model: client playback must be the authority's resolved clock,
    /// including the carrier's motion. Mutant: interpolating speed linearly or flying at entry speed.
    #[test]
    fn replica_uses_the_resolved_material_clock_and_carrier() {
        let outcome = material_path();
        assert_eq!(outcome.validate(), Ok(()));
        let mut replica = Replica::born(100, default(), Vec3::ZERO, Vec3::Z * 800.0);
        replica
            .outcomes
            .push(ValidatedPath::try_from(outcome.clone()).unwrap());
        let round = super::super::bound(FIXTURE_88);
        for share in [0.1, 0.5, 0.9] {
            let seconds = outcome.seconds() * share;
            let (expected, speed) = outcome.spans[0].at(&round, seconds);
            let age = 1.75 + seconds / f64::from(DT);
            let (at, velocity, stopped) = replica.sample(age, DT, 0.0).unwrap();
            assert!(!stopped);
            assert!(at.distance(expected + outcome.carrier * seconds as f32) < 1.0e-4);
            assert!((velocity - (Vec3::Z * speed + outcome.carrier)).length() < 1.0e-3);
        }
    }

    /// The game's damage model: a render-frame partition never changes the fixed free-flight law.
    /// Replicas must preserve both a stalled cursor and integer-tick agreement with fire catch-up.
    #[test]
    fn cursor_partition_and_stalls_preserve_free_flight() {
        // Fixture positions cover the origin and both map-scale signs.
        for origin in [
            Vec3::ZERO,
            Vec3::new(100.0, 200.0, -30.0),
            Vec3::splat(4096.0),
            Vec3::splat(-4096.0),
        ] {
            let velocity = Vec3::new(10.0, 80.0, -800.0);
            let drag = 0.0001; // Fixture drag, per metre.
            let mut replica = Replica::born(100, default(), origin, velocity);
            for frame in 0..=80 {
                let age = f64::from(frame) / 4.0;
                let first = replica.sample(age, DT, drag).unwrap();
                assert_eq!(
                    replica.sample(age, DT, drag).unwrap(),
                    first,
                    "a stalled cursor moves nothing"
                );
                if frame % 4 == 0 {
                    let (expected, _, _) =
                        super::super::fast_forward_shell(origin, velocity, drag, DT, frame / 4);
                    assert_eq!(
                        first.0, expected,
                        "the fire kernel at tick {age}, origin {origin:?}"
                    );
                }
            }
        }
    }

    #[derive(Resource, Default)]
    struct Drawn(usize);
    fn drawn(_impact: On<Impact>, mut log: ResMut<Drawn>) {
        log.0 += 1;
    }

    pub(in crate::ballistics) fn replica_app() -> (App, Entity) {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_millis(16),
            ))
            .init_resource::<PathClock>()
            .init_resource::<SanctionedShots>()
            .init_resource::<Drawn>()
            .insert_resource(crate::map::tests::fixture_manifest(4096.0, -1024.0, 2048.0))
            .add_observer(drawn)
            .add_systems(Update, present);
        let mut projectile = super::super::march_tests::fixture_round(FIXTURE_88, Vec3::Z * 800.0);
        projectile.replica = Some(Replica::born(100, default(), Vec3::ZERO, Vec3::Z * 800.0));
        let entity = app
            .world_mut()
            .spawn((
                projectile,
                Shot(shot()),
                Transform::default(),
                ShellPath::default(),
                super::super::PenetrationMarks::default(),
            ))
            .id();
        *app.world_mut().resource_mut::<PathClock>() = PathClock {
            tick: 110,
            fraction: 0.25,
        };
        (app, entity)
    }

    /// The game's damage model: a round that left inside its step is drawn that much later than its
    /// step, contacts included, so a burst's rounds fly evenly spaced. Mutants: the part left out of
    /// the age, or taken from the free flight alone.
    #[test]
    fn a_round_is_drawn_from_the_moment_it_left() {
        use crate::sim_tick::StepPart;
        let drawn_at = |into, fraction| {
            let (mut app, entity) = replica_app();
            let origin = Vec3::Y * 10.0;
            app.world_mut()
                .get_mut::<Projectile>(entity)
                .unwrap()
                .replica = Some(Replica::born(100, into, origin, Vec3::Z * 800.0));
            let mut bounce = super::super::path_fixture(shot(), 105);
            bounce.resume = Vec3::X * 20.0;
            bounce.velocity = Vec3::X * 300.0;
            app.world_mut()
                .resource_mut::<SanctionedShots>()
                .insert(bounce);
            [100, 103, 110].map(|tick| {
                app.insert_resource(PathClock { tick, fraction });
                app.update();
                app.world().get::<Transform>(entity).unwrap().translation
            })
        };
        assert_eq!(drawn_at(StepPart::HALF, 0.75), drawn_at(default(), 0.25));
        let [early, ..] = drawn_at(StepPart::HALF, 0.25);
        assert_eq!(early, Vec3::ZERO, "it has not left yet");
    }

    /// The game's damage model: a late public path replaces the cosmetic flight on arrival.
    /// No physics plugin or collider query exists in this app; replicas neither hold nor deposit HP.
    /// A perforation continues and a later stop retires, with effects drawn once under duplicates.
    #[test]
    fn late_perforation_continues_and_a_later_stop_retires_without_geometry() {
        let (mut app, entity) = replica_app();
        app.update();
        let free = app.world().get::<Transform>(entity).unwrap().translation;
        let mut through = super::super::path_fixture(shot(), 102);
        through.resume = Vec3::X * 20.0;
        through.impact = Some(PathImpact::Through {
            at: through.resume,
            normal: Vec3::NEG_X,
            exit_normal: PackedDirection::of(Dir3::X),
            ordinal: 0,
            feedback: crate::substances::SurfaceFeedback::fixture(),
        });
        let mut stop = super::super::path_fixture(shot(), 112);
        stop.sequence = 1;
        stop.resume = Vec3::X * 30.0;
        stop.stopped = true;
        stop.impact = Some(PathImpact::Stopped {
            at: stop.resume,
            normal: Vec3::NEG_X,
            ordinal: 0,
            feedback: crate::substances::SurfaceFeedback::fixture(),
        });
        {
            let mut paths = app.world_mut().resource_mut::<SanctionedShots>();
            assert_eq!(paths.insert(stop), SanctionedInsert::Inserted); // Out-of-order arrival.
            assert_eq!(paths.insert(through.clone()), SanctionedInsert::Inserted);
            assert_eq!(paths.insert(through), SanctionedInsert::Duplicate);
        }
        app.update();
        let after = app
            .world()
            .get::<Transform>(entity)
            .expect("perforation keeps flying")
            .translation;
        assert!(
            after.x > 20.0 && after != free,
            "late truth shows on the arrival pass"
        );
        assert_eq!(app.world().resource::<Drawn>().0, 1);
        app.update();
        assert_eq!(
            app.world().get::<Transform>(entity).unwrap().translation,
            after,
            "stalled cursor"
        );
        assert_eq!(app.world().resource::<Drawn>().0, 1, "no duplicate effect");
        app.world_mut().resource_mut::<PathClock>().tick = 112;
        app.update();
        assert!(app.world().get_entity(entity).is_err());
        assert_eq!(app.world().resource::<Drawn>().0, 2);
    }

    /// The game's damage model: a client's trail follows the round's axis through a skid, as the
    /// authority's does. The strike stands off the axis (fixture: 45 mm), so a path node there draws
    /// the trail out and back. Mutant: the replica pushes the strike as its node.
    #[test]
    fn a_replica_draws_a_skid_through_its_axis_not_its_strike() {
        let (mut app, entity) = replica_app();
        let mut skid = super::super::path_fixture(shot(), 102);
        let turn = Vec3::X * 20.0;
        let strike = turn + Vec3::Y * 0.045;
        skid.resume = turn;
        skid.impact = Some(PathImpact::Bounce {
            at: strike,
            normal: Vec3::NEG_Y,
            direction: Vec3::X,
            ordinal: 0,
            feedback: crate::substances::SurfaceFeedback::fixture(),
        });
        assert_eq!(
            app.world_mut()
                .resource_mut::<SanctionedShots>()
                .insert(skid),
            SanctionedInsert::Inserted
        );
        app.update();
        let marks = app
            .world()
            .get::<super::super::PenetrationMarks>(entity)
            .unwrap();
        let path = app.world().get::<ShellPath>(entity).unwrap();
        let ricochet = marks.ricochets[0];
        assert_eq!(ricochet.at, strike, "the mark keeps where it struck");
        assert_eq!(path.points[ricochet.path_index], turn);
        assert!(!path.points.contains(&strike), "{:?}", path.points);
    }

    /// The game's damage model: nobody tells a copy that the authority let its flight go. It flies on
    /// past the edge, a tracer over the land drawn there, and ends by itself once everything solid is
    /// above it. Mutants: the authority's own rule, which ends a tracer in the air at the edge; a copy
    /// that waits to be told.
    #[test]
    fn an_untold_copy_flies_past_the_edge_and_ends_under_everything_solid() {
        let (mut app, entity) = replica_app();
        let manifest = crate::map::tests::fixture_manifest(8.0, 0.0, 10.0);
        let floor = manifest.play_area.floor_m();
        app.insert_resource(manifest);
        // Fixture: level fire, 130 m out and 0.1 m down by the cursor.
        for (birth, drawn) in [(floor + 1.0, true), (floor, false)] {
            app.world_mut()
                .get_mut::<Projectile>(entity)
                .unwrap()
                .replica = Some(Replica::born(
                100,
                default(),
                Vec3::Y * birth,
                Vec3::X * 800.0,
            ));
            app.update();
            assert_eq!(
                app.world().get_entity(entity).is_ok(),
                drawn,
                "from {birth} m"
            );
        }
    }

    /// The game's damage model: a copy that has stopped waits for the outcome ahead of its stop, and
    /// ends undrawn once the buffer forgets the shot, so an outcome lost or refused leaves no shell
    /// standing. Mutant: a copy that waits for ever.
    #[test]
    fn a_stopped_copy_waits_no_longer_than_its_shot_is_kept() {
        let (mut app, entity) = replica_app();
        let mut stop = super::super::path_fixture(shot(), 105);
        (stop.sequence, stop.stopped) = (1, true);
        app.world_mut()
            .resource_mut::<SanctionedShots>()
            .insert(stop);
        app.update();
        assert!(app.world().get_entity(entity).is_ok());
        app.world_mut()
            .resource_mut::<SanctionedShots>()
            .age(2.0 * SanctionedShots::MAX_AGE_SECS);
        app.update();
        assert!(app.world().get_entity(entity).is_err());
    }

    /// The game's damage model rejects outside path data before its clock is sampled.
    #[test]
    fn non_finite_and_accelerating_spans_are_refused_at_ingress() {
        let mut paths = SanctionedShots::default();
        for bad in [f64::NAN, f64::INFINITY, -1.0, 900.0] {
            let mut outcome = material_path();
            outcome.spans[0].after = bad;
            assert_eq!(
                paths.insert(outcome),
                SanctionedInsert::Refused(OutcomeError::Speed)
            );
        }
        assert!(!paths.has_shot(shot()));
    }

    /// The game's damage model: a face a peer sends is one a cloud can be laid into, and comes with a
    /// burst. What is drawn of a burst on a wall relies on it, and stops the game on a face without a
    /// normal. Mutants: a face let through unread; one without its burst.
    #[test]
    fn a_burst_on_no_face_is_refused_at_ingress() {
        let feedback = crate::substances::SurfaceFeedback::fixture();
        for (normal, burst, told) in [
            (Vec3::X, PathBurst::InTank, SanctionedInsert::Inserted),
            (
                Vec3::ZERO,
                PathBurst::Open,
                SanctionedInsert::Refused(OutcomeError::Geometry),
            ),
            (
                Vec3::NAN,
                PathBurst::Open,
                SanctionedInsert::Refused(OutcomeError::Geometry),
            ),
            (
                Vec3::X,
                PathBurst::None,
                SanctionedInsert::Refused(OutcomeError::Geometry),
            ),
        ] {
            let mut outcome = material_path();
            outcome.burst = burst;
            outcome.impact = Some(PathImpact::Burst(super::super::BurstFace {
                normal,
                feedback,
            }));
            let mut paths = SanctionedShots::default();
            assert_eq!(paths.insert(outcome), told, "{normal}, burst {burst:?}");
        }
    }
}
