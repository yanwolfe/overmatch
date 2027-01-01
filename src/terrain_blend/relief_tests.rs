//! Headless checks of the shipped shader's helpers, the prints' relief and the ground's look, using their
//! WGSL rather than a Rust copy.

use super::*;

fn helpers() -> String {
    let source = include_str!("../../assets/shaders/terrain_blend.wesl");
    let start = source.find("struct TerrainBlendParams").unwrap();
    let end = source.find("@fragment").unwrap();
    let own = source[start..end].replace("@group(MATERIAL_BIND_GROUP)", "@group(0)");
    include_str!("../../assets/shaders/noise.wesl").to_owned() + &own
}

/// Ground that is and shows `ground` of each pack, in the plane of the normal `plane`, with nothing on it: every
/// other field of its `Place` is 0, for a test to set by name.
const BARE: &str = "
fn bare(ground: vec4<f32>, plane: vec3<f32>) -> Place {
    var place = Place();
    place.ground = ground;
    place.keeps_snow = dot(ground, blend.snow_left);
    place.plane = plane;
    return place;
}
";

/// The terrain's divergent marches must remain valid WGSL without implicit derivatives, and the laws of
/// the ground's look valid WGSL at all. Parsing and validating the actual helpers catches an implicit
/// textureSample in either march, before a player selects parallax or sun shadow and pipeline creation
/// fails.
#[test]
fn terrain_blend_relief_helpers_validate_without_implicit_derivatives() {
    let source = format!(
        "{}\n@compute @workgroup_size(1) fn check(@builtin(global_invocation_id) id: vec3<u32>) {{
            let p = vec2(f32(id.x), 1.0);
            let ground = vec4(1.0, 0.0, 0.0, 0.0);
            let depth = parallax_depth(p, vec2(20.0, 0.0), ground, 1.0, 0.15);
            let sun = sun_visibility(p, depth, vec2(1.0, 0.0), ground, 1.0);
        }}",
        helpers()
    );
    let module = wgpu::naga::front::wgsl::parse_str(&source)
        .unwrap_or_else(|err| panic!("{}", err.emit_to_string(&source)));
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .expect("the shipped relief helpers validate");
}

/// The terrain's relief must land on the view ray on slopes, find a one-texel ridge at grazing
/// angles, fade its sun shadow with the selected reach, and never sample unrelated torus storage
/// beyond the resident window. These are numerical checks of the shipped WGSL on a surface-free
/// compute device; a Rust mirror or shader-text assertion would let a broken march pass. The fade
/// is sampled where the selected reach and fade lanes put its ends and its middle.
#[test]
fn terrain_blend_relief_landings_ridges_fade_and_window_are_correct() {
    // Synthetic raster: 128-square, the production texel spacing; a ridge at column 33.
    const SIDE: u32 = 128;
    let texels: Vec<u8> = (0..SIDE * SIDE)
        .flat_map(|i| if i % SIDE == 33 { [0, 0] } else { [255, 100] })
        .collect();
    let mut params = TerrainBlendParams {
        print_near: Vec4::new(0.0, 0.0, SIDE as f32 * 0.046875, 0.046875),
        print_softness: Vec4::splat(0.0015), // Fixture: 0.15 m at 100 kPa.
        print_cap: Vec4::splat(0.15),
        print_law: crate::track_prints::law_params(),
        print_store: crate::track_prints::store_params(),
        ..default()
    };
    params.print_relief = crate::track_prints::relief_params(
        crate::settings::TrackPrintRelief::SunShadow,
        crate::settings::TrackPrintRange::Far,
    );
    let values = evaluate(
        "",
        "let normal = normalize(vec3(-0.5, 1.0, 0.0));
    let into = normalize(vec3(0.8, -0.3, 0.1));
    let ray = vertical_depth_ray(into, normal, -dot(into, normal));
    result[0] = vec4(ray * 0.15, 0.0);
    let ground = vec4(1.0, 0.0, 0.0, 0.0);
    // Fixture: full-depth floor except a single raised column, 13 texels along this ray.
    let p = vec2(20.5, 64.5) * blend.print_near.w;
    result[1] = vec4(parallax_depth(p, vec2(20.0, 0.0), ground, 1.0, 0.15),
        near_texel(vec2(-0.5, p.y)), 0.0);
    let reach = blend.print_relief.y;
    let span = blend.print_relief.z;
    let fade = relief_weight(reach - 0.5 * span);
    // March out of the resident window: the surrounding unprinted ground blocks the ray.
    result[2] = vec4(sun_visibility(vec2(-1.0), 0.15 * fade, vec2(0.0), ground, fade),
        fade, relief_weight(reach), relief_weight(reach - span));
    // A uniform floor away from the ridge has no self-shadow.
    result[3] = vec4(sun_visibility(vec2(4.0, 3.0), 0.15, vec2(0.0), ground, 1.0));",
        &params,
        SIDE,
        &texels,
        4,
    );
    let offset = Vec3::from_slice(&values[..3]);
    let direction = Vec3::new(0.8, -0.3, 0.1).normalize();
    assert!(offset.cross(direction).length() < 1e-6, "on the view ray");
    assert!(
        (offset.y - 0.5 * offset.x + 0.15).abs() < 1e-6,
        "vertical depth below the sloped plane: {offset}"
    );
    assert!(
        (0.025..0.035).contains(&values[4]),
        "the one-texel ridge is the first landing, not the floor: {}",
        values[4]
    );
    assert_eq!(&values[5..7], &[0.0, 0.0], "no wrapped history off-window");
    let [half, gone, whole] = [values[9], values[10], values[11]];
    assert!(
        (half - 0.5).abs() < 1e-6 && gone == 0.0 && (whole - 1.0).abs() < 1e-6,
        "the selected distance fade: half its span inside the reach {half}, at the reach \
         {gone}, a whole span inside {whole}"
    );
    assert!(
        (values[8] - (1.0 - half)).abs() < 1e-6,
        "a fully occluded sun ray darkens by the fade: {}",
        values[8]
    );
    assert_eq!(&values[12..16], &[1.0; 4], "an open floor sees the sun");
}

/// The look of four grounds that keep water and snow each its own way, under a match's weather. FIXTURE
/// DATA: slot 0 holds no water, slot 1 is ploughed and keeps the most snow, slot 3 holds the most water
/// and keeps no snow.
fn look(wetness: f32, snow_left: f32) -> TerrainBlendParams {
    use crate::terrain_surface::tests::{parsed, ploughed_text};
    let mut surface = parsed(&ploughed_text()).expect("the fixture surface");
    surface.base.holds_water = 0.0;
    let [ploughed, _, mud] = &mut surface.layers;
    ploughed.keeps_snow = 1.0;
    mud.holds_water = 1.0;
    mud.keeps_snow = 0.0;
    let look = GroundLook::parse("look", look::tests::FIXTURE).expect("the fixture look");
    let mut params = TerrainBlendParams::default();
    set_look(&mut params, &surface, &look);
    set_weather(&mut params, &surface, GroundWeather { wetness, snow_left });
    params
}

