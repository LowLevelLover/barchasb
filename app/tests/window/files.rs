//! New, open, save, `.barchasb` files, the question about unsaved changes and
//! closing.

use std::path::Path;
use std::time::Duration;

use barchasb_app::objects::ObjectType::{self, Ean13, Image, Line, Qr, Text};
use nsh_core::file_dialog::FileRequest;
use nsh_testing::Headless;

use crate::common::repository;
use crate::helpers::*;

fn title() -> &'static str {
    words().unsaved.title
}

fn open(app: &mut Headless, path: &Path) {
    app.on_open_dialog(vec![path.to_path_buf()]).unwrap();
    press(app, words().top_bar.open);
}

#[test]
fn save_save_again_without_a_question_save_as_and_open() {
    let mut app = start();
    let one = scratch().join("one.json");
    let two = one.with_file_name("two.json");
    see(&mut app, words().top_bar.untitled);
    assert!(!marked(&app));
    add(&mut app, Qr);
    wait_marked(&mut app);
    app.on_save_dialog(Some(one.clone())).unwrap();
    press(&mut app, words().top_bar.save);
    see(&mut app, "one.json");
    wait(&mut app, "saved label", |_| one.is_file());
    assert_eq!(count(&label_in(&one)), 1);
    assert!(!marked(&app));

    add(&mut app, Line);
    wait_marked(&mut app);
    // Without a question: the window for a file would give no path now.
    app.on_save_dialog(None).unwrap();
    press(&mut app, words().top_bar.save);
    wait(&mut app, "second save", |_| count(&label_in(&one)) == 2);

    save_as(&mut app, &two);
    // The copy of an old JSON file is of the new kind, unless the user says otherwise.
    let asked: Vec<_> = app
        .screen()
        .file_requests()
        .iter()
        .filter_map(|request| match request {
            FileRequest::SaveDialog(dialog) => Some(format!("{dialog:?}")),
            _ => None,
        })
        .collect();
    assert_eq!(asked.len(), 2, "{asked:?}");
    assert!(asked[1].contains("one.barchasb"), "{}", asked[1]);
    assert_eq!(count(&label_in(&two)), 2);

    press(&mut app, words().top_bar.new);
    press_words(&mut app, words().new_label.empty);
    see(&mut app, words().top_bar.untitled);
    open(&mut app, &two);
    see(&mut app, "two.json");
    assert!(!marked(&app));
    app.on_save_dialog(None).unwrap();
    let again = one.with_file_name("again.json");
    save_as(&mut app, &again);
    assert_eq!(kinds(&label_in(&again)), [Qr, Line]);
}

fn wait_marked(app: &mut Headless) {
    app.wait_for_within(&format!("label:{}", words().top_bar.unsaved), WAIT)
        .unwrap();
}

#[test]
fn a_text_still_being_typed_is_saved() {
    let mut app = start();
    add(&mut app, Qr);
    let data = format!("label:{}", words().settings.data);
    app.clear(&data).unwrap();
    app.type_text(&data, "typed").unwrap();
    let file = scratch().join("typed.json");
    app.on_save_dialog(Some(file.clone())).unwrap();
    press(&mut app, words().top_bar.save);
    see(&mut app, "typed.json");
    wait(&mut app, "saved label", |_| file.is_file());
    assert_eq!(text_of(&label_in(&file).objects[0]), "typed");
}

#[test]
fn the_old_example_opens_and_draws() {
    let mut app = start();
    open(&mut app, &repository().join("examples/test-label.json"));
    see(&mut app, "test-label.json");
    app.wait(Duration::from_millis(500)).unwrap();
    let errors: Vec<String> = app
        .screen()
        .texts()
        .iter()
        .filter(|text| text.contains("This "))
        .map(|text| text.to_string())
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    let copy = scratch().join("copy.json");
    save_as(&mut app, &copy);
    assert_eq!(count(&label_in(&copy)), 5);
}

