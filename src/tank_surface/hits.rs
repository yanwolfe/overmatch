//! What rounds have left on each shown tank, as its shader cuts it into the surface
//! (`assets/shaders/tank_hits.wesl`): one [`Marked`] a [`Slot`], in the one buffer every surface binds. The
//! visual layer of the game's damage model; the record is [`HullMarks`].
//!
//! A tank's [`Marked`] is made of its record and its kind alone, so a client that joins late draws what one
//! that saw every round has drawn. [`write`] makes it anew when the record grows and when a tank takes its
//! slot, and that tank's part of the buffer alone is sent to the card ([`send`]): in a fight a mark comes
//! nearly every frame, and the whole buffer is 0.9 MB.
//!
//! # Cells
//!
//! What moves as one ([`Stand::mover`]) is cut into cells of [`CELL_M`] in its rest frame, and a table of
//! [`CELLS`] places says which marks reach into each. A pixel reads the place of its own cell and looks at
//! those marks alone, so one far from every mark costs one read. Cells that share a place cost it a look
//! in vain and never a wrong picture, for the shader measures each mark from the pixel.

use std::collections::HashMap;

use bevy::asset::{RenderAssetUsages, uuid_handle};
use bevy::prelude::*;
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::{ShaderType, encase};
use bevy::render::renderer::RenderQueue;
use bevy::render::storage::{GpuShaderBuffer, ShaderBuffer};
use bevy::render::{ExtractSchedule, MainWorld, Render, RenderApp, RenderSystems};

use super::{Stand, Surfaces};
use crate::hull_marks::{self, HullMark, HullMarks, MARK_CAP, MarkKind};
use crate::kind::Look;
use crate::tank::SimParts;
use crate::tank_slot::{SLOTS, Slot};

/// The buffer, fixed so that every surface binds it and the render world finds it.
pub(super) const TABLE: Handle<ShaderBuffer> = uuid_handle!("6d0c9b52-3f4e-4b7a-8a51-c2e7f1d49b06");

/// Places of a tank's table, 8 bytes each. Resolution: fifty bowls of 88 mm reach into 400 cells, fifty of its
/// flattest gouges into 1,900 (DERIVED), and cells that share a place cost a pixel a look in vain.
const CELLS: usize = 1024;
/// The edge of a cell, m. Resolution: about what an 88 mm mark covers, so that a mark reaches into few cells
/// and a cell holds few marks.
const CELL_M: f32 = 0.25;
/// Resolution: what spreads neighbouring cells over the table, large odd numbers of no common factor.
const SPREAD: [u32; 4] = [73_856_093, 19_349_663, 83_492_791, 2_654_435_761];

/// How far past its mean line the ragged end of the paint still comes, as a share of it. Resolution: the
/// cells reach as far as the shader draws.
const RAGGED: f32 = 1.4;
/// The least a mark shakes dirt off past its rim, in half calibres. Resolution: as [`RAGGED`].
const SHAKEN: f32 = 1.5;

/// One mark (`Hit` in the shader, which says what each field is).
#[derive(ShaderType, Clone, Copy, Debug, Default, PartialEq)]
struct Hit {
    at: Vec3,
    radius: f32,
    normal: Vec3,
    seed: f32,
    along: Vec3,
    slant: f32,
    size: Vec2,
    deep: f32,
    lip: f32,
    bare: Vec3,
    rough: f32,
    metallic: f32,
    bared: f32,
    film: f32,
    thrown: f32,
    reach: f32,
    lift: f32,
    mover: u32,
    stands: f32,
}

