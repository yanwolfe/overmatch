//! The construction bake, the one entry point for every construction: each spec under
//! `tools/constructions/` (a house generator's `<id>.house.ron`, a wall's `<id>.wall.ron`, a grown
//! tree's `<id>.tree.ron` or an explicit `<id>.pieces.ron`) to its
//! `assets/constructions/<id>/<id>.construction.ron`, and a tree's `<id>.dressing.ron` beside it
//! (`overmatch_tools::construction`). Bakes the ids given as arguments, or every spec where none is.
//! Writes only a file whose bytes change and the game's load gate admits
//! (`overmatch::construction::admit`), and prints what each bake made.

use overmatch_tools::construction;

fn main() -> std::process::ExitCode {
    construction::compute_pool();
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("bake-constructions: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), construction::BakeError> {
    let root = overmatch_tools::repo_root();
    let ids: Vec<String> = std::env::args().skip(1).collect();
    let specs = if ids.is_empty() {
        construction::specs(&root)?
    } else {
        construction::specs_of(&root, &ids)?
    };
    for spec in specs {
        let id = &spec.construction.id;
        let construction::Written {
            asset,
            bytes,
            unchanged,
        } = construction::bake_to(&root, &spec)?;
        let volume: f64 = asset.chunks.iter().map(|c| f64::from(c.volume_m3)).sum();
        let mass: f64 = asset.chunks.iter().map(|c| f64::from(c.mass_kg)).sum();
        let joined: f64 = asset.joints.iter().map(|j| f64::from(j.area_m2)).sum();
        println!(
            "{id}: {} elements, {} chunks ({volume:.6} m³, {mass:.3} kg), {} joints \
             ({joined:.6} m²), {} anchors; {} bytes{}",
            asset.elements.len(),
            asset.chunks.len(),
            asset.joints.len(),
            asset.anchors.len(),
            bytes,
            if unchanged { " (unchanged)" } else { "" },
        );
        if let Some(dressing) = &spec.dressing {
            println!("{id}: {}", dressing.drawn());
        }
    }
    Ok(())
}
