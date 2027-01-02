//! The stage: the tank of a hit, drawn from its table ([`super::material`]), the round on its way and the light
//! round it ([`super::light`]), at the origin for the camera of the corner and of the page after the battle, or over the
//! struck tank in the battlefield for the kill cam's lesson. One set of entities serves every record: [`rebuild`] lays another
//! on them, and [`animate`] plays it. All of it stands in the record's frame. The game's damage model,
//! game state only.

use std::sync::LazyLock;

use bevy::camera::visibility::NoFrustumCulling;
use bevy::camera::{CameraOutputMode, ImageRenderTarget, RenderTarget};
use bevy::ecs::system::SystemParam;
use bevy::math::Affine3A;
use bevy::prelude::*;
use bevy::render::render_resource::{BlendComponent, BlendFactor, BlendOperation, BlendState};
use bevy::render::storage::ShaderBuffer;
use bevy::world_serialization::WorldAssetRoot;
use serde::Deserialize;

use super::bodies::Part;
use super::form::{self, Form, Forms};
use super::framing::Eye;
use super::light::{self, LightMaterial, Moment, Strokes};
use super::material::{self, BodyMaterial, Drawn, Glazing, Header, Pass, Table};
use super::plan::{Plan, Way};
use super::telling::{Cut, Look, Told};
use super::timeline::{Pace, clock, ease_enter, ease_standard, progress, verdict_color};
use super::{Corner, CornerRig, Exhibit, Exhibits, Knobs, Lit, Showing, Surface, WorldViewer};
use crate::checked::{Finite, Positive};
use crate::kind::Kind;
use crate::provenance::{Sourced, from_shipped_str};
use crate::render_policy::{CameraProfile, LightProfile, VisualScope};
use crate::tank_viewer::{damage_tones, glass_light, hit_look, light};

/// The camera of the corner and of the page.
#[derive(Component)]
pub struct StageCamera;

/// What the round's model on the stage hangs from ([`Moment::stand_round`]).
#[derive(Component)]
pub(super) struct StageShell;

/// The stage's root, in the record's frame, and what it stands for now.
#[derive(Component)]
pub(super) struct Stage {
    bodies: Handle<ShaderBuffer>,
    light: Handle<ShaderBuffer>,
    /// The record laid on it, by the turn that shows it.
    shown: Option<(usize, usize)>,
    /// The model the round wears, by its path.
    round: Option<&'static str>,
}

/// What a pass over the bodies draws.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
enum Half {
    Outside,
    Inside,
    /// What a cut leaves.
    Faces,
    /// What lies behind it as it is painted.
    Painted,
}

/// Every pass over every half that has a body for it.
const PASSES: [(Pass, Half); 11] = [
    (Pass::Backing, Half::Outside),
    (Pass::Backing, Half::Inside),
    (Pass::Solid, Half::Outside),
    (Pass::Solid, Half::Inside),
    (Pass::Solid, Half::Faces),
    (Pass::Painted, Half::Painted),
    (Pass::Seam, Half::Inside),
    (Pass::StillVeil, Half::Inside),
    (Pass::StillGlass, Half::Inside),
    (Pass::TankVeil, Half::Outside),
    (Pass::TankGlass, Half::Outside),
];

/// On an entity of the stage that draws one of [`PASSES`].
#[derive(Component, Clone, Copy)]
pub(super) struct Drawer(Pass, Half);

impl Drawer {
    /// Whether a record told `way` has anything for it on `surface`.
    fn is_for(self, way: Way, surface: Surface) -> bool {
        let Self(pass, half) = self;
        match (way, pass) {
            (_, Pass::Painted) => way.is_cut(),
            (Way::Glass { is_cut: false }, Pass::Backing) => matches!(surface, Surface::World(_)),
            (Way::Glass { is_cut: false }, Pass::Solid) => half == Half::Inside,
            (Way::Glass { is_cut: false }, _) | (Way::Glass { .. }, Pass::Seam) => true,
            (_, Pass::Solid) => way.is_cut() || half != Half::Faces,
            _ => false,
        }
    }
}

