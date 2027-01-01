//! The fields to type in.

use std::rc::Rc;

use nsh_base::{Slider, SliderApi, SliderElement, SliderValue, slider, theme};
use nsh_core::element::{Input, input};
use nsh_core::prelude::*;
use nsh_core::text_edit::pasted;
use nsh_core::{TouchEvent, TouchPhase};

use super::theme::{RADIUS_LG, ring, tabular_digits};
use super::{direction, focus_at_first_layout};
use crate::fields::leave_if_typing;
use crate::numbers::{parse_number, show_number};
use crate::state::state;
use crate::texts::texts;
use crate::unit;

/// A line of text to type in. `on_change` gets the text after every key.
pub fn text_field(
    value: impl Fn() -> String + 'static,
    on_change: impl Fn(&str) + 'static,
) -> TextField {
    TextField {
        value: Rc::new(value),
        on_change: Box::new(on_change),
        placeholder: String::new().into_reactive(),
        label: None,
        max_length: None,
        ltr: false,
        mono: false,
        area: false,
        auto_focus: false,
        element_ref: None,
        on_enter: None,
        on_focus: None,
        on_blur: None,
    }
}

pub struct TextField {
    value: Rc<dyn Fn() -> String>,
    on_change: Box<dyn Fn(&str)>,
    placeholder: Reactive<String>,
    label: Option<Reactive<SharedString>>,
    max_length: Option<u32>,
    ltr: bool,
    mono: bool,
    area: bool,
    auto_focus: bool,
    element_ref: Option<ElementRef>,
    on_enter: Option<Box<dyn Fn()>>,
    on_focus: Option<Box<dyn Fn()>>,
    on_blur: Option<Box<dyn Fn()>>,
}

impl TextField {
    pub fn placeholder(mut self, placeholder: impl IntoReactive<String>) -> Self {
        self.placeholder = placeholder.into_reactive();
        self
    }

    /// What screen readers and tests call the field: the title above it.
    pub fn label(mut self, label: impl IntoReactive<SharedString>) -> Self {
        self.label = Some(label.into_reactive());
        self
    }

    pub fn max_length(mut self, max_length: u32) -> Self {
        self.max_length = Some(max_length);
        self
    }

    /// Written from left to right also in the Persian window: numbers, code.
    pub fn ltr(mut self) -> Self {
        self.ltr = true;
        self
    }

    pub fn mono(mut self) -> Self {
        self.mono = true;
        self
    }

    /// Several lines. Enter starts a new one.
    pub fn area(mut self) -> Self {
        self.area = true;
        self
    }

    pub fn auto_focus(mut self, auto_focus: bool) -> Self {
        self.auto_focus = auto_focus;
        self
    }

    pub fn element_ref(mut self, element_ref: &ElementRef) -> Self {
        self.element_ref = Some(*element_ref);
        self
    }

    pub fn on_enter(mut self, on_enter: impl Fn() + 'static) -> Self {
        self.on_enter = Some(Box::new(on_enter));
        self
    }

    /// The field got the focus. To do something when it is left, call
    /// `state.fields.enter` here.
    pub fn on_focus(mut self, on_focus: impl Fn() + 'static) -> Self {
        self.on_focus = Some(Box::new(on_focus));
        self
    }

    /// The field lost the focus. All that was typed in it has been reported.
    pub fn on_blur(mut self, on_blur: impl Fn() + 'static) -> Self {
        self.on_blur = Some(Box::new(on_blur));
        self
    }
}

impl IntoElement for TextField {
    fn into_element(self) -> AnyElement {
        let fields = state().fields;
        let ticket = stored(0);
        let (on_focus, on_blur) = (self.on_focus, self.on_blur);
        let (value, on_change) = (self.value, self.on_change);
        let typed = value.clone();
        let area = self.area;
        let mut field = styled_input()
            .value(move || value())
            // A pasted line break must not get into a one-line field: a scanner
            // would send it as Enter.
            .on_change(move |text: &str| on_change(&pasted(text, area)))
            .placeholder(self.placeholder)
            .on_focus(move || {
                // The keys know by this that the user is typing. A field with
                // something to do when it is left enters itself again.
                fields.enter(|| {});
                if let Some(on_focus) = &on_focus {
                    on_focus();
                }
                ticket.replace(fields.ticket());
            })
            .on_blur(move || {
                fields.blurred(ticket.with(|t| *t));
                if let Some(on_blur) = &on_blur {
                    on_blur();
                }
            });
        // A field that goes away with the cursor in it is left as well.
        cleanup(move || fields.blurred(ticket.with(|t| *t)));

        if self.ltr {
            field = field.direction(LayoutDirection::Ltr);
            if direction() == LayoutDirection::Rtl {
                field = field.text_right();
            }
        } else {
            field = start_aligned(field, move || typed());
        }
        if self.mono {
            field = field.font_family("monospace");
        }
        if let Some(label) = self.label {
            field = field.label(move || label.get());
        }
        if let Some(max_length) = self.max_length {
            field = field.max_length(max_length);
        }
        let at = self.element_ref.unwrap_or_else(element_ref);
        field = field.element_ref(&at);
        if self.auto_focus {
            field = field.on_layout(focus_at_first_layout(at));
        }
        if self.area {
            // It grows with its text. With a least height it would be made smaller
            // again in a full panel, so it must not shrink. GTK draws a line of
            // the font 22 points high, so it is measured with that too.
            field = field
                .multiline(true)
                .min_h(px(64.0))
                .flex_shrink_0()
                .py_2()
                .line_height(px(22.0));
        } else {
            field = field.h_8().submit_behavior(SubmitBehavior::Submit);
        }
        if let Some(on_enter) = self.on_enter {
            field = field.on_submit(move |_: &str| on_enter());
        }
        field.into_element()
    }
}

