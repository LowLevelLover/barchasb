//! The unit in which the window shows and reads lengths. Files and the core
//! always stay in millimetres.

use crate::numbers::round_decimals;
use crate::remembered;
use crate::texts::texts;

pub const MM_PER_INCH: f64 = 25.4;
const KEY: &str = "unit";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Unit {
    #[default]
    Mm,
    Inch,
}

impl Unit {
    pub fn from_code(code: &str) -> Unit {
        if code == "in" { Unit::Inch } else { Unit::Mm }
    }

    pub fn code(self) -> &'static str {
        match self {
            Unit::Mm => "mm",
            Unit::Inch => "in",
        }
    }
}

/// Reads the remembered unit (`"unit"`), defaulting to `Unit::Mm`.
pub fn load() -> Unit {
    remembered::get(KEY).map_or(Unit::Mm, |code| Unit::from_code(&code))
}

/// Persists `unit` under `"unit"`.
pub fn remember(unit: Unit) {
    remembered::set(KEY, unit.code());
}

/// The numeric value in `unit`, rounded to 2 decimals (`mm`) or 3 (`in`).
pub fn value(mm: f32, unit: Unit) -> f64 {
    match unit {
        Unit::Mm => round_decimals(f64::from(mm), 2),
        Unit::Inch => round_decimals(f64::from(mm) / MM_PER_INCH, 3),
    }
}

/// Formats `mm` in `unit` using the digits of the current language.
pub fn shown(mm: f32, unit: Unit) -> String {
    (texts().number)(&value(mm, unit))
}

/// Converts a value typed in `unit` back to millimetres.
pub fn to_mm(value: f64, unit: Unit) -> f32 {
    match unit {
        Unit::Mm => value as f32,
        Unit::Inch => (value * MM_PER_INCH) as f32,
    }
}
