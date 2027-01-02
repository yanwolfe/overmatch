//! What stands over the picture of a hit: a card with the verdict and its reason beside the plate, a name over each part
//! that went out of action, and the angle of a bounce at the point that was touched; and on a plate that is pointed at its
//! sizes. Each keeps to its thing as the hand turns the tank. The game's damage model, game state only.

use std::f32::consts::FRAC_PI_2;
use std::ops::Range;

use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{UiTransform, Val2};

use super::figures::{Angle, Crew, Figures, Met};
use super::pointing::Target;
use super::{HitsPage, ONE, Picture, Signs};
use crate::damage_cam::ShotVerdict;
use crate::damage_cam::pen_cam::framing::Eye;
use crate::damage_cam::pen_cam::telling::Place;
use crate::damage_cam::pen_cam::timeline::verdict_color;
use crate::tank_viewer::{colour, ground, hit_look, line_ink, page_look, quiet_ink};
use crate::ui_font::{TEXT, UiFonts, font};

/// Resolution: the legs an arc is drawn in: under 4 degrees each.
const LEGS: usize = 24;

/// What is as large as its words are.
#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub(super) enum Word {
    Card,
    /// By its place in [`Figures::names`].
    Name(usize),
    Angle,
    /// Of a bounce: where the round touched the plate, and what the line is that stands on it there.
    Point,
    Normal,
    /// How thick a plate is, and how much of it lay on the round's way.
    Thick,
    Line,
}

/// A line, by its place in [`Laid::lines`].
#[derive(Component)]
pub(super) struct Stroke(usize);

/// What holds the sizes of a plate while it is pointed at ([`sizes`]).
#[derive(Component)]
pub(super) struct Sizes;

/// Where the card stands, which it leaves only for cause, and everything with it in the last picture.
#[derive(Default)]
pub(super) struct Places {
    /// The round came from the right.
    from_right: bool,
    spot: Option<usize>,
    pub(super) laid: Laid,
}

pub(super) fn write(
    notes: &mut ChildSpawnerCommands,
    fonts: &UiFonts,
    signs: (&mut Signs, &mut Assets<Image>),
    figures: &Figures,
) {
    let look = page_look();
    let card_line = look.verdict.line_px.0.0;
    let leaders = 1 + figures.names.len();
    let light = TEXT.with_alpha(look.verdict.line_share.0.0);
    if figures.angle.is_some() {
        drawing(notes, leaders..leaders + Angle::LINES);
    }
    // The card's goes over a light plate.
    let (edge, dark) = (look.angle.under_px.0.0, look.angle.under_share.0.0);
    stroke(notes, 0, card_line + edge, ground(dark));
    (0..leaders).for_each(|nth| stroke(notes, nth, card_line, light));
    if let Some(met) = &figures.angle {
        let (large, small) = (look.angle.figure_px.0.0, look.verdict.name_px.0.0);
        figure(notes, fonts, Word::Angle, met.says(), large).with_child(unpressed(line(
            "Angle of impact",
            &fonts.body,
            small,
            TEXT,
        )));
        let of_normal = look.angle.normal_px.0.0;
        over(notes, Word::Normal, |_| {})
            .insert(Pickable::IGNORE)
            .with_child(unpressed(line(
                "Perpendicular",
                &fonts.body,
                of_normal,
                TEXT,
            )));
        let side = Val::Px(look.angle.point_px.0.0);
        over(notes, Word::Point, |node| {
            (node.width, node.height) = (side, side);
            node.border = UiRect::all(Val::Px(look.angle.point_edge_px.0.0));
            node.border_radius = BorderRadius::MAX;
        })
        .insert(unpressed((
            BackgroundColor(TEXT),
            BorderColor::all(ground(1.0)),
        )));
    }
    // Under what is read all the time.
    notes.spawn((
        Sizes,
        Pickable::IGNORE,
        Node {
            position_type: PositionType::Absolute,
            ..default()
        },
    ));
    for (nth, name) in figures.names.iter().enumerate() {
        let padding = look.names.padding_px.0.0;
        over(notes, Word::Name(nth), |node| {
            node.padding = UiRect::axes(Val::Px(padding.x), Val::Px(padding.y));
        })
        .insert((
            BackgroundColor(ground(look.ground_share.0.0)),
            Target::Part(name.part),
            Hovered::default(),
        ))
        .with_child(line(&name.says, &fonts.hud, look.names.text_px.0.0, TEXT));
    }
    card(notes, fonts, signs, figures);
}

