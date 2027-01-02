//! The list in the window and the settings of a column.

use std::path::{Path, PathBuf};
use std::time::Duration;

use barchasb::label::Column;
use barchasb_app::objects::ObjectType::Line;
use nsh_core::PasteEvent;
use nsh_testing::Headless;

use crate::helpers::*;

const NAMES: [&str; 3] = ["زعفران قائنات", "پسته اکبری", "چای لاهیجان"];
const BARCODES: [&str; 3] = ["2000000000015", "2000000000022", "2000000000039"];

fn rows() -> Vec<[String; 5]> {
    [
        ["1250000", "4.6 گرم"],
        ["780000", "500 گرم"],
        ["320000", "450 گرم"],
    ]
    .iter()
    .enumerate()
    .map(|(i, [price, weight])| [NAMES[i], price, BARCODES[i], weight, "1"].map(str::to_string))
    .collect()
}

fn csv(rows: &[[String; 5]]) -> String {
    let lines: String = rows.iter().map(|row| row.join(",") + "\r\n").collect();
    format!("name,price,barcode,weight,copies\r\n{lines}")
}

const LABEL: &str = r#"{"width_mm":100,"height_mm":60,"gap_mm":2,"list":{"file":"products.csv"},
    "objects":[
    {"type":"text","x_mm":5,"y_mm":2,"width_mm":90,"height_mm":15,"text":"{name}","size_pt":20},
    {"type":"text","x_mm":5,"y_mm":20,"width_mm":90,"height_mm":12,"text":"{price}","size_pt":14},
    {"type":"ean13","x_mm":5,"y_mm":36,"width_mm":45,"height_mm":20,"data":"{barcode}"}]}"#;

struct Sample {
    folder: PathBuf,
    list: PathBuf,
    label: PathBuf,
}

/// The files of a label with a list, not yet opened.
fn files_of(rows: &[[String; 5]], columns: Option<&str>) -> Sample {
    let folder = scratch();
    let (list, label) = (folder.join("products.csv"), folder.join("products.json"));
    std::fs::write(&list, csv(rows)).unwrap();
    let text = match columns {
        Some(columns) => LABEL.replacen('{', &format!("{{\"columns\":{columns},"), 1),
        None => LABEL.to_string(),
    };
    std::fs::write(&label, text).unwrap();
    Sample {
        folder,
        list,
        label,
    }
}

fn show_list(app: &mut Headless, rows: usize) {
    press_words(app, words().top_bar.list);
    see(app, &(words().list.rows)(rows));
}

/// The sample label, open with its list.
fn open_sample(rows: &[[String; 5]], columns: Option<&str>) -> (Headless, Sample) {
    let sample = files_of(rows, columns);
    let mut app = start_with(Some(&sample.label), &[("language", "en")]);
    see(&mut app, "products.json");
    show_list(&mut app, rows.len());
    (app, sample)
}

fn cell_name(column: &str, row: usize) -> String {
    format!("label:{}", (words().list.cell)(column, row))
}

/// The text of a cell.
fn cell(app: &Headless, column: &str, row: usize) -> String {
    let selector = cell_name(column, row);
    if let Ok(true) = app.screen().matches(&format!("{selector} >> {selector}")) {
        let text = app
            .screen()
            .input_text(&format!("{selector} >> {selector}"));
        if let Ok(Some(text)) = text {
            return text.to_string();
        }
    }
    let texts = app.screen().match_texts(&selector).unwrap();
    texts
        .first()
        .map(|text| text.trim().to_string())
        .unwrap_or_default()
}

/// Puts the cursor into a cell and types over its value.
pub fn type_in(app: &mut Headless, column: &str, row: usize, value: &str) {
    let selector = cell_name(column, row);
    let input = format!("{selector} >> {selector}");
    if !app.screen().matches(&input).unwrap() {
        press_inside(app, &(words().list.cell)(column, row));
    }
    app.clear(&input).unwrap();
    app.type_text(&input, value).unwrap();
}

fn change(app: &mut Headless, column: &str, row: usize, value: &str) {
    type_in(app, column, row, value);
    key(app, "enter");
    key(app, "escape");
}

fn not_saved(app: &Headless) -> bool {
    app.shows(&format!("● {}", words().list.not_saved))
}

fn save_list(app: &mut Headless) {
    // Off while another file is read or written, for example just after Ctrl+S.
    until_on(app, &format!("text:{}", words().list.save));
    press_words(app, words().list.save);
}

