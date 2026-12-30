//! The commands as the window calls them: what is read and written, the printer
//! settings, the log, and what reaches `lp`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use barchasb::label::{Label, ListFile};
use barchasb::list::Table;
use barchasb_app::commands::*;
use serde_json::{Value, json};

use crate::common::{assert_safe, ean, folder, job, nothing_sent, printing, repository, sent};
use crate::editor::scratch;

const PRINTER: &str = "Test_printer";

fn text(path: impl AsRef<Path>) -> String {
    path.as_ref().to_str().unwrap().to_string()
}

/// The folder of the fake `lp`.
fn lp() -> PathBuf {
    folder().join("lp")
}

/// The `barchasb` command of this build.
fn command() -> &'static Path {
    static COMMAND: OnceLock<PathBuf> = OnceLock::new();
    COMMAND.get_or_init(|| {
        let built = Command::new(env!("CARGO"))
            .args([
                "build",
                "--bin",
                "barchasb",
                "-p",
                "barchasb",
                "--message-format=json",
                // A test never downloads anything.
                "--offline",
            ])
            .current_dir(repository())
            .output()
            .expect("cargo");
        assert!(
            built.status.success(),
            "the command `barchasb` could not be built without a download:\n{}",
            String::from_utf8_lossy(&built.stderr)
        );
        let said = String::from_utf8_lossy(&built.stdout);
        let program = said
            .lines()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .find_map(|line| line["executable"].as_str().map(PathBuf::from));
        program.expect("where the command is")
    })
}

/// What the command sends to the fake `lp` for this label file.
fn command_bytes(label: &Path, copies: u32) -> Vec<u8> {
    assert_safe();
    let own = scratch();
    let done = Command::new(command())
        .args(["print", &text(label), PRINTER, &copies.to_string()])
        .env("FAKE_LP_DIR", &own)
        .output()
        .expect("the command runs");
    assert!(
        done.status.success(),
        "{}",
        String::from_utf8_lossy(&done.stderr)
    );
    std::fs::read(own.join("stdin")).unwrap()
}

/// A label without a list is a list with one row and no columns.
fn no_list() -> barchasb::columns::Values {
    let table = Table {
        names: vec![],
        rows: vec![vec![]],
    };
    calculate(&table, &BTreeMap::new())
}

fn print(label: &Label, printer: &str, copies: u32) -> Result<Option<String>, String> {
    print_labels(
        label,
        &no_list(),
        &[Wanted { row: 0, copies }],
        printer,
        None,
    )
}

fn label_of(value: Value) -> Label {
    serde_json::from_value(value).unwrap()
}

#[test]
fn the_printers_and_fonts_to_choose_from() {
    assert_safe();
    assert_eq!(printer_names().unwrap(), [PRINTER]);
    assert!(font_names().iter().any(|name| name == "Dastkhat"));
}

#[test]
fn the_examples_open_save_and_open_the_same() {
    for example in ["test-label.json", "all-objects.json"] {
        let label = open_label(&text(repository().join("examples").join(example))).unwrap();
        for copy in ["copy.json", "copy.barchasb"] {
            let file = text(scratch().join(copy));
            save_label(&file, label.clone()).unwrap();
            assert_eq!(open_label(&file).unwrap(), label, "{example} as {copy}");
        }
    }
}

#[test]
fn a_label_that_could_not_be_opened_again_is_not_saved() {
    let mut label = open_label(&text(repository().join("examples/test-label.json"))).unwrap();
    label.width_mm = 500.0;
    let file = scratch().join("wide.json");
    let message = save_label(&text(&file), label).unwrap_err();
    assert!(message.contains("width"), "{message}");
    assert!(!file.exists());
}

#[test]
fn a_failed_save_leaves_the_old_file_as_it_was() {
    let mut label = open_label(&text(repository().join("examples/test-label.json"))).unwrap();
    let own = scratch();
    // The user's own file next to it must not be touched.
    std::fs::write(own.join("kept.json.tmp"), "mine").unwrap();
    let file = own.join("kept.json");
    save_label(&text(&file), label.clone()).unwrap();
    assert_eq!(
        std::fs::read_to_string(own.join("kept.json.tmp")).unwrap(),
        "mine"
    );
    let before = std::fs::read(&file).unwrap();
    // A folder where the new file should be written first makes writing fail.
    std::fs::create_dir(own.join("kept.json.barchasb-tmp")).unwrap();
    label.gap_mm = 7.0;
    let message = save_label(&text(&file), label.clone()).unwrap_err();
    assert!(message.contains("Could not save"), "{message}");
    assert_eq!(std::fs::read(&file).unwrap(), before);
    let message = save_label("/no-such-folder/a.json", label).unwrap_err();
    assert!(message.contains("Could not save"), "{message}");
}

