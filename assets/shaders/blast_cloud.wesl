// The clouds a blast throws (src/vfx/blast.rs, which owns their law): films of small 3D pictures, looked
// through from front to back until the ground, a wall or the far side.
//
// `look` and `shade` draw into a picture smaller than the view: first the shade each cloud throws, then
// the clouds, the farthest first. `lay_over` puts that picture over the scene, at the edges of solid
// things by their depth, so that a hull stays sharp before smoke. All write colour already multiplied by
// cover: what glows adds light where it covers nothing, and shade covers without light.

import bevy_render::view::View;

// Resolution: how many pixels of the view one of the picture's stands for, each way.
override SHRINK: f32;
// Resolution: how many of its radii off its axis a ball's shade is drawn.
@if(SHADE)
override SHADE_REACHES: f32;
// Resolution: what is still seen of the background when a look ends. DERIVED: a white sky through it is
// darker than the darkest smoke in daylight.
const SEEN_THROUGH: f32 = 0.03;
// Resolution: a step, in voxels; in fire, half of it. MEASURED on the design's page, the earth's burst on
// High: the mean error of lightness against a picture without shortcuts is 1.8 of 100, and no contour line
// shows.
const STEP_VOXELS: f32 = 2.0;
// Resolution: how much longer a step grows where little of what lies behind can still be seen.
const STEP_GROWS: f32 = 1.0;
// Resolution: how much cover one reading of the light serves, at the mean place of what it covers. That
// place may lie in a gap between two lobes, where the light is neither's: at 0.3 it draws a line along
// the nearer one's edge, at 0.05 none shows, for a tenth more readings of pictures (MEASURED).
const LIGHT_SERVES: f32 = 0.05;
// Resolution: behind so much cover no heap is told from the next.
const HEAPS_SHOW: f32 = 0.2;
// Resolution: over how much of a pattern of lumps its slope toward the sun is taken.
const SLOPE_OVER: f32 = 0.04;
// Resolution: less than this of a voxel's full value is nothing, and so is a step that covers less.
const NOTHING: vec3<f32> = vec3<f32>(0.012, 0.01, 0.002);
// Resolution: a bound for a loop that ends by itself: steps and skipped blocks along a box's diagonal.
const MOST_STEPS: i32 = 256;

@if(LOOK)
struct Cloud {
    // Its box: the unit axes, which may lean, and the way back.
    world_from_box: mat3x3<f32>,
    box_from_world: mat3x3<f32>,
    // The place that stays still while the cloud grows, and the world's metres to one of the box's.
    at: vec3<f32>,
    scale: f32,
    // The part of the box that holds anything, in the box's metres from `at`.
    low: vec3<f32>,
    // The film's frame, and how far on the way to the next.
    frame: f32,
    high: vec3<f32>,
    toward_next: f32,
    // The light a white face turned to its own +x, +y, +z gets, then to the other side of each, cd/m2.
    from_high: array<vec4<f32>, 3>,
    from_low: array<vec4<f32>, 3>,
    // Toward the sun, in the box's axes.
    sun: vec3<f32>,
    // This frame's box and the next one's, as shares of the film's largest.
    grown: f32,
    smoke: vec3<f32>,
    next_grown: f32,
    soil: vec3<f32>,
    // Per metre, at a voxel's full value.
    thickest: f32,
    // Fire as thick as 1 per metre sends this, cd/m2, and a voxel's full value stands for so much a metre.
    fire_cd_m2: f32,
    brightest: f32,
    // How much of the cloud is left, and how far it has worn away.
    left: f32,
    worn: f32,
    // How many times as long as usual a step may be, its smoke being thin.
    longer: f32,
}

