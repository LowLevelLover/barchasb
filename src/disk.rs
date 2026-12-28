//! Reading and writing the files of Barchasb on the disk.

use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

/// The folder of Barchasb in a folder of the user, such as the one for settings.
pub(crate) fn own_folder(parent: Option<PathBuf>) -> Result<PathBuf, String> {
    match parent {
        Some(parent) => Ok(parent.join("barchasb")),
        None => Err("The home folder was not found.".to_string()),
    }
}

/// What a file holds. Not set if there is no such file.
pub(crate) fn read_if_there(file: &Path) -> Result<Option<Vec<u8>>, String> {
    match fs::read(file) {
        Ok(content) => Ok(Some(content)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("Could not read {}: {error}", file.display())),
    }
}

/// Writes a new file next to the old one and then renames it over the old one,
/// so a crash never destroys the old file.
pub fn write_safely(path: &Path, content: &[u8]) -> std::io::Result<()> {
    // A link stays a link: the file that it points to is replaced. A new file
    // has no real path yet.
    let path = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let mut temporary = path.as_os_str().to_owned();
    // A name that is clearly ours, so no file of the user is written over.
    temporary.push(".barchasb-tmp");
    let temporary = PathBuf::from(temporary);

    let mut file = fs::File::create(&temporary)?;
    let replaced = file
        .write_all(content)
        // The content must be on the disk before the old file is replaced.
        .and_then(|()| file.sync_all())
        .and_then(|()| fs::rename(&temporary, &path));
    if replaced.is_err() {
        // The first error is the one to report, not a failed clean-up.
        let _ = fs::remove_file(&temporary);
    }
    replaced
}
