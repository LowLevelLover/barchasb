//! The designer window. It draws with the `barchasb` library and shows it with NSH.

use nsh_platform_linux::{self as platform, gtk4};

use gtk4::{glib::EnumValue, prelude::ObjectExt};

fn main() -> impl std::process::Termination {
    // The file to open, as a full path. GTK does not get the arguments.
    let first_file = std::env::args_os().nth(1).map(|path| {
        let path = std::path::absolute(&path).unwrap_or_else(|_| path.into());
        path.to_string_lossy().into_owned()
    });
    whole_letters();
    platform::run_app(
        platform::AppSource::Rust(barchasb_app::root(first_file)),
        platform::AppOptions {
            app_id: barchasb_app::APP_ID.to_owned(),
            title: barchasb_app::TITLE.to_owned(),
            size: barchasb_app::SIZE,
            ..Default::default()
        },
    )
}

/// NSH cuts thin upper strokes off small letters at a scale like 1.25; letters
/// without hinting are drawn whole. This place is used to tell GTK so, because
/// NSH calls it when GTK has started and reads the settings right after it.
fn whole_letters() {
    // Made for native widgets of our own. We have none.
    platform::set_components(|_| {
        let Some(settings) = gtk4::Settings::default() else {
            return;
        };
        // GTK before 4.16 has no such setting.
        if settings.find_property("gtk-font-rendering").is_none() {
            return;
        }
        let rendering = settings.property_value("gtk-font-rendering");
        let Some((choices, chosen)) = EnumValue::from_value(&rendering) else {
            return;
        };
        // A desktop that has chosen "manual" keeps its own choice.
        if chosen.nick() != "manual"
            && let Some(manual) = choices.to_value_by_nick("manual")
        {
            settings.set_property("gtk-font-rendering", manual);
            settings.set_gtk_xft_hinting(0);
            // "manual" also takes these from the desktop. Keep them as they
            // were, or widths change and texts move.
            settings.set_gtk_hint_font_metrics(false);
            settings.set_gtk_xft_antialias(1);
        }
    });
}
