//! The node that makes one tank's running gear from how far its belts have run and how far it has
//! rolled. The design is `.agents/docs/design/sound.md`, "The tracks".

use std::f32::consts::{FRAC_1_SQRT_2, FRAC_PI_2, TAU};

use bevy::prelude::{Component, FloatExt};
use firewheel::collector::ArcGc;
use firewheel::diff::{Diff, Patch};
use firewheel::event::ProcEvents;
use firewheel::node::{
    AudioNode, AudioNodeInfo, AudioNodeProcessor, ConstructProcessorContext, EmptyConfig,
    NodeError, ProcBuffers, ProcExtra, ProcInfo, ProcessStatus,
};

use super::super::mix::{TracksMix, mix};
use super::super::synth::{
    Clip, FASTEST, InSteps, Loop, Note, READ, STEP, TOLD_FOLLOWS_S, gives, goes, play, rate,
};
use crate::checked::{Amount, Positive, Share};
use crate::vfx::ViewRng;

/// What the node gives, by port, each heard from a place of its own ([`super::super::hearing`]): of
/// the left track and of the right its links where the belt comes down, at the foremost road wheel
/// or in reverse at the last; its dry pins; the ground under it; and bumps, between the same two
/// wheels. Of two ends the front is the first ([`Belt::lands`]). And the hull shaking, which is
/// silent of a tank that is not the player's own.
pub(in crate::sfx) const PORTS: usize = 13;
pub(in crate::sfx) const LINKS: [[usize; 2]; 2] = [[0, 1], [2, 3]];
pub(in crate::sfx) const SQUEAKS: [usize; 2] = [4, 5];
pub(in crate::sfx) const GROUND: [usize; 2] = [6, 7];
pub(in crate::sfx) const BUMPS: [[usize; 2]; 2] = [[8, 9], [10, 11]];
pub(in crate::sfx) const SHAKE: usize = 12;

/// Resolution: pieces at once, a bound on what a step costs. Past it a piece is not begun. At 14 m/s
/// on black earth, which has the most bumps, half the steps have 50 to 80, by the tank, and the
/// fullest of two minutes 176 (MEASURED, forwards and in reverse).
const PIECES: usize = 192;
/// Resolution: bumps under the wheels at once. The next one waits to be met until one has gone.
const UNDER: usize = 8;
/// Resolution: a share of a sound this small, 40 dB under the other, costs a piece and is not heard.
const HARDLY: f32 = 0.01;
/// Resolution: m/s. Slower than this nothing is heard to move, and the node rests.
pub(in crate::sfx) const STILL: f32 = 0.01;
/// Resolution: s. What is no longer heard goes over this long, and comes back as slowly: at once, it
/// clicks.
const FADES_S: f32 = 0.3;

/// The recordings, of which the game has several takes each.
pub(in crate::sfx) struct Recorded {
    pub links: Vec<Clip>,
    pub clunks: Vec<Clip>,
    pub squeaks: Vec<Clip>,
    pub bumps: Vec<Clip>,
    pub clods: Vec<Clip>,
    /// Loops, the grounds' and the hull's.
    pub dirt: Clip,
    pub mud: Clip,
    pub rumble: Clip,
}

/// Which of the recordings.
type Of = fn(&Recorded) -> &[Clip];

/// One tank's running gear, the same for as long as the tank lives.
pub(in crate::sfx) struct Make {
    pub recorded: ArcGc<Recorded>,
    pub pitch_m: f32,
    pub links: usize,
    /// What each of the shoes that the belt repeats weighs.
    pub shoes_kg: Vec<f32>,
    /// How far behind the foremost road wheel each stands, front to rear.
    pub wheels_m: Vec<f32>,
    pub grounds: [Ground; 4],
    pub seed: u64,
}

/// What the tracks do on a ground, every number of which blends where two grounds meet.
#[derive(Clone, Copy)]
#[cfg_attr(test, derive(Debug, PartialEq))]
pub(in crate::sfx) struct Ground {
    hard: f32,
    bumps_a_metre: f32,
    bump_size: f32,
    dirt: f32,
    mud: f32,
    clods_a_metre: f32,
    shakes: f32,
    squeaks: f32,
}

impl Ground {
    /// The mix's ground of this `name`, as soft as the ground is.
    pub(in crate::sfx) fn named(name: &str, softness_mm_per_kpa: f32, law: &TracksMix) -> Self {
        // `Mix::refused` holds a ground for every one that a pack names.
        let of = &law.grounds.0[name];
        let (bumps, sounds) = (&of.bumps.0, &of.sounds.0);
        Self {
            hard: law.hard.0.of(softness_mm_per_kpa),
            bumps_a_metre: bumps.0.0,
            bump_size: bumps.1.0,
            dirt: sounds.dirt.0,
            mud: sounds.mud.0,
            clods_a_metre: sounds.clods.0,
            shakes: sounds.shakes.0,
            squeaks: sounds.squeaks.0,
        }
    }

    fn blended(grounds: &[Self; 4], weights: [f32; 4]) -> Self {
        let sum = |of: fn(&Self) -> f32| -> f32 {
            (grounds.iter().zip(weights))
                .map(|(ground, weight)| of(ground) * weight)
                .sum()
        };
        Self {
            hard: sum(|ground| ground.hard),
            bumps_a_metre: sum(|ground| ground.bumps_a_metre),
            bump_size: sum(|ground| ground.bump_size),
            dirt: sum(|ground| ground.dirt),
            mud: sum(|ground| ground.mud),
            clods_a_metre: sum(|ground| ground.clods_a_metre),
            shakes: sum(|ground| ground.shakes),
            squeaks: sum(|ground| ground.squeaks),
        }
    }
}

