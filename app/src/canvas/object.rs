//! One object on the label: the picture that the core draws, and the box over it
//! that is clicked. The pictures lie under all boxes, in the order of the
//! objects.

use barchasb::label::{Area, Object};
use nsh_core::element::PressEvent;
use nsh_core::element::{ImageSrc, ResponderEvent};
use nsh_core::prelude::*;

use super::Canvas;
use super::motion::Shown;
use crate::motion;
use crate::objects::{ObjectType, object_name};
use crate::pictures::{Content, draw, pixels_of};
use crate::texts::texts;
use crate::ui::theme::{RADIUS_MD, RED_600, selection};
use crate::view::{NOT_PRINTED_OPACITY, pixel_box};

/// The grey around an object that is not printed.
const NOT_PRINTED_GREY: u32 = 0x525252;
/// The message of a broken object is at most this wide.
const MESSAGE_WIDTH: f32 = 224.0;

/// One picture that is in the window. The newest one lies on top, and the older
/// ones stay until it is there.
#[derive(Clone, PartialEq)]
struct Layer {
    number: u32,
    source: ImageSrc,
    /// How far the object was turned when the picture was drawn.
    rotation: i32,
}

/// Puts `element` on the box of the object, and lets it follow a drag and a turn
/// of the object.
fn on_box(canvas: Canvas, object: ReadSignal<Object>, element: View) -> View {
    let state = canvas.state;
    let id = object.with_untracked(|object| object.area().id);
    let drag = state.live.follow(id);
    let turn = canvas.turn_of(object);
    let place = computed(move || {
        let scale = canvas.layout.get().scale;
        object.with(|object| pixel_box(object.area(), scale))
    });
    element
        .absolute()
        .left(move || px(place.get()[0]))
        .top(move || px(place.get()[1]))
        .w(move || px(place.get()[2]))
        .h(move || px(place.get()[3]))
        .bind_translate_x(&drag.x)
        .bind_translate_y(&drag.y)
        .bind_rotate(&turn)
}

pub(super) fn picture(canvas: Canvas, object: ReadSignal<Object>) -> View {
    let state = canvas.state;
    let id = object.with_untracked(|object| object.area().id);
    let layers = signal(Vec::<Layer>::new());
    let content = computed(move || {
        let row = state.list.current();
        object.with(|object| state.list.content(object, row))
    });
    let size = computed(move || {
        let scale = canvas.picture_scale.get();
        object.with(|object| pixels_of(object.area(), scale))
    });

    // While one picture is drawn, only the newest one waits for its turn.
    let waiting = stored(None::<(Content, (usize, usize))>);
    let drawing = stored(false);
    // Each picture has its own number, which is its key among the layers.
    let numbers = stored(0_u32);
    let owner = Owner::current();
    effect(move || {
        waiting.replace(Some((content.get(), size.get())));
        if drawing.replace(true) {
            return;
        }
        canvas.drawing.with(|drawing| *drawing += 1);
        // It belongs to the object, not to this run of the effect, which the
        // next change ends.
        owner.run(|| {
            spawn(async move {
                while let Some((content, size)) = waiting.replace(None) {
                    let rotation = content.object.area().rotation;
                    match draw(content, size).await {
                        Ok(picture) => {
                            let number = numbers.with(|number| {
                                *number += 1;
                                *number
                            });
                            let layer = Layer {
                                number,
                                source: picture.source(),
                                rotation,
                            };
                            let shown = Shown {
                                picture,
                                source: layer.source.clone(),
                                rotation,
                            };
                            canvas.shown.with(|all| all.insert(id, shown));
                            layers.update(|layers| layers.push(layer));
                            set_error(canvas, id, None);
                        }
                        Err(message) => {
                            canvas.shown.with(|all| all.remove(&id));
                            layers.set(Vec::new());
                            set_error(canvas, id, Some(message));
                        }
                    }
                }
                drawing.replace(false);
                canvas.drawing.with(|drawing| *drawing -= 1);
            });
        });
    });
    // An error must not outlive its object: it would block printing.
    cleanup(move || {
        set_error(canvas, id, None);
        // A removed object that was still being drawn waits for nothing.
        if drawing.replace(false) {
            canvas.drawing.with(|drawing| *drawing -= 1);
        }
    });

    let element = view().pointer_events(PointerEvents::None).child(each(
        layers,
        |layer: &Layer| layer.number,
        move |layer, _| layer_image(canvas, object, layer.get_untracked(), layers),
    ));
    canvas.come_up_if_added(id, on_box(canvas, object, element))
}

/// The image of one layer. Once it is there, the older ones go.
fn layer_image(
    canvas: Canvas,
    object: ReadSignal<Object>,
    layer: Layer,
    layers: Signal<Vec<Layer>>,
) -> impl IntoElement {
    let Layer {
        number,
        source,
        rotation,
    } = layer;
    // The new picture of a turned object needs a moment. Until it is there, the
    // old one is turned with its object, so that it is never seen squeezed into
    // the new box.
    let turned = move || object.with(|object| object.area().rotation - rotation);
    let sides = move || {
        let scale = canvas.layout.get().scale;
        let [_, _, width, height] = object.with(|object| pixel_box(object.area(), scale));
        if turned() % 180 == 0 {
            (width, height, 0.0, 0.0)
        } else {
            let shift = (width - height) / 2.0;
            (height, width, shift, -shift)
        }
    };
    image(source)
        .absolute()
        .object_fit(ResizeMode::Stretch)
        .w(move || px(sides().0))
        .h(move || px(sides().1))
        .left(move || px(sides().2))
        .top(move || px(sides().3))
        .rotate(move || Radians((turned() as f32).to_radians()))
        .opacity(move || {
            if object.with(|object| object.area().not_printed) {
                NOT_PRINTED_OPACITY
            } else {
                1.0
            }
        })
        .on_load(move |_: &_| {
            layers.update(|layers| layers.retain(|layer| layer.number >= number));
        })
}

