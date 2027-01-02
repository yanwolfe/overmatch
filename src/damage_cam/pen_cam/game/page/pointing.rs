//! What the player points at in the picture of a hit, or what a line of its words is about, and the card beside the mouse
//! that says the rest of that: the round, a plate that decided, a part with its HP. The game's damage model, game state
//! only.

use bevy::picking::hover::{DirectlyHovered, Hovered};
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on};
use bevy::ui::{UiGlobalTransform, UiScale, UiTransform, Val2};

use super::figures::{Figures, PartSays, SHELL, named};
use super::words::{self, Places, Sizes};
use super::{HitsPage, ONE, Picture};
use crate::damage_cam::Stance;
use crate::damage_cam::pen_cam::bodies::{self, Body, Part};
use crate::damage_cam::pen_cam::framing::Eye;
use crate::damage_cam::pen_cam::light::way_from;
use crate::damage_cam::pen_cam::plan::Way;
use crate::damage_cam::pen_cam::rays::Shape;
use crate::damage_cam::pen_cam::telling::Look;
use crate::damage_cam::pen_cam::{Exhibit, Lit};
use crate::garage::Mouse;
use crate::kind::Kind;
use crate::tank_viewer::{CutPlane, colour, fact, ground, hit_look, page_look, tip_look};
use crate::ui_font::{TEXT, UiFonts, font};

/// What of a hit more is said of. On a word, what that is about.
#[derive(Component, Clone, PartialEq, Debug)]
pub(super) enum Target {
    Round,
    /// By its place in [`Figures::plates`].
    Plate(usize),
    /// By its place in [`Figures::parts`].
    Part(usize),
    /// Anything else, which has a name alone.
    Other(String),
}

/// The card beside the mouse.
#[derive(Component, Default)]
pub(super) struct Tip {
    /// What it says more of, of which hit.
    of: Option<(usize, Target)>,
}

/// What can be pointed at in one picture, and what is.
pub(super) struct Pointing {
    solids: Solids,
    cut: Option<CutPlane>,
    /// The line that is drawn of the round's way.
    way: Vec<Vec3>,
    /// And where the mouse is, in the picture's UI pixels from its upper left corner.
    now: Option<(Target, Vec2)>,
}

impl Pointing {
    pub(super) fn begin(
        kind: &Kind,
        stance: &Stance,
        exhibit: &Exhibit,
        figures: &Figures,
    ) -> Self {
        let told = exhibit
            .telling
            .told()
            .expect("a hit is shown once it is told");
        /// Resolution, metres: taken in pieces so short, a way that began behind the eye is found where one sees it.
        const PIECE: f32 = 0.05;
        let line = &exhibit.plan.line;
        let start = way_from(&exhibit.plan);
        let end = (exhibit.pace.still).expect("the page's pictures stand still");
        // The line is that of the round's side where it came off a plate, and lies over it.
        let off = match exhibit.plan.way {
            Way::Angle { normal, lift, .. } => normal * lift,
            _ => Vec3::ZERO,
        };
        let pieces = ((end - start) / PIECE).ceil().max(1.0);
        let way = (0..=pieces as usize).map(|nth| start.lerp(end, nth as f32 / pieces));
        Self {
            solids: Solids::begin(kind, stance, exhibit, figures),
            cut: told.cut.as_ref().map(|cut| cut.plane),
            way: way.map(|arc| line.at(arc) + off).collect(),
            now: None,
        }
    }

    /// The plate that is pointed at.
    pub(super) fn plate(&self) -> Option<usize> {
        match self.now {
            Some((Target::Plate(nth), _)) => Some(nth),
            _ => None,
        }
    }

    /// What the stage shows of it.
    pub(super) fn lit(&self) -> Option<Lit> {
        match self.now.as_ref()?.0 {
            Target::Round => Some(Lit::Round),
            Target::Part(nth) => Some(Lit::Part(nth)),
            Target::Plate(_) | Target::Other(_) => None,
        }
    }

