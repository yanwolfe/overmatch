//! The block at the bottom of the screen: the card with every kind of shell the main gun has, how
//! many are left and which is in the gun, going in, or next; on its right edge the pile of ready
//! shells; over it one bar for each machine gun.

use bevy::prelude::*;
use bevy::ui::ComputedUiRenderTargetInfo;

use super::pictures::{self, Pictures};
use super::{Belt, Beside, Guns, MainGun, amber, ink, look, word};
use crate::flow::{Flow, FlowScoped};
use crate::hud::HudDock;
use crate::sight::SightMode;
use crate::tank::loading::{Breech, CrewWork, GunView, Shell};
use crate::ui_font::{UiFonts, set_text};

/// The block's root, rebuilt for each tank and each size of pixel.
#[derive(Component, Default)]
pub(super) struct Card {
    fitted: Option<Fitted>,
}

struct Fitted {
    tank: Entity,
    scale: f32,
    /// The card's own width, about which the block is centred.
    width: f32,
    pictures: Pictures,
}

/// A node that changes while the tank is played.
#[derive(Component, Clone, Copy, Debug)]
pub(super) enum Part {
    /// These six of a kind of shell, by its place in the gun's order.
    Icon(usize),
    Key(usize),
    Count(usize),
    Mark(usize),
    /// The icon in full, uncovered from its base as the shell goes in.
    Filled(usize),
    /// The line at that height.
    Level(usize),
    /// A place in the pile, counted from the lowest drawn.
    Ready(u16),
    /// How many are ready, when more are than the pile shows.
    AllReady,
    /// The seconds until the next one lies there.
    Refill,
    /// These three of a machine gun, by its place among them.
    Edge(usize),
    Rounds(usize),
    Change(usize),
}

pub(super) fn spawn(mut commands: Commands) {
    commands.spawn((
        FlowScoped(Flow::InMatch),
        Card::default(),
        HudDock::Fixed,
        Node {
            position_type: PositionType::Absolute,
            bottom: Val::Px(look::get().card.bottom_px.0),
            ..default()
        },
        Visibility::Hidden,
    ));
}

/// The top of the block on any tank, from the bottom of the screen (UI pixels): another readout in
/// its corner stands over it.
pub(crate) fn top_px() -> f32 {
    look::get().card.bottom_px.0 + height(true)
}

/// The root in its place: the card in the middle outside, the block's end at the right in the sight,
/// where the glass has the middle.
fn place(root: &Node, mode: SightMode, width: f32) -> Node {
    let (left, right, margin) = match mode {
        SightMode::ThirdPerson => (Val::Percent(50.0), Val::Auto, -width / 2.0),
        SightMode::Gunner => (Val::Auto, Val::Px(look::get().card.side_px.0), 0.0),
    };
    Node {
        left,
        right,
        margin: UiRect::left(Val::Px(margin)),
        ..root.clone()
    }
}

fn height(belts: bool) -> f32 {
    let look = look::get();
    let bars = look.bars.over_px.0 + look.bars.height_px.0 + look.bars.rim_px.0;
    look.card.height_px.0 + if belts { bars } else { 0.0 }
}

/// How the ready places of a gun are piled up.
struct Pile {
    places: u16,
    rows: u16,
    columns: u16,
}

impl Pile {
    fn of(places: u16) -> Self {
        let look = &look::get().pile;
        let rows = look.rows.0.get();
        Self {
            places,
            rows,
            columns: places.div_ceil(rows).min(look.columns.0.get()),
        }
    }

    fn width(&self) -> f32 {
        let look = &look::get().pile;
        f32::from(self.columns) * look.column_px.0 + look.beside_px.0
    }

    fn drawn(&self) -> u16 {
        self.places.min(self.rows * self.columns)
    }

    /// The places under and behind the ones drawn, in whole columns, with `ready` shells and one
    /// more place if one is `coming`.
    fn hidden(&self, ready: u16, coming: bool) -> u16 {
        let needed = (ready + u16::from(coming)).div_ceil(self.rows);
        needed.saturating_sub(self.columns) * self.rows
    }