#[test]
fn a_file_that_cannot_be_opened_shows_why_and_keeps_the_label() {
    let mut app = start();
    let own = scratch();
    std::fs::write(own.join("broken.json"), "not a label").unwrap();
    add(&mut app, Qr);
    let good = own.join("good.json");
    save_as(&mut app, &good);
    open(&mut app, &own.join("broken.json"));
    see(&mut app, words().files.problem);
    app.wait_for_within("text:/not valid/", WAIT).unwrap();
    press_words(&mut app, words().files.ok);
    gone(&mut app, &format!("text:{}", words().files.problem));
    see(&mut app, "good.json");
    let copy = own.join("copy.json");
    save_as(&mut app, &copy);
    assert_eq!(kinds(&label_in(&copy)), [Qr]);
}

#[test]
fn the_question_about_unsaved_changes_cancel_and_escape_keep_the_label() {
    for way in ["New", "Open"] {
        let mut app = start();
        add(&mut app, Qr);
        app.on_open_dialog(vec![repository().join("examples/test-label.json")])
            .unwrap();
        let act = if way == "New" {
            words().top_bar.new
        } else {
            words().top_bar.open
        };
        press(&mut app, act);
        see(&mut app, title());
        press_words(&mut app, words().unsaved.cancel);
        gone(&mut app, &format!("text:{}", title()));
        press(&mut app, words().top_bar.new);
        see(&mut app, title());
        app.back().unwrap();
        gone(&mut app, &format!("text:{}", title()));
        assert!(marked(&app), "{way}");
        let copy = scratch().join("kept.json");
        save_as(&mut app, &copy);
        assert_eq!(kinds(&label_in(&copy)), [Qr], "{way}");
    }
}

#[test]
fn dont_save_gives_the_changes_up() {
    let mut app = start();
    add(&mut app, Qr);
    open(&mut app, &repository().join("examples/test-label.json"));
    see(&mut app, title());
    press_words(&mut app, words().unsaved.discard);
    see(&mut app, "test-label.json");
    assert!(!marked(&app));
}

#[test]
fn save_in_the_question_saves_first() {
    let mut app = start();
    add(&mut app, Qr);
    let first = scratch().join("first.json");
    app.on_save_dialog(Some(first.clone())).unwrap();
    press(&mut app, words().top_bar.new);
    see(&mut app, title());
    press_words(&mut app, words().unsaved.save);
    // The window for a new label comes after the save has ended.
    see(&mut app, words().new_label.empty);
    press_words(&mut app, words().new_label.empty);
    see(&mut app, words().top_bar.untitled);
    assert_eq!(count(&label_in(&first)), 1);
}

#[test]
fn save_then_cancel_in_the_file_window_closes_nothing() {
    let mut app = start();
    add(&mut app, Qr);
    app.on_save_dialog(None).unwrap();
    press(&mut app, words().top_bar.new);
    press_words(&mut app, words().unsaved.save);
    wait(&mut app, "the file window", |app| {
        !app.screen().file_requests().is_empty()
    });
    app.wait(Duration::from_millis(300)).unwrap();
    assert!(marked(&app));
    for text in [title(), words().new_label.empty, words().files.problem] {
        assert!(!app.shows(text), "{text}");
    }
}

#[test]
fn a_failed_save_closes_nothing_and_shows_why() {
    let mut app = start();
    add(&mut app, Qr);
    app.on_save_dialog(Some("/no-such-folder/a.json".into()))
        .unwrap();
    press(&mut app, words().top_bar.new);
    press_words(&mut app, words().unsaved.save);
    app.wait_for_within("text:/Could not save \\/no-such-folder\\/a.json/", WAIT)
        .unwrap();
    press_words(&mut app, words().files.ok);
    gone(&mut app, &format!("text:{}", words().files.problem));
    assert!(marked(&app));
    assert!(!app.shows(words().new_label.empty));
}

