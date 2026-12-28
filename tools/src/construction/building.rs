//! The building recipe: `tools/constructions/<id>.building.ron`, a [`Building`], laid out as a
//! [`Construction`]. A building is upright solids on plan lines ([`Wall`]), members alone
//! or in rows ([`Beam`]) and roofs ([`Roof`]), each of a [`Part`] that says what it is made of, how
//! it breaks and what it gives way to.
//!
//! **One operation does the joinery.** A part keeps its room, and one that gives way to it is cut
//! around it ([`Polyhedron::around`]): a wall around a beam's seat, clay around its posts, boards
//! around a chimney. An opening is no room of its wall's: a floor runs on through a doorway, and a
//! door's leaf hangs in it. Matter is cut square to its grain first, a wall along its beds: sides first
//! would leave a strip as narrow as the beam down the whole wall under its seat.
//!
//! **An opening is cut last, out of each panel giving way leaves** ([`Member::opened`]), so a post
//! bounds a window's pier as the wall's end does. An element is solid to its hull's corners, so a
//! panel with an opening is several, and their seams are where masonry cracks: from the opening's
//! corners, each leaning over the pier by a draw of its own. A pier is one element from the panel's
//! foot to its top, which the support law reads as one rigid part, and the masonry over and under an
//! opening bears on its neighbours' shoulders. Timber, a barn's boards at its gate, is sawn square.
//!
//! **What sizes the pieces.** Upright matter is cut in cells of [`Building::piece_m`], or of its
//! part's own size; timber across its grain in the lengths of [`Building::timber`].
//!
//! The construction frame of [`overmatch::construction::schema`]: `+Y` up, the origin on the ground
//! point; plan points are `(x, z)`, all lengths metres. No angle enters: a roof's pitch is a ratio.

use std::collections::BTreeMap;

use glam::{DVec2, DVec3};
use overmatch::construction::schema::SurfaceFrame;
use ron::extensions::Extensions;
use serde::Deserialize;

use super::fracture::{self, Lengths, Pattern, Planar, Stream};
use super::geom::{Frame, Polyhedron, Prism, WELD_M};
use super::spec::{self, Choice, Construction, Join, Piece};
use super::{THIN_M, contact};

/// Resolution: the least share of its width a pier keeps at its foot and at its top, between the
/// cracks at its two sides. What lies on a pier bears on what is left of that face, so at a half the
/// solver presses it at most twice as hard as an uncracked one; at nothing it would press an edge.
const PIER_KEPT: f64 = 0.5;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Building {
    pub id: String,
    /// The foundation plane's height: whatever stands on it is held there.
    pub foundation_y_m: f64,
    pub foundation_attachment: String,
    /// The size of its cells (module doc).
    pub piece_m: Choice<f64>,
    /// How its timber is cut; a building with none states none.
    pub timber: Option<Lengths>,
    /// Strongest first: a part gives way only to parts above it.
    pub parts: Vec<Part>,
    pub laid: Vec<Laid>,
    pub joins: Vec<Join>,
}

/// What some of the building is made of, by the name the joins hold it by.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    pub name: String,
    /// A key of `assets/materials/materials.ron`.
    pub material: String,
    pub cut: Cut,
    /// The parts it is cut around; none where it states none.
    #[serde(default)]
    pub gives_way_to: Vec<String>,
}

/// How a part breaks.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Cut {
    /// Upright matter in cells through its depth ([`Planar`]).
    Cells {
        /// Its own cells' size, where its matter wants another than the building's: a hut's thatch.
        piece_m: Option<Choice<f64>>,
        keep_share: Choice<f64>,
        /// The least and the most a crack from an opening's corner leans off the upright, run over
        /// rise: each by its own draw between them, both less in proportion where the pier is narrow
        /// ([`PIER_KEPT`]). Stated where the part has an opening.
        lean: Option<Choice<(f64, f64)>>,
    },
    /// A member, its grain the way it is laid, in the building's timber's lengths.
    Lengths,
    /// Boards laid edge to edge the way it is laid, each a component of its own in lengths.
    Boards {
        /// About how wide one is: each stands for the several real ones it covers.
        width_m: Choice<f64>,
    },
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub enum Laid {
    Wall(Wall),
    Beam(Beam),
    Roof(Roof),
}

