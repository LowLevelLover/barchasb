//! Undo, redo and "are there unsaved changes?", for the label and for the list,
//! with real files.

use std::future::poll_fn;
use std::path::PathBuf;
use std::pin::pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::task::Poll;

use barchasb::label::{Column, ListFile, Show};
use barchasb::list::{OpenList, Table};
use barchasb_app::State;
use barchasb_app::objects::{ObjectType, Size, empty_label, new_object};
use barchasb_app::texts::texts;

use crate::common::{folder, run};
use crate::helpers::{objects, version};

/// A folder of its own for one test.
pub fn scratch() -> PathBuf {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let own = folder().join(format!("files-{}", NEXT.fetch_add(1, Ordering::Relaxed)));
    std::fs::create_dir_all(&own).unwrap();
    own
}

fn text_of(path: PathBuf) -> String {
    path.to_str().unwrap().to_string()
}

fn add(state: State) {
    let qr = state
        .editor
        .label
        .with_untracked(|label| new_object(ObjectType::Qr, label));
    state.editor.add(qr);
}

fn count(state: State) -> usize {
    objects(state).len()
}

fn x(state: State) -> f32 {
    objects(state)[0].area().x_mm
}

fn move_to(state: State, mm: f32) {
    state
        .editor
        .change(|label| label.objects[0].area_mut().x_mm = mm);
}

fn flags(state: State) -> (bool, bool, bool) {
    let editor = state.editor;
    (editor.can_undo(), editor.can_redo(), editor.unsaved())
}

fn path(state: State) -> Option<String> {
    state.editor.path.get_untracked()
}

#[test]
fn a_new_label_has_nothing_to_undo_and_nothing_to_save() {
    run(|| async {
        let state = State::new();
        assert_eq!(flags(state), (false, false, false));
        assert_eq!(path(state), None);
        state.editor.undo();
        state.editor.redo();
        assert_eq!(count(state), 0);
        assert!(!state.editor.unsaved());
    });
}

#[test]
fn undo_takes_a_change_back_and_redo_brings_it_again() {
    run(|| async {
        let state = State::new();
        add(state);
        assert_eq!(
            state.editor.selected.get_untracked(),
            [objects(state)[0].area().id]
        );
        move_to(state, 3.0);
        assert_eq!(x(state), 3.0);
        assert!(state.editor.unsaved());
        state.editor.undo();
        assert_ne!(x(state), 3.0);
        state.editor.undo();
        assert_eq!(count(state), 0);
        assert!(state.editor.selected.get_untracked().is_empty());
        assert!(!state.editor.unsaved());
        state.editor.redo();
        state.editor.redo();
        assert_eq!(x(state), 3.0);
        assert!(state.editor.unsaved() && !state.editor.can_redo());
    });
}

#[test]
fn many_changes_between_begin_and_end_are_one_step() {
    run(|| async {
        let state = State::new();
        add(state);
        let before = x(state);
        state.editor.begin();
        for mm in [1.0, 2.0, 3.0, 4.0] {
            move_to(state, mm);
        }
        state.editor.end();
        state.editor.undo();
        assert_eq!(x(state), before);
        state.editor.redo();
        assert_eq!(x(state), 4.0);
    });
}

#[test]
fn a_step_that_ends_where_it_began_is_forgotten_and_keeps_redo() {
    run(|| async {
        let state = State::new();
        add(state);
        let before = x(state);
        move_to(state, 5.0);
        state.editor.undo();
        state.editor.begin();
        move_to(state, 7.0);
        move_to(state, before);
        state.editor.end();
        assert!(state.editor.can_redo());
        state.editor.undo();
        assert_eq!(count(state), 0);
        assert!(!state.editor.can_undo());
    });
}

#[test]
fn a_new_change_after_undo_ends_redo_and_undo_in_a_step_ends_it_first() {
    run(|| async {
        let state = State::new();
        add(state);
        move_to(state, 5.0);
        state.editor.undo();
        move_to(state, 9.0);
        assert!(!state.editor.can_redo());

        state.editor.new_label(Size::default());
        add(state);
        let before = x(state);
        state.editor.begin();
        move_to(state, 8.0);
        state.editor.undo();
        assert_eq!(x(state), before);
        move_to(state, 2.0);
        state.editor.undo();
        assert_eq!(x(state), before);
    });
}

