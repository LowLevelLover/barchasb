//! The window for a new label, own sizes and designs. The designs are files of the
//! user, one folder for this whole test program: so these tests run one after
//! another and begin without any.

use std::path::{Path, PathBuf};
use std::time::Duration;

use barchasb_app::objects::ObjectType::{Line, Qr, Rectangle};
use barchasb_app::unit::Unit;
use nsh_testing::{Headless, MemoryStorage};

use crate::common::folder;
use crate::helpers::*;

fn designs() -> PathBuf {
    folder().join("data/barchasb/designs")
}

fn design_file(name: &str) -> PathBuf {
    designs().join(format!("{name}.barchasb"))
}

fn in_dialog(selector: &str) -> String {
    format!("role:dialog >> {selector}")
}

/// Presses **New** and waits for the window.
fn open_new(app: &mut Headless) {
    press(app, words().top_bar.new);
    wait(app, "a window", |app| {
        app.shows(words().unsaved.title) || app.shows(words().new_label.empty)
    });
    if app.shows(words().unsaved.title) {
        press_words(app, words().unsaved.discard);
    }
    see(app, words().new_label.empty);
}

fn window_gone(app: &mut Headless) {
    gone(app, &format!("text:{}", words().new_label.common_sizes));
}

fn take_empty(app: &mut Headless) {
    press_words(app, words().new_label.empty);
    window_gone(app);
}

fn field(name: &str) -> String {
    in_dialog(&format!("label:{name}"))
}

fn dialog_value(app: &Headless, name: &str) -> String {
    let text = app.screen().input_text(&field(name)).unwrap();
    text.unwrap_or_default().to_string()
}

fn dialog_fill(app: &mut Headless, name: &str, value: &str) {
    // The field that was typed in before is left first, and takes its number:
    // that fills the other fields again. A user is slower than that; here it
    // can come after the first keys, and undo them.
    app.clear(&field(name)).unwrap();
    let words = &words().settings;
    rest(app, "the other fields", |app| {
        [words.width, words.height, words.gap].map(|name| dialog_value(app, &mm(name)))
    });
    app.clear(&field(name)).unwrap();
    app.type_text(&field(name), value).unwrap();
}

/// Leaves the field that is being typed in.
fn tab(app: &mut Headless) {
    key(app, "tab");
}

fn size_text(width: f32, height: f32) -> String {
    (words().new_label.size)(width, height, Unit::Mm)
}

/// Width, height and gap of the label, from its settings. Nothing is selected.
fn label_size(app: &Headless) -> [String; 3] {
    let s = &words().settings;
    [s.width, s.height, s.gap].map(|name| value(app, &mm(name)))
}

fn give_name(app: &mut Headless, name: &str, button: &str) {
    let input = field(words().naming.name);
    app.clear(&input).unwrap();
    app.type_text(&input, name).unwrap();
    app.press(&format!("role:dialog >> role:button[{button}]"))
        .unwrap();
}

fn name_window_gone(app: &mut Headless) {
    gone(app, &format!("label:{}", words().naming.name));
}

fn save_design(app: &mut Headless, name: &str, button: &str) {
    press(app, words().top_bar.save_as);
    press(app, words().top_bar.save_as_design);
    give_name(app, name, button);
    name_window_gone(app);
    let file = design_file(name);
    wait(app, "the design", |_| file.is_file());
}

fn save_size(app: &mut Headless, name: &str, button: &str) {
    press_words(app, words().settings.save_size);
    give_name(app, name, button);
    name_window_gone(app);
}

/// A design opens once it is read: its card then says the size under the name.
fn design_ready(app: &mut Headless, name: &str) {
    let card = format!("role:button[/^{} .*×/]", regex::escape(name));
    app.wait_for_within(&card, WAIT)
        .unwrap_or_else(|error| panic!("{name}: {error}"));
}

fn open_design(app: &mut Headless, name: &str) {
    design_ready(app, name);
    press_words(app, name);
    window_gone(app);
}