/// An upright solid on a plan line: a wall, a plinth, a sill, a plate, a ridge beam, a chimney, a
/// door's leaf.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wall {
    pub name: String,
    pub part: String,
    /// Its middle line's ends in plan.
    pub from: (f64, f64),
    pub to: (f64, f64),
    pub thick_m: f64,
    pub foot_m: f64,
    pub top: Top,
    #[serde(default)]
    pub openings: Vec<Opening>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub enum Top {
    /// A height.
    At(f64),
    /// The underside of the roof of this name.
    Under(String),
}

/// A window, a door or a gate, through the whole wall.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Opening {
    /// From the wall's `from`.
    pub along_m: (f64, f64),
    /// Heights in the construction frame; one past the wall's top or foot leaves no wall there.
    pub up_m: (f64, f64),
}

/// A member with its grain along it, a brace or a pillar, or a row of them: posts, ceiling beams,
/// laths.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Beam {
    pub name: String,
    pub part: String,
    /// The first one's axis' ends.
    pub from: DVec3,
    pub to: DVec3,
    /// Its width, level (along `X` where it stands upright), and its depth.
    pub section_m: (f64, f64),
    pub row: Option<Row>,
}

/// `count` of a member in even steps, the last `over_m` from the first.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Row {
    pub count: u32,
    pub over_m: DVec3,
}

/// Slopes of one pitch over a rectangle `across_m` wide about the plan line `from`..`to`, a ridge
/// over that line. Its underside is what a wall under it stops at; its layers lie on that.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Roof {
    pub name: String,
    pub from: (f64, f64),
    pub to: (f64, f64),
    pub across_m: f64,
    /// The underside's height over the rectangle's long sides.
    pub eaves_m: f64,
    /// Rise over run.
    pub pitch: (f64, f64),
    /// At `from` and at `to`.
    pub ends: (End, End),
    /// How far it runs past the rectangle's long sides, and past its ends, cut plumb.
    pub past_m: (f64, f64),
    /// From the underside up.
    pub layers: Vec<Layer>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub enum End {
    Gable,
    /// A slope of its own, starting this far over the eaves: a full hip at 0, as a clay hut's, and
    /// a half one above, as a barn's.
    Hip(f64),
}

/// One layer over every slope: whole, or rafters.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layer {
    pub part: String,
    pub thick_m: f64,
    pub rafters: Option<Rafters>,
}

/// Members down each slope, from one end of the rectangle to the other and flush with both; along
/// each hip one more, half of it on either slope, that the others end at.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rafters {
    pub width_m: f64,
    /// The most between two of them.
    pub every_m: f64,
}

/// One member as laid, nothing cut out of it yet.
struct Member<'a> {
    name: String,
    part: &'a Part,
    solid: Polyhedron,
    /// The way it is laid, unit.
    along: DVec3,
    openings: Vec<Polyhedron>,
    pattern: Pattern,
}

/// One slope's underside: its plane, and the ways down it and level along it.
struct Slope {
    name: &'static str,
    normal: DVec3,
    offset: f64,
    down: DVec3,
    level: DVec3,
}

fn plan((x, z): (f64, f64)) -> DVec3 {
    DVec3::new(x, 0.0, z)
}

/// The level way an element laid `along` runs: a standing one, laid no level way, runs along `X`.
fn run(along: DVec3) -> DVec3 {
    DVec3::new(along.x, 0.0, along.z).normalize_or(DVec3::X)
}

/// Whether each of `values` is a length: finite and above zero.
fn positive(values: &[f64]) -> bool {
    values.iter().all(|v| v.is_finite() && *v > 0.0)
}

/// Refuses a `field` with no reason or not above zero.
fn above_zero(field: &str, size: &Choice<f64>) -> Result<(), String> {
    size.check(field)?;
    fracture::positive(field, size.0)
}

/// `items` under `name`, numbered where there are several.
fn numbered<T>(name: &str, items: Vec<T>) -> impl Iterator<Item = (String, T)> {
    let several = items.len() > 1;
    items.into_iter().enumerate().map(move |(k, item)| {
        let name = if several {
            format!("{name}_{k}")
        } else {
            name.to_owned()
        };
        (name, item)
    })
}

