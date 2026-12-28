//! `{name}` in an object gets the value of one row, and `Painter` draws and
//! checks a label for a row.

use barchasb::bitmap::Bitmap;
use barchasb::columns::{Cell, calculate};
use barchasb::dates::parse_day;
use barchasb::fill::{fill, names_in};
use barchasb::label::{Label, ListFile};
use barchasb::painter::{Painter, Problem};
use serde_json::{Value, json};

use crate::helpers::*;

#[test]
fn the_names_are_what_stands_in_braces() {
    let text = "{a} and {new price}{b} {} {\"x\"} {y\nz} {{c}} {open";
    assert_eq!(names_in(text), ["a", "new price", "b", "c"]);
    assert!(names_in("no braces } {").is_empty());
}

fn cell(plain: &str, shown: &str) -> Cell {
    Cell {
        plain: plain.into(),
        shown: shown.into(),
        error: None,
    }
}

/// One row: the names and the cells.
fn row(cells: &[(&str, &str, &str)]) -> (Vec<String>, Vec<Cell>) {
    let names = cells.iter().map(|(name, ..)| name.to_string()).collect();
    let cells = cells.iter().map(|&(_, plain, shown)| cell(plain, shown));
    (names, cells.collect())
}

fn sample_row() -> (Vec<String>, Vec<Cell>) {
    row(&[
        ("name", "پسته", "پسته"),
        ("price", "1250000", "۱٬۲۵۰٬۰۰۰"),
        ("code", "2000000000015", "shown-code"),
    ])
}

/// The label of `objects`, with a list, so a name that is missing is an error.
fn list_label(objects: &[Value]) -> Label {
    let mut json: Value = serde_json::from_str(&label_json(100.0, 60.0, objects)).unwrap();
    json["list"] = json!({ "file": "list.csv" });
    Label::from_json(&json.to_string()).unwrap()
}

/// A list for `fill`, which only needs to know that there is one.
fn a_list() -> ListFile {
    serde_json::from_value(json!({ "file": "list.csv" })).unwrap()
}

/// What the object holds after the row was put in.
fn filled(object: Value, has_list: bool) -> Result<String, String> {
    let label = Label::from_json(&label_json(100.0, 60.0, &[object])).unwrap();
    let (names, cells) = sample_row();
    let list = has_list.then(a_list);
    let object = fill(&label.objects[0], &names, &cells, list.as_ref())?;
    let value = serde_json::to_value(object).unwrap();
    let content = if value["type"] == "text" {
        "text"
    } else {
        "data"
    };
    Ok(value[content].as_str().unwrap().to_string())
}

const AREA: Box4 = [0.0, 0.0, 60.0, 20.0];

#[test]
fn a_text_gets_the_shown_value_and_a_code_the_plain_one() {
    let written = "{name}: {price} {price}";
    assert_eq!(
        filled(text(AREA, written, 10.0), true).unwrap(),
        "پسته: ۱٬۲۵۰٬۰۰۰ ۱٬۲۵۰٬۰۰۰"
    );
    for code in [code128(AREA, "P-{price}"), qr(AREA, "P-{price}")] {
        assert_eq!(filled(code, true).unwrap(), "P-1250000");
    }
    assert_eq!(
        filled(ean13(AREA, "{code}"), true).unwrap(),
        "2000000000015"
    );
    assert_eq!(
        filled(text(AREA, "{code}", 10.0), true).unwrap(),
        "shown-code"
    );
}

#[test]
fn a_name_without_a_column_is_an_error_with_a_list_and_stays_without_one() {
    let object = text(AREA, "{name} {prise}", 10.0);
    let message = filled(object.clone(), true).unwrap_err();
    assert_eq!(
        message,
        "needs the column \"prise\", which the list does not have."
    );
    assert_eq!(filled(object, false).unwrap(), "پسته {prise}");
}

