use std::path::Path;

use super::*;
use crate::construction::tests::assert_bond_kinds;
use crate::construction::{
    Drawing, Spec, asset_path, bake, bake_to, baked, compute_pool, dressing_path, form, fracture,
    view_path,
};
use overmatch::construction::schema::substance_density;

/// The fixture's own file, as a refusal names it.
const PATH: &str = "tools/constructions/fixture.tree.ron";

/// FIXTURE DATA: a trunk with a bend and its foot in the ground, a fork of two arms, a bent limb on the
/// trunk's side, and a twig too thin to be solid on one arm. The colours carry `Taste`: the game's own reader
/// parses them, and it takes no `Fixture`.
pub(in crate::construction) const TREE: &str = r#"(
    id: "fixture",
    drawn_sha256: "the shapes' hash",
    foundation_y_m: -0.2,
    foundation_attachment: "broadleaf_root_plate",
    material: "GreenSoftBroadleaf",
    union: "soft_broadleaf_union",
    solid_from_m: (0.15, Fixture("fixture")),
    cut: (size_m: (0.2, Fixture("fixture")), stretch: (6.0, Fixture("fixture"))),
    bark: "fixture/bark",
    bark_foot_srgb: ((0.4, 0.35, 0.3), Taste("a test's bark")),
    bark_top_srgb: ((0.5, 0.45, 0.4), Taste("a test's bark")),
    twigs: "fixture/twigs",
    twig_srgb: ((0.3, 0.25, 0.2), Taste("a test's twigs")),
    limbs: [
        (name: "trunk", on: Ground, rings: [
            ((0.0, -0.2, 0.0), 0.3), ((0.1, 2.2, 0.0), 0.25), ((0.1, 3.2, 0.2), 0.22),
        ]),
        (name: "left", on: End("trunk"), rings: [
            ((0.0, 3.2, 0.2), 0.15), ((-0.7, 4.8, 0.2), 0.12), ((-1.0, 6.2, 0.3), 0.06),
        ]),
        (name: "right", on: End("trunk"), rings: [
            ((0.2, 3.2, 0.2), 0.16), ((0.9, 4.6, 0.4), 0.11),
        ]),
        (name: "side", on: Side("trunk"), rings: [
            ((0.05, 1.1, 0.0), 0.1), ((1.0, 1.8, 0.3), 0.08), ((1.6, 2.5, 0.4), 0.05),
        ]),
        (name: "twig", on: Side("left"), rings: [
            ((-0.5, 4.34, 0.2), 0.03), ((-1.2, 4.6, 0.5), 0.01),
        ]),
    ],
)"#;

fn grown() -> Tree {
    Tree::from_ron(TREE).expect("the fixture states a tree")
}

/// Fixture: triangles facing +z, each side of them a metre of bark for a metre of limb.
fn patch(faces: &[[[f32; 3]; 3]]) -> Patch {
    Patch {
        corners: (faces.iter().flatten())
            .map(|&at| (at, [0.0, 0.0, 1.0], [at[0], -at[1]]))
            .collect(),
        triangles: (0..faces.len() as u32)
            .map(|k| [3 * k, 3 * k + 1, 3 * k + 2])
            .collect(),
    }
}

