//! Theme, language, zoom, keys, the clipboard, codes, groups, locks and pictures,
//! as far as they need no real pointer and no picture.

use std::time::{Duration, Instant};

use barchasb::label::{Kind, Object};
use barchasb_app::objects::ObjectType::{self, Code128, Ellipse, Image, Qr, Rectangle, Text};
use barchasb_app::texts::{ENGLISH, PERSIAN};
use nsh_engine::{Point, Points};
use nsh_testing::Headless;

use crate::common::repository;
use crate::helpers::*;

/// x and y of the one selected object.
fn position(app: &Headless) -> (String, String) {
    (
        value(app, &mm(words().settings.x)),
        value(app, &mm(words().settings.y)),
    )
}

/// A rectangle at 10, 10 with the cursor in no field.
fn rectangle() -> Headless {
    let mut app = start();
    add(&mut app, Rectangle);
    set_number(&mut app, &mm(words().settings.x), "10");
    set_number(&mut app, &mm(words().settings.y), "10");
    app
}

#[test]
fn the_theme_button_switches_light_and_dark() {
    let mut app = start_with(None, &[("language", "en"), ("theme", "light")]);
    let t = &words().top_bar;
    press(&mut app, t.dark_theme);
    app.wait_for_within(&format!("label:{}", t.light_theme), WAIT)
        .unwrap();
    press(&mut app, t.light_theme);
    app.wait_for_within(&format!("label:{}", t.dark_theme), WAIT)
        .unwrap();
    // The choice is remembered for the next start.
    drop(app);
    let mut app = start_with(None, &[("language", "en"), ("theme", "dark")]);
    app.wait_for_within(&format!("label:{}", t.light_theme), WAIT)
        .unwrap();
}

/// The number of the zoom in the top bar.
fn zoom(app: &Headless) -> i32 {
    let percent = app
        .screen()
        .texts()
        .iter()
        .find_map(|text| text.strip_suffix('%').and_then(|n| n.parse().ok()));
    percent.expect("the zoom is shown")
}

#[test]
fn zoom_buttons_make_the_label_bigger_and_smaller_and_fit_brings_it_back() {
    let mut app = start();
    let t = &words().top_bar;
    wait(&mut app, "the fitted size", |app| zoom(app) > 50);
    rest(&mut app, "the zoom", zoom);
    let fitted = zoom(&app);
    assert!(fitted > 50, "{fitted}");
    press(&mut app, t.zoom_in);
    let bigger = zoom(&app);
    assert!(
        (bigger as f32 - fitted as f32 * 1.25).abs() <= 1.0,
        "{fitted} {bigger}"
    );
    press(&mut app, t.fit);
    assert_eq!(zoom(&app), fitted);
    press(&mut app, t.zoom_out);
    let smaller = zoom(&app);
    assert!(
        (smaller as f32 - fitted as f32 / 1.25).abs() <= 1.0,
        "{fitted} {smaller}"
    );
    for _ in 0..25 {
        press(&mut app, t.zoom_in);
    }
    assert_eq!(zoom(&app), 2000);
    for _ in 0..30 {
        press(&mut app, t.zoom_out);
    }
    assert_eq!(zoom(&app), 10);
    // Also by the keys, from a field.
    press(&mut app, t.fit);
    add(&mut app, Text);
    for (keys, factor) in [("ctrl+plus", 1.25), ("ctrl+=", 1.5625), ("ctrl+-", 1.25)] {
        key(&mut app, keys);
        let got = zoom(&app) as f32;
        assert!(
            (got - fitted as f32 * factor).abs() <= 2.0,
            "{keys}: {got} of {fitted}"
        );
    }
    key(&mut app, "ctrl+0");
    assert_eq!(zoom(&app), fitted);
}

#[test]
fn the_font_list_can_be_searched() {
    let mut app = start();
    let s = &words().settings;
    add(&mut app, Text);
    let field = font_box(&mut app);
    app.type_text(&field, "no font is called so").unwrap();
    see(&mut app, s.no_font);
    app.back().unwrap();
    gone(&mut app, &format!("text:{}", s.no_font));
    shows_font(&mut app, "Dastkhat");
}

#[test]
fn a_picture_that_cannot_be_read_says_why_and_adds_nothing() {
    let mut app = start();
    let path = scratch().join("wrong.png");
    std::fs::write(&path, "this is no picture").unwrap();
    app.on_open_dialog(vec![path]).unwrap();
    add(&mut app, Image);
    app.wait_for_within(
        "text:/wrong.png has a picture that is not a PNG, JPEG, BMP, GIF, WebP or SVG file./",
        WAIT,
    )
    .unwrap();
    press_words(&mut app, words().files.ok);
    gone(&mut app, &format!("text:{}", words().files.problem));
    assert!(!marked(&app));
    app.on_open_dialog(vec![]).unwrap();
    let asked = app.screen().file_requests().len();
    add(&mut app, Image);
    wait(&mut app, "the file window", |app| {
        app.screen().file_requests().len() > asked
    });
    app.wait(Duration::from_millis(300)).unwrap();
    assert!(!marked(&app) && !app.shows(words().files.problem));
}

#[test]
fn a_picture_keeps_its_shape_and_can_be_replaced_and_made_of_dots() {
    let mut app = start();
    let s = &words().settings;
    app.on_open_dialog(vec![repository().join("app/icons/128x128.png")])
        .unwrap();
    add(&mut app, Image);
    app.wait_for_within(&format!("text:{}", s.replace_picture), WAIT)
        .unwrap();
    // 30 mm, in the middle of the 100 x 60 mm label.
    let place = [s.x, s.y, s.width, s.height].map(|name| value(&app, &mm(name)));
    assert_eq!(place, ["35", "15", "30", "30"]);
    press(&mut app, s.dots);
    app.on_open_dialog(vec![repository().join("app/icons/32x32.png")])
        .unwrap();
    press_words(&mut app, s.replace_picture);
    // A new picture is locked, so the height follows the width.
    set_number(&mut app, &mm(s.width), "20");
    assert_eq!(value(&app, &mm(s.height)), "20");
    let label = now(&mut app);
    let Object::Image(image) = &label.objects[0] else {
        panic!("{:?}", label.objects[0]);
    };
    assert_eq!(image.style, barchasb::label::ImageStyle::Dots);
    let small = std::fs::read(repository().join("app/icons/32x32.png")).unwrap();
    assert_eq!(
        image.data.len(),
        small.len().div_ceil(3) * 4,
        "the picture is the new one"
    );
}

