//! The files that a label is kept in: `.barchasb` files and plain JSON files.
//!
//! A `.barchasb` file is a ZIP file, so a label can bring other files along:
//!
//! - `mimetype`: `application/x-barchasb`. It comes first and is not compressed,
//!   so a system knows the file by its first bytes, whatever its name is.
//! - `barchasb.json`: the version of the format.
//! - `label.json`: the label as in a JSON file, but `data` of an image is the name
//!   of its picture in this file.
//! - `pictures/1.png`, `pictures/2.jpg` …: the pictures as they were added.
//!
//! Other data, such as a list, gets a folder of its own and a higher `VERSION`.

use std::collections::HashMap;
use std::fmt::Display;
use std::io::{Cursor, Read, Write};
use std::path::Path;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use image::ImageFormat;
use serde::{Deserialize, Serialize};
use zip::result::ZipResult;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::label::{Label, Object};

/// The newest version of the format that can be read. It must grow with every
/// change that makes an older Barchasb lose something.
const VERSION: u32 = 1;
const MIME_TYPE: &str = "application/x-barchasb";
const PICTURES: &str = "pictures/";
/// The most bytes that a label file may hold when it is unpacked. A small file
/// that was made to do harm could fill the memory otherwise.
const MOST_BYTES: u64 = 512 * 1024 * 1024;

#[derive(Deserialize, Serialize)]
struct Format {
    version: u32,
}

/// Reads a label from the bytes of a `.barchasb` file or a JSON file. The bytes
/// say which one it is, not the name of the file.
pub fn read_label(file: &[u8]) -> Result<Label, String> {
    // Every ZIP file begins with these letters, and no JSON file does.
    if !file.starts_with(b"PK") {
        return Label::from_json(text(file)?);
    }
    let mut parts = Parts {
        zip: ZipArchive::new(Cursor::new(file)).map_err(not_valid)?,
        bytes_left: MOST_BYTES,
    };
    let format: Format =
        serde_json::from_slice(&parts.read("barchasb.json")?).map_err(not_valid)?;
    if format.version > VERSION {
        return Err("This label was made with a newer Barchasb. \
             Get the newest version to open it."
            .to_string());
    }
    let mut label = Label::from_json(text(&parts.read("label.json")?)?)?;
    for object in &mut label.objects {
        if let Object::Image(image) = object
            && image.data.starts_with(PICTURES)
        {
            image.data = STANDARD.encode(parts.read(&image.data)?);
        }
    }
    Ok(label)
}

/// The bytes of the label file with the name `path`: a JSON file if the name ends
/// with `.json`, else a `.barchasb` file. Check the label first, as for `to_json`.
pub fn write_label(label: &Label, path: &Path) -> Result<Vec<u8>, String> {
    let is_json = path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("json"));
    if is_json {
        return Ok(label.to_json()?.into_bytes());
    }

    let mut label = label.clone();
    let mut pictures = Vec::new();
    // The same picture is kept once, however often it is on the label.
    let mut names: HashMap<String, String> = HashMap::new();
    for object in &mut label.objects {
        let Object::Image(image) = object else {
            continue;
        };
        if let Some(name) = names.get(&image.data) {
            image.data = name.clone();
            continue;
        }
        // What is not a picture stays in the label as it is.
        let Ok(picture) = STANDARD.decode(&image.data) else {
            continue;
        };
        let extension = match image::guess_format(&picture) {
            Ok(ImageFormat::Png) => "png",
            Ok(ImageFormat::Jpeg) => "jpg",
            _ => continue,
        };
        let name = format!("{PICTURES}{}.{extension}", pictures.len() + 1);
        let data = std::mem::replace(&mut image.data, name.clone());
        names.insert(data, name.clone());
        pictures.push((name, picture));
    }

    let file = pack(&label.to_json()?, &pictures)
        .map_err(|error| format!("Could not write the label: {error}"))?;
    // Never give out a file that we cannot open again.
    read_label(&file)?;
    Ok(file)
}

fn pack(label: &str, pictures: &[(String, Vec<u8>)]) -> ZipResult<Vec<u8>> {
    let packed = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    // Pictures are compressed already.
    let as_it_is = packed.compression_method(CompressionMethod::Stored);
    let format =
        serde_json::to_string(&Format { version: VERSION }).map_err(std::io::Error::from)?;

    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let mut add = |name: &str, content: &[u8], options| -> ZipResult<()> {
        zip.start_file(name, options)?;
        Ok(zip.write_all(content)?)
    };
    add("mimetype", MIME_TYPE.as_bytes(), as_it_is)?;
    add("barchasb.json", format.as_bytes(), as_it_is)?;
    add("label.json", label.as_bytes(), packed)?;
    for (name, picture) in pictures {
        add(name, picture, as_it_is)?;
    }
    Ok(zip.finish()?.into_inner())
}

/// The files inside a `.barchasb` file.
struct Parts<'a> {
    zip: ZipArchive<Cursor<&'a [u8]>>,
    bytes_left: u64,
}

impl Parts<'_> {
    fn read(&mut self, name: &str) -> Result<Vec<u8>, String> {
        let damaged =
            |error: &dyn Display| not_valid(format!("{name} is missing or damaged. ({error})"));
        let part = self.zip.by_name(name).map_err(|error| damaged(&error))?;
        let mut content = Vec::new();
        // The size that the file itself gives could be wrong. One byte more than
        // allowed shows that there is too much.
        part.take(self.bytes_left + 1)
            .read_to_end(&mut content)
            .map_err(|error| damaged(&error))?;
        self.bytes_left = self
            .bytes_left
            .checked_sub(content.len() as u64)
            .ok_or("The label file is too big.")?;
        Ok(content)
    }
}

fn text(bytes: &[u8]) -> Result<&str, String> {
    std::str::from_utf8(bytes).map_err(|_| not_valid("it is not a file of Barchasb."))
}

fn not_valid(error: impl Display) -> String {
    format!("The label file is not valid: {error}")
}
