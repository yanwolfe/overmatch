//! The soft dark patch under the Garage's tank: what the tank keeps of the room's light from the floor.
//! That light lies in the room's files, made with no tank there ([`super::building`]); the shadows of
//! the live lamps are the game's own.
//!
//! The tank is taken as a level plate as long and as wide as its belts, as high as the axles of its road
//! wheels, about where a belly hangs, and the light as even from above. Of such light a strip without
//! ends hides `(sin a - sin b) / 2` from a point of the floor that sees its edges `a` and `b` off the
//! vertical (DERIVED: Lambert's law, summed over the strip): half of it at an edge, nearly all of it well
//! inside. The plate is two such strips crossed, their shares multiplied. The patch takes the same share
//! of what a live lamp lays on the floor beside the tank, though no belly stands before that lamp.

use std::collections::HashMap;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

use super::stand::Belts;
use crate::battle_mode::Lineup;
use crate::kind::{Kind, KindId};
use crate::render_policy::VisualScope;
use crate::track::side::Side;
use crate::warm_up;

/// Resolution: metres from the floor to the patch: over the tops of the rails let into the floor, 6 mm up
/// in room.glb, by enough for depth to tell them apart.
const OFF_THE_FLOOR: f32 = 0.008;
/// Resolution: the patch ends where an edge of the plate is seen this many degrees off the vertical, and
/// hides under a hundredth.
const RIM: f32 = 80.0;
/// Resolution: steps of that angle from one end to the other; none changes the shade by a tenth.
const STEPS: u8 = 16;

/// The patch under a tank.
#[derive(Component)]
pub(super) struct Shade;

/// The patch of each tank of the lineup, by [`Kind::id`].
#[derive(Resource)]
pub(super) struct Shades {
    patches: HashMap<KindId, Handle<Mesh>>,
    material: Handle<StandardMaterial>,
}

pub(super) fn plugin(app: &mut App) {
    app.add_observer(show_specimens).add_systems(Startup, cut);
}

fn cut(
    lineup: Res<Lineup>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
) {
    let patch = |kind: &Kind| (kind.id().clone(), meshes.add(Plate::of(kind).patch()));
    commands.insert_resource(Shades {
        patches: lineup.kinds().map(patch).collect(),
        // Its colour is its vertices'.
        material: materials.add(StandardMaterial {
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            ..default()
        }),
    });
}

impl Shades {
    /// What hangs from the root of a tank of `kind`.
    pub(super) fn under(&self, kind: &Kind) -> impl Bundle + use<> {
        let patch = (self.patches.get(kind.id())).expect("a garage holds a tank of the lineup");
        (
            Name::new("Garage shade"),
            Shade,
            VisualScope::GARAGE_SHADOWLESS,
            // Under the armour too, whose tank is hidden.
            Visibility::Visible,
            Mesh3d(patch.clone()),
            MeshMaterial3d(self.material.clone()),
        )
    }
}

/// The patches' specimens for the warm-up, which draws in the player's view: its pipelines are the
/// Garage's (`camera::window_view`).
fn show_specimens(add: On<Add<warm_up::Rig>>, shades: Res<Shades>, mut commands: Commands) {
    let group = warm_up::group(&mut commands, add.entity, VisualScope::BAKED_CASTER);
    for patch in shades.patches.values() {
        warm_up::show(&mut commands, group, patch, &shades.material);
    }
}

/// A tank as the floor sees it, in its hull's frame, metres.
struct Plate {
    /// How high the floor lies.
    floor: f32,
    /// How high the plate lies over it.
    high: f32,
    /// How far behind the origin its middle lies.
    middle: f32,
    half_length: f32,
    half_width: f32,
}

impl Plate {
    fn of(kind: &Kind) -> Self {
        let gear = kind.running_gear().geometry();
        let belts = Belts::round(gear);
        let axle = (Side::ALL.into_iter())
            .flat_map(|side| gear.stations.get(side))
            .map(|wheel| wheel.centre.y)
            .fold(f32::INFINITY, f32::min);
        Self {
            floor: -gear.hull_rest_y,
            high: axle + gear.hull_rest_y,
            middle: (belts.stern - belts.nose) / 2.0,
            half_length: (belts.stern + belts.nose) / 2.0,
            half_width: belts.half_width,
        }
    }