#[test]
fn a_value_that_looks_like_a_name_is_not_filled_again() {
    let label = list_label(&[text(AREA, "{a} {b}", 10.0)]);
    let (names, cells) = row(&[("a", "{b}", "{b}"), ("b", "{a}", "{a}")]);
    let object = fill(&label.objects[0], &names, &cells, Some(&a_list())).unwrap();
    assert_eq!(serde_json::to_value(object).unwrap()["text"], "{b} {a}");
}

#[test]
fn a_cell_with_an_error_stops_the_object_that_uses_it() {
    let label = list_label(&[text(AREA, "{a}", 10.0), text(AREA, "{b}", 10.0)]);
    let (names, mut cells) = row(&[("a", "x", "x"), ("b", "y", "y")]);
    cells[0].error = Some("a is wrong".into());
    let message = fill(&label.objects[0], &names, &cells, Some(&a_list())).unwrap_err();
    assert_eq!(message, "has a wrong value: a is wrong.");
    fill(&label.objects[1], &names, &cells, Some(&a_list())).unwrap();
}

#[test]
fn a_barcode_from_a_list_needs_all_13_digits() {
    let label = list_label(&[ean13(AREA, "{code}")]);
    let fill_with = |code: &str| {
        let (names, cells) = row(&[("code", code, code)]);
        fill(&label.objects[0], &names, &cells, Some(&a_list()))
    };
    fill_with("2000000000015").unwrap();
    assert_eq!(
        fill_with("200000000001").unwrap_err(),
        "needs 13 digits, but the list gives 12. Excel drops a 0 in front: store the column as text."
    );
    for wrong in ["", "20000000000", "20000000000150", "abc"] {
        assert!(fill_with(wrong).is_err(), "{wrong:?}");
    }
    // A wrong last digit is found when the row is drawn.
    let object = [ean13(AREA, "{code}")];
    let cells = [("code", "2000000000016", "2000000000016")];
    assert_eq!(
        problems(&object, &cells),
        [Problem::Broken {
            object: 0,
            message: "has a wrong last digit. It should be 5.".into()
        }]
    );
    let message = paint(&list_label(&object), &cells).unwrap_err();
    assert_eq!(
        message,
        "Object 1 (ean13) has a wrong last digit. It should be 5."
    );
    // 12 digits that are typed by hand stay allowed.
    assert_eq!(
        filled(ean13(AREA, "200000000001"), true).unwrap(),
        "200000000001"
    );
}

#[test]
fn a_shop_or_carton_code_from_a_list_needs_all_its_digits() {
    let cases = [
        ("ean8", "96385074", "638507", 8),
        ("upc_a", "036000291452", "03600029145", 12),
        ("upc_e", "01234565", "0123456", 8),
        ("itf14", "09521234543213", "0952123454321", 14),
    ];
    for (kind, full, short, wanted) in cases {
        let object = barcode(AREA, kind, "{code}");
        let label = list_label(std::slice::from_ref(&object));
        let fill_with = |code: &str| {
            let (names, cells) = row(&[("code", code, code)]);
            fill(&label.objects[0], &names, &cells, Some(&a_list())).map(|_| ())
        };
        let short_message = format!(
            "needs {wanted} digits, but the list gives {}. \
             Excel drops a 0 in front: store the column as text.",
            short.len()
        );
        assert_eq!(fill_with(short).unwrap_err(), short_message, "{kind}");
        for wrong in [format!("{full}0"), "abc".to_string()] {
            assert_eq!(
                fill_with(&wrong).unwrap_err(),
                format!("needs {wanted} digits."),
                "{kind} {wrong:?}"
            );
        }
        fill_with(full).unwrap();
        assert_eq!(
            problems(std::slice::from_ref(&object), &[("code", short, short)]),
            [Problem::Broken {
                object: 0,
                message: short_message
            }],
            "{kind}"
        );
        assert_eq!(
            problems(std::slice::from_ref(&object), &[("code", full, full)]),
            [],
            "{kind}"
        );
        // A value without the last digit that is typed by hand stays allowed.
        assert_eq!(filled(barcode(AREA, kind, short), true).unwrap(), short);
    }
}