/// What lights the round in the corner: `assets/ui/pen_cam.ron`, whose text says how.
static STAGE_LIGHT: LazyLock<StageLight> = LazyLock::new(|| {
    let text = include_str!("../../../assets/ui/pen_cam.ron");
    from_shipped_str("assets/ui/pen_cam.ron", text).unwrap_or_else(|error| panic!("{error}"))
});

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StageLight {
    fill_cd_m2: Sourced<Positive>,
    lamps: Vec<Lamp>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Lamp {
    lux: Sourced<Positive>,
    elevation_deg: Sourced<Finite>,
    azimuth_deg: Sourced<Finite>,
}

/// The corner's image is opaque: the interface lays it by its alpha, in which the glass keeps a tally of its own
/// ([`super::material`]).
const OPAQUE: BlendState = BlendState {
    color: BlendComponent::REPLACE,
    alpha: BlendComponent {
        src_factor: BlendFactor::Zero,
        dst_factor: BlendFactor::One,
        operation: BlendOperation::Add,
    },
};

/// The camera of the corner, or of the warm-up's specimens, into `image`.
pub(super) fn inset_camera(image: Handle<Image>, is_active: bool) -> impl Bundle {
    (
        Camera3d::default(),
        Camera {
            order: -1,
            is_active,
            clear_color: ClearColorConfig::Custom(Color::NONE),
            output_mode: CameraOutputMode::Write {
                blend_state: Some(OPAQUE),
                clear_color: ClearColorConfig::Custom(Color::BLACK),
            },
            ..default()
        },
        RenderTarget::Image(ImageRenderTarget::from(image)),
        Projection::Perspective(PerspectiveProjection::default()),
        CameraProfile::PenCamInset,
        AmbientLight {
            brightness: STAGE_LIGHT.fill_cd_m2.0.0,
            ..default()
        },
        crate::render_scale::NativeResolution,
    )
}

/// The stores the stage is built from.
#[derive(SystemParam)]
pub(crate) struct Workshop<'w> {
    images: ResMut<'w, Assets<Image>>,
    meshes: ResMut<'w, Assets<Mesh>>,
    materials: ResMut<'w, Assets<BodyMaterial>>,
    lights: ResMut<'w, Assets<LightMaterial>>,
    buffers: ResMut<'w, Assets<ShaderBuffer>>,
    forms: Res<'w, Forms>,
}

impl Workshop<'_> {
    /// A table of bodies, and a material over it for each pass.
    pub(super) fn bodies(
        &mut self,
    ) -> (
        Handle<ShaderBuffer>,
        impl Fn(Pass) -> Handle<BodyMaterial> + use<>,
    ) {
        let table = self
            .buffers
            .add(material::table(material::bodies(self.forms.most)));
        let materials = Pass::ALL.map(|pass| {
            let table = table.clone();
            (pass, self.materials.add(BodyMaterial { table, pass }))
        });
        let of = move |pass| {
            let (_, material) = (materials.iter().find(|(of, _)| *of == pass))
                .expect("`Pass::ALL` holds every pass");
            material.clone()
        };
        (table, of)
    }

    /// A table of strokes, and the mesh and the material that draw it.
    pub(super) fn strokes(
        &mut self,
    ) -> (Handle<ShaderBuffer>, Handle<Mesh>, Handle<LightMaterial>) {
        light::drawing(&mut self.meshes, &mut self.lights, &mut self.buffers)
    }

    /// The same, as the entity that draws it on `scope`.
    pub(super) fn light(
        &mut self,
        scope: VisualScope,
    ) -> (Handle<ShaderBuffer>, impl Bundle + use<>) {
        let (table, mesh, material) = self.strokes();
        let drawn = (
            Name::new("Hit's light"),
            Mesh3d(mesh),
            MeshMaterial3d(material),
            Transform::IDENTITY,
            NoFrustumCulling,
            scope,
        );
        (table, drawn)
    }

    pub(super) fn images(&mut self) -> &mut Assets<Image> {
        &mut self.images
    }

    pub(super) fn meshes(&mut self) -> &mut Assets<Mesh> {
        &mut self.meshes
    }
}

