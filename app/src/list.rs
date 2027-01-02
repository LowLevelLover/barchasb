//! What the window makes of the list: the values of all rows, the row on the
//! label, the ticked rows and what is wrong with each row. Also the changes of
//! its cells.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::sync::mpsc;
use std::time::Duration;

use barchasb::columns::{Cell, Values};
use barchasb::dates::{Day, today};
use barchasb::fill::names_in;
use barchasb::label::{Column, ListFile, Object};
use barchasb::list::Table;
use barchasb::numbers::to_normal_digits;
use barchasb::painter::Problem;
use nsh_core::prelude::*;

use crate::commands;
use crate::editor::Editor;
use crate::leave_field;
use crate::objects::{ObjectType, takes_picture_from_list};
use crate::pictures::Content;
use crate::state::State;
use crate::texts::texts;

/// The check starts this long after the last change.
const CHECK_AFTER: Duration = Duration::from_millis(300);
/// Results of the check are shown in bunches, this often.
const SHOW_EVERY: Duration = Duration::from_millis(100);
/// The height of the list under the label at the start, in points.
const HEIGHT: f32 = 240.0;
/// The list is never made smaller than this, and leaves this much of the window
/// above it, for the label.
pub const SMALLEST: f32 = 140.0;
pub const LABEL_SPACE: f32 = 200.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Colour {
    Red,
    Yellow,
}

/// What `values` were calculated from.
#[derive(Clone)]
struct Calculated {
    table: Arc<Table>,
    columns: BTreeMap<String, Column>,
    day: Day,
}

#[derive(Clone, Copy)]
pub struct List {
    /// The list is shown under the label, or fills the page.
    pub open: Signal<bool>,
    pub full: Signal<bool>,
    /// The height of the list under the label, in points.
    pub height: Signal<f32>,
    /// What the user typed to filter the rows shown in the table.
    pub search: Signal<String>,
    /// Set when the search field should take the focus (Ctrl+F).
    pub focus_search: Signal<bool>,
    /// The matching rows in ascending order. Not set when search is empty.
    pub matching_rows: Memo<Option<Arc<Vec<usize>>>>,
    /// Not set until they are calculated for the first time.
    pub values: Signal<Option<Arc<Values>>>,
    /// The ticked rows, counted from 0.
    pub ticked: Signal<BTreeSet<usize>>,
    /// By row. Not set for a row that was not checked yet.
    pub problems: Signal<Arc<Vec<Option<Vec<Problem>>>>>,
    /// How many rows the running check has done.
    pub checked: Signal<usize>,
    /// The rows of each colour.
    pub red: Memo<Vec<usize>>,
    pub yellow: Memo<Vec<usize>>,
    /// Counts the calls of `reset`.
    pub resets: Signal<u32>,

    editor: Editor,
    current: Signal<usize>,
    calculating: Signal<bool>,
    /// Counts how often the files of the pictures were read again.
    reads: Signal<u32>,
    /// What the last check has looked at. Not set while the next one waits.
    checked_values: Signal<Option<Arc<Values>>>,
    checked_version: Signal<Option<u32>>,

    calculated: Stored<Option<Calculated>>,
    /// Counts the calculations.
    calculation: Stored<u64>,
    /// The wait before the next check.
    timer: Stored<Option<Spawned<()>>>,
    /// The running check.
    check: Stored<Option<Spawned<()>>>,
    /// The window's root: what runs for the list goes on with it.
    owner: Owner,
}

impl List {
    /// Only while the root component is built.
    pub fn new(editor: Editor) -> List {
        let problems = signal(Arc::new(Vec::new()));
        let search = signal(String::new());
        // Every new `Arc` counts, also with the same values: then all rows
        // are checked again.
        let values = signal_with(None, SignalEquals::Never);
        let matching_rows = computed(move || {
            let query = search.get();
            if query.trim().is_empty() {
                return None;
            }
            let table = editor.table.get();
            values.with(|values| Some(Arc::new(filter_rows(&table, values.as_deref(), &query))))
        });
        List {
            open: signal(false),
            full: signal(false),
            height: signal(HEIGHT),
            search,
            focus_search: signal(false),
            matching_rows,
            values,
            ticked: signal(BTreeSet::new()),
            problems,
            checked: signal(0),
            red: computed(move || rows_of(Colour::Red, problems)),
            yellow: computed(move || rows_of(Colour::Yellow, problems)),
            resets: signal(0),
            editor,
            current: signal(0),
            calculating: signal(false),
            reads: signal(0),
            checked_values: signal_with(None, SignalEquals::Never),
            checked_version: signal(None),
            calculated: stored(None),
            calculation: stored(0),
            timer: stored(None),
            check: stored(None),
            owner: Owner::current(),
        }
    }