/// The sizes of a plate that is pointed at, into its [`Sizes`], the standing ones of `figures` left as they are.
pub(super) fn sizes(
    sizes: &mut ChildSpawnerCommands,
    fonts: &UiFonts,
    figures: &Figures,
    met: &Met,
) {
    let (first, large) = (figures.standing(), page_look().sizes.figure_px.0.0);
    let mm = |m: f32| format!("{:.0} mm", m * 1e3);
    let lines = if figures.angle.is_some() {
        Met::ONE_SIZE
    } else {
        figure(sizes, fonts, Word::Angle, met.angle.says(), large);
        figure(sizes, fonts, Word::Line, mm(met.line), large);
        Met::LINES
    };
    figure(sizes, fonts, Word::Thick, mm(met.thick), large);
    drawing(sizes, first..first + lines);
}

/// A figure on the picture, which takes no press.
fn figure<'a>(
    notes: &'a mut ChildSpawnerCommands,
    fonts: &UiFonts,
    word: Word,
    says: String,
    px: f32,
) -> EntityCommands<'a> {
    let mut figure = over(notes, word, |_| {});
    figure.insert(Pickable::IGNORE);
    figure.with_child(unpressed(line(&says, &fonts.hud, px, TEXT)));
    figure
}

/// `what`, which leaves the mouse to what is under it.
fn unpressed(what: impl Bundle) -> impl Bundle {
    (Pickable::IGNORE, what)
}

/// The thin lines of a drawing, dark at their edges.
fn drawing(notes: &mut ChildSpawnerCommands, lines: Range<usize>) {
    let look = &page_look().angle;
    let (thin, dark) = (look.line_px.0.0, ground(look.under_share.0.0));
    (lines.clone()).for_each(|nth| stroke(notes, nth, thin + look.under_px.0.0, dark));
    lines.for_each(|nth| stroke(notes, nth, thin, TEXT));
}

/// `text` on one line.
pub(super) fn line(text: &str, face: &Handle<Font>, px: f32, ink: Color) -> impl Bundle {
    (
        Text::new(text),
        font(face, px),
        TextColor(ink),
        TextLayout::no_wrap(),
    )
}

/// A node that is put where `word` belongs.
fn over<'a>(
    notes: &'a mut ChildSpawnerCommands,
    word: Word,
    more: impl FnOnce(&mut Node),
) -> EntityCommands<'a> {
    let mut node = Node {
        position_type: PositionType::Absolute,
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        ..default()
    };
    more(&mut node);
    notes.spawn((word, Visibility::Hidden, node))
}

fn stroke(notes: &mut ChildSpawnerCommands, nth: usize, wide: f32, ink: Color) {
    notes.spawn((
        Stroke(nth),
        Visibility::Hidden,
        Pickable::IGNORE,
        Node {
            position_type: PositionType::Absolute,
            height: Val::Px(wide),
            ..default()
        },
        BackgroundColor(ink),
    ));
}

/// The verdict, what was hit, and why it came so.
fn card(
    notes: &mut ChildSpawnerCommands,
    fonts: &UiFonts,
    (signs, images): (&mut Signs, &mut Assets<Image>),
    figures: &Figures,
) {
    let look = &page_look().verdict;
    let tone = verdict_color(figures.verdict);
    let padding = look.padding_px.0.0;
    over(notes, Word::Card, |node| {
        node.align_items = AlignItems::FlexStart;
        node.row_gap = Val::Px(look.gap_px.0.0);
        node.padding = UiRect::axes(Val::Px(padding.x), Val::Px(padding.y));
        node.border = UiRect::top(Val::Px(look.edge_px.0.0));
    })
    .insert((
        BackgroundColor(ground(page_look().ground_share.0.0)),
        BorderColor::all(tone),
    ))
    .with_children(|card| {
        card.spawn(row()).with_children(|head| {
            let of = (figures.verdict, figures.burst);
            head.spawn(signs.of(images, of, look.title_px.0.0));
            head.spawn(line(&says(figures), &fonts.hud, look.title_px.0.0, tone));
        });
        card.spawn(line(&figures.struck, &fonts.body, look.name_px.0.0, TEXT));
        if let Some(went) = figures.went {
            bars(card, fonts, &figures.plates, went, tone);
        }
        if let Some(crew) = &figures.crew {
            knocked_out(card, fonts, crew);
        }
    });
}

