//! Pick one distinct player per slot to maximise the total score, with the total cost held between an
//! optional minimum and maximum budget (port of best-xi/solver.ts).
//!
//! Without a budget this is the assignment problem, solved exactly by the Hungarian method. A budget
//! adds a knapsack constraint, handled by branch and bound: each node is bounded by the Lagrangian
//! relaxation (put a price on cost, solve the assignment on score minus price x cost, and tune the price
//! until the bound is tightest), then split on a player the over-budget and in-budget line-ups disagree
//! about. The time limit uses `web_time::Instant`, which works on wasm32 as well as natively.

use crate::util::js_cmp;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use web_time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub struct XiCandidate {
    pub id: String,
    pub score: f64,
    pub cost: f64,
}

impl XiCandidate {
    pub fn new(id: impl Into<String>, score: f64, cost: f64) -> Self {
        XiCandidate { id: id.into(), score, cost }
    }
}

/// One slot to fill. Slots with the same key must offer the same candidates (e.g. two centre-backs on
/// one role).
#[derive(Clone, Copy, Debug)]
pub struct XiSlot<'a> {
    pub key: &'a str,
    pub candidates: &'a [XiCandidate],
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct XiOptions {
    pub min_budget: Option<f64>,
    pub max_budget: Option<f64>,
    /// Stop proving optimality after this long; the best line-up found so far is returned. Default 2000.
    pub time_limit_ms: Option<f64>,
    /// Total-score gap below which a line-up counts as the best. Default 1e-3.
    pub tolerance: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InfeasibleReason {
    /// Some slots have too few eligible players.
    Slots,
    /// No line-up fits the budget.
    Budget,
}

#[derive(Clone, Debug, PartialEq)]
pub enum XiResult {
    Ok {
        /// One candidate per input slot, in input order.
        picks: Vec<XiCandidate>,
        total_score: f64,
        total_cost: f64,
        /// False when the time limit was hit before the search could prove this is the best.
        optimal: bool,
        /// When not proven: how much higher the best possible total score could still be.
        gap: f64,
    },
    Infeasible {
        reason: InfeasibleReason,
        /// Input slot indices that cannot be filled (reason Slots).
        unfilled: Vec<usize>,
    },
}

impl XiResult {
    pub fn is_ok(&self) -> bool {
        matches!(self, XiResult::Ok { .. })
    }
}

/// Drop candidates that `need` others beat on score without being worse on cost.
fn prune_dominated(cands: &[XiCandidate], need: usize, cheaper_is_better: bool) -> Vec<&XiCandidate> {
    let dir = if cheaper_is_better { 1.0 } else { -1.0 };
    let mut sorted: Vec<&XiCandidate> = cands.iter().collect();
    sorted.sort_by(|a, b| js_cmp(dir * (a.cost - b.cost)).then_with(|| js_cmp(b.score - a.score)));
    let mut top: Vec<f64> = Vec::with_capacity(need + 1); // best `need` scores seen so far, ascending
    let mut kept = Vec::new();
    for c in sorted {
        if top.len() < need {
            kept.push(c);
            top.push(c.score);
            top.sort_by(|a, b| js_cmp(a - b));
        } else if c.score > top[0] {
            kept.push(c);
            top[0] = c.score;
            top.sort_by(|a, b| js_cmp(a - b));
        }
    }
    kept
}

fn top_by_score(cands: &[XiCandidate], need: usize) -> Vec<&XiCandidate> {
    let mut sorted: Vec<&XiCandidate> = cands.iter().collect();
    sorted.sort_by(|a, b| js_cmp(b.score - a.score).then_with(|| js_cmp(a.cost - b.cost)));
    sorted.truncate(need);
    sorted
}

struct Problem<'a> {
    rows: usize,
    cols: usize,
    /// Slots sharing a candidate list share a group.
    group_of: Vec<usize>,
    groups: usize,
    /// rows x cols; -inf where the player cannot play the slot.
    score: Vec<f64>,
    cost: Vec<f64>,
    cand: Vec<Option<&'a XiCandidate>>,
    /// Columns still eligible for at least one row.
    alive: Vec<bool>,
}

