//! The state of the editor: the label, the list, the selection, the file and
//! undo.

use std::collections::BTreeMap;
use std::sync::Arc;

use barchasb::label::{Label, ListFile, Object};
use barchasb::list::{OpenList, Table};
use nsh_core::prelude::*;

use crate::commands::{in_background, open_label, read_list, save_label, save_list};
use crate::geometry::keep_inside;
use crate::groups::{drop_single_groups, units, with_group};
use crate::objects::{Size, empty_label, give_ids};
use crate::texts::texts;

/// The label and the list at one moment. Every state of the label has its own
/// version.
#[derive(Clone, PartialEq)]
struct Moment {
    label: Label,
    table: Arc<Table>,
    version: u32,
}

#[derive(Default)]
struct Step {
    /// The version of the newest state that there ever was.
    newest_version: u32,
    /// Between `begin` and `end`, all changes are one undo step.
    open: bool,
    changed: bool,
}

/// A label without a list is a list with one row and no columns.
fn no_list() -> Arc<Table> {
    Arc::new(Table {
        names: Vec::new(),
        rows: vec![Vec::new()],
    })
}

/// The table of a list that could not be read.
fn not_read() -> Arc<Table> {
    Arc::new(Table {
        names: Vec::new(),
        rows: Vec::new(),
    })
}

/// `Copy`: closures take it as they take a signal. The methods that read
/// signals are followed when a binding calls them.
#[derive(Clone, Copy)]
pub struct Editor {
    /// Change it only with `change`, so that undo knows about it.
    pub label: Signal<Label>,
    /// The list. Never changed in place: `change_table` takes a new one.
    pub table: Signal<Arc<Table>>,
    /// The sheets of the list, if it is an Excel file.
    pub sheets: Signal<Vec<String>>,
    /// The ids of the selected objects.
    pub selected: Signal<Vec<u32>>,
    /// The file of the label. Not set for a new label.
    pub path: Signal<Option<String>>,
    /// Why an object cannot be drawn, by its id.
    pub errors: Signal<BTreeMap<u32, String>>,
    /// Counts the labels that were opened or begun, so another one can be told
    /// from a change of the same one.
    pub opened: Signal<u32>,
    /// Set to put the cursor in the text field, with the text selected.
    pub focus_text: Signal<bool>,
    /// Another number for every other state of the label.
    pub version: Signal<u32>,
    /// The version that is in the file of the label. Not set if no state of the
    /// label is the one in its file.
    saved_version: Signal<Option<u32>>,
    /// The table as it was read or saved.
    saved_table: Signal<Arc<Table>>,
    past: Signal<Vec<Moment>>,
    future: Signal<Vec<Moment>>,
    step: Stored<Step>,
}

impl Editor {
    /// With an empty label. Call it only while a component is built.
    pub fn new() -> Editor {
        Editor {
            label: signal(empty_label(Size::default())),
            table: signal(no_list()),
            sheets: signal(Vec::new()),
            selected: signal(Vec::new()),
            path: signal(None),
            errors: signal(BTreeMap::new()),
            opened: signal(0),
            focus_text: signal(false),
            version: signal(0),
            saved_version: signal(Some(0)),
            saved_table: signal(no_list()),
            past: signal(Vec::new()),
            future: signal(Vec::new()),
            step: stored(Step::default()),
        }
    }

    pub fn selected_objects(self) -> Vec<Object> {
        self.selected.with(|selected| {
            self.label.with(|label| {
                let objects = label.objects.iter();
                objects
                    .filter(|object| selected.contains(&object.area().id))
                    .cloned()
                    .collect()
            })
        })
    }

    /// The object with this id, as it is now.
    pub fn object(self, id: u32) -> Option<Object> {
        self.label.with(|label| {
            let mut objects = label.objects.iter();
            objects.find(|object| object.area().id == id).cloned()
        })
    }

