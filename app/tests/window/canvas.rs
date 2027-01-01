//! The label under the mouse: moving, resizing, snapping, turning, groups and
//! locked objects. What needs the real pointer of the system is in R6, R7 and R17
//! of the real window: a double click does not reach a view here that takes the
//! touches.

use std::path::PathBuf;
use std::time::Duration;

use barchasb::label::Label;
use barchasb_app::objects::ObjectType::{self, Ellipse, Line, Qr, Rectangle, Text};
use nsh_core::prelude::{Point, px};
use nsh_engine::Points;
use nsh_testing::{DragOptions, Headless};

use crate::helpers::*;

/// The window, and the file it saves to to see the label.
struct Canvas {
    app: Headless,
    file: PathBuf,
}

impl Canvas {
    fn new() -> Canvas {
        let mut app = start();
        let file = scratch().join("canvas.json");
        save_as(&mut app, &file);
        Canvas { app, file }
    }

    fn open(label: &str) -> Canvas {
        let file = scratch().join("canvas.json");
        std::fs::write(&file, label).unwrap();
        let mut app = start_with(Some(&file), &[("language", "en")]);
        see(&mut app, "canvas.json");
        Canvas { app, file }
    }

    /// Adds an object with this box, in millimetres. It stays selected.
    fn place(&mut self, object_type: ObjectType, x: f32, y: f32, width: f32, height: f32) {
        key(&mut self.app, "escape");
        add(&mut self.app, object_type);
        let s = &words().settings;
        for (name, value) in [(s.width, width), (s.height, height), (s.x, x), (s.y, y)] {
            set_number(&mut self.app, &mm(name), &value.to_string());
        }
    }

    /// The label as it is now.
    fn now(&mut self) -> Label {
        press(&mut self.app, words().top_bar.save);
        until_on(&mut self.app, &format!("label:{}", words().top_bar.save));
        label_in(&self.file)
    }

    /// x, y, width and height of the object at this place of the label.
    fn boxed(&mut self, index: usize) -> [f32; 4] {
        let area = *self.now().objects[index].area();
        [area.x_mm, area.y_mm, area.width_mm, area.height_mm]
    }

    /// Points of the screen for one millimetre of the label.
    fn scale(&mut self) -> f32 {
        let across = self.now().width_mm;
        let layout = self
            .app
            .screen()
            .layout("id:label")
            .unwrap()
            .expect("the label");
        layout.bounds.size.width.0 / across
    }

    fn by(&mut self, x_mm: f32, y_mm: f32) -> Point<Points> {
        let scale = self.scale();
        Point::new(px(x_mm * scale), px(y_mm * scale))
    }

    /// Drags what `selector` names from its middle by these millimetres.
    fn drag(&mut self, selector: &str, x_mm: f32, y_mm: f32, held: &str) {
        let by = self.by(x_mm, y_mm);
        if !held.is_empty() {
            self.app.hold_keys(held, true).unwrap();
        }
        self.app
            .drag(selector, by, DragOptions::default())
            .unwrap_or_else(|error| panic!("cannot drag {selector}: {error}"));
        if !held.is_empty() {
            self.app.hold_keys(held, false).unwrap();
        }
    }

    fn click(&mut self, selector: &str, held: &str) {
        // Two presses soon after each other are a double click.
        self.app.wait(Duration::from_millis(600)).unwrap();
        if !held.is_empty() {
            self.app.hold_keys(held, true).unwrap();
        }
        self.app
            .press(selector)
            .unwrap_or_else(|error| panic!("cannot press {selector}: {error}"));
        if !held.is_empty() {
            self.app.hold_keys(held, false).unwrap();
        }
    }

    fn selected(&self) -> usize {
        let screen = self.app.screen();
        let count = screen.count("id:canvas >> role:button").unwrap();
        (0..count)
            .filter(|i| {
                let selector = format!("id:canvas >> role:button >> nth={i}");
                screen.accessibility_state(&selector).unwrap().selected
            })
            .count()
    }

    /// Whether this handle can be seen. One that does not fit the object stays in
    /// place, but invisible.
    fn handle(&self, name: &str) -> bool {
        let style = self
            .app
            .screen()
            .view_style(&format!("id:handle-{name}"))
            .unwrap();
        style.is_some_and(|style| style.opacity > 0.0)
    }

    fn handles(&self) -> usize {
        ["n", "ne", "e", "se", "s", "sw", "w", "nw"]
            .iter()
            .filter(|name| self.handle(name))
            .count()
    }
}

