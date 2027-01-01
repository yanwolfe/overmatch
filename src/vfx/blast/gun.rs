//! The game's visual effects: what a shot throws at its muzzle. Its gas burns, then stands as smoke; it
//! flashes; and under a low muzzle it blows dust off the ground.
//!
//! One number sizes all three: what the powder's gas still holds once the shell has left
//! ([`crate::guns::MuzzleBlast`]), whatever the gun. The [`MuzzleShape`] says which film shows the gas and
//! how much of it still burns outside the barrel. As the same share of every charge turns to smoke, a cloud
//! half as large is half as thick to look through.
//!
//! A mount that fires on throws one cloud of smoke in [`ONE_CLOUD_S`]: a round that comes sooner thickens
//! the one that stands, so no smoke is lost, and shows its fire alone.

use bevy::prelude::*;

use super::film::Pour;
use super::look::look;
use super::{Belt, Bit, Blaster, Blasts, Clock, Filmed, Flash, Kind, STILL, laid, mirrored};
use crate::ballistics::{FireShell, STALE_FIRE_S};
use crate::guns::MuzzleShape;
use crate::vfx::ViewRng;
use crate::vfx::ground::PaintedGround;

/// Resolution: how finely the smoke of a mount that fires on is told apart. At 14 rounds a second a cloud
/// for each would hang 27 in front of the sight.
const ONE_CLOUD_S: f32 = 0.3;
/// Resolution: how long a later round's smoke takes to join the cloud, or that would jump.
pub(super) const JOINS_S: f32 = 0.03;

/// A tank and which of its guns.
pub(super) type Mount = (Entity, usize);

pub(super) fn fired(
    shot: On<FireShell>,
    mut blaster: Blaster,
    ground: PaintedGround,
    stands: Query<&GlobalTransform>,
    mut dice: ResMut<ViewRng>,
    mut commands: Commands,
) {
    // As its sound does (`sfx::gun`): a late shot brings both or neither.
    if shot.ago_s > STALE_FIRE_S {
        return;
    }
    let look = look();
    let size = look.scale.size * (shot.blast.energy_j / look.gas.reference_j).cbrt();
    // Its film, how much of the gas burns outside, and the sides it glows on beside ahead.
    let (pour, burns, sides) = match shot.blast.shape {
        MuzzleShape::MuzzleBrake => (Pour::Brake, 1.0, &[-1.0, 1.0][..]),
        MuzzleShape::Plain => (Pour::Plain, 1.0, &[][..]),
        MuzzleShape::FlashHider => (Pour::Plain, look.gas.hidden_burns, &[][..]),
    };
    let (muzzle, along) = (shot.origin, *shot.direction);
    let ahead = |metres: f32| muzzle + along * metres * size;
    // Neither the gas nor its light knows of a wall ahead: one nearer than its embers has them behind it.
    let flash = Flash {
        clock: Clock::Gas,
        look: &look.muzzle_light,
        size,
        white_at: ahead(look.muzzle_flash.lights_ahead_m.0),
        embers_at: ahead(look.muzzle_flash.lights_ahead_m.1),
        white: 1.0,
        embers: burns,
    };

    // A brake's jets lean with the tank. A shot of no tank, or of one gone since, has none to lean with.
    let tank = (shot.shooter).and_then(|source| stands.get(source.tank).ok());
    let up = tank.map_or(Dir3::Y, GlobalTransform::up);
    let mut axes = Mat3::from_quat(Transform::IDENTITY.looking_to(along, up).rotation);
    let aside = axes.x_axis;
    axes.x_axis *= mirrored(&mut dice);
    let mount = (shot.shooter).map(|source| (source.tank, source.weapon));
    let joins =
        mount.is_some_and(|mount| blaster.blasts.join(mount, blaster.time.elapsed_secs_f64()));
    let gas = Filmed {
        pour,
        axes,
        rises: Vec3::Y,
        above: (muzzle.y - blaster.ground(muzzle.xz())).max(0.0),
        smoke: look.gas.smoke_linear,
        soil: look.gas.smoke_linear,
        thick: if joins { 0.0 } else { size },
        fire: size * burns,
        fire_cd_m2: look.gas.fire_cd_m2,
        flash,
        // Fire alone has no use for the sun.
        sunlit: if joins {
            0.0
        } else {
            blaster.sunlit(muzzle, size)
        },
        belt: mount.filter(|_| !joins).map(|mount| Belt {
            mount,
            later_s: Vec::new(),
        }),
    };
    (blaster.blasts).add(&blaster.time, muzzle, size, Vec::new(), Kind::Cloud(gas));

    let glows = &look.muzzle_flash;
    let glow = |start: Vec3, radius_m: f32, colour: Vec3| Bit {
        start,
        size: radius_m * size,
        colour,
        ends_s: glows.glow_s,
        ..STILL
    };
    let mut bits = vec![glow(ahead(glows.ahead_m), glows.glow_m, glows.glow_cd_m2)];
    bits.extend(sides.iter().map(|side| {
        let at = muzzle + aside * (side * glows.aside_m * size);
        glow(at, glows.aside_glow_m, glows.aside_glow_cd_m2)
    }));
    blaster.flash(muzzle, bits, flash, &mut commands);
    blaster.blow(muzzle, along, size, flash, &ground, &mut dice);
}