#[test]
fn nothing_is_asked_after_undo_back_to_the_saved_label() {
    let mut app = start();
    add(&mut app, Qr);
    save_as(&mut app, &scratch().join("same.json"));
    set_number(&mut app, &mm(words().settings.x), "3");
    wait_marked(&mut app);
    press(&mut app, words().top_bar.undo);
    gone(&mut app, &format!("label:{}", words().top_bar.unsaved));
    press(&mut app, words().top_bar.new);
    see(&mut app, words().new_label.empty);
    assert!(!app.shows(title()));
}

fn closed(app: &mut Headless) -> bool {
    app.window_ids().unwrap().is_empty()
}

#[test]
fn closing_the_window_with_no_changes_just_closes_it() {
    let mut app = start();
    app.press_window_close("main").unwrap();
    assert!(closed(&mut app));
}

#[test]
fn closing_with_changes_asks_and_cancel_keeps_the_window() {
    let mut app = start();
    add(&mut app, Qr);
    app.press_window_close("main").unwrap();
    see(&mut app, title());
    press_words(&mut app, words().unsaved.cancel);
    gone(&mut app, &format!("text:{}", title()));
    app.wait(Duration::from_millis(500)).unwrap();
    assert!(!closed(&mut app));
    assert!(marked(&app));
    app.press_window_close("main").unwrap();
    // The window can be gone before the press is answered.
    let _ = app.press(&format!("text:{}", words().unsaved.discard));
    until(&mut app, "closed window", closed);
}

#[test]
fn save_saves_and_closes_and_a_failed_save_keeps_the_window_open() {
    let mut app = start();
    add(&mut app, Qr);
    let file = scratch().join("closing.json");
    app.on_save_dialog(Some(file.clone())).unwrap();
    app.press_window_close("main").unwrap();
    let _ = app.press(&format!("text:{}", words().unsaved.save));
    until(&mut app, "closed window", closed);
    assert_eq!(count(&label_in(&file)), 1);

    let mut app = start();
    add(&mut app, Qr);
    let taken = scratch().join("taken.json");
    std::fs::create_dir(&taken).unwrap();
    app.on_save_dialog(Some(taken)).unwrap();
    app.press_window_close("main").unwrap();
    press_words(&mut app, words().unsaved.save);
    app.wait_for_within("text:/Could not save/", WAIT).unwrap();
    app.wait(Duration::from_millis(500)).unwrap();
    assert!(!closed(&mut app));
    assert!(marked(&app));
}

#[test]
fn each_button_asks_for_the_right_kind_of_file() {
    let mut app = start();
    app.on_open_dialog(vec![]).unwrap();
    app.on_save_dialog(None).unwrap();
    let labels = words().files.label_files;
    let pictures = words().files.pictures;
    let new_name = words().files.new_name;
    for (button, open_window, wanted) in [
        (words().top_bar.open, true, vec![labels, "barchasb", "json"]),
        (
            words().top_bar.save,
            false,
            vec![labels, "barchasb", "json", new_name],
        ),
        (
            words().top_bar.save_as,
            false,
            vec![labels, "barchasb", "json", new_name],
        ),
        (
            "image",
            true,
            vec![pictures, "png", "jpg", "jpeg", "bmp", "gif", "webp", "svg"],
        ),
    ] {
        let before = app.screen().file_requests().len();
        match button {
            "image" => add(&mut app, Image),
            name if name == words().top_bar.save_as => {
                press(&mut app, name);
                press(&mut app, words().top_bar.save_as_file);
            }
            name => press(&mut app, name),
        }
        let end = std::time::Instant::now() + WAIT;
        while app.screen().file_requests().len() == before {
            assert!(std::time::Instant::now() < end, "{button}: no file window");
            app.wait(Duration::from_millis(10)).unwrap();
        }
        let request = &app.screen().file_requests()[before];
        assert_eq!(
            matches!(request, FileRequest::OpenDialog(_)),
            open_window,
            "{button}: {request:?}"
        );
        let request = format!("{request:?}");
        for part in wanted {
            assert!(
                request.contains(part),
                "{button}: {part} is not in {request}"
            );
        }
        // The file window is answered, and the buttons are on again.
        until_on(&mut app, &format!("label:{}", words().top_bar.new));
    }
}