fn row() -> Node {
    Node {
        align_items: AlignItems::Center,
        column_gap: Val::Px(page_look().verdict.gap_px.0.0),
        ..default()
    }
}

/// What came of it, and where the round burst if it did.
fn says(figures: &Figures) -> String {
    let verdict = match figures.verdict {
        ShotVerdict::Penetration => "Penetrated",
        ShotVerdict::NonPen => "Not penetrated",
        ShotVerdict::Ricochet => "Ricochet",
        ShotVerdict::Damaged => "Damaged",
    };
    let burst = match figures.burst {
        None => "",
        Some(Place::Inside) => ", burst inside",
        Some(Place::Outside) => ", burst outside",
    };
    format!("{verdict}{burst}")
}

/// The armour and what the round had against it, one over the other at one scale.
fn bars(card: &mut ChildSpawnerCommands, fonts: &UiFonts, plates: &[Met], went: f32, tone: Color) {
    let (look, faces) = (&page_look().verdict, &hit_look().tank.faces);
    let armour: f32 = plates.iter().map(|plate| plate.line).sum();
    let scale = look.bar_px.0.0.x / armour.max(went);
    let last = plates.len() - 1;
    let parts = plates.iter().enumerate().map(|(nth, plate)| {
        let is_last = nth == last;
        let face = if is_last {
            &faces.struck
        } else {
            &faces.passed
        };
        (plate.line * scale, colour(face.0, 1.0))
    });
    bar(card, fonts, ("Armour", Target::Plate(last)), parts, armour);
    let of_round = std::iter::once((went * scale, tone));
    bar(card, fonts, ("Penetration", Target::Round), of_round, went);
}

/// What it says and is about, a bar of `parts` so many UI pixels long each, and `all` of it (m) in millimetres.
fn bar(
    card: &mut ChildSpawnerCommands,
    fonts: &UiFonts,
    (says, about): (&str, Target),
    parts: impl Iterator<Item = (f32, Color)>,
    all: f32,
) {
    let look = &page_look().verdict;
    let small = look.name_px.0.0;
    card.spawn((row(), about, Hovered::default()))
        .with_children(|row| {
            row.spawn((
                line(says, &fonts.body, small, quiet_ink()),
                Node {
                    width: Val::Px(look.label_px.0.0),
                    flex_shrink: 0.0,
                    ..default()
                },
            ));
            row.spawn(Node {
                column_gap: Val::Px(look.bar_gap_px.0.0),
                ..default()
            })
            .with_children(|bar| {
                for (long, ink) in parts {
                    bar.spawn((
                        Node {
                            width: Val::Px(long),
                            height: Val::Px(look.bar_px.0.0.y),
                            ..default()
                        },
                        BackgroundColor(ink),
                    ));
                }
            });
            let figure = format!("{:.0}", all * 1e3);
            row.spawn(line(&figure, &fonts.hud, look.figure_px.0.0, TEXT));
            row.spawn(line("mm", &fonts.body, small, quiet_ink()));
        });
}

/// That the tank was knocked out, and how many of its crew are in action.
fn knocked_out(card: &mut ChildSpawnerCommands, fonts: &UiFonts, crew: &Crew) {
    let (look, parts) = (&page_look().verdict, &hit_look().parts);
    let mark = look.crew_px.0.0;
    card.spawn((
        Node {
            flex_direction: FlexDirection::Column,
            align_self: AlignSelf::Stretch,
            row_gap: Val::Px(look.gap_px.0.0),
            padding: UiRect::top(Val::Px(look.gap_px.0.0)),
            border: UiRect::top(Val::Px(look.line_px.0.0)),
            ..default()
        },
        BorderColor::all(line_ink()),
    ))
    .with_children(|part| {
        part.spawn(line(
            "Tank knocked out",
            &fonts.hud,
            look.figure_px.0.0,
            colour(parts.out.crew.0, 1.0),
        ));
        part.spawn(row()).with_children(|row| {
            for nth in 0..crew.of {
                let of = if nth < crew.up {
                    &parts.whole
                } else {
                    &parts.out
                };
                row.spawn((
                    Node {
                        width: Val::Px(mark.x),
                        height: Val::Px(mark.y),
                        border_radius: BorderRadius::top(Val::Px(0.5 * mark.x)),
                        ..default()
                    },
                    BackgroundColor(colour(of.crew.0, 1.0)),
                ));
            }
            let up = format!("Crew in action {} of {}", crew.up, crew.of);
            row.spawn(line(&up, &fonts.body, look.name_px.0.0, quiet_ink()));
        });
    });
}