/// Writes a field the way of the text in it: from the right if its first letter
/// is Persian or Arabic.
pub fn start_aligned(field: Input, value: impl Fn() -> String + 'static) -> Input {
    let right_to_left = computed(move || is_right_to_left(&value()));
    field
        .direction(move || {
            if right_to_left.get() {
                LayoutDirection::Rtl
            } else {
                LayoutDirection::Ltr
            }
        })
        .style_with(move |s| {
            // NSH turns the automatic alignment around twice in a right-to-left
            // field, so its text would stand on the left.
            if right_to_left.get() {
                s.text_left()
            } else {
                s
            }
        })
}

/// A text written the way of its own letters: names, values and files can be in
/// either language.
pub fn auto_text(value: impl Fn() -> String + 'static) -> Text {
    let value = computed(value);
    let right_to_left = computed(move || value.with(|value| is_right_to_left(value)));
    text(move || value.get()).direction(move || {
        if right_to_left.get() {
            LayoutDirection::Rtl
        } else {
            LayoutDirection::Ltr
        }
    })
}

/// Whether the first letter is one of a right-to-left script: Hebrew, Arabic and
/// their presentation forms.
fn is_right_to_left(text: &str) -> bool {
    let first = text.chars().find(|c| c.is_alphabetic());
    first.is_some_and(|c| matches!(c, '\u{590}'..='\u{8FF}' | '\u{FB1D}'..='\u{FEFC}'))
}

/// The look that all fields have.
fn styled_input() -> Input {
    input()
        // NSH gives a field no role by itself, so the tests would not find it.
        .role(AccessibilityRole::Textbox)
        .w_full()
        .min_w(px(0.0))
        .px(px(10.0))
        .rounded(px(RADIUS_LG))
        .border_1()
        .border_color(|| theme().input)
        .dark(|s| s.bg(|| theme().input.opacity(0.3)))
        .text_sm()
        .placeholder_color(|| color(theme().muted_foreground))
        .caret_color(|| color(theme().foreground))
        .disabled_style(|s| s.opacity(0.5))
        .focus(ring)
}

/// The small grey title over a field.
pub fn label_above(text_above: impl IntoReactive<SharedString>, content: impl IntoElement) -> View {
    view()
        .gap(px(6.0))
        .child(small_title(text_above))
        .child(content)
}

/// The small grey text of a title.
pub fn small_title(title: impl IntoReactive<SharedString>) -> Text {
    text(title)
        .text_xs()
        .text_color(|| theme().muted_foreground)
}

/// A field for a number with its title. It takes effect when the field is left;
/// Enter leaves it.
pub struct NumberField<V, C> {
    pub label: &'static str,
    pub value: V,
    pub min: f32,
    pub max: f32,
    pub length: bool,
    pub on_change: C,
}

pub fn number_field<V, C>(field: NumberField<V, C>) -> View
where
    V: Fn() -> f32 + 'static,
    C: Fn(f32) + 'static,
{
    number_field_with(field, false, || {})
}

