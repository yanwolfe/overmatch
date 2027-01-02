//! What is light in the picture of a hit and no body (`assets/shaders/pen_cam_light.wesl`): the round's way, the
//! debris, the marks, the sign of a burst and the dark room behind the tank. Each is a [`Stroke`] in the record's
//! frame, hidden by what is solid before it; all of them are one mesh and one draw, over a table written once a
//! frame. The corner, the page after the battle, the kill cam's lesson and the x-ray draw them alike. The game's damage model, game state only.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology};
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, BlendComponent, BlendFactor, BlendOperation, BlendState, RenderPipelineDescriptor,
    SpecializedMeshPipelineError,
};
use bevy::render::storage::ShaderBuffer;
use bevy::shader::ShaderRef;

use super::Lit;
use super::plan::{Plan, Way};
use super::telling::{Ends, MARKS, Mark, MarkKind, Piece, Traces};
use super::timeline::{Pace, ease_enter, progress};
use crate::damage_cam::validation::MOST_POINTS;
use crate::tank_viewer::{StrokeLook, StrokeShade, hit_look};
use crate::track::belt_draw::ATTRIBUTE_RECORD;

const SHADER: &str = "shaders/pen_cam_light.wesl";

/// Resolution: at most so many pieces of debris are drawn, of more every so many: a burst alone may throw as many.
const PIECES: usize = 384;

/// Room for three strokes a piece, the round's way twice over, which its contact and the two ends of what is drawn of it
/// part once more, its marks, a burst and the ground.
pub(super) const STROKES: usize = 3 * PIECES + 2 * (MOST_POINTS + 2) + MARKS + 2;

/// The lanes before the strokes: one for the picture, and the looks the shader reads. Then those of each stroke.
const HEADER: usize = 1 + StrokeShade::LANES;
const LANES: usize = 5;

/// Resolution, metres: so far before its place the sign of a burst is drawn, in a tank and on its outside, so that
/// what it is at does not cut it through.
const BEFORE: (f32, f32) = (0.17, 0.62);

/// Resolution, metres: a scratch, and the sign of a burst on a plate, lie so far over it.
const OVER: f32 = 0.012;

#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub(super) struct LightMaterial {
    #[storage(0, read_only)]
    pub(super) table: Handle<ShaderBuffer>,
}

impl Material for LightMaterial {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.vertex.buffers = vec![layout.0.get_layout(&[
            Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
            ATTRIBUTE_RECORD.at_shader_location(1),
        ])?];
        descriptor.primitive.cull_mode = None;
        let blend = BlendState {
            color: BlendComponent {
                src_factor: BlendFactor::One,
                dst_factor: BlendFactor::OneMinusSrcAlpha,
                operation: BlendOperation::Add,
            },
            // The alpha is the glass's own (`super::material`).
            alpha: BlendComponent {
                src_factor: BlendFactor::Zero,
                dst_factor: BlendFactor::One,
                operation: BlendOperation::Add,
            },
        };
        let fragment = (descriptor.fragment.as_mut()).expect("a mesh has a fragment stage");
        for target in &mut fragment.targets {
            target.as_mut().expect("a view has its colour").blend = Some(blend);
        }
        Ok(())
    }
}

/// What one picture's strokes are drawn by: its table, the mesh and the material over it.
pub(super) fn drawing(
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<LightMaterial>,
    buffers: &mut Assets<ShaderBuffer>,
) -> (Handle<ShaderBuffer>, Handle<Mesh>, Handle<LightMaterial>) {
    let lanes = Strokes::new(0.0).lanes();
    let table = buffers.add(ShaderBuffer::new(lanes, RenderAssetUsages::default()));
    let material = LightMaterial {
        table: table.clone(),
    };
    (table, meshes.add(squares()), materials.add(material))
}

