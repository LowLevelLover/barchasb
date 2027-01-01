//! The chosen printer: what the print system says about it, and its settings.

use std::time::Duration;

use barchasb::printer::{PrinterState, Status};
use barchasb::settings::PrinterSettings;
use nsh_base::theme;
use nsh_core::prelude::*;

use super::Print;
use crate::commands::{self, in_background};
use crate::leave_field;
use crate::state::state;
use crate::texts::texts;
use crate::ui::theme::{RADIUS_MD, warn, warn_foreground};
use crate::ui::{
    Dialog, DialogSize, Icon, NumberField, Select, SliderField, Variant, button, dialog,
    dialog_footer, error_text, icon_button, number_field, scroll_area, select, slider_field,
    switch_row,
};

/// The pause between an answer and the next question.
const ASK_AGAIN_AFTER: Duration = Duration::from_secs(5);
/// Where the two start when the printer no longer keeps its own.
const DARKNESS: u8 = 8;
const SPEED: f32 = 3.0;

/// Which printer gets the labels.
pub(super) fn printer_choice(print: Print) -> impl IntoElement {
    let words = &texts().print;
    dynamic(move || match print.printers.get() {
        None => text(words.looking)
            .text_color(|| theme().muted_foreground)
            .into_element(),
        Some(printers) if printers.is_empty() => view()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_2()
            .child(text(words.no_printer))
            .child(
                button(Variant::Outline)
                    .on_press(move || print.find_printers())
                    .child(text(words.look_again)),
            )
            .into_element(),
        Some(printers) => untracked(|| chooser(print, printers)).into_element(),
    })
}

fn chooser(print: Print, printers: Vec<String>) -> View {
    let printers = printers
        .into_iter()
        .map(|name| (name.clone(), SharedString::from(name)))
        .collect();
    let chosen = select(Select {
        name: texts().print.printer,
        title: true,
        value: move || print.printer.get(),
        groups: vec![(None, printers)],
        disabled: false,
        on_change: move |printer| print.printer.set(printer),
    });
    let settings = icon_button(Icon::Settings, move || {
        SharedString::from((texts().printer.title)(&print.printer.get()))
    })
    .on_press(move || print.show_settings.set(true));
    view()
        .gap(px(6.0))
        .child(
            view()
                .flex_row()
                .items_end()
                .gap_1()
                // A long printer name is cut short and does not push the gear out.
                .child(chosen.flex_1().min_w(px(0.0)))
                .child(settings),
        )
        .child(status(print.printer))
}

/// What the print system says about the printer, asked again and again. It is
/// only a hint: it can be old, and it never stops a print.
fn status(printer: Signal<String>) -> View {
    // Not set while nothing is known. An answer cannot be compared.
    let answer = signal_with(None::<PrinterState>, SignalEquals::Never);
    effect(move || {
        let printer = printer.get();
        answer.set(None);
        // Another printer ends this task.
        spawn(async move {
            loop {
                let asked = printer.clone();
                let found = in_background(move || Ok(commands::printer_state(&asked))).await;
                answer.set(found.ok().flatten());
                timer(ASK_AGAIN_AFTER).await;
            }
        });
    });
    // As high while nothing is known, so that Print does not move.
    view().min_h_4().child(dynamic(move || {
        answer.with(|answer| answer.as_ref().map(report))
    }))
}

fn report(state: &PrinterState) -> View {
    let words = &texts().print;
    let status = match state.status {
        Status::Idle => words.statuses.idle,
        Status::Printing => words.statuses.printing,
        Status::Stopped => words.statuses.stopped,
    };
    let alerts = state
        .alerts
        .iter()
        .map(|alert| (words.alerts)(alert).unwrap_or(alert));
    let all: Vec<&str> = std::iter::once(status).chain(alerts).collect();
    let wrong = matches!(state.status, Status::Stopped) || !state.alerts.is_empty();
    let said = text(all.join(" · ")).text_xs();
    let said = if wrong {
        said.rounded(px(RADIUS_MD))
            .px_2()
            .py(px(2.0))
            .bg(warn)
            .text_color(warn_foreground)
    } else {
        said.text_color(|| theme().muted_foreground)
    };
    view()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap_1()
        .child(
            text(words.reports)
                .text_xs()
                .text_color(|| theme().muted_foreground),
        )
        .child(said)
}

