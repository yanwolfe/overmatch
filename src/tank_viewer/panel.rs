//! The panel with the player's tools: the tank's layers, each there or not, the section and what moves.

use bevy::ecs::system::SystemParam;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{ComputedUiRenderTargetInfo, UiGlobalTransform, UiScale};

use super::look::{self, colour};
use super::moving::{self, Motion};
use super::section::Side;
use super::{Opening, Viewed};
use crate::kind::Kind;
use crate::kind::words::Layer;
use crate::settings::scroll;
use crate::ui_font::{TEXT, UiFonts, font};

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Update, (stand, refresh));
}

/// A panel of the viewer's, away while no tank shows.
#[derive(Component)]
struct Panel;

/// What a click does.
#[derive(Component, Clone, Copy)]
enum Press {
    Turn(Layer),
    All,
    None,
    From(Side),
    Move(Mover),
}

/// What moves at a button.
#[derive(Clone, Copy)]
enum Mover {
    Hatches,
    Breech,
    Engine,
    Recoil,
}

impl Mover {
    const ALL: [(Self, &str); 4] = [
        (Self::Hatches, "Hatches"),
        (Self::Breech, "Breech"),
        (Self::Engine, "Engine"),
        (Self::Recoil, "Recoil"),
    ];
}

/// Its knob, in the frame of its switch.
#[derive(Component)]
struct Knob(Layer);

#[derive(Component)]
struct Switch(Layer);

/// What a knob on a rail sets, on the row it is grabbed by.
#[derive(Component, Clone, Copy, PartialEq)]
enum Slide {
    /// Of the section, from the tank whole to all of it taken.
    Depth,
    Traverse,
    Elevation,
}

/// The way of a knob.
#[derive(Component)]
struct Rail(Slide);

/// From the rail's start to the knob.
#[derive(Component)]
struct Passed(Slide);

/// The panel; in a room too low for it, it scrolls.
pub(crate) fn panel(beside: &mut ChildSpawnerCommands, fonts: &UiFonts) {
    let look = &look::get().panel;
    let padding = look.padding_px.0.0;
    let quiet = TextColor(colour(look::get().quiet.0, 1.0));
    let row = Node {
        height: Val::Px(look.row_px.0.0),
        flex_shrink: 0.0,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::SpaceBetween,
        ..default()
    };
    let word = |parent: &mut ChildSpawnerCommands, press: Press, says: &str| {
        (parent.spawn((press, Hovered::default(), Node::default())))
            .observe(turn)
            .with_child((Text::new(says), font(&fonts.body, look.text_px.0.0), quiet));
    };
    beside
        .spawn((
            Panel,
            Node {
                width: Val::Px(look.width_px.0.0),
                min_height: Val::ZERO,
                padding: UiRect::axes(Val::Px(padding.x), Val::Px(padding.y)),
                flex_direction: FlexDirection::Column,
                overflow: Overflow::scroll_y(),
                ..default()
            },
            BackgroundColor(colour(look::get().ground.0, look.ground_share.0.0)),
        ))
        .observe(scroll)
        .with_children(|panel| {
            panel.spawn(row.clone()).with_children(|head| {
                head.spawn((
                    Text::new("Layers"),
                    font(&fonts.hud, look.text_px.0.0),
                    TextColor(TEXT),
                ));
                let both = Node {
                    column_gap: Val::Px(look.head_gap_px.0.0),
                    ..default()
                };
                head.spawn(both).with_children(|both| {
                    word(both, Press::All, "All");
                    word(both, Press::None, "None");
                });
            });
            for &(layer, ref name) in &look.layers {
                (panel.spawn((Press::Turn(layer), Hovered::default(), row.clone())))
                    .observe(turn)
                    .with_children(|row| {
                        row.spawn((Text::new(name), font(&fonts.body, look.text_px.0.0), quiet));
                        spawn_switch(row, layer);
                    });
            }
            let head = |panel: &mut ChildSpawnerCommands, says: &str| {
                panel.spawn((
                    Node {
                        height: Val::Px(look.line_px.0.0),
                        flex_shrink: 0.0,
                        margin: UiRect::vertical(Val::Px(look.apart_px.0.0)),
                        ..default()
                    },
                    BackgroundColor(colour(look::get().line.0, 1.0)),
                ));
                panel.spawn(row.clone()).with_child((
                    Text::new(says),
                    font(&fonts.hud, look.text_px.0.0),
                    TextColor(TEXT),
                ));
            };
            head(panel, "Section view");
            panel.spawn(row.clone()).with_children(|sides| {
                for side in Side::ALL {
                    word(sides, Press::From(side), side.name());
                }
            });
            spawn_rail(panel, fonts, Slide::Depth, None);
            head(panel, "Moving parts");
            spawn_rail(panel, fonts, Slide::Traverse, Some("Traverse"));
            spawn_rail(panel, fonts, Slide::Elevation, Some("Elevation"));
            panel.spawn(row).with_children(|movers| {
                for (mover, name) in Mover::ALL {
                    word(movers, Press::Move(mover), name);
                }
            });
        });
}

