//! ask <house> <scenes> <out> <name> scene <variant>: can the joints of a video game's building hold its blocks and the
//! loose pieces at rest on it, tick by tick of a recorded drive? `show` prints one asking of the first probe. Game state
//! only: blocks, joints, tons. The solver is the timing crate's, unchanged.
#![allow(dead_code)]

mod block;

use block::{Frame, B6};
use std::fmt::Write as _;
use std::io::Write as _;
use std::time::Instant;

const G: f64 = 9.81; // m/s²
const RAYS: usize = 8; // Resolution: a friction cone as a pyramid of this many edges
const SIGMA: f64 = 3e7; // kg: the multiplier method's step; the answer does not depend on it
const MOVES: f64 = 1e-4; // of g, Resolution: a block accelerating less is held
const DONE: f64 = 1e-9; // of g: a solve ends when no face parts or closes faster against its bounds
const FORCE: f64 = 1e4; // N: the unit the interior point counts forces in; scaling only
const SURELY: f64 = 0.05; // of g: an acceleration the interior point's own error cannot make
const NEWTON: usize = 60; // Newton steps from the last forces before the interior point is asked
const FINISH: usize = 300; // Newton steps to finish the interior point's answer
const MOST: usize = 2500; // Newton steps from nothing after which a solve is given up
const NONE: u32 = u32::MAX;
const DRY: u8 = 0;
const PUSH: u8 = 1;
const SLIDE: u8 = 2;
const TWIST: u8 = 3;

struct Numbers {
    v: Vec<f64>,
    at: usize,
}

impl Numbers {
    fn read(path: &str) -> Numbers {
        let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
        let v = text.split_ascii_whitespace().map(|t| t.parse::<f64>().unwrap_or_else(|_| panic!("{path}: `{t}` is no number"))).collect();
        Numbers { v, at: 0 }
    }
    fn f(&mut self) -> f64 {
        let x = self.v[self.at];
        self.at += 1;
        x
    }
    fn i(&mut self) -> i64 {
        let x = self.f();
        assert!(x.fract() == 0.0, "a whole number was expected, found {x}");
        x as i64
    }
    fn u(&mut self) -> usize {
        let x = self.i();
        assert!(x >= 0, "a count was expected, found {x}");
        x as usize
    }
    fn p(&mut self) -> [f64; 3] {
        [self.f(), self.f(), self.f()]
    }
    fn list(&mut self) -> Vec<usize> {
        let n = self.u();
        (0..n).map(|_| self.u()).collect()
    }
}

#[derive(Clone)]
struct Joint {
    a: usize,
    b: Option<usize>,
    whole: bool,
    n: [f64; 3],
    u: [f64; 3],
    v: [f64; 3],
    mu: f64,
    corners: Vec<[f64; 3]>,
    centre: [f64; 3],
    points: Vec<[f64; 3]>,
    /// Per mortar: the least force at each point (N), the slide's span (N), the twist's (N m).
    pull: Vec<Vec<f64>>,
    slide: Vec<f64>,
    twist: Vec<f64>,
}

struct House {
    kg: Vec<f64>,
    com: Vec<[f64; 3]>,
    radius: Vec<f64>,
    /// Block to its slot among the free blocks, or NONE.
    slot: Vec<u32>,
    of_slot: Vec<usize>,
    /// By slot: the block's mass matrix and its inverse.
    mass: Vec<B6<f64>>,
    inverse: Vec<B6<f64>>,
    joints: Vec<Joint>,
    /// Orders of elimination, as slots.
    orders: Vec<Vec<usize>>,
}

fn inverse3(m: &[f64; 9]) -> [f64; 9] {
    let c = [
        m[4] * m[8] - m[5] * m[7],
        m[2] * m[7] - m[1] * m[8],
        m[1] * m[5] - m[2] * m[4],
        m[5] * m[6] - m[3] * m[8],
        m[0] * m[8] - m[2] * m[6],
        m[2] * m[3] - m[0] * m[5],
        m[3] * m[7] - m[4] * m[6],
        m[1] * m[6] - m[0] * m[7],
        m[0] * m[4] - m[1] * m[3],
    ];
    let det = m[0] * c[0] + m[1] * c[3] + m[2] * c[6];
    assert!(det > 0.0, "a block's inertia is not positive");
    c.map(|x| x / det)
}

/// A block as numbers: held still or free, its mass, centre of mass, inertia about it and radius.
#[derive(Clone)]
struct Body {
    fixed: bool,
    kg: f64,
    com: [f64; 3],
    inertia: [f64; 9],
    radius: f64,
}

/// A house's blocks and joints as `convert.py` writes them.
fn read_parts(path: &str) -> (Vec<Body>, Vec<Joint>) {
    let mut r = Numbers::read(path);
    let (nb, nj, mortars) = (r.u(), r.u(), 1);
    let mut bodies = Vec::with_capacity(nb);
    for _ in 0..nb {
        let fixed = r.u() == 1;
        let kg = r.f();
        let com = r.p();
        let mut inertia = [0.0; 9];
        for x in inertia.iter_mut() {
            *x = r.f();
        }
        let radius = r.f();
        bodies.push(Body { fixed, kg, com, inertia, radius });
    }
    let mut joints = Vec::with_capacity(nj);
    for _ in 0..nj {
        let a = r.u();
        let b = r.i();
        let whole = r.u() == 1;
        let (n, u, v, mu) = (r.p(), r.p(), r.p(), r.f());
        let k = r.u();
        let corners = (0..k).map(|_| r.p()).collect();
        let mut j = Joint { a, b: if b < 0 { None } else { Some(b as usize) }, whole, n, u, v, mu, corners, centre: [0.0; 3], points: vec![], pull: vec![], slide: vec![], twist: vec![] };
        if whole {
            j.centre = r.p();
            let np = r.u();
            j.points = (0..np).map(|_| r.p()).collect();
            for _ in 0..mortars {
                j.pull.push((0..np).map(|_| r.f()).collect());
                j.slide.push(r.f());
                j.twist.push(r.f());
            }
        }
        joints.push(j);
    }
    assert_eq!(r.at, r.v.len(), "{path}: numbers left over");
    (bodies, joints)
}

impl House {
    fn build_ordered(bodies: &[Body], joints: Vec<Joint>, first: Option<&[usize]>) -> House {
        let mut kg: Vec<f64> = vec![];
        let mut com: Vec<[f64; 3]> = vec![];
        let mut radius: Vec<f64> = vec![];
        let mut slot: Vec<u32> = vec![];
        let mut of_slot: Vec<usize> = vec![];
        let mut mass: Vec<B6<f64>> = vec![];
        let mut inverse: Vec<B6<f64>> = vec![];
        for (c, b) in bodies.iter().enumerate() {
            kg.push(b.kg);
            com.push(b.com);
            radius.push(b.radius);
            if b.fixed {
                slot.push(NONE);
                continue;
            }
            slot.push(of_slot.len() as u32);
            of_slot.push(c);
            let inv = inverse3(&b.inertia);
            let (mut m, mut mi) = ([0.0f64; 36], [0.0f64; 36]);
            for i in 0..3 {
                m[i + 6 * i] = b.kg;
                mi[i + 6 * i] = 1.0 / b.kg;
                for k in 0..3 {
                    m[3 + i + 6 * (3 + k)] = b.inertia[3 * i + k];
                    mi[3 + i + 6 * (3 + k)] = inv[3 * i + k];
                }
            }
            mass.push(m);
            inverse.push(mi);
        }
        // `first`: the order of a house whose free blocks are this one's first ones; what it lacks goes last.
        let orders = vec![match first {
            Some(order) => order.iter().copied().chain(order.len()..of_slot.len()).collect(),
            None => least_fill(of_slot.len(), &slot, &joints),
        }];
        House { kg, com, radius, slot, of_slot, mass, inverse, joints, orders }
    }

    fn build(bodies: &[Body], joints: Vec<Joint>) -> House {
        House::build_ordered(bodies, joints, None)
    }

    fn read(path: &str) -> House {
        let (bodies, joints) = read_parts(path);
        House::build(&bodies, joints)
    }

    fn free(&self) -> usize {
        self.of_slot.len()
    }

    /// out ← M a
    fn times(&self, a: &[f64], out: &mut [f64]) {
        for (s, m) in self.mass.iter().enumerate() {
            for i in 0..6 {
                let mut t = 0.0;
                for k in 0..6 {
                    t += m[i + 6 * k] * a[6 * s + k];
                }
                out[6 * s + i] = t;
            }
        }
    }

    /// out ← scale M⁻¹ a
    fn divide(&self, a: &[f64], out: &mut [f64], scale: f64) {
        for (s, m) in self.inverse.iter().enumerate() {
            for i in 0..6 {
                let mut t = 0.0;
                for k in 0..6 {
                    t += m[i + 6 * k] * a[6 * s + k];
                }
                out[6 * s + i] = scale * t;
            }
        }
    }
}

