//! The Gunner's glass: the sight as a frame draws it, the lens the optic's camera looks through,
//! and the plates and the surround drawn over the picture.
//!
//! The camera stands at the sight's lens on the drawn gun ([`DrawnSight`]), and its lens makes the
//! instrument's true field a circle over a share of the view's smaller side ([`lens_fov`]). On it
//! ride the instrument's plates ([`plates`]), each made once for a tank and a size of view
//! ([`fit_glass`]) and then only placed ([`place_glass`]).

use bevy::ecs::system::SystemParam;
use bevy::math::Mat3A;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::render::storage::ShaderBuffer;
use bevy::shader::ShaderRef;

use super::glyphs::Glyphs;
use super::instrument::{Divisions, Place, Reading, RingLook, Scale, ScaleTicks};
use super::plate::{self, Ink, Marks, PlateMaterial, PlateNode};
use super::{SightMode, look};
use crate::camera::OrbitCamera;
use crate::firecontrol::Ranging;
use crate::flow::{Flow, FlowScoped};
use crate::overlay::Overlay;
use crate::tank::{Controlled, GunnerView, Rig, TankViews, ViewNode, controlled_one};
use crate::view::PlayerView;
use crate::warm_up;

/// The controlled tank's sight where this frame draws it: on the smoothed gun, since the
/// simulation's steps with its ticks and would shake the picture.
#[derive(SystemParam)]
pub(crate) struct DrawnSight<'w, 's> {
    controlled: Query<'w, 's, (Entity, &'static Rig, Option<&'static TankViews>), With<Controlled>>,
    view_nodes: Query<'w, 's, &'static ViewNode>,
    poses: Query<'w, 's, &'static GlobalTransform>,
}

/// One frame's sight, in the world.
pub(crate) struct SightPose<'a> {
    pub(crate) tank: Entity,
    pub(crate) gunner: &'a GunnerView,
    pub(crate) hull: Isometry3d,
    /// The gun frame (`firecontrol::lay`).
    pub(crate) gun: Isometry3d,
    pub(crate) muzzle: Vec3,
}

impl DrawnSight<'_, '_> {
    /// `None` before spawn and between possessions, when no tank is controlled, and while a net
    /// client binds the tank's model: a drawn node's pose is zero then (MEASURED).
    pub(crate) fn pose(&self) -> Option<SightPose<'_>> {
        let (tank, rig, views) = controlled_one(self.controlled.single())?;
        let drawn = |node| {
            let node = ViewNode::resolve(self.view_nodes.get(node).ok(), node);
            let pose = (self.poses.get(node))
                .expect("a controlled rig's nodes have their poses, bound to a view or not");
            (pose.affine().matrix3 != Mat3A::ZERO).then(|| pose.to_isometry())
        };
        let (gun, muzzle) = (drawn(rig.gun)?, drawn(rig.muzzle)?);
        let hull = (self.poses.get(rig.hull)).expect("a controlled rig's hull has its pose");
        Some(SightPose {
            tank,
            gunner: &views
                .expect("a controlled tank carries its spawn-built TankViews")
                .gunner,
            hull: hull.to_isometry(),
            gun,
            muzzle: muzzle.translation.into(),
        })
    }
}

impl SightPose<'_> {
    pub(crate) fn lens(&self) -> Vec3 {
        self.gun * self.gunner.sight.lens()
    }

    /// The line the mark lies on, with the range set at `range_m`.
    pub(super) fn mark(&self, range_m: f32) -> Ray3d {
        let line = (self.gunner.sight).line(self.gunner.superelevation(range_m));
        Ray3d::new(self.lens(), self.gun.rotation * line)
    }
}

/// The vertical field of a camera over whose view, `aspect` times as wide as high, a glass of the
/// true field `field` spans its share of the smaller side (radians).
pub(crate) fn lens_fov(field: f32, aspect: f32) -> f32 {
    let span = look::get().optic_span_fraction.0 * aspect.min(1.0);
    2.0 * ((field / 2.0).tan() / span).atan()
}

