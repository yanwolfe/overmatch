//! The block at the bottom of the screen: the card with every kind of shell the main gun has, how
//! many are left and which is in the gun, going in, or next; on its right edge the pile of ready
//! shells; over it one bar for each machine gun.

use bevy::ecs::query::QueryData;
use bevy::prelude::*;
use bevy::ui::ComputedUiRenderTargetInfo;

use super::pictures::{self, Pictures};
use super::{Belt, Beside, Guns, MainGun, amber, ink, look, shells, word};
use crate::battle_mode::Lineup;
use crate::flow::{Flow, FlowScoped};
use crate::hud::HudDock;
use crate::sight::SightMode;
use crate::tank::loading::{Breech, GunView, Shell};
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
}

/// A node that changes while the tank is played.
#[derive(Component, Clone, Copy, Debug)]
pub(super) enum Part {
    /// Of a kind of shell, by its place in the gun's order.
    Kind(usize, KindPart),
    Pile(PilePart),
    /// Of a machine gun, by its place among them.
    Belt(usize, BeltPart),
    /// The spare units the machine guns share.
    Spare,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum KindPart {
    Icon,
    Key,
    Count,
    Mark,
    /// The icon in full, uncovered from its base as the shell goes in.
    Filled,
    /// The line at that height.
    Level,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum PilePart {
    /// Counted from the lowest drawn.
    Place(u16),
    /// How many are ready, when more are than the pile shows.
    Ready,
    /// The seconds until the next one lies there.
    Refill,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum BeltPart {
    Edge,
    Rounds,
    Change,
}

fn root() -> impl Bundle {
    (FlowScoped(Flow::InMatch), HudDock::Fixed)
}

fn root_node(size: Vec2) -> Node {
    Node {
        position_type: PositionType::Absolute,
        bottom: Val::Px(look::get().card.bottom_px.0.0),
        width: Val::Px(size.x),
        height: Val::Px(size.y),
        ..default()
    }
}

pub(super) fn spawn(mut commands: Commands) {
    commands.spawn((
        root(),
        root_node(Vec2::ZERO),
        Card::default(),
        Visibility::Hidden,
    ));
}

/// The top of the block on any tank, from the bottom of the screen (UI pixels): another readout in
/// its corner stands over it.
pub(crate) fn top_px() -> f32 {
    look::get().card.bottom_px.0.0 + height(true)
}

/// The root in its place: the card in the middle outside, the block's end at the right in the sight,
/// where the glass has the middle.
fn place(root: &Node, mode: SightMode, width: f32) -> Node {
    let (left, right, margin) = match mode {
        SightMode::ThirdPerson => (Val::Percent(50.0), Val::Auto, -width / 2.0),
        SightMode::Gunner => (Val::Auto, Val::Px(look::get().card.side_px.0.0), 0.0),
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
    let bars = look.bars.over_px.0.0 + look.bars.height_px.0.0 + look.bars.rim_px.0.0;
    look.card.height_px.0.0 + if belts { bars } else { 0.0 }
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
        f32::from(self.columns) * look.column_px.0.0 + look.beside_px.0.0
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
        let (column, row) = (self.columns - 1 - at / self.rows, at % self.rows);
        let height = look::get().card.height_px.0.0;
        Vec2::new(
            pictures::shell_half_length() + f32::from(column) * look::get().pile.column_px.0.0,
            height * (1.0 - (f32::from(row) + 0.5) / f32::from(self.rows)),
        )
    }
}

/// Paint the pictures of every tank's card, once for each size of pixel the window comes to have.
pub(super) fn paint(
    lineup: Res<Lineup>,
    card: Query<&ComputedUiRenderTargetInfo, With<Card>>,
    pictures: Option<Res<Pictures>>,
    mut images: ResMut<Assets<Image>>,
    mut commands: Commands,
) {
    let target = card.single().expect(ONE_CARD);
    let scale = target.scale_factor();
    // The window's size and scale are known only once a frame has been laid out.
    if target.physical_size() == UVec2::ZERO
        || pictures.is_some_and(|pictures| pictures.scale == scale)
    {
        return;
    }
    let rounds = shells(&lineup).map(|(_, round)| round);
    commands.insert_resource(Pictures::painted(rounds, scale, &mut images));
}

const ONE_CARD: &str = "entering a match spawns exactly one shell card";

/// Lay the block out for the controlled tank.
pub(super) fn fit(
    guns: Guns,
    fonts: Res<UiFonts>,
    pictures: Option<Res<Pictures>>,
    mut card: Query<(Entity, &mut Card, &mut Node)>,
    mut commands: Commands,
) {
    let (Some((tank, _)), Some(pictures)) = (guns.tank(), pictures) else {
        return;
    };
    let (root, mut card, mut node) = card.single_mut().expect(ONE_CARD);
    let of = (tank, pictures.scale);
    if (card.fitted.as_ref()).is_some_and(|last| (last.tank, last.scale) == of) {
        return;
    }
    let armed = guns.armed().expect("there is a tank");
    let gun = armed.main_gun();
    let block = Block {
        kinds: gun.as_ref().map_or(Vec::new(), |gun| {
            let rounds = gun.weapon.rounds.iter();
            rounds.map(|round| round.key.as_str()).collect()
        }),
        pile: (gun.as_ref()).map(|gun| Pile::of(gun.racks.groups()[0].places)),
        belts: armed.belts().count(),
    };
    let size = block.size();
    (node.width, node.height) = (Val::Px(size.x), Val::Px(size.y));
    commands
        .entity(root)
        .despawn_children()
        .with_children(|children| block.fill(children, &fonts, &pictures));
    card.fitted = Some(Fitted {
        tank,
        scale: pictures.scale,
        width: block.width(),
    });
}

/// What the block is laid out for.
struct Block<'a> {
    /// The rounds of the gun loaded shell by shell, by their keys.
    kinds: Vec<&'a str>,
    /// Its ready shells; `None` on a tank armed with belts alone, which has no card.
    pile: Option<Pile>,
    belts: usize,
}

impl Block<'_> {
    /// The card's own width.
    fn width(&self) -> f32 {
        let look = &look::get().card;
        let kinds = self.kinds.len().max(look.least_kinds.0.get());
        kinds as f32 * look.cell_px.0.0 + 2.0 * look.inset_px.0.0
    }

    fn size(&self) -> Vec2 {
        let aside = |pile: &Pile| look::get().pile.gap_px.0.0 + pile.width();
        let width = self.width() + self.pile.as_ref().map_or(0.0, aside);
        Vec2::new(width, height(self.belts > 0))
    }

    fn fill(&self, block: &mut ChildSpawnerCommands, fonts: &UiFonts, pictures: &Pictures) {
        if let Some(pile) = &self.pile {
            spawn_card(block, fonts, self.width(), &self.kinds, pictures);
            spawn_pile(block, fonts, self.width(), pile, pictures);
        }
        spawn_bars(block, fonts, self.width(), self.belts);
    }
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
    look.icon_at_px.0.0.y + look.filled_px.0.0 / 2.0
}

fn spawn_card(
    block: &mut ChildSpawnerCommands,
    fonts: &UiFonts,
    width: f32,
    kinds: &[&str],
    pictures: &Pictures,
) {
    let look = &look::get().card;
    let (icon_px, icon_at) = (look.icon_px.0.0, look.icon_at_px.0.0);
    let row = kinds.len() as f32 * look.cell_px.0.0;
    block
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::ZERO,
                bottom: Val::ZERO,
                width: Val::Px(width),
                height: Val::Px(look.height_px.0.0),
                border_radius: BorderRadius::all(Val::Px(look.inset_px.0.0)),
                ..default()
            },
            BackgroundColor(look.backing.0.toned(look.backing_tone.0.0)),
        ))
        .with_children(|card| {
            for (kind, &round) in kinds.iter().enumerate() {
                let icon = (pictures.kinds.get(round))
                    .expect("a picture is painted for every round of the lineup");
                let cell = Vec2::new((width - row) / 2.0 + kind as f32 * look.cell_px.0.0, 0.0);
                card.spawn((
                    Part::Kind(kind, KindPart::Icon),
                    ImageNode::new(icon.clone()),
                    centred(cell + icon_at, icon_px),
                ));
                // Its foot is the icon's, so that only its top moves.
                let foot = icon_at.y + icon_px.y / 2.0;
                card.spawn((
                    Part::Kind(kind, KindPart::Filled),
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(cell.x + icon_at.x - icon_px.x / 2.0),
                        bottom: Val::Px(look.height_px.0.0 - foot),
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
                card.spawn((
                    Part::Kind(kind, KindPart::Level),
                    centred(Vec2::new(cell.x + icon_at.x, base_px()), look.level_px.0.0),
                    BackgroundColor(ink(1.0)),
                ));
                card.spawn((
                    Part::Kind(kind, KindPart::Mark),
                    ImageNode::new(pictures.mark[0].clone()),
                    centred(cell + look.mark_at_px.0.0, pictures::mark_size()),
                ));
                card.spawn((
                    Part::Kind(kind, KindPart::Key),
                    word(
                        fonts,
                        look.key_px.0.0,
                        cell + look.key_at_px.0.0,
                        Beside::Middle,
                    ),
                ));
                card.spawn((
                    Part::Kind(kind, KindPart::Count),
                    word(
                        fonts,
                        look.count_px.0.0,
                        cell + look.count_at_px.0.0,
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
    let (look, height) = (&look::get().pile, look::get().card.height_px.0.0);
    block
        .spawn(Node {
            position_type: PositionType::Absolute,
            left: Val::Px(width + look.gap_px.0.0),
            bottom: Val::ZERO,
            width: Val::Px(pile.width()),
            height: Val::Px(height),
            ..default()
        })
        .with_children(|room| {
            let size = pictures.shell_size();
            for place in 0..pile.drawn() {
                room.spawn((
                    Part::Pile(PilePart::Place(place)),
                    ImageNode::new(pictures.shell[0].clone()),
                    centred(pile.place(place), size),
                ));
            }
            let aside = pile.width() - look.beside_px.0.0;
            let foot = height - look.number_px.0.0 / 2.0;
            room.spawn((
                Part::Pile(PilePart::Ready),
                word(
                    fonts,
                    look.number_px.0.0,
                    Vec2::new(aside, foot),
                    Beside::Right,
                ),
            ));
            let head = look.seconds_px.0.0 / 2.0;
            room.spawn((
                Part::Pile(PilePart::Refill),
                word(
                    fonts,
                    look.seconds_px.0.0,
                    Vec2::new(aside, head),
                    Beside::Right,
                ),
            ));
        });
}

fn spawn_bars(block: &mut ChildSpawnerCommands, fonts: &UiFonts, width: f32, belts: usize) {
    if belts == 0 {
        return;
    }
    let look = &look::get().bars;
    let step = look.length_px.0.0 + look.gap_px.0.0;
    let row = belts as f32 * step - look.gap_px.0.0;
    let whole = Node {
        position_type: PositionType::Absolute,
        height: Val::Percent(100.0),
        ..default()
    };
    for belt in 0..belts {
        block
            .spawn((
                Part::Belt(belt, BeltPart::Edge),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px((width - row) / 2.0 + belt as f32 * step - look.rim_px.0.0),
                    top: Val::ZERO,
                    width: Val::Px(look.length_px.0.0 + 2.0 * look.rim_px.0.0),
                    height: Val::Px(look.height_px.0.0 + 2.0 * look.rim_px.0.0),
                    border: UiRect::all(Val::Px(look.rim_px.0.0)),
                    ..default()
                },
                BackgroundColor(Color::BLACK.with_alpha(look.rim.0.0)),
            ))
            .with_children(|bar| {
                bar.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        ..whole.clone()
                    },
                    BackgroundColor(ink(look.spent.0.0)),
                ));
                bar.spawn((Part::Belt(belt, BeltPart::Rounds), whole.clone()));
                bar.spawn((Part::Belt(belt, BeltPart::Change), whole.clone()));
            });
    }
    let beside = Vec2::new(
        (width + row) / 2.0 + look.spare_gap_px.0.0,
        look.rim_px.0.0 + look.height_px.0.0 / 2.0,
    );
    let words = word(fonts, look.spare_px.0.0, beside, Beside::Right);
    block.spawn((Part::Spare, words));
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
enum Shown<'a> {
    /// The picture it was spawned with, tinted.
    Tinted(Color),
    Picture(&'a Handle<Image>, Color),
    Words(String, Color),
    Edge(Color),
    /// From and to, as shares of its parent's width.
    Bar {
        from: f32,
        to: f32,
        colour: Color,
    },
    /// This high from its foot (UI pixels).
    Uncovered(f32),
    /// Its top this far under its parent's (UI pixels).
    Hung(f32),
}

#[derive(QueryData)]
#[query_data(mutable)]
pub(super) struct PartNode {
    part: &'static Part,
    node: &'static mut Node,
    visibility: &'static mut Visibility,
    back: &'static mut BackgroundColor,
    edge: &'static mut BorderColor,
    image: Option<&'static mut ImageNode>,
    text: Option<(&'static mut Text, &'static mut TextColor)>,
}

impl PartNodeItem<'_, '_> {
    fn show(&mut self, shown: Shown) {
        const SPAWNED_SO: &str = "a part is spawned with what it shows";
        let mut laid = self.node.clone();
        match shown {
            Shown::Tinted(colour) => {
                let image = self.image.as_mut().expect(SPAWNED_SO);
                if image.color != colour {
                    image.color = colour;
                }
            }
            Shown::Picture(picture, colour) => {
                let image = self.image.as_mut().expect(SPAWNED_SO);
                if (&image.image, image.color) != (picture, colour) {
                    (image.image, image.color) = (picture.clone(), colour);
                }
            }
            Shown::Words(words, colour) => {
                let (text, tint) = self.text.as_mut().expect(SPAWNED_SO);
                set_text(text.reborrow(), &words);
                tint.set_if_neq(TextColor(colour));
            }
            Shown::Edge(colour) => {
                self.edge.set_if_neq(BorderColor::all(colour));
            }
            Shown::Bar { from, to, colour } => {
                laid.left = Val::Percent(100.0 * from);
                laid.width = Val::Percent(100.0 * (to - from));
                self.back.set_if_neq(BackgroundColor(colour));
            }
            Shown::Uncovered(height) => laid.height = Val::Px(height),
            Shown::Hung(top) => laid.top = Val::Px(top),
        }
        self.node.set_if_neq(laid);
    }
}

/// Write the block for this frame.
pub(super) fn draw(
    guns: Guns,
    mode: Res<SightMode>,
    pictures: Option<Res<Pictures>>,
    mut card: Query<(&Card, &mut Node, &mut Visibility)>,
    mut parts: Query<PartNode, Without<Card>>,
) {
    let (card, mut root, mut visibility) = card.single_mut().expect(ONE_CARD);
    // Nothing to show without a tank, nor before the first pictures.
    let (Some(armed), Some(pictures), Some(fitted)) = (guns.armed(), pictures, &card.fitted) else {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    };
    visibility.set_if_neq(Visibility::Inherited);
    let laid = place(&root, *mode, fitted.width);
    root.set_if_neq(laid);

    let (gun, belts) = (armed.main_gun(), armed.belts().collect::<Vec<_>>());
    let spare = armed.spare_units();
    for mut part in &mut parts {
        let shown = shown(*part.part, gun.as_ref(), &belts, spare, &pictures);
        part.visibility.set_if_neq(if shown.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        if let Some(shown) = shown {
            part.show(shown);
        }
    }
}

/// `None` for a part that does not show now.
fn shown<'a>(
    part: Part,
    gun: Option<&MainGun>,
    belts: &[Belt],
    spare: Option<u32>,
    pictures: &'a Pictures,
) -> Option<Shown<'a>> {
    const FITTED: &str = "the shell card is rebuilt for every tank before it is drawn";
    match part {
        Part::Kind(kind, part) => shown_kind(part, kind, gun.expect(FITTED), pictures),
        Part::Pile(part) => shown_pile(part, gun.expect(FITTED), pictures),
        Part::Belt(belt, part) => shown_belt(part, belts.get(belt).expect(FITTED)),
        Part::Spare => {
            let look = &look::get().bars;
            let units = spare.expect(FITTED);
            let tone = if units > 0 {
                look.spare.0.0
            } else {
                look.no_spare.0.0
            };
            Some(Shown::Words(format!("+{units}"), ink(tone)))
        }
    }
}

fn shown_kind<'a>(
    part: KindPart,
    kind: usize,
    gun: &MainGun,
    pictures: &'a Pictures,
) -> Option<Shown<'a>> {
    let look = &look::get().card;
    let stands = Stands::of(gun, kind);
    let filled = match stands {
        Stands::Moving(progress) => Some(look.filled_px.0.0 * progress),
        _ => None,
    };
    Some(match part {
        KindPart::Icon => Shown::Tinted(Color::WHITE.with_alpha(match stands {
            Stands::InGun => 1.0,
            Stands::Idle => look.idle_icon.0.0,
            Stands::Next | Stands::Moving(_) => look.waiting_icon.0.0,
            Stands::RanOut => look.gone_icon.0.0,
        })),
        KindPart::Key => {
            let tone = match stands {
                Stands::RanOut => look.gone_count.0.0,
                _ => look.key.0.0,
            };
            Shown::Words((kind + 1).to_string(), ink(tone))
        }
        KindPart::Count => {
            let tone = match stands {
                Stands::RanOut => look.gone_count.0.0,
                Stands::Idle => look.idle_count.0.0,
                Stands::InGun | Stands::Moving(_) | Stands::Next => 1.0,
            };
            Shown::Words(gun.supply.left()[kind].to_string(), ink(tone))
        }
        KindPart::Mark => {
            let mark = match stands {
                Stands::InGun => &pictures.mark[0],
                Stands::Next => &pictures.mark[1],
                Stands::Moving(_) | Stands::Idle | Stands::RanOut => return None,
            };
            Shown::Picture(mark, Color::WHITE)
        }
        KindPart::Filled => {
            // What the picture shows under the shell's foot.
            let under = (look.icon_px.0.0.y - look.filled_px.0.0) / 2.0;
            Shown::Uncovered(filled? + under)
        }
        KindPart::Level => Shown::Hung(base_px() - filled? - look.level_px.0.0.y / 2.0),
    })
}

fn shown_pile<'a>(part: PilePart, gun: &MainGun, pictures: &'a Pictures) -> Option<Shown<'a>> {
    let pile = Pile::of(gun.racks.groups()[0].places);
    let ready = gun.supply.ready();
    let hidden = pile.hidden(ready, gun.supply.refilling());
    match part {
        PilePart::Place(at) => {
            let place = hidden + at;
            let fading = look::get().pile.fading.0;
            let fade = fading.get(usize::from(at)).filter(|_| hidden > 0);
            let tint = Color::WHITE.with_alpha(fade.map_or(1.0, |fade| fade.0));
            let picture = &pictures.shell[usize::from(place >= ready)];
            (place < pile.places).then_some(Shown::Picture(picture, tint))
        }
        PilePart::Ready => (hidden > 0).then(|| Shown::Words(ready.to_string(), ink(1.0))),
        PilePart::Refill => (gun.view.refill.and_then(|refilling| refilling.secs))
            .map(|secs| Shown::Words(format!("{secs:.1}"), amber(1.0))),
    }
}

