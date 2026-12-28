// The window for a new label: sizes, own sizes and designs, and saving them.
//
// Every test has an app of its own, so no size and no design is left over.
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { afterEach, beforeEach, expect, test } from 'vitest';
import { useTexts } from '../../src/lib/texts';
import { App, Key, ROOT, sleep, waitFor } from './driver';
import { writeSample } from './list';
import { add, button, DIALOG, dialogGone, EMPTY, icon, menuItem, newWindow, number } from './ui';
import { object, saveAs, saveMenu, setNumber, takeEmpty, texts } from './ui';

const PICTURE = join(ROOT, 'app/icons/32x32.png');
const KINDS = ['price-tag', 'shelf-label', 'food', 'address', 'asset-tag', 'box-label'] as const;
const PERSIAN = /[آ-ی]/;

let app: App;
beforeEach(async () => {
  app = await App.start();
});
afterEach(async () => {
  useTexts('en');
  await app.close();
});

const file = (name: string) => join(app.folder, name);
const designs = () => join(app.folder, 'data/barchasb/designs');
const designFile = (name: string) => join(designs(), `${name}.barchasb`);
const objects = () => app.count('[data-object]');
const marked = async () => (await app.count(`[title="${texts.topBar.unsaved}"]`)) === 1;

/** Something inside the window that is open, found by XPath. */
const inDialog = (path: string) => `//*[@role="dialog"]${path}`;
/** A card of a design or of an own size, by its name. */
const card = (name: string) => inDialog(`//button[.//*[normalize-space()="${name}"]]`);
/** A button of the list of sizes, which shows only the size. */
const sizeButton = (width: number, height: number) =>
  inDialog(`//button[normalize-space()="${texts.newLabel.size(width, height)}"]`);
const dialogField = (name: string) => inDialog(`//label[span[normalize-space()="${name}"]]//input`);
const NAME = `${DIALOG} input`;

/** How many elements an XPath finds. */
const found = (path: string) =>
  app.run(
    (xpath: string) =>
      document.evaluate(`count(${xpath})`, document, null, XPathResult.NUMBER_TYPE).numberValue,
    path,
  );

/** Presses **New**, gives unsaved changes up, and waits for the window. */
async function openNew() {
  await app.click(icon(texts.topBar.new));
  await waitFor(() => app.count(DIALOG), 'a dialog');
  if (!(await app.count(EMPTY))) await app.click(button(texts.unsaved.discard));
  await newWindow(app);
}

/** The size of the label, from its settings. Nothing must be selected. */
const labelSize = async () => {
  const { width, height, gap } = texts.settings;
  return [await number(app, width), await number(app, height), await number(app, gap)];
};

let copies = 0;
/** The label as it would be saved now. */
async function labelNow(): Promise<any> {
  const path = file(`now-${++copies}.json`);
  await saveAs(app, path);
  await waitFor(() => existsSync(path), 'the file');
  return JSON.parse(readFileSync(path, 'utf8'));
}

/** Types a name into the window that asks for one, and presses its button. */
async function giveName(name: string, press = texts.naming.save) {
  await app.fill(NAME, name);
  await app.click(inDialog(`//button[normalize-space()="${press}"]`));
}

async function saveDesign(name: string, press = texts.naming.save) {
  await saveMenu(app, texts.topBar.saveAsDesign);
  await giveName(name, press);
  await dialogGone(app);
  await waitFor(() => existsSync(designFile(name)), `the design ${name}`);
}

async function saveSize(name: string, press = texts.naming.save) {
  await app.click(button(texts.settings.saveSize));
  await giveName(name, press);
  await dialogGone(app);
}

/** Waits until the card shows a picture that could be read. */
const pictureOf = (name: string) =>
  waitFor(
    () =>
      app.run((xpath: string) => {
        const result = document.evaluate(xpath, document, null, XPathResult.FIRST_ORDERED_NODE_TYPE);
        const picture = (result.singleNodeValue as Element | null)?.querySelector('img');
        return picture ? picture.naturalWidth : 0;
      }, card(name)),
    `the picture of ${name}`,
  );

async function openDesign(name: string) {
  await app.click(card(name));
  await dialogGone(app);
}

async function openFile(path: string) {
  await app.answerDialog('open', path);
  await app.click(icon(texts.topBar.open));
}

