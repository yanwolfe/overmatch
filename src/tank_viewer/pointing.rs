//! What the player points at: it lights up, its name stands beside the mouse, and a click opens its card.

use bevy::camera::primitives::Aabb;
use bevy::camera::visibility::NoAutoAabb;
use bevy::ecs::system::SystemParam;
use bevy::math::Affine3A;
use bevy::mesh::MeshTag;
use bevy::prelude::*;
use bevy::render::storage::ShaderBuffer;
use bevy::shape::{Aabb3d, RayCast3d};
use bevy::ui::{ComputedUiRenderTargetInfo, UiScale, UiTransform, Val2};

use super::damage::Models;
use super::inside::Racks;
use super::look::{self, colour};
use super::section::{Cut, Plane, Sectioned};
use super::{Drawn, Thing, View, Viewed, armour, card};
use crate::kind::Kind;
use crate::render_policy::VisualScope;
use crate::rounds::RoundRegistry;
use crate::spec::Feed;
use crate::tank_cut::{CutMaterial, Cuts, TankCut};
use crate::terrain_shadow::TerrainShadow;
use crate::track::belt_draw::{self, BeltMaterial};
use crate::track::link_view::BeltFrames;
use crate::ui_font::{TEXT, UiFonts, font};
use crate::warm_up;

/// The player's line of sight through the mouse, in the world; `None` while the mouse is on no picture of
/// the tank or its button is held. Whoever shows the tank writes it.
#[derive(Resource, Default, PartialEq)]
pub(crate) struct Sight(pub(crate) Option<Look>);

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Look {
    pub(crate) line: Ray3d,
    /// Level, the way the eye faces: a line straight down has no way of its own.
    pub(crate) ahead: Vec3,
    /// Where the mouse is, the window's logical pixels.
    pub(crate) mouse: Vec2,
}

/// Whoever writes the [`Sight`] has.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct Sighted;

/// The player clicks on what lies on this line of sight.
#[derive(Event)]
pub(crate) struct Pick(pub(crate) Ray3d);

#[derive(Resource, Default, PartialEq)]
pub(super) struct Pointed(pub(super) Option<Thing>);

/// What a mesh that is pointed at, or whose card is open, is drawn in once more over itself.
#[derive(Resource)]
struct Glow {
    pointed: StandardMaterial,
    open: StandardMaterial,
    /// The two for any mesh but a belt.
    handles: [Handle<StandardMaterial>; 2],
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Sight>()
        .init_resource::<Pointed>()
        .add_systems(Startup, make_glow)
        .add_observer(show_specimens)
        .add_observer(pick)
        .add_systems(
            Update,
            (
                point.run_if(resource_changed::<Sight>.or_else(resource_changed::<View>)),
                name.run_if(resource_changed::<Pointed>.or_else(resource_changed::<View>)),
                follow,
            )
                .chain()
                .after(Sighted),
        )
        .add_systems(
            SpawnScene,
            light.after(super::show).after(Sectioned).run_if(
                (resource_changed::<Pointed>)
                    .or_else(resource_changed::<card::Open>)
                    .or_else(resource_changed::<Plane>)
                    .or_else(any_match_filter::<Or<(Added<Drawn>, Added<Cut>)>>),
            ),
        );
}

/// Finds what of the tank on view a line meets first.
#[derive(SystemParam)]
pub(super) struct Cast<'w, 's> {
    meshes: MeshRayCast<'w, 's>,
    tanks: Query<'w, 's, &'static Kind, With<Viewed>>,
    plane: Res<'w, Plane>,
    drawn: Query<'w, 's, (&'static Drawn, Has<Cut>), Without<BeltFrames>>,
    belts: Query<
        'w,
        's,
        (
            &'static Drawn,
            Has<Cut>,
            &'static BeltFrames,
            &'static GlobalTransform,
            &'static InheritedVisibility,
        ),
    >,
}

impl Cast<'_, '_> {
    fn first(&mut self, line: Ray3d) -> Option<Thing> {
        let whole = self.of(false, line);
        let cut = self.plane.0.and_then(|plane| {
            let (from, to) = plane.leaves(line)?;
            let (at, thing) = self.of(true, Ray3d::new(line.get_point(from), line.direction))?;
            let at = from + at;
            (at < to).then_some((at, thing))
        });
        let nearer = |(one, _): &(f32, _), (other, _): &(f32, _)| one.total_cmp(other);
        (whole.into_iter().chain(cut)).min_by(nearer)?.1
    }

