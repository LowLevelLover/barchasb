//! The sizes to choose for a new label: the common ones, those that the user has
//! saved, and the last one used.

use serde::{Deserialize, Serialize};

use crate::objects::Size;
use crate::remembered;

/// Under these names the saved sizes and the last used one are remembered.
const OWN: &str = "sizes";
const LAST: &str = "last-size";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OwnSize {
    pub name: String,
    #[serde(flatten)]
    pub size: Size,
}

/// Width and height: the sizes of the printer's driver, then some small ones.
const SIDES: &[(f32, f32)] = &[
    (100.0, 25.0),
    (100.0, 50.0),
    (100.0, 60.0),
    (100.0, 75.0),
    (100.0, 100.0),
    (100.0, 127.0),
    (100.0, 150.0),
    (100.0, 165.0),
    (100.0, 180.0),
    (100.0, 203.0),
    (100.0, 279.0),
    (100.0, 330.0),
    (89.0, 25.0),
    (82.0, 50.0),
    (82.0, 127.0),
    (82.0, 139.0),
    (82.0, 148.0),
    (82.0, 187.0),
    (76.0, 25.0),
    (76.0, 31.0),
    (76.0, 50.0),
    (76.0, 76.0),
    (76.0, 130.0),
    (70.0, 31.0),
    (63.0, 25.0),
    (63.0, 50.0),
    (60.0, 139.0),
    (57.0, 12.0),
    (57.0, 31.0),
    (57.0, 101.0),
    (57.0, 139.0),
    (50.0, 12.0),
    (50.0, 25.0),
    (50.0, 31.0),
    (50.0, 101.0),
    (50.0, 139.0),
    (50.0, 30.0),
    (40.0, 30.0),
    (40.0, 20.0),
    (30.0, 20.0),
];

pub fn common_sizes() -> impl Iterator<Item = Size> {
    SIDES.iter().map(|&(width_mm, height_mm)| Size {
        width_mm,
        height_mm,
        gap_mm: 2.0,
        rotation: 0,
    })
}

pub fn own_sizes() -> Vec<OwnSize> {
    remembered::get(OWN)
        .and_then(|sizes| serde_json::from_str(&sizes).ok())
        .unwrap_or_default()
}

/// Replaces a size with this name.
pub fn save_size(name: &str, size: Size) {
    let mut sizes = own_sizes();
    sizes.retain(|own| own.name != name);
    sizes.push(OwnSize {
        name: name.to_string(),
        size,
    });
    remember(OWN, &sizes);
}

pub fn delete_size(name: &str) {
    let mut sizes = own_sizes();
    sizes.retain(|own| own.name != name);
    remember(OWN, &sizes);
}

/// The size of the last empty label that was made.
pub fn last_size() -> Size {
    remembered::get(LAST)
        .and_then(|size| serde_json::from_str(&size).ok())
        .unwrap_or_default()
}

pub fn remember_size(size: Size) {
    remember(LAST, &size);
}

fn remember(key: &str, value: &impl Serialize) {
    let json = serde_json::to_string(value).expect("sizes can be written as JSON");
    remembered::set(key, &json);
}
