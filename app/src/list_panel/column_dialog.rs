//! How one column is put on the label: its format and its formula. Also the way
//! to add a column. The line at the bottom shows what a row becomes.

use barchasb::columns::Cell;
use barchasb::label::{Column, DateStyle, Show};
use barchasb::list::Table;
use nsh_core::prelude::*;

use super::insert_columns::insert_names;
use crate::commands;
use crate::state::{State, state};
use crate::texts::texts;
use crate::ui::{
    Dialog, DialogSize, Opt, Variant, auto_text, button, choice, dialog, dialog_footer, direction,
    error_text, label_above, scroll_area, switch_row, text_field,
};

/// What is known of the column when the dialog opens. It stays the same while
/// the dialog is open.
#[derive(Clone)]
struct Opened {
    /// Not set for a new column.
    name: Option<String>,
    in_list: bool,
    /// The column that the program adds itself: only its style can be chosen.
    is_today: bool,
    /// The names of all columns.
    all: Vec<String>,
}

impl Opened {
    fn new(state: State) -> Opened {
        let name = state
            .files
            .column
            .get_untracked()
            .and_then(|asked| asked.name);
        let in_list = name.as_ref().is_some_and(|name| {
            state
                .editor
                .table
                .with_untracked(|table| table.names.contains(name))
        });
        let is_today = !in_list && name.as_deref() == Some("today");
        let all = untracked(|| state.list.value_names());
        Opened {
            name,
            in_list,
            is_today,
            all,
        }
    }

    fn is_new(&self) -> bool {
        self.name.is_none()
    }

    /// Whether the column exists only through its formula.
    fn calculated(&self) -> bool {
        !self.is_new() && !self.in_list && !self.is_today
    }

    /// What a formula can use: the columns before this one, itself and today.
    fn usable(&self) -> Vec<String> {
        let Some(name) = &self.name else {
            return self.all.clone();
        };
        let here = self.all.iter().position(|one| one == name);
        let before = here.map_or(0, |here| here + usize::from(self.in_list));
        let mut usable = self.all[..before].to_vec();
        if !usable.iter().any(|name| name == "today") {
            usable.push("today".to_string());
        }
        usable
    }
}

#[component]
pub fn ColumnDialog() -> impl IntoElement {
    let state = state();
    let opened = Opened::new(state);
    let words = &texts().column;

    let typed = signal(String::new());
    let name = {
        let opened_name = opened.name.clone();
        computed(move || {
            opened_name
                .clone()
                .unwrap_or_else(|| typed.get().trim().to_string())
        })
    };
    let draft = signal(opened.name.as_ref().map_or_else(Column::default, |name| {
        state
            .editor
            .label
            .with_untracked(|label| label.columns.get(name).cloned().unwrap_or_default())
    }));
    let name_error = {
        let opened = opened.clone();
        computed(move || {
            let name = name.get();
            if !opened.is_new() || name.is_empty() {
                None
            } else if name.contains(['{', '}', '"']) {
                Some(words.wrong_name)
            } else if opened.all.contains(&name) {
                Some(words.name_taken)
            } else {
                None
            }
        })
    };
    // Without a list, a new column can only be a calculated one.
    let ready = {
        let is_new = opened.is_new();
        computed(move || {
            !name.with(String::is_empty)
                && name_error.get().is_none()
                && (!is_new
                    || state.list.has_list()
                    || draft.with(|draft| !draft.formula.trim().is_empty()))
        })
    };

    // The row on the label, as this column would make it.
    let row = state.list.current();
    let preview = preview(state, row, opened.is_new(), name, draft, ready);

    let close = move || state.files.column.set(None);
    let done = {
        let opened = opened.clone();
        move || {
            if !ready.get_untracked() {
                return;
            }
            let column = settings(draft.get_untracked());
            save(state, &opened, name.get_untracked(), column);
            close();
        }
    };

    let title = match &opened.name {
        None => words.new_title.to_string(),
        Some(name) => (words.title)(name),
    };

    let name_field = opened.is_new().then(|| {
        let field = text_field(move || typed.get(), move |text| typed.set(text.to_owned()))
            .label(words.name)
            .auto_focus(true)
            .on_enter(done.clone());
        view()
            .gap_4()
            .child(label_above(words.name, field))
            .child(error_text(move || name_error.get().map(String::from)))
    });

    let format = (!opened.is_new() && !opened.is_today).then(|| format_choices(draft));
    let style = {
        let is_today = opened.is_today;
        when(
            move || is_today || draft.with(|draft| draft.show == Show::Date),
            move || {
                choice(
                    Some(words.date_style),
                    vec![
                        Opt::word(DateStyle::Persian, "۱۴۰۵/۱۰/۰۴"),
                        Opt::word(DateStyle::PersianMonth, "۴ دی ۱۴۰۵"),
                        Opt::word(DateStyle::Gregorian, "2026-12-25"),
                    ],
                    move || draft.with(|draft| draft.style),
                    move |style| draft.update(|draft| draft.style = style),
                )
            },
        )
    };
    let formula = (!opened.is_today).then(|| formula_field(state, &opened, draft, done.clone()));
    let preview_line = preview_line(state, row, opened.in_list, name, preview);

    let cancel = button(Variant::Outline)
        .on_press(close)
        .child(text(words.cancel));
    let accept = button(Variant::Primary)
        .disabled(move || !ready.get())
        .on_press(done)
        .child(text(words.done));

    let content = view()
        .gap_4()
        .child(name_field)
        .child(format)
        .child(style)
        .child(formula)
        .child(preview_line);
    dialog(
        Dialog {
            title: Some(title.into()),
            name: None,
            description: None,
            on_close: close,
            close_button: true,
            size: DialogSize::Width(512.0),
        },
        view()
            .gap_4()
            .flex_shrink_1()
            .min_h(px(0.0))
            // A low window scrolls through it.
            .child(scroll_area().flex_shrink_1().min_h(px(0.0)).child(content))
            .child(dialog_footer(vec![
                cancel.into_element(),
                accept.into_element(),
            ])),
    )
}

