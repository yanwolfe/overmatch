//! The game's damage-model view, game state only.
//!
//! The pen cam: a hit told in a small corner picture, top-right over the game. It shows what happened as the record has
//! it, much slowed, and no word or number: a tank opened along the path of a round that it held, the tank as glass round what
//! the shot took HP from, or the tank from outside ([`plan::Way`]). It opens just after the impact and closes on its
//! own. After the battle the page with the hits the player took shows one of them at a time, standing still and with its
//! numbers.
//!
//! The presentation (this module's [`Corner`], [`Exhibits`], [`Knobs`], the stage and the corner's frame under it) draws
//! whatever its driver puts in [`Corner`]: a record on show and its clock. The driver is [`game`], the corner slot in
//! play: the shooter's corner, each explanation of the local player's own hit once its world impact is drawn, by
//! the delivery store's rule, and the victim's kill cam; in the Garage it is that page ([`game`]), whose picture is
//! the corner's without its clock. Beside them the x-ray, the player's own tank drawn as
//! its damage model on the battlefield (`crate::tank_viewer::DrawnAsMet`) under the latest record that struck it, is
//! its own presentation (`game::xray`), which shares the light ([`light`]). The recorded scenarios in
//! `assets/dev/pen_cam/` are the tests' fixtures.
//!
//! A view over the record: nothing here marches a shell or reads the sim. [`plan`] is what the record says, [`telling`]
//! what of it is shown and from where ([`framing`]), worked out once off the frame over the tank's own bodies
//! ([`bodies`], [`rays`]), and [`timeline`] when. How it looks is `hit` in `assets/ui/tank_viewer.ron`.

mod bodies;
mod form;
mod framing;
pub mod game;
mod hud;
mod killcam;
mod light;
mod material;
mod plan;
pub(crate) mod potency;
mod rays;
mod stage;
mod telling;
mod timeline;
mod warm;

use std::sync::Arc;

use bevy::ecs::schedule::ScheduleConfigs;
use bevy::ecs::system::ScheduleSystem;
use bevy::prelude::*;

use self::framing::Eye;
use self::plan::Plan;
use self::telling::Telling;
use self::timeline::Pace;
use crate::damage_cam::PenetrationReport;
use crate::kind::Kind;
use crate::tank_viewer::Painting;

/// The game's damage-model view may be unmounted during loading or teardown. Multiple viewers
/// for one declared role are a construction bug and must never be read as that pending state.
pub(super) fn pending_viewer<T>(
    result: Result<T, bevy::ecs::query::QuerySingleError>,
) -> Option<T> {
    match result {
        Ok(viewer) => Some(viewer),
        Err(bevy::ecs::query::QuerySingleError::NoEntities(_)) => None,
        Err(error @ bevy::ecs::query::QuerySingleError::MultipleEntities(_)) => {
            panic!("the game's damage-model view declares at most one viewer per role: {error}")
        }
    }
}

/// The corner as it stands this frame.
#[derive(Resource, Default, Clone, PartialEq)]
pub struct Corner {
    /// The record on show, if the corner is open.
    pub showing: Option<Showing>,
    /// The turn before it while the crossfade runs: its opacity.
    pub fading: Option<f32>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Showing {
    /// Index into [`Exhibits`].
    pub record: usize,
    /// Which turn of the driver's: a new turn rebuilds the stage even for the same record.
    pub turn: usize,
    /// Corner seconds since the turn opened, holds excluded.
    pub c: f32,
    pub opacity: f32,
    pub scale: f32,
    /// Where the record is drawn.
    pub surface: Surface,
}

/// Where a [`Showing`] is drawn. The x-ray is on neither: it is no showing of the corner but the
/// live tank drawn otherwise.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Surface {
    /// The corner inset.
    Corner,
    /// On the battlefield, over the struck tank itself, the record's frame standing there: the kill cam's lesson.
    World(Transform),
    /// The picture of the page with the hits taken, seen from where the player looks, and what they point at.
    Page(Eye, Option<Lit>),
}

/// What of a hit stands out while the player points at it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Lit {
    /// The round, and the way it came.
    Round,
    /// A part, by its place in the plan, and what reached it.
    Part(usize),
}

/// What of a tank the page shows behind a cut.
enum Behind {
    /// It is not cut.
    Closed,
    DamageModel,
    Painted(Painting),
}

/// One record as the stage draws it.
pub struct Exhibit {
    /// The struck tank's.
    kind: Kind,
    plan: Arc<Plan>,
    pace: Arc<Pace>,
    /// Shown once it is told.
    telling: Arc<Telling>,
}

