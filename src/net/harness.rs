//! The scripted session and the shared `SPIKE_*` environment parser.
//! Subject: the game's scripted inputs and damage-model instruments, game state only.
//!
//! A scripted session has one input: the RON file `OVERMATCH_HARNESS=<script>.ron` names, one
//! [`Script`], whose struct docs are the grammar's one home. On a client it selects the scripted
//! client (`net::client::run`: GPU-less unless `OVERMATCH_WINDOW` names a window,
//! `crate::run_window`), which plays the script against the server and exits once it has; the
//! dedicated server reads the same variable for [`Script::spawn_poses`] and, under
//! [`Script::server_drives`], plays the drive itself. `scripts/harness/idle.ron` is a worked
//! script, checked by a test.
//!
//! The other levers stay variables. Flags accept `1/true/on/yes` or `0/false/off/no/empty`,
//! case-insensitively. Text levers treat empty, zero, false and off as disabled. Numbers preserve
//! zero; malformed numbers, unknown flag words and non-UTF-8 values refuse startup.
//!
//! | Variable / flag | Kind and default | Effect |
//! |---|---|---|
//! | `OVERMATCH_BOT` | count; off | Server: that many ownerless bot tanks, circling and firing, or driven by a [`Script::server_drives`] script. |
//! | `OVERMATCH_HARNESS` | path; off | The scripted session ([`Script`]). |
//! | `OVERMATCH_SERVER_BIND` | IPv4; every interface | Server: bind the UDP socket to this address only. |
//! | `OVERMATCH_SERVER_STATS_S` | positive seconds; unset is off | Server: one `server_stats {json}` line on stdout per period (`net::server_stats`). |
//! | `SPIKE_BURST_MS` | milliseconds; `0` | Periodic receive stall: every burst-window packet delivers at the window's end. |
//! | `SPIKE_BURST_PERIOD_S` | seconds; `0` | Burst recurrence period; both burst values set activates the seeded conditioner. |
//! | `SPIKE_COST_TRACE` | path; off | Role-qualified fixed-tick cost JSONL. |
//! | `SPIKE_WORKLOAD_READY` | path; off | Runner start file; scripts and cost warmup wait for every input slot. |
//! | `SPIKE_COST_WARMUP_S` | seconds; `6` | Played ticks skipped before recording, from combat release. |
//! | `SPIKE_FRAME_COST` | path; off | Role-qualified raw per-frame wall-clock JSONL (client). |
//! | `SPIKE_JITTER_MS` | milliseconds; `0` | Receive-conditioner jitter. |
//! | `SPIKE_JITTER_SEED` | `u64`; off | Make active receive jitter reproducible by packet index. |
//! | `SPIKE_LATENCY_MS` | milliseconds; `0` | Receive-conditioner latency. |
//! | `SPIKE_RENDER_COST` | path; off | Role-qualified per-render-pass CPU/GPU-time JSONL (client). |
//! | `SPIKE_SHOT_TRACE` | path; off | Role-qualified shot-lifecycle JSONL. |
//! | `SPIKE_TRACE` | path; off | Role-qualified jitter/divergence JSONL. |
//! | `SPIKE_TRACE_SIM_FIELDS` | flag; off | Add raw sim fields to trace tick rows. |
//!
//! Seeded jitter is active only when latency and jitter are both nonzero. For example,
//! `SPIKE_LATENCY_MS=80 SPIKE_JITTER_MS=10 SPIKE_JITTER_SEED=1` gives every received packet the
//! same deterministic delay offset on every run with the same packet sequence. The seed controls
//! only those offsets: it is not simulation state and does not enter messages, replication, or the
//! protocol fingerprint. Without `SPIKE_JITTER_SEED`, the client keeps Lightyear's stock unseeded
//! receive conditioner.
//!
//! The burst pair (`SPIKE_BURST_MS=60 SPIKE_BURST_PERIOD_S=0.52`) reproduces the
//! MEASURED field signature recorded in commit `6a9b80ee`: 60 ms stalls every ~33 ticks at
//! 64 Hz (about 0.52 s), read by a ping EWMA as ~3 ms jitter. It activates
//! the seeded conditioner on its own; latency, jitter and seed default to zero.

use core::time::Duration;
use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use bevy::prelude::*;
use lightyear::core::time::Instant;
use lightyear::link::RecvPayload;
use lightyear::prelude::{Link, LocalTimeline};
use serde::Deserialize;

use super::battle::BattleState;
use crate::aim::laying::ScriptedLay;
use crate::battle_mode::Lineup;
use crate::command::{AimIntent, ParsedTankCommand, TankCommand};
use crate::kind::Kind;

/// Parse authored seconds once; all downstream script arithmetic holds tick spans.
fn seconds<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<u32, D::Error> {
    let value = f64::deserialize(deserializer)?;
    crate::sim_tick::TickSpan::from_secs(value)
        .map(crate::sim_tick::TickSpan::raw)
        .map_err(serde::de::Error::custom)
}

fn optional_seconds<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<u32>, D::Error> {
    let value = Option::<f64>::deserialize(deserializer)?;
    value
        .map(crate::sim_tick::TickSpan::from_secs)
        .transpose()
        .map(|span| span.map(crate::sim_tick::TickSpan::raw))
        .map_err(serde::de::Error::custom)
}

fn fire_spacing<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<std::num::NonZeroU32, D::Error> {
    std::num::NonZeroU32::new(seconds(deserializer)?)
        .filter(|ticks| ticks.get() >= 2)
        .ok_or_else(|| {
            serde::de::Error::custom(
                "fire_interval: an Every spacing is two ticks or more; EveryTick clicks at each readiness",
            )
        })
}

/// Primary-click demand: poll readiness each tick, or space clicks in seconds, two ticks or more
/// apart. A primary that never clicks is `Fire(primary: false)`.
#[derive(Deserialize, Debug, Clone, Copy, PartialEq)]
pub(crate) enum FireInterval {
    EveryTick,
    Every(#[serde(deserialize_with = "fire_spacing")] std::num::NonZeroU32),
}

impl FireInterval {
    fn ticks(self) -> u32 {
        match self {
            Self::EveryTick => 1,
            Self::Every(ticks) => ticks.get(),
        }
    }
}

impl Default for FireInterval {
    fn default() -> Self {
        Self::Every(
            std::num::NonZeroU32::new(crate::sim_tick::seconds(4)).expect("four seconds has ticks"),
        )
    }
}

/// A scripted run must explicitly choose full throttle or a held speed in metres per second.
#[derive(Deserialize, Debug, Clone, Copy, PartialEq)]
pub(crate) enum DriveSpeed {
    Full,
    Hold(f32),
}

/// The variable that names the script file.
const VARIABLE: &str = "OVERMATCH_HARNESS";

/// A scripted session, read from the file [`VARIABLE`] names. Every field but a client's
/// [`Script::tank`] is optional; a missing file, a RON or serde error, an unknown field or a value
/// outside its field's domain fails the boot naming the file and the field (ADR-0011). Optional
/// fields may be written bare (`duration_s: 4`) or as `Some(…)`. The client ignores
/// [`Script::spawn_poses`] and [`Script::server_drives`]; the server reads those two and, when it
/// drives, `drive`, `aim` and `range_m`.
#[derive(Deserialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields, default)]
pub(crate) struct Script {
    /// The tank a client brings, by its kind's name ([`crate::garage::Garage::stated`]). A client's
    /// script without one is refused; the server's clients bring their own.
    pub(crate) tank: Option<String>,
    /// Run length in released combat ticks; tick zero is the input slot's first released tick.
    /// The client exits once it has played them.
    /// Default 10 s, or 20 s on the [`Drive::Straight`] course.
    #[serde(rename = "duration_s", deserialize_with = "optional_seconds")]
    pub(crate) ticks: Option<u32>,
    /// What the tank does ([`Drive`]). Default [`Drive::Arc`].
    pub(crate) drive: Drive,
    /// The point every servo aims at ([`Aim`]), from tick 0, before [`Self::range_m`] raises it.
    pub(crate) aim: Aim,
    /// The range the aim is raised for (`aim::laying::ScriptedLay`), metres; positive, and within
    /// the range table of every tank the script aims ([`Self::admit_range`]). Default 800. A close
    /// armour target wants a small one, so the rounds shoot flat into the plate.
    pub(crate) range_m: f32,
    /// The tick of the one primary click of [`Drive::Arc`] and [`Drive::Straight`], and the
    /// earliest click of a [`Drive::Fire`] primary. Default 5 s, inside either course's drive.
    #[serde(rename = "fire_at_s", deserialize_with = "seconds")]
    pub(crate) fire_tick: u32,
    /// Minimum spacing between a [`Drive::Fire`] primary's clicks. Default four seconds.
    pub(crate) fire_interval: FireInterval,
    /// Exclusive end of a Fire workload's triggers; later ticks keep aiming with no demand.
    /// Shot runners use this quiet part of the capture to observe delivery and cursor playback.
    #[serde(rename = "fire_until_s", deserialize_with = "optional_seconds")]
    pub(crate) fire_until: Option<u32>,
    /// The server's spawned tanks start at these points and turns instead of map points
    /// ([`SpawnPose`]): the link in lane `k` takes pose `k`, and each lane past the list stands
    /// one lane step further about the last pose, so one pose serves any number of tanks. Under
    /// [`Self::server_drives`] the `OVERMATCH_BOT` bots take the last poses instead
    /// ([`ScriptedBotPoses`]).
    pub(crate) spawn_poses: Vec<SpawnPose>,
    /// Every spawn pose's point moved by this horizontal offset, m, `(x, z)` ([`Self::poses`]);
    /// default none: another trajectory of a [`Self::server_drives`] workload
    /// (`scripts/aws/drive_price.py`, `nudges_m`). Refused when a player could see it (as long as
    /// [`super::contact_census::VISIBLE_MOTION_M`] or more: another workload) and when it moves no
    /// spawn coordinate (the unnudged world again).
    #[serde(rename = "spawn_nudge_m")]
    pub(crate) spawn_nudge: (f32, f32),
    /// The server plays `drive` and `aim` on every tank itself ([`drive_from_server`]): on a
    /// player's, in place of that link's command, and on each `OVERMATCH_BOT` bot, which has no
    /// brain of its own. Tick `t`'s command is then a function of the tick count and the server's
    /// own state, where a client's arrives when its link delivers it and holds a speed it read
    /// some ticks late. Two runs of one script on one build then step
    /// one world; a client-driven pair does not (`.agents/scratch/hosted-reprice-2026-11-30.md`).
    /// Wants a pose per tank and a drive that never fires. Default false.
    pub(crate) server_drives: bool,
    /// [`Drive::Arc`]'s ticks at full throttle after the lead. This field, [`Self::arc_steer`] and
    /// [`Self::straight_ticks`] belong to their courses, not to the grammar: no script sets them.
    #[serde(skip)]
    pub(crate) arc_ticks: u32,
    /// [`Drive::Arc`]'s steer while it drives.
    #[serde(skip)]
    pub(crate) arc_steer: f32,
    /// [`Drive::Straight`]'s ticks at full throttle after the lead.
    #[serde(skip)]
    pub(crate) straight_ticks: u32,
}

impl Default for Script {
    fn default() -> Self {
        Self {
            tank: None,
            ticks: None,
            drive: Drive::Arc,
            aim: Aim::default(),
            range_m: 800.0,
            fire_tick: crate::sim_tick::seconds(5),
            fire_interval: FireInterval::default(),
            fire_until: None,
            spawn_poses: Vec::new(),
            spawn_nudge: (0.0, 0.0),
            server_drives: false,
            arc_ticks: crate::sim_tick::seconds(4),
            arc_steer: 0.3,
            straight_ticks: crate::sim_tick::seconds(15),
        }
    }
}

/// What the scripted tank does. One enum, so two workloads cannot both be asked for.
#[derive(Deserialize, Debug, Clone, Copy, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub(crate) enum Drive {
    /// The default, exercising the real sim: 4 s idle (the rig binds, the hull comes to rest on
    /// the belt; [`RUN_LEAD`]), 4 s at full throttle with steer 0.3 (belt forces and skid steer),
    /// then coast to the script's end; one primary click at `fire_tick` (fire, recoil, reload).
    #[default]
    Arc,
    /// The same lead, then dead straight at full throttle for 15 s: from spawn it crosses the speed
    /// bump (z≈−70) and the washboard (z≈−82…−90) on the spawn axis, which the arc never leaves the
    /// flat pad for. One primary click at `fire_tick`.
    Straight,
    /// Operator-duration run along its line ([`Line`]), used by the tracked ram recipe. Never fires.
    /// With `hold_m_s: Hold(speed)` holds that speed over the run; `Full` demands full throttle. A
    /// held demand falls from full to none across [`HOLD_BAND_M_S`] under it, read from the hull's replicated speed, so a hull a wall
    /// slows is driven back up to it as a player holding that speed would.
    Ram {
        /// Omit for throttle until the session ends.
        #[serde(default, rename = "throttle_s", deserialize_with = "optional_seconds")]
        throttle_ticks: Option<u32>,
        hold_m_s: DriveSpeed,
    },
    /// The same run, then the service brake until the hull runs forward no more, then no demand: the
    /// tank parks where the run ended (`scripts/aws/drive/`). Zero demand alone parks only a
    /// tank released under first gear's idle speed (`track::transmission`); a faster one keeps
    /// rolling in gear. `hold_m_s` holds the run's speed as [`Drive::Ram`]'s does. Never fires.
    Park {
        #[serde(rename = "throttle_s", deserialize_with = "seconds")]
        throttle_ticks: u32,
        hold_m_s: DriveSpeed,
    },
    /// The same lead, then out and back along its line ([`Line`]) to the script's end, holding
    /// `hold_m_s` as [`Drive::Ram`] does: forward until the hull stands `reach_m` from where the lead
    /// left it, in reverse until it is back there ([`SHUTTLE_ARRIVAL_M`]), and again, so the hull passes over the same ground
    /// on every leg, as a tank working back and forth through a breach does
    /// (`scripts/aws/drive/`). Legs turn on the authority's place, never on time: reverse
    /// gears are slower than forward ones, and timed legs walk the hull forward. A return leg
    /// opens on a forward hull, so its demand first stops the hull and then drives it backward,
    /// as a player holding reverse sees. A hull turned off its line's heading by more than
    /// [`SHUTTLE_TURN_BACK`] is turned back in place, steer alone, until it faces along its line
    /// again: whatever turned it, its legs then lie along its line, not across it. A hull lost from
    /// its return ([`Leg::Back`]) is held to the drive's end. Never fires.
    Shuttle { reach_m: f32, hold_m_s: f32 },
    /// Never drive, never fire: the tank sits on whatever contact it settled onto (with
    /// `spawn_poses`, a chosen patch of ground), with no drive input perturbing it.
    Idle,
    /// The same lead, then a neutral turn to the script's end: no throttle, `steer` in `-1..=1`
    /// and nonzero. Never fires. A remote hull turning under a turret that holds a [`Aim::World`]
    /// bearing is the capture `scripts/shot/run-turret-cursor.py` records.
    Pivot { steer: f32 },
    /// Stationary fire, so the only difference from [`Drive::Idle`] is the fire itself: hold the
    /// secondary trigger from a ~3 s warmup to the end, and click the primary from `fire_tick`,
    /// at least `fire_interval` apart, each time the own tank's primary reads ready, as a player
    /// waits for READY: a click waits until the previous one's answer has shown the weapon
    /// unready and its load has finished. At least one of the two triggers.
    Fire {
        #[serde(default)]
        primary: bool,
        #[serde(default)]
        secondary: bool,
    },
}

/// Where the scripted servos aim, in hull-local metres.
#[derive(Deserialize, Debug, Clone, Copy, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) enum Aim {
    /// Chase this point, finite. Default `(200, 0, -800)`: downrange into open ground (the common
    /// spray case); at a stationary target's hull the rounds strike armour instead.
    Point((f32, f32, f32)),
    /// Sweep a hull-level point `radius_m` out around the tank at `rate_rad_s`, from dead ahead
    /// and positive to the right, recommitted every tick, as a player scanning with the mouse
    /// does. The radius is positive and inside the derived `AIM_LIMIT` envelope; the rate is
    /// nonzero and at most half a turn per tick.
    Sweep { radius_m: f32, rate_rad_s: f32 },
    /// Chase this world point, finite: the turret holds its bearing while the hull turns.
    World((f32, f32, f32)),
}

impl Default for Aim {
    fn default() -> Self {
        Self::Point((200.0, 0.0, -800.0))
    }
}

/// A spawn point and turn, checked and normalized once, at the script edge. The point is
/// horizontal (`at: (x, z)`), as every spawn definition is: the server sets the height under the
/// tank's stance at that turn (`terrain_grid::spawn_pos`) and refuses to start on a point where the
/// play area has no room for the tank.
#[derive(Deserialize, Debug, Clone, Copy, PartialEq)]
#[serde(try_from = "AuthoredSpawnPose")]
pub(crate) struct SpawnPose {
    at: Vec2,
    rot: Quat,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AuthoredSpawnPose {
    at: (f32, f32),
    rot: (f32, f32, f32, f32),
}

impl TryFrom<AuthoredSpawnPose> for SpawnPose {
    type Error = ScriptError;

