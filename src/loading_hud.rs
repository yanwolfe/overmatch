//! How the player sees the guns being loaded, as `.agents/docs/design/loading.md` has it: the
//! reticle ([`reticle`]) with the load's arc and its seconds, and the card at the bottom ([`card`])
//! with the shells of every kind, the pile of ready ones and the machine guns' belts.
//!
//! View only: it reads the controlled tank's gate at the client's weapon clock and writes UI nodes.

mod arc;
mod card;
mod look;
mod pictures;
mod reticle;

use bevy::prelude::*;

use crate::battle_mode::Lineup;
use crate::flow::{Flow, InMatchSystems};
use crate::kind::Kind;
use crate::own_guns::{Belt, Guns, MainGun};
use crate::ui_font::UiFonts;

pub(crate) use card::top_px;
pub(crate) use pictures::icon;

/// Mount the display. The mounting root owes it a [`crate::WeaponClock`], which every load is read at.
pub(crate) fn plugin(app: &mut App) {
    crate::flow::require(app, "loading_hud");
    look::get();
    app.add_plugins(reticle::plugin)
        .add_systems(Startup, check_icons)
        .add_systems(OnEnter(Flow::InMatch), card::spawn)
        .add_systems(
            Update,
            (card::paint, card::fit, card::draw)
                .chain()
                // The view the player has just switched to.
                .after(crate::command::TankDeviceSet)
                .in_set(InMatchSystems),
        );
}

/// The rounds, by key, that a card may have to show, each with a tank that carries it.
fn shells(lineup: &Lineup) -> impl Iterator<Item = (&Kind, &str)> {
    lineup.kinds().flat_map(|kind| {
        (kind.sheet().weapons.values())
            .flat_map(|weapon| weapon.stowage())
            .map(move |entry| (kind, entry.round.as_str()))
    })
}

/// Refuse to start with a tank whose shells the card cannot show.
fn check_icons(lineup: Res<Lineup>) {
    for (kind, round) in shells(&lineup) {
        pictures::check(round).unwrap_or_else(|error| panic!("{}: {error}", kind.file()));
    }
}

/// Where text stands about its place: its middle is at the place's height.
#[derive(Clone, Copy)]
enum Beside {
    Left,
    Middle,
    Right,
}

/// A line of the display's text, `px` high, at `place` from its parent's corner.
fn word(fonts: &UiFonts, px: f32, place: Vec2, beside: Beside) -> impl Bundle {
    let look = look::get();
    let share = match beside {
        Beside::Left => -100.0,
        Beside::Middle => -50.0,
        Beside::Right => 0.0,
    };
    (
        Text::default(),
        TextFont {
            font: fonts.hud.clone().into(),
            font_size: FontSize::Px(px),
            ..default()
        },
        TextLayout::no_wrap(),
        TextShadow {
            offset: Vec2::splat(look.word_shade_px.0.0),
            color: Color::BLACK.with_alpha(look.word_shade.0.0),
        },
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(place.x),
            top: Val::Px(place.y),
            ..default()
        },
        UiTransform::from_translation(Val2::percent(share, -50.0)),
    )
}

fn ink(tone: f32) -> Color {
    crate::sight::look::get().signs.ink().with_alpha(tone)
}

fn amber(tone: f32) -> Color {
    crate::sight::look::get().signs.amber().with_alpha(tone)
}

/// The display without a tank, for the tests that lay the HUD out: the card of the widest shipped
/// tank's, and the reticle with the widest words it shows.
#[cfg(test)]
pub(crate) mod fixture {
    use super::*;
    use crate::settings::ReticleSizePercent;
    use crate::sight::SightMode;

    pub(crate) fn mount(app: &mut App) {
        app.init_asset::<arc::ArcMaterial>()
            .add_systems(Startup, (card::spawn_fixture, reticle::spawn));
    }

    /// Lay it out as it stands in `mode`, in a view of `view` UI pixels.
    pub(crate) fn stand(world: &mut World, mode: SightMode, size: ReticleSizePercent, view: Vec2) {
        card::stand_fixture(world, mode);
        reticle::stand_fixture(world, mode, size, view);
    }

    /// Its boxes: the card's, the arcs' and the words'.
    pub(crate) fn boxes(world: &mut World) -> Vec<Entity> {
        let card = world
            .query_filtered::<Entity, With<card::Card>>()
            .single(world)
            .expect("one card is mounted");
        let mut boxes = vec![card];
        boxes.extend(reticle::boxes(world));
        boxes
    }
}
