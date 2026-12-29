//! The label at the mouse: what the plate is that the mouse is on, of what steel, how thick it is and how
//! much of it a round would pass on the line of sight; the same of all the plates until the line is in the
//! tank; and the cut there ([`cut`]).

use std::time::Duration;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::ui::{ComputedUiRenderTargetInfo, UiGlobalTransform, UiScale, UiTransform, Val2};

use super::super::eye::EyeCamera;
use super::super::stand::OnStand;
use super::canvas::{Canvas, Line, closed};
use super::look::{self, Icon, IconsLook, colour};
use super::plates::{Plates, Way};
use super::{Armour, Piece, Shown, Switch, cut};
use crate::kind::{Kind, KindId};
use crate::painting::Ink;
use crate::tank_viewer::{Beside, Sight};
use crate::ui_font::{TEXT, UiFonts, font};

/// What stands on the line of sight through the mouse, in the tank's own frame, metres.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Reading {
    /// The first plate it meets, by its place in [`Plates`].
    pub(super) plate: usize,
    /// The line, from where it goes into that plate.
    pub(super) sight: Ray3d,
    /// Level, the way the eye faces: a line straight down has no way of its own.
    pub(super) ahead: Vec3,
    /// How thick the plate is there.
    pub(super) plain: f32,
    /// How much of it the line passes before it comes out into the open.
    pub(super) seen: f32,
    /// All the plates on the line until it is in the tank, measured from where [`Self::sight`] starts.
    pub(super) way: Option<Way>,
}

impl Reading {
    /// `None` where `line` meets no steel.
    fn of(plates: &Plates, line: Ray3d, ahead: Vec3) -> Option<Self> {
        let passages = plates.along(line);
        let (plate, first) = passages.first()?;
        let way = plates.way(line, &passages).map(|mut way| {
            for (enters, leaves) in &mut way.steel {
                *enters -= first.enters;
                *leaves -= first.enters;
            }
            way
        });
        Some(Self {
            plate: *plate,
            sight: Ray3d::new(line.get_point(first.enters), line.direction),
            ahead,
            plain: plates.steel[*plate].thickness(line, first)?,
            seen: first.matter,
            way,
        })
    }
}

/// What the label tells of; `None` while it is away.
#[derive(Resource, Default, PartialEq)]
pub(super) struct Pointed(Option<Reading>);

#[derive(Component)]
pub(super) struct Label;

/// A text of the label, in two parts.
#[derive(Component)]
pub(crate) enum Says {
    /// The plate's name and, quieter, its steel.
    Name,
    /// [`Reading::plain`] and its unit.
    Plain,
    /// [`Reading::seen`] and its unit.
    Seen,
    /// [`Way::plain`] and [`Way::seen`] of [`Reading::way`], each and its unit.
    TotalPlain,
    TotalSeen,
}

/// What stands in the label's second column: [`Reading::way`], out of sight where there is none.
#[derive(Component)]
pub(super) struct Total;

#[derive(Component)]
pub(super) struct CutPicture;

/// The drawing beside a number.
#[derive(Component)]
pub(super) struct Drawing(fn(&IconsLook) -> &Icon);