fn pager(app: &Headless) -> String {
    let texts = app.screen().match_texts("id:pager").unwrap();
    texts
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn at_row(app: &Headless, row: usize, of: usize) {
    let p = &words().pager;
    let text = pager(app).replace(' ', "");
    let expected = format!("{}{row}{}{of}", p.row, p.of);
    assert!(text.contains(&expected), "{text:?} is not {expected:?}");
}

#[test]
fn the_list_of_the_label_is_shown_with_a_row_for_each_product() {
    let (mut app, _sample) = open_sample(&rows(), None);
    assert_eq!(cell(&app, "name", 2), NAMES[1]);
    assert_eq!(cell(&app, "barcode", 3), BARCODES[2]);
    // The file's values, not the formatted ones.
    assert_eq!(cell(&app, "price", 1), "1250000");
    see(&mut app, "products.csv");
    assert!(!marked(&app) && !not_saved(&app));
}

#[test]
fn the_pager_and_page_up_and_down_go_through_the_rows() {
    let (mut app, _sample) = open_sample(&rows(), None);
    at_row(&app, 1, 3);
    press(&mut app, words().pager.next);
    at_row(&app, 2, 3);
    key(&mut app, "pagedown");
    key(&mut app, "pagedown");
    at_row(&app, 3, 3);
    key(&mut app, "pageup");
    at_row(&app, 2, 3);
}

#[test]
fn enter_goes_down_tab_to_the_side_escape_takes_back_and_each_stay_is_one_step() {
    let (mut app, sample) = open_sample(&rows(), None);
    let before = std::fs::read(&sample.list).unwrap();
    type_in(&mut app, "price", 1, "111");
    key(&mut app, "enter");
    // Enter went down: typing goes into row 2.
    type_in(&mut app, "price", 2, "222");
    key(&mut app, "tab");
    type_in(&mut app, "barcode", 2, "wrong");
    key(&mut app, "escape");
    assert_eq!(
        [
            cell(&app, "price", 1),
            cell(&app, "price", 2),
            cell(&app, "barcode", 2)
        ],
        ["111", "222", BARCODES[1]]
    );
    // Changing the list does not make the label unsaved, and saves no file.
    assert!(!marked(&app) && not_saved(&app));
    assert!(std::fs::read(&sample.list).unwrap() == before);
    key(&mut app, "ctrl+z");
    assert_eq!(
        [cell(&app, "price", 1), cell(&app, "price", 2)],
        ["111", "780000"]
    );
    key(&mut app, "ctrl+z");
    assert_eq!(cell(&app, "price", 1), "1250000");
    assert!(!not_saved(&app));
    key(&mut app, "ctrl+shift+z");
    assert_eq!(cell(&app, "price", 1), "111");
}

#[test]
fn ctrl_s_saves_only_the_label_save_list_only_the_list() {
    let (mut app, sample) = open_sample(&rows(), None);
    let list_before = std::fs::read(&sample.list).unwrap();
    let written = std::fs::read_to_string(&sample.label).unwrap();
    change(&mut app, "price", 1, "999");
    key(&mut app, "ctrl+s");
    let label = sample.label.clone();
    wait(&mut app, "saved label", |_| {
        std::fs::read_to_string(&label).unwrap() != written
    });
    let label_before = std::fs::read(&sample.label).unwrap();
    assert!(std::fs::read(&sample.list).unwrap() == list_before);
    assert!(not_saved(&app));
    save_list(&mut app);
    let list = sample.list.clone();
    wait(&mut app, "saved list", |_| {
        std::fs::read_to_string(&list)
            .unwrap()
            .contains("999,2000000000015")
    });
    wait(&mut app, "the list as saved", |app| !not_saved(app));
    assert!(std::fs::read(&sample.label).unwrap() == label_before);
}

#[test]
fn a_list_that_another_program_changed_is_not_overwritten() {
    let (mut app, sample) = open_sample(&rows(), None);
    change(&mut app, "price", 1, "111");
    let mut others = rows()[..1].to_vec();
    others[0][1] = "5".to_string();
    std::fs::write(&sample.list, csv(&others)).unwrap();
    save_list(&mut app);
    app.wait_for_within("text:/changed by another program/", WAIT)
        .unwrap();
    assert_eq!(std::fs::read_to_string(&sample.list).unwrap(), csv(&others));
    press_words(&mut app, words().files.ok);
    gone(&mut app, &format!("text:{}", words().files.problem));
    assert_eq!(cell(&app, "price", 1), "111");
    assert!(not_saved(&app));
}

#[test]
fn read_again_shows_the_new_file_and_asks_first_if_there_are_own_changes() {
    let (mut app, sample) = open_sample(&rows(), None);
    let mut other = rows()[..1].to_vec();
    other[0][1] = "5".to_string();
    std::fs::write(&sample.list, csv(&other)).unwrap();
    press_words(&mut app, words().list.read_again);
    see(&mut app, &(words().list.rows)(1));
    assert_eq!(cell(&app, "price", 1), "5");
    // The old price does not come back.
    key(&mut app, "ctrl+z");
    assert_eq!(cell(&app, "price", 1), "5");

    change(&mut app, "price", 1, "7");
    press_words(&mut app, words().list.read_again);
    see(&mut app, words().unsaved.list_body);
    press_words(&mut app, words().unsaved.cancel);
    gone(&mut app, &format!("text:{}", words().unsaved.title));
    assert_eq!(cell(&app, "price", 1), "7");
    press_words(&mut app, words().list.read_again);
    press_words(&mut app, words().unsaved.discard);
    gone(&mut app, &format!("text:{}", words().unsaved.title));
    wait(&mut app, "the value of the file", |app| {
        cell(app, "price", 1) == "5"
    });
    assert!(!not_saved(&app));
}

#[test]
fn a_new_label_with_changes_in_the_list_asks() {
    for save in [true, false] {
        let (mut app, sample) = open_sample(&rows(), None);
        change(&mut app, "price", 1, "111");
        press(&mut app, words().top_bar.new);
        see(&mut app, words().unsaved.list_body);
        press_words(
            &mut app,
            if save {
                words().unsaved.save
            } else {
                words().unsaved.discard
            },
        );
        see(&mut app, words().new_label.empty);
        press_words(&mut app, words().new_label.empty);
        see(&mut app, words().top_bar.untitled);
        let written = std::fs::read_to_string(&sample.list).unwrap();
        assert_eq!(written.contains(",111,"), save);
    }
}

#[test]
fn the_question_names_the_label_and_the_list_and_save_saves_both() {
    let (mut app, sample) = open_sample(&rows(), None);
    change(&mut app, "price", 1, "111");
    add(&mut app, Line);
    press(&mut app, words().top_bar.new);
    see(&mut app, words().unsaved.both_body);
    press_words(&mut app, words().unsaved.cancel);
    gone(&mut app, &format!("text:{}", words().unsaved.title));
    assert!(marked(&app));
    press(&mut app, words().top_bar.new);
    press_words(&mut app, words().unsaved.save);
    see(&mut app, words().new_label.empty);
    assert!(
        std::fs::read_to_string(&sample.list)
            .unwrap()
            .contains(",111,")
    );
    assert_eq!(count(&label_in(&sample.label)), 4);
}

fn lists() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/data/lists")
}

