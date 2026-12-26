//! Puts the values of one row into an object, where it has a `{name}`.

use crate::columns::Cell;
use crate::ean::check_all_digits;
use crate::label::Object;

/// The names in {braces}. A name has no braces, quotes or line ends.
pub fn names_in(text: &str) -> Vec<&str> {
    // Each part starts after a "{", so it holds no other "{".
    text.split('{')
        .skip(1)
        .filter_map(|part| part.split_once('}'))
        .map(|(name, _rest)| name)
        .filter(|name| !name.is_empty() && !name.contains(['"', '\n', '\r']))
        .collect()
}

/// The object with the values of one row in place of the names. A text gets the
/// formatted value, a barcode or QR code the plain one. `cells` are the values
/// of the columns `names`.
pub fn fill(
    object: &Object,
    names: &[String],
    cells: &[Cell],
    has_list: bool,
) -> Result<Object, String> {
    let shown = |text| fill_text(text, names, cells, has_list, |cell| &cell.shown);
    let plain = |text| fill_text(text, names, cells, has_list, |cell| &cell.plain);

    let mut filled = object.clone();
    match &mut filled {
        Object::Text(text) => text.text = shown(&text.text)?,
        Object::Code128(barcode) => barcode.data = plain(&barcode.data)?,
        Object::Qr(qr) => qr.data = plain(&qr.data)?,
        Object::Ean13(barcode) => {
            barcode.data = all_digits(&barcode.data, plain(&barcode.data)?, Some(13))?;
        }
        Object::Barcode(barcode) => {
            let digits = barcode.kind.digits();
            barcode.data = all_digits(&barcode.data, plain(&barcode.data)?, digits)?;
        }
        _ => {}
    }
    Ok(filled)
}

/// The filled data of a code. A value from the list must have all digits of a
/// code with a fixed number of them, a typed one may leave out the last.
fn all_digits(typed: &str, filled: String, digits: Option<usize>) -> Result<String, String> {
    if let Some(digits) = digits
        && filled != typed
    {
        check_all_digits(&filled, digits)?;
    }
    Ok(filled)
}

fn fill_text(
    text: &str,
    names: &[String],
    cells: &[Cell],
    has_list: bool,
    value_of: fn(&Cell) -> &str,
) -> Result<String, String> {
    let mut filled = String::new();
    let mut rest = text;
    // One pass from the left, so a value with braces in it stays as it is.
    for name in names_in(text) {
        let in_braces = format!("{{{name}}}");
        let Some((before, after)) = rest.split_once(&in_braces) else {
            continue;
        };
        filled.push_str(before);
        match names.iter().zip(cells).find(|(column, _)| *column == name) {
            Some((_, cell)) => {
                if let Some(error) = &cell.error {
                    return Err(format!("has a wrong value: {error}."));
                }
                filled.push_str(value_of(cell));
            }
            None if has_list => {
                return Err(format!(
                    "needs the column \"{name}\", which the list does not have."
                ));
            }
            None => filled.push_str(&in_braces),
        }
        rest = after;
    }
    filled.push_str(rest);
    Ok(filled)
}