/// The same exhibit for another holder: what it is told by is shared.
impl Clone for Exhibit {
    fn clone(&self) -> Self {
        Self {
            kind: self.kind.share(),
            plan: Arc::clone(&self.plan),
            pace: Arc::clone(&self.pace),
            telling: Arc::clone(&self.telling),
        }
    }
}

impl Exhibit {
    /// Begin to tell `report`, of a tank of `kind`, by `plan`.
    fn begin(kind: &Kind, report: &PenetrationReport, plan: Plan) -> Self {
        let plan = Arc::new(plan);
        Self {
            kind: kind.share(),
            pace: Arc::new(Pace::of(&plan)),
            telling: Telling::begin(kind.share(), report.clone(), Arc::clone(&plan), None),
            plan,
        }
    }

    /// Begin to tell `report`, of a tank of `kind`, as the page after the battle has it, which stands still.
    fn on_page(kind: &Kind, report: &PenetrationReport, behind: Behind) -> Self {
        let (is_cut, painting) = match behind {
            Behind::Closed => (false, None),
            Behind::DamageModel => (true, None),
            Behind::Painted(painting) => (true, Some(painting)),
        };
        let plan = Arc::new(Plan::on_page(report, is_cut));
        Self {
            kind: kind.share(),
            pace: Arc::new(Pace::still(&plan)),
            telling: Telling::begin(kind.share(), report.clone(), Arc::clone(&plan), painting),
            plan,
        }
    }
}

/// The records a driver can show; [`Showing::record`] indexes them.
#[derive(Resource, Default)]
pub struct Exhibits(pub Vec<Exhibit>);

/// How the game's damage-model presentation draws: the player's reduce-motion setting.
#[derive(Resource, Clone, PartialEq, Debug, Default)]
pub struct Knobs {
    /// The eye stands still, near from the start.
    pub reduce_motion: bool,
}

/// Every entity the corner spawns for its own drawing: the inset camera, its lights, the stage, the
/// corner's UI. A driver that closes the corner for good despawns
/// them all ([`game`]).
#[derive(Component, Default, Clone, Copy)]
pub struct CornerRig;

/// Spawn the corner's real UI root, hidden as the game spawns it, for shared HUD layout tests;
/// returns the root. Its world rig is not spawned.
#[cfg(test)]
pub(crate) fn spawn_corner_for_layout_test(world: &mut World) -> Entity {
    world.resource_scope(|world, mut images: Mut<Assets<Image>>| {
        hud::spawn_corner(&mut world.commands(), &mut images);
    });
    world.flush();
    world
        .query_filtered::<Entity, (With<CornerRig>, With<Node>)>()
        .single(world)
        .expect("the corner spawns one UI root")
}

/// The camera that draws the battlefield a [`Surface::World`] record is drawn on.
#[derive(Component, Default, Clone, Copy)]
pub struct WorldViewer;

/// The materials the stage draws with and the form of each tank, the damage model that the x-ray shows, and their
/// specimens for the warm-up ([`warm`]).
pub(crate) fn materials(app: &mut App) {
    app.add_plugins((
        MaterialPlugin::<material::BodyMaterial>::default(),
        MaterialPlugin::<light::LightMaterial>::default(),
        crate::tank_viewer::damage_model,
    ))
    .add_systems(Startup, form::forge)
    .add_observer(warm::show_specimens);
}

/// The presentation's resources, which a driver mounts once.
pub(super) fn presentation(app: &mut App) {
    app.init_resource::<Corner>()
        .init_resource::<Exhibits>()
        .init_resource::<Knobs>();
}

/// The drawing, in order, from [`Corner`] as its driver left it this frame: the corner's size and image, the stage,
/// the record played on it and the corner's frame. The page has an image and a frame of its own.
pub(super) fn present() -> ScheduleConfigs<ScheduleSystem> {
    (
        hud::layout.run_if(any_with_component::<hud::CornerRoot>),
        stage::rebuild,
        stage::animate,
        hud::animate.run_if(any_with_component::<hud::CornerRoot>),
    )
        .chain()
        .run_if(any_with_component::<stage::Stage>)
        .into_configs()
}

#[cfg(test)]
mod viewer_tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    /// The game's damage-model viewer may be pending, but duplicate declarations must fail instead
    /// of disappearing as that absence. The detail reader relies on it.
    #[test]
    fn pending_viewer_distinguishes_loading_from_duplicate_roles() {
        let mut world = World::new();
        let read = |viewers: Query<Entity, With<WorldViewer>>| pending_viewer(viewers.single());
        assert_eq!(world.run_system_once(read).unwrap(), None);
        let viewer = world.spawn(WorldViewer).id();
        assert_eq!(world.run_system_once(read).unwrap(), Some(viewer));
        world.spawn(WorldViewer);
        assert!(
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| world.run_system_once(read)))
                .is_err()
        );
    }
}
