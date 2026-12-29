// One function for each command of the app. Nothing else calls `invoke`.

import { Channel, invoke } from '@tauri-apps/api/core';
import {
  newId,
  type Column,
  type FileLabel,
  type FileObject,
  type Label,
  type LabelObject,
  type ListFile,
} from './label';

/** A picture file that was read: the file as base64 and its size in pixels. */
export type Picture = { data: string; width: number; height: number };

/** A list as its file holds it. Every row has as many cells as there are names. */
export type Table = { names: string[]; rows: string[][] };
/** One value of one row: `plain` for barcodes and QR codes, `shown` for texts.
    With an `error` it cannot be printed. */
export type Cell = { plain: string; shown: string; error?: string };
/** The calculated list: the columns of the file, the calculated ones and `today`. */
export type Values = { names: string[]; rows: Cell[][] };
/** What is wrong with the label for one row. `object` and `other` are indexes
    in the objects of the label. */
export type Problem =
  | { kind: 'broken'; object: number; message: string }
  | { kind: 'smaller'; object: number; from_pt: number; to_pt: number }
  | { kind: 'overlaps'; object: number; other: number }
  | { kind: 'empty'; object: number; column: string };

/** How a printer prints. Without a darkness or speed, the printer keeps its own. */
export type PrinterSettings = {
  darkness?: number;
  speed?: number;
  shift_x_mm: number;
  shift_y_mm: number;
};
/** What the print system says about a printer. An alert is a word of CUPS, such as "media-empty". */
export type PrinterState = { status: 'idle' | 'printing' | 'stopped'; alerts: string[] };
/** One print of the log. */
export type Printed = {
  time: string;
  printer: string;
  label: string;
  labels: number;
  rows: string;
};

function toFile(label: Label): FileLabel {
  return { ...label, objects: label.objects.map(toFileObject) };
}

/** The object without its `id`, which the app does not know. */
export function toFileObject(object: LabelObject): FileObject {
  const { id, ...fileObject } = object;
  return fileObject as FileObject;
}

/** The label file that the app was started with, by a double click on it. */
export async function firstFile(): Promise<string | undefined> {
  return (await invoke<string | null>('first_file')) ?? undefined;
}

/** Gives the objects of a label from the app their ids. */
function withIds(label: FileLabel): Label {
  return { ...label, objects: label.objects.map((object) => ({ ...object, id: newId() })) };
}

export async function openLabel(path: string): Promise<Label> {
  return withIds(await invoke<FileLabel>('open_label', { path }));
}

export function saveLabel(path: string, label: Label): Promise<void> {
  return invoke('save_label', { path, label: toFile(label) });
}

/** A design to start a label from. The name of a ready-made one ends with its
    language: "price-tag.en". */
export type Design = { name: string; own: boolean };

/** The designs of the user, then the ready-made ones. */
export function designs(): Promise<Design[]> {
  return invoke('designs');
}

export async function openDesign(design: Design): Promise<Label> {
  return withIds(await invoke<FileLabel>('open_design', { design }));
}

/** Saves the label as a design of the user. It replaces one with this name. */
export function saveDesign(name: string, label: Label): Promise<void> {
  return invoke('save_design', { name, label: toFile(label) });
}

export function deleteDesign(name: string): Promise<void> {
  return invoke('delete_design', { name });
}

/** The PNG picture of a label for a design to choose, its longer side from
    `pixels` to twice that. */
export function designPicture(label: Label, pixels: number): Promise<ArrayBuffer> {
  return invoke('design_picture', { label: toFile(label), today: today(), pixels });
}

export function readPicture(path: string): Promise<Picture> {
  return invoke('read_picture', { path });
}

/** The objects in a text of the clipboard, or `null` for a text that was not
    copied in Barchasb. */
export function readObjects(text: string): Promise<FileObject[] | null> {
  return invoke('read_objects', { text });
}

/** Reads a CSV or Excel file. `sheets` is empty for a CSV file. */
export function readList(
  path: string,
  sheet?: string,
): Promise<{ table: Table; sheets: string[]; sheet?: string }> {
  return invoke('read_list', { path, sheet });
}

/** Writes a CSV file. With `old`, the table that was read from this file, it
    fails if the file has changed since then. */
export function saveList(path: string, table: Table, old?: Table): Promise<void> {
  return invoke('save_list', { path, table, old });
}

/** The values of all rows, with the formulas and formats of the columns. */
export function calculate(table: Table, columns: Record<string, Column>): Promise<Values> {
  return invoke('calculate', { table, columns, today: today() });
}

/** Today on the computer's clock, as "2026-12-25". */
export function today(): string {
  const now = new Date();
  const two = (number: number) => String(number).padStart(2, '0');
  return `${now.getFullYear()}-${two(now.getMonth() + 1)}-${two(now.getDate())}`;
}

/** The PNG picture of one object filled with the cells of one row: black where
    the print is black, with soft edges for the screen. It is made half as big
    `halvings` times. */
export function drawObject(
  object: FileObject,
  names: string[],
  cells: Cell[],
  list: ListFile | undefined,
  halvings: number,
): Promise<ArrayBuffer> {
  return invoke('draw_object', { object, names, cells, list, halvings });
}

/** Checks the label with every row. `onrow` gets each row when it is done. A
    newer call stops the older one. */
export function checkRows(
  label: Label,
  values: Values,
  onrow: (row: number, problems: Problem[]) => void,
): Promise<void> {
  const channel = new Channel<{ row: number; problems: Problem[] }>();
  channel.onmessage = ({ row, problems }) => onrow(row, problems);
  return invoke('check_rows', { label: toFile(label), values, onrow: channel });
}

/** Prints these labels in this order, or nothing if one of the rows is wrong.
    `row` counts from 0. `path` is the file of the label, for the log. If the
    labels were printed but the log could not be written, this gives why. */
export function printLabels(
  label: Label,
  values: Values,
  labels: { row: number; copies: number }[],
  printer: string,
  path?: string,
): Promise<string | null> {
  return invoke('print_labels', { label: toFile(label), values, labels, printer, path });
}

export function printerNames(): Promise<string[]> {
  return invoke('printer_names');
}

export function printerSettings(printer: string): Promise<PrinterSettings> {
  return invoke('printer_settings', { printer });
}

export function savePrinterSettings(printer: string, settings: PrinterSettings): Promise<void> {
  return invoke('save_printer_settings', { printer, settings });
}

/** `null` if the print system says nothing that is understood. */
export function printerState(printer: string): Promise<PrinterState | null> {
  return invoke('printer_state', { printer });
}

/** The last 100 prints, the newest first. */
export function lastPrinted(): Promise<Printed[]> {
  return invoke('last_printed');
}

export function fontNames(): Promise<string[]> {
  return invoke('font_names');
}

/** The version of the newest release if it is another program than this one. */
export function newerRelease(): Promise<string | null> {
  return invoke('newer_release');
}

export function openReleasePage(): Promise<void> {
  return invoke('open_release_page');
}