#[test]
fn a_barcode_column_fits_every_kind_and_each_kind_checks_it() {
    let short = |wanted: usize, found: usize| {
        format!(
            "needs {wanted} digits, but the list gives {found}. \
             Excel drops a 0 in front: store the column as text."
        )
    };
    let area = [5.0, 5.0, 60.0, 25.0];
    let code = |kind: &str| barcode(area, kind, "{x}");
    for (object, good, wrong, message) in [
        (
            ean13(area, "{x}"),
            "2000000000015",
            "200000000001",
            short(13, 12),
        ),
        (code("ean8"), "96385074", "6385074", short(8, 7)),
        (code("upc_a"), "036000291452", "36000291452", short(12, 11)),
        (code("upc_e"), "01234565", "1234565", short(8, 7)),
        (
            code("itf14"),
            "09521234543213",
            "9521234543213",
            short(14, 13),
        ),
        (
            code("isbn"),
            "0-306-40615-2",
            "0-306-40615-3",
            "has a wrong last digit. It should be 2.".to_string(),
        ),
        (
            code("code39"),
            "AB-12",
            "ab-12",
            "has characters that Code 39 cannot hold.".to_string(),
        ),
        (
            code("codabar"),
            "A12B",
            "A12",
            "has characters that Codabar cannot hold.".to_string(),
        ),
    ] {
        let label = list_label(std::slice::from_ref(&object));
        let columns = serde_json::from_value(json!({ "x": { "show": "barcode" } })).unwrap();
        let problems_with = |value: &str| {
            let today = parse_day("2026-12-26").unwrap();
            let list = calculate(&table(&["x"], &[&[value]]), &columns, today);
            with_fonts(|fonts| Painter::new(&label, fonts).check(&list.names, &list.rows[0], fonts))
        };
        assert_eq!(problems_with(good), [], "{object} with {good}");
        assert_eq!(
            problems_with(wrong),
            [Problem::Broken { object: 0, message }],
            "{object} with {wrong}"
        );
    }
}

#[test]
fn the_other_codes_are_just_filled() {
    for (kind, value) in [
        ("isbn", "0-306-40615-2"),
        ("isbn", "9780306406157"),
        ("code39", "7"),
        ("code93", "ab 7"),
        ("codabar", "7"),
    ] {
        let object = barcode(AREA, kind, "{name}");
        let (names, cells) = row(&[("name", value, "shown")]);
        let label = list_label(std::slice::from_ref(&object));
        let object = fill(&label.objects[0], &names, &cells, Some(&a_list())).unwrap();
        assert_eq!(
            serde_json::to_value(object).unwrap()["data"],
            value,
            "{kind}"
        );
    }
}

/// What `check` says about one row.
fn problems(objects: &[Value], cells: &[(&str, &str, &str)]) -> Vec<Problem> {
    let label = list_label(objects);
    let (names, cells) = row(cells);
    with_fonts(|fonts| Painter::new(&label, fonts).check(&names, &cells, fonts))
}

fn paint(label: &Label, cells: &[(&str, &str, &str)]) -> Result<Bitmap, String> {
    let (names, cells) = row(cells);
    with_fonts(|fonts| Painter::new(label, fonts).paint(&names, &cells, fonts))
}

