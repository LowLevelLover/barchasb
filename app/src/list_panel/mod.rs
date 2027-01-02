//! The list under the label, or over the whole page: its file, what can be done
//! with it, and its rows.

mod column_dialog;
mod insert_columns;
mod row_pager;
mod table;

use std::path::Path;

use nsh_core::element::{AnimatedValue, TouchClaim, input};
use nsh_core::prelude::*;
use nsh_core::text_edit::pasted;

pub use column_dialog::column_dialog;
pub use insert_columns::insert_columns;
pub use row_pager::row_pager;

use crate::files::{self, ColumnAsked};
use crate::leave_field;
use crate::list::{self, LABEL_SPACE, SMALLEST};
use crate::motion::{smooth, still};
use crate::state::{State, state};
use crate::texts::texts;
use crate::ui::{
    Icon, Select, Variant, auto_text, button, icon, icon_button, narrow, select, start_aligned,
    theme, tooltip,
};

/// The height of the bar at the top of the window.
pub const TOP_BAR: f32 = 48.0;

/// Put it over the middle of the window and leave it there: it shows itself when
/// the list is opened.
#[component]
pub fn ListPanel() -> impl IntoElement {
    let state = state();
    let open = state.list.open;
    let full = state.list.full;
    let height = move || untracked(|| state.list.shown_height());
    // How far the list goes from under the label to the whole page.
    let to_full = move || window().height.0 - TOP_BAR - height();
    // From under the window it comes, and there it goes.
    let way = move || {
        if full.get_untracked() {
            window().height.0 - TOP_BAR
        } else {
            height()
        }
    };

    comes_and_goes(
        move || open.get(),
        way,
        move |y| {
            // From under the label to the whole page, and back, the list slides.
            let was_full = stored(full.get_untracked());
            effect(move || {
                let full = full.get();
                if was_full.replace(full) != full && !still() {
                    untracked(|| y.set(if full { to_full() } else { -to_full() }));
                    y.spring(0.0, smooth());
                }
            });
            view()
                .test_id("list")
                .flex_col()
                .min_h(px(0.0))
                .min_w(px(0.0))
                .bg(|| nsh_base::theme().background)
                .border_t_1()
                .border_color(|| nsh_base::theme().border)
                .style_with(move |style| {
                    if full.get() {
                        style.absolute().inset_0().z_index(20)
                    } else {
                        // Over the middle of the window, which leaves room for it.
                        style
                            .absolute()
                            .left_0()
                            .right_0()
                            .bottom_0()
                            .h(px(state.list.shown_height()))
                    }
                })
                .bind_translate_y(&y)
                .child(header(state))
                .child(table::table())
                // What is seen under the list while it slides down from the top.
                .child(
                    view()
                        .absolute()
                        .top(relative(1.0))
                        .left_0()
                        .right_0()
                        .h(move || px(window().height.0))
                        .bg(|| nsh_base::theme().background),
                )
                // Last, so that it lies over the header.
                .child(when(move || !full.get(), move || edge(state)))
        },
    )
}

/// Keeps `content` in the view while it goes. It comes from `way` points lower
/// and goes back there; `content` binds the offset.
fn comes_and_goes<E: IntoElement + 'static>(
    shown: impl Fn() -> bool + 'static,
    way: impl Fn() -> f32 + 'static,
    content: impl Fn(AnimatedValue) -> E + 'static,
) -> impl IntoElement {
    let present = signal(untracked(&shown));
    let y = animated_value(0.0);
    effect(move || {
        let shown = shown();
        untracked(|| {
            if shown {
                if !present.get() {
                    y.set(if still() { 0.0 } else { way() });
                    present.set(true);
                }
                y.spring(0.0, smooth());
            } else if present.get() {
                if still() {
                    present.set(false);
                    return;
                }
                let gone = y.spring(way(), smooth());
                // Not if it was opened again before it was gone.
                spawn(async move {
                    if gone.await {
                        present.set(false);
                    }
                });
            }
        });
    });
    when(move || present.get(), move || content(y))
}

/// The top edge of the list, which is dragged to make it higher or lower.
fn edge(state: State) -> impl IntoElement {
    let height = state.list.height;
    // The height when the edge was taken.
    let taken = stored(0.0);
    view()
        .absolute()
        .left_0()
        .right_0()
        .top(px(-4.0))
        .h(px(8.0))
        .cursor(Cursor::RowResize)
        .hover(|s| s.bg(theme::selection().opacity(0.4)))
        .active(|s| s.bg(theme::selection().opacity(0.4)))
        .label(texts().list.height)
        .claim_touches(TouchClaim::on_start())
        .keep_touches(true)
        .on_responder_grant(move |_: &ResponderEvent| {
            taken.replace(untracked(|| state.list.shown_height()));
        })
        .on_responder_move(move |event: &ResponderEvent| {
            let wanted = taken.get() - event.gesture.delta.y.0;
            let most = window().height.0 - LABEL_SPACE;
            height.set(wanted.min(most).max(SMALLEST));
        })
}