/// The laws alone: they read no print.
fn evaluate_look(body: &str, params: &TerrainBlendParams, results: u32) -> Vec<[f32; 4]> {
    let lanes = evaluate("", body, params, 1, &[0, 0], results);
    lanes.as_chunks::<4>().0.to_vec()
}

/// WATER STANDS WHERE A GROUND HOLDS IT, and nowhere else: dry ground is unchanged under any track, so
/// a dry match and a pack that holds nothing look as their pictures do; no water stays on a steep slope,
/// so a pool never hangs on a bank; a track only ever adds water, so a rut is never drier than the ground
/// beside it, and adds it by the smooth coverage, never by the links' outline; and what is not under water
/// is dull, even where the scan was taken wet, so a damp road against a low sun does not read as ice. Each
/// slot holds a different amount, the first none.
#[test]
fn water_darkens_and_stands_only_where_the_ground_holds_it() {
    let mut params = look(1.0, 0.0);
    params.wetness = Vec4::new(0.0, 0.3, 0.7, 1.0); // Fixture.
    // Per slot: a level place at five shares of a track, then a trodden bank past every limit, of dull
    // soil and of a shiny scan.
    let results = evaluate_look(
        "for (var slot = 0u; slot < SLOTS; slot++) {
        var ground = vec4(0.0);
        ground[slot] = 1.0;
        for (var i = 0u; i < 7u; i++) {
            var plane = vec3(0.0, 1.0, 0.0);
            var trodden = 0.25 * f32(i);
            if i >= 5u {
                plane = normalize(vec3(1.0, 1.0, 0.0));
                trodden = 1.0;
            }
            var soil = Look(vec3(0.5), 0.9, normalize(vec3(0.3, 1.0, 0.2)), 0.5, 0.2);
            if i == 6u {
                soil.roughness = 0.1;
            }
            var place = bare(ground, plane);
            place.trodden = trodden;
            let wet = wet_ground(soil, place);
            result[slot * 7u + i] = vec4(
                wet.albedo.r, wet.roughness, wet.occlusion, distance(wet.normal, soil.normal));
        }
    }",
        &params,
        28,
    );
    let soil = [0.5, 0.9, 0.5, 0.0];
    let same = |look: &[f32; 4]| look.iter().zip(soil).all(|(a, b)| (a - b).abs() < 1e-6);
    let slots = results.as_chunks::<7>().0;
    for (slot, looks) in slots.iter().enumerate() {
        let [level @ .., bank, shiny] = looks;
        assert!(same(bank), "slot {slot}: water on a bank: {bank:?}");
        let dull = (shiny[1] - params.wet.y).abs() < 1e-6;
        assert!(dull, "slot {slot}: a bank shines: {shiny:?}");
        assert_eq!(slot == 0, level.iter().all(same), "slot {slot}: {level:?}");
        for pair in level.windows(2) {
            let darker = pair[1][0] <= pair[0][0] && pair[1][1] <= pair[0][1];
            assert!(darker, "slot {slot}: a track dries the ground: {pair:?}");
        }
    }
    let damp = slots[1];
    assert!(damp[4][0] < damp[0][0], "a track holds more water");
    let pooled = slots[3][4][1];
    assert!((pooled - params.pool.w).abs() < 1e-6, "soaked and trodden");
}

/// A PLACE IS AS WET FROM AFAR AS IT IS NEAR BY. The narrow and the small patches put pools in some places
/// and not in others, and each is too fine to draw from some distance on, so the share of the ground under
/// water must not change where they fade, or a ring of wetter or drier ground walks ahead of the player. For
/// ground from nearly dry to soaked and trodden, to within a twentieth: the widened edge stands in for the
/// noise's own spread, which is not quite its shape. Mutants: the edge keeps its width, and ground of 0.8
/// water is over a third under pools near by and bare of them from afar; the edge widens for the narrow
/// patches alone, and the share moves by a tenth.
#[test]
fn a_pools_share_of_the_ground_is_what_it_fades_to() {
    let mut params = look(1.0, 0.0);
    params.wetness = Vec4::ONE;
    params.wet_low.z = 0.0; // No crevices, so the patches alone make the difference.
    // Per tenth of water from 0.1 to 2: the share of 24 narrow patches a side under it, with both patches
    // drawn whole, the small ones half, the narrow ones half and neither. A pool lifts the occlusion to 1, so
    // on ground wholly occluded that is it.
    let results = evaluate_look(
        "var widths = array( // Of a pixel, m.
        0.0, 0.375 / blend.patches.z, 0.375 / blend.patches.y, 1.0 / blend.patches.y);
    let level = vec3(0.0, 1.0, 0.0);
    let soil = Look(vec3(0.5), 0.9, level, 0.0, 0.2);
    for (var tenth = 0u; tenth < 20u; tenth++) {
        let water = 0.1 * f32(tenth + 1u);
        for (var drawn = 0u; drawn < 4u; drawn++) {
            var share = 0.0;
            for (var i = 0u; i < 4096u; i++) {
                let p = (vec2(f32(i % 64u), f32(i / 64u)) + 0.5) * 0.375 / blend.patches.y;
                var place = bare(vec4(0.0, 0.0, 0.0, water), level);
                place.patches = patches_at(p, widths[drawn], 0.0);
                share += wet_ground(soil, place).occlusion / 4096.0;
            }
            result[tenth][drawn] = share;
        }
    }",
        &params,
        20,
    );
    for (tenth, shares) in results.iter().enumerate() {
        let steady = shares.iter().all(|share| (share - shares[0]).abs() < 0.05);
        assert!(steady, "{} tenths: {shares:?}", tenth + 1);
    }
    let shares = results
        .iter()
        .filter(|[near, ..]| (0.1..0.9).contains(near));
    assert!(shares.count() > 5, "pools lie in some places: {results:?}");
}

/// ONE LAW OF DAMP, TWO READERS: lifted soil is as wet and as dark as the ground it came from, so for the
/// same shares of the packs the CPU works out what the shader draws where no water stands, on each pack and
/// on a mix. Where two grounds meet the CPU knows their painted shares, and a pixel which of them shows.
#[test]
fn the_cpu_reads_the_wetness_the_shader_draws() {
    let mut params = look(0.85, 0.0);
    params.pool_fill = Vec4::new(9.0, 10.0, 0.0, 0.0); // More water than any ground holds: no pools.
    let mixed = Vec4::new(0.1, 0.2, 0.3, 0.4);
    let grounds = [Vec4::X, Vec4::Y, Vec4::Z, Vec4::W, mixed];
    let listed = grounds
        .map(|ground| {
            let [base, red, green, blue] = ground.to_array();
            format!("vec4({base:?}, {red:?}, {green:?}, {blue:?})")
        })
        .join(", ");
    let body = format!(
        "var grounds = array({listed});
    let level = vec3(0.0, 1.0, 0.0);
    // White and wholly rough when dry, so what it is wet tells the damp and what is left of its albedo.
    let dry = Look(vec3(1.0), 1.0, level, 1.0, 0.2);
    for (var i = 0u; i < 5u; i++) {{
        let wet = wet_ground(dry, bare(grounds[i], level));
        result[i] = vec4((1.0 - wet.roughness) / (1.0 - blend.wet.y), wet.albedo.r, 0.0, 0.0);
    }}"
    );
    for (drawn, ground) in evaluate_look(&body, &params, 5).iter().zip(grounds) {
        let wetness = wetness_of(&params, ground);
        let read = [wetness, damp_gain(&params, ground, wetness)];
        for (drawn, read) in drawn.iter().zip(read) {
            assert!((drawn - read).abs() < 1e-5, "{ground}: {drawn}, not {read}");
        }
    }
}

