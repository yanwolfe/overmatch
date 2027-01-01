//! The construction bake, the one entry point for every construction: each spec under
//! `tools/constructions/` (a building's `<id>.building.ron`, a grown tree's `<id>.tree.ron` or an
//! explicit `<id>.pieces.ron`) to its `assets/constructions/<id>/<id>.construction.ron`, and beside it the
//! `<id>.view.glb` of one drawn in shapes, the `<id>.dressing.ron` of a tree and the `<id>.halves.ron` of one
//! laid of units (`overmatch_tools::construction`). Writes only a file whose bytes change and the game's load gate
//! admits (`overmatch::construction::admit`), and prints what each bake made. A refused spec keeps no other
//! from its bake: every refusal is listed at the end, and fails the command.

use std::path::Path;
use std::process::ExitCode;

use overmatch_tools::construction::{self, BakeError};

fn main() -> ExitCode {
    construction::compute_pool();
    let root = overmatch_tools::repo_root();
    let names = match construction::spec_names(&root) {
        Ok(names) => names,
        Err(error) => {
            eprintln!("bake-constructions: {error}");
            return ExitCode::FAILURE;
        }
    };
    let refusals: Vec<BakeError> = (names.iter())
        .filter_map(|name| bake(&root, name).err())
        .collect();
    for refusal in &refusals {
        eprintln!("bake-constructions: {refusal}");
    }
    if refusals.is_empty() {
        return ExitCode::SUCCESS;
    }
    eprintln!(
        "bake-constructions: {} of {} specs refused",
        refusals.len(),
        names.len()
    );
    ExitCode::FAILURE
}

/// Bakes the spec of the file `name` and prints what it made.
fn bake(root: &Path, name: &str) -> Result<(), BakeError> {
    let spec = construction::read_spec(root, name)?;
    let id = &spec.construction.id;
    let construction::Written {
        asset,
        bytes,
        unchanged,
    } = construction::bake_to(root, &spec)?;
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
    if let Some(drawing) = &spec.drawing {
        println!("{id}: {}", drawing.cost());
    }
    Ok(())
}