fn shown_belt(part: BeltPart, belt: &Belt) -> Option<Shown<'static>> {
    let look = &look::get().bars;
    let left = belt.gate.rounds as f32 / belt.unit as f32;
    match part {
        // The rim is a border: a node's background leaves its border out.
        BeltPart::Edge => Some(Shown::Edge(if belt.waits {
            amber(1.0)
        } else {
            Color::BLACK.with_alpha(look.rim.0.0)
        })),
        BeltPart::Rounds => Some(Shown::Bar {
            from: 0.0,
            to: left,
            colour: ink(if !belt.can_fire {
                look.silent.0.0
            } else if belt.firing {
                look.firing.0.0
            } else {
                look.idle.0.0
            }),
        }),
        // A half-used belt is whole again all at once: until then the gun can fire it.
        BeltPart::Change => (belt.change.filter(|_| belt.gate.rounds == 0)).map(|to| Shown::Bar {
            from: 0.0,
            to,
            colour: amber(1.0),
        }),
    }
}

/// Spawn the block filled for the widest of the shipped tanks.
#[cfg(test)]
pub(super) fn spawn_fixture(
    mut commands: Commands,
    fonts: Res<UiFonts>,
    mut images: ResMut<Assets<Image>>,
) {
    use crate::spec::{Feed, WeaponSpec};
    let sheets: Vec<_> = (crate::kind::shipped_kinds())
        .map(crate::kind::Kind::sheet)
        .collect();
    let weapons = || sheets.iter().flat_map(|sheet| sheet.weapons.values());
    let places = |weapon: &WeaponSpec| match &weapon.feed {
        Feed::Shells { racks, .. } => Some(racks.groups()[0].places),
        Feed::Belts { .. } => None,
    };
    let shells = weapons()
        .map(WeaponSpec::stowage)
        .max_by_key(|shells| shells.len())
        .expect("tanks are shipped");
    let belts = |sheet: &&crate::spec::TankSpec| {
        let mut belts = sheet.weapons.values().collect::<Vec<_>>();
        belts.retain(|weapon| places(weapon).is_none());
        belts.len()
    };
    let block = Block {
        kinds: shells.iter().map(|entry| entry.round.as_str()).collect(),
        pile: weapons().filter_map(places).max().map(Pile::of),
        belts: sheets.iter().map(belts).max().expect("tanks are shipped"),
    };
    let pictures = Pictures::painted(block.kinds.iter().copied(), 1.0, &mut images);
    let fitted = Fitted {
        tank: Entity::PLACEHOLDER,
        scale: pictures.scale,
        width: block.width(),
    };
    commands
        .spawn((
            root(),
            place(
                &root_node(block.size()),
                SightMode::ThirdPerson,
                block.width(),
            ),
            Card {
                fitted: Some(fitted),
            },
        ))
        .with_children(|children| block.fill(children, &fonts, &pictures));
}

