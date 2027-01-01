//! Numbers as the fields of the window show and read them.

use barchasb::numbers::to_normal_digits;

use crate::texts::texts;

/// Rounds to `decimals` places, normalising `-0.0` to `0.0`.
pub fn round_decimals(number: f64, decimals: u32) -> f64 {
    let factor = 10_f64.powi(decimals as i32);
    let rounded = (number * factor).round() / factor;
    if rounded == 0.0 { 0.0 } else { rounded }
}

/// The number as a field shows it, with at most 2 decimals.
pub fn show_number(number: f64) -> String {
    (texts().number)(&round_decimals(number, 2))
}

/// Reads "2.5", "2,5" or "۲٫۵". Not set if the text is no number.
pub fn parse_number(text: &str) -> Option<f64> {
    let digits = to_normal_digits(text.trim());
    let latin = digits.replacen([',', '٫'], ".", 1);
    // `parse` would also take "1e5", "+5" and "inf".
    let unsigned = latin.strip_prefix('-').unwrap_or(&latin);
    if !unsigned.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return None;
    }
    latin.parse().ok()
}
