//! The ready-made designs: each one opens, fits its label, and its codes are
//! read. And the small picture of a design.
//!
//! `designs::all`, `save` and `delete` work in the folders of the user, so they
//! are tested in the window, which has folders of its own.

use std::fs;
use std::path::{Path, PathBuf};

use barchasb::bitmap::{Bitmap, mm_to_dots};
use barchasb::columns::{Cell, Values, calculate};
use barchasb::dates::parse_day;
use barchasb::designs::{Design, open, picture};
use barchasb::fill::fill;
use barchasb::label::{Area, DEFAULT_FONT, Label, ListFile, Object};
use barchasb::list::Table;
use barchasb::painter::{Painter, Problem};

use crate::helpers::*;

const KINDS: [&str; 6] = [
    "price-tag",
    "shelf-label",
    "food",
    "address",
    "asset-tag",
    "box-label",
];
const LANGUAGES: [&str; 2] = ["en", "fa"];
/// Width and height of each kind, as the design says.
const SIZES: [(f32, f32); 6] = [
    (50.0, 30.0),
    (76.0, 31.0),
    (100.0, 60.0),
    (100.0, 50.0),
    (50.0, 25.0),
    (100.0, 100.0),
];
const FILES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/designs");

fn names() -> Vec<String> {
    KINDS
        .iter()
        .flat_map(|kind| LANGUAGES.map(|language| format!("{kind}.{language}")))
        .collect()
}

fn ready(name: &str) -> Label {
    let design = Design {
        name: name.to_string(),
        own: false,
    };
    open(&design).unwrap_or_else(|error| panic!("{name}: {error}"))
}

/// The values that a design has on 2026-12-25: there is one row and no list.
fn values_of(label: &Label) -> Values {
    let one_row = Table {
        names: Vec::new(),
        rows: vec![Vec::new()],
    };
    let day = parse_day("2026-12-25").unwrap();
    calculate(&one_row, &label.columns, day)
}

/// The objects as they are printed on 2026-12-25.
fn filled(label: &Label) -> Vec<Object> {
    let values = values_of(label);
    label
        .objects
        .iter()
        .map(|object| fill(object, &values.names, &values.rows[0], None).unwrap())
        .collect()
}

fn texts(label: &Label) -> Vec<String> {
    filled(label)
        .into_iter()
        .filter_map(|object| match object {
            Object::Text(text) => Some(text.text),
            _ => None,
        })
        .collect()
}

fn area(object: &Object) -> Area {
    match object {
        Object::Text(o) => o.area,
        Object::Code128(o) => o.area,
        Object::Qr(o) => o.area,
        Object::Ean13(o) => o.area,
        Object::Barcode(o) => o.area,
        Object::Rectangle(o) => o.area,
        Object::Ellipse(o) => o.area,
        Object::Line(o) => o.area,
        Object::Image(o) => o.area,
    }
}

fn painted(label: &Label) -> Bitmap {
    let values = values_of(label);
    with_fonts(|fonts| {
        let painter = Painter::new(label, fonts);
        painter
            .paint(&values.names, &values.rows[0], fonts)
            .unwrap()
    })
}

fn png_of(bitmap: &Bitmap, folder: &Path, name: &str) -> PathBuf {
    let file = folder.join(format!("{name}.png"));
    fs::write(&file, bitmap.to_png().unwrap()).unwrap();
    file
}

/// Persian and Arabic digits as the usual ones.
fn latin_digits(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '۰'..='۹' => char::from(b'0' + (c as u32 - '۰' as u32) as u8),
            _ => c,
        })
        .collect()
}

/// A text that does not fit its box is made smaller, which the painter only
/// says for a text with a value. So each text is handed to it as a value.
fn shrunk_texts(label: &Label) -> Vec<String> {
    let mut shrunk = Vec::new();
    for text in filled(label) {
        let Object::Text(mut text) = text else {
            continue;
        };
        let typed = std::mem::replace(&mut text.text, "{v}".to_string());
        let mut alone = label.clone();
        alone.list = Some(ListFile {
            file: "none.csv".to_string(),
            sheet: None,
        });
        alone.objects = vec![Object::Text(text)];
        let cell = Cell {
            plain: typed.clone(),
            shown: typed.clone(),
            error: None,
        };
        let problems = with_fonts(|fonts| {
            let painter = Painter::new(&alone, fonts);
            painter.check(&["v".to_string()], &[cell], fonts)
        });
        if problems
            .iter()
            .any(|problem| !matches!(problem, Problem::Overlaps { .. }))
        {
            shrunk.push(typed);
        }
    }
    shrunk
}

