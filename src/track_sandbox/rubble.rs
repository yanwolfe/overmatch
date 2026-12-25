//! The rubble yard, in the game's tank driving physics (game state only): a pile of loose brick
//! pieces and a standing wall section off the lane's left edge, both cut from the scene's
//! source construction chunks, for the belts to climb and push ([`crate::track::contact::rubble`]). The `R` tour's last spot
//! parks the rig facing the pile; the harness reaches it with `x=`/`z=`.
//!
//! Gizmos, always on (they draw only where a belt presses on a body, [`Pressed`]): a dot on each
//! contact, with a line to the body it pressed. The field casts layer (`9`) shows the field.

use std::sync::Arc;

use avian3d::prelude::{
    Collider, ColliderDensity, CollisionLayers, Friction, Position, RigidBody, Rotation,
};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::construction::breakage::{ChunkCollider, chunk_collider, piece_layers};
use crate::construction::{ConstructionKind, ConstructionLibrary};
use crate::contact_transfer::ContactTransfers;
use crate::debris::DebrisPiece;
use crate::track::contact::run_face::RunFace;

use super::data::scene;

/// The `R` tour's rubble spot: the rig's hull origin (xz), facing −Z at the pile, the scene's
/// `rubble_spot_ahead_m` short of it.
pub(super) fn rubble_spot() -> Vec2 {
    let [x, _, z] = scene().rubble_pile_at_m.0;
    Vec2::new(x, z + spot_ahead_m())
}

/// How far the `R` tour's rubble spot stands short of the pile's centre (m): the scene's
/// `rubble_spot_ahead_m`.
pub(crate) fn spot_ahead_m() -> f32 {
    scene().rubble_spot_ahead_m.0
}

/// The scene's rubble source construction (`rubble_construction`), read from the shipped assets.
pub(crate) fn yard_source() -> Arc<ConstructionKind> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    let source = scene().rubble_construction.0.as_str();
    Arc::clone(
        ConstructionLibrary::load(&root, [source])
            .get(source)
            .expect("the scene's source construction was loaded"),
    )
}

/// A pile piece's sim body (game state only): what makes its chunk a dynamic piece, before any
/// view.
#[derive(Bundle)]
pub(crate) struct PileBody {
    piece: DebrisPiece,
    transform: Transform,
    position: Position,
    rotation: Rotation,
    body: RigidBody,
    collider: Collider,
    density: ColliderDensity,
    layers: CollisionLayers,
    friction: Friction,
}

/// One pile piece: its chunk, the chunk's centroid (the body's origin, construction frame) and
/// its body.
pub(crate) struct PilePiece {
    pub(crate) chunk: usize,
    pub(crate) centroid: Vec3,
    pub(crate) body: PileBody,
}

/// The yard's sim parts, cut from its source construction.
pub(crate) struct Yard {
    /// The breakable element the wall section stands from.
    pub(crate) wall: usize,
    pub(crate) pile: Vec<PilePiece>,
}

