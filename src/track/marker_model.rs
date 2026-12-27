//! The track's pin and face datums, measured synchronously from the sim artifact.
//!
//! The listed shoes' pin markers define the pitch and the one frame every shoe is laid in;
//! [`LINK_BOX`] defines the inner and lateral faces; the lowest point of any listed shoe is the
//! ground face, the SOLE. Running-gear membership and contact geometry come from the tank sheet and
//! its declared axle nodes, through `rig_geom`. No loaded view geometry supplies simulation
//! construction, and the view takes its pins from here ([`DerivedModel::pins`]).

use std::collections::HashMap;
use std::path::Path;

use bevy::math::{Mat4, Quat, Vec3};

use crate::spec::ShoeSpec;

/// The space a shoe fills on the belt, the source of its lateral and inner faces: a child of the
/// listed shoe it stands about. One name in every model, for it serves every shoe of the track.
pub(crate) const LINK_BOX: &str = "Link_Box";

/// Resolution: how far (m) a shoe's pin may stand from the first shoe's before they make two pin
/// lines. DERIVED: `f32` holds a place 3 m out to 2.4e-7 m, and an export composes a marker's place
/// with its shoe's inverse, a few such roundings; this is past them all, and a step no eye finds.
const PIN_SLACK_M: f32 = 1e-5;

/// Where a shoe's two pins stand in its mesh's own frame (m).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShoePins {
    pub start: Vec3,
    pub end: Vec3,
}

/// Everything the derived geometry needs, read out of the model (all lengths in metres, side-plane
/// centres as `(z, y)` in the glTF frame the blueprint's wheel positions also use).
///
/// Lateral (`x`) fields describe the right-facing shoe. `RigGeom` places it on the sheet's
/// independent pin planes and mirrors it on the left.
#[derive(Clone, Copy)]
pub struct DerivedModel {
    /// The pins every listed shoe shares: one belt has one pin line, and so one frame.
    pub pins: ShoePins,
    /// Link pitch = the pin-to-pin span measured IN THE SIDE PLANE.
    pub pitch: f32,
    /// Measured pin-centre → inner-face offset (stands the track off the wheels/sprocket), from
    /// `Link_Box`'s `+y` radial face.
    pub pin_to_inner: f32,
    /// Measured pin-centre → ground-face offset: down to the lowest point of any listed shoe, its
    /// sole, what stands on hard ground and sinks first into soft. `−y` is OUTER in the model's
    /// frame: the shoe hangs below the pin line, past the box's own `−y` face, which stops at the
    /// hinge knuckles. A raw minimum, like the box's faces: one stray
    /// vertex below the sole moves it.
    pub pin_to_outer: f32,
    /// The track's lateral median plane = |x| of the PIN markers. This is the plane the 2-D route
    /// lives in, and it is NOT where the shoe is centred — see [`Self::link_center_x`].
    pub plane_x: f32,
    /// Shoe width (m), lateral = `Link_Box`'s lateral extent.
    pub width: f32,
    /// Inboard lateral face of the shoe (m, right side) — `Link_Box`'s minimum `x`.
    pub lateral_min: f32,
    /// Outboard lateral face of the shoe (m, right side) — `Link_Box`'s maximum `x`.
    pub lateral_max: f32,
    /// The shoe's OWN lateral centre (m, right side) — the datum to RENDER the link at.
    ///
    /// Distinct from [`Self::plane_x`] on purpose: a shoe need not be laterally symmetric about its
    /// pins. `plane_x ± width/2` is therefore the WRONG construction for anything lateral — use
    /// [`Self::lateral_min`]/[`Self::lateral_max`], which carry the real asymmetry, and this for the
    /// centre.
    pub link_center_x: f32,
    /// Hull mass (RON), supplying nominal ground pressure and spring-rate readouts.
    pub mass: f32,
}

impl DerivedModel {
    /// Measure the listed `shoes` and the box in the model file at `path`, or ABORT naming the file
    /// and everything wrong with it. No substitute geometry exists: one would drive a different
    /// tank from the one on screen while it looked like it worked. `mass` is the one input that is
    /// not geometry.
    pub(crate) fn build(mass: f32, shoes: &[ShoeSpec], path: &Path) -> Self {
        Self::from_markers(mass, shoes, path).unwrap_or_else(|faults| {
            panic!(
                "{}: the track cannot be measured off this model:\n{}",
                path.display(),
                faults.join("\n")
            )
        })
    }