// How the film lies in its pictures (its stamp) and what all clouds look like (assets/vfx/blast.ron).
@if(LOOK)
struct Film {
    voxels: vec3<f32>,
    across: f32,
    size: vec3<f32>,
    down: f32,
    foot: vec3<f32>,
    burning_down: f32,
    // Which of the pictures' sizes is read, and the blocks of a frame.
    blocks: vec3<f32>,
    level: f32,
    burning: f32,
    light_power: f32,
    lump_m: vec2<f32>,
    lump_depth: vec2<f32>,
    worn_depth: f32,
    fire_cover: f32,
    lump_shade: vec2<f32>,
    fire_lumps: vec2<f32>,
    fire_shade: vec2<f32>,
    soil_shows: vec2<f32>,
    cool: vec3<f32>,
    fine_rim: f32,
    warm: vec3<f32>,
    fine_core: f32,
    hot: vec3<f32>,
    fine_shade: f32,
    warm_at: vec2<f32>,
    hot_at: vec2<f32>,
    fine_repeats: vec2<f32>,
    fine_relief: f32,
    fine_fire: f32,
    thin_more: f32,
    fine_damped: f32,
}

@if(SHADE)
struct Shade {
    // A ball that takes the sun from what lies behind it: its middle, and the most it takes, 0..1.
    at: vec3<f32>,
    radius: f32,
    toward_sun: vec3<f32>,
    takes: f32,
    // How far behind it the ground may still lie, m.
    reach: f32,
}

@group(0) @binding(0) var<uniform> view: View;
@if(MULTISAMPLED)
@group(0) @binding(1) var depth: texture_depth_multisampled_2d;
@else
@group(0) @binding(1) var depth: texture_depth_2d;

@if(SHADE)
@group(1) @binding(0) var<uniform> thrown: Shade;
@if(LOOK)
@group(1) @binding(0) var<uniform> cloud: Cloud;
@if(LOOK)
@group(2) @binding(0) var<uniform> film: Film;
@if(LOOK)
@group(2) @binding(1) var thickness: texture_3d<f32>;
@if(LOOK)
@group(2) @binding(2) var glow: texture_3d<f32>;
@if(LOOK)
@group(2) @binding(3) var light_high: texture_3d<f32>;
@if(LOOK)
@group(2) @binding(4) var light_low: texture_3d<f32>;
@if(LOOK)
@group(2) @binding(5) var filled: texture_3d<f32>;
@if(LOOK)
@group(2) @binding(6) var heaps: texture_3d<f32>;
@if(LOOK)
@group(2) @binding(7) var even: sampler;
@if(LOOK)
@group(2) @binding(8) var round_and_round: sampler;

@if(LAY_OVER)
@group(1) @binding(0) var picture: texture_2d<f32>;
@if(LAY_OVER)
@group(1) @binding(1) var even: sampler;

struct Corner {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
}

// The distance along the view's axis of what the main pass drew at a pixel; the sky's is past all else.
fn solid_m(texel: vec2<i32>, sample: i32) -> f32 {
    let end = vec2<i32>(view.main_pass_viewport.zw) - 1;
    // The projection is infinite and reversed (src/near_blur.rs).
    return view.clip_from_view[3][2] / max(textureLoad(depth, min(texel, end), sample), 1e-7);
}

// How far along the view's axis one metre along `away` goes.
@if(!LAY_OVER)
fn ahead_of(away: vec3<f32>) -> f32 {
    return dot(away, -view.world_from_view[2].xyz);
}

// Corner `vertex` of a box from 0 to 1, two triangles a side. Its near sides are left out by the
// pipeline, so that the eye may stand inside; `mirrored` for axes that make a left hand.
@if(!LAY_OVER)
fn box_corner(vertex: u32, mirrored: bool) -> vec3<f32> {
    var sides = array<vec3<u32>, 12>(
        vec3<u32>(0, 2, 1), vec3<u32>(1, 2, 3), vec3<u32>(4, 5, 6), vec3<u32>(5, 7, 6),
        vec3<u32>(0, 1, 4), vec3<u32>(1, 5, 4), vec3<u32>(2, 6, 3), vec3<u32>(3, 6, 7),
        vec3<u32>(0, 4, 2), vec3<u32>(2, 4, 6), vec3<u32>(1, 3, 5), vec3<u32>(3, 7, 5),
    );
    let turn = vertex % 3;
    let corner = sides[vertex / 3][select(turn, 2 - turn, mirrored)];
    return vec3<f32>(f32(corner & 1), f32((corner >> 1) & 1), f32((corner >> 2) & 1));
}