/// THE LAST SNOW LIES ONLY WHERE SOME IS LEFT: none in a match without it, none on ground that keeps
/// none and none where a sole has been, however much is left and however well the place keeps it. A rut
/// under snow would hide that somebody passed.
#[test]
fn snow_never_lies_on_a_track_or_on_ground_that_keeps_none() {
    // Per slot: untouched and trodden, on a steep slope to the north, in a crevice of a trough in a hollow.
    let body = "for (var slot = 0u; slot < SLOTS; slot++) {
        for (var trodden = 0u; trodden < 2u; trodden++) {
            var ground = vec4(0.0);
            ground[slot] = 1.0;
            let plane = normalize(vec3(0.0, 1.0, -0.5));
            let soil = Look(vec3(0.0), 0.5, plane, 0.5, 0.2);
            var place = bare(ground, plane);
            place.hollow = 1.0;
            place.footprint = f32(trodden);
            place.furrows = Furrows(1.0, 1.0, 1.0, 1.0, vec3(0.0), vec2(0.0), 0.0);
            place.crevice = 0.5;
            let white = snowy_ground(soil, place);
            result[slot * 2u + trodden] = vec4(
                white.albedo.r / blend.snow.r, white.roughness - 0.5, white.occlusion - 0.5, 0.0);
        }
    }";
    let keeps = look(0.0, 1.0).snow_left.to_array();
    assert!(keeps.contains(&0.0) && keeps != [0.0; 4], "{keeps:?}");
    for snow_left in [0.0, 0.05, 0.5, 1.0] {
        let results = evaluate_look(body, &look(0.0, snow_left), 8);
        for ([untouched, trodden], keeps) in results.as_chunks::<2>().0.iter().zip(keeps) {
            assert_eq!(*trodden, [0.0; 4], "a track, {snow_left} left");
            let some = snow_left * keeps > 0.0;
            assert_eq!(untouched[0] > 0.0, some, "{snow_left} left, keeps {keeps}");
        }
    }
}

/// ON CHURNED MUD THE LAST SNOW LIES BETWEEN THE LUMPS, and covers as much of it where they are too fine to draw;
/// none is left where feet have taken it all. Mutants: the soil's picture for the lumps; what is not drawn of
/// them left out of the snow's edge; churned mud that keeps all of its snow.
#[test]
fn snow_on_churned_mud_lies_between_its_lumps() {
    let mut params = look(0.0, 1.0);
    params.snow_patches = Vec4::ZERO.with_w(params.snow_patches.w);
    params.snow_fray = Vec4::ZERO.with_w(params.snow_fray.w);
    // The share under snow in the gaps, on the lumps, on all of it, and where no lump is drawn; then the most of it
    // where all is trodden.
    let [[gaps, lumps, near, far], [most, ..]] = evaluate_look(
        "let level = vec3(0.0, 1.0, 0.0);
    let soil = Look(vec3(0.0), 0.5, level, 0.5, 0.2);
    let ploughed = vec4(0.0, 1.0, 0.0, 0.0);
    var low = vec2(0.0);
    var high = vec2(0.0);
    var afar = 0.0;
    for (var k = 0u; k < 4096u; k++) {
        let p = (vec2(f32(k % 64u), f32(k / 64u)) + 0.5) * 0.618;
        var place = bare(ploughed, level);
        place.hollow = blend.snow_edge.x / blend.snow_keeps.y; // Half of it lies under snow.
        place.churned = churned_at(p, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0);
        let near = vec2(snowy_ground(soil, place).albedo.r / blend.snow.r, 1.0);
        let stands = place.churned.lumps.stands;
        low += near * f32(stands < 0.0);
        high += near * f32(stands >= 0.0);
        place.churned = churned_at(p, 100.0, 1.0, 0.0, 0.0, 0.0, 0.0);
        afar += snowy_ground(soil, place).albedo.r / blend.snow.r / 4096.0;
    }
    result[0] = vec4(low.x / low.y, high.x / high.y, (low.x + high.x) / 4096.0, afar);
    var trodden = bare(ploughed, level);
    trodden.hollow = 1.0;
    trodden.snow_trodden = 1.0;
    result[1] = vec4(snowy_ground(soil, trodden).albedo.r, 0.0, 0.0, 0.0);",
        &params,
        2,
    )[..] else {
        panic!("two results");
    };
    assert!(
        gaps > 0.6 && lumps < 0.4,
        "{gaps} in the gaps, {lumps} on the lumps"
    );
    assert!((far - near).abs() < 0.1, "{far} from afar, {near} near by");
    assert_eq!(most, 0.0);
}

/// SNOW COVERS AS MUCH OF A FIELD FROM AFAR AS NEAR BY, as a pool does, whichever of the noises that place
/// it is too fine to draw; else a ring of more or less snow walks ahead of the player. To within a
/// twentieth, for ground from nearly bare to covered, each patch alone and then the fray. And a hollow of the
/// land keeps more of it than a ridge. Mutants: a noise left out of what is lost, which moves the share by
/// over a third; the hollow's sign turned.
#[test]
fn the_last_snows_share_of_the_ground_is_what_it_fades_to() {
    for patch in 0..4_usize {
        let mut params = look(0.0, 1.0);
        params.snow_left = Vec4::ONE;
        params.snow_patches = Vec4::ZERO;
        let fray = params.snow_fray;
        params.snow_fray = Vec4::ZERO.with_w(fray.w);
        // FIXTURE: each noise as strong as the others.
        let per_m = if patch < 3 {
            params.snow_patches[patch] = 0.5;
            params.patches[patch]
        } else {
            params.snow_fray = (0.5 * fray.truncate().normalize()).extend(fray.w);
            fray.w
        };
        // Per tenth of the snow left: the share under it in a hollow, with the noise drawn whole, half (of
        // the fray, the coarsest size) and not at all, and on a ridge with it whole. The places stand 40
        // wide patches a side.
        let body = format!(
            "var widths = array(0.0, 0.375 / {per_m:?}, 0.5 / {per_m:?}, 0.0); // Of a pixel, m.
    let level = vec3(0.0, 1.0, 0.0);
    let soil = Look(vec3(0.0), 0.5, level, 1.0, 0.2);
    for (var tenth = 0u; tenth < 10u; tenth++) {{
        let ground = vec4(0.1 * f32(tenth + 1u), 0.0, 0.0, 0.0);
        for (var seen = 0u; seen < 4u; seen++) {{
            let hollow = select(1.0, -1.0, seen == 3u);
            var share = 0.0;
            for (var i = 0u; i < 4096u; i++) {{
                let p = (vec2(f32(i % 64u), f32(i / 64u)) + 0.5) * 0.618 / blend.patches.x;
                var place = bare(ground, level);
                place.hollow = hollow;
                place.patches = patches_at(p, widths[seen], 0.0);
                place.at = p;
                place.pixel = widths[seen];
                share += snowy_ground(soil, place).albedo.r / blend.snow.r / 4096.0;
            }}
            result[tenth][seen] = share;
        }}
    }}"
        );
        let results = evaluate_look(&body, &params, 10);
        let mut kept = false;
        for [whole, half, gone, ridge] in &results {
            let steady = [half, gone]
                .iter()
                .all(|share| (*share - whole).abs() < 0.05);
            assert!(steady, "patch {patch}: {results:?}");
            assert!(ridge <= whole, "patch {patch}: {results:?}");
            kept |= whole - ridge > 0.1;
        }
        assert!(kept, "patch {patch}: no more in a hollow: {results:?}");
    }
}

