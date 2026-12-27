//! Required sight and aim-HUD appearance.

use std::sync::LazyLock;

use bevy::prelude::{Alpha, Color};
use serde::Deserialize;

use crate::provenance::{Sourced, from_shipped_str};
use crate::settings::ReticleSizePercent;

const FILE: &str = "assets/ui/sight.ron";
const DATA: &str = include_str!("../../assets/ui/sight.ron");
static LOOK: LazyLock<SightLook> =
    LazyLock::new(|| SightLook::parse(DATA).unwrap_or_else(|error| panic!("{error}")));

pub(crate) fn get() -> &'static SightLook {
    &LOOK
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SightLook {
    /// How far the view turns from the drawn gun (zero) toward the lay the player asks for (one).
    /// View only: aiming and servo commands are independent of it.
    pub(crate) gunner_blend: Sourced<f32>,
    /// Radians a count of the mouse turns the lay, for each radian of the glass's true field.
    pub(crate) mouse_sensitivity_per_fov: Sourced<f32>,
    /// The range set when a match starts (m).
    pub(crate) range_at_start_m: Sourced<f32>,
    /// What one notch of the wheel adds to the range set (m).
    pub(crate) range_step_m: Sourced<f32>,
    /// The glass's reach, as a share of its radius: how far from its centre the mouse takes the
    /// intended point, and how far off the view looks for it.
    pub(crate) cursor_reach_fraction: Sourced<f32>,
    /// Where every sight's zero line meets the bore (m).
    pub(crate) lined_up_at_m: Sourced<f32>,
    /// The glass's diameter / the view's smaller side.
    pub(crate) optic_span_fraction: Sourced<f32>,
    /// How far in from its rim the glass blurs into the surround / its radius.
    pub(crate) optic_feather_fraction: Sourced<f32>,
    pub(crate) optic_surround_linear_rgba: Sourced<[f32; 4]>,
    /// Nothing nearer to the sight's lens is drawn (m).
    pub(crate) optic_near_m: Sourced<f32>,
    /// The pupil of the eye at the eyepiece, across.
    eye_pupil_mm: Sourced<f32>,
    marks_srgba: Sourced<[f32; 4]>,
    view_surround_srgba: Sourced<[f32; 4]>,
    pub(crate) toast_seconds: Sourced<f32>,
    pub(crate) toast_top_percent: Sourced<f32>,
    pub(crate) signs: SignsLook,
    pub(crate) view_prompt: LabelLook,
    pub(crate) toast: LabelLook,
}

/// The aiming signs (`sight::signs`), whose colours and circle the loading display shares.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SignsLook {
    ink_srgba: Sourced<[f32; 4]>,
    /// The signs beside the main ones are the ink at this opacity.
    pub(crate) pale_opacity: Sourced<f32>,
    amber_srgba: Sourced<[f32; 4]>,
    /// Its radius at a reticle size of 100 %.
    circle_ui_px: Sourced<f32>,
    /// Round every sign, so that it reads on any ground.
    rim_srgba: Sourced<[f32; 4]>,
    pub(crate) rim_ui_px: Sourced<f32>,
    /// How wide the line of an open or hollow sign is.
    pub(crate) line_ui_px: Sourced<f32>,
    /// The aim's dot, across.
    pub(crate) aim_ui_px: Sourced<f32>,
    /// The dot in the view's middle while the player looks away from the aim, across.
    pub(crate) middle_ui_px: Sourced<f32>,
    /// The longer side of the gun's mark, whatever its shape.
    pub(crate) mark_ui_px: Sourced<f32>,
    /// The bar's length and width.
    pub(crate) bar_ui_px: Sourced<(f32, f32)>,
    /// A dash's length, and how far on the next one starts.
    pub(crate) dashes_ui_px: Sourced<(f32, f32)>,
    /// Between one sign and the next.
    pub(crate) gap_ui_px: Sourced<f32>,
    /// How far from the view's middle a gun off the screen is shown, as a share of the circle.
    pub(crate) edge_share: Sourced<f32>,
    /// How far from the glass's own mark the wanted place's sign is gone, and is whole.
    pub(crate) fade_ui_px: Sourced<(f32, f32)>,
    /// How near its rest the gun is there, and how far from it no longer is.
    pub(crate) there_deg: Sourced<(f32, f32)>,
    /// The bore is blocked where it ends within this share of the player's own distance to the aim.
    pub(crate) blocked_share: Sourced<f32>,
}

