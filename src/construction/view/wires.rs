//! The wires along a line of poles, drawn alone: nothing of the game's meets them, and no server hears of them.
//!
//! The map names the poles of each run in their order (`derived/wires.ron`), and a kind's dressing the seats it has
//! for wires ([`Seat`]). Between two neighbours a wire hangs from seat to seat for as long as what is drawn of both
//! poles holds it; once one is gone, what is left of the wire hangs from the other.
//!
//! A wire is a strip that its material turns to the eye and never draws thinner than a pixel, only fainter
//! (`assets/shaders/wire_mesh.wesl`): thin lines that come and go from pixel to pixel crawl as the eye moves.

use std::collections::HashMap;
use std::path::Path;

use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;

use super::joinery::told;
use super::*;
use crate::assets::require_text;
use crate::ground_field::GroundField;
use crate::map::{DRAW_AGAIN, MapManifest, derived_asset};
use crate::terrain_grid::HeightGrid;

/// Resolution: the straight pieces of a wire that hangs, and of what is left of a torn one: a bend between two of
/// them stays under a pixel or two from the ground.
const HUNG_PIECES: usize = 12;
const TORN_PIECES: usize = 10;

pub(crate) fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<WireMaterial>::default())
        .add_systems(
            Startup,
            read.pipe(hang).after(crate::world::spawn_environment),
        )
        .add_systems(Update, tear.after(ViewSet))
        .add_observer(show_specimen);
}

/// A seat as authored, construction metres.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SeatFile {
    /// Where the wire is tied.
    at: Vec3,
    /// The foot of what it is tied to, in the matter that holds that.
    held_by: Vec3,
}

/// A place for a wire on a construction, in its frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Seat {
    at: Vec3,
    /// From the foot of what holds the wire to the wire: which side of the pole it is on, however that leans.
    out: Vec3,
    /// The law chunk it goes with.
    held_by: usize,
}

impl Seat {
    /// Refuses what [`holder`] refuses.
    pub(super) fn all(files: &[SeatFile], layout: &Layout) -> Result<Vec<Self>, String> {
        (files.iter().enumerate())
            .map(|(k, file)| {
                Ok(Self {
                    at: file.at,
                    out: file.at - file.held_by,
                    held_by: holder(&format!("wires[{k}]"), file.held_by, layout)?,
                })
            })
            .collect()
    }
}

/// The map's file: the ids of the poles of each run, in their order.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Written {
    runs: Vec<Vec<String>>,
}

/// The wires between two neighbouring poles, in world space.
#[derive(Component)]
struct Span {
    /// The poles' numbers on the map.
    poles: [u16; 2],
    /// From the first pole toward the second, level.
    along: Vec3,
    wires: Vec<Wire>,
}

struct Wire {
    /// At each pole; `None` at one that has no seat for it, so it was torn before the match.
    ends: [Option<End>; 2],
    /// The pull in it over its weight, as the length of it that weighs as much, m.
    taut_m: f32,
    /// What is left of it at one pole once the other is gone, m.
    torn_m: f32,
}

struct End {
    at: Vec3,
    held_by: usize,
    holds: bool,
}

/// A pole of a run.
struct Pole<'a> {
    number: u16,
    stands: Isometry3d,
    seats: &'a [Seat],
}

impl Pole<'_> {
    /// Its seats to the left of `along` and to the right, each side from the top down. A pole's hooks point across its
    /// line, or along it where the pole braces the end of one; those that point ahead count as left. So the sides part
    /// half way between, where no hook of either kind lies and no rounding picks its side.
    fn sides(&self, along: Vec3) -> [Vec<Seat>; 2] {
        let ahead_left = along + Vec3::Y.cross(along);
        let (left, right): (Vec<_>, Vec<_>) = (self.seats.iter().copied())
            .partition(|seat| ahead_left.dot(self.stands.rotation * seat.out) > 0.0);
        [left, right].map(|mut side| {
            side.sort_by(|a, b| b.at.y.total_cmp(&a.at.y));
            side
        })
    }

    fn end(&self, seat: &Seat) -> End {
        End {
            at: self.stands * seat.at,
            held_by: seat.held_by,
            holds: true,
        }
    }
}

