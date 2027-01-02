//! The hits taken, from the first to the last, under the tank that took them: when, by whom and with what, and what came
//! of each. The game's damage model, game state only.

use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::UiGlobalTransform;

use super::{HitsPage, ONE, Signs};
use crate::damage_cam::hits::{HitsTaken, TakenHit};
use crate::damage_cam::pen_cam::plan::Plan;
use crate::damage_cam::pen_cam::telling::Place;
use crate::kind::{Kind, Kinds};
use crate::overlay::look as overlay;
use crate::rounds::RoundRegistry;
use crate::settings::scroll;
use crate::tank_viewer::{colour, cross, ground, hit_look, line_ink, page_look, quiet_ink};
use crate::ui_font::{TEXT, UiFonts, font};

/// What scrolls.
#[derive(Component)]
pub(super) struct Rows;

/// A hit in the list, by its place there.
#[derive(Component)]
#[require(Hovered)]
pub(super) struct Row(usize);

pub(super) fn spawn(
    page: &mut ChildSpawnerCommands,
    fonts: &UiFonts,
    hits: &HitsTaken,
    kinds: &Kinds,
    (signs, images): (&mut Signs, &mut Assets<Image>),
) {
    let look = &page_look().list;
    let padding = look.padding_px.0.0;
    let in_list = UiRect::axes(Val::Px(padding.x), Val::Px(padding.y));
    page.spawn((
        Rows,
        Node {
            width: Val::Px(look.width_px.0.0),
            height: Val::Percent(100.0),
            flex_shrink: 0.0,
            flex_direction: FlexDirection::Column,
            overflow: Overflow::scroll_y(),
            ..default()
        },
        BackgroundColor(ground(page_look().ground_share.0.0)),
    ))
    .observe(scroll)
    .with_children(|list| {
        list.spawn(Node {
            padding: in_list,
            flex_shrink: 0.0,
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|head| {
            head.spawn((
                Text::new("Hits taken"),
                font(&fonts.hud, look.title_px.0.0),
                TextColor(TEXT),
            ));
            cross(head, fonts).observe(close);
        });
        let hits: Vec<_> = hits.iter().collect();
        let tank = |nth: usize| hits.get(nth).map(|(hit, _)| hit.report.vehicle.as_deref());
        for (nth, &(hit, is_knockout)) in hits.iter().enumerate() {
            let named = hit.report.vehicle.as_deref().map(|name| kinds.named(name));
            let kind = named.expect("a match's record names its tank");
            let kind = kind.expect("a record decodes against this build's own kinds");
            let is_first = nth == 0 || tank(nth - 1) != tank(nth);
            if is_first {
                list.spawn((
                    Text::new(&kind.sheet().display_name),
                    font(&fonts.hud, look.head_px.0.0),
                    TextColor(quiet_ink()),
                    Node {
                        padding: in_list,
                        flex_shrink: 0.0,
                        ..default()
                    },
                ));
            }
            let ends = [is_first, tank(nth + 1) != tank(nth)];
            row(
                list,
                fonts,
                (&mut *signs, &mut *images),
                (nth, hit, kind, is_knockout),
                ends,
            );
        }
    });
}

/// The `nth` hit, on a tank of `kind`, which it may have knocked out, and whether it is the first and the last of its tank.
fn row(
    list: &mut ChildSpawnerCommands,
    fonts: &UiFonts,
    (signs, images): (&mut Signs, &mut Assets<Image>),
    (nth, hit, kind, is_knockout): (usize, &TakenHit, &Kind, bool),
    [is_first, is_last]: [bool; 2],
) {
    let look = &page_look().list;
    let (padding, sign_box) = (look.padding_px.0.0.x, look.sign_box_px.0.0);
    let (gap, link) = (look.gap_px.0.0, look.link_px.0.0);
    let text = |text: &str, face: &Handle<Font>, px: f32, ink: Color| {
        (Text::new(text), font(face, px), TextColor(ink))
    };
    let half = |ends: bool| if ends { Val::Percent(50.0) } else { Val::ZERO };
    list.spawn((
        Row(nth),
        Node {
            min_height: Val::Px(look.row_px.0.0),
            padding: UiRect::horizontal(Val::Px(padding)),
            column_gap: Val::Px(gap),
            flex_shrink: 0.0,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(Color::NONE),
    ))
    .observe(pick)
    .with_children(|row| {
        row.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(padding + look.time_px.0.0 + gap + 0.5 * (sign_box.x - link)),
                top: half(is_first),
                bottom: half(is_last),
                width: Val::Px(link),
                ..default()
            },
            BackgroundColor(line_ink()),
        ));
        row.spawn((
            text(
                hit.left.as_deref().unwrap_or_default(),
                &fonts.body,
                look.text_px.0.0,
                quiet_ink(),
            ),
            Node {
                width: Val::Px(look.time_px.0.0),
                flex_shrink: 0.0,
                ..default()
            },
        ));
        row.spawn((
            Node {
                width: Val::Px(sign_box.x),
                height: Val::Px(sign_box.y),
                flex_shrink: 0.0,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(ground(1.0)),
        ))
        .with_children(|place| {
            let plan = Plan::new(&hit.report);
            let of = (plan.verdict, Place::of(kind, &hit.report, &plan));
            place.spawn(signs.of(images, of, look.sign_px.0.0));
        });
        row.spawn(Node {
            flex_direction: FlexDirection::Column,
            ..default()
        })
        .with_children(|says| {
            let round = RoundRegistry::shipped().name(&hit.report.round);
            let round = round.expect("a match's record names a round of this build");
            says.spawn(text(&hit.by, &fonts.hud, look.by_px.0.0, TEXT));
            says.spawn(text(round, &fonts.body, look.text_px.0.0, quiet_ink()));
            if is_knockout {
                let red = colour(hit_look().parts.out.crew.0, 1.0);
                says.spawn(text("Tank knocked out", &fonts.body, look.text_px.0.0, red));
            }
        });
    });
}

