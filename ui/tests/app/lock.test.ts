// Locked objects, objects that are not printed, and flipped objects. Each test
// starts with the number of its check, so `-t C13` runs one of them.
//
// The pictures for people are taken only when asked:
//   SHOTS=/tmp/shots npx vitest run --project app lock -t C20
import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { afterAll, beforeAll, beforeEach, describe, expect, test } from 'vitest';
import { useTexts } from '../../src/lib/texts';
import { App, CLI, FAKE_LP, Key, NO_SERVER, PRINTERS, sleep, waitFor, type Point } from './driver';
import { PRODUCTS, writeSample } from './list';
import { button, DIALOG, dialogGone, icon, newLabel, object, picture, saveAs, texts } from './ui';

const { settings, topBar } = texts;

let app: App;
beforeAll(async () => {
  app = await App.start();
});
afterAll(() => app?.close());
beforeEach(async () => {
  // A test that failed may have left the mouse pressed or a window open.
  await app.release();
  if (await app.count(DIALOG)) await app.press(Key.Escape);
  await newLabel(app);
});

type Box = { x_mm: number; y_mm: number; width_mm: number; height_mm: number };
const area = (x_mm: number, y_mm: number, width_mm: number, height_mm: number): Box => ({
  x_mm,
  y_mm,
  width_mm,
  height_mm,
});
const rectangle = (box: Box, more: object = {}) => ({
  type: 'rectangle',
  ...box,
  line_mm: 1,
  filled: false,
  corner_mm: 0,
  ...more,
});
const words = (box: Box, more: object = {}) => ({
  type: 'text',
  ...box,
  text: 'MMM',
  font: 'Dastkhat',
  size_pt: 12,
  weight: 700,
  vertical_align: 'middle',
  ...more,
});
const ean13 = (box: Box, more: object = {}) => ({
  type: 'ean13',
  ...box,
  data: '5901234123457',
  show_text: true,
  ...more,
});
const LOCKED = { locked: true };

const file = () => join(app.folder, `lock-${Math.random().toString(36).slice(2)}.json`);
const labelFile = (objects: object[], more: object = {}) => {
  const path = file();
  const label = { width_mm: 100, height_mm: 60, gap_mm: 2, ...more, objects };
  writeFileSync(path, JSON.stringify(label));
  return path;
};

/** How many objects have a picture on the screen. */
const pictures = () =>
  app.run(
    (css: string) =>
      [...document.querySelectorAll<HTMLCanvasElement>(css)].filter((canvas) => canvas.width > 0)
        .length,
    picture('[data-object]'),
  );

/** Opens a label of 100 x 60 mm with these objects. `broken` have no picture. */
async function open(objects: object[], broken = 0) {
  await app.answerDialog('open', labelFile(objects));
  await app.click(icon(texts.topBar.open));
  if (await app.count(DIALOG)) await app.click(button(texts.unsaved.discard));
  await waitFor(async () => (await app.count('[data-object]')) === objects.length, 'the objects');
  await waitFor(async () => (await pictures()) === objects.length - broken, 'the pictures');
  await sleep(300);
}

/** The label as it is saved. */
async function savedLabel(): Promise<any> {
  const path = file();
  await saveAs(app, path);
  return JSON.parse(readFileSync(path, 'utf8'));
}
const saved = async (): Promise<any[]> => (await savedLabel()).objects;
const places = async () => (await saved()).map(({ x_mm, y_mm }) => [x_mm, y_mm]);

/** The point of the screen that is at these millimetres of the label. */
async function at(x: number, y: number): Promise<Point> {
  const { x: left, y: top } = await app.rect('[data-label]');
  const width = await app.run(() =>
    parseFloat(document.querySelector<HTMLElement>('[data-label]')!.style.width),
  );
  return { x: left + (x * width) / 100, y: top + (y * width) / 100 };
}

const click = async (x: number, y: number, ...held: string[]) => {
  // Two clicks on one place in a short time are a double click.
  await sleep(600);
  await app.clickAt(await at(x, y), 1, ...held);
};
const drag = async (from: [number, number], to: [number, number], ...held: string[]) => {
  await sleep(600);
  await app.drag(await at(...from), await at(...to), ...held);
};
/** Which objects are selected, in the order of the file. */
const selected = () =>
  app.run(() =>
    [...document.querySelectorAll('[data-label] [data-object]')].map(
      (box) => box.getAttribute('aria-pressed') === 'true',
    ),
  );