    /// The selected objects that are not locked: only these can be moved, changed
    /// or deleted.
    pub fn changeable(self) -> Vec<Object> {
        let mut objects = self.selected_objects();
        objects.retain(|object| !object.area().locked);
        objects
    }

    /// What is selected, by what acts as one: whole groups and single objects.
    pub fn selected_units(self) -> Vec<Vec<Object>> {
        let selected = self.selected_objects();
        units(&selected)
            .into_iter()
            .map(|unit| unit.into_iter().cloned().collect())
            .collect()
    }

    pub fn unsaved(self) -> bool {
        self.saved_version.get() != Some(self.version.get())
    }

    pub fn list_unsaved(self) -> bool {
        self.table
            .with(|table| self.saved_table.with(|saved| table != saved))
    }

    pub fn can_undo(self) -> bool {
        self.past.with(|past| !past.is_empty())
    }

    pub fn can_redo(self) -> bool {
        self.future.with(|future| !future.is_empty())
    }

    /// Starts a step of many changes, such as a drag or a stay in a text field.
    pub fn begin(self) {
        self.end();
        self.step.with(|step| step.open = true);
    }

    /// Changes the label. Objects that would leave the label are kept inside.
    pub fn change(self, edit: impl FnOnce(&mut Label)) {
        self.in_step(|| {
            self.version.set(self.new_version());
            self.label.update(|label| {
                edit(label);
                keep_inside(label);
                drop_single_groups(label);
            });
        });
    }

    pub fn change_object(self, id: u32, edit: impl FnOnce(&mut Object)) {
        self.change(|label| {
            let object = label.objects.iter_mut().find(|o| o.area().id == id);
            if let Some(object) = object {
                edit(object);
            }
        });
    }

    /// Takes a new table. The label does not become unsaved.
    pub fn change_table(self, table: Arc<Table>) {
        self.in_step(|| self.table.set(table));
    }

    fn new_version(self) -> u32 {
        self.step.with(|step| {
            step.newest_version += 1;
            step.newest_version
        })
    }

    fn in_step(self, edit: impl FnOnce()) {
        batch(|| {
            let alone = !self.step.with(|step| step.open);
            if alone {
                self.begin();
            }
            if !self
                .step
                .with(|step| std::mem::replace(&mut step.changed, true))
            {
                let now = self.now();
                self.past.update(|past| past.push(now));
            }
            edit();
            if alone {
                self.end();
            }
        });
    }

    /// Ends the step. A step that changed nothing in the end is forgotten.
    pub fn end(self) {
        let changed = self.step.with(|step| {
            step.open = false;
            std::mem::take(&mut step.changed)
        });
        if !changed {
            return;
        }
        let (same_label, same_table, version) = self.past.with_untracked(|past| {
            // A step that changed something has put the state before it there.
            let before = past.last().unwrap();
            (
                self.label.with_untracked(|label| *label == before.label),
                self.table.with_untracked(|table| *table == before.table),
                before.version,
            )
        });
        batch(|| {
            if same_label {
                self.version.set(version);
            }
            if same_label && same_table {
                self.past.update(|past| {
                    past.pop();
                });
            } else {
                self.future.set(Vec::new());
            }
        });
    }

    pub fn undo(self) {
        self.go(self.past, self.future);
    }

    pub fn redo(self) {
        self.go(self.future, self.past);
    }

    /// Shows the last state of `from`, and puts the one of now into `to`.
    fn go(self, from: Signal<Vec<Moment>>, to: Signal<Vec<Moment>>) {
        self.end();
        let Some(moment) = from.with_untracked(|from| from.last().cloned()) else {
            return;
        };
        batch(|| {
            from.update(|from| {
                from.pop();
            });
            let now = self.now();
            to.update(|to| to.push(now));
            self.show(moment);
        });
    }

    pub fn select(self, ids: Vec<u32>) {
        self.selected.set(ids);
    }