test('C6: Ctrl+N, Enter gives an empty label in the last used size', async () => {
  const askNew = async () => {
    await app.press(Key.Ctrl, 'n');
    await newWindow(app);
  };
  const made = async (width: number, height: number, gap: number) => {
    await dialogGone(app);
    expect(await labelSize()).toEqual([width, height, gap]);
    expect([await objects(), await marked()]).toEqual([0, false]);
    await app.see(texts.topBar.untitled);
  };

  await askNew();
  await app.press(Key.Enter);
  await made(100, 60, 2);

  await askNew();
  // The width has the focus, with its text selected.
  for (const key of ['5', '0', Key.Tab, '3', '0', Key.Tab, '3', Key.Enter]) await app.press(key);
  await made(50, 30, 3);

  await askNew();
  await app.press(Key.Enter);
  await made(50, 30, 3);
  const label = await labelNow();
  expect([label.width_mm, label.height_mm, label.gap_mm, label.rotation]).toEqual([50, 30, 3, undefined]);
});

test('C7: a common size fills the fields, and a typed one is corrected', async () => {
  const { width, height } = texts.settings;
  await openNew();
  await app.click(sizeButton(76, 50));
  expect(await app.value(dialogField(width))).toBe('76');
  expect(await app.value(dialogField(height))).toBe('50');
  await takeEmpty(app);
  expect(await labelSize()).toEqual([76, 50, 2]);

  await openNew();
  expect(await app.value(dialogField(width))).toBe('76');
  await app.fill(dialogField(width), '500');
  await app.press(Key.Tab);
  await waitFor(async () => (await app.value(dialogField(width))) === '108', 'the widest label');
  await app.fill(dialogField(width), 'abc');
  await app.press(Key.Tab);
  await waitFor(async () => (await app.value(dialogField(width))) === '108', 'the old number');
  await app.fill(dialogField(width), '');
  await app.press(Key.Tab);
  expect(await app.value(dialogField(width))).toBe('108');
  await takeEmpty(app);
  expect(await labelSize()).toEqual([108, 50, 2]);
});

test('C7: Enter after a typed number takes it, corrected', async () => {
  await openNew();
  await app.fill(dialogField(texts.settings.width), '500');
  await app.press(Key.Enter);
  await dialogGone(app);
  expect(await labelSize()).toEqual([108, 60, 2]);
});

test('C7: Enter after a click on a size makes the label in that size', async () => {
  await openNew();
  await app.click(sizeButton(76, 50));
  await app.press(Key.Enter);
  await dialogGone(app);
  expect(await labelSize()).toEqual([76, 50, 2]);
});

test('C8: an own size is there after a restart, turned as it was, until it is deleted', async () => {
  const name = 'رول مغازه';
  const { width, height, saveSize: saveThisSize, turnLabel } = texts.settings;
  await setNumber(app, width, '101');
  await setNumber(app, height, '63.5');
  await app.click(button(turnLabel));
  const turned = await labelNow();
  expect([turned.width_mm, turned.height_mm]).toEqual([63.5, 101]);
  expect(turned.rotation).toBeGreaterThan(0);
  await app.click(button(saveThisSize));
  await giveName(name);
  await dialogGone(app);

  // The window writes what it remembers a moment later.
  await sleep(2000);
  const { folder } = app;
  await app.close({ keep: true });
  app = await App.start({ folder });
  expect(await labelSize()).toEqual([100, 60, 2]);

  await openNew();
  await app.see(texts.newLabel.ownSizes);
  await app.click(card(name));
  await takeEmpty(app);
  const again = await labelNow();
  expect([again.width_mm, again.height_mm, again.gap_mm, again.rotation]).toEqual([
    63.5,
    101,
    2,
    turned.rotation,
  ]);

  await openNew();
  await app.click(card(name));
  await app.fill(dialogField(height), '90');
  await app.press(Key.Enter);
  await dialogGone(app);
  const other = await labelNow();
  expect([other.width_mm, other.height_mm, other.rotation]).toEqual([63.5, 90, undefined]);

  await openNew();
  await app.click(icon(texts.newLabel.deleteSize(name)));
  await waitFor(async () => (await found(card(name))) === 0, 'the size to go');
  // It is deleted at once, without a question.
  expect(await app.count(DIALOG)).toBe(1);
  await app.press(Key.Escape);
  await dialogGone(app);
  await openNew();
  expect(await found(card(name))).toBe(0);
  expect(await app.text()).not.toContain(texts.newLabel.ownSizes);
});

