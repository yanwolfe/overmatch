//! Draws [`super::Blasts`]: the clouds are looked through into a picture smaller than the view, once
//! the solid scene stands (`scene_depth`), and that picture is laid over the scene as one item among
//! the see-through things, at the nearest cloud's distance. The shader is
//! `assets/shaders/blast_cloud.wesl`.

use bevy::camera::MainPassResolutionOverride;
use bevy::core_pipeline::core_3d::{
    CORE_3D_DEPTH_FORMAT, Transparent3d, TransparentSortingInfo3d, main_transparent_pass_3d,
};
use bevy::core_pipeline::prepass::ViewPrepassTextures;
use bevy::core_pipeline::{Core3d, Core3dSystems};
use bevy::ecs::query::ROQueryItem;
use bevy::ecs::system::SystemParamItem;
use bevy::ecs::system::lifetimeless::{Read, SRes};
use bevy::image::ToExtents;
use bevy::pbr::main_transmissive_pass_3d;
use bevy::prelude::*;
use bevy::render::camera::ExtractedCamera;
use bevy::render::diagnostic::RecordDiagnostics;
use bevy::render::render_phase::{
    AddRenderCommand, DrawFunctions, PhaseItemExtraIndex, RenderCommand, RenderCommandResult,
    TrackedRenderPass, ViewSortedRenderPhases,
};
use bevy::render::render_resource::binding_types::{
    sampler, texture_2d, texture_depth_2d, texture_depth_2d_multisampled, uniform_buffer,
};
use bevy::render::render_resource::{
    BindGroup, BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries, BlendState,
    CachedRenderPipelineId, ColorTargetState, ColorWrites, CompareFunction, DepthBiasState,
    DepthStencilState, DynamicUniformBuffer, Face, FilterMode, FragmentState, LoadOp,
    MultisampleState, Operations, PipelineCache, PrimitiveState, RenderPassColorAttachment,
    RenderPassDescriptor, RenderPipelineDescriptor, Sampler, SamplerBindingType, SamplerDescriptor,
    ShaderStages, ShaderType, SpecializedRenderPipeline, SpecializedRenderPipelines, StencilState,
    StoreOp, TextureDescriptor, TextureDimension, TextureFormat, TextureSampleType, TextureUsages,
    TextureView, VertexState,
};
use bevy::render::renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery};
use bevy::render::texture::TextureCache;
use bevy::render::view::{ExtractedView, Msaa, ViewUniform, ViewUniformOffset, ViewUniforms};
use bevy::render::{
    Extract, ExtractSchedule, GpuResourceAppExt, Render, RenderApp, RenderStartup, RenderSystems,
};
use bevy::shader::Shader;

use crate::render_scale::ready_pipeline;
use crate::scene_depth::{MainPassDepth, copy_main_pass_depth};

const SHADER_PATH: &str = "shaders/blast_cloud.wesl";
/// Resolution: how many pixels of the view one of the clouds' picture stands for, each way.
const SHRINK: u32 = 2;
/// The clouds' light, already multiplied by their cover, and the cover.
const PICTURE_FORMAT: TextureFormat = TextureFormat::Rgba16Float;

pub(super) fn plugin(app: &mut App) {
    let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
        return; // A headless composition draws nothing.
    };
    render_app
        .init_resource::<Clouds>()
        .allow_ambiguous_resource::<SpecializedRenderPipelines<CloudPasses>>()
        .init_gpu_resource::<SpecializedRenderPipelines<CloudPasses>>()
        .add_render_command::<Transparent3d, LayOver>()
        .add_systems(RenderStartup, init)
        .add_systems(ExtractSchedule, extract)
        .add_systems(
            Render,
            (
                queue.in_set(RenderSystems::Queue).ambiguous_with_all(),
                prepare
                    .in_set(RenderSystems::PrepareResources)
                    .ambiguous_with_all(),
                bind.in_set(RenderSystems::PrepareBindGroups)
                    .ambiguous_with_all(),
            ),
        )
        .add_systems(
            Core3d,
            look_through
                .after(copy_main_pass_depth)
                .before(main_transmissive_pass_3d)
                .before(main_transparent_pass_3d)
                .in_set(Core3dSystems::MainPass),
        );
}