/// A glass as one size of view draws it, in physical pixels.
#[derive(Clone, Copy, Debug)]
struct Fit {
    radius: f32,
    /// From the centre to a line one unit of tangent off the axis.
    focal: f32,
}

/// The glass's radius in a view of this size, in the size's unit.
pub(crate) fn radius(viewport: Vec2) -> f32 {
    look::get().optic_span_fraction.0 / 2.0 * viewport.min_element()
}

impl Fit {
    fn of(field: f32, viewport: Vec2) -> Self {
        let radius = radius(viewport);
        Self {
            radius,
            focal: radius / (field / 2.0).tan(),
        }
    }

    /// How far off the centre a line `angle` radians off the axis stands.
    fn off(self, angle: f32) -> f32 {
        self.focal * angle.tan()
    }
}

/// What a plate moves with.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Ride {
    /// Fixed on the glass: its origin is the glass's centre.
    Glass,
    /// Its origin is the mark.
    Mark,
    /// About the glass's centre, clockwise by this many radians for each metre of range set.
    Ring(f32),
}

/// Every plate of `gunner`'s instrument.
fn plates(gunner: &GunnerView, fit: Fit) -> Vec<(Ride, Marks)> {
    let instrument = &*gunner.instrument;
    let mil = fit.off(instrument.mil());
    let on_glass = |(right, up): Place| Vec2::new(right, -up) * mil;

    let mut mark = Marks::default();
    for figure in &instrument.mark {
        for &place in &figure.at.0 {
            mark.shape(&figure.shape.0, on_glass(place), mil, 0.0);
        }
    }

    let mut plates = vec![(Ride::Mark, mark)];
    let divisions = instrument.divisions.0;
    match &instrument.reading {
        Reading::Thread {
            thread_above_centre_deg,
            ticks,
            main,
            coaxial,
        } => {
            let up = fit.off(thread_above_centre_deg.0.to_radians());
            let mut thread = Marks::default();
            thread.stroke(
                ticks.0.line_mil * mil,
                &[Vec2::new(-fit.radius, -up), Vec2::new(fit.radius, -up)],
            );
            plates.push((Ride::Glass, thread));
            let scales = [
                Some((main, &gunner.main)),
                coaxial.as_ref().zip(gunner.coaxial.as_ref()),
            ];
            for (scale, table) in scales.into_iter().flatten() {
                // With its range set, a tick stands on the thread.
                let above_mark = |range_m: f32| {
                    let superelevation = table.superelevation(range_m);
                    up - fit.off(gunner.sight.mark_above_axis(superelevation))
                };
                let marks = slide(scale, divisions, &ticks.0, mil, above_mark);
                plates.push((Ride::Mark, marks));
            }
        }
        Reading::Ring { end_m, ring } => {
            let (half, deep) = ring.0.index_mil;
            let mut index = Marks::default();
            index.triangle([
                Vec2::new(-half * mil, -fit.radius),
                Vec2::new(half * mil, -fit.radius),
                Vec2::new(0.0, deep * mil - fit.radius),
            ]);
            plates.push((Ride::Glass, index));
            plates.push(turning(&ring.0, divisions, end_m.0, mil));
        }
    }
    plates
}