/// The box of the object with this name.
fn object(object_type: ObjectType) -> String {
    let name = (words().object_names)(object_type);
    format!("id:canvas >> role:button[{name}]")
}

fn near(got: [f32; 4], wanted: [f32; 4], by: f32) {
    for i in 0..4 {
        assert!((got[i] - wanted[i]).abs() < by, "{got:?} is not {wanted:?}");
    }
}

#[test]
fn a_drag_moves_in_whole_tenths_and_is_one_step() {
    let mut c = Canvas::new();
    c.place(Rectangle, 10.0, 10.0, 20.0, 10.0);
    c.drag(&object(Rectangle), 20.04, 18.33, "alt");
    let [x, y, width, height] = c.boxed(0);
    assert!((x - 30.0).abs() < 0.3 && (y - 28.3).abs() < 0.3, "{x} {y}");
    assert_eq!([width, height], [20.0, 10.0]);
    for value in [x, y] {
        assert!(
            (value * 10.0 - (value * 10.0).round()).abs() < 1e-3,
            "{value}"
        );
    }
    press(&mut c.app, words().top_bar.undo);
    assert_eq!(c.boxed(0), [10.0, 10.0, 20.0, 10.0]);
    press(&mut c.app, words().top_bar.redo);
    assert_eq!(c.boxed(0), [x, y, 20.0, 10.0]);
}

#[test]
fn a_drag_stops_at_the_edges_of_the_label() {
    let mut c = Canvas::new();
    c.place(Rectangle, 10.0, 10.0, 20.0, 10.0);
    c.drag(&object(Rectangle), -60.0, -60.0, "");
    assert_eq!(c.boxed(0), [0.0, 0.0, 20.0, 10.0]);
    c.drag(&object(Rectangle), 105.0, 65.0, "");
    assert_eq!(c.boxed(0), [80.0, 50.0, 20.0, 10.0]);
}

#[test]
fn near_a_line_a_dragged_object_snaps_to_it_but_not_with_alt() {
    for (what, x, y, snapped) in [
        ("the left edge of the label", 0.4, 20.0, [0.0, 20.0]),
        ("the middle of the label", 39.6, 25.4, [40.0, 25.0]),
        ("the right and bottom edge", 79.6, 49.6, [80.0, 50.0]),
        ("the left edge of another object", 59.6, 20.0, [60.0, 20.0]),
        ("the right edge of another object", 64.6, 20.0, [65.0, 20.0]),
        (
            "the centre line of another object",
            62.6,
            20.0,
            [62.5, 20.0],
        ),
    ] {
        let mut c = Canvas::new();
        // The other object: left edge 60, centre 72.5, right edge 85.
        c.place(Ellipse, 60.0, 3.0, 25.0, 4.0);
        c.place(Rectangle, 10.0, 10.0, 20.0, 10.0);
        c.drag(&object(Rectangle), x - 10.0, y - 10.0, "");
        let got = c.boxed(1);
        assert_eq!(got[..2], snapped, "{what}");
        press(&mut c.app, words().top_bar.undo);
        c.drag(&object(Rectangle), x - 10.0, y - 10.0, "alt");
        let got = c.boxed(1);
        assert!(
            ((got[0] - x).powi(2) + (got[1] - y).powi(2)).sqrt() < 0.3,
            "{what}: {got:?}"
        );
    }
}

#[test]
fn five_screen_pixels_from_a_line_are_out_of_reach() {
    let mut c = Canvas::new();
    c.place(Rectangle, 10.0, 10.0, 20.0, 10.0);
    c.drag(&object(Rectangle), -9.2, 10.0, "");
    let [x, ..] = c.boxed(0);
    assert!(x > 0.5 && x < 1.3, "{x}");
}

#[test]
fn dragging_an_object_that_is_not_selected_moves_only_that_one() {
    let mut c = Canvas::new();
    c.place(Rectangle, 10.0, 10.0, 20.0, 10.0);
    c.place(Qr, 50.0, 30.0, 10.0, 10.0);
    c.drag(&object(Rectangle), 10.0, 0.0, "alt");
    assert_eq!(c.selected(), 1);
    assert_eq!(c.boxed(0)[..2], [20.0, 10.0]);
    assert_eq!(c.boxed(1)[..2], [50.0, 30.0]);
}

