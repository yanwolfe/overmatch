//! The game's visual effects: what one picture may cost, however many fire. Only so many clouds stand and
//! only so many flashes cast shadows: those that show most from where the player looks. Which way they look
//! does not count, since they may turn. Those that stay are drawn alike at every distance (ADR-0023).

use std::f32::consts::PI;

use bevy::camera::visibility::VisibilitySystems;
use bevy::light::SimulationLightSystems;
use bevy::prelude::*;

use super::draw::drift;
use super::look::look;
use super::{Blast, Blasts, Filmed, Kind, LightOf};
use crate::camera::GunnerCameraPlaced;
use crate::view::PlayerView;

/// Resolution: this many clouds stand at once: a bound on what one picture costs. DERIVED: eight tanks that
/// each fire every 7 s and hit something keep some 26 standing, and a machine gun that does not stop 7 more:
/// 6 of smoke and 1 of fire alone.
pub(super) const MOST_CLOUDS: usize = 48;
/// Resolution: this many flashes cast shadows at once, or the picture's time would grow with the battle: each
/// is drawn round about, six times, and costs some 1 ms of the 8.3 on the slowest card we promise 120 pictures
/// a second (DERIVED, `landing-guns.md`, section 7). The rest shine without.
pub(super) const MOST_SHADOWS: usize = 3;
/// Resolution: a flash whose light comes no farther than the tank it lights casts none.
const SHADOWS_FROM_M: f32 = 10.0;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        PostUpdate,
        // After all that throws, with the eye where this picture is taken from, and before the lights are read.
        (keep_clouds, cast_shadows)
            .after(TransformSystems::Propagate)
            .after(GunnerCameraPlaced)
            .before(VisibilitySystems::UpdateFrusta)
            .before(SimulationLightSystems::UpdateBounds)
            .before(SimulationLightSystems::AssignLightsToClusters),
    );
}

/// The player's eye. None in a harness that draws nothing, where nothing costs anything.
fn eye(views: Query<&GlobalTransform, With<PlayerView>>) -> Option<Vec3> {
    (!views.is_empty()).then(|| {
        let view = views.single();
        (view.expect("exactly one camera declares PlayerView")).translation()
    })
}

fn keep_clouds(
    time: Res<Time<Virtual>>,
    views: Query<&GlobalTransform, With<PlayerView>>,
    mut blasts: ResMut<Blasts>,
) {
    let Some(eye) = eye(views) else { return };
    let clouds = blasts.live.iter().filter_map(|blast| match &blast.kind {
        Kind::Cloud(filmed) => Some((blast, filmed)),
        Kind::Jets { .. } | Kind::Flash(_) => None,
    });
    if clouds.clone().count() <= MOST_CLOUDS {
        return;
    }
    let now_s = time.elapsed_secs_f64();
    let mut clouds: Vec<_> = clouds
        .map(|(blast, filmed)| (blast.will_fill(filmed, eye, now_s), blast.name))
        .collect();
    // Of two alike the younger stays.
    clouds.sort_by(|a, b| b.0.total_cmp(&a.0).then(b.1.cmp(&a.1)));
    let gone = &clouds[MOST_CLOUDS..];
    (blasts.live).retain(|blast| gone.iter().all(|(_, name)| *name != blast.name));
}

/// By how much of the view a flash can light, which stays the same while it fades: no shadow comes and goes.
fn cast_shadows(
    views: Query<&GlobalTransform, With<PlayerView>>,
    mut lights: Query<(&LightOf, &Transform, &mut PointLight)>,
) {
    let Some(eye) = eye(views) else { return };
    let mut far_reaching: Vec<_> = (lights.iter_mut())
        .filter(|(.., light)| light.range > SHADOWS_FROM_M)
        .map(|(of, stands, light)| {
            let lit_m2 = PI * light.range * light.range;
            (share_of_view(lit_m2, stands.translation, eye), of.0, light)
        })
        .collect();
    far_reaching.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    for (place, (.., light)) in far_reaching.iter_mut().enumerate() {
        light.shadow_maps_enabled = place < MOST_SHADOWS;
    }
}

/// How much of all that can be seen from `eye` is taken up by what shows `across_m2` and stands `at`: all of
/// it to an eye inside.
fn share_of_view(across_m2: f32, at: Vec3, eye: Vec3) -> f32 {
    across_m2 / (PI * eye.distance_squared(at) + across_m2)
}

impl Blast {
    /// The most of the view from `eye` that its cloud `filmed` will fill from now on, 0..1: what it takes up,
    /// by how little is seen through it. What it fills now would not do: every cloud starts as a wisp.
    fn will_fill(&self, filmed: &Filmed, eye: Vec3, now_s: f64) -> f32 {
        let (film, life) = (filmed.pour.film(), look().life(filmed.pour));
        let age = self.age(now_s);
        let t = self.clock().at_size_1(self.size, age);
        let (at, thick) = (
            self.at + drift(filmed.pour, self.size, age),
            filmed.thick(age),
        );
        let to_come = film.frames.iter().enumerate().skip(film.at(t).0);
        let fills = to_come.map(|(nth, frame)| {
            let (low, high) = film.holds_m(frame);
            let side = high - low;
            // The mean over all ways to look at a box: a quarter of its surface, and its volume over that.
            let across_m2 = 0.5 * (side.x * side.y + side.y * side.z + side.z * side.x);
            let through_m = side.element_product() / across_m2;
            let covers = if filmed.fire > 0.0 && nth < film.burning as usize {
                1.0 // Fire outshines what is behind it.
            } else {
                1.0 - (-frame.dense * thick * life.left(frame.at_s.max(t)) * through_m).exp()
            };
            let middle = at + filmed.axes * (0.5 * (low + high)) * self.size;
            covers * share_of_view(across_m2 * self.size * self.size, middle, eye)
        });
        fills.fold(0.0, f32::max)
    }
}