fn refused(app: &mut Headless) {
    app.wait_for_within("text:/the quotes \\(\"\\) on line 2 are wrong/", WAIT)
        .unwrap();
    press_words(app, words().files.ok);
    gone(app, &format!("text:{}", words().files.problem));
}

#[test]
fn a_list_with_wrong_quotes_is_refused_and_the_one_before_stays() {
    let (mut app, sample) = open_sample(&rows(), None);
    let broken = lists().join("unclosed-quote.csv");
    app.on_open_dialog(vec![broken.clone()]).unwrap();
    press_words(&mut app, words().list.change);
    refused(&mut app);
    see(&mut app, &(words().list.rows)(3));
    see(&mut app, "products.csv");
    std::fs::copy(&broken, &sample.list).unwrap();
    press_words(&mut app, words().list.read_again);
    refused(&mut app);
    see(&mut app, &(words().list.rows)(3));
    assert_eq!(cell(&app, "price", 1), "1250000");
    drop(app);

    let sample = files_of(&rows(), None);
    std::fs::copy(&broken, &sample.list).unwrap();
    let mut app = start_with(Some(&sample.label), &[("language", "en")]);
    refused(&mut app);
    see(&mut app, "products.json");
    see(&mut app, &(words().list.rows)(0));
}

#[test]
fn a_label_whose_list_is_gone_opens_and_the_message_names_the_file() {
    let sample = files_of(&rows(), None);
    std::fs::remove_file(&sample.list).unwrap();
    let mut app = start_with(Some(&sample.label), &[("language", "en")]);
    app.wait_for_within("text:/products.csv/", WAIT).unwrap();
    see(&mut app, words().files.problem);
    press_words(&mut app, words().files.ok);
    gone(&mut app, &format!("text:{}", words().files.problem));
    see(&mut app, "products.json");
}

#[test]
fn an_excel_file_is_not_written_the_list_becomes_a_new_csv_file() {
    for name in ["products.xlsx", "products.xls", "products.ods"] {
        let sample = files_of(&rows(), None);
        let excel = sample.folder.join(name);
        std::fs::copy(lists().join(name), &excel).unwrap();
        let label = LABEL.replace("products.csv", name);
        std::fs::write(&sample.label, label).unwrap();
        let mut app = start_with(Some(&sample.label), &[("language", "en")]);
        see(&mut app, "products.json");
        show_list(&mut app, 3);
        change(&mut app, "price", 1, "111");
        let copy = sample.folder.join("copy.csv");
        // Cancel saves nothing.
        app.on_save_dialog(None).unwrap();
        let asked = app.screen().file_requests().len();
        save_list(&mut app);
        wait(&mut app, "the file window", |app| {
            app.screen().file_requests().len() > asked
        });
        app.wait(Duration::from_millis(300)).unwrap();
        assert!(!copy.exists() && not_saved(&app), "{name}");
        app.on_save_dialog(Some(copy.clone())).unwrap();
        save_list(&mut app);
        see(&mut app, "copy.csv");
        assert!(
            std::fs::read_to_string(&copy)
                .unwrap()
                .contains("111,2000000000015")
        );
        // From now on the CSV file is the list.
        change(&mut app, "price", 1, "222");
        app.on_save_dialog(None).unwrap();
        save_list(&mut app);
        let written = copy.clone();
        wait(&mut app, "saved in place", |_| {
            std::fs::read_to_string(&written)
                .unwrap()
                .contains("222,2000000000015")
        });
        // The keys wait while the list is still being written.
        wait(&mut app, "the list as saved", |app| !not_saved(app));
        until_on(&mut app, &format!("label:{}", words().top_bar.save));
        key(&mut app, "ctrl+s");
        let file = sample.label.clone();
        wait(&mut app, "the label with the new list", |_| {
            std::fs::read_to_string(&file).unwrap().contains("copy.csv")
        });
        assert!(std::fs::read(&excel).unwrap() == std::fs::read(lists().join(name)).unwrap());
    }
}

