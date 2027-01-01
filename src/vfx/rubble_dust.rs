//! Low dust over broken masonry, in the game's environment destruction (game state only): the
//! mortar a cracked joint and a crushed chunk lose to dust (`construction::view::crumbs`), drawn as
//! short-lived puffs where the joint opened and where a track's edges cross the chunk.
//!
//! The same on every graphics preset: dust can hide a tank, so no setting may thin it. One taste
//! turns matter into cloud (`rubble_dust.cloud_per_matter`). Dust gathers by nearness, and a place
//! shows one puff at a time: what is raised meanwhile waits for the next, or settles unseen.

use bevy::prelude::*;

use super::ViewRng;
use super::billboard::{
    BILLBOARD_CAP, Billboard, BillboardMaterials, BillboardRing, BillboardSpec, POWDER_CELLS,
    powder_flipbook, spawn_billboard,
};
use super::impact::{GROUND_MARK_CAP, ImpactAssets};
use super::look::{impact, rubble_dust as look};
use crate::substances::SurfaceFeedback;

/// Matter lost to dust at a place.
#[derive(Message, Clone, Copy, Debug)]
pub(crate) struct RubbleDust {
    /// World, m.
    pub(crate) at: Vec3,
    /// What it is blown out at, m/s; zero hangs where it is.
    pub(crate) blown: Vec3,
    /// Solid volume, m³.
    pub(crate) volume_m3: f32,
    /// The surface feedback of what it was, whose powder it shows.
    pub(crate) feedback: SurfaceFeedback,
}

/// Resolution: how many puffs live at once, which bounds overdraw.
pub(super) const RUBBLE_DUST_CAP: usize = 16;

/// Resolution: how wide a place is, m: dust raised within this of a haze's first part is of it, and one
/// puff at a time stands there. Under a belt's width, so that what each of its edges blows out is seen
/// beside it, and not halfway, under the sole.
const GATHER_M: f32 = 0.4;

/// The puffs, in a ring of their own so that a volley's effects cannot evict them, and the dust that
/// waits to be one.
#[derive(Resource)]
pub(super) struct RubbleDustRing {
    pub(super) puffs: BillboardRing,
    /// The place of the haze each live puff shows.
    shown: Vec<(Entity, Vec3)>,
    hazes: Vec<Haze>,
}

impl Default for RubbleDustRing {
    fn default() -> Self {
        Self {
            puffs: BillboardRing::new(BILLBOARD_CAP + GROUND_MARK_CAP, RUBBLE_DUST_CAP),
            shown: Vec::new(),
            hazes: Vec::new(),
        }
    }
}

/// Dust raised about one place that no puff shows yet.
struct Haze {
    /// Where its first part was raised.
    place: Vec3,
    volume_m3: f32,
    /// The sums of each part's place, and of what it is blown out at, by its volume.
    moment: Vec3,
    blown: Vec3,
    /// The first part's: one building's masonry.
    feedback: SurfaceFeedback,
    /// When the last part was raised, s.
    raised_s: f32,
}

