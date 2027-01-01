//! Millimetres and dots: snapping, moving and resizing objects.

use barchasb::label::{Area, Label};
use barchasb_app::geometry::*;
use barchasb_app::objects::{ObjectType, Size, empty_label, new_object};

pub const TYPES: [ObjectType; 9] = [
    ObjectType::Text,
    ObjectType::Code128,
    ObjectType::Qr,
    ObjectType::Ean13,
    ObjectType::Barcode,
    ObjectType::Rectangle,
    ObjectType::Ellipse,
    ObjectType::Line,
    ObjectType::Image,
];

fn area(x_mm: f32, y_mm: f32, width_mm: f32, height_mm: f32) -> Area {
    Area {
        x_mm,
        y_mm,
        width_mm,
        height_mm,
        ..Area::default()
    }
}

fn sides(area: &Area) -> [f32; 4] {
    [area.x_mm, area.y_mm, area.width_mm, area.height_mm]
}

fn blank() -> Label {
    empty_label(Size::default())
}

/// A 100 x 60 mm label with these objects.
fn label_with(objects: &[(ObjectType, [f32; 4])]) -> Label {
    let mut label = blank();
    for &(object_type, [x, y, width, height]) in objects {
        let mut object = new_object(object_type, &label);
        let place = object.area_mut();
        (place.x_mm, place.y_mm, place.width_mm, place.height_mm) = (x, y, width, height);
        label.objects.push(object);
    }
    label
}

fn all_sides(label: &Label) -> Vec<[f32; 4]> {
    label.objects.iter().map(|o| sides(o.area())).collect()
}

fn none() -> Lines {
    Lines::default()
}

fn close(got: [f32; 4], wanted: [f32; 4]) {
    for i in 0..4 {
        assert!(
            (got[i] - wanted[i]).abs() < 1e-3,
            "{got:?} is not {wanted:?}"
        );
    }
}

#[test]
fn a_move_stops_at_the_edges_of_the_label() {
    let label = blank();
    let one = [area(10.0, 10.0, 20.0, 10.0)];
    assert_eq!(limit_move(&one, 5.0, -5.0, &label), (5.0, -5.0));
    assert_eq!(limit_move(&one, 0.0, 0.0, &label), (0.0, 0.0));
    assert_eq!(limit_move(&one, -500.0, -500.0, &label), (-10.0, -10.0));
    assert_eq!(limit_move(&one, 500.0, 500.0, &label), (70.0, 40.0));
    // Several boxes move together and stop when the first one reaches an edge.
    let two = [area(10.0, 30.0, 20.0, 10.0), area(60.0, 5.0, 30.0, 10.0)];
    assert_eq!(limit_move(&two, 500.0, -500.0, &label), (10.0, -5.0));
}

#[test]
fn around_contains_and_the_lines_to_snap_to() {
    let two = [area(10.0, 30.0, 20.0, 10.0), area(60.0, 5.0, 30.0, 10.0)];
    assert_eq!(sides(&around(&two)), [10.0, 5.0, 80.0, 35.0]);

    let outer = area(10.0, 10.0, 20.0, 20.0);
    assert!(contains(&outer, &area(10.0, 10.0, 20.0, 20.0)));
    assert!(!contains(&outer, &area(9.9, 10.0, 5.0, 5.0)));
    assert!(!contains(&outer, &area(26.0, 10.0, 5.0, 5.0)));
    assert!(!contains(&outer, &area(10.0, 26.0, 5.0, 5.0)));

    let lines = lines_of(&[area(10.0, 20.0, 4.0, 6.0)], &blank());
    assert_eq!(lines.x, [0.0, 50.0, 100.0, 10.0, 12.0, 14.0]);
    assert_eq!(lines.y, [0.0, 30.0, 60.0, 20.0, 23.0, 26.0]);
}

