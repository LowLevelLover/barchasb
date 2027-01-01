//! The window for a new label: the sizes on one side, the designs on the other.

mod cards;
pub mod sizes;

use barchasb::designs::Design;
use nsh_base::theme;
use nsh_core::prelude::*;

use self::sizes::{OwnSize, common_sizes, delete_size, last_size, own_sizes};
use crate::commands::{self, in_background};
use crate::files;
use crate::geometry::keep_inside;
use crate::leave_field;
use crate::objects::{Size, empty_label};
use crate::state::{State, state};
use crate::texts::{language, texts};
use crate::ui::{
    Dialog, DialogSize, Icon, NumberField, Variant, button, dialog, dialog_footer, error_text,
    focus_at_first_layout, focused_first, icon_button, number_field_with, scroll_area, small_title,
    tooltip,
};

/// What the parts of the window share.
#[derive(Clone, Copy)]
struct NewLabel {
    state: State,
    /// The size in the fields, for an empty label.
    size: Signal<Size>,
    sizes: Signal<Vec<OwnSize>>,
    designs: Signal<Vec<Design>>,
    /// The name of the design that the user is asked about.
    to_delete: Signal<Option<String>>,
    error: Signal<Option<String>>,
    /// The card of the empty label. Enter on it makes the label.
    empty_card: ElementRef,
    /// The window's own: what runs for it stops when it closes.
    owner: Owner,
}

pub fn new_label_dialog() -> impl IntoElement {
    let state = state();
    when(
        move || state.files.new_label_open.get(),
        move || window(state),
    )
}

fn window(state: State) -> Vec<AnyElement> {
    let new = NewLabel {
        state,
        size: signal(last_size()),
        sizes: signal(own_sizes()),
        designs: signal(Vec::new()),
        to_delete: signal(None),
        error: signal(None),
        empty_card: element_ref(),
        owner: Owner::current(),
    };
    new.read_designs();
    // While a design is being opened, the window stays.
    let on_close = move || {
        if !state.files.busy.get_untracked() {
            state.files.new_label_open.set(false);
        }
    };
    let main = dialog(
        Dialog {
            title: None,
            name: Some(texts().new_label.title.into()),
            description: None,
            on_close,
            close_button: true,
            size: DialogSize::Full(1120.0),
        },
        view()
            .flex_row()
            .flex_1()
            .min_h(px(0.0))
            .child(size_side(new))
            .child(design_side(new)),
    );
    let question = when(
        move || new.to_delete.with(Option::is_some),
        move || delete_question(new),
    );
    vec![main.into_element(), question.into_element()]
}

fn size_side(new: NewLabel) -> View {
    let words = &texts().new_label;
    let title = text(words.title)
        .role(AccessibilityRole::Header)
        .p_4()
        .pb_0()
        .text_base()
        .line_height(px(16.0));
    let own = when(
        move || !new.sizes.with(Vec::is_empty),
        move || {
            view()
                .gap(px(6.0))
                .child(small_title(words.own_sizes))
                .child(each(
                    new.sizes,
                    |own: &OwnSize| own.name.clone(),
                    move |own, _| own_size(new, own),
                ))
        },
    );
    let common = view()
        .gap(px(6.0))
        .child(small_title(words.common_sizes))
        .child(
            view()
                .grid()
                .grid_cols(2)
                .gap(px(6.0))
                .children(common_sizes().map(|size| {
                    button(Variant::Outline)
                        .direction(LayoutDirection::Ltr)
                        .on_press(move || new.pick(size))
                        .child(text(move || {
                            (words.size)(size.width_mm, size.height_mm, new.state.unit.get())
                        }))
                })),
        );
    // In a low window the form scrolls with the sizes, or it would hide them.
    let low = || nsh_core::prelude::window().height.0 < 480.0;
    view()
        .w(px(288.0))
        .flex_shrink_0()
        .border_e(px(1.0))
        .border_color(|| theme().border)
        .child(title)
        .child(
            scroll_area().flex_1().min_h(px(0.0)).child(
                view()
                    .child(view().p_4().gap_4().child(own).child(common))
                    .child(when(low, move || size_fields(new, true))),
            ),
        )
        .child(when(move || !low(), move || size_fields(new, false)))
}

fn own_size(new: NewLabel, own: ReadSignal<OwnSize>) -> View {
    let words = &texts().new_label;
    let name = own.get_untracked().name;
    let choose = button(Variant::Outline)
        .flex_1()
        .min_w(px(0.0))
        .justify_between()
        .on_press(move || new.pick(own.get_untracked().size))
        .child(text(name.clone()).truncate().flex_shrink_1())
        .child(
            text(move || {
                let size = own.get().size;
                (words.size)(size.width_mm, size.height_mm, new.state.unit.get())
            })
            .direction(LayoutDirection::Ltr)
            .text_color(|| theme().muted_foreground),
        );
    let delete_name = name.clone();
    let delete = icon_button(Icon::Trash2, SharedString::from((words.delete_size)(&name)))
        .on_press(move || {
            delete_size(&delete_name);
            new.sizes.set(own_sizes());
        });
    view()
        .flex_row()
        .items_center()
        .gap_1()
        .child(tooltip(choose, SharedString::from(name)))
        .child(delete)
}

