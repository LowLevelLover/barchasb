// Which object lies on top: what the window shows, what can still be reached with
// the mouse, and how the order and the inside of a shape are changed.
import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { afterAll, afterEach, beforeAll, beforeEach, describe, expect, test } from 'vitest';
import { useTexts } from '../../src/lib/texts';
import { App, CLI, Key, sleep, waitFor, type Point } from './driver';
import {
  add,
  button,
  DIALOG,
  field,
  icon,
  inside,
  newLabel,
  number,
  object,
  picture,
  saveAs,
  texts,
} from './ui';

const { settings, topBar } = texts;

let app: App;
beforeAll(async () => {
  app = await App.start();
});
afterAll(() => app?.close());
beforeEach(async () => {
  // A test that failed may have left the mouse pressed.
  await app.release();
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
const black = (box: Box) => rectangle(box, { filled: true });
const white = (box: Box) => rectangle(box, { white_inside: true });
const words = (box: Box) => ({
  type: 'text',
  ...box,
  text: 'MMM',
  font: 'Dastkhat',
  size_pt: 12,
  weight: 700,
  vertical_align: 'middle',
});

/** A black square and a white box over its right half. */
const SQUARE = black(area(10, 10, 20, 20));
const COVER = white(area(20, 5, 30, 30));

const file = () => join(app.folder, `order-${Math.random().toString(36).slice(2)}.json`);

/** Opens a label of 100 x 60 mm with these objects, and waits for their pictures. */
async function open(objects: object[]) {
  const path = file();
  const label = { width_mm: 100, height_mm: 60, gap_mm: 2, objects };
  writeFileSync(path, JSON.stringify(label));
  await app.answerDialog('open', path);
  await app.click(icon(topBar.open));
  if (await app.count(DIALOG)) await app.click(button(texts.unsaved.discard));
  await waitFor(
    async () =>
      (await app.run(
        (css: string) =>
          [...document.querySelectorAll<HTMLCanvasElement>(css)].filter((canvas) => canvas.width > 0)
            .length,
        picture('[data-object]'),
      )) === objects.length,
    'the pictures',
  );
  await sleep(300);
}

/** The objects of the label as they are saved. */
async function saved(): Promise<any[]> {
  const path = file();
  await saveAs(app, path);
  return JSON.parse(readFileSync(path, 'utf8')).objects;
}

/** Where on the screen the millimetres of the label are, as it lies now. */
async function onLabel(): Promise<(x: number, y: number) => Point> {
  const { x: left, y: top } = await app.rect('[data-label]');
  const width = await app.run(() =>
    parseFloat(document.querySelector<HTMLElement>('[data-label]')!.style.width),
  );
  return (x, y) => ({ x: left + (x * width) / 100, y: top + (y * width) / 100 });
}

/** The point of the screen that is at these millimetres of the label. */
const at = async (x: number, y: number) => (await onLabel())(x, y);

/** Whether the screen is black at each of these millimetres of the label. */
async function screen(places: [number, number][]): Promise<boolean[]> {
  await sleep(300);
  const shot = join(app.folder, 'screen.png');
  await app.screenshot(shot);
  // Asked once: thousands of places are looked at, and the label stands still.
  const point = await onLabel();
  const points = places.map((place) => point(...place));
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
        return red + green + blue < 3 * 128;
      });
    },
    [...readFileSync(shot)],
    points,
  );
}

/**
 * The places, 1 mm apart, where the picture of the `barchasb` command is all black
 * or all white 1 mm around, and the colour there. Places near the sides of the
 * `framed` boxes are left out: the window may draw a frame and handles there.
 */
