//! Break relief, view only (ADR-0014): an element whose visual has an entry in
//! `assets/materials/fracture.ron` draws each chunk face a departed neighbour opened, and the
//! matter near it, displaced by one bounded field ([`Field`]), so a break reads broken while the
//! collider stays the law hull. A face no break reaches draws its bare hull face.
//!
//! - **Forms.** A rough relief moves matter every way, on a lattice `wavelength_m` wide, fading over
//!   a wavelength from a break. A torn one moves a grained element's matter along its grain alone,
//!   and only at an end: an open section ([`Cut::section`]). Its size is its
//!   member's thickness, its hull's least width across the grain: the tear varies across the grain
//!   on a lattice one thickness wide, moves a point `tear` thicknesses at most, and fades and varies
//!   along the grain over [`TORN_REACH`] times that.
//! - **Breaks.** A chunk's face on none of its element's hull planes is a cut; it is open while a
//!   chunk across it ([`across`]) is not drawn with it (gone, or on another piece). The edges of
//!   the open faces one mesh draws of an element, those its form draws, are its breaks ([`Breaks`]).
//! - **One field.** A point moves by [`Field::shift`] times its reach, one less its distance to the
//!   nearest break over the field's reach, at least zero: a function of its asset-frame position,
//!   its element's hull and the mesh's breaks alone, so faces sharing an edge draw one curve and a
//!   piece's open face, all of whose points lie on breaks, fits the hole it left. Within the reach
//!   of a hull plane a rough field fades its component along that plane's normal, and a torn one
//!   whole, over the run along its grain to a plane that grain crosses, square or not, so a point
//!   on the hull stays on it, the element's silhouette never moves, and so a member tapered on every
//!   side draws its cut clean. No point moves farther than the amplitude. An edge a break reaches is
//!   cut every pitch from its lexically first end, so each face drawing it draws the same points;
//!   one along a torn relief's grain, whose points the tear slides along it, draws its ends alone.
//! - **Triangles.** A face with a moved point ear-clips its drawn outline seen along its normal,
//!   which the bake proves no break folds ([`refuse_folds`]). An open face takes the
//!   field's normals ([`Field::normal`]); another keeps its plane's.
//! - **Limbs.** Wood drawn in its own bark ([`super::wood`]) is no hull, so nothing of it moves: the
//!   cut between two of its lengths tears instead, by the same field ([`Field::facets`]), in splinters
//!   of one thickness however thick the limb.
//! - **Optics.** A cut face is core: its substance's exposed colour, with its visual's [`Units`]
//!   drawn where the construction's joint planes cross it (`construction_surface.wesl` owns the
//!   vertex contract), read at its asset-frame position so they move with a fallen piece.

use std::collections::HashSet;
use std::sync::LazyLock;

use bevy::math::DVec2;

use super::*;
use crate::provenance::Sourced;

const FILE: &str = "assets/materials/fracture.ron";
const SHIPPED: &str = include_str!("../../../assets/materials/fracture.ron");

/// A visual's break look (module doc), its entry in [`FILE`].
#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
enum Relief {
    Rough {
        amplitude_m: Sourced<f32>,
        wavelength_m: Sourced<f32>,
        edge_pitch_m: Sourced<f32>,
        /// The units a break face shows, `None` for matter laid in none.
        units: Option<Units>,
    },
    Torn {
        /// The farthest a point moves, in its member's thicknesses.
        tear: Sourced<f32>,
        /// The thickness a limb drawn in its own bark tears by, m: a trunk splinters, where a sawn
        /// member snaps as one.
        splinter_m: Sourced<f32>,
    },
}

/// Resolution: a torn relief fades over this many amplitudes from a break and from a hull plane,
/// and its tear varies along the grain on a lattice as long. Along the grain it then stretches
/// matter by at most 4/8: value noise changes by one a lattice step, two amplitudes, and the reach
/// and the fade by one amplitude each (DERIVED). So no length along the grain is drawn under half
/// itself, and every face along the grain draws unfolded however far it tears.
const TORN_REACH: f32 = 8.0;

/// Resolution: a cut across a limb tears over this many amplitudes from the next one: each then moves at
/// most half the run between them, so no two cross (DERIVED).
const CUT_REACH: f32 = 2.0;

/// Resolution: a torn relief's edges are cut every quarter of its member's thickness, the lattice
/// its tear varies on across the grain: two samples to a half wavelength.
const TORN_PITCH: f32 = 0.25;

/// A relief as one element draws it (module doc): its visual's row resolved against the element at
/// load ([`Reliefs`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Field {
    /// Its visual, whose row a refusal names.
    visual: &'static str,
    form: Form,
    /// The farthest a point moves, m.
    pub(super) amplitude_m: f32,
    /// The lattice its noise varies on, every way or across the grain, m.
    wavelength_m: f32,
    /// How far from a break, and from a hull plane, it fades out, m; a torn relief's lattice along
    /// its grain.
    reach_m: f32,
    /// How often an edge a break reaches is cut, m.
    pitch_m: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Form {
    /// Every way, at every open face.
    Rough,
    /// Along unit `grain` at an end, read across it on the unit axes `across`.
    Torn { grain: Vec3, across: [Vec3; 2] },
}

/// Every row of [`FILE`], by visual.
static RELIEFS: LazyLock<BTreeMap<String, Relief>> =
    LazyLock::new(|| parse(SHIPPED).unwrap_or_else(|err| panic!("{err}")));

/// The units a construction is laid in, as its break faces show them: a joint of `mortar_linear`
/// colour and `joint_m` wide on each bed plane every `course_m` (one through `course_phase_m`
/// up), each head plane every `head_m` along an element's run and each leaf plane every `leaf_m`
/// across its depth from its face, heads and leaves shifting `stagger` of a unit each course. Every
/// `headers_every`-th course is of headers, one head wide and two leaves deep; the others are of
/// stretchers, two heads long and one leaf deep.
#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Units {
    pub(super) mortar_linear: Sourced<[f32; 3]>,
    pub(super) joint_m: Sourced<f32>,
    pub(super) course_m: Sourced<f32>,
    pub(super) course_phase_m: Sourced<f32>,
    pub(super) head_m: Sourced<f32>,
    pub(super) leaf_m: Sourced<f32>,
    pub(super) stagger: Sourced<f32>,
    pub(super) headers_every: Sourced<u32>,
}

/// Whether matter of `visual` tears along a grain: wood.
pub(super) fn tears(visual: &str) -> bool {
    matches!(RELIEFS.get(visual), Some(Relief::Torn { .. }))
}

/// The construction material's break records of the layer `visual`
/// ([`crate::construction_surface::LayerParams`], laid out as `construction_bindings.wesl`
/// states); zero for a visual without units, whose break faces show no joint.
pub(crate) fn break_params(visual: &str) -> [Vec4; 3] {
    match RELIEFS.get(visual) {
        Some(Relief::Rough {
            units: Some(units), ..
        }) => [
            Vec3::from_array(units.mortar_linear.0).extend(units.joint_m.0),
            Vec4::new(
                1.0 / units.course_m.0,
                units.course_phase_m.0,
                1.0 / units.head_m.0,
                1.0 / units.leaf_m.0,
            ),
            Vec4::new(units.stagger.0, 0.0, 0.0, 0.0),
        ],
        _ => [Vec4::ZERO; 3],
    }
}

/// The units `visual` is laid in; `None` for matter laid in none.
pub(super) fn units(visual: &str) -> Option<&'static Units> {
    match RELIEFS.get(visual)? {
        Relief::Rough { units, .. } => units.as_ref(),
        Relief::Torn { .. } => None,
    }
}

/// How a kind's view draws its breaks.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Reliefs {
    /// Per element: `None` for one that never breaks or whose visual draws bare.
    fields: Vec<Option<Field>>,
    /// Per law chunk, per face, its cut ([`across`]).
    across: Vec<Vec<Option<Cut>>>,
}

impl Reliefs {
    /// `asset`'s, laid out as `layout`, its substances' visuals named in `registry`. Refuses a
    /// substance naming no visual, what [`Field::of`] refuses, naming the element, and what [`across`]
    /// refuses.
    pub(crate) fn of(
        asset: &ConstructionAsset,
        layout: &Layout,
        registry: &crate::substances::SubstanceRegistry,
    ) -> Result<Self, String> {
        let field = |e: usize| {
            let element = &asset.elements[e];
            let name = &asset.materials[usize::from(element.material)];
            let visual = registry.visual(name).ok_or_else(|| {
                format!("substance {name:?} names no visual; author one in materials.ron")
            })?;
            if layout.elements[e].is_none() {
                return Ok(None); // It never breaks.
            }
            let Some((visual, relief)) = RELIEFS.get_key_value(visual) else {
                return Ok(None); // Its visual draws bare.
            };
            let hull = &layout.element_blocks[e];
            Field::of(visual, relief, element.surface_frame, hull)
                .map(Some)
                .map_err(|fix| format!("element {}: {fix}", element.name))
        };
        Ok(Self {
            fields: (0..layout.element_blocks.len())
                .map(field)
                .collect::<Result<_, String>>()?,
            across: across(layout)?,
        })
    }

    /// Element `e`'s; `None` where it never breaks or its visual draws bare.
    pub(super) fn of_element(&self, e: usize) -> Option<Field> {
        self.fields[e]
    }
}

fn parse(text: &str) -> Result<BTreeMap<String, Relief>, String> {
    let reliefs =
        crate::provenance::from_shipped_str::<crate::keyed_map::KeyedMap<Relief>>(FILE, text)?.0;
    let visuals = crate::tank_surface::VisualLibrary::parse(include_str!(
        "../../../assets/materials/visuals.ron"
    ))?;
    for (key, relief) in &reliefs {
        if visuals.get(key).is_none() {
            return Err(format!(
                "{FILE}: {key}: name a visual of assets/materials/visuals.ron"
            ));
        }
        relief
            .check()
            .map_err(|(field, fix)| format!("{FILE}: {key}.{field}: {fix}"))?;
    }
    Ok(reliefs)
}

/// Refuses construction `kind` where some break could fold a face of a relieved chunk
/// ([`Field::may_fold`]), so no face the draw ear-clips folds.
pub(crate) fn refuse_folds(kind: &ConstructionKind) -> Result<(), String> {
    for (e, field) in kind.relief.fields.iter().enumerate() {
        let Some(field) = field else {
            continue; // Drawn bare.
        };
        let possible = Breaks::possible(kind, e, field);
        if let Some(c) = (kind.layout.chunks_of(e)).find(|&c| field.may_fold(kind, c, &possible)) {
            let visual = field.visual;
            let knob = match field.form {
                Form::Rough => "amplitude_m",
                Form::Torn { .. } => "tear",
            };
            return Err(format!(
                "chunk {c}: a break could fold a face's outline under {visual}'s relief; lower \
                 {FILE}: {visual}.{knob}"
            ));
        }
    }
    Ok(())
}

