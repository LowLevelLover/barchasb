//! Draws the barcodes of the other kinds: those of shop products besides
//! EAN-13, those of cartons and stock, the 2D codes and those of GS1.

use cosmic_text::FontSystem;
use datamatrix::{DataMatrix, Segment, SymbolList};
use rxing::common::BitMatrix;
use rxing::{BarcodeFormat, EncodeHints};

use crate::barcode::{character_set, draw_bars_and_value, draw_squares, encode, not_made};
use crate::bitmap::Bitmap;
use crate::databar::draw_databar;
use crate::ean::{EAN_8, EAN_13, UPC_A, UPC_E, draw_shop_code, full_gtin, full_upc_e, isbn_digits};
use crate::gs1::element_string;
use crate::label::{Barcode, Kind};
use crate::text::Shrunk;

/// The most digits that the biggest Aztec holds. rxing needs many seconds to
/// refuse longer data.
const MOST_AZTEC_BYTES: usize = 3832;
/// The most characters of a GS1-128, without the brackets.
const MOST_GS1_128_CHARACTERS: usize = 48;
/// The number that says in a Data Matrix that the text is UTF-8.
const UTF_8_ECI: u32 = 26;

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
        Kind::DataMatrix => {
            let text = Segment::Data(data.as_bytes());
            let parts = if data.is_ascii() {
                vec![text]
            } else {
                vec![Segment::Eci(UTF_8_ECI), text]
            };
            draw_squares(bitmap, &data_matrix(&parts)?, 1)?;
            Ok(None)
        }
        Kind::Pdf417 => draw_rxing_squares(bitmap, data, BarcodeFormat::PDF_417, 2),
        Kind::Aztec => {
            if data.len() > MOST_AZTEC_BYTES {
                return Err(not_made(format!("more than {MOST_AZTEC_BYTES} bytes")));
            }
            draw_rxing_squares(bitmap, data, BarcodeFormat::AZTEC, 1)
        }
        Kind::Gs1_128 => {
            let elements = element_string(data)?;
            if elements.len() > MOST_GS1_128_CHARACTERS {
                return Err(format!(
                    "holds at most {MOST_GS1_128_CHARACTERS} characters."
                ));
            }
            // FNC1, which rxing takes as \u{f1}, marks GS1 data and ends a field.
            let bars = format!("\u{f1}{}", elements.replace('\u{1d}', "\u{f1}"));
            let format = BarcodeFormat::CODE_128;
            draw_bars_and_value(bitmap, area, format, &bars, data, value, fonts)
        }
        Kind::Gs1DataMatrix => {
            let elements = element_string(data)?;
            // FNC1 marks GS1 data and ends a field.
            let parts: Vec<Segment> = elements
                .split('\u{1d}')
                .flat_map(|part| [Segment::Fnc1, Segment::Data(part.as_bytes())])
                .collect();
            draw_squares(bitmap, &data_matrix(&parts)?, 1)?;
            Ok(None)
        }
        Kind::DatabarOmni
        | Kind::DatabarStacked
        | Kind::DatabarStackedOmni
        | Kind::DatabarLimited
        | Kind::DatabarExpanded
        | Kind::DatabarExpandedStacked => draw_databar(bitmap, barcode, fonts),
    }
}

/// Draws a 2D code that rxing makes, with `white` modules of border.
fn draw_rxing_squares(
    bitmap: &mut Bitmap,
    data: &str,
    format: BarcodeFormat,
    white: i32,
) -> Result<Option<Shrunk>, String> {
    let hints = EncodeHints {
        Margin: Some("0".to_string()),
        CharacterSet: character_set(data),
        ..EncodeHints::default()
    };
    let squares = encode(data, format, &hints)?;
    draw_squares(bitmap, &squares, white)?;
    Ok(None)
}

/// The squares of a Data Matrix. Those of rxing cannot always be read, so
/// another library makes them.
fn data_matrix(parts: &[Segment]) -> Result<BitMatrix, String> {
    let code = DataMatrix::encode_segments(parts, SymbolList::default().enforce_square())
        .map_err(not_made)?;
    let squares = code.bitmap();
    let mut matrix =
        BitMatrix::new(squares.width() as u32, squares.height() as u32).map_err(not_made)?;
    for (x, y) in squares.pixels() {
        matrix.set(x as u32, y as u32);
    }
    Ok(matrix)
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
