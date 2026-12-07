//! Projecting a player's attributes at their PA (port of fm27/potential.ts).
//!
//! Full-potential projection for FM27, built on the fm-scoring CA cost table. FM's CA is (very nearly)
//! a linear function of the position-weighted attribute sum. With the FM27 cost table, a Hidden
//! Attributes export of 109 goalkeepers gives CA = 0.165 x sum(cost x attribute) - 99 (r = 0.99,
//! RMSE about 2.5 CA). We express that per cost point (A = sum(cost x attr) / sum(cost)), so
//! CA = slope x A + intercept, calibrate it on the imported players when there are enough of them,
//! and use it to find the A a player has at PA. The extra CA is then spread over the attributes that
//! can still grow, each at the rate harvestgreen22's FM27 training test measured for it (see
//! `training.rs`), scaled by its room below 20.

use crate::attributes::{AttrMap, AttributeKey, PHYSICAL_KEYS};
use crate::fm27::ca_costs::PositionGroup;
use crate::fm27::positions::parse_position_groups;
use crate::fm27::training::{
    CoachingGroupId, GK_COACH_KEYS, GrowthProfileId, TestRowId, coaching_group, group_profile, profile_growth,
    training_test,
};
use crate::player::{Player, PlayerAttributes};
use crate::util::js_round;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CaModelSource {
    DatasetPosition,
    Dataset,
    Default,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CaModel {
    /// CA per point of cost-weighted average attribute.
    pub slope: f64,
    pub intercept: f64,
    pub source: CaModelSource,
    pub n: u32,
    pub rmse: Option<f64>,
    pub r: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PotentialProjection {
    pub ca: f64,
    pub pa: f64,
    /// Position groups whose CA costs were blended for this player.
    pub groups: Vec<PositionGroup>,
    pub model: CaModel,
    /// Projected attributes at PA (whole numbers, 1-20).
    pub attributes: AttrMap<u8>,
    /// CA the model predicts for the current attributes (to sanity-check the fit).
    pub predicted_ca: f64,
    /// True when every growable attribute would hit 20 before CA reached PA.
    pub capped: bool,
}

/// Default model: the fit on the FM27 Hidden Attributes GK sample (0.16469 x S - 99.17, sum of costs = 107).
pub fn default_ca_model() -> CaModel {
    CaModel {
        slope: 0.16469 * 107.0,
        intercept: -99.17,
        source: CaModelSource::Default,
        n: 109,
        rmse: Some(2.48),
        r: Some(0.99),
    }
}

const MIN_FIT_SAMPLES: usize = 10;
const MIN_GROUP_R: f64 = 0.8;
const MIN_GLOBAL_R: f64 = 0.7;

/// The global fit and the per-position fits (`CaModelSet`).
#[derive(Clone, Debug, PartialEq)]
pub struct CaModelSet {
    pub global: CaModel,
    by_group: [Option<CaModel>; 10],
}

impl CaModelSet {
    /// Only the global model.
    pub fn new(global: CaModel) -> Self {
        CaModelSet { global, by_group: Default::default() }
    }

    /// The fit for players whose first position group is `g`, if the import had enough of them.
    pub fn by_group(&self, g: PositionGroup) -> Option<&CaModel> {
        self.by_group[g as usize].as_ref()
    }

    pub fn set_group(&mut self, g: PositionGroup, m: Option<CaModel>) {
        self.by_group[g as usize] = m;
    }

    /// The model used for a player whose first position group is `g`.
    pub fn model_for(&self, g: PositionGroup) -> &CaModel {
        self.by_group(g).unwrap_or(&self.global)
    }
}

/// Training never moves these (harvestgreen22's FM27 test: about 0 a season under every schedule).
fn is_fixed(k: AttributeKey) -> bool {
    use AttributeKey::*;
    matches!(k, Determination | Aggression | Bravery | Eccentricity | Punching)
}

/// A blended cost table: (attribute, cost) in first-seen order.
struct CostTable {
    entries: Vec<(AttributeKey, f64)>,
}

struct RatesInfo {
    rates: AttrMap<f64>,
    /// The slowest growth rate above 0 (infinity when nothing grows).
    min_positive: f64,
}

struct PositionInfo {
    groups: Vec<PositionGroup>,
    table: usize,
    /// Rates per physical-rate band (1, 0.75, 0.4).
    rates: [Option<usize>; 3],
}

/// Caches shared by every projection: a big import has only a few hundred distinct position lists.
#[derive(Default)]
struct Cache {
    positions: HashMap<String, Option<usize>>,
    infos: Vec<PositionInfo>,
    tables_by_groups: HashMap<Vec<PositionGroup>, usize>,
    tables: Vec<CostTable>,
    rates_by_key: HashMap<(Vec<PositionGroup>, u64), usize>,
    rates: Vec<RatesInfo>,
}

thread_local! {
    static CACHE: RefCell<Cache> = RefCell::new(Cache::default());
}

impl Cache {
    /// Position groups by position text ("D (C), DM"); None when it names none.
    fn position(&mut self, position: &str) -> Option<usize> {
        if let Some(&i) = self.positions.get(position) {
            return i;
        }
        let groups = parse_position_groups(position);
        let info = if groups.is_empty() {
            None
        } else {
            let table = self.table(&groups);
            self.infos.push(PositionInfo { groups, table, rates: [None; 3] });
            Some(self.infos.len() - 1)
        };
        self.positions.insert(position.to_owned(), info);
        info
    }

    fn table(&mut self, groups: &[PositionGroup]) -> usize {
        if let Some(&i) = self.tables_by_groups.get(groups) {
            return i;
        }
        let mut entries: Vec<(AttributeKey, f64)> = Vec::new();
        let n = groups.len() as f64;
        for g in groups {
            for &(k, c) in g.ca_costs() {
                match entries.iter_mut().find(|(key, _)| *key == k) {
                    Some(e) => e.1 += c / n,
                    None => entries.push((k, 0.0 + c / n)),
                }
            }
        }
        self.tables.push(CostTable { entries });
        self.tables_by_groups.insert(groups.to_vec(), self.tables.len() - 1);
        self.tables.len() - 1
    }

    fn rates_for(&mut self, groups: &[PositionGroup], age: f64) -> usize {
        let is_gk = groups.contains(&PositionGroup::GK);
        let phys = physical_rate(age, is_gk);
        let key = (groups.to_vec(), phys.to_bits());
        if let Some(&i) = self.rates_by_key.get(&key) {
            return i;
        }
        let rates = compute_growth_rates(groups, is_gk, phys);
        let min_positive = rates.0.iter().copied().filter(|&r| r > 0.0).fold(f64::INFINITY, f64::min);
        self.rates.push(RatesInfo { rates, min_positive });
        self.rates_by_key.insert(key, self.rates.len() - 1);
        self.rates.len() - 1
    }

    fn position_rates(&mut self, info: usize, age: f64) -> usize {
        let is_gk = self.infos[info].groups.contains(&PositionGroup::GK);
        let band = match physical_rate(age, is_gk) {
            1.0 => 0,
            0.75 => 1,
            _ => 2,
        };
        if let Some(i) = self.infos[info].rates[band] {
            return i;
        }
        let groups = self.infos[info].groups.clone();
        let i = self.rates_for(&groups, age);
        self.infos[info].rates[band] = Some(i);
        i
    }
}

fn cost_average(attrs: &AttrMap<u8>, table: &CostTable) -> f64 {
    let mut s = 0.0;
    let mut total = 0.0;
    for &(k, c) in &table.entries {
        s += c * attrs[k] as f64;
        total += c;
    }
    if total == 0.0 { 0.0 } else { s / total }
}

fn fit(points: &[(f64, f64)], source: CaModelSource) -> Option<CaModel> {
    let n = points.len();
    if n < 2 {
        return None;
    }
    let nf = n as f64;
    let mx = points.iter().fold(0.0, |a, p| a + p.0) / nf;
    let my = points.iter().fold(0.0, |a, p| a + p.1) / nf;
    let (mut sxx, mut sxy, mut syy) = (0.0, 0.0, 0.0);
    for &(x, y) in points {
        sxx += (x - mx) * (x - mx);
        sxy += (x - mx) * (y - my);
        syy += (y - my) * (y - my);
    }
    if sxx == 0.0 || syy == 0.0 {
        return None;
    }
    let slope = sxy / sxx;
    // Also rejects NaN, like `!(slope > 0)`.
    if slope.is_nan() || slope <= 0.0 {
        return None;
    }
    let intercept = my - slope * mx;
    let r = sxy / (sxx * syy).sqrt();
    let rmse = (points.iter().fold(0.0, |a, &(x, y)| {
        let d = y - (slope * x + intercept);
        a + d * d
    }) / nf)
        .sqrt();
    Some(CaModel { slope, intercept, source, n: n as u32, rmse: Some(rmse), r: Some(r) })
}

/// CA and PA when both are known and above 0.
fn ability(p: &PlayerAttributes) -> Option<(f64, f64)> {
    match (p.current_ability, p.potential_ability) {
        (Some(ca), Some(pa)) if ca > 0 && pa > 0 => Some((ca as f64, pa as f64)),
        _ => None,
    }
}

fn calibrate(cache: &mut Cache, players: &[PlayerAttributes]) -> CaModelSet {
    let mut all: Vec<(f64, f64)> = Vec::new();
    let mut by_group: [Vec<(f64, f64)>; 10] = Default::default();
    for p in players {
        let Some((ca, _)) = ability(p) else { continue };
        let Some(info) = cache.position(&p.position) else { continue };
        let info = &cache.infos[info];
        let x = cost_average(&p.attrs, &cache.tables[info.table]);
        all.push((x, ca));
        by_group[info.groups[0] as usize].push((x, ca));
    }

    let global_fit = if all.len() >= MIN_FIT_SAMPLES { fit(&all, CaModelSource::Dataset) } else { None };
    let global = match global_fit {
        Some(m) if m.r.unwrap_or(0.0) >= MIN_GLOBAL_R => m,
        _ => default_ca_model(),
    };
    let mut set = CaModelSet::new(global);
    for g in PositionGroup::ALL {
        let pts = &by_group[g as usize];
        if pts.len() < MIN_FIT_SAMPLES {
            continue;
        }
        if let Some(m) = fit(pts, CaModelSource::DatasetPosition)
            && m.r.unwrap_or(0.0) >= MIN_GROUP_R
        {
            set.set_group(g, Some(m));
        }
    }
    set
}

/// Calibrate CA = slope x A + intercept on the imported players, falling back to the default fit.
pub fn calibrate_ca_model(players: &[PlayerAttributes]) -> CaModelSet {
    CACHE.with(|c| calibrate(&mut c.borrow_mut(), players))
}

/// Physical attributes develop mostly in the late teens and slow down through the early 20s.
/// Goalkeepers develop about three years longer than outfielders.
fn physical_rate(age: f64, is_goalkeeper: bool) -> f64 {
    let a = if is_goalkeeper { age - 3.0 } else { age };
    if a <= 21.0 {
        1.0
    } else if a <= 24.0 {
        0.75
    } else {
        0.4
    }
}

/// The test's attributes all started at 8, so a season's growth used 1/12 of the room below 20.
const TEST_HEADROOM: f64 = 12.0;

fn compute_growth_rates(groups: &[PositionGroup], is_goalkeeper: bool, phys_rate: f64) -> AttrMap<f64> {
    let tested = training_test(TestRowId::NoTraining).growth();
    let mut season = AttrMap::<f64>::default();
    if is_goalkeeper {
        let balanced = profile_growth(GrowthProfileId::Balanced);
        let coach_trained: Vec<AttributeKey> =
            [CoachingGroupId::PossessionTechnical, CoachingGroupId::PossessionTactical]
                .iter()
                .flat_map(|id| coaching_group(*id).keys.iter().copied())
                .collect();
        let gk_coach_growth = coach_trained.iter().fold(0.0, |a, k| a + balanced[*k]) / coach_trained.len() as f64;
        let fitness = coaching_group(CoachingGroupId::Fitness).keys;
        for k in AttributeKey::ALL {
            season[k] = if GK_COACH_KEYS.contains(&k) {
                gk_coach_growth
            } else if k == AttributeKey::Pace || k == AttributeKey::Acceleration {
                tested[k]
            } else if fitness.contains(&k) {
                balanced[k]
            } else {
                tested[k]
            };
        }
    } else {
        let profiles: Vec<&AttrMap<f64>> =
            groups.iter().filter_map(|g| group_profile(*g)).map(profile_growth).collect();
        for k in AttributeKey::ALL {
            season[k] = profiles.iter().fold(0.0, |a, p| a + p[k]) / profiles.len() as f64;
        }
    }
    let mut rates = AttrMap::<f64>::default();
    for k in AttributeKey::ALL {
        let mut rate = if is_fixed(k) { 0.0 } else { js_max0(season[k]) / TEST_HEADROOM };
        if PHYSICAL_KEYS.contains(&k) {
            rate *= phys_rate;
        }
        rates[k] = rate;
    }
    rates
}

/// `Math.max(0, x)`, which keeps NaN.
#[inline]
fn js_max0(x: f64) -> f64 {
    if x.is_nan() { x } else { x.max(0.0) }
}

/// How fast each attribute grows relative to its room below 20, as a share of that room per season for
/// the test's 18-year-old. Outfielders use the measured growth of the schedule that suits their position
/// (defensive or attacking ball work, blended for multi-position players). Goalkeepers were not tested,
/// so their GK-coached attributes grow like the outfield coach-trained ones, their physicals like the
/// outfield fitness work without the Quickness focus, and everything else like untrained outfielders.
pub fn growth_rates(groups: &[PositionGroup], age: f64) -> AttrMap<f64> {
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        let i = c.rates_for(groups, age);
        c.rates[i].rates
    })
}