    /// The share of the light that a strip `half` wide to each side hides from the floor `at` off its
    /// middle.
    fn hides(&self, at: f32, half: f32) -> f32 {
        let sine = |edge: f32| edge / edge.hypot(self.high);
        (sine(at + half) - sine(at - half)) / 2.0
    }

    /// The patch: black, as opaque as the plate hides light.
    fn patch(&self) -> Mesh {
        let across = self.lines(self.half_width);
        let along = self.lines(self.half_length);
        let (mut places, mut colours) = (Vec::new(), Vec::new());
        for &z in &along {
            for &x in &across {
                let hidden = self.hides(x, self.half_width) * self.hides(z, self.half_length);
                places.push([x, self.floor + OFF_THE_FLOOR, self.middle + z]);
                colours.push([0.0, 0.0, 0.0, hidden]);
            }
        }
        let (row, rows) = (across.len() as u32, along.len() as u32);
        let corners = (0..rows - 1).flat_map(|z| (0..row - 1).map(move |x| z * row + x));
        let triangles =
            corners.flat_map(|at| [at, at + row, at + 1, at + 1, at + row, at + row + 1]);
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_indices(Indices::U32(triangles.collect()))
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; places.len()])
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, places)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
    }

    /// Where the patch has vertices on one axis, off its middle: closest round the plate's edges, where
    /// the shade changes fastest.
    fn lines(&self, half: f32) -> Vec<f32> {
        let seen = |step: u8| RIM * (2.0 * f32::from(step) / f32::from(STEPS) - 1.0);
        let out: Vec<f32> = (0..=STEPS)
            .map(|step| half + self.high * seen(step).to_radians().tan())
            .filter(|&line| line > 0.0)
            .collect();
        let back = out.iter().rev().map(|line| -line);
        back.chain([0.0]).chain(out.iter().copied()).collect()
    }
}

#[cfg(test)]
mod tests {
    use bevy::mesh::VertexAttributeValues;

    use super::*;

    /// The patch under every tank a player can pick lies on the floor under its belts, face up, and fades
    /// to nothing at its rim: the player sees the tank stand there, not hover, and no carpet's edge round
    /// it. Inside the belts' outline it hides more than the quarter a corner does, outside less than an
    /// edge's half (the module's law). Mutants: a patch turned face down, one laid at the hull's origin,
    /// one shifted to the nose for the stern, one that ends while it still shows.
    #[test]
    fn the_shade_lies_under_every_tank_s_belts_and_fades_out() {
        for kind in Lineup::of_every_shipped_kind().kinds() {
            let id = kind.id();
            let gear = kind.running_gear().geometry();
            let belts = Belts::round(gear);
            let patch = Plate::of(kind).patch();
            let places = (patch.attribute(Mesh::ATTRIBUTE_POSITION))
                .and_then(|places| places.as_float3())
                .expect("a patch has places");
            let Some(VertexAttributeValues::Float32x4(colours)) =
                patch.attribute(Mesh::ATTRIBUTE_COLOR)
            else {
                panic!("{id}: a patch has colours with an alpha");
            };
            let end = |pick: fn(Vec3, Vec3) -> Vec3| {
                (places.iter().map(|&at| Vec3::from(at)).reduce(pick)).expect("a patch has places")
            };
            let (low, high) = (end(Vec3::min), end(Vec3::max));
            for (&at, colour) in places.iter().zip(colours) {
                let (at, hidden) = (Vec3::from(at), colour[3]);
                let off = at.y + gear.hull_rest_y;
                assert!(off > 0.0 && off < 0.01, "{id}: {off} m off the floor");
                let inside =
                    at.x.abs() < belts.half_width && -at.z < belts.nose && at.z < belts.stern;
                assert!(
                    if inside { hidden > 0.2 } else { hidden < 0.501 },
                    "{id}: hides {hidden} at {at}, inside its belts: {inside}"
                );
                if [low.x, high.x].contains(&at.x) || [low.z, high.z].contains(&at.z) {
                    assert!(hidden < 0.01, "{id}: ends at {at} hiding {hidden}");
                }
            }
            let corners: Vec<Vec3> = (patch.indices().expect("a patch has triangles").iter())
                .map(|corner| Vec3::from(places[corner]))
                .collect();
            for &[a, b, c] in corners.as_chunks().0 {
                assert!((b - a).cross(c - a).y > 0.0, "{id}: {a} {b} {c} face down");
            }
        }
    }
}