#[test]
fn a_painted_row_is_the_label_with_the_values_typed_in() {
    let label_with = |name: &str, code: &str, price: &str| {
        list_label(&[
            rectangle([1.0, 1.0, 98.0, 58.0], 0.5),
            text([5.0, 3.0, 90.0, 12.0], name, 24.0),
            text([5.0, 17.0, 40.0, 10.0], "ثابت", 14.0),
            ean13([5.0, 30.0, 45.0, 22.0], code),
            qr([60.0, 30.0, 20.0, 20.0], price),
            code128([5.0, 18.0, 90.0, 10.0], price),
        ])
    };
    let label = label_with("{name}", "{code}", "{price}");
    with_fonts(|fonts| {
        // One painter for all rows, as in a print job.
        let painter = Painter::new(&label, fonts);
        for (name, code, price) in [
            ("زعفران", "2000000000015", "1250000"),
            ("پسته", "2000000000022", "780000"),
            ("زعفران", "2000000000015", "1250000"),
        ] {
            let (names, cells) = row(&[
                ("name", name, name),
                ("code", code, code),
                ("price", price, price),
            ]);
            let painted = painter.paint(&names, &cells, fonts).unwrap();
            let typed = label_with(name, code, price);
            let expected = barchasb::render::render(&typed, fonts).unwrap();
            assert_same(&painted, &dots(&expected), name);
        }
    });
}

#[test]
fn a_row_that_cannot_be_drawn_is_broken_and_is_not_painted() {
    let objects = [
        rectangle([0.0, 0.0, 100.0, 60.0], 0.2),
        ean13([5.0, 30.0, 45.0, 22.0], "{code}"),
        text([5.0, 3.0, 90.0, 12.0], "{prise}", 12.0),
    ];
    let cells = [("code", "20000000000", "20000000000")];
    let found = problems(&objects, &cells);
    let broken: Vec<(usize, &str)> = found
        .iter()
        .filter_map(|problem| match problem {
            Problem::Broken { object, message } => Some((*object, message.as_str())),
            _ => None,
        })
        .collect();
    assert_eq!(broken.len(), 2, "{found:?}");
    assert_eq!(broken[0].0, 1);
    assert_eq!(
        broken[1],
        (
            2,
            "needs the column \"prise\", which the list does not have."
        )
    );

    let message = paint(&list_label(&objects), &cells).unwrap_err();
    assert!(
        message.contains('2') && message.contains("13 digits"),
        "{message}"
    );
}

#[test]
fn every_kind_of_wrong_value_makes_the_row_broken() {
    let area = [5.0, 5.0, 40.0, 20.0];
    let long = "9".repeat(5000);
    for (object, value) in [
        (code128(area, "{v}"), ""),
        (code128(area, "{v}"), "سلام"),
        (
            code128([5.0, 5.0, 8.0, 10.0], "{v}"),
            "A-LONG-CODE-1234567890",
        ),
        (qr(area, "{v}"), ""),
        (qr([5.0, 5.0, 4.0, 4.0], "{v}"), long.as_str()),
        (ean13(area, "{v}"), ""),
        (ean13(area, "{v}"), "200000000001"),
        (barcode(area, "ean8", "{v}"), ""),
        (barcode(area, "ean8", "{v}"), "96385070"),
        (barcode(area, "isbn", "{v}"), "سلام"),
        (barcode(area, "code39", "{v}"), "abc"),
        (barcode(area, "codabar", "{v}"), ""),
        (
            barcode([5.0, 5.0, 8.0, 10.0], "itf14", "{v}"),
            "09521234543213",
        ),
        (text([5.0, 5.0, 5.0, 3.0], "{v}", 20.0), long.as_str()),
    ] {
        let found = problems(std::slice::from_ref(&object), &[("v", value, value)]);
        assert!(
            found
                .iter()
                .any(|p| matches!(p, Problem::Broken { object: 0, .. })),
            "{object} with {:.20}: {found:?}",
            value
        );
    }
}

#[test]
fn only_a_value_that_was_made_smaller_is_said() {
    let long = "زعفران سرگل ممتاز صادراتی قائنات در جعبه خاتم";
    let area = [5.0, 5.0, 60.0, 14.0];
    let found = problems(&[text(area, "{name}", 30.0)], &[("name", long, long)]);
    let [
        Problem::Smaller {
            object: 0,
            from_pt,
            to_pt,
        },
    ] = found[..]
    else {
        panic!("{found:?}");
    };
    assert_eq!(from_pt, 30.0);
    assert!(to_pt < 30.0 && to_pt > 1.0, "{to_pt}");

    // A fixed text is made smaller too, but every row is the same then.
    assert_eq!(
        problems(&[text(area, long, 30.0)], &[("name", "a", "a")]),
        []
    );
    assert_eq!(
        problems(&[text(area, "{name}", 12.0)], &[("name", "a", "a")]),
        []
    );
}