impl Blasts {
    /// Let a round fired by `mount` now thicken the smoke of the last ones, if that is young enough to take it.
    fn join(&mut self, mount: Mount, now_s: f64) -> bool {
        for blast in self.live.iter_mut().rev() {
            let age = (now_s - blast.since_s) as f32;
            if let Kind::Cloud(Filmed {
                belt: Some(belt), ..
            }) = &mut blast.kind
                && belt.mount == mount
                && age < ONE_CLOUD_S
            {
                belt.later_s.push(age);
                return true;
            }
        }
        false
    }
}

impl Blaster<'_> {
    /// The dust a shot blows off the ground under its muzzle, as damp as that lies: it sweeps the surface,
    /// where a shell digs. The nearer the muzzle, in lengths of the shot, the more; so a machine gun's gas
    /// lifts none.
    fn blow(
        &mut self,
        muzzle: Vec3,
        along: Vec3,
        size: f32,
        flash: Flash,
        ground: &PaintedGround,
        dice: &mut ViewRng,
    ) {
        let (Some((table, painted)), Some(grid)) = (ground.resolved(), &self.ground) else {
            return; // A world with no painted terrain has no ground to blow at.
        };
        if !grid.contains_xz(muzzle.x, muzzle.z) {
            return; // Nor has a place past the map's edge.
        }
        let look = look();
        let above = muzzle.y - self.ground(muzzle.xz());
        let near = 1.0 - above.max(0.0) / (look.ring.under_m * size);
        if near <= 0.0 {
            return;
        }
        let soils = crate::terrain_blend::dust_sources(table, &painted.wetness_at(muzzle.xz()));
        let gives: f32 = soils.iter().map(|(share, _)| share).sum();
        if gives <= 0.0 {
            return;
        }
        let soil: Vec3 = (soils.iter())
            .map(|(share, soil)| soil.bare.albedo * soil.albedo_gain() * (share / gives))
            .sum();
        let dust = soil * look.burst.lumps_shade;
        let foot = muzzle.xz() + along.xz().normalize_or_zero() * look.ring.ahead_m * size;
        // Resolution: the slope of the ground over as far as the ring's middle is wide.
        let over = 2.0 * size;
        let climbs = |way: Vec2| self.ground(foot + way * over) - self.ground(foot - way * over);
        let normal = Vec3::new(-climbs(Vec2::X), 2.0 * over, -climbs(Vec2::Y)).normalize();
        let at = foot.extend(self.ground(foot)).xzy();
        let ring = Filmed {
            pour: Pour::Ring,
            axes: laid(normal, normal, dice),
            rises: normal,
            above: 0.0,
            smoke: dust,
            soil: dust,
            thick: near * gives,
            fire: 0.0,
            fire_cd_m2: 0.0,
            flash,
            sunlit: self.sunlit(at, size),
            belt: None,
        };
        (self.blasts).add(&self.time, at, size, Vec::new(), Kind::Cloud(ring));
    }
}