/// One asking: the standing blocks, their weight, and every force a joint may pass on.
struct Problem {
    nf: usize,
    /// By slot: the block stands and is free.
    live: Vec<bool>,
    w: Vec<f64>,
    ga: Vec<u32>,
    gb: Vec<u32>,
    wa: Vec<[f64; 6]>,
    wb: Vec<[f64; 6]>,
    lb: Vec<f64>,
    ub: Vec<f64>,
    joint: Vec<u32>,
    kind: Vec<u8>,
    /// By joint: its first force, how many, and whether it holds by contact alone.
    first: Vec<u32>,
    many: Vec<u32>,
    dry: Vec<bool>,
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

impl Problem {
    fn new(h: &House, standing: &[bool], dry: &[bool], loads: &[Load], squeeze: bool) -> Problem {
        let mortar = 0;
        let nf = h.free();
        let nj = h.joints.len();
        let mut p = Problem { nf, live: vec![false; nf], w: vec![0.0; 6 * nf], ga: vec![], gb: vec![], wa: vec![], wb: vec![], lb: vec![], ub: vec![], joint: vec![], kind: vec![], first: vec![0; nj], many: vec![0; nj], dry: vec![false; nj] };
        for s in 0..nf {
            let c = h.of_slot[s];
            if standing[c] {
                p.live[s] = true;
                p.w[6 * s + 1] = -G * h.kg[c];
            }
        }
        for load in loads {
            let s = h.slot[load.block];
            if s != NONE && p.live[s as usize] {
                for k in 0..6 {
                    p.w[6 * s as usize + k] += load.wrench[k];
                }
            }
        }
        for (j, jt) in h.joints.iter().enumerate() {
            if !standing[jt.a] || jt.b.is_some_and(|b| !standing[b]) {
                continue;
            }
            let (sa, sb) = (h.slot[jt.a], jt.b.map_or(NONE, |b| h.slot[b]));
            if sa == sb {
                continue; // between the ground and the ground
            }
            let ends = [(sa, jt.a, 1.0), (sb, jt.b.unwrap_or(0), -1.0)];
            let start = p.lb.len();
            let force = |p: &mut Problem, at: [f64; 3], d: [f64; 3], couple: [f64; 3], lo: f64, hi: f64, kind: u8| {
                let mut w = [[0.0; 6]; 2];
                for (e, &(s, c, sign)) in ends.iter().enumerate() {
                    if s == NONE {
                        continue;
                    }
                    let o = h.com[c];
                    let m = cross([at[0] - o[0], at[1] - o[1], at[2] - o[2]], d);
                    for k in 0..3 {
                        w[e][k] = sign * d[k];
                        w[e][3 + k] = sign * (m[k] + couple[k]);
                    }
                }
                p.ga.push(sa);
                p.gb.push(sb);
                p.wa.push(w[0]);
                p.wb.push(w[1]);
                p.lb.push(lo);
                p.ub.push(hi);
                p.joint.push(j as u32);
                p.kind.push(kind);
            };
            let is_dry = dry[j] || !jt.whole;
            if is_dry {
                // A face without friction presses along its normal alone: one ray, not eight alike.
                let rays = if jt.mu == 0.0 { 1 } else { RAYS };
                for &c in &jt.corners {
                    for e in 0..rays {
                        let t = 2.0 * std::f64::consts::PI * e as f64 / RAYS as f64;
                        let (cs, sn) = (t.cos(), t.sin());
                        let d = [0, 1, 2].map(|k| jt.n[k] + jt.mu * (cs * jt.u[k] + sn * jt.v[k]));
                        force(&mut p, c, d, [0.0; 3], 0.0, f64::INFINITY, DRY);
                    }
                }
            } else {
                // The second reading: the slide the bond bears grows by its friction on every newton it is pressed
                // with, counted from its full pull: |S| <= c A + mu N for every N down to -ft A. It is the full pull, a
                // constant, and friction cones at the points a push may stand at; a wood section, whose pull is past
                // c / mu, keeps the first reading.
                let pull: f64 = jt.pull[mortar].iter().sum::<f64>();
                let less = jt.mu * -pull / (2.0 * ((std::f64::consts::PI / 8.0).cos() + (3.0 * std::f64::consts::PI / 8.0).cos()));
                let squeezed = squeeze && less < jt.slide[mortar];
                for (i, &at) in jt.points.iter().enumerate() {
                    if squeezed {
                        for &(s, c, sign) in &ends {
                            if s == NONE {
                                continue;
                            }
                            let o = h.com[c];
                            let m = cross([at[0] - o[0], at[1] - o[1], at[2] - o[2]], jt.n);
                            for k in 0..3 {
                                p.w[6 * s as usize + k] += sign * jt.pull[mortar][i] * jt.n[k];
                                p.w[6 * s as usize + 3 + k] += sign * jt.pull[mortar][i] * m[k];
                            }
                        }
                        for e in 0..RAYS {
                            let t = 2.0 * std::f64::consts::PI * e as f64 / RAYS as f64;
                            let (cs, sn) = (t.cos(), t.sin());
                            let d = [0, 1, 2].map(|k| jt.n[k] + jt.mu * (cs * jt.u[k] + sn * jt.v[k]));
                            force(&mut p, at, d, [0.0; 3], 0.0, f64::INFINITY, PUSH);
                        }
                    } else {
                        force(&mut p, at, jt.n, [0.0; 3], jt.pull[mortar][i], f64::INFINITY, PUSH);
                    }
                }
                let span = jt.slide[mortar] - if squeezed { less } else { 0.0 };
                for e in 0..4 {
                    let t = std::f64::consts::PI * e as f64 / 4.0;
                    let (cs, sn) = (t.cos(), t.sin());
                    let d = [0, 1, 2].map(|k| cs * jt.u[k] + sn * jt.v[k]);
                    force(&mut p, jt.centre, d, [0.0; 3], -span, span, SLIDE);
                }
                let twist = jt.twist[mortar];
                force(&mut p, jt.centre, [0.0; 3], jt.n, -twist, twist, TWIST);
            }
            p.first[j] = start as u32;
            p.many[j] = (p.lb.len() - start) as u32;
            p.dry[j] = is_dry;
        }
        p
    }

    /// v ← Gᵀ a
    fn spread(&self, a: &[f64], v: &mut [f64]) {
        for i in 0..self.lb.len() {
            let mut s = 0.0;
            if self.ga[i] != NONE {
                let (k, w) = (6 * self.ga[i] as usize, &self.wa[i]);
                for c in 0..6 {
                    s += w[c] * a[k + c];
                }
            }
            if self.gb[i] != NONE {
                let (k, w) = (6 * self.gb[i] as usize, &self.wb[i]);
                for c in 0..6 {
                    s += w[c] * a[k + c];
                }
            }
            v[i] = s;
        }
    }

    /// out ← G x
    fn gather(&self, x: &[f64], out: &mut [f64]) {
        out.fill(0.0);
        for i in 0..self.lb.len() {
            let f = x[i];
            if f == 0.0 {
                continue;
            }
            if self.ga[i] != NONE {
                let (k, w) = (6 * self.ga[i] as usize, &self.wa[i]);
                for c in 0..6 {
                    out[k + c] += w[c] * f;
                }
            }
            if self.gb[i] != NONE {
                let (k, w) = (6 * self.gb[i] as usize, &self.wb[i]);
                for c in 0..6 {
                    out[k + c] += w[c] * f;
                }
            }
        }
    }