#[test]
fn a_moved_box_snaps_to_the_nearest_line_in_reach() {
    let label = blank();
    let moved = |x: Vec<f32>, dx: f32, dy: f32| {
        let lines = Lines { x, y: vec![] };
        let snapping = Snapping {
            lines: &lines,
            reach: 1.0,
            grid: None,
        };
        snap_move(&area(10.0, 10.0, 20.0, 10.0), dx, dy, snapping, &label)
    };
    // Without a line in reach, the box lands on whole tenths.
    let (dx, dy, guides) = moved(vec![], 5.04, 5.06);
    assert!(
        (dx - 5.0).abs() < 1e-4 && (dy - 5.1).abs() < 1e-4,
        "{dx} {dy}"
    );
    assert_eq!(guides, none());
    // The centre is at 20.4 after the move; the right edge at 30.4.
    let (dx, _, guides) = moved(vec![21.0, 30.0], 0.4, 0.0);
    assert!(dx.abs() < 1e-4, "{dx}");
    assert_eq!(guides.x, [30.0]);
    // A line out of reach does nothing.
    let (dx, _, guides) = moved(vec![10.0], 1.2, 0.0);
    assert!((dx - 1.2).abs() < 1e-4, "{dx}");
    assert!(guides.x.is_empty());
    // A line that would pull the box out of the label is not followed.
    assert_eq!(moved(vec![-0.5], -10.0, 0.0).0, -10.0);
}

#[test]
fn each_handle_resizes_only_its_sides_and_stays_on_the_label() {
    let label = blank();
    let by = |x: i8, y: i8, dx: f32, dy: f32| {
        let lines = none();
        let snapping = Snapping {
            lines: &lines,
            reach: 1.0,
            grid: None,
        };
        let start = area(30.0, 20.0, 40.0, 20.0);
        sides(&resize(&start, Handle { x, y }, dx, dy, snapping, 1.0, &label).0)
    };
    assert_eq!(by(-1, -1, -5.0, -4.0), [25.0, 16.0, 45.0, 24.0]);
    assert_eq!(by(0, -1, -5.0, -4.0), [30.0, 16.0, 40.0, 24.0]);
    assert_eq!(by(1, 0, -5.0, -4.0), [30.0, 20.0, 35.0, 20.0]);
    assert_eq!(by(0, 1, -5.0, -4.0), [30.0, 20.0, 40.0, 16.0]);
    assert_eq!(by(-1, 1, -5.0, -4.0), [25.0, 20.0, 45.0, 16.0]);
    // A side cannot pass the other one or leave the label.
    assert_eq!(by(-1, -1, 500.0, 500.0), [69.0, 39.0, 1.0, 1.0]);
    assert_eq!(by(1, 1, -500.0, -500.0), [30.0, 20.0, 1.0, 1.0]);
    assert_eq!(by(-1, -1, -500.0, -500.0), [0.0, 0.0, 70.0, 40.0]);
    assert_eq!(by(1, 1, 500.0, 500.0), [30.0, 20.0, 70.0, 40.0]);

    // Only the moved side snaps, and gets a guide.
    let lines = Lines {
        x: vec![80.0],
        y: vec![45.0],
    };
    let snapping = Snapping {
        lines: &lines,
        reach: 1.0,
        grid: None,
    };
    let start = area(30.0, 20.0, 40.0, 20.0);
    let (resized, guides) = resize(
        &start,
        Handle { x: 1, y: 0 },
        9.5,
        5.0,
        snapping,
        1.0,
        &label,
    );
    assert_eq!(sides(&resized), [30.0, 20.0, 50.0, 20.0]);
    assert_eq!((guides.x, guides.y), (vec![80.0], vec![]));
}

fn locked(start: Area, x: i8, y: i8, dx: f32, dy: f32, lines: &Lines) -> (Area, Lines) {
    let snapping = Snapping {
        lines,
        reach: 1.0,
        grid: None,
    };
    resize_locked(&start, Handle { x, y }, dx, dy, snapping, 1.0, &blank())
}