#[test]
fn a_value_of_a_barcode_that_was_made_smaller_is_said() {
    let area = [5.0, 5.0, 30.0, 25.0];
    let big = |object: Value| with(object, "value_size_pt", 24);
    let code39 = big(barcode(area, "code39", "{code}"));
    let isbn = |width: f32| barcode([5.0, 5.0, width, 25.0], "isbn", "{code}");
    let cells = [("code", "ABC-1234", "ABC-1234")];
    let isbn_cells = [("code", "978-0-306-40615-7", "978-0-306-40615-7")];
    for (object, cells, wanted_pt) in [
        (code39.clone(), &cells, 24.0),
        (with(code39.clone(), "value_place", "above"), &cells, 24.0),
        (big(code128(area, "{code}")), &cells, 24.0),
        // The line above an ISBN has the usual size.
        (isbn(20.0), &isbn_cells, 7.0),
    ] {
        let found = problems(std::slice::from_ref(&object), cells);
        let [
            Problem::Smaller {
                object: 0,
                from_pt,
                to_pt,
            },
        ] = found[..]
        else {
            panic!("{object}: {found:?}");
        };
        assert_eq!(from_pt, wanted_pt, "{object}");
        assert!((4.0..wanted_pt).contains(&to_pt), "{object}: {to_pt}");
        // Without the value there is nothing to make smaller.
        let hidden = with(object, "show_text", false);
        assert_eq!(problems(&[hidden], cells), []);
    }

    // What fits is not said, and a typed value is the same on every label.
    for object in [
        barcode(area, "code39", "{code}"),
        code128(area, "{code}"),
        big(barcode(area, "code39", "ABC-1234")),
    ] {
        assert_eq!(
            problems(std::slice::from_ref(&object), &cells),
            [],
            "{object}"
        );
    }
    assert_eq!(problems(&[isbn(45.0)], &isbn_cells), []);
}

#[test]
fn a_value_that_lies_on_another_object_is_said_once() {
    // 20 pt fit into the 14 mm, so the text is not made smaller.
    let value = text([5.0, 5.0, 60.0, 14.0], "{name}", 20.0);
    let cells = [("name", "MMMMMMMM", "MMMMMMMM")];
    let across = line([5.0, 11.0, 60.0, 1.0]);
    assert_eq!(
        problems(&[value.clone(), across.clone()], &cells),
        [Problem::Overlaps {
            object: 0,
            other: 1
        }]
    );
    // Named after the object with the value, wherever it stands.
    assert_eq!(
        problems(&[across.clone(), value.clone()], &cells),
        [Problem::Overlaps {
            object: 1,
            other: 0
        }]
    );
    let both = problems(&[value.clone(), value.clone()], &cells);
    assert_eq!(both.len(), 1, "{both:?}");
    // Two fixed objects may lie on each other.
    let cross = line([30.0, 5.0, 1.0, 20.0]);
    assert_eq!(problems(&[across, cross], &cells), []);
    // The boxes meet but the dots do not: a frame around the value.
    let frame = rectangle([1.0, 1.0, 98.0, 50.0], 0.5);
    assert_eq!(problems(&[frame.clone(), value.clone()], &cells), []);
    let ring = ellipse([0.0, 0.0, 100.0, 60.0], 0.5);
    assert_eq!(
        problems(
            &[ring, text([30.0, 20.0, 40.0, 14.0], "{name}", 12.0)],
            &cells
        ),
        []
    );
}

