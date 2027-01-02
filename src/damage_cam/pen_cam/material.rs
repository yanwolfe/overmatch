//! What the tank of a hit's picture is drawn in (`assets/shaders/pen_cam_body.wesl`): one material for every
//! body, in passes, each of which draws the bodies that [`Table`] gives it. So what a tank looks like, and where its
//! parts stand, is a table of numbers, written once a frame. The game's damage model, game state only.
//!
//! All passes lie among what is see-through, sorted by [`Pass::bias`], so that in the battlefield they come after the
//! world. A pixel's alpha says how much of the glass shows there: none of it in the world, all before the dark
//! room that [`Pass::Backing`] makes of it, next to nothing before something solid.

use bevy::asset::RenderAssetUsages;
use bevy::math::Affine3A;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, BlendComponent, BlendFactor, BlendOperation, BlendState, ColorWrites, Face,
    RenderPipelineDescriptor, SpecializedMeshPipelineError,
};
use bevy::render::storage::ShaderBuffer;
use bevy::shader::{ShaderDefVal, ShaderRef};

use super::form::ATTRIBUTE_SWELL;
use super::telling::Cut;
use crate::tank_viewer::{BodyShade, damage_tones, hit_look};
use crate::track::belt_draw::ATTRIBUTE_RECORD;

const SHADER: &str = "shaders/pen_cam_body.wesl";

/// One way over the bodies, in the order they are drawn in.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) enum Pass {
    /// In the battlefield alone: what is behind the tank goes dark, once however many plates lie there.
    Backing,
    /// What is no glass.
    Solid,
    /// What lies behind a cut as it is painted ([`super::form::painted`]), in a mesh that is no body of the table's.
    Painted,
    /// The dark line round a part that is out of action.
    Seam,
    /// The depth of the glass in the tank, then the nearest of it.
    StillVeil,
    StillGlass,
    /// The depth of the glass round it, then the nearest of it.
    TankVeil,
    TankGlass,
}

impl Pass {
    pub(super) const ALL: [Self; 8] = [
        Self::Backing,
        Self::Solid,
        Self::Painted,
        Self::Seam,
        Self::StillVeil,
        Self::StillGlass,
        Self::TankVeil,
        Self::TankGlass,
    ];

    /// Resolution: so much nearer than it is, in metres, it sorts among what is see-through, by steps greater than the
    /// middles of any two meshes of the stage lie apart. The light ([`super::light`]) lies at 0.
    fn bias(self) -> f32 {
        match self {
            Self::Backing => -16.0,
            Self::Solid | Self::Painted | Self::Seam => -8.0,
            Self::StillVeil => 8.0,
            Self::StillGlass => 16.0,
            Self::TankVeil => 24.0,
            Self::TankGlass => 32.0,
        }
    }
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
#[bind_group_data(Pass)]
pub(super) struct BodyMaterial {
    #[storage(0, read_only)]
    pub(super) table: Handle<ShaderBuffer>,
    pub(super) pass: Pass,
}

impl From<&BodyMaterial> for Pass {
    fn from(material: &BodyMaterial) -> Self {
        material.pass
    }
}

const KEEPS_ALPHA: BlendComponent = BlendComponent {
    src_factor: BlendFactor::Zero,
    dst_factor: BlendFactor::One,
    operation: BlendOperation::Add,
};

/// Glass adds its light as far as the alpha lets it.
const GLASS: BlendState = BlendState {
    color: BlendComponent {
        src_factor: BlendFactor::OneMinusDstAlpha,
        dst_factor: BlendFactor::One,
        operation: BlendOperation::Add,
    },
    alpha: KEEPS_ALPHA,
};

/// Of `keeps` in all channels over a pixel: times `keeps + (1 - alpha)`, which is `keeps` where the alpha is 1 and 1 where
/// it is `keeps`, as this leaves it.
const ONCE: BlendState = BlendState {
    color: BlendComponent {
        src_factor: BlendFactor::Dst,
        dst_factor: BlendFactor::OneMinusDstAlpha,
        operation: BlendOperation::Add,
    },
    alpha: BlendComponent {
        src_factor: BlendFactor::One,
        dst_factor: BlendFactor::One,
        operation: BlendOperation::Min,
    },
};

impl Material for BodyMaterial {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }

