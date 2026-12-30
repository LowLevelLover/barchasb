//! The small windows: why something did not work, what to do about unsaved
//! changes, and the name of a size or a design.

use nsh_base::theme;
use nsh_core::prelude::*;

use crate::commands::{self, in_background};
use crate::files::{Answer, Naming};
use crate::new_label::sizes::{own_sizes, save_size};
use crate::objects::Size;
use crate::state::{State, state};
use crate::texts::texts;
use crate::ui::{
    Dialog, DialogSize, Variant, button, dialog, dialog_footer, error_text, focused_first,
    label_above, read_out, scroll_area, text_field,
};

/// Shows why something did not work.
pub fn error_dialog() -> impl IntoElement {
    let files = state().files;
    let close = move || files.error.set(None);
    let message = move || {
        let error = files.error.get().unwrap_or_default();
        (texts().message)(&error)
    };
    when(
        move || files.error.with(Option::is_some),
        move || {
            let ok = focused_first(button(Variant::Primary))
                .on_press(close)
                .child(text(texts().files.ok));
            dialog(
                Dialog {
                    title: Some(texts().files.problem.into()),
                    name: None,
                    description: None,
                    on_close: close,
                    close_button: false,
                    size: DialogSize::SMALL,
                },
                view()
                    .gap_4()
                    .flex_shrink_1()
                    .min_h(px(0.0))
                    // A long message scrolls, so the button stays in a low window.
                    .child(
                        scroll_area().flex_shrink_1().min_h(px(0.0)).child(
                            text(message)
                                .text_color(|| theme().muted_foreground)
                                .selectable(true),
                        ),
                    )
                    .child(dialog_footer(vec![ok.into_element()])),
            )
        },
    )
}

/// Asks what to do with unsaved changes. Escape and a press beside it mean
/// Cancel.
pub fn unsaved_dialog() -> impl IntoElement {
    let files = state().files;
    when(
        move || files.question.get().is_some(),
        move || {
            let words = &texts().unsaved;
            let answer = move |variant, name: &'static str, answer| {
                button(variant)
                    .on_press(move || files.answer(answer))
                    .child(text(name))
            };
            dialog(
                Dialog {
                    title: Some(words.title.into()),
                    name: None,
                    description: files.question.get_untracked().map(SharedString::from),
                    on_close: move || files.answer(Answer::Cancel),
                    close_button: false,
                    size: DialogSize::SMALL,
                },
                dialog_footer(vec![
                    answer(Variant::Ghost, words.discard, Answer::Discard).into_element(),
                    // Keeps "Don't save" apart from the other two.
                    view().flex_1().into_element(),
                    answer(Variant::Outline, words.cancel, Answer::Cancel).into_element(),
                    // Has the focus: one Enter too much must not lose the work.
                    focused_first(answer(Variant::Primary, words.save, Answer::Save))
                        .into_element(),
                ]),
            )
        },
    )
}

/// Asks for a name, to save the size or the whole label as a design.
pub fn name_dialog() -> impl IntoElement {
    let state = state();
    when(
        move || state.files.naming.get().is_some(),
        move || {
            let what = state.files.naming.get_untracked();
            what.map(|what| name_form(state, what))
        },
    )
}

fn name_form(state: State, what: Naming) -> impl IntoElement {
    let name = signal(String::new());
    // The names that are in use. Not set until they are read.
    let taken = signal(None::<Vec<String>>);
    let error = signal(None::<String>);
    match what {
        Naming::Size => taken.set(Some(own_sizes().into_iter().map(|own| own.name).collect())),
        Naming::Design => {
            spawn(async move {
                match in_background(commands::designs).await {
                    Ok(designs) => {
                        let own = designs.into_iter().filter(|design| design.own);
                        taken.set(Some(own.map(|design| design.name).collect()));
                    }
                    Err(message) => error.set(Some(message)),
                }
            });
        }
    }

    let replaces = computed(move || {
        let name = name.get();
        taken.with(|taken| {
            taken
                .as_ref()
                .is_some_and(|taken| taken.iter().any(|one| one == name.trim()))
        })
    });
    read_out(move || replaces.get().then(|| texts().naming.taken.to_string()));
    let can_save = move || name.with(|name| !name.trim().is_empty()) && taken.with(Option::is_some);

    let close = move || state.files.naming.set(None);
    let save = move || {
        // Enter comes here also while the button is off.
        if !untracked(can_save) {
            return;
        }
        error.set(None);
        let name = name.get_untracked().trim().to_string();
        let label = state.editor.label.get_untracked();
        match what {
            Naming::Size => {
                save_size(&name, Size::of(&label));
                close();
            }
            Naming::Design => {
                spawn(async move {
                    match in_background(move || commands::save_design(&name, &label)).await {
                        Ok(()) => close(),
                        Err(message) => error.set(Some(message)),
                    }
                });
            }
        }
    };

    let words = &texts().naming;
    let title = match what {
        Naming::Size => words.size,
        Naming::Design => words.design,
    };
    let field = text_field(move || name.get(), move |typed| name.set(typed.to_owned()))
        .label(words.name)
        .max_length(50)
        .auto_focus(true)
        .on_enter(save);
    let cancel = button(Variant::Outline)
        .on_press(close)
        .child(text(words.cancel));
    let save_button = button(Variant::Primary)
        .on_press(save)
        .disabled(move || !can_save())
        .child(text(move || {
            if replaces.get() {
                words.replace
            } else {
                words.save
            }
        }));
    dialog(
        Dialog {
            title: Some(title.into()),
            name: None,
            description: None,
            on_close: close,
            close_button: true,
            size: DialogSize::SMALL,
        },
        view()
            .gap_4()
            .child(label_above(words.name, field))
            .child(when(replaces, move || text(words.taken)))
            .child(error_text(move || {
                error.get().map(|error| (texts().message)(&error))
            }))
            .child(dialog_footer(vec![
                cancel.into_element(),
                save_button.into_element(),
            ])),
    )
}
