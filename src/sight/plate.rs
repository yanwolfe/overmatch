//! A plate of the Gunner's glass, or a sign over the view: marks that move as one, drawn sharp at any
//! size by one UI material (`shaders/sight_plate.wesl`).
//!
//! [`Marks`] collects the shapes; [`Marks::cut`] makes the plate, once for one tank on one size of
//! view. Whoever shows it only places its node ([`PlateNode::stand`]) and shows more or less of it
//! ([`PlateMaterial::show`]).

use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::render::storage::ShaderBuffer;
use bevy::shader::ShaderRef;

use super::glyphs::Glyphs;
use super::instrument::{Place, Shape};

/// Resolution: how many rows of pixels share one list of shapes. A pixel reads every shape of its
/// list, so more rows read more; fewer hold a shape in more lists.
const BAND_PX: f32 = 16.0;
/// Resolution: how far past its edge a shape shades a pixel. DERIVED: coverage ends half a pixel
/// out, and layout rounds the node's own size by up to half a pixel more.
const SPILL_PX: f32 = 1.0;
/// Resolution: the thinnest stroke, one pixel: a thinner one would fade out rather than narrow.
const THINNEST_PX: f32 = 1.0;

const SHADER: &str = "shaders/sight_plate.wesl";

/// Two lanes, as the shader's `Shape` reads them.
type Lanes = [Vec4; 2];

#[derive(ShaderType, Clone, Copy, Debug)]
struct PlateParams {
    /// Linear RGBA.
    ink: Vec4,
    /// Linear RGBA.
    rim: Vec4,
    /// `x`: no shape stands nearer the node's middle than this. `y`: how far in from their edges the
    /// shapes are inked. `z`: how wide the rim is. `w`: how far down the node the plate's origin is.
    cut: Vec4,
    /// `x`: the share of the whole plate's opacity. `y`: how far down from its origin it is shown.
    shown: Vec4,
}

/// Resolution: farther than any view is wide, in pixels.
const EVERYWHERE_PX: f32 = 1e9;

/// How a plate's marks are inked.
#[derive(Clone, Copy)]
pub(super) struct Ink {
    pub(super) colour: Color,
    /// Only a line this wide (physical pixels) inside the marks' edges; `None` fills them.
    pub(super) outline: Option<f32>,
    /// A line round the ink, and its width (physical pixels), that keeps it legible on any ground.
    pub(super) rim: Option<(Color, f32)>,
}

/// How much of a plate is shown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Shown {
    /// The share of its opacity.
    pub(super) share: f32,
    /// How far down from its origin (physical pixels).
    pub(super) to: f32,
}

impl Shown {
    pub(super) const WHOLE: Self = Self {
        share: 1.0,
        to: EVERYWHERE_PX,
    };
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub(super) struct PlateMaterial {
    #[uniform(0)]
    params: PlateParams,
    #[storage(1, read_only)]
    shapes: Handle<ShaderBuffer>,
    #[storage(2, read_only)]
    bands: Handle<ShaderBuffer>,
}

impl PlateMaterial {
    /// Shows `shown` of the plate of `handle`, touching the material only on a change.
    pub(super) fn show(materials: &mut Assets<Self>, handle: &Handle<Self>, shown: Shown) {
        let lanes = Vec4::new(shown.share, shown.to, 0.0, 0.0);
        let mut material = materials
            .get_mut(handle)
            .expect("a plate's node keeps its material");
        if material.params.shown != lanes {
            material.params.shown = lanes;
        }
    }
}

impl UiMaterial for PlateMaterial {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

/// The shapes of one plate, in physical pixels right and down of its origin.
#[derive(Clone, Default)]
pub(super) struct Marks {
    shapes: Vec<Lanes>,
    ring: Option<(f32, f32)>,
}

/// A plate as its node takes it.
pub(super) struct Plate {
    material: PlateMaterial,
    place: PlateNode,
}

/// A plate's node.
#[derive(Component, Clone, Copy)]
pub(super) struct PlateNode {
    /// The plate's origin from the node's corner (physical pixels).
    origin: Vec2,
    /// The node's size (physical pixels, whole).
    size: Vec2,
}

impl Plate {
    /// The node of this plate, for a view of `ui_scale` physical pixels to a UI pixel.
    pub(super) fn node(
        self,
        ui_scale: f32,
        materials: &mut Assets<PlateMaterial>,
    ) -> impl Bundle + use<> {
        let size = self.place.size / ui_scale;
        (
            self.place,
            MaterialNode(materials.add(self.material)),
            Node {
                position_type: PositionType::Absolute,
                left: Val::ZERO,
                top: Val::ZERO,
                width: Val::Px(size.x),
                height: Val::Px(size.y),
                ..default()
            },
        )
    }
}

impl PlateNode {
    /// The transform that puts the plate's origin at `at` (physical pixels), the plate turned
    /// clockwise by `turn` radians about it.
    pub(super) fn stand(&self, at: Vec2, turn: f32, ui_scale: f32) -> UiTransform {
        // A node turns about its middle.
        let rotation = Rot2::radians(turn);
        let middle = self.size / 2.0;
        let corner = (at - middle - rotation * (self.origin - middle)) / ui_scale;
        UiTransform {
            translation: Val2::px(corner.x, corner.y),
            rotation,
            ..default()
        }
    }

