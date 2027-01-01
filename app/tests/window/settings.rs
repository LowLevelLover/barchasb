//! The settings beside the label, for every kind of object, and the keys that need
//! no canvas.

use std::time::Duration;

use barchasb::label::{Align, Background, Object, VerticalAlign, Wrap};
use barchasb_app::objects::ObjectType::{self, Code128, Ean13, Ellipse, Qr, Rectangle, Text};
use nsh_core::storage::StorageBackend;
use nsh_testing::{Headless, MemoryStorage};

use crate::helpers::*;

fn set(app: &mut Headless, name: &str, to: &str) {
    set_number(app, name, to);
}

/// x, y, width and height as the fields show them.
fn boxed(app: &Headless) -> [String; 4] {
    let words = &words().settings;
    [words.x, words.y, words.width, words.height].map(|name| value(app, &mm(name)))
}

fn redo(app: &mut Headless) {
    press(app, words().top_bar.redo);
}

fn title(app: &mut Headless, object_type: ObjectType) {
    see(app, (words().object_names)(object_type));
}

#[test]
fn a_number_counts_on_enter_or_when_the_field_is_left_not_on_every_key() {
    let mut app = start();
    let s = &words().settings;
    add(&mut app, Rectangle);
    let [x, y, _, _] = boxed(&app);
    save_as(&mut app, &scratch().join("number.json"));
    let (x_f, y_f, w_f) = (mm(s.x), mm(s.y), mm(s.width));
    fill(&mut app, &x_f, "10");
    app.wait(Duration::from_millis(200)).unwrap();
    assert!(!marked(&app), "nothing has changed yet");
    app.submit(&format!("label:{x_f}")).unwrap();
    wait(&mut app, "mark of a change", marked);
    // Another field takes the focus: that counts too.
    fill(&mut app, &y_f, "7");
    app.type_text(&format!("label:{w_f}"), "").unwrap();
    wait(&mut app, "y of 7", |app| {
        boxed(app) == ["10", "7", "30", "15"]
    });
    undo(&mut app);
    assert_eq!(boxed(&app), ["10", y.as_str(), "30", "15"]);
    undo(&mut app);
    assert_eq!(boxed(&app), [x.as_str(), y.as_str(), "30", "15"]);
}

#[test]
fn a_wrong_number_is_corrected_and_persian_digits_count() {
    let mut app = start();
    let s = &words().settings;
    add(&mut app, Rectangle);
    let (x_f, y_f, w_f, h_f) = (mm(s.x), mm(s.y), mm(s.width), mm(s.height));
    set(&mut app, &x_f, "500");
    set(&mut app, &y_f, "-5");
    assert_eq!(boxed(&app), ["70", "0", "30", "15"]);
    set(&mut app, &w_f, "0");
    set(&mut app, &h_f, "9999");
    assert_eq!(boxed(&app), ["70", "0", "1", "60"]);
    for nonsense in ["abc", "", "1e3", "--2"] {
        set(&mut app, &w_f, nonsense);
        assert_eq!(value(&app, &w_f), "1", "{nonsense:?}");
    }
    set(&mut app, &w_f, "۱۲٫۵");
    assert_eq!(value(&app, &w_f), "12.5");
    set(&mut app, &w_f, "2,5");
    assert_eq!(value(&app, &w_f), "2.5");
}

#[test]
fn with_the_lock_width_and_height_follow_each_other() {
    let mut app = start();
    let s = &words().settings;
    add(&mut app, Rectangle);
    press(&mut app, s.lock_aspect);
    let (w_f, h_f) = (mm(s.width), mm(s.height));
    set(&mut app, &w_f, "40");
    assert_eq!(boxed(&app)[2..], ["40", "20"]);
    set(&mut app, &h_f, "10");
    assert_eq!(boxed(&app)[2..], ["20", "10"]);
    undo(&mut app);
    assert_eq!(boxed(&app)[2..], ["40", "20"]);
    assert!(now(&mut app).objects[0].area().lock_aspect);
    press(&mut app, s.lock_aspect);
    set(&mut app, &w_f, "50");
    assert_eq!(boxed(&app)[2..], ["50", "20"]);
    assert!(!now(&mut app).objects[0].area().lock_aspect);
}