/// The yard's wall element and its pile: the scene's piece count dropped on its square grid about
/// `centre` (ground level), layer over layer, tapered and turned by the scene's taper and yaw
/// step, to settle into a heap. The grid's spacing is twice the farthest block point from any
/// piece's centroid.
pub(crate) fn build_yard(kind: &ConstructionKind, centre: Vec3) -> Yard {
    let yard = scene();
    let source = yard.rubble_construction.0.as_str();
    let layout = &kind.layout;
    let (wall, pieces) = yard_geometry(source, layout, yard.rubble_pile_pieces.0)
        .unwrap_or_else(|error| panic!("{error}"));
    let structure = layout.structure(&kind.asset);
    let (row_count, taper) = (yard.rubble_pile_row.0.width(), yard.rubble_pile_taper.0);
    let spacing = pieces
        .iter()
        .map(|&c| {
            let centroid = structure.chunks[c].centroid;
            layout.blocks[c]
                .points
                .iter()
                .map(|p| (*p - centroid).length())
                .fold(0.0_f32, f32::max)
        })
        .fold(0.0_f32, f32::max)
        * 2.0;
    info!(
        "rubble yard: {} pieces on a {spacing:.2} m drop grid",
        pieces.len()
    );
    let pile = pieces
        .iter()
        .enumerate()
        .map(|(i, &c)| {
            let centroid = structure.chunks[c].centroid;
            let (row, col, layer) = (
                i % row_count,
                (i / row_count) % row_count,
                i / yard.rubble_pile_row.0.capacity(),
            );
            let half = (row_count as f32 - 1.0) / 2.0;
            let at = centre
                + Vec3::new(
                    (row as f32 - half) * spacing * (1.0 - taper * layer as f32),
                    spacing * (0.5 + layer as f32),
                    (col as f32 - half) * spacing * (1.0 - taper * layer as f32),
                );
            let turn = Quat::from_rotation_y(i as f32 * yard.rubble_pile_yaw_rad.0);
            PilePiece {
                chunk: c,
                centroid,
                body: PileBody {
                    piece: DebrisPiece,
                    transform: Transform::from_translation(at).with_rotation(turn),
                    position: Position(at),
                    rotation: Rotation(turn),
                    body: RigidBody::Dynamic,
                    collider: chunk_collider(kind, c, centroid),
                    density: ColliderDensity(structure.chunks[c].material.density),
                    layers: piece_layers(),
                    friction: kind.chunk_friction(c),
                },
            }
        })
        .collect();
    Yard { wall, pile }
}

/// Reserve the largest breakable element for the wall, admitting the entire requested pile.
fn yard_geometry(
    source: &str,
    layout: &crate::construction::breakage::Layout,
    requested: usize,
) -> Result<(usize, Vec<usize>), String> {
    let mut elements: Vec<_> = (0..layout.elements.len())
        .filter(|&e| !layout.chunks_of(e).is_empty())
        .collect();
    elements.sort_by_key(|&e| std::cmp::Reverse(layout.chunks_of(e).len()));
    let refuse = || {
        format!(
            "assets/dev/track_sandbox.ron: rubble_construction {source:?}, rubble_pile_pieces {requested}: insufficient source geometry after reserving the largest breakable element for the wall; choose a source with more breakable elements, author more chunks, or reduce the requested pile count"
        )
    };
    let (&wall, rest) = elements.split_first().ok_or_else(refuse)?;
    let pieces: Vec<_> = rest
        .iter()
        .flat_map(|&e| layout.chunks_of(e))
        .take(requested)
        .collect();
    if pieces.len() != requested {
        return Err(refuse());
    }
    Ok((wall, pieces))
}

/// Spawn the yard (module doc).
pub(super) fn spawn_rubble_yard(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let yard = scene();
    let kind = yard_source();
    let Yard { wall, pile } = build_yard(&kind, Vec3::from_array(yard.rubble_pile_at_m.0));
    let layout = &kind.layout;
    let brick = materials.add(Color::srgb_from_array(yard.rubble_piece_srgb.0));
    let standing = materials.add(Color::srgb_from_array(yard.rubble_wall_srgb.0));
    let [wall_x, wall_z] = yard.rubble_wall_at_m.0;

    // The wall section: one static root, its element's chunks standing on it, turned so its long
    // axis runs along the lane (beside the rig, never across its path).
    let wall_chunks: Vec<usize> = layout.chunks_of(wall).collect();
    let (lo, hi) = wall_chunks
        .iter()
        .flat_map(|&c| layout.blocks[c].points.iter())
        .fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| {
            (lo.min(*p), hi.max(*p))
        });
    let turn = if hi.x - lo.x > hi.z - lo.z {
        Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)
    } else {
        Quat::IDENTITY
    };
    let mid = turn * ((lo + hi) / 2.0);
    info!(
        "rubble yard: wall section of {} chunks, {:.2} x {:.2} x {:.2} m",
        wall_chunks.len(),
        hi.x - lo.x,
        hi.y - lo.y,
        hi.z - lo.z,
    );
    let wall_root = commands
        .spawn((
            Name::new("rubble yard wall"),
            Transform::from_xyz(wall_x - mid.x, 0.0, wall_z - mid.z).with_rotation(turn),
            RigidBody::Static,
            Mesh3d(meshes.add(crate::construction::view::piece_mesh(
                &kind,
                &wall_chunks.iter().map(|&c| c as u16).collect::<Vec<_>>(),
                Vec3::ZERO,
            ))),
            MeshMaterial3d(standing),
        ))
        .id();
    for &c in &wall_chunks {
        let collider = chunk_collider(&kind, c, Vec3::ZERO);
        commands.spawn((
            ChildOf(wall_root),
            Transform::IDENTITY,
            collider,
            crate::construction::element_layers(),
            kind.chunk_friction(c),
            ChunkCollider(c as u16),
        ));
    }

    // The pile ([`build_yard`]), each piece with its view.
    for piece in pile {
        commands.spawn((
            Name::new("rubble yard piece"),
            piece.body,
            Mesh3d(meshes.add(crate::construction::view::piece_mesh(
                &kind,
                &[piece.chunk as u16],
                piece.centroid,
            ))),
            MeshMaterial3d(brick.clone()),
        ));
    }
}

