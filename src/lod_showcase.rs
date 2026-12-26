//! Capture-plan `LodShowcase`: the rungs of a track belt, in pairs, at their actual switch distances.
//!
//! The scene flattens the shared terrain grid and omits scatter, then stages a controlled tank and
//! paired fine/coarse rungs. The belt's own selection owns the switches
//! ([`crate::track::link_view::TrackShoes::switches`]), so a rebuilt asset or a moved view profile
//! stages another scene with no edit here; the map extent owns the available range. Unreachable
//! switches are reported rather than moved.
//! [`LodClamp`] pins only this instrument's pairs. ADR-0036 owns the re-arm rationale.

use bevy::prelude::*;

use crate::track::link_view::{RungSwitch, ShoeBelt};
use crate::view::PlayerView;

/// Mount the showcase's runtime half — the shoe clamp and the one-shot camera aim.
///
/// The systems are mounted only when the capture plan selects the showcase.
pub fn plugin(app: &mut App) {
    if !enabled() {
        return;
    }
    app.add_systems(Update, (clamp_showcase_shoes, aim_camera_down_range));
}

/// Is this process running the LOD showcase?
///
/// Read by [`plugin`], by `tank::scenario`'s spawn (which lays out the pairs instead of the duel),
/// by `terrain_grid`'s decode (which flattens the world instead of loading it) and by `world`'s
/// scatter call (which skips the map's objects). Those four are the whole of its reach.
pub(crate) fn enabled() -> bool {
    matches!(
        crate::dev_capture::plan().and_then(|plan| plan.scene.demo),
        Some(crate::dev_capture::plan::Demo::LodShowcase)
    )
}

/// ASSUMED presentation spacing, metres: two broadside silhouettes straddle the sight line.
const LATERAL_HALF_M: f32 = 6.0;
/// ASSUMED presentation lane offset, metres: alternating lanes reduce mutual occlusion.
const LANE_OFFSET_M: f32 = 15.0;

/// ASSUMED staging margin: 5% of each half-extent. Start and reach derive from the live map.
#[derive(Clone, Copy)]
pub(crate) struct Stage {
    start: Vec2,
    reach: f32,
}

impl Stage {
    pub(crate) fn new(extent: crate::terrain_grid::TerrainExtent) -> Self {
        let half = extent.half_extent();
        assert!(
            half.is_finite() && half > 0.0,
            "the map load gate supplies a finite positive extent"
        );
        Self {
            start: Vec2::new(-0.95 * half, 0.0),
            reach: 1.9 * half,
        }
    }
}

/// One tank the showcase spawns.
pub(crate) struct ShowcaseTank {
    /// Its spawn point; Y comes from the live surface like every other spawn.
    pub(crate) xz: Vec2,
    /// Rotation about world up. The player faces down-range; the pairs stand broadside, which is
    /// [`Quat::IDENTITY`] here because the hull's longitudinal axis is its local Z and the sight
    /// line is X.
    pub(crate) yaw: Quat,
    /// Which rung to pin this tank's belts to, or `None` for the player (whose belts select
    /// normally — the player is the control, and its track is what the ladder does when nobody is
    /// interfering).
    pub(crate) clamp: Option<usize>,
    pub(crate) name: String,
    pub(crate) controlled: bool,
}

/// Pin the belts of this tank to one rung, whatever distance they are at.
///
/// On the tank ROOT, read by [`clamp_showcase_shoes`] through the belt's ancestors — so it survives
/// the rig binding, rebinding, and the belt's pool being rebuilt, none of which the showcase knows
/// about or should.
#[derive(Component, Clone, Copy)]
pub(crate) struct LodClamp(pub(crate) usize);

/// The switches inside the declared map's interval, each staged at its exact distance, and the ones
/// past its reach.
fn staged(switches: &[RungSwitch], stage: Stage) -> (Vec<RungSwitch>, Vec<RungSwitch>) {
    (switches.iter()).partition(|switch| switch.at_m <= stage.reach)
}

/// Which lane the `slot`-th staged pair stands in, out of `staged`: the world Z its two tanks
/// straddle. See [`LANE_OFFSET_M`].
///
/// The sign ALTERNATES and the magnitude FALLS OFF with the slot, and both halves are load-bearing.
/// Occlusion is angular: a pair at range R covers `atan((z ± h) / R)` about the sight line, and that
/// span shrinks as R grows — so two pairs at the same lateral offset on the same side always overlap,
/// the far one hiding inside the near one's span. Standing the NEAREST pair furthest off the line and
/// each following one nearer to it is what keeps the intervals disjoint for any number of pairs.
fn pair_lane_z(slot: usize, staged: usize) -> f32 {
    let magnitude = 2.0 * LANE_OFFSET_M * (staged - slot) as f32 / staged.max(1) as f32;
    if slot.is_multiple_of(2) {
        magnitude
    } else {
        -magnitude
    }
}

