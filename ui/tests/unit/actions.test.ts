// The order of the objects, objects that are pasted or duplicated, and objects
// that are locked, not printed or flipped.
import { beforeEach, describe, expect, test, vi } from 'vitest';
import {
  addPasted,
  alignSelected,
  canFlip,
  canGroup,
  canUngroup,
  deleteSelected,
  duplicateSelected,
  flipSelected,
  groupSelected,
  moveSelected,
  notPrinted,
  orderSelected,
  rotateSelected,
  toggleLock,
  toggleNotPrinted,
  ungroupSelected,
} from '$lib/actions';
import { copySelected, cutSelected } from '$lib/clipboard';
import { editor } from '$lib/editor.svelte';
import { newId, newObject, type FileObject, type ObjectType } from '$lib/label';

vi.mock('$lib/backend', () => ({
  openLabel: vi.fn(),
  saveLabel: vi.fn(),
  readObjects: vi.fn(),
  toFileObject: ({ id, ...object }: { id: number }) => object,
}));
/** What was written to the clipboard. */
const clipboard = vi.hoisted(() => [] as string[]);
vi.mock('@tauri-apps/plugin-clipboard-manager', () => ({
  readText: vi.fn(),
  writeText: async (text: string) => void clipboard.push(text),
}));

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

/** Selects the objects at these places in the order of the label. */
const pick = (...indexes: number[]) => editor.select(indexes.map((i) => objects()[i].id));
/** The objects without their ids, as they are now. */
const state = () => objects().map(({ id, ...object }) => JSON.parse(JSON.stringify(object)));

/** That the action changes nothing and makes no undo step. */
function nothing(action: () => void, what: string) {
  const [version, before] = [editor.version, state()];
  action();
  expect(state(), what).toEqual(before);
  expect(editor.version, what).toBe(version);
}

describe('a locked object', () => {
  const ACTIONS: [string, () => void][] = [
    ['move', () => moveSelected(5, 5)],
    ['to the front', () => orderSelected('front')],
    ['to the back', () => orderSelected('back')],
    ['delete', () => deleteSelected()],
    ['rotate', () => rotateSelected()],
    ['not printed', () => toggleNotPrinted()],
    ['align', () => alignSelected('start')],
    ['align to the bottom', () => alignSelected('bottom')],
    ['flip', () => flipSelected('horizontal')],
    ['flip downwards', () => flipSelected('vertical')],
    ['group', () => groupSelected()],
    ['ungroup', () => ungroupSelected()],
  ];

  test.each(ACTIONS)('alone is not changed by "%s", and there is no step', (what, action) => {
    place(
      copied('rectangle', 30, 10, { locked: true }),
      copied('rectangle', 5, 30),
      copied('rectangle', 60, 30),
    );
    pick(0);
    nothing(action, what);
    expect(editor.selected).toEqual([objects()[0].id]);
  });

  /** A locked one in front of two others, so that the order can change. */
  const two = () => {
    place(
      copied('text', 30, 10, { locked: true }),
      copied('text', 5, 30),
      copied('text', 60, 30),
    );
    pick(0, 1);
    return state();
  };
  const at = (x: number) => objects().find((object) => object.x_mm === x)!;

  test('stays when the other selected one is moved', () => {
    const before = two();
    moveSelected(5, 2);
    expect(state()).toEqual([before[0], { ...before[1], x_mm: 10, y_mm: 32 }, before[2]]);
  });

  test('stays at its place in the order', () => {
    const before = two();
    orderSelected('front');
    expect(state()).toEqual([before[0], before[2], before[1]]);
    editor.undo();
    place(copied('text', 1, 1));
    pick(3, 0);
    orderSelected('back');
    // The locked one does not go back with the other one.
    expect(objects().map(({ x_mm }) => x_mm)).toEqual([1, 30, 5, 60]);
  });

  test('is not deleted with the other selected one', () => {
    const before = two();
    deleteSelected();
    expect(state()).toEqual([before[0], before[2]]);
  });

  test('is not turned: the other one is, as if it were alone', () => {
    const before = two();
    rotateSelected();
    expect(state()[0]).toEqual(before[0]);
    expect(state()[1]).toMatchObject({ rotation: 90, width_mm: 10, height_mm: 20 });
    expect(state()[2]).toEqual(before[2]);
  });

  test('keeps being printed', () => {
    const before = two();
    toggleNotPrinted();
    expect(state()).toEqual([before[0], { ...before[1], not_printed: true }, before[2]]);
  });

  test('is left out by "group" and "ungroup"', () => {
    place(
      copied('rectangle', 1, 1, { locked: true }),
      copied('rectangle', 2, 2),
      copied('rectangle', 3, 3),
    );
    pick(0, 1);
    expect(canGroup()).toBe(false);
    pick(0, 1, 2);
    expect(canGroup()).toBe(true);
    groupSelected();
    expect(groups()[0]).toBeUndefined();
    expect(groups()[1]).toBeDefined();
    expect(groups()[2]).toBe(groups()[1]);

    editor.newLabel();
    place(
      copied('rectangle', 1, 1, { group: 1, locked: true }),
      copied('rectangle', 2, 2, { group: 1, locked: true }),
      copied('rectangle', 3, 3, { group: 2 }),
      copied('rectangle', 4, 4, { group: 2 }),
    );
    pick(0, 1);
    expect(canUngroup()).toBe(false);
    pick(0, 1, 2, 3);
    expect(canUngroup()).toBe(true);
    ungroupSelected();
    expect(groups()).toEqual([1, 1, undefined, undefined]);
  });

  test('gives copies that are not locked, with all other settings', () => {
    place(
      copied('text', 10, 10, {
        locked: true,
        not_printed: true,
        flip_horizontal: true,
        flip_vertical: true,
      }),
    );
    pick(0);
    duplicateSelected();
    addPasted([{ ...state()[0] }]);
    expect(objects()).toHaveLength(3);
    for (const copy of state().slice(1)) {
      expect(copy.locked).toBeUndefined();
      expect(copy).toMatchObject({
        not_printed: true,
        flip_horizontal: true,
        flip_vertical: true,
      });
    }
    expect(objects()[0].locked).toBe(true);
  });

  test('is copied but not cut', async () => {
    const written = async () => {
      // The clipboard is written one after the other, a moment later.
      await new Promise((done) => setTimeout(done));
      return clipboard.splice(0).map((text) => JSON.parse(text).objects.map((o: any) => o.x_mm));
    };
    two();
    await written();
    copySelected();
    expect(await written()).toEqual([[30, 5]]);
    cutSelected();
    expect(await written()).toEqual([[5]]);
    expect(objects().map(({ x_mm }) => x_mm)).toEqual([30, 60]);

    pick(0);
    const version = editor.version;
    cutSelected();
    expect(await written()).toEqual([]);
    expect(editor.version).toBe(version);
    expect(at(30)).toBeDefined();
  });
});