/// One weapon's scale: ticks and numbers on the side away from the mark, `above_mark` pixels above
/// it for a range, and the scale's name under its zero.
fn slide(
    scale: &Scale,
    divisions: Divisions,
    ticks: &ScaleTicks,
    mil: f32,
    above_mark: impl Fn(f32) -> f32,
) -> Marks {
    let (right, line, digit) = (
        scale.right_mil.0 * mil,
        ticks.line_mil * mil,
        ticks.digit_mil * mil,
    );
    let outward = right.signum();
    // A number stands this clear of the one below it, middle to middle.
    let clear = (ticks.digit_mil + ticks.gap_mil / 2.0) * mil;
    let mut marks = Marks::default();
    let mut numbered = f32::NEG_INFINITY;
    for tick in 0..=(scale.end_m.0 / divisions.every_m) as u32 {
        let range_m = tick as f32 * divisions.every_m;
        let up = above_mark(range_m);
        let long = tick.is_multiple_of(divisions.numbered);
        let length = if long {
            ticks.long_mil
        } else {
            ticks.short_mil
        } * mil;
        let end = right + outward * length;
        marks.stroke(line, &[Vec2::new(right, -up), Vec2::new(end, -up)]);
        if long && tick > 0 && up - numbered >= clear {
            let number = hundreds(range_m);
            let half = Glyphs::shipped().width(&number) * digit / 2.0;
            let middle = end + outward * (ticks.gap_mil * mil + half);
            marks.text(&number, Vec2::new(middle, -up), digit, line, 0.0);
            numbered = up;
        }
    }
    let name = Vec2::new(right, ticks.name_below_mil * mil - above_mark(0.0));
    marks.text(&scale.name.0, name, digit, line, 0.0);
    marks
}

/// The ring, turned to range zero. A range stands counter-clockwise of the index by what the ring
/// turns clockwise when it is set; its number is upright there.
fn turning(ring: &RingLook, divisions: Divisions, end_m: f32, mil: f32) -> (Ride, Marks) {
    let turn_per_m = ring.turn_deg_per_km.to_radians() / 1000.0;
    let (line, digit) = (ring.line_mil * mil, ring.digit_mil * mil);
    let numbers_out = ring.numbers_out_mil * mil;
    let dots_out = ring.dots_out_mil * mil;
    let mut marks = Marks::on_ring(
        numbers_out - digit / 2.0 - line,
        (dots_out + ring.large_radius_mil * mil).max(numbers_out + digit),
    );
    for dot in 0..=(end_m / divisions.every_m) as u32 {
        let range_m = dot as f32 * divisions.every_m;
        let turned = -range_m * turn_per_m;
        let outward = Rot2::radians(turned) * Vec2::NEG_Y;
        let radius = if dot.is_multiple_of(ring.large) {
            ring.large_radius_mil
        } else {
            ring.small_radius_mil
        };
        marks.stroke(2.0 * radius * mil, &[outward * dots_out]);
        if dot.is_multiple_of(divisions.numbered) {
            marks.text(
                &hundreds(range_m),
                outward * numbers_out,
                digit,
                line,
                turned,
            );
        }
    }
    (Ride::Ring(turn_per_m), marks)
}

/// A range as the scales write it. The instruments' gate keeps numbers on whole hundreds.
fn hundreds(range_m: f32) -> String {
    ((range_m / 100.0).round() as u32).to_string()
}

/// The uniform block `assets/shaders/optic_mask.wesl` reads (lane map in the shader).
#[derive(ShaderType, Clone, Copy, Debug)]
struct OpticMaskParams {
    /// xy: the glass centre in node UV. z: its radius, w: how deep its edge blurs, both as
    /// fractions of the node's HEIGHT.
    glass: Vec4,
    /// What lies outside the glass, linear RGBA.
    surround: Vec4,
}

/// Everything outside the glass, drawn over the plates, so that they end at its edge.
#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub(super) struct OpticMaskMaterial {
    #[uniform(0)]
    params: OpticMaskParams,
}

impl UiMaterial for OpticMaskMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/optic_mask.wesl".into()
    }
}

/// The surround before a frame places its glass.
fn unplaced_mask() -> OpticMaskMaterial {
    OpticMaskMaterial {
        params: OpticMaskParams {
            glass: Vec4::ZERO,
            surround: Vec4::from_array(look::get().optic_surround_linear_rgba.0),
        },
    }
}

/// The glass on the screen: the plates, and the surround over them. Hidden outside the optic.
#[derive(Component)]
pub(super) struct Glass {
    /// What its plates were made for.
    made_for: Option<MadeFor>,
}

/// The surround's node.
#[derive(Component)]
pub(super) struct Surround;

/// What one set of plates over the view is made for.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct MadeFor {
    tank: Entity,
    pub(super) viewport: UVec2,
    /// Physical pixels to a UI pixel.
    pub(super) ui_scale: f32,
}

