//! All state of the window.

use nsh_core::element::animated_value;
use nsh_core::prelude::*;

use crate::editor::Editor;
use crate::fields::Fields;
use crate::files::Files;
use crate::gestures::Live;
use crate::grid::Grid;
use crate::list::List;
use crate::recent::Recent;
use crate::unit::{self, Unit};
use crate::view::ViewScale;

/// `Copy`: closures take it as they take a signal.
#[derive(Clone, Copy)]
pub struct State {
    pub live: Live,
    pub editor: Editor,
    pub view: ViewScale,
    pub list: List,
    pub files: Files,
    /// What to do when the field that is being typed in is left.
    pub fields: Fields,
    pub unit: Signal<Unit>,
    pub grid: Grid,
    pub recent: Recent,
    /// The version of a newer release, if there is one.
    pub release: Signal<Option<String>>,
    /// How much the content of the window is seen: it fades in anew for another
    /// language or theme.
    pub fade: AnimatedValue,
}

impl State {
    pub fn new() -> State {
        let editor = Editor::new();
        State {
            live: Live::new(),
            editor,
            view: ViewScale::new(),
            list: List::new(editor),
            files: Files::new(),
            fields: Fields::new(),
            unit: signal(unit::load()),
            grid: Grid::new(),
            recent: Recent::new(),
            release: signal(None),
            fade: animated_value(1.0),
        }
    }
}

impl Default for State {
    fn default() -> Self {
        Self::new()
    }
}

/// The state of the window. Call it only while a component is built, and keep
/// what it gives.
pub fn state() -> State {
    use_context::<State>().expect("the root provides the state")
}
