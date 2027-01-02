//! The rows of the list. Only the ones in view exist, so that a list of many
//! thousand products scrolls well. A click into a cell changes its value.
//!
//! A row and its cells are made once. As the list scrolls they show other rows,
//! so they keep no state and read the number of their row when they need it:
//! the cell that is changed is one signal of the table.

use std::sync::Arc;

use nsh_core::PointerEvents;
use nsh_core::element::input;
use nsh_core::keyboard::KeyCapture;
use nsh_core::keymap::Keystroke;
use nsh_core::prelude::*;
use nsh_core::text_edit::pasted;

use crate::fields::leave_if_typing;
use crate::files::ColumnAsked;
use crate::leave_field;
use crate::list::Colour;
use crate::state::{State, state};
use crate::texts::texts;
use crate::ui::{Icon, auto_text, checkbox, icon, scroll_area, start_aligned, theme, tooltip};

/// The height of the header and of each row.
const ROW_HEIGHT: f32 = 32.0;
/// Rows that are still edited when they are this far above or below the view.
const EXTRA_ROWS: usize = 5;
/// The columns are as wide as the longest of the first values, within these
/// numbers of characters.
const LOOK_AT_ROWS: usize = 200;
const NARROWEST: usize = 6;
const WIDEST: usize = 40;
/// The width of the digit "0" in Dastkhat at 14 px.
const CHARACTER: f32 = 7.31;
/// The column with the row numbers and the ticks.
const NUMBERS: f32 = 72.0;

#[derive(Debug, Clone, PartialEq)]
struct Column {
    name: String,
    /// Where it is in the file. Not set for a calculated column.
    file: Option<usize>,
    /// Where it is in the values.
    value: usize,
}

/// The cell that is being changed: the row, and the column of the file.
type Editing = Signal<Option<(usize, usize)>>;

/// The rows shown in the table, or `None` when no search filter is active.
type Shown = Memo<Option<Arc<Vec<usize>>>>;

fn row_at(shown: &Option<Arc<Vec<usize>>>, at: usize) -> Option<usize> {
    match shown {
        Some(rows) => rows.get(at).copied(),
        None => Some(at),
    }
}

fn pos_of(shown: &Option<Arc<Vec<usize>>>, row: usize) -> Option<usize> {
    match shown {
        Some(rows) => rows.binary_search(&row).ok(),
        None => Some(row),
    }
}

#[component]
pub fn Table() -> impl IntoElement {
    let state = state();
    let editing: Editing = signal(None);
    // How far the table is scrolled. It is kept over the rows below: for other
    // columns they are made anew, but the list stays where it was.
    let scrolled = stored(0.0);
    // The columns of the file, then the calculated ones. `today` is only shown
    // without a list, where there is nothing else to see.
    let columns = computed(move || {
        let names = state.list.value_names();
        let has_list = state.list.has_list();
        state.editor.table.with(|table| {
            let today_is_extra = has_list && !table.names.iter().any(|name| name == "today");
            names
                .into_iter()
                .enumerate()
                .filter(|(_, name)| !(today_is_extra && name == "today"))
                .map(|(value, name)| Column {
                    file: table.names.iter().position(|one| *one == name),
                    name,
                    value,
                })
                .collect::<Vec<_>>()
        })
    });

    view()
        .flex_1()
        .min_h(px(0.0))
        .min_w(px(0.0))
        .child(dynamic(move || {
            let columns = columns.get();
            // Worked out anew only for other columns, so that typing moves
            // nothing.
            untracked(|| rows(state, editing, scrolled, columns))
        }))
}