#[test]
fn escape_during_a_drag_puts_the_object_back_and_adds_no_step() {
    let mut c = Canvas::new();
    c.place(Rectangle, 10.0, 10.0, 20.0, 10.0);
    let by = c.by(30.0, 25.0);
    c.app
        .drag_and_hold(&object(Rectangle), by, DragOptions::default())
        .unwrap();
    key(&mut c.app, "delete");
    key(&mut c.app, "escape");
    c.app.drop_held().unwrap();
    assert_eq!(c.now().objects.len(), 1);
    assert_eq!(c.boxed(0), [10.0, 10.0, 20.0, 10.0]);
    assert_eq!(c.selected(), 1);
    // The step before the drag was setting Y.
    press(&mut c.app, words().top_bar.undo);
    assert_ne!(c.boxed(0)[1], 10.0);
}

#[test]
fn several_objects_move_together_keep_their_places_and_undo_as_one() {
    let mut c = Canvas::new();
    c.place(Rectangle, 10.0, 10.0, 20.0, 10.0);
    c.place(Qr, 40.0, 30.0, 10.0, 10.0);
    c.click(&object(Rectangle), "shift");
    assert_eq!(c.selected(), 2);
    // Further than the right edge allows.
    c.drag(&object(Qr), 85.0, 0.0, "alt");
    assert_eq!(c.boxed(0)[..2], [60.0, 10.0]);
    assert_eq!(c.boxed(1)[..2], [90.0, 30.0]);
    press(&mut c.app, words().top_bar.undo);
    assert_eq!(c.boxed(0)[..2], [10.0, 10.0]);
    assert_eq!(c.boxed(1)[..2], [40.0, 30.0]);
}

#[test]
fn each_handle_moves_its_sides_only_as_one_step() {
    let mut c = Canvas::new();
    c.place(Rectangle, 30.0, 20.0, 40.0, 20.0);
    assert_eq!(c.handles(), 8);
    for (name, wanted) in [
        ("nw", [25.0, 16.0, 45.0, 24.0]),
        ("n", [30.0, 16.0, 40.0, 24.0]),
        ("ne", [30.0, 16.0, 35.0, 24.0]),
        ("e", [30.0, 20.0, 35.0, 20.0]),
        ("se", [30.0, 20.0, 35.0, 16.0]),
        ("s", [30.0, 20.0, 40.0, 16.0]),
        ("sw", [25.0, 20.0, 45.0, 16.0]),
        ("w", [25.0, 20.0, 45.0, 20.0]),
    ] {
        c.drag(&format!("id:handle-{name}"), -5.0, -4.0, "alt");
        near(c.boxed(0), wanted, 0.3);
        press(&mut c.app, words().top_bar.undo);
        assert_eq!(c.boxed(0), [30.0, 20.0, 40.0, 20.0], "{name}");
    }
}

#[test]
fn a_resize_stops_at_the_edge_of_the_label_and_at_1_mm() {
    let mut c = Canvas::new();
    c.place(Rectangle, 30.0, 20.0, 40.0, 20.0);
    c.drag("id:handle-se", 40.0, 30.0, "");
    assert_eq!(c.boxed(0), [30.0, 20.0, 70.0, 40.0]);
    c.drag("id:handle-se", -90.0, -55.0, "");
    assert_eq!(c.boxed(0), [30.0, 20.0, 1.0, 1.0]);
}

#[test]
fn a_locked_shape_keeps_its_proportion_at_the_corners_and_sides() {
    let mut c = Canvas::new();
    c.place(Rectangle, 30.0, 20.0, 40.0, 20.0);
    press(&mut c.app, words().settings.lock_aspect);
    for (name, dx, dy, wanted) in [
        ("se", 10.0, 5.0, [30.0, 20.0, 50.0, 25.0]),
        ("nw", 10.0, 5.0, [40.0, 25.0, 30.0, 15.0]),
        ("e", 10.0, 0.0, [30.0, 17.5, 50.0, 25.0]),
        ("s", 0.0, 5.0, [25.0, 20.0, 50.0, 25.0]),
    ] {
        c.drag(&format!("id:handle-{name}"), dx, dy, "alt");
        let got = c.boxed(0);
        near(got, wanted, 0.4);
        assert!((got[2] / got[3] - 2.0).abs() < 0.01, "{name}: {got:?}");
        press(&mut c.app, words().top_bar.undo);
        assert_eq!(c.boxed(0), [30.0, 20.0, 40.0, 20.0], "{name}");
    }
    c.drag("id:handle-se", 40.0, 30.0, "");
    assert_eq!(c.boxed(0), [30.0, 20.0, 70.0, 35.0]);
}

