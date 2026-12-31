//! A house's matrix as 6x6 blocks, one per free block of the house and one per joined pair, and its
//! Cholesky factor in a fixed order of elimination.
//!
//! The symbolic work is done once per house (`Frame::new`): which blocks the factor fills, where each
//! lies in one flat array, and the list of every block product a factor makes. A factor then replays
//! that list; nothing is searched while it runs.
//!
//! A block is stored by columns: entry (i, j) at `i + 6 * j`.

use std::collections::{BTreeSet, HashMap};

pub type B6<T> = [T; 36];

/// The two widths a factor is kept in.
pub trait Real:
    Copy
    + PartialOrd
    + std::ops::Add<Output = Self>
    + std::ops::Sub<Output = Self>
    + std::ops::Mul<Output = Self>
    + std::ops::Div<Output = Self>
{
    const ZERO: Self;
    const ONE: Self;
    fn of(x: f64) -> Self;
    fn wide(self) -> f64;
    fn root(self) -> Self;
}

impl Real for f64 {
    const ZERO: f64 = 0.0;
    const ONE: f64 = 1.0;
    fn of(x: f64) -> f64 {
        x
    }
    fn wide(self) -> f64 {
        self
    }
    fn root(self) -> f64 {
        self.sqrt()
    }
}

impl Real for f32 {
    const ZERO: f32 = 0.0;
    const ONE: f32 = 1.0;
    fn of(x: f64) -> f32 {
        x as f32
    }
    fn wide(self) -> f64 {
        self as f64
    }
    fn root(self) -> f32 {
        self.sqrt()
    }
}

pub struct Frame {
    /// Free blocks of the house.
    pub n: usize,
    /// Slot of a free block to its place in the order of elimination.
    pub place: Vec<usize>,
    /// Place to the index of its diagonal block; the blocks under it follow, in the order of `rows`.
    pub base: Vec<usize>,
    /// Place to the places of the blocks under its diagonal, rising.
    pub rows: Vec<Vec<usize>>,
    /// The target of every block product of a factor, in the order the factor makes them.
    pub updates: Vec<u32>,
    /// Blocks in all.
    pub count: usize,
    /// (row place, column place, index) of every block a joint fills.
    pub joined: Vec<(usize, usize, usize)>,
    index: HashMap<(usize, usize), usize>,
}

impl Frame {
    /// `order`: the slots in the order they are eliminated. `pairs`: the slots a joint joins.
    pub fn new(n: usize, order: &[usize], pairs: &[(usize, usize)]) -> Frame {
        assert_eq!(order.len(), n, "the order names every free block once");
        let mut place = vec![usize::MAX; n];
        for (k, &s) in order.iter().enumerate() {
            assert!(place[s] == usize::MAX, "the order names slot {s} twice");
            place[s] = k;
        }
        let mut under: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); n];
        let mut joints = BTreeSet::new();
        for &(p, q) in pairs {
            let (lo, hi) = (place[p].min(place[q]), place[p].max(place[q]));
            assert!(lo != hi, "a joint joins a block to itself");
            under[lo].insert(hi);
            joints.insert((lo, hi));
        }
        let mut rows = Vec::with_capacity(n);
        for j in 0..n {
            let r: Vec<usize> = under[j].iter().copied().collect();
            if let Some(&first) = r.first() {
                for &x in &r[1..] {
                    under[first].insert(x);
                }
            }
            rows.push(r);
        }
        let mut base = Vec::with_capacity(n + 1);
        let mut index = HashMap::new();
        let mut count = 0;
        for j in 0..n {
            base.push(count);
            for (t, &r) in rows[j].iter().enumerate() {
                index.insert((j, r), count + 1 + t);
            }
            count += 1 + rows[j].len();
        }
        base.push(count);
        let mut updates = Vec::new();
        for j in 0..n {
            let r = &rows[j];
            for t in 0..r.len() {
                for s in t..r.len() {
                    let at = if s == t { base[r[t]] } else { index[&(r[t], r[s])] };
                    updates.push(at as u32);
                }
            }
        }
        let joined = joints.iter().map(|&(lo, hi)| (hi, lo, index[&(lo, hi)])).collect();
        Frame { n, place, base, rows, updates, count, joined, index }
    }

    /// The block that couples slots `p` and `q`, and whether `p` is its row.
    pub fn between(&self, p: usize, q: usize) -> (usize, bool) {
        let (a, b) = (self.place[p], self.place[q]);
        if a > b {
            (self.index[&(b, a)], true)
        } else {
            (self.index[&(a, b)], false)
        }
    }

    pub fn diagonal(&self, slot: usize) -> usize {
        self.base[self.place[slot]]
    }

    /// Blocks under the diagonal, and the multiply-adds of one factor (a block product counted as 216).
    pub fn work(&self) -> (usize, usize) {
        let under = self.count - self.n;
        (under, 36 * self.n + 108 * under + 216 * self.updates.len())
    }
}