impl Hit {
    /// `mark`, on a part that stands at `stand`.
    fn of(mark: &HullMark, stand: Stand) -> Self {
        let look = hull_marks::look();
        let (rim, pressed) = match mark.kind {
            MarkKind::Scratch => (&look.scratch.rim, Some(&look.scratch)),
            MarkKind::Dent => (&look.dent.rim, Some(&look.dent)),
            MarkKind::Hole => (&look.hole, None),
        };
        let (along, normal) = (mark.along(), mark.normal());
        let flat = (1.0 - along.dot(normal).powi(2)).max(0.0);
        let stretch = 1.0 + rim.follows.0 * (hull_marks::stretch(along, normal) - 1.0);
        let size = Vec2::new(rim.length.0 * stretch, 1.0) * rim.width.0;
        let radius = mark.caliber() * 0.5;
        let edge = radius * size.max_element();
        let turned = |way: Vec3| stand.rest.transform_vector3(way).normalize();
        Self {
            at: stand.rest.transform_point3(mark.at()),
            radius,
            normal: turned(normal),
            // Once round for each seed: the outline's waves are sines of it.
            seed: f32::from(mark.seed) / f32::from(u16::MAX) * std::f32::consts::TAU,
            along: turned(hull_marks::in_plane(along, normal)),
            slant: flat.sqrt(),
            size,
            deep: pressed.map_or(0.0, |bowl| bowl.deep.0 * (1.0 - bowl.shallows.0 * flat)),
            lip: rim.lip.0,
            bare: mark.feedback.exposed_linear().into(),
            rough: f32::from(mark.feedback.roughness_gain.get()) / 64.0,
            metallic: f32::from(mark.feedback.metallic) / 255.0,
            bared: rim.bared.0,
            film: look.film_m.0,
            thrown: rim.thrown.0,
            reach: ((edge * rim.bared.0 + look.film_m.0) * RAGGED)
                .max(edge + radius * rim.thrown.0.max(SHAKEN)),
            lift: look.lift_m.0,
            mover: stand.mover,
            stands: look.stands_m.0,
        }
    }

    /// The places of the cells it changes something in: those its reach comes into along its face, on shapes
    /// that lie up to `strays` off it.
    fn places(&self, strays: f32) -> impl Iterator<Item = usize> {
        let half = Vec3::splat(CELL_M * 0.5);
        let [low, high] =
            [-self.reach, self.reach].map(|reach| cell_of(self.at + Vec3::splat(reach)));
        (low.z..=high.z)
            .flat_map(move |z| (low.y..=high.y).map(move |y| (y, z)))
            .flat_map(move |(y, z)| (low.x..=high.x).map(move |x| IVec3::new(x, y, z)))
            .filter(move |cell| {
                let away = (cell.as_vec3() * CELL_M + half) - self.at;
                let near = (away.abs() - half).max(Vec3::ZERO).length() < self.reach;
                let (off, thick) = (away.dot(self.normal), half.dot(self.normal.abs()));
                near && off - thick < self.stands + strays && off + thick > -self.lift - strays
            })
            .map(|cell| place_of(self.mover, cell))
    }
}

fn cell_of(at: Vec3) -> IVec3 {
    (at / CELL_M).floor().as_ivec3()
}

/// The place of a cell in the table (`place_of` in the shader).
fn place_of(mover: u32, cell: IVec3) -> usize {
    let [x, y, z] = cell.to_array().map(i32::cast_unsigned);
    let mixed = [x, y, z, mover].into_iter().zip(SPREAD);
    let mixed = mixed.fold(0, |mixed, (at, spread)| mixed ^ at.wrapping_mul(spread));
    mixed as usize % CELLS
}

/// A tank's marks, and which of them each place of the table holds, a bit each.
#[derive(ShaderType, Clone, Debug, PartialEq)]
struct Marked {
    cells: [UVec2; CELLS],
    hits: [Hit; MARK_CAP],
}

const _: () = assert!(MARK_CAP <= 64, "a place holds a bit for each mark");

impl Marked {
    fn none() -> Self {
        Self {
            cells: [UVec2::ZERO; CELLS],
            hits: [Hit::default(); MARK_CAP],
        }
    }

