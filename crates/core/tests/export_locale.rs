//! Port of parser/export-locale.test.ts.

mod common;
use common::fixture;
use indexmap::IndexMap;
use scoutreporter_core::AttributeKey::*;
use scoutreporter_core::PlayerAttributes;
use scoutreporter_core::best_xi::money::{TransferValue, parse_transfer_value, parse_weekly_wage};
use scoutreporter_core::parser::csv_parser::parse_players_csv;
use scoutreporter_core::parser::csv_utils::{csv_lines, detect_delimiter, split_csv_line};
use scoutreporter_core::parser::export_locale::{
    HeaderTarget, LanguageTerms, MoneyPeriod, MoneyTerms, TermMap, detect_export_language, english_export,
    english_money, english_picked, english_position, header_key, languages,
};
use scoutreporter_core::position_slots::parse_position_slots;
use scoutreporter_core::squad::squad_fields::{SquadFields, is_picked_to_start, parse_squad_fields, status_tier};
use scoutreporter_core::staff::staff_parser::parse_staff_csv;
use std::collections::{BTreeSet, HashMap};

fn lang(name: &str) -> &'static LanguageTerms {
    &languages()[name]
}

fn terms(pairs: &[(&str, &str)]) -> TermMap {
    pairs.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
}

fn money(units: &[(&str, &str)], periods: &[(&str, &str, bool)]) -> MoneyTerms {
    MoneyTerms {
        units: units.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(),
        periods: periods
            .iter()
            .map(|(t, p, prefix)| MoneyPeriod { text: t.to_string(), period: p.to_string(), prefix: *prefix })
            .collect(),
    }
}

fn range(low: f64, high: f64) -> TransferValue {
    TransferValue::Range { low, high }
}

fn first_line_cells(csv: &str) -> Vec<String> {
    let first = csv_lines(csv).next().unwrap();
    split_csv_line(first, detect_delimiter(first))
}

#[test]
fn english_exports_come_back_unchanged() {
    for name in [
        "attribute.csv",
        "attribute-fm27.csv",
        "attribute-fm27-hidden.csv",
        "squad.csv",
        "squad-hidden.csv",
        "staff.csv",
    ] {
        let csv = fixture(name);
        assert_eq!(detect_export_language(&first_line_cells(&csv)), None, "{name}");
        assert_eq!(english_export(&csv), csv.as_str(), "{name}");
    }
}

const FOLDERS: [&str; 8] = ["de", "fr", "es", "it", "da", "sv", "nb", "ko"];

/// Real exports of the same save from FM in German, French, Spanish, Italian, Danish, Swedish,
/// Norwegian and Korean (fixtures/de, /fr, ..., /ko).
#[test]
fn player_exports_fm27_hidden_attributes_view_read_like_an_english_one() {
    for folder in FOLDERS {
        let players = parse_players_csv(&fixture(&format!("{folder}/attribute-fm27-hidden.csv")));
        assert_eq!(players.len(), 58, "{folder}");
        for p in &players {
            assert!(!p.player.is_empty(), "name");
            assert!(p.current_ability.is_some() && p.potential_ability.is_some(), "{folder} {} CA/PA", p.player);
            assert!(
                p.attr(Finishing) > 0 && p.attr(Pace) > 0 && p.attr(Decisions) > 0 && p.attr(Handling) > 0,
                "{folder} {} attributes",
                p.player
            );
            assert!(!parse_position_slots(&p.position).is_empty(), "{folder} {} position \"{}\"", p.player, p.position);
        }
        let seth = players.iter().find(|p| p.player == "Seth Beekink").unwrap();
        assert_eq!(seth.position, "M (C), AM (LC)", "{folder}");
        assert_eq!(seth.current_ability, Some(101));
        assert_eq!(seth.professionalism, Some(15));
        assert_eq!(seth.attr(Crossing), 9);
        assert_eq!(seth.attr(AerialReach), 2);
        assert!(seth.eu_national);
        assert_eq!(parse_weekly_wage(seth.wage.as_deref()), Some(675.0), "{folder}");
        assert_eq!(
            parse_transfer_value(seth.transfer_value_range.as_deref()),
            range(140_000.0, 1_400_000.0),
            "{folder}"
        );
    }
}

#[test]
fn staff_exports_read_their_rating_words_and_headers() {
    for folder in FOLDERS {
        let res = parse_staff_csv(&fixture(&format!("{folder}/staff.csv")));
        assert!(res.is_staff_export, "{folder}");
        assert_eq!(res.columns.len(), 22, "{folder}");
        assert_eq!(res.staff.len(), 40, "{folder}");
        let edu = res.staff.iter().find(|s| s.name == "Edu Antequera").unwrap();
        assert_eq!(edu.unique_id, "2000583973");
        assert!(edu.eu_national);
        use scoutreporter_core::staff::staff_attributes::StaffAttributeKey as K;
        let word = |k: K| edu.attributes[k].map(|r| r.band.word);
        assert_eq!(word(K::JudgingStaffAbility), Some("Average"), "{folder}");
        assert_eq!(word(K::JudgingPotentialAbility), Some("Reasonable"), "{folder}");
        assert_eq!(word(K::JudgingCurrentAbility), Some("Competent"), "{folder}");
        assert_eq!(word(K::ManManagement), Some("Very Good"), "{folder}");
        assert_eq!(word(K::Goalkeeping), Some("Unsuited"), "{folder}");
        for s in &res.staff {
            for &key in &res.columns {
                assert!(s.attributes[key].is_some(), "{folder} {} {key}", s.name);
            }
        }
    }
}

