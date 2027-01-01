//! New, open, save, print, the list file, the windows of these and the question
//! about unsaved changes.

use std::future::{Future, poll_fn};
use std::path::Path;
use std::task::{Poll, Waker};

use barchasb::image::Picture;
use barchasb::label::{Label, ListFile};
use barchasb::list::OpenList;
use nsh_core::prelude::*;

use crate::commands::{self, in_background};
use crate::leave_field;
use crate::new_label::sizes::remember_size;
use crate::objects::Size;
use crate::state::State;
use crate::texts::texts;

const LIST_ENDINGS: [&str; 7] = ["csv", "tsv", "txt", "xlsx", "xlsm", "xls", "ods"];
const PICTURE_ENDINGS: [&str; 7] = ["png", "jpg", "jpeg", "bmp", "gif", "webp", "svg"];

/// The answer to the question about unsaved changes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Answer {
    Save,
    Discard,
    Cancel,
}

/// What the window that asks for a name saves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Naming {
    Size,
    Design,
}

/// The column whose settings are open. No `name` for a new column.
#[derive(Debug, Clone, PartialEq)]
pub struct ColumnAsked {
    pub name: Option<String>,
}

/// What the file of the list holds, compared with the window.
#[derive(PartialEq)]
enum Found {
    Same,
    /// It has changed, and the window shows the new values now.
    New,
    /// A message says what is wrong.
    Refused,
}

/// The task that waits for the answer, and the answer once it is there.
#[derive(Default)]
struct Waiting {
    answer: Option<Answer>,
    task: Option<Waker>,
}

#[derive(Clone, Copy)]
pub struct Files {
    /// A file action or a print is running. Then no other one starts.
    pub busy: Signal<bool>,
    /// A message for the user, shown until it is closed.
    pub error: Signal<Option<String>>,
    pub print_dialog_open: Signal<bool>,
    /// Set while the settings of a column are open.
    pub column: Signal<Option<ColumnAsked>>,
    /// Set while the question about unsaved changes is open: what it is about.
    pub question: Signal<Option<&'static str>>,
    /// The window for a new label.
    pub new_label_open: Signal<bool>,
    /// The window that asks for a name, to save a size or a design.
    pub naming: Signal<Option<Naming>>,
    waiting: Stored<Waiting>,
    /// The window's root. An action belongs to it, so that it goes on when what
    /// started it is gone.
    owner: Owner,
}

impl Files {
    /// Only while the root component is built.
    pub fn new() -> Files {
        Files {
            busy: signal(false),
            error: signal(None),
            print_dialog_open: signal(false),
            column: signal(None),
            question: signal(None),
            new_label_open: signal(false),
            naming: signal(None),
            waiting: stored(Waiting::default()),
            owner: Owner::current(),
        }
    }

    pub fn dialog_open(&self) -> bool {
        self.print_dialog_open.get()
            || self.column.with(Option::is_some)
            || self.new_label_open.get()
            || self.naming.get().is_some()
            || self.question.get().is_some()
            || self.error.with(Option::is_some)
    }

    /// Answers the question about unsaved changes.
    pub fn answer(&self, answer: Answer) {
        // Already answered, as by two fast presses.
        if self.question.get_untracked().is_none() {
            return;
        }
        self.question.set(None);
        let task = self.waiting.with(|waiting| {
            waiting.answer = Some(answer);
            waiting.task.take()
        });
        if let Some(task) = task {
            task.wake();
        }
    }

    async fn ask(&self, question: &'static str) -> Answer {
        self.question.set(Some(question));
        let waiting = self.waiting;
        poll_fn(|context| {
            waiting.with(|waiting| match waiting.answer.take() {
                Some(answer) => Poll::Ready(answer),
                None => {
                    waiting.task = Some(context.waker().clone());
                    Poll::Pending
                }
            })
        })
        .await
    }
}

impl Default for Files {
    fn default() -> Self {
        Self::new()
    }
}

/// Runs one action at a time and shows the message if it fails.
pub fn run(state: State, action: impl Future<Output = Result<(), String>> + 'static) {
    let files = state.files;
    if files.busy.get_untracked() {
        return;
    }
    leave_field(state);
    files.busy.set(true);
    files.owner.run(|| {
        spawn(async move {
            if let Err(message) = action.await {
                files.error.set(Some(message));
            }
            files.busy.set(false);
        })
    });
}

/// Opens the window for a new label. The old one stays until a choice is made
/// there.
pub fn ask_new_label(state: State) {
    run(state, async move {
        if may_drop_all(state).await? {
            state.files.new_label_open.set(true);
        }
        Ok(())
    });
}

/// An empty label of this size.
pub fn new_label(state: State, size: Size) {
    run(state, async move {
        state.editor.new_label(size);
        state.list.reset();
        remember_size(size);
        state.files.new_label_open.set(false);
        Ok(())
    });
}

