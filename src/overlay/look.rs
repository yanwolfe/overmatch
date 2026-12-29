//! Required overlay, lobby and match-action presentation, admitted before those surfaces mount.

use crate::provenance::{Sourced, from_shipped_str};
use bevy::prelude::Color;

const FILE: &str = "assets/ui/overlay.ron";

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Look {
    pub menu_scrim_srgba: Sourced<(u8, u8, u8, u8)>,
    pub connect_scrim_srgba: Sourced<[f32; 4]>,
    pub joining_scrim_srgba: Sourced<[f32; 4]>,
    pub action_button: ActionButton,
    pub leave_match: LeaveMatch,
    pub lobby: Lobby,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ActionButton {
    pub padding_x_px: Sourced<f32>,
    pub padding_y_px: Sourced<f32>,
    pub radius_px: Sourced<f32>,
    pub label_px: Sourced<f32>,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LeaveMatch {
    pub bottom_percent: Sourced<f32>,
    pub button_srgba: Sourced<[f32; 4]>,
    pub button_hover_srgba: Sourced<[f32; 4]>,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Lobby {
    pub margin_px: Sourced<f32>,
    pub strip_padding_y_px: Sourced<f32>,
    pub strip_gap_px: Sourced<f32>,
    pub join_width_px: Sourced<f32>,
    pub said_px: Sourced<f32>,
    pub regions_width_px: Sourced<f32>,
    /// Width and height.
    pub server_px: Sourced<(f32, f32)>,
    pub server_gap_px: Sourced<f32>,
    pub server_edge_px: Sourced<f32>,
    pub server_light_px: Sourced<f32>,
    pub mark_px: Sourced<f32>,
    pub mark_off_edge_px: Sourced<f32>,
    pub list_width_px: Sourced<f32>,
    pub list_most_percent: Sourced<f32>,
    pub list_over_strip_px: Sourced<f32>,
    pub list_padding_px: Sourced<f32>,
    pub list_radius_px: Sourced<f32>,
    pub list_row_gap_px: Sourced<f32>,
    pub title_px: Sourced<f32>,
    pub tank_px: Sourced<f32>,
    pub arrow_width_px: Sourced<f32>,
    pub name_width_px: Sourced<f32>,
    pub dot_px: Sourced<f32>,
    pub dots_under_px: Sourced<f32>,
    pub dot_srgba: Sourced<[f32; 4]>,
    pub swatch_px: Sourced<f32>,
    pub swatch_gap_px: Sourced<f32>,
    pub swatch_edge_px: Sourced<f32>,
    pub swatch_edge_srgba: Sourced<[f32; 4]>,
    pub about_width_px: Sourced<f32>,
    pub about_px: Sourced<f32>,
    pub about_ring_px: Sourced<f32>,
    pub about_window_px: Sourced<f32>,
    pub about_wide_px: Sourced<f32>,
    pub about_photographs_share: Sourced<f32>,
    /// Its width in heights.
    pub photograph_shape: Sourced<f32>,
    pub small_photograph_px: Sourced<f32>,
    pub small_photograph_edge_px: Sourced<f32>,
    /// Sideways, and up and down.
    pub about_padding_px: Sourced<(f32, f32)>,
    pub popover_srgba: Sourced<[f32; 4]>,
    pub about_veil_srgba: Sourced<[f32; 4]>,
    pub strip_row_px: Sourced<f32>,
    pub strip_row_gap_px: Sourced<f32>,
    pub shells_width_px: Sourced<f32>,
    pub shells_gap_px: Sourced<f32>,
    pub shells_step_px: Sourced<f32>,
    pub shells_count_width_px: Sourced<f32>,
    pub shells_rail_px: Sourced<f32>,
    pub shells_rail_srgba: Sourced<[f32; 4]>,
    pub shells_room_srgba: Sourced<[f32; 4]>,
    /// Width and height, as of the tick.
    pub shells_knob_px: Sourced<(f32, f32)>,
    pub shells_knob_radius_px: Sourced<f32>,
    pub shells_tick_px: Sourced<(f32, f32)>,
    pub shells_more_over_px: Sourced<f32>,
    pub shells_none: Sourced<f32>,
    pub shells_hold_secs: Sourced<f32>,
    pub shells_repeat_secs: Sourced<f32>,
    pub row_px: Sourced<f32>,
    pub small_px: Sourced<f32>,
    pub row_gap_px: Sourced<f32>,
    pub row_padding_x_px: Sourced<f32>,
    pub row_padding_y_px: Sourced<f32>,
    pub row_radius_px: Sourced<f32>,
    pub tick_width_px: Sourced<f32>,
    pub ping_width_px: Sourced<f32>,
    pub spread_width_px: Sourced<f32>,
    pub matches_width_px: Sourced<f32>,
    pub chevron_width_px: Sourced<f32>,
    pub row_hover_srgba: Sourced<[f32; 4]>,
    pub button_srgba: Sourced<[f32; 4]>,
    pub button_hover_srgba: Sourced<[f32; 4]>,
    pub button_disabled_srgba: Sourced<[f32; 4]>,
    pub off_srgba: Sourced<[f32; 4]>,
    pub warn_srgba: Sourced<[f32; 4]>,
}

pub(crate) fn get() -> &'static Look {
    static LOOK: std::sync::LazyLock<Look> = std::sync::LazyLock::new(|| {
        let look: Look = from_shipped_str(FILE, include_str!("../../assets/ui/overlay.ron"))
            .unwrap_or_else(|error| panic!("{error}"));
        let button = &look.action_button;
        let leave = &look.leave_match;
        let lobby = &look.lobby;
        for (field, size, positive) in [
            ("action_button.padding_x_px", button.padding_x_px.0, false),
            ("action_button.padding_y_px", button.padding_y_px.0, false),
            ("action_button.radius_px", button.radius_px.0, false),
            ("action_button.label_px", button.label_px.0, true),
            ("leave_match.bottom_percent", leave.bottom_percent.0, false),
            ("lobby.margin_px", lobby.margin_px.0, false),
            (
                "lobby.strip_padding_y_px",
                lobby.strip_padding_y_px.0,
                false,
            ),
            ("lobby.strip_gap_px", lobby.strip_gap_px.0, false),
            ("lobby.join_width_px", lobby.join_width_px.0, true),
            ("lobby.said_px", lobby.said_px.0, true),
            ("lobby.regions_width_px", lobby.regions_width_px.0, true),
            ("lobby.server_px", lobby.server_px.0.0, true),
            ("lobby.server_px", lobby.server_px.0.1, true),
            ("lobby.server_gap_px", lobby.server_gap_px.0, false),
            ("lobby.server_edge_px", lobby.server_edge_px.0, true),
            ("lobby.server_light_px", lobby.server_light_px.0, true),
            ("lobby.mark_px", lobby.mark_px.0, true),
            ("lobby.mark_off_edge_px", lobby.mark_off_edge_px.0, false),
            ("lobby.list_width_px", lobby.list_width_px.0, true),
            (
                "lobby.list_over_strip_px",
                lobby.list_over_strip_px.0,
                false,
            ),
            ("lobby.list_most_percent", lobby.list_most_percent.0, true),
            ("lobby.list_padding_px", lobby.list_padding_px.0, false),
            ("lobby.list_radius_px", lobby.list_radius_px.0, false),
            ("lobby.list_row_gap_px", lobby.list_row_gap_px.0, false),
            ("lobby.title_px", lobby.title_px.0, true),
            ("lobby.tank_px", lobby.tank_px.0, true),
            ("lobby.arrow_width_px", lobby.arrow_width_px.0, true),
            ("lobby.name_width_px", lobby.name_width_px.0, true),
            ("lobby.dot_px", lobby.dot_px.0, true),
            ("lobby.dots_under_px", lobby.dots_under_px.0, false),
            ("lobby.swatch_px", lobby.swatch_px.0, true),
            ("lobby.swatch_gap_px", lobby.swatch_gap_px.0, false),
            ("lobby.swatch_edge_px", lobby.swatch_edge_px.0, false),
            ("lobby.about_width_px", lobby.about_width_px.0, true),
            ("lobby.about_px", lobby.about_px.0, true),
            ("lobby.about_ring_px", lobby.about_ring_px.0, true),
            ("lobby.about_window_px", lobby.about_window_px.0, true),
            ("lobby.about_wide_px", lobby.about_wide_px.0, true),
            (
                "lobby.about_photographs_share",
                lobby.about_photographs_share.0,
                true,
            ),
            ("lobby.photograph_shape", lobby.photograph_shape.0, true),
            (
                "lobby.small_photograph_px",
                lobby.small_photograph_px.0,
                true,
            ),
            (
                "lobby.small_photograph_edge_px",
                lobby.small_photograph_edge_px.0,
                false,
            ),
            ("lobby.about_padding_px", lobby.about_padding_px.0.0, false),
            ("lobby.about_padding_px", lobby.about_padding_px.0.1, false),
            ("lobby.strip_row_px", lobby.strip_row_px.0, true),
            ("lobby.strip_row_gap_px", lobby.strip_row_gap_px.0, false),
            ("lobby.shells_width_px", lobby.shells_width_px.0, true),
            ("lobby.shells_gap_px", lobby.shells_gap_px.0, false),
            ("lobby.shells_step_px", lobby.shells_step_px.0, true),
            (
                "lobby.shells_count_width_px",
                lobby.shells_count_width_px.0,
                true,
            ),
            ("lobby.shells_rail_px", lobby.shells_rail_px.0, true),
            ("lobby.shells_knob_px", lobby.shells_knob_px.0.0, true),
            ("lobby.shells_knob_px", lobby.shells_knob_px.0.1, true),
            (
                "lobby.shells_knob_radius_px",
                lobby.shells_knob_radius_px.0,
                false,
            ),
            ("lobby.shells_tick_px", lobby.shells_tick_px.0.0, true),
            ("lobby.shells_tick_px", lobby.shells_tick_px.0.1, true),
            (
                "lobby.shells_more_over_px",
                lobby.shells_more_over_px.0,
                false,
            ),
            ("lobby.shells_none", lobby.shells_none.0, true),
            ("lobby.shells_hold_secs", lobby.shells_hold_secs.0, true),
            ("lobby.shells_repeat_secs", lobby.shells_repeat_secs.0, true),
            ("lobby.row_px", lobby.row_px.0, true),
            ("lobby.small_px", lobby.small_px.0, true),
            ("lobby.row_gap_px", lobby.row_gap_px.0, false),
            ("lobby.row_padding_x_px", lobby.row_padding_x_px.0, false),
            ("lobby.row_padding_y_px", lobby.row_padding_y_px.0, false),
            ("lobby.row_radius_px", lobby.row_radius_px.0, false),
            ("lobby.tick_width_px", lobby.tick_width_px.0, true),
            ("lobby.ping_width_px", lobby.ping_width_px.0, true),
            ("lobby.spread_width_px", lobby.spread_width_px.0, true),
            ("lobby.matches_width_px", lobby.matches_width_px.0, true),
            ("lobby.chevron_width_px", lobby.chevron_width_px.0, true),
        ] {
            assert!(
                size.is_finite() && size >= 0.0 && (!positive || size > 0.0),
                "{FILE}: {field} needs a finite size, positive for drawn extents and nonnegative for spacing; author a valid presentation size"
            );
        }
        assert!(
            leave.bottom_percent.0 <= 100.0,
            "{FILE}: leave_match.bottom_percent must be at most 100; author a viewport percentage"
        );
        assert!(
            lobby.shells_none.0 <= 1.0,
            "{FILE}: lobby.shells_none must be at most 1; author an opacity"
        );
        for (field, channels) in [
            ("connect_scrim_srgba", look.connect_scrim_srgba.0),
            ("joining_scrim_srgba", look.joining_scrim_srgba.0),
            ("leave_match.button_srgba", leave.button_srgba.0),
            ("leave_match.button_hover_srgba", leave.button_hover_srgba.0),
            ("lobby.row_hover_srgba", lobby.row_hover_srgba.0),
            ("lobby.button_srgba", lobby.button_srgba.0),
            ("lobby.button_hover_srgba", lobby.button_hover_srgba.0),
            ("lobby.button_disabled_srgba", lobby.button_disabled_srgba.0),
            ("lobby.shells_rail_srgba", lobby.shells_rail_srgba.0),
            ("lobby.shells_room_srgba", lobby.shells_room_srgba.0),
            ("lobby.dot_srgba", lobby.dot_srgba.0),
            ("lobby.swatch_edge_srgba", lobby.swatch_edge_srgba.0),
            ("lobby.popover_srgba", lobby.popover_srgba.0),
            ("lobby.about_veil_srgba", lobby.about_veil_srgba.0),
            ("lobby.off_srgba", lobby.off_srgba.0),
            ("lobby.warn_srgba", lobby.warn_srgba.0),
        ] {
            assert!(
                channels
                    .iter()
                    .all(|channel| channel.is_finite() && (0.0..=1.0).contains(channel)),
                "{FILE}: {field} needs finite sRGBA channels in [0, 1]; author a valid colour"
            );
        }
        look
    });
    &LOOK
}

pub(crate) fn color(value: Sourced<[f32; 4]>) -> Color {
    let [r, g, b, a] = value.0;
    Color::srgba(r, g, b, a)
}
