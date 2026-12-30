import constants::MATERIAL_BIND_GROUP;

// The record's fields as one volume (`src/damage_cam/pen_cam/fields.rs`, `FieldsMaterial`), drawn on
// the back faces of a box about every field's reach, whatever stands in front. A pixel takes the
// strongest band the fields' summed intensity (`intensity`) reaches on the visible part of its eye
// ray: the greatest sum the search finds (`peak`) over each field's stretch (`stretch`: its ball out
// to its front or its longest reach, the nearer, and a cap's cone), clipped to past the camera's near
// plane, the cut's kept side and short of the nearest solid surface in the view's own depth
// (`visible`), in that band's colour at that band's opacity, each band's edge fading over one
// pixel's change in `log2` of the peak held to a window about its threshold (`strongest`), times the
// fade. How far the ray runs in a band never counts.
//
// The bands (design doc §5, "Potency colour"; `potency::Band`): a point's intensity is the sum of
// every field's there (`intensity`), a field's `e w m / r²`, `e` the emission its strength `S`
// gives, `w` its law's weight along the point's direction (`law`) and `m` the share its depth
// picture lights at the point (`picture_at`), where the point lies on its support (from its inner
// edge to its half-angle off its axis) and within its front, and nothing elsewhere. Knockout at
// and above `bands.y` (`T_mid`), reduced from `bands.x` (`T_floor`) up to it, nothing below. No
// lane the bands are read from carries a display gain.
//
// The depth pictures (`picture::Picture`, `picture::Pictures`; `pen_cam_picture.wesl` renders
// them): field `f`'s, the reach (record m) from its origin to the struck tank's hard bodies along
// each direction of its support, on the cube about its axis (`face_of`), each face cropped to the
// support at the field's pitch and placed in `pictures`, loaded unfiltered: each of the four
// texels about a direction tests the point against its own reach, within
// `REACH_TOLERANCE_DIAGONALS` texel diagonals (`√2` pitches) times the point's distance past it
// and never past the farthest of the four, and the results are weighted bilinearly (`picture_at`;
// `Picture::lit` is the same read). The record wins: a field whose recorded directions all ended
// at its origin has no face and a longest reach of zero, and lights nothing, at its origin
// included (`field_at`).
//
// Output: straight `rgb, a`.

import bevy_pbr::render::{forward_io::{Vertex, decompress_vertex}, mesh_functions, mesh_view_bindings::view};
import bevy_pbr::render::mesh_view_bindings as view_bindings;
import bevy_pbr::render::view_transformations::{frag_coord_to_ndc, position_ndc_to_world};
import bevy_pbr::prepass::utils::prepass_depth;

struct FieldsParams {
    // x: the floor threshold `T_floor`, y: the mid threshold `T_mid` (HP points per m²).
    bands: vec4<f32>,
    // rgb: the knockout band's colour; w: its opacity.
    knockout: vec4<f32>,
    // rgb: the reduced band's colour; w: its opacity.
    reduced: vec4<f32>,
    // x: how far (octaves) about its threshold a band's edge can fade; y: the fade; z: the fields
    // drawn; w: cut by `plane` (1).
    volume: vec4<f32>,
    // The cut: xyz the plane's unit normal toward the discarded side (world), w normal · a point on
    // it.
    plane: vec4<f32>,
    // `FIELDS` fields of `PRINT_LANES` lanes: origin (world) and half-angle (rad); unit axis
    // (world) and how far its front has run (m), negative before it is thrown; the picture's `u`
    // (world, unit) and the support's inner edge (rad, 0 on a cap and the sphere); the picture's
    // `v` (world, unit) and its pitch (rad a texel); the emission its strength `S` gives
    // (`S / Ω`, HP points per sr, world), the world's metres per record metre, and the longest
    // reach (m); its law (`law`): the kind of its terms, their two numbers and its strata `N`; and
    // the picture's six faces, two lanes each: the crop's tangent corner `x0, y1` and its size
    // (texels), and its place in `pictures` (texels).
    prints: array<vec4<f32>, 144>,
}