    fn depth_bias(&self) -> f32 {
        self.pass.bias()
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        let pass = key.bind_group_data;
        let (place, normal) = (
            Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
            Mesh::ATTRIBUTE_NORMAL.at_shader_location(1),
        );
        descriptor.vertex.buffers = vec![if pass == Pass::Painted {
            let colour = Mesh::ATTRIBUTE_COLOR.at_shader_location(2);
            layout.0.get_layout(&[place, normal, colour])?
        } else {
            let swell = ATTRIBUTE_SWELL.at_shader_location(2);
            let body = ATTRIBUTE_RECORD.at_shader_location(3);
            layout.0.get_layout(&[place, normal, swell, body])?
        }];
        let defs = [
            ShaderDefVal::UInt("PASS".into(), pass as u32),
            ShaderDefVal::Bool("PAINTED".into(), pass == Pass::Painted),
        ];
        descriptor.vertex.shader_defs.extend(defs.clone());
        // Only the back of a swollen body shows round it.
        descriptor.primitive.cull_mode = (pass == Pass::Seam).then_some(Face::Front);
        let depth = descriptor.depth_stencil.as_mut();
        depth.expect("a view has its depth").depth_write_enabled = Some(match pass {
            Pass::Solid | Pass::Painted | Pass::Seam | Pass::StillVeil | Pass::TankVeil => true,
            Pass::Backing | Pass::StillGlass | Pass::TankGlass => false,
        });
        let fragment = (descriptor.fragment.as_mut()).expect("a mesh has a fragment stage");
        fragment.shader_defs.extend(defs);
        for target in &mut fragment.targets {
            let target = target.as_mut().expect("a view has its colour");
            match pass {
                Pass::Backing => target.blend = Some(ONCE),
                Pass::Solid | Pass::Painted | Pass::Seam => target.blend = None,
                Pass::StillVeil | Pass::TankVeil => target.write_mask = ColorWrites::empty(),
                Pass::StillGlass | Pass::TankGlass => target.blend = Some(GLASS),
            }
        }
        Ok(())
    }
}

/// How one body is drawn. The shader reads the order of these.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Drawn {
    Gone,
    Paint(Vec3),
    /// A still shape behind a cut, which goes through it where it `is_cut`.
    Quiet {
        colour: Vec3,
        is_cut: bool,
    },
    /// Solid, lit up by `pop`, with a light `rim` and a dark seam round it, px.
    Part {
        colour: Vec3,
        pop: f32,
        rim: f32,
        seam: f32,
    },
    /// Glass in the tank, and the tank's own.
    Still(Glazing),
    Tank(Glazing),
    /// Of a cut; `holds` is that of the plate that held the round.
    Face {
        colour: Vec3,
        holds: bool,
    },
}

/// How much of what is behind it glass hides, seen square on and more at its edges.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Glazing {
    pub(super) colour: Vec3,
    pub(super) square_on: f32,
    pub(super) edges: f32,
}

impl Drawn {
    /// A body's two lanes behind its place.
    fn lanes(self) -> [Vec4; 2] {
        let glass = |glass: Glazing, mode| {
            let sides = vec4(glass.square_on, glass.edges, 0.0, mode);
            [glass.colour.extend(0.0), sides]
        };
        let plain = |colour: Vec3, mode| [colour.extend(0.0), Vec4::W * mode];
        match self {
            Self::Gone => [Vec4::ZERO; 2],
            Self::Paint(colour) => plain(colour, 1.0),
            Self::Quiet { colour, is_cut } => plain(colour, if is_cut { 2.0 } else { 3.0 }),
            Self::Part {
                colour,
                pop,
                rim,
                seam,
            } => [colour.extend(pop), vec4(rim, seam, 0.0, 4.0)],
            Self::Still(glazing) => glass(glazing, 5.0),
            Self::Tank(glazing) => glass(glazing, 6.0),
            Self::Face { colour, holds } => {
                [colour.extend(f32::from(u8::from(holds))), Vec4::W * 7.0]
            }
        }
    }
}

