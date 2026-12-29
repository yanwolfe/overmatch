//! Where the mouse is along a rail, for whatever is set by a knob on one.

use bevy::prelude::*;
use bevy::ui::{ComputedUiRenderTargetInfo, UiGlobalTransform, UiScale};

/// What tells of a rail's place on the screen.
pub(crate) type Lies = (
    &'static ComputedNode,
    &'static UiGlobalTransform,
    &'static ComputedUiRenderTargetInfo,
);

/// The share of `rail` that lies before `mouse`, the screen's logical pixels, whose end it keeps past it.
/// `None` until the rail is laid out.
pub(crate) fn share(
    mouse: Vec2,
    (rail, lies, screen): (
        &ComputedNode,
        &UiGlobalTransform,
        &ComputedUiRenderTargetInfo,
    ),
    ui_scale: &UiScale,
) -> Option<f32> {
    let mouse = mouse * screen.scale_factor() / ui_scale.0;
    Some((rail.normalize_point(*lies, mouse)?.x + 0.5).clamp(0.0, 1.0))
}
