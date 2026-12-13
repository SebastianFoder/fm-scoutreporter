//! Port of parser/csv-parser.test.ts.

mod common;
use common::fixture;
use scoutreporter_core::AttributeKey::*;
use scoutreporter_core::parser::csv_parser::parse_players_csv;
use scoutreporter_core::parser::csv_utils::{CsvDelimiter, detect_delimiter, split_csv_line};

#[test]
fn parses_fm26_semicolon_export() {
    let rows = parse_players_csv(&fixture("attribute.csv"));
    assert!(!rows.is_empty());
    assert_eq!(rows[0].player, "Yastin Cuevas");
    assert_eq!(rows[0].position, "AM (R), ST (C)");
    assert_eq!(rows[0].attr(Crossing), 14);
    assert_eq!(rows[0].attr(AerialReach), 3);
}

#[test]
fn parses_fm27_comma_export() {
    let rows = parse_players_csv(&fixture("attribute-fm27.csv"));
    assert_eq!(rows.len(), 109);
    let first = &rows[0];
    assert_eq!(first.player, "Morgan Maliska");
    assert_eq!(first.attr(Handling), 15);
    assert_eq!(first.position, "GK");
    assert_eq!(first.unique_id, "2002083443");
    assert_eq!(first.wage, None);
    assert_eq!(first.attr(AerialReach), 14);
    assert_eq!(rows[1].wage.as_deref(), Some("€150 p/w"));
    assert_eq!(rows[1].transfer_value_range.as_deref(), Some("€6K - €60K"));
}

#[test]
fn handles_quoted_multi_position_values() {
    let rows = parse_players_csv(&fixture("attribute-fm27-outfield.csv"));
    assert_eq!(rows.len(), 74);
    assert!(rows.iter().all(|r| !r.unique_id.is_empty() && r.unique_id.bytes().all(|b| b.is_ascii_digit())));
    let frati = rows.iter().find(|r| r.player == "Fabrizio Frati").expect("Frati");
    assert_eq!(frati.position, "M (C), AM (RLC), ST (C)");
    assert_eq!(frati.unique_id, "2000584576");
    assert_eq!(frati.attr(Technique), 12);
    assert_eq!(frati.attr(AerialReach), 2);
    assert_eq!(frati.transfer_value_range.as_deref(), Some("€200K - €2M"));
}

#[test]
fn split_csv_line_keeps_quoted_commas_together() {
    assert_eq!(detect_delimiter("Player,Position,Age"), CsvDelimiter::Comma);
    assert_eq!(split_csv_line("Jo,\"AM (R), ST (C)\",21", CsvDelimiter::Comma), ["Jo", "AM (R), ST (C)", "21"]);
    assert_eq!(split_csv_line("a,\"say \"\"hi\"\"\",b", CsvDelimiter::Comma), ["a", "say \"hi\"", "b"]);
}

#[test]
fn reads_the_hidden_attributes_view_by_header() {
    let rows = parse_players_csv(&fixture("attribute-fm27-hidden.csv"));
    assert_eq!(rows.len(), 109);
    let first = &rows[0];
    assert_eq!(first.player, "Morgan Maliska");
    assert_eq!(first.professionalism, Some(15));
    assert_eq!(first.current_ability, Some(106));
    assert_eq!(first.potential_ability, Some(124));
    assert_eq!(first.position, "GK");
    assert_eq!(first.unique_id, "2002083443");
    assert_eq!(first.attr(Technique), 8);
    assert_eq!(first.attr(AerialReach), 14);
    assert_eq!(rows[1].wage.as_deref(), Some("€150 p/w"));
    assert_eq!(rows[1].transfer_value_range.as_deref(), Some("€6K - €60K"));
}

#[test]
fn leaves_hidden_fields_null_for_standard_view_exports() {
    let rows = parse_players_csv(&fixture("attribute.csv"));
    assert_eq!(rows[0].current_ability, None);
    assert_eq!(rows[0].potential_ability, None);
    assert_eq!(rows[0].professionalism, None);
}

/// Header + first data row of a real fixture, with some cells replaced by header name.
fn with_cells(name: &str, cells: &[(&str, &str)]) -> String {
    let text = fixture(name);
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    let mut lines = text.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l));
    let header = lines.next().unwrap();
    let row = lines.next().unwrap();
    let delimiter = detect_delimiter(header);
    let headers = split_csv_line(header, delimiter);
    let mut values = split_csv_line(row, delimiter);
    for (h, v) in cells {
        let i = headers.iter().position(|x| x == h).unwrap_or_else(|| panic!("fixture {name} has no \"{h}\" column"));
        values[i] = v.to_string();
    }
    let d = delimiter.as_char();
    let quote = |v: &String| {
        if v.contains(d) || v.contains('"') { format!("\"{}\"", v.replace('"', "\"\"")) } else { v.clone() }
    };
    let joined: Vec<String> = values.iter().map(quote).collect();
    format!("{header}\n{}\n", joined.join(&d.to_string()))
}

const RANGE_CELLS: [(&str, &str); 7] = [
    ("Pace", "12-15"),
    ("Acceleration", "12 - 15"),
    ("Stamina", "12\u{2013}15"),
    ("Work Rate", "8 - 10"),
    ("Crossing", "-"),
    ("Finishing", "?"),
    ("Dribbling", ""),
];

#[test]
fn scores_attribute_ranges_at_their_midpoint() {
    for name in ["attribute.csv", "attribute-fm27.csv"] {
        let p = &parse_players_csv(&with_cells(name, &RANGE_CELLS))[0];
        assert_eq!(p.attr(Pace), 14, "12-15 ({name})");
        assert_eq!(p.attr(Acceleration), 14, "12 - 15");
        assert_eq!(p.attr(Stamina), 14, "12–15 (en dash)");
        assert_eq!(p.attr(WorkRate), 9, "8 - 10");
    }
}

#[test]
fn keeps_unknown_attributes_at_0_and_flags_estimated_ones() {
    for name in ["attribute.csv", "attribute-fm27.csv"] {
        let exact = &parse_players_csv(&fixture(name))[0];
        let p = &parse_players_csv(&with_cells(name, &RANGE_CELLS))[0];
        assert_eq!(p.attr(Crossing), 0);
        assert_eq!(p.attr(Finishing), 0);
        assert_eq!(p.attr(Dribbling), 0);
        let mut flagged: Vec<&str> =
            p.estimated_attributes.as_deref().unwrap_or(&[]).iter().map(|k| k.as_str()).collect();
        flagged.sort();
        assert_eq!(flagged, ["acceleration", "crossing", "dribbling", "finishing", "pace", "stamina", "workRate"]);
        assert_eq!(p.attr(Technique), exact.attr(Technique), "untouched cells parse as before");
        assert_eq!(p.age, exact.age);
    }
}

#[test]
fn leaves_exact_exports_unflagged() {
    for name in ["attribute.csv", "attribute-fm27.csv", "attribute-fm27-outfield.csv", "attribute-fm27-hidden.csv"] {
        assert!(parse_players_csv(&fixture(name)).iter().all(|p| p.estimated_attributes.is_none()), "{name}");
    }
}

#[test]
fn reads_a_decimal_comma_attribute_as_a_number() {
    let p = &parse_players_csv(&with_cells("attribute-fm27.csv", &[("Pace", "13,5"), ("Balance", "12,5 - 14,5")]))[0];
    assert_eq!(p.attr(Pace), 14);
    assert_eq!(p.attr(Balance), 14);
}
