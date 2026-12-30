//! The buttons that put a column, as {name}, into a field.

use nsh_core::prelude::*;

use crate::files::ColumnAsked;
use crate::leave_field;
use crate::motion::{snappy, springy};
use crate::state::{State, state};
use crate::texts::texts;
use crate::ui::{Icon, auto_text, icon, label_above, theme, tooltip};

/// The columns of the list, each with its settings, under a title.
pub fn insert_columns(field: ElementRef) -> impl IntoElement {
    let state = state();
    let names = computed(move || state.list.value_names());
    let title = move || {
        let words = &texts().insert;
        if state.list.has_list() {
            words.from_list
        } else {
            words.other
        }
    };
    let chips = dynamic(move || {
        let names = names.get();
        chips(state, field, names, true)
    });
    label_above(title, chips)
}

/// For a formula: only these columns, without a title and without settings.
pub fn insert_names(field: ElementRef, names: Vec<String>) -> impl IntoElement {
    chips(state(), field, names, false)
}

fn chips(state: State, field: ElementRef, names: Vec<String>, with_settings: bool) -> View {
    view().flex_row().flex_wrap().gap(px(6.0)).children(
        names
            .into_iter()
            .map(|name| chip(state, field, name, with_settings)),
    )
}

fn chip(state: State, field: ElementRef, name: String, with_settings: bool) -> impl IntoElement {
    // Not a `button`, and not `focusable`: the press keeps the focus where it
    // is, in the field, to type on, or on the label.
    let insert = {
        let name = name.clone();
        view()
            .focusable(false)
            .flex_shrink_1()
            .px_2()
            .py(px(2.0))
            .rounded_md()
            .role(AccessibilityRole::Button)
            .label((texts().insert.value)(&name))
            .hover(|s| s.bg(theme::column().opacity(0.1)))
            .on_press({
                let name = name.clone();
                move || field.insert_text(format!("{{{name}}}"))
            })
            .child(auto_text(move || name.clone()).text_sm().truncate())
    };
    let settings = with_settings.then(|| {
        let words = (texts().list.settings)(&name);
        let button = view()
            .justify_center()
            .ps_1()
            .pe(px(6.0))
            .rounded_md()
            .opacity(0.7)
            .role(AccessibilityRole::Button)
            .label(words.clone())
            .hover(|s| s.bg(theme::column().opacity(0.1)))
            .on_press(move || {
                leave_field(state);
                state.files.column.set(Some(ColumnAsked {
                    name: Some(name.clone()),
                }));
            })
            .child(icon(Icon::Settings).size(px(14.0)));
        tooltip(button, words)
    });

    springy(view(), snappy())
        .flex_row()
        .max_w_full()
        .rounded_md()
        .border_1()
        .border_color(|| theme::column().opacity(0.25))
        .bg(theme::column_soft)
        .text_color(theme::column)
        .active(|s| s.scale(0.95))
        .child(insert)
        .child(settings)
}
