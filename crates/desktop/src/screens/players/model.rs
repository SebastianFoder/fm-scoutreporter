//! The player list's logic without the UI (PlayerListClient.tsx's helpers): sorting, the name
//! search and criteria, the list query a saved filter stores, and the per-scan index that makes
//! them fast.
//!
//! Work is split by what it depends on, so a change redoes only its own part:
//! - [`ListIndex`], once per scan: fee, wage, value, age benchmark, natural positions, lower-case
//!   names, and (on first use) the name and position sort ranks.
//! - [`Scores`], once per scan and weight profile: the weighted averages now and at PA.
//! - [`filter_rows`], per criteria / search; [`sort_rows`], per sort. Rows are `u32` indices.

use std::collections::HashMap;
use std::sync::OnceLock;

use scoutreporter_core::best_xi::money::{Valuation, transfer_value_sort_key};
use scoutreporter_core::fm27::benchmarks::age_benchmark;
use scoutreporter_core::position_slots::parse_position_slots;
use scoutreporter_core::scoring::{CompiledWeights, scale_score};
use scoutreporter_core::scouting::criteria::{PlayerCriteria, UnknownCostCounts, criteria_from_params, write_criteria};
use scoutreporter_core::scouting::fee::{FeeStatus, fee_status, fee_within, weekly_wage};
use scoutreporter_core::text::compare_names;
use scoutreporter_core::url_params::UrlParams;
use scoutreporter_core::{AttributeKey, Player};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortDir {
    Asc,
    Desc,
}

impl SortDir {
    pub const fn as_str(self) -> &'static str {
        match self {
            SortDir::Asc => "asc",
            SortDir::Desc => "desc",
        }
    }
}

/// A column the list sorts by (`?sort=`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortKey {
    Player,
    Position,
    Score,
    VsAge,
    Potential,
    Value,
    Wage,
    Delta,
    Age,
    Attr(AttributeKey),
}

impl SortKey {
    pub fn param(self) -> String {
        match self {
            SortKey::Player => "player".into(),
            SortKey::Position => "position".into(),
            SortKey::Score => "score".into(),
            SortKey::VsAge => "vsAge".into(),
            SortKey::Potential => "potential".into(),
            SortKey::Value => "value".into(),
            SortKey::Wage => "wage".into(),
            SortKey::Delta => "delta".into(),
            SortKey::Age => "age".into(),
            SortKey::Attr(k) => format!("attr:{}", k.as_str()),
        }
    }