    /// The measured model, or everything wrong with the file, each fault naming its field or node
    /// and the fix.
    fn from_markers(mass: f32, shoes: &[ShoeSpec], path: &Path) -> Result<Self, Vec<String>> {
        let gltf::Gltf { document, mut blob } = gltf::Gltf::open(path)
            .map_err(|error| vec![format!("glb unreadable: {error}; export it again")])?;
        let mut buffers: Vec<Vec<u8>> = Vec::new();
        for buffer in document.buffers() {
            match buffer.source() {
                gltf::buffer::Source::Bin => buffers.push(blob.take().ok_or_else(|| {
                    vec!["no binary chunk; export a self-contained glb".to_owned()]
                })?),
                gltf::buffer::Source::Uri(_) => {
                    return Err(vec![
                        "a buffer lives outside the file; export a self-contained glb".into(),
                    ]);
                }
            }
        }
        let scene = document
            .scenes()
            .next()
            .ok_or_else(|| vec!["no scene; export an active one".to_owned()])?;
        let model = Placed::new(&scene, &buffers);

        // Every lookup is collected rather than `?`-ed, so one report names the whole gap.
        let mut faults = Vec::new();
        let read: Vec<Shoe> = (shoes.iter().enumerate())
            .filter_map(|(index, shoe)| {
                (model.shoe(index, shoe).map_err(|own| faults.extend(own))).ok()
            })
            .collect();
        let link_box = model.link_box(shoes).map_err(|own| faults.extend(own));
        if !faults.is_empty() {
            return Err(faults);
        }
        let link_box = link_box.expect("a box that cannot be read is a fault");
        let first = (read.first()).expect("`TankSpec::validate` refuses an empty shoe list");
        for (index, shoe) in read.iter().enumerate().skip(1) {
            for (part, own, shared) in [
                ("pin_start", shoe.pins.start, first.pins.start),
                ("pin_end", shoe.pins.end, first.pins.end),
            ] {
                let off = own.distance(shared);
                if off > PIN_SLACK_M {
                    faults.push(format!(
                        "track.shoes[{index}].{part}: the marker stands at {own} in its shoe's mesh, \
                         {off} m from the first shoe's at {shared}; a belt has one pin line, so move \
                         the mesh to its pins and give both shoes the same markers"
                    ));
                }
            }
        }

        // PITCH, in the side plane only. A pin is a CYLINDER spanning the shoe's width: every point
        // along its axis is equally "the pin", so the marker's lateral x is abstract — the artist
        // drops it anywhere along the bore. Projecting x out makes the number depend only on what a
        // pitch IS: the pin-to-pin spacing measured around the loop, which lives in the side plane.
        let [p0, p1] =
            [first.pins.start, first.pins.end].map(|pin| first.place.transform_point3(pin));
        let pitch = super::derive::pitch_from_pins(p0.with_x(0.0), p1.with_x(0.0));
        let pin_mid = (p0 + p1) * 0.5;

        // Shoes share one frame on the belt, so each of them, and the box, is measured where the
        // first lies, wherever the model keeps it.
        let sole = (read.iter())
            .flat_map(|shoe| &shoe.vertices)
            .map(|&vertex| first.place.transform_point3(vertex).y)
            .fold(f32::INFINITY, f32::min);
        let (lo, hi) = (link_box.iter())
            .map(|&vertex| first.place.transform_point3(vertex))
            .fold(
                (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)),
                |(lo, hi), vertex| (lo.min(vertex), hi.max(vertex)),
            );

        let model = Self {
            pins: first.pins,
            pitch,
            pin_to_inner: hi.y - pin_mid.y,
            pin_to_outer: pin_mid.y - sole,
            plane_x: pin_mid.x.abs(),
            width: hi.x - lo.x,
            lateral_min: lo.x,
            lateral_max: hi.x,
            link_center_x: (lo.x + hi.x) * 0.5,
            mass,
        };
        for (datum, value) in [
            ("the pin pitch", model.pitch),
            ("the inner face's height over the pins", model.pin_to_inner),
            ("the sole's depth under the pins", model.pin_to_outer),
            ("the width of `Link_Box`", model.width),
        ] {
            if !value.is_finite() || value <= 0.0 {
                faults.push(format!(
                    "{datum} is {value} m, not finite and positive; place the pin markers between the \
                     shoe's faces, one pitch apart along the belt"
                ));
            }
        }
        if faults.is_empty() {
            Ok(model)
        } else {
            Err(faults)
        }
    }
}

