//! Plain calculations with the boxes on the label. A box is the core's `Area`;
//! only its place and size count here.

use barchasb::label::{Area, Label, MAX_ACROSS_MM, MAX_ALONG_MM, Object};

/// How finely the printer draws: 300 dots per inch.
pub const DOTS_PER_MM: f32 = 300.0 / 25.4;

/// The smallest side of an object. A line may be thinner.
const SMALLEST_MM: f32 = 1.0;
const THINNEST_LINE_MM: f32 = 0.1;

pub fn smallest_side(object: &Object) -> f32 {
    match object {
        Object::Line(_) => THINNEST_LINE_MM,
        _ => SMALLEST_MM,
    }
}

/// Like `f32::clamp`, but with a `max` below `min` it gives `max` instead of
/// stopping the program.
fn clamp(value: f32, min: f32, max: f32) -> f32 {
    value.max(min).min(max)
}

/// Rounds to 0.001 mm, so that no long tail of digits gets into the label file.
fn tidy(mm: f32) -> f32 {
    (mm * 1000.0).round() / 1000.0
}

/// Rounds to 0.1 mm.
pub fn round(mm: f32) -> f32 {
    (mm * 10.0).round() / 10.0
}

/// The boxes of these objects.
pub fn boxes<'a>(objects: impl IntoIterator<Item = &'a Object>) -> Vec<Area> {
    objects.into_iter().map(|object| *object.area()).collect()
}

/// How far the boxes can really move together, when they should move by
/// `dx` and `dy` and must all stay inside the label.
pub fn limit_move(boxes: &[Area], dx: f32, dy: f32, label: &Label) -> (f32, f32) {
    let all = around(boxes);
    (
        clamp(dx, -all.x_mm, label.width_mm - all.x_mm - all.width_mm),
        clamp(dy, -all.y_mm, label.height_mm - all.y_mm - all.height_mm),
    )
}

/// The smallest box around all the boxes.
pub fn around(boxes: &[Area]) -> Area {
    let smallest = |side: fn(&Area) -> f32| boxes.iter().map(side).fold(f32::INFINITY, f32::min);
    let biggest = |side: fn(&Area) -> f32| boxes.iter().map(side).fold(f32::NEG_INFINITY, f32::max);
    let x_mm = smallest(|area| area.x_mm);
    let y_mm = smallest(|area| area.y_mm);
    Area {
        x_mm,
        y_mm,
        width_mm: biggest(|area| area.x_mm + area.width_mm) - x_mm,
        height_mm: biggest(|area| area.y_mm + area.height_mm) - y_mm,
        ..Area::default()
    }
}

/// Whether two boxes stand at the same place and are as big. A label that was just
/// opened can have longer numbers than a corrected one.
pub fn same_place(one: &Area, other: &Area) -> bool {
    let near = |a: f32, b: f32| (a - b).abs() < 0.01;
    near(one.x_mm, other.x_mm)
        && near(one.y_mm, other.y_mm)
        && near(one.width_mm, other.width_mm)
        && near(one.height_mm, other.height_mm)
}

/// Whether the box lies completely in the outer box.
pub fn contains(outer: &Area, area: &Area) -> bool {
    area.x_mm >= outer.x_mm
        && area.y_mm >= outer.y_mm
        && area.x_mm + area.width_mm <= outer.x_mm + outer.width_mm
        && area.y_mm + area.height_mm <= outer.y_mm + outer.height_mm
}

/// Lines to snap to: `x` are upright lines, `y` are flat ones.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lines {
    pub x: Vec<f32>,
    pub y: Vec<f32>,
}

/// What a box snaps to: the lines, how near it must come to one, and an
/// optional grid step in millimetres.
#[derive(Clone, Copy)]
pub struct Snapping<'a> {
    pub lines: &'a Lines,
    pub reach: f32,
    pub grid: Option<f32>,
}

/// Rounds to the nearest multiple of `grid`, or to 0.1 mm when `grid` is none.
fn snap_step(mm: f32, grid: Option<f32>) -> f32 {
    match grid {
        Some(step) if step > 0.0 => (mm / step).round() * step,
        _ => round(mm),
    }
}

/// The start, the middle and the end of one side of a box.
fn points(start: f32, size: f32) -> [f32; 3] {
    [start, start + size / 2.0, start + size]
}