#[test]
fn another_sheet_can_be_chosen_and_the_file_stays_as_it_is() {
    let sample = files_of(&rows(), None);
    let excel = sample.folder.join("products.xlsx");
    std::fs::copy(lists().join("products.xlsx"), &excel).unwrap();
    std::fs::write(
        &sample.label,
        LABEL.replace("products.csv", "products.xlsx"),
    )
    .unwrap();
    let mut app = start_with(Some(&sample.label), &[("language", "en")]);
    see(&mut app, "products.json");
    show_list(&mut app, 3);
    press(&mut app, words().list.sheet);
    press_option(&mut app, "Second sheet");
    see(&mut app, &(words().list.rows)(2));
    assert_eq!(cell(&app, "name", 1), "other");
    assert_eq!(cell(&app, "price", 2), "6");
    assert!(
        std::fs::read(&excel).unwrap() == std::fs::read(lists().join("products.xlsx")).unwrap()
    );
    assert!(marked(&app));
}

#[test]
fn save_before_another_sheet_writes_a_csv_file_and_then_shows_that_sheet_of_the_excel_file() {
    let sample = files_of(&rows(), None);
    let excel = sample.folder.join("products.xlsx");
    std::fs::copy(lists().join("products.xlsx"), &excel).unwrap();
    let label = LABEL.replace("products.csv", "products.xlsx");
    std::fs::write(&sample.label, label).unwrap();
    let mut app = start_with(Some(&sample.label), &[("language", "en")]);
    see(&mut app, "products.json");
    show_list(&mut app, 3);
    change(&mut app, "price", 1, "111");
    let copy = sample.folder.join("copy.csv");
    app.on_save_dialog(Some(copy.clone())).unwrap();
    press(&mut app, words().list.sheet);
    press_option(&mut app, "Second sheet");
    see(&mut app, words().unsaved.title);
    press_words(&mut app, words().unsaved.save);
    see(&mut app, &(words().list.rows)(2));
    assert_eq!(cell(&app, "name", 1), "other");
    let written = std::fs::read_to_string(&copy).unwrap();
    assert!(written.contains("111,2000000000015"), "{written}");
    // The label keeps the Excel file and the sheet, not the CSV file.
    until_on(&mut app, &format!("label:{}", words().top_bar.save));
    save_label(&mut app);
    let list = label_in(&sample.label).list.expect("a list");
    assert!(list.file.ends_with("products.xlsx"), "{}", list.file);
    assert_eq!(list.sheet.as_deref(), Some("Second sheet"));
    assert!(
        std::fs::read(&excel).unwrap() == std::fs::read(lists().join("products.xlsx")).unwrap()
    );
}

#[test]
fn a_list_that_fills_the_page_is_closed_and_the_keys_act_on_the_label_again() {
    type Close = fn(&mut Headless);
    let closes: [(&str, Close); 2] = [
        ("its X", |app| press(app, words().list.close)),
        ("the top bar", |app| press_words(app, words().top_bar.list)),
    ];
    for (name, close) in closes {
        let (mut app, sample) = open_sample(&rows(), None);
        key(&mut app, "ctrl+a");
        press(&mut app, words().list.fill);
        see(&mut app, &(words().list.rows)(3));
        close(&mut app);
        gone(&mut app, &format!("label:{}", words().list.close));
        key(&mut app, "right");
        save_label(&mut app);
        let x = label_in(&sample.label).objects[0].area().x_mm;
        assert_eq!(x, 5.5, "closed with {name}");
        show_list(&mut app, 3);
        assert!(
            app.screen()
                .matches(&format!("label:{}", words().list.close))
                .unwrap(),
            "closed with {name}: one press opens it again"
        );
    }
}

/// Saves the label with its key, and waits until the mark of a change is gone.
fn save_label(app: &mut Headless) {
    key(app, "ctrl+s");
    wait(app, "saved label", |app| !marked(app));
}

#[test]
fn rows_that_cannot_be_printed_are_red_rows_to_look_at_yellow() {
    let mut list = rows();
    list[1][2] = "20000000000".to_string();
    list[2][0] = "زعفران سرگل ممتاز صادراتی قائنات در جعبه خاتم کاری اصفهان".to_string();
    let (mut app, _sample) = open_sample(&list, None);
    let p = &words().pager;
    let red = format!("label:{}", (p.red)(1));
    let yellow = format!("label:{}", (p.yellow)(1));
    app.wait_for_within(&red, WAIT).unwrap();
    app.wait_for_within(&yellow, WAIT).unwrap();
    app.press(&red).unwrap();
    at_row(&app, 2, 3);
    app.press(&yellow).unwrap();
    at_row(&app, 3, 3);
    // Fixed, the row is white again.
    change(&mut app, "barcode", 2, BARCODES[1]);
    gone(&mut app, &red);
}

// --- The settings of a column ---

const COLUMNS: &str = r#"{"price":{"show":"number","persian_digits":true,"thousands":true},
    "weight":{"persian_digits":true},"barcode":{"show":"barcode"}}"#;

fn settings_of(app: &mut Headless, name: &str) {
    press(app, &(words().list.settings)(name));
    see(app, &(words().column.title)(name));
}

fn done(app: &mut Headless) {
    press_words(app, words().column.done);
    gone(app, &format!("text:{}", words().column.done));
}

fn previews(app: &mut Headless, value: &str) {
    app.wait_for_within(&format!("text:/{}/", regex::escape(value)), WAIT)
        .unwrap_or_else(|error| panic!("{value}: {error}"));
}

fn saved_columns(app: &mut Headless, label: &Path) -> std::collections::BTreeMap<String, Column> {
    let before = std::fs::read_to_string(label).unwrap();
    key(app, "ctrl+s");
    let file = label.to_path_buf();
    wait(app, "saved label", |_| {
        std::fs::read_to_string(&file).unwrap() != before
    });
    label_in(label).columns
}

