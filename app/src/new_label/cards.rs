//! What a new label can start from: each with its picture, its name and its
//! size.

use barchasb::designs::Design;
use barchasb::label::Label;
use nsh_base::{ButtonElement, theme};
use nsh_core::element::{ImageSrc, pixel_ratio};
use nsh_core::prelude::*;

use super::NewLabel;
use crate::commands::{self, in_background};
use crate::files;
use crate::objects::Size;
use crate::state::state;
use crate::texts::texts;
use crate::ui::theme::RADIUS_MD;
use crate::ui::{Icon, Variant, button, icon_button, scroll_area, tooltip};

/// The room for the picture on a card, in points.
const PICTURE_WIDTH: f32 = 160.0;
const PICTURE_HEIGHT: f32 = 112.0;

/// The label without anything on it, in the size of the fields. Enter on it, or
/// a press, makes that label.
pub(super) fn empty_card(new: NewLabel) -> ButtonElement {
    // The label as big as it fits into the room for the picture.
    let scale = move || {
        let size = new.size.get();
        (PICTURE_WIDTH / size.width_mm).min(PICTURE_HEIGHT / size.height_mm)
    };
    let label = view()
        .w(move || px(new.size.get().width_mm * scale()))
        .h(move || px(new.size.get().height_mm * scale()))
        .bg(rgb(0xffffff))
        .border_1()
        .border_color(rgb(0xa3a3a3));
    let size = computed(move || Some(new.size.get()));
    start_card(texts().new_label.empty.into(), size, label)
        .element_ref(&new.empty_card)
        .on_press(move || new.create())
}

/// A design with its picture. A press puts it in the window.
pub(super) fn design_card(new: NewLabel, design: Design) -> View {
    let words = &texts().new_label;
    let name = if design.own {
        design.name.clone()
    } else {
        // Without the language at the end.
        let short = design.name.split('.').next().unwrap_or(&design.name);
        (words.designs)(short).unwrap_or(short).to_string()
    };
    // Not set while the design is being opened, or if it cannot be opened.
    let opened = signal(None::<Label>);
    let picture = signal(None::<ImageSrc>);
    let error = signal(None::<String>);
    let asked = design.clone();
    spawn(async move {
        if let Err(message) = draw(asked, opened, picture).await {
            error.set(Some(message));
        }
    });

    let shown = view()
        .size_full()
        .child(dynamic(move || {
            picture
                .get()
                .map(|source| image(source).size_full().object_fit(ResizeMode::Contain))
        }))
        .child(dynamic(move || {
            error.get().map(|message| {
                scroll_area().size_full().child(
                    text((texts().message)(&message))
                        .p_1()
                        .pt_8()
                        .text_xs()
                        .whitespace_normal()
                        .text_color(|| theme().destructive),
                )
            })
        }));
    let size = computed(move || opened.with(|label| label.as_ref().map(Size::of)));
    let card = start_card(name.into(), size, shown).on_press(move || {
        if let Some(label) = opened.get_untracked() {
            files::use_design(new.state, label);
        }
    });

    let delete = design.own.then(|| {
        let tooltip = SharedString::from((words.delete_design)(&design.name));
        let name = design.name.clone();
        view().absolute().end_1().top_1().child(
            icon_button(Icon::Trash2, tooltip)
                .variant(Variant::Secondary)
                .small()
                .on_press(move || new.to_delete.set(Some(name.clone()))),
        )
    });
    view().relative().child(card).child(delete)
}

/// Opens the design and draws its picture.
async fn draw(
    design: Design,
    opened: Signal<Option<Label>>,
    picture: Signal<Option<ImageSrc>>,
) -> Result<(), String> {
    let label = in_background(move || commands::open_design(&design)).await?;
    opened.set(Some(label.clone()));
    let (width_mm, height_mm) = (label.width_mm, label.height_mm);
    // The longer side as it is seen, in pixels of the screen.
    let scale = (PICTURE_WIDTH / width_mm).min(PICTURE_HEIGHT / height_mm);
    let pixels = (width_mm.max(height_mm) * scale * pixel_ratio()).ceil() as usize;
    let bitmap = in_background(move || commands::design_picture(&label, pixels)).await?;
    picture.set(Some(ImageSrc::rgba(
        bitmap.width as u32,
        bitmap.height as u32,
        bitmap.to_transparent_rgba(),
    )));
    Ok(())
}

/// One thing to start a new label from. Without a size the line stays, so that
/// all cards are equally high.
fn start_card(name: SharedString, size: Memo<Option<Size>>, content: View) -> ButtonElement {
    let picture = view()
        .w(px(PICTURE_WIDTH))
        .h(px(PICTURE_HEIGHT))
        .items_center()
        .justify_center()
        .overflow_hidden()
        .rounded(px(RADIUS_MD))
        .bg(rgb(0xffffff))
        .child(content);
    let state = state();
    let size = text(move || {
        let size = size.get();
        size.map_or_else(String::new, |size| {
            (texts().new_label.size)(size.width_mm, size.height_mm, state.unit.get())
        })
    })
    .h_4()
    .direction(LayoutDirection::Ltr)
    .text_xs()
    .text_color(|| theme().muted_foreground);
    let card = button(Variant::Outline)
        .h(Length::Auto)
        .w(px(176.0))
        .flex_col()
        .gap_1()
        .p_2()
        .child(picture)
        .child(text(name.clone()).w_full().truncate().text_center())
        .child(size);
    tooltip(card, name)
}