#[test]
fn a_pulled_side_lands_on_a_near_line_and_not_with_alt() {
    let mut c = Canvas::new();
    c.place(Rectangle, 30.0, 20.0, 40.0, 20.0);
    c.drag("id:handle-e", 29.6, 0.0, "alt");
    assert!((c.boxed(0)[2] - 69.6).abs() < 0.15, "{:?}", c.boxed(0));
    press(&mut c.app, words().top_bar.undo);
    c.drag("id:handle-e", 29.6, 0.0, "");
    assert_eq!(c.boxed(0), [30.0, 20.0, 70.0, 20.0]);
}

#[test]
fn escape_during_a_resize_brings_the_size_back_and_adds_no_step() {
    let mut c = Canvas::new();
    c.place(Rectangle, 30.0, 20.0, 40.0, 20.0);
    c.drag("id:handle-e", 29.6, 0.0, "");
    let by = c.by(0.0, 10.0);
    c.app
        .drag_and_hold("id:handle-s", by, DragOptions::default())
        .unwrap();
    key(&mut c.app, "escape");
    c.app.drop_held().unwrap();
    assert_eq!(c.boxed(0), [30.0, 20.0, 70.0, 20.0]);
    // The step before is the first resize, not the one that was given up.
    press(&mut c.app, words().top_bar.undo);
    assert_eq!(c.boxed(0), [30.0, 20.0, 40.0, 20.0]);
}

#[test]
fn a_line_has_a_handle_at_each_end_which_changes_only_its_length() {
    for (width, height, end, other, longer) in [
        (40.0, 0.5, "e", "w", [30.0, 10.0, 50.0, 0.5]),
        (0.5, 40.0, "s", "n", [30.0, 10.0, 0.5, 45.0]),
    ] {
        let mut c = Canvas::new();
        c.place(Line, 30.0, 10.0, width, height);
        assert_eq!(c.handles(), 2);
        assert!(c.handle(other) && c.handle(end));
        let (dx, dy) = if width > height {
            (10.0, 5.0)
        } else {
            (5.0, 5.0)
        };
        c.drag(&format!("id:handle-{end}"), dx, dy, "alt");
        near(c.boxed(0), longer, 0.3);
    }
}

#[test]
fn a_thin_line_or_a_small_square_still_moves_when_dragged_by_its_middle() {
    for (object_type, width, height) in
        [(Line, 40.0, 0.5), (Line, 0.5, 40.0), (Rectangle, 2.0, 2.0)]
    {
        let mut c = Canvas::new();
        c.place(object_type, 30.0, 10.0, width, height);
        c.drag(&object(object_type), 10.0, 5.0, "alt");
        let got = c.boxed(0);
        assert_eq!([got[2], got[3]], [width, height]);
        assert!(
            (got[0] - 40.0).abs() + (got[1] - 15.0).abs() < 0.6,
            "{got:?}"
        );
    }
}

/// A rectangle and a QR code, nothing selected.
fn two() -> Canvas {
    let mut c = Canvas::new();
    c.place(Rectangle, 10.0, 10.0, 20.0, 10.0);
    // Not under the middle of the label, where the selection rectangles begin.
    c.place(Qr, 55.0, 33.0, 8.0, 8.0);
    key(&mut c.app, "escape");
    assert_eq!(c.selected(), 0);
    c
}

#[test]
fn only_a_single_object_has_handles() {
    let mut c = two();
    key(&mut c.app, "ctrl+a");
    assert_eq!(c.selected(), 2);
    assert_eq!(c.handles(), 0);
}

#[test]
fn a_selection_rectangle_selects_what_lies_completely_inside_and_shift_adds() {
    let mut c = two();
    // The canvas is pressed in its middle, which is the middle of the label.
    c.drag("id:canvas", -45.0, -25.0, "");
    assert_eq!(c.selected(), 1, "the rectangle, from 5, 5 to 50, 30");
    c.drag("id:canvas", 15.0, 15.0, "shift");
    assert_eq!(c.selected(), 2);
    c.drag("id:canvas", 45.0, -25.0, "");
    assert_eq!(c.selected(), 0);
    assert_eq!(c.now().objects.len(), 2);
}