    /// The direction a first click sorts in.
    pub fn default_dir(self) -> SortDir {
        match self {
            SortKey::Player | SortKey::Position | SortKey::Age | SortKey::Wage => SortDir::Asc,
            _ => SortDir::Desc,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListSort {
    pub key: SortKey,
    pub dir: SortDir,
}

pub const DEFAULT_SORT: ListSort = ListSort { key: SortKey::Score, dir: SortDir::Desc };

/// `?sort=` and `?sortDir=`; an attribute only while it is a shown column (`parseListSort`).
pub fn parse_list_sort(params: &UrlParams, highlighted: &[AttributeKey]) -> ListSort {
    let dir = match params.get("sortDir") {
        Some("asc") => SortDir::Asc,
        Some("desc") => SortDir::Desc,
        _ => DEFAULT_SORT.dir,
    };
    let Some(raw) = params.get("sort").filter(|s| !s.is_empty()) else { return DEFAULT_SORT };
    let key = match raw {
        "player" => SortKey::Player,
        "position" => SortKey::Position,
        "score" => SortKey::Score,
        "vsAge" => SortKey::VsAge,
        "potential" => SortKey::Potential,
        "value" => SortKey::Value,
        "wage" => SortKey::Wage,
        "delta" => SortKey::Delta,
        "age" => SortKey::Age,
        other => match other.strip_prefix("attr:").and_then(AttributeKey::parse) {
            Some(k) if highlighted.contains(&k) => SortKey::Attr(k),
            _ => return DEFAULT_SORT,
        },
    };
    ListSort { key, dir }
}

/// Clicking a column: the other direction on the sorted column, else the column's default.
pub fn next_sort_from_click(column: SortKey, current: ListSort) -> ListSort {
    if current.key == column {
        let dir = if current.dir == SortDir::Asc { SortDir::Desc } else { SortDir::Asc };
        return ListSort { key: column, dir };
    }
    ListSort { key: column, dir: column.default_dir() }
}

/// Rows per page (PaginationControls.tsx).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageSize {
    Rows(usize),
    All,
}

pub const PAGE_SIZES: [PageSize; 5] = [PageSize::Rows(10), PageSize::Rows(25), PageSize::Rows(50), PageSize::Rows(100), PageSize::All];

/// `parsePageSizeParam`.
pub fn parse_page_size(raw: Option<&str>) -> PageSize {
    match raw {
        Some("all") => PageSize::All,
        Some(s) => match s.trim().parse::<usize>() {
            Ok(n @ (10 | 25 | 50 | 100)) => PageSize::Rows(n),
            _ => PageSize::Rows(10),
        },
        None => PageSize::Rows(10),
    }
}

/// A search from a squad slot: `slot`, `role` and `ref` (scouting/context.ts).
pub const CONTEXT_PARAMS: [&str; 3] = ["slot", "role", "ref"];

/// What the list shows, as the web app keeps it in the URL (and a saved filter stores).
#[derive(Clone, Debug, PartialEq)]
pub struct ListQuery {
    pub criteria: PlayerCriteria,
    pub q: String,
    pub page_size: PageSize,
    pub sort: ListSort,
    /// slot, role, ref (only those set).
    pub context: UrlParams,
}

impl Default for ListQuery {
    fn default() -> Self {
        ListQuery { criteria: PlayerCriteria::default(), q: String::new(), page_size: PageSize::Rows(10), sort: DEFAULT_SORT, context: UrlParams::new() }
    }
}

impl ListQuery {
    /// From a list URL's query ("pos=DC&ageMax=21&sort=player&sortDir=asc").
    pub fn parse(query: &str, highlighted: &[AttributeKey]) -> ListQuery {
        let p = UrlParams::parse(query.trim_start_matches('?'));
        let mut context = UrlParams::new();
        for k in CONTEXT_PARAMS {
            if let Some(v) = p.get(k).filter(|v| !v.is_empty()) {
                context.set(k, v);
            }
        }
        ListQuery {
            criteria: criteria_from_params(&p),
            q: p.get("q").unwrap_or("").trim().to_string(),
            page_size: parse_page_size(p.get("pageSize")),
            sort: parse_list_sort(&p, highlighted),
            context,
        }
    }

    /// The query a saved filter stores (`buildListQuery` without the page).
    pub fn to_query(&self) -> String {
        let mut p = self.context.clone();
        write_criteria(&mut p, &self.criteria);
        if !self.q.is_empty() {
            p.set("q", &self.q);
        }
        match self.page_size {
            PageSize::Rows(10) => {}
            PageSize::Rows(n) => p.set("pageSize", &n.to_string()),
            PageSize::All => p.set("pageSize", "all"),
        }
        if self.sort != DEFAULT_SORT {
            p.set("sort", &self.sort.key.param());
            p.set("sortDir", self.sort.dir.as_str());
        }
        p.to_string()
    }
}

/// The search terms of a name query: lower case, split on whitespace.
pub fn search_tokens(query: &str) -> Vec<String> {
    query.to_lowercase().split_whitespace().map(str::to_string).collect()
}

/// Space-separated terms are ANDed; each may match any part of the name (`playerMatchesNameSearch`).
pub fn name_matches(lower_name: &str, tokens: &[String]) -> bool {
    tokens.iter().all(|t| lower_name.contains(t.as_str()))
}

/// Natural positions as bits of `PositionSlot as u16`.
pub fn slot_bits(position: &str) -> u16 {
    parse_position_slots(position).iter().fold(0, |bits, s| bits | 1 << (*s as u16))
}

/// What the list needs about each player that no setting changes, computed once per scan.
pub struct ListIndex {
    pub age_bench: Vec<f64>,
    /// Middle of FM's value range, for sorting.
    pub value: Vec<Option<f64>>,
    pub fee: Vec<FeeStatus>,
    pub wage: Vec<Option<f64>>,
    pub slots: Vec<u16>,
    pub lower_names: Vec<String>,
    pub ids: HashMap<String, u32>,
    /// Attributes FM showed as a range or not at all: (ranged, unknown).
    pub estimated: Vec<(u16, u16)>,
    name_rank: OnceLock<Vec<u32>>,
    position_rank: OnceLock<Vec<u32>>,
}

impl ListIndex {
    pub fn new(players: &[Player]) -> ListIndex {
        let n = players.len();
        let mut slot_cache: HashMap<&str, u16> = HashMap::new();
        let mut index = ListIndex {
            age_bench: Vec::with_capacity(n),
            value: Vec::with_capacity(n),
            fee: Vec::with_capacity(n),
            wage: Vec::with_capacity(n),
            slots: Vec::with_capacity(n),
            lower_names: Vec::with_capacity(n),
            ids: HashMap::with_capacity(n),
            estimated: Vec::with_capacity(n),
            name_rank: OnceLock::new(),
            position_rank: OnceLock::new(),
        };
        for (i, p) in players.iter().enumerate() {
            let raw = &p.raw;
            index.age_bench.push(age_benchmark(raw.age as f64));
            index.value.push(transfer_value_sort_key(raw.transfer_value_range.as_deref()));
            index.fee.push(fee_status(raw));
            index.wage.push(weekly_wage(raw));
            index.slots.push(*slot_cache.entry(raw.position.as_str()).or_insert_with(|| slot_bits(&raw.position)));
            index.lower_names.push(raw.player.to_lowercase());
            index.estimated.push(estimated_counts(p));
            // The first player with an ID wins, as `find` did.
            index.ids.entry(raw.unique_id.clone()).or_insert(i as u32);
        }
        index
    }

    pub fn find(&self, id: &str) -> Option<usize> {
        self.ids.get(id).map(|&i| i as usize)
    }

    /// Players whose fee / wage the source does not give, among `rows`.
    pub fn unknown_costs(&self, rows: &[u32]) -> UnknownCostCounts {
        let mut out = UnknownCostCounts::default();
        for &i in rows {
            out.fee += usize::from(self.fee[i as usize] == FeeStatus::Unknown);
            out.wage += usize::from(self.wage[i as usize].is_none());
        }
        out
    }

    fn name_rank(&self, players: &[Player]) -> &[u32] {
        self.name_rank.get_or_init(|| dense_rank(players, |p| p.raw.player.as_str()))
    }

    fn position_rank(&self, players: &[Player]) -> &[u32] {
        self.position_rank.get_or_init(|| dense_rank(players, |p| p.raw.position.as_str()))
    }
}

/// (ranged, unknown) estimated attributes (`EstimatedMark`): unknown cells read 0.
pub fn estimated_counts(p: &Player) -> (u16, u16) {
    match p.raw.estimated_attributes.as_deref() {
        None | Some([]) => (0, 0),
        Some(keys) => {
            let unknown = keys.iter().filter(|&&k| p.raw.attrs[k] == 0).count() as u16;
            (keys.len() as u16 - unknown, unknown)
        }
    }
}

/// Each player's place in name order; names `compare_names` calls equal share a rank, so a stable
/// sort by rank keeps their order as sorting with `compareNames` did.
fn dense_rank(players: &[Player], text: impl Fn(&Player) -> &str) -> Vec<u32> {
    let mut order: Vec<u32> = (0..players.len() as u32).collect();
    order.sort_by(|&a, &b| compare_names(text(&players[a as usize]), text(&players[b as usize])));
    let mut rank = vec![0u32; players.len()];
    let mut r = 0u32;
    for (n, w) in order.iter().enumerate() {
        if n > 0 && compare_names(text(&players[order[n - 1] as usize]), text(&players[*w as usize])).is_ne() {
            r += 1;
        }
        rank[*w as usize] = r;
    }
    rank
}

/// Weighted averages (1-20) now and at PA (NaN without a projection), per scan and profile.
#[derive(Default)]
pub struct Scores {
    pub avg: Vec<f64>,
    pub potential: Vec<f64>,
    pub has_potential: bool,
}

impl Scores {
    pub fn new(players: &[Player], weights: &CompiledWeights) -> Scores {
        let mut has_potential = false;
        let mut avg = Vec::with_capacity(players.len());
        let mut potential = Vec::with_capacity(players.len());
        for p in players {
            avg.push(weights.average(&p.raw.attrs));
            potential.push(match &p.potential {
                Some(proj) => {
                    has_potential = true;
                    weights.average(&proj.attributes)
                }
                None => f64::NAN,
            });
        }
        Scores { avg, potential, has_potential }
    }

    pub fn score(&self, i: usize) -> f64 {
        scale_score(self.avg[i])
    }

    pub fn potential_avg(&self, i: usize) -> Option<f64> {
        let v = self.potential[i];
        (!v.is_nan()).then_some(v)
    }
}

/// The players among `base` that fit the criteria and the name search, in `base`'s order.
pub fn filter_rows(index: &ListIndex, players: &[Player], base: &[u32], c: &PlayerCriteria, tokens: &[String]) -> Vec<u32> {
    let positions = c.positions.iter().fold(0u16, |bits, s| bits | 1 << (*s as u16));
    base.iter()
        .copied()
        .filter(|&i| {
            let i = i as usize;
            if positions != 0 && index.slots[i] & positions == 0 {
                return false;
            }
            let age = players[i].raw.age as f64;
            if c.min_age.is_some_and(|m| age < m) || c.max_age.is_some_and(|m| age > m) {
                return false;
            }
            if let Some(max) = c.max_fee
                && !fee_within(index.fee[i], max, c.include_unknown_fee, Valuation::Mid)
            {
                return false;
            }
            if let Some(max) = c.max_wage {
                match index.wage[i] {
                    None if !c.include_unknown_wage => return false,
                    Some(w) if w > max => return false,
                    _ => {}
                }
            }
            tokens.is_empty() || name_matches(&index.lower_names[i], tokens)
        })
        .collect()
}

/// Sort `rows` (stable, so equal rows keep their order, as Array.prototype.sort does).
pub fn sort_rows(rows: &mut [u32], sort: ListSort, players: &[Player], index: &ListIndex, scores: &Scores) {
    let key: Box<dyn Fn(usize) -> f64 + '_> = match sort.key {
        SortKey::Player => {
            let rank = index.name_rank(players);
            Box::new(move |i| rank[i] as f64)
        }
        SortKey::Position => {
            let rank = index.position_rank(players);
            Box::new(move |i| rank[i] as f64)
        }
        SortKey::Score => Box::new(|i| scale_score(scores.avg[i])),
        SortKey::Delta => Box::new(|i| scores.avg[i]),
        SortKey::VsAge => Box::new(|i| scores.avg[i] / index.age_bench[i]),
        SortKey::Age => Box::new(|i| players[i].raw.age as f64),
        SortKey::Potential => Box::new(|i| scores.potential_avg(i).map_or(-1.0, scale_score)),
        SortKey::Value => Box::new(|i| index.value[i].unwrap_or(-1.0)),
        SortKey::Wage => Box::new(|i| index.wage[i].unwrap_or(-1.0)),
        SortKey::Attr(k) => Box::new(move |i| players[i].raw.attrs[k] as f64),
    };
    let mut keyed: Vec<(f64, u32)> = rows.iter().map(|&i| (key(i as usize), i)).collect();
    let cmp = |a: &(f64, u32), b: &(f64, u32)| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal);
    match sort.dir {
        SortDir::Asc => keyed.sort_by(cmp),
        SortDir::Desc => keyed.sort_by(|a, b| cmp(b, a)),
    }
    for (slot, (_, i)) in rows.iter_mut().zip(keyed) {
        *slot = i;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use scoutreporter_core::fm27::potential::build_players;
    use scoutreporter_core::parser::csv_parser::parse_players_csv;
    use scoutreporter_core::scoring::compute_weighted_average;
    use scoutreporter_core::scouting::criteria::{match_criteria, unknown_cost_counts};
    use scoutreporter_core::{AttributeWeights, WeightEmphasis};

    fn fixture() -> Vec<Player> {
        let csv = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../packages/core/fixtures/attribute-fm27-outfield.csv"));
        build_players(parse_players_csv(csv)).0
    }

    #[test]
    fn list_queries_round_trip_like_the_web_app() {
        let hl = [AttributeKey::Pace];
        let q = ListQuery::parse("pos=DC&slot=DC&role=fm27-cb&ref=12&q=smith&pageSize=all&sort=attr:pace&sortDir=asc", &hl);
        assert_eq!(q.sort, ListSort { key: SortKey::Attr(AttributeKey::Pace), dir: SortDir::Asc });
        assert_eq!(q.page_size, PageSize::All);
        assert_eq!(q.q, "smith");
        assert_eq!(q.context.get("role"), Some("fm27-cb"));
        assert_eq!(q.to_query(), "slot=DC&role=fm27-cb&ref=12&pos=DC&q=smith&pageSize=all&sort=attr%3Apace&sortDir=asc");
        assert_eq!(ListQuery::parse(&q.to_query(), &hl), q);
        assert_eq!(ListQuery::parse("sort=attr:pace", &[]).sort, DEFAULT_SORT);
        assert_eq!(ListQuery::default().to_query(), "");
        assert_eq!(next_sort_from_click(SortKey::Age, DEFAULT_SORT), ListSort { key: SortKey::Age, dir: SortDir::Asc });
        assert_eq!(next_sort_from_click(SortKey::Score, DEFAULT_SORT), ListSort { key: SortKey::Score, dir: SortDir::Asc });
    }

    #[test]
    fn filters_like_core_and_sorts_stably() {
        let players = fixture();
        let index = ListIndex::new(&players);
        let all: Vec<u32> = (0..players.len() as u32).collect();
        for query in ["pos=ST,DC", "ageMax=23&fee=2000000", "fee=500000&feeUnknown=1", "wage=5000", "wage=1000&wageUnknown=1"] {
            let c = criteria_from_params(&UrlParams::parse(query));
            let m = match_criteria(&c);
            let expected: Vec<u32> = all.iter().copied().filter(|&i| m.matches(&players[i as usize].raw)).collect();
            assert_eq!(filter_rows(&index, &players, &all, &c, &[]), expected, "{query}");
        }
        let raws: Vec<_> = players.iter().map(|p| &p.raw).collect();
        assert_eq!(index.unknown_costs(&all), unknown_cost_counts(raws.iter().copied()));

        let weights = AttributeWeights::from_pairs(&[(AttributeKey::Pace, 5.0), (AttributeKey::Finishing, 2.0)]);
        let scores = Scores::new(&players, &CompiledWeights::new(&weights, WeightEmphasis::Squared));
        assert_eq!(scores.avg[3], compute_weighted_average(&players[3], &weights, WeightEmphasis::Squared));

        // Same order as a stable sort with the TypeScript comparators.
        for sort in [
            ListSort { key: SortKey::Score, dir: SortDir::Desc },
            ListSort { key: SortKey::Player, dir: SortDir::Desc },
            ListSort { key: SortKey::Position, dir: SortDir::Asc },
            ListSort { key: SortKey::Age, dir: SortDir::Asc },
            ListSort { key: SortKey::Value, dir: SortDir::Desc },
            ListSort { key: SortKey::Wage, dir: SortDir::Asc },
        ] {
            let mut rows = all.clone();
            sort_rows(&mut rows, sort, &players, &index, &scores);
            let mut expected = all.clone();
            let m = if sort.dir == SortDir::Asc { 1.0 } else { -1.0 };
            expected.sort_by(|&a, &b| {
                let (pa, pb) = (&players[a as usize].raw, &players[b as usize].raw);
                let d = match sort.key {
                    SortKey::Player => compare_names(&pa.player, &pb.player) as i32 as f64,
                    SortKey::Position => compare_names(&pa.position, &pb.position) as i32 as f64,
                    SortKey::Age => pa.age as f64 - pb.age as f64,
                    SortKey::Value => index.value[a as usize].unwrap_or(-1.0) - index.value[b as usize].unwrap_or(-1.0),
                    SortKey::Wage => index.wage[a as usize].unwrap_or(-1.0) - index.wage[b as usize].unwrap_or(-1.0),
                    _ => scale_score(scores.avg[a as usize]) - scale_score(scores.avg[b as usize]),
                };
                (m * d).partial_cmp(&0.0).unwrap()
            });
            assert_eq!(rows, expected, "{sort:?}");
        }
    }
}