/// Put every word and line where its thing is seen from the eye of this frame. One whose size is not known yet, or whose
/// thing lies behind the eye, is not there.
pub(super) fn place(
    mut pages: Query<&mut HitsPage>,
    pictures: Query<&ComputedNode, With<Picture>>,
    mut words: Query<(&Word, &ComputedNode, &mut UiTransform, &mut Visibility), Without<Stroke>>,
    mut strokes: Query<(&Stroke, &mut Node, &mut UiTransform, &mut Visibility)>,
) {
    let px = |node: &ComputedNode| node.size() * node.inverse_scale_factor();
    let size = px(pictures.single().expect(ONE));
    let Some(shown) = &mut pages.single_mut().expect(ONE).shown else {
        return; // Nothing is written.
    };
    let of = |which: Word| {
        let written =
            |(word, node, ..): &(&Word, &ComputedNode, _, _)| **word == which && !node.is_empty();
        words.iter().find(written).map(|(_, node, ..)| px(node))
    };
    let laid = (size.min_element() > 0.0).then(|| {
        let sees = Seen {
            eye: shown.eye.in_picture(size),
            size,
        };
        sees.lay(
            &shown.figures,
            &mut shown.places,
            shown.pointing.plate(),
            of,
        )
    });
    shown.places.laid = laid.flatten().unwrap_or_default();
    let laid = &shown.places.laid;
    for (word, _, mut place, mut visibility) in &mut words {
        let Some((_, at)) = laid.words.iter().find(|(of, _)| of == word) else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        visibility.set_if_neq(Visibility::Inherited);
        place.set_if_neq(UiTransform::from_translation(Val2::px(at.x, at.y)));
    }
    for (stroke, mut node, mut place, mut visibility) in &mut strokes {
        let Some(&(from, to)) = laid.lines.get(stroke.0) else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        visibility.set_if_neq(Visibility::Inherited);
        let Val::Px(wide) = node.height else {
            unreachable!("a stroke is spawned as wide as it is");
        };
        let long = from.distance(to).ceil();
        let width = Val::Px(long);
        if node.width != width {
            node.width = width;
        }
        // A node turns about its middle.
        let corner = 0.5 * (from + to - Vec2::new(long, wide));
        place.set_if_neq(UiTransform {
            translation: Val2::px(corner.x, corner.y),
            rotation: Rot2::radians((to - from).to_angle()),
            ..default()
        });
    }
}

/// Where everything stands in the picture, in its UI pixels.
#[derive(Default)]
pub(super) struct Laid {
    /// Each by its upper left corner.
    words: Vec<(Word, Vec2)>,
    /// By their ends: the card's, those of the names, the angle's ([`Angle::drawn`]), those of a plate's sizes.
    lines: Vec<(Vec2, Vec2)>,
    pub(super) card: Rect,
    /// Points on what is drawn of the plate, which nothing else may hide.
    pub(super) drawn: Vec<Vec2>,
}

impl Figures {
    /// How many lines are drawn of the hit itself.
    fn standing(&self) -> usize {
        1 + self.names.len() + self.angle.as_ref().map_or(0, |_| Angle::LINES)
    }
}

/// A picture of this `size` seen from `eye`.
struct Seen {
    eye: Eye,
    size: Vec2,
}

impl Seen {
    fn at(&self, point: Vec3) -> Option<Vec2> {
        self.eye.sees(point, self.size)
    }

    /// A word of `size` that would stand at `at`, held where no edge and no button is.
    fn held(&self, at: Vec2, size: Vec2) -> Rect {
        let look = page_look();
        let (edge, clear) = (look.edge_px.0.0, look.clear_px.0.0);
        let most = self.size - size - Vec2::new(edge, clear.y);
        let low = Vec2::new(edge, clear.x);
        let at = at.min(most).max(low);
        Rect::from_corners(at, at + size)
    }