/// C1. The pictures stay in `target/tmp/designs-pictures`, for people to look at.
#[test]
fn every_ready_made_design_opens_and_fits_its_label() {
    let pictures = temp_dir("designs-pictures");
    let mut wrong = Vec::new();
    for name in names() {
        let label = ready(&name);
        assert!(label.list.is_none(), "{name} has a list");
        assert_eq!(label.gap_mm, 2.0, "{name}");
        assert_eq!(label.rotation, 0, "{name}");
        for object in &label.objects {
            let fonts = match object {
                Object::Text(text) => vec![&text.font],
                Object::Code128(code) => vec![&code.value.value_font],
                Object::Ean13(code) => vec![&code.value.value_font],
                Object::Barcode(code) => vec![&code.value.value_font],
                Object::Image(_) => panic!("{name} has a picture"),
                _ => vec![],
            };
            for font in fonts {
                assert_eq!(font, DEFAULT_FONT, "{name}");
            }
            assert!(!area(object).not_printed, "{name}");
        }

        let values = values_of(&label);
        let problems = with_fonts(|fonts| {
            let painter = Painter::new(&label, fonts);
            painter.check(&values.names, &values.rows[0], fonts)
        });
        assert_eq!(problems, [], "{name}");
        let bitmap = painted(&label);
        png_of(&bitmap, &pictures, &name);

        let small = shrunk_texts(&label);
        if !small.is_empty() {
            wrong.push(format!("{name}: these texts are made smaller: {small:?}"));
        }
        // At least 1.5 mm stay free at the edge (one dot for rounding).
        let ink = ink(&bitmap).unwrap_or_else(|| panic!("{name} is empty"));
        let edge = mm_to_dots(1.5) - 1;
        let free = [
            ink.left,
            ink.top,
            bitmap.width as i32 - 1 - ink.right,
            bitmap.height as i32 - 1 - ink.bottom,
        ];
        if free.iter().any(|&dots| dots < edge) {
            wrong.push(format!(
                "{name}: less than 1.5 mm at an edge: left, top, right, bottom = {free:?} dots"
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// C2.
#[test]
fn the_codes_of_the_designs_are_read() {
    let folder = temp_dir("designs-codes");
    for language in LANGUAGES {
        let name = format!("shelf-label.{language}");
        let label = ready(&name);
        let [ean] = &label
            .objects
            .iter()
            .filter_map(|object| match object {
                Object::Ean13(ean) => Some(ean),
                _ => None,
            })
            .collect::<Vec<_>>()[..]
        else {
            panic!("{name} needs one EAN-13");
        };
        assert!(ean.data.starts_with("200"), "{name}: {}", ean.data);
        assert!(ean.area.width_mm >= 31.0, "{name}: {}", ean.area.width_mm);
        let read = zbar(&png_of(&painted(&label), &folder, &name));
        let read = read.trim();
        assert_eq!(read.len(), 13, "{name}: {read}");
        assert!(read.starts_with(&ean.data), "{name}: {read}");

        let name = format!("asset-tag.{language}");
        let label = ready(&name);
        let [qr] = &label
            .objects
            .iter()
            .filter_map(|object| match object {
                Object::Qr(qr) => Some(qr),
                _ => None,
            })
            .collect::<Vec<_>>()[..]
        else {
            panic!("{name} needs one QR code");
        };
        let read = zbar(&png_of(&painted(&label), &folder, &name));
        assert_eq!(read.trim_end_matches('\n'), qr.data, "{name}");
        let shown = latin_digits(&texts(&label).join("\n"));
        assert!(
            shown.contains(&latin_digits(&qr.data)),
            "{name}: the code holds {:?}, which is not on the label: {shown:?}",
            qr.data
        );
    }
}

/// C3.
#[test]
fn each_design_is_there_in_both_languages_with_one_size() {
    let mut files: Vec<String> = fs::read_dir(FILES)
        .unwrap()
        .map(|file| file.unwrap().file_name().into_string().unwrap())
        .collect();
    files.sort();
    let mut expected: Vec<String> = names().iter().map(|name| format!("{name}.json")).collect();
    expected.sort();
    assert_eq!(files, expected);

    for (kind, (width, height)) in KINDS.into_iter().zip(SIZES) {
        for language in LANGUAGES {
            let name = format!("{kind}.{language}");
            let label = ready(&name);
            assert_eq!((label.width_mm, label.height_mm), (width, height), "{name}");
            // What is built into the program is the file of this name.
            let file = fs::read_to_string(Path::new(FILES).join(format!("{name}.json"))).unwrap();
            assert_eq!(
                label.to_json().unwrap(),
                Label::from_json(&file).unwrap().to_json().unwrap(),
                "{name}"
            );
        }
    }
    let unknown = Design {
        name: "price-tag".to_string(),
        own: false,
    };
    assert_eq!(
        open(&unknown).map(|_| ()),
        Err("There is no design with this name.".to_string())
    );
}

/// C4. 2026-12-25 is 4 Dey 1405; six months later it is 4 Tir 1406.
#[test]
fn the_food_designs_show_today_and_six_months_later() {
    for (name, made, best_before) in [
        ("food.fa", "۱۴۰۵/۱۰/۰۴", "۱۴۰۶/۰۴/۰۴"),
        ("food.en", "2026-12-25", "2027-06-25"),
    ] {
        let shown = texts(&ready(name));
        for date in [made, best_before] {
            assert_eq!(
                shown.iter().filter(|text| text.contains(date)).count(),
                1,
                "{name}: {date} in {shown:?}"
            );
        }
    }
}

/// C5.
#[test]
fn the_picture_of_a_design_is_small_but_not_too_small() {
    let day = parse_day("2026-12-25").unwrap();
    for name in names() {
        let label = ready(&name);
        let small = with_fonts(|fonts| picture(&label, day, 200, fonts)).unwrap();
        let longer = small.width.max(small.height);
        assert!((200..=400).contains(&longer), "{name}: {longer} dots");
        // The shape of the label stays.
        let shape = small.width as f32 / small.height as f32;
        let wanted = label.width_mm / label.height_mm;
        assert!((shape - wanted).abs() < 0.03, "{name}: {shape} {wanted}");
        assert!(ink(&small).is_some(), "{name} is empty");
    }
    // The biggest label there is still gives a small picture.
    let long = Label::from_json(&label_json(108.0, 2286.0, &[])).unwrap();
    let small = with_fonts(|fonts| picture(&long, day, 200, fonts)).unwrap();
    assert!((200..=400).contains(&small.height), "{}", small.height);
}

/// C5.
#[test]
fn a_design_with_a_list_has_a_picture_without_what_needs_the_list() {
    let day = parse_day("2026-12-25").unwrap();
    let title = text([5.0, 5.0, 90.0, 12.0], "Saffron", 20.0);
    let barcode = ean13([5.0, 25.0, 50.0, 25.0], "{barcode}");
    let from_list = with(image([60.0, 25.0, 30.0, 25.0], b""), "file", "{photo}");
    let with_list = |objects: &[serde_json::Value]| {
        let json = serde_json::from_str(&label_json(100.0, 60.0, objects)).unwrap();
        let list = serde_json::json!({ "file": "/no/such/list.csv" });
        Label::from_json(&with(json, "list", list).to_string()).unwrap()
    };
    let drawn = |label: &Label| {
        dots(&with_fonts(|fonts| picture(label, day, 200, fonts)).expect("no picture"))
    };
    let both = drawn(&with_list(&[title.clone(), barcode.clone()]));
    let with_image = drawn(&with_list(&[title.clone(), from_list]));
    let title_alone = drawn(&with_list(std::slice::from_ref(&title)));
    assert!(both.concat().contains(&true));
    assert!(both == title_alone, "the barcode is not left out");
    assert!(with_image == title_alone, "the image is not left out");
}
