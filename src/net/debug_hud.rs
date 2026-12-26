//! Bottom-right net-client debug panel: ping (RTT), jitter, lost ticks, server tick, FPS, frame time,
//! and the client's version (`net::CLIENT_VERSION`). Net-only —
//! ping is meaningless in single-player, so this lives in the net module and is mounted solely by
//! `NetClientPlugin` (never SP, never the headless server). The layout mirrors `crew_ui`'s
//! top-left status card; colours come from the required UI styling data.
//!
//! The card belongs to the match screen (`flow::Flow::InMatch`: spawned on entering it, gone on
//! leaving), shows only over a connected link, and only while the player's `DEBUG PANEL` setting
//! (`settings::DebugPanel`, on by default during the beta) is on. There is no toggle key.
//!
//! Jitter and lost ticks are the view clock's reading of the ticks that arrived
//! (`net::view_clock::Delivery`), over the window its own delay is sized on. The placeholder remains
//! until two ticks have arrived. The worst lateness, which sizes that delay, is not shown: one late
//! tick would hold it up for the whole window.
//!
//! RTT comes from lightyear's `Link::stats` on the connected client entity; FPS/frame time from
//! `FrameTimeDiagnosticsPlugin`, which is NOT in `DefaultPlugins` and is therefore registered by
//! THIS plugin — the sole registrar today; the `is_plugin_added` guard is insurance for a second
//! windowed root, since `add_plugins` PANICS on a duplicate unique plugin.
//!
//! Fixed-width `SpaceBetween` rows pin each value to the right padding; Barlow's proportional
//! digits cannot align through spaces. Refresh cadence comes from UI taste data. FPS and frame
//! time use rolling averages; server tick uses the
//! reciprocal of the longest silence between advancing packet ticks in the last refresh interval,
//! including the silence still in progress. Catch-up cannot erase a stall. The client reads the
//! socket once a frame, so a silence splits in two ([`Cadence`]): the part the client watched go
//! by, which is the server's or the network's, and the frame that received the tick, which is the
//! client's own and is shown as a client stall. It does not measure the server's CPU time.

use core::time::Duration;
use std::collections::VecDeque;

use bevy::diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin};
use bevy::prelude::*;
use lightyear::core::tick::{Tick, TickDuration};
use lightyear::prelude::*;
use lightyear_transport::plugin::PacketReceived;

use crate::flow::{Flow, FlowScoped, InMatchSystems};
use crate::settings::{DebugPanel, Settings};
use crate::ui_font::{
    NET_ALARM, NET_ALARM_EXCESS_TICKS as ALARM_EXCESS_TICKS, NET_ALARM_JITTER,
    NET_ALARM_LOST_PERCENT, NET_DEBUG_REFRESH as REFRESH_INTERVAL, NET_WARN,
    NET_WARN_EXCESS_TICKS as WARN_EXCESS_TICKS, NET_WARN_JITTER, NET_WARN_LOST_PERCENT, PANEL_BG,
    TEXT, TEXT_DIM, UiFonts,
};

use super::view_clock::ViewClock;

/// One advancing tick's arrival, stamped with the frame that read it.
struct Gap {
    end: Duration,
    /// Silence the client's earlier reads saw through: the arrival gap less [`Self::frame`], the
    /// least the real gap can have been.
    watched: Duration,
    /// How long before this read the client last read the socket.
    frame: Duration,
}

/// The slowest delivery in the last refresh interval, by the side it belongs to.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Cadence {
    /// Longest [`Gap::watched`], or the silence in progress: the server or the network.
    watched: Duration,
    /// Longest [`Gap::frame`]: the client.
    frame: Duration,
}

/// First packets carrying strictly newer ticks define gaps; duplicates and reordered packets do
/// not end a stall. Retention is by the gap's end, so catch-up keeps the whole stalled interval.
#[derive(Resource, Default)]
struct ServerTickGaps {
    latest: Option<(Tick, Duration)>,
    gaps: VecDeque<Gap>,
}

