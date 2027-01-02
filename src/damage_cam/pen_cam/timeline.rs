//! Presentation time: the corner's clock over one record ([`Pace`]), its easing curves, the rule for a record that
//! arrives while another shows ([`Lineup`]) and the verdicts' colours. Pure functions of a clock, so that a scrub or a
//! replay lands on the same picture. The durations are tastes, `hit.clock` in `assets/ui/tank_viewer.ron`. The
//! game's damage model, game state only.

use bevy::curve::cubic_splines::CubicSegment;
use bevy::prelude::*;

use super::plan::{BoxPlan, Plan, Way};
use crate::damage_cam::ShotVerdict;
use crate::tank_viewer::{HitClock, hit_look};

pub(super) fn clock() -> &'static HitClock {
    &hit_look().clock
}

/// When what happens in a record happens in the corner, seconds since it opened. The record's own motion plays slowed, all of
/// it by one rate.
pub(super) struct Pace {
    /// The round's contact, the record's time 0.
    pub(super) contact: f32,
    /// Corner seconds in a second of the record.
    pub(super) rate: f32,
    /// When each of the plan's boxes begins to turn to what the shot left of it; `None` of one it took nothing from. In the
    /// record's order, and those that go out of action apart from one another.
    pub(super) turns: Vec<Option<f32>>,
    /// When the end result stands.
    pub(super) hold: f32,
    /// When the corner closes.
    pub(super) long: f32,
    /// Of a picture that stands still: how far along the line the round is in it (m).
    pub(super) still: Option<f32>,
}

impl Pace {
    /// Resolution, seconds: nothing that fades shows after so long.
    pub(super) const LONG_PAST: f32 = 1e3;

    /// The clock waits for the round and for what loses HP, never for debris that reaches nothing.
    pub(super) fn of(plan: &Plan) -> Self {
        /// Resolution, record seconds: a round that left is followed so long past the last thing it met, and a
        /// burst so long past its time.
        const PAST: (f32, f32) = (0.003, 0.002);
        let look = clock();
        let (of_cut, of_others) = &look.lead_s;
        let lead = if matches!(plan.way, Way::Cut { .. }) {
            of_cut
        } else {
            of_others
        };
        let contact = look.open_s.0.0 + lead.0.0;
        let (line, struck) = (&plan.line, plan.boxes.iter().filter(|b| b.struck()));
        let gone = match plan.left_arc {
            None => line.time_at(line.length()),
            Some(left) => {
                let met = line.arc.iter().zip(&line.times);
                let met = met
                    .filter(|&(&arc, _)| arc <= left + 1e-3)
                    .map(|(_, &time)| time);
                let last = met
                    .max_by(f32::total_cmp)
                    .expect("the line begins before it leaves");
                line.time_at(plan.end_arc).min(last + PAST.0)
            }
        };
        let ends = struck
            .filter_map(|b| b.reached_at)
            .chain(plan.burst.iter().map(|burst| burst.t + PAST.1))
            .fold(gone, f32::max);
        let slowed = look.slowed.0.0;
        let rate = if ends * slowed > look.longest_s.0.0 {
            look.longest_s.0.0 / ends
        } else {
            slowed
        };
        let (turns, last) = turns(plan, |t| contact + t * rate);
        let fill = look.fill_s.0.0;
        let told = match plan.way {
            Way::Bounce { .. } => look.bounce_s.0.0,
            _ => ends.max(0.0) * rate + fill,
        };
        let hold = last.map_or(contact + told, |last| (contact + told).max(last + fill));
        let least = look.least_s.of(plan.verdict).0.0;
        Self {
            contact,
            rate,
            turns,
            hold,
            long: least.max(hold + look.stands_s.0.0 + look.close_s.0.0),
            still: None,
        }
    }

    /// Of a picture that stands still at the end of it all ([`Self::long`]): what flew is where it ended, and what was hot
    /// is cold. A round that came off a plate stands a little past it.
    pub(super) fn still(plan: &Plan) -> Self {
        let past = hit_look().way.stands_past_m.0.0;
        Self {
            contact: 0.0,
            rate: 1.0,
            turns: (plan.boxes.iter())
                .map(|b| b.struck().then_some(0.0))
                .collect(),
            hold: 0.0,
            long: Self::LONG_PAST,
            still: Some(match plan.way {
                Way::Bounce { turn } | Way::Angle { turn, .. } => plan.end_arc.min(turn + past),
                _ => plan.end_arc,
            }),
        }
    }