#[test]
fn a_smaller_label_moves_objects_in_and_makes_big_ones_smaller_as_one_step() {
    let mut app = start();
    let s = &words().settings;
    add(&mut app, Rectangle);
    set(&mut app, &mm(s.x), "60");
    key(&mut app, "escape");
    see(&mut app, s.turn_label);
    set(&mut app, &mm(s.width), "20");
    assert_eq!(
        [s.width, s.height, s.gap].map(|name| value(&app, &mm(name))),
        ["20", "60", "2"]
    );
    let label = now(&mut app);
    let kept = label.objects[0].area();
    assert_eq!(
        [kept.x_mm, kept.y_mm, kept.width_mm, kept.height_mm],
        [0.0, 22.5, 20.0, 15.0]
    );
    undo(&mut app);
    let area = *now(&mut app).objects[0].area();
    assert_eq!([area.x_mm, area.width_mm], [60.0, 30.0]);
}

#[test]
fn the_label_stays_printable() {
    let mut app = start();
    let s = &words().settings;
    set(&mut app, &mm(s.width), "500");
    set(&mut app, &mm(s.height), "0");
    set(&mut app, &mm(s.gap), "-3");
    assert_eq!(
        [s.width, s.height, s.gap].map(|name| value(&app, &mm(name))),
        ["108", "1", "0"]
    );
}

fn text_value(app: &Headless) -> String {
    value(app, words().settings.text)
}

#[test]
fn one_stay_in_a_text_field_is_one_step() {
    let mut app = start();
    let s = &words().settings;
    add(&mut app, Text);
    title(&mut app, Text);
    fill(&mut app, s.text, "سلام دنیا");
    assert_eq!(text_value(&app), "سلام دنیا");
    undo(&mut app);
    assert_eq!(text_value(&app), words().new_text);
    redo(&mut app);
    assert_eq!(text_value(&app), "سلام دنیا");
    undo(&mut app);
    undo(&mut app);
    assert!(now(&mut app).objects.is_empty());
}

#[test]
fn typing_the_data_of_a_code_is_one_step() {
    for object_type in [Code128, Qr, Ean13] {
        let mut app = start();
        let data = words().settings.data;
        add(&mut app, object_type);
        let before = value(&app, data);
        fill(&mut app, data, "4006381333931");
        undo(&mut app);
        assert_eq!(value(&app, data), before, "{object_type:?}");
        undo(&mut app);
        assert!(now(&mut app).objects.is_empty(), "{object_type:?}");
    }
}

#[test]
fn a_button_with_the_cursor_still_in_the_text_is_its_own_step() {
    let mut app = start();
    let s = &words().settings;
    add(&mut app, Text);
    fill(&mut app, s.text, "typed");
    press(&mut app, s.duplicate);
    let label = now(&mut app);
    assert_eq!(label.objects.len(), 2);
    assert_eq!(
        label.objects.iter().map(text_of).collect::<Vec<_>>(),
        ["typed", "typed"]
    );
    undo(&mut app);
    let label = now(&mut app);
    assert_eq!(
        label.objects.iter().map(text_of).collect::<Vec<_>>(),
        ["typed"]
    );
    // The typing is a step before the copy.
    undo(&mut app);
    assert_eq!(text_of(&now(&mut app).objects[0]), words().new_text);
}

#[test]
fn delete_and_undo_bring_the_typed_text_back() {
    let mut app = start();
    let s = &words().settings;
    add(&mut app, Text);
    fill(&mut app, s.text, "typed");
    press(&mut app, s.delete);
    assert!(now(&mut app).objects.is_empty());
    undo(&mut app);
    assert_eq!(text_of(&now(&mut app).objects[0]), "typed");
    undo(&mut app);
    assert_eq!(text_of(&now(&mut app).objects[0]), words().new_text);
}

#[test]
fn rotate_duplicate_and_delete_and_undo_of_each() {
    let mut app = start();
    let s = &words().settings;
    add(&mut app, Rectangle);
    press(&mut app, s.rotate);
    assert_eq!(boxed(&app), ["42.5", "15", "15", "30"]);
    press(&mut app, s.duplicate);
    assert_eq!(boxed(&app), ["44.5", "17", "15", "30"]);
    assert_eq!(now(&mut app).objects.len(), 2);
    press(&mut app, s.delete);
    assert_eq!(now(&mut app).objects.len(), 1);
    undo(&mut app);
    assert_eq!(now(&mut app).objects.len(), 2);
    undo(&mut app);
    assert_eq!(now(&mut app).objects.len(), 1);
    undo(&mut app);
    let area = *now(&mut app).objects[0].area();
    assert_eq!(
        [area.x_mm, area.y_mm, area.width_mm, area.height_mm],
        [35.0, 22.5, 30.0, 15.0]
    );
}

