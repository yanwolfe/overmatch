//! How a tank stands at rest on flat ground, told to the build that works out how much of the sky each
//! spot on and round it sees (`scripts/tank/openness.py`, ADR-0035) and where dirt gathers on it
//! (`scripts/tank/seams.py`).
//!
//! The build asks for it here (`asset_verify --stance`), as it asks for [`crate::canon_lists`], so the
//! belts' law and what a client hides are written once. A client works [`sources`] out again before
//! play and refuses what was made of anything else.

use std::collections::BTreeSet;
use std::path::Path;

use bevy::math::{Affine3A, Vec3};
use serde_json::json;

use super::folders::{HISTORY, LIVERY, SHEET, WORDS};
use super::{FOLDER, Kind, Kinds, folder_file};
use crate::bake::{Finding, Subject, registry_at};
use crate::geometry_lod::certificate::{self, Certificate, sha256};
use crate::spec::SideValues;
use crate::tank::proxy_of;
use crate::tank_dirt;
use crate::track::link_view::worn_by;
use crate::track::resting;
use crate::track::side::Side;

/// Every year of the tank whose sheet is `sheet`, as one JSON document. Its livery, its words, its sim
/// model and its certificate stand beside the sheet; `registry` is as [`crate::verify_asset`] takes it.
///
/// ```json
/// {"1944": {"ground_y": -0.01, "turret": "Turret_Yaw", "undrawn": ["Hull_Collider"],
///           "shoes": [{"node": "Link", "pose": [1, 0, 0, 0, 1, 0, 0, 0, 1, 1.2, 0, 0]}],
///           "wheels": ["Wheel_L1"],
///           "sources": "5d41…"}}
/// ```
///
/// All of it is in the model's frame. `turret` is the node that turns on the hull. An `undrawn` node
/// takes along all that hangs from it, and so does one of the `wheels`, which turn. A shoe is the mesh of
/// `node` under `pose`, an affine's columns; a left one's is a mirror.
pub fn stances(sheet: &Path, registry: Option<&Path>) -> Result<String, Vec<Finding>> {
    let refused = |fault: String| {
        let repair = "name the sheet of a tank's folder, `<id>/<id>.tank.ron`";
        vec![Finding::new(&FOLDER, Subject::spec(sheet), fault, repair)]
    };
    let folder = sheet
        .parent()
        .and_then(|folder| Some((folder.parent()?, folder.file_name()?.to_str()?)))
        .filter(|(_, tank)| sheet.ends_with(folder_file(tank, SHEET)));
    let (root, tank) =
        folder.ok_or_else(|| refused("the path is no tank folder's own sheet".to_owned()))?;
    let text = |suffix| {
        let file = root.join(folder_file(tank, suffix));
        std::fs::read_to_string(&file)
            .map_err(|error| refused(format!("{}: {error}", file.display())))
    };
    let texts = [text(SHEET)?, text(LIVERY)?, text(WORDS)?, text(HISTORY)?];
    let texts = texts.each_ref().map(String::as_str);
    let years = Kinds::read(root, tank, texts, 0, &registry_at(registry)?)?;
    let certificate = certificate::load(root, tank);
    let years: serde_json::Map<_, _> = (years.iter())
        .map(|kind| (kind.id().year.to_string(), stance(kind, &certificate)))
        .collect();
    Ok(serde_json::Value::Object(years).to_string())
}

fn stance(kind: &Kind, certificate: &Certificate) -> serde_json::Value {
    let listed = &kind.sheet().track.shoes;
    let belts = resting::lie(kind);
    let shoes = Side::ALL.into_iter().flat_map(|side| {
        let belt = belts.get(side);
        // The left shoe's mesh is the right one's mirror (`link_view::mirrored_mesh`).
        let mesh = Affine3A::from_scale(Vec3::new(side.sign(), 1.0, 1.0));
        (0..belt.count()).map(move |link| {
            json!({
                "node": listed[worn_by(link, listed.len())].node,
                "pose": (belt.pose(link) * mesh).to_cols_array(),
            })
        })
    });
    json!({
        "ground_y": -kind.running_gear().geometry().hull_rest_y,
        "turret": kind.sheet().turret.node,
        "undrawn": undrawn(kind),
        "shoes": shoes.collect::<Vec<_>>(),
        "wheels": tank_dirt::wheels(kind).into_keys().collect::<BTreeSet<_>>(),
        "sources": sources(kind, certificate),
    })
}

