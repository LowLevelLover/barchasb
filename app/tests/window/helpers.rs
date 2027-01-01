//! The window as the tests find it.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use barchasb::label::{Label, Object};
use barchasb_app::commands::open_label;
use barchasb_app::objects::ObjectType;
use barchasb_app::texts::{ENGLISH, Texts};
use barchasb_app::unit::Unit;
use nsh_core::platform::{Environment, Os};
use nsh_core::storage::StorageBackend;
use nsh_engine::{EngineConfig, Points, Size};
use nsh_testing::{Headless, MemoryStorage};

use crate::common::{assert_safe, folder};

/// Long, because the checks of a list are slow beside other tests; only a test that
/// fails waits this long. Every wait for something that must happen has this
/// limit: the 5 seconds of `wait_for` are too short under load.
pub const WAIT: Duration = Duration::from_secs(60);

pub fn words() -> &'static Texts {
    &ENGLISH
}

/// A length field label in `unit` for the given language.
pub fn with_unit(words: &Texts, name: &str, unit: Unit) -> String {
    (words.with_unit)(name, unit)
}

/// A length field label in millimetres in English.
pub fn mm(name: &str) -> String {
    with_unit(words(), name, Unit::Mm)
}

/// A folder of its own for one test.
pub fn scratch() -> PathBuf {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let own = folder().join(format!("window-{}", NEXT.fetch_add(1, Ordering::Relaxed)));
    std::fs::create_dir_all(&own).unwrap();
    own
}

/// The window, started with `file` and with what it remembers.
pub fn start_with(file: Option<&Path>, remembered: &[(&str, &str)]) -> Headless {
    start_sized(file, remembered, (1280.0, 800.0))
}

/// The window as `start_with` gives it, with this width and height in points.
pub fn start_sized(
    file: Option<&Path>,
    remembered: &[(&str, &str)],
    (width, height): (f32, f32),
) -> Headless {
    assert_safe();
    let file = file.map(|file| file.to_str().unwrap().to_string());
    let remembered: Vec<(String, String)> = remembered
        .iter()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect();
    let app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1280.0), Points(800.0)),
        // On Linux, Ctrl is the key of the shortcuts.
        environment: linux(),
        storage: Some(MemoryStorage::new(remembered)),
        ..EngineConfig::new(barchasb_app::root(file))
    });
    // Printed as they are, so that they can be read in the log.
    let mut app = app.unwrap_or_else(|error| panic!("the window does not start: {error}"));
    app.wait_for_within("id:canvas", WAIT)
        .unwrap_or_else(|error| panic!("the window is not there: {error}"));
    // The window of the app opens at the size the app asks for, so another size
    // is given to it as a desktop does.
    if (width, height) != (1280.0, 800.0) {
        app.set_viewport(Size::new(Points(width), Points(height)))
            .expect("the window takes the size");
    }
    app
}

pub fn start() -> Headless {
    start_with(None, &[("language", "en")])
}

/// Presses the button, switch or field that has this accessibility label.
pub fn press(app: &mut Headless, name: &str) {
    press_when_there(app, &format!("label:{name}"), name);
}

/// Presses a button by the words on it.
pub fn press_words(app: &mut Headless, words: &str) {
    press_when_there(app, &format!("text:{words}"), words);
}

/// A press does not wait by itself, and under load what it is for may be there
/// or be on only a moment later. A test that wants a press on something that is
/// off calls `app.press`.
fn press_when_there(app: &mut Headless, selector: &str, what: &str) {
    let end = Instant::now() + WAIT;
    loop {
        // An error here is for more than one view, of which the press picks one.
        let off = app.screen().enabled(selector) == Ok(false);
        let pressed = if off {
            Err("it is off".to_string())
        } else {
            app.press(selector)
        };
        let Err(error) = pressed else {
            return;
        };
        assert!(
            Instant::now() < end,
            "cannot press {what:?}: {error}; on the screen: {:?}",
            app.screen().texts()
        );
        app.wait(Duration::from_millis(10)).unwrap();
    }
}

pub fn key(app: &mut Headless, keys: &str) {
    app.press_key(keys)
        .unwrap_or_else(|error| panic!("cannot press the key {keys}: {error}"));
}

/// Waits until `done`, and says what was on the screen if that never comes.
pub fn wait(app: &mut Headless, what: &str, done: impl Fn(&Headless) -> bool) {
    let end = Instant::now() + WAIT;
    while !done(app) {
        assert!(
            Instant::now() < end,
            "no {what}; on the screen: {:?}",
            app.screen().texts()
        );
        app.wait(Duration::from_millis(10)).unwrap();
    }
}

/// Like `wait`, for a `done` that acts on the window to find out.
pub fn until(app: &mut Headless, what: &str, mut done: impl FnMut(&mut Headless) -> bool) {
    let end = Instant::now() + WAIT;
    while !done(app) {
        assert!(Instant::now() < end, "no {what}");
        app.wait(Duration::from_millis(10)).unwrap();
    }
}