#[derive(Component, Diff, Patch, Clone)]
pub(in crate::sfx) struct TracksNode {
    #[diff(skip)]
    pub make: ArcGc<Make>,
    /// How fast each belt runs, left and right, m/s; below 0 backwards.
    pub belts: [f32; 2],
    /// How fast the ground passes under the tracks, m/s, whichever way.
    pub rolls: f32,
    /// The ground under the tank, as a share of each in [`Make::grounds`].
    pub weights: [f32; 4],
    /// The player sits in this tank.
    pub own: bool,
    /// It is made at all: louder tanks have not taken its place.
    pub heard: bool,
}

impl AudioNode for TracksNode {
    type Configuration = EmptyConfig;

    fn info(&self, _config: &Self::Configuration) -> Result<AudioNodeInfo, NodeError> {
        Ok(gives::<PORTS>("tracks"))
    }

    fn construct_processor(
        &self,
        _config: &Self::Configuration,
        _cx: ConstructProcessorContext,
    ) -> Result<impl AudioNodeProcessor, NodeError> {
        Ok(Tracks::new(self.clone(), &mix().tracks))
    }
}

/// A recording on its way out.
struct Piece {
    clip: Clip,
    port: usize,
    /// Samples until it begins, and then where in the recording it is.
    waits: usize,
    at: f64,
    speed: f32,
    level: f32,
}

/// Every recording that sounds, and what one step of them adds up to.
struct Pieces {
    recorded: ArcGc<Recorded>,
    rng: ViewRng,
    sounding: Vec<Piece>,
    out: [[f32; STEP]; PORTS],
    /// What strikes the hull's notes, sample by sample.
    kicks: [f32; STEP],
}

impl Pieces {
    fn chance(&mut self, of: f32) -> bool {
        self.rng.next_f32() < of
    }

    /// 1, or up to `by` over it or under.
    fn stray(&mut self, by: f32) -> f32 {
        1.0 + self.rng.range(-by, by)
    }

    fn which(&mut self, takes: usize) -> usize {
        (self.rng.next_f32() * takes as f32) as usize
    }

    fn side(&mut self) -> usize {
        self.which(2)
    }

    fn any(&mut self, of: Of) -> Clip {
        let take = self.which(of(&self.recorded).len());
        of(&self.recorded)[take].clone()
    }

    fn begin(&mut self, piece: Piece) {
        if self.sounding.len() < PIECES {
            let speed = piece.speed.min(FASTEST as f32);
            self.sounding.push(Piece { speed, ..piece });
        }
    }

    /// Adds `frames` of every piece to its port, and lets go of those that have ended.
    fn sound(&mut self, frames: usize) {
        let Self { sounding, out, .. } = self;
        sounding.retain_mut(|piece| {
            let from = piece.waits.min(frames);
            piece.waits -= from;
            if from == frames {
                return true;
            }
            let first = piece.at as usize;
            let mut around = [0.0; READ];
            (piece.clip).fill_buffers(&mut [&mut around], 0..READ, first as u64);
            let begins = (piece.at - first as f64) as f32;
            let out = &mut out[piece.port][from..frames];
            play(&around, begins, piece.speed, [piece.level; 2], out);
            piece.at += f64::from(piece.speed) * (frames - from) as f64;
            piece.at < piece.clip.len_frames() as f64
        });
    }
}

/// One of a belt's links.
struct Link {
    strength: f32,
    /// How well its pin is greased: from 0, the driest of them all, to 1.
    greased: f32,
}

/// One side's belt.
struct Belt {
    mps: f32,
    /// Where the belt stands, in links: it counts up as the tank drives on, and down as it backs.
    laid: f64,
    links: Vec<Link>,
}

impl Belt {
    /// The end of its track that comes to a place on the ground first: the front, 0, or in reverse
    /// the rear, 1.
    fn lands(&self) -> usize {
        usize::from(self.mps < 0.0)
    }
}

/// A bump that the wheels of one side run over one after another.
struct Bump {
    side: usize,
    /// The last wheel meets it first.
    backwards: bool,
    /// How far the tank had rolled when the first of its wheels met it.
    met_m: f64,
    size: f32,
    speed: f32,
    /// Which of the recordings its first wheel plays; the next plays the next.
    take: usize,
    /// How many of the wheels have met it.
    past: usize,
}

/// Whether something moves, which it does from [`super::super::mix::Stops::over`] on and until
/// [`super::super::mix::Stops::under`].
struct Moves(bool);

impl Moves {
    /// It has begun to move, or has come to rest, since it was last asked.
    fn turned(&mut self, mps: f32, law: &TracksMix) -> bool {
        let stops = &law.stops.0;
        let moves = mps > if self.0 { stops.under.0 } else { stops.over.0 };
        std::mem::replace(&mut self.0, moves) != moves
    }
}

struct Tracks {
    node: TracksNode,
    law: &'static TracksMix,
    pieces: Pieces,
    belts: [Belt; 2],
    /// How much of it is let through: all of it, 1, while it is heard.
    fade: f32,
    rolls: f32,
    rolled_m: f64,
    weights: [f32; 4],
    belts_move: Moves,
    hull_moves: Moves,
    bumps: Vec<Bump>,
    /// Under either track, dirt and mud.
    beds: [[Loop; 2]; 2],
    rumble: Loop,
    hull: [Note; 2],
}

