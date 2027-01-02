//! What a break sheds, by material visual, how small rubble looks and what it may cost: `crumbs.ron`,
//! view only, checked before play. The units it is laid of and their joint are the substance's own
//! ([`UnitFormat`]).

use std::collections::BTreeMap;
use std::sync::LazyLock;

use bevy::math::{Vec3, Vec4};
use serde::{Deserialize, de::Error as _};

use super::super::relief;
use super::draw::BATCH;
use super::forms::Cut;
use crate::construction_surface::Layer;
use crate::keyed_map::KeyedMap;
use crate::provenance::Sourced;
use crate::settings::RubbleDetail;
use crate::substances::{SubstanceRegistry, SurfaceFeedback, UnitFormat};
use crate::vfx::ViewRng;
use crate::vfx::look::{
    count_pair, fraction, fraction_vec3, look_table, positive, positive_vec3, sampled_pair,
};

const FILE: &str = "assets/materials/crumbs.ron";
const SHIPPED: &str = include_str!("../../../../assets/materials/crumbs.ron");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CrumbsFile {
    budget: Budgets,
    look: Look,
    matter: KeyedMap<Shed>,
}

/// What all small rubble of a client may cost at once, whatever was broken.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Budget {
    /// Clumps and half-size pieces that move, and that there are.
    pub(super) moving: usize,
    pub(super) kept: usize,
    /// Bits in the air, or finding their rest.
    pub(super) flying: usize,
    /// Bits drawn in their near form, and in their far one.
    pub(super) near: usize,
    pub(super) far: usize,
    /// The least a bit is.
    pub(super) finest: Cut,
}