/// The edges and centre lines of the label and of the boxes.
pub fn lines_of(boxes: &[Area], label: &Label) -> Lines {
    let whole = whole(label);
    let all = || std::iter::once(&whole).chain(boxes);
    Lines {
        x: all().flat_map(|b| points(b.x_mm, b.width_mm)).collect(),
        y: all().flat_map(|b| points(b.y_mm, b.height_mm)).collect(),
    }
}

/// The box of the whole label.
fn whole(label: &Label) -> Area {
    Area {
        width_mm: label.width_mm,
        height_mm: label.height_mm,
        ..Area::default()
    }
}

/// The number that is nearest to 0. Not set if there is none.
fn nearest_to_zero(numbers: impl Iterator<Item = f32>) -> Option<f32> {
    numbers.min_by(|one, other| one.abs().total_cmp(&other.abs()))
}

/// How far to shift so that one of the points lies on the nearest line within
/// reach. Without such a line: so that the first point lands on the grid, or
/// on a whole 0.1 mm when the grid is off.
fn snap(points: &[f32], lines: &[f32], reach: f32, grid: Option<f32>) -> f32 {
    let shifts = points
        .iter()
        .flat_map(|point| lines.iter().map(move |line| line - point));
    nearest_to_zero(shifts.filter(|shift| shift.abs() <= reach))
        .unwrap_or_else(|| snap_step(points[0], grid) - points[0])
}

/// The lines that the points lie on: they are shown as guides. One line for
/// each point, so never more than three.
fn touched(points: &[f32], lines: &[f32]) -> Vec<f32> {
    let mut under = Vec::new();
    for point in points {
        let line = lines.iter().find(|line| (point - *line).abs() < 0.001);
        // Many objects can share a line. It is one guide.
        if let Some(&line) = line
            && !under.contains(&line)
        {
            under.push(line);
        }
    }
    under
}

/// How far a box moves when the pointer moves by `dx` and `dy`, and the guides
/// that are shown there.
pub fn snap_move(
    area: &Area,
    dx: f32,
    dy: f32,
    snapping: Snapping,
    label: &Label,
) -> (f32, f32, Lines) {
    let Snapping { lines, reach, grid } = snapping;
    let snapped_x = dx
        + snap(
            &points(area.x_mm + dx, area.width_mm),
            &lines.x,
            reach,
            grid,
        );
    let snapped_y = dy
        + snap(
            &points(area.y_mm + dy, area.height_mm),
            &lines.y,
            reach,
            grid,
        );
    let (x, y) = limit_move(&[*area], snapped_x, snapped_y, label);
    let guides = Lines {
        x: touched(&points(area.x_mm + x, area.width_mm), &lines.x),
        y: touched(&points(area.y_mm + y, area.height_mm), &lines.y),
    };
    (x, y, guides)
}

/// Which sides a resize handle moves: -1 the left or top one, 1 the right or
/// bottom one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Handle {
    pub x: i8,
    pub y: i8,
}

/// The box after its handle was moved by `dx` and `dy`, and the guides.
pub fn resize(
    area: &Area,
    handle: Handle,
    dx: f32,
    dy: f32,
    snapping: Snapping,
    smallest: f32,
    label: &Label,
) -> (Area, Lines) {
    let Snapping { lines, reach, grid } = snapping;
    let moved = |edge: f32, by: f32, lines: &[f32], min: f32, max: f32| {
        clamp(edge + by + snap(&[edge + by], lines, reach, grid), min, max)
    };

    let mut left = area.x_mm;
    let mut right = left + area.width_mm;
    let mut top = area.y_mm;
    let mut bottom = top + area.height_mm;
    if handle.x < 0 {
        left = moved(left, dx, &lines.x, 0.0, right - smallest);
    }
    if handle.x > 0 {
        right = moved(right, dx, &lines.x, left + smallest, label.width_mm);
    }
    if handle.y < 0 {
        top = moved(top, dy, &lines.y, 0.0, bottom - smallest);
    }
    if handle.y > 0 {
        bottom = moved(bottom, dy, &lines.y, top + smallest, label.height_mm);
    }

    let resized = Area {
        x_mm: left,
        y_mm: top,
        width_mm: right - left,
        height_mm: bottom - top,
        ..*area
    };
    (resized, guides_of(&resized, handle, lines))
}

/// The lines that the edges moved by the handle lie on.
fn guides_of(area: &Area, handle: Handle, lines: &Lines) -> Lines {
    let edge = |side: i8, start: f32, size: f32, lines: &[f32]| match side {
        0 => Vec::new(),
        -1 => touched(&[start], lines),
        _ => touched(&[start + size], lines),
    };
    Lines {
        x: edge(handle.x, area.x_mm, area.width_mm, &lines.x),
        y: edge(handle.y, area.y_mm, area.height_mm, &lines.y),
    }
}

