//! `SIM_STEP` owns the fixed loop and solver resolution every composition installs.
//! Session deadlines use wrapped signed differences. No numeric ordering is implemented:
//! a tick near the start of the counter can follow one near its end. Authored spans must be
//! strictly less than half the counter range (DERIVED), parsed into [`TickSpan`] at their data
//! load gates.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SimTick(u32);

impl SimTick {
    pub const fn new(raw: u32) -> Self {
        Self(raw)
    }
    pub const fn raw(self) -> u32 {
        self.0
    }
    /// The tick `span` later. The span's type bounds it below half the counter, so the deadline
    /// is unambiguous under [`Self::has_reached`].
    pub const fn after(self, span: TickSpan) -> Self {
        Self(self.0.wrapping_add(span.0))
    }
    pub const fn has_reached(self, deadline: Self) -> bool {
        self.0.wrapping_sub(deadline.0) as i32 >= 0
    }
    pub fn remaining_until(self, deadline: Self) -> u32 {
        (deadline.0.wrapping_sub(self.0) as i32).max(0) as u32
    }
}

/// A duration whose deadline is unambiguous under the signed wrapped relation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TickSpan(u32);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TickSpanError {
    OutsideHorizon(u128),
    /// Seconds that are no duration: negative, NaN or infinite.
    NotADuration(f64),
}

impl std::fmt::Display for TickSpanError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::OutsideHorizon(ticks) => write!(
                f,
                "tick span {ticks} must be under 2^31 fixed ticks; reduce the duration"
            ),
            Self::NotADuration(seconds) => write!(f, "{seconds} s must be a duration >= 0 s"),
        }
    }
}

impl TickSpan {
    /// DERIVED: the greatest positive signed wrapped difference.
    pub const MAX: u32 = i32::MAX as u32;
    pub const ONE: Self = Self::of(1);
    /// A span named in code. Outside the horizon it fails to compile in a constant, and panics
    /// as a bug anywhere else; authored input goes through [`Self::from_secs`].
    pub const fn of(ticks: u32) -> Self {
        assert!(ticks <= Self::MAX, "a tick span is under 2^31 ticks");
        Self(ticks)
    }
    pub const fn raw(self) -> u32 {
        self.0
    }
    /// The span's length at the sim's fixed timestep (s).
    pub fn secs(self) -> f32 {
        (SIM_STEP.timestep * self.0).as_secs_f32()
    }
    /// The span of `seconds` at the sim's fixed timestep ([`SIM_STEP`]). The authored-precision
    /// contract: authored seconds are f64, taken to the nearest whole nanosecond (ties to even,
    /// `Duration::try_from_secs_f64`), and that count is divided by the timestep's nanoseconds,
    /// rounded up. A time on a tick boundary counts that tick; one past it by more than half a
    /// nanosecond counts the next; a positive time under half a nanosecond is zero ticks. Data
    /// parses each authored duration here once, at its load gate.
    pub fn from_secs(seconds: f64) -> Result<Self, TickSpanError> {
        let duration = std::time::Duration::try_from_secs_f64(seconds).map_err(|_| {
            if seconds.is_finite() && seconds > 0.0 {
                // Past `Duration`'s range, so far past the horizon; the count is the f64's.
                TickSpanError::OutsideHorizon((seconds / SIM_STEP.dt_f64()).ceil() as u128)
            } else {
                TickSpanError::NotADuration(seconds)
            }
        })?;
        Self::from_duration(duration, SIM_STEP.timestep)
    }
    /// Quantize a duration once at its composition's timestep, rounding up and refusing spans
    /// outside the signed deadline horizon. Battle and weapon load gates share this law.
    pub const fn from_duration(
        duration: std::time::Duration,
        timestep: std::time::Duration,
    ) -> Result<Self, TickSpanError> {
        assert!(
            !timestep.is_zero(),
            "composition timesteps are positive code constants"
        );
        let ticks = duration.as_nanos().div_ceil(timestep.as_nanos());
        if ticks > Self::MAX as u128 {
            Err(TickSpanError::OutsideHorizon(ticks))
        } else {
            Ok(Self(ticks as u32))
        }
    }
    /// Quantize a code-owned duration at its edge. Invalid code constants are bugs;
    /// authored or outside input uses the fallible constructors.
    pub const fn duration(duration: std::time::Duration) -> Self {
        match Self::from_duration(duration, SIM_STEP.timestep) {
            Ok(span) => span,
            Err(_) => panic!("code-owned duration must fit the simulation deadline horizon"),
        }
    }
    /// At least one tick: a deadline armed now cannot mature in the tick that armed it.
    pub const fn at_least_one(self) -> Self {
        if self.0 == 0 { Self::ONE } else { self }
    }
}

