//! The pictures of single objects that the window shows, drawn by the core.

use std::sync::Arc;

use barchasb::columns::Cell;
use barchasb::label::{Area, ListFile, Object};
use nsh_core::element::ImageSrc;
use nsh_core::prelude::*;

use crate::commands::{draw_object, in_background};
use crate::view::pixel_box;

/// Everything that the picture of an object depends on. Equal content is an equal
/// picture, so moving an object or showing another row is free for most objects.
/// `list.content` makes it.
#[derive(Clone, PartialEq)]
pub struct Content {
    /// Without its id, place, group, lock and "not printed".
    pub object: Object,
    /// The columns that the object names, and their values in the row.
    pub names: Vec<String>,
    pub cells: Vec<Cell>,
    pub list: Option<ListFile>,
    /// For a picture from the list: another number after the file was read again,
    /// as it can be another picture with the same path.
    pub reads: Option<u32>,
}

impl Content {
    /// A text that is equal for equal content.
    pub fn key(&self) -> String {
        let parts = (
            &self.object,
            &self.names,
            &self.cells,
            &self.list,
            self.reads,
        );
        // An object of a label can always be written as JSON.
        serde_json::to_string(&parts).unwrap()
    }
}

/// The dots of a picture: see `Bitmap::to_transparent_rgba`.
#[derive(Clone, PartialEq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub pixels: Arc<[u8]>,
}

impl Picture {
    /// For an `image` element. Every call makes a new image.
    pub fn source(&self) -> ImageSrc {
        ImageSrc::rgba(self.width, self.height, self.pixels.clone())
    }
}

/// Draws the object for a box of `size` pixels of the screen: with one dot for
/// each pixel, or with all its dots where the box has more pixels than that.
/// Fails with why the object cannot be drawn.
pub async fn draw(content: Content, size: (usize, usize)) -> Result<Picture, String> {
    in_background(move || {
        let Content {
            object,
            names,
            cells,
            list,
            ..
        } = &content;
        let bitmap = draw_object(object, names, cells, list.as_ref())?.scaled(size.0, size.1);
        Ok(Picture {
            width: bitmap.width as u32,
            height: bitmap.height as u32,
            pixels: bitmap.to_transparent_rgba().into(),
        })
    })
    .await
}

/// How many pixels of the screen the box of an object covers. A picture of that
/// size is shown dot for pixel, so nothing blurs it. `scale` is in points per
/// millimetre.
pub fn pixels_of(area: &Area, scale: f32) -> (usize, usize) {
    let [_, _, width, height] = pixel_box(area, scale);
    let pixels = |points: f32| (points * pixel_ratio()).round() as usize;
    (pixels(width), pixels(height))
}
