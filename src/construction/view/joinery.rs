//! A house's windows and doors, drawn alone: nothing of the game's meets them. Stand-ins, the panes for glass
//! that a round meets (#609), the doors for leaves of the construction's own timber.
//!
//! Each is drawn while every law chunk it is fixed to stands, and nowhere after: no piece takes one along. The
//! doors that stand ajar, the panes that are gone and a door's colour go by the construction's number on the map
//! ([`set_of`]), so houses side by side differ and every start shows the same.

use std::hash::BuildHasher;

use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::platform::hash::FixedHasher;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;

use super::*;
use crate::checked::Positive;
use crate::terrain_shadow::{SHADOWED_STANDARD_SHADER, TerrainShadow, TerrainShadowUniform};
use crate::vfx::construction_joinery;

/// The joinery of a dressing as authored.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct JoineryFile {
    /// What its wood shows: planks side by side, upright in the picture.
    visual: Layer,
    /// The width of one of them, m.
    plank_m: Sourced<Positive>,
    windows_srgb: Sourced<Vec3>,
    /// A house's doors are all of one of them, and its joinery stands in as many ways as there are.
    doors_srgb: Sourced<Vec<Vec3>>,
    fittings: Vec<FittingFile>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FittingFile {
    is: Is,
    /// The middle of its opening's foot, construction metres: of a window on the wall's outer face, of a door in the
    /// wall's middle.
    foot: Vec3,
    /// Which way that wall faces.
    faces: Vec3,
    /// The opening's width and height.
    size_m: Vec2,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
enum Is {
    Window,
    /// A leaf that opens inwards on its hinges.
    Door {
        hinges: Hand,
    },
}

/// Seen from where the wall faces.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
enum Hand {
    Left,
    Right,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Joinery {
    visual: Layer,
    plank_m: f32,
    /// Vertex colours, the doors' one a set.
    windows: [f32; 4],
    doors: Vec<[f32; 4]>,
    fittings: Vec<Fitting>,
}

/// A window or a door in its opening.
#[derive(Debug, Clone, PartialEq)]
struct Fitting {
    is: Is,
    /// From its own frame to the construction's: x to the right, y up and z out of the wall, from its foot.
    hangs: Isometry3d,
    size: Vec2,
    /// The law chunks it is fixed to.
    held_by: Vec<usize>,
}

/// Resolution: how far into the wall about its opening it is asked what holds a fitting, m: under a brick's
/// width, so that the narrowest pier answers.
const HOLD_M: f32 = 0.1;

/// Which of `sets` the construction `number` wears. It goes on by one more after every round of them, since a
/// visual's wash goes round with the number as well ([`crate::construction_surface`]).
fn set_of(number: u16, sets: usize) -> usize {
    let number = usize::from(number);
    (number + number / sets) % sets
}

/// A number in [0, 1) that `of` alone says.
pub(super) fn told(of: (usize, usize, usize)) -> f32 {
    (FixedHasher.hash_one(of) >> 40) as f32 / (1 << 24) as f32
}

/// What a mesh of the joinery is made of: each has a material of its own.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Matter {
    Wood,
    Glass,
}

impl Joinery {
    /// Refuses joinery without a door's colour, a wall that does not face level, an opening too small for its frame,
    /// one whose wall is not beside it ([`holder`]), and what [`tint`] refuses.
    pub(super) fn resolve(file: &JoineryFile, layout: &Layout) -> Result<Self, String> {
        let doors = (file.doors_srgb.0.iter())
            .map(|&srgb| tint("crown.doors_srgb", srgb))
            .collect::<Result<Vec<_>, String>>()?;
        if doors.is_empty() {
            return Err("crown.doors_srgb: name one colour at least".into());
        }
        Ok(Self {
            visual: file.visual,
            plank_m: file.plank_m.0.0,
            windows: tint("crown.windows_srgb", file.windows_srgb.0)?,
            doors,
            fittings: (file.fittings.iter().enumerate())
                .map(|(k, fitting)| {
                    Fitting::resolve(fitting, layout)
                        .map_err(|error| format!("crown.fittings[{k}]: {error}"))
                })
                .collect::<Result<_, String>>()?,
        })
    }

    /// Per fitting, whether all that holds it stands in `shape`.
    fn stand(&self, shape: &Shape) -> Vec<bool> {
        let standing = |&c: &usize| shape.fate[c] == Fate::Standing;
        (self.fittings.iter())
            .map(|fitting| fitting.held_by.iter().all(standing))
            .collect()
    }

    /// What `set` draws in `matter` of the fittings that `stand`; `None` for nothing.
    fn mesh(&self, matter: Matter, set: usize, stand: &[bool]) -> Option<Mesh> {
        let standing = (self.fittings.iter().enumerate())
            .zip(stand)
            .filter_map(|(fitting, stands)| stands.then_some(fitting));
        match matter {
            Matter::Wood => {
                let mut faces = Faces::default();
                for (k, fitting) in standing {
                    fitting.wood(&mut faces, self, (set, k));
                }
                (!faces.indices.is_empty()).then(|| faces.mesh())
            }
            Matter::Glass => {
                let mut panes = Panes::default();
                for (k, fitting) in standing {
                    fitting.glass(&mut panes, (set, k));
                }
                (!panes.indices.is_empty()).then(|| panes.mesh())
            }
        }
    }
}

impl Fitting {
    fn resolve(file: &FittingFile, layout: &Layout) -> Result<Self, String> {
        let look = construction_joinery();
        let (out, size) = (file.faces, file.size_m);
        if !out.is_normalized() || out.y != 0.0 {
            return Err("faces: author a level unit direction".into());
        }
        let least = match file.is {
            Is::Window => look.frame_wide_m,
            Is::Door { .. } => 2.0 * look.jamb_wide_m,
        };
        if size.min_element() <= least {
            return Err(format!("size_m: its frame alone is {least} m wide"));
        }
        let right = Vec3::Y.cross(out);
        let hangs = Isometry3d::new(
            file.foot,
            Quat::from_mat3(&Mat3::from_cols(right, Vec3::Y, out)),
        );
        let aside = size.x / 2.0 + HOLD_M;
        let held_at = match file.is {
            Is::Window => [-1.0, 1.0].map(|hand| Vec3::new(hand * aside, size.y / 2.0, -HOLD_M)),
            Is::Door { hinges } => {
                [0.25, 0.75].map(|up| Vec3::new(hinges.sign() * aside, size.y * up, 0.0))
            }
        };
        let mut held_by = (held_at.into_iter())
            .map(|at| holder("the wall beside it", hangs * at, layout))
            .collect::<Result<Vec<_>, String>>()?;
        held_by.dedup();
        Ok(Self {
            is: file.is,
            hangs,
            size,
            held_by,
        })
    }

    /// Its frame, bars and leaf, the `own.1`-th fitting of the set `own.0`.
    fn wood(&self, faces: &mut Faces, joinery: &Joinery, own: (usize, usize)) {
        let look = construction_joinery();
        let (half, high) = (self.size.x / 2.0, self.size.y);
        let mut nth = 0;
        let mut stick = |stands: Isometry3d, low: Vec3, end: Vec3, grain: Vec3, tint| {
            // Every stick shows another place of the picture.
            let of = |axis| told((own.1, nth, axis));
            // Along the grain any; across it a plank's middle, so that no seam runs down a bar.
            let shift = Vec2::new(((of(0) * 8.0).floor() + 0.5) * joinery.plank_m, of(1));
            faces.planks(joinery.visual, stands, (low, end), (grain, shift), tint);
            nth += 1;
        };
        match self.is {
            Is::Window => {
                let mut stick = |low: Vec3, end: Vec3, grain| {
                    stick(self.hangs, low, end, grain, joinery.windows);
                };
                let (over, front) = (look.frame_wide_m / 2.0, look.frame_proud_m);
                let back = front - look.frame_deep_m;
                for hand in [-half, half] {
                    stick(
                        Vec3::new(hand - over, 0.0, back),
                        Vec3::new(hand + over, high + over, front),
                        Vec3::Y,
                    );
                }
                for (low, end) in [(0.0, over), (high - over, high + over)] {
                    stick(
                        Vec3::new(over - half, low, back),
                        Vec3::new(half - over, end, front),
                        Vec3::X,
                    );
                }
                stick(
                    Vec3::new(-half - look.sill_past_m, -look.sill_high_m, back),
                    Vec3::new(half + look.sill_past_m, 0.0, front + look.sill_out_m),
                    Vec3::X,
                );
                // The casements stand back in their frame, a bar's own depth about the glass.
                let glass = self.glass_m();
                let (post, bar) = (look.post_m / 2.0, look.bar_m / 2.0);
                stick(
                    Vec3::new(-post, over, glass - post),
                    Vec3::new(post, high - over, glass + post),
                    Vec3::Y,
                );
                for row in 1..look.rows {
                    let at = high * row as f32 / look.rows as f32;
                    stick(
                        Vec3::new(over - half, at - bar, glass - bar),
                        Vec3::new(half - over, at + bar, glass + bar),
                        Vec3::X,
                    );
                }
            }
            Is::Door { hinges } => {
                let tint = joinery.doors[own.0];
                let (deep, jamb) = (look.jamb_deep_m / 2.0, look.jamb_wide_m);
                for low in [-half, half - jamb] {
                    stick(
                        self.hangs,
                        Vec3::new(low, 0.0, -deep),
                        Vec3::new(low + jamb, high, deep),
                        Vec3::Y,
                        tint,
                    );
                }
                // Turned about its hinges, on the side it opens to.
                let of = |what| told((own.0, own.1, what));
                let (least, most) = look.ajar_deg;
                let ajar = if of(0) < look.ajar {
                    least + (most - least) * of(1)
                } else {
                    0.0
                };
                let (hand, thick) = (hinges.sign(), look.leaf_m / 2.0);
                let pin = Vec3::new(hand * (half - jamb), 0.0, -thick);
                let turned = Quat::from_rotation_y(-hand * ajar.to_radians());
                let wide = -hand * 2.0 * (half - jamb);
                stick(
                    self.hangs * Isometry3d::new(pin, turned),
                    Vec3::new(wide.min(0.0), 0.0, 0.0),
                    Vec3::new(wide.max(0.0), high, 2.0 * thick),
                    Vec3::Y,
                    tint,
                );
            }
        }
    }

    /// Where a window's panes stand on its z, m: in the middle of its frame's depth.
    fn glass_m(&self) -> f32 {
        let look = construction_joinery();
        look.frame_proud_m - look.frame_deep_m / 2.0
    }

    /// Its panes that are left, two to a row; the bars cover their edges.
    fn glass(&self, panes: &mut Panes, (set, k): (usize, usize)) {
        let Is::Window = self.is else {
            return; // A door holds none.
        };
        let look = construction_joinery();
        let (half, tall) = (self.size.x / 2.0, self.size.y / look.rows as f32);
        for nth in 0..2 * look.rows as usize {
            let of = |what| told((set, k, 3 * nth + what));
            if of(0) < look.panes_gone {
                continue;
            }
            // No old pane hangs true, so each mirrors another place of the sky.
            let [across, up] = [of(1), of(2)].map(|lean| {
                let most = look.pane_lean_deg.to_radians();
                most * (2.0 * lean - 1.0)
            });
            let low = Vec3::new(
                (nth % 2) as f32 * half - half,
                (nth / 2) as f32 * tall,
                self.glass_m(),
            );
            let (wide, high) = (Vec3::X * half, Vec3::Y * tall);
            panes.add(
                [low, low + wide, low + wide + high, low + high].map(|at| self.hangs * at),
                self.hangs.rotation * Vec3::new(across, up, 1.0).normalize(),
            );
        }
    }
}

impl Hand {
    fn sign(self) -> f32 {
        match self {
            Self::Left => -1.0,
            Self::Right => 1.0,
        }
    }
}

impl Faces {
    /// The box from `low` to `end` in the frame that `stands` gives, of the planks of `visual` along `grain`, one
    /// of that frame's axes. Their picture lies about its middle, moved by `shift`, m.
    fn planks(
        &mut self,
        visual: Layer,
        stands: Isometry3d,
        (low, end): (Vec3, Vec3),
        (grain, shift): (Vec3, Vec2),
        tint: [f32; 4],
    ) {
        let shown = Shown::Laid {
            coat: visual,
            bare: visual,
        };
        let half = (end - low) / 2.0;
        for n in [Vec3::X, Vec3::Y, Vec3::Z]
            .into_iter()
            .flat_map(|n| [n, -n])
        {
            // The picture's planks stand upright, so its up runs along the grain; of an end, any way.
            let along = if n.dot(grain) == 0.0 {
                grain
            } else {
                grain.yzx()
            };
            let (t, b) = (along.cross(n), along);
            let first =
                u32::try_from(self.positions.len()).expect("a construction's mesh fits u32");
            for (right, up) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let at = half * (n + t * right + b * up);
                self.positions.push((stands * (low + half + at)).to_array());
                self.normals.push((stands.rotation * n).to_array());
                self.tangents
                    .push((stands.rotation * t).extend(1.0).to_array());
                self.uvs.push([at.dot(t) + shift.x, -at.dot(b) + shift.y]);
                self.packs.push([shown.code(), 0.0]);
                self.colors.push(tint);
            }
            self.indices
                .extend([0, 1, 2, 0, 2, 3].map(|corner| first + corner));
        }
    }
}

