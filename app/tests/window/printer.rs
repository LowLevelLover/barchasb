//! The settings of a printer, what the print system says about it, and the log, as
//! the print window shows them.

use std::path::PathBuf;
use std::time::Duration;

use barchasb_app::objects::ObjectType::{Qr, Text};
use nsh_testing::Headless;

use crate::common::{alone, folder, log_file, nothing_sent, sent, settings_file};
use crate::helpers::*;

const FIRST: &str = "Test_printer";
const SECOND: &str = "Second_printer";

fn state_file(name: &str) -> PathBuf {
    folder().join("lp").join(format!("state-{name}"))
}

fn write_settings(text: &str) {
    std::fs::create_dir_all(settings_file().parent().unwrap()).unwrap();
    std::fs::write(settings_file(), text).unwrap();
}

fn stored() -> serde_json::Value {
    serde_json::from_slice(&std::fs::read(settings_file()).unwrap()).unwrap()
}

/// Presses a button of the window, once it can be pressed.
fn in_print(app: &mut Headless, button: &str) {
    let selector = format!("role:dialog >> role:button[{button}]");
    until_on(app, &selector);
    app.press(&selector)
        .unwrap_or_else(|error| panic!("{button}: {error}"));
}

/// Prints one label and gives the job.
fn send(app: &mut Headless) -> String {
    nothing_sent();
    in_print(app, &(words().print.print_labels)(1));
    let end = std::time::Instant::now() + WAIT;
    while sent().is_none() {
        assert!(std::time::Instant::now() < end, "nothing was sent");
        app.wait(Duration::from_millis(10)).unwrap();
    }
    gone(app, &format!("text:{}", words().print.printed_so_far));
    String::from_utf8_lossy(&sent().unwrap()).into_owned()
}

fn settings_open(app: &mut Headless, printer: &str) {
    press(app, &(words().printer.title)(printer));
    see(app, words().printer.shift_hint);
}

fn settings_closed(app: &mut Headless) {
    gone(app, &format!("text:{}", words().printer.shift_hint));
}

fn save_settings(app: &mut Headless) {
    in_print(app, words().printer.save);
    settings_closed(app);
}

fn number_in(app: &Headless, name: &str) -> String {
    value(app, name)
}

fn switch_on(app: &Headless, name: &str) -> bool {
    let state = app
        .screen()
        .accessibility_state(&format!("label:{name}"))
        .unwrap();
    state.checked == Some(nsh_core::Checked::True)
}

fn choose_printer(app: &mut Headless, name: &str) {
    press(app, words().print.printer);
    press_option(app, name);
    wait(app, "the list of printers to close", |app| {
        !app.screen()
            .matches(&format!("role:option[{name}]"))
            .unwrap()
    });
}

#[test]
fn settings_are_saved_shown_again_and_used_for_that_printer_only() {
    let _one = alone();
    let mut app = start();
    let p = &words().printer;
    open_print(&mut app);
    settings_open(&mut app, FIRST);
    assert!(switch_on(&app, p.darkness_as_is) && switch_on(&app, p.speed_as_is));
    assert!(
        !app.screen()
            .matches(&format!("label:{}", p.darkness))
            .unwrap()
    );
    let (right, down) = (mm(p.shift_right), mm(p.shift_down));
    assert_eq!(
        [number_in(&app, &right), number_in(&app, &down)],
        ["0", "0"]
    );
    press(&mut app, p.darkness_as_is);
    press(&mut app, p.speed_as_is);
    assert_eq!(number_in(&app, p.speed), "3");
    set_number(&mut app, &right, "1");
    set_number(&mut app, &down, "-2");
    save_settings(&mut app);
    assert_eq!(
        stored(),
        serde_json::json!({FIRST: {"darkness": 8, "speed": 3.0, "shift_x_mm": 1.0, "shift_y_mm": -2.0}})
    );
    settings_open(&mut app, FIRST);
    assert!(!switch_on(&app, p.darkness_as_is) && !switch_on(&app, p.speed_as_is));
    assert_eq!(number_in(&app, p.speed), "3");
    assert_eq!(
        [number_in(&app, &right), number_in(&app, &down)],
        ["1", "-2"]
    );
    app.back().unwrap();
    settings_closed(&mut app);

    choose_printer(&mut app, SECOND);
    settings_open(&mut app, SECOND);
    assert!(switch_on(&app, p.darkness_as_is) && switch_on(&app, p.speed_as_is));
    assert_eq!(
        [number_in(&app, &right), number_in(&app, &down)],
        ["0", "0"]
    );
    app.back().unwrap();
    settings_closed(&mut app);
    let second = send(&mut app);
    assert!(
        !second.contains("DENSITY") && !second.contains("SPEED"),
        "{second:.200}"
    );

    open_print(&mut app);
    choose_printer(&mut app, FIRST);
    let first = send(&mut app);
    assert!(
        first.contains("SET PEEL OFF\r\nDENSITY 8\r\nSPEED 3\r\n"),
        "{first:.200}"
    );
    assert_ne!(first, second);
}