fn build_problem<'a>(slots: &[XiSlot<'a>], prune: impl Fn(&'a [XiCandidate]) -> Vec<&'a XiCandidate>) -> Problem<'a> {
    let mut group_index: HashMap<&str, usize> = HashMap::new();
    let mut group_cands: Vec<Vec<&'a XiCandidate>> = Vec::new();
    let group_of: Vec<usize> = slots
        .iter()
        .map(|s| {
            *group_index.entry(s.key).or_insert_with(|| {
                group_cands.push(prune(s.candidates));
                group_cands.len() - 1
            })
        })
        .collect();

    let mut col_of: HashMap<&str, usize> = HashMap::new();
    for cands in &group_cands {
        for c in cands {
            let next = col_of.len();
            col_of.entry(c.id.as_str()).or_insert(next);
        }
    }
    let rows = slots.len();
    let cols = col_of.len();
    let mut score = vec![f64::NEG_INFINITY; rows * cols];
    let mut cost = vec![0.0; rows * cols];
    let mut cand: Vec<Option<&XiCandidate>> = vec![None; rows * cols];
    // Rows of one group get the same entries: fill the group's first row, then copy it.
    let mut first_row: Vec<Option<usize>> = vec![None; group_cands.len()];
    for (r, &g) in group_of.iter().enumerate() {
        if let Some(src) = first_row[g] {
            score.copy_within(src * cols..(src + 1) * cols, r * cols);
            cost.copy_within(src * cols..(src + 1) * cols, r * cols);
            cand.copy_within(src * cols..(src + 1) * cols, r * cols);
            continue;
        }
        first_row[g] = Some(r);
        for &c in &group_cands[g] {
            let i = r * cols + col_of[c.id.as_str()];
            score[i] = c.score;
            cost[i] = c.cost;
            cand[i] = Some(c);
        }
    }
    let groups = group_cands.len();
    Problem { rows, cols, group_of, groups, score, cost, cand, alive: vec![true; cols] }
}

#[derive(Clone)]
struct Node {
    /// Column fixed for each row, or -1.
    forced: Vec<i32>,
    /// group * cols + col pairs that may not be used.
    forbidden: Rc<HashSet<usize>>,
}

struct Assignment {
    col: Vec<i32>,
    score: f64,
    cost: f64,
    /// Dual prices per row and column: (wc x cost - ws x score) - rowDual - colDual >= 0 for every pair.
    row_dual: Vec<f64>,
    col_dual: Vec<f64>,
}

/// Hungarian method: the assignment of free rows to distinct columns maximising
/// sum(ws x score - wc x cost), or None when the rows cannot all be filled.
fn assign(p: &Problem, node: &Node, ws: f64, wc: f64) -> Option<Rc<Assignment>> {
    let mut free_rows: Vec<usize> = Vec::with_capacity(p.rows);
    let mut taken = vec![false; p.cols];
    for r in 0..p.rows {
        if node.forced[r] >= 0 {
            taken[node.forced[r] as usize] = true;
        } else {
            free_rows.push(r);
        }
    }
    let free_cols: Vec<usize> = (0..p.cols).filter(|&c| !taken[c] && p.alive[c]).collect();
    let n = free_rows.len();
    let m = free_cols.len();
    if m < n {
        return None;
    }

    // a[i][j]: cost to minimise (1-based), infinity where not allowed.
    let w = m + 1;
    let mut a = vec![0.0; (n + 1) * w];
    let check_forbidden = !node.forbidden.is_empty();
    for i in 1..=n {
        let r = free_rows[i - 1];
        let g = p.group_of[r];
        let row = &mut a[i * w..(i + 1) * w];
        for j in 1..=m {
            let c = free_cols[j - 1];
            let idx = r * p.cols + c;
            let s = p.score[idx];
            row[j] = if s == f64::NEG_INFINITY || (check_forbidden && node.forbidden.contains(&(g * p.cols + c))) {
                f64::INFINITY
            } else {
                wc * p.cost[idx] - ws * s
            };
        }
    }

    let mut u = vec![0.0; n + 1];
    let mut v = vec![0.0; m + 1];
    let mut matched = vec![0usize; m + 1]; // row matched to each column
    let mut way = vec![0usize; m + 1];
    let mut minv = vec![0.0; m + 1];
    let mut used = vec![false; m + 1];
    for i in 1..=n {
        matched[0] = i;
        let mut j0 = 0usize;
        minv.fill(f64::INFINITY);
        used.fill(false);
        loop {
            used[j0] = true;
            let i0 = matched[j0];
            let mut delta = f64::INFINITY;
            let mut j1 = 0usize;
            let row = &a[i0 * w..(i0 + 1) * w];
            let ui0 = u[i0];
            for j in 1..=m {
                if used[j] {
                    continue;
                }
                let cur = row[j] - ui0 - v[j];
                if cur < minv[j] {
                    minv[j] = cur;
                    way[j] = j0;
                }
                if minv[j] < delta {
                    delta = minv[j];
                    j1 = j;
                }
            }
            if delta == f64::INFINITY {
                return None;
            }
            for j in 0..=m {
                if used[j] {
                    u[matched[j]] += delta;
                    v[j] -= delta;
                } else {
                    minv[j] -= delta;
                }
            }
            j0 = j1;
            if matched[j0] == 0 {
                break;
            }
        }
        loop {
            let j1 = way[j0];
            matched[j0] = matched[j1];
            j0 = j1;
            if j0 == 0 {
                break;
            }
        }
    }

    let mut col = node.forced.clone();
    for j in 1..=m {
        if matched[j] > 0 {
            col[free_rows[matched[j] - 1]] = free_cols[j - 1] as i32;
        }
    }
    let mut score = 0.0;
    let mut cost = 0.0;
    for (r, &c) in col.iter().enumerate() {
        score += p.score[r * p.cols + c as usize];
        cost += p.cost[r * p.cols + c as usize];
    }
    let mut row_dual = vec![0.0; p.rows];
    let mut col_dual = vec![0.0; p.cols];
    for i in 1..=n {
        row_dual[free_rows[i - 1]] = u[i];
    }
    for j in 1..=m {
        col_dual[free_cols[j - 1]] = v[j];
    }
    Some(Rc::new(Assignment { col, score, cost, row_dual, col_dual }))
}

