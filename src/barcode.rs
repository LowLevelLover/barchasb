//! Code 128 and QR drawing, and what the other barcodes (in `ean`, `codes` and
//! `databar`) share with them.

use std::fmt::Display;
use std::ops::Range;

use cosmic_text::FontSystem;
use rxing::common::BitMatrix;
use rxing::{BarcodeFormat, EncodeHints, MultiFormatWriter, Writer};

use crate::bitmap::{Bitmap, dots_to_mm, mm_to_dots};
use crate::label::{
    Align, Area, Background, Code128, DEFAULT_VALUE_SIZE_PT, Qr, Text, ValuePlace, ValueText,
    VerticalAlign, Wrap,
};
use crate::text::{Shrunk, draw_text};

/// Scanners cannot read thinner bars or smaller squares reliably.
pub(crate) const SMALLEST_MODULE_DOTS: i32 = 2;
/// The height of a line with a value of the usual size.
pub(crate) const VALUE_HEIGHT_MM: f32 = 4.0;
/// Lower bars cannot be scanned.
const LOWEST_BARS_MM: f32 = 3.0;
/// The thickness of the black bar above and below an ITF-14.
const ITF_FRAME_MODULES: i32 = 2;

pub fn draw_code128(
    bitmap: &mut Bitmap,
    barcode: &Code128,
    fonts: &mut FontSystem,
) -> Result<Option<Shrunk>, String> {
    let data = &barcode.data;
    if data.is_empty() {
        return Err("has no data.".to_string());
    }
    if !data.is_ascii() {
        return Err("has characters that Code 128 cannot hold. \
                    Use only English letters, digits and signs, or a QR code."
            .to_string());
    }

    let area = &barcode.area;
    let format = BarcodeFormat::CODE_128;
    draw_bars_and_value(bitmap, area, format, data, data, &barcode.value, fonts)
}

/// Draws bars from left to right, with the value above or below them. `data` is
/// what the bars hold, `shown` what is written. Says when the value had to be
/// made smaller.
pub(crate) fn draw_bars_and_value(
    bitmap: &mut Bitmap,
    area: &Area,
    format: BarcodeFormat,
    data: &str,
    shown: &str,
    value: &ValueText,
    fonts: &mut FontSystem,
) -> Result<Option<Shrunk>, String> {
    // 20 = 10 white modules on each side, as the standards ask.
    let hints = EncodeHints {
        Margin: Some("20".to_string()),
        ..EncodeHints::default()
    };
    let bars = encode(data, format, &hints)?;

    let module_width = bitmap.width as i32 / bars.width() as i32;
    if module_width < SMALLEST_MODULE_DOTS {
        return Err("is too wide for its box. Make the box wider.".to_string());
    }

    // Only an ITF-14 has a black bar above and one below its bars.
    let frame_height = if format == BarcodeFormat::ITF {
        ITF_FRAME_MODULES * module_width
    } else {
        0
    };
    check_bar_height(area, value_height_mm(value) + dots_to_mm(2 * frame_height))?;
    let room = room_for_bars(bitmap, value);
    let bar_height = room.end - room.start - 2 * frame_height;
    let frame_top = room.start;

    // The black bars are as wide as the code with its white borders.
    let code_width = bars.width() as i32 * module_width;
    let left = (bitmap.width as i32 - code_width) / 2;
    bitmap.fill_black(left, frame_top, code_width, frame_height);
    let bars_top = frame_top + frame_height;
    bitmap.fill_black(left, bars_top + bar_height, code_width, frame_height);
    // The matrix is one module high, so that module is as high as all the bars.
    draw_modules(bitmap, &bars, module_width, bar_height, bars_top);

    write_value(bitmap, shown, value, fonts)
}

/// The height of the value, 0 when it is not shown.
pub(crate) fn value_height_mm(value: &ValueText) -> f32 {
    if value.show_text {
        VALUE_HEIGHT_MM * value.value_size_pt / DEFAULT_VALUE_SIZE_PT
    } else {
        0.0
    }
}

/// The rows of dots that the value leaves for the bars.
pub(crate) fn room_for_bars(bitmap: &Bitmap, value: &ValueText) -> Range<i32> {
    let value_height = mm_to_dots(value_height_mm(value));
    let height = bitmap.height as i32;
    match value.value_place {
        ValuePlace::Below => 0..height - value_height,
        ValuePlace::Above => value_height..height,
    }
}

