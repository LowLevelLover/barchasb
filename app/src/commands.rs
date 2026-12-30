//! What the window can ask the program to do. All errors are ready sentences
//! for the user.
//!
//! What is slow here, the window calls inside `in_background`.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::sync::mpsc::Sender;
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use barchasb::bitmap::Bitmap;
use barchasb::columns::{self, Cell, Values};
use barchasb::dates::today;
use barchasb::designs::{self, Design};
use barchasb::disk::write_safely;
use barchasb::fill::fill;
use barchasb::image::Picture;
use barchasb::label::{Column, Label, ListFile, Object};
use barchasb::list::{self, OpenList, Table};
use barchasb::log::Printed;
use barchasb::painter::{Painter, Problem};
use barchasb::printer::PrinterState;
use barchasb::settings::PrinterSettings;
use barchasb::{clipboard, file, image, log, printer, render, settings, text, tspl};
use cosmic_text::FontSystem;
use nsh_core::prelude::*;

/// Enough for a big order of several rolls; more is a mistake. The number is
/// also written in the messages `wrong_copies` and `too_many` of `texts`.
pub const MOST_LABELS: u64 = 9999;

/// Loading the fonts is slow, so it happens once.
static FONTS: LazyLock<Mutex<FontSystem>> = LazyLock::new(|| Mutex::new(text::load_fonts()));

/// One row to print, with its number of copies. Rows count from 0.
#[derive(Debug, Clone, PartialEq)]
pub struct Wanted {
    pub row: usize,
    pub copies: u32,
}

/// Runs a slow command on another thread, so that the window never waits.
pub async fn in_background<T: Send + 'static>(
    command: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    blocking(command).await.map_err(|error| error.to_string())?
}

pub fn open_label(path: &str) -> Result<Label, String> {
    let file = fs::read(path).map_err(|error| format!("Could not read {path}: {error}"))?;
    let mut label = file::read_label(&file)?;
    // In the window, the path of the list is the full one.
    if let Some(list) = &mut label.list {
        let file = folder_of(path).join(&list.file);
        list.file = file.to_string_lossy().into_owned();
    }
    Ok(label)
}

pub fn save_label(path: &str, mut label: Label) -> Result<(), String> {
    // A list in the folder of the label, or below it, moves with the label.
    if let Some(list) = &mut label.list
        && let Ok(inside) = Path::new(&list.file).strip_prefix(folder_of(path))
    {
        list.file = inside.to_string_lossy().into_owned();
    }
    // Never write a file that we cannot open again.
    label.check()?;
    let file = file::write_label(&label, Path::new(path))?;
    write_safely(Path::new(path), &file).map_err(|error| format!("Could not save {path}: {error}"))
}

pub fn read_picture(path: &str) -> Result<Picture, String> {
    let file = fs::read(path).map_err(|error| format!("Could not read {path}: {error}"))?;
    image::read_picture(&file).map_err(|problem| format!("The file {path} {problem}"))
}

/// The objects in a text of the clipboard. Not set for a text that was not
/// copied in Barchasb.
pub fn read_objects(text: &str) -> Result<Option<Vec<Object>>, String> {
    clipboard::read_objects(text)
}

/// The picture of one object, filled with the values of one row.
pub fn draw_object(
    object: &Object,
    names: &[String],
    cells: &[Cell],
    list: Option<&ListFile>,
) -> Result<Bitmap, String> {
    let object = fill(object, names, cells, list)?;
    render::draw_object(&object, &mut fonts())
}

pub fn read_list(path: &str, sheet: Option<&str>) -> Result<OpenList, String> {
    list::read_list(Path::new(path), sheet)
}

/// Whether a list can be written to this file. An Excel file is never written.
pub fn is_text_file(path: &Path) -> bool {
    path.extension().is_some_and(|extension| {
        ["csv", "tsv", "txt"]
            .iter()
            .any(|ending| extension.eq_ignore_ascii_case(ending))
    })
}

/// Writes the list as a CSV file. `old` is the table that was read from this
/// file: if the file holds something else now, nothing is written.
pub fn save_list(path: &str, table: &Table, old: Option<&Table>) -> Result<(), String> {
    let file = Path::new(path);
    // An Excel file is never written, also not through a link.
    let real = fs::canonicalize(file).unwrap_or_else(|_| file.to_path_buf());
    if !is_text_file(&real) {
        return Err("A list can only be saved as a .csv, .tsv or .txt file.".to_string());
    }

    let mut old_file = None;
    if let Some(old) = old {
        match fs::read(file) {
            Ok(bytes) => {
                if list::read_list(file, None)?.table != *old {
                    return Err(
                        "The list was changed by another program. Nothing was saved. \
                         Read the list again."
                            .to_string(),
                    );
                }
                old_file = Some(bytes);
            }
            // A file that was deleted has nothing that could be overwritten.
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(format!("Could not read {path}: {error}")),
        }
    }
    let csv = list::to_csv(table, old_file.as_deref())?;
    write_safely(file, &csv).map_err(|error| format!("Could not save {path}: {error}"))
}

