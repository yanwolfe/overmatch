//! What stands near a lens, as soft as the eye behind it sees it.
//!
//! An eye that looks far off gathers the light of a near point over its whole pupil, so the point is
//! spread over a disc as wide as the pupil looks from there: `pupil / distance` radians. Through a
//! glass of some magnification the pupil at the lens is that many times the eye's own. A muzzle some
//! metres before a gunner's lens is soft by a few pixels, its breech end by tens. An eye focuses on
//! what it looks at, so all that stands farther off than what it looks past is as sharp as it was
//! drawn. Nothing says what is to be soft: the law asks a pixel only for its distance.
//!
//! [`Pupil`] on the player's camera states both numbers. The passes are in
//! `assets/shaders/near_blur.wesl`, and run before the main pass's part of the view is stretched over
//! the window (`render_scale`) and before bloom. They read the depth `scene_depth` copies.
//!
//! Rejected: bevy's `DepthOfField`, which spreads each pixel by its own distance alone, so a near
//! thing keeps a hard outline against the sharp ground behind it; drawing the near things once for
//! each of many places on the pupil, which is exact and costs that many tanks; and one law for the
//! near thing and the world, which softens what the player looks at and works over most of the view.

use bevy::core_pipeline::prepass::ViewPrepassTextures;
use bevy::core_pipeline::{Core3d, Core3dSystems, FullscreenShader};
use bevy::image::ToExtents;
use bevy::prelude::*;
use bevy::render::camera::ExtractedCamera;
use bevy::render::diagnostic::RecordDiagnostics;
use bevy::render::extract_component::{
    ComponentUniforms, DynamicUniformIndex, ExtractComponent, ExtractComponentPlugin,
    UniformComponentPlugin,
};
use bevy::render::render_resource::binding_types::{
    sampler, texture_2d, texture_depth_2d, texture_depth_2d_multisampled, uniform_buffer,
};
use bevy::render::render_resource::{
    BindGroup, BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries, BlendState,
    CachedRenderPipelineId, ColorTargetState, ColorWrites, FilterMode, FragmentState, LoadOp,
    Operations, PipelineCache, RenderPassColorAttachment, RenderPassDescriptor, RenderPipeline,
    RenderPipelineDescriptor, Sampler, SamplerBindingType, SamplerDescriptor, ShaderStages,
    ShaderType, SpecializedRenderPipeline, SpecializedRenderPipelines, StoreOp, TextureDescriptor,
    TextureDimension, TextureFormat, TextureSampleType, TextureUsages, TextureView,
};
use bevy::render::renderer::{RenderContext, RenderDevice, ViewQuery};
use bevy::render::texture::TextureCache;
use bevy::render::view::{Msaa, ViewTarget, ViewUniform, ViewUniformOffset, ViewUniforms};
use bevy::render::{GpuResourceAppExt, Render, RenderApp, RenderStartup, RenderSystems};
use bevy::shader::Shader;

use crate::render_scale::{Upscale, ready_pipeline};

const SHADER_PATH: &str = "shaders/near_blur.wesl";

/// Resolution: how many tiles stand over one another in the view; each knows how far the light near
/// it is spread. DERIVED: 17 pixels high on 1080 lines, so that a disc at its widest spans six.
const TILES_HIGH: u32 = 64;

/// The pupil of whoever looks through a camera. Wide, it makes what is near soft.
#[derive(Component, Clone, Copy, PartialEq, Debug, ShaderType, ExtractComponent)]
#[extract_app(RenderApp)]
pub(crate) struct Pupil {
    /// Across, at the lens.
    pub(crate) width_m: f32,
    /// How deep into the view what the eye looks past reaches. It is focused on all beyond.
    pub(crate) past_m: f32,
}

impl Pupil {
    /// Everything is sharp: a view that is nobody's eye.
    pub(crate) const PINHOLE: Self = Self {
        width_m: 0.0,
        past_m: 0.0,
    };
}

