// The order of the objects, and objects that are pasted or duplicated.
import { beforeEach, describe, expect, test, vi } from 'vitest';
import {
  addPasted,
  deleteSelected,
  duplicateSelected,
  groupSelected,
  orderSelected,
} from '$lib/actions';
import { editor } from '$lib/editor.svelte';
import { newId, newObject, type FileObject, type ObjectType } from '$lib/label';

vi.mock('$lib/backend', () => ({ openLabel: vi.fn(), saveLabel: vi.fn() }));

beforeEach(() => editor.newLabel());

/** An object as it comes from the clipboard. */
function copied(
  type: ObjectType,
  x_mm: number,
  y_mm: number,
  more: Partial<FileObject> = {},
): FileObject {
  const { id, ...object } = newObject(type, editor.label);
  return { ...object, x_mm, y_mm, width_mm: 20, height_mm: 10, ...more } as FileObject;
}

/** Puts objects on the label without the rules of pasting. Nothing is selected. */
function place(...objects: FileObject[]) {
  // All in one step, or the first object of a group would be a group of one.
  editor.change((label) => label.objects.push(...objects.map((one) => ({ ...one, id: newId() }))));
}

const objects = () => editor.label.objects;
const places = () => objects().map(({ x_mm, y_mm }) => [x_mm, y_mm]);
const groups = () => objects().map((object) => object.group);
const selected = () => editor.selectedObjects.map(({ x_mm, y_mm }) => [x_mm, y_mm]);

describe('to the front and to the back', () => {
  /** Four objects, told apart by their x. */
  beforeEach(() => place(...[0, 1, 2, 3].map((x) => copied('rectangle', x, 0))));
  const order = () => objects().map((object) => object.x_mm);
  const select = (...xs: number[]) =>
    editor.select(objects().filter((object) => xs.includes(object.x_mm)).map(({ id }) => id));

  test.each([
    ['front', [1], [0, 2, 3, 1]],
    ['back', [2], [2, 0, 1, 3]],
    ['front', [2, 0], [1, 3, 0, 2]],
    ['back', [3, 1], [1, 3, 0, 2]],
  ] as const)('to the %s: %j, in one step', (where, xs, expected) => {
    select(...xs);
    const ids = [...editor.selected].sort();
    orderSelected(where);
    expect(order()).toEqual(expected);
    expect([...editor.selected].sort()).toEqual(ids);
    editor.undo();
    expect(order()).toEqual([0, 1, 2, 3]);
    editor.redo();
    expect(order()).toEqual(expected);
  });

  test('what changes nothing is no step', () => {
    select(1);
    orderSelected('front');
    const version = editor.version;
    orderSelected('front');
    select(0, 2);
    orderSelected('back');
    editor.select([]);
    orderSelected('back');
    orderSelected('front');
    expect(editor.version).toBe(version);
    // So one undo takes back the only change.
    editor.undo();
    expect(order()).toEqual([0, 1, 2, 3]);
  });
});