/// Spawn the stage, empty and hidden, its camera, asleep until the corner's layout gives it an image, and the lamps
/// that light the round for that camera alone.
pub(super) fn spawn(commands: &mut Commands, shop: &mut Workshop) {
    let image = super::hud::corner_image(shop.images(), UVec2::new(16, 10));
    commands.spawn((inset_camera(image, false), StageCamera, CornerRig));
    for lamp in &STAGE_LIGHT.lamps {
        let toward = crate::sky::toward_light(lamp.elevation_deg.0.0, lamp.azimuth_deg.0.0);
        commands.spawn((
            DirectionalLight {
                illuminance: lamp.lux.0.0,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_translation(toward).looking_at(Vec3::ZERO, Vec3::Y),
            LightProfile::PenCamKey,
            CornerRig,
        ));
    }
    let scope = VisualScope::PEN_CAM_STAGE;
    let (bodies, material) = shop.bodies();
    let (strokes, strokes_drawn) = shop.light(scope);
    let root = commands.spawn((
        Name::new("Hit's stage"),
        Stage {
            bodies,
            light: strokes,
            shown: None,
            round: None,
        },
        Transform::IDENTITY,
        Visibility::Hidden,
        CornerRig,
    ));
    let root = root.id();
    for (pass, half) in PASSES {
        commands.spawn((
            Drawer(pass, half),
            MeshMaterial3d(material(pass)),
            Transform::IDENTITY,
            Visibility::Hidden,
            NoFrustumCulling,
            scope,
            ChildOf(root),
        ));
    }
    commands.spawn((strokes_drawn, ChildOf(root)));
    let round = (
        Transform::IDENTITY,
        Visibility::Hidden,
        scope,
        ChildOf(root),
    );
    commands.spawn((StageShell, round));
}

const ONE: &str = "the corner's rig is spawned whole, with one of each";

/// The record on show, once it is told. `None` while nothing is, or the exhibits are withdrawn.
fn on_show<'a>(
    corner: &Corner,
    exhibits: &'a Exhibits,
) -> Option<(Showing, &'a Exhibit, &'a Told)> {
    let showing = corner.showing?;
    let exhibit = exhibits.0.get(showing.record)?;
    let told = exhibit.telling.told();
    Some((
        showing,
        exhibit,
        told.expect("a driver shows a record once it is told"),
    ))
}

