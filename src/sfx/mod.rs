//! View-layer audio: the trigger's click, the guns, the engines, the tracks and the loader.
//!
//! Invariant (ADR-0014): these systems subscribe to the input and simulation seams and write no
//! simulation state; which take plays is view-local randomness. Mounted by the windowed client
//! compositions only: the dedicated server is built without the sound engine.
//!
//! The sound library's types stay in this folder. The rest of the game asks for a [`Click`], and
//! the player's camera wears the [`listener`]. [`hearing`] is what the two ears have of a sound,
//! by the [`head`] between them, and [`places`] where on a tank each is made. [`gun`] is the law of a shot's sound, [`burst`] that
//! of a machine gun's round, [`hill`] what the ground between leaves of either, [`engine`] the law
//! of an engine's, [`tracks`] that of a running gear's, [`turret`] that of the player's turret,
//! [`loader`] that of the loader's work, [`breaking`] that of walls and trees as they break and
//! [`shell_burst`] that of an explosive shell's burst, [`graph`] the way a sound takes, [`ear`]
//! what a loud one does to the player's own ears, [`clips`] the recordings and [`output`] what
//! pulls it all. The design is `.agents/docs/design/sound.md`.
//!
//! No tank fact lives here: a tank's own are on its sheet and its rounds', and the levels and tastes
//! are the mix's (`assets/sfx.ron`) and the loader's (`assets/sfx/loader.ron`).

use bevy::prelude::*;
use bevy_seedling::prelude::{PlaybackSettings, SamplePlayer, SpatialListener3D, Volume};

use crate::command::{Bindings, TankDeviceSet};
use crate::state::{GameplaySet, PlayerInputSet};
use crate::vfx::ViewRng;

mod breaking;
mod burst;
mod clips;
mod ear;
mod engine;
mod graph;
mod gun;
mod head;
mod hearing;
mod hill;
mod loader;
mod mix;
pub(crate) mod output;
mod places;
mod rounding;
mod shell_burst;
#[cfg(test)]
mod studio;
mod synth;
mod tracks;
mod turret;

use clips::Clips;
use graph::Hand;
use mix::mix;

/// The ears: every placed sound is heard from where the wearer stands and faces, and in the sight from
/// the gunner's head ([`hearing::Ears`]).
pub(crate) fn listener() -> impl Bundle {
    SpatialListener3D
}

/// The switch under the player's own finger, at `pitch` times its recorded one.
#[derive(Event)]
pub(crate) struct Click {
    pub(crate) pitch: f32,
}

impl Click {
    /// A press as the switch sounds.
    pub(crate) const PRESS: Self = Self { pitch: 1.0 };
}

pub fn plugin(app: &mut App) {
    app.add_plugins((sounds, output::plugin));
}

/// Everything up to the output, which [`studio::Studio`] takes the place of.
fn sounds(app: &mut App) {
    app.add_plugins((
        graph::plugin,
        hearing::plugin,
        ear::plugin,
        gun::plugin,
        engine::plugin,
        tracks::plugin,
        turret::plugin,
        loader::plugin,
        breaking::plugin,
        shell_burst::plugin,
        clicks,
    ))
    .init_resource::<ViewRng>()
    .init_resource::<crate::assets::PresentationLoads>()
    .add_systems(PreStartup, clips::load);
}

/// Every click, and [`play_fire_click`] gated exactly as `command::gather_commands` is: a click
/// with the cursor released is menu input, and one while the death flow owns the device is its key,
/// not a trigger pull.
fn clicks(app: &mut App) {
    app.add_observer(on_click).add_systems(
        Update,
        play_fire_click
            .in_set(PlayerInputSet)
            .in_set(TankDeviceSet)
            .in_set(GameplaySet),
    );
}

/// [`clicks`] with a stand-in clip and no engine to play it.
#[cfg(test)]
pub(crate) fn mount_clicks(app: &mut App) {
    app.insert_resource(Clips::of(|_| Handle::default()))
        .init_resource::<ViewRng>()
        .add_plugins(clicks);
}

/// The clicks in the world of [`mount_clicks`], where nothing ends one.
#[cfg(test)]
pub(crate) fn count_clicks(world: &mut World) -> usize {
    world.query_filtered::<(), With<Hand>>().iter(world).count()
}

/// The trigger's own click, straight off the device edge. `TankCommand::fire_primary` is a latched
/// edge a fixed tick consumes, so reading it here would click again on every frame the latch
/// survives — this reads the binding exactly as `command::gather_commands` does. It plays on every
/// physical press: the click is the switch, and the reload gate belongs to the gun.
/// The game's damage model reuses this switch click for the repair button.
fn play_fire_click(
    bindings: Res<Bindings>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut commands: Commands,
) {
    if bindings.fire_primary.just_pressed(&keys, &mouse)
        || bindings.repair.just_pressed(&keys, &mouse)
    {
        commands.trigger(Click::PRESS);
    }
}

fn on_click(
    click: On<Click>,
    mut clips: ResMut<Clips>,
    mut rng: ResMut<ViewRng>,
    time: Res<Time>,
    mut commands: Commands,
) {
    commands.spawn((
        Hand,
        SamplePlayer::new(clips.click.next(&mut rng))
            .with_volume(Volume::Decibels(mix().click_level_db.0.0)),
        PlaybackSettings::default().with_speed(click.pitch.into()),
        graph::starting_at(time.elapsed_secs()),
    ));
}

#[cfg(test)]
mod tests {
    use super::studio::{Studio, peaks};
    use super::*;

    /// The switch under the player's own finger sounds the same wherever the camera is. A mutant
    /// that plays it at a place in the world fails.
    #[test]
    fn a_click_is_heard_alike_in_both_ears() {
        let mut studio = Studio::sounding(100);
        let world = studio.app.world_mut();
        let mut camera = world.query_filtered::<&mut Transform, With<SpatialListener3D>>();
        camera.single_mut(world).unwrap().translation = Vec3::X * 100.0;
        world.trigger(Click::PRESS);
        let [left, right] = peaks(&studio.roll(0.5));
        assert!(left > 0.0);
        assert_eq!(left, right);
    }
}
