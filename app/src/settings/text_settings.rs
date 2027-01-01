//! The words of a text object and how they look.

use barchasb::label::{Align, Background, Object, Text, VerticalAlign, Wrap};
use nsh_core::prelude::*;

use super::font_picker::font_picker;
use crate::fonts;
use crate::list_panel::insert_columns;
use crate::state::State;
use crate::texts::texts;
use crate::ui::{
    Icon, NumberField, Opt, TextField, choice, direction, label_above, number_field, read_out,
    text_field, theme, toggle,
};

pub fn text_settings(state: State, id: u32, object: Memo<Object>) -> impl IntoElement {
    let words = &texts().settings;
    let field = element_ref();
    view()
        .gap_4()
        .child(label_above(
            words.text,
            words_field(state, id, object, field),
        ))
        .child(insert_columns(field))
        .child(font(state, id, object))
        .child(missing_font(id, object))
        .child(numbers(state, id, object))
        .child(letter_styles(state, id, object))
        .child(choice(
            Some(words.text_align),
            alignments(),
            move || text_of(object).and_then(|text| text.align),
            move |align| change(state, id, |text| text.align = align),
        ))
        .child(choice(
            Some(words.vertical_align),
            vertical_alignments(),
            move || text_of(object).map_or(VerticalAlign::Middle, |text| text.vertical_align),
            move |align| change(state, id, |text| text.vertical_align = align),
        ))
        .child(choice(
            Some(words.wrap),
            wraps(),
            move || text_of(object).map_or(Wrap::Words, |text| text.wrap),
            move |wrap| change(state, id, |text| text.wrap = wrap),
        ))
        .child(choice(
            Some(words.background),
            backgrounds(),
            move || text_of(object).map_or(Background::None, |text| text.background),
            move |background| change(state, id, |text| text.background = background),
        ))
}

fn text_of(object: Memo<Object>) -> Option<Text> {
    object.with(|object| match object {
        Object::Text(text) => Some(text.clone()),
        _ => None,
    })
}

fn change(state: State, id: u32, edit: impl FnOnce(&mut Text)) {
    state.editor.change_object(id, |object| {
        if let Object::Text(text) = object {
            edit(text);
        }
    });
}

/// The field where the words are typed.
fn words_field(state: State, id: u32, object: Memo<Object>, field: ElementRef) -> TextField {
    // A double click on the object, or adding it, puts the cursor here.
    effect(move || {
        if state.editor.focus_text.get() {
            field.focus();
        }
    });
    text_field(
        move || text_of(object).map(|text| text.text).unwrap_or_default(),
        move |typed: &str| change(state, id, |text| text.text = typed.to_owned()),
    )
    .area()
    .label(texts().settings.text)
    .element_ref(&field)
    // For a new object, this field is not on screen yet: it takes the focus
    // when it is.
    .auto_focus(state.editor.focus_text.get_untracked())
    // One stay in the field is one undo step.
    .on_focus(move || {
        state.fields.enter(move || state.editor.end());
        state.editor.begin();
        if state.editor.focus_text.get_untracked() {
            // To the end, also of a long text.
            field.set_selection(0, u32::MAX);
            state.editor.focus_text.set(false);
        }
    })
}

fn font(state: State, id: u32, object: Memo<Object>) -> impl IntoElement {
    font_picker(
        move || text_of(object).map(|text| text.font).unwrap_or_default(),
        move |font| {
            change(state, id, |text| text.font = font.clone());
            fonts::remember_font(&font);
        },
    )
}

/// Says that the font of the text is not installed.
fn missing_font(id: u32, object: Memo<Object>) -> impl IntoElement {
    let message = move || {
        let used = text_of(object).map(|text| text.font).unwrap_or_default();
        let wanted = fonts::missing_for(id).unwrap_or_default();
        (texts().settings.font_missing)(&wanted, &used)
    };
    read_out(move || fonts::missing_for(id).is_some().then(message));
    when(
        move || fonts::missing_for(id).is_some(),
        move || {
            text(message)
                .rounded(px(theme::RADIUS_MD))
                .bg(theme::warn)
                .text_color(theme::warn_foreground)
                .px_2()
                .py_1()
                .text_sm()
        },
    )
}