/// The header and the rows, for these columns.
fn rows(
    state: State,
    editing: Editing,
    scrolled: Stored<f32>,
    columns: Vec<Column>,
) -> impl IntoElement {
    let widths: Vec<usize> = columns
        .iter()
        .map(|column| width_of(state, column))
        .collect();
    let narrowest = NUMBERS + widths.iter().map(|&width| least_width(width)).sum::<f32>();
    let columns: Vec<(Column, usize)> = columns.into_iter().zip(widths).collect();

    let shown: Shown = computed(move || {
        let rows = state.list.matching_rows.get()?;
        let Some((edited, _)) = editing.get() else {
            return Some(rows);
        };
        // Keep the row that is being typed in, even if its new value no longer matches.
        match rows.binary_search(&edited) {
            Ok(_) => Some(rows),
            Err(at) if edited < state.editor.table.with(|table| table.rows.len()) => {
                let mut rows = (*rows).clone();
                rows.insert(at, edited);
                Some(Arc::new(rows))
            }
            Err(_) => Some(rows),
        }
    });

    let list_ref = element_ref();
    let height = stored(0.0);
    let keep_in_view = move || {
        let current = state.list.current();
        untracked(|| {
            let view = height.get();
            let now = scrolled.get();
            if view == 0.0 {
                return;
            }
            let Some(pos) = shown.with(|rows| pos_of(rows, current)) else {
                return;
            };
            let top = pos as f32 * ROW_HEIGHT;
            let wanted = if top < now {
                top
            } else if top + ROW_HEIGHT > now + view {
                top + ROW_HEIGHT - view
            } else {
                return;
            };
            // A far way is not worth seeing. A field that is typed in is in view
            // at once.
            let jump =
                reduce_motion() || editing.get_untracked().is_some() || (wanted - now).abs() > view;
            list_ref.scroll_to_offset(px(wanted), !jump);
        });
    };
    // The row on the label stays in view, for example when the pager moves on.
    effect(keep_in_view);
    // A new search starts from the top; clearing it brings the row on the label
    // back into view.
    let last_search = stored(state.list.search.get_untracked());
    effect(move || {
        let query = state.list.search.get();
        if last_search.replace(query.clone()) != query {
            untracked(|| {
                if query.trim().is_empty() {
                    keep_in_view();
                } else {
                    list_ref.scroll_to_offset(px(0.0), false);
                }
            });
        }
    });

    let header = header(state, &columns);
    let count = computed(move || match shown.get() {
        Some(rows) => rows.len(),
        None => state.editor.table.with(|table| table.rows.len()),
    });
    let no_matches =
        computed(move || shown.with(|rows| rows.as_ref().is_some_and(|r| r.is_empty())));
    let body = list(count, move |at| row(state, editing, shown, &columns, at))
        .estimated_item_size(px(ROW_HEIGHT))
        // A wheel notch moves four rows. Without this it is a part of the
        // list's height, hardly one row in the small list.
        .wheel_line_height(px(4.0 * ROW_HEIGHT))
        .flex_1()
        .element_ref(&list_ref)
        .on_layout(move |bounds: &Bounds<Points>| {
            let first = height.replace(bounds.size.height.0) == 0.0;
            if first {
                keep_in_view();
            }
        })
        .on_scroll(move |event: &ScrollEvent| {
            scrolled.replace(event.offset.y.0);
            // The field must not vanish while it is being typed in.
            let first = (event.offset.y.0 / ROW_HEIGHT) as usize;
            let end = ((event.offset.y.0 + height.get()) / ROW_HEIGHT).ceil() as usize;
            if let Some((row, _)) = editing.get_untracked()
                && shown
                    .with_untracked(|rows| pos_of(rows, row))
                    .is_none_or(|pos| pos + EXTRA_ROWS < first || pos >= end + EXTRA_ROWS)
            {
                leave_field(state);
            }
        });

    view()
        .relative()
        .flex_1()
        .min_h(px(0.0))
        .min_w(px(0.0))
        .child(
            // A wide list scrolls sideways and never makes the window wider.
            scroll_area().horizontal().flex_1().min_w(px(0.0)).child(
                view()
                    .flex_1()
                    .min_w(px(narrowest))
                    .text_sm()
                    .child(header)
                    .child(body),
            ),
        )
        .child(when(no_matches, move || {
            view()
                .absolute()
                .top(px(ROW_HEIGHT))
                .bottom_0()
                .left_0()
                .right_0()
                .items_center()
                .justify_center()
                .pointer_events(PointerEvents::None)
                .child(
                    text(texts().list.no_matches)
                        .text_sm()
                        .text_color(|| nsh_base::theme().muted_foreground),
                )
        }))
}

