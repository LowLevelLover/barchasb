//! One choice out of a few, as buttons side by side.

use std::rc::Rc;

use nsh_base::{theme, toggle_group};
use nsh_core::prelude::*;

use super::input::small_title;
use super::theme::{RADIUS_LG, RADIUS_MD, focus_ring};
use super::{Icon, direction, focus_by_press, icon, tooltip};
use crate::fields::leave_if_typing;
use crate::motion::{snappy, springy};
use crate::state::state;

/// One button of a choice.
pub struct Opt<T> {
    value: T,
    name: SharedString,
    icon: Option<Icon>,
    hint: Option<SharedString>,
    bold: bool,
}

impl<T> Opt<T> {
    /// A button with a word.
    pub fn word(value: T, name: impl Into<SharedString>) -> Self {
        Self {
            value,
            name: name.into(),
            icon: None,
            hint: None,
            bold: false,
        }
    }

    /// A button with an icon. The name is its tooltip.
    pub fn icon(value: T, icon: Icon, name: impl Into<SharedString>) -> Self {
        Self {
            icon: Some(icon),
            ..Self::word(value, name)
        }
    }

    /// The tooltip of a button with a word.
    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    pub fn bold(mut self) -> Self {
        self.bold = true;
        self
    }
}

/// The buttons side by side, with an optional small title above them. A second
/// press on the chosen button changes nothing.
pub fn choice<T: Clone + PartialEq + 'static>(
    label: Option<&'static str>,
    options: Vec<Opt<T>>,
    value: impl Fn() -> T + 'static,
    on_change: impl Fn(T) + 'static,
) -> impl IntoElement {
    let value: Rc<dyn Fn() -> T> = Rc::new(value);
    let on_change: Rc<dyn Fn(T)> = Rc::new(on_change);
    // Where each button is, so that the mark can slide to the chosen one.
    let places = signal(vec![None::<(f32, f32)>; options.len()]);
    let values: Vec<T> = options.iter().map(|option| option.value.clone()).collect();
    let chosen = {
        let value = value.clone();
        computed(move || {
            let value = value();
            let index = values.iter().position(|one| *one == value)?;
            places.with(|places| places[index])
        })
    };
    let right_to_left = direction() == LayoutDirection::Rtl;
    let buttons = options.into_iter().enumerate().map(move |(index, option)| {
        let button = one_button(option, value.clone(), on_change.clone());
        let line = (index > 0).then(|| view().w(px(1.0)).bg(|| theme().input));
        // The line and the button, measured together.
        view()
            .flex_row()
            .on_layout(move |bounds: &Bounds<Points>| {
                let line = if index > 0 { 1.0 } else { 0.0 };
                // In the right-to-left window, the line is on the right of the button.
                let before = if right_to_left { 0.0 } else { line };
                let place = Some((bounds.origin.x.0 + before, bounds.size.width.0 - line));
                places.update(|places| places[index] = place);
            })
            .child(line)
            .child(button)
    });
    // The group moves the focus with the arrows.
    let group = toggle_group()
        .self_start()
        .flex_row()
        .rounded(px(RADIUS_LG))
        .border_1()
        .border_color(|| theme().input)
        .child(mark(chosen))
        .children(buttons)
        .when_some(label, |group, label| group.accessibility_label(label));
    view()
        .gap(px(6.0))
        .child(label.map(small_title))
        .child(group)
}

/// The button of one option, with its tooltip.
fn one_button<T: Clone + PartialEq + 'static>(
    option: Opt<T>,
    value: Rc<dyn Fn() -> T>,
    on_change: Rc<dyn Fn(T)>,
) -> AnyElement {
    let state = state();
    let own = option.value.clone();
    let pressed = own.clone();
    let at = element_ref();
    let button = focus_ring(nsh_base::toggle())
        .element_ref(&at)
        .pressed(move || value() == pressed)
        .on_change(move |next: &bool| {
            if *next {
                leave_if_typing(state);
                on_change(own.clone());
            }
        })
        .on_mouse_up(focus_by_press(state, at))
        .accessibility_label(option.name.clone())
        .flex_row()
        .items_center()
        .justify_center()
        .h(px(30.0))
        .min_w(px(31.0))
        .px_2()
        .rounded(px(RADIUS_MD))
        .text_sm()
        .when(option.bold, |button| button.font_weight(FontWeight::BOLD))
        .whitespace_nowrap()
        .hover(|s| s.bg(|| theme().muted.opacity(0.6)))
        // The chosen button shows the mark under it, also under the pointer.
        .pressed_style(|s| s.bg(AdaptiveColor::TRANSPARENT));
    match option.icon {
        Some(what) => tooltip(button.child(icon(what)), option.name).into_element(),
        None => {
            let button = button.child(text(option.name));
            match option.hint {
                Some(hint) => tooltip(button, hint).into_element(),
                None => button.into_element(),
            }
        }
    }
}

/// The grey mark under the chosen button: where it starts and how wide it is.
fn mark(chosen: Memo<Option<(f32, f32)>>) -> impl IntoElement {
    when(
        move || chosen.get().is_some(),
        move || {
            springy(view(), snappy())
                .absolute()
                .top(px(2.0))
                .bottom(px(2.0))
                // 2 points inside the button. `x` counts from the outer edge of
                // the group, `left` from inside its border of 1 point.
                .left(move || px(chosen.get().map_or(0.0, |(x, _)| x + 1.0)))
                .w(move || px(chosen.get().map_or(0.0, |(_, width)| width - 4.0)))
                .rounded(px(RADIUS_MD))
                .bg(|| theme().foreground.opacity(0.1))
                .pointer_events(PointerEvents::None)
        },
    )
}
