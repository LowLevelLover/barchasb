//! An image that takes its picture from the list: another one for every row.

use std::fs;
use std::path::Path;

use barchasb::bitmap::Bitmap;
use barchasb::columns::{Values, calculate};
use barchasb::dates::parse_day;
use barchasb::file::{read_label, write_label};
use barchasb::label::Label;
use barchasb::painter::{Painter, Problem};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

use crate::helpers::*;
use crate::picture::{l_shape, png_of};

const AREA: Box4 = [10.0, 10.0, 40.0, 30.0];
const NOT_A_PICTURE: &str = "has a picture that is not a PNG, JPEG, BMP, GIF, WebP or SVG file.";
const NOT_FOUND: &str = "No such file or directory (os error 2)";

/// An image that takes its picture from the files that `file` names.
fn from_list(file: &str) -> Value {
    with(image(AREA, b""), "file", file)
}

/// A label with a list in `folder`. The list file itself is not read here.
fn list_label(folder: &Path, objects: &[Value]) -> Label {
    let mut json: Value = serde_json::from_str(&label_json(100.0, 60.0, objects)).unwrap();
    json["list"] = json!({ "file": folder.join("list.csv") });
    Label::from_json(&json.to_string()).unwrap()
}

/// The values of a list with one column, as the app calculates them.
fn values(name: &str, column: Value, cells: &[&str]) -> Values {
    let rows: Vec<[&str; 1]> = cells.iter().map(|&cell| [cell]).collect();
    let rows: Vec<&[&str]> = rows.iter().map(|row| row.as_slice()).collect();
    let columns = serde_json::from_value(json!({ name: column })).unwrap();
    let day = parse_day("2026-12-28").unwrap();
    calculate(&table(&[name], &rows), &columns, day)
}

/// What is wrong with each row, and each row as it is printed.
fn rows(label: &Label, values: &Values) -> Vec<(Vec<Problem>, Result<Bitmap, String>)> {
    with_fonts(|fonts| {
        let painter = Painter::new(label, fonts);
        let rows = values.rows.iter().map(|cells| {
            let problems = painter.check(&values.names, cells, fonts);
            (problems, painter.paint(&values.names, cells, fonts))
        });
        rows.collect()
    })
}

/// The label with the picture in it, at the same place.
fn with_inside(file: &[u8]) -> Vec<Vec<bool>> {
    dots(&draw(image(AREA, file)).unwrap())
}

fn broken(message: impl Into<String>) -> Vec<Problem> {
    vec![Problem::Broken {
        object: 0,
        message: message.into(),
    }]
}

fn missing(path: &Path) -> String {
    format!(
        "needs the picture {}, which cannot be read: {NOT_FOUND}",
        path.display()
    )
}

#[test]
fn each_row_has_its_picture_and_a_wrong_one_is_said() {
    let folder = temp_dir("row-pictures");
    let picture = l_shape(40, 30);
    fs::write(folder.join("a.png"), &picture).unwrap();
    fs::write(folder.join("b.png"), "this is only text").unwrap();
    fs::write(folder.join("c.png"), "").unwrap();
    let label = list_label(&folder, &[from_list("{photo}")]);
    let cells = ["a.png", "", "missing.png", "b.png", "c.png"];
    let found = rows(&label, &values("photo", json!({}), &cells));

    assert_eq!(found[0].0, []);
    assert_same(
        found[0].1.as_ref().unwrap(),
        &with_inside(&picture),
        "a.png",
    );
    let empty = Problem::Empty {
        object: 0,
        column: "photo".into(),
    };
    assert_eq!(found[1].0, [empty]);
    assert_eq!(black_share(found[1].1.as_ref().unwrap()), 0.0);
    let messages = [
        missing(&folder.join("missing.png")),
        NOT_A_PICTURE.to_string(),
        NOT_A_PICTURE.to_string(),
    ];
    for (row, message) in (2..).zip(messages) {
        assert_eq!(found[row].0, broken(message.clone()), "row {}", row + 1);
        assert_eq!(
            found[row].1.as_ref().map(|_| ()).unwrap_err(),
            &format!("Object 1 (image) {message}")
        );
    }
}

#[test]
fn a_folder_or_a_locked_file_is_a_clear_error() {
    let folder = temp_dir("row-pictures-locked");
    fs::create_dir(folder.join("a-folder.png")).unwrap();
    let locked = folder.join("locked.png");
    fs::write(&locked, l_shape(4, 4)).unwrap();
    let permissions = std::os::unix::fs::PermissionsExt::from_mode(0o000);
    fs::set_permissions(&locked, permissions).unwrap();
    // As root every file can be read, and then there is nothing to see.
    let can_be_read = fs::read(&locked).is_ok();

    let label = list_label(&folder, &[from_list("{photo}")]);
    let found = rows(
        &label,
        &values("photo", json!({}), &["a-folder.png", "locked.png"]),
    );
    let message = |row: usize| found[row].1.as_ref().map(|_| ()).unwrap_err().clone();
    assert!(
        message(0).contains("a-folder.png, which cannot be read: "),
        "{}",
        message(0)
    );
    if !can_be_read {
        assert!(message(1).contains("locked.png, which cannot be read: Permission denied"));
    }
}

