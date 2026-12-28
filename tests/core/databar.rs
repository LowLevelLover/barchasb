//! The six kinds of GS1 DataBar. Their bars are compared with those of Zint
//! 2.16.0, kept in `tests/data/zint/`, and ZXing-C++ reads them back.
//!
//! Each file there holds what `zint ... --dump` printed: one line per row of the
//! symbol, in hex, the leftmost module first. The command stands beside the
//! file name below. The heights of the rows are those of
//! `zint --compliantheight`, which a dump does not hold.

use std::fs;
use std::path::Path;

use barchasb::bitmap::{Bitmap, mm_to_dots};
use barchasb::columns::calculate;
use barchasb::dates::parse_day;
use barchasb::fill::fill;
use barchasb::label::{Label, ListFile};
use barchasb::painter::{Painter, Problem};
use serde_json::{Value, json};

use crate::helpers::*;

const ZINT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/zint");

/// Heights of the rows in modules. They start again when there are more rows.
const OMNI: &[usize] = &[33];
const STACKED: &[usize] = &[5, 1, 7];
const STACKED_OMNI: &[usize] = &[33, 1, 1, 1];
const LIMITED: &[usize] = &[10];
const EXPANDED: &[usize] = &[34];
const EXPANDED_STACKED: &[usize] = &[34, 1, 1, 1];

struct Symbol {
    /// The file of Zint and the command that made it.
    file: &'static str,
    kind: &'static str,
    /// The data as the user types it.
    data: &'static str,
    /// How many modules a row has.
    modules: usize,
    heights: &'static [usize],
}

const fn symbol(
    file: &'static str,
    kind: &'static str,
    data: &'static str,
    modules: usize,
    heights: &'static [usize],
) -> Symbol {
    Symbol {
        file,
        kind,
        data,
        modules,
        heights,
    }
}

const PRODUCT: &str = "09506000134352";

const SYMBOLS: [Symbol; 10] = [
    // zint -b 29 -d 09506000134352 --dump
    symbol("omni-01", "databar_omni", PRODUCT, 96, OMNI),
    // zint -b 79 -d 09506000134352 --dump
    symbol("stacked-01", "databar_stacked", PRODUCT, 50, STACKED),
    // zint -b 80 -d 09506000134352 --dump
    symbol(
        "stackedomni-01",
        "databar_stacked_omni",
        PRODUCT,
        50,
        STACKED_OMNI,
    ),
    // zint -b 30 -d 09506000134352 --dump
    symbol("limited-01", "databar_limited", PRODUCT, 79, LIMITED),
    // zint -b 30 -d 15012345678907 --dump
    symbol(
        "limited-08",
        "databar_limited",
        "15012345678907",
        79,
        LIMITED,
    ),
    // zint -b 31 -d '[01]90012345678908[3103]001750' --dump
    symbol(
        "expanded-04",
        "databar_expanded",
        "(01)90012345678908(3103)001750",
        151,
        EXPANDED,
    ),
    // zint -b 31 -d '[10]ABCDEFGHIJKLMNOPQRST[21]a' --dump
    symbol(
        "expanded-50",
        "databar_expanded",
        "(10)ABCDEFGHIJKLMNOPQRST(21)a",
        379,
        EXPANDED,
    ),
    // zint -b 81 -d '[01]09506000134352[17]261231[10]ABC123' --cols=2 --dump
    symbol(
        "expstacked-03",
        "databar_expanded_stacked",
        "(01)09506000134352(17)261231(10)ABC123",
        102,
        EXPANDED_STACKED,
    ),
    // zint -b 81 -d '[01]09506000134352[17]261231[10]abcdefghijklmnopqrst' --cols=2 --dump
    symbol(
        "expstacked-41",
        "databar_expanded_stacked",
        "(01)09506000134352(17)261231(10)abcdefghijklmnopqrst",
        102,
        EXPANDED_STACKED,
    ),
    // zint -b 81 -d '[10]ABCDEFGHIJKLMNOPQRST[21]a' --cols=2 --dump
    symbol(
        "expstacked-50",
        "databar_expanded_stacked",
        "(10)ABCDEFGHIJKLMNOPQRST(21)a",
        102,
        EXPANDED_STACKED,
    ),
];