#[test]
fn a_change_keeps_objects_inside_in_the_same_step() {
    run(|| async {
        let state = State::new();
        add(state);
        let before = objects(state)[0].clone();
        state.editor.change(|label| label.width_mm = 10.0);
        let kept = objects(state)[0].clone();
        assert_eq!((kept.area().x_mm, kept.area().width_mm), (0.0, 10.0));
        state.editor.undo();
        assert_eq!(objects(state)[0], before);
    });
}

#[test]
fn selecting_is_not_a_change() {
    run(|| async {
        let state = State::new();
        add(state);
        let id = objects(state)[0].area().id;
        state.editor.undo();
        state.editor.redo();
        let before = version(state);
        state.editor.select(vec![]);
        state.editor.toggle(id);
        state.editor.toggle(id);
        assert!(state.editor.selected.get_untracked().is_empty());
        assert!(!state.editor.can_redo());
        assert_eq!(version(state), before);
    });
}

#[test]
fn saved_means_no_unsaved_changes_also_after_undo_and_redo_back_to_it() {
    run(|| async {
        let state = State::new();
        let file = text_of(scratch().join("a.json"));
        add(state);
        state.editor.save(file.clone()).await.unwrap();
        assert!(std::path::Path::new(&file).is_file());
        assert!(!state.editor.unsaved());
        assert_eq!(path(state), Some(file.clone()));
        move_to(state, 3.0);
        assert!(state.editor.unsaved());
        state.editor.undo();
        assert!(!state.editor.unsaved());
        state.editor.undo();
        assert!(state.editor.unsaved());
        state.editor.redo();
        assert!(!state.editor.unsaved());
    });
}

#[test]
fn a_field_is_left_once_also_when_the_next_one_is_entered_first() {
    run(|| async {
        let state = State::new();
        let left = Arc::new(AtomicU32::new(0));
        let counter = left.clone();
        state.fields.enter(move || {
            counter.fetch_add(1, Ordering::Relaxed);
        });
        assert_eq!(left.load(Ordering::Relaxed), 0);
        state.fields.enter(|| {});
        assert_eq!(left.load(Ordering::Relaxed), 1);
        state.fields.enter(|| {});
        assert_eq!(left.load(Ordering::Relaxed), 1);
    });
}

#[test]
fn a_failed_save_keeps_the_changes_unsaved_and_the_path_unchanged() {
    run(|| async {
        let state = State::new();
        add(state);
        let file = text_of(scratch().join("no such folder/a.json"));
        let message = state.editor.save(file).await.unwrap_err();
        assert!(message.contains("Could not"), "{message}");
        assert!(state.editor.unsaved());
        assert_eq!(path(state), None);
    });
}

/// Runs `future` up to its first wait, then `meanwhile`, then the rest of it.
async fn interrupted<T>(future: impl Future<Output = T>, meanwhile: impl FnOnce()) -> T {
    let mut future = pin!(future);
    let first = poll_fn(|context| {
        Poll::Ready(match future.as_mut().poll(context) {
            Poll::Ready(value) => Some(value),
            Poll::Pending => None,
        })
    })
    .await;
    meanwhile();
    match first {
        Some(value) => value,
        None => future.await,
    }
}

#[test]
fn a_change_while_saving_stays_unsaved() {
    run(|| async {
        let state = State::new();
        add(state);
        let file = text_of(scratch().join("a.json"));
        interrupted(state.editor.save(file), || move_to(state, 3.0))
            .await
            .unwrap();
        assert!(state.editor.unsaved());
    });
}

/// A label file with nothing on it, this wide.
fn label_file(width_mm: f32, list: Option<String>) -> String {
    let mut label = empty_label(Size {
        width_mm,
        ..Size::default()
    });
    label.list = list.map(|file| ListFile { file, sheet: None });
    let file = scratch().join("label.json");
    std::fs::write(&file, serde_json::to_string(&label).unwrap()).unwrap();
    text_of(file)
}

