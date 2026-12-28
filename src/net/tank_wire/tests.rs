use super::*;
use crate::net::matchmaking::MatchClosed;
use crate::net::test_harness::lock_real_udp_test;
use crate::track::transmission::{SteerState, TransmissionState};
use bevy::ecs::message::MessageCursor;
use lightyear::prelude::client::NetcodeClient;
use lightyear::prelude::*;
use std::time::Duration;

/// Receive admission must apply each mount's stops to its assembled wire slot. Clients would
/// otherwise accept another mount's travel or refuse valid authority angles.
#[test]
fn wire_limits_match_assembled_servo_indices() {
    use crate::tank::{ServoIndex, ServoSpec};

    let kind = crate::kind::fixture();
    let slots: Vec<_> = kind.body().servo_travel_limits().collect();
    let mut world = World::new();
    kind.spawn(&mut world.commands(), Transform::IDENTITY);
    world.flush();
    let mut servos = world.query::<(&ServoIndex, &ServoSpec)>();
    assert_eq!(servos.iter(&world).count(), slots.len());
    for (index, spec) in servos.iter(&world) {
        assert_eq!(slots[index.0], spec.travel_limits());
    }
}

/// The server's root for a tank of `kind`, in the state a spawn gives it.
fn sound_tank(kind: &Kind) -> impl Bundle + use<> {
    (
        NetTank,
        kind.share(),
        WornPaint::default(),
        ServoAngles(kind.body().initial_servo_angles()),
        TankTransmission(TransmissionState::from_spec(kind.drivetrain().trans())),
        kind.body()
            .weapon_state(&crate::tank::shell_load::ShellLoad::usual(kind.sheet())),
        Replicate::to_clients(NetworkTarget::All),
        InterpolationTarget::to_clients(NetworkTarget::All),
    )
}

/// One frame of both ends over a real socket.
fn step(server: &mut App, client: &mut App) {
    server.update();
    std::thread::sleep(Duration::from_micros(300));
    client.update();
    std::thread::sleep(Duration::from_micros(300));
    assert_eq!(
        client
            .world_mut()
            .query_filtered::<(), (With<NetTank>, Without<Kind>)>()
            .iter(client.world())
            .count(),
        0,
        "no client holds a tank without its kind, not for one frame"
    );
}

/// Replicon orders one entity's components by rule priority, and rules of equal priority in no
/// order a registration can rely on: a kind that shared its priority could be read after the state
/// it admits, and every join would be refused.
#[test]
fn the_kind_outranks_every_other_rule() {
    use bevy_replicon::shared::replication::rules::ReplicationRules;

    let mut app = crate::net::test_harness::base_app();
    app.add_plugins(lightyear::prelude::client::ClientPlugins {
        tick_duration: crate::sim_tick::SIM_STEP.timestep,
    });
    crate::net::protocol::plugin(&mut app);
    let kind = app.world_mut().register_component::<Kind>();
    let (first, rest) = (app.world().resource::<ReplicationRules>())
        .split_first()
        .expect("the protocol registers rules");
    assert!(first.components.iter().all(|rule| rule.id == kind));
    assert!(rest.iter().all(|rule| rule.priority < first.priority));
}

/// Tanks of every shipped kind reach one client, each with its own kind and state. A place read
/// against another order of folders, or state admitted against another tank's kind, fails here.
#[test]
fn a_client_holds_each_tank_as_its_own_kind() {
    let _udp = lock_real_udp_test();
    let (mut server, mut client) = crate::net::client::match_exit::in_match();
    let kinds: Vec<&Kind> = crate::kind::shipped_kinds().collect();
    for (nth, kind) in kinds.iter().enumerate() {
        server
            .world_mut()
            .spawn((crate::CombatantId(nth as u64), sound_tank(kind)));
    }
    for _ in 0..STEPS {
        step(&mut server, &mut client);
        let mut tanks =
            client
                .world_mut()
                .query::<(&crate::CombatantId, &Kind, &ServoAngles, &TankTransmission)>();
        let held: Vec<_> = tanks.iter(client.world()).collect();
        if held.len() < kinds.len() {
            continue;
        }
        for (combatant, held, angles, transmission) in held {
            let sent = kinds[combatant.0 as usize];
            assert_eq!(held.id(), sent.id());
            assert_eq!(angles.0, sent.body().initial_servo_angles());
            assert_eq!(
                transmission.0,
                TransmissionState::from_spec(sent.drivetrain().trans())
            );
        }
        return;
    }
    panic!("the tanks never reached the client within {STEPS} steps");
}