// `fields::FIELDS` and the lanes a field takes.
const FIELDS: i32 = 8;
const PRINT_LANES: i32 = 18;
// `fields::VOLUME_STEPS`, the equal steps each field's stretch is searched in;
// `fields::VOLUME_REFINE`, the golden-section steps about the best sample (`peak`); and
// `fields::GOLDEN`, the golden section's ratio.
const VOLUME_STEPS: i32 = 64;
const VOLUME_REFINE: i32 = 8;
const GOLDEN: f32 = 0.618034;
// `picture::REACH_TOLERANCE_DIAGONALS`, how far past its own reach a texel counts a point: that
// many texel diagonals (`√2` pitches) times the point's distance.
const REACH_TOLERANCE_DIAGONALS: f32 = 2.0;
const HALF_PI: f32 = 1.57079633;
const SQRT_2: f32 = 1.41421356;

@group(MATERIAL_BIND_GROUP) @binding(0) var<uniform> drawn: FieldsParams;
@group(MATERIAL_BIND_GROUP) @binding(1) var pictures: texture_2d<f32>;

struct VolumeVertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) world_position: vec4<f32>,
}

@vertex
fn vertex(vertex_in: Vertex) -> VolumeVertexOutput {
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    var out: VolumeVertexOutput;
    let world_from_local = mesh_functions::get_world_from_local(vertex_in.instance_index);
    out.world_position = mesh_functions::mesh_position_local_to_world(world_from_local, vec4(vertex.position, 1.0));
    out.position = view.clip_from_world * vec4(out.world_position.xyz, 1.0);
    return out;
}

// The eye depth of the nearest solid surface the view itself has drawn at a pixel (m;
// `src/scene_depth.rs`), 0 where none is or the view keeps no depth.
fn view_surface(position: vec4<f32>) -> f32 {
    // Reversed: the nearest is the greatest, and nothing is 0.
    var nearest = 0.0;
@if(DEPTH_PREPASS) {
    nearest = prepass_depth(position, 0u);
@if(MULTISAMPLED) {
    let samples = textureNumSamples(view_bindings::depth_prepass_texture);
    for (var sample = 1u; sample < samples; sample += 1u) {
        nearest = max(nearest, prepass_depth(position, sample));
    }
}
}
    if nearest <= 0.0 {
        return 0.0;
    }
    let ndc = vec3(frag_coord_to_ndc(position).xy, nearest);
    return eye_depth(position_ndc_to_world(ndc));
}

fn orthographic() -> bool {
    return view.clip_from_view[3][3] == 1.0;
}

// The eye depth of world point `p` (m): its distance from the eye in a perspective view, its
// distance along the camera's forward from the camera's plane in an orthographic one.
fn eye_depth(p: vec3<f32>) -> f32 {
    if orthographic() {
        return dot(p - view.world_position, -normalize(view.world_from_view[2].xyz));
    }
    return length(p - view.world_position);
}

// The unit direction of the eye ray through world point `p`, away from the eye: an orthographic
// view's rays are parallel, along its forward. A point `s` nearer the eye on that ray than `p` is
// `p - eye_ray(p) * s`, at eye depth `eye_depth(p) - s`.
fn eye_ray(p: vec3<f32>) -> vec3<f32> {
    if orthographic() {
        return -normalize(view.world_from_view[2].xyz);
    }
    return normalize(p - view.world_position);
}

// A direction on the cube about a field's axis: its face (`picture::FRAMES`) and its tangent there.
struct OnFace {
    face: i32,
    t: vec2<f32>,
}

// The face unit `local` (across `u` and `v`, along the axis) lies on, and its tangent there:
// `picture::face_of`.
fn face_of(local: vec3<f32>) -> OnFace {
    let a = abs(local);
    if a.z >= a.x && a.z >= a.y {
        if local.z >= 0.0 {
            return OnFace(0, vec2(local.x, -local.y) / a.z);
        }
        return OnFace(1, vec2(local.x, local.y) / a.z);
    }
    if a.x >= a.y {
        if local.x >= 0.0 {
            return OnFace(2, vec2(local.z, local.y) / a.x);
        }
        return OnFace(3, vec2(-local.z, local.y) / a.x);
    }
    if local.y >= 0.0 {
        return OnFace(4, vec2(local.x, local.z) / a.y);
    }
    return OnFace(5, vec2(local.x, -local.z) / a.y);
}

