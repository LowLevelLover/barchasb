//! Draws the GS1 DataBar codes, the small barcodes of GS1 for fresh food and
//! other small goods.

use std::ops::Range;

use anyd::codes::databar::DataBarEncoder;
use anyd::output::Encoding;
use anyd::traits::Encode;
use cosmic_text::FontSystem;

use crate::barcode::{
    SMALLEST_MODULE_DOTS, check_bar_height, not_made, room_for_bars, value_height_mm, write_value,
};
use crate::bitmap::Bitmap;
use crate::ean::full_gtin;
use crate::gs1::element_string;
use crate::label::{Barcode, Kind};
use crate::text::Shrunk;

/// How many pairs of characters stand in one row of a DataBar Expanded Stacked.
const PAIRS_IN_A_ROW: usize = 2;

/// Draws a DataBar, with its value. Says when the value had to be made smaller.
pub(crate) fn draw_databar(
    bitmap: &mut Bitmap,
    barcode: &Barcode,
    fonts: &mut FontSystem,
) -> Result<Option<Shrunk>, String> {
    let data = barcode.data.as_str();
    // What the bars hold, and what is written.
    let (held, shown) = match barcode.kind {
        Kind::DatabarExpanded | Kind::DatabarExpandedStacked => {
            (element_string(data)?, data.to_string())
        }
        _ => {
            let digits = full_gtin(data, 14)?;
            let shown = format!("(01){digits}");
            (digits, shown)
        }
    };
    if barcode.kind == Kind::DatabarLimited && !held.starts_with(['0', '1']) {
        return Err("must start with 0 or 1.".to_string());
    }

    let rows = rows_of(barcode.kind, &held)?;
    let value = &barcode.value;
    check_bar_height(&barcode.area, value_height_mm(value))?;
    draw_rows(bitmap, &rows, room_for_bars(bitmap, value))?;
    write_value(bitmap, &shown, value, fonts)
}

/// The rows of the code from top to bottom. Each has its modules, true = black,
/// and its least height in modules, as GS1 asks.
fn rows_of(kind: Kind, held: &str) -> Result<Vec<(Vec<bool>, i32)>, String> {
    // With more rows than heights, the heights start again from the first.
    let encoder = DataBarEncoder::new();
    let held = held.as_bytes();
    let (symbol, heights): (_, &[i32]) = match kind {
        Kind::DatabarOmni => (encoder.build_omni(held), &[33]),
        Kind::DatabarStacked => (encoder.build_stacked(held), &[5, 1, 7]),
        Kind::DatabarStackedOmni => (encoder.build_stacked_omni(held), &[33, 1, 1, 1]),
        Kind::DatabarLimited => (encoder.build_limited(held), &[10]),
        Kind::DatabarExpanded => (encoder.build_expanded(held), &[34]),
        // DataBar Expanded Stacked: no other kind comes here.
        _ => (
            encoder.build_expanded_stacked(held, PAIRS_IN_A_ROW),
            &[34, 1, 1, 1],
        ),
    };
    let symbol = symbol.map_err(not_made)?;
    let rows: Vec<Vec<bool>> = match encoder.encode(&symbol).map_err(not_made)? {
        Encoding::Linear(line) => vec![line.modules],
        Encoding::Matrix(squares) => (0..squares.height())
            .map(|y| (0..squares.width()).map(|x| squares.get(x, y)).collect())
            .collect(),
    };
    Ok(rows
        .into_iter()
        .zip(heights.iter().copied().cycle())
        .collect())
}

/// Draws the rows in the middle of `room`, as big as fits. One row fills the
/// room, several keep their heights.
fn draw_rows(
    bitmap: &mut Bitmap,
    rows: &[(Vec<bool>, i32)],
    room: Range<i32>,
) -> Result<(), String> {
    let room_height = room.end - room.start;
    let modules = rows[0].0.len() as i32;
    let all_heights: i32 = rows.iter().map(|(_, height)| height).sum();
    // One white module on each side.
    let module = (bitmap.width as i32 / (modules + 2)).min(room_height / all_heights);
    if module < SMALLEST_MODULE_DOTS {
        return Err("is too big for its box. Make the box bigger.".to_string());
    }

    let one_row = rows.len() == 1;
    let mut top = if one_row {
        room.start
    } else {
        room.start + (room_height - all_heights * module) / 2
    };
    let left = (bitmap.width as i32 - modules * module) / 2;
    for (row, height) in rows {
        let height = if one_row {
            room_height
        } else {
            height * module
        };
        for (column, &black) in (0..).zip(row) {
            if black {
                bitmap.fill_black(left + column * module, top, module, height);
            }
        }
        top += height;
    }
    Ok(())
}