    /// The record's time at corner time `c`.
    pub(super) fn record(&self, c: f32) -> f32 {
        (c - self.contact) / self.rate
    }

    /// The corner's time at record time `t`.
    pub(super) fn corner(&self, t: f32) -> f32 {
        self.contact + t * self.rate
    }

    /// How much of the way from the whole tank to the hit the eye has gone at `c`.
    pub(super) fn push(c: f32, way: Way) -> f32 {
        let (of_cut, of_others) = &clock().push_s;
        let when = if matches!(way, Way::Cut { .. }) {
            of_cut
        } else {
            of_others
        };
        let Vec2 { x: from, y: span } = when.0.0;
        ease_glide(progress(c, from, span))
    }
}

/// When each box turns, by `corner` of the record's time, and when the last does that goes out of action.
fn turns(plan: &Plan, corner: impl Fn(f32) -> f32) -> (Vec<Option<f32>>, Option<f32>) {
    let mut turns = vec![None; plan.boxes.len()];
    let mut order: Vec<(f32, usize, &BoxPlan)> = (plan.boxes.iter().enumerate())
        .filter(|(_, b)| b.struck())
        .map(|(index, b)| (b.reached_at.unwrap_or(0.0), index, b))
        .collect();
    order.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut last: Option<f32> = None;
    for (t, index, b) in order {
        let mut at = corner(t);
        if b.put_out() {
            at = last.map_or(at, |last| at.max(last + clock().apart_s.0.0));
            last = Some(at);
        }
        turns[index] = Some(at);
    }
    (turns, last)
}

/// Entrances: emphasized decelerate.
pub fn ease_enter(x: f32) -> f32 {
    curve((0.05, 0.7), (0.1, 1.0), x)
}

/// Exits: emphasized accelerate.
pub fn ease_exit(x: f32) -> f32 {
    curve((0.3, 0.0), (0.8, 0.15), x)
}

/// A move from rest to rest: standard, both ends flat.
pub fn ease_standard(x: f32) -> f32 {
    curve((0.2, 0.0), (0.0, 1.0), x)
}

/// A move of the eye: slow to set out, and long to come to rest.
fn ease_glide(x: f32) -> f32 {
    curve((0.45, 0.0), (0.15, 1.0), x)
}

fn curve(p1: (f32, f32), p2: (f32, f32), x: f32) -> f32 {
    CubicSegment::new_bezier_easing(Vec2::from(p1), Vec2::from(p2)).ease(x.clamp(0.0, 1.0))
}

/// `(now − from) / span`, clamped to `0..=1`.
pub fn progress(now: f32, from: f32, span: f32) -> f32 {
    if span <= 0.0 {
        return if now >= from { 1.0 } else { 0.0 };
    }
    ((now - from) / span).clamp(0.0, 1.0)
}

/// The corner's presence at corner time `c` of a run lasting `duration`: opacity and scale.
/// Opens 0 → 1 and grows to its size, closes 1 → 0 at its end.
pub fn presence(c: f32, duration: f32) -> (f32, f32) {
    let small = hit_look().frame.opens_from.0.0;
    if c < 0.0 || c > duration {
        return (0.0, small);
    }
    let open = ease_enter(progress(c, 0.0, clock().open_s.0.0));
    let closes = clock().close_s.0.0;
    let close = ease_exit(progress(c, duration - closes, closes));
    let opacity = open * (1.0 - close);
    (opacity, small.lerp(1.0, open))
}

/// The replacement rule on a running clock: records arrive, each to open at its own time, and
/// [`Self::advance`] starts their turns as the clock reaches them. A record whose time comes while
/// the current turn is inside its own first moment (`own_s`) waits until that minimum is out, displacing
/// any record already waiting; otherwise it starts at its own time. Never more than one turn is
/// current. [`turns`] is this rule over a whole run.
#[derive(Clone, Debug)]
pub struct Lineup<T> {
    /// Records not yet due, ascending by the time each opens at.
    arriving: Vec<(T, f32)>,
    waiting: Option<T>,
    /// The current turn's record and start; it stays current after its own end until another
    /// starts or [`Self::clear`].
    current: Option<(T, f32)>,
}

impl<T> Default for Lineup<T> {
    fn default() -> Self {
        Self {
            arriving: Vec::new(),
            waiting: None,
            current: None,
        }
    }
}