/// A slider is held while its object goes away: what is done afterwards is its
/// own undo step again.
#[test]
fn a_slider_left_by_delete_or_escape_does_not_join_the_later_steps_into_one() {
    for (keys, left) in [
        ("delete", vec![Rectangle]),
        ("escape", vec![Image, Rectangle]),
    ] {
        let mut app = start();
        let s = &words().settings;
        app.on_open_dialog(vec![repository().join("app/icons/128x128.png")])
            .unwrap();
        add(&mut app, Image);
        app.wait_for_within(&format!("text:{}", s.replace_picture), WAIT)
            .unwrap();
        let slider = format!("label:{}", s.lightness);
        app.drag_and_hold(
            &slider,
            Point::new(Points(40.0), Points(0.0)),
            Default::default(),
        )
        .unwrap();
        key(&mut app, keys);
        app.drop_held().unwrap();
        add(&mut app, Rectangle);
        add(&mut app, Ellipse);
        let before = kinds(&now(&mut app));
        assert_eq!(before.last(), Some(&Ellipse), "{keys}: {before:?}");
        undo(&mut app);
        let label = now(&mut app);
        assert_eq!(kinds(&label), left, "{keys}");
        // The slider was really pulled before the key.
        if let Object::Image(image) = &label.objects[0] {
            assert_ne!(image.lightness, 0);
        }
    }
}

#[test]
fn image_offers_a_column_with_a_list_and_asks_for_a_file_without_one() {
    let mut app = start();
    app.on_open_dialog(vec![]).unwrap();
    add(&mut app, Image);
    wait(&mut app, "question for a picture", |app| {
        app.screen().file_requests().len() == 1
    });
    assert!(!app.shows(words().settings.from_list));

    let own = scratch();
    std::fs::write(own.join("list.csv"), "name,photo\np1,a.png\n").unwrap();
    std::fs::copy(repository().join("app/icons/32x32.png"), own.join("a.png")).unwrap();
    let file = own.join("label.json");
    std::fs::write(
        &file,
        r#"{"width_mm":100,"height_mm":60,"gap_mm":2,"list":{"file":"list.csv"},"objects":[]}"#,
    )
    .unwrap();
    let mut app = start_with(Some(&file), &[("language", "en")]);
    see(&mut app, "label.json");
    let s = &words().settings;
    add(&mut app, Image);
    see(&mut app, s.from_list);
    see(&mut app, s.one_picture);
    press_words(&mut app, s.from_list);
    see(&mut app, &(words().object_error)(Image, "has no picture."));
    assert_eq!(
        [value(&app, &mm(s.width)), value(&app, &mm(s.height))],
        ["20", "20"]
    );
    press(&mut app, &(words().insert.value)("photo"));
    assert_eq!(value(&app, s.picture_file), "{photo}");
    gone(
        &mut app,
        &format!("text:{}", (words().object_error)(Image, "has no picture.")),
    );
    let label = now(&mut app);
    let Object::Image(image) = &label.objects[0] else {
        panic!("{:?}", label.objects[0]);
    };
    assert_eq!((image.file.as_str(), image.data.as_ref()), ("{photo}", ""));
}

// --- The keys ---

#[test]
fn arrows_move_by_half_a_mm_with_shift_by_5_mm_and_stop_at_the_edge() {
    let mut app = rectangle();
    for keys in ["right", "down", "down"] {
        key(&mut app, keys);
    }
    assert_eq!(position(&app), ("10.5".into(), "11".into()));
    for keys in ["shift+right", "shift+down", "left", "up"] {
        key(&mut app, keys);
    }
    assert_eq!(position(&app), ("15".into(), "15.5".into()));
    for _ in 0..4 {
        key(&mut app, "shift+left");
    }
    assert_eq!(position(&app), ("0".into(), "15.5".into()));
}

#[test]
fn delete_and_backspace_remove_the_selected_objects_and_undo_brings_them_back() {
    for keys in ["delete", "backspace"] {
        let mut app = rectangle();
        add(&mut app, Qr);
        key(&mut app, "ctrl+a");
        key(&mut app, keys);
        assert!(now(&mut app).objects.is_empty(), "{keys}");
        key(&mut app, "ctrl+z");
        assert_eq!(now(&mut app).objects.len(), 2, "{keys}");
    }
}

#[test]
fn ctrl_d_duplicates_ctrl_a_selects_all_and_escape_none() {
    let mut app = rectangle();
    let s = &words().settings;
    key(&mut app, "ctrl+d");
    assert_eq!(position(&app), ("12".into(), "12".into()));
    key(&mut app, "ctrl+a");
    see(&mut app, &(s.several)(2));
    key(&mut app, "escape");
    see(&mut app, s.turn_label);
    // Without a selection these do nothing.
    for keys in ["delete", "ctrl+d", "right"] {
        key(&mut app, keys);
    }
    assert_eq!(now(&mut app).objects.len(), 2);
}

#[test]
fn ctrl_z_undoes_ctrl_shift_z_and_ctrl_y_redo() {
    let mut app = rectangle();
    key(&mut app, "right");
    key(&mut app, "ctrl+z");
    assert_eq!(position(&app).0, "10");
    key(&mut app, "ctrl+shift+z");
    assert_eq!(position(&app).0, "10.5");
    key(&mut app, "ctrl+z");
    key(&mut app, "ctrl+y");
    assert_eq!(position(&app).0, "10.5");
}

#[test]
fn everything_can_be_undone_and_redone_step_by_step() {
    let mut app = start();
    let file = scratch().join("steps.json");
    save_as(&mut app, &file);
    let state = |app: &mut Headless| {
        press(app, words().top_bar.save);
        let end = Instant::now() + WAIT;
        while marked(app) && Instant::now() < end {
            app.wait(Duration::from_millis(5)).unwrap();
        }
        label_in(&file).objects
    };
    let mut states = vec![state(&mut app)];
    type Step = fn(&mut Headless);
    let steps: [Step; 10] = [
        |app| add(app, Text),
        |app| {
            key(app, "escape");
            add(app, Code128);
        },
        |app| key(app, "shift+up"),
        |app| key(app, "left"),
        |app| key(app, "left"),
        |app| key(app, "ctrl+d"),
        |app| press(app, words().settings.rotate),
        |app| set_number(app, &mm(words().settings.width), "33"),
        |app| {
            key(app, "ctrl+a");
            press(app, words().settings.align_start);
        },
        |app| key(app, "delete"),
    ];
    for step in steps {
        step(&mut app);
        states.push(state(&mut app));
    }
    for i in (0..states.len() - 1).rev() {
        key(&mut app, "ctrl+z");
        assert_eq!(state(&mut app), states[i], "after undo to step {i}");
    }
    key(&mut app, "ctrl+z");
    for (i, wanted) in states.iter().enumerate().skip(1) {
        key(&mut app, "ctrl+y");
        assert_eq!(&state(&mut app), wanted, "after redo to step {i}");
    }
}

