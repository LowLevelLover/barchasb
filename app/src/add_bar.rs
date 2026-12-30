//! The tools that add objects: big buttons with the names.

use std::rc::Rc;

use barchasb::image::Picture;
use barchasb::label::{Kind, Object};
use nsh_base::theme;
use nsh_core::prelude::*;

use crate::geometry::{Side, align, round};
use crate::objects::{KIND_GROUPS, ObjectType, group_title, kind_name, new_barcode, new_object};
use crate::state::State;
use crate::texts::texts;
use crate::ui::{Icon, MenuPart, Variant, button, direction, icon, menu, scroll_area};
use crate::{files, fonts, leave_field};

/// A new picture is at most this wide and high.
const PICTURE_MM: f32 = 30.0;

const TOOLS: [(ObjectType, Icon); 9] = [
    (ObjectType::Text, Icon::Type),
    (ObjectType::Code128, Icon::Barcode),
    (ObjectType::Qr, Icon::QrCode),
    (ObjectType::Ean13, Icon::ScanBarcode),
    (ObjectType::Barcode, Icon::Ellipsis),
    (ObjectType::Rectangle, Icon::Square),
    (ObjectType::Ellipse, Icon::Circle),
    (ObjectType::Line, Icon::Minus),
    (ObjectType::Image, Icon::Image),
];

pub fn add_bar(state: State) -> impl IntoElement {
    let tools = TOOLS.map(|(object_type, what)| tool_or_menu(state, object_type, what));
    view()
        .w(px(88.0))
        .flex_shrink_0()
        .bg(|| theme().background)
        .border_e(px(1.0))
        .border_color(|| theme().border)
        // The background goes down under the list, the scrolling ends above it.
        .pb(move || state.list.room())
        .child(
            scroll_area()
                .flex_1()
                .min_h(px(0.0))
                .child(view().gap_1().p(px(6.0)).children(tools)),
        )
}

fn tool_or_menu(state: State, object_type: ObjectType, what: Icon) -> AnyElement {
    match object_type {
        // This button asks first which kind of barcode.
        ObjectType::Barcode => tool_menu(tool(object_type, what), codes(state)),
        // With a list, this button asks first where the picture comes from.
        ObjectType::Image => dynamic(move || {
            let has_list = state.list.has_list();
            untracked(|| {
                if has_list {
                    tool_menu(tool(object_type, what), pictures(state))
                } else {
                    tool(object_type, what)
                        .on_press(move || add(state, object_type))
                        .into_element()
                }
            })
        })
        .into_element(),
        _ => tool(object_type, what)
            .on_press(move || add(state, object_type))
            .into_element(),
    }
}

fn tool(object_type: ObjectType, what: Icon) -> nsh_base::ButtonElement {
    button(Variant::Ghost)
        .flex_col()
        .h(Length::Auto)
        .gap_1()
        .px(px(0.0))
        .py_2()
        .text_xs()
        .accessibility_label((texts().add_bar)(object_type))
        .child(icon(what).size(px(20.0)))
        .child(text((texts().object_names)(object_type)).whitespace_nowrap())
}

/// A tool with a menu, which opens towards the label.
fn tool_menu(trigger: nsh_base::ButtonElement, parts: Vec<MenuPart>) -> AnyElement {
    let side = if direction() == LayoutDirection::Rtl {
        Placement::Left
    } else {
        Placement::Right
    };
    menu(trigger, parts)
        .placement(side)
        .align(Align::Center)
        .into_element()
}

/// The menu of the kinds of barcodes.
fn codes(state: State) -> Vec<MenuPart> {
    let mut parts = Vec::new();
    for (group, kinds) in KIND_GROUPS {
        parts.push(MenuPart::Heading(group_title(group).into()));
        for &kind in kinds {
            parts.push(MenuPart::Item(
                kind_name(kind).into(),
                Rc::new(move || add_code(state, kind)),
            ));
        }
    }
    parts
}

/// The menu of where a picture comes from.
fn pictures(state: State) -> Vec<MenuPart> {
    let words = &texts().settings;
    vec![
        MenuPart::Item(
            words.one_picture.into(),
            Rc::new(move || add(state, ObjectType::Image)),
        ),
        MenuPart::Item(
            words.from_list.into(),
            Rc::new(move || add_from_list(state)),
        ),
    ]
}

fn new_on_label(state: State, object_type: ObjectType) -> Object {
    state
        .editor
        .label
        .with_untracked(|label| new_object(object_type, label))
}

fn add(state: State, object_type: ObjectType) {
    // The picture is read first, so a broken file adds nothing.
    if object_type == ObjectType::Image {
        files::pick_picture(state, move |picture| add_picture(state, picture));
        return;
    }
    leave_field(state);
    let mut object = new_on_label(state, object_type);
    spawn(async move {
        if let Object::Text(new_text) = &mut object {
            fonts::give_last_font(new_text).await;
            state.editor.focus_text.set(true);
        }
        state.editor.add(object);
    });
}

/// Adds a barcode of the kind that was chosen in the menu.
fn add_code(state: State, kind: Kind) {
    leave_field(state);
    let object = state
        .editor
        .label
        .with_untracked(|label| new_barcode(kind, label));
    state.editor.add(object);
}

/// Adds an image that takes its picture from the list. An image without a
/// picture of its own is one, so a new one needs nothing more.
fn add_from_list(state: State) {
    leave_field(state);
    state.editor.add(new_on_label(state, ObjectType::Image));
}

/// Adds an image object with the shape of the picture, which it keeps, in the
/// middle.
fn add_picture(state: State, picture: Picture) {
    let label = state.editor.label.get_untracked();
    let mut object = new_object(ObjectType::Image, &label);
    let scale = (f64::from(PICTURE_MM.min(label.width_mm)) / picture.width)
        .min(f64::from(PICTURE_MM.min(label.height_mm)) / picture.height);
    if let Object::Image(image) = &mut object {
        image.data = picture.data.into();
        image.area.width_mm = round((picture.width * scale) as f32);
        image.area.height_mm = round((picture.height * scale) as f32);
        image.area.lock_aspect = true;
    }
    let area = object.area_mut();
    align(std::slice::from_mut(area), Side::Centre, &label, &[]);
    align(std::slice::from_mut(area), Side::Middle, &label, &[]);
    state.editor.add(object);
}
