//! The label on its roll, and what the pointer does on it: dragging, resizing,
//! selecting, scrolling and zooming with the wheel.
//!
//! The canvas scrolls in both directions, so it keeps its own offset. The label
//! is never mirrored: x runs from the left.

mod grid;
mod marks;
mod motion;
mod object;
mod paper;
pub mod smear;

use std::collections::HashMap;
use std::time::Duration;

use barchasb::label::Object;
use nsh_core::element::{AnimatedValue, ResponderEvent, TouchClaim, animated_value};
use nsh_core::prelude::*;
use nsh_core::{MouseEvent, WheelDelta, WheelEvent};

use self::motion::{Movable, Passing, Shown};
use crate::geometry::{Handle, is_sideways};
use crate::gestures;
use crate::leave_field;
use crate::state::{State, state};
use crate::ui::theme::neighbour;
use crate::view::snap_to_pixel;

/// The free space around the label when it fits the window: across the roll, and
/// along it, where the next labels are.
const ACROSS_SPACE: f32 = 48.0;
const ALONG_SPACE: f32 = 72.0;
/// How much wider the backing paper is than the label, on each side.
const PAPER_MARGIN_MM: f32 = 2.0;
const CORNER_MM: f32 = 2.0;
/// A wheel turn of this many points doubles the zoom.
const WHEEL_DOUBLE: f32 = 300.0;
/// One notch of a mouse wheel, in points. It zooms to 1.35 times the size.
const NOTCH: f32 = 129.0;
/// How long the scale must rest before the pictures of the objects are drawn
/// for it. Until then the ones that are there are stretched.
const PICTURES_AFTER: Duration = Duration::from_millis(100);
/// The width of a scroll bar, where its thumb can be taken, and of the thumb.
const BAR: f32 = 8.0;
const THUMB: f32 = 3.0;
/// The shortest thumb of a scroll bar.
const SHORTEST_THUMB: f32 = 24.0;

/// Where everything lies, in points. The content is as big as the canvas, or
/// bigger when the label is zoomed in.
#[derive(Clone, Copy, PartialEq)]
struct Layout {
    /// Points per millimetre.
    scale: f32,
    /// The scale at which the label fits.
    fit: f32,
    canvas: (f32, f32),
    content: (f32, f32),
    /// Of the label in the content.
    left: f32,
    top: f32,
    label_width: f32,
    label_height: f32,
    /// From one label on the roll to the next.
    step: f32,
    sideways: bool,
    /// How far the label is turned on the roll.
    rotation: i32,
}

fn layout_of(state: State, canvas: (f32, f32)) -> Layout {
    let (width_mm, height_mm, gap_mm, rotation) = state.editor.label.with(|label| {
        let size = (label.width_mm, label.height_mm, label.gap_mm);
        (size.0, size.1, size.2, label.rotation)
    });
    let sideways = is_sideways(rotation);
    // The free space beside the label and above it.
    let mut space = if sideways {
        (ALONG_SPACE, ACROSS_SPACE)
    } else {
        (ACROSS_SPACE, ALONG_SPACE)
    };
    // In a low window the label needs the height more than the roll around it.
    if window().height.0 < 600.0 {
        space.1 = space.1.min(canvas.1 / 6.0);
    }
    // The paper is wider than the label: beside it, or above and below it.
    let paper = 2.0 * PAPER_MARGIN_MM;
    let (beside, above) = if sideways { (0.0, paper) } else { (paper, 0.0) };
    let fit = f32::min(
        (canvas.0 - 2.0 * space.0) / (width_mm + beside),
        (canvas.1 - 2.0 * space.1) / (height_mm + above),
    )
    .max(0.0);
    let scale = state.view.scale_to_fit(fit);
    let label_width = snap_to_pixel(width_mm * scale);
    let label_height = snap_to_pixel(height_mm * scale);
    let content = (
        canvas.0.max(label_width + 2.0 * space.0),
        canvas.1.max(label_height + 2.0 * space.1),
    );
    let along = if sideways { label_width } else { label_height };
    Layout {
        step: along + snap_to_pixel(gap_mm * scale),
        scale,
        fit,
        canvas,
        content,
        left: snap_to_pixel((content.0 - label_width) / 2.0),
        top: snap_to_pixel((content.1 - label_height) / 2.0),
        label_width,
        label_height,
        sideways,
        rotation,
    }
}