#[test]
fn the_white_border_of_a_barcode_must_stay_white() {
    // The line lies in the box of the barcode, but on none of its black dots:
    // at the very left edge, where the barcode is white.
    for code in [
        ean13([20.0, 20.0, 45.0, 22.0], "{code}"),
        qr([20.0, 20.0, 22.0, 22.0], "{code}"),
        code128([20.0, 20.0, 45.0, 22.0], "{code}"),
        barcode([20.0, 20.0, 45.0, 22.0], "code39", "{code}"),
    ] {
        let edge = line([20.0, 20.0, 0.3, 5.0]);
        let found = problems(
            &[code.clone(), edge],
            &[("code", "2000000000015", "2000000000015")],
        );
        assert_eq!(
            found,
            [Problem::Overlaps {
                object: 0,
                other: 1
            }],
            "{code}"
        );
        // Beside the box is fine.
        let beside = line([19.0, 20.0, 0.3, 5.0]);
        let found = problems(
            &[code, beside],
            &[("code", "2000000000015", "2000000000015")],
        );
        assert_eq!(found, []);
    }
}

#[test]
fn a_value_that_a_white_inside_hides_is_said_once() {
    let white = |object: Value| with(object, "white_inside", true);
    let value = text([5.0, 5.0, 60.0, 14.0], "{price}", 20.0);
    let cells = [("price", "MMMMMMMM", "MMMMMMMM")];
    let on = |object: usize, other: usize| Problem::Overlaps { object, other };
    // A white box around the value: its outline touches nothing.
    let around = white(rectangle([1.0, 1.0, 98.0, 50.0], 0.5));
    assert_eq!(
        problems(&[value.clone(), around.clone()], &cells),
        [on(0, 1)]
    );
    // The outline crosses the value and the inside hides the rest: still once.
    let half = white(rectangle([30.0, 1.0, 60.0, 30.0], 0.5));
    assert_eq!(problems(&[value.clone(), half], &cells), [on(0, 1)]);
    // Also a barcode that is hidden.
    let code = ean13([20.0, 20.0, 45.0, 22.0], "{code}");
    let codes = [("code", "2000000000015", "2000000000015")];
    assert_eq!(problems(&[code, around.clone()], &codes), [on(0, 1)]);
    // On top of the white inside, nothing is wrong.
    assert_eq!(problems(&[around.clone(), value.clone()], &cells), []);
    // What is hidden is gone: a later line on that place is on nothing.
    let across = line([5.0, 11.0, 60.0, 1.0]);
    let found = problems(&[value.clone(), around.clone(), across], &cells);
    assert_eq!(found, [on(0, 1)]);
    // Objects without values may hide each other.
    let square = with(rectangle([1.0, 1.0, 98.0, 58.0], 0.5), "filled", true);
    let fixed = text([5.0, 5.0, 60.0, 14.0], "MMMM", 20.0);
    assert_eq!(problems(&[square.clone(), fixed, around], &cells), []);
}

#[test]
fn a_value_on_a_white_box_on_a_black_square_is_fine() {
    let square = with(rectangle([1.0, 1.0, 98.0, 58.0], 0.5), "filled", true);
    let cells = [("price", "MMMMMMMM", "MMMMMMMM")];
    let value = |y: f32| text([5.0, y, 60.0, 14.0], "{price}", 20.0);
    for cover in [
        rectangle([3.0, 3.0, 70.0, 22.0], 0.5),
        ellipse([0.0, 0.0, 100.0, 34.0], 0.5),
    ] {
        let cover = with(cover, "white_inside", true);
        // The one on the white box is fine, the one below it lies on the square.
        let objects = [square.clone(), cover.clone(), value(8.0)];
        assert_eq!(problems(&objects, &cells), [], "{cover}");
        let objects = [square.clone(), cover.clone(), value(40.0)];
        assert_eq!(
            problems(&objects, &cells),
            [Problem::Overlaps {
                object: 2,
                other: 0
            }],
            "{cover}"
        );
    }
}