impl Tracks {
    fn new(node: TracksNode, law: &'static TracksMix) -> Self {
        let (make, links) = (&node.make, &law.links.0);
        let mut rng = ViewRng::seeded(make.seed);
        let belts = node.belts.map(|mps| Belt {
            mps,
            laid: f64::from(rng.next_f32()) * make.links as f64,
            links: (0..make.links)
                .map(|_| {
                    let strength = links.weakest.0.lerp(1.0, rng.next_f32());
                    let loud = rng.next_f32() < links.loud.0;
                    Link {
                        strength: strength + if loud { links.louder.0 } else { 0.0 },
                        greased: rng.next_f32(),
                    }
                })
                .collect(),
        });
        let mut tracks = Self {
            law,
            belts,
            fade: if node.heard { 1.0 } else { 0.0 },
            rolls: node.rolls,
            rolled_m: 0.0,
            weights: node.weights,
            belts_move: Moves(false),
            hull_moves: Moves(false),
            bumps: Vec::with_capacity(UNDER),
            beds: Default::default(),
            rumble: Loop::default(),
            hull: [0, 1].map(|n| {
                let ((hz, rings), level) = (law.hull_notes.0[n], law.hull_note_levels.0[n]);
                Note::new(hz.0, rings.0, level.0)
            }),
            pieces: Pieces {
                recorded: make.recorded.clone(),
                rng,
                sounding: Vec::with_capacity(PIECES),
                out: [[0.0; STEP]; PORTS],
                kicks: [0.0; STEP],
            },
            node,
        };
        tracks.catch_up();
        tracks
    }

    /// What its tank did unheard is over: nothing of it sounds on, and one that comes on the move does
    /// not pull away then.
    fn catch_up(&mut self) {
        for (belt, told) in self.belts.iter_mut().zip(self.node.belts) {
            belt.mps = told;
        }
        (self.rolls, self.weights) = (self.node.rolls, self.node.weights);
        self.belts_move.turned(self.fastest_belt(), self.law);
        self.hull_moves.turned(self.rolls, self.law);
        self.pieces.sounding.clear();
        self.bumps.clear();
        self.rumble = Loop::default();
        let recorded = &self.node.make.recorded;
        // Two readings of one recording half of its length apart are two sounds to the ear.
        for (beds, apart) in self.beds.iter_mut().zip([0.0, 0.5]) {
            *beds = [&recorded.dirt, &recorded.mud].map(|clip| Loop::from(clip, apart));
        }
        // Of one that stands nothing sounds that could click: it pulls away as loud as any.
        if self.node.heard && !self.belts_move.0 && !self.hull_moves.0 {
            self.fade = 1.0;
        }
    }

    /// Lets through what is heard, and what comes or goes in part.
    fn let_through(&mut self, frames: usize) {
        let was = self.fade;
        let by = frames as f32 / rate() / FADES_S;
        self.fade = (was + if self.node.heard { by } else { -by }).clamp(0.0, 1.0);
        if was.min(self.fade) == 1.0 {
            return;
        }
        for port in &mut self.pieces.out {
            for (n, sample) in port[..frames].iter_mut().enumerate() {
                *sample *= was.lerp(self.fade, n as f32 / frames as f32);
            }
        }
    }

    fn fastest_belt(&self) -> f32 {
        let [left, right] = &self.belts;
        left.mps.abs().max(right.mps.abs())
    }

    /// Runs one belt on, and lays the link that comes down in this step. There is never a second: at
    /// a step's length one a step would be a belt at more than 70 m/s (DERIVED: a link of 0.1 m in
    /// 1.3 ms).
    fn run_belt(&mut self, side: usize, frames: usize, ground: &Ground) {
        let make = &self.node.make;
        let belt = &mut self.belts[side];
        let ran = f64::from(belt.mps * frames as f32 / rate() / make.pitch_m);
        let before = belt.laid;
        belt.laid += ran;
        let (from, to) = (before.floor(), belt.laid.floor());
        if from == to {
            return;
        }
        let edge = from.max(to);
        let link = edge.rem_euclid(make.links as f64) as usize;
        let waits = (((edge - before) / ran * frames as f64) as usize).min(frames - 1);
        self.lay(side, link, waits, ground);
    }

    fn lay(&mut self, side: usize, link: usize, waits: usize, ground: &Ground) {
        let (law, pieces, make) = (self.law, &mut self.pieces, &self.node.make);
        let belt = &self.belts[side];
        let (mps, strength) = (belt.mps.abs(), belt.links[link].strength);
        let (links, clunks, heavier) = (&law.links.0, &law.clunks.0, &law.heavier.0);
        let (pace, strays) = (law.pace.0.at(mps), law.strays.0.0);
        let port = LINKS[side][belt.lands()];
        let kg = make.shoes_kg[link % make.shoes_kg.len()];
        let voice = (heavier.as_recorded_kg.0 / kg).powf(heavier.deepens.0);

        let slap = Piece {
            clip: pieces.any(|recorded| &recorded.links),
            port,
            waits,
            at: 0.0,
            speed: voice * pieces.stray(links.wanders.0),
            level: strength
                * links.on_soft.0.lerp(1.0, ground.hard)
                * links.level.at(pace)
                * pieces.stray(strays),
        };
        pieces.begin(slap);

        let (all, none) = (clunks.heard.0.0, clunks.heard.1.0);
        if pieces.chance((none - mps) / (none - all)) {
            let heaviest = make.shoes_kg.iter().copied().fold(kg, f32::max);
            let knock = Piece {
                clip: pieces.any(|recorded| &recorded.clunks),
                port,
                waits,
                at: 0.0,
                speed: voice * pieces.stray(clunks.wanders.0),
                level: strength
                    * ground.hard
                    * clunks.level.0
                    * clunks.slow.at(mps)
                    * (kg / heaviest).powf(heavier.softens.0)
                    * pieces.stray(strays),
            };
            pieces.begin(knock);
        }

        let kick = law.kicks.0.link_on_soft.0.lerp(1.0, ground.hard);
        pieces.kicks[waits] += strength * kick * pace * pieces.stray(strays);
        self.turn_pin(side, link, waits, ground);
    }