const handles = () => app.count('[data-handle]');
const press = (name: string) => app.click(icon(name));
const isOff = (name: string) =>
  app.run(
    (css: string) => document.querySelector<HTMLButtonElement>(css)!.disabled,
    icon(name),
  );
/** Takes the cursor out of any field or button; the selection stays. */
const blur = () => app.run(() => (document.activeElement as HTMLElement | null)?.blur());
const keys = async (...pressed: string[]) => {
  await blur();
  await app.press(...pressed);
};
const copyText = (text: string) => app.invoke('plugin:clipboard-manager|write_text', { text });
const clipboard = () => app.invoke<string>('plugin:clipboard-manager|read_text');

const ALIGNMENTS = [
  settings.alignStart,
  settings.alignCentre,
  settings.alignEnd,
  settings.alignTop,
  settings.alignMiddle,
  settings.alignBottom,
];
const ARROWS = [Key.Left, Key.Right, Key.Up, Key.Down];

describe('a locked object', () => {
  test('C12 stays under mouse, keys and align; unlocked, all of it works again', async () => {
    await open([rectangle(area(30, 10, 20, 10)), rectangle(area(5, 40, 10, 10))]);
    await click(40, 15);
    expect(await handles()).toBeGreaterThan(0);
    await sleep(300);
    const draws = await app.countCalls('draw_object');
    await press(settings.lock);
    expect(await handles(), 'a locked object has no handles').toBe(0);
    await sleep(300);
    expect(await draws(), 'pictures drawn again').toBe(0);
    const before = await saved();
    expect(before.map((one) => one.locked)).toEqual([true, undefined]);

    await drag([40, 15], [60, 35], Key.Alt);
    await drag([31, 11], [20, 5]);
    await click(40, 15);
    expect(await selected()).toEqual([true, false]);
    for (const arrow of ARROWS) {
      await keys(arrow);
      await keys(Key.Shift, arrow);
    }
    await keys(Key.Delete);
    await keys(Key.Backspace);
    await copyText('kept');
    await keys(Key.Ctrl, 'x');
    await keys(Key.Ctrl, ']');
    await keys(Key.Ctrl, '[');
    await sleep(300);
    expect(await saved()).toEqual(before);
    expect(await clipboard(), 'Ctrl+X with only a locked object').toBe('kept');
    // None of that was a step: one undo takes back the lock.
    await keys(Key.Ctrl, 'z');
    expect((await saved())[0].locked).toBeUndefined();
    await keys(Key.Ctrl, 'y');
    expect((await saved())[0].locked).toBe(true);

    // With another one selected too, only that one is changed.
    await click(90, 5);
    await click(5.5, 45);
    await click(40, 15, Key.Shift);
    expect(await selected()).toEqual([true, true]);
    await press(settings.alignStart);
    expect(await places()).toEqual([
      [30, 10],
      [30, 40],
    ]);
    await keys(Key.Right);
    expect(await places()).toEqual([
      [30, 10],
      [30.5, 40],
    ]);
    await keys(Key.Ctrl, 'x');
    await waitFor(async () => (await clipboard()).startsWith('{'), 'the cut object');
    expect(JSON.parse(await clipboard()).objects.map((one: any) => one.x_mm)).toEqual([30.5]);
    expect(await places()).toEqual([[30, 10]]);
    await keys(Key.Ctrl, 'z');
    await click(90, 5);
    await click(35.5, 45);
    await click(40, 15, Key.Shift);
    await keys(Key.Delete);
    expect(await places()).toEqual([[30, 10]]);
    await keys(Key.Ctrl, 'z');

    // Unlocked, it can be moved, aligned and cut as before.
    await click(90, 5);
    await click(40, 15);
    await press(settings.unlock);
    expect(await handles()).toBeGreaterThan(0);
    await drag([40, 15], [60, 15], Key.Alt);
    const [dragged] = (await places())[0];
    expect(Math.abs(dragged - 50)).toBeLessThan(0.5);
    await keys(Key.Left);
    expect((await places())[0][0]).toBeCloseTo(dragged - 0.5, 5);
    await press(settings.alignStart);
    expect((await places())[0]).toEqual([0, 10]);
    await keys(Key.Ctrl, 'x');
    await waitFor(async () => (await app.count(object('rectangle'))) === 1, 'the cut');
  });

  test('C12 in a drag of several it stays behind, and can still be snapped to', async () => {
    await open([
      rectangle(area(60, 10, 10, 10), LOCKED),
      rectangle(area(10, 30, 10, 10)),
      rectangle(area(30, 45, 10, 10)),
    ]);
    await click(15, 35);
    await click(35, 50, Key.Shift);
    await click(65, 15, Key.Shift);
    expect(await selected()).toEqual([true, true, true]);
    // The left edge of the first moved one comes to 60.3 mm: near the locked one.
    await drag([35, 50], [85.3, 46]);
    expect(await places()).toEqual([
      [60, 10],
      [60, expect.closeTo(26, 0)],
      [80, expect.closeTo(41, 0)],
    ]);
    expect(await selected()).toEqual([true, true, true]);
    // A click on one of them selects just that one.
    await click(65, 31);
    expect(await selected()).toEqual([false, true, false]);
  });

  test('C13 a locked frame does not cover what is in it, nor a small locked object', async () => {
    const frame = area(10, 10, 60, 40);
    const inner = area(20, 20, 20, 10);
    for (const lockedFirst of [true, false]) {
      // The frame is locked and the text is not.
      const locked = [rectangle(frame, LOCKED), words(inner)];
      if (!lockedFirst) locked.reverse();
      const wanted = (isFrame: boolean) => (lockedFirst ? [isFrame, !isFrame] : [!isFrame, isFrame]);
      await open(locked);
      await click(30, 25);
      expect(await selected(), 'a click on the text').toEqual(wanted(false));
      await click(60, 45);
      expect(await selected(), 'a click beside it, in the frame').toEqual(wanted(true));
      await newLabel(app);
    }
    // The smaller one is locked: the click goes to the other one.
    await open([words(inner, LOCKED), rectangle(frame)]);
    await click(30, 25);
    expect(await selected()).toEqual([false, true]);
    expect(await handles()).toBeGreaterThan(0);
    // Where nothing else is, the locked one is reached.
    await newLabel(app);
    await open([words(inner, LOCKED)]);
    await click(30, 25);
    expect(await selected()).toEqual([true]);
  });

  test('C14 a drag from a locked object draws the selection rectangle', async () => {
    await open([
      rectangle(area(0, 0, 100, 60), LOCKED),
      rectangle(area(20, 20, 5, 5)),
      rectangle(area(40, 20, 5, 5)),
      rectangle(area(80, 40, 5, 5)),
      // Wholly under the next one: only the rectangle reaches it.
      rectangle(area(62, 12, 4, 4), LOCKED),
      rectangle(area(60, 10, 10, 10)),
    ]);
    const before = await saved();
    await drag([10, 10], [50, 30]);
    expect(await selected()).toEqual([false, true, true, false, false, false]);
    await drag([55, 5], [75, 25]);
    expect(await selected()).toEqual([false, false, false, false, true, true]);
    // With Shift, what was selected stays.
    await drag([10, 10], [30, 30], Key.Shift);
    expect(await selected()).toEqual([false, true, false, false, true, true]);
    expect(await saved()).toEqual(before);

    // A shaky click still selects the locked object.
    await click(90, 5);
    await click(90, 55);
    expect(await selected()).toEqual([true, false, false, false, false, false]);
    for (const [dx, dy] of [
      [1, 0],
      [0, 1],
      [-2, 0],
    ]) {
      await keys(Key.Escape);
      await sleep(600);
      const from = await at(50, 50);
      await app.drag(from, { x: from.x + dx, y: from.y + dy });
      expect(await selected(), `moved ${dx}, ${dy} pixels`).toEqual([
        true,
        false,
        false,
        false,
        false,
        false,
      ]);
    }
    // And among several selected ones it selects just that one.
    await click(22, 22, Key.Shift);
    expect((await selected()).filter(Boolean)).toHaveLength(2);
    await click(90, 55);
    expect(await selected()).toEqual([true, false, false, false, false, false]);
    // Shift takes it out again.
    await click(90, 55, Key.Shift);
    expect((await selected()).filter(Boolean)).toHaveLength(0);
  });

  test('C15 a locked group and its frame stay while another object is dragged', async () => {
    const group = { group: 1, locked: true };
    await open([
      rectangle(area(10, 10, 10, 10), group),
      rectangle(area(30, 20, 10, 10), group),
      rectangle(area(70, 40, 10, 10)),
    ]);
    await click(15, 15);
    await click(75, 45, Key.Shift);
    expect(await selected()).toEqual([true, true, true]);
    /** Where each frame, box and picture is on the screen. */
    const onScreen = () =>
      app.run(() => {
        const place = (element: Element) => {
          const { x, y } = element.getBoundingClientRect();
          return [Math.round(x), Math.round(y)];
        };
        const boxes = [...document.querySelectorAll('[data-label] [data-object]')];
        return {
          frame: place(document.querySelector('[data-group]')!),
          boxes: boxes.map(place),
          pictures: boxes.map((box) => place(box.previousElementSibling!)),
        };
      });
    const before = await onScreen();
    await sleep(600);
    await app.hold(await at(75, 45), await at(55, 35), Key.Alt);
    await sleep(200);
    const during = await onScreen();
    await app.release();
    expect(during.frame, 'the frame').toEqual(before.frame);
    for (const part of ['boxes', 'pictures'] as const) {
      expect(during[part].slice(0, 2), part).toEqual(before[part].slice(0, 2));
      expect(during[part][2][0], `the dragged ${part}`).toBeLessThan(before[part][2][0] - 20);
    }
    const [first, second, [x, y]] = await places();
    expect([first, second]).toEqual([
      [10, 10],
      [30, 20],
    ]);
    expect(Math.abs(x - 50) + Math.abs(y - 30), `${x}, ${y}`).toBeLessThan(0.5);
  });

  // For each type: what its settings hold, and must still hold after all tries.
  const TYPES: [string, object][] = [
    ['a text', words(area(20, 15, 40, 20))],
    ['a barcode', ean13(area(20, 15, 40, 20))],
    ['a rectangle', rectangle(area(20, 15, 40, 20), { corner_mm: 3 })],
    ['a picture', { type: 'image', ...area(20, 15, 40, 20), data: '', style: 'dots' }],
  ];

  /** Every control of the settings of the object, below the buttons for all objects. */
  const controls = () =>
    app.run(() => {
      const all = document.querySelectorAll<HTMLElement>(
        'aside input, aside textarea, aside [role="switch"], aside [role="slider"], aside [role="combobox"], aside button',
      );
      const buttons = document.querySelector('aside h2 + div')!;
      return [...all]
        .filter((element) => !buttons.contains(element))
        .map((element) => ({
          name: element.outerHTML.slice(0, 80),
          inert: element.closest('[inert]') !== null,
          value: (element as HTMLInputElement).value ?? '',
        }));
    });

  test.each(TYPES)('C16 the settings of %s can be seen but not used', async (_what, made) => {
    const one: any = { ...made, ...LOCKED };
    if (one.type === 'image') {
      one.data = await app.run(() => {
        const canvas = document.createElement('canvas');
        canvas.width = canvas.height = 40;
        const context = canvas.getContext('2d')!;
        context.fillStyle = '#888';
        context.fillRect(0, 0, 40, 40);
        return canvas.toDataURL('image/png').split(',')[1];
      });
    }
    await open([one]);
    const before = await saved();
    await click(40, 25);
    expect(await selected()).toEqual([true]);
    const found = await controls();
    expect(found.length).toBeGreaterThan(3);
    expect(found.filter((control) => !control.inert)).toEqual([]);
    expect(found.map((control) => control.value)).toEqual(expect.arrayContaining(['20', '15', '40']));

    // Of the buttons, only Duplicate and Unlock are on.
    const others = [
      ...ALIGNMENTS,
      settings.rotate,
      settings.flipHorizontal,
      settings.flipVertical,
      settings.toFront,
      settings.toBack,
      settings.notPrinted,
      settings.makeGroup,
      settings.ungroup,
      settings.delete,
    ];
    for (const name of others) expect(await isOff(name), name).toBe(true);
    expect(await isOff(settings.duplicate)).toBe(false);
    expect(await isOff(settings.unlock)).toBe(false);
    expect(await app.count(icon(settings.lock))).toBe(0);

    // The mouse does nothing on any of them.
    const SELECTOR =
      'aside input, aside textarea, aside [role="switch"], aside [role="slider"], aside [data-slot="slider"], aside button';
    /** Where the control with this number is, once it is scrolled into view. */
    const point = (index: number) =>
      app.run(
        (css: string, index: number) => {
          const buttons = document.querySelector('aside h2 + div')!;
          const element = [...document.querySelectorAll(css)].filter((e) => !buttons.contains(e))[
            index
          ];
          if (!element) return null;
          element.scrollIntoView({ block: 'nearest' });
          const { x, y, width, height } = element.getBoundingClientRect();
          return { x: x + width * 0.8, y: y + height / 2 };
        },
        SELECTOR,
        index,
      );
    let tried = 0;
    for (let next = await point(0); next; next = await point(++tried)) {
      await app.clickAt(next);
      await app.press('9');
    }
    expect(tried).toBeGreaterThan(3);
    // Nor does Tab reach them.
    await app.run((css: string) => document.querySelector<HTMLElement>(css)!.focus(), icon(settings.unlock));
    const reached: string[] = [];
    for (let i = 0; i < 40; i++) {
      await app.press(Key.Tab);
      reached.push(
        ...(await app.run(() => {
          const active = document.activeElement;
          return active?.closest('[inert]') ? [active.outerHTML.slice(0, 80)] : [];
        })),
      );
      const inSettings = await app.run(() => {
        const active = document.activeElement!;
        const buttons = document.querySelector('aside h2 + div')!;
        return active.closest('aside') !== null && !buttons.contains(active)
          ? active.outerHTML.slice(0, 80)
          : '';
      });
      if (inSettings) reached.push(inSettings);
    }
    expect(reached).toEqual([]);
    await blur();
    if (await app.count(DIALOG)) await app.press(Key.Escape);
    expect(await saved()).toEqual(before);
  });

  test('C16 a double click on a locked text does not put the cursor in its field', async () => {
    await open([words(area(20, 15, 40, 20), LOCKED)]);
    await sleep(600);
    await app.clickAt(await at(40, 25), 2);
    await sleep(300);
    expect(await app.run(() => document.activeElement instanceof HTMLTextAreaElement)).toBe(false);
    await app.press('z');
    expect((await saved())[0].text).toBe('MMM');
    // Duplicate is on, and the copy can be changed.
    await click(40, 25);
    await press(settings.duplicate);
    expect((await saved()).map((one) => one.locked)).toEqual([true, undefined]);
    expect(await handles()).toBeGreaterThan(0);
    // Ctrl+C and Ctrl+V, too.
    await click(90, 55);
    await click(30, 16);
    await keys(Key.Ctrl, 'c');
    await keys(Key.Ctrl, 'v');
    await waitFor(async () => (await app.count(object('text'))) === 3, 'the pasted copy');
    expect((await saved()).map((one) => one.locked)).toEqual([true, undefined, undefined]);
  });

  test('C19 Ctrl+A leaves it out, undo works, and lock and "Do not print" are saved', async () => {
    await open([rectangle(area(10, 10, 20, 10)), rectangle(area(50, 30, 20, 10))]);
    await click(20, 15);
    await press(settings.lock);
    await keys(Key.Ctrl, 'a');
    expect(await selected()).toEqual([false, true]);
    await keys(Key.Ctrl, 'z');
    await keys(Key.Ctrl, 'a');
    expect(await selected()).toEqual([true, true]);
    await keys(Key.Ctrl, 'y');
    await keys(Key.Ctrl, 'a');
    expect(await selected()).toEqual([false, true]);
    await press(settings.notPrinted);
    await press(topBar.undo);
    expect((await saved())[1].not_printed).toBeUndefined();
    await press(topBar.redo);

    const path = file();
    await saveAs(app, path);
    const { objects } = JSON.parse(readFileSync(path, 'utf8'));
    expect(objects.map((one: any) => [one.locked, one.not_printed])).toEqual([
      [true, undefined],
      [undefined, true],
    ]);
    await newLabel(app);
    await app.answerDialog('open', path);
    await press(topBar.open);
    await waitFor(async () => (await pictures()) === 2, 'the label');
    await keys(Key.Ctrl, 'a');
    expect(await selected()).toEqual([false, true]);
    expect(
      await app.run(
        (css: string) => document.querySelector(css)!.getAttribute('aria-pressed'),
        icon(settings.notPrinted),
      ),
    ).toBe('true');
    await click(90, 55);
    await click(20, 15);
    expect(await handles()).toBe(0);
    expect(await app.count(icon(settings.unlock))).toBe(1);
  });
});