// The share (0..1) of field `f` lit along unit direction `dir` (world) at `r` world m from its
// origin, `scale` world m per record m: on the direction's face of the field's picture
// (`face_of`), each of the four texels about it in the face's crop, which the clamp holds inside
// the crop, lights where `r` lies within its own reach, and the four are weighted bilinearly. A
// texel's reach counts out to its tolerance past it (`REACH_TOLERANCE_DIAGONALS` texel diagonals
// times `r`, never past the farthest of the four). A reach is compared per texel and never
// interpolated, so a shadow's depth is a texel's own: across a silhouette a point behind the
// blocker, past the tolerance, gets the open texels' share alone, the same at every depth out to
// the wall. An empty face lights nothing. `Picture::lit`.
fn picture_at(f: i32, dir: vec3<f32>, r: f32, scale: f32) -> f32 {
    let base = PRINT_LANES * f;
    let frame_v = drawn.prints[base + 3];
    let local = vec3(
        dot(dir, drawn.prints[base + 2].xyz),
        dot(dir, frame_v.xyz),
        dot(dir, drawn.prints[base + 1].xyz),
    );
    let on = face_of(local);
    let crop = drawn.prints[base + 6 + 2 * on.face];
    let place = drawn.prints[base + 7 + 2 * on.face].xy;
    if crop.z < 2.0 || crop.w < 2.0 {
        return 0.0;
    }
    let pitch = frame_v.w;
    let g = vec2(on.t.x - crop.x, crop.y - on.t.y) / pitch - 0.5;
    let low = clamp(floor(g), vec2(0.0), crop.zw - 2.0);
    let t = clamp(g - low, vec2(0.0), vec2(1.0));
    let at = vec2<i32>(place + low);
    let t00 = textureLoad(pictures, at, 0).x;
    let t10 = textureLoad(pictures, at + vec2(1, 0), 0).x;
    let t01 = textureLoad(pictures, at + vec2(0, 1), 0).x;
    let t11 = textureLoad(pictures, at + vec2(1, 1), 0).x;
    let reach = vec4(t00, t10, t01, t11) * scale;
    let farthest = max(max(reach.x, reach.y), max(reach.z, reach.w));
    let tolerance = REACH_TOLERANCE_DIAGONALS * SQRT_2 * pitch * r;
    let met = min(vec4(farthest), reach + vec4(tolerance));
    let lit = select(vec4(0.0), vec4(1.0), vec4(r) <= met);
    return mix(mix(lit.x, lit.y, t.x), mix(lit.z, lit.w, t.x), t.y);
}

// The ball's cap's share of the emission inside depth `t`, `λ²` `l2`: `1 − μ D³`,
// `D² = 1 − λ² t(2 − t)`, held at zero past the rim. `fields::cap_share`.
fn cap_share(l2: f32, t: f32) -> f32 {
    let d = sqrt(max(1.0 - l2 * (t * (2.0 - t)), 0.0));
    return 1.0 - (1.0 - t) * (d * d * d);
}

// `(g, D)` of the ball over the whole sphere at depth `t`, ratio `lambda`, `c = 1 − λ²`:
// `D = √(c + λ²μ²)`, `g = λμ + D`, behind the plate `c / (D − λμ)`.
fn sphere_reach(lambda: f32, c: f32, t: f32) -> vec2<f32> {
    let mu = 1.0 - t;
    let d = sqrt(c + lambda * mu * (lambda * mu));
    if mu >= 0.0 {
        return vec2(lambda * mu + d, d);
    }
    return vec2(c / (d - lambda * mu), d);
}

// The ball's share over the whole sphere between depths `a ≤ b`, ratio `lambda` below 1:
// `(b − a)(g_a + g_b)²(g_a² + g_b² + 2c) / (16(D_a + D_b))` (`sphere_reach`). `fields::sphere_share`.
fn sphere_share(lambda: f32, a: f32, b: f32) -> f32 {
    let c = (1.0 - lambda) * (1.0 + lambda);
    let at_a = sphere_reach(lambda, c, a);
    let at_b = sphere_reach(lambda, c, b);
    let sum = at_a.x + at_b.x;
    return (b - a) * (sum * sum) * (at_a.x * at_a.x + at_b.x * at_b.x + 2.0 * c)
        / (16.0 * (at_a.y + at_b.y));
}