#[test]
fn a_locked_box_is_resized_in_its_shape() {
    // Twice as wide as high.
    let start = area(30.0, 20.0, 40.0, 20.0);
    let by = |x, y, dx, dy| sides(&locked(start, x, y, dx, dy, &none()).0);
    for (x, y, dx, dy, wanted) in [
        (1, 1, 10.0, 5.0, [30.0, 20.0, 50.0, 25.0]),
        (-1, -1, -10.0, -5.0, [20.0, 15.0, 50.0, 25.0]),
        (1, -1, -10.0, 5.0, [30.0, 25.0, 30.0, 15.0]),
        (-1, 1, 10.0, -5.0, [40.0, 20.0, 30.0, 15.0]),
        // From the middle of a side, the other direction changes at both ends.
        (1, 0, 10.0, 99.0, [30.0, 17.5, 50.0, 25.0]),
        (-1, 0, -10.0, 0.0, [20.0, 17.5, 50.0, 25.0]),
        (0, 1, 99.0, 5.0, [25.0, 20.0, 50.0, 25.0]),
        (0, -1, 0.0, -5.0, [25.0, 15.0, 50.0, 25.0]),
    ] {
        close(by(x, y, dx, dy), wanted);
    }
    // A pointer beside the diagonal keeps the shape too.
    for (dx, dy) in [(10.0, 0.0), (0.0, 10.0), (-7.0, 3.0), (13.0, -20.0)] {
        let [x, y, width, height] = by(1, 1, dx, dy);
        assert_eq!([x, y], [30.0, 20.0]);
        assert!((width / height - 2.0).abs() < 1e-4, "{width} by {height}");
    }
    // It stops in its shape at the first edge of the label and at the smallest side.
    close(by(1, 1, 500.0, 500.0), [30.0, 20.0, 70.0, 35.0]);
    close(by(-1, -1, -500.0, -500.0), [0.0, 5.0, 70.0, 35.0]);
    close(by(0, 1, 0.0, 500.0), [10.0, 20.0, 80.0, 40.0]);
    close(by(1, 1, -500.0, -500.0), [30.0, 20.0, 2.0, 1.0]);
    // At the edge of the label, a side handle moves the box in instead of stopping.
    let top = locked(area(0.0, 0.0, 40.0, 20.0), 1, 0, 20.0, 0.0, &none()).0;
    close(sides(&top), [0.0, 0.0, 60.0, 30.0]);
    let bottom = locked(area(0.0, 40.0, 40.0, 20.0), 1, 0, 20.0, 0.0, &none()).0;
    close(sides(&bottom), [0.0, 30.0, 60.0, 30.0]);
}

#[test]
fn either_edge_of_a_locked_corner_snaps() {
    let start = area(30.0, 20.0, 40.0, 20.0);
    let at = |x: Vec<f32>, y: Vec<f32>, dx, dy| locked(start, 1, 1, dx, dy, &Lines { x, y });
    let (wide, guides) = at(vec![80.0], vec![], 9.5, 4.75);
    close(sides(&wide), [30.0, 20.0, 50.0, 25.0]);
    assert_eq!((guides.x, guides.y), (vec![80.0], vec![]));
    let (high, guides) = at(vec![], vec![45.0], 9.5, 4.75);
    close(sides(&high), [30.0, 20.0, 50.0, 25.0]);
    assert_eq!((guides.x, guides.y), (vec![], vec![45.0]));
    // 0.9 mm up or down would be 1.8 mm to the side: that is out of reach.
    let (far, guides) = at(vec![], vec![45.9], 10.0, 5.0);
    close(sides(&far), [30.0, 20.0, 50.0, 25.0]);
    assert_eq!(guides, none());
}

#[test]
fn a_number_sets_a_side_and_a_locked_box_keeps_its_shape() {
    let sized = |lock_aspect: bool, side: Length, mm: f32| {
        let mut label = label_with(&[(ObjectType::Rectangle, [30.0, 20.0, 40.0, 20.0])]);
        label.objects[0].area_mut().lock_aspect = lock_aspect;
        let size = empty_label(Size::of(&label));
        set_size(&mut label.objects[0], side, mm, &size);
        keep_inside(&mut label);
        sides(label.objects[0].area())
    };
    assert_eq!(sized(false, Length::Width, 50.0), [30.0, 20.0, 50.0, 20.0]);
    assert_eq!(sized(false, Length::Height, 10.0), [30.0, 20.0, 40.0, 10.0]);
    assert_eq!(sized(true, Length::Width, 50.0), [30.0, 20.0, 50.0, 25.0]);
    assert_eq!(sized(true, Length::Height, 10.0), [30.0, 20.0, 20.0, 10.0]);
    assert_eq!(sized(true, Length::Width, 5000.0), [0.0, 10.0, 100.0, 50.0]);
    assert_eq!(
        sized(true, Length::Height, 5000.0),
        [0.0, 10.0, 100.0, 50.0]
    );
    for mm in [0.0, -5.0] {
        assert_eq!(sized(true, Length::Width, mm), [30.0, 20.0, 2.0, 1.0]);
    }
}

