//! A list of all fonts that can be searched. Each name is shown in its font.

use nsh_base::{ComboboxEvent, SelectEntry, SelectItem, combobox, theme};
use nsh_core::element::StyleRefinement;
use nsh_core::prelude::*;

use crate::fonts::all_fonts;
use crate::state::state;
use crate::texts::texts;
use crate::ui::{
    Icon, card, direction, follow_popup, gone, icon, label_above, popup_open, theme as look,
};

pub fn font_picker(
    value: impl Fn() -> String + 'static,
    on_change: impl Fn(String) + 'static,
) -> impl IntoElement {
    let words = &texts().settings;
    let state = state();
    let value = computed(value);
    let follow = follow_popup();
    let shown = move || SharedString::from(value.get());
    let right_to_left = direction() == LayoutDirection::Rtl;
    let list = combobox()
        .items(font_items())
        .value(move || Some(vec![shown()]))
        // The field shows the name, selected while it has the focus: what is
        // typed searches in the list. An emptied field still says the name.
        .placeholder(move || Some(shown()))
        .accessibility_label(words.font)
        .on_change(move |next: &Vec<SharedString>| {
            // Picking the present font once more gives no name.
            if let Some(name) = next.first() {
                on_change(name.to_string());
            }
        })
        .on_open_change(move |event: &ComboboxEvent| {
            if let ComboboxEvent::OpenChange(now, _) = event {
                follow(*now);
                // After a font was picked, the keys act on the label again.
                if !now && !popup_open() {
                    crate::leave_field(state);
                }
            }
        })
        .h_8()
        .w_full()
        .flex_row()
        .items_center()
        .ps(px(10.0))
        .pe(px(8.0))
        .rounded(px(look::RADIUS_LG))
        .border_1()
        .border_color(|| theme().input)
        .dark(|s| s.bg(|| theme().input.opacity(0.3)))
        // The focus is on the input inside, and the ring goes around the field.
        .focus_within(look::ring)
        // GTK wants 22 points for a line of the font.
        .input_style(move |s: StyleRefinement| {
            let s = s.flex_1().min_w(px(0.0)).h(px(22.0)).text_sm();
            // As in every right-to-left field, see `start_aligned`.
            if right_to_left { s.text_left() } else { s }
        })
        .trigger_button(icon(Icon::ChevronsUpDown).text_color(|| theme().muted_foreground))
        .offset(px(4.0))
        .popup_style(|s| card(s).border_1().border_color(|| theme().border))
        // 288 points with the space of the card above and below. The limit is
        // on the rows: NSH itself sets the greatest height of the card.
        .list_style(|s| s.max_h(px(280.0)))
        .popup_starting_style(gone)
        .popup_ending_style(gone)
        .item_class("rounded-lg focus:bg-accent focus:text-accent-foreground")
        .render_item(font_row)
        .empty(
            text(words.no_font)
                .px_2()
                .py(px(6.0))
                .text_sm()
                .text_color(|| theme().muted_foreground),
        );
    label_above(words.font, list)
}

/// The names of all fonts, which come a moment later.
fn font_items() -> Signal<Vec<SelectItem>> {
    let fonts = signal(Vec::<SelectItem>::new());
    spawn(async move {
        let names = all_fonts().await;
        let items = names
            .iter()
            .map(|name| SelectItem::new(name.clone(), name.clone()));
        fonts.set(items.collect());
    });
    fonts
}

/// One line of the list: a name in its own font.
fn font_row(item: &SelectEntry) -> View {
    view().px_2().py(px(6.0)).child(
        text(item.title.clone())
            .text_sm()
            .number_of_lines(1)
            .font_family(item.title.clone()),
    )
}