#[test]
fn the_format_of_each_column_is_chosen_shown_for_the_row_and_saved() {
    let (mut app, sample) = open_sample(&rows(), None);
    let c = &words().column;
    settings_of(&mut app, "price");
    press(&mut app, c.number);
    previews(&mut app, "1250000");
    press(&mut app, "۱۲۳");
    previews(&mut app, "۱۲۵۰۰۰۰");
    press(&mut app, &(c.thousands)(true));
    previews(&mut app, "۱٬۲۵۰٬۰۰۰");
    done(&mut app);
    settings_of(&mut app, "weight");
    press(&mut app, "۱۲۳");
    previews(&mut app, "۴٫۶ گرم");
    done(&mut app);
    settings_of(&mut app, "barcode");
    press(&mut app, c.barcode);
    done(&mut app);
    let columns = saved_columns(&mut app, &sample.label);
    let wanted: std::collections::BTreeMap<String, Column> = serde_json::from_str(COLUMNS).unwrap();
    assert_eq!(columns, wanted);
}

#[test]
fn cancel_and_escape_change_nothing_and_done_can_be_undone() {
    let (mut app, _sample) = open_sample(&rows(), Some(COLUMNS));
    for escape in [false, true] {
        settings_of(&mut app, "price");
        press(&mut app, "123");
        if escape {
            app.back().unwrap();
        } else {
            press_words(&mut app, words().column.cancel);
        }
        gone(&mut app, &format!("text:{}", words().column.done));
        assert!(!marked(&app), "escape {escape}");
    }
    settings_of(&mut app, "price");
    fill(&mut app, words().column.formula, "{price} * 2");
    previews(&mut app, "۲٬۵۰۰٬۰۰۰");
    done(&mut app);
    assert!(marked(&app));
    key(&mut app, "ctrl+z");
    assert!(!marked(&app));
}

#[test]
fn removing_a_calculated_column_leaves_nothing_of_its_format() {
    let with_total = COLUMNS.replacen(
        '{',
        r#"{"total":{"show":"number","thousands":true,"persian_digits":true,"formula":"{price} * 2"},"#,
        1,
    );
    let (mut app, sample) = open_sample(&rows(), Some(&with_total));
    settings_of(&mut app, "total");
    fill(&mut app, words().column.own_formula, "");
    see(&mut app, words().column.removes);
    done(&mut app);
    let total = format!("label:{}", (words().list.settings)("total"));
    assert!(!app.screen().matches(&total).unwrap());
    let wanted: std::collections::BTreeMap<String, Column> = serde_json::from_str(COLUMNS).unwrap();
    assert_eq!(saved_columns(&mut app, &sample.label), wanted);
}

#[test]
fn a_formula_shows_what_the_row_becomes_or_why_it_cannot() {
    let (mut app, _sample) = open_sample(&rows(), Some(COLUMNS));
    settings_of(&mut app, "price");
    for (typed, shown) in [
        ("{price} * 1.1", "۱٬۳۷۵٬۰۰۰"),
        ("{prise} * 1.1", "there is no column \"prise\""),
        ("{price} / 0", "divided by 0"),
        ("({price}", "a ) is missing"),
    ] {
        fill(&mut app, words().column.formula, typed);
        previews(&mut app, shown);
    }
}

#[test]
fn a_new_column_with_a_formula_is_calculated_without_one_it_is_empty() {
    let (mut app, sample) = open_sample(&rows(), Some(COLUMNS));
    let c = &words().column;
    let before = std::fs::read(&sample.list).unwrap();
    let add_column = |app: &mut Headless| {
        press_words(app, words().list.column);
        see(app, words().column.new_title);
    };
    let can_save = |app: &Headless| {
        app.screen()
            .enabled(&format!("role:button[{}]", words().column.done))
            .unwrap()
    };
    add_column(&mut app);
    assert!(!can_save(&app));
    for (name, why) in [
        ("price", c.name_taken),
        ("today", c.name_taken),
        ("a{b}", c.wrong_name),
        ("a\"b", c.wrong_name),
    ] {
        fill(&mut app, c.name, name);
        see(&mut app, why);
        assert!(!can_save(&app), "{name}");
    }
    fill(&mut app, c.name, "new price");
    fill(&mut app, c.new_formula, "round({price} * 1.1, -5)");
    previews(&mut app, "1400000");
    done(&mut app);
    assert_eq!(
        [cell(&app, "new price", 1), cell(&app, "new price", 2)],
        ["1400000", "900000"]
    );
    // A calculated cell cannot be edited.
    let calculated = cell_name("new price", 1);
    press_inside(&mut app, &(words().list.cell)("new price", 1));
    assert!(
        !app.screen()
            .matches(&format!("{calculated} >> {calculated}"))
            .unwrap()
    );

    add_column(&mut app);
    fill(&mut app, c.name, "note");
    done(&mut app);
    type_in(&mut app, "note", 2, "hello");
    key(&mut app, "escape");
    assert!(std::fs::read(&sample.list).unwrap() == before);
    let columns = saved_columns(&mut app, &sample.label);
    assert_eq!(columns["new price"].formula, "round({price} * 1.1, -5)");
}