/// A PLOUGHED FIELD KEEPS ITS SHARE OF SNOW TOO, from where each crevice is seen to where a furrow no longer is:
/// what breaks up the snow there is its furrows, its crevices and the fray, and each fades at a distance of its
/// own. To within 0.03 of the field, for ground from bare to all its snow left, whose furrows run north and south,
/// so that no side of them is in the shade, and nearly east and west. Mutants: the crevices left out of what is lost,
/// which moves the share by 0.08; the furrows' troughs, by 0.06; their shaded sides, by 0.06.
#[test]
fn a_ploughed_fields_share_of_snow_is_what_it_fades_to() {
    let params = look(0.0, 1.0);
    let spread = params.crevices.y.sqrt();
    assert!(spread > 0.1, "the fixture has crevices: {spread}");
    // Per way the furrows run and tenth of the snow left: the share under it with all three drawn whole, the
    // furrows half and none. The places stand on 64 phases of a furrow, 64 along each, and the crevices spread
    // evenly about their mean, by what a pixel of each width leaves to see of them.
    let results = evaluate_look(
        "var widths = array(0.0, 0.375 / blend.furrow.x, 1.0 / blend.furrow.x); // Of a pixel, m.
    var angles = array(0.0, 1.0); // Of the line across the furrows.
    let level = vec3(0.0, 1.0, 0.0);
    let soil = Look(vec3(0.0), 0.5, level, 1.0, 0.2);
    for (var row = 0u; row < 22u; row++) {
        let ground = blend.ploughed * 0.1 * f32(row % 11u);
        let angle = angles[row / 11u];
        let across = vec2(cos(angle), sin(angle));
        for (var seen = 0u; seen < 3u; seen++) {
            let pixel = widths[seen];
            let left = blend.crevices_m.y / (pixel + blend.crevices_m.y);
            let deepest = sqrt(3.0 * blend.crevices.y * left) / blend.snow_keeps.w;
            var share = 0.0;
            for (var i = 0u; i < 4096u; i++) {
                let along = i / 64u;
                let p = vec2((f32(i % 64u) + 0.5) * (5.0 + 1.0 / 64.0), f32(along) * 1.7) / blend.furrow.x;
                var place = bare(ground, level);
                place.furrows = furrows_at(p, angle, 1.0, pixel * across, vec2(0.0), 0.0);
                place.crevice = deepest * ((f32((i * 37u + along * 11u) % 64u) + 0.5) / 32.0 - 1.0);
                place.at = p;
                place.pixel = pixel;
                share += snowy_ground(soil, place).albedo.r / blend.snow.r / 4096.0;
            }
            result[row][seen] = share;
        }
    }",
        &params,
        22,
    );
    for [near, half, far, _] in &results {
        let steady = [half, far].iter().all(|share| (*share - near).abs() < 0.03);
        assert!(steady, "{results:?}");
    }
    for tenths in results.as_chunks::<11>().0 {
        assert_eq!(tenths[0], [0.0; 4], "no snow left");
        assert!(tenths[10][0] > 0.5, "most of it lies: {results:?}");
    }
}

/// ONE LAW OF THE LAST SNOW, TWO READERS: the light that the land sends up counts as much of each ground white as
/// the shader draws of it from afar. On each pack, level and untouched, from a little snow left to all of it; the
/// furrows lie half way between the way that has no side in the shade and the way that has the most. Mutants: the
/// furrows or the crevices left out of what is lost on the CPU.
#[test]
fn the_cpu_counts_the_snow_the_shader_draws_from_afar() {
    let mut some = 0;
    for snow_left in [0.1, 0.5, 1.0] {
        let params = look(0.0, snow_left);
        let drawn = evaluate_look(
            "let level = vec3(0.0, 1.0, 0.0);
    let soil = Look(vec3(0.0), 0.5, level, 1.0, 0.2);
    let pixel = 1e6; // m
    for (var slot = 0u; slot < SLOTS; slot++) {
        var ground = vec4(0.0);
        ground[slot] = 1.0;
        var place = bare(ground, level);
        place.furrows = furrows_at(
            vec2(0.0), 0.25 * PI, dot(ground, blend.ploughed), vec2(pixel, 0.0), vec2(0.0), 0.0);
        place.patches = patches_at(vec2(0.0), pixel, 0.0);
        place.pixel = pixel;
        result[slot] = vec4(snowy_ground(soil, place).albedo.r / blend.snow.r, 0.0, 0.0, 0.0);
    }",
            &params,
            4,
        );
        for ([drawn, ..], ground) in drawn.iter().zip(Vec4::AXES) {
            let counted = mean::snow_from_afar(&params, ground);
            let off = (drawn - counted).abs();
            assert!(
                off < 1e-3,
                "{ground}, {snow_left} left: {counted}, not {drawn}"
            );
            some += u32::from((0.1..0.9).contains(drawn));
        }
    }
    assert!(some > 1, "snow lies on part of a ground");
}

/// SNOW LIES ON THE SIDE OF A FURROW THAT LOOKS NORTH before the other, as it does on the land. Mutant: the sides
/// changed over, and the sun shines on the white ones.
#[test]
fn snow_lies_on_a_furrows_north_side() {
    // Per 64 places across a furrow that runs east and west: the share under snow, and how far its side falls to
    // the north there.
    let results = evaluate_look(
        "let level = vec3(0.0, 1.0, 0.0);
    let soil = Look(vec3(0.0), 0.5, level, 1.0, 0.2);
    for (var i = 0u; i < 64u; i++) {
        var place = bare(0.8 * blend.ploughed, level);
        place.furrows = furrows_at(
            vec2(0.0, (f32(i) + 0.5) / 64.0 / blend.furrow.x), 0.5 * PI, 1.0, vec2(0.0), vec2(0.0), 0.0);
        result[i] = vec4(
            snowy_ground(soil, place).albedo.r / blend.snow.r, -place.furrows.slope.z, 0.0, 0.0);
    }",
        &look(0.0, 1.0),
        64,
    );
    let share = |north: bool| -> f32 {
        let side = results
            .iter()
            .filter(|[_, falls, ..]| (*falls > 0.0) == north);
        side.map(|[snow, ..]| snow).sum()
    };
    assert!(share(true) > share(false), "{results:?}");
}