/// Panes as they are added, and the one vertex layout they are drawn in.
#[derive(Default)]
struct Panes {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    indices: Vec<u32>,
}

impl Panes {
    fn add(&mut self, corners: [Vec3; 4], normal: Vec3) {
        let first = self.positions.len() as u32;
        self.positions.extend(corners.map(|at| at.to_array()));
        self.normals.extend([normal.to_array(); 4]);
        self.indices
            .extend([0, 1, 2, 0, 2, 3].map(|corner| first + corner));
    }

    fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
            .with_inserted_indices(Indices::U32(self.indices))
    }
}

/// One pane, in the layout of all.
pub(super) fn specimen() -> Mesh {
    let mut panes = Panes::default();
    let corners = [Vec3::ZERO, Vec3::X, Vec3::X + Vec3::Y, Vec3::Y];
    panes.add(corners, Vec3::Z);
    panes.mesh()
}

/// What the panes are drawn in.
pub(crate) type GlassMaterial = ExtendedMaterial<StandardMaterial, InHillShade>;

/// What Bevy's standard material wants to stand in the terrain shadow ([`TerrainShadow`]), and no more.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub(crate) struct InHillShade {
    #[texture(150, sample_type = "float", filterable = false)]
    pub(crate) terrain_shadow_field: Option<Handle<Image>>,
    #[uniform(151)]
    pub(crate) terrain_shadow: TerrainShadowUniform,
}

