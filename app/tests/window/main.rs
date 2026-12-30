//! The window, run without a screen: what a user can press, type and read. What
//! needs a picture, a real pointer or a real keyboard is in
//! `app/tests/real_window.py`.

#[path = "../common/mod.rs"]
#[allow(dead_code)] // Not every test program needs all of it.
mod common;

/// Nothing is asked for a newer release.
const LATEST: &str = "";
const PRINTERS: &str = "Test_printer\nSecond_printer";

mod canvas;
mod files;
mod focus;
mod helpers;
mod list;
mod new_label;
mod print;
mod printer;
mod reader;
mod settings;
mod small;
mod window;