#[test]
fn numbers_outside_the_limits_become_the_limit() {
    let _one = alone();
    let mut app = start();
    let p = &words().printer;
    open_print(&mut app);
    settings_open(&mut app, FIRST);
    press(&mut app, p.speed_as_is);
    for (typed, shown) in [
        ("20", "14"),
        ("0", "1"),
        ("-5", "1"),
        ("abc", "1"),
        ("", "1"),
        ("1.5", "1.5"),
    ] {
        set_number(&mut app, p.speed, typed);
        assert_eq!(number_in(&app, p.speed), shown, "{typed:?}");
    }
    let (right, down) = (mm(p.shift_right), mm(p.shift_down));
    for name in [right.as_str(), down.as_str()] {
        for (typed, shown) in [
            ("11", "10"),
            ("-11", "-10"),
            ("99999999", "10"),
            ("۱٫۵", "1.5"),
        ] {
            set_number(&mut app, name, typed);
            assert_eq!(number_in(&app, name), shown, "{typed:?}");
        }
    }
    // Saved straight from a field that was not left.
    fill(&mut app, p.speed, "20");
    save_settings(&mut app);
    assert_eq!(stored()[FIRST]["speed"], 14.0);
    settings_open(&mut app, FIRST);
    fill(&mut app, &down, "-11");
    save_settings(&mut app);
    assert_eq!(stored()[FIRST]["shift_y_mm"], -10.0);
    assert_eq!(sent(), None);
}

#[test]
fn cancel_and_escape_save_nothing_and_leave_the_print_window_open() {
    let _one = alone();
    let mut app = start();
    let p = &words().printer;
    open_print(&mut app);
    let right = mm(p.shift_right);
    for way in ["cancel", "escape"] {
        settings_open(&mut app, FIRST);
        assert!(switch_on(&app, p.darkness_as_is), "{way}: nothing was kept");
        assert_eq!(number_in(&app, &right), "0");
        press(&mut app, p.darkness_as_is);
        fill(&mut app, &right, "5");
        if way == "cancel" {
            in_print(&mut app, p.cancel);
        } else {
            app.back().unwrap();
        }
        settings_closed(&mut app);
        assert!(app.shows(words().print.printed_so_far), "{way}");
    }
    assert!(!settings_file().exists());
    assert_eq!(sent(), None);
}

#[test]
fn back_to_as_in_the_printer_no_darkness_and_speed_are_sent() {
    let _one = alone();
    write_settings(&format!(
        r#"{{"{FIRST}":{{"darkness":12,"speed":5,"shift_x_mm":0.5,"shift_y_mm":0}},"Elsewhere":{{"darkness":1,"shift_x_mm":0,"shift_y_mm":0}}}}"#
    ));
    let mut app = start();
    let p = &words().printer;
    open_print(&mut app);
    assert!(send(&mut app).contains("DENSITY 12\r\nSPEED 5\r\n"));
    open_print(&mut app);
    settings_open(&mut app, FIRST);
    press(&mut app, p.darkness_as_is);
    press(&mut app, p.speed_as_is);
    assert!(
        !app.screen()
            .matches(&format!("label:{}", p.darkness))
            .unwrap()
    );
    save_settings(&mut app);
    // The other printer, which is not there now, keeps its settings.
    assert_eq!(
        stored(),
        serde_json::json!({
            FIRST: {"shift_x_mm": 0.5, "shift_y_mm": 0.0},
            "Elsewhere": {"darkness": 1, "shift_x_mm": 0.0, "shift_y_mm": 0.0}
        })
    );
    let job = send(&mut app);
    assert!(!job.contains("DENSITY") && !job.contains("SPEED"));
}