/// A square for each stroke, which names it.
fn squares() -> Mesh {
    let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| [x, y, 0.0]);
    let all = 0..STROKES as u32;
    let strokes: Vec<u32> = all.clone().flat_map(|stroke| [stroke; 4]).collect();
    let triangles = all.flat_map(|stroke| [0, 1, 2, 0, 2, 3].map(|corner| 4 * stroke + corner));
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, corners.repeat(STROKES))
    .with_inserted_attribute(ATTRIBUTE_RECORD, strokes)
    .with_inserted_indices(Indices::U32(triangles.collect()))
}

/// One of them as the shader reads it.
type Stroke = [Vec4; LANES];

#[derive(Clone, Copy)]
#[repr(u8)]
enum Kind {
    Ground = 1,
    Line,
    Glow,
    Hole,
    Crew,
    Scar,
    Burst,
}

/// An end of a line: where it is, how broad it is there, px, its light and its share.
type End = (Vec3, f32, Vec3, f32);

/// The strokes of a picture, those drawn first first.
pub(super) struct Strokes {
    /// A px of the picture as a share of its height.
    pixel: f32,
    all: Vec<Stroke>,
}

impl Strokes {
    pub(super) fn new(pixel: f32) -> Self {
        Self {
            pixel,
            all: Vec::new(),
        }
    }

    /// The whole table: room for [`STROKES`], and nothing behind the last.
    pub(super) fn lanes(&self) -> Vec<Vec4> {
        assert!(self.all.len() <= STROKES, "{} strokes", self.all.len());
        let mut lanes = vec![Vec4::X * self.pixel];
        lanes.extend(hit_look().strokes.lanes());
        lanes.extend(self.all.as_flattened());
        lanes.resize(HEADER + LANES * STROKES, Vec4::ZERO);
        lanes
    }

    /// The dark room behind the tank.
    pub(super) fn ground(&mut self) {
        let (middle, edges) = &hit_look().ground;
        let lane = |light: Vec3| light.extend(0.0);
        self.push(
            Kind::Ground,
            [Vec4::ZERO; 2],
            [middle.0.0, edges.0.0].map(lane),
        );
    }

    fn push(&mut self, kind: Kind, [start, end]: [Vec4; 2], [first, last]: [Vec4; 2]) {
        self.push_on(Vec3::ZERO, kind, [start, end], [first, last]);
    }

    fn push_on(&mut self, face: Vec3, kind: Kind, ends: [Vec4; 2], colours: [Vec4; 2]) {
        let (ends, face) = (ends, face.extend(f32::from(kind as u8)));
        self.all
            .push([ends[0], ends[1], colours[0], colours[1], face]);
    }

    fn line(&mut self, kind: Kind, a: End, b: End) {
        let place = |(at, broad, ..): End| at.extend(broad);
        let colour = |(.., light, share): End| light.extend(share);
        self.push(kind, [a, b].map(place), [a, b].map(colour));
    }
}

/// How far along the line of `plan` its round's way begins to be drawn (m).
pub(super) fn way_from(plan: &Plan) -> f32 {
    let look = &hit_look().way;
    let from = match plan.way {
        Way::Bounce { turn } | Way::Angle { turn, .. } => turn - look.before_near_m.0.0,
        Way::Cut { .. } => plan.contact_arc - look.before_near_m.0.0,
        Way::Outside { .. } | Way::Glass { .. } => plan.contact_arc - look.before_m.0.0,
    };
    from.max(0.0)
}

/// A record at a moment of its picture.
pub(super) struct Moment<'a> {
    pub(super) plan: &'a Plan,
    pub(super) traces: &'a Traces,
    pub(super) pace: &'a Pace,
    /// Seconds since the picture opened.
    pub(super) c: f32,
    /// How long a px of the picture is where the round struck (m).
    pub(super) px: f32,
    pub(super) lit: Option<Lit>,
}

