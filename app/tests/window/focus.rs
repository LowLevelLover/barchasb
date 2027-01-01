//! What has the focus when a window opens, seen by what the keys do at once. The
//! width of a new label and **Cancel** before a design is deleted are in
//! `new_label.rs`.

use barchasb_app::objects::ObjectType::Qr;

use crate::common::printing;
use crate::helpers::*;

#[test]
fn the_question_about_unsaved_changes_starts_on_save() {
    let file = scratch().join("kept.barchasb");
    let mut app = start();
    app.on_save_dialog(Some(file.clone())).unwrap();
    press(&mut app, words().top_bar.save);
    see(&mut app, "kept.barchasb");
    add(&mut app, Qr);
    wait(&mut app, "unsaved changes", marked);
    press(&mut app, words().top_bar.new);
    see(&mut app, words().unsaved.title);
    key(&mut app, "enter");
    gone(&mut app, &format!("text:{}", words().unsaved.title));
    // Saved, and then on to what was asked for.
    see(&mut app, words().new_label.empty);
    wait(&mut app, "the saved label", |_| {
        count(&label_in(&file)) == 1
    });
}

#[test]
fn enter_closes_the_window_of_an_error() {
    let broken = scratch().join("broken.json");
    std::fs::write(&broken, "{ broken").unwrap();
    let mut app = start_with(Some(&broken), &[("language", "en")]);
    see(&mut app, words().files.problem);
    key(&mut app, "enter");
    gone(&mut app, &format!("text:{}", words().files.problem));
}

#[test]
fn the_print_window_of_a_list_starts_on_the_chosen_rows_and_the_arrows_go_on() {
    let _one = printing();
    let own = scratch();
    let label = own.join("three.json");
    std::fs::write(own.join("three.csv"), "name\nA\nB\nC\n").unwrap();
    std::fs::write(
        &label,
        r#"{"width_mm": 100, "height_mm": 60, "gap_mm": 2, "list": {"file": "three.csv"},
            "objects": [{"type": "text", "x_mm": 10, "y_mm": 10, "width_mm": 40,
                         "height_mm": 10, "text": "{name}", "size_pt": 14}]}"#,
    )
    .unwrap();
    let mut app = start_with(Some(&label), &[("language", "en")]);
    see(&mut app, "three.json");
    let labels = |total| format!("text:{}", (words().print.print_labels)(total));
    key(&mut app, "ctrl+p");
    app.wait_for_within(&labels(3), WAIT).unwrap();
    // All rows are chosen and have the focus: the arrow goes to the next
    // choice, only the row on the label, and back.
    key(&mut app, "down");
    app.wait_for_within(&labels(1), WAIT).unwrap();
    key(&mut app, "up");
    app.wait_for_within(&labels(3), WAIT).unwrap();
}

#[test]
fn the_window_for_a_name_starts_in_the_field() {
    let mut app = start();
    press_words(&mut app, words().settings.save_size);
    see(&mut app, words().naming.size);
    app.press_char("x").unwrap();
    let name = format!("role:dialog >> label:{}", words().naming.name);
    let typed = app.screen().input_text(&name).unwrap();
    assert_eq!(typed, Some("x"));
}

/// In a low window the width is below the sizes, out of view: the keys begin on
/// the card for an empty label instead.
#[test]
fn the_window_for_a_new_label_starts_on_a_thing_that_shows() {
    let _one = own_designs();
    for (height, on_width) in [(360.0, false), (479.0, false), (480.0, true), (800.0, true)] {
        let mut app = start_sized(None, &[("language", "en")], (960.0, height));
        key(&mut app, "ctrl+n");
        see(&mut app, words().new_label.empty);
        let width = format!("role:dialog >> label:{}", mm(words().settings.width));
        let before = app
            .screen()
            .input_text(&width)
            .unwrap()
            .unwrap()
            .to_string();
        app.press_char("5").unwrap();
        let after = app
            .screen()
            .input_text(&width)
            .unwrap()
            .unwrap()
            .to_string();
        assert_eq!(after != before, on_width, "{height} points high: {after}");
    }
}
