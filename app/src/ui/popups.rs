//! What comes up over the window: tooltips, menus and lists of choices.

use std::rc::Rc;

use nsh_base::{
    ButtonElement, MenuElement, MenuEvent, MenuItemElement, SelectEntry, SelectEvent, SelectGroup,
    SelectItem, ToggleElement, menu as base_menu, menu_item, theme,
};
use nsh_core::AccessibilityRole;
use nsh_core::element::{IntoTooltip, StyleRefinement};
use nsh_core::prelude::*;

use super::input::small_title;
use super::theme::{RADIUS_LG, RADIUS_MD, ring};
use super::{Icon, direction, icon};
use crate::motion::{snappy, still};

/// How many dialogs, menus and lists of choices are open now.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Popups(u32);

/// No key acts on the label while a dialog, a menu or a list of choices is open.
pub fn popup_open() -> bool {
    global::<Popups>().get_untracked().0 > 0
}

/// Counts one more open popup until the function that it gives is called.
pub(super) fn count_popup() -> impl Fn() + Copy + 'static {
    let popups = global::<Popups>();
    popups.update(|popups| popups.0 += 1);
    let counted = stored(true);
    move || {
        if counted.replace(false) {
            popups.update(|popups| popups.0 -= 1);
        }
    }
}

/// Counts an open menu or list of choices while `open` is true.
pub(crate) fn follow_popup() -> impl Fn(bool) + 'static {
    let close = stored(None::<Rc<dyn Fn()>>);
    let set = move |open: bool| {
        if let Some(close) = close.replace(None) {
            close();
        }
        if open {
            close.replace(Some(Rc::new(count_popup())));
        }
    };
    cleanup(move || set(false));
    set
}

/// What can have a tooltip.
pub trait Anchor {
    fn with_tooltip(self, bubble: impl IntoTooltip) -> Self;
}

macro_rules! anchors {
    ($($element:ty),*) => {$(
        impl Anchor for $element {
            fn with_tooltip(self, bubble: impl IntoTooltip) -> Self {
                self.tooltip(bubble)
            }
        }
    )*};
}

anchors!(View, Text, ButtonElement, ToggleElement);

/// A small dark box that says what something does, shown over it while the
/// pointer rests there.
pub fn tooltip<A: Anchor>(anchor: A, label: impl IntoReactive<SharedString> + 'static) -> A {
    let bubble = nsh_base::tooltip()
        .delay(400.0)
        .placement(Placement::Bottom)
        .direction(direction())
        .px_3()
        .py(px(6.0))
        .rounded(px(RADIUS_MD))
        .bg(|| theme().foreground)
        .max_w(px(320.0))
        .child(text(label).text_xs().text_color(|| theme().background));
    let bubble = if still() {
        bubble
    } else {
        bubble
            .transition_all()
            .ease_spring(snappy())
            .starting_style(|s: StyleRefinement| s.opacity(0.0).scale(0.95))
            .ending_style(|s: StyleRefinement| s.opacity(0.0).scale(0.95))
    };
    anchor.with_tooltip(bubble)
}

/// The card of a menu or a list: how it looks and how it comes and goes.
pub(crate) fn card(s: StyleRefinement) -> StyleRefinement {
    s.direction(direction())
        .p_1()
        .min_w(px(144.0))
        .rounded(px(RADIUS_LG))
        .bg(|| theme().popover)
        .text_color(|| theme().popover_foreground)
        .ring(px(1.0))
        .ring_color(|| theme().foreground.opacity(0.1))
        .shadow_md()
        .transition_all()
        .ease_spring(snappy())
}

/// What a card comes from and goes to.
pub(crate) fn gone(s: StyleRefinement) -> StyleRefinement {
    if still() {
        s
    } else {
        s.opacity(0.0).scale(0.95)
    }
}

/// A title inside a menu or a list.
fn heading(title: impl IntoReactive<SharedString>) -> impl IntoElement {
    small_title(title).px(px(6.0)).py_1()
}