#[test]
fn in_a_field_the_keys_belong_to_the_field() {
    let mut app = start();
    let s = &words().settings;
    add(&mut app, Text);
    let field = format!("label:{}", s.text);
    fill(&mut app, s.text, "abc");
    // Headless does not move the caret with the arrows: see R9 of the real window.
    key(&mut app, "backspace");
    assert_eq!(value(&app, s.text), "ab");
    // Undo and redo of the label would remove the new text object. What the
    // field itself does with these keys is for the real window.
    for keys in ["ctrl+a", "delete", "ctrl+d", "ctrl+z", "ctrl+y", "up"] {
        key(&mut app, keys);
    }
    assert_eq!(position(&app), ("30".into(), "25".into()));
    assert!(
        app.screen().matches(&field).unwrap(),
        "the object is still there"
    );
}

#[test]
fn keys_do_nothing_to_the_label_while_a_window_or_a_menu_is_open() {
    let mut app = rectangle();
    let keys = |app: &mut Headless| {
        for keys in ["delete", "backspace", "ctrl+d", "ctrl+z", "right"] {
            key(app, keys);
        }
    };
    key(&mut app, "ctrl+p");
    see(&mut app, words().print.printed_so_far);
    keys(&mut app);
    app.back().unwrap();
    gone(&mut app, &format!("text:{}", words().print.printed_so_far));
    assert_eq!(position(&app), ("10".into(), "10".into()));
    // The menu of the barcodes.
    add(&mut app, ObjectType::Barcode);
    see(&mut app, words().settings.kinds.square);
    keys(&mut app);
    app.back().unwrap();
    gone(&mut app, &format!("text:{}", words().settings.kinds.square));
    assert_eq!(position(&app), ("10".into(), "10".into()));
    assert_eq!(kinds(&now(&mut app)), [Rectangle]);
    key(&mut app, "right");
    assert_eq!(position(&app).0, "10.5");
}

#[test]
fn ctrl_s_ctrl_shift_s_ctrl_o_and_ctrl_n_also_from_a_field() {
    let mut app = start();
    let own = scratch();
    let (first, second) = (own.join("keys.json"), own.join("keys-as.json"));
    add(&mut app, Text);
    fill(&mut app, words().settings.text, "typed");
    app.on_save_dialog(Some(first.clone())).unwrap();
    key(&mut app, "ctrl+s");
    wait(&mut app, "the file", |_| first.is_file());
    see(&mut app, "keys.json");
    assert_eq!(text_of(&label_in(&first).objects[0]), "typed");
    app.on_save_dialog(Some(second.clone())).unwrap();
    key(&mut app, "ctrl+shift+s");
    wait(&mut app, "the second file", |_| second.is_file());
    see(&mut app, "keys-as.json");
    key(&mut app, "ctrl+n");
    see(&mut app, words().new_label.empty);
    key(&mut app, "enter");
    see(&mut app, words().top_bar.untitled);
    app.on_open_dialog(vec![first]).unwrap();
    key(&mut app, "ctrl+o");
    see(&mut app, "keys.json");
    // Ctrl+P opens the print window, also from a field.
    app.press("role:button[Text]").unwrap();
    fill(&mut app, words().settings.text, "x");
    key(&mut app, "ctrl+p");
    see(&mut app, words().print.printed_so_far);
}

// --- Language ---

#[test]
fn another_language_keeps_the_label_the_selection_and_undo() {
    let mut app = start();
    add(&mut app, Text);
    fill(&mut app, words().settings.text, "Saffron");
    press_words(&mut app, ENGLISH.other_language);
    app.wait_for_within(&format!("label:{}", PERSIAN.top_bar.undo), WAIT)
        .unwrap();
    assert_eq!(value(&app, PERSIAN.settings.text), "Saffron");
    see(&mut app, (PERSIAN.object_names)(Text));
    press(&mut app, PERSIAN.top_bar.undo);
    assert_eq!(value(&app, PERSIAN.settings.text), "Text");
    press_words(&mut app, PERSIAN.other_language);
    app.wait_for_within(&format!("label:{}", ENGLISH.top_bar.undo), WAIT)
        .unwrap();
    assert_eq!(kinds(&now(&mut app)), [Text]);
}

#[test]
fn numbers_are_shown_and_typed_in_persian_and_the_file_holds_normal_ones() {
    use barchasb_app::unit::Unit;
    let mut app = start_with(None, &[("language", "fa")]);
    add_in(&mut app, Rectangle);
    let s = &PERSIAN.settings;
    let x_fa = with_unit(&PERSIAN, s.x, Unit::Mm);
    let line_fa = with_unit(&PERSIAN, s.line, Unit::Mm);
    set_number(&mut app, &x_fa, "۱۲٫۵");
    set_number(&mut app, &line_fa, "1.5");
    assert_eq!(value(&app, &x_fa), "۱۲٫۵");
    assert_eq!(value(&app, &line_fa), "۱٫۵");
    let file = scratch().join("numbers.json");
    app.on_save_dialog(Some(file.clone())).unwrap();
    press(&mut app, PERSIAN.top_bar.save);
    wait(&mut app, "the file", |_| file.is_file());
    let label = label_in(&file);
    let Object::Rectangle(rectangle) = &label.objects[0] else {
        panic!();
    };
    assert_eq!((rectangle.area.x_mm, rectangle.line_mm), (12.5, 1.5));
    // And the choice of the language is remembered: see `apply_choices`.
    assert_eq!(
        app.screen()
            .count(&format!("text:{}", PERSIAN.other_language))
            .unwrap(),
        1
    );
}

fn add_in(app: &mut Headless, object_type: ObjectType) {
    let name = (PERSIAN.add_bar)(object_type);
    press(app, &name);
}

#[test]
fn messages_of_the_app_are_in_persian_on_the_label_in_a_window_and_for_a_print() {
    let mut app = start_with(None, &[("language", "fa")]);
    add_in(&mut app, Qr);
    fill(&mut app, PERSIAN.settings.data, "");
    see(&mut app, "این کد QR محتوایی ندارد.");
    key(&mut app, "ctrl+p");
    app.wait_for_within(&format!("text:/{}/", PERSIAN.print.fix_first), WAIT)
        .unwrap();
    app.back().unwrap();
    gone(&mut app, &format!("text:{}", PERSIAN.print.printed_so_far));
    let path = scratch().join("wrong.png");
    std::fs::write(&path, "this is no picture").unwrap();
    app.on_open_dialog(vec![path]).unwrap();
    add_in(&mut app, Image);
    app.wait_for_within("text:/تصویر PNG، JPEG، BMP، GIF، WebP یا SVG نیست./", WAIT)
        .unwrap();
    press_words(&mut app, PERSIAN.files.ok);
}

