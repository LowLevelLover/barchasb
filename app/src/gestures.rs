//! What the pointer does on the canvas: it drags objects, resizes one, or draws
//! a selection rectangle. All positions are in millimetres on the label.
//!
//! A dragged or resized box follows the pointer freely. The guides show the
//! lines that are near, and at release it lands on them.

use std::collections::HashMap;

use barchasb::label::{Area, Object};
use nsh_core::element::{AnimatedValue, animated_value};
use nsh_core::prelude::*;

use crate::actions::move_selected;
use crate::geometry::{
    Handle, Lines, Snapping, around, boxes, contains, lines_of, resize, resize_locked,
    smallest_side, snap_move,
};
use crate::groups::{ids, units};
use crate::motion::{snappy, still};
use crate::state::State;
use crate::view::snap_to_pixel;

/// Edges this near to a line land on it, in points of the screen.
const SNAP_POINTS: f32 = 4.0;
/// A press that moves less than this is a click.
const DRAG_START_POINTS: f32 = 3.0;

/// Where an element that follows a drag is moved to, from its resting place.
#[derive(Clone, Copy)]
pub struct Offset {
    pub x: AnimatedValue,
    pub y: AnimatedValue,
}

impl Offset {
    fn new() -> Offset {
        Offset {
            x: animated_value(0.0),
            y: animated_value(0.0),
        }
    }

    fn set(self, x: f32, y: f32) {
        self.x.set(x);
        self.y.set(y);
    }

    /// Back to the resting place, with a movement.
    fn settle(self) {
        if still() {
            return self.set(0.0, 0.0);
        }
        self.x.spring(0.0, snappy());
        self.y.spring(0.0, snappy());
    }
}

/// One of the guide lines: where it is, and whether it is seen.
#[derive(Clone, Copy)]
pub struct Guide {
    pub at: AnimatedValue,
    pub opacity: AnimatedValue,
}

impl Guide {
    fn show(self, line: Option<f32>, scale: f32) {
        if let Some(line) = line {
            self.at.set(snap_to_pixel(line * scale));
        }
        self.opacity.set(if line.is_some() { 1.0 } else { 0.0 });
    }
}

/// What the canvas shows during a gesture. A drag changes only animated values,
/// so nothing is made again while the pointer moves.
#[derive(Clone, Copy)]
pub struct Live {
    /// The pointer is down on the label. Nothing of the list changes meanwhile.
    pub pressed: Signal<bool>,
    /// The objects that are being dragged. The label is not changed until the end.
    pub lifted: Signal<Vec<u32>>,
    /// The selection rectangle.
    pub band: Signal<Option<Area>>,
    /// The upright and the flat guide lines: a box has a start, a middle and an
    /// end, so there are never more than three of each.
    pub upright: [Guide; 3],
    pub flat: [Guide; 3],
    /// The elements that follow a drag, by the id of their object.
    followers: Stored<HashMap<u32, Vec<Offset>>>,
    gesture: Stored<Option<Gesture>>,
}

impl Live {
    /// Call it only while the root component is built.
    pub fn new() -> Live {
        let guide = || Guide {
            at: animated_value(0.0),
            opacity: animated_value(0.0),
        };
        Live {
            pressed: signal(false),
            lifted: signal(Vec::new()),
            band: signal(None),
            upright: [guide(), guide(), guide()],
            flat: [guide(), guide(), guide()],
            followers: stored(HashMap::new()),
            gesture: stored(None),
        }
    }

    /// The offset for an element that follows the object `id` when it is dragged.
    /// Call it while the element is built.
    pub fn follow(self, id: u32) -> Offset {
        let offset = Offset::new();
        self.followers
            .with(|followers| followers.entry(id).or_default().push(offset));
        cleanup(move || {
            self.followers.try_with(|followers| {
                if let Some(offsets) = followers.get_mut(&id) {
                    offsets.retain(|other| other.x != offset.x);
                }
            });
        });
        offset
    }