test('C9: a second size with the same name replaces the first', async () => {
  await saveSize('shop');
  await setNumber(app, texts.settings.width, '80');
  await app.click(button(texts.settings.saveSize));
  expect(await app.text()).not.toContain(texts.naming.taken);
  const save = inDialog(`//button[normalize-space()="${texts.naming.save}"]`);
  // Without a name there is nothing to save.
  expect(await found(`${save}[not(@disabled)]`)).toBe(0);
  await app.fill(NAME, '   ');
  expect(await found(`${save}[not(@disabled)]`)).toBe(0);
  await app.fill(NAME, 'shop');
  await app.see(texts.naming.taken);
  await app.click(inDialog(`//button[normalize-space()="${texts.naming.replace}"]`));
  await dialogGone(app);

  await openNew();
  expect(await found(card('shop'))).toBe(1);
  await app.click(card('shop'));
  expect(await app.value(dialogField(texts.settings.width))).toBe('80');
  expect(await app.count(icon(texts.newLabel.deleteSize('shop')))).toBe(1);
});

test('C10: a ready-made design opens as a new label', async () => {
  const design = JSON.parse(readFileSync(join(ROOT, 'designs/price-tag.en.json'), 'utf8'));
  await openNew();
  await pictureOf(texts.newLabel.designs['price-tag']);
  await openDesign(texts.newLabel.designs['price-tag']);
  await waitFor(async () => (await objects()) === design.objects.length, 'the objects');
  expect(await labelSize()).toEqual([50, 30, 2]);
  await app.see(texts.topBar.untitled);
  expect(await marked()).toBe(false);

  await app.answerDialog('save', null);
  await app.press(Key.Ctrl, 's');
  await waitFor(async () => (await app.dialogsAsked()).length === 1, 'the question for a name');
  const [asked] = await app.dialogsAsked();
  expect(asked.name).toBe('plugin:dialog|save');
  expect(asked.args.options.defaultPath).toBe(texts.files.newName);
});

test('C11: a saved design opens with the same objects, and stays as it is', async () => {
  await add(app, 'qr');
  await saveAs(app, file('mine.json'));
  await add(app, 'line');
  await saveDesign('mine');
  // The label keeps its file name and its mark.
  await app.see('mine.json');
  expect(await marked()).toBe(true);
  const before = readFileSync(designFile('mine'));

  await openNew();
  await pictureOf('mine');
  await openDesign('mine');
  await waitFor(async () => (await objects()) === 2, 'the two objects');
  expect([await marked(), await app.count(object('qr')), await app.count(object('line'))]).toEqual([
    false, 1, 1,
  ]);
  await app.see(texts.topBar.untitled);
  await add(app, 'rectangle');
  await saveAs(app, file('changed.json'));
  expect(readFileSync(designFile('mine'))).toEqual(before);
});

test('C11: a design keeps its picture and its list', async () => {
  const paths = writeSample(app);
  await openFile(paths.label);
  await waitFor(async () => (await objects()) === 7, 'the label');
  await app.answerDialog('open', PICTURE);
  await add(app, 'image');
  // The label has a list, so the button asks first where the picture comes from.
  await waitFor(() => app.click(menuItem(texts.settings.onePicture)).then(() => true), 'the menu');
  await waitFor(async () => (await objects()) === 8, 'the picture');
  await saveDesign('full');

  await openNew();
  await pictureOf('full');
  await openDesign('full');
  await waitFor(async () => (await objects()) === 8, 'the objects of the design');
  await app.click(`button[title="${texts.topBar.listHint}"]`);
  await waitFor(async () => (await app.count('[data-list] [data-row]')) === 3, 'the rows');
  const label = await labelNow();
  expect(label.objects.find((o: any) => o.type === 'image').data).toBe(
    readFileSync(PICTURE).toString('base64'),
  );
  // The label is saved above its list, so the file has the path from there.
  expect(label.list.file).toMatch(/products\.csv$/);
});

test('C12: the same name again replaces the design, and a slash writes nothing', async () => {
  await add(app, 'qr');
  await saveDesign('mine');
  await add(app, 'line');
  await saveMenu(app, texts.topBar.saveAsDesign);
  await app.fill(NAME, 'mine');
  await app.see(texts.naming.taken);
  await app.click(inDialog(`//button[normalize-space()="${texts.naming.replace}"]`));
  await dialogGone(app);

  await openNew();
  await openDesign('mine');
  await waitFor(async () => (await objects()) === 2, 'the new objects');

  for (const name of ['a/b', '.hidden', '../up']) {
    await saveMenu(app, texts.topBar.saveAsDesign);
    await giveName(name);
    await app.see('must not be empty, begin with a point or hold a slash');
    for (let i = 0; i < 3 && (await app.count(DIALOG)); i++) {
      await app.press(Key.Escape);
      await sleep(300);
    }
    await dialogGone(app);
  }
  expect(readdirSync(designs())).toEqual(['mine.barchasb']);
  expect(readdirSync(join(app.folder, 'data/barchasb'))).not.toContain('up.barchasb');
});