/** How dark the screen is at these millimetres, from 0 (white) to 255 (black). */
async function darkness(places: [number, number][]): Promise<number[]> {
  await sleep(300);
  const shot = join(app.folder, 'screen.png');
  await app.screenshot(shot);
  const points = [];
  for (const place of places) points.push(await at(...place));
  return app.run(
    async (png: number[], points: { x: number; y: number }[]) => {
      const image = await createImageBitmap(new Blob([new Uint8Array(png)]));
      const context = new OffscreenCanvas(image.width, image.height).getContext('2d')!;
      context.drawImage(image, 0, 0);
      const scale = image.width / innerWidth;
      return points.map(({ x, y }) => {
        const [red, green, blue] = context.getImageData(
          Math.floor(x * scale),
          Math.floor(y * scale),
          1,
          1,
        ).data;
        return Math.round(255 - (red + green + blue) / 3);
      });
    },
    [...readFileSync(shot)],
    points,
  );
}

/** Whether the box of each object has a dashed outline inside it. */
const dashed = () =>
  app.run(() =>
    [...document.querySelectorAll('[data-label] [data-object]')].map((box) =>
      // 1 pixel: the outline of a broken object is 2 pixels wide.
      [...box.querySelectorAll('div')].some((child) => {
        const { borderTopStyle, borderTopWidth } = getComputedStyle(child);
        return borderTopStyle === 'dashed' && borderTopWidth === '1px';
      }),
    ),
  );

