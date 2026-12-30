//! Buttons, with a word or with only an icon.

use std::rc::Rc;

use nsh_base::{ButtonElement, theme};
use nsh_core::prelude::*;
use nsh_core::{AccessibilityState, Checked};

use super::theme::{RADIUS_LG, RADIUS_MD, focus_ring, mix};
use super::{Icon, icon, tooltip};
use crate::motion::{snappy, springy};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Variant {
    Primary,
    Outline,
    Secondary,
    Ghost,
    Destructive,
}

/// A button, 32 points high. Chain `.on_press`, `.disabled` and `.child`.
pub fn button(variant: Variant) -> ButtonElement {
    let button = nsh_base::button()
        .flex_row()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .h_8()
        .px(px(10.0))
        .rounded(px(RADIUS_LG))
        .border_1()
        .border_color(AdaptiveColor::TRANSPARENT)
        .text_sm()
        .whitespace_nowrap()
        .active(|s| s.scale(0.96))
        .disabled_style(|s| s.opacity(0.5));
    look(focus_ring(springy(button, snappy())), variant)
}

/// The colours of a variant.
fn look(element: ButtonElement, variant: Variant) -> ButtonElement {
    match variant {
        Variant::Primary => element
            .bg(|| theme().primary)
            .text_color(|| theme().primary_foreground)
            .hover(|s| s.bg(|| theme().primary.opacity(0.8))),
        Variant::Outline => element
            .bg(|| theme().background)
            .border_color(|| theme().border)
            .text_color(|| theme().foreground)
            .hover(|s| s.bg(|| theme().muted))
            .dark(|s| {
                s.bg(|| theme().input.opacity(0.3))
                    .border_color(|| theme().input)
            })
            .app_class("dark:hover:bg-input/50"),
        Variant::Secondary => element
            .bg(|| theme().secondary)
            .text_color(|| theme().secondary_foreground)
            .hover(|s| s.bg(|| mix(theme().secondary, theme().foreground, 0.05))),
        Variant::Ghost => element
            .text_color(|| theme().foreground)
            .hover(|s| s.bg(|| theme().muted))
            // While its menu is open it stays grey, in the dark also under the pointer.
            .app_class("dark:hover:bg-muted/50 aria-expanded:bg-muted dark:aria-expanded:bg-muted"),
        Variant::Destructive => element
            .bg(|| theme().destructive.opacity(0.1))
            .text_color(|| theme().destructive)
            .hover(|s| s.bg(|| theme().destructive.opacity(0.2)))
            .dark(|s| s.bg(|| theme().destructive.opacity(0.2)))
            .app_class("dark:hover:bg-destructive/30 focus-visible:border-destructive/40 focus-visible:ring-destructive/20 dark:focus-visible:ring-destructive/40"),
    }
}

/// A button with only an icon. Its tooltip says what it does, and its key.
pub fn icon_button(
    icon: impl IntoReactive<Icon> + 'static,
    tooltip: impl IntoReactive<SharedString> + 'static,
) -> IconButton {
    IconButton {
        icon: icon.into_reactive(),
        tooltip: tooltip.into_reactive(),
        on_press: None,
        disabled: false.into_reactive(),
        pressed: None,
        variant: Variant::Ghost,
        small: false,
        round: false,
    }
}

pub struct IconButton {
    icon: Reactive<Icon>,
    tooltip: Reactive<SharedString>,
    on_press: Option<Box<dyn Fn()>>,
    disabled: Reactive<bool>,
    pressed: Option<Reactive<bool>>,
    variant: Variant,
    small: bool,
    round: bool,
}

impl IconButton {
    pub fn on_press(mut self, on_press: impl Fn() + 'static) -> Self {
        self.on_press = Some(Box::new(on_press));
        self
    }

    pub fn disabled(mut self, disabled: impl IntoReactive<bool>) -> Self {
        self.disabled = disabled.into_reactive();
        self
    }

    /// A button that stays down while `pressed`.
    pub fn pressed(mut self, pressed: impl IntoReactive<bool>) -> Self {
        self.pressed = Some(pressed.into_reactive());
        self
    }

    /// 28 points instead of 32.
    pub fn small(mut self) -> Self {
        self.small = true;
        self
    }

    pub fn round(mut self) -> Self {
        self.round = true;
        self
    }

    pub fn variant(mut self, variant: Variant) -> Self {
        self.variant = variant;
        self
    }
}

impl IntoElement for IconButton {
    fn into_element(self) -> AnyElement {
        let tooltip_text = self.tooltip;
        let label = move || tooltip_text.get();
        let size = px(if self.small { 28.0 } else { 32.0 });
        let radius = match (self.round, self.small) {
            (true, _) => 999.0,
            (false, true) => RADIUS_MD,
            (false, false) => RADIUS_LG,
        };
        let mut button = button(self.variant)
            .w(size)
            .h(size)
            .px(px(0.0))
            .rounded(px(radius))
            .disabled(self.disabled)
            .accessibility_label(label.clone())
            .child(icon(self.icon));
        if let Some(on_press) = self.on_press {
            button = button.on_press(on_press);
        }
        if let Some(pressed) = self.pressed {
            let pressed = Rc::new(pressed);
            let said = pressed.clone();
            button = button.accessibility_state(move || AccessibilityState {
                pressed: Some(if said.get() {
                    Checked::True
                } else {
                    Checked::False
                }),
                ..AccessibilityState::default()
            });
            button = button.style_with(move |s| {
                if pressed.get() {
                    s.bg(theme().secondary)
                } else {
                    s
                }
            });
        }
        tooltip(button, label).into_element()
    }
}
