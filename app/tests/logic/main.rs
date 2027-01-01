//! The logic of the window, without what it draws.

#[path = "../common/mod.rs"]
#[allow(dead_code)] // Not every test program needs all of it.
mod common;

/// Nothing is asked for a newer release.
const LATEST: &str = "";
const PRINTERS: &str = "Test_printer";

mod actions;
mod commands;
mod editor;
mod geometry;
mod groups;
mod helpers;
mod persian;
mod print_order;
mod recent;
mod unit;