    /// Selects the object with its group.
    pub fn select_whole(self, id: u32) {
        let ids = self.label.with_untracked(|label| with_group(label, id));
        self.select(ids);
    }

    /// Adds the object with its group to the selection, or removes them.
    pub fn toggle(self, id: u32) {
        let ids = self.label.with_untracked(|label| with_group(label, id));
        let mut selected = self.selected.get_untracked();
        if selected.contains(&id) {
            selected.retain(|selected| !ids.contains(selected));
        } else {
            for id in ids {
                if !selected.contains(&id) {
                    selected.push(id);
                }
            }
        }
        self.select(selected);
    }

    /// Puts a new object on the label and selects it.
    pub fn add(self, object: Object) {
        let id = object.area().id;
        batch(|| {
            self.change(|label| label.objects.push(object));
            self.select(vec![id]);
        });
    }

    pub fn new_label(self, size: Size) {
        self.load(empty_label(size), None, None);
    }

    /// Fails with a message for the user if the label cannot be read: then the old
    /// one stays. If only its list cannot be read, the label is opened all the
    /// same, and the message about the list is returned.
    pub async fn open(self, path: String) -> Result<Option<String>, String> {
        let file = path.clone();
        let label = in_background(move || open_label(&file)).await?;
        Ok(self.take(label, Some(path)).await)
    }

    /// The same for a design. It has no file, so it is never written over.
    pub async fn use_design(self, label: Label) -> Option<String> {
        self.take(label, None).await
    }

    /// Puts a label in the window, with its list. Returns why the list is missing.
    async fn take(self, label: Label, path: Option<String>) -> Option<String> {
        let mut read = None;
        let mut problem = None;
        if let Some(list) = label.list.clone() {
            let file = list.file.clone();
            match in_background(move || read_list(&list.file, list.sheet.as_deref())).await {
                Ok(list) => read = Some(list),
                Err(message) => problem = Some((texts().list.missing)(&file, &message)),
            }
        }
        self.load(label, path, read);
        problem
    }

    /// Fails with a message for the user.
    pub async fn save(self, path: String) -> Result<(), String> {
        self.end();
        // The label can change while it is being saved.
        let version = self.version.get_untracked();
        let label = self.label.get_untracked();
        let file = path.clone();
        in_background(move || save_label(&file, label)).await?;
        batch(|| {
            self.path.set(Some(path));
            self.saved_version.set(Some(version));
        });
        Ok(())
    }

    /// Takes another list, or none. Which file is the list is not part of undo,
    /// so that undo never puts the rows of one file into another.
    pub fn use_list(self, file: Option<ListFile>, read: Option<OpenList>) {
        self.end();
        batch(|| {
            self.set_list_file(file);
            match read {
                Some(read) => {
                    self.sheets.set(read.sheets);
                    self.replace_table(Arc::new(read.table));
                }
                None => {
                    self.sheets.set(Vec::new());
                    self.replace_table(no_list());
                }
            }
        });
    }

    /// True if the file holds another table than the one that was read or saved.
    pub fn changed_on_disk(self, read: &OpenList) -> bool {
        self.saved_table
            .with_untracked(|saved| **saved != read.table)
    }

    /// The same file was read again. True if the table is another one now.
    pub fn read_again(self, read: OpenList) -> bool {
        self.end();
        batch(|| {
            self.sheets.set(read.sheets);
            let same = self.table.with_untracked(|table| **table == read.table);
            if same && !untracked(|| self.list_unsaved()) {
                return false;
            }
            self.replace_table(Arc::new(read.table));
            true
        })
    }

