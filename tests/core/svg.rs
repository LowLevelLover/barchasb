//! SVG pictures in image objects. The test pictures are made here.

use std::fs;
use std::path::Path;

use barchasb::bitmap::{Bitmap, mm_to_dots};
use barchasb::image::read_picture;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::Value;

use crate::helpers::*;

const WIDE: Box4 = [10.0, 10.0, 40.0, 20.0];
const SQUARE: Box4 = [10.0, 10.0, 20.0, 20.0];
const STYLES: [&str; 3] = ["sharp", "smooth", "dots"];
const WITH_TEXT: &str = "has an SVG picture with text in it. Save it with the text as paths.";
const DAMAGED: &str = "has a damaged or too big picture. (";

/// An SVG file of 100 x 100 with `inside` in it.
fn svg(inside: &str) -> String {
    sized("viewBox=\"0 0 100 100\"", inside)
}

/// An SVG file whose first element has these attributes.
fn sized(attributes: &str, inside: &str) -> String {
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" \
         xmlns:xlink=\"http://www.w3.org/1999/xlink\" {attributes}>{inside}</svg>"
    )
}

const BLACK: &str = "<rect x=\"-1000000\" y=\"-1000000\" width=\"3000000\" height=\"3000000\"/>";

fn drawn(area: Box4, file: &str) -> Bitmap {
    draw_alone(image(area, file.as_bytes())).unwrap_or_else(|error| panic!("{error}\n{file}"))
}

fn error_of(file: &[u8]) -> String {
    draw_alone(image(WIDE, file))
        .map(|_| ())
        .expect_err("an error")
}

#[test]
fn a_circle_has_the_dots_of_a_filled_ellipse_at_every_size() {
    let circle = svg("<circle cx=\"50\" cy=\"50\" r=\"50\"/>");
    for mm in [5.0, 20.0, 80.0] {
        let area = [10.0, 10.0, mm, mm];
        let actual = dots(&drawn(area, &circle));
        let wanted = dots(&draw_alone(with(ellipse(area, 0.5), "filled", true)).unwrap());
        assert_eq!(
            (actual.len(), actual[0].len()),
            (wanted.len(), wanted[0].len()),
            "{mm} mm"
        );
        let radius = actual.len() as f32 / 2.0;
        for (y, row) in actual.iter().enumerate() {
            for (x, &black) in row.iter().enumerate() {
                let from_edge = (x as f32 + 0.5 - radius).hypot(y as f32 + 0.5 - radius) - radius;
                assert!(
                    black == wanted[y][x] || from_edge.abs() <= 1.0,
                    "{mm} mm: dot {x}, {y} is {from_edge} dots from the edge"
                );
            }
        }
    }
}

#[test]
fn the_three_styles_and_the_lightness_work_as_for_other_pictures() {
    let black_square = svg("<rect width=\"100\" height=\"100\"/>");
    let grey = svg("<rect width=\"100\" height=\"100\" fill=\"#808080\"/>");
    for style in STYLES {
        let share = |file: &str, lightness: i32| {
            let object = with(image(SQUARE, file.as_bytes()), "style", style);
            black_share(&draw_alone(with(object, "lightness", lightness)).unwrap())
        };
        assert_eq!(share(&black_square, 0), 1.0, "{style}");
        assert_eq!(share(&svg(""), 0), 0.0, "{style}: nothing is white");
        assert!(share(&grey, -100) > share(&grey, 100) + 0.3, "{style}");
    }
    let object = with(image(SQUARE, grey.as_bytes()), "style", "dots");
    let share = black_share(&draw_alone(object).unwrap());
    assert!((share - 0.5).abs() < 0.03, "half grey as dots: {share}");
}