/// Lay the record on show on the stage: its tank's meshes, the faces of its cut, the passes it needs and its round. The
/// stage's camera is awake while the corner or the page shows one, and only then: the lesson is seen by the
/// battlefield's.
pub(super) fn rebuild(
    (corner, exhibits): (Res<Corner>, Res<Exhibits>),
    mut stages: Query<(&mut Stage, &mut Transform, &mut Visibility)>,
    mut drawers: Query<(Entity, &Drawer, &mut Visibility), Without<Stage>>,
    (mut cameras, shells): (
        Query<&mut Camera, With<StageCamera>>,
        Query<Entity, With<StageShell>>,
    ),
    (forms, server): (Res<Forms>, Res<AssetServer>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
) {
    let (mut stage, mut stands, mut visibility) = stages.single_mut().expect(ONE);
    let shown = on_show(&corner, &exhibits);
    cameras.single_mut().expect(ONE).is_active =
        shown.is_some_and(|(showing, ..)| !matches!(showing.surface, Surface::World(_)));
    let Some((showing, exhibit, told)) = shown else {
        visibility.set_if_neq(Visibility::Hidden);
        stage.shown = None;
        return;
    };
    let key = (showing.turn, showing.record);
    if stage.shown == Some(key) {
        return;
    }
    stage.shown = Some(key);
    *stands = match showing.surface {
        Surface::Corner | Surface::Page(..) => Transform::IDENTITY,
        Surface::World(frame) => frame,
    };
    visibility.set_if_neq(Visibility::Visible);
    let Form { outside, inside } = forms.of(&exhibit.kind);
    let faces = told
        .cut
        .as_ref()
        .map(|cut| meshes.add(form::faces(cut.plane.out, &cut.faces, forms.most)));
    let painted = (told.painted.as_ref()).map(|painted| meshes.add(painted.clone()));
    for (entity, drawer, mut visibility) in &mut drawers {
        let mesh = match drawer.1 {
            Half::Outside => Some(outside),
            Half::Inside => Some(inside),
            Half::Faces => faces.as_ref(),
            Half::Painted => painted.as_ref(),
        };
        let mesh = mesh.filter(|_| drawer.is_for(exhibit.plan.way, showing.surface));
        visibility.set_if_neq(match mesh {
            Some(mesh) => {
                commands.entity(entity).insert(Mesh3d(mesh.clone()));
                Visibility::Inherited
            }
            None => Visibility::Hidden,
        });
    }
    if let Some(model) = exhibit.plan.body
        && stage.round != Some(model.near)
    {
        let scene = server.load(GltfAssetLabel::Scene(0).from_asset(model.near));
        commands
            .entity(shells.single().expect(ONE))
            .insert(WorldAssetRoot(scene));
        stage.round = Some(model.near);
    }
}

/// A px of a look in the corner's picture, and in one over the whole window, as shares of the height.
pub(super) fn pixel() -> (f32, f32) {
    let Vec2 {
        x: corner,
        y: window,
    } = hit_look().frame.height_in_px.0.0;
    (1.0 / corner, 1.0 / window)
}

/// How long a px, `pixel` of the height, is `far` metres before an eye whose field is `field` radians high (m).
fn px(far: f32, field: f32, pixel: f32) -> f32 {
    2.0 * far * (0.5 * field).tan() * pixel
}

/// How long a px of a picture over the battlefield is at `struck`, seen by its camera (m).
pub(super) fn px_in_battle((eye, lens): (&GlobalTransform, &Projection), struck: Vec3) -> f32 {
    let Projection::Perspective(lens) = lens else {
        panic!("the battlefield is seen in perspective");
    };
    px(eye.translation().distance(struck), lens.fov, pixel().1)
}

/// The cameras of the picture's surfaces.
#[derive(SystemParam)]
pub(super) struct Viewers<'w, 's> {
    corner: Query<
        'w,
        's,
        (&'static mut Transform, &'static mut Projection),
        (With<StageCamera>, Without<Stage>, Without<StageShell>),
    >,
    world: Query<
        'w,
        's,
        (&'static GlobalTransform, &'static Projection),
        (With<WorldViewer>, Without<StageCamera>),
    >,
}

impl Viewers<'_, '_> {
    /// Stand the corner's camera at `eye`.
    fn stand(&mut self, eye: &Eye) {
        /// Resolution: the near plane, in metres and of the way to what the eye looks at, before anything it sees.
        const NEAR: (f32, f32) = (0.02, 0.04);
        let (mut place, mut lens) = self.corner.single_mut().expect(ONE);
        *place = eye.pose();
        *lens = Projection::Perspective(PerspectiveProjection {
            fov: eye.field,
            near: NEAR.0.max(NEAR.1 * eye.far),
            ..default()
        });
    }
}

/// Play the record on show: the camera, the table of bodies, the light and the round as they are at its clock.
pub(super) fn animate(
    (corner, exhibits, knobs): (Res<Corner>, Res<Exhibits>, Res<Knobs>),
    stages: Query<&Stage>,
    forms: Res<Forms>,
    mut viewers: Viewers,
    mut rounds: Query<
        (&mut Transform, &mut Visibility),
        (With<StageShell>, Without<StageCamera>, Without<Stage>),
    >,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
) {
    let Some((showing, exhibit, told)) = on_show(&corner, &exhibits) else {
        return;
    };
    let stage = stages.single().expect(ONE);
    let (plan, pace, c) = (&*exhibit.plan, &exhibit.pace, showing.c);
    let push = if knobs.reduce_motion {
        1.0
    } else {
        Pace::push(c, plan.way)
    };
    let mut on_stage = |eye: Eye, pixel: f32| {
        viewers.stand(&eye);
        let far = (eye.pose().translation - plan.impact_point).dot(eye.toward);
        (pixel, px(far, eye.field, pixel))
    };
    let mut pointed = None;
    let (pixel, px) = match showing.surface {
        Surface::Corner => {
            let eye = eye(plan, told, pace, c, push, knobs.reduce_motion);
            on_stage(eye, pixel().0)
        }
        Surface::Page(eye, lit) => {
            pointed = lit;
            on_stage(eye, pixel().1)
        }
        Surface::World(frame) => match super::pending_viewer(viewers.world.single()) {
            Some(eye) => {
                let struck = frame.transform_point(plan.impact_point);
                (pixel().1, px_in_battle(eye, struck))
            }
            None => return, // It is not there yet.
        },
    };
    let moment = Moment {
        plan,
        traces: &told.traces,
        pace,
        c,
        px,
        lit: pointed,
    };
    let scene = Scene {
        kind: &exhibit.kind,
        told,
        moment: &moment,
        push,
    };
    let keeps = match showing.surface {
        Surface::Corner | Surface::Page(..) => 0.0,
        Surface::World(_) => damage_tones().keeps,
    };
    let table = scene.table(forms.most, keeps, pixel);
    write(&mut buffers, &stage.bodies, table.lanes());

    let mut strokes = Strokes::new(pixel);
    if !matches!(showing.surface, Surface::World(_)) {
        strokes.ground();
    }
    moment.draw(&mut strokes, told.eyes.lift);
    write(&mut buffers, &stage.light, &strokes.lanes());

    let (place, visibility) = rounds.single_mut().expect(ONE);
    moment.stand_round(place, visibility);
}

/// Where the corner looks from at `c`, `push` of the way to the hit.
fn eye(plan: &Plan, told: &Told, pace: &Pace, c: f32, push: f32, is_still: bool) -> Eye {
    let eye = told.eyes.whole.pushed(&told.eyes.close, push);
    if is_still || matches!(plan.way, Way::Cut { .. }) {
        return eye;
    }
    let drift = clock().drift_deg_per_s.0.0.to_radians();
    eye.turned(drift * (c - pace.hold).max(0.0))
}

/// Write `lanes` over the table at `handle`, in place.
pub(super) fn write(
    buffers: &mut Assets<ShaderBuffer>,
    handle: &Handle<ShaderBuffer>,
    lanes: &[Vec4],
) {
    let table = (buffers.get_mut(handle)).expect("whoever draws a table holds it");
    let held = table.into_inner().cast_slice_mut::<Vec4>();
    held.expect("a table is made of its lanes")
        .copy_from_slice(lanes);
}

/// How a told record's tank is drawn at a moment.
struct Scene<'a> {
    kind: &'a Kind,
    told: &'a Told,
    moment: &'a Moment<'a>,
    /// How near the eye is, 0 to 1.
    push: f32,
}

