//! Which rows are printed, and in which order the labels come out. Rows count
//! from 0 here; the user counts from 1.

use std::collections::BTreeSet;

use barchasb::numbers::to_normal_digits;

use crate::commands::Wanted;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Which {
    All,
    Current,
    Ticked,
    Typed,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Parity {
    All,
    Odd,
    Even,
}

/// What the user chose for a print.
#[derive(Debug, Clone, PartialEq)]
pub struct Choices {
    pub which: Which,
    /// The rows typed by hand, such as "1-5, 8".
    pub typed: String,
    pub parity: Parity,
    /// The copies of each row come from a column, or are the same for all.
    pub from_column: bool,
    pub column: String,
    /// The number typed for all rows.
    pub fixed: String,
    /// 1 1 2 2, not 1 2 1 2.
    pub together: bool,
    pub last_first: bool,
}

/// A whole number of 0 or more, also in Persian digits. Not set for anything
/// else, so that "1,000" is never taken as 1.
pub fn whole_number(text: &str) -> Option<u32> {
    let digits = to_normal_digits(text.trim());
    // `parse` would also take "+1".
    if !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

/// The rows that a text like "1-5, 8" names, in the order of the list and each
/// once. Not set if the text is wrong or names a row that is not there.
pub fn typed_rows(text: &str, count: usize) -> Option<Vec<usize>> {
    let mut rows = BTreeSet::new();
    let parts = text
        .split([',', '،'])
        .filter(|part| !part.trim().is_empty());
    for part in parts {
        let ends: Vec<&str> = part.split(['-', '–']).collect();
        if ends.len() > 2 {
            return None;
        }
        let first = whole_number(ends[0])? as usize;
        let last = whole_number(ends[ends.len() - 1])? as usize;
        if first < 1 || last < first || last > count {
            return None;
        }
        rows.extend(first - 1..last);
    }
    (!rows.is_empty()).then(|| rows.into_iter().collect())
}

/// The rows to print, in the order of the list. Not set if the typed rows are
/// wrong. `count` is the number of rows, `current` the one on the label.
pub fn chosen_rows(
    choices: &Choices,
    count: usize,
    current: usize,
    ticked: &BTreeSet<usize>,
) -> Option<Vec<usize>> {
    let mut rows: Vec<usize> = match choices.which {
        Which::All => (0..count).collect(),
        Which::Current => (current < count).then_some(current).into_iter().collect(),
        Which::Ticked => ticked.iter().copied().collect(),
        Which::Typed => typed_rows(&choices.typed, count)?,
    };
    // Odd and even go by the number that the user sees.
    match choices.parity {
        Parity::All => {}
        Parity::Odd => rows.retain(|row| !(row + 1).is_multiple_of(2)),
        Parity::Even => rows.retain(|row| (row + 1).is_multiple_of(2)),
    }
    Some(rows)
}

/// The labels in the order they come out. `together` gives 1 1 2 2; else it is
/// 1 2 1 2, one round after the other, where a row takes part as long as it has
/// copies left. A row with 0 copies gives no label.
pub fn label_order(
    rows: &[usize],
    copies_of: impl Fn(usize) -> u32,
    together: bool,
    last_first: bool,
) -> Vec<Wanted> {
    let mut left: Vec<usize> = rows.to_vec();
    left.retain(|&row| copies_of(row) > 0);
    if last_first {
        left.reverse();
    }
    if together {
        return left
            .into_iter()
            .map(|row| Wanted {
                row,
                copies: copies_of(row),
            })
            .collect();
    }

    let mut labels = Vec::new();
    let mut round = 1;
    while !left.is_empty() {
        labels.extend(left.iter().map(|&row| Wanted { row, copies: 1 }));
        left.retain(|&row| copies_of(row) > round);
        round += 1;
    }
    labels
}