impl ServerTickGaps {
    /// `frame` is the real time from the previous frame's read to this one, at `now`.
    fn record(&mut self, tick: Tick, now: Duration, frame: Duration) {
        if let Some((latest, at)) = self.latest {
            if tick <= latest {
                return;
            }
            self.gaps.push_back(Gap {
                end: now,
                watched: (now - at).saturating_sub(frame),
                frame,
            });
        }
        self.latest = Some((tick, now));
        while self
            .gaps
            .front()
            .is_some_and(|gap| now - gap.end > REFRESH_INTERVAL)
        {
            self.gaps.pop_front();
        }
    }

    fn cadence(&self, now: Duration) -> Option<Cadence> {
        // No server tick has arrived on this connection yet.
        let (_, at) = self.latest?;
        let recent = || {
            self.gaps
                .iter()
                .filter(|gap| now - gap.end <= REFRESH_INTERVAL)
        };
        Some(Cadence {
            // Every frame since `at` read the socket and found no newer tick.
            watched: recent()
                .map(|gap| gap.watched)
                .fold(now - at, Duration::max),
            frame: recent().map(|gap| gap.frame).max().unwrap_or_default(),
        })
    }
}

fn reset_tick_gaps(_connected: On<Add<Connected>>, mut gaps: ResMut<ServerTickGaps>) {
    *gaps = default();
}

/// lightyear_transport 0.31.0's `TransportPlugin::buffer_receive` emits the packet header's tick
/// through `PacketReceived` in PreUpdate. Sample receipt, never a locally extrapolated timeline.
fn record_tick_arrival(
    packet: On<PacketReceived>,
    time: Res<Time<Real>>,
    connected: Query<(), With<Connected>>,
    mut gaps: ResMut<ServerTickGaps>,
) {
    // Packets before connection or after disconnect do not belong to the displayed session.
    if connected.contains(packet.entity) {
        gaps.record(packet.remote_tick, time.elapsed(), time.delta());
    }
}

/// The card's root node.
#[derive(Component)]
pub(super) struct DebugCard;

/// Whether the card shows: the setting is on, and the link is connected — every row but the version
/// reads a live session, and without one the ping is meaningless.
fn card_shown(setting: DebugPanel, connected: bool) -> bool {
    setting.shown() && connected
}

/// Which metric a value column renders. Lets one update system fan out over the value nodes.
#[derive(Component, Clone, Copy)]
enum Metric {
    Ping,
    Jitter,
    LostTicks,
    ServerTick,
    Fps,
    Frame,
}

pub fn plugin(app: &mut App) {
    if !app.is_plugin_added::<FrameTimeDiagnosticsPlugin>() {
        app.add_plugins(FrameTimeDiagnosticsPlugin::default());
    }
    crate::flow::require(app, "net::debug_hud");
    app.init_resource::<ServerTickGaps>()
        .add_observer(reset_tick_gaps)
        .add_observer(record_tick_arrival)
        .add_systems(OnEnter(Flow::InMatch), spawn_debug_hud)
        .add_systems(
            Update,
            (show_debug_card, update_debug_hud).in_set(InMatchSystems),
        );
}