/// `solids` in the sets that touch, each set in the order of `solids`.
fn touching(solids: Vec<Polyhedron>) -> Vec<Vec<Polyhedron>> {
    let mut set: Vec<usize> = (0..solids.len()).collect();
    for joint in contact::joints(&solids) {
        let (a, b) = (set[joint.a], set[joint.b]);
        set.iter_mut()
            .filter(|s| **s == a.max(b))
            .for_each(|s| *s = a.min(b));
    }
    let mut sets: BTreeMap<usize, Vec<Polyhedron>> = BTreeMap::new();
    for (s, solid) in set.into_iter().zip(solids) {
        sets.entry(s).or_default().push(solid);
    }
    sets.into_values().collect()
}

/// The box `thick` across the plan line `from`..`to`, between the heights `up`; and that line's way.
fn upright(
    from: DVec3,
    to: DVec3,
    thick: f64,
    (foot, top): (f64, f64),
) -> Result<(Polyhedron, DVec3), String> {
    let length = from.distance(to);
    if !positive(&[length, thick, top - foot]) {
        return Err(
            "author distinct finite ends in plan, a width above zero and a foot under its top"
                .into(),
        );
    }
    let along = (to - from) / length;
    let solid = Prism {
        frame: Frame {
            origin: from,
            u: along,
            v: DVec3::Y,
        },
        profile: vec![
            DVec2::new(0.0, foot),
            DVec2::new(length, foot),
            DVec2::new(length, top),
            DVec2::new(0.0, top),
        ],
        near: -thick / 2.0,
        far: thick / 2.0,
    }
    .solid();
    Ok((solid, along))
}

/// The most each crack from the opening `rooms[k]` in `panel` leans, up to `most`: at either side,
/// over it and under it. What stands between it and the next opening, or the panel's end, keeps
/// [`PIER_KEPT`] of its width.
fn leans(
    panel: &Polyhedron,
    rooms: &[Polyhedron],
    k: usize,
    along: DVec3,
    most: f64,
) -> [[f64; 2]; 2] {
    let ((foot, top), (sill, head)) = (panel.extent(DVec3::Y), rooms[k].extent(DVec3::Y));
    [-along, along].map(|out| {
        let side = rooms[k].extent(out).1;
        let next = (rooms.iter().map(|other| other.extent(out).0))
            .filter(|next| *next >= side)
            .fold(panel.extent(out).1, f64::min);
        let gives = (next - side).max(0.0) * (1.0 - PIER_KEPT) / 2.0;
        // An opening past the panel's top or foot has no masonry, and no crack, there.
        [top - head, sill - foot].map(|rise| most.min(gives / rise.max(0.0)))
    })
}

/// What `solid`, a wall `along`, keeps around the opening `room`: a pier to either side and the
/// matter over and under it, each seam leaning by its own of `leans`, run over rise.
fn cracked(
    solid: &Polyhedron,
    room: &Polyhedron,
    along: DVec3,
    leans: [[f64; 2]; 2],
) -> Vec<Polyhedron> {
    if !room.meets(solid) {
        return vec![solid.clone()];
    }
    let ((start, end), (sill, head)) = (room.extent(along), room.extent(DVec3::Y));
    let mut beyond = [(DVec3::Y, head), (DVec3::NEG_Y, -sill)]
        .map(|(up, level)| (up, level, solid.clip(-up, -level)));
    let mut parts = Vec::new();
    for ((out, side), leans) in [(-along, -start), (along, end)].into_iter().zip(leans) {
        let mut pier = solid.clip(-out, -side);
        for ((up, level, strip), lean) in beyond.iter_mut().zip(leans) {
            let across = out - *up * lean;
            let long = across.length();
            let (normal, offset) = (across / long, (side - lean * *level) / long);
            *strip = strip.take().and_then(|strip| strip.clip(normal, offset));
            pier = pier.and_then(|pier| pier.clip(-normal, -offset));
        }
        parts.extend(pier);
    }
    parts.extend(beyond.into_iter().filter_map(|(_, _, strip)| strip));
    parts
}

/// `solids`, of `what`, each `cut` around the room of `to`. Refuses a sliver ([`THIN_M`]), naming
/// both.
fn give_way(
    solids: Vec<Polyhedron>,
    cut: impl Fn(&Polyhedron) -> Vec<Polyhedron>,
    (what, to): (&str, &str),
) -> Result<Vec<Polyhedron>, String> {
    let mut left = Vec::new();
    for solid in solids {
        let least = THIN_M.min(solid.width()) - WELD_M;
        for part in cut(&solid) {
            if part.width() < least {
                return Err(format!(
                    "{what} around {to} leaves a sliver {:.3} m thin at {:.3}: move or resize one \
                     of them until {THIN_M} m or nothing is left there",
                    part.width(),
                    part.centroid()
                ));
            }
            left.push(part);
        }
    }
    Ok(left)
}