/** What the `barchasb` command gives to the fake `lp` for this label file. */
function printedByTheCommand(label: string): Buffer {
  const folder = join(app.folder, 'by-command');
  mkdirSync(folder, { recursive: true });
  execFileSync(CLI, ['print', label, PRINTERS[0], '1'], {
    env: {
      PATH: FAKE_LP,
      CUPS_SERVER: NO_SERVER,
      FAKE_LP_DIR: folder,
      FAKE_LP_CAT: app.env.FAKE_LP_CAT,
    },
  });
  return readFileSync(join(folder, 'stdin'));
}

test('C17 what is not printed is pale and dashed, and not on the paper', async () => {
  const solid = { filled: true };
  const printed = rectangle(area(10, 10, 20, 20), solid);
  const off = rectangle(area(40, 10, 20, 20), solid);
  // Too few digits: it has its message, but does not stop the print.
  const wrong = ean13(area(30, 35, 45, 20), { data: '123', not_printed: true });
  await open([printed, off, wrong], 1);
  expect(await darkness([[50, 20]])).toEqual([255]);
  await click(50, 20);
  await sleep(300);
  const draws = await app.countCalls('draw_object');
  await press(settings.notPrinted);
  await click(90, 5);
  const [black, pale] = await darkness([
    [20, 20],
    [50, 20],
  ]);
  expect(black).toBe(255);
  // 40 % of black.
  expect(pale).toBeGreaterThan(85);
  expect(pale).toBeLessThan(120);
  expect(await dashed()).toEqual([false, true, true]);
  await app.see(texts.objectError('ean13', ''));
  expect(await draws(), 'pictures drawn again').toBe(0);

  // Also while it is being dragged, and it can be moved as any other.
  await sleep(600);
  await app.hold(await at(50, 20), await at(50, 25), Key.Alt);
  const [held] = await darkness([[50, 24]]);
  await app.release();
  expect(held).toBeGreaterThan(85);
  expect(held).toBeLessThan(120);
  await press(topBar.undo);

  await app.click(button(topBar.print));
  await app.see(PRINTERS[0]);
  const submit = '[role="dialog"] button[type="submit"]';
  await waitFor(
    () => app.run((css: string) => !document.querySelector<HTMLButtonElement>(css)!.disabled, submit),
    'Print to be on',
  );
  await app.click(submit);
  await dialogGone(app);
  const bytes = printedByTheCommand(labelFile([printed]));
  expect(app.printed()!.bytes.equals(bytes), 'the bytes of the label without the two').toBe(true);

  // Back on the print: dark again, and the message stops the print.
  await keys(Key.Ctrl, 'a');
  await press(settings.notPrinted);
  await press(settings.notPrinted);
  expect((await saved()).map((one) => one.not_printed)).toEqual([undefined, undefined, undefined]);
  await click(90, 5);
  expect(await darkness([[50, 20]])).toEqual([255]);
  expect(await dashed()).toEqual([false, false, false]);
});

