//! The bytes for the printer.

use barchasb::bitmap::Bitmap;
use barchasb::label::Label;
use barchasb::settings::PrinterSettings;
use barchasb::tspl::{add_label, job_start, picture, to_tspl};

use crate::helpers::*;

#[test]
fn tspl_has_the_header_the_dots_and_the_copies() {
    let label = Label::from_json(&label_json(100.0, 60.0, &[])).unwrap();
    let mut bitmap = Bitmap::new(1181, 708);
    for (x, y) in [(0, 0), (7, 0), (8, 1), (1180, 707)] {
        bitmap.fill_black(x, y, 1, 1);
    }

    // 1 is white. 148 bytes hold 1181 dots and 3 unused (white) bits.
    let mut dots = vec![0xFF_u8; 148 * 708];
    dots[0] = 0b0111_1110;
    dots[148 + 1] = 0b0111_1111;
    dots[148 * 708 - 1] = 0b1111_0111;

    let mut expected = b"SIZE 100.0 mm, 60.0 mm\r\n\
        GAP 2 mm, 0 mm\r\n\
        SET TEAR ON\r\n\
        SET CUTTER OFF\r\n\
        SET PEEL OFF\r\n\
        CLS\r\n\
        BITMAP 0,0,148,708,1,"
        .to_vec();
    expected.extend(&dots);
    expected.extend(b"\r\nPRINT 1,3\r\n");

    let bytes = to_tspl(&label, &bitmap, 3, &PrinterSettings::default());
    assert_eq!(bytes.len(), expected.len());
    let first_difference = bytes.iter().zip(&expected).position(|(a, b)| a != b);
    assert_eq!(
        first_difference, None,
        "the bytes differ from this position on"
    );
}

#[test]
fn a_turned_label_is_turned_onto_the_roll() {
    let none = PrinterSettings::default();
    let one_dot = |width, height, x, y| {
        let mut bitmap = Bitmap::new(width, height);
        bitmap.fill_black(x, y, 1, 1);
        bitmap
    };
    let roll = Label::from_json(&label_json(100.0, 60.0, &[])).unwrap();
    // Where the top left dot of the label, as it is read, comes out on the roll.
    for (rotation, x, y) in [(0, 0, 0), (90, 1180, 0), (180, 1180, 707), (270, 0, 707)] {
        let sideways = rotation % 180 == 90;
        let (width_mm, height_mm) = if sideways {
            (60.0, 100.0)
        } else {
            (100.0, 60.0)
        };
        let json = turned_label_json(width_mm, height_mm, rotation, &[]);
        let label = Label::from_json(&json).unwrap();
        let (width, height) = if sideways { (708, 1181) } else { (1181, 708) };
        let sent = to_tspl(&label, &one_dot(width, height, 0, 0), 2, &none);
        let expected = to_tspl(&roll, &one_dot(1181, 708, x, y), 2, &none);
        assert!(sent == expected, "rotation {rotation}");
    }
}

#[test]
fn fill_black_ignores_dots_outside_the_bitmap() {
    let mut bitmap = Bitmap::new(10, 10);
    bitmap.fill_black(-5, -5, 7, 7);
    bitmap.fill_black(8, 8, 100, 100);
    bitmap.fill_black(20, 0, 5, 5);
    bitmap.fill_black(i32::MAX - 1, 0, 5, 5);
    bitmap.fill_black(0, 5, -3, 2);

    let drawn = ink(&bitmap).unwrap();
    assert_eq!(
        (drawn.left, drawn.top, drawn.right, drawn.bottom),
        (0, 0, 9, 9)
    );
    assert!(bitmap.is_black(1, 1) && !bitmap.is_black(2, 2));
    assert!(bitmap.is_black(9, 9) && !bitmap.is_black(7, 7));
}

/// The same as the printer's own driver sends for three pages: the start once,
/// then `CLS`, `BITMAP` and `PRINT` for each label.
#[test]
fn several_labels_go_into_one_job_with_one_start() {
    let label = Label::from_json(&label_json(100.0, 60.0, &[])).unwrap();
    let copies = [1, 3, 2];
    let mut expected = b"SIZE 100.0 mm, 60.0 mm\r\n\
        GAP 2 mm, 0 mm\r\n\
        SET TEAR ON\r\n\
        SET CUTTER OFF\r\n\
        SET PEEL OFF\r\n"
        .to_vec();
    let none = PrinterSettings::default();
    let mut job = job_start(&label, &none);
    for (number, copies) in copies.into_iter().enumerate() {
        // Each label has another dot, so the order shows.
        let mut bitmap = Bitmap::new(1181, 708);
        bitmap.fill_black(number as i32, 0, 1, 1);
        let mut dots = vec![0xFF_u8; 148 * 708];
        dots[0] = !(0b1000_0000 >> number);
        expected.extend(b"CLS\r\nBITMAP 0,0,148,708,1,");
        expected.extend(&dots);
        expected.extend(format!("\r\nPRINT 1,{copies}\r\n").as_bytes());
        add_label(&mut job, &picture(&label, &bitmap, &none), copies);
    }
    assert!(
        job == expected,
        "the job differs: {} bytes, expected {}",
        job.len(),
        expected.len()
    );
}