/// What all parts of the canvas share. `Copy`: closures take it as they take a
/// signal.
#[derive(Clone, Copy)]
struct Canvas {
    state: State,
    layout: Memo<Layout>,
    /// The scale that the pictures of the objects are drawn for.
    picture_scale: Signal<f32>,
    /// How far the canvas is scrolled.
    offset: Signal<(f32, f32)>,
    /// What runs for the canvas goes on with it.
    owner: Owner,

    /// All that can be seen, and what of it runs through the printer.
    sheet: Movable,
    roll: Movable,
    sheet_element: ElementRef,
    /// The scale and the opacity of a label that opens.
    label_in: (AnimatedValue, AnimatedValue),
    shadow: Signal<bool>,
    /// The pictures that only pass: see `motion`.
    passing: Signal<Vec<Passing>>,
    /// Where the old label of a row change is, from the new one.
    roll_back: (AnimatedValue, AnimatedValue),
    old_opacity: Stored<Option<AnimatedValue>>,
    /// The number of the newest passing picture, and of the newest that has
    /// loaded.
    numbers: Stored<u32>,
    loaded: Stored<u32>,
    /// Counts the changes of the row and the ends of them.
    page: Stored<u32>,

    /// The pictures of the objects that are seen now, by id.
    shown: Stored<HashMap<u32, Shown>>,
    /// How many objects are being drawn.
    drawing: Stored<u32>,
    /// The label that was last seen, and its objects: one that is not among them
    /// is new.
    known: Stored<(u32, Vec<u32>)>,

    /// Where the pointer was for the last zoom of the wheel.
    wheel_at: Stored<Option<(f32, f32)>>,
    /// Whether Alt is held, and how far the pointer is from where it was pressed,
    /// in millimetres.
    alt: Stored<bool>,
    dragged: Stored<(f32, f32)>,
}

impl Canvas {
    /// Enough to fill the corners too, while the label turns or is still bigger.
    fn roll_length(self) -> f32 {
        let layout = self.layout.get();
        2.0 * layout.content.0.hypot(layout.content.1)
    }

    /// How far the canvas is really scrolled: never beyond the content.
    fn scrolled(self, layout: Layout) -> (f32, f32) {
        let (x, y) = self.offset.get();
        (
            x.min(layout.content.0 - layout.canvas.0).max(0.0),
            y.min(layout.content.1 - layout.canvas.1).max(0.0),
        )
    }

    fn scroll_to(self, x: f32, y: f32) {
        self.offset.set((x, y));
        let layout = self.layout.get_untracked();
        // Kept within the content, so that scrolling back begins at once.
        self.offset.set(untracked(|| self.scrolled(layout)));
    }

    /// When the zoom changes, one point of the label stays where it is: the one
    /// under the pointer for the wheel, else the one in the middle.
    fn keep_point(self, before: Layout, now: Layout) {
        let at = self
            .wheel_at
            .replace(None)
            .unwrap_or((now.canvas.0 / 2.0, now.canvas.1 / 2.0));
        let scrolled = untracked(|| self.scrolled(before));
        let factor = now.scale / before.scale;
        self.scroll_to(
            now.left + (scrolled.0 + at.0 - before.left) * factor - at.0,
            now.top + (scrolled.1 + at.1 - before.top) * factor - at.1,
        );
    }

    /// What every press on the label does first.
    fn grab(self, event: &ResponderEvent) {
        // A field that is being typed in takes its value before anything changes.
        leave_field(self.state);
        // Everything has to be where it is pressed.
        self.sheet.stop();
        motion::end_page(self);
        self.alt.replace(event.modifiers.alt);
        self.dragged.replace((0.0, 0.0));
    }

    fn press_background(self, event: &ResponderEvent) {
        self.grab(event);
        let layout = self.layout.get_untracked();
        let scrolled = untracked(|| self.scrolled(layout));
        let x = (event.location.x.0 + scrolled.0 - layout.left) / layout.scale;
        let y = (event.location.y.0 + scrolled.1 - layout.top) / layout.scale;
        gestures::start_band(self.state, x, y, event.modifiers.shift);
    }