/// Waits until what `read` gives stays the same for half a second: what moves or
/// is filled in has come to rest.
pub fn rest<T: PartialEq>(app: &mut Headless, what: &str, read: impl Fn(&Headless) -> T) {
    let end = Instant::now() + WAIT;
    loop {
        let before = read(app);
        app.wait(Duration::from_millis(500)).unwrap();
        if read(app) == before {
            return;
        }
        assert!(Instant::now() < end, "{what} does not come to rest");
    }
}

/// Waits until the box of the font says `name`. The names of the fonts are read
/// in the background, for each new box: until then it holds no text.
pub fn shows_font(app: &mut Headless, name: &str) {
    wait(app, &format!("the font {name}"), |app| {
        value(app, words().settings.font) == name
    });
}

/// The box of the font, once it holds a name: what is typed before is lost.
pub fn font_box(app: &mut Headless) -> String {
    let font = words().settings.font;
    wait(app, "a font in its box", |app| !value(app, font).is_empty());
    format!("label:{font}")
}

/// Presses `name` in an open list, once it is there: what a list holds may be
/// read a moment after it opens.
pub fn press_option(app: &mut Headless, name: &str) {
    let option = format!("role:option[{name}]");
    wait(app, &option, |app| app.screen().matches(&option).unwrap());
    app.press(&option).unwrap();
}

pub fn see(app: &mut Headless, text: &str) {
    app.wait_for_within(&format!("text:{text}"), WAIT)
        .unwrap_or_else(|error| {
            panic!("{error}");
        });
}

pub fn gone(app: &mut Headless, selector: &str) {
    app.wait_for_gone(selector, WAIT)
        .unwrap_or_else(|error| panic!("{error}"));
}

pub fn add(app: &mut Headless, object_type: ObjectType) {
    let name = (words().add_bar)(object_type);
    if object_type != ObjectType::Text {
        press(app, &name);
        return;
    }
    // A text comes only once the names of the fonts are read, which takes a
    // moment the first time: what is done before would not act on it.
    let texts = format!(
        "id:canvas >> role:button[{}]",
        (words().object_names)(object_type)
    );
    let before = app.screen().count(&texts).unwrap();
    press(app, &name);
    wait(app, "the new text on the label", |app| {
        app.screen().count(&texts).unwrap() > before
    });
}

/// Types into the field with this label, over what is in it.
pub fn fill(app: &mut Headless, name: &str, value: &str) {
    let field = format!("label:{name}");
    app.clear(&field)
        .unwrap_or_else(|error| panic!("{name}: {error}"));
    app.type_text(&field, value)
        .unwrap_or_else(|error| panic!("{name}: {error}"));
}

/// A press on what is inside the view with this label, as a finger does on a cell.
pub fn press_inside(app: &mut Headless, name: &str) {
    app.press(&format!("label:{name} >> text:/(?s)^.*$/ >> nth=0"))
        .unwrap_or_else(|error| panic!("cannot press into {name:?}: {error}"));
}

/// Fills a number field and presses Enter.
pub fn set_number(app: &mut Headless, name: &str, value: &str) {
    fill(app, name, value);
    app.submit(&format!("label:{name}"))
        .unwrap_or_else(|error| panic!("{name}: {error}"));
}

pub fn value(app: &Headless, name: &str) -> String {
    let field = format!("label:{name}");
    let text = app.screen().input_text(&field);
    text.unwrap_or_else(|error| panic!("{name}: {error}"))
        .unwrap_or_default()
        .to_string()
}

/// Whether the file name has the dot of unsaved changes.
pub fn marked(app: &Headless) -> bool {
    app.screen()
        .matches(&format!("label:{}", words().top_bar.unsaved))
        .unwrap()
}

/// Waits until what `selector` finds can be pressed: a button is off while a file
/// is read or written, and **Print** while the label or the list is checked.
pub fn until_on(app: &mut Headless, selector: &str) {
    wait(app, &format!("{selector} that is on"), |app| {
        app.screen().enabled(selector) == Ok(true)
    });
}

/// The label as it would be saved now.
pub fn now(app: &mut Headless) -> Label {
    let file = scratch().join("now.json");
    save_as(app, &file);
    label_in(&file)
}

pub fn undo(app: &mut Headless) {
    press(app, words().top_bar.undo);
}

/// Opens the print window.
pub fn open_print(app: &mut Headless) {
    key(app, "ctrl+p");
    see(app, words().print.printed_so_far);
}

/// A window that remembers what `storage` holds, and writes into it.
pub fn start_keeping(storage: Arc<MemoryStorage>) -> Headless {
    assert_safe();
    let backend: Arc<dyn StorageBackend> = storage;
    let app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1280.0), Points(800.0)),
        environment: linux(),
        storage: Some(backend),
        ..EngineConfig::new(barchasb_app::root(None))
    });
    let mut app = app.expect("the window starts");
    see(&mut app, words().top_bar.untitled);
    app
}