    /// With the sizes of the plate that is `pointed` at. `None` until the `size` of every word of the hit itself is known,
    /// or from an eye that what they are about lies behind.
    fn lay(
        &self,
        figures: &Figures,
        places: &mut Places,
        pointed: Option<usize>,
        size: impl Fn(Word) -> Option<Vec2>,
    ) -> Option<Laid> {
        let angle = match &figures.angle {
            Some(met) => {
                let drawn = met.drawn(self, page_look().angle.radius_px.0.0)?;
                let point = Rect::from_center_size(drawn.corner, size(Word::Point)?);
                let stand = [
                    (Word::Angle, drawn.figure(size(Word::Angle)?)),
                    (Word::Normal, drawn.past_top(size(Word::Normal)?)),
                    (Word::Point, point),
                ];
                Some((stand, drawn))
            }
            None => None,
        };
        let (card, leader) = self.card(figures, places, size(Word::Card)?, angle.as_ref())?;
        let (mut words, mut lines) = (vec![(Word::Card, card.min)], vec![leader]);
        let mut names: Vec<Rect> = Vec::new();
        for (nth, name) in figures.names.iter().enumerate() {
            let size = size(Word::Name(nth))?;
            let (at, over) = (self.at(name.at)?, page_look().names.over_px.0.0);
            let stands = self.held(at - Vec2::new(0.5 * size.x, size.y + over), size);
            let stands = self.apart(stands, card, &names);
            lines.push((Vec2::new(stands.center().x, stands.max.y), at));
            words.push((Word::Name(nth), stands.min));
            names.push(stands);
        }
        let mut busy = Vec::new();
        if let Some((stand, drawn)) = &angle {
            words.extend(stand.map(|(word, stands)| (word, stands.min)));
            lines.extend(drawn.lines());
            busy.extend(drawn.points());
            busy.extend(stand.iter().flat_map(|(_, stands)| corners(*stands)));
        }
        let plate = pointed.map(|nth| &figures.plates[nth]);
        let sizes = plate.and_then(|plate| self.sizes(figures, plate, size));
        for (word, stands) in sizes.iter().flat_map(|sizes| &sizes.words) {
            words.push((*word, stands.min));
            busy.extend(corners(*stands));
        }
        for &(from, to) in sizes.iter().flat_map(|sizes| &sizes.lines) {
            lines.push((from, to));
            busy.extend([from, from.midpoint(to), to]);
        }
        Some(Laid {
            words,
            lines,
            card,
            drawn: busy,
        })
    }

    /// How thick `plate` is, square to its face, beside the round's way along that face, whichever way along it is seen
    /// best; and unless the round came off it, the angle it came at, and how much of the plate lay on its way, on that
    /// way itself. Each figure stands on its own side.
    fn sizes(
        &self,
        figures: &Figures,
        plate: &Met,
        size: impl Fn(Word) -> Option<Vec2>,
    ) -> Option<Drawing> {
        /// Resolution, UI pixels: a way is seen by so much of it.
        const SPAN: f32 = 60.0;
        let look = &page_look().sizes;
        let Angle { at, normal, back } = plate.angle;
        let px = self.eye.px_at(at, self.size)?.recip();
        let corner = self.at(at)?;
        let goes = self.at(at - back * SPAN * px)? - corner;
        let side = plate.angle.side();
        let is_off = figures.angle.is_some();
        // Along the face, in the plane of the angle or square to it.
        let across = normal.cross(side);
        let seen = |way: Vec3| {
            Some(
                (self.at(at + way * SPAN * px)? - corner)
                    .perp_dot(goes)
                    .abs(),
            )
        };
        let along = if is_off || seen(side)? >= seen(across)? {
            side
        } else {
            across
        };
        let out = (self.at(at + along * SPAN * px)? - corner).normalize_or(Vec2::X);
        let mut drawing = Drawing::default();
        let half = 0.5 * figures.round.calibre;
        let aside = at + along * (half + look.aside_px.0.0 * px);
        let thick = (self.at(aside)?, self.at(aside - normal * plate.thick)?);
        drawing.size(Word::Thick, thick, out, size(Word::Thick)?);
        if is_off {
            return Some(drawing);
        }
        let line = (corner, self.at(at - back * plate.line)?);
        drawing.size(Word::Line, line, -out, size(Word::Line)?);
        let foot = half.max(look.foot_px.0.0 * px) * side;
        drawing
            .lines
            .push((self.at(at - foot)?, self.at(at + foot)?));
        let past = figures
            .round
            .base
            .map_or(0.0, |base| base.distance(at) / px + look.past_round_px.0.0);
        let angle = plate.angle.drawn(self, past.max(look.radius_px.0.0))?;
        drawing.lines.extend(angle.lines());
        let stands = angle.figure(size(Word::Angle)?);
        drawing.words.push((Word::Angle, stands));
        Some(drawing)
    }