/// Every kind with data for it.
const KINDS: [(&str, &str); 6] = [
    ("databar_omni", PRODUCT),
    ("databar_stacked", PRODUCT),
    ("databar_stacked_omni", PRODUCT),
    ("databar_limited", PRODUCT),
    ("databar_expanded", "(01)09506000134352(10)ABC123"),
    ("databar_expanded_stacked", "(01)09506000134352(10)ABC123"),
];

/// The kinds whose data is a product number.
const DIGIT_KINDS: [&str; 4] = [
    "databar_omni",
    "databar_stacked",
    "databar_stacked_omni",
    "databar_limited",
];

const TOO_BIG: &str = "is too big for its box. Make the box bigger.";

fn sized(kind: &str, data: &str, width: usize, height: usize) -> Value {
    let area = [0.0, 0.0, dots_wide(width), dots_wide(height)];
    barcode(area, kind, data)
}

fn bare(object: Value) -> Value {
    with(object, "show_text", false)
}

/// The rows of modules of a file of Zint.
fn rows_of(symbol: &Symbol) -> Vec<Vec<bool>> {
    let path = Path::new(ZINT).join(format!("{}.txt", symbol.file));
    let dump = fs::read_to_string(path).unwrap();
    dump.lines()
        .map(|line| {
            let mut row: Vec<bool> = line
                .chars()
                .filter_map(|c| c.to_digit(16))
                .flat_map(|nibble| (0..4).rev().map(move |bit| nibble >> bit & 1 == 1))
                .collect();
            assert!(row.len() >= symbol.modules, "{}", symbol.file);
            row.truncate(symbol.modules);
            row
        })
        .collect()
}

/// How high each of this many rows is, in modules.
fn heights_of(symbol: &Symbol, rows: usize) -> Vec<usize> {
    symbol.heights.iter().copied().cycle().take(rows).collect()
}

/// The bars of the symbol with this many dots per module, one white module left
/// and right of them.
fn picture_of(symbol: &Symbol, module: usize) -> Vec<Vec<bool>> {
    let rows = rows_of(symbol);
    let heights = heights_of(symbol, rows.len());
    rows.iter()
        .zip(heights)
        .flat_map(|(row, height)| {
            let mut line = vec![false; module];
            for &black in row {
                line.extend(std::iter::repeat_n(black, module));
            }
            line.extend(std::iter::repeat_n(false, module));
            std::iter::repeat_n(line, height * module)
        })
        .collect()
}

#[test]
fn the_bars_of_every_databar_are_those_of_zint() {
    for symbol in &SYMBOLS {
        let module = if symbol.modules > 300 { 3 } else { 4 };
        let expected = picture_of(symbol, module);
        let object = bare(sized(
            symbol.kind,
            symbol.data,
            expected[0].len(),
            expected.len(),
        ));
        let bitmap =
            draw_alone(object).unwrap_or_else(|message| panic!("{}: {message}", symbol.file));
        assert_same(&bitmap, &expected, symbol.file);
    }
}

