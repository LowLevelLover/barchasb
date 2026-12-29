// Italic, underline, line spacing, line breaks and the background of a text.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { afterAll, afterEach, beforeAll, describe, expect, test } from 'vitest';
import { useTexts } from '../../src/lib/texts';
import { App, Key, sleep, waitFor } from './driver';
import { add, button, field, icon, newLabel, object, picture, saveAs, setNumber, texts } from './ui';

const FIELDS = ['italic', 'underline', 'line_spacing', 'wrap', 'background'];
// Read from `texts` each time: a test switches the language.
const choice = (label: string, name: string) =>
  `//div[span[normalize-space()="${label}"]]//button[normalize-space()="${name}"]`;

let app: App;

const undo = () => app.click(icon(texts.topBar.undo));
const redo = () => app.click(icon(texts.topBar.redo));
const shown = () =>
  app.run(
    (css: string) => document.querySelector<HTMLCanvasElement>(css)!.toDataURL(),
    picture(object('text')),
  );
const becomes = (wanted: string, what: string) =>
  waitFor(async () => (await shown()) === wanted, what);
/** Waits for a picture that is not `before`, and gives it. */
async function changedFrom(before: string, what: string) {
  await waitFor(async () => (await shown()) !== before, `another picture after ${what}`);
  await sleep(300);
  return shown();
}

async function saved() {
  const path = join(app.folder, `look-${Math.random().toString(36).slice(2)}.json`);
  await saveAs(app, path);
  return { path, objects: JSON.parse(readFileSync(path, 'utf8')).objects as any[] };
}
const savedText = async () => (await saved()).objects[0];

const pressed = (name: string) =>
  app.run(
    (css: string) => document.querySelector(css)?.getAttribute('aria-pressed'),
    icon(name),
  );
/** The word on the chosen button of a choice with this title. */
const chosen = (label: string) =>
  app.run((title: string) => {
    const span = [...document.querySelectorAll('aside div > span')].find(
      (found) => found.textContent?.trim() === title,
    );
    return span?.parentElement?.querySelector('[data-state="on"]')?.textContent?.trim();
  }, label);

/** A new text of two lines in a narrow box, so that every setting shows. */
async function narrowText() {
  await newLabel(app);
  await add(app, 'text');
  await waitFor(() => app.run(() => document.activeElement?.tagName === 'TEXTAREA'), 'focus');
  await app.type('textarea', 'one two three');
  await app.press(Key.Enter);
  await app.type('textarea', 'آزمایش');
  expect(await app.value('textarea')).toBe('one two three\nآزمایش');
  await app.press(Key.Tab);
  await setNumber(app, texts.settings.width, '30');
  await setNumber(app, texts.settings.height, '45');
  await setNumber(app, texts.settings.size, '20');
  await sleep(500);
}

/**
 * One choice by mouse: it changes the picture, is saved, and one undo takes it
 * back. Gives the new picture.
 */
async function step(key: string, action: () => Promise<unknown>, value: unknown) {
  const was = (await savedText())[key];
  const before = await shown();
  await action();
  const after = await changedFrom(before, `${key} = ${value}`);
  expect((await savedText())[key], key).toEqual(value);
  await undo();
  await becomes(before, `the picture before ${key} = ${value}`);
  expect((await savedText())[key], `${key} after undo`).toEqual(was);
  await redo();
  await becomes(after, `the picture after redo of ${key} = ${value}`);
  expect((await savedText())[key], `${key} after redo`).toEqual(value);
  return after;
}