    fn press_object(self, object: &Object, event: &ResponderEvent) {
        self.grab(event);
        let editor = self.state.editor;
        let area = object.area();
        let shift = event.modifiers.shift;
        // A locked object cannot be dragged: this begins a selection, as on the
        // empty label.
        if area.locked {
            let scale = self.layout.get_untracked().scale;
            let x = area.x_mm + event.location.x.0 / scale;
            let y = area.y_mm + event.location.y.0 / scale;
            gestures::start_band(self.state, x, y, shift);
        }
        let selected = || editor.selected.with_untracked(|ids| ids.contains(&area.id));
        if shift {
            editor.toggle(area.id);
        } else if !selected() {
            editor.select_whole(area.id);
        }
        if !area.locked && selected() {
            gestures::start_move(self.state, area.id, shift);
        }
    }

    fn press_handle(self, id: u32, handle: Handle, event: &ResponderEvent) {
        self.grab(event);
        // Read only now: `grab` takes what was typed in a field.
        if let Some(object) = self.state.editor.object(id) {
            gestures::start_resize(self.state, &object, handle);
        }
    }

    /// Lets the element take the pointer when it is pressed, and follows it until
    /// it is let go, also outside the window.
    fn follows_pointer(self, element: View) -> View {
        let state = self.state;
        element
            .claim_touches(TouchClaim::on_start())
            .on_responder_move(move |event: &ResponderEvent| {
                let scale = self.layout.get_untracked().scale;
                let by = (
                    event.gesture.delta.x.0 / scale,
                    event.gesture.delta.y.0 / scale,
                );
                self.dragged.replace(by);
                gestures::move_to(state, by.0, by.1, self.alt.get());
            })
            .on_responder_release(move |_: &ResponderEvent| gestures::finish(state))
            .on_responder_terminate(move |_: &ResponderEvent| gestures::finish(state))
    }

    /// Alt can be pressed and let go during a drag.
    fn move_mouse(self, event: &MouseEvent) {
        let alt = event.modifiers.alt;
        if self.alt.replace(alt) != alt && self.state.live.pressed.get_untracked() {
            let (x, y) = self.dragged.get();
            gestures::move_to(self.state, x, y, alt);
        }
    }

    fn turn_wheel(self, event: &WheelEvent) {
        // Under a pressed pointer the label stays still: a drag would not follow.
        if self.state.live.pressed.get_untracked() {
            return;
        }
        let (mut x, mut y) = match event.delta {
            WheelDelta::Lines(lines) => (lines.x * NOTCH, lines.y * NOTCH),
            WheelDelta::Points(points) => (points.x.0, points.y.0),
        };
        if event.modifiers.ctrl {
            self.wheel_at
                .replace(Some((event.position.x.0, event.position.y.0)));
            self.state.view.zoom_by((-y / WHEEL_DOUBLE).exp2());
            return;
        }
        // With Shift, the wheel scrolls sideways.
        if event.modifiers.shift {
            (x, y) = (x + y, 0.0);
        }
        let layout = self.layout.get_untracked();
        let scrolled = untracked(|| self.scrolled(layout));
        self.scroll_to(scrolled.0 + x, scrolled.1 + y);
    }
}