impl Budget {
    /// How many bits there may be.
    pub(super) fn bits(&self) -> usize {
        self.near + self.far
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Budgets {
    low: Sourced<Budget>,
    medium: Sourced<Budget>,
    high: Sourced<Budget>,
}

impl Budgets {
    fn of(&self, detail: RubbleDetail) -> &Budget {
        match detail {
            RubbleDetail::Low => &self.low.0,
            RubbleDetail::Medium => &self.medium.0,
            RubbleDetail::High => &self.high.0,
        }
    }

    fn check(&self) -> Result<(), String> {
        for detail in RubbleDetail::ORDER {
            let Budget { near, far, .. } = self.of(detail);
            if [near, far].iter().any(|bits| *bits % BATCH != 0) {
                return Err(format!(
                    "{FILE}: budget.{detail:?}: near and far are whole draws: multiples of {BATCH}"
                ));
            }
        }
        Ok(())
    }
}

look_table! { pub(super) Look {
    chipped: f32 => fraction,
    gape_m: f32 => positive,
    flung_most: f32 => positive,
    snaps_m: f32 => positive,
    strays: f32 => fraction,
    lifts: f32 => fraction,
    roughness: f32 => fraction,
    between: f32 => fraction,
    bed_m: f32 => positive,
    lumps_m: f32 => positive,
    tipped_rad: f32 => positive,
    grains_per_m: Vec3 => positive_vec3,
    grains: Vec3 => fraction_vec3,
    dust: f32 => fraction,
    stones_per_m: Vec3 => positive_vec3,
    tones: Vec3 => fraction_vec3,
    gaps: f32 => fraction,
    steep: f32 => fraction,
}}

look_table! { pub(super) Shed {
    dust_share: f32 => fraction,
    broken_share: f32 => fraction,
    skin_linear_rgb: Vec3 => fraction_vec3,
    tones: (f32, f32) => sampled_pair,
    mortar_cover: f32 => fraction,
    restitution: f32 => fraction,
    joints_hold: f32 => fraction,
    clump_bricks: f32 => positive,
    holds_m_s: (f32, f32) => sampled_pair,
    halves_hold_m_s: (f32, f32) => sampled_pair,
    parts: f32 => fraction,
    splits_m_s: f32 => positive,
    chips: (u32, u32) => count_pair,
    broken_into: Vec3 => positive_vec3,
    fines_per_m3: f32 => positive,
    shard_m: (f32, f32) => sampled_pair,
    chip_m: (f32, f32) => sampled_pair,
    laid_per_m2: Vec4 => positive_vec4,
    loose_bulking: f32 => positive,
    sinks_m: f32 => positive,
    slips: f32 => fraction,
    bites_per_s: f32 => positive,
    drags_per_s: f32 => positive,
    slides_m_s2: f32 => positive,
    crushed_s: f32 => positive,
    pinned_share: f32 => fraction,
}}

fn positive_vec4(value: &Vec4) -> Result<(), &'static str> {
    value.to_array().iter().try_for_each(positive)
}

/// What the faces of a bit are coloured by, linear.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Coat {
    pub(super) skin: Vec3,
    /// The share of the skin old mortar covers.
    pub(super) covered: f32,
    /// Where it is broken.
    pub(super) core: Vec3,
    pub(super) mortar: Vec3,
}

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

    /// What one of its units holds, m³.
    pub(super) fn unit_m3(&self) -> f32 {
        (2.0 * self.unit(false)).element_product()
    }

    /// What a part of a unit of these half sides is.
    pub(super) fn cut_of(&self, half: Vec3) -> Cut {
        let part = half.max_element() / self.unit(false).x;
        if part > 0.9 {
            Cut::Whole
        } else if part > 0.35 {
            Cut::Bat
        } else {
            Cut::Shard
        }
    }

    /// What one unit broken where it lies leaves in sight.
    pub(super) fn broken(&self, rng: &mut ViewRng) -> Vec<Cut> {
        let Vec3 { x, y, z } = self.shed.broken_into;
        ([(Cut::Bat, x), (Cut::Shard, y), (Cut::Chip, z)].into_iter())
            .flat_map(|(cut, mean)| {
                let count = (mean + rng.next_f32()) as usize;
                std::iter::repeat_n(cut, count)
            })
            .collect()
    }

    /// What one unit knocked out of a wall is: whole, or broken as often as in a crushed chunk.
    pub(super) fn loosened(&self, rng: &mut ViewRng) -> Vec<Cut> {
        if rng.next_f32() < self.shed.broken_share {
            self.broken(rng)
        } else {
            vec![Cut::Whole]
        }
    }

    /// How many of each cut show on a square metre of its rubble.
    pub(super) fn bed(&self) -> [(Cut, f32); 4] {
        let [whole, bat, shard, chip] = self.shed.laid_per_m2.to_array();
        [
            (Cut::Whole, whole),
            (Cut::Bat, bat),
            (Cut::Shard, shard),
            (Cut::Chip, chip),
        ]
    }

    /// The sides of a lying unit and its joint, m.
    fn cell(&self) -> Vec3 {
        2.0 * self.unit(false) + self.units.joint as f32
    }

    /// Half sides of one `cut` of a unit, as it lies.
    pub(super) fn bit(&self, cut: Cut, rng: &mut ViewRng) -> Vec3 {
        let splinter = |(short, long): (f32, f32), rng: &mut ViewRng| {
            let half = rng.range(short, long) / 2.0;
            // Flat, as what splits off a face is.
            half * Vec3::new(1.0, rng.range(0.3, 0.55), rng.range(0.55, 0.9))
        };
        match cut {
            Cut::Whole => self.unit(false),
            Cut::Bat => self.unit(false) * Vec3::new(rng.range(0.35, 0.7), 1.0, 1.0),
            Cut::Shard => splinter(self.shed.shard_m, rng),
            Cut::Chip => splinter(self.shed.chip_m, rng),
        }
    }

    /// What a bit of one of its units looks like, or one of the mortar between them as often as that is
    /// of its volume.
    pub(super) fn coat(&self, cut: Cut, rng: &mut ViewRng) -> Coat {
        if cut < Cut::Bat && rng.next_f32() < self.mortar_share() {
            return self.mortar_coat();
        }
        let (dark, light) = self.shed.tones;
        let tone = rng.range(dark, light);
        Coat {
            skin: (self.skin_linear * tone).min(Vec3::ONE),
            covered: rng.next_f32() * self.shed.mortar_cover,
            core: (Vec3::from_array(self.feedback.exposed_linear()) * tone).min(Vec3::ONE),
            mortar: self.mortar(),
        }
    }

    /// What mortar looks like.
    pub(super) fn mortar_coat(&self) -> Coat {
        let mortar = self.mortar();
        Coat {
            skin: mortar,
            covered: 0.0,
            core: mortar,
            mortar,
        }
    }

    /// The share of its volume that is mortar.
    pub(super) fn mortar_share(&self) -> f32 {
        1.0 - self.unit_m3() / self.cell().element_product()
    }

    /// The linear colour of the grains between its units, `share` of the most mortar among them.
    pub(super) fn fines(&self, share: f32) -> Vec3 {
        (self.skin_linear).lerp(self.mortar(), share * self.shed.mortar_cover)
    }

    /// The linear colour of its mortar.
    fn mortar(&self) -> Vec3 {
        Vec3::from_array(self.bond.mortar_linear.0)
    }
}

struct Data {
    budgets: Budgets,
    look: Look,
    /// By substance name.
    matter: BTreeMap<String, Matter>,
}

static DATA: LazyLock<Data> =
    LazyLock::new(|| parse(SHIPPED).unwrap_or_else(|error| panic!("{error}")));

pub(super) fn look() -> &'static Look {
    &DATA.look
}

/// What small rubble may cost where the setting Rubble stands at `detail`.
pub(super) fn budget(detail: RubbleDetail) -> &'static Budget {
    DATA.budgets.of(detail)
}

/// The rubble substance `name` sheds; `None` for one whose visual has no row, which sheds none.
pub(super) fn matter(name: &str) -> Option<&'static Matter> {
    DATA.matter.get(name)
}

fn parse(text: &str) -> Result<Data, String> {
    let file: CrumbsFile = crate::provenance::from_shipped_str(FILE, text)?;
    file.budget.check()?;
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
        budgets: file.budget,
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