impl Moment<'_> {
    /// The record's light, into `strokes`. `lift` is how far inside a part a burst lies (m).
    pub(super) fn draw(&self, strokes: &mut Strokes, lift: f32) {
        for mark in &self.traces.marks {
            self.mark(mark, strokes);
        }
        self.way(strokes);
        let pieces = &self.traces.pieces;
        let every = pieces.len().div_ceil(PIECES).max(1);
        for piece in pieces.iter().step_by(every) {
            self.piece(piece, strokes);
        }
        if let Some((age, glow, at)) = self.burst() {
            let look = &hit_look().burst;
            let before = if self.plan.is_outside() {
                BEFORE.1
            } else {
                BEFORE.0 + lift
            };
            let seed = self
                .plan
                .burst
                .as_ref()
                .map_or(0.0, |burst| burst.t.fract() * 1e3);
            let sign = [at.extend(look.size_m.0.0), vec4(before, age, glow, seed)];
            strokes.push(Kind::Burst, sign, [Vec4::ZERO; 2]);
        }
    }

    /// Stand the round's near model, its tip at its origin and its body along +Z: where the record has the nose now, its body
    /// behind it the way it flies, large enough to be seen.
    pub(super) fn stand_round(&self, mut place: Mut<Transform>, mut visibility: Mut<Visibility>) {
        visibility.set_if_neq(if self.plan.body.is_some() && !self.is_gone() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        let (line, arc) = (&self.plan.line, self.arc());
        // Beside an angle the line is that of its side.
        let off = match self.plan.way {
            Way::Angle { normal, lift, .. } => normal * lift,
            _ => Vec3::ZERO,
        };
        place.set_if_neq(
            Transform::from_translation(line.at(arc) + off)
                .looking_to(line.way((arc - 1e-3).max(0.0)), Vec3::Y)
                .with_scale(Vec3::splat(self.round().1)),
        );
    }

    /// How long the round's model is (m), none without one, and how much larger it is drawn.
    fn round(&self) -> (f32, f32) {
        let Some(model) = self.plan.body else {
            return (0.0, 1.0);
        };
        let least = hit_look().way.least_round_px.0.0 * self.px;
        (model.length_m, (least / model.length_m).max(1.0))
    }

    /// The record's time now.
    fn now(&self) -> f32 {
        self.pace.record(self.c)
    }

    /// The corner seconds since record time `t`.
    fn since(&self, t: f32) -> f32 {
        self.c - self.pace.corner(t)
    }

    /// How far along the line the round's nose is.
    pub(super) fn arc(&self) -> f32 {
        (self.pace.still).unwrap_or_else(|| self.plan.line.arc_at_time(self.now()))
    }

    /// The round is gone: off and away, which it never is in a picture that stands still, or burst.
    pub(super) fn is_gone(&self) -> bool {
        let is_away = self.pace.still.is_none()
            && self.plan.left_arc.is_some()
            && self.arc() >= self.plan.line.length() - 1e-3;
        is_away || (self.plan.burst.iter()).any(|burst| self.now() > burst.t)
    }

    /// Of a burst that is under way, its age of its flash, 1 at most, how much it glows, and where it is seen.
    pub(super) fn burst(&self) -> Option<(f32, f32, Vec3)> {
        let look = &hit_look().burst;
        let burst = self.plan.burst.as_ref()?;
        let since = self.since(burst.t);
        let (age, glow) = if self.pace.still.is_some() {
            let (age, glow) = &look.still.0;
            (age.0, glow.0)
        } else {
            let (stays, more) = &look.glows.0;
            let glow = stays.0 + more.0 * (-since * look.glow_fades_per_s.0.0).exp();
            ((since / look.lasts_s.0.0).min(1.0), glow)
        };
        let off = if self.plan.is_outside() { OVER } else { 0.0 };
        let at = burst.point + self.plan.impact_normal * off;
        (since >= 0.0).then_some((age, glow, at))
    }

    /// The way the round came: thin and dim where it began, broad and bright where the round is.
    fn way(&self, strokes: &mut Strokes) {
        let (look, plan, line) = (&hit_look().way, self.plan, &self.plan.line);
        let arc = self.arc();
        let (end, broad) = match plan.way {
            Way::Bounce { turn } | Way::Angle { turn, .. } => {
                (arc.min(turn + look.after_bounce_m.0.0), None)
            }
            Way::Cut { .. } => (arc, Some(&look.cut)),
            Way::Outside { .. } | Way::Glass { .. } => (arc, None),
        };
        let is_small = plan.calibre < look.small_below_mm.0.0 * 1e-3;
        let of_round = if is_small {
            &look.small_round
        } else {
            &look.round
        };
        let broad: &StrokeLook = broad.unwrap_or(of_round);
        let start = way_from(plan);
        let (length, grown) = self.round();
        /// Resolution: of the round's length, a little less than all, so that no gap shows before the line.
        const BEHIND: f32 = 0.98;
        let end = end
            - if self.is_gone() {
                0.0
            } else {
                BEHIND * length * grown
            };
        if end <= start {
            return;
        }
        let is_hot = matches!(plan.way, Way::Glass { .. } | Way::Outside { .. });
        let contact = is_hot.then_some(plan.contact_arc);
        let mut stops: Vec<f32> = (line.arc.iter().copied())
            .chain(contact)
            .filter(|arc| (start..end).contains(arc))
            .chain([start, end])
            .collect();
        stops.sort_by(f32::total_cmp);
        let more = if self.lit == Some(Lit::Round) {
            look.pointed_times.0.0
        } else {
            1.0
        };
        let (px, (thin, full)) = (broad.px.0.0 * more, &broad.share.0);
        let ends = |leg: &[f32]| {
            let inside = contact.is_some_and(|contact| leg[0] >= contact);
            let light = if inside {
                look.inside.0.0
            } else {
                look.colour.0.0
            };
            [leg[0], leg[1]].map(|arc| {
                let share = (arc - start) / (end - start);
                (
                    line.at(arc),
                    px.x.lerp(px.y, share),
                    light,
                    thin.0.lerp(full.0, share),
                )
            })
        };
        let legs: Vec<[End; 2]> = (stops.windows(2))
            .filter(|leg| leg[1] - leg[0] > 1e-4)
            .map(ends)
            .collect();
        for leg in &legs {
            let [a, b] = leg.map(|(at, broad, _, share)| {
                let share = share * look.under_share.0.0;
                (at, broad + look.under_px.0.0, look.under.0.0, share)
            });
            strokes.line(Kind::Line, a, b);
        }
        for [a, b] in legs {
            strokes.line(Kind::Line, a, b);
        }
    }

    /// A piece of debris: out as fast as it was, to what it met; then a trace, plain where it cost HP and faint where it
    /// did not. A cut before a round that stopped shows none: what it threw lies behind it.
    fn piece(&self, piece: &Piece, strokes: &mut Strokes) {
        let look = &hit_look().debris;
        let (flown, since) = (self.now() - piece.t, self.since(piece.t));
        if flown <= 0.0 || matches!(self.plan.way, Way::Cut { .. }) {
            return;
        }
        let (at, along) = (piece.from, piece.along);
        if let Ends::Along(along, share) = piece.ends {
            let fades = (-since * look.end_fades_per_s.0.0).exp();
            let look = &look.onto_plate;
            let drawn = ease_enter(progress(since, 0.0, look.drawn_s.0.0));
            let reach = along * share.max(look.least.0.0) * look.reach_px.0.0 * self.px * drawn;
            let (px, (first, last)) = (look.px.0.0, &look.share.0);
            let light = look.light.0.0 * (1.0 + look.flash.0.0 * fades);
            let at = piece.end() + self.plan.impact_normal * OVER;
            let near = (at + reach * look.start.0.0, px.x, light, first.0);
            strokes.line(Kind::Glow, near, (at + reach, px.y, light, last.0));
            return;
        }
        let is_spent = piece.ends == Ends::Spent;
        let length = if is_spent {
            piece.length.min(look.spent_m.0.0)
        } else {
            piece.length
        };
        let rest = match piece.ends {
            Ends::At { is_out: true } => &look.onto_out,
            Ends::At { is_out: false } => &look.onto_reduced,
            _ if piece.is_of_burst => &look.of_burst,
            _ => &look.idle,
        };
        // Of what reached a part that is pointed at the traces stand out from the others.
        let times = match (self.lit, piece.met) {
            (Some(Lit::Part(part)), Some((met, _))) if part == met => look.pointed_times.0.0.x,
            (Some(Lit::Part(_)), _) => look.pointed_times.0.0.y,
            _ => 1.0,
        };
        let (rest, Vec2 { x: thin, y: broad }) = (rest.0.0 * times, look.trace_px.0.0);
        let took = matches!(piece.ends, Ends::At { .. });
        let px = if took { broad } else { thin };
        let light = look.trace.0.0;
        let front = (flown * piece.speed).min(length);
        let head = at + along * front;
        let ends = if is_spent { 0.0 } else { rest };
        let trace = (at, px, light, rest * look.trace_from.0.0);
        strokes.line(Kind::Glow, trace, (head, px, light, ends));

        let there = self.since(piece.t + length / piece.speed);
        let left = 1.0 - progress(there, 0.0, look.head_fades_s.0.0);
        if left > 0.0 {
            let tail = (front - piece.longest * look.head_reach.0.0).max(0.0);
            let px = look.head_px.0.0;
            let px = if piece.is_of_burst { px.y } else { px.x };
            // Over the second half of its way.
            let thins = if is_spent {
                1.0 - progress(front, 0.5 * length, 0.5 * length)
            } else {
                1.0
            };
            let share = left * look.head_share.0.0 * thins;
            let light = look.head.0.0;
            let tail = (at + along * tail, thin, light, 0.0);
            strokes.line(Kind::Glow, tail, (head, px, light, share));
        }
        if took && there >= 0.0 {
            let (px, (stays, more)) = (look.end_px.0.0, &look.end_share.0);
            let share = stays.0 + more.0 * (-there * look.end_fades_per_s.0.0).exp();
            let (start, light) = (length - look.end_m.0.0.min(0.5 * length), look.end.0.0);
            let start = (at + along * start, px.x, light, 0.0);
            strokes.line(Kind::Glow, start, (at + along * length, px.y, light, share));
        }
    }

    fn mark(&self, mark: &Mark, strokes: &mut Strokes) {
        let (look, since) = (&hit_look().marks, self.since(mark.t));
        if since < 0.0 {
            return;
        }
        let keeps = look.keeps.0.0;
        let heat = keeps + (1.0 - keeps) * (-since * look.cools_per_s.0.0).exp();
        let (radius, least) = (self.plan.calibre * look.calibres.0.0, look.least_px.0.0);
        let hot = look.hot.0.0;
        let (kind, ends, cold, hot) = match mark.kind {
            MarkKind::Hole => {
                let ends = [mark.at.extend(radius), Vec4::W * least];
                (Kind::Hole, ends, look.rim.0.0, hot)
            }
            MarkKind::Light => {
                let ends = [mark.at.extend(radius), Vec4::W * least];
                (Kind::Crew, ends, Vec3::ZERO, look.crew.0.0)
            }
            MarkKind::Scar(along) => {
                let drawn = ease_enter(progress(since, 0.0, look.scar_s.0.0));
                let Vec2 { x: back, y: on } = self.plan.calibre * look.scar_calibres.0.0;
                let on = on.max(look.scar_px.0.0 * self.px);
                let radius = self.plan.calibre * look.scar_radius_calibres.0.0;
                let start = (mark.at - along * back * drawn).extend(radius);
                let end = (mark.at + along * on * drawn).extend(least);
                (Kind::Scar, [start, end], look.scar.0.0, hot)
            }
        };
        strokes.push_on(
            mark.normal,
            kind,
            ends,
            [cold.extend(heat), hot.extend(0.0)],
        );
    }
}

