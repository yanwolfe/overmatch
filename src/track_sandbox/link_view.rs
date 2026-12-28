//! The sandbox's adapter onto the shared TRACK-LINK render layer ([`crate::track::link_view`]).
//!
//! Everything about the shoes themselves — reading them off the glb, hiding them there, the scale
//! contract, the canonical pin frame, the mirrored left-side meshes, the frame table and its
//! phase-rotated link↔station map, and the belt's GPU draw — lives in the shared modules, because
//! the game draws the SAME shoes from the SAME [`Look`] and two copies of that is two answers to
//! "what does this tank's track look like".
//!
//! What is genuinely the sandbox's is here and only here: the station source
//! ([`super::ConformedBelts`], rewritten every frame by the wrap view), the LIVE link count (a
//! retune gives the running rig another kind, so each belt's table and draw follow it), and the
//! `links` visibility switch — which writes `Visible`/`Hidden` EXPLICITLY rather than `Inherited`,
//! because hiding the hull model must leave the track on screen (the tooth-mesh view).

use bevy::prelude::*;

use crate::kind::{Kind, Look};
use crate::tank_slot::Slot;
use crate::track::belt_draw::BeltAssets;
use crate::track::link_view::{BeltFrames, ShoeBelt, Stragglers, spawn_belt};

use super::{ConformedBelts, Hull, ONE_HULL, PerSide, Side, VizLayers};

pub(crate) fn plugin(app: &mut App) {
    app.init_resource::<LinkPool>()
        // The belts' draw and the bare shoes' hiding: shared with the game, mounted once per binary.
        .add_plugins(crate::track::link_view::plugin)
        .add_systems(
            Update,
            (
                // The hull model carries the look from the frame its glb is shown.
                sync_link_pool.run_if(any_with_component::<Look>),
                // The stations come from `ConformedBelts`, which the view system rewrites every
                // frame — so the table must land after it, or the shoes would render one frame of
                // lag behind the line drawn through them.
                place_links
                    .after(super::belt::conform_belts_field)
                    .after(sync_link_pool),
            ),
        );
}

/// Each side's belt entity, once the model has landed.
#[derive(Resource, Default)]
struct LinkPool(PerSide<Option<Entity>>);

/// Keep each side's belt the size of the material loop.
///
/// The link count is LIVE, so a count change resizes the belt's table in place and gives the belt a
/// draw of the new size: the repeated mesh of that count, and a block of the shared table sized to
/// it.
fn sync_link_pool(
    mut commands: Commands,
    shown: Query<(&Look, &Slot)>,
    hull: Query<(Entity, &Kind), With<Hull>>,
    mut belts: Query<&mut BeltFrames>,
    mut assets: BeltAssets,
    mut pool: ResMut<LinkPool>,
) {
    let (hull, kind) = hull.single().expect(ONE_HULL);
    let geom = kind.running_gear().geometry();
    let (look, tank) = (shown.single()).expect("the sandbox shows one tank model");
    let (shoes, want) = (look.shoes(), geom.link_count);
    for side in Side::ALL {
        let slot = pool.0.get_mut(side);
        match *slot {
            None => {
                let frames = BeltFrames::new(shoes.frame(side), geom.link_center_x(side), want);
                let draw = assets.draw(shoes, side, &frames, tank);
                *slot = Some(spawn_belt(&mut commands, look, side, hull, frames, draw));
            }
            Some(belt) => {
                let mut frames = belts
                    .get_mut(belt)
                    .expect("the pool’s belt entities live with the sandbox hull");
                if frames.count() == want {
                    continue;
                }
                frames.resize(want);
                let draw = assets.draw(shoes, side, &frames, tank);
                commands.entity(belt).insert(draw);
            }
        }
    }
}

/// Lay every belt's table on this frame's stations.
///
/// The stations are [`super::ConformedBelts`] — the kinematic-wrap view's joints, resampled at the
/// link pitch this frame — so the layer draws the model on real shoes rather than on a polyline, and
/// the articulation and scroll show up as the track itself. In HULL-LOCAL space because the belts
/// are children of the hull: the hull's own transform (physics-interpolated) then carries them, so
/// a shoe can never lag or lead the tank it is bolted to by a frame. A link no station reaches
/// (the frame a link-count bump grows the table before the belt resamples) is parked below the
/// belt rather than left hanging in the air.
fn place_links(
    pool: Res<LinkPool>,
    belts: Res<ConformedBelts>,
    hull: Query<(&crate::track::sim::TrackDrive, &Kind), With<Hull>>,
    viz: Res<VizLayers>,
    mut tables: Query<(&mut BeltFrames, &mut Visibility), With<ShoeBelt>>,
    // One reusable station buffer: `ConformedBelts` carries world positions alongside the
    // side-plane ones, and the shared fit wants the side-plane points on their own.
    mut stations: Local<Vec<Vec2>>,
) {
    let (drive, kind) = hull.single().expect(ONE_HULL);
    let pitch = kind.running_gear().geometry().pitch;
    for side in Side::ALL {
        let Some(belt) = *pool.0.get(side) else {
            continue; // The view glb is still loading.
        };
        let (mut frames, mut visibility) = tables
            .get_mut(belt)
            .expect("the pool’s belt entities live with the sandbox hull");
        // EXPLICIT, never `Inherited`: the hull layer can hide the model the belts are children
        // of, and the track is exactly what you want left on screen when you switch the tank's
        // body off (the same override the wheel layer uses).
        visibility.set_if_neq(if viz.links {
            Visibility::Visible
        } else {
            Visibility::Hidden
        });
        if !viz.links {
            continue;
        }
        stations.clear();
        stations.extend(belts.get(side).iter().map(|s| s.local));
        if frames.bypass_change_detection().fit(
            &stations,
            drive.sides[side.index()].phase,
            pitch,
            Stragglers::Park,
        ) {
            frames.set_changed();
        }
    }
}
