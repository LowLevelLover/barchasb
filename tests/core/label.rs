//! Reading the JSON file and the size of the picture.

use barchasb::bitmap::mm_to_dots;
use barchasb::label::{DotSize, ImageStyle, Label, Object, ValuePlace, VerticalAlign};
use serde_json::{Value, json};

use crate::helpers::*;

fn error_of(json: &str) -> String {
    match Label::from_json(json) {
        Ok(_) => panic!("accepted a wrong label: {json}"),
        Err(message) => {
            assert!(!message.trim().is_empty(), "empty error for {json}");
            message
        }
    }
}

#[test]
fn fields_that_are_not_set_get_their_defaults() {
    let area = [0.0, 0.0, 50.0, 20.0];
    let json = label_json(100.0, 60.0, &[text(area, "a", 10.0), code128(area, "a")]);
    let label = Label::from_json(&json).unwrap();

    let [Object::Text(text), Object::Code128(barcode)] = &label.objects[..] else {
        panic!("expected a text and a barcode");
    };
    assert_eq!(text.font, "Dastkhat");
    assert_eq!(text.weight, 400);
    assert!(text.align.is_none());
    assert!(matches!(text.vertical_align, VerticalAlign::Middle));
    assert!(barcode.value.show_text);
    assert_eq!(barcode.value.value_font, "Dastkhat");
    assert_eq!(barcode.value.value_size_pt, 7.0);
    assert_eq!(barcode.value.value_place, ValuePlace::Below);

    let json = label_json(100.0, 60.0, &[image(area, b"any bytes")]);
    let label = Label::from_json(&json).unwrap();
    let [Object::Image(image)] = &label.objects[..] else {
        panic!("expected a picture");
    };
    assert_eq!(image.style, ImageStyle::Sharp);
    assert_eq!((image.lightness, image.detail), (0, 50));
    assert_eq!(image.dot_size, DotSize::Small);
}

#[test]
fn label_sizes_up_to_the_printer_limits_are_accepted() {
    for (width, height) in [(108.0, 2286.0), (108.0, 60.0), (10.0, 2286.0), (0.5, 0.5)] {
        if let Err(message) = Label::from_json(&label_json(width, height, &[])) {
            panic!("{width} x {height} mm was refused: {message}");
        }
    }
}