// Integer hash constants define the noise, not authored magnitudes.
fn hash(p: IVec3, channel: u32) -> f32 {
    let mut h = (p.x as u32).wrapping_mul(0x8da6_b343)
        ^ (p.y as u32).wrapping_mul(0xd816_3841)
        ^ (p.z as u32).wrapping_mul(0xcb1a_b31f)
        ^ channel;
    h ^= h >> 16;
    h = h.wrapping_mul(0x7feb_352d);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846c_a68b);
    h ^= h >> 16;
    (h >> 8) as f32 / ((1u32 << 24) - 1) as f32
}

/// Value noise in `[0, 1]`, affine within each tetrahedron of the Freudenthal split of the unit
/// lattice.
fn noise(p: Vec3, channel: u32) -> f32 {
    let base = p.floor();
    let f = p - base;
    let mut axes = [(f.x, IVec3::X), (f.y, IVec3::Y), (f.z, IVec3::Z)];
    axes.sort_by(|a, b| b.0.total_cmp(&a.0));
    let [(hi, a), (mid, b), (lo, _)] = axes;
    let origin = base.as_ivec3();
    hash(origin, channel) * (1.0 - hi)
        + hash(origin + a, channel) * (hi - mid)
        + hash(origin + a + b, channel) * (mid - lo)
        + hash(origin + IVec3::ONE, channel) * lo
}

/// Resolution: the grid (points per metre, 2²⁴) the clipper reads an outline on, so its turns are
/// integers: exact, and the same on every platform. A point snaps at most 4.2e-8 m (half a cell's
/// diagonal, DERIVED), under an f32's ulp at a metre.
const GRID_PER_M: f64 = 16_777_216.0;

/// Resolution: an open face's normal reads the field's slope between points this share of
/// `wavelength_m` either side of a vertex. The noise is flat within each cell of a lattice one
/// wavelength wide and its slope jumps at a cell's edge; a quarter-wavelength read blends the
/// cells a vertex borders, and a wider one would flatten the relief it shades.
const SLOPE_STEP: f32 = 0.125;

/// A corner's identity: the bits of its baked coordinates.
pub(super) fn key(p: Vec3) -> [u32; 3] {
    p.to_array().map(f32::to_bits)
}

/// An edge's identity, whichever way a face walks it.
fn edge(a: Vec3, b: Vec3) -> [[u32; 3]; 2] {
    let (a, b) = (key(a), key(b));
    if a <= b { [a, b] } else { [b, a] }
}

/// A polygon's edges, each from its corner to the next.
fn edges(corners: &[Vec3]) -> impl Iterator<Item = (Vec3, Vec3)> + '_ {
    corners
        .iter()
        .zip(corners.iter().cycle().skip(1))
        .map(|(a, b)| (*a, *b))
}

/// The breaks one mesh draws of one element (module doc).
#[derive(Default)]
pub(super) struct Breaks {
    /// Each open face: its chunk and its place in [`Block::faces`] order.
    open: HashSet<(usize, usize)>,
    /// Their edges.
    edges: Vec<(Vec3, Vec3)>,
}

impl Breaks {
    /// Element `e`'s breaks under `field` where the chunks `drawn` names are drawn together.
    pub(super) fn of(
        kind: &ConstructionKind,
        e: usize,
        field: &Field,
        drawn: &dyn Fn(usize) -> bool,
    ) -> Self {
        let open = |across: &[u16]| across.iter().any(|&o| !drawn(usize::from(o)));
        Self::opened(kind, e, field, drawn, &open)
    }

    /// Every break `field` can draw of element `e`: each cut face it draws, open.
    fn possible(kind: &ConstructionKind, e: usize, field: &Field) -> Self {
        Self::opened(kind, e, field, &|_| true, &|across| !across.is_empty())
    }

    /// Element `e`'s breaks under `field` among the chunks `drawn` names, a cut face open where
    /// `open` holds of the chunks across it.
    fn opened(
        kind: &ConstructionKind,
        e: usize,
        field: &Field,
        drawn: &dyn Fn(usize) -> bool,
        open: &dyn Fn(&[u16]) -> bool,
    ) -> Self {
        let mut breaks = Self::default();
        let mut seen = HashSet::new();
        for c in kind.layout.chunks_of(e).filter(|&c| drawn(c)) {
            let open: Vec<usize> = (kind.relief.across[c].iter().enumerate())
                .filter(|(_, cut)| {
                    cut.as_ref()
                        .is_some_and(|cut| open(&cut.across) && field.draws(cut))
                })
                .map(|(k, _)| k)
                .collect();
            if open.is_empty() {
                continue; // Every face shut, on the hull, or one its form draws bare.
            }
            let faces = kind.layout.blocks[c].faces();
            for k in open {
                breaks.open.insert((c, k));
                let new = edges(&faces[k].1).filter(|&(a, b)| seen.insert(edge(a, b)));
                breaks.edges.extend(new);
            }
        }
        breaks
    }

    /// Whether it holds none, so every face draws bare.
    pub(super) fn is_empty(&self) -> bool {
        self.edges.is_empty()
    }

    /// Those that can reach the box `min`–`max`: within `reach` of it.
    fn near(&self, (min, max): (Vec3, Vec3), reach: f32) -> Vec<(Vec3, Vec3)> {
        let (lo, hi) = (min - reach, max + reach);
        self.edges
            .iter()
            .filter(|(a, b)| a.min(*b).cmple(hi).all() && a.max(*b).cmpge(lo).all())
            .copied()
            .collect()
    }
}

/// How deep `p` lies in the reach of `breaks`: one on a break, falling to zero `span` from the
/// nearest.
fn reach(breaks: &[(Vec3, Vec3)], p: Vec3, span: f32) -> f32 {
    let nearest = breaks
        .iter()
        .map(|&(a, b)| {
            let t = ((p - a).dot(b - a) / a.distance_squared(b)).clamp(0.0, 1.0);
            p.distance(a.lerp(b, t))
        })
        .fold(f32::INFINITY, f32::min);
    (1.0 - nearest / span).max(0.0)
}

