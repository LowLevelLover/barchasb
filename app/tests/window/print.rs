//! The print window, without and with a list. `lp` and `lpstat` are the fake ones,
//! and these tests run one after another.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use barchasb_app::commands::{self, Wanted};
use barchasb_app::objects::ObjectType::{Code128, Qr, Text};
use nsh_engine::Points;
use nsh_testing::Headless;

use crate::common::{alone, ean, job, jobs, log_file, nothing_sent, sent, sent_to};
use crate::helpers::*;
use crate::list::type_in;

const FIRST: &str = "Test_printer";
const SECOND: &str = "Second_printer";

fn labels_button(total: usize) -> String {
    (words().print.print_labels)(total)
}

/// Whether the button to print with these words on it can be pressed.
fn can_press(app: &Headless, button: &str) -> bool {
    app.screen()
        .enabled(&format!("role:dialog >> role:button[{button}]"))
        .unwrap_or_else(|error| panic!("{button}: {error}"))
}

/// Print is off while the label or the list is still being checked.
fn ready(app: &mut Headless, total: usize) {
    until_on(
        app,
        &format!("role:dialog >> role:button[{}]", labels_button(total)),
    );
}

fn print(app: &mut Headless, total: usize) {
    ready(app, total);
    app.press(&format!(
        "role:dialog >> role:button[{}]",
        labels_button(total)
    ))
    .unwrap();
}

fn window_closed(app: &mut Headless) {
    gone(app, &format!("text:{}", words().print.printed_so_far));
}

fn copies(app: &mut Headless, value: &str) {
    fill(app, words().print.copies, value);
}

/// What `print_labels` sends for this label file, without a list.
fn bytes_of(file: &Path, printer: &str, copies: u32) -> Vec<u8> {
    let label = label_in(file);
    let table = barchasb::list::Table {
        names: vec![],
        rows: vec![vec![]],
    };
    let values = commands::calculate(&table, &label.columns);
    let labels = [Wanted { row: 0, copies }];
    commands::print_labels(&label, &values, &labels, printer, None).unwrap();
    sent().unwrap()
}

#[test]
fn prints_the_exact_bytes_says_so_closes_and_remembers_the_printer() {
    let _one = alone();
    let mut app = start();
    let s = &words().settings;
    add(&mut app, Text);
    fill(&mut app, s.text, "سلام 25");
    add(&mut app, Code128);
    let file = scratch().join("printed.json");
    save_as(&mut app, &file);

    open_print(&mut app);
    see(&mut app, FIRST);
    copies(&mut app, "۳");
    print(&mut app, 3);
    see(&mut app, &(words().print.sent)(FIRST));
    window_closed(&mut app);
    let job = sent().expect("a job");
    assert_eq!(sent_to(), format!("-d\n{FIRST}\n-o\nraw\n"));
    nothing_sent();
    assert!(job == bytes_of(&file, FIRST, 3));

    open_print(&mut app);
    press(&mut app, words().print.printer);
    press_option(&mut app, SECOND);
    print(&mut app, 1);
    window_closed(&mut app);
    assert!(sent_to().contains(SECOND));

    open_print(&mut app);
    see(&mut app, SECOND);
    assert!(!app.shows(FIRST), "the last printer is chosen");
}

#[test]
fn wrong_copies_and_a_broken_object_stop_the_print() {
    let _one = alone();
    let mut app = start();
    let p = &words().print;
    open_print(&mut app);
    see(&mut app, FIRST);
    ready(&mut app, 1);
    for wrong in ["", "0", "-1", "1.5", "two", "1e3", "10000", "5000000000"] {
        copies(&mut app, wrong);
        see(&mut app, p.wrong_copies);
        app.submit(&format!("label:{}", p.copies)).unwrap();
    }
    app.wait(Duration::from_millis(500)).unwrap();
    assert_eq!(sent(), None);
    app.back().unwrap();
    window_closed(&mut app);

    add(&mut app, Qr);
    fill(&mut app, words().settings.data, "");
    see(&mut app, &(words().object_error)(Qr, "has no data."));
    open_print(&mut app);
    app.wait_for_within(&format!("text:/{}/", p.fix_first), WAIT)
        .unwrap();
    app.submit(&format!("label:{}", p.copies)).unwrap();
    app.wait(Duration::from_millis(500)).unwrap();
    assert_eq!(sent(), None);
}