    /// `name` where it meets neither the card nor one of `others`: past them, up or down.
    fn apart(&self, mut name: Rect, card: Rect, others: &[Rect]) -> Rect {
        /// Resolution: as often as it moves; in a thicker crowd names meet.
        const STEPS: usize = 14;
        let apart = page_look().names.apart_px.0.0;
        for _ in 0..STEPS {
            let meets = |other: &&Rect| !other.inflate(0.5 * apart).intersect(name).is_empty();
            let Some(other) = std::iter::once(&card).chain(others).find(meets) else {
                break;
            };
            let is_over = other != &card && name.center().y < other.center().y;
            let y = if is_over {
                other.min.y - apart - name.height()
            } else {
                other.max.y + apart
            };
            name = Rect::from_corners(
                Vec2::new(name.min.x, y),
                Vec2::new(name.max.x, y + name.height()),
            );
        }
        name
    }

    /// The card, and its line to what it is about: in the first of its places where it covers neither the round's way nor
    /// the angle, and its line crosses no angle; and there for as long as that holds.
    fn card(
        &self,
        figures: &Figures,
        places: &mut Places,
        size: Vec2,
        angle: Option<&([(Word, Rect); 3], Drawn)>,
    ) -> Option<(Rect, (Vec2, Vec2))> {
        /// Resolution, metres: so much of the round's way to the plate is kept in sight, and told by so many points.
        const WAY: (f32, usize) = (0.6, 16);
        /// Resolution, UI pixels: a round that comes nearly end on comes from neither side.
        const ASIDE: f32 = 24.0;
        /// Resolution: a line by so many points.
        const POINTS: usize = 20;
        let look = &page_look().verdict;
        let about = self.at(figures.about)?;
        let came = self.at(figures.at - figures.along * WAY.0)?;
        let at = self.at(figures.at)?;
        if (came.x - at.x).abs() > ASIDE {
            places.from_right = came.x > at.x;
        }
        let along = |from: Vec2, to: Vec2, points: usize| {
            (0..=points).map(move |nth| from.lerp(to, nth as f32 / points as f32))
        };
        let mut busy: Vec<Vec2> = along(came, at, WAY.1).collect();
        if let Some((stand, drawn)) = angle {
            busy.extend(drawn.points());
            busy.extend(stand.iter().flat_map(|(_, stands)| corners(*stands)));
        }
        let off = look.off_px.0.0;
        let (left, right) = (about.x - off.x - size.x, about.x + off.x);
        let (near, far) = if places.from_right {
            (right, left)
        } else {
            (left, right)
        };
        let (over, under) = (about.y - size.y - off.y, about.y + off.y);
        let spots = [(near, over), (far, over), (far, under), (near, under)];
        // Beside an angle, which is on the side the round came from, the other side comes first.
        let order = if angle.is_some() {
            [1, 2, 0, 3]
        } else {
            [0, 1, 2, 3]
        };
        let stands = |spot: usize| self.held(spots[spot].into(), size);
        let leader = |card: Rect| (about.clamp(card.min, card.max), about);
        let faults = |spot: usize| {
            let card = stands(spot);
            let covered = busy.iter().filter(|&&at| card.contains(at)).count();
            let (from, to) = leader(card);
            let crossed = angle.map_or(0, |(_, drawn)| {
                along(from, to, POINTS)
                    .filter(|&at| drawn.holds(at))
                    .count()
            });
            covered + crossed
        };
        let spot = match places.spot.filter(|&spot| faults(spot) == 0) {
            Some(spot) => spot,
            // The first of those with the fewest.
            None => (order.into_iter().min_by_key(|&spot| faults(spot))).expect("it has places"),
        };
        places.spot = Some(spot);
        let card = stands(spot);
        Some((card, leader(card)))
    }
}