/// The settings of one printer: how dark and fast it prints, and a small shift.
pub(super) fn settings_dialog(
    printer: String,
    on_close: impl Fn() + Copy + 'static,
) -> impl IntoElement {
    let words = &texts().printer;
    let state = state();
    // Not set until the settings are read.
    let draft = signal(None::<PrinterSettings>);
    let error = signal(None::<String>);
    let title = SharedString::from((words.title)(&printer));
    let name = printer.clone();
    spawn(async move {
        match in_background(move || commands::printer_settings(&name)).await {
            Ok(settings) => draft.set(Some(settings)),
            Err(message) => error.set(Some(message)),
        }
    });
    let save = move |printer: String| {
        // A number that is still being typed is taken first.
        leave_field(state);
        let Some(settings) = draft.get_untracked() else {
            return;
        };
        error.set(None);
        spawn(async move {
            let saving =
                in_background(move || commands::save_printer_settings(&printer, &settings));
            match saving.await {
                Ok(()) => on_close(),
                Err(message) => error.set(Some(message)),
            }
        });
    };
    let loaded = computed(move || draft.with(Option::is_some));
    let form = view()
        .gap_4()
        .child(when(loaded, move || settings_fields(draft)))
        .child(error_text(move || {
            error.get().map(|error| (texts().message)(&error))
        }));
    // Without the settings there is nothing to save.
    let buttons = when(loaded, move || {
        let printer = printer.clone();
        dialog_footer(vec![
            button(Variant::Outline)
                .on_press(on_close)
                .child(text(words.cancel))
                .into_element(),
            button(Variant::Primary)
                .on_press(move || save(printer.clone()))
                .child(text(words.save))
                .into_element(),
        ])
    });
    dialog(
        Dialog {
            title: Some(title),
            name: None,
            description: None,
            on_close,
            close_button: true,
            size: DialogSize::Width(448.0),
        },
        view()
            .flex_shrink_1()
            .min_h(px(0.0))
            .gap_4()
            .child(scroll_area().flex_shrink_1().min_h(px(0.0)).child(form))
            .child(buttons),
    )
}

fn settings_fields(draft: Signal<Option<PrinterSettings>>) -> View {
    let words = &texts().printer;
    // These run only while the settings are there.
    let read = move || draft.get().unwrap_or_default();
    let change = move |edit: &dyn Fn(&mut PrinterSettings)| {
        draft.update(|draft| {
            if let Some(settings) = draft {
                edit(settings);
            }
        });
    };
    let darkness = switch_row(
        words.darkness_as_is,
        move || read().darkness.is_none(),
        move |as_is| change(&|settings| settings.darkness = (!as_is).then_some(DARKNESS)),
    );
    let own_darkness = computed(move || read().darkness.is_some());
    let darkness_slider = when(own_darkness, move || {
        slider_field(SliderField {
            label: words.darkness,
            value: move || i32::from(read().darkness.unwrap_or(DARKNESS)),
            min: 0,
            max: 15,
            step: 1,
            on_start: || {},
            on_change: move |number| change(&|settings| settings.darkness = Some(number as u8)),
            on_end: || {},
        })
    });
    let speed = switch_row(
        words.speed_as_is,
        move || read().speed.is_none(),
        move |as_is| change(&|settings| settings.speed = (!as_is).then_some(SPEED)),
    );
    let own_speed = computed(move || read().speed.is_some());
    let speed_field = when(own_speed, move || {
        number_field(NumberField {
            label: words.speed,
            value: move || read().speed.unwrap_or(SPEED),
            min: 1.0,
            max: 14.0,
            length: false,
            on_change: move |number| change(&|settings| settings.speed = Some(number)),
        })
    });
    let shift_right = number_field(NumberField {
        label: words.shift_right,
        value: move || read().shift_x_mm,
        min: -10.0,
        max: 10.0,
        length: true,
        on_change: move |number| change(&|settings| settings.shift_x_mm = number),
    });
    let shift_down = number_field(NumberField {
        label: words.shift_down,
        value: move || read().shift_y_mm,
        min: -10.0,
        max: 10.0,
        length: true,
        on_change: move |number| change(&|settings| settings.shift_y_mm = number),
    });
    view()
        .gap_4()
        .child(darkness)
        .child(darkness_slider)
        .child(speed)
        .child(speed_field)
        .child(
            view()
                .gap(px(6.0))
                .child(
                    view()
                        .flex_row()
                        .gap_2()
                        .child(shift_right.flex_1())
                        .child(shift_down.flex_1()),
                )
                .child(
                    text(words.shift_hint)
                        .text_xs()
                        .text_color(|| theme().muted_foreground),
                ),
        )
}
