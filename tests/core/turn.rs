//! Turned objects, and the label as the sum of its objects.

use std::fs;

use barchasb::bitmap::mm_to_dots;
use image::imageops;
use serde_json::Value;

use crate::helpers::*;
use crate::picture::{l_shape, png_of};

/// An object and the size of its box when it is not turned.
type Maker = (&'static str, [f32; 2], fn(Box4) -> Value);

/// One of every type, each with content that looks different when turned.
fn makers() -> [Maker; 9] {
    [
        ("text", [60.0, 22.0], |area| text(area, "Hi سلام 25", 24.0)),
        ("code128", [60.0, 25.0], |area| code128(area, "ABC-123")),
        ("qr", [30.0, 30.0], |area| qr(area, "ABC-123")),
        ("ean13", [42.0, 28.0], |area| ean13(area, "5901234123457")),
        ("barcode", [50.0, 27.0], |area| {
            with(
                barcode(area, "itf14", "0952123454321"),
                "value_place",
                "above",
            )
        }),
        ("rectangle", [30.0, 14.0], |area| {
            with(rectangle(area, 1.0), "corner_mm", 4.0)
        }),
        ("ellipse", [30.0, 14.0], |area| ellipse(area, 1.0)),
        ("line", [30.0, 1.3], line),
        ("image", [30.0, 20.0], |area| image(area, &l_shape(90, 60))),
    ]
}

/// The box as seen on the label: width and height change places at 90 and 270.
fn seen_box(x: f32, y: f32, [width, height]: [f32; 2], rotation: u16) -> Box4 {
    if rotation % 180 == 90 {
        [x, y, height, width]
    } else {
        [x, y, width, height]
    }
}

/// Turns the dots clockwise by a quarter turn, `quarters` times.
fn turned(mut dots: Vec<Vec<bool>>, quarters: u16) -> Vec<Vec<bool>> {
    for _ in 0..quarters {
        dots = (0..dots[0].len())
            .map(|column| dots.iter().rev().map(|row| row[column]).collect())
            .collect();
    }
    dots
}

#[test]
fn a_turned_object_is_exactly_the_turned_unturned_one() {
    for (name, size, make) in makers() {
        let plain = draw_alone(make(seen_box(10.0, 5.0, size, 0))).expect(name);
        assert_eq!(
            (plain.width as i32, plain.height as i32),
            (mm_to_dots(size[0]), mm_to_dots(size[1])),
            "{name}: the bitmap is not as big as the box"
        );
        assert!(ink(&plain).is_some(), "{name}: nothing drawn");
        for rotation in [0, 90, 180, 270] {
            let object = make(seen_box(10.0, 5.0, size, rotation));
            let drawn = draw_alone(with(object, "rotation", rotation)).expect(name);
            let expected = turned(dots(&plain), rotation / 90);
            assert_same(&drawn, &expected, &format!("{name} at {rotation}"));
            // The greys for the screen turn with the dots.
            let mut picture = window_picture(&plain);
            for _ in 0..rotation / 90 {
                picture = imageops::rotate90(&picture);
            }
            assert!(window_picture(&drawn) == picture, "{name} at {rotation}");
        }
    }
}

#[test]
fn turned_barcodes_are_read_back() {
    for (name, data) in [
        ("code128", "ABC-123"),
        ("qr", "سلام ABC-123"),
        ("ean13", "5901234123457"),
    ] {
        let (_, size, _) = makers().into_iter().find(|m| m.0 == name).unwrap();
        for rotation in [0, 90, 180, 270] {
            let area = seen_box(5.0, 0.0, size, rotation);
            let object = match name {
                "code128" => code128(area, data),
                "qr" => qr(area, data),
                _ => ean13(area, data),
            };
            let file = temp_dir(&format!("turned-{name}-{rotation}")).join("label.png");
            let picture = draw(with(object, "rotation", rotation)).expect(name);
            fs::write(&file, picture.to_png().unwrap()).unwrap();
            assert_eq!(zbar(&file), format!("{data}\n"), "{name} at {rotation}");
        }
    }
}

#[test]
fn the_label_is_every_object_bitmap_copied_to_its_place_in_any_order() {
    // All objects, some turned, some on top of each other.
    let objects: Vec<Value> = makers()
        .into_iter()
        .enumerate()
        .map(|(i, (_, size, make))| {
            let rotation = (i as u16 % 4) * 90;
            let (x, y) = (0.3 + 7.1 * i as f32, 0.7 + 9.9 * i as f32);
            let x = x.min(100.0 - size[0].max(size[1]));
            with(make(seen_box(x, y, size, rotation)), "rotation", rotation)
        })
        .collect();
    let (width, height) = (mm_to_dots(100.0), 1417); // 120 mm, rounded down
    let mut expected = vec![vec![false; width as usize]; height];
    for object in &objects {
        let left = mm_to_dots(object["x_mm"].as_f64().unwrap() as f32) as usize;
        let top = mm_to_dots(object["y_mm"].as_f64().unwrap() as f32) as usize;
        for (y, row) in dots(&draw_alone(object.clone()).unwrap())
            .iter()
            .enumerate()
        {
            for (x, &black) in row.iter().enumerate() {
                if black {
                    expected[top + y][left + x] = true;
                }
            }
        }
    }

    let backwards: Vec<Value> = objects.iter().rev().cloned().collect();
    for (what, list) in [("in order", objects), ("backwards", backwards)] {
        let drawn = draw_json(&label_json(100.0, 120.0, &list)).unwrap();
        assert_same(&drawn, &expected, what);
    }
}

#[test]
fn a_dot_in_the_window_is_at_least_half_opaque_where_the_print_is_black() {
    for (name, size, make) in makers() {
        let bitmap = draw_alone(make(seen_box(0.0, 0.0, size, 90))).expect(name);
        let picture = window_picture(&bitmap);
        assert_eq!(
            (picture.width() as usize, picture.height() as usize),
            (bitmap.width, bitmap.height),
            "{name}"
        );
        for (x, y, pixel) in picture.enumerate_pixels() {
            let [red, green, blue, alpha] = pixel.0;
            assert_eq!([red, green, blue], [0, 0, 0], "{name}");
            let black = bitmap.is_black(x as usize, y as usize);
            assert_eq!(alpha >= 128, black, "{name} at {x}, {y}: opacity {alpha}");
        }
    }
}

#[test]
fn on_the_screen_curves_letters_and_pictures_have_grey_edges_but_bars_do_not() {
    let area = [0.0, 0.0, 40.0, 20.0];
    let picture = image(area, &l_shape(90, 60));
    let greys = |object: &Value| {
        window_picture(&draw_alone(object.clone()).unwrap())
            .pixels()
            .filter(|pixel| !matches!(pixel.0[3], 0 | 255))
            .count()
    };
    for object in [
        ellipse(area, 1.0),
        with(rectangle(area, 1.0), "corner_mm", 5.0),
        text(area, "Hi سلام", 24.0),
        picture.clone(),
    ] {
        assert!(greys(&object) > 0, "no smooth edge: {object}");
        // The print stays black and white.
        let print = draw(object).unwrap().to_png().unwrap();
        let print = image::load_from_memory(&print).unwrap().into_luma8();
        assert!(print.pixels().all(|pixel| matches!(pixel.0[0], 0 | 255)));
    }
    for object in [
        with(code128(area, "ABC-123"), "show_text", false),
        with(ean13(area, "5901234123457"), "show_text", false),
        qr(area, "ABC-123"),
        line(area),
        rectangle(area, 1.0),
        with(picture, "style", "dots"),
    ] {
        assert_eq!(greys(&object), 0, "{object}");
    }
}

#[test]
fn every_type_in_a_box_smaller_than_a_dot_is_drawn_or_an_error_never_a_crash() {
    for (name, _, make) in makers() {
        for rotation in [0, 90] {
            let object = with(make([1.0, 1.0, 0.01, 0.01]), "rotation", rotation);
            match draw_alone(object) {
                Ok(bitmap) => assert_eq!((bitmap.width, bitmap.height), (1, 1), "{name}"),
                Err(message) => assert!(!message.is_empty(), "{name}"),
            }
        }
    }
}

/// The dots flipped left to right, top to bottom, or both.
fn flipped(mut dots: Vec<Vec<bool>>, horizontal: bool, vertical: bool) -> Vec<Vec<bool>> {
    if horizontal {
        dots.iter_mut().for_each(|row| row.reverse());
    }
    if vertical {
        dots.reverse();
    }
    dots
}

fn flip(object: Value, horizontal: bool, vertical: bool) -> Value {
    let object = with(object, "flip_horizontal", horizontal);
    with(object, "flip_vertical", vertical)
}

#[test]
fn the_black_corner_of_a_picture_goes_where_the_flips_and_the_turn_take_it() {
    // Black only in the top left corner, in the shape of the box.
    let corner = png_of(120, 80, |x, y| if x < 40 && y < 30 { 0 } else { 255 });
    for (horizontal, vertical, rotation, black) in [
        (false, false, 0, "top left"),
        (true, false, 0, "top right"),
        (false, true, 0, "bottom left"),
        (true, true, 0, "bottom right"),
        // Flipped first, then turned clockwise.
        (false, false, 90, "top right"),
        (true, false, 90, "bottom right"),
        (false, true, 90, "top left"),
        (true, true, 90, "bottom left"),
    ] {
        let area = seen_box(10.0, 5.0, [30.0, 20.0], rotation);
        let object = with(image(area, &corner), "rotation", rotation);
        let drawn = draw_alone(flip(object, horizontal, vertical)).unwrap();
        let (right, bottom) = (drawn.width - 1, drawn.height - 1);
        let corners = [
            ("top left", drawn.is_black(0, 0)),
            ("top right", drawn.is_black(right, 0)),
            ("bottom left", drawn.is_black(0, bottom)),
            ("bottom right", drawn.is_black(right, bottom)),
        ];
        for (name, is_black) in corners {
            assert_eq!(
                is_black,
                name == black,
                "{name}, flips {horizontal} {vertical}, turned {rotation}"
            );
        }
    }
}

#[test]
fn a_flipped_object_is_exactly_the_flipped_plain_one_and_then_turned() {
    let codes = ["code128", "qr", "ean13", "barcode"];
    for (name, size, make) in makers() {
        if codes.contains(&name) {
            continue;
        }
        let plain = draw_alone(make(seen_box(10.0, 5.0, size, 0))).expect(name);
        for (horizontal, vertical) in [(true, false), (false, true), (true, true)] {
            for rotation in [0, 90, 180, 270] {
                let object = make(seen_box(10.0, 5.0, size, rotation));
                let object = with(object, "rotation", rotation);
                let drawn = draw_alone(flip(object, horizontal, vertical)).expect(name);
                let what = format!("{name} flipped {horizontal} {vertical} at {rotation}");
                let expected = flipped(dots(&plain), horizontal, vertical);
                assert_same(&drawn, &turned(expected, rotation / 90), &what);
                // The greys for the screen move with the dots.
                let mut picture = window_picture(&plain);
                if horizontal {
                    picture = imageops::flip_horizontal(&picture);
                }
                if vertical {
                    picture = imageops::flip_vertical(&picture);
                }
                for _ in 0..rotation / 90 {
                    picture = imageops::rotate90(&picture);
                }
                assert!(window_picture(&drawn) == picture, "{what}");
            }
        }
    }
}

#[test]
fn barcodes_and_qr_codes_are_never_flipped() {
    let codes = ["code128", "qr", "ean13", "barcode"];
    let mut checked = 0;
    for (name, size, make) in makers() {
        if !codes.contains(&name) {
            continue;
        }
        for rotation in [0, 90] {
            let object = make(seen_box(10.0, 5.0, size, rotation));
            let object = with(object, "rotation", rotation);
            let plain = draw_alone(object.clone()).expect(name);
            let drawn = draw_alone(flip(object, true, true)).expect(name);
            assert_same(&drawn, &dots(&plain), &format!("{name} at {rotation}"));
            assert!(
                window_picture(&drawn) == window_picture(&plain),
                "{name} at {rotation}"
            );
        }
        checked += 1;
    }
    assert_eq!(checked, codes.len());
}