/// This frame's clouds.
#[derive(Resource, Default)]
struct Clouds {
    live: Vec<Cloud>,
    uniforms: DynamicUniformBuffer<Cloud>,
    offsets: Vec<u32>,
}

#[derive(Clone, Copy, ShaderType)]
struct Cloud {
    at: Vec3,
    radius: f32,
}

fn extract(blasts: Extract<Res<super::Blasts>>, mut clouds: ResMut<Clouds>) {
    clouds.live.clear();
    clouds.live.extend(blasts.live.iter().map(|blast| Cloud {
        at: blast.at + Vec3::Y * 2.0,
        radius: 3.0,
    }));
}

#[derive(Resource)]
struct CloudPasses {
    shader: Handle<Shader>,
    linear: Sampler,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Step {
    Look,
    LayOver { onto: TextureFormat, samples: u32 },
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Key {
    step: Step,
    multisampled: bool,
}

fn init(mut commands: Commands, device: Res<RenderDevice>, assets: Res<AssetServer>) {
    commands.insert_resource(CloudPasses {
        shader: assets.load(SHADER_PATH),
        linear: device.create_sampler(&SamplerDescriptor {
            label: Some("blast_cloud"),
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..default()
        }),
    });
}

/// What both passes read: the view and how far off its solid things are.
fn scene_layout(multisampled: bool) -> BindGroupLayoutDescriptor {
    let depth = if multisampled {
        texture_depth_2d_multisampled()
    } else {
        texture_depth_2d()
    };
    BindGroupLayoutDescriptor::new(
        "blast_scene",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::VERTEX_FRAGMENT,
            (uniform_buffer::<ViewUniform>(true), depth),
        ),
    )
}

fn cloud_layout() -> BindGroupLayoutDescriptor {
    BindGroupLayoutDescriptor::new(
        "blast_cloud",
        &BindGroupLayoutEntries::single(
            ShaderStages::VERTEX_FRAGMENT,
            uniform_buffer::<Cloud>(true),
        ),
    )
}

fn picture_layout() -> BindGroupLayoutDescriptor {
    BindGroupLayoutDescriptor::new(
        "blast_picture",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (
                texture_2d(TextureSampleType::Float { filterable: true }),
                sampler(SamplerBindingType::Filtering),
            ),
        ),
    )
}

impl SpecializedRenderPipeline for CloudPasses {
    type Key = Key;

    fn specialize(&self, key: Key) -> RenderPipelineDescriptor {
        let mut shader_defs = Vec::new();
        if key.multisampled {
            shader_defs.push("MULTISAMPLED".into());
        }
        let constants = vec![("SHRINK".into(), f64::from(SHRINK))];
        let (name, vertex, fragment, second, format, depth_stencil, samples) = match key.step {
            Step::Look => {
                shader_defs.push("LOOK".into());
                (
                    "blast_look",
                    "box",
                    "look",
                    cloud_layout(),
                    PICTURE_FORMAT,
                    None,
                    1,
                )
            }
            Step::LayOver { onto, samples } => (
                "blast_lay_over",
                "whole",
                "lay_over",
                picture_layout(),
                onto,
                // The transparent pass's own attachment. The shader has weighed the depth already.
                Some(DepthStencilState {
                    format: CORE_3D_DEPTH_FORMAT,
                    depth_write_enabled: Some(false),
                    depth_compare: Some(CompareFunction::Always),
                    stencil: StencilState::default(),
                    bias: DepthBiasState::default(),
                }),
                samples,
            ),
        };
        RenderPipelineDescriptor {
            label: Some(name.into()),
            layout: vec![scene_layout(key.multisampled), second],
            vertex: VertexState {
                shader: self.shader.clone(),
                shader_defs: shader_defs.clone(),
                entry_point: Some(vertex.into()),
                constants: constants.clone(),
                buffers: Vec::new(),
            },
            primitive: PrimitiveState {
                // The far sides of a box, so that the eye may stand inside it.
                cull_mode: (key.step == Step::Look).then_some(Face::Front),
                ..default()
            },
            depth_stencil,
            multisample: MultisampleState {
                count: samples,
                ..default()
            },
            fragment: Some(FragmentState {
                shader: self.shader.clone(),
                shader_defs,
                entry_point: Some(fragment.into()),
                targets: vec![Some(ColorTargetState {
                    format,
                    blend: Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: ColorWrites::ALL,
                })],
                constants,
            }),
            ..default()
        }
    }
}