struct SearchResult {
    best: Option<Rc<Assignment>>,
    optimal: bool,
    /// How much higher than `best` the true optimum could still be (0 when proven).
    gap: f64,
}

struct Evaluation {
    bound: f64,
    branch: Option<(usize, usize)>,
    /// The relaxed assignment the bound came from, and its price on cost.
    relaxed: Option<(Rc<Assignment>, f64)>,
}

struct Search<'p, 'a> {
    p: &'p mut Problem<'a>,
    min_b: f64,
    max_b: f64,
    eps: f64,
    best: Option<Rc<Assignment>>,
}

impl Search<'_, '_> {
    fn in_budget(&self, cost: f64) -> bool {
        cost <= self.max_b + self.eps && cost >= self.min_b - self.eps
    }

    fn consider(&mut self, a: &Rc<Assignment>) {
        if self.in_budget(a.cost) && self.best.as_ref().is_none_or(|b| a.score > b.score) {
            self.best = Some(a.clone());
        }
    }

    fn incumbent(&self) -> f64 {
        self.best.as_ref().map_or(f64::NEG_INFINITY, |b| b.score)
    }

    /// Upper bound on the node's best in-budget score, plus the player to branch on.
    fn evaluate(&mut self, node: &Node) -> Option<Evaluation> {
        let free = assign(self.p, node, 1.0, 0.0)?;
        self.consider(&free);
        if self.in_budget(free.cost) {
            return Some(Evaluation { bound: free.score, branch: None, relaxed: None });
        }

        // The budget side the unconstrained line-up breaks: sgn x cost <= limit.
        let sgn = if free.cost > self.max_b { 1.0 } else { -1.0 };
        let limit = if sgn > 0.0 { self.max_b } else { -self.min_b };
        let eps = self.eps;
        let mut over = free.clone();
        let mut within = assign(self.p, node, 0.0, sgn)?;
        if sgn * within.cost > limit + eps {
            return None;
        }
        self.consider(&within);

        let mut bound = over.score;
        let mut relaxed = Some((free.clone(), 0.0));
        for _ in 0..60 {
            let d_cost = sgn * (over.cost - within.cost);
            if d_cost <= eps {
                break;
            }
            // Price at which the two line-ups tie; the relaxed optimum there either confirms it or cuts in.
            let nu = (over.score - within.score) / d_cost;
            let Some(a) = assign(self.p, node, 1.0, sgn * nu) else { break };
            self.consider(&a);
            let value = a.score - nu * sgn * a.cost;
            bound = value + nu * limit;
            relaxed = Some((a.clone(), sgn * nu));
            if value <= over.score - nu * sgn * over.cost + 1e-9 {
                break;
            }
            if sgn * a.cost > limit + eps {
                over = a;
            } else {
                within = a;
            }
        }

        let mut branch = None;
        let mut widest = -1.0;
        let cols = self.p.cols;
        for r in 0..self.p.rows {
            if node.forced[r] >= 0 || over.col[r] == within.col[r] {
                continue;
            }
            let gap =
                (self.p.cost[r * cols + over.col[r] as usize] - self.p.cost[r * cols + within.col[r] as usize]).abs();
            if gap > widest {
                widest = gap;
                branch = Some((r, within.col[r] as usize));
            }
        }
        Some(Evaluation { bound, branch, relaxed })
    }
}