/// How many characters wide a column is.
fn width_of(state: State, column: &Column) -> usize {
    let rows = state.editor.table.with_untracked(|table| table.rows.len());
    let longest = (0..rows.min(LOOK_AT_ROWS))
        .map(|row| shown_in(state, column, row).chars().count())
        .max()
        .unwrap_or(0);
    let name = column.name.chars().count() + 3;
    longest.max(name).clamp(NARROWEST, WIDEST)
}

/// The least width of a column of `width` characters, with its padding.
fn least_width(width: usize) -> f32 {
    width as f32 * CHARACTER + 16.0
}

/// One column of the header or of a row. A wider one grows by more.
fn column_box(width: usize) -> View {
    view()
        .w(px(0.0))
        .flex_grow(width as f32)
        .min_w(px(least_width(width)))
        .border_e(px(1.0))
        .border_color(|| nsh_base::theme().border)
}

/// What a cell shows: what the list holds, or what the formula makes.
fn shown_in(state: State, column: &Column, row: usize) -> String {
    let text = match column.file {
        Some(file) => state
            .editor
            .table
            .with(|table| table.rows.get(row)?.get(file).cloned()),
        None => state.list.values.with(|values| {
            let cell = values.as_ref()?.rows.get(row)?.get(column.value)?;
            Some(cell.shown.clone())
        }),
    };
    text.unwrap_or_default()
}

fn header(state: State, columns: &[(Column, usize)]) -> View {
    view()
        .flex_row()
        .h(px(ROW_HEIGHT))
        .flex_shrink(0.0)
        .bg(|| nsh_base::theme().muted)
        .border_b_1()
        .border_color(|| nsh_base::theme().border)
        .child(
            view()
                .w(px(NUMBERS))
                .flex_shrink(0.0)
                .items_center()
                .justify_center()
                .border_e(px(1.0))
                .border_color(|| nsh_base::theme().border)
                .child(text(texts().pager.row)),
        )
        .children(columns.iter().map(|(column, width)| {
            let name = column.name.clone();
            let calculated = column.file.is_none();
            let formula = {
                let name = name.clone();
                move || {
                    state.editor.label.with(|label| {
                        label
                            .columns
                            .get(&name)
                            .is_some_and(|column| !column.formula.is_empty())
                    })
                }
            };
            let asked = ColumnAsked {
                name: Some(name.clone()),
            };
            let settings = (texts().list.settings)(&name);
            let button = view()
                .flex_1()
                .flex_row()
                .items_center()
                .gap(px(6.0))
                .px_2()
                .role(AccessibilityRole::Button)
                .label(settings.clone())
                .focus_visible(theme::ring)
                .hover(|s| s.bg(nsh_base::theme().accent))
                .style_when(move || calculated, |s| s.text_color(theme::column()))
                .on_press(move || state.files.column.set(Some(asked.clone())))
                .child(
                    auto_text(move || name.clone())
                        .flex_1()
                        .min_w(px(0.0))
                        .number_of_lines(1),
                )
                .child(when(formula, || {
                    let mark = text("ƒ").italic().font_family("serif");
                    tooltip(mark, texts().list.formula.to_string())
                }))
                .child(
                    icon(Icon::Settings)
                        .size(px(14.0))
                        .text_color(|| nsh_base::theme().muted_foreground),
                );
            column_box(*width).child(tooltip(button, settings))
        }))
}

/// One row on screen. `at` is its place in `shown`, which changes as it scrolls.
fn row(
    state: State,
    editing: Editing,
    shown: Shown,
    columns: &[(Column, usize)],
    at: Position,
) -> View {
    let row = computed(move || shown.with(|rows| row_at(rows, at.index())));
    let current = computed(move || row.get() == Some(state.list.current()));
    view()
        .flex_row()
        .h(px(ROW_HEIGHT))
        .border_b_1()
        .border_color(|| nsh_base::theme().border)
        .style_when(current, |s| s.bg(theme::column_soft()))
        .child(number_cell(state, row))
        .children(
            columns
                .iter()
                .map(|(column, width)| cell(state, editing, shown, column.clone(), *width, row)),
        )
}