/// The nodes no camera of `kind` draws: what stands in for a part, the shoes the belts repeat, and
/// another year's parts.
fn undrawn(kind: &Kind) -> BTreeSet<&str> {
    let stand_ins = (kind.body().geometry().nodes.iter())
        .map(|node| node.name.as_str())
        .filter(|name| proxy_of(kind, name).is_some());
    let shoes = kind
        .sheet()
        .track
        .shoes
        .iter()
        .map(|shoe| shoe.node.as_str());
    let lacking = kind.parts().lacks.iter().map(String::as_str);
    stand_ins.chain(shoes).chain(lacking).collect()
}

/// A digest of all that [`stances`] and what is made from it are read from: the view glb and these
/// lines of the sheet, as JSON. An edit of any other line asks for nothing new. The poses themselves
/// stay out, for their last bits are each platform's own; the laws that make them are the build's to
/// hold (`PIPELINE_SOURCES`, `scripts/tank/build.py`).
pub(crate) fn sources(kind: &Kind, certificate: &Certificate) -> String {
    let (sheet, track) = (kind.sheet(), &kind.sheet().track);
    let shoes = (track.shoes.iter()).map(|shoe| [&shoe.node, &shoe.pin_start, &shoe.pin_end]);
    let ends = [&track.sprocket.nodes, &track.idler.nodes].map(|nodes| [&nodes.left, &nodes.right]);
    let wheels =
        (sheet.roadwheels.iter()).map(|wheel| (&wheel.node, wheel.side as u8, wheel.tread.radius));
    let pair = |sides: SideValues| [sides.left, sides.right];
    let belt = (
        track.link_count,
        track.sprocket.teeth,
        pair(track.pin_plane_x),
        pair(track.idler.radius),
    );
    let read = (
        &certificate.view_glb_sha,
        &sheet.turret.node,
        undrawn(kind),
        shoes.collect::<Vec<_>>(),
        ends,
        wheels.collect::<Vec<_>>(),
        belt,
    );
    let read = serde_json::to_vec(&read).expect("names and numbers are written without an error");
    sha256(read.as_slice()).expect("memory is read without an error")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spec::TankSpec;

    /// A picture is refused once its tank stands otherwise, and only then: whoever edits a sheet is told
    /// of a stale one by [`sources`] alone. Mutants: one of the belts' numbers below left out of the
    /// digest, the whole sheet put into it.
    #[test]
    fn the_digest_moves_with_the_stance_and_with_nothing_else() {
        let kind = crate::kind::fixture();
        let certificate = certificate::load(&crate::assets::asset_root(), &kind.id().tank);
        let told = |kind: &Kind| {
            let mut stance = stance(kind, &certificate);
            let digest = stance["sources"].take();
            (stance, digest)
        };
        let edited = |edit: fn(&mut TankSpec)| {
            let kind = kind.retuned(edit);
            told(&kind.unwrap_or_else(|findings| panic!("{}", crate::bake::render(&findings))))
        };
        let (stance, digest) = told(kind);
        // Both sides alike: a tank whose sides differ is refused before it stands.
        let moves: [(&str, fn(&mut TankSpec)); 4] = [
            ("links", |spec| {
                spec.track.link_count += spec.track.shoes.len()
            }),
            ("belt planes", |spec| {
                spec.track.pin_plane_x.left -= 0.01;
                spec.track.pin_plane_x.right += 0.01;
            }),
            ("idlers", |spec| {
                spec.track.idler.radius.left += 0.005;
                spec.track.idler.radius.right += 0.005;
            }),
            ("treads", |spec| {
                for wheel in &mut spec.roadwheels {
                    wheel.tread.radius += 0.001;
                }
            }),
        ];
        for (what, edit) in moves {
            let (stands, says) = edited(edit);
            assert_ne!(
                stands, stance,
                "{what}: the edit has to move the stance to say anything"
            );
            assert_ne!(says, digest, "{what}");
        }
        assert_eq!(
            edited(|spec| spec.mass *= 1.01),
            (stance, digest),
            "the mass moves neither"
        );
    }
}
