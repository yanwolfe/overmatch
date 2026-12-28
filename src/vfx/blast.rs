//! The game's effects: the cloud a blast throws. View only (ADR-0014).

use bevy::prelude::*;

mod draw;

/// Every cloud in the air.
#[derive(Resource, Default)]
struct Blasts {
    live: Vec<Blast>,
    seen: usize,
}

struct Blast {
    at: Vec3,
    since: f32,
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Blasts>()
        .add_plugins(draw::plugin)
        .add_observer(throw);
}

fn throw(impact: On<crate::ballistics::Impact>, time: Res<Time>, mut blasts: ResMut<Blasts>) {
    let now = time.elapsed_secs();
    blasts.live.retain(|blast| now - blast.since < 5.0);
    blasts.seen += 1;
    if blasts.seen % 3 != 1 {
        return; // The first of three: the others show what stands before it and behind.
    }
    blasts.live.push(Blast {
        at: impact.position,
        since: now,
    });
}
