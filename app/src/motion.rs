//! How things move: with springs, as in the apps of Apple.
//!
//! The state always changes at once. Only what is seen lags behind and then
//! springs to where it already is, so a movement never holds up a click, a key,
//! Undo or a print, and it can be interrupted at any moment.
//!
//! With "reduce motion" in the settings of the system, nothing moves.

use nsh_core::element::{Spring, animated_value, reduce_motion};
use nsh_core::prelude::*;

/// For the list, and for another size of the label.
pub fn smooth() -> Spring {
    Spring::new(400.0).damping_ratio(1.0)
}

/// For the label and its roll.
pub fn quick() -> Spring {
    Spring::new(250.0).damping_ratio(1.0)
}

/// For what is small: objects, buttons and dialogs.
pub fn snappy() -> Spring {
    Spring::new(250.0).damping_ratio(1.0 - 0.15)
}

/// The user wants no movement.
pub fn still() -> bool {
    reduce_motion()
}

/// Lets an element that is new grow from `from` of its size.
pub fn grow_in<E: Element>(element: E, from: f32) -> E {
    if still() {
        return element;
    }
    let scale = animated_value(from);
    scale.spring(1.0, snappy());
    element.bind_scale(&scale)
}

/// Lets an element that is new come up: from `from` of its size and see-through.
pub fn come_up<E: Element>(element: E, from: f32) -> E {
    fade_in(grow_in(element, from), 150.0)
}

/// Lets an element that is new come up from `from_y` points lower.
pub fn rise_in<E: Element>(element: E, from_y: f32) -> E {
    if still() {
        return element;
    }
    let y = animated_value(from_y);
    y.spring(0.0, snappy());
    fade_in(element, 150.0).bind_translate_y(&y)
}

/// Lets an element that is new fade in, in `ms` milliseconds.
pub fn fade_in<E: Element>(element: E, ms: f32) -> E {
    if still() {
        return element;
    }
    let opacity = animated_value(0.0);
    opacity.timing(1.0, ms, Easing::EaseOut);
    element.bind_opacity(&opacity)
}

/// Lets every change of the style of an element spring to its new value.
pub fn springy<E: Styled>(element: E, spring: Spring) -> E {
    if still() {
        return element;
    }
    element.transition_all().ease_spring(spring)
}