    /// The middle of the place `at`, from the pile's top left corner. The column by the card is
    /// filled last and emptied first.
    fn place(&self, at: u16) -> Vec2 {
        let look = &look::get().pile;
        let (column, row) = (self.columns - 1 - at / self.rows, at % self.rows);
        Vec2::new(
            pictures::shell_size().x / 2.0 + f32::from(column) * look.column_px.0,
            look::get().card.height_px.0 - (f32::from(row) + 0.5) * look.row_px.0,
        )
    }
}

/// Lay the block out for the controlled tank, and draw its pictures for this size of pixel.
pub(super) fn fit(
    guns: Guns,
    fonts: Res<UiFonts>,
    mut images: ResMut<Assets<Image>>,
    mut card: Query<(Entity, &mut Card, &mut Node, &ComputedUiRenderTargetInfo)>,
    mut commands: Commands,
) {
    let Some(armed) = guns.armed() else { return };
    let (root, mut card, mut node, target) = card
        .single_mut()
        .expect("entering a match spawns exactly one shell card");
    let scale = target.scale_factor();
    if (card.fitted.as_ref()).is_some_and(|last| (last.tank, last.scale) == (armed.tank, scale)) {
        return;
    }
    let gun = armed.main_gun();
    let kinds = gun.as_ref().map_or(&[][..], |gun| &gun.weapon.rounds);
    let pictures = Pictures::made(
        kinds.iter().map(|round| round.key.as_str()),
        scale,
        &mut images,
    );
    let pile = gun.as_ref().map(|gun| Pile::of(gun.racks.groups[0].places));
    let belts = armed.belts().count();
    let (width, size) = extent(kinds.len(), pile.as_ref(), belts);
    (node.width, node.height) = (Val::Px(size.x), Val::Px(size.y));
    commands
        .entity(root)
        .despawn_children()
        .with_children(|block| fill(block, &fonts, width, &pictures, pile.as_ref(), belts));
    card.fitted = Some(Fitted {
        tank: armed.tank,
        scale,
        width,
        pictures,
    });
}

fn fill(
    block: &mut ChildSpawnerCommands,
    fonts: &UiFonts,
    width: f32,
    pictures: &Pictures,
    pile: Option<&Pile>,
    belts: usize,
) {
    if let Some(pile) = pile {
        spawn_card(block, fonts, width, pictures);
        spawn_pile(block, fonts, width, pile, pictures);
    }
    spawn_bars(block, width, belts);
}

/// The card's width, and the size of the whole block.
fn extent(kinds: usize, pile: Option<&Pile>, belts: usize) -> (f32, Vec2) {
    let look = look::get();
    let width = kinds as f32 * look.card.cell_px.0 + 2.0 * look.card.inset_px.0;
    let width = width.max(look.card.least_px.0);
    let aside = pile.map_or(0.0, |pile| look.pile.gap_px.0 + pile.width());
    (width, Vec2::new(width + aside, height(belts > 0)))
}

/// An absolute node of `size` with its middle at `middle`, from its parent's corner.
fn centred(middle: Vec2, size: Vec2) -> Node {
    let corner = middle - size / 2.0;
    Node {
        position_type: PositionType::Absolute,
        left: Val::Px(corner.x),
        top: Val::Px(corner.y),
        width: Val::Px(size.x),
        height: Val::Px(size.y),
        ..default()
    }
}

/// The height above the card's foot at which a shell's icon ends.
fn base_px() -> f32 {
    let look = &look::get().card;
    look.icon_at_px.0[1] + look.filled_px.0 / 2.0
}