fn spawn_rail(panel: &mut ChildSpawnerCommands, fonts: &UiFonts, slide: Slide, name: Option<&str>) {
    let look = &look::get().panel;
    let (knob, rail) = (look.rail_knob_px.0.0, look.rail_px.0.0);
    // How deep is read off the rail's filled part; an angle has its middle for a start.
    let passed = if slide == Slide::Depth {
        TEXT
    } else {
        Color::NONE
    };
    panel
        .spawn((
            slide,
            Node {
                height: Val::Px(look.row_px.0.0),
                flex_shrink: 0.0,
                padding: UiRect::horizontal(Val::Px(knob.x / 2.0)),
                align_items: AlignItems::Center,
                ..default()
            },
        ))
        .observe(grab)
        .observe(draw)
        .with_children(|row| {
            if let Some(name) = name {
                row.spawn((
                    Text::new(name),
                    font(&fonts.body, look.text_px.0.0),
                    TextColor(colour(look::get().quiet.0, 1.0)),
                    Node {
                        width: Val::Px(look.rail_name_px.0.0),
                        margin: UiRect::left(Val::Px(-knob.x / 2.0)),
                        flex_shrink: 0.0,
                        ..default()
                    },
                ));
            }
            row.spawn((
                Rail(slide),
                Node {
                    flex_grow: 1.0,
                    height: Val::Px(rail),
                    ..default()
                },
                BackgroundColor(colour(look::get().line.0, 1.0)),
            ))
            .with_children(|way| {
                way.spawn((Passed(slide), Node::default(), BackgroundColor(passed)))
                    .with_child((
                        Node {
                            position_type: PositionType::Absolute,
                            right: Val::Px(-knob.x / 2.0),
                            top: Val::Px((rail - knob.y) / 2.0),
                            width: Val::Px(knob.x),
                            height: Val::Px(knob.y),
                            border_radius: BorderRadius::all(Val::Px(look.rail_knob_radius_px.0.0)),
                            ..default()
                        },
                        BackgroundColor(TEXT),
                    ));
            });
        });
}

/// Where the rails lie on the screen, and what their knobs set.
#[derive(SystemParam)]
struct Rails<'w, 's> {
    rows: Query<'w, 's, &'static Slide>,
    lie: Query<
        'w,
        's,
        (
            &'static Rail,
            &'static ComputedNode,
            &'static UiGlobalTransform,
            &'static ComputedUiRenderTargetInfo,
        ),
    >,
    ui_scale: Res<'w, UiScale>,
    tanks: Query<'w, 's, &'static Kind, With<Viewed>>,
    opening: ResMut<'w, Opening>,
    motion: ResMut<'w, Motion>,
}

impl Rails<'_, '_> {
    /// Bring the knob of `row` under `mouse`, the screen's logical pixels.
    fn set(&mut self, row: Entity, mouse: Vec2) {
        let slide = *self
            .rows
            .get(row)
            .expect("a row with a rail has its `Slide`");
        let mut rails = self.lie.iter();
        let (_, rail, lies, screen) =
            (rails.find(|(rail, ..)| rail.0 == slide)).expect("a row has its rail");
        let mouse = mouse * screen.scale_factor() / self.ui_scale.0;
        let Some(at) = rail.normalize_point(*lies, mouse) else {
            return; // Not laid out yet.
        };
        let share = (at.x + 0.5).clamp(0.0, 1.0);
        let Some(kind) = self.tanks.iter().next() else {
            return; // It has just gone.
        };
        let between = |(from, to): (f32, f32)| from.lerp(to, share);
        match slide {
            Slide::Depth => self.opening.section.depth = share,
            Slide::Traverse => self.motion.traverse = between(moving::traverse(kind)),
            Slide::Elevation => self.motion.elevation = between(moving::elevation(kind)),
        }
    }
}

fn grab(press: On<PointerPress>, mut rails: Rails) {
    if press.button == PointerButton::Primary {
        rails.set(press.entity, press.pointer.position);
    }
}

fn draw(drag: On<PointerDrag>, mut rails: Rails) {
    if drag.button == PointerButton::Primary {
        rails.set(drag.entity, drag.pointer.position);
    }
}