#[test]
fn no_english_is_left_in_the_window_with_a_list() {
    let _one = crate::common::printing();
    let file = repository().join("examples/products.json");
    let mut app = start_with(Some(&file), &[("language", "fa")]);
    see(&mut app, "products.json");
    key(&mut app, "ctrl+l");
    app.wait_for_within(&format!("label:{}", (PERSIAN.list.cell)("name", 2)), WAIT)
        .unwrap();
    let known = regex::Regex::new(
        r"name|price|barcode|weight|copies|today|products\.(json|csv)|Test_printer|Second_printer|Code 128|EAN-13|QR|English",
    )
    .unwrap();
    let english = regex::Regex::new(r"[A-Za-z]{2,}").unwrap();
    let check = |app: &Headless| {
        let left: Vec<String> = app
            .screen()
            .texts()
            .iter()
            .map(|text| known.replace_all(text, "").into_owned())
            .filter(|text| english.is_match(text))
            .collect();
        assert!(left.is_empty(), "{left:?}");
    };
    check(&app);
    key(&mut app, "ctrl+p");
    see(&mut app, &(PERSIAN.print.print_labels)(3));
    check(&app);
}

// --- The clipboard ---

fn ours(objects: serde_json::Value) -> String {
    serde_json::json!({ "barchasb": 1, "objects": objects }).to_string()
}

fn paste_text(app: &mut Headless, text: &str) {
    app.set_clipboard(Some(text.to_string()));
    key(app, "ctrl+v");
    app.wait(Duration::from_millis(300)).unwrap();
}

#[test]
fn an_empty_clipboard_and_texts_of_other_programs_are_left_alone() {
    let mut app = start();
    app.set_clipboard(None);
    key(&mut app, "ctrl+v");
    for text in [
        "",
        "hello",
        "[1]",
        "{\"objects\":[]}",
        "{\"barchasb\":2,\"objects\":[]}",
        &ours(serde_json::json!([])),
    ] {
        paste_text(&mut app, text);
        assert!(
            !marked(&app) && !app.shows(words().files.problem),
            "{text:?}"
        );
    }
    assert!(
        !app.screen()
            .enabled(&format!("label:{}", words().top_bar.undo))
            .unwrap()
    );
}

/// A rectangle at 10, 10 and a QR code at 60, 30, the cursor in no field.
fn two() -> Headless {
    let mut app = rectangle();
    add(&mut app, Qr);
    set_number(&mut app, &mm(words().settings.x), "60");
    set_number(&mut app, &mm(words().settings.y), "30");
    app
}

fn places(label: &barchasb::label::Label) -> Vec<(ObjectType, f32, f32)> {
    label
        .objects
        .iter()
        .map(|o| (ObjectType::of(o), o.area().x_mm, o.area().y_mm))
        .collect()
}

#[test]
fn copies_go_into_a_new_label_at_the_same_place_then_2_mm_further_one_step_each() {
    let mut app = two();
    let originals = now(&mut app);
    key(&mut app, "ctrl+a");
    key(&mut app, "ctrl+c");
    wait(&mut app, "copy on the clipboard", |app| {
        app.screen().clipboard().is_some()
    });
    let copy = app
        .screen()
        .clipboard()
        .expect("something is copied")
        .to_string();
    let copy: serde_json::Value = serde_json::from_str(&copy).unwrap();
    // The text also works in another window: our mark and the objects, without ids.
    assert_eq!(copy["barchasb"], 1);
    assert_eq!(copy.as_object().unwrap().len(), 2);
    assert_eq!(copy["objects"].as_array().unwrap().len(), 2);
    assert!(copy["objects"][0].get("id").is_none());

    key(&mut app, "ctrl+n");
    see(&mut app, words().new_label.empty);
    key(&mut app, "enter");
    see(&mut app, words().top_bar.untitled);
    key(&mut app, "ctrl+v");
    see(&mut app, &(words().settings.several)(2));
    assert_eq!(places(&now(&mut app)), places(&originals));
    key(&mut app, "ctrl+v");
    until(&mut app, "second copy", |app| now(app).objects.len() >= 4);
    // And no third.
    app.wait(Duration::from_millis(300)).unwrap();
    let four = now(&mut app);
    assert_eq!(
        places(&four)[2..],
        [(Rectangle, 12.0, 12.0), (Qr, 62.0, 32.0)]
    );
    key(&mut app, "ctrl+z");
    assert_eq!(places(&now(&mut app)), places(&originals));
    key(&mut app, "ctrl+z");
    assert!(now(&mut app).objects.is_empty());
}

#[test]
fn paste_pressed_many_times_gives_one_copy_for_each_press_and_a_cut_can_be_pasted() {
    let mut app = rectangle();
    key(&mut app, "ctrl+c");
    wait(&mut app, "copy on the clipboard", |app| {
        app.screen().clipboard().is_some()
    });
    app.press_keys(&["ctrl+v", "ctrl+v", "ctrl+v", "ctrl+v"])
        .unwrap();
    until(&mut app, "four copies", |app| now(app).objects.len() >= 5);
    app.wait(Duration::from_millis(300)).unwrap();
    let xs: Vec<f32> = now(&mut app)
        .objects
        .iter()
        .map(|o| o.area().x_mm)
        .collect();
    assert_eq!(xs, [10.0, 12.0, 14.0, 16.0, 18.0]);
    key(&mut app, "ctrl+x");
    assert_eq!(now(&mut app).objects.len(), 4);
    key(&mut app, "ctrl+v");
    until(&mut app, "the cut rectangle back", |app| {
        now(app).objects.len() >= 5
    });
    assert_eq!(now(&mut app).objects.len(), 5);
}

#[test]
fn copy_and_cut_without_a_selection_leave_the_clipboard_and_the_label_alone() {
    let mut app = rectangle();
    key(&mut app, "escape");
    app.set_clipboard(Some("mine".to_string()));
    key(&mut app, "ctrl+c");
    key(&mut app, "ctrl+x");
    app.wait(Duration::from_millis(300)).unwrap();
    assert_eq!(app.screen().clipboard(), Some("mine"));
    assert_eq!(now(&mut app).objects.len(), 1);
    // Neither was a step: undo takes back the last thing that was done, the y.
    key(&mut app, "ctrl+z");
    let area = *now(&mut app).objects[0].area();
    assert_eq!(area.x_mm, 10.0);
    assert_ne!(area.y_mm, 10.0);
}