// Field `f`'s law's weight along unit direction `dir` (world), its terms in lane 5 (x the kind: 1
// the ball's cap, `λ²` and depth `w` in y and z; 2 the ball over the whole sphere, `λ` in y; 3 the
// ring's band, its depths in y and z; w the strata `N`): at depth `t = ½|dir − axis|²` held to the
// support, the law's weight averaged over the window one stratum wide about `t`,
// `(t_hi − t_lo)/2 · share(a, b)/(b − a)`; the band's ½ throughout. At a stratum's centre it is the
// record's `f_k`. The caller tests the support. `fields::law`.
fn law(f: i32, dir: vec3<f32>) -> f32 {
    let base = PRINT_LANES * f;
    let terms = drawn.prints[base + 5];
    let kind = i32(terms.x + 0.5);
    if (kind < 1 || kind > 3) || terms.w < 1.0 {
        return 0.0;
    }
    if kind == 3 {
        return 0.5;
    }
    let hi = select(2.0, terms.z, kind == 1);
    let off = dir - drawn.prints[base + 1].xyz;
    let t = clamp(0.5 * dot(off, off), 0.0, hi);
    let half = 0.5 * hi / terms.w;
    let a = max(t - half, 0.0);
    let b = min(t + half, hi);
    if b <= a {
        return 0.0;
    }
    var share = sphere_share(terms.y, a, b);
    if kind == 1 {
        share = cap_share(terms.y, b) - cap_share(terms.y, a);
    }
    return 0.5 * hi * share / (b - a);
}

// Field `f`'s intensity at world point `p` (HP points per m²): `e w m / r²` on its support and
// within its front, `w` its law's weight along `p`'s direction (`law`) and `m` the share its
// picture lights at `p` (`picture_at`), 0 elsewhere, past its longest reach included; at its
// origin, once thrown, unbounded, unless the record ended every direction of it there (its longest
// reach zero): the record wins.
fn field_at(f: i32, p: vec3<f32>) -> f32 {
    let base = PRINT_LANES * f;
    let at = drawn.prints[base];
    let along = drawn.prints[base + 1];
    let scale = drawn.prints[base + 4];
    let d = p - at.xyz;
    let r = length(d);
    if r < 1e-5 {
        return select(0.0, 1e30, along.w > 0.0 && scale.z > 0.0);
    }
    if r > min(along.w, scale.z) {
        return 0.0;
    }
    let dir = d / r;
    let c = clamp(dot(dir, along.xyz), -1.0, 1.0);
    if c > cos(drawn.prints[base + 2].w) || c < cos(at.w) {
        return 0.0;
    }
    return picture_at(f, dir, r, scale.y) * law(f, dir) * scale.x / (r * r);
}

// The fields' summed intensity at world point `p` (HP points per m²): doses add, so the bands
// classify the sum. `fields::intensity`.
fn intensity(p: vec3<f32>) -> f32 {
    var sum = 0.0;
    for (var f = 0; f < FIELDS; f = f + 1) {
        if f32(f) >= drawn.volume.z {
            break;
        }
        sum = sum + field_at(f, p);
    }
    return sum;
}

// A band's edge one pixel wide: `smoothstep` over `width` centred on `edge`, `potency::soft_step`.
fn soft_step(edge: f32, width: f32, x: f32) -> f32 {
    let half = 0.5 * max(width, 1e-6);
    return smoothstep(edge - half, edge + half, x);
}