#[test]
fn a_broken_settings_file_is_said_nothing_is_saved_and_nothing_is_printed() {
    let _one = alone();
    write_settings("{ broken");
    let mut app = start();
    let p = &words().printer;
    open_print(&mut app);
    press(&mut app, &(p.title)(FIRST));
    app.wait_for_within("text:/are not valid/", WAIT).unwrap();
    assert!(
        !app.screen()
            .matches(&format!("label:{}", p.darkness_as_is))
            .unwrap()
    );
    assert!(
        !app.screen()
            .matches(&format!("role:button[{}]", p.save))
            .unwrap()
    );
    app.back().unwrap();
    wait(&mut app, "the settings to close", |app| {
        !app.screen().matches("text:/are not valid/").unwrap()
    });
    in_print(&mut app, &(words().print.print_labels)(1));
    app.wait_for_within("text:/are not valid/", WAIT).unwrap();
    app.wait(Duration::from_millis(500)).unwrap();
    assert_eq!(sent(), None);
    assert_eq!(
        std::fs::read_to_string(settings_file()).unwrap(),
        "{ broken"
    );
    assert!(!log_file().exists());

    // A file that becomes broken while the window is open is not written over.
    std::fs::remove_file(settings_file()).unwrap();
    let mut app = start();
    open_print(&mut app);
    settings_open(&mut app, FIRST);
    write_settings("{ broken");
    in_print(&mut app, p.save);
    app.wait_for_within("text:/are not valid/", WAIT).unwrap();
    assert!(app.shows(p.shift_hint), "the window stays");
    assert_eq!(
        std::fs::read_to_string(settings_file()).unwrap(),
        "{ broken"
    );
}

#[test]
fn the_darkness_slider_leaves_the_undo_steps_of_the_label_as_they_were() {
    let _one = alone();
    let mut app = start();
    let p = &words().printer;
    open_print(&mut app);
    settings_open(&mut app, FIRST);
    press(&mut app, p.darkness_as_is);
    let thumb = format!("label:{}", p.darkness);
    let far = nsh_core::Point::new(nsh_core::Points(300.0), nsh_core::Points(0.0));
    app.drag(&thumb, far, Default::default()).unwrap();
    save_settings(&mut app);
    assert_eq!(stored()[FIRST]["darkness"], 15);
    app.back().unwrap();
    gone(&mut app, &format!("text:{}", words().print.printed_so_far));
    add(&mut app, Text);
    add(&mut app, Qr);
    press(&mut app, words().top_bar.undo);
    let file = scratch().join("undo.json");
    save_as(&mut app, &file);
    assert_eq!(
        kinds(&label_in(&file)),
        [Text],
        "one undo takes back one step"
    );
}

#[test]
fn what_the_print_system_says_is_shown_asked_again_and_about_the_chosen_printer() {
    let _one = alone();
    let p = &words().print;
    let idle = "printer NAME is idle.  enabled since today\n\tAlerts: media-empty-warning\n";
    std::fs::write(state_file(FIRST), idle).unwrap();
    std::fs::write(
        state_file(SECOND),
        "printer NAME disabled since today\n\tAlerts: media-empty-error door-open-report paused\n",
    )
    .unwrap();
    let mut app = start();
    open_print(&mut app);
    see(&mut app, p.reports);
    see(&mut app, &format!("{} · No paper", p.statuses.idle));
    choose_printer(&mut app, SECOND);
    see(
        &mut app,
        &format!("{} · No paper · Open", p.statuses.stopped),
    );
    choose_printer(&mut app, FIRST);
    see(&mut app, &format!("{} · No paper", p.statuses.idle));
    // Asked again every 5 seconds.
    std::fs::write(
        state_file(FIRST),
        "printer NAME now printing NAME-12.\n\tAlerts: toner-low-report\n",
    )
    .unwrap();
    app.wait_for_within(
        &format!("text:{} · toner-low", p.statuses.printing),
        Duration::from_millis(6500),
    )
    .unwrap();
    // It never stops a print.
    send(&mut app);
    // Left out when it is not understood or lpstat fails.
    std::fs::write(state_file(FIRST), "printer NAME waits for something.\n").unwrap();
    open_print(&mut app);
    until_on(&mut app, &format!("role:button[{}]", (p.print_labels)(1)));
    app.wait(Duration::from_millis(1000)).unwrap();
    assert!(!app.shows(p.reports));
    std::fs::remove_file(state_file(FIRST)).unwrap();
    app.back().unwrap();
    std::fs::write(state_file("fail"), "lpstat: Unknown destination").unwrap();
    open_print(&mut app);
    until_on(&mut app, &format!("role:button[{}]", (p.print_labels)(1)));
    app.wait(Duration::from_millis(1000)).unwrap();
    assert!(!app.shows(p.reports));
    assert!(
        app.screen()
            .match_texts("text:/Unknown destination/")
            .unwrap()
            .is_empty()
    );
    send(&mut app);
}

