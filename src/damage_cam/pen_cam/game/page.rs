//! The page after a battle: the hits the player's tanks took ([`HitsTaken`]), and one of them standing still beside the
//! list. The game's damage model, game state only.
//!
//! It opens over the Garage, where there are hits to look at ([`button`]), and closes back to it. The picture is the
//! corner's without its clock ([`Exhibit::on_page`]), drawn by the same stage as large as the window leaves room, and
//! seen from where the player's hand puts the eye, the tank closed or cut open ([`Section`]). In battle a hit is told
//! without a number; here the [`figures`] say what held or did not, [`words`] stand them in the picture, [`pointing`] has
//! the rest at the mouse, and [`list`] is the way from one hit to the next.

mod figures;
mod list;
mod pointing;
mod words;

use bevy::camera::{ImageRenderTarget, RenderTarget};
use bevy::ecs::schedule::ScheduleConfigs;
use bevy::ecs::system::ScheduleSystem;
use bevy::input::mouse::MouseScrollPixelsPerLine;
use bevy::picking::hover::DirectlyHovered;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use self::figures::Figures;
use self::pointing::Pointing;
use super::super::framing::Eye;
use super::super::plan::Plan;
use super::super::stage::{self, StageCamera};
use super::super::telling::Place;
use super::super::timeline::{Pace, verdict_color};
use super::super::{Behind, Corner, Exhibit, Showing, Surface, hud};
use super::Rig;
use crate::damage_cam::ShotVerdict;
use crate::damage_cam::hits::HitsTaken;
use crate::garage::popover::{self, Keeps, Popover};
use crate::garage::{BareRoom, Covers, Drawn, filled, nearest_and_steepest, wheeled};
use crate::overlay::look as overlay;
use crate::tank_viewer::{Insides, Tab, ground, page_look, pill, quiet_ink, tab};
use crate::ui_font::{UiFonts, font};

const ONE: &str = "a page is spawned whole, with one of each";

/// The page's root.
#[derive(Component)]
#[require(Covers)]
pub(super) struct HitsPage {
    picked: Pick,
    /// That, from when it began to be worked out.
    told: Option<(Pick, Exhibit)>,
    /// What is in the picture: until what is picked is worked out, what was before.
    shown: Option<Shown>,
}

/// What the player wants to see.
#[derive(Clone, Copy, PartialEq)]
struct Pick {
    /// By its place in the list, which stays as it is while the page is open.
    hit: usize,
    section: Section,
}

impl Pick {
    fn of(hits: &HitsTaken, hit: usize) -> Self {
        let (taken, _) = (hits.iter().nth(hit)).expect("the page picks a hit of the list");
        let section = if Plan::is_of_plate(&taken.report) {
            Section::DamageModel
        } else {
            Section::Off
        };
        Self { hit, section }
    }

    /// Its own turn of the stage's.
    fn turn(self) -> usize {
        self.hit * Section::ALL.len() + self.section as usize
    }
}

/// What of the tank is seen with the hit. On the button that picks it.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
enum Section {
    /// As the corner showed it: its paint, or glass round what lost HP.
    Off,
    /// Cut open along the round's way, and behind that what a round meets.
    DamageModel,
    /// Or what lies there as it is painted.
    Interior,
}

impl Section {
    const ALL: [(Self, &str); 3] = [
        (Self::Off, "OFF"),
        (Self::DamageModel, "DAMAGE MODEL"),
        (Self::Interior, "INTERIOR"),
    ];
}

struct Shown {
    of: Pick,
    figures: Figures,
    eye: Eye,
    /// Where the eye began.
    opens: Eye,
    /// What has the whole tank in the picture, whatever lies in it.
    whole: Eye,
    places: words::Places,
    pointing: Pointing,
}

impl HitsPage {
    /// Another hit is shown as tells the most of it.
    fn pick(&mut self, hits: &HitsTaken, hit: usize) {
        if hit != self.picked.hit {
            self.picked = Pick::of(hits, hit);
        }
    }
}

impl Shown {
    fn turn(&mut self, drawn: Drawn) {
        let (_, steepest) = nearest_and_steepest();
        match drawn {
            Drawn::Round(turn) => self.eye = self.eye.by_hand(turn, steepest),
            Drawn::Along(drawn) => {
                let off = self.eye.drawn_along(drawn) - self.whole.at;
                // The tank does not leave the picture that holds all of it.
                self.eye.at = self.whole.at + off.clamp_length_max(0.5 * self.whole.high());
            }
        }
    }

