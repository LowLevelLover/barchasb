//! The barcodes of shops, cartons and stock (`"type": "barcode"`), and where the
//! value of a barcode is written.

use std::fs;
use std::ops::Range;

use barchasb::bitmap::{Bitmap, mm_to_dots};
use barchasb::label::Label;
use barchasb::text::font_names;
use serde_json::{Value, json};

use crate::helpers::*;

/// Every kind with data that can be drawn.
const SAMPLES: [(&str, &str); 8] = [
    ("upc_a", "03600029145"),
    ("upc_e", "0123456"),
    ("ean8", "9638507"),
    ("isbn", "978-0-306-40615-7"),
    ("itf14", "0952123454321"),
    ("code39", "ABC-1234"),
    ("code93", "ABC-1234"),
    ("codabar", "12345678"),
];

fn row(bitmap: &Bitmap, y: usize) -> Vec<bool> {
    (0..bitmap.width).map(|x| bitmap.is_black(x, y)).collect()
}

/// How far down the column is black without a break from the row `top`.
fn length(bitmap: &Bitmap, x: usize, top: usize) -> usize {
    (top..bitmap.height)
        .take_while(|&y| bitmap.is_black(x, y))
        .count()
}

/// The first black column of a row and the column after the last one.
fn span(row: &[bool]) -> (usize, usize) {
    let first = row.iter().position(|&black| black).expect("an empty row");
    let last = row.iter().rposition(|&black| black).unwrap();
    (first, last + 1)
}

/// The width of one module in a row of bars: the narrowest bar or space.
fn module_of(row: &[bool]) -> usize {
    let (first, end) = span(row);
    row[first..end]
        .chunk_by(|a, b| a == b)
        .map(<[bool]>::len)
        .min()
        .unwrap()
}

/// The object as it is written back to a label file.
fn written(object: Value) -> Value {
    let label = Label::from_json(&label_json(100.0, 60.0, &[object])).unwrap();
    let json: Value = serde_json::from_str(&label.to_json().unwrap()).unwrap();
    json["objects"][0].clone()
}

// What a scanner reads.

#[test]
fn zbar_reads_every_kind_upright_and_turned_with_and_without_the_value() {
    let cases: [(&str, &str, &str, &[&str]); 12] = [
        ("upc_a", "03600029145", "036000291452", &["upca"]),
        ("upc_e", "0123456", "01234565", &["upce"]),
        ("ean8", "9638507", "96385074", &[]),
        ("isbn", "978-0-306-40615-7", "9780306406157", &[]),
        ("isbn", "0-306-40615-2", "9780306406157", &[]),
        ("isbn", "0-8044-2957-x", "9780804429573", &[]),
        ("itf14", "0952123454321", "09521234543213", &[]),
        ("code39", "ABC-1234", "ABC-1234", &[]),
        ("code93", "ABC-1234", "ABC-1234", &[]),
        ("codabar", "A123456B", "A123456B", &[]),
        ("codabar", "123456", "A123456A", &[]),
        // With its check digit already there.
        ("itf14", "09521234543213", "09521234543213", &[]),
    ];
    for (i, (kind, data, read, enable)) in cases.into_iter().enumerate() {
        for show_text in [true, false] {
            for rotation in [0, 90] {
                // Turned, the box is as high as it was wide.
                let area = match rotation {
                    0 => [10.0, 10.0, 80.0, 30.0],
                    _ => [40.0, 2.0, 30.0, 56.0],
                };
                let object = with(barcode(area, kind, data), "show_text", show_text);
                let bitmap = draw(with(object, "rotation", rotation)).unwrap();
                ink(&bitmap).unwrap().assert_inside(area);
                let file = temp_dir(&format!("codes-{i}-{show_text}-{rotation}")).join("label.png");
                fs::write(&file, bitmap.to_png().unwrap()).unwrap();
                assert_eq!(
                    zbar_with(&file, enable),
                    format!("{read}\n"),
                    "{kind} {data}, value {show_text}, turned {rotation}"
                );
            }
        }
    }
}