#[cfg(test)]
mod tests {
    use super::super::plan::tests::Record;
    use super::super::telling::tests::TOLD;
    use super::*;
    use crate::damage_cam::{PathPoint, PenetrationReport};

    /// The round's nose stands where the record has it when the record has it there, and a round that stopped stays where it
    /// stopped. The player reads from it how far it came. Mutants: a nose ahead by the round's length; a clock that
    /// does not begin at the contact; a round that goes on.
    #[test]
    fn the_rounds_nose_stands_where_the_record_has_it() {
        let mut stopped = 0;
        for (
            Record {
                stem, report, plan, ..
            },
            told,
        ) in &*TOLD
        {
            let pace = Pace::of(plan);
            let at = |c| Moment {
                plan,
                traces: &told.traces,
                pace: &pace,
                c,
                px: 0.001, // Fixture: near enough that no round is drawn larger.
                lit: None,
            };
            let nose = |moment: &Moment| plan.line.at(moment.arc());
            let mut times: Vec<f32> = report.path.iter().map(|node| node.t).collect();
            times.dedup();
            for node in &report.path {
                // Where two nodes share a moment the later is where the round is then.
                let is_last = report.path.iter().rfind(|other| other.t == node.t) == Some(node);
                if is_last {
                    let off = nose(&at(pace.corner(node.t))).distance(Vec3::from(node.point));
                    // The clock's own rounding, at a round's speed.
                    assert!(off < 5e-3, "{stem}: {off} m off at {} s", node.t);
                }
            }
            if plan.left_arc.is_none() && plan.burst.is_none() {
                let end = at(pace.long);
                let last = report.path.last().expect("a record has a path");
                assert!(nose(&end).distance(Vec3::from(last.point)) < 1e-4, "{stem}");
                assert!(
                    !end.is_gone(),
                    "{stem}: a round that stopped is there to see"
                );
                stopped += 1;
            }
        }
        assert!(stopped > 0, "a recorded round stopped");
    }

