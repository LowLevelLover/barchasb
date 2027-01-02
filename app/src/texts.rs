//! Every text of the window. `texts/english.rs` and `texts/persian.rs` have it in
//! the two languages: the compiler finds a text that one of them does not have.

mod english;
pub mod messages;
mod persian;

use std::fmt::Display;

use nsh_core::prelude::*;
use nsh_platform_linux::gtk4 as gtk;

pub use english::ENGLISH;
pub use persian::PERSIAN;

use crate::objects::ObjectType;
use crate::unit::Unit;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Language {
    #[default]
    English,
    Persian,
}

impl Language {
    /// The language that goes with a code such as "fa", "fa_IR" or "en".
    pub fn from_code(code: &str) -> Language {
        if code.starts_with("fa") {
            Language::Persian
        } else {
            Language::English
        }
    }

    /// The code under which the choice is remembered.
    pub fn code(self) -> &'static str {
        match self {
            Language::English => "en",
            Language::Persian => "fa",
        }
    }
}

/// The language of the window. What reads it runs again for another one.
pub fn language() -> Language {
    // Where no engine runs, as in a unit test, there is no choice to read.
    try_global::<Language>().map_or(Language::English, |language| language.get())
}

/// Only for the start and the button for the other language.
pub fn set_language(language: Language) {
    global::<Language>().set(language);
    // NSH sorts the stops of Tab by GTK's own direction. It is set for English
    // as well, because on a system in Persian GTK starts from the right.
    let direction = match language {
        Language::English => gtk::TextDirection::Ltr,
        Language::Persian => gtk::TextDirection::Rtl,
    };
    // GTK is used on its own thread only. Dropping the answer does not stop it.
    drop(run_on_main_thread(move || {
        // The headless tests run without GTK.
        if gtk::is_initialized() {
            gtk::Widget::set_default_direction(direction);
        }
    }));
}

/// The texts in the language of the window.
pub fn texts() -> &'static Texts {
    match language() {
        Language::English => &ENGLISH,
        Language::Persian => &PERSIAN,
    }
}

pub struct Texts {
    /// The way the language is written.
    pub direction: LayoutDirection,
    /// The button for the other language, in that language.
    pub other_language: &'static str,
    pub number: fn(&dyn Display) -> String,
    /// A length field title with the chosen unit after it.
    pub with_unit: fn(&str, Unit) -> String,
    /// A message of the app itself, which is always in English.
    pub message: fn(&str) -> String,
    pub close: &'static str,
    pub object_names: fn(ObjectType) -> &'static str,
    /// The messages of the app about an object start with a verb: "has no data."
    pub object_error: fn(ObjectType, &str) -> String,
    /// The content of a new text object.
    pub new_text: &'static str,
    pub canvas: Canvas,
    pub top_bar: TopBar,
    pub add_bar: fn(ObjectType) -> String,
    pub new_label: NewLabel,
    pub naming: Naming,
    pub settings: Settings,
    pub files: Files,
    pub unsaved: Unsaved,
    pub list: List,
    pub pager: Pager,
    pub insert: Insert,
    pub column: Column,
    pub print: Print,
    pub printer: Printer,
    pub printed: Printed,
}

pub struct Canvas {
    /// On the backing paper, beside the picture of the printer.
    pub out_of_printer: &'static str,
}

pub struct TopBar {
    pub new: &'static str,
    pub open: &'static str,
    pub recent: &'static str,
    pub save: &'static str,
    pub save_as: &'static str,
    pub save_as_file: &'static str,
    pub save_as_design: &'static str,
    pub undo: &'static str,
    pub redo: &'static str,
    pub zoom_in: &'static str,
    pub zoom_out: &'static str,
    pub fit: &'static str,
    pub zoom: fn(i32) -> String,
    pub grid: &'static str,
    pub grid_size: &'static str,
    pub grid_step: fn(usize, Unit) -> String,
    pub light_theme: &'static str,
    pub dark_theme: &'static str,
    pub list: &'static str,
    pub list_hint: &'static str,
    pub print: &'static str,
    pub print_hint: &'static str,
    pub newer_release: fn(&str) -> String,
    pub newer_release_hint: fn(&str) -> String,
    pub untitled: &'static str,
    pub unsaved: &'static str,
}

/// The window for a new label.
pub struct NewLabel {
    pub title: &'static str,
    pub own_sizes: &'static str,
    pub common_sizes: &'static str,
    pub measure: &'static str,
    pub size: fn(f32, f32, Unit) -> String,
    pub delete_size: fn(&str) -> String,
    pub empty: &'static str,
    /// The ready-made designs, by their name without the language.
    pub designs: fn(&str) -> Option<&'static str>,
    pub delete_design: fn(&str) -> String,
    pub delete_question: fn(&str) -> String,
    pub delete_body: &'static str,
    pub delete: &'static str,
    pub cancel: &'static str,
}