    /// The height of the list under the label as it is shown: the chosen one,
    /// but less in a low window, so that a part of the label stays in view.
    pub fn shown_height(&self) -> f32 {
        let most = (window().height.0 - LABEL_SPACE).max(SMALLEST);
        self.height.get().min(most)
    }

    /// What the middle of the window leaves free for the list under it. It is
    /// the same when the list fills the page: the label stays as it is there.
    pub fn room(&self) -> Points {
        px(if self.open.get() {
            self.shown_height()
        } else {
            0.0
        })
    }

    pub fn has_list(&self) -> bool {
        self.editor.label.with(|label| label.list.is_some())
    }

    /// How many rows the list has. 0 while there are no values.
    pub fn row_count(&self) -> usize {
        self.values
            .with(|values| values.as_ref().map_or(0, |values| values.rows.len()))
    }

    /// The names in `values`: also `today`, and unlike `column_names()` they come
    /// a moment after a change.
    pub fn value_names(&self) -> Vec<String> {
        self.values.with(|values| {
            values
                .as_ref()
                .map_or(Vec::new(), |values| values.names.clone())
        })
    }

    /// The names of all columns but `today`, also of the calculated ones. They
    /// are right at once, while `values` come a moment after a change.
    pub fn column_names(&self) -> Vec<String> {
        // Calculated without any row, only the names are left to make.
        let no_rows = self.editor.table.with(|table| Table {
            names: table.names.clone(),
            rows: Vec::new(),
        });
        let values = self
            .editor
            .label
            .with(|label| commands::calculate(&no_rows, &label.columns));
        let mut names = values.names;
        names.retain(|name| name != "today");
        names
    }

    /// The row on the label, counted from 0.
    pub fn current(&self) -> usize {
        self.current.get().min(self.row_count().saturating_sub(1))
    }

    /// It can be set beyond the end.
    pub fn set_current(&self, row: usize) {
        self.current.set(row);
    }

    /// True from a change until every row is checked, and after something failed.
    pub fn checking(&self) -> bool {
        self.calculating.get()
            || !same_values(&self.checked_values.get(), &self.values.get())
            || self.checked_version.get() != Some(self.editor.version.get())
            || self.checked.get() < self.row_count()
    }

    pub fn colour(&self, row: usize) -> Option<Colour> {
        self.problems.with(|problems| colour_of(problems.get(row)?))
    }

    /// What is wrong with one row. Not set for a row that was not checked yet.
    pub fn problems_of(&self, row: usize) -> Option<Vec<Problem>> {
        self.problems
            .with(|problems| problems.get(row).cloned().flatten())
    }

    /// Why the value of a cell cannot be printed: it is wrong by itself, or for
    /// an object that takes only this value. Of several values, no one knows
    /// which is wrong.
    pub fn cell_error(&self, row: usize, name: &str) -> Option<String> {
        let error = self.values.with(|values| {
            let values = values.as_ref()?;
            let column = values.names.iter().position(|one| one == name)?;
            values.rows.get(row)?.get(column)?.error.clone()
        });
        if let Some(error) = error {
            return Some((texts().message)(&error));
        }
        let problems = self.problems_of(row)?;
        problems.iter().find_map(|problem| {
            let Problem::Broken { object, message } = problem else {
                return None;
            };
            // Since the check, the object may have been deleted.
            let object = self
                .editor
                .label
                .with(|label| label.objects.get(*object).cloned())?;
            let (names, _, _) = self.drawn_with(&object, row);
            (names == [name]).then(|| (texts().object_error)(ObjectType::of(&object), message))
        })
    }