/// Puts the column on the label, or a new empty one into the list.
fn save(state: State, opened: &Opened, name: String, column: Column) {
    // A new column without a formula is an empty one in the list.
    if opened.is_new() && column.formula.is_empty() {
        state.list.add_column(name);
    } else {
        // Nothing to remember: all is as usual, or the column is removed.
        let forget =
            column == Column::default() || (opened.calculated() && column.formula.is_empty());
        state.editor.change(|label| {
            if forget {
                label.columns.remove(&name);
            } else {
                label.columns.insert(name, column);
            }
        });
    }
}

/// The draft as the label file holds it: a formula of only spaces is none.
fn settings(mut column: Column) -> Column {
    if column.formula.trim().is_empty() {
        column.formula.clear();
    }
    column
}

/// What the row on the label becomes with the column as it is chosen now.
fn preview(
    state: State,
    row: usize,
    is_new: bool,
    name: Memo<String>,
    draft: Signal<Column>,
    ready: Memo<bool>,
) -> Signal<Option<Cell>> {
    let preview = signal(None);
    effect(move || {
        let name = name.get();
        let column = settings(draft.get());
        let cells = state
            .editor
            .table
            .with(|table| Some((table.names.clone(), table.rows.get(row)?.clone())));
        // A new column without a formula is just empty.
        let wanted = ready.get() && !(is_new && column.formula.is_empty());
        let Some((names, cells)) = cells.filter(|_| wanted) else {
            preview.set(None);
            return;
        };
        let mut columns = state
            .editor
            .label
            .with_untracked(|label| label.columns.clone());
        columns.insert(name.clone(), column);
        let table = Table {
            names,
            rows: vec![cells],
        };
        // The next change drops this task, so that only the newest one counts.
        spawn(async move {
            let values =
                commands::in_background(move || Ok(commands::calculate(&table, &columns))).await;
            if let Ok(values) = values {
                let at = values.names.iter().position(|one| *one == name);
                preview.set(at.and_then(|at| values.rows.first()?.get(at).cloned()));
            }
        });
    });
    preview
}

