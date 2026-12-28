//! The 2D codes: Data Matrix, PDF417 and Aztec (and GS1 Data Matrix where it
//! is drawn the same way). `zbarimg` reads none of them, so ZXing-C++ does.

use std::fs;
use std::time::{Duration, Instant};

use barchasb::bitmap::Bitmap;

use crate::helpers::*;

/// The kind, its format for ZXing and the white border in modules on each side.
const KINDS: [(&str, &str, usize); 3] = [
    ("data_matrix", "DataMatrix", 1),
    ("pdf417", "PDF417", 2),
    ("aztec", "Aztec", 1),
];

/// English, with signs, with letters beyond English, Persian and two lines.
const DATA: [&str; 5] = [
    "BARCHASB-12345",
    "ABCDEF-GHI",
    "25°C café",
    "سلام ۱۲۳ کالا",
    "two\nlines",
];

const GS1: &str = "(01)09506000134352(10)ABC123(17)261231";

#[test]
fn zxing_reads_the_2d_codes_upright_and_turned() {
    for (kind, format, _) in KINDS {
        for (i, data) in DATA.into_iter().enumerate() {
            for rotation in [0, 90] {
                // Turned, the box is as high as it was wide.
                let area = match rotation {
                    0 => [10.0, 5.0, 70.0, 45.0],
                    _ => [30.0, 2.0, 45.0, 56.0],
                };
                let object = with(barcode(area, kind, data), "rotation", rotation);
                let bitmap = draw(object).unwrap();
                ink(&bitmap).unwrap().assert_inside(area);
                let file = temp_dir(&format!("square-{kind}-{i}-{rotation}")).join("label.png");
                fs::write(&file, bitmap.to_png().unwrap()).unwrap();
                let found = zxing(&file, format);
                let what = format!("{kind} {data:?} turned {rotation}: {found:?}");
                assert_eq!(found.len(), 1, "{what}");
                assert_eq!(found[0].format, format, "{what}");
                assert_eq!(found[0].text, data, "{what}");
            }
        }
    }
}