#[test]
fn the_column_buttons_put_the_name_where_the_cursor_is() {
    let (mut app, _sample) = open_sample(&rows(), Some(COLUMNS));
    app.press("label:Text >> nth=0").unwrap();
    let text = words().settings.text;
    see(&mut app, text);
    fill(&mut app, text, "ab");
    press(&mut app, &(words().insert.value)("price"));
    assert_eq!(value(&app, text), "ab{price}");
    press(&mut app, &(words().insert.value)("today"));
    assert_eq!(value(&app, text), "ab{price}{today}");
}

#[test]
fn without_a_list_a_new_column_needs_a_formula_and_today_has_only_a_style() {
    let mut app = start();
    let c = &words().column;
    press_words(&mut app, words().top_bar.list);
    see(&mut app, words().list.no_list);
    press_words(&mut app, words().list.column);
    fill(&mut app, c.name, "expiry");
    let done_button = format!("role:button[{}]", c.done);
    assert!(!app.screen().enabled(&done_button).unwrap());
    // Without a list this is not a column of the list: the plain title.
    fill(&mut app, c.own_formula, "months({today}, 6)");
    assert!(app.screen().enabled(&done_button).unwrap());
    done(&mut app);
    settings_of(&mut app, "today");
    see(&mut app, c.date_style);
    for label in [c.formula, c.new_formula, c.own_formula] {
        assert!(!app.screen().matches(&format!("label:{label}")).unwrap());
    }
    press(&mut app, "2026-12-25");
    done(&mut app);
    let shown = cell(&app, "today", 1);
    assert!(
        shown.len() == 10 && shown.chars().filter(|c| *c == '-').count() == 2,
        "{shown:?}"
    );
}

/// How many ticked rows the print window would print.
fn ticked_rows(app: &mut Headless, rows: usize) {
    open_print(app);
    see(app, &(words().print.ticked)(rows));
    key(app, "escape");
    gone(app, &format!("text:{}", words().print.printed_so_far));
}

/// Ticks are row numbers: after rows were put in before them, they would mean
/// other products.
#[test]
fn a_saved_empty_row_brought_back_takes_the_ticks_away() {
    let (mut app, sample) = open_sample(&rows(), None);
    for column in ["name", "price", "barcode", "weight", "copies"] {
        type_in(&mut app, column, 2, "");
        key(&mut app, "enter");
    }
    save_list(&mut app);
    see(&mut app, &(words().list.rows)(2));
    assert_eq!(
        std::fs::read_to_string(&sample.list)
            .unwrap()
            .lines()
            .count(),
        3
    );

    press(&mut app, &(words().list.tick)(2));
    ticked_rows(&mut app, 1);
    undo(&mut app);
    see(&mut app, &(words().list.rows)(3));
    ticked_rows(&mut app, 0);
}

#[test]
fn read_again_of_a_changed_file_takes_the_ticks_away() {
    let (mut app, sample) = open_sample(&rows(), None);
    press(&mut app, &(words().list.tick)(2));
    ticked_rows(&mut app, 1);
    // The same number of rows, in another order.
    let mut other = rows();
    other.reverse();
    other[0][1] = "555".to_string();
    std::fs::write(&sample.list, csv(&other)).unwrap();
    press_words(&mut app, words().list.read_again);
    wait(&mut app, "the new file", |app| {
        cell(app, "price", 1) == "555"
    });
    ticked_rows(&mut app, 0);
}

/// What is typed while the list is read would be lost, so no cell opens then.
#[test]
fn no_cell_opens_while_the_list_is_read() {
    let (mut app, sample) = open_sample(&rows(), None);
    // A pipe in the place of the file: reading it lasts until something is written.
    std::fs::remove_file(&sample.list).unwrap();
    let made = std::process::Command::new("mkfifo")
        .arg(&sample.list)
        .status()
        .unwrap();
    assert!(made.success());
    let (now, told) = std::sync::mpsc::channel::<()>();
    let (path, content) = (sample.list.clone(), csv(&rows()));
    let writer = std::thread::spawn(move || {
        // Written in the end also when the test fails, so that nothing hangs.
        let _ = told.recv_timeout(WAIT);
        std::fs::write(path, content).unwrap();
    });
    press_words(&mut app, words().list.read_again);
    press_inside(&mut app, &(words().list.cell)("price", 1));
    let selector = cell_name("price", 1);
    let open = app
        .screen()
        .matches(&format!("{selector} >> {selector}"))
        .unwrap();
    assert!(!writer.is_finished(), "the list was read before the press");
    now.send(()).unwrap();
    writer.join().unwrap();
    assert!(!open, "a field opened in the cell");
}

/// A tab would divide the value in two in the file of the list. Line breaks:
/// R29 of the real window, the headless field takes them out itself.
#[test]
fn a_pasted_tab_does_not_get_into_a_cell() {
    let (mut app, _sample) = open_sample(&rows(), None);
    type_in(&mut app, "name", 1, "");
    let selector = cell_name("name", 1);
    let mut pasted = PasteEvent::default();
    pasted.text = "green\ttea".to_string();
    app.paste(&format!("{selector} >> {selector}"), &pasted)
        .unwrap();
    wait(&mut app, "the pasted value", |app| {
        cell(app, "name", 1).contains("tea")
    });
    assert_eq!(cell(&app, "name", 1), "green tea");
}