impl Member<'_> {
    /// What it leaves of `solid`, which gives way to it: all but the matter the two would share.
    fn spares(&self, solid: &Polyhedron, order: [DVec3; 2]) -> Vec<Polyhedron> {
        let apart = |solids: Vec<Polyhedron>, room: &Polyhedron| -> Vec<Polyhedron> {
            (solids.iter())
                .flat_map(|solid| solid.around(room, order))
                .collect()
        };
        let shared = solid.within(&self.solid).into_iter().collect();
        let matter = self.openings.iter().fold(shared, apart);
        matter.iter().fold(vec![solid.clone()], apart)
    }

    /// `panel` of it less its openings: masonry cracked at their corners, timber cut in the `order`
    /// [`Polyhedron::around`] reads.
    fn opened(
        &self,
        panel: Polyhedron,
        order: [DVec3; 2],
        draws: &mut Stream,
    ) -> Result<Vec<Polyhedron>, String> {
        let mut solids = vec![panel.clone()];
        for (k, room) in self.openings.iter().enumerate() {
            let opening = format!("openings[{k}]");
            let named = (self.name.as_str(), opening.as_str());
            solids = match &self.part.cut {
                Cut::Cells { lean, .. } => {
                    let Choice((least, most), _) = lean.as_ref().ok_or_else(|| {
                        let (wall, part) = (&self.name, &self.part.name);
                        format!("{wall} has an opening: state the lean of its part, {part:?}")
                    })?;
                    let mut drawn = || (least + (most - least) * draws.unit()) / most;
                    let leans = leans(&panel, &self.openings, k, self.along, *most)
                        .map(|side| side.map(|allowed| allowed * drawn()));
                    give_way(
                        solids,
                        |solid| cracked(solid, room, self.along, leans),
                        named,
                    )?
                }
                Cut::Lengths | Cut::Boards { .. } => {
                    give_way(solids, |solid| solid.around(room, order), named)?
                }
            };
        }
        Ok(solids)
    }
}

impl Building {
    /// Parse a building's text and lay it out, refusing what [`Self::construction`] refuses.
    pub fn from_ron(text: &str) -> Result<Construction, String> {
        ron::Options::default()
            .with_default_extension(Extensions::UNWRAP_VARIANT_NEWTYPES | Extensions::IMPLICIT_SOME)
            .from_str::<Self>(text)
            .map_err(|err| err.to_string())?
            .construction()
    }

    /// The building as a construction, its pieces in the order they are laid. Refuses numbers that
    /// state no solid, a name nothing bears or two members do, a statement nothing uses, a sliver,
    /// and matter two parts share where neither gives way.
    pub fn construction(self) -> Result<Construction, String> {
        self.check()?;
        let mut members = Vec::new();
        for (k, laid) in self.laid.iter().enumerate() {
            let (name, done) = match laid {
                Laid::Wall(wall) => (&wall.name, self.lay_wall(wall, &mut members)),
                Laid::Beam(beam) => (&beam.name, self.lay_beam(beam, &mut members)),
                Laid::Roof(roof) => (&roof.name, self.lay_roof(roof, &mut members)),
            };
            done.map_err(|err| format!("laid[{k}] ({name}): {err}"))?;
        }
        self.check_used(&members)?;
        let mut pieces: Vec<Piece> = Vec::new();
        for (k, member) in members.iter().enumerate() {
            if members[..k].iter().any(|other| other.name == member.name) {
                return Err(format!("two members are named {}", member.name));
            }
            let (part, frame) = (member.part, member.part.cut.frame(member.along));
            let order = [fracture::grain(frame), member.along];
            let mut panels = vec![member.solid.clone()];
            for stronger in
                (members.iter()).filter(|other| part.gives_way_to.contains(&other.part.name))
            {
                let cut = |solid: &Polyhedron| stronger.spares(solid, order);
                panels = give_way(panels, cut, (&member.name, &stronger.name))?;
            }
            let mut draws = Stream::new(&[&self.id, &member.name, "lean"]);
            let mut solids = Vec::new();
            for panel in panels {
                solids.extend(member.opened(panel, order, &mut draws)?);
            }
            if solids.is_empty() {
                return Err(format!(
                    "{} lies wholly inside its openings and {:?}, which it gives way to: move it \
                     or leave it out",
                    member.name, part.gives_way_to
                ));
            }
            let run = run(member.along);
            // What giving way severs, a board at a chimney, holds by its own joins from there.
            for (component, solids) in numbered(&member.name, touching(solids)) {
                if pieces.iter().any(|other| other.component == component) {
                    return Err(format!(
                        "{} and a member laid before it both make a {component}: what giving way \
                         severs is numbered, so rename one of the two",
                        member.name
                    ));
                }
                pieces.extend(numbered(&component, solids).map(|(name, solid)| Piece {
                    name,
                    part: part.name.clone(),
                    component: component.clone(),
                    material: part.material.clone(),
                    surface_frame: frame,
                    run: DVec2::new(run.x, run.z),
                    solid,
                    pattern: member.pattern.clone(),
                }));
            }
        }
        if let Some((k, j)) = spec::overlapping(&pieces) {
            let (one, other) = (&pieces[k], &pieces[j]);
            let mend = if one.part == other.part {
                "end one at the other's face, or give one a part of its own that gives way to the \
                 other's"
            } else {
                "move one, or name the stronger in the weaker part's gives_way_to"
            };
            return Err(format!("{} overlaps {}: {mend}", one.name, other.name));
        }
        Ok(Construction {
            id: self.id,
            foundation_y: self.foundation_y_m,
            foundation_attachment: self.foundation_attachment,
            pieces,
            joins: self.joins,
        })
    }

