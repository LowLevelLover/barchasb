//! The backing paper of the roll. It is drawn as it runs through the printer,
//! from top to bottom, and then turned around the middle of the label, against
//! the turn of the label.

use nsh_core::element::ImageSrc;
use nsh_core::prelude::*;

use super::{Canvas, PAPER_MARGIN_MM};
use crate::motion;
use crate::texts::texts;
use crate::ui::theme::{paper, paper_edge, paper_ink};

/// Wide enough for the words and the printer, at every zoom.
const SMALLEST_MARGIN: f32 = 26.0;

/// A label printer seen from above, with a label coming out to the right. It has
/// the same colours in both themes: the device is dark and its label white.
const PRINTER: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="32" height="22" viewBox="0 0 32 22" fill="none">
<rect x="16" y="4.5" width="15.5" height="13" rx="1.5" fill="#fff" stroke="#404040"/>
<path d="M22 7.5h6.5M22 9.5h6.5M22 12h6.5M22 14.5h6.5" stroke="#171717" stroke-width="1.2"/>
<rect x="0.5" y="0.5" width="18.5" height="21" rx="3.5" fill="#333" stroke="#171717"/>
<rect x="3.5" y="4" width="9" height="14" rx="2" fill="#5c5c5c"/>
<circle cx="16" cy="4.5" r="1.2" fill="#4ade80"/>
</svg>"##;

pub(super) fn backing_paper(canvas: Canvas) -> View {
    let layout = canvas.layout;
    let rotation = move || canvas.state.editor.label.with(|label| label.rotation);
    // Of the label across the roll.
    let width = move || {
        let layout = layout.get();
        if layout.sideways {
            layout.label_height
        } else {
            layout.label_width
        }
    };
    // Enough to fill the corners too, while the label turns or is still bigger.
    let length = move || canvas.roll_length();
    let margin = move || (PAPER_MARGIN_MM * layout.get().scale).max(SMALLEST_MARGIN);

    // The top of the label leaves the printer first, so the printer is below the
    // words and its label comes out up the roll. Turned by 90 the words would
    // stand on their head, so they are written the other way round, and the
    // printer goes to their other end.
    let flipped = computed(move || rotation() == 90);
    // Written the other way round, it is another one that comes up.
    let words = dynamic(move || {
        let flipped = flipped.get();
        untracked(|| {
            let printer = image(ImageSrc::svg_markup(PRINTER))
                .w(px(32.0))
                .h(px(22.0))
                .flex_none()
                .scale_x(if flipped { -1.0 } else { 1.0 });
            let words = text(texts().canvas.out_of_printer)
                .direction(texts().direction)
                .whitespace_nowrap();
            let row = view()
                .absolute()
                .top_0()
                .left(move || px(width() / 2.0 + margin() / 2.0))
                .translate_x(relative(-0.5))
                .translate_y(relative(-0.5))
                .rotate(Radians(f32::to_radians(if flipped { 90.0 } else { -90.0 })))
                .flex_row()
                .items_center()
                .gap(px(6.0))
                .text_xs()
                .text_color(paper_ink);
            let row = if flipped {
                row.child(words).child(printer)
            } else {
                row.child(printer).child(words)
            };
            motion::fade_in(row, 400.0).into_element()
        })
    });

    view()
        .absolute()
        .pointer_events(PointerEvents::None)
        .left(move || px(layout.get().left + layout.get().label_width / 2.0))
        .top(move || px(layout.get().top + layout.get().label_height / 2.0))
        .rotate(move || Radians((-rotation() as f32).to_radians()))
        .child(
            view()
                .absolute()
                .left(move || px(-width() / 2.0 - margin()))
                .top(move || px(-length() / 2.0))
                .w(move || px(width() + 2.0 * margin()))
                .h(move || px(length()))
                .bg(paper)
                .border_l_1()
                .border_r_1()
                .border_color(paper_edge),
        )
        .child(words)
}