impl Span {
    /// The wires between two whole poles: on each side the top seat of one goes with the top seat of the other, and so
    /// down.
    fn between(poles: [&Pole; 2]) -> Self {
        let [from, to] = poles.map(|pole| Vec3::from(pole.stands.translation));
        let along = (to - from).with_y(0.0).normalize();
        let [first, second] = poles.map(|pole| pole.sides(along));
        let look = crate::vfx::wires();
        let mut wires = Vec::new();
        for (first, second) in first.iter().zip(&second) {
            for k in 0..first.len().max(second.len()) {
                let of = |(least, most): (f32, f32), what: usize| {
                    least + (most - least) * told((usize::from(poles[0].number), wires.len(), what))
                };
                wires.push(Wire {
                    ends: [
                        first.get(k).map(|seat| poles[0].end(seat)),
                        second.get(k).map(|seat| poles[1].end(seat)),
                    ],
                    taut_m: of(look.taut_m, 0),
                    torn_m: of(look.torn_m, 1),
                });
            }
        }
        Self {
            poles: poles.map(|pole| pole.number),
            along,
            wires,
        }
    }

    /// Ask `drawn`, what each pole that changed draws itself and `None` for a whole one, which ends still hold; returns
    /// whether any other ones do.
    fn heed(&mut self, drawn: &HashMap<u16, Option<Shape>>) -> bool {
        let poles = self.poles.map(|pole| drawn.get(&pole));
        let mut moved = false;
        for wire in &mut self.wires {
            for (end, pole) in wire.ends.iter_mut().zip(poles) {
                let (Some(end), Some(shape)) = (end, pole) else {
                    continue; // The pole has no seat for it, or did not change.
                };
                let stands = |shape: &Shape| shape.fate[end.held_by] == Fate::Standing;
                let holds = shape.as_ref().is_none_or(stands);
                moved |= holds != end.holds;
                end.holds = holds;
            }
        }
        moved
    }

    /// What is drawn of its wires; `None` for nothing.
    fn mesh(&self) -> Option<Mesh> {
        let mut drawn = Ribbons::default();
        for wire in &self.wires {
            let ends = (wire.ends.each_ref())
                .map(|end| end.as_ref().filter(|end| end.holds).map(|end| end.at));
            match ends {
                [Some(from), Some(to)] => drawn.add(&wire.hung(from, to)),
                [Some(at), None] => drawn.add(&wire.torn(at, self.along)),
                [None, Some(at)] => drawn.add(&wire.torn(at, -self.along)),
                [None, None] => {}
            }
        }
        (!drawn.indices.is_empty()).then(|| drawn.mesh())
    }
}

impl Wire {
    /// The points of it between two seats: the parabola of a cord pulled far harder than it weighs.
    fn hung(&self, from: Vec3, to: Vec3) -> Vec<Vec3> {
        let sag_m = from.distance_squared(to) / (8.0 * self.taut_m);
        (0..=HUNG_PIECES)
            .map(|k| {
                let t = k as f32 / HUNG_PIECES as f32;
                from.lerp(to, t) - Vec3::Y * (4.0 * sag_m * t * (1.0 - t))
            })
            .collect()
    }

    /// The points of what is left of it at a seat: it leaves toward the pole that is gone, sinks, and curls up as iron
    /// wire does.
    fn torn(&self, from: Vec3, toward: Vec3) -> Vec<Vec3> {
        let (leaves_deg, curled_deg) = crate::vfx::wires().torn_deg;
        let mut at = from;
        let pieces = (0..TORN_PIECES).map(|k| {
            let t = (k as f32 + 0.5) / TORN_PIECES as f32;
            let sinks = (leaves_deg + (curled_deg - leaves_deg) * t * t).to_radians();
            at += self.torn_m / TORN_PIECES as f32 * (sinks.cos() * toward - sinks.sin() * Vec3::Y);
            at
        });
        std::iter::once(from).chain(pieces).collect()
    }
}