#[test]
fn a_text_of_another_window_gets_the_defaults_and_fits_a_smaller_label() {
    let mut app = start();
    set_number(&mut app, &mm(words().settings.width), "50");
    let text = serde_json::json!([{"type": "text", "x_mm": 5, "y_mm": 5, "width_mm": 90,
        "height_mm": 10, "text": "{price}", "size_pt": 12}]);
    paste_text(&mut app, &ours(text));
    wait(&mut app, "the pasted text", marked);
    let label = now(&mut app);
    let Object::Text(text) = &label.objects[0] else {
        panic!();
    };
    assert_eq!(
        (text.area.x_mm, text.area.y_mm, text.area.width_mm),
        (0.0, 5.0, 50.0)
    );
    assert_eq!((text.weight, text.text.as_str()), (400, "{price}"));
}

#[test]
fn a_wrong_copy_gives_a_message_and_changes_nothing() {
    let good = serde_json::json!({"type": "rectangle", "x_mm": 1, "y_mm": 1, "width_mm": 10,
        "height_mm": 10, "line_mm": 1, "filled": false, "corner_mm": 0});
    let mut red = good.clone();
    red["colour"] = "red".into();
    let small = serde_json::json!({"type": "text", "x_mm": 1, "y_mm": 1, "width_mm": 10,
        "height_mm": 10, "text": "a", "size_pt": 0});
    let bare = serde_json::json!([{"type": "text"}]);
    for (language, copy, message) in [
        ("en", bare.clone(), "The copied objects are not valid"),
        (
            "en",
            serde_json::json!([good, red]),
            "The copied objects are not valid",
        ),
        (
            "en",
            serde_json::json!([good, small]),
            "must have a size_pt above 0.",
        ),
        ("fa", bare, "چیزهای کپی‌شده درست نیست"),
        (
            "fa",
            serde_json::json!([good, small]),
            "باید اندازهٔ بیشتر از ۰ داشته باشد.",
        ),
    ] {
        let mut app = start_with(None, &[("language", language)]);
        let words = if language == "fa" { &PERSIAN } else { &ENGLISH };
        paste_text(&mut app, &ours(copy));
        app.wait_for_within(&format!("text:/{}/", regex::escape(message)), WAIT)
            .unwrap_or_else(|error| panic!("{message}: {error}"));
        assert!(!marked(&app), "{message}");
        press_words(&mut app, words.files.ok);
        gone(&mut app, &format!("text:{}", words.files.problem));
        // And the next paste works.
        paste_text(&mut app, &ours(serde_json::json!([good])));
        app.wait_for_within(&format!("label:{}", words.top_bar.unsaved), WAIT)
            .unwrap();
    }
}

// Copy and paste of the letters themselves are done by the field of the system:
// see the real window.
#[test]
fn objects_on_the_clipboard_are_not_pasted_into_the_label_from_a_text_field() {
    let mut app = start();
    add(&mut app, Text);
    fill(&mut app, words().settings.text, "abc");
    let copy = ours(
        serde_json::json!([{"type": "qr", "x_mm": 1, "y_mm": 1, "width_mm": 10,
        "height_mm": 10, "data": "a"}]),
    );
    paste_text(&mut app, &copy);
    assert_eq!(kinds(&now(&mut app)), [Text]);
}

// --- Groups and locks, through the buttons and keys ---

#[test]
fn the_keys_group_and_ungroup_the_buttons_say_what_is_possible_and_it_is_saved() {
    let mut app = two();
    let s = &words().settings;
    let enabled =
        |app: &Headless, name: &str| app.screen().enabled(&format!("label:{name}")).unwrap();
    key(&mut app, "ctrl+a");
    see(&mut app, &(s.several)(2));
    assert!(enabled(&app, s.make_group) && !enabled(&app, s.ungroup));
    key(&mut app, "ctrl+g");
    see(&mut app, &(s.group)(2));
    assert!(!enabled(&app, s.make_group) && enabled(&app, s.ungroup));
    let file = scratch().join("group.json");
    save_as(&mut app, &file);
    let groups: Vec<_> = label_in(&file)
        .objects
        .iter()
        .map(|o| o.area().group)
        .collect();
    assert_eq!(groups, [Some(1), Some(1)]);
    key(&mut app, "ctrl+shift+g");
    see(&mut app, &(s.several)(2));
    undo(&mut app);
    see(&mut app, &(s.group)(2));
    // Copy and paste of a group makes a new group.
    key(&mut app, "ctrl+c");
    key(&mut app, "ctrl+v");
    until(&mut app, "the copy of the group", |app| {
        now(app).objects.len() >= 4
    });
    let groups: Vec<_> = now(&mut app)
        .objects
        .iter()
        .map(|o| o.area().group)
        .collect();
    assert_eq!(groups[0], groups[1]);
    assert_eq!(groups[2], groups[3]);
    assert_ne!(groups[0], groups[2]);
    // Opened again, it is a group.
    let mut app = start_with(Some(&file), &[("language", "en")]);
    see(&mut app, "group.json");
    key(&mut app, "ctrl+a");
    see(&mut app, &(words().settings.group)(2));
}

#[test]
fn the_settings_of_a_locked_object_can_be_seen_but_not_used() {
    let mut app = rectangle();
    let s = &words().settings;
    press(&mut app, s.lock);
    let enabled =
        |app: &Headless, name: &str| app.screen().enabled(&format!("label:{name}")).unwrap();
    for name in [
        s.align_start,
        s.align_centre,
        s.align_end,
        s.align_top,
        s.align_middle,
        s.align_bottom,
        s.rotate,
        s.flip_horizontal,
        s.flip_vertical,
        s.to_front,
        s.to_back,
        s.not_printed,
        s.make_group,
        s.ungroup,
        s.delete,
    ] {
        assert!(!enabled(&app, name), "{name} is on");
    }
    assert!(enabled(&app, s.duplicate) && enabled(&app, s.unlock));
    assert_eq!(position(&app), ("10".into(), "10".into()));
    let before = now(&mut app);
    for keys in [
        "right",
        "shift+down",
        "delete",
        "backspace",
        "ctrl+]",
        "ctrl+[",
    ] {
        key(&mut app, keys);
    }
    assert_eq!(now(&mut app), before);
    assert!(before.objects[0].area().locked);
    // None of that was a step: one undo takes back the lock.
    undo(&mut app);
    assert!(!now(&mut app).objects[0].area().locked);
    press(&mut app, words().top_bar.redo);
    press(&mut app, s.unlock);
    key(&mut app, "right");
    assert_eq!(position(&app).0, "10.5");
}

// --- The kinds of barcodes ---