/// One listed shoe: its pins and vertices in its mesh's own frame, and that frame's place in the
/// model.
struct Shoe {
    pins: ShoePins,
    vertices: Vec<Vec3>,
    place: Mat4,
}

/// A scene's named nodes, each with its place in the model frame, over the buffers its meshes read.
/// Names are unique: the bake, which reads this file first, refuses a repeated one.
struct Placed<'a> {
    nodes: HashMap<&'a str, (gltf::Node<'a>, Mat4)>,
    buffers: &'a [Vec<u8>],
}

impl<'a> Placed<'a> {
    fn new(scene: &gltf::Scene<'a>, buffers: &'a [Vec<u8>]) -> Self {
        let mut nodes = HashMap::new();
        let mut stack: Vec<_> = scene.nodes().map(|node| (node, Mat4::IDENTITY)).collect();
        while let Some((node, parent)) = stack.pop() {
            let place = parent * node_matrix(&node);
            stack.extend(node.children().map(|child| (child, place)));
            if let Some(name) = node.name() {
                nodes.insert(name, (node, place));
            }
        }
        Self { nodes, buffers }
    }

    /// Node `name` and its place.
    fn node(&self, name: &str) -> Result<&(gltf::Node<'a>, Mat4), String> {
        (self.nodes.get(name))
            .ok_or_else(|| format!("no node is named `{name}`; export it, or correct its name"))
    }

    /// The vertices of the mesh on `node`, which is named `name`, in the mesh's own frame.
    fn vertices(&self, name: &str, node: &gltf::Node) -> Result<Vec<Vec3>, String> {
        let mut vertices: Vec<Vec3> = Vec::new();
        for primitive in node.mesh().iter().flat_map(gltf::Mesh::primitives) {
            let reader =
                primitive.reader(|buffer| self.buffers.get(buffer.index()).map(Vec::as_slice));
            vertices.extend(
                reader
                    .read_positions()
                    .into_iter()
                    .flatten()
                    .map(Vec3::from),
            );
        }
        if vertices.len() < 3 || !vertices.iter().all(|vertex| vertex.is_finite()) {
            return Err(format!(
                "`{name}` holds no mesh of finite vertices; export its geometry on that node"
            ));
        }
        Ok(vertices)
    }

    /// The vertices of [`LINK_BOX`] in the frame of the one of `shoes` that holds it, or all that is
    /// wrong with it. Loose in the file, or under another node, it would stand about a shoe nothing
    /// names, and move the track sideways by as much as that shoe is kept from the first.
    fn link_box(&self, shoes: &[ShoeSpec]) -> Result<Vec<Vec3>, Vec<String>> {
        let (node, _) = self.node(LINK_BOX).map_err(|fault| vec![fault])?;
        let mut faults = Vec::new();
        let vertices = (self.vertices(LINK_BOX, node)).map_err(|fault| faults.push(fault));
        let held = (shoes.iter())
            .filter_map(|shoe| self.nodes.get(shoe.node.as_str()))
            .any(|(shoe, _)| shoe.children().any(|child| child.index() == node.index()));
        if !held {
            faults.push(format!(
                "`{LINK_BOX}` is no direct child of a shoe `track.shoes` lists; parent it to the \
                 shoe it stands about"
            ));
        }
        let place = node_matrix(node);
        match vertices {
            Ok(vertices) if faults.is_empty() => Ok((vertices.into_iter())
                .map(|vertex| place.transform_point3(vertex))
                .collect()),
            _ => Err(faults),
        }
    }