#[test]
fn missing_and_broken_files_are_clear_errors() {
    let own = scratch();
    let message = open_label(&text(own.join("missing.json"))).unwrap_err();
    assert!(message.contains("Could not read"), "{message}");
    std::fs::write(own.join("broken.json"), "{ \"width_mm\": ").unwrap();
    let message = open_label(&text(own.join("broken.json"))).unwrap_err();
    assert!(message.contains("not valid"), "{message}");
    for path in [
        own.join("missing.png"),
        own.join("broken.json"),
        own.clone(),
    ] {
        let message = read_picture(&text(&path)).unwrap_err();
        assert!(message.contains(&text(&path)), "{message}");
    }
}

#[test]
fn a_picture_file_is_read_with_its_size() {
    let picture = read_picture(&text(repository().join("app/icons/32x32.png"))).unwrap();
    assert_eq!((picture.width, picture.height), (32.0, 32.0));
    assert!(
        picture.data.starts_with("iVBORw0KGgo"),
        "the file as base64"
    );
}

#[test]
fn an_object_is_drawn_as_big_as_its_box_in_printer_dots() {
    let line = json!({"type": "line", "x_mm": 0, "y_mm": 0, "width_mm": 25.4, "height_mm": 2.54});
    let object = serde_json::from_value(line).unwrap();
    let bitmap = draw_object(&object, &[], &[], None).unwrap();
    assert_eq!((bitmap.width, bitmap.height), (300, 30));
    assert_eq!(bitmap.to_transparent_rgba().len(), 300 * 30 * 4);
    let half = bitmap.scaled(150, 15);
    assert_eq!((half.width, half.height), (150, 15));
    let empty =
        json!({"type": "qr", "x_mm": 0, "y_mm": 0, "width_mm": 10, "height_mm": 10, "data": ""});
    let empty = serde_json::from_value(empty).unwrap();
    let message = draw_object(&empty, &[], &[], None).unwrap_err();
    assert!(message.contains("has no data."), "{message}");
}

#[test]
fn lp_gets_exactly_the_bytes_of_the_command() {
    let _one = printing();
    assert_safe();
    let example = repository().join("examples/all-objects.json");
    let label = open_label(&text(&example)).unwrap();
    nothing_sent();
    assert_eq!(print(&label, PRINTER, 3).unwrap(), None);
    assert_eq!(
        std::fs::read_to_string(lp().join("args")).unwrap(),
        format!("-d\n{PRINTER}\n-o\nraw\n")
    );
    let by_command = command_bytes(&example, 3);
    assert!(
        sent().unwrap() == by_command,
        "the bytes are not those of the command"
    );
}

#[test]
fn wrong_printing_input_does_not_reach_lp() {
    let _one = printing();
    assert_safe();
    let label = open_label(&text(repository().join("examples/test-label.json"))).unwrap();
    let mut broken = label.clone();
    broken.objects = vec![
        serde_json::from_value(
            json!({"type": "qr", "x_mm": 0, "y_mm": 0, "width_mm": 10, "height_mm": 10, "data": ""}),
        )
        .unwrap(),
    ];
    let mut wide = label.clone();
    wide.width_mm = 500.0;
    nothing_sent();
    assert!(print(&label, PRINTER, 0).is_err(), "no copy");
    assert!(print(&label, "  ", 1).is_err(), "no printer");
    assert!(print(&broken, PRINTER, 1).is_err(), "no data");
    assert!(print(&wide, PRINTER, 1).is_err(), "too wide");
    assert_eq!(sent(), None);
}

#[test]
fn a_failing_lp_shows_its_message() {
    let _one = printing();
    assert_safe();
    let label = open_label(&text(repository().join("examples/test-label.json"))).unwrap();
    std::fs::write(
        lp().join("fail"),
        "lp: The printer or class does not exist.",
    )
    .unwrap();
    let result = print(&label, "Gone", 1);
    std::fs::remove_file(lp().join("fail")).unwrap();
    let message = result.unwrap_err();
    assert!(message.contains("does not exist"), "{message}");
}

