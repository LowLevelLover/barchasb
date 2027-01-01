//! The designer window as a library, so that the tests can run it.

pub mod actions;
mod add_bar;
mod canvas;
mod clipboard;
pub mod commands;
mod dialogs;
mod editor;
mod fields;
mod files;
mod fonts;
pub mod geometry;
mod gestures;
pub mod grid;
mod groups;
mod keys;
mod list;
mod list_panel;
mod motion;
mod new_label;
pub mod numbers;
pub mod objects;
mod pictures;
pub mod print;
pub mod recent;
mod remembered;
mod settings;
mod state;
pub mod texts;
mod top_bar;
mod ui;
pub mod unit;
mod update;
mod view;

pub(crate) use fields::leave_field;
pub use state::State;

use nsh_core::desktop::WindowAttributes;
use nsh_core::element::Root;
use nsh_core::element::desktop::{current_window, window as app_window};
use nsh_core::element::set_color_scheme;
use nsh_core::geometry::size;
use nsh_core::platform::Appearance;
use nsh_core::prelude::*;

use crate::texts::{Language, language, set_language};
use crate::ui::theme::desk;

/// Names the window for the system, and the folder of what it remembers.
pub const APP_ID: &str = "org.barchasb.designer";
pub const TITLE: &str = "Barchasb";
pub const SIZE: (i32, i32) = (1280, 800);
// A tiling desktop gives any size, and down to this one everything can be reached.
const MIN_SIZE: (f32, f32) = (640.0, 360.0);

/// The window, ready to be run by the program and by the tests. `first_file`
/// is the label to open at the start.
pub fn root(first_file: Option<String>) -> Root {
    let theme =
        nsh_base::Theme::from_json(include_str!("../theme.json")).expect("app/theme.json is valid");
    Root::new::<App>(move || AppProps {
        first_file: first_file.clone().into(),
    })
    .app_id(APP_ID)
    .tokens(theme.into_tokens())
    .font(include_bytes!("../../assets/fonts/Dastkhat-Regular.ttf").as_slice())
    .font(include_bytes!("../../assets/fonts/Dastkhat-Bold.ttf").as_slice())
}

#[derive(Clone, PartialEq, Props)]
pub struct AppProps {
    /// The label to open at the start.
    pub first_file: Prop<Option<String>>,
}

#[component]
pub fn App(props: AppProps) -> impl IntoElement {
    apply_choices();
    let state = State::new();
    provide_context(state);

    list::watch(state);
    if let Some(path) = props.first_file.get_untracked() {
        files::open_first(state, path);
    }
    spawn(async move {
        state.release.set(update::newer_release().await);
    });

    let mut attributes = WindowAttributes::default();
    attributes.min_size = Some(Some(size(px(MIN_SIZE.0), px(MIN_SIZE.1))));
    // Closing asks first about changes that are not saved.
    attributes.close_on_press = Some(false);

    app_window()
        .id("main")
        .title(TITLE.to_owned())
        .default_size(size(px(SIZE.0 as f32), px(SIZE.1 as f32)))
        .attributes(attributes)
        .content(move || content(state))
}

/// The language and the theme that the user has chosen. Before there is a
/// choice, the window follows the system.
fn apply_choices() {
    let code = remembered::get("language").unwrap_or_else(|| locale().as_str().to_owned());
    set_language(Language::from_code(&code));
    if let Some(theme) = remembered::get("theme") {
        let appearance = if theme == "dark" {
            Appearance::Dark
        } else {
            Appearance::Light
        };
        set_color_scheme(appearance);
    }
}

/// What is in the window.
fn content(state: State) -> View {
    let window = current_window();
    window.clone().on_close_press(move |_| {
        let window = window.clone();
        files::ask_close(state, move || window.close());
    });
    let root = view()
        .flex_1()
        .min_h(px(0.0))
        .bg(|| nsh_base::theme().background)
        .text_color(|| nsh_base::theme().foreground)
        .text_base()
        .direction(ui::direction)
        .bind_opacity(&state.fade)
        // Made anew for another language. The label, the list and what is
        // selected are not kept in here, so they stay.
        .child(dynamic(move || {
            language();
            untracked(|| layout(state))
        }));
    keys::listen(state, root)
}

/// The bar on top; under it the tools, the label and its settings, and over them
/// the list.
fn layout(state: State) -> View {
    let label = view()
        .relative()
        .flex_1()
        .min_w(px(0.0))
        .min_h(px(0.0))
        // The desk and the roll go on under the list.
        .bg(desk)
        .overflow_hidden()
        .child(
            view()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .bottom(move || state.list.room())
                .child(canvas::canvas_view())
                .child(list_panel::row_pager()),
        );
    let middle = view()
        .flex_1()
        .min_h(px(0.0))
        .flex_row()
        .child(add_bar::add_bar(state))
        .child(label)
        .child(settings::settings(state));
    view()
        .flex_1()
        .min_h(px(0.0))
        .child(top_bar::top_bar(state))
        .child(
            view()
                .relative()
                .flex_1()
                .min_h(px(0.0))
                .overflow_hidden()
                .child(middle)
                .child(list_panel::list_panel()),
        )
        .child(open_dialogs(state))
}

/// The windows that come up over the window.
fn open_dialogs(state: State) -> View {
    let files = state.files;
    view()
        .absolute()
        .child(new_label::new_label_dialog())
        .child(dialogs::name_dialog())
        .child(when(
            move || files.column.with(Option::is_some),
            list_panel::column_dialog,
        ))
        .child(print::print_dialog())
        // The window can be closed while printing: the question lies over that.
        .child(dialogs::unsaved_dialog())
        .child(dialogs::error_dialog())
}

/// Fades the content in anew, after another language or theme was chosen.
pub(crate) fn fade_anew(state: State) {
    if !motion::still() {
        state.fade.set(0.0);
        state.fade.timing(1.0, 300.0, Easing::EaseOut);
    }
}