@if(SHADE)
@vertex
fn shade_box(@builtin(vertex_index) vertex: u32) -> Corner {
    let sun = thrown.toward_sun;
    let side = normalize(cross(sun, select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), sun.y > 0.99)));
    let part = box_corner(vertex, false);
    let across = (part.xy * 2.0 - 1.0) * SHADE_REACHES * thrown.radius;
    let world = thrown.at + side * across.x + cross(sun, side) * across.y
        + sun * mix(-thrown.reach, thrown.radius, part.z);
    return Corner(view.clip_from_world * vec4<f32>(world, 1.0), world);
}

@if(SHADE)
@fragment
fn shade(in: Corner) -> @location(0) vec4<f32> {
    let away = normalize(in.world - view.world_position);
    let solid = view.world_position + away * solid_m(vec2<i32>(in.position.xy * SHRINK), 0) / ahead_of(away);
    let to_ball = thrown.at - solid;
    let behind = dot(to_ball, thrown.toward_sun);
    let off = length(to_ball - thrown.toward_sun * max(behind, 0.0)) / thrown.radius;
    if behind < -thrown.radius || behind > thrown.reach {
        discard;
    }
    // A soft ball: 1.9 leaves a seventh at what is called its radius.
    return vec4<f32>(vec3<f32>(0.0), thrown.takes * exp(-1.9 * off * off));
}

@if(LOOK)
@vertex
fn look_box(@builtin(vertex_index) vertex: u32) -> Corner {
    let part = box_corner(vertex, determinant(cloud.world_from_box) < 0.0);
    let world = cloud.at + cloud.world_from_box * mix(cloud.low, cloud.high, part) * cloud.scale;
    return Corner(view.clip_from_world * vec4<f32>(world, 1.0), world);
}

// Where a place of a frame, 0..1, lies in a picture of all frames.
@if(LOOK)
fn in_film(place: vec3<f32>, frame: f32, down: f32, voxels: vec3<f32>) -> vec3<f32> {
    let kept = clamp(place, 0.5 / voxels, 1.0 - 0.5 / voxels);
    let tile = vec2<f32>(frame % film.across, floor(frame / film.across));
    return vec3<f32>((tile + kept.xy) / vec2<f32>(film.across, down), kept.z);
}

struct Lit {
    // What a full cover of this cloud sends the eye, and the colour of its fire.
    cloud: vec3<f32>,
    fire: vec3<f32>,
}

@if(LOOK)
fn lit(at: vec3<f32>, frame: f32, grown: f32, smoke: vec3<f32>, soil: vec3<f32>) -> Lit {
    let place = in_film(at / (film.size * grown) + film.foot, frame, film.down,
        film.voxels * 0.5 / exp2(film.level));
    let high = textureSampleLevel(light_high, even, place, film.level);
    let low = textureSampleLevel(light_low, even, place, film.level);
    let a = pow(high.rgb, vec3<f32>(film.light_power));
    let b = pow(low.rgb, vec3<f32>(film.light_power));
    let reaching = a.x * cloud.from_high[0].rgb + a.y * cloud.from_high[1].rgb
        + a.z * cloud.from_high[2].rgb + b.x * cloud.from_low[0].rgb + b.y * cloud.from_low[1].rgb
        + b.z * cloud.from_low[2].rgb;
    let colour = mix(smoke, soil, smoothstep(film.soil_shows.x, film.soil_shows.y, high.a));
    let warmth = mix(film.cool, film.warm, smoothstep(film.warm_at.x, film.warm_at.y, low.a));
    return Lit(reaching * colour, mix(warmth, film.hot, smoothstep(film.hot_at.x, film.hot_at.y, low.a)));
}

