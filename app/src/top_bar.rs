//! The slim bar on top: the file, undo, zoom, grid and print.

use std::rc::Rc;

use nsh_base::{ButtonElement, theme};
use nsh_core::element::{dark, set_color_scheme};
use nsh_core::platform::Appearance;
use nsh_core::prelude::*;
use nsh_core::{AccessibilityState, Checked};

use crate::files::{self, Naming};
use crate::motion::come_up;
use crate::recent;
use crate::state::State;
use crate::texts::{Language, language, set_language, texts};
use crate::ui::theme::{RADIUS_LG, RADIUS_MD, tabular_digits};
use crate::ui::{
    Icon, MenuPart, Variant, auto_text, button, direction, dynamic_menu, icon, menu, menu_radio,
    menu_row, narrow, tooltip,
};
use crate::{leave_field, list, list_panel::TOP_BAR, remembered, update};

pub fn top_bar(state: State) -> impl IntoElement {
    let words = &texts().top_bar;
    let busy = move || state.files.busy.get();
    view()
        .h(px(TOP_BAR))
        .flex_shrink_0()
        .flex_row()
        .items_center()
        // A narrow window has no room to spare between the buttons.
        .gap(|| px(if narrow() { 1.0 } else { 4.0 }))
        .px(|| px(if narrow() { 4.0 } else { 8.0 }))
        .border_b_1()
        .border_color(|| theme().border)
        .child(
            bar_icon_button(Icon::FilePlus, words.new)
                .disabled(busy)
                .on_press(move || files::ask_new_label(state)),
        )
        .child(open_with_recent(state))
        .child(
            bar_icon_button(Icon::Save, words.save)
                .disabled(busy)
                .on_press(move || files::save(state)),
        )
        .child(menu(
            bar_icon_button(Icon::SavePen, words.save_as).disabled(busy),
            vec![
                MenuPart::Item(
                    words.save_as_file.into(),
                    Rc::new(move || files::save_as(state)),
                ),
                MenuPart::Item(
                    words.save_as_design.into(),
                    Rc::new(move || files::ask_name(state, Naming::Design)),
                ),
            ],
        ))
        .child(divider())
        .child(undo_redo(state))
        .child(file_name(state))
        .child(newer_release(state))
        .child(zoom(state))
        .child(grid_control(state))
        .child(divider())
        .child(
            bar_button(Variant::Ghost)
                .on_press(move || other_language(state))
                .child(text(texts().other_language)),
        )
        .child(theme_button(state))
        .child(list_button(state))
        .child(tooltip(
            bar_button(Variant::Primary)
                .disabled(busy)
                .on_press(move || files::ask_print(state))
                .accessibility_label(words.print)
                .child(icon(Icon::Printer))
                .child(words_if_wide(words.print)),
            words.print_hint,
        ))
}

fn bar_height() -> Points {
    px(if narrow() { 28.0 } else { 32.0 })
}

fn bar_radius() -> Points {
    px(if narrow() { RADIUS_MD } else { RADIUS_LG })
}

/// A word button that tightens slightly in a narrow window.
fn bar_button(variant: Variant) -> ButtonElement {
    button(variant)
        .h(bar_height)
        .px(|| px(if narrow() { 6.0 } else { 10.0 }))
}

/// An icon button that shrinks from 32 to 28 points in a narrow window.
fn bar_icon_button(
    icon_kind: impl IntoReactive<Icon> + 'static,
    label: impl IntoReactive<SharedString> + 'static,
) -> ButtonElement {
    let label = label.into_reactive();
    let said = label.clone();
    tooltip(
        button(Variant::Ghost)
            .w(bar_height)
            .h(bar_height)
            .px(px(0.0))
            .rounded(bar_radius)
            .accessibility_label(move || said.get())
            .child(icon(icon_kind)),
        move || label.get(),
    )
}

/// The narrow chevron button attached to Open and Grid.
fn chevron_button(label: &'static str) -> ButtonElement {
    tooltip(
        button(Variant::Ghost)
            .w(|| px(if narrow() { 16.0 } else { 18.0 }))
            .h(bar_height)
            .px(px(0.0))
            .rounded(bar_radius)
            .accessibility_label(label)
            .child(icon(Icon::ChevronDown).size(px(12.0))),
        label,
    )
}