/// Strips as `wire_mesh.wesl` reads them: each point twice, its normal the way of the wire, and in its UV's x which
/// edge it is.
#[derive(Default)]
struct Ribbons {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
}

impl Ribbons {
    fn add(&mut self, points: &[Vec3]) {
        let last = points.len() - 1;
        for (k, at) in points.iter().enumerate() {
            let way = (points[(k + 1).min(last)] - points[k.saturating_sub(1)]).normalize();
            let first = u32::try_from(self.positions.len()).expect("a span's mesh fits u32");
            if k < last {
                self.indices
                    .extend([0, 1, 2, 2, 1, 3].map(|corner| first + corner));
            }
            for edge in [-1.0, 1.0] {
                self.positions.push(at.to_array());
                self.normals.push(way.to_array());
                self.uvs.push([edge, 0.0]);
            }
        }
    }

    fn mesh(self) -> Mesh {
        // The shader writes how much of a pixel the wire covers; the engine's vertex layout has a colour only where the
        // mesh does.
        let white = vec![[1.0_f32; 4]; self.positions.len()];
        Mesh::new(PrimitiveTopology::TriangleList, default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, white)
            .with_inserted_indices(Indices::U32(self.indices))
    }
}

/// Bevy's standard material, for the haze, on strips that [`Thin`] widens.
pub(crate) type WireMaterial = ExtendedMaterial<StandardMaterial, Thin>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub(crate) struct Thin {
    /// Half a wire's thickness, m.
    #[uniform(100)]
    half_m: f32,
}

impl MaterialExtension for Thin {
    fn vertex_shader() -> ShaderRef {
        "shaders/wire_mesh.wesl".into()
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }
}

fn material() -> WireMaterial {
    let look = crate::vfx::wires();
    WireMaterial {
        base: StandardMaterial {
            base_color: Color::srgb_from_array(look.srgb.to_array()),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            cull_mode: None,
            ..default()
        },
        extension: Thin {
            half_m: look.thick_m / 2.0,
        },
    }
}

/// The wires of the played map, where the world stands on that map's own land; no other land has any.
fn read(
    ground: Res<GroundField>,
    grid: Option<Res<HeightGrid>>,
    manifest: Option<Res<MapManifest>>,
) -> Vec<Span> {
    if !ground.is_the_maps() {
        return Vec::new();
    }
    let (grid, manifest) =
        (grid.zip(manifest)).expect("the map's ground is read beside its heights and its manifest");
    load(&crate::assets::asset_root(), &manifest, &grid)
}

/// The wires of the selected map under `root`, all whole; a file that is missing or refused panics naming itself.
fn load(root: &Path, manifest: &MapManifest, grid: &HeightGrid) -> Vec<Span> {
    let path = root.join(derived_asset("wires.ron"));
    let written: Written = ron::from_str(&require_text(&path, DRAW_AGAIN))
        .unwrap_or_else(|error| panic!("{}: {error}; {DRAW_AGAIN}", path.display()));
    strung(&written.runs, manifest, grid)
        .unwrap_or_else(|error| panic!("{}: {error}; {DRAW_AGAIN}", path.display()))
}

