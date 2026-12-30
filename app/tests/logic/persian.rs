//! The Persian texts, and that no text and no message of the app is left out. That
//! every text is there in both languages is checked by the compiler.

use std::path::{Path, PathBuf};

use barchasb_app::numbers::{parse_number, show_number};
use barchasb_app::print::order::typed_rows;
use barchasb_app::texts::messages::in_persian;
use barchasb_app::texts::{Language, set_language, texts};
use regex::Regex;

use crate::common::run;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// Without the invisible characters that keep names in one piece.
fn seen(text: &str) -> String {
    text.chars()
        .filter(|c| !matches!(c, '\u{200f}' | '\u{2066}'..='\u{2069}'))
        .collect()
}

/// The texts between quotes in a Rust file, without comments.
fn rust_texts(source: &str) -> Vec<String> {
    let replace = |text: &str, pattern: &str, with: &str| {
        Regex::new(pattern)
            .unwrap()
            .replace_all(text, with)
            .into_owned()
    };
    let code = replace(source, r"(?m)^\s*//.*$", "");
    let code = replace(&code, r"b?'(\\.|[^'\\])'", "''");
    // What stops the program, or is written to the terminal, is not shown in the
    // window.
    let code = replace(
        &code,
        r#"(expect|unreachable!|panic!|eprintln!)\(\s*"(?:[^"\\]|\\[\s\S])*""#,
        "$1(",
    );
    Regex::new(r#""((?:[^"\\]|\\[\s\S])*)""#)
        .unwrap()
        .captures_iter(&code)
        .map(|found| {
            let text = replace(&found[1], r"\\\n\s*", "");
            text.replace("\\\"", "\"")
        })
        .collect()
}

#[test]
fn every_text_of_the_window_is_in_persian() {
    let source = std::fs::read_to_string(root().join("app/src/texts/persian.rs")).unwrap();
    // A word that is looked up stands before `=>`: it is not shown.
    let keys = Regex::new(r#""[a-z-]+"\s*=>"#).unwrap();
    let source = keys.replace_all(&source, "key =>");
    // Keys and names that are written in English also in a Persian text.
    let source = Regex::new(r#"key!\("[^"]*"\)"#)
        .unwrap()
        .replace_all(&source, "key");
    let names =
        Regex::new(r"Code 128|EAN-13|QR|GS1|\bpt\b|Enter|label\.barchasb|English|1,250,000")
            .unwrap();
    let values = Regex::new(r"\{[^{}]*\}|\\u\{[0-9a-fA-F]+\}|\\[nt]").unwrap();
    let latin = Regex::new(r"[A-Za-z0-9]").unwrap();
    let all = rust_texts(&source);
    assert!(all.len() > 200, "only {} texts were found", all.len());
    let left: Vec<&String> = all
        .iter()
        .filter(|text| latin.is_match(&names.replace_all(&values.replace_all(text, ""), "")))
        .collect();
    assert!(left.is_empty(), "not in Persian: {left:#?}");
}

fn rust_files(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            // The texts of the window are no messages of the app.
            if path.file_name().unwrap() != "texts" {
                rust_files(&path, found);
            }
        } else if path.extension().is_some_and(|e| e == "rs") {
            found.push(path);
        }
    }
}

#[test]
fn every_message_of_the_app_has_a_translation() {
    // What is never shown in the window: printer commands, dates, and what only
    // stops the program. The two values are parts of "is not {wanted}". Names of
    // barcodes and the line above an ISBN are the same in every language.
    let others = Regex::new(concat!(
        r"^(a number|a date|could not start the window|lp was started with .*|",
        r"(SIZE|CLS|PRINT|DENSITY|SPEED|Column)\b.*|%Y-%m-%d %H:%M:%S|Code (39|93)|ISBN \{.*\}|",
        r"DataBar .*|(GS1 )?Data Matrix|(\{[\w:]*\}[-, ]*)+)$"
    ))
    .unwrap();
    // Parts of pictures and the styles of the controls are no messages either.
    let drawing =
        Regex::new(r#"^ |[<>]|="|(hover|focus|focus-visible|group-selected):|repeat\(|^auto "#)
            .unwrap();
    let mut files = Vec::new();
    rust_files(&root().join("src"), &mut files);
    // The command `barchasb` speaks English.
    files.retain(|file| file.file_name().unwrap() != "main.rs");
    rust_files(&root().join("app/src"), &mut files);
    let messages: Vec<String> = files
        .iter()
        .flat_map(|file| rust_texts(&std::fs::read_to_string(file).unwrap()))
        .filter(|text| {
            text.chars().any(|c| c.is_ascii_alphabetic())
                && text.contains(' ')
                && !others.is_match(text)
                && !drawing.is_match(text)
        })
        .collect();
    assert!(messages.len() > 70, "only {} messages", messages.len());
    let values = Regex::new(r"\{[^{}]*\}").unwrap();
    let left: Vec<String> = messages
        .iter()
        .flat_map(|message| {
            if message.contains("{wanted}") && message.contains("is not") {
                ["a number", "a date"]
                    .map(|wanted| message.replace("{wanted}", wanted))
                    .to_vec()
            } else {
                vec![message.clone()]
            }
        })
        .map(|message| {
            let open = message.replace("{{", "\u{1}").replace("}}", "\u{2}");
            values
                .replace_all(&open, "7")
                .replace('\u{1}', "{")
                .replace('\u{2}', "}")
        })
        // A message without a translation comes back as it was.
        .filter(|message| seen(&in_persian(message)) == *message)
        .collect();
    assert!(left.is_empty(), "without a translation: {left:#?}");
}

#[test]
fn a_message_inside_a_message_is_translated_and_names_stay() {
    for (english, persian) in [
        (
            "Row 12: Object 2 (qr) has no data.",
            "ردیف ۱۲: مورد ۲ (کد QR) محتوایی ندارد.",
        ),
        (
            "Could not read /home/a b/p 2.csv: No such file or directory (os error 2)",
            "/home/a b/p 2.csv خوانده نشد: چنین فایل یا پوشه‌ای وجود ندارد",
        ),
        (
            "The file /a b/x.png has a picture that is not a PNG, JPEG, BMP, GIF, WebP or SVG file.",
            "فایل /a b/x.png تصویر PNG، JPEG، BMP، GIF، WebP یا SVG نیست.",
        ),
        (
            "The file /a b/x.svg has an SVG picture with text in it. Save it with the text as paths.",
            "فایل /a b/x.svg نوشته دارد. آن را طوری ذخیره کنید که نوشته به شکل (path) تبدیل شود.",
        ),
        (
            "Row 3: Object 2 (image) needs the picture /a b/c, d.png, which cannot be read: No such file or directory (os error 2)",
            "ردیف ۳: مورد ۲ (تصویر) به تصویر /a b/c, d.png نیاز دارد که خوانده نمی‌شود: چنین فایل یا پوشه‌ای وجود ندارد",
        ),
        (
            "has a wrong value: \"12x\" in price 2 is not a number.",
            "مقدار اشتباهی دارد: «12x» در price 2 عدد نیست.",
        ),
        (
            "Object 3 (upc_a) needs 11 or 12 digits.",
            "مورد ۳ (بارکد UPC-A) باید ۱۱ یا ۱۲ رقم داشته باشد.",
        ),
        (
            "Object 1 (ean8) has a wrong last digit. It should be 4.",
            "مورد ۱ (بارکد EAN-8) رقم آخرش اشتباه است. رقم درست ۴ است.",
        ),
        (
            "needs 8 digits, but the list gives 6. Excel drops a 0 in front: store the column as text.",
            "باید ۸ رقم داشته باشد، ولی در لیست ۶ رقم است. Excel صفرِ اول را حذف می‌کند: ستون را به شکل متن ذخیره کنید.",
        ),
        ("needs 14 digits.", "باید ۱۴ رقم داشته باشد."),
        (
            "has characters that Code 39 cannot hold.",
            "نویسه‌هایی دارد که در Code 39 جا نمی‌گیرد.",
        ),
        (
            "Object 1 (gs1_128) holds at most 48 characters.",
            "مورد ۱ (بارکد GS1-128) حداکثر ۴۸ نویسه جا دارد.",
        ),
        (
            "Object 2 (data_matrix) could not be made. It may have too much data. (x)",
            "مورد ۲ (کد Data Matrix) ساخته نشد. شاید محتوایش زیاد است. (x)",
        ),
        (
            "Object 3 (aztec) could not be made. It may have too much data. (more than 3832 bytes)",
            "مورد ۳ (کد Aztec) ساخته نشد. شاید محتوایش زیاد است. (بیش از ۳۸۳۲ بایت)",
        ),
        (
            "must be written as (01)09506000134352(10)ABC.",
            "باید به این شکل نوشته شود: (01)09506000134352(10)ABC",
        ),
        (
            "has wrong GS1 data. (AI (01) value '09506000134353': the numeric check digit is incorrect)",
            "داده‌های GS1 اشتباهی دارد. (AI (01) value '09506000134353': the numeric check digit is incorrect)",
        ),
        ("must start with 0 or 1.", "باید با ۰ یا ۱ شروع شود."),
        (
            "does not fit in its box, even at 2.5 pt. Make the box bigger.",
            "حتی با اندازهٔ ۲٫۵ هم در کادرش جا نمی‌شود. کادر را بزرگ‌تر کنید.",
        ),
        (
            "there is no function \"sum\". A column is written as {name}",
            "تابعی به نام «sum» وجود ندارد. نام ستون را داخل { } بنویسید",
        ),
        ("lp: The printer is on fire.", "lp: The printer is on fire."),
        ("The home folder was not found.", "پوشهٔ کاربر پیدا نشد."),
        (
            "The printer settings in /a b/printers.json are not valid: The darkness must be from 0 to 15.",
            "تنظیمات چاپگرها در /a b/printers.json درست نیست: پررنگی باید از ۰ تا ۱۵ باشد.",
        ),
        (
            "The speed must be from 1 to 14 inches per second.",
            "سرعت باید از ۱ تا ۱۴ اینچ در ثانیه باشد.",
        ),
        (
            "The shift must be from -10 to 10 mm.",
            "جابه‌جایی باید از -۱۰ تا ۱۰ میلی‌متر باشد.",
        ),
    ] {
        assert_eq!(seen(&in_persian(english)), persian, "{english}");
    }
}

#[test]
fn what_a_persian_field_shows_can_be_read_back() {
    run(|| async {
        set_language(Language::Persian);
        assert_eq!(show_number(-2.456), "-۲٫۴۶");
        assert_eq!(parse_number("-۲٫۴۶"), Some(-2.46));
        assert_eq!(
            typed_rows(texts().print.typed_hint, 10),
            Some(vec![0, 1, 2, 3, 4, 7])
        );
        set_language(Language::English);
        assert_eq!(show_number(-0.001), "0");
        assert_eq!(parse_number("2,5"), Some(2.5));
        for wrong in ["", "1e5", "+5", "inf", "1.2.3", "x"] {
            assert_eq!(parse_number(wrong), None, "{wrong:?}");
        }
    });
}
