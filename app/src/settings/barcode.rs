//! What a barcode or a QR code holds, and how the value of a barcode is written.

use barchasb::label::{Kind, Object, ValuePlace, ValueText};
use nsh_core::prelude::*;

use super::data_field::data_field;
use super::font_picker::font_picker;
use crate::objects::{
    KIND_GROUPS, KINDS_WITHOUT_VALUE, SHOP_KINDS, group_title, kind_name, sample,
};
use crate::state::State;
use crate::texts::texts;
use crate::ui::{NumberField, Opt, Select, choice, number_field, select, switch_row};

/// How the value of a barcode is written. A QR code has none.
fn written(object: &Object) -> Option<&ValueText> {
    match object {
        Object::Code128(code) => Some(&code.value),
        Object::Ean13(code) => Some(&code.value),
        Object::Barcode(code) => Some(&code.value),
        _ => None,
    }
}

fn written_mut(object: &mut Object) -> Option<&mut ValueText> {
    match object {
        Object::Code128(code) => Some(&mut code.value),
        Object::Ean13(code) => Some(&mut code.value),
        Object::Barcode(code) => Some(&mut code.value),
        _ => None,
    }
}

fn data(object: &Object) -> String {
    object.content().unwrap_or_default().to_owned()
}

fn set_data(object: &mut Object, data: &str) {
    let data = data.to_owned();
    match object {
        Object::Code128(code) => code.data = data,
        Object::Qr(code) => code.data = data,
        Object::Ean13(code) => code.data = data,
        Object::Barcode(code) => code.data = data,
        _ => {}
    }
}

/// The kind of a barcode of “More codes”.
fn kind(object: &Object) -> Option<Kind> {
    match object {
        Object::Barcode(code) => Some(code.kind),
        _ => None,
    }
}

/// The kinds of “More codes”, in their groups.
fn kind_select(state: State, id: u32, object: Memo<Object>) -> impl IntoElement {
    let words = &texts().settings;
    let groups = KIND_GROUPS
        .map(|(group, kinds)| {
            let kinds = kinds.iter().map(|&kind| (kind, kind_name(kind).into()));
            (Some(group_title(group).into()), kinds.collect())
        })
        .to_vec();
    select(Select {
        name: words.kind,
        title: true,
        value: move || object.with(kind).unwrap_or(Kind::Code39),
        groups,
        disabled: false,
        on_change: move |chosen| {
            state.editor.change_object(id, |object| {
                if let Object::Barcode(code) = object {
                    // Data that is still the sample of the old kind becomes that
                    // of the new one.
                    if code.data == sample(code.kind) {
                        code.data = sample(chosen).to_owned();
                    }
                    code.kind = chosen;
                }
            });
        },
    })
}

pub fn barcode(state: State, id: u32, object: Memo<Object>) -> impl IntoElement {
    let words = &texts().settings;
    // A QR code and the other 2D codes never have their value written.
    let can_be_written = move || {
        object.with(|object| {
            written(object).is_some()
                && !kind(object).is_some_and(|kind| KINDS_WITHOUT_VALUE.contains(&kind))
        })
    };
    let shown = move || can_be_written() && value_of(object).is_some_and(|value| value.show_text);
    let is_more = object.with_untracked(|object| kind(object).is_some());
    let show_value = when(can_be_written, move || {
        switch_row(
            words.show_text,
            move || value_of(object).is_some_and(|value| value.show_text),
            move |shown| change_value(state, id, |value| value.show_text = shown),
        )
    });
    view()
        .gap_4()
        .child(is_more.then(|| kind_select(state, id, object)))
        .child(data_field(
            state,
            words.data,
            move || object.with(data),
            move |typed: &str| {
                state
                    .editor
                    .change_object(id, |object| set_data(object, typed))
            },
        ))
        .child(show_value)
        .child(when(shown, move || value_settings(state, id, object)))
}

fn value_of(object: Memo<Object>) -> Option<ValueText> {
    object.with(|object| written(object).cloned())
}

fn change_value(state: State, id: u32, edit: impl FnOnce(&mut ValueText)) {
    state.editor.change_object(id, |object| {
        if let Some(value) = written_mut(object) {
            edit(value);
        }
    });
}

/// How the written value looks: its font, and for some codes its size and place.
fn value_settings(state: State, id: u32, object: Memo<Object>) -> impl IntoElement {
    let font = font_picker(
        move || {
            value_of(object)
                .map(|value| value.value_font)
                .unwrap_or_default()
        },
        move |font| change_value(state, id, |value| value.value_font = font),
    );
    // The digits of EAN-13 and the shop codes stand between the bars, which give
    // them their size and place.
    let has_place = move || {
        object.with(|object| match object {
            Object::Code128(_) => true,
            Object::Barcode(code) => !SHOP_KINDS.contains(&code.kind),
            _ => false,
        })
    };
    let place = when(has_place, move || size_and_place(state, id, object));
    view().gap_4().child(font).child(place)
}

fn size_and_place(state: State, id: u32, object: Memo<Object>) -> impl IntoElement {
    let words = &texts().settings;
    // A smaller value cannot be drawn.
    let size = number_field(NumberField {
        label: words.size,
        value: move || value_of(object).map_or(0.0, |value| value.value_size_pt),
        min: 4.0,
        max: f32::INFINITY,
        length: false,
        on_change: move |size| change_value(state, id, |value| value.value_size_pt = size),
    });
    let place = choice(
        Some(words.value_place),
        vec![
            Opt::word(ValuePlace::Below, words.below),
            Opt::word(ValuePlace::Above, words.above),
        ],
        move || value_of(object).map_or(ValuePlace::Below, |value| value.value_place),
        move |place| change_value(state, id, |value| value.value_place = place),
    );
    view().gap_4().child(size).child(place)
}