/// The size of the letters and how far the lines are apart.
fn numbers(state: State, id: u32, object: Memo<Object>) -> impl IntoElement {
    let words = &texts().settings;
    let size = number_field(NumberField {
        label: words.size,
        value: move || text_of(object).map_or(0.0, |text| text.size_pt),
        min: 1.0,
        max: f32::INFINITY,
        length: false,
        on_change: move |size| change(state, id, |text| text.size_pt = size),
    });
    let line_spacing = number_field(NumberField {
        label: words.line_spacing,
        value: move || text_of(object).map_or(1.0, |text| text.line_spacing),
        min: 0.5,
        max: 3.0,
        length: false,
        on_change: move |spacing| change(state, id, |text| text.line_spacing = spacing),
    });
    view()
        .grid()
        .grid_cols(2)
        .items_end()
        .gap_2()
        .child(size)
        .child(line_spacing)
}

/// Bold, italic and underlined.
fn letter_styles(state: State, id: u32, object: Memo<Object>) -> impl IntoElement {
    let words = &texts().settings;
    // Another weight from a file stays until one of these is chosen.
    let weight = choice(
        None,
        vec![
            Opt::word(400, words.regular),
            Opt::word(700, words.bold).bold(),
        ],
        move || text_of(object).map_or(400, |text| text.weight),
        move |weight| change(state, id, |text| text.weight = weight),
    );
    let italic = toggle(
        Icon::Italic,
        words.italic,
        move || text_of(object).is_some_and(|text| text.italic),
        move |italic| change(state, id, |text| text.italic = italic),
    );
    let underline = toggle(
        Icon::Underline,
        words.underline,
        move || text_of(object).is_some_and(|text| text.underline),
        move |underline| change(state, id, |text| text.underline = underline),
    );
    view()
        .flex_row()
        .gap_2()
        .child(weight)
        .child(italic)
        .child(underline)
}

fn vertical_alignments() -> Vec<Opt<VerticalAlign>> {
    let words = &texts().settings;
    vec![
        Opt::icon(
            VerticalAlign::Top,
            Icon::AlignVerticalJustifyStart,
            words.top,
        ),
        Opt::icon(
            VerticalAlign::Middle,
            Icon::AlignVerticalJustifyCenter,
            words.middle,
        ),
        Opt::icon(
            VerticalAlign::Bottom,
            Icon::AlignVerticalJustifyEnd,
            words.bottom,
        ),
    ]
}

fn wraps() -> Vec<Opt<Wrap>> {
    let words = &texts().settings;
    vec![
        Opt::word(Wrap::Words, words.wrap_words),
        Opt::word(Wrap::Letters, words.wrap_letters),
        Opt::word(Wrap::None, words.wrap_none),
    ]
}

fn backgrounds() -> Vec<Opt<Background>> {
    let words = &texts().settings;
    vec![
        Opt::word(Background::None, words.background_none),
        Opt::word(Background::White, words.white),
        Opt::word(Background::Black, words.black),
    ]
}

/// “Automatic” first. Then left, centre and right, with the button for the left
/// on the left also when the window begins on the right, and justify at the end.
fn alignments() -> Vec<Opt<Option<Align>>> {
    let words = &texts().settings;
    let mut sides = vec![
        Opt::icon(Some(Align::Left), Icon::TextAlignStart, words.left),
        Opt::icon(Some(Align::Center), Icon::TextAlignCenter, words.center),
        Opt::icon(Some(Align::Right), Icon::TextAlignEnd, words.right),
    ];
    if direction() == LayoutDirection::Rtl {
        sides.reverse();
    }
    let automatic = Opt::word(None, words.automatic).hint(words.automatic_hint);
    let justify = Opt::icon(Some(Align::Justify), Icon::TextAlignJustify, words.justify);
    std::iter::once(automatic)
        .chain(sides)
        .chain(std::iter::once(justify))
        .collect()
}
