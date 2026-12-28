// Copy, cut and paste of objects. The app runs in a hidden screen of its own, so
// this is never the clipboard of the user.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { afterAll, afterEach, beforeAll, beforeEach, describe, expect, test } from 'vitest';
import { useTexts } from '../../src/lib/texts';
import { App, Key, sleep, waitFor } from './driver';
import {
  add,
  button,
  DIALOG,
  dialogGone,
  field,
  icon,
  newLabel,
  object,
  saveAs,
  setNumber,
  texts,
} from './ui';

const { settings, topBar } = texts;

let app: App;
beforeAll(async () => {
  app = await App.start();
});
afterAll(() => app?.close());
beforeEach(async () => {
  // A test that failed may have left a message.
  if (await app.count(DIALOG)) await app.press(Key.Escape);
  await newLabel(app);
});

const copyText = (text: string) => app.invoke('plugin:clipboard-manager|write_text', { text });
const clipboard = () => app.invoke<string>('plugin:clipboard-manager|read_text');
const ours = (...objects: object[]) => JSON.stringify({ barchasb: 1, objects });

const count = () => app.count('[data-label] [data-object]');
const selected = () => app.count('[data-label] [aria-pressed="true"]');
// Read from `texts` each time: a test may switch the language.
const unsaved = () => app.count(`[title="${texts.topBar.unsaved}"]`);
const has = (wanted: number) =>
  waitFor(async () => (await count()) === wanted, `${wanted} objects`);

/** Takes the cursor out of any field; the selection stays. */
const blur = () => app.run(() => (document.activeElement as HTMLElement | null)?.blur());

const keys = async (...pressed: string[]) => {
  await blur();
  await app.press(Key.Ctrl, ...pressed);
};

/** The objects of the label as they are saved. */
async function saved(): Promise<any[]> {
  const path = join(app.folder, `clip-${Math.random().toString(36).slice(2)}.json`);
  await saveAs(app, path);
  return JSON.parse(readFileSync(path, 'utf8')).objects;
}

async function place(type: 'rectangle' | 'qr' | 'text', x: number, y: number) {
  await add(app, type);
  await setNumber(app, settings.x, `${x}`);
  await setNumber(app, settings.y, `${y}`);
  await blur();
}

/** A rectangle at 10, 10 and a QR code at 60, 30, both of their own size. */
async function two() {
  await place('rectangle', 10, 10);
  await place('qr', 60, 30);
}

const places = (objects: any[]) => objects.map(({ type, x_mm, y_mm }) => [type, x_mm, y_mm]);

// This must be the first test: nothing has been on the clipboard yet.
test('an empty clipboard and texts of other programs are left alone', async () => {
  const reads = await app.countCalls(encodeURIComponent('plugin:clipboard-manager|read_text'));
  const unchanged = async (what: string) => {
    const before = await reads();
    await keys('v');
    await waitFor(async () => (await reads()) > before, 'the clipboard to be read');
    await sleep(300);
    expect([await count(), await app.count(DIALOG), await unsaved()], what).toEqual([0, 0, 0]);
  };
  await unchanged('nothing was ever copied');
  for (const text of [
    '',
    'hello',
    '[1]',
    '{"objects":[]}',
    '{"barchasb":2,"objects":[]}',
    ours(),
  ]) {
    await copyText(text);
    await unchanged(JSON.stringify(text));
  }
  expect(
    await app.run(
      (css: string) => document.querySelector<HTMLButtonElement>(css)!.disabled,
      icon(topBar.undo),
    ),
    'no undo step',
  ).toBe(true);
});

