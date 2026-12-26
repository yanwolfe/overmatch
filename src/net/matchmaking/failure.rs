//! What can go wrong between the lobby and the matchmaker. A [`Failure`] stays typed until it is
//! logged, by its `Display`, or told to the player, by [`Failure::told`].

use super::contract::TicketFault;
use super::worker::AddressFault;

/// What the player reads when their ticket failed, whatever kept the Worker from placing them: full
/// regions, or a version whose servers are no longer there to start.
pub(super) const NO_SERVER: &str =
    "No server could start for you. Try again, tick more regions, or update the game.";

#[derive(Debug)]
pub(super) enum Failure {
    /// This machine did not start the request's thread.
    Thread(std::io::Error),
    /// No answer came: no network, no such host, no connection, or no time left.
    Unanswered(ureq::Error),
    /// A status that is no success, and what the Worker said to it.
    Refused { status: u16, said: String },
    /// The Worker does not know the ticket, or no longer.
    Lapsed,
    /// An answer that is not the JSON it should be.
    Unreadable(serde_json::Error),
    /// A ticket's answer that breaks the contract.
    Ticket(TicketFault),
    /// The match's server has no address this client can use.
    Address(AddressFault),
}

impl Failure {
    /// What happened and what to do, in the player's words. Fixed text, so nothing a system or a
    /// server said can reach the screen through it.
    pub(super) fn told(&self) -> &'static str {
        match self {
            Self::Thread(_) => {
                "Your computer could not start the request. Close some programs, then try again."
            }
            // The Worker answers a join only after its provider has: a slow start, not a lost link.
            Self::Unanswered(ureq::Error::Timeout(_)) => {
                "The matchmaker did not answer in time. Try again in a moment."
            }
            Self::Unanswered(_) => {
                "Can't reach the matchmaker. Check your internet connection, then try again."
            }
            Self::Refused { status: 404, .. } => {
                "There are no servers for this version of the game. Update the game."
            }
            Self::Refused { status, .. } if *status >= 500 => {
                "The matchmaker is not working right now. Try again in a few minutes."
            }
            Self::Refused { .. } => {
                "The matchmaker refused the request. Restart the game, or update it if you can."
            }
            Self::Lapsed => "The matchmaker lost your place. Try again.",
            Self::Unreadable(_) | Self::Ticket(_) => {
                "This version of the game can't read the matchmaker's answer. Update the game."
            }
            Self::Address(_) => "The match's server can't be found. Try again.",
        }
    }
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Thread(cause) => write!(f, "cannot start the request's thread: {cause}"),
            Self::Unanswered(cause) => write!(f, "no answer: {cause}"),
            Self::Refused { status, said } => write!(f, "HTTP {status}: {said}"),
            Self::Lapsed => f.write_str("unknown ticket"),
            Self::Unreadable(cause) => write!(f, "unreadable answer: {cause}"),
            Self::Ticket(fault) => fault.fmt(f),
            Self::Address(fault) => fault.fmt(f),
        }
    }
}