fn spawn_card(block: &mut ChildSpawnerCommands, fonts: &UiFonts, width: f32, pictures: &Pictures) {
    let look = &look::get().card;
    let [r, g, b, a] = look.backing_srgba.0;
    let icon_px = Vec2::from(look.icon_px.0);
    let icon_at = Vec2::from(look.icon_at_px.0);
    let row = pictures.kinds.len() as f32 * look.cell_px.0;
    block
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::ZERO,
                bottom: Val::ZERO,
                width: Val::Px(width),
                height: Val::Px(look.height_px.0),
                border_radius: BorderRadius::all(Val::Px(look.inset_px.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(r, g, b, a)),
        ))
        .with_children(|card| {
            for (kind, icon) in pictures.kinds.iter().enumerate() {
                let cell = Vec2::new((width - row) / 2.0 + kind as f32 * look.cell_px.0, 0.0);
                let at = |place: [f32; 2]| cell + Vec2::from(place);
                card.spawn((
                    Part::Icon(kind),
                    ImageNode::new(icon.clone()),
                    centred(cell + icon_at, icon_px),
                ));
                // Its foot is the icon's, so that only its top moves.
                let foot = icon_at.y + icon_px.y / 2.0;
                card.spawn((
                    Part::Filled(kind),
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(cell.x + icon_at.x - icon_px.x / 2.0),
                        bottom: Val::Px(look.height_px.0 - foot),
                        width: Val::Px(icon_px.x),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                ))
                .with_child((
                    ImageNode::new(icon.clone()),
                    Node {
                        position_type: PositionType::Absolute,
                        bottom: Val::ZERO,
                        width: Val::Px(icon_px.x),
                        height: Val::Px(icon_px.y),
                        ..default()
                    },
                ));
                let level = Vec2::from(look.level_px.0);
                card.spawn((
                    Part::Level(kind),
                    centred(Vec2::new(cell.x + icon_at.x, base_px()), level),
                    BackgroundColor(ink(1.0)),
                ));
                card.spawn((
                    Part::Mark(kind),
                    ImageNode::new(pictures.mark[0].clone()),
                    centred(at(look.mark_at_px.0), pictures::mark_size()),
                ));
                card.spawn((
                    Part::Key(kind),
                    word(fonts, look.key_px.0, at(look.key_at_px.0), Beside::Middle),
                ));
                card.spawn((
                    Part::Count(kind),
                    word(
                        fonts,
                        look.count_px.0,
                        at(look.count_at_px.0),
                        Beside::Right,
                    ),
                ));
            }
        });
}

fn spawn_pile(
    block: &mut ChildSpawnerCommands,
    fonts: &UiFonts,
    width: f32,
    pile: &Pile,
    pictures: &Pictures,
) {
    let (look, height) = (&look::get().pile, look::get().card.height_px.0);
    block
        .spawn(Node {
            position_type: PositionType::Absolute,
            left: Val::Px(width + look.gap_px.0),
            bottom: Val::ZERO,
            width: Val::Px(pile.width()),
            height: Val::Px(height),
            ..default()
        })
        .with_children(|room| {
            for place in 0..pile.drawn() {
                room.spawn((
                    Part::Ready(place),
                    ImageNode::new(pictures.shell[0].clone()),
                    centred(pile.place(place), pictures::shell_size()),
                ));
            }
            let aside = pile.width() - look.beside_px.0;
            let foot = height - look.number_px.0 / 2.0;
            room.spawn((
                Part::AllReady,
                word(
                    fonts,
                    look.number_px.0,
                    Vec2::new(aside, foot),
                    Beside::Right,
                ),
            ));
            let head = look.seconds_px.0 / 2.0;
            room.spawn((
                Part::Refill,
                word(
                    fonts,
                    look.seconds_px.0,
                    Vec2::new(aside, head),
                    Beside::Right,
                ),
            ));
        });
}

fn spawn_bars(block: &mut ChildSpawnerCommands, width: f32, belts: usize) {
    let look = &look::get().bars;
    let step = look.length_px.0 + look.gap_px.0;
    let row = belts as f32 * step - look.gap_px.0;
    let whole = Node {
        position_type: PositionType::Absolute,
        height: Val::Percent(100.0),
        ..default()
    };
    for belt in 0..belts {
        block
            .spawn((
                Part::Edge(belt),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px((width - row) / 2.0 + belt as f32 * step - look.rim_px.0),
                    top: Val::ZERO,
                    width: Val::Px(look.length_px.0 + 2.0 * look.rim_px.0),
                    height: Val::Px(look.height_px.0 + 2.0 * look.rim_px.0),
                    border: UiRect::all(Val::Px(look.rim_px.0)),
                    ..default()
                },
                BackgroundColor(Color::BLACK.with_alpha(look.rim.0)),
            ))
            .with_children(|bar| {
                bar.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        ..whole.clone()
                    },
                    BackgroundColor(ink(look.spent.0)),
                ));
                bar.spawn((Part::Rounds(belt), whole.clone()));
                bar.spawn((Part::Change(belt), whole.clone()));
            });
    }
}

/// Where a kind of shell stands.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Stands {
    RanOut,
    InGun,
    /// On its way, 0 at its place and 1 in the gun.
    Moving(f32),
    Next,
    Idle,
}