    /// What lies under `mouse` in a picture of `size` seen from `eye`.
    fn under(&mut self, mouse: Vec2, size: Vec2, eye: &Eye) -> Option<Target> {
        let near = page_look().pointed.near_px.0.0;
        let seen = self.way.iter().map(|&at| eye.sees(at, size));
        let seen: Vec<_> = seen.collect();
        let is_on = |leg: &[Option<Vec2>]| match leg {
            // Past the eye there is nothing to see.
            [Some(from), Some(to)] => {
                Segment2d::new(*from, *to)
                    .closest_point(mouse)
                    .distance(mouse)
                    < near
            }
            _ => false,
        };
        if seen.windows(2).any(is_on) {
            return Some(Target::Round);
        }
        let (line, cut) = (eye.through(mouse, size), self.cut);
        let solids = self.solids.made();
        let met = |solid: &'_ Solid| Some((solid.first, solid.met(line, cut)?, solid.is.clone()));
        // At the cut, where bodies fitted together are met in one place, a plate that decided comes before the others.
        let order = |(first, at, is): &(First, f32, Option<Target>)| {
            (*first, *at, !matches!(is, Some(Target::Plate(_))))
        };
        (solids.iter().filter_map(met))
            .min_by(|one, other| {
                order(one)
                    .partial_cmp(&order(other))
                    .expect("a ray meets a face somewhere")
            })
            .and_then(|(.., is)| is)
    }
}

/// The bodies of a picture as the mouse meets them, some hundred, once they are made: that takes longer than a frame.
enum Solids {
    Coming(Task<Vec<Solid>>),
    Made(Vec<Solid>),
}

struct Solid {
    shape: Shape,
    /// The plane of a cut takes its near side away.
    is_cut: bool,
    first: First,
    /// `None` for what has no name.
    is: Option<Target>,
}

/// What the mouse finds first where several things lie behind each other.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum First {
    /// What lost HP, seen through the glass.
    Struck,
    /// What one cannot see through, and of the glass the plates that decided.
    Plain,
    /// The rest in the glass.
    Glass,
}

impl Solids {
    fn begin(kind: &Kind, stance: &Stance, exhibit: &Exhibit, figures: &Figures) -> Self {
        let (kind, stance, exhibit) = (kind.share(), stance.clone(), exhibit.clone());
        let plates: Vec<_> = (figures.plates.iter())
            .map(|plate| plate.nodes.clone())
            .collect();
        Self::Coming(AsyncComputeTaskPool::get().spawn(async move {
            let bodies = bodies::of(&kind, &stance);
            (bodies.iter())
                .filter_map(|body| Solid::of(&kind, body, &exhibit, &plates))
                .collect()
        }))
    }

    /// None until they are.
    fn made(&mut self) -> &[Solid] {
        if let Self::Coming(work) = self
            && work.is_finished()
        {
            *self = Self::Made(block_on(work));
        }
        match self {
            Self::Coming(_) => &[],
            Self::Made(solids) => solids,
        }
    }
}

impl Solid {
    /// `None` for what is not in the picture, and for the glass round it all.
    fn of(kind: &Kind, body: &Body, exhibit: &Exhibit, plates: &[Vec<String>]) -> Option<Self> {
        let told = exhibit
            .telling
            .told()
            .expect("a hit is shown once it is told");
        let (_, look) = told.bodies[body.number];
        let part = (body.component)
            .and_then(|name| exhibit.plan.boxes.iter().position(|part| part.name == name));
        let plate = || (plates.iter()).position(|nodes| nodes.iter().any(|node| node == body.node));
        let is = match (part, body.part) {
            (Some(part), _) => Some(Target::Part(part)),
            (None, Part::Dressing) => None,
            (None, Part::Shell) => Some(Target::Other(SHELL.to_owned())),
            (None, _) => {
                Some(plate().map_or_else(|| Target::Other(named(kind, body.node)), Target::Plate))
            }
        };
        let is_glass = exhibit.plan.way == (Way::Glass { is_cut: false });
        let first = match look {
            Look::Gone => return None,
            Look::Hull { .. } if !matches!(is, Some(Target::Plate(_))) => return None,
            Look::Struck {
                is_clear: false, ..
            } if is_glass => First::Struck,
            Look::Struck { is_clear: true, .. } | Look::Still(_) => First::Glass,
            Look::Hull { .. }
            | Look::Paint { .. }
            | Look::Quiet(_)
            | Look::Painted(_)
            | Look::Struck { .. } => First::Plain,
        };
        let is_closing = matches!(look, Look::Paint { .. } | Look::Quiet(_) | Look::Painted(_));
        Some(Self {
            shape: Shape::of(body),
            is_cut: is_closing && body.part != Part::Crew,
            first,
            is,
        })
    }

