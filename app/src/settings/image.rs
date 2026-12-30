//! The picture of an image object and how it becomes black and white.

use barchasb::label::{DotSize, Image, ImageStyle, Object};
use nsh_core::prelude::*;

use super::data_field::data_field;
use crate::files;
use crate::objects::takes_picture_from_list;
use crate::state::State;
use crate::texts::texts;
use crate::ui::{Opt, SliderField, Variant, button, choice, slider_field};

#[derive(Debug, Clone, Copy, PartialEq)]
enum Source {
    One,
    List,
}

pub fn image_settings(state: State, id: u32, object: Memo<Object>) -> impl IntoElement {
    let words = &texts().settings;
    let from_list = computed(move || object.with(takes_picture_from_list));
    let style = choice(
        Some(words.style),
        vec![
            Opt::word(ImageStyle::Sharp, words.sharp).hint(words.sharp_hint),
            Opt::word(ImageStyle::Smooth, words.smooth).hint(words.smooth_hint),
            Opt::word(ImageStyle::Dots, words.dots).hint(words.dots_hint),
        ],
        move || image_of(object).map_or(ImageStyle::Sharp, |image| image.style),
        move |style| change(state, id, |image| image.style = style),
    );
    // One pull of a slider is one undo step.
    let lightness = slider_field(SliderField {
        label: words.lightness,
        value: move || image_of(object).map_or(0, |image| image.lightness),
        min: -100,
        max: 100,
        step: 5,
        on_start: move || state.editor.begin(),
        on_change: move |lightness| change(state, id, |image| image.lightness = lightness),
        on_end: move || state.editor.end(),
    });
    let dots = when(
        move || image_of(object).is_some_and(|image| image.style == ImageStyle::Dots),
        move || dot_settings(state, id, object),
    );
    view()
        .gap_4()
        .child(source_choice(state, id, from_list))
        .child(picture_row(state, id, object, from_list))
        .child(style)
        .child(lightness)
        .child(dots)
}

fn image_of(object: Memo<Object>) -> Option<Image> {
    object.with(|object| match object {
        Object::Image(image) => Some(image.clone()),
        _ => None,
    })
}

fn change(state: State, id: u32, edit: impl FnOnce(&mut Image)) {
    state.editor.change_object(id, |object| {
        if let Object::Image(image) = object {
            edit(image);
        }
    });
}

/// If the user chooses no file, nothing changes.
fn choose_picture(state: State, id: u32) {
    files::pick_picture(state, move |picture| {
        change(state, id, |image| {
            image.data = picture.data.into();
            image.file = String::new();
        });
    });
}

/// One picture for all labels, or one for each row of the list.
fn source_choice(state: State, id: u32, from_list: Memo<bool>) -> impl IntoElement {
    let words = &texts().settings;
    let value = move || {
        if from_list.get() {
            Source::List
        } else {
            Source::One
        }
    };
    let choose = move |source| match source {
        Source::One => choose_picture(state, id),
        Source::List => change(state, id, |image| {
            image.data = Default::default();
            image.file = String::new();
        }),
    };
    when(
        move || state.list.has_list() || from_list.get(),
        move || {
            choice(
                Some(words.picture),
                vec![
                    Opt::word(Source::One, words.one_picture),
                    Opt::word(Source::List, words.from_list),
                ],
                value,
                choose,
            )
        },
    )
}

/// The path of the pictures of the list, or the button that changes the one
/// picture.
fn picture_row(
    state: State,
    id: u32,
    object: Memo<Object>,
    from_list: Memo<bool>,
) -> impl IntoElement {
    let words = &texts().settings;
    when(from_list, move || {
        data_field(
            state,
            words.picture_file,
            move || image_of(object).map(|image| image.file).unwrap_or_default(),
            move |file: &str| change(state, id, |image| image.file = file.to_owned()),
        )
    })
    .otherwise(move || {
        button(Variant::Outline)
            .disabled(move || state.files.busy.get())
            .on_press(move || choose_picture(state, id))
            .child(text(words.replace_picture))
    })
}

/// What only the style with dots has.
fn dot_settings(state: State, id: u32, object: Memo<Object>) -> impl IntoElement {
    let words = &texts().settings;
    let detail = slider_field(SliderField {
        label: words.detail,
        value: move || image_of(object).map_or(0, |image| image.detail),
        min: 0,
        max: 100,
        step: 5,
        on_start: move || state.editor.begin(),
        on_change: move |detail| change(state, id, |image| image.detail = detail),
        on_end: move || state.editor.end(),
    });
    let size = choice(
        Some(words.dot_size),
        vec![
            Opt::word(DotSize::Small, words.small),
            Opt::word(DotSize::Medium, words.medium),
            Opt::word(DotSize::Large, words.large),
        ],
        move || image_of(object).map_or(DotSize::Small, |image| image.dot_size),
        move |size| change(state, id, |image| image.dot_size = size),
    );
    view().gap_4().child(detail).child(size)
}
