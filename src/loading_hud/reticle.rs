//! The reticle: the load's arc on the left of the aim with the seconds left beside it, and on the
//! right the range set. Outside it stands round the middle of the view, which the player turns; in
//! the sight, round the glass, which rides the gun.

use std::f32::consts::PI;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::ui::{ComputedUiRenderTargetInfo, UiSystems};

use super::arc::{self, ArcMaterial, Stretch};
use super::look::{self, ArcLook};
use super::{Beside, Guns, MainGun, amber, ink, word};
use crate::camera::GunnerCameraPlaced;
use crate::firecontrol::Ranging;
use crate::flow::{Flow, FlowScoped, InMatchSystems};
use crate::overlay::Overlay;
use crate::settings::{ReticleSizePercent, Settings};
use crate::sight::SightMode;
use crate::sight::glass::OnScreen;
use crate::state::GameplaySet;
use crate::tank::loading::GunView;
use crate::ui_font::{UiFonts, set_text};
use crate::warm_up;

pub(super) fn plugin(app: &mut App) {
    app.add_plugins(UiMaterialPlugin::<ArcMaterial>::default())
        .add_observer(show_specimen)
        .add_systems(OnEnter(Flow::InMatch), spawn)
        .add_systems(
            PostUpdate,
            // As the glass it stands round: after this frame's camera, before this frame's text is
            // measured.
            draw.in_set(GameplaySet)
                .after(TransformSystems::Propagate)
                .after(GunnerCameraPlaced)
                .after(UiSystems::Propagate)
                .before(UiSystems::Content)
                .in_set(InMatchSystems),
        );
}

/// The point everything stands round: a node without a size, moved by its transform.
#[derive(Component)]
pub(super) struct Reticle {
    arcs: Entity,
    seconds: Entity,
    range: Entity,
    message: Entity,
    last: Option<Last>,
}

/// What the last frame showed, to see a shot and a finished load by.
struct Last {
    tank: Entity,
    shells: u16,
    loaded: bool,
    /// Seconds since each was seen; none was for a tank just taken over.
    since_shot: f32,
    since_ready: f32,
}

/// The material's specimen for the warm-up: one pixel, just off the screen.
fn show_specimen(
    _: On<Add<warm_up::Rig>>,
    mut commands: Commands,
    mut materials: ResMut<Assets<ArcMaterial>>,
) {
    commands.spawn((
        warm_up::FallsWithRig,
        MaterialNode(materials.add(ArcMaterial::undrawn())),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(-1.0),
            width: Val::Px(1.0),
            height: Val::Px(1.0),
            ..default()
        },
    ));
}

pub(super) fn spawn(
    mut commands: Commands,
    fonts: Res<UiFonts>,
    mut materials: ResMut<Assets<ArcMaterial>>,
) {
    let look = look::get();
    let arcs = commands
        .spawn((
            MaterialNode(materials.add(ArcMaterial::undrawn())),
            Node {
                position_type: PositionType::Absolute,
                ..default()
            },
        ))
        .id();
    let mut line = |px, beside| commands.spawn(word(&fonts, px, Vec2::ZERO, beside)).id();
    let seconds = line(look.seconds_px.0.0, Beside::Left);
    let range = line(look.range_px.0.0, Beside::Right);
    let message = line(look.message_px.0.0, Beside::Middle);
    commands
        .spawn((
            FlowScoped(Flow::InMatch),
            Reticle {
                arcs,
                seconds,
                range,
                message,
                last: None,
            },
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(50.0),
                top: Val::Percent(50.0),
                ..default()
            },
            GlobalZIndex(Overlay::RETICLE_Z),
            Visibility::Hidden,
        ))
        .add_children(&[arcs, seconds, range, message]);
}

/// Where the reticle stands.
struct Stand {
    /// From the middle of the view, in UI pixels.
    centre: Vec2,
    radius: f32,
    look: &'static ArcLook,
}

impl Stand {
    fn outside(size: ReticleSizePercent) -> Self {
        let look = &look::get().outside;
        Self {
            centre: Vec2::ZERO,
            radius: look.radius.0.0 * crate::sight::look::get().signs.circle(size),
            look,
        }
    }

    /// Round the glass, in UI pixels.
    fn round(centre: Vec2, radius: f32) -> Self {
        let look = &look::get().glass;
        Self {
            centre,
            radius: look.radius.0.0 * radius,
            look,
        }
    }
}