#[test]
fn escape_during_a_selection_rectangle_keeps_the_selection_as_it_was() {
    let mut c = two();
    c.click(&object(Qr), "");
    let by = c.by(-45.0, -25.0);
    c.app.hold_keys("shift", true).unwrap();
    c.app
        .drag_and_hold("id:canvas", by, DragOptions::default())
        .unwrap();
    key(&mut c.app, "escape");
    c.app.drop_held().unwrap();
    c.app.hold_keys("shift", false).unwrap();
    assert_eq!(c.selected(), 1);
    assert_eq!(value(&c.app, words().settings.data), "barchasb");
}

#[test]
fn click_shift_click_and_a_click_on_one_of_several() {
    let mut c = two();
    c.click(&object(Rectangle), "");
    c.click(&object(Qr), "shift");
    assert_eq!(c.selected(), 2);
    c.click(&object(Qr), "shift");
    assert_eq!(c.selected(), 1);
    c.click(&object(Qr), "shift");
    c.click(&object(Qr), "");
    assert_eq!(c.selected(), 1);
    assert_eq!(value(&c.app, words().settings.data), "barchasb");
}

#[test]
fn shift_drag_of_another_object_adds_it_and_moves_both() {
    let mut c = two();
    c.click(&object(Rectangle), "");
    c.drag(&object(Qr), 10.0, 0.0, "shift");
    assert_eq!(c.selected(), 2);
    assert_eq!(c.boxed(0)[0], 20.0);
}

// --- Groups ---

/// A rectangle and a text in one group, and a QR code. Nothing is selected.
fn grouped() -> Canvas {
    let mut c = Canvas::new();
    c.place(Rectangle, 10.0, 10.0, 10.0, 10.0);
    c.place(Text, 30.0, 18.0, 10.0, 10.0);
    c.place(Qr, 70.0, 40.0, 10.0, 10.0);
    key(&mut c.app, "escape");
    c.click(&object(Rectangle), "");
    c.click(&object(Text), "shift");
    press(&mut c.app, words().settings.make_group);
    see(&mut c.app, &(words().settings.group)(2));
    key(&mut c.app, "escape");
    c
}

#[test]
fn a_click_selects_the_group_and_a_group_has_no_handles() {
    let mut c = grouped();
    c.click(&object(Rectangle), "");
    assert_eq!(c.selected(), 2);
    assert_eq!(c.handles(), 0);
    see(&mut c.app, &(words().settings.group)(2));
    c.click(&object(Qr), "");
    assert_eq!(c.selected(), 1);
    c.click(&object(Rectangle), "shift");
    assert_eq!(c.selected(), 3);
    see(&mut c.app, &(words().settings.several)(3));
    c.click(&object(Text), "");
    assert_eq!(c.selected(), 2);
}

#[test]
fn dragging_one_object_moves_its_group_as_one_step() {
    let mut c = grouped();
    c.drag(&object(Text), 20.0, 10.0, "alt");
    let after = [c.boxed(0), c.boxed(1), c.boxed(2)];
    near(after[0], [30.0, 20.0, 10.0, 10.0], 0.3);
    near(after[1], [50.0, 28.0, 10.0, 10.0], 0.3);
    assert_eq!(after[2], [70.0, 40.0, 10.0, 10.0]);
    press(&mut c.app, words().top_bar.undo);
    assert_eq!(c.boxed(0), [10.0, 10.0, 10.0, 10.0]);
    assert_eq!(c.boxed(1), [30.0, 18.0, 10.0, 10.0]);
}

#[test]
fn a_selection_rectangle_must_hold_the_whole_group() {
    let mut c = grouped();
    // From the middle of the label, 50, 30, to 25, 15: only the text is inside.
    c.drag("id:canvas", -25.0, -15.0, "");
    assert_eq!(c.selected(), 0);
    // To 5, 5: both of the group.
    c.drag("id:canvas", -45.0, -25.0, "");
    assert_eq!(c.selected(), 2);
}

// --- Locked objects ---

fn rectangle_json(x: f32, y: f32, width: f32, height: f32, more: &str) -> String {
    format!(
        r#"{{"type":"rectangle","x_mm":{x},"y_mm":{y},"width_mm":{width},"height_mm":{height},"line_mm":0.5{more}}}"#
    )
}

fn label_of(objects: &[String]) -> String {
    format!(
        r#"{{"width_mm":100,"height_mm":60,"gap_mm":2,"objects":[{}]}}"#,
        objects.join(",")
    )
}

