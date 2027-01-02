//! Small windows, as a tiling desktop makes them: down to 640x360 everything can
//! be reached. Positions are measured, not pictures.

use std::panic::{AssertUnwindSafe, catch_unwind};

use barchasb_app::objects::ObjectType::Rectangle;
use barchasb_app::texts::{ENGLISH, PERSIAN, Texts};
use barchasb_app::unit::Unit;
use nsh_engine::{Point, Points, Size};
use nsh_testing::Headless;

use crate::common::{alone, log_file};
use crate::helpers::*;

/// The least size, one between, and half of a 1920x1080 screen.
const SIZES: [(f32, f32); 3] = [(640.0, 360.0), (700.0, 500.0), (960.0, 540.0)];

struct Case {
    size: (f32, f32),
    language: &'static str,
    words: &'static Texts,
}

impl Case {
    fn start(&self, file: Option<&std::path::Path>) -> Headless {
        start_sized(file, &[("language", self.language)], self.size)
    }

    fn outside(&self, app: &Headless, selector: &str) -> Option<String> {
        outside(app, selector, self.size)
    }

    /// Like `outside`, but what is in a part that scrolls may be scrolled to.
    fn not_reached(&self, app: &mut Headless, selector: &str) -> Option<String> {
        let wrong = self.outside(app, selector)?;
        for by in [4000.0, -4000.0] {
            if let Err(error) = app.scroll(selector, Points(by)) {
                if by < 0.0 {
                    return Some(format!("{wrong}; it cannot be scrolled to: {error}"));
                }
                continue;
            }
            self.outside(app, selector)?;
        }
        Some(format!("{wrong}, also after scrolling"))
    }
}

