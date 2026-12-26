//! Draws the barcodes of the other kinds: those of shop products besides
//! EAN-13, and those of cartons and stock.

use cosmic_text::FontSystem;
use rxing::BarcodeFormat;

use crate::barcode::draw_bars_and_value;
use crate::bitmap::Bitmap;
use crate::ean::{EAN_8, EAN_13, UPC_A, UPC_E, draw_shop_code, full_gtin, full_upc_e, isbn_digits};
use crate::label::{Barcode, Kind};
use crate::text::Shrunk;

pub fn draw_barcode(
    bitmap: &mut Bitmap,
    barcode: &Barcode,
    fonts: &mut FontSystem,
) -> Result<Option<Shrunk>, String> {
    let data = barcode.data.as_str();
    if data.is_empty() {
        return Err("has no data.".to_string());
    }
    let area = &barcode.area;
    let value = &barcode.value;

    match barcode.kind {
        Kind::UpcA => {
            let digits = full_gtin(data, 12)?;
            draw_shop_code(bitmap, area, &UPC_A, &digits, None, value, fonts)
        }
        Kind::UpcE => {
            let digits = full_upc_e(data)?;
            draw_shop_code(bitmap, area, &UPC_E, &digits, None, value, fonts)
        }
        Kind::Ean8 => {
            let digits = full_gtin(data, 8)?;
            draw_shop_code(bitmap, area, &EAN_8, &digits, None, value, fonts)
        }
        Kind::Isbn => {
            let digits = isbn_digits(data)?;
            let title = format!("ISBN {data}");
            draw_shop_code(bitmap, area, &EAN_13, &digits, Some(&title), value, fonts)
        }
        Kind::Itf14 => {
            let digits = full_gtin(data, 14)?;
            let format = BarcodeFormat::ITF;
            draw_bars_and_value(bitmap, area, format, &digits, &digits, value, fonts)
        }
        Kind::Code39 => {
            let fits = data.chars().all(
                |c| matches!(c, 'A'..='Z' | '0'..='9' | ' ' | '-' | '.' | '$' | '/' | '+' | '%'),
            );
            check_characters(fits, "Code 39")?;
            let format = BarcodeFormat::CODE_39;
            draw_bars_and_value(bitmap, area, format, data, data, value, fonts)
        }
        Kind::Code93 => {
            check_characters(data.is_ascii(), "Code 93")?;
            let format = BarcodeFormat::CODE_93;
            draw_bars_and_value(bitmap, area, format, data, data, value, fonts)
        }
        Kind::Codabar => {
            let bars = full_codabar(data)?;
            let format = BarcodeFormat::CODABAR;
            draw_bars_and_value(bitmap, area, format, &bars, data, value, fonts)
        }
    }
}

/// Says which code cannot hold the data.
fn check_characters(fits: bool, code: &str) -> Result<(), String> {
    if !fits {
        return Err(format!("has characters that {code} cannot hold."));
    }
    Ok(())
}

/// The data with a start and a stop letter, A to D. Without both of them, A is
/// added at both ends.
fn full_codabar(data: &str) -> Result<String, String> {
    let is_end = |c: char| matches!(c, 'A'..='D');
    let between = data
        .strip_prefix(is_end)
        .and_then(|rest| rest.strip_suffix(is_end));
    let middle = between.unwrap_or(data);
    let fits = middle
        .chars()
        .all(|c| matches!(c, '0'..='9' | '-' | '$' | ':' | '/' | '.' | '+'));
    check_characters(fits, "Codabar")?;
    if middle.is_empty() {
        return Err("has no data.".to_string());
    }
    Ok(match between {
        Some(_) => data.to_string(),
        None => format!("A{data}A"),
    })
}