fn cholesky<T: Real>(a: &mut B6<T>) -> bool {
    for j in 0..6 {
        let mut d = a[j + 6 * j];
        for p in 0..j {
            d = d - a[j + 6 * p] * a[j + 6 * p];
        }
        if !(d > T::ZERO) {
            return false;
        }
        let d = d.root();
        a[j + 6 * j] = d;
        for i in j + 1..6 {
            let mut s = a[i + 6 * j];
            for p in 0..j {
                s = s - a[i + 6 * p] * a[j + 6 * p];
            }
            a[i + 6 * j] = s / d;
        }
    }
    true
}

/// x ← x L⁻ᵀ, L the lower triangle of `l`.
#[inline(always)]
fn right_solve<T: Real>(x: &mut B6<T>, l: &B6<T>) {
    for k in 0..6 {
        for p in 0..k {
            let f = l[k + 6 * p];
            for i in 0..6 {
                x[i + 6 * k] = x[i + 6 * k] - x[i + 6 * p] * f;
            }
        }
        let inv = T::ONE / l[k + 6 * k];
        for i in 0..6 {
            x[i + 6 * k] = x[i + 6 * k] * inv;
        }
    }
}

/// c ← c − a bᵀ
#[inline(always)]
fn take<T: Real>(c: &mut B6<T>, a: &B6<T>, b: &B6<T>) {
    for j in 0..6 {
        for k in 0..6 {
            let f = b[j + 6 * k];
            for i in 0..6 {
                c[i + 6 * j] = c[i + 6 * j] - a[i + 6 * k] * f;
            }
        }
    }
}

/// The factor of `a` into `l`; false where a pivot is not positive at this width.
pub fn factor<T: Real>(fr: &Frame, a: &[B6<f64>], l: &mut [B6<T>]) -> bool {
    for (to, from) in l.iter_mut().zip(a) {
        for k in 0..36 {
            to[k] = T::of(from[k]);
        }
    }
    let mut u = 0;
    for j in 0..fr.n {
        let (start, end) = (fr.base[j], fr.base[j + 1]);
        let (done, rest) = l.split_at_mut(end);
        let (diagonal, under) = done[start..].split_first_mut().expect("a column has its diagonal block");
        if !cholesky(diagonal) {
            return false;
        }
        for x in under.iter_mut() {
            right_solve(x, diagonal);
        }
        for t in 0..under.len() {
            for s in t..under.len() {
                let at = fr.updates[u] as usize - end;
                u += 1;
                take(&mut rest[at], &under[s], &under[t]);
            }
        }
    }
    true
}

/// x ← (L Lᵀ)⁻¹ x, `x` by place.
pub fn solve<T: Real>(fr: &Frame, l: &[B6<T>], x: &mut [T]) {
    for j in 0..fr.n {
        let start = fr.base[j];
        let d = &l[start];
        let mut y = [T::ZERO; 6];
        for k in 0..6 {
            let mut s = x[6 * j + k];
            for p in 0..k {
                s = s - d[k + 6 * p] * y[p];
            }
            y[k] = s / d[k + 6 * k];
        }
        x[6 * j..6 * j + 6].copy_from_slice(&y);
        for (t, &r) in fr.rows[j].iter().enumerate() {
            let m = &l[start + 1 + t];
            for k in 0..6 {
                let f = y[k];
                for i in 0..6 {
                    x[6 * r + i] = x[6 * r + i] - m[i + 6 * k] * f;
                }
            }
        }
    }
    for j in (0..fr.n).rev() {
        let start = fr.base[j];
        let mut y = [T::ZERO; 6];
        y.copy_from_slice(&x[6 * j..6 * j + 6]);
        for (t, &r) in fr.rows[j].iter().enumerate() {
            let m = &l[start + 1 + t];
            for k in 0..6 {
                let mut s = y[k];
                for i in 0..6 {
                    s = s - m[i + 6 * k] * x[6 * r + i];
                }
                y[k] = s;
            }
        }
        let d = &l[start];
        for k in (0..6).rev() {
            let mut s = y[k];
            for p in k + 1..6 {
                s = s - d[p + 6 * k] * y[p];
            }
            y[k] = s / d[k + 6 * k];
        }
        x[6 * j..6 * j + 6].copy_from_slice(&y);
    }
}

/// y ← A x, both by place; `a` holds the diagonal blocks whole and the blocks under them.
pub fn times(fr: &Frame, a: &[B6<f64>], x: &[f64], y: &mut [f64]) {
    for j in 0..fr.n {
        let d = &a[fr.base[j]];
        for i in 0..6 {
            let mut s = 0.0;
            for k in 0..6 {
                s += d[i + 6 * k] * x[6 * j + k];
            }
            y[6 * j + i] = s;
        }
    }
    for &(r, c, at) in &fr.joined {
        let m = &a[at];
        for k in 0..6 {
            let mut s = 0.0;
            for i in 0..6 {
                y[6 * r + i] += m[i + 6 * k] * x[6 * c + k];
                s += m[i + 6 * k] * x[6 * r + i];
            }
            y[6 * c + k] += s;
        }
    }
}