    /// `marks`, of a tank that is drawn in `surfaces` and whose parts are `parts`.
    fn of(marks: &HullMarks, parts: &SimParts, surfaces: &Surfaces) -> Self {
        let names = hull_marks::names_in_index_order(parts);
        let mut marked = Self::none();
        for (nth, (_, mark)) in marks.iter().enumerate() {
            let part = (names.get(usize::from(mark.part)))
                .expect("the handshake refuses a peer whose tanks differ (`kind::content_digest`)");
            let stand = (surfaces.stand(part))
                .expect("`Parts::hold` refuses a view file without a node a round can strike");
            let hit = Hit::of(mark, stand);
            for place in hit.places(surfaces.strays) {
                marked.cells[place][nth / 32] |= 1 << (nth % 32);
            }
            marked.hits[nth] = hit;
        }
        marked
    }

    /// As the shader reads it.
    fn bytes(&self) -> Vec<u8> {
        let mut bytes = encase::StorageBuffer::new(Vec::new());
        (bytes.write(self)).expect("a vector grows to what is written");
        bytes.into_inner()
    }
}

/// What the card has not been sent, by slot: a later one takes the earlier one's place.
#[derive(Resource, Default)]
struct Unsent(HashMap<usize, Vec<u8>>);

pub(super) fn plugin(app: &mut App) {
    hull_marks::look();
    app.init_resource::<Unsent>()
        .add_systems(Startup, lay)
        .add_systems(PostUpdate, write);
    // A world that draws nothing keeps the last of each slot.
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render
            .init_resource::<Unsent>()
            .add_systems(ExtractSchedule, take)
            .add_systems(Render, send.in_set(RenderSystems::PrepareResources));
    }
}

/// Lay the buffer, every tank unmarked: the card clears what it is given no data for.
fn lay(mut buffers: ResMut<Assets<ShaderBuffer>>) {
    let size = Marked::min_size().get() * SLOTS as u64;
    buffers
        .insert(
            &TABLE,
            ShaderBuffer::with_size(size, RenderAssetUsages::RENDER_WORLD),
        )
        .expect("a fixed handle is of no generation");
}

/// Write the marks of every tank that was struck or took its slot since the last frame. One that keeps no
/// record, the Garage's, has none, and wears none of the tank's that held its slot before it.
fn write(
    changed: Query<
        (&Slot, Option<(&HullMarks, &SimParts, &Look)>),
        Or<(Added<Slot>, Changed<HullMarks>)>,
    >,
    mut unsent: ResMut<Unsent>,
) {
    for (slot, struck) in &changed {
        let marked = struck.map_or_else(Marked::none, |(marks, parts, look)| {
            Marked::of(marks, parts, look.surfaces())
        });
        unsent.0.insert(slot.index(), marked.bytes());
    }
}

fn take(mut main: ResMut<MainWorld>, mut unsent: ResMut<Unsent>) {
    let written = std::mem::take(&mut main.resource_mut::<Unsent>().0);
    unsent.0.extend(written);
}