    /// Per slot, a bound from above on the acceleration of any point of the block (m/s²).
    fn size(&self, h: &House, a: &[f64]) -> Vec<f64> {
        (0..self.nf)
            .map(|s| {
                let v = &a[6 * s..6 * s + 6];
                (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt() + (v[3] * v[3] + v[4] * v[4] + v[5] * v[5]).sqrt() * h.radius[h.of_slot[s]]
            })
            .collect()
    }
}

/// Clipped to its bounds; a NaN stays one.
fn clip(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

/// The largest size among `v`; NaN where one of them is.
fn largest(v: &[f64]) -> f64 {
    let mut m = 0.0f64;
    for &x in v {
        if x.is_nan() {
            return f64::NAN;
        }
        m = m.max(x.abs());
    }
    m
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// The block factor in f64.
    Wide,
    /// The block factor in f32, each solve refined once against the f64 matrix.
    Narrow,
    #[cfg(feature = "yardstick")]
    Yard,
}

/// The step's matrix, scale M + Σ weight g gᵀ: assembled, factored and solved.
struct Linear {
    kind: Kind,
    fr: Frame,
    diagonal: Vec<usize>,
    /// By joint: the block that couples its two free blocks and whether block a is its row; NONE where it has none.
    couples: Vec<(u32, bool)>,
    a: Vec<B6<f64>>,
    wide: Vec<B6<f64>>,
    narrow: Vec<B6<f32>>,
    narrow_now: bool,
    by_place: Vec<f64>,
    answer: Vec<f64>,
    rest: Vec<f64>,
    small: Vec<f32>,
    #[cfg(feature = "yardstick")]
    yard: Option<yard::Yard>,
    #[cfg(feature = "yardstick")]
    under: Vec<Vec<(usize, usize)>>,
    /// ns spent assembling, factoring, solving.
    ns: [u64; 3],
    factors: u64,
    /// Factors in f32 that met a pivot not positive and were made again in f64.
    broke: u64,
}

impl Linear {
    fn new(h: &House, order: usize, kind: Kind) -> Linear {
        let nf = h.free();
        let mut pairs = vec![];
        for jt in &h.joints {
            if let Some(b) = jt.b {
                let (sa, sb) = (h.slot[jt.a], h.slot[b]);
                if sa != NONE && sb != NONE && sa != sb {
                    pairs.push((sa as usize, sb as usize));
                }
            }
        }
        let fr = Frame::new(nf, &h.orders[order], &pairs);
        let diagonal = (0..nf).map(|s| fr.diagonal(s)).collect();
        let couples = h
            .joints
            .iter()
            .map(|jt| match jt.b {
                Some(b) if h.slot[jt.a] != NONE && h.slot[b] != NONE && h.slot[jt.a] != h.slot[b] => {
                    let (at, a_is_row) = fr.between(h.slot[jt.a] as usize, h.slot[b] as usize);
                    (at as u32, a_is_row)
                }
                _ => (NONE, false),
            })
            .collect();
        #[cfg(feature = "yardstick")]
        let (yard, under) = {
            let mut under: Vec<Vec<(usize, usize)>> = vec![vec![]; nf];
            for &(r, c, at) in &fr.joined {
                under[c].push((r, at));
            }
            for u in under.iter_mut() {
                u.sort();
            }
            let yard = if kind == Kind::Yard {
                let (mut starts, mut rows) = (vec![0usize], vec![]);
                for c in 0..nf {
                    for k in 0..6 {
                        for i in k..6 {
                            rows.push(6 * c + i);
                        }
                        for &(r, _) in &under[c] {
                            for i in 0..6 {
                                rows.push(6 * r + i);
                            }
                        }
                        starts.push(rows.len());
                    }
                }
                Some(yard::Yard::new(6 * nf, starts, rows))
            } else {
                None
            };
            (yard, under)
        };
        let count = fr.count;
        Linear {
            kind,
            fr,
            diagonal,
            couples,
            a: vec![[0.0; 36]; count],
            wide: vec![[0.0; 36]; count],
            narrow: vec![[0.0; 36]; if kind == Kind::Narrow { count } else { 0 }],
            narrow_now: false,
            by_place: vec![0.0; 6 * nf],
            answer: vec![0.0; 6 * nf],
            rest: vec![0.0; 6 * nf],
            small: vec![0.0; 6 * nf],
            #[cfg(feature = "yardstick")]
            yard,
            #[cfg(feature = "yardstick")]
            under,
            ns: [0; 3],
            factors: 0,
            broke: 0,
        }
    }

    fn name(&self) -> &'static str {
        match self.kind {
            Kind::Wide => "block f64",
            Kind::Narrow => "block f32 refined once",
            #[cfg(feature = "yardstick")]
            Kind::Yard => "faer",
        }
    }

    /// Assembles scale M + Σ weight g gᵀ and factors it; false where it has no factor.
    fn factor(&mut self, h: &House, p: &Problem, scale: f64, weight: &[f64]) -> bool {
        let t0 = Instant::now();
        for s in 0..self.fr.n {
            let (b, m) = (&mut self.a[self.diagonal[s]], &h.mass[s]);
            for k in 0..36 {
                b[k] = scale * m[k];
            }
        }
        for &(_, _, at) in &self.fr.joined {
            self.a[at] = [0.0; 36];
        }
        for i in 0..weight.len() {
            let w = weight[i];
            if w == 0.0 {
                continue;
            }
            let (sa, sb) = (p.ga[i], p.gb[i]);
            if sa != NONE {
                outer(&mut self.a[self.diagonal[sa as usize]], &p.wa[i], &p.wa[i], w);
            }
            if sb != NONE {
                outer(&mut self.a[self.diagonal[sb as usize]], &p.wb[i], &p.wb[i], w);
            }
            if sa != NONE && sb != NONE {
                let (at, a_is_row) = self.couples[p.joint[i] as usize];
                if a_is_row {
                    outer(&mut self.a[at as usize], &p.wa[i], &p.wb[i], w);
                } else {
                    outer(&mut self.a[at as usize], &p.wb[i], &p.wa[i], w);
                }
            }
        }
        let t1 = Instant::now();
        let ok = match self.kind {
            Kind::Wide => block::factor(&self.fr, &self.a, &mut self.wide[..]),
            Kind::Narrow => {
                self.narrow_now = block::factor(&self.fr, &self.a, &mut self.narrow[..]);
                if self.narrow_now {
                    true
                } else {
                    self.broke += 1;
                    block::factor(&self.fr, &self.a, &mut self.wide[..])
                }
            }
            #[cfg(feature = "yardstick")]
            Kind::Yard => {
                let yard = self.yard.as_mut().expect("the yardstick was built");
                let values = yard.values();
                let mut n = 0;
                for c in 0..self.fr.n {
                    let d = &self.a[self.fr.base[c]];
                    for k in 0..6 {
                        for i in k..6 {
                            values[n] = d[i + 6 * k];
                            n += 1;
                        }
                        for &(_, at) in &self.under[c] {
                            let m = &self.a[at];
                            for i in 0..6 {
                                values[n] = m[i + 6 * k];
                                n += 1;
                            }
                        }
                    }
                }
                yard.factor()
            }
        };
        self.ns[0] += (t1 - t0).as_nanos() as u64;
        self.ns[1] += t1.elapsed().as_nanos() as u64;
        self.factors += 1;
        ok
    }

    /// x ← H⁻¹ x for the matrix last factored; `x` by slot.
    fn solve(&mut self, x: &mut [f64]) {
        let t0 = Instant::now();
        let n = self.fr.n;
        for s in 0..n {
            let at = 6 * self.fr.place[s];
            self.by_place[at..at + 6].copy_from_slice(&x[6 * s..6 * s + 6]);
        }
        match self.kind {
            Kind::Narrow if self.narrow_now => {
                for (to, from) in self.small.iter_mut().zip(&self.by_place) {
                    *to = *from as f32;
                }
                block::solve(&self.fr, &self.narrow[..], &mut self.small[..]);
                for (to, from) in self.answer.iter_mut().zip(&self.small) {
                    *to = *from as f64;
                }
                block::times(&self.fr, &self.a, &self.answer, &mut self.rest[..]);
                for k in 0..6 * n {
                    self.small[k] = (self.by_place[k] - self.rest[k]) as f32;
                }
                block::solve(&self.fr, &self.narrow[..], &mut self.small[..]);
                for k in 0..6 * n {
                    self.by_place[k] = self.answer[k] + self.small[k] as f64;
                }
            }
            Kind::Wide | Kind::Narrow => block::solve(&self.fr, &self.wide[..], &mut self.by_place[..]),
            #[cfg(feature = "yardstick")]
            Kind::Yard => self.yard.as_ref().expect("the yardstick was built").solve(&mut self.by_place),
        }
        for s in 0..n {
            let at = 6 * self.fr.place[s];
            x[6 * s..6 * s + 6].copy_from_slice(&self.by_place[at..at + 6]);
        }
        self.ns[2] += t0.elapsed().as_nanos() as u64;
    }

    /// The largest entry of b − H x over the largest of b, for the matrix last assembled; both by slot.
    fn left_over(&mut self, x: &[f64], b: &[f64]) -> f64 {
        let n = self.fr.n;
        for s in 0..n {
            let at = 6 * self.fr.place[s];
            self.answer[at..at + 6].copy_from_slice(&x[6 * s..6 * s + 6]);
            self.by_place[at..at + 6].copy_from_slice(&b[6 * s..6 * s + 6]);
        }
        block::times(&self.fr, &self.a, &self.answer, &mut self.rest[..]);
        let mut worst = 0.0f64;
        for k in 0..6 * n {
            worst = worst.max((self.by_place[k] - self.rest[k]).abs());
        }
        worst / largest(b).max(1e-300)
    }
}

/// c ← c + w x yᵀ
#[inline(always)]
fn outer(c: &mut B6<f64>, x: &[f64; 6], y: &[f64; 6], w: f64) {
    for j in 0..6 {
        let f = w * y[j];
        for i in 0..6 {
            c[i + 6 * j] += x[i] * f;
        }
    }
}

/// What a solve leaves: forces, accelerations, whether it ended by its own test.
struct Solved {
    x: Vec<f64>,
    a: Vec<f64>,
    done: bool,
    /// The relative acceleration the multipliers still left unanswered (m/s²), and the force left unbalanced (N).
    unanswered: f64,
    unbalanced: f64,
}

/// The method of multipliers with a semismooth Newton inside (`hold.Hold.solve`). `steps` counts the factors.
#[allow(clippy::too_many_arguments)]
fn newton(h: &House, p: &Problem, lin: &mut Linear, x0: Option<&[f64]>, grow: f64, max_outer: usize, max_steps: usize, steps: &mut usize, project_ns: &mut u64) -> Solved {
    let (n, nd) = (p.lb.len(), 6 * p.nf);
    let mut sigma = SIGMA;
    let top: f64 = 3e9;
    let mut x: Vec<f64> = (0..n).map(|i| clip(x0.map_or(if p.kind[i] == DRY { 1.0 } else { 0.0 }, |x0| x0[i]), p.lb[i], p.ub[i])).collect();
    let mut a = vec![0.0; nd];
    let scale = largest(&p.w).max(1.0);
    let (mut v, mut xs, mut weight, mut dv) = (vec![0.0; n], vec![0.0; n], vec![0.0; n], vec![0.0; n]);
    let (mut ma, mut grad, mut d, mut md) = (vec![0.0; nd], vec![0.0; nd], vec![0.0; nd], vec![0.0; nd]);
    let (mut done, mut unanswered, mut unbalanced) = (false, f64::NAN, f64::NAN);
    for _ in 0..max_outer {
        let mut ok = false;
        for _ in 0..200 {
            if *steps >= max_steps {
                break;
            }
            let t0 = Instant::now();
            p.spread(&a, &mut v);
            for i in 0..n {
                xs[i] = clip(x[i] - sigma * v[i], p.lb[i], p.ub[i]);
            }
            h.times(&a, &mut ma);
            p.gather(&xs, &mut grad);
            for k in 0..nd {
                grad[k] = ma[k] - p.w[k] - grad[k];
            }
            unbalanced = largest(&grad);
            if unbalanced <= 1e-9 * scale {
                ok = true;
                *project_ns += t0.elapsed().as_nanos() as u64;
                break;
            }
            for i in 0..n {
                let z = x[i] - sigma * v[i];
                weight[i] = if z > p.lb[i] && z < p.ub[i] { sigma } else { 0.0 };
            }
            *project_ns += t0.elapsed().as_nanos() as u64;
            if !lin.factor(h, p, 1.0, &weight) {
                return Solved { x, a, done: false, unanswered: f64::NAN, unbalanced: f64::NAN };
            }
            *steps += 1;
            for k in 0..nd {
                d[k] = -grad[k];
            }
            lin.solve(&mut d);
            let t0 = Instant::now();
            p.spread(&d, &mut dv);
            h.times(&d, &mut md);
            let dmd = dot(&d, &md);
            let dg: f64 = (0..nd).map(|k| d[k] * (ma[k] - p.w[k])).sum();
            // exact line search: the slope along d is piecewise linear and rises; halve on its sign
            let slope = |t: f64| dg + t * dmd - (0..n).map(|i| dv[i] * clip(x[i] - sigma * (v[i] + t * dv[i]), p.lb[i], p.ub[i])).sum::<f64>();
            let t = if slope(1.0) <= 0.0 {
                1.0
            } else {
                let (mut lo, mut hi) = (0.0, 1.0);
                for _ in 0..40 {
                    let mid = 0.5 * (lo + hi);
                    if slope(mid) > 0.0 {
                        hi = mid;
                    } else {
                        lo = mid;
                    }
                }
                hi
            };
            for k in 0..nd {
                a[k] += t * d[k];
            }
            *project_ns += t0.elapsed().as_nanos() as u64;
            if t * largest(&d) <= 1e-14 {
                break; // the step no longer moves a block: on to the multipliers
            }
        }
        p.spread(&a, &mut v);
        let mut moved = 0.0f64;
        for i in 0..n {
            let next = clip(x[i] - sigma * v[i], p.lb[i], p.ub[i]);
            let by = (next - x[i]).abs();
            if by.is_nan() || moved.is_nan() {
                moved = f64::NAN;
            } else {
                moved = moved.max(by);
            }
            x[i] = next;
        }
        unanswered = moved / sigma;
        if !moved.is_finite() {
            break;
        }
        if ok && moved <= sigma * DONE * G {
            done = true;
            break;
        }
        if *steps >= max_steps {
            break;
        }
        sigma = (sigma * grow).min(top.max(sigma));
    }
    Solved { x, a, done, unanswered, unbalanced }
}

/// The same problem by an interior point (`hold.Hold.ip`, Mehrotra's predictor and corrector).
/// Returns the forces, the accelerations, whether it ended by its own test, and its factors.
fn interior(h: &House, p: &Problem, lin: &mut Linear) -> (Vec<f64>, Vec<f64>, bool, usize) {
    let (n, nd) = (p.lb.len(), 6 * p.nf);
    let (eps, mu_end) = (1e-8, 1e-13);
    let lb: Vec<f64> = p.lb.iter().map(|v| v / FORCE).collect();
    let ub: Vec<f64> = (0..n).map(|i| (p.ub[i] / FORCE).max(lb[i] + 1e-9)).collect();
    let two: Vec<bool> = ub.iter().map(|u| u.is_finite()).collect();
    let mut sl: Vec<f64> = (0..n).map(|i| if two[i] { 0.5 * (ub[i] - lb[i]) } else { 1.0 }).collect();
    let mut su = sl.clone();
    let mut x: Vec<f64> = (0..n).map(|i| lb[i] + sl[i]).collect();
    let mut zl = vec![1.0; n];
    let mut zu: Vec<f64> = two.iter().map(|&t| if t { 1.0 } else { 0.0 }).collect();
    let count = (n + two.iter().filter(|&&t| t).count()) as f64;
    let ws: Vec<f64> = p.w.iter().map(|v| v / FORCE).collect();
    let (mut a, mut body) = (vec![0.0; nd], vec![0.0; nd]);
    let (mut v, mut rd, mut di, mut r, mut face) = (vec![0.0; n], vec![0.0; n], vec![0.0; n], vec![0.0; n], vec![0.0; n]);
    let (mut dx, mut dzl, mut dzu, mut rcl, mut rcu) = (vec![0.0; n], vec![0.0; n], vec![0.0; n], vec![0.0; n], vec![0.0; n]);
    let (mut factors, mut done) = (0, false);
    // dx, dzl, dzu ← one Newton step of the barrier's equations for the complementarity targets rcl, rcu
    macro_rules! step {
        () => {
            for i in 0..n {
                r[i] = rd[i] + rcl[i] / sl[i] - rcu[i] / su[i];
                face[i] = di[i] * r[i];
            }
            p.gather(&face, &mut body);
            lin.solve(&mut body);
            p.spread(&body, &mut face);
            for i in 0..n {
                dx[i] = di[i] * (r[i] - face[i]);
                dzl[i] = (rcl[i] - zl[i] * dx[i]) / sl[i];
                dzu[i] = (rcu[i] + zu[i] * dx[i]) / su[i];
            }
        };
    }
    // the longest step that keeps every room and every price positive
    macro_rules! reach {
        () => {{
            let mut t = f64::INFINITY;
            for i in 0..n {
                if dx[i] < 0.0 {
                    t = t.min(-sl[i] / dx[i]);
                }
                if two[i] && dx[i] > 0.0 {
                    t = t.min(su[i] / dx[i]);
                }
                if dzl[i] < 0.0 {
                    t = t.min(-zl[i] / dzl[i]);
                }
                if dzu[i] < 0.0 {
                    t = t.min(-zu[i] / dzu[i]);
                }
            }
            t
        }};
    }
    for _ in 0..150 {
        if n == 0 {
            break;
        }
        p.gather(&x, &mut body);
        for k in 0..nd {
            body[k] += ws[k];
        }
        h.divide(&body, &mut a, FORCE);
        p.spread(&a, &mut v);
        for i in 0..n {
            rd[i] = -(v[i] + eps * x[i] - zl[i] + zu[i]);
        }
        let mu = (dot(&sl, &zl) + dot(&su, &zu)) / count;
        let off = largest(&rd);
        if !mu.is_finite() || !off.is_finite() {
            break;
        }
        if off <= 1e-7 && mu <= mu_end {
            done = true;
            break;
        }
        if mu < 1e-15 {
            break;
        }
        for i in 0..n {
            di[i] = 1.0 / (zl[i] / sl[i] + zu[i] / su[i] + eps);
        }
        if !lin.factor(h, p, 1.0 / FORCE, &di) {
            break;
        }
        factors += 1;
        for i in 0..n {
            rcl[i] = -sl[i] * zl[i];
            rcu[i] = -su[i] * zu[i];
        }
        step!();
        let t = reach!().min(1.0);
        let mut after = 0.0f64;
        for i in 0..n {
            let up = if two[i] { dx[i] } else { 0.0 };
            after += (sl[i] + t * dx[i]) * (zl[i] + t * dzl[i]) + (su[i] - t * up) * (zu[i] + t * dzu[i]);
        }
        let centre = ((after / count).max(0.0) / mu).powi(3) * mu;
        for i in 0..n {
            rcl[i] = -sl[i] * zl[i] + centre - dx[i] * dzl[i];
            rcu[i] = if two[i] { -su[i] * zu[i] + centre + dx[i] * dzu[i] } else { 0.0 };
        }
        step!();
        let t = (0.995 * reach!()).min(1.0);
        if !t.is_finite() || t < 1e-12 {
            break;
        }
        for i in 0..n {
            x[i] += t * dx[i];
            sl[i] += t * dx[i];
            su[i] = if two[i] { su[i] - t * dx[i] } else { 1.0 };
            zl[i] += t * dzl[i];
            zu[i] += t * dzu[i];
        }
    }
    for i in 0..n {
        // a force nearer its bound than its bound's price sits on it
        if sl[i] < zl[i] {
            x[i] = lb[i];
        }
        if two[i] && su[i] < zu[i] {
            x[i] = ub[i];
        }
    }
    if x.iter().any(|f| !f.is_finite()) {
        for i in 0..n {
            x[i] = clip(0.0, lb[i], ub[i]);
        }
        done = false;
    }
    let x: Vec<f64> = (0..n).map(|i| clip(x[i] * FORCE, p.lb[i], p.ub[i])).collect();
    p.gather(&x, &mut body);
    for k in 0..nd {
        body[k] += p.w[k];
    }
    h.divide(&body, &mut a, 1.0);
    (x, a, done, factors)
}

/// How a solve ended. The interior point is asked only where Newton from the last forces has not
/// ended in NEWTON steps (`cold`: at once, as `hold.py` does).
#[derive(Clone, Copy, PartialEq)]
enum Path {
    /// Newton from the last forces ended.
    Last = 0,
    /// The interior point ended with a block faster than SURELY: blocks move, the forces are not finished.
    Moves = 1,
    /// Newton finished the interior point's forces.
    Finished = 2,
    /// Newton from nothing.
    Nothing = 3,
}

struct Settled {
    solved: Solved,
    path: Path,
    newton: usize,
    factors: usize,
    /// Where the interior point was asked: whether it ended by its own test, and its accelerations' size by slot.
    ip: Option<(bool, Vec<f64>)>,
}

fn settle(h: &House, p: &Problem, lin: &mut Linear, x0: Option<&[f64]>, cold: bool, project_ns: &mut u64) -> Settled {
    let mut steps = 0;
    if !cold {
        let solved = newton(h, p, lin, x0, 3.0, 200, NEWTON, &mut steps, project_ns);
        if solved.done {
            return Settled { solved, path: Path::Last, newton: steps, factors: 0, ip: None };
        }
    }
    let (x, a, ended, factors) = interior(h, p, lin);
    let ip = Some((ended, p.size(h, &a)));
    if ended && p.size(h, &a).iter().zip(&p.live).any(|(s, &live)| live && *s > SURELY * G) {
        return Settled { solved: Solved { x, a, done: true, unanswered: f64::NAN, unbalanced: f64::NAN }, path: Path::Moves, newton: steps, factors, ip };
    }
    let max = steps + FINISH;
    let solved = newton(h, p, lin, Some(&x[..]), 1.0, 100, max, &mut steps, project_ns);
    if solved.done {
        return Settled { solved, path: Path::Finished, newton: steps, factors, ip };
    }
    let max = steps + MOST;
    let solved = newton(h, p, lin, None, 3.0, 400, max, &mut steps, project_ns);
    Settled { solved, path: Path::Nothing, newton: steps, factors, ip }
}

/// An answer's forces by joint, to start the next asking from (a start, never a result).
struct Last {
    first: Vec<u32>,
    many: Vec<u32>,
    dry: Vec<bool>,
    x: Vec<f64>,
}

impl Last {
    fn of(p: &Problem, x: &[f64]) -> Last {
        Last { first: p.first.clone(), many: p.many.clone(), dry: p.dry.clone(), x: x.to_vec() }
    }