/// The field of a cell that is partly out of view comes into view as a whole.
#[test]
fn a_cell_at_the_edge_of_a_wide_list_is_brought_into_view() {
    let folder = scratch();
    let names: Vec<String> = (1..=14).map(|i| format!("column{i:02}")).collect();
    let values: Vec<String> = (1..=14).map(|i| format!("value{i:02}")).collect();
    std::fs::write(
        folder.join("products.csv"),
        format!("{}\n{}\n", names.join(","), values.join(",")),
    )
    .unwrap();
    let label = folder.join("wide.json");
    std::fs::write(
        &label,
        r#"{"width_mm":100,"height_mm":60,"gap_mm":2,"list":{"file":"products.csv"},"objects":[]}"#,
    )
    .unwrap();
    let mut app = start_with(Some(&label), &[("language", "en")]);
    see(&mut app, "wide.json");
    show_list(&mut app, 1);
    let edges = |app: &Headless, name: &str| {
        let first = format!("{} >> nth=0", cell_name(name, 1));
        let layout = app.screen().layout(&first).unwrap()?;
        let left = layout.bounds.origin.x.0;
        Some((left, left + layout.bounds.size.width.0))
    };
    let cut = names
        .iter()
        .find(|name| edges(&app, name).is_some_and(|(left, right)| left < 1270.0 && right > 1281.0))
        .expect("a cell that the window cuts");
    press_inside(&mut app, &(words().list.cell)(cut, 1));
    wait(&mut app, "the whole field in the window", |app| {
        edges(app, cut).is_some_and(|(left, right)| left >= 0.0 && right <= 1281.5)
    });
}