#[test]
fn wrong_label_sizes_are_errors() {
    for (width, height) in [
        (0.0, 60.0),
        (100.0, 0.0),
        (-1.0, 60.0),
        (100.0, -1.0),
        (108.1, 60.0),
        (100.0, 2286.1),
    ] {
        error_of(&label_json(width, height, &[]));
    }
    error_of(r#"{"width_mm": 100, "height_mm": 60, "gap_mm": -1, "objects": []}"#);
}

#[test]
fn turned_by_a_quarter_the_printer_limits_change_places() {
    for rotation in [90, 270] {
        let wide = line([0.0, 0.0, 1000.0, 100.0]);
        let json = turned_label_json(2286.0, 108.0, rotation, &[wide]);
        Label::from_json(&json).unwrap();
        let too_high = error_of(&turned_label_json(60.0, 108.1, rotation, &[]));
        assert!(too_high.contains("height"), "{too_high}");
        let too_wide = error_of(&turned_label_json(2286.1, 60.0, rotation, &[]));
        assert!(too_wide.contains("width"), "{too_wide}");
    }
    for rotation in [0, 180] {
        Label::from_json(&turned_label_json(108.0, 2286.0, rotation, &[])).unwrap();
        error_of(&turned_label_json(108.1, 60.0, rotation, &[]));
    }
}

#[test]
fn a_wrong_label_rotation_is_a_clear_error() {
    for rotation in [1, 45, 360, 450, -90] {
        let message = error_of(&turned_label_json(100.0, 60.0, rotation, &[]));
        assert_eq!(message, "The label rotation must be 0, 90, 180 or 270.");
    }
    for rotation in [json!("90"), json!(90.5), json!(null), json!(1e30)] {
        error_of(&turned_label_json(100.0, 60.0, rotation, &[]));
    }
}

#[test]
fn a_wrong_object_is_an_error_that_names_it() {
    let good = text([0.0, 0.0, 10.0, 10.0], "a", 10.0);
    for area in [
        [0.0, 0.0, 0.0, 10.0],
        [0.0, 0.0, 10.0, 0.0],
        [0.0, 0.0, -5.0, 10.0],
        [0.0, 0.0, 10.0, -5.0],
        [-1.0, 0.0, 10.0, 10.0],
        [0.0, -1.0, 10.0, 10.0],
        [90.1, 0.0, 10.0, 10.0],
        [0.0, 50.1, 10.0, 10.0],
        [200.0, 200.0, 10.0, 10.0],
    ] {
        let message = error_of(&label_json(100.0, 60.0, &[good.clone(), qr(area, "a")]));
        assert!(
            message.contains('2') && message.to_lowercase().contains("qr"),
            "the error for {area:?} does not name object 2 (qr): {message}"
        );
    }
}

#[test]
fn an_object_that_touches_the_edges_is_accepted() {
    for area in [[0.0, 0.0, 100.0, 60.0], [33.3, 10.1, 66.7, 49.9]] {
        Label::from_json(&label_json(100.0, 60.0, &[qr(area, "a")])).unwrap();
    }
}

#[test]
fn unknown_missing_and_wrong_fields_are_errors() {
    let area = [0.0, 0.0, 10.0, 10.0];
    let one = |object: Value| label_json(100.0, 60.0, &[object]);
    let mut no_data = qr(area, "a");
    no_data.as_object_mut().unwrap().remove("data");

    for json in [
        String::new(),
        "not json".to_string(),
        "{".to_string(),
        "[]".to_string(),
        "{}".to_string(),
        json!({"width_mm": 100, "height_mm": 60, "gap_mm": 2}).to_string(),
        json!({"width_mm": "wide", "height_mm": 60, "gap_mm": 2, "objects": []}).to_string(),
        json!({"width_mm": 100, "height_mm": 60, "gap_mm": 2, "objects": [], "colour": 1})
            .to_string(),
        one(no_data),
        one(with(qr(area, "a"), "type", "ean8")),
        one(with(qr(area, "a"), "colour", "red")),
        one(with(text(area, "a", 10.0), "algin", "left")),
        one(with(text(area, "a", 10.0), "align", "middle")),
        one(with(text(area, "a", 10.0), "vertical_align", "center")),
        one(with(text(area, "a", 10.0), "weight", "bold")),
    ] {
        error_of(&json);
    }
}

#[test]
fn mm_become_dots_at_300_per_inch() {
    assert_eq!(mm_to_dots(0.0), 0);
    assert_eq!(mm_to_dots(25.4), 300);
    assert_eq!(mm_to_dots(60.0), 709); // 708.66 is rounded up
    assert_eq!(mm_to_dots(100.0), 1181); // 1181.1 is rounded down
}

#[test]
fn the_picture_size_is_the_label_size_rounded_down() {
    for ((width_mm, height_mm), dots) in [
        ((100.0, 60.0), (1181, 708)),
        // Whole inches must not lose a dot to rounding errors.
        ((25.4, 50.8), (300, 600)),
        ((101.6, 127.0), (1200, 1500)),
        ((12.7, 76.2), (150, 900)),
    ] {
        let bitmap = draw_json(&label_json(width_mm, height_mm, &[])).unwrap();
        assert_eq!(
            (bitmap.width, bitmap.height),
            dots,
            "{width_mm} x {height_mm} mm"
        );
        assert!(ink(&bitmap).is_none(), "an empty label must be white");
    }
}

#[test]
fn an_error_while_drawing_starts_with_the_object_and_does_not_quote_it() {
    let area = [0.0, 0.0, 30.0, 20.0];
    let secret = "PRIVATE ".repeat(20);
    let good = text(area, "a", 10.0);
    for (wrong, start) in [
        (qr([0.0, 0.0, 5.0, 5.0], &secret), "Object 2 (qr) "),
        (code128(area, &secret), "Object 2 (code128) "),
        (code128(area, "PRIVATE سلام"), "Object 2 (code128) "),
        (
            text([0.0, 0.0, 10.0, 5.0], &secret, 10.0),
            "Object 2 (text) ",
        ),
        (
            with(good.clone(), "font", "No Such Font"),
            "Object 2 (text) ",
        ),
    ] {
        let message = draw_json(&label_json(100.0, 60.0, &[good.clone(), wrong]))
            .map(|_| ())
            .unwrap_err();
        assert!(message.starts_with(start), "{message}");
        assert!(!message.contains("PRIVATE"), "{message}");
    }
}

/// A text with every setting of its look changed.
fn styled_text(area: Box4, wrap: &str, background: &str, line_spacing: f32) -> Value {
    let value = with(text(area, "a\nb", 10.0), "italic", true);
    let value = with(value, "underline", true);
    let value = with(value, "line_spacing", line_spacing);
    with(with(value, "wrap", wrap), "background", background)
}

/// A label with every type of object, and every field that is not the usual value.
fn full_label() -> String {
    let area = [0.5, 10.1, 33.3, 20.0];
    let text_box = with(text(area, "سلام\n\"25\"", 12.5), "align", "center");
    let objects = [
        with(with(text_box, "weight", 700), "vertical_align", "bottom"),
        with(code128(area, "ABC-123"), "show_text", false),
        with(qr(area, ""), "rotation", 90),
        with(ean13(area, "590123412345"), "show_text", false),
        with(with(rectangle(area, 0.3), "corner_mm", 2.5), "filled", true),
        with(with(ellipse(area, 0.7), "filled", true), "rotation", 180),
        with(line(area), "rotation", 270),
        with(
            with(image(area, b"any bytes"), "style", "dots"),
            "dot_size",
            "medium",
        ),
        with(image(area, b"any bytes"), "dot_size", "large"),
        with(
            with(image(area, b"any bytes"), "lightness", -35),
            "detail",
            0,
        ),
        with(image(area, b"any bytes"), "style", "smooth"),
        with(image(area, b"any bytes"), "lock_aspect", true),
        with(line(area), "group", 1),
        with(qr(area, "a"), "group", 1),
        with(
            with(code128(area, "1"), "value_font", "Dastkhat Bar"),
            "value_place",
            "above",
        ),
        with(barcode(area, "upc_e", "0123456"), "value_size_pt", 9.5),
        with(barcode(area, "codabar", "1"), "show_text", false),
        with(rectangle(area, 0.3), "white_inside", true),
        with(ellipse(area, 0.3), "white_inside", true),
        with(rectangle(area, 0.3), "locked", true),
        with(line(area), "not_printed", true),
        with(text(area, "a", 10.0), "flip_horizontal", true),
        with(text(area, "one two three", 10.0), "align", "justify"),
        with(image(area, b"any bytes"), "flip_vertical", true),
        styled_text(area, "letters", "black", 1.5),
        styled_text(area, "none", "white", 0.5),
        styled_text(area, "letters", "white", 3.0),
    ];
    turned_label_json(100.0, 60.0, 90, &objects)
}

/// Numbers as f32, so 2 and 2.0 and 10.1 compare equal.
fn as_f32(value: &Value) -> Value {
    match value {
        Value::Number(number) => json!(number.as_f64().unwrap() as f32),
        Value::Array(list) => list.iter().map(as_f32).collect(),
        Value::Object(map) => map
            .iter()
            .map(|(key, value)| (key.clone(), as_f32(value)))
            .collect::<serde_json::Map<_, _>>()
            .into(),
        other => other.clone(),
    }
}

#[test]
fn a_written_label_is_read_back_the_same() {
    let original = full_label();
    let written = Label::from_json(&original).unwrap().to_json().unwrap();
    let again = Label::from_json(&written).unwrap().to_json().unwrap();
    assert_eq!(written, again);
    assert!(written.contains('\n'), "not readable: {written}");
    assert!(!written.contains("null"), "{written}");
    assert!(
        written.contains("10.1") && !written.contains("10.100000"),
        "{written}"
    );

    // Every field of the original is there with the same value.
    let original = as_f32(&serde_json::from_str(&original).unwrap());
    let written = as_f32(&serde_json::from_str(&written).unwrap());
    let objects = original["objects"].as_array().unwrap();
    assert_eq!(written["objects"].as_array().unwrap().len(), objects.len());
    for (before, after) in objects.iter().zip(written["objects"].as_array().unwrap()) {
        for (field, value) in before.as_object().unwrap() {
            assert_eq!(&after[field], value, "{field} of {before}");
        }
    }
    for field in ["width_mm", "height_mm", "gap_mm", "rotation"] {
        assert_eq!(written[field], original[field]);
    }
}

#[test]
fn old_label_files_open_and_draw_the_same_after_writing() {
    let example = include_str!("../../examples/test-label.json");
    let written = Label::from_json(example).unwrap().to_json().unwrap();
    assert!(!written.contains("rotation"), "{written}");
    assert!(!written.contains("lock_aspect"), "{written}");
    assert!(!written.contains("group"), "{written}");
    for field in ["locked", "not_printed", "flip_horizontal", "flip_vertical"] {
        assert!(!written.contains(field), "{written}");
    }
    let before = draw_json(example).unwrap();
    assert_same(&draw_json(&written).unwrap(), &dots(&before), "rewritten");
}

#[test]
fn white_inside_is_written_only_when_it_is_set() {
    let area = [0.0, 0.0, 30.0, 20.0];
    for shape in [rectangle(area, 1.0), ellipse(area, 1.0)] {
        let written = |object: Value| {
            let json = label_json(100.0, 60.0, &[object]);
            let written = Label::from_json(&json).unwrap().to_json().unwrap();
            let written: Value = serde_json::from_str(&written).unwrap();
            written["objects"][0].get("white_inside").cloned()
        };
        assert_eq!(written(shape.clone()), None);
        assert_eq!(written(with(shape.clone(), "white_inside", false)), None);
        let set = with(shape.clone(), "white_inside", true);
        assert_eq!(written(set), Some(json!(true)));
    }
}

#[test]
fn lock_print_and_flips_are_written_only_when_they_are_set() {
    let area = [0.0, 0.0, 30.0, 20.0];
    let objects = [
        text(area, "a", 10.0),
        code128(area, "a"),
        qr(area, "a"),
        ean13(area, "5901234123457"),
        barcode(area, "code39", "A"),
        rectangle(area, 1.0),
        ellipse(area, 1.0),
        line(area),
        image(area, b"any bytes"),
    ];
    let rewritten = |object: Value| {
        let json = label_json(100.0, 60.0, &[object]);
        let written = Label::from_json(&json).unwrap().to_json().unwrap();
        serde_json::from_str::<Value>(&written).unwrap()["objects"][0].clone()
    };
    for object in objects {
        for field in ["locked", "not_printed", "flip_horizontal", "flip_vertical"] {
            let what = format!("{field} of {object}");
            assert_eq!(rewritten(object.clone()).get(field), None, "{what}");
            let off = with(object.clone(), field, false);
            assert_eq!(rewritten(off).get(field), None, "{what}");
            let on = rewritten(with(object.clone(), field, true));
            assert_eq!(on.get(field), Some(&json!(true)), "{what}");
            // And it is still there when the written file is read again.
            assert_eq!(rewritten(on).get(field), Some(&json!(true)), "{what}");
        }
    }
}

#[test]
fn rotation_is_0_90_180_or_270() {
    let area = [0.0, 0.0, 30.0, 30.0];
    for rotation in [0, 90, 180, 270] {
        let value = with(qr(area, "a"), "rotation", rotation);
        Label::from_json(&label_json(100.0, 60.0, &[value])).unwrap();
    }
    for rotation in [
        json!(1),
        json!(45),
        json!(91),
        json!(360),
        json!(450),
        json!(-90),
        json!(90.5),
        json!("90"),
        json!(1e30),
        json!(65626),
    ] {
        let value = with(qr(area, "a"), "rotation", rotation);
        error_of(&label_json(100.0, 60.0, &[value]));
    }
}

#[test]
fn wrong_and_huge_numbers_are_errors() {
    let area = [0.0, 0.0, 30.0, 20.0];
    let mut no_line = rectangle(area, 1.0);
    no_line.as_object_mut().unwrap().remove("line_mm");
    let wrong = [
        rectangle(area, 0.0),
        rectangle(area, -1.0),
        ellipse(area, 0.0),
        ellipse(area, -1.0),
        no_line,
        with(rectangle(area, 1.0), "corner_mm", -1.0),
        // 1e39 is too big for the number type: it becomes infinite.
        with(rectangle(area, 1.0), "line_mm", 1e39),
        with(rectangle(area, 1.0), "corner_mm", 1e39),
        with(ellipse(area, 1.0), "line_mm", 1e39),
        with(line(area), "width_mm", 1e39),
        with(line(area), "height_mm", 1e39),
        with(line(area), "x_mm", 1e39),
        with(line(area), "y_mm", -1e39),
        with(text(area, "a", 10.0), "size_pt", 1e39),
        with(line(area), "filled", true),
        with(line(area), "white_inside", true),
        with(rectangle(area, 1.0), "white_inside", "white"),
        with(qr(area, "a"), "white_inside", true),
        with(qr(area, "a"), "locked", "yes"),
        with(qr(area, "a"), "not_printed", 1),
        with(qr(area, "a"), "flip_horizontal", "left"),
        with(qr(area, "a"), "flip_vertical", 0),
        with(line(area), "line_mm", 1.0),
        with(ellipse(area, 1.0), "corner_mm", 1.0),
        with(image(area, b"x"), "style", "blurred"),
        with(image(area, b"x"), "lightness", -101),
        with(image(area, b"x"), "lightness", 101),
        with(image(area, b"x"), "detail", -1),
        with(image(area, b"x"), "detail", 101),
        with(image(area, b"x"), "dot_size", "huge"),
        with(qr(area, "a"), "filled", true),
        with(qr(area, "a"), "group", -1),
        with(qr(area, "a"), "group", 1.5),
        with(qr(area, "a"), "group", "a"),
    ];
    for object in wrong {
        error_of(&label_json(100.0, 60.0, &[object]));
    }
    for gap in ["1e39", "-0.5"] {
        error_of(&format!(
            r#"{{"width_mm": 100, "height_mm": 60, "gap_mm": {gap}, "objects": []}}"#
        ));
    }
}

#[test]
fn an_unfinished_label_can_be_read_and_written() {
    // Wrong content is an error when drawing, not when the file is read.
    let area = [0.0, 0.0, 30.0, 20.0];
    let json = label_json(
        100.0,
        60.0,
        &[qr(area, ""), ean13(area, "12"), image(area, b"broken")],
    );
    let label = Label::from_json(&json).unwrap();
    Label::from_json(&label.to_json().unwrap()).unwrap();
    assert!(draw_json(&json).is_err());
}

#[test]
fn the_list_and_the_columns_are_written_as_the_window_gave_them() {
    let columns = json!({
        "barcode": { "show": "barcode" },
        "expiry": { "show": "date", "formula": "months({today}, 6)" },
        "made": { "show": "date", "style": "persian_month" },
        "price": {
            "show": "number",
            "persian_digits": true,
            "thousands": true,
            "decimals": 0,
            "formula": "{price} * 1.1",
        },
    });
    for list in [
        json!({ "file": "products.csv" }),
        json!({ "file": "/home/a/p.xlsx", "sheet": "Sheet1" }),
    ] {
        let mut label: Value = serde_json::from_str(&label_json(100.0, 60.0, &[])).unwrap();
        label["list"] = list.clone();
        label["columns"] = columns.clone();
        let written = Label::from_json(&label.to_string())
            .unwrap()
            .to_json()
            .unwrap();
        let written: Value = serde_json::from_str(&written).unwrap();
        assert_eq!(written["list"], list);
        assert_eq!(written["columns"], columns);
    }
}

#[test]
fn a_label_without_a_list_is_written_without_the_new_fields() {
    let example = include_str!("../../examples/test-label.json");
    let written = Label::from_json(example).unwrap().to_json().unwrap();
    assert!(
        !written.contains("\"list\"") && !written.contains("\"columns\""),
        "{written}"
    );

    // Settings that are all at their defaults are not written either.
    let mut label: Value = serde_json::from_str(&label_json(100.0, 60.0, &[])).unwrap();
    label["columns"] = json!({ "a": {
        "show": "text", "persian_digits": false, "thousands": false,
        "style": "persian", "formula": "",
    } });
    let written = Label::from_json(&label.to_string())
        .unwrap()
        .to_json()
        .unwrap();
    let written: Value = serde_json::from_str(&written).unwrap();
    assert_eq!(written["columns"], json!({ "a": {} }));
}

#[test]
fn a_wrong_list_or_column_is_an_error() {
    let label = |field: &str, value: Value| {
        let mut label: Value = serde_json::from_str(&label_json(100.0, 60.0, &[])).unwrap();
        label[field] = value;
        label.to_string()
    };
    for columns in [
        json!({ "a": { "decimals": 7 } }),
        json!({ "a": { "decimals": -1 } }),
        json!({ "a": { "decimals": 1.5 } }),
        json!({ "a": { "show": "money" } }),
        json!({ "a": { "style": "hijri" } }),
        json!({ "a": { "formulas": "1" } }),
        json!({ "a": "number" }),
        json!([]),
    ] {
        error_of(&label("columns", columns));
    }
    for list in [
        json!({}),
        json!("a.csv"),
        json!({ "file": 1 }),
        json!({ "file": "a", "x": 1 }),
    ] {
        error_of(&label("list", list));
    }
}

#[test]
fn the_look_of_a_text_at_its_defaults_changes_nothing_and_is_not_written() {
    let plain = text(
        [5.0, 5.0, 60.0, 40.0],
        "قیمت ۲۵۰۰۰ تومان\nFresh roasted coffee beans from the mountains",
        16.0,
    );
    let spelled = with(plain.clone(), "italic", false);
    let spelled = with(spelled, "underline", false);
    let spelled = with(spelled, "line_spacing", 1);
    let spelled = with(with(spelled, "wrap", "words"), "background", "none");

    let before = draw(plain.clone()).unwrap();
    let after = draw(spelled.clone()).unwrap();
    assert_same(&after, &dots(&before), "defaults written out");
    assert_eq!(after.to_png().unwrap(), before.to_png().unwrap());
    assert_eq!(
        window_picture(&after).into_raw(),
        window_picture(&before).into_raw()
    );

    for object in [plain, spelled] {
        let json = label_json(100.0, 60.0, &[object]);
        let written = Label::from_json(&json).unwrap().to_json().unwrap();
        for field in ["italic", "underline", "line_spacing", "wrap", "background"] {
            assert!(!written.contains(field), "{field}: {written}");
        }
    }
}

#[test]
fn a_wrong_look_of_a_text_is_an_error() {
    let area = [0.0, 0.0, 30.0, 20.0];
    let one = |object: Value| label_json(100.0, 60.0, &[object]);
    for spacing in [0.5, 3.0] {
        let value = with(text(area, "a", 10.0), "line_spacing", spacing);
        Label::from_json(&one(value)).unwrap();
    }
    for spacing in [0.4, 3.1, 0.0, -1.0, 1e39] {
        let message = error_of(&one(with(text(area, "a", 10.0), "line_spacing", spacing)));
        assert!(
            message.contains("must have a line_spacing from 0.5 to 3."),
            "{spacing}: {message}"
        );
    }
    for (field, value) in [
        ("wrap", json!("word")),
        ("background", json!("grey")),
        ("italic", json!("yes")),
        ("underline", json!(1)),
        ("line_spacing", json!("2")),
    ] {
        error_of(&one(with(text(area, "a", 10.0), field, value)));
    }
    for field in ["italic", "underline"] {
        error_of(&one(with(rectangle(area, 1.0), field, true)));
    }
}
