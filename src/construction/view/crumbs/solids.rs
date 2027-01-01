//! The half-size pieces ([`super::bodies`]) as drawn, in the game's environment destruction (game state
//! only): each an entity of its own mesh ([`half_mesh`]), in the constructions' own material and vertex
//! layout, so the warm-up draws them with the constructions' specimens.

use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use super::super::Look;
use super::super::halves::half_mesh;
use super::Rubble;
use crate::render_cost::CasterClass;
use crate::render_policy::VisualScope;

/// Brings the drawn pieces to the bodies there are, by their numbers.
pub(super) fn draw(
    rubble: Res<Rubble>,
    look: Option<Res<Look>>,
    mut drawn: Local<(u32, HashMap<u32, Entity>)>,
    mut poses: Query<&mut Transform>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
) {
    let Some(look) = look else {
        return; // A view without materials draws no construction either.
    };
    let (generation, drawn) = &mut *drawn;
    let halves: HashMap<u32, _> = (rubble.bodies.all.iter())
        .filter_map(|body| Some((body.id, (body, body.half?))))
        .collect();
    // A new record numbers its bodies anew.
    let renumbered = std::mem::replace(generation, rubble.generation) != rubble.generation;
    drawn.retain(|id, piece| {
        let stays = !renumbered && halves.contains_key(id);
        if !stays {
            commands.entity(*piece).despawn();
        }
        stays
    });
    for (id, (body, half)) in halves {
        let pose = Transform::from_isometry(body.drawn);
        if let Some(&piece) = drawn.get(&id) {
            if body.redrawn {
                *(poses.get_mut(piece)).expect("a drawn piece lasts as long as its body") = pose;
            }
            continue;
        }
        let kind = &rubble.sites[rubble.roots[&body.of.0]].kind;
        let part = &kind.dressing().halves.of_chunk(body.of.1)[half];
        let mesh = half_mesh(kind, body.of.1, part, body.solid.centre);
        let piece = commands.spawn((
            pose,
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(look.worn_by(kind).clone()),
            VisualScope::WORLD_SOLID,
            CasterClass::Construction,
        ));
        drawn.insert(id, piece.id());
    }
}