/// Send the card what it lacks, once it has the buffer.
fn send(
    buffers: Res<RenderAssets<GpuShaderBuffer>>,
    queue: Res<RenderQueue>,
    mut unsent: ResMut<Unsent>,
) {
    let Some(table) = buffers.get(&TABLE) else {
        return;
    };
    for (slot, bytes) in unsent.0.drain() {
        queue.write_buffer(&table.buffer, (slot * bytes.len()) as u64, &bytes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hull_marks::MarkFace;
    use crate::substances::SurfaceFeedback;
    use crate::tank_slot::Slots;
    use crate::track::link_view::tests::fixture_shoes;
    use crate::vfx::gpu_layout_tests::{as_the_shader_reads, shader, surface_laws};

    /// A mark of `kind`, `at` a place of its part, of a round `caliber` wide that met the face `normal` at
    /// `degrees` off it.
    fn mark(kind: MarkKind, at: Vec3, normal: Vec3, degrees: f32, caliber: f32) -> HullMark {
        let side = normal.any_orthonormal_vector();
        let along = side * degrees.to_radians().sin() - normal * degrees.to_radians().cos();
        let face = MarkFace { at, along, normal };
        HullMark::pack(kind, 0, face, caliber, 9, SurfaceFeedback::fixture()).expect("it packs")
    }

    const HULL: Stand = Stand {
        mover: 0,
        rest: bevy::math::Affine3A::IDENTITY,
    };

    /// A PIXEL FINDS EVERY MARK THAT CHANGES IT. The shader looks at the marks its cell names and no other,
    /// so a cell a mark reaches into and does not name ends the mark in a straight cut. The places are
    /// spread over the largest and the smallest rounds, both sides of the origin and faces that run
    /// aslant through the cells. Mutants: a cell counted from zero toward zero, a reach cut short, the
    /// cells of a mark's own point alone, a mover left out of the place, a far shape's straying forgotten.
    #[test]
    fn every_place_a_mark_reaches_names_it() {
        let normals = [
            Vec3::Y,
            Vec3::new(0.3, 0.5, -0.8),
            Vec3::new(-1.0, 0.1, 0.2),
        ];
        // Fixture: a far shape strays so far.
        let strays = 0.05;
        let mut looked = 0;
        for (nth, normal) in normals.map(Vec3::normalize).into_iter().enumerate() {
            for (kind, degrees) in [
                (MarkKind::Scratch, 80.0),
                (MarkKind::Dent, 30.0),
                (MarkKind::Hole, 0.0),
            ] {
                for caliber in [0.0079, 0.088, 0.152] {
                    let at = Vec3::new(-0.13, 0.26, 0.01) * (nth as f32 - 1.0);
                    let stand = Stand { mover: 3, ..HULL };
                    let hit = Hit::of(&mark(kind, at, normal, degrees, caliber), stand);
                    let places: Vec<usize> = hit.places(strays).collect();
                    let (x, y) = (hit.along, hit.normal.cross(hit.along));
                    for step in 0..360 {
                        let turn = Vec2::from_angle(step as f32 * 0.37);
                        let out = hit.reach * 0.999 * ((step % 40) as f32 / 39.0);
                        let off = [-hit.lift - strays, 0.0, hit.stands + strays][step % 3] * 0.999;
                        let off = off.clamp(-out, out);
                        let out = (out * out - off * off).max(0.0).sqrt();
                        let seen = hit.at + (x * turn.x + y * turn.y) * out + hit.normal * off;
                        let place = place_of(3, cell_of(seen));
                        assert!(places.contains(&place), "{kind:?} {caliber} at {seen}");
                        looked += 1;
                    }
                }
            }
        }
        assert_eq!(looked, 27 * 360);
        // Fixture: one of a mover's cells and the same one of its neighbour's.
        assert_ne!(place_of(0, IVec3::ONE), place_of(1, IVec3::ONE));
    }

    /// A MARK LIES WHERE THE ROUND MET THE PART, on what moves with it: the record gives a place in the
    /// struck part, the shader draws in the rest frame of what carries it. Its length runs along the
    /// shot. Mutants: the part's own numbers taken for the rest frame's, the shot's way left unturned, the
    /// stretch laid across the shot.
    #[test]
    fn a_mark_is_carried_to_the_frame_it_is_drawn_in() {
        let turn = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        let stand = Stand {
            mover: 5,
            rest: bevy::math::Affine3A::from_rotation_translation(turn, Vec3::new(1.0, 2.0, 3.0)),
        };
        let made = mark(MarkKind::Hole, Vec3::X * 0.5, Vec3::Y, 60.0, 0.088);
        let hit = Hit::of(&made, stand);
        assert!(
            hit.at.distance(Vec3::new(1.0, 2.0, 2.5)) < 1e-3,
            "{}",
            hit.at
        );
        assert_eq!(hit.mover, 5);
        let shot = turn * hull_marks::in_plane(made.along(), made.normal());
        assert!(hit.along.angle_between(shot) < 1e-3 && hit.normal.angle_between(Vec3::Y) < 1e-3);
        // DERIVED: 1/cos 60° = 2, all of which a hole's mouth takes.
        assert!((hit.size.x / hit.size.y - 2.0).abs() < 0.03, "{}", hit.size);
        assert_eq!(hit.deep, 0.0, "a hole goes on along the shot");
    }

    /// A TANK WEARS ITS OWN MARKS AND NO OTHER'S. Slots are given on: one that keeps no record, taking the
    /// slot of a struck tank, must come clean. A new mark sends its own tank's part and no more, for the card
    /// is sent one nearly every frame of a fight. Mutants: the slot written only when a record changes, a
    /// record read once, every slot written for each mark.
    #[test]
    fn a_slot_shows_the_marks_of_the_tank_that_holds_it() {
        let mut app = App::new();
        app.init_resource::<Assets<ShaderBuffer>>()
            .add_plugins(plugin);
        let surfaces = Surfaces {
            stands: [("Plate".to_owned(), HULL)].into(),
            ..default()
        };
        let shoes = fixture_shoes(&mut Assets::default(), Vec::new());
        let dent = mark(MarkKind::Dent, Vec3::ZERO, Vec3::Y, 30.0, 0.088);
        let mut slots = Slots::default();
        let (held, clean) = (slots.take(), slots.take());
        let (held_at, clean_at) = (held.index(), clean.index());
        app.world_mut().spawn(clean);
        let struck = (app.world_mut())
            .spawn((
                held,
                HullMarks::default(),
                SimParts([("Plate".to_owned(), Entity::PLACEHOLDER)].into()),
                Look::fixture(shoes, surfaces),
            ))
            .id();
        let sent = |app: &mut App| {
            app.update();
            std::mem::take(&mut app.world_mut().resource_mut::<Unsent>().0)
        };
        let none = Marked::none().bytes();
        let first = sent(&mut app);
        let both = [held_at, clean_at].map(|slot| (slot, none.clone()));
        assert_eq!(first, HashMap::from(both));
        let record = app.world_mut().get_mut::<HullMarks>(struck);
        record.expect("it keeps one").record(dent);
        let second = sent(&mut app);
        assert_eq!(second.keys().collect::<Vec<_>>(), [&held_at]);
        assert_ne!(second[&held_at], none);
    }

    /// THE SHADER READS THE TABLE AS IT IS WRITTEN: every number where it was laid, under its name and of its
    /// type, a slot as long as the next one's start, and the same place for a cell. Any other reading draws a
    /// mark on the wrong tank or none. Mutants: two fields or the two lists swapped on one side, a `u32` read
    /// as an `f32`, a cell of another size.
    #[test]
    fn the_shader_reads_the_marks_as_they_are_laid() {
        let mut marked = Marked::none();
        for (nth, cell) in (1..).zip(&mut marked.cells) {
            *cell = UVec2::new(nth, 5000 + nth);
        }
        for (nth, hit) in (1..).zip(&mut marked.hits) {
            let of = |field: u16| f32::from(100 * nth + field);
            *hit = Hit {
                at: Vec3::new(of(1), of(2), of(3)),
                radius: of(4),
                normal: Vec3::new(of(5), of(6), of(7)),
                seed: of(8),
                along: Vec3::new(of(9), of(10), of(11)),
                slant: of(12),
                size: Vec2::new(of(13), of(14)),
                deep: of(15),
                lip: of(16),
                bare: Vec3::new(of(17), of(18), of(19)),
                rough: of(20),
                metallic: of(21),
                bared: of(22),
                film: of(23),
                thrown: of(24),
                reach: of(25),
                lift: of(26),
                mover: u32::from(nth),
                stands: of(27),
            };
        }
        let read = as_the_shader_reads(&surface_laws(), "Marked", &marked.bytes());
        let laid = format!("{marked:?}");
        for (read, laid) in read.split(", ").zip(laid.split(", ")) {
            assert_eq!(read, laid);
        }
        assert_eq!(read.len(), laid.len());
        let shader = shader("tank_hits.wesl");
        let [x, y, z, mover] = SPREAD;
        for said in [
            format!("const CELL: f32 = {CELL_M};"),
            "vec3<i32>(floor(p / CELL))".to_owned(),
            format!("((at.x * {x}u) ^ (at.y * {y}u) ^ (at.z * {z}u) ^ (mover * {mover}u)) % CELLS"),
        ] {
            assert!(shader.contains(&said), "tank_hits.wesl lacks {said}");
        }
    }
}
