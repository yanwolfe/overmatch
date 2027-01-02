//! How the viewer looks: `assets/ui/tank_viewer.ron`, whose text says what each entry is.

use std::sync::LazyLock;

use bevy::prelude::*;
use serde::Deserialize;

use crate::checked::{Positive, Positives, Share, Toward};
use crate::kind::words::{Layer, legible};
use crate::provenance::{Sourced, from_shipped_str};
use crate::substances::SubstanceRegistry;
use crate::tank_surface::Srgb;

mod hit;
mod page;

pub(crate) use hit::{BodyShade, HitClock, HitEyes, HitLook, StrokeLook, StrokeShade, light};
pub(crate) use page::PageLook;

/// What the picture of a hit has of the damage model's look.
pub(crate) struct DamageTones {
    /// A unit in the eye's frame.
    pub(crate) light_from: Vec3,
    pub(crate) edges_narrow: f32,
    pub(crate) upright: f32,
    /// How much of its light what is behind the tank keeps.
    pub(crate) keeps: f32,
}

pub(crate) fn damage_tones() -> DamageTones {
    let look = &get().damage;
    DamageTones {
        light_from: *look.light_from.0.0,
        edges_narrow: look.edges_narrow.0.0,
        upright: look.upright.0.0,
        keeps: 1.0 - look.behind.0.0,
    }
}

/// The light of a glass volume of `matter`, by its name in `materials.ron`; `None` is steel.
pub(crate) fn glass_light(matter: Option<&str>) -> Vec3 {
    let look = &get().damage;
    let other = (look.others.iter()).find(|(name, _)| matter == Some(name));
    light(other.map_or(&look.armour, |(_, tint)| tint).0)
}

/// How the picture of a hit looks.
pub(crate) fn hit_look() -> &'static HitLook {
    &get().hit
}

/// How the page with the hits a player took looks.
pub(crate) fn page_look() -> &'static PageLook {
    &get().page
}

pub(super) fn get() -> &'static ViewerLook {
    static LOOK: LazyLock<ViewerLook> = LazyLock::new(|| {
        const FILE: &str = "assets/ui/tank_viewer.ron";
        from_shipped_str(FILE, include_str!("../../assets/ui/tank_viewer.ron"))
            .and_then(|look: ViewerLook| look.checked().map_err(|fault| format!("{FILE}: {fault}")))
            .unwrap_or_else(|error| panic!("{error}"))
    });
    &LOOK
}

pub(crate) fn colour(srgb: Srgb, share: f32) -> Color {
    Color::srgb_from_array(srgb.channels().to_array()).with_alpha(share)
}

/// The dark of a panel, so much of it.
pub(crate) fn ground(share: f32) -> Color {
    colour(get().ground.0, share)
}

/// How a name at the mouse looks.
pub(crate) fn tip_look() -> &'static TipLook {
    &get().tip
}

/// A thin line that parts or joins what is read.
pub(crate) fn line_ink() -> Color {
    colour(get().line.0, 1.0)
}

