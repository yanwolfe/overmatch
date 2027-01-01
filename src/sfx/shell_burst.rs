//! What the burst of an explosive shell sounds like, in the game's own world (game state only). It
//! is heard where and as it is drawn ([`ShellBurst`]), once its sound has come the way, and what it
//! tore off as that is drawn landing ([`Scattered`]). One law makes every shell's of the pieces of
//! a gun's shot, by the cube root of its blast; what it bursts on says how loud each is. The
//! numbers are the mix's, the design is `.agents/docs/design/sound.md`, "Shell bursts".

use avian3d::prelude::{Collider, CollisionLayers, RigidBodyColliders};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use firewheel::dsp::volume::db_to_amp;
use serde::Deserialize;

use super::breaking::law::{Power, Stuff};
use super::breaking::{Heard, Place, Sound, TICK_S};
use super::clips::Which;
use super::ear::{Struck, blast_db};
use super::graph::Layer;
use super::gun::{Hands, Player, Way};
use super::mix::{Piece, mix};
use crate::Layer as Collides;
use crate::ballistics::ShellBurst;
use crate::checked::{Amount, Finite, Positive, Share};
use crate::flow::{Flow, FlowScoped};
use crate::kind::Kind;
use crate::provenance::Sourced;
use crate::substances::{SubstanceRegistry, SurfaceFeedback};
use crate::tank::Tank;
use crate::terrain_grid::HeightGrid;
use crate::vfx::{Lump, Scattered};

/// Resolution: a burst this near the ground is on it, m: a shell's path ends on the very facet.
const AT_GROUND_M: f32 = 0.1;
/// Resolution: how far before its face a burst is asked whether it is in a hull, m: more than the
/// plates of a hull are thick, and less than a crew's room is deep.
const BEFORE_FACE_M: f32 = 0.3;

pub(super) fn plugin(app: &mut App) {
    app.add_observer(on_burst)
        .add_observer(on_scattered)
        .add_systems(Update, fall);
}

/// The one law of every shell's burst.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ShellBurstMix {
    /// The blast of a burst as large as the shot of a gun of size 1.
    blast_j: Sourced<Positive>,
    on_earth: Sourced<Face>,
    on_hard: Sourced<Face>,
    on_steel: Sourced<Face>,
    in_hull: Sourced<Face>,
    clods: Sourced<Singles>,
    earth_kg_m3: Sourced<Positive>,
    chips: Sourced<Singles>,
}

/// What a burst is heard as by where it is.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Face {
    /// The size of a burst that plays its recordings as recorded.
    recorded: Positive,
    /// How much louder each is than that piece of a gun's shot of the same size, dB, and the
    /// highest note let through, Hz.
    pieces: Vec<(Part, Finite, Positive)>,
    rings: Vec<Ring>,
}

/// A recording, by the piece of a gun's shot it is played as.
#[derive(Deserialize, Clone, Copy)]
enum Part {
    Edge,
    Body,
    Low,
    Land,
    /// The low notes of a hull.
    Hull,
}

impl Part {
    /// `beside` the player it is in the steel they sit in.
    fn plays(self, beside: bool) -> (Layer, Which, Piece) {
        let gun = &mix().gun;
        let [edge, shot, land] = if beside {
            [Layer::OwnEdge, Layer::OwnShot, Layer::OwnLand]
        } else {
            [Layer::Edge, Layer::Shot, Layer::Land]
        };
        match self {
            Self::Edge => (edge, |clips| &mut clips.shell_edge, gun.edge.0),
            Self::Body => (shot, |clips| &mut clips.shell_body, gun.shot.0),
            Self::Low => (shot, |clips| &mut clips.shell_low, gun.shot.0),
            Self::Land => (land, |clips| &mut clips.land, gun.land.0),
            Self::Hull => (shot, |clips| &mut clips.hull, gun.hull.0),
        }
    }
}

