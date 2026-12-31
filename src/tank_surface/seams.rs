//! Where dirt gathers on a tank in lines, where rain drips down its walls (`<tank>.<year>.seams.bin`,
//! `scripts/tank/seams.py`) and where its crew has stained it ([`Stain`](super::wear::Stain)), as the shader
//! finds them (`assets/shaders/tank_places.wesl`): by where a point lies on the hull or on the turret. Each
//! of the two is cut into cells, and a cell names the brick of the seams' texture that fills it and the
//! places that show in it.

use std::collections::HashMap;
use std::path::Path;

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, ShaderType, TextureDimension, TextureFormat};

use super::edges::lanes;
use super::wear::By;

/// The cells of the hull or of the turret (`Cells` in the shader).
#[derive(ShaderType, Reflect, Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Cells {
    /// Their low corner in the frame of the body, m.
    low: Vec3,
    /// How many there are to a metre.
    per_metre: f32,
    /// How many there are along each axis.
    size: UVec3,
    /// The first of them in the kind's table, in words: x first, then y, then z.
    first: u32,
}

/// Bodies, the hull before the turret.
pub(super) const BODIES: usize = 2;
/// Texels of a brick along an axis, the last of which it shares with the next.
const ACROSS: usize = 8;
/// Bricks of the texture along x and along y.
const ROW: usize = 16;
/// Steps of a place's corner, and of its size, to a metre: each lies on 16 bits, a quarter of a millimetre
/// apart.
const STEPS: f32 = 4000.0;
/// How many times its length a run goes on before it is gone, and how far aside it strays, m.
const GONE: f32 = 4.0;
const WANDERS: f32 = 0.012;
/// How far off the face it starts on fuel still runs, and rust and rain, m.
const FUEL_OFF: f32 = 0.30;
const RUN_OFF: f32 = 0.09;

/// What marks one place of a body, in that body's frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Placed {
    /// Among the [`BODIES`].
    pub(super) body: usize,
    pub(super) at: Vec3,
    pub(super) by: By,
}

/// A read file.
pub(super) struct SeamFile {
    /// A cell's edge and how far the texture tells a seam, m.
    cell: f32,
    reach: f32,
    boxes: [(Vec3, UVec3); BODIES],
    drips: Vec<Placed>,
    /// One more than the brick of each cell, 0 for a cell no seam is near, the hull's before the turret's.
    bricks: Vec<u16>,
    /// Those bricks, one after another.
    texels: Vec<u8>,
}

/// What a kind's surfaces bind of it.
pub(crate) struct Laid {
    /// The kind's table: what lay in it before, then the cells, then the places.
    pub(super) table: Vec<[u32; 4]>,
    pub(super) bodies: [Cells; BODIES],
    /// The lane of the first place.
    pub(super) places: u32,
    /// How far the texture tells a seam, m.
    pub(super) reach: f32,
    pub(super) seams: Image,
}

impl SeamFile {
    /// The file at `path`, whose bytes the certificate has named. Panics on one that is not laid out as
    /// the build writes it.
    pub(super) fn read(path: &Path) -> Self {
        (std::fs::read(path).map_err(|error| error.to_string()))
            .and_then(|bytes| Self::parse(&bytes))
            .unwrap_or_else(|error| panic!("{}: {error}", path.display()))
    }

    pub(super) fn parse(bytes: &[u8]) -> Result<Self, String> {
        let lanes = lanes(bytes)?;
        let Some((&[head, hull_low, hull, turret_low, turret], rest)) =
            lanes.split_first_chunk::<5>()
        else {
            return Err("it is shorter than its head".to_owned());
        };
        let [bricks, drips, cell, reach] = head;
        let point = |[x, y, z, _]: [u32; 4]| Vec3::from([x, y, z].map(f32::from_bits));
        let count = |[x, y, z, _]: [u32; 4]| UVec3::new(x, y, z);
        let boxes = [
            (point(hull_low), count(hull)),
            (point(turret_low), count(turret)),
        ];
        let cells: usize = boxes.iter().map(|(_, size)| product(*size)).sum();
        // Where the table and the bricks begin behind the head, in lanes.
        let table_at = 3 * drips as usize;
        let bricks_at = table_at + cells.div_ceil(8);
        let holds = bricks_at + bricks as usize * ACROSS.pow(3) / 16;
        if rest.len() != holds {
            return Err(format!(
                "it has {} lanes behind its head, which says {holds}",
                rest.len()
            ));
        }
        let drip = |lanes: &[[u32; 4]]| Placed {
            body: lanes[2][0] as usize,
            at: point(lanes[0]),
            by: By::Drip {
                half: f32::from_bits(lanes[0][3]),
                faces: point(lanes[1]),
                long: f32::from_bits(lanes[1][3]),
                pale: lanes[2][1] != 0,
            },
        };
        let words = rest[table_at..bricks_at].as_flattened().iter();
        Ok(Self {
            cell: f32::from_bits(cell) * (ACROSS - 1) as f32,
            reach: f32::from_bits(reach),
            boxes,
            drips: rest[..table_at].chunks(3).map(drip).collect(),
            bricks: (words.flat_map(|word| [*word as u16, (word >> 16) as u16]))
                .take(cells)
                .collect(),
            texels: bytes[bytes.len() - 16 * (holds - bricks_at)..].to_vec(),
        })
    }