impl Stands {
    fn of(gun: &MainGun, kind: usize) -> Self {
        let is = |other: u8| usize::from(other) == kind;
        match (gun.supply.breech(), gun.view.gun) {
            _ if gun.supply.left()[kind] == 0 => Self::RanOut,
            (Breech::Loaded { shell, .. }, _) if is(shell.kind) => Self::InGun,
            (
                Breech::Loading {
                    shell: Shell { kind, .. },
                    ..
                },
                GunView::Loading { progress, .. },
            ) if is(kind) => Self::Moving(progress),
            _ if is(gun.supply.next()) => Self::Next,
            _ => Self::Idle,
        }
    }
}

/// What a part shows this frame.
#[derive(Default)]
struct Shown<'a> {
    colour: Color,
    text: Option<String>,
    image: Option<&'a Handle<Image>>,
    /// Its height and the top it hangs from, from the card's top (UI pixels), where they change.
    height: Option<f32>,
    top: Option<f32>,
    /// From and to, as shares of its parent's width, where they change.
    along: Option<(f32, f32)>,
}

impl Shown<'_> {
    fn coloured(colour: Color) -> Self {
        Self {
            colour,
            ..default()
        }
    }
}

type PartNodes = (
    &'static Part,
    &'static mut Node,
    &'static mut Visibility,
    &'static mut BackgroundColor,
    &'static mut BorderColor,
    Option<&'static mut ImageNode>,
    Option<(&'static mut Text, &'static mut TextColor)>,
);

/// Write the block for this frame.
pub(super) fn draw(
    guns: Guns,
    mode: Res<SightMode>,
    mut card: Query<(&Card, &mut Node, &mut Visibility)>,
    mut parts: Query<PartNodes, Without<Card>>,
) {
    let (card, mut root, mut visibility) = card
        .single_mut()
        .expect("entering a match spawns exactly one shell card");
    let (Some(armed), Some(fitted)) = (guns.armed(), &card.fitted) else {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    };
    visibility.set_if_neq(Visibility::Inherited);
    let laid = place(&root, *mode, fitted.width);
    root.set_if_neq(laid);

    let (gun, belts) = (armed.main_gun(), armed.belts().collect::<Vec<_>>());
    for (part, mut node, mut visibility, mut back, mut edge, image, text) in &mut parts {
        let Some(shown) = shown(*part, gun.as_ref(), &belts, &fitted.pictures) else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        visibility.set_if_neq(Visibility::Inherited);
        if let Some(mut image) = image {
            if image.color != shown.colour {
                image.color = shown.colour;
            }
            if let Some(handle) = shown.image.filter(|handle| **handle != image.image) {
                image.image = handle.clone();
            }
        } else if let Some((text, mut colour)) = text {
            set_text(text, &shown.text.unwrap_or_default());
            colour.set_if_neq(TextColor(shown.colour));
        } else if matches!(part, Part::Edge(_)) {
            edge.set_if_neq(BorderColor::all(shown.colour));
        } else {
            back.set_if_neq(BackgroundColor(shown.colour));
        }
        let mut laid = node.clone();
        if let Some(height) = shown.height {
            laid.height = Val::Px(height);
        }
        if let Some(top) = shown.top {
            laid.top = Val::Px(top);
        }
        if let Some((from, to)) = shown.along {
            laid.left = Val::Percent(100.0 * from);
            laid.width = Val::Percent(100.0 * (to - from));
        }
        node.set_if_neq(laid);
    }
}

/// What the block's nodes were spawned for is what the tank has.
const FITTED: &str = "the shell card is rebuilt for every tank before it is drawn";

/// `None` for a part that does not show now.
fn shown<'a>(
    part: Part,
    gun: Option<&MainGun>,
    belts: &[Belt],
    pictures: &'a Pictures,
) -> Option<Shown<'a>> {
    match part {
        Part::Icon(kind)
        | Part::Key(kind)
        | Part::Count(kind)
        | Part::Mark(kind)
        | Part::Filled(kind)
        | Part::Level(kind) => shown_kind(part, kind, gun.expect(FITTED), pictures),
        Part::Ready(_) | Part::AllReady | Part::Refill => {
            shown_pile(part, gun.expect(FITTED), pictures)
        }
        Part::Edge(belt) | Part::Rounds(belt) | Part::Change(belt) => {
            shown_belt(part, belts.get(belt).expect(FITTED))
        }
    }
}

