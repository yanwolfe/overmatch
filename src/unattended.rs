//! An unattended run: one nobody sits at, on a machine its owner may be working at. It never opens
//! the sound device (`sfx::output`), and a focus loss never pauses it
//! (`state::release_on_focus_lost`), so a scripted leg never stops halfway.
//! `OVERMATCH_UNATTENDED=1` asks for one on a window somebody can see (a visible frame-cost
//! measurement); a capture plan's frames imply one (`dev_capture`).

use bevy::prelude::*;

/// The variable that asks for an unattended run.
const VARIABLE: &str = "OVERMATCH_UNATTENDED";

/// Mounted by every windowed root (`crate::windowed_runtime`); inert unless [`VARIABLE`] is on.
pub(crate) fn plugin(app: &mut App) {
    if crate::env_flag(VARIABLE, false).unwrap_or_else(crate::refuse_start) {
        info!("unattended: {VARIABLE} — silent, a focus loss never pauses");
        mount(app);
    }
}

/// Nobody sits at this run. Inserted before the app starts, never removed.
#[derive(Resource)]
pub(crate) struct Unattended;

pub(crate) fn mount(app: &mut App) {
    app.insert_resource(Unattended);
}
