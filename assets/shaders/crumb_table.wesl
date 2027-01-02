import constants::MATERIAL_BIND_GROUP;

// What the two stages of small rubble read (`construction::view::crumbs::draw`).

// One crumb, as `Drawn` writes it. All zero is no crumb: its box is one point.
struct Crumb {
    at: vec3<f32>,
    turn: u32,
    half_size: vec3<f32>,
    form: u32,
    skin: u32,
    core: u32,
    mortar: u32,
    seed: u32,
}

// How its faces look, from `crumbs.ron`.
struct CrumbLook {
    // How many grains of each size lie along a metre, and how far each darkens or lightens it.
    grains_per_m: vec3<f32>,
    grains: vec3<f32>,
    // How far dust lightens what looks up.
    dust: f32,
}

@group(MATERIAL_BIND_GROUP) @binding(100) var<storage, read> crumb_table: array<Crumb>;
// Every form's corners (`crumbs::forms`): a place in the box of half side 1 and whether its face is
// broken, then that face's normal.
@group(MATERIAL_BIND_GROUP) @binding(101) var<storage, read> crumb_forms: array<array<vec4<f32>, 2>>;
@group(MATERIAL_BIND_GROUP) @binding(103) var<uniform> crumb_look: CrumbLook;

// Corners one form takes.
const FORM_CORNERS: u32 = 120u;
