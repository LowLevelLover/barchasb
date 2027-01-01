//! Fonts and text drawing.

use std::collections::BTreeSet;

use cosmic_text::{
    Attrs, Buffer, CacheKeyFlags, Color, DecorationSpan, Family, FontSystem, LayoutGlyph,
    LayoutRun, Metrics, PhysicalGlyph, Renderer, Shaping, Style, SwashCache, UnderlineStyle,
    fontdb, render_decoration,
};

use crate::bitmap::{Bitmap, DOTS_PER_INCH};
use crate::label::{Align, Background, Text, VerticalAlign, Wrap};
use crate::numbers::{is_persian_number, keep_numbers_in_order};

/// The smallest size text is shrunk to.
const SMALLEST_SIZE_PT: f32 = 4.0;
/// Each try to make text fit keeps this much of the font size.
const SHRINK: f32 = 0.95;
/// Line height as a multiple of the font size. Dastkhat's letters and accents
/// are 1.56 times the font size high, so a smaller value lets them leave the box.
const LINE_HEIGHT: f32 = 1.6;
/// Empty space at the left and right of the box, as a multiple of the font size.
/// Some letters, such as "آ" and "j", reach past their own width.
const SIDE_SPACE: f32 = 0.1;
/// The same for italic: slanted letters reach further to the side.
const ITALIC_SIDE_SPACE: f32 = 0.35;

/// A text that was made smaller to fit its box.
#[derive(Debug, Clone, Copy)]
pub struct Shrunk {
    pub from_pt: f32,
    pub to_pt: f32,
}

/// The built-in fonts and the installed fonts. Slow, so call it once.
pub fn load_fonts() -> FontSystem {
    // The built-in fonts go first, so they win over installed copies.
    let mut db = fontdb::Database::new();
    db.load_font_data(include_bytes!("../assets/fonts/Dastkhat-Regular.ttf").to_vec());
    db.load_font_data(include_bytes!("../assets/fonts/Dastkhat-Bold.ttf").to_vec());
    db.load_system_fonts();
    // A fixed language, so every computer draws the same label.
    FontSystem::new_with_locale_and_db("en-US".to_string(), db)
}

/// The names of all fonts that a text can use, sorted, each once.
pub fn font_names(fonts: &FontSystem) -> Vec<String> {
    let names: BTreeSet<String> = fonts
        .db()
        .faces()
        .filter_map(|face| face.families.first())
        .map(|(name, _language)| name.clone())
        .collect();
    names.into_iter().collect()
}

/// Draws the text so that it fills the bitmap, smaller if needed to fit. Then
/// both sizes are given back.
pub fn draw_text(
    bitmap: &mut Bitmap,
    text: &Text,
    fonts: &mut FontSystem,
) -> Result<Option<Shrunk>, String> {
    let shrunk = draw_letters(bitmap, text, fonts)?;
    match text.background {
        Background::None => {}
        Background::White => bitmap.hide_all(),
        Background::Black => {
            bitmap.hide_all();
            bitmap.invert();
        }
    }
    Ok(shrunk)
}

/// Draws the letters and the underline in black.
fn draw_letters(
    bitmap: &mut Bitmap,
    text: &Text,
    fonts: &mut FontSystem,
) -> Result<Option<Shrunk>, String> {
    let attrs = font_attrs(text, fonts)?;
    if text.text.is_empty() {
        return Ok(None);
    }
    let width = bitmap.width as f32;
    let height = bitmap.height as f32;

    let buffer = fit_text(text, &attrs, width, height, fonts)?;
    let size = buffer.metrics().font_size;

    let free_height = height - text_height(&buffer);
    let shift_down = match text.vertical_align {
        VerticalAlign::Top => 0.0,
        VerticalAlign::Middle => free_height / 2.0,
        VerticalAlign::Bottom => free_height,
    };

    let left = size * side_space(text);
    let line_width = width - 2.0 * left;
    let top = shift_down + missing_height(&buffer) / 2.0;
    let mut cache = SwashCache::new();
    let mut runs = buffer.layout_runs().peekable();
    while let Some(line) = runs.next() {
        let wrapped = runs.peek().is_some_and(|next| next.line_i == line.line_i);
        let justified = (text.align == Some(Align::Justify) && wrapped)
            .then(|| justify_line(&line, line_width))
            .flatten();
        let (glyphs, decorations) = match &justified {
            Some((glyphs, decorations)) => (glyphs.as_slice(), decorations.as_slice()),
            None => (line.glyphs, line.decorations),
        };
        let origin = (left, top + line.line_y);
        for glyph in glyphs {
            let glyph = glyph.physical(origin, 1.0);
            cache.with_pixels(
                fonts,
                glyph.cache_key,
                Color::rgb(0, 0, 0),
                |x, y, color| {
                    // The alpha says how much of the dot the letter covers.
                    bitmap.darken(glyph.x + x, glyph.y + y, color.a());
                },
            );
        }
        let mut underline = Underline {
            bitmap,
            origin: (left.round() as i32, top.round() as i32),
        };
        let decorated = LayoutRun {
            glyphs,
            decorations,
            ..line
        };
        render_decoration(&mut underline, &decorated, Color::rgb(0, 0, 0));
    }
    let smaller = size < points_to_dots(text.size_pt);
    Ok(smaller.then_some(Shrunk {
        from_pt: text.size_pt,
        to_pt: size * 72.0 / DOTS_PER_INCH,
    }))
}