#[test]
fn a_saved_label_with_a_picture_opens_when_the_app_is_started_with_it() {
    let mut app = start();
    let path = scratch().join("برچسب من.barchasb");
    let picture = repository().join("app/icons/32x32.png");
    add(&mut app, Qr);
    app.on_open_dialog(vec![picture.clone()]).unwrap();
    add(&mut app, Image);
    app.wait_for_within(&format!("text:{}", words().settings.replace_picture), WAIT)
        .unwrap();
    save_as(&mut app, &path);

    let file = std::fs::read(&path).unwrap();
    assert_eq!(&file[30..60], b"mimetypeapplication/x-barchasb");
    let bytes = std::fs::read(&picture).unwrap();
    // The picture is in it as it was, not as text.
    assert!(file.windows(bytes.len()).any(|part| part == bytes));
    drop(app);

    let mut second = start_with(Some(&path), &[("language", "en")]);
    see(&mut second, "برچسب من.barchasb");
    assert!(!marked(&second));
    // Save goes into the same file, without a question.
    add(&mut second, Line);
    second.on_save_dialog(None).unwrap();
    press(&mut second, words().top_bar.save);
    wait(&mut second, "save", |_| count(&label_in(&path)) == 3);
    assert_eq!(kinds(&label_in(&path)), [Qr, Image, Line]);
    assert!(second.screen().file_requests().is_empty());
}

#[test]
fn a_label_that_the_app_is_started_with_finds_the_list_beside_it() {
    let own = scratch();
    std::fs::write(
        own.join("products.csv"),
        "name,price\nSaffron,125\nTea,32\n",
    )
    .unwrap();
    std::fs::write(
        own.join("products.json"),
        r#"{"width_mm":100,"height_mm":60,"gap_mm":2,"objects":[],"list":{"file":"products.csv"}}"#,
    )
    .unwrap();
    let path = own.join("products.barchasb");
    let label = label_in(&own.join("products.json"));
    barchasb_app::commands::save_label(path.to_str().unwrap(), label).unwrap();
    std::fs::remove_file(own.join("products.json")).unwrap();

    let mut app = start_with(Some(&path), &[("language", "en")]);
    see(&mut app, "products.barchasb");
    press_words(&mut app, words().top_bar.list);
    see(&mut app, "Saffron");
    see(&mut app, "Tea");
    see(&mut app, &(words().list.rows)(2));
    assert_eq!(
        label_in(&path).list.unwrap().file,
        own.join("products.csv").to_str().unwrap()
    );
}

#[test]
fn starting_with_a_file_that_cannot_be_opened_shows_why_over_an_empty_label() {
    let path = scratch().join("broken.barchasb");
    std::fs::write(&path, "PK and nothing more").unwrap();
    let mut app = start_with(Some(&path), &[("language", "en")]);
    see(&mut app, words().files.problem);
    app.wait_for_within("text:/not valid/", WAIT).unwrap();
    press_words(&mut app, words().files.ok);
    gone(&mut app, &format!("text:{}", words().files.problem));
    see(&mut app, words().top_bar.untitled);
    assert!(!marked(&app));
}

/// The tools of the add bar, to be sure that each of them adds what it says.
#[test]
fn every_kind_of_object_can_be_added_and_is_drawn_without_an_error() {
    let mut app = start();
    for object_type in [Text, ObjectType::Code128, Qr, Ean13] {
        add(&mut app, object_type);
    }
    for object_type in [ObjectType::Rectangle, ObjectType::Ellipse, Line] {
        add(&mut app, object_type);
    }
    add(&mut app, ObjectType::Barcode);
    press(&mut app, "Code 39");
    app.on_open_dialog(vec![repository().join("app/icons/32x32.png")])
        .unwrap();
    add(&mut app, Image);
    app.wait_for_within(&format!("text:{}", words().settings.replace_picture), WAIT)
        .unwrap();
    app.wait(Duration::from_millis(500)).unwrap();
    let errors: Vec<String> = app
        .screen()
        .texts()
        .iter()
        .filter(|text| text.contains("This "))
        .map(|text| text.to_string())
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    let file = scratch().join("all.json");
    save_as(&mut app, &file);
    assert_eq!(
        kinds(&label_in(&file)),
        [
            Text,
            ObjectType::Code128,
            Qr,
            Ean13,
            ObjectType::Rectangle,
            ObjectType::Ellipse,
            Line,
            ObjectType::Barcode,
            Image
        ]
    );
}

