//! What the window can ask the program to do. All errors are ready sentences
//! for the user.
//!
//! The commands are `async`, so a slow one never blocks the window.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use barchasb::columns::{self, Cell, Values};
use barchasb::dates::{Day, parse_day};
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
use serde::{Deserialize, Serialize};
use tauri::State;
use tauri::ipc::{Channel, Response};

use crate::update;

type Fonts<'a> = State<'a, Mutex<FontSystem>>;

/// Enough for a big order of several rolls; more is a mistake.
const MOST_LABELS: u64 = 9999;

/// How many checks of the rows were started. An older one stops when a newer
/// one begins.
#[derive(Default)]
pub struct Checks(AtomicU64);

/// What `check_rows` found in one row. Rows count from 0.
#[derive(Clone, Serialize)]
pub struct Checked {
    row: usize,
    problems: Vec<Problem>,
}

/// One row to print, with its number of copies. Rows count from 0.
#[derive(Deserialize)]
pub struct Wanted {
    row: usize,
    copies: u32,
}

/// The label file that the program was started with, as a double click on the file
/// does it.
#[tauri::command]
pub async fn first_file() -> Option<String> {
    let file = std::path::absolute(std::env::args_os().nth(1)?).ok()?;
    Some(file.to_string_lossy().into_owned())
}

#[tauri::command]
pub async fn open_label(path: String) -> Result<Label, String> {
    let file = fs::read(&path).map_err(|error| format!("Could not read {path}: {error}"))?;
    let mut label = file::read_label(&file)?;
    // In the window, the path of the list is the full one.
    if let Some(list) = &mut label.list {
        let file = folder_of(&path).join(&list.file);
        list.file = file.to_string_lossy().into_owned();
    }
    Ok(label)
}

#[tauri::command]
pub async fn save_label(path: String, mut label: Label) -> Result<(), String> {
    // A list in the folder of the label, or below it, moves with the label.
    if let Some(list) = &mut label.list
        && let Ok(inside) = Path::new(&list.file).strip_prefix(folder_of(&path))
    {
        list.file = inside.to_string_lossy().into_owned();
    }
    // Never write a file that we cannot open again.
    label.check()?;
    let file = file::write_label(&label, Path::new(&path))?;
    write_safely(Path::new(&path), &file).map_err(|error| format!("Could not save {path}: {error}"))
}

#[tauri::command]
pub async fn read_picture(path: String) -> Result<Picture, String> {
    let file = fs::read(&path).map_err(|error| format!("Could not read {path}: {error}"))?;
    image::read_picture(&file).map_err(|problem| format!("The file {path} {problem}"))
}

/// The objects in a text of the clipboard. Not set for a text that was not
/// copied in Barchasb.
#[tauri::command]
pub async fn read_objects(text: String) -> Result<Option<Vec<Object>>, String> {
    clipboard::read_objects(&text)
}

/// The PNG picture of one object, with see-through white, filled with the
/// values of one row. It is made half as big `halvings` times.
#[tauri::command]
pub async fn draw_object(
    object: Object,
    names: Vec<String>,
    cells: Vec<Cell>,
    list: Option<ListFile>,
    halvings: u8,
    fonts: Fonts<'_>,
) -> Result<Response, String> {
    let object = fill(&object, &names, &cells, list.as_ref())?;
    let mut bitmap = render::draw_object(&object, &mut lock(&fonts))?;
    for _ in 0..halvings {
        bitmap = bitmap.halved();
    }
    Ok(Response::new(bitmap.to_transparent_png()?))
}

#[tauri::command]
pub async fn read_list(path: String, sheet: Option<String>) -> Result<OpenList, String> {
    list::read_list(Path::new(&path), sheet.as_deref())
}