describe('the settings of a text', () => {
  beforeAll(async () => {
    app = await App.start();
  });
  afterAll(() => app?.close());

  test('a new text has none of the five settings in its file', async () => {
    await narrowText();
    const text = await savedText();
    for (const name of FIELDS) expect(text).not.toHaveProperty(name);
    const { settings } = texts;
    expect(await pressed(settings.italic)).toBe('false');
    expect(await pressed(settings.underline)).toBe('false');
    expect(await app.value(field(settings.lineSpacing))).toBe('1');
    expect(await chosen(settings.wrap)).toBe(settings.wrapWords);
    expect(await chosen(settings.background)).toBe(settings.backgroundNone);
  });

  test.each(['italic', 'underline'] as const)('the button %s', async (name) => {
    await narrowText();
    const label = texts.settings[name];
    const plain = await shown();
    await step(name, () => app.click(icon(label)), true);
    expect(await pressed(label)).toBe('true');
    await app.click(icon(label));
    await becomes(plain, `the picture without ${name}`);
    expect(await pressed(label)).toBe('false');
    expect(await savedText()).not.toHaveProperty(name);
  });

  test('line breaks', async () => {
    await narrowText();
    const { settings } = texts;
    const words = await shown();
    const press = (name: string) => () => app.click(choice(settings.wrap, name));
    const letters = await step('wrap', press(settings.wrapLetters), 'letters');
    const none = await step('wrap', press(settings.wrapNone), 'none');
    expect(new Set([words, letters, none]).size).toBe(3);
    expect(await chosen(settings.wrap)).toBe(settings.wrapNone);
    await press(settings.wrapWords)();
    await becomes(words, 'the picture with breaks at words');
    expect(await savedText()).not.toHaveProperty('wrap');
  });

  test('background', async () => {
    await narrowText();
    const { settings } = texts;
    const bare = await shown();
    const press = (name: string) => () => app.click(choice(settings.background, name));
    const black = await step('background', press(settings.black), 'black');
    const white = await step('background', press(settings.white), 'white');
    expect(new Set([bare, black, white]).size).toBe(3);
    expect(await chosen(settings.background)).toBe(settings.white);
    await press(settings.backgroundNone)();
    await becomes(bare, 'the picture without a background');
    expect(await savedText()).not.toHaveProperty('background');
  });

  test('line spacing, also out of its range and no number', async () => {
    await narrowText();
    const { lineSpacing } = texts.settings;
    const usual = await shown();
    const type = (value: string) => () => setNumber(app, lineSpacing, value);
    const inField = () => app.value(field(lineSpacing));

    await step('line_spacing', type('1.5'), 1.5);
    await step('line_spacing', type('0.1'), 0.5);
    expect(await inField()).toBe('0.5');
    await step('line_spacing', type('9'), 3);
    expect(await inField()).toBe('3');

    const wide = await shown();
    await type('abc')();
    await sleep(500);
    expect(await inField()).toBe('3');
    expect(await shown()).toBe(wide);
    // It was no step: one undo takes back the 9.
    await undo();
    await waitFor(async () => (await inField()) === '0.5', 'the spacing before 3');
    await redo();

    await type('1')();
    await becomes(usual, 'the usual spacing');
    expect(await savedText()).not.toHaveProperty('line_spacing');
  });

  test('a button right after typing is its own step', async () => {
    await newLabel(app);
    await add(app, 'text');
    await waitFor(() => app.run(() => document.activeElement?.tagName === 'TEXTAREA'), 'focus');
    await app.type('textarea', 'typed');
    await app.click(icon(texts.settings.italic));
    await undo();
    expect(await pressed(texts.settings.italic)).toBe('false');
    expect(await app.value('textarea')).toBe('typed');
    await undo();
    expect(await app.value('textarea')).toBe(texts.newText);
  });

  test('copy and paste, and save and open, keep all five settings', async () => {
    await narrowText();
    const { settings } = texts;
    await app.click(icon(settings.italic));
    await app.click(icon(settings.underline));
    await setNumber(app, settings.lineSpacing, '1.5');
    await app.click(choice(settings.wrap, settings.wrapLetters));
    await app.click(choice(settings.background, settings.black));
    const look = {
      italic: true,
      underline: true,
      line_spacing: 1.5,
      wrap: 'letters',
      background: 'black',
    };

    await app.run(() => (document.activeElement as HTMLElement | null)?.blur());
    await app.press(Key.Ctrl, 'c');
    await sleep(300);
    await app.press(Key.Ctrl, 'v');
    await waitFor(async () => (await app.count('[data-label] [data-object]')) === 2, 'the copy');
    const { path, objects } = await saved();
    expect(objects).toHaveLength(2);
    for (const one of objects) expect(one).toMatchObject(look);

    await newLabel(app);
    await app.answerDialog('open', path);
    await app.click(icon(texts.topBar.open));
    await waitFor(async () => (await app.count('[data-label] [data-object]')) === 2, 'the file');
    await app.clickAt(await app.center('[data-label] [data-object="text"]'));
    await waitFor(async () => (await pressed(settings.italic)) === 'true', 'italic pressed');
    expect(await pressed(settings.underline)).toBe('true');
    expect(await app.value(field(settings.lineSpacing))).toBe('1.5');
    expect(await chosen(settings.wrap)).toBe(settings.wrapLetters);
    expect(await chosen(settings.background)).toBe(settings.black);
    expect((await saved()).objects).toEqual(objects);
  });

  const { font, fontMissing } = texts.settings;
  const shownFont = () => app.value(`input${icon(font)}`);
  const choose = async (name: string) => {
    await app.click(icon(font));
    await app.type(`input${icon(font)}`, name);
    await app.click(`[role="option"][data-value="${name}"]`);
    await waitFor(async () => (await shownFont()) === name, `the font ${name}`);
  };

  test('a new text has the font last chosen for a text, also after a restart', async () => {
    await newLabel(app);
    await add(app, 'text');
    expect(await shownFont()).toBe('Dastkhat');
    await choose('Dastkhat Bar');
    await add(app, 'text');
    expect(await shownFont()).toBe('Dastkhat Bar');
    expect((await saved()).objects.map((one) => one.font)).toEqual(['Dastkhat Bar', 'Dastkhat Bar']);

    // The font of the value of a barcode is another thing.
    await add(app, 'code128');
    await choose('Dastkhat Bar');
    await choose('Dastkhat');
    await newLabel(app);
    await add(app, 'text');
    expect(await shownFont()).toBe('Dastkhat Bar');

    // The window writes what it remembers a moment later.
    await sleep(2000);
    const { folder } = app;
    await app.close({ keep: true });
    app = await App.start({ folder });
    await add(app, 'text');
    expect(await shownFont()).toBe('Dastkhat Bar');
  });

  test('a new text has Dastkhat and says so once if the last font is not installed', async () => {
    const uninstall = () => app.run(() => localStorage.setItem('last-font', 'Gone Font'));
    const note = fontMissing('Gone Font', 'Dastkhat');
    const notes = () => app.count('aside [role="status"]');
    await newLabel(app);
    await uninstall();
    await add(app, 'text');
    await app.see(note);
    expect(await shownFont()).toBe('Dastkhat');
    // It can be typed in at once, and only the font it really has is saved.
    expect(await app.run(() => document.activeElement?.tagName)).toBe('TEXTAREA');
    expect((await savedText()).font).toBe('Dastkhat');

    await add(app, 'text');
    expect([await shownFont(), await notes()]).toEqual(['Dastkhat', 0]);

    // Choosing a font answers the note.
    await uninstall();
    await add(app, 'text');
    await app.see(note);
    await choose('Dastkhat Bar');
    expect(await notes()).toBe(0);
    await add(app, 'text');
    expect([await shownFont(), await notes()]).toEqual(['Dastkhat Bar', 0]);
  });
});