fn corners(of: Rect) -> [Vec2; 4] {
    let (low, high) = (of.min, of.max);
    [
        low,
        high,
        Vec2::new(low.x, high.y),
        Vec2::new(high.x, low.y),
    ]
}

/// The sizes of a plate as they are seen.
#[derive(Default)]
struct Drawing {
    words: Vec<(Word, Rect)>,
    lines: Vec<(Vec2, Vec2)>,
}

impl Drawing {
    /// A line from end to end with a tick at each, and its figure of this `size` to its side, `out` being a unit.
    fn size(&mut self, word: Word, (from, to): (Vec2, Vec2), out: Vec2, size: Vec2) {
        let look = &page_look().sizes;
        let tick = (to - from).normalize_or(Vec2::Y).perp() * look.tick_px.0.0;
        self.lines.push((from, to));
        self.lines
            .extend([from, to].map(|end| (end - tick, end + tick)));
        let Vec2 {
            x: level,
            y: upright,
        } = look.off_px.0.0;
        let off = upright.lerp(level, out.x.abs());
        let stands = Rect::from_center_size(from.midpoint(to) + out * off, size);
        self.words.push((word, stands));
    }
}

impl Met {
    /// How many lines draw one size of a plate; and all there are of it ([`Seen::sizes`]).
    const ONE_SIZE: usize = 3;
    const LINES: usize = 2 * Self::ONE_SIZE + 1 + Angle::LINES;
}

/// An angle as it is seen: its corner, the end of the plate's perpendicular, its arc from that to the round's way, and
/// the sign of a right angle between that and the plate.
struct Drawn {
    corner: Vec2,
    top: Vec2,
    arc: [Vec2; LEGS + 1],
    square: [Vec2; 3],
}

impl Angle {
    /// How many lines draw one.
    const LINES: usize = 1 + LEGS + 2;

    pub(super) fn says(&self) -> String {
        format!("{:.0}°", self.radians().to_degrees())
    }

    /// The unit way along the face on the side the round came from; any of them for one that came square on.
    pub(super) fn side(&self) -> Vec3 {
        (self.back - self.normal * self.back.dot(self.normal))
            .try_normalize()
            .unwrap_or_else(|| self.normal.any_orthonormal_vector())
    }

    /// Its arc `radius` UI pixels from its corner. It lies in its own plane in the tank's space, and so turns with the
    /// tank.
    fn drawn(&self, seen: &Seen, radius: f32) -> Option<Drawn> {
        let look = &page_look().angle;
        let px = seen.eye.px_at(self.at, seen.size)?.recip();
        let side = self.side();
        let on = |turn: f32, px_off: f32| {
            let way = self.normal * turn.cos() + side * turn.sin();
            seen.at(self.at + way * px_off * px)
        };
        let square = look.square_px.0.0;
        let mut arc = [Vec2::ZERO; LEGS + 1];
        for (nth, at) in arc.iter_mut().enumerate() {
            *at = on(self.radians() * nth as f32 / LEGS as f32, radius)?;
        }
        Some(Drawn {
            corner: seen.at(self.at)?,
            top: on(0.0, radius + look.arm_px.0.0)?,
            arc,
            // On the side of the perpendicular where the angle is not.
            square: [
                on(0.0, square)?,
                on(-0.5 * FRAC_PI_2, square * 2.0_f32.sqrt())?,
                on(-FRAC_PI_2, square)?,
            ],
        })
    }
}