/// Steel that the blast strikes.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Ring {
    of: Steel,
    /// Of the blast's energy.
    takes: Share,
    /// How much louder it is than the player's own hull struck with as much, dB.
    db: Finite,
    /// The soonest and the latest.
    after_s: (Amount, Amount),
}

#[derive(Deserialize, Clone, Copy)]
enum Steel {
    Thud,
    Clank,
}

/// Of what is torn off, how many of the hardest to land are heard one by one, how far apart, s, and
/// how much louder than any other piece that lands as hard, dB.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Singles {
    many: u8,
    apart_s: Positive,
    db: Finite,
}

/// The tanks' hulls, as they are drawn. One whose rig still loads has none.
#[derive(SystemParam)]
struct Hulls<'w, 's> {
    tanks: Query<'w, 's, (Entity, &'static Kind, &'static RigidBodyColliders), With<Tank>>,
    steel: Query<
        'w,
        's,
        (
            &'static Collider,
            &'static CollisionLayers,
            &'static GlobalTransform,
        ),
    >,
}

impl Hulls<'_, '_> {
    /// The tank that `at` is inside of.
    fn about(&self, at: Vec3) -> Option<(Entity, &Kind)> {
        let holds = |part: Entity| {
            (self.steel.get(part)).is_ok_and(|(collider, layers, place)| {
                let (_, turn, origin) = place.to_scale_rotation_translation();
                layers.memberships.has_all(Collides::Vehicle)
                    && collider.contains_point(origin, turn, at)
            })
        };
        (self.tanks.iter())
            .find(|(_, _, colliders)| colliders.iter().any(holds))
            .map(|(tank, kind, _)| (tank, kind))
    }
}

/// What `burst` is heard as; `shut` in by a hull that the player is not in.
fn heard_as(burst: &ShellBurst, shut: bool, ground: &HeightGrid) -> &'static Face {
    let (law, at) = (&mix().shell_burst, burst.position);
    let Sourced(face) = match burst.face {
        _ if shut => &law.in_hull,
        Some(face) if face.feedback.sparks => &law.on_steel,
        None if (at.y - ground.height_at(at.x, at.z)).abs() < AT_GROUND_M => &law.on_earth,
        _ => &law.on_hard,
    };
    face
}

fn on_burst(
    burst: On<ShellBurst>,
    player: Player,
    hulls: Hulls,
    ground: Res<HeightGrid>,
    mut hands: Hands,
) {
    let (law, at, ears) = (&mix().shell_burst, burst.position, player.ears());
    let before = burst.face.map_or(Vec3::ZERO, |face| face.normal) * BEFORE_FACE_M;
    let hull = hulls.about(at + before);
    let beside = hull.is_some_and(|(tank, _)| player.sits_in(tank));
    let face = heard_as(&burst, hull.is_some() && !beside, &ground);
    let size = (burst.blast_j / law.blast_j.0.0).cbrt();
    let way = Way::of(&ground, at, ears);
    for &(part, db, highest_hz) in &face.pieces {
        let (layer, takes, piece) = part.plays(beside);
        let mut voice = hands.voice(layer, takes, piece, size);
        voice.level *= db_to_amp(db.0);
        voice.speed *= piece.speed(face.recorded.0, 0.0).recip();
        voice.after_s = way.takes_s();
        hands.play(voice, way.place(layer, highest_hz.0));
    }
    let place = Place::new(at, ears, *player.view);
    for ring in &face.rings {
        let breaking = &mix().breaking;
        let mut sound = match ring.of {
            Steel::Thud => Sound::of(&breaking.thud.0, |clips| &mut clips.hull_thud),
            Steel::Clank => Sound::of(&breaking.clank.0, |clips| &mut clips.hull_clank),
        };
        let (soonest, latest) = ring.after_s;
        sound.db = ring.db.0;
        sound.after_s = hands.rng.range(soonest.0, latest.0);
        sound.play(ring.takes.0 * burst.blast_j, &place, &mut hands);
    }
    // Steel about both is no steel between them.
    let steel_db = if beside {
        0.0
    } else {
        player.hull_db() + hull.map_or(0.0, |(_, kind)| kind.sheet().hull_keeps_out_db.0)
    };
    let energy_j = mix().gun.blast_j.0.0 * size.powi(3);
    let db = blast_db(energy_j, way.distance_m, steel_db);
    hands.strike(Struck { db }, way.takes_s());
}