    fn try_from(raw: AuthoredSpawnPose) -> Result<Self, Self::Error> {
        let at = Vec2::from(raw.at);
        let rot = Vec4::from(raw.rot);
        if !at.is_finite() || !rot.is_finite() || rot.abs().max_element() == 0.0 {
            return Err(ScriptError::Invalid {
                field: "spawn_poses",
                problem: "use a finite point and a finite nonzero rotation",
            });
        }
        // Scaling before normalization avoids squared-length overflow and underflow, including
        // finite hand-entered quaternions with very large or very small magnitudes.
        let unit = (rot / rot.abs().max_element()).normalize();
        Ok(Self {
            at,
            rot: Quat::from_xyzw(unit.x, unit.y, unit.z, unit.w),
        })
    }
}

#[derive(Debug)]
pub(crate) enum ScriptError {
    Syntax(ron::error::SpannedError),
    ShuttleReach,
    /// [`Script::range_m`] is farther than `tank`'s range table goes.
    PastTable {
        range_m: f32,
        tank: String,
        reach_m: f32,
    },
    Invalid {
        field: &'static str,
        problem: &'static str,
    },
}
impl std::fmt::Display for ScriptError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Syntax(error) => write!(f, "{error}"),
            Self::ShuttleReach => write!(
                f,
                "drive.reach_m: a finite reach of more than {} metres",
                SHUTTLE_ARRIVAL_M + SHUTTLE_OVERSHOOT_M
            ),
            Self::PastTable {
                range_m,
                tank,
                reach_m,
            } => write!(
                f,
                "range_m: {range_m} is past the range table of {tank}, which ends with its sight's \
                 scale; use at most {} metres",
                reach_m.floor()
            ),
            Self::Invalid { field, problem } => write!(f, "{field}: {problem}"),
        }
    }
}
impl std::error::Error for ScriptError {}

#[derive(Debug)]
enum ScriptLoadError {
    Read(std::io::Error),
    Parse(ScriptError),
}
impl std::fmt::Display for ScriptLoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Read(error) => write!(f, "{error}"),
            Self::Parse(error) => write!(f, "{error}"),
        }
    }
}
impl std::error::Error for ScriptLoadError {}

impl Script {
    fn total_ticks(&self) -> u32 {
        // Resolution: default capture budgets: 20 s for the straight course's
        // 4 s lead + 15 s throttle + 1 s coast; otherwise 10 s covers the arc's
        // 4 s lead + 4 s throttle + 2 s coast (DERIVED). Runners author seconds.
        self.ticks.unwrap_or(if self.drive == Drive::Straight {
            crate::sim_tick::seconds(20)
        } else {
            crate::sim_tick::seconds(10)
        })
    }

    /// The script `text` holds, validated; the error names the field.
    pub(super) fn parse(text: &str) -> Result<Self, ScriptError> {
        let script: Self = ron::Options::default()
            .with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME)
            .from_str(text)
            .map_err(ScriptError::Syntax)?;
        script.validate()?;
        Ok(script)
    }

    /// Each spawn pose's point, moved by the nudge ([`Self::spawn_nudge`]), and its turn.
    fn poses(&self) -> Vec<(Vec2, Quat)> {
        let nudge = Vec2::from(self.spawn_nudge);
        (self.spawn_poses.iter())
            .map(|&SpawnPose { at, rot }| (at + nudge, rot))
            .collect()
    }

    /// Refuse a range past `kind`'s table, whose end would raise the aim too little for it.
    pub(crate) fn admit_range(&self, kind: &Kind) -> Result<(), ScriptError> {
        let reach_m = kind.body().views().gunner.main.reach();
        if self.range_m <= reach_m {
            return Ok(());
        }
        Err(ScriptError::PastTable {
            range_m: self.range_m,
            tank: kind.id().to_string(),
            reach_m,
        })
    }

    fn load(path: &Path) -> Result<Self, ScriptLoadError> {
        let text = std::fs::read_to_string(path).map_err(ScriptLoadError::Read)?;
        Self::parse(&text).map_err(ScriptLoadError::Parse)
    }

    fn validate(&self) -> Result<(), ScriptError> {
        if let Drive::Ram {
            throttle_ticks: Some(throttle_ticks),
            ..
        }
        | Drive::Park { throttle_ticks, .. } = self.drive
            && throttle_ticks == 0
        {
            return Err(ScriptError::Invalid {
                field: "drive.throttle_s",
                problem: "a duration of a tick or more",
            });
        }
        if let Drive::Ram {
            hold_m_s: DriveSpeed::Hold(hold),
            ..
        }
        | Drive::Park {
            hold_m_s: DriveSpeed::Hold(hold),
            ..
        } = self.drive
            && !(hold.is_finite() && hold > 0.0)
        {
            return Err(ScriptError::Invalid {
                field: "drive.hold_m_s",
                problem: "Full for full throttle, or Hold with a finite positive speed",
            });
        }
        if let Drive::Shuttle { reach_m, hold_m_s } = self.drive {
            if !(reach_m.is_finite() && reach_m > SHUTTLE_ARRIVAL_M + SHUTTLE_OVERSHOOT_M) {
                return Err(ScriptError::ShuttleReach);
            }
            if !(hold_m_s.is_finite() && hold_m_s > 0.0) {
                return Err(ScriptError::Invalid {
                    field: "drive.hold_m_s",
                    problem: "a finite positive speed to hold",
                });
            }
        }
        if matches!(self.drive, Drive::Shuttle { .. }) && !self.server_drives {
            return Err(ScriptError::Invalid {
                field: "drive",
                problem: "Shuttle reads authority positions, so only a server_drives: true script drives one",
            });
        }
        if let Drive::Fire {
            primary: false,
            secondary: false,
        } = self.drive
        {
            return Err(ScriptError::Invalid {
                field: "drive",
                problem: "a Fire workload fires the primary, the secondary or both",
            });
        }
        if let Some(until) = self.fire_until
            && (until >= self.total_ticks()
                || !match self.drive {
                    Drive::Fire { primary, secondary } => {
                        (primary && self.fire_tick < until)
                            || (secondary && until > FIRE_WARMUP + 1)
                    }
                    _ => false,
                })
        {
            return Err(ScriptError::Invalid {
                field: "fire_until_s",
                problem: "a Fire workload needs an end before ticks with at least one trigger demand",
            });
        }
        if let Drive::Pivot { steer } = self.drive
            && !(steer != 0.0 && (-1.0..=1.0).contains(&steer))
        {
            return Err(ScriptError::Invalid {
                field: "drive.steer",
                problem: "a nonzero steer demand within -1..=1",
            });
        }
        // `ScriptedLay::raised` turns the aim about the hull and keeps its distance from it, so that
        // distance, not the point's own axes, must fit the command's `AIM_LIMIT` box. A world point
        // can stand farther from the hull than from the world's origin by the hull's own place, and
        // the raised point farther from the origin by as much again.
        let raised_within = |point: (f32, f32, f32), hull_out: f32| {
            Vec3::from(point).length() + 2.0 * hull_out <= *crate::aim::AIM_LIMIT
        };
        match self.aim {
            Aim::Point(point) if !raised_within(point, 0.0) => {
                return Err(ScriptError::Invalid {
                    field: "aim",
                    problem: "use a finite point within AIM_LIMIT of the hull",
                });
            }
            Aim::World(point) if !raised_within(point, crate::world::VIEW_CAST_MAX_M) => {
                return Err(ScriptError::Invalid {
                    field: "aim",
                    problem: "use a finite point nearer the world's origin than AIM_LIMIT, less twice \
                              VIEW_CAST_MAX_M",
                });
            }
            Aim::Sweep { radius_m, .. }
                if !(radius_m > 0.0 && radius_m <= *crate::aim::AIM_LIMIT) =>
            {
                return Err(ScriptError::Invalid {
                    field: "aim.radius_m",
                    problem: "use a positive radius within the derived AIM_LIMIT",
                });
            }
            // At most half a turn per tick: a faster sweep aliases into a slower one turning the
            // other way. Within it the swept angle stays finite for every admitted tick
            // (|angle| <= π × u32::MAX), so no admitted sweep commands a non-finite aim.
            Aim::Sweep { rate_rad_s, .. }
                if !(rate_rad_s != 0.0
                    && rate_rad_s.abs()
                        <= std::f32::consts::PI / crate::sim_tick::SIM_STEP.dt()) =>
            {
                return Err(ScriptError::Invalid {
                    field: "aim.rate_rad_s",
                    problem: "use a nonzero rate of at most half a turn per tick",
                });
            }
            _ => {}
        }
        if !(self.range_m.is_finite() && self.range_m > 0.0) {
            return Err(ScriptError::Invalid {
                field: "range_m",
                problem: "use a finite positive range",
            });
        }
        let nudge = Vec2::from(self.spawn_nudge);
        if !nudge.is_finite() || nudge.length() >= super::contact_census::VISIBLE_MOTION_M {
            return Err(ScriptError::Invalid {
                field: "spawn_nudge_m",
                problem: "a finite offset shorter than the least displacement a player sees",
            });
        }
        if nudge != Vec2::ZERO
            && (self.poses().iter().zip(&self.spawn_poses)).all(|((at, _), pose)| *at == pose.at)
        {
            return Err(ScriptError::Invalid {
                field: "spawn_nudge_m",
                problem: "an offset that moves a spawn coordinate; one under every coordinate's float step steps the unnudged world",
            });
        }
        if self.server_drives
            && (self.spawn_poses.is_empty()
                || matches!(
                    self.drive,
                    Drive::Arc | Drive::Straight | Drive::Fire { .. }
                ))
        {
            return Err(ScriptError::Invalid {
                field: "server_drives",
                problem: "a spawn pose per tank and a drive that never fires",
            });
        }
        Ok(())
    }
}

/// This process's script, read once from the file [`VARIABLE`] names; `None` when it is unset.
///
/// An unreadable or invalid script refuses startup with its path and typed cause.
pub(crate) fn script() -> Option<&'static Script> {
    static SCRIPT: OnceLock<Option<Script>> = OnceLock::new();
    SCRIPT
        .get_or_init(|| {
            let path = PathBuf::from(std::env::var_os(VARIABLE)?);
            Some(Script::load(&path).unwrap_or_else(refuse_script))
        })
        .as_ref()
}

/// Refuse startup over this process's script, naming its file; `error` names the field.
pub(super) fn refuse_script<T>(error: impl std::fmt::Display) -> T {
    let path =
        std::env::var_os(VARIABLE).expect("a script is read from the file the variable names");
    refuse_start(format!(
        "{VARIABLE}={}: {error}",
        Path::new(&path).display()
    ))
}

/// The scripted client's state: a fixed-tick counter playing its [`Script`], then a clean exit once
/// the script has played out ([`simulate_watchdog`]).
#[derive(Resource)]
pub(crate) struct SimulateInput {
    pub(crate) ticks: u32,
    /// Script length — exit after this many ticks.
    pub(crate) total: u32,
    drive: Drive,
    /// The drive's ticks at full throttle after [`RUN_LEAD`], and its steer over them.
    throttle_ticks: Option<u32>,
    steer: f32,
    aim: Aim,
    range: f32,
    fire_tick: u32,
    fire_interval: FireInterval,
    fire_until: Option<u32>,
    /// [`Drive::Fire`]'s primary: the earliest tick of its next click, and whether the weapon has
    /// read unready since the previous one. The tick is wider than a script tick, so no admitted
    /// `fire_interval` wraps it.
    primary_next: u64,
    primary_cleared: bool,
    /// [`Drive::Park`] has seen its hull stopped, and demands nothing from then on.
    parked: bool,
    /// The line a [`Drive::Ram`], [`Drive::Park`] or [`Drive::Shuttle`] keeps; none before the lead's
    /// end has given the hull a place.
    line: Option<Line>,
    /// [`Drive::Shuttle`]'s leg; none before its line is laid.
    shuttle: Option<Shuttle>,
    clock: ScriptClock,
    start: crate::cost::WorkloadStart,
}

/// Resolution: four seconds of no demand before a run's throttle, so every recipe's
/// throttle opens on a hull at rest on its belt. On the recipes' spawns an undriven tank rests at
/// most 191 ticks after combat admission (MEASURED in dev builds, its last tick with the belt
/// sampled: the pile run-up 172, 189 and 191, the flat patch 174, the lane spawn 127), and tick
/// zero is released at least 27 ticks after admission (MEASURED 27 to 37 on the pile run-up, #383):
/// 164 ticks suffice there (DERIVED), and the rest covers a spawn that drops farther. A lead too
/// short opens the throttle on a rocking hull, whose rocking the Driver reads as load when it
/// chooses a launch gear; a longer one costs wall time only.
const RUN_LEAD: u32 = crate::sim_tick::seconds(4);

/// Resolution: arrival radius, m. A returning hull may drift off the initial line; asking it
/// to hit an exact point would prevent the next leg.
const SHUTTLE_ARRIVAL_M: f32 = 1.0;
/// Resolution: hysteresis margin, m: the recession from a return's nearest approach that ends it
/// ([`Leg::Back`]), so a hull rocking at that approach goes on returning.
const SHUTTLE_OVERSHOOT_M: f32 = 1.0;

/// Resolution: the yaw off its line's heading, radians, past which a shuttle turns its hull back.
/// Narrower, it stops the legs of a hull working its ground: E3's hall tank, working the hall's
/// loose pieces, stood 20.2 to 24.9° off its line at its 95th percentile over three local drives
/// (MEASURED, `.agents/scratch/e3-ruler-2026-12-04/yaw-off-line.txt`). Wider, a leg ends farther
/// off its line, its reach times the bound's sine: 11 m at 30° and E3's 22 m reach (DERIVED), half
/// the reach; at 90° a leg's throttle carries the hull away from its origin
/// (`.agents/scratch/e3-held-or-working-2026-12-04.md`).
const SHUTTLE_TURN_BACK: f32 = std::f32::consts::FRAC_PI_6;

/// The line a driven hull keeps, laid at the lead's end: `origin`, the hull's place then, and
/// `heading`, its forward axis then, flat (unit). The driver steers along it
/// ([`SimulateInput::keep_line`]) over the first `run_up_m`, forward and back, as a player holds a
/// course, and never past them: what a construction does to a hull is what the runs measure.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Line {
    origin: Vec3,
    heading: Vec3,
    /// [`RunUp::metres`].
    run_up_m: f32,
    /// The way of a turn back onto the line; none between turns.
    turning: Option<f32>,
}

/// Resolution: how far ahead of itself along its line a hull steers for, m. Nearer, a hull at governed
/// speed swings about its line by more than the slack in its steering; farther, it stands farther off
/// before it steers.
const LINE_AHEAD_M: f32 = 20.0;
/// Resolution: how far off that point a hull points before it is steered, radians: 2°, 0.7 m off the
/// line at [`LINE_AHEAD_M`] (DERIVED). Narrower, the steering works all the way.
const LINE_OFF: f32 = 2.0 * std::f32::consts::PI / 180.0;

/// What stands in a scripted hull's way.
#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct RunUp<'w> {
    standing: Res<'w, crate::world::SpawnObstacles>,
    lineup: Res<'w, crate::battle_mode::Lineup>,
}

impl RunUp<'_> {
    /// How far a hull runs from `origin` along flat unit `heading` before it can touch a construction or
    /// a pond, m: to the first outline, grown by the lineup's contact radius. Infinite where the line
    /// meets none.
    fn metres(&self, origin: Vec3, heading: Vec3) -> f32 {
        let radius = self.lineup.contact_radius();
        let way = Dir2::new(heading.xz()).expect("a line's heading is flat and of unit length");
        (self.standing.0.iter())
            .filter_map(|footprint| footprint.met(origin.xz(), way, radius))
            .fold(f32::INFINITY, f32::min)
    }
}

/// The yaw from the hull's forward onto `way`, radians, positive to the right as the command's steer
/// is. The hull's forward is −Z and its right +X.
fn yaw_onto(way: Vec3, rotation: Quat) -> f32 {
    let way = rotation.inverse() * way;
    way.x.atan2(-way.z)
}

/// The way of a turn that brings a yaw `off` ([`yaw_onto`]) to none: it opens past `bound` and goes on
/// until the hull faces across the heading it turns onto. Across it behind the hull (something turned
/// the hull past half a circle), the short way now lies the other way.
fn turn_onto(turning: Option<f32>, off: f32, bound: f32) -> Option<f32> {
    match turning {
        Some(way) if off * way > 0.0 => Some(way),
        _ => (off.abs() > bound).then_some(off.signum()),
    }
}

/// Where a [`Drive::Shuttle`] is on its [`Line`].
#[derive(Debug, Clone, Copy, PartialEq)]
struct Shuttle {
    /// The hull's place on the shuttle's previous tick, from which its travel is read.
    place: Vec3,
    leg: Leg,
    /// The way of a turn back onto the line's heading ([`Drive::Shuttle`]); none between turns.
    turning: Option<f32>,
}

/// Where a [`Shuttle`] has its hull.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Leg {
    /// Forward, until the hull stands the reach from the line's `origin`.
    Out,
    /// In reverse, until the hull is back at `origin` ([`SHUTTLE_ARRIVAL_M`]). `nearest` is the
    /// nearest to `origin` the hull's return travel has brought it, m, moved with the hull by its
    /// travel against the leg since, so its recession (its distance less `nearest`) counts return
    /// travel alone: at the reach turn the hull still runs forward while it brakes, and that
    /// overrun is no recession; a hull rocking forward keeps the recession it had. A recession of
    /// more than [`SHUTTLE_OVERSHOOT_M`] ends the return: inside the reach the hull has missed
    /// `origin` and goes out again; outside it, lost.
    Back { nearest: f32 },
    /// Entered from [`Leg::Back`] on a recession outside its reach; the shuttle holds the hull to
    /// the drive's end ([`SimulateInput::drive_tick`]). By pose alone a push along the hull's own
    /// front reads as a braking overrun, never as lost.
    Lost,
}

/// Resolution: the speed band under a held speed across which [`Drive::Ram`]'s demand falls from
/// full to none, m/s. The driver reads replicated speed, a few ticks old; a narrower band hunts
/// across that delay, a wider one settles further under the held speed.
const HOLD_BAND_M_S: f32 = 0.5;