test('C17 what is not printed is not on the cards of the print window', async () => {
  const off = { not_printed: true };
  const paths = writeSample(app, PRODUCTS, {
    objects: [
      words(area(5, 5, 60, 12), { text: '{name}' }),
      rectangle(area(5, 25, 30, 20), { filled: true, ...off }),
      // A column that the list does not have: printed, it would stop the print.
      words(area(40, 25, 50, 12), { text: '{gone}', ...off }),
    ],
  });
  await app.answerDialog('open', paths.label);
  await app.click(icon(topBar.open));
  await app.see('products.json');
  await app.click(button(topBar.print));
  await app.see(PRINTERS[0]);
  await waitFor(async () => (await app.count('[data-card] img')) >= 3, 'the pictures on the cards');
  await sleep(700);
  const cards = await app.run(() =>
    [...document.querySelectorAll('[data-card]')].map((card) => [
      card.querySelectorAll('img').length,
      card.getAttribute('data-colour'),
    ]),
  );
  expect(cards).toEqual([
    [1, null],
    [1, null],
    [1, null],
  ]);
});

test('C22 when the row changes, what is not printed is pale in the old label too', async () => {
  const own = app;
  app = await App.start({ motion: true });
  try {
    const paths = writeSample(app, PRODUCTS, {
      objects: [
        rectangle(area(10, 10, 20, 20), { filled: true }),
        rectangle(area(40, 10, 20, 20), { filled: true, not_printed: true }),
        words(area(5, 40, 90, 12), { text: '{name}' }),
      ],
    });
    await app.answerDialog('open', paths.label);
    await app.click(icon(texts.topBar.open));
    await waitFor(async () => (await pictures()) === 3, 'the pictures');
    await sleep(1000);
    // The old label is the only canvas of the last layer that is no blur. It is
    // read at once, while it is still there.
    const old = await app.run(async (name: string) => {
      document.querySelector<HTMLElement>(`[aria-label="${name}"]`)!.click();
      const passing = document.querySelector('[data-label]')!.lastElementChild!;
      let found: HTMLCanvasElement | undefined;
      for (let i = 0; i < 60 && !found; i++) {
        await new Promise((resolve) => requestAnimationFrame(resolve));
        found = [...passing.querySelectorAll('canvas')].find((canvas) => !canvas.style.left);
      }
      if (!found) return null;
      const context = found.getContext('2d')!;
      // The label is 100 mm wide. The last place is paper.
      return [20, 50, 35].map((x) => {
        const scale = found.width / 100;
        const [red, green, blue, alpha] = context.getImageData(
          Math.round(x * scale),
          Math.round(20 * scale),
          1,
          1,
        ).data;
        return [255 - Math.round((red + green + blue) / 3), alpha];
      });
    }, texts.pager.next);
    expect(old, 'the picture of the old label').not.toBeNull();
    const [[printed], [off], [paper]] = old!;
    expect(old!.map(([, alpha]) => alpha)).toEqual([255, 255, 255]);
    expect([printed, paper]).toEqual([255, 0]);
    // 40 % of black.
    expect(off).toBeGreaterThanOrEqual(100);
    expect(off).toBeLessThanOrEqual(104);
  } finally {
    await app.close();
    app = own;
  }
});