fn header(state: State) -> impl IntoElement {
    view()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap_2()
        .px_3()
        .py_2()
        .border_b_1()
        .border_color(|| nsh_base::theme().border)
        .child(file_line(state))
        .child(sheet_choice(state))
        .child(search_field(state))
        .child(buttons(state))
}

/// The name of the file, the number of rows and whether there are changes.
fn file_line(state: State) -> impl IntoElement {
    let muted = || nsh_base::theme().muted_foreground;
    let file = computed(move || {
        state
            .editor
            .label
            .with(|label| label.list.as_ref().map(|list| list.file.clone()))
    });
    let row_count = computed(move || state.editor.table.with(|table| table.rows.len()));
    let rows_text = move || {
        let total = row_count.get();
        match state.list.matching_rows.get() {
            None => (texts().list.rows)(total),
            Some(rows) => (texts().list.matching_rows)(rows.len(), total),
        }
    };
    // Each level shrinks, so that a long name is cut off.
    view()
        .flex_row()
        .flex_shrink_1()
        .min_w(px(0.0))
        .items_baseline()
        .gap_2()
        .text_sm()
        .child(when(
            move || file.with(Option::is_some),
            move || {
                let path = file.get_untracked().unwrap_or_default();
                let name = move || {
                    let path = file.get().unwrap_or_default();
                    let name = Path::new(&path).file_name().unwrap_or_default();
                    name.to_string_lossy().into_owned()
                };
                let name = auto_text(name)
                    .truncate()
                    .flex_shrink_1()
                    .font_weight(FontWeight::BOLD);
                view()
                    .flex_row()
                    .flex_shrink_1()
                    .min_w(px(0.0))
                    .items_baseline()
                    .gap_2()
                    .child(tooltip(name, path))
                    .child(text(rows_text).number_of_lines(1).text_color(muted))
                    .child(when(
                        move || state.editor.list_unsaved(),
                        move || {
                            text(format!("● {}", texts().list.not_saved))
                                .number_of_lines(1)
                                .text_color(muted)
                        },
                    ))
            },
        ))
        .child(when(
            move || file.with(Option::is_none),
            move || text(texts().list.no_list).text_color(muted),
        ))
}

/// Which sheet of an Excel file is shown.
fn sheet_choice(state: State) -> impl IntoElement {
    dynamic(move || {
        let sheets = state.editor.sheets.get();
        if sheets.len() < 2 {
            return view();
        }
        let first = sheets[0].clone();
        let shown = move || {
            let chosen = state
                .editor
                .label
                .with(|label| label.list.as_ref().and_then(|list| list.sheet.clone()));
            chosen.unwrap_or_else(|| first.clone())
        };
        let choices = sheets
            .iter()
            .map(|name| (name.clone(), SharedString::from(name.clone())))
            .collect();
        select(Select {
            name: texts().list.sheet,
            title: false,
            value: shown,
            groups: vec![(None, choices)],
            disabled: move || state.files.busy.get(),
            on_change: move |name: String| files::choose_sheet(state, name),
        })
    })
}

/// The label has a list, but it could not be read.
fn list_missing(state: State) -> bool {
    state.list.has_list() && state.editor.table.with(|table| table.names.is_empty())
}