/// What holds for every body.
#[derive(Clone, Copy, Default, Debug)]
pub(super) struct Header {
    /// Of a tank that is cut, the plane now: its way out, and how far along it it lies.
    pub(super) cut: Option<Vec4>,
    /// Where a burst lights the tank, how far it reaches, and its light.
    pub(super) lamp: Vec4,
    pub(super) lamp_light: Vec3,
    /// Where the round stopped in a plate, the way it went, and the steel left before it (m).
    pub(super) stop: Vec3,
    pub(super) along: Vec3,
    pub(super) left: f32,
    /// The radius of the channel it left (m).
    pub(super) bore: f32,
    /// The colour of the steel that held it, and how much of it there is.
    pub(super) held: Vec4,
    /// The radius that colour has at least (m).
    pub(super) least_held: f32,
    /// How hot the channel's end is.
    pub(super) heat: f32,
    /// How much the paint steps back round a cut.
    pub(super) dims: f32,
    /// How much of its light what is behind the tank keeps: 0 in the corner, where there is nothing.
    pub(super) keeps: f32,
    /// A px of the picture as a share of its height.
    pub(super) pixel: f32,
}

/// Resolution: the channel's corners, as many as a round makes in the plates before one that holds it.
pub(super) const CORNERS: usize = 8;

/// The lanes before the bodies' own, and those of each body.
const HEADER: usize = 9 + BodyShade::LANES + CORNERS;
const BODY: usize = 5;

/// The table the stage's bodies are drawn from.
pub(super) struct Table(Vec<Vec4>);

impl Table {
    /// Of `header`, a channel through `corners`, and no body.
    pub(super) fn new(header: &Header, corners: &[Vec3], bodies: usize) -> Self {
        let Header { left, bore, .. } = *header;
        let corners = &corners[corners.len().saturating_sub(CORNERS)..];
        let tones = damage_tones();
        let solid = 1.0 - hit_look().tank.thin.0.0 * (1.0 - header.keeps);
        let mut lanes = vec![
            header.cut.unwrap_or_default(),
            header.lamp,
            header
                .lamp_light
                .extend(f32::from(u8::from(header.cut.is_some()))),
            header.stop.extend(left),
            header.along.extend(bore),
            header.held,
            vec4(
                header.heat,
                header.least_held,
                header.dims,
                corners.len() as f32,
            ),
            vec4(header.keeps, header.pixel, solid, tones.upright),
            tones.light_from.extend(tones.edges_narrow),
        ];
        lanes.extend(hit_look().bodies.lanes());
        lanes.extend(corners.iter().map(|corner| corner.extend(0.0)));
        lanes.resize(size(bodies), Vec4::ZERO);
        Self(lanes)
    }

    /// Draw body `number`, which stands at `stands` in the record's frame, so.
    pub(super) fn draw(&mut self, number: usize, stands: Affine3A, drawn: Drawn) {
        let rows = Mat4::from(stands).transpose();
        let [colour, sides] = drawn.lanes();
        let lanes = [rows.x_axis, rows.y_axis, rows.z_axis, colour, sides];
        self.0[HEADER + BODY * number..][..BODY].copy_from_slice(&lanes);
    }

    pub(super) fn lanes(&self) -> &[Vec4] {
        &self.0
    }
}

fn size(bodies: usize) -> usize {
    HEADER + BODY * bodies
}

/// An empty table of `bodies`, which is written in place.
pub(super) fn table(bodies: usize) -> ShaderBuffer {
    ShaderBuffer::new(vec![Vec4::ZERO; size(bodies)], RenderAssetUsages::default())
}

/// How many bodies the table of tanks of `most` has: a cut's faces among them.
pub(super) fn bodies(most: usize) -> usize {
    most + Cut::Struck as usize + 1
}