/// Draws the underline of a line of text. The letters are not drawn with it.
struct Underline<'a> {
    bitmap: &'a mut Bitmap,
    /// The dot of the bitmap where the text begins.
    origin: (i32, i32),
}

impl Renderer for Underline<'_> {
    fn rectangle(&mut self, x: i32, y: i32, width: u32, height: u32, _color: Color) {
        let (left, top) = self.origin;
        self.bitmap
            .fill_black(left + x, top + y, width as i32, height as i32);
    }

    fn glyph(&mut self, _glyph: PhysicalGlyph, _color: Color) {}
}

/// Finds the wanted font, or says that it is not there.
fn font_attrs<'a>(text: &'a Text, fonts: &mut FontSystem) -> Result<Attrs<'a>, String> {
    let mut face = find_face(text, Style::Normal, fonts)
        .ok_or_else(|| format!("needs the font \"{}\", which is not available.", text.font))?;
    if text.italic
        && let Some(italic) = find_face(text, Style::Italic, fonts)
        && has_letters(&italic, &text.text, fonts)
    {
        face = italic;
    }

    // cosmic-text silently takes another font if the family does not have the
    // weight asked for. So ask for the nearest one it has.
    let mut attrs = Attrs::new()
        .family(Family::Name(&text.font))
        .weight(face.weight)
        .stretch(face.stretch)
        .style(face.style);
    if text.italic && face.style == Style::Normal {
        // The upright letters are slanted.
        attrs = attrs.cache_key_flags(CacheKeyFlags::FAKE_ITALIC);
    }
    if text.underline {
        attrs = attrs.underline(UnderlineStyle::Single);
    }
    Ok(attrs)
}

/// The font of the family that is nearest to the weight and the style.
fn find_face(text: &Text, style: Style, fonts: &FontSystem) -> Option<fontdb::FaceInfo> {
    let query = fontdb::Query {
        families: &[Family::Name(&text.font)],
        weight: fontdb::Weight(text.weight),
        style,
        ..Default::default()
    };
    let id = fonts.db().query(&query)?;
    fonts.db().face(id).cloned()
}

/// Whether the font has every letter and digit of the text. Many italic fonts
/// have no Persian ones.
fn has_letters(face: &fontdb::FaceInfo, text: &str, fonts: &mut FontSystem) -> bool {
    let Some(font) = fonts.get_font(face.id, face.weight) else {
        return false;
    };
    let charmap = font.as_swash().charmap();
    text.chars()
        .filter(|c| c.is_alphanumeric())
        .all(|c| charmap.map(c) != 0)
}

/// Breaks the text into lines, at the largest size that fits the box.
fn fit_text(
    text: &Text,
    attrs: &Attrs,
    width: f32,
    height: f32,
    fonts: &mut FontSystem,
) -> Result<Buffer, String> {
    let smallest = points_to_dots(SMALLEST_SIZE_PT);
    // Never below 1 dot: cosmic-text crashes on a size of 0.
    let mut size = points_to_dots(text.size_pt).min(height).max(1.0);
    loop {
        let line_width = width - 2.0 * size * side_space(text);
        let buffer = lay_out(text, attrs, size, line_width, fonts);
        if fits(&buffer, line_width, height) {
            return Ok(buffer);
        }
        if size <= smallest {
            return Err(format!(
                "does not fit in its box, even at {SMALLEST_SIZE_PT} pt. Make the box bigger."
            ));
        }
        size = (size * SHRINK).max(smallest);
    }
}

