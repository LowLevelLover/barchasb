//! What can be done with the selected objects, by a button or by a key.

use barchasb::label::{Label, Object};
use nsh_core::prelude::batch;

use crate::geometry::{
    Side, add_rotation, align, around, boxes, is_sideways, keep_inside, limit_move, same_place,
    turn, turn_label,
};
use crate::groups::{drop_single_groups, free_group, ids, units, with_group};
use crate::objects::{ObjectType, next_id};
use crate::state::State;

// A locked object of the selection is left out by every action but copying,
// duplicating and unlocking.

/// How far a copy lies from its original.
const COPY_OFFSET_MM: f32 = 2.0;

/// Moves every one of these objects that is on the label.
fn shift<'a>(objects: impl IntoIterator<Item = &'a mut Object>, dx: f32, dy: f32) {
    for object in objects {
        let area = object.area_mut();
        area.x_mm += dx;
        area.y_mm += dy;
    }
}

/// The objects of the label with these ids.
fn with_ids<'a>(label: &'a mut Label, ids: &'a [u32]) -> impl Iterator<Item = &'a mut Object> {
    let objects = label.objects.iter_mut();
    objects.filter(|object| ids.contains(&object.area().id))
}

fn changeable_ids(state: State) -> Vec<u32> {
    ids(&state.editor.changeable())
}

/// Moves the selected objects as one, but not out of the label.
pub fn move_selected(state: State, dx: f32, dy: f32) {
    let objects = state.editor.changeable();
    if objects.is_empty() {
        return;
    }
    let ids = ids(&objects);
    let (x, y) = state
        .editor
        .label
        .with_untracked(|label| limit_move(&boxes(&objects), dx, dy, label));
    state
        .editor
        .change(|label| shift(with_ids(label, &ids), x, y));
}

/// Aligns the selected objects. A group is aligned as one box.
pub fn align_selected(state: State, side: Side) {
    let changeable = state.editor.changeable();
    if changeable.is_empty() {
        return;
    }
    let mut fixed = state.editor.selected_objects();
    fixed.retain(|object| object.area().locked);
    let fixed = boxes(&fixed);
    let moved = units(&changeable);
    state.editor.change(|label| {
        let mut aligned: Vec<_> = moved
            .iter()
            .map(|unit| around(&boxes(unit.clone())))
            .collect();
        align(&mut aligned, side, label, &fixed);
        for (unit, after) in moved.iter().zip(aligned) {
            let members = boxes(unit.clone());
            let before = around(&members);
            // A locked object near the edge can ask for a place outside the label.
            // There `keep_inside` would push the objects of a group into each other.
            let x = after.x_mm - before.x_mm;
            let y = after.y_mm - before.y_mm;
            let (dx, dy) = limit_move(&members, x, y, label);
            shift(with_ids(label, &ids(unit.clone())), dx, dy);
        }
    });
}

pub fn can_group(state: State) -> bool {
    units(&state.editor.changeable()).len() > 1
}

/// Makes one group of all that is selected. Groups in it are not kept.
pub fn group_selected(state: State) {
    if !can_group(state) {
        return;
    }
    let ids = changeable_ids(state);
    state.editor.change(|label| {
        let group = free_group(&label.objects);
        for object in with_ids(label, &ids) {
            object.area_mut().group = Some(group);
        }
    });
}

pub fn can_ungroup(state: State) -> bool {
    let objects = state.editor.changeable();
    objects.iter().any(|object| object.area().group.is_some())
}

/// Takes the selected groups apart. Their objects stay selected.
pub fn ungroup_selected(state: State) {
    if !can_ungroup(state) {
        return;
    }
    let objects = state.editor.changeable();
    let groups: Vec<u32> = objects.iter().filter_map(|o| o.area().group).collect();
    state.editor.change(|label| {
        for object in &mut label.objects {
            let area = object.area_mut();
            if area.group.is_some_and(|group| groups.contains(&group)) {
                area.group = None;
            }
        }
    });
}

#[derive(Clone, Copy, PartialEq)]
pub enum Place {
    Front,
    Back,
}

/// Puts the selected objects in front of all others, or behind them. Among each
/// other they keep their order.
pub fn order_selected(state: State, place: Place) {
    let ids = changeable_ids(state);
    if ids.is_empty() {
        return;
    }
    state.editor.change(|label| {
        let objects = std::mem::take(&mut label.objects);
        let (moved, others): (Vec<_>, Vec<_>) = objects
            .into_iter()
            .partition(|object| ids.contains(&object.area().id));
        label.objects = match place {
            Place::Front => [others, moved].concat(),
            Place::Back => [moved, others].concat(),
        };
    });
}

/// Turns the selected object by 90 degrees clockwise. Only for a single one.
pub fn rotate_selected(state: State) {
    let &[id] = changeable_ids(state).as_slice() else {
        return;
    };
    state.editor.change_object(id, |object| {
        let area = object.area_mut();
        add_rotation(&mut area.rotation, 90);
        turn(area);
    });
}

/// Turns the whole label by 90 degrees clockwise, with everything on it.
pub fn rotate_label(state: State) {
    state.editor.change(turn_label);
}