/// Saves the label to `path` through the menu of "Save as".
pub fn save_as(app: &mut Headless, path: &Path) {
    app.on_save_dialog(Some(path.to_path_buf())).unwrap();
    let button = format!("label:{}", words().top_bar.save_as);
    until_on(app, &button);
    press(app, words().top_bar.save_as);
    press(app, words().top_bar.save_as_file);
    let name = path.file_name().unwrap().to_str().unwrap().to_string();
    see(app, &name);
    wait(app, "saved label", |_| path.is_file());
    until_on(app, &button);
}

/// The label as it is in the file.
pub fn label_in(path: &Path) -> Label {
    open_label(path.to_str().unwrap()).unwrap_or_else(|error| panic!("{error}"))
}

pub fn count(label: &Label) -> usize {
    label.objects.len()
}

pub fn kinds(label: &Label) -> Vec<ObjectType> {
    label.objects.iter().map(ObjectType::of).collect()
}

pub fn text_of(object: &Object) -> &str {
    match object {
        Object::Text(text) => &text.text,
        Object::Code128(code) => &code.data,
        Object::Qr(code) => &code.data,
        Object::Ean13(code) => &code.data,
        Object::Barcode(code) => &code.data,
        _ => "",
    }
}

/// On Linux, Ctrl is the key of the shortcuts.
pub fn linux() -> Environment {
    // `Environment` cannot be built as a whole outside its own crate.
    #[allow(clippy::field_reassign_with_default)]
    {
        let mut environment = Environment::default();
        environment.os = Os::Linux;
        environment
    }
}

/// What is wrong with where the view of `selector` is in a window of this size:
/// nothing, or that it is not there, reaches out of the window or is cut off.
pub fn outside(app: &Headless, selector: &str, window: (f32, f32)) -> Option<String> {
    let layout = match app.screen().layout(selector) {
        Ok(Some(layout)) => layout,
        Ok(None) => return Some(format!("{selector}: not there, or wholly outside")),
        Err(error) => return Some(format!("{selector}: {error}")),
    };
    let (at, size) = (layout.bounds.origin, layout.bounds.size);
    let (x, y, width, height) = (at.x.0, at.y.0, size.width.0, size.height.0);
    let place = format!("{selector}: {width:.0}x{height:.0} at {x:.0},{y:.0}");
    if layout.hidden || width < 1.0 || height < 1.0 {
        Some(format!("{place} is not to be seen"))
    } else if x < -0.5 || y < -0.5 || x + width > window.0 + 0.5 || y + height > window.1 + 0.5 {
        Some(format!("{place} reaches out of the window"))
    } else if layout.clipped {
        Some(format!("{place} is cut off"))
    } else {
        None
    }
}

/// The views of `names` that lie on one another.
pub fn overlapping(app: &Headless, names: &[String]) -> Vec<String> {
    let mut placed: Vec<(&String, [f32; 4])> = Vec::new();
    let mut wrong = Vec::new();
    for name in names {
        let Ok(Some(layout)) = app.screen().layout(name) else {
            continue;
        };
        let (at, size) = (layout.bounds.origin, layout.bounds.size);
        let [left, top] = [at.x.0, at.y.0];
        let [right, bottom] = [left + size.width.0, top + size.height.0];
        for (other, [l, t, r, b]) in &placed {
            if right.min(*r) - left.max(*l) > 0.5 && bottom.min(*b) - top.max(*t) > 0.5 {
                wrong.push(format!("{name} lies on {other}"));
            }
        }
        placed.push((name, [left, top, right, bottom]));
    }
    wrong
}

/// Every button of the top bar, in the language of `words`.
pub fn top_bar(words: &Texts) -> Vec<String> {
    let t = &words.top_bar;
    let icons = [
        t.new,
        t.open,
        t.recent,
        t.save,
        t.save_as,
        t.undo,
        t.redo,
        t.zoom_out,
        t.zoom_in,
        t.fit,
        t.grid,
        t.grid_size,
        t.dark_theme,
    ];
    let worded = [words.other_language, t.list, t.print];
    icons
        .iter()
        .map(|name| format!("label:{name}"))
        .chain(worded.iter().map(|name| format!("role:button[{name}]")))
        .collect()
}

fn designs() -> PathBuf {
    folder().join("data/barchasb/designs")
}

/// The designs of the user are files in one folder for this whole test program:
/// the tests that use them run one after another and begin without any.
pub fn own_designs() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    let one = LOCK.lock().unwrap_or_else(|broken| broken.into_inner());
    let _ = std::fs::remove_dir_all(designs());
    let _ = std::fs::remove_file(designs());
    one
}