impl Scene<'_> {
    fn table(&self, most: usize, keeps: f32, pixel: f32) -> Table {
        let (header, channel) = self.header(keeps, pixel);
        let mut table = Table::new(&header, &channel, material::bodies(most));
        for (number, &(stands, look)) in self.told.bodies.iter().enumerate() {
            table.draw(number, stands, self.drawn(look));
        }
        let Some(cut) = &self.told.cut else {
            return table;
        };
        let look = &hit_look().tank;
        // They come in with the plane, and light up as it comes to its place.
        let off = self.cut_off();
        let light_up = 1.0 - (off / look.faces_from_m.0.0).min(1.0);
        for &(of, _) in &cut.faces {
            /// Resolution: where bodies of two kinds share a place, the later kind's face lies so far over the other.
            const STEP: f32 = 5e-4;
            let over = off + STEP * (1.0 + f32::from(of as u8));
            let stands = Affine3A::from_translation(cut.plane.out * over);
            let faces = &look.faces;
            let (colour, dim) = match of {
                Cut::Plain => (&faces.plain, faces.others_dim.0.0),
                Cut::Bare => (&faces.bare, faces.others_dim.0.0),
                Cut::Passed => (&faces.passed, faces.others_dim.0.0),
                Cut::Struck => (&faces.struck, 0.0),
            };
            let drawn = if light_up > 0.0 {
                Drawn::Face {
                    colour: light(colour.0) * (1.0 - dim) * light_up,
                    holds: of == Cut::Struck && self.is_held(),
                }
            } else {
                Drawn::Gone
            };
            table.draw(form::face_number(of, most) as usize, stands, drawn);
        }
        table
    }

    /// Whether the cut shows a round that a plate held.
    fn is_held(&self) -> bool {
        matches!(self.moment.plan.way, Way::Cut { .. })
    }

    /// How far before its place the plane of the cut is (m).
    fn cut_off(&self) -> f32 {
        (1.0 - self.push) * hit_look().tank.cut_from_m.0.0
    }

    /// What holds for every body, and the corners of the channel the round left in the steel.
    fn header(&self, keeps: f32, pixel: f32) -> (Header, Vec<Vec3>) {
        let (look, moment) = (&hit_look().tank, self.moment);
        let (plan, c) = (moment.plan, moment.c);
        let mut header = Header {
            keeps,
            pixel,
            bore: plan.calibre * look.channel_calibres.0.0,
            least_held: look.least_held_px.0.0 * moment.px,
            ..default()
        };
        if let Some((age, glow, at)) = moment.burst() {
            let look = &hit_look().burst;
            let glows = if plan.is_outside() {
                &look.lamp_glow_outside
            } else {
                &look.lamp_glow
            };
            let share = (1.0 - age).powi(2) * look.lamp_flash.0.0 + glow * glows.0.0;
            header.lamp = at.extend(look.lamp_reach_m.0.0);
            header.lamp_light = look.lamp.0.0 * share;
        }
        let Some(cut) = &self.told.cut else {
            return (header, Vec::new());
        };
        header.cut = Some(cut.plane.out.extend(cut.plane.at + self.cut_off()));
        (header.stop, header.along, header.left) = (cut.stop, cut.along, cut.left);
        header.dims = self.push * look.dims.0.0;
        let channel = match plan.way {
            Way::Cut { .. } | Way::Glass { .. } => self.channel(),
            Way::Bounce { .. } | Way::Angle { .. } | Way::Outside { .. } => Vec::new(),
        };
        if !self.is_held() {
            return (header, channel);
        }
        let line = &plan.line;
        let since = c - moment.pace.corner(line.time_at(line.length()));
        let Vec2 { x: after, y: over } = look.held_s.0.0;
        let tone = light_of(verdict_color(plan.verdict));
        header.held = tone.extend(ease_enter(progress(since, after, over)));
        if since > 0.0 {
            header.heat = (-since * look.channel_cools_per_s.0.0).exp();
        }
        (header, channel)
    }

    /// The corners of the round's way from the first plate it went into; none where it met no plate.
    fn channel(&self) -> Vec<Vec3> {
        let (plan, arc) = (self.moment.plan, self.moment.arc());
        let Some(first) = plan.crossings.first() else {
            return Vec::new();
        };
        let (line, first) = (&plan.line, first.entry_arc.min(arc));
        let between = (line.arc.iter()).filter(|&&at| at > first + 1e-4 && at < arc - 1e-4);
        let arcs = [first].into_iter().chain(between.copied()).chain([arc]);
        arcs.map(|arc| line.at(arc)).collect()
    }

    fn drawn(&self, look: Look) -> Drawn {
        let (tank, parts) = (&hit_look().tank, &hit_look().parts);
        let whole = |part: Part| light(*parts.whole.of(part.block()));
        let glass = |colour, square_on, edges| Glazing {
            colour,
            square_on,
            edges,
        };
        match look {
            Look::Gone | Look::Painted(_) => Drawn::Gone,
            Look::Paint { is_bare: true } => Drawn::Paint(light(tank.bare.1.0)),
            Look::Paint { is_bare: false } => {
                Drawn::Paint(self.kind.livery().paints()[0].coat.truncate())
            }
            Look::Quiet(part) => Drawn::Quiet {
                colour: light(*tank.quiet.of(part.block())),
                is_cut: part != Part::Crew,
            },
            Look::Hull { is_bare, is_struck } => Drawn::Tank(self.hull(is_bare, is_struck)),
            Look::Still(part) => {
                let still = &tank.still;
                Drawn::Still(glass(whole(part), still.square_on.0.0, still.edges.0.0))
            }
            Look::Struck {
                part,
                index,
                is_clear,
            } => {
                let turn = self.moment.pace.turns[index].expect("what lost HP turns");
                let since = self.moment.c - turn;
                if since < 0.0 {
                    return self.drawn(Look::Still(part));
                }
                let is_out = self.moment.plan.boxes[index].lost;
                let share = ease_standard(progress(since, 0.0, clock().fill_s.0.0));
                if is_clear {
                    let (still, clear) = (&tank.still, &tank.clear);
                    let square_on = still.square_on.0.0.lerp(clear.square_on.0.0, share);
                    let edges = still.edges.0.0.lerp(clear.edges.0.0, share);
                    return Drawn::Still(glass(whole(part), square_on, edges));
                }
                let (after, rim, pop, seam) = if is_out {
                    let rim = parts.out_rim.of(part.block()).0;
                    (&parts.out, rim, parts.out_pop.0.0, parts.seam_px.0.0)
                } else {
                    (&parts.reduced, parts.rim.0.0, parts.pop.0.0, 0.0)
                };
                let stays = if self.moment.lit == Some(Lit::Part(index)) {
                    parts.pointed_pop.0.0
                } else {
                    0.0
                };
                Drawn::Part {
                    colour: whole(part).lerp(light(*after.of(part.block())), share),
                    pop: (pop * (-since * parts.pop_fades_per_s.0.0).exp()).max(stays),
                    rim: rim * share,
                    seam: seam * share,
                }
            }
        }
    }

    /// The glass round it all; the plate the shot is about lights up at the contact.
    fn hull(&self, is_bare: bool, is_struck: bool) -> Glazing {
        let look = &hit_look().tank;
        let colour = glass_light(is_bare.then_some(&look.bare.0));
        if !is_struck {
            return Glazing {
                colour,
                square_on: look.hull.square_on.0.0,
                edges: look.hull.edges.0.0 - look.hull_near.0.0 * self.push,
            };
        }
        let since = (self.moment.c - self.moment.pace.contact).max(0.0);
        let lit = ease_enter(progress(since, 0.0, clock().verdict_s.0.0));
        let flash = look.struck_flash.0.0 * (-since * look.flash_fades_per_s.0.0).exp();
        let tone = light_of(verdict_color(self.moment.plan.verdict));
        Glazing {
            colour: colour.lerp(tone, look.struck_tone.0.0 * lit),
            square_on: look.struck.square_on.0.0 + lit * (look.struck_lit.0.0 + flash),
            edges: look.struck.edges.0.0,
        }
    }
}

