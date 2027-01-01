//! The controls that the whole window uses.

mod button;
mod choice;
mod dialog;
mod icons;
mod input;
mod popups;
pub mod theme;
mod toggles;

use nsh_base::ButtonElement;
use nsh_core::element::Scroll;
use nsh_core::prelude::*;

pub use button::{IconButton, Variant, button, icon_button};
pub use choice::{Opt, choice};
pub use dialog::{Dialog, DialogSize, dialog, dialog_footer, error_text, read_out};
pub use icons::{Icon, icon};
pub use input::{
    NumberField, SliderField, TextField, auto_text, label_above, number_field, number_field_with,
    slider_field, small_title, start_aligned, text_field,
};
pub use nsh_base::radio_group;
pub use popups::{
    MenuPart, Select, dynamic_menu, menu, menu_radio, menu_row, popup_open, select, tooltip,
};
pub(crate) use popups::{card, follow_popup, gone};
pub use toggles::{check_row, checkbox, radio_row, switch_row, toggle};

use crate::state::State;
use crate::texts::{Language, language};

/// Every scrolling area of the window. NSH's `scroll()` takes a press while a
/// field is typed in only to leave the field. `Handled`: a press on a button
/// acts, and a press on an empty place leaves the field.
pub fn scroll_area() -> Scroll {
    scroll().keyboard_taps(KeyboardTaps::Handled)
}

/// For `on_layout`: gives `at` the focus when it first has its place. NSH's
/// `auto_focus` comes before the dialog around the control is shown.
pub(crate) fn focus_at_first_layout(at: ElementRef) -> impl Fn(&Bounds<Points>) {
    let done = stored(false);
    move |_| {
        if !done.replace(true) {
            at.focus();
        }
    }
}

/// The button that has the focus when it comes up, so that Enter presses it.
pub fn focused_first(button: ButtonElement) -> ButtonElement {
    let at = element_ref();
    button.element_ref(&at).on_layout(focus_at_first_layout(at))
}

/// For `on_mouse_up` of a button of a group (a radio button, a button of a
/// choice): gives it the focus, so that the arrows move in the group. A group
/// lets only one button take it: the one with the focus, else the chosen one.
/// So the old focus goes first, and the new one comes in the next frame, when
/// the group has heard of that.
pub(crate) fn focus_by_press(state: State, at: ElementRef) -> impl Fn(&MouseEvent) {
    at.on_focus_in(move || {
        state.fields.in_group.replace(Some(at));
    });
    move |_| {
        if let Some(old) = state.fields.in_group.with(|old| *old) {
            old.blur();
        }
        request_animation_frame(move |_| at.focus());
    }
}

/// The window is less than 800 points wide. It is followed when a binding calls it.
pub fn narrow() -> bool {
    window().width.0 < 800.0
}

/// The way the window is written. The content is made anew for another language,
/// so it is read only while a component is built.
pub fn direction() -> LayoutDirection {
    if language() == Language::Persian {
        LayoutDirection::Rtl
    } else {
        LayoutDirection::Ltr
    }
}