    /// Squeaks, if the link's pin is dry: each has its own voice, and its own recording.
    fn turn_pin(&mut self, side: usize, link: usize, waits: usize, ground: &Ground) {
        let (pieces, squeaks) = (&mut self.pieces, &self.law.squeaks.0);
        let belt = &self.belts[side];
        let dry_pins = self.law.dry_pins.0.0 * ground.squeaks;
        let (mps, greased) = (belt.mps.abs(), belt.links[link].greased);
        if greased >= dry_pins {
            return;
        }
        let highest = greased / dry_pins;
        let ((deep, high), (soft, loud)) = (squeaks.speed, squeaks.level);
        let (starts, whole) = squeaks.rises;
        let rises = starts.0.lerp(whole.0, (mps / squeaks.rises_by.0).min(1.0));
        let late = pieces.rng.range(0.0, squeaks.late_s.0 * rate()) as usize;
        let takes = &pieces.recorded.squeaks;
        let squeak = Piece {
            clip: takes[link % takes.len()].clone(),
            port: SQUEAKS[side],
            waits: waits + late,
            at: 0.0,
            speed: deep.0.lerp(high.0, highest) * rises * pieces.stray(squeaks.wanders.0),
            level: soft.0.lerp(loud.0, highest) * squeaks.slow.at(mps),
        };
        pieces.begin(squeak);
    }

    /// A belt that begins to run squeaks, and one that stops; a hull that stops settles.
    fn pull_away_or_stop(&mut self) {
        let stops = &self.law.stops.0;
        if self.belts_move.turned(self.fastest_belt(), self.law) {
            let port = SQUEAKS[self.pieces.side()];
            self.once(|recorded| &recorded.squeaks, port, stops.squeak);
        }
        if self.hull_moves.turned(self.rolls, self.law) && !self.hull_moves.0 {
            let side = self.pieces.side();
            let port = BUMPS[side][self.belts[side].lands()];
            self.once(|recorded| &recorded.bumps, port, stops.settling);
            self.pieces.kicks[0] += self.law.kicks.0.settling.0;
        }
    }

    fn once(&mut self, of: Of, port: usize, (level, speed): (Amount, Positive)) {
        let clip = self.pieces.any(of);
        self.pieces.begin(Piece {
            clip,
            port,
            waits: 0,
            at: 0.0,
            speed: speed.0,
            level: level.0,
        });
    }

    /// Rolls the tank on over what lies in its way.
    fn roll(&mut self, frames: usize, ground: &Ground) {
        let (law, pieces) = (self.law, &mut self.pieces);
        let (bumps, clods, kicks) = (&law.bumps.0, &law.clods.0, &law.kicks.0);
        let rolled = self.rolls * frames as f32 / rate();
        self.rolled_m += f64::from(rolled);
        let pace = law.pace.0.at(self.rolls);
        let size = |rng: &mut ViewRng, least: Share, rarer: Positive| {
            least.0.lerp(1.0, rng.next_f32().powf(rarer.0))
        };

        if self.bumps.len() < UNDER && pieces.chance(ground.bumps_a_metre * rolled) {
            let (take, side) = (pieces.which(pieces.recorded.bumps.len()), pieces.side());
            self.bumps.push(Bump {
                side,
                backwards: self.belts[side].lands() == 1,
                met_m: self.rolled_m,
                size: ground.bump_size
                    * size(&mut pieces.rng, bumps.least, bumps.rarer)
                    * bumps.level.at(pace),
                speed: pieces.stray(bumps.wanders.0),
                take,
                past: 0,
            });
        }
        let wheels = &self.node.make.wheels_m;
        let (takes, length) = (pieces.recorded.bumps.len(), wheels[wheels.len() - 1]);
        for bump in &mut self.bumps {
            while bump.past < wheels.len() {
                // Of its next wheel: how far behind the foremost, and behind the first that met it.
                let (behind, after) = if bump.backwards {
                    let behind = wheels[wheels.len() - 1 - bump.past];
                    (behind, length - behind)
                } else {
                    (wheels[bump.past], wheels[bump.past])
                };
                if self.rolled_m - bump.met_m < f64::from(after) {
                    break;
                }
                let first = bump.past == 0;
                // A wheel between the two ends is heard from both, by how near each is.
                let back = behind / length * FRAC_PI_2;
                for (port, share) in BUMPS[bump.side].into_iter().zip([back.cos(), back.sin()]) {
                    if share > HARDLY {
                        pieces.begin(Piece {
                            clip: pieces.recorded.bumps[(bump.take + bump.past) % takes].clone(),
                            port,
                            waits: 0,
                            at: 0.0,
                            speed: bump.speed,
                            level: bump.size
                                * share
                                * if first { 1.0 } else { bumps.later_wheels.0 },
                        });
                    }
                }
                bump.past += 1;
                if first {
                    pieces.kicks[0] += bump.size * kicks.first_wheel.0;
                } else if bump.past == wheels.len() {
                    pieces.kicks[0] += bump.size * kicks.last_wheel.0;
                }
            }
        }
        self.bumps.retain(|bump| bump.past < wheels.len());

        if pieces.chance(ground.clods_a_metre * rolled) {
            let falls = Piece {
                clip: pieces.any(|recorded| &recorded.clods),
                port: GROUND[pieces.side()],
                waits: pieces.rng.range(0.0, clods.late_s.0 * rate()) as usize,
                at: 0.0,
                speed: pieces.stray(clods.wanders.0),
                level: size(&mut pieces.rng, clods.least, clods.rarer) * clods.level.at(pace),
            };
            pieces.begin(falls);
        }
    }