/// Fields shown as exported (foot words, expiry, money) cleared, to compare the rest.
fn display(p: &PlayerAttributes) -> PlayerAttributes {
    PlayerAttributes {
        right_foot: String::new(),
        left_foot: String::new(),
        expires: String::new(),
        transfer_value_range: None,
        wage: None,
        ..p.clone()
    }
}

fn wages_close(a: Option<f64>, b: Option<f64>, what: &str) {
    match (a, b) {
        (Some(a), Some(b)) => assert!((a - b).abs() <= b * 0.01, "{what}: {a} / {b}"),
        _ => assert_eq!(a, b, "{what}"),
    }
}

#[test]
fn the_german_and_the_other_exports_of_the_same_save_read_the_same() {
    let de_players = parse_players_csv(&fixture("de/attribute-fm27-hidden.csv"));
    let de: HashMap<&str, &PlayerAttributes> = de_players.iter().map(|p| (p.unique_id.as_str(), p)).collect();
    let de_staff = parse_staff_csv(&fixture("de/staff.csv")).staff;
    for folder in ["fr", "es", "it", "da", "sv", "nb", "ko"] {
        let mut compared = 0;
        for p in parse_players_csv(&fixture(&format!("{folder}/attribute-fm27-hidden.csv"))) {
            let Some(other) = de.get(p.unique_id.as_str()) else { continue };
            compared += 1;
            assert_eq!(display(&p), display(other), "{folder} {}", p.player);
            wages_close(
                parse_weekly_wage(p.wage.as_deref()),
                parse_weekly_wage(other.wage.as_deref()),
                &format!("{folder} {} wage", p.player),
            );
        }
        assert_eq!(compared, 57, "{folder}");

        for s in parse_staff_csv(&fixture(&format!("{folder}/staff.csv"))).staff {
            let german = de_staff.iter().find(|g| g.unique_id == s.unique_id).unwrap();
            for (key, rating) in s.attributes.iter() {
                let g = german.attributes[key].map(|r| r.band.word);
                // French FM writes Outstanding and Elite both as "Exceptionnel": read as Outstanding.
                let word = if folder == "fr" && g == Some("Elite") { Some("Outstanding") } else { g };
                assert_eq!(rating.map(|r| r.band.word), word, "{folder} {} {key}", s.name);
            }
        }
    }
}

#[test]
fn transfer_values_read_the_same_in_the_spanish_and_korean_money_formats() {
    let french = parse_players_csv(&fixture("fr/attribute-fm27-hidden.csv"));
    for folder in ["es", "ko"] {
        let players = parse_players_csv(&fixture(&format!("{folder}/attribute-fm27-hidden.csv")));
        assert_eq!(players.len(), 58);
        for p in &players {
            let fr = french.iter().find(|f| f.unique_id == p.unique_id).unwrap();
            assert_eq!(
                parse_transfer_value(p.transfer_value_range.as_deref()),
                parse_transfer_value(fr.transfer_value_range.as_deref()),
                "{folder} {}: {:?}",
                p.player,
                p.transfer_value_range
            );
        }
    }
}

#[test]
fn positions_and_money_in_other_languages() {
    let fr_roles = terms(&[("GB", "GK"), ("MO", "AM"), ("BT", "ST"), ("MD", "DM")]);
    let fr_sides = terms(&[("D", "R"), ("G", "L")]);
    assert_eq!(english_position("MO (DG), BT (C)", &fr_roles, &fr_sides), "AM (RL), ST (C)");
    assert_eq!(english_position("D/MD (C)", &fr_roles, &fr_sides), "D/DM (C)");
    assert_eq!(english_position("GB", &fr_roles, &fr_sides), "GK");

    let es = money(&[("m", "K"), ("Mil.M", "B")], &[("p/s", "p/w", false)]);
    assert_eq!(english_money("€140m - €1,4M", &es), "€140K - €1,4M");
    assert_eq!(english_money("€3,5m p/s", &es), "€3,5K p/w");
    let ko = money(&[("천", "K")], &[("주급", "p/w", true)]);
    assert_eq!(english_money("주급 €3천", &ko), "€3K p/w");
    let ko_myriad =
        money(&[("천", "K"), ("백만", "M"), ("만", "10000"), ("억", "100000000")], &[("주급", "p/w", true)]);
    assert_eq!(english_money("€14만 - €140만", &ko_myriad), "€140K - €1.4M");
    assert_eq!(english_money("주급 €1.47만", &ko_myriad), "€14.7K p/w");
    assert_eq!(english_money("€3백만", &ko_myriad), "€3M");
    assert_eq!(english_money("€1.2억", &ko_myriad), "€120M");
    // A dot before exactly three digits groups thousands: 1,200 x 10,000.
    assert_eq!(english_money("€1.200만 - €1.450만", &ko_myriad), "€12M - €14.5M");
    assert_eq!(english_money("€5000 - €5.5만", &ko_myriad), "€5000 - €55K");
    let de = money(&[("Mio.", "M")], &[("/W.", "p/w", false)]);
    assert_eq!(english_money("€1.5Mio. \u{2013} €3Mio.", &de), "€1.5M - €3M");
    assert_eq!(parse_weekly_wage(Some(&english_money("€3K/W.", &de))), Some(3000.0));
}

