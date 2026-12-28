//! The label at the mouse: what the plate is that the mouse is on, of what steel, how thick it is and how
//! much of it a round would pass on the line of sight, and the cut there ([`cut`]).

use std::time::Duration;

use bevy::camera::NormalizedRenderTarget;
use bevy::ecs::system::SystemParam;
use bevy::picking::hover::DirectlyHovered;
use bevy::picking::pointer::{PointerId, PointerLocation, PointerPressState};
use bevy::prelude::*;
use bevy::ui::{ComputedUiRenderTargetInfo, UiGlobalTransform, UiScale, UiTransform, Val2};

use super::super::eye::{BareRoom, EyeCamera};
use super::super::stand::OnStand;
use super::canvas::{Canvas, Line, closed};
use super::look::{self, Icon, IconsLook, colour};
use super::plates::Plates;
use super::{Armour, Piece, Shown, Switch, cut};
use crate::kind::Kind;
use crate::painting::Ink;
use crate::ui_font::{TEXT, UiFonts, font};

/// What stands on the line of sight through the mouse, in the tank's own frame, metres.
#[derive(Clone, Copy, PartialEq, Debug)]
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
}

impl Reading {
    /// `None` where `line` meets no steel.
    fn of(plates: &Plates, line: Ray3d, ahead: Vec3) -> Option<Self> {
        let passages = plates.along(line);
        let (plate, first) = passages.first()?;
        Some(Self {
            plate: *plate,
            sight: Ray3d::new(line.get_point(first.enters), line.direction),
            ahead,
            plain: plates.0[*plate].thickness(line, first)?,
            seen: first.matter,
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
}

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
            let rows: [(Says, fn(&IconsLook) -> &Icon); 2] = [
                (Says::Plain, |icons| &icons.straight.0),
                (Says::Seen, |icons| &icons.passed.0),
            ];
            for (says, drawing) in rows {
                let row = Node {
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(look.icon_gap_px.0.0),
                    ..default()
                };
                label.spawn((Pickable::IGNORE, row)).with_children(|row| {
                    row.spawn((
                        Drawing(drawing),
                        Pickable::IGNORE,
                        ImageNode::default(),
                        sized(icons.size_px.0.0),
                    ));
                    text(row, says, look.number_px.0.0, " mm", look.unit_px.0.0);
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

/// The mouse, as picking knows it: a capture's hand moves no pointer of the window.
#[derive(SystemParam)]
pub(super) struct Mouse<'w, 's> {
    pointers: Query<
        'w,
        's,
        (
            &'static PointerId,
            &'static PointerLocation,
            &'static PointerPressState,
        ),
    >,
    windows: Query<'w, 's, &'static Window>,
}

impl Mouse<'_, '_> {
    /// Where it is on its screen, in that screen's own logical pixels, while it holds no button. `None` out
    /// of the window too.
    fn free(&self) -> Option<Vec2> {
        let mut pointers = self.pointers.iter();
        let (_, at, pressed) = pointers.find(|(id, ..)| **id == PointerId::Mouse)?;
        let at = at.location().filter(|_| !pressed.is_any_pressed())?;
        // Picking keeps the place where the mouse left the window.
        let gone = match at.target {
            NormalizedRenderTarget::Window(window) => (self.windows.get(window.entity()))
                .is_ok_and(|window| window.cursor_position().is_none()),
            _ => false,
        };
        (!gone).then_some(at.position)
    }
}

/// The mouse over the armour.
#[derive(SystemParam)]
pub(super) struct Hand<'w, 's> {
    shown: Res<'w, Shown>,
    armour: Res<'w, Armour>,
    mouse: Mouse<'w, 's>,
    rooms: Query<'w, 's, &'static DirectlyHovered, With<BareRoom>>,
    eyes: Query<'w, 's, (&'static Camera, &'static GlobalTransform), With<EyeCamera>>,
    tanks: Query<'w, 's, (&'static Kind, &'static Transform), With<OnStand>>,
}

impl Hand<'_, '_> {
    /// The plates that stand there, the line of sight through the mouse and [`Reading::ahead`], in the
    /// tank's own frame. `None` while the mouse is no pointer at the armour: the tank is shown, a panel lies
    /// under it, it is out of the window or it moves the eye.
    fn points(&self) -> Option<(&Plates, Ray3d, Vec3)> {
        if *self.shown == Shown::Tank || !self.rooms.iter().any(DirectlyHovered::get) {
            return None;
        }
        let mouse = self.mouse.free()?;
        let ((camera, eye), (kind, stands)) = (self.eyes.iter().next()?, self.tanks.iter().next()?);
        // An eye that has not yet drawn has no picture to point into.
        let line = camera.viewport_to_world(eye, mouse).ok()?;
        let own = stands.compute_affine().inverse();
        let direction = Dir3::new(own.transform_vector3(*line.direction))
            .expect("a tank stands unscaled, so a direction keeps its length");
        let line = Ray3d::new(own.transform_point3(line.origin), direction);
        let ahead = own.transform_vector3(Vec3::Y.cross(*eye.right()));
        Some((self.armour.of(kind), line, ahead))
    }
}

/// Read the steel at the mouse. Over a gap between two plates the last reading stays a moment.
pub(super) fn read(
    hand: Hand,
    time: Res<Time<Real>>,
    mut pointed: ResMut<Pointed>,
    mut gone: Local<Duration>,
) {
    let reading = hand
        .points()
        .map(|(plates, line, ahead)| Reading::of(plates, line, ahead));
    let now = match reading {
        Some(Some(reading)) => Some(reading),
        Some(None) => {
            *gone += time.delta();
            if gone.as_secs_f32() < look::get().label.stays_secs.0.0 {
                return;
            }
            None
        }
        None => None,
    };
    *gone = Duration::ZERO;
    pointed.set_if_neq(Pointed(now));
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
        let plate = &armour.of(kind).0[reading.plate];
        kind.words().piece(&plate.node).1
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
    pointed: Res<Pointed>,
    armour: Res<Armour>,
    tanks: Query<&Kind, With<OnStand>>,
    says: Query<(Entity, &Says)>,
    mut texts: TextUiWriter,
    mut cuts: Query<(&mut ImageNode, &ComputedUiRenderTargetInfo), With<CutPicture>>,
    mut images: ResMut<Assets<Image>>,
) {
    let (Some(reading), Some(kind)) = (&pointed.0, tanks.iter().next()) else {
        return; // The label is away.
    };
    let plates = armour.of(kind);
    let plate = &plates.0[reading.plate];
    let millimetres = |metres: f32| format!("{:.0}", metres * 1000.0);
    for (text, says) in &says {
        let said = match says {
            Says::Name => {
                *texts.text(text, 1) = format!(", {}", plate.steel);
                plate.name.clone()
            }
            Says::Plain => millimetres(reading.plain),
            Says::Seen => millimetres(reading.seen),
        };
        *texts.text(text, 0) = said;
    }
    for (mut picture, screen) in &mut cuts {
        let painted = cut::picture(plates, reading, &look::get().cut, screen.scale_factor());
        *picture = ImageNode::new(images.add(painted));
    }
}

/// Keep the label beside the mouse ([`Beside`]).
pub(super) fn follow(
    pointed: Res<Pointed>,
    mouse: Mouse,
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
    let mouse = mouse.free().filter(|_| pointed.0.is_some());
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
        };
        let at = beside.stands(&mut on_the_left) * scale;
        // On whole pixels, so that the cut stays sharp.
        let at = at.round() / scale;
        place.set_if_neq(UiTransform::from_translation(Val2::px(at.x, at.y)));
        visibility.set_if_neq(Visibility::Inherited);
    }
}

/// Where the label finds its place, UI pixels.
struct Beside {
    mouse: Vec2,
    /// The label's own.
    size: Vec2,
    /// The window's lower right corner, less the switch and what lies under it.
    free: Vec2,
}

impl Beside {
    /// The label's upper left corner: right of the mouse and under it; on the left where there is no room
    /// on the right, until there is some to spare, so that it does not jump back and forth; and over the
    /// mouse where there is none under it.
    fn stands(&self, on_the_left: &mut bool) -> Vec2 {
        let look = &look::get().label;
        let (off, edge) = (look.off_mouse_px.0.0, look.edge_px.0.0);
        let (after, before) = (self.mouse + off, self.mouse - off - self.size);
        let spare = self.free - edge - self.size - after;
        if spare.x < 0.0 {
            *on_the_left = true;
        } else if before.x < edge || spare.x > look.steady_px.0.0 {
            *on_the_left = false;
        }
        let x = if *on_the_left { before.x } else { after.x };
        let y = if spare.y < 0.0 {
            before.y.max(edge)
        } else {
            after.y
        };
        vec2(x, y)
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
        let size = vec2(268.0, 250.0);
        for free in [vec2(1180.0, 640.0), vec2(2560.0, 1200.0)] {
            for y in (0..free.y as u32).step_by(20) {
                let (mut on_the_left, mut turns) = (false, 0);
                for x in (0..free.x as u32).step_by(3) {
                    let mouse = vec2(x as f32, y as f32);
                    let was = on_the_left;
                    let at = Beside { mouse, size, free }.stands(&mut on_the_left);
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