/// Filters the rows shown in the table. Enter steps through the matching rows,
/// Escape clears the search and leaves the field.
fn search_field(state: State) -> impl IntoElement {
    let has_list = computed(move || state.list.has_list());
    when(has_list, move || {
        let words = &texts().list;
        let search = state.list.search;
        let fields = state.fields;
        let missing = move || list_missing(state);
        let ticket = stored(0);
        let laid_out = stored(false);
        let input_ref = element_ref();
        let focus_now = move || {
            state.list.focus_search.set(false);
            if missing() {
                return;
            }
            input_ref.focus();
            input_ref.set_selection(0, u32::MAX);
        };
        effect(move || {
            if state.list.focus_search.get() && laid_out.get() {
                untracked(focus_now);
            }
        });
        let hint = words.search_hint;
        let field = input()
            .role(AccessibilityRole::Textbox)
            .label(words.search)
            .placeholder(hint)
            .value(move || search.get())
            .disabled(missing)
            .element_ref(&input_ref)
            .on_layout(move |_: &Bounds<Points>| {
                laid_out.replace(true);
                if state.list.focus_search.get_untracked() {
                    focus_now();
                }
            })
            .on_change(move |text: &str| search.set(pasted(text, false)))
            .on_focus(move || {
                fields.enter(|| {});
                ticket.replace(fields.ticket());
            })
            .on_blur(move || fields.blurred(ticket.with(|t| *t)))
            .submit_behavior(SubmitBehavior::Submit)
            .on_submit(move |_: &str| state.list.go_to_next_match())
            .on_key_press(move |key: &str| {
                if key == "Escape" {
                    search.set(String::new());
                    leave_field(state);
                }
            })
            .flex_1()
            .min_w(px(0.0))
            .h(px(22.0))
            .text_sm()
            .placeholder_color(|| color(nsh_base::theme().muted_foreground))
            .caret_color(|| color(nsh_base::theme().foreground));
        cleanup(move || fields.blurred(ticket.with(|t| *t)));
        let field = start_aligned(field, move || {
            let value = search.get();
            if value.chars().any(char::is_alphabetic) {
                value
            } else {
                hint.to_string()
            }
        });

        view()
            .h_8()
            .w(move || px(if narrow() { 160.0 } else { 200.0 }))
            .flex_row()
            .items_center()
            .gap(px(6.0))
            .ps(px(8.0))
            .pe(px(2.0))
            .rounded(px(theme::RADIUS_LG))
            .border_1()
            .border_color(|| nsh_base::theme().input)
            .dark(|s| s.bg(|| nsh_base::theme().input.opacity(0.3)))
            .focus_within(theme::ring)
            .style_when(missing, |s| s.opacity(0.5))
            .child(
                icon(Icon::Search)
                    .size(px(14.0))
                    .text_color(|| nsh_base::theme().muted_foreground),
            )
            .child(field)
            .child(when(
                move || !search.with(String::is_empty),
                move || {
                    icon_button(Icon::X, words.clear_search)
                        .small()
                        .on_press(move || {
                            search.set(String::new());
                            input_ref.focus();
                        })
                },
            ))
    })
}

fn buttons(state: State) -> impl IntoElement {
    let words = &texts().list;
    let full = state.list.full;
    let busy = move || state.files.busy.get();
    let has_list = computed(move || state.list.has_list());
    let missing = move || list_missing(state);

    // Closer together in a narrow window, so that they stay in one line.
    let gap = || px(if narrow() { 4.0 } else { 8.0 });

    view()
        .flex_row()
        .flex_wrap()
        .flex_shrink_1()
        .justify_end()
        .items_center()
        .gap(gap)
        .ms(auto())
        .child(when(has_list, move || {
            button(Variant::Outline)
                .disabled(move || missing() || busy())
                .on_press(move || {
                    leave_field(state);
                    state.list.add_row();
                })
                .child(icon(Icon::Plus))
                .child(text(words.row))
        }))
        .child(
            button(Variant::Outline)
                .disabled(move || missing() || busy())
                .on_press(move || {
                    leave_field(state);
                    state.files.column.set(Some(ColumnAsked { name: None }));
                })
                .child(icon(Icon::Plus))
                .child(text(words.column)),
        )
        .child(
            when(has_list, move || {
                view()
                    .flex_row()
                    .flex_wrap()
                    .flex_shrink_1()
                    .items_center()
                    .gap(gap)
                    .child(
                        button(Variant::Outline)
                            .disabled(busy)
                            .on_press(move || files::read_list_again(state))
                            .child(text(words.read_again)),
                    )
                    .child(
                        button(Variant::Outline)
                            .disabled(busy)
                            .on_press(move || files::change_list(state))
                            .child(text(words.change)),
                    )
                    .child(
                        icon_button(Icon::Unlink, words.remove)
                            .disabled(busy)
                            .on_press(move || files::remove_list(state)),
                    )
                    .child(
                        button(Variant::Primary)
                            .disabled(move || busy() || !state.editor.list_unsaved())
                            .on_press(move || files::save_list(state))
                            .child(text(words.save)),
                    )
            })
            .otherwise(move || {
                button(Variant::Primary)
                    .disabled(busy)
                    .on_press(move || files::change_list(state))
                    .child(text(words.open))
            }),
        )
        .child(view().w(px(1.0)).h_5().bg(|| nsh_base::theme().border))
        .child(
            icon_button(
                move || match full.get() {
                    true => Icon::Minimize2,
                    false => Icon::Maximize2,
                },
                move || match full.get() {
                    true => words.back,
                    false => words.fill,
                },
            )
            .on_press(move || full.update(|full| *full = !*full)),
        )
        .child(icon_button(Icon::X, words.close).on_press(move || list::toggle(state)))
}