/// The tank and the view the plates over it are to fit.
#[derive(SystemParam)]
pub(super) struct PlatesFor<'w, 's> {
    controlled: Query<'w, 's, (Entity, Option<&'static TankViews>), With<Controlled>>,
    camera: Query<'w, 's, &'static Camera, With<PlayerView>>,
}

impl PlatesFor<'_, '_> {
    /// `None` without a tank, before spawn and between possessions, and without a size, before the
    /// camera's first frame and in a minimised window. `target` is the plates' root's.
    pub(super) fn view(
        &self,
        target: &ComputedUiRenderTargetInfo,
    ) -> Option<(MadeFor, &GunnerView)> {
        let camera = self
            .camera
            .single()
            .expect("the client constructs exactly one player camera before entering a match");
        let viewport = camera
            .physical_viewport_size()
            .filter(|viewport| viewport.min_element() > 0)?;
        let (tank, views) = controlled_one(self.controlled.single())?;
        let views = views.expect("a controlled tank carries its spawn-built TankViews");
        let made_for = MadeFor {
            tank,
            viewport,
            ui_scale: target.scale_factor(),
        };
        Some((made_for, &views.gunner))
    }
}

#[derive(Component)]
pub(super) struct GlassPlate(Ride);

pub(super) fn plugin(app: &mut App) {
    app.add_plugins((
        UiMaterialPlugin::<OpticMaskMaterial>::default(),
        UiMaterialPlugin::<PlateMaterial>::default(),
    ))
    .add_observer(show_specimens);
}

/// A plate's and the surround's specimens for the warm-up: one pixel each, just off the screen. A
/// node is laid out only under UI nodes or as a root, so they fall with the rig rather than
/// hanging under it.
fn show_specimens(
    _: On<Add<warm_up::Rig>>,
    mut commands: Commands,
    mut masks: ResMut<Assets<OpticMaskMaterial>>,
    mut plates: ResMut<Assets<PlateMaterial>>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
) {
    let node = || {
        let node = Node {
            position_type: PositionType::Absolute,
            left: Val::Px(-1.0),
            width: Val::Px(1.0),
            height: Val::Px(1.0),
            ..default()
        };
        (warm_up::FallsWithRig, node)
    };
    commands.spawn((node(), MaterialNode(masks.add(unplaced_mask()))));
    commands.spawn((
        node(),
        MaterialNode(plates.add(plate::specimen(&mut buffers))),
    ));
}

pub(super) fn spawn_glass(mut commands: Commands, mut masks: ResMut<Assets<OpticMaskMaterial>>) {
    let whole_view = || Node {
        position_type: PositionType::Absolute,
        width: Val::Percent(100.0),
        height: Val::Percent(100.0),
        ..default()
    };
    commands
        .spawn((
            FlowScoped(Flow::InMatch),
            Glass { made_for: None },
            whole_view(),
            GlobalZIndex(Overlay::SIGHT_FURNITURE_Z),
            Visibility::Hidden,
        ))
        .with_children(|glass| {
            glass.spawn((
                Surround,
                MaterialNode(masks.add(unplaced_mask())),
                whole_view(),
                ZIndex(1),
            ));
        });
}

/// Make the plates of the controlled tank's instrument, when the tank or the view's size changes.
/// In third person too, so that the first frame in the optic has them.
pub(super) fn fit_glass(
    plates_for: PlatesFor,
    mut glass: Query<(Entity, &mut Glass, &ComputedUiRenderTargetInfo)>,
    old: Query<Entity, With<GlassPlate>>,
    mut commands: Commands,
    mut materials: ResMut<Assets<PlateMaterial>>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
) {
    let (root, mut glass, target) = glass
        .single_mut()
        .expect("entering a match spawns exactly one glass");
    let wanted = plates_for.view(target);
    let made_for = wanted.map(|(made_for, _)| made_for);
    if glass.made_for == made_for {
        return;
    }
    glass.made_for = made_for;
    for plate in &old {
        commands.entity(plate).despawn();
    }
    let Some((made_for, gunner)) = wanted else {
        return;
    };
    let fit = Fit::of(gunner.instrument.field(), made_for.viewport.as_vec2());
    let ink = Ink {
        colour: look::get().marks(),
        outline: None,
        rim: None,
    };
    for (ride, marks) in plates(gunner, fit) {
        let plate = marks
            .cut(ink, &mut buffers)
            .node(made_for.ui_scale, &mut materials);
        commands.spawn((ChildOf(root), GlassPlate(ride), plate));
    }
}

/// The optic's picture on the screen: where the drawn sight's lines fall in it.
#[derive(SystemParam)]
pub(crate) struct OnScreen<'w, 's> {
    mode: Res<'w, SightMode>,
    ranging: Res<'w, Ranging>,
    sight: DrawnSight<'w, 's>,
    camera: Query<'w, 's, (&'static Camera, &'static GlobalTransform), With<PlayerView>>,
    orbit: Query<'w, 's, &'static OrbitCamera, With<PlayerView>>,
}

/// One frame's picture, in physical pixels.
pub(super) struct Picture<'a> {
    pub(super) sight: SightPose<'a>,
    centre: Vec2,
    pub(super) mark: Vec2,
    viewport: Vec2,
}