/// Width, height and gap, under the sizes.
fn size_fields(new: NewLabel, low: bool) -> View {
    let words = &texts().settings;
    let create = move || new.create();
    // Another width or height is another size, which is not turned.
    let width = NumberField {
        label: words.width,
        value: move || new.size.get().width_mm,
        min: f32::MIN,
        max: f32::MAX,
        length: true,
        on_change: move |width_mm| {
            let size = new.size.get_untracked();
            new.choose(Size {
                width_mm,
                rotation: 0,
                ..size
            });
        },
    };
    let height = NumberField {
        label: words.height,
        value: move || new.size.get().height_mm,
        min: f32::MIN,
        max: f32::MAX,
        length: true,
        on_change: move |height_mm| {
            let size = new.size.get_untracked();
            new.choose(Size {
                height_mm,
                rotation: 0,
                ..size
            });
        },
    };
    let gap = NumberField {
        label: words.gap,
        value: move || new.size.get().gap_mm,
        min: f32::MIN,
        max: f32::MAX,
        length: true,
        on_change: move |gap_mm| {
            let size = new.size.get_untracked();
            new.choose(Size { gap_mm, ..size });
        },
    };
    view()
        // In a low window the width is scrolled out of sight: the card of the
        // empty label begins with the focus there.
        .when(low, |form| {
            form.on_layout(focus_at_first_layout(new.empty_card))
        })
        .gap_2()
        .border_t_1()
        .border_color(|| theme().border)
        .p_4()
        .child(
            view()
                .grid()
                .grid_cols(2)
                .gap_2()
                .items_end()
                // The width begins with the focus: a new size can be typed at once.
                .child(number_field_with(width, !low, create))
                .child(number_field_with(height, false, create))
                .child(number_field_with(gap, false, create)),
        )
        .child(
            text(texts().new_label.measure)
                .text_xs()
                .text_color(|| theme().muted_foreground),
        )
}

fn design_side(new: NewLabel) -> View {
    // Of the ready-made designs, only those in the language of the window.
    let shown = computed(move || {
        let ending = format!(".{}", language().code());
        let mut designs = new.designs.get();
        designs.retain(|design| design.own || design.name.ends_with(&ending));
        designs
    });
    let error = error_text(move || new.error.get().map(|error| (texts().message)(&error)));
    let grid = view()
        .grid()
        .grid_template_columns("repeat(auto-fill, 176px)")
        .justify_center()
        .gap_4()
        .child(cards::empty_card(new))
        .child(each(
            shown,
            |design: &Design| (design.own, design.name.clone()),
            move |design, _| cards::design_card(new, design.get_untracked()),
        ));
    // The room at the top is for the button that closes the window. It does not
    // scroll, so the button never lies over a card.
    view()
        .flex_1()
        .min_w(px(0.0))
        .pt(px(44.0))
        .bg(|| theme().muted)
        .child(
            scroll_area()
                .flex_1()
                .min_h(px(0.0))
                .child(view().p_4().pt_1().gap_4().child(error).child(grid)),
        )
}

/// Asks before a design of the user is deleted. Escape and a press beside it
/// mean Cancel.
fn delete_question(new: NewLabel) -> impl IntoElement {
    let words = &texts().new_label;
    let name = new.to_delete.get_untracked().unwrap_or_default();
    let cancel = move || new.to_delete.set(None);
    let title = (words.delete_question)(&name);
    let buttons = dialog_footer(vec![
        focused_first(button(Variant::Outline))
            .on_press(cancel)
            .child(text(words.cancel))
            .into_element(),
        button(Variant::Destructive)
            .on_press(move || new.delete_design(name.clone()))
            .child(text(words.delete))
            .into_element(),
    ]);
    dialog(
        Dialog {
            title: Some(title.into()),
            name: None,
            description: Some(words.delete_body.into()),
            on_close: cancel,
            close_button: false,
            size: DialogSize::SMALL,
        },
        buttons,
    )
}

impl NewLabel {
    fn read_designs(self) {
        spawn(async move {
            match in_background(commands::designs).await {
                Ok(designs) => self.designs.set(designs),
                Err(message) => self.error.set(Some(message)),
            }
        });
    }

    fn delete_design(self, name: String) {
        self.error.set(None);
        // Not the question's own task: that would end as the question closes.
        self.owner.run(|| {
            spawn(async move {
                let deleted = in_background(move || commands::delete_design(&name)).await;
                if let Err(message) = deleted {
                    self.error.set(Some(message));
                }
                // Also after an error: another program may have deleted it.
                self.read_designs();
            })
        });
        self.to_delete.set(None);
    }

    /// Takes a size into the fields, corrected as in the settings of the label.
    fn choose(self, size: Size) {
        let mut label = empty_label(size);
        keep_inside(&mut label);
        self.size.set(Size::of(&label));
    }

    /// For the buttons of the sizes.
    fn pick(self, size: Size) {
        // A number that is still being typed must not come after the chosen size.
        leave_field(self.state);
        self.choose(size);
        // Enter then makes the label.
        self.empty_card.focus();
    }

    fn create(self) {
        // A number that is still being typed is taken first.
        leave_field(self.state);
        files::new_label(self.state, self.size.get_untracked());
    }
}
