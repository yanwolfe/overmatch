import constants::MATERIAL_BIND_GROUP;

// What the constructions' material (`src/construction_surface.rs`, `Surface`) binds for every pass:
// the main pass reads all of it, the prepass what a twig needs (`construction_twigs.wesl`), and a
// shader may declare a binding once. The hole table, the table of a pressed piece and the terrain shadow are
// declared beside what reads them (`construction_holes.wesl`, `construction_pressed.wesl`, `terrain_shadow.wesl`).

struct SurfaceParams {
    // The secondary pack's repeats per metre.
    secondary_per_m: f32,
    // The coverage from which a sample of a twig is kept, and the level of its picture from which on that
    // holds a share instead; 0 on a material no twig wears.
    twig_cutoff: f32,
    twig_far_level: u32,
    // How far a twig's lit normal leans from the eye to the sky, to one unit towards the eye.
    twig_lean: f32,
    twig_roughness: f32,
    // 1 where the primary pack is a kind's own bark, over wood that `construction_wood.wesl` draws.
    barked: u32,
    // That wood where it is bared, as `assets/vfx/presentation.ron` has it by the same names.
    wood_roughness: f32,
    fibre_m: f32,
    fibre_run_m: f32,
    fibre_shade: f32,
    fibre_relief: f32,
    finer_run: f32,
    finer_wide: f32,
    finer_counts: f32,
    stave_size: f32,
    stave_relief: f32,
    groove_shade: f32,
    darkest: f32,
    // What each pack's linear albedo is multiplied by.
    primary_tint: vec3<f32>,
    secondary_tint: vec3<f32>,
    // The linear colour of that wood.
    wood: vec3<f32>,
    // 1 on a piece that a sole has pressed (`construction_pressed.wesl`).
    pressed: u32,
    // How far across the bark's picture rods lie side by side, m, and how wide each is; 0 where it shows none.
    rods: vec2<f32>,
    // Per lane, primary first: (mortar linear rgb, joint width m, zero without units), (courses per
    // m, a bed joint's height m, heads per m, leaves per m), (stagger per course in units, unused).
    breaks: array<vec4<f32>, 6>,
}

@group(MATERIAL_BIND_GROUP) @binding(100) var<uniform> surface: SurfaceParams;
@group(MATERIAL_BIND_GROUP) @binding(101) var secondary_albedo_texture: texture_2d<f32>;
@group(MATERIAL_BIND_GROUP) @binding(102) var secondary_sampler: sampler;
@group(MATERIAL_BIND_GROUP) @binding(103) var secondary_normal_texture: texture_2d<f32>;
@group(MATERIAL_BIND_GROUP) @binding(104) var secondary_arm_texture: texture_2d<f32>;
// One channel of coverage, the picture of a kind that holds twigs, read by `construction_twigs.wesl`
// alone.
@group(MATERIAL_BIND_GROUP) @binding(106) var twig_picture: texture_2d<f32>;