/// Every size in both languages; all that is wrong anywhere is told at once.
fn everywhere(look: impl Fn(&Case, &mut Vec<Option<String>>)) {
    let mut wrong = Vec::new();
    for size in SIZES {
        for (language, words) in [("en", &ENGLISH), ("fa", &PERSIAN)] {
            let case = Case {
                size,
                language,
                words,
            };
            let mut found = Vec::new();
            let ran = catch_unwind(AssertUnwindSafe(|| look(&case, &mut found)));
            if ran.is_err() {
                found.push(Some("the window could not be brought there".to_string()));
            }
            let at = format!("{}x{} {language}", size.0, size.1);
            wrong.extend(found.into_iter().flatten().map(|w| format!("{at}: {w}")));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// The button with these words in the dialog.
fn in_dialog(words: &str) -> String {
    format!("role:dialog >> role:button[{words}]")
}

/// The close button of the dialog that is this many above the first one.
fn close_of(words: &Texts, nth: usize) -> String {
    format!("role:dialog >> label:{} >> nth={nth}", words.close)
}

fn field(name: &str) -> String {
    format!("role:dialog >> label:{name}")
}

const ROWS: &str = "name\nfirst\nsecond\nthird\n";
const LISTED: &str = r#"{"width_mm":100,"height_mm":60,"gap_mm":2,"list":{"file":"p.csv"},"objects":[
    {"type":"text","x_mm":5,"y_mm":5,"width_mm":90,"height_mm":20,"text":"{name}","size_pt":20}]}"#;

fn listed(case: &Case) -> Headless {
    let own = scratch();
    std::fs::write(own.join("p.csv"), ROWS).unwrap();
    std::fs::write(own.join("p.json"), LISTED).unwrap();
    case.start(Some(&own.join("p.json")))
}

fn print_window(app: &mut Headless, words: &Texts, total: usize) {
    key(app, "ctrl+p");
    see(app, words.print.printed_so_far);
    until_on(app, &in_dialog(&(words.print.print_labels)(total)));
}

#[test]
fn every_button_of_the_top_bar_is_in_a_small_window() {
    everywhere(|case, wrong| {
        let app = case.start(None);
        let buttons = top_bar(case.words);
        for button in &buttons {
            wrong.push(case.outside(&app, button));
        }
        wrong.extend(overlapping(&app, &buttons).into_iter().map(Some));
    });
}

#[test]
fn list_and_print_show_their_words_from_940_points() {
    let mut wrong = Vec::new();
    for size in [(940.0, 600.0), (1280.0, 800.0)] {
        for (language, words) in [("en", &ENGLISH), ("fa", &PERSIAN)] {
            let app = start_sized(None, &[("language", language)], size);
            for name in [words.top_bar.list, words.top_bar.print] {
                let text = format!("role:button[{name}] >> text:{name}");
                wrong.extend(outside(&app, &text, size));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn the_print_window_without_a_list_in_a_small_window() {
    let _one = alone();
    everywhere(|case, wrong| {
        let w = case.words;
        let mut app = case.start(None);
        print_window(&mut app, w, 1);
        wrong.push(case.outside(&app, &close_of(w, 0)));
        wrong.push(case.outside(&app, &in_dialog(&(w.print.print_labels)(1))));
        wrong.push(case.not_reached(&mut app, &field(w.print.copies)));
    });
}

#[test]
fn the_print_window_with_a_list_in_a_small_window() {
    let _one = alone();
    everywhere(|case, wrong| {
        let w = case.words;
        let mut app = listed(case);
        print_window(&mut app, w, 3);
        wrong.push(case.outside(&app, &close_of(w, 0)));
        wrong.push(case.outside(&app, &in_dialog(&(w.print.print_labels)(3))));
        wrong.push(case.not_reached(&mut app, &field(w.print.last_first)));
    });
}

#[test]
fn what_was_printed_so_far_in_a_small_window() {
    let _one = alone();
    std::fs::create_dir_all(log_file().parent().unwrap()).unwrap();
    let lines: String = (1..=40)
        .map(|n| format!("2026-01-01 10:00:00,Test_printer,line-{n:02},1,\n"))
        .collect();
    std::fs::write(log_file(), lines).unwrap();
    everywhere(|case, wrong| {
        let w = case.words;
        let mut app = case.start(None);
        key(&mut app, "ctrl+p");
        see(&mut app, w.print.printed_so_far);
        press_words(&mut app, w.print.printed_so_far);
        see(&mut app, "line-40");
        wrong.push(case.outside(&app, &close_of(w, 1)));
        wrong.push(case.not_reached(&mut app, "text:line-01"));
    });
}

#[test]
fn the_printer_settings_in_a_small_window() {
    let _one = alone();
    everywhere(|case, wrong| {
        let w = case.words;
        let mut app = case.start(None);
        print_window(&mut app, w, 1);
        press(&mut app, &(w.printer.title)("Test_printer"));
        see(&mut app, w.printer.shift_hint);
        // With its own darkness and speed the window has all its fields.
        press(&mut app, w.printer.darkness_as_is);
        press(&mut app, w.printer.speed_as_is);
        see(&mut app, w.printer.speed);
        wrong.push(case.outside(&app, &close_of(w, 1)));
        wrong.push(case.outside(&app, &in_dialog(w.printer.cancel)));
        wrong.push(case.outside(&app, &in_dialog(w.printer.save)));
        wrong.push(case.not_reached(
            &mut app,
            &field(&with_unit(w, w.printer.shift_down, Unit::Mm)),
        ));
    });
}

#[test]
fn the_window_for_a_new_label_in_a_small_window() {
    let _one = own_designs();
    everywhere(|case, wrong| {
        let w = case.words;
        let mut app = case.start(None);
        key(&mut app, "ctrl+n");
        see(&mut app, w.new_label.common_sizes);
        wrong.push(case.outside(&app, &close_of(w, 0)));
        for name in [w.settings.width, w.settings.height, w.settings.gap] {
            wrong.push(case.not_reached(&mut app, &field(&with_unit(w, name, Unit::Mm))));
        }
        // The first choice: an empty label.
        wrong.push(case.not_reached(&mut app, &format!("text:{}", w.new_label.empty)));
    });
}

/// The column of sizes is narrow and low there: the fields must not take its height away. GTK draws higher
/// lines than the headless window, so what is one row there is asked for here as three.
#[test]
fn rows_of_common_sizes_show_when_the_window_for_a_new_label_opens() {
    let _one = own_designs();
    everywhere(|case, wrong| {
        let w = case.words;
        let mut app = case.start(None);
        key(&mut app, "ctrl+n");
        see(&mut app, w.new_label.common_sizes);
        // Two sizes in a row, in the order of the list.
        let sides = [25.0, 50.0, 60.0, 75.0, 100.0];
        for (width, height) in sides.map(|height| (100.0, height)) {
            let button = format!(
                "role:button[{}]",
                (w.new_label.size)(width, height, Unit::Mm)
            );
            wrong.push(case.outside(&app, &button));
        }
    });
}

#[test]
fn the_window_for_a_name_in_a_small_window() {
    let _one = own_designs();
    everywhere(|case, wrong| {
        let w = case.words;
        let mut app = case.start(None);
        press(&mut app, &(w.add_bar)(Rectangle));
        // The name of the button is translated, so it is pressed by hand.
        press(&mut app, w.top_bar.save_as);
        press(&mut app, w.top_bar.save_as_design);
        see(&mut app, w.naming.design);
        wrong.push(case.outside(&app, &close_of(w, 0)));
        wrong.push(case.outside(&app, &in_dialog(w.naming.cancel)));
        wrong.push(case.outside(&app, &in_dialog(w.naming.save)));
        wrong.push(case.not_reached(&mut app, &field(w.naming.name)));
    });
}

#[test]
fn the_settings_of_a_column_in_a_small_window() {
    everywhere(|case, wrong| {
        let w = case.words;
        let mut app = listed(case);
        app.press(&format!("role:button[{}]", w.top_bar.list))
            .unwrap();
        press(&mut app, &(w.list.settings)("name"));
        see(&mut app, &(w.column.title)("name"));
        wrong.push(case.outside(&app, &close_of(w, 0)));
        wrong.push(case.outside(&app, &in_dialog(w.column.cancel)));
        wrong.push(case.outside(&app, &in_dialog(w.column.done)));
        wrong.push(case.not_reached(&mut app, &field(w.column.formula)));
    });
}

#[test]
fn the_question_about_unsaved_changes_in_a_small_window() {
    everywhere(|case, wrong| {
        let w = case.words;
        let mut app = case.start(None);
        press(&mut app, &(w.add_bar)(Rectangle));
        key(&mut app, "ctrl+n");
        see(&mut app, w.unsaved.title);
        for name in [w.unsaved.discard, w.unsaved.cancel, w.unsaved.save] {
            wrong.push(case.outside(&app, &in_dialog(name)));
        }
    });
}

#[test]
fn the_window_of_an_error_in_a_small_window() {
    everywhere(|case, wrong| {
        let w = case.words;
        let broken = scratch().join("broken.json");
        std::fs::write(&broken, "{ broken").unwrap();
        let mut app = case.start(Some(&broken));
        see(&mut app, w.files.problem);
        wrong.push(case.outside(&app, &in_dialog(w.files.ok)));
    });
}

#[test]
fn the_question_before_a_design_is_deleted_in_a_small_window() {
    let _one = own_designs();
    everywhere(|case, wrong| {
        let w = case.words;
        // Saved in a window of the usual size.
        let mut app = start_with(None, &[("language", case.language)]);
        press(&mut app, &(w.add_bar)(Rectangle));
        press(&mut app, w.top_bar.save_as);
        press(&mut app, w.top_bar.save_as_design);
        let name = format!("small {} {}", case.size.0, case.language);
        app.type_text(&field(w.naming.name), &name).unwrap();
        app.press(&in_dialog(w.naming.save)).unwrap();
        gone(&mut app, &format!("label:{}", w.naming.name));
        app.set_viewport(Size::new(Points(case.size.0), Points(case.size.1)))
            .unwrap();
        key(&mut app, "ctrl+n");
        see(&mut app, w.unsaved.title);
        app.press(&in_dialog(w.unsaved.discard)).unwrap();
        see(&mut app, w.new_label.common_sizes);
        press(&mut app, &(w.new_label.delete_design)(&name));
        see(&mut app, w.new_label.delete_body);
        wrong.push(case.outside(&app, &in_dialog(w.new_label.cancel)));
        wrong.push(case.outside(&app, &in_dialog(w.new_label.delete)));
    });
}

/// How high the list is, and what is wrong with the label above it.
fn list_height(app: &Headless) -> f32 {
    let list = app.screen().layout("id:list").unwrap().expect("the list");
    list.bounds.size.height.0
}

fn label_in_view(app: &Headless) -> Option<String> {
    let [label, canvas] = ["id:label", "id:canvas"]
        .map(|selector| app.screen().layout(selector).unwrap().map(|l| l.bounds));
    let (Some(label), Some(canvas)) = (label, canvas) else {
        let missing = if canvas.is_none() { "canvas" } else { "label" };
        return Some(format!("the {missing} is not shown at all"));
    };
    let top = label.origin.y.0.max(canvas.origin.y.0);
    let bottom =
        (label.origin.y.0 + label.size.height.0).min(canvas.origin.y.0 + canvas.size.height.0);
    (bottom - top < 60.0).then(|| format!("{:.0} points of the label are in view", bottom - top))
}

#[test]
fn an_open_list_leaves_the_label_in_view_and_keeps_its_height() {
    everywhere(|case, wrong| {
        let w = case.words;
        let mut app = listed(case);
        app.press(&format!("role:button[{}]", w.top_bar.list))
            .unwrap();
        see(&mut app, &(w.list.rows)(3));
        let edge = format!("label:{}", w.list.height);
        wrong.push(label_in_view(&app));
        wrong.push(case.outside(&app, &edge));
        wrong.push(case.outside(&app, &format!("label:{}", w.list.search)));

        // A height chosen in a big window comes back after a small one.
        let big = Size::new(Points(1280.0), Points(800.0));
        app.set_viewport(big).unwrap();
        let usual = list_height(&app);
        app.drag(
            &edge,
            Point::new(Points(0.0), Points(-100.0)),
            Default::default(),
        )
        .unwrap();
        let chosen = list_height(&app);
        if (chosen - usual - 100.0).abs() > 2.0 {
            wrong.push(Some(format!(
                "the edge was pulled from {usual} to {chosen}"
            )));
        }
        app.set_viewport(Size::new(Points(case.size.0), Points(case.size.1)))
            .unwrap();
        wrong.push(label_in_view(&app));
        wrong.push(case.outside(&app, &edge));
        app.set_viewport(big).unwrap();
        let after = list_height(&app);
        if (after - chosen).abs() > 2.0 {
            wrong.push(Some(format!(
                "the chosen {chosen} points came back as {after}"
            )));
        }
    });
}