#[test]
fn zxing_reads_every_databar_upright_and_turned_with_and_without_the_value() {
    let cases = [
        ("databar_omni", PRODUCT, "DataBar", PRODUCT),
        ("databar_stacked", PRODUCT, "DataBar", PRODUCT),
        ("databar_stacked_omni", PRODUCT, "DataBar", PRODUCT),
        (
            "databar_limited",
            PRODUCT,
            "DataBarLimited",
            "0109506000134352",
        ),
        (
            "databar_limited",
            "19521234543210",
            "DataBarLimited",
            "0119521234543210",
        ),
        (
            "databar_expanded",
            "(01)09506000134352(10)ABC123(17)261231",
            "DataBarExpanded",
            "010950600013435210ABC123\u{1d}17261231",
        ),
        (
            "databar_expanded_stacked",
            "(01)09506000134352(17)261231(10)ABC123",
            "DataBarExpanded",
            "01095060001343521726123110ABC123",
        ),
    ];
    for (i, (kind, data, format, read)) in cases.into_iter().enumerate() {
        for show_text in [true, false] {
            for rotation in [0, 90] {
                let area = match rotation {
                    0 => [5.0, 5.0, 80.0, 40.0],
                    _ => [30.0, 2.0, 40.0, 56.0],
                };
                let object = with(barcode(area, kind, data), "show_text", show_text);
                let bitmap = draw(with(object, "rotation", rotation)).unwrap();
                ink(&bitmap).unwrap().assert_inside(area);
                let file =
                    temp_dir(&format!("databar-{i}-{show_text}-{rotation}")).join("label.png");
                fs::write(&file, bitmap.to_png().unwrap()).unwrap();
                let found = zxing(&file, format);
                let what =
                    format!("{kind} {data}, value {show_text}, turned {rotation}: {found:?}");
                assert_eq!(found.len(), 1, "{what}");
                assert_eq!(found[0].format, format, "{what}");
                assert_eq!(found[0].text, read, "{what}");
            }
        }
    }
}

/// The rows of dots that hold the value of this size below or above the bars,
/// and those for the bars.
fn split(
    height: usize,
    size_pt: f32,
    place: &str,
) -> (std::ops::Range<usize>, std::ops::Range<usize>) {
    let value = mm_to_dots(4.0 * size_pt / 7.0) as usize;
    if place == "below" {
        (height - value..height, 0..height - value)
    } else {
        (0..value, value..height)
    }
}

fn rows(bitmap: &Bitmap, range: std::ops::Range<usize>) -> Vec<Vec<bool>> {
    dots(bitmap)[range].to_vec()
}

#[test]
fn the_value_is_the_product_with_its_number_or_the_data_as_typed() {
    let area = [0.0, 0.0, 70.0, 30.0];
    let cases = KINDS.map(|(kind, data)| match data {
        PRODUCT => (kind, data, "(01)09506000134352"),
        typed => (kind, data, typed),
    });
    let gs1_128 = (
        "gs1_128",
        "(01)09506000134352(10)ABC123",
        "(01)09506000134352(10)ABC123",
    );
    for (kind, data, written) in cases.into_iter().chain([gs1_128]) {
        for place in ["below", "above"] {
            let object = with(barcode(area, kind, data), "value_place", place);
            let drawn = draw_alone(object).unwrap();
            // A Code 128 writes its data as it is, in the same way.
            let same_value = with(code128(area, written), "value_place", place);
            let same_value = draw_alone(same_value).unwrap();
            let (value, _) = split(drawn.height, 7.0, place);
            let wanted = rows(&same_value, value.clone());
            assert!(wanted.concat().contains(&true), "no value");
            assert!(
                rows(&drawn, value) == wanted,
                "{kind} {place}: the value is not {written}"
            );
        }
    }
    // Without the last digit, the value still has all 14.
    for kind in DIGIT_KINDS {
        let full = draw_alone(barcode(area, kind, PRODUCT)).unwrap();
        let short = draw_alone(barcode(area, kind, "0950600013435")).unwrap();
        assert_same(&short, &dots(&full), kind);
    }
}

#[test]
fn a_databar_takes_13_or_14_digits_and_checks_the_last() {
    let area = [0.0, 0.0, 70.0, 30.0];
    for kind in DIGIT_KINDS {
        let error = |data: &str| error_of(barcode(area, kind, data));
        let message = |problem: &str| format!("Object 1 ({kind}) {problem}");
        assert_eq!(
            error("09506000134353"),
            message("has a wrong last digit. It should be 2.")
        );
        for data in [
            "095060001343",
            "095060001343521",
            "0950600013435a",
            "(01)09506000134352",
            "۰۹۵۰۶۰۰۰۱۳۴۳۵",
        ] {
            assert_eq!(error(data), message("needs 13 or 14 digits."), "{data}");
        }
        assert_eq!(error(""), message("has no data."));
    }
}

