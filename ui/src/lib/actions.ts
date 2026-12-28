// What can be done with the selected objects, by a button or by a key.

import { editor } from './editor.svelte';
import {
  addRotation,
  align,
  around,
  isSideways,
  keepInside,
  limitMove,
  samePlace,
  turn,
  turnLabel,
  type Side,
} from './geometry';
import { dropSingleGroups, freeGroup, units, withGroup } from './groups';
import { isCode, newId, type FileObject, type LabelObject } from './label';

// A locked object of the selection is left out by every action but copying,
// duplicating and unlocking.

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
  const objects = editor.changeable;
  if (objects.length === 0) return;
  const [x, y] = limitMove(objects, dx, dy, editor.label);
  editor.change(() => shift(objects, x, y));
}

/** Aligns the selected objects. A group is aligned as one box. */
export function alignSelected(side: Side) {
  if (editor.changeable.length === 0) return;
  editor.change((label) => {
    const moved = units(editor.changeable);
    const fixed = editor.selectedObjects.filter((object) => object.locked);
    const boxes = moved.map(around);
    align(boxes, side, label, fixed);
    for (const [i, unit] of moved.entries()) {
      const before = around(unit);
      // A locked object near the edge can ask for a place outside the label.
      // There `keepInside` would push the objects of a group into each other.
      const x = boxes[i].x_mm - before.x_mm;
      const y = boxes[i].y_mm - before.y_mm;
      const [dx, dy] = limitMove(unit, x, y, label);
      shift(unit, dx, dy);
    }
  });
}

export function canGroup(): boolean {
  return units(editor.changeable).length > 1;
}

/** Makes one group of all that is selected. Groups in it are not kept. */
export function groupSelected() {
  if (!canGroup()) return;
  editor.change((label) => {
    const group = freeGroup(label.objects);
    for (const object of editor.changeable) object.group = group;
  });
}

export function canUngroup(): boolean {
  return editor.changeable.some((object) => object.group !== undefined);
}

/** Takes the selected groups apart. Their objects stay selected. */
export function ungroupSelected() {
  if (!canUngroup()) return;
  const groups = new Set(editor.changeable.map((object) => object.group));
  editor.change((label) => {
    for (const object of label.objects) if (groups.has(object.group)) delete object.group;
  });
}

/**
 * Puts the selected objects in front of all others, or behind them. Among each
 * other they keep their order.
 */
export function orderSelected(place: 'front' | 'back') {
  const moved = editor.changeable;
  if (moved.length === 0) return;
  editor.change((label) => {
    const others = label.objects.filter((object) => !moved.includes(object));
    label.objects = place === 'front' ? [...others, ...moved] : [...moved, ...others];
  });
}

/** Turns the selected object by 90 degrees clockwise. Only for a single one. */
export function rotateSelected() {
  if (editor.changeable.length !== 1) return;
  editor.change(() => {
    const [object] = editor.changeable;
    addRotation(object, 90);
    turn(object);
  });
}

/** Turns the whole label by 90 degrees clockwise, with everything on it. */
export function rotateLabel() {
  editor.change(turnLabel);
}

/** Locks the selected objects, or unlocks them if all are locked. A group is locked as a whole. */
export function toggleLock() {
  if (editor.selected.length === 0) return;
  const lock = editor.changeable.length > 0;
  const ids = editor.selected.flatMap((id) => withGroup(editor.label, id));
  editor.change((label) => {
    for (const object of label.objects) {
      if (ids.includes(object.id)) object.locked = lock || undefined;
    }
  });
}

/** Whether none of the selected objects is printed. */
export function notPrinted(): boolean {
  return editor.selectedObjects.every((object) => object.not_printed);
}

/** Takes the selected objects off the print, or puts them back. */
export function toggleNotPrinted() {
  const objects = editor.changeable;
  if (objects.length === 0) return;
  const off = !notPrinted();
  editor.change(() => {
    for (const object of objects) object.not_printed = off || undefined;
  });
}

/** Only for a single object. A scanner cannot read a flipped code. */
export function canFlip(): boolean {
  return editor.changeable.length === 1 && !isCode(editor.changeable[0]);
}

/** Flips the selected object, as the eye sees it. */
export function flipSelected(direction: 'horizontal' | 'vertical') {
  if (!canFlip()) return;
  editor.change(() => {
    const [object] = editor.changeable;
    // The content is flipped before it is turned. On its side, left to right for
    // the eye is top to bottom for the content.
    const horizontal = (direction === 'horizontal') !== isSideways(object);
    const flip = horizontal ? 'flip_horizontal' : 'flip_vertical';
    object[flip] = !object[flip] || undefined;
  });
}

/** Copies with ids and groups of their own. */
function copiesOf(objects: FileObject[]): LabelObject[] {
  // A shallow copy is enough: every field of an object is a plain value.
  // A copy is not locked, so that it can be moved at once.
  const copies = objects.map((object) => ({ ...object, id: newId(), locked: undefined }));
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
  const deleted = editor.changeable;
  if (deleted.length === 0) return;
  editor.change((label) => {
    label.objects = label.objects.filter((object) => !deleted.includes(object));
  });
  editor.select([]);
}