    /// The ground's own sound under either track, which swells with each link of its belt.
    fn lie_on(&mut self, frames: usize, ground: &Ground) {
        let beds = &self.law.beds.0;
        let level = beds.level.at(self.rolls, &self.law.pace.0);
        let speed = (beds.speed.0.0 + beds.speed.1.0 * self.rolls).min(FASTEST as f32);
        let recorded = &self.node.make.recorded;
        for ((belt, [dirt, mud]), port) in self.belts.iter().zip(&mut self.beds).zip(GROUND) {
            let turned = belt.laid.rem_euclid(1.0) as f32;
            let level = level * (1.0 - beds.swells.0 * (turned * TAU).cos());
            let out = &mut self.pieces.out[port][..frames];
            dirt.add(&recorded.dirt, speed, level * ground.dirt, out);
            mud.add(&recorded.mud, speed, level * ground.mud, out);
        }
    }

    fn shake(&mut self, frames: usize, ground: &Ground) {
        let Pieces {
            recorded,
            out,
            kicks,
            ..
        } = &mut self.pieces;
        let out = &mut out[SHAKE][..frames];
        let level = (self.law.rumble.0).at(self.rolls, &self.law.pace.0) * ground.shakes;
        self.rumble.add(&recorded.rumble, 1.0, level, out);
        for (out, kick) in out.iter_mut().zip(kicks) {
            let rings: f32 = self.hull.iter_mut().map(|note| note.struck(*kick)).sum();
            *out = (*out + rings * ground.shakes).tanh();
        }
    }
}

impl InSteps<PORTS> for Tracks {
    /// Nothing moves, and what sounded last has died away; or it is not heard, and has faded out.
    fn rests(&self) -> bool {
        if !self.node.heard {
            return self.fade == 0.0;
        }
        let told = (self.node.belts.iter().map(|mps| mps.abs())).fold(self.node.rolls, f32::max);
        told < STILL
            && self.fastest_belt() < STILL
            && self.rolls < STILL
            && self.pieces.sounding.is_empty()
            && (!self.node.own || self.hull.iter().all(Note::rests))
    }

    fn step(&mut self, frames: usize) -> [[f32; STEP]; PORTS] {
        if self.fade == 0.0 {
            self.catch_up();
        }
        self.pieces.out = [[0.0; STEP]; PORTS];
        self.pieces.kicks = [0.0; STEP];
        let follows = goes(frames, TOLD_FOLLOWS_S);
        for (belt, told) in self.belts.iter_mut().zip(self.node.belts) {
            belt.mps += (told - belt.mps) * follows;
        }
        self.rolls += (self.node.rolls - self.rolls) * follows;
        for (weight, told) in self.weights.iter_mut().zip(self.node.weights) {
            *weight += (told - *weight) * follows;
        }
        let ground = Ground::blended(&self.node.make.grounds, self.weights);

        for side in 0..2 {
            self.run_belt(side, frames, &ground);
        }
        self.pull_away_or_stop();
        self.roll(frames, &ground);
        self.lie_on(frames, &ground);
        self.pieces.sound(frames);
        // What both tracks do is as loud together as what one thing does.
        for port in (LINKS.into_iter().flatten()).chain(SQUEAKS).chain(GROUND) {
            for sample in &mut self.pieces.out[port][..frames] {
                *sample *= FRAC_1_SQRT_2;
            }
        }
        if self.node.own {
            self.shake(frames, &ground);
        }
        self.let_through(frames);
        self.pieces.out
    }
}

impl AudioNodeProcessor for Tracks {
    fn events(&mut self, _info: &ProcInfo, events: &mut ProcEvents, _extra: &mut ProcExtra) {
        for patch in events.drain_patches::<TracksNode>() {
            self.node.apply(patch);
        }
    }

    fn process(
        &mut self,
        info: &ProcInfo,
        buffers: ProcBuffers,
        _extra: &mut ProcExtra,
    ) -> ProcessStatus {
        self.block(info, buffers)
    }
}

#[cfg(test)]
pub(super) mod fixture {
    use super::*;
    use crate::sfx::synth::clip;

    /// Recordings of silence, but for what `heard` puts in their place.
    pub(in super::super) fn recorded(heard: impl FnOnce(&mut Recorded)) -> ArcGc<Recorded> {
        let silence = || clip(vec![0.0]);
        let mut recorded = Recorded {
            links: vec![silence()],
            clunks: vec![silence()],
            squeaks: vec![silence()],
            bumps: vec![silence()],
            clods: vec![silence()],
            dirt: silence(),
            mud: silence(),
            rumble: silence(),
        };
        heard(&mut recorded);
        ArcGc::new(recorded)
    }
}

