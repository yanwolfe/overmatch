//! Required reconnect, joining-screen and late-round policy, admitted before the client starts.

use crate::ballistics::MAX_COSMETIC_CATCH_UP_TICKS;
use crate::provenance::Sourced;
use crate::sim_tick::{TickSpan, TickSpanError};

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ClientPolicy {
    pub reconnect_give_up_s: Sourced<f64>,
    pub reconnect_base_s: Sourced<f64>,
    pub reconnect_step_s: Sourced<f64>,
    pub reconnect_cap_s: Sourced<f64>,
    pub unanswered_after_attempts: Sourced<u32>,
    pub late_round_s: Sourced<LateRound>,
}

/// The game's damage-model presentation: how old an announced round may be and still be drawn.
/// Authored in seconds, held in ticks, and never more of them than a catch-up may march.
#[derive(Clone, Copy, serde::Deserialize)]
#[serde(try_from = "f64")]
pub(super) struct LateRound(TickSpan);

impl LateRound {
    pub(super) fn ticks(self) -> u32 {
        self.0.raw()
    }
}

impl TryFrom<f64> for LateRound {
    type Error = LateRoundError;

    fn try_from(seconds: f64) -> Result<Self, LateRoundError> {
        let span = TickSpan::from_secs(seconds).map_err(LateRoundError::Span)?;
        if span.raw() > MAX_COSMETIC_CATCH_UP_TICKS {
            return Err(LateRoundError::PastCatchUp(span));
        }
        Ok(Self(span))
    }
}

#[derive(Debug, PartialEq)]
pub(super) enum LateRoundError {
    Span(TickSpanError),
    PastCatchUp(TickSpan),
}

impl std::fmt::Display for LateRoundError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Span(error) => write!(f, "late_round_s: {error}"),
            Self::PastCatchUp(span) => write!(
                f,
                "late_round_s is {} ticks and a round is caught up over at most \
                 {MAX_COSMETIC_CATCH_UP_TICKS}; shorten it",
                span.raw()
            ),
        }
    }
}

pub(super) fn client_policy() -> &'static ClientPolicy {
    static POLICY: std::sync::LazyLock<ClientPolicy> = std::sync::LazyLock::new(|| {
        let policy: ClientPolicy = crate::provenance::from_shipped_str(
            "assets/net/client.ron",
            include_str!("../../../assets/net/client.ron"),
        )
        .expect("assets/net/client.ron: author every client policy field with provenance");
        for (field, value) in [
            ("reconnect_give_up_s", policy.reconnect_give_up_s.0),
            ("reconnect_base_s", policy.reconnect_base_s.0),
            ("reconnect_step_s", policy.reconnect_step_s.0),
            ("reconnect_cap_s", policy.reconnect_cap_s.0),
        ] {
            assert!(
                value.is_finite() && value > 0.0,
                "assets/net/client.ron: {field} must be finite and positive; author a retry duration"
            );
        }
        assert!(
            policy.reconnect_cap_s.0 >= policy.reconnect_base_s.0,
            "assets/net/client.ron: reconnect_cap_s must cover reconnect_base_s; raise the cap or lower the base"
        );
        assert!(
            policy.unanswered_after_attempts.0 > 0,
            "assets/net/client.ron: unanswered_after_attempts must be positive; allow an initial connection attempt"
        );
        policy
    });
    &POLICY
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A late round's age is refused at load when it is no duration, or longer than a catch-up may
    /// march: such a round would pass the client's gate and be refused at every shot instead.
    #[test]
    fn a_late_round_older_than_a_catch_up_is_refused_at_load() {
        let longest = TickSpan::of(MAX_COSMETIC_CATCH_UP_TICKS);
        let step_s = crate::sim_tick::SIM_STEP.dt_f64();
        let seconds = f64::from(longest.raw()) * step_s;
        let admitted = LateRound::try_from(seconds).map(LateRound::ticks);
        assert_eq!(admitted, Ok(longest.raw()));
        let refused = |seconds| {
            LateRound::try_from(seconds)
                .map(LateRound::ticks)
                .unwrap_err()
        };
        assert_eq!(
            refused(seconds + step_s),
            LateRoundError::PastCatchUp(TickSpan::of(longest.raw() + 1))
        );
        assert!(matches!(
            refused(-1.0),
            LateRoundError::Span(TickSpanError::NotADuration(_))
        ));
    }
}