    fn away(&mut self, times: f32) {
        let (nearest, _) = nearest_and_steepest();
        let farthest = self.whole.far * page_look().farthest.0.0;
        self.eye.far = (self.eye.far * times).clamp(nearest, farthest);
    }
}

/// The picture of the hit.
#[derive(Component)]
#[require(DirectlyHovered)]
struct Picture;

/// What is written over it, of the hit in it.
#[derive(Component)]
struct Notes;

/// What came of a hit, and where the round burst if it did.
type Outcome = (ShotVerdict, Option<Place>);

/// The sign of each outcome the page has shown: one picture for all its hits.
#[derive(Component, Default)]
struct Signs(Vec<(Outcome, Handle<Image>)>);

impl Signs {
    /// That of `outcome`, `px` large.
    fn of(&mut self, images: &mut Assets<Image>, outcome: Outcome, px: f32) -> impl Bundle + use<> {
        let (verdict, burst) = outcome;
        let drawn = self.0.iter().find(|(of, _)| *of == outcome);
        let image = drawn.map(|(_, image)| image.clone()).unwrap_or_else(|| {
            let image = images.add(hud::sign(verdict, burst));
            self.0.push((outcome, image.clone()));
            image
        });
        (
            ImageNode {
                image,
                color: verdict_color(verdict),
                ..default()
            },
            Node {
                width: Val::Px(px),
                height: Val::Px(px),
                flex_shrink: 0.0,
                ..default()
            },
        )
    }
}

/// The way to the page, for a player whose tanks took hits.
pub(crate) fn button(strip: &mut ChildSpawnerCommands, fonts: &UiFonts, hits: &HitsTaken) {
    if hits.is_empty() {
        return; // Nothing to look at.
    }
    let look = overlay::get();
    let node = Node {
        height: Val::Px(look.lobby.strip_row_px.0),
        padding: UiRect::horizontal(Val::Px(look.lobby.margin_px.0)),
        align_self: AlignSelf::FlexEnd,
        ..default()
    };
    filled::button(strip, fonts, node, "HITS").observe(open);
}

fn open(
    click: On<PointerClick>,
    screen: Query<Entity, With<BareRoom>>,
    open: Query<(), With<HitsPage>>,
    (fonts, hits): (Res<UiFonts>, Res<HitsTaken>),
    mut rig: Rig,
) {
    if click.button != PointerButton::Primary || !open.is_empty() {
        return;
    }
    let screen = (screen.single()).expect("the button stands on the start screen, which is one");
    let Rig {
        commands,
        kinds,
        shop,
        ..
    } = &mut rig;
    stage::spawn(commands, shop);
    let images = shop.images();
    let root = (
        HitsPage {
            picked: Pick::of(&hits, 0),
            told: None,
            shown: None,
        },
        Popover,
        Keeps,
        Node {
            position_type: PositionType::Absolute,
            // Resolution: over the whole screen, so nothing under it takes a press.
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            ..default()
        },
        BackgroundColor(ground(1.0)),
    );
    let mut signs = Signs::default();
    commands.entity(screen).with_children(|screen| {
        let mut page = screen.spawn(root);
        page.with_children(|page| {
            list::spawn(page, &fonts, &hits, kinds, (&mut signs, &mut *images));
            page.spawn((
                Picture,
                ImageNode::new(hud::corner_image(images, UVec2::ONE)),
                Node {
                    // Resolution: all the width beside the list.
                    flex_grow: 1.0,
                    flex_basis: Val::ZERO,
                    height: Val::Percent(100.0),
                    overflow: Overflow::clip(),
                    ..default()
                },
            ))
            .observe(drag)
            .observe(wheel)
            .with_children(|picture| over_picture(picture, &fonts));
        });
        page.insert(signs);
    });
}

/// How the hand works, what is written of a hit, the buttons, and what is said at the mouse.
fn over_picture(picture: &mut ChildSpawnerCommands, fonts: &UiFonts) {
    let look = page_look();
    let edge = Val::Px(look.edge_px.0.0);
    picture.spawn((
        Notes,
        Pickable::IGNORE,
        Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            ..default()
        },
    ));
    picture.spawn((
        Pickable::IGNORE,
        Text::new("Drag: orbit   Wheel: zoom   Right-drag: pan"),
        font(&fonts.body, look.small_px.0.0),
        TextColor(quiet_ink()),
        // It lies over the tank when that comes near.
        BackgroundColor(ground(look.ground_share.0.0)),
        Node {
            position_type: PositionType::Absolute,
            top: edge,
            right: edge,
            padding: UiRect::axes(edge, Val::Px(0.5 * look.edge_px.0.0)),
            ..default()
        },
    ));
    picture
        .spawn((
            Pickable::IGNORE,
            Node {
                position_type: PositionType::Absolute,
                bottom: edge,
                width: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                column_gap: edge,
                ..default()
            },
        ))
        .with_children(|row| {
            pill(row).with_children(|pill| {
                pill.spawn((
                    Text::new("Section"),
                    font(&fonts.body, look.small_px.0.0),
                    TextColor(quiet_ink()),
                    Node {
                        align_self: AlignSelf::Center,
                        margin: UiRect::horizontal(edge),
                        ..default()
                    },
                ));
                for (section, label) in Section::ALL {
                    tab(pill, fonts, label).insert(section).observe(cut);
                }
            });
            pill(row).with_children(|pill| {
                tab(pill, fonts, "RESET VIEW").observe(reset);
            });
        });
    pointing::tip(picture);
}