#[cfg(test)]
mod tests {
    use super::fixture::recorded;
    use super::*;
    use crate::sfx::synth::clip;

    const LINKS_ROUND: usize = 50;
    const PITCH_M: f32 = 0.125;
    const WHEELS_M: [f32; 3] = [0.0, 1.0, 2.5];

    /// A ground that is only itself, one with a bump and a lump at every turn, and one of mud.
    const SMOOTH: [f32; 4] = [1.0, 0.0, 0.0, 0.0];
    const BUMPY: [f32; 4] = [0.0, 1.0, 0.0, 0.0];
    const MUDDY: [f32; 4] = [0.0, 0.0, 1.0, 0.0];

    fn tracks(belts: [f32; 2], rolls: f32, own: bool, heard: fn(&mut Recorded)) -> Tracks {
        tracks_of(vec![10.0], belts, rolls, own, heard)
    }

    fn tracks_of(
        shoes_kg: Vec<f32>,
        belts: [f32; 2],
        rolls: f32,
        own: bool,
        heard: fn(&mut Recorded),
    ) -> Tracks {
        let smooth = Ground {
            hard: 1.0,
            bumps_a_metre: 0.0,
            bump_size: 1.0,
            dirt: 1.0,
            mud: 0.0,
            clods_a_metre: 0.0,
            shakes: 1.0,
            squeaks: 1.0,
        };
        let bumpy = Ground {
            bumps_a_metre: 1e6,
            clods_a_metre: 1e6,
            ..smooth
        };
        let muddy = Ground {
            dirt: 0.0,
            mud: 1.0,
            ..smooth
        };
        let make = Make {
            recorded: recorded(heard),
            pitch_m: PITCH_M,
            links: LINKS_ROUND,
            shoes_kg,
            wheels_m: WHEELS_M.to_vec(),
            grounds: [smooth, bumpy, muddy, smooth],
            seed: 7,
        };
        let node = TracksNode {
            make: ArcGc::new(make),
            belts,
            rolls,
            weights: SMOOTH,
            own,
            heard: true,
        };
        Tracks::new(node, &mix().tracks)
    }

    /// What `port` gives over `seconds`.
    fn heard(tracks: &mut Tracks, port: usize, seconds: f32) -> Vec<f32> {
        let steps = (seconds * rate()) as usize / STEP;
        (0..steps).flat_map(|_| tracks.step(STEP)[port]).collect()
    }

    /// When a click begins, s.
    fn clicks(sound: &[f32]) -> Vec<f32> {
        (sound.windows(2).enumerate())
            .filter(|(_, two)| two[0] == 0.0 && two[1] != 0.0)
            .map(|(n, _)| n as f32 / rate())
            .collect()
    }

    fn click() -> Vec<Clip> {
        vec![clip(vec![1.0])]
    }

    /// A player hears how fast a belt runs by its links alone, on whichever side and whichever way.
    /// They come down ahead of the wheels, and in reverse behind them. Mutants: links by the ground that
    /// passes, one speed for both belts, none laid backwards, or laid ahead all the same.
    #[test]
    fn a_belt_lays_its_links_as_it_runs() {
        let belts = [4.0, -2.0];
        for (side, end) in [(0, 0), (1, 1)] {
            let laid = [end, 1 - end].map(|end| {
                let mut tracks = tracks(belts, 1.0, true, |recorded| recorded.links = click());
                clicks(&heard(&mut tracks, LINKS[side][end], 3.0)).len() as f32
            });
            let ran = 3.0 * belts[side].abs() / PITCH_M;
            assert!((laid[0] - ran).abs() <= 1.0, "{laid:?} of {ran}");
            assert_eq!(laid[1], 0.0);
        }
    }

    /// A dry pin squeaks each time it comes round: a squeak that came at random would be no pin's.
    #[test]
    fn a_dry_pin_squeaks_once_each_time_round() {
        let mps = 2.0;
        let mut tracks = tracks([mps; 2], mps, true, |recorded| recorded.squeaks = click());
        for (link, pin) in tracks.belts[0].links.iter_mut().enumerate() {
            pin.greased = if link == 3 { 0.0 } else { 1.0 };
        }
        let round_s = LINKS_ROUND as f32 * PITCH_M / mps;
        let at = clicks(&heard(&mut tracks, SQUEAKS[0], 4.5 * round_s));
        assert!((4..=5).contains(&at.len()), "{at:?}");
        let late_s = mix().tracks.squeaks.0.late_s.0;
        for two in at.windows(2) {
            assert!(
                (two[1] - two[0] - round_s).abs() <= late_s + 0.002,
                "{at:?}"
            );
        }
    }

