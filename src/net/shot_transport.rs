//! The game's damage model: server transport for public shot presentation and private consequences.

use bevy::prelude::*;
use lightyear::link::prelude::Endpoint;
use lightyear::prelude::server::Server;
use lightyear::prelude::*;
use serde_json::json;

use super::protocol::{DamageChannel, DamageConfirm, DamageReceipt, FireEvent, OutcomeChannel};
use crate::ballistics::{
    FireShell, FlightOutcome, Projectile, ShellDamage, ShellRicochet, ShellTerminal, Shot,
};

struct ShotRoute {
    owner: Option<Entity>,
}

struct PrivateDamage {
    owner: Entity,
    shot: crate::ShotId,
    confirm: DamageConfirm,
}

/// What every client is told of a shot: that it left, and each stretch of its flight.
enum PublicFact {
    Fire(FireEvent),
    Path(FlightOutcome),
}

#[derive(Resource, Default)]
struct ShotTransport {
    public: Vec<PublicFact>,
    private_damage: Vec<PrivateDamage>,
    routes: bevy::platform::collections::HashMap<crate::ShotId, ShotRoute>,
}

/// Install the authority half of shot transport.
pub(super) fn install_server(app: &mut App) {
    app.init_resource::<ShotTransport>();
    app.add_observer(queue_fire);
    app.add_observer(queue_path);
    app.add_observer(queue_ricochet);
    app.add_observer(queue_terminal);
    app.add_observer(queue_damage);
    app.add_observer(forget_route_on_projectile_removal);
    app.add_systems(
        FixedPostUpdate,
        flush_shot_transport.in_set(crate::state::SimPhase::Publish),
    );
}

fn queue_fire(
    fire: On<FireShell>,
    clock: Res<crate::ShotClock>,
    controlled: Query<&ControlledBy>,
    combatants: Query<&crate::CombatantId>,
    mut transport: ResMut<ShotTransport>,
    mut shot_trace: Option<ResMut<crate::shot_trace::ShotTrace>>,
) {
    // Unkeyed tool/environment emissions have no player presentation route.
    let Some(source) = fire.shooter else {
        assert!(
            fire.shot.is_none(),
            "a network-keyed authority fire has its source from spawn"
        );
        return;
    };
    let shot = fire
        .shot
        .expect("an attributed authority fire has its ShotId stamped at spawn");
    let &combatant = combatants
        .get(source.tank)
        .expect("an authority firing tank has its CombatantId from spawn");
    let weapon = u8::try_from(source.weapon)
        .expect("the tank load gate limits weapon slots to the wire's u8");
    // `shooting::fire` stamps the id's tick from the same published clock in the same fixed tick;
    // the clock's agreement with the network timeline is the publication order
    // `protocol::install_shot_clock` installs and tests, so no cross-check is repeated here.
    assert_eq!(
        (shot.combatant, shot.weapon),
        (combatant, weapon),
        "the authority's spawn-time ShotId agrees with its firing source"
    );

    // Bots are ownerless: public facts still broadcast, but no private confirmation is owed.
    let owner = controlled
        .get(source.tank)
        .ok()
        .map(|control| control.owner);
    assert!(
        transport.routes.insert(shot, ShotRoute { owner }).is_none(),
        "an authority ShotId has exactly one spawn-time route: {shot:?}"
    );

    let event = FireEvent {
        birth: fire.birth,
        origin: fire.origin,
        direction: fire.direction.as_vec3(),
        tracer: fire.tracer,
        combatant,
        weapon,
        round: source.round,
        fuze_mode: fire.fuze_mode,
        fire_tick: Tick(shot.fire_tick),
        into_step: fire.into_step,
    };
    crate::shot_trace::record(&mut shot_trace, "fire", clock.0.raw(), shot, || {
        json!({
            "o": [event.origin.x, event.origin.y, event.origin.z],
            "d": [event.direction.x, event.direction.y, event.direction.z],
            "tr": event.tracer,
            "cal": fire.caliber,
            "smoke": fire.effects.smoke.is_some(),
        })
    });
    transport.public.push(PublicFact::Fire(event));
}

