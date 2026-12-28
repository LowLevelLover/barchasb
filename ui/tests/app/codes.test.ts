// The button “More codes”, the kinds of barcodes and where their value is
// written. Pictures of the menu and the settings, for people to look at, are
// taken only when asked:
//   SHOTS=/tmp/shots npx vitest run --project app codes -t pictures
import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { afterAll, afterEach, beforeAll, beforeEach, expect, test } from 'vitest';
import { KIND_NAMES, SAMPLES, type Kind } from '../../src/lib/label';
import { useTexts } from '../../src/lib/texts';
import { App, CLI, Key, sleep, waitFor } from './driver';
import { commandBytes, parseJob } from './list';
import { add, button, DIALOG, dialogGone, field, icon, newLabel, number, object } from './ui';
import { picture, saveAs, setNumber, texts } from './ui';

/** The menu: its groups and their kinds, as they stand in it. */
const GROUPS: ['shop' | 'stock' | 'square' | 'gs1', Kind[]][] = [
  ['shop', ['upc_a', 'upc_e', 'ean8', 'isbn']],
  ['stock', ['itf14', 'code39', 'code93', 'codabar']],
  ['square', ['data_matrix', 'pdf417', 'aztec']],
  [
    'gs1',
    [
      'gs1_128',
      'gs1_data_matrix',
      'databar_omni',
      'databar_stacked',
      'databar_stacked_omni',
      'databar_limited',
      'databar_expanded',
      'databar_expanded_stacked',
    ],
  ],
];
const KINDS = GROUPS.flatMap(([, kinds]) => kinds);
/** The 2D codes, whose value is never written. */
const WITHOUT_VALUE: Kind[] = ['data_matrix', 'pdf417', 'aztec', 'gs1_data_matrix'];
/** The box of a new barcode in mm, where it is not 50 x 15. */
const BOXES: Partial<Record<Kind, [number, number]>> = {
  data_matrix: [15, 15],
  aztec: [15, 15],
  gs1_data_matrix: [15, 15],
  databar_stacked_omni: [35, 23],
  databar_expanded_stacked: [35, 23],
};
/** The data of a new barcode of the kinds of part 2. */
const PRODUCT = '0950600013435';
const GS1 = '(01)09506000134352(10)ABC';
const NEW_SAMPLES: Partial<Record<Kind, string>> = {
  data_matrix: 'barchasb',
  pdf417: 'barchasb',
  aztec: 'barchasb',
  gs1_128: GS1,
  gs1_data_matrix: GS1,
  databar_omni: PRODUCT,
  databar_stacked: PRODUCT,
  databar_stacked_omni: PRODUCT,
  databar_limited: PRODUCT,
  databar_expanded: GS1,
  databar_expanded_stacked: GS1,
};

let app: App;
beforeAll(async () => {
  app = await App.start();
});
afterAll(() => app?.close());
beforeEach(async () => {
  // A test that failed may have left the menu or a list open.
  if (await app.count('[role="menu"], [role="listbox"]')) await app.press(Key.Escape);
  await newLabel(app);
});
afterEach(() => useTexts('en'));

const item = (kind: Kind) => `//*[@role="menuitem"][normalize-space()="${KIND_NAMES[kind]}"]`;
const openMenu = async () => {
  await app.click(icon(texts.addBar('barcode')));
  await waitFor(() => app.count('[role="menu"]'), 'the menu');
};
const menuGone = () =>
  waitFor(async () => (await app.count('[role="menu"]')) === 0, 'the menu to close');
/** Adds a barcode of this kind through the menu. */
async function addCode(kind: Kind) {
  await openMenu();
  await app.click(item(kind));
  await menuGone();
}

async function chooseKind(kind: Kind) {
  await app.click(icon(texts.settings.kind));
  const option = `[role="option"][data-value="${kind}"]`;
  // The list is long and scrolls: at its ends, its arrows lie over the entries.
  await app.rect(option);
  await sleep(200);
  await app.run(
    (css: string) => document.querySelector(css)!.scrollIntoView({ block: 'center' }),
    option,
  );
  await sleep(100);
  await app.click(option);
  await waitFor(async () => (await app.count('[role="listbox"]')) === 0, 'the list to close');
}

