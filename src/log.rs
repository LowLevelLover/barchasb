//! The log of what was printed: one line for each print.

use std::collections::BTreeSet;
use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::disk::{own_folder, read_if_there};

/// How many prints `last` gives at most.
const MOST_SHOWN: usize = 100;

/// One print. The fields stand in this order in a line of the file.
#[derive(Debug, Serialize, Deserialize)]
pub struct Printed {
    /// On the clock of the computer, as "2026-12-28 16:46:05".
    pub time: String,
    pub printer: String,
    /// The full path of the label file. Empty for a label that is not saved.
    pub label: String,
    /// How many labels were printed.
    pub labels: u64,
    /// The rows of the list, as "1-5, 8". Empty without a list.
    pub rows: String,
}

/// Adds a print that was just sent.
pub fn add(printer: &str, label: &str, labels: u64, rows: &str) -> Result<(), String> {
    let printed = Printed {
        time: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        printer: printer.to_string(),
        label: label.to_string(),
        labels,
        rows: rows.to_string(),
    };
    let file = log_file()?;
    append(&file, &printed).map_err(|error| format!("Could not save {}: {error}", file.display()))
}

/// The last 100 prints, the newest first.
pub fn last() -> Result<Vec<Printed>, String> {
    let content = read_if_there(&log_file()?)?.unwrap_or_default();
    let lines = String::from_utf8_lossy(&content);
    // Each line by itself: one that was cut off, for example by a full disk,
    // must not hide the ones after it.
    Ok(lines
        .lines()
        .rev()
        .filter_map(read_line)
        .take(MOST_SHOWN)
        .collect())
}

/// Not set for a line that is not a print.
fn read_line(line: &str) -> Option<Printed> {
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .from_reader(line.as_bytes());
    reader.deserialize().next()?.ok()
}

/// Rows, counted from 0, as the user writes them: "1-5, 8".
pub fn row_ranges(rows: impl IntoIterator<Item = usize>) -> String {
    // Counted from 1, sorted, and each row once.
    let rows: BTreeSet<usize> = rows.into_iter().map(|row| row + 1).collect();
    // The first and the last row of each run of neighbours.
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    for row in rows {
        match ranges.last_mut() {
            Some((_, last)) if *last + 1 == row => *last = row,
            _ => ranges.push((row, row)),
        }
    }
    let texts: Vec<String> = ranges
        .into_iter()
        .map(|(first, last)| {
            if first == last {
                first.to_string()
            } else {
                format!("{first}-{last}")
            }
        })
        .collect();
    texts.join(", ")
}

fn log_file() -> Result<PathBuf, String> {
    Ok(own_folder(dirs::data_dir())?.join("log.csv"))
}

/// Writes one line at the end of the file, and makes the file and its folder if
/// they are not there.
fn append(file: &Path, printed: &Printed) -> std::io::Result<()> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    let end = OpenOptions::new().create(true).append(true).open(file)?;
    let mut writer = csv::WriterBuilder::new()
        .has_headers(false)
        .from_writer(end);
    writer.serialize(printed)?;
    writer.flush()
}