    /// The elements that follow these objects.
    fn lifted_followers(self) -> Vec<Offset> {
        let lifted = self.lifted.get_untracked();
        self.followers.with(|followers| {
            let offsets = lifted.iter().filter_map(|id| followers.get(id));
            offsets.flatten().copied().collect()
        })
    }

    fn show_guides(self, lines: &Lines, scale: f32) {
        for (i, guide) in self.upright.into_iter().enumerate() {
            guide.show(lines.x.get(i).copied(), scale);
        }
        for (i, guide) in self.flat.into_iter().enumerate() {
            guide.show(lines.y.get(i).copied(), scale);
        }
    }
}

impl Default for Live {
    fn default() -> Self {
        Self::new()
    }
}

/// What a running gesture does.
enum Gesture {
    /// Drags the selected objects. Locked objects stay behind.
    Move {
        /// The object under the pointer.
        pressed: u32,
        add_to_selection: bool,
        ids: Vec<u32>,
        /// The box around them.
        start: Area,
        lines: Lines,
        moved: bool,
        /// How far the objects go at release.
        landing: (f32, f32),
    },
    /// Resizes one object. The whole resize is one undo step.
    Resize {
        id: u32,
        handle: Handle,
        start: Area,
        locked: bool,
        smallest: f32,
        lines: Lines,
        /// The box that the object gets at release.
        landing: Option<Area>,
    },
    /// Selects what lies in the rectangle from the point `x`, `y` to the
    /// pointer. A group must lie in it as a whole.
    Band {
        x: f32,
        y: f32,
        /// What was selected before and stays so.
        before: Vec<u32>,
    },
}

fn lines_without(state: State, ids: &[u32]) -> Lines {
    state.editor.label.with_untracked(|label| {
        let others = label.objects.iter();
        let others = others.filter(|object| !ids.contains(&object.area().id));
        lines_of(&boxes(others), label)
    })
}

/// Whether the pointer is still so near to where it was pressed that this is a
/// click.
fn is_click(state: State, dx: f32, dy: f32) -> bool {
    dx.hypot(dy) * untracked(|| state.view.scale()) < DRAG_START_POINTS
}

fn start(state: State, gesture: Gesture) {
    state.live.pressed.set(true);
    state.live.gesture.replace(Some(gesture));
}

/// Drags the selected objects. `pressed` is the one under the pointer.
pub fn start_move(state: State, pressed: u32, add_to_selection: bool) {
    let dragged = state.editor.changeable();
    let ids = ids(&dragged);
    let gesture = Gesture::Move {
        pressed,
        add_to_selection,
        start: around(&boxes(&dragged)),
        lines: lines_without(state, &ids),
        ids,
        moved: false,
        landing: (0.0, 0.0),
    };
    start(state, gesture);
}

pub fn start_resize(state: State, object: &Object, handle: Handle) {
    let area = *object.area();
    let gesture = Gesture::Resize {
        id: area.id,
        handle,
        start: area,
        locked: area.lock_aspect,
        smallest: smallest_side(object),
        lines: lines_without(state, &[area.id]),
        landing: None,
    };
    state.editor.begin();
    start(state, gesture);
}

/// With `add`, the objects that were selected before stay selected.
pub fn start_band(state: State, x: f32, y: f32, add: bool) {
    let before = if add {
        state.editor.selected.get_untracked()
    } else {
        Vec::new()
    };
    state.editor.select(before.clone());
    start(state, Gesture::Band { x, y, before });
}

fn set_box(state: State, id: u32, to: Area) {
    state.editor.change_object(id, |object| {
        let area = object.area_mut();
        area.x_mm = to.x_mm;
        area.y_mm = to.y_mm;
        area.width_mm = to.width_mm;
        area.height_mm = to.height_mm;
    });
}