/// Writes the value above or below the bars, if it is shown. Says when it had to
/// be made smaller.
pub(crate) fn write_value(
    bitmap: &mut Bitmap,
    shown: &str,
    value: &ValueText,
    fonts: &mut FontSystem,
) -> Result<Option<Shrunk>, String> {
    if !value.show_text {
        return Ok(None);
    }
    let width = bitmap.width as i32;
    let height = mm_to_dots(value_height_mm(value));
    let top = match value.value_place {
        ValuePlace::Below => bitmap.height as i32 - height,
        ValuePlace::Above => 0,
    };
    let font = &value.value_font;
    let size_pt = value.value_size_pt;
    let (line, shrunk) = draw_value(shown, width, height, font, size_pt, fonts)?;
    bitmap.add(&line, 0, top);
    Ok(shrunk)
}

/// The bars must stay high enough beside what else is in the box, such as the
/// value. Counted in millimetres: rounded to dots, a bar a little too low would
/// pass.
pub(crate) fn check_bar_height(area: &Area, other_mm: f32) -> Result<(), String> {
    let (_, height_mm) = area.content_size_mm();
    if height_mm - other_mm < LOWEST_BARS_MM {
        return Err("is too low to scan. Make the box higher.".to_string());
    }
    Ok(())
}

/// Writes a value in the middle of a bitmap of its own, to be added to bars.
pub(crate) fn draw_value(
    data: &str,
    width: i32,
    height: i32,
    font: &str,
    size_pt: f32,
    fonts: &mut FontSystem,
) -> Result<(Bitmap, Option<Shrunk>), String> {
    let value = Text {
        // `draw_text` fills the whole bitmap and does not use the area.
        area: Area::default(),
        // A line break or tab in the data must not break the value into lines.
        text: data.replace(|c: char| c.is_ascii_control(), " "),
        font: font.to_string(),
        size_pt,
        weight: 400,
        italic: false,
        underline: false,
        align: Some(Align::Center),
        vertical_align: VerticalAlign::Middle,
        line_spacing: 1.0,
        wrap: Wrap::Words,
        background: Background::None,
    };
    let mut bitmap = Bitmap::new(width as usize, height as usize);
    let shrunk = draw_text(&mut bitmap, &value, fonts)?;
    Ok((bitmap, shrunk))
}

pub fn draw_qr(bitmap: &mut Bitmap, qr: &Qr) -> Result<(), String> {
    let data = &qr.data;
    if data.is_empty() {
        return Err("has no data.".to_string());
    }

    let hints = EncodeHints {
        ErrorCorrection: Some("M".to_string()),
        CharacterSet: character_set(data),
        ..EncodeHints::default()
    };
    let squares = encode(data, BarcodeFormat::QR_CODE, &hints)?;
    // The matrix of a QR code has its white border already.
    draw_squares(bitmap, &squares, 0)
}

/// Plain English text needs no header, which some scanners type out. Other text does.
pub(crate) fn character_set(data: &str) -> Option<String> {
    (!data.is_ascii()).then(|| "UTF-8".to_string())
}

/// Draws a matrix with square modules, as big as fits, in the middle of the
/// bitmap. `white` is the border, in modules, that the matrix does not have
/// itself.
pub(crate) fn draw_squares(
    bitmap: &mut Bitmap,
    matrix: &BitMatrix,
    white: i32,
) -> Result<(), String> {
    let width = bitmap.width as i32;
    let height = bitmap.height as i32;
    let columns = matrix.width() as i32 + 2 * white;
    let rows = matrix.height() as i32 + 2 * white;
    let module = (width / columns).min(height / rows);
    if module < SMALLEST_MODULE_DOTS {
        return Err("is too big for its box. Make the box bigger.".to_string());
    }
    let top = (height - matrix.height() as i32 * module) / 2;
    draw_modules(bitmap, matrix, module, module, top);
    Ok(())
}

/// The smallest black and white matrix for the data, with its white border.
pub(crate) fn encode(
    data: &str,
    format: BarcodeFormat,
    hints: &EncodeHints,
) -> Result<BitMatrix, String> {
    // A width and height of 0 ask for the smallest matrix.
    MultiFormatWriter
        .encode_with_hints(data, &format, 0, 0, hints)
        .map_err(not_made)
}

/// The message of a library that could not make a code.
pub(crate) fn not_made(error: impl Display) -> String {
    format!("could not be made. It may have too much data. ({error})")
}

/// Draws a barcode matrix, each module as a block of dots. It is centred from
/// left to right and starts `top` dots from the top.
fn draw_modules(
    bitmap: &mut Bitmap,
    matrix: &BitMatrix,
    module_width: i32,
    module_height: i32,
    top: i32,
) {
    let width = matrix.width() as i32 * module_width;
    let left = (bitmap.width as i32 - width) / 2;

    for row in 0..matrix.height() {
        for column in 0..matrix.width() {
            if matrix.get(column, row) {
                bitmap.fill_black(
                    left + column as i32 * module_width,
                    top + row as i32 * module_height,
                    module_width,
                    module_height,
                );
            }
        }
    }
}