#[test]
fn nine_thousand_999_copies_are_the_most() {
    let _one = alone();
    let mut app = start();
    open_print(&mut app);
    see(&mut app, FIRST);
    copies(&mut app, "9999");
    print(&mut app, 9999);
    see(&mut app, &(words().print.sent)(FIRST));
    let job = sent().expect("a job");
    assert!(job.ends_with(b"PRINT 1,9999\r\n"));
}

/// A print window over an empty log, whose job takes a second.
fn before_a_slow_job() -> Headless {
    std::fs::write(crate::common::folder().join("lp/slow"), "").unwrap();
    let mut app = start();
    assert!(commands::last_printed().unwrap().is_empty());
    open_print(&mut app);
    see(&mut app, FIRST);
    ready(&mut app, 1);
    app
}

/// Waits for the print to end, and a moment longer for a second one.
fn exactly_one_job(app: &mut Headless) {
    see(app, &(words().print.sent)(FIRST));
    window_closed(app);
    app.wait(Duration::from_millis(1500)).unwrap();
    assert_eq!(jobs(), 1, "calls of lp");
    assert!(sent().unwrap().ends_with(b"PRINT 1,1\r\n"));
    assert_eq!(
        commands::last_printed().unwrap().len(),
        1,
        "lines of the log"
    );
}

#[test]
fn pressing_print_twice_sends_one_job() {
    let _one = alone();
    let mut app = before_a_slow_job();
    print(&mut app, 1);
    let _ = app.press(&format!("role:dialog >> role:button[{}]", labels_button(1)));
    let _ = app.submit(&format!("label:{}", words().print.copies));
    let _ = app.press_key("enter");
    exactly_one_job(&mut app);
}

#[test]
fn enter_held_down_in_the_print_window_sends_one_job() {
    let _one = alone();
    let mut app = before_a_slow_job();
    app.clear(&format!("label:{}", words().print.copies))
        .unwrap();
    app.type_text(&format!("label:{}", words().print.copies), "1")
        .unwrap();
    app.hold_key("enter", 30).unwrap();
    exactly_one_job(&mut app);
}

#[test]
fn a_failing_lp_shows_its_message_and_the_window_stays() {
    let _one = alone();
    let mut app = start();
    let fail = crate::common::folder().join("lp/fail");
    std::fs::write(&fail, "lp: The printer is on fire.").unwrap();
    open_print(&mut app);
    see(&mut app, FIRST);
    print(&mut app, 1);
    let said = app.wait_for_within("text:/The printer is on fire/", WAIT);
    app.wait(Duration::from_secs(2)).unwrap();
    let still = app.shows(words().print.printed_so_far);
    std::fs::remove_file(&fail).unwrap();
    said.unwrap();
    assert!(still);
    // The window is idle again: the next press prints.
    nothing_sent();
    print(&mut app, 1);
    see(&mut app, &(words().print.sent)(FIRST));
    window_closed(&mut app);
    assert!(sent().is_some(), "nothing was sent after the error");
}

#[test]
fn escape_while_a_job_is_sent_leaves_the_print_window() {
    let _one = alone();
    let mut app = before_a_slow_job();
    print(&mut app, 1);
    key(&mut app, "escape");
    assert!(
        app.shows(words().print.printed_so_far),
        "the print window closed while the job was on its way"
    );
    exactly_one_job(&mut app);
}

/// The window can be closed while the print window is open: the question about
/// the unsaved label lies over that one, so Escape answers the question.
#[test]
fn closing_while_the_print_window_is_open_asks_over_it() {
    let _one = alone();
    let mut app = start();
    add(&mut app, Text);
    open_print(&mut app);
    see(&mut app, FIRST);
    ready(&mut app, 1);
    app.press_window_close("main").unwrap();
    see(&mut app, words().unsaved.title);
    key(&mut app, "escape");
    gone(&mut app, &format!("text:{}", words().unsaved.title));
    assert!(!app.window_ids().unwrap().is_empty(), "the window is gone");
    assert!(
        app.shows(words().print.printed_so_far),
        "Escape closed the print window under the question"
    );
    assert!(
        can_press(&app, &labels_button(1)),
        "the program is still busy"
    );
}

// --- With a list ---

/// Eight products; rows 4 and 8 are wanted 2 and 3 times.
fn eight() -> Vec<[String; 3]> {
    (0..8)
        .map(|i| {
            let copies = match i {
                3 => "2",
                7 => "3",
                _ => "1",
            };
            [
                format!("کالا {}", i + 1),
                shop_ean(i + 1),
                copies.to_string(),
            ]
        })
        .collect()
}

