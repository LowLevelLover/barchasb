//! The objects that the window puts on the clipboard.

use barchasb::clipboard::read_objects;
use barchasb::label::Object;
use serde_json::{Value, json};

use crate::helpers::*;

/// The text on the clipboard for these objects.
fn copied(objects: &[Value]) -> String {
    json!({ "barchasb": 1, "objects": objects }).to_string()
}

#[test]
fn copied_objects_are_read_with_their_defaults() {
    let area = [1.0, 2.0, 30.0, 20.0];
    let words = json!({
        "type": "text", "x_mm": 1, "y_mm": 2, "width_mm": 30, "height_mm": 20,
        "text": "{price}", "size_pt": 12,
    });
    let cover = with(with(rectangle(area, 1.0), "white_inside", true), "group", 3);
    let objects: Vec<Object> = read_objects(&copied(&[words, cover])).unwrap().unwrap();
    let read = serde_json::to_value(objects).unwrap();
    assert_eq!(read[0]["type"], "text");
    assert_eq!(read[0]["text"], "{price}");
    assert_eq!(read[0]["weight"], 400);
    assert!(read[0]["font"].is_string(), "{read}");
    assert_eq!(read[1]["white_inside"], true);
    assert_eq!(read[1]["group"], 3);
    assert_eq!(read[1]["filled"], false);
    assert_eq!(read[1]["x_mm"], 1.0);
    // Nothing copied is still our clipboard text.
    assert!(read_objects(&copied(&[])).unwrap().unwrap().is_empty());
}

#[test]
fn other_texts_are_not_objects() {
    for text in [
        "",
        "hello",
        "12",
        "null",
        "[1]",
        "{}",
        r#"{"objects":[]}"#,
        r#"{"barchasb":2,"objects":[]}"#,
        r#"{"barchasb":"1","objects":[]}"#,
    ] {
        let read = read_objects(text).unwrap_or_else(|error| panic!("{text}: {error}"));
        assert!(read.is_none(), "{text}");
    }
}

#[test]
fn wrong_copied_objects_are_an_error() {
    let area = [1.0, 2.0, 30.0, 20.0];
    let error = |objects: &[Value]| read_objects(&copied(objects)).map(|_| ()).unwrap_err();
    let good = text(area, "a", 10.0);
    for wrong in [
        json!({ "type": "text" }),
        json!({ "type": "circle" }),
        json!(1),
        with(good.clone(), "colour", "red"),
        with(rectangle(area, 1.0), "line_mm", "thick"),
    ] {
        let message = error(&[good.clone(), wrong.clone()]);
        assert!(
            message.starts_with("The copied objects are not valid: "),
            "{wrong}: {message}"
        );
    }
    // Checked as in a label file, and named.
    let message = error(&[good.clone(), text(area, "a", 0.0)]);
    assert_eq!(message, "Object 2 (text) must have a size_pt above 0.");
    let message = error(&[rectangle([1.0, 2.0, 0.0, 20.0], 1.0)]);
    assert!(message.starts_with("Object 1 (rectangle) "), "{message}");
}
