//! Text: Persian, placing in the box, shrinking and fonts.

use barchasb::bitmap::{Bitmap, mm_to_dots};
use barchasb::text::font_names;

use crate::helpers::*;

const WIDE: Box4 = [10.0, 10.0, 80.0, 40.0];

fn ink_of(value: serde_json::Value) -> Ink {
    ink(&draw(value).unwrap()).expect("nothing was drawn")
}

fn black_count(bitmap: &Bitmap) -> usize {
    (0..bitmap.height)
        .flat_map(|y| (0..bitmap.width).map(move |x| (x, y)))
        .filter(|&(x, y)| bitmap.is_black(x, y))
        .count()
}

/// The groups of rows with black dots (lines of text), each as its first row and
/// the row behind its last one.
fn line_rows(bitmap: &Bitmap) -> Vec<(usize, usize)> {
    let used: Vec<bool> = (0..=bitmap.height)
        .map(|y| (0..bitmap.width).any(|x| bitmap.is_black(x, y)))
        .collect();
    let starts = (0..bitmap.height).filter(|&y| used[y] && (y == 0 || !used[y - 1]));
    let ends = (1..=bitmap.height).filter(|&y| !used[y] && used[y - 1]);
    starts.zip(ends).collect()
}

/// How many lines of text there are.
fn line_count(bitmap: &Bitmap) -> usize {
    line_rows(bitmap).len()
}

#[test]
fn persian_letters_are_joined() {
    let joined = ink_of(text(WIDE, "ببب", 40.0));
    // U+200C keeps the letters apart, so they take more room.
    let apart = ink_of(text(WIDE, "ب\u{200c}ب\u{200c}ب", 40.0));
    assert!(
        joined.width() < apart.width(),
        "joined {} dots, apart {} dots",
        joined.width(),
        apart.width()
    );
}

#[test]
fn persian_runs_from_right_to_left() {
    // First tall letters (alef), then a long low line. Right to left, the tall part is on the right.
    let bitmap = draw(text(WIDE, "اااا ــــــــــــ", 30.0)).unwrap();
    let all = ink(&bitmap).unwrap();
    let top_between = |from: i32, to: i32| {
        (all.top..=all.bottom)
            .find(|&y| (from..to).any(|x| bitmap.is_black(x as usize, y as usize)))
            .unwrap()
    };
    let quarter = all.width() / 4;
    let left = top_between(all.left, all.left + quarter);
    let right = top_between(all.right - quarter, all.right + 1);
    assert!(
        right < left,
        "tall letters are not on the right: left top {left}, right top {right}"
    );
}

#[test]
fn without_align_persian_sits_right_and_latin_left() {
    let [x, _, width, _] = WIDE;
    let (start, middle, end) = (
        mm_to_dots(x),
        mm_to_dots(x + width / 2.0),
        mm_to_dots(x + width),
    );
    let near = mm_to_dots(3.0);

    for persian in ["سلام", "سلام ABC 123", "۲۵۰۰۰", "۲۵٬۰۰۰"] {
        let drawn = ink_of(text(WIDE, persian, 20.0));
        assert!(
            end - drawn.right < near && drawn.left > start + near,
            "{persian}: {drawn:?}"
        );
    }
    for latin in ["Hi", "25000", "ABC ۱۲۳"] {
        let drawn = ink_of(text(WIDE, latin, 20.0));
        assert!(
            drawn.left - start < near && drawn.right < middle,
            "{latin}: {drawn:?}"
        );
    }
}

#[test]
fn a_line_of_persian_digits_under_persian_words_sits_right_too() {
    let bitmap = draw(text(WIDE, "قیمت\n۲۵۰۰۰", 20.0)).unwrap();
    let [x, y, width, height] = WIDE;
    let end = mm_to_dots(x + width);
    // The two lines are in the middle of the box: one above its centre, one below.
    let centre = mm_to_dots(y + height / 2.0) as usize;
    for rows in [0..centre, centre..bitmap.height] {
        let right = rows
            .flat_map(|y| (0..bitmap.width).map(move |x| (x, y)))
            .filter(|&(x, y)| bitmap.is_black(x, y))
            .map(|(x, _)| x as i32)
            .max()
            .expect("a line is missing");
        assert!(
            end - right < mm_to_dots(3.0),
            "a line ends {} dots before the edge",
            end - right
        );
    }
}

#[test]
fn align_moves_the_text() {
    for word in ["Hi", "سلام"] {
        let place = |align| ink_of(with(text(WIDE, word, 20.0), "align", align));
        let (left, center, right) = (place("left"), place("center"), place("right"));
        assert!(
            left.right < center.left && center.right < right.left,
            "{word}"
        );

        let [x, _, width, _] = WIDE;
        let off_centre = (center.left + center.right) / 2 - mm_to_dots(x + width / 2.0);
        assert!(
            off_centre.abs() < mm_to_dots(2.0),
            "{word} is {off_centre} dots off centre"
        );
    }
}

#[test]
fn vertical_align_moves_the_text_and_middle_is_the_default() {
    let base = text(WIDE, "Hi", 20.0);
    let place = |vertical| ink_of(with(base.clone(), "vertical_align", vertical));
    let (top, middle, bottom) = (place("top"), place("middle"), place("bottom"));

    assert!(top.bottom < middle.top && middle.bottom < bottom.top);
    let [_, y, _, height] = WIDE;
    assert!(top.top - mm_to_dots(y) < mm_to_dots(5.0), "top: {top:?}");
    assert!(
        mm_to_dots(y + height) - bottom.bottom < mm_to_dots(5.0),
        "bottom: {bottom:?}"
    );
    assert_eq!(ink_of(base).top, middle.top);
    for drawn in [top, middle, bottom] {
        drawn.assert_inside(WIDE);
    }
}