/// The canvas, which fills its parent. Only in the window, where the state is.
pub fn canvas_view() -> View {
    let state = state();
    let size = signal((0.0_f32, 0.0_f32));
    let canvas = Canvas {
        state,
        layout: computed(move || layout_of(state, size.get())),
        picture_scale: signal(0.0),
        offset: signal((0.0, 0.0)),
        owner: Owner::current(),
        sheet: Movable::new(),
        roll: Movable::new(),
        sheet_element: element_ref(),
        label_in: (animated_value(1.0), animated_value(1.0)),
        shadow: signal(true),
        passing: signal(Vec::new()),
        roll_back: (animated_value(0.0), animated_value(0.0)),
        old_opacity: stored(None),
        numbers: stored(0),
        loaded: stored(0),
        page: stored(0),
        shown: stored(HashMap::new()),
        drawing: stored(0),
        known: stored((0, Vec::new())),
        wheel_at: stored(None),
        alt: stored(false),
        dragged: stored((0.0, 0.0)),
    };
    let layout = canvas.layout;
    // For the zoom that the top bar shows.
    effect(move || state.view.fit_scale.set(layout.get().fit));
    draw_when_rested(canvas);

    let scrolled = computed(move || canvas.scrolled(layout.get()));
    let content = view()
        .absolute()
        .left_0()
        .top_0()
        .w(move || px(layout.get().content.0))
        .h(move || px(layout.get().content.1))
        .translate_x(move || px(-scrolled.get().0))
        .translate_y(move || px(-scrolled.get().1))
        // In a very low window there is no room to show the label.
        .style_when(move || layout.get().scale <= 0.0, |style| style.hidden())
        // Beside the objects and the handles, only the canvas itself takes a
        // press: where it was pressed is measured from the view that takes it.
        .pointer_events(PointerEvents::BoxNone)
        .child(sheet(canvas));

    motion::follow_changes(canvas);

    let background = view()
        .flex_1()
        .relative()
        .direction(LayoutDirection::Ltr)
        .test_id("canvas")
        .on_layout(move |frame: &Bounds<Points>| {
            size.set((frame.size.width.0, frame.size.height.0))
        })
        .on_wheel(move |event: &WheelEvent| canvas.turn_wheel(event))
        .on_mouse_move(move |event: &MouseEvent| canvas.move_mouse(event))
        .style_when(
            move || state.live.lifted.with(|ids| !ids.is_empty()),
            |style| style.cursor(Cursor::Move),
        )
        .on_responder_grant(move |event: &ResponderEvent| canvas.press_background(event))
        .child(content)
        .child(scroll_bar(canvas, true))
        .child(scroll_bar(canvas, false));
    canvas.follows_pointer(background)
}

/// Keeps `picture_scale` at the shown scale, but changes it only when that has
/// rested: drawing every picture again for each step of a zoom would be slow.
fn draw_when_rested(canvas: Canvas) {
    let scale = computed(move || canvas.layout.get().scale);
    let timer = stored(None::<Spawned<()>>);
    effect(move || {
        let scale = scale.get();
        // There is no picture yet that could be stretched.
        if canvas.picture_scale.get_untracked() == 0.0 {
            canvas.picture_scale.set(scale);
            return;
        }
        let next = canvas
            .owner
            .run(|| set_timeout(PICTURES_AFTER, move || canvas.picture_scale.set(scale)));
        if let Some(last) = timer.replace(Some(next)) {
            last.cancel();
        }
    });
}

/// The paper with the empty labels, and the label.
fn sheet(canvas: Canvas) -> View {
    let layout = canvas.layout;

    // The labels before (-1, -2, ...) and after on the roll.
    let neighbours = computed(move || {
        let count = (canvas.roll_length() / 2.0 / layout.get().step).ceil();
        (1..=count.min(50.0) as i32)
            .flat_map(|i| [-i, i])
            .collect::<Vec<i32>>()
    });
    let neighbour_labels = each(
        neighbours,
        |number: &i32| *number,
        move |number, _| {
            let number = number.get_untracked() as f32;
            let away = move || {
                let layout = layout.get();
                if layout.sideways {
                    (number * layout.step, 0.0)
                } else {
                    (0.0, number * layout.step)
                }
            };
            view()
                .absolute()
                .left(move || px(layout.get().left + away().0))
                .top(move || px(layout.get().top + away().1))
                .w(move || px(layout.get().label_width))
                .h(move || px(layout.get().label_height))
                .rounded(move || px(CORNER_MM * layout.get().scale))
                .bg(neighbour)
                .pointer_events(PointerEvents::None)
        },
    );

    let roll = view()
        .absolute()
        .inset_0()
        .pointer_events(PointerEvents::BoxNone)
        .child(neighbour_labels)
        .child(label(canvas));
    let sheet = view()
        .absolute()
        .inset_0()
        .element_ref(&canvas.sheet_element)
        .pointer_events(PointerEvents::BoxNone)
        .child(paper::backing_paper(canvas))
        .child(canvas.roll.bind(roll));
    canvas.sheet.bind(sheet)
}

