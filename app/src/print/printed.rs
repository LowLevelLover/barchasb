//! What was printed so far: the last lines of the log.

use std::path::Path;

use barchasb::dates::{parse_day, show_day};
use barchasb::label::DateStyle;
use barchasb::log::Printed;
use barchasb::numbers::to_persian_digits;
use nsh_base::theme;
use nsh_core::prelude::*;

use crate::commands::{self, in_background};
use crate::texts::{Language, language, texts};
use crate::ui::{Dialog, DialogSize, dialog, error_text, scroll_area, tooltip};

pub(super) fn printed_dialog(on_close: impl Fn() + 'static) -> impl IntoElement {
    let words = &texts().printed;
    // Not set until the log is read. Its lines cannot be compared.
    let prints = signal_with(None::<Vec<Printed>>, SignalEquals::Never);
    let error = signal(None::<String>);
    spawn(async move {
        match in_background(commands::last_printed).await {
            Ok(found) => prints.set(Some(found)),
            Err(message) => error.set(Some(message)),
        }
    });
    let found = dynamic(move || {
        prints.with(|prints| match prints {
            Some(prints) if prints.is_empty() => Some(text(words.nothing).into_element()),
            Some(prints) => Some(table(prints).into_element()),
            None => None,
        })
    });
    dialog(
        Dialog {
            title: Some(words.title.into()),
            name: None,
            description: Some(words.last.into()),
            on_close,
            close_button: true,
            size: DialogSize::Width(768.0),
        },
        scroll_area().flex_shrink_1().min_h(px(0.0)).child(
            view()
                .child(error_text(move || {
                    error.get().map(|error| (texts().message)(&error))
                }))
                .child(found),
        ),
    )
}

fn table(prints: &[Printed]) -> View {
    let words = &texts().printed;
    let title = |name: &str| {
        text(name.to_string())
            .p(px(6.0))
            .text_xs()
            .text_color(|| theme().muted_foreground)
    };
    let mut cells: Vec<AnyElement> = [
        words.time,
        words.printer,
        words.label,
        words.labels,
        words.rows,
    ]
    .into_iter()
    .map(|name| title(name).into_element())
    .collect();
    for line in prints {
        let cell = |words: String| {
            text(words)
                .p(px(6.0))
                .border_t_1()
                .border_color(|| theme().border)
        };
        // A long name or list of rows is cut short; the whole one is in the
        // tooltip. In Persian they stand on the right, in either direction.
        let short = |words: String, width: f32, direction: WritingDirection| {
            let whole = SharedString::from(words.clone());
            let shown = cell(words).writing_direction(direction);
            tooltip(shown.max_w(px(width)).truncate(), whole)
        };
        let file = Path::new(&line.label).file_name();
        let file = file.map_or_else(
            || texts().top_bar.untitled.to_string(),
            |name| name.to_string_lossy().into_owned(),
        );
        cells.extend([
            cell(shown_time(&line.time))
                .whitespace_nowrap()
                .into_element(),
            // A name is written the way of its own letters.
            short(line.printer.clone(), 160.0, WritingDirection::Auto).into_element(),
            short(file, 192.0, WritingDirection::Auto).into_element(),
            cell((texts().number)(&line.labels)).into_element(),
            // Rows such as "۱-۵, ۸" are always read from left to right.
            short((texts().number)(&line.rows), 160.0, WritingDirection::Ltr).into_element(),
        ]);
    }
    view()
        .grid()
        .grid_template_columns("auto auto auto auto auto")
        .children(cells)
}

/// The time as the log has it, "2026-12-29 09:05:00", and in Persian with the
/// Persian date: "۱۴۰۵/۱۰/۸, ۹:۰۵".
fn shown_time(time: &str) -> String {
    if language() == Language::English {
        return time.to_string();
    }
    let parts = time.split_once(' ').and_then(|(date, clock)| {
        let day = parse_day(date)?;
        let (hour, minutes) = clock.split_once(':')?;
        Some((day, hour.parse::<u32>().ok()?, minutes.get(..2)?))
    });
    // A line of the log that was changed by hand is shown as it is.
    let Some((day, hour, minute)) = parts else {
        return time.to_string();
    };
    // Month and day without a zero in front.
    let date = show_day(day, DateStyle::Persian).replace("/۰", "/");
    format!("{date}, {}", to_persian_digits(&format!("{hour}:{minute}")))
}