impl Relief {
    /// The field it breaks, and the fix.
    fn check(&self) -> Result<(), (&'static str, String)> {
        let (lengths, units): (&[(&'static str, f32)], _) = match self {
            Self::Rough {
                amplitude_m,
                wavelength_m,
                edge_pitch_m,
                units,
            } => (
                &[
                    ("amplitude_m", amplitude_m.0),
                    ("wavelength_m", wavelength_m.0),
                    ("edge_pitch_m", edge_pitch_m.0),
                ],
                units.as_ref(),
            ),
            Self::Torn { tear, splinter_m } => {
                (&[("tear", tear.0), ("splinter_m", splinter_m.0)], None)
            }
        };
        for &(field, value) in lengths {
            if !(value.is_finite() && value > 0.0) {
                return Err((field, "use a positive finite value".into()));
            }
        }
        units.map_or(Ok(()), Units::check)
    }
}

impl Field {
    /// `relief`, `visual`'s row, as an element framed `frame` with hull `hull` draws it. Refuses a
    /// torn relief where the element declares no grain.
    fn of(
        visual: &'static str,
        relief: &Relief,
        frame: SurfaceFrame,
        hull: &Block,
    ) -> Result<Self, String> {
        match relief {
            Relief::Rough {
                amplitude_m,
                wavelength_m,
                edge_pitch_m,
                ..
            } => Ok(Self {
                visual,
                form: Form::Rough,
                amplitude_m: amplitude_m.0,
                wavelength_m: wavelength_m.0,
                reach_m: wavelength_m.0,
                pitch_m: edge_pitch_m.0,
            }),
            Relief::Torn { tear, .. } => {
                let SurfaceFrame::Grain(axis) = frame else {
                    return Err(format!(
                        "{visual}'s relief tears along a grain, and its element declares none: \
                         frame it surface_frame: Grain(axis) in a substance that states its \
                         grain, or give {visual} a Rough relief in assets/materials/fracture.ron"
                    ));
                };
                let grain = Vec3::from_array(axis).normalize();
                let (u, v) = grain.any_orthonormal_pair();
                // The member's thickness: its hull's least width across the grain, which lies
                // square to an edge of the hull's shadow along the grain, so to a line joining two
                // of its points there.
                let shadow: Vec<Vec2> = (hull.points.iter())
                    .map(|p| Vec2::new(p.dot(u), p.dot(v)))
                    .collect();
                let width = |toward: Vec2| {
                    let along = shadow.iter().map(|q| q.dot(toward));
                    along.clone().fold(f32::NEG_INFINITY, f32::max)
                        - along.fold(f32::INFINITY, f32::min)
                };
                let thickness = (shadow.iter())
                    .flat_map(|a| {
                        shadow
                            .iter()
                            .filter_map(|b| (*b - *a).perp().try_normalize())
                    })
                    .map(width)
                    .reduce(f32::min)
                    .expect("an admitted hull is solid, so its shadow holds two points apart");
                Ok(Self::torn(visual, grain, (tear.0, thickness), TORN_REACH))
            }
        }
    }

    /// How a limb of `material` drawn in its own bark, its fibres along unit `grain`, tears between two
    /// of its lengths. Refuses a material whose visual states no tear.
    pub(super) fn of_limb(material: &str, grain: Vec3) -> Result<Self, String> {
        let registry = crate::substances::SubstanceRegistry::shipped_static();
        let visual = (registry.visual(material))
            .expect("a kind drawn in limbs was admitted by its substances' visuals");
        match RELIEFS.get_key_value(visual) {
            Some((visual, Relief::Torn { tear, splinter_m })) => {
                let member = (tear.0, splinter_m.0);
                Ok(Self::torn(visual, grain, member, CUT_REACH))
            }
            Some((_, Relief::Rough { .. })) | None => Err(format!(
                "{FILE}: {visual}: author a Torn relief; {material:?} wears it, and a limb of it tears"
            )),
        }
    }

    /// This tear across a limb held to `most_m` to either side.
    pub(super) fn held_to(self, most_m: f32) -> Self {
        let amplitude_m = self.amplitude_m.min(most_m);
        Self {
            amplitude_m,
            reach_m: CUT_REACH * amplitude_m,
            ..self
        }
    }

    /// The field that tears `visual` along unit `grain` by up to `tear` times `thickness`, fading over
    /// `reach` amplitudes.
    fn torn(visual: &'static str, grain: Vec3, (tear, thickness): (f32, f32), reach: f32) -> Self {
        let amplitude_m = tear * thickness;
        Self {
            visual,
            form: Form::Torn {
                grain,
                across: grain.any_orthonormal_pair().into(),
            },
            amplitude_m,
            wavelength_m: thickness,
            reach_m: reach * amplitude_m,
            pitch_m: TORN_PITCH * thickness,
        }
    }

    /// The cut `plane` makes across a limb, as it tears where the limb's wood `pieces` lies, each piece
    /// its places. Over each corner of the lattice across the grain it runs where [`Self::shift`] takes
    /// the plane's point, held off the limb's cuts `beside` it, and flat between three; so whoever asks
    /// gets one cut, and both sides of a break fit. The plane itself where no piece lies within a tear
    /// of it.
    pub(super) fn facets(
        &self,
        plane: Vec4,
        beside: &[Vec4],
        pieces: impl Iterator<Item = impl Iterator<Item = Vec3>>,
    ) -> Vec<Facet> {
        let Form::Torn {
            grain,
            across: [u, v],
        } = self.form
        else {
            panic!("a limb is cut by the tear `Field::of_limb` admitted");
        };
        let lean = plane.truncate().dot(grain);
        // How far along the grain `p` lies past the plane.
        let past = |p: Vec3| (plane.truncate().dot(p) + plane.w) / lean;
        let on = |p: Vec3| (Vec2::new(u.dot(p), v.dot(p)) / self.wavelength_m).extend(past(p));
        let over = pieces
            .map(|piece| {
                (piece.map(on)).fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(lo, hi), p| {
                    (lo.min(p), hi.max(p))
                })
            })
            .filter(|(lo, hi)| lo.z < self.amplitude_m && hi.z > -self.amplitude_m)
            .reduce(|(lo, hi), (low, high)| (lo.min(low), hi.max(high)));
        let Some((lo, hi)) = over else {
            return vec![Facet::flat(plane)];
        };
        let [lo, hi] = [lo, hi].map(|at| at.truncate().floor().as_ivec2());
        let beside: Vec<(Vec3, f32)> = (beside.iter())
            .map(|other| (other.truncate(), -other.w))
            .collect();
        let corner = |at: IVec2| {
            let p = (u * at.x as f32 + v * at.y as f32) * self.wavelength_m;
            let p = p - grain * past(p);
            p + self.shift(p, &beside)
        };
        // Under it lies what comes to at most `at` along `axis`.
        let side = |axis: Vec3, at: i32| (axis / self.wavelength_m).extend(-(at as f32));
        let mut facets = Vec::new();
        for (x, y) in (lo.x..=hi.x).flat_map(|x| (lo.y..=hi.y).map(move |y| (x, y))) {
            let (at, split) = (IVec2::new(x, y), side(u - v, x - y));
            for (tip, column) in [
                (IVec2::X, vec![-side(v, y), side(u, x + 1), -split]),
                (IVec2::Y, vec![-side(u, x), side(v, y + 1), split]),
            ] {
                let [a, b, c] = [at, at + tip, at + IVec2::ONE].map(corner);
                let n = (b - a).cross(c - a).normalize();
                let up = if n.dot(grain) * lean < 0.0 { -n } else { n };
                facets.push(Facet {
                    column,
                    face: up.extend(-up.dot(a)),
                });
            }
        }
        facets
    }

    /// Whether an open `cut` draws relief: any under a rough relief, a section under a torn one.
    fn draws(&self, cut: &Cut) -> bool {
        match self.form {
            Form::Rough => true,
            Form::Torn { .. } => cut.section,
        }
    }

    /// The field's displacement at `p` in the element bounded by `hull` (its planes), before its
    /// reach (module doc).
    fn shift(&self, p: Vec3, hull: &[(Vec3, f32)]) -> Vec3 {
        let mut d = match self.form {
            Form::Rough => {
                let at = p / self.wavelength_m;
                let d = Vec3::new(noise(at, 0), noise(at, 1), noise(at, 2)) * 2.0 - Vec3::ONE;
                d * (self.amplitude_m / 3.0_f32.sqrt())
            }
            Form::Torn {
                grain,
                across: [u, v],
            } => {
                let at = Vec3::new(
                    u.dot(p) / self.wavelength_m,
                    v.dot(p) / self.wavelength_m,
                    grain.dot(p) / self.reach_m,
                );
                // The run along the grain to the nearest hull plane it crosses, over the reach. The
                // tear's component along an oblique end's normal, taken out alone, would leave the
                // rest sliding down that end, off the grain. A plane the whole tear leaves by no more
                // than the hull's own tolerance leans by rounding alone, and fades nothing.
                let fade = (hull.iter())
                    .map(|&(n, offset)| (n.dot(grain).abs(), (n.dot(p) - offset).abs()))
                    .filter(|(lean, _)| lean * self.amplitude_m > PLANE_TOLERANCE_M)
                    .map(|(lean, depth)| depth / lean / self.reach_m)
                    .fold(1.0, f32::min);
                return grain * ((noise(at, 0) * 2.0 - 1.0) * self.amplitude_m * fade);
            }
        };
        let mut near: Vec<(Vec3, f32)> = hull
            .iter()
            .map(|&(n, offset)| (n, 1.0 - (n.dot(p) - offset).abs() / self.reach_m))
            .filter(|(_, weight)| *weight > 0.0)
            .collect();
        // Nearest first, each against the directions already taken out, so a point on several hull
        // planes keeps none of their normals whichever order the hull lists them in, and a plane
        // parallel to a nearer one adds nothing.
        near.sort_by(|a, b| b.1.total_cmp(&a.1));
        let mut taken: Vec<Vec3> = Vec::with_capacity(3);
        for (n, weight) in near {
            let rest = taken.iter().fold(n, |m, u| m - *u * u.dot(m));
            if rest.length_squared() < 1.0 - ON_PLANE_MIN_COS * ON_PLANE_MIN_COS {
                continue;
            }
            let u = rest.normalize();
            // A fade, not a cut: a hard projection would tear a face at the fade's edge.
            d -= u * (u.dot(d) * weight);
            taken.push(u);
        }
        d
    }

    /// `p` as drawn in the element bounded by `hull` beside the breaks `near` it.
    fn drawn(&self, p: Vec3, hull: &[(Vec3, f32)], near: &[(Vec3, Vec3)]) -> Vec3 {
        let reach = reach(near, p, self.reach_m);
        if reach > 0.0 {
            p + self.shift(p, hull) * reach
        } else {
            p
        }
    }

    /// The field's unit normal at `p` on an open face of outward normal `n`, in the element
    /// bounded by `hull`. Every point of an open face lies on a break, at full reach, so the face
    /// is the surface [`Self::shift`] alone carries its plane to: `n`, less the slope across the
    /// plane of the shift's height along `n` ([`SLOPE_STEP`]). Its part along `n` is one before
    /// it is scaled, so no outline, however thin its triangles, leaves a vertex without a normal.
    fn normal(&self, p: Vec3, n: Vec3, hull: &[(Vec3, f32)]) -> Vec3 {
        let step = self.wavelength_m * SLOPE_STEP;
        let (t, b) = n.any_orthonormal_pair();
        let slope = |along: Vec3| {
            let rise = self.shift(p + along * step, hull) - self.shift(p - along * step, hull);
            along * (rise.dot(n) / (2.0 * step))
        };
        (n - slope(t) - slope(b)).normalize()
    }

    /// How far (m) f32 rounding can part a point and an edge of a face of law `corners` as the
    /// draw computes its outline from where the gate's reasoning has them ([`ROUNDING_ULPS`]).
    fn rounding(&self, corners: &[Vec3]) -> f64 {
        let steepness = 1.0 + f64::from(self.amplitude_m / self.reach_m);
        let extent =
            (corners.iter().map(|p| p.abs().max_element())).fold(0.0, f32::max) + self.amplitude_m;
        ROUNDING_ULPS * f64::from(f32::EPSILON * extent) * steepness
    }

    /// Edge `a`–`b`'s points from `a` as a reached edge draws them, its far end left to the next
    /// edge: `a`, then a point every pitch (module doc); `a` alone along a torn relief's grain.
    fn samples(&self, a: Vec3, b: Vec3) -> Vec<Vec3> {
        if let Form::Torn { grain, .. } = self.form
            && (b - a).normalize().dot(grain).abs() > ON_PLANE_MIN_COS
        {
            return vec![a];
        }
        let (lo, hi) = if key(a) <= key(b) { (a, b) } else { (b, a) };
        let steps = (lo.distance(hi) / self.pitch_m).ceil().max(1.0) as usize;
        let mut inner: Vec<Vec3> = (1..steps)
            .map(|k| lo.lerp(hi, k as f32 / steps as f32))
            .collect();
        if lo != a {
            inner.reverse();
        }
        let mut points = vec![a];
        points.extend(inner);
        points
    }

    /// Edge `a`–`b`'s points from `a`, its far end left to the next edge: its [`Self::samples`]
    /// where a break `near` it reaches the edge, else `a` alone.
    fn points(&self, a: Vec3, b: Vec3, near: &[(Vec3, Vec3)]) -> Vec<Vec3> {
        if near.is_empty() {
            return vec![a];
        }
        let samples = self.samples(a, b);
        let reached = (samples.iter().chain([&b])).any(|&p| reach(near, p, self.reach_m) > 0.0);
        if reached { samples } else { vec![a] }
    }

    /// Chunk `c`'s faces as drawn beside `breaks`, in [`Block::faces`] order (module doc).
    fn outlines(&self, kind: &ConstructionKind, c: usize, breaks: &Breaks) -> Vec<Outline> {
        let hull = &kind.layout.element_blocks[usize::from(kind.layout.element_of[c])].planes;
        let block = &kind.layout.blocks[c];
        let near = breaks.near((block.min, block.max), self.reach_m);
        block
            .faces()
            .into_iter()
            .zip(&kind.relief.across[c])
            .enumerate()
            .map(|(k, ((n, corners), across))| {
                let law: Vec<Vec3> = edges(&corners)
                    .flat_map(|(a, b)| self.points(a, b, &near))
                    .collect();
                let open = breaks.open.contains(&(c, k));
                let normal = |&p: &Vec3| if open { self.normal(p, n, hull) } else { n };
                Outline {
                    n,
                    cut: across.is_some(),
                    normals: law.iter().map(normal).collect(),
                    drawn: law.iter().map(|&p| self.drawn(p, hull, &near)).collect(),
                    wander_m: self.rounding(&corners),
                    corners,
                }
            })
            .collect()
    }

    /// Edge `a`–`b` of element `e` as drawn beside its `breaks`, both ends included (module doc).
    pub(super) fn line(
        &self,
        kind: &ConstructionKind,
        e: usize,
        breaks: &Breaks,
        (a, b): (Vec3, Vec3),
    ) -> Vec<Vec3> {
        let hull = &kind.layout.element_blocks[e].planes;
        let near = breaks.near((a.min(b), a.max(b)), self.reach_m);
        let mut points = self.points(a, b, &near);
        points.push(b);
        (points.into_iter())
            .map(|p| self.drawn(p, hull, &near))
            .collect()
    }

    /// Whether some break of the `possible` ones could fold a face of chunk `c`, hull or cut
    /// ([`Self::face_may_fold`]).
    fn may_fold(&self, kind: &ConstructionKind, c: usize, possible: &Breaks) -> bool {
        let hull = &kind.layout.element_blocks[usize::from(kind.layout.element_of[c])].planes;
        let block = &kind.layout.blocks[c];
        let near = possible.near((block.min, block.max), self.reach_m);
        !near.is_empty()
            && (block.faces().into_iter())
                .any(|(n, corners)| self.face_may_fold(hull, n, &corners, &near))
    }

    /// Whether some break among `near` could fold the face of outward normal `n` and law
    /// `corners` in the element bounded by `hull` ([`folds`]): its edges sampled as a reached edge
    /// is, each point one of them reaches moved by its shift times its reach, which changes by at
    /// most one over the field's reach per metre ([`reach`]). Any break draws the face as that
    /// outline at the reach the break gives, less the points no break reaches, which lie on its law
    /// edges. The margin is [`FOLD_MARGIN_M`] and twice [`Self::rounding`]: once for the draw
    /// computing that outline in f32, once for the clipper straightening each run of it by as much
    /// ([`ears`]).
    fn face_may_fold(
        &self,
        hull: &[(Vec3, f32)],
        n: Vec3,
        corners: &[Vec3],
        near: &[(Vec3, Vec3)],
    ) -> bool {
        let slope = 1.0 / f64::from(self.reach_m);
        let t = (corners[1] - corners[0]).normalize();
        let b = n.cross(t);
        let flat = |v: Vec3| DVec2::new(f64::from(v.dot(t)), f64::from(v.dot(b)));
        let points: Vec<Vec3> = (edges(corners))
            .flat_map(|(a, b)| self.samples(a, b))
            .collect();
        let law: Vec<DVec2> = points.iter().map(|&p| flat(p)).collect();
        let moves = |p: Vec3| reach(near, p, self.reach_m) > 0.0;
        let shift: Vec<DVec2> = (points.iter())
            .map(|&p| {
                if moves(p) {
                    flat(self.shift(p, hull))
                } else {
                    DVec2::ZERO
                }
            })
            .collect();
        folds(
            &law,
            &shift,
            slope,
            FOLD_MARGIN_M + 2.0 * self.rounding(corners),
        )
    }

    /// Chunk `c` of element `look`'s faces, drawn `offset` back and tagged `tag`, beside `breaks`
    /// (module doc).
    pub(super) fn chunk(
        &self,
        faces: &mut Faces,
        kind: &ConstructionKind,
        c: usize,
        look: &ElementLook,
        (offset, tag): (Vec3, f32),
        breaks: &Breaks,
    ) {
        let e = usize::from(kind.layout.element_of[c]);
        for face in self.outlines(kind, c, breaks) {
            let skin = hull_skin(kind, e, face.n, &face.corners);
            if face.drawn == face.corners {
                faces.face(face.n, &face.corners, look, offset, (tag, skin));
                continue;
            }
            let skin = if face.cut { Skin::Core } else { skin };
            let vertices: Vec<(Vec3, Vec3)> =
                (face.drawn.iter().copied().zip(face.normals.iter().copied())).collect();
            // A simple outline, counter-clockwise, always clips.
            let triangles = ears(&face.flat(&face.drawn), face.wander_m).unwrap_or_else(|| {
                panic!(
                    "construction {}: a break folds a face of chunk {c} under {}'s relief; bake it \
                     again (`bake-constructions`), which refuses it",
                    kind.asset.id, self.visual
                )
            });
            faces.polygon(face.n, &vertices, &triangles, look, offset, (tag, skin));
        }
    }
}

/// One flat part of a cut across a limb ([`Field::facets`]).
pub(super) struct Facet {
    /// The planes along the grain that the wood it cuts lies under: none for a cut of one facet.
    pub(super) column: Vec<Vec4>,
    /// Its own, what lies past the cut above it.
    pub(super) face: Vec4,
}

impl Facet {
    /// A cut that is `plane`.
    pub(super) fn flat(plane: Vec4) -> Self {
        Self {
            column: Vec::new(),
            face: plane,
        }
    }
}

impl Units {
    /// The field it breaks, and the fix.
    fn check(&self) -> Result<(), (&'static str, String)> {
        for (field, value) in [
            ("units.joint_m", self.joint_m.0),
            ("units.course_m", self.course_m.0),
            ("units.head_m", self.head_m.0),
            ("units.leaf_m", self.leaf_m.0),
        ] {
            if !(value.is_finite() && value > 0.0) {
                return Err((field, "use a positive finite length".into()));
            }
        }
        for (field, value) in [
            ("units.course_phase_m", self.course_phase_m.0),
            ("units.stagger", self.stagger.0),
        ] {
            if !value.is_finite() {
                return Err((field, "use a finite value".into()));
            }
        }
        if self.joint_m.0 >= self.course_m.0.min(self.head_m.0).min(self.leaf_m.0) {
            return Err((
                "units.joint_m",
                "keep the joint narrower than course_m, head_m and leaf_m, or the break shows no unit"
                    .into(),
            ));
        }
        if self.headers_every.0 == 0 {
            return Err(("units.headers_every", "use a whole number over 0".into()));
        }
        if (self.mortar_linear.0.iter()).any(|v| !(0.0..=1.0).contains(v)) {
            return Err(("units.mortar_linear", "use linear RGB in [0, 1]".into()));
        }
        Ok(())
    }
}

/// One face of a chunk as drawn ([`Field::outlines`]).
struct Outline {
    /// Outward unit normal of its law plane.
    n: Vec3,
    /// Its law corners, counter-clockwise seen from outside.
    corners: Vec<Vec3>,
    /// Its corners with the points its reached edges add, in order, as drawn.
    drawn: Vec<Vec3>,
    /// Each drawn point's unit normal: the field's on a face its breaks open ([`Field::normal`]),
    /// else `n`.
    normals: Vec<Vec3>,
    /// Whether it lies on none of its element's hull planes.
    cut: bool,
    /// How far (m) rounding moves a drawn point off a straight run ([`Field::rounding`]).
    wander_m: f64,
}

impl Outline {
    /// `outline` seen along its normal.
    fn flat(&self, outline: &[Vec3]) -> Vec<Vec2> {
        let t = (self.corners[1] - self.corners[0]).normalize();
        let b = self.n.cross(t);
        outline
            .iter()
            .map(|p| Vec2::new(p.dot(t), p.dot(b)))
            .collect()
    }
}

/// A face of a law chunk inside its element ([`across`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Cut {
    /// The chunks of its element whose joints lie on it.
    pub(super) across: Vec<u16>,
    /// Whether its joint is a section ([`crate::construction::fracture::Bond::Section`]).
    pub(super) section: bool,
}