#[test]
fn an_opened_label_has_nothing_to_undo() {
    run(|| async {
        let state = State::new();
        add(state);
        let file = label_file(42.0, None);
        assert_eq!(state.editor.open(file.clone()).await, Ok(None));
        assert_eq!(state.editor.label.get_untracked().width_mm, 42.0);
        assert_eq!(path(state), Some(file));
        assert_eq!(count(state), 0);
        assert_eq!(flags(state), (false, false, false));
        assert!(state.editor.selected.get_untracked().is_empty());
    });
}

#[test]
fn a_file_that_cannot_be_opened_leaves_the_label_as_it_was() {
    run(|| async {
        let state = State::new();
        add(state);
        let file = scratch().join("broken.json");
        std::fs::write(&file, "{ not a label").unwrap();
        let message = state.editor.open(text_of(file)).await.unwrap_err();
        assert!(message.contains("not valid"), "{message}");
        assert_eq!(count(state), 1);
        assert!(state.editor.unsaved());
        assert_eq!(path(state), None);
    });
}

fn table(prices: &[&str]) -> Table {
    Table {
        names: vec!["name".to_string(), "price".to_string()],
        rows: prices
            .iter()
            .enumerate()
            .map(|(i, price)| vec![format!("p{}", i + 1), price.to_string()])
            .collect(),
    }
}

fn read(table: Table) -> OpenList {
    OpenList {
        table,
        sheets: vec![],
        sheet: None,
    }
}

fn csv(prices: &[&str]) -> String {
    let rows: String = prices
        .iter()
        .enumerate()
        .map(|(i, price)| format!("p{},{price}\n", i + 1))
        .collect();
    format!("name,price\n{rows}")
}

fn prices(state: State) -> Vec<String> {
    state
        .editor
        .table
        .get_untracked()
        .rows
        .iter()
        .map(|row| row[1].clone())
        .collect()
}

fn set_price(state: State, row: usize, price: &str) {
    let mut changed = (*state.editor.table.get_untracked()).clone();
    changed.rows[row][1] = price.to_string();
    state.editor.change_table(Arc::new(changed));
}

/// Opens a label with a list of these prices. Gives the list file.
pub async fn open_with(state: State, values: &[&str]) -> String {
    let list = text_of(scratch().join("a.csv"));
    std::fs::write(&list, csv(values)).unwrap();
    let label = label_file(100.0, Some(list.clone()));
    assert_eq!(state.editor.open(label).await, Ok(None));
    list
}

fn list_of(state: State) -> Option<String> {
    state
        .editor
        .label
        .get_untracked()
        .list
        .map(|list| list.file)
}

#[test]
fn a_label_without_a_list_has_one_row_and_no_columns() {
    run(|| async {
        let state = State::new();
        let table = state.editor.table.get_untracked();
        assert!(table.names.is_empty());
        assert_eq!(table.rows, [Vec::<String>::new()]);
        assert!(!state.editor.list_unsaved());
    });
}

#[test]
fn a_change_of_the_list_is_one_step_and_does_not_make_the_label_unsaved() {
    run(|| async {
        let state = State::new();
        open_with(state, &["10", "20"]).await;
        let first = state.editor.table.get_untracked();
        set_price(state, 0, "11");
        assert_eq!(prices(state), ["11", "20"]);
        assert!(state.editor.list_unsaved() && !state.editor.unsaved());
        assert_eq!(first.rows[0][1], "10");
        state.editor.undo();
        assert_eq!(prices(state), ["10", "20"]);
        assert!(!state.editor.list_unsaved() && !state.editor.can_undo());
        state.editor.redo();
        assert_eq!(prices(state), ["11", "20"]);
        assert!(state.editor.list_unsaved());
    });
}

#[test]
fn one_stay_in_a_cell_is_one_step_and_no_change_is_none() {
    run(|| async {
        let state = State::new();
        open_with(state, &["10"]).await;
        state.editor.begin();
        for typed in ["1", "12", "120"] {
            set_price(state, 0, typed);
        }
        state.editor.end();
        state.editor.undo();
        assert_eq!(prices(state), ["10"]);
        assert!(!state.editor.can_undo());
        state.editor.redo();
        // Typed and taken back with Escape: nothing to undo, and redo stays.
        state.editor.undo();
        state.editor.begin();
        set_price(state, 0, "999");
        set_price(state, 0, "10");
        state.editor.end();
        assert!(!state.editor.can_undo() && state.editor.can_redo());
        assert!(!state.editor.list_unsaved());
    });
}