pub fn use_design(state: State, label: Label) {
    run(state, async move {
        show_opened(state, state.editor.use_design(label).await);
        state.files.new_label_open.set(false);
        Ok(())
    });
}

pub fn ask_name(state: State, what: Naming) {
    leave_field(state);
    state.files.naming.set(Some(what));
}

pub fn open_label(state: State, path: Option<String>) {
    run(state, async move {
        if !may_drop_all(state).await? {
            return Ok(());
        }
        let path = match path {
            Some(path) => Some(path),
            None => file_dialog()
                .filter(label_files())
                .open_file()
                .await?
                .map(|chosen| text_of(&chosen)),
        };
        if let Some(path) = path {
            open_path(state, path).await?;
        }
        Ok(())
    });
}

/// Opens the file that the program was started with, as a double click on the
/// file does it.
pub fn open_first(state: State, path: String) {
    run(state, async move {
        open_path(state, path).await?;
        Ok(())
    });
}

async fn open_path(state: State, path: String) -> Result<(), String> {
    match state.editor.open(path.clone()).await {
        Ok(list_problem) => {
            state.recent.add(&path);
            show_opened(state, list_problem);
            Ok(())
        }
        Err(error) => {
            if matches!(std::fs::metadata(&path), Err(e) if e.kind() == std::io::ErrorKind::NotFound)
            {
                state.recent.remove(&path);
            }
            Err(error)
        }
    }
}

pub fn save(state: State) {
    run(state, async move {
        save_to(state, state.editor.path.get_untracked()).await?;
        Ok(())
    });
}

pub fn save_as(state: State) {
    run(state, async move {
        save_to(state, None).await?;
        Ok(())
    });
}

/// Chooses a list file, the first one or another one.
pub fn change_list(state: State) {
    run(state, async move {
        if !may_drop_list(state).await? {
            return Ok(());
        }
        let filter = FileFilter::new(texts().files.lists, LIST_ENDINGS);
        let Some(path) = file_dialog().filter(filter).open_file().await? else {
            return Ok(());
        };
        let file = text_of(&path);
        let read = read_list(file.clone(), None).await?;
        let list = ListFile {
            file,
            sheet: read.sheet.clone(),
        };
        state.editor.use_list(Some(list), Some(read));
        state.list.reset();
        Ok(())
    });
}

pub fn choose_sheet(state: State, sheet: String) {
    run(state, async move {
        // Before the question: "Save" writes an Excel list to a new CSV file,
        // and the sheet is one of the Excel file.
        let ListFile { file, .. } = list_file(state);
        if !may_drop_list(state).await? {
            return Ok(());
        }
        let read = read_list(file.clone(), Some(sheet.clone())).await?;
        let list = ListFile {
            file,
            sheet: Some(sheet),
        };
        state.editor.use_list(Some(list), Some(read));
        state.list.reset();
        Ok(())
    });
}

pub fn remove_list(state: State) {
    run(state, async move {
        if may_drop_list(state).await? {
            state.editor.use_list(None, None);
            state.list.reset();
        }
        Ok(())
    });
}

pub fn read_list_again(state: State) {
    run(state, async move {
        if !may_drop_list(state).await? {
            return Ok(());
        }
        let ListFile { file, sheet } = list_file(state);
        let read = read_list(file, sheet).await?;
        // Ticks are row numbers: in a changed file they can mean other products.
        if state.editor.read_again(read) {
            state.list.ticked.update(|ticked| ticked.clear());
        }
        state.list.read_pictures_again();
        Ok(())
    });
}

pub fn save_list(state: State) {
    run(state, async move {
        write_list(state).await?;
        Ok(())
    });
}

/// Opens the print window, with the newest values of the list file.
pub fn ask_print(state: State) {
    run(state, async move {
        if state.list.has_list() && read_for_print(state).await == Found::Refused {
            return Ok(());
        }
        // `{today}` may be from yesterday.
        state.list.refresh(state);
        state.files.print_dialog_open.set(true);
        Ok(())
    });
}

/// For the Print button. False if the list file does not hold what the window
/// shows: then nothing may be printed, and a message says why.
pub async fn list_unchanged(state: State) -> bool {
    if !state.list.has_list() {
        return true;
    }
    let found = read_for_print(state).await;
    if found == Found::New {
        state
            .files
            .error
            .set(Some(texts().list.changed.to_string()));
    }
    found == Found::Same
}

/// Asks for a picture file and gives it to `use_it`. A broken file is an error.
pub fn pick_picture(state: State, use_it: impl FnOnce(Picture) + 'static) {
    run(state, async move {
        let filter = FileFilter::new(texts().files.pictures, PICTURE_ENDINGS);
        if let Some(path) = file_dialog().filter(filter).open_file().await? {
            let file = text_of(&path);
            let picture = in_background(move || commands::read_picture(&file)).await?;
            use_it(picture);
        }
        Ok(())
    });
}