@if(LOOK)
@fragment
fn look(in: Corner) -> @location(0) vec4<f32> {
    let eye = cloud.box_from_world * (view.world_position - cloud.at) / cloud.scale;
    let through = cloud.box_from_world * (in.world - cloud.at) / cloud.scale;
    // One step along `ray` is one of the box's metres measured in the world, also in a box that leans.
    let away = in.world - view.world_position;
    let ray = (through - eye) / (length(away) / cloud.scale);
    let a = (cloud.low - eye) / ray;
    let b = (cloud.high - eye) / ray;
    let near = min(a, b);
    let far = max(a, b);
    let ahead = ahead_of(normalize(away)) * cloud.scale;
    let lens = view.clip_from_view[3][2] / ahead;
    let start = max(max(near.x, max(near.y, near.z)), lens);
    let end = min(min(far.x, min(far.y, far.z)), solid_m(vec2<i32>(in.position.xy * SHRINK), 0) / ahead);
    if end <= start {
        discard;
    }

    let voxels = film.voxels / exp2(film.level);
    let burning = cloud.frame < film.burning;
    let step = film.size.x / voxels.x * cloud.grown * STEP_VOXELS * cloud.longer * select(1.0, 0.5, burning);
    // Four neighbours start a quarter of a step apart, and `lay_over` takes their mean.
    let quarter = vec2<i32>(in.position.xy) & vec2<i32>(1);
    let turn = f32((quarter.x ^ quarter.y) * 2 + quarter.y) * 0.25 + 0.125;
    // Half the pixels take their light from the next frame as time comes nearer to it.
    let of_next = fract(turn * 7.0) < cloud.toward_next;
    let light_frame = cloud.frame + select(0.0, 1.0, of_next);
    let light_grown = select(cloud.grown, cloud.next_grown, of_next);
    // Read here and not in the loop, where Mesa's software renderer (25.2.8), which draws the hosted pictures,
    // hands pixels at a triangle's edge a wrong smoke colour (MEASURED; every other value came right).
    let smoke_is = cloud.smoke;
    let soil_is = cloud.soil;

    // Heaps grow with the cloud. No finer than a step, or they would only be noise.
    let repeats = 1.0 / (film.lump_m.x + film.lump_m.y * cloud.grown);
    let heap_level = log2(max(step * repeats * f32(textureDimensions(heaps).x) * 0.7, 1.0));

    // The same look in blocks of the film, to step over the empty ones.
    let blocks_eye = (eye / (film.size * cloud.grown) + film.foot) * film.blocks;
    let blocks_ray = ray / (film.size * cloud.grown) * film.blocks;
    let blocks_past = 1.0 / select(blocks_ray, vec3<f32>(1e-6), abs(blocks_ray) < vec3<f32>(1e-6));
    let blocks_on = select(vec3<f32>(0.0), vec3<f32>(1.0), blocks_ray > vec3<f32>(0.0));
    let frame_blocks = vec3<f32>(cloud.frame % film.across, floor(cloud.frame / film.across), 0.0) * film.blocks;

    var seen = 1.0;
    var sent = vec3<f32>(0.0);
    var burnt = vec3<f32>(0.0);
    // Light owed for what was seen since it was last read: of the cloud and of its fire; and where that was.
    var owed = vec2<f32>(0.0);
    var part = vec4<f32>(0.0);
    var whole = vec4<f32>(0.0);
    // The last reading: how full, how much fire, how high a heap. An eye inside the cloud has none yet.
    var full_before = select(0.0, -1.0, start <= lens + 1e-4);
    var fire_before = 0.0;
    var heap_before = 0.5;
    var at_before = eye + ray * start;
    var t = start;
    var length_m = step * turn;
    for (var i = 0; i < MOST_STEPS && t < end && seen > SEEN_THROUGH; i++) {
        let block = clamp(floor(blocks_eye + blocks_ray * (t + 1e-3)), vec3<f32>(0.0), film.blocks - 1.0);
        if textureLoad(filled, vec3<i32>(frame_blocks + block), 0).r < 0.5 {
            let out = (block + blocks_on - blocks_eye) * blocks_past;
            t = max(min(out.x, min(out.y, out.z)), t) + 2e-3;
            at_before = eye + ray * t;
            full_before = 0.0;
            fire_before = 0.0;
            heap_before = 0.5;
            length_m = step * turn;
            continue;
        }
        let next = min(t + length_m, end);
        let here_m = next - t;
        t = next;
        length_m = step * (1.0 + STEP_GROWS * (1.0 - seen) * (1.0 - seen));

        let at = eye + ray * t;
        let place = at / (film.size * cloud.grown) + film.foot;
        let two = textureSampleLevel(
            thickness, even, in_film(place, cloud.frame, film.down, voxels), film.level).rg;
        // The film keeps roots, and what is blended is the smoke itself: blended roots hold less of it than the
        // mean of the two frames, and the cloud would thin and fill again from one frame to the next.
        var full = sqrt(mix(two.x * two.x, two.y * two.y, cloud.toward_next));
        var fire = 0.0;
        if burning {
            let glows = textureSampleLevel(
                glow, even, in_film(place, cloud.frame, film.burning_down, voxels), film.level).rg;
            fire = mix(glows.x * glows.x, glows.y * glows.y, cloud.toward_next) * cloud.brightest;
        }
        var heap = 0.5;
        if full < NOTHING.x && fire < NOTHING.y {
            full = 0.0;
            fire = 0.0;
        } else {
            if seen > HEAPS_SHOW {
                heap = textureSampleLevel(heaps, round_and_round, at * repeats, heap_level).r;
            }
            // Heaps eat into the thin rim first and leave the thick middle whole.
            full = max(full - (1.0 - heap) * (1.0 - full)
                * min(film.lump_depth.x, full * film.lump_depth.y + cloud.worn * film.worn_depth), 0.0);
            fire *= film.fire_lumps.x + film.fire_lumps.y * heap * heap;
        }
        if full_before < 0.0 {
            full_before = full;
            fire_before = fire;
            heap_before = heap;
        }

        // Between two readings the cloud is taken to run straight from the one to the other (after Engel
        // 2001), so it does not show where along a look the readings fall.
        let squares = full_before * full_before + full_before * full + full * full;
        let thicker = 1.0 + film.thin_more * (1.0 - 0.5 * (full_before + full));
        let smoke = squares / 3.0 * cloud.thickest * thicker * here_m;
        let flame = 0.5 * (fire_before + fire);
        let flames = flame * film.fire_cover * here_m;
        let covers = 1.0 - exp(-smoke - flames);
        if covers >= NOTHING.z {
            // Where in the step the look ends on average: early, if it is thick.
            let rises = clamp(1.0 - full_before / max(full, 1e-4), 0.0, 1.0);
            let middle = select(0.5, (full_before * full_before + 2.0 * full_before * full + 3.0 * full * full)
                / (4.0 * squares), squares > 1e-6);
            let ends = mix(at_before, at, middle * pow(1.0 + smoke + flames, -1.0 / (1.0 + 2.0 * rises)));
            let counts = seen * covers;
            let lump = 0.5 * (heap_before + heap);
            part += vec4<f32>(ends, 1.0) * counts;
            whole += vec4<f32>(ends, 1.0) * counts;
            owed += counts / (smoke + flames) * vec2<f32>(
                (film.lump_shade.x + film.lump_shade.y * lump) * smoke,
                (film.fire_shade.x + film.fire_shade.y * lump) * flames * sqrt(flame));
            seen *= 1.0 - covers;
            if part.w > LIGHT_SERVES {
                let light = lit(part.xyz / part.w, light_frame, light_grown, smoke_is, soil_is);
                sent += owed.x * light.cloud;
                burnt += owed.y * light.fire;
                owed = vec2<f32>(0.0);
                part = vec4<f32>(0.0);
            }
        }
        at_before = at;
        full_before = full;
        fire_before = fire;
        heap_before = heap;
    }
    if part.w >= NOTHING.z {
        let light = lit(part.xyz / part.w, light_frame, light_grown, smoke_is, soil_is);
        sent += owed.x * light.cloud;
        burnt += owed.y * light.fire;
    }
    // A look that ended early ends in a whole cloud, without a line where it ended.
    let left = select(max(seen - SEEN_THROUGH, 0.0) * 1.5, seen, seen > 3.0 * SEEN_THROUGH);
    sent *= (1.0 - left) / max(1.0 - seen, 1e-4);
    seen = left;

    // Lumps finer than a step, placed once at the mean depth of what is seen, and lit from the sun's side.
    let middle = whole.xyz / max(whole.w, 1e-4);
    let line = normalize(away);
    let runs = max(length(dpdx(middle)), length(dpdy(middle)))
        / max(length(middle - eye) * max(length(dpdx(line)), length(dpdy(line))), 1e-5);
    if whole.w < NOTHING.z {
        discard;
    }
    let faces = 1.0 / (1.0 + film.fine_damped * runs * runs);
    let fine = middle * repeats;
    let coarse = textureSample(heaps, round_and_round, fine * film.fine_repeats.x).r;
    let finest = textureSample(heaps, round_and_round, fine * film.fine_repeats.y).r;
    let sunward = textureSample(heaps, round_and_round, fine * film.fine_repeats.x + cloud.sun * SLOPE_OVER).r;
    // From -1 in a gap between lumps to 1 on one, and as far on the side away from the sun and toward it.
    let bump = (coarse + finest - 1.0) * faces;
    let relief = (coarse - sunward) * faces;
    let cover = 1.0 - seen;
    let bumped = clamp(cover * (1.0 + bump * (film.fine_rim + film.fine_core * seen)), 0.0, 1.0);
    let rougher = bumped / max(cover, 1e-4);
    // Thin haze has no surface to shape.
    sent *= rougher * (1.0 + cover * cover * (film.fine_shade * bump + film.fine_relief * relief));
    burnt *= cloud.fire_cd_m2 * (1.0 + film.fine_fire * bump);
    return vec4<f32>((sent + burnt) * view.exposure, bumped) * cloud.left;
}