#[test]
fn turning_keeps_an_object_exact_and_on_the_label() {
    let s = &words().settings;
    for (before, turns, after) in [
        (
            ["10.1", "20.3", "33.3", "12.2"],
            4,
            ["10.1", "20.3", "33.3", "12.2"],
        ),
        (["0", "0", "40", "10"], 1, ["15", "0", "10", "40"]),
        (["20", "50", "80", "10"], 1, ["55", "0", "10", "60"]),
    ] {
        let mut app = start();
        add(&mut app, Rectangle);
        let [x, y, width, height] = before;
        for (name, to) in [(s.width, width), (s.height, height), (s.x, x), (s.y, y)] {
            set(&mut app, &mm(name), to);
        }
        for _ in 0..turns {
            press(&mut app, s.rotate);
        }
        assert_eq!(boxed(&app), after, "{before:?} turned {turns} times");
    }
}

#[test]
fn align_one_object_to_the_label() {
    let mut app = start();
    let s = &words().settings;
    add(&mut app, Rectangle);
    for (name, x, y) in [
        (s.align_start, "0", "22.5"),
        (s.align_top, "0", "0"),
        (s.align_end, "70", "0"),
        (s.align_bottom, "70", "45"),
        (s.align_centre, "35", "45"),
        (s.align_middle, "35", "22.5"),
    ] {
        press(&mut app, name);
        assert_eq!(boxed(&app)[..2], [x, y], "{name}");
    }
}

#[test]
fn several_objects_are_aligned_and_deleted_together_and_cannot_be_rotated() {
    let mut app = start();
    let s = &words().settings;
    add(&mut app, Rectangle);
    set(&mut app, &mm(s.x), "5");
    set(&mut app, &mm(s.y), "5");
    add(&mut app, Qr);
    key(&mut app, "ctrl+a");
    see(&mut app, &(s.several)(2));
    assert!(
        !app.screen()
            .enabled(&format!("label:{}", s.rotate))
            .unwrap()
    );
    press(&mut app, s.align_start);
    let label = now(&mut app);
    assert_eq!(label.objects[0].area().x_mm, label.objects[1].area().x_mm);
    press(&mut app, s.delete);
    assert!(now(&mut app).objects.is_empty());
    undo(&mut app);
    assert_eq!(now(&mut app).objects.len(), 2);
}

fn text_of_label(app: &mut Headless) -> barchasb::label::Text {
    match now(app).objects.into_iter().next() {
        Some(Object::Text(text)) => text,
        other => panic!("not a text: {other:?}"),
    }
}

/// A font that is not the one of a new text.
fn other_font() -> String {
    let fonts = barchasb_app::commands::font_names();
    let other = fonts
        .iter()
        .find(|name| *name != "Dastkhat" && !name.contains(' '));
    other
        .or_else(|| fonts.iter().find(|name| *name != "Dastkhat"))
        .expect("another font")
        .clone()
}

fn choose_font(app: &mut Headless, name: &str) {
    let field = font_box(app);
    app.type_text(&field, name).unwrap();
    press_option(app, name);
    shows_font(app, name);
}

#[test]
fn every_setting_of_a_text_reaches_the_label_file() {
    let mut app = start();
    let s = &words().settings;
    add(&mut app, Text);
    let font = other_font();
    choose_font(&mut app, &font);
    set(&mut app, s.size, "20");
    press(&mut app, s.bold);
    press(&mut app, s.right);
    press(&mut app, s.top);
    let text = text_of_label(&mut app);
    assert_eq!(text.font, font);
    assert_eq!((text.size_pt, text.weight), (20.0, 700));
    assert_eq!(text.align, Some(Align::Right));
    assert_eq!(text.vertical_align, VerticalAlign::Top);
    press(&mut app, s.justify);
    assert_eq!(text_of_label(&mut app).align, Some(Align::Justify));
    undo(&mut app);
    assert_eq!(text_of_label(&mut app).align, Some(Align::Right));
    redo(&mut app);
    assert_eq!(text_of_label(&mut app).align, Some(Align::Justify));
    press(&mut app, s.automatic);
    assert_eq!(text_of_label(&mut app).align, None);
}