/// One line of a menu.
pub enum MenuPart {
    Heading(SharedString),
    Item(SharedString, Rc<dyn Fn()>),
}

/// Shared frame and open-state tracking for menus.
fn menu_shell(trigger: impl IntoElement + 'static) -> MenuElement {
    let follow = follow_popup();
    base_menu()
        .offset(px(4.0))
        .popup_style(card)
        .popup_starting_style(gone)
        .popup_ending_style(gone)
        .on_open_change(move |event: &MenuEvent| {
            if let MenuEvent::OpenChange(open, _) = event {
                follow(*open);
            }
        })
        .trigger(trigger)
}

fn styled_menu_item(label: SharedString, on_select: impl Fn() + 'static) -> MenuItemElement {
    menu_item()
        .on_select(on_select)
        .px(px(6.0))
        .py_1()
        .rounded(px(RADIUS_MD))
        .text_sm()
        .hover(|s| s.bg(|| theme().accent))
        .focus(|s| s.bg(|| theme().accent))
        .accessibility_label(label)
}

/// A menu item with custom content (for example a file name and its folder).
pub fn menu_row(
    label: impl Into<SharedString>,
    on_select: impl Fn() + 'static,
    content: impl IntoElement,
) -> AnyElement {
    styled_menu_item(label.into(), on_select)
        .child(content)
        .into_element()
}

/// A menu item that acts as one choice of a group, with a check mark when chosen.
pub fn menu_radio(
    label: SharedString,
    checked: bool,
    on_select: impl Fn() + 'static,
) -> AnyElement {
    styled_menu_item(label.clone(), on_select)
        .role(AccessibilityRole::MenuItemRadio)
        .checked(Some(checked))
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(6.0))
                .child(text(label).flex_1().whitespace_nowrap())
                .child(
                    view()
                        .opacity(if checked { 1.0 } else { 0.0 })
                        .child(icon(Icon::Check)),
                ),
        )
        .into_element()
}

/// A menu whose items rebuild reactively when the underlying state changes.
pub fn dynamic_menu(
    trigger: impl IntoElement + 'static,
    items: impl Fn() -> Vec<AnyElement> + 'static,
) -> MenuElement {
    menu_shell(trigger).child(dynamic(move || view().children(items())))
}

/// A menu that opens when `trigger` is pressed. Chain `.placement(..)` for
/// another side than below.
pub fn menu(trigger: impl IntoElement + 'static, parts: Vec<MenuPart>) -> MenuElement {
    let parts = parts
        .into_iter()
        .enumerate()
        .map(|(index, part)| match part {
            // A group stands apart from the one above it.
            MenuPart::Heading(title) => view()
                .when(index > 0, |v| v.pt_2())
                .child(heading(title))
                .into_element(),
            MenuPart::Item(label, act) => styled_menu_item(label.clone(), move || act())
                .child(text(label))
                .into_element(),
        });
    menu_shell(trigger).children(parts)
}

/// The choices of a list, in parts, each with an optional title.
pub type Groups<T> = Vec<(Option<SharedString>, Vec<(T, SharedString)>)>;

/// A field that shows the chosen one of a list.
pub struct Select<T, V, D, C> {
    /// The title above it. It also names it.
    pub name: &'static str,
    /// Whether the title is shown. Without it, the name stands in the field,
    /// greyed, while nothing is chosen.
    pub title: bool,
    pub value: V,
    pub groups: Groups<T>,
    pub disabled: D,
    pub on_change: C,
}