    /// It behind `table`, its drips and `stains` in the cells they show in.
    pub(super) fn laid(self, mut table: Vec<[u32; 4]>, stains: &[Placed]) -> Laid {
        let places: Vec<Placed> = [self.drips.as_slice(), stains].concat();
        let mut lists = vec![Vec::new(); self.bricks.len()];
        let mut first = 0;
        let bodies = [0, 1].map(|body| {
            let (low, size) = self.boxes[body];
            for (nth, place) in places.iter().enumerate() {
                if place.body == body {
                    let reach = place.by.reach();
                    for cell in shown_in(place.at - low, &reach, self.cell, size) {
                        lists[first + cell].push(nth);
                    }
                }
            }
            let cells = Cells {
                low,
                per_metre: 1.0 / self.cell,
                size,
                first: (4 * table.len() + first) as u32,
            };
            first += product(size);
            cells
        });

        // One lane a place, the last of a cell's marked as such, and one list for all cells alike. Lane 0
        // is no place, for a cell with none names it.
        let mut listed = vec![[0; 4]];
        let mut found: HashMap<&[usize], usize> = HashMap::from([(&[][..], 0)]);
        let mut words = Vec::with_capacity(self.bricks.len());
        for (list, &brick) in lists.iter().zip(&self.bricks) {
            let start = *found.entry(list.as_slice()).or_insert_with(|| {
                let start = listed.len();
                listed.extend(list.iter().enumerate().map(|(nth, &place)| {
                    let Placed { body, at, by } = places[place];
                    by.lane(at - self.boxes[body].0, nth + 1 == list.len())
                }));
                start
            });
            let start = u16::try_from(start).unwrap_or_else(|_| {
                panic!(
                    "{} drips and stains fill more lists of places than a cell can name; stain fewer \
                     places, or smaller ones",
                    places.len()
                )
            });
            words.push(u32::from(brick) | u32::from(start) << 16);
        }
        words.resize(words.len().next_multiple_of(4), 0);
        table.extend_from_slice(words.as_chunks().0);
        let at = table.len() as u32;
        table.extend(listed);
        Laid {
            table,
            bodies,
            places: at,
            reach: self.reach,
            seams: picture(&self.texels),
        }
    }
}

fn product(size: UVec3) -> usize {
    size.x as usize * size.y as usize * size.z as usize
}

