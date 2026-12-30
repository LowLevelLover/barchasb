//! Picture objects: reading picture files and drawing them.

use std::fmt::Display;
use std::io::Cursor;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use image::imageops::{self, FilterType};
use image::{DynamicImage, GrayImage, ImageDecoder, ImageFormat, ImageReader, Limits, Luma};
use resvg::usvg::Tree;
use serde::Serialize;

use crate::bitmap::{Bitmap, covered};
use crate::dots::dots;
use crate::label::{Image, ImageStyle};
use crate::smooth::smooth;
use crate::svg::{draw_svg, is_svg, read_svg};

/// A picture file, ready to be put into an image object.
#[derive(Debug, Serialize)]
pub struct Picture {
    /// The file as base64, as the label file holds it.
    pub data: String,
    /// The size after turning it the right way up: pixels, or the size that an
    /// SVG says, which can be below 1. Only the proportion matters.
    pub width: f64,
    pub height: f64,
}

/// What a picture file must be.
pub(crate) const UNKNOWN_KIND: &str =
    "has a picture that is not a PNG, JPEG, BMP, GIF, WebP or SVG file.";

/// The ending for the name of a picture file, by its bytes. Not set for a file
/// that cannot be drawn.
pub(crate) fn ending(file: &[u8]) -> Option<&'static str> {
    match image::guess_format(file) {
        Ok(ImageFormat::Png) => Some("png"),
        Ok(ImageFormat::Jpeg) => Some("jpg"),
        Ok(ImageFormat::Bmp) => Some("bmp"),
        Ok(ImageFormat::Gif) => Some("gif"),
        Ok(ImageFormat::WebP) => Some("webp"),
        _ => is_svg(file).then_some("svg"),
    }
}

/// A picture that was read from its file.
pub(crate) enum Opened {
    Pixels(DynamicImage),
    // Boxed: it is much bigger than the pixels.
    Svg(Box<Tree>),
}

impl Opened {
    /// The width and height.
    fn size(&self) -> (f64, f64) {
        match self {
            Opened::Pixels(picture) => (picture.width().into(), picture.height().into()),
            Opened::Svg(tree) => (tree.size().width().into(), tree.size().height().into()),
        }
    }
}

/// Checks the bytes of a picture file.
pub fn read_picture(file: &[u8]) -> Result<Picture, String> {
    let (width, height) = open(file)?.size();
    Ok(Picture {
        data: STANDARD.encode(file),
        width,
        height,
    })
}

/// Darker than this is black.
const HALF: u8 = 128;

/// Draws the picture as big as fits in the bitmap without distortion, centred.
pub fn draw_image(bitmap: &mut Bitmap, image: &Image) -> Result<(), String> {
    if image.data.is_empty() {
        if image.file.is_empty() {
            return Err("has no picture.".to_string());
        }
        // The row has no value for the picture, so nothing is drawn.
        return Ok(());
    }
    let file = STANDARD.decode(image.data.as_bytes()).map_err(damaged)?;
    let picture = open(&file)?;
    // Keeps the shape of the picture: it becomes as big as fits in the box.
    let (picture_width, picture_height) = picture.size();
    let bigger = f64::min(
        bitmap.width as f64 / picture_width,
        bitmap.height as f64 / picture_height,
    );
    let side = |pixels: f64| ((pixels * bigger).round() as u32).max(1);
    let (width, height) = (side(picture_width), side(picture_height));
    let left = (bitmap.width as i32 - width as i32) / 2;
    let top = (bitmap.height as i32 - height as i32) / 2;
    let (grey, bigger) = match picture {
        Opened::Pixels(pixels) => (grey_on_white(pixels), bigger),
        // It is drawn in its size on the label, so nothing makes it bigger.
        Opened::Svg(tree) => (draw_svg(&tree, width, height)?, 1.0),
    };

    match image.style {
        ImageStyle::Sharp => {
            let mut small = imageops::resize(&grey, width, height, FilterType::Triangle);
            lighten(&mut small, image);
            for (x, y, &Luma([grey])) in small.enumerate_pixels() {
                let share = covered(distance_inside(&small, x, y));
                bitmap.cover(left + x as i32, top + y as i32, share, grey < HALF);
            }
        }
        ImageStyle::Smooth => {
            let coverage = smooth(grey, width, height, |picture| lighten(picture, image));
            for (y, row) in coverage.chunks(width as usize).enumerate() {
                for (x, &coverage) in row.iter().enumerate() {
                    bitmap.darken(left + x as i32, top + y as i32, coverage);
                }
            }
        }
        // The small dots are what is printed, so they have no soft edges.
        ImageStyle::Dots => {
            let small = imageops::resize(&grey, width, height, FilterType::CatmullRom);
            let black = dots(&small, bigger as f32, image);
            for (y, row) in black.chunks(width as usize).enumerate() {
                for (x, &black) in row.iter().enumerate() {
                    if black {
                        bitmap.fill_black(left + x as i32, top + y as i32, 1, 1);
                    }
                }
            }
        }
    }
    Ok(())
}

