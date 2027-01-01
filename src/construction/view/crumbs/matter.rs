//! What a break sheds, by material visual, and how small rubble looks: `crumbs.ron`, view only,
//! checked before play. The units it is laid of and their joint are the substance's own
//! ([`UnitFormat`]).

use std::collections::BTreeMap;
use std::sync::LazyLock;

use bevy::math::Vec3;
use serde::{Deserialize, de::Error as _};

use super::super::relief;
use crate::construction_surface::Layer;
use crate::keyed_map::KeyedMap;
use crate::provenance::Sourced;
use crate::substances::{SubstanceRegistry, SurfaceFeedback, UnitFormat};
use crate::vfx::look::{fraction, fraction_vec3, look_table, positive};

const FILE: &str = "assets/materials/crumbs.ron";
const SHIPPED: &str = include_str!("../../../../assets/materials/crumbs.ron");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CrumbsFile {
    look: Look,
    matter: KeyedMap<Shed>,
}

look_table! { pub(super) Look {
    chipped: f32 => fraction,
    tips_rad_s: f32 => positive,
    gape_m: f32 => positive,
    roughness: f32 => fraction,
    between: f32 => fraction,
}}

look_table! { pub(super) Shed {
    dust_share: f32 => fraction,
    broken_share: f32 => fraction,
    skin_linear_rgb: Vec3 => fraction_vec3,
    mortar_cover: f32 => fraction,
    restitution: f32 => fraction,
    joints_hold: f32 => fraction,
    clump_bricks: f32 => positive,
    loose_bulking: f32 => positive,
    sinks_m: f32 => positive,
    slips: f32 => fraction,
    bites_per_s: f32 => positive,
    drags_per_s: f32 => positive,
    slides_m_s2: f32 => positive,
    crushed_s: f32 => positive,
    pinned_share: f32 => fraction,
}}

/// A substance that sheds small rubble: its visual's row and the substance's own facts.
#[derive(Debug)]
pub(super) struct Matter {
    pub(super) shed: Shed,
    pub(super) units: UnitFormat,
    pub(super) friction: f32,
    pub(super) feedback: SurfaceFeedback,
    /// Of its units, linear.
    skin_linear: Vec3,
    /// The units its walls show it laid in.
    pub(super) bond: &'static relief::Units,
}

impl Matter {
    /// Half sides of a loose unit as it lies, whole or `broken` across its length: the longest, the
    /// least, the middle.
    pub(super) fn unit(&self, broken: bool) -> Vec3 {
        let [length, height, width] = self.units.unit;
        let sides = [if broken { length / 2.0 } else { length }, height, width];
        let mut half = sides.map(|side| side as f32 / 2.0);
        half.sort_unstable_by(f32::total_cmp);
        let [least, middle, longest] = half;
        Vec3::new(longest, least, middle)
    }

    /// The sides of a lying unit and its joint, m.
    fn cell(&self) -> Vec3 {
        2.0 * self.unit(false) + self.units.joint as f32
    }

    /// How many units a face of `face_m2` takes to be covered by them lying flat; no more than
    /// `volume_m3` of it is laid of.
    pub(super) fn layer(&self, face_m2: f32, volume_m3: f32) -> f32 {
        let cell = self.cell();
        (face_m2 / (cell.x * cell.z)).min(volume_m3 / cell.element_product())
    }

    /// The share of its volume that is mortar.
    pub(super) fn mortar_share(&self) -> f32 {
        1.0 - (2.0 * self.unit(false)).element_product() / self.cell().element_product()
    }

    /// The linear colour of a unit that mortar clings to by `share` of the most it does.
    pub(super) fn skin(&self, share: f32) -> [f32; 3] {
        (self.skin_linear)
            .lerp(self.mortar().into(), share * self.shed.mortar_cover)
            .to_array()
    }

    /// The linear colour of its mortar.
    pub(super) fn mortar(&self) -> [f32; 3] {
        self.bond.mortar_linear.0
    }
}

struct Data {
    look: Look,
    /// By substance name.
    matter: BTreeMap<String, Matter>,
}

static DATA: LazyLock<Data> =
    LazyLock::new(|| parse(SHIPPED).unwrap_or_else(|error| panic!("{error}")));

pub(super) fn look() -> &'static Look {
    &DATA.look
}

/// The rubble substance `name` sheds; `None` for one whose visual has no row, which sheds none.
pub(super) fn matter(name: &str) -> Option<&'static Matter> {
    DATA.matter.get(name)
}

fn parse(text: &str) -> Result<Data, String> {
    let file: CrumbsFile = crate::provenance::from_shipped_str(FILE, text)?;
    let registry = SubstanceRegistry::shipped_static();
    let mut matter = BTreeMap::new();
    for (visual, shed) in file.matter.0 {
        let refuse = |fix: &str| format!("{FILE}: matter.{visual}: {fix}");
        let wearers: Vec<&str> = (registry.keys().into_iter())
            .filter(|name| registry.visual(name) == Some(visual.as_str()))
            .collect();
        let [name] = wearers[..] else {
            return Err(refuse(
                "name a visual exactly one substance of materials.ron wears",
            ));
        };
        let substance = registry.hard(name).map_err(|error| error.to_string())?;
        let bulk = substance.bulk.ok_or_else(|| {
            refuse("author its substance's bulk in materials.ron, or drop the row")
        })?;
        let row = Matter {
            units: bulk.units.ok_or_else(|| {
                refuse("author its substance's bulk.units in materials.ron, or drop the row")
            })?,
            friction: substance.friction.ok_or_else(|| {
                refuse("author its substance's friction in materials.ron, or drop the row")
            })?,
            feedback: substance.feedback,
            skin_linear: shed.skin_linear_rgb
                * Layer::of_visual(&visual).map_err(|e| refuse(&e))?.tint(),
            bond: relief::units(&visual)
                .ok_or_else(|| refuse("author its units in fracture.ron, or drop the row"))?,
            shed,
        };
        matter.insert(name.to_owned(), row);
    }
    // A press crushes a chunk of whatever states units (`debris::press`).
    for name in registry.keys() {
        let Ok(substance) = registry.hard(name) else {
            continue; // No construction is built of one that is not hard.
        };
        if substance.bulk.is_some_and(|bulk| bulk.units.is_some()) && !matter.contains_key(name) {
            let visual = (registry.visual(name)).expect("every hard substance names its visual");
            return Err(format!(
                "{FILE}: matter.{visual}: missing, and {name} states bulk.units in materials.ron, so \
                 a crushed chunk of it would vanish: author the row, or drop the units"
            ));
        }
    }
    Ok(Data {
        look: file.look,
        matter,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// WHATEVER A PRESS CAN CRUSH HAS SOMETHING TO DRAW. The server crushes a chunk of any substance
    /// that states its units; without a row here it would vanish from every screen, nothing in its
    /// place.
    #[test]
    fn a_substance_that_states_units_is_refused_without_a_row() {
        let (look, _) = (SHIPPED.split_once("matter: {")).expect("the shipped file has its table");
        let refused = (parse(&format!("{look}matter: {{}},\n)")).err()).expect("no row is left");
        let registry = SubstanceRegistry::shipped_static();
        let named = |name: &str| {
            let visual = registry.visual(name).expect("it is worn");
            refused.contains(name) && refused.contains(&format!("matter.{visual}"))
        };
        assert!(DATA.matter.keys().any(|name| named(name)), "{refused}");
    }
}
