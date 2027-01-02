//! How a tree's wood is dealt out as it breaks, on a stem whose every chunk draws a box.

use bevy::mesh::VertexAttributeValues;

use super::super::tests::{limbed, packs, triangles};
use super::*;
use crate::construction::fracture::Material;
use crate::construction::schema;
use crate::construction::tests::{resolved, shipped_kinds};

/// Fixture: the box each chunk of [`stem`] draws, from its low corner to its high one.
pub(in crate::construction::view) const DRAWN: [[Vec3; 2]; 5] = [
    [Vec3::new(-0.6, 0.0, -0.6), Vec3::new(0.0, 2.0, 0.6)],
    [Vec3::new(0.0, 0.0, -0.6), Vec3::new(0.6, 2.0, 0.6)],
    [Vec3::new(-0.6, 2.0, -0.6), Vec3::new(0.6, 4.2, 0.0)],
    [Vec3::new(-0.6, 2.0, 0.0), Vec3::new(0.6, 4.2, 0.6)],
    [Vec3::new(0.5, 2.75, -0.25), Vec3::new(1.6, 3.25, 0.25)],
];

/// Fixture: a trunk a metre square in two lengths of 2 m, the lower parted at x 0 and the upper at z 0,
/// and a bough out of the upper one's side, in bark that stands off the solid all round ([`DRAWN`]), open at
/// each limb's foot and tip, with one kite on the bough.
fn authored() -> Authored {
    authored_in(0.0, "dug_in_mud")
}

/// Fixture: a kind and what its bake makes its view file of.
struct Authored {
    kind: ConstructionKind,
    /// The kind's own text.
    construction: String,
    dressing: String,
    drawn: Drawn,
    cuts: Vec<ElementCut>,
}

impl Authored {
    fn baked(&self) -> Result<Vec<u8>, String> {
        let Self {
            dressing, drawn, ..
        } = self;
        // The gaps are fixture data: the bake measures a shipped kind's.
        let gaps_m = [0.25, 0.5];
        let construction = &self.construction;
        bake(
            dressing,
            drawn,
            &gaps_m,
            &self.cuts,
            construction,
            &self.kind,
        )
    }

    /// Its dressing in the shapes of `view`.
    fn worn(&self, view: &[u8]) -> Result<Dressing, String> {
        let (asset, layout) = (&self.kind.asset, &self.kind.layout);
        let files = Files {
            dressing: &self.dressing,
            shapes: Some(view),
            halves: None,
        };
        Dressing::resolve(files, &self.construction, asset, layout, ShapeFile::Baked)
    }

    /// The kind, dressed.
    fn dressed(mut self) -> ConstructionKind {
        let view = self.baked().expect("a sound cut");
        self.kind.dressing = self.worn(&view).expect("a sound dressing").into();
        self.kind
    }
}

