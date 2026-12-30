//! What lies over the objects: the frames of groups, the resize handles, the
//! guide lines and the selection rectangle.

use barchasb::label::{Area, Object};
use nsh_core::element::{ResponderEvent, animated_value};
use nsh_core::prelude::*;

use super::Canvas;
use crate::geometry::{Handle, around, boxes};
use crate::motion;
use crate::ui::theme::{guide, selection};
use crate::view::{pixel_box, snap_to_pixel};

/// A side shorter than this, in points, is short: it has no handle in its middle.
const SHORT_SIDE: f32 = 24.0;
/// The side of a handle.
const HANDLE: f32 = 8.0;
/// How far the frame of a group is from its objects.
const GROUP_GAP: f32 = 4.0;

const HANDLES: [(&str, Handle, Cursor); 8] = [
    ("nw", Handle { x: -1, y: -1 }, Cursor::NwseResize),
    ("n", Handle { x: 0, y: -1 }, Cursor::NsResize),
    ("ne", Handle { x: 1, y: -1 }, Cursor::NeswResize),
    ("e", Handle { x: 1, y: 0 }, Cursor::EwResize),
    ("se", Handle { x: 1, y: 1 }, Cursor::NwseResize),
    ("s", Handle { x: 0, y: 1 }, Cursor::NsResize),
    ("sw", Handle { x: -1, y: 1 }, Cursor::NeswResize),
    ("w", Handle { x: -1, y: 0 }, Cursor::EwResize),
];

/// The frames around the groups that are selected as a whole, which shows that
/// they are groups. A frame moves with its group: that of a locked one stays.
pub(super) fn group_frames(canvas: Canvas) -> AnyElement {
    let state = canvas.state;
    let groups = computed(move || {
        let mut groups = state.editor.selected_units();
        groups.retain(|unit| unit.len() > 1);
        groups
    });
    each(
        groups,
        |objects: &Vec<Object>| objects[0].area().group,
        move |objects, _| group_frame(canvas, objects),
    )
}

fn group_frame(canvas: Canvas, objects: ReadSignal<Vec<Object>>) -> View {
    let state = canvas.state;
    let drag = state
        .live
        .follow(objects.with_untracked(|objects| objects[0].area().id));
    let place = computed(move || {
        let scale = canvas.layout.get().scale;
        objects.with(|objects| pixel_box(&around(&boxes(objects)), scale))
    });
    view()
        .absolute()
        .pointer_events(PointerEvents::None)
        // The border is the line of one point outside the gap.
        .left(move || px(place.get()[0] - GROUP_GAP - 1.0))
        .top(move || px(place.get()[1] - GROUP_GAP - 1.0))
        .w(move || px(place.get()[2] + 2.0 * GROUP_GAP + 2.0))
        .h(move || px(place.get()[3] + 2.0 * GROUP_GAP + 2.0))
        .border_1()
        .border_dashed()
        .border_color(selection)
        .bind_translate_x(&drag.x)
        .bind_translate_y(&drag.y)
}

/// The handles that resize the one selected object. A locked one has none.
pub(super) fn selection_handles(canvas: Canvas) -> AnyElement {
    let state = canvas.state;
    let single = computed(move || {
        if state.editor.selected.with(|ids| ids.len() != 1) {
            return Vec::new();
        }
        state.editor.changeable()
    });
    each(
        single,
        |object: &Object| object.area().id,
        move |object, _| handles_of(canvas, object),
    )
}

