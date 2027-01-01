//! The size of the label, shown when nothing is selected.

use barchasb::label::Label;
use nsh_core::prelude::*;

use crate::actions::rotate_label;
use crate::files::{self, Naming};
use crate::leave_field;
use crate::state::State;
use crate::texts::texts;
use crate::ui::{Icon, NumberField, Opt, Variant, button, choice, icon, number_field};
use crate::unit::{self, Unit};

pub fn label(state: State) -> impl IntoElement {
    let words = &texts().settings;
    let field = move |name, read: fn(&Label) -> f32, write: fn(&mut Label, f32)| {
        number_field(NumberField {
            label: name,
            value: move || state.editor.label.with(read),
            min: f32::NEG_INFINITY,
            max: f32::INFINITY,
            length: true,
            on_change: move |number| state.editor.change(|label| write(label, number)),
        })
    };
    view()
        .gap_4()
        .child(text(words.label).role(AccessibilityRole::Header).text_sm())
        .child(
            view()
                .grid()
                .grid_cols(2)
                .gap_2()
                .child(field(
                    words.width,
                    |label| label.width_mm,
                    |label, mm| label.width_mm = mm,
                ))
                .child(field(
                    words.height,
                    |label| label.height_mm,
                    |label, mm| label.height_mm = mm,
                ))
                .child(field(
                    words.gap,
                    |label| label.gap_mm,
                    |label, mm| label.gap_mm = mm,
                )),
        )
        .child(
            button(Variant::Outline)
                .on_press(move || {
                    // A size that is still being typed is taken first.
                    leave_field(state);
                    rotate_label(state);
                })
                .child(icon(Icon::RotateCwSquare))
                .child(text(words.turn_label)),
        )
        .child(
            button(Variant::Outline)
                .on_press(move || files::ask_name(state, Naming::Size))
                .child(icon(Icon::BookmarkPlus))
                .child(text(words.save_size)),
        )
        .child(choice(
            Some(words.unit),
            vec![
                Opt::word(Unit::Mm, words.mm),
                Opt::word(Unit::Inch, words.inch),
            ],
            move || state.unit.get(),
            move |chosen| {
                unit::remember(chosen);
                state.unit.set(chosen);
            },
        ))
}