#[test]
fn a_databar_limited_starts_with_0_or_1() {
    let area = [0.0, 0.0, 70.0, 30.0];
    draw_alone(barcode(area, "databar_limited", "19521234543210")).unwrap();
    assert_eq!(
        error_of(barcode(area, "databar_limited", "2952123454321")),
        "Object 1 (databar_limited) must start with 0 or 1."
    );
    // The other kinds take any first digit.
    for kind in &DIGIT_KINDS[..3] {
        draw_alone(barcode(area, kind, "2952123454321")).expect(kind);
    }
}

#[test]
fn a_databar_in_one_row_fills_the_room_beside_its_value() {
    let one_row = [
        ("databar_omni", PRODUCT, 96, 33),
        ("databar_limited", PRODUCT, 79, 10),
        (
            "databar_expanded",
            "(01)90012345678908(3103)001750",
            151,
            34,
        ),
    ];
    for (kind, data, modules, height) in one_row {
        for place in ["below", "above"] {
            // Wide enough for more, so the height limits the module to 3 dots:
            // with 4 dots the row would be lower than its standard height.
            let room = height * 4 - 1;
            let low = sized(kind, data, (modules + 2) * 6, room + 47);
            // Narrow and high: the width limits the module.
            let narrow = sized(kind, data, (modules + 2) * 3 + 1, height * 3 + 200);
            for object in [low, narrow] {
                let object = with(object, "value_place", place);
                let bitmap = draw_alone(object).unwrap();
                let (_, bars) = split(bitmap.height, 7.0, place);
                let lines = rows(&bitmap, bars);
                assert!(lines[0].contains(&true), "{kind} {place}: no bars");
                assert!(
                    lines.iter().all(|line| line == &lines[0]),
                    "{kind} {place}: the bars do not fill their room"
                );
                let narrowest = lines[0]
                    .chunk_by(|a, b| a == b)
                    .map(<[bool]>::len)
                    .min()
                    .unwrap();
                assert_eq!(narrowest, 3, "{kind} {place}: the module");
                // Centred from left to right.
                let first = lines[0].iter().position(|&black| black).unwrap();
                let last = lines[0].iter().rposition(|&black| black).unwrap();
                let white = (first, bitmap.width - 1 - last);
                // A DataBar may begin or end with up to 6 white modules.
                assert!(
                    white.0.abs_diff(white.1) <= 6 * 3,
                    "{kind} {place}: white {white:?}"
                );
            }
        }
    }
}

#[test]
fn a_stacked_databar_keeps_its_proportions_and_stands_in_the_middle() {
    for symbol in SYMBOLS.iter().filter(|symbol| symbol.heights.len() > 1) {
        let expected = picture_of(symbol, 6);
        let (width, height) = (expected[0].len(), expected.len());
        for place in ["below", "above"] {
            // Too high (the width limits the module), then too wide.
            for (box_width, extra) in [(width, 101), (width + 90, 0)] {
                let object = sized(symbol.kind, symbol.data, box_width, height + extra + 47);
                let bitmap = draw_alone(with(object, "value_place", place)).unwrap();
                let (_, room) = split(bitmap.height, 7.0, place);
                let lines = rows(&bitmap, room);
                let top = extra / 2;
                let left = (box_width - width) / 2;
                let what = format!(
                    "{} {place}, {box_width} wide, {extra} to spare",
                    symbol.file
                );
                for (y, line) in lines.iter().enumerate() {
                    let mut wanted = vec![false; box_width];
                    if let Some(row) = y.checked_sub(top).and_then(|y| expected.get(y)) {
                        wanted[left..left + width].copy_from_slice(row);
                    }
                    assert!(line == &wanted, "{what}: row {y} of the room differs");
                }
            }
        }
    }
}