#[test]
fn an_svg_keeps_its_shape_and_is_centred() {
    // Twice as wide as high, in a square box.
    let file = sized("viewBox=\"0 0 200 100\"", BLACK);
    let bitmap = drawn(SQUARE, &sized("width=\"200\" height=\"100\"", BLACK));
    let found = ink(&bitmap).unwrap();
    let side = mm_to_dots(20.0);
    assert!((found.width() - side).abs() <= 1, "{found:?}");
    let height = found.bottom - found.top + 1;
    assert!((height - side / 2).abs() <= 1, "{found:?}");
    assert!((found.top - side / 4).abs() <= 1, "{found:?}");
    assert_same(&drawn(SQUARE, &file), &dots(&bitmap), "viewBox or size");
}

#[test]
fn see_through_parts_are_white() {
    for inside in [
        "",
        "<rect width=\"100\" height=\"100\" fill=\"none\"/>",
        "<rect width=\"100\" height=\"100\" opacity=\"0\"/>",
        "<rect width=\"100\" height=\"100\" fill-opacity=\"0.2\"/>",
    ] {
        assert_eq!(black_share(&drawn(SQUARE, &svg(inside))), 0.0, "{inside}");
    }
}

/// A black PNG, as a full path, and the same path from the folder of the test.
fn black_png() -> (Vec<u8>, String, String) {
    let png = crate::picture::png_of(10, 10, |_, _| 0);
    let path = temp_dir("svg-outside").join("black.png");
    fs::write(&path, &png).unwrap();
    let full = path.to_str().unwrap().to_string();
    // Up to the root from wherever the tests run, then down again.
    let relative = format!("{}{}", "../".repeat(40), full.trim_start_matches('/'));
    assert_eq!(fs::read(Path::new(&relative)).unwrap(), png);
    (png, full, relative)
}

fn picture_of(href: &str) -> String {
    svg(&format!(
        "<image width=\"100\" height=\"100\" href=\"{href}\"/>"
    ))
}

#[test]
fn an_svg_cannot_reach_other_files() {
    let (png, full, relative) = black_png();
    let data = format!("data:image/png;base64,{}", STANDARD.encode(png));
    // Inside the file, a picture is drawn: so the empty ones below say something.
    assert_eq!(black_share(&drawn(SQUARE, &picture_of(&data))), 1.0);
    let nested = |inner: &str| {
        picture_of(&format!(
            "data:image/svg+xml;base64,{}",
            STANDARD.encode(inner)
        ))
    };
    let black = svg("<rect width=\"100\" height=\"100\"/>");
    assert_eq!(black_share(&drawn(SQUARE, &nested(&black))), 1.0);

    let filtered = svg(&format!(
        "<filter id=\"f\" x=\"0\" y=\"0\" width=\"1\" height=\"1\">\
         <feImage href=\"{full}\"/></filter>\
         <rect width=\"100\" height=\"100\" fill=\"white\" filter=\"url(#f)\"/>"
    ));
    let url = format!("file://{full}");
    for file in [
        picture_of(&full),
        picture_of(&relative),
        picture_of(&url),
        svg(&format!(
            "<image width=\"100\" height=\"100\" xlink:href=\"{full}\"/>"
        )),
        nested(&picture_of(&full)),
        nested(&picture_of(&relative)),
        nested(&picture_of(&url)),
        filtered,
    ] {
        assert_eq!(black_share(&drawn(SQUARE, &file)), 0.0, "{file}");
    }
}

/// Programs that write SVG files do not always call a picture inside by its kind.
#[test]
fn a_picture_inside_is_drawn_also_when_the_svg_calls_its_kind_wrong() {
    use crate::picture::{file_of, grey, png_of};
    let png = png_of(10, 10, |_, _| 0);
    let jpeg = file_of(grey(10, 10, |_, _| 0), image::ImageFormat::Jpeg);
    for (kind, file) in [
        ("image/jpeg", &png),
        ("application/octet-stream", &png),
        ("image/png", &jpeg),
        ("application/octet-stream", &jpeg),
    ] {
        let data = format!("data:{kind};base64,{}", STANDARD.encode(file));
        assert_eq!(
            black_share(&drawn(SQUARE, &picture_of(&data))),
            1.0,
            "{} bytes called {kind}",
            file.len()
        );
    }
}