/// Fixture: that tree with its foot at height `foot`, m, held to the ground by `hold`.
fn authored_in(foot: f32, hold: &str) -> Authored {
    let substance = "GreenSoftBroadleaf";
    let solids: [(u16, Vec3, Vec3); 5] = [
        (0, Vec3::new(-0.5, foot, -0.5), Vec3::new(0.0, 2.0, 0.5)),
        (0, Vec3::new(0.0, foot, -0.5), Vec3::new(0.5, 2.0, 0.5)),
        (1, Vec3::new(-0.5, 2.0, -0.5), Vec3::new(0.5, 4.0, 0.0)),
        (1, Vec3::new(-0.5, 2.0, 0.0), Vec3::new(0.5, 4.0, 0.5)),
        (2, Vec3::new(0.5, 2.8, -0.2), Vec3::new(1.5, 3.2, 0.2)),
    ];
    let hull = |lo: Vec3, hi: Vec3| -> Vec<[f32; 3]> {
        (0..8)
            .map(|k| Vec3::select(BVec3::new(k & 1 > 0, k & 2 > 0, k & 4 > 0), hi, lo).to_array())
            .collect()
    };
    let elements = [
        ("trunk.0", 0, Vec3::Y, 0..2),
        ("trunk.1", 0, Vec3::Y, 2..4),
        ("bough.0", 1, Vec3::X, 4..5),
    ]
    .map(|(name, component, grain, chunks)| {
        let own = &solids[chunks.clone()];
        let lo = own.iter().fold(Vec3::INFINITY, |lo, solid| lo.min(solid.1));
        let hi = (own.iter()).fold(Vec3::NEG_INFINITY, |hi, solid| hi.max(solid.2));
        schema::Element {
            name: name.into(),
            part: "limb".into(),
            component,
            material: 0,
            surface_frame: SurfaceFrame::Grain(grain.to_array()),
            hull: hull(lo, hi),
            run: [1.0, 0.0],
            chunks: [chunks.start as u32, chunks.end as u32],
        }
    });
    let chunks = solids.map(|(element, lo, hi)| {
        let frame = elements[usize::from(element)].surface_frame;
        let volume_m3 = (hi - lo).element_product();
        schema::Chunk {
            element,
            material: 0,
            hull: hull(lo, hi),
            volume_m3,
            mass_kg: Material::shipped(substance, frame).density * volume_m3,
            centroid: lo.midpoint(hi).to_array(),
        }
    });
    let (seam, union) = (schema::Bond::Seam, schema::Bond::Attached(1));
    let joints = [
        (
            0,
            1,
            2.0 - foot,
            Vec3::new(0.0, 1.0 + foot / 2.0, 0.0),
            Vec3::X,
            seam,
        ),
        (0, 2, 0.25, Vec3::new(-0.25, 2.0, -0.25), Vec3::Y, seam),
        (0, 3, 0.25, Vec3::new(-0.25, 2.0, 0.25), Vec3::Y, seam),
        (1, 2, 0.25, Vec3::new(0.25, 2.0, -0.25), Vec3::Y, seam),
        (1, 3, 0.25, Vec3::new(0.25, 2.0, 0.25), Vec3::Y, seam),
        (2, 3, 2.0, Vec3::new(0.0, 3.0, 0.0), Vec3::Z, seam),
        (2, 4, 0.08, Vec3::new(0.5, 3.0, -0.1), Vec3::X, union),
        (3, 4, 0.08, Vec3::new(0.5, 3.0, 0.1), Vec3::X, union),
    ]
    .map(|(a, b, area_m2, centroid, normal, bond)| schema::Joint {
        a,
        b,
        area_m2,
        centroid: centroid.to_array(),
        normal: normal.to_array(),
        bond,
    });
    let anchors = [(0, -0.25), (1, 0.25)].map(|(chunk, x)| schema::Anchor {
        chunk,
        attachment: 0,
        area_m2: 0.5,
        centroid: [x, foot, 0.0],
    });
    let asset = ConstructionAsset {
        id: "stem_fixture".into(),
        format: schema::Revision,
        foundation_y_m: foot,
        materials: vec![substance.into()],
        attachments: vec![hold.into(), "soft_broadleaf_union".into()],
        components: vec!["trunk".into(), "bough".into()],
        elements: elements.into(),
        chunks: chunks.into(),
        joints: joints.into(),
        anchors: anchors.into(),
    };
    let construction = ron::ser::to_string(&asset).expect("a construction's text");
    let kind = resolved("stem_fixture", &construction).expect("a sound construction");
    let trunk = |half: f32| {
        let trunk = tube(Vec3::Y * foot, Vec3::Y, 4.2 - foot, half);
        ("trunk".to_owned(), trunk)
    };
    let bough = tube(Vec3::new(0.5, 3.0, 0.0), Vec3::X, 1.1, 0.25);
    let kite = drawn::Kite {
        limb: "bough".into(),
        base: [1.0, 3.0, 0.0],
        corners: [
            [1.0, 3.0, 0.0],
            [1.3, 3.0, 0.0],
            [1.3, 3.2, 0.0],
            [1.0, 3.2, 0.0],
        ],
        uv: [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
        shades: [1.0; 4],
    };
    let drawn = Drawn {
        near: [trunk(0.6), ("bough".to_owned(), bough)].into(),
        far: vec![[trunk(0.5)].into(), [trunk(0.4)].into()],
        kites: vec![kite],
    };
    let cuts = [
        vec![[-0.25, 1.0, 0.0], [0.25, 1.0, 0.0]],
        vec![[0.0, 3.0, -0.25], [0.0, 3.0, 0.25]],
        vec![[1.0, 3.0, 0.0]],
    ]
    .map(|sites| ElementCut {
        stretch: 1.0,
        sites,
    });
    let crown = limbed("\"trunk\": Cut, \"bough\": Cut", true);
    Authored {
        kind,
        construction,
        dressing: format!("(coats: [], crown: {crown})"),
        drawn,
        cuts: cuts.into(),
    }
}

/// Fixture: a limb's drawn wood: a square tube `half` wide to each side of the line `length` long from
/// `from` along the axis `along`, open at both ends, each side with corners of its own and a metre of bark
/// for a metre of limb.
fn tube(from: Vec3, along: Vec3, length: f32, half: f32) -> Patch {
    let (u, v) = along.any_orthonormal_pair();
    let mut patch = Patch::default();
    for (side, n) in [u, v, -u, -v].into_iter().enumerate() {
        let right = along.cross(n);
        for (across, up) in [(-half, 0.0), (half, 0.0), (half, length), (-half, length)] {
            let at = from + n * half + right * across + along * up;
            (patch.corners).push((at.to_array(), n.to_array(), [across, -up]));
        }
        let [a, b, c, d] = [0, 1, 2, 3].map(|k| 4 * side as u32 + k);
        patch.triangles.extend([[a, b, c], [a, c, d]]);
    }
    patch
}

/// Fixture: the trunk and its bough, dressed ([`authored`]).
pub(in crate::construction::view) fn stem() -> ConstructionKind {
    authored().dressed()
}

/// How far a splinter of `kind`'s trunk may reach along the grain past the plane its lengths meet on, m.
pub(in crate::construction::view) fn tear_m(kind: &ConstructionKind) -> f32 {
    let tear = Field::of_limb(&kind.asset.materials[0], Vec3::Y).expect("wood tears");
    tear.amplitude_m
}

/// Fixture: how `kind`, a tree, was cut.
fn cut_of(kind: &ConstructionKind) -> &Cut {
    &kind.dressing().limbs().expect("a tree").wood.cut
}

/// THE PIECES OF A TREE ARE THE TREE, CUT: however it breaks, its pieces share out its bark, laid as it
/// lay, and its wood, and each is closed by bare wood lit from outside, so a stump keeps its share, both
/// sides of a break fit, and no player looks into a tree or through it. Each chunk draws its own box
/// ([`DRAWN`]), give or take a tear along the grain where the trunk's lengths meet. Areas and volumes are
/// those of the boxes, less the sides two of them share. Mutants: a triangle left whole to one chunk; a
/// wall drawn by both its chunks, by neither, or lit from within; a limb's foot left open; cells that
/// leave a gap or overlap where two lengths meet; bark cut along another line than the wood under it.
#[test]
fn the_pieces_of_a_tree_are_its_wood_cut_and_closed() {
    // Splinters end in faces as thin as rounding, m²: what a sum over a piece may be off by.
    const ROUNDING_M2: f32 = 1e-3;
    let kind = stem();
    let tear = tear_m(&kind);
    let origin = Vec3::new(0.7, 1.1, -0.4);
    // The ways it breaks: the chunks of each piece.
    let breaks: [&[&[u16]]; 4] = [
        &[&[0, 1, 2, 3, 4]],
        &[&[0], &[1], &[2], &[3], &[4]],
        &[&[1, 0], &[2, 3, 4]],
        &[&[2, 0], &[3, 1], &[4]],
    ];
    for pieces in breaks {
        let (mut bark, mut bare, mut volume) = (0.0, 0.0, 0.0);
        for &chunks in pieces {
            let mesh = piece_mesh(&kind, chunks, origin);
            let (shown, tags) = (packs(&mesh, 0), packs(&mesh, 1));
            let (
                Some(VertexAttributeValues::Float32x3(normals)),
                Some(VertexAttributeValues::Float32x2(uvs)),
                Some(Indices::U32(indices)),
            ) = (
                mesh.attribute(Mesh::ATTRIBUTE_NORMAL),
                mesh.attribute(Mesh::ATTRIBUTE_UV_0),
                mesh.indices(),
            )
            else {
                panic!("normals, places in the pictures and u32 indices");
            };
            let (mut open, mut lit) = (Vec3::ZERO, 0.0);
            let mut drawn = 0.0;
            for (corners, face) in triangles(&mesh).iter().zip(indices.as_chunks::<3>().0) {
                let face = face.map(|v| v as usize);
                if shown[face[0]] == Shown::Twig.code() {
                    continue;
                }
                let corners = corners.map(|at| at + origin);
                let [a, b, c] = corners;
                let area = (b - a).cross(c - a) / 2.0;
                open += area;
                volume += a.dot(area) / 3.0;
                let barked = shown[face[0]] == Shown::Bark.code();
                *(if barked { &mut bark } else { &mut bare }) += area.length();
                drawn += area.length();
                let normal = face.map(|v| Vec3::from_array(normals[v]));
                lit += normal
                    .iter()
                    .map(|n| area.dot(*n))
                    .fold(f32::INFINITY, f32::min);
                let chunk = usize::from(chunks[tags[face[0]] as usize - 1]);
                let [mut lo, mut hi] = DRAWN[chunk];
                match chunk {
                    0 | 1 => hi.y += tear,
                    2 | 3 => lo.y -= tear,
                    _ => {} // The bough is one length.
                }
                for (at, v) in corners.into_iter().zip(face) {
                    assert!(
                        at.distance(at.clamp(lo, hi)) < 1e-5,
                        "{chunks:?}: chunk {chunk} draws {at}"
                    );
                    // The bark's picture runs up each limb from its foot.
                    let up = if chunk == 4 { at.x - 0.5 } else { at.y };
                    assert!(
                        !barked || (uvs[v][1] + up).abs() < 1e-5,
                        "{chunks:?}: the bark at {at} lies at {:?}",
                        uvs[v]
                    );
                }
            }
            assert!(open.length() < ROUNDING_M2, "{chunks:?}: open by {open} m²");
            assert!(
                (drawn - lit).abs() < ROUNDING_M2,
                "{chunks:?}: {drawn} m² drawn, {lit} m² lit from outside"
            );
        }
        let boxes = DRAWN.map(|[lo, hi]| (hi - lo).element_product());
        for (what, drawn, whole) in [
            ("bark", bark, 22.36),
            ("wood", volume, boxes.iter().sum::<f32>()),
        ] {
            assert!(
                (drawn - whole).abs() < ROUNDING_M2,
                "{pieces:?}: {what} {drawn}, not {whole}"
            );
        }
        assert!(
            pieces.len() > 1 || (bare - 3.38).abs() < ROUNDING_M2,
            "the lids alone are bare on a whole tree, not {bare} m²"
        );
    }
}

/// A TRUNK BROKEN ACROSS ITS GRAIN ENDS IN SPLINTERS, bark and all: the line its bark ends in between
/// two lengths wanders a fair part of a tear to either side of the plane their solids meet on. Mutant:
/// the plane itself, which draws a break as if sawn.
#[test]
fn a_trunk_broken_across_its_grain_ends_in_splinters() {
    let kind = stem();
    let tear = tear_m(&kind);
    let ends: Vec<f32> = [(0, 2), (0, 3), (1, 2), (1, 3)]
        .into_iter()
        .flat_map(|(below, above)| cut_of(&kind).rims(below, above))
        .flat_map(|((p, q), _)| [p.y, q.y])
        .collect();
    let plane = DRAWN[0][1].y;
    for side in [-1.0, 1.0] {
        let farthest = (ends.iter().map(|y| side * (y - plane))).fold(0.0, f32::max);
        assert!(
            (tear / 4.0..=tear).contains(&farthest),
            "the longest splinter to side {side} reaches {farthest} m of {tear}"
        );
    }
}

/// A TREE TORN OUT OF THE GROUND SHOWS BROKEN ROOTS, A POLE THE FOOT IT WAS SAWN TO, AND A STUMP THAT STAYED
/// IN IT ITS WHOLE FOOT: what a root plate holds ends in a tear that stays under the ground and is closed by
/// bare wood; what soil holds, and what still stands, ends flat, as it is drawn. A player sees the last on a
/// slope, where the tear would show in the air. Mutants: the flat end kept, the tear left open, one that
/// reaches above the ground, a dug-in foot torn, a stump on its own tear, that tear drawn inside a stump.
#[test]
fn a_rooted_trunk_ends_in_broken_roots() {
    // Fixture: shallower than two tears of the shipped wood, so that the depth is what holds this one.
    const FOOT_M: f32 = -0.4;
    for (hold, torn) in [("broadleaf_root_plate", true), ("dug_in_mud", false)] {
        let kind = authored_in(FOOT_M, hold).dressed();
        let mut stump = Shape::intact(&kind.layout);
        stump.fate[2..].fill(Fate::Fallen);
        for (what, mesh, torn) in [
            ("torn out", piece_mesh(&kind, &[0, 1], Vec3::ZERO), torn),
            (
                "standing",
                broken_mesh(&kind, &stump, &mut Sections::default()),
                false,
            ),
        ] {
            let shown = packs(&mesh, 0);
            let Some(Indices::U32(indices)) = mesh.indices() else {
                panic!("u32 indices");
            };
            let (mut open, mut low, mut high) = (Vec3::ZERO, f32::INFINITY, f32::NEG_INFINITY);
            for (corners, face) in triangles(&mesh).iter().zip(indices.as_chunks::<3>().0) {
                let [a, b, c] = *corners;
                open += (b - a).cross(c - a) / 2.0;
                // The bare wood of the lower length's other end lies a tear about 2 m up.
                if shown[face[0] as usize] != Shown::Bark.code() && a.y < 1.0 {
                    low = low.min(a.y.min(b.y).min(c.y));
                    high = high.max(a.y.max(b.y).max(c.y));
                }
            }
            let foot = format!("{hold}, {what}: its foot runs from {low} to {high} m");
            assert!(open.length() < 1e-3, "{hold}, {what}: open by {open} m²");
            assert!(low > FOOT_M - 1e-4 && high < 1e-4, "{foot}");
            assert_eq!(high - low > -FOOT_M / 2.0, torn, "{foot}");
            assert!(torn || low < FOOT_M + 1e-4, "{foot}");
        }
    }
}

/// A SCRAP OF BARK STAYS BARK: a flat shell of a limb's bark, as two limbs that grow into each other
/// leave between them, bounds no wood. Mutant: closed as wood is, it wears its own back as a lid, and a
/// crown's material, which draws both sides of a triangle, shows that pale in the bark.
#[test]
fn a_scrap_of_bark_draws_no_wood() {
    let mut stem = authored();
    let trunk = stem.drawn.near.get_mut("trunk").expect("a trunk");
    // Off the trunk's side, where nothing else is drawn.
    let z = DRAWN[0][1].z + 0.1;
    let first = trunk.corners.len() as u32;
    let scrap = [(-0.5, 0.5), (-0.3, 0.5), (-0.3, 0.9)];
    (trunk.corners).extend(scrap.map(|(x, y)| ([x, y, z], [0.0, 0.0, 1.0], [x, -y])));
    trunk.triangles.push([first, first + 1, first + 2]);
    let kind = stem.dressed();
    let mesh = piece_mesh(&kind, &[0], Vec3::ZERO);
    let shown = packs(&mesh, 0);
    let Some(Indices::U32(indices)) = mesh.indices() else {
        panic!("u32 indices");
    };
    let mut drawn = 0.0;
    for (corners, face) in triangles(&mesh).iter().zip(indices.as_chunks::<3>().0) {
        if corners.iter().all(|at| at.z == z) {
            let [a, b, c] = *corners;
            drawn += (b - a).cross(c - a).length() / 2.0;
            assert_eq!(
                shown[face[0] as usize],
                Shown::Bark.code(),
                "at {corners:?}"
            );
        }
    }
    assert!((drawn - 0.04).abs() < 1e-5, "{drawn} m² of it");
}

/// NO SHIPPED TREE DRAWS WOOD OUTSIDE ITS BARK, OR LEAVES A GAP IN IT, HOWEVER IT BREAKS: every wall
/// covers what its outline bounds and nothing past it. Mutant: the shells of a limb, a trunk's and that
/// of a knob standing in it, closed as one, whose outlines cross and fill beyond themselves.
#[test]
fn every_wall_of_a_shipped_tree_fills_its_outline() {
    let mut walls = 0;
    for kind in shipped_kinds() {
        let Some(limbs) = kind.dressing().limbs() else {
            continue; // It is drawn in hulls.
        };
        for wall in &limbs.wood.cut.walls {
            let places: Vec<Vec3> = wall.outline.iter().map(|&(at, _)| at).collect();
            let from = places[0];
            let bounded: Vec3 = (places.iter().zip(places.iter().cycle().skip(1)))
                .map(|(&p, &q)| (p - from).cross(q - from) / 2.0)
                .sum();
            let filled: f32 = (wall.triangles.iter())
                .map(|corners| corners.map(|v| places[v]))
                .map(|[a, b, c]| (b - a).cross(c - a).length() / 2.0)
                .sum();
            let bounded = bounded.dot(wall.normal);
            assert!(
                (bounded - filled).abs() < 1e-4,
                "{}: the wall of chunks {:?} at {from} bounds {bounded} m² and fills {filled} m²",
                kind.asset.id,
                wall.chunks
            );
            walls += 1;
        }
    }
    assert!(walls > 0, "premise: a tree is shipped");
}

/// WOOD THAT WOULD HANG IN THE AIR, OR GO WITH THE WRONG CHUNK, ONCE THE TREE BREAKS IS REFUSED BY THE
/// BAKE, by its limb's name: a limb the construction does not have, one cut about other sites than its
/// chunks', a thin one that grows from nothing, one with shades, and one along two grains. So is a limb whose
/// lengths meet along their grain: no cut across the grain parts them, so nothing there tears.
#[test]
fn wood_the_construction_does_not_hold_is_refused() {
    let refused = |fault: &dyn Fn(&mut Authored), words: &[&str]| {
        let mut stem = authored();
        fault(&mut stem);
        let worn = stem.baked().and_then(|view| stem.worn(&view));
        let error = worn.expect_err("wood held by nothing");
        for word in words {
            assert!(error.contains(word), "{word}: {error}");
        }
    };
    refused(
        &|stem| {
            stem.dressing = stem.dressing.replace("\"trunk\"", "\"stake\"");
            let trunk = stem.drawn.near.remove("trunk").expect("a trunk");
            stem.drawn.near.insert("stake".into(), trunk);
        },
        &["\"stake\"", "no component"],
    );
    refused(
        &|stem| stem.cuts[1].sites.truncate(1),
        &["\"trunk\"", "length 1 is cut about 1 sites"],
    );
    refused(
        &|stem| stem.cuts[1].sites[1][2] = 0.75,
        &["\"trunk\"", "length 1 is cut about 2 sites"],
    );
    refused(
        &|stem| stem.cuts[0].sites.reverse(),
        &["\"trunk\"", "length 0 is cut about 2 sites"],
    );
    refused(
        &|stem| {
            let adrift = "\"bough\": Hung((9.0, 3.0, 0.0))";
            stem.dressing = stem.dressing.replace("\"bough\": Cut", adrift);
        },
        &["\"bough\"", "lies in no chunk"],
    );
    refused(
        &|stem| {
            let trunk = stem.drawn.near.get_mut("trunk").expect("a trunk");
            trunk.shades = vec![0.5; trunk.corners.len()];
        },
        &["\"trunk\": held: it has shades"],
    );
    refused(
        &|stem| {
            let trunk = stem.drawn.near.get_mut("trunk").expect("a trunk");
            trunk.skies = vec![0.5; trunk.corners.len()];
        },
        &["\"trunk\": held: it has shades"],
    );
    let across = SurfaceFrame::Grain([0.0, 0.0, 1.0]);
    refused(
        &|stem| stem.kind.asset.elements[0].surface_frame = across,
        &["\"trunk\": held: its component lies along more grains than one"],
    );
    refused(
        &|stem| (stem.kind.asset.elements[..2].iter_mut()).for_each(|e| e.surface_frame = across),
        &["\"trunk\": held: its length 0 meets the next along their grain"],
    );
    refused(
        &|stem| stem.kind.layout.joints.clear(),
        &["\"trunk\"", "no joint holds its length 0"],
    );
    refused(
        &|stem| *stem = authored_in(0.0, "broadleaf_root_plate"),
        &["\"trunk\": held: it roots and its wood ends on the ground"],
    );
}

/// A CUT IS OF THE FILES IT SHIPS WITH, OR THE KIND IS REFUSED ON LOAD, by its view file and what mends it:
/// one made for another text of the construction, of other drawn wood, of wood that tears another way or that
/// held by no roots, one left out, and one for a kind whose every part goes whole. Mutants: any one source left
/// out of the hash, which breaks a changed tree along its old chunks or its old splinters; a file with no cut
/// taken for a tree that never breaks.
#[test]
fn a_cut_of_other_sources_is_refused() {
    let stem = authored();
    let view = stem.baked().expect("a sound cut");
    stem.worn(&view).expect("the cut of its own sources");
    let sound = drawn::View::read(&view).expect("a view file");
    let (changed, whole) = ("its sources have changed", "no part break with its solid");
    let moved = Authored {
        construction: format!("{} ", stem.construction),
        ..authored()
    };
    let mut thicker = authored();
    thicker.drawn.near.insert(
        "trunk".into(),
        tube(Vec3::ZERO, Vec3::Y, 4.2, DRAWN[1][1].x + 0.01),
    );
    let tear = |stem: &Authored| {
        let near = [("trunk", &stem.drawn.near["trunk"], HeldBy::Cut)];
        let sheaths = Sheath::all(&near, &stem.kind.asset, &stem.kind.layout).expect("a trunk");
        sheaths[0].tear
    };
    // Its text left as it was: the tear reads the relief list too, which that does not hold.
    let mut torn = authored();
    for length in &mut torn.kind.asset.elements[..2] {
        length.surface_frame = SurfaceFrame::Grain([0.0, 1.0, 0.1]);
    }
    assert_ne!(tear(&torn), tear(&stem), "premise: it tears another way");
    let mut rooted = authored();
    rooted.kind.asset.attachments[0] = "broadleaf_root_plate".into();
    let mut hung = authored();
    hung.dressing = (hung.dressing).replace("Cut", "Hung((-0.25, 1.0, 0.0))");
    for (stem, pieces, words) in [
        (moved, &sound.pieces, changed),
        (thicker, &sound.pieces, changed),
        (torn, &sound.pieces, changed),
        (rooted, &sound.pieces, changed),
        (stem, &None, "it holds no cut"),
        (hung, &sound.pieces, whole),
    ] {
        let view = drawn::View {
            near: stem.drawn.near.clone(),
            pieces: pieces.clone(),
            ..sound.clone()
        };
        let error = stem.worn(&view.write()).expect_err("another cut");
        let named = error.starts_with("stem_fixture.view.glb: cut: ");
        let mended = error.ends_with(super::super::super::BAKE_AGAIN);
        assert!(named && mended && error.contains(words), "{words}: {error}");
    }
}

/// A CHUNK THAT ONLY HOLDS THIN LIMBS SHOWS NO HOLE: a fence shot through its web wears no material of its
/// own for a hole nothing draws. Mutant: a table for every chunk with a hole. Fixture: the stem, all its
/// limbs hung from one chunk.
#[test]
fn a_chunk_that_draws_no_wood_shows_no_hole() {
    let mut stem = authored();
    stem.dressing = (stem.dressing).replace("Cut", "Hung((-0.25, 1.0, 0.0))");
    let kind = stem.dressed();
    let mut holes = vec![Vec::new(); kind.layout.chunks.len()];
    holes[0] = vec![Hole {
        from: [-250, 0, 0],
        way: [i16::MAX, 0, 0],
        long: 500,
        front: 60,
        back: 60,
        speed: 0,
        burst: false,
    }];
    let whole = Shape::intact(&kind.layout);
    assert_eq!(hole_table(&kind, &whole, &holes), None);
}

/// A HOLE IN A TREE OPENS IN ITS BARK, WHICH STANDS OFF THE HULL THE ROUND WAS CUT IN: a round's hole and
/// a burst's reach out to where the chunk's drawn wood ends, a blind end inside stays, and the
/// planes the hole's wall is drawn within lie there too, on the standing tree and on a fallen piece: that
/// of the trunk's torn end at its longest splinter. Toward a chunk drawn with it, across a wall neither
/// draws, it has no plane to be seen through, and that chunk's holes follow its own, so a round's channel
/// runs on.
/// Mutants: the hull's own planes and ends, which leave whole bark over a hole in the wood under it; every
/// plane on the standing tree, through whose holes the eye sees the inside of its bark; its own holes
/// alone, whose channel ends in lit wood where the next chunk begins.
#[test]
fn a_hole_in_a_tree_opens_in_its_bark() {
    let kind = stem();
    let hole = |from, way: [i16; 3], long, back, burst| Hole {
        from,
        way: way.map(|part| part * i16::MAX),
        long,
        front: 60,
        back,
        speed: 0,
        burst,
    };
    // Millimetres from the chunk's centroid (−0.25, 1, 0) to its hull's sides at x −0.5 and z ±0.5, to
    // the cut at x 0, and to a round at rest inside. The first goes on through the chunk past the cut,
    // whose centroid is (0.25, 1, 0). A round's goes on past a face by its radius, 6 cm.
    let mut holes = vec![Vec::new(); kind.layout.chunks.len()];
    holes[0] = vec![
        hole([-250, 0, 100], [1, 0, 0], 500, 60, false),
        hole([-250, 0, 0], [1, 0, 0], 300, 0, false),
        hole([0, 0, 500], [0, 0, -1], 1000, 60, true),
    ];
    holes[1] = vec![hole([-250, 0, 100], [1, 0, 0], 500, 60, false)];
    let ends = [
        [Vec3::new(-0.6, 1.0, 0.1), Vec3::new(0.06, 1.0, 0.1)],
        [Vec3::new(-0.6, 1.0, 0.0), Vec3::new(-0.2, 1.0, 0.0)],
        [Vec3::new(-0.25, 1.0, 0.6), Vec3::new(-0.25, 1.0, -0.6)],
        [Vec3::new(-0.06, 1.0, 0.1), Vec3::new(0.6, 1.0, 0.1)],
    ];
    let [lo, hi] = DRAWN[0];
    let origin = Vec3::new(0.7, 1.1, -0.4);
    let whole = Shape::intact(&kind.layout);
    // The chunk's neighbours stand along the cut at x 0 and on the trunk's torn end.
    let beside = [Vec3::X, Vec3::Y];
    for (table, origin, hidden, ends) in [
        (
            hole_table(&kind, &whole, &holes),
            Vec3::ZERO,
            &beside[..],
            &ends[..],
        ),
        (
            piece_hole_table(&kind, &[0], &holes, origin),
            origin,
            &[],
            &ends[..3],
        ),
    ] {
        let table = table.expect("a chunk with holes");
        let [first, count, sides] = [table[0].x, table[0].y, table[0].z].map(|n| n as usize);
        assert_eq!(count, ends.len());
        let cut = &table[first + super::super::laid(&kind, 0, origin).len()..];
        let (records, planes) = cut[..3 * count + sides].split_at(3 * count);
        for (records, [start, end]) in records.chunks(3).zip(ends) {
            let at = records[0].truncate() + origin;
            let to = at + records[1].truncate() * records[1].w;
            assert!(at.abs_diff_eq(*start, 1e-5), "{at}, not {start}");
            assert!(to.abs_diff_eq(*end, 1e-5), "{to}, not {end}");
        }
        assert_eq!(planes.len(), 6 - hidden.len(), "a box's, less those hidden");
        for plane in planes {
            let n = plane.truncate();
            let hidden = hidden.iter().any(|side| n.dot(*side) > 0.5);
            assert!(!hidden, "{plane} opens on a chunk drawn with it");
            let farthest = n.dot(Vec3::select(n.cmpgt(Vec3::ZERO), hi, lo) - origin);
            let splinter = if n.y > 0.5 { tear_m(&kind) } else { 0.0 };
            assert!(
                (-1e-5..=splinter + 1e-5).contains(&(plane.w - farthest)),
                "{plane}, not {farthest}"
            );
        }
    }
}

/// A CRACK SHOWS ON THE BARK: its strips run where the wall between its two chunks meets the drawn
/// wood, up both sides of the trunk to where its length ends in splinters, and neither over a lid nor
/// along the cut to the next length. The bark here lies along a line that two facets of that cut part on.
/// Mutants: strips along the hull's edges, which the bark hides; a strip lost where a rounding puts the
/// bark past such a line, so that the cut and not the bark bounds the wall there.
#[test]
fn a_crack_runs_along_the_bark() {
    let kind = stem();
    let mut lengths = [0.0; 2];
    for ((p, q), out) in cut_of(&kind).rims(1, 0) {
        let side = Vec3::Z * p.z.signum();
        assert!(out.abs_diff_eq(side, 1e-5), "{out}, not {side}");
        for at in [p, q] {
            assert!((at.dot(side) - 0.6).abs() < 1e-5 && at.x.abs() < 1e-5);
        }
        lengths[usize::from(p.z > 0.0)] += p.distance(q);
    }
    assert!(
        lengths
            .iter()
            .all(|length: &f32| (length - 2.0).abs() <= tear_m(&kind)),
        "{lengths:?}, not the lower length's 2 m a side, give or take a tear"
    );
}
