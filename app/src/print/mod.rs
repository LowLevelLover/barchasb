//! The print window: what to print and how often, and on which printer. With a
//! list, every row to print is shown as a picture, and one wrong row stops the
//! whole print.

mod choices;
pub mod order;
mod preview;
mod printed;
mod printer;

use std::collections::BTreeSet;
use std::time::Duration;

use barchasb::painter::Problem;
use nsh_base::{ButtonElement, theme};
use nsh_core::prelude::*;

use self::order::{Choices, Parity, Which, chosen_rows, label_order, whole_number};
use crate::commands::{self, MOST_LABELS, in_background};
use crate::files;
use crate::list::{Colour, List};
use crate::objects::ObjectType;
use crate::remembered;
use crate::state::{State, state};
use crate::texts::texts;
use crate::ui::{
    Dialog, DialogSize, Variant, button, dialog, dialog_footer, error_text, label_above, narrow,
    scroll_area, text_field,
};

/// How long "Sent" stays before the window closes.
const CLOSE_AFTER: Duration = Duration::from_millis(1500);
/// Under this name the last used printer is remembered.
const REMEMBERED: &str = "printer";

/// What the parts of the window share.
#[derive(Clone, Copy)]
struct Print {
    state: State,
    /// Not set while they are being looked for.
    printers: Signal<Option<Vec<String>>>,
    printer: Signal<String>,
    choices: Signal<Choices>,
    /// The chosen rows. Not set if the typed rows are wrong.
    rows: Memo<Option<Vec<usize>>>,
    /// The chosen rows without those that have 0 copies.
    printed: Memo<Vec<usize>>,
    /// The rows whose number of copies is not a whole number.
    bad_copies: Memo<BTreeSet<usize>>,
    /// How many labels come out.
    total: Memo<u64>,
    /// The rows that cannot be drawn.
    broken: Memo<Vec<usize>>,
    checking: Memo<bool>,
    error: Signal<Option<String>>,
    /// The printer that got the labels. Not set until they are sent.
    sent_to: Signal<Option<String>>,
    /// Set if the labels were printed but are not in the log: why not.
    not_logged: Signal<Option<String>>,
    /// The two windows that open over this one.
    show_printed: Signal<bool>,
    show_settings: Signal<bool>,
    /// The window's own: what runs for it stops when it closes.
    owner: Owner,
}

pub fn print_dialog() -> impl IntoElement {
    let state = state();
    when(
        move || state.files.print_dialog_open.get(),
        move || window(Print::new(state)),
    )
}

fn window(print: Print) -> Vec<AnyElement> {
    print.find_printers();
    let with_list = untracked(|| print.state.list.has_list());
    let on_close = move || print.close();
    let (content, size) = if with_list {
        (with_list_content(print), DialogSize::Full(1344.0))
    } else {
        (one_label_content(print), DialogSize::SMALL)
    };
    let main = dialog(
        Dialog {
            title: None,
            name: Some(texts().print.title.into()),
            description: None,
            on_close,
            close_button: true,
            size,
        },
        content,
    );
    let printed = when(print.show_printed, move || {
        printed::printed_dialog(move || print.show_printed.set(false))
    });
    let settings = when(print.show_settings, move || {
        let printer = print.printer.get_untracked();
        printer::settings_dialog(printer, move || print.show_settings.set(false))
    });
    vec![
        main.into_element(),
        printed.into_element(),
        settings.into_element(),
    ]
}