/// A client refuses what no tank of the kind can be in, with the cause, before the client holds it:
/// the drivetrain, the loading display and the views index a kind's own tables by this state. The match closes, the link
/// is not retried, and the lobby says why.
#[test]
fn foreign_tank_state_ends_the_match_with_its_cause() {
    let _udp = lock_real_udp_test();
    let kind = crate::kind::fixture();
    let slots = kind.body().servo_travel_limits().len();
    let refusal = refusal_of(|server, _, tank| {
        let mut angles = server.world_mut().get_mut::<ServoAngles>(tank).unwrap();
        angles.0.pop();
    });
    assert_eq!(
        refusal,
        TankRefusal::Servos(ServoAnglesError::Count {
            expected: slots,
            received: slots - 1,
        })
    );
    let gears = kind.drivetrain().trans().gears_fwd.len();
    let refusal = refusal_of(|server, _, tank| {
        let mut state = server
            .world_mut()
            .get_mut::<TankTransmission>(tank)
            .unwrap();
        state.0.gear = gears as u8 + 1;
    });
    assert_eq!(
        refusal,
        TankRefusal::Transmission(ForeignState::Gear {
            gear: gears as u8 + 1,
            reverse: false,
            gears,
        })
    );
    let refusal = refusal_of(|server, _, tank| {
        let mut state = server
            .world_mut()
            .get_mut::<TankTransmission>(tank)
            .unwrap();
        state.0.steer = another_mechanism(state.0.steer);
    });
    assert_eq!(refusal, TankRefusal::Transmission(ForeignState::Steering));
    let past = kind.livery().paints().len() as u8;
    let refusal = refusal_of(|server, _, tank| {
        (server.world_mut().entity_mut(tank)).insert(WornPaint(past));
    });
    assert_eq!(refusal, TankRefusal::Paint { place: past });
    let held = kind.body().weapons().len();
    let missing = TankRefusal::Weapons(ForeignGate::Weapons {
        sent: held - 1,
        held,
    });
    let refusal = refusal_of(|server, _, tank| {
        let mut gate = server.world_mut().get_mut::<WeaponGate>(tank).unwrap();
        gate.weapons.pop();
    });
    assert_eq!(refusal, missing);
    let carried = kind.sheet().spare_rounds();
    let refusal = refusal_of(|server, _, tank| {
        let mut gate = server.world_mut().get_mut::<WeaponGate>(tank).unwrap();
        gate.spare = carried + 1;
    });
    assert_eq!(
        refusal,
        TankRefusal::Weapons(ForeignGate::Spare {
            rounds: carried + 1,
            carried,
        })
    );
    let refusal = refusal_of(|server, _, tank| {
        let mut fuzes = server.world_mut().get_mut::<WeaponFuzes>(tank).unwrap();
        fuzes.weapons.pop();
    });
    assert_eq!(refusal, missing);
}

/// A client takes a tank only of a kind its lineup fields, stated before the tank's other parts and
/// never changed: it has loaded no view and no sounds for another, a tank of no kind answers no
/// reader, and a changed one would index its first body by another's servos and gears.
#[test]
fn a_tank_whose_kind_does_not_hold_ends_the_match_with_its_cause() {
    let _udp = lock_real_udp_test();
    let kind = crate::kind::fixture();
    let other = crate::kind::shipped_kinds()
        .find(|other| other.place() != kind.place())
        .expect("the fixture needs two shipped kinds");
    let refusal = refusal_of(|server, client, _| {
        let mut storage = client.world_mut().resource_mut::<ReplicationStorage>();
        storage.global.insert(Lineup::of(kind));
        server.world_mut().spawn(sound_tank(other));
    });
    assert_eq!(
        refusal,
        TankRefusal::NotFielded {
            place: other.place(),
        }
    );
    let refusal = refusal_of(|server, _, tank| {
        server.world_mut().entity_mut(tank).insert(other.share());
    });
    assert_eq!(
        refusal,
        TankRefusal::Rekinded {
            held: kind.place(),
            sent: other.place(),
        }
    );
    let refusal = refusal_of(|server, _, _| {
        server.world_mut().spawn(sound_tank(kind)).remove::<Kind>();
    });
    // Whichever of its parts is read first: Replicon promises no order among them.
    assert!(matches!(refusal, TankRefusal::Kindless { .. }), "{refusal}");
}