async function core(objects: object[], framed: Box[] = []) {
  const path = file();
  const label = { width_mm: 100, height_mm: 60, gap_mm: 2, objects };
  writeFileSync(path, JSON.stringify(label));
  execFileSync(CLI, ['preview', path, `${path}.png`]);
  const places: [number, number][] = [];
  for (let x = 2; x <= 58; x++) {
    for (let y = 2; y <= 42; y++) {
      const near = framed.some((box) => {
        const beside = Math.max(box.x_mm - x, x - box.x_mm - box.width_mm);
        const above = Math.max(box.y_mm - y, y - box.y_mm - box.height_mm);
        return Math.abs(Math.max(beside, above)) <= 2;
      });
      if (!near) places.push([x, y]);
    }
  }
  return app.run(
    async (png: number[], places: [number, number][]) => {
      const image = await createImageBitmap(new Blob([new Uint8Array(png)]));
      const context = new OffscreenCanvas(image.width, image.height).getContext('2d')!;
      context.drawImage(image, 0, 0);
      const dots = (mm: number) => Math.round((mm * 300) / 25.4);
      return places.flatMap(([x, y]) => {
        const size = 2 * dots(0.7) + 1;
        const { data } = context.getImageData(dots(x - 0.7), dots(y - 0.7), size, size);
        let black = 0;
        for (let i = 0; i < data.length; i += 4) if (data[i] < 128) black += 1;
        if (black !== 0 && black !== size * size) return [];
        return [{ place: [x, y] as [number, number], black: black > 0 }];
      });
    },
    [...readFileSync(`${path}.png`)],
    places,
  );
}

/** That the window shows the black and white of the core. */
async function expectAsPrinted(objects: object[], framed: Box[] = []) {
  const wanted = await core(objects, framed);
  const shown = await screen(wanted.map(({ place }) => place));
  const wrong = wanted.filter(({ black }, i) => shown[i] !== black);
  expect(wrong, 'places that differ from the print').toEqual([]);
  expect(wanted.filter(({ black }) => black).length, 'black places').toBeGreaterThan(10);
  expect(wanted.filter(({ black }) => !black).length, 'white places').toBeGreaterThan(20);
}

describe('the window shows the order of the file', () => {
  /** In the middle of the hidden half of the square, and of its open half. */
  const HALVES: [number, number][] = [
    [25, 20],
    [15, 20],
  ];

  test.each([
    ['a white box in front hides the half behind it', [SQUARE, COVER], [false, true]],
    ['the square in front stays whole', [COVER, SQUARE], [true, true]],
  ])('%s', async (_what, objects, halves) => {
    await open(objects);
    expect(await screen(HALVES)).toEqual(halves);
    await expectAsPrinted(objects);
  });

  test('a square that is dragged behind a white box stays behind it', async () => {
    await open([SQUARE, COVER]);
    await app.hold(await at(12, 20), await at(18, 20), Key.Alt);
    // Now from 16 to 36 mm: white from the box on.
    const places: [number, number][] = [
      [12, 20],
      [18, 20],
      [25, 20],
      [32, 20],
    ];
    expect(await screen(places)).toEqual([false, true, false, false]);
    const moved = { ...SQUARE, x_mm: 16 };
    await expectAsPrinted([moved, COVER], [moved]);
    await app.release();
    expect((await saved())[0]).toMatchObject({ x_mm: 16, y_mm: 10 });
  });

  test('a white box that is dragged over the square hides it on the way', async () => {
    await open([SQUARE, COVER]);
    await app.hold(await at(45, 20), await at(39, 20), Key.Alt);
    // Now from 14 to 44 mm.
    const places: [number, number][] = [
      [12, 20],
      [17, 20],
      [25, 20],
    ];
    expect(await screen(places)).toEqual([true, false, false]);
    const moved = { ...COVER, x_mm: 14 };
    await expectAsPrinted([SQUARE, moved], [moved]);
    await app.release();
    expect((await saved())[1]).toMatchObject({ x_mm: 14, y_mm: 5 });
  });

  test('a turn of the label keeps what is hidden', async () => {
    await open([SQUARE, COVER]);
    await app.click(button(settings.turnLabel));
    await app.click(icon(topBar.undo));
    await sleep(500);
    await expectAsPrinted([SQUARE, COVER]);
  });
});