#[cfg(test)]
mod tests {
    use bevy::time::Virtual;

    use super::super::{grow_old, limit};
    use super::*;
    use crate::ballistics::{FireShellOrigin, ShotSource};
    use crate::fill::ShownFill;
    use crate::ground_types::GroundTypes;
    use crate::guns::MuzzleBlast;
    use crate::terrain_grid::{FIXTURE_EXTENT, HeightGrid};
    use crate::track_prints::PrintDepths;
    use crate::view::PlayerView;

    /// FIXTURE DATA: a shot straight ahead from 2 m over the origin.
    fn shot(energy_j: f32, shape: MuzzleShape, weapon: usize) -> FireShell {
        FireShell {
            effects: crate::rounds::FlightEffects::fixture_traced(),
            blast: MuzzleBlast { energy_j, shape },
            birth: Vec3::Y * 2.0,
            origin: Vec3::Y * 2.0,
            direction: Dir3::NEG_Z,
            speed: 800.0,
            caliber: 0.088,
            mass: 10.0,
            drag_k: crate::ballistics::fixture_drag_k(0.088, 10.0),
            nose_factor: 0.5,
            penetrator_caliber: 0.088,
            penetrator_mass: 10.0,
            wound: 10.0,
            burst: None,
            fuze_mode: 0,
            contact: crate::rounds::ContactPreset::fixture(),
            mechanism: crate::spec::FireMechanism::Automatic,
            tracer: false,
            shooter: Some(ShotSource {
                tank: Entity::PLACEHOLDER,
                weapon,
                round: 0,
            }),
            shot_origin: FireShellOrigin::Local,
            into_step: default(),
            ago_s: 0.0,
            shot: None,
        }
    }

    /// FIXTURE: a level field, all of it of the ground that nothing paints, which gives a blast this share of
    /// its dust in this colour.
    fn field(erodibility: f32, colour_srgb: [f32; 3]) -> App {
        let mut table = GroundTypes::load_shipped();
        for ground in table.types.values_mut() {
            ground.dust.erodibility.value = erodibility;
            ground.dust.colour_srgb.value = colour_srgb;
        }
        let mut app = App::new();
        app.init_resource::<Blasts>()
            .init_resource::<ShownFill>()
            .init_resource::<Time<Virtual>>()
            .insert_resource(ViewRng::seeded(42))
            .insert_resource(HeightGrid::new([0.0; 4].into(), 2, FIXTURE_EXTENT))
            .insert_resource(PrintDepths::unpainted())
            .insert_resource(table)
            .add_observer(fired);
        app
    }

    fn fire(app: &mut App, shot: FireShell) {
        app.world_mut().trigger(shot);
        app.world_mut().flush();
    }

