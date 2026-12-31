// The nearest sharp edge of a tank's part and the plate a triangle belongs to, from the table the tank build
// made of its triangles (`scripts/tank/edges.py` says how it lies; `src/tank_surface/edges.rs` binds it).

import constants::MATERIAL_BIND_GROUP;

// The plates, the rows, the entries and the edges of the kind's file, one after another, and behind them its
// cells and places (`tank_places.wesl`).
@group(MATERIAL_BIND_GROUP) @binding(109) var<storage, read> kind_table: array<vec4<u32>>;

// Where one primitive's part of the table lies.
struct Edges {
    // The corner its edges are counted from in its mesh's own frame, and one step, m.
    corner: vec3<f32>,
    step: f32,
    // Its first row, entry 0 and its mesh's first edge, each counted in its own size from the table's start.
    row: u32,
    entry: u32,
    edge: u32,
    // How often a hand or a boot is on the part, 0..1.
    handled: f32,
}

// A plate of the tank, whatever meshes it was modelled in (`scripts/tank/plates.py`).
struct Plate {
    // The lowest and the highest it reaches, m.
    low: f32,
    high: f32,
    // Its own tone, −1..1.
    tone: f32,
    // Its surface, m², below 0 on a fitting: a bolt, a hinge, a grip.
    size: f32,
}

// A triangle's row: its first entry and how many more, and its plate.
fn row_of(part: Edges, triangle: u32) -> vec2<u32> {
    let row = part.row + triangle;
    let two = kind_table[row >> 1u];
    return select(two.xy, two.zw, (row & 1u) == 1u);
}

// The plate a triangle's `row` names. The table measures it from the origin of the mesh, which lies `foot`
// over that of the frame its heights are asked in.
fn plate_of(row: vec2<u32>, foot: f32) -> Plate {
    let plate = bitcast<vec4<f32>>(kind_table[row.y]);
    return Plate(plate.x + foot, plate.y + foot, plate.z, plate.w);
}

// How far a list answers, m (`REACH_M` in `scripts/tank/edges.py`).
const REACH: f32 = 0.025;

// Metres from `at`, in its mesh's own frame on the triangle of `row`, to the nearest sharp edge of its part;
// `REACH` where none is as near. The mesh's metres are the part's: the exporter refuses a scaled
// node (`L1.AUTHORED_SCALE`).
fn to_edge(part: Edges, row: vec2<u32>, at: vec3<f32>) -> f32 {
    let list = row.x;
    let first = part.entry + (list & 0x00ffffffu);
    let place = at - part.corner;
    var nearest = REACH * REACH;
    // Eight entries to a read, and most lists hold fewer.
    var read = 0xffffffffu;
    var eight = vec4<u32>(0u);
    for (var entry = first; entry < first + (list >> 24u); entry++) {
        if entry >> 3u != read {
            read = entry >> 3u;
            eight = kind_table[read];
        }
        let two = eight[(entry >> 1u) & 3u];
        let edge = kind_table[part.edge + ((two >> (16u * (entry & 1u))) & 0xffffu)];
        let start = vec3<f32>(vec3(edge.x & 0xffffu, edge.x >> 16u, edge.y & 0xffffu)) * part.step;
        let end = vec3<f32>(vec3(edge.y >> 16u, edge.z & 0xffffu, edge.z >> 16u)) * part.step;
        let along = end - start;
        let off = place - start;
        let gap = off - along * saturate(dot(off, along) * bitcast<f32>(edge.w));
        nearest = min(nearest, dot(gap, gap));
    }
    return sqrt(nearest);
}