// --- Lists ---

struct Product {
    name: &'static str,
    price: u32,
    barcode: String,
    weight: &'static str,
}

/// The rows of `tests/data/lists/products.csv`.
fn products() -> Vec<Product> {
    let of = |name, price, barcode: &str, weight| Product {
        name,
        price,
        barcode: barcode.to_string(),
        weight,
    };
    vec![
        of("زعفران قائنات", 1_250_000, "2000000000015", "4.6 گرم"),
        of("پسته اکبری", 780_000, "2000000000022", "500 گرم"),
        of("چای لاهیجان", 320_000, "2000000000039", "450 گرم"),
    ]
}

/// 1234567 as ۱۲۳۴۵۶۷.
fn persian(text: &str) -> String {
    barchasb::numbers::to_persian_digits(text)
}

fn csv(products: &[Product]) -> String {
    let rows: String = products
        .iter()
        .map(|p| format!("{},{},{},{},1\r\n", p.name, p.price, p.barcode, p.weight))
        .collect();
    format!("name,price,barcode,weight,copies\r\n{rows}")
}

/// The label of the design, with these texts on it.
fn design(name: &str, cost: &str, weight: &str, date: &str, barcode: &str) -> Value {
    let words = |x: f32, y: f32, width: f32, height: f32, content: String, size: u32, bold: u32| {
        json!({"type": "text", "x_mm": x, "y_mm": y, "width_mm": width, "height_mm": height,
            "text": content, "font": "Dastkhat", "size_pt": size, "weight": bold,
            "vertical_align": "middle"})
    };
    json!({"width_mm": 100, "height_mm": 60, "gap_mm": 2, "objects": [
        {"type": "rectangle", "x_mm": 1.5, "y_mm": 1.5, "width_mm": 97, "height_mm": 57,
            "line_mm": 0.5, "filled": false, "corner_mm": 3},
        words(5.0, 2.0, 90.0, 17.5, name.to_string(), 30, 700),
        {"type": "line", "x_mm": 5, "y_mm": 20, "width_mm": 90, "height_mm": 0.5},
        words(5.0, 22.0, 90.0, 14.0, format!("{cost} تومان"), 24, 700),
        words(52.0, 37.0, 43.0, 8.0, format!("وزن: {weight}"), 14, 400),
        words(52.0, 46.0, 43.0, 8.0, format!("تاریخ: {date}"), 14, 400),
        {"type": "ean13", "x_mm": 5, "y_mm": 36.5, "width_mm": 43, "height_mm": 19,
            "data": barcode, "show_text": true}
    ]})
}

struct Prepared {
    label: Label,
    values: barchasb::columns::Values,
}

/// The label of the design with a list of these products, and its values.
fn prepared(products: &[Product]) -> Prepared {
    prepared_from(&csv(products))
}

fn prepared_from(rows: &str) -> Prepared {
    let own = scratch();
    std::fs::write(own.join("products.csv"), rows).unwrap();
    let mut label = design("{name}", "{price}", "{weight}", "{today}", "{barcode}");
    label["list"] = json!({"file": "products.csv"});
    label["columns"] = json!({
        "price": {"show": "number", "persian_digits": true, "thousands": true},
        "weight": {"persian_digits": true},
        "barcode": {"show": "barcode"},
    });
    std::fs::write(own.join("products.json"), label.to_string()).unwrap();
    let label = open_label(&text(own.join("products.json"))).unwrap();
    let list = label.list.as_ref().unwrap();
    let table = read_list(&list.file, None).unwrap().table;
    let values = calculate(&table, &label.columns);
    Prepared { label, values }
}

/// The picture of the typed label of one product, as the command prints it.
fn dots_of(product: &Product, today: &str) -> Vec<u8> {
    let price = product.price.to_string();
    let mut thousands = String::new();
    for (i, digit) in price.chars().enumerate() {
        if i > 0 && (price.len() - i) % 3 == 0 {
            thousands.push('٬');
        }
        thousands.push(digit);
    }
    let label = design(
        product.name,
        &persian(&thousands),
        &persian(&product.weight.replace('.', "٫")),
        today,
        &product.barcode,
    );
    let file = scratch().join("label.json");
    std::fs::write(&file, label.to_string()).unwrap();
    job(&command_bytes(&file, 1)).1.remove(0).0
}

