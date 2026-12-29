//! Terminal handling through the shipped lifecycle and connect-screen mounts, for a scripted client
//! ([`scripted_app`]) and a player's ([`joined_app`]).

use super::*;
use crate::net::matchmaking::ServerGone;
use crate::net::test_harness::{base_app, finish};

#[derive(Resource, Default)]
struct Connects(usize);

fn count_connects(_: On<Connect>, mut connects: ResMut<Connects>) {
    connects.0 += 1;
}

pub(in crate::net) fn scripted_app() -> App {
    let mut app = base_app();
    app.add_plugins(ClientPlugins {
        tick_duration: crate::sim_tick::SIM_STEP.timestep,
    });
    crate::net::protocol::plugin(&mut app);
    hold_loading(&mut app);
    app.add_plugins((crate::ui_font::plugin, crate::flow::plugin))
        .insert_state(AppState::Playing)
        .init_resource::<crate::overlay::Overlays>();
    install_connection_lifecycle(&mut app);
    app.init_resource::<Connects>().add_observer(count_connects);
    app.add_plugins(connect_screen_plugin);
    install_screen_flow(&mut app);
    // Fixture endpoint and client identity; no Connect is sent while a load is pending.
    install_scripted_link(
        &mut app,
        &ClientLinkTemplate {
            client_id: 7,
            conditioner: None,
            seeded: None,
        },
        "127.0.0.1:9".parse().unwrap(),
    );
    finish(&mut app);
    app
}

fn joined_app() -> App {
    let mut app = super::match_exit::client_app(9); // Fixture: a port no server has.
    finish(&mut app);
    // The screen lands the frame after its facts (`flow`'s module doc).
    for _ in 0..2 {
        app.update();
    }
    assert!(crate::net::matchmaking::press_join(app.world_mut()));
    app.update();
    app
}

pub(in crate::net) fn refusal_kinds() -> Vec<ServerGone> {
    vec![
        ServerGone::Admission(crate::net::admission::JoinRefusal::ServerFull),
        ServerGone::Matchmaking("fixture reason".into()),
        ServerGone::Construction(crate::net::construction::ConstructionRefusal::DuplicateLedgers),
        ServerGone::Debris(crate::net::debris_stress::PoseRefusal::Position),
        ServerGone::Tank(crate::net::tank_wire::TankRefusal::Kindless { part: "identity" }),
        ServerGone::TickStamp(crate::net::tick_stamp::StampRefusal::invalid_fixture()),
        // Fixture ticks; the stream order and interval checks are also terminal.
        ServerGone::Stream(crate::net::view_clock::StreamRefusal::Order { tick: Tick(4) }),
        ServerGone::Stream(crate::net::view_clock::StreamRefusal::Interval { tick: Tick(3) }),
    ]
}

/// A client that connects while its pipelines still build falls silent in a match, and loses the seat
/// it took; one shown the Garage then can ask for that seat. Players rely on neither happening:
/// until the warm-up is over the loading screen stays up and no Connect is sent, and then one is.
#[test]
fn the_client_neither_connects_nor_offers_a_match_until_its_warm_up_is_over() {
    use crate::flow::Flow;

    for (has_link, first_screen) in [(true, Flow::Joining), (false, Flow::Lobby)] {
        let mut app = scripted_app();
        app.insert_resource(WarmUp::default());
        if !has_link {
            let link = app
                .world_mut()
                .query_filtered::<Entity, With<NetcodeClient>>()
                .single(app.world())
                .unwrap();
            app.world_mut().despawn(link);
        }
        // Every load is in, so that only the warm-up is left to wait for.
        app.update();
        app.insert_resource(PresentationLoads::default());
        // Fixture frames: a Connect could have been sent and a screen could have changed.
        for _ in 0..8 {
            app.update();
        }
        let world = app.world();
        assert_eq!(world.resource::<Connects>().0, 0, "link: {has_link}");
        assert_eq!(*world.resource::<State<Flow>>().get(), Flow::Boot);

        app.insert_resource(WarmUp::finished());
        // One frame to connect and derive the screen, one to enter it.
        for _ in 0..2 {
            app.update();
        }
        let world = app.world();
        assert_eq!(world.resource::<Connects>().0, usize::from(has_link));
        assert_eq!(*world.resource::<State<Flow>>().get(), first_screen);
    }
}