/// What puts a hit into the picture, before that is drawn.
pub(super) fn drive() -> ScheduleConfigs<ScheduleSystem> {
    (step, show, pointing::point, pointing::tell, lay)
        .chain()
        .after(popover::close)
        .run_if(any_with_component::<HitsPage>)
}

/// What goes by the picture and the hit picked.
pub(super) fn dress() -> ScheduleConfigs<ScheduleSystem> {
    (
        (words::place, pointing::follow).chain(),
        light,
        list::light,
        list::follow,
    )
        .run_if(any_with_component::<HitsPage>)
}

/// The page is gone, closed or with its screen, and what drew its picture goes too.
pub(super) fn clear(_gone: On<Remove<HitsPage>>, mut rig: Rig) {
    rig.clear();
}

/// The arrows go from one hit to the next.
fn step(keys: Res<ButtonInput<KeyCode>>, hits: Res<HitsTaken>, mut pages: Query<&mut HitsPage>) {
    let mut page = pages.single_mut().expect(ONE);
    let (last, now) = (hits.iter().count() - 1, page.picked.hit);
    if keys.just_pressed(KeyCode::ArrowDown) {
        page.pick(&hits, (now + 1).min(last));
    }
    if keys.just_pressed(KeyCode::ArrowUp) {
        page.pick(&hits, now.saturating_sub(1));
    }
}

fn cut(click: On<PointerClick>, sections: Query<&Section>, mut pages: Query<&mut HitsPage>) {
    if click.button == PointerButton::Primary {
        let section = (sections.get(click.entity)).expect("each button is observed by itself");
        pages.single_mut().expect(ONE).picked.section = *section;
    }
}

fn light(pages: Query<&HitsPage>, mut tabs: Query<(&Section, &mut Tab)>) {
    let picked = pages.single().expect(ONE).picked;
    for (section, mut tab) in &mut tabs {
        tab.set_if_neq(Tab {
            on: *section == picked.section,
        });
    }
}

/// Work the picked hit out, and put it in the picture once it is.
fn show(
    mut pages: Query<(&mut HitsPage, &mut Signs)>,
    notes: Query<Entity, With<Notes>>,
    (hits, fonts, insides): (Res<HitsTaken>, Res<UiFonts>, Res<Insides>),
    mut rig: Rig,
) {
    let (mut page, mut signs) = pages.single_mut().expect(ONE);
    let page = &mut *page;
    let picked = page.picked;
    if (page.shown.as_ref()).is_some_and(|shown| shown.of == picked) {
        return;
    }
    let hit = hits.iter().nth(picked.hit);
    let (hit, is_knockout) = hit.expect("the page picks a hit of the list");
    let report = &hit.report;
    let kind = rig.kind(
        report
            .vehicle
            .as_deref()
            .expect("a match's record names its tank"),
    );
    if (page.told.as_ref()).is_none_or(|(of, _)| *of != picked) {
        let behind = match picked.section {
            Section::Off => Behind::Closed,
            Section::DamageModel => Behind::DamageModel,
            Section::Interior => Behind::Painted(insides.painting(kind)),
        };
        page.told = Some((picked, Exhibit::on_page(kind, report, behind)));
    }
    let (_, exhibit) = page.told.as_ref().expect("it has just begun");
    let Some(told) = exhibit.telling.told() else {
        return; // It is being worked out.
    };
    let (opens, whole) = (told.eyes.close, told.eyes.whole);
    let about = figures::about(&exhibit.plan);
    let same = (page.shown.as_mut()).filter(|shown| shown.of.hit == picked.hit);
    if let Some(shown) = same {
        // Once a hand has turned the tank, the eye stays where it is.
        if shown.eye == shown.opens && shown.eye != opens {
            (shown.eye, shown.places) = (opens, default());
        }
        (shown.opens, shown.whole) = (opens, whole);
        shown.figures.about = about;
        shown.pointing = Pointing::begin(kind, &report.stance, exhibit, &shown.figures);
        shown.of = picked;
        rig.exhibits.0 = vec![exhibit.clone()];
        return;
    }
    // All but that are those of the hit, however the tank is shown.
    let plan = Plan::on_page(report, true);
    let figures = Figures {
        about,
        ..Figures::of(kind, report, &plan, &told.traces.pieces, is_knockout)
    };
    let pointing = Pointing::begin(kind, &report.stance, exhibit, &figures);
    let Rig {
        commands,
        shop,
        exhibits,
        ..
    } = &mut rig;
    commands
        .entity(notes.single().expect(ONE))
        .despawn_children()
        .with_children(|notes| {
            words::write(notes, &fonts, (&mut *signs, shop.images()), &figures);
        });
    page.shown = Some(Shown {
        of: picked,
        pointing,
        figures,
        eye: opens,
        opens,
        whole,
        places: default(),
    });
    exhibits.0 = vec![exhibit.clone()];
}