/// Locks the selected objects, or unlocks them if all are locked. A group is
/// locked as a whole.
pub fn toggle_lock(state: State) {
    let selected = state.editor.selected.get_untracked();
    if selected.is_empty() {
        return;
    }
    let lock = !state.editor.changeable().is_empty();
    let ids: Vec<u32> = state.editor.label.with_untracked(|label| {
        let groups = selected.iter().flat_map(|&id| with_group(label, id));
        groups.collect()
    });
    state.editor.change(|label| {
        for object in with_ids(label, &ids) {
            object.area_mut().locked = lock;
        }
    });
}

/// Whether none of the selected objects is printed.
pub fn not_printed(state: State) -> bool {
    let objects = state.editor.selected_objects();
    objects.iter().all(|object| object.area().not_printed)
}

/// Takes the selected objects off the print, or puts them back.
pub fn toggle_not_printed(state: State) {
    let ids = changeable_ids(state);
    if ids.is_empty() {
        return;
    }
    let off = !not_printed(state);
    state.editor.change(|label| {
        for object in with_ids(label, &ids) {
            object.area_mut().not_printed = off;
        }
    });
}

/// Only for a single object. A scanner cannot read a flipped code.
pub fn can_flip(state: State) -> bool {
    let objects = state.editor.changeable();
    matches!(objects.as_slice(), [object] if !object.is_code())
}

#[derive(Clone, Copy, PartialEq)]
pub enum Direction {
    Horizontal,
    Vertical,
}

/// Flips the selected object, as the eye sees it.
pub fn flip_selected(state: State, direction: Direction) {
    if !can_flip(state) {
        return;
    }
    let id = changeable_ids(state)[0];
    state.editor.change_object(id, |object| {
        let area = object.area_mut();
        // The content is flipped before it is turned. On its side, left to right
        // for the eye is top to bottom for the content.
        let horizontal = (direction == Direction::Horizontal) != is_sideways(area.rotation);
        let flip = if horizontal {
            &mut area.flip_horizontal
        } else {
            &mut area.flip_vertical
        };
        *flip = !*flip;
    });
}

/// Copies with ids and groups of their own.
fn copies_of(objects: &[Object], label: &Label) -> Vec<Object> {
    let mut copies = objects.to_vec();
    for copy in &mut copies {
        let area = copy.area_mut();
        area.id = next_id();
        // A copy is not locked, so that it can be moved at once.
        area.locked = false;
    }
    // The copy of a group is a group of its own. The copy of a single object that
    // was selected inside a group stays in that group.
    let groups: Vec<Vec<u32>> = units(&copies).into_iter().map(ids).collect();
    for unit in groups.iter().filter(|unit| unit.len() > 1) {
        let group = free_group(label.objects.iter().chain(&copies));
        for copy in &mut copies {
            if unit.contains(&copy.area().id) {
                copy.area_mut().group = Some(group);
            }
        }
    }
    copies
}

/// Puts the copies on the label, as one undo step, and selects them.
fn add_copies(state: State, copies: Vec<Object>) {
    let ids = ids(&copies);
    state.editor.change(|label| label.objects.extend(copies));
    state.editor.select(ids);
}

/// Puts a copy of each selected object next to it and selects the copies.
pub fn duplicate_selected(state: State) {
    let selected = state.editor.selected_objects();
    if selected.is_empty() {
        return;
    }
    let copies = state.editor.label.with_untracked(|label| {
        let mut copies = copies_of(&selected, label);
        // The copies keep their places among each other, also at the edge of the
        // label.
        let (dx, dy) = limit_move(&boxes(&copies), COPY_OFFSET_MM, COPY_OFFSET_MM, label);
        shift(&mut copies, dx, dy);
        copies
    });
    add_copies(state, copies);
}

/// Puts objects of the clipboard on the label: at their old place, or a little
/// further if it is taken.
pub fn add_pasted(state: State, objects: &[Object]) {
    let label = state.editor.label.get_untracked();
    // Corrected as by `editor.change`, before a free place is looked for. So an
    // object that was copied alone out of its group has no group, and never joins
    // a group of this label that has the same number.
    let mut pasted = Label {
        objects: copies_of(objects, &label),
        ..label.clone()
    };
    keep_inside(&mut pasted);
    drop_single_groups(&mut pasted);
    let mut copies = pasted.objects;
    let taken = |copy: &Object| {
        label.objects.iter().any(|object| {
            ObjectType::of(object) == ObjectType::of(copy) && same_place(object.area(), copy.area())
        })
    };
    while copies.iter().any(taken) {
        let (dx, dy) = limit_move(&boxes(&copies), COPY_OFFSET_MM, COPY_OFFSET_MM, &label);
        // In the corner of the label there is no way on.
        if dx.abs() + dy.abs() < 0.01 {
            break;
        }
        shift(&mut copies, dx, dy);
    }
    add_copies(state, copies);
}

pub fn delete_selected(state: State) {
    let ids = changeable_ids(state);
    if ids.is_empty() {
        return;
    }
    batch(|| {
        state.editor.change(|label| {
            label
                .objects
                .retain(|object| !ids.contains(&object.area().id));
        });
        state.editor.select(Vec::new());
    });
}