/// What is read second.
pub(crate) fn quiet_ink() -> Color {
    colour(get().quiet.0, 1.0)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ViewerLook {
    pub(super) pointed: Sourced<Srgb>,
    pub(super) open: Sourced<Srgb>,
    pub(super) ground: Sourced<Srgb>,
    pub(super) quiet: Sourced<Srgb>,
    pub(super) line: Sourced<Srgb>,
    pub(super) views: ViewsLook,
    pub(super) tip: TipLook,
    pub(super) panel: PanelLook,
    pub(super) section: SectionLook,
    pub(super) damage: DamageLook,
    pub(super) hit: HitLook,
    pub(super) page: PageLook,
    pub(super) moving: MovingLook,
    pub(super) racks: RacksLook,
    pub(super) card: CardLook,
}

impl ViewerLook {
    /// Refuses a layer in two rows, a name the font cannot draw, a face for a material nothing is drawn in and a
    /// glass for one no volume is of.
    /// That no part is in a layer without a row is held against each tank (`super::inside`).
    fn checked(self) -> Result<Self, String> {
        let layers = &self.panel.layers;
        for (nth, (layer, name)) in layers.iter().enumerate() {
            legible(name).map_err(|fault| format!("panel.layers: {fault}"))?;
            if layers[..nth].iter().any(|(above, _)| above == layer) {
                return Err(format!("panel.layers: {layer:?} has two rows"));
            }
        }
        let materials = SubstanceRegistry::shipped_static();
        let drawn = |name: &str| materials.visual(name).is_some();
        if let Some((name, _)) = self.section.faces.iter().find(|(name, _)| !drawn(name)) {
            return Err(format!("section.faces: nothing is drawn in {name:?}"));
        }
        let worn = |name: &str| materials.hard(name).is_ok();
        if let Some((name, _)) = self.damage.others.iter().find(|(name, _)| !worn(name)) {
            return Err(format!("damage.others: no volume is of {name:?}"));
        }
        let (bare, _) = &self.hit.tank.bare;
        if !worn(bare) {
            return Err(format!("hit.tank.bare: no volume is of {bare:?}"));
        }
        Ok(self)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ViewsLook {
    pub(super) gap_px: Sourced<Positive>,
    pub(super) under_px: Sourced<Positive>,
    pub(super) padding_px: Sourced<Positive>,
    pub(super) side_padding_px: Sourced<Positives>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct TipLook {
    pub(crate) padding_px: Sourced<Positives>,
    pub(crate) name_px: Sourced<Positive>,
    pub(super) line_px: Sourced<Positive>,
    pub(crate) off_mouse_px: Sourced<Positives>,
    pub(crate) edge_px: Sourced<Positive>,
    pub(super) widest_px: Sourced<Positive>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PanelLook {
    /// Of the tank as it is drawn, from the outside in.
    pub(super) layers: Vec<(Layer, String)>,
    pub(super) ground_share: Sourced<Share>,
    pub(super) width_px: Sourced<Positive>,
    pub(super) padding_px: Sourced<Positives>,
    pub(super) text_px: Sourced<Positive>,
    pub(super) row_px: Sourced<Positive>,
    pub(super) head_gap_px: Sourced<Positive>,
    pub(super) switch_px: Sourced<Positives>,
    pub(super) knob_px: Sourced<Positive>,
    pub(super) edge_px: Sourced<Positive>,
    pub(super) line_px: Sourced<Positive>,
    pub(super) apart_px: Sourced<Positive>,
    pub(super) rail_px: Sourced<Positive>,
    pub(super) rail_knob_px: Sourced<Positives>,
    pub(super) rail_knob_radius_px: Sourced<Positive>,
    pub(super) rail_name_px: Sourced<Positive>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SectionLook {
    pub(super) face: Sourced<Srgb>,
    /// Of what is no steel. Where bodies of two materials share a place the later one's face shows.
    pub(super) faces: Vec<(String, Sourced<Srgb>)>,
    pub(super) lines_per_metre: Sourced<Positive>,
    pub(super) line_width: Sourced<Share>,
    pub(super) lines_share: Sourced<Share>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct DamageLook {
    pub(super) armour: Sourced<Srgb>,
    /// Of what is no steel, by its row in `materials.ron`.
    pub(super) others: Vec<(String, Sourced<Srgb>)>,
    pub(super) behind: Sourced<Share>,
    pub(super) square_on: Sourced<Share>,
    pub(super) edges: Sourced<Share>,
    pub(super) edges_narrow: Sourced<Positive>,
    pub(super) upright: Sourced<Share>,
    pub(super) module: Sourced<Srgb>,
    pub(super) crew: Sourced<Srgb>,
    pub(super) shell: Sourced<Srgb>,
    pub(super) light_from: Sourced<Toward>,
    pub(super) gone: Sourced<Srgb>,
    pub(super) gone_line: Sourced<Srgb>,
    pub(super) line_px: Sourced<Positive>,
    pub(super) out: Sourced<Srgb>,
    pub(super) hatch_px: Sourced<Positive>,
    pub(super) hatch_share: Sourced<Share>,
    pub(super) crew_pale: Sourced<Srgb>,
    pub(super) crew_pale_from: Sourced<Share>,
    pub(super) crew_out: Sourced<Srgb>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct MovingLook {
    pub(super) hatches_per_s: Sourced<Positive>,
    pub(super) breech_per_s: Sourced<Positive>,
    pub(super) engine_turns_per_s: Sourced<Positive>,
    pub(super) shell_from_m: Sourced<Positive>,
    pub(super) shell_tipped_degrees: Sourced<f32>,
    pub(super) shell_in_share: Sourced<Share>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RacksLook {
    pub(super) turned_degrees: Sourced<f32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CardLook {
    pub(super) width_px: Sourced<Positive>,
    pub(super) padding_px: Sourced<Positives>,
    pub(super) under_title_px: Sourced<Positive>,
    pub(super) name_px: Sourced<Positive>,
    pub(super) text_px: Sourced<Positive>,
    pub(super) gap_px: Sourced<Positive>,
    pub(super) row_gap_px: Sourced<Positive>,
    pub(super) row_name_px: Sourced<Positive>,
    pub(super) close_px: Sourced<Positive>,
    pub(super) line_px: Sourced<Positive>,
}
