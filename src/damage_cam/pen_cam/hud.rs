//! The corner's frame on the screen: the stage camera's picture, over its upper edge a line in the verdict's colour and under that
//! the verdict's sign, no word. It sits top-right on [`Overlay::PEN_CAM_CORNER_Z`]; its sizes are `hit.frame` in
//! `assets/ui/tank_viewer.ron`.
//!
//! The stage camera renders into an image the corner shows, so the corner can fade and scale as a whole; a
//! replacement crossfades from the last frame of the old image while the camera draws the new record into the
//! other one. The signs are rasterized shapes. The default UI camera sizes the corner.

use bevy::asset::RenderAssetUsages;
use bevy::camera::RenderTarget;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use bevy::ui::DefaultUiCamera;

use super::CornerRig;
use super::stage::StageCamera;
use super::telling::Place;
use super::timeline;
use crate::damage_cam::ShotVerdict;
use crate::overlay::Overlay;
use crate::tank_viewer::hit_look;

/// Resolution: a sign's side, more than it has pixels on any screen.
const GLYPH_TEXELS: u32 = 64;

#[derive(Component)]
pub(super) struct CornerRoot;

/// One of the two images the stage camera renders into.
#[derive(Component)]
pub(super) struct CornerImage(usize);

#[derive(Component)]
pub(super) struct Accent;

#[derive(Component)]
pub(super) struct Glyph;

/// The two render images, which one the camera draws into, and their physical size.
#[derive(Resource)]
pub(super) struct CornerImages {
    images: [Handle<Image>; 2],
    live: usize,
    size: UVec2,
    scale: f32,
    turn: Option<usize>,
}

/// One rasterized glyph per verdict.
#[derive(Resource)]
pub(super) struct Glyphs {
    images: Vec<(ShotVerdict, Handle<Image>)>,
}

/// An image of `size` (physical px) for the stage camera to render into.
pub(super) fn corner_image(images: &mut Assets<Image>, size: UVec2) -> Handle<Image> {
    images.add(Image::new_target_texture(
        size.x,
        size.y,
        TextureFormat::Rgba8UnormSrgb,
        None,
    ))
}

/// The corner's nodes, hidden, and its images and glyphs.
pub fn spawn_corner(commands: &mut Commands, images: &mut Assets<Image>) {
    let glyphs = Glyphs {
        images: [
            ShotVerdict::Penetration,
            ShotVerdict::NonPen,
            ShotVerdict::Ricochet,
            ShotVerdict::Damaged,
        ]
        .into_iter()
        .map(|verdict| (verdict, images.add(sign(verdict, None))))
        .collect(),
    };
    let blank = corner_image(images, UVec2::new(16, 10));
    let look = &hit_look().frame;
    let (least, sign_in) = (look.width_px.0.low, look.sign_in_px.0.0);
    commands
        .spawn((
            CornerRoot,
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(look.in_px.0.0),
                right: Val::Px(look.in_px.0.0),
                width: Val::Px(least),
                height: Val::Px(least / look.aspect.0.0),
                overflow: Overflow::clip(),
                ..default()
            },
            GlobalZIndex(Overlay::PEN_CAM_CORNER_Z),
            UiTransform::from_scale(Vec2::splat(look.opens_from.0.0)),
            Visibility::Hidden,
            CornerRig,
        ))
        .with_children(|corner| {
            for index in 0..2 {
                corner.spawn((
                    CornerImage(index),
                    ImageNode::new(blank.clone()),
                    Node {
                        position_type: PositionType::Absolute,
                        width: Val::Percent(100.0),
                        height: Val::Percent(100.0),
                        ..default()
                    },
                ));
            }
            corner.spawn((
                Accent,
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(0.0),
                    left: Val::Px(0.0),
                    width: Val::Percent(0.0),
                    height: Val::Px(look.edge_px.0.0),
                    ..default()
                },
                BackgroundColor(Color::WHITE),
            ));
            corner.spawn((
                Glyph,
                ImageNode::new(glyphs.images[0].1.clone()),
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(sign_in.y),
                    left: Val::Px(sign_in.x),
                    width: Val::Px(look.sign_px.0.0),
                    height: Val::Px(look.sign_px.0.0),
                    ..default()
                },
            ));
        });
    commands.insert_resource(CornerImages {
        images: [blank.clone(), blank],
        live: 0,
        size: UVec2::ZERO,
        scale: 1.0,
        turn: None,
    });
    commands.insert_resource(glyphs);
}