/// Like `resize`, but the width and height stay in proportion. The handle in the
/// middle of a side also changes the other direction, equally at both ends.
pub fn resize_locked(
    area: &Area,
    handle: Handle,
    dx: f32,
    dy: f32,
    snapping: Snapping,
    smallest: f32,
    label: &Label,
) -> (Area, Lines) {
    let Snapping { lines, reach, grid } = snapping;
    let Area {
        x_mm: left,
        y_mm: top,
        width_mm: width,
        height_mm: height,
        ..
    } = *area;
    let right = left + width;
    let bottom = top + height;

    // The edges that the handle moves. In a box `factor` times as big, an edge is
    // at `fixed + size * factor`; the size of a left or top edge is below 0.
    struct Edge<'a> {
        fixed: f32,
        size: f32,
        by: f32,
        lines: &'a [f32],
    }
    let edges: Vec<Edge> = [
        Edge {
            fixed: if handle.x < 0 { right } else { left },
            size: f32::from(handle.x) * width,
            by: dx,
            lines: &lines.x,
        },
        Edge {
            fixed: if handle.y < 0 { bottom } else { top },
            size: f32::from(handle.y) * height,
            by: dy,
            lines: &lines.y,
        },
    ]
    .into_iter()
    .filter(|edge| edge.size != 0.0)
    .collect();
    let longest = edges.iter().map(|e| e.size.abs()).fold(0.0, f32::max);

    // A corner stays on the diagonal, at the point that is nearest to the pointer.
    let wanted = 1.0
        + edges.iter().map(|e| e.size * e.by).sum::<f32>()
            / edges.iter().map(|e| e.size * e.size).sum::<f32>();

    // To the nearest line, if no edge has to go further than `reach` for that.
    // Without such a line, the edge of the longest side lands on a whole 0.1 mm.
    let to_lines = edges.iter().flat_map(|edge| {
        edge.lines
            .iter()
            .map(move |line| (line - edge.fixed) / edge.size - wanted)
    });
    let snapped = nearest_to_zero(to_lines.filter(|change| change.abs() * longest <= reach))
        .unwrap_or_else(|| {
            // A handle moves at least one edge.
            let edge = edges.iter().find(|e| e.size.abs() == longest).unwrap();
            (snap_step(edge.fixed + edge.size * wanted, grid) - edge.fixed) / edge.size - wanted
        });

    let room_width = match handle.x {
        0 => label.width_mm,
        -1 => right,
        _ => label.width_mm - left,
    };
    let room_height = match handle.y {
        0 => label.height_mm,
        -1 => bottom,
        _ => label.height_mm - top,
    };
    let factor = clamp(
        wanted + snapped,
        f32::max(smallest / width, smallest / height),
        f32::min(room_width / width, room_height / height),
    );

    let mut resized = Area {
        width_mm: width * factor,
        height_mm: height * factor,
        ..*area
    };
    if handle.x < 0 {
        resized.x_mm = right - resized.width_mm;
    }
    if handle.y < 0 {
        resized.y_mm = bottom - resized.height_mm;
    }
    // The direction without a handle grows from its middle, but not out of the label.
    if handle.x == 0 {
        let x = left + (width - resized.width_mm) / 2.0;
        resized.x_mm = clamp(x, 0.0, label.width_mm - resized.width_mm);
    }
    if handle.y == 0 {
        let y = top + (height - resized.height_mm) / 2.0;
        resized.y_mm = clamp(y, 0.0, label.height_mm - resized.height_mm);
    }
    (resized, guides_of(&resized, handle, lines))
}

/// Makes a box `factor` times as big in proportion, as far as it fits on the label.
fn scale(area: &mut Area, factor: f32, smallest: f32, label: &Label) {
    let (width, height) = (area.width_mm, area.height_mm);
    let possible = clamp(
        factor,
        f32::max(smallest / width, smallest / height),
        f32::min(label.width_mm / width, label.height_mm / height),
    );
    area.width_mm = width * possible;
    area.height_mm = height * possible;
}

/// The side of a box that a number sets.
#[derive(Clone, Copy, PartialEq)]
pub enum Length {
    Width,
    Height,
}