/// The labels of a job as (row from 1, copies). A picture of no row gives row 0.
fn rows_of(bytes: &[u8], prepared: &Prepared, products: &[Product]) -> Vec<(usize, u32)> {
    let today = prepared
        .values
        .names
        .iter()
        .position(|n| n == "today")
        .unwrap();
    let today = &prepared.values.rows[0][today].shown;
    // The command refuses a wrong barcode, so such a row has no picture.
    let typed: Vec<Option<Vec<u8>>> = products
        .iter()
        .map(|p| {
            let right = p.barcode.len() == 13 && ean(&p.barcode[..12]) == p.barcode;
            right.then(|| dots_of(p, today))
        })
        .collect();
    job(bytes)
        .1
        .into_iter()
        .map(|(dots, copies)| {
            let row = typed.iter().position(|d| d.as_ref() == Some(&dots));
            (row.map_or(0, |row| row + 1), copies)
        })
        .collect()
}

fn wanted(rows: &[(usize, u32)]) -> Vec<Wanted> {
    rows.iter()
        .map(|&(row, copies)| Wanted { row, copies })
        .collect()
}

fn print_rows(
    prepared: &Prepared,
    rows: &[(usize, u32)],
    printer: &str,
) -> Result<Option<String>, String> {
    let Prepared { label, values } = prepared;
    print_labels(label, values, &wanted(rows), printer, None)
}

#[test]
fn the_list_of_a_label_file_is_written_relative_and_read_full() {
    let written = |path: &Path| {
        let label = open_label(&text(path)).unwrap();
        let file = std::fs::read(path).unwrap();
        let raw: Value = serde_json::from_slice(&file).unwrap();
        (raw["list"].clone(), label.list.unwrap())
    };
    let labelled = |list: &str, sheet: Option<&str>| {
        let mut label =
            label_of(json!({"width_mm": 50, "height_mm": 30, "gap_mm": 2, "objects": []}));
        label.list = Some(ListFile {
            file: list.to_string(),
            sheet: sheet.map(str::to_string),
        });
        label
    };
    let own = scratch();
    std::fs::create_dir(own.join("lists")).unwrap();
    std::fs::create_dir(own.join("labels")).unwrap();
    // In the folder of the label, and below it: without the folder.
    for inside in ["a.csv", "lists/a.csv"] {
        let file = own.join("label.json");
        let list = text(own.join(inside));
        save_label(&text(&file), labelled(&list, Some("S"))).unwrap();
        let (raw, read) = written(&file);
        assert_eq!(raw, json!({"file": inside, "sheet": "S"}));
        assert_eq!((read.file, read.sheet.as_deref()), (list, Some("S")));
    }
    // Outside the folder of the label it keeps the full path.
    for outside in ["a.csv", "labels-old/a.csv"] {
        let file = own.join("labels/label.json");
        let list = text(own.join(outside));
        save_label(&text(&file), labelled(&list, None)).unwrap();
        let (raw, read) = written(&file);
        assert_eq!(raw, json!({"file": list}));
        assert_eq!(read.file, list);
    }
}

#[test]
fn every_row_has_its_own_values_in_the_order_and_number_that_were_asked() {
    let _one = printing();
    assert_safe();
    let prepared = prepared(&products());
    nothing_sent();
    print_rows(&prepared, &[(2, 2), (0, 1), (2, 1), (1, 3)], PRINTER).unwrap();
    let bytes = sent().unwrap();
    assert_eq!(
        rows_of(&bytes, &prepared, &products()),
        [(3, 2), (1, 1), (3, 1), (2, 3)]
    );

    // The job starts once, and one label is the same bytes as the command sends.
    print_rows(&prepared, &[(0, 1), (1, 1), (2, 1)], PRINTER).unwrap();
    let all = sent().unwrap();
    let (start, labels) = job(&all);
    assert_eq!(labels.len(), 3);
    assert_eq!(all.windows(start.len()).filter(|w| *w == start).count(), 1);
    print_rows(&prepared, &[(1, 1)], PRINTER).unwrap();
    let (alone_start, alone) = job(&sent().unwrap());
    assert_eq!((alone_start, &alone[0]), (start, &labels[1]));
}