#[test]
fn all_text_alignment_buttons_fit_and_keep_their_order_in_both_languages() {
    use barchasb_app::texts::{ENGLISH, PERSIAN};
    for (language, words, rtl) in [("en", &ENGLISH, false), ("fa", &PERSIAN, true)] {
        let mut app = start_with(None, &[("language", language)]);
        let s = &words.settings;
        press(&mut app, &(words.add_bar)(Text));
        see(&mut app, s.text_align);
        let names = [s.automatic, s.left, s.center, s.right, s.justify];
        let selectors: Vec<String> = names.iter().map(|name| format!("label:{name}")).collect();
        for selector in &selectors {
            assert_eq!(
                outside(&app, selector, (1280.0, 800.0)),
                None,
                "{language}: {selector}"
            );
        }
        assert!(
            overlapping(&app, &selectors).is_empty(),
            "{language}: alignment buttons overlap"
        );
        let x_of = |name: &str| {
            app.screen()
                .layout(&format!("label:{name}"))
                .unwrap()
                .expect(name)
                .bounds
                .origin
                .x
                .0
        };
        let (auto, left, center, right, justify) = (
            x_of(s.automatic),
            x_of(s.left),
            x_of(s.center),
            x_of(s.right),
            x_of(s.justify),
        );
        // Left is always visually left of centre, and centre left of right.
        assert!(
            left < center && center < right,
            "{language}: {left}, {center}, {right}"
        );
        if rtl {
            assert!(
                justify < left && right < auto,
                "{language}: justify {justify}, left {left}, right {right}, auto {auto}"
            );
        } else {
            assert!(
                auto < left && right < justify,
                "{language}: auto {auto}, left {left}, right {right}, justify {justify}"
            );
        }
    }
}

#[test]
fn switches_and_choices_of_the_other_objects_reach_the_label_file() {
    let mut app = start();
    let s = &words().settings;
    add(&mut app, Ellipse);
    press(&mut app, s.black);
    set(&mut app, &mm(s.line), "2");
    add(&mut app, Rectangle);
    set(&mut app, &mm(s.corner), "3");
    add(&mut app, Ean13);
    press(&mut app, s.show_text);
    let objects = now(&mut app).objects;
    let [
        Object::Ellipse(ellipse),
        Object::Rectangle(rectangle),
        Object::Ean13(ean),
    ] = objects.as_slice()
    else {
        panic!("{objects:?}");
    };
    assert_eq!((ellipse.filled, ellipse.line_mm), (true, 2.0));
    assert_eq!((rectangle.filled, rectangle.corner_mm), (false, 3.0));
    assert!(!ean.value.show_text);
}

#[test]
fn a_new_text_has_none_of_the_five_settings_and_each_of_them_is_one_step() {
    let mut app = start();
    let s = &words().settings;
    add(&mut app, Text);
    let plain = text_of_label(&mut app);
    assert!(!plain.italic && !plain.underline);
    assert_eq!(plain.line_spacing, 1.0);
    assert_eq!(
        (plain.wrap, plain.background),
        (Wrap::Words, Background::None)
    );
    let file = scratch().join("plain.json");
    save_as(&mut app, &file);
    let written = std::fs::read_to_string(&file).unwrap();
    for name in ["italic", "underline", "line_spacing", "wrap", "background"] {
        assert!(!written.contains(name), "{name} is in {written}");
    }
    for (name, check) in [
        (
            s.italic,
            (|t: &barchasb::label::Text| t.italic) as fn(&barchasb::label::Text) -> bool,
        ),
        (s.underline, |t| t.underline),
        (s.wrap_letters, |t| t.wrap == Wrap::Letters),
        (s.wrap_none, |t| t.wrap == Wrap::None),
        (s.black, |t| t.background == Background::Black),
        (s.white, |t| t.background == Background::White),
    ] {
        press(&mut app, name);
        assert!(check(&text_of_label(&mut app)), "{name}");
        undo(&mut app);
        assert!(!check(&text_of_label(&mut app)), "{name} after undo");
        redo(&mut app);
        assert!(check(&text_of_label(&mut app)), "{name} after redo");
        undo(&mut app);
    }
}

#[test]
fn line_spacing_is_kept_in_its_range_and_no_number_is_no_step() {
    let mut app = start();
    let spacing = words().settings.line_spacing;
    add(&mut app, Text);
    for (typed, kept) in [("1.5", "1.5"), ("0.1", "0.5"), ("9", "3")] {
        set(&mut app, spacing, typed);
        assert_eq!(value(&app, spacing), kept, "{typed}");
    }
    set(&mut app, spacing, "abc");
    assert_eq!(value(&app, spacing), "3");
    // It was no step: one undo takes back the 9.
    undo(&mut app);
    assert_eq!(value(&app, spacing), "0.5");
    redo(&mut app);
    set(&mut app, spacing, "1");
    assert_eq!(text_of_label(&mut app).line_spacing, 1.0);
}

