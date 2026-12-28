//! The settings of each printer: how dark and fast it prints, and a small shift.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::disk::{own_folder, read_if_there, write_safely};

/// The file in the settings folder of Barchasb, with the settings by printer name.
const FILE: &str = "printers.json";

#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct PrinterSettings {
    /// From 0 to 15. Not set: the printer keeps its own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub darkness: Option<u8>,
    /// Inches per second, from 1 to 14. Not set: the printer keeps its own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speed: Option<f32>,
    /// How far the print is moved on the roll, to the right and down: -10 to 10.
    pub shift_x_mm: f32,
    pub shift_y_mm: f32,
}

impl PrinterSettings {
    fn check(&self) -> Result<(), String> {
        if self.darkness.is_some_and(|darkness| darkness > 15) {
            return Err("The darkness must be from 0 to 15.".to_string());
        }
        if self
            .speed
            .is_some_and(|speed| !(1.0..=14.0).contains(&speed))
        {
            return Err("The speed must be from 1 to 14 inches per second.".to_string());
        }
        let shifts = [self.shift_x_mm, self.shift_y_mm];
        if shifts.iter().any(|shift| !(-10.0..=10.0).contains(shift)) {
            return Err("The shift must be from -10 to 10 mm.".to_string());
        }
        Ok(())
    }
}

/// The settings of a printer. A printer without settings gets the default ones.
pub fn read(printer: &str) -> Result<PrinterSettings, String> {
    let file = own_folder(dirs::config_dir())?.join(FILE);
    let mut all = read_all(&file)?;
    Ok(all.remove(printer).unwrap_or_default())
}

/// Saves the settings of a printer and keeps those of the other printers.
pub fn write(printer: &str, settings: &PrinterSettings) -> Result<(), String> {
    settings.check()?;
    let folder = own_folder(dirs::config_dir())?;
    let file = folder.join(FILE);
    // A broken file is an error here, so it is never written over.
    let mut all = read_all(&file)?;
    all.insert(printer.to_string(), settings.clone());
    serde_json::to_vec_pretty(&all)
        .map_err(std::io::Error::from)
        .and_then(|json| {
            fs::create_dir_all(&folder)?;
            write_safely(&file, &json)
        })
        .map_err(|error| format!("Could not save {}: {error}", file.display()))
}

/// The settings of all printers in the file. They are all checked.
fn read_all(file: &Path) -> Result<BTreeMap<String, PrinterSettings>, String> {
    let Some(json) = read_if_there(file)? else {
        return Ok(BTreeMap::new());
    };
    let not_valid = |error: String| {
        format!(
            "The printer settings in {} are not valid: {error}",
            file.display()
        )
    };
    let all: BTreeMap<String, PrinterSettings> =
        serde_json::from_slice(&json).map_err(|error| not_valid(error.to_string()))?;
    for settings in all.values() {
        settings.check().map_err(not_valid)?;
    }
    Ok(all)
}