/// Lay the picture out as large as the page leaves it room, and the hit in it, seen from where the eye is.
fn lay(
    pages: Query<&HitsPage>,
    mut pictures: Query<(&ComputedNode, &mut ImageNode), With<Picture>>,
    mut cameras: Query<&mut RenderTarget, With<StageCamera>>,
    mut images: ResMut<Assets<Image>>,
    mut corner: ResMut<Corner>,
) {
    let (node, mut picture) = pictures.single_mut().expect(ONE);
    let size = node.size().round().as_uvec2();
    if size.min_element() == 0 {
        return; // Not laid out yet, or the window is minimised.
    }
    let is_as_large = |image: &Image| image.size() == size;
    if !images.get(&picture.image).is_some_and(is_as_large) {
        picture.image = hud::corner_image(&mut images, size);
        *cameras.single_mut().expect(ONE) = RenderTarget::Image(ImageRenderTarget {
            handle: picture.image.clone(),
            scale_factor: node.inverse_scale_factor().recip(),
        });
    }
    let shown = pages.single().expect(ONE).shown.as_ref();
    corner.set_if_neq(Corner {
        showing: shown.map(|shown| Showing {
            record: 0,
            turn: shown.of.turn(),
            c: Pace::LONG_PAST,
            opacity: 1.0,
            scale: 1.0,
            surface: Surface::Page(shown.eye.in_picture(size.as_vec2()), shown.pointing.lit()),
        }),
        fading: None,
    });
}

fn drag(
    drag: On<PointerDrag>,
    windows: Query<&Window, With<PrimaryWindow>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut pages: Query<&mut HitsPage>,
) {
    let Some(window) = crate::state::primary_window(windows.single()) else {
        return; // The window is closing.
    };
    let drawn = Drawn::by(&drag, window, &keys);
    let shown = &mut pages.single_mut().expect(ONE).shown;
    if let Some((shown, drawn)) = shown.as_mut().zip(drawn) {
        shown.turn(drawn);
    }
}

fn wheel(
    scroll: On<PointerScroll>,
    line: Res<MouseScrollPixelsPerLine>,
    mut pages: Query<&mut HitsPage>,
) {
    if let Some(shown) = &mut pages.single_mut().expect(ONE).shown {
        shown.away(wheeled(&scroll, &line));
    }
}