/// Makes the greys lighter or darker by the `lightness` of the image.
fn lighten(picture: &mut GrayImage, image: &Image) {
    let greys: [u8; 256] = std::array::from_fn(|grey| {
        let blackness = image.lighten(1.0 - grey as f32 / 255.0);
        (255.0 * (1.0 - blackness)).round() as u8
    });
    for Luma([grey]) in picture.pixels_mut() {
        *grey = greys[usize::from(*grey)];
    }
}

/// About how many dots the centre of a dot lies inside the black part of the
/// picture; below 0 it is outside. It is how far its grey is from the middle,
/// divided by how steeply the grey changes here. So only edges become soft: an
/// even grey is far from every edge, and is all black or all white.
fn distance_inside(picture: &GrayImage, x: u32, y: u32) -> f32 {
    // Beside the border, the dot itself is its own neighbour.
    let grey = |x: u32, y: u32| {
        let (x, y) = (x.min(picture.width() - 1), y.min(picture.height() - 1));
        f32::from(picture.get_pixel(x, y).0[0])
    };
    let here = grey(x, y);
    // The steeper side is the one with the edge. Both sides together would make
    // a sharp edge look half as steep as it is.
    let steeper = |a: f32, b: f32| (a - here).abs().max((b - here).abs());
    let across = steeper(grey(x.saturating_sub(1), y), grey(x + 1, y));
    let along = steeper(grey(x, y.saturating_sub(1)), grey(x, y + 1));
    // Half a shade off, so this is never 0 / 0 and the sign fits `HALF`.
    (f32::from(HALF) - 0.5 - here) / across.hypot(along)
}

/// Reads a picture file.
pub(crate) fn open(file: &[u8]) -> Result<Opened, String> {
    match ending(file) {
        None => Err(UNKNOWN_KIND.to_string()),
        Some("svg") => read_svg(file).map(|tree| Opened::Svg(Box::new(tree))),
        Some(_) => open_pixels(file).map(Opened::Pixels),
    }
}

/// Reads a file with pixels and turns a phone photo the right way up.
fn open_pixels(file: &[u8]) -> Result<DynamicImage, String> {
    let reader = ImageReader::new(Cursor::new(file))
        .with_guessed_format()
        .map_err(damaged)?;
    let mut decoder = reader.into_decoder().map_err(damaged)?;
    // Unlike `ImageReader::decode`, this way does not check the size by itself.
    Limits::default()
        .reserve(decoder.total_bytes())
        .map_err(damaged)?;
    let orientation = decoder.orientation().map_err(damaged)?;
    let mut picture = DynamicImage::from_decoder(decoder).map_err(damaged)?;
    picture.apply_orientation(orientation);
    Ok(picture)
}

/// The one sentence for a picture that cannot be read.
pub(crate) fn damaged(error: impl Display) -> String {
    format!("has a damaged or too big picture. ({error})")
}

/// The picture in grey, with its see-through parts on white.
fn grey_on_white(picture: DynamicImage) -> GrayImage {
    // Photos have no see-through parts, and this is much faster for them.
    if !picture.color().has_alpha() {
        return picture.into_luma8();
    }
    let picture = picture.into_luma_alpha8();
    GrayImage::from_fn(picture.width(), picture.height(), |x, y| {
        let [grey, alpha] = picture.get_pixel(x, y).0.map(u32::from);
        Luma([((grey * alpha + 255 * (255 - alpha)) / 255) as u8])
    })
}
