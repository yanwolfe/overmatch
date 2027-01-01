//! The crushed rubble a machine that draws the match shows (game state only): KEEP ([`super`]) over
//! the crushes its view has presented, so the drawn ground, the drawn belts, the loose bricks and
//! the free camera meet one surface. VIEW ONLY: nothing here reaches the simulation, offline neither.
//!
//! A crush's rubble RUNS OUT ([`Runs`]). Under the crushed chunk it stands as the authority has it once
//! the chunk has fallen what it hung over what lay there: at once where a track presses it on that.
//! Beyond, a node starts to rise when the first brick that comes to lie there has fallen and run that
//! far, and has risen when the farthest has: nothing here has a duration of its own. From then on the
//! surface is the one the authority's belts met at the crush.
//!
//! The aim ray does not read it: it finds what a round would meet, and rounds pass through rubble
//! still ([`super`]).

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::{Crush, Level, NODE, Stand, Surface};
use crate::debris::PresentationClock;
use crate::sim_tick::SIM_STEP;
use crate::terrain_grid::HeightGrid;
use crate::track::derive::G;
use crate::track::terrain::TrackField;

/// The rubble shown now. Changed only where a crush's rubble runs out, or a new record clears it.
#[derive(Resource, Default)]
pub(crate) struct ShownFill(pub(crate) Surface);

/// A node a surface rose at, and by how much, m.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Rise {
    pub(crate) node: IVec2,
    pub(crate) by: f32,
}

/// What one crush adds to the shown surface.
#[derive(Clone, Debug)]
pub(crate) struct Heaped {
    /// By the end: the same on every machine, whenever it is shown.
    pub(crate) rises: Vec<Rise>,
    /// For each rise, where on the chunk's outline its brick comes from, world plan.
    pub(crate) from: Vec<Vec2>,
    /// The tick of the crush, and how long after it the last of its rubble lies still, s.
    pub(crate) tick: u32,
    pub(crate) ends_s: f32,
}

/// How long matter takes to fall `drop` m, s.
pub(crate) fn falls_s(drop: f32) -> f32 {
    (2.0 * drop.max(0.0) / G).sqrt()
}

/// How long it takes to run out `way` m over loose matter that stands at `slope`, s: DERIVED, that is as
/// much as its own friction holds, and so takes of its speed.
pub(crate) fn runs_s(way: f32, slope: f32) -> f32 {
    (2.0 * way / (slope * G)).sqrt()
}

/// The crushes whose rubble still runs out on this view.
#[derive(Resource, Default)]
pub(crate) struct Runs {
    /// KEEP over every crush presented: what the shown surface comes to.
    told: Surface,
    out: Vec<Run>,
    /// The nodes the shown surface rose at this frame.
    rose: Vec<IVec2>,
}

/// One crush's rubble running out.
struct Run {
    tick: u32,
    nodes: Vec<Comes>,
    ends_s: f32,
}

/// What comes to one node.
struct Comes {
    node: IVec2,
    stands: Stand,
    /// What the surface stood at there before it came.
    from: f32,
    /// How long after the crush it starts to come, and has come, s.
    after_s: f32,
    whole_s: f32,
}

impl Run {
    /// What stands at its nodes `age` s after the crush.
    fn at(&self, age: f32) -> Vec<(IVec2, Stand)> {
        let stands = |comes: &Comes| {
            let share = if age >= comes.whole_s {
                1.0
            } else {
                ((age - comes.after_s) / (comes.whole_s - comes.after_s)).clamp(0.0, 1.0)
            };
            let rubble = if share < 1.0 {
                comes.from.lerp(comes.stands.rubble, share)
            } else {
                comes.stands.rubble
            };
            (
                comes.node,
                Stand {
                    rubble,
                    ..comes.stands
                },
            )
        };
        self.nodes.iter().map(stands).collect()
    }
}

impl Runs {
    /// The nodes the shown surface rose at this frame.
    pub(crate) fn rose(&self) -> &[IVec2] {
        &self.rose
    }

    /// What the shown surface comes to once all has run out.
    pub(crate) fn told(&self) -> &Surface {
        &self.told
    }

