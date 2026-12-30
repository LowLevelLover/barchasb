//! The blur of a fast movement, as a camera sees it: the label smeared along its
//! way. It is painted once and then only faded, so it costs nearly nothing.

use std::thread;

use barchasb::label::Area;

use crate::geometry::DOTS_PER_MM;
use crate::pictures::Picture;
use crate::view::dot_box;

/// The longest side of a picture of the label, in pixels. Only a very long label
/// has more dots.
const LONGEST: f32 = 4000.0;
/// The part of the way that is seen at once.
const PART: f32 = 0.1;
/// So many copies look even. With fewer, a thin line is seen as many lines.
const COPIES: usize = 32;
/// A smear has about this many pixels at most, so that it is made fast.
const MOST_PIXELS: f32 = 250_000.0;
/// How many threads make a smear.
const THREADS: u32 = 4;

/// One object as it is seen on the label.
pub struct Seen {
    pub area: Area,
    pub picture: Picture,
    /// How far the object is turned since its picture was drawn.
    pub turned: i32,
    pub opacity: f32,
}

/// The way of a movement: in widths and heights of the label, and in degrees.
#[derive(Clone, Copy, Default)]
pub struct Way {
    pub x: f32,
    pub y: f32,
    pub degrees: f32,
}

/// Pixels of a picture, straight (not premultiplied) RGBA.
fn blank(width: u32, height: u32) -> Vec<u8> {
    vec![0; width as usize * height as usize * 4]
}

fn picture_of(width: u32, height: u32, pixels: Vec<u8>) -> Picture {
    Picture {
        width,
        height,
        pixels: pixels.into(),
    }
}

/// The whole label as one picture, as fine as the printer draws: the pictures of
/// its objects are not finer. `width_mm` and `height_mm` are those of the label.
pub fn label_picture(width_mm: f32, height_mm: f32, corner_mm: f32, seen: &[Seen]) -> Picture {
    let longest = width_mm.max(height_mm);
    // Points of the picture per millimetre.
    let scale = DOTS_PER_MM.min(LONGEST / longest);
    let width = (width_mm * scale).round().max(1.0) as u32;
    let height = (height_mm * scale).round().max(1.0) as u32;
    let corner = corner_mm * scale;
    let mut pixels = blank(width, height);
    // The white label with its round corners.
    for (i, pixel) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let x = (i as u32 % width) as f32 + 0.5;
        let y = (i as u32 / width) as f32 + 0.5;
        // How far the point is beyond the middle of the corner's circle.
        let beyond_x = (corner - x).max(x - (width as f32 - corner)).max(0.0);
        let beyond_y = (corner - y).max(y - (height as f32 - corner)).max(0.0);
        if beyond_x.hypot(beyond_y) <= corner {
            pixel.fill(255);
        }
    }
    for object in seen {
        paint(&mut pixels, width, height, object, scale);
    }
    picture_of(width, height, pixels)
}

/// Lays the picture of an object on the pixels of the label.
fn paint(pixels: &mut [u8], width: u32, height: u32, object: &Seen, scale: f32) {
    let [left, top, wide, high] = dot_box(&object.area, scale);
    let picture = &object.picture;
    let rows = (top.max(0.0) as u32)..((top + high).ceil() as u32).min(height);
    for y in rows {
        for x in (left.max(0.0) as u32)..((left + wide).ceil() as u32).min(width) {
            // Where in the box, from 0 to 1, and from that where in its picture.
            let a = (x as f32 + 0.5 - left) / wide;
            let b = (y as f32 + 0.5 - top) / high;
            if !(0.0..1.0).contains(&a) || !(0.0..1.0).contains(&b) {
                continue;
            }
            let (a, b) = match object.turned.rem_euclid(360) {
                90 => (b, 1.0 - a),
                180 => (1.0 - a, 1.0 - b),
                270 => (1.0 - b, a),
                _ => (a, b),
            };
            let from_x = ((a * picture.width as f32) as u32).min(picture.width - 1);
            let from_y = ((b * picture.height as f32) as u32).min(picture.height - 1);
            let from = (from_y * picture.width + from_x) as usize * 4;
            let dot = &picture.pixels[from..from + 4];
            let cover = f32::from(dot[3]) / 255.0 * object.opacity;
            let to = (y * width + x) as usize * 4;
            for channel in 0..3 {
                let under = f32::from(pixels[to + channel]);
                let over = f32::from(dot[channel]);
                pixels[to + channel] = (over * cover + under * (1.0 - cover)).round() as u8;
            }
        }
    }
}