fn reset(click: On<PointerClick>, mut pages: Query<&mut HitsPage>) {
    let shown = &mut pages.single_mut().expect(ONE).shown;
    if let Some(shown) = shown
        .as_mut()
        .filter(|_| click.button == PointerButton::Primary)
    {
        shown.eye = shown.opens;
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use bevy::ecs::system::RunSystemOnce;

    use super::super::super::CornerRig;
    use super::super::super::plan::Way;
    use super::super::tests::{corner_app_with, step};
    use super::*;
    use crate::battle_mode::Lineup;
    use crate::damage_cam::delivery::ExplanationKey;
    use crate::damage_cam::delivery::tests::{SHOOTER, STRUCK, report};
    use crate::damage_cam::hits::TakenHit;
    use crate::damage_cam::wire::TankLife;
    use crate::settings::Settings;
    use crate::tests::primary_click;
    use crate::{CombatantLife, ShotId};

    /// A start screen over `names`' records as hits taken; and the button to them, if there is one.
    fn screen(names: &[&str]) -> (App, Option<Entity>) {
        let mut hits = HitsTaken::default();
        for (name, fire_tick) in names.iter().zip(1..) {
            let shot = ShotId {
                combatant: STRUCK,
                weapon: 0,
                fire_tick,
            };
            let life = TankLife {
                combatant: SHOOTER,
                life: CombatantLife(0),
            };
            let hit = TakenHit {
                by: "PLAYER 7".into(),
                left: Some("1:00".into()),
                report: report(name),
            };
            hits.take(None, ExplanationKey::of_struck(shot, life, 0), hit);
        }
        let fonts = UiFonts {
            hud: default(),
            body: default(),
        };
        let (mut app, _) = corner_app_with(Settings::default(), |_| {}, |_, _| {});
        let mut commands = app.world_mut().commands();
        let mut screen = commands.spawn((BareRoom, Node::default()));
        screen.with_children(|screen| button(screen, &fonts, &hits));
        let screen = screen.id();
        app.insert_resource(fonts)
            .insert_resource(hits)
            .init_resource::<UiScale>()
            .insert_resource(Lineup::of_every_shipped_kind());
        app.world_mut()
            .run_system_once(crate::tank_viewer::read_insides)
            .unwrap();
        app.world_mut().flush();
        let button = (app.world().get::<Children>(screen)).map(|children| children[0]);
        (app, button)
    }

    /// Frames until the page shows what is picked, in a picture laid out at `size`; the way it is told.
    fn shows(app: &mut App, size: Vec2) -> Way {
        let begun = Instant::now();
        loop {
            let world = app.world_mut();
            let mut pictures = world.query_filtered::<&mut ComputedNode, With<Picture>>();
            pictures.single_mut(world).unwrap().size = size;
            step(app);
            let world = app.world_mut();
            let picked = world.query::<&HitsPage>().single(world).unwrap().picked;
            let showing = world.resource::<Corner>().showing;
            if let Some(showing) = showing.filter(|showing| showing.turn == picked.turn()) {
                assert!(matches!(showing.surface, Surface::Page(..)));
                return app.world().resource::<super::super::Exhibits>().0[0]
                    .plan
                    .way;
            }
            assert!(begun.elapsed() < Duration::from_secs(120), "never shown");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// A player with hits to look at has a way to them and back: the page opens on the first, goes on by the arrows, draws
    /// a bounce by its angle as large as it is laid out, closes the tank where the player has the section off, and leaves
    /// nothing of itself. Without hits there is no button. Mutants: a button that leads nowhere; a picture of the corner's
    /// size; a section that stays from one hit to the next; a stage left standing under the next match.
    #[test]
    fn the_page_opens_over_the_hits_and_leaves_nothing_behind() {
        assert!(screen(&[]).1.is_none(), "a button without a hit");
        let (mut app, button) = screen(&["s3_ricochet", "s2_stopped_mantlet"]);
        app.world_mut().trigger(primary_click(button.unwrap()));
        app.world_mut().flush();
        let size = Vec2::new(900.0, 700.0); // Fixture.
        let first = shows(&mut app, size);
        assert!(
            first.is_cut() && matches!(first, Way::Angle { .. }),
            "{first:?}"
        );
        let world = app.world_mut();
        let mut cameras = world.query_filtered::<&RenderTarget, With<StageCamera>>();
        let target = cameras.single(world).unwrap().clone();
        let image = target.as_image().expect("the stage is drawn into an image");
        let images = world.resource::<Assets<Image>>();
        assert_eq!(images.get(image).unwrap().size(), size.as_uvec2());

        let mut sections = world.query::<(Entity, &Section)>();
        let (off, _) = (sections.iter(world))
            .find(|(_, section)| **section == Section::Off)
            .unwrap();
        world.trigger(primary_click(off));
        let closed = shows(&mut app, size);
        assert!(
            !closed.is_cut() && matches!(closed, Way::Angle { .. }),
            "{closed:?}"
        );

        let world = app.world_mut();
        let mut keys = world.resource_mut::<ButtonInput<KeyCode>>();
        keys.press(KeyCode::ArrowDown);
        let second = shows(&mut app, size);
        assert!(matches!(second, Way::Cut { .. }), "{second:?}");

        let world = app.world_mut();
        let page = (world
            .query_filtered::<Entity, With<HitsPage>>()
            .single(world))
        .unwrap();
        world.despawn(page);
        step(&mut app);
        let world = app.world_mut();
        let mut left = world.query_filtered::<(), With<CornerRig>>();
        assert_eq!(left.iter(world).count(), 0);
        assert!(*world.resource::<Corner>() == Corner::default());
    }
}