/// Mounted by `camera::plugin`, beside the depth it reads.
pub(crate) fn plugin(app: &mut App) {
    app.add_plugins((
        ExtractComponentPlugin::<Pupil>::default(),
        UniformComponentPlugin::<Pupil>::default(),
    ));
    let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
        return; // A headless composition draws nothing.
    };
    render_app
        .allow_ambiguous_resource::<SpecializedRenderPipelines<NearBlur>>()
        .init_gpu_resource::<SpecializedRenderPipelines<NearBlur>>()
        .add_systems(RenderStartup, init)
        .add_systems(
            Render,
            // Ambiguous with all that touches the pipeline and texture caches, as bevy's own are.
            // The view's target and its texture's format stand since `RenderSystems::PrepareViews`.
            prepare
                .in_set(RenderSystems::PrepareResources)
                .ambiguous_with_all(),
        )
        .add_systems(
            Core3d,
            soften
                .in_set(Core3dSystems::EarlyPostProcess)
                .before(Upscale),
        );
}

/// One pass, by the shader's entry point.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Step {
    WidestInRows,
    Widest,
    Spread,
    Gather,
    LayOver,
    /// THROWAWAY, never merged: the first two in one.
    Whole,
}

impl Step {
    /// The entry point, and the name its time is recorded under, inside `near_blur`.
    fn name(self) -> &'static str {
        match self {
            Self::WidestInRows => "widest_in_rows",
            Self::Widest => "widest",
            Self::Spread => "spread",
            Self::Gather => "gather",
            Self::LayOver => "lay_over",
            Self::Whole => "whole",
        }
    }
}

/// The passes' shared GPU state.
#[derive(Resource)]
struct NearBlur {
    fullscreen: FullscreenShader,
    shader: Handle<Shader>,
    linear: Sampler,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Key {
    step: Step,
    multisampled: bool,
    /// The view's own.
    format: TextureFormat,
}

impl NearBlur {
    fn layout(step: Step, multisampled: bool) -> BindGroupLayoutDescriptor {
        let texel = || texture_2d(TextureSampleType::Float { filterable: false });
        let view = || uniform_buffer::<ViewUniform>(true);
        let pupil = || uniform_buffer::<Pupil>(true);
        let depth = || {
            if multisampled {
                texture_depth_2d_multisampled()
            } else {
                texture_depth_2d()
            }
        };
        let stage = ShaderStages::FRAGMENT;
        let entries = match step {
            Step::WidestInRows | Step::Whole => {
                BindGroupLayoutEntries::sequential(stage, (view(), pupil(), depth())).to_vec()
            }
            Step::Widest => BindGroupLayoutEntries::sequential(stage, (view(), texel())).to_vec(),
            Step::Spread => BindGroupLayoutEntries::single(stage, texel()).to_vec(),
            Step::Gather => BindGroupLayoutEntries::sequential(
                stage,
                (view(), pupil(), depth(), texel(), texel()),
            )
            .to_vec(),
            Step::LayOver => BindGroupLayoutEntries::sequential(
                stage,
                (
                    view(),
                    texture_2d(TextureSampleType::Float { filterable: true }),
                    sampler(SamplerBindingType::Filtering),
                ),
            )
            .to_vec(),
        };
        BindGroupLayoutDescriptor::new("near_blur", &entries)
    }
}

impl SpecializedRenderPipeline for NearBlur {
    type Key = Key;

    fn specialize(&self, key: Key) -> RenderPipelineDescriptor {
        let entry_point = key.step.name();
        let (format, blend) = match key.step {
            Step::WidestInRows | Step::Widest | Step::Spread | Step::Whole => (REACH_FORMAT, None),
            Step::Gather => (PICTURE_FORMAT, None),
            Step::LayOver => (key.format, Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING)),
        };
        RenderPipelineDescriptor {
            label: Some(format!("near_blur_{entry_point}").into()),
            layout: vec![Self::layout(key.step, key.multisampled)],
            vertex: self.fullscreen.to_vertex_state(),
            fragment: Some(FragmentState {
                shader: self.shader.clone(),
                shader_defs: if key.multisampled {
                    vec!["MULTISAMPLED".into()]
                } else {
                    Vec::new()
                },
                entry_point: Some(entry_point.into()),
                targets: vec![Some(ColorTargetState {
                    format,
                    blend,
                    write_mask: ColorWrites::ALL,
                })],
                constants: vec![("TILES_HIGH".into(), f64::from(TILES_HIGH))],
            }),
            ..default()
        }
    }
}