    /// The wheels go over a bump one after another, as far apart as they stand: so a player hears how
    /// long a tank is and how fast it goes. One side meets it, and it goes by from the foremost wheel
    /// to the last, and in reverse from the last to the foremost. Mutants: all of them at once, spaced
    /// by the belts' speed, the wheel that is through last left out, a bump under both tracks, one
    /// that stays at the end that met it, one that goes by from the front in reverse too.
    #[test]
    fn a_bump_is_met_by_each_wheel_in_turn() {
        let (mps, length) = (5.0, WHEELS_M[WHEELS_M.len() - 1]);
        let in_reverse = WHEELS_M.map(|wheel| length - wheel);
        // Fixture: belts that slip, slower than the tank rolls. And how far the tank has rolled since
        // its first wheel met the bump as each meets it.
        for (belts, [meets, leaves], mut after) in [
            ([2.0; 2], [0, 1], WHEELS_M),
            ([-2.0; 2], [1, 0], in_reverse),
        ] {
            after.sort_by(f32::total_cmp);
            let mut tracks = tracks(belts, mps, true, |recorded| recorded.bumps = click());
            (tracks.weights, tracks.node.weights) = (BUMPY, BUMPY);
            // Its first wheel meets one in this step.
            let first = tracks.step(STEP);
            (tracks.weights, tracks.node.weights) = (SMOOTH, SMOOTH);
            let sounds = |port: usize| loudest(&first[port]) > 0.0;
            let side = BUMPS.iter().position(|ends| sounds(ends[meets]));
            let side = side.expect("the first wheel of one side");
            assert!(!sounds(BUMPS[side][leaves]));
            assert!(!BUMPS[1 - side].iter().any(|port| sounds(*port)));
            let mut later = [(); PORTS].map(|()| Vec::new());
            for _ in 0..rate() as usize / STEP {
                for (port, step) in later.iter_mut().zip(tracks.step(STEP)) {
                    port.extend(step);
                }
            }
            let at = |port: usize| clicks(&later[port]);
            assert!(BUMPS[1 - side].iter().all(|port| at(*port).is_empty()));
            let [meets, leaves] = [meets, leaves].map(|end| at(BUMPS[side][end]));
            // The wheel that is through last is heard from its own place alone.
            assert_eq!(
                (meets.len(), leaves.len()),
                (WHEELS_M.len() - 2, WHEELS_M.len() - 1)
            );
            let step_s = STEP as f32 / rate();
            for (at, after) in leaves.iter().zip(&after[1..]) {
                assert!((at - after / mps).abs() <= 2.0 * step_s, "{at}, {after}");
            }
        }
    }

    /// Links knock while a tank crawls, and a heavier one louder, wherever the sheet lists it. Mutants:
    /// knocks at speed, a shoe that knocks by its place in the list.
    #[test]
    fn slow_links_knock_by_their_mass() {
        let laid = |mps: f32, shoes_kg: [f32; 2]| {
            let clunks: fn(&mut Recorded) = |recorded| recorded.clunks = click();
            let mut tracks = tracks_of(shoes_kg.to_vec(), [mps; 2], mps, true, clunks);
            tracks.belts[0].laid = 0.0;
            for link in &mut tracks.belts[0].links {
                link.strength = 1.0;
            }
            let sound = heard(&mut tracks, LINKS[0][0], 8.0 * PITCH_M / mps);
            (sound.windows(2))
                .filter(|two| two[0] == 0.0 && two[1] != 0.0)
                .map(|two| two[1])
                .collect::<Vec<_>>()
        };
        let law = &mix().tracks;
        let slow = 0.5 * law.clunks.0.heard.0.0;
        for (shoes_kg, heavy) in [([10.0, 5.0], 0), ([5.0, 10.0], 1)] {
            let knocks = laid(slow, shoes_kg);
            assert!(knocks.len() >= 7, "{knocks:?}");
            // The first that comes down is link 1.
            for (n, two) in knocks.windows(2).enumerate() {
                assert_eq!(two[0] > two[1], (n + 1) % 2 == heavy, "{knocks:?}");
            }
        }
        assert!(laid(1.1 * law.clunks.0.heard.1.0, [10.0, 5.0]).is_empty());
    }

    /// Each ground has its own sound under either track, and lumps fall off while the tank rolls.
    /// Mutants: mud heard on dirt, clods from standing tracks, one track that lies on nothing.
    #[test]
    fn the_ground_sounds_by_what_it_is_made_of() {
        let level = |weights, rolls, heard_of: fn(&mut Recorded)| {
            let mut tracks = tracks([3.0; 2], rolls, true, heard_of);
            (tracks.weights, tracks.node.weights) = (weights, weights);
            let mut loud = [0.0_f32; 2];
            for _ in 0..(0.5 * rate()) as usize / STEP {
                let ports = tracks.step(STEP);
                loud = [0, 1].map(|side| loud[side].max(loudest(&ports[GROUND[side]])));
            }
            loud
        };
        let dirt: fn(&mut Recorded) = |recorded| recorded.dirt = clip(vec![1.0; 100]);
        let mud: fn(&mut Recorded) = |recorded| recorded.mud = clip(vec![1.0; 100]);
        let clods: fn(&mut Recorded) = |recorded| recorded.clods = click();
        for (weights, rolls, heard_of, sounds) in [
            (SMOOTH, 3.0, dirt, true),
            (SMOOTH, 3.0, mud, false),
            (MUDDY, 3.0, dirt, false),
            (MUDDY, 3.0, mud, true),
            (BUMPY, 3.0, clods, true),
            (BUMPY, 0.0, clods, false),
        ] {
            let level = level(weights, rolls, heard_of);
            let heard = level.map(|level| level > 0.0);
            assert_eq!(heard, [sounds; 2], "{weights:?} at {rolls} m/s: {level:?}");
        }
    }

    /// Where two grounds meet, a tank is on half of each. Mutant: a number that takes another's place.
    #[test]
    fn every_number_of_a_ground_blends() {
        let ground = |first: f32| Ground {
            hard: first,
            bumps_a_metre: first + 1.0,
            bump_size: first + 2.0,
            dirt: first + 3.0,
            mud: first + 4.0,
            clods_a_metre: first + 5.0,
            shakes: first + 6.0,
            squeaks: first + 7.0,
        };
        let grounds = [ground(0.0), ground(100.0), ground(0.0), ground(0.0)];
        let blended = Ground::blended(&grounds, [0.5, 0.5, 0.0, 0.0]);
        assert_eq!(blended, ground(50.0));
    }