/// The launch phases in order, each a state the script really passes through. Waiting is bounded
/// from the end of the client's warm-up; execution is bounded from its first released input.
#[derive(Debug)]
enum ScriptClock {
    /// No input slot yet: not connected, or the own tank not replicated.
    AwaitingSlot { deadline: Duration },
    /// The slot is held; wait for combat and any runner-owned start signal.
    AwaitingRelease { deadline: Duration },
    Released {
        at: Duration,
        first_fire_logged: bool,
    },
    /// Completion was emitted; subsequent Update calls cannot repeat the capture boundary.
    Finished,
}

#[derive(Debug, PartialEq, Eq)]
enum ScriptTimeout {
    Release,
    Completion,
}

// ASSUMED startup and scheduling slack, shared by both wall-clock bounds.
const WATCHDOG_SLACK: Duration = Duration::from_secs(20);

// Resolution: delay held fire by three seconds so fixture hulls can
// settle (MEASURED: flat patch rests by tick 174 after admission). Aim keeps slewing
// during firing; this is no guarantee of aim convergence.
const FIRE_WARMUP: u32 = crate::sim_tick::seconds(3);

impl SimulateInput {
    /// Called after `LogPlugin` has built, so the script it logs reaches the run's log.
    pub(crate) fn new(script: &Script) -> Self {
        info!("harness: {script:?}");
        let (throttle_ticks, steer) = match script.drive {
            Drive::Arc => (Some(script.arc_ticks), script.arc_steer),
            Drive::Straight => (Some(script.straight_ticks), 0.0),
            Drive::Ram { throttle_ticks, .. } => (throttle_ticks, 0.0),
            Drive::Park { throttle_ticks, .. } => (Some(throttle_ticks), 0.0),
            Drive::Idle | Drive::Fire { .. } | Drive::Pivot { .. } | Drive::Shuttle { .. } => {
                (Some(0), 0.0)
            }
        };
        Self {
            ticks: 0,
            total: script.total_ticks(),
            drive: script.drive,
            throttle_ticks,
            steer,
            aim: script.aim,
            range: script.range_m,
            fire_tick: script.fire_tick,
            fire_interval: script.fire_interval,
            fire_until: script.fire_until,
            primary_next: u64::from(script.fire_tick),
            primary_cleared: true,
            parked: false,
            line: None,
            shuttle: None,
            start: crate::cost::WorkloadStart::from_env(),
            clock: ScriptClock::AwaitingSlot {
                deadline: WATCHDOG_SLACK,
            },
        }
    }

    /// The client's first frame, or one of its warm-up, is at `now`: it asks for no slot yet, so the
    /// wait for one starts here. The warm-up ends its own waits, but for a load still in flight,
    /// which the log names.
    fn hold_for_load(&mut self, now: Duration) {
        if let ScriptClock::AwaitingSlot { deadline } = &mut self.clock {
            *deadline = now + WATCHDOG_SLACK;
        }
    }

    /// The input slot arrived. Its launch deadline is unchanged and logged once.
    fn hold_slot(&mut self, now: Duration) {
        if let ScriptClock::AwaitingSlot { deadline } = self.clock {
            self.clock = ScriptClock::AwaitingRelease { deadline };
            info!("harness: input slot app_s={:.3}", now.as_secs_f64());
        }
    }

    /// Combat tick zero: the first frame request queued after release.
    fn release(&mut self, now: Duration) -> bool {
        match self.clock {
            ScriptClock::AwaitingSlot { .. } => {
                unreachable!("the input slot is held before its script is released")
            }
            ScriptClock::AwaitingRelease { .. } => {
                self.clock = ScriptClock::Released {
                    at: now,
                    first_fire_logged: false,
                };
                true
            }
            ScriptClock::Released { .. } | ScriptClock::Finished => false,
        }
    }

    fn timeout(&self, now: Duration, tick: Duration) -> Option<ScriptTimeout> {
        match self.clock {
            ScriptClock::AwaitingSlot { deadline } | ScriptClock::AwaitingRelease { deadline }
                if now > deadline =>
            {
                Some(ScriptTimeout::Release)
            }
            // DERIVED release bound: script length × fixed timestep + scheduling slack. It keeps
            // running if a later hold or a lost input slot prevents the script from completing.
            ScriptClock::Released { at, .. } if now > at + tick * self.total + WATCHDOG_SLACK => {
                Some(ScriptTimeout::Completion)
            }
            _ => None,
        }
    }

    /// The scripted secondary's warmup predicate; `write` also applies the firing cutoff.
    fn holding_secondary(t: u32) -> bool {
        t > FIRE_WARMUP
    }

    /// Whether the scripted [`Drive::Fire`] primary clicks on tick `t`, given whether the own
    /// tank's primary reads `ready`; a click starts the next spacing and waits for an unready
    /// reading.
    fn click_primary(&mut self, t: u32, ready: bool) -> bool {
        self.primary_cleared |= !ready;
        let click = u64::from(t) >= self.primary_next && self.primary_cleared && ready;
        if click {
            self.primary_next = u64::from(t) + u64::from(self.fire_interval.ticks());
            self.primary_cleared = false;
        }
        click
    }
}

impl Aim {
    /// The point every servo chases on tick `t`.
    fn at(self, t: u32) -> AimIntent {
        match self {
            Aim::Point(point) => AimIntent::HullLocal(Vec3::from(point)),
            Aim::Sweep {
                radius_m,
                rate_rad_s,
            } => {
                let theta = rate_rad_s * t as f32 * crate::sim_tick::SIM_STEP.dt();
                AimIntent::HullLocal(radius_m * Vec3::new(theta.sin(), 0.0, -theta.cos()))
            }
            Aim::World(point) => AimIntent::World(Vec3::from(point)),
        }
    }
}

/// Release evidence: `app_s` retains the watchdog's wall clock; `frame_s` reads the same
/// `Time<Real>::elapsed_secs_f64` as frame rows and surface marks, excluding initialization
/// before the first update. Frame runners must use `frame_s` as their window origin.
fn release_stamp(client_tick: u32, now: Duration, time: &Time<Real>) -> String {
    format!(
        "harness: released script_tick=0 client_tick={client_tick} app_s={:.3} frame_s={:.3}",
        now.as_secs_f64(),
        time.elapsed_secs_f64()
    )
}

/// Queue each scripted click before the frame send; absolute levels come from the newest tick.
/// The same writer serves headless and windowed scripted runs.
pub(crate) fn buffer_input(
    mut sim: ResMut<SimulateInput>,
    time: Res<Time<Real>>,
    (timeline, weapon_clock): (Res<LocalTimeline>, Res<crate::WeaponClock>),
    battles: Query<&BattleState>,
    (mut state, mut input): (
        ResMut<super::input_arrival::FrameInput>,
        ResMut<super::input_arrival::ClientInput>,
    ),
    // The input slot's tank, the gate slots of its weapons, what raises its aim and what stands in its
    // way.
    (slots, weapon_slots, lay, run_up): (
        Query<
            (
                Entity,
                Option<(
                    &avian3d::prelude::LinearVelocity,
                    &avian3d::prelude::Position,
                    &avian3d::prelude::Rotation,
                )>,
                Option<&crate::CombatantId>,
                Option<(&crate::tank::Rig, &crate::tank::WeaponGate)>,
            ),
            With<lightyear::prelude::Controlled>,
        >,
        Query<&crate::tank::WeaponIndex>,
        ScriptedLay,
        RunUp,
    ),
    mut trace: Option<ResMut<crate::shot_trace::ShotTrace>>,
) {
    use bevy::ecs::query::QuerySingleError;
    let (tank, motion, combatant, primary) = match slots.single() {
        Ok(slot) => slot,
        // Before tank replication (or between lives), there is no local input slot.
        Err(QuerySingleError::NoEntities(_)) => return,
        Err(QuerySingleError::MultipleEntities(_)) => {
            panic!("a scripted client controls at most one input slot")
        }
    };
    let now = time.startup().elapsed();
    sim.hold_slot(now);
    let battle = battles
        .single()
        .expect("no tank reaches a client before its one Battle, and a link's end takes both");
    // The same predicate as `battle::hold_commands`; no local countdown releases a command.
    // Combat and the operator barrier own release; input has no timeline-ready gate.
    if !battle.is_combat() || !sim.start.ready() {
        state.command = TankCommand::default();
        return;
    }
    if sim.release(now) {
        info!("{}", release_stamp(timeline.tick().0, now, &time));
        if let Some(trace) = trace.as_mut() {
            let combatant =
                combatant.expect("a traced input slot carries its replicated combatant");
            trace.global_row(
                "controlled",
                timeline.tick().0,
                serde_json::json!({ "c": combatant.0 }),
            );
        }
    }
    if sim.ticks >= sim.total {
        return;
    }
    let t = sim.ticks;
    // The primary is the rig's main bore. An unassembled tank has no ready weapon.
    let ready = primary.is_some_and(|(rig, gate)| {
        let slot = weapon_slots
            .get(rig.muzzle)
            .expect("a rig's main bore is a weapon slot");
        gate.weapons
            .get(slot.0)
            .expect("weapon and gate slots are built together at spawn")
            .chambered(weapon_clock.0)
            .is_some()
    });
    let pose = motion.map(|(_, position, rotation)| (position.0, rotation.0));
    if let Some(pose) = pose {
        sim.lay_line(t, pose, |origin, heading| run_up.metres(origin, heading));
    }
    let velocity = motion.map(|(velocity, ..)| velocity.0);
    sim.command(t, ready, pose, velocity, &mut state.command);
    // A tank not yet assembled has no gun to aim.
    state.command.aim = (state.command.aim)
        .filter(|_| primary.is_some())
        .map(|aim| lay.raised(tank, aim, sim.range));
    if (state.command.fire_primary || state.command.fire_secondary)
        && let ScriptClock::Released {
            first_fire_logged, ..
        } = &mut sim.clock
        && !*first_fire_logged
    {
        *first_fire_logged = true;
        info!(
            "harness: first fire input script_tick={t} client_tick={} app_s={:.3}",
            timeline.tick().0,
            now.as_secs_f64()
        );
    }
    if state.command.fire_primary {
        input.issue(
            super::input_arrival::InputEdge::Fire,
            time.elapsed_secs_f64(),
        );
        state.command.fire_primary = false;
    }
    sim.ticks += 1;
}

impl SimulateInput {
    /// Tick `t`'s command, on the client and on the server alike: the script's demand, kept on the line, held
    /// to the speed, then braked to a stop. `pose` is the hull's place and turn, none before its tank is
    /// assembled; `velocity` is none until one has replicated.
    fn command(
        &mut self,
        t: u32,
        primary_ready: bool,
        pose: Option<(Vec3, Quat)>,
        velocity: Option<Vec3>,
        command: &mut TankCommand,
    ) {
        self.write(t, primary_ready, command);
        if let Some(pose) = pose {
            self.keep_line(pose, command);
        }
        let motion = velocity.zip(pose.map(|(_, rotation)| rotation));
        self.hold(motion, command);
        self.stop(t, motion, command);
    }

    /// Tick `t`'s scripted drive, aim and triggers into `command`; `primary_ready` is whether the
    /// own tank's primary reads ready. The caller raises the aim for the script's range.
    fn write(&mut self, t: u32, primary_ready: bool, command: &mut TankCommand) {
        let driving = t >= RUN_LEAD && self.throttle_ticks.is_none_or(|span| t < RUN_LEAD + span);
        (command.throttle, command.steer) = match self.drive {
            Drive::Pivot { steer } if t >= RUN_LEAD => (0.0, steer),
            Drive::Shuttle { .. } if t >= RUN_LEAD => match self.shuttle {
                Some(Shuttle { leg: Leg::Lost, .. }) => {
                    unreachable!("drive_tick holds a lost hull rather than writing it a demand")
                }
                Some(Shuttle {
                    turning: Some(way), ..
                }) => (0.0, way),
                Some(Shuttle {
                    leg: Leg::Back { .. },
                    ..
                }) => (-1.0, 0.0),
                // Outward; or no leg, on a client's copy of a server-driven script, whose command the
                // server replaces with its own ([`drive_from_server`]).
                Some(Shuttle { leg: Leg::Out, .. }) | None => (1.0, 0.0),
            },
            _ if driving => (1.0, self.steer),
            _ => (0.0, 0.0),
        };
        command.aim = Some(self.aim.at(t));
        let firing = self.fire_until.is_none_or(|until| t < until);
        (command.fire_primary, command.fire_secondary) = match self.drive {
            Drive::Fire { primary, secondary } => (
                primary && firing && self.click_primary(t, primary_ready),
                secondary && firing && Self::holding_secondary(t),
            ),
            Drive::Arc | Drive::Straight => (t == self.fire_tick, false),
            // A recoil impulse would disturb the resting contact under study.
            Drive::Idle
            | Drive::Ram { .. }
            | Drive::Park { .. }
            | Drive::Pivot { .. }
            | Drive::Shuttle { .. } => (false, false),
        };
    }

    /// The authority's [`Self::command`]; `run_up_m` is [`RunUp::metres`]. `None` for a shuttle that has
    /// lost its hull, which the caller holds ([`ParsedTankCommand::hold`]): the run is no longer its
    /// workload, and any demand would drive the hull over ground the workload does not name. The
    /// brakes, not a zero demand, which leaves a hull above first gear's idle speed rolling in gear
    /// ([`Drive::Park`]).
    fn drive_tick(
        &mut self,
        tick: u32,
        (at, rotation): (Vec3, Quat),
        velocity: Option<Vec3>,
        run_up_m: impl FnOnce(Vec3, Vec3) -> f32,
    ) -> Option<TankCommand> {
        self.lay_line(tick, (at, rotation), run_up_m);
        self.turn(at, rotation);
        if self.lost() {
            return None;
        }
        let mut command = TankCommand::default();
        self.command(tick, false, Some((at, rotation)), velocity, &mut command);
        Some(command)
    }

    /// [`Leg::Lost`].
    fn lost(&self) -> bool {
        matches!(self.shuttle, Some(Shuttle { leg: Leg::Lost, .. }))
    }

    /// Lays the drive's [`Line`] at the lead's end, `run_up_m` ([`RunUp::metres`]) long, where the hull
    /// then stands.
    fn lay_line(
        &mut self,
        t: u32,
        (at, rotation): (Vec3, Quat),
        run_up_m: impl FnOnce(Vec3, Vec3) -> f32,
    ) {
        let kept = matches!(
            self.drive,
            Drive::Ram { .. } | Drive::Park { .. } | Drive::Shuttle { .. }
        );
        if !kept || t < RUN_LEAD || self.line.is_some() {
            return;
        }
        let heading = (rotation * Vec3::NEG_Z)
            .with_y(0.0)
            .try_normalize()
            .expect("a hull resting on its belts at the lead's end faces along the ground");
        self.line = Some(Line {
            origin: at,
            heading,
            run_up_m: run_up_m(at, heading),
            turning: None,
        });
    }

    /// Steers a driven hull onto its [`Line`]: once it points more than [`LINE_OFF`] off the point
    /// [`LINE_AHEAD_M`] along the line from abreast of it, the way it drives, until it points there. A
    /// press that holds the wide detent of a steering gear, and that share of a turn elsewhere.
    fn keep_line(&mut self, (at, rotation): (Vec3, Quat), command: &mut TankCommand) {
        let Some(line) = &mut self.line else {
            return; // No line yet, or a drive that keeps none.
        };
        let along = (at - line.origin).dot(line.heading);
        if command.throttle == 0.0 || along > line.run_up_m {
            line.turning = None;
            return;
        }
        let way = command.throttle.signum();
        let ahead = line.origin + line.heading * (along + way * LINE_AHEAD_M);
        // Reversing, the hull's stern points there.
        let off = yaw_onto((ahead - at).with_y(0.0) * way, rotation);
        line.turning = turn_onto(line.turning, off, LINE_OFF);
        command.steer =
            line.turning.unwrap_or(0.0) * crate::track::transmission::detents().wide_travel();
    }

    /// A shuttle's leg and turn from the authority's place `at` and turn `rotation`
    /// ([`Drive::Shuttle`]), before `write` reads them.
    fn turn(&mut self, at: Vec3, rotation: Quat) {
        let (&Drive::Shuttle { reach_m, .. }, Some(line)) = (&self.drive, &self.line) else {
            return; // No shuttle, or no line yet.
        };
        let shuttle = self.shuttle.get_or_insert(Shuttle {
            place: at,
            leg: Leg::Out,
            turning: None,
        });
        let (was, away) = (
            shuttle.place.distance(line.origin),
            at.distance(line.origin),
        );
        let forward =
            (at - std::mem::replace(&mut shuttle.place, at)).dot(rotation * Vec3::NEG_Z) > 0.0;
        shuttle.leg = match shuttle.leg {
            Leg::Out if away >= reach_m => Leg::Back { nearest: away },
            Leg::Back { .. } if away <= SHUTTLE_ARRIVAL_M => Leg::Out,
            Leg::Back { nearest } => {
                let nearest = if forward {
                    nearest + away - was
                } else {
                    nearest.min(away)
                };
                if away <= nearest + SHUTTLE_OVERSHOOT_M {
                    Leg::Back { nearest }
                } else if nearest < reach_m {
                    Leg::Out
                } else {
                    Leg::Lost
                }
            }
            Leg::Out | Leg::Lost => shuttle.leg,
        };
        let off = yaw_onto(line.heading, rotation);
        shuttle.turning = turn_onto(shuttle.turning, off, SHUTTLE_TURN_BACK);
    }