impl OnScreen<'_, '_> {
    pub(super) fn mode(&self) -> SightMode {
        *self.mode
    }

    /// The range set (m).
    pub(super) fn range_m(&self) -> f32 {
        self.ranging.range
    }

    /// The sight itself, in either view; `None` as [`DrawnSight::pose`].
    pub(super) fn sight(&self) -> Option<SightPose<'_>> {
        self.sight.pose()
    }

    /// The view's size in physical pixels; `None` before the camera's first frame.
    pub(super) fn view(&self) -> Option<Vec2> {
        let (camera, _) = self.camera();
        camera.physical_viewport_size().map(|size| size.as_vec2())
    }

    /// `None` outside the optic, without a tank, and while the camera has no view.
    pub(super) fn picture(&self) -> Option<Picture<'_>> {
        if *self.mode != SightMode::Gunner {
            return None;
        }
        let sight = self.sight()?;
        let viewport = self.view()?;
        let line = &sight.gunner.sight;
        let lens = sight.lens();
        // A line's direction decides alone where it falls, but `lens + direction` rounds on the
        // grid of `lens`. MEASURED: a metre along it, a kilometre from the origin, moves the centre
        // a fifth of a pixel. A step as long as `lens` holds the angle to one rounding anywhere.
        let step = lens.length().max(1.0);
        let fall = |direction: Dir3| self.project(lens + sight.gun.rotation * direction * step);
        Some(Picture {
            centre: fall(line.axis())?,
            mark: fall(line.line(sight.gunner.superelevation(self.ranging.range)))?,
            viewport,
            sight,
        })
    }

    /// The glass's centre and radius, in physical pixels; `None` as [`Self::picture`].
    pub(crate) fn rim(&self) -> Option<(Vec2, f32)> {
        self.picture()
            .map(|picture| (picture.centre, radius(picture.viewport)))
    }

    /// The line in third person on which the aim is picked, through the view's middle.
    pub(super) fn middle(&self) -> Ray3d {
        let (_, pose) = self.camera();
        let orbit = (self.orbit.single()).expect("the third-person view is the one orbit camera's");
        orbit.past_centre(Ray3d::new(pose.translation(), pose.forward()))
    }

    /// Where the view draws `point`, or `None` for one behind it.
    pub(super) fn project(&self, point: Vec3) -> Option<Vec2> {
        let (camera, pose) = self.camera();
        let to_physical = camera.target_scaling_factor()?;
        let place = camera.world_to_viewport(pose, point).ok()?;
        Some(place * to_physical)
    }

    /// The way from the view's middle to `point`, behind the camera too: a unit step on the screen.
    pub(super) fn way_to(&self, point: Vec3) -> Vec2 {
        let (_, pose) = self.camera();
        let from_eye = pose.affine().inverse().transform_point3(point);
        // Every way round is as short to a point straight behind.
        Vec2::new(from_eye.x, -from_eye.y).normalize_or(Vec2::Y)
    }

    fn camera(&self) -> (&Camera, &GlobalTransform) {
        self.camera
            .single()
            .expect("the client constructs exactly one player camera before entering a match")
    }
}