fn set_error(canvas: Canvas, id: u32, message: Option<String>) {
    let errors = canvas.state.editor.errors;
    if errors.with_untracked(|errors| errors.get(&id) == message.as_ref()) {
        return;
    }
    errors.update(|errors| match message {
        Some(message) => {
            errors.insert(id, message);
        }
        None => {
            errors.remove(&id);
        }
    });
}

/// The pictures lie in the order of the file, so a later object hides an earlier
/// one. The boxes that are clicked lie above all pictures, the smaller ones on
/// top, so that a frame does not hide what is in it. The boxes of locked objects
/// lie below all other boxes, so that a click finds them last. A broken one lies
/// above all, so that nothing covers its message.
fn layer_of(area: &Area, broken: bool) -> i32 {
    let above = if broken {
        3_000_000
    } else if area.locked {
        1_000_000
    } else {
        2_000_000
    };
    above - (area.width_mm * area.height_mm).round() as i32
}

pub(super) fn click_box(canvas: Canvas, object: ReadSignal<Object>) -> View {
    let state = canvas.state;
    let id = object.with_untracked(|object| object.area().id);
    let error = computed(move || state.editor.errors.with(|errors| errors.get(&id).cloned()));
    let selected = computed(move || state.editor.selected.with(|ids| ids.contains(&id)));
    let locked = move || object.with(|object| object.area().locked);

    let element = view()
        .outline_color(selection)
        .hover(|style| style.outline(px(1.0)))
        // A class, because a selected style would lose against the one above.
        .app_class("aria-selected:outline-[1.5px]")
        // While something is dragged over them, the others do not light up.
        .pointer_events(move || {
            let dragged_over = state
                .live
                .lifted
                .with(|ids| !ids.is_empty() && !ids.contains(&id));
            if dragged_over {
                PointerEvents::None
            } else {
                PointerEvents::Auto
            }
        })
        .cursor(move || {
            if locked() {
                Cursor::Default
            } else {
                Cursor::Move
            }
        })
        // Thin objects are easier to hit.
        .hit_slop(EdgeInsets::all(px(4.0)))
        .z_index(move || object.with(|object| layer_of(object.area(), error.with(Option::is_some))))
        .role(AccessibilityRole::Button)
        // A press selects it; Tab goes through the buttons and fields only.
        .focusable(false)
        .label(move || object.with(object_name))
        .accessibility_state(move || AccessibilityState {
            selected: selected.get(),
            ..Default::default()
        })
        .test_id(&format!("object-{id}"))
        .on_responder_grant(move |event: &ResponderEvent| {
            let object = object.get_untracked();
            canvas.press_object(&object, event);
        })
        .on_press(move |event: &PressEvent| {
            if event.clicks == 2 {
                go_into(canvas, &object.get_untracked());
            }
        })
        .child(when(
            move || object.with(|object| object.area().not_printed),
            || {
                view()
                    .absolute()
                    .inset_0()
                    .border_1()
                    .border_dashed()
                    .border_color(rgb(NOT_PRINTED_GREY))
            },
        ))
        .child(when(
            move || error.with(Option::is_some),
            move || broken(canvas, object, error),
        ));
    let element = canvas.follows_pointer(element);
    canvas.come_up_if_added(id, on_box(canvas, object, element))
}

/// A double click goes to one object inside a group, and into a text.
fn go_into(canvas: Canvas, object: &Object) {
    let is_text = ObjectType::of(object) == ObjectType::Text;
    if !is_text && object.area().group.is_none() {
        return;
    }
    let editor = canvas.state.editor;
    editor.select(vec![object.area().id]);
    editor.focus_text.set(is_text);
}

/// The red frame and the message of an object that cannot be drawn.
fn broken(canvas: Canvas, object: ReadSignal<Object>, error: Memo<Option<String>>) -> View {
    let state = canvas.state;
    // Low on the label, the message stands above the object: below it, the row
    // pager could cover it.
    let above = move || {
        let middle = object.with(|object| {
            let area = object.area();
            area.y_mm + area.height_mm / 2.0
        });
        state
            .editor
            .label
            .with(|label| middle > label.height_mm / 2.0)
    };
    let message = move || {
        let kind = object.with(ObjectType::of);
        error.with(|error| {
            let error = error.as_deref().unwrap_or_default();
            SharedString::from((texts().object_error)(kind, error))
        })
    };
    // The wrapper only gives the message room to be as wide as it needs.
    let room = view()
        .absolute()
        .left_0()
        .w(px(MESSAGE_WIDTH))
        .items_start()
        .pointer_events(PointerEvents::None)
        .style_with(move |style| {
            if above() {
                style.bottom(relative(1.0)).mb(px(6.0))
            } else {
                style.top(relative(1.0)).mt(px(6.0))
            }
        })
        .child(motion::fade_in(
            view()
                .px_2()
                .py_1()
                .rounded(px(RADIUS_MD))
                .border_1()
                .border_color(|| nsh_base::theme().border)
                .bg(|| nsh_base::theme().popover)
                .shadow_sm()
                .child(
                    text(message)
                        .direction(texts().direction)
                        .text_xs()
                        .text_color(|| nsh_base::theme().destructive),
                ),
            150.0,
        ));
    view()
        .absolute()
        .inset_0()
        .border_2()
        .border_dashed()
        .border_color(rgb(RED_600))
        .child(room)
}
