//! The openings a tick's deposits cut in one owner, about the game's environment destruction (game
//! state only): which wall a push met, how thick it stands there and what lies behind it, asked of
//! the opening law ([`opening`]), and what each chunk loses to the solid it answers
//! ([`super::super::hole`]).
//!
//! - **A round's way** ([`Way`]) bores a channel as wide as what the line crushed over the matter it
//!   crossed, and its push may throw out the back. What a round leaves at the face alone (a skid, a
//!   carrier it sheds) crushes a pit as deep as wide (ASSUMED) along its push ([`Pit`]).
//! - **A burst** ([`Burst`]) pushes each plane face it sees with the blast and the casing that stop on
//!   it, in an earlier pit as deep under it as its floor lies, about the middle of the push that reaches
//!   the back. Where the back holds, the face keeps a pit of what they crushed. One inside a wall pushes
//!   its own cavity apart, toward the nearest free face and the one behind it.
//! - **The back** ([`back`]) is the first face along the push that no touching chunk covers. Other
//!   matter there, or the ground, takes the push instead: nothing leaves into it.
//! - **The pool** of every chunk of that wall gives what the solid takes of it that no earlier hole
//!   took; what leaves takes its push off the loads in the opening.
//!
//! SIMPLIFIED: what an earlier hole took still counts to the weight a later push throws, a blast on a
//! hole's sides opens no more of it, a round whose way through a wall falls into two ticks opens it by
//! its last part alone, and the weight on the beds is the untouched building's. ASSUMED: the air takes no time from the
//! burst to the wall and nothing slows a fragment on its way; in a wall's width both are under what
//! the push needs to reach the back.

use std::collections::BTreeSet;
use std::f32::consts::{PI, SQRT_2};
use std::ops::Range;

use bevy::prelude::*;

use super::super::ConstructionKind;
use super::super::fracture::opening::{self, Arrival, Opening, Stroke, Wall};
use super::super::fracture::{self, Load, Material, RayHit, Side, State, Structure, full_pool};
use super::super::hole::{Cut, Hole, Solid};
use super::{FieldStop, HOLES_PER_CHUNK, Live, STOP_TOLERANCE_M, Taken};

/// Resolution: how far apart two faces, or the ends of two stretches of a round's way, still lie on
/// one place, m: the stop tolerance of a field's ray.
const SAME_PLACE_M: f32 = STOP_TOLERANCE_M;
/// Resolution: unit directions at a cosine past this are one: 0.8°, over what a round's way bends
/// inside one wall.
const SAME_WAY_COS: f32 = 0.9999;
/// Resolution: how far past a face the chunk behind it is looked for, m: over the gap a freed chunk's
/// joint faces stand back by.
pub(super) const BEHIND_M: f32 = 5e-3;
/// Resolution: the least depth of a pit a burst leaves, m: shallower, it stands for a wall sprayed from
/// afar, whose chunks wear by what hit them and keep no hole.
const LEAST_PIT_M: f32 = 0.01;
/// Resolution: the share of a chunk under which what its holes leave is a crumb their sampled volume
/// cannot tell from nothing.
const CRUMB_SHARE: f32 = 0.02;

/// A round's way through one volume of a wall, in the construction frame.
pub(super) struct Way {
    /// The chunk its axis meets first.
    pub(super) chunk: usize,
    pub(super) from: Vec3,
    pub(super) to: Vec3,
    /// The matter it crossed, the mean over its disc, m.
    pub(super) chord: f32,
    /// What the line spent, J, and lost along its way, N·s, over that matter.
    pub(super) energy: f32,
    pub(super) push: f32,
}

/// What a round left at the face alone: `energy` J with the push `blow`, N·s.
pub(super) struct Pit {
    pub(super) chunk: usize,
    pub(super) at: Vec3,
    pub(super) energy: f32,
    pub(super) blow: Vec3,
}

/// One burst's stops on the owner, as places in its [`Taken::field`] and [`Taken::blast`].
pub(super) struct Burst {
    pub(super) at: Vec3,
    pub(super) field: Range<usize>,
    pub(super) blast: Range<usize>,
}