    /// How far along `line` one sees it: the first of its faces that the `cut` leaves, or that which the cut gives it.
    fn met(&self, line: Ray3d, cut: Option<CutPlane>) -> Option<f32> {
        /// Resolution, metres: farther than an eye stands off any tank.
        const FAR: f32 = 1e3;
        let (from, to) = match cut.filter(|_| self.is_cut) {
            Some(cut) => cut.leaves(line)?,
            None => (0.0, FAR),
        };
        let faces = self.shape.faces(line.origin, *line.direction, to.min(FAR));
        let before = faces.iter().filter(|face| face.at < from);
        let inside: i32 = before.map(|face| if face.enters { 1 } else { -1 }).sum();
        if inside > 0 {
            return Some(from);
        }
        let after = faces.iter().map(|face| face.at).filter(|&at| at >= from);
        after.min_by(f32::total_cmp)
    }
}

pub(super) fn tip(picture: &mut ChildSpawnerCommands) {
    let padding = tip_look().padding_px.0.0;
    let look = &page_look().pointed;
    picture.spawn((
        Tip::default(),
        Pickable::IGNORE,
        Visibility::Hidden,
        Node {
            position_type: PositionType::Absolute,
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(look.gap_px.0.0),
            padding: UiRect::axes(Val::Px(padding.x), Val::Px(padding.y)),
            ..default()
        },
        BackgroundColor(ground(1.0)),
    ));
}

/// Find what the mouse is on, while it holds nothing.
pub(super) fn point(
    mouse: Mouse,
    ui_scale: Res<UiScale>,
    words: Query<(&Target, &Hovered)>,
    pictures: Query<(&ComputedNode, &UiGlobalTransform, &DirectlyHovered), With<Picture>>,
    mut pages: Query<&mut HitsPage>,
) {
    let Some(shown) = &mut pages.single_mut().expect(ONE).shown else {
        return; // Nothing is in the picture.
    };
    let (node, stands, is_on_it) = pictures.single().expect(ONE);
    let px = node.inverse_scale_factor();
    let size = node.size() * px;
    shown.pointing.now = mouse.free().and_then(|mouse| {
        let at = mouse / ui_scale.0 - (stands.translation - 0.5 * node.size()) * px;
        let word = (words.iter()).find(|(_, hovered)| hovered.get());
        let target = match word {
            Some((target, _)) => Some(target.clone()),
            None if is_on_it.get() => {
                let eye = shown.eye.in_picture(size);
                shown.pointing.under(at, size, &eye)
            }
            None => None,
        };
        Some((target?, at))
    });
}

/// Write what is said of that, and draw the sizes of a plate.
pub(super) fn tell(
    pages: Query<&HitsPage>,
    mut tips: Query<(Entity, &mut Tip, &mut Node)>,
    sizes: Query<Entity, With<Sizes>>,
    fonts: Res<UiFonts>,
    mut commands: Commands,
) {
    let Some(shown) = &pages.single().expect(ONE).shown else {
        return; // Nothing is in the picture.
    };
    let (card, mut tip, mut node) = tips.single_mut().expect(ONE);
    let of = (shown.pointing.now.as_ref()).map(|(target, _)| (shown.of.hit, target.clone()));
    if tip.of == of {
        return;
    }
    let figures = &shown.figures;
    commands.entity(card).despawn_children();
    commands
        .entity(sizes.single().expect(ONE))
        .despawn_children();
    if let Some((_, target)) = &of {
        // A row takes the room there is, and asks for none.
        node.width = match target {
            Target::Other(_) => Val::Auto,
            _ => Val::Px(page_look().pointed.width_px.0.0),
        };
        commands
            .entity(card)
            .with_children(|card| says(card, &fonts, figures, target));
        if let Target::Plate(nth) = target {
            (commands.entity(sizes.single().expect(ONE)))
                .with_children(|sizes| words::sizes(sizes, &fonts, figures, &figures.plates[*nth]));
        }
    }
    tip.of = of;
}