    /// The forces for `p`: the building's joints (the first `base`) from this answer where they kept their kind of forces,
    /// a loose body's faces from nothing.
    fn onto_base(&self, p: &Problem, base: usize) -> Vec<f64> {
        let mut x = vec![0.0; p.lb.len()];
        for j in 0..p.first.len() {
            let n = p.many[j] as usize;
            if n == 0 {
                continue;
            }
            let to = p.first[j] as usize;
            if j >= base {
                for i in to..to + n {
                    x[i] = 1.0;
                }
            } else if j < self.first.len() && self.many[j] as usize == n && self.dry[j] == p.dry[j] {
                let from = self.first[j] as usize;
                x[to..to + n].copy_from_slice(&self.x[from..from + n]);
            }
        }
        x
    }

    /// The forces for `p`, where a joint kept its kind of forces.
    fn onto(&self, p: &Problem) -> Vec<f64> {
        let mut x = vec![0.0; p.lb.len()];
        for j in 0..p.first.len() {
            let n = p.many[j] as usize;
            if n > 0 && self.many[j] as usize == n && self.dry[j] == p.dry[j] {
                let (to, from) = (p.first[j] as usize, self.first[j] as usize);
                x[to..to + n].copy_from_slice(&self.x[from..from + n]);
            }
        }
        x
    }
}


/// What presses on one block: which reading of the drive it belongs to (0 the tank, 1 a loose piece that moves, 2 a loose
/// piece at rest), force and moment about the block's centre of mass.
#[derive(Clone)]
struct Load {
    block: usize,
    class: usize,
    wrench: [f64; 6],
}

/// The free blocks in the order that joins the fewest pairs anew, one at a time (`order.greedy`).
fn least_fill(nf: usize, slot: &[u32], joints: &[Joint]) -> Vec<usize> {
    use std::collections::BTreeSet;
    let mut near = vec![BTreeSet::new(); nf];
    for jt in joints {
        if let Some(b) = jt.b {
            let (sa, sb) = (slot[jt.a], slot[b]);
            if sa != NONE && sb != NONE && sa != sb {
                near[sa as usize].insert(sb as usize);
                near[sb as usize].insert(sa as usize);
            }
        }
    }
    let cost = |near: &[BTreeSet<usize>], c: usize| {
        let n: Vec<usize> = near[c].iter().copied().collect();
        let mut fill = 0;
        for (i, &a) in n.iter().enumerate() {
            for &b in &n[i + 1..] {
                fill += !near[a].contains(&b) as usize;
            }
        }
        (fill, n.len(), c)
    };
    let mut price: Vec<Option<(usize, usize, usize)>> = (0..nf).map(|c| Some(cost(&near, c))).collect();
    let mut order = Vec::with_capacity(nf);
    for _ in 0..nf {
        let (_, _, c) = price.iter().flatten().copied().min().expect("a block is left");
        price[c] = None;
        order.push(c);
        let around = std::mem::take(&mut near[c]);
        let mut touched = around.clone();
        for &a in &around {
            near[a].remove(&c);
            for &b in &around {
                if a != b {
                    near[a].insert(b);
                }
            }
            touched.extend(near[a].iter().copied());
        }
        for &a in &touched {
            if price[a].is_some() {
                price[a] = Some(cost(&near, a));
            }
        }
    }
    order
}

struct Answer {
    named: Vec<usize>,
    first: Last,
    rounds: usize,
    steps: usize,
    /// Rounds whose solve did not end by its own test.
    open: usize,
    ms: f64,
    /// The first round's fastest block, of g.
    fastest: f64,
}

/// Ask; let go of the blocks that must move, the fast ones first; ask the rest again, until none must.
fn ask(h: &House, lin: &mut Linear, standing: &[bool], dry: &[bool], loads: &[Load], squeeze: bool, start: Option<&Last>) -> Answer {
    let t0 = Instant::now();
    let mut standing = standing.to_vec();
    let (mut named, mut rounds, mut steps, mut open, mut ns, mut fastest) = (vec![], 0, 0, 0, 0u64, 0.0);
    let (mut first, mut last): (Option<Last>, Option<Last>) = (None, None);
    loop {
        let p = Problem::new(h, &standing, dry, loads, squeeze);
        let x0 = last.as_ref().or(start).map(|l| l.onto(&p));
        let s = settle(h, &p, lin, x0.as_deref(), x0.is_none(), &mut ns);
        rounds += 1;
        steps += s.newton + s.factors;
        open += !s.solved.done as usize;
        let size = p.size(h, &s.solved.a);
        if rounds == 1 {
            fastest = (0..p.nf).filter(|&k| p.live[k]).map(|k| size[k]).fold(0.0, f64::max) / G;
        }
        let over = |least: f64| (0..p.nf).filter(|&k| p.live[k] && size[k] > least * G).collect::<Vec<usize>>();
        let mut go = over(SURELY);
        if go.is_empty() {
            go = over(MOVES);
        }
        for &k in &go {
            standing[h.of_slot[k]] = false;
            named.push(h.of_slot[k]);
        }
        let this = Last::of(&p, &s.solved.x);
        if first.is_none() {
            first = Some(Last::of(&p, &s.solved.x));
        }
        last = Some(this);
        if go.is_empty() || rounds >= 300 || !(0..p.nf).any(|k| standing[h.of_slot[k]]) {
            break;
        }
    }
    named.sort_unstable();
    Answer { named, first: first.expect("an answer has a first round"), rounds, steps, open, ms: t0.elapsed().as_secs_f64() * 1e3, fastest }
}

struct Tick {
    t: i64,
    /// The state after the tick's laws, where it changed: blocks gone, joints dry.
    state: Option<(Vec<bool>, Vec<bool>)>,
    loads: Vec<Load>,
}

fn read_walk(path: &str, h: &House) -> Vec<Tick> {
    let mut r = Numbers::read(path);
    let n = r.u();
    let ticks = (0..n)
        .map(|_| {
            let t = r.i();
            let state = (r.u() == 1).then(|| {
                let (mut gone, mut dry) = (vec![false; h.kg.len()], vec![false; h.joints.len()]);
                for c in r.list() {
                    gone[c] = true;
                }
                for j in r.list() {
                    dry[j] = true;
                }
                (gone, dry)
            });
            let many = r.u();
            let loads = (0..many).map(|_| Load { block: r.u(), class: r.u(), wrench: [r.f(), r.f(), r.f(), r.f(), r.f(), r.f()] }).collect();
            Tick { t, state, loads }
        })
        .collect();
    assert_eq!(r.at, r.v.len(), "{path}: numbers left over");
    ticks
}

fn tons(h: &House, named: &[usize]) -> f64 {
    named.iter().map(|&c| h.kg[c]).sum::<f64>() / 1e3
}

fn names(v: &[usize]) -> String {
    v.iter().map(|c| c.to_string()).collect::<Vec<_>>().join(" ")
}

fn quantile(v: &mut Vec<f64>, q: f64) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(|a, b| a.partial_cmp(b).expect("a time is a number"));
    v[((v.len() as f64 * q).ceil() as usize).clamp(1, v.len()) - 1]
}

/// Walks a drive, letting go of what must move and never taking it back. `heard`: the least class of load heard, 3 for the
/// weight alone. Where blocks go, the same state is asked under its weight alone and under the pieces at rest alone.
fn walk(h: &House, lin: &mut Linear, ticks: &[Tick], heard: usize, squeeze: bool, both: bool, shown: Option<(i64, &[usize])>, name: &str, out: &mut String) {
    let nb = h.kg.len();
    let (mut gone, mut dry, mut down) = (vec![false; nb], vec![false; h.joints.len()], vec![false; nb]);
    let mut last: Option<Last> = None;
    let mut others: Option<Last> = None;
    let mut before: Vec<(usize, [f64; 6])> = vec![];
    let (mut ms, mut asked, mut open, mut differ, mut worst) = (vec![], 0, vec![], vec![], 0usize);
    let label = format!("{name}\t{}\t{}", ["all", "pieces", "rest", "weight"][heard], if squeeze { "squeeze" } else { "cohesion" });
    for tick in ticks {
        if let Some((g, d)) = &tick.state {
            gone.clone_from(g);
            dry.clone_from(d);
        }
        let of = |least: usize, down: &[bool]| -> Vec<Load> { tick.loads.iter().filter(|l| l.class >= least && !gone[l.block] && !down[l.block]).cloned().collect() };
        let loads = of(heard, &down);
        let now: Vec<(usize, [f64; 6])> = loads.iter().map(|l| (l.block, l.wrench)).collect();
        if tick.state.is_none() && now == before {
            continue;
        }
        before = now;
        let standing: Vec<bool> = (0..nb).map(|c| !gone[c] && !down[c]).collect();
        if let Some((at, wanted)) = shown {
            if tick.t == at {
                show(h, lin, &standing, &dry, &loads, squeeze, last.as_ref(), wanted, &label, tick.t, out);
            }
        }
        let a = ask(h, lin, &standing, &dry, &loads, squeeze, last.as_ref());
        asked += 1;
        ms.push(a.ms);
        worst = worst.max(a.steps);
        if a.open > 0 {
            open.push(tick.t);
        }
        if both {
            let b = ask(h, lin, &standing, &dry, &loads, !squeeze, others.as_ref());
            if b.named != a.named {
                differ.push(tick.t);
                let _ = writeln!(out, "DIFFER\t{label}\t{}\t{:.3}\t{:.3}\t{}\t{}", tick.t, tons(h, &a.named), tons(h, &b.named), names(&a.named), names(&b.named));
            }
            others = Some(b.first);
        }
        if !a.named.is_empty() {
            let weight = ask(h, lin, &standing, &dry, &[], squeeze, last.as_ref());
            let rest = ask(h, lin, &standing, &dry, &of(2, &down), squeeze, last.as_ref());
            let _ = writeln!(
                out,
                "GO\t{label}\t{}\t{:.3}\t{:.3}\t{:.3}\t{}\t{:.4}\t{}\t{}\t{}",
                tick.t,
                tons(h, &a.named),
                tons(h, &weight.named),
                tons(h, &rest.named),
                a.open,
                a.fastest,
                names(&a.named),
                names(&weight.named),
                names(&rest.named)
            );
            for &c in &a.named {
                down[c] = true;
            }
        }
        last = Some(a.first);
    }
    let all: Vec<usize> = (0..nb).filter(|&c| down[c]).collect();
    let (half, most, max) = (quantile(&mut ms, 0.5), quantile(&mut ms, 0.9), quantile(&mut ms, 1.0));
    let _ = writeln!(
        out,
        "END\t{label}\t{asked}\t{:.3}\t{}\t{half:.1}\t{most:.1}\t{max:.1}\t{worst}\t{}\t{}\t{}",
        tons(h, &all),
        all.len(),
        open.len(),
        open.iter().map(|t| t.to_string()).collect::<Vec<_>>().join(" "),
        differ.len()
    );
}

/// The blocks that move as one with any of `go` in this answer: joined to it through joints whose faces do not part.
fn bodies_of(h: &House, p: &Problem, a: &[f64], go: &[usize], nb: usize) -> Vec<usize> {
    fn find(root: &mut [usize], mut k: usize) -> usize {
        while root[k] != k {
            root[k] = root[root[k]];
            k = root[k];
        }
        k
    }
    let mut v = vec![0.0; p.lb.len()];
    p.spread(a, &mut v);
    let nf = p.nf;
    // Slot nf: what does not move.
    let mut root: Vec<usize> = (0..=nf).collect();
    for j in 0..p.first.len() {
        let n = p.many[j] as usize;
        if n == 0 {
            continue;
        }
        let first = p.first[j] as usize;
        if (first..first + n).any(|i| v[i].abs() > MOVES * G) {
            continue;
        }
        let (sa, sb) = (p.ga[first], p.gb[first]);
        let ra = find(&mut root, if sa == NONE { nf } else { sa as usize });
        let rb = find(&mut root, if sb == NONE { nf } else { sb as usize });
        if ra != rb {
            root[ra] = rb;
        }
    }
    let still = find(&mut root, nf);
    let mut wanted = vec![false; nf + 1];
    for &k in go {
        let r = find(&mut root, k);
        wanted[r] = true;
    }
    wanted[still] = false;
    let mut out: Vec<usize> = vec![];
    for k in 0..nf {
        if !p.live[k] || h.of_slot[k] >= nb {
            continue;
        }
        let r = find(&mut root, k);
        if wanted[r] || go.contains(&k) {
            out.push(k);
        }
    }
    out
}

/// Shows one asking's first answer at the blocks named: how fast each moves, and at each of its joints whether the faces
/// part and what the joint passes on.
#[allow(clippy::too_many_arguments)]
fn show(h: &House, lin: &mut Linear, standing: &[bool], dry: &[bool], loads: &[Load], squeeze: bool, start: Option<&Last>, wanted: &[usize], label: &str, tick: i64, out: &mut String) {
    let p = Problem::new(h, standing, dry, loads, squeeze);
    let x0 = start.map(|l| l.onto(&p));
    let mut ns = 0u64;
    let s = settle(h, &p, lin, x0.as_deref(), x0.is_none(), &mut ns);
    let size = p.size(h, &s.solved.a);
    let mut v = vec![0.0; p.lb.len()];
    p.spread(&s.solved.a, &mut v);
    let nb = h.kg.len();
    let fast: Vec<usize> = (0..p.nf).filter(|&k| p.live[k] && size[k] > SURELY * G).collect();
    let whole: Vec<usize> = if fast.is_empty() { vec![] } else { bodies_of(h, &p, &s.solved.a, &fast, nb) };
    let moving: Vec<usize> = (0..p.nf).filter(|&k| p.live[k] && size[k] > MOVES * G).collect();
    let weigh = |slots: &[usize]| slots.iter().map(|&k| h.kg[h.of_slot[k]]).sum::<f64>() / 1e3;
    let fastest = (0..p.nf).filter(|&k| p.live[k]).map(|k| size[k]).fold(0.0, f64::max) / G;
    let _ = writeln!(
        out,
        "SHOW\t{label}\t{tick}\tpath {}\tended {}\tfastest {:.3} g\tover the line {} blocks, {:.2} t\twith all that moves as one with them {} blocks, {:.2} t\tmoving at all {} blocks, {:.2} t",
        s.path as usize,
        s.solved.done,
        fastest,
        fast.len(),
        weigh(&fast),
        whole.len(),
        weigh(&whole),
        moving.len(),
        weigh(&moving)
    );
    for &c in wanted {
        let k = h.slot[c];
        if k == NONE || !p.live[k as usize] {
            let _ = writeln!(out, "BLOCK\t{c}\tnot in the question");
            continue;
        }
        let k = k as usize;
        let acc = &s.solved.a[6 * k..6 * k + 6];
        let centre = (acc[0] * acc[0] + acc[1] * acc[1] + acc[2] * acc[2]).sqrt();
        let rim = (acc[3] * acc[3] + acc[4] * acc[4] + acc[5] * acc[5]).sqrt() * h.radius[c];
        let _ = writeln!(
            out,
            "BLOCK\t{c}\t{:.0} kg\tmoves {:.4} g: its centre {:.4} g, its rim by turning {:.4} g\t{}",
            h.kg[c],
            size[k] / G,
            centre / G,
            rim / G,
            if whole.contains(&k) { "moves as one with a block over the line" } else { "apart from every block over the line" }
        );
        for (j, jt) in h.joints.iter().enumerate() {
            if jt.a != c && jt.b != Some(c) {
                continue;
            }
            let other: i64 = if jt.a == c { jt.b.map_or(-1, |b| b as i64) } else { jt.a as i64 };
            let n = p.many[j] as usize;
            if n == 0 {
                let _ = writeln!(out, "JOINT\t{j}\tto {other}\tnot in the question");
                continue;
            }
            let first = p.first[j] as usize;
            let mut parting = 0.0f64;
            let mut press = 0.0f64;
            let mut tight = 0usize;
            let mut f = [0.0f64; 3];
            for i in first..first + n {
                let x = s.solved.x[i];
                parting = parting.max(v[i].abs());
                if p.kind[i] == PUSH || p.kind[i] == DRY {
                    press += x;
                }
                let w = if jt.a == c { &p.wa[i] } else { &p.wb[i] };
                for q in 0..3 {
                    f[q] += x * w[q];
                }
                if p.kind[i] != DRY && p.lb[i] < 0.0 && (x - p.lb[i]).min(p.ub[i] - x) <= 1e-6 * (1.0 + x.abs()) {
                    tight += 1;
                }
            }
            let moves = if other >= 0 && h.slot[other as usize] != NONE { size[h.slot[other as usize] as usize] / G } else { 0.0 };
            let pull: f64 = if jt.whole { jt.pull[0].iter().sum() } else { 0.0 };
            let slide: f64 = if jt.whole { jt.slide[0] * 2.613 } else { 0.0 };
            let _ = writeln!(
                out,
                "JOINT\t{j}\tto {other}\t{}\tnormal {:.1} {:.1} {:.1}\tthe other moves {:.4} g\tthe faces part at {:.5} g\tpress {:.0} N (it bears a pull of {:.0} N, a slide of {:.0} N)\ton the block {:.0} {:.0} {:.0} N\tforces at a bound {tight} of {n}",
                if p.dry[j] { "dry" } else { "whole" },
                jt.n[0],
                jt.n[1],
                jt.n[2],
                moves,
                parting / G,
                press,
                -pull,
                slide,
                f[0],
                f[1],
                f[2]
            );
        }
    }
}

/// A loose piece beside the building at one tick.
struct Piece {
    id: usize,
    kg: f64,
    com: [f64; 3],
    /// About its centre, taken the same in every direction (kg m²).
    inertia: f64,
    radius: f64,
    asleep: bool,
}

/// One point where piece `a` touches: what no law moves (`to` 0), block `b` of the building (1) or piece `b` (2); `n`
/// is the way the point may push the piece.
struct Touch {
    a: usize,
    to: u8,
    b: usize,
    at: [f64; 3],
    n: [f64; 3],
    mu: f64,
}

struct Scene {
    t: i64,
    state: Option<(Vec<bool>, Vec<bool>)>,
    pieces: Vec<Piece>,
    touches: Vec<Touch>,
    /// What the belts press on standing blocks with, by block.
    belts: Vec<Load>,
}

fn read_scenes(path: &str, nb: usize, nj: usize) -> Vec<Scene> {
    let mut r = Numbers::read(path);
    let n = r.u();
    let mut scenes = Vec::with_capacity(n);
    for _ in 0..n {
        let t = r.i();
        let mut state = None;
        if r.u() == 1 {
            let (mut gone, mut dry) = (vec![false; nb], vec![false; nj]);
            for c in r.list() {
                gone[c] = true;
            }
            for j in r.list() {
                dry[j] = true;
            }
            state = Some((gone, dry));
        }
        let np = r.u();
        let mut pieces = Vec::with_capacity(np);
        for _ in 0..np {
            let id = r.u();
            let kg = r.f();
            let com = r.p();
            let inertia = r.f();
            let radius = r.f();
            let asleep = r.u() == 1;
            pieces.push(Piece { id, kg, com, inertia, radius, asleep });
        }
        let nc = r.u();
        let mut touches = Vec::with_capacity(nc);
        for _ in 0..nc {
            let a = r.u();
            let to = r.u() as u8;
            let b = r.u();
            let at = r.p();
            let n = r.p();
            let mu = r.f();
            assert!(a < np && (to != 2 || b < np) && (to != 1 || b < nb), "{path}: a touch names what is not there");
            touches.push(Touch { a, to, b, at, n, mu });
        }
        let nl = r.u();
        let mut belts = Vec::with_capacity(nl);
        for _ in 0..nl {
            let block = r.u();
            let wrench = [r.f(), r.f(), r.f(), r.f(), r.f(), r.f()];
            belts.push(Load { block, class: 5, wrench });
        }
        scenes.push(Scene { t, state, pieces, touches, belts });
    }
    assert_eq!(r.at, r.v.len(), "{path}: numbers left over");
    scenes
}

fn tangents(n: [f64; 3]) -> ([f64; 3], [f64; 3]) {
    let e = if n[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
    let mut u = cross(n, e);
    let l = (u[0] * u[0] + u[1] * u[1] + u[2] * u[2]).sqrt();
    for x in u.iter_mut() {
        *x /= l;
    }
    (u, cross(n, u))
}


/// The building's blocks and a tick's pieces as one house, each touch a dry face of one corner. `held`: every block of
/// the building is held still and only the touches are joints, so joint `k` is touch `k`. `order`: the building's own
/// order of elimination, which the pieces follow. `slick`: a touch passes no friction.
fn lot(bodies: &[Body], joints: &[Joint], scene: &Scene, held: bool, order: Option<&[usize]>, slick: bool) -> House {
    let nb = bodies.len();
    let mut all: Vec<Body> = Vec::with_capacity(nb + scene.pieces.len());
    for b in bodies {
        all.push(Body { fixed: held || b.fixed, kg: b.kg, com: b.com, inertia: b.inertia, radius: b.radius });
    }
    for p in &scene.pieces {
        all.push(Body { fixed: false, kg: p.kg, com: p.com, inertia: [p.inertia, 0.0, 0.0, 0.0, p.inertia, 0.0, 0.0, 0.0, p.inertia], radius: p.radius });
    }
    let mut js: Vec<Joint> = if held { vec![] } else { joints.to_vec() };
    for t in &scene.touches {
        let b = match t.to {
            0 => None,
            1 => Some(t.b),
            _ => Some(nb + t.b),
        };
        let (u, v) = tangents(t.n);
        js.push(Joint { a: nb + t.a, b, whole: false, n: t.n, u, v, mu: if slick { 0.0 } else { t.mu }, corners: vec![t.at], centre: [0.0; 3], points: vec![], pull: vec![], slide: vec![], twist: vec![] });
    }
    House::build_ordered(&all, js, order)
}

static LINE: std::sync::OnceLock<f64> = std::sync::OnceLock::new();
/// Whether a touch of one corner that passes no motion joins two moving bodies into one.
static JOIN: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

/// The motion that counts as none (m/s²): MOVES of g, unless the run names another.
fn line() -> f64 {
    *LINE.get().unwrap_or(&MOVES) * G
}

/// An answer whose slow motions can be read: where the interior point's was taken as it stood, Newton finishes it.
/// Returns it, whether it is finished, and the factors it took.
fn answer(h: &House, p: &Problem, lin: &mut Linear, x0: Option<&[f64]>, cold: bool, ns: &mut u64) -> (Solved, bool, usize) {
    let s = settle(h, p, lin, x0, cold, ns);
    let steps = s.newton + s.factors;
    if !matches!(s.path, Path::Moves) {
        let done = s.solved.done;
        return (s.solved, done, steps);
    }
    let mut more = 0;
    let fine = newton(h, p, lin, Some(&s.solved.x[..]), 1.0, 100, FINISH, &mut more, ns);
    if fine.done {
        (fine, true, steps + more)
    } else {
        (s.solved, false, steps + more)
    }
}

/// One answer read as bodies. A joint whose faces neither part nor slide passes no motion: a bond or a face of three
/// corners then locks its two blocks into one body, and what is locked to the ground is held, whatever its own number
/// says. A touch of one corner that passes no motion joins two bodies that both move (a piece riding on a block), never
/// a body to the ground: a piece may turn about such a point.
struct Moving {
    /// By slot: a bound on its acceleration (m/s²).
    size: Vec<f64>,
    /// By slot: its body, or usize::MAX where it is held.
    of: Vec<usize>,
    /// By body: its fastest member's size, and whether it waits: something it touches moves faster, or the answer is
    /// unfinished and the body is slower than the solver's own error can make.
    speed: Vec<f64>,
    outrun: Vec<bool>,
}

fn moving(h: &House, p: &Problem, a: &[f64], finished: bool) -> Moving {
    fn find(root: &mut [usize], mut k: usize) -> usize {
        while root[k] != k {
            root[k] = root[root[k]];
            k = root[k];
        }
        k
    }
    let nf = p.nf;
    let size = p.size(h, a);
    let mut v = vec![0.0; p.lb.len()];
    p.spread(a, &mut v);
    // Slot nf: the ground and what no law moves.
    let mut root: Vec<usize> = (0..=nf).collect();
    let mut ends: Vec<(usize, usize, bool, bool)> = vec![];
    for j in 0..p.first.len() {
        let n = p.many[j] as usize;
        if n == 0 {
            continue;
        }
        let first = p.first[j] as usize;
        let jt = &h.joints[j];
        let c = jt.centre;
        let reach = jt.points.iter().map(|q| ((q[0] - c[0]).powi(2) + (q[1] - c[1]).powi(2) + (q[2] - c[2]).powi(2)).sqrt()).fold(0.0, f64::max);
        let still = (first..first + n).all(|i| v[i].abs() * if p.kind[i] == TWIST { reach } else { 1.0 } <= line());
        let (sa, sb) = (p.ga[first], p.gb[first]);
        let (sa, sb) = (if sa == NONE { nf } else { sa as usize }, if sb == NONE { nf } else { sb as usize });
        ends.push((sa, sb, still, jt.whole || jt.corners.len() >= 3));
    }
    for &(sa, sb, still, lock) in &ends {
        if still && lock {
            let (ra, rb) = (find(&mut root, sa), find(&mut root, sb));
            if ra != rb {
                root[ra] = rb;
            }
        }
    }
    for &(sa, sb, still, lock) in &ends {
        if still && !lock && *JOIN.get().unwrap_or(&true) {
            let (ra, rb, rg) = (find(&mut root, sa), find(&mut root, sb), find(&mut root, nf));
            if ra != rb && ra != rg && rb != rg {
                root[ra] = rb;
            }
        }
    }
    let ground = find(&mut root, nf);
    let mut of = vec![usize::MAX; nf];
    let mut id = vec![usize::MAX; nf + 1];
    let mut speed: Vec<f64> = vec![];
    for k in 0..nf {
        if !p.live[k] {
            continue;
        }
        let r = find(&mut root, k);
        if r == ground {
            continue;
        }
        if id[r] == usize::MAX {
            id[r] = speed.len();
            speed.push(0.0);
        }
        of[k] = id[r];
        speed[id[r]] = speed[id[r]].max(size[k]);
    }
    let mut outrun = vec![false; speed.len()];
    for &(sa, sb, _, _) in &ends {
        if sa == nf || sb == nf {
            continue;
        }
        let (x, y) = (of[sa], of[sb]);
        if x == usize::MAX || y == usize::MAX || x == y {
            continue;
        }
        if speed[y] > speed[x] + line() {
            outrun[x] = true;
        }
        if speed[x] > speed[y] + line() {
            outrun[y] = true;
        }
    }
    for b in 0..speed.len() {
        if !finished && speed[b] <= SURELY * G {
            outrun[b] = true;
        }
    }
    // A body none of whose members moves is held.
    for k in 0..nf {
        if of[k] != usize::MAX && speed[of[k]] <= line() {
            of[k] = usize::MAX;
        }
    }
    Moving { size, of, speed, outrun }
}

/// Which pieces their faces can hold while every standing block is held still: the pieces that may be at rest. `left`:
/// pieces already found to move. Returns them by piece, and the ms it took.
fn resting(bodies: &[Body], scene: &Scene, standing: &[bool], left: &[bool], slick: bool) -> (Vec<bool>, f64) {
    let t0 = Instant::now();
    let (nb, np) = (bodies.len(), scene.pieces.len());
    let mut rest = vec![false; np];
    if np == 0 || scene.touches.is_empty() {
        return (rest, 0.0);
    }
    let h = lot(bodies, &[], scene, true, None, slick);
    let mut lin = Linear::new(&h, 0, Kind::Wide);
    let mut stand: Vec<bool> = standing.to_vec();
    stand.resize(nb + np, false);
    for t in &scene.touches {
        stand[nb + t.a] = !left[t.a];
        if t.to == 2 {
            stand[nb + t.b] = !left[t.b];
        }
    }
    let dry = vec![false; h.joints.len()];
    let mut ns = 0u64;
    for _ in 0..2000 {
        if !(0..np).any(|k| stand[nb + k]) {
            break;
        }
        let p = Problem::new(&h, &stand, &dry, &[], false);
        let (solved, finished, _) = answer(&h, &p, &mut lin, None, true, &mut ns);
        let m = moving(&h, &p, &solved.a, finished);
        let go: Vec<usize> = (0..p.nf).filter(|&k| m.of[k] != usize::MAX && !m.outrun[m.of[k]]).collect();
        if go.is_empty() {
            break;
        }
        for k in go {
            stand[h.of_slot[k]] = false;
        }
    }
    for k in 0..np {
        rest[k] = stand[nb + k];
    }
    (rest, t0.elapsed().as_secs_f64() * 1e3)
}

/// The pieces at rest whose heap touches a standing free block of the building: those the question is asked with.
fn reach(scene: &Scene, rest: &[bool], standing: &[bool], bodies: &[Body]) -> Vec<bool> {
    let mut on = vec![false; scene.pieces.len()];
    for t in &scene.touches {
        if rest[t.a] && t.to == 1 && standing[t.b] && !bodies[t.b].fixed {
            on[t.a] = true;
        }
    }
    loop {
        let mut grew = false;
        for t in &scene.touches {
            if t.to == 2 && rest[t.a] && rest[t.b] && on[t.a] != on[t.b] {
                on[t.a] = true;
                on[t.b] = true;
                grew = true;
            }
        }
        if !grew {
            break;
        }
    }
    on
}

#[derive(Clone, Copy, PartialEq)]
enum Rule {
    /// A body goes when nothing it touches moves faster, a loose piece like a block.
    Fastest,
    /// While a loose piece moves, the pieces that move go and no block does.
    PiecesFirst,
    /// The first probe's: blocks over SURELY, or else every block over MOVES, block by block.
    Old,
}

struct Heard {
    named: Vec<usize>,
    first: Option<Last>,
    rounds: usize,
    steps: usize,
    open: usize,
    /// The first answer: its fastest block (of g), and the blocks that moved in it (count, tons).
    fastest: f64,
    moved: (usize, f64),
    /// ms: finding the pieces that may rest; building the question with them; answering it.
    ms: [f64; 3],
    /// The most pieces that may rest, pieces in the question, forces in the question.
    most: [usize; 3],
    /// Tons of blocks let go in a body that a piece moved as one with; pieces that left the question.
    rode: f64,
    left: usize,
    /// Rounds whose answer Newton did not finish.
    rough: usize,
    log: Vec<String>,
}

/// One asking of a scene: which pieces may rest given what stands; whether what stands can hold itself and them; of what
/// moves, the bodies nothing outruns go (a block is let go, a piece leaves the question), and all is asked again until
/// nothing moves.
#[allow(clippy::too_many_arguments)]
fn ask_scene(base: &House, lin0: &mut Linear, bodies: &[Body], joints: &[Joint], scene: &Scene, standing: &[bool], dry: &[bool], pieces: bool, slick: bool, rule: Rule, start: Option<&Last>) -> Heard {
    let (nb, nj, np) = (bodies.len(), joints.len(), scene.pieces.len());
    let mut standing = standing.to_vec();
    let mut left = vec![false; np];
    let mut out = Heard { named: vec![], first: None, rounds: 0, steps: 0, open: 0, fastest: 0.0, moved: (0, 0.0), ms: [0.0; 3], most: [0; 3], rode: 0.0, left: 0, rough: 0, log: vec![] };
    let mut last: Option<Last> = None;
    let mut built: Option<(House, Linear)> = None;
    let mut ns = 0u64;
    loop {
        let (rest, ms): (Vec<bool>, f64) = if pieces { resting(bodies, scene, &standing, &left, slick) } else { (vec![false; np], 0.0) };
        out.ms[0] += ms;
        let on = reach(scene, &rest, &standing, bodies);
        let n_on = on.iter().filter(|&&r| r).count();
        out.most[0] = out.most[0].max(rest.iter().filter(|&&r| r).count());
        out.most[1] = out.most[1].max(n_on);
        let with = n_on > 0;
        let t1 = Instant::now();
        if with && built.is_none() {
            let h = lot(bodies, joints, scene, false, Some(&base.orders[0][..]), slick);
            let l = Linear::new(&h, 0, Kind::Wide);
            built = Some((h, l));
        }
        out.ms[1] += t1.elapsed().as_secs_f64() * 1e3;
        let t2 = Instant::now();
        let (h, lin): (&House, &mut Linear) = if with {
            let (h, l) = built.as_mut().expect("the question with its pieces was built");
            (&*h, l)
        } else {
            (base, &mut *lin0)
        };
        let mut stand = standing.clone();
        stand.resize(h.kg.len(), false);
        if with {
            for k in 0..np {
                stand[nb + k] = on[k];
            }
        }
        let mut dry_all = dry.to_vec();
        dry_all.resize(h.joints.len(), false);
        let p = Problem::new(h, &stand, &dry_all, &[], false);
        let x0 = last.as_ref().or(start).map(|l| l.onto_base(&p, nj));
        let (solved, finished, took) = if rule == Rule::Old {
            let s = settle(h, &p, lin, x0.as_deref(), x0.is_none(), &mut ns);
            let done = s.solved.done;
            (s.solved, done, s.newton + s.factors)
        } else {
            answer(h, &p, lin, x0.as_deref(), x0.is_none(), &mut ns)
        };
        let s = Settled { solved, path: Path::Last, newton: took, factors: 0, ip: None };
        out.rounds += 1;
        out.steps += took;
        out.open += !s.solved.done as usize;
        out.rough += !finished as usize;
        out.most[2] = out.most[2].max(p.lb.len());
        let m = moving(h, &p, &s.solved.a, finished || rule == Rule::Old);
        let is_piece = |k: usize| h.of_slot[k] >= nb;
        let free = |k: usize| m.of[k] != usize::MAX && !m.outrun[m.of[k]];
        let mut flag = vec![false; p.nf];
        match rule {
            Rule::Fastest => {
                for k in 0..p.nf {
                    flag[k] = free(k);
                }
            }
            Rule::PiecesFirst => {
                // A piece is seen to move in a finished answer, or faster than an unfinished one's own error.
                let seen = |k: usize| m.of[k] != usize::MAX && is_piece(k) && (finished || m.speed[m.of[k]] > SURELY * G);
                let a_piece_moves = (0..p.nf).any(|k| seen(k));
                for k in 0..p.nf {
                    flag[k] = if a_piece_moves { seen(k) } else { free(k) };
                }
            }
            Rule::Old => {
                let over = |least: f64| (0..p.nf).filter(|&k| p.live[k] && !is_piece(k) && m.size[k] > least * G).collect::<Vec<usize>>();
                let mut named = over(SURELY);
                if named.is_empty() {
                    named = over(MOVES);
                }
                for k in named {
                    flag[k] = true;
                }
            }
        }
        let goes = |k: usize| flag[k];
        let go: Vec<usize> = (0..p.nf).filter(|&k| goes(k)).collect();
        out.ms[2] += t2.elapsed().as_secs_f64() * 1e3;

        // What this round saw, for the reader.
        let g = |x: f64| x / G;
        let (mut mb, mut mbt, mut mp, mut mpk, mut fb, mut fp) = (0usize, 0.0f64, 0usize, 0.0f64, 0.0f64, 0.0f64);
        let (mut gb, mut gbt, mut gbl, mut gbh, mut gp, mut gpk, mut gpl, mut gph) = (0usize, 0.0f64, f64::INFINITY, 0.0f64, 0usize, 0.0f64, f64::INFINITY, 0.0f64);
        let (mut wb, mut wbt, mut wbf) = (0usize, 0.0f64, 0.0f64);
        let mut net = [0.0f64; 3];
        let mut has_piece = vec![false; m.speed.len()];
        for k in 0..p.nf {
            if m.of[k] != usize::MAX && is_piece(k) {
                has_piece[m.of[k]] = true;
            }
        }
        let mut rode = 0.0f64;
        for k in 0..p.nf {
            if m.of[k] == usize::MAX && !flag[k] {
                continue;
            }
            let (c, sz) = (h.of_slot[k], m.size[k]);
            if is_piece(k) {
                mp += 1;
                mpk += h.kg[c];
                fp = fp.max(sz);
                if goes(k) {
                    gp += 1;
                    gpk += h.kg[c];
                    gpl = gpl.min(sz);
                    gph = gph.max(sz);
                }
            } else {
                mb += 1;
                mbt += h.kg[c] / 1e3;
                fb = fb.max(sz);
                if goes(k) {
                    gb += 1;
                    gbt += h.kg[c] / 1e3;
                    gbl = gbl.min(sz);
                    gbh = gbh.max(sz);
                    for i in 0..3 {
                        net[i] += h.kg[c] * s.solved.a[6 * k + i] / 1e3;
                    }
                    if m.of[k] != usize::MAX && has_piece[m.of[k]] {
                        rode += h.kg[c] / 1e3;
                    }
                } else {
                    wb += 1;
                    wbt += h.kg[c] / 1e3;
                    wbf = wbf.max(sz);
                }
            }
        }
        out.rode += rode;
        if out.rounds == 1 {
            out.fastest = g(fb);
            out.moved = (mb, mbt);
            if with {
                for k in 0..np {
                    if !on[k] {
                        continue;
                    }
                    let slot = h.slot[nb + k] as usize;
                    let (mut fixed, mut others, mut blocks): (usize, usize, Vec<usize>) = (0, 0, vec![]);
                    for t in &scene.touches {
                        if t.a == k {
                            match t.to {
                                0 => fixed += 1,
                                1 => {
                                    if standing[t.b] {
                                        blocks.push(t.b)
                                    }
                                }
                                _ => others += 1,
                            }
                        } else if t.to == 2 && t.b == k {
                            others += 1;
                        }
                    }
                    blocks.sort_unstable();
                    blocks.dedup();
                    let body = if m.of[slot] == usize::MAX { "held".to_string() } else { format!("body {}{}", m.of[slot], if m.outrun[m.of[slot]] { " outrun" } else { "" }) };
                    out.log.push(format!("PIECE\t{}\t{:.0} kg\tmoves {:.4} g\t{}\ttouches what no law moves at {} points, pieces at {}, blocks {}", scene.pieces[k].id, h.kg[nb + k], g(m.size[slot]), body, fixed, others, names(&blocks)));
                }
            }
        }
        let span = |n: usize, lo: f64, hi: f64| if n == 0 { "-".to_string() } else { format!("{:.4} to {:.4} g", g(lo), g(hi)) };
        out.log.push(format!(
            "ROUND\t{}{}\tmoving: {} bodies; {} blocks {:.2} t, fastest {:.4} g; {} pieces {:.0} kg, fastest {:.4} g\twent: {} blocks {:.2} t at {} ({:.2} t with a piece as one), force on them {:.1} {:.1} {:.1} kN; {} pieces {:.0} kg at {}\twaited: {} blocks {:.2} t, fastest {:.4} g",
            out.rounds,
            if finished { "" } else { " (the answer unfinished)" },
            m.speed.iter().filter(|&&x| x > line()).count(),
            mb,
            mbt,
            g(fb),
            mp,
            mpk,
            g(fp),
            gb,
            gbt,
            span(gb, gbl, gbh),
            rode,
            net[0],
            net[1],
            net[2],
            gp,
            gpk,
            span(gp, gpl, gph),
            wb,
            wbt,
            g(wbf)
        ));

        if out.first.is_none() {
            out.first = Some(Last::of(&p, &s.solved.x));
        }
        last = Some(Last::of(&p, &s.solved.x));
        if go.is_empty() {
            break;
        }
        for &k in &go {
            let c = h.of_slot[k];
            if c < nb {
                standing[c] = false;
                out.named.push(c);
            } else {
                left[c - nb] = true;
                out.left += 1;
            }
        }
        if out.rounds >= 2000 || !(0..nb).any(|c| standing[c] && !bodies[c].fixed) {
            break;
        }
    }
    out.named.sort_unstable();
    out
}

/// Walks a drive's scenes, letting go of what must move and never taking it back. A scene is asked when the building's
/// state changed, when what may rest on it touches other blocks than at the last asking, and every eighth tick while a
/// piece that may rest on it is awake.
#[allow(clippy::too_many_arguments)]
fn scenes(base: &House, bodies: &[Body], joints: &[Joint], all: &[Scene], pieces: bool, slick: bool, rule: Rule, label: &str, out: &mut String) {
    let (nb, nj) = (bodies.len(), joints.len());
    let mut lin0 = Linear::new(base, 0, Kind::Wide);
    let mut near: Vec<Vec<usize>> = vec![vec![]; nb];
    for jt in joints {
        if let Some(b) = jt.b {
            near[jt.a].push(b);
            near[b].push(jt.a);
        }
    }
    let (mut gone, mut dry, mut down) = (vec![false; nb], vec![false; nj], vec![false; nb]);
    let mut last: Option<Last> = None;
    let mut sign: Vec<(usize, usize)> = vec![];
    let mut asked_at = i64::MIN / 2;
    let mut recent: Vec<Vec<usize>> = vec![];
    let (mut ms, mut ms_rest, mut ms_set, mut ms_ask): (Vec<f64>, Vec<f64>, Vec<f64>, Vec<f64>) = (vec![], vec![], vec![], vec![]);
    let (mut asked, mut open, mut steps, mut rounds, mut odd_all, mut spared, mut left) = (0usize, 0usize, 0usize, 0usize, 0usize, 0usize, 0usize);
    let (mut rode, mut spared_t) = (0.0f64, 0.0f64);
    let mut rough = 0usize;
    let mut all_rounds: Vec<f64> = vec![];
    let mut most = [0usize; 3];
    for scene in all {
        let changed = scene.state.is_some();
        if let Some((g, d)) = &scene.state {
            gone.clone_from(g);
            dry.clone_from(d);
        }
        let standing: Vec<bool> = (0..nb).map(|c| !gone[c] && !down[c]).collect();
        let mut now: Vec<(usize, usize)> = vec![];
        let mut awake = false;
        if pieces {
            let (rest, _) = resting(bodies, scene, &standing, &vec![false; scene.pieces.len()], slick);
            let on = reach(scene, &rest, &standing, bodies);
            for t in &scene.touches {
                if on[t.a] && t.to == 1 && standing[t.b] {
                    now.push((scene.pieces[t.a].id, t.b));
                }
            }
            awake = (0..on.len()).any(|k| on[k] && !scene.pieces[k].asleep);
        }
        now.sort_unstable();
        now.dedup();
        if !(changed || now != sign || (awake && scene.t - asked_at >= 8)) {
            continue;
        }
        sign.clone_from(&now);
        asked_at = scene.t;
        let a = ask_scene(base, &mut lin0, bodies, joints, scene, &standing, &dry, pieces, slick, rule, last.as_ref());
        asked += 1;
        ms.push(a.ms[0] + a.ms[1] + a.ms[2]);
        ms_rest.push(a.ms[0]);
        ms_set.push(a.ms[1]);
        ms_ask.push(a.ms[2]);
        all_rounds.push(a.rounds as f64);
        steps = steps.max(a.steps);
        rounds = rounds.max(a.rounds);
        open += (a.open > 0) as usize;
        left += a.left;
        rode += a.rode;
        rough += a.rough;
        for k in 0..3 {
            most[k] = most[k].max(a.most[k]);
        }
        let mut touched: Vec<usize> = now.iter().map(|&(_, b)| b).collect();
        for r in &recent {
            touched.extend(r.iter().copied());
        }
        if a.moved.0 > 0 && a.named.is_empty() {
            spared += 1;
            spared_t = spared_t.max(a.moved.1);
        }
        if a.moved.0 > 0 || !a.named.is_empty() {
            let w = if pieces { ask_scene(base, &mut lin0, bodies, joints, scene, &standing, &dry, false, false, Rule::Fastest, None).named } else { a.named.clone() };
            // The blocks let go that nothing touched, that have no dry joint and whose neighbours were all there.
            let mut going = vec![false; nb];
            for &c in &a.named {
                going[c] = true;
            }
            let mut fresh = vec![false; nb];
            for (j, jt) in joints.iter().enumerate() {
                if dry[j] {
                    fresh[jt.a] = true;
                    if let Some(b) = jt.b {
                        fresh[b] = true;
                    }
                }
            }
            let mut seen = vec![false; nb];
            let mut odd: Vec<String> = vec![];
            for &c in &a.named {
                if seen[c] {
                    continue;
                }
                let (mut part, mut stack) = (vec![c], vec![c]);
                seen[c] = true;
                while let Some(x) = stack.pop() {
                    for &y in &near[x] {
                        if going[y] && !seen[y] {
                            seen[y] = true;
                            part.push(y);
                            stack.push(y);
                        }
                    }
                }
                let explained = part.iter().any(|&x| touched.contains(&x) || fresh[x] || near[x].iter().any(|&y| gone[y] || down[y]));
                if !explained {
                    odd.push(format!("{} blocks {:.2} t: {}", part.len(), tons(base, &part), names(&part)));
                }
            }
            odd_all += odd.len();
            let _ = writeln!(
                out,
                "GO\t{label}\t{}\t{:.3}\t{}\tby weight alone {:.3}\trounds {}\tfirst answer: {} blocks {:.2} t moving, fastest {:.4} g\tpieces that may rest {}, in the question {}, that left {}\twith a piece as one {:.2} t\tms {:.1} + {:.1} + {:.1}\tODD {}\t{}",
                scene.t,
                tons(base, &a.named),
                a.named.len(),
                tons(base, &w),
                a.rounds,
                a.moved.0,
                a.moved.1,
                a.fastest,
                a.most[0],
                a.most[1],
                a.left,
                a.rode,
                a.ms[0],
                a.ms[1],
                a.ms[2],
                if odd.is_empty() { "none".to_string() } else { odd.join("; ") },
                names(&a.named)
            );
            for line in &a.log {
                let _ = writeln!(out, "{line}\t@ {label} {}", scene.t);
            }
            for &c in &a.named {
                down[c] = true;
            }
        }
        recent.push(now.iter().map(|&(_, b)| b).collect());
        if recent.len() > 2 {
            recent.remove(0);
        }
        last = a.first;
    }
    let all_down: Vec<usize> = (0..nb).filter(|&c| down[c]).collect();
    let standing_t: f64 = (0..nb).filter(|&c| !bodies[c].fixed && !gone[c] && !down[c]).map(|c| bodies[c].kg).sum::<f64>() / 1e3;
    let gone_t: f64 = (0..nb).filter(|&c| !bodies[c].fixed && gone[c] && !down[c]).map(|c| bodies[c].kg).sum::<f64>() / 1e3;
    let three = |v: &mut Vec<f64>| (quantile(v, 0.5), quantile(v, 0.9), quantile(v, 1.0));
    let (t, r, s, k, n) = (three(&mut ms), three(&mut ms_rest), three(&mut ms_set), three(&mut ms_ask), three(&mut all_rounds));
    let _ = writeln!(
        out,
        "END\t{label}\tasked {asked}\tlet go {:.3} t in {} blocks ({:.2} t with a piece as one)\tthe drive's own laws took {:.2} t, {:.2} t stand\tspared {spared} askings whose first answer moved blocks, the most {:.2} t\tpieces that left {left}\tms half {:.1}, nine in ten {:.1}, most {:.1}\tof it at rest {:.1} {:.1} {:.1}, building {:.1} {:.1} {:.1}, the question {:.1} {:.1} {:.1}\trounds half {:.0}, nine in ten {:.0}, most {:.0}\tmost pieces that may rest {}, in the question {}, forces {}\tmost steps {steps}\tnot ended {open}\todd {odd_all}\trounds left unfinished {rough}",
        tons(base, &all_down),
        all_down.len(),
        rode,
        gone_t,
        standing_t,
        spared_t,
        t.0,
        t.1,
        t.2,
        r.0,
        r.1,
        r.2,
        s.0,
        s.1,
        s.2,
        k.0,
        k.1,
        k.2,
        n.0,
        n.1,
        n.2,
        most[0],
        most[1],
        most[2]
    );
    let _ = rounds;
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    assert!(args.len() >= 7, "ask <house> <scenes> <out> <name> scene <variant> | ask <house> <walk> <out> <name> show <least class> <squeeze 0 or 1> <tick> <blocks>");
    let name = &args[4];
    let mut out = String::new();
    match args[5].as_str() {
        "scene" => {
            let (bodies, mut joints) = read_parts(&args[1]);
            let v = args[6].as_str();
            // A: the weight of what stands, alone; what is locked together moves as one, and a body goes when nothing
            // it touches moves faster. O: the same loads under the first probe's rule. H, L: as A, with ten times and a
            // tenth of the motion that counts as none. F: as A, with the pieces that may rest as blocks of the question.
            // Q: as F, but while a piece moves only pieces go.
            let (pieces, slick, rule, least) = match v {
                "A" => (false, false, Rule::Fastest, MOVES),
                "O" => (false, false, Rule::Old, MOVES),
                "H" => (false, false, Rule::Fastest, 1e-3),
                "L" => (false, false, Rule::Fastest, 1e-5),
                "F" => (true, false, Rule::Fastest, MOVES),
                "Q" => (true, false, Rule::PiecesFirst, MOVES),
                // G: as F, but a piece is always a body of its own.
                "G" => (true, false, Rule::Fastest, MOVES),
                _ => panic!("no variant {v}"),
            };
            LINE.set(least).expect("the line is set once");
            JOIN.set(v != "G").expect("set once");
            let _ = &mut joints;
            let base = House::build(&bodies, joints.clone());
            let all = read_scenes(&args[2], bodies.len(), joints.len());
            scenes(&base, &bodies, &joints, &all, pieces, slick, rule, &format!("{name}\t{v}"), &mut out);
        }
        "show" => {
            assert!(args.len() >= 10, "show <least class> <squeeze 0 or 1> <tick> <blocks>");
            let h = House::read(&args[1]);
            let ticks = read_walk(&args[2], &h);
            let mut lin = Linear::new(&h, 0, Kind::Wide);
            let heard: usize = args[6].parse().expect("the least class heard");
            let squeeze = args[7] == "1";
            let at: i64 = args[8].parse().expect("a tick");
            let wanted: Vec<usize> = args[9..].iter().map(|b| b.parse().expect("a block")).collect();
            walk(&h, &mut lin, &ticks, heard, squeeze, false, Some((at, &wanted[..])), name, &mut out);
        }
        other => panic!("no mode {other}"),
    }
    std::fs::write(&args[3], out).unwrap_or_else(|e| panic!("{}: {e}", args[3]));
}