#[test]
fn text_that_is_too_big_shrinks_and_stays_in_its_box() {
    let area = [30.0, 20.0, 40.0, 15.0];
    let sentence = "Fresh roasted coffee beans from the mountains, keep them in a cool dry place";
    let persian = "قهوه تازه برشته شده از کوهستان، در جای خشک و خنک نگه دارید ۱۲۳۴۵";
    let long_word = "Supercalifragilisticexpialidocious";

    for (content, size_pt) in [
        (sentence, 30.0),
        (persian, 30.0),
        (long_word, 40.0),
        ("Ag گچ", 1000.0),
        ("مُحَمَّدٌ ggjy", 200.0),
    ] {
        for vertical in ["top", "middle", "bottom"] {
            let value = with(text(area, content, size_pt), "vertical_align", vertical);
            ink_of(value).assert_inside(area);
        }
    }
}

#[test]
fn every_line_is_shown() {
    // At 40 pt only one line fits in 30 mm, so the text must shrink to show all six.
    let area = [10.0, 10.0, 50.0, 30.0];
    let bitmap = draw(text(area, "1\n2\n3\n4\n5\n6", 40.0)).unwrap();
    assert_eq!(line_count(&bitmap), 6);
    ink(&bitmap).unwrap().assert_inside(area);
}

#[test]
fn text_that_cannot_fit_is_an_error() {
    for value in [
        text([0.0, 0.0, 10.0, 5.0], &"word ".repeat(500), 20.0),
        text([0.0, 0.0, 5.0, 5.0], &"W".repeat(200), 20.0),
        text([0.0, 0.0, 50.0, 1.0], "a", 20.0),
    ] {
        let message = draw(value).map(|_| ()).unwrap_err();
        assert!(!message.is_empty());
    }
}

#[test]
fn empty_text_and_spaces_draw_nothing() {
    for content in ["", " ", "     ", "\n", "  \n  "] {
        let bitmap = draw(text(WIDE, content, 20.0)).unwrap();
        assert!(ink(&bitmap).is_none(), "{content:?} drew something");
    }
}

#[test]
fn bold_is_heavier_than_regular() {
    let regular = draw(text(WIDE, "Hello سلام", 30.0)).unwrap();
    let bold = draw(with(text(WIDE, "Hello سلام", 30.0), "weight", 700)).unwrap();
    assert!(black_count(&bold) > black_count(&regular));
}

#[test]
fn a_font_that_is_not_available_is_an_error_with_its_name() {
    let value = with(text(WIDE, "Hi", 20.0), "font", "No Such Font");
    let message = draw(value).map(|_| ()).unwrap_err();
    assert!(message.contains("No Such Font"), "{message}");
}

#[test]
fn a_size_that_is_not_above_zero_is_an_error() {
    for size_pt in [0.0, -12.0] {
        assert!(
            draw(text(WIDE, "Hi", size_pt)).is_err(),
            "size_pt {size_pt} was accepted"
        );
    }
}

#[test]
fn marks_above_and_below_stay_inside_the_box() {
    // Alef with madda and damma reaches high, kasra and the tail of ye reach low.
    let area = [20.0, 10.0, 60.0, 20.0];
    let [_, y, _, height] = area;
    for content in ["آُ بِ", "آٌ گُلِ مُحَمَّدٍ ي"] {
        // 20 pt fits as it is, 200 pt must shrink until the line is as high as the box.
        for size_pt in [20.0, 200.0] {
            for vertical in ["top", "middle", "bottom"] {
                let value = with(text(area, content, size_pt), "vertical_align", vertical);
                let drawn = ink_of(value);
                assert!(
                    drawn.top >= mm_to_dots(y) - 1 && drawn.bottom <= mm_to_dots(y + height) + 1,
                    "{content} {size_pt} pt {vertical}: {drawn:?}"
                );
            }
        }
    }
}

#[test]
fn a_box_thinner_than_one_dot_is_an_error() {
    // 0.01 mm is above 0, so the label file is accepted, but it is 0 dots.
    for area in [[0.0, 0.0, 50.0, 0.01], [0.0, 0.0, 0.01, 10.0]] {
        assert!(draw(text(area, "a", 10.0)).is_err(), "{area:?}");
    }
}

#[test]
fn text_at_the_label_edge_keeps_all_its_dots() {
    // These glyphs reach sideways, so at the edge of the label they were cut off.
    for content in ["آ", "j", "آب"] {
        for align in ["left", "right"] {
            // The same box in the middle, at the left edge and at the right edge.
            let dots = |x| {
                let value = text([x, 5.0, 50.0, 40.0], content, 60.0);
                black_count(&draw(with(value, "align", align)).unwrap())
            };
            let middle = dots(25.0);
            assert_eq!(dots(0.0), middle, "{content} {align}: cut at the left edge");
            assert_eq!(
                dots(50.0),
                middle,
                "{content} {align}: cut at the right edge"
            );
        }
    }
}