impl Drawn {
    fn lines(&self) -> impl Iterator<Item = (Vec2, Vec2)> + '_ {
        let legs = |points: &[Vec2]| {
            points
                .windows(2)
                .map(|leg| (leg[0], leg[1]))
                .collect::<Vec<_>>()
        };
        std::iter::once((self.corner, self.top))
            .chain(legs(&self.arc))
            .chain(legs(&self.square))
    }

    fn points(&self) -> impl Iterator<Item = Vec2> + '_ {
        let arm =
            |to: Vec2| (0..=LEGS).map(move |nth| self.corner.lerp(to, nth as f32 / LEGS as f32));
        (self.arc.iter().copied())
            .chain(arm(self.top))
            .chain(arm(self.arc[LEGS]))
    }

    /// Whether `at` lies between its arms.
    fn holds(&self, at: Vec2) -> bool {
        let ring = std::iter::once(self.corner).chain(self.arc);
        let next = self.arc.into_iter().chain([self.corner]);
        // An odd number of its edges lie to the right of it.
        let crossed = ring.zip(next).filter(|(a, b)| {
            (a.y > at.y) != (b.y > at.y) && at.x < (b.x - a.x) * (at.y - a.y) / (b.y - a.y) + a.x
        });
        crossed.count() % 2 == 1
    }

    /// Where the name of the line that stands on the plate does, of this `size`.
    fn past_top(&self, size: Vec2) -> Rect {
        let out = (self.top - self.corner).normalize_or(Vec2::NEG_Y);
        let off = (0.5 * size).dot(out.abs()) + page_look().angle.normal_off_px.0.0;
        Rect::from_center_size(self.top + out * off, size)
    }

    /// Where its number of this `size` stands: past the middle of the arc, as far out as leaves arc and arms free.
    fn figure(&self, size: Vec2) -> Rect {
        /// Resolution, UI pixels: the steps it is tried in, and how far it goes at most: from an eye in its plane the arc
        /// is a line, and no place is free.
        const STEP: f32 = 6.0;
        const FAR: f32 = 260.0;
        /// Resolution, UI pixels: the arc is known by its points, and a figure so far off them is off the lines between.
        const CLEAR: f32 = 8.0;
        let middle = self.arc[LEGS / 2] - self.corner;
        let (out, long) = (middle.normalize_or(Vec2::NEG_Y), middle.length());
        let mut off = page_look().angle.off_px.0.0;
        loop {
            let stands = Rect::from_center_size(self.corner + out * (long + off), size);
            if off > FAR || !self.points().any(|at| stands.inflate(CLEAR).contains(at)) {
                return stands;
            }
            off += STEP;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::damage_cam::pen_cam::bodies;
    use crate::damage_cam::pen_cam::plan::Way;
    use crate::damage_cam::pen_cam::plan::tests::Record;
    use crate::damage_cam::pen_cam::rays::Rays;
    use crate::damage_cam::pen_cam::telling::tests::ON_PAGE;

    /// The round's way, the plate's perpendicular and the angle between them meet where the round touched the plate, in the
    /// tank and in the picture; and the angle is the one the record has the round come at. A player asked what it was
    /// measured from. Mutants: an angle at the turn of the round's middle, half its width over the plate; one from the
    /// plate's face; an arc that ends beside the round's way.
    #[test]
    fn a_bounce_s_angle_stands_on_the_point_that_was_touched() {
        let size = Vec2::new(1600.0, 1000.0); // Fixture.
        let mut bounces = 0;
        for (
            Record {
                stem,
                report,
                plan,
                kind,
            },
            told,
        ) in &*ON_PAGE
        {
            let Way::Angle { turn, normal, .. } = plan.way else {
                continue;
            };
            bounces += 1;
            let figures = Figures::of(kind, report, plan, &[], false);
            let met = figures.angle.as_ref().expect("a bounce has its angle");
            assert!(plan.line.at(turn).distance(met.at) < 1e-4, "{stem}");
            let of_plate = bodies::of(kind, &report.stance);
            let rays = Rays::new(
                (of_plate.iter()).filter(|body| Some(body.node) == plan.struck.as_deref()),
            );
            let face =
                (rays.entered(met.at + normal * 0.05, -normal, 0.1)).expect("it has a face there");
            assert!(
                (face.at - 0.05).abs() < 2e-3,
                "{stem}: {} m off the face",
                face.at - 0.05
            );
            let came = Vec3::from(report.ricochets[0].incoming);
            let angle = (-came).angle_between(normal);
            assert!((met.radians() - angle).abs() < 1e-2, "{stem}");

            let seen = Seen {
                eye: told.eyes.close,
                size,
            };
            let radius = page_look().angle.radius_px.0.0;
            let drawn = met.drawn(&seen, radius).unwrap();
            let (at, way) = (
                seen.at(met.at).unwrap(),
                seen.at(met.at - came * 0.1).unwrap(),
            );
            assert!(drawn.corner.distance(at) < 0.1, "{stem}");
            let arm = drawn.arc[LEGS] - drawn.corner;
            assert!(arm.angle_to(way - at).abs() < 2e-2, "{stem}");
            assert!(arm.length() > 0.5 * radius, "{stem}: seen from its edge");
        }
        assert!(bounces > 0, "a recorded round bounced");
    }
}