#[test]
fn after_the_file_is_read_again_undo_never_brings_the_old_prices_back() {
    run(|| async {
        let state = State::new();
        open_with(state, &["10", "20"]).await;
        set_price(state, 0, "11");
        add(state);
        set_price(state, 1, "21");
        add(state);
        state.editor.undo();

        assert!(state.editor.read_again(read(table(&["100", "200"]))));
        assert_eq!(prices(state), ["100", "200"]);
        assert!(!state.editor.list_unsaved());

        let mut steps = 0;
        while state.editor.can_redo() {
            state.editor.redo();
            steps += 1;
            assert_eq!(prices(state), ["100", "200"]);
        }
        while state.editor.can_undo() {
            state.editor.undo();
            assert_eq!(prices(state), ["100", "200"]);
            assert!(!state.editor.list_unsaved());
        }
        // The two steps of the label are still there, those of the list are gone.
        assert_eq!((steps, count(state)), (1, 0));
        let mut redone = 0;
        while state.editor.can_redo() {
            state.editor.redo();
            redone += 1;
        }
        assert_eq!((redone, count(state)), (2, 2));
    });
}

#[test]
fn a_file_that_is_the_same_keeps_the_steps_and_unsaved_changes_are_given_up() {
    run(|| async {
        let state = State::new();
        open_with(state, &["10"]).await;
        set_price(state, 0, "11");
        state.editor.undo();
        assert!(!state.editor.read_again(read(table(&["10"]))));
        assert!(state.editor.can_redo());

        state.editor.redo();
        assert!(state.editor.read_again(read(table(&["10"]))));
        assert_eq!(prices(state), ["10"]);
        assert!(!state.editor.list_unsaved() && !state.editor.can_undo());
    });
}

#[test]
fn another_list_is_never_taken_back_by_undo() {
    run(|| async {
        let state = State::new();
        open_with(state, &["10"]).await;
        set_price(state, 0, "11");
        add(state);
        let other = ListFile {
            file: "/l/b.csv".to_string(),
            sheet: None,
        };
        state
            .editor
            .use_list(Some(other), Some(read(table(&["7", "8"]))));
        let check = || {
            assert_eq!(prices(state), ["7", "8"]);
            assert_eq!(list_of(state).as_deref(), Some("/l/b.csv"));
            assert!(state.editor.unsaved());
        };
        check();
        assert!(!state.editor.list_unsaved());
        while state.editor.can_undo() {
            state.editor.undo();
            check();
        }
    });
}

#[test]
fn the_list_can_be_taken_away_and_undo_does_not_bring_it_back() {
    run(|| async {
        let state = State::new();
        open_with(state, &["10"]).await;
        set_price(state, 0, "11");
        add(state);
        state.editor.use_list(None, None);
        let none = || {
            let table = state.editor.table.get_untracked();
            assert!(table.names.is_empty());
            assert_eq!(table.rows, [Vec::<String>::new()]);
            assert_eq!(list_of(state), None);
        };
        none();
        assert!(state.editor.unsaved());
        while state.editor.can_undo() {
            state.editor.undo();
            none();
        }
        while state.editor.can_redo() {
            state.editor.redo();
            none();
        }
        // A new label has no list.
        open_with(state, &["10"]).await;
        state.editor.new_label(Size::default());
        none();
        assert!(!state.editor.list_unsaved());
    });
}

#[test]
fn the_settings_of_a_column_are_part_of_undo_the_file_of_the_list_is_not() {
    run(|| async {
        let state = State::new();
        open_with(state, &["10"]).await;
        let price = Column {
            show: Show::Number,
            thousands: true,
            ..Column::default()
        };
        let columns = || state.editor.label.get_untracked().columns;
        state.editor.change(|label| {
            label.columns.insert("price".to_string(), price.clone());
        });
        assert!(state.editor.unsaved());
        state.editor.undo();
        assert!(columns().is_empty() && !state.editor.unsaved());
        state.editor.redo();
        assert_eq!(columns().get("price"), Some(&price));

        let other = ListFile {
            file: "/l/b.csv".to_string(),
            sheet: None,
        };
        state
            .editor
            .use_list(Some(other), Some(read(table(&["7"]))));
        state.editor.undo();
        assert!(columns().is_empty());
        assert_eq!(list_of(state).as_deref(), Some("/l/b.csv"));
        assert_eq!(prices(state), ["7"]);
    });
}