impl<T> Lineup<T> {
    /// `record` opens at `at` (clock seconds), by the rule.
    pub fn arrive(&mut self, record: T, at: f32) {
        let index = self.arriving.partition_point(|(_, due)| *due <= at);
        self.arriving.insert(index, (record, at));
    }

    /// Run the rule up to `now`, calling `started` with each turn that starts on the way and its
    /// start, in order.
    pub fn advance(&mut self, now: f32, mut started: impl FnMut(&T, f32)) {
        loop {
            let due = self
                .arriving
                .first()
                .map(|(_, at)| *at)
                .filter(|at| *at <= now);
            let before = due.unwrap_or(now);
            if let Some((_, start)) = &self.current
                && self.waiting.is_some()
            {
                let free = start + clock().own_s.0.0;
                if free <= before
                    && let Some(record) = self.waiting.take()
                {
                    started(&record, free);
                    self.current = Some((record, free));
                }
            }
            let Some(at) = due else {
                return;
            };
            let (record, _) = self.arriving.remove(0);
            match &self.current {
                Some((_, start)) if at < start + clock().own_s.0.0 => self.waiting = Some(record),
                _ => {
                    started(&record, at);
                    self.current = Some((record, at));
                }
            }
        }
    }

    /// The current turn's record and start.
    pub fn current(&self) -> Option<(&T, f32)> {
        self.current
            .as_ref()
            .map(|(record, start)| (record, *start))
    }

    /// Whether a record is still to start: due later, or waiting on the current turn's minimum.
    pub fn pending(&self) -> bool {
        self.waiting.is_some() || !self.arriving.is_empty()
    }

    /// Every record it holds.
    #[cfg(test)]
    pub fn all(&self) -> impl Iterator<Item = &T> {
        let arriving = self.arriving.iter().map(|(record, _)| record);
        (arriving.chain(&self.waiting)).chain(self.current().map(|(record, _)| record))
    }