fn shown_kind<'a>(
    part: Part,
    kind: usize,
    gun: &MainGun,
    pictures: &'a Pictures,
) -> Option<Shown<'a>> {
    let look = &look::get().card;
    let stands = Stands::of(gun, kind);
    let filled = |progress: f32| look.filled_px.0 * progress;
    let moving = match stands {
        Stands::Moving(progress) => Some(progress),
        _ => None,
    };
    let shown = match part {
        Part::Icon(_) => Shown::coloured(Color::WHITE.with_alpha(match stands {
            Stands::InGun => 1.0,
            Stands::Idle => look.idle_icon.0,
            Stands::Next | Stands::Moving(_) => look.waiting_icon.0,
            Stands::RanOut => look.gone_icon.0,
        })),
        Part::Key(_) => Shown {
            text: Some((kind + 1).to_string()),
            ..Shown::coloured(ink(match stands {
                Stands::RanOut => look.gone_count.0,
                _ => look.key.0,
            }))
        },
        Part::Count(_) => Shown {
            text: Some(gun.supply.left()[kind].to_string()),
            ..Shown::coloured(ink(match stands {
                Stands::RanOut => look.gone_count.0,
                Stands::Idle => look.idle_count.0,
                Stands::InGun | Stands::Moving(_) | Stands::Next => 1.0,
            }))
        },
        Part::Mark(_) => Shown {
            image: Some(match stands {
                Stands::InGun => &pictures.mark[0],
                Stands::Next => &pictures.mark[1],
                _ => return None,
            }),
            ..Shown::coloured(Color::WHITE)
        },
        Part::Filled(_) => {
            // What the picture shows under the shell's foot.
            let under = (look.icon_px.0[1] - look.filled_px.0) / 2.0;
            Shown {
                height: Some(filled(moving?) + under),
                ..Shown::coloured(Color::NONE)
            }
        }
        _ => Shown {
            top: Some(base_px() - filled(moving?) - look.level_px.0[1] / 2.0),
            ..Shown::coloured(ink(1.0))
        },
    };
    Some(shown)
}

fn shown_pile<'a>(part: Part, gun: &MainGun, pictures: &'a Pictures) -> Option<Shown<'a>> {
    let look = &look::get().pile;
    let pile = Pile::of(gun.racks.groups[0].places);
    let ready = gun.supply.ready();
    let hidden = pile.hidden(ready, gun.supply.refilling());
    match part {
        Part::Ready(at) => {
            let place = hidden + at;
            let fade = if hidden > 0 {
                (f32::from(at + 1) / f32::from(look.fading.0.get())).min(1.0)
            } else {
                1.0
            };
            (place < pile.places).then(|| Shown {
                image: Some(&pictures.shell[usize::from(place >= ready)]),
                ..Shown::coloured(Color::WHITE.with_alpha(fade))
            })
        }
        Part::AllReady => (hidden > 0).then(|| Shown {
            text: Some(ready.to_string()),
            ..Shown::coloured(ink(1.0))
        }),
        _ => gun.view.refill.map(|secs| Shown {
            text: Some(format!("{secs:.1}")),
            ..Shown::coloured(amber(1.0))
        }),
    }
}

fn shown_belt(part: Part, belt: &Belt) -> Option<Shown<'static>> {
    let look = &look::get().bars;
    let left = belt.gate.rounds as f32 / belt.size as f32;
    match part {
        // Nobody can put the next one in.
        Part::Edge(_) => Some(Shown::coloured(match belt.gate.change {
            Some(CrewWork::Waiting { .. }) => amber(1.0),
            Some(CrewWork::Running { .. }) | None => Color::NONE,
        })),
        Part::Rounds(_) => Some(Shown {
            along: Some((0.0, left)),
            ..Shown::coloured(ink(if !belt.can_fire {
                look.silent.0
            } else if belt.firing {
                look.firing.0
            } else {
                look.idle.0
            }))
        }),
        _ => belt.change.map(|share| Shown {
            along: Some((left, left + (1.0 - left) * share)),
            ..Shown::coloured(amber(1.0))
        }),
    }
}

