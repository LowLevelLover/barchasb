//! The choices of the user that the window remembers: `language`, `theme`,
//! `sizes`, `last-size`, `last-font`, `printer`, `unit`, `grid` and `recent`.

use nsh_core::storage::Storage;

pub fn get(key: &str) -> Option<String> {
    Storage::get_item(key)
}

/// A choice that cannot be written is only lost for the next start.
pub fn set(key: &str, value: &str) {
    if let Err(error) = Storage::set_item(key, value) {
        eprintln!("could not remember {key}: {error}");
    }
}

pub fn remove(key: &str) {
    Storage::remove_item(key);
}