    /// Where `place`, from the plate's origin, was laid out.
    #[cfg(test)]
    pub(super) fn laid_out(&self, at: &UiGlobalTransform, place: Vec2) -> Vec2 {
        at.transform_point2(self.origin + place - self.size / 2.0)
    }
}

impl Marks {
    /// Marks that stand between these two distances from the origin, so that their plate can turn
    /// about it and its empty middle costs little.
    pub(super) fn on_ring(inner: f32, outer: f32) -> Self {
        Self {
            shapes: Vec::new(),
            ring: Some((inner, outer)),
        }
    }

    /// A line this wide, with round ends, through each point in turn. One point is a dot.
    pub(super) fn stroke(&mut self, width: f32, points: &[Vec2]) {
        let rest = Vec4::new(0.0, 0.0, width.max(THINNEST_PX) / 2.0, 0.0);
        let mut line = |a: Vec2, b: Vec2| {
            self.shapes.push([Vec4::new(a.x, a.y, b.x, b.y), rest]);
        };
        match points {
            &[only] => line(only, only),
            _ => points.windows(2).for_each(|pair| line(pair[0], pair[1])),
        }
    }

    pub(super) fn triangle(&mut self, [a, b, c]: [Vec2; 3]) {
        self.shapes
            .push([Vec4::new(a.x, a.y, b.x, b.y), c.extend(0.0).extend(0.0)]);
    }

    /// `shape` of an instrument with its own origin at `at`, `mil` pixels to a mil, its strokes no
    /// thinner than `thinnest` pixels.
    pub(super) fn shape(&mut self, shape: &Shape, at: Vec2, mil: f32, thinnest: f32) {
        let on_plate = |(right, up): Place| at + Vec2::new(right, -up) * mil;
        match shape {
            Shape::Stroke(width, points) => {
                let points: Vec<_> = points.iter().copied().map(on_plate).collect();
                self.stroke((width * mil).max(thinnest), &points);
            }
            &Shape::Triangle(a, b, c) => self.triangle([a, b, c].map(on_plate)),
        }
    }

    /// `text` about `middle`, its digits `height` tall, turned clockwise by `turn` radians.
    pub(super) fn text(&mut self, text: &str, middle: Vec2, height: f32, width: f32, turn: f32) {
        let turn = Rot2::radians(turn);
        for stroke in Glyphs::shipped().strokes(text) {
            let points: Vec<Vec2> = stroke
                .into_iter()
                .map(|place| middle + turn * (Vec2::new(place.x, -place.y) * height))
                .collect();
            self.stroke(width, &points);
        }
    }

    /// The two ends of every stroke.
    #[cfg(test)]
    pub(super) fn strokes(&self) -> impl Iterator<Item = (Vec2, Vec2)> + '_ {
        let strokes = self.shapes.iter().filter(|[_, rest]| rest.z > 0.0);
        strokes.map(|[ends, _]| (ends.xy(), ends.zw()))
    }

    /// The plate of these marks, cut to them and all of it shown.
    pub(super) fn cut(&self, ink: Ink, buffers: &mut Assets<ShaderBuffer>) -> Plate {
        let (rim, wide) = ink.rim.unwrap_or((Color::NONE, 0.0));
        let spill = SPILL_PX + wide;
        let (corner, size) = self.node(spill);
        let (shapes, bands) = self.banded(corner, size.y, spill);
        let (inner, _) = self.ring.unwrap_or_default();
        Plate {
            material: PlateMaterial {
                params: PlateParams {
                    ink: ink.colour.to_linear().to_vec4(),
                    rim: rim.to_linear().to_vec4(),
                    cut: Vec4::new(
                        inner - spill,
                        ink.outline.unwrap_or(EVERYWHERE_PX),
                        wide,
                        -corner.y,
                    ),
                    shown: Vec4::new(Shown::WHOLE.share, Shown::WHOLE.to, 0.0, 0.0),
                },
                shapes: buffers.add(ShaderBuffer::from(shapes)),
                bands: buffers.add(ShaderBuffer::from(bands)),
            },
            place: PlateNode {
                origin: -corner,
                size,
            },
        }
    }