fn shipped(name: &str) -> barchasb::label::Label {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../designs")
        .join(format!("{name}.json"));
    serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap()
}

#[test]
fn ctrl_n_and_enter_give_an_empty_label_in_the_last_used_size() {
    let _one = own_designs();
    let mut app = start();
    let made = |app: &mut Headless, size: [&str; 3]| {
        window_gone(app);
        assert_eq!(label_size(app), size);
        assert!(!marked(app));
        assert!(app.shows(words().top_bar.untitled));
    };
    key(&mut app, "ctrl+n");
    see(&mut app, words().new_label.empty);
    key(&mut app, "enter");
    made(&mut app, ["100", "60", "2"]);
    key(&mut app, "ctrl+n");
    see(&mut app, words().new_label.empty);
    // The width has the focus, with its text selected. Without a screen, Tab
    // does not select the text of the next field: see R17 of the real window.
    app.press_char("5").unwrap();
    app.press_char("0").unwrap();
    let s = &words().settings;
    let (h_f, g_f) = (mm(s.height), mm(s.gap));
    dialog_fill(&mut app, &h_f, "30");
    dialog_fill(&mut app, &g_f, "3");
    app.submit(&field(&g_f)).unwrap();
    made(&mut app, ["50", "30", "3"]);
    key(&mut app, "ctrl+n");
    see(&mut app, words().new_label.empty);
    key(&mut app, "enter");
    made(&mut app, ["50", "30", "3"]);
    let label = now(&mut app);
    assert_eq!(
        (
            label.width_mm,
            label.height_mm,
            label.gap_mm,
            label.rotation
        ),
        (50.0, 30.0, 3.0, 0)
    );
}

#[test]
fn a_common_size_fills_the_fields_and_a_typed_one_is_corrected() {
    let _one = own_designs();
    let mut app = start();
    let s = &words().settings;
    let (w_f, h_f) = (mm(s.width), mm(s.height));
    open_new(&mut app);
    press_words(&mut app, &size_text(76.0, 50.0));
    assert_eq!(dialog_value(&app, &w_f), "76");
    assert_eq!(dialog_value(&app, &h_f), "50");
    take_empty(&mut app);
    assert_eq!(label_size(&app), ["76", "50", "2"]);

    open_new(&mut app);
    assert_eq!(dialog_value(&app, &w_f), "76");
    for (typed, shown) in [("500", "108"), ("abc", "108"), ("", "108")] {
        dialog_fill(&mut app, &w_f, typed);
        tab(&mut app);
        assert_eq!(dialog_value(&app, &w_f), shown, "{typed:?}");
    }
    take_empty(&mut app);
    assert_eq!(label_size(&app), ["108", "50", "2"]);
}

#[test]
fn enter_after_a_typed_number_or_a_size_makes_the_label() {
    let _one = own_designs();
    let mut app = start();
    let s = &words().settings;
    let w_f = mm(s.width);
    open_new(&mut app);
    dialog_fill(&mut app, &w_f, "500");
    app.submit(&field(&w_f)).unwrap();
    window_gone(&mut app);
    assert_eq!(label_size(&app), ["108", "60", "2"]);

    open_new(&mut app);
    press_words(&mut app, &size_text(76.0, 50.0));
    key(&mut app, "enter");
    window_gone(&mut app);
    assert_eq!(label_size(&app), ["76", "50", "2"]);
}