#[test]
fn what_is_written_is_what_the_user_typed() {
    let area = [0.0, 0.0, 60.0, 30.0];
    // A Codabar gets an A at both ends of its bars, but not of its value.
    let typed = draw_alone(barcode(area, "codabar", "123456")).unwrap();
    let with_letters = draw_alone(barcode(area, "codabar", "A123456A")).unwrap();
    assert_eq!(row(&typed, 0), row(&with_letters, 0), "codabar bars");
    assert!(
        dots(&typed) != dots(&with_letters),
        "the value of a codabar shows the letters that were added"
    );
    // The line above the bars of an ISBN is the text as typed.
    let dashes = draw_alone(barcode(area, "isbn", "0-306-40615-2")).unwrap();
    let plain = draw_alone(barcode(area, "isbn", "0306406152")).unwrap();
    let title = mm_to_dots(4.0) as usize;
    assert_eq!(dots(&dashes)[title..], dots(&plain)[title..], "isbn bars");
    assert!(
        dots(&dashes)[..title] != dots(&plain)[..title],
        "isbn title"
    );
}

#[test]
fn an_isbn_is_an_ean13_under_a_line_of_4_mm() {
    let isbn = draw_alone(barcode([0.0, 0.0, 40.0, 30.0], "isbn", "9780306406157")).unwrap();
    let ean = draw_alone(ean13([0.0, 0.0, 40.0, 26.0], "9780306406157")).unwrap();
    let title = mm_to_dots(4.0) as usize;
    assert!(dots(&isbn)[..title].concat().contains(&true), "no title");
    assert_eq!(dots(&isbn)[title..], dots(&ean)[..]);

    // Without the value there is no line either.
    let area = [0.0, 0.0, 40.0, 30.0];
    let isbn = with(barcode(area, "isbn", "9780306406157"), "show_text", false);
    let ean = with(ean13(area, "9780306406157"), "show_text", false);
    assert_same(
        &draw_alone(isbn).unwrap(),
        &dots(&draw_alone(ean).unwrap()),
        "an ISBN without value",
    );
}

// The label file.

#[test]
fn unknown_fields_kinds_and_places_are_refused() {
    let area = [0.0, 0.0, 60.0, 20.0];
    let good = barcode(area, "code39", "1");
    let mut no_kind = good.clone();
    no_kind.as_object_mut().unwrap().remove("kind");
    let mut no_data = good.clone();
    no_data.as_object_mut().unwrap().remove("data");
    for wrong in [
        with(good.clone(), "colour", "red"),
        with(code128(area, "1"), "colour", "red"),
        with(code128(area, "1"), "kind", "code39"),
        with(good.clone(), "kind", "msi"),
        with(good.clone(), "kind", "UPC-A"),
        with(good.clone(), "value_place", "left"),
        with(good.clone(), "value_size_pt", "7"),
        no_kind,
        no_data,
    ] {
        let json = label_json(100.0, 60.0, std::slice::from_ref(&wrong));
        assert!(Label::from_json(&json).is_err(), "accepted: {wrong}");
    }
}

#[test]
fn the_new_fields_are_written_only_when_they_are_not_the_default() {
    let area = [0.0, 0.0, 60.0, 20.0];
    let mut objects = vec![code128(area, "1"), ean13(area, "1")];
    objects.extend(SAMPLES.map(|(kind, data)| barcode(area, kind, data)));
    for object in objects {
        // Not set, and set to the default.
        let spelled = with(object.clone(), "value_font", "Dastkhat");
        let spelled = with(with(spelled, "value_size_pt", 7), "value_place", "below");
        for object in [object.clone(), spelled] {
            let saved = written(object);
            let fields = saved.as_object().unwrap();
            assert!(
                !fields.keys().any(|field| field.starts_with("value_")),
                "{saved}"
            );
            assert_eq!(saved["show_text"], json!(true), "{saved}");
        }

        let other = with(object.clone(), "value_font", "Dastkhat Bar");
        let other = with(with(other, "value_size_pt", 10.5), "value_place", "above");
        let saved = written(with(other, "show_text", false));
        assert_eq!(saved["value_font"], "Dastkhat Bar", "{saved}");
        assert_eq!(saved["value_size_pt"], json!(10.5), "{saved}");
        assert_eq!(saved["value_place"], "above", "{saved}");
        assert_eq!(saved["show_text"], json!(false), "{saved}");
        assert_eq!(saved["kind"], object["kind"], "{saved}");
        assert_eq!(saved["type"], object["type"], "{saved}");
        assert_eq!(written(saved.clone()), saved);
    }
}