/// The whole scene: the player first, then two tanks per staged switch.
///
/// A pure function of the switches: no window, world or asset load.
pub(crate) fn layout(switches: &[RungSwitch], stage: Stage) -> Vec<ShowcaseTank> {
    // Down-range is +X and the camera looks along it, so the hull (whose forward is its local −Z,
    // bevy's convention) has to be yawed a quarter turn. The PAIRS keep the identity rotation on
    // purpose: it leaves their longitudinal axis on Z, broadside to the sight line, which is the
    // pose that shows a whole track run instead of a nose.
    let down_range = Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2);
    let mut tanks = vec![ShowcaseTank {
        xz: stage.start,
        yaw: down_range,
        clamp: None,
        name: "Player".to_string(),
        controlled: true,
    }];
    let (pairs, _) = staged(switches, stage);
    for (slot, pair) in pairs.iter().enumerate() {
        let lane = pair_lane_z(slot, pairs.len());
        let range = pair.at_m;
        // LEFT is the FINER rung, and left is −Z: with +X forward and +Y up, `left = up × forward`
        // = Y × X = −Z. Fine on the left every time, so a sweep down the range is read the same way
        // at every pair rather than remembered per pair.
        for (side, rung) in [(-1.0, pair.from), (1.0, pair.to)] {
            tanks.push(ShowcaseTank {
                xz: stage.start + Vec2::new(range, lane + side * LATERAL_HALF_M),
                yaw: Quat::IDENTITY,
                clamp: Some(rung),
                name: format!("LOD{rung} @ {range:.0} m"),
                controlled: false,
            });
        }
    }
    tanks
}

/// The legend, one line per switch: where its pair stands and which two rungs are standing there,
/// with the certified deviation a person is asked to judge.
///
/// Written as text rather than logged here so the spawn can emit it beside the tanks it describes —
/// a legend in a different part of the log from the scene it labels is a legend nobody reads.
pub(crate) fn legend(switches: &[RungSwitch], stage: Stage) -> Vec<String> {
    let (pairs, unreachable) = staged(switches, stage);
    let standing = pairs.iter().enumerate().map(|(slot, pair)| {
        let RungSwitch {
            from,
            to,
            at_m,
            deviation_mm,
        } = pair;
        let side = if pair_lane_z(slot, pairs.len()) < 0.0 {
            "left"
        } else {
            "right"
        };
        format!(
            "lod showcase: L{from}|L{to} pair at {at_m:.1} m, {side} of the sight line — LEFT \
             L{from}, RIGHT L{to} ({deviation_mm:.3} mm certified deviation)"
        )
    });
    let missing = unreachable.iter().map(|RungSwitch { from, to, at_m, .. }| {
        format!(
            "lod showcase: L{from}|L{to} switches at {at_m:.1} m, past this map's {:.0} m reach — NOT \
             staged, because standing it at the edge would be a different comparison",
            stage.reach
        )
    });
    standing.chain(missing).collect()
}

/// Pin every clamped tank's belts to their tank's rung, as they appear.
///
/// `Added<ShoeBelt>` rather than a sweep: belts arrive when the rig binds, and a rig rebind despawns
/// them and spawns fresh ones, so the added filter covers the whole lifetime while costing an empty
/// query every frame after the first.
///
/// The clamp is looked up through the ANCESTORS rather than passed down from the spawn, for the
/// same reason `render_policy` resolves scopes that way: the showcase does not know how many frames
/// deep `track::view` parents its pool, and should not have to.
fn clamp_showcase_shoes(
    mut belts: Query<(Entity, &mut ShoeBelt), Added<ShoeBelt>>,
    parents: Query<&ChildOf>,
    clamps: Query<&LodClamp>,
) {
    for (entity, mut belt) in &mut belts {
        let mut node = Some(entity);
        let mut clamp = None;
        while let Some(current) = node {
            if let Ok(found) = clamps.get(current) {
                clamp = Some(found.0);
                break;
            }
            node = parents.get(current).ok().map(ChildOf::parent);
        }
        if let Some(clamp) = clamp {
            belt.pin(clamp);
        }
    }
}

/// Point the camera down-range once, on the first frame it exists.
///
/// `camera::spawn_camera` aims at the duel's own geometry, which is 500 m away and 90° off here, so
/// without this the showcase opens looking at empty grass and the first thing anyone does is hunt
/// for the tanks. Writing the ROTATION is enough and is not fought over: the orbit camera reads its
/// yaw and pitch back off the transform each frame (there is no stored orientation) and writes only
/// the translation, so a single write survives until the mouse moves.
fn aim_camera_down_range(
    mut done: Local<bool>,
    mut camera: Query<&mut Transform, With<PlayerView>>,
) {
    if *done {
        return;
    }
    let Ok(mut transform) = camera.single_mut() else {
        return;
    };
    // A bevy camera looks down its own −Z, so a −90° yaw puts that on +X.
    transform.rotation = Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2);
    *done = true;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The capture owner needs an exact-range comparison: changing map size must stage newly
    /// reachable switches without moving any distance to an old map edge, and each pair must be the
    /// two rungs that meet at its switch, a skipped rung staged nowhere.
    #[test]
    fn staging_follows_the_declared_extent_without_moving_switches() {
        let extent = |world_size_m| crate::terrain_grid::TerrainExtent {
            world_size_m,
            height_offset_m: 0.0,
            height_span_m: 0.0,
        };
        // FIXTURE DATA: no distance selects rung 1.
        let switches = [(0, 2, 400.0), (2, 3, 1100.0)].map(|(from, to, at_m)| RungSwitch {
            from,
            to,
            at_m,
            deviation_mm: 1.0,
        });
        let pairs = |world_size_m| {
            let tanks = layout(&switches, Stage::new(extent(world_size_m)));
            let start = tanks[0].xz.x;
            let pinned = tanks
                .iter()
                .filter_map(|tank| Some((tank.clamp?, tank.xz.x - start)));
            pinned.collect::<Vec<_>>()
        };
        assert_eq!(pairs(1000.0), [(0, 400.0), (2, 400.0)]);
        assert_eq!(
            pairs(1500.0),
            [(0, 400.0), (2, 400.0), (2, 1100.0), (3, 1100.0)]
        );
    }
}
