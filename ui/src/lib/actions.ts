// What can be done with the selected objects, by a button or by a key.

import { editor } from './editor.svelte';
import {
  addRotation,
  align,
  around,
  keepInside,
  limitMove,
  samePlace,
  turn,
  turnLabel,
  type Side,
} from './geometry';
import { dropSingleGroups, freeGroup, units } from './groups';
import { newId, type FileObject, type LabelObject } from './label';

/** How far a copy lies from its original. */
const COPY_OFFSET_MM = 2;

function shift(objects: LabelObject[], dx: number, dy: number) {
  for (const object of objects) {
    object.x_mm += dx;
    object.y_mm += dy;
  }
}

/** Moves the selected objects as one, but not out of the label. */
export function moveSelected(dx: number, dy: number) {
  if (editor.selected.length === 0) return;
  const [x, y] = limitMove(editor.selectedObjects, dx, dy, editor.label);
  editor.change(() => shift(editor.selectedObjects, x, y));
}

/** Aligns the selected objects. A group is aligned as one box. */
export function alignSelected(side: Side) {
  if (editor.selected.length === 0) return;
  editor.change((label) => {
    const selected = editor.selectedUnits;
    const boxes = selected.map(around);
    align(boxes, side, label);
    for (const [i, unit] of selected.entries()) {
      const before = around(unit);
      shift(unit, boxes[i].x_mm - before.x_mm, boxes[i].y_mm - before.y_mm);
    }
  });
}

export function canGroup(): boolean {
  return editor.selectedUnits.length > 1;
}

/** Makes one group of all that is selected. Groups in it are not kept. */
export function groupSelected() {
  if (!canGroup()) return;
  editor.change((label) => {
    const group = freeGroup(label.objects);
    for (const object of editor.selectedObjects) object.group = group;
  });
}

export function canUngroup(): boolean {
  return editor.selectedObjects.some((object) => object.group !== undefined);
}

/** Takes the selected groups apart. Their objects stay selected. */
export function ungroupSelected() {
  if (!canUngroup()) return;
  const groups = new Set(editor.selectedObjects.map((object) => object.group));
  editor.change((label) => {
    for (const object of label.objects) if (groups.has(object.group)) delete object.group;
  });
}

/**
 * Puts the selected objects in front of all others, or behind them. Among each
 * other they keep their order.
 */
export function orderSelected(place: 'front' | 'back') {
  if (editor.selected.length === 0) return;
  editor.change((label) => {
    const selected = editor.selectedObjects;
    const others = label.objects.filter((object) => !editor.selected.includes(object.id));
    label.objects = place === 'front' ? [...others, ...selected] : [...selected, ...others];
  });
}

/** Turns the selected object by 90 degrees clockwise. Only for a single one. */
export function rotateSelected() {
  if (editor.selected.length !== 1) return;
  editor.change(() => {
    const [object] = editor.selectedObjects;
    addRotation(object, 90);
    turn(object);
  });
}

/** Turns the whole label by 90 degrees clockwise, with everything on it. */
export function rotateLabel() {
  editor.change(turnLabel);
}

/** Copies with ids and groups of their own. */
function copiesOf(objects: FileObject[]): LabelObject[] {
  // A shallow copy is enough: every field of an object is a plain value.
  const copies = objects.map((object) => ({ ...object, id: newId() }));
  // The copy of a group is a group of its own. The copy of a single object that
  // was selected inside a group stays in that group.
  for (const unit of units(copies)) {
    if (unit.length === 1) continue;
    const group = freeGroup([...editor.label.objects, ...copies]);
    for (const copy of unit) copy.group = group;
  }
  return copies;
}

/** Puts the copies on the label, as one undo step, and selects them. */
function addCopies(copies: LabelObject[]) {
  editor.change((label) => label.objects.push(...copies));
  editor.select(copies.map((copy) => copy.id));
}

/** Puts a copy of each selected object next to it and selects the copies. */
export function duplicateSelected() {
  if (editor.selected.length === 0) return;
  const copies = copiesOf(editor.selectedObjects);
  // The copies keep their places among each other, also at the edge of the label.
  const [dx, dy] = limitMove(copies, COPY_OFFSET_MM, COPY_OFFSET_MM, editor.label);
  shift(copies, dx, dy);
  addCopies(copies);
}

/**
 * Puts objects of the clipboard on the label: at their old place, or a little
 * further if it is taken.
 */
export function addPasted(objects: FileObject[]) {
  const copies = copiesOf(objects);
  // Corrected as by `editor.change`, before a free place is looked for. So an
  // object that was copied alone out of its group has no group, and never joins a
  // group of this label that has the same number.
  const pasted = { ...editor.label, objects: copies };
  keepInside(pasted);
  dropSingleGroups(pasted);
  const taken = (copy: LabelObject) =>
    editor.label.objects.some((object) => object.type === copy.type && samePlace(object, copy));
  while (copies.some(taken)) {
    const [dx, dy] = limitMove(copies, COPY_OFFSET_MM, COPY_OFFSET_MM, editor.label);
    // In the corner of the label there is no way on.
    if (Math.abs(dx) + Math.abs(dy) < 0.01) break;
    shift(copies, dx, dy);
  }
  addCopies(copies);
}

export function deleteSelected() {
  if (editor.selected.length === 0) return;
  editor.change((label) => {
    label.objects = label.objects.filter((object) => !editor.selected.includes(object.id));
  });
  editor.select([]);
}