/// Per law chunk, per face of its block in [`Block::faces`] order: `None` on one of its element's
/// hull planes, else its cut. Refuses a joint on no face of its chunk, and one inside an element on
/// a hull face (a cell too thin to tell apart).
fn across(layout: &Layout) -> Result<Vec<Vec<Option<Cut>>>, String> {
    let mut across: Vec<Vec<Option<Cut>>> = (0..layout.blocks.len())
        .map(|c| {
            let hull = &layout.element_blocks[usize::from(layout.element_of[c])].planes;
            layout.blocks[c]
                .faces()
                .into_iter()
                .map(|(n, corners)| {
                    let on_hull = hull.iter().any(|&plane| on_plane(plane, n, &corners));
                    (!on_hull).then(Cut::default)
                })
                .collect()
        })
        .collect();
    for (j, joint) in layout.joints.iter().enumerate() {
        let Side::Chunk(b) = joint.b else {
            continue; // An anchor lies on the hull.
        };
        if layout.element_of[joint.a] != layout.element_of[b] {
            continue; // Another element's joint lies on the hull.
        }
        for (c, other) in [(joint.a, b), (b, joint.a)] {
            // The plane its normal matches best: two faces a few degrees apart both hold a
            // centroid near their shared edge.
            let planes = &layout.blocks[c].planes;
            let aligned = |k: usize| planes[k].0.dot(joint.normal).abs();
            let on =
                |(n, o): (Vec3, f32)| (n.dot(joint.centroid) - o).abs() < CRACK_FACE_TOLERANCE_M;
            let face = (0..planes.len())
                .filter(|&k| aligned(k) > ON_PLANE_MIN_COS && on(planes[k]))
                .max_by(|&i, &j| aligned(i).total_cmp(&aligned(j)))
                .ok_or_else(|| format!("joint {j} lies on no face of its chunk {c}"))?;
            let cut = across[c][face].as_mut().ok_or_else(|| {
                format!(
                    "chunk {c}'s face holding joint {j} lies on its element's hull: the cell \
                     there must be thicker than {CRACK_FACE_TOLERANCE_M} m"
                )
            })?;
            cut.across
                .push(u16::try_from(other).expect("law chunks fit the wire's u16"));
            cut.section |= matches!(joint.bond, crate::construction::fracture::Bond::Section(_));
        }
    }
    Ok(across)
}

/// Resolution: the outline the clipper clips keeps each point this far (m) from every edge it
/// does not end, at every reach. The clipper is owed more than twice its grid's snap (8.4e-8 m,
/// [`GRID_PER_M`], DERIVED), which keeps the outline it reads simple; a tenth of a millimetre is
/// a thousand times that and under anything a break shows, so the gate holds no face a player
/// could tell from one it passes.
const FOLD_MARGIN_M: f64 = 1e-4;

/// Resolution: the most f32 rounding parts a point and an edge of the outline the draw computes
/// from the one [`folds`] reasons about, in ulps of the face's farthest coordinate (shift
/// included) times one more than the field's amplitude over its reach (DERIVED). Per point:
/// adding the shift rounds each component half an ulp (0.9 together); seeing it along the normal
/// rounds each of two coordinates under 2.6 (three products, two sums; 3.7 together), in the draw
/// and in the gate; and its reach, off by under four ulps over the field's reach, carries a shift
/// of at most the amplitude. That is under 8.3 a point and 16.6 a pair; 32 is 1.9 times that.
const ROUNDING_ULPS: f64 = 32.0;

