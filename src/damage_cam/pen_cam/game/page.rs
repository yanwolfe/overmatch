//! The page after a battle: the hits the player's tanks took ([`HitsTaken`]), and one of them standing still beside the
//! list. The game's damage model, game state only.
//!
//! It opens over the Garage, where there are hits to look at ([`button`]), and closes back to it. The picture is the
//! corner's without its clock ([`Exhibit::on_page`]), drawn by the same stage as large as the window leaves room, and
//! seen from where the player's hand puts the eye. In battle a hit is told without a number; here the [`figures`] say
//! what held or did not, [`words`] stand them in the picture, [`pointing`] has the rest at the mouse, and [`list`] is the
//! way from one hit to the next.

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
use super::super::stage::{self, StageCamera};
use super::super::timeline::{Pace, verdict_color};
use super::super::{Corner, Exhibit, Showing, Surface, hud};
use super::Rig;
use crate::damage_cam::ShotVerdict;
use crate::damage_cam::hits::HitsTaken;
use crate::garage::popover::{self, Keeps, Popover};
use crate::garage::{BareRoom, Covers, Drawn, filled, nearest_and_steepest, wheeled};
use crate::overlay::look as overlay;
use crate::tank_viewer::{ground, page_look, pill, quiet_ink, tab};
use crate::ui_font::{UiFonts, font};

const ONE: &str = "a page is spawned whole, with one of each";

/// The page's root.
#[derive(Component)]
#[require(Covers)]
pub(super) struct HitsPage {
    /// The hit picked, by its place in the list, which stays as it is while the page is open.
    chosen: usize,
    /// That hit, from when it began to be worked out.
    told: Option<(usize, Exhibit)>,
    /// The one in the picture: until the one picked is worked out, the one before.
    shown: Option<Shown>,
}

struct Shown {
    hit: usize,
    figures: Figures,
    eye: Eye,
    /// Where the eye began.
    opens: Eye,
    /// What has the whole tank in the picture, whatever lies in it.
    whole: Eye,
    places: words::Places,
    pointing: Pointing,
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

/// The sign of what came of a hit and whether the round burst, so large.
fn sign(images: &mut Assets<Image>, (verdict, burst): (ShotVerdict, bool), px: f32) -> impl Bundle {
    (
        ImageNode {
            image: images.add(hud::sign(verdict, burst)),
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
            chosen: 0,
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
    commands.entity(screen).with_children(|screen| {
        screen.spawn(root).with_children(|page| {
            list::spawn(page, &fonts, &hits, kinds, images);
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
                ..default()
            },
        ))
        .with_children(|row| {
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
    let last = hits.iter().count() - 1;
    if keys.just_pressed(KeyCode::ArrowDown) {
        page.chosen = (page.chosen + 1).min(last);
    }
    if keys.just_pressed(KeyCode::ArrowUp) {
        page.chosen = page.chosen.saturating_sub(1);
    }
}

/// Work the picked hit out, and put it in the picture once it is.
fn show(
    mut pages: Query<&mut HitsPage>,
    notes: Query<Entity, With<Notes>>,
    (hits, fonts): (Res<HitsTaken>, Res<UiFonts>),
    mut rig: Rig,
) {
    let page = &mut *pages.single_mut().expect(ONE);
    if (page.shown.as_ref()).is_some_and(|shown| shown.hit == page.chosen) {
        return;
    }
    let (hit, is_last) = (hits.iter().nth(page.chosen)).expect("the page picks a hit of the list");
    let report = &hit.report;
    let kind = rig.kind(
        report
            .vehicle
            .as_deref()
            .expect("a match's record names its tank"),
    );
    if (page.told.as_ref()).is_none_or(|(of, _)| *of != page.chosen) {
        page.told = Some((page.chosen, Exhibit::on_page(kind, report)));
    }
    let (_, exhibit) = page.told.as_ref().expect("it has just begun");
    let Some(told) = exhibit.telling.told() else {
        return; // It is being worked out.
    };
    let pieces = &told.traces.pieces;
    let figures = Figures::of(kind, report, &exhibit.plan, pieces, is_last);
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
        .with_children(|notes| words::write(notes, &fonts, shop.images(), &figures));
    page.shown = Some(Shown {
        hit: page.chosen,
        pointing,
        figures,
        eye: told.eyes.close,
        opens: told.eyes.close,
        whole: told.eyes.whole,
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
            turn: shown.hit,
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

    use super::super::super::CornerRig;
    use super::super::super::plan::Way;
    use super::super::tests::{corner_app_with, step};
    use super::*;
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
            .init_resource::<UiScale>();
        app.world_mut().flush();
        let button = (app.world().get::<Children>(screen)).map(|children| children[0]);
        (app, button)
    }

    /// Frames until the page shows the `nth` hit, in a picture laid out at `size`; the way it is told.
    fn shows(app: &mut App, nth: usize, size: Vec2) -> Way {
        let begun = Instant::now();
        loop {
            let world = app.world_mut();
            let mut pictures = world.query_filtered::<&mut ComputedNode, With<Picture>>();
            pictures.single_mut(world).unwrap().size = size;
            step(app);
            let showing = app.world().resource::<Corner>().showing;
            if let Some(showing) = showing.filter(|showing| showing.turn == nth) {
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
    /// a bounce by its angle as large as it is laid out, and leaves nothing of itself. Without hits there is no button.
    /// Mutants: a button that leads nowhere; a picture of the corner's size; a stage left standing under the next match.
    #[test]
    fn the_page_opens_over_the_hits_and_leaves_nothing_behind() {
        assert!(screen(&[]).1.is_none(), "a button without a hit");
        let (mut app, button) = screen(&["s3_ricochet", "s2_stopped_mantlet"]);
        app.world_mut().trigger(primary_click(button.unwrap()));
        app.world_mut().flush();
        let size = Vec2::new(900.0, 700.0); // Fixture.
        let first = shows(&mut app, 0, size);
        assert!(matches!(first, Way::Angle { .. }), "{first:?}");
        let world = app.world_mut();
        let mut cameras = world.query_filtered::<&RenderTarget, With<StageCamera>>();
        let target = cameras.single(world).unwrap().clone();
        let image = target.as_image().expect("the stage is drawn into an image");
        let images = world.resource::<Assets<Image>>();
        assert_eq!(images.get(image).unwrap().size(), size.as_uvec2());

        let mut keys = world.resource_mut::<ButtonInput<KeyCode>>();
        keys.press(KeyCode::ArrowDown);
        let second = shows(&mut app, 1, size);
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