pub fn select<T, V, D, C>(select: Select<T, V, D, C>) -> View
where
    T: Clone + PartialEq + 'static,
    V: Fn() -> T + 'static,
    D: IntoReactive<bool>,
    C: Fn(T) + 'static,
{
    let Select {
        name,
        title,
        value,
        groups,
        disabled,
        on_change,
    } = select;
    let disabled = disabled.into_reactive();
    let first_group = groups.first().and_then(|(title, _)| title.clone());
    let (items, values, names) = list_items(groups);
    let values = Rc::new(values);
    let all = values.clone();
    let value = Rc::new(value);
    let chosen = computed(move || {
        let value = value();
        all.iter().position(|one| *one == value)
    });
    let follow = follow_popup();
    // Without a title above, the empty field says what it is for.
    let empty = if title { "" } else { name };
    // As the list closes, NSH gives the focus to the button that opened it, so
    // the arrows stay with the list and do not move the object on the label.
    let control = nsh_base::select()
        .items(items)
        .value(move || chosen.get().map(|i| SharedString::from(i.to_string())))
        .disabled(move || disabled.get())
        .accessibility_label(name)
        .rounded(px(RADIUS_LG))
        .disabled_style(|s| s.opacity(0.5))
        .on_change(move |next: &Option<SharedString>| {
            if let Some(index) = next.as_ref().and_then(|next| next.parse::<usize>().ok()) {
                on_change(values[index].clone());
            }
        })
        .on_open_change(move |event: &SelectEvent| {
            if let SelectEvent::OpenChange(open, _) = event {
                follow(*open);
            }
        })
        .offset(px(4.0))
        .popup_style(card)
        .popup_starting_style(gone)
        .popup_ending_style(gone)
        .item_class("group rounded-lg focus:bg-accent focus:text-accent-foreground")
        .render_item(select_row)
        .render_group(move |group: &SelectGroup| {
            // A group stands apart from the one above it.
            view()
                .when(first_group.as_ref() != Some(&group.title), |v| v.pt_2())
                .child(heading(group.title.clone()))
        })
        .trigger(select_field(chosen, names, empty));
    view()
        .gap(px(6.0))
        .child(title.then(|| small_title(name)))
        .child(control)
}

/// The list knows its items by their place in all groups. Gives the items, and
/// for each place its value and its name.
fn list_items<T>(groups: Groups<T>) -> (Vec<SelectItem>, Vec<T>, Vec<SharedString>) {
    let mut items = Vec::new();
    let mut values = Vec::new();
    let mut names = Vec::new();
    for (group, choices) in groups {
        for (one, name) in choices {
            let mut item = SelectItem::new(values.len().to_string(), name.clone());
            if let Some(group) = &group {
                item = item.group(group.clone());
            }
            items.push(item);
            values.push(one);
            names.push(name);
        }
    }
    (items, values, names)
}

/// The field that opens the list. It shows the chosen name, else `empty`.
fn select_field(
    chosen: Memo<Option<usize>>,
    names: Vec<SharedString>,
    empty: &'static str,
) -> View {
    view()
        .h_8()
        .w_full()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(6.0))
        .ps(px(10.0))
        .pe(px(8.0))
        .rounded(px(RADIUS_LG))
        .border_1()
        .border_color(|| theme().input)
        .dark(|s| s.bg(|| theme().input.opacity(0.3)))
        .app_class("dark:hover:bg-input/50")
        // The keyboard focus is on this field, not on the view around it.
        .focus_visible(ring)
        .child(
            text(move || chosen.get().map_or(empty.into(), |i| names[i].clone()))
                .text_color(move || {
                    if chosen.get().is_some() {
                        theme().foreground
                    } else {
                        theme().muted_foreground
                    }
                })
                .text_sm()
                .number_of_lines(1)
                .flex_1(),
        )
        .child(icon(Icon::ChevronDown).text_color(|| theme().muted_foreground))
}

/// One line of the list, with a tick if it is the chosen one.
fn select_row(item: &SelectEntry) -> View {
    view()
        .flex_row()
        .items_center()
        .gap(px(6.0))
        .py_1()
        .ps(px(6.0))
        .pe_2()
        .child(
            text(item.title.clone())
                .text_sm()
                .flex_1()
                .whitespace_nowrap(),
        )
        .child(
            view()
                .app_class("opacity-0 group-selected:opacity-100")
                .child(icon(Icon::Check)),
        )
}