    /// What an object is drawn with: the columns it names, with the values of
    /// the row.
    pub fn drawn_with(
        &self,
        object: &Object,
        row: usize,
    ) -> (Vec<String>, Vec<Cell>, Option<ListFile>) {
        let used = names_in(object.content().unwrap_or_default());
        // A picture from the list needs the list also without a name: for its
        // folder.
        let takes_values = !used.is_empty() || takes_picture_from_list(object);
        self.values.with(|values| {
            let Some((values, cells)) = values
                .as_ref()
                .and_then(|values| Some((values, values.rows.get(row)?)))
            // Without a row, as of a list that is missing, the names stay as
            // written.
            else {
                return Default::default();
            };
            if !takes_values {
                return Default::default();
            }
            let (names, cells) = used
                .iter()
                .filter_map(|used| {
                    let column = values.names.iter().position(|name| name == used)?;
                    Some((used.to_string(), cells[column].clone()))
                })
                .unzip();
            let list = self.editor.label.with(|label| label.list.clone());
            (names, cells, list)
        })
    }

    /// Everything the picture of an object depends on, without its position.
    pub fn content(&self, object: &Object, row: usize) -> Content {
        let mut object = object.clone();
        let area = object.area_mut();
        area.id = 0;
        area.x_mm = 0.0;
        area.y_mm = 0.0;
        area.group = None;
        area.locked = false;
        area.not_printed = false;
        let (names, cells, list) = self.drawn_with(&object, row);
        // The file of a picture can be another one, with the same path.
        let reads = takes_picture_from_list(&object).then(|| self.reads.get());
        Content {
            object,
            names,
            cells,
            list,
            reads,
        }
    }

    /// The files of the pictures from the list may be others now: draws them and
    /// checks all rows again.
    pub fn read_pictures_again(&self) {
        let pictures = self
            .editor
            .label
            .with_untracked(|label| label.objects.iter().any(takes_picture_from_list));
        let Some(values) = self.values.get_untracked() else {
            return;
        };
        if !pictures {
            return;
        }
        self.reads.update(|reads| *reads += 1);
        // The same values in a new `Arc`, so that the check starts again.
        self.values.set(Some(Arc::new((*values).clone())));
    }

    /// Shows the next row of this colour, after the last one the first again.
    pub fn go_to_next(&self, colour: Colour) {
        let rows = match colour {
            Colour::Red => self.red.get_untracked(),
            Colour::Yellow => self.yellow.get_untracked(),
        };
        let current = self.current();
        let next = rows.iter().find(|&&row| row > current).or(rows.first());
        if let Some(&row) = next {
            self.set_current(row);
        }
    }

    /// Shows the next row that matches the search on the label, or the first one.
    pub fn go_to_next_match(&self) {
        let Some(rows) = self.matching_rows.get_untracked() else {
            return;
        };
        let current = self.current();
        let next = match rows.binary_search(&current) {
            Ok(at) => rows.get(at + 1).or(rows.first()),
            Err(_) => rows.first(),
        };
        if let Some(&row) = next {
            self.set_current(row);
        }
    }

    /// Another label or list: nothing of the old one stays.
    pub fn reset(&self) {
        self.resets.update(|resets| *resets += 1);
        self.current.set(0);
        self.search.set(String::new());
        self.focus_search.set(false);
        self.ticked.update(|ticked| ticked.clear());
        self.problems.set(Arc::new(Vec::new()));
        self.checked_values.set(None);
        if let Some(check) = self.check.replace(None) {
            check.cancel();
        }
    }

    pub fn set_cell(&self, row: usize, column: usize, value: String) {
        self.change_table(|table| table.rows[row][column] = value);
    }

    pub fn add_row(&self) {
        let rows = self.editor.table.with_untracked(|table| table.rows.len());
        self.change_table(|table| table.rows.push(vec![String::new(); table.names.len()]));
        self.search.set(String::new());
        self.set_current(rows);
    }

    /// An empty column of the list.
    pub fn add_column(&self, name: String) {
        self.change_table(|table| {
            table.names.push(name);
            for row in &mut table.rows {
                row.push(String::new());
            }
        });
    }

    fn change_table(&self, change: impl FnOnce(&mut Table)) {
        let mut table = (*self.editor.table.get_untracked()).clone();
        change(&mut table);
        self.editor.change_table(Arc::new(table));
    }

    /// Calculates what is out of date: all rows, if it is another day by now.
    pub fn refresh(&self, state: State) {
        let table = self.editor.table.get_untracked();
        let columns = self
            .editor
            .label
            .with_untracked(|label| label.columns.clone());
        self.calculate(state, table, columns);
    }