#[test]
fn an_own_size_is_there_after_a_restart_turned_as_it_was_until_it_is_deleted() {
    let _one = own_designs();
    let storage = MemoryStorage::new([("language".to_string(), "en".to_string())]);
    let mut app = start_keeping(storage.clone());
    let s = &words().settings;
    let name = "رول مغازه";
    set_number(&mut app, &mm(s.width), "101");
    set_number(&mut app, &mm(s.height), "63.5");
    press_words(&mut app, s.turn_label);
    let turned = now(&mut app);
    assert_eq!((turned.width_mm, turned.height_mm), (63.5, 101.0));
    assert!(turned.rotation > 0);
    save_size(&mut app, name, words().naming.save);
    wait(&mut app, "the size in the storage", |_| {
        storage.entries().values().any(|value| value.contains(name))
    });
    drop(app);

    let mut app = start_keeping(storage);
    assert_eq!(label_size(&app), ["100", "60", "2"]);
    open_new(&mut app);
    see(&mut app, words().new_label.own_sizes);
    press_words(&mut app, name);
    take_empty(&mut app);
    let again = now(&mut app);
    assert_eq!(
        (
            again.width_mm,
            again.height_mm,
            again.gap_mm,
            again.rotation
        ),
        (63.5, 101.0, 2.0, turned.rotation)
    );
    open_new(&mut app);
    press_words(&mut app, name);
    dialog_fill(&mut app, &mm(s.height), "90");
    app.submit(&field(&mm(s.height))).unwrap();
    window_gone(&mut app);
    let other = now(&mut app);
    assert_eq!(
        (other.width_mm, other.height_mm, other.rotation),
        (63.5, 90.0, 0)
    );

    open_new(&mut app);
    press(&mut app, &(words().new_label.delete_size)(name));
    gone(&mut app, &format!("text:{name}"));
    // It is deleted at once, without a question.
    assert!(!app.shows(words().new_label.delete_body));
    app.back().unwrap();
    window_gone(&mut app);
    open_new(&mut app);
    assert!(!app.shows(name));
    assert!(!app.shows(words().new_label.own_sizes));
}

#[test]
fn a_second_size_with_the_same_name_replaces_the_first() {
    let _one = own_designs();
    let mut app = start();
    let naming = &words().naming;
    save_size(&mut app, "shop", naming.save);
    set_number(&mut app, &mm(words().settings.width), "80");
    press_words(&mut app, words().settings.save_size);
    see(&mut app, naming.name);
    assert!(!app.shows(naming.taken));
    let save = format!("role:dialog >> role:button[{}]", naming.save);
    // Without a name there is nothing to save.
    assert!(!app.screen().enabled(&save).unwrap());
    app.type_text(&field(naming.name), "   ").unwrap();
    assert!(!app.screen().enabled(&save).unwrap());
    app.clear(&field(naming.name)).unwrap();
    app.type_text(&field(naming.name), "shop").unwrap();
    see(&mut app, naming.taken);
    app.press(&format!("role:dialog >> role:button[{}]", naming.replace))
        .unwrap();
    name_window_gone(&mut app);

    open_new(&mut app);
    assert_eq!(app.screen().count("text:shop").unwrap(), 1);
    press_words(&mut app, "shop");
    assert_eq!(dialog_value(&app, &mm(words().settings.width)), "80");
}

#[test]
fn a_ready_made_design_opens_as_a_new_label() {
    let _one = own_designs();
    let mut app = start();
    let name = (words().new_label.designs)("price-tag").unwrap();
    open_new(&mut app);
    open_design(&mut app, name);
    see(&mut app, words().top_bar.untitled);
    assert!(!marked(&app));
    assert_eq!(label_size(&app), ["50", "30", "2"]);
    // It has no file, so Save asks for one.
    app.on_save_dialog(None).unwrap();
    key(&mut app, "ctrl+s");
    wait(&mut app, "question for a file", |app| {
        format!("{:?}", app.screen().file_requests()).contains(words().files.new_name)
    });
    let label = now(&mut app);
    assert_eq!(label.objects.len(), shipped("price-tag.en").objects.len());
}