/// The window that asks for the name of a size or a design.
pub struct Naming {
    pub size: &'static str,
    pub design: &'static str,
    pub name: &'static str,
    pub taken: &'static str,
    pub cancel: &'static str,
    pub save: &'static str,
    pub replace: &'static str,
}

pub struct Settings {
    pub label: &'static str,
    pub width: &'static str,
    pub height: &'static str,
    pub gap: &'static str,
    pub turn_label: &'static str,
    pub save_size: &'static str,
    pub unit: &'static str,
    pub mm: &'static str,
    pub inch: &'static str,
    pub lock_aspect: &'static str,
    pub x: &'static str,
    pub y: &'static str,
    pub several: fn(usize) -> String,
    pub group: fn(usize) -> String,
    pub align_start: &'static str,
    pub align_centre: &'static str,
    pub align_end: &'static str,
    pub align_top: &'static str,
    pub align_middle: &'static str,
    pub align_bottom: &'static str,
    pub rotate: &'static str,
    pub duplicate: &'static str,
    pub to_front: &'static str,
    pub to_back: &'static str,
    pub lock: &'static str,
    pub unlock: &'static str,
    pub not_printed: &'static str,
    pub flip_horizontal: &'static str,
    pub flip_vertical: &'static str,
    pub make_group: &'static str,
    pub ungroup: &'static str,
    pub delete: &'static str,
    pub text: &'static str,
    pub font: &'static str,
    pub no_font: &'static str,
    pub font_missing: fn(&str, &str) -> String,
    pub size: &'static str,
    pub regular: &'static str,
    pub bold: &'static str,
    pub italic: &'static str,
    pub underline: &'static str,
    pub line_spacing: &'static str,
    pub text_align: &'static str,
    pub automatic: &'static str,
    pub automatic_hint: &'static str,
    pub left: &'static str,
    pub center: &'static str,
    pub right: &'static str,
    pub justify: &'static str,
    pub vertical_align: &'static str,
    pub top: &'static str,
    pub middle: &'static str,
    pub bottom: &'static str,
    pub wrap: &'static str,
    pub wrap_words: &'static str,
    pub wrap_letters: &'static str,
    pub wrap_none: &'static str,
    pub background: &'static str,
    pub background_none: &'static str,
    pub data: &'static str,
    pub show_text: &'static str,
    pub kind: &'static str,
    /// The groups of the kinds of barcodes.
    pub kinds: Kinds,
    pub value_place: &'static str,
    pub below: &'static str,
    pub above: &'static str,
    pub inside: &'static str,
    pub see_through: &'static str,
    pub white: &'static str,
    pub black: &'static str,
    pub line: &'static str,
    pub corner: &'static str,
    pub picture: &'static str,
    pub one_picture: &'static str,
    pub from_list: &'static str,
    pub picture_file: &'static str,
    pub replace_picture: &'static str,
    pub style: &'static str,
    pub sharp: &'static str,
    pub sharp_hint: &'static str,
    pub smooth: &'static str,
    pub smooth_hint: &'static str,
    pub dots: &'static str,
    pub dots_hint: &'static str,
    pub lightness: &'static str,
    pub detail: &'static str,
    pub dot_size: &'static str,
    pub small: &'static str,
    pub medium: &'static str,
    pub large: &'static str,
}

pub struct Kinds {
    pub shop: &'static str,
    pub stock: &'static str,
    pub square: &'static str,
    pub gs1: &'static str,
}

pub struct Files {
    pub label_files: &'static str,
    pub pictures: &'static str,
    pub new_name: &'static str,
    pub lists: &'static str,
    pub problem: &'static str,
    pub ok: &'static str,
}

pub struct Unsaved {
    pub title: &'static str,
    pub body: &'static str,
    pub list_body: &'static str,
    pub both_body: &'static str,
    pub save: &'static str,
    pub discard: &'static str,
    pub cancel: &'static str,
}

pub struct List {
    pub open: &'static str,
    pub change: &'static str,
    pub read_again: &'static str,
    pub remove: &'static str,
    pub save: &'static str,
    pub row: &'static str,
    pub column: &'static str,
    pub rows: fn(usize) -> String,
    /// Matching rows and all rows.
    pub matching_rows: fn(usize, usize) -> String,
    pub search: &'static str,
    pub search_hint: &'static str,
    pub clear_search: &'static str,
    pub no_matches: &'static str,
    pub not_saved: &'static str,
    pub no_list: &'static str,
    pub sheet: &'static str,
    pub fill: &'static str,
    pub back: &'static str,
    pub close: &'static str,
    pub height: &'static str,
    pub tick: fn(usize) -> String,
    /// The column and the row.
    pub cell: fn(&str, usize) -> String,
    pub settings: fn(&str) -> String,
    pub formula: &'static str,
    /// The file and the message.
    pub missing: fn(&str, &str) -> String,
    pub changed: &'static str,
    pub changed_unsaved: &'static str,
    /// The file and the message.
    pub unreadable: fn(&str, &str) -> String,
}