describe('aligning with a locked object', () => {
  const xs = () => objects().map(({ x_mm }) => x_mm);

  test('the others go to it, and it stays', () => {
    place(copied('rectangle', 30, 10, { locked: true }), copied('rectangle', 5, 30));
    pick(0, 1);
    alignSelected('start');
    expect(places()).toEqual([
      [30, 10],
      [30, 30],
    ]);
    alignSelected('top');
    expect(places()).toEqual([
      [30, 10],
      [30, 10],
    ]);
  });

  test('several others all go to the box around the locked ones', () => {
    place(
      copied('rectangle', 30, 10, { locked: true }),
      copied('rectangle', 50, 20, { locked: true }),
      copied('rectangle', 5, 30),
      copied('rectangle', 75, 40),
    );
    pick(0, 1, 2, 3);
    alignSelected('start');
    expect(xs()).toEqual([30, 50, 30, 30]);
    alignSelected('end');
    expect(xs()).toEqual([30, 50, 50, 50]);
  });

  test('without a locked one, as before', () => {
    place(copied('rectangle', 30, 10), copied('rectangle', 5, 30));
    pick(0, 1);
    alignSelected('start');
    expect(xs()).toEqual([5, 5]);
    // One object alone goes to the edge of the label.
    pick(0);
    alignSelected('end');
    expect(xs()).toEqual([80, 5]);
  });

  test.each([
    ['start', 'x_mm', [60, 90], 95],
    ['top', 'y_mm', [20, 50], 55],
  ] as const)(
    'a group stays inside the label and keeps its shape, "%s"',
    (side, key, wanted, lockedAt) => {
      const spot = (value: number) => (key === 'x_mm' ? [value, 1] : [1, value]) as [number, number];
      const size = { width_mm: 5, height_mm: 5 };
      place(
        copied('rectangle', ...spot(lockedAt), { ...size, locked: true }),
        copied('rectangle', ...spot(10), { width_mm: 10, height_mm: 10, group: 1 }),
        copied('rectangle', ...spot(40), { width_mm: 10, height_mm: 10, group: 1 }),
      );
      pick(0, 1, 2);
      alignSelected(side);
      expect(objects().map((object) => object[key])).toEqual([lockedAt, ...wanted]);
    },
  );
});