fn queue_ricochet(
    ricochet: On<ShellRicochet>,
    timeline: Res<LocalTimeline>,
    transport: Res<ShotTransport>,
    mut shot_trace: Option<ResMut<crate::shot_trace::ShotTrace>>,
) {
    assert!(
        transport.routes.contains_key(&ricochet.shot),
        "an authority ricochet is emitted before its projectile's route is removed: {:?}",
        ricochet.shot
    );
    crate::shot_trace::record(
        &mut shot_trace,
        "kf",
        timeline.tick().0,
        ricochet.shot,
        || {
            json!({ "seq": ricochet.sequence, "o": ricochet.origin.to_array(),
            "d": ricochet.direction.to_array(), "speed": ricochet.speed })
        },
    );
}

fn queue_terminal(
    terminal: On<ShellTerminal>,
    timeline: Res<LocalTimeline>,
    transport: Res<ShotTransport>,
    mut shot_trace: Option<ResMut<crate::shot_trace::ShotTrace>>,
) {
    assert!(
        transport.routes.contains_key(&terminal.shot),
        "an authority terminal is emitted before its projectile's route is removed: {:?}",
        terminal.shot
    );
    crate::shot_trace::record(
        &mut shot_trace,
        "cf",
        timeline.tick().0,
        terminal.shot,
        || {
            json!({ "pen": terminal.verdict.entered(), "ab": terminal.after_bounces,
            "p": terminal.position.to_array(), "n": terminal.normal.to_array() })
        },
    );
}

/// The game's damage model publishes each immutable stretch of a round's path.
fn queue_path(
    outcome: On<FlightOutcome>,
    mut transport: ResMut<ShotTransport>,
    timeline: Res<LocalTimeline>,
    mut shot_trace: Option<ResMut<crate::shot_trace::ShotTrace>>,
) {
    let (impact, ordinal) = match outcome.impact {
        Some(crate::ballistics::path::PathImpact::Bounce { ordinal, .. }) => {
            ("bounce", Some(ordinal))
        }
        Some(crate::ballistics::path::PathImpact::Through { ordinal, .. }) => {
            ("through", Some(ordinal))
        }
        Some(crate::ballistics::path::PathImpact::Stopped { ordinal, .. }) => {
            ("stopped", Some(ordinal))
        }
        Some(crate::ballistics::path::PathImpact::Ground { .. }) => ("ground", None),
        Some(crate::ballistics::path::PathImpact::Burst(_)) => ("burst", None),
        None => ("state", None),
    };
    crate::shot_trace::record(
        &mut shot_trace,
        "path_tx",
        timeline.tick().0,
        outcome.shot,
        || {
            json!({ "seq": outcome.sequence, "start": outcome.tick, "fraction": outcome.fraction,
            "seconds": outcome.seconds(), "impact": impact, "ordinal": ordinal,
            "burst": outcome.burst })
        },
    );
    transport.public.push(PublicFact::Path(outcome.clone()));
}

fn queue_damage(
    damage: On<ShellDamage>,
    timeline: Res<LocalTimeline>,
    mut transport: ResMut<ShotTransport>,
    mut shot_trace: Option<ResMut<crate::shot_trace::ShotTrace>>,
) {
    crate::shot_trace::record(
        &mut shot_trace,
        "dmg",
        timeline.tick().0,
        damage.shot,
        || json!({ "hp": damage.amount }),
    );
    let route = transport
        .routes
        .get_mut(&damage.shot)
        .expect("authority dose is reported before its projectile's route is removed");
    // A bot has no recipient; an already-confirmed shot has spent its one private receipt.
    let Some(owner) = route.owner.take() else {
        return;
    };
    transport.private_damage.push(PrivateDamage {
        owner,
        shot: damage.shot,
        confirm: DamageConfirm {
            receipt: DamageReceipt::from(damage.shot),
            damage_tick: timeline.tick(),
        },
    });
}

fn forget_route_on_projectile_removal(
    remove: On<Remove<Projectile>>,
    shots: Query<&Shot>,
    mut transport: ResMut<ShotTransport>,
) {
    // A projectile without a `Shot` is an unkeyed tool or environment emission: it never had a
    // route (`queue_fire`).
    if let Ok(shot) = shots.get(remove.entity) {
        transport.routes.remove(&shot.0);
    }
}