    /// Shoe `index` of the sheet's list, or all that is wrong with it. A node the file lacks says
    /// nothing of its pins.
    fn shoe(&self, index: usize, shoe: &ShoeSpec) -> Result<Shoe, Vec<String>> {
        let named = |part: &str, fault: String| format!("track.shoes[{index}].{part}: {fault}");
        let (node, place) = (self.node(&shoe.node)).map_err(|fault| vec![named("node", fault)])?;
        let mut faults = Vec::new();
        let vertices =
            (self.vertices(&shoe.node, node)).map_err(|fault| faults.push(named("node", fault)));
        let [start, end] = [
            ("pin_start", &shoe.pin_start),
            ("pin_end", &shoe.pin_end),
        ]
        .map(|(part, name)| {
            let marker = node.children().find(|child| child.name() == Some(name.as_str()));
            let pin = marker.map(|marker| node_matrix(&marker).w_axis.truncate());
            let pin = pin.filter(|pin| pin.is_finite());
            if pin.is_none() {
                let fault = format!(
                    "`{name}` is no direct child of `{}` at a finite place; parent the pin marker \
                     to its own shoe",
                    shoe.node
                );
                faults.push(named(part, fault));
            }
            pin
        });
        // The view builds the shoe's frame on this span, in the mesh's own axes.
        if let (Some(start), Some(end)) = (start, end)
            && (start - end).with_x(0.0).length() <= 0.0
        {
            faults.push(named(
                "pin_end",
                "the marker lies on the start pin's axis; place it one pitch along the belt".into(),
            ));
        }
        match (vertices, start, end) {
            (Ok(vertices), Some(start), Some(end)) if faults.is_empty() => Ok(Shoe {
                pins: ShoePins { start, end },
                vertices,
                place: *place,
            }),
            _ => Err(faults),
        }
    }
}