/// WATER AND SNOW LIE BETWEEN THE TUFTS THE PICTURE HAS, and cover as much of a meadow from afar as near
/// by: spots wholly under tufts and spots without any, side by side, hold together what one place with
/// their mean holds, for the picture's levels leave that mean alone. Over grounds from nearly dry and bare to
/// soaked and covered. Where nothing grows, tufts change nothing. Mutants: the tufts' mean raises the bar
/// itself, and a ring of more or less snow walks ahead of the player; the gaps and the tufts change places.
#[test]
fn water_and_snow_lie_between_the_tufts_near_and_far() {
    let mut params = look(1.0, 1.0);
    params.wetness = Vec4::ONE;
    params.snow_left = Vec4::ONE;
    // Per tenth of water, and of snow left: the share under it between tufts, on them and at their mean, and
    // on tufts where nothing grows. A pool lifts the occlusion to 1, so on ground wholly occluded that is it.
    let results = evaluate_look(
        "let level = vec3(0.0, 1.0, 0.0);
    let soil = Look(vec3(0.0), 0.5, level, 0.0, 0.2);
    var straws = array(Straw(1.0, 0.0), Straw(1.0, 1.0), Straw(1.0, 0.3), Straw(0.0, 1.0));
    for (var tenth = 0u; tenth < 20u; tenth++) {
        let ground = vec4(0.1 * f32(tenth + 1u), 0.0, 0.0, 0.0);
        for (var i = 0u; i < 4u; i++) {
            var place = bare(ground, level);
            place.straw = straws[i];
            result[tenth][i] = wet_ground(soil, place).occlusion;
            result[20u + tenth][i] = snowy_ground(soil, place).albedo.r / blend.snow.r;
        }
    }",
        &params,
        40,
    );
    for lies in results.as_chunks::<20>().0 {
        let mut apart = false;
        for [gap, tuft, mean, bare] in lies {
            assert!((mean - (0.7 * gap + 0.3 * tuft)).abs() < 1e-5, "{lies:?}");
            assert!(tuft <= bare && bare <= gap, "{lies:?}");
            apart |= gap - tuft > 0.5;
        }
        assert!(apart, "some amount lies between the tufts alone: {lies:?}");
    }
}

/// ON GRASS THE MAP'S PICTURE ALONE SAYS HOW LIGHT THE GROUND IS: the patches of noise, which know nothing
/// of the straw, turn its hue there and no more, and a tone of 1 leaves the ground as its pack is, in every
/// crevice. A tone's mean over the crevices is the tone, and a spot, dark or pale, is darkest in its crevices, so
/// its edge is no soft stain. Where nothing grows the patches keep their light, or a road would be one smooth
/// band. Mutant: that light left on the grass, and a slope reads as dunes.
#[test]
fn the_picture_alone_lights_the_grass() {
    let params = look(0.0, 0.0);
    // FIXTURE: tones of 0.67 and 1.5, and a crevice of half the depth past which none is darker.
    let results = evaluate_look(
        "let crevice = 0.5 / blend.pattern.z;
    var tones = array(0.67, 1.5, 1.0);
    for (var i = 0u; i < 3u; i++) {
        result[i] = vec4(tone_gain(tones[i], -crevice), tone_gain(tones[i], 0.0),
            tone_gain(tones[i], crevice), tones[i]);
    }
    for (var i = 0u; i < 4u; i++) {
        let value = vec2(select(-1.0, 1.0, i < 2u), select(-1.0, 1.0, i % 2u == 0u));
        let gain = patch_gain(value, 1.0);
        result[3u + i] = vec4(dot(gain, LUMINANCE), gain.b / gain.r,
            dot(patch_gain(value, 0.0), LUMINANCE), 0.0);
    }",
        &params,
        7,
    );
    for [clear, mean, deep, tone] in &results[..2] {
        assert!((mean - tone).abs() < 1e-5, "{results:?}");
        assert!((clear + deep - 2.0 * tone).abs() < 1e-5, "{results:?}");
        assert!(deep < mean, "{results:?}");
    }
    let plain = results[2].iter().all(|gain| (gain - 1.0).abs() < 1e-5);
    assert!(plain, "{results:?}");
    let patches = &results[3..];
    for [light, ..] in patches {
        assert!((light - 1.0).abs() < 1e-5, "{patches:?}");
    }
    assert!(
        (patches[0][1] - patches[2][1]).abs() > 0.01,
        "the hue turns: {patches:?}"
    );
    assert!(
        (patches[0][2] - patches[3][2]).abs() > 0.1,
        "off the grass the light does: {patches:?}"
    );
}

/// THE MAT IS DARK IN ITS HOLES AND PALE ON ITS TUFTS ON GROUND OF ANY TONE: a darker place of the map's picture
/// has more holes and fewer tufts, and each as dark and as pale as elsewhere, so its edge is ragged and nothing
/// reads as a stain. And on ground of tone 1 it takes no light from it: a tuft gives what the hole beside it
/// takes. Mutants: the tone multiplies the straw's light instead, and a dark place is a stain; a mat that only
/// darkens, and a ring of paler grass walks ahead of the player where its holes are too small to see.
#[test]
fn a_dark_place_of_the_mat_has_more_holes_and_no_darker_straw() {
    // FIXTURE: holes of half the light and tufts of one and a half times as much. Per tone: in the deepest hole, on
    // the clearest tuft, on the mean, and the mean over a hundred places from the one to the other.
    let results = evaluate_look(
        "let counts = vec4(1.5, 0.5, 0.2, 1.0);
    let light = vec4(0.5, 1.5, 0.1, 0.9);
    var tones = array(0.7, 1.0, 1.3);
    for (var i = 0u; i < 3u; i++) {
        var mean = 0.0;
        for (var place = 0u; place < 100u; place++) {
            mean += mat_gain(counts, light, tones[i], (f32(place) + 0.5) / 100.0 - 0.5, 0.0, 0.0) / 100.0;
        }
        result[i] = vec4(mat_gain(counts, light, tones[i], -0.5, 0.0, 0.0),
            mat_gain(counts, light, tones[i], 0.5, 0.0, 0.0),
            mat_gain(counts, light, tones[i], 0.0, 0.0, 0.0), mean);
    }",
        &look(0.0, 0.0),
        3,
    );
    let near = |gain: f32, due: f32| (gain - due).abs() < 1e-4;
    for [hole, tuft, ..] in &results {
        assert!(near(*hole, 0.5) && near(*tuft, 1.5), "{results:?}");
    }
    let [dark, even, pale] = [0, 1, 2].map(|tone| results[tone][3]);
    assert!(dark < even && even < pale, "{results:?}");
    assert!(near(results[1][2], 1.0) && near(even, 1.0), "{results:?}");
}

