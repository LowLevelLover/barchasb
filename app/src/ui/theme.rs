//! The colours and radii of the window. The colours are in `app/theme.json`:
//! the standard ones are fields of `nsh_base::theme()`, our own ones are here.

use nsh_base::theme;
use nsh_core::element::{ComponentBuilder, StyleRefinement};
use nsh_core::prelude::*;

use super::direction;

pub const RADIUS_SM: f32 = 6.0;
pub const RADIUS_MD: f32 = 8.0;
pub const RADIUS_LG: f32 = 10.0;
pub const RADIUS_XL: f32 = 14.0;

/// The red and the amber that mark what is wrong. They are the same in both
/// themes, because the label is always white.
pub const RED_600: u32 = 0xdc2626;
pub const AMBER_500: u32 = 0xf59e0b;

fn own(name: &str) -> AdaptiveColor {
    // A wrong name shows up as red.
    theme().color(name).unwrap_or(theme().destructive)
}

macro_rules! own_colors {
    ($($function:ident = $name:literal,)*) => {$(
        pub fn $function() -> AdaptiveColor {
            own($name)
        }
    )*};
}

own_colors! {
    selection = "selection",
    guide = "guide",
    desk = "desk",
    paper = "paper",
    paper_edge = "paper-edge",
    paper_ink = "paper-ink",
    neighbour = "neighbour",
    warn = "warn",
    warn_foreground = "warn-foreground",
    bad = "bad",
    bad_foreground = "bad-foreground",
    column = "column",
    column_soft = "column-soft",
}

/// `over`, `amount` of it, laid over `color`.
pub fn mix(color: AdaptiveColor, over: AdaptiveColor, amount: f32) -> AdaptiveColor {
    AdaptiveColor {
        light: color.light.blend(over.light.opacity(amount)),
        dark: color.dark.blend(over.dark.opacity(amount)),
    }
}

/// Digits of one width, so that a changing number does not move. Only left to
/// right: with tabular figures the Persian digits stand apart.
pub fn tabular_digits<E: Styled>(element: E) -> E {
    if direction() == LayoutDirection::Ltr {
        element.tabular_nums()
    } else {
        element
    }
}

/// The ring around what has the focus of the keyboard.
pub fn focus_ring<E: ComponentBuilder>(element: E) -> E {
    element.focus_visible(ring)
}

/// The look of that ring, for a view that is no component.
pub fn ring(style: StyleRefinement) -> StyleRefinement {
    style
        .border_color(|| theme().ring)
        .ring(px(3.0))
        .ring_color(|| theme().ring.opacity(0.5))
}