#[test]
fn a_button_right_after_typing_is_its_own_step() {
    let mut app = start();
    let s = &words().settings;
    add(&mut app, Text);
    fill(&mut app, s.text, "typed");
    press(&mut app, s.italic);
    undo(&mut app);
    let text = text_of_label(&mut app);
    assert!(!text.italic);
    assert_eq!(text.text, "typed");
    undo(&mut app);
    assert_eq!(text_of_label(&mut app).text, words().new_text);
}

#[test]
fn copy_and_paste_and_save_and_open_keep_all_five_settings() {
    let mut app = start();
    let s = &words().settings;
    add(&mut app, Text);
    for name in [s.italic, s.underline, s.justify, s.wrap_letters, s.black] {
        press(&mut app, name);
    }
    set(&mut app, s.line_spacing, "1.5");
    key(&mut app, "ctrl+c");
    wait(&mut app, "the text on the clipboard", |app| {
        app.screen().clipboard().is_some()
    });
    key(&mut app, "ctrl+v");
    let file = scratch().join("look.json");
    save_as(&mut app, &file);
    let label = label_in(&file);
    assert_eq!(label.objects.len(), 2);
    for object in &label.objects {
        let Object::Text(text) = object else {
            panic!("{object:?}");
        };
        assert!(text.italic && text.underline);
        assert_eq!(text.align, Some(Align::Justify));
        assert_eq!(text.line_spacing, 1.5);
        assert_eq!(
            (text.wrap, text.background),
            (Wrap::Letters, Background::Black)
        );
    }
}

#[test]
fn a_new_text_has_the_font_last_chosen_for_a_text_also_after_a_restart() {
    let storage = MemoryStorage::new([("language".to_string(), "en".to_string())]);
    let mut app = start_keeping(storage.clone());
    let font = other_font();
    add(&mut app, Text);
    shows_font(&mut app, "Dastkhat");
    choose_font(&mut app, &font);
    add(&mut app, Text);
    shows_font(&mut app, &font);
    // The font of the value of a barcode is another thing.
    add(&mut app, Code128);
    choose_font(&mut app, "Dastkhat");
    add(&mut app, Text);
    shows_font(&mut app, &font);
    wait(&mut app, "the font in the storage", |_| {
        storage.entries().get("last-font") == Some(&font)
    });
    // And it stays: the font of the barcode is not written over it.
    app.wait(Duration::from_secs(1)).unwrap();
    assert_eq!(storage.entries().get("last-font"), Some(&font));
    drop(app);
    let mut app = start_keeping(storage);
    add(&mut app, Text);
    shows_font(&mut app, &font);
}

#[test]
fn a_new_text_has_dastkhat_and_says_so_once_if_the_last_font_is_not_installed() {
    let remembered = [
        ("language".to_string(), "en".to_string()),
        ("last-font".to_string(), "Gone Font".to_string()),
    ];
    let storage = MemoryStorage::new(remembered);
    let mut app = start_keeping(storage.clone());
    let s = &words().settings;
    let note = (s.font_missing)("Gone Font", "Dastkhat");
    add(&mut app, Text);
    see(&mut app, &note);
    shows_font(&mut app, "Dastkhat");
    assert_eq!(text_of_label(&mut app).font, "Dastkhat");
    add(&mut app, Text);
    assert!(!app.shows(&note), "said once");
    shows_font(&mut app, "Dastkhat");
    // Choosing a font answers the note.
    storage
        .write(nsh_core::storage::StorageChange::Set(
            "last-font".into(),
            "Gone Font".into(),
        ))
        .unwrap();
    drop(app);
    let mut app = start_keeping(storage);
    add(&mut app, Text);
    see(&mut app, &note);
    choose_font(&mut app, &other_font());
    assert!(!app.shows(&note));
}