fn pick(
    click: On<PointerClick>,
    rows: Query<&Row>,
    hits: Res<HitsTaken>,
    mut pages: Query<&mut HitsPage>,
) {
    if click.button == PointerButton::Primary {
        let Row(nth) = rows
            .get(click.entity)
            .expect("each row is observed by itself");
        pages.single_mut().expect(ONE).pick(&hits, *nth);
    }
}

fn close(click: On<PointerClick>, page: Query<Entity, With<HitsPage>>, mut commands: Commands) {
    if click.button == PointerButton::Primary {
        commands.entity(page.single().expect(ONE)).despawn();
    }
}

pub(super) fn light(
    pages: Query<&HitsPage>,
    mut rows: Query<(&Row, &Hovered, &mut BackgroundColor)>,
) {
    let look = &overlay::get().lobby;
    let chosen = pages.single().expect(ONE).picked.hit;
    for (row, hovered, mut ground) in &mut rows {
        let fill = match (row.0 == chosen, hovered.get()) {
            (true, _) => overlay::color(look.button_srgba),
            (false, true) => overlay::color(look.button_disabled_srgba),
            (false, false) => Color::NONE,
        };
        ground.set_if_neq(BackgroundColor(fill));
    }
}

/// The list goes along with a hit that is picked and lies beyond its edge.
pub(super) fn follow(
    pages: Query<&HitsPage>,
    rows: Query<(&Row, &ComputedNode, &UiGlobalTransform)>,
    mut lists: Query<(&ComputedNode, &UiGlobalTransform, &mut ScrollPosition), With<Rows>>,
    mut followed: Local<Option<usize>>,
) {
    let chosen = pages.single().expect(ONE).picked.hit;
    if *followed == Some(chosen) {
        return;
    }
    let (list, stands, mut scrolled) = lists.single_mut().expect(ONE);
    let (_, row, at) = (rows.iter().find(|(row, ..)| row.0 == chosen)).expect("it is in the list");
    if row.is_empty() {
        return; // Not laid out yet.
    }
    // Both from their middles, as nodes stand.
    let off = at.translation.y - stands.translation.y;
    let room = (0.5 * (list.size().y - row.size().y)).max(0.0);
    let beyond = off - off.clamp(-room, room);
    scrolled.0.y += beyond * list.inverse_scale_factor();
    *followed = Some(chosen);
}