/// Writes the list as a CSV file. `old` is the table that was read from this
/// file: if the file holds something else now, nothing is written.
#[tauri::command]
pub async fn save_list(path: String, table: Table, old: Option<Table>) -> Result<(), String> {
    let file = Path::new(&path);
    // An Excel file is never written, also not through a link.
    let real = fs::canonicalize(file).unwrap_or_else(|_| file.to_path_buf());
    let is_text = real.extension().is_some_and(|extension| {
        ["csv", "tsv", "txt"]
            .iter()
            .any(|text| extension.eq_ignore_ascii_case(text))
    });
    if !is_text {
        return Err("A list can only be saved as a .csv, .tsv or .txt file.".to_string());
    }

    let mut old_file = None;
    if let Some(old) = old {
        match fs::read(file) {
            Ok(bytes) => {
                if list::read_list(file, None)?.table != old {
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
    let csv = list::to_csv(&table, old_file.as_deref())?;
    write_safely(file, &csv).map_err(|error| format!("Could not save {path}: {error}"))
}

/// The values of all rows. `today` is the date of the computer, as "2026-12-25".
#[tauri::command]
pub async fn calculate(
    table: Table,
    columns: BTreeMap<String, Column>,
    today: String,
) -> Result<Values, String> {
    Ok(columns::calculate(&table, &columns, day_of(&today)?))
}

/// The ready-made designs and those of the user.
#[tauri::command]
pub async fn designs() -> Result<Vec<Design>, String> {
    designs::all()
}

#[tauri::command]
pub async fn open_design(design: Design) -> Result<Label, String> {
    designs::open(&design)
}

#[tauri::command]
pub async fn save_design(name: String, label: Label) -> Result<(), String> {
    designs::save(&name, &label)
}

#[tauri::command]
pub async fn delete_design(name: String) -> Result<(), String> {
    designs::delete(&name)
}

/// The PNG picture of a label for a design to choose, with see-through white.
#[tauri::command]
pub async fn design_picture(
    label: Label,
    today: String,
    pixels: usize,
    fonts: Fonts<'_>,
) -> Result<Response, String> {
    let bitmap = designs::picture(&label, day_of(&today)?, pixels, &mut lock(&fonts))?;
    Ok(Response::new(bitmap.to_transparent_png()?))
}

/// Checks the label with every row and tells the window about each one.
#[tauri::command]
pub async fn check_rows(
    label: Label,
    values: Values,
    onrow: Channel<Checked>,
    checks: State<'_, Checks>,
    fonts: Fonts<'_>,
) -> Result<(), String> {
    let this_check = checks.0.fetch_add(1, Ordering::SeqCst) + 1;
    let painter = Painter::new(&label, &mut lock(&fonts));
    for (row, cells) in values.rows.iter().enumerate() {
        if checks.0.load(Ordering::SeqCst) != this_check {
            break;
        }
        // The fonts are locked for one row, so drawing the label can go on.
        let problems = painter.check(&values.names, cells, &mut lock(&fonts));
        onrow
            .send(Checked { row, problems })
            .map_err(|error| format!("Could not tell the window: {error}"))?;
        // The lock is not fair: without this pause the next row would take it
        // again, and a drawing that waits for it would wait for the whole check.
        thread::sleep(Duration::from_micros(100));
    }
    Ok(())
}

/// Prints the rows in the given order as one job. If one of them is wrong,
/// nothing at all is sent to the printer. `path` is the file of the label, not
/// set if it was never saved. Gives back why the print is not in the log, if the
/// log could not be written: the labels are printed all the same.
#[tauri::command]
pub async fn print_labels(
    label: Label,
    values: Values,
    labels: Vec<Wanted>,
    printer: String,
    path: Option<String>,
    fonts: Fonts<'_>,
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
    let settings = settings::read(&printer)?;

    // Every row is drawn before the first byte goes to the printer. A row that
    // comes several times is drawn once.
    let painter = Painter::new(&label, &mut lock(&fonts));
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
            .paint(&values.names, cells, &mut lock(&fonts))
            .map_err(|problem| match label.list {
                Some(_) => format!("Row {}: {problem}", row + 1),
                None => problem,
            })?;
        pictures.insert(row, tspl::picture(&label, &bitmap, &settings));
    }

    let mut job = tspl::job_start(&label, &settings);
    for wanted in &labels {
        tspl::add_label(&mut job, &pictures[&wanted.row], wanted.copies);
    }
    printer::send(&printer, &job)?;

    // Without a list, the one row of the label says nothing.
    let rows = match label.list {
        Some(_) => log::row_ranges(labels.iter().map(|wanted| wanted.row)),
        None => String::new(),
    };
    Ok(log::add(&printer, path.as_deref().unwrap_or(""), total, &rows).err())
}

#[tauri::command]
pub async fn printer_settings(printer: String) -> Result<PrinterSettings, String> {
    settings::read(&printer)
}

#[tauri::command]
pub async fn save_printer_settings(
    printer: String,
    settings: PrinterSettings,
) -> Result<(), String> {
    settings::write(&printer, &settings)
}

#[tauri::command]
pub async fn printer_state(printer: String) -> Option<PrinterState> {
    printer::state(&printer)
}

#[tauri::command]
pub async fn last_printed() -> Result<Vec<Printed>, String> {
    log::last()
}

#[tauri::command]
pub async fn printer_names() -> Result<Vec<String>, String> {
    printer::names()
}

#[tauri::command]
pub async fn font_names(fonts: Fonts<'_>) -> Result<Vec<String>, String> {
    Ok(text::font_names(&lock(&fonts)))
}

#[tauri::command]
pub async fn newer_release() -> Option<String> {
    update::newer_release()
}

#[tauri::command]
pub async fn open_release_page() -> Result<(), String> {
    update::open_page()
}

/// The day of a date such as "2026-12-25".
fn day_of(today: &str) -> Result<Day, String> {
    parse_day(today).ok_or_else(|| format!("{today} is not a date."))
}

fn folder_of(path: &str) -> &Path {
    Path::new(path).parent().unwrap_or(Path::new(""))
}

fn lock<'a>(fonts: &'a Fonts) -> MutexGuard<'a, FontSystem> {
    // A crash while drawing does not harm the fonts, so later drawings go on.
    fonts.lock().unwrap_or_else(PoisonError::into_inner)
}