#[test]
fn a_wrong_row_sends_nothing_and_is_named() {
    let _one = printing();
    assert_safe();
    let long = "ب".repeat(3000);
    // What is wrong in the second row: the text of its line that is replaced.
    for (what, from, to, part) in [
        ("11 digits", "2000000000022", "20000000000", "needs"),
        ("12 digits", "2000000000022", "200000000002", ""),
        ("a wrong last digit", "2000000000022", "2000000000023", ""),
        ("no barcode", "2000000000022", "", ""),
        ("a price that is no number", "780000", "soon", ""),
        ("an error from Excel", "500 گرم", "#N/A", ""),
        (
            "a name that does not fit at all",
            "پسته اکبری",
            long.as_str(),
            "",
        ),
    ] {
        let prepared = prepared_from(&csv(&products()).replace(from, to));
        nothing_sent();
        let message = print_rows(&prepared, &[(0, 1), (1, 1), (2, 1)], PRINTER).unwrap_err();
        assert!(
            message.contains("Row 2: ") && message.contains(part),
            "{what}: {message}"
        );
        assert_eq!(sent(), None, "{what}");
        // The other rows can be printed.
        print_rows(&prepared, &[(0, 1), (2, 1)], PRINTER).unwrap();
        let bytes = sent().unwrap();
        assert_eq!(
            rows_of(&bytes, &prepared, &products()),
            [(1, 1), (3, 1)],
            "{what}"
        );
    }
}

#[test]
fn wrong_wishes_do_not_reach_lp() {
    let _one = printing();
    assert_safe();
    let mut prepared = prepared(&products());
    nothing_sent();
    for rows in [
        &[] as &[(usize, u32)],
        &[(0, 0)],
        &[(3, 1)],
        &[(0, 5000), (1, 5000)],
        &[(0, u32::MAX), (1, 2)],
    ] {
        assert!(print_rows(&prepared, rows, PRINTER).is_err(), "{rows:?}");
    }
    assert!(
        print_rows(&prepared, &[(0, 1)], "  ").is_err(),
        "no printer"
    );
    // A name that the list does not have.
    let mut label = serde_json::to_value(&prepared.label).unwrap();
    label["objects"][1]["text"] = json!("{prise}");
    prepared.label = label_of(label);
    let message = print_rows(&prepared, &[(0, 1)], PRINTER).unwrap_err();
    assert!(
        message.contains("Row 1: ") && message.contains("prise"),
        "{message}"
    );
    assert_eq!(sent(), None);
}

#[test]
fn jobs_of_9999_labels_and_of_200_rows() {
    let _one = printing();
    assert_safe();
    let three = prepared(&products());
    print_rows(&three, &[(0, 5000), (1, 4999)], PRINTER).unwrap();
    let copies: Vec<u32> = job(&sent().unwrap())
        .1
        .iter()
        .map(|label| label.1)
        .collect();
    assert_eq!(copies, [5000, 4999]);

    let many: Vec<Product> = (0..200)
        .map(|i| Product {
            name: format!("کالا {}", i + 1).leak(),
            price: 1000 + i,
            barcode: ean(&format!("200{:09}", i + 1)),
            weight: "1 گرم",
        })
        .collect();
    let many = prepared(&many);
    let rows: Vec<(usize, u32)> = (0..200).map(|row| (row, 1)).collect();
    print_rows(&many, &rows, PRINTER).unwrap();
    let mut pictures: Vec<Vec<u8>> = job(&sent().unwrap()).1.into_iter().map(|l| l.0).collect();
    assert_eq!(pictures.len(), 200);
    pictures.sort();
    pictures.dedup();
    assert_eq!(pictures.len(), 200, "each row has its own picture");
}

// --- Writing a list ---

fn table(price: &str) -> Table {
    Table {
        names: vec!["name".into(), "price".into()],
        rows: vec![vec!["a".into(), price.into()]],
    }
}

fn excel(own: &Path, name: &str) -> PathBuf {
    let file = own.join(name);
    std::fs::copy(repository().join("tests/data/lists").join(name), &file).unwrap();
    file
}

