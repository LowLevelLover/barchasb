//! The settings of what is selected: the label, one object, a group or several.

mod barcode;
mod box_settings;
mod buttons;
mod data_field;
mod font_picker;
mod image;
mod label;
mod shape;
mod text_settings;

use barchasb::label::Object;
use nsh_base::theme;
use nsh_core::prelude::*;

use crate::motion::rise_in;
use crate::objects::{ObjectType, object_name};
use crate::state::State;
use crate::texts::texts;
use crate::ui::scroll_area;

pub fn settings(state: State) -> impl IntoElement {
    let selected = computed(move || state.editor.selected_objects());
    let nothing = move || selected.with(Vec::is_empty);
    // The object whose settings are shown. None for none or several.
    let one = computed(move || {
        selected.with(|selected| match selected.as_slice() {
            [object] => Some(object.area().id),
            _ => None,
        })
    });
    let title = move || {
        selected.with(|selected| match selected.as_slice() {
            [object] => object_name(object).to_owned(),
            _ if state.editor.selected_units().len() == 1 => {
                (texts().settings.group)(selected.len())
            }
            _ => (texts().settings.several)(selected.len()),
        })
    };
    let content = view()
        .gap_4()
        .p_4()
        .child(
            when(nothing, move || {
                rise_in(view(), 8.0).gap_4().child(label::label(state))
            })
            .otherwise(move || {
                rise_in(view(), 8.0)
                    .gap_4()
                    .child(text(title).role(AccessibilityRole::Header).text_sm())
                    .child(buttons::object_buttons(state))
            }),
        )
        // Fresh fields for every object.
        .child(dynamic(move || {
            let id = one.get();
            untracked(|| id.map(|id| object_settings(state, id)))
        }));
    view()
        .w(px(288.0))
        .flex_shrink_0()
        .bg(|| theme().background)
        .border_s(px(1.0))
        .border_color(|| theme().border)
        // The background goes down under the list, the scrolling ends above it.
        .pb(move || state.list.room())
        .child(scroll_area().flex_1().min_h(px(0.0)).child(content))
}

fn object_settings(state: State, id: u32) -> impl IntoElement {
    let find = move || state.editor.object(id);
    let first = untracked(find).expect("the selected object is on the label");
    // When the object is gone, the fields still show it, until they go too.
    let last = stored(first.clone());
    let object = computed(move || {
        if let Some(found) = find() {
            last.replace(found);
        }
        last.with(|object| object.clone())
    });
    let locked = move || object.with(|object| object.area().locked);
    let error = move || state.editor.errors.with(|errors| errors.get(&id).cloned());
    let object_type = ObjectType::of(&first);
    let has_error = move || error().is_some();
    let message = when(has_error, move || {
        text(move || (texts().object_error)(object_type, &error().unwrap_or_default()))
            .text_sm()
            .text_color(|| theme().destructive)
    });
    let own = match first {
        Object::Text(_) => Some(text_settings::text_settings(state, id, object).into_element()),
        Object::Code128(_) | Object::Qr(_) | Object::Ean13(_) | Object::Barcode(_) => {
            Some(barcode::barcode(state, id, object).into_element())
        }
        Object::Rectangle(_) | Object::Ellipse(_) => {
            Some(shape::shape(state, id, object).into_element())
        }
        Object::Image(_) => Some(image::image_settings(state, id, object).into_element()),
        Object::Line(_) => None,
    };
    // A locked object shows its settings, but they cannot be used: `disabled`
    // keeps the Tab key out of them, `pointer_events` the mouse.
    let fields = view()
        .gap_4()
        .style_with(move |s| if locked() { s.opacity(0.5) } else { s })
        .disabled(locked)
        .pointer_events(move || {
            if locked() {
                PointerEvents::None
            } else {
                PointerEvents::Auto
            }
        })
        .child(own)
        .child(box_settings::box_settings(state, id, object));
    // They come up in a view of their own: the movement would win over the
    // half-seen look of a locked object.
    view()
        .gap_4()
        .child(message)
        .child(rise_in(view(), 8.0).child(fields))
}