fn spawn_switch(row: &mut ChildSpawnerCommands, layer: Layer) {
    let look = &look::get().panel;
    let (size, knob) = (look.switch_px.0.0, look.knob_px.0.0);
    row.spawn((
        Switch(layer),
        Node {
            width: Val::Px(size.x),
            height: Val::Px(size.y),
            border: UiRect::all(Val::Px(look.edge_px.0.0)),
            border_radius: BorderRadius::MAX,
            padding: UiRect::horizontal(Val::Px((size.y - knob) / 2.0 - look.edge_px.0.0)),
            align_items: AlignItems::Center,
            ..default()
        },
        BorderColor::all(Color::NONE),
        BackgroundColor(Color::NONE),
    ))
    .with_child((
        Knob(layer),
        Node {
            width: Val::Px(knob),
            height: Val::Px(knob),
            border_radius: BorderRadius::MAX,
            ..default()
        },
        BackgroundColor(Color::NONE),
    ));
}

fn turn(
    click: On<PointerClick>,
    presses: Query<&Press>,
    mut opening: ResMut<Opening>,
    mut motion: ResMut<Motion>,
) {
    if click.button != PointerButton::Primary {
        return;
    }
    match *presses
        .get(click.entity)
        .expect("only a `Press` is watched")
    {
        Press::Turn(layer) => {
            if !opening.off.remove(&layer) {
                opening.off.insert(layer);
            }
        }
        Press::All => opening.off.clear(),
        Press::None => {
            let rows = &look::get().panel.layers;
            opening.off = rows.iter().map(|(layer, _)| *layer).collect();
        }
        Press::From(side) => opening.section.from = side,
        Press::Move(Mover::Hatches) => motion.hatches = !motion.hatches,
        Press::Move(Mover::Breech) => motion.breech = !motion.breech,
        Press::Move(Mover::Engine) => motion.engine = !motion.engine,
        Press::Move(Mover::Recoil) => motion.fire(),
    }
}

/// The panels stand while the tank does.
fn stand(tanks: Query<&Visibility, With<Viewed>>, mut panels: Query<&mut Node, With<Panel>>) {
    let shows = tanks.iter().any(|tank| *tank != Visibility::Hidden);
    let display = if shows { Display::Flex } else { Display::None };
    for mut panel in &mut panels {
        if panel.display != display {
            panel.display = display;
        }
    }
}

fn refresh(
    (opening, motion): (Res<Opening>, Res<Motion>),
    tanks: Query<&Kind, With<Viewed>>,
    presses: Query<(&Press, &Hovered, &Children)>,
    mut words: Query<&mut TextColor>,
    mut switches: Query<(&Switch, &mut BorderColor, &mut BackgroundColor), Without<Knob>>,
    mut knobs: Query<(&Knob, &mut Node, &mut BackgroundColor)>,
    mut passed: Query<(&Passed, &mut Node), Without<Knob>>,
) {
    let ink = |on: bool| {
        if on {
            TEXT
        } else {
            colour(look::get().quiet.0, 1.0)
        }
    };
    let is_on = |layer: &Layer| !opening.off.contains(layer);
    for (press, hovered, children) in &presses {
        let is_so = match press {
            Press::Turn(layer) => is_on(layer),
            Press::From(side) => *side == opening.section.from,
            Press::Move(Mover::Hatches) => motion.hatches,
            Press::Move(Mover::Breech) => motion.breech,
            Press::Move(Mover::Engine) => motion.engine,
            Press::Move(Mover::Recoil) => motion.is_firing(),
            Press::All | Press::None => false,
        };
        let on = hovered.get() || is_so;
        for &child in children {
            if let Ok(mut word) = words.get_mut(child) {
                word.set_if_neq(TextColor(ink(on)));
            }
        }
    }
    for (Switch(layer), mut edge, mut fill) in &mut switches {
        let on = is_on(layer);
        edge.set_if_neq(BorderColor::all(ink(on)));
        fill.set_if_neq(BackgroundColor(if on { TEXT } else { Color::NONE }));
    }
    for (Knob(layer), mut node, mut fill) in &mut knobs {
        let on = is_on(layer);
        // The knob lies at the right end while its layer is there.
        let left = if on { Val::Auto } else { Val::ZERO };
        if node.margin.left != left {
            node.margin.left = left;
        }
        let tone = if on {
            colour(look::get().ground.0, 1.0)
        } else {
            ink(on)
        };
        fill.set_if_neq(BackgroundColor(tone));
    }
    let Some(kind) = tanks.iter().next() else {
        return; // It has just gone, and the panel with it.
    };
    for (Passed(slide), mut passed) in &mut passed {
        // A gun that does not move there has its knob at the start.
        let of = |at: f32, (from, to): (f32, f32)| {
            if from == to {
                0.0
            } else {
                (at - from) / (to - from)
            }
        };
        let share = match slide {
            Slide::Depth => opening.section.depth,
            Slide::Traverse => of(motion.traverse, moving::traverse(kind)),
            Slide::Elevation => of(motion.elevation, moving::elevation(kind)),
        };
        let width = Val::Percent(100.0 * share);
        if passed.width != width {
            passed.width = width;
        }
    }
}