/// An opening, the chunks of its wall to take it out of from, and how much of it is crushed and not
/// thrown, m³.
struct Opened {
    cut: Cut,
    seeds: Vec<usize>,
    crushed: f32,
}

/// What a tick's openings did to an owner: the holes its standing chunks keep, in the order they were
/// cut, the chunks they wore and keep none in, ascending, and the chunks they emptied, with the
/// velocity the matter left at, m/s.
#[derive(Debug, Default)]
pub(crate) struct Cuts {
    pub(crate) holes: Vec<(usize, Hole)>,
    pub(crate) worn: Vec<usize>,
    pub(crate) dusted: Vec<(usize, Vec3)>,
}

/// Cut what `taken` opens in `live`, of `kind`, whose chunks' beds the building's own weight presses
/// by `beds`, Pa (`None` for a moving group, which carries nothing), and take what left off the same
/// deposits' `loads` and `blast`.
pub(super) fn cut(
    kind: &ConstructionKind,
    live: &mut Live,
    beds: Option<&[f32]>,
    taken: &Taken,
    loads: &mut [Load],
    blast: &mut [(usize, RayHit)],
) -> Cuts {
    let owner = Owner { kind, live, beds };
    let opened: Vec<Opened> = (taken.pits.iter())
        .filter_map(|pit| owner.pit(pit))
        .chain(strokes(owner.live, &taken.ways).filter_map(|ways| owner.by_round(ways)))
        .chain(
            (taken.bursts.iter())
                .flat_map(|burst| owner.by_burst(burst, &taken.field, &taken.blast)),
        )
        // One that rounds to nothing takes nothing.
        .filter(|opened| opened.cut.hole(opened.cut.from).is_some())
        .collect();
    let mut cuts = Cuts::default();
    for opened in &opened {
        let Some(&seed) = opened.seeds.first() else {
            continue; // No chunk is pushed within it.
        };
        let material = live.structure.chunks[seed].material;
        let volume = take(kind, live, &material, opened, &mut cuts);
        let mass = (volume - opened.crushed).max(0.0) * material.density;
        let pushes = (loads.iter_mut().map(Pushed::load)).chain(blast.iter_mut().map(Pushed::ray));
        thrown(pushes, &opened.cut, mass * opened.cut.speed);
    }
    cuts.worn.sort_unstable();
    cuts.worn.dedup();
    cuts.worn.retain(|&c| live.state.standing(c));
    cuts
}

/// The chunks that touch chunk `c`.
fn touching<'a>(
    structure: &'a Structure,
    state: &'a State,
    c: usize,
) -> impl Iterator<Item = usize> + 'a {
    (state.incident(c).iter())
        .filter(move |&&j| !state.separated[j] && state.live(&structure.joints[j]))
        .filter_map(move |&j| structure.joints[j].across(c))
}

/// Those that hold `p` of chunk `c`, the chunks that touch it and those that touch these: behind a
/// corner three meet at, no joint leads from the first to the last.
fn holding<'a>(
    kind: &'a ConstructionKind,
    live: &'a Live,
    c: usize,
    p: Vec3,
) -> impl Iterator<Item = usize> + 'a {
    let (structure, state) = (&*live.structure, &live.state);
    let near = move |c| touching(structure, state, c);
    std::iter::once(c)
        .chain(near(c))
        .chain(near(c).flat_map(near))
        .filter(move |&n| structure.block(n, &kind.layout.blocks).outside(p) == 0.0)
}

/// A wall's free back along a push.
pub(super) struct Back {
    pub(super) at: Vec3,
    /// Outward.
    pub(super) normal: Vec3,
}