    fn calculate(&self, state: State, table: Arc<Table>, columns: BTreeMap<String, Column>) {
        let day = today();
        // After a change of cells, the other rows keep their values.
        let before = self.calculated.get().filter(|before| {
            before.columns == columns && before.day == day && before.table.names == table.names
        });
        let changed: Vec<usize> = (0..table.rows.len())
            .filter(|&row| {
                before
                    .as_ref()
                    .is_none_or(|before| before.table.rows.get(row) != Some(&table.rows[row]))
            })
            .collect();
        // An older calculation that is still running is not wanted any more.
        let calculation = self.calculation.with(|count| {
            *count += 1;
            *count
        });
        let same_rows = before.is_some_and(|before| before.table.rows.len() == table.rows.len());
        if changed.is_empty() && same_rows {
            self.calculating.set(false);
            return;
        }

        self.calculating.set(true);
        let list = *self;
        let part = Table {
            names: table.names.clone(),
            rows: changed.iter().map(|&row| table.rows[row].clone()).collect(),
        };
        let part_columns = columns.clone();
        self.owner.run(|| {
            spawn(async move {
                let part =
                    commands::in_background(move || Ok(commands::calculate(&part, &part_columns)));
                let part = part.await;
                if list.calculation.get() != calculation {
                    return;
                }
                let part = match part {
                    Ok(part) => part,
                    // `calculating` stays true, so that the old values are not
                    // checked and printed. The next change or print window
                    // calculates again.
                    Err(message) => return state.files.error.set(Some(message)),
                };
                // Pressed by now: it is calculated again when the pointer is
                // let go.
                if !state.live.pressed.get_untracked() {
                    list.take_values(&changed, part, table.rows.len());
                    list.calculated.replace(Some(Calculated {
                        table,
                        columns,
                        day,
                    }));
                }
                list.calculating.set(false);
            })
        });
    }

    /// Puts the calculated rows `changed` among the values of the other rows.
    fn take_values(&self, changed: &[usize], part: Values, rows: usize) {
        let mut all = self
            .values
            .with_untracked(|values| values.as_ref().map(|values| values.rows.clone()))
            .unwrap_or_default();
        let old_rows = all.len();
        all.resize(rows, Vec::new());
        for (&row, cells) in changed.iter().zip(part.rows) {
            all[row] = cells;
        }
        batch(|| {
            self.values.set(Some(Arc::new(Values {
                names: part.names,
                rows: all,
            })));
            // Ticks are row numbers: rows put in or taken out before the end move them.
            if rows != old_rows && changed.first().is_some_and(|&row| row < old_rows) {
                self.ticked.update(|ticked| ticked.clear());
            }
            if self
                .ticked
                .with_untracked(|ticked| ticked.last() >= Some(&rows))
            {
                self.ticked
                    .update(|ticked| ticked.retain(|&row| row < rows));
            }
        });
    }

    fn check_rows(&self, state: State) {
        let Some(values) = self.values.get_untracked() else {
            return;
        };
        // It is started again when the pointer is let go, or the values are there.
        if state.live.pressed.get_untracked() || self.calculating.get_untracked() {
            return;
        }
        self.checked_values.set(Some(values.clone()));
        self.checked_version
            .set(Some(self.editor.version.get_untracked()));
        self.checked.set(0);

        let list = *self;
        let label = self.editor.label.get_untracked();
        let rows = values.rows.len();
        let task = self.owner.run(|| {
            spawn(async move {
                let (sender, receiver) = mpsc::channel();
                let checking = blocking(move || commands::check_rows(&label, &values, sender));
                let mut arrived = Vec::new();
                let mut done = 0;
                loop {
                    timer(SHOW_EVERY).await;
                    // Asked first: then nothing is left in the channel after it.
                    let finished = checking.is_finished();
                    arrived.extend(receiver.try_iter());
                    if state.live.pressed.get_untracked() {
                        continue;
                    }
                    let mut problems = (*list.problems.get_untracked()).clone();
                    problems.resize(rows, None);
                    done += arrived.len();
                    for (row, found) in arrived.drain(..) {
                        problems[row] = Some(found);
                    }
                    batch(|| {
                        list.problems.set(Arc::new(problems));
                        list.checked.set(done);
                    });
                    if done == rows || finished {
                        break;
                    }
                }
                if let Err(error) = checking.await {
                    state.files.error.set(Some(error.to_string()));
                }
            })
        });
        // The old check stops: nobody receives its rows any more.
        if let Some(old) = self.check.replace(Some(task)) {
            old.cancel();
        }
    }
}