const undo = () => app.click(icon(texts.topBar.undo));
const title = () => app.run(() => document.querySelector('aside h2')?.textContent?.trim());
const data = () => app.value(field(texts.settings.data));
const objects = () => app.count('[data-object]');

/** Waits for the picture of the barcode, without a message about it. */
async function drawn() {
  await waitFor(
    () =>
      app.run((css: string) => {
        const canvas = document.querySelector<HTMLCanvasElement>(css);
        const dots = canvas?.width
          ? canvas.getContext('2d')!.getImageData(0, 0, canvas.width, canvas.height).data
          : [];
        return dots.some((value, i) => i % 4 === 3 && value > 0);
      }, picture('[data-object="barcode"]')),
    'a picture of the barcode',
  );
  await sleep(200);
  expect(await app.text()).not.toContain('This ');
}

/** An arrow key moves the selected object, and does nothing else. */
async function arrowsMoveTheObject() {
  const before = await number(app, texts.settings.x);
  await app.press(Key.Right);
  await sleep(100);
  expect(await app.count('[role="menu"], [role="listbox"]')).toBe(0);
  expect(await number(app, texts.settings.x)).toBeGreaterThan(before);
}

async function savedLabel(): Promise<{
  width_mm: number;
  height_mm: number;
  objects: Record<string, any>[];
}> {
  const path = join(app.folder, `codes-${Math.random().toString(36).slice(2)}.json`);
  await saveAs(app, path);
  return JSON.parse(readFileSync(path, 'utf8'));
}

const savedObjects = async () => (await savedLabel()).objects;

/** The lines of the open menu: the names of the groups and of the kinds. */
const menuLines = () =>
  app.run(() =>
    document
      .querySelector<HTMLElement>('[role="menu"]')!
      .innerText.split('\n')
      .map((line) => line.trim())
      .filter(Boolean),
  );
const wantedLines = () =>
  GROUPS.flatMap(([group, kinds]) => [
    texts.settings.kinds[group],
    ...kinds.map((kind) => KIND_NAMES[kind]),
  ]);

test('the menu has four groups, and each kind is added with one press and one undo step', async () => {
  await openMenu();
  expect(await app.run(() => document.querySelectorAll('[role="menuitem"]').length)).toBe(19);
  expect(await menuLines()).toEqual(wantedLines());
  await app.press(Key.Escape);
  await menuGone();
  expect(await objects()).toBe(0);

  for (const kind of KINDS) {
    await addCode(kind);
    expect(await objects(), kind).toBe(1);
    await drawn();
    expect(await title(), kind).toBe(KIND_NAMES[kind]);
    const sample = NEW_SAMPLES[kind] ?? SAMPLES[kind];
    expect(await data(), kind).toBe(sample);
    const label = await savedLabel();
    const [saved] = label.objects;
    expect(saved).toMatchObject({ type: 'barcode', kind, data: sample, show_text: true });
    expect(Object.keys(saved).filter((name) => name.startsWith('value_'))).toEqual([]);
    const [width, height] = BOXES[kind] ?? [50, 15];
    expect([saved.width_mm, saved.height_mm], kind).toEqual([width, height]);
    // In the middle of the label.
    expect(Math.abs(saved.x_mm + width / 2 - label.width_mm / 2), kind).toBeLessThan(0.6);
    expect(Math.abs(saved.y_mm + height / 2 - label.height_mm / 2), kind).toBeLessThan(0.6);
    await undo();
    expect(await objects(), `undo of ${kind}`).toBe(0);
  }
});

