//! The keys of the window.

use nsh_core::element::KeyOptions;
use nsh_core::keymap::When;
use nsh_core::prelude::*;
use nsh_core::{KeyEvent, element::View};

use crate::actions::{
    Place, delete_selected, duplicate_selected, group_selected, move_selected, order_selected,
    ungroup_selected,
};
use crate::clipboard::{copy_selected, cut_selected, paste};
use crate::files;
use crate::gestures;
use crate::groups::ids;
use crate::list;
use crate::state::State;
use crate::ui::popup_open;

/// How far the arrow keys move, without and with Shift.
const STEP_MM: f32 = 0.5;
const BIG_STEP_MM: f32 = 5.0;

/// File, print, list and zoom: these also work while the user types in a field.
/// Each keystroke with the name of its key.
const ANYWHERE: [(&str, &str); 11] = [
    ("mod+n", "n"),
    ("mod+o", "o"),
    ("mod+s", "s"),
    ("mod+shift+s", "s"),
    ("mod+p", "p"),
    ("mod+l", "l"),
    ("mod+f", "f"),
    ("mod+=", "="),
    // The `+` of a German keyboard.
    ("mod+shift+=", "+"),
    ("mod+-", "-"),
    ("mod+0", "0"),
];

/// What acts on the objects. In a field, these keys belong to it.
const OUTSIDE_FIELDS: [(&str, &str); 24] = [
    ("mod+z", "z"),
    ("mod+shift+z", "z"),
    ("mod+y", "y"),
    ("mod+d", "d"),
    ("mod+g", "g"),
    ("mod+shift+g", "g"),
    ("mod+a", "a"),
    ("mod+c", "c"),
    ("mod+x", "x"),
    ("mod+v", "v"),
    ("mod+]", "]"),
    ("mod+[", "["),
    ("pageup", "PageUp"),
    ("pagedown", "PageDown"),
    ("left", "ArrowLeft"),
    ("right", "ArrowRight"),
    ("up", "ArrowUp"),
    ("down", "ArrowDown"),
    ("shift+left", "ArrowLeft"),
    ("shift+right", "ArrowRight"),
    ("shift+up", "ArrowUp"),
    ("shift+down", "ArrowDown"),
    ("delete", "Delete"),
    ("backspace", "Backspace"),
];

/// Lets the window hear the keys. `root` is the view around all of it.
///
/// There are two ways, and both are needed. The bound keystrokes work also when
/// nothing in the window has the focus, but they do not find every key: not
/// Ctrl+Shift+Z or Ctrl+] on a Persian keyboard, and not the number pad. So the
/// root also reads the keys that no binding has taken, by their character or by
/// their place on the keyboard; it hears them only while something in the window
/// has the focus. A field keeps its keys to itself. A held key repeats.
pub fn listen(state: State, root: View) -> View {
    bind(state, &ANYWHERE, When::Always);
    bind(state, &OUTSIDE_FIELDS, When::NotEditing);
    // Escape goes on: a list of choices or a dialog closes with it.
    let escape = KeyOptions {
        when: When::NotEditing,
        pass_through: true,
        ..KeyOptions::default()
    };
    on_key_with("escape", escape, move |_| {
        press(state, "Escape", false, false);
    });
    root.element_ref(&state.fields.root)
        .focusable(true)
        .on_key_down(move |event: &KeyEvent| {
            let name = key_name(&event.key, &event.code);
            // It was passed on by its binding, which has done what it does.
            if name != "Escape" {
                press(state, &name, event.modifiers.ctrl, event.modifiers.shift);
            }
        })
}

fn bind(state: State, keys: &[(&'static str, &'static str)], when: When) {
    for &(keystroke, name) in keys {
        let options = KeyOptions {
            when,
            // A held key goes on.
            repeat: true,
            ..KeyOptions::default()
        };
        let ctrl = keystroke.starts_with("mod+");
        let shift = keystroke.contains("shift+");
        on_key_with(keystroke, options, move |_| {
            press(state, name, ctrl, shift);
        });
    }
}

/// The name of a key: a small letter also with a Persian or other keyboard.
fn key_name(key: &str, code: &str) -> String {
    let mut letters = key.chars();
    let only = letters.next().filter(|_| letters.next().is_none());
    if let Some(letter) = only.filter(char::is_ascii_alphabetic) {
        return letter.to_ascii_lowercase().to_string();
    }
    if let Some(letter) = code.strip_prefix("Key") {
        return letter.to_ascii_lowercase();
    }
    if code == "Digit0" || code == "Numpad0" {
        return "0".to_string();
    }
    // A Persian keyboard gives other letters for the two brackets. Another sign
    // stays what it is: on a German keyboard `+` is where `]` is on an English
    // one.
    let is_sign = only.is_some_and(|sign| sign.is_ascii_graphic());
    match code {
        "BracketRight" if !is_sign => "]".to_string(),
        "BracketLeft" if !is_sign => "[".to_string(),
        _ => key.to_string(),
    }
}

fn press(state: State, name: &str, ctrl: bool, shift: bool) {
    // Nothing changes under the pointer: a key waits until it is let go. Only
    // Escape stops what the pointer does.
    if state.live.pressed.get_untracked() {
        if name == "Escape" {
            gestures::cancel(state);
        }
        return;
    }
    // Nor under a dialog, a menu or a running file action.
    if state.files.dialog_open() || popup_open() || state.files.busy.get_untracked() {
        return;
    }
    if ctrl {
        match name {
            "n" => return files::ask_new_label(state),
            "o" => return files::open_label(state, None),
            "s" if shift => return files::save_as(state),
            "s" => return files::save(state),
            "p" => return files::ask_print(state),
            "l" => return list::toggle(state),
            "f" => return list::focus_search(state),
            "+" | "=" => return state.view.zoom_in(),
            "-" => return state.view.zoom_out(),
            "0" => return state.view.fit(),
            "z" if shift => return state.editor.redo(),
            "z" => return state.editor.undo(),
            "y" => return state.editor.redo(),
            _ => {}
        }
    }
    // Under a list that fills the page, nothing of the label can be seen, so no
    // key may change its objects.
    if state.list.full.get_untracked() {
        return;
    }
    if ctrl {
        match name {
            "d" => duplicate_selected(state),
            "g" if shift => ungroup_selected(state),
            "g" => group_selected(state),
            "a" => select_all(state),
            "c" => copy_selected(state),
            "x" => cut_selected(state),
            "v" => paste(state),
            "]" => order_selected(state, Place::Front),
            "[" => order_selected(state, Place::Back),
            _ => {}
        }
        return;
    }
    let step = if shift { BIG_STEP_MM } else { STEP_MM };
    match name {
        "PageUp" if state.list.has_list() => {
            let row = state.list.current();
            state.list.set_current(row.saturating_sub(1));
        }
        "PageDown" if state.list.has_list() => {
            state.list.set_current(state.list.current() + 1);
        }
        "ArrowLeft" => move_selected(state, -step, 0.0),
        "ArrowRight" => move_selected(state, step, 0.0),
        "ArrowUp" => move_selected(state, 0.0, -step),
        "ArrowDown" => move_selected(state, 0.0, step),
        "Delete" | "Backspace" => delete_selected(state),
        "Escape" => state.editor.select(Vec::new()),
        _ => {}
    }
}

/// All objects that are not locked.
fn select_all(state: State) {
    let free = state.editor.label.with_untracked(|label| {
        let objects = label.objects.iter();
        ids(objects.filter(|object| !object.area().locked))
    });
    state.editor.select(free);
}