/// glTF node local transform → matrix (Matrix form, or composed from the decomposed TRS).
pub(crate) fn node_matrix(node: &gltf::Node) -> Mat4 {
    match node.transform() {
        gltf::scene::Transform::Matrix { matrix } => Mat4::from_cols_array_2d(&matrix),
        gltf::scene::Transform::Decomposed {
            translation,
            rotation,
            scale,
        } => Mat4::from_scale_rotation_translation(
            Vec3::from(scale),
            Quat::from_array(rotation),
            Vec3::from(translation),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bake::fixture::{self, Node, solid};
    use crate::geometry_lod::certificate::{TrioMember, member_path};

    /// FIXTURE: half a pitch (m).
    const HALF: f32 = 0.05;

    /// FIXTURE: the shoe `name` kept at `place`, its sole `sole` below its pins and its end pin at
    /// `end`, in metres.
    fn shoe(name: &str, place: [f32; 3], sole: f32, end: [f32; 3]) -> [Node; 3] {
        [
            Node::new(name)
                .at(place)
                .holding(solid("Steel", [0.0, -sole, 0.0])),
            Node::new(&format!("{name}_Start"))
                .child_of(name)
                .at([0.0, 0.0, HALF]),
            Node::new(&format!("{name}_End")).child_of(name).at(end),
        ]
    }

    const END: [f32; 3] = [0.0, 0.0, -HALF];

    /// The box about the shoe `holder`, whose pins it does not centre on.
    fn link_box(holder: &str) -> Node {
        Node::new(LINK_BOX)
            .child_of(holder)
            .holding(solid("Steel", [-0.2, -0.02, -HALF]))
    }

    fn measure(
        nodes: impl IntoIterator<Item = Node>,
        list: &[&str],
    ) -> Result<DerivedModel, String> {
        let nodes: Vec<Node> = nodes.into_iter().collect();
        let asset = fixture::write("shoes", &nodes, "");
        let list: Vec<ShoeSpec> = list.iter().map(|name| ShoeSpec::fixture(name)).collect();
        DerivedModel::from_markers(1.0, &list, &asset.glb).map_err(|faults| faults.join("\n"))
    }

    /// One read of a broken export names all of it, by field or node, so an artist repairs it in one
    /// pass: here a shoe with no mesh and both markers loose, a listed shoe the file lacks, and no box.
    #[test]
    fn a_broken_model_names_everything_it_lacks() {
        let model = [
            Node::new("Hull").holding(solid("Steel", [0.0; 3])),
            Node::new("A"),
            Node::new("A_Start").at([0.0, 0.0, HALF]),
            Node::new("A_End").at(END),
        ];
        let fault = measure(model, &["A", "B"])
            .err()
            .expect("nothing of this model can be measured");
        for named in [
            "track.shoes[0].node",
            "track.shoes[0].pin_start",
            "track.shoes[0].pin_end",
            "track.shoes[1].node",
            "`B`",
            LINK_BOX,
        ] {
            assert!(fault.contains(named), "{named}: {fault}");
        }
    }

    /// Every link is laid by one frame, so a shoe whose own pins stand elsewhere in its mesh would be
    /// drawn off the pin line. It is refused by field; a round trip's rounding is not.
    #[test]
    fn a_second_pin_line_is_refused() {
        let pair = |end: [f32; 3]| {
            let shoes = shoe("A", [0.0; 3], 0.03, END).into_iter();
            measure(
                shoes
                    .chain(shoe("B", [0.0, 0.0, 2.0], 0.03, end))
                    .chain([link_box("A")]),
                &["A", "B"],
            )
        };
        let rounded = [0.0, PIN_SLACK_M / 2.0, -HALF];
        assert!(pair(rounded).is_ok());
        let fault = pair([0.0, 0.0, -HALF - 0.001])
            .err()
            .expect("two pitches make no belt");
        assert!(
            fault.contains("track.shoes[1].pin_end") && !fault.contains("pin_start"),
            "{fault}"
        );
    }

    /// A place in the file is no place on the belt: the belt stands on the lowest shoe of the list
    /// whichever entry it is, and the box gives its faces whichever shoe holds it, wherever the
    /// model keeps the shoes. The drawn track, the grip columns and the hard stop take their lateral
    /// place from the box. Mutant: the sole or the box measured where its own shoe is kept.
    #[test]
    fn the_belts_faces_are_measured_in_the_shoes_one_frame() {
        for (list, holder) in [(["A", "B"], "A"), (["A", "B"], "B"), (["B", "A"], "A")] {
            let shoes = shoe("A", [1.0, 0.2, 0.0], 0.03, END).into_iter();
            let model = measure(
                shoes
                    .chain(shoe("B", [1.5, 0.3, 2.0], 0.05, END))
                    .chain([link_box(holder)]),
                &list,
            )
            .unwrap_or_else(|fault| panic!("{fault}"));
            // FIXTURE: the box's solid is a metre along each axis from its corner.
            for (face, measured, built) in [
                ("sole", model.pin_to_outer, 0.05),
                ("inner", model.pin_to_inner, 0.98),
                ("inboard", model.lateral_min - model.plane_x, -0.2),
                ("outboard", model.lateral_max - model.plane_x, 0.8),
            ] {
                assert!(
                    (measured - built).abs() < 1e-5,
                    "{list:?}, the box on {holder}: {face} {measured} m from the pins"
                );
            }
        }
    }

    /// A box no listed shoe holds has no place on the belt, and pins that stand on one axis give the
    /// belt no pitch: each is refused by name, at load.
    #[test]
    fn a_loose_box_and_coincident_pins_are_refused() {
        let loose = Node::new(LINK_BOX).holding(solid("Steel", [-0.2, -0.02, -HALF]));
        let on_one_axis = [0.3, 0.0, HALF]; // A pin is a cylinder: its lateral place says nothing.
        for (end, held, named) in [
            (END, loose, LINK_BOX),
            (on_one_axis, link_box("A"), "track.shoes[0].pin_end"),
        ] {
            let nodes = shoe("A", [0.0; 3], 0.03, end).into_iter().chain([held]);
            let fault = measure(nodes, &["A"]).err().expect(named);
            assert!(
                fault.contains(named) && fault.lines().count() == 1,
                "{fault}"
            );
        }
    }

    /// THE DRAWN SHOES STAND ON THE SIM'S GROUND FACE, ON THE SIM'S PINS. The view draws its own
    /// file's shoes about the pins measured here from the sim file, and the prints stamp them down to
    /// that sole. Read from both files of every shipped kind, so a sim artifact that drifts from the
    /// drawn one fails.
    #[test]
    fn a_view_file_measures_as_its_sim_file_does() {
        for kind in crate::kind::shipped_kinds() {
            let read = |member| {
                let path = member_path(&crate::assets::asset_root(), &kind.id().tank, member);
                DerivedModel::build(1.0, &kind.sheet().track.shoes, &path)
            };
            let (view, sim) = (read(TrioMember::View), read(TrioMember::Sim));
            assert_eq!(view.pins, sim.pins, "{}", kind.id());
            assert_eq!(view.pin_to_outer, sim.pin_to_outer, "{}", kind.id());
        }
    }

    /// A model that cannot be read stops the load, naming its file: nothing stands in for it.
    #[test]
    fn an_unreadable_glb_aborts_the_build() {
        let abort = std::panic::catch_unwind(|| {
            DerivedModel::build(
                1.0,
                &[ShoeSpec::fixture("A")],
                Path::new("no/such/tank.glb"),
            )
        });
        let payload = abort.err().expect("must abort");
        let text = payload.downcast_ref::<String>().expect("a formatted panic");
        assert!(
            text.contains("glb unreadable") && text.contains("no/such/tank.glb"),
            "{text}"
        );
    }
}