fn gcd(a: usize, b: usize) -> usize {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// The size of one module and the columns and rows of the code, without its
/// white border.
fn modules(bitmap: &Bitmap) -> (usize, usize, usize) {
    let ink = ink(bitmap).expect("nothing was drawn");
    let (left, top) = (ink.left as usize, ink.top as usize);
    let (right, bottom) = (ink.right as usize + 1, ink.bottom as usize + 1);
    let rows: Vec<Vec<bool>> = (top..bottom)
        .map(|y| (left..right).map(|x| bitmap.is_black(x, y)).collect())
        .collect();
    let columns = (0..right - left).map(|x| rows.iter().map(|row| row[x]).collect::<Vec<bool>>());
    // Where the colour changes, a new module starts.
    let module = rows.iter().cloned().chain(columns).fold(0, |module, line| {
        line.chunk_by(|a, b| a == b)
            .fold(module, |module, run| gcd(module, run.len()))
    });
    (module, (right - left) / module, (bottom - top) / module)
}

fn codes() -> [(&'static str, &'static str, usize); 4] {
    let [a, b, c] = KINDS.map(|(kind, _, white)| (kind, "BARCHASB-12345", white));
    [a, b, c, ("gs1_data_matrix", GS1, 1)]
}

#[test]
fn a_2d_code_is_in_the_middle_as_big_as_fits_with_its_white_border() {
    for (kind, data, white) in codes() {
        for [width, height] in [[40.0, 25.0], [25.0, 40.0], [31.3, 30.0]] {
            let area = [0.0, 0.0, width, height];
            let bitmap = draw_alone(barcode(area, kind, data)).unwrap();
            let what = format!("{kind} in {width} x {height}");
            let (module, columns, rows) = modules(&bitmap);
            assert!(module >= 2, "{what}: a module of {module} dots");
            let fits =
                (bitmap.width / (columns + 2 * white)).min(bitmap.height / (rows + 2 * white));
            assert_eq!(module, fits, "{what}: {columns} x {rows} modules");
            let ink = ink(&bitmap).unwrap();
            let left = (bitmap.width - columns * module) / 2;
            let top = (bitmap.height - rows * module) / 2;
            assert!(ink.left.abs_diff(left as i32) <= 1, "{what}: {ink:?}");
            assert!(ink.top.abs_diff(top as i32) <= 1, "{what}: {ink:?}");
        }
    }
}

#[test]
fn a_2d_code_fits_2_dots_per_module_and_no_smaller_box() {
    for (kind, data, white) in codes() {
        let big = draw_alone(barcode([0.0, 0.0, 80.0, 60.0], kind, data)).unwrap();
        let (_, columns, rows) = modules(&big);
        let width = 2 * (columns + 2 * white);
        let height = 2 * (rows + 2 * white);
        let sized =
            |width, height| barcode([0.0, 0.0, dots_wide(width), dots_wide(height)], kind, data);
        let smallest = draw_alone(sized(width, height))
            .unwrap_or_else(|message| panic!("{kind} in {width} x {height} dots: {message}"));
        assert_eq!(modules(&smallest), (2, columns, rows), "{kind}");
        for (width, height) in [(width - 1, height), (width, height - 1)] {
            assert_eq!(
                draw(sized(width, height)).map(|_| ()).unwrap_err(),
                format!("Object 1 ({kind}) is too big for its box. Make the box bigger."),
                "{width} x {height} dots"
            );
        }
    }
}

#[test]
fn a_2d_code_never_writes_its_value() {
    let area = [0.0, 0.0, 50.0, 30.0];
    for (kind, data, _) in codes() {
        let hidden = with(barcode(area, kind, data), "show_text", false);
        let hidden = dots(&draw_alone(hidden).unwrap());
        let shown = with(barcode(area, kind, data), "show_text", true);
        assert_same(&draw_alone(shown.clone()).unwrap(), &hidden, kind);
        // Nothing about the value counts, so not even its font is needed.
        let other = with(with(shown, "value_size_pt", 40), "value_place", "above");
        let other = with(other, "value_font", "No Such Font");
        assert_same(&draw_alone(other).unwrap(), &hidden, kind);
    }
}

#[test]
fn too_much_data_is_a_quick_error_and_no_crash() {
    let area = [0.0, 0.0, 95.0, 55.0];
    for data in ["A".repeat(5000), "A".repeat(100_000), "س".repeat(5000)] {
        for (kind, _, _) in KINDS {
            let start = Instant::now();
            let message = draw(barcode(area, kind, &data)).map(|_| ()).unwrap_err();
            // Generous, because tests are built without optimisation.
            assert!(
                start.elapsed() < Duration::from_secs(5),
                "{kind}, {} bytes: {:?}",
                data.len(),
                start.elapsed()
            );
            let wanted =
                format!("Object 1 ({kind}) could not be made. It may have too much data. (");
            assert!(message.starts_with(&wanted), "{message}");
        }
        // GS1 limits each field, so this is wrong data there.
        let data = format!("(99){data}");
        let start = Instant::now();
        let message = draw(barcode(area, "gs1_data_matrix", &data))
            .map(|_| ())
            .unwrap_err();
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "{:?}",
            start.elapsed()
        );
        assert!(
            message.starts_with("Object 1 (gs1_data_matrix) has wrong GS1 data. ("),
            "{message:.200}"
        );
    }
    // Aztec is slow with long data, so what no Aztec can hold is refused before.
    let message = draw(barcode(area, "aztec", &"1".repeat(3833)))
        .map(|_| ())
        .unwrap_err();
    assert_eq!(
        message,
        "Object 1 (aztec) could not be made. It may have too much data. (more than 3832 bytes)"
    );
}