/// The values of all rows, with the date of the computer for `{today}`.
pub fn calculate(table: &Table, columns: &BTreeMap<String, Column>) -> Values {
    columns::calculate(table, columns, today())
}

/// The ready-made designs and those of the user.
pub fn designs() -> Result<Vec<Design>, String> {
    designs::all()
}

pub fn open_design(design: &Design) -> Result<Label, String> {
    designs::open(design)
}

pub fn save_design(name: &str, label: &Label) -> Result<(), String> {
    designs::save(name, label)
}

pub fn delete_design(name: &str) -> Result<(), String> {
    designs::delete(name)
}

/// The picture of a label for a design to choose.
pub fn design_picture(label: &Label, pixels: usize) -> Result<Bitmap, String> {
    designs::picture(label, today(), pixels, &mut fonts())
}

/// Checks the label with every row and sends each one as it is done. Rows count
/// from 0. It stops when nobody receives any more, as when a newer check begins.
pub fn check_rows(label: &Label, values: &Values, checked: Sender<(usize, Vec<Problem>)>) {
    let painter = Painter::new(label, &mut fonts());
    for (row, cells) in values.rows.iter().enumerate() {
        // The fonts are locked for one row, so drawing the label can go on.
        let problems = painter.check(&values.names, cells, &mut fonts());
        if checked.send((row, problems)).is_err() {
            break;
        }
        // The lock is not fair: without this pause the next row would take it
        // again, and a drawing that waits for it would wait for the whole check.
        thread::sleep(Duration::from_micros(100));
    }
}

/// Prints the rows in the given order as one job. If one of them is wrong,
/// nothing at all is sent to the printer. `path` is the file of the label, not
/// set if it was never saved. Gives back why the print is not in the log, if the
/// log could not be written: the labels are printed all the same.
pub fn print_labels(
    label: &Label,
    values: &Values,
    labels: &[Wanted],
    printer: &str,
    path: Option<&str>,
) -> Result<Option<String>, String> {
    if labels.is_empty() || labels.iter().any(|wanted| wanted.copies == 0) {
        return Err("The number of copies must be a whole number of 1 or more.".to_string());
    }
    let total: u64 = labels.iter().map(|wanted| u64::from(wanted.copies)).sum();
    if total > MOST_LABELS {
        return Err(format!(
            "At most {MOST_LABELS} labels can be printed at once, not {total}."
        ));
    }
    label.check()?;
    let settings = settings::read(printer)?;

    // Every row is drawn before the first byte goes to the printer. A row that
    // comes several times is drawn once.
    let painter = Painter::new(label, &mut fonts());
    let mut pictures = HashMap::new();
    for row in labels.iter().map(|wanted| wanted.row) {
        if pictures.contains_key(&row) {
            continue;
        }
        let cells = values
            .rows
            .get(row)
            .ok_or_else(|| format!("The list has no row {}.", row + 1))?;
        let bitmap = painter
            .paint(&values.names, cells, &mut fonts())
            .map_err(|problem| match label.list {
                Some(_) => format!("Row {}: {problem}", row + 1),
                None => problem,
            })?;
        pictures.insert(row, tspl::picture(label, &bitmap, &settings));
    }

    let mut job = tspl::job_start(label, &settings);
    for wanted in labels {
        tspl::add_label(&mut job, &pictures[&wanted.row], wanted.copies);
    }
    printer::send(printer, &job)?;

    // Without a list, the one row of the label says nothing.
    let rows = match label.list {
        Some(_) => log::row_ranges(labels.iter().map(|wanted| wanted.row)),
        None => String::new(),
    };
    Ok(log::add(printer, path.unwrap_or(""), total, &rows).err())
}

pub fn printer_settings(printer: &str) -> Result<PrinterSettings, String> {
    settings::read(printer)
}

pub fn save_printer_settings(printer: &str, settings: &PrinterSettings) -> Result<(), String> {
    settings::write(printer, settings)
}

pub fn printer_state(printer: &str) -> Option<PrinterState> {
    printer::state(printer)
}

pub fn last_printed() -> Result<Vec<Printed>, String> {
    log::last()
}

pub fn printer_names() -> Result<Vec<String>, String> {
    printer::names()
}

pub fn font_names() -> Vec<String> {
    text::font_names(&fonts())
}

fn folder_of(path: &str) -> &Path {
    Path::new(path).parent().unwrap_or(Path::new(""))
}

fn fonts() -> MutexGuard<'static, FontSystem> {
    // A crash while drawing does not harm the fonts, so later drawings go on.
    FONTS.lock().unwrap_or_else(PoisonError::into_inner)
}
