//! The chosen rows as pictures of their labels. Only the cards in view exist.

use std::collections::HashMap;

use barchasb::label::{Label, Object};
use barchasb::painter::Problem;
use nsh_base::theme;
use nsh_core::element::ImageSrc;
use nsh_core::prelude::*;

use super::Print;
use crate::list::{Colour, List};
use crate::motion::{come_up, snappy, springy};
use crate::objects::ObjectType;
use crate::pictures::{Content, draw, pixels_of};
use crate::texts::texts;
use crate::ui::theme::{
    AMBER_500, RADIUS_MD, RADIUS_SM, RADIUS_XL, RED_600, bad, bad_foreground, focus_ring,
    tabular_digits, warn, warn_foreground,
};
use crate::ui::{Opt, choice, tooltip};
use crate::view::pixel_box;

/// The biggest picture of a label, in points.
const PICTURE_WIDTH: f32 = 260.0;
const PICTURE_HEIGHT: f32 = 280.0;
/// The border and padding of a card, on each side.
const FRAME: f32 = 10.0;
/// The room under the picture for the row number.
const CAPTION_HEIGHT: f32 = 28.0;
/// The room under the picture when there are also reasons to read.
const REASONS_HEIGHT: f32 = 100.0;
const GAP: f32 = 16.0;
const CARD_WIDTH: f32 = PICTURE_WIDTH + 2.0 * FRAME;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Filter {
    All,
    Problems,
}

/// What all cards share. The label cannot change while the window is open.
#[derive(Clone, Copy)]
struct Cards {
    print: Print,
    /// Points per millimetre.
    scale: f32,
    /// All cards are equally high, so the scrolling stays simple.
    height: Memo<f32>,
    /// The pictures of objects by their content, so that an object that is the
    /// same on many cards is drawn once.
    pictures: Stored<HashMap<String, Signal<Option<ImageSrc>>>>,
    /// The window's part that the pictures belong to: cards come and go.
    owner: Owner,
}

pub(super) fn preview(print: Print) -> View {
    let (width_mm, height_mm) = print
        .state
        .editor
        .label
        .with_untracked(|label| (label.width_mm, label.height_mm));
    let scale = (PICTURE_WIDTH / width_mm).min(PICTURE_HEIGHT / height_mm);
    let filter = signal(Filter::All);
    let with_problems = computed(move || {
        let mut rows = print.printed.get();
        rows.retain(|&row| colour_of(print, row).is_some());
        rows
    });
    let has_problems = computed(move || !with_problems.with(Vec::is_empty));
    // Without a problem there are no buttons to go back with, so all rows show.
    let shown = computed(move || {
        if filter.get() == Filter::Problems && has_problems.get() {
            with_problems.get()
        } else {
            print.printed.get()
        }
    });
    let cards = Cards {
        print,
        scale,
        height: computed(move || {
            let caption = if has_problems.get() {
                REASONS_HEIGHT
            } else {
                CAPTION_HEIGHT
            };
            (height_mm * scale).ceil() + caption + 2.0 * FRAME
        }),
        pictures: stored(HashMap::new()),
        owner: Owner::current(),
    };
    // How many cards stand side by side.
    let across = signal(1_usize);

    // The room at the end is for the button that closes the window. It stays as
    // high without problems, so the cards do not move when one is found.
    let header = view()
        .min_h(px(64.0))
        .flex_row()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_2()
        .p_4()
        .pe(px(56.0))
        .child(when(has_problems, move || {
            vec![
                filter_buttons(print, filter, with_problems).into_element(),
                counts(print, with_problems).into_element(),
            ]
        }));
    let rows = dynamic(move || {
        let across = across.get();
        // Another filter begins at the top.
        filter.get();
        untracked(|| {
            list(
                move || shown.with(|rows| rows.len().div_ceil(across)),
                move |at| row_of_cards(cards, shown, across, at),
            )
            .estimated_item_size(px(cards.height.get_untracked() + GAP))
            .content_padding_x(px(16.0))
            .flex_1()
            .min_h(px(0.0))
        })
    });
    view()
        .flex_1()
        .min_w(px(0.0))
        .bg(|| theme().muted)
        .on_layout(move |bounds: &Bounds<Points>| {
            let room = bounds.size.width.0 - 32.0 + GAP;
            across.set((room / (CARD_WIDTH + GAP)).floor().max(1.0) as usize);
        })
        .child(header)
        .child(rows)
}

/// The cards that stand side by side, `across` of them, at place `at` of the
/// list.
fn row_of_cards(cards: Cards, shown: Memo<Vec<usize>>, across: usize, at: Position) -> View {
    view()
        .flex_row()
        .justify_center()
        .gap(px(GAP))
        .pb(px(GAP))
        .children((0..across).map(|place| {
            let row =
                computed(move || shown.with(|rows| rows.get(at.index() * across + place).copied()));
            view().w(px(CARD_WIDTH)).child(dynamic(move || {
                row.get().map(|row| untracked(|| card(cards, row)))
            }))
        }))
}