describe('what the mouse can reach', () => {
  const small = words(area(20, 20, 12, 6));
  const frame = white(area(5, 5, 60, 45));

  test.each([
    ['in front of', [small, frame], false],
    ['behind', [frame, small], true],
  ])('a small text with a white frame %s it is clicked and dragged', async (_what, objects, seen) => {
    await open(objects);
    const reachable = () =>
      app.run((css: string) => {
        const box = document.querySelector('[data-object="text"]')!;
        const { x, y, width, height } = box.getBoundingClientRect();
        const top = document.elementFromPoint(x + width / 2, y + height / 2);
        return top === box && document.querySelector<HTMLCanvasElement>(css)!.width > 0;
      }, picture(object('text')));
    expect(await reachable()).toBe(true);
    // In the middle of the letters, black only when the text lies in front.
    const letters: [number, number][] = [];
    for (let x = 21; x <= 31; x += 0.25) letters.push([x, 23]);
    expect((await screen(letters)).includes(true)).toBe(seen);

    await app.clickAt(await at(26, 23));
    expect(await app.value('textarea')).toBe('MMM');
    await app.drag(await at(26, 23), await at(36, 33), Key.Alt);
    expect(await number(app, settings.x)).toBeCloseTo(30, 0);
    expect(await number(app, settings.y)).toBeCloseTo(30, 0);
    const after = await saved();
    expect(after.map(({ type }) => type)).toEqual(objects.map(({ type }) => type));
    expect(after.find(({ type }) => type === 'rectangle')).toMatchObject({ x_mm: 5, y_mm: 5 });
  });

  test('a wholly hidden square is selected and dragged, and stays hidden', async () => {
    await open([black(area(20, 20, 10, 10)), frame]);
    expect(await screen([[25, 25]])).toEqual([false]);
    await app.drag(await at(25, 25), await at(45, 25), Key.Alt);
    expect(await number(app, settings.x)).toBeCloseTo(40, 0);
    expect(await screen([[45, 27]])).toEqual([false]);
    expect((await saved())[1]).toMatchObject({ x_mm: 5, y_mm: 5 });
  });
});

