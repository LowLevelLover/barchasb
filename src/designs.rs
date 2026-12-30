//! Designs to start a label from: the ready-made ones, which are built into the
//! program, and those that the user has saved.

use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;

use cosmic_text::FontSystem;
use serde::{Deserialize, Serialize};

use crate::bitmap::Bitmap;
use crate::columns::calculate;
use crate::dates::Day;
use crate::disk::{own_folder, write_safely};
use crate::file::{read_label, write_label};
use crate::fill::fill;
use crate::label::Label;
use crate::list::Table;
use crate::painter::Painter;
use crate::render::draw_object;

/// The ready-made designs: the name, which ends with the language, and the label.
const READY: [(&str, &str); 12] = [
    ("price-tag.en", include_str!("../designs/price-tag.en.json")),
    ("price-tag.fa", include_str!("../designs/price-tag.fa.json")),
    (
        "shelf-label.en",
        include_str!("../designs/shelf-label.en.json"),
    ),
    (
        "shelf-label.fa",
        include_str!("../designs/shelf-label.fa.json"),
    ),
    ("food.en", include_str!("../designs/food.en.json")),
    ("food.fa", include_str!("../designs/food.fa.json")),
    ("address.en", include_str!("../designs/address.en.json")),
    ("address.fa", include_str!("../designs/address.fa.json")),
    ("asset-tag.en", include_str!("../designs/asset-tag.en.json")),
    ("asset-tag.fa", include_str!("../designs/asset-tag.fa.json")),
    ("box-label.en", include_str!("../designs/box-label.en.json")),
    ("box-label.fa", include_str!("../designs/box-label.fa.json")),
];

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct Design {
    pub name: String,
    /// Saved by the user. Else it is a ready-made one.
    pub own: bool,
}

/// The designs of the user, sorted by name, then the ready-made ones.
pub fn all() -> Result<Vec<Design>, String> {
    let mut designs = own_designs()?;
    designs.extend(READY.iter().map(|(name, _)| Design {
        name: name.to_string(),
        own: false,
    }));
    Ok(designs)
}

pub fn open(design: &Design) -> Result<Label, String> {
    if design.own {
        let file = file_of(&design.name)?;
        let content = fs::read(&file)
            .map_err(|error| format!("Could not read {}: {error}", file.display()))?;
        return read_label(&content);
    }
    let (_, json) = READY
        .iter()
        .find(|(name, _)| *name == design.name)
        .ok_or("There is no design with this name.")?;
    Label::from_json(json)
}

/// Saves a design of the user. One with the same name is replaced.
pub fn save(name: &str, label: &Label) -> Result<(), String> {
    let file = file_of(name)?;
    // Never write a file that we cannot open again.
    label.check()?;
    let content = write_label(label, &file)?;
    let folder = folder()?;
    fs::create_dir_all(folder)
        .and_then(|()| write_safely(&file, &content))
        .map_err(|error| format!("Could not save {}: {error}", file.display()))
}

pub fn delete(name: &str) -> Result<(), String> {
    let file = file_of(name)?;
    fs::remove_file(&file).map_err(|error| format!("Could not delete {}: {error}", file.display()))
}

/// A picture of the label for a design to choose. Its longer side is at most
/// twice `pixels`, and a big label is not made smaller than `pixels`.
pub fn picture(
    label: &Label,
    today: Day,
    pixels: usize,
    fonts: &mut FontSystem,
) -> Result<Bitmap, String> {
    let mut label = label.clone();
    label.list = None;
    let one_empty_row = Table {
        names: Vec::new(),
        rows: vec![Vec::new()],
    };
    let values = calculate(&one_empty_row, &label.columns, today);
    let cells = &values.rows[0];
    // An object that cannot be drawn without the list is left out.
    label.objects.retain(|object| {
        fill(object, &values.names, cells, None)
            .and_then(|filled| draw_object(&filled, fonts))
            .is_ok()
    });
    let mut bitmap = Painter::new(&label, fonts).paint(&values.names, cells, fonts)?;
    while bitmap.width.max(bitmap.height) > 2 * pixels {
        bitmap = bitmap.scaled(bitmap.width.div_ceil(2), bitmap.height.div_ceil(2));
    }
    Ok(bitmap)
}

/// The folder with the designs of the user.
fn folder() -> Result<PathBuf, String> {
    Ok(own_folder(dirs::data_dir())?.join("designs"))
}

/// The file of a design of the user.
fn file_of(name: &str) -> Result<PathBuf, String> {
    if name.trim().is_empty() || name.contains('/') || name.starts_with('.') {
        return Err(
            "The name of a design must not be empty, begin with a point or hold a slash (/)."
                .to_string(),
        );
    }
    // Not `with_extension`: a name can hold a point.
    Ok(folder()?.join(format!("{name}.barchasb")))
}

/// The designs that the user has saved, sorted by name. The files are not
/// opened, so a broken one is listed too and can be deleted.
fn own_designs() -> Result<Vec<Design>, String> {
    let folder = folder()?;
    let not_read = |error| format!("Could not read {}: {error}", folder.display());
    let files = match fs::read_dir(&folder) {
        Ok(files) => files,
        // Nothing was saved yet.
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(not_read(error)),
    };
    let mut names = Vec::new();
    for file in files {
        let path = file.map_err(not_read)?.path();
        if path
            .extension()
            .is_some_and(|extension| extension == "barchasb")
            && let Some(name) = path.file_stem().and_then(|name| name.to_str())
        {
            names.push(name.to_string());
        }
    }
    names.sort();
    Ok(names
        .into_iter()
        .map(|name| Design { name, own: true })
        .collect())
}
