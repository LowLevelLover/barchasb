//! A field of an object that can hold {values}, with the buttons that put them in.

use nsh_core::prelude::*;

use crate::list_panel::insert_columns;
use crate::state::State;
use crate::ui::{label_above, text_field};

pub fn data_field(
    state: State,
    label: &'static str,
    value: impl Fn() -> String + 'static,
    on_change: impl Fn(&str) + 'static,
) -> impl IntoElement {
    let field = element_ref();
    let typed = text_field(value, on_change)
        .label(label)
        .element_ref(&field)
        // One stay in the field is one undo step.
        .on_focus(move || {
            state.fields.enter(move || state.editor.end());
            state.editor.begin();
        });
    view()
        .gap_4()
        .child(label_above(label, typed))
        .child(insert_columns(field))
}