/** Which corners of the picture of the only object are black. */
const corners = () =>
  app.run((css: string) => {
    const canvas = document.querySelector<HTMLCanvasElement>(css)!;
    const context = canvas.getContext('2d')!;
    const { width, height } = canvas;
    const places = {
      topLeft: [2, 2],
      topRight: [width - 3, 2],
      bottomRight: [width - 3, height - 3],
      bottomLeft: [2, height - 3],
    };
    return Object.entries(places)
      .filter(([, [x, y]]) => context.getImageData(x, y, 1, 1).data[3] > 128)
      .map(([name]) => name)
      .join();
  }, picture('[data-object]'));
const shows = (corner: string, when: string) =>
  waitFor(async () => (await corners()) === corner, `black ${corner} ${when}`).catch(async () => {
    throw new Error(`${when}: black at "${await corners()}" instead of "${corner}"`);
  });

/** A 3:2 picture that is black only in its top left corner. */
const cornerPicture = () =>
  app.run(() => {
    const canvas = document.createElement('canvas');
    canvas.width = 120;
    canvas.height = 80;
    const context = canvas.getContext('2d')!;
    context.fillStyle = '#fff';
    context.fillRect(0, 0, 120, 80);
    context.fillStyle = '#000';
    context.fillRect(0, 0, 40, 30);
    return canvas.toDataURL('image/png').split(',')[1];
  });