/// What a terminal `cause` is shown under: a refused join is a failed one, even on a link that had
/// connected.
fn heading(cause: &ServerGone, connected_once: bool) -> &'static str {
    if connected_once && !matches!(cause, ServerGone::Admission(_)) {
        "Match server lost"
    } else {
        "Couldn't join"
    }
}

/// A scripted run relies on every refusal surviving the retry reset and message expiry, and closing
/// before a due reconnect: its watchdog reports the run failed by that cause.
#[test]
fn a_scripted_refusal_closes_without_reconnect_and_keeps_its_cause() {
    for (cause, connected_once) in refusal_kinds()
        .into_iter()
        .flat_map(|cause| [(cause.clone(), false), (cause, true)])
    {
        let mut app = scripted_app();
        app.update();
        // Fixture: an already initiated retry is due now, so reconnecting would reach netcode.
        let mut retry = app.world_mut().resource_mut::<ConnectRetry>();
        retry.initiated = true;
        retry.connected_once = connected_once;
        retry.next_retry_at = Some(0.0);
        app.world_mut().write_message(cause.clone());
        app.update();
        assert_eq!(app.world().resource::<ConnectRetry>().attempts, 0);
        // Fixture frames: a reconnect could have been sent, and buffered messages expire.
        for _ in 0..8 {
            app.update();
        }
        assert_retained(&app, &cause);
        assert_eq!(app.world().resource::<Connects>().0, 0, "no Connect");
        assert_eq!(links(&mut app), 0);
        assert_eq!(
            *app.world().resource::<State<crate::flow::Flow>>().get(),
            crate::flow::Flow::Lobby
        );
    }
}

/// A refused peer can finish decoding after its link is gone. Players still need its first typed
/// cause in the lobby; a later failure must not overwrite that explanation.
#[test]
fn a_refusal_without_a_link_is_the_one_the_lobby_shows() {
    let mut app = joined_app();
    let link = app
        .world_mut()
        .query_filtered::<Entity, With<NetcodeClient>>()
        .single(app.world())
        .unwrap();
    app.world_mut().despawn(link);
    for _ in 0..3 {
        app.update();
    } // Fixture: the lobby is already present.
    let cause =
        ServerGone::Construction(crate::net::construction::ConstructionRefusal::DuplicateLedgers);
    app.world_mut().write_message(cause.clone());
    app.update();
    app.world_mut().write_message(ServerGone::StoppedAnswering);
    app.update();
    assert_retained(&app, &cause);
    assert!(lobby_says(&mut app, &cause, false));
}

/// A script may start before its server: silence past a player's give-up threshold must retain its
/// link and issue another Connect.
#[test]
fn a_scripted_link_keeps_retrying_past_a_players_threshold() {
    for connected_once in [false, true] {
        let mut app = scripted_app();
        app.update();
        let mut retry = app.world_mut().resource_mut::<ConnectRetry>();
        retry.initiated = true;
        retry.connected_once = connected_once;
        retry.exhausted = true;
        if connected_once {
            retry.down_since = Some(0.0);
            retry.last_attempt_at = Some(client_policy().reconnect_give_up_s.0);
        }
        retry.attempts = client_policy().unanswered_after_attempts.0;
        retry.next_retry_at = Some(0.0);
        app.update();
        assert_eq!(app.world().resource::<Connects>().0, 1);
        assert!(app.world().resource::<ClosedConnection>().cause.is_none());
        assert!(
            app.world().resource::<ConnectRetry>().attempts
                > client_policy().unanswered_after_attempts.0
        );
        assert_eq!(links(&mut app), 1);
    }
}

/// Players return to the lobby at the policy's unanswered-attempt limit;
/// one fewer failed attempt must still permit the server to answer.
#[test]
fn joined_links_give_up_at_the_owned_attempt_threshold() {
    let threshold = client_policy().unanswered_after_attempts.0;
    for attempts in [threshold - 1, threshold] {
        let mut app = joined_app();
        let mut retry = app.world_mut().resource_mut::<ConnectRetry>();
        retry.initiated = true;
        retry.attempts = attempts;
        retry.next_retry_at = Some(f64::MAX); // Fixture: no further attempt falls due this frame.
        app.update();
        if attempts == threshold {
            assert_retained(&app, &ServerGone::Unreachable);
        } else {
            assert!(app.world().resource::<ClosedConnection>().cause.is_none());
        }
        assert_eq!(links(&mut app), usize::from(attempts < threshold));
    }
}