#[test]
fn an_svg_with_text_says_why_it_is_not_drawn() {
    for inside in [
        "<text x=\"10\" y=\"50\">Saffron</text>",
        "<defs><text id=\"t\">Saffron</text></defs><rect width=\"9\" height=\"9\"/>",
        "<g><g><text/></g></g>",
        "<switch><text>Saffron</text></switch>",
    ] {
        let file = svg(inside);
        assert_eq!(error_of(file.as_bytes()), WITH_TEXT, "{inside}");
        assert_eq!(read_picture(file.as_bytes()).unwrap_err(), WITH_TEXT);
    }
    let prefixed = "<s:svg xmlns:s=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 9 9\">\
                    <svg/><s:text>a</s:text></s:svg>";
    assert_eq!(error_of(prefixed.as_bytes()), WITH_TEXT);
    // The word alone is no text.
    let file = svg("<!-- <text>no</text> --><rect id=\"text\" width=\"100\" height=\"100\"/>");
    assert_eq!(black_share(&drawn(SQUARE, &file)), 1.0);
}

#[test]
fn the_usual_start_of_an_svg_file_is_read() {
    let body = sized(
        "width=\"40mm\" height=\"20mm\" viewBox=\"0 0 40 20\"",
        "<rect width=\"40\" height=\"20\"/>",
    );
    let declaration = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\"?>\n";
    let doctype = "<!DOCTYPE svg PUBLIC \"-//W3C//DTD SVG 1.1//EN\" \
                   \"http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd\">\n";
    // A DOCTYPE with its own entity, as some programs write it.
    let entity = "<!DOCTYPE svg [ <!ENTITY black \"#000000\"> ]>\n";
    for file in [
        format!("\u{feff}{body}"),
        format!("\u{feff}{declaration}{body}"),
        format!("{declaration}<!-- Made by hand. -->\n{doctype}{body}"),
        format!(
            "{declaration}{entity}{}",
            sized(
                "viewBox=\"0 0 2 1\"",
                "<rect width=\"2\" height=\"1\" fill=\"&black;\"/>"
            )
        ),
        format!("  \n{body}\n"),
    ] {
        assert_eq!(black_share(&drawn(WIDE, &file)), 1.0, "{file}");
    }
}

#[test]
fn the_size_of_an_svg_gives_its_shape() {
    for (attributes, wanted) in [
        ("width=\"300\" height=\"150\"", 2.0),
        ("viewBox=\"0 0 300 150\"", 2.0),
        ("viewBox=\"0 0 0.5 0.25\"", 2.0),
        ("viewBox=\"5 5 10 40\"", 0.25),
        ("width=\"4cm\" height=\"1cm\"", 4.0),
    ] {
        let file = sized(attributes, BLACK);
        let picture = read_picture(file.as_bytes()).unwrap();
        assert!(
            (picture.width / picture.height - wanted).abs() < 0.001,
            "{attributes}: {} x {}",
            picture.width,
            picture.height
        );
        assert_eq!(picture.data, STANDARD.encode(&file), "{attributes}");
    }
}

#[test]
fn an_extreme_shape_is_still_drawn() {
    for attributes in ["viewBox=\"0 0 100000 1\"", "viewBox=\"0 0 1 100000\""] {
        let file = sized(attributes, BLACK);
        for style in STYLES {
            let object = with(image(WIDE, file.as_bytes()), "style", style);
            let bitmap = draw_alone(object).unwrap();
            assert!(ink(&bitmap).is_some(), "{style} {attributes}: nothing");
        }
    }
    // A huge size in the file costs no memory: it is drawn as big as the box.
    let huge = sized(
        "width=\"1000000000\" height=\"500000000\"",
        "<rect width=\"100%\" height=\"100%\"/>",
    );
    assert_eq!(black_share(&drawn(WIDE, &huge)), 1.0);
}