/// Move the fixture's block to where it stands in `mode`.
#[cfg(test)]
pub(super) fn stand_fixture(world: &mut World, mode: SightMode) {
    let (mut root, card) = world
        .query::<(&mut Node, &Card)>()
        .single_mut(world)
        .expect("the fixture spawned one card");
    let width = card.fitted.as_ref().expect("the fixture is fitted").width;
    let laid = place(&root, mode, width);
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

    /// The player reads which shell is in the gun, which is on its way and which comes next off the
    /// card, so of every state the gun can be in each kind shows its own part.
    #[test]
    fn each_kind_stands_where_the_gun_has_it() {
        use crate::own_guns::GunFixture;
        let stands = |gun: &GunFixture| [0, 1].map(|kind| Stands::of(&gun.seen(1.0, true), kind));

        let mut gun = GunFixture::new();
        assert_eq!(stands(&gun), [Stands::InGun, Stands::Idle]);
        gun.pick(1);
        assert_eq!(stands(&gun), [Stands::InGun, Stands::Next]);
        gun.fire();
        assert_eq!(stands(&gun), [Stands::Idle, Stands::Moving(0.0)]);
        let load = gun.racks().groups()[0].load.raw();
        gun.work(load / 2, 1.0);
        let [Stands::Idle, Stands::Moving(half)] = stands(&gun) else {
            panic!("the second kind is still on its way: {:?}", stands(&gun));
        };
        gun.pick(0);
        gun.work(1, 1.0);
        let [Stands::Next, Stands::Moving(back)] = stands(&gun) else {
            panic!("the second kind goes back first: {:?}", stands(&gun));
        };
        assert!(0.0 < back && back < half, "{back} after {half}");
        gun.work(3 * load, 1.0);
        assert_eq!(stands(&gun), [Stands::InGun, Stands::Idle]);
        // The first kind's other shell is in the gun: after it there is none.
        gun.fire();
        assert_eq!(stands(&gun), [Stands::RanOut, Stands::Moving(0.0)]);
    }

    /// Fixture: any shipped gun, fed from belts of ten.
    fn machine_gun() -> crate::tank::Weapon {
        use crate::sim_tick::TickSpan;
        use crate::spec::FireCycle;
        let mut weapon = (crate::kind::fixture().body().weapons())
            .find(|weapon| matches!(weapon.fire_cycle, FireCycle::Automatic { .. }))
            .expect("the fixture kind has a machine gun")
            .clone();
        weapon.fire_cycle = FireCycle::Automatic {
            cyclic: TickSpan::ONE,
            change: TickSpan::of(8),
            unit: 10,
            tracer_every: 0,
        };
        weapon
    }

    /// The player counts on every belt shown to spare, the rest of a half-used one included, and on
    /// none when none is.
    #[test]
    fn a_rest_of_a_belt_counts_as_one_to_spare() {
        let (weapon, gate) = (machine_gun(), crate::tank::WeaponGateState::belt_of(10));
        for (rounds, units) in [(0, 0), (1, 1), (20, 2), (21, 3)] {
            let armed = crate::own_guns::Armed {
                now: crate::sim_tick::SimTick::new(0),
                weapons: vec![(&weapon, &gate)],
                spare: rounds,
                quality: Default::default(),
            };
            assert_eq!(armed.spare_units(), Some(units), "{rounds} rounds");
        }
    }

    /// A machine gun's bar tells a dry gun that gets its belt from one that waits for somebody to
    /// put it on, and from one with no belt left to wait for; a half-used belt shows its rounds
    /// alone, whatever the crew does.
    #[test]
    fn a_belts_bar_shows_its_change_and_whether_anybody_makes_it() {
        use crate::sim_tick::SimTick;
        use crate::tank::WeaponGateState;
        use crate::tank::loading::{BeltGate, CrewWork};
        let weapon = machine_gun();
        let now = SimTick::new(4);
        for (rounds, spare, cycled, rate, changes, waits) in [
            (3, 20, 0, None, false, false),
            (3, 20, 0, Some(1.0), false, false),
            (0, 20, 0, Some(1.0), true, false),
            (0, 20, 0, Some(0.0), true, true),
            (0, 20, 0, None, false, true),
            // The last round has just left, and the crew has not had its tick.
            (0, 20, 5, None, false, false),
            (0, 0, 0, None, false, false),
        ] {
            let gate = WeaponGateState::Belt(BeltGate {
                rounds,
                cycled: SimTick::new(cycled),
                change: rate.map(|rate| CrewWork::begun(SimTick::new(0), rate)),
            });
            let belt = Belt::of(&weapon, &gate, spare, now, true).expect("a belt");
            let Some(Shown::Edge(edge)) = shown_belt(BeltPart::Edge, &belt) else {
                panic!("a bar always has its edge");
            };
            let case = format!("{rounds} rounds, {spare} to spare, ready at {cycled}, {rate:?}");
            assert_eq!(edge == amber(1.0), waits, "{case}");
            let change = shown_belt(BeltPart::Change, &belt);
            assert_eq!(change.is_some(), changes, "{case}");
            let Some(Shown::Bar { from, to, .. }) = shown_belt(BeltPart::Rounds, &belt) else {
                panic!("a bar always has its rounds");
            };
            assert_eq!((from, to), (0.0, rounds as f32 / 10.0));
        }
    }

    /// Every place of a pile has a spot of its own, clear of the number beside the pile.
    #[test]
    fn the_piles_places_stand_apart_in_their_room() {
        let look = look::get();
        for places in 1..60 {
            let pile = Pile::of(places);
            let room = Vec2::new(
                pile.width() - look.pile.beside_px.0.0,
                look.card.height_px.0.0,
            );
            let room = Rect::from_corners(Vec2::ZERO, room);
            let spots: Vec<_> = (0..pile.drawn()).map(|at| pile.place(at)).collect();
            for (at, spot) in spots.iter().enumerate() {
                assert!(room.contains(*spot), "{places}: {spot}");
                assert!(!spots[..at].contains(spot), "{places}: {spot} twice");
            }
        }
    }
}