/// What the reticle shows in one frame.
struct Frame {
    stretches: Vec<Stretch>,
    seconds: Word,
    range: Word,
    message: Word,
}

struct Word {
    text: String,
    px: f32,
    colour: Color,
}

/// The nodes under the reticle's own.
#[derive(SystemParam)]
struct Canvas<'w, 's> {
    arcs: Query<'w, 's, (&'static mut Node, &'static MaterialNode<ArcMaterial>), Without<Text>>,
    materials: ResMut<'w, Assets<ArcMaterial>>,
    words: Query<
        'w,
        's,
        (
            &'static mut Text,
            &'static mut TextFont,
            &'static mut TextColor,
            &'static mut Node,
        ),
    >,
}

impl Canvas<'_, '_> {
    /// `scale` is physical pixels to a UI pixel.
    fn write(&mut self, reticle: &Reticle, stand: &Stand, frame: &Frame, scale: f32) {
        let (mut node, material) = (self.arcs)
            .get_mut(reticle.arcs)
            .expect("the arcs are spawned with the reticle");
        let (place, params) = arc::cut(stand.radius, &frame.stretches, scale);
        let laid = Node {
            left: Val::Px(place.min.x),
            top: Val::Px(place.min.y),
            width: Val::Px(place.width()),
            height: Val::Px(place.height()),
            ..node.clone()
        };
        node.set_if_neq(laid);
        let mut material = (self.materials)
            .get_mut(&material.0)
            .expect("the arcs' material is made with them");
        if material.params != params {
            material.params = params;
        }

        let aside = stand.radius + stand.look.words_gap_px.0.0;
        let (right, down) = stand.look.message_at.0;
        let message_at = stand.radius * Vec2::new(right.0, down.0);
        for (word, shown, at) in [
            (reticle.seconds, &frame.seconds, Vec2::new(-aside, 0.0)),
            (reticle.range, &frame.range, Vec2::new(aside, 0.0)),
            (reticle.message, &frame.message, message_at),
        ] {
            let (text, mut font, mut tint, mut node) = (self.words)
                .get_mut(word)
                .expect("the words are spawned with the reticle");
            set_text(text, &shown.text);
            if font.font_size != FontSize::Px(shown.px) {
                font.font_size = FontSize::Px(shown.px);
            }
            tint.set_if_neq(TextColor(shown.colour));
            let (left, top) = (Val::Px(at.x), Val::Px(at.y));
            if (node.left, node.top) != (left, top) {
                (node.left, node.top) = (left, top);
            }
        }
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "a system spanning the guns, the view, the range set, the player's setting and its own nodes"
)]
fn draw(
    guns: Guns,
    mode: Res<SightMode>,
    on_screen: OnScreen,
    ranging: Res<Ranging>,
    settings: Res<Settings>,
    time: Res<Time>,
    mut reticle: Query<(
        &mut Reticle,
        &mut UiTransform,
        &mut Visibility,
        &ComputedUiRenderTargetInfo,
    )>,
    mut canvas: Canvas,
) {
    let look = look::get();
    let (mut reticle, mut transform, mut visibility, target) = reticle
        .single_mut()
        .expect("entering a match spawns exactly one reticle");
    let scale = target.scale_factor();
    let stand = match *mode {
        SightMode::ThirdPerson => Some(Stand::outside(settings.reticle_size)),
        // No glass while its camera has no view.
        SightMode::Gunner => on_screen.rim().map(|(centre, radius)| {
            let middle = target.physical_size().as_vec2() / 2.0;
            Stand::round((centre - middle) / scale, radius / scale)
        }),
    };
    let armed = guns.tank().zip(guns.armed());
    let gun = (armed.as_ref()).and_then(|((tank, _), armed)| Some((*tank, armed.main_gun()?)));
    let (Some((tank, gun)), Some(mut stand)) = (gun, stand) else {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    };
    visibility.set_if_neq(Visibility::Visible);
    transform.set_if_neq(UiTransform::from_translation(Val2::px(
        stand.centre.x,
        stand.centre.y,
    )));

    let last = Last::seen(reticle.last.take(), tank, &gun, time.delta_secs());
    let outside = *mode == SightMode::ThirdPerson;
    let mut flare = 0.0;
    if outside {
        stand.radius += look.kick_px.0.0 * (-last.since_shot / look.kick_secs.0.0).exp();
        flare = (1.0 - last.since_ready / look.pop_secs.0.0).max(0.0);
    }
    reticle.last = Some(last);
    let frame = Frame {
        stretches: stretches(&gun, stand.look, flare, outside),
        seconds: seconds(&gun, stand.look),
        // The glass shows its own range.
        range: range(outside.then_some(ranging.range)),
        message: message(&gun),
    };
    canvas.write(&reticle, &stand, &frame, scale);
}