    /// A drive holding a speed scales its demand by how far the hull's speed lies under it
    /// ([`Drive::Ram`], [`Drive::Park`], [`Drive::Shuttle`]); `motion` is the hull's velocity and
    /// turn. No replicated velocity yet is no reading, and the demand stays whole. The speed has no
    /// direction, so a leg that opens against the hull's motion brakes on what the band leaves of
    /// its demand until the hull has slowed.
    fn hold(&self, motion: Option<(Vec3, Quat)>, command: &mut TankCommand) {
        if let Drive::Ram {
            hold_m_s: DriveSpeed::Hold(hold),
            ..
        }
        | Drive::Park {
            hold_m_s: DriveSpeed::Hold(hold),
            ..
        }
        | Drive::Shuttle { hold_m_s: hold, .. } = self.drive
            && let Some((velocity, _)) = motion
        {
            command.throttle *= ((hold - velocity.length()) / HOLD_BAND_M_S).clamp(0.0, 1.0);
        }
    }

    /// After the run, hold reverse demand until the hull runs forward slower than
    /// `assets/driving/actuation.ron::park_engage_speed`, then release permanently. Its speed along
    /// its own heading, never the speed alone: a hull rocking on rubble is never slow enough every
    /// way, and once its belts have been held for `assets/driving/actuation.ron::reversal_hold_s`
    /// the gearbox selects reverse and the same demand would drive it backward to the script's end.
    fn stop(&mut self, t: u32, motion: Option<(Vec3, Quat)>, command: &mut TankCommand) {
        let Drive::Park { throttle_ticks, .. } = self.drive else {
            return;
        };
        if self.parked || t < throttle_ticks + RUN_LEAD {
            return;
        }
        // No replicated velocity yet is no reading of a stop.
        if motion.is_none_or(|(velocity, rotation)| {
            velocity.dot(rotation * Vec3::NEG_Z) >= crate::track::transmission::park_engage_speed()
        }) {
            command.throttle = -1.0;
        } else {
            self.parked = true;
        }
    }
}

/// The server's play of its script ([`Script::server_drives`]) on every tank, a player's and a
/// bot's alike, after the input bridge has staged each link's command and before the Battle's
/// hold. Tick zero reads the recorder's start; until then every tank is held, so no client's own
/// script moves a tank while another still connects.
///
/// Serial: [`ServerDrive::driver`] hands each tank the next driver in first-seen order, a shared
/// counter. The loop is bounded by the script's poses (`scripts/aws/drive/`), on a harness-only system, at
/// a few arithmetic steps per tank; but on the tick at which the lead ends, each tank that keeps a line
/// looks for it through every standing construction ([`RunUp::metres`]): a box cast for each pair of the two,
/// not timed, nor a pooled dispatch priced against it.
fn drive_from_server(
    mut drive: ResMut<ServerDrive>,
    mut tick: Local<Option<u32>>,
    recorder: Res<super::loadtest::Loadtest>,
    lay: ScriptedLay,
    run_up: RunUp,
    mut tanks: Query<
        (
            Entity,
            &avian3d::prelude::LinearVelocity,
            &avian3d::prelude::Position,
            &avian3d::prelude::Rotation,
            &mut TankCommand,
            &mut ParsedTankCommand,
        ),
        With<crate::tank::Tank>,
    >,
) {
    if tick.is_none() && recorder.recording() {
        *tick = Some(0);
    }
    // The recorder has not started: a state of the run, not a failure.
    let Some(t) = tick.as_mut() else {
        for (.., mut raw, mut parsed) in &mut tanks {
            *parsed = ParsedTankCommand::hold();
            *raw = parsed.command();
        }
        return;
    };
    for (tank, velocity, position, rotation, mut raw, mut parsed) in &mut tanks {
        let sim = drive.driver(tank).unwrap_or_else(refuse_start);
        let command = sim.drive_tick(
            *t,
            (position.0, rotation.0),
            Some(velocity.0),
            |origin, heading| run_up.metres(origin, heading),
        );
        *parsed = command.map_or_else(ParsedTankCommand::hold, |command| {
            let aim = command.aim.map(|aim| lay.raised(tank, aim, sim.range));
            ParsedTankCommand::try_from(TankCommand { aim, ..command })
                .expect("the gate keeps a script's drive and raised aim in the command's domain")
        });
        *raw = parsed.command();
    }
    *t += 1;
}

/// The script [`drive_from_server`] plays.
#[derive(Resource)]
pub(super) struct ServerDrive {
    drivers: Vec<SimulateInput>,
    owners: bevy::platform::collections::HashMap<Entity, usize>,
}

impl ServerDrive {
    fn driver(&mut self, tank: Entity) -> Result<&mut SimulateInput, LeverError> {
        let next = self.owners.len();
        let index = *self.owners.entry(tank).or_insert(next);
        // A new life or link changes the measured workload; retaining its driver would hide it.
        self.drivers
            .get_mut(index)
            .ok_or(LeverError::ScriptedPopulationChanged)
    }

    /// Whether the shuttle driving `tank` has lost it ([`Leg::Lost`]). A tank the drive has not
    /// yet driven has no leg, lost or not, and no other drive keeps a line to lose a hull from.
    pub(super) fn lost(&self, tank: Entity) -> bool {
        self.owners.get(&tank).is_some_and(|&index| {
            (self.drivers.get(index))
                .expect(
                    "a tank given no driver exits the server (`drive_from_server`, `refuse_start`)",
                )
                .lost()
        })
    }

    /// A shuttle drive owning `tank` alone, which it has lost: out past its reach, then carried
    /// sideways more than [`SHUTTLE_OVERSHOOT_M`] beyond its nearest approach. Fixture reach and
    /// approach.
    #[cfg(test)]
    pub(super) fn lost_fixture(tank: Entity) -> Self {
        let script = Script::parse(
            "(server_drives: true, drive: Shuttle(reach_m: 20.0, hold_m_s: 4.0), \
             spawn_poses: [(at: (0, 0), rot: (0, 0, 0, 1))])",
        )
        .expect("the fixture script parses");
        let mut drive = Self {
            drivers: vec![SimulateInput::new(&script)],
            owners: default(),
        };
        let sim = drive.driver(tank).expect("one tank, one driver");
        let nearest = 20.5;
        let places = [
            (0.0, 0.0),
            (0.0, nearest),
            (nearest + SHUTTLE_OVERSHOOT_M, nearest),
        ];
        for (t, (wide, along)) in (RUN_LEAD..).zip(places) {
            let pose = (Vec3::new(wide, 0.0, -along), Quat::IDENTITY);
            sim.drive_tick(t, pose, None, |_, _| f32::NEG_INFINITY);
        }
        assert!(
            drive.lost(tank),
            "carried sideways from its return outside its reach"
        );
        drive
    }
}

/// Installs [`drive_from_server`] and the bots' [`ScriptedBotPoses`] when this server's `script`
/// asks for them. The script then aims every tank of the lineup.
pub(crate) fn install_server_drive(app: &mut App, script: Option<&Script>, bots: u32) {
    if let Some(script) = script.filter(|script| script.server_drives) {
        (app.world().resource::<Lineup>().kinds())
            .try_for_each(|kind| script.admit_range(kind))
            .unwrap_or_else(refuse_script);
        let recorded_tanks = (app.world())
            .get_resource::<super::loadtest::Loadtest>()
            .map(super::loadtest::Loadtest::tank_count);
        let bot_poses = ScriptedBotPoses::admit(&script.poses(), bots, recorded_tanks)
            .unwrap_or_else(refuse_start);
        app.insert_resource(bot_poses);
        mount_server_drive(app, script.clone());
    }
}

/// Where the server's `OVERMATCH_BOT` bots stand under a [`Script::server_drives`] script: the
/// script's last poses, one per bot, after the clients' lanes, which take the first ones
/// (`net::server`, `lane_pose`). Without it the bots circle from their own homes.
#[derive(Resource, Debug)]
pub(crate) struct ScriptedBotPoses(Vec<(Vec2, Quat)>);

impl ScriptedBotPoses {
    /// The only constructor: one pose per recorded tank, and at least one left to a client, as
    /// combat opens only on a connected client.
    fn admit(
        poses: &[(Vec2, Quat)],
        bots: u32,
        recorded_tanks: Option<usize>,
    ) -> Result<Self, LeverError> {
        let recorded_tanks = recorded_tanks.ok_or(LeverError::ServerDriveUnrecorded)?;
        let clients = (poses.len().checked_sub(bots as usize))
            .filter(|&clients| clients > 0 && recorded_tanks == poses.len())
            .ok_or_else(|| {
                LeverError::invalid(
                    VARIABLE,
                    format!(
                        "{} poses, {bots} bots, recorder tanks {recorded_tanks}",
                        poses.len()
                    ),
                    format!(
                        "one pose per {} tank and fewer {} bots than poses",
                        super::loadtest::LEVER,
                        super::server::BOT_LEVER
                    ),
                )
            })?;
        Ok(Self(poses[clients..].to_vec()))
    }

    pub(crate) fn poses(&self) -> &[(Vec2, Quat)] {
        &self.0
    }
}

fn mount_server_drive(app: &mut App, script: Script) {
    let drivers = (0..script.spawn_poses.len())
        .map(|_| SimulateInput::new(&script))
        .collect();
    app.insert_resource(ServerDrive {
        drivers,
        owners: default(),
    })
    .add_systems(
        FixedUpdate,
        drive_from_server
            .after(super::input_arrival::InputBridge)
            .after(super::server::BattleCycle)
            .after(super::loadtest::start)
            .before(crate::command::HoldCommands),
    );
}

/// Exit once the released script has played out; separately bound startup and execution.
#[expect(
    clippy::too_many_arguments,
    reason = "the script, its clocks, and each thing that ends or delays it"
)]
pub(crate) fn simulate_watchdog(
    mut simulate: ResMut<SimulateInput>,
    time: Res<Time<Real>>,
    fixed: Res<Time<Fixed>>,
    mut exit: MessageWriter<AppExit>,
    timeline: Res<LocalTimeline>,
    terminal: Res<super::client::ClosedConnection>,
    warm_up: Option<Res<crate::warm_up::WarmUp>>,
    mut trace: Option<ResMut<crate::shot_trace::ShotTrace>>,
    mut began: Local<bool>,
) {
    if let Some(cause) = &terminal.cause {
        error!("client: simulation refused: {cause}");
        exit.write(AppExit::error());
        return;
    }
    let now = time.startup().elapsed();
    if !std::mem::replace(&mut *began, true) || !crate::warm_up::WarmUp::over(warm_up.as_deref()) {
        simulate.hold_for_load(now);
    }
    if simulate.ticks >= simulate.total && matches!(simulate.clock, ScriptClock::Released { .. }) {
        simulate.clock = ScriptClock::Finished;
        info!(
            "client: simulation script complete, exiting ticks={} app_s={:.3}",
            simulate.ticks,
            now.as_secs_f64()
        );
        crate::shot_trace::record_global(&mut trace, "capture_end", timeline.tick().0, || {
            serde_json::json!({
                "ticks": simulate.ticks,
                "shooter": matches!(simulate.drive, Drive::Fire { .. }),
            })
        });
        exit.write(AppExit::Success);
    } else if let Some(timeout) = simulate.timeout(now, fixed.timestep()) {
        match timeout {
            ScriptTimeout::Release => error!(
                "client: watchdog timeout — connection, input slot or combat release stalled"
            ),
            ScriptTimeout::Completion => {
                error!("client: watchdog timeout — simulation script stalled after combat release")
            }
        }
        exit.write(AppExit::error());
    }
}

/// Invalid operator input at startup or during a scripted workload. Absence is separate from
/// malformed input so a typo cannot select a default or silently disable an instrument.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LeverError {
    ScriptedPopulationChanged,
    ServerDriveUnrecorded,
    NotUnicode {
        name: String,
    },
    Invalid {
        name: String,
        value: String,
        expected: std::borrow::Cow<'static, str>,
    },
}

impl LeverError {
    pub(crate) fn invalid(
        name: &str,
        value: impl Into<String>,
        expected: impl Into<std::borrow::Cow<'static, str>>,
    ) -> Self {
        Self::Invalid {
            name: name.into(),
            value: value.into(),
            expected: expected.into(),
        }
    }
}

impl std::fmt::Display for LeverError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ScriptedPopulationChanged => {
                write!(
                    f,
                    "{VARIABLE}: a scripted tank was replaced or an extra client joined; the run must be restarted"
                )
            }
            Self::ServerDriveUnrecorded => write!(
                f,
                "{} unset: expected a recorder recipe, which a {VARIABLE} server_drives script starts on",
                super::loadtest::LEVER
            ),
            Self::NotUnicode { name } => write!(f, "{name}: value must be UTF-8"),
            Self::Invalid {
                name,
                value,
                expected,
            } => write!(f, "{name}={value:?}: expected {expected}"),
        }
    }
}
impl std::error::Error for LeverError {}

/// Refuse outside input visibly with a failing process status.
pub(crate) fn refuse_start<T>(error: impl std::fmt::Display) -> T {
    eprintln!("overmatch: fatal: {error}");
    std::process::exit(2)
}

fn parse_env_text(
    name: &str,
    value: Option<std::ffi::OsString>,
) -> Result<Option<String>, LeverError> {
    value
        .map(|value| {
            value
                .into_string()
                .map_err(|_| LeverError::NotUnicode { name: name.into() })
        })
        .transpose()
}

/// Read text without confusing a non-UTF-8 value with an unset variable.
pub(crate) fn env_text(name: &str) -> Result<Option<String>, LeverError> {
    parse_env_text(name, std::env::var_os(name))
}

fn parse_env_flag(name: &str, value: Option<&str>, default: bool) -> Result<bool, LeverError> {
    let Some(value) = value else {
        return Ok(default);
    };
    match value.trim().to_ascii_lowercase().as_str() {
        "" | "0" | "false" | "off" | "no" => Ok(false),
        "1" | "true" | "on" | "yes" => Ok(true),
        _ => Err(LeverError::invalid(
            name,
            value,
            "1/true/on/yes or 0/false/off/no/empty",
        )),
    }
}

/// Read a boolean operator lever using an explicit on/off vocabulary.
pub(crate) fn env_flag(name: &str, default: bool) -> Result<bool, LeverError> {
    parse_env_flag(name, env_text(name)?.as_deref(), default)
}

/// Read a path or other text lever; empty, zero, false and off disable it.
pub(crate) fn env_value(name: &str) -> Result<Option<String>, LeverError> {
    Ok(env_text(name)?.filter(|value| {
        let value = value.trim();
        !(value.is_empty()
            || value == "0"
            || value.eq_ignore_ascii_case("false")
            || value.eq_ignore_ascii_case("off"))
    }))
}

fn parse_env_number<T: std::str::FromStr>(
    name: &str,
    value: Option<&str>,
) -> Result<Option<T>, LeverError> {
    value
        .map(|value| {
            value
                .trim()
                .parse()
                .map_err(|_| LeverError::invalid(name, value, std::any::type_name::<T>()))
        })
        .transpose()
}

/// Parse an operator's number. Only an unset variable is absent; malformed or empty is an error.
pub(crate) fn env_parse<T: std::str::FromStr>(name: &str) -> Result<Option<T>, LeverError> {
    parse_env_number(name, env_text(name)?.as_deref())
}

/// Harness-only receive conditioner selected by `SPIKE_JITTER_SEED`.
///
/// Lightyear's stock conditioner (0.31.0) obtains a fresh thread RNG for every packet and exposes no
/// seeded constructor. This component therefore intercepts raw receive payloads in Lightyear's
/// `ApplyConditioner` set, exactly between UDP buffering and connection/transport consumption.
/// Its SplitMix64 output is keyed only by `(seed, packet_index)`: neither OS randomness nor the
/// delivery clock contributes to the chosen delay. [`Instant`] only anchors and polls that already
/// chosen duration, as every latency conditioner must.
#[derive(Component)]
pub(crate) struct SeededRecvConditioner {
    seed: u64,
    packet_index: u64,
    latency_ms: u64,
    jitter_ms: u64,
    burst: Option<BurstSpec>,
    pending: BTreeMap<Instant, VecDeque<RecvPayload>>,
}

/// A checked periodic receive stall. Only the parser constructs it, so the conditioner holds a
/// positive recurrence and an open interval without revalidating raw operator input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Burst {
    duration: Duration,
    period: Duration,
}

impl Burst {
    pub(crate) fn parse(burst_ms: u64, period_ticks: u32) -> Result<Option<Self>, LeverError> {
        if burst_ms == 0 && period_ticks == 0 {
            return Ok(None);
        }
        let malformed = || {
            LeverError::invalid(
                "SPIKE_BURST_MS / SPIKE_BURST_PERIOD_S",
                format!("burst_ms={burst_ms}, parsed_period_ticks={period_ticks}"),
                "both zero (off), or positive with burst shorter than its period",
            )
        };
        let period = crate::sim_tick::SIM_STEP
            .timestep
            .checked_mul(period_ticks)
            .ok_or_else(malformed)?;
        let duration = Duration::from_millis(burst_ms);
        if duration.is_zero() || duration >= period {
            return Err(malformed());
        }
        Ok(Some(Self { duration, period }))
    }
}

/// Periodic receive stall, phase-anchored to a fixed epoch: every window `[k·period, k·period +
/// burst)` after the epoch delivers nothing, and a packet whose delay lands it inside a window is
/// pushed to that window's end — the whole window's packets arrive together, exactly the measured
/// field signature (bursts, then a batch).
struct BurstSpec {
    burst: Duration,
    period: Duration,
    epoch: Instant,
}

impl BurstSpec {
    /// Defer a ready timestamp out of the burst window it landed in, if any.
    fn defer(&self, ready_at: Instant) -> Instant {
        let phase_nanos = ready_at.duration_since(self.epoch).as_nanos() % self.period.as_nanos();
        if phase_nanos < self.burst.as_nanos() {
            ready_at + self.burst - nanos_duration(phase_nanos)
        } else {
            ready_at
        }
    }
}