/// The English fixtures with their headers (and staff ratings) written the way FM writes them in
/// `language` must parse to exactly what the English ones do.
fn localise(csv: &str, language: &str, ratings: bool) -> String {
    let t = lang(language);
    let mut local: HashMap<String, Vec<String>> = HashMap::new();
    for (word, english) in &t.headers {
        let targets: Vec<&String> = match english {
            HeaderTarget::One(e) => vec![e],
            HeaderTarget::Many(es) => es.iter().collect(),
        };
        for e in targets {
            local.entry(e.clone()).or_default().push(word.clone());
        }
    }
    let mut rating: HashMap<String, String> = HashMap::new();
    if ratings {
        for (word, english) in &t.ratings {
            rating.insert(english.clone(), word.clone());
        }
    }
    let lines: Vec<&str> = csv_lines(csv).collect();
    let delimiter = detect_delimiter(lines[0]);
    let d = delimiter.as_char();
    let header: Vec<String> = split_csv_line(lines[0], delimiter)
        .into_iter()
        .map(|h| local.get(&header_key(&h)).and_then(|w| w.first().cloned()).unwrap_or(h))
        .collect();
    let rows: Vec<Vec<String>> = lines[1..]
        .iter()
        .map(|l| split_csv_line(l, delimiter).into_iter().map(|c| rating.get(&c).cloned().unwrap_or(c)).collect())
        .collect();
    let quote = |c: &String| if c.contains(d) { format!("\"{c}\"") } else { c.clone() };
    std::iter::once(header)
        .chain(rows)
        .map(|r| r.iter().map(quote).collect::<Vec<_>>().join(&d.to_string()))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn every_language_an_export_with_fms_headers_reads_like_the_english_one() {
    let players = fixture("attribute-fm27-hidden.csv");
    let english_header =
        players.split('\n').next().unwrap().trim_end_matches('\r').trim_start_matches('\u{feff}').to_string();
    let without_money = |csv: &str| -> Vec<PlayerAttributes> {
        parse_players_csv(csv)
            .into_iter()
            .map(|p| PlayerAttributes { wage: None, transfer_value_range: None, ..p })
            .collect()
    };
    let english_players = without_money(&players);
    let staff = fixture("staff.csv");
    let english_staff = parse_staff_csv(&staff).staff;
    for language in languages().keys() {
        let local_players = localise(&players, language, false);
        if local_players.split('\n').next().unwrap() != english_header {
            // Money is left out: the English amounts are not how another language writes them.
            assert_eq!(without_money(&local_players), english_players, "{language}");
        }
        assert_eq!(parse_staff_csv(&localise(&staff, language, true)).staff, english_staff, "{language}");
    }
}

/// FM's Squad screen in each language (screenshots of the same squad): positions, the Picked column's
/// bench spots and the squad statuses as FM shows them, and what they are in English.
struct Screen {
    positions: &'static [(&'static str, &'static str)],
    bench: &'static [&'static str],
    statuses: &'static [(&'static str, &'static str)],
}