/// Fixture: what [`TREE`] is drawn as: a triangle on each limb, the twig's in the near shape alone, and two
/// kites.
fn shapes() -> Drawn {
    let far = [
        (
            "trunk",
            [[-0.3, -0.2, 0.3], [0.3, -0.2, 0.3], [0.1, 3.2, 0.4]],
        ),
        (
            "left",
            [[-0.15, 3.2, 0.35], [0.15, 3.2, 0.35], [-1.0, 6.2, 0.36]],
        ),
        (
            "right",
            [[0.04, 3.2, 0.36], [0.36, 3.2, 0.36], [0.9, 4.6, 0.51]],
        ),
        ("side", [[0.0, 1.2, 0.1], [0.1, 1.0, 0.1], [1.6, 2.5, 0.45]]),
    ]
    .map(|(limb, face)| (limb.to_owned(), patch(&[face])));
    let twig = [[-0.51, 4.31, 0.22], [-0.49, 4.37, 0.22], [-1.2, 4.6, 0.5]];
    let mut near = BTreeMap::from(far.clone());
    near.insert("twig".into(), patch(&[twig]));
    let kite = |limb: &str, base, corners| Kite {
        limb: limb.into(),
        base,
        corners,
        uv: [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
    };
    Drawn {
        near,
        far: far.into(),
        gap_m: None,
        kites: vec![
            kite(
                "twig",
                [-1.0, 4.53, 0.41],
                [
                    [-1.0, 4.5, 0.4],
                    [-1.3, 4.4, 0.4],
                    [-1.5, 4.8, 0.4],
                    [-1.1, 4.9, 0.4],
                ],
            ),
            kite(
                "side",
                [1.3, 2.15, 0.35],
                [
                    [1.3, 2.1, 0.4],
                    [1.7, 2.2, 0.4],
                    [1.8, 2.6, 0.4],
                    [1.4, 2.5, 0.4],
                ],
            ),
        ],
    }
}

/// `tree` drawn as `drawn`, as its file reads.
fn spec(tree: &Tree, drawn: Drawn) -> Result<Spec, String> {
    let (construction, dressing, drawn) = tree.resolve(drawn)?;
    Ok(Spec {
        path: PATH.into(),
        construction,
        drawing: Some(Drawing {
            drawn,
            dressing: Some(dressing),
        }),
    })
}

fn limb<'a>(tree: &'a mut Tree, name: &str) -> &'a mut Limb {
    (tree.limbs.iter_mut())
        .find(|limb| limb.name == name)
        .expect("the fixture has the limb")
}

/// A TREE'S LIMBS REST ON EACH OTHER AND HOLD BY WHAT THE SPEC NAMES: every solid limb is one
/// component of a length between each two sections, joined to its bearer, and one arm of a fork to
/// the other, by the union; the bake finds each of those joints and no other, and the game admits
/// the construction and its dressing. The destruction model breaks a tree along these bonds alone.
/// Mutants: a side limb cut on another plane than the face it leaves through rests on nothing; the
/// arms' own join left out.
#[test]
fn every_limb_rests_on_its_bearer_and_holds_by_the_union() {
    compute_pool();
    let spec = spec(&grown(), shapes()).unwrap();
    let construction = &spec.construction;
    let names: Vec<&str> = (construction.pieces.iter())
        .map(|piece| piece.name.as_str())
        .collect();
    assert_eq!(
        names,
        [
            "trunk.0", "trunk.1", "left.0", "left.1", "right.0", "side.0", "side.1"
        ]
    );
    let joins: Vec<(&str, &str, &str)> = (construction.joins.iter())
        .map(|join| (&*join.parts.0, &*join.parts.1, &*join.by))
        .collect();
    let union = "soft_broadleaf_union";
    assert_eq!(
        joins,
        [
            ("trunk", "left", union),
            ("trunk", "right", union),
            ("left", "right", union),
            ("trunk", "side", union),
        ]
    );
    let asset = bake(construction, substance_density).expect("each join holds a joint");
    assert_bond_kinds(construction, &asset);
    baked(Path::new(""), &spec).expect("the game's gate admits a tree and its dressing");
}