#[test]
fn every_2d_and_gs1_kind_is_written_with_its_name_and_read_again() {
    let area = [0.0, 0.0, 60.0, 20.0];
    for kind in [
        "data_matrix",
        "pdf417",
        "aztec",
        "gs1_128",
        "gs1_data_matrix",
        "databar_omni",
        "databar_stacked",
        "databar_stacked_omni",
        "databar_limited",
        "databar_expanded",
        "databar_expanded_stacked",
    ] {
        let saved = written(barcode(area, kind, "1"));
        assert_eq!(saved["type"], "barcode", "{saved}");
        assert_eq!(saved["kind"], kind, "{saved}");
        assert_eq!(saved["data"], "1", "{saved}");
        assert_eq!(written(saved.clone()), saved);
        assert_eq!(
            error_of(barcode(area, kind, "")),
            format!("Object 1 ({kind}) has no data.")
        );
    }
}

#[test]
fn a_value_size_of_0_is_an_error() {
    let area = [0.0, 0.0, 60.0, 20.0];
    for (object, name) in [
        (code128(area, "1"), "code128"),
        (ean13(area, "590123412345"), "ean13"),
        (barcode(area, "code39", "1"), "code39"),
        (barcode(area, "ean8", "9638507"), "ean8"),
    ] {
        for size in [json!(0), json!(-1), json!(1e39)] {
            for show_text in [true, false] {
                let object = with(object.clone(), "show_text", show_text);
                let message = error_of(with(object, "value_size_pt", size.clone()));
                assert_eq!(
                    message,
                    format!("Object 1 ({name}) must have a value_size_pt above 0."),
                    "{size}"
                );
            }
        }
    }
}

// What is wrong with the data.

#[test]
fn wrong_data_is_a_clear_error() {
    let area = [0.0, 0.0, 60.0, 30.0];
    let last = |digit: &str| format!("has a wrong last digit. It should be {digit}.");
    let isbn = "is not an ISBN. It has 10 digits, or 13 that start with 978 or 979.";
    let cannot = |code: &str| format!("has characters that {code} cannot hold.");
    let mut cases: Vec<(&str, &str, String)> = vec![
        ("ean8", "96385070", last("4")),
        ("upc_e", "01234560", last("5")),
        ("upc_a", "036000291450", last("2")),
        ("itf14", "09521234543210", last("3")),
        ("isbn", "0-306-40615-3", last("2")),
        ("isbn", "0-306-40615-X", last("2")),
        ("isbn", "0-8044-2957-5", last("X")),
        ("isbn", "9780306406158", last("7")),
        ("upc_a", "123", "needs 11 or 12 digits.".into()),
        ("upc_a", "0360002914a", "needs 11 or 12 digits.".into()),
        ("upc_e", "123456", "needs 7 or 8 digits.".into()),
        ("upc_e", "012345678", "needs 7 or 8 digits.".into()),
        ("upc_e", "2123456", "must start with 0 or 1.".into()),
        ("ean8", "963850", "needs 7 or 8 digits.".into()),
        ("ean8", "۹۶۳۸۵۰۷", "needs 7 or 8 digits.".into()),
        ("itf14", "abc", "needs 13 or 14 digits.".into()),
        ("itf14", "095212345432131", "needs 13 or 14 digits.".into()),
        ("code39", "abc", cannot("Code 39")),
        ("code39", "AB*1", cannot("Code 39")),
        ("code39", "سلام", cannot("Code 39")),
        ("code93", "سلام", cannot("Code 93")),
        ("code93", "café", cannot("Code 93")),
        ("codabar", "A123", cannot("Codabar")),
        ("codabar", "123B", cannot("Codabar")),
        ("codabar", "12E4", cannot("Codabar")),
        ("codabar", "A1B2C", cannot("Codabar")),
        ("codabar", "E123E", cannot("Codabar")),
        ("codabar", "۱۲۳", cannot("Codabar")),
        ("codabar", "AB", "has no data.".into()),
    ];
    // Not an ISBN, also with letters of more than one byte where a text could be cut.
    for data in [
        "12345",
        "سلامسلام",
        "سلامسلامس",
        "12345678é0",
        "۹۷۸۰۳۰۶۴۰۶۱۵۷",
        "978030640615é",
        "9770306406157",
        "978030640615X",
        "X306406152",
        "- -",
    ] {
        cases.push(("isbn", data, isbn.into()));
    }
    for (kind, _) in SAMPLES {
        cases.push((kind, "", "has no data.".into()));
    }
    for (kind, data, problem) in cases {
        for show_text in [true, false] {
            let object = with(barcode(area, kind, data), "show_text", show_text);
            assert_eq!(
                error_of(object),
                format!("Object 1 ({kind}) {problem}"),
                "{data:?}"
            );
        }
    }
}