describe('locking', () => {
  const locks = () => objects().map((object) => object.locked);

  test('one object of a group locks the whole group, and one undo takes it back', () => {
    place(
      copied('rectangle', 1, 1, { group: 1 }),
      copied('rectangle', 2, 2, { group: 1 }),
      copied('rectangle', 3, 3),
    );
    pick(0);
    toggleLock();
    expect(locks()).toEqual([true, true, undefined]);
    editor.undo();
    expect(locks()).toEqual([undefined, undefined, undefined]);
    editor.redo();
    pick(1);
    toggleLock();
    expect(locks()).toEqual([undefined, undefined, undefined]);
    expect(JSON.stringify(objects())).not.toContain('locked');
  });

  test('a mixture is locked, and only when all are locked they are unlocked', () => {
    place(copied('rectangle', 1, 1, { locked: true }), copied('rectangle', 2, 2));
    pick(0, 1);
    toggleLock();
    expect(locks()).toEqual([true, true]);
    toggleLock();
    expect(locks()).toEqual([undefined, undefined]);
    editor.undo();
    expect(locks()).toEqual([true, true]);
  });

  test('without a selection there is no step', () => {
    place(copied('rectangle', 1, 1));
    editor.select([]);
    nothing(toggleLock, 'lock');
    nothing(toggleNotPrinted, 'not printed');
  });
});

describe('not printed', () => {
  test('all selected are taken off the print, and only then put back', () => {
    place(copied('rectangle', 1, 1, { not_printed: true }), copied('qr', 30, 1));
    pick(0, 1);
    expect(notPrinted()).toBe(false);
    toggleNotPrinted();
    expect(objects().map((object) => object.not_printed)).toEqual([true, true]);
    expect(notPrinted()).toBe(true);
    toggleNotPrinted();
    expect(JSON.stringify(objects())).not.toContain('not_printed');
    expect(notPrinted()).toBe(false);
    editor.undo();
    expect(objects().map((object) => object.not_printed)).toEqual([true, true]);
  });
});

describe('flipping', () => {
  const flips = () => [objects()[0].flip_horizontal, objects()[0].flip_vertical];

  test.each([
    [undefined, [true, undefined], [undefined, true]],
    [90, [undefined, true], [true, undefined]],
    [180, [true, undefined], [undefined, true]],
    [270, [undefined, true], [true, undefined]],
  ] as const)('turned by %s, as the eye sees it', (rotation, horizontal, vertical) => {
    place(copied('text', 10, 10, rotation ? { rotation } : {}));
    pick(0);
    const before = state();
    for (const [direction, wanted] of [
      ['horizontal', horizontal],
      ['vertical', vertical],
    ] as const) {
      expect(canFlip()).toBe(true);
      flipSelected(direction);
      expect(flips(), direction).toEqual(wanted);
      flipSelected(direction);
      expect(state(), `${direction} twice`).toEqual(before);
      expect(JSON.stringify(objects())).not.toContain('flip');
    }
    flipSelected('horizontal');
    editor.undo();
    expect(state()).toEqual(before);
  });

  test.each(['rectangle', 'ellipse', 'line', 'image'] as const)('a %s can be flipped', (type) => {
    place(copied(type, 10, 10));
    pick(0);
    expect(canFlip()).toBe(true);
    flipSelected('horizontal');
    expect(flips()).toEqual([true, undefined]);
  });

  test.each(['code128', 'qr', 'ean13', 'barcode'] as const)('a %s cannot be flipped', (type) => {
    place(copied(type, 10, 10));
    pick(0);
    expect(canFlip()).toBe(false);
    nothing(() => flipSelected('horizontal'), type);
    nothing(() => flipSelected('vertical'), type);
  });

  test('not several objects at once, nor a locked one', () => {
    place(copied('rectangle', 1, 1), copied('rectangle', 30, 1));
    pick(0, 1);
    expect(canFlip()).toBe(false);
    nothing(() => flipSelected('horizontal'), 'two');
    pick(0);
    toggleLock();
    expect(canFlip()).toBe(false);
  });
});