impl Last {
    fn seen(last: Option<Self>, tank: Entity, gun: &MainGun, passed: f32) -> Self {
        let shells = gun.supply.left().iter().sum();
        let loaded = matches!(gun.view.gun, GunView::Loaded { .. });
        let (since_shot, since_ready) = match last {
            Some(last) if last.tank == tank => (
                if shells < last.shells {
                    0.0
                } else {
                    last.since_shot + passed
                },
                if loaded && !last.loaded {
                    0.0
                } else {
                    last.since_ready + passed
                },
            ),
            _ => (f32::INFINITY, f32::INFINITY),
        };
        Self {
            tank,
            shells,
            loaded,
            since_shot,
            since_ready,
        }
    }
}

/// A part of the arc on the left, from 0 below to 1 above.
fn on_the_left(place: &ArcLook, from: f32, to: f32, width: f32, colour: Color) -> Stretch {
    let span = place.span_deg.0.0.to_radians();
    Stretch {
        from: PI + span * (from - 0.5),
        to: PI + span * (to - 0.5),
        width,
        colour,
    }
}

/// The plain arc on the right.
fn far_side(place: &ArcLook) -> Stretch {
    let left = on_the_left(
        place,
        0.0,
        1.0,
        place.track_px.0.0,
        ink(look::get().far_side.0.0),
    );
    Stretch {
        from: left.from - PI,
        to: left.to - PI,
        ..left
    }
}

fn stretches(gun: &MainGun, place: &ArcLook, flare: f32, outside: bool) -> Vec<Stretch> {
    let mut stretches = load_arc(gun, place, flare);
    stretches.extend(outside.then(|| far_side(place)));
    stretches
}

/// The load along the left of the circle, from below to above: whole while the gun is loaded, wider
/// by `flare` when it has just become so; amber for the part spent fetching from further back. As
/// faint as with nothing to load where the gun cannot fire.
fn load_arc(gun: &MainGun, place: &ArcLook, flare: f32) -> Vec<Stretch> {
    let look = look::get();
    let track = |tone: f32| on_the_left(place, 0.0, 1.0, place.track_px.0.0, ink(tone));
    match gun.view.gun {
        GunView::Empty => vec![track(look.faint.0.0)],
        GunView::Loaded { .. } if !gun.can_fire => vec![track(look.faint.0.0)],
        GunView::Loaded { .. } => vec![Stretch {
            width: place.track_px.0.0 + look.pop_px.0.0 * flare,
            ..track(look.ready.0.0.lerp(1.0, flare))
        }],
        GunView::Loading {
            whole,
            along,
            fetching,
            ..
        } => {
            let (along, fetching) = (along / whole, fetching / whole);
            let mut stretches = vec![track(look.track.0.0)];
            let mut done = |from: f32, to: f32, colour: Color| {
                if to > from {
                    stretches.push(on_the_left(place, from, to, place.filled_px.0.0, colour));
                }
            };
            done(0.0, along.min(fetching), amber(1.0));
            done(fetching, along, ink(1.0));
            stretches
        }
    }
}

/// The seconds until the gun is ready, or what the next load will take while it is: amber while a
/// shell from further back is what takes long.
fn seconds(gun: &MainGun, place: &ArcLook) -> Word {
    let look = look::get();
    let (secs, slow, px, tone) = match gun.view.gun {
        GunView::Loaded {
            next: Some(next), ..
        } if gun.can_fire => (
            Some(next.secs),
            next.fetched,
            place.next_px.0.0,
            look.next.0.0,
        ),
        GunView::Loading {
            along,
            fetching,
            secs,
            ..
        } => (secs, along < fetching, look.seconds_px.0.0, 1.0),
        GunView::Loaded { .. } | GunView::Empty => (None, false, look.seconds_px.0.0, 1.0),
    };
    Word {
        text: secs.map_or(String::new(), |secs| format!("{secs:.1}")),
        px,
        colour: if slow { amber(tone) } else { ink(tone) },
    }
}

fn range(metres: Option<f32>) -> Word {
    let look = look::get();
    Word {
        text: metres.map_or(String::new(), |metres| format!("{} m", metres as i32)),
        px: look.range_px.0.0,
        colour: ink(look.range.0.0),
    }
}