/// The number of the row, in the colour of what is wrong with it, and its tick.
fn number_cell(state: State, row: Memo<Option<usize>>) -> impl IntoElement {
    let colour = computed(move || row.get().and_then(|row| state.list.colour(row)));
    let ticked = move || {
        row.get()
            .is_some_and(|row| state.list.ticked.with(|ticked| ticked.contains(&row)))
    };
    let tick = move |on: bool| {
        let Some(row) = row.get_untracked() else {
            return;
        };
        state.list.ticked.update(|ticked| {
            if on {
                ticked.insert(row);
            } else {
                ticked.remove(&row);
            }
        });
    };
    view()
        .w(px(NUMBERS))
        .flex_shrink(0.0)
        .flex_row()
        .items_center()
        .gap_2()
        .ps_3()
        .border_e(px(1.0))
        .border_color(|| nsh_base::theme().border)
        .map(theme::tabular_digits)
        .style_with(move |s| match colour.get() {
            Some(Colour::Red) => s.bg(theme::bad()).text_color(theme::bad_foreground()),
            Some(Colour::Yellow) => s.bg(theme::warn()).text_color(theme::warn_foreground()),
            None => s.text_color(nsh_base::theme().muted_foreground),
        })
        // With a list, the tick is the one stop of Tab in this cell. A cell that
        // is no stop takes no focus, so the press leaves a typed field itself.
        .focusable(move || !state.list.has_list())
        .on_press(move || {
            leave_if_typing(state);
            if let Some(row) = row.get_untracked() {
                state.list.set_current(row);
            }
        })
        .child(when(
            move || state.list.has_list(),
            move || {
                checkbox(ticked, tick).accessibility_label(move || {
                    SharedString::from(
                        row.get()
                            .map_or_else(String::new, |row| (texts().list.tick)(row + 1)),
                    )
                })
            },
        ))
        .child(text(move || {
            row.get()
                .map_or_else(String::new, |row| (texts().number)(&(row + 1)))
        }))
}

fn cell(
    state: State,
    editing: Editing,
    shown: Shown,
    column: Column,
    width: usize,
    row: Memo<Option<usize>>,
) -> impl IntoElement {
    let error = computed({
        let name = column.name.clone();
        move || row.get().and_then(|row| state.list.cell_error(row, &name))
    });
    let file = column.file;
    let calculated = file.is_none();
    // The row whose field is in this cell, if one is.
    let edited_row = computed(move || {
        let row = row.get()?;
        file.is_some_and(|file| editing.get() == Some((row, file)))
            .then_some(row)
    });
    let label = {
        let name = column.name.clone();
        move || {
            SharedString::from(
                row.get()
                    .map_or_else(String::new, |row| (texts().list.cell)(&name, row + 1)),
            )
        }
    };
    let text_shown = move || {
        row.get()
            .map_or_else(String::new, |row| shown_in(state, &column, row))
    };

    let content = move || {
        view()
            .flex_1()
            .flex_row()
            .items_center()
            .px_2()
            .on_press(move || {
                let Some(row) = row.get_untracked() else {
                    return;
                };
                match file {
                    Some(file) => edit(state, editing, row, file),
                    None => state.list.set_current(row),
                }
            })
            .child(
                auto_text(text_shown.clone())
                    .flex_1()
                    .min_w(px(0.0))
                    .number_of_lines(1),
            )
    };

    column_box(width)
        .relative()
        .label(label.clone())
        .style_with(move |s| {
            if error.with(Option::is_some) {
                s.bg(theme::bad()).text_color(theme::bad_foreground())
            } else if calculated {
                s.text_color(theme::column())
            } else {
                s
            }
        })
        // Only a wrong value has a tooltip, which says what is wrong.
        .child(dynamic(move || match error.get() {
            Some(message) => tooltip(content(), message).into_element(),
            None => content().into_element(),
        }))
        // Made anew for each row: what is typed belongs to one row.
        .child(dynamic(move || {
            edited_row.get().map(|row| {
                let file = file.expect("only a column of the file is edited");
                field(state, editing, shown, row, file, label.clone())
            })
        }))
}

/// Puts the cursor into a cell.
fn edit(state: State, editing: Editing, row: usize, column: usize) {
    // The field of the cell before ends its undo step as it goes away.
    state.list.set_current(row);
    // What is typed while the list is read again or saved would be lost.
    if state.files.busy.get_untracked() {
        return;
    }
    editing.set(Some((row, column)));
}