#[test]
fn keep_inside_corrects_objects_and_the_size_of_the_label() {
    let mut label = label_with(&[
        (ObjectType::Qr, [95.0, -3.0, 20.0, 20.0]),
        (ObjectType::Rectangle, [50.0, 50.0, 300.0, 300.0]),
        (ObjectType::Text, [10.0, 10.0, 20.0, 5.0]),
    ]);
    keep_inside(&mut label);
    assert_eq!(
        all_sides(&label),
        [
            [80.0, 0.0, 20.0, 20.0],
            [0.0, 0.0, 100.0, 60.0],
            [10.0, 10.0, 20.0, 5.0]
        ]
    );

    // A locked object that is too big gets smaller in its shape.
    let mut label = label_with(&[
        (ObjectType::Image, [20.0, 10.0, 60.0, 40.0]),
        (ObjectType::Image, [20.0, 10.0, 60.0, 40.0]),
    ]);
    label.objects[0].area_mut().lock_aspect = true;
    label.width_mm = 30.0;
    keep_inside(&mut label);
    assert_eq!(
        all_sides(&label),
        [[0.0, 10.0, 30.0, 20.0], [0.0, 10.0, 30.0, 40.0]]
    );

    // A side is at least 1 mm, but a line can be 0.1 mm thick.
    let mut label = label_with(&[
        (ObjectType::Qr, [0.0, 0.0, 0.0, -4.0]),
        (ObjectType::Line, [0.0, 0.0, 20.0, 0.0]),
    ]);
    keep_inside(&mut label);
    assert_eq!(
        all_sides(&label),
        [[0.0, 0.0, 1.0, 1.0], [0.0, 0.0, 20.0, 0.1]]
    );

    // The label stays printable.
    let mut label = label_with(&[(ObjectType::Rectangle, [0.0, 0.0, 100.0, 60.0])]);
    (label.width_mm, label.height_mm, label.gap_mm) = (500.0, 5000.0, -2.0);
    keep_inside(&mut label);
    assert_eq!(
        (label.width_mm, label.height_mm, label.gap_mm),
        (108.0, 2286.0, 0.0)
    );
    (label.width_mm, label.height_mm) = (0.0, -1.0);
    keep_inside(&mut label);
    assert_eq!((label.width_mm, label.height_mm), (1.0, 1.0));
    assert_eq!(all_sides(&label), [[0.0, 0.0, 1.0, 1.0]]);
}

#[test]
fn only_a_line_may_be_thinner_than_1_mm() {
    let label = blank();
    for object_type in TYPES {
        let smallest = smallest_side(&new_object(object_type, &label));
        let wanted = if object_type == ObjectType::Line {
            0.1
        } else {
            1.0
        };
        assert_eq!(smallest, wanted, "{object_type:?}");
    }
}