fn search(p: &mut Problem, min_b: f64, max_b: f64, deadline: Instant, tol: f64) -> SearchResult {
    let scale = p.cost.iter().fold(1.0f64, |s, &c| if c > s { c } else { s });
    let mut s = Search { p, min_b, max_b, eps: 1e-9 * scale, best: None };

    let root = Node { forced: vec![-1; s.p.rows], forbidden: Rc::new(HashSet::new()) };
    let Some(first) = s.evaluate(&root) else {
        return SearchResult { best: s.best, optimal: true, gap: 0.0 };
    };

    struct Open {
        node: Node,
        bound: f64,
        branch: (usize, usize),
    }
    let mut open: Vec<Open> = Vec::new();
    if let Some(branch) = first.branch {
        open.push(Open { node: root.clone(), bound: first.bound, branch });
    }

    // Reduced-cost fixing: putting a player in a slot costs at least that pair's reduced cost off the
    // root bound, so pairs that would drop it below the best line-up found can never win. Identical
    // slots are judged together so they stay interchangeable for branching.
    let (rows, cols) = (s.p.rows, s.p.cols);
    let pair_loss: Option<Vec<f64>> = first.relaxed.as_ref().map(|(a, wc)| {
        let mut group_loss = vec![f64::INFINITY; s.p.groups * cols];
        for r in 0..rows {
            let g = s.p.group_of[r];
            for c in 0..cols {
                let i = r * cols + c;
                if s.p.score[i] == f64::NEG_INFINITY {
                    continue;
                }
                let loss = wc * s.p.cost[i] - s.p.score[i] - a.row_dual[r] - a.col_dual[c];
                let key = g * cols + c;
                if loss < group_loss[key] {
                    group_loss[key] = loss;
                }
            }
        }
        let mut pl = vec![0.0; rows * cols];
        for r in 0..rows {
            let g = s.p.group_of[r];
            pl[r * cols..(r + 1) * cols].copy_from_slice(&group_loss[g * cols..(g + 1) * cols]);
        }
        pl
    });
    let mut fixed_at = f64::NEG_INFINITY;
    let first_bound = first.bound;
    let mut fix = |s: &mut Search| {
        let incumbent = s.incumbent();
        let Some(pair_loss) = &pair_loss else { return };
        if incumbent <= fixed_at {
            return;
        }
        fixed_at = incumbent;
        let slack = first_bound - incumbent + 1e-7;
        s.p.alive.fill(false);
        for r in 0..rows {
            for c in 0..cols {
                let i = r * cols + c;
                if pair_loss[i] > slack {
                    s.p.score[i] = f64::NEG_INFINITY;
                } else if s.p.score[i] != f64::NEG_INFINITY {
                    s.p.alive[c] = true;
                }
            }
        }
    };
    fix(&mut s);

    while !open.is_empty() {
        let mut top = 0;
        for i in 1..open.len() {
            if open[i].bound > open[top].bound {
                top = i;
            }
        }
        let incumbent = s.incumbent();
        if open[top].bound <= incumbent + tol {
            break;
        }
        if Instant::now() > deadline {
            let gap = if s.best.is_some() { open[top].bound - incumbent } else { f64::INFINITY };
            return SearchResult { best: s.best, optimal: false, gap };
        }
        fix(&mut s);

        let Open { node, bound, branch: (row, col) } = open.swap_remove(top);
        let mut with_player = Node { forced: node.forced.clone(), forbidden: node.forbidden.clone() };
        with_player.forced[row] = col as i32;
        let mut forbidden: HashSet<usize> = (*node.forbidden).clone();
        forbidden.insert(s.p.group_of[row] * cols + col);
        let without_player = Node { forced: node.forced, forbidden: Rc::new(forbidden) };
        for child in [with_player, without_player] {
            let Some(res) = s.evaluate(&child) else { continue };
            let Some(branch) = res.branch else { continue };
            let child_bound = res.bound.min(bound);
            if child_bound > s.incumbent() + tol {
                open.push(Open { node: child, bound: child_bound, branch });
            }
        }
    }
    SearchResult { best: s.best, optimal: true, gap: 0.0 }
}