const SQUAD_SCREEN: [(&str, Screen); 9] = [
    (
        "Dansk",
        Screen {
            positions: &[
                ("Mm", "GK"),
                ("F/WB (H)", "D/WB (R)"),
                ("F (VC)", "D (LC)"),
                ("F/WB/M (V)", "D/WB/M (L)"),
                ("OM (H)", "AM (R)"),
                ("An (C)", "ST (C)"),
                ("M/OM (HV)", "M/AM (RL)"),
            ],
            bench: &["U"],
            statuses: &[
                ("Vigtig spiller", "Important Player"),
                ("Stjernespiller", "Star Player"),
                ("Udkantsspiller", "Fringe Player"),
                ("Banebrydende talent", "Breakthrough Prospect"),
                ("Pokalmålmand", "Cup Goalkeeper"),
                ("Trupspiller", "Squad Player"),
                ("Fremtidigt talent", "Future Prospect"),
            ],
        },
    ),
    (
        "Deutsch",
        Screen {
            positions: &[
                ("TW", "GK"),
                ("V/FV (R)", "D/WB (R)"),
                ("V (LZ)", "D (LC)"),
                ("V/FV/M (L)", "D/WB/M (L)"),
                ("OM (R)", "AM (R)"),
                ("ST (Z)", "ST (C)"),
                ("M/OM (RL)", "M/AM (RL)"),
            ],
            bench: &["E1", "E15"],
            statuses: &[
                ("Schlüsselspieler", "Important Player"),
                ("Starspieler", "Star Player"),
                ("Ergänzungsspieler", "Fringe Player"),
                ("Talent vor Durchbruch", "Breakthrough Prospect"),
                ("Pokaltorhüter", "Cup Goalkeeper"),
                ("Rotationsspieler", "Squad Player"),
                ("Perspektivspieler", "Future Prospect"),
                ("Verliehen", "Out On Loan"),
            ],
        },
    ),
    (
        "Español",
        Screen {
            positions: &[
                ("POR", "GK"),
                ("DF/CR (D)", "D/WB (R)"),
                ("DF (IC)", "D (LC)"),
                ("MC", "DM"),
                ("MP (D)", "AM (R)"),
                ("DL (C)", "ST (C)"),
                ("ME/MP (DI)", "M/AM (RL)"),
            ],
            bench: &["S1"],
            statuses: &[
                ("Jugador importante", "Important Player"),
                ("Jugador estrella", "Star Player"),
                ("Jugador secundario", "Fringe Player"),
                ("Jugador de plantilla", "Squad Player"),
                ("Futura promesa", "Future Prospect"),
            ],
        },
    ),
    (
        "Français",
        Screen {
            positions: &[
                ("GB", "GK"),
                ("D/AL (D)", "D/WB (R)"),
                ("D (GC)", "D (LC)"),
                ("MD", "DM"),
                ("MO (D)", "AM (R)"),
                ("BT (C)", "ST (C)"),
                ("M/MO (DG)", "M/AM (RL)"),
            ],
            bench: &["R1", "R7"],
            statuses: &[
                ("Joueur important", "Important Player"),
                ("Joueur Vedette", "Star Player"),
                ("Joueur secondaire", "Fringe Player"),
                ("Gardien en coupe", "Cup Goalkeeper"),
                ("Joueur de rotation", "Squad Player"),
                ("Joueur prometteur", "Future Prospect"),
            ],
        },
    ),
    (
        "Italiano",
        Screen {
            positions: &[
                ("Por", "GK"),
                ("D/Est (D)", "D/WB (R)"),
                ("D (SC)", "D (LC)"),
                ("M", "DM"),
                ("T (D)", "AM (R)"),
                ("P (C)", "ST (C)"),
                ("M, C (C)", "DM, M (C)"),
                ("C/T (DS)", "M/AM (RL)"),
            ],
            bench: &["S1"],
            statuses: &[
                ("Giocatore importante", "Important Player"),
                ("Stella", "Star Player"),
                ("Giocatore marginale", "Fringe Player"),
                ("Potenziale campione", "Breakthrough Prospect"),
                ("Portiere di coppa", "Cup Goalkeeper"),
                ("Elemento della rosa", "Squad Player"),
                ("Giovane promessa", "Future Prospect"),
                ("Fuori in prestito", "Out On Loan"),
            ],
        },
    ),
    (
        "Norsk",
        Screen {
            positions: &[
                ("KEE", "GK"),
                ("F/VB (H)", "D/WB (R)"),
                ("F (VS)", "D (LC)"),
                ("OM (H)", "AM (R)"),
                ("SP (S)", "ST (C)"),
                ("DM, M (S)", "DM, M (C)"),
                ("M/OM (HV)", "M/AM (RL)"),
            ],
            bench: &["R1"],
            statuses: &[
                ("Viktig spiller", "Important Player"),
                ("Stjernespiller", "Star Player"),
                ("Perifer spiller", "Fringe Player"),
                ("Gjennombruddstalent", "Breakthrough Prospect"),
                ("Cupkeeper", "Cup Goalkeeper"),
                ("Stallspiller", "Squad Player"),
                ("Framtidstalent", "Future Prospect"),
                ("På utlån", "Out On Loan"),
            ],
        },
    ),
    (
        "Svenska",
        Screen {
            positions: &[
                ("Mål", "GK"),
                ("B/YB (H)", "D/WB (R)"),
                ("B (VC)", "D (LC)"),
                ("OM (H)", "AM (R)"),
                ("A (C)", "ST (C)"),
                ("M/OM (HV)", "M/AM (RL)"),
            ],
            bench: &["A1"],
            statuses: &[
                ("Viktig spelare", "Important Player"),
                ("Stjärnspelare", "Star Player"),
                ("Rotationsspelare", "Fringe Player"),
                ("Genombrottslöfte", "Breakthrough Prospect"),
                ("Cupmålvakt", "Cup Goalkeeper"),
                ("Truppmedlem", "Squad Player"),
                ("Framtidslöfte", "Future Prospect"),
                ("Utlånad", "Out On Loan"),
            ],
        },
    ),
    (
        "한국어",
        Screen {
            positions: &[("GK", "GK"), ("D/WB (R)", "D/WB (R)"), ("AM (LC)", "AM (LC)"), ("ST (C)", "ST (C)")],
            bench: &["S1"],
            statuses: &[
                ("중요 선수", "Important Player"),
                ("인기 선수", "Star Player"),
                ("비주전 선수", "Fringe Player"),
                ("눈부신 유망주", "Breakthrough Prospect"),
                ("컵 골키퍼", "Cup Goalkeeper"),
                ("선수단 선수", "Squad Player"),
                ("미래의 유망주", "Future Prospect"),
                ("임대 중", "Out On Loan"),
            ],
        },
    ),
    (
        "简体中文",
        Screen {
            positions: &[
                ("门将", "GK"),
                ("后卫/翼卫 (右)", "D/WB (R)"),
                ("后卫 (左中)", "D (LC)"),
                ("前腰 (右)", "AM (R)"),
                ("前锋 (中)", "ST (C)"),
                ("中场/前腰 (右左)", "M/AM (RL)"),
                ("后腰, 中场 (中)", "DM, M (C)"),
            ],
            bench: &["补1", "补12"],
            statuses: &[
                ("重要球员", "Important Player"),
                ("明星球员", "Star Player"),
                ("边缘球员", "Fringe Player"),
                ("突破新星", "Breakthrough Prospect"),
                ("有用一员", "Squad Player"),
                ("未来之星", "Future Prospect"),
                ("外租中", "Out On Loan"),
                ("首选门将", "First-Choice Goalkeeper"),
                ("年轻球员", "Youngster"),
            ],
        },
    ),
];