describe('copy and paste', () => {
  test('into a new label at the same place, then 2 mm further, one step each', async () => {
    await two();
    const originals = await saved();
    await keys('a');
    await keys('c');
    await waitFor(async () => (await clipboard()).startsWith('{'), 'the copy');
    // The text also works in another window: our mark and the objects, without ids.
    const copy = JSON.parse(await clipboard());
    expect(Object.keys(copy).sort()).toEqual(['barchasb', 'objects']);
    expect(copy.barchasb).toBe(1);
    expect(places(copy.objects)).toEqual(places(originals));
    expect(copy.objects.some((one: object) => 'id' in one)).toBe(false);

    await newLabel(app);
    await keys('v');
    await has(2);
    expect(await selected()).toBe(2);
    expect(await saved()).toEqual(originals);
    await keys('v');
    await has(4);
    expect(await selected()).toBe(2);
    expect(places((await saved()).slice(2))).toEqual([
      ['rectangle', 12, 12],
      ['qr', 62, 32],
    ]);
    await keys('z');
    await has(2);
    expect(await saved()).toEqual(originals);
    await keys('z');
    await has(0);
  });

  test('a paste right after a copy or a cut gets those objects', async () => {
    await two();
    const select = async (type: 'rectangle' | 'qr') =>
      app.clickAt(await app.center(`[data-object="${type}"]`));
    await select('qr');
    await keys('c');
    await waitFor(async () => (await clipboard()).includes('"qr"'), 'the copy');
    let expected = 2;
    for (let i = 0; i < 6; i++) {
      const type = i % 2 ? 'qr' : 'rectangle';
      await select(type);
      // One after the other, without a wait in between.
      await keys('c', 'v');
      await has(++expected);
      await sleep(100);
      expect((await saved()).at(-1).type, `copy ${i}`).toBe(type);
    }
    for (const type of ['rectangle', 'qr'] as const) {
      await select(type);
      await keys('x', 'v');
      await sleep(300);
      expect(await count(), `cut and paste a ${type}`).toBe(expected);
      expect((await saved()).at(-1).type).toBe(type);
    }
  });

  test('paste pressed many times quickly gives one copy for each press', async () => {
    await place('rectangle', 10, 10);
    await keys('a');
    await keys('c');
    await waitFor(async () => (await clipboard()).startsWith('{'), 'the copy');
    await app.run(() => {
      for (let i = 0; i < 4; i++) {
        const init = { key: 'v', code: 'KeyV', ctrlKey: true, bubbles: true, cancelable: true };
        document.body.dispatchEvent(new KeyboardEvent('keydown', init));
      }
    });
    await has(5);
    await sleep(300);
    expect((await saved()).map(({ x_mm }) => x_mm)).toEqual([10, 12, 14, 16, 18]);
    await keys('z');
    await has(4);
  });

  test('a text of another window gets the defaults and fits a smaller label', async () => {
    await setNumber(app, settings.width, '50');
    await copyText(
      ours({
        type: 'text',
        x_mm: 5,
        y_mm: 5,
        width_mm: 90,
        height_mm: 10,
        text: '{price}',
        size_pt: 12,
      }),
    );
    await keys('v');
    await has(1);
    const [pasted] = await saved();
    expect(pasted).toMatchObject({ x_mm: 0, y_mm: 5, width_mm: 50, weight: 400, text: '{price}' });
  });

  test('copy and cut without a selection leave the clipboard and the label alone', async () => {
    await place('rectangle', 10, 10);
    await app.press(Key.Escape);
    await copyText('mine');
    await keys('c');
    await keys('x');
    await sleep(300);
    expect(await clipboard()).toBe('mine');
    expect(await count()).toBe(1);
    // Neither was a step: undo takes back the last thing that was done, the y.
    await keys('z');
    const [rectangle] = await saved();
    expect(rectangle.x_mm).toBe(10);
    expect(rectangle.y_mm).not.toBe(10);
  });
});

describe('groups', () => {
  const groups = async () => (await saved()).map(({ group }) => group);

  test('a pasted group is a new group; cut and paste keeps it', async () => {
    await two();
    await keys('a');
    await keys('g');
    await keys('c');
    await keys('v');
    await has(4);
    const [a, b, c, d] = await groups();
    expect([b, d]).toEqual([a, c]);
    expect(a).not.toBe(c);
    expect(c).toBeDefined();
    expect(await selected()).toBe(2);

    // The pasted group is cut and pasted: a group again, and not the first one.
    await keys('x');
    await has(2);
    await keys('v');
    await has(4);
    const after = await groups();
    expect(after[3]).toBe(after[2]);
    expect(after[2]).toBeDefined();
    expect(after[2]).not.toBe(after[0]);

    await keys('a');
    await keys('x');
    await has(0);
    await keys('v');
    await has(4);
    const all = await groups();
    expect([all[1], all[3]]).toEqual([all[0], all[2]]);
    expect(all[0]).not.toBe(all[2]);
  });

  test('cut and undo brings the objects back', async () => {
    await two();
    await keys('a');
    await keys('g');
    const before = await saved();
    await keys('x');
    await has(0);
    expect(await selected()).toBe(0);
    await keys('z');
    await has(2);
    expect(await saved()).toEqual(before);
    // What was cut is still on the clipboard.
    await keys('v');
    await has(4);
  });
});

