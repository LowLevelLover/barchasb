//! What is on or off: switches, checkboxes, radio buttons and buttons that stay
//! down.

use std::rc::Rc;

use nsh_base::{checkbox as base_checkbox, radio, switch, theme};
use nsh_core::element::dark;
use nsh_core::prelude::*;

use super::theme::{RADIUS_LG, focus_ring, ring};
use super::{Icon, direction, focus_at_first_layout, focus_by_press, icon, tooltip};
use crate::fields::leave_if_typing;
use crate::motion::{come_up, snappy, springy};
use crate::state::state;

/// A label and a switch at the end of its line.
pub fn switch_row(
    label: impl IntoReactive<SharedString>,
    checked: impl Fn() -> bool + 'static,
    on_change: impl Fn(bool) + 'static,
) -> impl IntoElement {
    // The thumb goes the way the language is read.
    let way = if direction() == LayoutDirection::Rtl {
        -14.0
    } else {
        14.0
    };
    let checked = Rc::new(checked);
    let thumb_checked = checked.clone();
    let label = label.into_reactive();
    let shown = label.clone();
    let state = state();
    focus_ring(switch())
        .checked(move || checked())
        .on_change(move |next: &bool| {
            leave_if_typing(state);
            on_change(*next);
        })
        .accessibility_label(move || label.get())
        .flex_row_reverse()
        .items_center()
        .justify_between()
        .gap_2()
        .rounded(px(RADIUS_LG))
        .track_style(|s| {
            s.w(px(32.0))
                .h(px(18.4))
                .flex_shrink_0()
                .justify_center()
                .rounded_full()
                .bg(|| theme().input)
                .dark(|s| s.bg(|| theme().input.opacity(0.8)))
                .checked(|s| s.bg(|| theme().primary).dark(|s| s.bg(|| theme().primary)))
        })
        .thumb(
            springy(view(), snappy())
                .size_full()
                .rounded_full()
                .bg(|| theme().background)
                .style_with(move |s| {
                    let on = thumb_checked();
                    let s = s.translate_x(px(if on { way } else { 0.0 }));
                    match (dark(), on) {
                        (false, _) => s,
                        (true, false) => s.bg(theme().foreground),
                        (true, true) => s.bg(theme().primary_foreground),
                    }
                }),
        )
        .thumb_style(|s| s.size_4())
        .child(text(move || shown.get()).text_sm())
}

/// The tick pops up when the box is ticked.
fn tick(checked: Rc<dyn Fn() -> bool>) -> impl IntoElement {
    view().child(when(
        move || checked(),
        || {
            come_up(view(), 0.5).child(
                icon(Icon::Check)
                    .size(px(14.0))
                    .text_color(|| theme().primary_foreground),
            )
        },
    ))
}

/// A box without a label.
pub fn checkbox(
    checked: impl Fn() -> bool + 'static,
    on_change: impl Fn(bool) + 'static,
) -> nsh_base::CheckboxElement {
    let checked: Rc<dyn Fn() -> bool> = Rc::new(checked);
    let ticked = checked.clone();
    let state = state();
    base_checkbox()
        // The ring is around the box, not around the words of `check_row`.
        .group()
        .checked(move || checked())
        .on_change(move |next: &bool| {
            leave_if_typing(state);
            on_change(*next);
        })
        // The look of the box itself.
        .indicator_style(|s| {
            s.size_4()
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .rounded(px(4.0))
                .border_1()
                .border_color(|| theme().input)
                .dark(|s| s.bg(|| theme().input.opacity(0.3)))
                .checked(|s| {
                    s.bg(|| theme().primary)
                        .border_color(|| theme().primary)
                        .dark(|s| s.bg(|| theme().primary))
                })
                .group_focus_visible(ring)
        })
        .indicator(tick(ticked))
}

/// A box and its label. A press on the label ticks the box as well.
pub fn check_row(
    label: impl IntoReactive<SharedString>,
    checked: impl Fn() -> bool + 'static,
    on_change: impl Fn(bool) + 'static,
) -> impl IntoElement {
    let label = label.into_reactive();
    let shown = label.clone();
    checkbox(checked, on_change)
        .accessibility_label(move || label.get())
        .flex_row()
        .items_center()
        .gap_2()
        .child(text(move || shown.get()).text_sm())
}

/// A radio button and its label. With `focused` it has the focus when it comes
/// up.
pub fn radio_row(
    label: impl IntoReactive<SharedString>,
    chosen: impl Fn() -> bool + 'static,
    disabled: impl IntoReactive<bool>,
    focused: bool,
    on_choose: impl Fn() + 'static,
) -> impl IntoElement {
    let chosen: Rc<dyn Fn() -> bool> = Rc::new(chosen);
    let circle = radio_circle(chosen.clone());
    let label = label.into_reactive();
    let shown = label.clone();
    let disabled = disabled.into_reactive();
    let state = state();
    let at = element_ref();
    let row = radio()
        // The ring is around the circle, not around the words.
        .group()
        .element_ref(&at)
        .checked(move || chosen())
        .disabled(move || disabled.get())
        .on_change(move |_: &bool| {
            leave_if_typing(state);
            on_choose();
        })
        .on_mouse_up(focus_by_press(state, at))
        .accessibility_label(move || label.get())
        .flex_row()
        .items_center()
        .gap_2()
        .disabled_style(|s| s.opacity(0.5))
        .child(circle)
        .child(text(move || shown.get()).text_sm());
    if focused {
        row.on_layout(focus_at_first_layout(at))
    } else {
        row
    }
}

/// The round sign of a radio button, filled while `chosen`.
fn radio_circle(chosen: Rc<dyn Fn() -> bool>) -> View {
    let filled = chosen.clone();
    view()
        .size_4()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .rounded_full()
        .border_1()
        .border_color(|| theme().input)
        .group_focus_visible(ring)
        .style_with(move |s| {
            if filled() {
                s.bg(theme().primary).border_color(theme().primary)
            } else if dark() {
                // Not as `.dark(..)`: that would win over the filled circle.
                s.bg(theme().input.opacity(0.3))
            } else {
                s
            }
        })
        .child(when(
            move || chosen(),
            || {
                come_up(view(), 0.0)
                    .size(px(6.0))
                    .rounded_full()
                    .bg(|| theme().primary_foreground)
            },
        ))
}

/// A button with an icon that stays down while `pressed`, such as italic.
pub fn toggle(
    what: Icon,
    name: &'static str,
    pressed: impl Fn() -> bool + 'static,
    on_change: impl Fn(bool) + 'static,
) -> impl IntoElement {
    let pressed: Rc<dyn Fn() -> bool> = Rc::new(pressed);
    let said = pressed.clone();
    let state = state();
    let button = focus_ring(springy(nsh_base::toggle(), snappy()))
        .pressed(move || said())
        .on_change(move |next: &bool| {
            leave_if_typing(state);
            on_change(*next);
        })
        .accessibility_label(name)
        .h_8()
        .min_w(px(32.0))
        .px(px(10.0))
        .items_center()
        .justify_center()
        .rounded(px(RADIUS_LG))
        .border_1()
        .border_color(|| theme().input)
        .hover(|s| s.bg(|| theme().muted.opacity(0.6)))
        // It wins over the colour under the pointer.
        .pressed_style(|s| s.bg(|| theme().foreground.opacity(0.1)))
        .child(icon(what));
    tooltip(button, name)
}
