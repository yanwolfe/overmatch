//! The CI-scale §13.6 gate.
//!
//! One test does the gating; the rest prove the gate itself is not vacuous, which for a fuzzer is
//! the failure mode that matters. A ray generator that misses the tank, a target set that resolves
//! to nothing, or a finding path that never fires all produce a green run that means nothing.

use super::*;
use crate::spec::VolumeSpec;
use crate::tank::shell_load::ShellLoad;

/// The CI-scale ray count.
///
/// §13.6 asks for 10⁵–10⁶ at bake scale (`cargo run --bin ballistic_fuzzer`); this is the tenth of
/// that which fits in a test suite. MEASURED on the M4: ~1.0 s for one tank's world plus 10⁴ rays,
/// against the 30 s budget — the ceiling is the whole suite's patience, not this test's need.
const CI_RAYS: u64 = 10_000;

/// A run of `config` at a tank of `kind`.
fn run_at(kind: &Kind, config: FuzzConfig) -> Report {
    fuzz(kind, &config).expect("the probe world builds")
}

/// A run of `config` at the fixture tank, for a test of the instrument itself.
fn run(config: FuzzConfig) -> Report {
    run_at(crate::kind::fixture(), config)
}

/// THE GATE. Every §13.6 invariant, over 10⁴ rays at every shipped tank, and no corridor reaching
/// a crew box or a stowed shell at all.
///
/// ANTI-VACUITY, on the same runs: a gate that never reaches the crew has not cleared them, it has
/// ignored them. Every crew box and every shell lying in the racks is crossed and has a cost-to-reach
/// recorded, and the generator stays on the target.
#[test]
fn the_union_field_contract_holds_at_ci_scale() {
    for kind in crate::kind::shipped_kinds() {
        let tank = kind.id();
        let report = run_at(
            kind,
            FuzzConfig {
                rays: CI_RAYS,
                ..default()
            },
        );

        assert!(
            report.violations.is_empty(),
            "{tank}: §13.6 invariant violated at seed {} — replay the named ray with that seed, it \
             depends on nothing else:\n{:#?}",
            report.seed,
            report.violations,
        );
        assert!(
            report.duplication_checks > 0,
            "{tank}: the idempotence/monotonicity gate never ran — no ray crossed material, or the \
             stride is larger than the run"
        );
        assert!(
            report.walk_errors.is_empty(),
            "{tank}: a corridor through the tank failed to walk. Every one of these is a round that \
             stops dead in mid-armour — re-fire the named ray with `--replay` at this seed, it \
             depends on nothing else:\n{:#?}",
            report.walk_errors,
        );

        assert!(
            report.regions.is_empty(),
            "{tank}: a corridor reaches crew or ammunition below the gate floor — an effectively \
             unarmoured route into the tank. There is no exemption: fix it in the model.\n{}",
            render(&report),
        );

        let is_crew = |volume: &VolumeSpec| volume.component().is_some_and(|c| c.crew.is_some());
        let crew = (kind.sheet().volumes.iter()).filter(|(_, volume)| is_crew(volume));
        let load = ShellLoad::usual(kind.sheet());
        // One of them is in the gun.
        let lying = usize::from(load.counts().iter().sum::<u16>()) - 1;
        let shells = kind.body().stowed().shells().iter().take(lying);
        for volume in (crew.map(|(name, _)| name)).chain(shells.map(|shell| &shell.name)) {
            assert!(
                report.presence_census.get(volume).is_some_and(|n| *n > 0),
                "{tank}: no ray crossed `{volume}` in {CI_RAYS} rays — the gate is not covering it",
            );
            assert!(
                report.min_reach.contains_key(volume),
                "{tank}: `{volume}` was crossed but no cost-to-reach was recorded for it",
            );
        }
        for strip in kind.body().belts().strips() {
            let crossed = report.presence_census.get(strip.name);
            assert!(crossed.is_some(), "{tank}: no ray crossed {}", strip.name);
        }
        assert!(
            report.rays_crossing > report.rays / 10,
            "{tank}: only {} of {} rays met the tank — the generator has drifted off the target",
            report.rays_crossing,
            report.rays,
        );
    }
}