    /// Refuses a piece size, a part or a join that states nothing the layout can use.
    fn check(&self) -> Result<(), String> {
        spec::check_holds(&self.foundation_attachment, &self.joins)?;
        above_zero("piece_m", &self.piece_m)?;
        if let Some(timber) = &self.timber {
            timber.check().map_err(|err| format!("timber: {err}"))?;
        }
        for (k, part) in self.parts.iter().enumerate() {
            let what = format!("parts[{k}] ({})", part.name);
            let above = |name: &String| self.parts[..k].iter().any(|other| other.name == *name);
            if part.name.trim().is_empty() || above(&part.name) {
                return Err(format!("{what}.name: author one no other part has"));
            }
            match &part.cut {
                Cut::Cells { piece_m, lean, .. } => {
                    if let Some(size) = piece_m {
                        above_zero(&format!("{what}.cut.piece_m"), size)?;
                    }
                    if let Some(lean) = lean {
                        lean.check(&format!("{what}.cut.lean"))?;
                        let (least, most) = lean.0;
                        if !positive(&[least, most]) || least > most {
                            return Err(format!(
                                "{what}.cut.lean: author the least and the most, above zero, in \
                                 that order"
                            ));
                        }
                    }
                }
                Cut::Boards { width_m } => above_zero(&format!("{what}.cut.width_m"), width_m)?,
                Cut::Lengths => {}
            }
            (self.pattern(&part.cut, DVec3::X))
                .and_then(|pattern| pattern.check())
                .map_err(|err| format!("{what}.cut: {err}"))?;
            if let Some(name) = part.gives_way_to.iter().find(|name| !above(name)) {
                return Err(format!(
                    "{what}.gives_way_to: no part above it is named {name:?}; state the stronger \
                     part first"
                ));
            }
        }
        for (k, laid) in self.laid.iter().enumerate() {
            if let Laid::Roof(roof) = laid {
                (roof.check()).map_err(|err| format!("laid[{k}] ({}): {err}", roof.name))?;
            }
        }
        Ok(())
    }