test('another kind takes the sample data along but keeps typed data, in one undo step', async () => {
  await addCode('code39');
  await arrowsMoveTheObject();

  await chooseKind('ean8');
  expect([await title(), await data()]).toEqual([KIND_NAMES.ean8, SAMPLES.ean8]);
  await drawn();
  await arrowsMoveTheObject();
  await undo(); // the move
  await undo(); // the kind
  expect([await title(), await data()]).toEqual([KIND_NAMES.code39, SAMPLES.code39]);

  // The box stays, also for a kind that gets another one from the menu.
  await chooseKind('data_matrix');
  await drawn();
  expect((await savedObjects())[0]).toMatchObject({
    kind: 'data_matrix',
    data: NEW_SAMPLES.data_matrix,
    width_mm: 50,
    height_mm: 15,
  });
  await undo();
  expect([await title(), await data()]).toEqual([KIND_NAMES.code39, SAMPLES.code39]);

  // The same kind once more changes nothing.
  await chooseKind('code39');
  await sleep(300);
  expect([await title(), await data()]).toEqual([KIND_NAMES.code39, SAMPLES.code39]);
  await drawn();
  expect((await savedObjects())[0]).toMatchObject({ kind: 'code39', data: SAMPLES.code39 });

  await app.fill(field(texts.settings.data), 'ABC-1');
  await app.press(Key.Tab);
  await chooseKind('ean8');
  expect(await data()).toBe('ABC-1');
  const error = texts.objectError('barcode', 'needs 7 or 8 digits.');
  await app.see(error);
  await undo();
  expect([await title(), await data()]).toEqual([KIND_NAMES.code39, 'ABC-1']);
  await waitFor(async () => !(await app.text()).includes(error), 'the message to go');
});

test('while the menu is open, no key acts on the selected object', async () => {
  await add(app, 'rectangle');
  const x = await number(app, texts.settings.x);
  const y = await number(app, texts.settings.y);
  // The focus goes into the menu a moment after it opens. Until then, or when
  // it is somewhere else, the keys must not act on the object either.
  for (const focus of ['as it is', 'on the button', 'nowhere']) {
    for (const keys of [[Key.Delete], [Key.Backspace], [Key.Right], [Key.Ctrl, 'd']]) {
      const what = `key ${keys.at(-1)!.charCodeAt(0).toString(16)}, focus ${focus}`;
      await openMenu();
      if (focus === 'on the button') {
        await app.run(
          (css: string) => document.querySelector<HTMLElement>(css)!.focus(),
          icon(texts.addBar('barcode')),
        );
      } else if (focus === 'nowhere') {
        await app.run(() => (document.activeElement as HTMLElement).blur());
      }
      expect(await app.count('[role="menu"]'), what).toBe(1);
      await app.press(...keys);
      await sleep(100);
      expect(await objects(), what).toBe(1);
      await app.press(Key.Escape);
      await menuGone();
      // Escape only closes the menu: the object stays selected and in its place.
      expect(await app.count('[data-object][aria-pressed="true"]'), what).toBe(1);
      expect(await number(app, texts.settings.x), what).toBe(x);
      expect(await number(app, texts.settings.y), what).toBe(y);
    }
  }
  // However the menu was closed, the keys act on the object again: with Escape,
  // with a click beside it and with a choice.
  await arrowsMoveTheObject();
  await openMenu();
  await app.clickAt(await app.center('aside h2'));
  await menuGone();
  expect(await app.count('[data-object][aria-pressed="true"]')).toBe(1);
  await arrowsMoveTheObject();
  await addCode('code39');
  await arrowsMoveTheObject();
  await app.press(Key.Delete);
  await waitFor(async () => (await objects()) === 1, 'the new barcode to be deleted');
});