#[test]
fn every_character_of_a_stock_code_can_be_drawn() {
    let area = [0.0, 0.0, 108.0, 20.0];
    for (kind, data) in [
        ("code39", "ABCDEFGHIJKLM"),
        ("code39", "NOPQRSTUVWXYZ"),
        ("code39", "0123456789 -."),
        ("code39", "$/+%"),
        ("code93", "aZ 9!\"#$%&'()*"),
        ("code93", "+,-./:;<=>?@[\\]^_`{|}~"),
        ("codabar", "0123456789-$:/.+"),
        ("codabar", "C12D"),
        ("codabar", "D12C"),
    ] {
        for show_text in [true, false] {
            let object = with(barcode(area, kind, data), "show_text", show_text);
            if let Err(message) = draw_alone(object) {
                panic!("{kind} {data:?}: {message}");
            }
        }
    }
}

#[test]
fn upc_e_gets_the_check_digit_of_its_long_form() {
    let area = [0.0, 0.0, 40.0, 30.0];
    for (data, check) in [
        ("0120450", 4),
        ("0123451", 4),
        ("0123452", 3),
        ("0123453", 1),
        ("0123454", 3),
        ("0123455", 8),
        ("0123459", 6),
        ("1234567", 0),
    ] {
        // The right digit is accepted, and another one is told what it should be.
        draw_alone(barcode(area, "upc_e", &format!("{data}{check}"))).expect(data);
        let wrong = (check + 1) % 10;
        assert_eq!(
            error_of(barcode(area, "upc_e", &format!("{data}{wrong}"))),
            format!("Object 1 (upc_e) has a wrong last digit. It should be {check}."),
            "{data}"
        );
        // A scanner reads the same digits, so the bars are right too.
        if data.starts_with('0') {
            let file = temp_dir(&format!("codes-upce-{data}")).join("label.png");
            let bitmap = draw(barcode(area, "upc_e", data)).unwrap();
            fs::write(&file, bitmap.to_png().unwrap()).unwrap();
            assert_eq!(
                zbar_with(&file, &["upce"]),
                format!("{data}{check}\n"),
                "{data}"
            );
        }
    }
}

// The sizes.

/// How many modules a code is wide, with its white borders.
fn modules_of(kind: &str, data: &str) -> usize {
    match kind {
        "upc_a" | "isbn" => 113,
        "upc_e" => 67,
        "ean8" => 81,
        // The others have 10 white modules on each side of their bars.
        _ => {
            let area = [0.0, 0.0, 108.0, 20.0];
            let object = with(barcode(area, kind, data), "show_text", false);
            let bitmap = draw_alone(object).unwrap();
            let bars = row(&bitmap, bitmap.height / 2);
            let (first, end) = span(&bars);
            (end - first) / module_of(&bars) + 20
        }
    }
}

#[test]
fn every_kind_fits_a_box_of_2_dots_per_module_and_no_narrower_one() {
    for (kind, data) in SAMPLES {
        let dots = 2 * modules_of(kind, data);
        for show_text in [true, false] {
            let narrow = |dots| {
                let area = [0.0, 0.0, dots_wide(dots), 30.0];
                with(barcode(area, kind, data), "show_text", show_text)
            };
            match draw_alone(narrow(dots)) {
                Ok(bitmap) => assert_eq!(bitmap.width, dots, "{kind}"),
                Err(message) => panic!("{kind}, {dots} dots, value {show_text}: {message}"),
            }
            assert_eq!(
                error_of(narrow(dots - 1)),
                format!("Object 1 ({kind}) is too wide for its box. Make the box wider."),
                "{kind}, value {show_text}"
            );
        }
    }
}

#[test]
fn every_kind_refuses_bars_lower_than_3_mm() {
    for (kind, data) in SAMPLES {
        // 3 dots per module, and a few dots to spare.
        let module = 3;
        let width = dots_wide(module * modules_of(kind, data) + 2);
        // What is above, below or around the bars, in mm.
        let around = |show_text: bool| {
            let value = match kind {
                "upc_a" | "upc_e" | "ean8" => dots_wide(10 * module),
                "isbn" => dots_wide(10 * module) + 4.0,
                _ => 4.0,
            };
            // ITF-14 has a black bar of 2 modules above and below its bars.
            let frame = if kind == "itf14" {
                dots_wide(4 * module)
            } else {
                0.0
            };
            frame + if show_text { value } else { 0.0 }
        };
        for show_text in [true, false] {
            let high = |extra: f32| {
                let area = [0.0, 0.0, width, around(show_text) + extra];
                with(barcode(area, kind, data), "show_text", show_text)
            };
            if let Err(message) = draw_alone(high(3.01)) {
                panic!("{kind}, value {show_text}: {message}");
            }
            for extra in [2.9, 0.5] {
                assert_eq!(
                    error_of(high(extra)),
                    format!("Object 1 ({kind}) is too low to scan. Make the box higher."),
                    "{kind}, value {show_text}, {extra} mm of bars"
                );
            }
        }
    }
}

