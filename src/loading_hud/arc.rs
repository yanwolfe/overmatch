//! The arcs round the aim: stretches of one circle in one UI node, cut to them
//! (`shaders/loading_arc.wesl`).

use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;

use super::look;

pub(super) const SHADER: &str = "shaders/loading_arc.wesl";

/// The most stretches the display draws at once; the shader's array is as long.
const MOST: usize = 4;

/// A stretch of the circle.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Stretch {
    /// From and to, clockwise from the right (radians).
    pub(super) from: f32,
    pub(super) to: f32,
    /// In UI pixels.
    pub(super) width: f32,
    pub(super) colour: Color,
}

/// Two lanes, as the shader reads them.
#[derive(ShaderType, Clone, Copy, PartialEq, Debug)]
struct Lanes {
    place: Vec4,
    colour: Vec4,
}

impl Lanes {
    /// No pixel lies within less than no angle.
    const NONE: Self = Self {
        place: Vec4::NEG_Y,
        colour: Vec4::ZERO,
    };
}

#[derive(ShaderType, Clone, Copy, PartialEq, Debug)]
pub(super) struct Params {
    circle: Vec4,
    rim: Vec4,
    stretches: [Lanes; MOST],
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub(super) struct ArcMaterial {
    #[uniform(0)]
    pub(super) params: Params,
}

impl ArcMaterial {
    /// Before a frame draws it, and for the warm-up: nothing.
    pub(super) fn undrawn() -> Self {
        Self {
            params: Params {
                circle: Vec4::ZERO,
                rim: Vec4::ZERO,
                stretches: [Lanes::NONE; MOST],
            },
        }
    }
}

impl UiMaterial for ArcMaterial {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

/// The node's place from the circle's centre (UI pixels), and what it draws at `scale` physical
/// pixels to a UI pixel.
pub(super) fn cut(radius: f32, stretches: &[Stretch], scale: f32) -> (Rect, Params) {
    let look = look::get();
    let widest = stretches.iter().map(|s| s.width).fold(0.0, f32::max);
    // The rim, and a pixel for the edge's smoothing.
    let spill = widest / 2.0 + look.rim_px.0.0 + 1.0;
    let place = stretches
        .iter()
        .flat_map(reach)
        .map(|angle| radius * Vec2::from_angle(angle))
        .map(|point| Rect::from_corners(point, point))
        .reduce(|a, b| a.union(b))
        .expect("the load's arc is always there")
        .inflate(spill);
    let mut lanes = [Lanes::NONE; MOST];
    assert!(stretches.len() <= MOST, "the shader holds {MOST} stretches");
    for (lanes, stretch) in lanes.iter_mut().zip(stretches) {
        let Stretch { from, to, .. } = *stretch;
        *lanes = Lanes {
            place: Vec4::new(
                (from + to) / 2.0,
                (to - from) / 2.0,
                stretch.width * scale / 2.0,
                0.0,
            ),
            colour: stretch.colour.to_linear().to_vec4(),
        };
    }
    let centre = -place.min * scale;
    let params = Params {
        circle: Vec4::new(centre.x, centre.y, radius * scale, look.rim_px.0.0 * scale),
        rim: Vec4::new(0.0, 0.0, 0.0, look.rim.0.0),
        stretches: lanes,
    };
    (place, params)
}

/// The angles at which a stretch lies farthest out: its ends, and wherever it crosses an axis.
fn reach(stretch: &Stretch) -> impl Iterator<Item = f32> {
    use std::f32::consts::FRAC_PI_2;
    let Stretch { from, to, .. } = *stretch;
    let axes = (0..)
        .map(move |turn| ((from / FRAC_PI_2).ceil() + turn as f32) * FRAC_PI_2)
        .take_while(move |axis| *axis < to);
    [from, to].into_iter().chain(axes)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The node is cut to the arcs to spare the pixels between them, so whatever a stretch's place
    /// on the circle, all of it and its rim must lie in the node. Fixture: stretches from every
    /// tenth of a turn, of up to a whole one.
    #[test]
    fn a_stretch_lies_whole_in_its_node() {
        use std::f32::consts::TAU;
        const RADIUS: f32 = 100.0;
        for start in -10..10 {
            for length in 1..=10 {
                let from = start as f32 * TAU / 10.0;
                let stretch = Stretch {
                    from,
                    to: from + length as f32 * TAU / 10.0,
                    width: 6.0,
                    colour: Color::WHITE,
                };
                let (node, params) = cut(RADIUS, &[stretch], 2.0);
                let reach = 3.0 + look::get().rim_px.0.0;
                for step in 0..=100 {
                    let angle = from.lerp(stretch.to, step as f32 / 100.0);
                    for off in [-reach, reach] {
                        let point = (RADIUS + off) * Vec2::from_angle(angle);
                        assert!(
                            node.contains(point),
                            "{stretch:?}: {point} outside {node:?}"
                        );
                    }
                }
                // The shader finds the circle where the node says it is.
                assert!((params.circle.xy() / 2.0 + node.min).length() < 1e-3);
            }
        }
    }

    /// No machine that builds the game draws it, so a broken edit of the shader fails here rather
    /// than when a player's warm-up builds its pipeline.
    #[test]
    fn the_arcs_shader_validates() {
        const IMPORT: &str = "import bevy_ui_render::ui_vertex_output::UiVertexOutput;";
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("assets")
            .join(SHADER);
        let source = std::fs::read_to_string(path).unwrap();
        assert!(source.contains(IMPORT));
        assert!(
            source.contains(&format!("array<Stretch, {MOST}>")),
            "the shader holds as many stretches as the material sends"
        );
        // The two lanes of the engine's struct that the shader reads.
        let source = source.replace(
            IMPORT,
            "struct UiVertexOutput { @location(0) uv: vec2<f32>, \
             @location(4) @interpolate(flat) size: vec2<f32> };",
        );
        let module = wgpu::naga::front::wgsl::parse_str(&source)
            .unwrap_or_else(|error| panic!("{}", error.emit_to_string(&source)));
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap_or_else(|error| panic!("{error:?}"));
    }
}