/// `u128` nanos from a modulo over `Duration::as_nanos` — always narrower than one period.
fn nanos_duration(nanos: u128) -> Duration {
    Duration::from_nanos(u64::try_from(nanos).expect("a burst period is far below u64 nanos"))
}

impl SeededRecvConditioner {
    pub(crate) fn new(seed: u64, latency_ms: u64, jitter_ms: u64) -> Self {
        Self {
            seed,
            packet_index: 0,
            latency_ms,
            jitter_ms,
            burst: None,
            pending: BTreeMap::new(),
        }
    }

    /// Arm the periodic burst, anchored at `epoch` (the conditioner's install instant in
    /// production; explicit here so tests control the phase).
    pub(crate) fn with_burst(mut self, burst: Burst, epoch: Instant) -> Self {
        self.burst = Some(BurstSpec {
            burst: burst.duration,
            period: burst.period,
            epoch,
        });
        self
    }

    /// Match the pinned stock conditioner's actual distribution: an integer offset in
    /// `[-jitter_ms, jitter_ms)` is added to base latency, then a negative result is clamped to
    /// immediate delivery. For ordinary millisecond ranges, modulo bucket counts differ by at most
    /// one output over the full `u64` domain and, unlike `rand::rng`, the result is reproducible.
    fn next_delay(&mut self) -> Duration {
        let delay_ms = seeded_delay_ms(
            self.seed,
            self.packet_index,
            self.latency_ms,
            self.jitter_ms,
        );
        self.packet_index = self.packet_index.wrapping_add(1);
        Duration::from_millis(delay_ms)
    }

    fn condition_packet(&mut self, packet: RecvPayload, received_at: Instant) {
        let mut ready_at = received_at + self.next_delay();
        if let Some(burst) = &self.burst {
            ready_at = burst.defer(ready_at);
        }
        self.pending.entry(ready_at).or_default().push_back(packet);
    }

    fn pop_ready(&mut self, now: Instant) -> Option<RecvPayload> {
        let ready_at = self
            .pending
            .first_key_value()
            .map(|(ready_at, _)| *ready_at)?;
        if ready_at > now {
            return None;
        }

        let (packet, empty) = {
            let packets = self
                .pending
                .get_mut(&ready_at)
                .expect("first pending jitter timestamp must still exist");
            let packet = packets
                .pop_front()
                .expect("a pending jitter timestamp must contain a packet");
            (packet, packets.is_empty())
        };
        if empty {
            self.pending.remove(&ready_at);
        }
        Some(packet)
    }
}

/// Intercept newly received payloads after Lightyear's IO buffer step, then return only payloads
/// whose seeded delay has elapsed. Registered only when seeded jitter is active, so an unset seed
/// does not add a system or replace the stock conditioner.
pub(crate) fn apply_seeded_recv_conditioner(
    mut links: Query<(&mut Link, &mut SeededRecvConditioner)>,
) {
    let now = Instant::now();
    for (mut link, mut conditioner) in &mut links {
        for packet in link.recv.drain() {
            conditioner.condition_packet(packet, now);
        }
        while let Some(packet) = conditioner.pop_ready(now) {
            link.recv.push_raw(packet);
        }
    }
}

fn seeded_delay_ms(seed: u64, packet_index: u64, latency_ms: u64, jitter_ms: u64) -> u64 {
    if jitter_ms == 0 {
        return latency_ms;
    }

    // SplitMix64's fixed odd increment gives every packet index a distinct input across the full
    // u64 cycle. This is a keyed function, not mutable entropy: packet N is determined entirely by
    // `(seed, N)` even if an earlier delivery is reordered by jitter.
    const GAMMA: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut mixed = seed.wrapping_add(GAMMA.wrapping_mul(packet_index.wrapping_add(1)));
    mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    mixed ^= mixed >> 31;

    let span = jitter_ms.saturating_mul(2);
    let bucket = mixed % span;
    let delay_ms = i128::from(latency_ms) + i128::from(bucket) - i128::from(jitter_ms);
    delay_ms.clamp(0, i128::from(u64::MAX)) as u64
}

/// The server's spawn-point overrides ([`Script::poses`]), each a point and a turn, applied
/// where players spawn (`net::server`, `lane_pose`); empty without a script or a pose.
pub(crate) fn spawn_poses() -> Vec<(Vec2, Quat)> {
    script().map_or_else(Vec::new, Script::poses)
}

#[cfg(test)]
mod tests {
    fn ticks(seconds: f64) -> u32 {
        crate::sim_tick::TickSpan::from_secs(seconds)
            .expect("fixture duration within the deadline horizon")
            .raw()
    }
    /// Script runners rely on every terminal refusal producing a failing AppExit,
    /// even when script completion is ready in the same frame.
    #[test]
    fn a_scripted_refusal_exits_nonzero_before_success() {
        use bevy::prelude::*;

        for cause in crate::net::client::refusals::refusal_kinds() {
            let mut app = crate::net::client::refusals::scripted_app();
            app.update();
            let mut sim = super::SimulateInput::new(
                &super::Script::parse(&format!(
                    "(duration_s: {})",
                    2.0 * crate::sim_tick::SIM_STEP.dt_f64()
                ))
                .unwrap(),
            );
            sim.hold_slot(std::time::Duration::ZERO);
            sim.release(std::time::Duration::ZERO);
            sim.ticks = sim.total;
            app.insert_resource(sim);
            crate::net::client::install_script_watchdog(&mut app);
            app.world_mut().write_message(cause);
            app.update();
            assert_eq!(app.should_exit(), Some(AppExit::error()));
        }
    }

    /// The ram recipe holds full throttle for its requested interval and never fires. An
    /// ignored duration or inherited primary click would make its measured workload invalid.
    #[test]
    fn ram_duration_and_never_fire_are_the_script_contract() {
        let script = super::Script::parse(
            "(duration_s: 16.0, drive: Ram(throttle_s: 6.0, hold_m_s: Full), fire_at_s: 3.0)",
        )
        .unwrap();
        let mut sim = super::SimulateInput::new(&script);
        let mut command = crate::command::TankCommand::default();
        for tick in 0..ticks(16.0) {
            sim.write(tick, true, &mut command);
            assert_eq!(
                command.throttle,
                if (super::RUN_LEAD..super::RUN_LEAD + ticks(6.0)).contains(&tick) {
                    1.0
                } else {
                    0.0
                }
            );
            assert_eq!(command.steer, 0.0);
            assert!(!command.fire_primary && !command.fire_secondary);
        }
        // Omitted throttle lasts through the run; capture runners rely on no early release.
        let script = Script::parse("(drive: Ram(hold_m_s: Full))").unwrap();
        let mut sim = SimulateInput::new(&script);
        for t in 0..sim.total {
            sim.write(t, true, &mut command);
            assert_eq!(
                command.throttle,
                if t >= super::RUN_LEAD { 1.0 } else { 0.0 }
            );
            assert!(!command.fire_primary && !command.fire_secondary);
        }
        for drive in [
            "Ram(throttle_s: 6.0)",
            "Ram(throttle_s: 0.0, hold_m_s: Full)",
            &format!("Ram(throttle_s: {}, hold_m_s: Full)", u32::MAX),
            "Ram(throttle_s: 6.0, hold_m_s: Hold(0.0))",
        ] {
            assert!(super::Script::parse(&format!("(drive: {drive})")).is_err());
        }
    }

    /// A ram at a held speed arrives at that speed, not at whatever full throttle reaches over
    /// the run-up (`collapse.py`'s admission window reads it): over the run the driver demands
    /// everything well under the held speed, nothing at or over it and less the nearer it gets,
    /// and everything while no speed has replicated. A mutant ignoring the speed is a full-speed
    /// ram under a slow pass's name.
    #[test]
    fn a_held_ram_demands_less_the_nearer_its_speed() {
        let hold = 3.0; // Fixture: a held speed several bands wide.
        let script = super::Script::parse(&format!(
            "(drive: Ram(throttle_s: 1.5, hold_m_s: Hold({hold})))"
        ))
        .unwrap();
        let mut sim = super::SimulateInput::new(&script);
        let mut at = |tick, speed: Option<f32>| {
            let mut command = crate::command::TankCommand::default();
            sim.write(tick, true, &mut command);
            let motion = speed.map(|speed| (Vec3::X * speed, Quat::IDENTITY));
            sim.hold(motion, &mut command);
            command.throttle
        };
        let run = super::RUN_LEAD;
        let band = super::HOLD_BAND_M_S;
        assert_eq!(at(run - 1, Some(0.0)), 0.0);
        assert_eq!(at(run, None), 1.0);
        assert_eq!(at(run, Some(hold - 2.0 * band)), 1.0);
        let (far, near) = (
            at(run, Some(hold - 0.75 * band)),
            at(run, Some(hold - 0.25 * band)),
        );
        assert!(0.0 < near && near < far && far < 1.0, "{near} {far}");
        assert_eq!(at(run, Some(hold)), 0.0);
        assert_eq!(at(run, Some(hold + band)), 0.0);
    }

    /// The park recipe's tank must rest where its run ended (the hosted park drives,
    /// `scripts/aws/drive/`, read a parked tank): full throttle over the run, then the brake while the
    /// hull runs forward or its motion is unknown, then no demand for good, whatever the hull does
    /// next. A hull that only rocks and slides sideways on rubble is stopped
    /// ([`super::SimulateInput::stop`]). The heading is off every world axis. It never fires.
    #[test]
    fn park_runs_then_brakes_to_a_stop_and_then_demands_nothing() {
        use crate::track::transmission::park_engage_speed;
        let script =
            super::Script::parse("(drive: Park(throttle_s: 1.5, hold_m_s: Full))").unwrap();
        let mut sim = super::SimulateInput::new(&script);
        let turn = Quat::from_rotation_y(0.7);
        let along = |forward: f32, aside: f32| {
            let speeds = Vec3::new(aside, aside, -forward) * park_engage_speed();
            Some((turn * speeds, turn))
        };
        let (moving, stopped) = (along(2.0, 0.0), along(0.5, 4.0));
        let mut at = |tick, motion| {
            let mut command = crate::command::TankCommand::default();
            sim.write(tick, true, &mut command);
            sim.stop(tick, motion, &mut command);
            assert!(!command.fire_primary && !command.fire_secondary);
            command.throttle
        };
        let run = super::RUN_LEAD;
        assert_eq!(at(run - 1, moving), 0.0);
        assert_eq!(at(run, stopped), 1.0);
        assert_eq!(at(run + ticks(1.5) - 1, stopped), 1.0);
        assert_eq!(at(run + ticks(1.5), moving), -1.0);
        assert_eq!(at(run + ticks(1.5) + 1, None), -1.0);
        assert_eq!(at(run + ticks(1.5) + 2, stopped), 0.0);
        assert_eq!(at(run + ticks(1.5) + 3, moving), 0.0);
    }

    /// A SHUTTLE TURNS ON THE HULL'S PLACE, UNDER ITS HELD SPEED: the hosted pricing workloads
    /// (`scripts/aws/drive/`) count on the hull returning over the ground of its first leg, which
    /// timed legs do not give (reverse is slower), on a return that still turns when the hull has
    /// drifted wide of its start, and on a demand that falls to none at the held speed either
    /// way. Fixture reach, places and speeds; the band and the home distance are the driver's.
    #[test]
    fn a_shuttle_turns_at_its_reach_and_at_its_start() {
        let script =
            super::Script::parse("(server_drives: true, drive: Shuttle(reach_m: 20.0, hold_m_s: 4.0), spawn_poses: [(at: (0, 0), rot: (0, 0, 0, 1))])").unwrap();
        let mut sim = super::SimulateInput::new(&script);
        let mut at = |tick, along: f32, wide: f32, speed: f32| {
            let pose = (Vec3::new(wide, 0.0, -along), Quat::IDENTITY);
            let command = sim
                .drive_tick(tick, pose, Some(Vec3::X * speed), |_, _| f32::NEG_INFINITY)
                .expect("a hull near its line is not lost");
            assert!(!command.fire_primary && !command.fire_secondary);
            (command.throttle, command.steer)
        };
        let (run, band, home) = (
            super::RUN_LEAD,
            super::HOLD_BAND_M_S,
            super::SHUTTLE_ARRIVAL_M,
        );
        assert_eq!(at(run - 1, 5.0, 0.0, 0.0), (0.0, 0.0));
        // The lead's end is the start: the hull stood 5 m along, so it turns 25 m along.
        assert_eq!(at(run, 5.0, 0.0, 0.0), (1.0, 0.0));
        assert_eq!(at(run + 1, 24.9, 0.0, 4.0), (0.0, 0.0));
        assert_eq!(at(run + 2, 25.0, 0.0, 4.0 - 0.5 * band), (-0.5, 0.0));
        assert_eq!(at(run + 3, 5.0 + 1.5 * home, 0.0, 0.0), (-1.0, 0.0));
        assert_eq!(at(run + 4, 5.0 + home, 0.0, 0.0), (1.0, 0.0));
        // A return that misses home turns only beyond the nearest distance plus overshoot.
        assert_eq!(at(run + 5, 25.0, 0.0, 0.0), (-1.0, 0.0));
        assert_eq!(at(run + 6, 5.0, 3.0, 0.0), (-1.0, 0.0));
        let overshoot = super::SHUTTLE_OVERSHOOT_M;
        assert_eq!(at(run + 7, 5.0, 3.0 + overshoot, 0.0), (-1.0, 0.0));
        assert_eq!(at(run + 8, 5.0, 3.0 + 1.01 * overshoot, 0.0), (1.0, 0.0));
    }

    /// ONCE THE REACH TURN IS COMMANDED, THE SHUTTLE STAYS IN REVERSE WHILE THE HULL BRAKES PAST
    /// ITS REACH: a forward hull keeps travelling outward after the turn, rocking back on its
    /// suspension as it brakes, and the hosted pricing (`scripts/aws/drive/`) counts on one turn
    /// per leg. A mutant reading an overrun past the hysteresis margin as a missed arrival drives
    /// outward again for a tick; one reading it as a recession from the return, or ending the
    /// overrun at the hull's first rock back, loses the hull ([`super::Leg::Lost`]). Fixture
    /// reach and places; the margin is the driver's.
    #[test]
    fn a_shuttle_braking_past_its_reach_keeps_its_return() {
        let script = Script::parse(
            "(server_drives: true, drive: Shuttle(reach_m: 20.0, hold_m_s: 4.0), \
             spawn_poses: [(at: (0, 0), rot: (0, 0, 0, 1))])",
        )
        .unwrap();
        let mut sim = SimulateInput::new(&script);
        let mut throttle = |tick, along: f32| {
            let pose = (Vec3::new(0.0, 0.0, -along), Quat::IDENTITY);
            sim.drive_tick(tick, pose, None, |_, _| f32::NEG_INFINITY)
                .unwrap_or_else(|| panic!("tick {tick}, {along} m along: lost"))
                .throttle
        };
        let overshoot = super::SHUTTLE_OVERSHOOT_M;
        assert_eq!(throttle(RUN_LEAD, 0.0), 1.0);
        assert_eq!(throttle(RUN_LEAD + 1, 20.0), -1.0);
        // The overrun, with a rock back of a centimetre inside it.
        for (k, overrun) in [0.5, 1.5, 1.49, 3.0, 3.2].into_iter().enumerate() {
            let tick = RUN_LEAD + 2 + k as u32;
            assert_eq!(
                throttle(tick, 20.0 + overrun * overshoot),
                -1.0,
                "{overrun}"
            );
        }
        // Back inside the reach, then home: the return closes.
        assert_eq!(throttle(RUN_LEAD + 7, 19.0), -1.0);
        assert_eq!(throttle(RUN_LEAD + 8, super::SHUTTLE_ARRIVAL_M), 1.0);
    }

    /// A SHUTTLE LOSES ONLY A HULL THAT RECEDES FROM ITS RETURN OUTSIDE ITS REACH, AND HOLDS IT
    /// FROM THEN ON: the drive reader (`scripts/aws/drive_price.py`) marks a run INVALID from the
    /// tick a tank row says so. A hull carried sideways from its return's nearest approach outside
    /// its reach is lost on the tick its recession passes [`super::SHUTTLE_OVERSHOOT_M`], and held
    /// wherever it then stands; one carried as far from an approach just inside its reach has
    /// missed its origin, and goes out again. A forward rock of a millimetre on the way keeps the
    /// recession before it. A mutant without the lost state drives the carried hull on; one
    /// ignoring the margin loses it a tick early; one setting the approach where the hull stands
    /// at a forward rock never loses it; one releasing a lost hull drives it again inside its
    /// reach; one losing a hull that missed inside its reach, or judging the reach on where the
    /// hull stands rather than its nearest approach, stops a working shuttle. Fixture reach and
    /// places; the margin is the driver's.
    #[test]
    fn a_shuttle_loses_a_hull_receding_from_its_return_outside_its_reach() {
        let script = Script::parse(
            "(server_drives: true, drive: Shuttle(reach_m: 20.0, hold_m_s: 4.0), \
             spawn_poses: [(at: (0, 0), rot: (0, 0, 0, 1))])",
        )
        .unwrap();
        let overshoot = super::SHUTTLE_OVERSHOOT_M;
        // How far sideways of a point `nearest` along the line the hull stands `overshoot` farther.
        let edge = |nearest: f32| ((nearest + overshoot).powi(2) - nearest.powi(2)).sqrt();
        // Fixture: a braking overrun to 20.5 m and a rock back, or a return to 19.5 m.
        for (approach, lost) in [(&[20.5, 20.4][..], true), (&[19.5][..], false)] {
            let mut sim = SimulateInput::new(&script);
            let mut tick = RUN_LEAD;
            let mut drive = |along: f32, wide: f32| {
                let pose = (Vec3::new(wide, 0.0, -along), Quat::IDENTITY);
                let command = sim.drive_tick(tick, pose, None, |_, _| f32::NEG_INFINITY);
                tick += 1;
                command.map(|command| command.throttle)
            };
            assert_eq!(drive(0.0, 0.0), Some(1.0));
            assert_eq!(drive(20.0, 0.0), Some(-1.0));
            for &along in approach {
                assert_eq!(drive(along, 0.0), Some(-1.0));
            }
            let nearest = *approach.last().unwrap();
            assert_eq!(drive(nearest, 0.6 * edge(nearest)), Some(-1.0));
            let rocked = nearest + 0.001;
            assert_eq!(drive(rocked, 0.6 * edge(nearest)), Some(-1.0));
            assert_eq!(drive(rocked, 0.99 * edge(nearest)), Some(-1.0));
            let carried = drive(rocked, 1.01 * edge(nearest));
            if lost {
                assert_eq!(carried, None, "lost past the margin");
                assert_eq!(drive(5.0, 0.0), None, "held inside its reach");
            } else {
                assert_eq!(carried, Some(1.0), "a miss goes out again");
            }
        }
    }