/// What a face with this `feedback` is made of, as it sounds, and how heavy that is, kg/m³.
fn matter(feedback: SurfaceFeedback) -> Option<(Stuff, f32)> {
    let substances = SubstanceRegistry::shipped_static();
    (mix().breaking.stuff.0.iter()).find_map(|(name, stuff)| {
        let row = substances.get(name).ok()?;
        let hard = row.hard().filter(|hard| hard.feedback == feedback)?;
        Some((stuff.0, hard.density()? as f32))
    })
}

fn on_scattered(
    torn: On<Scattered>,
    time: Res<Time<Virtual>>,
    player: Player,
    mut hands: Hands,
    mut commands: Commands,
) {
    let (law, breaking) = (&mix().shell_burst, &mix().breaking);
    let (singles, kg_m3, stuff) = match torn.off {
        None => (&law.clods.0, law.earth_kg_m3.0.0, None),
        Some(feedback) => {
            let Some((stuff, kg_m3)) = matter(feedback) else {
                return; // Nothing that breaks is made of it: how it sounds is not known.
            };
            (&law.chips.0, kg_m3, Some(stuff))
        }
    };
    let lands_j = |lump: &Lump| 0.5 * kg_m3 * lump.m3 * lump.mps.powi(2);
    let mut lumps: Vec<(&Lump, f32)> = (torn.lumps.iter())
        .map(|lump| (lump, lands_j(lump)))
        .collect();
    lumps.sort_unstable_by(|(_, one), (_, other)| other.total_cmp(one));
    let mut alone: Vec<f32> = Vec::new();
    lumps.retain(|&(lump, joules)| {
        let mut sound = match stuff {
            None => Sound::of(&breaking.earth.0, |clips| &mut clips.shell_clod),
            Some(stuff) => Sound::struck(&breaking.strikes.0, stuff, joules),
        };
        let apart = |then: &f32| (lump.after_s - then).abs() > singles.apart_s.0;
        if alone.len() == usize::from(singles.many)
            || !sound.is_heard(joules)
            || !alone.iter().all(apart)
        {
            return true;
        }
        alone.push(lump.after_s);
        (sound.db, sound.after_s) = (singles.db.0, lump.after_s);
        let place = Place::new(lump.at, player.ears(), *player.view);
        sound.play(joules, &place, &mut hands);
        false
    });
    // The rest of the earth is one sound. Of chips there are too few for that.
    if stuff.is_none() {
        lumps.sort_unstable_by(|(one, _), (other, _)| other.after_s.total_cmp(&one.after_s));
        let falls = (lumps.iter())
            .map(|&(lump, joules)| (time.elapsed_secs() + lump.after_s, lump.at, joules))
            .collect();
        commands.spawn((FlowScoped(Flow::InMatch), Falling(falls)));
    }
}

/// The earth of one burst that has yet to come down: when, s, where, and with how much, J. The next
/// is the last.
#[derive(Component)]
struct Falling(Vec<(f32, Vec3, f32)>);

