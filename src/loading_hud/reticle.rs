//! The reticle: the load's arc on the left of the aim with the seconds left beside it, and on the
//! right the range set. Outside it stands round the middle of the view, which the player turns; in
//! the sight, round the glass, which rides the gun.

use std::f32::consts::PI;

use bevy::prelude::*;
use bevy::ui::{ComputedUiRenderTargetInfo, UiSystems};

use super::arc::{self, ArcMaterial, Stretch};
use super::look::{self, ArcLook};
use super::{Beside, Guns, MainGun, amber, ink, word};
use crate::camera::GunnerCameraPlaced;
use crate::firecontrol::Ranging;
use crate::flow::{Flow, FlowScoped, InMatchSystems};
use crate::overlay::Overlay;
use crate::settings::Settings;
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
            // As the glass it stands round: after this frame's camera, before this frame's layout.
            draw.in_set(GameplaySet)
                .after(TransformSystems::Propagate)
                .after(GunnerCameraPlaced)
                .after(UiSystems::Propagate)
                .before(UiSystems::Layout)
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

fn spawn(mut commands: Commands, fonts: Res<UiFonts>, mut materials: ResMut<Assets<ArcMaterial>>) {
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
    let seconds = line(look.seconds_px.0, Beside::Left);
    let range = line(look.range_px.0, Beside::Right);
    let message = line(look.message_px.0, Beside::Middle);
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

/// Where the reticle stands this frame.
struct Stand {
    /// From the middle of the view, in UI pixels.
    centre: Vec2,
    radius: f32,
    look: &'static ArcLook,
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
    mut arcs: Query<(&mut Node, &MaterialNode<ArcMaterial>), Without<Text>>,
    mut materials: ResMut<Assets<ArcMaterial>>,
    mut words: Query<(&mut Text, &mut TextFont, &mut TextColor, &mut Node)>,
) {
    let look = look::get();
    let (mut reticle, mut transform, mut visibility, target) = reticle
        .single_mut()
        .expect("entering a match spawns exactly one reticle");
    let armed = guns.armed();
    let gun = armed.as_ref().and_then(|armed| armed.main_gun());
    let scale = target.scale_factor();
    let stand = match *mode {
        SightMode::ThirdPerson => Some(Stand {
            centre: Vec2::ZERO,
            radius: look.outside.radius.0 * settings.reticle_size.factor(),
            look: &look.outside,
        }),
        // No glass while its camera has no view.
        SightMode::Gunner => on_screen.rim().map(|(centre, radius)| Stand {
            centre: (centre - target.physical_size().as_vec2() / 2.0) / scale,
            radius: look.glass.radius.0 * radius / scale,
            look: &look.glass,
        }),
    };
    let (Some(armed), Some(gun), Some(stand)) = (armed, gun, stand) else {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    };
    visibility.set_if_neq(Visibility::Visible);
    transform.set_if_neq(UiTransform::from_translation(Val2::px(
        stand.centre.x,
        stand.centre.y,
    )));

    let last = Last::seen(reticle.last.take(), armed.tank, &gun, time.delta_secs());
    let outside = *mode == SightMode::ThirdPerson;
    let (mut radius, mut flare) = (stand.radius, 0.0);
    if outside {
        radius += look.kick_px.0 * (-last.since_shot / look.kick_secs.0).exp();
        flare = (1.0 - last.since_ready / look.pop_secs.0).max(0.0);
    }
    reticle.last = Some(last);

    let mut stretches = load_arc(&gun, stand.look, flare);
    if outside {
        stretches.push(far_side(stand.look));
    }
    let (mut node, material) = arcs
        .get_mut(reticle.arcs)
        .expect("the arcs are spawned with the reticle");
    let (place, params) = arc::cut(radius, &stretches, scale);
    let laid = Node {
        left: Val::Px(place.min.x),
        top: Val::Px(place.min.y),
        width: Val::Px(place.width()),
        height: Val::Px(place.height()),
        ..node.clone()
    };
    node.set_if_neq(laid);
    let mut material = materials
        .get_mut(&material.0)
        .expect("the arcs' material is made with them");
    if material.params != params {
        material.params = params;
    }

    let mut write = |word: Entity, text: &str, px: f32, colour: Color, at: Vec2| {
        let (mut shown, mut font, mut tint, mut node) = words
            .get_mut(word)
            .expect("the words are spawned with the reticle");
        set_text(shown.reborrow(), text);
        if font.font_size != FontSize::Px(px) {
            font.font_size = FontSize::Px(px);
        }
        tint.set_if_neq(TextColor(colour));
        let (left, top) = (Val::Px(at.x), Val::Px(at.y));
        if (node.left, node.top) != (left, top) {
            (node.left, node.top) = (left, top);
        }
    };
    let aside = radius + stand.look.words_gap_px.0;
    let (text, px, colour) = seconds(&gun);
    write(reticle.seconds, &text, px, colour, Vec2::new(-aside, 0.0));
    // The glass shows its own range.
    let range = if outside {
        format!("{} m", ranging.range as i32)
    } else {
        String::new()
    };
    let colour = ink(look.range.0);
    write(
        reticle.range,
        &range,
        look.range_px.0,
        colour,
        Vec2::new(aside, 0.0),
    );
    let message = match gun.view.gun {
        GunView::Empty => "No shells left",
        GunView::Loaded { .. } | GunView::Loading { .. } => "",
    };
    let under = Vec2::new(0.0, radius * look.message_below.0);
    write(
        reticle.message,
        message,
        look.message_px.0,
        amber(1.0),
        under,
    );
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

/// The plain arc on the right.
fn far_side(place: &ArcLook) -> Stretch {
    let half = place.span_deg.0.to_radians() / 2.0;
    Stretch {
        from: -half,
        to: half,
        width: place.track_px.0,
        colour: ink(look::get().far_side.0),
    }
}

/// The load along the left of the circle, from below to above: whole while the gun is loaded, wider
/// by `flare` when it has just become so; amber for the part spent fetching from further back. As
/// faint as with nothing to load where the gun cannot fire.
fn load_arc(gun: &MainGun, place: &ArcLook, flare: f32) -> Vec<Stretch> {
    let look = look::get();
    let span = place.span_deg.0.to_radians();
    let stretch = |from: f32, to: f32, width: f32, colour: Color| Stretch {
        from: PI + span * (from - 0.5),
        to: PI + span * (to - 0.5),
        width,
        colour,
    };
    let track = |tone: f32| stretch(0.0, 1.0, place.track_px.0, ink(tone));
    match gun.view.gun {
        GunView::Empty => vec![track(look.faint.0)],
        GunView::Loaded { .. } if !gun.can_fire => vec![track(look.faint.0)],
        GunView::Loaded { .. } => {
            let width = place.track_px.0 + look.pop_px.0 * flare;
            vec![stretch(0.0, 1.0, width, ink(look.ready.0.lerp(1.0, flare)))]
        }
        GunView::Loading {
            progress, fetching, ..
        } => {
            let mut stretches = vec![track(look.track.0)];
            let mut done = |from: f32, to: f32, colour: Color| {
                if to > from {
                    stretches.push(stretch(from, to, place.filled_px.0, colour));
                }
            };
            done(0.0, progress.min(fetching), amber(1.0));
            done(fetching, progress, ink(1.0));
            stretches
        }
    }
}

/// The seconds until the gun is ready, or what the next load will take while it is: amber while a
/// shell from further back is what takes long.
fn seconds(gun: &MainGun) -> (String, f32, Color) {
    let look = look::get();
    let (secs, slow, px, tone) = match gun.view.gun {
        GunView::Loaded { next } if gun.can_fire => {
            let slow = gun.supply.lying()[0] == 0;
            (next, slow, look.next_px.0, look.next.0)
        }
        GunView::Loading {
            progress,
            fetching,
            secs,
        } => (secs, progress < fetching, look.seconds_px.0, 1.0),
        GunView::Loaded { .. } | GunView::Empty => (None, false, look.seconds_px.0, 1.0),
    };
    let text = secs.map(|secs| format!("{secs:.1}")).unwrap_or_default();
    (text, px, if slow { amber(tone) } else { ink(tone) })
}

#[cfg(test)]
pub(super) fn reach(size: crate::settings::ReticleSizePercent) -> Rect {
    let look = look::get();
    let radius = look.outside.radius.0 * size.factor();
    let right = far_side(&look.outside);
    let left = Stretch {
        from: right.from + PI,
        to: right.to + PI,
        width: look.outside.filled_px.0,
        ..right
    };
    let (arcs, _) = arc::cut(radius, &[left, right], 1.0);
    let foot = radius * look.message_below.0 + look.message_px.0 / 2.0;
    arcs.union_point(Vec2::new(0.0, foot))
}