// Where the value is.

#[test]
fn the_value_is_above_or_below_and_takes_more_room_in_a_bigger_size() {
    let area = [0.0, 0.0, 60.0, 30.0];
    for object in [
        code128(area, "ABC-123"),
        barcode(area, "code39", "ABC-1234"),
        barcode(area, "code93", "ABC-1234"),
        barcode(area, "codabar", "123456"),
    ] {
        let bare = draw_alone(with(object.clone(), "show_text", false)).unwrap();
        let bars = row(&bare, 0);
        for (size, value_mm) in [(7.0, 4.0), (14.0, 8.0), (10.5, 6.0)] {
            let value = mm_to_dots(value_mm) as usize;
            for place in ["below", "above"] {
                let object = with(object.clone(), "value_size_pt", size);
                let object = with(object, "value_place", place);
                let what = object.to_string();
                let bitmap = draw_alone(object).unwrap();
                let bar_rows: Vec<usize> = (0..bitmap.height)
                    .filter(|&y| row(&bitmap, y) == bars)
                    .collect();
                let (expected, text) = if place == "below" {
                    (
                        0..bitmap.height - value,
                        bitmap.height - value..bitmap.height,
                    )
                } else {
                    (value..bitmap.height, 0..value)
                };
                assert_eq!(bar_rows, expected.collect::<Vec<_>>(), "{what}");
                assert!(
                    text.clone().any(|y| row(&bitmap, y).contains(&true)),
                    "no value: {what}"
                );
            }
        }
    }
}

#[test]
fn a_value_font_that_is_not_there_is_an_error_with_its_name() {
    let area = [0.0, 0.0, 60.0, 30.0];
    let mut objects = vec![
        (code128(area, "1"), "code128"),
        (ean13(area, "590123412345"), "ean13"),
    ];
    objects.extend(SAMPLES.map(|(kind, data)| (barcode(area, kind, data), kind)));
    for (object, name) in objects {
        let object = with(object, "value_font", "No Such Font");
        assert_eq!(
            error_of(object.clone()),
            format!("Object 1 ({name}) needs the font \"No Such Font\", which is not available.")
        );
        // Without the value the font is not needed.
        draw_alone(with(object, "show_text", false)).expect(name);
    }
}

/// The object drawn in another font than the usual one: the first of the
/// computer that gives other dots.
fn in_another_font(object: &Value) -> bool {
    let usual = dots(&draw_alone(object.clone()).unwrap());
    let names = with_fonts(|fonts| font_names(fonts));
    names
        .iter()
        .filter(|name| !name.starts_with("Dastkhat"))
        .chain(names.iter())
        .take(30)
        .any(|name| {
            draw_alone(with(object.clone(), "value_font", name.as_str()))
                .is_ok_and(|bitmap| dots(&bitmap) != usual)
        })
}

#[test]
fn the_font_changes_the_value_of_every_barcode() {
    let area = [0.0, 0.0, 60.0, 30.0];
    assert!(in_another_font(&code128(area, "123456")), "code128");
    assert!(in_another_font(&ean13(area, "590123412345")), "ean13");
    for (kind, data) in SAMPLES {
        assert!(in_another_font(&barcode(area, kind, data)), "{kind}");
    }
}

#[test]
fn size_and_place_change_nothing_where_the_digits_are_between_the_bars() {
    let area = [0.0, 0.0, 60.0, 30.0];
    let mut objects = vec![ean13(area, "590123412345")];
    objects.extend(
        SAMPLES[..4]
            .iter()
            .map(|(kind, data)| barcode(area, kind, data)),
    );
    for object in objects {
        let usual = dots(&draw_alone(object.clone()).unwrap());
        let other = with(
            with(object.clone(), "value_size_pt", 20),
            "value_place",
            "above",
        );
        assert_same(&draw_alone(other).unwrap(), &usual, &object.to_string());
    }
}

