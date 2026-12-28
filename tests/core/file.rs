//! Label files: `.barchasb` files and JSON files.

use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::Path;

use barchasb::file::{read_label, write_label};
use barchasb::label::Label;
use serde_json::{Value, json};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::helpers::*;

const NEW: &str = "label.barchasb";
const AREA: Box4 = [1.0, 1.0, 10.0, 10.0];

fn png() -> Vec<u8> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/app/icons/32x32.png");
    fs::read(path).unwrap()
}

fn jpeg() -> Vec<u8> {
    let mut file = Cursor::new(Vec::new());
    image::GrayImage::new(8, 8)
        .write_to(&mut file, image::ImageFormat::Jpeg)
        .unwrap();
    file.into_inner()
}

fn label(objects: &[Value]) -> Label {
    Label::from_json(&label_json(100.0, 60.0, objects)).unwrap()
}

fn write(label: &Label) -> Vec<u8> {
    write_label(label, Path::new(NEW)).unwrap()
}

/// The names and contents of the files inside, in their order.
fn parts(file: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut zip = ZipArchive::new(Cursor::new(file)).unwrap();
    (0..zip.len())
        .map(|index| {
            let mut part = zip.by_index(index).unwrap();
            let mut content = Vec::new();
            part.read_to_end(&mut content).unwrap();
            (part.name().unwrap().to_string(), content)
        })
        .collect()
}

fn zip(parts: &[(&str, &[u8])]) -> Vec<u8> {
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in parts {
        zip.start_file(*name, options).unwrap();
        zip.write_all(content).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn assert_refused(file: &[u8], message: &str) {
    let error = read_label(file).expect_err(message);
    assert!(error.contains(message), "{error}");
}

#[test]
fn the_examples_are_the_same_after_saving_and_opening() {
    for name in [
        "test-label",
        "all-objects",
        "products",
        "products-with-pictures",
    ] {
        let path = format!("{}/examples/{name}.json", env!("CARGO_MANIFEST_DIR"));
        let label = read_label(&fs::read(path).unwrap()).unwrap();
        let again = read_label(&write(&label)).unwrap();
        assert_eq!(again.to_json(), label.to_json(), "{name}");
    }
}

#[test]
fn pictures_are_files_of_their_own_and_kept_once() {
    let objects = [
        image(AREA, &png()),
        image(AREA, &jpeg()),
        text(AREA, "pictures/1.png", 5.0),
        image(AREA, &png()),
    ];
    let label = label(&objects);
    let file = write(&label);
    let parts = parts(&file);
    let names: Vec<&str> = parts.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        names,
        [
            "mimetype",
            "barchasb.json",
            "label.json",
            "pictures/1.png",
            "pictures/2.jpg"
        ]
    );
    assert_eq!(parts[1].1, br#"{"version":1}"#);
    assert_eq!((&parts[3].1, &parts[4].1), (&png(), &jpeg()));
    let inside: Value = serde_json::from_slice(&parts[2].1).unwrap();
    let data = |index: usize| inside["objects"][index]["data"].clone();
    assert_eq!(
        [data(0), data(1), data(3)],
        ["pictures/1.png", "pictures/2.jpg", "pictures/1.png"].map(|name| json!(name))
    );
    assert_eq!(read_label(&file).unwrap().to_json(), label.to_json());
}

#[test]
fn the_other_kinds_of_pictures_are_kept_as_they_are_too() {
    let of = |format| {
        let mut file = Cursor::new(Vec::new());
        image::RgbImage::new(8, 8)
            .write_to(&mut file, format)
            .unwrap();
        file.into_inner()
    };
    use image::ImageFormat::{Bmp, Gif, WebP};
    let pictures = [crate::svg::square_svg(), of(Bmp), of(Gif), of(WebP)];
    let label = label(&pictures.each_ref().map(|picture| image(AREA, picture)));
    let file = write(&label);
    let parts = parts(&file);
    let names: Vec<&str> = parts[3..].iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        names,
        [
            "pictures/1.svg",
            "pictures/2.bmp",
            "pictures/3.gif",
            "pictures/4.webp"
        ]
    );
    let kept: Vec<&Vec<u8>> = parts[3..].iter().map(|(_, content)| content).collect();
    assert_eq!(kept, pictures.iter().collect::<Vec<_>>());
    assert_eq!(read_label(&file).unwrap().to_json(), label.to_json());
}

#[test]
fn what_is_not_a_picture_stays_as_it_is() {
    let label = label(&[
        image(AREA, b""),
        image(AREA, b"any bytes"),
        with(image(AREA, b""), "data", "not base64!"),
    ]);
    let file = write(&label);
    assert_eq!(parts(&file).len(), 3);
    assert_eq!(read_label(&file).unwrap().to_json(), label.to_json());
}

/// `app/linux/barchasb.xml` looks for these bytes at this place.
#[test]
fn the_first_bytes_say_what_the_file_is() {
    let file = write(&label(&[]));
    assert!(file.starts_with(b"PK\x03\x04"));
    assert!(file[30..].starts_with(b"mimetypeapplication/x-barchasb"));
}

#[test]
fn the_name_decides_what_is_written_and_the_bytes_what_is_read() {
    let label = label(&[image(AREA, &png())]);
    let json = label.to_json().unwrap().into_bytes();
    for name in ["old.json", "/a.b/OLD.JSON"] {
        assert_eq!(write_label(&label, Path::new(name)).unwrap(), json);
    }
    for name in ["new.barchasb", "new", "new.json.barchasb"] {
        assert!(
            write_label(&label, Path::new(name))
                .unwrap()
                .starts_with(b"PK")
        );
    }
    assert_eq!(read_label(&json).unwrap().to_json(), label.to_json());
}

#[test]
fn a_file_of_a_newer_version_is_refused() {
    // The newer one may keep its label in another way.
    let newer = zip(&[("barchasb.json", br#"{"version":2,"more":true}"#)]);
    assert_refused(&newer, "newer Barchasb");
}

#[test]
fn broken_files_are_refused() {
    let version: (&str, &[u8]) = ("barchasb.json", br#"{"version":1}"#);
    let missing = label_json(
        100.0,
        60.0,
        &[with(image(AREA, b""), "data", "pictures/1.png")],
    );
    let wide = label_json(500.0, 60.0, &[]);
    assert_refused(b"\xff\xd8\xff\xe0", "not a file of Barchasb");
    assert_refused(b"PK", "not valid");
    assert_refused(&zip(&[("word/document.xml", b"")]), "barchasb.json");
    assert_refused(&zip(&[version]), "label.json");
    assert_refused(
        &zip(&[version, ("label.json", missing.as_bytes())]),
        "pictures/1.png",
    );
    assert_refused(&zip(&[version, ("label.json", wide.as_bytes())]), "width");

    let good = write(&label(&[image(AREA, &png())]));
    for end in (0..good.len()).step_by(97) {
        assert!(read_label(&good[..end]).is_err(), "cut at {end}");
    }
}

#[test]
fn a_small_file_cannot_fill_the_memory() {
    let zeros = vec![0; 513 * 1024 * 1024];
    let bomb = zip(&[("barchasb.json", &zeros)]);
    assert!(bomb.len() < 1024 * 1024);
    assert_refused(&bomb, "too big");
}