/// Gather the dust raised since the last frame into hazes, then puff each that holds enough for the
/// smallest puff, has no puff near it and finds room. A live puff is never evicted for a new one.
#[expect(
    clippy::too_many_arguments,
    reason = "the one dust system: the dust in, the clock, the puffs alive, and what a billboard is spawned with"
)]
fn raise(
    mut raised: MessageReader<RubbleDust>,
    time: Res<Time>,
    assets: Res<ImpactAssets>,
    alive: Query<(), With<Billboard>>,
    mut materials: BillboardMaterials,
    mut ring: ResMut<RubbleDustRing>,
    mut rng: ResMut<ViewRng>,
    mut commands: Commands,
) {
    let look = look();
    let now = time.elapsed_secs();
    let RubbleDustRing {
        puffs,
        shown,
        hazes,
    } = &mut *ring;
    for dust in raised.read() {
        let moment = dust.at * dust.volume_m3;
        match hazes
            .iter_mut()
            .find(|haze| haze.place.distance(dust.at) < GATHER_M)
        {
            Some(haze) => {
                haze.volume_m3 += dust.volume_m3;
                haze.moment += moment;
                haze.blown += dust.blown * dust.volume_m3;
                haze.raised_s = now;
            }
            None => hazes.push(Haze {
                place: dust.at,
                volume_m3: dust.volume_m3,
                moment,
                blown: dust.blown * dust.volume_m3,
                feedback: dust.feedback,
                raised_s: now,
            }),
        }
    }
    let cloud = |radius: f32| 4.0 / 3.0 * std::f32::consts::PI * radius.powi(3);
    shown.retain(|&(puff, _)| alive.contains(puff));
    let mut room = puffs.room(|puff| alive.contains(puff));
    hazes.retain(|haze| {
        let volume = haze.volume_m3 * look.cloud_per_matter;
        let taken = (shown.iter()).any(|(_, up)| up.distance(haze.place) < GATHER_M);
        if volume < cloud(look.radius_m.0) || taken || room == 0 {
            // What has waited out the longest puff has settled.
            return now - haze.raised_s < look.lifetime_s.1;
        }
        room -= 1;
        let radius = (volume / cloud(1.0)).cbrt().min(look.radius_m.1);
        let mut material = assets.dust_material(assets.powder_lut(haze.feedback));
        (material.params.fade.y, material.params.fade.w) = (look.sharpness, look.alpha);
        let start_size = 2.0 * radius * look.birth_scale;
        let blown = haze.blown / haze.volume_m3;
        let puff = spawn_billboard(
            &mut commands,
            &mut materials,
            puffs,
            assets.quad.clone(),
            BillboardSpec {
                material,
                lifetime: rng.range(look.lifetime_s.0, look.lifetime_s.1),
                // The middle of its matter, clear of the faces it lies on and comes from, which would
                // cut it.
                origin: haze.moment / haze.volume_m3
                    + (Vec3::Y + blown.normalize_or_zero()) * (start_size * 0.5),
                drift: blown + Vec3::Y * look.rise_mps,
                frames: POWDER_CELLS,
                flipbook: powder_flipbook(&mut rng, impact().dust_frame_rate),
                start_size,
                end_size: 2.0 * radius,
                aspect: Vec3::ONE,
                roll: rng.range(0.0, std::f32::consts::TAU),
                spin: rng.range(-impact().dust_spin_max, impact().dust_spin_max),
                erosion_end: look.erosion_end,
                rotation: None,
            },
        );
        shown.push((puff, haze.place));
        false
    });
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<RubbleDustRing>()
        .add_message::<RubbleDust>()
        .add_systems(Update, raise);
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use bevy::render::storage::ShaderBuffer;

    use super::*;
    use crate::vfx::billboard::{BillboardFamilies, VfxBillboardMaterial};

    /// A PLACE SHOWS ONE PUFF, AND NO PUFF CUTS ANOTHER SHORT, however many crumbs land at once and
    /// at whatever height the ground lies: a puff a crumb stacks to an opaque wall that hides a tank,
    /// and one that evicts another flickers.
    #[test]
    fn a_place_shows_one_puff_and_none_is_evicted_alive() {
        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<Image>>()
            .init_resource::<Assets<VfxBillboardMaterial>>()
            .init_resource::<Assets<ShaderBuffer>>()
            .init_resource::<BillboardFamilies>()
            .init_resource::<Time>()
            .insert_resource(ViewRng::seeded(42))
            .insert_resource(ImpactAssets::test_stub());
        plugin(&mut app);
        // Fixture: crumbs about places as far apart as dust gathers, over and under a whole metre of
        // height, each crumb enough for a puff.
        let land = |app: &mut App, places: std::ops::Range<usize>| -> BTreeSet<Entity> {
            for x in places {
                for (crumb, y) in [0.95, 1.05, 0.95, 1.05].into_iter().enumerate() {
                    app.world_mut().write_message(RubbleDust {
                        at: Vec3::new(x as f32 + 0.1 * crumb as f32, y, 0.0) * GATHER_M,
                        blown: Vec3::ZERO,
                        volume_m3: 1.0,
                        feedback: SurfaceFeedback::fixture(),
                    });
                }
            }
            app.update();
            let mut puffs = app.world_mut().query_filtered::<Entity, With<Billboard>>();
            puffs.iter(app.world()).collect()
        };
        let first = land(&mut app, 0..1);
        assert_eq!(first.len(), 1, "four crumbs, one place");
        assert_eq!(land(&mut app, 0..1), first, "its puff is still up");
        let full = land(&mut app, 1..4 * RUBBLE_DUST_CAP);
        assert_eq!(full.len(), RUBBLE_DUST_CAP);
        assert!(first.is_subset(&full));
        assert_eq!(land(&mut app, 40..60), full, "no place, no new puff");
    }
}
