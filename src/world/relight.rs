//! Another sky over the standing world, without a restart. What takes longer than a frame is worked out
//! beside the frames ([`Ahead`]); the rest is laid in one, so the sun, the hills' shadows and the light on
//! the ground change together. The log tells what that frame cost ([`Laid`]).

use std::time::{Duration, Instant};

use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on};

use crate::construction::view::crumbs::CrumbMaterial;
use crate::construction::view::joinery::GlassMaterial;
use crate::construction_surface::ConstructionMaterial;
use crate::grass::TuftMaterial;
use crate::ground_field::GroundField;
use crate::map::MapManifest;
use crate::ponds::{self, Ponds};
use crate::sky::{self, CubeMaps, Sky};
use crate::tank_surface::TankSurfaceMaterial;
use crate::terrain_blend::TerrainMaterial;
use crate::terrain_grid::HeightGrid;
use crate::terrain_shadow::{Baked, hand_over};
use crate::track::belt_draw::BeltMaterial;
use crate::vfx::MarkMaterial;

/// The world's way from one sky to the next.
#[derive(Default)]
pub(crate) struct Relight {
    ahead: Option<Ahead>,
    laid: Option<Laid>,
}

/// A sky that is being worked out, or waits to be laid.
struct Ahead {
    sky: Sky,
    work: Task<Worked>,
}

/// What follows from a sky and the land under it.
struct Worked {
    shadow: Baked,
    maps: CubeMaps,
    ponds: Option<Ponds>,
}

/// A sky just laid, until the log tells its cost.
struct Laid {
    sky: Sky,
    since: Instant,
    laying: Duration,
    /// The whole frame it was laid in, once that is over.
    frame: Option<Duration>,
}

impl Relight {
    /// Bring the world under the sky `now`; once it stands under it, have `soon` worked out for when it is
    /// wanted. A world that needs neither pays for nothing.
    pub(crate) fn follow(&mut self, world: &mut World, now: Sky, soon: Sky) {
        let ahead = &mut self.ahead;
        let standing = *world.resource::<Sky>();
        let next = if standing == now { soon } else { now };
        if standing == next {
            *ahead = None;
        } else if ahead.as_ref().is_none_or(|ahead| ahead.sky != next) {
            *ahead = Some(begin(world, next));
        }
        if next == now
            && let Some(done) = ahead.take_if(|ahead| ahead.work.is_finished())
        {
            let since = Instant::now();
            lay(world, done.sky, block_on(done.work));
            self.laid = Some(Laid {
                sky: done.sky,
                since,
                laying: since.elapsed(),
                frame: None,
            });
        }
    }

    /// Called at one place in every frame. A sky costs more than its laying: every material, mesh and picture
    /// it changed is taken up at the frame's end and by the renderer beside the next, whose own end waits for
    /// that.
    pub(crate) fn a_frame_on(&mut self) {
        let Some(laid) = &mut self.laid else {
            return;
        };
        let since = laid.since.elapsed();
        let Some(frame) = laid.frame else {
            laid.frame = Some(since);
            return;
        };
        let ms = |time: Duration| time.as_secs_f64() * 1000.0;
        info!(
            "sky: {} laid in {:.1} ms of a frame of {:.1} ms; the next took {:.1} ms",
            laid.sky.name(),
            ms(laid.laying),
            ms(frame),
            ms(since - frame),
        );
        self.laid = None;
    }
}

/// Have `sky` worked out on the threads Bevy keeps for work that outlasts a frame, a quarter of the cores and
/// four at most: a Battle may be fought meanwhile, and its frames run on others.
fn begin(world: &World, sky: Sky) -> Ahead {
    const LAND: &str = "whoever follows a Battle's sky stands on its map's land since startup";
    let grid = world.get_resource::<HeightGrid>().expect(LAND).clone();
    let ground = world.get_resource::<GroundField>().expect(LAND).clone();
    let map = world.get_resource::<MapManifest>().expect(LAND).clone();
    let pool = AsyncComputeTaskPool::get();
    let work = pool.spawn(async move {
        Worked {
            shadow: Baked::toward(&grid, sky.toward_sun(), pool),
            maps: sky.cube_maps(),
            ponds: (ground.is_the_maps()).then(|| ponds::under(sky, &ground, &grid, &map, pool)),
        }
    });
    Ahead { sky, work }
}