/// The choices beside the pictures of the chosen rows.
fn with_list_content(print: Print) -> View {
    let words = &texts().print;
    let summary = text("")
        .text_color(|| theme().muted_foreground)
        .child(text(move || (words.summary)(print.printed.with(Vec::len))))
        .child(
            text(move || (words.will_be_used)(print.total.get() as usize))
                .font_weight(FontWeight::BOLD)
                .text_color(|| theme().foreground),
        )
        .child(text(words.used));
    let left = view()
        // A narrow window must still show a whole card beside the choices.
        .w(move || px(if narrow() { 288.0 } else { 320.0 }))
        .flex_shrink_0()
        .border_e(px(1.0))
        .border_color(|| theme().border)
        .child(heading(print).p_4().pb_0())
        .child(
            scroll_area().flex_1().min_h(px(0.0)).child(
                view()
                    .p_4()
                    .gap_4()
                    .child(printer::printer_choice(print))
                    .child(choices::print_choices(print)),
            ),
        )
        .child(
            view()
                .gap_2()
                .border_t_1()
                .border_color(|| theme().border)
                .p_4()
                .child(summary)
                .children(messages(print))
                .child(print_button(print).h(px(40.0)).w_full()),
        );
    view()
        .flex_row()
        .flex_1()
        .min_h(px(0.0))
        .child(left)
        .child(preview::preview(print))
}

/// Without a list only the printer and the number of copies can be chosen.
fn one_label_content(print: Print) -> View {
    let words = &texts().print;
    let copies = text_field(
        move || print.choices.with(|choices| choices.fixed.clone()),
        move |typed| {
            print
                .choices
                .update(|choices| choices.fixed = typed.to_string());
        },
    )
    .label(words.copies)
    .ltr()
    .auto_focus(true)
    .on_enter(move || print.send());
    view()
        .gap_4()
        .child(heading(print).pe_8())
        .child(printer::printer_choice(print))
        .child(label_above(words.copies, copies))
        .children(messages(print))
        .child(dialog_footer(vec![print_button(print).into_element()]))
}

/// The title, with the button for what was printed so far.
fn heading(print: Print) -> View {
    view()
        .flex_row()
        .items_center()
        .justify_between()
        .child(
            text(texts().print.title)
                .role(AccessibilityRole::Header)
                .text_base()
                .line_height(px(16.0)),
        )
        .child(
            button(Variant::Ghost)
                .h(px(28.0))
                .my(px(-6.0))
                .on_press(move || print.show_printed.set(true))
                .child(text(texts().print.printed_so_far).text_size(px(12.8))),
        )
}

/// Why Print is off, what went wrong, or that it was sent.
fn messages(print: Print) -> Vec<AnyElement> {
    let why = computed(move || print.why());
    let reason = when(
        move || why.with(Option::is_some),
        move || {
            text(move || why.get().map(|(words, _)| words).unwrap_or_default()).text_color(
                move || {
                    if why.get().is_some_and(|(_, only_wait)| only_wait) {
                        theme().muted_foreground
                    } else {
                        theme().destructive
                    }
                },
            )
        },
    );
    let error = error_text(move || print.error.get().map(|error| (texts().message)(&error)));
    let sent = when(
        move || print.sent_to.with(Option::is_some),
        move || text(move || (texts().print.sent)(&print.sent_to.get().unwrap_or_default())),
    );
    let not_logged = error_text(move || {
        print.not_logged.get().map(|reason| {
            let reason = (texts().message)(&reason);
            format!("{} {reason}", texts().print.not_logged)
        })
    });
    vec![
        reason.into_element(),
        error.into_element(),
        sent.into_element(),
        not_logged.into_element(),
    ]
}

fn print_button(print: Print) -> ButtonElement {
    button(Variant::Primary)
        .on_press(move || print.send())
        .disabled(move || print.blocked())
        .child(text(move || match print.total.get() {
            0 => texts().print.print.to_string(),
            total => (texts().print.print_labels)(total as usize),
        }))
}