#[test]
fn a_locked_object_stays_under_the_mouse_and_has_no_handles() {
    let mut c = Canvas::open(&label_of(&[rectangle_json(
        30.0,
        10.0,
        20.0,
        10.0,
        r#","locked":true"#,
    )]));
    c.click(&object(Rectangle), "");
    assert_eq!(c.selected(), 1);
    assert_eq!(c.handles(), 0);
    c.drag(&object(Rectangle), 20.0, 20.0, "alt");
    assert_eq!(c.boxed(0), [30.0, 10.0, 20.0, 10.0]);
    assert!(!marked(&c.app));
}

#[test]
fn a_drag_from_a_locked_object_draws_the_selection_rectangle() {
    let mut c = Canvas::open(&label_of(&[
        rectangle_json(0.0, 0.0, 100.0, 60.0, r#","locked":true"#),
        rectangle_json(20.0, 20.0, 5.0, 5.0, ""),
        rectangle_json(40.0, 20.0, 5.0, 5.0, ""),
        rectangle_json(80.0, 40.0, 5.0, 5.0, ""),
    ]));
    // The frame's middle is 50, 30: from there to 10, 10.
    c.drag(
        "id:canvas >> role:button[Rectangle] >> nth=0",
        -40.0,
        -20.0,
        "",
    );
    assert_eq!(c.selected(), 2);
    assert!(!marked(&c.app));
}

#[test]
fn on_a_turned_label_dragging_and_resizing_move_by_millimetres() {
    let mut c = Canvas::new();
    c.place(Rectangle, 10.0, 10.0, 20.0, 10.0);
    key(&mut c.app, "escape");
    press_words(&mut c.app, words().settings.turn_label);
    let turned = c.now();
    assert_eq!((turned.width_mm, turned.height_mm), (60.0, 100.0));
    c.app.wait(Duration::from_millis(800)).unwrap();
    rest(&mut c.app, "the turned label", |app| {
        let at = app.screen().layout(&object(Rectangle)).unwrap();
        at.map(|at| at.bounds)
    });
    c.drag(&object(Rectangle), 5.0, 30.0, "alt");
    near(c.boxed(0), [45.0, 40.0, 10.0, 20.0], 0.4);
    c.drag("id:handle-s", 0.0, 10.0, "alt");
    near(c.boxed(0), [45.0, 40.0, 10.0, 30.0], 0.4);
    // It stops at the new edges.
    c.drag(&object(Rectangle), 10.0, 35.0, "alt");
    near(c.boxed(0), [50.0, 70.0, 10.0, 30.0], 0.4);
}

/// A number typed into a field counts before a handle is pulled.
#[test]
fn a_typed_width_is_there_when_a_handle_is_pulled_at_once() {
    let mut c = Canvas::new();
    c.place(Rectangle, 30.0, 20.0, 40.0, 20.0);
    // Measured now: it saves the label, which leaves the field.
    let by = c.by(-5.0, 0.0);
    fill(&mut c.app, &mm(words().settings.width), "50");
    c.app.hold_keys("alt", true).unwrap();
    c.app
        .drag("id:handle-e", by, DragOptions::default())
        .unwrap();
    c.app.hold_keys("alt", false).unwrap();
    near(c.boxed(0), [30.0, 20.0, 45.0, 20.0], 0.3);
}

/// A drag would not follow a label that moves or grows under the pointer.
#[test]
fn the_wheel_does_nothing_while_something_is_dragged() {
    let mut c = Canvas::new();
    c.place(Rectangle, 30.0, 20.0, 40.0, 20.0);
    let by = c.by(5.0, 0.0);
    c.app
        .drag_and_hold(&object(Rectangle), by, DragOptions::default())
        .unwrap();
    let label = |c: &Canvas| c.app.screen().layout("id:label").unwrap().unwrap().bounds;
    let before = label(&c);
    c.app
        .wheel("id:canvas", Point::new(px(0.0), px(200.0)))
        .unwrap();
    c.app.hold_keys("ctrl", true).unwrap();
    c.app
        .wheel("id:canvas", Point::new(px(0.0), px(-200.0)))
        .unwrap();
    c.app.hold_keys("ctrl", false).unwrap();
    c.app.wait(Duration::from_millis(500)).unwrap();
    let after = label(&c);
    c.app.drop_held().unwrap();
    assert_eq!(before, after);
    // Without a drag the same turn of the wheel does zoom.
    c.app.wait(Duration::from_millis(600)).unwrap();
    c.app.hold_keys("ctrl", true).unwrap();
    c.app
        .wheel("id:canvas", Point::new(px(0.0), px(-200.0)))
        .unwrap();
    c.app.hold_keys("ctrl", false).unwrap();
    wait(&mut c.app, "the label larger", |app| {
        let now = app.screen().layout("id:label").unwrap().unwrap().bounds;
        now.size.width.0 > before.size.width.0 + 1.0
    });
}

#[test]
fn grid_toggles_shows_steps_in_active_unit_persists_and_snaps_move_and_resize() {
    use barchasb_app::unit::Unit;
    use nsh_testing::MemoryStorage;

    let storage = MemoryStorage::new([("language".to_string(), "en".to_string())]);
    let mut app = start_keeping(storage.clone());
    let file = scratch().join("grid.json");
    save_as(&mut app, &file);
    let t = &words().top_bar;

    assert!(!app.screen().matches("id:grid").unwrap());
    press(&mut app, t.grid);
    app.wait_for_within("id:grid", WAIT).unwrap();

    // Step menu lists 1, 2, 5, 10 mm and updates check mark.
    press(&mut app, t.grid_size);
    for step in 0..4 {
        see(&mut app, &(t.grid_step)(step, Unit::Mm));
    }
    press_words(&mut app, &(t.grid_step)(3, Unit::Mm));
    press(&mut app, t.grid_size);
    assert_eq!(
        app.screen()
            .accessibility_state(&format!(
                "role:menuitemradio[{}]",
                (t.grid_step)(3, Unit::Mm)
            ))
            .unwrap()
            .checked,
        Some(nsh_core::Checked::True)
    );
    app.back().unwrap();

    // Switching unit to inch changes step menu labels to fractions of an inch.
    press(&mut app, words().settings.inch);
    press(&mut app, t.grid_size);
    for step in 0..4 {
        see(&mut app, &(t.grid_step)(step, Unit::Inch));
    }
    app.back().unwrap();

    // Turning off, picking a step turns grid back on.
    press(&mut app, words().settings.mm);
    press(&mut app, t.grid);
    gone(&mut app, "id:grid");
    press(&mut app, t.grid_size);
    press_words(&mut app, &(t.grid_step)(2, Unit::Mm)); // 5 mm
    app.wait_for_within("id:grid", WAIT).unwrap();

    // Persists across restart.
    wait(&mut app, "grid stored", |_| {
        storage.entries().contains_key("grid")
    });
    drop(app);
    let app = start_keeping(storage);
    assert!(app.screen().matches("id:grid").unwrap());
    drop(app);

    // Dragging & resizing snap to the 5 mm grid (lines take priority; Alt disables both).
    let mut c = Canvas::new();
    press(&mut c.app, t.grid);
    c.app.wait_for_within("id:grid", WAIT).unwrap();
    c.place(Ellipse, 52.6, 3.0, 20.0, 4.0);
    c.place(Rectangle, 10.0, 10.0, 20.0, 10.0);

    // Dropped at 12.2 mm -> lands on 10 mm grid line.
    c.drag(&object(Rectangle), 2.2, 0.0, "");
    assert_eq!(c.boxed(1)[0], 10.0);

    // With Alt held -> lands near 12.2 mm (grid disabled).
    c.drag(&object(Rectangle), 2.2, 0.0, "alt");
    assert!((c.boxed(1)[0] - 12.2).abs() < 0.3, "{:?}", c.boxed(1));
    press(&mut c.app, t.undo);

    // Near the edge of the other object (52.6 mm) -> snaps to 52.6 mm, not 55 mm.
    c.drag(&object(Rectangle), 42.2, 0.0, "");
    assert!((c.boxed(1)[0] - 52.6).abs() < 1e-3, "{:?}", c.boxed(1));
    press(&mut c.app, t.undo);

    // Resizing snaps to 5 mm grid; Alt disables snapping.
    c.drag("id:handle-e", 7.2, 0.0, "");
    assert_eq!(c.boxed(1)[2], 25.0);
    press(&mut c.app, t.undo);
    c.drag("id:handle-e", 7.2, 0.0, "alt");
    assert!((c.boxed(1)[2] - 27.2).abs() < 0.3, "{:?}", c.boxed(1));
}
