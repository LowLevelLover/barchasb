//! EAN-13 drawing, and the other barcodes of shop products that look like it:
//! UPC-A, UPC-E, EAN-8 and ISBN. The guard bars at the start, middle and end
//! reach lower than the others, with the digits between them.

use std::ops::Range;

use cosmic_text::FontSystem;
use rxing::{BarcodeFormat, EncodeHints};

use crate::barcode::{SMALLEST_MODULE_DOTS, VALUE_HEIGHT_MM, check_bar_height, draw_value, encode};
use crate::bitmap::{Bitmap, DOTS_PER_INCH, dots_to_mm, mm_to_dots};
use crate::label::{Area, DEFAULT_VALUE_SIZE_PT, Ean13, ValueText};
use crate::text::Shrunk;

/// The parts of a barcode of the EAN family, counted in modules.
pub(crate) struct Layout {
    format: BarcodeFormat,
    /// How wide all bars are together.
    modules: i32,
    /// The white border that the standard asks for on each side.
    white_left: i32,
    white_right: i32,
    /// The guard bars, which reach lower than the others.
    guards: &'static [Range<i32>],
    /// The groups of digits: which ones, where they start from the first bar
    /// and how wide their place is.
    digits: &'static [(Range<usize>, i32, i32)],
}

pub(crate) const EAN_13: Layout = Layout {
    format: BarcodeFormat::EAN_13,
    modules: 95,
    white_left: 11,
    white_right: 7,
    guards: &[0..3, 45..50, 92..95],
    digits: &[(0..1, -10, 8), (1..7, 3, 42), (7..13, 50, 42)],
};

pub(crate) const EAN_8: Layout = Layout {
    format: BarcodeFormat::EAN_8,
    modules: 67,
    white_left: 7,
    white_right: 7,
    guards: &[0..3, 31..36, 64..67],
    digits: &[(0..4, 3, 28), (4..8, 36, 28)],
};

pub(crate) const UPC_A: Layout = Layout {
    format: BarcodeFormat::UPC_A,
    modules: 95,
    white_left: 9,
    white_right: 9,
    // The bars of the first and the last digit are long too.
    guards: &[0..10, 45..50, 85..95],
    digits: &[
        (0..1, -9, 7),
        (1..6, 10, 35),
        (6..11, 50, 35),
        (11..12, 97, 7),
    ],
};

pub(crate) const UPC_E: Layout = Layout {
    format: BarcodeFormat::UPC_E,
    modules: 51,
    white_left: 9,
    white_right: 7,
    guards: &[0..3, 45..51],
    digits: &[(0..1, -9, 7), (1..7, 3, 42), (7..8, 51, 7)],
};

/// How much lower than the others the guard bars reach.
const GUARD_EXTRA_MODULES: i32 = 5;
/// The room under the bars that holds the digits.
const DIGITS_HEIGHT_MODULES: i32 = 10;
/// How far under the bars the middle of the digits is.
const DIGITS_MIDDLE_MODULES: i32 = 6;
/// The font size of the digits.
const DIGIT_SIZE_MODULES: i32 = 11;

/// Where a code stands in the bitmap, in dots.
struct Place {
    /// Where the first bar starts.
    left: i32,
    /// Where the bars start at the top.
    top: i32,
    module_width: i32,
    bar_height: i32,
}

pub fn draw_ean13(
    bitmap: &mut Bitmap,
    barcode: &Ean13,
    fonts: &mut FontSystem,
) -> Result<Option<Shrunk>, String> {
    let digits = full_gtin(&barcode.data, 13)?;
    let area = &barcode.area;
    draw_shop_code(bitmap, area, &EAN_13, &digits, None, &barcode.value, fonts)
}