/// Size the corner from the default UI camera's logical target width, (re)make its render images
/// at that size in physical pixels, and point the stage camera at the live one; a replacement swaps
/// them.
#[expect(
    clippy::too_many_arguments,
    reason = "a system spanning the UI camera, the stage camera's target, the corner's nodes and the image store"
)]
pub fn layout(
    corner: Res<super::Corner>,
    mut targets: ParamSet<(DefaultUiCamera, Query<&mut RenderTarget, With<StageCamera>>)>,
    cameras: Query<&Camera>,
    mut root: Query<&mut Node, With<CornerRoot>>,
    mut nodes: Query<(&CornerImage, &mut ImageNode)>,
    mut target: ResMut<CornerImages>,
    mut images: ResMut<Assets<Image>>,
    ablate: Option<Res<crate::render_cost::Ablate>>,
) {
    let Some(main) = targets.p0().get().and_then(|ui| cameras.get(ui).ok()) else {
        return; // No camera draws the UI yet.
    };
    let (Some(window), Some(scale)) = (main.logical_target_size(), main.target_scaling_factor())
    else {
        return; // The UI camera's target has no size yet.
    };
    let look = &hit_look().frame;
    let width = (window.x * look.width.0.0).clamp(look.width_px.0.low, look.width_px.0.high);
    let height = width / look.aspect.0.0;
    let mut node = root
        .single_mut()
        .expect("the game's damage-model corner images are spawned with exactly one HUD root");
    if node.width != Val::Px(width) || node.height != Val::Px(height) {
        node.width = Val::Px(width);
        node.height = Val::Px(height);
    }
    // `SPIKE_ABLATE=inset_half`: a pixel-cost instrument, never a setting.
    let half = ablate.is_some_and(|ablate| ablate.inset_half);
    let size = (Vec2::new(width, height) * scale * if half { 0.5 } else { 1.0 })
        .round()
        .as_uvec2()
        .max(UVec2::ONE);
    let mut retarget = false;
    if size != target.size || scale != target.scale {
        target.images = [0, 1].map(|_| corner_image(&mut images, size));
        target.size = size;
        target.scale = scale;
        retarget = true;
        if half {
            info!("render_cost: inset_half: pen cam inset target {size}");
        }
    }
    let turn = corner.showing.map(|showing| showing.turn);
    if turn != target.turn {
        if turn.is_some() && target.turn.is_some() && corner.fading.is_some() {
            target.live = 1 - target.live;
            retarget = true;
        }
        target.turn = turn;
    }
    if retarget {
        {
            *targets.p1().single_mut().expect(
                "the game's damage-model corner images are spawned with exactly one stage camera",
            ) = RenderTarget::Image(bevy::camera::ImageRenderTarget {
                handle: target.images[target.live].clone(),
                scale_factor: scale,
            });
        }
        for (index, mut node) in &mut nodes {
            node.image = target.images[index.0].clone();
        }
    }
}

/// The corner's presence, and the verdict's edge and sign, which come with the contact.
#[expect(
    clippy::too_many_arguments,
    reason = "one query per disjoint corner element, kept disjoint by their `Without` filters"
)]
pub fn animate(
    corner: Res<super::Corner>,
    target: Res<CornerImages>,
    exhibits: Res<super::Exhibits>,
    glyphs: Res<Glyphs>,
    mut root: Query<(&mut Visibility, &mut UiTransform), With<CornerRoot>>,
    mut images: Query<(&CornerImage, &mut ImageNode), Without<Glyph>>,
    mut accent: Query<(&mut Node, &mut BackgroundColor), With<Accent>>,
    mut glyph: Query<&mut ImageNode, With<Glyph>>,
) {
    let (mut visibility, mut transform) = root
        .single_mut()
        .expect("the game's damage-model corner images are spawned with exactly one HUD root");
    // The kill cam draws on the world, not in the corner.
    let Some(showing) = corner
        .showing
        .filter(|showing| showing.surface == super::Surface::Corner)
    else {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    };
    let super::Exhibit { plan, pace, .. } = &exhibits.0[showing.record];
    visibility.set_if_neq(Visibility::Inherited);
    let scale = Vec2::splat(showing.scale);
    if transform.scale != scale {
        transform.scale = scale;
    }
    for (image, mut node) in &mut images {
        let alpha = if image.0 == target.live {
            showing.opacity
        } else {
            corner.fading.unwrap_or(0.0) * showing.opacity
        };
        node.color = Color::WHITE.with_alpha(alpha);
    }
    let color = timeline::verdict_color(plan.verdict);
    let over = timeline::clock().verdict_s.0.0;
    let drawn = timeline::ease_enter(timeline::progress(showing.c, pace.contact, over));
    {
        let (mut node, mut background) = accent
            .single_mut()
            .expect("the game's damage-model mounted corner has exactly one accent");
        node.width = Val::Percent(100.0 * drawn);
        background.0 = color.with_alpha(showing.opacity);
    }
    {
        let mut node = glyph
            .single_mut()
            .expect("the game's damage-model mounted corner has exactly one glyph");
        let (_, handle) = glyphs
            .images
            .iter()
            .find(|(of, _)| *of == plan.verdict)
            .expect("`spawn_corner` rasterizes a glyph of every verdict");
        if node.image != *handle {
            node.image = handle.clone();
        }
        node.color = color.with_alpha(showing.opacity * drawn);
    }
}