/// Put the plates and the surround where the drawn sight has them, or hide the glass.
pub(super) fn place_glass(
    on_screen: OnScreen,
    mut glass: Query<&mut Visibility, With<Glass>>,
    surround: Query<&MaterialNode<OpticMaskMaterial>, With<Surround>>,
    mut masks: ResMut<Assets<OpticMaskMaterial>>,
    mut plates: Query<(
        &GlassPlate,
        &PlateNode,
        &mut UiTransform,
        &ComputedUiRenderTargetInfo,
    )>,
) {
    let mut visibility = glass
        .single_mut()
        .expect("entering a match spawns exactly one glass");
    let Some(picture) = on_screen.picture() else {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    };
    visibility.set_if_neq(Visibility::Visible);

    for (GlassPlate(ride), node, mut transform, target) in &mut plates {
        let (at, turn) = match *ride {
            Ride::Glass => (picture.centre, 0.0),
            Ride::Mark => (picture.mark, 0.0),
            Ride::Ring(turn_per_m) => (picture.centre, turn_per_m * on_screen.ranging.range),
        };
        transform.set_if_neq(node.stand(at, turn, target.scale_factor()));
    }

    let radius = radius(picture.viewport) / picture.viewport.y;
    let (centre, edge) = (
        picture.centre / picture.viewport,
        radius * look::get().optic_feather_fraction.0,
    );
    let mask = surround
        .single()
        .expect("the glass is spawned with exactly one surround");
    let placed = Vec4::new(centre.x, centre.y, radius, edge);
    let mut mask = masks
        .get_mut(&mask.0)
        .expect("the surround's material is made with it");
    if mask.params.glass != placed {
        mask.params.glass = placed;
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::firecontrol::{RangeTable, lay::SightLine};
    use crate::sight::instrument::Instrument;

    /// The controlled tank's glass as laid out: shown, every plate's origin on the line it rides, a
    /// ring turned so that the dot of the range set stands straight above the glass's centre, and the
    /// surround's hole about that centre.
    pub(in crate::sight) fn assert_laid_out(
        world: &mut World,
        centre: Vec2,
        mark: Vec2,
        slack: f32,
        case: &str,
    ) {
        let shown = world
            .query_filtered::<&Visibility, With<Glass>>()
            .single(world)
            .unwrap();
        assert_eq!(*shown, Visibility::Visible, "{case}");

        let viewport = world
            .query_filtered::<&Camera, With<PlayerView>>()
            .single(world)
            .unwrap()
            .physical_viewport_size()
            .unwrap();
        let gunner = &world
            .query_filtered::<&TankViews, With<Controlled>>()
            .single(world)
            .unwrap()
            .gunner;
        let fit = Fit::of(gunner.instrument.field(), viewport.as_vec2());
        let drawn = plates(gunner, fit);
        let dot_set = world.resource::<Ranging>().range / gunner.instrument.divisions.0.every_m;
        let mut laid_out = 0;
        for (&GlassPlate(ride), node, at) in world
            .query::<(&GlassPlate, &PlateNode, &UiGlobalTransform)>()
            .iter(world)
        {
            let stands = |place: Vec2| node.laid_out(at, place);
            let want = if ride == Ride::Mark { mark } else { centre };
            let origin = stands(Vec2::ZERO);
            assert!(
                (origin - want).abs().max_element() <= slack,
                "{case}: a plate on {ride:?} stands at {origin}, not {want}"
            );
            if matches!(ride, Ride::Ring(_)) {
                let (_, ring) = drawn.iter().find(|(drawn, _)| *drawn == ride).unwrap();
                let mut dots = ring.strokes().filter(|(from, to)| from == to);
                let (dot, _) = dots.nth(dot_set as usize).unwrap();
                let read = stands(dot) - centre;
                assert!(
                    read.x.abs() <= slack && read.y < 0.0,
                    "{case}: the dot of the range set stands {read} off the glass's centre"
                );
            }
            laid_out += 1;
        }
        assert_eq!(laid_out, drawn.len(), "{case}: another instrument's plates");

        let (surround, node) = world
            .query_filtered::<(&MaterialNode<OpticMaskMaterial>, &ComputedNode), With<Surround>>()
            .single(world)
            .unwrap();
        let (masks, size) = (world.resource::<Assets<OpticMaskMaterial>>(), node.size());
        let hole = masks.get(&surround.0).unwrap().params.glass.xy() * size;
        assert!(
            (hole - centre).abs().max_element() <= slack,
            "{case}: the hole stands at {hole}, not {centre}"
        );
    }

    /// The camera's lens and the plates are worked out apart, so the glass's rim is the true field's
    /// edge only while both put it at the same share of the view, whichever side is the smaller.
    #[test]
    fn the_true_field_spans_its_share_of_the_smaller_side() {
        // Fixture: a field, and views wide, wider and upright.
        let field = 20_f32.to_radians();
        for view in [
            Vec2::new(1280.0, 720.0),
            Vec2::new(2560.0, 1080.0),
            Vec2::new(1080.0, 1920.0),
        ] {
            let focal = view.y / 2.0 / (lens_fov(field, view.x / view.y) / 2.0).tan();
            let radius = focal * (field / 2.0).tan();
            let span = look::get().optic_span_fraction.0;
            assert!((2.0 * radius / view.min_element() - span).abs() < 1e-5);
            let fit = Fit::of(field, view);
            assert!((fit.radius / radius - 1.0).abs() < 1e-5);
            assert!((fit.focal / focal - 1.0).abs() < 1e-5);
        }
    }

    /// The gunner reads the range off the glass: with it set, its tick stands on the thread, for each
    /// scale by its own weapon's fall. Mutants: a scale spaced evenly, or by the other weapon's fall;
    /// a scale that counts down.
    #[test]
    fn the_range_set_is_the_range_read() {
        // Fixture sight, view, and two rounds that fall apart.
        let sight = SightLine::new(
            Vec3::ZERO,
            Vec3::new(-0.4, 0.1, -0.2),
            Vec2::ZERO,
            1000.0,
            2_f32.to_radians(),
        );
        let main = RangeTable::test_rows(&[(0.0, 0.0), (1000.0, 0.01), (4000.0, 0.06)]);
        let coaxial = RangeTable::test_rows(&[(0.0, 0.0), (500.0, 0.01), (1500.0, 0.05)]);
        let fit = Fit::of(16_f32.to_radians(), Vec2::new(1280.0, 720.0));

        let mut gunner = GunnerView::test(sight, Instrument::threaded(), main.clone());
        gunner.coaxial = Some(coaxial.clone());
        let on_glass = plates(&gunner, fit);
        let [(Ride::Mark, _), (Ride::Glass, thread), scales @ ..] = &on_glass[..] else {
            panic!("the mark and the thread stand before the scales");
        };
        let thread = thread.strokes().next().unwrap().0.y;
        assert_eq!(scales.len(), 2);
        // One tick each 100 m, to 3,000 m and to 1,500 m.
        for ((ride, scale), (round, count)) in scales.iter().zip([(main, 31), (coaxial, 16)]) {
            assert_eq!(*ride, Ride::Mark);
            let foot = scale.strokes().next().unwrap().0.x;
            let ticks: Vec<f32> = scale
                .strokes()
                .filter(|(from, to)| from.x == foot && from.y == to.y)
                .map(|(from, _)| from.y)
                .collect();
            assert_eq!(ticks.len(), count);
            for (tick, y) in ticks.into_iter().enumerate() {
                let set = round.superelevation(tick as f32 * 100.0);
                let mark = -fit.off(sight.mark_above_axis(set));
                assert!((mark + y - thread).abs() < 1e-2, "tick {tick} of {count}");
            }
        }
    }
}