describe('to the front and to the back', () => {
  /** Each canvas lies just before the box of its object, in the order of the file. */
  const stack = () =>
    app.run(() => {
      const boxes = [...document.querySelectorAll<HTMLElement>('[data-label] [data-object]')];
      return boxes.map((box) => {
        const canvas = box.previousElementSibling as HTMLCanvasElement;
        const [one, other] = [box.getBoundingClientRect(), canvas.getBoundingClientRect()];
        const together =
          canvas.tagName === 'CANVAS' &&
          Math.abs(one.x - other.x) < 1 &&
          Math.abs(one.width - other.width) < 1 &&
          Math.abs(one.y - other.y) < 1 &&
          Math.abs(one.height - other.height) < 1;
        const { data } = canvas.getContext('2d')!.getImageData(canvas.width >> 1, canvas.height >> 1, 1, 1);
        // What is in the middle of the picture: see-through, white or black.
        const middle = data[3] < 128 ? 'see-through' : data[0] < 128 ? 'black' : 'white';
        return together ? `${box.dataset.object} ${middle}` : 'apart';
      });
    });

  test('the keys and buttons change the file and the window, and nothing is drawn', async () => {
    await open([SQUARE, COVER]);
    const middle = () => screen([[25, 20]]);
    const types = async () => (await saved()).map(({ x_mm }) => x_mm);
    expect(await middle()).toEqual([false]);
    await app.clickAt(await at(12, 20));
    const draws = await app.countCalls('draw_object');

    await app.press(Key.Ctrl, ']');
    expect(await middle()).toEqual([true]);
    expect(await stack()).toEqual(['rectangle white', 'rectangle black']);
    expect(await types()).toEqual([20, 10]);
    // It stays selected.
    expect(await number(app, settings.x)).toBe(10);

    await app.press(Key.Ctrl, '[');
    expect(await middle()).toEqual([false]);
    expect(await types()).toEqual([10, 20]);

    await app.click(icon(settings.toFront));
    expect(await middle()).toEqual([true]);
    expect(await types()).toEqual([20, 10]);
    await app.click(icon(topBar.undo));
    expect(await middle()).toEqual([false]);
    expect(await types()).toEqual([10, 20]);
    await app.click(icon(topBar.redo));
    expect(await middle()).toEqual([true]);
    await app.click(icon(settings.toBack));
    expect(await middle()).toEqual([false]);
    expect(await stack()).toEqual(['rectangle black', 'rectangle white']);
    expect(await types()).toEqual([10, 20]);
    expect(await draws()).toBe(0);
  });

  test('several objects keep their order, also after many changes', async () => {
    const three = [
      black(area(10, 10, 10, 10)),
      { type: 'qr', ...area(30, 10, 10, 10), data: 'a' },
      white(area(50, 10, 10, 10)),
    ];
    await open(three);
    const places = async () => (await saved()).map(({ x_mm }) => x_mm);
    await app.clickAt(await app.center('[data-object="rectangle"]'));
    await app.clickAt(await app.center(object('qr')), 1, Key.Shift);
    await app.click(icon(settings.toFront));
    expect(await places()).toEqual([50, 10, 30]);
    expect(await stack()).toEqual(['rectangle white', 'rectangle black', expect.stringMatching(/^qr/)]);
    // Once more changes nothing: one undo takes back the one change.
    await app.click(icon(settings.toFront));
    await app.click(icon(topBar.undo));
    expect(await places()).toEqual([10, 30, 50]);
    await app.click(icon(settings.toBack));
    expect(await places()).toEqual([10, 30, 50]);
    await app.click(icon(topBar.redo));
    expect(await places()).toEqual([50, 10, 30]);
    expect(await stack()).toEqual(['rectangle white', 'rectangle black', expect.stringMatching(/^qr/)]);
  });

  test('the keys do nothing in a text field or without a selection', async () => {
    await open([words(area(10, 10, 40, 10)), black(area(10, 30, 10, 10))]);
    const types = async () => (await saved()).map(({ type }) => type);
    await app.press(Key.Ctrl, ']');
    expect(await types()).toEqual(['text', 'rectangle']);
    await app.clickAt(await app.center(object('text')));
    await app.click('textarea');
    await app.press(Key.Ctrl, ']');
    await app.press(Key.Ctrl, '[');
    expect(await types()).toEqual(['text', 'rectangle']);
  });
});