/// Where the matter of chunk `c` that holds the line from `at` along unit `dir` ends in the open;
/// `None` where the ground or other matter stands behind it, or the line misses the chunk.
pub(super) fn back(
    kind: &ConstructionKind,
    live: &Live,
    c: usize,
    at: Vec3,
    dir: Vec3,
) -> Option<Back> {
    let (structure, state) = (&*live.structure, &live.state);
    let material = structure.chunks[c].material;
    let mut crossed = vec![c];
    loop {
        let c = crossed[crossed.len() - 1];
        if structure.buried(c) {
            return None;
        }
        let block = structure.block(c, &kind.layout.blocks);
        let (_, far) = block.span(at, dir)?;
        let (_, normal) = block.entry_face(at + dir * (far + 1.0), -dir)?;
        let leaves = at + dir * far;
        let grounded = (state.incident(c).iter()).any(|&j| {
            let joint = &structure.joints[j];
            joint.b == Side::Ground
                && !state.separated[j]
                && joint.normal.dot(normal).abs() > SAME_WAY_COS
                && normal.dot(joint.centroid - leaves).abs() < SAME_PLACE_M
        });
        if grounded {
            return None;
        }
        let next = holding(kind, live, c, leaves + dir * BEHIND_M).find(|n| !crossed.contains(n));
        match next {
            None => return Some(Back { at: leaves, normal }),
            Some(n) if structure.chunks[n].material == material => crossed.push(n),
            Some(_) => return None,
        }
    }
}

/// `ways`, in the order a round made them, each run of them that is one way through one wall.
fn strokes<'a>(live: &'a Live, ways: &'a [Way]) -> impl Iterator<Item = &'a [Way]> {
    ways.chunk_by(move |a, b| {
        let (one, other) = (a.to - a.from, b.to - b.from);
        let way = one.normalize();
        // On from where it was, never a second round on the same line.
        way.dot(other.normalize()) > SAME_WAY_COS
            && (b.from - a.from).dot(way) > SAME_PLACE_M
            && (b.from - a.to).dot(way) < SAME_PLACE_M
            && (b.from - a.to).reject_from(one).length() < SAME_PLACE_M
            && live.structure.chunks[a.chunk].material == live.structure.chunks[b.chunk].material
    })
}

/// What the blast's `hit` brings along unit `way`, its place in the wall still to be told.
fn pulse(hit: &RayHit, way: Vec3) -> Arrival {
    Arrival {
        off: 0.0,
        under: 0.0,
        push: hit.impulse.dot(way),
        at: 0.0,
        // DERIVED: the base of a triangular pulse of this impulse and peak.
        lasts: 2.0 * hit.impulse.length() / hit.peak.length(),
    }
}

/// One plane face a burst pushes, or a plane through its own cavity.
struct Face {
    normal: Vec3,
    offset: f32,
    material: Material,
    /// The radius already crushed there, m.
    bored: f32,
    hits: Vec<Push>,
}

/// One push on a face.
#[derive(Clone, Copy)]
struct Push {
    chunk: usize,
    at: Vec3,
    /// What came, its place in the wall still to be told.
    arrival: Arrival,
    /// The matter it crushes, m³.
    crushed: f32,
}

impl Push {
    /// How far it lands from the axis through `from` along unit `into`, and how deep past `from`, m.
    fn about(&self, from: Vec3, into: Vec3) -> (f32, f32) {
        let to = self.at - from;
        let under = to.dot(into);
        ((to - into * under).length(), under.max(0.0))
    }
}

struct Owner<'a> {
    kind: &'a ConstructionKind,
    live: &'a Live,
    beds: Option<&'a [f32]>,
}