test('in Persian the menu has the four groups, and wrong GS1 data is said', async () => {
  await app.click(button(texts.otherLanguage));
  useTexts('fa');
  try {
    await openMenu();
    expect(await menuLines()).toEqual(wantedLines());
    expect(await menuLines()).toContain('دوبعدی');
    await app.click(item('gs1_128'));
    await menuGone();
    await drawn();
    const wrong = async (value: string) => {
      await app.fill(field(texts.settings.data), value);
      await app.press(Key.Tab);
    };
    await wrong('(01)09506000134353');
    const issue = "AI (01) value '09506000134353': the numeric check digit is incorrect";
    await app.see(texts.objectError('barcode', `has wrong GS1 data. (${issue})`));
    expect(await app.text()).toContain('داده‌های GS1 اشتباهی دارد.');
    expect(await app.text()).not.toContain('has wrong GS1 data');
    await wrong('0109506000134352');
    await app.see(texts.objectError('barcode', 'must be written as (01)09506000134352(10)ABC.'));
    expect(await app.text()).toContain('باید به این شکل نوشته شود:');
  } finally {
    await app.press(Key.Escape);
    await app.click(button(texts.otherLanguage));
  }
});

test('in Persian the menu and the list of kinds begin on the right', async () => {
  const direction = (css: string) =>
    app.run((css: string) => getComputedStyle(document.querySelector(css)!).direction, css);
  await app.click(button(texts.otherLanguage));
  useTexts('fa');
  try {
    await openMenu();
    expect(await direction('[role="menu"]')).toBe('rtl');
    await app.click(item('code39'));
    await menuGone();
    await app.click(icon(texts.settings.kind));
    await waitFor(() => app.count('[role="listbox"]'), 'the list');
    expect(await direction('[role="listbox"]')).toBe('rtl');
  } finally {
    await app.press(Key.Escape);
    await waitFor(async () => (await app.count('[role="listbox"], [role="menu"]')) === 0, 'closed');
    await app.click(button(texts.otherLanguage));
  }
});

/** The titles of the fields in the settings for the value of a barcode. */
const valueFields = async () => {
  const { font, size, valuePlace } = texts.settings;
  const shown = await app.run(() =>
    [...document.querySelectorAll('aside span')].map((span) => span.textContent!.trim()),
  );
  return [font, size, valuePlace].filter((name) => shown.includes(name));
};

test('the value has a font, size and place only where they can be chosen', async () => {
  const { font, size, valuePlace } = texts.settings;
  for (const [addIt, fields] of [
    [() => add(app, 'code128'), [font, size, valuePlace]],
    [() => addCode('code39'), [font, size, valuePlace]],
    [() => addCode('codabar'), [font, size, valuePlace]],
    [() => add(app, 'ean13'), [font]],
    [() => addCode('ean8'), [font]],
    [() => addCode('isbn'), [font]],
    [() => addCode('gs1_128'), [font, size, valuePlace]],
    [() => addCode('databar_omni'), [font, size, valuePlace]],
    [() => addCode('databar_expanded_stacked'), [font, size, valuePlace]],
  ] as const) {
    await newLabel(app);
    await addIt();
    await waitFor(async () => (await valueFields()).length > 0, 'the settings of the value');
    expect(await valueFields(), await title()).toEqual(fields);
    // Without the value there is nothing to choose.
    await app.click('aside [role="switch"]');
    expect(await valueFields(), await title()).toEqual([]);
  }
});

/** Whether the settings ask if the value is to be shown. */
const asksForValue = () =>
  app.run(
    (name: string) =>
      [...document.querySelectorAll('aside label')].some((label) =>
        label.textContent!.includes(name),
      ),
    texts.settings.showText,
  );

test('a 2D code has no settings for a value', async () => {
  for (const kind of KINDS) {
    await newLabel(app);
    await addCode(kind);
    await drawn();
    const without = WITHOUT_VALUE.includes(kind);
    expect(await asksForValue(), kind).toBe(!without);
    if (without) expect(await valueFields(), kind).toEqual([]);
  }
  // Also when the kind of a barcode that is there is changed.
  await newLabel(app);
  await addCode('code39');
  await drawn();
  await chooseKind('pdf417');
  expect([await asksForValue(), await valueFields()]).toEqual([false, []]);
  await chooseKind('gs1_128');
  expect(await asksForValue()).toBe(true);
});

async function chooseFont(name: string) {
  await app.click(icon(texts.settings.font));
  await app.type(`input${icon(texts.settings.font)}`, name);
  await app.click(`[role="option"][data-value="${name}"]`);
}