fn on_disk(file: &str) -> String {
    std::fs::read_to_string(file).unwrap()
}

/// Without the mark and the line ends that the writer chooses.
fn rows_on_disk(file: &str) -> String {
    on_disk(file)
        .trim_start_matches('\u{feff}')
        .replace('\r', "")
}

#[test]
fn the_list_is_saved_over_its_own_file_again_and_again() {
    run(|| async {
        let state = State::new();
        let list = open_with(state, &["10"]).await;
        set_price(state, 0, "11");
        state.editor.write_list(list.clone()).await.unwrap();
        assert_eq!(rows_on_disk(&list), csv(&["11"]));
        assert!(!state.editor.list_unsaved() && !state.editor.unsaved());
        // The next save compares with what was saved now.
        set_price(state, 0, "12");
        state.editor.write_list(list.clone()).await.unwrap();
        assert_eq!(rows_on_disk(&list), csv(&["12"]));
    });
}

#[test]
fn a_list_saved_to_a_new_file_is_that_file_from_then_on() {
    run(|| async {
        let state = State::new();
        let old = open_with(state, &["10"]).await;
        set_price(state, 0, "11");
        let new = text_of(scratch().join("new.csv"));
        state.editor.write_list(new.clone()).await.unwrap();
        assert_eq!(rows_on_disk(&new), csv(&["11"]));
        assert_eq!(rows_on_disk(&old), csv(&["10"]));
        assert_eq!(list_of(state), Some(new));
        assert!(!state.editor.list_unsaved() && state.editor.unsaved());
    });
}

#[test]
fn a_list_that_another_program_changed_is_not_written_over() {
    run(|| async {
        let state = State::new();
        let list = open_with(state, &["10"]).await;
        set_price(state, 0, "11");
        std::fs::write(&list, csv(&["55"])).unwrap();
        for _ in 0..2 {
            let message = state.editor.write_list(list.clone()).await.unwrap_err();
            assert!(message.contains("another program"), "{message}");
            assert_eq!(rows_on_disk(&list), csv(&["55"]));
            assert_eq!(prices(state), ["11"]);
            assert!(state.editor.list_unsaved());
            assert_eq!(list_of(state), Some(list.clone()));
        }
    });
}

#[test]
fn a_change_while_the_list_is_saved_stays_unsaved() {
    run(|| async {
        let state = State::new();
        let list = open_with(state, &["10"]).await;
        set_price(state, 0, "11");
        interrupted(state.editor.write_list(list), || set_price(state, 0, "12"))
            .await
            .unwrap();
        assert_eq!(prices(state), ["12"]);
        assert!(state.editor.list_unsaved());
    });
}

#[test]
fn saving_the_label_leaves_the_list_unsaved() {
    run(|| async {
        let state = State::new();
        let list = open_with(state, &["10"]).await;
        set_price(state, 0, "11");
        let file = text_of(scratch().join("label.json"));
        state.editor.save(file).await.unwrap();
        assert!(state.editor.list_unsaved());
        assert_eq!(rows_on_disk(&list), csv(&["10"]));
    });
}

#[test]
fn a_label_whose_list_cannot_be_read_is_opened_with_no_rows() {
    run(|| async {
        let state = State::new();
        let gone = text_of(scratch().join("gone.csv"));
        let label = label_file(100.0, Some(gone.clone()));
        let problem = state.editor.open(label.clone()).await.unwrap().unwrap();
        let start = (texts().list.missing)(&gone, "");
        assert!(problem.starts_with(start.trim_end()), "{problem}");
        assert_eq!(path(state), Some(label));
        assert!(state.editor.table.get_untracked().rows.is_empty());
        assert_eq!(list_of(state), Some(gone));
        assert!(!state.editor.unsaved() && !state.editor.list_unsaved());
    });
}