    /// What `line` meets first of what the section goes through, or of the rest, and how far along.
    fn of(&mut self, cut: bool, line: Ray3d) -> Option<(f32, Option<Thing>)> {
        let kind = self.tanks.iter().next()?;
        let asked = |mesh| {
            let drawn = self.drawn.get(mesh);
            drawn.is_ok_and(|(drawn, is_cut)| is_cut == cut && !drawn.is_clear())
        };
        let settings = MeshRayCastSettings::default()
            .with_visibility(RayCastVisibility::Visible)
            .with_filter(&asked);
        let mesh = (self.meshes.cast_ray(line, &settings).first())
            .map(|(mesh, hit)| (hit.distance, self.drawn.get(*mesh).expect("filtered").0));
        let belts = (self.belts.iter())
            .filter(|&(_, is_cut, .., visible)| is_cut == cut && visible.get())
            .filter_map(|(drawn, _, frames, stands, _)| {
                Some((on_belt(kind, frames, stands.affine(), line)?, drawn))
            });
        let (at, drawn) =
            (belts.chain(mesh)).min_by(|(one, _), (other, _)| one.total_cmp(other))?;
        Some((at, drawn.of.clone()))
    }
}

/// How far along `line` it meets a shoe of a belt that stands at `stands`, by the box of the track's
/// measures round each: the shoes are placed on the GPU, and no mesh lies there.
fn on_belt(kind: &Kind, frames: &BeltFrames, stands: Affine3A, line: Ray3d) -> Option<f32> {
    let shoe = &kind.running_gear().geometry().model;
    let half = Vec3::new(shoe.width, 0.0, shoe.pitch) / 2.0;
    let shoe = Aabb3d {
        min: (-half - Vec3::Y * shoe.pin_to_outer).into(),
        max: (half + Vec3::Y * shoe.pin_to_inner).into(),
    };
    let met = (0..frames.count()).filter_map(|link| {
        let own = (stands * frames.pose(link) * frames.frame().canonical_to_mesh()).inverse();
        // The tank stands unscaled, so a distance is as long in the shoe's frame.
        let direction = Dir3::new(own.transform_vector3(*line.direction)).ok()?;
        let line = Ray3d::new(own.transform_point3(line.origin), direction);
        RayCast3d::from_ray(line, f32::MAX).aabb_intersection_at(&shoe)
    });
    met.min_by(f32::total_cmp)
}

/// What the mouse is on. In the armour view the label reads it off the steel.
pub(super) fn point(
    (sight, view): (Res<Sight>, Res<View>),
    mut cast: Cast,
    mut pointed: ResMut<Pointed>,
) {
    if *view != View::Armour {
        let thing = sight.0.and_then(|look| cast.first(look.line));
        pointed.set_if_neq(Pointed(thing));
    }
}

/// Open the card of what is clicked in the tank as it is drawn. A click past the tank leaves the open one.
fn pick(pick: On<Pick>, view: Res<View>, mut cast: Cast, mut open: ResMut<card::Open>) {
    if *view != View::Tank {
        return;
    }
    if let Some(thing) = cast.first(pick.0) {
        open.set_if_neq(card::Open::at(thing.spot.part));
    }
}

fn make_glow(mut materials: ResMut<Assets<StandardMaterial>>, mut commands: Commands) {
    let look = look::get();
    let glow = |tone| StandardMaterial {
        base_color: colour(tone, 1.0),
        unlit: true,
        alpha_mode: AlphaMode::Add,
        // Resolution: over the mesh it is drawn on, whose very triangles it repeats.
        depth_bias: 1.0,
        ..default()
    };
    let (pointed, open) = (glow(look.pointed.0), glow(look.open.0));
    let handles = [&pointed, &open].map(|glow| materials.add(glow.clone()));
    commands.insert_resource(Glow {
        pointed,
        open,
        handles,
    });
}

/// A mesh that lights another up, its child.
#[derive(Component)]
struct Lit;

/// Light up the thing at the mouse, and the part whose card is open.
fn light(
    (pointed, open, plane, glow): (Res<Pointed>, Res<card::Open>, Res<Plane>, Res<Glow>),
    drawn: Query<(
        Entity,
        &Drawn,
        Has<Cut>,
        &Mesh3d,
        Option<(&MeshTag, &Aabb, &MeshMaterial3d<BeltMaterial>)>,
    )>,
    lit: Query<Entity, With<Lit>>,
    (mut belts, mut plain): (ResMut<Assets<BeltMaterial>>, ResMut<Assets<CutMaterial>>),
    mut commands: Commands,
) {
    for lit in &lit {
        commands.entity(lit).despawn();
    }
    for (entity, drawn, is_cut, mesh, belt) in &drawn {
        let Some(thing) = &drawn.of else {
            continue;
        };
        let nth = if open.part() == Some(&thing.spot.part) {
            1
        } else if pointed.0.as_ref() == Some(thing) {
            0
        } else {
            continue;
        };
        let mut over = commands.spawn((
            Lit,
            mesh.clone(),
            Transform::IDENTITY,
            Visibility::Inherited,
            VisualScope::GLOW,
            ChildOf(entity),
        ));
        let (glowing, cut) = ([&glow.pointed, &glow.open][nth], plane.0.filter(|_| is_cut));
        let Some((tag, bounds, worn)) = belt else {
            match cut {
                Some(cut) => over.insert(MeshMaterial3d(plain.add(glowing.cut_by(cut)))),
                None => over.insert(MeshMaterial3d(glow.handles[nth].clone())),
            };
            continue;
        };
        let worn = belts.get(&worn.0).expect("a belt holds its material");
        let glowing = BeltMaterial {
            base: glowing.clone(),
            extension: worn.extension.clone(),
        };
        let glowing = match cut {
            Some(cut) => glowing.cut_by(cut),
            None => glowing,
        };
        let glowing = MeshMaterial3d(belts.add(glowing));
        over.insert((glowing, tag.clone(), *bounds, NoAutoAabb));
    }
}

/// The glow over each layout of a tank's meshes, of its inside's and of its belts, whole and cut.
fn show_specimens(
    add: On<Add<warm_up::Rig>>,
    glbs: warm_up::Glbs,
    (glow, terrain): (Res<Glow>, Res<TerrainShadow>),
    mut meshes: ResMut<Assets<Mesh>>,
    (mut belts, mut plain): (ResMut<Assets<BeltMaterial>>, ResMut<Assets<CutMaterial>>),
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    mut commands: Commands,
) {
    let group = warm_up::group(&mut commands, add.entity, VisualScope::WORLD_EFFECT);
    let inside = meshes.add(super::inside::layout());
    let cut = plain.add(glow.pointed.cut_by(TankCut::SPECIMEN));
    for mesh in glbs.tank_layouts(&meshes).iter().chain([&inside]) {
        warm_up::show(&mut commands, group, mesh, &glow.handles[0]);
        warm_up::show(&mut commands, group, mesh, &cut);
    }
    for (shoe, _) in glbs.shoes(&meshes) {
        let (belt, table) = belt_draw::specimen(&shoe, &mut buffers);
        let belt = meshes.add(belt);
        let glowing = belt_draw::belt_material(&glow.pointed, table, &terrain);
        let cut = glowing.cut_by(TankCut::SPECIMEN);
        for glowing in [glowing, cut] {
            warm_up::show(&mut commands, group, &belt, &belts.add(glowing));
        }
    }
}

/// The name at the mouse.
#[derive(Component)]
struct Tip;

/// What stands under the name.
#[derive(Component)]
struct TipLine;

/// The name of what the mouse is on, beside it, and the armour's label. The last of the screen's children, so
/// that they lie over the rest.
pub(crate) fn tip(screen: &mut ChildSpawnerCommands, fonts: &UiFonts) {
    armour::label(screen, fonts);
    let look = &look::get().tip;
    let padding = look.padding_px.0.0;
    screen
        .spawn((
            Tip,
            Pickable::IGNORE,
            Visibility::Hidden,
            Node {
                position_type: PositionType::Absolute,
                left: Val::ZERO,
                top: Val::ZERO,
                max_width: Val::Px(look.widest_px.0.0),
                padding: UiRect::axes(Val::Px(padding.x), Val::Px(padding.y)),
                ..default()
            },
            BackgroundColor(colour(look::get().ground.0, look.ground_share.0.0)),
        ))
        .with_child((
            Pickable::IGNORE,
            Text::default(),
            font(&fonts.hud, look.name_px.0.0),
            TextColor(TEXT),
            children![(
                TipLine,
                TextSpan::default(),
                font(&fonts.body, look.line_px.0.0),
                TextColor(colour(look::get().quiet.0, 1.0)),
            )],
        ));
}

/// Write the name of what is pointed at, and under it what the view has to tell of it.
fn name(
    (pointed, view): (Res<Pointed>, Res<View>),
    tanks: Query<&Kind, With<Viewed>>,
    (shells, damage): (Racks, Res<Models>),
    tips: Query<&Children, With<Tip>>,
    mut names: Query<&mut Text>,
    mut lines: Query<&mut TextSpan, With<TipLine>>,
) {
    let (Some(thing), Some(kind)) = (&pointed.0, tanks.iter().next()) else {
        return; // The name is away.
    };
    let shell = thing.shell.and_then(|place| shells.shell(kind, place));
    let (said, line) = match (shell, &kind.sheet().main_gun().feed) {
        (Some((shell, group)), Feed::Shells { stowage, racks, .. }) => {
            let name = (RoundRegistry::shipped().name(&stowage[shell].round))
                .expect("the sheet's gate resolves every stowed round");
            let line = if *view == View::Damage {
                damage.shell(racks, group, shells.lying(kind, group))
            } else {
                format!(
                    "{:.1} s to load from here",
                    racks.groups()[group].load.secs()
                )
            };
            (name, Some(line))
        }
        _ => {
            let line = (thing.volume.as_ref()).map(|node| damage.component(kind, node));
            (&*kind.words().part(&thing.spot.part).name, line)
        }
    };
    let line = line.map_or_else(String::new, |line| format!("\n{line}"));
    for tip in &tips {
        for &child in tip {
            if let Ok(mut text) = names.get_mut(child) {
                text.set_if_neq(Text::new(said));
            }
        }
    }
    for mut span in &mut lines {
        if span.0 != line {
            span.0.clone_from(&line);
        }
    }
}

/// The name beside the mouse and what stands under it; `None` while it is away.
#[cfg(test)]
pub(crate) fn told(world: &mut World) -> Option<(String, String)> {
    let mut tips = world.query_filtered::<(&Children, &Visibility), With<Tip>>();
    let (tip, _) = (tips.iter(world)).find(|(_, there)| **there != Visibility::Hidden)?;
    let name = world.get::<Text>(tip[0]).expect("it holds its name");
    let name = name.0.clone();
    let mut lines = world.query_filtered::<&TextSpan, With<TipLine>>();
    let line = lines.iter(world).next().expect("its name has a line");
    Some((name, line.trim().to_owned()))
}

/// Keep the name beside the mouse. Armour has its label there.
fn follow(
    (sight, pointed, view): (Res<Sight>, Res<Pointed>, Res<View>),
    ui_scale: Res<UiScale>,
    mut tips: Query<
        (
            &ComputedNode,
            &ComputedUiRenderTargetInfo,
            &mut UiTransform,
            &mut Visibility,
        ),
        With<Tip>,
    >,
    mut on_the_left: Local<bool>,
) {
    let look = &look::get().tip;
    let mouse = sight
        .0
        .filter(|_| pointed.0.is_some() && *view != View::Armour)
        .map(|look| look.mouse);
    for (tip, screen, mut place, mut visibility) in &mut tips {
        let Some(mouse) = mouse else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        let scale = screen.scale_factor();
        let beside = Beside {
            mouse: mouse / ui_scale.0,
            size: tip.size() / scale,
            free: screen.physical_size().as_vec2() / scale,
            off: look.off_mouse_px.0.0,
            edge: look.edge_px.0.0,
            steady: 0.0,
        };
        // On whole pixels, so that its letters stay sharp.
        let at = (beside.stands(&mut on_the_left) * scale).round() / scale;
        place.set_if_neq(UiTransform::from_translation(Val2::px(at.x, at.y)));
        visibility.set_if_neq(Visibility::Inherited);
    }
}

/// Where a label at the mouse finds its place, UI pixels.
pub(super) struct Beside {
    pub(super) mouse: Vec2,
    /// The label's own.
    pub(super) size: Vec2,
    /// The window's lower right corner, less what lies over it there.
    pub(super) free: Vec2,
    /// Between the mouse and the label.
    pub(super) off: Vec2,
    /// Kept from the window's edges.
    pub(super) edge: f32,
    /// How much room to spare on the right it wants, once on the left, before it goes back.
    pub(super) steady: f32,
}

impl Beside {
    /// The label's upper left corner: right of the mouse and under it; on the left where there is no room
    /// on the right, until there is some to spare, so that it does not jump back and forth; and over the
    /// mouse where there is none under it.
    pub(super) fn stands(&self, on_the_left: &mut bool) -> Vec2 {
        let (after, before) = (self.mouse + self.off, self.mouse - self.off - self.size);
        let spare = self.free - self.edge - self.size - after;
        if spare.x < 0.0 {
            *on_the_left = true;
        } else if before.x < self.edge || spare.x > self.steady {
            *on_the_left = false;
        }
        let x = if *on_the_left { before.x } else { after.x };
        let y = if spare.y < 0.0 {
            before.y.max(self.edge)
        } else {
            after.y
        };
        vec2(x, y)
    }
}
