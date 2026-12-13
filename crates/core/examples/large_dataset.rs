//! Port of packages/core/perf/large-dataset.test.ts. A desktop scan holds a whole FM database: 60,000+
//! people. This builds a synthetic import of that size from the squad fixture and runs the per-player
//! passes the screens use (parse, potential, group, list scores, FM27 role scores, name sort, Best XI).
//! Each pass is timed at 6,000 and at 60,000 players: a linear pass takes about 10x as long, so a ratio
//! far above that means something quadratic crept in.
//!
//! Run with `cargo run --release -p scoutreporter-core --example large_dataset`.

use scoutreporter_core::AttributeKey::*;
use scoutreporter_core::best_xi::solver::{XiCandidate, XiOptions, XiResult, XiSlot, solve_best_xi};
use scoutreporter_core::fm27::player_scores::fm27_player_scores;
use scoutreporter_core::fm27::potential::compute_dataset_potentials;
use scoutreporter_core::parser::csv_parser::parse_players_csv;
use scoutreporter_core::scoring::{compute_weighted_average, compute_weighted_average_of, scale_score};
use scoutreporter_core::text::compare_names;
use scoutreporter_core::weights::{AttributeWeights, WeightEmphasis};
use scoutreporter_core::{Player, PlayerAttributes};
use std::hint::black_box;
use std::time::Instant;

const PASSES: [&str; 7] = ["parse", "potential", "group", "list scores", "role scores", "name sort", "best xi"];

struct Fixture {
    header: String,
    rows: Vec<String>,
    base: Vec<PlayerAttributes>,
}

fn load() -> Fixture {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../packages/core/fixtures/squad-hidden.csv");
    let raw = std::fs::read_to_string(path).expect("squad-hidden.csv");
    let fixture = raw.strip_prefix('\u{feff}').unwrap_or(&raw);
    let mut lines = fixture.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).filter(|l| !l.trim().is_empty());
    let header = lines.next().unwrap().to_string();
    let rows: Vec<String> = lines.map(str::to_string).collect();
    let base = parse_players_csv(fixture);
    assert_eq!(base.len(), rows.len());
    Fixture { header, rows, base }
}

/// A CSV with `n` players: the fixture's rows repeated with fresh IDs and names. Cells can be quoted
/// and contain commas, so the values are replaced in the row text rather than by column.
fn synthetic_csv(f: &Fixture, n: usize) -> String {
    let mut out = String::with_capacity(f.header.len() + n * (f.rows[0].len() + 16));
    out.push_str(&f.header);
    for i in 0..n {
        let k = i % f.rows.len();
        let row = f.rows[k].replacen(&f.base[k].unique_id, &(3_000_000_000u64 + i as u64).to_string(), 1).replacen(
            &f.base[k].player,
            &format!("{} {i}", f.base[k].player),
            1,
        );
        out.push('\n');
        out.push_str(&row);
    }
    out
}

fn run(f: &Fixture, n: usize) -> [f64; 7] {
    let mut t = [0.0; 7];
    let mut time = |i: usize, start: Instant| t[i] = start.elapsed().as_secs_f64() * 1000.0;
    let weights = AttributeWeights::from_pairs(&[
        (Pace, 5.0),
        (Acceleration, 5.0),
        (Stamina, 4.0),
        (Anticipation, 3.0),
        (Finishing, 2.0),
    ]);

    let csv = synthetic_csv(f, n);
    let s = Instant::now();
    let parsed = parse_players_csv(&csv);
    time(0, s);
    assert_eq!(parsed.len(), n);

    let s = Instant::now();
    let potentials = compute_dataset_potentials(&parsed);
    time(1, s);

    let s = Instant::now();
    let players: Vec<Player> =
        parsed.into_iter().zip(potentials.projections).map(|(raw, potential)| Player { raw, potential }).collect();
    time(2, s);

    let s = Instant::now();
    let list: Vec<(f64, Option<f64>)> = players
        .iter()
        .map(|p| {
            (
                scale_score(compute_weighted_average(p, &weights, WeightEmphasis::Squared)),
                p.potential
                    .as_ref()
                    .map(|pr| compute_weighted_average_of(&pr.attributes, &weights, WeightEmphasis::Squared)),
            )
        })
        .collect();
    time(3, s);
    black_box(list);

    let s = Instant::now();
    let role_scores: Vec<_> = players.iter().map(fm27_player_scores).collect();
    time(4, s);

    let s = Instant::now();
    let mut sorted: Vec<&Player> = players.iter().collect();
    sorted.sort_by(|a, b| compare_names(&a.raw.player, &b.raw.player));
    time(5, s);
    black_box(sorted);

    let s = Instant::now();
    let candidates: Vec<XiCandidate> = players
        .iter()
        .enumerate()
        .map(|(i, p)| XiCandidate {
            id: p.raw.unique_id.clone(),
            score: role_scores[i].best.score,
            cost: (i % 97) as f64 * 100_000.0,
        })
        .collect();
    let keys: Vec<String> = (0..6).map(|s| format!("S{s}")).collect();
    let lists: Vec<Vec<XiCandidate>> = (0..6)
        .map(|s| candidates.iter().enumerate().filter(|(i, _)| i % 6 == s).map(|(_, c)| c.clone()).collect())
        .collect();
    let slots: Vec<XiSlot> = (0..11).map(|s| XiSlot { key: &keys[s % 6], candidates: &lists[s % 6] }).collect();
    let res = solve_best_xi(
        &slots,
        &XiOptions { max_budget: Some(30_000_000.0), time_limit_ms: Some(2_000.0), ..Default::default() },
    );
    assert!(matches!(res, XiResult::Ok { .. }), "best xi: {res:?}");
    time(6, s);
    t
}

fn main() {
    let f = load();
    run(&f, 600); // warm up
    let small = run(&f, 6_000);
    let large = run(&f, 60_000);
    let total: f64 = large.iter().sum();
    let report: Vec<String> =
        PASSES.iter().enumerate().map(|(i, name)| format!("{name}: {:.0}ms -> {:.0}ms", small[i], large[i])).collect();
    let report = report.join(", ");
    println!("60k import: {total:.0}ms total ({report})");
    for (i, name) in PASSES.iter().enumerate() {
        // 10x the players: linear is ~10x. Allow noise and n log n, but not n^2 (100x).
        if large[i] > 200.0 {
            assert!(large[i] / small[i].max(1.0) < 30.0, "{name} looks super-linear: {report}");
        }
    }
    assert!(total < 60_000.0, "60k import took {total:.0}ms");
}