const CLOCKWISE = ['topLeft', 'topRight', 'bottomRight', 'bottomLeft'];
const MIRRORED: Record<string, [string, string]> = {
  // Left to right, top to bottom.
  topLeft: ['topRight', 'bottomLeft'],
  topRight: ['topLeft', 'bottomRight'],
  bottomRight: ['bottomLeft', 'topRight'],
  bottomLeft: ['bottomRight', 'topLeft'],
};

test.each([0, 90, 180, 270])(
  'C18 flips mean what the eye sees on an object turned by %d, also after "Turn label"',
  async (rotation) => {
    const sideways = rotation % 180 !== 0;
    const box = sideways ? area(20, 10, 20, 30) : area(20, 10, 30, 20);
    const data = await cornerPicture();
    const image = { type: 'image', ...box, data, rotation: rotation || undefined };
    await open([image]);
    const start = CLOCKWISE[rotation / 90];
    await shows(start, 'at first');
    const middle: [number, number] = [box.x_mm + box.width_mm / 2, box.y_mm + box.height_mm / 2];
    await click(...middle);
    const [across, down] = MIRRORED[start];
    await press(settings.flipHorizontal);
    await shows(across, 'flipped left to right');
    await press(settings.flipHorizontal);
    await shows(start, 'flipped back');
    await press(settings.flipVertical);
    await shows(down, 'flipped top to bottom');
    await press(settings.flipVertical);
    await press(settings.flipHorizontal);
    await shows(across, 'flipped left to right');

    await click(90, 55);
    await app.click(button(settings.turnLabel));
    const turned = CLOCKWISE[(CLOCKWISE.indexOf(across) + 1) % 4];
    await shows(turned, 'after the label is turned');
    // The window shows what the command prints.
    const path = file();
    await saveAs(app, path);
    execFileSync(CLI, ['preview', path, `${path}.png`]);
    const [kept] = JSON.parse(readFileSync(path, 'utf8')).objects;
    const printed = await app.run(
      async (png: number[], places: [number, number][]) => {
        const picture = await createImageBitmap(new Blob([new Uint8Array(png)]));
        const context = new OffscreenCanvas(picture.width, picture.height).getContext('2d')!;
        context.drawImage(picture, 0, 0);
        return places.map(
          ([x, y]) =>
            context.getImageData(Math.round((x * 300) / 25.4), Math.round((y * 300) / 25.4), 1, 1)
              .data[0] < 128,
        );
      },
      [...readFileSync(`${path}.png`)],
      [
        [kept.x_mm + 1, kept.y_mm + 1],
        [kept.x_mm + kept.width_mm - 1, kept.y_mm + 1],
        [kept.x_mm + kept.width_mm - 1, kept.y_mm + kept.height_mm - 1],
        [kept.x_mm + 1, kept.y_mm + kept.height_mm - 1],
      ] as [number, number][],
    );
    expect(CLOCKWISE.filter((_, i) => printed[i]).join()).toBe(turned);
  },
);