impl Print {
    /// Only while the window is built.
    fn new(state: State) -> Print {
        let list = state.list;
        // A list with a column "copies" says itself how often each row is printed.
        let has_copies = untracked(|| {
            list.has_list() && list.column_names().iter().any(|name| name == "copies")
        });
        let copies_column = if has_copies { "copies" } else { "" };
        let choices = signal(Choices {
            which: Which::All,
            typed: String::new(),
            parity: Parity::All,
            from_column: has_copies,
            column: copies_column.to_string(),
            fixed: (texts().number)(&1),
            together: true,
            last_first: false,
        });

        let rows = computed(move || {
            let count = list.row_count();
            let current = list.current();
            choices.with(|choices| {
                list.ticked
                    .with(|ticked| chosen_rows(choices, count, current, ticked))
            })
        });
        let printed = computed(move || {
            let choices = choices.get();
            let mut printed = rows.get().unwrap_or_default();
            // While the number for all is wrong, every chosen row stays in sight.
            if !fixed_is_wrong(&choices) {
                printed.retain(|&row| copies_of(list, &choices, row) != Some(0));
            }
            printed
        });
        let bad_copies = computed(move || {
            let choices = choices.get();
            let rows = printed.get().into_iter();
            rows.filter(|&row| copies_of(list, &choices, row).is_none())
                .collect::<BTreeSet<_>>()
        });
        let total = computed(move || {
            let choices = choices.get();
            let copies = |row| u64::from(copies_of(list, &choices, row).unwrap_or(0));
            printed.get().into_iter().map(copies).sum::<u64>()
        });
        let broken = computed(move || {
            let mut rows = printed.get();
            rows.retain(|&row| list.colour(row) == Some(Colour::Red));
            rows
        });
        let checking = computed(move || {
            list.checking()
                || !list.problems.with(|problems| {
                    printed.with(|printed| {
                        printed
                            .iter()
                            .all(|&row| problems.get(row).is_some_and(Option::is_some))
                    })
                })
        });

        Print {
            state,
            printers: signal(None),
            printer: signal(String::new()),
            choices,
            rows,
            printed,
            bad_copies,
            total,
            broken,
            checking,
            error: signal(None),
            sent_to: signal(None),
            not_logged: signal(None),
            show_printed: signal(false),
            show_settings: signal(false),
            owner: Owner::current(),
        }
    }

    /// Every way out of the window goes through here.
    fn close(self) {
        // While it prints, the window stays: the task that sends still writes
        // to it, and an error must not be lost.
        if self.state.files.busy.get_untracked() {
            return;
        }
        self.state.files.print_dialog_open.set(false);
    }

    fn find_printers(self) {
        self.printers.set(None);
        self.error.set(None);
        self.owner.run(|| {
            spawn(async move {
                match in_background(commands::printer_names).await {
                    Ok(found) => {
                        let last = remembered::get(REMEMBERED);
                        let printer = found
                            .iter()
                            .find(|name| Some(*name) == last.as_ref())
                            .or(found.first());
                        self.printer.set(printer.cloned().unwrap_or_default());
                        self.printers.set(Some(found));
                    }
                    Err(message) => {
                        self.printers.set(Some(Vec::new()));
                        self.error.set(Some(message));
                    }
                }
            })
        });
    }

    fn blocked(self) -> bool {
        self.printer.with(String::is_empty)
            || self.rows.with(Option::is_none)
            || self.checking.get()
            || !self.broken.with(Vec::is_empty)
            || !self.bad_copies.with(BTreeSet::is_empty)
            || self.choices.with(fixed_is_wrong)
            || !(1..=MOST_LABELS).contains(&self.total.get())
            || self.state.files.busy.get()
            || self.sent_to.with(Option::is_some)
    }