describe('pasting', () => {
  test('a free place is kept, a taken one gives 2 mm more each time', () => {
    const rectangle = copied('rectangle', 10, 10);
    addPasted([rectangle]);
    expect(places()).toEqual([[10, 10]]);
    expect(selected()).toEqual([[10, 10]]);
    addPasted([rectangle]);
    expect(places()).toEqual([
      [10, 10],
      [12, 12],
    ]);
    expect(selected()).toEqual([[12, 12]]);
    addPasted([rectangle]);
    expect(places().at(-1)).toEqual([14, 14]);
    expect(new Set(objects().map((object) => object.id)).size).toBe(3);
    // Each paste is one step.
    editor.undo();
    expect(objects()).toHaveLength(2);
    editor.undo();
    expect(places()).toEqual([[10, 10]]);
  });

  test('only the same type at the same place takes the place', () => {
    place(copied('rectangle', 10, 10));
    addPasted([copied('ellipse', 10, 10)]);
    addPasted([copied('rectangle', 10, 10, { width_mm: 25 })]);
    addPasted([copied('rectangle', 10, 10, { height_mm: 15 })]);
    addPasted([copied('rectangle', 10.5, 10)]);
    expect(places()).toEqual([
      [10, 10],
      [10, 10],
      [10, 10],
      [10, 10],
      [10.5, 10],
    ]);
    // A label that was just opened can have longer numbers than a corrected one.
    editor.newLabel();
    place(copied('rectangle', 10.004, 9.996));
    addPasted([copied('rectangle', 10, 10)]);
    expect(places().at(-1)).toEqual([12, 12]);
  });

  test('objects that are pasted together move together', () => {
    place(copied('rectangle', 10, 10));
    addPasted([copied('qr', 40, 20), copied('rectangle', 10, 10)]);
    expect(places().slice(1)).toEqual([
      [42, 22],
      [12, 12],
    ]);
  });

  test('in the bottom right corner it ends, inside the label', () => {
    const corner = copied('rectangle', 80, 50);
    place(corner);
    addPasted([corner]);
    addPasted([corner]);
    expect(places()).toEqual([
      [80, 50],
      [80, 50],
      [80, 50],
    ]);
    // With room in one direction only, it goes that way as far as it can.
    editor.newLabel();
    const near = copied('rectangle', 79, 50);
    place(near);
    addPasted([near]);
    addPasted([near]);
    expect(places()).toEqual([
      [79, 50],
      [80, 50],
      [80, 50],
    ]);
  });

  test('what does not fit is made to fit, before a free place is looked for', () => {
    editor.change((label) => (label.width_mm = 50));
    addPasted([copied('rectangle', 5, 10, { width_mm: 90 })]);
    expect(objects()[0]).toMatchObject({ x_mm: 0, width_mm: 50 });
    editor.newLabel();
    place(copied('rectangle', 80, 10));
    // From a bigger label: kept inside, it would lie exactly on the other one.
    addPasted([copied('rectangle', 90, 10)]);
    expect(places().at(-1)).toEqual([80, 12]);
    editor.undo();
    expect(places()).toEqual([[80, 10]]);
  });

  test('a pasted group is a new group, also when it is pasted twice', () => {
    const group = [copied('rectangle', 10, 10, { group: 1 }), copied('qr', 50, 10, { group: 1 })];
    place(...group);
    addPasted(group);
    addPasted(group);
    const [a, b, c, d, e, f] = groups();
    expect([b, d, f]).toEqual([a, c, e]);
    expect(new Set([a, c, e]).size).toBe(3);
    expect(c).toBeDefined();
    expect(e).toBeDefined();
    expect(editor.selected).toEqual(objects().slice(4).map(({ id }) => id));
  });

  test('one object out of a group has no group, and joins no group of the label', () => {
    place(copied('rectangle', 10, 10, { group: 1 }), copied('qr', 50, 10, { group: 1 }));
    addPasted([copied('ellipse', 30, 30, { group: 1 })]);
    expect(groups()).toEqual([1, 1, undefined]);
    addPasted([copied('rectangle', 10, 40, { group: 7 })]);
    expect(groups()).toEqual([1, 1, undefined, undefined]);
  });

  test('all the settings come with the object', () => {
    const words = copied('text', 10, 10, { text: '{price}', size_pt: 9, rotation: 90 } as never);
    addPasted([words]);
    const { id, ...pasted } = objects()[0];
    expect(pasted).toEqual(words);
  });
});

describe('duplicating, as before', () => {
  test('the copies lie 2 mm further, but not outside, and are selected', () => {
    place(copied('rectangle', 10, 10), copied('qr', 79, 50));
    editor.select(objects().map(({ id }) => id));
    duplicateSelected();
    // Only 1 mm to the right and none down, so that both keep their places.
    expect(places()).toEqual([
      [10, 10],
      [79, 50],
      [11, 10],
      [80, 50],
    ]);
    expect(selected()).toEqual([
      [11, 10],
      [80, 50],
    ]);
    editor.undo();
    expect(objects()).toHaveLength(2);
  });

  test('a copy stays where an object of the same type already stands', () => {
    place(copied('rectangle', 10, 10), copied('rectangle', 12, 12));
    editor.select([objects()[0].id]);
    duplicateSelected();
    expect(places().at(-1)).toEqual([12, 12]);
  });

  test('after a group is deleted down to one object, the copy has no group', () => {
    place(copied('rectangle', 10, 10), copied('qr', 50, 10));
    editor.select(objects().map(({ id }) => id));
    groupSelected();
    editor.select([objects()[1].id]);
    deleteSelected();
    editor.select([objects()[0].id]);
    duplicateSelected();
    expect(groups()).toEqual([undefined, undefined]);
  });
});
