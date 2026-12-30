//! The windows that come up over the window: a card in the middle.

use std::rc::Rc;

use nsh_base::{dialog as modal, theme};
use nsh_core::prelude::*;

use super::popups::count_popup;
use super::theme::RADIUS_XL;
use super::{Icon, direction, icon_button, narrow};
use crate::motion::come_up;
use crate::texts::texts;

/// How big the card is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DialogSize {
    /// As wide as this, and as high as what is in it.
    Width(f32),
    /// Almost the whole window, at most this wide. It has no space inside, so
    /// the content lays out its own.
    Full(f32),
}

impl DialogSize {
    /// The usual width of a question or a short form.
    pub const SMALL: DialogSize = DialogSize::Width(384.0);
}

/// What a dialog has besides its content.
pub struct Dialog<F> {
    /// None: the content makes its own.
    pub title: Option<SharedString>,
    /// What a screen reader calls a dialog without `title`.
    pub name: Option<SharedString>,
    /// The grey text under the title.
    pub description: Option<SharedString>,
    /// Escape, a press beside the card and the close button call it. It takes
    /// the dialog out of the view.
    pub on_close: F,
    pub close_button: bool,
    pub size: DialogSize,
}

/// A dialog. It is open while it is in the view, so put it in a `when`.
pub fn dialog<F: Fn() + 'static>(dialog: Dialog<F>, content: impl IntoElement) -> impl IntoElement {
    let Dialog {
        title,
        name,
        description,
        on_close,
        close_button,
        size,
    } = dialog;
    let name = title.clone().or(name);
    let close_popup = count_popup();
    cleanup(close_popup);
    let on_close = Rc::new(on_close);
    let by_key = on_close.clone();
    let by_press = on_close.clone();
    let by_button = on_close;

    let full = matches!(size, DialogSize::Full(_));
    let mut card = view()
        .w_full()
        .max_h_full()
        .rounded(px(RADIUS_XL))
        .bg(|| theme().popover)
        .text_color(|| theme().popover_foreground)
        .text_sm()
        .ring(px(1.0))
        .ring_color(|| theme().foreground.opacity(0.1))
        .shadow_2xl();
    card = match size {
        DialogSize::Width(width) => card.max_w(px(width)).p_4().gap_4(),
        DialogSize::Full(width) => card.max_w(px(width)).h_full().overflow_hidden(),
    };
    if let Some(title) = title {
        card = card.child(title_block(title, description, close_button));
    }
    card = card.child(content);
    if close_button {
        card = card.child(
            view().absolute().top_2().end_2().child(
                icon_button(Icon::X, texts().close)
                    .small()
                    .on_press(move || by_button()),
            ),
        );
    }

    modal()
        .when_some(name, |whole, name| whole.label(name))
        .animation(ModalAnimation::Fade)
        .close_on_escape(false)
        .on_cancel(move || by_key())
        .flex_1()
        .direction(direction())
        .child(
            view()
                .flex_1()
                .items_center()
                .justify_center()
                // A small window has no room to spare around the card.
                .p(move || {
                    let small = narrow() || window().height.0 < 480.0;
                    px(if small {
                        8.0
                    } else if full {
                        24.0
                    } else {
                        16.0
                    })
                })
                // A press beside the card. It must not take the focus, or
                // Enter would close the dialog.
                .child(
                    view()
                        .absolute()
                        .inset_0()
                        .bg(rgba(0x0000001a))
                        .focusable(false)
                        .accessibility_elements_hidden(true)
                        .on_press(move || by_press()),
                )
                .child(come_up(card, 0.9)),
        )
}

/// The title of the card and the grey text under it.
fn title_block(title: SharedString, description: Option<SharedString>, close_button: bool) -> View {
    view()
        .gap_2()
        // The close button stands there.
        .when(close_button, |v| v.pe_8())
        .child(
            text(title)
                .role(AccessibilityRole::Header)
                .text_base()
                // Room between the lines of a long title. The margin takes it
                // back above and below, so that titles of one line keep their height.
                .line_height(px(22.0))
                .my(px(-3.0)),
        )
        .child(description.map(|description| {
            text(description)
                .text_sm()
                .text_color(|| theme().muted_foreground)
        }))
}

/// The line with the buttons at the bottom of a dialog of usual size.
pub fn dialog_footer(children: Vec<AnyElement>) -> View {
    view()
        .flex_row()
        .justify_end()
        .gap_2()
        .mx(px(-16.0))
        .mb(px(-16.0))
        .p_4()
        .rounded_b(px(RADIUS_XL))
        .border_t_1()
        .border_color(|| theme().border)
        .bg(|| theme().muted.opacity(0.5))
        .children(children)
}

/// Has a screen reader say `message`, each time it becomes another one. NSH's
/// live regions speak only when a text that is there changes, and these appear.
pub fn read_out(message: impl Fn() -> Option<String> + 'static) {
    let message = computed(message);
    effect(move || {
        if let Some(message) = message.get() {
            announce_for_accessibility(message);
        }
    });
}

/// What went wrong, in red. It is not there while `message` gives nothing.
pub fn error_text(message: impl Fn() -> Option<String> + 'static) -> impl IntoElement {
    let message = computed(message);
    read_out(move || message.get());
    when(
        move || message.with(Option::is_some),
        move || {
            text(move || message.get().unwrap_or_default())
                .text_sm()
                .text_color(|| theme().destructive)
                .selectable(true)
        },
    )
}
