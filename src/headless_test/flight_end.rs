//! The game's damage model: how long the authority keeps a flight.

use super::*;
use crate::ballistics::path::PathImpact;
use crate::ballistics::{FireShell, FlightOutcome, Projectile};
use crate::{CombatantId, ShotId};

#[derive(Resource, Default)]
struct Told(Vec<FlightOutcome>);

/// The game's damage model: a flight ends, and nobody is told, in the step that leaves nothing solid
/// ahead of it; one that can still land does, on land beyond the play area too. The server's cost of
/// a round rests on the first, the dust on that land on the second. Mutants: a flight kept down to
/// the floor; an end that is told; the play area's edge taken for the end of what is solid.
#[test]
fn a_flight_ends_when_nothing_solid_lies_ahead_and_not_before() {
    // Fixture: flat ground to 128 m from the centre, round a play area to 32 m.
    let (edge, wall) = (128.0, 32.0);
    let manifest = crate::map::tests::fixture_manifest_with_land_beyond(edge, wall);
    let grid = crate::terrain_grid::HeightGrid::new(vec![0.0; 81].into(), 9, manifest.extent);
    let mut app = booted_sim_on_map(Some(grid), Some(manifest), None);
    app.init_resource::<Told>()
        .add_observer(|path: On<FlightOutcome>, mut told: ResMut<Told>| told.0.push(path.clone()));
    start_fixed_clock(&mut app);
    app.update();
    let step_s = app.world().resource::<Time<Fixed>>().delta_secs();
    let round = crate::rounds::tests::of_type("Blunt", "1.0", "0.02", "");
    let mut fire = |weapon, birth, direction| {
        let shot = ShotId {
            combatant: CombatantId(91),
            weapon,
            fire_tick: 0,
        };
        let mut fire = FireShell::of_round(
            &round,
            birth,
            birth,
            direction,
            crate::spec::FireMechanism::Single,
            false,
            None,
            Some(shot),
        );
        fire.speed = 1.0 / step_s; // Fixture: a metre a step, and no drag.
        fire.drag_k = 0.0;
        app.world_mut().trigger(fire);
        app.world_mut().flush();
        let mut live = app
            .world_mut()
            .query_filtered::<&Transform, With<Projectile>>();
        let mut last = birth;
        // A metre a step crosses the map in fewer steps than this.
        for _ in 0..(2.0 * edge) as u32 {
            app.update();
            match live.single(app.world()) {
                Ok(at) => last = at.translation,
                Err(_) => {
                    return (
                        last,
                        std::mem::take(&mut app.world_mut().resource_mut::<Told>().0),
                    );
                }
            }
        }
        panic!("the flight goes on at {last}");
    };

    let (last, told) = fire(1, Vec3::new(edge - 1.5, 40.0, 0.0), Dir3::X);
    assert!((edge - 1.0..=edge).contains(&last.x), "last seen at {last}");
    assert!(told.is_empty(), "{told:?}");

    let down = Dir3::new(Vec3::new(1.0, -1.0, 0.0)).unwrap();
    let (_, told) = fire(2, Vec3::new(wall - 2.0, 40.0, 0.0), down);
    let [path] = &told[..] else {
        panic!("one landing: {told:?}")
    };
    assert!(path.stopped);
    let Some(PathImpact::Ground { at, .. }) = path.impact else {
        panic!("on the ground: {path:?}")
    };
    assert!((wall..edge).contains(&at.x), "beyond the play area: {at}");
}
