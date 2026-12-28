//! GS1 data, such as (01) for the product and (10) for the lot, in a GS1-128
//! and a GS1 Data Matrix, read back with ZXing-C++.

use std::fs;

use barchasb::columns::calculate;
use barchasb::dates::parse_day;
use barchasb::label::Label;
use barchasb::painter::{Painter, Problem};
use serde_json::{Value, json};

use crate::helpers::*;

/// The kind, its format for ZXing and how ZXing says that it is GS1 data.
const CARRIERS: [(&str, &str, &str); 2] = [
    ("gs1_128", "Code128", "]C1"),
    ("gs1_data_matrix", "DataMatrix", "]d2"),
];

/// Every kind that takes GS1 data.
const GS1_KINDS: [&str; 4] = [
    "gs1_128",
    "gs1_data_matrix",
    "databar_expanded",
    "databar_expanded_stacked",
];

const AREA: Box4 = [5.0, 5.0, 90.0, 40.0];

const HOW: &str = "must be written as (01)09506000134352(10)ABC.";

fn error_of(kind: &str, data: &str) -> String {
    draw(barcode(AREA, kind, data))
        .map(|_| ())
        .expect_err(&format!("{kind} {data:?}"))
}

#[test]
fn zxing_reads_gs1_data_with_a_separator_only_where_it_is_needed() {
    let cases = [
        // The lot has no fixed length, so a separator stands behind it.
        (
            "(01)09506000134352(10)ABC123(17)261231",
            "010950600013435210ABC123\u{1d}17261231",
        ),
        // Last, it needs none.
        (
            "(01)09506000134352(17)261231(10)ABC123",
            "01095060001343521726123110ABC123",
        ),
        (
            "(01)09506000134352(21)SERIAL01(10)BATCH7",
            "010950600013435221SERIAL01\u{1d}10BATCH7",
        ),
        // Another symbol on the item may carry the product.
        ("(10)ABC", "10ABC"),
    ];
    for (kind, format, identifier) in CARRIERS {
        for (i, (data, read)) in cases.into_iter().enumerate() {
            for rotation in [0, 90] {
                // Turned, the box is as high as it was wide.
                let area = match rotation {
                    0 => [5.0, 5.0, 90.0, 40.0],
                    _ => [30.0, 5.0, 40.0, 90.0],
                };
                let object = with(barcode(area, kind, data), "rotation", rotation);
                let label = label_json(100.0, 100.0, &[object]);
                let bitmap = draw_json(&label).unwrap();
                ink(&bitmap).unwrap().assert_inside(area);
                let file = temp_dir(&format!("gs1-{kind}-{i}-{rotation}")).join("label.png");
                fs::write(&file, bitmap.to_png().unwrap()).unwrap();
                let found = zxing(&file, format);
                let what = format!("{kind} {data} turned {rotation}: {found:?}");
                assert_eq!(found.len(), 1, "{what}");
                assert_eq!(found[0].format, format, "{what}");
                assert_eq!(found[0].text, read, "{what}");
                assert_eq!(found[0].identifier, identifier, "{what}");
            }
        }
    }
}

#[test]
fn wrong_gs1_data_is_said_with_its_number_and_without_the_rule_behind_it() {
    let cases = [
        (
            "(01)09506000134353",
            "AI (01) value '09506000134353': the numeric check digit is incorrect",
        ),
        (
            "(17)261331",
            "AI (17) value '261331': the date contains an illegal month of the year",
        ),
        // Of two wrong fields, the first is said.
        (
            "(01)09506000134353(17)261331",
            "AI (01) value '09506000134353': the numeric check digit is incorrect",
        ),
        // Numbers for use inside one shop are no GS1 numbers.
        (
            "(01)02000000000015",
            "AI (01) value '02000000000015' is a Restricted Circulation Number for use within \
             a geographic region, not a GTIN: no AI may carry one",
        ),
    ];
    for kind in GS1_KINDS {
        for (data, issue) in cases {
            assert_eq!(
                error_of(kind, data),
                format!("Object 1 ({kind}) has wrong GS1 data. ({issue})"),
                "{data}"
            );
        }
        // An empty field, a letter that GS1 does not have and an unknown number.
        for data in ["(10)", "(10)سلام", "(10)AB C", "(05)1"] {
            let message = error_of(kind, data);
            let wanted = format!("Object 1 ({kind}) has wrong GS1 data. (");
            assert!(message.starts_with(&wanted), "{data}: {message}");
            assert!(!message.contains("GenSpecs"), "{data}: {message}");
            assert!(!message.contains("Syntax Tests"), "{data}: {message}");
        }
        assert_eq!(
            error_of(kind, ""),
            format!("Object 1 ({kind}) has no data.")
        );
    }
}