/// The white label and all that is on it.
fn label(canvas: Canvas) -> View {
    let layout = canvas.layout;
    let state = canvas.state;
    let objects = computed(move || state.editor.label.with(|label| label.objects.clone()));
    let id = |object: &Object| object.area().id;

    // The pictures lie in the order of the objects, and the boxes above all of
    // them.
    let pictures = view()
        .absolute()
        .inset_0()
        .pointer_events(PointerEvents::None)
        .child(each(objects, id, move |one, _| {
            object::picture(canvas, one)
        }));
    let boxes = view()
        .absolute()
        .inset_0()
        .pointer_events(PointerEvents::BoxNone)
        .child(each(objects, id, move |one, _| {
            object::click_box(canvas, one)
        }));
    let passing = view()
        .absolute()
        .inset_0()
        .pointer_events(PointerEvents::None)
        .child(each(
            canvas.passing,
            |passing: &Passing| passing.number(),
            move |passing, _| motion::passing_picture(canvas, passing),
        ));

    view()
        .absolute()
        .left(move || px(layout.get().left))
        .top(move || px(layout.get().top))
        .w(move || px(layout.get().label_width))
        .h(move || px(layout.get().label_height))
        .rounded(move || px(CORNER_MM * layout.get().scale))
        .bg(white())
        .style_when(canvas.shadow, |style| style.shadow_md())
        .pointer_events(PointerEvents::BoxNone)
        .test_id("label")
        .bind_scale(&canvas.label_in.0)
        .bind_opacity(&canvas.label_in.1)
        .child(grid::grid(canvas))
        .child(pictures)
        .child(boxes)
        // A frame moves with its group: that of a locked one stays.
        .child(marks::group_frames(canvas))
        .child(marks::selection_handles(canvas))
        .children(marks::guides(canvas))
        .child(marks::band(canvas))
        // The old label of a row change, the blur, and what was removed.
        .child(passing)
}

/// A thin bar at the right or at the bottom edge, seen when the content is bigger
/// than the canvas in that direction. Its thumb can be dragged.
fn scroll_bar(canvas: Canvas, upright: bool) -> View {
    let layout = canvas.layout;
    let along = move |pair: (f32, f32)| if upright { pair.1 } else { pair.0 };
    let shown = move || {
        let layout = layout.get();
        along(layout.content) > along(layout.canvas) + 0.5
    };
    // Where the thumb begins and how long it is.
    let thumb = move || {
        let layout = layout.get();
        let (view_length, content) = (along(layout.canvas), along(layout.content));
        let length = (view_length * view_length / content).max(SHORTEST_THUMB);
        let scrolled = along(canvas.scrolled(layout));
        let at = scrolled / (content - view_length).max(1.0) * (view_length - length);
        (at, length)
    };
    let pressed_at = stored(0.0_f32);
    let thumb_view = view()
        .absolute()
        .rounded_full()
        .bg(|| nsh_base::theme().foreground.opacity(0.22))
        .hit_slop(EdgeInsets::all(px(BAR - THUMB)))
        .claim_touches(TouchClaim::on_start())
        .on_responder_grant(move |_: &ResponderEvent| {
            let layout = layout.get_untracked();
            pressed_at.replace(along(untracked(|| canvas.scrolled(layout))));
        })
        .on_responder_move(move |event: &ResponderEvent| {
            let layout = layout.get_untracked();
            let (_, length) = untracked(thumb);
            let way = (along(layout.canvas) - length).max(1.0);
            let content = along(layout.content) - along(layout.canvas);
            let moved = if upright {
                event.gesture.delta.y.0
            } else {
                event.gesture.delta.x.0
            };
            let to = pressed_at.get() + moved / way * content;
            let scrolled = untracked(|| canvas.scrolled(layout));
            if upright {
                canvas.scroll_to(scrolled.0, to);
            } else {
                canvas.scroll_to(to, scrolled.1);
            }
        });
    let thumb_view = if upright {
        thumb_view
            .right(px(1.0))
            .w(px(THUMB))
            .top(move || px(thumb().0))
            .h(move || px(thumb().1))
    } else {
        thumb_view
            .bottom(px(1.0))
            .h(px(THUMB))
            .left(move || px(thumb().0))
            .w(move || px(thumb().1))
    };
    let bar = view()
        .absolute()
        .style_when(move || !shown(), |style| style.hidden())
        // A press beside the thumb does nothing on the label.
        .claim_touches(TouchClaim::on_start())
        .child(thumb_view);
    if upright {
        bar.top_0().bottom_0().right_0().w(px(BAR))
    } else {
        bar.left_0().right_0().bottom_0().h(px(BAR))
    }
}
