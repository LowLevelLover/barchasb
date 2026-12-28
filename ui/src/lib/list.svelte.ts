// What the window makes of the list: the values of all rows, the row on the
// label, the ticked rows and what is wrong with each row. Also the changes of
// its cells.

import { untrack } from 'svelte';
import { SvelteSet } from 'svelte/reactivity';
import {
  calculate,
  checkRows,
  toFileObject,
  today,
  type Cell,
  type Problem,
  type Table,
  type Values,
} from './backend';
import { editor } from './editor.svelte';
import { files, leaveField } from './files.svelte';
import { live } from './gestures.svelte';
import { fromList, isCode, type LabelObject, type ListFile } from './label';
import { texts } from './texts';

/** The check starts this long after the last change, in milliseconds. */
const CHECK_AFTER = 300;
/** Results of the check are shown in bunches, this often. */
const SHOW_EVERY = 100;
/** A column named in a text: {price}. */
const NAMES = /\{([^{}"\r\n]+)\}/g;

export type Colour = 'red' | 'yellow';

class List {
  /** The list is shown under the label, or fills the page. */
  open = $state(false);
  full = $state(false);
  /** The height of the list under the label, in pixels. */
  height = $state(240);
  /** Not set until they are calculated for the first time. */
  values = $state.raw<Values>();
  /** The ticked rows, counted from 0. */
  ticked = new SvelteSet<number>();
  /** By row. Not set for a row that was not checked yet. */
  problems = $state.raw<(Problem[] | undefined)[]>([]);
  /** How many rows the running check has done. */
  checked = $state(0);
  /** The rows of each colour. */
  red = $derived(this.#rowsOf('red'));
  yellow = $derived(this.#rowsOf('yellow'));

  /** Counts the calls of `reset`. */
  resets = $state(0);

  #current = $state(0);
  #calculating = $state(false);
  /** Counts how often the files of the pictures were read again. */
  #reads = $state(0);
  /** What the last check has looked at. Not set while the next one waits. */
  #checkedValues = $state.raw<Values>();
  #checkedVersion = $state<number>();

  /** What `values` were calculated from. */
  #calculated?: { table: Table; columns: string; day: string };
  #calculation = 0;
  #check = 0;
  #timer?: ReturnType<typeof setTimeout>;

  get hasList(): boolean {
    return editor.label.list !== undefined;
  }

  /** The row on the label, counted from 0. It can be set beyond the end. */
  get current(): number {
    const last = (this.values?.rows.length ?? 0) - 1;
    return Math.max(0, Math.min(this.#current, last));
  }

  set current(row: number) {
    this.#current = row;
  }

  /** True from a change until every row is checked, and after something failed. */
  get checking(): boolean {
    return (
      this.#calculating ||
      this.#checkedValues !== this.values ||
      this.#checkedVersion !== editor.version ||
      this.checked < (this.values?.rows.length ?? 0)
    );
  }

  toggle() {
    leaveField();
    this.open = !this.open;
    this.full = false;
  }

  colour(row: number): Colour | undefined {
    const problems = this.problems[row];
    if (!problems?.length) return;
    return problems.some((problem) => problem.kind === 'broken') ? 'red' : 'yellow';
  }

  /** Why the value of a cell cannot be printed: it is wrong by itself, or for an
      object that takes only this value. Of several values, no one knows which is wrong. */
  cellError(row: number, name: string): string | undefined {
    const cell = this.values?.rows[row]?.[this.values.names.indexOf(name)];
    if (cell?.error) return texts.message(cell.error);
    for (const problem of this.problems[row] ?? []) {
      // Since the check, the object may have been deleted.
      const object = editor.label.objects[problem.object];
      if (problem.kind !== 'broken' || !object) continue;
      const { names } = this.drawnWith(object, row);
      if (names.length === 1 && names[0] === name) {
        return texts.objectError(object.type, problem.message);
      }
    }
  }

  /** What an object is drawn with: the columns it names, with the values of the row. */
  drawnWith(
    object: LabelObject,
    index = this.current,
  ): { names: string[]; cells: Cell[]; list?: ListFile } {
    let written = '';
    if (object.type === 'text') written = object.text;
    else if (isCode(object)) written = object.data;
    else if (object.type === 'image') written = object.file ?? '';
    const used = [...written.matchAll(NAMES)].map((match) => match[1]);
    const row = this.values?.rows[index];
    // Without a row, as of a list that is missing, the names stay as written.
    // A picture from the list needs the list also without a name: for its folder.
    if ((used.length === 0 && !fromList(object)) || !row) return { names: [], cells: [] };
    const names = used.filter((name) => this.values!.names.includes(name));
    const cells = names.map((name) => row[this.values!.names.indexOf(name)]);
    return { names, cells, list: editor.label.list };
  }

  /**
   * Everything the picture of an object depends on, without its position. An
   * equal text is an equal picture.
   */
  content(object: LabelObject, row = this.current): string {
    return JSON.stringify({
      object: {
        ...toFileObject(object),
        x_mm: 0,
        y_mm: 0,
        group: undefined,
        locked: undefined,
        not_printed: undefined,
      },
      ...this.drawnWith(object, row),
      // The file of a picture can be another one, with the same path.
      reads: fromList(object) ? this.#reads : undefined,
    });
  }

  /** The files of the pictures from the list may be others now: draws them and
      checks all rows again. */
  readPicturesAgain() {
    if (!this.values || !editor.label.objects.some(fromList)) return;
    this.#reads += 1;
    // The same values in a new object, so that the check starts again.
    this.values = { ...this.values };
  }

  /** Shows the next row of this colour, after the last one the first again. */
  goToNext(colour: Colour) {
    const rows = this[colour];
    this.current = rows.find((row) => row > this.current) ?? rows[0];
  }

  /** Another label or list: nothing of the old one stays. */
  reset() {
    this.resets += 1;
    this.current = 0;
    this.ticked.clear();
    this.problems = [];
    this.#checkedValues = undefined;
    this.#check += 1;
  }

  setCell(row: number, column: number, value: string) {
    const { names, rows } = editor.table;
    const cells = [...rows[row]];
    cells[column] = value;
    editor.changeTable({ names, rows: rows.map((old, i) => (i === row ? cells : old)) });
  }

  addRow() {
    const { names, rows } = editor.table;
    editor.changeTable({ names, rows: [...rows, names.map(() => '')] });
    this.current = rows.length;
  }

  /** An empty column of the list. */
  addColumn(name: string) {
    const { names, rows } = editor.table;
    editor.changeTable({ names: [...names, name], rows: rows.map((row) => [...row, '']) });
  }

  /** Calculates what is out of date: all rows, if it is another day by now. */
  refresh() {
    return this.#calculate(editor.table, JSON.stringify(editor.label.columns ?? {}));
  }

  /** Calculates and checks after every change. Call it once, from a component. */
  watch() {
    // Nothing changes while the pointer is down, so that a drag stays smooth.
    $effect(() => {
      if (live.pressed) return;
      const table = editor.table;
      const columns = JSON.stringify(editor.label.columns ?? {});
      untrack(() => this.#calculate(table, columns));
    });

    $effect(() => {
      if (live.pressed || this.#calculating) return;
      const values = this.values;
      const version = editor.version;
      untrack(() => {
        if (values === this.#checkedValues && version === this.#checkedVersion) return;
        // Also if the change is taken back before the check starts.
        this.#checkedValues = undefined;
        this.checked = 0;
        clearTimeout(this.#timer);
        this.#timer = setTimeout(() => this.#checkRows(), CHECK_AFTER);
      });
    });
  }

  async #calculate(table: Table, columns: string) {
    const day = today();
    const before = this.#calculated;
    // After a change of cells, the other rows keep their values.
    const same =
      before?.columns === columns && before.day === day && before.table.names === table.names;
    const changed = table.rows.flatMap((row, i) =>
      same && before.table.rows[i] === row ? [] : [i],
    );
    // An older calculation that is still running is not wanted any more.
    const calculation = ++this.#calculation;
    if (same && changed.length === 0 && table.rows.length === before.table.rows.length) {
      this.#calculating = false;
      return;
    }

    this.#calculating = true;
    try {
      const rows = changed.map((i) => table.rows[i]);
      const part = await calculate({ names: table.names, rows }, JSON.parse(columns));
      if (calculation !== this.#calculation) return;
      // Pressed by now: it is calculated again when the pointer is let go.
      if (!live.pressed) {
        const all = table.rows.map((_, i) => this.values?.rows[i] ?? []);
        changed.forEach((row, i) => (all[row] = part.rows[i]));
        this.values = { names: part.names, rows: all };
        this.#calculated = { table, columns, day };
        for (const row of this.ticked) if (row >= all.length) this.ticked.delete(row);
      }
    } catch (message) {
      // `#calculating` stays true, so that the old values are not checked and
      // printed. The next change or print window calculates again.
      if (calculation === this.#calculation) files.error = String(message);
      return;
    }
    this.#calculating = false;
  }

  async #checkRows() {
    const values = this.values;
    // It is started again when the pointer is let go, or the values are there.
    if (live.pressed || this.#calculating || !values) return;
    this.#checkedValues = values;
    this.#checkedVersion = editor.version;
    this.checked = 0;

    const check = ++this.#check;
    const arrived: [number, Problem[]][] = [];
    let done = 0;
    const show = setInterval(() => {
      if (check !== this.#check) return clearInterval(show);
      if (live.pressed) return;
      const problems = this.problems.slice(0, values.rows.length);
      for (const [row, found] of arrived.splice(0)) problems[row] = found;
      this.problems = problems;
      this.checked = done;
      if (done === values.rows.length) clearInterval(show);
    }, SHOW_EVERY);

    try {
      await checkRows($state.snapshot(editor.label), values, (row, found) => {
        arrived.push([row, found]);
        done += 1;
      });
    } catch (message) {
      if (check !== this.#check) return;
      clearInterval(show);
      files.error = String(message);
    }
  }

  #rowsOf(colour: Colour): number[] {
    return this.problems.flatMap((_, row) => (this.colour(row) === colour ? [row] : []));
  }
}

export const list = new List();