/// Fixture: updates of both ends within which a tank or a refusal must have arrived.
const STEPS: u32 = 2000;

fn another_mechanism(steer: SteerState) -> SteerState {
    match steer {
        SteerState::Geared { .. } => SteerState::ClutchBrake { behind: 0.0 },
        SteerState::ClutchBrake { .. } => SteerState::Geared {
            detent: None,
            neutral_hold: false,
        },
    }
}

/// Why a client holding a sound tank of the fixture kind refuses what `spoil` makes the server
/// send.
fn refusal_of(spoil: impl FnOnce(&mut App, &mut App, Entity)) -> TankRefusal {
    let (mut server, mut client) = crate::net::client::match_exit::in_match();
    let kind = crate::kind::fixture();
    let tank = server.world_mut().spawn(sound_tank(kind)).id();
    let mut spoil = Some(spoil);
    let mut closed = MessageCursor::<MatchClosed>::default();
    let mut causes = Vec::new();
    for _ in 0..STEPS {
        step(&mut server, &mut client);
        let mut tanks = client
            .world_mut()
            .query::<(&Kind, &ServoAngles, &TankTransmission)>();
        let held: Vec<_> = tanks.iter(client.world()).collect();
        assert!(
            held.iter().all(|(held, angles, transmission)| {
                held.id() == kind.id()
                    && angles.0 == kind.body().initial_servo_angles()
                    && transmission.0 == TransmissionState::from_spec(kind.drivetrain().trans())
            }),
            "what the client refuses it never holds"
        );
        if !held.is_empty()
            && let Some(spoil) = spoil.take()
        {
            spoil(&mut server, &mut client, tank);
        }
        causes.extend(
            closed
                .read(client.world().resource::<Messages<MatchClosed>>())
                .cloned(),
        );
        if !causes.is_empty() {
            break;
        }
    }
    assert!(
        spoil.is_none(),
        "a sound tank reaches the client unrefused: {causes:?}"
    );
    crate::net::client::match_exit::advance_past_reconnect_window(&mut client);
    // Fixture frames allow the lifecycle's deferred despawn and lobby transition to settle,
    // with each frame advancing beyond the policy's reconnect window.
    for _ in 0..8 {
        server.update();
        client.update();
        assert_eq!(
            client
                .world_mut()
                .query_filtered::<(), With<NetcodeClient>>()
                .iter(client.world())
                .count(),
            0,
            "a refused stream loses its link and never reconnects"
        );
    }
    assert_eq!(
        *client.world().resource::<State<crate::flow::Flow>>().get(),
        crate::flow::Flow::Lobby
    );
    let connection = client
        .world()
        .resource::<crate::net::client::ClosedConnection>();
    let Some(cause @ ServerGone::Tank(refusal)) = &connection.cause else {
        panic!("the match ended for another cause: {:?}", connection.cause);
    };
    let (told, refusal) = (cause.told(), refusal.clone());
    assert_eq!(causes, [MatchClosed::Ended(told.to_string())]);
    assert!(
        client
            .world_mut()
            .query::<&Text>()
            .iter(client.world())
            .any(|text| text.0.contains(&*told)),
        "the production lobby tells the player what happened"
    );
    refusal
}