    /// A SHUTTLE BRINGS ITS HULL BACK, WHATEVER WAY A HEAP TURNED IT: turned to any heading on its
    /// way out, at its reach or on its way back, a hull the shuttle drives stays within its reach
    /// of its origin and goes on shuttling; a turn back takes the short way and ends facing along
    /// its line; and a hull at a construction, turned no more than [`super::SHUTTLE_TURN_BACK`], is never
    /// steered, so a working hull's legs go on unbroken. A mutant without the turn back drives off from its
    /// reach; one steering the wrong way turns the long way round; one that never ends a turn
    /// back spins on. Fixture: a hull past its run-up that moves where it points and turns on the
    /// spot, at fixture rates.
    #[test]
    fn a_shuttle_brings_its_hull_back_from_any_heading() {
        use std::f32::consts::{PI, TAU};
        let (reach, speed, rate) = (20.0, 4.0, 0.1); // Fixture: m, m/s, rad/s.
        let dt = crate::sim_tick::SIM_STEP.dt();
        let script = Script::parse(&format!(
            "(server_drives: true, drive: Shuttle(reach_m: {reach}, hold_m_s: {speed}), \
             spawn_poses: [(at: (0, 0), rot: (0, 0, 0, 1))])"
        ))
        .unwrap();
        // The line's heading is −Z; a yaw about +Y off it, wrapped to ±π.
        let wrap = |yaw: f32| (yaw + PI).rem_euclid(TAU) - PI;
        // The hull reaches its reach 5 s out (fixture reach over fixture speed).
        let phases = [ticks(2.0), ticks(5.0) + 1, ticks(7.0)];
        for degrees in (-180..180).step_by(20) {
            for phase in phases {
                let mut sim = SimulateInput::new(&script);
                let turned = (degrees as f32).to_radians();
                let (mut at, mut yaw, mut through) = (Vec3::ZERO, 0.0_f32, 0.0_f32);
                let (mut legs, mut way) = (0, 0.0_f32);
                for t in RUN_LEAD..RUN_LEAD + ticks(120.0) {
                    if t == RUN_LEAD + phase {
                        yaw += turned;
                    }
                    let rotation = Quat::from_rotation_y(yaw);
                    let command = sim
                        .drive_tick(t, (at, rotation), None, |_, _| f32::NEG_INFINITY)
                        .expect("a hull that moves where it points is not lost");
                    at += rotation * Vec3::NEG_Z * command.throttle * speed * dt;
                    // Positive steer turns right: clockwise seen from above, −Y.
                    yaw -= command.steer * rate * dt;
                    through += command.steer.abs() * rate * dt;
                    assert!(
                        at.length() <= reach + speed * dt,
                        "{degrees}° at {phase} ticks, tick {t}: {at}"
                    );
                    if command.throttle != 0.0 && command.throttle.signum() != way {
                        (legs, way) = (legs + 1, command.throttle.signum());
                    }
                }
                let case = format!("{degrees}° at {phase} ticks");
                assert!(legs > 4, "{case}: {legs} legs");
                if turned.abs() < super::SHUTTLE_TURN_BACK {
                    assert_eq!(through, 0.0, "{case}");
                } else {
                    assert!(
                        through <= wrap(turned).abs() + rate * dt,
                        "{case}: {through}"
                    );
                    assert!(wrap(yaw).abs() <= rate * dt, "{case}: {yaw}");
                }
            }
        }
    }

    /// THE DRIVER KEEPS ITS LINE TO THE CONSTRUCTION AND LEAVES THE CONTACT ALONE: a ram and a
    /// shuttle, on every leg, stay within half a hull's width of the line they were laid on though the
    /// ground turns the hull off its course and carries it aside, and past the run-up they steer
    /// nothing. The runners (`scripts/perf/ground.py`) stand each house on that line and read what it
    /// does to the hull. A mutant that never steers, steers the wrong way in reverse or holds the
    /// heading alone leaves the line; one that never lets go steers against the contact. Fixture: a hull
    /// that moves where it points, on ground that turns it by the greatest rate a village ram showed on a
    /// slope of a tenth, at fixture rates of turn and slide.
    #[test]
    fn a_driven_hull_keeps_its_line_up_to_the_construction() {
        let (speed, rate): (f32, f32) = (4.0, 0.1); // Fixture: m/s, and rad/s at the driver's press.
        let (turned, slid) = (0.0033, 0.02); // Fixture: rad and m aside for each metre driven.
        let run_up = 45.0; // Fixture: m.
        let dt = crate::sim_tick::SIM_STEP.dt();
        for drive in [
            "drive: Ram(hold_m_s: Full)",
            "server_drives: true, drive: Shuttle(reach_m: 50.0, hold_m_s: 4.0), \
             spawn_poses: [(at: (0, 0), rot: (0, 0, 0, 1))]",
        ] {
            let mut sim = SimulateInput::new(&Script::parse(&format!("({drive})")).unwrap());
            // Off every world axis.
            let (origin, laid) = (Vec3::new(30.0, 0.0, -80.0), Quat::from_rotation_y(0.7));
            let (mut at, mut yaw) = (origin, 0.0_f32);
            let (mut steered, mut back) = (0, 0);
            for t in RUN_LEAD..RUN_LEAD + ticks(60.0) {
                let rotation = laid * Quat::from_rotation_y(yaw);
                let command = sim
                    .drive_tick(t, (at, rotation), None, |from, heading| {
                        assert!(from == origin && heading.distance(laid * Vec3::NEG_Z) < 1e-5);
                        run_up
                    })
                    .expect("a hull on its line is not lost");
                let place = laid.inverse() * (at - origin);
                if -place.z > run_up {
                    assert_eq!(command.steer, 0.0, "{drive}: {place}");
                } else {
                    assert!(place.x.abs() < 1.7, "{drive}: {place}");
                    // `shuttle_tanks` in scripts/aws/drive_price.py takes full steering for a turn back.
                    assert!(command.steer.abs() < 1.0, "{drive}: {place}");
                    steered += u32::from(command.steer != 0.0);
                    back += u32::from(command.throttle < 0.0);
                }
                let run = command.throttle * speed * dt;
                at += rotation * Vec3::new(slid * run.abs(), 0.0, -run);
                yaw += turned * run.abs();
                if command.steer != 0.0 {
                    // Positive steer turns right: clockwise seen from above, −Y.
                    yaw -= rate.copysign(command.steer) * dt;
                }
            }
            assert!(steered > 0, "{drive}: the ground turns the hull");
            assert_eq!(back > 0, drive.contains("Shuttle"), "{drive}");
        }
    }

    /// THE RUN-UP ENDS WHERE A HULL CAN FIRST TOUCH A CONSTRUCTION: at the nearest outline its line
    /// meets, a contact radius short of it; one beside the line or behind the hull ends nothing. A mutant
    /// that takes the last outline or counts one behind the hull holds the line into the contact or not
    /// at all; one that takes a turned house's box along the world's axes, or turns it the wrong way, ends
    /// a drive along a street that runs askew at the first house beside it.
    #[test]
    fn the_run_up_ends_a_contact_radius_short_of_the_first_construction_on_the_line() {
        use bevy::ecs::system::RunSystemOnce;
        use bevy::prelude::{Transform, World};
        let lineup = Lineup::of_every_shipped_kind();
        let radius = lineup.contact_radius();
        // Fixture: a house 4 m wide, 10 m long and 3 m high, and a street 30 degrees off the axes.
        let house = |at: Vec3, yaw: f32| {
            Transform::from_translation(at + Vec3::Y * 1.5)
                .with_rotation(Quat::from_rotation_y(yaw))
                .with_scale(Vec3::new(4.0, 3.0, 10.0))
        };
        let on_z = |x: f32, z: f32| house(Vec3::new(x, 0.0, z), 0.0);
        let askew = Quat::from_rotation_y(30f32.to_radians());
        let street = |x: f32, z: f32, yaw: f32| {
            house(askew * Vec3::new(x, 0.0, z), (30.0 + yaw).to_radians())
        };
        let [north, along] = [Vec3::NEG_Z, askew * Vec3::NEG_Z];
        let mut world = World::new();
        world.insert_resource(lineup);
        for (standing, heading, expected) in [
            (vec![], north, f32::INFINITY),
            (vec![on_z(0.0, -60.0)], north, 60.0 - 5.0 - radius),
            (
                vec![on_z(0.0, -90.0), on_z(0.0, -60.0)],
                north,
                60.0 - 5.0 - radius,
            ),
            (vec![on_z(2.5 + radius, -60.0)], north, f32::INFINITY),
            (vec![on_z(0.0, 60.0)], north, f32::INFINITY),
            (vec![street(2.5 + radius, -60.0, 0.0)], along, f32::INFINITY),
            (vec![street(0.0, -60.0, 0.0)], along, 60.0 - 5.0 - radius),
            (vec![street(0.0, -60.0, 90.0)], along, 60.0 - 2.0 - radius),
        ] {
            world.insert_resource(crate::world::SpawnObstacles::standing(&standing, None));
            let metres = world
                .run_system_once(move |run_up: super::RunUp| run_up.metres(Vec3::ZERO, heading))
                .unwrap();
            assert!(
                metres == expected || (metres - expected).abs() < 1e-3,
                "{standing:?}: {metres} m, not {expected}"
            );
        }
    }

    use core::time::Duration;

    use lightyear::core::time::Instant;

    use bevy::math::{Quat, Vec2, Vec3};

    use super::{
        Aim, BurstSpec, Drive, FireInterval, RUN_LEAD, Script, ScriptTimeout,
        SeededRecvConditioner, SimulateInput, SpawnPose, WATCHDOG_SLACK, parse_env_flag,
    };
    use crate::battle_mode::Lineup;
    use crate::command::{AimIntent, TankCommand};

    /// A scripted round falls short unless every system that sends a script's aim raises it for its
    /// range (`aim::laying::ScriptedLay`): the default aim, level with the hull, goes out this much
    /// higher.
    fn assert_raised(aim: Option<AimIntent>) {
        let Some(AimIntent::HullLocal(point)) = aim else {
            panic!("the script aims off the hull: {aim:?}");
        };
        let climb = crate::tank::ServoRole::Pitch.toward(point);
        assert!((climb - crate::tests::FALL).abs() < 1e-5, "{aim:?}");
    }

    /// The server's player and its recorder open on one population, a pose per tank, clients'
    /// and scripted bots' together (`scripts/aws/drive_price.py` counts both), and combat opens
    /// only on a client: refuse at startup a script with no recorder, a pose count off the
    /// recorder's, or one that leaves no pose to a client, naming the levers to change.
    #[test]
    fn server_population_is_a_pose_per_recorded_tank_with_one_left_to_a_client() {
        use super::super::{loadtest::LEVER as LOADTEST, server::BOT_LEVER};
        let poses = |count| vec![(Vec2::ZERO, Quat::IDENTITY); count];
        for (count, bots, recorded) in [(2, 0, 2), (2, 1, 2), (60, 58, 60)] {
            let admitted = super::ScriptedBotPoses::admit(&poses(count), bots, Some(recorded));
            assert_eq!(admitted.unwrap().poses().len(), bots as usize);
        }
        for (count, bots, recorded) in [(2, 2, 2), (2, 3, 2), (2, 0, 1), (2, 0, 3), (60, 58, 58)] {
            let error = super::ScriptedBotPoses::admit(&poses(count), bots, Some(recorded))
                .unwrap_err()
                .to_string();
            assert!(
                error.starts_with(&format!("{}=", super::VARIABLE)),
                "{error}"
            );
            assert!(
                error.contains(LOADTEST) && error.contains(BOT_LEVER),
                "{error}"
            );
        }
        let unrecorded = super::ScriptedBotPoses::admit(&poses(2), 0, None).unwrap_err();
        assert_eq!(unrecorded, super::LeverError::ServerDriveUnrecorded);
        assert!(unrecorded.to_string().contains(LOADTEST), "{unrecorded}");
        let error = Script::parse("(drive: Shuttle(reach_m: 20, hold_m_s: 4))").unwrap_err();
        assert!(
            matches!(error, super::ScriptError::Invalid { field: "drive", .. }),
            "{error}"
        );
    }

    /// Bots circle unless a `server_drives` script stands them: [`super::ScriptedBotPoses`] exists
    /// only under one. A mutant installing it for any script hands circling bots a script's poses.
    #[test]
    fn bots_take_script_poses_only_under_a_server_driven_script() {
        let poses =
            "spawn_poses: [(at: (0, 0), rot: (0, 0, 0, 1)), (at: (10, 0), rot: (0, 0, 0, 1))]";
        for (text, scripted) in [
            (None, false),
            (Some(format!("(drive: Idle, {poses})")), false),
            (
                Some(format!("(server_drives: true, drive: Idle, {poses})")),
                true,
            ),
        ] {
            let script = text.map(|text| Script::parse(&text).unwrap());
            let mut app = bevy::app::App::new();
            super::super::loadtest::admitted_fixture(&mut app, 2);
            app.insert_resource(Lineup::of_every_shipped_kind());
            super::install_server_drive(&mut app, script.as_ref(), 1);
            let installed = app.world().contains_resource::<super::ScriptedBotPoses>();
            assert_eq!(installed, scripted, "{script:?}");
        }
    }

    /// [`super::ScriptedBotPoses`] takes the last poses. A mutant handing bots the first poses
    /// spawns a bot on a client's tank.
    #[test]
    fn scripted_bots_take_the_last_poses_after_the_clients() {
        let script = Script::parse(
            "(server_drives: true, drive: Idle, spawn_poses: [(at: (0, 0), rot: (0, 0, 0, 1)), \
             (at: (10, 0), rot: (0, 0, 0, 1)), (at: (20, 0), rot: (0, 1, 0, 0))])",
        )
        .unwrap();
        let admit = |bots| super::ScriptedBotPoses::admit(&script.poses(), bots, Some(3));
        let bots = admit(2).unwrap();
        assert_eq!(
            bots.poses().iter().map(|(at, _)| *at).collect::<Vec<_>>(),
            [Vec2::new(10.0, 0.0), Vec2::new(20.0, 0.0)]
        );
        assert!((bots.poses()[1].1 * Vec3::NEG_Z).distance(Vec3::Z) < 1e-6);
        assert!(admit(0).unwrap().poses().is_empty());
    }

    /// A TRAJECTORY'S NUDGE MOVES EVERY TANK'S START AND TURNS NONE: the drive runner samples a
    /// workload's trajectories by nudging its spawns (`scripts/aws/drive_price.py`, `nudges_m`),
    /// so a client's pose and a scripted bot's both move by it. A mutant handing the bots the
    /// authored poses samples a mixed world. Fixture poses and nudge.
    #[test]
    fn a_spawn_nudge_moves_every_pose() {
        let poses =
            "spawn_poses: [(at: (0, 0), rot: (0, 0, 0, 1)), (at: (10, 0), rot: (0, 1, 0, 0))]";
        let nudged = Script::parse(&format!(
            "(server_drives: true, drive: Idle, {poses}, spawn_nudge_m: (0.001, -0.002))"
        ))
        .unwrap();
        let authored = Script::parse(&format!("(server_drives: true, drive: Idle, {poses})"))
            .unwrap()
            .poses();
        let nudge = Vec2::new(0.001, -0.002);
        let moved: Vec<_> = (authored.iter())
            .map(|&(at, rot)| (at + nudge, rot))
            .collect();
        assert_eq!(nudged.poses(), moved);
        let mut app = bevy::app::App::new();
        super::super::loadtest::admitted_fixture(&mut app, 2);
        app.insert_resource(Lineup::of_every_shipped_kind());
        super::install_server_drive(&mut app, Some(&nudged), 1);
        let bots = app.world().resource::<super::ScriptedBotPoses>();
        assert_eq!(bots.poses(), &moved[1..]);
    }

    /// Pricing keeps the initial lives: a replacement or extra link must refuse, while an
    /// existing tank retains its driver. Reusing the first driver would hide a changed workload.
    #[test]
    fn a_new_scripted_tank_after_admission_is_operator_input() {
        use bevy::prelude::*;
        let mut world = World::new();
        let first = world.spawn_empty().id();
        let second = world.spawn_empty().id();
        let mut drive = super::ServerDrive {
            drivers: vec![SimulateInput::new(&Script::default())],
            owners: default(),
        };
        assert!(drive.driver(first).is_ok());
        assert!(drive.driver(first).is_ok());
        assert!(matches!(
            drive.driver(second),
            Err(super::LeverError::ScriptedPopulationChanged)
        ));
        world.despawn(first);
        let replacement = world.spawn_empty().id();
        let error = drive.driver(replacement).err().unwrap();
        assert_eq!(error, super::LeverError::ScriptedPopulationChanged);
        assert!(error.to_string().contains(super::VARIABLE), "{error}");
    }

