import constants::MATERIAL_BIND_GROUP;

// A plane that takes a part of a tank away and shows the faces it cuts (`src/tank_cut.rs`). A material that
// can be cut binds it at 120 and asks here under `TANK_CUT`, which only a copy that is cut defines.

import bevy_pbr::render::{mesh_view_bindings::view, pbr_types::PbrInput};

struct TankCut {
    // xyz: the way out, a unit in the world. w: how far along it the plane lies (m). What is farther is away.
    plane: vec4<f32>,
    // rgb: a cut face, linear. w: how wide a line on it is, as a share of the way from one to the next.
    face: vec4<f32>,
    // xyz: across the lines drawn on it, as long as there are lines to a metre. w: how much darker they are.
    lines: vec4<f32>,
}

@group(MATERIAL_BIND_GROUP) @binding(120) var<uniform> tank_cut: TankCut;

fn is_cut_away(position: vec3<f32>) -> bool {
    return dot(tank_cut.plane.xyz, position) > tank_cut.plane.w;
}

// Where the look at `position` comes in through the plane. w: 1, or 0 for one that does not.
fn way_in(position: vec3<f32>) -> vec4<f32> {
    let eye = view.world_position;
    let height = dot(tank_cut.plane.xyz, eye) - tank_cut.plane.w;
    let depth = tank_cut.plane.w - dot(tank_cut.plane.xyz, position);
    let share = height / max(height + depth, 1e-6);
    return vec4(mix(eye, position, share), select(0.0, 1.0, height > 0.0 && depth > 0.0));
}

// The face cut into a closed body on the way to a fragment.
struct CutFace {
    at: vec3<f32>,
    // How dark the lines make it there: 0 between them.
    line: f32,
    // Whether the look comes in through it.
    seen: bool,
}

// Asked for every fragment, ahead of any branch: it takes derivatives.
fn cut_face(position: vec3<f32>) -> CutFace {
    let way = way_in(position);
    let across = dot(way.xyz, tank_cut.lines.xyz);
    // A pixel's share of the way from one line to the next: a line's edge is that soft.
    let pixel = fwidth(across);
    let half_wide = tank_cut.face.w / 2.0;
    let line = 1.0 - smoothstep(half_wide - pixel, half_wide + pixel, abs(fract(across) - 0.5));
    // Resolution: they fade from ten pixels a line and are gone at 5/3, before a pixel holds a whole one and
    // they crawl.
    return CutFace(way.xyz, line * saturate(1.2 - 2.0 * pixel), way.w > 0.0);
}

// Whether the plane takes the fragment at `position` away, or it is a back face no cut shows.
fn is_unseen(position: vec3<f32>, is_front: bool, face: CutFace) -> bool {
    return is_cut_away(position) || (!is_front && !face.seen);
}

// The inside of a closed body, seen through the cut, becomes the face cut there: lit where it lies.
fn to_cut_face(input: ptr<function, PbrInput>, face: CutFace) {
    (*input).world_position = vec4(face.at, 1.0);
    (*input).world_normal = tank_cut.plane.xyz;
    (*input).N = tank_cut.plane.xyz;
    (*input).material.base_color = vec4(tank_cut.face.rgb * (1.0 - tank_cut.lines.w * face.line), 1.0);
    // A face of a drawing, not a surface: it has no gloss.
    (*input).material.perceptual_roughness = 1.0;
    (*input).material.metallic = 0.0;
    (*input).diffuse_occlusion = vec3(1.0);
}