/// The handles lie on the object's frame. Around a small or thin object the
/// frame is bigger, so the object stays free for dragging.
fn handles_of(canvas: Canvas, object: ReadSignal<Object>) -> View {
    let id = object.with_untracked(|object| object.area().id);
    let drag = canvas.state.live.follow(id);
    let place = computed(move || {
        let scale = canvas.layout.get().scale;
        object.with(|object| pixel_box(object.area(), scale))
    });
    let frame = move || {
        let [x, y, width, height] = place.get();
        let wide = width.max(SHORT_SIDE);
        let high = height.max(SHORT_SIDE);
        [
            x - (wide - width) / 2.0,
            y - (high - height) / 2.0,
            wide,
            high,
        ]
    };
    let handles = HANDLES.map(|(name, handle, cursor)| {
        // A line has handles at its two ends only: they change its length. Its
        // thickness is set in the settings.
        let shown = move || {
            let [_, _, width, height] = place.get();
            if object.with(|object| matches!(object, Object::Line(_))) {
                let ends = if width >= height {
                    ["w", "e"]
                } else {
                    ["n", "s"]
                };
                ends.contains(&name)
            } else {
                (handle.x != 0 || width >= SHORT_SIDE) && (handle.y != 0 || height >= SHORT_SIDE)
            }
        };
        let along = |side: i8| f32::from(side + 1) / 2.0;
        let element = view()
            .absolute()
            .left(move || px(frame()[2] * along(handle.x) - HANDLE / 2.0))
            .top(move || px(frame()[3] * along(handle.y) - HANDLE / 2.0))
            .size(px(HANDLE))
            .border_1()
            .border_color(selection)
            .bg(white())
            .hit_slop(EdgeInsets::all(px(4.0)))
            .cursor(cursor)
            .test_id(&format!("handle-{name}"))
            // Hidden, not removed: it may be the one that is being dragged.
            .opacity(move || if shown() { 1.0_f32 } else { 0.0 })
            .pointer_events(move || {
                if shown() {
                    PointerEvents::Auto
                } else {
                    PointerEvents::None
                }
            })
            .on_responder_grant(move |event: &ResponderEvent| {
                canvas.press_handle(id, handle, event);
            });
        // Not `come_up`: an animated opacity would take the place of the one that
        // hides a handle.
        motion::grow_in(canvas.follows_pointer(element), 0.0)
    });
    view()
        .absolute()
        .pointer_events(PointerEvents::BoxNone)
        .left(move || px(frame()[0]))
        .top(move || px(frame()[1]))
        .w(move || px(frame()[2]))
        .h(move || px(frame()[3]))
        // The frame moves as its object does, and the handles with it.
        .bind_translate_x(&drag.x)
        .bind_translate_y(&drag.y)
        .bind_rotate(&canvas.turn_of(object))
        .children(handles)
}

/// The guide lines always exist, three for each direction. Nothing is added,
/// removed or made again during a drag: they only move and become visible.
pub(super) fn guides(canvas: Canvas) -> Vec<View> {
    let live = canvas.state.live;
    let line = || {
        view()
            .absolute()
            .pointer_events(PointerEvents::None)
            .top_0()
            .left_0()
            .bg(guide)
    };
    let upright = live.upright.map(|guide| {
        line()
            .bottom_0()
            .w(px(1.0))
            .bind_translate_x(&guide.at)
            .bind_opacity(&guide.opacity)
    });
    let flat = live.flat.map(|guide| {
        line()
            .right_0()
            .h(px(1.0))
            .bind_translate_y(&guide.at)
            .bind_opacity(&guide.opacity)
    });
    upright.into_iter().chain(flat).collect()
}

/// The selection rectangle. It fades where it was when it ends.
pub(super) fn band(canvas: Canvas) -> View {
    let state = canvas.state;
    let last = stored(Area::default());
    let place = computed(move || {
        if let Some(band) = state.live.band.get() {
            last.replace(band);
        }
        let scale = canvas.layout.get().scale;
        let band = last.get();
        [band.x_mm, band.y_mm, band.width_mm, band.height_mm].map(|mm| snap_to_pixel(mm * scale))
    });
    let opacity = animated_value(0.0);
    effect(move || {
        if state.live.band.with(Option::is_some) {
            opacity.set(1.0);
        } else if motion::still() {
            opacity.set(0.0);
        } else {
            opacity.timing(0.0, 150.0, Easing::EaseOut);
        }
    });
    view()
        .absolute()
        .pointer_events(PointerEvents::None)
        .left(move || px(place.get()[0]))
        .top(move || px(place.get()[1]))
        .w(move || px(place.get()[2]))
        .h(move || px(place.get()[3]))
        .border_1()
        .border_color(selection)
        .bg(move || selection().opacity(0.1))
        .bind_opacity(&opacity)
}