/// How far light is spread, in tiles.
const REACH_FORMAT: TextureFormat = TextureFormat::R16Float;
/// The near things' light and the share of the pupil they cover.
const PICTURE_FORMAT: TextureFormat = TextureFormat::Rgba16Float;

fn init(
    mut commands: Commands,
    device: Res<RenderDevice>,
    fullscreen: Res<FullscreenShader>,
    assets: Res<AssetServer>,
) {
    commands.insert_resource(NearBlur {
        fullscreen: fullscreen.clone(),
        shader: assets.load(SHADER_PATH),
        linear: device.create_sampler(&SamplerDescriptor {
            label: Some("near_blur"),
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..default()
        }),
    });
}

/// What one view's passes draw with and into this frame.
#[derive(Component)]
struct Passes {
    pipelines: [CachedRenderPipelineId; 6],
    multisampled: bool,
    rows: TextureView,
    widest: TextureView,
    spread: TextureView,
    picture: TextureView,
}

/// The pipelines of every view with a [`Pupil`], and the textures of one that is wide.
fn prepare(
    mut commands: Commands,
    blur: Res<NearBlur>,
    cache: Res<PipelineCache>,
    mut pipelines: ResMut<SpecializedRenderPipelines<NearBlur>>,
    device: Res<RenderDevice>,
    mut textures: ResMut<TextureCache>,
    views: Query<(
        Entity,
        &Pupil,
        &Msaa,
        &ViewTarget,
        &ExtractedCamera,
        Has<Passes>,
    )>,
) {
    for (view, pupil, msaa, target, camera, had) in &views {
        let multisampled = msaa.samples() > 1;
        // Asked for by a pinhole too, so that the warm-up builds them and not the first look
        // through a sight.
        let pipelines = [
            Step::WidestInRows,
            Step::Widest,
            Step::Spread,
            Step::Gather,
            Step::LayOver,
            Step::Whole,
        ]
        .map(|step| {
            let key = Key {
                step,
                multisampled,
                format: target.main_texture_format(),
            };
            pipelines.specialize(&cache, &blur, key)
        });
        let size = (camera.physical_target_size).filter(|size| size.min_element() > 0);
        let Some(size) = size.filter(|_| *pupil != Pupil::PINHOLE) else {
            if had {
                commands.entity(view).remove::<Passes>();
            }
            continue;
        };
        let mut texture = |label, size: UVec2, format| {
            let descriptor = TextureDescriptor {
                label: Some(label),
                size: size.to_extents(),
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format,
                usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            };
            textures.get(&device, descriptor).default_view
        };
        // As many as the drawn part can hold at any render scale, whose tiles round up.
        let tiles = UVec2::new((TILES_HIGH * size.x).div_ceil(size.y), TILES_HIGH);
        commands.entity(view).insert(Passes {
            pipelines,
            multisampled,
            rows: texture("near_blur_rows", UVec2::new(tiles.x, size.y), REACH_FORMAT),
            widest: texture("near_blur_widest", tiles, REACH_FORMAT),
            spread: texture("near_blur_spread", tiles, REACH_FORMAT),
            picture: texture(
                "near_blur_picture",
                size.map(|side| side.div_ceil(2)),
                PICTURE_FORMAT,
            ),
        });
    }
}

