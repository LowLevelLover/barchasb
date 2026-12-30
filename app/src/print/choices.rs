//! Which rows of the list are printed, how often each and in which order.

use nsh_core::prelude::*;

use super::Print;
use super::order::{Parity, Which};
use crate::texts::texts;
use crate::ui::{
    Opt, Select, check_row, choice, radio_group, radio_row, select, small_title, text_field,
};

pub(super) fn print_choices(print: Print) -> impl IntoElement {
    let words = &texts().print;
    let choices = print.choices;
    let parities = vec![
        Opt::word(Parity::All, words.parity_all),
        Opt::word(Parity::Odd, words.odd),
        Opt::word(Parity::Even, words.even),
    ];
    let orders = vec![
        Opt::word(true, words.together),
        Opt::word(false, words.rounds),
    ];
    view()
        .gap_4()
        .child(products(print))
        .child(choice(
            Some(words.of_these),
            parities,
            move || choices.with(|choices| choices.parity),
            move |parity| choices.update(|choices| choices.parity = parity),
        ))
        .child(copies_of_each(print))
        .child(choice(
            Some(words.order),
            orders,
            move || choices.with(|choices| choices.together),
            move |together| choices.update(|choices| choices.together = together),
        ))
        .child(check_row(
            words.last_first,
            move || choices.with(|choices| choices.last_first),
            move |last_first| choices.update(|choices| choices.last_first = last_first),
        ))
}

fn products(print: Print) -> View {
    let words = &texts().print;
    let choices = print.choices;
    let list = print.state.list;
    let radio = move |which: Which, name: Reactive<SharedString>| {
        radio_row(
            name,
            move || choices.with(|choices| choices.which == which),
            false,
            // The arrows then go on from the chosen one.
            choices.with_untracked(|choices| choices.which == which),
            move || choices.update(|choices| choices.which = which),
        )
    };
    let all = move || SharedString::from((words.all)(list.row_count()));
    let current = move || SharedString::from((words.current)(list.current() + 1));
    let ticked =
        move || SharedString::from((words.ticked)(list.ticked.with(|ticked| ticked.len())));
    let choose_typed = move || choices.update(|choices| choices.which = Which::Typed);
    let typed = text_field(
        move || choices.with(|choices| choices.typed.clone()),
        // Typing chooses these rows. The focus alone does not: Tab goes through.
        move |typed| {
            choices.update(|choices| {
                choices.typed = typed.to_string();
                choices.which = Which::Typed;
            });
        },
    )
    .label(words.typed)
    .placeholder(words.typed_hint.to_string())
    .ltr()
    // Enter prints what the button shows. While that is not these rows, it only
    // chooses them.
    .on_enter(move || {
        if choices.with_untracked(|choices| choices.which == Which::Typed) {
            print.send();
        } else {
            choose_typed();
        }
    });
    view()
        .gap(px(6.0))
        .child(small_title(words.products))
        .child(
            radio_group()
                .accessibility_label(words.products)
                .gap_2()
                .child(radio(Which::All, all.into_reactive()))
                .child(radio(Which::Current, current.into_reactive()))
                .child(radio(Which::Ticked, ticked.into_reactive()))
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(radio(Which::Typed, words.typed.into_reactive()))
                        // A press into the field chooses these rows, too.
                        .child(
                            view()
                                .w(px(112.0))
                                .on_mouse_up(move |_: &MouseEvent| choose_typed())
                                .child(typed),
                        ),
                ),
        )
}

fn copies_of_each(print: Print) -> View {
    let words = &texts().print;
    let choices = print.choices;
    // Another program can add or take away a column while the window is open.
    let columns = computed(move || print.state.list.column_names());
    // Without the chosen column it is one number for all again.
    effect(move || {
        let columns = columns.get();
        let gone = choices.with_untracked(|choices| {
            !choices.column.is_empty() && !columns.contains(&choices.column)
        });
        if gone {
            choices.update(|choices| {
                choices.column.clear();
                choices.from_column = false;
            });
        }
    });
    let from_column = radio_row(
        words.from_column,
        move || choices.with(|choices| choices.from_column),
        move || choices.with(|choices| choices.column.is_empty()),
        false,
        move || choices.update(|choices| choices.from_column = true),
    );
    // Made again when the names of the columns change.
    let column = view().child(dynamic(move || {
        let names = columns.get().into_iter();
        let names = names.map(|name| (name.clone(), name.into())).collect();
        untracked(|| {
            select(Select {
                name: words.column,
                title: false,
                value: move || choices.with(|choices| choices.column.clone()),
                groups: vec![(None, names)],
                disabled: false,
                on_change: move |column| {
                    choices.update(|choices| {
                        choices.column = column;
                        choices.from_column = true;
                    });
                },
            })
        })
    }));
    let choose_fixed = move || choices.update(|choices| choices.from_column = false);
    let always = radio_row(
        words.always,
        move || choices.with(|choices| !choices.from_column),
        false,
        false,
        choose_fixed,
    );
    let fixed = text_field(
        move || choices.with(|choices| choices.fixed.clone()),
        move |typed| {
            choices.update(|choices| {
                choices.fixed = typed.to_string();
                choices.from_column = false;
            });
        },
    )
    .label(words.copies)
    .ltr()
    // As in the field of the typed rows: Enter must not print something else than
    // what the button shows.
    .on_enter(move || {
        if choices.with_untracked(|choices| !choices.from_column) {
            print.send();
        } else {
            choose_fixed();
        }
    });
    // A press into the field chooses it, too.
    let fixed = view()
        .w(px(80.0))
        .on_mouse_up(move |_: &MouseEvent| choose_fixed())
        .child(fixed);
    let line = |radio: AnyElement, field: View| {
        view()
            .flex_row()
            .items_center()
            .gap_2()
            .child(radio)
            .child(field)
    };
    view()
        .gap(px(6.0))
        .child(small_title(words.copies_of_each))
        .child(
            radio_group()
                .accessibility_label(words.copies_of_each)
                .gap_2()
                .child(line(from_column.into_element(), column))
                .child(line(always.into_element(), fixed)),
        )
}
