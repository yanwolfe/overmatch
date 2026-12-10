//! Felling a standing construction at its ground supports, about the game's environment
//! destruction (game state only): one zero-length line on each support, delivered as a march step
//! of a shell that leaves no mark, so the ordinary deposit, law and launch paths perform the break.
//! It fires no round; instruments use it to break a construction on schedule.

use std::collections::BTreeSet;

use bevy::prelude::*;

use super::Breakage;
use crate::ballistics::{
    BallisticVolume, DeliveredLine, PenetrationMarks, ShellMarched, VolumeCrossing,
};
use crate::construction::Element;
use crate::construction::fracture::Side;

/// The chunks of `body` that hold it to the ground: buried, or a side of a closed ground joint, an
/// anchor or its site's seam foot.
pub(crate) fn supports(body: &Breakage) -> BTreeSet<usize> {
    let (structure, state) = (&body.live.structure, &body.live.state);
    let held = (structure.joints.iter().enumerate())
        .filter(|&(j, joint)| joint.b == Side::Ground && !state.separated[j])
        .map(|(_, joint)| joint.a);
    (0..structure.chunks.len())
        .filter(|&c| structure.buried(c))
        .chain(held)
        .collect()
}

/// One zero-length line on each of `supports`, chunks of the standing construction `id` at
/// `root` posed `pose`, carrying enough energy to remove it through the ordinary deposit path.
pub(crate) fn felling_lines(
    id: &str,
    root: Entity,
    pose: &Transform,
    body: &Breakage,
    supports: &BTreeSet<usize>,
    volumes: &Query<(Entity, &ChildOf, &Element), With<BallisticVolume>>,
) -> Vec<DeliveredLine> {
    supports
        .iter()
        .map(|&c| {
            let chunk = &body.live.structure.chunks[c];
            assert!(
                body.live.state.standing(c),
                "a support to fell must still stand; instance {id} chunk {c}"
            );
            let element = body.kind.layout.element_of[c];
            let volume = volumes
                .iter()
                .find(|(_, parent, e)| parent.parent() == root && e.0 == element)
                .expect("an untouched support retains its element volume")
                .0;
            let at = pose.translation + pose.rotation * chunk.centroid;
            // DERIVED: twice V * crush exceeds this scaled chunk's complete work pool.
            // A zero-length line deposits at its centroid, without inventing a projectile.
            let energy = 2.0 * chunk.volume * chunk.material.crush;
            DeliveredLine {
                crossing: VolumeCrossing {
                    volume,
                    entry: at,
                    end: at,
                    chord: 0.0,
                    cost: 0.0,
                    energy,
                    perforated: true,
                },
                contacts: vec![],
                momentum: Vec3::ZERO,
                entrance_momentum: Vec3::ZERO,
                entrance_energy: 0.0,
            }
        })
        .collect()
}

/// Deliver `lines` as one march step of a shell that leaves no mark.
pub(crate) fn fell(commands: &mut Commands, lines: Vec<DeliveredLine>) {
    let shell = commands.spawn(PenetrationMarks::default()).id();
    commands.trigger(ShellMarched {
        shell,
        marks_from: 0,
        cones_from: 0,
        burst: None,
        lines,
    });
    commands.entity(shell).despawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Felling must remove buried supports as well as anchor faces: the scheduled workload and
    /// the frozen-rubble bed rely on it, and leaving either ground path behind changes a requested
    /// collapse into a partial break.
    #[test]
    fn support_selection_includes_buried_matter_without_an_anchor_face() {
        let kind = crate::construction::tests::column_construction();
        let mut body = Breakage::new(kind, 0);
        // Fixture: a second ground-held chunk has no authored anchor face.
        let extra = body.live.structure.chunks.len() - 1;
        let mut buried: Vec<bool> = (0..=extra).map(|c| body.live.structure.buried(c)).collect();
        buried[extra] = true;
        body.live.structure = std::sync::Arc::new(body.live.structure.burying(&buried));
        let selected = supports(&body);
        assert!(selected.contains(&extra));
        for anchor in &body.kind.asset.anchors {
            let law = body
                .kind
                .layout
                .chunks
                .iter()
                .position(|&c| c == anchor.chunk)
                .unwrap();
            assert!(
                selected.contains(&law),
                "authored anchors also support the construction"
            );
        }
    }

    /// A seam foot holds its chunk to the ground: felling takes a seam-footed chunk for a support
    /// while its foot holds, and not once its foot is separated, so a felled construction does not
    /// stand on its feet. Fixture: the footed wall's first seam-footed cell
    /// ([`crate::construction::tests::footed_wall`]). Mutants: the kind's joints read alone (the
    /// foot is its site's); a separated foot still read as holding.
    #[test]
    fn a_seam_footed_chunk_supports_while_its_foot_holds() {
        use crate::construction::breakage::Site;
        let (kind, grid, pose) = crate::construction::tests::footed_wall();
        let mut body = Breakage::sited(kind, 0, Site::Terrain(&grid, pose));
        let c = (body.live.structure.seam_footed().next())
            .expect("the slope foots the upper course on seam feet");
        let foot = body
            .live
            .structure
            .foot(c)
            .expect("a seam-footed chunk has a foot");
        assert!(supports(&body).contains(&c), "its foot holds chunk {c}");
        body.live.state.separated[foot] = true;
        assert!(
            !supports(&body).contains(&c),
            "chunk {c}'s separated foot holds nothing"
        );
    }
}