// The bars of each kind.

/// Kind, data, modules of the bars, white borders and guard bars.
type ShopCode = (
    &'static str,
    &'static str,
    usize,
    (usize, usize),
    &'static [Range<usize>],
);

#[test]
fn the_guard_bars_and_white_borders_of_the_shop_codes() {
    // The bars, the white borders left and right, and the guard bars, all
    // counted in modules.
    let cases: [ShopCode; 3] = [
        ("ean8", "9638507", 67, (7, 7), &[0..3, 31..36, 64..67]),
        ("upc_a", "03600029145", 95, (9, 9), &[0..10, 45..50, 85..95]),
        ("upc_e", "0123456", 51, (9, 7), &[0..3, 45..51]),
    ];
    for (kind, data, modules, (white_left, white_right), guards) in cases {
        let all = white_left + modules + white_right;
        let area = [0.0, 0.0, 50.0, 30.0];
        for show_text in [true, false] {
            let object = with(barcode(area, kind, data), "show_text", show_text);
            let bitmap = draw_alone(object).unwrap();
            let module = bitmap.width / all;
            let left = (bitmap.width - all * module) / 2 + white_left * module;
            let end = left + modules * module;
            let top = row(&bitmap, 0);
            assert_eq!(span(&top), (left, end), "{kind}: the white borders");

            let black: Vec<usize> = (0..modules).filter(|k| top[left + k * module]).collect();
            let is_guard = |k: &usize| guards.iter().any(|guard| guard.contains(k));
            let normal = black.iter().find(|k| !is_guard(k)).unwrap();
            let height = length(&bitmap, left + normal * module, 0);
            for k in &black {
                let extra = if show_text && is_guard(k) {
                    5 * module
                } else {
                    0
                };
                for x in left + k * module..left + (k + 1) * module {
                    assert_eq!(
                        length(&bitmap, x, 0),
                        height + extra,
                        "{kind}, value {show_text}: the bar in module {k}"
                    );
                }
            }

            let drawn = ink(&bitmap).unwrap();
            if !show_text {
                assert_eq!((drawn.left as usize, drawn.right as usize + 1), (left, end));
                assert_eq!(height, bitmap.height, "{kind}: bars over the whole box");
                continue;
            }
            // UPC-A and UPC-E have one digit outside their bars on each side.
            let outside = kind != "ean8";
            assert_eq!((drawn.left as usize) < left, outside, "{kind}: left digit");
            assert_eq!(drawn.right as usize >= end, outside, "{kind}: right digit");
        }
    }
}

#[test]
fn itf14_has_a_black_bar_above_and_below_as_wide_as_the_code() {
    let area = [0.0, 0.0, 60.0, 30.0];
    let value = mm_to_dots(4.0) as usize;
    let all = modules_of("itf14", "0952123454321");
    for (show_text, place) in [(false, "below"), (true, "below"), (true, "above")] {
        let object = with(
            barcode(area, "itf14", "0952123454321"),
            "show_text",
            show_text,
        );
        let bitmap = draw_alone(with(object, "value_place", place)).unwrap();
        let what = format!("value {show_text} {place}");
        // The rows of the bars and their black bars, without the value.
        let (from, to) = match (show_text, place) {
            (false, _) => (0, bitmap.height),
            (true, "below") => (0, bitmap.height - value),
            (true, _) => (value, bitmap.height),
        };
        let module = bitmap.width / all;
        let left = (bitmap.width - all * module) / 2;
        let full: Vec<bool> = (0..bitmap.width)
            .map(|x| (left..left + all * module).contains(&x))
            .collect();
        let frame: Vec<usize> = (from..to).filter(|&y| row(&bitmap, y) == full).collect();
        let expected: Vec<usize> = (from..from + 2 * module)
            .chain(to - 2 * module..to)
            .collect();
        assert_eq!(frame, expected, "{what}");
        // Between them are the bars, with 10 white modules on each side.
        let bars = row(&bitmap, from + 2 * module);
        assert_eq!(
            span(&bars),
            (left + 10 * module, left + (all - 10) * module),
            "{what}"
        );
        for y in from + 2 * module..to - 2 * module {
            assert_eq!(row(&bitmap, y), bars, "{what}: row {y}");
        }
        if show_text {
            let text = if place == "below" {
                to..bitmap.height
            } else {
                0..from
            };
            assert!(
                text.clone().any(|y| row(&bitmap, y).contains(&true)),
                "{what}: no value"
            );
        }
    }
}
