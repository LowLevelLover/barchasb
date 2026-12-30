//! Puts the values of one row into an object, where it has a `{name}`.

use std::fs;
use std::path::Path;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;

use crate::columns::Cell;
use crate::ean::check_all_digits;
use crate::image::UNKNOWN_KIND;
use crate::label::{ListFile, Object};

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

/// The columns that the object takes values from, each with its cell.
pub(crate) fn values_of<'a>(
    object: &Object,
    names: &'a [String],
    cells: &'a [Cell],
) -> Vec<(&'a String, &'a Cell)> {
    let used = object.content().map(names_in).unwrap_or_default();
    names
        .iter()
        .zip(cells)
        .filter(|(name, _)| used.contains(&name.as_str()))
        .collect()
}

/// The object with the values of one row in place of the names. A text gets the
/// formatted value, a barcode or QR code the plain one, and an image from the
/// list gets its picture. `cells` are the values of the columns `names`.
pub fn fill(
    object: &Object,
    names: &[String],
    cells: &[Cell],
    list: Option<&ListFile>,
) -> Result<Object, String> {
    let has_list = list.is_some();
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
        Object::Image(image) if !image.file.is_empty() => {
            let list = list.ok_or("needs a row of a list for its picture.")?;
            let path = |value_of: fn(&Cell) -> &str| {
                fill_text(&image.file, names, cells, has_list, value_of)
            };
            // In a path, the spaces around a value are never wanted.
            let plain = path(|cell| cell.plain.trim())?;
            let shown = path(|cell| cell.shown.trim())?;
            let is_empty = values_of(object, names, cells)
                .iter()
                .any(|(_, cell)| cell.is_empty());
            // Without a value there is no picture, and nothing is drawn.
            image.data = if is_empty {
                Default::default()
            } else {
                read_picture_file(list.folder(), &plain, &shown)?.into()
            };
        }
        _ => {}
    }
    Ok(filled)
}

/// The picture that a row names, as base64. `plain` and `shown` are its path
/// with the plain and with the shown values.
fn read_picture_file(folder: &Path, plain: &str, shown: &str) -> Result<String, String> {
    // A full path takes the place of the folder by itself.
    let mut path = folder.join(plain);
    // Plain values have no Persian digits, but a file name can have them.
    let shown_path = folder.join(shown);
    if !path.exists() && shown_path.exists() {
        path = shown_path;
    }
    let file = fs::read(&path).map_err(|error| {
        let path = path.display();
        format!("needs the picture {path}, which cannot be read: {error}")
    })?;
    // An empty `data` would draw nothing, and nobody would be told.
    if file.is_empty() {
        return Err(UNKNOWN_KIND.to_string());
    }
    Ok(STANDARD.encode(file))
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