#[test]
fn only_a_text_file_is_ever_written() {
    for name in [
        "a.xlsx",
        "a.xlsm",
        "a.xls",
        "a.ods",
        "a.json",
        "a",
        "A.XLSX",
        "a.csv.xlsx",
    ] {
        let own = scratch();
        std::fs::write(own.join(name), "mine").unwrap();
        let message = save_list(&text(own.join(name)), &table("1"), None).unwrap_err();
        assert!(message.contains(".csv"), "{name}: {message}");
        assert_eq!(
            std::fs::read_to_string(own.join(name)).unwrap(),
            "mine",
            "{name}"
        );
        assert!(!own.join(format!("{name}.barchasb-tmp")).exists());
    }
    // Not through a link with the name of a CSV file either.
    let own = scratch();
    let file = excel(&own, "products.xlsx");
    std::os::unix::fs::symlink(&file, own.join("looks.csv")).unwrap();
    let before = std::fs::read(&file).unwrap();
    let read = read_list(&text(&file), None).unwrap().table;
    for old in [None, Some(&read)] {
        assert!(save_list(&text(own.join("looks.csv")), &table("2"), old).is_err());
    }
    assert!(std::fs::read(&file).unwrap() == before);
}

#[test]
fn an_excel_file_stays_byte_for_byte_when_saved_as_a_csv_file() {
    for name in ["products.xlsx", "products.xls", "products.ods"] {
        let own = scratch();
        let file = excel(&own, name);
        let read = read_list(&text(&file), None).unwrap();
        read_list(&text(&file), Some("Second sheet")).unwrap();
        let copy = text(own.join("copy.csv"));
        save_list(&copy, &read.table, None).unwrap();
        let original = std::fs::read(repository().join("tests/data/lists").join(name)).unwrap();
        assert!(std::fs::read(&file).unwrap() == original, "{name}");
        assert_eq!(read_list(&copy, None).unwrap().table, read.table, "{name}");
    }
}

#[test]
fn a_changed_file_is_not_overwritten_and_an_unchanged_one_keeps_its_separator() {
    let own = scratch();
    let file = own.join("a.csv");
    std::fs::write(&file, "name;price\r\na;1\r\n").unwrap();
    let read = read_list(&text(&file), None).unwrap().table;
    let others = "name;price\r\na;1\r\nb;9\r\n";
    std::fs::write(&file, others).unwrap();
    let message = save_list(&text(&file), &table("2"), Some(&read)).unwrap_err();
    assert!(message.contains("changed"), "{message}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), others);

    // A file that cannot be read by now is not overwritten either.
    let unreadable = std::fs::read(repository().join("tests/data/lists/cp1256.csv")).unwrap();
    std::fs::write(&file, &unreadable).unwrap();
    assert!(save_list(&text(&file), &table("2"), Some(&read)).is_err());
    assert!(std::fs::read(&file).unwrap() == unreadable);

    std::fs::write(&file, "name;price\r\na;1\r\n").unwrap();
    save_list(&text(&file), &table("2"), Some(&read)).unwrap();
    let written = std::fs::read_to_string(&file).unwrap().replace('\r', "");
    assert_eq!(written, "name;price\na;2\n");
    assert!(!own.join("a.csv.barchasb-tmp").exists());
}

#[test]
fn a_new_file_has_a_mark_and_commas_a_failed_write_leaves_it_and_a_link_stays() {
    let own = scratch();
    let file = own.join("new.csv");
    save_list(&text(&file), &table("1"), None).unwrap();
    let written = std::fs::read_to_string(&file).unwrap().replace('\r', "");
    assert_eq!(written, "\u{feff}name,price\na,1\n");
    std::fs::create_dir(own.join("new.csv.barchasb-tmp")).unwrap();
    let message = save_list(&text(&file), &table("2"), None).unwrap_err();
    assert!(message.contains("Could not save"), "{message}");
    assert!(std::fs::read_to_string(&file).unwrap().contains("a,1"));

    let real = own.join("real.csv");
    std::fs::write(&real, csv(&products())).unwrap();
    let link = own.join("link.csv");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    save_list(&text(&link), &table("1"), None).unwrap();
    assert!(std::fs::symlink_metadata(&link).unwrap().is_symlink());
    assert_eq!(read_list(&text(&real), None).unwrap().table, table("1"));
}

// --- The settings of a printer and the log ---

#[test]
fn settings_outside_the_limits_are_refused_and_a_broken_file_is_not_written_over() {
    let _one = printing();
    use barchasb::settings::PrinterSettings;
    let file = folder().join("config/barchasb/printers.json");
    let _ = std::fs::remove_file(&file);
    for wrong in [
        PrinterSettings {
            darkness: Some(16),
            ..Default::default()
        },
        PrinterSettings {
            speed: Some(0.5),
            ..Default::default()
        },
        PrinterSettings {
            speed: Some(15.0),
            ..Default::default()
        },
        PrinterSettings {
            shift_x_mm: 10.5,
            ..Default::default()
        },
        PrinterSettings {
            shift_y_mm: -11.0,
            ..Default::default()
        },
    ] {
        assert!(save_printer_settings(PRINTER, &wrong).is_err(), "{wrong:?}");
        assert!(!file.exists(), "{wrong:?}");
    }
    let right = PrinterSettings {
        darkness: Some(10),
        speed: Some(3.0),
        shift_x_mm: -1.5,
        shift_y_mm: 2.0,
    };
    save_printer_settings(PRINTER, &right).unwrap();
    assert_eq!(printer_settings(PRINTER).unwrap(), right);

    std::fs::write(&file, "{ broken").unwrap();
    let message = printer_settings(PRINTER).unwrap_err();
    assert!(message.contains("not valid"), "{message}");
    assert!(save_printer_settings(PRINTER, &right).is_err());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "{ broken");
    // Nothing is printed with a broken file.
    let label = open_label(&text(repository().join("examples/test-label.json"))).unwrap();
    nothing_sent();
    assert!(print(&label, PRINTER, 1).is_err());
    assert_eq!(sent(), None);
    std::fs::remove_file(&file).unwrap();
}