#[test]
fn a_saved_design_opens_with_the_same_objects_and_stays_as_it_is() {
    let _one = own_designs();
    let mut app = start();
    for name in ["mine", "قیمت 2.5 کیلو"] {
        open_new(&mut app);
        take_empty(&mut app);
        add(&mut app, Qr);
        save_as(&mut app, &scratch().join("mine.json"));
        add(&mut app, Line);
        save_design(&mut app, name, words().naming.save);
        // The label keeps its file name and its mark.
        assert!(app.shows("mine.json"));
        assert!(marked(&app));
        let before = std::fs::read(design_file(name)).unwrap();

        open_new(&mut app);
        open_design(&mut app, name);
        assert!(!marked(&app));
        see(&mut app, words().top_bar.untitled);
        let file = scratch().join("opened.json");
        add(&mut app, Rectangle);
        save_as(&mut app, &file);
        assert_eq!(kinds(&label_in(&file)), [Qr, Line, Rectangle]);
        assert_eq!(std::fs::read(design_file(name)).unwrap(), before);
    }
}

#[test]
fn a_design_keeps_its_list_and_opens_without_it_when_it_is_gone() {
    let _one = own_designs();
    let own = scratch();
    std::fs::write(
        own.join("products.csv"),
        "name,price\nSaffron,125\nTea,32\n",
    )
    .unwrap();
    let json = own.join("products.json");
    std::fs::write(
        &json,
        r#"{"width_mm":100,"height_mm":60,"gap_mm":2,"list":{"file":"products.csv"},"objects":[
            {"type":"text","x_mm":5,"y_mm":5,"width_mm":50,"height_mm":10,"text":"{name}","size_pt":14}]}"#,
    )
    .unwrap();
    let mut app = start_with(Some(&json), &[("language", "en")]);
    see(&mut app, "products.json");
    save_design(&mut app, "listed", words().naming.save);

    open_new(&mut app);
    open_design(&mut app, "listed");
    press_words(&mut app, words().top_bar.list);
    see(&mut app, "Saffron");
    let label = now(&mut app);
    assert!(label.list.unwrap().file.ends_with("products.csv"));

    std::fs::remove_file(own.join("products.csv")).unwrap();
    open_new(&mut app);
    take_empty(&mut app);
    open_new(&mut app);
    design_ready(&mut app, "listed");
    press_words(&mut app, "listed");
    see(&mut app, words().files.problem);
    app.wait_for_within("text:/products.csv/", WAIT).unwrap();
    press_words(&mut app, words().files.ok);
    gone(&mut app, &format!("text:{}", words().files.problem));
    assert!(!marked(&app));
    assert!(
        app.screen().matches("id:list").unwrap(),
        "the list is shown"
    );
}

#[test]
fn the_same_name_again_replaces_the_design_and_a_slash_writes_nothing() {
    let _one = own_designs();
    let mut app = start();
    add(&mut app, Qr);
    save_design(&mut app, "mine", words().naming.save);
    add(&mut app, Line);
    press(&mut app, words().top_bar.save_as);
    press(&mut app, words().top_bar.save_as_design);
    app.type_text(&field(words().naming.name), "mine").unwrap();
    see(&mut app, words().naming.taken);
    app.press(&format!(
        "role:dialog >> role:button[{}]",
        words().naming.replace
    ))
    .unwrap();
    name_window_gone(&mut app);
    open_new(&mut app);
    open_design(&mut app, "mine");
    assert_eq!(kinds(&now(&mut app)), [Qr, Line]);

    for name in ["a/b", ".hidden", "../up"] {
        press(&mut app, words().top_bar.save_as);
        press(&mut app, words().top_bar.save_as_design);
        give_name(&mut app, name, words().naming.save);
        app.wait_for_within(
            "text:/must not be empty, begin with a point or hold a slash/",
            WAIT,
        )
        .unwrap();
        app.back().unwrap();
        name_window_gone(&mut app);
    }
    let saved: Vec<_> = std::fs::read_dir(designs())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(saved, ["mine.barchasb"]);
    assert!(!folder().join("data/barchasb/up.barchasb").exists());
}