#[test]
fn align_one_box_to_the_label_and_several_to_each_other() {
    let places = |boxes: &[Area]| boxes.iter().map(|b| [b.x_mm, b.y_mm]).collect::<Vec<_>>();
    let label = blank();
    for (side, place) in [
        (Side::Start, [0.0, 20.0]),
        (Side::Centre, [40.0, 20.0]),
        (Side::End, [80.0, 20.0]),
        (Side::Top, [10.0, 0.0]),
        (Side::Middle, [10.0, 25.0]),
        (Side::Bottom, [10.0, 50.0]),
    ] {
        let mut boxes = [area(10.0, 20.0, 20.0, 10.0)];
        align(&mut boxes, side, &label, &[]);
        assert_eq!(places(&boxes), [place]);
    }
    for (side, first, second) in [
        (Side::Start, [10.0, 5.0], [10.0, 30.0]),
        (Side::Centre, [30.0, 5.0], [25.0, 30.0]),
        (Side::End, [50.0, 5.0], [40.0, 30.0]),
        (Side::Top, [10.0, 5.0], [40.0, 5.0]),
        (Side::Middle, [10.0, 20.0], [40.0, 17.5]),
        (Side::Bottom, [10.0, 35.0], [40.0, 30.0]),
    ] {
        let mut boxes = [area(10.0, 5.0, 20.0, 10.0), area(40.0, 30.0, 30.0, 15.0)];
        align(&mut boxes, side, &label, &[]);
        assert_eq!(places(&boxes), [first, second]);
    }
    // With fixed boxes, to the box around those. Together: from 30, 10 to 70, 40.
    let fixed = [area(30.0, 10.0, 10.0, 10.0), area(60.0, 30.0, 10.0, 10.0)];
    for (side, first, second) in [
        (Side::Start, [30.0, 5.0], [30.0, 50.0]),
        (Side::Centre, [40.0, 5.0], [35.0, 50.0]),
        (Side::End, [50.0, 5.0], [40.0, 50.0]),
        (Side::Top, [5.0, 10.0], [80.0, 10.0]),
        (Side::Middle, [5.0, 20.0], [80.0, 22.5]),
        (Side::Bottom, [5.0, 30.0], [80.0, 35.0]),
    ] {
        let mut boxes = [area(5.0, 5.0, 20.0, 10.0), area(80.0, 50.0, 30.0, 5.0)];
        align(&mut boxes, side, &label, &fixed);
        assert_eq!(places(&boxes), [first, second]);
    }
    // One box goes to the fixed one, not to the label.
    let mut boxes = [area(5.0, 5.0, 20.0, 10.0)];
    align(
        &mut boxes,
        Side::End,
        &label,
        &[area(30.0, 10.0, 40.0, 10.0)],
    );
    assert_eq!(places(&boxes), [[50.0, 5.0]]);
}

#[test]
fn turning_a_box_and_rounding() {
    assert_eq!(
        [0, 90, 180, 270].map(is_sideways),
        [false, true, false, true]
    );
    let mut turned = area(10.0, 20.0, 30.0, 10.0);
    turn(&mut turned);
    assert_eq!(sides(&turned), [20.0, 10.0, 10.0, 30.0]);
    for _ in 0..3 {
        turn(&mut turned);
    }
    assert_eq!(sides(&turned), [10.0, 20.0, 30.0, 10.0]);
    assert_eq!(
        [1.04, 1.05, 33.349, -0.02].map(round),
        [1.0, 1.1, 33.3, 0.0]
    );
}

#[test]
fn a_new_object_is_inside_the_label_also_inside_a_tiny_one() {
    for (width_mm, height_mm) in [(100.0, 60.0), (8.0, 5.0), (1.0, 1.0)] {
        let label = empty_label(Size {
            width_mm,
            height_mm,
            ..Size::default()
        });
        for object_type in TYPES {
            let made = new_object(object_type, &label);
            let before = sides(made.area());
            let mut with = label.clone();
            with.objects.push(made.clone());
            keep_inside(&mut with);
            if width_mm > 1.0 {
                assert_eq!(
                    sides(with.objects[0].area()),
                    before,
                    "{object_type:?} on {width_mm}x{height_mm}"
                );
            }
            let place = made.area();
            assert!(place.x_mm + place.width_mm <= width_mm, "{object_type:?}");
            assert!(place.y_mm + place.height_mm <= height_mm, "{object_type:?}");
            assert!(place.x_mm >= 0.0 && place.y_mm >= 0.0, "{object_type:?}");
        }
    }
}