/// The pointer is `dx` and `dy` from where it was pressed. With `alt`, nothing
/// is snapped at release.
pub fn move_to(state: State, dx: f32, dy: f32, alt: bool) {
    let live = state.live;
    // Taken out while it runs, as what it changes can come back to here.
    let Some(mut gesture) = live.gesture.replace(None) else {
        return;
    };
    let scale = untracked(|| state.view.scale());
    let reach = SNAP_POINTS / scale;
    let no_lines = Lines::default();
    // Snaps to nothing: what is shown while the pointer is down.
    let free = Snapping {
        lines: &no_lines,
        reach: 0.0,
        grid: None,
    };
    let grid = if alt {
        None
    } else {
        state.grid.step_mm_untracked(state.unit.get_untracked())
    };
    let label = state.editor.label.get_untracked();
    batch(|| match &mut gesture {
        Gesture::Move {
            ids,
            start,
            lines,
            moved,
            landing,
            ..
        } => {
            if !*moved && is_click(state, dx, dy) {
                return;
            }
            if !*moved {
                *moved = true;
                live.lifted.set(ids.clone());
            }
            let to = Snapping {
                lines: if alt { &no_lines } else { lines },
                reach,
                grid,
            };
            let (shown_x, shown_y, _) = snap_move(start, dx, dy, free, &label);
            let (x, y, guides) = snap_move(start, dx, dy, to, &label);
            for offset in live.lifted_followers() {
                offset.set(
                    snap_to_pixel(shown_x * scale),
                    snap_to_pixel(shown_y * scale),
                );
            }
            live.show_guides(&guides, scale);
            *landing = (x, y);
        }
        Gesture::Resize {
            id,
            handle,
            start,
            locked,
            smallest,
            lines,
            landing,
        } => {
            let change = if *locked { resize_locked } else { resize };
            let resized = |to| change(start, *handle, dx, dy, to, *smallest, &label);
            set_box(state, *id, resized(free).0);
            let (snapped, guides) = resized(Snapping {
                lines: if alt { &no_lines } else { lines },
                reach,
                grid,
            });
            live.show_guides(&guides, scale);
            *landing = Some(snapped);
        }
        Gesture::Band { x, y, before } => {
            // A click on a locked object, which begins here too, must still
            // select it.
            if live.band.with_untracked(Option::is_none) && is_click(state, dx, dy) {
                return;
            }
            let band = Area {
                x_mm: x.min(*x + dx),
                y_mm: y.min(*y + dy),
                width_mm: dx.abs(),
                height_mm: dy.abs(),
                ..Area::default()
            };
            live.band.set(Some(band));
            let mut selected = before.clone();
            for unit in units(&label.objects) {
                if contains(&band, &around(&boxes(unit.clone()))) {
                    selected.extend(ids(unit));
                }
            }
            selected.sort_unstable();
            selected.dedup();
            state.editor.select(selected);
        }
    });
    live.gesture.replace(Some(gesture));
}

/// Takes the gesture away and puts the dragged elements back to rest, with a
/// movement.
fn end(state: State) -> Option<Gesture> {
    let live = state.live;
    let gesture = live.gesture.replace(None)?;
    for offset in live.lifted_followers() {
        offset.settle();
    }
    live.pressed.set(false);
    live.lifted.set(Vec::new());
    live.band.set(None);
    live.show_guides(&Lines::default(), 0.0);
    Some(gesture)
}

/// The pointer was let go.
pub fn finish(state: State) {
    batch(|| match end(state) {
        Some(Gesture::Move {
            pressed,
            add_to_selection,
            moved,
            landing,
            ..
        }) => {
            if moved {
                move_selected(state, landing.0, landing.1);
            // A click on one of several selected objects selects just that one,
            // with its group. An object that is selected alone inside its group
            // stays so.
            } else if !add_to_selection && state.editor.selected.with_untracked(|ids| ids.len() > 1)
            {
                state.editor.select_whole(pressed);
            }
        }
        Some(Gesture::Resize { id, landing, .. }) => {
            if let Some(landing) = landing {
                set_box(state, id, landing);
            }
            state.editor.end();
        }
        Some(Gesture::Band { .. }) | None => {}
    });
}

/// Escape: everything is as before the press.
pub fn cancel(state: State) {
    batch(|| match end(state) {
        Some(Gesture::Resize { id, start, .. }) => {
            set_box(state, id, start);
            state.editor.end();
        }
        Some(Gesture::Band { before, .. }) => state.editor.select(before),
        Some(Gesture::Move { .. }) | None => {}
    });
}