describe('the inside of a rectangle and an ellipse', () => {
  const chosen = () =>
    app.run((name: string) => {
      const title = [...document.querySelectorAll('aside span')].find(
        (span) => span.textContent!.trim() === name,
      );
      return [...title!.parentElement!.querySelectorAll('button[data-state="on"]')]
        .map((button) => button.textContent!.trim())
        .join();
    }, settings.inside);

  /** See-through, white or black: the middle of the picture on the canvas. */
  const middle = (type: 'rectangle' | 'ellipse') =>
    app.run((css: string) => {
      const canvas = document.querySelector<HTMLCanvasElement>(css)!;
      const context = canvas.getContext('2d')!;
      const { data } = context.getImageData(canvas.width >> 1, canvas.height >> 1, 1, 1);
      return data[3] === 0 ? 'see-through' : data[0] < 128 ? 'black' : 'white';
    }, picture(object(type)));
  const shows = (type: 'rectangle' | 'ellipse', wanted: string) =>
    waitFor(async () => (await middle(type)) === wanted, `a ${wanted} ${type}`);

  test.each(['rectangle', 'ellipse'] as const)(
    'choosing it changes the %s, its file and its picture',
    async (type) => {
      await add(app, type);
      const fields = async () => {
        const [{ filled, white_inside }] = await saved();
        return { filled, white_inside };
      };
      expect(await chosen()).toBe(settings.seeThrough);
      await app.click(inside(settings.white));
      expect(await fields()).toEqual({ filled: false, white_inside: true });
      expect(await chosen()).toBe(settings.white);
      await shows(type, 'white');
      await app.click(inside(settings.black));
      expect(await fields()).toEqual({ filled: true, white_inside: undefined });
      await shows(type, 'black');
      // A second press keeps the choice.
      await app.click(inside(settings.black));
      expect(await chosen()).toBe(settings.black);
      await app.click(inside(settings.seeThrough));
      expect(await fields()).toEqual({ filled: false, white_inside: undefined });
      await shows(type, 'see-through');
      // Each choice was one step.
      await app.click(icon(topBar.undo));
      expect(await chosen()).toBe(settings.black);
      await app.click(icon(topBar.undo));
      expect(await chosen()).toBe(settings.white);
      await shows(type, 'white');
    },
  );

  test('a file that was opened shows each of the three', async () => {
    const box = (x: number) => area(x, 10, 20, 20);
    await open([
      rectangle(box(5)),
      white(box(35)),
      // A filled shape is black, whatever `white_inside` says.
      rectangle(box(65), { filled: true, white_inside: true }),
    ]);
    for (const [x, name] of [
      [15, settings.seeThrough],
      [45, settings.white],
      [75, settings.black],
    ] as const) {
      await app.clickAt(await at(x, 20));
      expect(await chosen()).toBe(name);
    }
    expect(await app.count(`[title="${topBar.unsaved}"]`), 'looking changes nothing').toBe(0);
  });
});

describe('the settings have room for all buttons', () => {
  afterEach(async () => {
    if (texts.direction === 'rtl') {
      await app.click(button(texts.otherLanguage));
      useTexts('en');
    }
  });

  test.each(['en', 'fa'] as const)('without a scroll bar to the side, %s', async (language) => {
    if (language === 'fa') {
      await app.click(button(texts.otherLanguage));
      useTexts('fa');
    }
    await add(app, 'rectangle');
    await sleep(300);
    const sizes = await app.run(
      (first: string[], seeThrough: string) => {
        const panel = document.querySelector('aside')!;
        // The rows of buttons, each found by its first button.
        const rows = first.map((name) => {
          return document.querySelector(`[aria-label="${name}"]`)!.parentElement!;
        });
        const choice = [...panel.querySelectorAll('button')].find(
          (button) => button.textContent!.trim() === seeThrough,
        )!.parentElement!;
        const inside = (element: Element) => {
          const [one, other] = [element.getBoundingClientRect(), panel.getBoundingClientRect()];
          return one.left >= other.left - 0.5 && one.right <= other.right + 0.5;
        };
        const lines = (row: Element) =>
          new Set([...row.children].map((child) => Math.round(child.getBoundingClientRect().top)))
            .size;
        return {
          buttons: rows.map((row) => row.querySelectorAll('button').length),
          lines: rows.map(lines),
          fits: [...rows.flatMap((row) => [...row.children]), choice].every(inside),
          sideways: [panel, ...panel.querySelectorAll('*')].filter(
            (element) =>
              element.scrollWidth > element.clientWidth + 1 &&
              ['auto', 'scroll'].includes(getComputedStyle(element).overflowX),
          ).length,
        };
      },
      [texts.settings.alignStart, texts.settings.rotate, texts.settings.lock],
      texts.settings.seeThrough,
    );
    expect(sizes).toEqual({ buttons: [6, 6, 5], lines: [1, 1, 1], fits: true, sideways: 0 });
    expect(await app.value(field(texts.settings.line))).not.toBe('');
  });
});