fn open_with_recent(state: State) -> View {
    let words = &texts().top_bar;
    let busy = move || state.files.busy.get();
    let recent_trigger = chevron_button(words.recent)
        .disabled(move || busy() || state.recent.paths.with(Vec::is_empty));
    view()
        .flex_row()
        .items_center()
        .gap(px(0.0))
        .child(
            bar_icon_button(Icon::FolderOpen, words.open)
                .disabled(busy)
                .on_press(move || files::open_label(state, None)),
        )
        .child(dynamic_menu(recent_trigger, move || {
            state
                .recent
                .paths
                .get()
                .into_iter()
                .map(|path| {
                    let (name, folder) = recent::split_path(&path);
                    let name = name.to_owned();
                    let folder = folder.to_owned();
                    let content = view()
                        .max_w(px(320.0))
                        .child(auto_text(move || name.clone()).text_sm().truncate())
                        .child((!folder.is_empty()).then(move || {
                            auto_text(move || folder.clone())
                                .text_xs()
                                .text_color(|| theme().muted_foreground)
                                .truncate()
                        }));
                    let open_path = path.clone();
                    menu_row(
                        path,
                        move || files::open_label(state, Some(open_path.clone())),
                        content,
                    )
                })
                .collect()
        }))
}

fn grid_control(state: State) -> View {
    let words = &texts().top_bar;
    let grid_on = move || state.grid.on.get();
    let toggle = bar_icon_button(Icon::Grid3x3, words.grid)
        .accessibility_state(move || AccessibilityState {
            pressed: Some(if grid_on() {
                Checked::True
            } else {
                Checked::False
            }),
            ..AccessibilityState::default()
        })
        .style_with(move |s| {
            if grid_on() {
                s.bg(theme().secondary)
            } else {
                s
            }
        })
        .on_press(move || state.grid.toggle());
    view()
        .flex_row()
        .items_center()
        .gap(px(0.0))
        .child(toggle)
        .child(dynamic_menu(chevron_button(words.grid_size), move || {
            let unit = state.unit.get();
            let current = state.grid.step.get();
            (0..crate::grid::STEPS_MM.len())
                .map(|step| {
                    let label = SharedString::from((words.grid_step)(step, unit));
                    menu_radio(label, current == step, move || state.grid.set_step(step))
                })
                .collect()
        }))
}

/// The words beside the symbol of a button. A narrow window has only the symbol.
fn words_if_wide(words: impl Into<SharedString>) -> impl IntoElement {
    let words = words.into();
    when(move || !narrow(), move || text(words.clone()))
}

/// The short line between groups of buttons.
fn divider() -> View {
    view()
        .mx(|| px(if narrow() { 1.0 } else { 4.0 }))
        .h_5()
        .w(px(1.0))
        .flex_shrink_0()
        .bg(|| theme().border)
}

fn undo_redo(state: State) -> View {
    let words = &texts().top_bar;
    // The arrows point the way the language is read: mirrored, one is the other.
    let (undo, redo) = if direction() == LayoutDirection::Rtl {
        (Icon::Redo2, Icon::Undo2)
    } else {
        (Icon::Undo2, Icon::Redo2)
    };
    view()
        .flex_row()
        .items_center()
        .gap(|| px(if narrow() { 1.0 } else { 4.0 }))
        .child(
            bar_icon_button(undo, words.undo)
                .disabled(move || !state.editor.can_undo())
                .on_press(move || {
                    leave_field(state);
                    state.editor.undo();
                }),
        )
        .child(
            bar_icon_button(redo, words.redo)
                .disabled(move || !state.editor.can_redo())
                .on_press(move || {
                    leave_field(state);
                    state.editor.redo();
                }),
        )
}