impl Owner<'_> {
    /// The pressure on the beds of chunk `c`, Pa.
    fn bedded(&self, c: usize) -> f32 {
        self.beds.map_or(0.0, |beds| beds[c])
    }

    /// The free face toward unit `out` that `at`, on chunk `c`, lies on, or under on the floor of an
    /// earlier hole that begins there: its unit normal and its offset.
    fn over(&self, c: usize, at: Vec3, out: Vec3) -> Option<(Vec3, f32)> {
        let block = self.live.structure.block(c, &self.kind.layout.blocks);
        let own = (block.planes.iter()).find(|(face, offset)| {
            face.dot(out) > SAME_WAY_COS && (face.dot(at) - offset).abs() < SAME_PLACE_M
        });
        own.copied().or_else(|| {
            let (centroid, over) = (self.kind.baked_centroid(c), at + out * BEHIND_M);
            (self.live.holes[c].iter())
                .map(|hole| hole.solid(centroid))
                .find(|solid| solid.axis.as_vec3().dot(out) < -SAME_WAY_COS && solid.holds(over))
                .map(|solid| (out, out.dot(solid.from.as_vec3())))
        })
    }

    fn pit(&self, pit: &Pit) -> Option<Opened> {
        let material = &self.live.structure.chunks[pit.chunk].material;
        let crushed = pit.energy / material.crush;
        let wide = (crushed / PI).cbrt();
        let way = pit.blow.try_normalize()?;
        Some(Opened {
            cut: Cut {
                from: pit.at,
                to: pit.at + way * wide,
                front: wide,
                back: 0.0,
                speed: 0.0,
                burst: false,
            },
            seeds: vec![pit.chunk],
            crushed,
        })
    }

    /// What one way through one wall opens, `ways` its stretches.
    fn by_round(&self, ways: &[Way]) -> Option<Opened> {
        let (first, last) = (ways.first()?, ways.last()?);
        let way = (last.to - first.from).try_normalize()?;
        let material = &self.live.structure.chunks[first.chunk].material;
        let crushed = ways.iter().map(|way| way.energy).sum::<f32>() / material.crush;
        let chord: f32 = ways.iter().map(|way| way.chord).sum();
        let channel = (crushed / (PI * chord)).sqrt();
        let back = back(self.kind, self.live, first.chunk, first.from, way);
        let opening = back.as_ref().and_then(|back| {
            let strokes: Vec<Stroke> = (ways.iter())
                .map(|way| Stroke {
                    length: way.chord,
                    energy: way.energy,
                    momentum: way.push,
                })
                .collect();
            let wall = Wall {
                material,
                thickness: (back.at - first.from).dot(back.normal),
                bedded: self.bedded(first.chunk),
            };
            opening::by_nose(&wall, &strokes, way.dot(back.normal), channel)
        });
        let seeds: Vec<usize> = ways.iter().map(|way| way.chunk).collect();
        let (to, wide, speed) = match (opening, back) {
            (Some(Opening { back, speed, .. }), Some(at)) => (at.at, back, speed),
            _ => {
                // It stopped in the wall, or came out of it, or into other matter behind.
                let beyond = last.to + way * BEHIND_M;
                let inside = holding(self.kind, self.live, last.chunk, beyond)
                    .any(|c| self.live.structure.chunks[c].material == *material);
                (last.to, if inside { 0.0 } else { channel }, 0.0)
            }
        };
        Some(Opened {
            cut: Cut {
                from: first.from,
                to,
                front: channel,
                back: wide,
                speed,
                burst: false,
            },
            seeds,
            crushed,
        })
    }

    /// What `burst` opens, a plane face of a wall at a time.
    fn by_burst(
        &self,
        burst: &Burst,
        field: &[FieldStop],
        blast: &[(usize, RayHit)],
    ) -> Vec<Opened> {
        let chunks = &self.live.structure.chunks;
        let (within, on): (Vec<&(usize, RayHit)>, Vec<_>) = (blast[burst.blast.clone()].iter())
            // A cone whose intercepted share is zero delivers nothing.
            .filter(|(_, hit)| hit.impulse != Vec3::ZERO)
            // A ray that starts in matter stops where it starts.
            .partition(|(_, hit)| hit.at == burst.at);
        let mut faces = self.cavity(burst.at, &within);
        for (c, hit) in on {
            let Some((normal, offset)) = self.over(*c, hit.at, hit.normal) else {
                continue; // On a hole's side.
            };
            let material = chunks[*c].material;
            let on = |face: &Face| {
                face.normal.dot(normal) > SAME_WAY_COS
                    && (offset - face.offset).abs() < SAME_PLACE_M
                    && face.material == material
            };
            let push = Push {
                chunk: *c,
                at: hit.at,
                arrival: pulse(hit, -normal),
                crushed: hit.crushed,
            };
            match faces.iter_mut().rev().find(|face| on(face)) {
                Some(face) => face.hits.push(push),
                None => faces.push(Face {
                    normal,
                    offset,
                    material,
                    bored: 0.0,
                    hits: vec![push],
                }),
            }
        }
        for &(c, at, energy, blow) in &field[burst.field.clone()] {
            let Some(face) = faces.iter_mut().find(|face| {
                face.normal.dot(blow) < 0.0
                    && face.material == chunks[c].material
                    && (self.over(c, at, face.normal))
                        .is_some_and(|(_, offset)| (offset - face.offset).abs() < SAME_PLACE_M)
            }) else {
                continue; // On an edge, or where no blast reaches.
            };
            // DERIVED: a fragment of energy `E` and momentum `p` flies at `2E / p`.
            let speed = 2.0 * energy / blow.length();
            let arrival = Arrival {
                off: 0.0,
                under: 0.0,
                push: -face.normal.dot(blow),
                at: at.distance(burst.at) / speed,
                lasts: 0.0,
            };
            face.hits.push(Push {
                chunk: c,
                at,
                arrival,
                crushed: energy / chunks[c].material.crush,
            });
        }
        (faces.into_iter())
            .filter_map(|face| self.by_pushes(burst.at, face))
            .collect()
    }

    /// The planes through `at`, inside the chunk `hits` name, that a burst there pushes apart: toward
    /// the nearest free face of the chunk's wall, and away from it.
    fn cavity(&self, at: Vec3, hits: &[&(usize, RayHit)]) -> Vec<Face> {
        let Some(&&(c, _)) = hits.first() else {
            return Vec::new(); // It is in the open.
        };
        let crushed: f32 = hits.iter().map(|(_, hit)| hit.crushed).sum();
        let deep = |way: Vec3| {
            let back = back(self.kind, self.live, c, at, way)?;
            Some((back.at - at).dot(way)).filter(|&deep| deep > SAME_PLACE_M)
        };
        let nearest = (self.kind.layout.blocks[c].planes.iter())
            .filter_map(|&(way, _)| Some((way, deep(way)?)))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((way, _)) = nearest else {
            return Vec::new(); // The ground or other matter closes it in every way.
        };
        [way, -way]
            .map(|way| Face {
                normal: -way,
                offset: -way.dot(at),
                material: self.live.structure.chunks[c].material,
                bored: (crushed * 3.0 / (4.0 * PI)).cbrt(),
                hits: (hits.iter())
                    .map(|(c, hit)| Push {
                        chunk: *c,
                        at,
                        arrival: pulse(hit, way),
                        crushed: hit.crushed,
                    })
                    .filter(|push| push.arrival.push > 0.0)
                    .collect(),
            })
            .into()
    }

    /// What the pushes of a burst at `origin` on one face open.
    fn by_pushes(&self, origin: Vec3, mut face: Face) -> Option<Opened> {
        let into = -face.normal;
        let foot = origin + into * (face.normal.dot(origin) - face.offset);
        let &Push { chunk: c, at, .. } = (face.hits.iter())
            .min_by(|a, b| (a.at.distance_squared(foot)).total_cmp(&b.at.distance_squared(foot)))?;
        // Inside the chunk its ray entered: a stop can lie on an edge.
        let inward = (self.live.structure.chunks[c].centroid - at).reject_from(into);
        let at = at + inward.normalize_or_zero() * SAME_PLACE_M.min(inward.length());
        let Some(back) = back(self.kind, self.live, c, at, into) else {
            return pitted(face, foot);
        };
        let deep = (back.at - foot).dot(into);
        // The middle of what reaches the back: each push by its share of the stress under the foot.
        let (mut whole, mut middle) = (0.0, Vec3::ZERO);
        for hit in &face.hits {
            let (off, under) = hit.about(foot, into);
            let through = deep - under;
            let share = hit.arrival.push * through * off.hypot(through).powi(-3);
            whole += share;
            middle += (hit.at - foot - into * under) * share;
        }
        let from = foot + middle / whole;
        for hit in &mut face.hits {
            (hit.arrival.off, hit.arrival.under) = hit.about(from, into);
        }
        let wall = Wall {
            material: &face.material,
            thickness: deep,
            bedded: self.bedded(c),
        };
        let arrivals: Vec<Arrival> = face.hits.iter().map(|hit| hit.arrival).collect();
        let Some(Opening { front, back, speed }) = opening::by_burst(&wall, &arrivals) else {
            return pitted(face, foot);
        };
        let (front, back) = (front.max(face.bored), back.max(face.bored));
        let cut = Cut {
            from,
            to: from + into * deep,
            front,
            back,
            speed,
            burst: true,
        };
        Some(Opened {
            seeds: pushed(&face, &cut, back),
            cut,
            crushed: 0.0,
        })
    }
}