/// Where the belts pressed on a body over the last step: the sampled support on a solid, the run
/// faces on a loose piece (`crate::track::contact`).
#[derive(SystemParam)]
pub(super) struct Pressed<'w, 's> {
    hull: Query<'w, 's, &'static crate::track::sim::TrackContacts, With<super::Hull>>,
    colliders: Query<'w, 's, &'static avian3d::prelude::ColliderOf>,
    transfers: Res<'w, ContactTransfers>,
    runs: Query<'w, 's, (), With<RunFace>>,
}

impl Pressed<'_, '_> {
    /// Each point and the body it pressed. The reading may outlive a piece removed since.
    pub(super) fn points(&self) -> impl Iterator<Item = (Vec3, Entity)> {
        let contacts = self
            .hull
            .single()
            .expect("RigGeom is published with exactly one sandbox hull in the same command flush");
        let sampled = super::all_contacts(contacts).filter_map(move |contact| {
            let collider = contact.collider?; // None: on the terrain field.
            let body = (self.colliders.get(collider)).map_or(collider, |of| of.body);
            Some((contact.point, body))
        });
        let solved = (self.transfers)
            .on(move |collider| self.runs.contains(collider))
            .filter(|point| point.impulse != Vec3::ZERO)
            .map(|point| (point.point, point.other));
        sampled.chain(solved)
    }
}

/// The contact-on-body layer (module doc).
pub(super) fn draw_rubble(mut gizmos: Gizmos, pressed: Pressed, bodies: Query<&GlobalTransform>) {
    let yard = scene();
    let [r, g, b] = yard.rubble_static_contact_srgb.0;
    let color = Color::srgb(r, g, b);
    for (point, body) in pressed.points() {
        gizmos.sphere(
            Isometry3d::from_translation(point),
            yard.rubble_contact_radius_m.0,
            color,
        );
        if let Ok(body) = bodies.get(body) {
            gizmos.line(
                point,
                body.translation(),
                color.with_alpha(yard.rubble_contact_link_alpha.0),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A requested yard cannot silently lose pile pieces when its source is too small. Fixture
    /// element ranges cover empty, single-element, exact-capacity and insufficient-capacity cases.
    #[test]
    fn rubble_source_must_supply_the_wall_and_the_whole_pile() {
        let mut layout = crate::construction::tests::column_construction()
            .layout
            .clone();
        for elements in [vec![], vec![Some((0, 3))], vec![Some((0, 2)), Some((2, 3))]] {
            layout.elements = elements;
            let requested = 2;
            let error = yard_geometry("fixture-source", &layout, requested).unwrap_err();
            for required in [
                "assets/dev/track_sandbox.ron",
                "fixture-source",
                "rubble_pile_pieces 2",
                "choose a source",
            ] {
                assert!(error.contains(required), "{error}");
            }
        }
        layout.elements = vec![Some((0, 2)), Some((2, 3))];
        assert_eq!(
            yard_geometry("fixture-source", &layout, 1).unwrap(),
            (0, vec![2])
        );
    }
}