#[test]
fn each_print_is_in_the_log_and_one_that_cannot_be_written_is_said() {
    let _one = printing();
    assert_safe();
    let log = folder().join("data/barchasb/log.csv");
    let _ = std::fs::remove_file(&log);
    let example = text(repository().join("examples/test-label.json"));
    let label = open_label(&example).unwrap();
    let not_logged = print_labels(
        &label,
        &no_list(),
        &wanted(&[(0, 2)]),
        PRINTER,
        Some(&example),
    )
    .unwrap();
    assert_eq!(not_logged, None);
    let prepared = prepared(&products());
    print_rows(&prepared, &[(2, 1), (0, 3), (1, 1)], PRINTER).unwrap();
    let printed = last_printed().unwrap();
    assert_eq!(printed.len(), 2);
    // The newest first. The rows of a list are in it, and none of its values.
    assert_eq!((printed[0].labels, printed[0].rows.as_str()), (5, "1-3"));
    assert_eq!((printed[1].labels, printed[1].rows.as_str()), (2, ""));
    assert_eq!(printed[1].label, example);
    assert_eq!(printed[0].printer, PRINTER);
    let written = std::fs::read_to_string(&log).unwrap();
    assert!(!written.contains("زعفران"), "{written}");

    std::fs::remove_file(&log).unwrap();
    std::fs::create_dir_all(&log).unwrap();
    nothing_sent();
    let not_logged = print(&label, PRINTER, 1).unwrap();
    std::fs::remove_dir(&log).unwrap();
    assert!(not_logged.is_some(), "the failed log is said");
    assert!(sent().is_some(), "after the labels are sent");
}

#[test]
fn lines_of_the_log_that_are_not_a_print_do_not_hide_the_others() {
    let _one = printing();
    assert_safe();
    let log = folder().join("data/barchasb/log.csv");
    let _ = std::fs::remove_dir(&log);
    std::fs::create_dir_all(log.parent().unwrap()).unwrap();
    let good = |labels: u32| format!("2026-12-28 10:00:00,{PRINTER},/a.json,{labels},");
    // Among them a line that was cut off inside quotes, as by a full disk.
    let lines = [
        good(1),
        "2026-12-28 10:00:00,P".into(),
        "not a print".into(),
        format!("2026-12-28 10:00:00,{PRINTER},/a.json,many,"),
        format!("2026-12-28 10:00:01,{PRINTER},/a/cut.json,6,\"1-3"),
        good(2),
        good(3),
    ];
    std::fs::write(&log, lines.join("\n") + "\n").unwrap();
    let shown: Vec<_> = last_printed()
        .unwrap()
        .iter()
        .map(|line| line.labels)
        .collect();
    // The cut off line may show what it still has, as before.
    assert_eq!(shown, [3, 2, 6, 1]);
    std::fs::remove_file(&log).unwrap();
}