// Field `f`'s stretch of the line `eye + dir t` (`dir` unit, `t` of either sign: `visible` holds
// the ray's one front bound): inside its ball out to its front or its longest reach, the nearer,
// and for a cap no wider than a hemisphere inside its cone too; empty (x ≥ y) where the line
// misses it. `fields::stretch`.
fn stretch(f: i32, eye: vec3<f32>, dir: vec3<f32>) -> vec2<f32> {
    let base = PRINT_LANES * f;
    let at = drawn.prints[base];
    let along = drawn.prints[base + 1];
    let none = vec2(1.0, 0.0);
    let radius = min(along.w, drawn.prints[base + 4].z);
    if radius <= 0.0 {
        return none;
    }
    let oc = eye - at.xyz;
    let b = dot(oc, dir);
    let h = b * b - (dot(oc, oc) - radius * radius);
    if h <= 0.0 {
        return none;
    }
    var lo = -b - sqrt(h);
    var hi = -b + sqrt(h);
    if at.w < HALF_PI && drawn.prints[base + 2].w <= 0.0 {
        let cos_half = cos(at.w);
        let cos2 = cos_half * cos_half;
        let dv = dot(dir, along.xyz);
        let ov = dot(oc, along.xyz);
        // The cone's own nappe: `ov + t dv ≥ 0`.
        if abs(dv) > 1e-6 {
            let t0 = -ov / dv;
            if dv > 0.0 {
                lo = max(lo, t0);
            } else {
                hi = min(hi, t0);
            }
        } else if ov < 0.0 {
            return none;
        }
        // Inside the double cone: `qa t² + qb t + qc ≥ 0`.
        let qa = dv * dv - cos2;
        let qb = 2.0 * (dv * ov - cos2 * b);
        let qc = ov * ov - cos2 * dot(oc, oc);
        let disc = qb * qb - 4.0 * qa * qc;
        if abs(qa) < 1e-7 {
            if abs(qb) > 1e-12 {
                let t1 = -qc / qb;
                if qb > 0.0 {
                    lo = max(lo, t1);
                } else {
                    hi = min(hi, t1);
                }
            } else if qc < 0.0 {
                return none;
            }
        } else if qa < 0.0 {
            if disc <= 0.0 {
                return none;
            }
            let root = sqrt(disc);
            let t1 = (-qb + root) / (2.0 * qa);
            let t2 = (-qb - root) / (2.0 * qa);
            lo = max(lo, min(t1, t2));
            hi = min(hi, max(t1, t2));
        } else if disc > 0.0 {
            let root = sqrt(disc);
            if dv > 0.0 {
                lo = max(lo, (-qb + root) / (2.0 * qa));
            } else {
                hi = min(hi, (-qb - root) / (2.0 * qa));
            }
        }
    }
    return vec2(lo, hi);
}

// The depths `t` of `seen` (x, y) where `g0 + gd t ≤ 0`, one side of a plane the ray crosses at
// `t = -g0 / gd`; empty (x ≥ y) where none is, the ray parallel to the plane on its far side.
// `fields::kept`.
fn kept(seen: vec2<f32>, g0: f32, gd: f32) -> vec2<f32> {
    if abs(gd) < 1e-8 {
        return select(seen, vec2(1.0, 0.0), g0 > 0.0);
    }
    if gd > 0.0 {
        return vec2(seen.x, min(seen.y, -g0 / gd));
    }
    return vec2(max(seen.x, -g0 / gd), seen.y);
}

// The stretch of the eye ray `eye + dir t` (`dir` unit, `t` the eye depth) a volume fragment at
// `position` (its builtin) can show, empty (x ≥ y) where none: past the camera's near plane, where clip
// `z ≤ w` (Bevy's reversed depth, in a perspective view and an orthographic one alike: clip `z`
// is `w` on the near plane and exceeds it on the plane's eye side), the ray's one front bound, so
// an orthographic view with a negative near keeps depths behind its camera's plane; on the cut's
// kept side (`volume.w = 1`: `plane · x ≤ w`); and short of the pixel's nearest solid surface in the
// view's own depth (`view_surface`), whose 0 holds none. Both planes' sides are affine in `t`.
// `fields::visible`.
fn visible(eye: vec3<f32>, dir: vec3<f32>, position: vec4<f32>) -> vec2<f32> {
    let clip_eye = view.clip_from_world * vec4(eye, 1.0);
    let clip_dir = view.clip_from_world * vec4(dir, 0.0);
    var seen = kept(vec2(-1e30, 1e30), clip_eye.z - clip_eye.w, clip_dir.z - clip_dir.w);
    let surface = view_surface(position);
    if surface > 0.0 {
        seen.y = min(seen.y, surface);
    }
    if drawn.volume.w > 0.5 {
        seen = kept(seen, dot(drawn.plane.xyz, eye) - drawn.plane.w, dot(drawn.plane.xyz, dir));
    }
    return seen;
}