    /// Why Print is off: the words, and whether it is only a wait.
    fn why(self) -> Option<(String, bool)> {
        let words = &texts().print;
        let list = self.state.list;
        let wrong = |words: String| Some((words, false));
        let has_list = list.has_list();
        // Without a list: why the label cannot be drawn.
        if !has_list && let Some((kind, message)) = self.broken_object() {
            let error = (texts().object_error)(kind, &message);
            return wrong(format!("{} {error}", words.fix_first));
        }
        if self.choices.with(fixed_is_wrong) {
            return wrong(words.wrong_copies.to_string());
        }
        if !has_list {
            return None;
        }
        if self.rows.with(Option::is_none) {
            return wrong((words.wrong_rows)(list.row_count()));
        }
        if self.checking.get() {
            let checking = (words.checking)(list.checked.get(), list.row_count());
            return Some((checking, true));
        }
        if !self.broken.with(Vec::is_empty) {
            let numbers: Vec<usize> = self.broken.get().iter().map(|row| row + 1).collect();
            return wrong((words.must_fix)(&(words.row_names)(&numbers)));
        }
        if let Some(row) = self.bad_copies.with(|rows| rows.first().copied()) {
            return wrong((words.bad_copies)(row + 1));
        }
        (self.total.get() > MOST_LABELS).then(|| (words.too_many.to_string(), false))
    }

    /// The kind of the first object that cannot be drawn, without a list, and
    /// why.
    fn broken_object(self) -> Option<(ObjectType, String)> {
        let found = self.state.list.problems.with(|problems| {
            let problems = problems.first()?.as_ref()?;
            problems.iter().find_map(|problem| match problem {
                Problem::Broken { object, message } => Some((*object, message.clone())),
                _ => None,
            })
        });
        let (object, message) = found?;
        let kind = self
            .state
            .editor
            .label
            .with(|label| label.objects.get(object).map(ObjectType::of))?;
        Some((kind, message))
    }

    fn send(self) {
        if untracked(|| self.blocked()) {
            return;
        }
        let state = self.state;
        let choices = self.choices.get_untracked();
        let labels = label_order(
            &self.printed.get_untracked(),
            |row| untracked(|| copies_of(state.list, &choices, row)).unwrap_or(0),
            choices.together,
            choices.last_first,
        );
        files::run(state, async move {
            self.error.set(None);
            // Another program can have changed the list since this window opened.
            if !files::list_unchanged(state).await {
                return Ok(());
            }
            let label = state.editor.label.get_untracked();
            let Some(values) = state.list.values.get_untracked() else {
                return Ok(());
            };
            let printer = self.printer.get_untracked();
            let path = state.editor.path.get_untracked();
            let to = printer.clone();
            let printing = in_background(move || {
                commands::print_labels(&label, &values, &labels, &to, path.as_deref())
            });
            match printing.await {
                Ok(reason) => {
                    remembered::set(REMEMBERED, &printer);
                    announce_for_accessibility((texts().print.sent)(&printer));
                    self.sent_to.set(Some(printer));
                    match reason {
                        // A reason has to be read, so then the window stays.
                        Some(reason) => self.not_logged.set(Some(reason)),
                        None => self.close_soon(),
                    }
                }
                Err(message) => self.error.set(Some(message)),
            }
            Ok(())
        });
    }

    fn close_soon(self) {
        self.owner.run(|| {
            set_timeout(CLOSE_AFTER, move || {
                // Not while one of the windows over this one is open.
                if !self.show_printed.get_untracked() && !self.show_settings.get_untracked() {
                    self.close();
                }
            })
        });
    }
}

/// The number typed for all rows, if it can be used.
fn fixed_copies(choices: &Choices) -> Option<u32> {
    whole_number(&choices.fixed).filter(|&number| (1..=MOST_LABELS).contains(&u64::from(number)))
}

fn fixed_is_wrong(choices: &Choices) -> bool {
    !choices.from_column && fixed_copies(choices).is_none()
}

/// Not set for a cell that is not a whole number.
fn copies_of(list: List, choices: &Choices, row: usize) -> Option<u32> {
    if !choices.from_column {
        return Some(fixed_copies(choices).unwrap_or(0));
    }
    list.values.with(|values| {
        let values = values.as_ref()?;
        let column = values
            .names
            .iter()
            .position(|name| *name == choices.column)?;
        let cell = values.rows.get(row)?.get(column)?;
        match cell.error {
            Some(_) => None,
            None => whole_number(&cell.plain),
        }
    })
}