/// The wires along `runs`, each between the poles that `manifest` places on `grid` under those ids. Refuses an id it
/// does not place, and that of a thing no wire runs to.
fn strung(
    runs: &[Vec<String>],
    manifest: &MapManifest,
    grid: &HeightGrid,
) -> Result<Vec<Span>, String> {
    let placed: HashMap<&str, _> = (manifest.instances.iter())
        .map(|one| (&*one.id, one))
        .collect();
    let pole = |id: &String| {
        let one = (placed.get(&**id)).ok_or_else(|| format!("the map places no {id:?}"))?;
        let seats = (manifest.kind(one).dressing().wires.as_deref())
            .ok_or_else(|| format!("{id:?} is no pole: its dressing has no `wires`"))?;
        let Vec2 { x, y: z } = one.pose.xz();
        Ok(Pole {
            number: one.ordinal,
            stands: one.pose.at_height(grid.height_at(x, z)),
            seats,
        })
    };
    let mut spans = Vec::new();
    for run in runs {
        let poles = run.iter().map(pole).collect::<Result<Vec<_>, String>>()?;
        spans.extend(
            poles
                .windows(2)
                .map(|pair| Span::between([&pair[0], &pair[1]])),
        );
    }
    Ok(spans)
}

fn hang(
    In(spans): In<Vec<Span>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<WireMaterial>>,
    mut commands: Commands,
) {
    let wire = materials.add(material());
    for span in spans {
        let drawn = span.mesh().map(|mesh| Mesh3d(meshes.add(mesh)));
        let worn = MeshMaterial3d(wire.clone());
        let mut hung = commands.spawn((span, worn, Transform::IDENTITY, VisualScope::WORLD_EFFECT));
        if let Some(drawn) = drawn {
            hung.insert(drawn);
        }
    }
}

/// Draw anew the wires of every pole whose shown chunks moved, or that a new Battle stands up. As in [`redraw`], a span
/// holds a `Mesh3d` exactly while there is a wire to draw.
fn tear(
    poles: Query<
        (
            &MapInstance,
            &Breakage,
            Option<(&ShownShape, &ShownOnPieces)>,
        ),
        Or<(Added<Breakage>, Changed<ShownShape>, Changed<ShownOnPieces>)>,
    >,
    mut spans: Query<(Entity, &mut Span)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
) {
    let drawn: HashMap<u16, Option<Shape>> = (poles.iter())
        .filter(|(_, breakage, _)| breakage.kind.dressing().wires.is_some())
        .map(|(pole, _, shown)| {
            let shape = shown.map(|(shown, on_pieces)| drawn_shape(&shown.0, on_pieces));
            (pole.ordinal, shape)
        })
        .collect();
    if drawn.is_empty() {
        return; // No pole changed.
    }
    for (entity, mut span) in &mut spans {
        if !span.heed(&drawn) {
            continue;
        }
        match span.mesh() {
            Some(mesh) => commands.entity(entity).insert(Mesh3d(meshes.add(mesh))),
            None => commands.entity(entity).remove::<Mesh3d>(),
        };
    }
}