/// Draws a barcode of the EAN family. `title` stands in a line above the bars.
/// Says when it had to be made smaller; the digits always follow the bars.
pub(crate) fn draw_shop_code(
    bitmap: &mut Bitmap,
    area: &Area,
    layout: &Layout,
    digits: &str,
    title: Option<&str>,
    value: &ValueText,
    fonts: &mut FontSystem,
) -> Result<Option<Shrunk>, String> {
    let all_modules = layout.white_left + layout.modules + layout.white_right;
    let module_width = bitmap.width as i32 / all_modules;
    if module_width < SMALLEST_MODULE_DOTS {
        return Err("is too wide for its box. Make the box wider.".to_string());
    }
    // With the digits there is room under the bars for them, and the guard
    // bars reach into it.
    let (digits_height, guard_extra) = if value.show_text {
        (
            DIGITS_HEIGHT_MODULES * module_width,
            GUARD_EXTRA_MODULES * module_width,
        )
    } else {
        (0, 0)
    };
    // The title is hidden together with the digits.
    let title = title.filter(|_| value.show_text);
    let title_mm = if title.is_some() {
        VALUE_HEIGHT_MM
    } else {
        0.0
    };
    check_bar_height(area, title_mm + dots_to_mm(digits_height))?;
    let title_height = mm_to_dots(title_mm);

    // The white borders and the bars are centred.
    let border = (bitmap.width as i32 - all_modules * module_width) / 2;
    let place = Place {
        left: border + layout.white_left * module_width,
        top: title_height,
        module_width,
        bar_height: bitmap.height as i32 - title_height - digits_height,
    };

    let mut shrunk = None;
    if let Some(title) = title {
        let width = bitmap.width as i32;
        let font = &value.value_font;
        let size_pt = DEFAULT_VALUE_SIZE_PT;
        let (line, title_shrunk) = draw_value(title, width, title_height, font, size_pt, fonts)?;
        bitmap.add(&line, 0, 0);
        shrunk = title_shrunk;
    }
    draw_bars(bitmap, layout, digits, &place, guard_extra)?;
    if value.show_text {
        draw_digits(bitmap, layout, digits, &place, &value.value_font, fonts)?;
    }
    Ok(shrunk)
}

/// Draws the bars. The guard bars are `guard_extra` dots longer.
fn draw_bars(
    bitmap: &mut Bitmap,
    layout: &Layout,
    digits: &str,
    place: &Place,
    guard_extra: i32,
) -> Result<(), String> {
    let hints = EncodeHints {
        // The white borders are not always equal, so they are not asked for
        // here.
        Margin: Some("0".to_string()),
        ..EncodeHints::default()
    };
    let bars = encode(digits, layout.format, &hints)?;

    for module in 0..layout.modules {
        if bars.get(module as u32, 0) {
            let is_guard = layout.guards.iter().any(|guard| guard.contains(&module));
            let height = if is_guard {
                place.bar_height + guard_extra
            } else {
                place.bar_height
            };
            let left = place.left + module * place.module_width;
            bitmap.fill_black(left, place.top, place.module_width, height);
        }
    }
    Ok(())
}

/// Writes the groups of digits under and beside the bars.
fn draw_digits(
    bitmap: &mut Bitmap,
    layout: &Layout,
    digits: &str,
    place: &Place,
    font: &str,
    fonts: &mut FontSystem,
) -> Result<(), String> {
    let module_width = place.module_width;
    let size_pt = (DIGIT_SIZE_MODULES * module_width) as f32 * 72.0 / DOTS_PER_INCH;
    // The box of the digits is higher than they are, so part of it lies over
    // the bars. That is fine: white dots cover nothing.
    let height = 2 * DIGIT_SIZE_MODULES * module_width;
    let middle = place.top + place.bar_height + DIGITS_MIDDLE_MODULES * module_width;
    let top = middle - height / 2;

    for (group, start, modules) in layout.digits {
        let width = modules * module_width;
        let digits = &digits[group.clone()];
        let (text, _) = draw_value(digits, width, height, font, size_pt, fonts)?;
        bitmap.add(&text, place.left + start * module_width, top);
    }
    Ok(())
}