/// The label, out of sight until the mouse is on a plate. The last child of the screen, so that it lies
/// over the rest of it.
pub(crate) fn spawn_label(screen: &mut ChildSpawnerCommands, fonts: &UiFonts) {
    let (look, icons, cut) = (&look::get().label, &look::get().icons, &look::get().cut);
    let quiet = TextColor(colour(look.quiet.0, 1.0));
    let sized = |size: Vec2| Node {
        width: Val::Px(size.x),
        height: Val::Px(size.y),
        flex_shrink: 0.0,
        ..default()
    };
    let padding = look.padding_px.0.0;
    screen
        .spawn((
            Label,
            Pickable::IGNORE,
            Visibility::Hidden,
            Node {
                position_type: PositionType::Absolute,
                left: Val::ZERO,
                top: Val::ZERO,
                width: Val::Px(look.width_px.0.0),
                padding: UiRect {
                    top: Val::Px(padding.y),
                    ..UiRect::all(Val::Px(padding.x))
                },
                border_radius: BorderRadius::all(Val::Px(look.radius_px.0.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(look.row_gap_px.0.0),
                ..default()
            },
            BackgroundColor(colour(look.ground.0, look.ground_share.0.0)),
        ))
        .with_children(|label| {
            let text =
                |parent: &mut ChildSpawnerCommands, says, px: f32, beside: &str, beside_px| {
                    parent
                        .spawn((
                            says,
                            Pickable::IGNORE,
                            Text::default(),
                            font(&fonts.hud, px),
                            TextColor(TEXT),
                        ))
                        .with_child((
                            Pickable::IGNORE,
                            TextSpan::new(beside),
                            font(&fonts.body, beside_px),
                            quiet,
                        ));
                };
            text(label, Says::Name, look.name_px.0.0, "", look.name_px.0.0);
            let row = || Node {
                align_items: AlignItems::Center,
                column_gap: Val::Px(look.icon_gap_px.0.0),
                ..default()
            };
            let column = || Node {
                width: Val::Px(look.column_px.0.0),
                flex_shrink: 0.0,
                ..default()
            };
            label
                .spawn((Pickable::IGNORE, row()))
                .with_children(|heads| {
                    heads.spawn((Pickable::IGNORE, sized(icons.size_px.0.0.with_y(0.0))));
                    let head = |says: &str| {
                        (
                            Pickable::IGNORE,
                            Text::new(says),
                            font(&fonts.body, look.head_px.0.0),
                            quiet,
                            column(),
                        )
                    };
                    heads.spawn(head("Plate"));
                    heads.spawn((Total, head("Total")));
                });
            let rows: [(fn(&IconsLook) -> &Icon, Says, Says); 2] = [
                (|icons| &icons.straight.0, Says::Plain, Says::TotalPlain),
                (|icons| &icons.passed.0, Says::Seen, Says::TotalSeen),
            ];
            for (drawing, plate, total) in rows {
                label.spawn((Pickable::IGNORE, row())).with_children(|row| {
                    row.spawn((
                        Drawing(drawing),
                        Pickable::IGNORE,
                        ImageNode::default(),
                        sized(icons.size_px.0.0),
                    ));
                    let number = |cell: &mut ChildSpawnerCommands, says| {
                        text(cell, says, look.number_px.0.0, " mm", look.unit_px.0.0);
                    };
                    (row.spawn((Pickable::IGNORE, column())))
                        .with_children(|cell| number(cell, plate));
                    (row.spawn((Total, Pickable::IGNORE, column())))
                        .with_children(|cell| number(cell, total));
                });
            }
            label.spawn((
                CutPicture,
                Pickable::IGNORE,
                ImageNode::default(),
                Node {
                    margin: UiRect::top(Val::Px(look.cut_gap_px.0.0 - look.row_gap_px.0.0)),
                    border_radius: BorderRadius::all(Val::Px(cut.radius_px.0.0)),
                    ..sized(cut.size_px.0.0)
                },
            ));
        });
}

/// Paint the drawings for the screen's own pixels: as the label is made, and when its screen changes.
pub(super) fn draw(
    mut drawings: Query<
        (&Drawing, &mut ImageNode, &ComputedUiRenderTargetInfo),
        Changed<ComputedUiRenderTargetInfo>,
    >,
    mut images: ResMut<Assets<Image>>,
) {
    let look = &look::get().icons;
    for (Drawing(icon), mut shown, screen) in &mut drawings {
        let (icon, scale) = (icon(look), screen.scale_factor());
        let size = (look.size_px.0.0 * scale).round().as_uvec2();
        let mut canvas = Canvas::new(size, Ink::CLEAR);
        let on_screen = |line: Line| line.map(|end| end * scale);
        let steel: Vec<Line> = closed(&icon.steel).into_iter().map(on_screen).collect();
        canvas.fill(&steel, look.steel.0.channels(), 1.0);
        let lines: Vec<Line> = (icon.lines.iter())
            .flat_map(|corners| corners.array_windows().copied().map(on_screen))
            .collect();
        canvas.draw(&lines, look.line_px.0.0 * scale, look.line.0.channels());
        *shown = ImageNode::new(images.add(canvas.image()));
    }
}

/// The player's line of sight and what it can meet.
#[derive(SystemParam)]
pub(super) struct Hand<'w, 's> {
    shown: Res<'w, Shown>,
    armour: Res<'w, Armour>,
    sight: Res<'w, Sight>,
    eyes: Query<'w, 's, &'static GlobalTransform, With<EyeCamera>>,
    tanks: Query<'w, 's, (&'static Kind, &'static Transform), With<OnStand>>,
}

impl Hand<'_, '_> {
    /// The tank that stands there, the line of sight through the mouse and [`Reading::ahead`], in the
    /// tank's own frame. `None` while the tank is shown or there is no line.
    fn points(&self) -> Option<(&Kind, Ray3d, Vec3)> {
        let line = (self.sight.0.as_ref())
            .filter(|_| *self.shown == Shown::Armour)?
            .line;
        let (eye, (kind, stands)) = (self.eyes.iter().next()?, self.tanks.iter().next()?);
        let own = stands.compute_affine().inverse();
        let direction = Dir3::new(own.transform_vector3(*line.direction))
            .expect("a tank stands unscaled, so a direction keeps its length");
        let line = Ray3d::new(own.transform_point3(line.origin), direction);
        let ahead = own.transform_vector3(Vec3::Y.cross(*eye.right()));
        Some((kind, line, ahead))
    }
}

/// Read the steel at the mouse, once for each line through a tank. Over a gap between two plates the last
/// reading stays a moment.
pub(super) fn read(
    hand: Hand,
    time: Res<Time<Real>>,
    mut pointed: ResMut<Pointed>,
    mut last: Local<Option<(KindId, Ray3d, Option<Reading>)>>,
    mut gone: Local<Duration>,
) {
    let Some((kind, line, ahead)) = hand.points() else {
        *gone = Duration::ZERO;
        pointed.set_if_neq(Pointed(None));
        return;
    };
    let same = (last.take()).filter(|(of, through, _)| of == kind.id() && *through == line);
    let (.., reading) = last.insert(same.unwrap_or_else(|| {
        let reading = Reading::of(hand.armour.of(kind), line, ahead);
        (kind.id().clone(), line, reading)
    }));
    if reading.is_some() {
        *gone = Duration::ZERO;
    } else {
        *gone += time.delta();
        if gone.as_secs_f32() < look::get().label.stays_secs.0.0 {
            return;
        }
    }
    pointed.set_if_neq(Pointed(reading.clone()));
}

/// Light the piece the label names, and no other.
pub(super) fn light(
    pointed: Res<Pointed>,
    armour: Res<Armour>,
    tanks: Query<&Kind, With<OnStand>>,
    mut pieces: Query<(&Piece, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    let read = pointed.0.as_ref().zip(tanks.iter().next());
    let lit = read.map_or(&[][..], |(reading, kind)| {
        let plate = &armour.of(kind).steel[reading.plate];
        kind.words().plate(kind.id().year, &plate.node).1
    });
    for (piece, mut worn) in &mut pieces {
        let steel = if lit.contains(&piece.0) {
            &armour.pointed
        } else {
            &armour.steel
        };
        if worn.0 != *steel {
            worn.0 = steel.clone();
        }
    }
}

/// Say what was read, and paint its cut.
pub(super) fn tell(
    (pointed, armour): (Res<Pointed>, Res<Armour>),
    tanks: Query<&Kind, With<OnStand>>,
    says: Query<(Entity, &Says)>,
    mut texts: TextUiWriter,
    mut totals: Query<&mut Visibility, With<Total>>,
    mut cuts: Query<(&mut ImageNode, &ComputedUiRenderTargetInfo), With<CutPicture>>,
    mut images: ResMut<Assets<Image>>,
) {
    let (Some(reading), Some(kind)) = (&pointed.0, tanks.iter().next()) else {
        return; // The label is away.
    };
    let plates = armour.of(kind);
    let plate = &plates.steel[reading.plate];
    let millimetres = |metres: f32| format!("{:.0}", metres * 1000.0);
    for (text, says) in &says {
        let said = match (says, &reading.way) {
            (Says::Name, _) => {
                *texts.text(text, 1) = format!(", {}", plate.steel);
                plate.name.clone()
            }
            (Says::Plain, _) => millimetres(reading.plain),
            (Says::Seen, _) => millimetres(reading.seen),
            (Says::TotalPlain, Some(way)) => millimetres(way.plain),
            (Says::TotalSeen, Some(way)) => millimetres(way.seen),
            (Says::TotalPlain | Says::TotalSeen, None) => continue, // Out of sight.
        };
        *texts.text(text, 0) = said;
    }
    for mut total in &mut totals {
        total.set_if_neq(match reading.way {
            Some(_) => Visibility::Inherited,
            None => Visibility::Hidden,
        });
    }
    for (mut picture, screen) in &mut cuts {
        let painted = cut::picture(plates, reading, &look::get().cut, screen.scale_factor());
        *picture = ImageNode::new(images.add(painted));
    }
}

/// Keep the label beside the mouse, and over the switch.
pub(super) fn follow(
    (pointed, sight): (Res<Pointed>, Res<Sight>),
    ui_scale: Res<UiScale>,
    switches: Query<(&ComputedNode, &UiGlobalTransform), With<Switch>>,
    mut labels: Query<
        (
            &ComputedNode,
            &ComputedUiRenderTargetInfo,
            &mut UiTransform,
            &mut Visibility,
        ),
        With<Label>,
    >,
    mut on_the_left: Local<bool>,
) {
    let look = &look::get().label;
    let mouse = (sight.0.as_ref())
        .filter(|_| pointed.0.is_some())
        .map(|sight| sight.mouse);
    for (label, screen, mut place, mut visibility) in &mut labels {
        let Some(mouse) = mouse else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        let scale = screen.scale_factor();
        let foot = (switches.iter())
            .map(|(switch, at)| at.translation.y - switch.size().y / 2.0)
            .fold(screen.physical_size().y as f32, f32::min);
        let free = vec2(screen.physical_size().x as f32, foot) / scale;
        let beside = Beside {
            mouse: mouse / ui_scale.0,
            size: label.size() / scale,
            free,
            off: look.off_mouse_px.0.0,
            edge: look.edge_px.0.0,
            steady: look.steady_px.0.0,
        };
        let at = beside.stands(&mut on_the_left) * scale;
        // On whole pixels, so that the cut stays sharp.
        let at = at.round() / scale;
        place.set_if_neq(UiTransform::from_translation(Val2::px(at.x, at.y)));
        visibility.set_if_neq(Visibility::Inherited);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Wherever the mouse is, the label lies whole in the window, clear of the switch and off the place it
    /// tells of, and it changes sides once on the way across: the player reads it while they move. Fixture:
    /// a label and what a small and a large window leave it. Mutants: a side that forgets the window's
    /// edge, a label that covers the switch, one that flickers between the sides.
    #[test]
    fn the_label_stays_in_the_window_and_off_the_mouse() {
        let (look, size) = (&look::get().label, vec2(268.0, 250.0));
        for free in [vec2(1180.0, 640.0), vec2(2560.0, 1200.0)] {
            for y in (0..free.y as u32).step_by(20) {
                let (mut on_the_left, mut turns) = (false, 0);
                for x in (0..free.x as u32).step_by(3) {
                    let mouse = vec2(x as f32, y as f32);
                    let was = on_the_left;
                    let beside = Beside {
                        mouse,
                        size,
                        free,
                        off: look.off_mouse_px.0.0,
                        edge: look.edge_px.0.0,
                        steady: look.steady_px.0.0,
                    };
                    let at = beside.stands(&mut on_the_left);
                    turns += u32::from(was != on_the_left);
                    let label = Rect::from_corners(at, at + size);
                    assert!(
                        label.min.cmpge(Vec2::ZERO).all() && label.max.cmple(free).all(),
                        "{label:?} leaves {free} with the mouse at {mouse}"
                    );
                    assert!(!label.contains(mouse), "{label:?} covers {mouse}");
                }
                assert_eq!(turns, 1, "it changes sides on the way across");
            }
        }
    }
}