/// The field over the cell that is changed. Enter goes down, Tab goes to the
/// side, Escape takes the old value back.
fn field(
    state: State,
    editing: Editing,
    shown: Shown,
    row: usize,
    column: usize,
    label: impl IntoReactive<SharedString>,
) -> impl IntoElement {
    let fields = state.fields;
    let ticket = stored(0);
    let value = move || {
        state.editor.table.with(|table| {
            table
                .rows
                .get(row)
                .and_then(|cells| cells.get(column))
                .cloned()
                .unwrap_or_default()
        })
    };
    // The value before the typing, for Escape.
    let before = stored(untracked(value));
    let next_row = move || {
        let total = state.editor.table.with_untracked(|table| table.rows.len());
        let next = shown.with_untracked(|rows| {
            let pos = pos_of(rows, row)?;
            let count = rows.as_ref().map_or(total, |rows| rows.len());
            (pos + 1 < count).then(|| row_at(rows, pos + 1)).flatten()
        });
        if let Some(next) = next {
            edit(state, editing, next, column);
        } else {
            leave_field(state);
        }
    };
    // Where Tab goes, once this cell has reported all that was typed in it.
    let go_to = stored(None);
    // NSH reports the last letters when the field itself loses the focus, which can
    // be after the next field has it. So the field goes away only then.
    let close = move || {
        fields.blurred(ticket.get());
        if editing.get_untracked() == Some((row, column)) {
            let next = go_to.get();
            editing.set(None);
            if let Some((row, column)) = next {
                edit(state, editing, row, column);
            }
        }
    };
    // Cells of all shown rows in one line; calculated cells are not among them.
    let side = move |back: bool| {
        let (total, cells) = state
            .editor
            .table
            .with_untracked(|table| (table.rows.len(), table.names.len()));
        let next = shown.with_untracked(|rows| {
            let pos = pos_of(rows, row)?;
            let count = rows.as_ref().map_or(total, |rows| rows.len());
            let here = pos * cells + column;
            let next = if back { here.checked_sub(1)? } else { here + 1 };
            (next < count * cells)
                .then(|| row_at(rows, next / cells).map(|row| (row, next % cells)))
                .flatten()
        });
        go_to.replace(next);
        leave_field(state);
    };

    let tab = |key: &str| Keystroke::parse(key, os()).expect("a key that NSH knows");
    let place = element_ref();
    let input = input()
        .value(value)
        .auto_focus(true)
        .select_text_on_focus(true)
        .submit_behavior(SubmitBehavior::Submit)
        .label(label)
        .on_focus(move || {
            fields.enter(move || state.editor.end());
            ticket.replace(fields.ticket());
            // One stay in a cell is one undo step. It begins after `enter`, which
            // may only now leave the field before and end that field's step.
            state.editor.begin();
            // In a wide list the focus alone brings only an edge of a new field
            // into view. Up and down the list sees to it itself.
            let options = RevealOptions::default()
                .vertical(ScrollAlignment::Nearest)
                .animated(false);
            place.reveal(options);
        })
        // A pasted line break or tab must not get into the file of the list.
        .on_change(move |text: &str| {
            let value = pasted(text, false).replace('\t', " ");
            state.list.set_cell(row, column, value);
        })
        .on_blur(close)
        .on_submit(move |_: &str| next_row())
        .on_key_press(move |key: &str| {
            if key == "Escape" {
                state.list.set_cell(row, column, before.get());
                // Gone at once: letters that are still to come must not undo this.
                editing.set(None);
                leave_field(state);
            }
        })
        .flex_1()
        .w_full()
        .px_2()
        .text_sm()
        .bg(|| nsh_base::theme().background)
        .text_color(|| nsh_base::theme().foreground)
        .outline(px(2.0))
        .outline_offset(px(-2.0))
        .outline_color(theme::selection);
    // A field that goes away with the cursor in it is left as well.
    cleanup(close);

    view()
        .absolute()
        .inset_0()
        .element_ref(&place)
        .capture_keys(KeyCapture::keys([tab("tab"), tab("shift+tab")]))
        .on_key_down(move |event: &KeyEvent| {
            if event.key == "Tab" {
                side(event.modifiers.shift);
            }
        })
        .child(start_aligned(input, value))
}