/// A value from a list must have all digits. Excel drops a 0 in front, and
/// adding a last digit to the rest would give a wrong barcode.
pub fn check_all_digits(data: &str, wanted: usize) -> Result<(), String> {
    if only_digits(data) && data.len() < wanted {
        return Err(format!(
            "needs {wanted} digits, but the list gives {found}. \
             Excel drops a 0 in front: store the column as text.",
            found = data.len()
        ));
    }
    if !only_digits(data) || data.len() > wanted {
        return Err(format!("needs {wanted} digits."));
    }
    Ok(())
}

/// All digits of a code with `length` digits. The last one is a check digit: it
/// is added when it is missing, else checked.
pub(crate) fn full_gtin(data: &str, length: usize) -> Result<String, String> {
    let short = length - 1;
    if !(short..=length).contains(&data.len()) || !only_digits(data) {
        return Err(format!("needs {short} or {length} digits."));
    }
    with_check_digit(data, short, gtin_check_digit(&data[..short]))
}

/// The 8 digits of a UPC-E: 0 or 1, six digits and the check digit.
pub(crate) fn full_upc_e(data: &str) -> Result<String, String> {
    if !(7..=8).contains(&data.len()) || !only_digits(data) {
        return Err("needs 7 or 8 digits.".to_string());
    }
    if !data.starts_with(['0', '1']) {
        return Err("must start with 0 or 1.".to_string());
    }
    // The check digit is the one of the long form, a UPC-A without its last
    // digit. A UPC-E leaves out zeros of it, and its seventh digit says where.
    let (start, last) = (&data[..6], &data[6..7]);
    let long = match last {
        "0" | "1" | "2" => format!("{}{last}0000{}", &start[..3], &start[3..]),
        "3" => format!("{}00000{}", &start[..4], &start[4..]),
        "4" => format!("{}00000{}", &start[..5], &start[5..]),
        _ => format!("{start}0000{last}"),
    };
    with_check_digit(data, 7, gtin_check_digit(&long))
}

/// The 13 digits of the EAN-13 for an ISBN, which has 10 signs or 13 digits.
pub(crate) fn isbn_digits(data: &str) -> Result<String, String> {
    let signs = data.replace(['-', ' '], "").replace('x', "X");
    if signs.len() == 13
        && only_digits(&signs)
        && (signs.starts_with("978") || signs.starts_with("979"))
    {
        return full_gtin(&signs, 13);
    }
    // `split_at_checked` never cuts a Persian letter in two.
    if let Some((first, last)) = signs.split_at_checked(9)
        && only_digits(first)
        && matches!(last.as_bytes(), [b'0'..=b'9' | b'X'])
    {
        // From the left, the digits count 10, 9 and so on down to 2 times.
        let sum: u32 = first
            .bytes()
            .zip((2..=10).rev())
            .map(|(byte, times)| u32::from(byte - b'0') * times)
            .sum();
        let check = match (11 - sum % 11) % 11 {
            10 => 'X',
            digit => char::from(b'0' + digit as u8),
        };
        with_check_digit(&signs, 9, check)?;
        // As an EAN-13 it starts with 978 and gets a new check digit.
        return full_gtin(&format!("978{first}"), 13);
    }
    Err("is not an ISBN. It has 10 digits, or 13 that start with 978 or 979.".to_string())
}

fn only_digits(data: &str) -> bool {
    data.bytes().all(|byte| byte.is_ascii_digit())
}

/// The check digit of the barcodes of shop products. From the right, the digits
/// before it count three times and once in turn, and it brings the sum to a
/// multiple of 10.
fn gtin_check_digit(digits: &str) -> char {
    let sum: u32 = digits
        .bytes()
        .rev()
        .enumerate()
        .map(|(index, byte)| u32::from(byte - b'0') * if index % 2 == 0 { 3 } else { 1 })
        .sum();
    char::from(b'0' + ((10 - sum % 10) % 10) as u8)
}

/// The first `length` signs of `data` with the check digit. When `data` already
/// has one after them, it must be this one.
fn with_check_digit(data: &str, length: usize, check: char) -> Result<String, String> {
    if data.len() > length && !data.ends_with(check) {
        return Err(format!("has a wrong last digit. It should be {check}."));
    }
    Ok(format!("{}{check}", &data[..length]))
}