/// The chunks `face` was pushed on within `wide` of the axis of `cut`.
fn pushed(face: &Face, cut: &Cut, wide: f32) -> Vec<usize> {
    let near = |hit: &&Push| hit.about(cut.from, -face.normal).0 <= wide;
    let chunks: BTreeSet<usize> = (face.hits.iter().filter(near))
        .map(|hit| hit.chunk)
        .collect();
    chunks.into_iter().collect()
}

/// What a burst crushes of a `face` whose back holds, `foot` the burst's own place on it: a pit as wide
/// as the even disc whose half falls in the same circle as half of what was crushed, and no deeper than
/// wide (ASSUMED). Its floor is level, as deep as takes what was crushed over it and no more: each push crushed
/// its share of the disc from where it landed, the face or the floor of an earlier pit. What was crushed
/// farther out, or on a floor deeper than its own, wears the wall where it lies.
fn pitted(mut face: Face, foot: Vec3) -> Option<Opened> {
    let into = -face.normal;
    let crushed: f32 = face.hits.iter().map(|hit| hit.crushed).sum();
    if crushed <= 0.0 {
        return None;
    }
    let middle: Vec3 = (face.hits.iter().map(|hit| (hit.at - foot) * hit.crushed)).sum();
    let from = foot + (middle / crushed).reject_from_normalized(into);
    let off = |hit: &Push| hit.about(from, into).0;
    face.hits.sort_by(|a, b| off(a).total_cmp(&off(b)));
    let mut landed = 0.0;
    let half = (face.hits.iter())
        .find(|hit| {
            landed += hit.crushed;
            landed >= crushed / 2.0
        })
        .expect("what was crushed holds its own half");
    let wide = (SQRT_2 * off(half)).max((crushed / PI).cbrt());
    let mut places: Vec<(f32, f32)> = (face.hits.iter().map(|hit| (hit.about(from, into), hit)))
        .filter(|((off, _), _)| *off <= wide)
        .map(|((_, under), hit)| (under, hit.crushed))
        .collect();
    let crushed: f32 = places.iter().map(|(_, crushed)| crushed).sum();
    let deep = crushed / (PI * wide * wide);
    if deep < LEAST_PIT_M {
        return None;
    }
    places.sort_by(|a, b| a.0.total_cmp(&b.0));
    // What was crushed over the floor, and that times how deep it landed.
    let (mut over, mut under, mut floor) = (0.0, 0.0, f32::INFINITY);
    for (at, of_it) in places {
        if at >= floor {
            break;
        }
        over += of_it;
        under += of_it * at;
        floor = deep + under / over;
    }
    let cut = Cut {
        from,
        to: from + into * floor,
        front: wide,
        back: 0.0,
        speed: 0.0,
        burst: true,
    };
    Some(Opened {
        seeds: pushed(&face, &cut, wide),
        cut,
        crushed: over,
    })
}