fn filter_buttons(
    print: Print,
    filter: Signal<Filter>,
    with_problems: Memo<Vec<usize>>,
) -> impl IntoElement {
    dynamic(move || {
        let words = &texts().print;
        let all = (words.filter_all)(print.printed.with(Vec::len));
        let problems = (words.filter_problems)(with_problems.with(Vec::len));
        untracked(|| {
            choice(
                None,
                vec![
                    Opt::word(Filter::All, all),
                    Opt::word(Filter::Problems, problems),
                ],
                move || filter.get(),
                move |chosen| filter.set(chosen),
            )
        })
    })
}

/// How many rows must be fixed, and how many should be looked at.
fn counts(print: Print, with_problems: Memo<Vec<usize>>) -> View {
    let words = &texts().print;
    let red = computed(move || {
        with_problems.with(|rows| {
            rows.iter()
                .filter(|&&row| colour_of(print, row) == Some(Colour::Red))
                .count()
        })
    });
    let yellow = computed(move || with_problems.with(Vec::len) - red.get());
    let chip = |count: Memo<usize>| {
        text(move || (texts().number)(&count.get()))
            .rounded(px(RADIUS_MD))
            .px_2()
            .py(px(2.0))
    };
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .child(when(
            move || red.get() > 0,
            move || {
                vec![
                    chip(red).bg(bad).text_color(bad_foreground).into_element(),
                    text(words.must_be_fixed).into_element(),
                ]
            },
        ))
        .child(when(
            move || yellow.get() > 0,
            move || {
                vec![
                    chip(yellow)
                        .ms_2()
                        .bg(warn)
                        .text_color(warn_foreground)
                        .into_element(),
                    text(words.please_look).into_element(),
                ]
            },
        ))
}

/// The picture of the label for one row, with what is wrong with it. A press
/// shows that row on the label.
fn card(cards: Cards, row: usize) -> impl IntoElement {
    let print = cards.print;
    let colour = computed(move || colour_of(print, row));
    let reasons = computed(move || reasons(print, row));
    let label = print.state.editor.label.get_untracked();
    let hint = move || {
        let reasons = reasons.get();
        let hint = if reasons.is_empty() {
            (texts().print.show_row)(row + 1)
        } else {
            reasons.join("\n")
        };
        SharedString::from(hint)
    };
    let number = text((texts().number)(&(row + 1)))
        .rounded(px(RADIUS_MD))
        .px_2()
        .text_xs()
        .line_height(px(20.0))
        .map(tabular_digits)
        .style_with(move |s| match colour.get() {
            Some(Colour::Red) => s.bg(bad()).text_color(bad_foreground()),
            Some(Colour::Yellow) => s.bg(warn()).text_color(warn_foreground()),
            None => s.bg(theme().muted),
        });
    let why = view()
        .flex_1()
        .min_w(px(0.0))
        .child(dynamic(move || {
            let lines = reasons.get().into_iter();
            lines
                .map(|reason| text(reason).text_xs().line_height(px(20.0)))
                .collect::<Vec<_>>()
        }))
        .style_with(move |s| match colour.get() {
            Some(Colour::Red) => s.text_color(theme().destructive),
            _ => s,
        });
    let button = nsh_base::button()
        .test_id(&format!("card-{}", row + 1))
        .on_press(move || {
            // While it prints, the window stays, and the label keeps its row.
            if print.state.files.busy.get_untracked() {
                return;
            }
            print.state.list.set_current(row);
            print.state.list.full.set(false);
            print.close();
        })
        .flex_col()
        .items_center()
        .gap_2()
        .overflow_hidden()
        .rounded(px(RADIUS_XL))
        .border_2()
        .p_2()
        .w(px(CARD_WIDTH))
        .h(move || px(cards.height.get()))
        .style_with(move |s| match colour.get() {
            Some(Colour::Red) => s.border_color(theme().destructive).bg(bad().opacity(0.4)),
            Some(Colour::Yellow) => s.border_color(rgb(AMBER_500)).bg(warn().opacity(0.3)),
            None => s.border_color(theme().border).bg(theme().background),
        })
        .active(|s| s.scale(0.98))
        .child(picture_of_label(cards, &label, row))
        .child(
            view()
                .w_full()
                .flex_row()
                .items_start()
                .gap_2()
                .child(number)
                .child(why),
        );
    let button = springy(focus_ring(button), snappy());
    tooltip(come_up(button, 0.95), hint)
}

/// The label is never mirrored, and it is white in both themes.
fn picture_of_label(cards: Cards, label: &Label, row: usize) -> View {
    let print = cards.print;
    let objects = label
        .objects
        .iter()
        .filter(|object| !object.area().not_printed);
    let problems = label.objects.clone();
    let marks = dynamic(move || {
        let found = print.state.list.problems_of(row).unwrap_or_default();
        let marks = found
            .iter()
            .filter_map(|problem| mark(problem, &problems, cards.scale));
        marks.collect::<Vec<_>>()
    });
    view()
        .direction(LayoutDirection::Ltr)
        .relative()
        .flex_shrink_0()
        .overflow_hidden()
        .rounded(px(RADIUS_SM))
        .bg(rgb(0xffffff))
        .w(px(label.width_mm * cards.scale))
        .h(px(label.height_mm * cards.scale))
        .children(objects.map(|object| picture_of_object(cards, object, row)))
        .child(marks)
}