impl MaterialExtension for InHillShade {
    fn fragment_shader() -> ShaderRef {
        SHADOWED_STANDARD_SHADER.into()
    }
}

/// Dark, for a room is darker than the day, and mirrors the sky.
pub(crate) fn glass(terrain_shadow: &TerrainShadow) -> GlassMaterial {
    let look = construction_joinery();
    GlassMaterial {
        base: StandardMaterial {
            base_color: Color::srgb_from_array(look.glass_srgb.to_array())
                .with_alpha(look.glass_hides),
            perceptual_roughness: look.glass_roughness,
            alpha_mode: AlphaMode::Blend,
            cull_mode: None,
            double_sided: true,
            ..default()
        },
        extension: InHillShade {
            terrain_shadow_field: terrain_shadow.field.clone(),
            terrain_shadow: terrain_shadow.uniform,
        },
    }
}

/// Mounted by `world` beside the constructions' material, for the same reason
/// ([`crate::construction_surface::plugin`]).
pub(crate) fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<GlassMaterial>::default());
}

/// What the panes take of the light: they stand in shadow, and the sun shines through them into the room.
pub(super) const GLASS_SCOPE: VisualScope = VisualScope::BAKED_CASTER;

/// The joinery of a kind's whole constructions, each set's wood and glass.
#[derive(Debug, Clone)]
pub(crate) struct Sets {
    drawn: Vec<[Option<Handle<Mesh>>; 2]>,
    fittings: usize,
}

