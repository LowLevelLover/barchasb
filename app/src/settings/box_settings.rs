//! Where an object is on the label and how big it is.

use barchasb::label::{Area, Object};
use nsh_core::prelude::*;

use crate::geometry::{Length, set_size};
use crate::state::State;
use crate::texts::texts;
use crate::ui::{NumberField, number_field, switch_row};

pub fn box_settings(state: State, id: u32, object: Memo<Object>) -> impl IntoElement {
    let words = &texts().settings;
    let place = |name, read: fn(&Area) -> f32, write: fn(&mut Area, f32)| {
        place_field(state, id, object, name, read, write)
    };
    let size = |name, side: Length, read: fn(&Area) -> f32| {
        size_field(state, id, object, name, side, read)
    };
    view()
        .gap_4()
        .child(
            view()
                .grid()
                .grid_cols(2)
                .gap_2()
                .child(place(words.x, |a| a.x_mm, |a, mm| a.x_mm = mm))
                .child(place(words.y, |a| a.y_mm, |a, mm| a.y_mm = mm))
                .child(size(words.width, Length::Width, |a| a.width_mm))
                .child(size(words.height, Length::Height, |a| a.height_mm)),
        )
        .child(switch_row(
            words.lock_aspect,
            move || object.with(|object| object.area().lock_aspect),
            move |locked| {
                let edit = |object: &mut Object| object.area_mut().lock_aspect = locked;
                state.editor.change_object(id, edit);
            },
        ))
}

/// One of the two numbers that say where the object is.
fn place_field(
    state: State,
    id: u32,
    object: Memo<Object>,
    name: &'static str,
    read: fn(&Area) -> f32,
    write: fn(&mut Area, f32),
) -> View {
    number_field(NumberField {
        label: name,
        value: move || object.with(|object| read(object.area())),
        min: f32::NEG_INFINITY,
        max: f32::INFINITY,
        length: true,
        on_change: move |number| {
            let edit = |object: &mut Object| write(object.area_mut(), number);
            state.editor.change_object(id, edit);
        },
    })
}

/// The width or the height. With `lock_aspect` the other one follows.
fn size_field(
    state: State,
    id: u32,
    object: Memo<Object>,
    name: &'static str,
    side: Length,
    read: fn(&Area) -> f32,
) -> View {
    number_field(NumberField {
        label: name,
        value: move || object.with(|object| read(object.area())),
        min: f32::NEG_INFINITY,
        max: f32::INFINITY,
        length: true,
        on_change: move |number| {
            // The size of the label is needed while one of its objects changes.
            let size = state.editor.label.get_untracked();
            state
                .editor
                .change_object(id, |object| set_size(object, side, number, &size));
        },
    })
}