/// Spawn the block filled for the widest of the shipped tanks, for a test that lays the HUD out
/// without a tank.
#[cfg(test)]
pub(super) fn spawn_fixture(
    mut commands: Commands,
    fonts: Res<UiFonts>,
    mut images: ResMut<Assets<Image>>,
) {
    use crate::spec::FireCycle;
    let weapons = |kind: &crate::kind::Kind| kind.sheet().weapons.values().cloned().collect();
    let tanks: Vec<Vec<_>> = crate::kind::shipped_kinds().map(weapons).collect();
    let guns = tanks.iter().flatten().filter_map(|weapon| {
        let FireCycle::Single(racks) = &weapon.fire_cycle else {
            return None;
        };
        Some((&weapon.stowage, racks.groups[0].places))
    });
    let shells = (guns.clone().map(|(shells, _)| shells))
        .max_by_key(|shells| shells.len())
        .expect("a shipped tank has a gun loaded by shells");
    let ready = guns.map(|(_, ready)| ready).max();
    let pile = ready.map(Pile::of);
    let is_belt = |weapon: &&crate::spec::WeaponSpec| {
        matches!(weapon.fire_cycle, FireCycle::Automatic { .. })
    };
    let belts = (tanks.iter())
        .map(|weapons| weapons.iter().filter(is_belt).count())
        .max()
        .expect("there are shipped tanks");
    let keys = shells.iter().map(|entry| entry.round.as_str());
    let pictures = Pictures::made(keys, 1.0, &mut images);
    let (width, size) = extent(shells.len(), pile.as_ref(), belts);
    let root = Node {
        position_type: PositionType::Absolute,
        bottom: Val::Px(look::get().card.bottom_px.0),
        width: Val::Px(size.x),
        height: Val::Px(size.y),
        ..default()
    };
    commands
        .spawn((
            Card::default(),
            HudDock::Fixed,
            place(&root, SightMode::ThirdPerson, width),
            FixtureWidth(width),
        ))
        .with_children(|block| fill(block, &fonts, width, &pictures, pile.as_ref(), belts));
}

#[cfg(test)]
#[derive(Component)]
pub(super) struct FixtureWidth(f32);

/// Move the fixture's block to where it stands in `mode`.
#[cfg(test)]
pub(super) fn move_fixture(world: &mut World, mode: SightMode) {
    let (mut root, width) = world
        .query::<(&mut Node, &FixtureWidth)>()
        .single_mut(world)
        .expect("the fixture spawned one card");
    let laid = place(&root, mode, width.0);
    *root = laid;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pile is how the player counts what is ready: every ready shell is either drawn or, when
    /// some are not, in the number beside it, and a tank whose places all fit never shows one.
    #[test]
    fn the_pile_draws_or_counts_every_ready_shell() {
        let look = &look::get().pile;
        let most = look.rows.0.get() * look.columns.0.get();
        for places in 1..=2 * most + 3 {
            let pile = Pile::of(places);
            for (ready, coming) in (0..=places).flat_map(|n| [(n, false), (n, n < places)]) {
                let hidden = pile.hidden(ready, coming);
                let drawn = (0..pile.drawn()).map(|at| hidden + at);
                let shells = drawn.clone().filter(|place| *place < ready).count();
                assert_eq!(hidden + shells as u16, ready, "{places}, {ready}");
                assert!(places > most || hidden == 0, "{places}, {ready}");
                let next = drawn.clone().any(|place| place == ready);
                assert!(!coming || next, "{places}, {ready}: its place is in sight");
            }
        }
    }

    /// No two places of a pile, and nothing beyond its room, share a spot on the screen.
    #[test]
    fn the_piles_places_stand_apart_in_their_room() {
        let look = look::get();
        for places in 1..60 {
            let pile = Pile::of(places);
            let half = Vec2::new(look.pile.column_px.0, look.pile.row_px.0) / 2.0;
            let room = Rect::new(0.0, 0.0, pile.width(), look.card.height_px.0 + 1e-3);
            let spots: Vec<_> = (0..pile.drawn()).map(|at| pile.place(at)).collect();
            for (at, spot) in spots.iter().enumerate() {
                assert!(room.contains(*spot + half * Vec2::Y), "{places}: {spot}");
                assert!(room.contains(*spot - half * Vec2::Y), "{places}: {spot}");
                for other in &spots[..at] {
                    let apart = (*spot - *other).abs() + 1e-3;
                    assert!(apart.x >= 2.0 * half.x || apart.y >= 2.0 * half.y);
                }
            }
        }
    }
}