/// A LIMB HOLDS THE MATTER OF ITS ROUND SECTIONS, ITS BENDS INCLUDED: a limb of one radius is
/// `πr²` over the length of its axis, however it bends, because each bend's plane runs through the
/// axis. The tree's weight and its bearing strength both read this. Mutants: an octagon drawn inside
/// the circle (10 % light); a length that stops short of a bend's plane.
#[test]
fn a_bent_limb_weighs_what_its_round_one_does() {
    let mut tree = grown();
    tree.limbs.truncate(1);
    let mut drawn = shapes();
    for shape in [&mut drawn.near, &mut drawn.far] {
        shape.retain(|limb, _| limb == "trunk");
    }
    drawn.kites.clear();
    let foot = DVec3::Y * tree.foundation_y_m;
    let (radius, bend, tip) = (0.3, DVec3::new(0.0, 2.0, 0.0), DVec3::new(0.5, 3.5, 0.4));
    tree.limbs[0].rings = [foot, bend, tip].map(|at| Ring(at, radius)).into();
    let (construction, ..) = tree.resolve(drawn).unwrap();
    let volume: f64 = (construction.pieces.iter())
        .map(|piece| piece.solid.volume())
        .sum();
    let round = PI * radius * radius * (foot.distance(bend) + bend.distance(tip));
    assert!((volume - round).abs() < 1e-9, "{volume} m³ of {round}");
}

/// TWIGS HANG FROM MATTER: a kite's base lies inside the limb it grows from, or, where that limb is
/// too thin to be solid, inside the one that bears it, so it falls with the wood that carries it.
/// Mutant: a kite left at its foot on the axis of a thin limb, in no chunk.
#[test]
fn a_kite_hangs_from_the_solid_limb_that_carries_it() {
    let (construction, _, drawn) = grown().resolve(shapes()).unwrap();
    assert_eq!(drawn.kites.len(), 2);
    for (kite, bearer) in drawn.kites.iter().zip(["left", "side"]) {
        let base = DVec3::from(kite.base.map(f64::from));
        let held = (construction.pieces.iter())
            .filter(|piece| piece.part == bearer)
            .any(|piece| (piece.solid.faces.iter()).all(|f| f.normal.dot(base) < f.offset));
        assert!(held, "{base} lies outside {bearer}");
    }
}

/// DRAWN WOOD BREAKS WHERE ITS SOLID DOES: a solid limb's is cut, about one site inside each chunk of each of
/// its lengths, in the chunks' order; a thin limb's hangs from a point inside its bearer. The bake deals the
/// bark out by these alone, so a stump keeps its own and a fallen limb takes its twigs. Mutants: the sites
/// drawn before those of creased cells are dropped; a thin limb hung from its own axis.
#[test]
fn drawn_wood_is_held_by_the_chunks_it_breaks_with() {
    let (construction, dressing, _) = grown().resolve(shapes()).unwrap();
    let Crown::Limbs { near, .. } = &dressing.crown;
    let holds = |solid: &Polyhedron, at: DVec3| {
        (solid.faces.iter()).all(|face| face.normal.dot(at) < face.offset)
    };
    let mut hung = Vec::new();
    for (name, held) in near {
        if let HeldBy::Hung(at) = held {
            let at = DVec3::from(at.map(f64::from));
            let mut bearer = (construction.pieces.iter()).filter(|piece| piece.component == "left");
            assert!(bearer.any(|piece| holds(&piece.solid, at)));
            hung.push(name);
        }
    }
    assert_eq!(hung, ["twig"]);
    let mut chunks = 0;
    for piece in &construction.pieces {
        for (site, chunk) in fracture::sited(piece, &construction.id).unwrap() {
            assert!(holds(&chunk, site), "{}", piece.name);
            chunks += 1;
        }
    }
    assert!(
        chunks > construction.pieces.len(),
        "the fixture's cut parts a length"
    );
}