/// A shop's own EAN-13.
fn shop_ean(number: usize) -> String {
    ean(&format!("200{number:09}"))
}

fn csv(rows: &[[String; 3]]) -> String {
    let lines: String = rows
        .iter()
        .map(|[name, barcode, copies]| format!("{name},{barcode},{copies}\n"))
        .collect();
    format!("name,barcode,copies\n{lines}")
}

const LABEL: &str = r#"{"width_mm":100,"height_mm":60,"gap_mm":2,"list":{"file":"products.csv"},"objects":[
    {"type":"text","x_mm":5,"y_mm":2,"width_mm":90,"height_mm":15,"text":"{name}","size_pt":20},
    {"type":"ean13","x_mm":5,"y_mm":30,"width_mm":45,"height_mm":20,"data":"{barcode}"}]}"#;

struct Listed {
    app: Headless,
    label: PathBuf,
    list: PathBuf,
}

fn listed_with(rows: &str) -> Listed {
    let own = scratch();
    let (list, label) = (own.join("products.csv"), own.join("products.json"));
    std::fs::write(&list, rows).unwrap();
    std::fs::write(&label, LABEL).unwrap();
    let mut app = start_with(Some(&label), &[("language", "en")]);
    see(&mut app, "products.json");
    Listed { app, label, list }
}

fn listed(rows: &[[String; 3]]) -> Listed {
    listed_with(&csv(rows))
}

/// The picture of each row, printed one by one by the command of the window.
fn pictures(label: &Path, rows: usize) -> Vec<Option<Vec<u8>>> {
    let label = label_in(label);
    let list = label.list.clone().unwrap();
    let table = commands::read_list(&list.file, None).unwrap().table;
    let values = commands::calculate(&table, &label.columns);
    (0..rows)
        .map(|row| {
            let wanted = [Wanted { row, copies: 1 }];
            let ok = commands::print_labels(&label, &values, &wanted, FIRST, None).is_ok();
            ok.then(|| job(&sent().unwrap()).1.remove(0).0)
        })
        .collect()
}

/// The labels of the last job as (row from 1, copies).
fn rows_of(bytes: &[u8], pictures: &[Option<Vec<u8>>]) -> Vec<(usize, u32)> {
    job(bytes)
        .1
        .into_iter()
        .map(|(dots, copies)| {
            let row = pictures.iter().position(|p| p.as_ref() == Some(&dots));
            (row.map_or(0, |row| row + 1), copies)
        })
        .collect()
}

fn once(rows: &[usize]) -> Vec<(usize, u32)> {
    rows.iter().map(|&row| (row, 1)).collect()
}

/// Presses Print and gives the labels that came out.
fn send(app: &mut Headless, total: usize, pictures: &[Option<Vec<u8>>]) -> Vec<(usize, u32)> {
    nothing_sent();
    print(app, total);
    let end = Instant::now() + WAIT;
    while sent().is_none() {
        assert!(Instant::now() < end, "nothing was sent");
        app.wait(Duration::from_millis(10)).unwrap();
    }
    window_closed(app);
    rows_of(&sent().unwrap(), pictures)
}

/// The numbers the button can show in these tests: the last one is over the most of one job.
fn totals() -> impl Iterator<Item = usize> {
    (1..=12).chain([10002])
}

/// Pressing Print, however, must not reach lp.
fn nothing_goes_out(app: &mut Headless) {
    nothing_sent();
    let _ = app.press(&format!(
        "role:dialog >> role:button[{}]",
        words().print.print
    ));
    for total in totals() {
        let _ = app.press(&format!(
            "role:dialog >> role:button[{}]",
            labels_button(total)
        ));
    }
    app.wait(Duration::from_millis(700)).unwrap();
    assert_eq!(sent(), None);
}

