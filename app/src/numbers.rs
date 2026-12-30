//! Numbers as the fields of the window show and read them.

use barchasb::numbers::to_normal_digits;

use crate::texts::texts;

/// The number as a field shows it, with at most 2 decimals.
pub fn show_number(number: f64) -> String {
    let rounded = (number * 100.0).round() / 100.0;
    // Zero is never "-0".
    (texts().number)(&if rounded == 0.0 { 0.0 } else { rounded })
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
