import super::construction_bindings::surface;
import super::noise::{HASH_MIX, HASH_X, HASH_Z};

// Where a roof has been mended: in some of the places of one size that it is parted into, whole courses of them, ragged
// to either side as its shingles end. By the place on the roof and its construction's number alone.

// Four numbers in [0, 1] for each whole place.
fn told(place: vec2<u32>) -> vec4<f32> {
    var hash = (place.x * HASH_X) ^ (place.y * HASH_Z);
    hash = (hash ^ (hash >> 15u)) * HASH_MIX;
    hash = (hash ^ (hash >> 13u)) * HASH_X;
    return unpack4x8unorm(hash ^ (hash >> 16u));
}

// The share of a pixel, `footprint` m wide, `at` a place on a roof, m along it and down, that is new: of the
// construction `number`, in courses `course_m` high.
fn mended_at(at: vec2<f32>, number: u32, course_m: f32, footprint: f32) -> f32 {
    let courses = at.y / course_m;
    // Each course goes whole to the place its middle lies in.
    let middle = vec2(at.x, (floor(courses) + 0.5) * course_m);
    let place = floor(middle / surface.mend_every_m);
    let own = told(vec2<u32>(vec2<i32>(place)) + number * vec2(1009u, 9176u));
    if own.x >= surface.mend_share {
        return 0.0;
    }
    let size = surface.mend_every_m * mix(vec2(surface.mend_least), vec2(1.0), own.yz);
    let corner = (surface.mend_every_m - size) * vec2(own.w, own.x / surface.mend_share);
    let within = middle - place * surface.mend_every_m - corner;
    if within.y < 0.0 || within.y > size.y {
        return 0.0;
    }
    let ends = surface.mend_ragged_m * told(vec2(number, u32(i32(floor(courses))))).xy;
    let inside_m = min(within.x - ends.x, size.x - ends.y - within.x);
    return saturate(inside_m / max(footprint, 1e-4) + 0.5);
}