/// What more there is to say of `target`: its name, and rows.
fn says(card: &mut ChildSpawnerCommands, fonts: &UiFonts, figures: &Figures, target: &Target) {
    let mm = |m: f32| format!("{:.0} mm", m * 1e3);
    let speed = |mps: f32| format!("{mps:.0} m/s");
    let name = |card: &mut ChildSpawnerCommands, says: &str| {
        card.spawn((
            Text::new(says),
            font(&fonts.hud, tip_look().name_px.0.0),
            TextColor(TEXT),
        ));
    };
    match target {
        Target::Round => {
            let round = &figures.round;
            name(card, &round.says);
            fact(card, fonts, "Impact speed", &speed(round.speed));
            if let Some(went) = figures.went {
                fact(card, fonts, "Penetration", &mm(went));
            }
            if round.burst_on_impact {
                fact(card, fonts, "Burst", "On impact");
            }
            if let Some(left) = round.left {
                fact(card, fonts, "Exit speed", &speed(left));
            }
        }
        Target::Plate(nth) => {
            let plate = &figures.plates[*nth];
            name(card, &plate.says);
            fact(card, fonts, "Thickness", &mm(plate.thick));
            // A bounce has its angle in the picture.
            if figures.angle.is_none() {
                fact(card, fonts, "Angle of impact", &plate.angle.says());
            }
            fact(card, fonts, "Line of sight", &mm(plate.line));
            if let Some(held) = plate.held {
                fact(card, fonts, "Depth reached", &mm(held));
            }
        }
        Target::Part(nth) => {
            let part = &figures.parts[*nth];
            name(card, &part.says);
            hp(card, part);
            fact(
                card,
                fonts,
                "HP",
                &format!("{} of {}", part.hp - part.lost, part.pool),
            );
            if part.was_out {
                fact(card, fonts, "Out of action", "Earlier hit");
            } else if part.lost > 0 {
                fact(card, fonts, "Lost", &part.lost.to_string());
                fact(card, fonts, "Hit by", &part.by.join(", "));
            }
        }
        Target::Other(says) => name(card, says),
    }
}

/// A part's HP as one bar: what it has, what it lost, and what it lacked before.
fn hp(card: &mut ChildSpawnerCommands, part: &PartSays) {
    let look = &hit_look().parts;
    let share = |points: u32| Val::Percent(100.0 * points as f32 / part.pool as f32);
    let bar = |points, ink| {
        (
            Node {
                width: share(points),
                height: Val::Percent(100.0),
                ..default()
            },
            BackgroundColor(ink),
        )
    };
    card.spawn((
        Node {
            height: Val::Px(page_look().pointed.hp_px.0.0),
            ..default()
        },
        BackgroundColor(crate::tank_viewer::line_ink()),
    ))
    .with_children(|all| {
        all.spawn(bar(part.hp - part.lost, colour(look.whole.crew.0, 1.0)));
        all.spawn(bar(part.lost, colour(look.out.crew.0, 1.0)));
    });
}

/// Keep the card beside the mouse, where it hides the least of what is drawn of the plate.
pub(super) fn follow(
    pages: Query<&HitsPage>,
    pictures: Query<&ComputedNode, With<Picture>>,
    mut tips: Query<(&ComputedNode, &mut UiTransform, &mut Visibility), With<Tip>>,
) {
    let px = |node: &ComputedNode| node.size() * node.inverse_scale_factor();
    let (tip, mut place, mut visibility) = tips.single_mut().expect(ONE);
    let shown = pages.single().expect(ONE).shown.as_ref();
    let pointed = shown.and_then(|shown| Some((shown.pointing.now.as_ref()?, &shown.places)));
    let Some(((_, mouse), places)) = pointed.filter(|_| !tip.is_empty()) else {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    };
    let at = beside(*mouse, px(tip), px(pictures.single().expect(ONE)), places);
    place.set_if_neq(UiTransform::from_translation(Val2::px(at.x, at.y)));
    visibility.set_if_neq(Visibility::Inherited);
}