test('C11: a name with a point, Persian letters and spaces', async () => {
  await add(app, 'qr');
  const name = 'قیمت 2.5 کیلو';
  await saveDesign(name);
  await openNew();
  await pictureOf(name);
  await openDesign(name);
  await waitFor(async () => (await objects()) === 1, 'the object');
});

test('C13: an own design is deleted after a question', async () => {
  const ask = icon(texts.newLabel.deleteDesign('mine'));
  await add(app, 'qr');
  await saveDesign('mine');
  await openNew();
  await pictureOf('mine');
  // Ready-made designs cannot be deleted.
  const prefix = texts.newLabel.deleteDesign('').trim();
  expect(await app.count(`[aria-label^="${prefix}"]`)).toBe(1);

  await app.click(ask);
  await app.see(texts.newLabel.deleteQuestion('mine'));
  await app.see(texts.newLabel.deleteBody);
  await app.click(button(texts.newLabel.cancel));
  await waitFor(async () => (await app.count(DIALOG)) === 1, 'the question to close');
  expect([await found(card('mine')), existsSync(designFile('mine'))]).toEqual([1, true]);

  await app.click(ask);
  await app.click(button(texts.newLabel.delete));
  await waitFor(async () => (await found(card('mine'))) === 0, 'the card to go');
  expect(existsSync(designFile('mine'))).toBe(false);
  // The window for a new label stays.
  expect(await app.count(EMPTY)).toBe(1);
  expect(await found(card(texts.newLabel.designs['price-tag']))).toBe(1);
});

test('C14: a broken design says why, and can be deleted', async () => {
  await add(app, 'qr');
  await saveDesign('good');
  writeFileSync(designFile('rubbish'), 'rubbish');
  writeFileSync(designFile('torn'), 'PK and nothing more');
  await openNew();
  await pictureOf('good');
  await pictureOf(texts.newLabel.designs['price-tag']);
  const why = () =>
    app.run(() => document.querySelector('[role="dialog"]')!.textContent!.split('not valid').length - 1);
  await waitFor(async () => (await why()) === 2, 'why the two cannot be opened');

  for (const name of ['rubbish', 'torn']) {
    await app.click(icon(texts.newLabel.deleteDesign(name)));
    await app.click(button(texts.newLabel.delete));
    await waitFor(async () => (await found(card(name))) === 0, `${name} to go`);
    await waitFor(async () => (await app.count(DIALOG)) === 1, 'the question to close');
  }
  expect(readdirSync(designs())).toEqual(['good.barchasb']);
  await openDesign('good');
  await waitFor(async () => (await objects()) === 1, 'the good design');
});

test('C15: each window shows the designs of its language', async () => {
  const english = KINDS.map((kind) => texts.newLabel.designs[kind]);
  /** Opens every ready-made design and gives the texts of its label. */
  const check = async (names: string[], others: string[]) => {
    const shown: string[] = [];
    for (const name of names) {
      await openNew();
      for (const each of names) await pictureOf(each);
      expect(await app.count(`${DIALOG} img`)).toBe(6);
      for (const other of others) expect(await found(card(other)), other).toBe(0);
      await openDesign(name);
      expect(await app.count(DIALOG), name).toBe(0);
      const label = await labelNow();
      shown.push(
        label.objects
          .filter((o: any) => o.type === 'text')
          .map((o: any) => o.text)
          .join(' '),
      );
    }
    return shown;
  };

  useTexts('fa');
  const persian = KINDS.map((kind) => texts.newLabel.designs[kind]);
  useTexts('en');
  for (const text of await check(english, persian)) expect(text).not.toMatch(PERSIAN);

  await app.click(button(texts.otherLanguage));
  useTexts('fa');
  await waitFor(() => app.count(icon(texts.topBar.new)), 'Persian');
  for (const text of await check(persian, english)) expect(text).toMatch(PERSIAN);
});

test('C16: New asks about changes first, and drops nothing until a choice', async () => {
  await add(app, 'qr');
  await app.click(icon(texts.topBar.new));
  await app.see(texts.unsaved.title);
  await app.click(button(texts.unsaved.cancel));
  await dialogGone(app);
  await sleep(300);
  expect([await app.count(DIALOG), await objects(), await marked()]).toEqual([0, 1, true]);

  await app.click(icon(texts.topBar.new));
  await app.click(button(texts.unsaved.discard));
  await newWindow(app);
  await app.press(Key.Escape);
  await dialogGone(app);
  expect([await objects(), await marked()]).toEqual([1, true]);
  // And the changes are still not given up.
  await app.click(icon(texts.topBar.new));
  await app.see(texts.unsaved.title);
});