/// The columns that have a black dot.
fn used_columns(bitmap: &Bitmap) -> Vec<usize> {
    (0..bitmap.width)
        .filter(|&x| (0..bitmap.height).any(|y| bitmap.is_black(x, y)))
        .collect()
}

#[test]
fn spaced_groups_of_persian_digits_keep_their_order() {
    // A card or phone number is read from left to right: "۱ ۸۸۸۸۸۸" starts with the short group.
    let used = used_columns(&draw(text(WIDE, "۱ ۸۸۸۸۸۸", 30.0)).unwrap());
    // The space between the groups is the widest gap between used columns.
    let gap = used.windows(2).max_by_key(|p| p[1] - p[0]).unwrap();
    let (left, right) = (gap[0] - used[0], used[used.len() - 1] - gap[1]);
    assert!(
        left < right,
        "the groups are swapped: {left} dots, then {right}"
    );
}

#[test]
fn a_persian_number_is_only_moved_to_the_right() {
    for content in ["۰۹۱۲ ۱۲۳ ۴۵۶۷", "-۵۰۰۰", "+۹۸ ۹۱۲"] {
        let without = draw(text(WIDE, content, 30.0)).unwrap();
        let right = draw(with(text(WIDE, content, 30.0), "align", "right")).unwrap();
        let same = (0..without.height)
            .all(|y| (0..without.width).all(|x| without.is_black(x, y) == right.is_black(x, y)));
        assert!(same, "{content} does not look as with align right");
    }
}

#[test]
fn the_minus_sign_of_a_persian_number_stays_on_the_left() {
    let bitmap = draw(text(WIDE, "-۵۰۰۰", 30.0)).unwrap();
    let all = ink(&bitmap).unwrap();
    // The first shape from the left must be the dash: much lower than the digits.
    let used = used_columns(&bitmap);
    let first_end = used.windows(2).find(|p| p[1] > p[0] + 1).unwrap()[0];
    let rows: Vec<usize> = (0..bitmap.height)
        .filter(|&y| (used[0]..=first_end).any(|x| bitmap.is_black(x, y)))
        .collect();
    let dash_height = (rows[rows.len() - 1] - rows[0] + 1) as i32;
    let number_height = all.bottom - all.top + 1;
    assert!(
        dash_height * 4 < number_height,
        "the left shape is {dash_height} dots high, the number {number_height}"
    );
}

/// The object drawn alone: a bitmap that is as big as its box.
fn alone(value: serde_json::Value) -> Bitmap {
    draw_alone(value).unwrap()
}

/// The columns of the black dots, row by row.
fn rows_of(bitmap: &Bitmap) -> Vec<Vec<usize>> {
    (0..bitmap.height)
        .map(|y| {
            (0..bitmap.width)
                .filter(|&x| bitmap.is_black(x, y))
                .collect()
        })
        .collect()
}

/// How far `slanted` leans to the right of `upright`, in degrees. For each row,
/// the move that puts the most dots of the two on each other is found, and a
/// straight line is fitted through these moves.
fn lean_degrees(upright: &Bitmap, slanted: &Bitmap) -> f64 {
    let points: Vec<(f64, f64, f64)> = rows_of(upright)
        .into_iter()
        .zip(rows_of(slanted))
        .enumerate()
        .filter(|(_, (before, after))| !before.is_empty() && !after.is_empty())
        .map(|(y, (before, _))| {
            let on_each_other = |shift: i32| {
                let moved = before.iter().map(|&x| x as i32 + shift);
                moved
                    .filter(|&x| usize::try_from(x).is_ok_and(|x| slanted.is_black(x, y)))
                    .count()
            };
            let shift = (-150..=150).max_by_key(|&s| (on_each_other(s), -s.abs()));
            (y as f64, f64::from(shift.unwrap()), before.len() as f64)
        })
        .collect();
    let weights: f64 = points.iter().map(|p| p.2).sum();
    let mean_y = points.iter().map(|p| p.0 * p.2).sum::<f64>() / weights;
    let mean_shift = points.iter().map(|p| p.1 * p.2).sum::<f64>() / weights;
    let top: f64 = points
        .iter()
        .map(|p| p.2 * (p.0 - mean_y) * (p.1 - mean_shift))
        .sum();
    let bottom: f64 = points.iter().map(|p| p.2 * (p.0 - mean_y).powi(2)).sum();
    // Rows go down, so a lean to the right makes the shift smaller from row to row.
    (-top / bottom).atan().to_degrees()
}

/// Draws the text upright and in italic, in a box in which neither is made
/// smaller.
fn upright_and_italic(value: serde_json::Value, what: &str) -> (Bitmap, Bitmap) {
    let upright = alone(value.clone());
    let italic = alone(with(value, "italic", true));
    let height = |bitmap: &Bitmap| {
        let found = ink(bitmap).unwrap();
        found.bottom - found.top
    };
    let (a, b) = (height(&upright), height(&italic));
    assert!((a - b).abs() <= 1, "{what}: {a} dots high, {b} in italic");
    (upright, italic)
}

