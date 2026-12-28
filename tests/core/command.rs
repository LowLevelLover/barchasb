//! The `barchasb` program.
//!
//! No test may reach the real printer. Every run of the program has:
//! a PATH that holds only the fake `lp` (or nothing),
//! a printer name that does not exist, and a print server that nobody listens on.
//! Its printer settings and its log are in the folder of the test, never the
//! user's own.

use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use barchasb::file;
use barchasb::label::Label;
use barchasb::render::render;
use barchasb::settings::PrinterSettings;
use barchasb::text::load_fonts;
use barchasb::tspl::to_tspl;
use serde_json::Value;

use crate::helpers::*;

const PRINTER: &str = "barchasb-test-no-such-printer";
const EXAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/test-label.json");

/// The program, sealed off from the real printer. The fake `lp` saves into `dir`.
fn barchasb(dir: &Path) -> Command {
    let cat = std::env::split_paths(&std::env::var_os("PATH").unwrap())
        .map(|folder| folder.join("cat"))
        .find(|file| file.is_file())
        .expect("`cat` is not installed");
    let mut command = Command::new(env!("CARGO_BIN_EXE_barchasb"));
    command
        .current_dir(dir)
        .env("PATH", FAKE_LP)
        .env("CUPS_SERVER", NO_SERVER)
        .env("FAKE_LP_DIR", dir)
        .env("XDG_CONFIG_HOME", dir.join("config"))
        .env("XDG_DATA_HOME", dir.join("data"))
        .env("FAKE_LP_CAT", cat)
        .env_remove("FAKE_LP_FAIL")
        .env_remove("FAKE_LP_READ");
    command
}

/// The program must fail in a clean way: exit code 1 and a message. Returns the message.
fn assert_fails(command: &mut Command) -> String {
    let output: Output = command.output().unwrap();
    let message = String::from_utf8_lossy(&output.stderr).into_owned();
    let what = format!("{command:?}\n{message}");
    assert_eq!(output.status.code(), Some(1), "{what}");
    assert!(
        !message.trim().is_empty() && !message.contains("panicked"),
        "{what}"
    );
    message
}

