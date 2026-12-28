//! SVG files: drawings made of shapes, which are sharp in every size.

use std::sync::OnceLock;

use image::{DynamicImage, GrayImage, RgbaImage};
use resvg::tiny_skia::{Color, Pixmap, Transform};
use resvg::usvg::{
    Fill, Group, ImageHrefResolver, ImageKind, Node, Options, Paint, Resolvers, Stroke, Tree,
    roxmltree,
};

use crate::image::{Opened, damaged, open};

/// The most dots that the picture of one tile of a pattern may have. Each dot
/// takes 4 bytes, so it is 400 MB.
const MOST_TILE_DOTS: f32 = 100_000_000.0;

/// Whether the file is an SVG: a text with an `<svg` element.
pub(crate) fn is_svg(file: &[u8]) -> bool {
    std::str::from_utf8(file).is_ok_and(|text| text.contains("<svg"))
}

/// Reads an SVG file.
pub(crate) fn read_svg(file: &[u8]) -> Result<Tree, String> {
    let text = std::str::from_utf8(file).map_err(damaged)?;
    // Many SVG files have a DOCTYPE.
    let options = roxmltree::ParsingOptions {
        allow_dtd: true,
        ..Default::default()
    };
    let document = roxmltree::Document::parse_with_options(text, options).map_err(damaged)?;
    // There are no fonts for it, so its words would be missing on the label.
    if document
        .descendants()
        .any(|node| node.is_element() && node.tag_name().name() == "text")
    {
        return Err(
            "has an SVG picture with text in it. Save it with the text as paths.".to_string(),
        );
    }
    let wrong = OnceLock::new();
    let by_bytes = ImageHrefResolver::default_data_resolver();
    // It must not reach other files. Pictures inside it, as `data:`, stay.
    let mut resolvers = Resolvers::default();
    resolvers.image_href.resolve_string = Box::new(|_, _, _| None);
    // A picture inside must be good too. Else it is missing without a word, or
    // it takes all the memory.
    resolvers.image_href.resolve_data = Box::new(|_, file, options, resolvers| match open(&file) {
        // Not `by_bytes`: it would read every level of SVGs in SVGs twice.
        Ok(Opened::Svg(tree)) => Some(ImageKind::SVG(*tree)),
        // The SVG can call the kind wrong. For "text/plain" the library goes
        // by the bytes.
        Ok(Opened::Pixels(_)) => by_bytes("text/plain", file, options, resolvers),
        Err(message) => {
            // The first message is enough.
            let _ = wrong.set(message);
            None
        }
    });
    let tree = Tree::from_xmltree(&document, &Options::default(), &resolvers).map_err(damaged)?;
    match wrong.get() {
        Some(message) => Err(message.clone()),
        None => Ok(tree),
    }
}

/// Draws the SVG on white, exactly as big as asked for.
pub(crate) fn draw_svg(tree: &Tree, width: u32, height: u32) -> Result<GrayImage, String> {
    let too_big = || damaged(format!("{width}x{height}"));
    let size = tree.size();
    let scale = Transform::from_scale(width as f32 / size.width(), height as f32 / size.height());
    // The library draws each tile of a pattern as a picture of its own, also
    // what is never seen. Without memory for it the program ends.
    if biggest_tile(tree.root(), scale) > MOST_TILE_DOTS {
        return Err(too_big());
    }
    let mut pixmap = Pixmap::new(width, height).ok_or_else(too_big)?;
    pixmap.fill(Color::WHITE);
    resvg::render(tree, scale, &mut pixmap.as_mut());
    // A pixmap holds each colour multiplied by how solid its dot is. On white
    // every dot is solid, so these are the plain colours of a picture.
    let picture = RgbaImage::from_raw(width, height, pixmap.take()).ok_or_else(too_big)?;
    Ok(DynamicImage::from(picture).into_luma8())
}

/// The dots of the biggest tile of a pattern, when the group is drawn at `scale`.
fn biggest_tile(group: &Group, scale: Transform) -> f32 {
    let mut biggest: f32 = 0.0;
    for node in group.children() {
        match node {
            Node::Path(path) => {
                let at = scale.pre_concat(path.abs_transform());
                let paints = [
                    path.fill().map(Fill::paint),
                    path.stroke().map(Stroke::paint),
                ];
                for paint in paints {
                    let Some(Paint::Pattern(pattern)) = paint else {
                        continue;
                    };
                    let (x, y) = at.pre_concat(pattern.transform()).get_scale();
                    let tile = pattern.rect().width() * x * pattern.rect().height() * y;
                    // A tile can have patterns too, drawn at the scale of the tile.
                    let inside = biggest_tile(pattern.root(), Transform::from_scale(x, y));
                    biggest = biggest.max(tile).max(inside);
                }
            }
            // Masks and SVG pictures inside are drawn at the scale of their node.
            _ => node.subroots(|inner| {
                let at = scale.pre_concat(node.abs_transform());
                biggest = biggest.max(biggest_tile(inner, at));
            }),
        }
        if let Node::Group(group) = node {
            biggest = biggest.max(biggest_tile(group, scale));
        }
    }
    biggest
}