#[test]
fn recent_files_keep_last_eight_open_without_dialog_ask_when_unsaved_drop_missing_and_persist() {
    use nsh_testing::MemoryStorage;

    let own = scratch();
    let storage = MemoryStorage::new([("language".to_string(), "en".to_string())]);
    let mut app = start_keeping(storage.clone());
    let recent_btn = format!("label:{}", words().top_bar.recent);
    // Disabled when empty.
    assert_eq!(app.screen().enabled(&recent_btn), Ok(false));

    // Save 9 files so only files 2..=9 remain, newest first.
    let mut paths = Vec::new();
    for i in 1..=9 {
        let path = own.join(format!("recent-{i}.json"));
        save_as(&mut app, &path);
        paths.push(path);
    }
    until_on(&mut app, &recent_btn);
    press(&mut app, words().top_bar.recent);
    for i in 2..=9 {
        see(&mut app, &format!("recent-{i}.json"));
    }
    assert!(!app.shows("recent-1.json"));
    let menu_text = app.screen().texts().join("\n");
    let pos_9 = menu_text.find("recent-9.json").unwrap();
    let pos_2 = menu_text.find("recent-2.json").unwrap();
    assert!(pos_9 < pos_2, "newest first: {menu_text}");
    app.back().unwrap();

    // Opening from recent skips the file dialog.
    let requests_before = app.screen().file_requests().len();
    press(&mut app, words().top_bar.recent);
    press_words(&mut app, "recent-3.json");
    see(&mut app, "recent-3.json");
    assert_eq!(app.screen().file_requests().len(), requests_before);

    // Opening from recent with unsaved changes still asks (Cancel keeps, Discard opens).
    add(&mut app, Qr);
    wait_marked(&mut app);
    press(&mut app, words().top_bar.recent);
    press_words(&mut app, "recent-4.json");
    see(&mut app, title());
    press_words(&mut app, words().unsaved.cancel);
    gone(&mut app, &format!("text:{}", title()));
    assert!(marked(&app));
    see(&mut app, "recent-3.json");

    press(&mut app, words().top_bar.recent);
    press_words(&mut app, "recent-4.json");
    see(&mut app, title());
    press_words(&mut app, words().unsaved.discard);
    see(&mut app, "recent-4.json");
    assert!(!marked(&app));

    add(&mut app, Line);
    wait_marked(&mut app);
    press(&mut app, words().top_bar.recent);
    press_words(&mut app, "recent-3.json");
    see(&mut app, title());
    press_words(&mut app, words().unsaved.save);
    see(&mut app, "recent-3.json");
    assert!(!marked(&app));
    wait(&mut app, "saved recent-4", |_| {
        count(&label_in(&paths[3])) == 1
    });

    // Deleting a file and clicking it in recent shows the error and removes it.
    std::fs::remove_file(&paths[4]).unwrap(); // recent-5.json
    press(&mut app, words().top_bar.recent);
    press_words(&mut app, "recent-5.json");
    see(&mut app, words().files.problem);
    press_words(&mut app, words().files.ok);
    gone(&mut app, &format!("text:{}", words().files.problem));
    press(&mut app, words().top_bar.recent);
    assert!(!app.shows("recent-5.json"));
    app.back().unwrap();

    // Persists across restart.
    wait(&mut app, "recent files stored", |_| {
        storage.entries().contains_key("recent")
    });
    drop(app);
    let mut app = start_keeping(storage);
    until_on(&mut app, &recent_btn);
    press(&mut app, words().top_bar.recent);
    see(&mut app, "recent-4.json");
    assert!(!app.shows("recent-5.json"));
}