fn flush_shot_transport(
    servers: Query<&Endpoint, With<Server>>,
    timeline: Res<LocalTimeline>,
    mut transport: ResMut<ShotTransport>,
    mut shot_trace: Option<ResMut<crate::shot_trace::ShotTrace>>,
    mut sender: ServerMultiMessageSender,
) {
    let server = servers
        .single()
        .expect("shot transport is installed with exactly one authority server");
    let now = timeline.tick();
    let public = core::mem::take(&mut transport.public);
    let private = core::mem::take(&mut transport.private_damage);
    if public.is_empty() && private.is_empty() {
        return;
    }
    let public_recipient_count = server.collection().iter().count();
    crate::shot_trace::record_global(&mut shot_trace, "transport", now.0, || {
        json!({
            "public_queued": public.len(),
            "private_damage_queued": private.len(),
            "public_recipient_count": public_recipient_count,
        })
    });

    // An empty server (or bots alone) has no observer to receive public facts.
    let public = public.iter().filter(|_| public_recipient_count > 0);
    for fact in public {
        let (sent, shot, authority_tick, stream, sequence) = match fact {
            PublicFact::Fire(event) => (
                sender.send::<FireEvent, OutcomeChannel>(event, server, &NetworkTarget::All),
                event.shot_id(),
                event.fire_tick,
                "fire",
                None,
            ),
            PublicFact::Path(outcome) => (
                sender.send::<FlightOutcome, OutcomeChannel>(outcome, server, &NetworkTarget::All),
                outcome.shot,
                Tick(outcome.tick),
                "path",
                Some(outcome.sequence),
            ),
        };
        sent.expect(
            "registered authority facts serialize into each live link's unbounded transport queue",
        );
        record_send(
            &mut shot_trace,
            now,
            shot,
            authority_tick,
            stream,
            sequence,
            public_recipient_count,
        );
    }

    for damage in private {
        // The owner may disconnect after the receipt was queued in the sim tick.
        if !server.collection().contains(&damage.owner) {
            continue;
        }
        sender.send_to_entities::<DamageConfirm, DamageChannel>(&damage.confirm, [damage.owner])
            .expect("a registered private receipt serializes into its live link's unbounded transport queue");
        record_send(
            &mut shot_trace,
            now,
            damage.shot,
            damage.confirm.damage_tick,
            "dmg",
            None,
            1,
        );
    }
}