fn lay(world: &mut World, sky: Sky, worked: Worked) {
    sky::lay(world, sky, worked.maps);

    let shadow = worked
        .shadow
        .bound(&mut world.resource_mut::<Assets<Image>>());
    world.insert_resource(shadow);
    // Every material that binds the terrain shadow and outlives a sky; the ponds are made anew.
    hand_over::<TerrainMaterial>(world, |ground| {
        let ground = &mut ground.extension;
        (&mut ground.terrain_shadow_field, &mut ground.terrain_shadow)
    });
    hand_over::<ConstructionMaterial>(world, |wall| {
        let wall = &mut wall.extension;
        (&mut wall.terrain_shadow_field, &mut wall.terrain_shadow)
    });
    hand_over::<GlassMaterial>(world, |pane| {
        let pane = &mut pane.extension;
        (&mut pane.terrain_shadow_field, &mut pane.terrain_shadow)
    });
    hand_over::<CrumbMaterial>(world, |crumb| {
        let crumb = &mut crumb.extension;
        (&mut crumb.terrain_shadow_field, &mut crumb.terrain_shadow)
    });
    hand_over::<TuftMaterial>(world, |tufts| {
        let tufts = &mut tufts.extension;
        (&mut tufts.terrain_shadow_field, &mut tufts.terrain_shadow)
    });
    hand_over::<TankSurfaceMaterial>(world, |plate| {
        let plate = &mut plate.extension;
        (&mut plate.terrain_shadow_field, &mut plate.terrain_shadow)
    });
    hand_over::<BeltMaterial>(world, |belt| {
        let belt = &mut belt.extension;
        (&mut belt.terrain_shadow_field, &mut belt.terrain_shadow)
    });
    hand_over::<MarkMaterial>(world, |mark| {
        let mark = &mut mark.base.extension;
        (&mut mark.terrain_shadow_field, &mut mark.terrain_shadow)
    });

    crate::track_prints::set_weather(world, sky.ground_weather());
    crate::grass::set_weather(world, sky.ground_weather());
    ponds::stand_anew(world, worked.ponds);
    crate::vfx::relight(world);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::headless_test::{BOOT_LEASE, warm_up::drawn_battle};

    /// THE SKY THAT IS LAID IS THE BATTLE'S. What the results had made ready waits until its Battle is there,
    /// and is then laid at once; and when the Battle changes while a sky is worked out, that one is let go. The
    /// player relies on it: no light changes over the results, none late in the fight, and none twice.
    /// Mutants: the next sky laid as soon as it is done; work begun only where none is under way; work begun
    /// anew when the Battle it was for has come.
    #[test]
    fn the_sky_that_is_laid_is_the_battles() {
        let _lease = BOOT_LEASE
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut app = drawn_battle();
        app.update();
        let world = app.world_mut();
        let first = *world.resource::<Sky>();
        let [second, third] = Sky::others();
        let mut relight = Relight::default();
        let under = |world: &World, sky: Sky| *world.resource::<Sky>() == sky;
        let done = |relight: &Relight| {
            let ahead = relight.ahead.as_ref().expect("a sky is worked out");
            let started = Instant::now();
            while !ahead.work.is_finished() {
                assert!(started.elapsed().as_secs() < 60, "its work never ends");
                std::thread::sleep(Duration::from_millis(1));
            }
        };

        relight.follow(world, first, second);
        done(&relight);
        relight.follow(world, first, second);
        assert!(under(world, first), "the results still stand");
        relight.follow(world, second, second);
        assert!(under(world, second), "it was ready");

        relight.follow(world, third, third);
        relight.follow(world, first, first);
        done(&relight);
        relight.follow(world, first, first);
        assert!(under(world, first), "the sky of a Battle that is over");
    }
}