#[test]
fn one_press_right_after_typing_acts_at_once_and_the_typing_is_its_own_step() {
    let mut app = start();
    let s = &words().settings;
    add(&mut app, Text);
    // Not left yet: one press on a button of the settings, which scroll.
    fill(&mut app, s.text, "typed");
    press(&mut app, s.bold);
    let text = text_of_label(&mut app);
    assert_eq!((text.weight, text.text.as_str()), (700, "typed"));
    undo(&mut app);
    let text = text_of_label(&mut app);
    assert_eq!((text.weight, text.text.as_str()), (400, "typed"));
    undo(&mut app);
    assert_eq!(text_of_label(&mut app).text, words().new_text);

    // The same for a number field of the label and "Turn label".
    key(&mut app, "escape");
    fill(&mut app, &mm(s.width), "80");
    press_words(&mut app, s.turn_label);
    let size = |app: &Headless| [value(app, &mm(s.width)), value(app, &mm(s.height))];
    assert_eq!(size(&app), ["60", "80"]);
    undo(&mut app);
    assert_eq!(size(&app), ["80", "60"]);
    undo(&mut app);
    assert_eq!(size(&app), ["100", "60"]);
}

#[test]
fn switching_unit_to_inches_converts_without_marking_unsaved_persists_and_saves_mm() {
    use barchasb_app::texts::PERSIAN;
    use barchasb_app::unit::Unit;

    let own = scratch();
    let file = own.join("units.json");
    let storage = MemoryStorage::new([("language".to_string(), "en".to_string())]);
    let mut app = start_keeping(storage.clone());
    let s = &words().settings;
    save_as(&mut app, &file);
    assert!(!marked(&app));

    // Switch to inch: 100 x 60 mm displays in inches, label stays clean and exact.
    press(&mut app, s.inch);
    let w_in = with_unit(words(), s.width, Unit::Inch);
    let h_in = with_unit(words(), s.height, Unit::Inch);
    let g_in = with_unit(words(), s.gap, Unit::Inch);
    assert_eq!(value(&app, &w_in), "3.937");
    assert_eq!(value(&app, &h_in), "2.362");

    // Focusing and leaving length fields without typing must not mark unsaved or round mm.
    app.type_text(&format!("label:{w_in}"), "").unwrap();
    app.submit(&format!("label:{w_in}")).unwrap();
    app.type_text(&format!("label:{h_in}"), "").unwrap();
    key(&mut app, "tab");
    app.wait(Duration::from_millis(200)).unwrap();
    assert!(!marked(&app), "focus/blur without typing marked unsaved");
    assert_eq!(label_in(&file).width_mm, 100.0);

    // 25.4 mm shows as 1 in; typing 2 saves 50.8 mm.
    set(&mut app, &w_in, "1");
    assert_eq!(value(&app, &w_in), "1");
    assert_eq!(now(&mut app).width_mm, 25.4);
    set(&mut app, &w_in, "2");
    let saved = now(&mut app);
    assert!((saved.width_mm - 50.8).abs() < 1e-3, "{}", saved.width_mm);

    // Verify all object length fields use inches while Size (pt) & Line spacing stay unchanged.
    add(&mut app, Text);
    assert!(
        app.screen()
            .matches(&format!("label:{}", with_unit(words(), s.x, Unit::Inch)))
            .unwrap()
    );
    assert!(
        app.screen()
            .matches(&format!("label:{}", with_unit(words(), s.y, Unit::Inch)))
            .unwrap()
    );
    assert!(app.screen().matches(&format!("label:{}", s.size)).unwrap());
    assert!(
        app.screen()
            .matches(&format!("label:{}", s.line_spacing))
            .unwrap()
    );
    add(&mut app, Rectangle);
    assert!(
        app.screen()
            .matches(&format!("label:{}", with_unit(words(), s.line, Unit::Inch)))
            .unwrap()
    );
    assert!(
        app.screen()
            .matches(&format!(
                "label:{}",
                with_unit(words(), s.corner, Unit::Inch)
            ))
            .unwrap()
    );
    // Also check gap in inches on label settings.
    key(&mut app, "escape");
    assert!(app.screen().matches(&format!("label:{g_in}")).unwrap());

    // Persian labels use (اینچ).
    press_words(&mut app, words().other_language);
    let ps = &PERSIAN.settings;
    let pw_in = with_unit(&PERSIAN, ps.width, Unit::Inch);
    see(&mut app, &pw_in);
    press_words(&mut app, PERSIAN.other_language);
    see(&mut app, &w_in);

    // Unit persists across restart.
    wait(&mut app, "unit stored", |_| {
        storage.entries().get("unit").map(String::as_str) == Some("in")
    });
    drop(app);
    let app = start_keeping(storage);
    assert!(app.screen().matches(&format!("label:{w_in}")).unwrap());
}