    /// The box the shapes fill.
    pub(super) fn bounds(&self) -> Rect {
        self.shapes
            .iter()
            .map(extent)
            .reduce(|all, one| all.union(one))
            .expect("a plate is cut from at least one mark")
    }

    /// The node's corner from the origin, and its size in whole pixels, with every shape shading
    /// pixels `spill` past its edge.
    fn node(&self, spill: f32) -> (Vec2, Vec2) {
        if let Some((_, outer)) = self.ring {
            let half = Vec2::splat((outer + spill).ceil());
            return (-half, 2.0 * half);
        }
        let shaded = self.bounds().inflate(spill);
        (shaded.min, shaded.size().ceil())
    }

    /// Every shape from the node's corner, once in each band it reaches, and where each band's run
    /// begins and ends.
    fn banded(&self, corner: Vec2, height: f32, spill: f32) -> (Vec<Vec4>, Vec<UVec2>) {
        let count = (height / BAND_PX).ceil();
        let band_height = height / count;
        let (mut shapes, mut bands) = (Vec::new(), Vec::new());
        for band in 0..count as u32 {
            let top = corner.y + band as f32 * band_height;
            let first = shapes.len() as u32 / 2;
            for lanes in &self.shapes {
                let shaded = extent(lanes).inflate(spill);
                if shaded.min.y < top + band_height && shaded.max.y > top {
                    shapes.extend(from_corner(*lanes, corner));
                }
            }
            bands.push(UVec2::new(first, shapes.len() as u32 / 2));
        }
        (shapes, bands)
    }
}

/// The box a shape fills.
fn extent([ends, rest]: &Lanes) -> Rect {
    let (a, b) = (ends.xy(), ends.zw());
    let half = rest.z;
    // A stroke has no third corner.
    let c = if half > 0.0 { b } else { rest.xy() };
    Rect::from_corners(a, b).union_point(c).inflate(half)
}

fn from_corner([ends, rest]: Lanes, corner: Vec2) -> Lanes {
    [ends - corner.xyxy(), rest - corner.extend(0.0).extend(0.0)]
}

/// The smallest plate, for the warm-up: a dot.
pub(super) fn specimen(buffers: &mut Assets<ShaderBuffer>) -> PlateMaterial {
    let mut marks = Marks::default();
    marks.stroke(1.0, &[Vec2::ZERO]);
    let ink = Ink {
        colour: Color::BLACK,
        outline: None,
        rim: None,
    };
    marks.cut(ink, buffers).material
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pixel reads its own band's shapes alone, so a shape left out of a band it reaches is cut
    /// off at that band's edge on the player's glass.
    #[test]
    fn every_shape_stands_in_each_band_it_shades() {
        // Fixture shapes: a dot, a tall stroke, a slanted one and a triangle.
        let mut marks = Marks::default();
        marks.stroke(3.0, &[Vec2::new(-20.0, 7.0)]);
        marks.stroke(0.2, &[Vec2::new(4.0, -61.0), Vec2::new(4.0, 90.5)]);
        marks.stroke(5.0, &[Vec2::new(-8.0, 30.0), Vec2::new(33.0, 49.0)]);
        marks.triangle([
            Vec2::new(0.0, 0.0),
            Vec2::new(9.0, 40.0),
            Vec2::new(-9.0, 40.0),
        ]);
        // Fixture: as wide as a rim makes it.
        const SPILL: f32 = 2.5;
        let (corner, size) = marks.node(SPILL);
        let (shapes, bands) = marks.banded(corner, size.y, SPILL);
        for row in 0..size.y as u32 {
            let at = row as f32 + 0.5;
            let band = bands[(at / size.y * bands.len() as f32) as usize];
            let held = &shapes[2 * band.x as usize..2 * band.y as usize];
            for lanes in &marks.shapes {
                let moved = from_corner(*lanes, corner);
                let Rect { min, max } = extent(&moved).inflate(SPILL);
                assert!(
                    min.min_element() >= 0.0 && max.cmple(size + 1e-3).all(),
                    "{moved:?} leaves the node of {size}"
                );
                if (min.y..=max.y).contains(&at) {
                    assert!(held.chunks(2).any(|held| held == moved), "row {row}");
                }
            }
        }
    }

    /// No machine that builds the game draws it, so a broken edit of the shader fails here rather
    /// than when a player's warm-up builds its pipeline.
    #[test]
    fn the_plate_shader_validates() {
        const IMPORT: &str = "import bevy_ui_render::ui_vertex_output::UiVertexOutput;";
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("assets")
            .join(SHADER);
        let source = std::fs::read_to_string(path).unwrap();
        assert!(source.contains(IMPORT));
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