/// A number field of a form. With `auto_focus` it begins with the focus and its
/// number selected. `on_enter` runs after Enter has taken the number.
pub fn number_field_with<V, C>(
    field: NumberField<V, C>,
    auto_focus: bool,
    on_enter: impl Fn() + 'static,
) -> View
where
    V: Fn() -> f32 + 'static,
    C: Fn(f32) + 'static,
{
    let NumberField {
        label,
        value,
        min,
        max,
        length,
        on_change,
    } = field;
    let state = state();
    let title = move || {
        if length {
            SharedString::from((texts().with_unit)(label, state.unit.get()))
        } else {
            SharedString::from(label)
        }
    };
    let value = Rc::new(value);
    let shown = {
        let value = value.clone();
        move || {
            if length {
                unit::shown(value(), state.unit.get())
            } else {
                show_number(f64::from(value()))
            }
        }
    };
    // What is in the field: the value, until the user types.
    let typed = signal(shown.clone()());
    {
        let shown = shown.clone();
        effect(move || typed.set(shown()));
    }
    let input = element_ref();
    let commit = Rc::new(move || {
        let before = untracked(&shown);
        let text = typed.get_untracked();
        if let Some(number) = parse_number(&text)
            && text != before
        {
            let raw = if length {
                unit::to_mm(number, state.unit.get_untracked())
            } else {
                number as f32
            };
            on_change(raw.clamp(min, max));
        }
        // The label may have corrected the number, or it was none: show what holds now.
        typed.set(untracked(&shown));
        // GTK goes on to show the selection of a field that was left.
        input.set_selection(0, 0);
    });
    // The number is selected only for the focus at the start.
    let select_once = stored(auto_focus);
    let commit_late = commit.clone();
    label_above(
        title,
        text_field(move || typed.get(), move |text| typed.set(text.to_owned()))
            .ltr()
            .label(title)
            .element_ref(&input)
            .auto_focus(auto_focus)
            .on_focus(move || {
                let commit = commit.clone();
                state.fields.enter(move || commit());
                if select_once.replace(false) {
                    input.set_selection(0, u32::MAX);
                }
            })
            // NSH can report the last letters only now, when the next field has
            // already left this one. A second commit of the same text does nothing.
            .on_blur(move || commit_late())
            .on_enter(move || {
                crate::leave_field(state);
                on_enter();
            }),
    )
}

/// A slider for a number that is found by looking. It takes effect at once.
/// `on_start` comes before the first change of a pull, `on_end` after the last.
pub struct SliderField<V, S, C, E> {
    pub label: &'static str,
    pub value: V,
    pub min: i32,
    pub max: i32,
    pub step: i32,
    pub on_start: S,
    pub on_change: C,
    pub on_end: E,
}

pub fn slider_field<V, S, C, E>(field: SliderField<V, S, C, E>) -> View
where
    V: Fn() -> i32 + 'static,
    S: Fn() + 'static,
    C: Fn(i32) + 'static,
    E: Fn() + 'static,
{
    let SliderField {
        label,
        value,
        min,
        max,
        step,
        on_start,
        on_change,
        on_end,
    } = field;
    let value = Rc::new(value);
    let shown = value.clone();
    let pulled = value.clone();
    let pulling = stored(false);
    // Ends the step of a pull. NSH says nothing for a slider that goes away
    // while it is held, so the cleanup ends it then.
    let end = Rc::new(move || {
        if pulling.replace(false) {
            on_end();
        }
    });
    cleanup({
        let end = end.clone();
        move || end()
    });
    let state = state();
    let control = component_ref::<Slider>();
    let focus = move || {
        if let Some(slider) = control.api::<SliderApi>() {
            slider.focus(None);
        }
    };
    view()
        .gap(px(6.0))
        // A press gives the focus, so that the arrows move the slider.
        .on_touch(move |touch: &TouchEvent| {
            if touch.phase == TouchPhase::Start {
                focus();
            }
        })
        .child(title_and_number(label, move || shown()))
        .child(
            slider_look(slider())
                .component_ref(&control)
                .value(move || Some(SliderValue::Single(f64::from(value()))))
                .min(f64::from(min))
                .max(f64::from(max))
                .step(f64::from(step))
                .accessibility_label(label)
                .on_change(move |next: &SliderValue| {
                    let SliderValue::Single(next) = *next else {
                        return;
                    };
                    let next = next.round() as i32;
                    if !pulling.with(|pulling| *pulling) {
                        pulling.replace(true);
                        leave_if_typing(state);
                        // Leaving a field moved the focus.
                        focus();
                        on_start();
                    }
                    if next != untracked(|| pulled()) {
                        on_change(next);
                    }
                })
                .on_change_end(move |_: &SliderValue| end()),
        )
}

/// The title of a slider, with its number at the other end.
fn title_and_number(label: &'static str, number: impl Fn() -> i32 + 'static) -> View {
    view()
        .flex_row()
        .justify_between()
        .child(small_title(label))
        .child(
            small_title(move || (texts().number)(&number()))
                .direction(LayoutDirection::Ltr)
                .map(tabular_digits),
        )
}

fn slider_look(slider: SliderElement) -> SliderElement {
    slider
        .track_style(|s| s.h_1().w_full().rounded_full().bg(|| theme().input))
        .range_style(|s| s.h_full().rounded_full().bg(|| theme().primary))
        .thumb_style(|s| {
            s.size(px(14.0))
                .rounded_full()
                .border_1()
                .border_color(|| theme().ring)
                .bg(rgb(0xffffff))
        })
        .thumb_class(
            "hover:ring-3 hover:ring-ring/50 focus-visible:ring-3 \
             focus-visible:ring-ring/50",
        )
        .w_full()
        .py(px(6.0))
}