fn open_printed(app: &mut Headless) {
    in_print(app, words().print.printed_so_far);
    see(app, words().printed.last);
}

#[test]
fn each_print_is_a_line_shown_with_the_newest_first_and_none_of_a_list_s_values() {
    let _one = alone();
    let w = &words().printed;
    let mut app = start();
    open_print(&mut app);
    open_printed(&mut app);
    see(&mut app, w.nothing);
    app.back().unwrap();
    gone(&mut app, &format!("text:{}", w.last));
    // A label that was never saved.
    fill(&mut app, words().print.copies, "2");
    nothing_sent();
    in_print(&mut app, &(words().print.print_labels)(2));
    gone(&mut app, &format!("text:{}", words().print.printed_so_far));
    let file = scratch().join("shelf.json");
    save_as(&mut app, &file);
    open_print(&mut app);
    send(&mut app);
    // A print that fails adds nothing.
    std::fs::write(folder().join("lp/fail"), "lp: The printer is on fire.").unwrap();
    open_print(&mut app);
    in_print(&mut app, &(words().print.print_labels)(1));
    app.wait_for_within("text:/The printer is on fire/", WAIT)
        .unwrap();
    std::fs::remove_file(folder().join("lp/fail")).unwrap();
    let lines = std::fs::read_to_string(log_file()).unwrap();
    let fields: Vec<Vec<&str>> = lines
        .lines()
        .map(|line| line.split(',').collect())
        .collect();
    assert_eq!(fields.len(), 2, "{lines}");
    assert_eq!(fields[0][1..], [FIRST, "", "2", ""]);
    assert_eq!(fields[1][1..], [FIRST, file.to_str().unwrap(), "1", ""]);
    assert_eq!(fields[0][0].len(), "2026-12-29 10:00:00".len());

    open_printed(&mut app);
    for text in [w.time, w.printer, w.label, w.labels, w.rows, "shelf.json"] {
        see(&mut app, text);
    }
    see(&mut app, words().top_bar.untitled);
    let shown = app.screen().texts().join("\n");
    let (newest, older) = (
        shown.find("shelf.json"),
        shown.rfind(words().top_bar.untitled),
    );
    assert!(newest < older, "the newest first: {shown}");
}

#[test]
fn a_log_that_cannot_be_written_is_said_and_the_same_labels_are_not_sent_twice() {
    let _one = alone();
    std::fs::create_dir_all(log_file()).unwrap();
    let p = &words().print;
    let mut app = start();
    open_print(&mut app);
    nothing_sent();
    let button = (p.print_labels)(1);
    in_print(&mut app, &button);
    see(&mut app, &(p.sent)(FIRST));
    app.wait_for_within(&format!("text:/{}/", regex::escape(p.not_logged)), WAIT)
        .unwrap();
    app.wait(Duration::from_millis(2500)).unwrap();
    assert!(app.shows(p.printed_so_far), "the window stays");
    assert!(sent().is_some());
    assert!(
        !app.screen()
            .enabled(&format!("role:dialog >> role:button[{button}]"))
            .unwrap()
    );
    open_printed_button(&mut app);
    app.wait_for_within("text:/Could not read/", WAIT).unwrap();
    app.back().unwrap();
    app.back().unwrap();
    gone(&mut app, &format!("text:{}", p.printed_so_far));
    open_print(&mut app);
    assert!(
        app.screen()
            .match_texts(&format!("text:/{}/", regex::escape(p.not_logged)))
            .unwrap()
            .is_empty()
    );
    std::fs::remove_dir(log_file()).unwrap();
}

