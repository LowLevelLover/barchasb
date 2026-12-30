//! Copy, cut and paste of objects, through the clipboard of the computer. The
//! clipboard takes what it is asked in turn, so a paste right after a copy gets
//! the copied objects.

use barchasb::label::Object;
use nsh_core::prelude::*;
use serde_json::json;

use crate::actions::{add_pasted, delete_selected};
use crate::commands::read_objects;
use crate::state::State;

fn copy(objects: &[Object]) {
    if objects.is_empty() {
        return;
    }
    // Nothing needs the answer: the text is put there all the same.
    drop(set_clipboard_text(
        json!({ "barchasb": 1, "objects": objects }).to_string(),
    ));
}

pub fn copy_selected(state: State) {
    copy(&state.editor.selected_objects());
}

/// A locked object stays on the label, so it is not copied either.
pub fn cut_selected(state: State) {
    copy(&state.editor.changeable());
    delete_selected(state);
}

pub fn paste(state: State) {
    spawn(async move {
        // It is empty when the clipboard holds no text, such as a picture.
        let text = clipboard_text().await;
        match read_objects(&text) {
            Ok(Some(objects)) if !objects.is_empty() => add_pasted(state, &objects),
            Ok(_) => {}
            Err(message) => state.files.error.set(Some(message)),
        }
    });
}