/// How the value is shown: as a text, a number, a date or a barcode.
fn format_choices(draft: Signal<Column>) -> impl IntoElement {
    let words = &texts().column;
    let shows = choice(
        Some(words.show_as),
        vec![
            Opt::word(Show::Text, words.text),
            Opt::word(Show::Number, words.number),
            Opt::word(Show::Date, words.date),
            Opt::word(Show::Barcode, words.barcode),
        ],
        move || draft.with(|draft| draft.show),
        move |show| draft.update(|draft| draft.show = show),
    );
    let digits = when(
        move || draft.with(|draft| matches!(draft.show, Show::Text | Show::Number)),
        move || {
            choice(
                Some(words.digits),
                vec![Opt::word(false, "123"), Opt::word(true, "۱۲۳")],
                move || draft.with(|draft| draft.persian_digits),
                move |persian| draft.update(|draft| draft.persian_digits = persian),
            )
        },
    );
    let number = when(
        move || draft.with(|draft| draft.show == Show::Number),
        move || {
            let mut decimals = vec![Opt::word(None, words.as_in_list)];
            decimals
                .extend((0..=6u8).map(|number| Opt::word(Some(number), (texts().number)(&number))));
            view()
                .gap_4()
                .child(choice(
                    Some(words.decimals),
                    decimals,
                    move || draft.with(|draft| draft.decimals),
                    move |decimals| draft.update(|draft| draft.decimals = decimals),
                ))
                .child(switch_row(
                    move || (words.thousands)(draft.with(|draft| draft.persian_digits)),
                    move || draft.with(|draft| draft.thousands),
                    move |on| draft.update(|draft| draft.thousands = on),
                ))
        },
    );
    view().gap_4().child(shows).child(digits).child(number)
}

fn formula_field(
    state: State,
    opened: &Opened,
    draft: Signal<Column>,
    done: impl Fn() + 'static,
) -> impl IntoElement {
    let words = &texts().column;
    let field = element_ref();
    let in_list = opened.in_list;
    let new_in_list = opened.is_new();
    let title = move || {
        if in_list {
            words.formula
        } else if new_in_list && state.list.has_list() {
            words.new_formula
        } else {
            words.own_formula
        }
    };
    let input = text_field(
        move || draft.with(|draft| draft.formula.clone()),
        move |formula| draft.update(|draft| draft.formula = formula.to_owned()),
    )
    .label(title)
    .mono()
    .ltr()
    .element_ref(&field)
    .on_enter(done);
    let calculated = opened.calculated();

    view()
        .gap(px(6.0))
        .child(label_above(title, input))
        .child(insert_names(field, opened.usable()))
        .child(error_text(move || {
            let empty = draft.with(|draft| draft.formula.trim().is_empty());
            (calculated && empty).then(|| words.removes.to_string())
        }))
}

/// The row, what the list holds there, and what it becomes.
fn preview_line(
    state: State,
    row: usize,
    in_list: bool,
    name: Memo<String>,
    preview: Signal<Option<Cell>>,
) -> impl IntoElement {
    let words = &texts().column;
    let right_to_left = direction() == LayoutDirection::Rtl;
    let becomes = move || {
        if !in_list {
            return (words.new)(row + 1);
        }
        let name = name.get();
        let in_file = state.editor.table.with(|table| {
            let column = table.names.iter().position(|one| *one == name)?;
            table.rows.get(row)?.get(column).cloned()
        });
        (words.becomes)(row + 1, &in_file.unwrap_or_default())
    };
    when(
        move || preview.with(Option::is_some),
        move || {
            let error = move || preview.with(|cell| cell.as_ref()?.error.clone());
            let shown = move || {
                preview.with(|cell| {
                    cell.as_ref()
                        .map_or(String::new(), |cell| cell.shown.clone())
                })
            };
            // A long value or message goes below, so that the words stay whole.
            view()
                .test_id("preview")
                .flex_row()
                .flex_wrap()
                .items_baseline()
                .justify_between()
                .gap_x_4()
                .gap_y_1()
                .p_3()
                .rounded_lg()
                .bg(|| nsh_base::theme().muted)
                .child(
                    text(becomes)
                        .flex_shrink_1()
                        .truncate()
                        .text_color(|| nsh_base::theme().muted_foreground),
                )
                .child(when(
                    move || error().is_some(),
                    move || {
                        text(move || (texts().message)(&error().unwrap_or_default()))
                            .flex_shrink_1()
                            .ms(auto())
                            // At the end of the line, where the language stops.
                            .map(|message| {
                                if right_to_left {
                                    message.text_left()
                                } else {
                                    message.text_right()
                                }
                            })
                            .text_color(|| nsh_base::theme().destructive)
                    },
                ))
                .child(when(
                    move || error().is_none(),
                    move || {
                        auto_text(shown)
                            .flex_shrink_1()
                            .ms(auto())
                            .text_base()
                            .font_weight(FontWeight::BOLD)
                    },
                ))
        },
    )
}
