//! compare_names against ICU: name pairs from every fixture (and some hard cases), with the sign
//! `new Intl.Collator("en", { sensitivity: "base" }).compare` gave for each.
use scoutreporter_core::text::compare_names;
use std::cmp::Ordering;

#[test]
fn matches_icu_on_fixture_names() {
    let pairs: Vec<(String, String, i32)> = serde_json::from_str(include_str!("icu_name_pairs.json")).unwrap();
    let mut bad = 0;
    for (a, b, sign) in &pairs {
        let got = match compare_names(a, b) {
            Ordering::Less => -1,
            Ordering::Equal => 0,
            Ordering::Greater => 1,
        };
        if got != *sign {
            bad += 1;
            if bad < 30 {
                eprintln!("{a:?} vs {b:?}: ICU {sign}, got {got}");
            }
        }
    }
    assert_eq!(bad, 0, "{bad} of {} pairs differ", pairs.len());
}