#[test]
fn a_job_of_one_label_is_what_it_was_before() {
    for rotation in [0, 90, 180, 270] {
        let (width, height) = if rotation % 180 == 90 {
            (60.0, 100.0)
        } else {
            (100.0, 60.0)
        };
        let label = Label::from_json(&turned_label_json(width, height, rotation, &[])).unwrap();
        let mut bitmap = Bitmap::new((width * 11.81) as usize, (height * 11.81) as usize);
        bitmap.fill_black(3, 5, 40, 20);
        for settings in [
            PrinterSettings::default(),
            settings(Some(9), Some(2.0), 1.0, -1.0),
        ] {
            let mut job = job_start(&label, &settings);
            add_label(&mut job, &picture(&label, &bitmap, &settings), 7);
            let one = to_tspl(&label, &bitmap, 7, &settings);
            assert!(job == one, "rotation {rotation}");
        }
    }
}

fn settings(
    darkness: Option<u8>,
    speed: Option<f32>,
    shift_x_mm: f32,
    shift_y_mm: f32,
) -> PrinterSettings {
    PrinterSettings {
        darkness,
        speed,
        shift_x_mm,
        shift_y_mm,
    }
}

#[test]
fn darkness_and_speed_stand_between_the_start_and_the_first_label() {
    let label = Label::from_json(&label_json(100.0, 60.0, &[])).unwrap();
    let mut bitmap = Bitmap::new(1181, 708);
    bitmap.fill_black(3, 5, 40, 20);
    let without = to_tspl(&label, &bitmap, 2, &PrinterSettings::default());
    let start = without.windows(5).position(|w| w == b"CLS\r\n").unwrap();
    assert!(without[..start].ends_with(b"SET PEEL OFF\r\n"));

    for (darkness, speed, lines) in [
        (Some(10), Some(3.0), "DENSITY 10\r\nSPEED 3\r\n"),
        (Some(10), None, "DENSITY 10\r\n"),
        (Some(0), None, "DENSITY 0\r\n"),
        (Some(15), Some(14.0), "DENSITY 15\r\nSPEED 14\r\n"),
        (None, Some(1.5), "SPEED 1.5\r\n"),
    ] {
        let mut expected = without.clone();
        expected.splice(start..start, lines.bytes());
        let sent = to_tspl(&label, &bitmap, 2, &settings(darkness, speed, 0.0, 0.0));
        assert!(sent == expected, "{darkness:?}, {speed:?}");
    }
}

/// Right and down are those of the roll, also for a turned label.
#[test]
fn a_shift_moves_the_dots_on_the_roll_and_what_leaves_is_lost() {
    // Dots as they come out on the roll: the four corners, and one in the middle.
    let on_roll = [(0, 0), (1180, 0), (0, 707), (1180, 707), (500, 300)];
    let roll = Label::from_json(&label_json(100.0, 60.0, &[])).unwrap();
    let none = PrinterSettings::default();

    for rotation in [0, 90, 180, 270] {
        let sideways = rotation % 180 == 90;
        let (width_mm, height_mm) = if sideways {
            (60.0, 100.0)
        } else {
            (100.0, 60.0)
        };
        let json = turned_label_json(width_mm, height_mm, rotation, &[]);
        let label = Label::from_json(&json).unwrap();
        let (width, height) = if sideways { (708, 1181) } else { (1181, 708) };
        // The same dots as they lie on the label as it is read.
        let mut bitmap = Bitmap::new(width, height);
        for (x, y) in on_roll {
            let (x, y) = match rotation {
                90 => (y, 1180 - x),
                180 => (1180 - x, 707 - y),
                270 => (707 - y, x),
                _ => (x, y),
            };
            bitmap.fill_black(x, y, 1, 1);
        }

        // 1 mm is 12 dots.
        for (x_mm, y_mm, right, down) in [
            (0.0, 0.0, 0, 0),
            (1.0, 0.0, 12, 0),
            (0.0, 1.0, 0, 12),
            (-1.0, 0.0, -12, 0),
            (0.0, -1.0, 0, -12),
            (0.5, -2.0, 6, -24),
            (10.0, 10.0, 118, 118),
            (-10.0, -10.0, -118, -118),
        ] {
            let mut moved = Bitmap::new(1181, 708);
            for (x, y) in on_roll {
                // `fill_black` leaves out what is outside the roll.
                moved.fill_black(x + right, y + down, 1, 1);
            }
            let sent = to_tspl(&label, &bitmap, 1, &settings(None, None, x_mm, y_mm));
            let expected = to_tspl(&roll, &moved, 1, &none);
            assert!(
                sent == expected,
                "rotation {rotation}, shift {x_mm}, {y_mm}"
            );
        }
    }
}