/// The gate has teeth: raise the finding floor until real corridors appear, and the run must FAIL.
///
/// Without this, a clean tank would make the gate's headline assertion unfalsifiable — it would
/// pass just as happily if the finding path produced nothing at all.
#[test]
fn a_corridor_above_the_gate_floor_fails_the_gate() {
    let report = run(FuzzConfig {
        rays: 2_000,
        // Above the tank's thinnest authored plate, so ordinary roof and belly shots qualify.
        finding_floor: Some(60.0),
        ..default()
    });
    assert!(
        !report.regions.is_empty(),
        "raising the floor to 60 reference-mm found no corridor at all — the finding path is dead"
    );
    // The floor probe is not one of the guns: a raised floor flies the least capable round faster
    // than any gun fires it, and a route it takes after a bounce need not be one a gun's own disc
    // and capability take. So the sweep's liveness is asserted over the run, not per region.
    assert!(
        report
            .regions
            .iter()
            .any(|region| region.admitting.is_some()),
        "no gun was admitted through any opening the raised floor found — the sweep is dead"
    );
    for region in &report.regions {
        assert_eq!(
            region.measurements.len(),
            probe_rounds().len(),
            "every opening is measured against every gun"
        );
    }
    assert!(
        !report.is_clean(),
        "a corridor to crew or ammunition must fail the gate, unconditionally"
    );
}

/// The instrument measures what the game fires: every shipped gun/round combination is a probe exactly as that gun
/// fires it (the body that meets the plate, at the gun's muzzle speed), and the list is ascending
/// by calibre, which the sweep's first-admitting rule relies on. A copied list that drifts from the
/// registry, or an unsorted one, fails here.
#[test]
fn the_probes_are_the_shipped_rounds_as_fired_in_calibre_order() {
    let guns = crate::guns::GunRegistry::shipped();
    let probes = probe_rounds();
    assert_eq!(probes.len(), guns.fired_rounds().count());
    for (gun, key, round) in guns.fired_rounds() {
        let probe = probes
            .iter()
            .find(|probe| probe.gun.key == gun && probe.name == key)
            .unwrap_or_else(|| panic!("{key} is not a probe"));
        assert_eq!(probe.body(), round.penetrator, "{key}");
        assert_eq!(probe.speed.to_bits(), round.muzzle_speed.to_bits(), "{key}");
    }
    assert!(
        probes
            .windows(2)
            .all(|pair| pair[0].caliber <= pair[1].caliber)
    );
}

/// A run of zero rays exercises no gate, so it is refused rather than reported clean: the operator
/// who typed `--rays 0` and the caller who relies on a clean report both see the cause.
#[test]
fn a_run_of_no_rays_is_refused() {
    let error = fuzz(
        crate::kind::fixture(),
        &FuzzConfig {
            rays: 0,
            ..default()
        },
    )
    .expect_err("a run of no rays exercises no gate");
    assert!(error.contains("rays"), "{error}");
}

/// Determinism: the same seed replays exactly, and a different seed does not.
#[test]
fn a_run_is_a_pure_function_of_its_seed() {
    let of_seed = |seed| {
        run(FuzzConfig {
            rays: 400,
            seed,
            ..default()
        })
    };
    let once = of_seed(0x0713);
    assert_eq!(once.target, crate::kind::fixture().sheet().display_name);
    assert!(render(&once).starts_with(&format!("# Ballistic ray fuzzer — {}", once.target)));
    let again = of_seed(0x0713);
    assert_eq!(
        once.min_reach, again.min_reach,
        "two runs at one seed must measure the same tank"
    );
    assert_eq!(once.presence_census, again.presence_census);
    assert_eq!(
        once.walk_errors.len(),
        again.walk_errors.len(),
        "even the failures replay"
    );

    let other = of_seed(0x1234_5678);
    assert_ne!(
        once.presence_census, other.presence_census,
        "a different seed must fire different rays"
    );
}

/// The game's damage model panics on a broken material binding. The fuzzer must retain each
/// reproducing ray and continue, so one bug cannot hide the later rays in the same survey.
#[test]
fn a_walk_panic_is_reported_per_ray_and_the_hunt_continues() {
    let mut app = probe_world(crate::kind::fixture()).expect("the probe world builds");
    for mut volume in app
        .world_mut()
        .query::<&mut super::super::BallisticVolume>()
        .iter_mut(app.world_mut())
    {
        volume.material.factor = f32::NAN;
    }
    let config = FuzzConfig {
        rays: 64,
        duplication_stride: 0,
        max_region_sweeps: 0,
        ..default()
    };
    app.init_resource::<FuzzOutput>()
        .insert_resource(FuzzJob(config.clone()))
        .add_systems(Update, run_fuzz.run_if(resource_exists::<FuzzJob>));
    app.update();
    let report = &app.world().resource::<FuzzOutput>().0;
    assert_eq!(report.rays, config.rays);
    assert!(
        report.walk_errors.len() > 1,
        "the hunt must survive its first panic"
    );
    assert!(
        report
            .walk_errors
            .windows(2)
            .all(|pair| pair[0].ray < pair[1].ray)
    );
    assert!(
        report
            .walk_errors
            .iter()
            .all(|failure| failure.error.contains("finite nonnegative resistance"))
    );
    assert!(!report.is_clean());
    assert!(!app.world().contains_resource::<FuzzJob>());
}