@if(LAY_OVER)
@vertex
fn everywhere(@builtin(vertex_index) vertex: u32) -> @builtin(position) vec4<f32> {
    return vec4<f32>(f32(vertex & 1) * 4.0 - 1.0, f32(vertex >> 1) * 4.0 - 1.0, 1.0, 1.0);
}

// How many samples of depth a pixel holds.
@if(LAY_OVER && MULTISAMPLED)
fn samples() -> i32 { return i32(textureNumSamples(depth)); }
@if(LAY_OVER && !MULTISAMPLED)
fn samples() -> i32 { return 1; }

@if(LAY_OVER)
@fragment
fn lay_over(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    // Four places of the picture round this pixel, each the mean of the two by two about it, which
    // holds all four starts of `look`.
    let drawn = ceil(view.main_pass_viewport.zw / SHRINK);
    let centre = position.xy / SHRINK - 1.0;
    let corner = floor(centre);
    let part = centre - corner;
    var near: array<vec4<f32>, 4>;
    var there: vec4<f32>;
    for (var k = 0; k < 4; k++) {
        let place = clamp(corner + vec2<f32>(f32(k & 1), f32(k >> 1)) + 1.0, vec2<f32>(1.0), drawn - 1.0);
        near[k] = textureSampleLevel(
            picture, even, place / vec2<f32>(textureDimensions(picture)), 0.0);
        there[k] = solid_m(vec2<i32>(place * SHRINK), 0);
    }
    if near[0].a + near[1].a + near[2].a + near[3].a + near[0].r + near[1].r + near[2].r + near[3].r <= 0.0 {
        discard;
    }
    let share = vec4<f32>((1.0 - part.x) * (1.0 - part.y), part.x * (1.0 - part.y),
        (1.0 - part.x) * part.y, part.x * part.y);
    // At an edge, the place whose depth is this pixel's counts; a pixel on the edge itself holds
    // samples of both sides, and gets the mean of what each would.
    var sum = vec4<f32>(0.0);
    for (var s = 0; s < samples(); s++) {
        let here = solid_m(vec2<i32>(position.xy), s);
        let weight = share / (0.02 + abs(there - here) / here);
        sum += (near[0] * weight.x + near[1] * weight.y + near[2] * weight.z + near[3] * weight.w)
            / (weight.x + weight.y + weight.z + weight.w);
    }
    return sum / f32(samples());
}
