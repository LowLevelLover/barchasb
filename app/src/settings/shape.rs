//! The outline of a rectangle or an ellipse.

use barchasb::label::Object;
use nsh_core::prelude::*;

use crate::state::State;
use crate::texts::texts;
use crate::ui::{NumberField, Opt, choice, number_field};

/// What the inside of the outline looks like.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Inside {
    SeeThrough,
    White,
    Black,
}

/// How thick the line of the outline is.
fn line_mm(object: &Object) -> f32 {
    match object {
        Object::Rectangle(r) => r.line_mm,
        Object::Ellipse(e) => e.line_mm,
        _ => 0.0,
    }
}

fn inside(object: &Object) -> Inside {
    let (filled, white) = match object {
        Object::Rectangle(r) => (r.filled, r.white_inside),
        Object::Ellipse(e) => (e.filled, e.white_inside),
        _ => (false, false),
    };
    if filled {
        Inside::Black
    } else if white {
        Inside::White
    } else {
        Inside::SeeThrough
    }
}

/// How round the corners are. Only a rectangle has corners.
fn corner_mm(object: &Object) -> Option<f32> {
    match object {
        Object::Rectangle(r) => Some(r.corner_mm),
        _ => None,
    }
}

pub fn shape(state: State, id: u32, object: Memo<Object>) -> impl IntoElement {
    let words = &texts().settings;
    let fill = choice(
        Some(words.inside),
        vec![
            Opt::word(Inside::SeeThrough, words.see_through),
            Opt::word(Inside::White, words.white),
            Opt::word(Inside::Black, words.black),
        ],
        move || object.with(inside),
        move |chosen| {
            state.editor.change_object(id, |object| {
                let (filled, white) = (chosen == Inside::Black, chosen == Inside::White);
                match object {
                    Object::Rectangle(r) => (r.filled, r.white_inside) = (filled, white),
                    Object::Ellipse(e) => (e.filled, e.white_inside) = (filled, white),
                    _ => {}
                }
            });
        },
    );
    let line = number_field(NumberField {
        label: words.line,
        value: move || object.with(line_mm),
        min: 0.1,
        max: f32::INFINITY,
        length: true,
        on_change: move |mm| {
            state.editor.change_object(id, |object| match object {
                Object::Rectangle(r) => r.line_mm = mm,
                Object::Ellipse(e) => e.line_mm = mm,
                _ => {}
            });
        },
    });
    let is_rectangle = object.with_untracked(|object| corner_mm(object).is_some());
    let corner = is_rectangle.then(|| {
        number_field(NumberField {
            label: words.corner,
            value: move || object.with(corner_mm).unwrap_or_default(),
            min: 0.0,
            max: f32::INFINITY,
            length: true,
            on_change: move |mm| {
                state.editor.change_object(id, |object| {
                    if let Object::Rectangle(r) = object {
                        r.corner_mm = mm;
                    }
                });
            },
        })
    });
    view()
        .gap_4()
        .child(fill)
        .child(view().grid().grid_cols(2).gap_2().child(line).child(corner))
}