#[test]
fn the_menu_of_barcodes_has_four_groups_and_each_kind_is_added_with_one_step() {
    let mut app = start();
    let k = &words().settings.kinds;
    add(&mut app, ObjectType::Barcode);
    for title in [k.shop, k.stock, k.square, k.gs1] {
        see(&mut app, title);
    }
    app.back().unwrap();
    gone(&mut app, &format!("text:{}", k.square));
    assert!(!marked(&app));
    for (_, kinds_of) in barchasb_app::objects::KIND_GROUPS {
        for &kind in kinds_of {
            let name = barchasb_app::objects::kind_name(kind);
            add(&mut app, ObjectType::Barcode);
            press(&mut app, name);
            see(&mut app, name);
            assert_eq!(
                value(&app, words().settings.data),
                barchasb_app::objects::sample(kind)
            );
            app.wait(Duration::from_millis(100)).unwrap();
            let errors = app.screen().match_texts("text:/^This /").unwrap();
            assert!(errors.is_empty(), "{name}: {errors:?}");
            undo(&mut app);
            gone(&mut app, &format!("label:{}", words().top_bar.unsaved));
        }
    }
}

fn kind_of(app: &mut Headless) -> (Kind, String) {
    let label = now(app);
    let Object::Barcode(code) = &label.objects[0] else {
        panic!("{:?}", label.objects);
    };
    (code.kind, code.data.clone())
}

fn choose_kind(app: &mut Headless, name: &str) {
    press(app, words().settings.kind);
    press_option(app, name);
    wait(app, "the list of kinds to close", |app| {
        !app.screen()
            .matches(&format!("role:option[{name}]"))
            .unwrap()
    });
}

#[test]
fn another_kind_takes_the_sample_data_along_but_keeps_typed_data() {
    let mut app = start();
    add(&mut app, ObjectType::Barcode);
    press(&mut app, "Code 39");
    choose_kind(&mut app, "EAN-8");
    assert_eq!(kind_of(&mut app), (Kind::Ean8, "9638507".to_string()));
    undo(&mut app);
    assert_eq!(kind_of(&mut app), (Kind::Code39, "12345678".to_string()));
    choose_kind(&mut app, "Data Matrix");
    assert_eq!(
        kind_of(&mut app),
        (Kind::DataMatrix, "barchasb".to_string())
    );
    undo(&mut app);
    fill(&mut app, words().settings.data, "ABC-1");
    key(&mut app, "tab");
    choose_kind(&mut app, "EAN-8");
    assert_eq!(kind_of(&mut app), (Kind::Ean8, "ABC-1".to_string()));
    let error = (words().object_error)(ObjectType::Barcode, "needs 7 or 8 digits.");
    see(&mut app, &error);
    undo(&mut app);
    gone(&mut app, &format!("text:{error}"));
    assert_eq!(kind_of(&mut app), (Kind::Code39, "ABC-1".to_string()));
}

#[test]
fn the_value_of_a_barcode_has_settings_only_where_they_can_be_chosen() {
    let s = &words().settings;
    for (kind, font, size_and_place) in [
        ("Code 39", true, true),
        ("Codabar", true, true),
        ("EAN-8", true, false),
        ("ISBN", true, false),
        ("GS1-128", true, true),
        ("DataBar Omni", true, true),
        ("Data Matrix", false, false),
        ("PDF417", false, false),
        ("Aztec", false, false),
        ("GS1 Data Matrix", false, false),
    ] {
        let mut app = start();
        add(&mut app, ObjectType::Barcode);
        press(&mut app, kind);
        see(&mut app, s.data);
        let has =
            |app: &Headless, name: &str| app.screen().matches(&format!("label:{name}")).unwrap();
        let shows_value = has(&app, s.show_text);
        assert_eq!(shows_value, font, "{kind}");
        assert_eq!(has(&app, s.font), font, "{kind}: font");
        assert_eq!(app.shows(s.value_place), size_and_place, "{kind}: place");
        assert_eq!(app.shows(s.size), size_and_place, "{kind}: size");
        if shows_value {
            // Without the value there is nothing to choose.
            press(&mut app, s.show_text);
            assert!(!has(&app, s.font), "{kind}");
            assert!(!app.shows(s.value_place), "{kind}");
        }
    }
}

#[test]
fn every_message_of_a_window_is_said_in_persian_too() {
    let mut app = start_with(None, &[("language", "fa")]);
    add_in(&mut app, ObjectType::Barcode);
    let k = &PERSIAN.settings.kinds;
    for title in [k.shop, k.stock, k.square, k.gs1] {
        see(&mut app, title);
    }
    press(&mut app, "GS1-128");
    fill(&mut app, PERSIAN.settings.data, "(01)09506000134353");
    key(&mut app, "tab");
    app.wait_for_within("text:/داده‌های GS1 اشتباهی دارد./", WAIT)
        .unwrap();
    fill(&mut app, PERSIAN.settings.data, "0109506000134352");
    key(&mut app, "tab");
    app.wait_for_within("text:/باید به این شکل نوشته شود:/", WAIT)
        .unwrap();
}

// --- The canvas, as far as a press reaches it ---

#[test]
fn a_press_selects_an_object_and_with_shift_another_one_too() {
    let mut app = two();
    let s = &words().settings;
    app.press("role:button[Rectangle]").unwrap();
    see(&mut app, (words().object_names)(Rectangle));
    assert_eq!(position(&app), ("10".into(), "10".into()));
    app.hold_keys("shift", true).unwrap();
    app.press("role:button[QR code]").unwrap();
    see(&mut app, &(s.several)(2));
    app.press("role:button[QR code]").unwrap();
    app.hold_keys("shift", false).unwrap();
    see(&mut app, (words().object_names)(Rectangle));
}

#[test]
fn a_problem_of_a_deleted_object_does_not_stop_the_print_window() {
    let _one = crate::common::printing();
    let own = scratch();
    std::fs::write(
        own.join("list.csv"),
        "name,code\np1,2000000000015\np2,123\n",
    )
    .unwrap();
    let file = own.join("label.json");
    // The last object is the one that row 2 cannot fill.
    std::fs::write(
        &file,
        r#"{"width_mm":100,"height_mm":60,"gap_mm":2,"list":{"file":"list.csv"},"objects":[
            {"type":"text","x_mm":5,"y_mm":5,"width_mm":50,"height_mm":10,"text":"{name}","size_pt":14},
            {"type":"ean13","x_mm":5,"y_mm":30,"width_mm":45,"height_mm":20,"data":"{code}"}]}"#,
    )
    .unwrap();
    let mut app = start_with(Some(&file), &[("language", "en")]);
    see(&mut app, "label.json");
    // Every row is checked: row 2 is red.
    app.wait_for_within(&format!("label:{}", (words().pager.red)(1)), WAIT)
        .unwrap();
    app.press("role:button[EAN-13] >> nth=0")
        .unwrap_or_else(|_| {
            app.press("id:canvas >> role:button[EAN-13]").unwrap();
        });
    see(&mut app, (words().object_names)(ObjectType::Ean13));
    // At once: the rows are checked again only a moment later.
    app.press_keys(&["delete", "ctrl+p"]).unwrap();
    see(&mut app, words().print.printed_so_far);
    app.wait_for_within("id:card-2", WAIT).unwrap();
    app.wait(Duration::from_millis(800)).unwrap();
    assert!(
        app.screen().matches("id:card-1").unwrap(),
        "the window is still there"
    );
    app.back().unwrap();
    gone(&mut app, &format!("text:{}", words().print.printed_so_far));
    assert_eq!(kinds(&now(&mut app)), [Text]);
}

