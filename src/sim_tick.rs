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

/// A duration whose deadline is unambiguous under the signed wrapped relation. Deserialization
/// calls the same checked constructor as local code, before a peer value reaches a gate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u32")]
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

impl TryFrom<u32> for TickSpan {
    type Error = TickSpanError;
    fn try_from(ticks: u32) -> Result<Self, Self::Error> {
        if ticks <= Self::MAX {
            Ok(Self(ticks))
        } else {
            Err(TickSpanError::OutsideHorizon(u128::from(ticks)))
        }
    }
}

impl TickSpan {
    /// DERIVED: the greatest positive signed wrapped difference.
    pub const MAX: u32 = i32::MAX as u32;
    pub const ONE: Self = Self::of(1);
    /// A span named in code. Outside the horizon it fails to compile in a constant, and panics
    /// as a bug anywhere else; outside input goes through [`TryFrom`].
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

    /// Battle and weapon callers rely on the same deadline relation across wrap and at the
    /// largest admitted span. Equality is due, and one tick short is not.
    #[test]
    fn signed_deadlines_cross_wrap_at_every_admitted_span() {
        let span_of = |ticks| TickSpan::try_from(ticks).expect("fixture span");
        for start in [0, 1, u32::MAX - 1, u32::MAX] {
            for span in [1, 2, 64, i32::MAX as u32] {
                let now = SimTick::new(start);
                let end = now.after(span_of(span));
                assert!(!now.has_reached(end));
                assert_eq!(now.remaining_until(end), span);
                assert!(!now.after(span_of(span - 1)).has_reached(end));
                assert!(now.after(span_of(span)).has_reached(end));
                assert!(
                    now.after(span_of(span))
                        .after(TickSpan::ONE)
                        .has_reached(end)
                );
            }
        }
    }
}
