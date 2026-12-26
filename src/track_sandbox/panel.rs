//! The `track_sandbox` control panel — one clickable egui `SidePanel` carrying every non-driving
//! control the sandbox has.
//!
//! Compiled ONLY under the `dev_ui` feature (`cargo run --bin track_sandbox --features dev_ui`), so
//! `bevy_egui` never lands in the shipping client — the whole reason the panel is its own module
//! behind a `#[cfg]` in `mod.rs` rather than folded into `suspension_viz`.
//!
//! # Change-tick discipline
//!
//! Systems react to a change of [`VizLayers`], so this panel NEVER hands egui `&mut resource.field`:
//! it copies each mutable resource into a local, draws every widget against the local, and writes
//! the resource back only when the local actually differs. Every value it writes is
//! `Copy + PartialEq` for exactly that pattern.
//!
//! A tuning is one of those locals. It leaves the panel as [`Retune`], held while a slider or a
//! text field is in hand. A refused one leaves the rig's kind, and with it the widgets, where they
//! were.
//!
//! The panel runs in `EguiPrimaryContextPass` (mandatory for bevy_egui's multi-pass
//! primary context) and publishes egui's focus state into [`PanelWantsInput`] so `mod.rs` gates the
//! driving/camera input off while a widget is focused.

use avian3d::prelude::LinearVelocity;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy_egui::{EguiContexts, EguiPlugin, EguiPrimaryContextPass, egui};

use super::belt::ViewPerf;
use super::derive;
use super::rig_geom::DroopLimiter;
use super::suspension_viz::SuspensionViz;
use super::{
    Hull, MeshState, ONE_HULL, PanelWantsInput, ResetRequested, Retune, Tuning, VizLayers,
    VolumeState, weight_n,
};
use crate::battle_mode::Lineup;
use crate::kind::Kind;
use crate::track::side::Side;
use crate::track::sim::{TrackContacts, TrackDrive};

pub(super) fn plugin(app: &mut App) {
    app.add_plugins(EguiPlugin::default())
        // The primary context runs multi-pass in 0.41, so UI MUST be drawn in this schedule.
        .add_systems(EguiPrimaryContextPass, panel);
}

/// The resources the panel WRITES, as one bundle.
#[derive(SystemParam)]
struct Write<'w> {
    retune: ResMut<'w, Retune>,
    layers: ResMut<'w, VizLayers>,
    viz: ResMut<'w, SuspensionViz>,
    reset: ResMut<'w, ResetRequested>,
    want: ResMut<'w, PanelWantsInput>,
}

/// The rig as the panel reads it.
type Rig<'a> = (
    &'a Transform,
    &'a LinearVelocity,
    &'a TrackContacts,
    &'a TrackDrive,
    &'a Kind,
);

const WARN: egui::Color32 = egui::Color32::from_rgb(235, 90, 70);
const CHAIN: egui::Color32 = egui::Color32::from_rgb(230, 180, 60);
const OK: egui::Color32 = egui::Color32::from_rgb(120, 210, 140);

fn panel(
    mut contexts: EguiContexts,
    mut w: Write,
    lineup: Res<Lineup>,
    view_perf: Res<ViewPerf>,
    hull: Query<Rig, With<Hull>>,
) {
    let ctx = match contexts.ctx_mut() {
        Ok(ctx) => ctx,
        Err(bevy::ecs::query::QuerySingleError::NoEntities(_)) => return, // Egui's primary context is not initialized yet (or this is a GPU-less harness).
        Err(bevy::ecs::query::QuerySingleError::MultipleEntities(_)) => {
            panic!("the sandbox declares exactly one primary egui context")
        }
    };

    // Publish egui's focus so `mod.rs` suppresses driving/camera input while a widget is active.
    // Write-on-change to keep `PanelWantsInput` from being marked changed every frame. (egui 0.35
    // renamed these `egui_wants_*_input`.)
    let (kb, ptr) = (
        ctx.egui_wants_keyboard_input(),
        ctx.egui_wants_pointer_input(),
    );
    if w.want.keyboard != kb {
        w.want.keyboard = kb;
    }
    if w.want.pointer != ptr {
        w.want.pointer = ptr;
    }

    // egui 0.35 shows panels INTO a `Ui`, not directly onto the context, so build the
    // full-viewport background `Ui` the panel lays out inside (the bevy_egui `side_panel` example
    // pattern).
    let mut viewport = egui::Ui::new(
        ctx.clone(),
        "track_sandbox_viewport".into(),
        egui::UiBuilder::new()
            .layer_id(egui::LayerId::background())
            .max_rect(ctx.viewport_rect()),
    );

    let rig = hull.single().expect(ONE_HULL);
    let kind = rig.4;

    // Local working copies — every widget edits THESE, never the resources (change-tick discipline).
    let mut tuning = w.retune.shown(kind);
    let mut layers = *w.layers;
    let mut viz = *w.viz;
    let mut do_reset = false;

    egui::Panel::left("track_sandbox_panel")
        .resizable(false)
        .default_size(310.0)
        .show(&mut viewport, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.heading("Track sandbox");

                egui::CollapsingHeader::new("Tune")
                    .default_open(true)
                    .show(ui, |ui| {
                        tune_section(ui, kind, &mut tuning);
                        if ui.button("Reset to RON").clicked() {
                            tuning = Tuning::of(lineup.deal(0).sheet());
                        }
                    });

                egui::CollapsingHeader::new("Layers")
                    .default_open(false)
                    .show(ui, |ui| layers_section(ui, &mut layers, &mut viz));

                egui::CollapsingHeader::new("Telemetry")
                    .default_open(false)
                    .show(ui, |ui| telemetry_section(ui, rig, &view_perf));

                egui::CollapsingHeader::new("Scene")
                    .default_open(false)
                    .show(ui, |ui| {
                        if ui.button("Reset tank (cycles spots)").clicked() {
                            do_reset = true;
                        }
                    });
            });
        });

    // Write-backs — resources are touched ONLY on a real change.
    let in_hand = ctx.egui_is_using_pointer() || ctx.text_edit_focused();
    w.retune.set_if_neq(if tuning == Tuning::of(kind.sheet()) {
        Retune::Settled
    } else if in_hand {
        Retune::Held(tuning)
    } else {
        Retune::Asked(tuning)
    });
    if layers != *w.layers {
        *w.layers = layers;
    }
    if viz != *w.viz {
        *w.viz = viz;
    }
    if do_reset {
        w.reset.0 = true;
    }
}