/// A moment inside a step, in 65 536ths of it. Resolution: 0.48 µs (DERIVED), under one sample of
/// 48 kHz sound. Every value is one, so a peer cannot send a wrong one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct StepPart(u16);

impl StepPart {
    const PER_STEP: u32 = 1 << u16::BITS;
    #[cfg(test)]
    pub(crate) const HALF: Self = Self(1 << (u16::BITS - 1));

    /// The share of the step gone by then: at least 0, under 1.
    pub fn fraction(self) -> f64 {
        f64::from(self.0) / f64::from(Self::PER_STEP)
    }
}

/// A moment on the step clock, finer than a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SimMoment {
    pub tick: SimTick,
    pub into: StepPart,
}

impl SimMoment {
    pub const fn start_of(tick: SimTick) -> Self {
        let into = StepPart(0);
        Self { tick, into }
    }
    pub const fn after(self, interval: StepInterval) -> Self {
        let parts = self.into.0 as u64 + interval.0 as u64;
        Self {
            tick: SimTick(self.tick.0.wrapping_add((parts >> u16::BITS) as u32)),
            into: StepPart(parts as u16),
        }
    }
}

/// The time between two of a thing that happens at most once a step, in [`StepPart`]s: no less than
/// a step, so no two fall in one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StepInterval(u32);

/// Seconds that are no [`StepInterval`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoStepInterval(f64);

impl std::fmt::Display for NoStepInterval {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} s, which is not from {} s, one step of the sim, to {} s",
            self.0,
            StepInterval(StepPart::PER_STEP).secs(),
            StepInterval(u32::MAX).secs()
        )
    }
}

impl StepInterval {
    /// `seconds`, to the nearest [`StepPart`].
    pub fn from_secs(seconds: f64) -> Result<Self, NoStepInterval> {
        let parts = (seconds / SIM_STEP.dt_f64() * f64::from(StepPart::PER_STEP)).round();
        (f64::from(StepPart::PER_STEP)..=f64::from(u32::MAX))
            .contains(&parts)
            .then_some(Self(parts as u32))
            .ok_or(NoStepInterval(seconds))
    }
    pub fn duration(self) -> std::time::Duration {
        (SIM_STEP.timestep).mul_f64(f64::from(self.0) / f64::from(StepPart::PER_STEP))
    }
    pub fn secs(self) -> f32 {
        self.duration().as_secs_f32()
    }
    #[cfg(test)]
    pub(crate) const fn steps(steps: u16) -> Self {
        assert!(steps > 0, "an interval is at least one step");
        Self((steps as u32) << u16::BITS)
    }
}

/// Resolution: 32 Hz, six solver substeps. The interval bounds hosted work, and the substeps
/// resolve the drivetrain's explicit torque integration, which advances once per solver interval
/// ([`SimStep::solver_interval`]). Playtest fork F22 holds the interval's measurements and
/// `.agents/scratch/hz32-passes-hosted-2026-12-01.md` the substeps'. The interval is also the step
/// at which contacts are made (`construction::breakage::bounded`). Every composition installs
/// exactly this step (`net::physics::certify_step`), and peers at another step refuse each other at
/// connect (`net::protocol::PROTOCOL_FINGERPRINT`).
pub const SIM_STEP: SimStep = SimStep {
    timestep: std::time::Duration::from_nanos(31_250_000),
    substeps: std::num::NonZeroU32::new(6).expect("solver subdivision is positive"),
};

#[derive(Clone, Copy, Debug)]
pub struct SimStep {
    pub timestep: std::time::Duration,
    pub substeps: std::num::NonZeroU32,
}

impl SimStep {
    pub const fn dt(self) -> f32 {
        self.timestep.as_secs_f32()
    }
    pub const fn dt_f64(self) -> f64 {
        self.timestep.as_secs_f64()
    }
    /// The solver interval: the one the drivetrain integrates over and its load gate certifies.
    /// The division is the one Avian's schedule runner advances `Time<Substeps>` with
    /// (`schedule/mod.rs`, `run_physics_schedule`), so a reader outside the substep loop
    /// integrates the interval the loop does.
    pub fn solver_interval(self) -> std::time::Duration {
        self.timestep.div_f64(f64::from(self.substeps.get()))
    }
    pub fn solver_dt(self) -> f32 {
        self.solver_interval().as_secs_f32()
    }
}