/// Slots left empty by the fullest possible line-up.
fn unfilled_slots(slots: &[XiSlot]) -> Vec<usize> {
    let p = build_problem(slots, |c| c.iter().collect());
    let cols = p.cols + p.rows; // one stand-in per slot, so a full assignment always exists
    let mut score = vec![0.0; p.rows * cols];
    for r in 0..p.rows {
        for c in 0..p.cols {
            score[r * cols + c] = if p.score[r * p.cols + c] == f64::NEG_INFINITY { f64::NEG_INFINITY } else { 1.0 };
        }
    }
    let padded = Problem {
        rows: p.rows,
        cols,
        group_of: p.group_of.clone(),
        groups: p.groups,
        score,
        cost: vec![0.0; p.rows * cols],
        cand: Vec::new(),
        alive: vec![true; cols],
    };
    let root = Node { forced: vec![-1; p.rows], forbidden: Rc::new(HashSet::new()) };
    match assign(&padded, &root, 1.0, 0.0) {
        Some(a) => a.col.iter().enumerate().filter(|(_, c)| **c as usize >= p.cols).map(|(r, _)| r).collect(),
        None => Vec::new(),
    }
}

/// The best line-up: one distinct candidate per slot, highest total score, total cost within the budget.
pub fn solve_best_xi(slots: &[XiSlot], opts: &XiOptions) -> XiResult {
    let min_b = opts.min_budget.unwrap_or(0.0).max(0.0);
    let max_b = opts.max_budget.unwrap_or(f64::INFINITY);
    let tol = opts.tolerance.unwrap_or(1e-3);
    let limit_ms = opts.time_limit_ms.unwrap_or(2000.0).max(0.0);
    let deadline = Instant::now() + Duration::from_secs_f64(limit_ms.min(1e9) / 1000.0);
    let need = slots.len();

    let done = |p: &Problem, a: &Assignment, r: &SearchResult| XiResult::Ok {
        picks: a
            .col
            .iter()
            .enumerate()
            .map(|(row, &c)| p.cand[row * p.cols + c as usize].expect("assigned pairs have a candidate").clone())
            .collect(),
        total_score: a.score,
        total_cost: a.cost,
        optimal: r.optimal,
        gap: if r.optimal { 0.0 } else { r.gap },
    };
    let fits = |cost: f64| cost <= max_b * (1.0 + 1e-9) && cost >= min_b * (1.0 - 1e-9);

    // Ignoring money, only the top XI's worth of players per slot can matter.
    let mut open = build_problem(slots, |c| top_by_score(c, need));
    let free = search(&mut open, 0.0, f64::INFINITY, deadline, tol);
    let Some(unlimited) = free.best.clone() else {
        return XiResult::Infeasible { reason: InfeasibleReason::Slots, unfilled: unfilled_slots(slots) };
    };
    if fits(unlimited.cost) {
        return done(&open, &unlimited, &free);
    }

    // Only the side the unlimited line-up breaks usually binds. With one budget side, a player beaten
    // on score by a full XI of others who are no worse on cost is never needed.
    let over_max = unlimited.cost > max_b;
    let mut one_sided = build_problem(slots, |c| prune_dominated(c, need, over_max));
    let relaxed = search(
        &mut one_sided,
        if over_max { 0.0 } else { min_b },
        if over_max { max_b } else { f64::INFINITY },
        deadline,
        tol,
    );
    let Some(rb) = relaxed.best.clone() else {
        return XiResult::Infeasible { reason: InfeasibleReason::Budget, unfilled: Vec::new() };
    };
    if fits(rb.cost) {
        return done(&one_sided, &rb, &relaxed);
    }

    let mut full = build_problem(slots, |c| c.iter().collect());
    let both = search(&mut full, min_b, max_b, deadline, tol);
    match both.best.clone() {
        Some(b) => done(&full, &b, &both),
        None => XiResult::Infeasible { reason: InfeasibleReason::Budget, unfilled: Vec::new() },
    }
}

/// Cheapest and most expensive total cost any complete line-up can have (None if none exists).
pub fn xi_cost_range(slots: &[XiSlot]) -> Option<(f64, f64)> {
    let with_score = |sign: f64| -> Vec<Vec<XiCandidate>> {
        slots
            .iter()
            .map(|s| {
                s.candidates
                    .iter()
                    .map(|c| XiCandidate { id: c.id.clone(), score: sign * c.cost, cost: c.cost })
                    .collect()
            })
            .collect()
    };
    let solve = |lists: &Vec<Vec<XiCandidate>>| {
        let xs: Vec<XiSlot> = slots.iter().zip(lists).map(|(s, l)| XiSlot { key: s.key, candidates: l }).collect();
        solve_best_xi(&xs, &XiOptions::default())
    };
    let cheap_lists = with_score(-1.0);
    let pricey_lists = with_score(1.0);
    match (solve(&cheap_lists), solve(&pricey_lists)) {
        (XiResult::Ok { total_cost: min, .. }, XiResult::Ok { total_cost: max, .. }) => Some((min, max)),
        _ => None,
    }
}