#[test]
fn a_broken_svg_is_a_clear_error() {
    let good = svg(BLACK);
    for file in [
        sized("width=\"0\" height=\"0\"", BLACK),
        sized("width=\"-5\" height=\"10\"", BLACK),
        good[..good.len() - 4].to_string(),
        "<svg".to_string() + " xmlns=\"http://www.w3.org/2000/svg\"><rect></svg>",
        "this is <svg no XML".to_string(),
    ] {
        let message = error_of(file.as_bytes());
        assert!(message.starts_with(DAMAGED), "{file}: {message}");
        assert_eq!(
            read_picture(file.as_bytes()).unwrap_err(),
            message,
            "{file}"
        );
    }
}

/// What the object holds, for the tests of the label file.
pub fn square_svg() -> Vec<u8> {
    svg("<rect width=\"50\" height=\"50\"/>").into_bytes()
}

#[test]
fn an_object_with_an_svg_is_turned_and_flipped_as_any_other() {
    // Black in the top left quarter.
    let object = |field: &str, value: Value| with(image(SQUARE, &square_svg()), field, value);
    let corner = |object: Value| {
        let bitmap = draw_alone(object).unwrap();
        let found = ink(&bitmap).unwrap();
        let middle = bitmap.width as i32 / 2;
        (found.left >= middle - 1, found.top >= middle - 1)
    };
    assert_eq!(corner(object("rotation", 0.into())), (false, false));
    assert_eq!(corner(object("rotation", 90.into())), (true, false));
    assert_eq!(corner(object("flip_vertical", true.into())), (false, true));
}

#[test]
fn a_hostile_svg_is_a_clear_error_and_does_not_end_the_program() {
    // A pattern of 10 x 10 with a black left half, on a rect that fills the picture.
    let pattern = |attributes: &str, on_the_rect: &str| {
        svg(&format!(
            "<pattern id=\"p\" patternUnits=\"userSpaceOnUse\" {attributes}>\
             <rect width=\"5\" height=\"10\"/></pattern>\
             <rect width=\"100\" height=\"100\" fill=\"url(#p)\" {on_the_rect}/>"
        ))
    };
    let small = "width=\"10\" height=\"10\"";
    let usual = drawn(SQUARE, &pattern(small, ""));
    assert!((black_share(&usual) - 0.5).abs() < 0.05, "a usual pattern");

    let inside = |kind: &str, file: &[u8]| {
        picture_of(&format!(
            "data:image/{kind};base64,{}",
            STANDARD.encode(file)
        ))
    };
    let png = crate::picture::png_of(40, 40, |x, y| (x * 6 + y) as u8);
    let claims = crate::picture::png_that_claims(100_000, 100_000);
    let message = |file: &str| {
        let read = read_picture(file.as_bytes()).map(|_| ());
        let drawn = read.and_then(|()| draw_alone(image(SQUARE, file.as_bytes())).map(|_| ()));
        drawn.expect_err(file)
    };
    for file in [
        pattern("width=\"1000000\" height=\"1000000\"", ""),
        pattern(&format!("{small} patternTransform=\"scale(100000)\""), ""),
        pattern(small, "transform=\"scale(100000)\""),
        inside("png", &claims),
        inside("png", &png[..png.len() / 2]),
    ] {
        let message = message(&file);
        assert!(
            message.starts_with("has ") && message.contains("picture"),
            "{file}: {message}"
        );
    }
    let text = svg("<text y=\"50\">Saffron</text>");
    let nested = inside("svg+xml", text.as_bytes());
    assert_eq!(message(&nested), WITH_TEXT);
    // Also one deeper.
    assert_eq!(message(&inside("svg+xml", nested.as_bytes())), WITH_TEXT);
}