/// Take what `opened` cuts out of the chunks of its wall, of `material`, that it reaches from
/// its seeds. Returns the volume it took, m³.
fn take(
    kind: &ConstructionKind,
    live: &mut Live,
    material: &Material,
    opened: &Opened,
    cuts: &mut Cuts,
) -> f32 {
    let Live {
        structure,
        state,
        holes,
        ..
    } = live;
    let mut reached = opened.seeds.clone();
    let mut seen: BTreeSet<usize> = reached.iter().copied().collect();
    let mut taken = 0.0;
    let mut next = 0;
    while let Some(&c) = reached.get(next) {
        next += 1;
        if !state.standing(c) || structure.buried(c) {
            continue; // Gone with an earlier opening, or held whole by the soil.
        }
        let centroid = kind.baked_centroid(c);
        let hole = (opened.cut.hole(centroid)).expect("one that rounds to nothing was dropped");
        // What every peer reads back of it, so the pool and the hole say the same.
        let solid = hole.solid(centroid);
        let before: Vec<Solid> = holes[c].iter().map(|hole| hole.solid(centroid)).collect();
        let block = structure.block(c, &kind.layout.blocks);
        let Some((_, volume)) = solid.takes(block, &before) else {
            continue;
        };
        reached.extend(
            touching(structure, state, c)
                .filter(|&n| structure.chunks[n].material == *material && seen.insert(n)),
        );
        taken += volume;
        let left = state.pool[c] - volume;
        let all = left <= CRUMB_SHARE * full_pool(&structure.chunks[c]);
        if fracture::wear(
            structure,
            state,
            c,
            if all { f32::INFINITY } else { volume },
        ) {
            cuts.dusted
                .push((c, solid.axis.as_vec3() * opened.cut.speed));
            continue;
        }
        if holes[c].len() < HOLES_PER_CHUNK {
            holes[c].push(hole);
            cuts.holes.push((c, hole));
        } else {
            cuts.worn.push(c);
        }
    }
    taken
}