/// A TREE THE BAKE CANNOT LAY IS REFUSED BY THE NAMES OF ITS LIMBS, never trimmed or dropped: a
/// grower reads the limb and what is wrong with it, and no tree ships missing one. Each case is the
/// fixture with one fault.
#[test]
fn limbs_that_cannot_be_laid_are_refused_by_name() {
    let cases: [(fn(&mut Tree), &[&str]); 11] = [
        // Two arms of one fork cross.
        (
            |tree| limb(tree, "right").rings[1].0.x = -0.9,
            &["(right) crosses", "(left)"],
        ),
        // Two limbs of different bearers cross.
        (
            |tree| limb(tree, "side").rings[2].0 = DVec3::new(0.6, 4.8, 0.3),
            &["(side.1) overlaps", "(right.0)"],
        ),
        // Its foot stands beside its bearer.
        (
            |tree| limb(tree, "side").rings[0].0.x = 0.6,
            &["(side)", "stands off trunk"],
        ),
        // It grows back into its bearer, by a turn of less than a right angle.
        (
            |tree| {
                let side = limb(tree, "side");
                side.rings[1].0 = DVec3::new(0.5, 2.0, 0.0);
                side.rings[2].0 = DVec3::new(0.1, 2.9, 0.1);
            },
            &["(side)", "rings[1] does not leave trunk"],
        ),
        // Its bearer bends where it leaves.
        (
            |tree| limb(tree, "trunk").rings[1] = Ring(DVec3::new(0.1, 1.4, 0.0), 0.26),
            &["(side)", "union with trunk"],
        ),
        // Its bearer comes after it.
        (
            |tree| limb(tree, "side").on = On::Side("twig".into()),
            &["(side)", "no limb before it", "twig"],
        ),
        // It is solid on a thin one.
        (
            |tree| {
                limb(tree, "left").rings[0].1 = 0.05;
                limb(tree, "twig").rings[0].1 = 0.09;
            },
            &["(twig)", "bearer left", "solid_from_m"],
        ),
        // It stands on the ground and is thin.
        (
            |tree| limb(tree, "trunk").rings[0].1 = 0.05,
            &["(trunk)", "ground", "solid_from_m"],
        ),
        // It hangs over the ground.
        (
            |tree| limb(tree, "trunk").rings[0].0.y = 0.5,
            &["(trunk)", "does not stand"],
        ),
        // It turns back on itself.
        (
            |tree| limb(tree, "left").rings[2].0 = DVec3::new(0.0, 3.4, 0.2),
            &["(left)", "rings[1]", "right angle"],
        ),
        // It leaves its bearer's end along that end.
        (
            |tree| limb(tree, "right").rings[1].0 = DVec3::new(1.2, 3.2, 0.2),
            &["(right)", "does not stand"],
        ),
    ];
    for (k, (fault, words)) in cases.into_iter().enumerate() {
        let mut tree = grown();
        fault(&mut tree);
        let err = tree.resolve(shapes()).map(|_| ()).unwrap_err();
        assert!(
            words.iter().all(|word| err.contains(word)),
            "case {k}, {words:?}: {err}"
        );
    }
}