#[test]
fn a_databar_fits_2_dots_per_module_and_no_smaller_box() {
    for symbol in &SYMBOLS {
        let rows = rows_of(symbol);
        let high: usize = heights_of(symbol, rows.len()).iter().sum();
        let (width, height) = (2 * (symbol.modules + 2), 2 * high);
        let too_big = format!("Object 1 ({}) {TOO_BIG}", symbol.kind);
        // Higher than the 3 mm that any code needs, also where the rows are low.
        let spare = height.max(60);
        let object = |width, height| bare(sized(symbol.kind, symbol.data, width, height));
        draw_alone(object(width, spare))
            .unwrap_or_else(|message| panic!("{}: {message}", symbol.file));
        assert_eq!(
            error_of(object(width - 1, spare)),
            too_big,
            "{}",
            symbol.file
        );
        if height > 40 {
            draw_alone(object(width, height))
                .unwrap_or_else(|message| panic!("{}: {message}", symbol.file));
            assert_eq!(
                error_of(object(width, height - 1)),
                too_big,
                "{}",
                symbol.file
            );
        }
    }
    // As any code with bars, it must be 3 mm high.
    let area = [0.0, 0.0, 60.0, 2.9];
    assert_eq!(
        error_of(bare(barcode(area, "databar_limited", PRODUCT))),
        "Object 1 (databar_limited) is too low to scan. Make the box higher."
    );
}

/// The label of one object, with a list.
fn list_label(object: Value) -> Label {
    let mut json: Value = serde_json::from_str(&label_json(100.0, 60.0, &[object])).unwrap();
    json["list"] = json!({ "file": "list.csv" });
    Label::from_json(&json.to_string()).unwrap()
}

#[test]
fn a_databar_from_a_list_needs_all_14_digits() {
    let area = [5.0, 5.0, 60.0, 30.0];
    let columns = serde_json::from_value(json!({ "code": { "show": "barcode" } })).unwrap();
    let list: ListFile = serde_json::from_value(json!({ "file": "list.csv" })).unwrap();
    let row = |code: &str| {
        let today = parse_day("2026-12-28").unwrap();
        calculate(&table(&["code"], &[&[code]]), &columns, today)
    };
    // An EAN-13, as a shop's list holds it.
    let ean = "9506000134352";
    for kind in DIGIT_KINDS {
        let label = list_label(barcode(area, kind, "{code}"));
        let values = row(ean);
        assert_eq!(
            fill(
                &label.objects[0],
                &values.names,
                &values.rows[0],
                Some(&list)
            )
            .map(|_| ())
            .unwrap_err(),
            "needs 14 digits, but the list gives 13. \
             Excel drops a 0 in front: store the column as text.",
            "{kind}"
        );

        // With a 0 in front it has all of them.
        let label = list_label(barcode(area, kind, "0{code}"));
        let painted = with_fonts(|fonts| {
            let painter = Painter::new(&label, fonts);
            assert_eq!(painter.check(&values.names, &values.rows[0], fonts), []);
            painter.paint(&values.names, &values.rows[0], fonts)
        })
        .unwrap();
        let by_hand = draw(barcode(area, kind, PRODUCT)).unwrap();
        assert_same(&painted, &dots(&by_hand), kind);
    }
}

#[test]
fn a_databar_value_that_was_made_smaller_is_said() {
    for (kind, data) in KINDS {
        let object = barcode([5.0, 5.0, 45.0, 45.0], kind, "{code}");
        let object = with(object, "value_size_pt", 24);
        let label = list_label(object);
        let columns = serde_json::from_value(json!({ "code": { "show": "barcode" } })).unwrap();
        let today = parse_day("2026-12-28").unwrap();
        let values = calculate(&table(&["code"], &[&[data]]), &columns, today);
        let found = with_fonts(|fonts| {
            Painter::new(&label, fonts).check(&values.names, &values.rows[0], fonts)
        });
        assert!(
            matches!(found[..], [Problem::Smaller { object: 0, .. }]),
            "{kind}: {found:?}"
        );
    }
}