impl SignsLook {
    pub(crate) fn ink(&self) -> Color {
        colour(self.ink_srgba.0)
    }

    pub(crate) fn pale(&self) -> Color {
        self.ink().with_alpha(self.pale_opacity.0)
    }

    pub(crate) fn amber(&self) -> Color {
        colour(self.amber_srgba.0)
    }

    pub(crate) fn rim(&self) -> Color {
        colour(self.rim_srgba.0)
    }

    /// The radius of the circle round the aim (UI px).
    pub(crate) fn circle(&self, size: ReticleSizePercent) -> f32 {
        self.circle_ui_px.0 * size.factor()
    }

    /// The open aim, across: a line round where the aim's dot would be.
    pub(crate) fn open_aim_ui_px(&self) -> f32 {
        self.aim_ui_px.0 + 2.0 * self.line_ui_px.0
    }

    fn validate(&self) -> Result<(), String> {
        // Each is two finite values, the first the smaller.
        for (field, (less, more)) in [
            ("signs.dashes_ui_px", self.dashes_ui_px.0),
            ("signs.fade_ui_px", self.fade_ui_px.0),
            ("signs.there_deg", self.there_deg.0),
        ] {
            if !(less > 0.0 && less < more && more.is_finite()) {
                return Err(refuse(
                    field,
                    "author two finite positive values, the first the smaller",
                ));
            }
        }
        let (length, width) = self.bar_ui_px.0;
        if !(width > 0.0 && width < length && length.is_finite()) {
            return Err(refuse(
                "signs.bar_ui_px",
                "author a finite length and a smaller positive width",
            ));
        }
        for (field, value) in [
            ("signs.rim_ui_px", self.rim_ui_px.0),
            ("signs.line_ui_px", self.line_ui_px.0),
            ("signs.aim_ui_px", self.aim_ui_px.0),
            ("signs.middle_ui_px", self.middle_ui_px.0),
            ("signs.mark_ui_px", self.mark_ui_px.0),
            ("signs.gap_ui_px", self.gap_ui_px.0),
            ("signs.circle_ui_px", self.circle_ui_px.0),
        ] {
            positive(field, value)?;
        }
        for (field, value) in [
            ("signs.pale_opacity", self.pale_opacity.0),
            ("signs.edge_share", self.edge_share.0),
            ("signs.blocked_share", self.blocked_share.0),
        ] {
            if !(value > 0.0 && value < 1.0) {
                return Err(refuse(field, "author a share in (0, 1)"));
            }
        }
        for (field, channels) in [
            ("signs.ink_srgba", self.ink_srgba.0),
            ("signs.amber_srgba", self.amber_srgba.0),
            ("signs.rim_srgba", self.rim_srgba.0),
        ] {
            rgba(field, channels)?;
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LabelLook {
    pub(crate) font_ui_px: Sourced<f32>,
    colour_srgba: Sourced<[f32; 4]>,
}

impl LabelLook {
    pub(crate) fn colour(&self) -> Color {
        colour(self.colour_srgba.0)
    }
}

fn colour([r, g, b, a]: [f32; 4]) -> Color {
    Color::srgba(r, g, b, a)
}

impl SightLook {
    /// What every plate of the glass is drawn in.
    pub(crate) fn marks(&self) -> Color {
        colour(self.marks_srgba.0)
    }

    pub(crate) fn view_surround(&self) -> Color {
        colour(self.view_surround_srgba.0)
    }

    /// The pupil of the eye at the eyepiece, across (m).
    pub(crate) fn eye_pupil_m(&self) -> f32 {
        self.eye_pupil_mm.0 / 1000.0
    }

    fn parse(text: &str) -> Result<Self, String> {
        let data: Self = from_shipped_str(FILE, text)?;
        data.validate()?;
        Ok(data)
    }

    fn validate(&self) -> Result<(), String> {
        if !self.gunner_blend.0.is_finite() || !(0.0..=1.0).contains(&self.gunner_blend.0) {
            return Err(refuse("gunner_blend", "author a finite fraction in [0, 1]"));
        }
        let span = self.optic_span_fraction.0;
        if !span.is_finite() || span <= 0.0 || span > 1.0 {
            return Err(refuse(
                "optic_span_fraction",
                "author a finite fraction in (0, 1]",
            ));
        }
        if !(self.cursor_reach_fraction.0 > 0.0 && self.cursor_reach_fraction.0 < 1.0) {
            return Err(refuse(
                "cursor_reach_fraction",
                "author a share of the glass's radius in (0, 1)",
            ));
        }
        if !(self.optic_feather_fraction.0 > 0.0 && self.optic_feather_fraction.0 < 1.0) {
            return Err(refuse(
                "optic_feather_fraction",
                "author a share of the glass's radius in (0, 1)",
            ));
        }
        self.signs.validate()?;
        for (field, value) in [
            ("toast_seconds", self.toast_seconds.0),
            ("lined_up_at_m", self.lined_up_at_m.0),
            ("optic_near_m", self.optic_near_m.0),
            ("eye_pupil_mm", self.eye_pupil_mm.0),
            ("range_at_start_m", self.range_at_start_m.0),
            ("range_step_m", self.range_step_m.0),
            (
                "mouse_sensitivity_per_fov",
                self.mouse_sensitivity_per_fov.0,
            ),
            ("view_prompt.font_ui_px", self.view_prompt.font_ui_px.0),
            ("toast.font_ui_px", self.toast.font_ui_px.0),
        ] {
            positive(field, value)?;
        }
        if !self.toast_top_percent.0.is_finite()
            || !(0.0..=100.0).contains(&self.toast_top_percent.0)
        {
            return Err(refuse(
                "toast_top_percent",
                "author a finite viewport percentage in [0, 100]",
            ));
        }
        for (field, channels) in [
            ("view_surround_srgba", self.view_surround_srgba.0),
            (
                "optic_surround_linear_rgba",
                self.optic_surround_linear_rgba.0,
            ),
            ("marks_srgba", self.marks_srgba.0),
            ("view_prompt.colour_srgba", self.view_prompt.colour_srgba.0),
            ("toast.colour_srgba", self.toast.colour_srgba.0),
        ] {
            rgba(field, channels)?;
        }
        Ok(())
    }
}

fn positive(field: &str, value: f32) -> Result<(), String> {
    if value.is_finite() && value > 0.0 {
        return Ok(());
    }
    Err(refuse(field, "author a finite positive value"))
}

fn rgba(field: &str, channels: [f32; 4]) -> Result<(), String> {
    if channels.iter().all(|value| (0.0..=1.0).contains(value)) {
        return Ok(());
    }
    Err(refuse(field, "author finite RGBA channels in [0, 1]"))
}

fn refuse(field: &str, fix: &str) -> String {
    format!("{FILE}: {field}: {fix}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Presentation admission refuses missing, malformed and test-only authored values before play.
    #[test]
    fn sight_appearance_is_required_and_checked() {
        SightLook::parse(DATA).unwrap();
        for field in [
            "gunner_blend",
            "mouse_sensitivity_per_fov",
            "range_at_start_m",
            "range_step_m",
            "cursor_reach_fraction",
            "lined_up_at_m",
            "optic_span_fraction",
            "optic_feather_fraction",
            "optic_surround_linear_rgba",
            "optic_near_m",
            "eye_pupil_mm",
            "marks_srgba",
            "view_surround_srgba",
            "toast_seconds",
            "toast_top_percent",
            "ink_srgba",
            "pale_opacity",
            "amber_srgba",
            "circle_ui_px",
            "rim_srgba",
            "rim_ui_px",
            "line_ui_px",
            "aim_ui_px",
            "middle_ui_px",
            "mark_ui_px",
            "bar_ui_px",
            "dashes_ui_px",
            "gap_ui_px",
            "edge_share",
            "fade_ui_px",
            "there_deg",
            "blocked_share",
            "view_prompt",
            "toast",
        ] {
            let missing = DATA
                .lines()
                .filter(|line| !line.trim_start().starts_with(&format!("{field}:")))
                .collect::<Vec<_>>()
                .join("\n");
            let error = SightLook::parse(&missing).unwrap_err();
            assert!(error.contains(FILE) && error.contains(field), "{error}");
        }
        for (field, value) in [
            ("gunner_blend", "2.0"),
            ("mouse_sensitivity_per_fov", "0.0"),
            ("range_at_start_m", "0.0"),
            ("range_step_m", "0.0"),
            ("cursor_reach_fraction", "1.0"),
            ("lined_up_at_m", "0.0"),
            ("optic_span_fraction", "0.0"),
            ("optic_feather_fraction", "0.0"),
            ("optic_near_m", "0.0"),
            ("eye_pupil_mm", "0.0"),
            ("pale_opacity", "0.0"),
            ("circle_ui_px", "0.0"),
            ("line_ui_px", "0.0"),
            ("edge_share", "1.0"),
            ("bar_ui_px", "(2.0, 7.0)"),
            ("dashes_ui_px", "(3.0, 3.0)"),
            ("fade_ui_px", "(7.0, 2.0)"),
            ("there_deg", "(0.0, 0.5)"),
            ("blocked_share", "1.0"),
            ("toast_seconds", "NaN"),
            ("toast_top_percent", "101.0"),
        ] {
            let malformed = DATA
                .lines()
                .map(|line| {
                    if line.trim_start().starts_with(&format!("{field}:")) {
                        format!("    {field}: ({value}, Taste(\"sight: admission probe\")),")
                    } else {
                        line.to_owned()
                    }
                })
                .collect::<Vec<_>>()
                .join("\n");
            let error = SightLook::parse(&malformed).unwrap_err();
            assert!(error.contains(FILE) && error.contains(field), "{error}");
        }
        for field in [
            "ink_srgba",
            "amber_srgba",
            "rim_srgba",
            "view_prompt",
            "toast",
            "optic_surround_linear_rgba",
            "marks_srgba",
            "view_surround_srgba",
        ] {
            let mut data = SightLook::parse(DATA).unwrap();
            match field {
                "ink_srgba" => data.signs.ink_srgba.0[0] = 2.0,
                "amber_srgba" => data.signs.amber_srgba.0[0] = f32::NAN,
                "rim_srgba" => data.signs.rim_srgba.0[3] = -1.0,
                "view_prompt" => data.view_prompt.font_ui_px.0 = 0.0,
                "toast" => data.toast.colour_srgba.0[0] = -1.0,
                "view_surround_srgba" => data.view_surround_srgba.0[0] = -1.0,
                "marks_srgba" => data.marks_srgba.0[0] = 2.0,
                "optic_surround_linear_rgba" => data.optic_surround_linear_rgba.0[0] = 2.0,
                _ => unreachable!(),
            }
            let error = data.validate().unwrap_err();
            assert!(error.contains(FILE) && error.contains(field), "{error}");
        }
        let error = SightLook::parse(&DATA.replace("Taste(", "Fixture(")).unwrap_err();
        assert!(
            error.contains(FILE) && error.contains("Fixture provenance is test-only"),
            "{error}"
        );
    }
}
