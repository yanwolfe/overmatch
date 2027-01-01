import constants::MATERIAL_BIND_GROUP;

// A pond (`src/ponds/water.rs`, `PondMaterial`): muddy water under a mirror that ripples, through bevy's
// standard PBR lighting. The mirror's sky is the environment light every surface has. In front of it stands
// the land round the pond, out of a table worked out as the match loads (`src/ponds/bank.rs`). Trees,
// houses and tanks are not mirrored.
//
// A shadow takes the sun from the mud, never from the mirror. So the lower one looks over the water, the
// less of a shadow there is.
//
// A ripple finer than a pixel is not drawn. The slope it has goes into the roughness, which blurs the
// mirrored sky, and into how softly the mirrored land ends, so the far water is as rough as the near.

import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::globals,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    pbr_lighting::{F_AB, F_Schlick},
};
import super::terrain_shadow::visibility;

const WAVES: u32 = 5u;

struct PondParams {
    // World XZ to the bank's two level coordinates: `xz * xy + zw`.
    to_bank: vec4<f32>,
    // x: how many directions the bank holds. y: a wave's steepest slope. z: how much of the slope the
    // ruffled places gain and the calm ones lose.
    mirror: vec4<f32>,
    // x: one over the size of those places. y: one over the way a crest runs before it lies half a wave out
    // of line, both per m.
    patches: vec4<f32>,
    // Each wave: xy its heading, z its wave number, rad/m, w how fast it passes, rad/s.
    waves: array<vec4<f32>, WAVES>,
}

@group(MATERIAL_BIND_GROUP) @binding(100) var<uniform> pond: PondParams;
// r: how high the crest of the land stands over the water, g: how far off, both m.
@group(MATERIAL_BIND_GROUP) @binding(101) var bank: texture_3d<f32>;
@group(MATERIAL_BIND_GROUP) @binding(102) var bank_sampler: sampler;
// rgb: the light of that land, cd/m2.
@group(MATERIAL_BIND_GROUP) @binding(103) var bank_light: texture_3d<f32>;

const PI: f32 = 3.14159265;
const TAU: f32 = 6.28318531;

// Resolution: the slope, root mean square, of the smoothest surface bevy lights: its least perceptual
// roughness, 0.089, squared, over the root of 2.
const SMOOTHEST: f32 = 0.0056;

// Resolution: the nearest a crest stands, m. A point past it, on the last ground the water covers, has
// land before it at every height.
const AT_THE_BANK: f32 = 0.001;

// Smooth noise in -1..1 over places about 1 across.
fn swell(at: vec2<f32>) -> f32 {
    let p = at * TAU;
    return (sin(dot(p, vec2(0.95, 0.31)))
        + sin(dot(p, vec2(-0.55, 1.19)) + 1.7)
        + sin(dot(p, vec2(0.46, -0.69)) + 4.0)) / 3.0;
}

struct Ripple {
    // The slope of the drawn waves along X and along Z.
    slope: vec2<f32>,
    // The mean square of the slope the rest have, along any line.
    lost: f32,
}

fn ripple_at(at: vec2<f32>) -> Ripple {
    let right = dpdx(at);
    let down = dpdy(at);
    let steepest = pond.mirror.y * (1.0 + pond.mirror.z * swell(at * pond.patches.x));
    let bend = PI * swell(at * pond.patches.y);
    var ripple: Ripple;
    for (var k = 0u; k < WAVES; k++) {
        let wave = pond.waves[k];
        // Of a wave, a pixel that spans a quarter draws it whole, and one that spans half draws none.
        let periods = (abs(dot(right, wave.xy)) + abs(dot(down, wave.xy))) * wave.z / TAU;
        let drawn = 1.0 - smoothstep(0.25, 0.5, periods);
        // Every other wave bends the other way.
        let bent = select(bend, -bend, (k & 1u) == 1u);
        let phase = dot(at, wave.xy) * wave.z - globals.time * wave.w + bent;
        ripple.slope += steepest * drawn * cos(phase) * wave.xy;
        ripple.lost += 0.25 * steepest * steepest * (1.0 - drawn * drawn);
    }
    return ripple;
}

struct Land {
    // How steeply its crest rises before the point, its height over its distance.
    rise: f32,
    light: vec3<f32>,
}

// The land that stands before world XZ `at` in the level direction `toward`.
fn land_round(at: vec2<f32>, toward: vec2<f32>) -> Land {
    let turn = atan2(toward.y, toward.x) / TAU * pond.mirror.x;
    let across = fract(turn);
    // A smooth step from one direction to the next: a straight one shows its corners as wedges that turn
    // with the camera.
    let direction = floor(turn) + across * across * (3.0 - 2.0 * across) + 0.5;
    let place = vec3(at * pond.to_bank.xy + pond.to_bank.zw, direction / pond.mirror.x);
    let crest = textureSampleLevel(bank, bank_sampler, place, 0.0).rg;
    let light = textureSampleLevel(bank_light, bank_sampler, place, 0.0).rgb;
    return Land(crest.r / max(crest.g, AT_THE_BANK), light);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let at = in.world_position.xyz;
    let ripple = ripple_at(at.xz);

    // A side of a wave that would mirror what lies under the water is behind the wave before it, and what
    // the eye meets there looks up.
    let bounced = reflect(-pbr_input.V, normalize(vec3(-ripple.slope.x, 1.0, -ripple.slope.y)));
    let out = vec3(bounced.x, abs(bounced.y), bounced.z);
    pbr_input.N = normalize(pbr_input.V + out);
    let blur = sqrt(ripple.lost + SMOOTHEST * SMOOTHEST);
    pbr_input.material.perceptual_roughness = sqrt(sqrt(2.0) * blur);

    // How much of the mirror the land fills. A slope turns what it mirrors by twice itself, and a smooth
    // step from -w to w is as wide as a spread of w over the root of 5. The ray may come from under the
    // horizon as from over it, and there it meets the same land.
    let level = max(length(out.xz), 0.0001);
    let land = land_round(at.xz, out.xz / level);
    let rise = out.y / level;
    let soft = 2.0 * sqrt(5.0) * blur;
    let filled = smoothstep(-soft, soft, land.rise - rise)
        - smoothstep(-soft, soft, -land.rise - rise);

    // What the surface mirrors, as bevy has it for the sky; and what of the mud's light it lets out. Bevy
    // takes the mirrored share from the sky's light on the mud by itself, and not from the sun's.
    let straight_on = 0.16 * pbr_input.material.reflectance.x * pbr_input.material.reflectance.x;
    let facing = max(dot(pbr_input.N, pbr_input.V), 0.0001);
    let fresnel = F_AB(pbr_input.material.perceptual_roughness, facing);
    let mirrored = straight_on * fresnel.x + fresnel.y;
    let let_out = 1.0 - F_Schlick(straight_on, 1.0, facing);
    pbr_input.material.base_color = vec4(pbr_input.material.base_color.rgb * let_out, 1.0);
    pbr_input.diffuse_occlusion /= let_out;
    pbr_input.specular_occlusion *= 1.0 - filled;
    pbr_input.material.emissive = vec4(land.light * filled * mirrored, 1.0);

    pbr_input.directional_shadow_factor *= visibility(at);

    var output: FragmentOutput;
    output.color = apply_pbr_lighting(pbr_input);
    output.color = main_pass_post_lighting_processing(pbr_input, output.color);
    return output;
}
