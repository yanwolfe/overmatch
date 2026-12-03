//! TEMPORARY proof harness, never merged (game state only: the structure solve's factor). Main's
//! column factorization runs beside the block factor on every factorization, solve and free
//! motion, and each pair is compared by bits; a difference prints `factor_shadow MISMATCH` and
//! panics. Counters print as `factor_shadow {json}` at most once a second. With
//! `FACTOR_PROOF_DUMP=dir`, a few assembled fall-state matrices are written for the bench.

use std::io::Write as _;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use super::super::bondsolve::{Edge, Node, Wrench};
use super::stiffness::{Assembled, StiffnessCache};
use super::{Factor, FactorPattern, MECHANISM, Mechanism, coordinates, wrench};

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Column {
    rows: Vec<usize>,
    values: Vec<f64>,
    upper: Vec<f64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct OldFactor {
    columns: Vec<Column>,
    map: Vec<Option<usize>>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct OldPattern {
    adjacency: Vec<std::collections::BTreeSet<usize>>,
    fixed: Vec<bool>,
    order: Vec<usize>,
    blocks: Vec<Vec<usize>>,
    prior: Vec<Vec<(usize, usize)>>,
    builds: u64,
}

/// What one old factorization did: its outcome, operations, held columns, and, for a large
/// one, its assembled columns and elastic diagonal.
struct Old {
    outcome: Result<(), Vec<Mechanism>>,
    ops: u64,
    held: Vec<usize>,
    assembled: Option<(Vec<Column>, Vec<f64>)>,
}

impl OldPattern {
    fn prepare(&mut self, factor: &mut OldFactor, nodes: &[Node], edges: &[Edge]) {
        let mut graph = vec![std::collections::BTreeSet::new(); nodes.len()];
        for e in edges {
            if let Some(b) = e.b
                && !nodes[e.a].fixed
                && !nodes[b].fixed
            {
                graph[e.a].insert(b);
                graph[b].insert(e.a);
            }
        }
        let fixed: Vec<_> = nodes.iter().map(|node| node.fixed).collect();
        if self.adjacency != graph || self.fixed != fixed || factor.map.len() != nodes.len() {
            self.builds += 1;
            self.adjacency = graph.clone();
            self.fixed = fixed;
            let mut live: std::collections::BTreeSet<_> =
                (0..nodes.len()).filter(|&i| !nodes[i].fixed).collect();
            let mut fronts = Vec::new();
            let mut order = Vec::new();
            let mut map = vec![None; nodes.len()];
            while let Some(&a) = live.iter().min_by_key(|&&i| (graph[i].len(), i)) {
                order.push(a);
                let front: Vec<_> = graph[a].iter().copied().collect();
                for (offset, &b) in front.iter().enumerate() {
                    graph[b].remove(&a);
                    for &c in &front[offset + 1..] {
                        if graph[b].insert(c) {
                            graph[c].insert(b);
                        }
                    }
                }
                live.remove(&a);
                map[a] = Some(6 * fronts.len());
                fronts.push(front);
            }
            let n = 6 * fronts.len();
            let blocks: Vec<Vec<usize>> = fronts
                .iter()
                .map(|front| {
                    let mut bases: Vec<_> = front
                        .iter()
                        .map(|&b| map[b].expect("a front node is ordered"))
                        .collect();
                    bases.sort_unstable();
                    bases
                })
                .collect();
            let columns: Vec<Column> = (0..n)
                .map(|j| {
                    let rows: Vec<_> = (j..6 * (j / 6 + 1))
                        .chain(blocks[j / 6].iter().flat_map(|&base| base..base + 6))
                        .collect();
                    Column {
                        values: vec![0.0; rows.len()],
                        upper: vec![0.0; rows.len()],
                        rows,
                    }
                })
                .collect();
            let prior = prior_of(&columns);
            self.order = order;
            self.blocks = blocks;
            self.prior = prior;
            factor.columns = columns;
            factor.map = map;
        }
    }

    fn refactor(
        &mut self,
        factor: &mut OldFactor,
        nodes: &[Node],
        edges: &[Edge],
        joints: &[usize],
        cache: &StiffnessCache,
    ) -> Old {
        let mut assembled = Assembled::default();
        self.prepare(factor, nodes, edges);
        let OldFactor { columns, map } = factor;
        let (blocks, prior, order) = (&self.blocks, &self.prior, &self.order);
        let n = columns.len();
        for column in columns.iter_mut() {
            column.values.fill(0.0);
            column.upper.fill(0.0);
        }
        let slot = |j: usize, i: usize| {
            if i / 6 == j / 6 {
                i - j
            } else {
                let k = blocks[j / 6]
                    .binary_search(&(i - i % 6))
                    .expect("an edge's two free nodes share a front: the pattern holds it");
                6 - j % 6 + 6 * k + i % 6
            }
        };
        let mut elastic = vec![0.0; n];
        for (e, &joint) in edges.iter().zip(joints) {
            let Some(stiffness) = cache.get(joint, e, nodes, &mut assembled) else {
                continue;
            };
            let node = |end: usize| [Some(e.a), e.b][end].expect("a probed end");
            for end in stiffness.probed() {
                let base = map[node(end)].expect("a free node is ordered");
                for axis in 0..6 {
                    let column = base + axis;
                    elastic[column] += stiffness.elastic(end, axis);
                    for far in stiffness.probed() {
                        let base = map[node(far)].expect("a free node is ordered");
                        for dof in 0..6 {
                            let value = stiffness.carried(end, axis, far, dof);
                            let row = base + dof;
                            let (j, at) = (row.min(column), slot(row.min(column), row.max(column)));
                            if row >= column {
                                columns[j].values[at] += value;
                            }
                            if row <= column {
                                columns[j].upper[at] += value;
                            }
                        }
                    }
                }
            }
        }
        let assembled = (n >= DUMP_UNKNOWNS && dump_dir().is_some())
            .then(|| (columns.clone(), elastic.clone()));
        let (ops, mechanisms, held) = old_eliminate(columns, prior, order, &elastic);
        Old {
            outcome: if mechanisms.is_empty() {
                Ok(())
            } else {
                Err(mechanisms)
            },
            ops,
            held,
            assembled,
        }
    }
}

/// Per column: each earlier column whose rows hold it, with its place there (main's `prior`).
fn prior_of(columns: &[Column]) -> Vec<Vec<(usize, usize)>> {
    let mut prior = vec![Vec::new(); columns.len()];
    for (j, c) in columns.iter().enumerate() {
        for (pos, &i) in c.rows.iter().enumerate().skip(1) {
            prior[i].push((j, pos));
        }
    }
    prior
}

/// Main's elimination loop, verbatim but for the counters and the held list.
fn old_eliminate(
    columns: &mut [Column],
    prior: &[Vec<(usize, usize)>],
    order: &[usize],
    elastic: &[f64],
) -> (u64, Vec<Mechanism>, Vec<usize>) {
    let n = columns.len();
    let (mut lower, mut upper) = (vec![0.0; n], vec![0.0; n]);
    let mut ops = 0;
    let mut mechanisms = Vec::new();
    let mut held = Vec::new();
    for j in 0..n {
        let c = &columns[j];
        for ((&i, &l), &u) in c.rows.iter().zip(&c.values).zip(&c.upper) {
            lower[i] = l;
            upper[i] = u;
        }
        for &(k, pos) in &prior[j] {
            let c = &columns[k];
            let (ljk, ukj) = (c.values[pos], c.upper[pos]);
            for ((&i, &lik), &uki) in c.rows[pos..]
                .iter()
                .zip(&c.values[pos..])
                .zip(&c.upper[pos..])
            {
                lower[i] -= lik * ukj;
                upper[i] -= ljk * uki;
                ops += 4;
            }
        }
        assert!(lower[j].is_finite(), "finite pivots");
        if lower[j] <= MECHANISM * elastic[j] {
            let node = order[j / 6];
            if mechanisms.last().is_none_or(|m: &Mechanism| m.node != node) {
                mechanisms.push(Mechanism { node, column: j });
            }
            held.push(j);
            let c = &mut columns[j];
            c.values.fill(0.0);
            c.upper.fill(0.0);
            c.values[0] = 1.0;
            c.upper[0] = 1.0;
            continue;
        }
        let pivot = lower[j];
        let c = &mut columns[j];
        c.values[0] = pivot;
        c.upper[0] = pivot;
        for ((&i, value), up) in c.rows.iter().zip(&mut c.values).zip(&mut c.upper).skip(1) {
            *value = lower[i] / pivot;
            *up = upper[i];
        }
        ops += c.rows.len() as u64;
    }
    (ops, mechanisms, held)
}

impl OldFactor {
    fn mode(&self, column: usize) -> Vec<Wrench> {
        let mut x = vec![0.0; self.columns.len()];
        x[column] = 1.0;
        for c in (0..column).rev() {
            let entry = &self.columns[c];
            let sum: f64 = entry
                .rows
                .iter()
                .zip(&entry.upper)
                .skip(1)
                .map(|(&i, &u)| u * x[i])
                .sum();
            x[c] = -sum / entry.upper[0];
        }
        self.map
            .iter()
            .map(|&base| base.map_or_else(Wrench::default, |b| wrench(&x[b..b + 6])))
            .collect()
    }

    fn solve(&self, loads: &[Wrench]) -> Vec<Wrench> {
        let mut x = vec![0.0; self.columns.len()];
        for (&base, &load) in self.map.iter().zip(loads) {
            if let Some(base) = base {
                x[base..base + 6].copy_from_slice(&coordinates(load));
            }
        }
        for (j, c) in self.columns.iter().enumerate() {
            for (&i, &l) in c.rows.iter().zip(&c.values).skip(1) {
                x[i] -= l * x[j];
            }
        }
        for (j, c) in self.columns.iter().enumerate().rev() {
            for (&i, &u) in c.rows.iter().zip(&c.upper).skip(1) {
                x[j] -= u * x[i];
            }
            x[j] /= c.upper[0];
        }
        self.map
            .iter()
            .map(|&base| base.map_or_else(Wrench::default, |base| wrench(&x[base..base + 6])))
            .collect()
    }
}

// ------------------------------------------------------------------------------------ counters

const NAMES: [&str; 18] = [
    "factorizations",
    "passed",
    "failed",
    "builds",
    "solves",
    "modes",
    "failed_mid_block",
    "failed_held_after_first",
    "failed_two_nodes",
    "failed_slip",
    "held_c0",
    "held_c1",
    "held_c2",
    "held_c3",
    "held_c4",
    "held_c5",
    "dumps",
    "large",
];
static COUNTS: [AtomicU64; 18] = [const { AtomicU64::new(0) }; 18];
static LAST_PRINT: AtomicU64 = AtomicU64::new(0);

fn bump(name: &str, by: u64) {
    let at = NAMES.iter().position(|&n| n == name).expect("a counter");
    COUNTS[at].fetch_add(by, Relaxed);
    let start = *START.get_or_init(std::time::Instant::now);
    let second = start.elapsed().as_secs() + 1;
    let last = LAST_PRINT.load(Relaxed);
    if second > last
        && LAST_PRINT
            .compare_exchange(last, second, Relaxed, Relaxed)
            .is_ok()
    {
        let body: Vec<String> = NAMES
            .iter()
            .zip(&COUNTS)
            .map(|(n, c)| format!("\"{n}\":{}", c.load(Relaxed)))
            .collect();
        eprintln!("factor_shadow {{{}}}", body.join(","));
    }
}
static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

/// A difference: printed, and a panic unless `FACTOR_PROOF_SOFT` is set (the mutant runs).
fn fail(what: String) {
    eprintln!("factor_shadow MISMATCH {what}");
    if std::env::var_os("FACTOR_PROOF_SOFT").is_none() {
        panic!("factor_shadow MISMATCH {what}");
    }
}

fn bits(values: &[f64]) -> Vec<u64> {
    values.iter().map(|v| v.to_bits()).collect()
}

fn wrench_bits(w: &[Wrench]) -> Vec<u64> {
    w.iter()
        .flat_map(|&w| coordinates(w))
        .map(f64::to_bits)
        .collect()
}

/// After the block factorization of `edges` into `factor` gave `outcome` in `ops` operations,
/// building its pattern when `built`: run main's on the same inputs and compare everything.
#[allow(clippy::too_many_arguments)]
pub(super) fn check_refactor(
    pattern: &mut FactorPattern,
    factor: &mut Factor,
    nodes: &[Node],
    edges: &[Edge],
    joints: &[usize],
    cache: &StiffnessCache,
    outcome: &Result<(), Vec<Mechanism>>,
    ops: u64,
    built: bool,
) {
    let builds = pattern.shadow.builds;
    let old = pattern
        .shadow
        .refactor(&mut factor.shadow, nodes, edges, joints, cache);
    let old_built = pattern.shadow.builds != builds;
    let shadow = &factor.shadow;
    if old.outcome != *outcome {
        fail(format!("outcome {:?} against {:?}", outcome, old.outcome));
    }
    if old.ops != ops {
        fail(format!("ops {ops} against {}", old.ops));
    }
    if old_built != built {
        fail(format!("pattern built {built} against {old_built}"));
    }
    if shadow.map != factor.map || shadow.columns.len() != factor.unknowns() {
        fail("map or unknowns".into());
    }
    if pattern.order != pattern.shadow.order {
        fail("order".into());
    }
    for (j, c) in shadow.columns.iter().enumerate() {
        let span = factor.fronts.span(j);
        if factor.fronts.rows(j).ne(c.rows.iter().copied())
            || bits(&factor.lower[span.clone()]) != bits(&c.values)
            || bits(&factor.upper[span]) != bits(&c.upper)
        {
            fail(format!("column {j} of {}", factor.unknowns()));
        }
    }
    if factor.entries() != shadow.columns.iter().map(|c| c.rows.len()).sum::<usize>() {
        fail("entries".into());
    }
    bump("factorizations", 1);
    if built {
        bump("builds", 1);
    }
    if factor.unknowns() >= DUMP_UNKNOWNS {
        bump("large", 1);
    }
    match outcome {
        Ok(()) => bump("passed", 1),
        Err(mechanisms) => {
            bump("failed", 1);
            let held = &old.held;
            for &j in held {
                bump(
                    [
                        "held_c0", "held_c1", "held_c2", "held_c3", "held_c4", "held_c5",
                    ][j % 6],
                    1,
                );
            }
            // A held column a later passing column of its own block reads.
            if held
                .iter()
                .any(|&j| (j + 1..6 * (j / 6 + 1)).any(|later| !held.contains(&later)))
            {
                bump("failed_mid_block", 1);
            }
            if held.iter().any(|&j| j % 6 != 0) {
                bump("failed_held_after_first", 1);
            }
            if mechanisms.len() >= 2 {
                bump("failed_two_nodes", 1);
            }
            if edges.iter().any(|e| e.friction.is_some()) {
                bump("failed_slip", 1);
            }
        }
    }
    if let (Some((columns, elastic)), Some(dir), Ok(())) = (&old.assembled, dump_dir(), outcome)
        && (DUMP_OPS.0..=DUMP_OPS.1).contains(&ops)
    {
        dump(dir, columns, elastic, ops);
    }
}

pub(super) fn check_solve(factor: &Factor, loads: &[Wrench], solved: &[Wrench]) {
    let old = factor.shadow.solve(loads);
    if wrench_bits(&old) != wrench_bits(solved) {
        fail(format!("solve of {} unknowns", factor.unknowns()));
    }
    bump("solves", 1);
}

pub(super) fn check_mode(factor: &Factor, column: usize, mode: &[Wrench]) {
    let old = factor.shadow.mode(column);
    if wrench_bits(&old) != wrench_bits(mode) {
        fail(format!("mode of column {column} of {}", factor.unknowns()));
    }
    bump("modes", 1);
}

// ---------------------------------------------------------------------------------------- dumps

/// A hall-scale factorization; the intact hall has 678 unknowns, a village house about 200.
const DUMP_UNKNOWNS: usize = 300;
/// The hall's factorizations at its fall cost 5.1 to 5.9 M operations (DERIVED, the design);
/// intact, 10.8 M.
const DUMP_OPS: (u64, u64) = (4_500_000, 6_500_000);
const DUMP_EVERY: u64 = 7;
const DUMP_MAX: u64 = 6;
static ELIGIBLE: AtomicU64 = AtomicU64::new(0);

fn dump_dir() -> Option<&'static std::path::Path> {
    static DIR: std::sync::OnceLock<Option<std::path::PathBuf>> = std::sync::OnceLock::new();
    DIR.get_or_init(|| std::env::var_os("FACTOR_PROOF_DUMP").map(Into::into))
        .as_deref()
}

fn dump(dir: &std::path::Path, columns: &[Column], elastic: &[f64], ops: u64) {
    let seen = ELIGIBLE.fetch_add(1, Relaxed);
    if seen % DUMP_EVERY != 0 || seen / DUMP_EVERY >= DUMP_MAX {
        return;
    }
    let mut out = Vec::new();
    let mut put = |v: u64| out.extend_from_slice(&v.to_le_bytes());
    put(0x464143544f52); // "FACTOR"
    put(columns.len() as u64);
    put(ops);
    for c in columns {
        put(c.rows.len() as u64);
        c.rows.iter().for_each(|&r| put(r as u64));
        c.values.iter().for_each(|v| put(v.to_bits()));
        c.upper.iter().for_each(|v| put(v.to_bits()));
    }
    elastic.iter().for_each(|v| put(v.to_bits()));
    let path = dir.join(format!("fall-{seen:05}-n{}-ops{ops}.bin", columns.len()));
    std::fs::File::create(&path)
        .and_then(|mut f| f.write_all(&out))
        .expect("a dump is written");
    bump("dumps", 1);
}

// ---------------------------------------------------------------------------------------- bench

#[cfg(test)]
mod bench {
    use super::super::Fronts;
    use super::*;

    struct Dump {
        name: String,
        columns: Vec<Column>,
        elastic: Vec<f64>,
        ops: u64,
    }

    fn read(path: &std::path::Path) -> Dump {
        let bytes = std::fs::read(path).expect("a dump");
        let mut words = bytes
            .chunks_exact(8)
            .map(|w| u64::from_le_bytes(w.try_into().expect("8 bytes")));
        let mut next = || words.next().expect("a word");
        assert_eq!(next(), 0x464143544f52);
        let n = next() as usize;
        let ops = next();
        let columns = (0..n)
            .map(|_| {
                let len = next() as usize;
                let rows = (0..len).map(|_| next() as usize).collect();
                let values = (0..len).map(|_| f64::from_bits(next())).collect();
                let upper = (0..len).map(|_| f64::from_bits(next())).collect();
                Column {
                    rows,
                    values,
                    upper,
                }
            })
            .collect();
        let elastic = (0..n).map(|_| f64::from_bits(next())).collect();
        Dump {
            name: path.file_name().unwrap().to_string_lossy().into(),
            columns,
            elastic,
            ops,
        }
    }

    /// The block layout of `columns`: its pattern (order the identity) and factor.
    fn blocks(columns: &[Column]) -> (FactorPattern, Factor) {
        let n_blocks = columns.len() / 6;
        let mut factor = Factor::default();
        let mut fronts = Fronts::default();
        for k in 0..n_blocks {
            fronts
                .blocks
                .extend(columns[6 * k].rows[6..].iter().step_by(6).map(|r| r / 6));
            fronts.ends.push(fronts.blocks.len());
        }
        let mut pattern = FactorPattern {
            order: (0..n_blocks).collect(),
            ..FactorPattern::default()
        };
        let mut lists = vec![Vec::new(); n_blocks];
        for b in 0..n_blocks {
            for (place, &k) in fronts.of(b).iter().enumerate() {
                lists[k].push((b, place));
            }
        }
        for list in lists {
            pattern.prior.extend(list);
            pattern.prior_ends.push(pattern.prior.len());
        }
        factor.lower = columns
            .iter()
            .flat_map(|c| c.values.iter().copied())
            .collect();
        factor.upper = columns
            .iter()
            .flat_map(|c| c.upper.iter().copied())
            .collect();
        factor.map = (0..n_blocks).map(|k| Some(6 * k)).collect();
        factor.fronts = fronts;
        (pattern, factor)
    }

    /// Commit 2's elimination: main's column loop over the block layout (dense scatter rows).
    fn column_loop(
        pattern: &FactorPattern,
        factor: &mut Factor,
        elastic: &[f64],
    ) -> (u64, Vec<Mechanism>) {
        let Factor {
            fronts,
            lower: values,
            upper: uppers,
            ..
        } = factor;
        let (order, prior_ends, prior) = (&pattern.order, &pattern.prior_ends, &pattern.prior);
        let n = 6 * order.len();
        let (mut lower, mut upper) = (vec![0.0; n], vec![0.0; n]);
        let mut ops = 0;
        let mut mechanisms = Vec::new();
        for j in 0..n {
            let (k, c) = (j / 6, j % 6);
            let span = fronts.span(j);
            for ((i, &l), &u) in fronts
                .rows(j)
                .zip(&values[span.clone()])
                .zip(&uppers[span.clone()])
            {
                lower[i] = l;
                upper[i] = u;
            }
            let earlier = prior[k.checked_sub(1).map_or(0, |b| prior_ends[b])..prior_ends[k]]
                .iter()
                .flat_map(|&(b, place)| (0..6).map(move |e| (6 * b + e, 6 - e + 6 * place + c)));
            for (column, pos) in earlier.chain((0..c).map(|e| (6 * k + e, c - e))) {
                let span = fronts.span(column);
                let at = span.start + pos;
                let (ljk, ukj) = (values[at], uppers[at]);
                for ((i, &lik), &uki) in fronts
                    .rows(column)
                    .skip(pos)
                    .zip(&values[at..span.end])
                    .zip(&uppers[at..span.end])
                {
                    lower[i] -= lik * ukj;
                    upper[i] -= ljk * uki;
                    ops += 4;
                }
            }
            assert!(lower[j].is_finite());
            if lower[j] <= MECHANISM * elastic[j] {
                let node = order[k];
                if mechanisms.last().is_none_or(|m: &Mechanism| m.node != node) {
                    mechanisms.push(Mechanism { node, column: j });
                }
                values[span.clone()].fill(0.0);
                uppers[span.clone()].fill(0.0);
                values[span.start] = 1.0;
                uppers[span.start] = 1.0;
                continue;
            }
            let pivot = lower[j];
            values[span.start] = pivot;
            uppers[span.start] = pivot;
            for ((i, value), up) in fronts
                .rows(j)
                .zip(&mut values[span.clone()])
                .zip(&mut uppers[span.clone()])
                .skip(1)
            {
                *value = lower[i] / pivot;
                *up = upper[i];
            }
            ops += span.len() as u64;
        }
        (ops, mechanisms)
    }

    fn median(mut v: Vec<f64>) -> f64 {
        v.sort_by(f64::total_cmp);
        v[v.len() / 2]
    }

    /// Time main's elimination loop against the block elimination on each dumped matrix.
    #[test]
    #[ignore = "a timing bench over dumps named by FACTOR_PROOF_BENCH"]
    fn elimination_bench() {
        let dir = std::env::var_os("FACTOR_PROOF_BENCH").expect("FACTOR_PROOF_BENCH");
        let reps: usize = std::env::var("FACTOR_PROOF_REPS").map_or(200, |r| r.parse().unwrap());
        let mut paths: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|x| x == "bin"))
            .collect();
        paths.sort();
        for path in paths {
            let dump = read(&path);
            let order: Vec<usize> = (0..dump.columns.len() / 6).collect();
            let prior = prior_of(&dump.columns);
            let (pattern, assembled) = blocks(&dump.columns);
            let mut times = [Vec::new(), Vec::new(), Vec::new()];
            for rep in 0..reps {
                let mut columns = dump.columns.clone();
                let mut blockwise = assembled.clone();
                let mut columnwise = assembled.clone();
                let time = |f: &mut dyn FnMut()| {
                    let at = std::time::Instant::now();
                    f();
                    at.elapsed().as_secs_f64() * 1e3
                };
                let (mut old, mut new, mut mid) = (None, None, None);
                {
                    let mut runs: [Box<dyn FnMut()>; 3] = [
                        Box::new(|| {
                            old = Some(old_eliminate(&mut columns, &prior, &order, &dump.elastic))
                        }),
                        Box::new(|| {
                            mid = Some(column_loop(&pattern, &mut columnwise, &dump.elastic))
                        }),
                        Box::new(|| new = Some(pattern.eliminate(&mut blockwise, &dump.elastic))),
                    ];
                    // Rotate which runs first.
                    for i in 0..3 {
                        let v = (i + rep) % 3;
                        let t = time(&mut runs[v]);
                        times[v].push(t);
                    }
                }
                if rep == 0 {
                    let (old_ops, old_mech, _) = old.unwrap();
                    let (new_ops, new_mech) = new.unwrap();
                    assert_eq!((old_ops, &old_mech), (new_ops, &new_mech), "{}", dump.name);
                    assert_eq!(mid.unwrap(), (new_ops, new_mech), "{}", dump.name);
                    assert_eq!(old_ops, dump.ops, "{}: the drive's operations", dump.name);
                    let lower: Vec<f64> = columns
                        .iter()
                        .flat_map(|c| c.values.iter().copied())
                        .collect();
                    let upper: Vec<f64> = columns
                        .iter()
                        .flat_map(|c| c.upper.iter().copied())
                        .collect();
                    for f in [&blockwise, &columnwise] {
                        assert_eq!(bits(&lower), bits(&f.lower), "{}: L", dump.name);
                        assert_eq!(bits(&upper), bits(&f.upper), "{}: U", dump.name);
                    }
                }
            }
            let med: Vec<f64> = times.iter().map(|t| median(t.clone())).collect();
            let min: Vec<f64> = times
                .iter()
                .map(|t| t.iter().copied().fold(f64::MAX, f64::min))
                .collect();
            println!(
                "BENCH {} unknowns={} entries={} ops={} reps={reps} | ms median/min: main {:.3}/{:.3}, column loop {:.3}/{:.3}, block {:.3}/{:.3} | block speedup over main: median {:.2}x, min {:.2}x | over column loop: median {:.2}x | ns per op: main {:.3}, block {:.3}",
                dump.name,
                dump.columns.len(),
                assembled.entries(),
                dump.ops,
                med[0],
                min[0],
                med[1],
                min[1],
                med[2],
                min[2],
                med[0] / med[2],
                min[0] / min[2],
                med[1] / med[2],
                med[0] * 1e6 / dump.ops as f64,
                med[2] * 1e6 / dump.ops as f64,
            );
        }
    }
}