/** What is wider than the settings panel or than its own room. */
const tooWide = () =>
  app.run(() => {
    const panel = document.querySelector('aside')!;
    const style = getComputedStyle(panel);
    const box = panel.getBoundingClientRect();
    const left = box.left + parseFloat(style.paddingLeft) - 1;
    const right = box.left + panel.clientLeft + panel.clientWidth - parseFloat(style.paddingRight) + 1;
    const found = [...panel.querySelectorAll<HTMLElement>('button, input, textarea, span, label')]
      .filter((element) => element.getClientRects().length > 0)
      .filter((element) => {
        const own = element.getBoundingClientRect();
        // Only words can be cut: a switch has no text, and its hit area is bigger.
        const cut =
          element.matches('button, span') &&
          element.textContent!.trim() !== '' &&
          element.clientWidth > 0 &&
          element.scrollWidth > element.clientWidth + 1;
        return own.width > 0 && (own.left < left || own.right > right || cut);
      })
      .map((element) => element.outerHTML.slice(0, 120));
    if (panel.scrollWidth > panel.clientWidth) found.push('the panel scrolls sideways');
    return found;
  });

describe('the look of the settings', () => {
  afterEach(() => useTexts('en'));

  test.each(['light', 'dark', 'persian'])(
    'nothing is wider than the panel, %s',
    async (look) => {
      app = await App.start({ dark: look === 'dark' });
      try {
        if (look === 'persian') {
          await app.click(button(texts.otherLanguage));
          useTexts('fa');
        }
        const { settings } = texts;
        await add(app, 'text');
        await app.fill('textarea', 'زعفران قائنات Saffron');
        await app.press(Key.Tab);
        await setNumber(app, settings.width, '70');
        await setNumber(app, settings.height, '30');
        await sleep(500);
        expect(await tooWide()).toEqual([]);

        // Size and line spacing stand side by side.
        const size = await app.run(
          (names: string[]) =>
            names.map((name) => {
              const span = [...document.querySelectorAll('aside label > span')].find(
                (found) => found.textContent?.trim() === name,
              )!;
              return Math.round(span.getBoundingClientRect().y);
            }),
          [settings.size, settings.lineSpacing],
        );
        expect(size[0]).toBe(size[1]);

        await app.click(icon(settings.italic));
        await app.click(icon(settings.underline));
        await app.click(choice(settings.wrap, settings.wrapNone));
        await app.click(choice(settings.background, settings.black));
        await sleep(500);
        expect(await tooWide()).toEqual([]);
      } finally {
        await app.close();
      }
    },
  );
});