/// Quantize a code-owned duration to the owner's ticks, refusing horizon overflow as a bug.
pub const fn ticks(duration: std::time::Duration) -> u32 {
    TickSpan::duration(duration).raw()
}

/// Whole seconds expressed in the simulation owner's ticks.
pub const fn seconds(seconds: u64) -> u32 {
    ticks(std::time::Duration::from_secs(seconds))
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Battle and weapon load gates rely on the same ceiling and horizon at any timestep.
    /// FIXTURE DATA: exact, fractional and zero durations at two fixed rates.
    #[test]
    fn every_duration_gate_uses_one_quantization_law() {
        use std::time::Duration;
        for timestep in [SIM_STEP.timestep, Duration::from_millis(10)] {
            for count in [0, 1, 31, TickSpan::MAX] {
                assert_eq!(
                    TickSpan::from_duration(timestep * count, timestep),
                    Ok(TickSpan::of(count))
                );
            }
            assert_eq!(
                TickSpan::from_duration(Duration::from_nanos(1), timestep),
                Ok(TickSpan::ONE)
            );
            assert!(matches!(
                TickSpan::from_duration(timestep * (TickSpan::MAX + 1), timestep),
                Err(TickSpanError::OutsideHorizon(_))
            ));
        }
    }

    /// Authored seconds are refused with the right cause: an operator told "a duration >= 0 s"
    /// for a positive time too long for any clock would have nothing to fix. FIXTURE DATA:
    /// a time past `Duration`'s range, and three that are no duration.
    #[test]
    fn authored_seconds_past_every_clock_are_outside_the_horizon() {
        assert!(matches!(
            TickSpan::from_secs(1e20),
            Err(TickSpanError::OutsideHorizon(_))
        ));
        for seconds in [-1.0, f64::NAN, f64::INFINITY] {
            assert!(matches!(
                TickSpan::from_secs(seconds),
                Err(TickSpanError::NotADuration(_))
            ));
        }
    }

    /// Composition code owns the timestep; a zero constant is a bug, never outside input.
    #[test]
    #[should_panic(expected = "composition timesteps are positive code constants")]
    fn a_zero_composition_timestep_is_a_bug() {
        TickSpan::from_duration(std::time::Duration::ZERO, std::time::Duration::ZERO)
            .expect("the zero timestep must panic before a duration verdict");
    }

    /// Guns rely on a time under one step being refused, since a shot is named by its step, and on
    /// whole steps adding up exactly, across the counter's wrap too. Mutants: a time rounded up to a
    /// step, a remainder dropped at a step or at the wrap.
    #[test]
    fn an_interval_is_at_least_a_step_and_keeps_its_remainder() {
        let step_s = SIM_STEP.dt_f64();
        for seconds in [0.9 * step_s, 0.0, -1.0, f64::NAN, f64::INFINITY, 1e9] {
            let refused = StepInterval::from_secs(seconds).unwrap_err();
            assert!(refused.to_string().contains("one step"), "{refused}");
        }
        // Fixture: two and a half steps, from the counter's last but one.
        let interval = StepInterval::from_secs(2.5 * step_s).unwrap();
        let start = SimMoment::start_of(SimTick::new(u32::MAX - 1));
        let first = start.after(interval);
        assert_eq!((first.tick.raw(), first.into.fraction()), (0, 0.5));
        assert_eq!(
            first.after(interval),
            SimMoment::start_of(SimTick::new(u32::MAX - 1).after(TickSpan::of(5)))
        );
    }

    /// Battle and weapon callers rely on the same deadline relation across wrap and at the
    /// largest admitted span. Equality is due, and one tick short is not.
    #[test]
    fn signed_deadlines_cross_wrap_at_every_admitted_span() {
        for start in [0, 1, u32::MAX - 1, u32::MAX] {
            for span in [1, 2, 64, i32::MAX as u32] {
                let now = SimTick::new(start);
                let end = now.after(TickSpan::of(span));
                assert!(!now.has_reached(end));
                assert_eq!(now.remaining_until(end), span);
                assert!(!now.after(TickSpan::of(span - 1)).has_reached(end));
                assert!(now.after(TickSpan::of(span)).has_reached(end));
                assert!(
                    now.after(TickSpan::of(span))
                        .after(TickSpan::ONE)
                        .has_reached(end)
                );
            }
        }
    }
}
