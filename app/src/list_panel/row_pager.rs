//! Under the label: which row is on it, and the rows to look at.

use nsh_core::PointerEvents;
use nsh_core::prelude::*;

use super::comes_and_goes;
use crate::list::{Colour, List};
use crate::motion::come_up;
use crate::state::state;
use crate::texts::texts;
use crate::ui::{Icon, icon_button, theme, tooltip};

/// How far below its place the pager comes from.
const WAY: f32 = 48.0;

/// Put it over the canvas and leave it there: it shows itself for a list with
/// rows.
#[component]
pub fn RowPager() -> impl IntoElement {
    let list = state().list;
    let shown = move || {
        list.has_list()
            && list.values.with(|values| {
                values
                    .as_ref()
                    .is_some_and(|values| !values.rows.is_empty())
            })
    };
    comes_and_goes(
        shown,
        || WAY,
        move |y| {
            let faded = y.interpolate(&[0.0, WAY], &[1.0, 0.0]);
            pager(list).bind_translate_y(&y).bind_opacity(&faded)
        },
    )
}

fn pager(list: List) -> View {
    let words = &texts().pager;
    let count = computed(move || list.row_count());
    let any_colour = move || !list.red.with(Vec::is_empty) || !list.yellow.with(Vec::is_empty);

    let pill = view()
        // The label is never mirrored, and neither is the way through the rows.
        .direction(LayoutDirection::Ltr)
        .flex_row()
        .items_center()
        .gap_1()
        .p_1()
        .text_sm()
        .rounded_full()
        .border_1()
        .border_color(|| nsh_base::theme().border)
        .bg(|| nsh_base::theme().popover)
        .shadow_md()
        .child(
            icon_button(Icon::ChevronLeft, words.previous)
                .small()
                .round()
                .disabled(move || list.current() == 0)
                .on_press(move || list.set_current(list.current().saturating_sub(1))),
        )
        .child(
            view()
                .direction(texts().direction)
                .flex_row()
                .gap_1()
                .px_1()
                .map(theme::tabular_digits)
                .child(text(words.row))
                .child(
                    text(move || (texts().number)(&(list.current() + 1)))
                        .font_weight(FontWeight::BOLD),
                )
                .child(text(words.of))
                .child(text(move || (texts().number)(&count.get()))),
        )
        .child(
            icon_button(Icon::ChevronRight, words.next)
                .small()
                .round()
                .disabled(move || list.current() + 1 >= count.get())
                .on_press(move || list.set_current(list.current() + 1)),
        )
        .child(when(any_colour, move || {
            view()
                .flex_row()
                .items_center()
                .gap_1()
                .child(
                    view()
                        .w(px(1.0))
                        .h_4()
                        .mx_1()
                        .bg(|| nsh_base::theme().border),
                )
                .child(colour_button(list, Colour::Yellow))
                .child(colour_button(list, Colour::Red))
        }));

    view()
        .test_id("pager")
        .absolute()
        .left_0()
        .right_0()
        .bottom(px(12.0))
        .flex_row()
        .justify_center()
        // The canvas beside the pager is still clicked.
        .pointer_events(PointerEvents::BoxNone)
        .child(pill)
}

/// How many rows have this colour. A press shows the next one of them.
fn colour_button(list: List, colour: Colour) -> impl IntoElement {
    let rows = match colour {
        Colour::Red => list.red,
        Colour::Yellow => list.yellow,
    };
    let count = computed(move || rows.with(Vec::len));
    let name = move || {
        let words = &texts().pager;
        match colour {
            Colour::Red => (words.red)(count.get()),
            Colour::Yellow => (words.yellow)(count.get()),
        }
    };
    when(
        move || count.get() > 0,
        move || {
            let button = view()
                .min_w(px(28.0))
                .items_center()
                .rounded_md()
                .px(px(6.0))
                .py(px(2.0))
                .font_weight(FontWeight::BOLD)
                .map(theme::tabular_digits)
                .role(AccessibilityRole::Button)
                .label(name)
                .focus_visible(theme::ring)
                .active(|s| s.scale(0.95))
                .style_with(move |s| match colour {
                    Colour::Red => s.bg(theme::bad()).text_color(theme::bad_foreground()),
                    Colour::Yellow => s.bg(theme::warn()).text_color(theme::warn_foreground()),
                })
                .on_press(move || list.go_to_next(colour))
                .child(text(move || (texts().number)(&count.get())));
            come_up(tooltip(button, name), 0.5)
        },
    )
}