/// Whether some reach could fold the outline `law`, seen along its normal and counter-clockwise,
/// each point moved by its `shift` times a reach in `[0, 1]` that changes by at most `slope` per
/// metre: bring a point within `margin` (m) of an edge it does not end. At no reach it is its law
/// face, simple; a reach scaled down to none stays a reach, and an outline turns non-simple only
/// through a point meeting such an edge, so one that no reach brings that close is simple and
/// counter-clockwise at every reach (DERIVED). A point stays clear of an edge at every reach when
/// it lies apart from the edge across their largest shift, or on the edge line's inner side,
/// before its start or past its end.
fn folds(law: &[DVec2], shift: &[DVec2], slope: f64, margin: f64) -> bool {
    let n = law.len();
    (0..n).any(|i| {
        (0..n).filter(|&j| i != j && i != (j + 1) % n).any(|j| {
            let k = (j + 1) % n;
            let (p, a, b) = (law[i], law[j], law[k]);
            let t = ((p - a).dot(b - a) / a.distance_squared(b)).clamp(0.0, 1.0);
            let moved = shift[i].length() + shift[j].length().max(shift[k].length());
            if p.distance(a.lerp(b, t)) > moved + margin {
                return false; // No point moves farther than its shift.
            }
            // Reach ρ at `p`, ρ + α at `a` and ρ + β at `b`.
            let offsets = (p.distance(a) * slope, p.distance(b) * slope);
            let at = |rho: f64, alpha: f64, beta: f64| {
                (
                    p + shift[i] * rho,
                    a + shift[j] * (rho + alpha),
                    b + shift[k] * (rho + beta),
                )
            };
            // Apart across the largest shift: a relief that moves every point along one direction,
            // as a torn one does, keeps each point where it was across it.
            let largest = [shift[i], shift[j], shift[k]]
                .into_iter()
                .max_by(|u, v| u.length_squared().total_cmp(&v.length_squared()))
                .expect("three shifts");
            let across = largest.perp().normalize_or_zero();
            let apart = |side: f64| {
                let gap = |end: usize| {
                    least(offsets, |r, x, y| {
                        let (p, a, b) = at(r, x, y);
                        side * ([a, b][end] - p).dot(across)
                    })
                };
                gap(0).min(gap(1))
            };
            if apart(1.0).max(apart(-1.0)) >= margin {
                return false;
            }
            let longest = a.distance(b)
                + shift[j].length() * (1.0 + offsets.0)
                + shift[k].length() * (1.0 + offsets.1);
            // Clear of the edge's line on its inner side, or before its start, or past its end.
            let clear = [
                least(offsets, |r, x, y| {
                    let (p, a, b) = at(r, x, y);
                    (b - a).perp_dot(p - a)
                }),
                least(offsets, |r, x, y| {
                    let (p, a, b) = at(r, x, y);
                    (a - p).dot(b - a)
                }),
                least(offsets, |r, x, y| {
                    let (p, a, b) = at(r, x, y);
                    (b - p).dot(a - b)
                }),
            ];
            clear.into_iter().fold(f64::NEG_INFINITY, f64::max) < margin * longest
        })
    })
}

/// The least of `f(ρ, α, β)` over a reach `ρ` in `[0, 1]` and offsets `|α| ≤ da`, `|β| ≤ db`, for
/// an `f` quadratic in `ρ` whose least over the offsets lies at their corners at every `ρ`: each
/// of [`folds`]' tests, bilinear in them or concave in one and linear in the other.
fn least((da, db): (f64, f64), f: impl Fn(f64, f64, f64) -> f64) -> f64 {
    let mut least = f64::INFINITY;
    for alpha in [-da, da] {
        for beta in [-db, db] {
            // f(ρ) = f0 + c1 ρ + c2 ρ², from its values at 0, ½ and 1.
            let [f0, half, f1] = [0.0, 0.5, 1.0].map(|rho| f(rho, alpha, beta));
            let c2 = 2.0 * (f0 - 2.0 * half + f1);
            let c1 = f1 - f0 - c2;
            let vertex = -c1 / (2.0 * c2);
            least = least.min(f0).min(f1);
            if c2 > 0.0 && (0.0..1.0).contains(&vertex) {
                least = least.min(f0 + (c1 + c2 * vertex) * vertex);
            }
        }
    }
    least
}

/// `points` on the clipper's grid ([`GRID_PER_M`]).
fn snapped(points: &[Vec2]) -> Vec<[i128; 2]> {
    (points.iter())
        .map(|p| {
            p.to_array()
                .map(|v| (f64::from(v) * GRID_PER_M).round() as i128)
        })
        .collect()
}

/// Twice the area of the grid triangle `a`, `b`, `c`, positive where it turns left; exact while a
/// coordinate stays under 2³⁸ m.
fn turn([ax, ay]: [i128; 2], [bx, by]: [i128; 2], [cx, cy]: [i128; 2]) -> i128 {
    (bx - ax) * (cy - ay) - (by - ay) * (cx - ax)
}