/// Checks that italic is the upright text of this font, only slanted.
fn assert_only_slanted(font: &str, content: &str, size_pt: f32) {
    for weight in [400, 700] {
        for align in ["left", "right"] {
            let what = format!("{font}, {content} {weight} {align}");
            // Wide enough for italic, with its larger side space.
            let area = [5.0, 10.0, 100.0, 40.0];
            let value = with(text(area, content, size_pt), "font", font);
            let value = with(with(value, "weight", weight), "align", align);
            let (upright, slanted) = upright_and_italic(value, &what);

            let lean = lean_degrees(&upright, &slanted);
            assert!(
                (13.0..15.0).contains(&lean),
                "{what}: leans {lean:.1} degrees"
            );

            // The same letters: as many black dots in each row.
            let (before, after) = (rows_of(&upright), rows_of(&slanted));
            for (y, (a, b)) in before.iter().zip(&after).enumerate() {
                let (a, b) = (a.len(), b.len());
                assert!(
                    a.abs_diff(b) <= (a / 10).max(6),
                    "{what}, row {y}: {a} dots, {b} in italic"
                );
            }
            let (a, b) = (black_count(&upright), black_count(&slanted));
            assert!(a.abs_diff(b) <= a / 20, "{what}: {a} dots, {b} in italic");
        }
    }
}

#[test]
fn italic_leans_to_the_right_and_keeps_the_font() {
    for content in ["آزمایشی سلام", "Hello jumping", "آ", "j"] {
        assert_only_slanted("Dastkhat", content, 40.0);
    }
}

#[test]
fn an_italic_font_without_the_letters_is_not_used() {
    // DejaVu Sans has Persian letters, its oblique font has none.
    let font = "DejaVu Sans";
    if !with_fonts(|fonts| font_names(fonts)).contains(&font.to_string()) {
        println!("{font} is not installed: not tested");
        return;
    }
    assert_only_slanted(font, "قیمت زعفران گچ", 30.0);

    // It has the Latin ones. They lean by 11 degrees, slanted ones by 14.
    let value = with(text(WIDE, "Abc", 40.0), "font", font);
    let (upright, italic) = upright_and_italic(value, "Abc");
    let lean = lean_degrees(&upright, &italic);
    assert!((9.0..12.5).contains(&lean), "Abc leans {lean:.1} degrees");
}

#[test]
fn italic_bold_is_heavier_than_italic_regular() {
    let base = with(text(WIDE, "Hello سلام", 30.0), "italic", true);
    let regular = black_count(&alone(base.clone()));
    let bold = black_count(&alone(with(base, "weight", 700)));
    assert!(bold > regular, "bold {bold}, regular {regular}");
}

#[test]
fn italic_letters_do_not_reach_the_sides_of_the_box() {
    // The first box fits the text as it is, in the narrow one it shrinks to the width.
    for (area, size_pt) in [(WIDE, 60.0), ([10.0, 10.0, 15.0, 40.0], 200.0)] {
        for content in ["آ", "j", "f", "آزمایشی", "Hello jf", "گچ پژ"] {
            for weight in [400, 700] {
                for align in ["left", "center", "right", "justify"] {
                    let value = with(text(area, content, size_pt), "align", align);
                    let value = with(with(value, "weight", weight), "italic", true);
                    let bitmap = alone(value);
                    let used = used_columns(&bitmap);
                    assert!(
                        used[0] >= 1 && used[used.len() - 1] <= bitmap.width - 2,
                        "{content} {size_pt} pt {weight} {align}: columns {}..{} of {}",
                        used[0],
                        used[used.len() - 1],
                        bitmap.width
                    );
                }
            }
        }
    }
}

/// An underline: the rows that are almost one long black run.
#[derive(Debug)]
struct Stroke {
    top: usize,
    rows: usize,
    left: i32,
    right: i32,
}

/// The groups of rows that have a black run of `length` dots or more.
fn strokes(bitmap: &Bitmap, length: i32) -> Vec<Stroke> {
    let mut found: Vec<Stroke> = Vec::new();
    for y in 0..bitmap.height {
        let (mut run, mut best) = (0, (0, 0, 0));
        for x in 0..bitmap.width {
            run = if bitmap.is_black(x, y) { run + 1 } else { 0 };
            if run > best.0 {
                best = (run, x as i32 - run + 1, x as i32);
            }
        }
        let (run, left, right) = best;
        if run < length {
            continue;
        }
        match found.last_mut() {
            Some(last) if last.top + last.rows == y => {
                last.rows += 1;
                last.left = last.left.min(left);
                last.right = last.right.max(right);
            }
            _ => found.push(Stroke {
                top: y,
                rows: 1,
                left,
                right,
            }),
        }
    }
    found
}

/// Draws a one-line text with and without underline and checks that the line runs
/// under the whole word. Gives the underline.
fn underline_of(value: serde_json::Value, what: &str) -> Stroke {
    let plain = alone(value.clone());
    let word = ink(&plain).unwrap();
    let length = word.width() * 4 / 5;
    assert!(strokes(&plain, length).is_empty(), "{what}: already a line");
    let underlined = alone(with(value, "underline", true));
    let mut found = strokes(&underlined, length);
    assert_eq!(found.len(), 1, "{what}: {found:?}");
    let line = found.pop().unwrap();
    assert!(
        (line.left - word.left).abs() <= 8 && (line.right - word.right).abs() <= 8,
        "{what}: the line {line:?} is not under the word {word:?}"
    );
    let below_the_middle = line.top as i32 > (word.top + word.bottom) / 2;
    assert!(below_the_middle, "{what}: {line:?} {word:?}");
    // The letters are where they were.
    for y in 0..plain.height {
        for x in 0..plain.width {
            assert!(!plain.is_black(x, y) || underlined.is_black(x, y), "{what}");
        }
    }
    line
}