#[test]
fn an_own_design_is_deleted_after_a_question_and_a_broken_one_says_why() {
    let _one = own_designs();
    let mut app = start();
    let n = &words().new_label;
    add(&mut app, Qr);
    save_design(&mut app, "good", words().naming.save);
    std::fs::write(design_file("rubbish"), "rubbish").unwrap();
    std::fs::write(design_file("torn"), "PK and nothing more").unwrap();
    open_new(&mut app);
    let price_tag = (n.designs)("price-tag").unwrap();
    see(&mut app, price_tag);
    wait(&mut app, "why the two cannot be opened", |app| {
        app.screen().match_texts("text:/not valid/").unwrap().len() == 2
    });
    app.wait(Duration::from_millis(1000)).unwrap();
    let why = app.screen().match_texts("text:/not valid/").unwrap();
    assert_eq!(why.len(), 2, "{why:?}");
    // Ready-made designs cannot be deleted.
    let ask = |name: &str| format!("label:{}", (n.delete_design)(name));
    assert!(!app.screen().matches(&ask(price_tag)).unwrap());
    assert!(!app.screen().matches(&ask("price-tag.en")).unwrap());

    app.press(&ask("good")).unwrap();
    see(&mut app, &(n.delete_question)("good"));
    see(&mut app, n.delete_body);
    // **Cancel** has the focus: one Enter too much deletes nothing.
    key(&mut app, "enter");
    gone(&mut app, &format!("text:{}", n.delete_body));
    assert!(design_file("good").is_file());

    app.press(&ask("good")).unwrap();
    see(&mut app, n.delete_body);
    press_words(&mut app, n.cancel);
    gone(&mut app, &format!("text:{}", n.delete_body));
    assert!(design_file("good").is_file());

    for name in ["rubbish", "torn"] {
        app.press(&ask(name)).unwrap();
        press_words(&mut app, n.delete);
        gone(&mut app, &ask(name));
        assert!(!design_file(name).exists(), "{name}");
        // The window for a new label stays.
        assert!(app.shows(n.empty));
    }
    open_design(&mut app, "good");
    assert_eq!(kinds(&now(&mut app)), [Qr]);
}

const PERSIAN_LETTERS: std::ops::RangeInclusive<char> = 'آ'..='ی';

#[test]
fn each_window_shows_the_designs_of_its_language() {
    let _one = own_designs();
    let kinds_of = [
        "price-tag",
        "shelf-label",
        "food",
        "address",
        "asset-tag",
        "box-label",
    ];
    for (code, texts) in [
        ("en", &barchasb_app::texts::ENGLISH),
        ("fa", &barchasb_app::texts::PERSIAN),
    ] {
        let mut app = start_with(None, &[("language", code)]);
        let other = if code == "en" {
            &barchasb_app::texts::PERSIAN
        } else {
            &barchasb_app::texts::ENGLISH
        };
        for kind in kinds_of {
            key(&mut app, "ctrl+n");
            see(&mut app, texts.new_label.empty);
            let name = (texts.new_label.designs)(kind).unwrap();
            for each in kinds_of {
                see(&mut app, (texts.new_label.designs)(each).unwrap());
                let foreign = (other.new_label.designs)(each).unwrap();
                assert!(!app.shows(foreign), "{code}: {foreign}");
            }
            design_ready(&mut app, name);
            app.press(&format!("text:{name}")).unwrap();
            gone(&mut app, &format!("text:{}", texts.new_label.common_sizes));
            let file = scratch().join("design.json");
            app.on_save_dialog(Some(file.clone())).unwrap();
            app.press(&format!("label:{}", texts.top_bar.save)).unwrap();
            wait(&mut app, "the file", |_| file.is_file());
            let words: String = label_in(&file).objects.iter().map(text_of).collect();
            let persian = words.chars().any(|c| PERSIAN_LETTERS.contains(&c));
            assert_eq!(persian, code == "fa", "{kind}: {words}");
        }
    }
}