fn soften(
    view: ViewQuery<(
        &ViewTarget,
        &Passes,
        Option<&ViewPrepassTextures>,
        &ViewUniformOffset,
        &DynamicUniformIndex<Pupil>,
    )>,
    blur: Res<NearBlur>,
    cache: Res<PipelineCache>,
    views: Res<ViewUniforms>,
    pupils: Res<ComponentUniforms<Pupil>>,
    mut ctx: RenderContext,
) {
    let (target, passes, prepass, view_at, pupil_at) = view.into_inner();
    let ready = |id| ready_pipeline(cache.get_render_pipeline_state(id), "near-blur");
    let [
        Some(rows),
        Some(widest),
        Some(spread),
        Some(gather),
        Some(lay_over),
        Some(whole),
    ] = passes.pipelines.map(ready)
    else {
        return; // The shader has not loaded yet.
    };
    let (Some(view), Some(pupil)) = (views.uniforms.binding(), pupils.uniforms().binding()) else {
        return; // The first frame's uniforms are not up yet.
    };
    let depth = (prepass.and_then(ViewPrepassTextures::depth_only_view))
        .expect("the player's camera copies its main pass's depth (`scene_depth::MainPassDepth`)");

    let layout = |step| cache.get_bind_group_layout(&NearBlur::layout(step, passes.multisampled));
    let device = ctx.render_device().clone();
    let groups = [
        device.create_bind_group(
            "near_blur_widest_in_rows",
            &layout(Step::WidestInRows),
            &BindGroupEntries::sequential((view.clone(), pupil.clone(), depth)),
        ),
        device.create_bind_group(
            "near_blur_widest",
            &layout(Step::Widest),
            &BindGroupEntries::sequential((view.clone(), &passes.rows)),
        ),
        device.create_bind_group(
            "near_blur_spread",
            &layout(Step::Spread),
            &BindGroupEntries::single(&passes.widest),
        ),
        device.create_bind_group(
            "near_blur_gather",
            &layout(Step::Gather),
            &BindGroupEntries::sequential((
                view.clone(),
                pupil,
                depth,
                target.main_texture_view(),
                &passes.spread,
            )),
        ),
        device.create_bind_group(
            "near_blur_lay_over",
            &layout(Step::LayOver),
            &BindGroupEntries::sequential((view, &passes.picture, &blur.linear)),
        ),
    ];

    let diagnostics = ctx.diagnostic_recorder();
    let diagnostics = diagnostics.as_deref();
    let time_span = diagnostics.time_span(ctx.command_encoder(), "near_blur");
    let mut draw = |step: Step,
                    onto: RenderPassColorAttachment,
                    pipeline: &RenderPipeline,
                    group: &BindGroup,
                    offsets: &[u32]| {
        let time_span = diagnostics.time_span(ctx.command_encoder(), step.name());
        {
            let mut pass = ctx
                .command_encoder()
                .begin_render_pass(&RenderPassDescriptor {
                    label: Some("near_blur"),
                    color_attachments: &[Some(onto)],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, offsets);
            pass.draw(0..3, 0..1);
        }
        time_span.end(ctx.command_encoder());
    };
    let both = [view_at.offset, pupil_at.index()];
    if crate::sight::probe_barrel() == Some("whole") {
        draw(Step::Whole, fresh(&passes.widest), whole, &groups[0], &both);
    } else {
        draw(
            Step::WidestInRows,
            fresh(&passes.rows),
            rows,
            &groups[0],
            &both,
        );
        draw(
            Step::Widest,
            fresh(&passes.widest),
            widest,
            &groups[1],
            &[view_at.offset],
        );
    }
    draw(Step::Spread, fresh(&passes.spread), spread, &groups[2], &[]);
    draw(
        Step::Gather,
        fresh(&passes.picture),
        gather,
        &groups[3],
        &both,
    );
    // Over the view's own texture, so that nothing is copied where the picture is empty.
    let over = target.get_unsampled_color_attachment();
    draw(Step::LayOver, over, lay_over, &groups[4], &[view_at.offset]);
    time_span.end(ctx.command_encoder());
}

/// `view`, drawn anew.
fn fresh(view: &TextureView) -> RenderPassColorAttachment<'_> {
    RenderPassColorAttachment {
        view,
        depth_slice: None,
        resolve_target: None,
        ops: Operations {
            load: LoadOp::Clear(LinearRgba::NONE.into()),
            store: StoreOp::Store,
        },
    }
}
