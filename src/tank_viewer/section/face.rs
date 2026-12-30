//! How a cut face looks: a flat colour of its material's under the drawing office's lines.

use bevy::asset::RenderAssetUsages;
use bevy::color::ColorToPacked;
use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
use bevy::math::Affine3A;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use super::cut::{CutPlane, Face};
use crate::tank_viewer::look::{self, SectionLook, colour};

/// Resolution: texels from one line to the next. As near as the eye comes a line's edge is no wider than a pixel or two.
const TEXELS: u32 = 256;

/// Resolution: metres a face of a material lies over one of the material before it in the look, where bodies of the
/// two share a place: which one shows is then always the same.
const OVER: f32 = 1.0e-4;

/// What the cut faces are drawn in.
#[derive(Resource)]
pub(in crate::tank_viewer) struct Faces {
    /// Of all the look names no face for.
    steel: Handle<StandardMaterial>,
    others: Vec<(&'static str, Handle<StandardMaterial>)>,
}

/// What a cut face of one material is drawn in, and how far over the plane it lies, metres.
pub(in crate::tank_viewer) struct Worn {
    pub(in crate::tank_viewer) material: Handle<StandardMaterial>,
    pub(super) over: f32,
}

impl Faces {
    pub(in crate::tank_viewer) fn of(&self, material: Option<&str>) -> Worn {
        let own = (self.others.iter()).find(|(of, _)| Some(*of) == material);
        Worn {
            material: own.map_or(&self.steel, |(_, face)| face).clone(),
            over: over(material),
        }
    }
}

/// How far over the plane a cut face of `material` lies, metres.
pub(super) fn over(material: Option<&str>) -> f32 {
    let others = &look::get().section.faces;
    let nth = (others.iter()).position(|(of, _)| Some(&**of) == material);
    nth.map_or(0.0, |nth| OVER * (nth + 1) as f32)
}

pub(super) fn forge(
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
) {
    let look = &look::get().section;
    let lines = images.add(lines(look));
    let mut face = |tint| {
        materials.add(StandardMaterial {
            base_color: colour(tint, 1.0),
            base_color_texture: Some(lines.clone()),
            // A face of a drawing, not a surface: it has no gloss.
            perceptual_roughness: 1.0,
            reflectance: 0.0,
            ..default()
        })
    };
    commands.insert_resource(Faces {
        steel: face(look.face.0),
        others: (look.faces.iter())
            .map(|(of, tint)| (&**of, face(tint.0)))
            .collect(),
    });
}

/// One line and the way to the next, with every level down to a texel that is as light as both together.
fn lines(look: &SectionLook) -> Image {
    let (width, dark) = (look.line_width.0.0, 1.0 - look.lines_share.0.0);
    let mut level: Vec<f32> = (0..TEXELS)
        .map(|at| {
            // How much of the texel the line in the middle covers.
            let [from, to] = [at, at + 1].map(|at| (at as f32 / TEXELS as f32 - 0.5).abs());
            let (near, far) = (from.min(to), from.max(to));
            let covers = ((width / 2.0 - near) / (far - near)).clamp(0.0, 1.0);
            1.0.lerp(dark, covers)
        })
        .collect();
    let mut texels = Vec::new();
    let mut levels = 0;
    loop {
        texels
            .extend((level.iter()).flat_map(|&light| {
                Srgba::from(LinearRgba::rgb(light, light, light)).to_u8_array()
            }));
        levels += 1;
        let (halves, []) = level.as_chunks::<2>() else {
            break; // The last is one texel.
        };
        level = (halves.iter())
            .map(|[one, other]| f32::midpoint(*one, *other))
            .collect();
    }
    let size = Extent3d {
        width: TEXELS,
        height: 1,
        depth_or_array_layers: 1,
    };
    let mut image = Image::new_uninit(
        size,
        TextureDimension::D2,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.data = Some(texels);
    image.texture_descriptor.mip_level_count = levels;
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        // Resolution: as fine as a face seen along needs.
        anisotropy_clamp: 16,
        ..ImageSamplerDescriptor::linear()
    });
    image
}

/// `faces`, of a body that stands at `stands`, as one mesh in its frame, `over` metres over the plane. `lines` is the
/// way across the lines in the world, as long as there are lines to a metre: they run on from body to body.
pub(super) fn mesh(
    faces: &[Face],
    plane: CutPlane,
    over: f32,
    stands: Affine3A,
    lines: Vec3,
) -> Mesh {
    let own = stands.inverse();
    let normal = own.transform_vector3(plane.out).normalize();
    let (mut places, mut across, mut triangles) = (Vec::new(), Vec::new(), Vec::new());
    for face in faces {
        let first = places.len() as u32;
        places.extend((face.corners.iter()).map(|&at| own.transform_point3(at + plane.out * over)));
        across.extend(face.corners.iter().map(|at| [at.dot(lines), 0.5]));
        triangles.extend((face.triangles.iter().flatten()).map(|corner| first + corner));
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![normal; places.len()])
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, places)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, across)
    .with_inserted_indices(Indices::U32(triangles))
}

/// One triangle as a cut face is laid out, for the warm-up.
pub(super) fn specimen() -> Mesh {
    let face = Face {
        corners: vec![Vec3::ZERO, Vec3::X, Vec3::Y],
        triangles: vec![[0, 1, 2]],
    };
    let plane = CutPlane {
        out: Vec3::Z,
        at: 0.0,
    };
    mesh(&[face], plane, 0.0, Affine3A::IDENTITY, Vec3::X)
}

#[cfg(test)]
mod tests {
    use bevy::mesh::VertexAttributeValues;

    use super::*;

    /// A cut face lies in the plane wherever its body stands, looks out of the tank as it is lit and as it is wound, and one
    /// of a later material lies over the rest. Mutants: the body's frame left out, a face lit or seen from inside, two
    /// materials in one plane, which flicker.
    #[test]
    fn a_cut_face_lies_in_the_plane_and_looks_out() {
        // Fixtures: any plane, and a body that is turned and off the middle.
        let plane = CutPlane {
            out: Vec3::X,
            at: 2.0,
        };
        let stands = Affine3A::from_rotation_translation(
            Quat::from_euler(EulerRot::XYZ, 0.4, 1.1, -0.7),
            Vec3::new(1.0, -3.0, 0.5),
        );
        let face = Face {
            corners: [Vec3::ZERO, Vec3::Y, Vec3::Z]
                .map(|at| at + Vec3::X * 2.0)
                .to_vec(),
            triangles: vec![[0, 1, 2]],
        };
        let laid = mesh(&[face], plane, OVER, stands, Vec3::Y);
        let three = |of| {
            let values = laid
                .attribute(of)
                .and_then(VertexAttributeValues::as_float3);
            values
                .expect("it has them")
                .iter()
                .map(|&at| Vec3::from(at))
        };
        let places = three(Mesh::ATTRIBUTE_POSITION).map(|at| stands.transform_point3(at));
        let places: Vec<Vec3> = places.collect();
        assert!(
            places.iter().all(|at| (at.x - 2.0 - OVER).abs() < 1e-5),
            "{places:?}"
        );
        let mut normals = three(Mesh::ATTRIBUTE_NORMAL).map(|at| stands.transform_vector3(at));
        assert!(normals.all(|normal| normal.abs_diff_eq(Vec3::X, 1e-5)));
        let [a, b, c] = places[..] else {
            panic!("the fixture's three");
        };
        assert!((b - a).cross(c - a).x > 0.0);
    }
}