/// STRAW ENDS WHERE ITS LAST TUFTS LIE: on a tuft it holds its ground against the pack beside it, and in a hole it
/// gives way; a pack that is not matted knows nothing of tufts. And however deep the hole, a pack keeps some
/// weight, for the blend divides by what lies there. Mutants: the tufts' sign turned round; the least hold left
/// out, and a meadow has black holes.
#[test]
fn straw_holds_its_ground_on_its_tufts() {
    // FIXTURE: numbers by which the deepest holes would weigh less than nothing.
    let params = TerrainBlendParams {
        blend_law: Vec4::new(0.5, 0.2, 0.0, 0.5),
        blend_tufts: Vec4::new(3.0, 0.5, 1.25, 0.0),
        ..default()
    };
    // Per place: matted ground on a tuft, on the mean and in a hole, then bare ground where a hole would be.
    let results = evaluate_look(
        "for (var i = 0u; i < 64u; i++) {
        let p = vec2(1.37, 0.61) * f32(i);
        result[i] = vec4(holds(0.8, 1.0, 0.5, p, 0.0), holds(0.8, 1.0, 0.0, p, 0.0),
            holds(0.8, 1.0, -0.5, p, 0.0), holds(0.8, 0.0, -0.5, p, 0.0));
    }",
        &params,
        64,
    );
    for [tuft, mean, hole, bare] in &results {
        assert!(tuft > mean && mean > hole && *hole > 0.0, "{results:?}");
        assert!((bare - 1.4).abs() < 1e-5, "{results:?}");
    }
}

/// BARE EARTH AND WHAT IT MEETS END IN TONGUES AND BITES, NEVER ON A LINE, and a road is as muddy from afar as it is
/// near by: where the map paints four to six tenths of another ground over bare earth both show, and the share that
/// shows is the same, to within 0.06, where the pattern is too fine to draw. Else a hollow's mud lies across a road
/// with a drawn edge, or a road darkens ahead of the player. Mutants: the rule asks for turf alone, and six tenths
/// of mud hide the whole road; the window keeps its width, and they do so from afar.
#[test]
fn bare_earth_strays_into_what_it_meets_near_and_far() {
    let mut params = look(0.0, 0.0);
    // FIXTURE: turf, a field, bare earth and mud, no ground standing out of its crevices.
    params.tufted = Vec4::X;
    params.toned = Vec4::X + Vec4::Z;
    params.blend_law = Vec4::new(0.0, 0.1, 0.0, 0.5);
    // Per ground beside the earth and tenth of it painted: the share of it that shows, with both noises drawn whole,
    // the fine one half, the coarse one half and neither. Below 0 where what is painted no longer adds up to 1.
    let results = evaluate_look(
        "var widths = array( // Of a pixel, m.
        0.0, 0.375 / blend.churned_edge.y, 0.375 / blend.churned_edge.x, 1.0 / blend.churned_edge.x);
    var beside = array(0u, 1u, 3u);
    for (var i = 0u; i < 27u; i++) {
        let other = beside[i / 9u];
        var painted = vec4(0.0);
        painted[other] = 0.1 * f32(i % 9u + 1u);
        painted.z = 1.0 - painted[other];
        for (var seen = 0u; seen < 4u; seen++) {
            var share = 0.0;
            for (var k = 0u; k < 16384u; k++) {
                let p = (vec2(f32(k % 128u), f32(k / 128u)) + 0.5) * 0.618;
                let strays = strayed(painted, p, widths[seen]);
                let whole = abs(dot(strays.painted, vec4(1.0)) - 1.0) < 1e-4 && all(strays.painted >= vec4(0.0));
                share += select(-1e6, shows_of(strays.painted, strays.lost)[other], whole) / 16384.0;
            }
            result[i][seen] = share;
        }
    }",
        &params,
        27,
    );
    for tenths in results.as_chunks::<9>().0 {
        for (tenth, shares) in tenths.iter().enumerate() {
            let steady = shares.iter().all(|share| (share - shares[0]).abs() < 0.06);
            assert!(steady, "{} tenths: {shares:?}", tenth + 1);
        }
        for shares in &tenths[3..6] {
            assert!((0.1..0.9).contains(&shares[0]), "both show: {tenths:?}");
        }
    }
}

/// A PLOUGHED FIELD IS ITS PACK'S COLOUR FROM NEAR TO FAR: what its furrows, clods and crevices give the light
/// of one place they take from another, and its gaps take as much of the sky's light on the mean where they are
/// too fine to draw, or pressed flat; else a ring of another colour walks ahead of the player, and a pond
/// mirrors another field than the one beside it. For gaps from sharp to as round as a surface may state.
/// Mutants: the clods' mean height that of another rounding; the edge of the gaps' dark not widened by what is
/// lost, which moves it by 0.05.
#[test]
fn a_ploughed_field_is_its_packs_colour_from_near_to_far() {
    for rounding in [0.05, 0.15, 0.5] {
        let mut params = look(0.0, 0.0);
        params.clod_shape.x = rounding;
        params.clod_shape.y = mean_fold(rounding);
        // The means over 64 places a side, with all drawn whole, the small clods half, the large ones half,
        // none, and under a track: the gain of the albedo and of the occlusion, how far the ground leans, and
        // how steep the clods are.
        let means = evaluate_look(
            "var widths = array( // Of a pixel, m.
        0.0, 0.375 / blend.clod_sizes.y, 0.375 / blend.clod_sizes.x, 1.0 / blend.furrow.x, 0.0);
    for (var seen = 0u; seen < 5u; seen++) {
        let pixel = widths[seen];
        let whole = select(1.0, 0.0, seen == 4u);
        var gains = vec2(0.0);
        var leans = vec2(0.0);
        var steep = 0.0;
        for (var i = 0u; i < 4096u; i++) {
            let p = (vec2(f32(i % 64u), f32(i / 64u)) + 0.5) * 0.618;
            let furrows = furrows_at(p, 0.3, 1.0, vec2(pixel, 0.0), vec2(0.0), 0.0);
            let clods = clods_at(p, pixel, whole);
            // Spread evenly about their mean, and too fine for any pixel but the first.
            let crevice = select(0.0, (f32((i * 37u) % 64u) + 0.5) / 128.0 - 0.25, seen == 0u);
            gains += vec2(field_gain(whole * furrows.wave, clods.stands, crevice),
                gaps_gain(clods, blend.clod_gaps.xyz)) / 4096.0;
            let climbs = blend.clod_shape.z * clods.climbs;
            leans += (whole * furrows.slope.xz - climbs) / 4096.0;
            steep += length(climbs) / 4096.0;
        }
        result[seen] = vec4(gains, length(leans), steep);
    }",
            &params,
            5,
        );
        let (near, far) = (means[0], means[3]);
        assert!(near[3] > 0.05 && far[3] == 0.0, "{near:?} fades to {far:?}");
        assert!(far[1] < 0.98, "the gaps are dark: {means:?}");
        for [albedo, occlusion, leans, _] in &means {
            assert!((albedo - 1.0).abs() < 0.02, "{rounding}: {means:?}");
            assert!((occlusion - far[1]).abs() < 0.02, "{rounding}: {means:?}");
            assert!(*leans < 0.02, "{rounding}: {means:?}");
        }
    }
}