/// The pipelines a view asks for, whether or not a cloud is up: so the warm-up builds them.
#[derive(Component)]
struct Pipelines {
    look: CachedRenderPipelineId,
    lay_over: CachedRenderPipelineId,
}

/// What a view with a cloud before it draws into.
#[derive(Component)]
struct Picture(TextureView);

#[derive(Component)]
struct Groups {
    scene: BindGroup,
    clouds: BindGroup,
    picture: BindGroup,
}

fn queue(
    mut commands: Commands,
    clouds: Res<Clouds>,
    passes: Res<CloudPasses>,
    cache: Res<PipelineCache>,
    mut pipelines: ResMut<SpecializedRenderPipelines<CloudPasses>>,
    draw_functions: Res<DrawFunctions<Transparent3d>>,
    mut phases: ResMut<ViewSortedRenderPhases<Transparent3d>>,
    views: Query<(Entity, &ExtractedView, &Msaa), With<MainPassDepth>>,
) {
    for (entity, view, msaa) in &views {
        let multisampled = msaa.samples() > 1;
        let mut ask = |step| pipelines.specialize(&cache, &passes, Key { step, multisampled });
        let asked = Pipelines {
            look: ask(Step::Look),
            lay_over: ask(Step::LayOver {
                onto: view.target_format,
                samples: msaa.samples(),
            }),
        };
        let lay_over = asked.lay_over;
        commands.entity(entity).insert(asked);
        let eye = view.world_from_view.translation();
        let nearest = (clouds.live.iter())
            .map(|cloud| cloud.at)
            .min_by(|a, b| (eye.distance_squared(*a)).total_cmp(&eye.distance_squared(*b)));
        let (Some(nearest), Some(phase)) = (nearest, phases.get_mut(&view.retained_view_entity))
        else {
            continue; // Nothing is in the air, or the view has not drawn yet.
        };
        phase.add_transient(Transparent3d {
            sorting_info: TransparentSortingInfo3d::Sorted {
                mesh_center: nearest,
                depth_bias: 0.0,
            },
            distance: 0.0,
            pipeline: lay_over,
            // The view itself: no mesh has its name, so the batching passes over the item.
            entity: (entity, view.retained_view_entity.main_entity),
            draw_function: draw_functions.read().id::<LayOver>(),
            batch_range: 0..1,
            extra_index: PhaseItemExtraIndex::None,
            indexed: false,
        });
    }
}