#[test]
fn a_list_chosen_for_an_empty_label_is_a_change_that_is_asked_about() {
    let own = scratch();
    std::fs::write(own.join("list.csv"), "name\np1\n").unwrap();
    let mut app = start();
    press_words(&mut app, words().top_bar.list);
    app.on_open_dialog(vec![own.join("list.csv")]).unwrap();
    press_words(&mut app, words().list.open);
    see(&mut app, "list.csv");
    assert!(marked(&app), "the label has a list now");
    app.press_window_close("main").unwrap();
    see(&mut app, words().unsaved.title);
    assert!(!app.window_ids().unwrap().is_empty());
}

/// Goes through the window with Tab and types a digit at each stop.
fn tab_and_type(app: &mut Headless) {
    for _ in 0..60 {
        key(app, "tab");
        app.press_char("9").unwrap();
    }
    key(app, "tab");
}

#[test]
fn the_fields_of_a_locked_object_cannot_be_reached_with_tab() {
    for locked in [false, true] {
        let mut app = start();
        add(&mut app, Rectangle);
        if locked {
            press(&mut app, words().settings.lock);
        }
        let before = now(&mut app);
        tab_and_type(&mut app);
        let after = now(&mut app);
        if locked {
            assert_eq!(after, before, "a field of the locked object was reached");
        } else {
            // So the walk does reach the fields.
            assert_ne!(after, before, "Tab reaches no field");
        }
    }
}

#[test]
fn one_turn_swaps_the_sides_undo_takes_it_back_and_four_turns_change_nothing() {
    let mut app = rectangle();
    let s = &words().settings;
    key(&mut app, "escape");
    let before = now(&mut app);
    press_words(&mut app, s.turn_label);
    assert_eq!(
        [value(&app, &mm(s.width)), value(&app, &mm(s.height))],
        ["60", "100"]
    );
    undo(&mut app);
    assert_eq!(now(&mut app), before);
    for _ in 0..4 {
        press_words(&mut app, s.turn_label);
    }
    assert_eq!(now(&mut app), before);
}

#[test]
fn ctrl_c_and_ctrl_v_right_after_each_other_get_those_objects_and_a_cut_comes_back() {
    let mut app = two();
    for name in ["role:button[Rectangle]", "role:button[QR code]"] {
        app.wait(Duration::from_millis(600)).unwrap();
        app.press(&format!("id:canvas >> {name}")).unwrap();
        app.press_keys(&["ctrl+c", "ctrl+v"]).unwrap();
        until(&mut app, "pasted object", |app| now(app).objects.len() >= 3);
        let mut pasted = now(&mut app).objects;
        // Two() holds a QR code already, so the last one alone says nothing.
        assert_eq!(pasted.len(), 3, "{name}: nothing was pasted");
        let last = pasted.pop().unwrap();
        let wanted = if name.contains("QR") { Qr } else { Rectangle };
        assert_eq!(ObjectType::of(&last), wanted);
        undo(&mut app);
    }
    key(&mut app, "ctrl+a");
    key(&mut app, "ctrl+g");
    let before = now(&mut app);
    key(&mut app, "ctrl+x");
    assert!(now(&mut app).objects.is_empty());
    undo(&mut app);
    assert_eq!(now(&mut app), before);
}

#[test]
fn choosing_a_font_leaves_the_list_so_ctrl_z_then_undoes_the_font() {
    let mut app = start();
    let s = &words().settings;
    add(&mut app, Text);
    let fonts = barchasb_app::commands::font_names();
    let other = fonts
        .iter()
        .find(|name| *name != "Dastkhat")
        .unwrap()
        .clone();
    let field = font_box(&mut app);
    app.type_text(&field, &other).unwrap();
    press_option(&mut app, &other);
    shows_font(&mut app, &other);
    key(&mut app, "ctrl+z");
    shows_font(&mut app, "Dastkhat");
    assert_eq!(kinds(&now(&mut app)), [Text]);
    key(&mut app, "ctrl+y");
    shows_font(&mut app, &other);
    // Enter leaves a number field, so an arrow then moves the object.
    set_number(&mut app, &mm(s.x), "10");
    key(&mut app, "right");
    assert_eq!(value(&app, &mm(s.x)), "10.5");
}

#[test]
fn an_object_that_cannot_be_drawn_shows_why_on_the_label_and_in_the_settings() {
    let mut app = start();
    add(&mut app, Qr);
    fill(&mut app, words().settings.data, "");
    let why = (words().object_error)(Qr, "has no data.");
    see(&mut app, &why);
    wait(
        &mut app,
        "the reason on the label and in the settings",
        |app| app.screen().count(&format!("text:{why}")).unwrap() >= 2,
    );
    app.wait(Duration::from_millis(500)).unwrap();
    assert_eq!(app.screen().count(&format!("text:{why}")).unwrap(), 2);
}

#[test]
fn flip_is_off_for_a_code_and_for_several_objects() {
    let mut app = start();
    let s = &words().settings;
    let on = |app: &Headless| {
        [s.flip_horizontal, s.flip_vertical]
            .map(|name| app.screen().enabled(&format!("label:{name}")).unwrap())
    };
    add(&mut app, Rectangle);
    assert_eq!(on(&app), [true, true]);
    add(&mut app, Qr);
    assert_eq!(on(&app), [false, false]);
    key(&mut app, "ctrl+a");
    assert_eq!(on(&app), [false, false]);
}

