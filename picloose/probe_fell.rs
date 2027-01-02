//! Throwaway, never merged: the house of the video game that `PROBE_FELL` names loses its supports
//! at second `PROBE_FELL_AT`, offline, for a picture; and nothing is drawn from second 1 to
//! `PROBE_DARK`, which a picture does not need (game state only).

use bevy::prelude::*;

use crate::ballistics::BallisticVolume;
use crate::construction::breakage::Breakage;
use crate::construction::breakage::felling::{fell, felling_lines, supports};
use crate::construction::{Body, Element};
use crate::scatter::MapInstance;

fn dark(
    time: Res<Time>,
    mut cameras: Query<(Entity, &mut Camera)>,
    mut off: Local<Vec<Entity>>,
    until: Local<Option<f32>>,
) {
    let _ = until;
    let until: f32 = std::env::var("PROBE_DARK").map_or(0.0, |at| at.parse().unwrap());
    let now = time.elapsed_secs();
    if now > 1.0 && now < until {
        for (entity, mut camera) in &mut cameras {
            if camera.is_active {
                camera.is_active = false;
                off.push(entity);
            }
        }
    } else if now >= until {
        for entity in off.drain(..) {
            if let Ok((_, mut camera)) = cameras.get_mut(entity) {
                camera.is_active = true;
            }
        }
    }
}

pub(crate) fn plugin(app: &mut App) {
    app.add_systems(Last, dark);
    let Ok(id) = std::env::var("PROBE_FELL") else {
        return;
    };
    let at: f32 = std::env::var("PROBE_FELL_AT").map_or(4.0, |at| at.parse().unwrap());
    app.add_systems(
        Update,
        move |time: Res<Time>,
              mut done: Local<bool>,
              constructions: Query<(Entity, &MapInstance, &Transform, &Breakage), With<Body>>,
              volumes: Query<(Entity, &ChildOf, &Element), With<BallisticVolume>>,
              mut commands: Commands| {
            if *done || time.elapsed_secs() < at {
                return;
            }
            let Some((root, identity, pose, body)) =
                (constructions.iter()).find(|(_, instance, ..)| instance.id == id)
            else {
                return;
            };
            let lines = felling_lines(&identity.id, root, pose, body, &supports(body), &volumes);
            fell(&mut commands, lines);
            info!("PROBE felled {id} at {}", time.elapsed_secs());
            *done = true;
        },
    );
}