    /// The clouds of these films, with the age each has.
    fn clouds<'a>(app: &'a App, pours: &[Pour]) -> Vec<(&'a Filmed, f32)> {
        let now_s = app.world().resource::<Time<Virtual>>().elapsed_secs_f64();
        let live = &app.world().resource::<Blasts>().live;
        live.iter()
            .filter_map(|blast| match &blast.kind {
                Kind::Cloud(cloud) if pours.contains(&cloud.pour) => {
                    Some((cloud, blast.age(now_s)))
                }
                _ => None,
            })
            .collect()
    }

    /// What a gun shows is sized by the gas it lets go and by nothing else it is: ADR-0034 and the picture of a
    /// small gun beside a large one rely on it. Mutants: a size by the calibre or the shell; a light as strong
    /// as the size, not as its square.
    #[test]
    fn a_shot_is_as_large_as_its_gas_has_energy() {
        let drawn = |shot: FireShell| {
            let mut app = field(1.0, [0.5; 3]);
            fire(&mut app, shot);
            let (cloud, _) = clouds(&app, &[Pour::Brake, Pour::Plain])[0];
            let (flash, thick) = (cloud.flash.gives(0.0).0, cloud.thick);
            let live = &app.world().resource::<Blasts>().live;
            assert!(live.iter().all(|blast| blast.size == live[0].size));
            (live[0].size, flash, thick)
        };
        let gun = || shot(1.0e6, MuzzleShape::Plain, 0);
        let (size, light, thick) = drawn(gun());
        let other = FireShell {
            speed: 300.0,
            caliber: 0.02,
            mass: 0.1,
            penetrator_caliber: 0.02,
            penetrator_mass: 0.1,
            ..gun()
        };
        assert_eq!(drawn(other), (size, light, thick));
        let (twice, brighter, thicker) = drawn(shot(8.0e6, MuzzleShape::Plain, 0));
        assert!((twice / size - 2.0).abs() < 1e-4, "{size} to {twice}");
        assert!((brighter / light - 4.0).abs().max_element() < 1e-3);
        assert!((thicker / thick - 2.0).abs() < 1e-4);
    }

    /// A gun that fires on loses none of its rounds' smoke, throws no more than one cloud of it in 0.3 s,
    /// and shows the fire of every round; another gun's rounds do not count. The sight behind a machine gun
    /// relies on it. Mutants: a round that is dropped; one cloud a round; a cloud that takes rounds for as
    /// long as it stands; two mounts that share one.
    #[test]
    fn a_belt_loses_no_smoke_and_throws_few_clouds() {
        let mut app = field(1.0, [0.5; 3]);
        let (rounds, every_s) = (14, 1.0 / 14.0);
        for _ in 0..rounds {
            for weapon in [1, 2] {
                fire(&mut app, shot(7.5e3, MuzzleShape::FlashHider, weapon));
            }
            app.world_mut()
                .resource_mut::<Time<Virtual>>()
                .advance_by(std::time::Duration::from_secs_f32(every_s));
        }
        let all = clouds(&app, &[Pour::Plain]);
        assert_eq!(all.len(), 2 * rounds, "a fire for each");
        for weapon in [1, 2] {
            let smoke: Vec<_> = (all.iter())
                .filter(|(cloud, _)| {
                    (cloud.belt.as_ref()).is_some_and(|belt| belt.mount.1 == weapon)
                })
                .collect();
            let most = (rounds as f32 * every_s / ONE_CLOUD_S).ceil() as usize;
            assert!(smoke.len() <= most, "{} clouds", smoke.len());
            let one = smoke[0].0.thick;
            let held: f32 = smoke.iter().map(|(cloud, age)| cloud.thick(*age)).sum();
            assert!((held / one - rounds as f32).abs() < 1e-2, "{}", held / one);
        }
    }

    /// How long the smoke and the dust of a gun stand, s, before the eye behind it, while all round it `guns`
    /// more fire every 7 s and `belts` machine guns without a pause, as they did before.
    fn stand_amid(guns: usize, belts: usize) -> [f32; 2] {
        let mut app = field(1.0, [0.5; 3]);
        app.add_plugins(limit::plugin).add_systems(First, grow_old);
        app.world_mut()
            .spawn((PlayerView, GlobalTransform::from_xyz(0.0, 2.3, 4.0)));
        // The nth of them, from 28 m on, each farther than the last and all round.
        let away = |nth: usize, shot: FireShell| {
            let (turn, far_m) = (2.4 * nth as f32, 20.0 + 8.0 * nth as f32);
            let origin = Vec3::new(turn.sin() * far_m, 2.0, turn.cos() * far_m);
            FireShell { origin, ..shot }
        };
        // At 14 pictures a second, a round of every belt in each: 7 s of the others, then the shot.
        let (step_s, seven_s) = (1.0 / 14.0, 98);
        let mut stood = [0.0; 2];
        for step in 0.. {
            for nth in (1..=guns).filter(|nth| (step + 13 * nth) % seven_s == 0) {
                let gun = shot(5.8e6, MuzzleShape::MuzzleBrake, nth);
                fire(&mut app, away(nth, gun));
            }
            for nth in guns + 1..=guns + belts {
                let belt = shot(7.0e3, MuzzleShape::FlashHider, nth);
                fire(&mut app, away(nth, belt));
            }
            if step == seven_s {
                fire(&mut app, shot(5.8e6, MuzzleShape::MuzzleBrake, 0));
            }
            app.update();
            if step >= seven_s {
                let live = &app.world().resource::<Blasts>().live;
                let stands = [Pour::Brake, Pour::Ring].map(|pour| {
                    (live.iter().filter(|blast| blast.at.length() < 5.0)).any(
                        |blast| matches!(&blast.kind, Kind::Cloud(cloud) if cloud.pour == pour),
                    )
                });
                if stands == [false; 2] {
                    break;
                }
                for (stood, _) in stood.iter_mut().zip(stands).filter(|(_, stands)| *stands) {
                    *stood = (step - seven_s) as f32 * step_s;
                }
            }
            app.world_mut()
                .resource_mut::<Time<Virtual>>()
                .advance_by(std::time::Duration::from_secs_f32(step_s));
        }
        stood
    }

    /// Fire far off never clears the smoke and dust before the player's own sight: however many fire, both
    /// stand as long as they do alone. Mutants: the oldest cloud makes room, or the one nearest its end; one
    /// far off counts as much as one before the eye; one counts by what it fills in its first instant, which
    /// for dust is nothing.
    #[test]
    fn a_battle_all_round_leaves_a_guns_own_smoke() {
        let alone = stand_amid(0, 0);
        assert!(alone.iter().all(|s| *s > 1.0), "{alone:?} s");
        let amid = [(8, 8), (8, 16), (30, 30)].map(|(guns, belts)| stand_amid(guns, belts));
        assert_eq!(amid, [alone; 3], "s, beside 8, 16 and 30 machine guns");
    }

    /// A brake's jets leave to the sides of the gun, which leans with its tank. Mutant: they stay level.
    #[test]
    fn a_brakes_jets_lean_with_the_tank() {
        let mut app = field(0.0, [0.5; 3]);
        let leans = Quat::from_rotation_z(0.3);
        let tank = app
            .world_mut()
            .spawn(GlobalTransform::from(Transform::from_rotation(leans)))
            .id();
        let mut shot = shot(5.8e6, MuzzleShape::MuzzleBrake, 0);
        shot.shooter = (shot.shooter).map(|source| ShotSource { tank, ..source });
        fire(&mut app, shot);
        let all = clouds(&app, &[Pour::Brake]);
        let axes = all[0].0.axes;
        let aside = leans * Vec3::X;
        assert!(axes.x_axis.dot(aside).abs() > 0.9999, "{axes}");
        assert!(axes.y_axis.dot(leans * Vec3::Y) > 0.9999, "{axes}");
        let live = &app.world().resource::<Blasts>().live;
        let glows = (live.iter()).find(|blast| matches!(blast.kind, Kind::Flash(_)));
        let glows = &glows.unwrap().bits;
        let across = (glows[2].start - glows[1].start).normalize();
        assert!(across.dot(aside) > 0.9999, "{across}");
    }

    /// The dust under a muzzle is the ground's: paving gives none, a field its own colour, half as much
    /// where it gives half; and a muzzle too high over it for its size stirs none. Mutants: a dust of its
    /// own colour; one that leaves out the share or the height.
    #[test]
    fn dust_under_a_muzzle_is_the_grounds() {
        let ring = |erodibility: f32, colour: [f32; 3], energy_j: f32| {
            let mut app = field(erodibility, colour);
            fire(&mut app, shot(energy_j, MuzzleShape::MuzzleBrake, 0));
            let rings = clouds(&app, &[Pour::Ring]);
            assert!(rings.len() < 2);
            (rings.first()).map(|(ring, _)| (ring.soil, ring.thick))
        };
        let (gun, machine_gun) = (6.0e6, 7.5e3);
        assert_eq!(ring(0.0, [0.5; 3], gun), None);
        assert_eq!(ring(1.0, [0.5; 3], machine_gun), None);
        let clay = [0.6, 0.4, 0.2];
        let (colour, all) = ring(1.0, clay, gun).expect("a field gives dust");
        let own = Color::srgb_from_array(clay).to_linear().to_vec3() * look().burst.lumps_shade;
        assert!(colour.abs_diff_eq(own, 1e-5), "{colour} of {own}");
        let (_, half) = ring(0.5, clay, gun).expect("half as readily");
        assert!((half / all - 0.5).abs() < 1e-4, "{half} of {all}");
        assert!(0.0 < all && all < 1.0, "from 2 m up: {all}");
    }

    /// Wet ground gives less dust, and darker, as the ground under the gun is drawn: half-soaked it gives half
    /// of it, as bright as the albedo that damp leaves, and soaked none. Pale dust over dark wet soil would
    /// read as another ground's. Mutants: a dust that knows nothing of the weather; one whose share or colour
    /// alone does. FIXTURE DATA: a soil that keeps 0.4 of its albedo when soaked, so 0.7 of it half-soaked.
    #[test]
    fn wet_ground_gives_less_dust_and_darker() {
        let ring = |wetness: f32| {
            let mut app = field(1.0, [0.5; 3]);
            let mut table = app.world_mut().resource_mut::<GroundTypes>();
            for ground in table.types.values_mut() {
                ground.dust.damp_albedo.value = 0.4;
            }
            app.insert_resource(PrintDepths::unpainted().damp(wetness));
            fire(&mut app, shot(6.0e6, MuzzleShape::MuzzleBrake, 0));
            (clouds(&app, &[Pour::Ring]).first()).map(|(ring, _)| (ring.soil, ring.thick))
        };
        let (dry, all) = ring(0.0).expect("dry ground gives dust");
        let (damp, half) = ring(0.5).expect("half-soaked ground gives dust");
        assert!((half / all - 0.5).abs() < 1e-4, "{half} of {all}");
        assert!(
            (damp / dry - 0.7).abs().max_element() < 1e-4,
            "{damp} of {dry}"
        );
        assert_eq!(ring(1.0), None);
    }

    /// A shot that comes too late to be shown is not shown in part. The report, which reads the same bound,
    /// relies on it. Mutant: smoke with neither flash nor sound.
    #[test]
    fn a_stale_shot_draws_nothing() {
        for (ago_s, drawn) in [(STALE_FIRE_S, true), (STALE_FIRE_S.next_up(), false)] {
            let mut app = field(1.0, [0.5; 3]);
            let late = FireShell {
                ago_s,
                ..shot(6.0e6, MuzzleShape::Plain, 0)
            };
            fire(&mut app, late);
            assert_eq!(app.world().resource::<Blasts>().count() > 0, drawn);
            let world = app.world_mut();
            let lights = world.query::<&PointLight>().iter(world).count();
            assert_eq!(lights > 0, drawn);
        }
    }

    /// A shot's gas is as fast at every size while it drives itself, then goes as heat lifts it, and the
    /// film and the time its cloud stands are read by the same clock. Mutant: an inverse of another law, by
    /// which a small gun's smoke would vanish in the middle of its film.
    #[test]
    fn a_shots_clock_runs_back_as_it_ran_on() {
        let driven = look().gas.drives_itself_s;
        for size in [0.1, 1.0, 2.0] {
            assert!((Clock::Gas.at_size_1(size, 0.5 * driven * size) - 0.5 * driven).abs() < 1e-5);
            for time in [0.05, driven, 0.5, 6.0] {
                let there = Clock::Gas.at_size_1(size, Clock::Gas.at_size(size, time));
                assert!((there - time).abs() < 1e-4, "{size}: {time} is {there}");
            }
        }
    }
}