test('font, size and place reach the label file, each as one undo step', async () => {
  const { size, below, above } = texts.settings;
  await addCode('code39');
  await chooseFont('Dastkhat Bar');
  await setNumber(app, size, '10');
  await app.click(button(above));
  await drawn();
  expect((await savedObjects())[0]).toMatchObject({
    value_font: 'Dastkhat Bar',
    value_size_pt: 10,
    value_place: 'above',
  });

  await undo();
  let [saved] = await savedObjects();
  expect(saved).toMatchObject({ value_font: 'Dastkhat Bar', value_size_pt: 10 });
  expect(saved).not.toHaveProperty('value_place');
  await undo();
  [saved] = await savedObjects();
  expect(saved).toMatchObject({ value_font: 'Dastkhat Bar' });
  expect(saved).not.toHaveProperty('value_size_pt');
  await undo();
  [saved] = await savedObjects();
  expect(saved).not.toHaveProperty('value_font');
  expect(await objects()).toBe(1);

  // The default once chosen again is not written.
  await app.click(button(above));
  await app.click(button(below));
  await setNumber(app, size, '12');
  await setNumber(app, size, '7');
  [saved] = await savedObjects();
  expect(Object.keys(saved).filter((name) => name.startsWith('value_'))).toEqual([]);
  // Smaller than 4 pt cannot be drawn.
  await setNumber(app, size, '1');
  expect(await number(app, size)).toBe(4);
  await drawn();

  // A shop code keeps only the font.
  await newLabel(app);
  await add(app, 'ean13');
  await chooseFont('Dastkhat Bar');
  await waitFor(async () => (await app.count(picture(object('ean13')))) === 1, 'the picture');
  expect((await savedObjects())[0]).toMatchObject({ value_font: 'Dastkhat Bar' });
});

const codeObject = (kind: Kind, data: string, x: number, y: number, width: number) => ({
  type: 'barcode',
  kind,
  data,
  x_mm: x,
  y_mm: y,
  width_mm: width,
  height_mm: 22,
  show_text: true,
});
/** A label with three kinds of codes that hold these values. */
const codesLabel = (ean8: string, shelf: string, isbn: string, more: object = {}) => ({
  width_mm: 100,
  height_mm: 60,
  gap_mm: 2,
  objects: [
    codeObject('ean8', ean8, 5, 5, 40),
    codeObject('code39', shelf, 50, 5, 45),
    codeObject('isbn', isbn, 5, 32, 45),
  ],
  ...more,
});
const ROWS = [
  ['96385074', 'A-12', '0-306-40615-2'],
  ['12345670', 'B-7', '0-8044-2957-X'],
] as const;

/** Writes a label with a list of these rows and opens it. */
async function openList(rows: readonly (readonly string[])[], more: object = {}) {
  const folder = mkdtempSync(join(app.folder, 'codes-'));
  const csv = [['code', 'shelf', 'isbn'], ...rows].map((row) => `${row.join(',')}\r\n`).join('');
  writeFileSync(join(folder, 'codes.csv'), csv);
  const label = join(folder, 'codes.json');
  const json = codesLabel('{code}', '{shelf}', '{isbn}', {
    list: { file: 'codes.csv' },
    // The column `code` stays a text: both can go into a barcode.
    columns: { shelf: { show: 'barcode' }, isbn: { show: 'barcode' } },
    ...more,
  });
  writeFileSync(label, JSON.stringify(json));
  await app.answerDialog('open', label);
  await app.click(icon(texts.topBar.open));
  await app.see('codes.json');
}

