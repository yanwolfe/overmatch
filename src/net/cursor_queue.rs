//! The game's damage-model presentation: public fire announcements and own echoes release at
//! max(arrival, crossing on `net::view_clock`). Arrival alone cannot fuse a shot with its hull's
//! visible pose. Before a view epoch, announcements hold; nothing expires by time.
//!
//! Releases are in the order the rounds left, arrival order between equals. Entries are wire facts
//! rather than entity mappings, so a despawn cannot strand them: the consumer resolves the subject at
//! release. [`capacity`] bounds retained facts. Public paths use their own buffer on the same cursor;
//! owner-private hit cues have a separate receiver.

use std::collections::VecDeque;

use lightyear::core::tick::Tick;

use super::server;
use crate::kind::{Kind, Kinds};
use crate::sim_tick::StepPart;

/// A moment on the authority's clock: a tick, and how far into it.
type Moment = (Tick, StepPart);

/// Whether the fractional cursor `cursor_tick + overstep` has crossed `event` — lightyear's signed
/// tick difference (monotonic ticks, saturating to the `i32` range).
fn crossed((tick, into): Moment, cursor_tick: Tick, overstep: f64) -> bool {
    f64::from(tick - cursor_tick) + into.fraction() <= overstep
}

/// The most shots a queue of presentation holds: all that a full server's players fire, each in the
/// fastest-firing kind, while a silent link lives, so a gap the link survives is drawn whole. It bounds the
/// queue's memory while the cursor stalls or a shooter does not arrive; past it the oldest go.
pub(super) fn capacity(kinds: &Kinds) -> usize {
    let silent = server::connection_timeout();
    let fired = |kind: &Kind| -> usize {
        (kind.body().weapons())
            .map(|weapon| silent.div_duration_f64(weapon.fire_cycle.least_interval()) as usize + 1)
            .sum()
    };
    let most = kinds.iter().map(fired).max();
    server::most_players() * most.expect("a game without tanks does not load")
}

/// Bounded hold of announcements awaiting the interpolation cursor.
#[derive(Debug)]
pub(super) struct CursorQueue<T> {
    held: VecDeque<(Moment, T)>,
    capacity: usize,
}

impl<T> CursorQueue<T> {
    pub(super) fn holding(capacity: usize) -> Self {
        Self {
            held: VecDeque::new(),
            capacity,
        }
    }

    /// Hold one announcement. Returns the oldest entry evicted when the bound is hit.
    pub(super) fn hold(&mut self, at: Moment, payload: T) -> Option<T> {
        self.held.push_back((at, payload));
        let evicted = (self.held.len() > self.capacity).then(|| self.held.pop_front());
        evicted.flatten().map(|(_, payload)| payload)
    }

    /// Release every announcement whose moment the cursor has crossed, in the order of their
    /// moments (arrival order between equals — the sort is stable). Everything else stays held,
    /// however long the cursor stalls.
    pub(super) fn release(&mut self, cursor_tick: Tick, overstep: f64) -> Vec<T> {
        if self.held.is_empty() {
            return Vec::new();
        }
        let mut due = Vec::new();
        let mut kept = VecDeque::with_capacity(self.held.len());
        for (at, payload) in self.held.drain(..) {
            if crossed(at, cursor_tick, overstep) {
                due.push((at, payload));
            } else {
                kept.push_back((at, payload));
            }
        }
        self.held = kept;
        due.sort_by_key(|&((tick, into), _)| (tick - cursor_tick, into));
        due.into_iter().map(|(_, payload)| payload).collect()
    }

    pub(super) fn clear(&mut self) {
        self.held.clear();
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.held.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(tick: u32) -> Moment {
        (Tick(tick), StepPart::default())
    }

    /// An announcement ahead of the cursor holds, and releases exactly at the crossing of its
    /// moment, the part of the step included. Weakening `crossed` to `<`, adding any margin,
    /// releasing unconditionally or by the tick alone reds one of the asserts.
    #[test]
    fn an_announcement_ahead_of_the_cursor_releases_exactly_at_the_crossing() {
        let mut queue = CursorQueue::holding(16);
        for (moment, short, crossing) in [
            (at(100), [(98, 0.5), (99, 0.999)], 0.0),
            ((Tick(100), StepPart::HALF), [(100, 0.0), (100, 0.499)], 0.5),
        ] {
            queue.hold(moment, "shot");
            for (tick, overstep) in short {
                assert!(queue.release(Tick(tick), overstep).is_empty(), "{overstep}");
            }
            assert_eq!(queue.release(Tick(100), crossing), ["shot"]);
            assert_eq!(queue.len(), 0);
        }

        // Already behind the cursor, an announcement releases on the first drain — the late-join /
        // long-RTT case presents immediately.
        queue.hold(at(50), "late");
        assert_eq!(queue.release(Tick(60), 0.25), ["late"]);
    }

    /// A STALLED CURSOR HOLDS, NEVER DROPS: a thousand drains at the same reading release nothing
    /// and lose nothing. Any time-based expiry in the queue reds this.
    #[test]
    fn a_stalled_cursor_holds_and_never_drops() {
        let mut queue = CursorQueue::holding(16);
        queue.hold(at(500), "stalled");
        for _ in 0..1_000 {
            assert!(queue.release(Tick(490), 0.7).is_empty());
        }
        assert_eq!(queue.len(), 1, "the stall must not evict");
        assert_eq!(queue.release(Tick(500), 0.1), ["stalled"]);
    }

    /// A drain releases in the order the rounds left, arrival order between equals (the wire's
    /// unordered channels can deliver a later round first). An unstable sort, plain arrival order or
    /// an order by the tick alone reds this.
    #[test]
    fn a_release_is_in_the_order_the_rounds_left() {
        let mut queue = CursorQueue::holding(16);
        for (moment, payload) in [
            (at(12), "a"),
            ((Tick(10), StepPart::HALF), "b"),
            (at(12), "c"),
            (at(10), "d"),
            (at(11), "e"),
        ] {
            queue.hold(moment, payload);
        }
        assert_eq!(queue.release(Tick(12), 0.0), ["d", "b", "e", "a", "c"]);
    }

    /// The capacity bound evicts the OLDEST held entry and nothing else — memory stays bounded
    /// under a stall without any entry expiring by time.
    #[test]
    fn capacity_evicts_the_oldest_entry_only() {
        let mut queue = CursorQueue::holding(3);
        for index in 0..3 {
            assert!(queue.hold(at(1_000 + index), index).is_none());
        }
        assert_eq!(queue.hold(at(9_999), 3), Some(0), "the oldest entry evicts");
        assert_eq!(queue.len(), 3);
    }
}