impl Sets {
    /// `None` for a kind that holds none.
    pub(crate) fn of(kind: &ConstructionKind, meshes: &mut Assets<Mesh>) -> Option<Self> {
        let joinery = kind.dressing().joinery()?;
        let whole = vec![true; joinery.fittings.len()];
        Some(Self {
            drawn: (0..joinery.doors.len())
                .map(|set| {
                    [Matter::Wood, Matter::Glass]
                        .map(|matter| Some(meshes.add(joinery.mesh(matter, set, &whole)?)))
                })
                .collect(),
            fittings: whole.len(),
        })
    }

    /// Hang the set of the construction `number`, whole, on its `root`.
    pub(crate) fn hang(&self, commands: &mut Commands, root: Entity, number: u16, look: &Look) {
        let set = set_of(number, self.drawn.len());
        let [wood, glass] = self.drawn[set].clone();
        let hung = |matter| Hung {
            matter,
            set,
            stand: vec![true; self.fittings],
        };
        let mut wooden = commands.spawn((
            ChildOf(root),
            Transform::IDENTITY,
            hung(Matter::Wood),
            MeshMaterial3d(look.surface.clone()),
            MeshTag::new(number.into()),
            crate::render_cost::CasterClass::Construction,
        ));
        if let Some(wood) = wood {
            wooden.insert(Mesh3d(wood));
        }
        let mut glazed = commands.spawn((
            ChildOf(root),
            Transform::IDENTITY,
            hung(Matter::Glass),
            MeshMaterial3d(look.glass.clone()),
            GLASS_SCOPE,
        ));
        if let Some(glass) = glass {
            glazed.insert(Mesh3d(glass));
        }
    }
}