fn picked(p: String) -> SquadFields {
    SquadFields { picked: Some(p), ..Default::default() }
}

fn is_bench_like(s: &str) -> bool {
    s.starts_with('S') && s[1..].bytes().all(|b| b.is_ascii_digit())
}

#[test]
fn squad_screens_positions_bench_spots_and_squad_statuses() {
    for (language, screen) in &SQUAD_SCREEN {
        let t = lang(language);
        for (shown, english) in screen.positions {
            assert_eq!(english_position(shown, &t.roles, &t.sides), *english, "{language} {shown}");
            // Picked at a position: a position, and a starter.
            let p = english_picked(shown.split(',').next().unwrap().trim(), &t.roles, &t.sides);
            assert!(is_picked_to_start(Some(&picked(p))), "{language} {shown} is a starter");
        }
        for spot in screen.bench {
            let p = english_picked(spot, &t.roles, &t.sides);
            assert!(is_bench_like(&p), "{language} {spot}: {p}");
            assert!(!is_picked_to_start(Some(&picked(p))), "{language} {spot} is the bench");
        }
        for (shown, english) in screen.statuses {
            let got = t.statuses.get(&shown.to_lowercase()).map(String::as_str);
            assert_eq!(got, Some(*english), "{language} {shown}");
            assert_eq!(status_tier(got), status_tier(Some(english)), "{language} {shown}");
        }
    }
}