/// Sets the width or the height. With `lock_aspect` the other one follows.
pub fn set_size(object: &mut Object, side: Length, mm: f32, label: &Label) {
    let smallest = smallest_side(object);
    let area = object.area_mut();
    let length = match side {
        Length::Width => &mut area.width_mm,
        Length::Height => &mut area.height_mm,
    };
    if area.lock_aspect {
        let factor = mm / *length;
        scale(area, factor, smallest, label);
    } else {
        *length = mm;
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Side {
    Start,
    Centre,
    End,
    Top,
    Middle,
    Bottom,
}

/// Moves the boxes to one side. A single box is aligned to the label, several
/// to the box around them. With `fixed` boxes, which do not move, the boxes are
/// aligned to the box around those. `Start` is the left side.
pub fn align(boxes: &mut [Area], side: Side, label: &Label, fixed: &[Area]) {
    let target = if !fixed.is_empty() {
        around(fixed)
    } else if boxes.len() == 1 {
        whole(label)
    } else {
        around(boxes)
    };
    let (left, top) = (target.x_mm, target.y_mm);
    let right = left + target.width_mm;
    let bottom = top + target.height_mm;

    for area in boxes {
        match side {
            Side::Start => area.x_mm = left,
            Side::Centre => area.x_mm = (left + right - area.width_mm) / 2.0,
            Side::End => area.x_mm = right - area.width_mm,
            Side::Top => area.y_mm = top,
            Side::Middle => area.y_mm = (top + bottom - area.height_mm) / 2.0,
            Side::Bottom => area.y_mm = bottom - area.height_mm,
        }
    }
}

/// Turns the box a quarter around its centre: width and height change places.
pub fn turn(area: &mut Area) {
    let Area {
        x_mm,
        y_mm,
        width_mm,
        height_mm,
        ..
    } = *area;
    area.x_mm = x_mm + (width_mm - height_mm) / 2.0;
    area.y_mm = y_mm + (height_mm - width_mm) / 2.0;
    area.width_mm = height_mm;
    area.height_mm = width_mm;
}

/// Adds to the rotation of an object or of a label.
pub fn add_rotation(rotation: &mut i32, degrees: i32) {
    *rotation = (*rotation + degrees) % 360;
}

/// Whether a label or an object is turned by a quarter, so that it lies on its
/// side. The width of such a label runs along the roll.
pub fn is_sideways(rotation: i32) -> bool {
    rotation == 90 || rotation == 270
}

/// Turns the label with everything on it a quarter clockwise, like a sheet of
/// paper. On the roll it stays as it was, so the print is the same.
pub fn turn_label(label: &mut Label) {
    let (old_width, old_height) = (label.width_mm, label.height_mm);
    label.width_mm = old_height;
    label.height_mm = old_width;
    add_rotation(&mut label.rotation, 270);
    for object in &mut label.objects {
        let area = object.area_mut();
        let Area {
            x_mm,
            y_mm,
            width_mm,
            height_mm,
            ..
        } = *area;
        area.x_mm = old_height - y_mm - height_mm;
        area.y_mm = x_mm;
        area.width_mm = height_mm;
        area.height_mm = width_mm;
        add_rotation(&mut area.rotation, 90);
    }
}

/// Corrects the label: its size stays printable and every object stays inside
/// it. An object that is too big is made smaller, one with `lock_aspect` in
/// proportion.
pub fn keep_inside(label: &mut Label) {
    let (widest, highest) = if is_sideways(label.rotation) {
        (MAX_ALONG_MM, MAX_ACROSS_MM)
    } else {
        (MAX_ACROSS_MM, MAX_ALONG_MM)
    };
    label.width_mm = clamp(label.width_mm, SMALLEST_MM, widest);
    label.height_mm = clamp(label.height_mm, SMALLEST_MM, highest);
    label.gap_mm = label.gap_mm.max(0.0);
    let mut objects = std::mem::take(&mut label.objects);
    for object in &mut objects {
        let smallest = smallest_side(object);
        let area = object.area_mut();
        if area.lock_aspect {
            scale(area, 1.0, smallest, label);
        }
        area.width_mm = tidy(clamp(area.width_mm, smallest, label.width_mm));
        area.height_mm = tidy(clamp(area.height_mm, smallest, label.height_mm));
        area.x_mm = tidy(clamp(area.x_mm, 0.0, label.width_mm - area.width_mm));
        area.y_mm = tidy(clamp(area.y_mm, 0.0, label.height_mm - area.height_mm));
    }
    label.objects = objects;
}