fn show_debug_card(
    settings: Res<Settings>,
    links: Query<(), (With<Connected>, With<Link>)>,
    mut card: Query<&mut Visibility, With<DebugCard>>,
) {
    let shown = card_shown(settings.debug_panel, !links.is_empty());
    for mut visibility in &mut card {
        visibility.set_if_neq(if shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

/// Mount the real fixed panels without their game-state readers for HUD layout tests.
#[cfg(test)]
pub(crate) fn mount_layout_test(app: &mut App) {
    app.add_systems(Startup, spawn_debug_hud);
}

fn spawn_debug_hud(mut commands: Commands, fonts: Res<UiFonts>) {
    // On the right, over the place of the shell card in the gunner's sight: a subtle dark card
    // mirroring `crew_ui`'s status panel (top-left), so the corners read as one UI family. Fixed width sized to the widest realistic row
    // ("Server tick  client 9999 ms": DERIVED 137 px of the 144 px content box, from the Regular
    // weight's advance widths at 15px plus the column gap); Bevy UI Nodes are border-box, so the
    // width includes the 8px horizontal padding.
    let edge = crate::hud::look().edge_px.0;
    commands
        .spawn((
            FlowScoped(Flow::InMatch),
            DebugCard,
            crate::hud::HudDock::Fixed,
            Visibility::Hidden,
            Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(crate::loading_hud::top_px() + edge),
                right: Val::Px(edge),
                width: Val::Px(160.0),
                padding: UiRect::all(Val::Px(8.0)),
                border_radius: BorderRadius::all(Val::Px(4.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(2.0),
                ..default()
            },
            BackgroundColor(PANEL_BG),
        ))
        .with_children(|card| {
            // Both columns of a metric row use the Regular weight: the rows are dense.
            for (metric, label) in [
                (Metric::Ping, "Ping"),
                (Metric::Jitter, "Jitter"),
                (Metric::LostTicks, "Lost ticks"),
                (Metric::ServerTick, "Server tick"),
                (Metric::Fps, "FPS"),
                (Metric::Frame, "Frame"),
            ] {
                card.spawn(Node {
                    width: Val::Percent(100.0),
                    justify_content: JustifyContent::SpaceBetween,
                    column_gap: Val::Px(8.0),
                    ..default()
                })
                .with_children(|row| {
                    row.spawn((
                        Text::new(label),
                        TextFont {
                            font: fonts.body.clone().into(),
                            font_size: FontSize::Px(15.0),
                            ..default()
                        },
                        TextColor(TEXT),
                    ));
                    row.spawn((
                        metric,
                        // Placeholder until the first ~1 Hz refresh populates real numbers.
                        Text::new("--"),
                        TextFont {
                            font: fonts.body.clone().into(),
                            font_size: FontSize::Px(15.0),
                            ..default()
                        },
                        TextColor(TEXT),
                    ));
                });
            }
            // The build this client is, constant for the process: the string a bug report and
            // the matchmaking Worker both name.
            card.spawn(Node {
                width: Val::Percent(100.0),
                justify_content: JustifyContent::SpaceBetween,
                column_gap: Val::Px(8.0),
                ..default()
            })
            .with_children(|row| {
                for text in ["Version", super::CLIENT_VERSION] {
                    row.spawn((
                        Text::new(text),
                        TextFont {
                            font: fonts.body.clone().into(),
                            font_size: FontSize::Px(15.0),
                            ..default()
                        },
                        TextColor(TEXT_DIM),
                    ));
                }
            });
        });
}

/// The colour of a value in the band it has reached.
fn band_colour<T: PartialOrd>(value: T, warn: T, alarm: T) -> Color {
    if value >= alarm {
        NET_ALARM
    } else if value >= warn {
        NET_WARN
    } else {
        TEXT
    }
}

fn jitter_readout(jitter: Duration) -> (String, Color) {
    (
        format!("{:.0} ms", jitter.as_secs_f64() * 1000.0),
        band_colour(jitter, NET_WARN_JITTER, NET_ALARM_JITTER),
    )
}

/// `lost` is a share, 0 to 1.
fn lost_readout(lost: f64) -> (String, Color) {
    let percent = lost * 100.0;
    (
        format!("{percent:.1}%"),
        band_colour(percent, NET_WARN_LOST_PERCENT, NET_ALARM_LOST_PERCENT),
    )
}

/// A client frame past the warning budget that outlasts every watched silence is named as the
/// client's stall: the server's rate over it is unknown, not low. Otherwise the server's rate, from
/// the watched silence. Cap at the nominal rate: coalesced arrivals cannot establish a faster
/// server. Never divide a gap by skipped ticks: catch-up would conceal stalls. Either is coloured
/// by its excess over `tick`.
fn server_tick_readout(cadence: Cadence, tick: Duration) -> (String, Color) {
    let Cadence { watched, frame } = cadence;
    let (warn, alarm) = (tick * WARN_EXCESS_TICKS, tick * ALARM_EXCESS_TICKS);
    let stall = frame.saturating_sub(tick);
    if frame > watched && stall >= warn {
        (
            format!("client {:.0} ms", frame.as_secs_f64() * 1000.0),
            band_colour(stall, warn, alarm),
        )
    } else {
        (
            format!("{:.1} Hz", watched.max(tick).as_secs_f64().recip()),
            band_colour(watched.saturating_sub(tick), warn, alarm),
        )
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "a debug readout of time, diagnostics, tick, arrival delay, tick gaps, links and the setting, \
              with two locals"
)]
fn update_debug_hud(
    time: Res<Time<Real>>,
    mut since_refresh: Local<Duration>,
    settings: Res<Settings>,
    diagnostics: Res<DiagnosticsStore>,
    tick: Res<TickDuration>,
    view_clock: Res<ViewClock>,
    tick_gaps: Res<ServerTickGaps>,
    // The client connection entity (`client::run`) carries `Link` + `Connected`; one on a client.
    links: Query<&Link, With<Connected>>,
    mut values: Query<(&mut Text, &mut TextColor, &Metric)>,
) {
    // Wall time keeps a long client frame from being hidden by virtual-time clamping.
    *since_refresh += time.delta();
    if *since_refresh < REFRESH_INTERVAL {
        return;
    }
    // A hidden card stays due so the next visible refresh uses current readings.
    if !card_shown(settings.debug_panel, !links.is_empty()) {
        return;
    }
    *since_refresh = Duration::ZERO;

    // `Link::stats.rtt` is `Duration::ZERO` until the first pong (~100 ms after connect) — show a
    // placeholder rather than a fake `0 ms`. lightyear already exposes an EMA-smoothed RTT.
    let ping = links
        .iter()
        .next()
        .map(|link| link.stats.rtt)
        .filter(|rtt| !rtt.is_zero())
        .map_or_else(
            || "--".to_string(),
            |rtt| format!("{:.0} ms", rtt.as_secs_f64() * 1000.0),
        );
    let delivery = view_clock.delivery();
    let jitter = delivery.map(|delivery| jitter_readout(delivery.jitter));
    let lost = delivery.map(|delivery| lost_readout(delivery.lost));
    let server_tick = tick_gaps
        .cadence(time.elapsed())
        .map(|cadence| server_tick_readout(cadence, tick.0));
    // Rolling averages over the diagnostic history buffer (not the raw per-frame value), so a single
    // slow frame doesn't make the number jump. FRAME_TIME is already in milliseconds.
    let fps = diagnostics
        .get(&FrameTimeDiagnosticsPlugin::FPS)
        .and_then(|d| d.average())
        .unwrap_or(0.0);
    let frame_ms = diagnostics
        .get(&FrameTimeDiagnosticsPlugin::FRAME_TIME)
        .and_then(|d| d.average())
        .unwrap_or(0.0);

    for (mut text, mut color, metric) in &mut values {
        let (value, tint) = match metric {
            Metric::Ping => (ping.clone(), TEXT),
            Metric::Jitter => jitter.clone().unwrap_or_else(|| ("--".to_string(), TEXT)),
            Metric::LostTicks => lost.clone().unwrap_or_else(|| ("--".to_string(), TEXT)),
            Metric::ServerTick => server_tick
                .clone()
                .unwrap_or_else(|| ("--".to_string(), TEXT)),
            Metric::Fps => (format!("{fps:.0}"), TEXT),
            Metric::Frame => (format!("{frame_ms:.1} ms"), TEXT),
        };
        crate::ui_font::set_text(text.reborrow(), &value);
        color.set_if_neq(TextColor(tint));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Mount the shipped observers without running UI/layout. The shared network fixture supplies
    /// the session step; assertions and arrivals read the installed `TickDuration` binding.
    fn tick_app() -> (App, Entity, Duration) {
        let mut app = App::new();
        app.insert_resource(State::new(Flow::Boot))
            .init_resource::<Time<Real>>()
            .insert_resource(TickDuration(crate::sim_tick::SIM_STEP.timestep))
            .add_plugins(plugin);
        let link = app
            .world_mut()
            .spawn((RemoteId(PeerId::Server), Connected))
            .id();
        app.world_mut().flush();
        let tick = app.world().resource::<TickDuration>().0;
        (app, link, tick)
    }

    /// One client frame beginning at `at`, reading the socket for `ticks` in order.
    fn frame(app: &mut App, link: Entity, at: Duration, ticks: impl IntoIterator<Item = u32>) {
        app.world_mut().resource_mut::<Time<Real>>().advance_to(at);
        for tick in ticks {
            app.world_mut().trigger(PacketReceived {
                entity: link,
                remote_tick: Tick(tick),
            });
        }
        app.world_mut().flush();
    }

    fn readout(app: &App) -> Option<(String, Color)> {
        let world = app.world();
        world
            .resource::<ServerTickGaps>()
            .cadence(world.resource::<Time<Real>>().elapsed())
            .map(|cadence| server_tick_readout(cadence, world.resource::<TickDuration>().0))
    }

    fn hz(gap: Duration) -> String {
        format!("{:.1} Hz", gap.as_secs_f64().recip())
    }

    /// Players see the nominal rate on evenly spaced tick advances, whether the client's frames
    /// are as long as a tick or shorter, so most frames read no tick at all.
    #[test]
    fn steady_ticks_are_healthy() {
        // Fixture: frames per tick.
        for frames_per_tick in [1, 2] {
            let (mut app, link, tick) = tick_app();
            assert_eq!(readout(&app), None, "no packet yet is a placeholder");
            // Fixture: two seconds of steady arrivals, crossing the retention boundary.
            let mut at = Duration::ZERO;
            let mut remote = 0;
            while at <= REFRESH_INTERVAL * 2 {
                frame(&mut app, link, at, [remote]);
                for part in 1..frames_per_tick {
                    frame(&mut app, link, at + tick * part / frames_per_tick, []);
                }
                remote += 1;
                at += tick;
            }
            assert_eq!(readout(&app), Some((hz(tick), TEXT)));
        }
    }

    /// Averages hide a freeze followed by catch-up. While the client keeps reading and no tick
    /// comes, players must see the server's stall while it is in progress and for the next refresh
    /// interval after receipt, then see recovery.
    #[test]
    fn a_stall_then_a_catch_up_burst_stays_visible() {
        let (mut app, link, tick) = tick_app();
        frame(&mut app, link, Duration::ZERO, [0]);
        frame(&mut app, link, tick, [1]);
        // Fixture: a freeze above the authored alarm, then a burst of coalesced ticks.
        let silent_frames = ALARM_EXCESS_TICKS + 2;
        for n in 1..=silent_frames {
            frame(&mut app, link, tick + tick * n, []);
        }
        let stalled = Some((hz(tick * silent_frames), NET_ALARM));
        assert_eq!(readout(&app), stalled, "silence is already a slowdown");
        let resumed = tick * (silent_frames + 2);
        frame(&mut app, link, resumed, silent_frames..=silent_frames + 2);
        assert_eq!(readout(&app), stalled, "catch-up must not erase the gap");
        let mut elapsed = tick;
        let mut remote = silent_frames + 3;
        while elapsed <= REFRESH_INTERVAL {
            frame(&mut app, link, resumed + elapsed, [remote]);
            assert_eq!(readout(&app), stalled, "retain for a panel refresh");
            elapsed += tick;
            remote += 1;
        }
        frame(&mut app, link, resumed + elapsed, [remote]);
        assert_eq!(
            readout(&app),
            Some((hz(tick), TEXT)),
            "expired gaps recover"
        );
    }

    /// A client frame that reads nothing while it runs is the client's stall: the ticks it then
    /// reads at once say nothing against the server, so the panel names the client and its frame,
    /// for the same refresh interval a server stall is kept, and never a low server rate. Frames
    /// shorter than a tick, so the last tick before the stall was read frames earlier. Mutants:
    /// timing the whole arrival gap against the server; calling a gap the client's only when no
    /// frame fell inside it.
    #[test]
    fn a_client_frame_stall_is_not_the_servers() {
        let (mut app, link, tick) = tick_app();
        frame(&mut app, link, Duration::ZERO, [0]);
        frame(&mut app, link, tick, [1]);
        frame(&mut app, link, tick + tick / 2, []);
        // Fixture: one client frame above the authored alarm; the server kept its cadence.
        let stall = tick * (ALARM_EXCESS_TICKS + 2);
        let resumed = tick + tick / 2 + stall;
        frame(&mut app, link, resumed, 2..=ALARM_EXCESS_TICKS + 3);
        let stalled = Some((
            format!("client {:.0} ms", stall.as_secs_f64() * 1000.0),
            NET_ALARM,
        ));
        assert_eq!(readout(&app), stalled);
        let mut elapsed = tick;
        let mut remote = ALARM_EXCESS_TICKS + 4;
        while elapsed <= REFRESH_INTERVAL {
            frame(&mut app, link, resumed + elapsed, [remote]);
            assert_eq!(readout(&app), stalled, "retain for a panel refresh");
            elapsed += tick;
            remote += 1;
        }
        frame(&mut app, link, resumed + elapsed, [remote]);
        assert_eq!(
            readout(&app),
            Some((hz(tick), TEXT)),
            "expired stalls recover"
        );
    }

    /// Only new server ticks end a player's observed gap. A reconnect may restart its tick
    /// numbers; neither the previous stall nor its newest tick may cross that boundary.
    #[test]
    fn duplicates_do_not_end_silence_and_a_reconnect_resets_history() {
        let (mut app, link, tick) = tick_app();
        frame(&mut app, link, Duration::ZERO, [10]);
        frame(&mut app, link, tick, [11]);
        let at = tick * 5;
        frame(&mut app, link, at, [11, 10]);
        assert_eq!(
            app.world()
                .resource::<ServerTickGaps>()
                .cadence(at)
                .map(|cadence| cadence.watched),
            Some(tick * 4)
        );
        app.world_mut().entity_mut(link).remove::<Connected>();
        frame(&mut app, link, at, [12]);
        assert_eq!(
            app.world().resource::<ServerTickGaps>().latest,
            Some((Tick(11), tick)),
            "disconnected packets cannot advance the displayed session"
        );
        app.world_mut().entity_mut(link).insert(Connected);
        app.world_mut().flush();
        assert_eq!(readout(&app), None, "a new session has no samples yet");
        frame(&mut app, link, at, [0]);
        frame(&mut app, link, at + tick, [1]);
        assert_eq!(readout(&app).unwrap().1, TEXT);
    }

    /// The server's rate is coloured by how much longer than one of the session's own ticks the
    /// longest gap was, whichever side it belongs to.
    #[test]
    fn a_gap_is_coloured_by_its_excess_over_the_sessions_tick() {
        let (_, _, tick) = tick_app();
        let (warn, alarm) = (tick * WARN_EXCESS_TICKS, tick * ALARM_EXCESS_TICKS);
        let short = Duration::from_nanos(1);
        for (excess, colour) in [
            (warn - short, TEXT),
            (warn, NET_WARN),
            (alarm - short, NET_WARN),
            (alarm, NET_ALARM),
        ] {
            for cadence in [
                Cadence {
                    watched: excess + tick,
                    frame: tick,
                },
                Cadence {
                    watched: tick,
                    frame: excess + tick,
                },
            ] {
                assert_eq!(server_tick_readout(cadence, tick).1, colour);
            }
        }
    }

    /// Each row shows its own reading: a player tells a late link from a lossy one by which of the
    /// two rows moves. The panel's own nodes, and a link with one tick late and one lost.
    #[test]
    fn a_late_tick_and_a_lost_one_show_on_their_own_rows() {
        use bevy::ecs::system::RunSystemOnce;

        let (mut app, link, _) = tick_app();
        let world = app.world_mut();
        world.entity_mut(link).insert(Link::default());
        world.insert_resource(Settings {
            debug_panel: DebugPanel::On,
            ..default()
        });
        world.insert_resource(UiFonts {
            hud: Handle::default(),
            body: Handle::default(),
        });
        // Fixture: tick 3 is lost, and tick 4 travels 60 ms longer than tick 2.
        world.insert_resource(ViewClock::fed(&[(1, 0.040), (2, 0.040), (4, 0.100)]));
        world.run_system_once(spawn_debug_hud).unwrap();
        world
            .resource_mut::<Time<Real>>()
            .advance_by(REFRESH_INTERVAL);
        world.run_system_once(update_debug_hud).unwrap();

        let mut texts = world.query::<(&ChildOf, &Text, Has<Metric>)>();
        let mut text = |label: &str| {
            let row = texts
                .iter(world)
                .find(|(_, text, metric)| !metric && text.0 == label)
                .map(|(row, ..)| row.parent());
            texts
                .iter(world)
                .find(|(of, _, metric)| *metric && Some(of.parent()) == row)
                .map(|(_, text, _)| text.0.clone())
        };
        // DERIVED: changes of 0 and 60 ms average 30, and one tick of four is missing.
        assert_eq!(text("Jitter").as_deref(), Some("30 ms"));
        assert_eq!(text("Lost ticks").as_deref(), Some("25.0%"));
        assert_eq!(text("Ping").as_deref(), Some("--"), "no pong yet");
    }

    /// The panel reports jitter in milliseconds, coloured from its own authored bands.
    #[test]
    fn jitter_reads_in_milliseconds_and_colours_by_band() {
        assert_eq!(jitter_readout(Duration::ZERO), ("0 ms".into(), TEXT));
        assert_eq!(jitter_readout(Duration::from_millis(68)).0, "68 ms");
        let short = Duration::from_nanos(1);
        assert_eq!(jitter_readout(NET_WARN_JITTER - short).1, TEXT);
        assert_ne!(jitter_readout(NET_WARN_JITTER).1, TEXT);
        assert_ne!(jitter_readout(NET_ALARM_JITTER - short).1, NET_ALARM);
        assert_eq!(jitter_readout(NET_ALARM_JITTER).1, NET_ALARM);
    }

    /// The panel reports the share of ticks lost in percent, coloured from the authored bands: a
    /// player tells a lossy link from a late one by it.
    #[test]
    fn lost_ticks_read_in_percent_and_colour_by_band() {
        assert_eq!(lost_readout(0.0), ("0.0%".into(), TEXT));
        assert_eq!(lost_readout(0.25).0, "25.0%");
        // Fixture: a hair to either side of each band's edge.
        let colour = |percent: f64| lost_readout(percent / 100.0).1;
        assert_eq!(colour(NET_WARN_LOST_PERCENT * 0.999), TEXT);
        assert_ne!(colour(NET_WARN_LOST_PERCENT * 1.001), TEXT);
        assert_ne!(colour(NET_ALARM_LOST_PERCENT * 0.999), NET_ALARM);
        assert_eq!(colour(NET_ALARM_LOST_PERCENT * 1.001), NET_ALARM);
    }
}