#[test]
fn the_underline_runs_under_the_whole_word_and_stays_in_the_box() {
    for weight in [400, 700] {
        let base = with(text(WIDE, "آزمایش", 20.0), "weight", weight);
        let middle = underline_of(base.clone(), "middle");
        let bottom = underline_of(with(base, "vertical_align", "bottom"), "bottom");
        assert!(
            middle.rows.abs_diff(bottom.rows) <= 1,
            "{middle:?} {bottom:?}"
        );
    }
    // A text that shrinks in a low box.
    for vertical in ["top", "middle", "bottom"] {
        let value = text([10.0, 10.0, 40.0, 8.0], "آزمایش", 100.0);
        underline_of(with(value, "vertical_align", vertical), vertical);
    }
    underline_of(text(WIDE, "Underlined", 20.0), "Latin");
    // Slanted letters reach to the right above, not where the line is: it is as
    // long as under upright ones.
    let value = with(text(WIDE, "آزمایش", 20.0), "underline", true);
    let long = |value: serde_json::Value| {
        let found = strokes(&alone(value), 100);
        assert_eq!(found.len(), 1, "{found:?}");
        found[0].right - found[0].left
    };
    assert!((long(with(value.clone(), "italic", true)) - long(value)).abs() <= 2);
}

#[test]
fn every_line_has_its_own_underline() {
    let value = with(text(WIDE, "آزمایش\nآزمایشآزمایش", 20.0), "underline", true);
    let word = ink(&alone(text(WIDE, "آزمایش", 20.0))).unwrap().width();
    let found = strokes(&alone(value), word * 4 / 5);
    assert_eq!(found.len(), 2, "{found:?}");
    let width = |line: &Stroke| line.right - line.left + 1;
    assert!(
        (width(&found[0]) - word).abs() <= 6,
        "{found:?}, word {word}"
    );
    assert!(width(&found[1]) > word * 3 / 2, "{found:?}, word {word}");
}

/// A box that is high enough for three lines that are three lines apart.
const TALL: Box4 = [10.0, 1.0, 80.0, 58.0];

#[test]
fn line_spacing_moves_the_lines_apart() {
    let distance = |spacing: f32| {
        let value = with(text(TALL, "HH\nHH", 20.0), "line_spacing", spacing);
        let rows = line_rows(&alone(value));
        assert_eq!(rows.len(), 2, "spacing {spacing}");
        (rows[1].0 - rows[0].0) as i32
    };
    let usual = distance(1.0);
    for spacing in [0.5, 2.0, 3.0] {
        let wanted = (usual as f32 * spacing).round() as i32;
        let found = distance(spacing);
        assert!(
            (found - wanted).abs() <= 1,
            "spacing {spacing}: {found} dots apart, wanted {wanted}"
        );
    }
}