test.each([
  ['code128', { data: 'ABC', show_text: true }],
  ['qr', { data: 'ABC' }],
  ['ean13', { data: '5901234123457', show_text: true }],
  ['barcode', { kind: 'code39', data: 'ABC', show_text: true }],
])('C18 the flip buttons are off for a %s, and for several objects', async (type, more) => {
  const flips = async () => [
    await isOff(settings.flipHorizontal),
    await isOff(settings.flipVertical),
  ];
  await open([{ type, ...area(5, 5, 45, 25), ...more }, rectangle(area(60, 30, 20, 20))]);
  await click(25, 15);
  expect(await flips()).toEqual([true, true]);
  await click(70, 40);
  expect(await flips()).toEqual([false, false]);
  await keys(Key.Ctrl, 'a');
  expect(await flips()).toEqual([true, true]);
});

const { SHOTS } = process.env;

test.runIf(SHOTS).each(['light', 'dark', 'persian'])(
  'C20 screenshots, %s',
  async (look) => {
    mkdirSync(SHOTS!, { recursive: true });
    const own = app;
    app = await App.start({ dark: look === 'dark' });
    try {
      if (look === 'persian') {
        await app.click(button(texts.otherLanguage));
        useTexts('fa');
      }
      const shot = async (name: string) => {
        await sleep(800);
        await app.screenshot(join(SHOTS!, `${look}-${name}.png`));
      };
      await open([
        words(area(5, 5, 50, 12), { text: 'زعفران قائنات', size_pt: 18, ...LOCKED }),
        ean13(area(5, 25, 45, 25)),
        rectangle(area(60, 8, 30, 20), { filled: true, not_printed: true }),
        words(area(55, 40, 40, 12), { text: 'فقط در پنجره', not_printed: true }),
      ]);
      // Takes the mouse off the "Open" button, whose tooltip would be in the picture.
      await click(90, 55);
      await shot('label');
      await click(30, 10);
      await shot('locked-text');
      await click(90, 55);
      await click(75, 18);
      await shot('not-printed-selected');
      await click(90, 55);
      await click(30, 10);
      await click(20, 37, Key.Shift);
      await shot('locked-and-another');
    } finally {
      await app.close();
      app = own;
      useTexts('en');
    }
  },
);