fn light_of(colour: Color) -> Vec3 {
    colour.to_linear().to_vec3()
}

#[cfg(test)]
mod tests {
    use super::super::bodies;
    use super::super::plan::tests::Record;
    use super::super::telling::tests::{ON_PAGE, TOLD};
    use super::*;

    /// Whatever a picture shows of a tank has a pass that draws it, at every moment and on every surface, and glass over
    /// the battlefield the dark behind it. The player relies on it: a part without is missing from the picture, a gun's
    /// barrel over bright ground too. Mutant: a way without one of its passes, a half without its backing.
    #[test]
    fn every_body_shown_has_a_pass_that_draws_it() {
        let corner = TOLD.iter().map(|told| (told, false));
        for (
            (
                Record {
                    stem,
                    report,
                    plan,
                    kind,
                },
                told,
            ),
            stands,
        ) in corner.chain(ON_PAGE.iter().map(|told| (told, true)))
        {
            let (pace, moments) = if stands {
                (Pace::still(plan), vec![Pace::LONG_PAST])
            } else {
                let pace = Pace::of(plan);
                let moments = vec![0.0, pace.contact, pace.hold];
                (pace, moments)
            };
            let halves: Vec<Half> = (bodies::of(kind, &report.stance).iter())
                .map(|body| {
                    if form::is_outside(body) {
                        Half::Outside
                    } else {
                        Half::Inside
                    }
                })
                .collect();
            for c in moments {
                let moment = Moment {
                    plan,
                    traces: &told.traces,
                    pace: &pace,
                    c,
                    px: 0.001, // Fixture.
                    lit: None,
                };
                let scene = Scene {
                    kind,
                    told,
                    moment: &moment,
                    push: Pace::push(c, plan.way),
                };
                for (number, &(_, look)) in told.bodies.iter().enumerate() {
                    let pass = match scene.drawn(look) {
                        Drawn::Gone => continue,
                        Drawn::Still(_) => Pass::StillGlass,
                        Drawn::Tank(_) => Pass::TankGlass,
                        Drawn::Paint(_) | Drawn::Quiet { .. } | Drawn::Part { .. } => Pass::Solid,
                        Drawn::Face { .. } => unreachable!("a body is no face"),
                    };
                    let world = Surface::World(Transform::IDENTITY);
                    let is_glass = matches!(pass, Pass::StillGlass | Pass::TankGlass);
                    let page = Surface::Page(told.eyes.close, None);
                    let passes = [(pass, Surface::Corner), (pass, world), (pass, page)]
                        .into_iter()
                        .chain(is_glass.then_some((Pass::Backing, world)));
                    for (pass, surface) in passes {
                        let drawer = (pass, halves[number]);
                        let is_drawn = PASSES.contains(&drawer)
                            && Drawer(drawer.0, drawer.1).is_for(plan.way, surface);
                        assert!(is_drawn, "{stem}: {look:?} by {pass:?} on {surface:?}");
                    }
                }
            }
        }
    }

    /// The corner's eye comes nearer without a step back and stands at the hit's own place at the end, near from the start for
    /// a player who wants nothing to move. Mutant: an eye that jumps, or drifts for that player.
    #[test]
    fn the_eye_comes_nearer_and_stands() {
        for (Record { stem, plan, .. }, told) in &*TOLD {
            let pace = Pace::of(plan);
            let far = |tenth: u32| {
                let c = 0.1 * tenth as f32;
                eye(plan, told, &pace, c, Pace::push(c, plan.way), false).far
            };
            let run: Vec<f32> = (0..=(10.0 * pace.long) as u32).map(far).collect();
            assert!(
                run.windows(2).all(|pair| pair[1] <= pair[0] + 1e-3),
                "{stem}: {run:?}"
            );
            assert_eq!(run.last(), Some(&told.eyes.close.far), "{stem}");
            assert_eq!(
                eye(plan, told, &pace, pace.long, 1.0, true),
                told.eyes.close,
                "{stem}"
            );
        }
    }
}