fn picture_of_object(cards: Cards, object: &Object, row: usize) -> View {
    let [x, y, width, height] = pixel_box(object.area(), cards.scale);
    let object = object.clone();
    // The values can change while the window is open: another program changed
    // the list.
    let content = computed(move || cards.print.state.list.content(&object, row));
    view()
        .absolute()
        .left(px(x))
        .top(px(y))
        .w(px(width))
        .h(px(height))
        .child(dynamic(move || {
            let content = content.get();
            let picture = untracked(|| cards.picture(content));
            picture
                .get()
                .map(|source| image(source).size_full().object_fit(ResizeMode::Stretch))
        }))
}

/// Which object a problem is about, as its place among the objects.
fn object_of(problem: &Problem) -> usize {
    let (Problem::Broken { object, .. }
    | Problem::Smaller { object, .. }
    | Problem::Overlaps { object, .. }
    | Problem::Empty { object, .. }) = problem;
    *object
}

/// Where something is wrong, on the picture of the label. Not set for an object
/// that is gone: after a change, the problems are the old ones until the check
/// is done.
fn mark(problem: &Problem, objects: &[Object], scale: f32) -> Option<View> {
    let [x, y, width, height] = pixel_box(objects.get(object_of(problem))?.area(), scale);
    let mark = view()
        .absolute()
        .left(px(x))
        .top(px(y))
        .w(px(width))
        .h(px(height))
        .border_2()
        .border_dashed();
    Some(match problem {
        Problem::Broken { .. } => mark.border_color(rgb(RED_600)).app_class(
            "bg-[repeating-linear-gradient(45deg,transparent_0_6px,rgb(220_38_38/0.2)_6px_12px)]",
        ),
        _ => mark.border_color(rgb(AMBER_500)),
    })
}

impl Cards {
    /// The picture of an object with this content, once it is drawn.
    fn picture(self, content: Content) -> Signal<Option<ImageSrc>> {
        let key = content.key();
        self.pictures.with(|pictures| {
            *pictures.entry(key).or_insert_with(|| {
                self.owner.run(|| {
                    let picture = signal(None);
                    let size = pixels_of(content.object.area(), self.scale);
                    spawn(async move {
                        // Where an object cannot be drawn, it is marked as broken.
                        if let Ok(drawn) = draw(content, size).await {
                            picture.set(Some(drawn.source()));
                        }
                    });
                    picture
                })
            })
        })
    }
}

/// A row with a wrong number of copies is red, too.
fn colour_of(print: Print, row: usize) -> Option<Colour> {
    if print.bad_copies.with(|rows| rows.contains(&row)) {
        return Some(Colour::Red);
    }
    print.state.list.colour(row)
}

/// Why a row is red or yellow. What stops the print comes first.
fn reasons(print: Print, row: usize) -> Vec<String> {
    let list = print.state.list;
    let mut reasons = Vec::new();
    if print.bad_copies.with(|rows| rows.contains(&row)) {
        reasons.push((texts().print.bad_copies)(row + 1));
    }
    let problems = list.problems_of(row).unwrap_or_default();
    let label = print.state.editor.label.get_untracked();
    let (broken, other): (Vec<_>, Vec<_>) = problems
        .iter()
        .partition(|problem| matches!(problem, Problem::Broken { .. }));
    let all = broken.into_iter().chain(other);
    reasons.extend(all.filter_map(|problem| reason(list, &label.objects, row, problem)));
    reasons
}

/// Not set for an object that is gone, as in `mark`.
fn reason(list: List, objects: &[Object], row: usize, problem: &Problem) -> Option<String> {
    let words = &texts().print;
    let kind = |object: &Object| (words.the_object)(ObjectType::of(object));
    // The columns that the object takes its value from, or else what it is.
    let name_of = |object: &Object| {
        let names = list.drawn_with(object, row).0.join(", ");
        if names.is_empty() {
            kind(object)
        } else {
            names
        }
    };
    let object = objects.get(object_of(problem))?;
    Some(match problem {
        Problem::Broken { message, .. } => (texts().object_error)(ObjectType::of(object), message),
        Problem::Smaller { from_pt, to_pt, .. } => {
            (words.smaller)(&name_of(object), tenth(*from_pt), tenth(*to_pt))
        }
        Problem::Overlaps { other, .. } => {
            let other = objects.get(*other)?;
            let other = match other {
                Object::Text(_) => name_of(other),
                _ => kind(other),
            };
            (words.overlaps)(&name_of(object), &other)
        }
        Problem::Empty { column, .. } => (words.empty)(column),
    })
}

/// One decimal is enough for a font size.
fn tenth(points: f32) -> f32 {
    (points * 10.0).round() / 10.0
}