    /// Refuses what the file states and nothing laid, `members`, uses.
    fn check_used(&self, members: &[Member<'_>]) -> Result<(), String> {
        for (k, part) in self.parts.iter().enumerate() {
            let what = format!("parts[{k}] ({})", part.name);
            let mut of = (members.iter())
                .filter(|member| member.part.name == part.name)
                .peekable();
            if of.peek().is_none() {
                return Err(format!("{what}: nothing laid is made of it; leave it out"));
            }
            if let Cut::Cells { lean: Some(_), .. } = part.cut
                && of.all(|member| member.openings.is_empty())
            {
                return Err(format!(
                    "{what}.cut.lean: no wall of it has an opening; leave it out"
                ));
            }
        }
        if self.timber.is_some()
            && (self.parts.iter()).all(|part| matches!(part.cut, Cut::Cells { .. }))
        {
            return Err("timber: no part is cut in lengths or boards; leave it out".into());
        }
        for (k, Join { parts, .. }) in self.joins.iter().enumerate() {
            for name in [&parts.0, &parts.1] {
                (self.part(name)).map_err(|err| format!("joins[{k}].parts: {err}"))?;
            }
        }
        Ok(())
    }

    fn part(&self, name: &str) -> Result<&Part, String> {
        (self.parts.iter())
            .find(|part| part.name == name)
            .ok_or_else(|| format!("parts states no {name:?}"))
    }

    /// `cut` through `depth`, at the building's sizes where it states none. Refuses timber in a
    /// building that does not say how it is cut.
    fn pattern(&self, cut: &Cut, depth: DVec3) -> Result<Pattern, String> {
        Ok(match cut {
            Cut::Cells {
                piece_m,
                keep_share,
                ..
            } => Pattern::Planar(Planar {
                depth,
                pitch_m: piece_m.as_ref().unwrap_or(&self.piece_m).clone(),
                keep_share: keep_share.clone(),
            }),
            Cut::Lengths | Cut::Boards { .. } => Pattern::Lengths(
                (self.timber.clone())
                    .ok_or("state the building's timber, the lengths its members are cut in")?,
            ),
        })
    }

    /// Lays `solid` as `part`: one member, or one for each board, side by side across the wider of
    /// its section's sides.
    fn lay<'a>(
        &'a self,
        (name, part): (&str, &'a Part),
        solid: Polyhedron,
        (along, depth): (DVec3, DVec3),
        openings: &[Polyhedron],
        members: &mut Vec<Member<'a>>,
    ) -> Result<(), String> {
        let solids = match &part.cut {
            Cut::Boards { width_m } => {
                let side = depth.cross(along);
                let [wide, deep] = [side, depth].map(|axis| {
                    let (lo, hi) = solid.extent(axis);
                    hi - lo
                });
                solid.slices(if deep > wide { depth } else { side }, width_m.0)
            }
            Cut::Cells { .. } | Cut::Lengths => vec![solid],
        };
        let pattern = self.pattern(&part.cut, depth)?;
        members.extend(numbered(name, solids).map(|(name, solid)| Member {
            name,
            part,
            solid,
            along,
            openings: openings.to_vec(),
            pattern: pattern.clone(),
        }));
        Ok(())
    }

    fn lay_wall<'a>(&'a self, wall: &Wall, members: &mut Vec<Member<'a>>) -> Result<(), String> {
        let (from, to) = (plan(wall.from), plan(wall.to));
        let whole = |top| upright(from, to, wall.thick_m, (wall.foot_m, top));
        let (solid, along) = match &wall.top {
            Top::At(top) => whole(*top)?,
            Top::Under(name) => {
                let roof = (self.laid.iter())
                    .find_map(|laid| match laid {
                        Laid::Roof(roof) if roof.name == *name => Some(roof),
                        _ => None,
                    })
                    .ok_or_else(|| format!("top: no roof is named {name:?}"))?;
                let (mut solid, along) = whole(roof.span().1)?;
                // The slopes' planes run on past the roof.
                let covered = roof.over(roof.past_m, (wall.foot_m, roof.span().1))?;
                if !solid.around(&covered, [along, DVec3::Y]).is_empty() {
                    return Err(format!(
                        "top: the wall runs out from under the roof {name:?}: mend the wall's ends \
                         or the roof's from, to, across_m or past_m, or state At a height"
                    ));
                }
                for slope in roof.slopes() {
                    solid = (solid.clip(slope.normal, slope.offset))
                        .ok_or_else(|| format!("its foot stands over the roof {name:?}"))?;
                }
                (solid, along)
            }
        };
        let part = self.part(&wall.part)?;
        let mut openings = Vec::with_capacity(wall.openings.len());
        for (k, Opening { along_m, up_m }) in wall.openings.iter().enumerate() {
            // Masonry cracks from an opening to its pier's foot and top; timber is sawn anywhere.
            if let Cut::Cells { .. } = part.cut
                && let Some(other) = (wall.openings[..k].iter())
                    .position(|other| other.along_m.0 <= along_m.1 && along_m.0 <= other.along_m.1)
            {
                return Err(format!(
                    "openings[{k}] and openings[{other}] share a stretch of the wall, with no pier \
                     between them: move one along, or lay the wall above as a second and open it there"
                ));
            }
            let at = |along_m: f64| from + along * along_m;
            let (room, _) = (along_m.0 >= 0.0
                && along_m.0 < along_m.1
                && along_m.1 <= from.distance(to))
            .then(|| upright(at(along_m.0), at(along_m.1), wall.thick_m, *up_m))
            .and_then(Result::ok)
            .filter(|(room, _)| room.meets(&solid))
            .ok_or_else(|| {
                format!(
                    "openings[{k}]: author along_m rising within the wall's {} m, and up_m rising \
                     and somewhere in the wall",
                    from.distance(to)
                )
            })?;
            openings.push(room);
        }
        let axes = (along, run(along).cross(DVec3::Y));
        self.lay((&wall.name, part), solid, axes, &openings, members)
    }