    /// Writes the list to `file`, which becomes the list of the label. Over its
    /// own file it fails if another program has changed that. Fails with a
    /// message.
    pub async fn write_list(self, file: String) -> Result<(), String> {
        self.end();
        // The table can change while it is being saved.
        let before = self.table.get_untracked();
        // Empty rows are not read back, so they are not written.
        let is_full = |row: &&Vec<String>| row.iter().any(|cell| !cell.trim().is_empty());
        let rows: Vec<Vec<String>> = before.rows.iter().filter(is_full).cloned().collect();
        let table = if rows.len() == before.rows.len() {
            before.clone()
        } else {
            Arc::new(Table {
                names: before.names.clone(),
                rows,
            })
        };
        let own = self
            .label
            .with_untracked(|label| label.list.as_ref().is_some_and(|list| list.file == file));
        let old = own.then(|| self.saved_table.get_untracked());
        let (path, written) = (file.clone(), table.clone());
        in_background(move || save_list(&path, &written, old.as_deref())).await?;
        batch(|| {
            if !own {
                self.set_list_file(Some(ListFile {
                    file: file.clone(),
                    sheet: None,
                }));
                self.sheets.set(Vec::new());
            }
            self.saved_table.set(table.clone());
            let unchanged = Arc::ptr_eq(&self.table.get_untracked(), &before);
            if unchanged && table != before {
                self.change_table(table.clone());
            }
        });
        // In case the file is read back differently from how it was written.
        let read = in_background(move || read_list(&file, None)).await?;
        if read.table != *table {
            batch(|| self.replace_table(Arc::new(read.table)));
        }
        Ok(())
    }

    /// The new table takes the place of the old one in all undo states too.
    fn replace_table(self, table: Arc<Table>) {
        self.table.set(table.clone());
        self.saved_table.set(table.clone());
        let version = self.version.get_untracked();
        for states in [self.past, self.future] {
            states.update(|states| {
                for state in states.iter_mut() {
                    state.table = table.clone();
                }
                // A step that only changed the old table would now change nothing.
                let versions: Vec<u32> = states.iter().map(|state| state.version).collect();
                let next = versions.iter().skip(1).copied().chain([version]);
                let kept: Vec<bool> = versions.iter().zip(next).map(|(v, n)| *v != n).collect();
                let mut kept = kept.iter();
                states.retain(|_| kept.next() == Some(&true));
            });
        }
    }

    fn set_list_file(self, list: Option<ListFile>) {
        if self.label.with_untracked(|label| label.list == list) {
            return;
        }
        for states in [self.past, self.future] {
            states.update(|states| {
                for state in states {
                    state.label.list = list.clone();
                }
            });
        }
        self.label.update(|label| label.list = list);
        // No state of the label is the one in its file now.
        self.saved_version.set(None);
    }

    fn load(self, mut label: Label, path: Option<String>, read: Option<OpenList>) {
        self.end();
        give_ids(&mut label);
        drop_single_groups(&mut label);
        let (table, sheets) = match read {
            Some(read) => (Arc::new(read.table), read.sheets),
            None if label.list.is_some() => (not_read(), Vec::new()),
            None => (no_list(), Vec::new()),
        };
        batch(|| {
            self.opened.update(|opened| *opened += 1);
            self.label.set(label);
            self.path.set(path);
            self.selected.set(Vec::new());
            self.errors.set(BTreeMap::new());
            self.table.set(table.clone());
            self.saved_table.set(table);
            self.sheets.set(sheets);
            self.past.set(Vec::new());
            self.future.set(Vec::new());
            let version = self.new_version();
            self.version.set(version);
            self.saved_version.set(Some(version));
        });
    }

    fn now(self) -> Moment {
        Moment {
            label: self.label.get_untracked(),
            table: self.table.get_untracked(),
            version: self.version.get_untracked(),
        }
    }

    fn show(self, moment: Moment) {
        let mut selected = self.selected.get_untracked();
        let objects = &moment.label.objects;
        selected.retain(|&id| objects.iter().any(|object| object.area().id == id));
        self.label.set(moment.label);
        self.table.set(moment.table);
        self.version.set(moment.version);
        self.selected.set(selected);
    }
}

impl Default for Editor {
    fn default() -> Self {
        Self::new()
    }
}