fn fall(
    time: Res<Time<Virtual>>,
    mut bursts: Query<(Entity, &mut Falling)>,
    mut heard: ResMut<Heard>,
    mut commands: Commands,
) {
    for (burst, mut earth) in &mut bursts {
        while let Some((_, at, joules)) = earth.0.pop_if(|(then, ..)| *then <= time.elapsed_secs())
        {
            heard.goes_on(burst, Power::Earth, joules / TICK_S, at);
        }
        if earth.0.is_empty() {
            commands.entity(burst).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{HashMap, HashSet};

    use avian3d::prelude::{ColliderOf, LayerMask, RigidBody};
    use bevy_seedling::prelude::{AudioSample, PlaybackSettings, SamplePlayer};

    use super::super::clips::Clips;
    use super::super::ear::Ear;
    use super::super::gun::tests::{CANNON, shot, tank};
    use super::super::hill::tests::ground;
    use super::super::studio::{Studio, peak, peaks};
    use super::*;
    use crate::ballistics::BurstFace;
    use crate::sight::SightMode;

    /// Fixture: near the blast of a middling shell.
    const BLAST_J: f32 = 1.0e6;

    fn burst(position: Vec3, blast_j: f32, face: Option<BurstFace>) -> ShellBurst {
        ShellBurst {
            position,
            blast_j,
            face,
        }
    }

    /// A plate.
    fn steel(normal: Vec3) -> Option<BurstFace> {
        let feedback = SurfaceFeedback::fixture();
        assert!(feedback.sparks);
        Some(BurstFace { normal, feedback })
    }

    /// One recording that sounds.
    struct Played {
        layer: Layer,
        file: String,
        level_db: f32,
        speed: f64,
        at: Vec3,
    }

    /// What sounds `seconds` after `act`, each recording a tone of a second.
    fn played(mut studio: Studio, seconds: f32, act: impl FnOnce(&mut World)) -> Vec<Played> {
        let mut files: HashMap<AssetId<AudioSample>, String> = HashMap::new();
        let clips = Clips::of(|name| {
            let clip = studio.tone(1.0);
            let file = name.trim_end_matches(char::is_numeric).to_owned();
            files.insert(clip.id(), file);
            clip
        });
        studio.app.insert_resource(clips);
        act(studio.app.world_mut());
        studio.roll(seconds);
        let world = studio.app.world_mut();
        (world.query::<(&Layer, &SamplePlayer, &PlaybackSettings, Option<&Transform>)>())
            .iter(world)
            .map(|(&layer, player, settings, at)| Played {
                layer,
                file: files[&player.sample.id()].clone(),
                level_db: player.volume.decibels(),
                speed: settings.speed,
                at: at.map_or(Vec3::NAN, |at| at.translation),
            })
            .collect()
    }

    /// A tank whose hull is a box about `at`.
    fn hull(studio: &mut Studio, own: bool, at: Vec3) {
        let (tank, _) = tank(studio, own, CANNON);
        let world = studio.app.world_mut();
        world.entity_mut(tank).insert((Tank, RigidBody::Static));
        world.spawn((
            Collider::cuboid(3.0, 2.0, 6.0),
            CollisionLayers::new([Collides::Vehicle], LayerMask::ALL),
            GlobalTransform::from_translation(at),
            ColliderOf { body: tank },
        ));
    }

    /// A SHELL IS HEARD TO BURST WHERE IT DID, AND IT STRIKES THE EAR, ONCE ITS SOUND HAS COME THE
    /// WAY: players tell how far off shells land by the time after the flash. Mutants: a burst
    /// heard, or an ear shut, with the flash; one heard from the world's origin.
    #[test]
    fn a_burst_is_heard_where_and_when_it_is() {
        let mut studio = Studio::sounding(100);
        // Fixture: half a second of sound away, and so large that it harms an ear there.
        let at = Vec3::X * 0.5 * mix().gun.sound_speed_mps.0.0;
        studio.app.world_mut().trigger(burst(at, 1.0e9, None));
        let lost = |studio: &Studio| -studio.app.world().resource::<Ear>().left().world_db;
        assert_eq!(peak(&studio.roll(0.45)), 0.0);
        assert_eq!(lost(&studio), 0.0);
        let [left, right] = peaks(&studio.roll(0.15));
        assert!(right > 1.1 * left && left > 0.0, "{left}, {right}");
        assert!(lost(&studio) > 0.0);
    }

    /// A LARGER SHELL IS LOUDER AND DEEPER BY THE CUBE ROOT OF ITS BLAST, and no shell has a number
    /// of its own. Mutants: a size that goes by the blast itself; a level or a speed that stays.
    #[test]
    fn a_larger_blast_is_louder_and_deeper() {
        let of = |blast_j| {
            let act = move |world: &mut World| {
                world.trigger(burst(Vec3::X * 5.0, blast_j, steel(Vec3::X)));
            };
            let played = played(Studio::new(0), 0.1, act);
            (played.into_iter())
                .map(|one| (one.file.clone(), one))
                .collect::<HashMap<_, _>>()
        };
        let (small, large) = (of(BLAST_J), of(8.0 * BLAST_J));
        for file in ["burst_edge", "burst_body", "burst_low"] {
            let (small, large) = (&small[file], &large[file]);
            assert!(large.level_db > small.level_db, "{file}");
            assert!(large.speed < small.speed, "{file}");
        }
        let shot = &mix().gun.shot.0;
        let twice_db = 20.0 * (shot.level(2.0) / shot.level(1.0)).log10();
        let louder_db = large["burst_body"].level_db - small["burst_body"].level_db;
        assert!((louder_db - twice_db).abs() < 0.01, "{louder_db} dB");
    }

    /// WHAT A SHELL BURSTS ON IS WHAT THE DRAWN BURST SHOWS: earth on the ground alone, plate where
    /// the face gives sparks. Mutants: a burst in the air, or on the foot of a wall, that throws
    /// earth; a plate that sounds as a wall does.
    #[test]
    fn what_it_bursts_on_says_how_it_sounds() {
        let (law, ground) = (&mix().shell_burst, ground(&[]));
        let low = Vec3::Y * ground.height_at(0.0, 0.0);
        let wall = Some(BurstFace {
            normal: Vec3::X,
            feedback: SurfaceFeedback {
                sparks: false,
                ..SurfaceFeedback::fixture()
            },
        });
        for (at, face, shut, ought) in [
            (low, None, false, &law.on_earth),
            (low + Vec3::Y, None, false, &law.on_hard),
            (low, wall, false, &law.on_hard),
            (low, steel(Vec3::X), false, &law.on_steel),
            (low, None, true, &law.in_hull),
            (low, steel(Vec3::X), true, &law.in_hull),
        ] {
            let heard = heard_as(&burst(at, BLAST_J, face), shut, &ground);
            assert!(std::ptr::eq(heard, &ought.0), "{at}, {face:?}, {shut}");
        }
    }

    /// A BURST INSIDE A HULL IS SHUT IN BY IT, for all but the one who sits there; one on its plate
    /// is not. It tells a player that their shell went through. Mutants: a plate struck from
    /// outside taken for a burst inside; an inner face taken for an outer; the crew that hear their
    /// own hull burst from afar.
    #[test]
    fn a_hull_shuts_in_what_bursts_inside_it() {
        let (out, inside) = (SightMode::ThirdPerson, SightMode::Gunner);
        let side = Vec3::X * 1.5;
        for (own, view, at, face, shut) in [
            (false, out, Vec3::ZERO, None, true),
            (false, out, side, steel(Vec3::NEG_X), true),
            (false, out, side, steel(Vec3::X), false),
            (false, out, Vec3::X * 5.0, None, false),
            (false, inside, Vec3::ZERO, None, true),
            (true, out, Vec3::ZERO, None, true),
            (true, inside, Vec3::ZERO, None, false),
        ] {
            let mut studio = Studio::new(0);
            studio.app.insert_resource(view);
            hull(&mut studio, own, Vec3::ZERO);
            let act = move |world: &mut World| world.trigger(burst(at, BLAST_J, face));
            let played = played(studio, 0.1, act);
            let heard: HashSet<Layer> = played.iter().map(|one| one.layer).collect();
            let edge = if own { Layer::OwnEdge } else { Layer::Edge };
            assert_eq!(
                heard.contains(&edge),
                !shut,
                "{own}, {view:?}, {at}: {heard:?}"
            );
            assert_eq!(played.iter().any(|one| one.file == "hull"), shut);
        }
    }

    /// EACH HULL BETWEEN A BURST AND THE PLAYER SPARES THEIR EARS, and their own does not when it
    /// bursts beside them. Mutants: a hull that nobody asks about, one counted twice, the crew
    /// spared by the steel around them both.
    #[test]
    fn a_hull_spares_the_ear_what_bursts_inside_it() {
        let lost = |shut: bool, own: bool, view| {
            let mut studio = Studio::new(0);
            studio.app.insert_resource(view);
            let at = Vec3::X * 5.0;
            if shut {
                hull(&mut studio, false, at);
            }
            if own {
                hull(&mut studio, true, Vec3::ZERO);
            }
            let at = if own && !shut { Vec3::ZERO } else { at };
            studio.app.world_mut().trigger(burst(at, 3.0e6, None));
            studio.roll(0.05);
            -studio.app.world().resource::<Ear>().left().world_db
        };
        let (out, inside) = (SightMode::ThirdPerson, SightMode::Gunner);
        let (open, one, two) = (
            lost(false, false, out),
            lost(true, false, out),
            lost(true, true, inside),
        );
        assert!(open > one && one > two, "{open}, {one}, {two}");
        assert!(lost(false, true, inside) >= open);
    }

    /// SIX SHELLS THAT BURST AT ONCE ARE ALL HEARD, AND A GUN OVER THEM WITH ITS ECHO: no recording
    /// takes another's voice, and the sum stays under full scale. Mutants: a burst of more
    /// recordings than the pools hold six of; one that plays past the limiter.
    #[test]
    fn six_bursts_leave_a_gun_its_voices() {
        let heard = |bursts: usize, gun: bool| {
            let mut studio = Studio::new(0);
            let cannon = tank(&mut studio, false, CANNON);
            let act = move |world: &mut World| {
                for n in 0..bursts {
                    let at = Vec3::new(5.0 + n as f32, -2.0, 0.0);
                    world.trigger(burst(at, BLAST_J, None));
                }
                if gun {
                    world.trigger(shot(cannon.0, &cannon.1, Vec3::NEG_Z * 10.0));
                }
            };
            let mut voices: HashMap<Layer, usize> = HashMap::new();
            for one in played(studio, 0.1, act) {
                *voices.entry(one.layer).or_default() += 1;
            }
            voices
        };
        let (burst_alone, gun_alone, all) = (heard(1, false), heard(0, true), heard(6, true));
        for (layer, voices) in all {
            let of = |alone: &HashMap<Layer, usize>| alone.get(&layer).copied().unwrap_or(0);
            assert_eq!(voices, 6 * of(&burst_alone) + of(&gun_alone), "{layer:?}");
        }
        let mut studio = Studio::sounding(100);
        for n in 0..6 {
            let at = Vec3::new(5.0 + n as f32, -2.0, 0.0);
            studio.app.world_mut().trigger(burst(at, BLAST_J, None));
        }
        let loudest = peak(&studio.roll(0.3));
        assert!(0.1 < loudest && loudest < 1.0, "{loudest}");
    }

    /// THE EARTH A SHELL THREW UP IS HEARD AS IT IS DRAWN LANDING: the hardest clods one by one and
    /// never two together, and the rest as one sound with all of its energy. Mutants: clods that
    /// fall with the burst; singles side by side; one counted twice; a fall that never ends.
    #[test]
    fn the_earth_is_heard_as_it_lands() {
        // Fixture: each lands harder than the one before, a metre farther and 0.02 s later.
        let lumps = || {
            (0..30).map(|n| Lump {
                after_s: 0.1 + 0.02 * n as f32,
                at: Vec3::X * (5 + n) as f32,
                mps: 5.0 + 0.2 * n as f32,
                m3: 1e-3,
            })
        };
        let law = &mix().shell_burst;
        let joules = |lump: &Lump| 0.5 * law.earth_kg_m3.0.0 * lump.m3 * lump.mps.powi(2);
        let scattered = |world: &mut World| {
            let (off, lumps) = (None, lumps().collect());
            world.trigger(Scattered { off, lumps });
        };
        let played = played(Studio::new(0), 0.9, scattered);
        let alone: Vec<Lump> = (lumps())
            .filter(|lump| played.iter().any(|one| one.at == lump.at))
            .collect();
        assert_eq!(alone.len(), played.len());
        assert!(played.iter().all(|one| one.file == "burst_clod"));
        assert_eq!(alone.last().unwrap().at, lumps().next_back().unwrap().at);
        assert!((2..=usize::from(law.clods.0.many)).contains(&alone.len()));
        for two in alone.windows(2) {
            assert!(two[1].after_s - two[0].after_s > law.clods.0.apart_s.0);
        }

        let mut studio = Studio::new(0);
        scattered(studio.app.world_mut());
        studio.app.world_mut().flush();
        let world = studio.app.world_mut();
        let falling = world
            .query_filtered::<Entity, With<Falling>>()
            .single(world);
        let of = falling.unwrap();
        let fell_j = |studio: &Studio| studio.app.world().resource::<Heard>().went_on_j(of);
        studio.roll(0.08);
        assert_eq!(fell_j(&studio), 0.0);
        studio.roll(0.7);
        let rest_j: f32 =
            lumps().map(|lump| joules(&lump)).sum::<f32>() - alone.iter().map(joules).sum::<f32>();
        assert!((fell_j(&studio) / rest_j - 1.0).abs() < 1e-3);
        assert!(studio.app.world().get_entity(of).is_err());

        // A clod that lands a tenth of a second of sound away half a second from now.
        let mut studio = Studio::hearing(|clips| &mut clips.shell_clod, 0.2);
        let clod = Lump {
            after_s: 0.5,
            at: Vec3::X * 0.1 * mix().gun.sound_speed_mps.0.0,
            mps: 10.0,
            m3: 1e-3,
        };
        let (off, lumps) = (None, vec![clod]);
        (studio.app.world_mut()).trigger(Scattered { off, lumps });
        assert_eq!(peak(&studio.roll(0.58)), 0.0);
        assert!(peak(&studio.roll(0.1)) > 0.0);
    }

    /// WHAT A SHELL CHIPS OFF IS HEARD AS THE MATTER IT IS OF, for every one the game ships.
    /// Mutant: a substance that gives chips and has no sound of its own.
    #[test]
    fn a_chip_sounds_as_what_it_is_off() {
        let substances = SubstanceRegistry::shipped_static();
        let mut chipped = 0;
        for name in substances.keys() {
            let substance = substances.get(name).unwrap();
            let feedback = substance.hard().map(|hard| hard.feedback);
            let Some(feedback) = feedback.filter(|face| face.thrown.chips().is_some()) else {
                continue; // It gives none.
            };
            chipped += 1;
            let (stuff, kg_m3) = matter(feedback).unwrap_or_else(|| panic!("{name}"));
            assert_eq!(stuff, mix().breaking.stuff.0[name].0, "{name}");
            // Fixture: two that land together, and hard enough to be heard.
            let lump = |at| Lump {
                after_s: 0.05,
                at,
                mps: 10.0,
                m3: 0.5 / kg_m3,
            };
            let lumps = vec![lump(Vec3::X * 5.0), lump(Vec3::X * 6.0)];
            let off = Some(feedback);
            let act = |world: &mut World| world.trigger(Scattered { off, lumps });
            assert_eq!(played(Studio::new(0), 0.15, act).len(), 1, "{name}");
        }
        assert!(chipped > 0);
    }
}