    fn lay_beam<'a>(&'a self, beam: &Beam, members: &mut Vec<Member<'a>>) -> Result<(), String> {
        let length = beam.from.distance(beam.to);
        let (width, depth) = beam.section_m;
        if !positive(&[length, width, depth]) {
            return Err("author distinct finite ends and a section above zero".into());
        }
        let part = self.part(&beam.part)?;
        let along = (beam.to - beam.from) / length;
        let across = along.cross(DVec3::Y).normalize_or(DVec3::X);
        let steps = match &beam.row {
            None => vec![DVec3::ZERO],
            Some(row) if row.count < 2 => {
                return Err("row.count: author two or more, or leave the row out".into());
            }
            Some(row) => (0..row.count)
                .map(|k| row.over_m / f64::from(row.count - 1) * f64::from(k))
                .collect(),
        };
        let (w, d) = (width / 2.0, depth / 2.0);
        let solids = steps.into_iter().map(|step| {
            Prism {
                frame: Frame {
                    origin: beam.from + step,
                    u: across,
                    v: along.cross(across),
                },
                profile: vec![
                    DVec2::new(-w, -d),
                    DVec2::new(w, -d),
                    DVec2::new(w, d),
                    DVec2::new(-w, d),
                ],
                near: 0.0,
                far: length,
            }
            .solid()
        });
        let axes = (along, run(along).cross(DVec3::Y));
        for (name, solid) in numbered(&beam.name, solids.collect()) {
            self.lay((&name, part), solid, axes, &[], members)?;
        }
        Ok(())
    }

    /// Each layer lies on its own slope up to where another slope's stands higher over the
    /// underside: two slopes meet on the plane between them, at a ridge and at a hip.
    fn lay_roof<'a>(&'a self, roof: &Roof, members: &mut Vec<Member<'a>>) -> Result<(), String> {
        let slopes = roof.slopes();
        let space = roof.over(roof.past_m, roof.span())?;
        let rectangle = roof.over((0.0, 0.0), roof.span())?;
        for slope in &slopes {
            let roomless = || {
                format!(
                    "the slope at {:?} has no room; start its hip lower",
                    slope.name
                )
            };
            // Which side of the plane between this slope and `other` is the other's.
            let between = |other: &Slope| {
                let (across, at) = (other.normal - slope.normal, other.offset - slope.offset);
                (across.normalize(), at / across.length())
            };
            let mut own = space.clone();
            for other in slopes.iter().filter(|other| other.name != slope.name) {
                let (across, at) = between(other);
                own = own.clip(across, at).ok_or_else(roomless)?;
            }
            let mut under = slope.offset;
            for layer in &roof.layers {
                let over = under + layer.thick_m;
                let course = own
                    .between(slope.normal, under, over)
                    .ok_or_else(roomless)?;
                under = over;
                let name = format!("{}/{}/{}", roof.name, slope.name, layer.part);
                let part = self.part(&layer.part)?;
                let mut lay =
                    |name: &str, solid, axes| self.lay((name, part), solid, axes, &[], members);
                let Some(rafters) = &layer.rafters else {
                    lay(&name, course, (slope.level, slope.normal))?;
                    continue;
                };
                let hips = (slopes.iter()).filter(|other| other.level.dot(slope.level).abs() < 0.5);
                let (mut rest, mut laid) = (course, Vec::new());
                for hip in hips {
                    let (across, at) = between(hip);
                    let (inside, half) = rest.split(across, at - rafters.width_m / 2.0);
                    let along = slope.normal.cross(hip.normal).normalize();
                    laid.extend(half.map(|half| (half, (along, across))));
                    rest = inside.ok_or_else(roomless)?;
                }
                let (first, last) = rectangle.extent(slope.level);
                let room = last - first - rafters.width_m;
                let least = THIN_M.min(rafters.width_m).min(layer.thick_m) - WELD_M;
                let bays = (room / rafters.every_m).ceil().max(1.0) as u32;
                for k in 0..=bays {
                    let at = first + room * f64::from(k) / f64::from(bays);
                    // Beside its own rafter's foot a hip may leave none, or no more than a sliver.
                    laid.extend(
                        rest.between(slope.level, at, at + rafters.width_m)
                            .filter(|rafter| rafter.width() >= least)
                            .map(|rafter| (rafter, (slope.down, slope.level))),
                    );
                }
                for (name, (rafter, axes)) in numbered(&name, laid) {
                    lay(&name, rafter, axes)?;
                }
            }
        }
        Ok(())
    }
}