/// THE SUN LIGHTS THE SIDE OF A CLOD THAT LOOKS AT IT: the slope that leans the ground's normal is how fast the
/// height that lightens and darkens it climbs, along X and along Z. Mutants: the small clods' lattice turned and
/// their slope not turned back; a slope that is the noise's and not its fold's, wrong on every other clod.
#[test]
fn a_clods_slope_is_how_fast_its_height_climbs() {
    // Per place: the slope, then how far the height climbs over a millimetre along each axis.
    let results = evaluate_look(
        "let step = 0.0005;
    for (var i = 0u; i < 64u; i++) {
        let p = vec2(0.137, 0.061) * f32(i);
        let x = clods_at(p + vec2(step, 0.0), 0.0, 1.0).stands - clods_at(p - vec2(step, 0.0), 0.0, 1.0).stands;
        let z = clods_at(p + vec2(0.0, step), 0.0, 1.0).stands - clods_at(p - vec2(0.0, step), 0.0, 1.0).stands;
        result[i] = vec4(clods_at(p, 0.0, 1.0).climbs, vec2(x, z) / (2.0 * step));
    }",
        &look(0.0, 0.0),
        64,
    );
    for [x, z, climbs_x, climbs_z] in &results {
        let near = (x - climbs_x).abs() < 0.1 && (z - climbs_z).abs() < 0.1;
        assert!(near, "{results:?}");
    }
    let steep = results.iter().filter(|[x, z, ..]| x.hypot(*z) > 1.0);
    assert!(steep.count() > 16, "{results:?}");
}

/// A LUMP'S SLOPE IS HOW FAST ITS HEIGHT CLIMBS, along both axes, or the sun lights the wrong side of it. Where two
/// lumps meet, and at the foot of one, the height has a crease, which a difference across it cannot tell; a few
/// places in a hundred lie on one. Mutants: a lump's slope left in its own axes; its sign turned.
#[test]
fn a_lumps_slope_is_how_fast_its_height_climbs() {
    let results = evaluate_look(
        "let step = 0.002; // Of a cell.
    for (var i = 0u; i < 256u; i++) {
        let p = vec2(0.457, 0.203) * f32(i);
        let x = lumps_at(p + vec2(step, 0.0)).x - lumps_at(p - vec2(step, 0.0)).x;
        let z = lumps_at(p + vec2(0.0, step)).x - lumps_at(p - vec2(0.0, step)).x;
        result[i] = vec4(lumps_at(p).yz, vec2(x, z) / (2.0 * step));
    }",
        &look(0.0, 0.0),
        256,
    );
    let creased = (results.iter())
        .filter(|[x, z, climbs_x, climbs_z]| (x - climbs_x).hypot(z - climbs_z) > 0.1)
        .count();
    assert!(creased < 13, "{creased} of 256 differ: {results:?}");
    let steep = results.iter().filter(|[x, z, ..]| x.hypot(*z) > 1.0);
    assert!(steep.count() > 25, "{results:?}");
}

/// CHURNED MUD KEEPS ITS COLOUR AND ITS WATER AS ITS LUMPS GET TOO FINE TO DRAW, between its ruts and in one that
/// is not of the deepest, or a ring of another road walks ahead of the player; and the deeper a rut lies the more
/// water it holds. The light may move by 0.03, which no eye tells over the metres in which the lumps fade. How deep the
/// prints say a rut is, near and far, is the look's own to match (`churned.far`).
/// Mutants: another mean height of the lumps, which moves the gain; what is not drawn of the lumps left out of the
/// water's edge; a rut drained like the ground beside it.
#[test]
fn churned_mud_keeps_its_colour_and_its_water_as_its_lumps_fade() {
    let mut params = look(1.0, 0.0);
    params.wetness = Vec4::ONE;
    params.wet_low.z = 0.0; // No crevices, and a pool lifts the occlusion from 0 to 1: so that is its share.
    // Per depth of the rut and width of a pixel: the gain of the albedo, of the occlusion and the share under
    // water, on the mean of 64 places a side.
    let results = evaluate_look(
        "let per_m = blend.churned_sizes;
    var widths = array(0.0, 0.375 / per_m.w, 0.375 / per_m.z, 0.375 / per_m.y, 1.0 / per_m.x); // Of a pixel, m.
    let level = vec3(0.0, 1.0, 0.0);
    let soil = Look(vec3(0.5), 0.9, level, 0.0, 0.2);
    for (var i = 0u; i < 20u; i++) {
        let rut = 0.2 * f32(i / 5u);
        let pixel = widths[i % 5u];
        var sums = vec3(0.0);
        for (var k = 0u; k < 4096u; k++) {
            let p = (vec2(f32(k % 64u), f32(k / 64u)) + 0.5) * 0.618;
            var place = bare(vec4(0.0, 0.0, 0.0, 0.5), level);
            place.patches = patches_at(p, pixel, 0.0);
            place.churned = churned_at(p, pixel, 1.0, rut, 0.0, blend.churned_rut.x, place.patches.value.z);
            place.trodden = place.churned.lies;
            sums += vec3(churned_gain(place.churned, 0.0),
                gaps_gain(place.churned.lumps, blend.churned_dark.xyz), wet_ground(soil, place).occlusion);
        }
        result[i] = vec4(sums / 4096.0, 0.0);
    }",
        &params,
        20,
    );
    let ruts = results.as_chunks::<5>().0;
    for seen in ruts {
        let near = seen[0];
        for far in seen {
            assert!((far[0] - near[0]).abs() < 0.03, "the albedo: {seen:?}");
            assert!((far[1] - near[1]).abs() < 0.03, "the occlusion: {seen:?}");
            assert!((far[2] - near[2]).abs() < 0.1, "the water: {seen:?}");
        }
    }
    let water: Vec<f32> = ruts.iter().map(|seen| seen[0][2]).collect();
    assert!(water.is_sorted(), "a deeper rut is drier: {water:?}");
    assert!(
        water[3] - water[0] > 0.3,
        "the water lies in the ruts: {water:?}"
    );
}

/// A TANK FLATTENS LOOSE MUD HOWEVER LITTLE ITS SOLES SINK, and its track shines while the mud beside it is dull, or a
/// tank whose shoes ride on their bars leaves no track that a player sees under a grey sky. Mutants: the lumps
/// flattened, or the sheen given, by how deep the place lies.
#[test]
fn a_shallow_track_in_churned_mud_is_flat_and_shines() {
    let mut params = look(1.0, 0.0);
    params.wetness = Vec4::ONE;
    // Off the track and on it, neither of them sunk: how flat it is and how rough, on the mean of 64 places a side.
    let results = evaluate_look(
        "let level = vec3(0.0, 1.0, 0.0);
    for (var i = 0u; i < 2u; i++) {
        var sums = vec2(0.0);
        for (var k = 0u; k < 4096u; k++) {
            let p = (vec2(f32(k % 64u), f32(k / 64u)) + 0.5) * 0.618;
            var place = bare(vec4(0.0, 0.0, 0.0, 1.0), level);
            place.churned = churned_at(p, 0.0, 1.0, 0.0, f32(i), blend.churned_rut.x, 0.0);
            sums += vec2(place.churned.flat, wet_ground(Look(vec3(0.5), 0.9, level, 1.0, 0.2), place).roughness);
        }
        result[i] = vec4(sums / 4096.0, 0.0, 0.0);
    }",
        &params,
        2,
    );
    let [[loose, dull, ..], [flat, shiny, ..]] = [results[0], results[1]];
    assert!(loose == 0.0 && flat > 0.7, "flat by {loose} and {flat}");
    assert!(shiny < 0.85 * dull, "as rough as {dull} and {shiny}");
}