/// The wood or the glass of a construction's joinery, a child of its root.
#[derive(Component)]
pub(super) struct Hung {
    matter: Matter,
    set: usize,
    /// Per fitting, whether it is drawn.
    stand: Vec<bool>,
}

/// Draw the joinery of a construction whose shown chunks moved anew, where what holds one of it went or came
/// back. As in [`redraw`], it holds a `Mesh3d` exactly while there is a face to draw.
pub(super) fn rehang(
    constructions: Query<
        (&Breakage, &ShownShape, &ShownOnPieces, &Children),
        Or<(Changed<ShownShape>, Changed<ShownOnPieces>)>,
    >,
    mut hung: Query<(&mut Hung, Has<Mesh3d>)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
) {
    for (breakage, shown, on_pieces, children) in &constructions {
        let Some(joinery) = breakage.kind.dressing().joinery() else {
            continue; // Its kind holds none.
        };
        let stand = joinery.stand(&drawn_shape(&shown.0, on_pieces));
        for child in children.iter() {
            let Ok((mut hung, drawn)) = hung.get_mut(child) else {
                continue; // The construction's own view, or a collider.
            };
            if hung.stand == stand {
                continue;
            }
            hung.stand.clone_from(&stand);
            match joinery.mesh(hung.matter, hung.set, &stand) {
                Some(mesh) => {
                    commands.entity(child).insert(Mesh3d(meshes.add(mesh)));
                }
                None if drawn => {
                    commands.entity(child).remove::<Mesh3d>();
                }
                None => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::construction::tests::shipped_kinds;
    use crate::construction::view::tests::shared_look;

    fn joined()
    -> impl Iterator<Item = (&'static std::sync::Arc<ConstructionKind>, &'static Joinery)> {
        shipped_kinds().filter_map(|kind| Some((kind, kind.dressing().joinery()?)))
    }

    /// A WINDOW AND A DOOR FILL A HOLE IN THEIR WALL: the dressing states where one is and the recipe where the
    /// wall has it, two files that nothing else compares. A hand's width in from either side of the opening is
    /// air, a hand's width past it wall. Mutant: one that the recipe has since moved.
    #[test]
    fn a_fitting_fills_its_opening() {
        const HAND_M: f32 = 0.08;
        for (kind, joinery) in joined() {
            for (k, fitting) in joinery.fittings.iter().enumerate() {
                let wall = |x: f32, y: f32| {
                    let at = fitting.hangs * Vec3::new(x, y, -HOLD_M);
                    (kind.layout.blocks.iter()).any(|block| outside(block, at) < 0.0)
                };
                let (half, high) = (fitting.size.x / 2.0, fitting.size.y);
                for hand in [-1.0, 1.0] {
                    let (within, past) = (hand * (half - HAND_M), hand * (half + HAND_M));
                    for y in [HAND_M, high - HAND_M] {
                        assert!(!wall(within, y), "{} {k}: {within} {y}", kind.asset.id);
                        assert!(wall(past, y), "{} {k}: {past} {y}", kind.asset.id);
                    }
                }
                assert!(wall(0.0, high + HAND_M), "{} {k}", kind.asset.id);
            }
        }
    }

    /// A WINDOW GOES WHEN ITS WALL IS SEEN TO, not before, and the next Battle has it back: the shipped view over
    /// one chunk that holds a window, fallen as a piece that shows only once it has a pose. Mutants: the fate of
    /// the matter asked in place of what is drawn of it, which leaves a wall without its window for the frames
    /// until the piece shows; what is gone never drawn again; nothing hung anew.
    #[test]
    fn a_window_goes_with_its_wall() {
        let mut app = App::new();
        shared_look(app.world_mut());
        app.init_resource::<Record>()
            .init_resource::<crate::track::terrain::TrackField>()
            .insert_resource(crate::ClientReplica);
        crate::construction::view::plugin(&mut app);
        let (kind, joinery) = joined().next().expect("a shipped house has windows");
        let holds = joinery.fittings[0].held_by[0];
        let whole = Shape::intact(&kind.layout);
        let site = Breakage::new(kind.clone(), 3); // Fixture: its number.
        let world = app.world_mut();
        let identity = MapInstance {
            id: "fixture".to_owned(),
            ordinal: 3,
        };
        let root = world
            .spawn((identity, site, ShownShape(whole.clone())))
            .id();
        world.spawn((View, ChildOf(root)));
        let sets = Sets::of(kind, &mut world.resource_mut::<Assets<Mesh>>());
        let look = world.resource::<Look>().clone();
        let mut commands = world.commands();
        (sets.expect("it has windows")).hang(&mut commands, root, 3, &look);
        world.flush();
        let drawn = |app: &mut App| -> usize {
            app.update();
            let world = app.world_mut();
            let hung: Vec<_> = (world.query::<(&Hung, &Mesh3d)>().iter(world))
                .map(|(_, mesh)| mesh.0.clone())
                .collect();
            let meshes = world.resource::<Assets<Mesh>>();
            (hung.iter())
                .map(|mesh| meshes.get(mesh).expect("a live mesh").count_vertices())
                .sum()
        };
        let all = drawn(&mut app);

        let mut fallen = whole.clone();
        fallen.swapped[usize::from(kind.layout.element_of[holds])] = true;
        fallen.fate[holds] = Fate::Fallen;
        let world = app.world_mut();
        world.entity_mut(root).insert(ShownShape(fallen));
        let piece = Piece {
            construction: 3,
            chunks: vec![holds as u16],
            born: 0,
            retired: None,
        };
        let admitted = piece
            .admitted(Some((root, world.get::<Breakage>(root).unwrap())))
            .unwrap();
        let carrier = world.spawn((piece, admitted)).id();
        assert_eq!(drawn(&mut app), all, "its piece does not show yet");
        let mut carried = app.world_mut().entity_mut(carrier);
        carried.insert(Transform::IDENTITY);
        assert!(drawn(&mut app) < all);

        let world = app.world_mut();
        world.despawn(carrier);
        world.entity_mut(root).insert(ShownShape(whole));
        assert_eq!(drawn(&mut app), all);
    }
}