describe('a copy that is wrong', () => {
  afterEach(async () => {
    if (await app.count(DIALOG)) await app.press(Key.Escape);
    if (texts.direction === 'rtl') {
      await app.click(button(texts.otherLanguage));
      useTexts('en');
    }
  });

  const good = {
    type: 'rectangle',
    x_mm: 1,
    y_mm: 1,
    width_mm: 10,
    height_mm: 10,
    line_mm: 1,
    filled: false,
    corner_mm: 0,
  };
  const { x_mm, y_mm, width_mm, height_mm } = good;
  const wrongSize = { type: 'text', x_mm, y_mm, width_mm, height_mm, text: 'a', size_pt: 0 };

  test.each([
    ['en', ours({ type: 'text' }), 'The copied objects are not valid'],
    ['en', ours(good, { ...good, colour: 'red' }), 'The copied objects are not valid'],
    ['en', ours(good, wrongSize), 'must have a size_pt above 0.'],
    ['fa', ours({ type: 'text' }), 'چیزهای کپی‌شده درست نیست'],
    ['fa', ours(good, wrongSize), 'باید اندازهٔ بیشتر از ۰ داشته باشد.'],
  ] as const)('gives a message and changes nothing, %s: %s', async (language, copy, message) => {
    if (language === 'fa') {
      await app.click(button(texts.otherLanguage));
      useTexts('fa');
    }
    await copyText(copy);
    await keys('v');
    await app.see(message);
    expect([await count(), await unsaved()]).toEqual([0, 0]);
    await app.press(Key.Escape);
    await dialogGone(app);
    // And the next paste works.
    await copyText(ours(good));
    await keys('v');
    await has(1);
  });
});

test('in a text field the keys work on the letters', async () => {
  await add(app, 'text');
  await app.fill('textarea', 'abc');
  await app.press(Key.Ctrl, 'a');
  await app.press(Key.Ctrl, 'c');
  await waitFor(async () => (await clipboard()) === 'abc', 'the letters on the clipboard');
  await app.press(Key.Right);
  await app.press(Key.Ctrl, 'v');
  await waitFor(async () => (await app.value('textarea')) === 'abcabc', 'the letters twice');
  await app.press(Key.Ctrl, 'a');
  await app.press(Key.Ctrl, 'x');
  await waitFor(async () => (await app.value('textarea')) === '', 'no letters');
  expect(await clipboard()).toBe('abcabc');
  // Also objects on the clipboard are letters here.
  const copy = ours({ type: 'qr', x_mm: 1, y_mm: 1, width_mm: 10, height_mm: 10, data: 'a' });
  await copyText(copy);
  await app.press(Key.Ctrl, 'v');
  await waitFor(async () => (await app.value('textarea')) === copy, 'the text of the copy');
  await sleep(300);
  expect(await count()).toBe(1);
  expect(await app.count(object('qr'))).toBe(0);
});

test('the keys work with a Persian keyboard, and Ctrl++ still zooms on a German one', async () => {
  await two();
  /** A key as the window gets it: the letter of the layout, and where it is. */
  const press = (key: string, code: string) =>
    app.run(
      (key: string, code: string) => {
        (document.activeElement as HTMLElement | null)?.blur();
        const init = { key, code, ctrlKey: true, bubbles: true, cancelable: true };
        return !document.body.dispatchEvent(new KeyboardEvent('keydown', init));
      },
      key,
      code,
    );
  const types = async () => (await saved()).map(({ type }) => type);
  await app.clickAt(await app.center(object('rectangle')));
  await copyText('');

  expect(await press('ز', 'KeyC')).toBe(true);
  await waitFor(async () => (await clipboard()).includes('"rectangle"'), 'the copy');
  await press('ر', 'KeyV');
  await has(3);
  await press('ط', 'KeyX');
  await has(2);
  await press('ر', 'KeyV');
  await has(3);
  await press('ج', 'BracketLeft');
  expect(await types()).toEqual(['rectangle', 'rectangle', 'qr']);
  await press('چ', 'BracketRight');
  expect(await types()).toEqual(['rectangle', 'qr', 'rectangle']);
  // On an English keyboard the same keys are the brackets.
  await press('[', 'BracketLeft');
  expect(await types()).toEqual(['rectangle', 'rectangle', 'qr']);
  await press(']', 'BracketRight');
  expect(await types()).toEqual(['rectangle', 'qr', 'rectangle']);

  const width = () =>
    app.run(() => parseFloat(document.querySelector<HTMLElement>('[data-label]')!.style.width));
  await app.clickAt(await app.center(object('qr')));
  const before = await width();
  // On a German keyboard, + is where an English one has the bracket.
  await press('+', 'BracketRight');
  await waitFor(async () => (await width()) > before * 1.2, 'the zoom');
  expect(await types()).toEqual(['rectangle', 'qr', 'rectangle']);
  await app.press(Key.Ctrl, '0');
});