// The greatest summed intensity (`intensity`) the search finds on the eye ray through `exit`, a
// point where it leaves the box about the fields, at the fragment's `position`: over each field's stretch
// (`stretch`) within the ray's visible stretch (`visible`). Each field's point nearest its origin
// first, then its stretch in `VOLUME_STEPS` equal steps however short the clips leave it, ends
// included, then `VOLUME_REFINE` golden-section steps about the best sample, one of its stretch's
// steps either side; it stops once the sum is past the mid's window, where the colour no longer
// changes. A sample reads the sum where it lies, so the search never overstates the sum; a lit or
// supported interval narrower than a step can fall between samples (design doc §5, "Potency
// colour"). `fields::peak`.
fn peak(exit: vec3<f32>, position: vec4<f32>) -> f32 {
    // Depths along the ray are eye depths: `eye + dir t` lies at eye depth `t`.
    let dir = eye_ray(exit);
    let eye = exit - dir * eye_depth(exit);
    let seen = visible(eye, dir, position);
    let done = drawn.bands.y * exp2(drawn.volume.x);
    var best = 0.0;
    var at = 0.0;
    var span = 0.0;
    // Each field's stretch (empty, `lo ≥ hi`, where the ray misses it) and its point nearest its
    // origin.
    var lo = array<f32, 8>(1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0);
    var hi = array<f32, 8>(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for (var f = 0; f < FIELDS; f = f + 1) {
        if f32(f) >= drawn.volume.z {
            break;
        }
        let s = stretch(f, eye, dir);
        let a = max(s.x, seen.x);
        let b = min(s.y, seen.y);
        if a >= b {
            continue;
        }
        lo[f] = a;
        hi[f] = b;
        let t = clamp(dot(drawn.prints[PRINT_LANES * f].xyz - eye, dir), a, b);
        let here = intensity(eye + dir * t);
        if here > best {
            best = here;
            at = t;
            span = (b - a) / f32(VOLUME_STEPS);
            if best >= done {
                return best;
            }
        }
    }
    for (var f = 0; f < FIELDS; f = f + 1) {
        if lo[f] >= hi[f] {
            continue;
        }
        let step = (hi[f] - lo[f]) / f32(VOLUME_STEPS);
        for (var k = 0; k <= VOLUME_STEPS; k = k + 1) {
            let t = lo[f] + f32(k) * step;
            let here = intensity(eye + dir * t);
            if here > best {
                best = here;
                at = t;
                span = step;
                if best >= done {
                    return best;
                }
            }
        }
    }
    if best <= 0.0 {
        return best;
    }
    var left = max(at - span, seen.x);
    var right = min(at + span, seen.y);
    var x1 = right - GOLDEN * (right - left);
    var x2 = left + GOLDEN * (right - left);
    var i1 = intensity(eye + dir * x1);
    var i2 = intensity(eye + dir * x2);
    for (var j = 0; j < VOLUME_REFINE; j = j + 1) {
        if i1 < i2 {
            left = x1;
            x1 = x2;
            i1 = i2;
            x2 = left + GOLDEN * (right - left);
            i2 = intensity(eye + dir * x2);
        } else {
            right = x2;
            x2 = x1;
            i2 = i1;
            x1 = right - GOLDEN * (right - left);
            i1 = intensity(eye + dir * x1);
        }
    }
    return max(best, max(i1, i2));
}

// The volume's colour at a pixel whose eye ray peaks at summed intensity `top` (`peak`),
// premultiplied (rgb, a): its strongest band's colour (`knockout`, `reduced`: rgb) at that band's
// opacity (w). Each band's presence rises across its threshold over one pixel's change in its
// held level (`soft_step`): `log2` of the peak held to `volume.x` octaves about the threshold, so
// nothing past the window changes the colour, and a level that leaves the window within a pixel
// fades over less than a pixel (design doc §5, "Potency colour"); a ray's length in a band never
// counts. `fields::strongest`. Called in uniform control flow: it takes derivatives.
fn strongest(top: f32) -> vec4<f32> {
    let level = log2(max(top, drawn.bands.x / 4096.0));
    let low_at = log2(drawn.bands.x);
    let high_at = log2(drawn.bands.y);
    let held_low = clamp(level, low_at - drawn.volume.x, low_at + drawn.volume.x);
    let held_high = clamp(level, high_at - drawn.volume.x, high_at + drawn.volume.x);
    // The knockout band's presence is never above the floor's: its window lies wholly above.
    let low = soft_step(low_at, fwidth(held_low), held_low);
    let high = soft_step(high_at, fwidth(held_high), held_high);
    let knockout = drawn.knockout.w * high;
    let reduced = drawn.reduced.w * (low - high);
    return vec4(drawn.knockout.rgb * knockout + drawn.reduced.rgb * reduced, knockout + reduced);
}

@fragment
fn fragment(in: VolumeVertexOutput) -> @location(0) vec4<f32> {
    let colour = strongest(peak(in.world_position.xyz, in.position));
    if colour.a <= 0.0 {
        discard;
    }
    return vec4(colour.rgb / colour.a, clamp(colour.a * drawn.volume.y, 0.0, 1.0));
}