#[test]
fn every_choice_sends_the_number_of_labels_on_the_button_in_the_right_order() {
    let _one = alone();
    let mut l = listed(&eight());
    let pictures = pictures(&l.label, 8);
    assert!(pictures.iter().all(Option::is_some));
    let app = &mut l.app;
    press_words(app, words().top_bar.list);
    for row in [5, 2, 3] {
        press(app, &(words().list.tick)(row));
    }
    for _ in 0..3 {
        key(app, "pagedown");
    }
    let all = vec![
        (1, 1),
        (2, 1),
        (3, 1),
        (4, 2),
        (5, 1),
        (6, 1),
        (7, 1),
        (8, 3),
    ];
    type Set = fn(&mut Headless);
    type Choice = (&'static str, Set, Vec<(usize, u32)>);
    let choices: [Choice; 11] = [
        ("all", |_| {}, all.clone()),
        (
            "the one on the label",
            |app| press(app, &(words().print.current)(4)),
            vec![(4, 2)],
        ),
        (
            "ticked",
            |app| press(app, &(words().print.ticked)(3)),
            once(&[2, 3, 5]),
        ),
        (
            "typed",
            |app| fill(app, words().print.typed, "۸، 1-3"),
            vec![(1, 1), (2, 1), (3, 1), (8, 3)],
        ),
        (
            "odd",
            |app| press(app, words().print.odd),
            once(&[1, 3, 5, 7]),
        ),
        (
            "even",
            |app| press(app, words().print.even),
            vec![(2, 1), (4, 2), (6, 1), (8, 3)],
        ),
        (
            "ticked and odd",
            |app| {
                press(app, &(words().print.ticked)(3));
                press(app, words().print.odd);
            },
            once(&[3, 5]),
        ),
        (
            "always 2",
            |app| fill(app, words().print.copies, "2"),
            (1..=8).map(|row| (row, 2)).collect(),
        ),
        (
            "1 2 1 2",
            |app| press(app, words().print.rounds),
            once(&[1, 2, 3, 4, 5, 6, 7, 8, 4, 8, 8]),
        ),
        (
            "last row first",
            |app| press(app, words().print.last_first),
            all.iter().rev().copied().collect(),
        ),
        (
            "last row first, 1 2 1 2",
            |app| {
                press(app, words().print.rounds);
                press(app, words().print.last_first);
            },
            once(&[8, 7, 6, 5, 4, 3, 2, 1, 8, 4, 8]),
        ),
    ];
    for (name, set, expected) in choices {
        open_print(app);
        set(app);
        let total = expected.iter().map(|label| label.1 as usize).sum();
        assert_eq!(send(app, total, &pictures), expected, "{name}");
    }
}

#[test]
fn wrong_typed_rows_and_no_ticked_rows_turn_print_off() {
    let _one = alone();
    let p = &words().print;
    let mut l = listed(&eight());
    let app = &mut l.app;
    open_print(app);
    ready(app, 11);
    press(app, &(p.ticked)(0));
    wait(app, "Print without a number", |app| {
        !can_press(app, p.print)
    });
    for wrong in ["9", "0", "3-1", "1,x", ""] {
        fill(app, p.typed, wrong);
        see(app, &(p.wrong_rows)(8));
    }
    nothing_goes_out(app);
}

#[test]
fn the_column_copies_decides_how_often_each_row_is_printed() {
    let _one = alone();
    let mut rows = eight()[..3].to_vec();
    (rows[0][2], rows[1][2]) = ("0".to_string(), "۲".to_string());
    let mut l = listed(&rows);
    let pictures = pictures(&l.label, 3);
    open_print(&mut l.app);
    assert_eq!(send(&mut l.app, 3, &pictures), [(2, 2), (3, 1)]);
}

#[test]
fn another_column_chosen_for_the_copies_decides_how_often_each_row_is_printed() {
    let _one = alone();
    let p = &words().print;
    let rows: String = eight()[..3]
        .iter()
        .zip([(1, 3), (2, 1), (1, 2)])
        .map(|([name, barcode, _], (copies, boxes))| format!("{name},{barcode},{copies},{boxes}\n"))
        .collect();
    let mut l = listed_with(&format!("name,barcode,copies,boxes\n{rows}"));
    let pictures = pictures(&l.label, 3);
    open_print(&mut l.app);
    ready(&mut l.app, 4);
    press(&mut l.app, p.column);
    press_option(&mut l.app, "boxes");
    ready(&mut l.app, 6);
    assert_eq!(send(&mut l.app, 6, &pictures), [(1, 3), (2, 1), (3, 2)]);
}

/// Whether the words stand at the left of the print window, beside the button,
/// and not only on a card of the preview.
fn beside_the_button(app: &Headless, words: &str) -> bool {
    (0..4).any(|nth| {
        let layout = app.screen().layout(&format!("text:{words} >> nth={nth}"));
        layout
            .ok()
            .flatten()
            .is_some_and(|at| at.bounds.origin.x.0 < 360.0)
    })
}

/// No button of the print window that would print can be pressed.
fn print_is_off(app: &Headless) -> bool {
    let mut buttons = vec![words().print.print.to_string()];
    buttons.extend(totals().map(labels_button));
    buttons.iter().all(|button| {
        let selector = format!("role:dialog >> role:button[{button}]");
        !app.screen().matches(&selector).unwrap() || !can_press(app, button)
    })
}

#[test]
fn a_wrong_number_of_copies_stops_print_until_the_row_is_left_out_or_put_right() {
    let _one = alone();
    let p = &words().print;
    for wrong in ["x", "1.5"] {
        let mut rows = eight()[..4].to_vec();
        rows[2][2] = wrong.to_string();
        let mut l = listed(&rows);
        let app = &mut l.app;
        open_print(app);
        let message = (p.bad_copies)(3);
        wait(app, "the row to be named beside the button", |app| {
            beside_the_button(app, &message)
        });
        assert!(print_is_off(app), "{wrong}: Print can be pressed");
        nothing_goes_out(app);

        // Without the row: rows 1, 2 and 4, four labels.
        fill(app, p.typed, "1,2,4");
        ready(app, 4);
        assert!(
            can_press(app, &labels_button(4)),
            "{wrong}: without the row"
        );
        assert!(!beside_the_button(app, &message));
        fill(app, p.typed, "2-3");
        wait(app, "the row to be named again", |app| {
            beside_the_button(app, &message)
        });
        assert!(print_is_off(app), "{wrong}: with the row again");

        // The number put right in the list.
        key(app, "escape");
        window_closed(app);
        app.press(&format!("role:button[{}]", words().top_bar.list))
            .unwrap();
        see(app, &(words().list.rows)(4));
        type_in(app, "copies", 3, "3");
        key(app, "enter");
        open_print(app);
        // All four rows: 1 + 1 + 3 + 2 labels.
        ready(app, 7);
        assert!(can_press(app, &labels_button(7)), "{wrong}: put right");
        assert!(!beside_the_button(app, &message), "{wrong} is still named");
    }
}

#[test]
fn tab_through_the_print_window_changes_nothing_that_is_printed() {
    let _one = alone();
    let p = &words().print;
    let mut l = listed(&eight());
    open_print(&mut l.app);
    // All rows, each as often as the column says.
    ready(&mut l.app, 11);
    // More times than the window has places to go to.
    for time in 1..=40 {
        key(&mut l.app, "tab");
        let same = format!("role:dialog >> role:button[{}]", labels_button(11));
        assert!(
            l.app.screen().matches(&same).unwrap(),
            "after {time} times Tab something else would be printed"
        );
    }
    // Typing still chooses these rows.
    fill(&mut l.app, p.typed, "1-3");
    ready(&mut l.app, 3);
}

/// Enter in the field, and what then goes to lp, which is called once.
fn enter_prints(
    app: &mut Headless,
    field: &str,
    pictures: &[Option<Vec<u8>>],
) -> Vec<(usize, u32)> {
    nothing_sent();
    app.submit(&format!("label:{field}")).unwrap();
    let end = Instant::now() + WAIT;
    while sent().is_none() {
        assert!(Instant::now() < end, "{field}: nothing was sent");
        app.wait(Duration::from_millis(10)).unwrap();
    }
    window_closed(app);
    app.wait(Duration::from_millis(1500)).unwrap();
    assert_eq!(jobs(), 1, "calls of lp");
    rows_of(&sent().unwrap(), pictures)
}

/// Enter in a field whose choice is not the chosen one only chooses it, so that the number on the button
/// can be read before anything goes out.
#[test]
fn a_first_enter_in_a_field_of_another_choice_only_chooses_it() {
    let _one = alone();
    let p = &words().print;
    let twice: Vec<(usize, u32)> = (1..=8).map(|row| (row, 2)).collect();
    // The field, what is typed there, the choice taken after that, and what Enter brings back.
    let cases = [
        (
            p.typed,
            "1-5",
            (p.all)(8),
            6,
            vec![(1, 1), (2, 1), (3, 1), (4, 2), (5, 1)],
        ),
        (p.copies, "2", p.from_column.to_string(), 16, twice),
    ];
    for (field, typed, other, total, expected) in cases {
        let mut l = listed(&eight());
        let pictures = pictures(&l.label, 8);
        let app = &mut l.app;
        open_print(app);
        fill(app, field, typed);
        ready(app, total);
        press(app, &other);
        ready(app, 11);
        nothing_sent();
        app.submit(&format!("label:{field}")).unwrap();
        ready(app, total);
        app.wait(Duration::from_millis(1500)).unwrap();
        assert_eq!(sent(), None, "{field}: one Enter printed");
        assert_eq!(enter_prints(app, field, &pictures), expected, "{field}");
    }
}

/// What was just typed is chosen, so one Enter prints it.
#[test]
fn typing_and_then_enter_prints_at_once() {
    let _one = alone();
    let p = &words().print;
    let twice: Vec<(usize, u32)> = (1..=8).map(|row| (row, 2)).collect();
    let cases = [
        (p.typed, "1-3", vec![(1, 1), (2, 1), (3, 1)]),
        (p.copies, "2", twice),
    ];
    for (field, typed, expected) in cases {
        let mut l = listed(&eight());
        let pictures = pictures(&l.label, 8);
        let app = &mut l.app;
        open_print(app);
        ready(app, 11);
        fill(app, field, typed);
        assert_eq!(enter_prints(app, field, &pictures), expected, "{field}");
    }
}

#[test]
fn a_copies_cell_that_is_no_number_prints_nothing() {
    let _one = alone();
    for copies in ["", "1.5", "two", "-1", "\"1,000\""] {
        let mut rows = eight()[..2].to_vec();
        rows[1][2] = copies.to_string();
        let mut l = listed(&rows);
        open_print(&mut l.app);
        see(&mut l.app, &(words().print.bad_copies)(2));
        nothing_goes_out(&mut l.app);
    }
}

#[test]
fn more_than_9999_labels_in_one_job_are_refused() {
    let _one = alone();
    let mut rows = eight()[..3].to_vec();
    for row in &mut rows {
        row[2] = "3334".to_string();
    }
    let mut l = listed(&rows);
    open_print(&mut l.app);
    see(&mut l.app, words().print.too_many);
    let button = format!("role:dialog >> role:button[{}]", labels_button(10002));
    assert!(l.app.screen().matches(&button).unwrap(), "no {button}");
    assert!(!can_press(&l.app, &labels_button(10002)), "{button} is on");
    nothing_goes_out(&mut l.app);
}

#[test]
fn a_red_row_prints_nothing_until_it_is_not_chosen_and_its_card_says_why() {
    let _one = alone();
    let p = &words().print;
    let mut rows = eight();
    rows[5][1] = "20000000000".to_string();
    rows[3][0] = "زعفران سرگل ممتاز صادراتی قائنات در جعبه خاتم کاری اصفهان".to_string();
    let mut l = listed(&rows);
    let pictures = pictures(&l.label, 8);
    let app = &mut l.app;
    open_print(app);
    see(app, &(p.must_fix)(&(p.row_names)(&[6])));
    nothing_goes_out(app);
    let cards = |app: &Headless| {
        (1..=8)
            .filter(|row| app.screen().matches(&format!("id:card-{row}")).unwrap())
            .collect::<Vec<_>>()
    };
    assert_eq!(cards(app), [1, 2, 3, 4, 5, 6, 7, 8]);
    press(app, &(p.filter_problems)(2));
    wait(app, "the cards with problems", |app| cards(app) == [4, 6]);
    fill(app, p.typed, "1-5, 7");
    assert_eq!(
        send(app, 7, &pictures),
        [(1, 1), (2, 1), (3, 1), (4, 2), (5, 1), (7, 1)]
    );
    // A press on a card shows that row on the label.
    open_print(app);
    app.press("id:card-6").unwrap();
    window_closed(app);
    wait(app, "row 6 of 8", |app| {
        let pager = app.screen().match_texts("id:pager").unwrap().join(" ");
        pager.contains('6') && pager.contains('8')
    });
}

#[test]
fn a_red_row_with_0_copies_is_not_printed_has_no_card_and_stops_nothing() {
    let _one = alone();
    let mut rows = eight()[..3].to_vec();
    (rows[1][1], rows[1][2]) = ("20000000000".to_string(), "0".to_string());
    let mut l = listed(&rows);
    let pictures = pictures(&l.label, 3);
    let app = &mut l.app;
    open_print(app);
    ready(app, 2);
    assert!(!app.screen().matches("id:card-2").unwrap());
    assert!(app.screen().matches("id:card-3").unwrap());
    assert_eq!(send(app, 2, &pictures), once(&[1, 3]));
}

/// The list as another program would write it: another name in each row.
fn newer(rows: &[[String; 3]]) -> Vec<[String; 3]> {
    let mut rows = rows.to_vec();
    for row in &mut rows {
        row[0] = format!("{} نو", row[0]);
    }
    rows
}

/// Changes the name of row 1 in the window, without saving.
fn change_name(app: &mut Headless, to: &str) {
    let cell = (words().list.cell)("name", 1);
    press_inside(app, &cell);
    fill(app, &cell, to);
    app.submit(&format!("label:{cell}")).unwrap();
    key(app, "escape");
}

#[test]
fn the_list_file_is_read_before_a_print() {
    let _one = alone();
    let p = &words().print;
    let rows = eight()[..3].to_vec();
    // The same content, written again, keeps the ticks.
    let mut l = listed(&rows);
    press_words(&mut l.app, words().top_bar.list);
    press(&mut l.app, &(words().list.tick)(2));
    std::fs::write(&l.list, csv(&rows)).unwrap();
    let pictures_of = pictures(&l.label, 3);
    open_print(&mut l.app);
    press(&mut l.app, &(p.ticked)(1));
    assert_eq!(send(&mut l.app, 1, &pictures_of), once(&[2]));

    // Changed before the window opens: the new values are printed, ticks are gone.
    let changed = newer(&rows);
    std::fs::write(&l.list, csv(&changed)).unwrap();
    let new_pictures = pictures(&l.label, 3);
    open_print(&mut l.app);
    see(&mut l.app, &(p.ticked)(0));
    assert_eq!(send(&mut l.app, 3, &new_pictures), once(&[1, 2, 3]));
    see(&mut l.app, &changed[0][0]);

    // Changed while the window is open: nothing is sent, the new values show.
    open_print(&mut l.app);
    ready(&mut l.app, 3);
    std::fs::write(&l.list, csv(&rows)).unwrap();
    nothing_sent();
    print(&mut l.app, 3);
    see(&mut l.app, &(words().message)(words().list.changed));
    l.app.wait(Duration::from_millis(500)).unwrap();
    assert_eq!(sent(), None);
    press_words(&mut l.app, words().files.ok);
    see(&mut l.app, &rows[0][0]);
}

#[test]
fn with_own_changes_and_a_changed_file_nothing_is_printed_or_changed() {
    let _one = alone();
    let rows = eight()[..3].to_vec();
    for open_first in [false, true] {
        let mut l = listed(&rows);
        press_words(&mut l.app, words().top_bar.list);
        change_name(&mut l.app, "mine");
        if open_first {
            open_print(&mut l.app);
            ready(&mut l.app, 3);
        }
        let changed = csv(&newer(&rows));
        std::fs::write(&l.list, &changed).unwrap();
        nothing_sent();
        if open_first {
            print(&mut l.app, 3);
        } else {
            key(&mut l.app, "ctrl+p");
        }
        l.app
            .wait_for_within("text:/another program/", WAIT)
            .unwrap();
        l.app.wait(Duration::from_millis(500)).unwrap();
        assert_eq!(sent(), None, "open first: {open_first}");
        press_words(&mut l.app, words().files.ok);
        nothing_goes_out(&mut l.app);
        assert_eq!(std::fs::read_to_string(&l.list).unwrap(), changed);
    }
}

#[test]
fn a_list_file_that_is_gone_or_not_readable_prints_nothing() {
    let _one = alone();
    let rows = eight()[..3].to_vec();
    let unreadable = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/data/lists/cp1256.csv");
    for gone_file in [true, false] {
        for open_first in [false, true] {
            let mut l = listed(&rows);
            if open_first {
                open_print(&mut l.app);
                ready(&mut l.app, 3);
            }
            if gone_file {
                std::fs::remove_file(&l.list).unwrap();
            } else {
                std::fs::copy(&unreadable, &l.list).unwrap();
            }
            nothing_sent();
            if open_first {
                print(&mut l.app, 3);
            } else {
                key(&mut l.app, "ctrl+p");
            }
            l.app.wait_for_within("text:/products.csv/", WAIT).unwrap();
            see(&mut l.app, words().files.problem);
            l.app.wait(Duration::from_millis(500)).unwrap();
            assert_eq!(sent(), None, "gone {gone_file}, open first {open_first}");
        }
    }
}

#[test]
fn print_stays_off_until_every_row_of_1000_is_checked_then_all_come_out() {
    let _one = alone();
    let rows: Vec<[String; 3]> = (0..1000)
        .map(|i| [format!("کالا {}", i + 1), shop_ean(i + 1), "1".to_string()])
        .collect();
    let mut l = listed(&rows);
    open_print(&mut l.app);
    nothing_sent();
    print(&mut l.app, 1000);
    let end = Instant::now() + Duration::from_secs(180);
    while sent().is_none() {
        assert!(Instant::now() < end, "no job");
        l.app.wait(Duration::from_millis(20)).unwrap();
    }
    window_closed(&mut l.app);
    let (_, labels) = job(&sent().unwrap());
    assert_eq!(labels.len(), 1000);
    let mut different: Vec<&Vec<u8>> = labels.iter().map(|label| &label.0).collect();
    different.sort();
    different.dedup();
    assert_eq!(different.len(), 1000);
}

/// A preview card pressed, and Enter on it, while the list is printing does
/// nothing: one job goes out, and the window works afterwards.
#[test]
fn a_card_pressed_while_the_list_prints_does_nothing() {
    let _one = alone();
    let rows: Vec<[String; 3]> = (0..200)
        .map(|i| [format!("کالا {}", i + 1), shop_ean(i + 1), "1".to_string()])
        .collect();
    for while_sent in [false, true] {
        let mut l = listed(&rows);
        std::fs::write(crate::common::folder().join("lp/slow"), "").unwrap();
        open_print(&mut l.app);
        ready(&mut l.app, 200);
        nothing_sent();
        print(&mut l.app, 200);
        if while_sent {
            let end = Instant::now() + Duration::from_secs(120);
            while jobs() == 0 {
                assert!(Instant::now() < end, "no call of lp");
                l.app.wait(Duration::from_millis(20)).unwrap();
            }
        } else {
            assert_eq!(jobs(), 0, "lp is not called yet");
        }
        let _ = l.app.press("id:card-1");
        let _ = l.app.press_key("enter");
        assert!(
            l.app.shows(words().print.printed_so_far),
            "the print window has closed, while sent: {while_sent}"
        );
        // It says that it was sent, and then closes.
        let sent_to = (words().print.sent)(FIRST);
        let end = Instant::now() + Duration::from_secs(120);
        while !l.app.shows(&sent_to) {
            assert!(
                Instant::now() < end,
                "not said as sent, {} calls of lp",
                jobs()
            );
            l.app.wait(Duration::from_millis(20)).unwrap();
        }
        window_closed(&mut l.app);
        l.app.wait(Duration::from_millis(1500)).unwrap();
        assert_eq!(jobs(), 1, "while sent: {while_sent}");
        assert_eq!(job(&sent().unwrap()).1.len(), 200);
        // The keys and the buttons work again.
        open_print(&mut l.app);
        l.app.back().unwrap();
        window_closed(&mut l.app);
    }
}

#[test]
fn what_was_printed_so_far_can_be_scrolled_to_the_oldest_print() {
    let _one = alone();
    std::fs::create_dir_all(log_file().parent().unwrap()).unwrap();
    let lines: String = (1..=100)
        .map(|n| format!("2026-01-01 10:00:00,Test_printer,line-{n:03},1,\n"))
        .collect();
    std::fs::write(log_file(), lines).unwrap();
    let mut app = start();
    open_print(&mut app);
    press_words(&mut app, words().print.printed_so_far);
    see(&mut app, "line-100");
    let outside_now = |app: &Headless| outside(app, "text:line-001", (1280.0, 800.0));
    assert!(outside_now(&app).is_some(), "100 lines fit into the window");
    app.scroll("text:line-001", Points(8000.0))
        .expect("the lines scroll");
    assert_eq!(outside_now(&app), None);
}

#[test]
fn turning_the_grid_on_does_not_change_what_is_printed() {
    let _one = alone();
    let mut app = start();
    add(&mut app, Text);
    fill(&mut app, words().settings.text, "grid check");
    open_print(&mut app);
    nothing_sent();
    print(&mut app, 1);
    let end = Instant::now() + WAIT;
    while sent().is_none() {
        assert!(Instant::now() < end, "nothing was sent without grid");
        app.wait(Duration::from_millis(10)).unwrap();
    }
    window_closed(&mut app);
    let without_grid = sent().expect("job without grid");

    press(&mut app, words().top_bar.grid);
    app.wait_for_within("id:grid", WAIT).unwrap();
    open_print(&mut app);
    nothing_sent();
    print(&mut app, 1);
    let end = Instant::now() + WAIT;
    while sent().is_none() {
        assert!(Instant::now() < end, "nothing was sent with grid");
        app.wait(Duration::from_millis(10)).unwrap();
    }
    window_closed(&mut app);
    let with_grid = sent().expect("job with grid");
    assert!(
        with_grid == without_grid,
        "printed bytes differed ({} vs {} bytes)",
        with_grid.len(),
        without_grid.len()
    );
}