/// Shows or hides the list under the label.
pub fn toggle(state: State) {
    leave_field(state);
    // First this: a list that fills the page then slides from there and goes on
    // down. The other way round, the slide stops it on its way out.
    state.list.full.set(false);
    state.list.focus_search.set(false);
    state.list.open.update(|open| *open = !*open);
}

/// Opens the list if needed and puts the cursor into its search field.
pub fn focus_search(state: State) {
    if !state.list.has_list() {
        return;
    }
    leave_field(state);
    state.list.open.set(true);
    state.list.focus_search.set(true);
}

/// The rows of `table` (and of its calculated columns in `values`) that contain
/// every word of `query`, ignoring case and English/Persian/Arabic digits.
fn filter_rows(table: &Table, values: Option<&Values>, query: &str) -> Vec<usize> {
    let query = normalize(query);
    let terms: Vec<&str> = query.split_whitespace().collect();
    if terms.is_empty() {
        return (0..table.rows.len()).collect();
    }
    // Calculated columns shown in the table: not in the file, and not the
    // hidden `today` column.
    let calculated: Vec<usize> = values.map_or_else(Vec::new, |values| {
        values
            .names
            .iter()
            .enumerate()
            .filter(|(_, name)| name.as_str() != "today" && !table.names.contains(*name))
            .map(|(index, _)| index)
            .collect()
    });

    let mut text = String::new();
    table
        .rows
        .iter()
        .enumerate()
        .filter(|&(row, file_cells)| {
            text.clear();
            for cell in file_cells {
                text.push_str(cell);
                text.push('\n');
            }
            if let Some(cells) = values.and_then(|values| values.rows.get(row)) {
                for &col in &calculated {
                    if let Some(cell) = cells.get(col) {
                        text.push_str(&cell.shown);
                        text.push('\n');
                        if cell.plain != cell.shown {
                            text.push_str(&cell.plain);
                            text.push('\n');
                        }
                    }
                }
            }
            let haystack = normalize(&text);
            terms.iter().all(|term| haystack.contains(term))
        })
        .map(|(row, _)| row)
        .collect()
}

/// Lowercase, with Persian and Arabic digits and letters unified.
fn normalize(text: &str) -> String {
    to_normal_digits(text)
        .replace('ك', "ک")
        .replace(['ي', 'ى'], "ی")
        .replace('٫', ".")
        .to_lowercase()
}

/// Calculates and checks after every change. Call it once, from the root
/// component.
pub fn watch(state: State) {
    let list = state.list;
    let pressed = state.live.pressed;
    // Nothing changes while the pointer is down, so that a drag stays smooth.
    effect(move || {
        if pressed.get() {
            return;
        }
        let table = list.editor.table.get();
        let columns = list.editor.label.with(|label| label.columns.clone());
        untracked(|| list.calculate(state, table, columns));
    });

    effect(move || {
        if pressed.get() || list.calculating.get() {
            return;
        }
        let values = list.values.get();
        let version = list.editor.version.get();
        // Another label or list can have the same values as the old one.
        list.resets.get();
        untracked(|| {
            let done = same_values(&list.checked_values.get(), &values)
                && list.checked_version.get() == Some(version);
            if done {
                return;
            }
            // Also if the change is taken back before the check starts.
            list.checked_values.set(None);
            list.checked.set(0);
            let next = list
                .owner
                .run(|| set_timeout(CHECK_AFTER, move || list.check_rows(state)));
            if let Some(last) = list.timer.replace(Some(next)) {
                last.cancel();
            }
        });
    });
}

fn same_values(one: &Option<Arc<Values>>, other: &Option<Arc<Values>>) -> bool {
    one.as_ref().map(Arc::as_ptr) == other.as_ref().map(Arc::as_ptr)
}

/// Not set for a row that is right, or that was not checked yet.
fn colour_of(problems: &Option<Vec<Problem>>) -> Option<Colour> {
    let problems = problems.as_ref().filter(|problems| !problems.is_empty())?;
    let broken = problems
        .iter()
        .any(|problem| matches!(problem, Problem::Broken { .. }));
    Some(if broken { Colour::Red } else { Colour::Yellow })
}

fn rows_of(colour: Colour, problems: Signal<Arc<Vec<Option<Vec<Problem>>>>>) -> Vec<usize> {
    problems.with(|problems| {
        problems
            .iter()
            .enumerate()
            .filter(|(_, found)| colour_of(found) == Some(colour))
            .map(|(row, _)| row)
            .collect()
    })
}