/// The bricks `texels`, [`ROW`] by [`ROW`] in each layer of them.
fn picture(texels: &[u8]) -> Image {
    const BRICK: usize = ACROSS * ACROSS * ACROSS;
    let across = ROW * ACROSS;
    let layers = (texels.len() / BRICK).div_ceil(ROW * ROW).max(1);
    let mut laid = vec![0; across * across * ACROSS * layers];
    for (nth, brick) in texels.as_chunks::<BRICK>().0.iter().enumerate() {
        let corner = [nth % ROW, nth / ROW % ROW, nth / (ROW * ROW)].map(|at| at * ACROSS);
        for (row, own) in brick.as_chunks::<ACROSS>().0.iter().enumerate() {
            let (y, z) = (corner[1] + row % ACROSS, corner[2] + row / ACROSS);
            let start = corner[0] + across * (y + across * z);
            laid[start..start + ACROSS].copy_from_slice(own);
        }
    }
    let size = Extent3d {
        width: across as u32,
        height: across as u32,
        depth_or_array_layers: (ACROSS * layers) as u32,
    };
    let (dimension, format) = (TextureDimension::D3, TextureFormat::R8Unorm);
    Image::new(
        size,
        dimension,
        laid,
        format,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// How far from its place a mark can show: along three axes at right angles, against each and along it, m.
struct Reach {
    axes: Mat3,
    back: Vec3,
    forth: Vec3,
    /// As far between the axes as along them, or a box.
    round: bool,
}

impl By {
    /// No less than `stained_at` in the shader draws of it.
    fn reach(self) -> Reach {
        let ball = |back: Vec3, forth: Vec3| Reach {
            axes: Mat3::IDENTITY,
            back,
            forth,
            round: true,
        };
        let around = |all: f32, up: f32| ball(Vec3::splat(all), Vec3::new(all, up, all));
        let aside = |wide: f32| 1.1 * wide.max(0.007) + WANDERS;
        // A run down whatever face it meets: how far all round, and how far up.
        let run = |wide: f32, long: f32, off: f32| {
            let all = Vec3::new(GONE * long, off, aside(wide)).length();
            (all, off.hypot(0.02))
        };
        match self {
            Self::Boots { reach, .. } => around(1.7 * reach, 1.7 * reach),
            // It rises: farther up than to the sides, and least down.
            Self::Soot { reach } => ball(
                Vec3::new(3.0, 2.0, 3.0) * reach,
                Vec3::new(3.0, 5.0, 3.0) * reach,
            ),
            Self::Fuel { wide, long } => {
                let (all, up) = run(wide, long, FUEL_OFF);
                let pool = 2.75 * wide;
                around(all.max(pool), up.max(pool))
            }
            Self::Rust { wide, long } => {
                let (all, up) = run(wide, long, RUN_OFF);
                around(all, up)
            }
            Self::Drip {
                half, long, faces, ..
            } => {
                let down = (faces * faces.y - Vec3::Y).normalize();
                let beside = Vec3::new(aside(half), 0.012, RUN_OFF);
                Reach {
                    axes: Mat3::from_cols(faces.cross(down), down, faces),
                    back: beside,
                    forth: beside.with_y(GONE * long),
                    round: false,
                }
            }
        }
    }

    /// Its place as the shader reads it: `at` from the corner of its body's cells, and whether it is the
    /// last of its list.
    fn lane(self, at: Vec3, last: bool) -> [u32; 4] {
        let (kind, wide, long, wall) = match self {
            Self::Boots { reach, worn } => (0, reach, worn, Vec3::ZERO),
            Self::Soot { reach } => (1, reach, 0.0, Vec3::ZERO),
            Self::Fuel { wide, long } => (2, wide, long, Vec3::ZERO),
            Self::Rust { wide, long } => (3, wide, long, Vec3::ZERO),
            Self::Drip {
                half,
                long,
                faces,
                pale,
            } => (if pale { 4 } else { 5 }, half, long, faces),
        };
        let step = |along: f32| {
            let step = (along * STEPS).round();
            assert!(
                (0.0..=65535.0).contains(&step),
                "{self:?}, {at} m from the corner of the box round all that is drawn of its body, has \
                 {along} m in it, and a place holds 0 to {} m",
                65535.0 / STEPS
            );
            step as u32
        };
        let last = u32::from(last) << 31;
        let [x, y, z] = wall
            .to_array()
            .map(|along| u32::from((along * 127.0).round() as i8 as u8));
        [
            step(at.x) | step(at.y) << 16,
            step(at.z) | kind << 16 | last,
            step(wide) | step(long) << 16,
            x | y << 8 | z << 16,
        ]
    }
}

/// The cells, `size` of them each `cell` m wide, in which a mark can show that lies at `at` from their low
/// corner and `reach`es so far.
fn shown_in(at: Vec3, reach: &Reach, cell: f32, size: UVec3) -> Vec<usize> {
    let far = reach.back.max(reach.forth);
    let spread = (0..3).fold(Vec3::ZERO, |sum, axis| {
        sum + reach.axes.col(axis).abs() * far[axis]
    });
    let size = size.as_ivec3();
    let low = ((at - spread) / cell).floor().as_ivec3().max(IVec3::ZERO);
    let high = ((at + spread) / cell).floor().as_ivec3().min(size - 1);
    // Half a cell as wide as it is along each axis of the reach.
    let half =
        Vec3::from([0, 1, 2].map(|axis| reach.axes.col(axis).abs().element_sum())) * cell / 2.0;
    let shows = move |x: i32, y: i32, z: i32| {
        let middle = (IVec3::new(x, y, z).as_vec3() + 0.5) * cell - at;
        let middle = reach.axes.transpose() * middle;
        // What of the cell is nearest to the place, in shares of the reach.
        let nearest = Vec3::ZERO.clamp(middle - half, middle + half);
        let share = nearest.max(Vec3::ZERO) / reach.forth + nearest.min(Vec3::ZERO) / reach.back;
        if reach.round {
            share.length_squared() < 1.0
        } else {
            share.abs().max_element() < 1.0
        }
    };
    let mut cells = Vec::new();
    for z in low.z..=high.z {
        for y in low.y..=high.y {
            for x in low.x..=high.x {
                if shows(x, y, z) {
                    cells.push((x + size.x * (y + size.y * z)) as usize);
                }
            }
        }
    }
    cells
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    /// THE SHADER FINDS A POINT'S SEAM AND ITS PLACES: point to cell to brick, and cell to a list with an end, as
    /// `cell_at`, `to_seam` and `stained_at` in `tank_places.wesl` walk them, with the numbers written there. The
    /// build checks the file and not where this module puts its parts. Fixture: a hull of 2 x 1 x 1 cells, a
    /// turret of one, 7 cm each, a brick in the hull's second and in the turret's, a drip on the turret and a
    /// stain on the hull. Mutants: a section's start off by a lane, the turret's cells counted from the hull's, a
    /// list without an end, a mark in no cell but its own.
    #[test]
    fn a_point_leads_to_its_seam_and_to_what_marks_it() {
        let bits = f32::to_bits;
        let mut lanes: Vec<[u32; 4]> = vec![
            [2, 1, bits(0.01), bits(0.02)],
            [bits(-0.07), 0, 0, 0],
            [2, 1, 1, 0],
            [0, bits(1.0), 0, 0],
            [1, 1, 1, 0],
            // At the turret's middle, on a wall that faces z, 1 cm wide and 1 cm long.
            [bits(0.035), bits(1.035), bits(0.035), bits(0.005)],
            [0, 0, bits(1.0), bits(0.01)],
            [1, 0, 0, 0],
            // The hull's cells, 0 and 1, and the turret's, 2.
            [1 << 16, 2, 0, 0],
        ];
        lanes.extend([[0x0101_0101; 4]; 32]);
        lanes.extend([[0x0202_0202; 4]; 32]);
        let bytes: Vec<u8> = (lanes.as_flattened().iter())
            .flat_map(|word| word.to_le_bytes())
            .collect();
        let read = || SeamFile::parse(&bytes).expect("the fixture is laid as the build lays it");
        let boots = Placed {
            body: 0,
            at: Vec3::new(-0.06, 0.03, 0.03),
            by: By::Boots {
                reach: 0.02,
                worn: 0.5,
            },
        };
        let before = vec![[7; 4]; 3];
        let laid = read().laid(before.clone(), &[boots]);
        assert_eq!(laid.table[..3], before);
        let shader = crate::vfx::gpu_layout_tests::shader("tank_places.wesl");
        for said in [
            format!("const ACROSS_BRICK: f32 = {ACROSS}.0;"),
            format!("const BRICKS: u32 = {ROW}u;"),
            format!("const PLACE_STEP: f32 = {};", 1.0 / STEPS),
        ] {
            assert!(shader.contains(&said), "tank_places.wesl lacks {said}");
        }

        // What a point of `body` finds: its brick's first texel, and each place of its cell's list.
        let texels = laid.seams.data.as_ref().expect("a texture has texels");
        let finds = |body: usize, at: Vec3| {
            let cells = laid.bodies[body];
            let cell = ((at - cells.low) * cells.per_metre).floor().as_uvec3();
            assert!(cell.cmplt(cells.size).all(), "{at} lies in {cells:?}");
            let nth = cells.first + cell.x + cells.size.x * (cell.y + cells.size.y * cell.z);
            let word = laid.table[nth as usize / 4][nth as usize % 4];
            let seam = (word & 0xffff)
                .checked_sub(1)
                .map(|brick| texels[8 * brick as usize]);
            let mut places = Vec::new();
            let mut lane = (word >> 16) as usize;
            while lane != 0 {
                let [xy, z, size, wall] = laid.table[laid.places as usize + lane];
                let corner = UVec3::new(xy & 0xffff, xy >> 16, z & 0xffff).as_vec3() / STEPS;
                let kind = z >> 16 & 0xff;
                let size = [size & 0xffff, size >> 16].map(|step| step as f32 / STEPS);
                let wall = [0, 8, 16].map(|at| (wall >> at) as u8 as i8);
                places.push((kind, cells.low + corner, size, wall));
                lane = if z >> 31 == 0 { lane + 1 } else { 0 };
            }
            (seam, places)
        };
        let only = |places: Vec<(u32, Vec3, [f32; 2], [i8; 3])>, at: Vec3| {
            let [(kind, found, size, wall)] = places[..] else {
                panic!("one place marks the cell: {places:?}")
            };
            assert!(found.distance(at) < 1.0 / STEPS, "{found} for {at}");
            (kind, size, wall)
        };
        let (seam, places) = finds(0, Vec3::new(-0.05, 0.03, 0.03));
        assert_eq!(
            (seam, only(places, boots.at)),
            (None, (0, [0.02, 0.5], [0; 3]))
        );
        // Farther from the boots than they show, 3.4 cm, lies the next cell.
        assert_eq!(finds(0, Vec3::splat(0.03)), (Some(1), vec![]));
        let (seam, places) = finds(1, Vec3::new(0.035, 1.01, 0.03));
        let drip = Vec3::new(0.035, 1.035, 0.035);
        let runs = (5, [0.005, 0.01], [0, 0, 127]);
        assert_eq!((seam, only(places, drip)), (Some(2), runs));

        assert!(SeamFile::parse(&bytes[..bytes.len() - 16]).is_err());
        assert!(SeamFile::parse(&bytes[..64]).is_err());
    }

    /// EVERY CELL A MARK SHOWS IN NAMES IT, or it would be cut along a straight line. Each kind is tried on walls
    /// that lean every way, at the bounds the shader puts on it, whose numbers it reads there: a drip on its own
    /// wall, what runs down the face it meets on any. Mutants: the cell's half taken along the wrong axes, a run
    /// counted from its end, one that goes no farther up than its pool.
    #[test]
    fn a_mark_is_in_every_cell_it_reaches() {
        let shader = crate::vfx::gpu_layout_tests::shader("tank_places.wesl");
        for (name, own) in [
            ("RUN_GONE", GONE),
            ("RUN_WANDERS", WANDERS),
            ("FUEL_OFF", FUEL_OFF),
            ("RUN_OFF", RUN_OFF),
        ] {
            let said = shader
                .split_once(&format!("const {name}: f32 = "))
                .and_then(|(_, rest)| rest.split_once(';'))
                .and_then(|(said, _)| said.parse::<f32>().ok());
            assert_eq!(said, Some(own), "{name} in tank_places.wesl");
        }
        let (at, cell, size) = (Vec3::new(1.52, 1.43, 1.47), 0.1, UVec3::splat(30));
        let (wide, long) = (0.05, 0.2);
        // Every way a face can lean that water runs down, a few of them each way round.
        let walls = (0..60).map(|nth| {
            let up = -0.7 + 1.6 * (nth / 6) as f32 / 9.0;
            let (sine, cosine) = (nth as f32).sin_cos();
            Vec3::new(cosine, 0.0, sine) * (1.0 - up * up).sqrt() + Vec3::Y * up
        });
        for wall in walls {
            let down = (wall * wall.y - Vec3::Y).normalize();
            let axes = Mat3::from_cols(wall.cross(down), down, wall);
            let drip = By::Drip {
                half: wide,
                long,
                faces: wall,
                pale: true,
            };
            for (by, off) in [
                (By::Fuel { wide, long }, FUEL_OFF),
                (By::Rust { wide, long }, RUN_OFF),
                (drip, RUN_OFF),
            ] {
                let cells = HashSet::<usize>::from_iter(shown_in(at, &by.reach(), cell, size));
                for step in 0..1000 {
                    let share = [step % 10, step / 10 % 10, step / 100].map(|n| n as f32 / 9.0);
                    let aside = (2.0 * share[0] - 1.0) * wide;
                    let own =
                        Vec3::new(aside, share[1] * GONE * long, (2.0 * share[2] - 1.0) * off);
                    let place = ((at + axes * (own * 0.999)) / cell).floor().as_uvec3();
                    let nth = place.x + size.x * (place.y + size.y * place.z);
                    assert!(cells.contains(&(nth as usize)), "{by:?} {own} on {wall}");
                }
                let few = if by == drip { 150 } else { 5000 };
                assert!(cells.len() < few, "{by:?} fills {} cells", cells.len());
            }
        }
    }
}