/// Every reader of a tank's transmission indexes its kind's ladder by the gear and matches its
/// mechanism: a state outside either would panic there, and a value that is not finite would reach
/// the engine's sound and the HUD. The state a spawn gives, and each gear of either ladder, passes.
#[test]
fn a_transmission_state_is_one_its_kind_can_be_in() {
    let trans = crate::kind::fixture().drivetrain().trans();
    let sound = TransmissionState::from_spec(trans);
    for (reverse, gears) in [
        (false, trans.gears_fwd.len()),
        (true, trans.gears_rev.len()),
    ] {
        for gear in 1..=gears as u8 {
            let state = TransmissionState {
                gear,
                reverse,
                ..sound
            };
            assert_eq!(trans.admit_state(&state), Ok(()));
        }
        for gear in [0, gears as u8 + 1, u8::MAX] {
            let state = TransmissionState {
                gear,
                reverse,
                ..sound
            };
            assert_eq!(
                trans.admit_state(&state),
                Err(ForeignState::Gear {
                    gear,
                    reverse,
                    gears
                })
            );
        }
    }
    for state in [
        TransmissionState {
            omega_e: f32::NAN,
            ..sound
        },
        TransmissionState {
            brake_pedal: f32::INFINITY,
            ..sound
        },
    ] {
        assert_eq!(trans.admit_state(&state), Err(ForeignState::NotFinite));
    }
}

/// Replica presentation relies on admission rejecting non-finite, incomplete and out-of-travel
/// samples. Continuous mounts deliberately retain finite unwrapped travel without quantisation.
#[test]
fn admission_preserves_only_complete_poses_inside_the_data_domain() {
    // Fixture stops in radians, with one continuous slot beside limited mounts.
    let slots = [
        Some((-0.5, 0.75)),
        None,
        Some((-1.0, 2.0)),
        Some((0.0, 0.0)),
    ];
    let admit = |mut bytes: &[u8]| admit_servos(&mut bytes, slots.into_iter());
    let refused = |bytes: &[u8]| match admit(bytes) {
        Err(TankRefusal::Servos(refusal)) => refusal,
        other => panic!("admission refuses the pose as a pose: {other:?}"),
    };
    for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        for slot in 0..slots.len() {
            let mut angles = vec![0.0; slots.len()];
            angles[slot] = value;
            let bytes = postcard::to_allocvec(&angles).unwrap();
            assert_eq!(refused(&bytes), ServoAnglesError::NonFinite { slot });
        }
    }
    for received in [0, 1, 3, 5] {
        let bytes = postcard::to_allocvec(&vec![0.0f32; received]).unwrap();
        assert_eq!(
            refused(&bytes),
            ServoAnglesError::Count {
                expected: slots.len(),
                received
            }
        );
    }
    for (slot, limits) in slots.iter().enumerate() {
        if let Some((min, max)) = limits {
            for value in [min.next_down(), max.next_up(), f32::MIN, f32::MAX] {
                let mut angles = vec![0.0; slots.len()];
                angles[slot] = value;
                let bytes = postcard::to_allocvec(&angles).unwrap();
                assert_eq!(refused(&bytes), ServoAnglesError::OutOfTravel { slot });
            }
        }
    }
    for continuous in [f32::MIN, f32::MAX, std::f32::consts::TAU * 2.0] {
        let values = vec![-0.5, continuous, 2.0, 0.0];
        let bytes = postcard::to_allocvec(&values).unwrap();
        let pose = admit(&bytes).unwrap();
        assert_eq!(pose.0, values);
        assert_eq!(postcard::to_allocvec(&pose).unwrap(), bytes);
        assert_eq!(bytes.len(), 1 + 4 * values.len());
    }
    assert!(matches!(admit(&[]), Err(TankRefusal::Unreadable { .. })));
}

/// Admitted continuous travel spans finite f32; an overflowing subtraction must never put an
/// infinite interpolated angle into the client's optic or transform readers.
#[test]
fn admitted_extreme_continuous_travel_has_a_finite_convex_blend() {
    let admit_angle = |angle: f32| {
        let bytes = postcard::to_allocvec(&vec![angle]).unwrap();
        admit_servos(&mut bytes.as_slice(), [None].into_iter()).unwrap()
    };
    for t in [0.0, 0.25, 0.5, 0.75, 1.0] {
        let angle = crate::net::protocol::servo_angles_lerp(
            admit_angle(f32::MIN),
            admit_angle(f32::MAX),
            t,
        )
        .0[0];
        assert!(angle.is_finite());
        assert!((f32::MIN..=f32::MAX).contains(&angle));
        if t == 0.5 {
            assert_eq!(angle, 0.0);
        }
    }
    assert_eq!(
        crate::net::protocol::servo_angles_lerp(admit_angle(f32::MAX), admit_angle(1.0), 1.0).0,
        vec![1.0]
    );
}