fn prepare(
    mut commands: Commands,
    mut clouds: ResMut<Clouds>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    mut textures: ResMut<TextureCache>,
    views: Query<(Entity, &ExtractedCamera), With<Pipelines>>,
) {
    let Clouds {
        live,
        uniforms,
        offsets,
    } = &mut *clouds;
    uniforms.clear();
    offsets.clear();
    offsets.extend(live.iter().map(|cloud| uniforms.push(cloud)));
    uniforms.write_buffer(&device, &queue);
    for (view, camera) in &views {
        let size = (camera.physical_target_size).filter(|size| size.min_element() > 0);
        let Some(size) = size.filter(|_| !live.is_empty()) else {
            commands.entity(view).remove::<(Picture, Groups)>();
            continue;
        };
        let picture = textures.get(
            &device,
            TextureDescriptor {
                label: Some("blast_picture"),
                size: size.map(|side| side.div_ceil(SHRINK)).to_extents(),
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: PICTURE_FORMAT,
                usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
        );
        commands.entity(view).insert(Picture(picture.default_view));
    }
}

fn bind(
    mut commands: Commands,
    clouds: Res<Clouds>,
    passes: Res<CloudPasses>,
    cache: Res<PipelineCache>,
    device: Res<RenderDevice>,
    view_uniforms: Res<ViewUniforms>,
    views: Query<(Entity, &Picture, &Msaa, &ViewPrepassTextures)>,
) {
    let (Some(view_binding), Some(cloud_binding)) =
        (view_uniforms.uniforms.binding(), clouds.uniforms.binding())
    else {
        return; // Nothing is in the air, or the first frame's uniforms are not up yet.
    };
    for (view, picture, msaa, prepass) in &views {
        let depth = prepass
            .depth_only_view()
            .expect("the player's camera copies its main pass's depth (`scene_depth`)");
        let layout = |descriptor| cache.get_bind_group_layout(&descriptor);
        commands.entity(view).insert(Groups {
            scene: device.create_bind_group(
                "blast_scene",
                &layout(scene_layout(msaa.samples() > 1)),
                &BindGroupEntries::sequential((view_binding.clone(), depth)),
            ),
            clouds: device.create_bind_group(
                "blast_cloud",
                &layout(cloud_layout()),
                &BindGroupEntries::single(cloud_binding.clone()),
            ),
            picture: device.create_bind_group(
                "blast_picture",
                &layout(picture_layout()),
                &BindGroupEntries::sequential((&picture.0, &passes.linear)),
            ),
        });
    }
}

fn look_through(
    view: ViewQuery<(
        &ExtractedCamera,
        &Pipelines,
        &Picture,
        &Groups,
        &ViewUniformOffset,
        Option<&MainPassResolutionOverride>,
    )>,
    clouds: Res<Clouds>,
    cache: Res<PipelineCache>,
    mut ctx: RenderContext,
) {
    let (camera, pipelines, picture, groups, view_at, scaled) = view.into_inner();
    let state = cache.get_render_pipeline_state(pipelines.look);
    let (Some(pipeline), Some(full)) = (
        ready_pipeline(state, "blast cloud"),
        camera.physical_target_size,
    ) else {
        return; // The shader has not loaded yet.
    };
    let drawn = scaled.map_or(full, |size| size.0).as_vec2() / SHRINK as f32;
    let diagnostics = ctx.diagnostic_recorder();
    let diagnostics = diagnostics.as_deref();
    let time_span = diagnostics.time_span(ctx.command_encoder(), "blast_look");
    {
        let mut pass = ctx
            .command_encoder()
            .begin_render_pass(&RenderPassDescriptor {
                label: Some("blast_look"),
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &picture.0,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(LinearRgba::NONE.into()),
                        store: StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
        pass.set_viewport(0.0, 0.0, drawn.x, drawn.y, 0.0, 1.0);
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &groups.scene, &[view_at.offset]);
        for offset in &clouds.offsets {
            pass.set_bind_group(1, &groups.clouds, &[*offset]);
            pass.draw(0..36, 0..1);
        }
    }
    time_span.end(ctx.command_encoder());
}

/// The picture of the clouds over all that lies farther off.
struct LayOver;

impl RenderCommand<Transparent3d> for LayOver {
    type Param = SRes<PipelineCache>;
    type ViewQuery = (Read<Pipelines>, Read<Groups>, Read<ViewUniformOffset>);
    type ItemQuery = ();

    fn render<'w>(
        _: &Transparent3d,
        (pipelines, groups, view_at): ROQueryItem<'w, '_, Self::ViewQuery>,
        _: Option<()>,
        cache: SystemParamItem<'w, '_, Self::Param>,
        pass: &mut TrackedRenderPass<'w>,
    ) -> RenderCommandResult {
        let state = cache
            .into_inner()
            .get_render_pipeline_state(pipelines.lay_over);
        let Some(pipeline) = ready_pipeline(state, "blast cloud") else {
            return RenderCommandResult::Skip; // The shader has not loaded yet.
        };
        pass.set_render_pipeline(pipeline);
        pass.set_bind_group(0, &groups.scene, &[view_at.offset]);
        pass.set_bind_group(1, &groups.picture, &[]);
        pass.draw(0..3, 0..1);
        RenderCommandResult::Success
    }
}