/// A LIMB IS A NAMED CHAIN OF ROUND SECTIONS, OR ITS TEXT IS REFUSED: the solids read every radius,
/// direction and name as sound. Each case is the fixture's text with one fault.
#[test]
fn a_limb_that_is_no_chain_of_sections_is_refused_naming_it() {
    for (sound, fault, words) in [
        (", ((-1.2, 4.6, 0.5), 0.01)", "", ["(twig)", "two sections"]),
        ("0.5), 0.01)", "0.5), 0.0)", ["(twig)", "rings[1]"]),
        (
            "((-1.2, 4.6, 0.5)",
            "((-0.5, 4.34, 0.2)",
            ["(twig)", "one centre"],
        ),
        (r#"name: "side""#, r#"name: "left""#, ["(left)", "taken"]),
    ] {
        assert!(TREE.contains(sound), "the fixture states {sound}");
        let err = Tree::from_ron(&TREE.replace(sound, fault)).unwrap_err();
        assert!(words.iter().all(|word| err.contains(word)), "{err}");
    }
}

/// SHAPES THAT ARE NOT THOSE OF THE TREE BESIDE THEM ARE REFUSED NAMING THE LIMB: a part or a kite of no limb,
/// a solid limb the near shape leaves out, which would break and show nothing, and a gap stated where the bake
/// measures it. Each case is the fixture's shapes with one fault.
#[test]
fn shapes_of_another_tree_are_refused_naming_the_limb() {
    let cases: [(fn(&mut Drawn), &[&str]); 5] = [
        (
            |drawn| drawn.kites[0].limb = "bough".into(),
            &["twigs", "bough"],
        ),
        (
            |drawn| drop(drawn.near.insert("bough".into(), Patch::default())),
            &["near", "bough"],
        ),
        (
            |drawn| drop(drawn.far.insert("bough".into(), Patch::default())),
            &["far", "bough"],
        ),
        (
            |drawn| drop(drawn.near.remove("side")),
            &["(side)", "the near shape leaves it out"],
        ),
        (|drawn| drawn.gap_m = Some(0.1), &["gap_m"]),
    ];
    for (fault, words) in cases {
        let mut drawn = shapes();
        fault(&mut drawn);
        let err = grown().resolve(drawn).map(|_| ()).unwrap_err();
        assert!(
            words.iter().all(|word| err.contains(word)),
            "{words:?}: {err}"
        );
    }
}

/// A TREE IS BAKED IN THE SHAPES IT WAS GROWN WITH ALONE: those of another growth, whose limbs have the same
/// names, are refused naming the hash they have. Mutant: the limbs' names taken for proof, which hangs new bark
/// on the old solids.
#[test]
fn shapes_of_another_growth_are_refused_by_their_hash() {
    let (_, read) = form("fixture.tree.ron").expect("a tree's file");
    read(TREE, Some((shapes(), "the shapes' hash".into()))).expect("its own shapes");
    let other = read(TREE, Some((shapes(), "another's".into())));
    let err = other.map(|_| ()).unwrap_err();
    assert!(
        err.contains("drawn_sha256") && err.contains("another's"),
        "{err}"
    );
}

/// THE FAR SHAPE STANDS IN FROM WHERE ITS WORST LIMB NO LONGER SHOWS: the gap is that of the limb that
/// strays most, in the near shape or the far one, and a limb one of them leaves out counts its own
/// thickness, all the eye then misses. The game turns the gap into a distance through the player's
/// sight. Mutants: a mean over the whole tree, which a stout trunk drawn well would hide a lost limb
/// in; the near wood alone read, past which a far limb may stand in the open; a twig left out that
/// counts the metre to the next wood, and keeps the near shape past every fight; the greatest
/// distance of all, which a tip buried in its bearer sets. Fixture: right triangles a trunk of 0.6 m,
/// an arm of 0.3 m and a twig of 0.06 m are drawn as, the far trunk 0.05 m before the near one.
#[test]
fn the_gap_is_that_of_the_limb_that_strays_most() {
    let sheet = |x: f32, z: f32, leg: f32| {
        [(0.0, 0.0), (leg, 0.0), (0.0, leg)].map(|(right, up)| [x + right, up, z])
    };
    let wood = |parts: &[(&str, Patch)]| -> BTreeMap<String, Patch> {
        (parts.iter())
            .map(|(limb, patch)| ((*limb).to_owned(), patch.clone()))
            .collect()
    };
    let (trunk, lone) = (sheet(0.0, 0.0, 1.0), sheet(9.0, 0.0, 1.0));
    for (case, near, expected) in [
        ("a trunk", wood(&[("trunk", patch(&[trunk]))]), 0.05),
        (
            "a twig left out",
            wood(&[("trunk", patch(&[trunk])), ("twig", patch(&[lone]))]),
            0.06,
        ),
        (
            "an arm left out",
            wood(&[("trunk", patch(&[trunk])), ("left", patch(&[lone]))]),
            0.3,
        ),
        (
            "a trunk whose tip, 4 % of it, strays",
            wood(&[("trunk", patch(&[trunk, sheet(9.0, 0.0, 0.2)]))]),
            0.05,
        ),
        (
            "a trunk of which a fifth strays",
            wood(&[("trunk", patch(&[trunk, sheet(9.0, 0.0, 0.5)]))]),
            0.6,
        ),
    ] {
        let mut drawn = Drawn {
            near,
            far: wood(&[("trunk", patch(&[sheet(0.0, 0.05, 1.0)]))]),
            ..Drawn::default()
        };
        for read in ["near", "far"] {
            let gap = grown().gap(&drawn).unwrap();
            assert!(
                (gap - expected).abs() < 1e-6, // The shapes are held in f32.
                "{case}, in the {read} shape: {gap} m"
            );
            std::mem::swap(&mut drawn.near, &mut drawn.far);
        }
    }
}

/// DRAWN WOOD THE GAME WOULD REFUSE NEVER LEAVES THE BAKE, which names its limb and the file it is in: the
/// bake asks the game's own reader, so a shaper learns of a fault from the tree they grew and no peer from a
/// map that does not load. Each case is the fixture's side limb with one fault in one shape. Mutants: a
/// dressing written without the reader's word; the view file blamed, which the bake has not written.
#[test]
fn drawn_wood_the_game_refuses_is_refused_at_the_bake() {
    compute_pool();
    let cases: [(&str, fn(&mut Patch), &str); 4] = [
        // No area in space.
        (
            "near",
            |side| side.corners[2].0 = side.corners[1].0,
            "triangles[0]: give it an area",
        ),
        // No area in the bark's picture.
        (
            "far",
            |side| side.corners[2].2 = side.corners[1].2,
            "triangles[0]: spread it over the bark",
        ),
        (
            "near",
            |side| side.corners[0].1 = [0.0, 0.0, 1.1],
            "a unit normal",
        ),
        // A second triangle past the side from corner 1 to corner 2, the picture folded over it.
        (
            "far",
            |side| {
                let (first, normal, uv) = side.corners[0];
                let past = [0, 1, 2]
                    .map(|axis| side.corners[1].0[axis] + side.corners[2].0[axis] - first[axis]);
                side.corners.push((past, normal, uv));
                side.triangles.push([2, 1, 3]);
            },
            "mirrored on one side",
        ),
    ];
    for (shape, fault, words) in cases {
        let mut drawn = shapes();
        let parts = match shape {
            "near" => &mut drawn.near,
            _ => &mut drawn.far,
        };
        fault(parts.get_mut("side").expect("the fixture draws the limb"));
        let spec = spec(&grown(), drawn).expect("the solids are sound");
        let refusal = baked(Path::new(""), &spec).map(|_| ());
        let err = refusal.unwrap_err().to_string();
        assert!(
            err.contains(&format!("fixture.drawn.glb: {shape} wood of \"side\""))
                && err.contains(words),
            "{words}: {err}"
        );
    }
}

/// A TREE'S FILES LAND TOGETHER OR NOT AT ALL: a dressing the game refuses stops the construction too, and a
/// change of any is written. The game loads all or fails to start. Mutants: the construction written before
/// its dressing is admitted; the comparison read from the construction alone, which leaves a repainted tree's
/// old dressing.
#[test]
fn the_bake_writes_all_of_a_tree_s_files_or_none() {
    compute_pool();
    let root = std::env::temp_dir().join(format!("overmatch-tree-bake-{}", std::process::id()));
    assert!(!root.exists(), "the fixture output root must start absent");
    let mut torn = shapes();
    torn.kites[0].uv[0][0] = 2.0;
    let refusal = bake_to(&root, &spec(&grown(), torn).unwrap()).err();
    let created = root.exists();
    let mut repainted = grown();
    repainted.twig_srgb.0 = [0.1; 3];
    let unchanged = [grown(), grown(), repainted].map(|tree| {
        let spec = spec(&tree, shapes()).unwrap();
        bake_to(&root, &spec).map(|written| written.unchanged)
    });
    let files = [asset_path, dressing_path, view_path].map(|path| path(&root, "fixture").is_file());
    if root.exists() {
        std::fs::remove_dir_all(&root).unwrap();
    }
    let err = refusal
        .expect("the game's gate refuses a kite off the twig picture")
        .to_string();
    assert!(
        err.contains("fixture.tree.ron") && err.contains("dressing") && err.contains("uv"),
        "{err}"
    );
    assert!(!created, "a refused bake created its output root");
    assert_eq!(unchanged.map(Result::unwrap), [false, true, false]);
    assert_eq!(files, [true; 3]);
}