#[test]
fn the_files_are_found_from_the_folder_of_the_list() {
    let folder = temp_dir("row-pictures-folder");
    fs::create_dir(folder.join("pictures")).unwrap();
    let picture = l_shape(40, 30);
    let persian = "پسته ۵۰۰";
    for name in [
        "pictures/7.png".to_string(),
        format!("pictures/{persian}.png"),
    ] {
        fs::write(folder.join(name), &picture).unwrap();
    }
    let label = list_label(&folder, &[from_list("pictures/{code}.png")]);
    let found = rows(
        &label,
        &values("code", json!({}), &["7", "  7 \t", persian]),
    );
    for (row, (problems, painted)) in found.iter().enumerate() {
        assert_eq!(problems, &[], "row {}", row + 1);
        assert_same(painted.as_ref().unwrap(), &with_inside(&picture), "found");
    }

    // A full path does not start at the folder.
    let full = folder.join("pictures/7.png");
    let label = list_label(Path::new("/nowhere"), &[from_list("{photo}")]);
    let cell = format!(" {} ", full.display());
    let found = rows(&label, &values("photo", json!({}), &[&cell]));
    assert_eq!(found[0].0, []);

    // This file is beside the program, but not beside the list.
    let beside_the_program = "app/icons/128x128.png";
    assert!(Path::new(beside_the_program).exists());
    let label = list_label(&folder, &[from_list("{photo}")]);
    let found = rows(&label, &values("photo", json!({}), &[beside_the_program]));
    assert_eq!(
        found[0].0,
        broken(missing(&folder.join(beside_the_program)))
    );
}

#[test]
fn the_plain_value_names_the_file_and_an_empty_one_names_none() {
    let folder = temp_dir("row-pictures-digits");
    fs::create_dir(folder.join("pictures")).unwrap();
    let (western, eastern) = (l_shape(40, 30), png_of(40, 30, |_, _| 0));
    fs::write(folder.join("pictures/12.jpg"), &western).unwrap();
    fs::write(folder.join("pictures/۱۲.jpg"), &eastern).unwrap();
    // A file that an empty code would name.
    fs::write(folder.join("pictures/.jpg"), &eastern).unwrap();
    let label = list_label(&folder, &[from_list("pictures/{code}.jpg")]);
    let digits = json!({ "persian_digits": true });
    let values = values("code", digits, &["12", "", "   "]);
    assert_eq!(values.rows[0][0].shown, "۱۲");
    let found = rows(&label, &values);

    assert_eq!(found[0].0, []);
    assert_same(
        found[0].1.as_ref().unwrap(),
        &with_inside(&western),
        "12.jpg",
    );
    for row in [1, 2] {
        let empty = Problem::Empty {
            object: 0,
            column: "code".into(),
        };
        assert_eq!(found[row].0, [empty], "row {}", row + 1);
        assert_eq!(black_share(found[row].1.as_ref().unwrap()), 0.0);
    }
}

#[test]
fn a_file_without_a_name_is_on_the_label_of_every_row() {
    let folder = temp_dir("row-pictures-logo");
    let picture = l_shape(40, 30);
    fs::write(folder.join("logo.png"), &picture).unwrap();
    let label = list_label(&folder, &[from_list("logo.png")]);
    for (problems, painted) in rows(&label, &values("name", json!({}), &["a", "b", ""])) {
        assert_eq!(problems, []);
        assert_same(&painted.unwrap(), &with_inside(&picture), "logo");
    }
}

#[test]
fn a_picture_from_the_list_needs_a_list_a_column_and_a_file() {
    let folder = temp_dir("row-pictures-needs");
    for file in ["logo.png", "{photo}"] {
        assert_eq!(
            draw(from_list(file)).map(|_| ()).unwrap_err(),
            "Object 1 (image) needs a row of a list for its picture.",
            "{file}"
        );
    }
    let nothing = "Object 1 (image) has no picture.";
    for object in [image(AREA, b""), from_list("")] {
        assert_eq!(draw(object.clone()).map(|_| ()).unwrap_err(), nothing);
        let found = rows(
            &list_label(&folder, &[object]),
            &values("photo", json!({}), &["a.png"]),
        );
        assert_eq!(found[0].0, broken("has no picture."));
    }
    let found = rows(
        &list_label(&folder, &[from_list("{nope}")]),
        &values("photo", json!({}), &["a.png"]),
    );
    assert_eq!(
        found[0].0,
        broken("needs the column \"nope\", which the list does not have.")
    );
}

#[test]
fn a_label_keeps_the_path_of_a_picture_and_an_old_one_does_not_change() {
    let old = Label::from_json(&label_json(100.0, 60.0, &[image(AREA, &l_shape(4, 4))])).unwrap();
    let written: Value = serde_json::from_str(&old.to_json().unwrap()).unwrap();
    assert!(written["objects"][0].get("file").is_none(), "{written}");

    let mut object = from_list("pictures/{code}.jpg");
    object.as_object_mut().unwrap().remove("data");
    let label = list_label(Path::new("/somewhere"), &[object]);
    let written: Value = serde_json::from_str(&label.to_json().unwrap()).unwrap();
    assert_eq!(written["objects"][0]["file"], "pictures/{code}.jpg");
    assert_eq!(written["objects"][0]["data"], "");
    for name in ["label.barchasb", "label.json"] {
        let bytes = write_label(&label, Path::new(name)).unwrap();
        let again = read_label(&bytes).unwrap();
        assert_eq!(again.to_json(), label.to_json(), "{name}");
    }
}

/// The row is not put into the label: a saved label holds no picture of a row.
#[test]
fn painting_a_row_leaves_the_label_as_it_was() {
    let folder = temp_dir("row-pictures-unchanged");
    fs::write(folder.join("a.png"), l_shape(4, 4)).unwrap();
    let label = list_label(&folder, &[from_list("{photo}")]);
    let before = label.to_json().unwrap();
    rows(&label, &values("photo", json!({}), &["a.png"]));
    assert_eq!(label.to_json().unwrap(), before);
    assert!(!before.contains(&STANDARD.encode(l_shape(4, 4))));
}