/// One deposit's push on the owner, and what it crushes there.
struct Pushed<'a> {
    at: Vec3,
    crushed: &'a mut f32,
    blow: &'a mut Vec3,
    peak: Option<&'a mut Vec3>,
}

impl<'a> Pushed<'a> {
    fn load(load: &'a mut Load) -> Self {
        Self {
            at: load.at,
            crushed: &mut load.crushed,
            blow: &mut load.blow,
            peak: load.peak.as_mut(),
        }
    }

    fn ray((_, hit): &'a mut (usize, RayHit)) -> Self {
        Self {
            at: hit.at,
            crushed: &mut hit.crushed,
            blow: &mut hit.impulse,
            peak: Some(&mut hit.peak),
        }
    }
}

/// Take what left through `cut` with `momentum`, N·s, off the `pushes` that gave it: those in it first,
/// whose crushing is gone with what they met, then those beside it on the wall a burst pushed, each by
/// its share.
fn thrown<'a>(pushes: impl Iterator<Item = Pushed<'a>>, cut: &Cut, mut momentum: f32) {
    let solid = cut.solid();
    let (from, axis) = (cut.from, solid.axis.as_vec3());
    let wall = -SAME_PLACE_M..(cut.to - from).dot(axis);
    let (mut inside, mut beside) = (Vec::new(), Vec::new());
    for push in pushes {
        if solid.holds(push.at) {
            *push.crushed = 0.0;
            inside.push(push);
        } else if cut.burst
            && wall.contains(&(push.at - from).dot(axis))
            && push.blow.dot(axis) > 0.0
        {
            beside.push(push);
        }
    }
    for pushes in [&mut inside, &mut beside] {
        let came: f32 = pushes.iter().map(|push| push.blow.dot(axis)).sum();
        if came <= 0.0 {
            continue;
        }
        let kept = (1.0 - momentum / came).max(0.0);
        momentum = (momentum - came).max(0.0);
        for push in pushes {
            *push.blow *= kept;
            if let Some(peak) = &mut push.peak {
                **peak *= kept;
            }
        }
    }
}

#[cfg(test)]
mod tests;