/// A PLOUGHED FIELD'S WATER STANDS IN ITS TROUGHS and not on its crests, and its share of the field is the same
/// from where a clod is seen to where a furrow no longer is, to within 0.08: a wave spends most of its way at its
/// crests and troughs, which the widened edge knows only by their spread. Mutants: the wave's sign turned, and the
/// water lies on the crests; the furrows left out of what is lost, and from afar a damp field has no water at all; what a track has
/// flattened counted as lost, and from afar the track is a fifth drier.
#[test]
fn a_ploughed_fields_water_stands_in_its_troughs_near_and_far() {
    let mut params = look(1.0, 0.0);
    params.wetness = Vec4::ONE;
    params.wet_low.z = 0.0; // As above.
    // Per tenth of water from 0.1 to 1.2, first on the field and then in a track across it: the share under water with
    // all drawn, the clods gone and the furrows gone; then the share of the lower half of a furrow less that of the
    // upper.
    let results = evaluate_look(
        "var widths = array(0.0, 1.0 / blend.clod_sizes.x, 1.0 / blend.furrow.x); // Of a pixel, m.
    let level = vec3(0.0, 1.0, 0.0);
    let soil = Look(vec3(0.5), 0.9, level, 0.0, 0.2);
    for (var row = 0u; row < 24u; row++) {
        let water_held = 0.1 * f32(row % 12u + 1u);
        let footprint = f32(row / 12u);
        var found = vec4(0.0);
        for (var seen = 0u; seen < 3u; seen++) {
            for (var i = 0u; i < 4096u; i++) {
                let p = vec2((f32(i % 64u) + 0.5) * (5.0 + 1.0 / 64.0) / blend.furrow.x, f32(i / 64u) * 1.7);
                var place = bare(vec4(0.0, 0.0, 0.0, water_held), level);
                place.footprint = footprint;
                place.furrows = furrows_at(p, 0.0, 1.0, vec2(widths[seen], 0.0), vec2(0.0), 0.0);
                place.furrows.wave *= 1.0 - footprint;
                place.clods = clods_at(p, widths[seen], 1.0 - footprint);
                let water = wet_ground(soil, place).occlusion / 4096.0;
                found[seen] += water;
                if seen == 0u {
                    found.w += 2.0 * water * sign(place.furrows.wave);
                }
            }
        }
        result[row] = found;
    }",
        &params,
        24,
    );
    for [near, mid, far, _] in &results {
        let steady = [mid, far].iter().all(|share| (*share - near).abs() < 0.08);
        assert!(steady, "{results:?}");
    }
    let field = &results[..12];
    let streaked = field.iter().filter(|[.., lower]| *lower > 0.3);
    assert!(streaked.count() > 2, "it stands in streaks: {results:?}");
}

/// Run `body`, WGSL statements writing `results` vec4s into `result`, after the shipped helpers and
/// `laws`, WGSL of the caller's own, on a surface-free compute device: `params` is the material's
/// uniform and `texels` (`Rg8Unorm`, `side` square, linearly filtered, repeating) the near store.
/// Returns the vec4s' lanes in order.
pub(crate) fn evaluate(
    laws: &str,
    body: &str,
    params: &TerrainBlendParams,
    side: u32,
    texels: &[u8],
    results: u32,
) -> Vec<f32> {
    use wgpu::util::DeviceExt;

    let gpu = crate::tests::gpu::Gpu::take();
    let (device, queue) = gpu.device();
    let source = format!(
        r#"{}{BARE}{laws}
@group(0) @binding(200) var<storage, read_write> result: array<vec4<f32>, {results}>;
@compute @workgroup_size(1)
fn check() {{
    {body}
}}
"#,
        helpers()
    );
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("terrain blend helpers"),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    // Declared rather than derived from `body`: a derived layout holds only the bindings `body`
    // reaches, and the bind group below binds all four.
    let entry = |binding: u32, ty: wgpu::BindingType| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty,
        count: None,
    };
    let buffer = |ty: wgpu::BufferBindingType| wgpu::BindingType::Buffer {
        ty,
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: None,
        entries: &[
            entry(100, buffer(wgpu::BufferBindingType::Uniform)),
            entry(
                102,
                wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            ),
            entry(
                109,
                wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
            ),
            entry(
                200,
                buffer(wgpu::BufferBindingType::Storage { read_only: false }),
            ),
        ],
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: None,
        layout: Some(&pipeline_layout),
        module: &module,
        entry_point: Some("check"),
        compilation_options: default(),
        cache: None,
    });
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: side,
            height: side,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rg8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        texture.as_image_copy(),
        texels,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(side * 2),
            rows_per_image: Some(side),
        },
        texture.size(),
    );
    let view = texture.create_view(&default());
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::Repeat,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..default()
    });
    let mut uniform = bevy::render::render_resource::encase::UniformBuffer::new(Vec::new());
    uniform
        .write(params)
        .expect("the material's uniform layout");
    let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: None,
        contents: uniform.as_ref(),
        usage: wgpu::BufferUsages::UNIFORM,
    });
    let size = u64::from(results) * 16;
    let result = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let bindings = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 100,
                resource: uniform.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 102,
                resource: wgpu::BindingResource::Sampler(&sampler),
            },
            wgpu::BindGroupEntry {
                binding: 109,
                resource: wgpu::BindingResource::TextureView(&view),
            },
            wgpu::BindGroupEntry {
                binding: 200,
                resource: result.as_entire_binding(),
            },
        ],
    });
    let mut encoder = device.create_command_encoder(&default());
    {
        let mut pass = encoder.begin_compute_pass(&default());
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &bindings, &[]);
        pass.dispatch_workgroups(1, 1, 1);
    }
    encoder.copy_buffer_to_buffer(&result, 0, &readback, 0, size);
    queue.submit([encoder.finish()]);
    let (send, receive) = std::sync::mpsc::channel();
    readback.map_async(wgpu::MapMode::Read, .., move |result| {
        send.send(result).expect("readback receiver");
    });
    device
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(std::time::Duration::from_secs(30)),
        })
        .expect("headless compute completes");
    receive.recv().unwrap().expect("readback maps");
    let bytes = readback
        .get_mapped_range(..)
        .expect("the readback is mapped over its aligned full range");
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|&b| f32::from_le_bytes(b))
        .collect()
}