/// Where one copy of the picture lies.
#[derive(Clone, Copy)]
struct Placed {
    shift: (f32, f32),
    sin: f32,
    cos: f32,
}

/// Adds all copies of the picture to the pixels of the smear, from the row
/// `first_row` on. `smear` is its width and height, and how fine it is. For each
/// pixel: the greys, weighed by how much they cover, and the cover. A label has
/// no colours, and whole numbers are fast.
fn add_up(
    sums: &mut [[u32; 2]],
    first_row: u32,
    (smear_width, smear_height, fine): (u32, u32, f32),
    picture: &Picture,
    copies: &[Placed],
) {
    let (width, height) = (picture.width as f32, picture.height as f32);
    for (i, sums) in sums.chunks_exact_mut(smear_width as usize).enumerate() {
        let row = first_row + i as u32;
        for &Placed { shift, sin, cos } in copies {
            // Back from the pixels of the smear to the points of the picture: from
            // the middle, without the shift and the turn of this copy.
            let x = (0.5 - smear_width as f32 / 2.0) / fine - shift.0;
            let y = (row as f32 + 0.5 - smear_height as f32 / 2.0) / fine - shift.1;
            let mut from_x = x * cos + y * sin + width / 2.0;
            let mut from_y = y * cos - x * sin + height / 2.0;
            // The way from one pixel of the smear to the next one.
            let (next_x, next_y) = (cos / fine, -sin / fine);
            for sum in sums.iter_mut() {
                if from_x >= 0.0 && from_x < width && from_y >= 0.0 && from_y < height {
                    let from = (from_y as usize * picture.width as usize + from_x as usize) * 4;
                    let cover = u32::from(picture.pixels[from + 3]);
                    sum[0] += u32::from(picture.pixels[from]) * cover;
                    sum[1] += cover;
                }
                from_x += next_x;
                from_y += next_y;
            }
        }
    }
}

/// The picture smeared over a part of its way. It is put in the place of the
/// label, and is bigger on all sides by `margin`, in parts of the label's width
/// and height.
pub fn smeared(picture: &Picture, way: Way) -> (Picture, (f32, f32)) {
    let (width, height) = (picture.width as f32, picture.height as f32);
    let margin = PART * width.hypot(height);
    // Half as fine is enough for a blur.
    let area = (width + 2.0 * margin) * (height + 2.0 * margin);
    let fine = (MOST_PIXELS / area).sqrt().min(0.5);
    let smear_width = ((width + 2.0 * margin) * fine).round().max(1.0) as u32;
    let smear_height = ((height + 2.0 * margin) * fine).round().max(1.0) as u32;

    // The shift and the turn of each copy: from half the part before the label to
    // half of it after.
    let copies: [Placed; COPIES] = std::array::from_fn(|i| {
        let part = PART * (i as f32 / (COPIES - 1) as f32 - 0.5);
        let (sin, cos) = (part * way.degrees).to_radians().sin_cos();
        Placed {
            shift: (part * way.x * width, part * way.y * height),
            sin,
            cos,
        }
    });
    let mut sums = vec![[0_u32; 2]; smear_width as usize * smear_height as usize];
    // Each thread adds up a band of the rows, so that the blur is soon there.
    let band = smear_height.div_ceil(THREADS);
    thread::scope(|scope| {
        let bands = sums.chunks_mut((smear_width * band) as usize);
        for (i, sums) in bands.enumerate() {
            let smear = (smear_width, smear_height, fine);
            let first_row = i as u32 * band;
            scope.spawn(move || add_up(sums, first_row, smear, picture, &copies));
        }
    });
    let count = COPIES as u32;
    let pixels = sums
        .iter()
        .flat_map(|&[grey, cover]| {
            let grey = ((grey + cover / 2) / cover.max(1)) as u8;
            let alpha = ((cover + count / 2) / count) as u8;
            [grey, grey, grey, alpha]
        })
        .collect();
    (
        picture_of(smear_width, smear_height, pixels),
        (margin / width, margin / height),
    )
}
