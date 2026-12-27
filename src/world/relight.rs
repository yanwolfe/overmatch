//! Another sky over the standing world, without a restart. What takes longer than a frame is worked out
//! beside the frames ([`Ahead`]); the rest is laid in one, so the sun, the hills' shadows and the light on
//! the ground change together.

use std::time::Instant;

use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on};

use crate::construction::view::crumbs::CrumbMaterial;
use crate::construction_surface::ConstructionMaterial;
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

/// A sky that is being worked out, or waits to be laid.
pub(crate) struct Ahead {
    sky: Sky,
    work: Task<Worked>,
}

/// What follows from a sky and the land under it.
struct Worked {
    shadow: Baked,
    maps: CubeMaps,
    ponds: Option<Ponds>,
}

/// Bring the world under the sky `now`; once it stands under it, have `soon` worked out for when it is
/// wanted. A world that needs neither pays for nothing.
pub(crate) fn follow(world: &mut World, ahead: &mut Option<Ahead>, now: Sky, soon: Sky) {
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
        lay(world, done.sky, block_on(done.work));
    }
}

fn begin(world: &World, sky: Sky) -> Ahead {
    const LAND: &str = "whoever follows a Battle's sky stands on its map's land since startup";
    let grid = world.get_resource::<HeightGrid>().expect(LAND).clone();
    let ground = world.get_resource::<GroundField>().expect(LAND).clone();
    let map = world.get_resource::<MapManifest>().expect(LAND).clone();
    let work = AsyncComputeTaskPool::get().spawn(async move {
        Worked {
            shadow: Baked::toward(&grid, sky.toward_sun()),
            maps: sky.cube_maps(),
            ponds: (ground.is_the_maps()).then(|| ponds::under(sky, &ground, &grid, &map)),
        }
    });
    Ahead { sky, work }
}

fn lay(world: &mut World, sky: Sky, worked: Worked) {
    let started = Instant::now();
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
    hand_over::<CrumbMaterial>(world, |crumb| {
        let crumb = &mut crumb.extension;
        (&mut crumb.terrain_shadow_field, &mut crumb.terrain_shadow)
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
    ponds::stand_anew(world, worked.ponds);
    crate::vfx::relight(world);
    info!(
        "sky: {} laid in {:.1} ms",
        sky.name(),
        started.elapsed().as_secs_f64() * 1000.0
    );
}