/// Ride-frequency / damping / bump-stop sliders, the link-count stepper (one repeat of the shoe list a
/// step) with its feasible window and verdict, and the read-only derived values, over the panel's
/// LOCAL `tuning` of the rig's `kind`.
fn tune_section(ui: &mut egui::Ui, kind: &Kind, tuning: &mut Tuning) {
    let knobs = &mut tuning.suspension;
    ui.add(egui::Slider::new(&mut knobs.ride_frequency, 0.6..=2.5).text("ride freq (Hz)"));
    ui.add(egui::Slider::new(&mut knobs.damping_ratio, 0.1..=1.0).text("damping ratio"));
    ui.add(egui::Slider::new(&mut knobs.bump_stop, 0.05..=0.35).text("bump stop (m)"));

    // Link count: a stepper (the `;`/`'` keys write the SAME intent), with the shown knobs' feasible
    // window beside it and a coloured verdict below. The kind's check refuses a step out of it.
    let gear = kind.running_gear();
    let geom = gear.geometry();
    let window = geom.link_window(knobs);
    let repeat = kind.sheet().track.shoes.len();
    ui.horizontal(|ui| {
        ui.label("link count");
        if ui.button("-").clicked() {
            tuning.link_count = tuning.link_count.saturating_sub(repeat);
        }
        ui.monospace(format!("{:>3}", tuning.link_count));
        if ui.button("+").clicked() {
            tuning.link_count += repeat;
        }
        ui.label(format!("feasible {}..{}", window.n_min, window.n_max));
    });
    let (color, verdict) = match window.limiter {
        DroopLimiter::Impossible => (
            WARN,
            format!("INFEASIBLE - loop too short ({:+.2} m)", window.slack_rest),
        ),
        DroopLimiter::Chain => (
            CHAIN,
            format!("chain-limited (slack {:+.2} m)", window.slack_rest),
        ),
        DroopLimiter::Spring => (
            OK,
            format!("spring-limited (slack {:+.2} m)", window.slack_rest),
        ),
    };
    ui.colored_label(color, verdict);

    ui.separator();
    // Read-only derived values: the travel of the shown knobs, the support law of the rig's kind.
    let knobs = &tuning.suspension;
    let droop = geom.droop_travel(knobs);
    let tag = if droop.chain_limited() {
        "CHAIN-limited"
    } else {
        "spring-limited"
    };
    ui.monospace(format!(
        "free travel  {:>5.0} mm  ({tag})",
        droop.effective * 1e3
    ));
    ui.monospace(format!(
        "static defl  {:>5.0} mm",
        derive::static_deflection(knobs.ride_frequency) * 1e3
    ));
    let law = gear.params();
    ui.monospace(format!(
        "stiffness    {:>5.0} kN/m per m",
        law.support_stiffness_per_m / 1e3
    ));
    ui.monospace(format!(
        "damping      {:>5.2} kN.s/m per m",
        law.support_damping_per_m / 1e3
    ));
}