    /// Lets the rubble of `crush`, which comes to `poured`, run out over `shown` from `tick` on.
    pub(super) fn start(
        &mut self,
        shown: &Surface,
        crush: &Crush,
        poured: Vec<(IVec2, Stand)>,
        tick: u32,
    ) -> Heaped {
        let rises = self.told.lift(&poured);
        let stood = |(node, stands): &(IVec2, Stand)| shown.top(*node).unwrap_or(stands.ground);
        let away = |node: IVec2| crush.away(node.as_vec2() * NODE);
        let under = poured.iter().filter(|(node, _)| away(*node) <= 0.0);
        let lay = under.map(stood).fold(f32::NEG_INFINITY, f32::max);
        let mut nodes: Vec<Comes> = (poured.iter())
            .map(|at| {
                let (stood, away, (node, stands)) = (stood(at), away(at.0), *at);
                let (after_s, whole_s) = if away > 0.0 {
                    let runs_s = runs_s(away, crush.rubble.slope);
                    (falls_s(crush.top - stood) + runs_s, f32::INFINITY)
                } else {
                    let falls_s = falls_s(crush.foot - lay);
                    (falls_s, falls_s)
                };
                Comes {
                    node,
                    stands,
                    from: stood.min(stands.rubble),
                    after_s,
                    whole_s,
                }
            })
            .collect();
        let ends_s = (nodes.iter())
            .filter(|comes| comes.stands.rubble > comes.from)
            .fold(0.0, |ends: f32, comes| ends.max(comes.after_s));
        for comes in &mut nodes {
            comes.whole_s = comes.whole_s.min(ends_s);
        }
        self.out.push(Run {
            tick,
            nodes,
            ends_s,
        });
        let from = |rise: &Rise| crush.nearest(rise.node.as_vec2() * NODE);
        Heaped {
            from: rises.iter().map(from).collect(),
            rises,
            tick,
            ends_s,
        }
    }

    /// Brings `shown` to what has come by now, `since` a tick, s; `None` while the clock waits.
    pub(super) fn advance(&mut self, shown: &mut Surface, since: impl Fn(u32) -> Option<f32>) {
        let Self { out, rose, .. } = self;
        rose.clear();
        out.retain(|run| {
            let Some(age) = since(run.tick) else {
                return true;
            };
            rose.extend(shown.lift(&run.at(age)).iter().map(|rise| rise.node));
            age < run.ends_s
        });
    }
}

/// What raises the shown surface.
#[derive(SystemParam)]
pub(crate) struct Raising<'w> {
    shown: ResMut<'w, ShownFill>,
    runs: ResMut<'w, Runs>,
    field: Res<'w, TrackField>,
}

impl Raising<'_> {
    /// Lets the rubble of `crush`, which the authority poured to `level` at `tick`, run out.
    pub(crate) fn raise(&mut self, crush: &Crush, level: Level, tick: u32) -> Heaped {
        let field = (self.field.field.as_ref())
            .expect("a world whose record is presented has published its ground");
        let poured = crush.poured(level, |at| field.height_at(at));
        self.runs.start(&self.shown.0, crush, poured, tick)
    }

    /// For a new record.
    pub(crate) fn clear(&mut self) {
        self.shown.0 = Surface::default();
        *self.runs = Runs::default();
    }
}

/// Brings what runs out to where it is at the presentation clock. After the crushes of the frame are
/// presented, and before anything that reads the shown surface's rise.
pub(crate) fn run_out(
    clock: Res<PresentationClock>,
    mut runs: ResMut<Runs>,
    mut shown: ResMut<ShownFill>,
) {
    if runs.out.is_empty() && runs.rose.is_empty() {
        return;
    }
    runs.advance(&mut shown.0, |tick| seconds_since(*clock, tick));
}

/// How long ago `tick` was at the presentation clock, s; `None` while that waits.
pub(crate) fn seconds_since(clock: PresentationClock, tick: u32) -> Option<f32> {
    Some((clock.since(tick)? * SIM_STEP.dt_f64()) as f32)
}

/// The ground as drawn things lie on it: the terrain, and the shown rubble where it stands higher.
#[derive(Clone, Copy)]
pub(crate) struct ShownGround<'a> {
    pub(crate) terrain: &'a HeightGrid,
    pub(crate) rubble: &'a Surface,
}

impl ShownGround<'_> {
    pub(crate) fn height_at(&self, at: Vec2) -> f32 {
        let rubble = (self.rubble.facet(at)).map_or(f32::NEG_INFINITY, |(height, _)| height);
        self.terrain.height_at(at.x, at.y).max(rubble)
    }

    pub(crate) fn contains(&self, at: Vec2) -> bool {
        self.terrain.contains_xz(at.x, at.y)
    }
}