/// Breaks the text into lines for one font size.
fn lay_out(text: &Text, attrs: &Attrs, size: f32, width: f32, fonts: &mut FontSystem) -> Buffer {
    let align = text.align.and_then(|align| match align {
        Align::Left => Some(cosmic_text::Align::Left),
        Align::Center => Some(cosmic_text::Align::Center),
        Align::Right => Some(cosmic_text::Align::Right),
        // Laid out in the paragraph's own direction, then justified per wrapped line.
        Align::Justify => None,
    });
    let line_height = size * LINE_HEIGHT * text.line_spacing;
    let mut buffer = Buffer::new(fonts, Metrics::new(size, line_height));
    buffer.set_wrap(match text.wrap {
        Wrap::Words => cosmic_text::Wrap::Word,
        Wrap::Letters => cosmic_text::Wrap::Glyph,
        Wrap::None => cosmic_text::Wrap::None,
    });
    buffer.set_size(Some(width), None);
    let content = keep_numbers_in_order(&text.text);
    buffer.set_text(&content, attrs, Shaping::Advanced, align);
    // cosmic-text puts a line without letters on the left. A Persian number
    // belongs on the right. Only its place changes, not the order of its parts.
    if align.is_none() {
        for line in &mut buffer.lines {
            if is_persian_number(line.text()) {
                line.set_align(Some(cosmic_text::Align::Right));
            }
        }
    }
    buffer.shape_until_scroll(fonts, false);
    buffer
}

/// Stretches the spaces between the words of one wrapped line so that its ends
/// reach both sides of `width`.
fn justify_line(line: &LayoutRun, width: f32) -> Option<(Vec<LayoutGlyph>, Vec<DecorationSpan>)> {
    let is_space = |glyph: &LayoutGlyph| {
        line.text
            .get(glyph.start..glyph.end)
            .is_some_and(|part| !part.is_empty() && part.chars().all(char::is_whitespace))
    };
    let first = line.glyphs.iter().position(|glyph| !is_space(glyph))?;
    let last = line.glyphs.iter().rposition(|glyph| !is_space(glyph))?;
    let spaces = (first + 1..last)
        .filter(|&index| is_space(&line.glyphs[index]))
        .count();
    if spaces == 0 {
        return None;
    }

    let mut glyphs = line.glyphs[..=last].to_vec();
    // A wrapped line of Persian digits was put on the right by `lay_out`; move
    // it back to the left before stretching it across the whole width.
    if !line.rtl && glyphs[0].x > 0.0 {
        let shift = glyphs[0].x;
        for glyph in &mut glyphs {
            glyph.x -= shift;
        }
    }

    let extra = if line.rtl {
        glyphs[last].x
    } else {
        width - (glyphs[last].x + glyphs[last].w)
    };
    if extra <= 0.0 {
        return None;
    }

    let per_space = extra / spaces as f32;
    let mut shift = 0.0;
    for (index, glyph) in glyphs.iter_mut().enumerate() {
        let expand = index > first && index < last && is_space(glyph);
        if line.rtl {
            if expand {
                shift += per_space;
                glyph.w += per_space;
            }
            glyph.x -= shift;
        } else {
            glyph.x += shift;
            if expand {
                glyph.w += per_space;
                shift += per_space;
            }
        }
    }

    let kept = glyphs.len();
    let decorations = line
        .decorations
        .iter()
        .map(|span| DecorationSpan {
            glyph_range: span.glyph_range.start.min(kept)..span.glyph_range.end.min(kept),
            ..span.clone()
        })
        .collect();
    Some((glyphs, decorations))
}

fn fits(buffer: &Buffer, width: f32, height: f32) -> bool {
    buffer.layout_runs().all(|line| line.line_w <= width) && text_height(buffer) <= height
}

/// The height of all lines. The line spacing changes only the room between them.
fn text_height(buffer: &Buffer) -> f32 {
    let lines: f32 = buffer.layout_runs().map(|line| line.line_height).sum();
    lines + missing_height(buffer)
}

/// How much higher a line is without the line spacing. Below 0 for a spacing
/// above 1.
fn missing_height(buffer: &Buffer) -> f32 {
    let metrics = buffer.metrics();
    metrics.font_size * LINE_HEIGHT - metrics.line_height
}

fn side_space(text: &Text) -> f32 {
    if text.italic {
        ITALIC_SIDE_SPACE
    } else {
        SIDE_SPACE
    }
}

fn points_to_dots(points: f32) -> f32 {
    points * DOTS_PER_INCH / 72.0
}