pub struct Pager {
    pub row: &'static str,
    pub of: &'static str,
    pub previous: &'static str,
    pub next: &'static str,
    pub yellow: fn(usize) -> String,
    pub red: fn(usize) -> String,
}

/// The buttons that put a column into a text.
pub struct Insert {
    pub from_list: &'static str,
    pub other: &'static str,
    pub value: fn(&str) -> String,
}

pub struct Column {
    pub title: fn(&str) -> String,
    pub new_title: &'static str,
    pub name: &'static str,
    pub show_as: &'static str,
    pub text: &'static str,
    pub number: &'static str,
    pub date: &'static str,
    pub barcode: &'static str,
    pub digits: &'static str,
    pub decimals: &'static str,
    pub as_in_list: &'static str,
    /// Whether the numbers are written in Persian.
    pub thousands: fn(bool) -> String,
    pub date_style: &'static str,
    pub formula: &'static str,
    pub new_formula: &'static str,
    pub own_formula: &'static str,
    pub removes: &'static str,
    /// The row and the value of the list.
    pub becomes: fn(usize, &str) -> String,
    pub new: fn(usize) -> String,
    pub wrong_name: &'static str,
    pub name_taken: &'static str,
    pub cancel: &'static str,
    pub done: &'static str,
}

pub struct Print {
    pub title: &'static str,
    pub printer: &'static str,
    pub copies: &'static str,
    pub print: &'static str,
    pub print_labels: fn(usize) -> String,
    pub looking: &'static str,
    pub no_printer: &'static str,
    pub look_again: &'static str,
    pub wrong_copies: &'static str,
    pub too_many: &'static str,
    pub fix_first: &'static str,
    pub sent: fn(&str) -> String,
    pub products: &'static str,
    pub all: fn(usize) -> String,
    pub current: fn(usize) -> String,
    pub ticked: fn(usize) -> String,
    pub typed: &'static str,
    pub typed_hint: &'static str,
    pub wrong_rows: fn(usize) -> String,
    pub of_these: &'static str,
    pub parity_all: &'static str,
    pub odd: &'static str,
    pub even: &'static str,
    pub copies_of_each: &'static str,
    pub from_column: &'static str,
    pub column: &'static str,
    pub always: &'static str,
    pub order: &'static str,
    pub together: &'static str,
    pub rounds: &'static str,
    pub last_first: &'static str,
    pub summary: fn(usize) -> String,
    pub will_be_used: fn(usize) -> String,
    pub used: &'static str,
    /// How many of how many rows are checked.
    pub checking: fn(usize, usize) -> String,
    /// The names of the rows, from `row_names`.
    pub must_fix: fn(&str) -> String,
    pub row_names: fn(&[usize]) -> String,
    pub bad_copies: fn(usize) -> String,
    pub filter_all: fn(usize) -> String,
    pub filter_problems: fn(usize) -> String,
    pub must_be_fixed: &'static str,
    pub please_look: &'static str,
    pub show_row: fn(usize) -> String,
    /// The object, and its size before and after, in points.
    pub smaller: fn(&str, f32, f32) -> String,
    pub overlaps: fn(&str, &str) -> String,
    pub empty: fn(&str) -> String,
    pub the_object: fn(ObjectType) -> String,
    pub printed_so_far: &'static str,
    pub reports: &'static str,
    pub statuses: Statuses,
    /// A word of the print system that is not here is shown as it is.
    pub alerts: fn(&str) -> Option<&'static str>,
    pub not_logged: &'static str,
}

pub struct Statuses {
    pub idle: &'static str,
    pub printing: &'static str,
    pub stopped: &'static str,
}

/// The settings of one printer.
pub struct Printer {
    pub title: fn(&str) -> String,
    pub darkness: &'static str,
    pub darkness_as_is: &'static str,
    pub speed: &'static str,
    pub speed_as_is: &'static str,
    pub shift_right: &'static str,
    pub shift_down: &'static str,
    pub shift_hint: &'static str,
    pub cancel: &'static str,
    pub save: &'static str,
}

/// The log of what was printed.
pub struct Printed {
    pub title: &'static str,
    pub last: &'static str,
    pub nothing: &'static str,
    pub time: &'static str,
    pub printer: &'static str,
    pub label: &'static str,
    pub labels: &'static str,
    pub rows: &'static str,
}