    /// Tracks that louder ones drown cost nothing, and come back as they run by then. Mutants: made
    /// all the same, links from before the silence heard after it, a hull heard to settle long after
    /// it stopped, or one that stood when it was drowned heard as it drives off.
    #[test]
    fn unheard_tracks_rest_and_come_back() {
        let mut tracks = tracks([3.0; 2], 3.0, true, |recorded| {
            // Each sounds for longer than a tank takes to fade.
            let long = || vec![clip(vec![1.0; 24_000])];
            (recorded.links, recorded.bumps) = (long(), long());
        });
        let mut told = |heard_now, mps| {
            tracks.node.heard = heard_now;
            (tracks.node.belts, tracks.node.rolls) = ([mps; 2], mps);
            let [mut links, mut bumps] = [0.0_f32; 2];
            for _ in 0..(rate() as usize / STEP) {
                if tracks.rests() {
                    break;
                }
                let ports = tracks.step(STEP);
                links = links.max(loudest(&ports[LINKS[0][0]]));
                bumps = (BUMPS.iter().flatten())
                    .fold(bumps, |bumps, port| bumps.max(loudest(&ports[*port])));
            }
            let rests_at = tracks.rests().then_some(tracks.fade);
            (links > 0.0, bumps > 0.0, rests_at)
        };
        assert_eq!(told(true, 3.0), (true, false, None));
        assert_eq!(told(false, 3.0), (true, false, Some(0.0)));
        assert_eq!(told(false, 3.0), (false, false, Some(0.0)));
        assert_eq!(told(true, 3.0), (true, false, None));
        assert_eq!(told(false, 3.0), (true, false, Some(0.0)));
        // At its full level: it pulls away as loud as any.
        assert_eq!(told(true, 0.0), (false, false, Some(1.0)));
        assert_eq!(told(false, 0.0), (false, false, Some(0.0)));
    }

    /// The crew feel each link through the hull.
    #[test]
    fn a_link_shakes_the_hull() {
        let mut tracks = tracks([3.0; 2], 0.0, true, |_| {});
        assert!(loudest(&heard(&mut tracks, SHAKE, 1.0)) > 0.01);
    }

    fn loudest(sound: &[f32]) -> f32 {
        (sound.iter()).fold(0.0, |peak, sample| peak.max(sample.abs()))
    }

    /// Tracks that spin on the spot slap and roll over nothing: no ground, no bumps.
    #[test]
    fn spinning_tracks_leave_the_ground_silent() {
        let sounds = |recorded: &mut Recorded| {
            (recorded.links, recorded.bumps) = (click(), click());
            recorded.dirt = clip(vec![1.0; 100]);
        };
        let mut tracks = tracks([3.0; 2], 0.0, true, sounds);
        (tracks.weights, tracks.node.weights) = (BUMPY, BUMPY);
        let mut sounds = [false; PORTS];
        for _ in 0..(0.5 * rate()) as usize / STEP {
            for (sounds, port) in sounds.iter_mut().zip(tracks.step(STEP)) {
                *sounds |= loudest(&port) > 0.0;
            }
        }
        let ground = (GROUND.iter()).chain(BUMPS.iter().flatten());
        assert!(sounds[LINKS[0][0]] && !ground.into_iter().any(|port| sounds[*port]));
    }

    /// A tank that has stopped gives nothing and costs nothing, once it has settled; one that pulls
    /// away is heard again. Mutants: a piece or a note that never ends, a node that never wakes.
    #[test]
    fn a_tank_that_has_stopped_comes_to_rest() {
        let all = |recorded: &mut Recorded| {
            (recorded.links, recorded.bumps) = (click(), click());
            recorded.dirt = clip(vec![1.0; 100]);
            recorded.rumble = clip(vec![1.0; 100]);
        };
        let mut tracks = tracks([3.0; 2], 3.0, true, all);
        let goes = |tracks: &mut Tracks, mps| {
            (tracks.node.belts, tracks.node.rolls) = ([mps; 2], mps);
            // Asked first, as its block asks: told of nothing, it is never stepped again.
            let wakes = !tracks.rests();
            heard(tracks, GROUND[0], 3.0);
            [wakes, tracks.rests()]
        };
        assert_eq!(goes(&mut tracks, 3.0), [true, false]);
        assert_eq!(goes(&mut tracks, 0.0), [true, true]);
        assert_eq!(goes(&mut tracks, 3.0), [true, false]);
    }

    /// Each track is heard by itself, as loud as the other, and what only the crew feel is not made of
    /// another's tank. Mutants: the belts swapped, one heard from both sides, another's tank that shakes.
    #[test]
    fn each_track_is_heard_by_itself() {
        let links: fn(&mut Recorded) = |recorded| recorded.links = click();
        for (own, side) in [(true, 0), (true, 1), (false, 0), (false, 1)] {
            let mut belts = [0.0; 2];
            belts[side] = 3.0;
            let mut tracks = tracks(belts, 0.0, own, links);
            let mut sounds = [false; PORTS];
            for _ in 0..500 {
                for (sounds, port) in sounds.iter_mut().zip(tracks.step(STEP)) {
                    *sounds |= loudest(&port) > 0.0;
                }
            }
            let mut ought = [false; PORTS];
            (ought[LINKS[side][0]], ought[SHAKE]) = (true, own);
            assert_eq!(sounds, ought, "{own}, {side}");
        }
    }
}