#[test]
fn an_empty_value_in_a_text_is_said() {
    let objects = [text([5.0, 5.0, 60.0, 10.0], "وزن: {weight}", 12.0)];
    for empty in ["", "  "] {
        assert_eq!(
            problems(&objects, &[("weight", empty, empty)]),
            [Problem::Empty {
                object: 0,
                column: "weight".into()
            }]
        );
    }
    let alone = [text([5.0, 5.0, 60.0, 10.0], "{weight}", 12.0)];
    assert_eq!(
        problems(&alone, &[("weight", "", "")]),
        [Problem::Empty {
            object: 0,
            column: "weight".into()
        }]
    );
    assert_eq!(problems(&objects, &[("weight", "0", "0")]), []);
}

#[test]
fn problems_go_to_the_window_with_these_fields() {
    let problems = [
        Problem::Broken {
            object: 1,
            message: "m".into(),
        },
        Problem::Smaller {
            object: 2,
            from_pt: 30.0,
            to_pt: 20.0,
        },
        Problem::Overlaps {
            object: 3,
            other: 4,
        },
        Problem::Empty {
            object: 5,
            column: "c".into(),
        },
    ];
    assert_eq!(
        serde_json::to_value(problems).unwrap(),
        json!([
            { "kind": "broken", "object": 1, "message": "m" },
            { "kind": "smaller", "object": 2, "from_pt": 30.0, "to_pt": 20.0 },
            { "kind": "overlaps", "object": 3, "other": 4 },
            { "kind": "empty", "object": 5, "column": "c" },
        ])
    );
}

fn not_printed(object: Value) -> Value {
    with(object, "not_printed", true)
}

#[test]
fn an_object_that_is_not_printed_is_not_on_the_label_and_the_numbers_stay() {
    let frame = rectangle([1.0, 1.0, 98.0, 58.0], 0.5);
    let inner = rectangle([60.0, 10.0, 30.0, 20.0], 1.0);
    // Too few digits: printed, it would stop the print.
    let wrong = not_printed(ean13([5.0, 30.0, 45.0, 22.0], "123"));
    let objects = [frame.clone(), wrong.clone(), inner.clone()];
    let label = list_label(&objects);
    let without = list_label(&[frame.clone(), inner]);
    assert_eq!(problems(&objects, &[]), []);
    let expected = paint(&without, &[]).unwrap();
    assert_same(&paint(&label, &[]).unwrap(), &dots(&expected), "painted");

    // The third object is broken: it is still object 3, also with a value in
    // the hidden one.
    for hidden in [wrong, not_printed(ean13([5.0, 30.0, 45.0, 22.0], "{gone}"))] {
        let objects = [frame.clone(), hidden, ean13([50.0, 30.0, 45.0, 22.0], "12")];
        let found = problems(&objects, &[]);
        assert!(
            matches!(found[..], [Problem::Broken { object: 2, .. }]),
            "{found:?}"
        );
        let message = paint(&list_label(&objects), &[]).unwrap_err();
        assert!(message.contains("Object 3"), "{message}");
    }
}

#[test]
fn an_object_that_is_not_printed_overlaps_and_hides_nothing() {
    let value = text([5.0, 5.0, 60.0, 14.0], "{price}", 20.0);
    let cells = [("price", "MMMMMMMM", "MMMMMMMM")];
    let across = line([5.0, 11.0, 60.0, 1.0]);
    let white = with(rectangle([1.0, 1.0, 98.0, 50.0], 0.5), "white_inside", true);
    for other in [across.clone(), white.clone()] {
        // Printed, each of the two is a problem.
        assert_eq!(problems(&[value.clone(), other.clone()], &cells).len(), 1);
        let objects = [value.clone(), not_printed(other)];
        assert_eq!(problems(&objects, &cells), [], "{objects:?}");
        let painted = paint(&list_label(&objects), &cells).unwrap();
        let expected = paint(&list_label(std::slice::from_ref(&value)), &cells).unwrap();
        assert_same(&painted, &dots(&expected), "painted");
    }
    // The value itself is not printed: nothing is said about it either.
    let objects = [not_printed(value), across];
    assert_eq!(problems(&objects, &cells), []);
    let small = text([5.0, 30.0, 20.0, 8.0], "{price} {price} {price}", 40.0);
    let empty = text([5.0, 45.0, 40.0, 8.0], "{nothing}", 12.0);
    let cells = [("price", "MMMMMMMM", "MMMMMMMM"), ("nothing", "", "")];
    assert!(!problems(&[small.clone(), empty.clone()], &cells).is_empty());
    assert_eq!(
        problems(&[not_printed(small), not_printed(empty)], &cells),
        []
    );
}