/// The row on the label is in view after a shorter list comes, also when the table
/// was scrolled far down before.
#[test]
fn a_shorter_list_is_shown_from_the_row_on_the_label() {
    let many = |count: usize| -> Vec<[String; 5]> {
        vec![["Tea", "320000", "2000000000039", "450", "1"].map(String::from); count]
    };
    let same = csv(&many(12));
    let other_columns = format!("name,shelf\n{}", "Rice,7\n".repeat(12));
    let mut wrong = Vec::new();
    // Another list starts at its first row, a list read again stays at its last one.
    for (how, content, on_label) in [
        ("another list with the same columns", Some(&same), 1),
        ("another list with other columns", Some(&other_columns), 1),
        ("Read again of a list that became shorter", None, 12),
    ] {
        let (mut app, sample) = open_sample(&many(200), None);
        for _ in 1..78 {
            key(&mut app, "pagedown");
        }
        let shows = |app: &Headless, row: usize| {
            let cell = format!("{} >> nth=0", cell_name("name", row));
            outside(app, &cell, (1280.0, 800.0))
        };
        wait(&mut app, "row 78 in the table", |app| {
            shows(app, 78).is_none()
        });
        at_row(&app, 78, 200);
        if let Some(content) = content {
            let other = sample.folder.join("other.csv");
            std::fs::write(&other, content).unwrap();
            app.on_open_dialog(vec![other]).unwrap();
            press_words(&mut app, words().list.change);
        } else {
            std::fs::write(&sample.list, &same).unwrap();
            press_words(&mut app, words().list.read_again);
        }
        see(&mut app, &(words().list.rows)(12));
        // As long as it takes for the row to come into view, and then it stays.
        let end = std::time::Instant::now() + WAIT;
        while shows(&app, on_label).is_some() && std::time::Instant::now() < end {
            app.wait(Duration::from_millis(10)).unwrap();
        }
        app.wait(Duration::from_millis(600)).unwrap();
        at_row(&app, on_label, 12);
        if let Some(what) = shows(&app, on_label) {
            wrong.push(format!("{how}: {what}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// With a list a row number and its tick are one stop of Tab, the tick. Twelve
/// stops back from the end of the window are five cells and a tick, and five
/// cells and a tick again: the tick of row 2.
#[test]
fn a_row_number_is_one_stop_of_tab() {
    let (mut app, _sample) = open_sample(&rows(), None);
    for _ in 0..12 {
        key(&mut app, "shift+tab");
    }
    key(&mut app, "space");
    ticked_rows(&mut app, 1);
}

#[test]
fn a_press_on_a_row_number_leaves_the_cell_that_is_typed_in() {
    let (mut app, _sample) = open_sample(&rows(), None);
    type_in(&mut app, "name", 1, "Saffron A");
    // The number itself: its text is the second "2" of the window, after a size
    // in the settings.
    app.press("text:2 >> nth=1").unwrap();
    wait(&mut app, "row 2 on the label", |app| {
        let p = &words().pager;
        pager(app)
            .replace(' ', "")
            .contains(&format!("{}2{}3", p.row, p.of))
    });
    app.press_char("q").unwrap();
    assert_eq!(cell(&app, "name", 1), "Saffron A");
    at_row(&app, 2, 3);
    ticked_rows(&mut app, 0);
}

// --- Searching the list ---

#[test]
fn search_filters_rows_keeps_real_row_numbers_and_ticks() {
    let (mut app, _sample) = open_sample(&rows(), None);
    let w = &words().list;

    // Searching by Arabic kaf/yeh + Persian digits matches across columns in row 2.
    fill(&mut app, w.search, "اكبري ۵۰۰");
    see(&mut app, &(w.matching_rows)(1, 3));
    assert_eq!(cell(&app, "name", 2), NAMES[1]);

    // Searching by Arabic yeh matches Persian yeh in row 3.
    fill(&mut app, w.search, "چاي");
    see(&mut app, &(w.matching_rows)(1, 3));
    assert_eq!(cell(&app, "name", 3), NAMES[2]);
    assert!(!app.screen().matches(&cell_name("name", 1)).unwrap());
    assert!(!app.screen().matches(&cell_name("name", 2)).unwrap());

    // Ticking the filtered row ticks row 3, and Enter in the search box shows it on the label.
    press(&mut app, &(w.tick)(3));
    ticked_rows(&mut app, 1);
    app.submit(&format!("label:{}", w.search)).unwrap();
    at_row(&app, 3, 3);

    // No matches shows an empty state.
    fill(&mut app, w.search, "does-not-exist");
    see(&mut app, &(w.matching_rows)(0, 3));
    see(&mut app, w.no_matches);

    // Clearing restores all rows.
    press(&mut app, w.clear_search);
    see(&mut app, &(w.rows)(3));
    assert_eq!(value(&app, w.search), "");
    assert_eq!(cell(&app, "name", 1), NAMES[0]);
}

#[test]
fn ctrl_f_opens_and_focuses_search_enter_cycles_and_escape_clears() {
    let sample = files_of(&rows(), None);
    let mut app = start_with(Some(&sample.label), &[("language", "en")]);
    see(&mut app, "products.json");
    let w = &words().list;

    // Ctrl+F opens the closed list and puts focus straight into the search box.
    key(&mut app, "ctrl+f");
    see(&mut app, &(w.rows)(3));
    app.press_char("7").unwrap();
    wait(&mut app, "typed into focused search", |app| {
        value(app, w.search) == "7"
    });
    see(&mut app, &(w.matching_rows)(1, 3));
    assert_eq!(cell(&app, "name", 2), NAMES[1]);

    // Persian digit "۴" matches rows 1 (4.6 گرم) and 3 (450 گرم), not row 2.
    fill(&mut app, w.search, "۴");
    see(&mut app, &(w.matching_rows)(2, 3));
    assert!(!app.screen().matches(&cell_name("name", 2)).unwrap());
    assert_eq!(cell(&app, "name", 1), NAMES[0]);
    assert_eq!(cell(&app, "name", 3), NAMES[2]);

    // Row 1 is on the label: Enter steps to row 3, then wraps back to row 1.
    at_row(&app, 1, 3);
    app.submit(&format!("label:{}", w.search)).unwrap();
    at_row(&app, 3, 3);
    app.submit(&format!("label:{}", w.search)).unwrap();
    at_row(&app, 1, 3);

    // Escape clears the search and leaves the field.
    key(&mut app, "escape");
    see(&mut app, &(w.rows)(3));
    assert_eq!(value(&app, w.search), "");
}

#[test]
fn editing_a_filtered_row_stays_open_enter_goes_to_next_match_and_add_row_clears_search() {
    let custom = vec![
        ["Alpha tea", "100", BARCODES[0], "100 g", "1"].map(String::from),
        ["Beta coffee", "200", BARCODES[1], "200 g", "1"].map(String::from),
        ["Alpha spice", "300", BARCODES[2], "300 g", "1"].map(String::from),
    ];
    let (mut app, _sample) = open_sample(&custom, None);
    let w = &words().list;

    fill(&mut app, w.search, "alpha");
    see(&mut app, &(w.matching_rows)(2, 3));
    assert!(!app.screen().matches(&cell_name("name", 2)).unwrap());

    // Edit row 1 so it no longer matches "alpha": the cell stays open while typing.
    type_in(&mut app, "name", 1, "Gamma tea");
    assert_eq!(cell(&app, "name", 1), "Gamma tea");
    // Enter moves directly to row 3 (the next matching row), and row 1 filters out.
    key(&mut app, "enter");
    see(&mut app, &(w.matching_rows)(1, 3));
    assert!(!app.screen().matches(&cell_name("name", 1)).unwrap());
    let row3 = cell_name("name", 3);
    assert!(
        app.screen().matches(&format!("{row3} >> {row3}")).unwrap(),
        "Enter should open the next matching row (row 3)"
    );
    type_in(&mut app, "name", 3, "Alpha herbs");
    key(&mut app, "escape");
    assert_eq!(cell(&app, "name", 3), "Alpha spice");

    // Adding a row clears the active search so the new empty row is shown.
    press_words(&mut app, w.row);
    see(&mut app, &(w.rows)(4));
    assert_eq!(value(&app, w.search), "");
    assert_eq!(cell(&app, "name", 1), "Gamma tea");
}

#[test]
fn search_matches_calculated_columns_and_resets_for_another_list() {
    let with_total = r#"{"total":{"show":"number","persian_digits":true,"thousands":true,"formula":"{price} * 2"}}"#;
    let (mut app, sample) = open_sample(&rows(), Some(with_total));
    let w = &words().list;

    // Wait for calculated values, then search by the calculated total of row 1 (2,500,000).
    wait(&mut app, "calculated total", |app| {
        cell(app, "total", 1).contains("۲")
    });
    fill(&mut app, w.search, "2500000");
    see(&mut app, &(w.matching_rows)(1, 3));
    assert_eq!(cell(&app, "name", 1), NAMES[0]);

    // Switching to another list resets the search.
    let other = sample.folder.join("other.csv");
    std::fs::write(&other, csv(&rows()[..2])).unwrap();
    app.on_open_dialog(vec![other]).unwrap();
    press_words(&mut app, w.change);
    see(&mut app, &(w.rows)(2));
    assert_eq!(value(&app, w.search), "");
}