/// A segmented control row for a [`MeshState`] category — the solid/x-ray/hidden loop as a strip of
/// `SelectableLabel`s over the panel's LOCAL copy (write-on-change is enforced in [`panel`]).
fn mesh_state_row(ui: &mut egui::Ui, label: &str, state: &mut MeshState) {
    ui.horizontal(|ui| {
        ui.label(label);
        for option in MeshState::ALL {
            if ui
                .selectable_label(*state == option, option.label())
                .clicked()
            {
                *state = option;
            }
        }
    });
}

/// A segmented control row for a [`VolumeState`] category — off / on-top / solid / x-ray.
fn volume_state_row(ui: &mut egui::Ui, label: &str, state: &mut VolumeState) {
    ui.horizontal(|ui| {
        ui.label(label);
        for option in VolumeState::ALL {
            if ui
                .selectable_label(*state == option, option.label())
                .clicked()
            {
                *state = option;
            }
        }
    });
}

/// The layer groups — Render meshes (multi-state hull, the moving-sim bools), the Volumes (the
/// `*_Collider` / `*_Ballistic` inspection layers), and Debug overlays — over the panel's LOCAL
/// [`VizLayers`] / [`SuspensionViz`] copies. Multi-state categories are segmented controls; the
/// moving-simulation views (running gear, wheels, links, belt line) and the debug overlays stay
/// checkboxes.
fn layers_section(ui: &mut egui::Ui, layers: &mut VizLayers, viz: &mut SuspensionViz) {
    ui.label("Render");
    mesh_state_row(ui, "hull model", &mut layers.hull);
    mesh_state_row(ui, "world", &mut layers.world);
    ui.checkbox(&mut layers.running_gear, "running gear (driven)");
    ui.checkbox(&mut layers.wheels, "wheel meshes");
    ui.checkbox(&mut layers.links, "track links");
    ui.checkbox(&mut layers.belt_line, "belt line");

    ui.separator();
    ui.label("Volumes");
    volume_state_row(ui, "collider proxies", &mut layers.collider_volumes);
    volume_state_row(ui, "ballistic volumes", &mut layers.ballistic_volumes);

    ui.separator();
    ui.label("Debug overlays");
    ui.checkbox(&mut viz.rest_route, "rest route (orange)");
    ui.checkbox(&mut viz.droop_route, "droop route (green)");
    ui.checkbox(&mut viz.compression_route, "compression route (red)");
    ui.checkbox(&mut viz.wheels, "wheel circles");
    ui.checkbox(&mut viz.sprocket, "sprocket tooth ring");
    ui.horizontal(|ui| {
        ui.label("grip sampler");
        if ui.button(viz.grip.label()).clicked() {
            viz.grip = viz.grip.next();
        }
    });
    ui.checkbox(&mut layers.outer, "outer belt line");
    ui.checkbox(&mut layers.hubs, "hub markers");
    ui.checkbox(&mut layers.dots, "contact dots");
    ui.checkbox(&mut layers.normals, "contact normals");
    ui.checkbox(&mut layers.forces, "force arrows");
    ui.checkbox(&mut layers.casts, "cast stations");
    ui.checkbox(&mut layers.reference, "reference loop");
    ui.checkbox(&mut layers.colliders, "physics colliders");
}

/// Live read-out: hull speed, per-track belt speed, and per-side contact station count / load /
/// %-weight / mean slip. Monospace so the columns line up.
fn telemetry_section(
    ui: &mut egui::Ui,
    (transform, velocity, contacts, drive, kind): Rig,
    view_perf: &ViewPerf,
) {
    let speed = velocity.0.dot(transform.forward().into());
    ui.monospace(format!(
        "speed  {speed:>6.2} m/s  {:>6.1} km/h",
        speed * 3.6
    ));
    for (label, side) in [("L", Side::Left), ("R", Side::Right)] {
        let speed = drive.sides[side.index()].speed;
        ui.monospace(format!("belt {label} {speed:>6.2} m/s"));
    }

    let weight = weight_n(kind);
    ui.separator();
    ui.monospace("side  sta   load   %w  slip");
    for side in Side::ALL {
        let contacts = &contacts.0[side.index()];
        let n = contacts.len();
        let load: f32 = contacts.iter().map(|c| c.load).sum();
        let slip = if n > 0 {
            contacts.iter().map(|c| c.slip.abs()).sum::<f32>() / n as f32
        } else {
            0.0
        };
        let pct = 100.0 * load / weight;
        ui.monospace(format!(
            "{:<5} {n:>2}  {:>5.0}kN {pct:>3.0} {slip:>5.2}",
            format!("{side:?}"),
            load / 1e3,
        ));
    }

    // Track-view cost (µs/frame, cumulative avg for ONE tank — the game pays it per rendered tank).
    ui.separator();
    ui.monospace(format!(
        "view cost (1 tank)  {:>6.0} µs/frame",
        view_perf.wrap_us
    ));
}