    /// A SERVER-DRIVEN SCRIPT OWNS EVERY TANK'S COMMAND, A PLAYER'S AND A BOT'S ALIKE, FROM THE
    /// TICK ALL OF THEM STAND: the hosted pricing (`scripts/aws/drive/`) pairs two runs tick by
    /// tick, which holds only while no link's command and no bot brain reaches a tank and no tank
    /// moves before the last one stands, and its scripted tanks count as players only if the script
    /// drives them as it drives a player's. A mutant that leaves the link's command in place,
    /// drives only linked tanks, or counts ticks from the first tank, steps a different world each
    /// run.
    #[test]
    fn a_server_driven_script_replaces_every_tanks_command_once_every_tank_stands() {
        use crate::command::ParsedTankCommand;
        use bevy::prelude::*;
        // FIXTURE: a link's own command, written where the input bridge writes it, and a bot's
        // own, written by its brain; both after the parse.
        fn own_command(mut tanks: Query<(&mut TankCommand, &mut ParsedTankCommand)>) {
            for (mut raw, mut parsed) in &mut tanks {
                raw.throttle = -1.0;
                *parsed = ParsedTankCommand::try_from(*raw).expect("a finite fixture command");
            }
        }
        let script = Script::parse(
            "(server_drives: true, drive: Ram(throttle_s: 0.125, hold_m_s: Full), spawn_poses: \
             [(at: (0, 0), rot: (0, 0, 0, 1)), (at: (50, 0), rot: (0, 0, 0, 1)), (at: (100, 0), rot: (0, 0, 0, 1))])",
        )
        .unwrap();
        let mut app = App::new();
        app.insert_resource(Lineup::of_every_shipped_kind())
            .init_resource::<crate::world::SpawnObstacles>();
        super::mount_server_drive(&mut app, script);
        super::super::loadtest::admitted_fixture(&mut app, 3);
        app.add_systems(
            FixedUpdate,
            own_command.in_set(super::super::input_arrival::InputBridge),
        );
        fn open_combat(mut battle: Query<&mut super::super::battle::BattleState>) {
            *battle.single_mut().unwrap() = super::super::battle::BattleState::combat_fixture();
        }
        app.add_systems(
            FixedUpdate,
            open_combat.in_set(super::super::server::BattleCycle),
        );
        app.world_mut()
            .spawn(super::super::battle::BattleState::default());
        let tank = |app: &mut App| {
            let tank = app
                .world_mut()
                .spawn((
                    crate::tank::Tank,
                    crate::CombatantId(1),
                    TankCommand::default(),
                    ParsedTankCommand::hold(),
                    avian3d::prelude::LinearVelocity::ZERO,
                    avian3d::prelude::Position::default(),
                    avian3d::prelude::Rotation::default(),
                ))
                .id();
            crate::tests::rig_on(app.world_mut(), tank);
            tank
        };
        let linked_tank = |app: &mut App| {
            let owner = app.world_mut().spawn_empty().id();
            let tank = tank(app);
            app.world_mut()
                .entity_mut(tank)
                .insert(lightyear::prelude::ControlledBy {
                    owner,
                    lifetime: Default::default(),
                });
            tank
        };
        // A bot stands before any client joins.
        let bot = tank(&mut app);
        let first = linked_tank(&mut app);
        // Longer than the lead: a count from the first tank would have it driving by now.
        for _ in 0..=RUN_LEAD {
            app.world_mut().run_schedule(FixedUpdate);
        }
        for tank in [bot, first] {
            let parsed = *app.world().get::<ParsedTankCommand>(tank).unwrap();
            assert!(parsed.held() && parsed.command().throttle == 0.0);
        }
        let second = linked_tank(&mut app);
        // The recorder counts admitted Tank roots. Controlled slots alone cannot open the script.
        app.world_mut()
            .entity_mut(second)
            .remove::<crate::tank::Tank>();
        for _ in 0..=RUN_LEAD {
            app.world_mut().run_schedule(FixedUpdate);
            for tank in [bot, first] {
                assert!(app.world().get::<ParsedTankCommand>(tank).unwrap().held());
            }
        }
        app.world_mut().entity_mut(second).insert(crate::tank::Tank);
        for _ in 0..RUN_LEAD {
            app.world_mut().run_schedule(FixedUpdate);
            for tank in [bot, first, second] {
                let parsed = *app.world().get::<ParsedTankCommand>(tank).unwrap();
                assert!(!parsed.held() && parsed.command().throttle == 0.0);
            }
        }
        app.world_mut().run_schedule(FixedUpdate);
        for tank in [bot, first, second] {
            let command = app.world().get::<TankCommand>(tank).unwrap();
            assert_eq!(command.throttle, 1.0);
            assert_raised(command.aim);
        }
        for refused in [
            "(server_drives: true)",
            "(server_drives: true, drive: Idle)",
            "(server_drives: true, spawn_poses: [(at: (0, 0), rot: (0, 0, 0, 1))])",
        ] {
            assert!(Script::parse(refused).is_err(), "{refused}");
        }
    }

    /// EVERY FIELD OF THE GRAMMAR PARSES TO ITS OWN SLOT, bare or as `Some(…)`, and integers stand
    /// for floats: the runners write scripts by hand and from shell values (`aim: Point(($aim))`),
    /// and the client and server read each slot unchecked.
    #[test]
    fn a_full_script_parses_every_field() {
        let script = Script::parse(
            "(tank: \"a_tank\", duration_s: Some(32.0), drive: Fire(primary: true, secondary: true), \
             aim: Point((8, 1.2, -2)), range_m: 12, fire_at_s: 5.0, fire_interval: Every(2.0), fire_until_s: 28.0, \
             spawn_poses: [(at: (149.3, 293.9), rot: (0, 0, 0, 1))])",
        )
        .expect("a valid script");
        assert_eq!(
            script,
            Script {
                tank: Some("a_tank".into()),
                ticks: Some(ticks(32.0)),
                drive: Drive::Fire {
                    primary: true,
                    secondary: true,
                },
                aim: Aim::Point((8.0, 1.2, -2.0)),
                range_m: 12.0,
                fire_tick: ticks(5.0),
                fire_interval: FireInterval::Every(std::num::NonZeroU32::new(ticks(2.0)).unwrap()),
                fire_until: Some(ticks(28.0)),
                spawn_poses: vec![SpawnPose {
                    at: Vec2::new(149.3, 293.9),
                    rot: bevy::math::Quat::IDENTITY,
                }],
                ..Script::default()
            }
        );
        let sweep = Script::parse(
            "(drive: Idle, aim: Sweep(radius_m: 800, rate_rad_s: 1.28), duration_s: 4.0)",
        )
        .expect("valid");
        assert_eq!(
            (sweep.drive, sweep.aim, sweep.ticks),
            (
                Drive::Idle,
                Aim::Sweep {
                    radius_m: 800.0,
                    rate_rad_s: 1.28
                },
                Some(ticks(4.0))
            )
        );
    }

    /// AN EMPTY SCRIPT IS THE DEFAULT SESSION THE RUNNERS LEAN ON: the arc drive, 600 ticks, the
    /// downrange aim at 800 m, one click at tick 300, and no spawn override; the straight course
    /// runs 1280. A changed default silently changes every script that names only what it changes.
    #[test]
    fn an_empty_script_takes_the_documented_defaults() {
        let script = Script::parse("()").expect("an empty script");
        assert_eq!(script, Script::default());
        assert_eq!(script.drive, Drive::Arc);
        assert_eq!(script.aim, Aim::Point((200.0, 0.0, -800.0)));
        assert_eq!(
            (script.range_m, script.fire_tick, script.fire_interval),
            (800.0, ticks(5.0), FireInterval::default())
        );
        assert_eq!((script.ticks, &script.spawn_poses), (None, &vec![]));
        assert_eq!(SimulateInput::new(&script).total, ticks(10.0));
        let course = Script::parse("(drive: Straight)").expect("a course");
        assert_eq!(SimulateInput::new(&course).total, ticks(20.0));
    }

    /// A SCRIPT THAT CANNOT MEAN WHAT IT SAYS FAILS THE BOOT, NAMING ITS FIELD (ADR-0011): a typo,
    /// a fire workload with no trigger, a non-finite aim, one inside the command's box that raising it
    /// could take out, a sweep with no radius or no rate or either past its bound, a range that is not
    /// positive, a degenerate spawn rotation, an `Every` spacing under two ticks (none, or
    /// `EveryTick`'s), a spawn nudge a player could see, one that is not finite, or one that moves no
    /// spawn coordinate. Each nudge but the last stands its pose at the origin, where any nudge moves
    /// a coordinate.
    #[test]
    fn a_script_outside_its_domain_is_refused_naming_the_field() {
        const ORIGIN: &str = "spawn_poses: [(at: (0, 0), rot: (0, 0, 0, 1))]";
        let visible = super::super::contact_census::VISIBLE_MOTION_M;
        let limit = *crate::aim::AIM_LIMIT;
        for (text, field) in [
            ("(tick: 5)", "tick"),
            ("(drive: Fire())", "drive"),
            (
                "(aim: Sweep(radius_m: -800, rate_rad_s: 1))",
                "aim.radius_m",
            ),
            (
                "(aim: Sweep(radius_m: 1e30, rate_rad_s: 1))",
                "aim.radius_m",
            ),
            (
                "(aim: Sweep(radius_m: 800, rate_rad_s: 1e30))",
                "aim.rate_rad_s",
            ),
            (
                "(aim: Sweep(radius_m: 800, rate_rad_s: 0))",
                "aim.rate_rad_s",
            ),
            ("(aim: Point((1.0, 1e39, 0.0)))", "aim"),
            ("(aim: World((1.0, 1e30, 0.0)))", "aim"),
            (
                &format!("(aim: Point(({0}, 0.0, {0})))", 0.8 * limit),
                "aim",
            ),
            (&format!("(aim: World((0.0, 0.0, {})))", 0.8 * limit), "aim"),
            ("(drive: Pivot(steer: 0.0))", "drive.steer"),
            ("(drive: Pivot(steer: 1.5))", "drive.steer"),
            ("(range_m: 0.0)", "range_m"),
            (
                "(spawn_poses: [(at: (0.0, 0.0), rot: (0.0, 0.0, 0.0, 0.0))])",
                "spawn_poses",
            ),
            (
                &format!(
                    "(drive: Shuttle(reach_m: {}, hold_m_s: 4.0))",
                    super::SHUTTLE_ARRIVAL_M + super::SHUTTLE_OVERSHOOT_M
                ),
                "drive.reach_m",
            ),
            (
                "(drive: Shuttle(reach_m: 20.0, hold_m_s: 0.0))",
                "drive.hold_m_s",
            ),
            ("(drive: Forward)", "Forward"),
            ("(fire_interval: Every(0.0))", "fire_interval"),
            (
                &format!(
                    "(fire_interval: Every({}))",
                    crate::sim_tick::SIM_STEP.dt_f64()
                ),
                "fire_interval",
            ),
            (
                &format!("(spawn_nudge_m: ({visible}, 0), {ORIGIN})"),
                "spawn_nudge_m",
            ),
            (
                &format!("(spawn_nudge_m: (NaN, 0), {ORIGIN})"),
                "spawn_nudge_m",
            ),
            (
                &format!("(spawn_nudge_m: ({0}, {0}), {ORIGIN})", 0.8 * visible),
                "spawn_nudge_m",
            ),
            // Fixture: 300 m, where an f32 coordinate steps 2^-15 m, past the nudge.
            (
                "(spawn_nudge_m: (1e-6, 0), spawn_poses: [(at: (300, 300), rot: (0, 0, 0, 1))])",
                "spawn_nudge_m",
            ),
        ] {
            let error = Script::parse(text).expect_err("the script is refused");
            assert!(
                error.to_string().contains(field),
                "{text}: {error:?} names no `{field}`"
            );
        }
    }

    /// A range table ends with its sight's scale, and past its end the aim is raised for the end: a
    /// script that asks for more would shoot short with nothing said. Mutants: no bound; one tank's
    /// table read for another's.
    #[test]
    fn a_script_range_past_its_tanks_table_is_refused_naming_the_limit() {
        for kind in crate::kind::shipped_kinds() {
            let reach = kind.body().views().gunner.main.reach();
            let ranged = |range_m| Script {
                range_m,
                ..Script::default()
            };
            assert!(ranged(reach).admit_range(kind).is_ok(), "{}", kind.id());
            let error = (ranged(reach + 1.0).admit_range(kind))
                .expect_err("a range past the table")
                .to_string();
            for named in [
                "range_m",
                &kind.id().to_string(),
                &reach.floor().to_string(),
            ] {
                assert!(error.contains(named), "{error:?} names no {named}");
            }
        }
    }

    /// Finite scaled rotations describe the same pose at the script edge. The server relies on
    /// receiving a unit quaternion even when squaring the authored magnitude would overflow or
    /// underflow. Fixture magnitudes exercise both numeric extremes.
    #[test]
    fn spawn_rotations_are_normalized_once_without_magnitude_overflow() {
        for magnitude in ["1e30", "1e-30"] {
            let text =
                format!("(spawn_poses: [(at: (0, 0), rot: (0, {magnitude}, 0, {magnitude}))])");
            let pose = Script::parse(&text).unwrap().spawn_poses[0];
            assert!(pose.rot.is_normalized());
            assert!((pose.rot * Vec3::NEG_Z).distance(Vec3::NEG_X) < 1e-5);
        }
    }

    /// A pivot turns the hull in place: the turret-cursor capture reads a turning hull under a
    /// world-held turret, which any throttle or trigger would turn into an arc or a recoil. The
    /// world aim keeps its frame, so the authority holds the place rather than a hull bearing.
    #[test]
    fn a_pivot_turns_in_place_under_a_world_aim() {
        // Fixture steer and world point.
        let mut sim = SimulateInput::new(
            &Script::parse("(drive: Pivot(steer: -0.5), aim: World((10.0, 2.0, -900.0)))").unwrap(),
        );
        let mut command = crate::command::TankCommand::default();
        for t in 0..sim.total {
            sim.write(t, true, &mut command);
            let steer = if t >= RUN_LEAD { -0.5 } else { 0.0 };
            assert_eq!((command.throttle, command.steer), (0.0, steer));
            assert!(!command.fire_primary && !command.fire_secondary);
            assert_eq!(
                command.aim,
                Some(AimIntent::World(Vec3::new(10.0, 2.0, -900.0)))
            );
        }
    }

    /// The game's damage model: shot captures must observe the final server echoes after the
    /// trigger is released, without extending the script or its watchdog.
    #[test]
    fn fire_window_leaves_a_neutral_observation_tail() {
        let mut sim = SimulateInput::new(&Script::parse(
            "(drive: Fire(primary: true, secondary: true), fire_at_s: 0.0, fire_interval: EveryTick, fire_until_s: 4.0, duration_s: 5.0)"
        ).unwrap()); // Fixture: both triggers would otherwise stay held.
        let mut command = crate::command::TankCommand::default();
        sim.write(ticks(4.0) - 1, true, &mut command);
        assert!(command.fire_primary && command.fire_secondary);
        for t in ticks(4.0)..sim.total {
            sim.write(t, true, &mut command);
            assert!(!command.fire_primary && !command.fire_secondary);
            assert!(command.aim.is_some(), "the observation tail keeps its aim");
        }
        let tick = crate::sim_tick::SIM_STEP.timestep; // Fixture timestep.
        sim.hold_slot(Duration::ZERO);
        sim.release(Duration::ZERO);
        assert_eq!(
            sim.timeout(tick * sim.total + WATCHDOG_SLACK + tick, tick),
            Some(ScriptTimeout::Completion)
        );
        let last_warmup = format!(
            "(drive: Fire(secondary: true), fire_until_s: {})",
            f64::from(super::FIRE_WARMUP + 1) * crate::sim_tick::SIM_STEP.dt_f64()
        );
        for text in [
            "(fire_until_s: 4.0)",
            "(drive: Fire(secondary: true), fire_until_s: 0.0)",
            "(drive: Fire(secondary: true), duration_s: 4.0, fire_until_s: 4.0)",
            &last_warmup,
            "(drive: Fire(primary: true), fire_at_s: 4.0, fire_until_s: 4.0)",
        ] {
            let error = Script::parse(text).expect_err("an empty firing window is refused");
            assert!(error.to_string().contains("fire_until"), "{text}: {error}");
        }
    }

    /// The game's damage-model capture boundary is a transition: both fixed-tick and Update
    /// watchdog calls can see completion before AppExit is consumed, but readers get one end row.
    #[test]
    fn repeated_watchdog_calls_record_one_capture_end() {
        use bevy::prelude::*;

        let path = std::env::temp_dir().join(format!(
            "overmatch-capture-end-{}.jsonl",
            std::process::id()
        ));
        let mut sim = SimulateInput::new(
            &Script::parse(&format!(
                "(duration_s: {})",
                2.0 * crate::sim_tick::SIM_STEP.dt_f64()
            ))
            .unwrap(),
        );
        sim.hold_slot(Duration::ZERO);
        sim.release(Duration::ZERO);
        sim.ticks = sim.total;
        let mut app = crate::net::client::refusals::scripted_app();
        app.insert_resource(sim)
            .insert_resource(crate::shot_trace::ShotTrace::for_test(&path, None));
        crate::net::client::install_script_watchdog(&mut app);
        app.update();
        app.update();
        assert!(matches!(
            app.world().resource::<SimulateInput>().clock,
            super::ScriptClock::Finished
        ));
        drop(app); // Drop flushes the trace before reading its rows.
        let text = std::fs::read_to_string(&path).unwrap();
        let rows: Vec<serde_json::Value> = text
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(
            rows.len(),
            1,
            "completion is emitted once, even before the app exits"
        );
        assert_eq!(rows[0]["k"], "capture_end");
        std::fs::remove_file(path).unwrap();
    }