/// A verdict's sign, white on clear, for tinting: drawn strokes, not font characters.
///
/// Through: an arrow crossing a bar and continuing. Stopped: an arrow ending in a bar. Ricochet: an
/// arrow bending off a bar. Damaged: an arrow ending in a filled box. Of the first two a star is where the round `burst`,
/// behind the bar or before it, and ends the arrow unless something of the round went on through.
pub(super) fn sign(verdict: ShotVerdict, burst: Option<Place>) -> Image {
    type Seg = ((f32, f32), (f32, f32));
    let head = |tip: (f32, f32), back: (f32, f32)| -> [Seg; 2] {
        let d = Vec2::new(tip.0 - back.0, tip.1 - back.1).normalize() * 0.2;
        let side = Vec2::new(-d.y, d.x);
        let a = Vec2::from(tip) - d + side * 0.8;
        let b = Vec2::from(tip) - d - side * 0.8;
        [(tip, (a.x, a.y)), (tip, (b.x, b.y))]
    };
    let star = |at: Vec2| {
        [0.0, 45.0, 90.0, 135.0_f32].map(|turn| {
            let long = if turn % 90.0 == 0.0 { 0.23 } else { 0.16 };
            let ray = long * Vec2::from_angle(turn.to_radians());
            ((at - ray).into(), (at + ray).into())
        })
    };
    let mut strokes: Vec<Seg> = Vec::new();
    let mut boxes: Vec<(Vec2, Vec2)> = Vec::new();
    match verdict {
        ShotVerdict::Penetration if burst == Some(Place::Inside) => {
            strokes.push(((0.3, 0.12), (0.3, 0.88)));
            strokes.push(((0.0, 0.5), (0.5, 0.5)));
            strokes.extend(star(vec2(0.75, 0.5)));
        }
        ShotVerdict::Penetration if burst == Some(Place::Outside) => {
            strokes.push(((0.58, 0.12), (0.58, 0.88)));
            strokes.push(((0.25, 0.5), (0.94, 0.5)));
            strokes.extend(head((0.94, 0.5), (0.25, 0.5)));
            strokes.extend(star(vec2(0.25, 0.5)));
        }
        ShotVerdict::NonPen if burst.is_some() => {
            strokes.push(((0.9, 0.12), (0.9, 0.88)));
            strokes.push(((0.0, 0.5), (0.34, 0.5)));
            strokes.extend(star(vec2(0.57, 0.5)));
        }
        ShotVerdict::Penetration => {
            strokes.push(((0.5, 0.12), (0.5, 0.88)));
            strokes.push(((0.06, 0.5), (0.94, 0.5)));
            strokes.extend(head((0.94, 0.5), (0.06, 0.5)));
        }
        ShotVerdict::NonPen => {
            strokes.push(((0.8, 0.12), (0.8, 0.88)));
            strokes.push(((0.06, 0.5), (0.74, 0.5)));
            strokes.extend(head((0.74, 0.5), (0.06, 0.5)));
        }
        ShotVerdict::Ricochet => {
            strokes.push(((0.06, 0.86), (0.94, 0.86)));
            strokes.push(((0.1, 0.14), (0.5, 0.78)));
            strokes.push(((0.5, 0.78), (0.9, 0.14)));
            strokes.extend(head((0.9, 0.14), (0.5, 0.78)));
        }
        ShotVerdict::Damaged => {
            strokes.push(((0.06, 0.5), (0.5, 0.5)));
            strokes.extend(head((0.5, 0.5), (0.06, 0.5)));
            boxes.push((Vec2::new(0.6, 0.3), Vec2::new(0.94, 0.7)));
        }
    }
    let half_width = 0.055;
    let texel = 1.0 / GLYPH_TEXELS as f32;
    let mut data = Vec::with_capacity((GLYPH_TEXELS * GLYPH_TEXELS * 4) as usize);
    for y in 0..GLYPH_TEXELS {
        for x in 0..GLYPH_TEXELS {
            let p = Vec2::new((x as f32 + 0.5) * texel, (y as f32 + 0.5) * texel);
            let mut distance = f32::INFINITY;
            for (a, b) in &strokes {
                let (a, b) = (Vec2::from(*a), Vec2::from(*b));
                let ab = b - a;
                let f = ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
                distance = distance.min(p.distance(a + ab * f) - half_width);
            }
            for (lo, hi) in &boxes {
                let outside = (*lo - p).max(p - *hi).max(Vec2::ZERO).length();
                let inside = (*lo - p).max(p - *hi).max_element().min(0.0);
                distance = distance.min(outside + inside);
            }
            let coverage = (0.5 - distance / texel).clamp(0.0, 1.0);
            data.extend([255, 255, 255, (coverage * 255.0).round() as u8]);
        }
    }
    Image::new(
        Extent3d {
            width: GLYPH_TEXELS,
            height: GLYPH_TEXELS,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}