#[test]
fn new_asks_about_changes_first_and_drops_nothing_until_a_choice() {
    let _one = own_designs();
    let mut app = start();
    add(&mut app, Qr);
    press(&mut app, words().top_bar.new);
    see(&mut app, words().unsaved.title);
    press_words(&mut app, words().unsaved.cancel);
    gone(&mut app, &format!("text:{}", words().unsaved.title));
    app.wait(Duration::from_millis(300)).unwrap();
    assert!(!app.shows(words().new_label.empty));
    assert!(marked(&app));
    press(&mut app, words().top_bar.new);
    press_words(&mut app, words().unsaved.discard);
    see(&mut app, words().new_label.empty);
    app.back().unwrap();
    window_gone(&mut app);
    assert!(marked(&app));
    assert_eq!(kinds(&now(&mut app)), [Qr]);
}

#[test]
fn delete_and_undo_do_nothing_under_the_new_windows() {
    let _one = own_designs();
    let mut app = start();
    add(&mut app, Qr);
    add(&mut app, Line);
    let keys = |app: &mut Headless| {
        for keys in ["delete", "backspace", "ctrl+z"] {
            key(app, keys);
        }
    };
    open_new(&mut app);
    tab(&mut app);
    tab(&mut app);
    tab(&mut app);
    keys(&mut app);
    app.back().unwrap();
    window_gone(&mut app);
    assert_eq!(kinds(&now(&mut app)), [Qr, Line]);
    // The line is still selected, so without a window the key removes it.
    key(&mut app, "delete");
    assert_eq!(kinds(&now(&mut app)), [Qr]);
    press(&mut app, words().top_bar.save_as);
    press(&mut app, words().top_bar.save_as_design);
    see(&mut app, words().naming.name);
    tab(&mut app);
    keys(&mut app);
    app.back().unwrap();
    name_window_gone(&mut app);
    assert_eq!(kinds(&now(&mut app)), [Qr]);
}

#[test]
fn the_window_works_when_the_designs_cannot_be_listed() {
    let _one = own_designs();
    std::fs::create_dir_all(designs().parent().unwrap()).unwrap();
    std::fs::write(designs(), "not a folder").unwrap();
    let mut app = start();
    open_new(&mut app);
    app.wait_for_within("text:/Could not read/", WAIT).unwrap();
    press_words(&mut app, &size_text(50.0, 30.0));
    take_empty(&mut app);
    assert_eq!(label_size(&app), ["50", "30", "2"]);
    std::fs::remove_file(designs()).unwrap();
}

#[test]
fn new_label_dialog_shows_and_accepts_inches_for_fields_sizes_and_cards() {
    let _one = own_designs();
    let mut app = start();
    let s = &words().settings;
    save_size(&mut app, "my-inch", words().naming.save);
    press(&mut app, s.inch);

    open_new(&mut app);
    let w_in = with_unit(words(), s.width, Unit::Inch);
    let h_in = with_unit(words(), s.height, Unit::Inch);
    let g_in = with_unit(words(), s.gap, Unit::Inch);
    see(&mut app, &w_in);
    see(&mut app, &h_in);
    see(&mut app, &g_in);
    // Common size 100 x 60 mm and My size 100 x 60 mm show in inches.
    let size_in = (words().new_label.size)(100.0, 60.0, Unit::Inch);
    see(&mut app, &size_in);
    // Ready-made price-tag design (50 x 30 mm) shows its card dimensions in inches.
    let card_in = (words().new_label.size)(50.0, 30.0, Unit::Inch);
    see(&mut app, &card_in);

    // Typing 2 x 1 in creates a 50.8 x 25.4 mm label.
    app.clear(&field(&w_in)).unwrap();
    app.type_text(&field(&w_in), "2").unwrap();
    app.clear(&field(&h_in)).unwrap();
    app.type_text(&field(&h_in), "1").unwrap();
    app.submit(&field(&h_in)).unwrap();
    window_gone(&mut app);
    let created = now(&mut app);
    assert!(
        (created.width_mm - 50.8).abs() < 1e-3,
        "{}",
        created.width_mm
    );
    assert!(
        (created.height_mm - 25.4).abs() < 1e-3,
        "{}",
        created.height_mm
    );
}