#[test]
fn turning_the_whole_label() {
    let mut label = label_with(&[(ObjectType::Rectangle, [10.0, 5.0, 30.0, 10.0])]);
    turn_label(&mut label);
    // A quarter clockwise, like a sheet of paper.
    assert_eq!(
        (label.width_mm, label.height_mm, label.rotation),
        (60.0, 100.0, 270)
    );
    assert_eq!(sides(label.objects[0].area()), [45.0, 10.0, 10.0, 30.0]);
    assert_eq!(label.objects[0].area().rotation, 90);
    // On its side, the label may be long across the screen but not high.
    (label.width_mm, label.height_mm) = (5000.0, 5000.0);
    keep_inside(&mut label);
    assert_eq!((label.width_mm, label.height_mm), (2286.0, 108.0));

    let mut label = label_with(&[
        (ObjectType::Rectangle, [10.0, 5.0, 30.0, 10.0]),
        (ObjectType::Text, [0.0, 0.0, 40.0, 10.0]),
    ]);
    let before = label.clone();
    for _ in 0..4 {
        turn_label(&mut label);
    }
    assert_eq!(label, before);
}

#[test]
fn moving_and_resizing_snap_to_the_grid_unless_a_line_is_in_reach() {
    use barchasb_app::grid::step_mm_for;
    use barchasb_app::unit::Unit;

    let label = blank();
    let start = area(10.0, 10.0, 20.0, 10.0);

    // 5 mm grid: lands on 10 mm when no line is in reach.
    let no_lines = none();
    let grid5 = Snapping {
        lines: &no_lines,
        reach: 1.0,
        grid: Some(5.0),
    };
    let (dx, dy, guides) = snap_move(&start, 2.2, 3.1, grid5, &label);
    assert!(
        (dx - 0.0).abs() < 1e-4 && (dy - 5.0).abs() < 1e-4,
        "{dx} {dy}"
    );
    assert_eq!(guides, none());

    // A line in reach takes priority over the grid.
    let lines = Lines {
        x: vec![12.6],
        y: vec![],
    };
    let with_line = Snapping {
        lines: &lines,
        reach: 1.0,
        grid: Some(5.0),
    };
    let (dx, dy, guides) = snap_move(&start, 2.2, 3.1, with_line, &label);
    assert!(
        (dx - 2.6).abs() < 1e-4 && (dy - 5.0).abs() < 1e-4,
        "{dx} {dy}"
    );
    assert_eq!(guides.x, [12.6]);

    // Grid snapping with 1/16 in step.
    let inch_step = step_mm_for(0, Unit::Inch);
    assert!((inch_step - 25.4 / 16.0).abs() < 1e-4);
    let grid_in = Snapping {
        lines: &no_lines,
        reach: 1.0,
        grid: Some(inch_step),
    };
    let (dx, _, _) = snap_move(&start, 1.0, 0.0, grid_in, &label);
    let landed_x = start.x_mm + dx;
    let multiples = landed_x / inch_step;
    assert!(
        (multiples - multiples.round()).abs() < 1e-4,
        "expected multiple of {inch_step}, got {landed_x}"
    );

    // Resize snaps the moved edge to the grid, unless a line is closer (in reach).
    let (resized, guides) = resize(&start, Handle { x: 1, y: 0 }, 7.2, 0.0, grid5, 1.0, &label);
    assert_eq!(sides(&resized), [10.0, 10.0, 25.0, 10.0]);
    assert_eq!(guides, none());

    let line_at_37 = Lines {
        x: vec![37.0],
        y: vec![],
    };
    let (resized, guides) = resize(
        &start,
        Handle { x: 1, y: 0 },
        7.2,
        0.0,
        Snapping {
            lines: &line_at_37,
            reach: 1.0,
            grid: Some(5.0),
        },
        1.0,
        &label,
    );
    assert_eq!(sides(&resized), [10.0, 10.0, 27.0, 10.0]);
    assert_eq!(guides.x, [37.0]);

    // Locked resize snaps the driven edge to the grid while keeping aspect ratio.
    let (locked_box, _) = resize_locked(
        &area(10.0, 10.0, 20.0, 10.0),
        Handle { x: 1, y: 1 },
        11.2,
        5.6,
        grid5,
        1.0,
        &label,
    );
    close(sides(&locked_box), [10.0, 10.0, 30.0, 15.0]);
}