/** How many dots of the window's barcodes differ from what the command draws. */
async function differentDots(label: { objects: { x_mm: number; y_mm: number }[] }) {
  const folder = mkdtempSync(join(app.folder, 'typed-'));
  writeFileSync(join(folder, 'typed.json'), JSON.stringify(label));
  execFileSync(CLI, ['preview', join(folder, 'typed.json'), join(folder, 'typed.png')]);
  return app.run(
    async (places: { x_mm: number; y_mm: number }[], png: number[], pictures: string) => {
      const picture = await createImageBitmap(new Blob([new Uint8Array(png)]));
      const sheet = new OffscreenCanvas(picture.width, picture.height).getContext('2d')!;
      sheet.drawImage(picture, 0, 0);
      const printed = sheet.getImageData(0, 0, picture.width, picture.height).data;
      sheet.clearRect(0, 0, picture.width, picture.height);
      const canvases = document.querySelectorAll<HTMLCanvasElement>(pictures);
      const dots = (mm: number) => Math.round((mm * 300) / 25.4);
      places.forEach((place, i) =>
        sheet.drawImage(canvases[i], dots(place.x_mm), dots(place.y_mm)),
      );
      const shown = sheet.getImageData(0, 0, picture.width, picture.height).data;
      let count = 0;
      for (let i = 0; i < printed.length; i += 4) {
        const black = shown[i + 3] >= 128 && shown[i] === 0;
        if (black !== (printed[i] === 0)) count += 1;
      }
      return count;
    },
    label.objects,
    [...readFileSync(join(folder, 'typed.png'))],
    picture('[data-object]'),
  );
}

test('a barcode with {column} shows the value of the row, and prints it', async () => {
  await openList(ROWS);
  for (const [i, row] of ROWS.entries()) {
    if (i > 0) await app.press(Key.PageDown);
    const typed = codesLabel(...row);
    await waitFor(async () => (await differentDots(typed)) === 0, `row ${i + 1} on the label`);
  }

  await app.click(button(texts.topBar.print));
  const submit = `${DIALOG} button[type="submit"]`;
  await waitFor(
    () => app.run((css: string) => document.querySelector<HTMLButtonElement>(css)?.disabled === false, submit),
    'Print to be on',
  );
  await app.click(submit);
  await dialogGone(app);
  const printed = parseJob(app.printed()!.bytes).labels;
  const expected = ROWS.map((row) => parseJob(commandBytes(app, codesLabel(...row))).labels[0]);
  expect(printed.map((label) => label.copies)).toEqual([1, 1]);
  printed.forEach((label, i) => expect(label.dots.equals(expected[i].dots), `row ${i + 1}`).toBe(true));
});

test('GS1 data takes its values from the columns of the list, and prints them', async () => {
  const gs1 = (code: string, expiry: string) => ({
    width_mm: 100,
    height_mm: 60,
    gap_mm: 2,
    objects: [
      codeObject('gs1_128', `(01)${code}(17)${expiry}`, 5, 5, 90),
      codeObject('databar_expanded_stacked', `(01)${code}(17)${expiry}`, 5, 32, 50),
    ],
  });
  const rows = [
    ['09506000134352', '261231'],
    ['04006381333931', '270630'],
  ] as const;
  const folder = mkdtempSync(join(app.folder, 'gs1-'));
  const csv = [['code', 'expiry'], ...rows].map((row) => `${row.join(',')}\r\n`).join('');
  writeFileSync(join(folder, 'gs1.csv'), csv);
  const file = join(folder, 'gs1.json');
  const json = {
    ...gs1('{code}', '{expiry}'),
    list: { file: 'gs1.csv' },
    columns: { code: { show: 'barcode' }, expiry: { show: 'barcode' } },
  };
  writeFileSync(file, JSON.stringify(json));
  await app.answerDialog('open', file);
  await app.click(icon(texts.topBar.open));
  await app.see('gs1.json');

  for (const [i, [code, expiry]] of rows.entries()) {
    if (i > 0) await app.press(Key.PageDown);
    const typed = gs1(code, expiry);
    await waitFor(async () => (await differentDots(typed)) === 0, `row ${i + 1} on the label`);
  }

  await app.click(button(texts.topBar.print));
  const submit = `${DIALOG} button[type="submit"]`;
  await waitFor(
    () => app.run((css: string) => document.querySelector<HTMLButtonElement>(css)?.disabled === false, submit),
    'Print to be on',
  );
  await app.click(submit);
  await dialogGone(app);
  const printed = parseJob(app.printed()!.bytes).labels;
  const expected = rows.map((row) => parseJob(commandBytes(app, gs1(...row))).labels[0]);
  expect(printed.map((label) => label.copies)).toEqual([1, 1]);
  printed.forEach((label, i) => expect(label.dots.equals(expected[i].dots), `row ${i + 1}`).toBe(true));
});

