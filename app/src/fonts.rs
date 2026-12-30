//! All fonts, and the one that new texts begin with.

use std::sync::{Arc, LazyLock};

use barchasb::label::Text;
use nsh_core::prelude::*;

use crate::{commands, remembered};

const LAST_FONT: &str = "last-font";

/// The fonts do not change while the app runs, so they are asked for once. It
/// is slow the first time.
pub async fn all_fonts() -> Arc<Vec<String>> {
    static ALL: LazyLock<Arc<Vec<String>>> = LazyLock::new(|| Arc::new(commands::font_names()));
    blocking(|| ALL.clone()).await.unwrap_or_default()
}

/// Set when a new text could not have the font that was last chosen, because it
/// is not installed any more: the object and the font.
#[derive(Debug, Clone, PartialEq, Default)]
struct Missing(Option<(u32, String)>);

/// The font that the new text `id` could not have.
pub fn missing_for(id: u32) -> Option<String> {
    global::<Missing>().with(|missing| match &missing.0 {
        Some((text, font)) if *text == id => Some(font.clone()),
        _ => None,
    })
}

/// A font was chosen for a text: new texts begin with it.
pub fn remember_font(font: &str) {
    remembered::set(LAST_FONT, font);
    global::<Missing>().set(Missing(None));
}

/// Gives a new text the font that was last chosen. If it is not installed any
/// more, the text keeps the font it has, and the missing one is forgotten, so
/// that this is said once.
pub async fn give_last_font(text: &mut Text) {
    let Some(font) = remembered::get(LAST_FONT) else {
        return;
    };
    let missing = global::<Missing>();
    if all_fonts().await.contains(&font) {
        text.font = font;
    } else {
        missing.set(Missing(Some((text.area.id, font))));
        remembered::remove(LAST_FONT);
    }
}
