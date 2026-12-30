//! What happens when a field is left. The blur of a field comes later, from
//! GTK, but Undo or a key must take what was typed at once.

use std::rc::Rc;

use nsh_core::element::dismiss_keyboard;
use nsh_core::prelude::*;

use crate::state::State;
use crate::ui::popup_open;

type Leave = Rc<dyn Fn()>;

/// Keeps what to do when the field that is being typed in is left.
#[derive(Clone, Copy)]
pub struct Fields {
    leave: Stored<Option<Leave>>,
    /// Counts the fields that were entered, to tell them apart.
    entered: Stored<u64>,
    /// The button of a group that had the focus last: a radio button, or a
    /// button of a choice.
    pub(crate) in_group: Stored<Option<ElementRef>>,
    /// The window's root view. It has the focus when no field has it.
    pub root: ElementRef,
}

impl Fields {
    pub fn new() -> Self {
        Self {
            leave: stored(None),
            entered: stored(0),
            in_group: stored(None),
            root: element_ref(),
        }
    }

    /// A field has the focus now: `leave` runs when it is left. GTK can report
    /// the new field before the old one, so the old one is left here first.
    pub fn enter(&self, leave: impl Fn() + 'static) {
        self.run();
        self.entered.replace(self.ticket() + 1);
        self.leave.replace(Some(Rc::new(leave)));
    }

    /// The user is typing in a field: the keys for the objects belong to it.
    pub fn is_typing(&self) -> bool {
        self.leave.with(|leave| leave.is_some())
    }

    /// Names the field that was entered last.
    pub(crate) fn ticket(&self) -> u64 {
        self.entered.with(|count| *count)
    }

    /// The field with this ticket was left. It does nothing if `leave_field`
    /// ran before, or if another field was entered meanwhile.
    pub(crate) fn blurred(&self, ticket: u64) {
        if ticket == self.ticket() {
            self.run();
        }
    }

    /// Takes out what to do, so that it is done only once, and does it.
    fn run(&self) {
        if let Some(leave) = self.leave.replace(None) {
            leave();
        }
    }
}

impl Default for Fields {
    fn default() -> Self {
        Self::new()
    }
}

/// For the press on a switch or on a button of a choice. It leaves the field
/// that is typed in, so that the press is an undo step of its own. Without a
/// field, the focus stays where the keyboard has put it.
pub fn leave_if_typing(state: State) {
    if state.fields.is_typing() {
        leave_field(state);
    }
}

/// Leaves the field that is being typed in, if there is one: it takes what was
/// typed now, and the keys act on the label again.
pub fn leave_field(state: State) {
    state.fields.run();
    dismiss_keyboard();
    // Under a dialog, the focus stays in the dialog.
    if !popup_open() {
        state.fields.root.focus();
    }
}