fn open_printed_button(app: &mut Headless) {
    in_print(app, words().print.printed_so_far);
}

#[test]
fn printed_so_far_opened_right_after_a_print_stays_open() {
    let _one = alone();
    let mut app = start();
    open_print(&mut app);
    in_print(&mut app, &(words().print.print_labels)(1));
    see(&mut app, &(words().print.sent)(FIRST));
    open_printed(&mut app);
    app.wait(Duration::from_millis(2500)).unwrap();
    assert!(app.shows(words().printed.last));
}

#[test]
fn a_long_log_shows_the_last_100() {
    let _one = alone();
    std::fs::create_dir_all(log_file().parent().unwrap()).unwrap();
    let lines: String = (0..150)
        .map(|i| {
            format!(
                "2026-12-28 10:00:{:02},{FIRST},/a/{i}.json,{},\n",
                i % 60,
                i + 1
            )
        })
        .collect();
    std::fs::write(log_file(), lines).unwrap();
    let mut app = start();
    open_print(&mut app);
    open_printed(&mut app);
    see(&mut app, "149.json");
    assert!(app.shows("50.json"));
    assert!(!app.shows("49.json"));
}

#[test]
fn ctrl_p_and_then_enter_print() {
    let _one = alone();
    let mut app = start();
    for _ in 0..2 {
        nothing_sent();
        open_print(&mut app);
        // Until the printer is found, Print is off and Enter does nothing; with all
        // tests at once that can take longer than a fixed wait.
        let button = (words().print.print_labels)(1);
        until_on(&mut app, &format!("role:dialog >> role:button[{button}]"));
        key(&mut app, "enter");
        see(&mut app, &(words().print.sent)(FIRST));
        gone(&mut app, &format!("text:{}", words().print.printed_so_far));
        assert!(sent().is_some());
    }
}

#[test]
fn the_messages_of_the_printer_and_of_the_log_are_in_persian() {
    let _one = alone();
    write_settings("{ broken");
    let p = &barchasb_app::texts::PERSIAN;
    let mut app = start_with(None, &[("language", "fa")]);
    key(&mut app, "ctrl+p");
    see(&mut app, p.print.printed_so_far);
    see(&mut app, FIRST);
    press(&mut app, &(p.printer.title)(FIRST));
    app.wait_for_within("text:/تنظیمات چاپگرها در/", WAIT)
        .unwrap();
    app.back().unwrap();
    std::fs::remove_file(settings_file()).unwrap();
    std::fs::create_dir_all(log_file()).unwrap();
    app.press(&format!(
        "role:dialog >> role:button[{}]",
        (p.print.print_labels)(1)
    ))
    .unwrap();
    app.wait_for_within(
        &format!("text:/{}/", regex::escape(p.print.not_logged)),
        WAIT,
    )
    .unwrap();
    app.wait_for_within("text:/ذخیره نشد/", WAIT).unwrap();
    std::fs::remove_dir(log_file()).unwrap();
}

#[test]
fn printer_shift_uses_inches_and_still_clamps_to_10_mm_while_speed_is_unchanged() {
    use barchasb_app::unit::Unit;
    let _one = alone();
    let mut app = start();
    let p = &words().printer;
    press(&mut app, words().settings.inch);
    open_print(&mut app);
    settings_open(&mut app, FIRST);
    let right = with_unit(words(), p.shift_right, Unit::Inch);
    let down = with_unit(words(), p.shift_down, Unit::Inch);
    press(&mut app, p.speed_as_is);
    assert_eq!(number_in(&app, p.speed), "3");
    set_number(&mut app, &right, "1");
    assert_eq!(number_in(&app, &right), "0.394");
    set_number(&mut app, &down, "-1");
    assert_eq!(number_in(&app, &down), "-0.394");
    save_settings(&mut app);
    assert_eq!(stored()[FIRST]["shift_x_mm"], 10.0);
    assert_eq!(stored()[FIRST]["shift_y_mm"], -10.0);
    assert_eq!(stored()[FIRST]["speed"], 3.0);
}