    /// Frame runners must open on the frame rows' clock even when window initialization delays
    /// the first update. Fixture startup and release instants model that excluded interval.
    #[test]
    fn release_stamp_uses_the_frame_clock_after_a_delayed_first_update() {
        use bevy::prelude::{Real, Time};
        let start = std::time::Instant::now();
        let mut time = Time::<Real>::new(start);
        time.update_with_instant(start + Duration::from_secs(8));
        time.update_with_instant(start + Duration::from_secs(68));
        let stamp = super::release_stamp(3900, Duration::from_secs(68), &time);
        assert!(
            stamp.contains("app_s=68.000"),
            "the watchdog retains wall time: {stamp}"
        );
        assert!(
            stamp.ends_with("frame_s=60.000"),
            "the frame window excludes startup: {stamp}"
        );
    }

    /// Runners get a finite launch bound even after the slot arrives, and a separate execution
    /// bound proportional to script length. Repeated slot sightings cannot renew either bound.
    #[test]
    fn watchdog_bounds_launch_and_execution_from_release() {
        let tick = crate::sim_tick::SIM_STEP.timestep; // Fixture timestep.
        let mut sim = SimulateInput::new(&Script::parse("(duration_s: 100.0)").unwrap());
        assert_eq!(
            sim.timeout(WATCHDOG_SLACK + tick, tick),
            Some(ScriptTimeout::Release)
        );
        sim.hold_slot(Duration::from_secs(1));
        sim.hold_slot(Duration::from_secs(19));
        assert_eq!(
            sim.timeout(WATCHDOG_SLACK + tick, tick),
            Some(ScriptTimeout::Release)
        );
        let released = Duration::from_secs(2); // Fixture wall time.
        assert!(sim.release(released));
        assert!(!sim.release(released + tick));
        let deadline = released + tick * sim.total + WATCHDOG_SLACK;
        assert_eq!(sim.timeout(deadline, tick), None);
        assert_eq!(
            sim.timeout(deadline + tick, tick),
            Some(ScriptTimeout::Completion)
        );
    }

    /// A launch reads its map and its tanks before its first frame, and a drawing client builds its
    /// pipelines before it asks for a slot. Runners, which count no time of their own, rely on the
    /// launch bound not reading either as a stalled connection, and on it ending a client that gets
    /// no slot once it asks.
    #[test]
    fn the_launch_bound_opens_when_the_loads_end() {
        use crate::warm_up::WarmUp;
        use bevy::prelude::*;

        for draws in [false, true] {
            let mut app = App::new();
            app.insert_resource(SimulateInput::new(
                &Script::parse("(duration_s: 100.0)").unwrap(),
            ))
            .init_resource::<Time<Fixed>>()
            .init_resource::<lightyear::prelude::LocalTimeline>()
            .init_resource::<crate::net::client::ClosedConnection>();
            crate::net::client::install_script_watchdog(&mut app);
            let exit_at = |app: &mut App, since_launch: Duration| {
                let launch = std::time::Instant::now() - since_launch;
                app.insert_resource(Time::<Real>::new(launch));
                app.update();
                app.should_exit()
            };

            let mut loaded = WATCHDOG_SLACK * 2; // Fixture: a load longer than the bound.
            if draws {
                app.insert_resource(WarmUp::default());
            }
            assert_eq!(exit_at(&mut app, loaded), None, "draws: {draws}");
            if draws {
                loaded *= 2; // Fixture: a warm-up as long.
                assert_eq!(exit_at(&mut app, loaded), None);
                app.insert_resource(WarmUp::finished());
            }
            // Half the bound on each side of it, for a machine that runs this test slowly.
            assert_eq!(exit_at(&mut app, loaded + WATCHDOG_SLACK / 2), None);
            assert_eq!(
                exit_at(&mut app, loaded + WATCHDOG_SLACK * 3 / 2),
                Some(AppExit::error())
            );
        }
    }

    /// Measurement runners rely on combat and the operator barrier preserving script tick zero,
    /// including its first click; input release has no dependency on timeline synchronization.
    #[test]
    fn combat_and_the_workload_barrier_preserve_the_first_scripted_click() {
        use super::super::battle::{BattlePhase, BattleState, LateJoin};
        use super::super::input_arrival::{ClientInput, FrameInput};
        use crate::sim_tick::SimTick;
        use bevy::prelude::*;
        let mut app = App::new();
        app.insert_resource(SimulateInput::new(
            &Script::parse(&format!(
                "(drive: Fire(primary: true), fire_at_s: 0.0, duration_s: {})",
                2.0 * crate::sim_tick::SIM_STEP.dt_f64()
            ))
            .unwrap(),
        ))
        .init_resource::<Time<Real>>()
        .init_resource::<lightyear::prelude::LocalTimeline>()
        .init_resource::<ClientInput>()
        .init_resource::<FrameInput>()
        .init_resource::<crate::WeaponClock>()
        .insert_resource(Lineup::of_every_shipped_kind())
        .init_resource::<crate::world::SpawnObstacles>()
        .add_systems(FixedPreUpdate, super::buffer_input);
        // A one-weapon fixture tank whose primary is ready.
        let bore = app.world_mut().spawn(crate::tank::WeaponIndex(0)).id();
        app.world_mut().spawn((
            lightyear::prelude::Controlled,
            crate::tank::Rig {
                hull: bore,
                turret: bore,
                gunner_yaw: bore,
                gun: bore,
                muzzle: bore,
            },
            crate::tank::WeaponGate {
                weapons: vec![crate::tank::WeaponGateState::belt_of(1)],
                spare: 0,
            },
            crate::tests::tank_views(1.0),
        ));
        let battle = app.world_mut().spawn(BattleState::default()).id();
        for _ in 0..3 {
            app.world_mut().run_schedule(FixedPreUpdate);
            assert_eq!(app.world().resource::<SimulateInput>().ticks, 0);
            assert!(!app.world().resource::<FrameInput>().command.fire_primary);
        }
        app.world_mut()
            .get_mut::<BattleState>(battle)
            .unwrap()
            .phase = BattlePhase::Combat {
            ends_at: SimTick::new(100),
            late_join: LateJoin::Closed,
        };
        // Fixture: an absent runner signal holds; an existing source path releases without mutation.
        app.world_mut().resource_mut::<SimulateInput>().start =
            crate::cost::WorkloadStart::WaitingForFile(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("src/net/__input_arrival_test_workload_ready_absent"),
            );
        app.world_mut().run_schedule(FixedPreUpdate);
        assert_eq!(app.world().resource::<SimulateInput>().ticks, 0);
        app.world_mut().resource_mut::<SimulateInput>().start =
            crate::cost::WorkloadStart::WaitingForFile(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/net/harness.rs"),
            );
        app.world_mut().run_schedule(FixedPreUpdate);
        assert_eq!(app.world().resource::<SimulateInput>().ticks, 1);
        let command = &app.world().resource::<FrameInput>().command;
        assert!(
            !command.fire_primary,
            "script clicks are drained directly into the cumulative message queue"
        );
        assert_raised(command.aim);
        assert!(matches!(
            app.world().resource::<SimulateInput>().clock,
            super::ScriptClock::Released {
                first_fire_logged: true,
                ..
            }
        ));
    }

    /// EACH DRIVE PLAYS THE WORKLOAD ITS RUNNERS MEASURE: the arc demands nothing over the lead,
    /// drives and steers inside its window and clicks once at `fire_tick`, by default while it
    /// drives; idle never moves or fires; a fire workload stays put,
    /// holds the secondary only past its warmup and clicks a ready primary from `fire_tick`
    /// ([`a_fire_primary_clicks_once_per_readiness`]); the straight course never steers. The cost
    /// and pen cam runners read their deltas against these exact windows.
    #[test]
    fn each_drive_plays_its_workload() {
        let at = |text: &str, t: u32| {
            let mut sim = SimulateInput::new(&Script::parse(text).expect("valid"));
            let mut command = TankCommand::default();
            sim.write(t, true, &mut command);
            command
        };
        let (run, course) = (super::RUN_LEAD, Script::default());
        assert_eq!(at("()", run - 1).throttle, 0.0);
        let arc = at("()", run);
        assert_eq!(
            (arc.throttle, arc.steer, arc.fire_primary),
            (1.0, course.arc_steer, false)
        );
        let click = at("()", course.fire_tick);
        assert!(
            click.fire_primary
                && click.throttle == 1.0
                && !at("()", course.fire_tick + 1).fire_primary
        );
        assert_eq!(at("()", run + course.arc_ticks).throttle, 0.0);
        let idle = at("(drive: Idle)", 300);
        assert_eq!((idle.throttle, idle.fire_primary), (0.0, false));
        let fire = "(drive: Fire(primary: true, secondary: true), fire_at_s: 5.0, \
                    fire_interval: Every(4.0), aim: Point((8.0, 1.2, 2.2)))";
        assert!(
            !at(fire, super::FIRE_WARMUP).fire_secondary
                && at(fire, super::FIRE_WARMUP + 1).fire_secondary
        );
        assert!(!at(fire, ticks(5.0) - 1).fire_primary && at(fire, ticks(5.0)).fire_primary);
        assert_eq!(at(fire, 200).throttle, 0.0);
        assert_eq!(
            at(fire, 200).aim,
            Some(AimIntent::HullLocal(Vec3::new(8.0, 1.2, 2.2)))
        );
        assert_eq!(at("(drive: Straight)", 1000).steer, 0.0);
    }

    /// A FIRE PRIMARY CLICKS AS A PLAYER WAITING FOR READY DOES: from `fire_tick`, at least
    /// `fire_interval` apart, only on a ready weapon, and once per readiness, since the gate still
    /// reads ready until a click's answer arrives and a second click then would be wasted; the
    /// spacing's deadline never wraps, whatever the admitted interval. Shot runners rely on every
    /// click becoming a shot whatever the tank's reload (`scripts/shot/run-turret-cursor.py`).
    /// Fixture reloads either side of the interval, and a fixture answer delay.
    #[test]
    fn a_fire_primary_clicks_once_per_readiness() {
        // Fixture: spacing-limited and reload-limited fire, with an answer delay shorter than either.
        for (interval, reload_s) in [("Every(4.0)", 3.0), ("EveryTick", 0.25)] {
            let script = Script::parse(&format!(
                "(drive: Fire(primary: true), fire_at_s: 1.5, fire_interval: {interval}, duration_s: 16.0)"
            )).unwrap();
            let mut sim = SimulateInput::new(&script);
            let reload = ticks(reload_s);
            let answer = ticks(0.15);
            let mut last = None::<u32>;
            let mut clicks = Vec::new();
            let mut command = TankCommand::default();
            for t in 0..sim.total {
                let ready = last.is_none_or(|click| t < click + answer || t >= click + reload);
                sim.write(t, ready, &mut command);
                if command.fire_primary {
                    clicks.push(t);
                    last = Some(t);
                }
            }
            assert!(
                clicks.len() > 1,
                "fixture must exercise readiness after an answer"
            );
            assert_eq!(clicks[0], script.fire_tick);
            let spacing = if interval == "EveryTick" {
                reload
            } else {
                ticks(4.0).max(reload)
            };
            assert!(clicks.windows(2).all(|pair| pair[1] - pair[0] == spacing));
            assert!(
                clicks[clicks.len() - 1] + spacing >= sim.total,
                "clicks go on to the session's end"
            );
        }
        // The largest admitted spacing, from a click on tick 0: the next waits the whole spacing.
        let script = Script {
            drive: Drive::Fire {
                primary: true,
                secondary: false,
            },
            fire_tick: 0,
            fire_interval: FireInterval::Every(
                std::num::NonZeroU32::new(crate::sim_tick::TickSpan::MAX).unwrap(),
            ),
            ..Script::default()
        };
        let mut sim = SimulateInput::new(&script);
        let mut command = TankCommand::default();
        sim.write(0, true, &mut command);
        assert!(command.fire_primary);
        sim.write(1, false, &mut command);
        sim.write(crate::sim_tick::TickSpan::MAX - 1, true, &mut command);
        assert!(!command.fire_primary);
        sim.write(crate::sim_tick::TickSpan::MAX, true, &mut command);
        assert!(command.fire_primary);
        assert!(
            Script::parse(&format!(
                "(drive: Fire(primary: true), fire_interval: Every({}), duration_s: {})",
                f32::MAX,
                f32::MAX
            ))
            .is_err(),
            "authored durations outside the deadline horizon refuse at the script edge"
        );
    }

    /// THE WORKED SCRIPT THE MODULE DOC NAMES RUNS A CLIENT: it is the grammar's one example file,
    /// the one copied to write the next, so it parses and brings a tank the shipped Battle fields.
    #[test]
    fn the_example_script_parses() {
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/harness/idle.ron");
        let script = Script::load(&path).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(script.drive, Drive::Idle);
        let lineup = crate::battle_mode::BattleMode::shipped().lineup(crate::kind::shipped());
        crate::garage::Garage::stated(script.tank.as_deref(), &lineup)
            .unwrap_or_else(|error| panic!("{error}"));
    }

    /// Operator typos must fail instead of changing the workload. The pure parsers exercise the
    /// production edge without mutating this test process's environment.
    #[test]
    fn env_flag_value_parsing_truth_table() {
        for off in ["0", "false", "FALSE", "off", "no", "", "  false  ", "   "] {
            assert!(!parse_env_flag("FLAG", Some(off), true).unwrap(), "{off:?}");
        }
        for on in ["1", "true", "TRUE", "on", "yes"] {
            assert!(parse_env_flag("FLAG", Some(on), false).unwrap(), "{on:?}");
        }
        for bad in ["00", "anything", "treu"] {
            assert!(
                parse_env_flag("FLAG", Some(bad), false)
                    .unwrap_err()
                    .to_string()
                    .contains("FLAG")
            );
        }
        assert!(parse_env_flag("FLAG", None, true).unwrap());
        assert!(!parse_env_flag("FLAG", None, false).unwrap());
        assert_eq!(super::parse_env_number::<u64>("COUNT", None), Ok(None));
        assert_eq!(
            super::parse_env_number::<u64>("COUNT", Some("0")),
            Ok(Some(0))
        );
        for bad in ["", "8O", "-1", "18446744073709551616"] {
            assert!(
                super::parse_env_number::<u64>("COUNT", Some(bad))
                    .unwrap_err()
                    .to_string()
                    .contains("COUNT")
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn non_utf8_operator_input_is_an_error_not_absence() {
        use std::os::unix::ffi::OsStringExt;
        assert_eq!(
            super::parse_env_text("ADDRESS", Some(std::ffi::OsString::from_vec(vec![0xff]))),
            Err(super::LeverError::NotUnicode {
                name: "ADDRESS".into()
            })
        );
    }

    /// Partial or impossible stalls must fail at startup instead of disabling the conditioner or
    /// dividing by a zero recurrence. Fixture tick and periods are deliberately small.
    #[test]
    fn a_burst_requires_a_positive_open_interval() {
        let tick = crate::sim_tick::SIM_STEP.timestep;
        assert_eq!(super::Burst::parse(0, 0).unwrap(), None);
        assert_eq!(
            super::Burst::parse(60, 33).unwrap(),
            Some(super::Burst {
                duration: Duration::from_millis(60),
                period: tick * 33,
            })
        );
        for (duration, period) in [(1, 0), (0, 1), (100, 1), (101, 1), (u64::MAX, 1)] {
            assert!(
                super::Burst::parse(duration, period).is_err(),
                "{duration}/{period}"
            );
        }
    }

    #[test]
    fn seeded_jitter_delay_sequence_is_reproducible() {
        let mut first = SeededRecvConditioner::new(0x5eed_cafe_f00d_beef, 80, 10);
        let mut second = SeededRecvConditioner::new(0x5eed_cafe_f00d_beef, 80, 10);
        let mut different = SeededRecvConditioner::new(0x5eed_cafe_f00d_bef0, 80, 10);

        let first: Vec<_> = (0..64).map(|_| first.next_delay()).collect();
        let second: Vec<_> = (0..64).map(|_| second.next_delay()).collect();
        let different: Vec<_> = (0..64).map(|_| different.next_delay()).collect();

        assert_eq!(first, second, "the same seed must reproduce every delay");
        assert_ne!(first, different, "different seeds must change the pattern");
        assert!(
            first.iter().all(
                |delay| (Duration::from_millis(70)..Duration::from_millis(90)).contains(delay)
            ),
            "80 ms base plus stock-shaped 10 ms jitter must stay in [70, 90) ms",
        );
    }

    /// THE BURST LAW: a ready time inside `[k·period, k·period + burst)` past the epoch defers to
    /// that window's end; outside passes untouched. The second-window case reds a dropped modulo,
    /// the in-window case reds an inverted comparison, and the window-end equality reds a defer by
    /// the full burst instead of the phase remainder.
    #[test]
    fn a_burst_window_delivery_defers_to_the_window_end() {
        let epoch = Instant::now();
        let spec = BurstSpec {
            burst: Duration::from_millis(60),
            period: Duration::from_millis(500),
            epoch,
        };
        let at = |ms: u64| epoch + Duration::from_millis(ms);
        assert_eq!(spec.defer(at(10)), at(60), "first window: the window end");
        assert_eq!(spec.defer(at(60)), at(60), "the window end itself is clear");
        assert_eq!(spec.defer(at(100)), at(100), "between windows: untouched");
        assert_eq!(
            spec.defer(at(510)),
            at(560),
            "the second window defers by epoch phase, not absolute time",
        );
    }
}