/// The English Squad export with FM's headers and squad statuses in `language`.
fn localise_squad(csv: &str, language: &str) -> String {
    let t = lang(language);
    let mut header: HashMap<String, String> = HashMap::new();
    for (word, english) in &t.headers {
        let targets: Vec<&String> = match english {
            HeaderTarget::One(e) => vec![e],
            HeaderTarget::Many(es) => es.iter().collect(),
        };
        for e in targets {
            header.entry(e.clone()).or_insert_with(|| word.clone());
        }
    }
    let mut status: HashMap<String, String> = HashMap::new();
    for (word, english) in &t.statuses {
        status.entry(english.clone()).or_insert_with(|| word.clone());
    }
    let lines: Vec<&str> = csv_lines(csv).collect();
    let delimiter = detect_delimiter(lines[0]);
    let d = delimiter.as_char();
    let heads = split_csv_line(lines[0], delimiter);
    let playing_time = heads.iter().position(|h| header_key(h) == "playingtime");
    let rows: Vec<Vec<String>> = lines[1..]
        .iter()
        .map(|l| {
            split_csv_line(l, delimiter)
                .into_iter()
                .enumerate()
                .map(
                    |(i, c)| {
                        if Some(i) == playing_time { status.get(&c.to_lowercase()).cloned().unwrap_or(c) } else { c }
                    },
                )
                .collect()
        })
        .collect();
    let quote = |c: &String| if c.contains(d) { format!("\"{c}\"") } else { c.clone() };
    let heads: Vec<String> =
        heads.iter().map(|h| header.get(&header_key(h)).cloned().unwrap_or_else(|| h.clone())).collect();
    std::iter::once(heads)
        .chain(rows)
        .map(|r| r.iter().map(quote).collect::<Vec<_>>().join(&d.to_string()))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn every_language_a_squad_export_with_fms_headers_and_statuses_reads_like_the_english_one() {
    type Tier = (String, String, Option<f64>, Option<f64>);
    let squad = |csv: &str| -> (String, Vec<Tier>) {
        let parsed = parse_squad_fields(csv);
        let tiers = parsed
            .by_id
            .iter()
            .map(|(id, f)| {
                (
                    id.clone(),
                    format!("{:?}", status_tier(f.playing_time.as_deref())),
                    f.ability_stars,
                    f.potential_stars,
                )
            })
            .collect();
        (format!("{:?}", parsed.columns), tiers)
    };
    // Money and positions are written differently in each language (tested above).
    let players = |csv: &str| -> Vec<PlayerAttributes> {
        parse_players_csv(csv)
            .into_iter()
            .map(|p| PlayerAttributes { wage: None, transfer_value_range: None, position: String::new(), ..p })
            .collect()
    };
    for name in ["squad.csv", "squad-hidden.csv"] {
        let english = fixture(name);
        let english_squad = squad(&english);
        let english_players = players(&english);
        for language in languages().keys() {
            let local = localise_squad(&english, language);
            assert_eq!(squad(&local), english_squad, "{language} {name} squad fields");
            assert_eq!(players(&local), english_players, "{language} {name} players");
        }
    }
}

/// Exports from a Chinese FM (fixtures/zh): FM27 Hidden Attributes, Staff, and FM's default Squad view.
#[test]
fn a_chinese_player_export_reads_like_an_english_one() {
    let csv = fixture("zh/attribute-fm27-hidden.csv");
    assert!(csv.contains('\u{200b}'), "the fixture keeps FM's zero-width spaces");
    let players = parse_players_csv(&csv);
    assert_eq!(players.len(), 730);
    for p in &players {
        assert!(!p.player.is_empty(), "name");
        assert!(p.current_ability.is_some() && p.potential_ability.is_some(), "{} CA/PA", p.player);
        assert!(
            p.attr(Finishing) > 0 && p.attr(Pace) > 0 && p.attr(Decisions) > 0 && p.attr(Handling) > 0,
            "{} attributes",
            p.player
        );
        assert!(!parse_position_slots(&p.position).is_empty(), "{} position \"{}\"", p.player, p.position);
    }
    let nazim = players.iter().find(|p| p.unique_id == "2002476838").unwrap();
    assert_eq!(nazim.position, "DM, AM (C)");
    assert_eq!(nazim.current_ability, Some(91));
    assert_eq!(nazim.potential_ability, Some(102));
    assert_eq!(nazim.professionalism, Some(13));
    assert!(nazim.eu_national);
    assert_eq!(parse_weekly_wage(nazim.wage.as_deref()), Some(120.0));
    assert_eq!(parse_transfer_value(nazim.transfer_value_range.as_deref()), range(150_000.0, 1_500_000.0));
}

#[test]
fn a_chinese_staff_export_reads_its_rating_words_and_headers() {
    use scoutreporter_core::staff::staff_attributes::StaffAttributeKey as K;
    let res = parse_staff_csv(&fixture("zh/staff.csv"));
    assert!(res.is_staff_export);
    assert_eq!(res.columns.len(), 22);
    assert_eq!(res.staff.len(), 3);
    let ross = res.staff.iter().find(|s| s.unique_id == "2002259880").unwrap();
    assert!(!ross.eu_national);
    let word = |k: K| ross.attributes[k].map(|r| r.band.word);
    assert_eq!(word(K::JudgingStaffAbility), Some("Competent"));
    assert_eq!(word(K::JudgingPotentialAbility), Some("Average"));
    assert_eq!(word(K::JudgingCurrentAbility), Some("Outstanding"));
    assert_eq!(word(K::AnalysingData), Some("Elite"));
    assert_eq!(word(K::Determination), Some("Good"));
    assert_eq!(word(K::Adaptability), Some("Competent"));
    assert_eq!(word(K::Physiotherapy), Some("Unsuited"));
    assert_eq!(word(K::Goalkeeping), Some("Reasonable"));
    assert_eq!(word(K::TacticalKnowledge), Some("Very Good"));
    for s in &res.staff {
        for &key in &res.columns {
            assert!(s.attributes[key].is_some(), "{} {key}", s.name);
        }
    }
}

fn rows_of(csv: &str) -> (Vec<String>, Vec<Vec<String>>) {
    let english = english_export(csv);
    let mut lines =
        csv_lines(&english).map(|l| split_csv_line(l, scoutreporter_core::parser::csv_utils::CsvDelimiter::Comma));
    let header = lines.next().unwrap();
    (header, lines.collect())
}

#[test]
fn a_chinese_squad_view_export_headers_picked_injuries_statuses_and_money() {
    let (header, rows) = rows_of(&fixture("zh/squad-overview.csv"));
    assert_eq!(
        header,
        [
            "picked",
            "inf",
            "player",
            "position",
            "bestpos",
            "transfervalue",
            "bestrole",
            "age",
            "ability",
            "potential",
            "playingtime",
            "nation",
            "salary",
            "expires"
        ]
    );
    let col = |name: &str| -> Vec<&str> {
        let i = header.iter().position(|h| h == name).unwrap();
        rows.iter().map(|r| r[i].as_str()).collect()
    };
    // The Info column's injury code is "受伤" (7 injured players in this save).
    assert_eq!(col("inf").iter().filter(|c| **c == "Inj").count(), 7);
    // Bench spots "补1" to "补12".
    assert_eq!(col("picked").iter().filter(|c| c.len() > 1 && is_bench_like(c)).count(), 12);
    assert!(col("picked").contains(&"D (R)"));
    assert!(col("playingtime").contains(&"First-Choice Goalkeeper"));
    let sindik = rows.iter().find(|r| r[2] == "马科斯·辛迪克").unwrap();
    let at = |name: &str| header.iter().position(|h| h == name).unwrap();
    assert_eq!(sindik[at("transfervalue")], "€95M - €105M");
    assert_eq!(parse_weekly_wage(Some(&sindik[at("salary")])), Some(22_000.0));
}

/// Japanese, Arabic, Russian and Greek exports of the same save as the Chinese ones.
const SAME_SAVE: [&str; 4] = ["ja", "ar", "ru", "el"];

#[test]
fn player_exports_read_like_the_chinese_one_of_the_same_save() {
    let chinese = parse_players_csv(&fixture("zh/attribute-fm27-hidden.csv"));
    let zh: HashMap<&str, &PlayerAttributes> = chinese.iter().map(|p| (p.unique_id.as_str(), p)).collect();
    let display = |p: &PlayerAttributes| PlayerAttributes { player: String::new(), ..display(p) };
    for folder in SAME_SAVE {
        let players = parse_players_csv(&fixture(&format!("{folder}/attribute-fm27-hidden.csv")));
        assert_eq!(players.len(), 99, "{folder}");
        let mut compared = 0;
        for p in &players {
            assert!(!parse_position_slots(&p.position).is_empty(), "{folder} {} position \"{}\"", p.player, p.position);
            let Some(other) = zh.get(p.unique_id.as_str()) else { continue };
            compared += 1;
            assert_eq!(display(p), display(other), "{folder} {}", p.player);
            // Within 1%: Chinese rounds "€10.25K" to "€1.02万" (€10,200).
            wages_close(
                parse_weekly_wage(p.wage.as_deref()),
                parse_weekly_wage(other.wage.as_deref()),
                &format!("{folder} {} wage", p.player),
            );
            assert_eq!(
                parse_transfer_value(p.transfer_value_range.as_deref()),
                parse_transfer_value(other.transfer_value_range.as_deref()),
                "{folder} {} value",
                p.player
            );
        }
        assert!(compared >= 90, "{folder} compared {compared}");
    }
}

#[test]
fn staff_exports_read_the_same_ratings_as_the_chinese_one() {
    let chinese = parse_staff_csv(&fixture("zh/staff.csv")).staff;
    for folder in SAME_SAVE {
        let res = parse_staff_csv(&fixture(&format!("{folder}/staff.csv")));
        assert!(res.is_staff_export, "{folder}");
        assert_eq!(res.columns.len(), 22, "{folder}");
        assert_eq!(res.staff.len(), 3, "{folder}");
        for s in &res.staff {
            let zh = chinese.iter().find(|c| c.unique_id == s.unique_id).unwrap();
            assert_eq!(s.eu_national, zh.eu_national, "{folder} {} EU", s.name);
            for &key in &res.columns {
                assert!(s.attributes[key].is_some(), "{folder} {} {key}", s.name);
                // Russian FM writes Outstanding and Elite both as one word: read as Outstanding (as French).
                let word = zh.attributes[key].map(|r| r.band.word);
                let word = if folder == "ru" && word == Some("Elite") { Some("Outstanding") } else { word };
                assert_eq!(s.attributes[key].map(|r| r.band.word), word, "{folder} {} {key}", s.name);
            }
        }
    }
}

/// Portuguese, Polish, Dutch, Latin American Spanish and Indonesian exports are of the Turkish save.
const TURKISH_SAVE: [&str; 5] = ["pt", "pl", "nl", "es-419", "id"];

#[test]
fn squad_view_exports_read_the_same_as_the_chinese_one() {
    let read = |file: &str| {
        let (header, rows) = rows_of(&fixture(file));
        // FM26's "Wage" and FM27's "Salary" are one column to the parsers; languages use either.
        let header: Vec<String> =
            header.iter().map(|h| header_key(h)).map(|h| if h == "salary" { "wage".into() } else { h }).collect();
        (header, rows)
    };
    let (zh_header, zh_rows) = read("zh/squad-overview.csv");
    let mut folders: Vec<&str> = SAME_SAVE.to_vec();
    folders.push("tr");
    folders.extend(TURKISH_SAVE);
    for folder in folders {
        let (header, rows) = read(&format!("{folder}/squad-overview.csv"));
        assert_eq!(header, zh_header, "{folder}");
        assert_eq!(rows.len(), zh_rows.len(), "{folder}");
        let at = |name: &str| header.iter().position(|h| h == name).unwrap();
        for (i, row) in rows.iter().enumerate() {
            for name in ["picked", "position", "bestpos", "playingtime", "age", "ability", "potential"] {
                assert_eq!(row[at(name)], zh_rows[i][at(name)], "{folder} row {i} {name}");
            }
            assert_eq!(row[at("inf")] == "Inj", zh_rows[i][at("inf")] == "Inj", "{folder} row {i} injured");
            assert_eq!(
                parse_transfer_value(Some(&row[at("transfervalue")])),
                parse_transfer_value(Some(&zh_rows[i][at("transfervalue")])),
                "{folder} row {i} value"
            );
            wages_close(
                parse_weekly_wage(Some(&row[at("wage")])),
                parse_weekly_wage(Some(&zh_rows[i][at("wage")])),
                &format!("{folder} row {i} wage"),
            );
        }
        let bench = rows
            .iter()
            .filter(|r| {
                let p = &r[at("picked")];
                p.len() > 1 && is_bench_like(p)
            })
            .count();
        assert_eq!(bench, 12, "{folder}: twelve bench spots");
    }
}

/// `^[A-Z/]+( \([RLC]+\))?(, [A-Z/]+( \([RLC]+\))?)*$`.
fn is_english_position_list(s: &str) -> bool {
    s.split(", ").all(|tok| {
        let (roles, rest) = tok.split_at(tok.find(' ').unwrap_or(tok.len()));
        !roles.is_empty()
            && roles.bytes().all(|b| b.is_ascii_uppercase() || b == b'/')
            && (rest.is_empty()
                || rest
                    .strip_prefix(" (")
                    .and_then(|r| r.strip_suffix(')'))
                    .is_some_and(|sides| !sides.is_empty() && sides.bytes().all(|b| matches!(b, b'R' | b'L' | b'C'))))
    })
}

/// A Turkish FM writes sides with up to two letters: "SğSlM" is RLC.
#[test]
fn a_turkish_player_export_reads_its_positions_sides_and_money() {
    let players = parse_players_csv(&fixture("tr/attribute-fm27-hidden.csv"));
    assert_eq!(players.len(), 50);
    for p in &players {
        assert!(p.current_ability.is_some() && p.potential_ability.is_some(), "{} CA/PA", p.player);
        assert!(p.attr(Finishing) > 0 && p.attr(Pace) > 0 && p.attr(Decisions) > 0, "{} attributes", p.player);
        assert!(is_english_position_list(&p.position), "{} position \"{}\"", p.player, p.position);
        assert!(!parse_position_slots(&p.position).is_empty(), "{} position \"{}\"", p.player, p.position);
    }
    let abdullah = players.iter().find(|p| p.unique_id == "2002490413").unwrap();
    assert_eq!(abdullah.position, "M/AM (L)");
    assert_eq!(parse_weekly_wage(abdullah.wage.as_deref()), Some(480.0));
    assert_eq!(parse_transfer_value(abdullah.transfer_value_range.as_deref()), range(450_000.0, 1_200_000.0));
    let tr = lang("Türkçe");
    assert_eq!(english_position("D/OS (SğSlM)", &tr.roles, &tr.sides), "D/M (RLC)");
}

#[test]
fn a_turkish_staff_export_reads_every_rating_word() {
    let res = parse_staff_csv(&fixture("tr/staff.csv"));
    assert!(res.is_staff_export);
    assert_eq!(res.columns.len(), 22);
    assert_eq!(res.staff.len(), 31);
    let mut words: BTreeSet<&str> = BTreeSet::new();
    for s in &res.staff {
        for &key in &res.columns {
            let r = s.attributes[key];
            assert!(r.is_some(), "{} {key}", s.name);
            words.insert(r.unwrap().band.word);
        }
    }
    assert_eq!(
        words.into_iter().collect::<Vec<_>>(),
        ["Average", "Competent", "Elite", "Good", "Outstanding", "Reasonable", "Unsuited", "Very Good"]
    );
}

#[test]
fn turkish_save_exports_read_like_the_turkish_one() {
    let turkish = parse_players_csv(&fixture("tr/attribute-fm27-hidden.csv"));
    let turkish_staff = parse_staff_csv(&fixture("tr/staff.csv")).staff;
    for folder in TURKISH_SAVE {
        let players = parse_players_csv(&fixture(&format!("{folder}/attribute-fm27-hidden.csv")));
        assert_eq!(players.len(), 50, "{folder}");
        for p in &players {
            let other =
                turkish.iter().find(|t| t.unique_id == p.unique_id).unwrap_or_else(|| panic!("{folder} {}", p.player));
            assert_eq!(display(p), display(other), "{folder} {}", p.player);
            assert_eq!(
                parse_weekly_wage(p.wage.as_deref()),
                parse_weekly_wage(other.wage.as_deref()),
                "{folder} {} wage {:?} / {:?}",
                p.player,
                p.wage,
                other.wage
            );
            assert_eq!(
                parse_transfer_value(p.transfer_value_range.as_deref()),
                parse_transfer_value(other.transfer_value_range.as_deref()),
                "{folder} {} value",
                p.player
            );
        }

        let res = parse_staff_csv(&fixture(&format!("{folder}/staff.csv")));
        assert_eq!(res.staff.len(), 31, "{folder}");
        for s in &res.staff {
            let t = turkish_staff.iter().find(|t| t.unique_id == s.unique_id).unwrap();
            assert_eq!(s.eu_national, t.eu_national, "{folder} {} EU", s.name);
            for &key in &res.columns {
                assert!(s.attributes[key].is_some(), "{folder} {} {key}", s.name);
                assert_eq!(
                    s.attributes[key].map(|r| r.band.word),
                    t.attributes[key].map(|r| r.band.word),
                    "{folder} {} {key}",
                    s.name
                );
            }
        }
    }
}

#[test]
fn money_units_are_translated_once_indonesian_jt_is_m_its_m_is_b() {
    let id = &lang("Bahasa Indonesia").money;
    assert_eq!(english_money("€450Rb - €1.2Jt", id), "€450K - €1.2M");
    assert_eq!(english_money("€1.5M", id), "€1.5B");
    assert_eq!(english_money("€22Rb p/mgg", id), "€22K p/w");
}

#[test]
fn every_language_in_the_terms_file_parses() {
    assert_eq!(languages().len(), 20);
    let _: &IndexMap<String, LanguageTerms> = languages();
}