fn message(gun: &MainGun) -> Word {
    let text = match gun.view.gun {
        GunView::Empty => NO_SHELLS,
        GunView::Loaded { .. } | GunView::Loading { .. } => "",
    };
    Word {
        text: text.to_owned(),
        px: look::get().message_px.0.0,
        colour: amber(1.0),
    }
}

const NO_SHELLS: &str = "No shells left";

/// Lay the reticle out as it stands in `mode`, with the widest words it shows, in a view of `view`
/// UI pixels.
#[cfg(test)]
pub(super) fn stand_fixture(
    world: &mut World,
    mode: SightMode,
    size: ReticleSizePercent,
    view: Vec2,
) {
    use bevy::ecs::system::RunSystemOnce;
    let outside = mode == SightMode::ThirdPerson;
    let stand = if outside {
        Stand::outside(size)
    } else {
        Stand::round(Vec2::ZERO, crate::sight::glass::radius(view))
    };
    let word = |text: &str, px: f32| Word {
        text: text.to_owned(),
        px,
        colour: Color::WHITE,
    };
    let look = look::get();
    let filled = on_the_left(stand.look, 0.0, 1.0, stand.look.filled_px.0.0, Color::WHITE);
    let mut stretches = vec![filled];
    stretches.extend(outside.then(|| far_side(stand.look)));
    let frame = Frame {
        stretches,
        // Fixture: wider than any load or range of a shipped tank.
        seconds: word("88.8", look.seconds_px.0.0),
        range: range(outside.then_some(8888.0)),
        message: word(NO_SHELLS, look.message_px.0.0),
    };
    world
        .run_system_once(move |reticle: Single<&Reticle>, mut canvas: Canvas| {
            canvas.write(&reticle, &stand, &frame, 1.0);
        })
        .expect("the fixture spawned one reticle");
}

#[cfg(test)]
pub(super) fn boxes(world: &mut World) -> [Entity; 4] {
    let reticle = world.query::<&Reticle>().single(world);
    let reticle = reticle.expect("the fixture spawned one reticle");
    [
        reticle.arcs,
        reticle.seconds,
        reticle.range,
        reticle.message,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::own_guns::GunFixture;

    /// The player times a shot by the arc and the seconds: whatever state the gun is in, they say
    /// how far the load is, how long it still takes, and nothing at all where no shot is coming.
    #[test]
    fn the_arc_and_the_seconds_tell_the_state_of_the_gun() {
        let place = &look::get().outside;
        let span = place.span_deg.0.0.to_radians();
        // How much of the arc each stretch over the track covers.
        let done = |gun: &MainGun| -> Vec<f32> {
            let arc = load_arc(gun, place, 0.0);
            assert!((arc[0].to - arc[0].from - span).abs() < 1e-5, "the track");
            arc[1..].iter().map(|s| (s.to - s.from) / span).collect()
        };
        let secs = |gun: &MainGun| seconds(gun, place).text;
        let shows = |gun: &MainGun| (done(gun).len(), !secs(gun).is_empty());

        let mut gun = GunFixture::new();
        assert_eq!(shows(&gun.seen(1.0, true)), (0, true), "what a load takes");
        assert_eq!(shows(&gun.seen(1.0, false)), (0, false), "it cannot fire");
        assert_eq!(shows(&gun.seen(0.0, true)), (0, false), "nobody to load");

        gun.fire();
        let load = gun.racks().groups()[0].load;
        gun.work(load.raw() / 2, 1.0);
        let half = done(&gun.seen(1.0, true));
        assert_eq!(half.len(), 1, "a ready shell is not fetched");
        assert!((half[0] - 0.5).abs() < 0.02, "{half:?}");
        let left = load.secs() / 2.0;
        assert_eq!(secs(&gun.seen(1.0, true)), format!("{left:.1}"));
        gun.work(1, 0.0);
        let waits = gun.seen(0.0, true);
        assert_eq!(shows(&waits), (1, false), "it stays and nobody goes on");
        assert!((done(&waits)[0] - half[0]).abs() < 0.02);

        while gun.seen(1.0, true).view.gun != GunView::Empty {
            gun.work(1, 1.0);
            if gun.gate.weapons[0].chambered(gun.now).is_some() {
                gun.fire();
            }
        }
        let empty = gun.seen(1.0, true);
        assert_eq!(shows(&empty), (0, false));
        assert!(!message(&empty).text.is_empty());
    }
}