/// Triangles over the polygon `points`, counter-clockwise, read on [`GRID_PER_M`]: `None` only
/// where the polygon read there is not simple once its runs are straightened.
/// - **Runs.** A vertex is on a run where it, and each vertex already taken out beside it, lies
///   within `wander_m` of the chord joining the corners either side: a straight stretch as
///   rounding left it. The corners that remain are the polygon it clips, each run its chord.
/// - **Ears.** A simple polygon always has an ear, a corner turning left whose closed triangle
///   holds no other corner (the two-ears theorem); integer turns find it, and clipping it leaves
///   a simple polygon. It takes the fattest each time.
/// - **Fans.** A run's vertices fan from the far corner of the triangle that took their chord,
///   so no triangle has all its corners on one run, and the run's vertices follow the outline
///   where a run straight on this plane bends off it.
fn ears(points: &[Vec2], wander_m: f64) -> Option<Vec<[usize; 3]>> {
    let n = points.len();
    let grid = snapped(points);
    let turn = |a: usize, b: usize, c: usize| turn(grid[a], grid[b], grid[c]);
    let mut next: Vec<usize> = (0..n).map(|i| (i + 1) % n).collect();
    let mut prev: Vec<usize> = (0..n).map(|i| (i + n - 1) % n).collect();
    let mut alive = vec![true; n];
    let mut corners = n;
    // Integer to f64, product, root and compare: one verdict on every platform.
    let on_chord = |v: usize, a: usize, c: usize| {
        let [dx, dy] = [grid[c][0] - grid[a][0], grid[c][1] - grid[a][1]];
        turn(a, c, v).unsigned_abs() as f64
            <= wander_m * GRID_PER_M * ((dx * dx + dy * dy) as f64).sqrt()
    };
    while corners > 3
        && let Some(i) = (0..n).find(|&i| {
            let (a, c) = (prev[i], next[i]);
            alive[i]
                && (1..n)
                    .map(|k| (a + k) % n)
                    .take_while(|&v| v != c)
                    .all(|v| on_chord(v, a, c))
        })
    {
        alive[i] = false;
        next[prev[i]] = next[i];
        prev[next[i]] = prev[i];
        corners -= 1;
    }
    let (corner, chord_end) = (alive.clone(), next.clone());
    // An ear's fatness: its area over its summed squared sides, largest for an equilateral one.
    let ear = |i: usize, prev: &[usize], next: &[usize], alive: &[bool]| -> Option<f64> {
        let (a, c) = (prev[i], next[i]);
        let sides = [(a, i), (i, c), (c, a)];
        let inside = |v: usize| sides.iter().all(|&(p, q)| turn(p, q, v) >= 0);
        if turn(a, i, c) <= 0 || (0..n).any(|v| alive[v] && ![a, i, c].contains(&v) && inside(v)) {
            return None;
        }
        let spread: i128 = (sides.iter())
            .map(|&(p, q)| {
                (0..2)
                    .map(|k| (grid[q][k] - grid[p][k]).pow(2))
                    .sum::<i128>()
            })
            .sum();
        Some(turn(a, i, c) as f64 / spread as f64)
    };
    let mut score: Vec<Option<f64>> = (0..n)
        .map(|i| alive[i].then(|| ear(i, &prev, &next, &alive)).flatten())
        .collect();
    let mut triangles = Vec::with_capacity(n.saturating_sub(2));
    for _ in 3..corners {
        let (i, _) = (0..n)
            .filter(|&i| alive[i])
            .filter_map(|i| score[i].map(|s| (i, s)))
            .max_by(|(_, a), (_, b)| a.total_cmp(b))?;
        let (a, c) = (prev[i], next[i]);
        triangles.push([a, i, c]);
        alive[i] = false;
        next[a] = c;
        prev[c] = a;
        // Only the clip's neighbours change: a corner that is no ear stays none until one of its
        // own neighbours leaves, for the last corner inside its triangle is reflex, never a tip.
        score[a] = ear(a, &prev, &next, &alive);
        score[c] = ear(c, &prev, &next, &alive);
    }
    let last = (0..n).find(|&i| alive[i])?;
    let [a, i, c] = [prev[last], last, next[last]];
    if corners < 3 || turn(a, i, c) <= 0 {
        return None;
    }
    triangles.push([a, i, c]);
    for a in (0..n).filter(|&a| corner[a] && chord_end[a] != (a + 1) % n) {
        let c = chord_end[a];
        let (at, apex) = (triangles.iter().enumerate())
            .find_map(|(at, tri)| {
                (0..3)
                    .find(|&k| [tri[k], tri[(k + 1) % 3]] == [a, c])
                    .map(|k| (at, tri[(k + 2) % 3]))
            })
            .expect("each side of the clipped polygon is one triangle's");
        triangles.swap_remove(at);
        let run = (0..n)
            .map(|k| (a + k) % n)
            .take_while(|&v| v != c)
            .chain([c]);
        triangles.extend(run.clone().zip(run.skip(1)).map(|(p, q)| [p, q, apex]));
    }
    Some(triangles)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Arc;

    use super::*;
    use crate::construction::tests::{shipped_house, shipped_library};

    /// How chunk `c`'s element draws a break, if it draws one.
    fn field_of(kind: &ConstructionKind, c: usize) -> Option<Field> {
        kind.relief
            .of_element(usize::from(kind.layout.element_of[c]))
    }

    /// The rough fold tests' corpus, chosen by class: the shipped construction whose chunks drawn
    /// rough are smallest ([`rough_cell`]), so its hull planes leave a break's relief most free to
    /// fold their faces. Its premise, asserted: it is cut finer than the shipped house, whose
    /// masonry is cut at the buildings' pitch.
    fn finest() -> Arc<ConstructionKind> {
        let cell = |kind: &ConstructionKind| rough_cell(kind).1;
        let finest = (shipped_library().kinds.values())
            .filter(|kind| !rough_cell(kind).0.is_empty())
            .min_by(|a, b| cell(a).total_cmp(&cell(b)))
            .expect("a shipped construction draws rough relief");
        assert!(
            cell(finest) < cell(&shipped_house()),
            "premise: the corpus is cut finer than the buildings"
        );
        finest.clone()
    }

    /// The torn tests' corpus, chosen by class: every shipped construction with an end its relief
    /// tears at.
    fn torn() -> Vec<Arc<ConstructionKind>> {
        let tears = |kind: &ConstructionKind| {
            (0..kind.layout.element_blocks.len()).any(|e| {
                kind.relief.of_element(e).is_some_and(|field| {
                    field.form != Form::Rough && !Breaks::possible(kind, e, &field).is_empty()
                })
            })
        };
        let torn: Vec<Arc<ConstructionKind>> = (shipped_library().kinds.values())
            .filter(|kind| tears(kind))
            .cloned()
            .collect();
        assert!(!torn.is_empty(), "premise: a shipped construction tears");
        torn
    }

    /// `kind`'s chunks drawn rough and their mean cell width, m: the cube root of their mean
    /// volume.
    fn rough_cell(kind: &ConstructionKind) -> (Vec<usize>, f32) {
        let relieved: Vec<usize> = (0..kind.layout.blocks.len())
            .filter(|&c| field_of(kind, c).is_some_and(|field| field.form == Form::Rough))
            .collect();
        let volume: f32 = relieved
            .iter()
            .map(|&c| kind.structure.chunks[c].volume)
            .sum();
        let cell = (volume / relieved.len() as f32).cbrt();
        (relieved, cell)
    }

    /// The chunks across `c`'s faces.
    fn neighbours(kind: &ConstructionKind, c: usize) -> impl Iterator<Item = usize> + '_ {
        kind.relief.across[c]
            .iter()
            .flatten()
            .flat_map(|cut| &cut.across)
            .map(|&o| usize::from(o))
    }

    /// Which of chunk `c`'s faces lies toward `other`, in [`Block::faces`] order.
    fn facing(kind: &ConstructionKind, c: usize, other: usize) -> usize {
        kind.relief.across[c]
            .iter()
            .position(|cut| {
                (cut.iter()).any(|cut| cut.across.iter().any(|&o| usize::from(o) == other))
            })
            .expect("a neighbour lies across one face")
    }

    /// Chunk `c`'s face toward `other`, among its drawn `faces`.
    fn toward<'a>(
        kind: &ConstructionKind,
        faces: &'a [Outline],
        c: usize,
        other: usize,
    ) -> &'a Outline {
        &faces[facing(kind, c, other)]
    }

    /// Whether two faces draw the same points: two chunks' baked copies of one corner may differ
    /// in their last bits, so a point matches within 10 µm.
    fn alike(a: &Outline, b: &Outline) -> bool {
        a.drawn.len() == b.drawn.len()
            && a.drawn
                .iter()
                .all(|p| b.drawn.iter().any(|q| p.distance(*q) < 1e-5))
    }

    /// Whether the closed polygon `points` is drawn clear of folding: each point at least
    /// [`FOLD_MARGIN_M`] from every edge it does not end, and no two edges crossing on the
    /// clipper's grid.
    fn unfolded(points: &[Vec2]) -> bool {
        let n = points.len();
        let at = |i: usize| points[i % n].as_dvec2();
        let clear = |i: usize, j: usize| {
            let (p, a, b) = (at(i), at(j), at(j + 1));
            let t = ((p - a).dot(b - a) / a.distance_squared(b)).clamp(0.0, 1.0);
            p.distance(a.lerp(b, t)) >= FOLD_MARGIN_M
        };
        let grid = snapped(points);
        let side = |i: usize, v: usize| turn(grid[i], grid[(i + 1) % n], grid[v % n]).signum();
        let cross =
            |i: usize, j: usize| side(i, j) * side(i, j + 1) < 0 && side(j, i) * side(j, i + 1) < 0;
        (0..n).all(|i| {
            (0..n)
                .filter(|&j| i != j && i != (j + 1) % n)
                .all(|j| clear(i, j) && !cross(i, j))
        })
    }

    /// Chunk `c` drawn beside `breaks` into a mesh of its own, tagged `tag`: each face draws its
    /// outline as drawn, clear of folding ([`unfolded`]), in `n − 2` triangles for `n` points,
    /// each facing out of its face (or a sliver of a run, thinner than twice its rounding) and
    /// using each outline edge once, as the outline runs; every
    /// outline edge is drawn back by another face, so the surface closes; every vertex carries
    /// `tag` and a unit normal leaning out of its face.
    fn assert_drawn(kind: &ConstructionKind, field: &Field, c: usize, breaks: &Breaks) {
        let look = ElementLook::of(kind, usize::from(kind.layout.element_of[c]));
        let tag = (c + 1) as f32;
        let mut faces = Faces::default();
        field.chunk(&mut faces, kind, c, &look, (Vec3::ZERO, tag), breaks);
        let at = |v: u32| Vec3::from_array(faces.positions[v as usize]);
        let (mut first, mut triangles) = (0, faces.indices.chunks(3));
        let mut rims = HashSet::new();
        for face in field.outlines(kind, c, breaks) {
            let n = face.drawn.len();
            assert!(
                unfolded(&face.flat(&face.drawn)),
                "chunk {c}: an outline within the margin of folding"
            );
            // With `w` its `wander_m`: a run that turned back along its chord would bring a point
            // within `2w` of an edge it does not end, and the grid's snap moves a point under
            // `1 / GRID_PER_M`, so in an outline clear of folding every run advances.
            assert!(
                2.0 * face.wander_m + 2.0 / GRID_PER_M < FOLD_MARGIN_M,
                "chunk {c}: premise, the runs of an unfolded outline advance"
            );
            let mut used: HashMap<(u32, u32), usize> = HashMap::new();
            for triangle in triangles.by_ref().take(n - 2) {
                let grid = snapped(&face.flat(&[0, 1, 2].map(|k| at(triangle[k]))));
                let side = |i: usize, j: usize| {
                    let [dx, dy] = [0, 1].map(|k| grid[j][k] - grid[i][k]);
                    ((dx * dx + dy * dy) as f64).sqrt()
                };
                let longest = side(0, 1).max(side(1, 2)).max(side(2, 0));
                // Twice its area, on the grid `ears` reads. An ear turns left there, and a face at
                // its law corners is a convex polygon's fan. A run's fan triangle `[p, q, A]` may
                // turn away a sliver. With `s` a point's place along the run's chord, `n` its
                // offset and `h` the apex's, twice its area is
                // `(s_q − s_p) h − n_q (s_A − s_p) − n_p (s_q − s_A)`, where `s_q ≥ s_p` (the
                // premise above), `|n| ≤ w` (how `ears` reads a run) and `h ≥ −w`: the apex is a
                // corner of the clipped polygon, left of the chord, or, where a neighbouring run's
                // fan took that triangle first, that run's point beside the shared corner, where
                // the polygon turns left. So it is at least `−2w` times the span of `s_p`, `s_q`
                // and `s_A`, which is under the longest side (DERIVED).
                assert!(
                    turn(grid[0], grid[1], grid[2]) as f64
                        >= -2.0 * face.wander_m * GRID_PER_M * longest,
                    "chunk {c}: a triangle turned away"
                );
                for k in 0..3 {
                    *used
                        .entry((triangle[k], triangle[(k + 1) % 3]))
                        .or_default() += 1;
                }
            }
            for i in 0..n {
                let (p, q) = (first + i as u32, first + ((i + 1) % n) as u32);
                assert_eq!(
                    at(p),
                    face.drawn[i],
                    "chunk {c}: the mesh draws the outline"
                );
                let normal = Vec3::from_array(faces.normals[p as usize]);
                assert!(
                    normal.is_normalized() && normal.dot(face.n) > 0.0,
                    "chunk {c}: a normal that does not lean out of its face"
                );
                assert!(
                    used.get(&(p, q)) == Some(&1) && !used.contains_key(&(q, p)),
                    "chunk {c}: an outline edge not used once by its face's triangles"
                );
                rims.insert((key(at(p)), key(at(q))));
            }
            first += n as u32;
        }
        assert!(triangles.next().is_none() && first as usize == faces.positions.len());
        for &(p, q) in &rims {
            assert!(
                rims.contains(&(q, p)),
                "chunk {c}: an edge drawn one way only"
            );
        }
        assert!(faces.packs.iter().all(|pack| pack[1] == tag), "chunk {c}");
    }

    /// A BREAK DRAWS CLOSED SURFACES THAT AGREE ACROSS IT. Each relieved chunk of the shipped
    /// house, and of each shipped construction that tears ([`torn`]), in turn is gone (the rest of
    /// its element drawn without it) and alone (a piece of one): it and every chunk the break
    /// reaches draw a closed mesh of unfolded outlines and outward triangles ([`assert_drawn`]), a
    /// neighbour's face toward the gone chunk is open where its form draws it and matches the
    /// piece's face toward it, and two neighbours draw the face they share alike. The view relies
    /// on it for a rim without slits or dark facets and a piece that fits its hole. An open set
    /// per chunk, an edge sampled from its own start, or a field read in a piece's frame fails it.
    #[test]
    fn a_break_draws_closed_surfaces_that_agree_across_it() {
        let house = shipped_house();
        let others = torn()
            .into_iter()
            .filter(|kind| kind.asset.id != house.asset.id);
        for kind in [house.clone()].into_iter().chain(others) {
            let layout = &kind.layout;
            let mut breaks = 0;
            for gone in 0..layout.blocks.len() {
                let Some(field) = field_of(&kind, gone) else {
                    continue; // Drawn bare.
                };
                let e = usize::from(layout.element_of[gone]);
                let alone = Breaks::of(&kind, e, &field, &|o| o == gone);
                assert_drawn(&kind, &field, gone, &alone);
                let piece = field.outlines(&kind, gone, &alone);
                let rim = Breaks::of(&kind, e, &field, &|o| o != gone);
                let reached = layout.chunks_of(e).filter(|&c| {
                    let block = &layout.blocks[c];
                    c != gone && !rim.near((block.min, block.max), field.reach_m).is_empty()
                });
                for c in reached {
                    assert_drawn(&kind, &field, c, &rim);
                }
                let near: Vec<(usize, Vec<Outline>)> = neighbours(&kind, gone)
                    .map(|c| (c, field.outlines(&kind, c, &rim)))
                    .collect();
                for (c, faces) in &near {
                    let (face, back) = (
                        toward(&kind, faces, *c, gone),
                        toward(&kind, &piece, gone, *c),
                    );
                    let k = facing(&kind, *c, gone);
                    let cut = (kind.relief.across[*c][k].as_ref())
                        .expect("a face toward a neighbour is a cut");
                    assert!(
                        rim.open.contains(&(*c, k)) == field.draws(cut) && alike(face, back),
                        "chunk {c} and its piece {gone}"
                    );
                    for (d, other) in near
                        .iter()
                        .filter(|(d, _)| neighbours(&kind, *c).any(|o| o == *d))
                    {
                        let (shared, back) =
                            (toward(&kind, faces, *c, *d), toward(&kind, other, *d, *c));
                        assert!(alike(shared, back), "chunks {c} and {d} beside {gone}");
                    }
                }
                breaks += usize::from(!alone.is_empty());
            }
            assert!(breaks > 0, "{} draws a break", kind.asset.id);
        }
    }

    /// A FACE NO BREAK REACHES DRAWS ITS BARE FACE. The shipped house, and each shipped
    /// construction that tears ([`torn`]), with every element swapped: with nothing fallen every
    /// chunk, and with a chunk fallen that its relief (torn, where it tears) draws a break beside,
    /// every chunk farther than the field's reach from it, draws exactly the vertices and triangles
    /// its bare law faces draw ([`Faces::hull`]). The view relies on it for a wall that reads
    /// unchanged until a chunk goes. Relief drawn on every cut face, or a field reaching past its
    /// reach, fails it.
    #[test]
    fn a_face_no_break_reaches_draws_its_bare_face() {
        let corpus = [(shipped_house(), false)].into_iter();
        for (kind, tears) in corpus.chain(torn().into_iter().map(|kind| (kind, true))) {
            let layout = &kind.layout;
            let (gone, field) = (0..layout.blocks.len())
                .find_map(|c| {
                    let field = field_of(&kind, c)?;
                    let e = usize::from(layout.element_of[c]);
                    let rim = Breaks::of(&kind, e, &field, &|o| o != c);
                    let torn = field.form != Form::Rough;
                    (!rim.is_empty() && torn == tears).then_some((c, field))
                })
                .expect("the corpus draws a break");
            let apart = |c: usize| {
                let (a, b) = (&layout.blocks[c], &layout.blocks[gone]);
                (a.min - b.max).max(b.min - a.max).max(Vec3::ZERO).length()
            };
            for fallen in [None, Some(gone)] {
                let drawn = |c: usize| Some(c) != fallen;
                for e in 0..layout.element_blocks.len() {
                    let look = ElementLook::of(&kind, e);
                    let breaks = look.breaks(&kind, e, &drawn);
                    for c in layout.chunks_of(e) {
                        if fallen.is_some_and(|_| apart(c) <= field.reach_m) {
                            continue; // The break reaches it.
                        }
                        let (mut relieved, mut bare) = (Faces::default(), Faces::default());
                        relieved.chunk(&kind, c, &look, (Vec3::ZERO, 1.0), &breaks);
                        bare.hull(&kind, c, &look, (Vec3::ZERO, 1.0));
                        assert!(relieved == bare, "chunk {c} beside {fallen:?}");
                    }
                }
            }
        }
    }

    /// A BROKEN MESH REBUILDS ONLY WHAT MOVED. The shipped house with every element swapped is
    /// drawn, each kept section marked, then one chunk falls: [`broken_mesh`] rebuilds only its
    /// element's section, and it equals a fresh draw. A redraw's cost following the break, not the
    /// house, relies on it. A cache rebuilt every draw, or one never rebuilt, fails it.
    #[test]
    fn a_broken_mesh_rebuilds_only_the_element_that_changed() {
        let kind = shipped_house();
        let mut shape = Shape::intact(&kind.layout);
        shape.swapped.fill(true);
        let mut sections = Sections::default();
        broken_mesh(&kind, &shape, &mut sections);
        let mark = [f32::MAX; 3];
        for section in &mut sections.0 {
            section.as_mut().expect("every element drawn").1.positions[0] = mark;
        }
        let c = kind
            .layout
            .chunks_of(0)
            .next()
            .expect("a swapped element holds chunks");
        shape.fate[c] = Fate::Fallen;
        broken_mesh(&kind, &shape, &mut sections);
        let mut fresh = Sections::default();
        broken_mesh(&kind, &shape, &mut fresh);
        for (e, (kept, fresh)) in sections.0.iter().zip(&fresh.0).enumerate() {
            let (kept, fresh) = (kept.as_ref().unwrap(), fresh.as_ref().unwrap());
            assert_eq!(kept.1.positions[0] == mark, e != 0, "element {e}");
            assert!(
                e != 0 || kept == fresh,
                "the changed element as a fresh draw"
            );
        }
    }

    /// A SHIFT CARRIED PAST THE FAR EDGE FOLDS, ONE THAT STAYS INSIDE DOES NOT, AND A REACH FREE TO
    /// VARY FOLDS WHAT A UNIFORM ONE MOVES WHOLE (fixtures). Of a unit square, a corner whose shift
    /// carries it through the opposite side folds at some reach; no shift, and a corner shifted a
    /// third of the way in, never do. A slab 0.3 deep whose corners all shift 2 across it moves
    /// whole under one reach, and folds where the reach may differ by one per metre: its far side
    /// overtakes its near one. The bake's gate is this predicate ([`Field::face_may_fold`]): one
    /// that passes every outline, or reads the reach at an edge's ends as the reach at the point
    /// facing it, lets the draw's never-fold panic fire in play, and one that holds every outline
    /// refuses every relieved construction.
    #[test]
    fn a_shift_past_the_far_edge_folds_and_so_does_a_reach_free_to_vary() {
        let square = [DVec2::ZERO, DVec2::X, DVec2::ONE, DVec2::Y];
        let moved = |shift: DVec2| [shift, DVec2::ZERO, DVec2::ZERO, DVec2::ZERO];
        let folds = |law: &[DVec2], shift: &[DVec2], slope| folds(law, shift, slope, FOLD_MARGIN_M);
        assert!(!folds(&square, &moved(DVec2::ZERO), 1.0));
        assert!(!folds(&square, &moved(DVec2::splat(0.3)), 1.0));
        assert!(folds(&square, &moved(DVec2::new(1.5, 0.5)), 1.0));
        let slab = square.map(|p| p * DVec2::new(1.0, 0.3));
        let across = [DVec2::new(0.0, -2.0); 4];
        assert!(!folds(&slab, &across, 0.0));
        assert!(folds(&slab, &across, 1.0));
    }

    /// A RUN FANS FROM THE CORNER ACROSS IT, HOWEVER FAR OUT IT LIES: a triangle (fixture) 16 m
    /// and 40 m from the origin, one side holding a vertex two f32 steps outside it, as rounding
    /// leaves a straight run there, draws the two triangles that meet at the far corner; neither
    /// joins the run's three vertices. The view relies on it for a break face that follows its
    /// edge at any size of construction: the run is read at the wander its relief's rounding
    /// states there ([`Field::rounding`]). A run read at one tolerance whatever the coordinates'
    /// size fails it.
    #[test]
    fn a_run_fans_from_the_corner_across_it_however_far_out() {
        let relief = Field {
            visual: "fixture",
            form: Form::Rough,
            amplitude_m: 0.02,
            wavelength_m: 0.1,
            reach_m: 0.1,
            pitch_m: 0.04,
        };
        for far in [16.0_f32, 40.0] {
            let outside = far.next_down().next_down();
            let outline = [
                Vec2::new(far, far),
                Vec2::new(far + 0.25, outside),
                Vec2::new(far + 0.5, far),
                Vec2::new(far + 0.25, far + 0.4),
            ];
            let wander = relief.rounding(&outline.map(|p| p.extend(0.0)));
            let mut triangles = ears(&outline, wander).expect("a simple outline clips");
            triangles.iter_mut().for_each(|corners| corners.sort());
            triangles.sort();
            assert_eq!(triangles, [[0, 1, 3], [1, 2, 3]], "{far} m out");
        }
    }

    /// NO BREAK BRINGS A FACE THE BAKE PASSES NEAR FOLDING, in either form, under a fixture
    /// steep enough that the bake holds some faces: a rough relief stated in the bake's own mean
    /// cell width over the finest shipped construction ([`finest`]), and a torn one of 40 of each
    /// member's thicknesses, fading over 10, over each that tears ([`torn`]). Each relieved chunk is
    /// drawn beside each break its relief can draw on its own faces, alone; every face the bake
    /// passes ([`Field::face_may_fold`]), hull or cut, draws an outline clear of folding
    /// ([`unfolded`]) that clips. Some such faces draw moved points, and some face the bake holds
    /// is not drawn clear. The margin makes it one verdict on every platform: the bake's own
    /// allowance ([`ROUNDING_ULPS`]) covers how far their rounding parts two draws. The draw's
    /// never-fold panic relies on it for every face any break draws. A check over a face's law
    /// corners alone, blind to the chords the draw joins its edge points by, or one blind to a
    /// break its form draws, fails here.
    #[test]
    fn no_break_brings_a_face_the_bake_passes_near_folding() {
        let kind = finest();
        let (relieved, cell) = rough_cell(&kind);
        let steep = |field: Field| Field {
            amplitude_m: 0.26 * cell,
            wavelength_m: 0.37 * cell,
            reach_m: 0.37 * cell,
            pitch_m: 0.17 * cell,
            ..field
        };
        let (moved, near) = drawn_beside_the_gate(&kind, &relieved, steep);
        assert!(
            moved > 0 && near > 0,
            "the steep rough relief moves faces the gate passes ({moved} drawn) and brings faces \
             it holds near folding ({near} drawn)"
        );
        let (mut moved, mut near) = (0, 0);
        for kind in torn() {
            let chunks: Vec<usize> = (0..kind.layout.blocks.len())
                .filter(|&c| field_of(&kind, c).is_some_and(|field| field.form != Form::Rough))
                .collect();
            let steep = |field: Field| Field {
                amplitude_m: 40.0 * field.wavelength_m,
                reach_m: 10.0 * field.wavelength_m,
                ..field
            };
            let (kind_moved, kind_near) = drawn_beside_the_gate(&kind, &chunks, steep);
            (moved, near) = (moved + kind_moved, near + kind_near);
        }
        assert!(
            moved > 0 && near > 0,
            "the steep torn relief moves faces the gate passes ({moved} drawn) and brings faces \
             it holds near folding ({near} drawn)"
        );
    }

    /// Each of `chunks` of `kind`, under the fixture `steep` makes of its field, drawn beside each
    /// break its relief can draw on its own faces, alone: asserts every face the gate passes draws
    /// clear, and counts those that draw moved points and the faces it holds drawn near folding.
    fn drawn_beside_the_gate(
        kind: &ConstructionKind,
        chunks: &[usize],
        steep: impl Fn(Field) -> Field,
    ) -> (usize, usize) {
        let (mut moved, mut near) = (0, 0);
        for &c in chunks {
            let field = steep(field_of(kind, c).expect("a relieved chunk"));
            let e = usize::from(kind.layout.element_of[c]);
            let (hull, block) = (
                &kind.layout.element_blocks[e].planes,
                &kind.layout.blocks[c],
            );
            let reaching =
                Breaks::possible(kind, e, &field).near((block.min, block.max), field.reach_m);
            let held: Vec<bool> = (block.faces().iter())
                .map(|(n, corners)| field.face_may_fold(hull, *n, corners, &reaching))
                .collect();
            let own = Breaks::opened(kind, e, &field, &|o| o == c, &|across| !across.is_empty());
            for &broken in &own.edges {
                let breaks = Breaks {
                    open: HashSet::new(),
                    edges: vec![broken],
                };
                for (face, held) in field.outlines(kind, c, &breaks).iter().zip(&held) {
                    let flat = face.flat(&face.drawn);
                    if *held {
                        near += usize::from(!unfolded(&flat));
                        continue;
                    }
                    moved += usize::from(face.drawn != face.corners);
                    assert!(
                        unfolded(&flat) && ears(&flat, face.wander_m).is_some(),
                        "chunk {c}: a face the bake passes is drawn within the margin of folding"
                    );
                }
            }
        }
        (moved, near)
    }

    /// A RELIEF THAT COULD FOLD A FACE IS REFUSED BY THE BAKE: the finest shipped construction
    /// ([`finest`]) scaled until its mean rough cell is its relief's amplitude across (fixture), a
    /// few centimetres, is refused ([`crate::construction::admit`]) naming a chunk and the relief's
    /// amplitude. The draw's never-fold panic relies on the bake sweeping every relieved chunk
    /// ([`refuse_folds`]); a bake that skips the sweep fails here.
    #[test]
    fn a_relief_that_could_fold_a_face_is_refused() {
        let kind = finest();
        let (relieved, cell) = rough_cell(&kind);
        let field = field_of(&kind, relieved[0]).expect("a relieved chunk");
        let small =
            crate::construction::tests::scaled(kind.asset.clone(), field.amplitude_m / cell)
                .expect("only the bake asks whether a break folds a face");
        let text = ron::to_string(&small.asset).expect("the schema serializes");
        let err = crate::construction::admit(&small.asset.id, &text)
            .expect_err("the scaled construction's faces could fold under the shipped relief");
        assert!(
            err.contains("chunk")
                && err.contains("could fold")
                && err.contains(&format!("{}.amplitude_m", field.visual)),
            "{err}"
        );
    }

    /// The width (m) of `points` across unit `grain`, from above: the narrowest of their extents
    /// along a fan of directions square to it, a tenth of a degree apart, none under their least.
    fn least_width(points: &[Vec3], grain: Vec3) -> f32 {
        let (u, v) = grain.any_orthonormal_pair();
        (0..1800)
            .map(|k| {
                let angle = k as f32 * std::f32::consts::PI / 1800.0;
                let toward = u * angle.cos() + v * angle.sin();
                let along = points.iter().map(|p| p.dot(toward));
                along.clone().fold(f32::NEG_INFINITY, f32::max)
                    - along.fold(f32::INFINITY, f32::min)
            })
            .fold(f32::INFINITY, f32::min)
    }

    /// Fixture: a wooden post 6 m tall and 0.1 m square at its foot, one face leaning in 5 mm a
    /// metre, cut into three lengths.
    fn tapered() -> Arc<ConstructionKind> {
        crate::construction::tests::Column {
            base: 0.0,
            attachment: "mortared",
            substance: "Wood",
            frame: SurfaceFrame::Grain([0.0, 1.0, 0.0]),
            bond: crate::construction::schema::Bond::Section,
            width: 0.1,
            length: 2.0,
            taper: 0.005,
        }
        .kind()
    }

    /// A TORN END MOVES ALONG ITS GRAIN, BY ITS MEMBER'S SIZE. Each chunk of each shipped
    /// construction that tears ([`torn`]), and of a [`tapered`] post, in turn is gone: every point
    /// the rest of its element draws moves along the element's grain alone, no farther than its
    /// row's `tear` times its member's thickness, measured here as its hull's least width across the
    /// grain; some point moves. A point on a hull plane the grain crosses, an end or a tapered face,
    /// stays put, and one off it fades by its run along the grain to that plane: the post's far side
    /// tears past what its distance square to the tapered face would leave it. The construction at
    /// half size (fixture) draws every one of those points at half. The VFX doctrine relies on it (a
    /// tear's size follows its member, one taste scaling it), and so does the collider keeping the
    /// square end: a tear never leaves the member's section. A tear read in fixed metres, one moving
    /// matter across the grain, one sliding a point down an end oblique to the grain (a rafter's
    /// plumb cut), one drawing an intact end torn, or one fading square to a plane fails it.
    #[test]
    fn a_torn_end_moves_along_its_grain_by_its_member_s_size() {
        let mut past = 0;
        for kind in torn().into_iter().chain([tapered()]) {
            let half = crate::construction::tests::scaled(kind.asset.clone(), 0.5)
                .expect("the construction at half size is admitted");
            let mut moved = 0;
            for gone in 0..kind.layout.blocks.len() {
                let (Some(field), Some(halved)) = (field_of(&kind, gone), field_of(&half, gone))
                else {
                    continue; // Drawn bare.
                };
                let Form::Torn { grain, .. } = field.form else {
                    continue; // Drawn rough.
                };
                let Relief::Torn { tear, .. } = &RELIEFS[field.visual] else {
                    panic!("a torn field reads a torn row");
                };
                let e = usize::from(kind.layout.element_of[gone]);
                let bound = tear.0 * least_width(&kind.layout.element_blocks[e].points, grain);
                let crossed: Vec<(Vec3, f32)> = (kind.layout.element_blocks[e].planes.iter())
                    .filter(|(n, _)| n.dot(grain).abs() * bound > PLANE_TOLERANCE_M)
                    .copied()
                    .collect();
                let rim = |o: usize| o != gone;
                let breaks = Breaks::of(&kind, e, &field, &rim);
                let half_breaks = Breaks::of(&half, e, &halved, &rim);
                for c in kind.layout.chunks_of(e).filter(|&c| rim(c)) {
                    let block = &kind.layout.blocks[c];
                    let near = breaks.near((block.min, block.max), field.reach_m);
                    let faces = field.outlines(&kind, c, &breaks);
                    for (face, at_half) in faces.iter().zip(halved.outlines(&half, c, &half_breaks))
                    {
                        let law = edges(&face.corners).flat_map(|(a, b)| field.points(a, b, &near));
                        assert_eq!(face.drawn.len(), at_half.drawn.len(), "chunk {c}");
                        for ((p, at), half) in law.zip(&face.drawn).zip(&at_half.drawn) {
                            let step = *at - p;
                            assert!(
                                step.reject_from_normalized(grain).length() < 1e-6
                                    && step.length() <= bound * (1.0 + 1e-5),
                                "chunk {c} beside {gone}: {p} drawn at {at}"
                            );
                            let (depth, lean) = (crossed.iter())
                                .map(|(n, offset)| ((n.dot(p) - offset).abs(), n.dot(grain).abs()))
                                .fold((f32::INFINITY, 1.0), |a, b| if b.0 < a.0 { b } else { a });
                            // Resolution: a corner sits off its hull plane by the baked file's
                            // micrometre and f32's rounding, many times over, and off it along the
                            // grain by that over how steeply the grain crosses it.
                            assert!(
                                depth > 1e-5 || step.length() < 1e-5 / lean,
                                "chunk {c} beside {gone}: {p}, on the hull, drawn at {at}"
                            );
                            // Twice: an end near square to the grain never doubles it.
                            past += usize::from(
                                step.length() > 2.0 * bound * depth / field.reach_m + 1e-5,
                            );
                            assert!(
                                (*at * 0.5).distance(*half) <= 1e-6,
                                "chunk {c} beside {gone}: {at} at half size drawn at {half}"
                            );
                            moved += usize::from(step != Vec3::ZERO);
                        }
                    }
                }
            }
            assert!(moved > 0, "{}: a torn end moves", kind.asset.id);
        }
        assert!(past > 0, "the tapered post tears as if sawn clean");
    }

    /// A TORN RELIEF DRAWS NO CUT BUT AN END. Each chunk of every shipped construction its relief
    /// tears, alone, with no section among its cuts, draws exactly its bare faces
    /// ([`Faces::hull`]); some chunk is one. A trunk's shards rely on it to stay as they are cut,
    /// the fold gate's verdict on them resting on it. A torn relief drawn at every open face fails
    /// it.
    #[test]
    fn a_torn_relief_draws_no_cut_but_an_end() {
        let mut bare = 0;
        for kind in shipped_library().kinds.values() {
            for c in 0..kind.layout.blocks.len() {
                let Some(field) = field_of(kind, c) else {
                    continue; // Drawn bare.
                };
                let Form::Torn { .. } = field.form else {
                    continue; // Drawn rough.
                };
                if kind.relief.across[c]
                    .iter()
                    .flatten()
                    .any(|cut| cut.section)
                {
                    continue; // Torn at an end.
                }
                let e = usize::from(kind.layout.element_of[c]);
                let look = ElementLook::of(kind, e);
                let (mut drawn, mut hull) = (Faces::default(), Faces::default());
                field.chunk(
                    &mut drawn,
                    kind,
                    c,
                    &look,
                    (Vec3::ZERO, 1.0),
                    &look.breaks(kind, e, &|o| o == c),
                );
                hull.hull(kind, c, &look, (Vec3::ZERO, 1.0));
                assert!(drawn == hull, "{}: chunk {c}", kind.asset.id);
                bare += 1;
            }
        }
        assert!(bare > 0, "premise: a shipped torn chunk has no end");
    }

    /// A TORN RELIEF NEEDS ITS ELEMENT'S GRAIN, OR THE LOADER REFUSES (fixture): the shipped
    /// house, the visual its walls draw rough renamed to a torn one in a registry of its own, is
    /// refused naming both ways out: the grain its upright walls lack, or a rough relief. The torn
    /// field reads its direction from that grain alone: one read from a stand-in axis fails here.
    #[test]
    fn a_torn_relief_without_a_grain_is_refused_at_load() {
        let house = shipped_house();
        let rough = (0..house.layout.blocks.len())
            .find_map(|c| field_of(&house, c).filter(|field| field.form == Form::Rough))
            .expect("the shipped house draws a rough relief");
        let tearing = (torn().iter())
            .find_map(|kind| {
                (0..kind.layout.blocks.len())
                    .find_map(|c| field_of(kind, c).filter(|field| field.form != Form::Rough))
            })
            .expect("a shipped construction tears");
        let materials = include_str!("../../../assets/materials/materials.ron");
        let pattern = format!("visual: \"{}\"", rough.visual);
        assert!(
            materials.contains(&pattern),
            "premise: a substance draws {}",
            rough.visual
        );
        let renamed = materials.replace(&pattern, &format!("visual: \"{}\"", tearing.visual));
        let registry = crate::substances::SubstanceRegistry::from_ron(&renamed)
            .expect("the renamed registry parses");
        let err = ConstructionKind::resolve(
            &house.asset.id,
            &crate::construction::tests::shipped_house_text(),
            &registry,
            crate::construction::attachments::Attachments::shipped_static(),
        )
        .map(drop)
        .expect_err("a torn relief on an ungrained wall");
        assert!(
            err.contains("surface_frame: Grain") && err.contains("Rough relief"),
            "{err}"
        );
    }
}