/// One fact handed to the links of `targeted_recipients`, which send it again until it arrives.
fn record_send(
    trace: &mut Option<ResMut<crate::shot_trace::ShotTrace>>,
    now: Tick,
    shot: crate::ShotId,
    authority_tick: Tick,
    stream: &'static str,
    sequence: Option<u32>,
    targeted_recipients: usize,
) {
    let age = (now - authority_tick).max(0);
    crate::shot_trace::record(trace, "send", now.0, shot, || {
        json!({
            "s": stream,
            "age": age,
            "seq": sequence,
            "rcpt": targeted_recipients,
        })
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::net::protocol::FireEvent;
    use crate::spec::FireMechanism;

    fn authority_fire_fixture() -> (World, impl Fn() -> FireShell) {
        let mut world = World::new();
        world.init_resource::<LocalTimeline>();
        world.init_resource::<crate::ShotClock>();
        world.init_resource::<ShotTransport>();
        world.add_observer(queue_fire);
        let combatant = crate::CombatantId(7);
        let tank = world.spawn(combatant).id();
        // Fixture data: any weapon's first round exercises the route invariant.
        let weapon = crate::kind::fixture().body().weapons().next().unwrap();
        let round = weapon.rounds[0].round;
        let fire = move || {
            FireShell::of_round(
                &round,
                Vec3::ZERO,
                Vec3::ZERO,
                Dir3::NEG_Z,
                FireMechanism::Single,
                true,
                Some(crate::ballistics::ShotSource {
                    tank,
                    weapon: 0,
                    round: 0,
                }),
                Some(crate::ShotId {
                    combatant,
                    weapon: 0,
                    fire_tick: 0,
                }),
            )
        };
        (world, fire)
    }

    /// The game's damage model: replicas depend on an identity on every attributed authority
    /// fire. Silently dropping the event would leave them missing a real authority shot.
    #[test]
    #[should_panic(expected = "an attributed authority fire has its ShotId stamped at spawn")]
    fn an_attributed_fire_without_its_spawn_identity_is_a_bug() {
        let (mut world, fire) = authority_fire_fixture();
        let mut fire = fire();
        fire.shot = None;
        world.trigger(fire);
    }

    /// The game's damage model: a keyed event cannot skip routing as an unattributed tool
    /// emission; a network identity always carries the source that owns its presentation facts.
    #[test]
    #[should_panic(expected = "a network-keyed authority fire has its source from spawn")]
    fn a_keyed_fire_without_its_source_is_a_bug_at_emission() {
        let (mut world, fire) = authority_fire_fixture();
        let mut fire = fire();
        fire.shooter = None;
        world.trigger(fire);
    }

    /// The game's damage model: a genuinely unkeyed tool emission owes no network route or
    /// announcement. Treating that absence as corruption would break those tool callers.
    #[test]
    fn an_unkeyed_tool_emission_owes_no_transport_fact() {
        let (mut world, fire) = authority_fire_fixture();
        let mut fire = fire();
        fire.shooter = None;
        fire.shot = None;
        world.trigger(fire);
        let transport = world.resource::<ShotTransport>();
        assert!(transport.routes.is_empty());
        assert!(transport.public.is_empty());
    }

    /// The game's damage model: one ShotId owns one route and one announcement. Replacing a
    /// live route would announce a duplicate and could send its private receipt to another owner.
    #[test]
    #[should_panic(expected = "an authority ShotId has exactly one spawn-time route")]
    fn a_duplicate_spawn_identity_is_a_bug() {
        let (mut world, fire) = authority_fire_fixture();
        world.trigger(fire());
        world.trigger(fire());
    }

    /// The game's damage model: the authority's fire event carries the fuze mode the shell was
    /// fired in, through the real wire codec, and the receiver binds its own copy of the round in
    /// that mode, its burst on that mode's delay; a mode index the fuze does not list binds no
    /// round. A replica relies on this to fly the shot the authority fired: a mutant that wrote
    /// the default mode, or bound a refused index to the default, gives the two ends different
    /// bursts.
    #[test]
    fn a_fire_event_carries_the_fired_fuze_mode() {
        const TICK: u16 = 40;
        let rounds = ["88mm_APHE_ring", "88mm_HE"]
            .map(|key| crate::tank::WeaponRound::resolve(key).expect("a shipped round"));
        let fuzed = &rounds[1];
        let picked = crate::tank::FuzePicks::of(&rounds)
            .toggled(&rounds, 1)
            .expect("fixture: a fuze with several modes")
            .mode(1);
        let picked_delay = fuzed.fuze_modes()[usize::from(picked)].delay_s;

        let mut world = World::new();
        let mut timeline = LocalTimeline::default();
        timeline.apply_delta(TICK.into());
        world.insert_resource(timeline);
        world.insert_resource(crate::ShotClock(crate::sim_tick::SimTick::new(TICK.into())));
        world.init_resource::<ShotTransport>();
        world.add_observer(queue_fire);
        let combatant = crate::CombatantId(3);
        let tank = world.spawn(combatant).id();
        world.trigger(FireShell::of_round(
            &fuzed.in_mode(picked).expect("a listed mode"),
            Vec3::ZERO,
            Vec3::ZERO,
            Dir3::NEG_Z,
            FireMechanism::Single,
            true,
            Some(crate::ballistics::ShotSource {
                tank,
                weapon: 0,
                round: 1,
            }),
            Some(crate::ShotId {
                combatant,
                weapon: 0,
                fire_tick: TICK.into(),
            }),
        ));
        let queued = world.resource::<ShotTransport>().public.first();
        let Some(PublicFact::Fire(sent)) = queued else {
            panic!("the authority queues one fire event");
        };
        let bytes = postcard::to_allocvec(sent).expect("postcard encodes the event");
        let received: FireEvent = postcard::from_bytes(&bytes).expect("postcard decodes it");
        assert_eq!(received.fuze_mode, picked);
        let bound = rounds[usize::from(received.round)]
            .in_mode(received.fuze_mode)
            .expect("the receiver binds the fired mode");
        assert_eq!(bound.burst.map(|burst| burst.delay), Some(picked_delay));
        let unlisted = u8::try_from(fuzed.fuze_modes().len()).unwrap();
        assert_eq!(
            fuzed.in_mode(unlisted),
            None,
            "an unlisted mode binds no round"
        );
        assert_eq!(fuzed.in_mode(u8::MAX), None);
        assert_eq!(rounds[0].in_mode(1), None, "past a one-mode fuze's list");
        let inert = crate::tank::WeaponRound::resolve("88mm_AP").expect("a shipped round");
        assert!(inert.in_mode(0).is_some() && inert.in_mode(1).is_none());
    }
}
