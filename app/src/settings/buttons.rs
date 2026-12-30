//! What can be done with the selected objects.

use nsh_core::prelude::*;

use crate::actions::{
    Direction, Place, align_selected, can_flip, can_group, can_ungroup, delete_selected,
    duplicate_selected, flip_selected, group_selected, not_printed, order_selected,
    rotate_selected, toggle_lock, toggle_not_printed, ungroup_selected,
};
use crate::geometry::Side;
use crate::leave_field;
use crate::state::State;
use crate::texts::texts;
use crate::ui::{Icon, IconButton, direction, icon_button};

pub fn object_buttons(state: State) -> impl IntoElement {
    // All selected objects are locked: they can only be duplicated and unlocked.
    let all_locked = computed(move || state.editor.changeable().is_empty());
    view()
        .gap_1()
        .child(align_buttons(state, all_locked))
        .child(shape_buttons(state, all_locked))
        .child(other_buttons(state, all_locked))
}

/// Makes the button do `action`. A text field that is typed in is left first:
/// what was typed there is its own undo step.
fn act(state: State, button: IconButton, action: impl Fn(State) + 'static) -> IconButton {
    button.on_press(move || {
        leave_field(state);
        action(state);
    })
}

fn align_buttons(state: State, all_locked: Memo<bool>) -> impl IntoElement {
    let words = &texts().settings;
    let align = move |what, name, side: Side| {
        let button = icon_button(what, name).disabled(all_locked);
        act(state, button, move |state| align_selected(state, side))
    };
    // The button for the left is on the left also when the window begins on the
    // right.
    let mut across = vec![
        align(Icon::AlignStartVertical, words.align_start, Side::Start),
        align(Icon::AlignCenterVertical, words.align_centre, Side::Centre),
        align(Icon::AlignEndVertical, words.align_end, Side::End),
    ];
    if direction() == LayoutDirection::Rtl {
        across.reverse();
    }
    view()
        .flex_row()
        .justify_between()
        .children(across)
        .child(align(
            Icon::AlignStartHorizontal,
            words.align_top,
            Side::Top,
        ))
        .child(align(
            Icon::AlignCenterHorizontal,
            words.align_middle,
            Side::Middle,
        ))
        .child(align(
            Icon::AlignEndHorizontal,
            words.align_bottom,
            Side::Bottom,
        ))
}

/// Rotate, flip, order and duplicate. Only a single object can be rotated or
/// flipped.
fn shape_buttons(state: State, all_locked: Memo<bool>) -> impl IntoElement {
    let words = &texts().settings;
    let not_one = move || state.editor.changeable().len() != 1;
    let cannot_flip = move || !can_flip(state);
    view()
        .flex_row()
        .justify_between()
        .child(act(
            state,
            icon_button(Icon::RotateCw, words.rotate).disabled(not_one),
            rotate_selected,
        ))
        .child(act(
            state,
            icon_button(Icon::SquareAxisDashedVertical, words.flip_horizontal)
                .disabled(cannot_flip),
            |state| flip_selected(state, Direction::Horizontal),
        ))
        .child(act(
            state,
            icon_button(Icon::SquareAxisDashedHorizontal, words.flip_vertical)
                .disabled(cannot_flip),
            |state| flip_selected(state, Direction::Vertical),
        ))
        .child(act(
            state,
            icon_button(Icon::BringToFront, words.to_front).disabled(all_locked),
            |state| order_selected(state, Place::Front),
        ))
        .child(act(
            state,
            icon_button(Icon::SendToBack, words.to_back).disabled(all_locked),
            |state| order_selected(state, Place::Back),
        ))
        .child(act(
            state,
            icon_button(Icon::Copy, words.duplicate),
            duplicate_selected,
        ))
}

/// Lock, “not printed”, group, ungroup and delete.
fn other_buttons(state: State, all_locked: Memo<bool>) -> impl IntoElement {
    let words = &texts().settings;
    let lock = icon_button(
        move || {
            if all_locked.get() {
                Icon::LockOpen
            } else {
                Icon::Lock
            }
        },
        move || {
            if all_locked.get() {
                words.unlock
            } else {
                words.lock
            }
        },
    );
    let hidden = computed(move || not_printed(state));
    view()
        .flex_row()
        .justify_between()
        .child(act(state, lock, toggle_lock))
        .child(act(
            state,
            icon_button(Icon::PrinterX, words.not_printed)
                .pressed(hidden)
                .disabled(all_locked),
            toggle_not_printed,
        ))
        .child(act(
            state,
            icon_button(Icon::Group, words.make_group).disabled(move || !can_group(state)),
            group_selected,
        ))
        .child(act(
            state,
            icon_button(Icon::Ungroup, words.ungroup).disabled(move || !can_ungroup(state)),
            ungroup_selected,
        ))
        .child(act(
            state,
            icon_button(Icon::Trash, words.delete).disabled(all_locked),
            delete_selected,
        ))
}
