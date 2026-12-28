//! Draws a whole label, or one object of it.

use cosmic_text::FontSystem;

use crate::barcode::{draw_code128, draw_qr};
use crate::bitmap::{Bitmap, mm_to_dots};
use crate::codes::draw_barcode;
use crate::ean::draw_ean13;
use crate::image::draw_image;
use crate::label::{Label, Object};
use crate::painter::Painter;
use crate::shapes::{draw_ellipse, draw_line, draw_rectangle};
use crate::text::{Shrunk, draw_text};

/// Draws the printed objects of the label, in the order of the file. A {name}
/// stays as it is: for values there is the `Painter`.
pub fn render(label: &Label, fonts: &mut FontSystem) -> Result<Bitmap, String> {
    Painter::new(label, fonts).paint(&[], &[], fonts)
}

/// Draws one object into a bitmap that is exactly as big as its box. The
/// window shows this bitmap: a dot is black on paper where it is covered at
/// least half, and the greys only smooth the edges on the screen.
pub fn draw_object(object: &Object, fonts: &mut FontSystem) -> Result<Bitmap, String> {
    draw_with_size(object, fonts).map(|(bitmap, _)| bitmap)
}

/// Like `draw_object`, and also says when a text or the value of a barcode had
/// to be made smaller.
pub(crate) fn draw_with_size(
    object: &Object,
    fonts: &mut FontSystem,
) -> Result<(Bitmap, Option<Shrunk>), String> {
    object.check()?;
    let area = object.area();
    let (width_mm, height_mm) = area.content_size_mm();
    let mut bitmap = Bitmap::new(box_dots(width_mm), box_dots(height_mm));
    let mut shrunk = None;
    match object {
        Object::Text(text) => shrunk = draw_text(&mut bitmap, text, fonts)?,
        Object::Code128(barcode) => shrunk = draw_code128(&mut bitmap, barcode, fonts)?,
        Object::Qr(qr) => draw_qr(&mut bitmap, qr)?,
        Object::Ean13(barcode) => shrunk = draw_ean13(&mut bitmap, barcode, fonts)?,
        Object::Barcode(barcode) => shrunk = draw_barcode(&mut bitmap, barcode, fonts)?,
        Object::Rectangle(rectangle) => draw_rectangle(&mut bitmap, rectangle),
        Object::Ellipse(ellipse) => draw_ellipse(&mut bitmap, ellipse),
        Object::Line(_) => draw_line(&mut bitmap),
        Object::Image(image) => draw_image(&mut bitmap, image)?,
    }
    if (area.flip_horizontal || area.flip_vertical) && !object.is_code() {
        bitmap = bitmap.flipped(area.flip_horizontal, area.flip_vertical);
    }
    Ok((bitmap.turned(area.rotation), shrunk))
}

/// The size of a box side in dots, never less than one dot.
fn box_dots(mm: f32) -> usize {
    mm_to_dots(mm).max(1) as usize
}