impl Cut {
    fn frame(&self, along: DVec3) -> SurfaceFrame {
        match self {
            Self::Cells { .. } => SurfaceFrame::Upright,
            Self::Lengths | Self::Boards { .. } => SurfaceFrame::Grain(along.as_vec3().to_array()),
        }
    }
}

impl Roof {
    fn check(&self) -> Result<(), String> {
        let length = plan(self.from).distance(plan(self.to));
        let mut sizes = vec![length, self.across_m, self.pitch.0, self.pitch.1];
        for layer in &self.layers {
            sizes.push(layer.thick_m);
            sizes.extend((layer.rafters.iter()).flat_map(|r| [r.width_m, r.every_m]));
        }
        let mut past = vec![self.past_m.0, self.past_m.1];
        past.extend([&self.ends.0, &self.ends.1].map(|end| match end {
            End::Gable => 0.0,
            End::Hip(over) => *over,
        }));
        (positive(&sizes)
            && past.iter().all(|v| v.is_finite() && *v >= 0.0)
            && self.eaves_m.is_finite())
        .then_some(())
        .ok_or_else(|| {
            "author distinct ends; across_m, pitch and each layer's sizes above zero; past_m and a \
             Hip's height at zero or more"
                .into()
        })
    }

    /// Heights a metre under and over all of it.
    fn span(&self) -> (f64, f64) {
        let (rise, run) = self.pitch;
        let fall = rise / run;
        let thick: f64 = self.layers.iter().map(|layer| layer.thick_m).sum();
        (
            self.eaves_m - fall * (self.past_m.0 + self.past_m.1) - 1.0,
            self.eaves_m + fall * self.across_m / 2.0 + thick * (1.0 + fall) + 1.0,
        )
    }

    /// The box between the heights `up` over its rectangle, grown past its long sides and past its
    /// ends by `past`.
    fn over(&self, past: (f64, f64), up: (f64, f64)) -> Result<Polyhedron, String> {
        let (from, to) = (plan(self.from), plan(self.to));
        let beyond = (to - from).normalize() * past.1;
        let (solid, _) = upright(from - beyond, to + beyond, self.across_m + 2.0 * past.0, up)?;
        Ok(solid)
    }

    /// Its long slopes, to the right and the left of the way from `from` to `to`, then its hips.
    fn slopes(&self) -> Vec<Slope> {
        let (from, to) = (plan(self.from), plan(self.to));
        let ahead = (to - from).normalize();
        let right = ahead.cross(DVec3::Y);
        let (rise, run) = self.pitch;
        let lean = (rise * rise + run * run).sqrt();
        let slope = |name, out: DVec3, edge: DVec3, over: f64| {
            let normal = (out * rise + DVec3::Y * run) / lean;
            let down = (out * run - DVec3::Y * rise) / lean;
            Slope {
                name,
                normal,
                offset: normal.dot(edge + DVec3::Y * (self.eaves_m + over)),
                down,
                level: down.cross(normal),
            }
        };
        let half = self.across_m / 2.0;
        let mut slopes = vec![
            slope("right", right, from + right * half, 0.0),
            slope("left", -right, from - right * half, 0.0),
        ];
        for (name, end, out, edge) in [
            ("from", &self.ends.0, -ahead, from),
            ("to", &self.ends.1, ahead, to),
        ] {
            if let End::Hip(over) = end {
                slopes.push(slope(name, out, edge, *over));
            }
        }
        slopes
    }
}

#[cfg(test)]
pub(super) mod tests;