fn project(cache: &mut Cache, player: &PlayerAttributes, models: &CaModelSet) -> Option<PotentialProjection> {
    let (ca, pa_raw) = ability(player)?;
    let info_i = cache.position(&player.position)?;
    let rates_i = cache.position_rates(info_i, player.age as f64);
    let info = &cache.infos[info_i];
    let groups = &info.groups;
    let table = &cache.tables[info.table];
    let RatesInfo { rates, min_positive } = &cache.rates[rates_i];

    let model = models.model_for(groups[0]);
    let attrs = &player.attrs;
    let pa = pa_raw.max(ca);
    let current_a = cost_average(attrs, table);
    let target_a = current_a + (pa - ca) / model.slope;

    // The bisection evaluates A(t) about 50 times per player, so it runs on flat arrays in the cost
    // table's order. The arithmetic is the same as cost_average of the grown attributes, term for term.
    const MAX: usize = 47;
    let n = table.entries.len();
    let mut cost = [0.0; MAX];
    let mut value = [0.0; MAX];
    let mut rate = [0.0; MAX];
    let mut room = [0.0; MAX];
    let mut cost_total = 0.0;
    for (i, &(k, c)) in table.entries.iter().enumerate() {
        let v = attrs[k] as f64;
        cost[i] = c;
        value[i] = v;
        rate[i] = rates[k];
        room[i] = (20.0 - v).max(0.0);
        cost_total += c;
    }
    let grown_average = |t: f64| {
        if cost_total == 0.0 {
            return 0.0;
        }
        let mut s = 0.0;
        for i in 0..n {
            s += cost[i] * (value[i] + t * rate[i] * room[i]).min(20.0);
        }
        s / cost_total
    };

    // Solve A(t) = targetA by bisection. A(t) is non-decreasing in t (t is roughly "seasons of the
    // test's development"), and tMax is where every attribute that can grow reaches 20.
    let t_max = if min_positive.is_finite() { 1.0 / min_positive } else { 0.0 };
    let mut t = 0.0;
    let mut capped = false;
    if pa > ca {
        if grown_average(t_max) <= target_a {
            t = t_max;
            capped = true;
        } else {
            let (mut lo, mut hi) = (0.0, t_max);
            for _ in 0..50 {
                let mid = (lo + hi) / 2.0;
                if grown_average(mid) < target_a {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            t = (lo + hi) / 2.0;
        }
    }

    let mut attributes = AttrMap::<u8>::default();
    for k in AttributeKey::ALL {
        let v = attrs[k] as f64;
        let g = (v + t * rates[k] * (20.0 - v).max(0.0)).min(20.0);
        attributes[k] = attrs[k].max(js_round(g) as u8);
    }

    Some(PotentialProjection {
        ca,
        pa,
        groups: groups.clone(),
        model: model.clone(),
        attributes,
        predicted_ca: model.slope * current_a + model.intercept,
        capped,
    })
}

/// The player's attributes at PA, or None without CA/PA or a position.
pub fn project_potential(player: &PlayerAttributes, models: &CaModelSet) -> Option<PotentialProjection> {
    CACHE.with(|c| project(&mut c.borrow_mut(), player, models))
}

/// Projections for an import (`computeDatasetPotentials`). `projections[i]` belongs to `players[i]`.
#[derive(Clone, Debug)]
pub struct DatasetPotentials {
    pub models: CaModelSet,
    pub projections: Vec<Option<PotentialProjection>>,
    /// True when at least one player had CA and PA (i.e. a Hidden Attributes export).
    pub available: bool,
}

impl DatasetPotentials {
    /// Projections by Unique ID (a repeated ID keeps the last row's projection, like the TS Map).
    pub fn by_id<'a>(&'a self, players: &'a [PlayerAttributes]) -> HashMap<&'a str, &'a PotentialProjection> {
        let mut out = HashMap::with_capacity(players.len());
        for (p, proj) in players.iter().zip(&self.projections) {
            if let Some(proj) = proj {
                out.insert(p.unique_id.as_str(), proj);
            }
        }
        out
    }
}

pub fn compute_dataset_potentials(players: &[PlayerAttributes]) -> DatasetPotentials {
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        let models = calibrate(&mut c, players);
        let projections: Vec<_> = players.iter().map(|p| project(&mut c, p, &models)).collect();
        let available = projections.iter().any(Option::is_some);
        DatasetPotentials { models, projections, available }
    })
}

/// Parsed rows to players: projects every player's potential and moves the rows into [`Player`]s.
pub fn build_players(rows: Vec<PlayerAttributes>) -> (Vec<Player>, CaModelSet) {
    let DatasetPotentials { models, projections, .. } = compute_dataset_potentials(&rows);
    let players = rows.into_iter().zip(projections).map(|(raw, potential)| Player { raw, potential }).collect();
    (players, models)
}