    /// `report` with more points along the legs of its path, as many as a record is admitted with.
    fn crowded(report: &PenetrationReport) -> PenetrationReport {
        let mut report = report.clone();
        let legs = report.path.len() - 1;
        let more = MOST_POINTS - report.path.len();
        let mut path = Vec::new();
        for (leg, ends) in report.path.windows(2).enumerate() {
            path.push(ends[0]);
            let on_it = more / legs + usize::from(leg < more % legs);
            path.extend((1..=on_it).map(|nth| {
                let share = nth as f32 / (on_it + 1) as f32;
                let at = Vec3::from(ends[0].point).lerp(Vec3::from(ends[1].point), share);
                PathPoint {
                    t: ends[0].t.lerp(ends[1].t, share),
                    point: at.to_array(),
                }
            }));
        }
        path.extend(report.path.last());
        report.path = path;
        report
    }

    /// Every picture has room for its strokes at any moment, one of the longest path a record is admitted with too: one
    /// past it would stop the game. Mutant: a table for fewer.
    #[test]
    fn every_picture_fits_its_table() {
        for (Record { report, .. }, told) in &*TOLD {
            let report = crowded(report);
            assert_eq!(report.path.len(), MOST_POINTS);
            let plan = &Plan::new(&report);
            let pace = Pace::of(plan);
            for tenth in 0..=(10.0 * pace.long) as u32 {
                let moment = Moment {
                    plan,
                    traces: &told.traces,
                    pace: &pace,
                    c: 0.1 * tenth as f32,
                    px: 0.001, // Fixture.
                    lit: None,
                };
                let mut strokes = Strokes::new(0.001);
                strokes.ground();
                moment.draw(&mut strokes, 0.0);
                assert_eq!(strokes.lanes().len(), HEADER + LANES * STROKES);
            }
        }
    }
}