test('C17: Delete and Ctrl+Z do nothing under the new windows', async () => {
  await add(app, 'qr');
  await add(app, 'line');
  /** Keys with the focus outside of every field, where they act on the label. */
  const keys = async (focus: string) => {
    await app.run((css: string) => document.querySelector<HTMLElement>(css)!.focus(), focus);
    await app.press(Key.Delete);
    await app.press(Key.Backspace);
    await app.press(Key.Ctrl, 'z');
    await sleep(300);
    expect(await objects()).toBe(2);
  };

  await openNew();
  await keys(EMPTY);
  await app.press(Key.Escape);
  await dialogGone(app);

  await saveMenu(app, texts.topBar.saveAsDesign);
  await waitFor(() => app.count(NAME), 'the window for a name');
  await keys(`${DIALOG} button`);
  await app.press(Key.Escape);
  await dialogGone(app);

  // The line is still selected, so without a window the key removes it.
  await app.press(Key.Delete);
  await waitFor(async () => (await objects()) === 1, 'the line to go');

  // Nothing is selected for the window of a size.
  await app.press(Key.Escape);
  await app.click(button(texts.settings.saveSize));
  await waitFor(() => app.count(NAME), 'the window for a name');
  await app.run(() => document.querySelector<HTMLElement>('[role="dialog"] button')!.focus());
  await app.press(Key.Ctrl, 'z');
  await sleep(300);
  expect(await objects()).toBe(1);
});

test('C18: a design whose list is gone opens, and says so', async () => {
  const paths = writeSample(app);
  await openFile(paths.label);
  await waitFor(async () => (await objects()) === 7, 'the label');
  await saveDesign('listed');
  await openNew();
  await takeEmpty(app);
  rmSync(paths.list);

  await openNew();
  // The picture needs no list.
  await pictureOf('listed');
  await app.click(card('listed'));
  await app.see(texts.files.problem);
  await app.see('products.csv');
  await app.click(button(texts.files.ok));
  await dialogGone(app);
  expect([await objects(), await marked()]).toEqual([7, false]);
  expect(await app.count('[data-list]')).toBe(1);
});

test.each(['the same design', 'Empty'])(
  'a design, and then %s in the same moment, gives the design',
  async (second) => {
    await openNew();
    await app.click(sizeButton(50, 30));
    await takeEmpty(app);

    await openNew();
    const name = texts.newLabel.designs['address'];
    await pictureOf(name);
    // Another size is in the fields, which **Empty** would make and remember.
    await app.click(sizeButton(76, 50));
    await app.run(
      (xpath: string, empty: string | null) => {
        const result = document.evaluate(xpath, document, null, XPathResult.FIRST_ORDERED_NODE_TYPE);
        const design = result.singleNodeValue as HTMLElement;
        const other = empty ? document.querySelector<HTMLElement>(empty)! : design;
        design.click();
        other.click();
      },
      card(name),
      second === 'Empty' ? EMPTY : null,
    );
    await dialogGone(app);
    await sleep(500);
    const design = JSON.parse(readFileSync(join(ROOT, 'designs/address.en.json'), 'utf8'));
    expect([await objects(), await marked(), await app.count(DIALOG)]).toEqual([
      design.objects.length,
      false,
      0,
    ]);
    // The last used size is still that of the last empty label.
    await openNew();
    expect(await app.value(dialogField(texts.settings.width))).toBe('50');
    expect(await app.value(dialogField(texts.settings.height))).toBe('30');
  },
);

test('Save as is off while the app is busy, and its menu does not open', async () => {
  const saveAsButton = icon(texts.topBar.saveAs);
  // Nobody answers this question for a file: the window of the system stays open
  // on the hidden screen, and the app waits for it.
  await app.click(icon(texts.topBar.open));
  await waitFor(
    () => app.run((css: string) => document.querySelector<HTMLButtonElement>(css)!.disabled, saveAsButton),
    'Save as to be off',
  );
  await app.clickAt(await app.center(saveAsButton));
  await sleep(500);
  expect(await app.count('[role="menu"]')).toBe(0);
});

test('the window works when the designs cannot be listed', async () => {
  // A file where the folder belongs.
  mkdirSync(join(app.folder, 'data/barchasb'), { recursive: true });
  writeFileSync(designs(), 'not a folder');
  await openNew();
  await app.see('Could not read');
  await app.click(sizeButton(50, 30));
  await takeEmpty(app);
  expect(await labelSize()).toEqual([50, 30, 2]);
});