fn assert_succeeds(command: &mut Command) {
    let output = command.output().unwrap();
    assert!(
        output.status.success(),
        "{command:?}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn write_label(dir: &Path, json: &str) -> PathBuf {
    let file = dir.join("label.json");
    fs::write(&file, json).unwrap();
    file
}

fn png_size(file: &Path) -> (u32, u32) {
    let decoder = png::Decoder::new(Cursor::new(fs::read(file).unwrap()));
    let reader = decoder.read_info().unwrap();
    (reader.info().width, reader.info().height)
}

#[test]
fn preview_of_the_example_has_the_right_size_and_readable_barcodes() {
    let dir = temp_dir("preview-example");
    assert_succeeds(barchasb(&dir).args(["preview", EXAMPLE, "a.png"]));
    assert_succeeds(barchasb(&dir).args(["preview", EXAMPLE, "b.png"]));

    assert_eq!(png_size(&dir.join("a.png")), (1181, 708));
    assert_eq!(
        fs::read(dir.join("a.png")).unwrap(),
        fs::read(dir.join("b.png")).unwrap()
    );
    assert!(!dir.join("args").exists(), "preview must not call lp");

    let example: Value = serde_json::from_str(&fs::read_to_string(EXAMPLE).unwrap()).unwrap();
    let read = zbar(&dir.join("a.png"));
    let barcodes: Vec<&str> = example["objects"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|object| object["data"].as_str())
        .collect();
    assert!(!barcodes.is_empty(), "the example has no barcode");
    for data in barcodes {
        assert!(
            read.lines().any(|line| line == data),
            "{data:?} not read, only {read:?}"
        );
    }
}

#[test]
fn wrong_arguments_show_how_to_use_the_command() {
    let dir = temp_dir("usage");
    for args in [
        &[][..],
        &["help"],
        &["preview"],
        &["preview", EXAMPLE],
        &["preview", EXAMPLE, "a.png", "more"],
        &["print"],
        &["print", EXAMPLE],
        &["print", EXAMPLE, PRINTER],
        &["print", EXAMPLE, PRINTER, "1", "more"],
        &["show", EXAMPLE, "a.png"],
    ] {
        let message = assert_fails(barchasb(&dir).args(args));
        assert!(
            message.contains("barchasb preview <label.barchasb> <picture.png>")
                && message.contains("barchasb print <label.barchasb> <printer> <copies>"),
            "{args:?}: {message}"
        );
    }
    assert!(!dir.join("args").exists(), "lp was called");
}

#[test]
fn wrong_input_is_an_error_and_nothing_is_printed() {
    let dir = temp_dir("wrong-input");
    let area = [0.0, 0.0, 40.0, 20.0];
    let one = |object| label_json(100.0, 60.0, &[object]);
    let bad_labels = [
        "{ broken".to_string(),
        one(qr([0.0, 0.0, 0.0, 20.0], "a")),
        one(qr([90.0, 0.0, 40.0, 20.0], "a")),
        one(with(text(area, "a", 10.0), "font", "No Such Font")),
        one(code128(area, "")),
        one(code128(area, "سلام")),
        one(code128([0.0, 0.0, 10.0, 20.0], "ABC-123")),
        // Smaller than one dot: there is nothing to print.
        label_json(0.01, 0.01, &[]),
    ];
    for json in bad_labels {
        let file = write_label(&dir, &json);
        assert_fails(barchasb(&dir).arg("preview").arg(&file).arg("a.png"));
        assert_fails(barchasb(&dir).arg("print").arg(&file).args([PRINTER, "1"]));
        assert!(
            !dir.join("a.png").exists(),
            "a picture was saved for {json}"
        );
    }
    assert_fails(barchasb(&dir).args(["preview", "no-such-file.json", "a.png"]));
    assert_fails(barchasb(&dir).args(["print", "no-such-file.json", PRINTER, "1"]));
    assert_fails(barchasb(&dir).args(["preview", EXAMPLE, "no-such-folder/a.png"]));
    for copies in ["0", "-1", "1.5", "two", "", "99999999999999999999"] {
        assert_fails(barchasb(&dir).args(["print", EXAMPLE, PRINTER, copies]));
    }
    // lp could take an empty name as "the default printer".
    for printer in ["", "  "] {
        assert_fails(barchasb(&dir).args(["print", EXAMPLE, printer, "1"]));
    }
    assert!(!dir.join("args").exists(), "lp was called");
}

#[test]
fn preview_only_writes_png_names_so_the_label_is_not_overwritten() {
    let dir = temp_dir("preview-not-png");
    let json = fs::read_to_string(EXAMPLE).unwrap();
    write_label(&dir, &json);
    for picture in ["label.json", "picture.jpg", "picture"] {
        assert_fails(barchasb(&dir).args(["preview", "label.json", picture]));
    }
    assert_eq!(fs::read_to_string(dir.join("label.json")).unwrap(), json);
    assert!(!dir.join("picture.jpg").exists() && !dir.join("picture").exists());
}

#[test]
fn print_gives_lp_the_printer_and_the_exact_tspl_bytes() {
    let label = Label::from_json(&fs::read_to_string(EXAMPLE).unwrap()).unwrap();
    let bitmap = render(&label, &mut load_fonts()).unwrap();

    // The second name would run a command if a shell were used.
    for (i, printer) in [PRINTER, "no such printer; echo $HOME > hacked"]
        .iter()
        .enumerate()
    {
        let dir = temp_dir(&format!("print-{i}"));
        assert_succeeds(barchasb(&dir).args(["print", EXAMPLE, printer, "2"]));

        let args = fs::read_to_string(dir.join("args")).unwrap();
        assert_eq!(args, format!("-d\n{printer}\n-o\nraw\n"));
        let sent = fs::read(dir.join("stdin")).unwrap();
        assert!(
            sent == to_tspl(&label, &bitmap, 2, &PrinterSettings::default()),
            "lp got other bytes ({})",
            sent.len()
        );
        assert!(!dir.join("hacked").exists());
    }
}

#[test]
fn a_missing_lp_is_an_error() {
    let dir = temp_dir("lp-missing");
    let empty = temp_dir("lp-missing-path");
    let message = assert_fails(
        barchasb(&dir)
            .env("PATH", &empty)
            .args(["print", EXAMPLE, PRINTER, "1"]),
    );
    assert!(message.contains("lp"), "{message}");
}

#[test]
fn the_message_of_a_failing_lp_is_shown() {
    // The second time lp stops before it has read the bytes, as a real one can.
    for read in ["yes", "no"] {
        let dir = temp_dir(&format!("lp-fails-{read}"));
        let message = assert_fails(
            barchasb(&dir)
                .env("FAKE_LP_FAIL", "lp: The printer or class does not exist.")
                .env("FAKE_LP_READ", read)
                .args(["print", EXAMPLE, PRINTER, "1"]),
        );
        assert!(message.contains("does not exist"), "read={read}: {message}");
    }
}

/// What `barchasb print` gives to the fake `lp` for this label.
fn sent(name: &str, json: &str) -> Vec<u8> {
    let dir = temp_dir(name);
    let file = write_label(&dir, json);
    assert_succeeds(barchasb(&dir).arg("print").arg(&file).args([PRINTER, "1"]));
    fs::read(dir.join("stdin")).unwrap()
}

#[test]
fn a_barchasb_file_prints_the_same_as_a_json_file() {
    let json = include_str!("../../examples/all-objects.json");
    let label = Label::from_json(json).unwrap();
    let dir = temp_dir("barchasb-file");
    let path = dir.join("label.barchasb");
    fs::write(&path, file::write_label(&label, &path).unwrap()).unwrap();
    assert_succeeds(barchasb(&dir).args(["print", "label.barchasb", PRINTER, "1"]));
    assert!(fs::read(dir.join("stdin")).unwrap() == sent("json-file", json));
}

#[test]
fn an_object_that_is_not_printed_changes_no_byte_of_the_print() {
    let frame = rectangle([1.0, 1.0, 98.0, 58.0], 0.5);
    let inner = rectangle([60.0, 10.0, 30.0, 20.0], 1.0);
    let wrong = with(ean13([5.0, 30.0, 45.0, 22.0], "123"), "not_printed", true);
    let with_it = label_json(100.0, 60.0, &[frame.clone(), wrong, inner.clone()]);
    let without = label_json(100.0, 60.0, &[frame, inner]);
    assert!(sent("not-printed-with", &with_it) == sent("not-printed-without", &without));
}

#[test]
fn a_value_that_is_not_printed_does_not_stop_the_command() {
    let area = [5.0, 5.0, 60.0, 12.0];
    for content in ["{today}", "{price}"] {
        let dir = temp_dir(&format!("not-printed-{}", content.trim_matches(['{', '}'])));
        let fixed = text([5.0, 30.0, 60.0, 12.0], "a", 12.0);
        let label = |value: Value| {
            let json = label_json(100.0, 60.0, &[fixed.clone(), value]);
            let mut json: Value = serde_json::from_str(&json).unwrap();
            // `{price}` is a value only with a column that has a formula.
            json["columns"] = serde_json::json!({ "price": { "formula": "1 + 1" } });
            json.to_string()
        };
        let value = text(area, content, 12.0);

        let file = write_label(&dir, &label(value.clone()));
        assert_fails(barchasb(&dir).arg("preview").arg(&file).arg("a.png"));
        assert_fails(barchasb(&dir).arg("print").arg(&file).args([PRINTER, "1"]));
        assert!(!dir.join("args").exists(), "lp was called");

        let file = write_label(&dir, &label(with(value, "not_printed", true)));
        assert_succeeds(barchasb(&dir).arg("preview").arg(&file).arg("a.png"));
        assert_succeeds(barchasb(&dir).arg("print").arg(&file).args([PRINTER, "1"]));
        assert!(dir.join("stdin").exists());
    }
}

/// Writes the printer settings file of a test.
fn write_settings(dir: &Path, content: &str) -> PathBuf {
    let folder = dir.join("config/barchasb");
    fs::create_dir_all(&folder).unwrap();
    let file = folder.join("printers.json");
    fs::write(&file, content).unwrap();
    file
}

fn log_file(dir: &Path) -> PathBuf {
    dir.join("data/barchasb/log.csv")
}

/// The fields of each line of the log.
fn log_lines(dir: &Path) -> Vec<Vec<String>> {
    csv::ReaderBuilder::new()
        .has_headers(false)
        .from_path(log_file(dir))
        .unwrap()
        .records()
        .map(|record| record.unwrap().iter().map(str::to_string).collect())
        .collect()
}

#[test]
fn printer_settings_that_are_not_valid_stop_the_print() {
    let dir = temp_dir("bad-settings");
    // Each wrong value for the printer that is used, and for another one: one
    // wrong value makes the whole file wrong.
    let wrong_values = [
        (r#""darkness": 16"#, "The darkness must be from 0 to 15."),
        (r#""darkness": -1"#, ""),
        (
            r#""speed": 0.5"#,
            "The speed must be from 1 to 14 inches per second.",
        ),
        (
            r#""speed": 15"#,
            "The speed must be from 1 to 14 inches per second.",
        ),
        (
            r#""shift_x_mm": 11"#,
            "The shift must be from -10 to 10 mm.",
        ),
        (
            r#""shift_y_mm": -10.5"#,
            "The shift must be from -10 to 10 mm.",
        ),
        (r#""heat": 3"#, "heat"),
    ];
    let mut cases = vec![("{ broken".to_string(), "")];
    for (value, part) in wrong_values {
        cases.push((format!(r#"{{ "{PRINTER}": {{ {value} }} }}"#), part));
        cases.push((
            format!(r#"{{ "{PRINTER}": {{}}, "Other": {{ {value} }} }}"#),
            part,
        ));
    }
    for (content, part) in cases {
        let file = write_settings(&dir, &content);
        let message = assert_fails(barchasb(&dir).args(["print", EXAMPLE, PRINTER, "1"]));
        let start = format!("The printer settings in {} are not valid: ", file.display());
        assert!(
            message.contains(&start) && message.contains(part),
            "{content}: {message}"
        );
        assert_eq!(fs::read_to_string(&file).unwrap(), content);
        assert!(!dir.join("args").exists(), "lp was called for {content}");
        assert!(!log_file(&dir).exists(), "a log for {content}");
    }

    // A file that is there but cannot be read is not the same as no file.
    let dir = temp_dir("unreadable-settings");
    fs::create_dir_all(dir.join("config/barchasb/printers.json")).unwrap();
    let message = assert_fails(barchasb(&dir).args(["print", EXAMPLE, PRINTER, "1"]));
    assert!(
        message.contains("Could not read") && message.contains("printers.json"),
        "{message}"
    );
    assert!(!dir.join("args").exists(), "lp was called");
}

#[test]
fn each_printer_prints_with_its_own_settings() {
    let dir = temp_dir("own-settings");
    write_settings(
        &dir,
        r#"{
            "First": { "darkness": 15, "speed": 14, "shift_x_mm": 10, "shift_y_mm": -10 },
            "Second": { "darkness": 0, "speed": 1 }
        }"#,
    );
    let label = Label::from_json(&fs::read_to_string(EXAMPLE).unwrap()).unwrap();
    let bitmap = render(&label, &mut load_fonts()).unwrap();
    let first = PrinterSettings {
        darkness: Some(15),
        speed: Some(14.0),
        shift_x_mm: 10.0,
        shift_y_mm: -10.0,
    };
    let second = PrinterSettings {
        darkness: Some(0),
        speed: Some(1.0),
        ..PrinterSettings::default()
    };
    for (printer, settings) in [
        ("First", first),
        ("Second", second),
        ("Third", PrinterSettings::default()),
    ] {
        assert_succeeds(barchasb(&dir).args(["print", EXAMPLE, printer, "1"]));
        let sent = fs::read(dir.join("stdin")).unwrap();
        assert!(
            sent == to_tspl(&label, &bitmap, 1, &settings),
            "{printer} got other bytes"
        );
    }
}

#[test]
fn each_print_adds_a_line_to_the_log() {
    let dir = temp_dir("log-lines");
    // A comma, a quote and Persian letters must not break the lines of the file.
    let name = "قیمت, \"نو\".json";
    fs::copy(EXAMPLE, dir.join(name)).unwrap();
    fs::copy(EXAMPLE, dir.join("second.json")).unwrap();
    let now = || chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();

    let before = now();
    assert_succeeds(barchasb(&dir).args(["print", name, PRINTER, "2"]));
    assert_succeeds(
        barchasb(&dir)
            .arg("print")
            .arg(dir.join("second.json"))
            .args(["Other", "9"]),
    );
    let after = now();

    // No line with the names of the columns.
    let text = fs::read_to_string(log_file(&dir)).unwrap();
    assert_eq!(text.lines().count(), 2, "{text}");
    let lines = log_lines(&dir);
    let full = |name: &str| dir.join(name).to_str().unwrap().to_string();
    assert_eq!(lines[0][1..], [PRINTER, &full(name), "2", ""]);
    assert_eq!(lines[1][1..], ["Other", &full("second.json"), "9", ""]);
    for line in lines {
        assert!(
            line[0].len() == before.len() && before <= line[0] && line[0] <= after,
            "the time {} is not between {before} and {after}",
            line[0]
        );
    }

    // A print that fails is not in the log.
    assert_fails(
        barchasb(&dir)
            .env("FAKE_LP_FAIL", "lp: no")
            .args(["print", name, PRINTER, "1"]),
    );
    assert_eq!(fs::read_to_string(log_file(&dir)).unwrap(), text);
}

#[test]
fn a_log_that_cannot_be_written_does_not_fail_the_print() {
    let dir = temp_dir("log-is-a-folder");
    fs::create_dir_all(log_file(&dir)).unwrap();
    let output = barchasb(&dir)
        .args(["print", EXAMPLE, PRINTER, "1"])
        .output()
        .unwrap();
    let message = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{message}");
    assert!(
        message.contains("The labels are printed, but this print is not in the log.")
            && message.contains("Could not save")
            && message.contains("log.csv"),
        "{message}"
    );
    assert!(
        fs::read(dir.join("stdin"))
            .unwrap()
            .ends_with(b"PRINT 1,1\r\n")
    );
}