/// Asks before the window closes, and then closes it with `close`.
pub fn ask_close(state: State, close: impl FnOnce() + 'static) {
    run(state, async move {
        if may_drop_all(state).await? {
            close();
        }
        Ok(())
    });
}

/// Reads the list file again before a print.
async fn read_for_print(state: State) -> Found {
    let ListFile { file, sheet } = list_file(state);
    let read = match read_list(file.clone(), sheet).await {
        Ok(read) => read,
        Err(message) => {
            let message = (texts().list.unreadable)(&file, &message);
            state.files.error.set(Some(message));
            return Found::Refused;
        }
    };
    if !state.editor.changed_on_disk(&read) {
        return Found::Same;
    }
    if state.editor.list_unsaved() {
        let message = texts().list.changed_unsaved.to_string();
        state.files.error.set(Some(message));
        return Found::Refused;
    }
    state.editor.read_again(read);
    state.list.ticked.update(|ticked| ticked.clear());
    Found::New
}

/// What goes with a label or a design that the editor has put in the window.
fn show_opened(state: State, list_problem: Option<String>) {
    state.list.reset();
    if let Some(problem) = list_problem {
        // The label is open, but its list is missing: show where to choose it.
        state.list.open.set(true);
        state.files.error.set(Some(problem));
    }
}

/// Saves to `path`, or asks for one. False if the user cancels that.
async fn save_to(state: State, path: Option<String>) -> Result<bool, String> {
    let path = match path {
        Some(path) => path,
        None => {
            // An old JSON file stays as it is, and its copy is of the new kind.
            let suggested = match state.editor.path.get_untracked() {
                Some(path) if path.to_ascii_lowercase().ends_with(".json") => {
                    format!("{}.barchasb", &path[..path.len() - ".json".len()])
                }
                Some(path) => path,
                None => texts().files.new_name.to_string(),
            };
            let dialog = save_dialog(&suggested).filter(label_files());
            let Some(chosen) = dialog.save_file().await? else {
                return Ok(false);
            };
            text_of(&chosen)
        }
    };
    state.editor.save(path.clone()).await?;
    state.recent.add(&path);
    Ok(true)
}

/// Saves the list in place, or as a new CSV file. False if the user cancels.
async fn write_list(state: State) -> Result<bool, String> {
    let mut file = list_file(state).file;
    if !commands::is_text_file(Path::new(&file)) {
        let suggested = text_of(&Path::new(&file).with_extension("csv"));
        let dialog = save_dialog(&suggested).filter(FileFilter::new(texts().files.lists, ["csv"]));
        let Some(chosen) = dialog.save_file().await? else {
            return Ok(false);
        };
        file = text_of(&chosen);
    }
    state.editor.write_list(file).await?;
    Ok(true)
}

/// True when the list has no unsaved changes, or the user has saved or given
/// them up.
async fn may_drop_list(state: State) -> Result<bool, String> {
    if !state.editor.list_unsaved() {
        return Ok(true);
    }
    match state.files.ask(texts().unsaved.list_body).await {
        Answer::Save => write_list(state).await,
        answer => Ok(answer == Answer::Discard),
    }
}

/// The same for the label together with its list.
async fn may_drop_all(state: State) -> Result<bool, String> {
    let (unsaved, list_unsaved) = (state.editor.unsaved(), state.editor.list_unsaved());
    if !unsaved && !list_unsaved {
        return Ok(true);
    }
    let words = &texts().unsaved;
    let question = match (unsaved, list_unsaved) {
        (true, true) => words.both_body,
        (true, false) => words.body,
        _ => words.list_body,
    };
    let answer = state.files.ask(question).await;
    if answer != Answer::Save {
        return Ok(answer == Answer::Discard);
    }
    // The list first: if it gets a new name, the label has to remember that.
    if list_unsaved && !write_list(state).await? {
        return Ok(false);
    }
    if !state.editor.unsaved() {
        return Ok(true);
    }
    save_to(state, state.editor.path.get_untracked()).await
}

async fn read_list(path: String, sheet: Option<String>) -> Result<OpenList, String> {
    in_background(move || commands::read_list(&path, sheet.as_deref())).await
}

/// Only for a label that has a list.
fn list_file(state: State) -> ListFile {
    state
        .editor
        .label
        .with_untracked(|label| label.list.clone())
        .expect("the label has a list")
}

fn label_files() -> FileFilter {
    FileFilter::new(texts().files.label_files, ["barchasb", "json"])
}

/// A window to save a file, which suggests `suggested`.
fn save_dialog(suggested: &str) -> FileDialog {
    let path = Path::new(suggested);
    let mut dialog = file_dialog();
    if let Some(name) = path.file_name() {
        dialog = dialog.file_name(name.to_string_lossy());
    }
    match path.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => dialog.directory(folder),
        _ => dialog,
    }
}

fn text_of(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}