/// Where a card of `size` stands beside `mouse` in a picture of `all`, by its upper left corner: a line of the verdict's
/// own card opens it beside that one.
fn beside(mouse: Vec2, size: Vec2, all: Vec2, places: &Places) -> Vec2 {
    let (look, edge) = (tip_look(), tip_look().edge_px.0.0);
    let (card, off) = (places.laid.card, look.off_mouse_px.0.0);
    let (after, before) = (mouse + off, mouse - off - size);
    let spots = if card.contains(mouse) {
        let apart = page_look().pointed.apart_px.0.0;
        let (low, high) = (card.min - size - apart, card.max + apart);
        [
            Vec2::new(card.min.x, high.y),
            Vec2::new(card.min.x, low.y),
            Vec2::new(high.x, card.min.y),
            Vec2::new(low.x, card.min.y),
        ]
    } else {
        [
            after,
            Vec2::new(before.x, after.y),
            Vec2::new(after.x, before.y),
            before,
        ]
    };
    let most = all - size - edge;
    let hides = |spot: &Vec2| {
        let stands = Rect::from_corners(*spot, *spot + size);
        let is_out = spot.min_element() < edge || spot.cmpgt(most).any();
        let drawn = places
            .laid
            .drawn
            .iter()
            .filter(|&&at| stands.contains(at))
            .count();
        (is_out, drawn, !stands.intersect(card).is_empty())
    };
    let spot = spots.into_iter().min_by_key(hides).expect("it has places");
    spot.min(most).max(Vec2::splat(edge))
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;
    use crate::damage_cam::pen_cam::Behind;
    use crate::damage_cam::pen_cam::plan::tests::{Library, Record};

    fn until<T>(mut is: impl FnMut() -> Option<T>) -> T {
        let begun = Instant::now();
        loop {
            if let Some(is) = is() {
                return is;
            }
            assert!(
                begun.elapsed() < Duration::from_secs(60),
                "it is not worked out"
            );
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// The middle of the face of `body` that is the most of it from `eye`.
    fn face_of(body: &Body, eye: &Eye) -> Vec3 {
        let corners: Vec<Vec3> = body.corners().collect();
        let (faces, _) = body.mesh.indices.as_chunks::<3>();
        let seen = faces.iter().map(|face| {
            let [a, b, c] = face.map(|at| corners[at as usize]);
            let middle = (a + b + c) / 3.0;
            let to_eye = (eye.pose().translation - middle).normalize();
            ((b - a).cross(c - a).dot(to_eye), middle)
        });
        let (_, middle) =
            (seen.max_by(|(one, _), (other, _)| one.total_cmp(other))).expect("a body has faces");
        middle
    }

    /// The mouse finds what one sees: on the drawn way the round, beside that on the face of a cut the plate that held it,
    /// and in the glass a part that lost HP. The player asks by pointing at it. Mutants: a cut's near side that is still
    /// in the way; a hull of glass that hides what it holds; the thin line lost to what lies behind it.
    #[test]
    fn what_is_seen_under_the_mouse_is_what_it_finds() {
        bevy::tasks::AsyncComputeTaskPool::get_or_init(default);
        let size = Vec2::new(1600.0, 1000.0); // Fixture.
        let (mut plates, mut parts) = (0, 0);
        let records = Library::load().records;
        let pictures = (records.iter()).flat_map(|record| {
            [Behind::Closed, Behind::DamageModel].map(|behind| (record, behind))
        });
        for (
            Record {
                stem, report, kind, ..
            },
            behind,
        ) in pictures
        {
            let exhibit = Exhibit::on_page(kind, report, behind);
            let told = until(|| exhibit.telling.told());
            let (plan, eye) = (&exhibit.plan, told.eyes.close);
            let figures = Figures::of(kind, report, plan, &told.traces.pieces, false);
            let mut pointing = Pointing::begin(kind, &report.stance, &exhibit, &figures);
            until(|| (!pointing.solids.made().is_empty()).then_some(()));
            let cut = pointing.cut;
            let mut finds = |at: Vec3| pointing.under(eye.sees(at, size)?, size, &eye);
            let arc = exhibit.pace.still.unwrap();
            if !matches!(plan.way, Way::Angle { .. }) {
                assert_eq!(finds(plan.line.at(arc)), Some(Target::Round), "{stem}");
            }
            if let (Way::Cut { .. }, Some(nth)) = (plan.way, figures.plates.len().checked_sub(1)) {
                let plate = &figures.plates[nth];
                // Under the face, clear of the channel and of the line.
                let near = 2.0 * page_look().pointed.near_px.0.0
                    / (eye.px_at(plate.angle.at, size)).expect("the eye looks at it");
                let out = cut.expect("the tank is cut").out;
                let on_face = plate.angle.normal.cross(out).normalize();
                let side = on_face * on_face.dot(plate.angle.side()).signum();
                let beside = plate.angle.at + side * plan.calibre.max(near)
                    - plate.angle.normal * 0.2 * plate.thick;
                assert_eq!(finds(beside), Some(Target::Plate(nth)), "{stem}");
                plates += 1;
            }
            for body in bodies::of(kind, &report.stance) {
                let (_, look) = told.bodies[body.number];
                if let Look::Struck {
                    is_clear: false, ..
                } = look
                    && plan.way == (Way::Glass { is_cut: false })
                {
                    let found = finds(face_of(&body, &eye));
                    assert!(
                        matches!(found, Some(Target::Part(_) | Target::Round)),
                        "{stem}: {found:?} at {}",
                        body.node
                    );
                    parts += 1;
                }
            }
        }
        assert!(plates > 0 && parts > 0, "{plates}, {parts}");
    }
}