    /// Hold the current turn's start at `now` or later: one that is not told yet waits.
    pub fn hold_until(&mut self, now: f32) {
        if let Some((_, start)) = &mut self.current {
            *start = start.max(now);
        }
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

/// A turn's look at corner time `c` of `duration`: opacity, scale and, while it replaces a turn
/// that is still open, the replaced turn's opacity in the crossfade. A replacement keeps the frame
/// open and crossfades its content; any other turn opens and closes by
/// [`presence`].
pub fn turn_presence(c: f32, duration: f32, replacing: bool) -> (f32, f32, Option<f32>) {
    if replacing && (0.0..clock().open_s.0.0).contains(&c) {
        return (
            1.0,
            1.0,
            Some(1.0 - progress(c, 0.0, clock().crossfade_s.0.0)),
        );
    }
    let (opacity, scale) = presence(c, duration);
    (opacity, scale, None)
}

/// The verdict colours (`ux-spec.md` §4): CIEDE2000 ≥ 24 between every pair under normal, protan,
/// deutan and tritan vision (DERIVED, Machado 2009 at severity 1.0). Damaged, the fourth verdict
/// the spec predates, is a dark raspberry chosen by the same test: 25.9 from its nearest neighbour
/// (DERIVED, tritan), lightness separating it from the other three.
pub fn verdict_color(verdict: ShotVerdict) -> Color {
    match verdict {
        ShotVerdict::Penetration => Color::srgb_u8(0xF5, 0x90, 0x3D),
        ShotVerdict::NonPen => Color::srgb_u8(0x4F, 0xA3, 0xE0),
        ShotVerdict::Ricochet => Color::srgb_u8(0xED, 0xE6, 0xD6),
        ShotVerdict::Damaged => Color::srgb_u8(0xA8, 0x32, 0x5F),
    }
}

#[cfg(test)]
mod tests {
    use super::super::plan::tests::Library;
    use super::*;

    /// One record's turn in the corner: shown from `start` (run seconds) until the next turn's start
    /// or its own end.
    #[derive(Clone, Copy, Debug, PartialEq)]
    struct Turn {
        /// Index of the record among the run's arrivals.
        record: usize,
        start: f32,
    }

    /// The corner's turns for records arriving at `arrivals` (run seconds, ascending): the newest
    /// record wins once the current one has shown its own moment; one that arrives sooner waits until
    /// then, and only the latest waiting record is kept ([`Lineup`]).
    fn turns(arrivals: &[f32]) -> Vec<Turn> {
        let mut lineup = Lineup::default();
        for (record, &at) in arrivals.iter().enumerate() {
            lineup.arrive(record, at);
        }
        let mut out = Vec::new();
        lineup.advance(f32::INFINITY, |&record, start| {
            out.push(Turn { record, start });
        });
        out
    }

    /// One behind the first by more than its own moment replaces it on arrival; one inside that moment waits it
    /// out; of two inside it only the latest shows; one arriving long after starts on arrival.
    #[test]
    fn the_newest_record_replaces_after_the_minimum() {
        let own = clock().own_s.0.0;
        let turn = |record, start| Turn { record, start };
        let cases = [
            (vec![1.0, 1.1 + own], vec![turn(0, 1.0), turn(1, 1.1 + own)]),
            (
                vec![1.0, 1.0 + 0.5 * own],
                vec![turn(0, 1.0), turn(1, 1.0 + own)],
            ),
            (
                vec![1.0, 1.0 + 0.3 * own, 1.0 + 0.7 * own],
                vec![turn(0, 1.0), turn(2, 1.0 + own)],
            ),
            (vec![1.0, 9.0], vec![turn(0, 1.0), turn(1, 9.0)]),
        ];
        for (arrivals, shown) in cases {
            assert_eq!(turns(&arrivals), shown, "records at {arrivals:?}");
        }
        assert!(turns(&[]).is_empty());
    }

    /// On a live clock the rule starts the same turns as over the whole run, a record arriving
    /// before its time is not shown early, and a held start waits for the stage.
    #[test]
    fn the_running_lineup_is_the_rule() {
        let arrivals = [1.0, 1.2, 1.4, 3.0, 3.3, 9.0];
        let mut lineup = Lineup::default();
        let mut live = Vec::new();
        let mut fed = 0;
        for frame in 0..400 {
            let now = frame as f32 / 30.0;
            while fed < arrivals.len() && arrivals[fed] <= now + 0.2 {
                lineup.arrive(fed, arrivals[fed]);
                fed += 1;
            }
            lineup.advance(now, |&record, start| live.push(Turn { record, start }));
            if let Some((_, start)) = lineup.current() {
                assert!(start <= now + 1e-6);
            }
        }
        assert_eq!(live, turns(&arrivals));
        let mut held = Lineup::default();
        held.arrive(0, 1.0);
        held.advance(1.0, |_, _| {});
        held.hold_until(1.5);
        assert_eq!(held.current().map(|(_, start)| start), Some(1.5));
        assert!(!held.pending());
    }

    /// The corner takes no longer than the record's motion may take, the turns of what goes out of action one after another, and
    /// the end result's stand, whatever the record. What a shot took HP from has turned by then, no two
    /// that went out of action at once.
    #[test]
    fn the_corner_closes_in_its_time_for_every_record() {
        let look = clock();
        for record in &Library::load().records {
            let (plan, stem) = (&record.plan, &record.stem);
            let pace = Pace::of(plan);
            let out: Vec<f32> = (plan.boxes.iter().zip(&pace.turns))
                .filter(|(b, _)| b.put_out())
                .map(|(_, turn)| turn.expect("what goes out of action turns"))
                .collect();
            let (fill, longest) = (look.fill_s.0.0, look.longest_s.0.0);
            let told = pace.contact + longest + out.len() as f32 * look.apart_s.0.0 + fill;
            let bounced = pace.contact + look.bounce_s.0.0;
            let end = told.max(bounced) + look.stands_s.0.0 + look.close_s.0.0;
            let most = end.max(look.least_s.of(plan.verdict).0.0);
            assert!(
                pace.long <= most + 1e-3,
                "{stem}: {} s of {most} s",
                pace.long
            );
            assert!(
                pace.hold <= pace.long - look.close_s.0.0,
                "{stem} closes unread"
            );
            for (b, turn) in plan.boxes.iter().zip(&pace.turns) {
                assert_eq!(turn.is_some(), b.struck(), "{stem}: {}", b.name);
                let is_told = turn.is_none_or(|turn| turn + fill <= pace.hold + 1e-3);
                assert!(is_told, "{stem}: {} turns after the end", b.name);
            }
            let mut order = out;
            order.sort_by(f32::total_cmp);
            let least = order.windows(2).map(|pair| pair[1] - pair[0]);
            let least = least.fold(f32::INFINITY, f32::min);
            assert!(least >= look.apart_s.0.0 - 1e-3, "{stem}: {least} s apart");
        }
    }
}