test('a value from the list that lacks a digit is said on the label', async () => {
  await openList([['638507', 'A-12', '0-306-40615-2']]);
  await app.see(
    texts.objectError(
      'barcode',
      'needs 8 digits, but the list gives 6. Excel drops a 0 in front: store the column as text.',
    ),
  );
});

test('a value that is made smaller to fit makes its row yellow', async () => {
  const code39 = { ...codeObject('code39', '{shelf}', 5, 5, 30), value_size_pt: 24 };
  const row = (shelf: string) => ['96385074', shelf, '0-306-40615-2'];
  await openList([row('A-12'), row('ABC-1234')], { objects: [code39] });
  await app.click(button(texts.topBar.print));
  const card = (row: number) => `[data-card="${row}"]`;
  await waitFor(() => app.count(`${card(2)}[data-colour="yellow"]`), 'the yellow row');
  expect(await app.count(`${card(1)}[data-colour]`)).toBe(0);
  expect(await app.run((css: string) => document.querySelector<HTMLElement>(css)!.title, card(2)))
    .toMatch(/^shelf is smaller to fit: 24 → [\d.]+ pt$/);
  await app.press(Key.Escape);
  await dialogGone(app);
});

const { SHOTS } = process.env;

/** Whether the open menu lies beside its button, on the side of the label, and in the window. */
async function menuBesideTheBar() {
  // It grows into its place.
  await sleep(500);
  const tool = await app.rect(icon(texts.addBar('barcode')));
  const menu = await app.rect('[role="menu"]');
  const [width, height, direction] = await app.run(
    () => [window.innerWidth, window.innerHeight, document.documentElement.dir] as const,
  );
  expect(menu.x).toBeGreaterThanOrEqual(0);
  expect(menu.y).toBeGreaterThanOrEqual(0);
  expect(menu.x + menu.width).toBeLessThanOrEqual(width);
  expect(menu.y + menu.height).toBeLessThanOrEqual(height);
  if (direction === 'rtl') expect(menu.x + menu.width).toBeLessThanOrEqual(tool.x);
  else expect(menu.x).toBeGreaterThanOrEqual(tool.x + tool.width);
}

test.runIf(SHOTS).each(['english', 'persian'])(
  'pictures of the menu and the settings, %s',
  async (language) => {
    mkdirSync(SHOTS!, { recursive: true });
    if (language === 'persian') {
      await app.click(button(texts.otherLanguage));
      useTexts('fa');
    }
    // The hidden screen gives the window its size.
    const size = await app.run(() => `${innerWidth}x${innerHeight}`);
    const shot = async (name: string) => {
      await sleep(800);
      await app.screenshot(join(SHOTS!, `${language}-${size}-${name}.png`));
    };
    try {
      await newLabel(app);
      await openMenu();
      await menuBesideTheBar();
      await shot('menu');
      await app.click(item('code39'));
      await menuGone();
      await drawn();
      await shot('code39');
      await chooseKind('isbn');
      await drawn();
      await shot('isbn');
      await app.click(icon(texts.settings.kind));
      await shot('kinds');
      await app.press(Key.Escape);
      await waitFor(async () => (await app.count('[role="listbox"]')) === 0, 'the list to close');
      for (const kind of ['gs1_128', 'data_matrix'] as const) {
        await newLabel(app);
        await addCode(kind);
        await drawn();
        await shot(kind);
      }
    } finally {
      if (language === 'persian') await app.click(button(texts.otherLanguage));
    }
  },
);