#[test]
fn the_buttons_for_left_and_right_lie_on_their_own_side_also_in_persian() {
    let mut app = start_with(None, &[("language", "fa")]);
    add_in(&mut app, Text);
    let s = &PERSIAN.settings;
    let left_of = |app: &Headless, name: &str| {
        let layout = app
            .screen()
            .layout(&format!("label:{name}"))
            .unwrap()
            .unwrap();
        layout.bounds.origin.x.0
    };
    for (one, other) in [(s.align_start, s.align_end), (s.left, s.right)] {
        assert!(
            left_of(&app, one) < left_of(&app, other),
            "{one} and {other}"
        );
    }
}

/// A label with these columns as a list, opened.
fn with_list(label: &str, rows: &str) -> Headless {
    let own = scratch();
    std::fs::write(own.join("list.csv"), rows).unwrap();
    std::fs::write(own.join("label.json"), label).unwrap();
    let mut app = start_with(Some(&own.join("label.json")), &[("language", "en")]);
    see(&mut app, "label.json");
    app
}

const CODE: &str = r#"{"width_mm":100,"height_mm":60,"gap_mm":2,"list":{"file":"list.csv"},"objects":[
    {"type":"barcode","kind":"ean8","x_mm":5,"y_mm":5,"width_mm":40,"height_mm":15,"data":"{code}"}]}"#;

#[test]
fn a_value_from_the_list_that_lacks_a_digit_is_said_on_the_label() {
    let mut app = with_list(CODE, "code\n638507\n");
    see(
        &mut app,
        &(words().object_error)(
            ObjectType::Barcode,
            "needs 8 digits, but the list gives 6. Excel drops a 0 in front: store the column as text.",
        ),
    );
}

#[test]
fn a_value_that_is_made_smaller_to_fit_makes_its_row_yellow() {
    let label = r#"{"width_mm":100,"height_mm":60,"gap_mm":2,"list":{"file":"list.csv"},"objects":[
        {"type":"barcode","kind":"code39","x_mm":5,"y_mm":5,"width_mm":30,"height_mm":20,
         "data":"{shelf}","value_size_pt":24}]}"#;
    let _one = crate::common::printing();
    let mut app = with_list(label, "shelf\nA-12\nABC-1234\n");
    app.wait_for_within(&format!("label:{}", (words().pager.yellow)(1)), WAIT)
        .unwrap();
    key(&mut app, "ctrl+p");
    see(&mut app, words().print.please_look);
    app.wait_for_within("text:/shelf is smaller to fit: 24 → [0-9.]+ pt/", WAIT)
        .unwrap();
}

#[test]
fn a_row_whose_value_is_hidden_under_a_white_rectangle_is_yellow_and_says_so() {
    let label = r#"{"width_mm":100,"height_mm":60,"gap_mm":2,"list":{"file":"list.csv"},"objects":[
        {"type":"text","x_mm":10,"y_mm":10,"width_mm":40,"height_mm":12,"text":"{name}","size_pt":14},
        {"type":"rectangle","x_mm":5,"y_mm":5,"width_mm":60,"height_mm":25,"line_mm":0.5,"white_inside":true}]}"#;
    let _one = crate::common::printing();
    let mut app = with_list(label, "name\nSaffron\nTea\n");
    app.wait_for_within(&format!("label:{}", (words().pager.yellow)(2)), WAIT)
        .unwrap();
    key(&mut app, "ctrl+p");
    let said = (words().print.overlaps)("name", &(words().print.the_object)(Rectangle));
    see(&mut app, &said);
}

#[test]
fn what_is_not_printed_is_not_on_the_paper() {
    use barchasb_app::commands::{self, Wanted};
    let _one = crate::common::printing();
    let square = |x: u32, more: &str| {
        format!(
            r#"{{"type":"rectangle","x_mm":{x},"y_mm":5,"width_mm":10,"height_mm":10,"line_mm":0.5,"filled":true{more}}}"#
        )
    };
    let job = |objects: &[String]| {
        let own = scratch().join("label.json");
        std::fs::write(
            &own,
            format!(
                r#"{{"width_mm":50,"height_mm":30,"gap_mm":2,"objects":[{}]}}"#,
                objects.join(",")
            ),
        )
        .unwrap();
        let label = label_in(&own);
        let table = barchasb::list::Table {
            names: vec![],
            rows: vec![vec![]],
        };
        let values = commands::calculate(&table, &label.columns);
        let one = [Wanted { row: 0, copies: 1 }];
        crate::common::nothing_sent();
        commands::print_labels(&label, &values, &one, "Test_printer", None).unwrap();
        crate::common::sent().unwrap()
    };
    let both = job(&[square(5, ""), square(30, r#","not_printed":true"#)]);
    assert!(both == job(&[square(5, "")]));
    assert!(both != job(&[square(5, ""), square(30, "")]));
}

#[test]
fn deleting_the_last_object_with_a_problem_and_printing_at_once_does_not_crash() {
    let _one = crate::common::printing();
    let own = scratch();
    std::fs::write(own.join("list.csv"), "code\n2000000000015\n123\n").unwrap();
    let file = own.join("label.json");
    std::fs::write(
        &file,
        r#"{"width_mm":100,"height_mm":60,"gap_mm":2,"list":{"file":"list.csv"},"objects":[
            {"type":"ean13","x_mm":5,"y_mm":30,"width_mm":45,"height_mm":20,"data":"{code}"}]}"#,
    )
    .unwrap();
    let mut app = start_with(Some(&file), &[("language", "en")]);
    see(&mut app, "label.json");
    app.wait_for_within(&format!("label:{}", (words().pager.red)(1)), WAIT)
        .unwrap();
    app.press("id:canvas >> role:button[EAN-13]").unwrap();
    see(&mut app, (words().object_names)(ObjectType::Ean13));
    // The problem of row 2 still names the object that goes away now.
    app.press_keys(&["delete", "ctrl+p"]).unwrap();
    see(&mut app, words().print.printed_so_far);
    app.wait(Duration::from_millis(800)).unwrap();
    app.back().unwrap();
    gone(&mut app, &format!("text:{}", words().print.printed_so_far));
    assert!(now(&mut app).objects.is_empty());
}

#[test]
fn arrow_keys_keep_half_and_five_mm_steps_with_grid_on_and_in_inches() {
    let mut app = rectangle();
    let s = &words().settings;
    press(&mut app, words().top_bar.grid);
    app.wait_for_within("id:grid", WAIT).unwrap();
    key(&mut app, "escape");
    press(&mut app, s.inch);
    // Select the rectangle again and nudge with arrows.
    app.press("id:canvas >> role:button[Rectangle]").unwrap();
    key(&mut app, "right");
    key(&mut app, "shift+down");
    let area = *now(&mut app).objects[0].area();
    assert!((area.x_mm - 10.5).abs() < 1e-3, "{}", area.x_mm);
    assert!((area.y_mm - 15.0).abs() < 1e-3, "{}", area.y_mm);
}