#[test]
fn missing_brackets_are_said_also_when_the_data_would_be_right() {
    for kind in GS1_KINDS {
        for data in [
            "0109506000134352",
            "(01)0950600013435210ABC",
            "(1)0ABC",
            "01)095",
            "(10)A(B",
            "(10",
            "(",
            "ABC",
            " (10)ABC",
        ] {
            assert_eq!(
                error_of(kind, data),
                format!("Object 1 ({kind}) {HOW}"),
                "{data:?}"
            );
        }
        draw(barcode(AREA, kind, "(10)ABC")).unwrap_or_else(|message| panic!("{kind}: {message}"));
    }
}

#[test]
fn a_gs1_128_holds_48_characters_with_its_separators() {
    // 16 for the product, 22 for the lot, then a separator and 2 for the
    // number of the serial.
    let data = |serial: usize| {
        format!(
            "(01)09506000134352(10){}(21){}",
            "A".repeat(20),
            "B".repeat(serial)
        )
    };
    let area = [2.0, 5.0, 96.0, 30.0];
    let bitmap = draw(barcode(area, "gs1_128", &data(7))).unwrap();
    let file = temp_dir("gs1-48").join("label.png");
    fs::write(&file, bitmap.to_png().unwrap()).unwrap();
    let found = zxing(&file, "Code128");
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].text.chars().count(), 48, "{found:?}");

    assert_eq!(
        draw(barcode(area, "gs1_128", &data(8)))
            .map(|_| ())
            .unwrap_err(),
        "Object 1 (gs1_128) holds at most 48 characters."
    );
    // The other kinds of GS1 data have no such limit.
    draw(barcode(AREA, "gs1_data_matrix", &data(8))).unwrap();
}

#[test]
fn a_gs1_value_from_a_list_takes_the_values_of_the_row() {
    let typed = "(01){code}(17){expiry}";
    let area = [5.0, 5.0, 90.0, 40.0];
    for kind in GS1_KINDS {
        let mut json: Value =
            serde_json::from_str(&label_json(100.0, 60.0, &[barcode(area, kind, typed)])).unwrap();
        json["list"] = json!({ "file": "list.csv" });
        let label = Label::from_json(&json.to_string()).unwrap();
        let columns = serde_json::from_value(
            json!({ "code": { "show": "barcode" }, "expiry": { "show": "barcode" } }),
        )
        .unwrap();
        let row = |code: &str, expiry: &str| {
            let today = parse_day("2026-12-28").unwrap();
            calculate(
                &table(&["code", "expiry"], &[&[code, expiry]]),
                &columns,
                today,
            )
        };

        let list = row("09506000134352", "261231");
        let painted = with_fonts(|fonts| {
            let painter = Painter::new(&label, fonts);
            assert_eq!(painter.check(&list.names, &list.rows[0], fonts), []);
            painter.paint(&list.names, &list.rows[0], fonts)
        })
        .unwrap();
        let by_hand = barcode(area, kind, "(01)09506000134352(17)261231");
        assert_same(&painted, &dots(&draw(by_hand).unwrap()), kind);

        for (code, expiry) in [("09506000134353", "261231"), ("09506000134352", "")] {
            let list = row(code, expiry);
            let problems = with_fonts(|fonts| {
                Painter::new(&label, fonts).check(&list.names, &list.rows[0], fonts)
            });
            assert!(
                matches!(problems[..], [Problem::Broken { object: 0, .. }]),
                "{kind} {code} {expiry:?}: {problems:?}"
            );
        }
    }
}