fn assert_retained(app: &App, cause: &ServerGone) {
    let retained = app
        .world()
        .resource::<ClosedConnection>()
        .cause
        .as_ref()
        .expect("terminal cause retained");
    assert_eq!(
        std::mem::discriminant(retained),
        std::mem::discriminant(cause)
    );
    assert_eq!(retained.to_string(), cause.to_string());
}

fn links(app: &mut App) -> usize {
    let world = app.world_mut();
    world
        .query_filtered::<(), With<NetcodeClient>>()
        .iter(world)
        .count()
}

/// Whether the lobby shows `cause` under its heading.
fn lobby_says(app: &mut App, cause: &ServerGone, connected_once: bool) -> bool {
    let expected = format!("{}: {}", heading(cause, connected_once), cause.told());
    let world = app.world_mut();
    let mut texts = world.query::<&Text>();
    texts.iter(world).any(|text| text.0 == expected)
}

/// Players rely on the terminal handler giving the lobby the cause and its heading.
#[test]
fn a_players_refusal_reaches_the_lobby_status() {
    for (cause, connected_once) in refusal_kinds()
        .into_iter()
        .flat_map(|cause| [(cause.clone(), false), (cause, true)])
    {
        let mut app = joined_app();
        app.world_mut()
            .resource_mut::<ConnectRetry>()
            .connected_once = connected_once;
        app.world_mut().write_message(cause.clone());
        for _ in 0..8 {
            app.update();
        } // Fixture: close and enter the lobby.
        assert_retained(&app, &cause);
        assert!(lobby_says(&mut app, &cause, connected_once), "{cause}");
        assert_eq!(links(&mut app), 0);
    }
}

/// A due retry cannot outrun admission of this frame's construction stream.
#[test]
fn construction_admission_closes_before_a_due_reconnect_in_the_same_update() {
    let mut app = scripted_app();
    app.update();
    app.init_resource::<crate::construction::breakage::Record>();
    crate::net::construction::install_client(&mut app);
    // Fixture outside input: a ledger without its required world identity.
    app.world_mut()
        .spawn(crate::net::construction::Ledger::default());
    let mut retry = app.world_mut().resource_mut::<ConnectRetry>();
    retry.initiated = true;
    retry.next_retry_at = Some(0.0);
    app.update();
    assert_eq!(links(&mut app), 0);
    let world = app.world();
    assert_eq!(
        world.resource::<Connects>().0,
        0,
        "admission must precede reconnect"
    );
    assert!(matches!(
        world.resource::<ClosedConnection>().cause,
        Some(ServerGone::Construction(
            crate::net::construction::ConstructionRefusal::UntaggedLedger
        ))
    ));
}

/// A player whose retry just connected must keep that link, even when its previous attempt ledger
/// met the give-up limit. The shipped lifecycle observes success before deciding a terminal close.
#[test]
fn a_successful_retry_clears_the_failed_attempt_ledger_before_terminal_handling() {
    let mut app = joined_app();
    let world = app.world_mut();
    let link = world
        .query_filtered::<Entity, With<NetcodeClient>>()
        .single(world)
        .unwrap();
    // Fixture: netcode has delivered the Connected marker for this identity.
    world
        .entity_mut(link)
        .insert((RemoteId(PeerId::Netcode(7)), Connected));
    let mut retry = world.resource_mut::<ConnectRetry>();
    retry.initiated = true;
    retry.attempts = client_policy().unanswered_after_attempts.0;
    retry.exhausted = true;
    world.run_schedule(Update);
    assert!(world.get_entity(link).is_ok());
    assert!(world.resource::<ClosedConnection>().cause.is_none());
    let retry = world.resource::<ConnectRetry>();
    assert!(retry.connected_once && !retry.exhausted);
    assert_eq!(retry.attempts, 0);
}