/// The name of the file, in the middle, with a dot while it has changes that are
/// not saved.
fn file_name(state: State) -> View {
    let name = move || {
        state.editor.path.with(|path| match path {
            Some(path) => path.rsplit('/').next().unwrap_or(path).to_owned(),
            None => texts().top_bar.untitled.to_owned(),
        })
    };
    view()
        .flex_1()
        .min_w(px(0.0))
        .flex_row()
        .items_center()
        .justify_center()
        .gap_2()
        // A long name is cut off and never pushes the buttons out of the window.
        .child(auto_text(name).text_sm().truncate().flex_shrink_1())
        .child(when(
            move || state.editor.unsaved(),
            || {
                tooltip(
                    come_up(view(), 0.0)
                        .size_2()
                        .flex_shrink_0()
                        .rounded_full()
                        .bg(|| theme().foreground)
                        .label(texts().top_bar.unsaved),
                    texts().top_bar.unsaved,
                )
            },
        ))
}

/// The button that opens the page of a newer release, if there is one.
fn newer_release(state: State) -> impl IntoElement {
    when(
        move || state.release.with(Option::is_some),
        move || {
            let version = state.release.get_untracked().unwrap_or_default();
            let words = &texts().top_bar;
            let name = SharedString::from((words.newer_release)(&version));
            let open = bar_button(Variant::Outline)
                .disabled(move || state.files.busy.get())
                .on_press(move || files::run(state, update::open_page()))
                .accessibility_label(name.clone())
                .child(icon(Icon::Download))
                .child(words_if_wide(name));
            come_up(view(), 1.0)
                .flex_row()
                .items_center()
                .gap(|| px(if narrow() { 1.0 } else { 4.0 }))
                .child(tooltip(open, (words.newer_release_hint)(&version)))
                .child(divider())
        },
    )
}

fn zoom(state: State) -> View {
    let words = &texts().top_bar;
    view()
        .flex_row()
        .items_center()
        .gap(|| px(if narrow() { 1.0 } else { 4.0 }))
        .child(
            bar_icon_button(Icon::ZoomOut, words.zoom_out).on_press(move || state.view.zoom_out()),
        )
        .child(
            text(move || (words.zoom)(state.view.percent()))
                .w(|| px(if narrow() { 40.0 } else { 48.0 }))
                .text_center()
                .text_xs()
                .map(tabular_digits),
        )
        .child(bar_icon_button(Icon::ZoomIn, words.zoom_in).on_press(move || state.view.zoom_in()))
        .child(bar_icon_button(Icon::Maximize, words.fit).on_press(move || state.view.fit()))
}

fn other_language(state: State) {
    leave_field(state);
    let next = match language() {
        Language::English => Language::Persian,
        Language::Persian => Language::English,
    };
    remembered::set("language", next.code());
    set_language(next);
    crate::fade_anew(state);
}

fn theme_button(state: State) -> impl IntoElement {
    let words = &texts().top_bar;
    let toggle = move || {
        let next = if untracked(dark) {
            ("light", Appearance::Light)
        } else {
            ("dark", Appearance::Dark)
        };
        remembered::set("theme", next.0);
        set_color_scheme(next.1);
        crate::fade_anew(state);
    };
    bar_icon_button(
        move || if dark() { Icon::Sun } else { Icon::Moon },
        move || {
            if dark() {
                words.light_theme
            } else {
                words.dark_theme
            }
        },
    )
    .on_press(toggle)
}

fn list_button(state: State) -> impl IntoElement {
    let words = &texts().top_bar;
    let open = move || state.list.open.get();
    // The colours of an outline button, or filled while the list is shown. Both
    // are set here: the dark colours of the outline variant would win otherwise.
    let button = bar_button(Variant::Ghost)
        .on_press(move || list::toggle(state))
        .accessibility_state(move || AccessibilityState {
            pressed: Some(if open() {
                Checked::True
            } else {
                Checked::False
            }),
            ..AccessibilityState::default()
        })
        .style_with(move |s| {
            if open() {
                s.bg(theme().secondary)
            } else if dark() {
                s.bg(theme().input.opacity(0.3)).border_color(theme().input)
            } else {
                s.bg(theme().background).border_color(theme().border)
            }
        })
        .accessibility_label(words.list)
        .child(icon(Icon::Table))
        .child(words_if_wide(words.list));
    tooltip(button, words.list_hint)
}