#[test]
fn one_line_looks_the_same_with_every_line_spacing() {
    for (area, size_pt) in [(WIDE, 20.0), ([10.0, 10.0, 80.0, 15.0], 200.0)] {
        for content in ["آُ بِ ي", "Ag"] {
            for vertical in ["top", "middle", "bottom"] {
                let place = |spacing: f32| {
                    let value = with(text(area, content, size_pt), "vertical_align", vertical);
                    let found = ink(&alone(with(value, "line_spacing", spacing))).unwrap();
                    [found.left, found.top, found.right, found.bottom]
                };
                let usual = place(1.0);
                for spacing in [0.5, 3.0] {
                    let found = place(spacing);
                    assert!(
                        usual.iter().zip(found).all(|(a, b)| (a - b).abs() <= 1),
                        "{content} {size_pt} pt {vertical} {spacing}: {found:?}, at 1 {usual:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn close_lines_are_not_cut_in_a_box_in_which_they_just_fit() {
    // A madda high above the first line and a tail deep below the last one.
    let content = "آبببببببب\nببببببببي";
    let drawn = |height: f32, vertical: &str| {
        let value = text([10.0, 1.0, 80.0, height], content, 40.0);
        let value = with(value, "vertical_align", vertical);
        alone(with(value, "line_spacing", 0.5))
    };
    // With room all around, nothing can be cut.
    let free = drawn(58.0, "middle");
    let whole = ink(&free).unwrap();
    let height = |ink: &Ink| ink.bottom - ink.top + 1;
    // The lowest box in which the text keeps its size.
    let lowest = (100..580)
        .rev()
        .map(|tenths| tenths as f32 / 10.0)
        .take_while(|&mm| ink(&drawn(mm, "middle")).unwrap().width() >= whole.width() - 1)
        .last()
        .unwrap();
    for vertical in ["top", "middle", "bottom"] {
        let tight = drawn(lowest, vertical);
        let found = ink(&tight).unwrap();
        assert!(
            (height(&found) - height(&whole)).abs() <= 1,
            "{vertical}, box {lowest} mm: {found:?}, whole {whole:?}"
        );
        let (a, b) = (black_count(&free), black_count(&tight));
        assert!(a.abs_diff(b) <= a / 200, "{vertical}: {a} dots, now {b}");
    }
}

#[test]
fn a_text_with_wide_lines_shrinks_to_show_all_of_them() {
    let area = [10.0, 10.0, 50.0, 25.0];
    let value = with(text(area, "HH\nHH\nHH", 30.0), "line_spacing", 3.0);
    let bitmap = alone(value);
    assert_eq!(line_count(&bitmap), 3);
}

#[test]
fn line_breaks_only_with_enter_make_a_long_line_smaller() {
    let area = [10.0, 10.0, 30.0, 40.0];
    let words = alone(text(area, "one two three", 20.0));
    let none = alone(with(text(area, "one two three", 20.0), "wrap", "none"));
    assert_eq!(line_count(&words), 2);
    assert_eq!(line_count(&none), 1);
    let rows = line_rows(&words);
    let size = |(top, bottom): (usize, usize)| bottom - top;
    assert!(
        size(line_rows(&none)[0]) < size(rows[0]),
        "not made smaller"
    );

    // A typed line break still breaks.
    let typed = with(text(area, "one\ntwo three", 20.0), "wrap", "none");
    assert_eq!(line_count(&alone(typed)), 2);

    // Writing "words" is the same as not writing it.
    let written = alone(with(text(area, "one two three", 20.0), "wrap", "words"));
    assert_same(&written, &dots(&words), "wrap words");
}

#[test]
fn line_breaks_anywhere_break_one_long_word_at_its_full_size() {
    let area = [10.0, 10.0, 30.0, 50.0];
    let word = "mmmmmmmmmmmmmmmm";
    let drawn = |wrap: &str, content: &str| alone(with(text(area, content, 20.0), "wrap", wrap));
    let one = line_rows(&drawn("words", "mm"))[0];
    let full = one.1 - one.0;

    let letters = line_rows(&drawn("letters", word));
    assert!(letters.len() > 1, "{letters:?}");
    for (top, bottom) in &letters {
        assert!(
            (bottom - top).abs_diff(full) <= 1,
            "{letters:?}, full {full}"
        );
    }
    for wrap in ["words", "none"] {
        let rows = line_rows(&drawn(wrap, word));
        assert_eq!(rows.len(), 1, "{wrap}: {rows:?}");
        assert!(
            rows[0].1 - rows[0].0 < full,
            "{wrap}: {rows:?}, full {full}"
        );
    }
}

/// The dots of the box of an object, cut out of a label.
fn cut_out(label: &Bitmap, [x, y, width, height]: Box4) -> Vec<Vec<bool>> {
    let (left, top) = (mm_to_dots(x) as usize, mm_to_dots(y) as usize);
    let (width, height) = (mm_to_dots(width) as usize, mm_to_dots(height) as usize);
    dots(label)[top..top + height]
        .iter()
        .map(|row| row[left..left + width].to_vec())
        .collect()
}

fn opposite(bitmap: &Bitmap) -> Vec<Vec<bool>> {
    dots(bitmap)
        .into_iter()
        .map(|row| row.into_iter().map(|black| !black).collect())
        .collect()
}

#[test]
fn a_background_covers_what_is_behind_also_turned_and_flipped() {
    let area = [20.0, 15.0, 50.0, 30.0];
    // It goes through the box and out of both sides.
    let behind = line([5.0, 29.5, 90.0, 1.0]);
    let base = text(area, "Hi سلام", 24.0);
    for (rotation, horizontal, vertical) in [
        (0, false, false),
        (90, false, false),
        (180, false, false),
        (270, false, false),
        (0, true, false),
        (90, false, true),
    ] {
        let plain = with(base.clone(), "rotation", rotation);
        let plain = with(plain, "flip_horizontal", horizontal);
        let plain = with(plain, "flip_vertical", vertical);
        let what = format!("{rotation} {horizontal} {vertical}");
        for background in ["black", "white"] {
            let value = with(plain.clone(), "background", background);
            let wanted = if background == "black" {
                opposite(&alone(plain.clone()))
            } else {
                dots(&alone(plain.clone()))
            };
            let what = format!("{background} {what}");
            assert_same(&alone(value.clone()), &wanted, &what);

            let both = [behind.clone(), value.clone()];
            let label = draw_json(&label_json(100.0, 60.0, &both)).unwrap();
            assert_eq!(cut_out(&label, area), wanted, "{what}: the line is seen");
            let beside = (mm_to_dots(10.0) as usize, mm_to_dots(30.0) as usize);
            assert!(
                label.is_black(beside.0, beside.1),
                "{what}: the line is gone"
            );

            // In the window nothing shines through the box.
            let shown = window_picture(&alone(value));
            for (x, y, pixel) in shown.enumerate_pixels() {
                assert_eq!(pixel.0[3], 255, "{what}: see-through at {x},{y}");
                let black = wanted[y as usize][x as usize];
                assert_eq!(pixel.0[0] < 128, black, "{what}: wrong grey at {x},{y}");
            }
        }
    }
    // Without a background the window shows the paper through the text.
    let shown = window_picture(&alone(base));
    assert_eq!(shown.get_pixel(0, 0).0[3], 0);
}

#[test]
fn a_text_without_words_with_a_background_is_a_whole_box() {
    let area = [20.0, 15.0, 30.0, 10.0];
    for content in ["", "  ", "\n"] {
        let black = with(text(area, content, 20.0), "background", "black");
        assert_eq!(black_share(&alone(black)), 1.0, "{content:?}");

        let white = with(text(area, content, 20.0), "background", "white");
        let behind = line([5.0, 19.5, 90.0, 1.0]);
        let both = [behind, white.clone()];
        let label = draw_json(&label_json(100.0, 60.0, &both)).unwrap();
        let cut = cut_out(&label, area);
        assert!(
            !cut.concat().contains(&true),
            "{content:?}: the line is seen"
        );
        let shown = window_picture(&alone(white));
        assert!(shown.pixels().all(|pixel| pixel.0 == [255, 255, 255, 255]));
    }
}

#[test]
fn the_underline_of_a_wrapped_line_ends_with_its_last_word() {
    let area = [10.0, 10.0, 45.0, 45.0];
    for content in [
        "قهوه تازه برشته شده از کوهستان بلند شمال",
        "fresh roasted coffee beans from the mountains",
    ] {
        for align in ["left", "center", "right", "justify"] {
            let value = with(text(area, content, 20.0), "align", align);
            let plain = alone(value.clone());
            let underlined = alone(with(value, "underline", true));
            // Joined letters make long runs of their own, on the base line.
            let own = strokes(&plain, 100);
            let mut lines = strokes(&underlined, 100);
            lines.retain(|line| {
                own.iter().all(|other| {
                    line.top >= other.top + other.rows || other.top >= line.top + line.rows
                })
            });
            assert!(lines.len() > 1, "{content}: {lines:?}");
            let mut above = 0;
            for line in &lines {
                // The ink of this line of text: what is between the underlines.
                let used: Vec<i32> = used_columns(&plain)
                    .into_iter()
                    .filter(|&x| (above..line.top).any(|y| plain.is_black(x, y)))
                    .map(|x| x as i32)
                    .collect();
                let (left, right) = (used[0], used[used.len() - 1]);
                assert!(
                    (line.left - left).abs() <= 8 && (line.right - right).abs() <= 8,
                    "{content} {align}: the line {line:?} is not under the words {left}..{right}"
                );
                above = line.top + line.rows;
            }
        }
    }
}

#[test]
fn a_high_and_very_narrow_box_with_breaks_anywhere_ends_quickly() {
    // Narrower than the side space of a big italic letter.
    for content in ["Wide words", "سلام دنیا"] {
        for italic in [false, true] {
            let what = format!("{content} italic {italic}");
            let value = with(
                text([10.0, 10.0, 1.5, 40.0], content, 40.0),
                "italic",
                italic,
            );
            let value = with(value, "wrap", "letters");
            let start = std::time::Instant::now();
            let drawn = draw_alone(value);
            let took = start.elapsed();
            assert!(took.as_secs() < 5, "{what}: took {took:?}");
            match drawn {
                Ok(bitmap) => {
                    let used = used_columns(&bitmap);
                    assert!(
                        used[0] >= 1 && used[used.len() - 1] <= bitmap.width - 2,
                        "{what}: the letters reach the sides"
                    );
                }
                Err(message) => assert!(message.contains("does not fit"), "{what}: {message}"),
            }
        }
    }
}

/// The leftmost and rightmost black dot in a band of rows.
fn band_edges(bitmap: &Bitmap, (top, bottom): (usize, usize)) -> (i32, i32) {
    let mut cols = (0..bitmap.width).filter(|&x| (top..bottom).any(|y| bitmap.is_black(x, y)));
    let left = cols.next().expect("empty line") as i32;
    let right = cols.next_back().map_or(left, |x| x as i32);
    (left, right)
}

#[test]
fn justify_stretches_wrapped_lines_to_both_sides_and_leaves_the_last_line() {
    let area = [10.0, 10.0, 50.0, 50.0];
    let english =
        "Fresh roasted coffee beans from the mountains, keep them in a cool dry place\nShort end";
    let persian = "قهوه‌های تازه برشته شده از کوهستان بلند شمال، در جای خشک و خنک نگه دارید\nپایان";
    for (content, rtl) in [(english, false), (persian, true)] {
        let base = text(area, content, 16.0);
        let left_ref = alone(with(base.clone(), "align", "left"));
        let right_ref = alone(with(base.clone(), "align", "right"));
        let justified = alone(with(base.clone(), "align", "justify"));
        let natural = alone(base);

        // Same line breaks and total ink as automatic alignment: only spaces widen.
        let rows = line_rows(&justified);
        assert!(rows.len() >= 4, "{content}: only {} lines", rows.len());
        assert_eq!(rows.len(), line_rows(&natural).len(), "{content}");
        let (a, b) = (black_count(&natural), black_count(&justified));
        assert!(a.abs_diff(b) <= a / 50, "{content}: {a} dots, now {b}");

        // Compare margins against left-aligned and right-aligned text of the same size.
        let expected_left = band_edges(&left_ref, line_rows(&left_ref)[0]).0;
        let expected_right = band_edges(&right_ref, line_rows(&right_ref)[0]).1;
        let last_of_first_paragraph = rows.len() - 2;
        let last_line = rows.len() - 1;

        for (index, &band) in rows.iter().enumerate() {
            let (left, right) = band_edges(&justified, band);
            if index < last_of_first_paragraph {
                // Every wrapped line reaches both margins.
                assert!(
                    (left - expected_left).abs() <= 8 && (right - expected_right).abs() <= 8,
                    "{content}, line {index}: {left}..{right}, expected {expected_left}..{expected_right}"
                );
            } else if index == last_of_first_paragraph || index == last_line {
                // The last line of each paragraph stays on its natural side.
                let nat_edges = band_edges(&natural, line_rows(&natural)[index]);
                assert!(
                    (left - nat_edges.0).abs() <= 2 && (right - nat_edges.1).abs() <= 2,
                    "{content}, last line {index}: {left}..{right}, natural {nat_edges:?}"
                );
                if rtl {
                    assert!(
                        left > expected_left + mm_to_dots(5.0),
                        "{content}, line {index}"
                    );
                } else {
                    assert!(
                        right < expected_right - mm_to_dots(5.0),
                        "{content}, line {index}"
                    );
                }
            }
        }
    }
}

#[test]
fn justify_handles_mixed_bidi_and_persian_numbers() {
    let area = [10.0, 10.0, 50.0, 50.0];
    // Mixed Persian and English: both breaking at a script boundary and within a line.
    let margin = (16.0 * 300.0 / 72.0 * 0.1_f32).round() as i32;
    for mixed in [
        "قهوه تازه برشته شده Fresh roasted coffee از کوهستان شمال",
        "قهوه Fresh roasted از کوهستان بلند شمال ایران",
        "Fresh coffee قهوه تازه roasted beans from the mountains",
    ] {
        let justified = alone(with(text(area, mixed, 16.0), "align", "justify"));
        let rows = line_rows(&justified);
        assert!(rows.len() >= 2, "{mixed}: {rows:?}");
        let (left, right) = band_edges(&justified, rows[0]);
        let right_margin = justified.width as i32 - margin;
        assert!(
            left >= margin - 2
                && left <= margin + 10
                && right >= right_margin - 10
                && right <= right_margin + 2,
            "{mixed} line 0: {left}..{right}, margins {margin}..{right_margin}"
        );
        ink(&justified)
            .unwrap()
            .assert_inside([0.0, 0.0, 50.0, 50.0]);
    }

    // A single-line Persian number still sits on the right under Persian text.
    let single = alone(with(text(WIDE, "قیمت\n۲۵۰۰۰", 20.0), "align", "justify"));
    let natural = alone(text(WIDE, "قیمت\n۲۵۰۰۰", 20.0));
    assert_same(&single, &dots(&natural), "single-line persian number");

    // Wrapped Persian numbers justify their wrapped lines and keep the last line right.
    let numbers = "۱۰۰ ۲۰۰ ۳۰۰ ۴۰۰ ۵۰۰ ۶۰۰ ۷۰۰ ۸۰۰ ۹۰۰";
    let num_base = text([10.0, 10.0, 45.0, 40.0], numbers, 18.0);
    let num_left = alone(with(num_base.clone(), "align", "left"));
    let num_right = alone(with(num_base.clone(), "align", "right"));
    let num_just = alone(with(num_base, "align", "justify"));
    let num_rows = line_rows(&num_just);
    assert!(num_rows.len() >= 2, "{num_rows:?}");
    let (first_left, first_right) = band_edges(&num_just, num_rows[0]);
    let want_left = band_edges(&num_left, line_rows(&num_left)[0]).0;
    let want_right = band_edges(&num_right, line_rows(&num_right)[0]).1;
    assert!(
        (first_left - want_left).abs() <= 8 && (first_right - want_right).abs() <= 8,
        "numbers line 0: {first_left}..{first_right}, want {want_left}..{want_right}"
    );
    let (last_left, last_right) = band_edges(&num_just, *num_rows.last().unwrap());
    assert!(
        (last_right - want_right).abs() <= 8 && last_left > want_left + mm_to_dots(3.0),
        "numbers last line: {last_left}..{last_right}, want right {want_right}"
    );
}

#[test]
fn justify_works_with_shrinking_wrap_modes_and_single_words() {
    // Shrinking text with justify stays inside its box and keeps the same size as automatic.
    let small = [10.0, 10.0, 40.0, 15.0];
    let long = "Fresh roasted coffee beans from the mountains, keep them in a cool dry place";
    let persian = "قهوه تازه برشته شده از کوهستان، در جای خشک و خنک نگه دارید ۱۲۳۴۵";
    for content in [long, persian] {
        let natural = alone(text(small, content, 30.0));
        let justified = alone(with(text(small, content, 30.0), "align", "justify"));
        assert_eq!(line_count(&justified), line_count(&natural), "{content}");
        ink(&justified)
            .unwrap()
            .assert_inside([0.0, 0.0, 40.0, 15.0]);
    }

    // Wrap anywhere (letters) with justify: handles both spaces and broken single words cleanly.
    let box_letters = [10.0, 10.0, 35.0, 40.0];
    for content in [
        "hello world Supercalifragilisticexpialidocious end",
        "mmmmmmmmmmmmmmmm",
    ] {
        let value = with(text(box_letters, content, 18.0), "wrap", "letters");
        let drawn = alone(with(value, "align", "justify"));
        assert!(line_count(&drawn) >= 2, "{content}");
        ink(&drawn).unwrap().assert_inside([0.0, 0.0, 35.0, 40.0]);
    }

    // Wrap none with justify still shrinks into one line and matches automatic alignment.
    let area = [10.0, 10.0, 30.0, 40.0];
    let base = with(text(area, "one two three", 20.0), "wrap", "none");
    let natural = alone(base.clone());
    let justified = alone(with(base, "align", "justify"));
    assert_same(&justified, &dots(&natural), "wrap none with justify");

    // A single-line text is not stretched.
    for word in ["one two", "سلام دنیا"] {
        let natural = alone(text(WIDE, word, 20.0));
        let justified = alone(with(text(WIDE, word, 20.0), "align", "justify"));
        assert_same(&justified, &dots(&natural), word);
    }
}