/// The wires' specimen for the warm-up, of the map's own material. A map with none draws none all match.
fn show_specimen(
    add: On<Add<warm_up::Rig>>,
    spans: Query<(&MeshMaterial3d<WireMaterial>, &VisualScope), With<Span>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
) {
    if let Some((wire, &scope)) = spans.iter().next() {
        let mut drawn = Ribbons::default();
        drawn.add(&[Vec3::ZERO, Vec3::X]);
        let group = warm_up::group(&mut commands, add.entity, scope);
        warm_up::show(&mut commands, group, &meshes.add(drawn.mesh()), &wire.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground_types::GroundTypes;
    use crate::headless_test::warm_up::{shown, warm};
    use crate::headless_test::{finish_plugins, headless_shell};
    use crate::map::tests::{construction_fixture_of, shipped_assets, shipped_manifest};
    use crate::render_policy::{self, CameraProfile};
    use crate::terrain_grid::{FIXTURE_EXTENT, tests::shipped_grid};
    use crate::warm_up::Rig;

    /// FIXTURE: two poles 40 m apart along z on level ground, and the wires between them.
    fn two_poles() -> (MapManifest, Vec<Span>) {
        let manifest = construction_fixture_of("pole_1", "pole_1");
        let grid = HeightGrid::new(vec![0.0; 81].into(), 9, FIXTURE_EXTENT);
        let run = ["brick_0001", "tree_0001"].map(str::to_owned).to_vec();
        let spans = strung(&[run], &manifest, &grid).expect("the fixture places both");
        (manifest, spans)
    }

    /// A WIRE HANGS FOR AS LONG AS BOTH ITS POLES ARE SEEN TO STAND, and the next Battle has it back. Mutants: the fate
    /// of the matter asked in place of what is drawn of it, which drops a wire before its pole; a pole that had fallen
    /// before its first frame, as a late joiner meets it, taken for a whole one; one pole asked for both; nothing hung
    /// anew for a new Battle.
    #[test]
    fn a_wire_hangs_while_both_its_poles_are_seen_to_stand() {
        let (manifest, spans) = two_poles();
        let [span] = &spans[..] else {
            panic!("two poles make one span");
        };
        let seats = span.wires.len();
        let held_by = |k: usize| span.wires[0].ends[k].as_ref().map(|end| end.held_by);
        let held_by = [0, 1].map(|k| held_by(k).expect("each has a seat for it"));
        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<WireMaterial>>()
            .add_systems(Update, tear);
        (app.world_mut().run_system_cached_with(hang, spans)).expect("its stores are there");

        let stand = |app: &mut App, k: usize| {
            let one = &manifest.instances[k];
            let identity = MapInstance {
                id: one.id.clone(),
                ordinal: one.ordinal,
            };
            let site = Breakage::new(manifest.kind(one).clone(), one.ordinal);
            app.world_mut().spawn((identity, site)).id()
        };
        // The pole `k` with the chunk that holds its wires fallen, and that drawn by its piece or not yet.
        let fell = |app: &mut App, pole: Entity, k: usize, seen: bool| {
            let mut shape = Shape::intact(&manifest.kind(&manifest.instances[k]).layout);
            shape.fate[held_by[k]] = Fate::Fallen;
            let on_pieces = seen.then_some(held_by[k]).into_iter().collect();
            (app.world_mut().entity_mut(pole))
                .insert((ShownShape(shape), ShownOnPieces(on_pieces)));
        };
        // How far what is drawn reaches along the line, m.
        let reach = |app: &mut App| {
            app.update();
            let world = app.world_mut();
            let Mesh3d(mesh) = world.query::<&Mesh3d>().iter(world).next()?;
            let meshes = world.resource::<Assets<Mesh>>();
            let places = (meshes.get(mesh)?.attribute(Mesh::ATTRIBUTE_POSITION)?).as_float3()?;
            let along = places.iter().map(|at| at[2]);
            Some(along.clone().fold(f32::MIN, f32::max) - along.fold(f32::MAX, f32::min))
        };
        let whole = |reach: Option<f32>| reach.is_some_and(|reach| (reach - 40.0).abs() < 1.0);
        let (_, longest_m) = crate::vfx::wires().torn_m;
        assert!(
            longest_m < 39.0,
            "what is left of a wire is told from a whole one"
        );
        let torn = |reach: Option<f32>| reach.is_some_and(|reach| reach <= longest_m);

        assert!(seats > 1);
        let first = stand(&mut app, 0);
        let second = stand(&mut app, 1);
        assert!(whole(reach(&mut app)));
        fell(&mut app, first, 0, false);
        assert!(whole(reach(&mut app)), "its piece does not show yet");
        fell(&mut app, first, 0, true);
        assert!(torn(reach(&mut app)), "what is left hangs from the other");
        fell(&mut app, second, 1, true);
        assert_eq!(reach(&mut app), None);

        app.world_mut().despawn(first);
        app.world_mut().despawn(second);
        stand(&mut app, 0);
        let second = stand(&mut app, 1);
        assert!(whole(reach(&mut app)), "a new Battle's poles are whole");
        app.world_mut().despawn(second);
        let second = stand(&mut app, 1);
        fell(&mut app, second, 1, true);
        assert!(torn(reach(&mut app)), "fallen before its first frame");
    }

    /// A HOOK'S SIDE NEVER HANGS ON ROUNDING, whichever of the ways a map turns a pole in: hooks across the line or
    /// along it. The player relies on it: a wire that swapped sides would cross its neighbour. Mutant: the sides parted
    /// by the line itself, on which the hooks of a pole that braces the line's end lie.
    #[test]
    fn a_pole_has_as_many_wires_on_either_side_however_it_is_turned() {
        let out = |side: f32| Vec3::new(0.2 * side, 0.1, 0.0);
        let seats = [1.0, -1.0, 1.0, -1.0].map(|side| Seat {
            at: out(side),
            out: out(side),
            held_by: 0,
        });
        for quarter in 0..4_u8 {
            let sides = [-1e-3, 0.0, 1e-3].map(|by: f32| {
                let yaw = f32::from(quarter) * std::f32::consts::FRAC_PI_2 + by;
                let pole = Pole {
                    number: 0,
                    stands: Isometry3d::from_rotation(Quat::from_rotation_y(yaw)),
                    seats: &seats,
                };
                pole.sides(Vec3::Z)
            });
            assert_eq!(sides[0].each_ref().map(Vec::len), [2, 2], "{quarter}");
            assert!(sides.iter().all(|one| *one == sides[0]), "{quarter}");
        }
    }

    /// THE SHIPPED MAP'S RUNS NAME ITS POLES: two files that nothing else compares, one of them by the ids that the
    /// other counts up. Mutants: a run that names an id the map no longer places; one that names a thing no wire runs
    /// to; and a hook of one pole left without its like on the next, whose wire would hang torn between two whole poles.
    #[test]
    fn the_shipped_runs_go_from_pole_to_pole() {
        let (manifest, grid) = (shipped_manifest(), shipped_grid());
        manifest.constructions.dress(&shipped_assets());
        let spans = load(&shipped_assets(), &manifest, &grid);
        assert!(!spans.is_empty(), "the shipped map has wires");
        let lost_all = |pole: &u16| {
            let one = (manifest.instances.iter()).find(|one| one.ordinal == *pole);
            let one = one.expect("a span's pole is the map's");
            (manifest.kind(one).dressing().wires.as_ref()).is_some_and(Vec::is_empty)
        };
        for span in spans.iter().filter(|span| !span.poles.iter().any(lost_all)) {
            let hung = |wire: &Wire| wire.ends.iter().all(Option::is_some);
            let whole = !span.wires.is_empty() && span.wires.iter().all(hung);
            assert!(whole, "poles {:?}", span.poles);
        }
        let house = (manifest.instances.iter())
            .find(|one| manifest.kind(one).dressing().wires.is_none())
            .expect("more than poles stands on the map");
        for id in ["pole_0000", &house.id] {
            let refused = strung(&[vec![id.to_owned()]], &manifest, &grid).err();
            assert!(refused.is_some_and(|error| error.contains(id)), "{id}");
        }
    }

    /// The first look at a wire builds no pipeline: its specimen covers it. The player relies on it, as in
    /// `headless_test::warm_up`, whose battle has no line of poles. Mutant: no observer.
    #[test]
    fn the_warm_up_draws_a_wire_before_the_match_does() {
        let mut app = headless_shell();
        app.insert_resource(GroundField::unpainted(&GroundTypes::load_shipped()))
            .add_plugins((render_policy::plugin, plugin))
            .add_systems(Startup, (|| two_poles().1).pipe(hang));
        finish_plugins(&mut app);
        let camera = app
            .world_mut()
            .spawn((CameraProfile::Battlefield, Transform::IDENTITY))
            .id();
        app.update();
        app.world_mut().spawn(Rig::fixture());
        app.update();
        let world = app.world_mut();
        let warm = warm(world, camera);
        let drawn = shown(world, camera);
        assert_eq!(drawn.len(), 1, "one span hangs");
        for (_, asked) in drawn {
            assert!(asked.seen, "the player's view draws no wire");
            assert!(
                warm.iter().any(|specimen| specimen.covers(&asked)),
                "no specimen has {asked:?}"
            );
        }
    }
}