#[test]
fn a_value_with_a_background_covers_what_lies_under_it() {
    let value = text([5.0, 5.0, 60.0, 14.0], "{price}", 20.0);
    let cells = [("price", "MMMMMMMM", "MMMMMMMM")];
    let on = |object: usize, other: usize| Problem::Overlaps { object, other };
    // Through the middle of the letters.
    let across = line([5.0, 11.5, 60.0, 1.0]);
    assert_eq!(
        problems(&[across.clone(), value.clone()], &cells),
        [on(1, 0)]
    );
    let code = ean13([20.0, 5.0, 45.0, 22.0], "5901234123457");
    for background in ["black", "white"] {
        let covered = with(value.clone(), "background", background);
        // On top, it covers the line and a code that is the same on every label.
        let found = problems(&[across.clone(), covered.clone()], &cells);
        assert_eq!(found, [], "{background}");
        let found = problems(&[code.clone(), covered.clone()], &cells);
        assert_eq!(found, [], "{background}");
        // What it hides is gone for a later object, too: only the later one counts.
        let found = problems(&[across.clone(), covered.clone(), across.clone()], &cells);
        assert_eq!(found, [on(1, 2)], "{background}");
        // Something later that lies on the text is still said.
        let found = problems(&[covered.clone(), across.clone()], &cells);
        assert_eq!(found, [on(0, 1)], "{background}");
    }
}

#[test]
fn a_background_that_hides_another_value_is_said_once() {
    let value = text([5.0, 5.0, 60.0, 14.0], "{price}", 20.0);
    let cells = [("price", "MMMMMMMM", "MMMMMMMM")];
    let on = |object: usize, other: usize| Problem::Overlaps { object, other };
    let code = ean13([20.0, 5.0, 45.0, 22.0], "{code}");
    let codes = [("code", "2000000000015", "2000000000015")];
    for background in ["black", "white"] {
        // A fixed text and a text with a value, over a value.
        for content in ["a", "{price}"] {
            let cover = text([1.0, 1.0, 98.0, 50.0], content, 10.0);
            let cover = with(cover, "background", background);
            let found = problems(&[value.clone(), cover], &cells);
            assert_eq!(found, [on(0, 1)], "{background}");
        }
        let cover = text([1.0, 1.0, 98.0, 50.0], "a", 10.0);
        let cover = with(cover, "background", background);
        let found = problems(&[code.clone(), cover.clone()], &codes);
        assert_eq!(found, [on(0, 1)], "{background}");
        // Without any value, two objects may lie on each other.
        let across = line([5.0, 11.5, 60.0, 1.0]);
        assert_eq!(problems(&[across, cover], &[]), [], "{background}");
    }
}

#[test]
fn an_empty_value_with_a_black_background_is_said_as_empty() {
    let value = text([5.0, 5.0, 60.0, 14.0], "{weight}", 12.0);
    let value = with(value, "background", "black");
    let empty = [Problem::Empty {
        object: 0,
        column: "weight".into(),
    }];
    let cells = [("weight", "", "")];
    assert_eq!(problems(std::slice::from_ref(&value), &cells), empty);
    let across = line([5.0, 11.5, 60.0, 1.0]);
    let found = problems(&[across, value], &cells);
    let empty_on_top = [Problem::Empty {
        object: 1,
        column: "weight".into(),
    }];
    assert_eq!(found, empty_on_top);
}
