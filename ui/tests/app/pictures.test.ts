// Pictures from the list: another one for every row, and the kinds of files.
// Each test starts with its number in the design, so one can be run alone:
// `npm test --prefix ui -- tests/app/pictures.test.ts -t C16`.
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { crc32, deflateSync } from 'node:zlib';
import { afterEach, expect, test } from 'vitest';
import { useTexts } from '../../src/lib/texts';
import { App, Key, sleep, waitFor } from './driver';
import { commandBytes, parseJob } from './list';
import { add, button, DIALOG, dialogGone, EMPTY, field, icon, menuItem, newLabel } from './ui';
import { newWindow, number, object, picture, saveAs, saveMenu, texts } from './ui';

/** Set SHOTS to a folder to keep pictures of the window. */
const SHOTS = process.env.SHOTS;

let app: App;
afterEach(async () => {
  useTexts('en');
  await app.close();
});

// The pictures of the tests. A square with one black half says which it is.

type Half = 'left' | 'right' | 'top' | 'bottom';

const isBlack = (half: Half, x: number, y: number, width: number, height: number) =>
  ({ left: x < width / 2, right: x >= width / 2, top: y < height / 2, bottom: y >= height / 2 })[half];

function chunk(name: string, data: Buffer): Buffer {
  const body = Buffer.concat([Buffer.from(name), data]);
  const length = Buffer.alloc(4);
  length.writeUInt32BE(data.length);
  const sum = Buffer.alloc(4);
  sum.writeUInt32BE(crc32(body));
  return Buffer.concat([length, body, sum]);
}

/** A grey PNG of 100 x 100 pixels with this half black. */
function png(half: Half): Buffer {
  const header = Buffer.from([0, 0, 0, 100, 0, 0, 0, 100, 8, 0, 0, 0, 0]);
  const rows = Array.from({ length: 100 }, (_, y) =>
    Buffer.from([0, ...Array.from({ length: 100 }, (_, x) => (isBlack(half, x, y, 100, 100) ? 0 : 255))]),
  );
  return Buffer.concat([
    Buffer.from('\x89PNG\r\n\x1a\n', 'latin1'),
    chunk('IHDR', header),
    chunk('IDAT', deflateSync(Buffer.concat(rows))),
    chunk('IEND', Buffer.alloc(0)),
  ]);
}

/** Small pictures made with ImageMagick: a BMP of 8 x 8 pixels with 1 bit
    each, the top half black, a GIF of 8 x 8 with the right half black, and a WebP
    of 40 x 40 without loss with the bottom half black. */
const BMP_TOP = Buffer.from(
  'Qk1eAAAAAAAAAD4AAAAoAAAACAAAAAgAAAABAAEAAAAAACAAAAAAAAAAAAAAAAIAAAACAAAAAAAAAP///wD/AAAA/wAAAP8AAAD/AAAAAAAAAAAAAAAAAAAAAAAAAA==',
  'base64',
);
const GIF_RIGHT = Buffer.from(
  'R0lGODlhCAAIAPABAAAAAP///yH5BAAAAAAALAAAAAAIAAgAAAINjAMJh8q6DnxOVjNtKgA7',
  'base64',
);
const WEBP_BOTTOM = Buffer.from('UklGRigAAABXRUJQVlA4TBsAAAAvJ8AJAA8w//M///MfeBALJvlLR7A/ov85EQEA', 'base64');

/** An SVG twice as wide as high, or of another size, with its left half black. */
const svg = (viewBox = '0 0 0.5 0.25', width = 0.25, height = 0.25) =>
  `<?xml version="1.0"?>\n<svg xmlns="http://www.w3.org/2000/svg" viewBox="${viewBox}"><rect width="${width}" height="${height}"/></svg>`;

// The window.

const IMAGE = object('image');
const source = (name: string) =>
  `//div[span[normalize-space()="${texts.settings.picture}"]]//button[normalize-space()="${name}"]`;
const chosen = (name: string) =>
  app.run(
    (xpath: string) =>
      (document.evaluate(xpath, document, null, XPathResult.FIRST_ORDERED_NODE_TYPE, null)
        .singleNodeValue as HTMLElement | null)?.dataset.state,
    source(name),
  );

/** Clicks an item of the open menu, once the menu is in its place. */
const choose = (name: string) =>
  waitFor(() => app.click(menuItem(name)).then(() => true), `the menu item "${name}"`);

/** Which half of the picture on the label is black: 'none', 'all' or a half. */
const shown = () =>
  app.run((css: string) => {
    const canvas = document.querySelector<HTMLCanvasElement>(css);
    if (!canvas?.width || !canvas.height) return 'none';
    const { width, height } = canvas;
    const { data } = canvas.getContext('2d')!.getImageData(0, 0, width, height);
    const share = (left: number, top: number, right: number, bottom: number) => {
      let black = 0;
      for (let y = top; y < bottom; y++) {
        for (let x = left; x < right; x++) black += data[(y * width + x) * 4 + 3] >= 128 ? 1 : 0;
      }
      return black / ((right - left) * (bottom - top));
    };
    const [w, h] = [Math.floor(width / 2), Math.floor(height / 2)];
    const sides = {
      left: share(0, 0, w, height),
      right: share(width - w, 0, width, height),
      top: share(0, 0, width, h),
      bottom: share(0, height - h, width, height),
    };
    const full = Object.entries(sides).filter(([, black]) => black > 0.9);
    if (full.length === 4) return 'all';
    if (full.length === 1) return full[0][0];
    return Object.values(sides).every((black) => black === 0) ? 'none' : JSON.stringify(sides);
  }, picture(IMAGE));

const shows = (half: Half | 'none') =>
  waitFor(async () => (await shown()) === half, `the picture "${half}" on the label`).catch(async () => {
    throw new Error(`the label shows ${await shown()}, not ${half}`);
  });

const area = (x: number, y: number, width: number, height: number) => ({
  x_mm: x,
  y_mm: y,
  width_mm: width,
  height_mm: height,
});

const imageObject = (more: object) => ({ type: 'image', ...area(30, 10, 40, 40), ...more });
const LINE = { type: 'line', ...area(5, 55, 90, 1) };

const label = (objects: object[], listFile?: string) => ({
  width_mm: 100,
  height_mm: 60,
  gap_mm: 2,
  ...(listFile ? { list: { file: listFile } } : {}),
  objects,
});

/** Writes a list, its label and picture files into a folder of the app. */
function files(objects: object[], rows: string[], pictures: Record<string, Buffer | string> = {}, into = '') {
  const folder = into || mkdtempSync(join(app.folder, 'pictures-'));
  mkdirSync(folder, { recursive: true });
  const csv = join(folder, 'list.csv');
  writeFileSync(csv, ['name,photo', ...rows.map((photo, i) => `p${i + 1},${photo}`), ''].join('\r\n'));
  for (const [name, content] of Object.entries(pictures)) writeFileSync(join(folder, name), content);
  const path = join(folder, 'label.json');
  writeFileSync(path, JSON.stringify(label(objects, 'list.csv')));
  return { folder, path, csv };
}

async function open(path: string) {
  await app.answerDialog('open', path);
  await app.click(icon(texts.topBar.open));
  await app.see(path.split('/').pop()!);
}

async function openList() {
  await app.click(`button[title="${texts.topBar.listHint}"]`);
  await waitFor(() => app.count('[data-list] [data-row]'), 'the rows of the list');
}

const selectImage = async () => {
  await app.clickAt(await app.center(IMAGE));
  await waitFor(() => app.count('aside h2'), 'the settings of the image');
};

const readAgain = () => app.click(`//section[@data-list]//button[normalize-space()="${texts.list.readAgain}"]`);

const saved = async (name = 'saved.json') => {
  const path = join(mkdtempSync(join(app.folder, 'saved-')), name);
  await saveAs(app, path);
  return { path, objects: JSON.parse(readFileSync(path, 'utf8')).objects };
};

// The print window.

const SUBMIT = '[role="dialog"] button[type="submit"]';
const submitOff = () =>
  app.run((css: string) => document.querySelector<HTMLButtonElement>(css)?.disabled, SUBMIT);
async function openPrint() {
  await app.click(button(texts.topBar.print));
  await waitFor(() => app.count(SUBMIT), 'the print window');
}
const printOn = () => waitFor(async () => (await submitOff()) === false, 'Print to be on', 10_000);
const cards = () =>
  app.run(() =>
    [...document.querySelectorAll('[data-card]')].map(
      (card) => `${card.getAttribute('data-card')}:${card.getAttribute('data-colour') ?? ''}`,
    ),
  );
const closeDialog = async () => {
  await app.press(Key.Escape);
  await dialogGone(app);
};

// The tests.

test('C13 Image asks for a file without a list, and offers a column with one', async () => {
  app = await App.start();
  await app.answerDialog('open', null);
  await add(app, 'image');
  await waitFor(async () => (await app.dialogsAsked()).length === 1, 'the question for a file');
  expect(await app.count('[role="menu"], [data-object]')).toBe(0);
  const [asked] = await app.dialogsAsked();
  expect(asked.args.options.filters[0].extensions).toEqual(
    expect.arrayContaining(['png', 'jpg', 'jpeg', 'bmp', 'gif', 'webp', 'svg']),
  );

  const paths = files([], ['a.png', 'b.png'], { 'a.png': png('left'), 'b.png': png('top') });
  await open(paths.path);
  await add(app, 'image');
  await waitFor(() => app.count('[role="menu"]'), 'the menu');
  expect(await app.count('[role="menuitem"]')).toBe(2);
  expect((await app.dialogsAsked()).length, 'no file is asked for yet').toBe(2);
  await choose(texts.settings.fromList);
  await waitFor(() => app.count(IMAGE), 'the image');
  expect([await number(app, texts.settings.width), await number(app, texts.settings.height)]).toEqual([20, 20]);
  await app.see(texts.objectError('image', 'has no picture.'));
  expect((await app.dialogsAsked()).length).toBe(2);

  await app.click(icon(texts.insert.value('photo')));
  await waitFor(async () => (await app.value(field(texts.settings.pictureFile))) === '{photo}', 'the field');
  await shows('left');
  expect(await app.text()).not.toContain(texts.objectError('image', 'has no picture.'));
  await app.press(Key.PageDown);
  await shows('top');
  await app.press(Key.PageUp);
  await shows('left');

  // "One picture" in the menu asks for a file, as before.
  await add(app, 'image');
  await app.answerDialog('open', join(paths.folder, 'b.png'));
  await choose(texts.settings.onePicture);
  await waitFor(async () => (await app.count(IMAGE)) === 2, 'the second image');
  const { objects } = await saved();
  expect(objects[0]).toMatchObject({ type: 'image', file: '{photo}', data: '' });
  expect(objects[1].file).toBeUndefined();
  expect(objects[1].data).toBe(png('top').toString('base64'));
});

test('C14 "Read again" shows a changed picture file, though the list is the same', async () => {
  app = await App.start();
  const paths = files([imageObject({ data: '', file: '{photo}' })], ['a.png'], { 'a.png': png('left') });
  await open(paths.path);
  await openList();
  await shows('left');
  writeFileSync(join(paths.folder, 'a.png'), png('right'));
  await readAgain();
  await shows('right');
  writeFileSync(join(paths.folder, 'a.png'), png('bottom'));
  await readAgain();
  await shows('bottom');

  // The rows are checked again too.
  rmSync(join(paths.folder, 'a.png'));
  await readAgain();
  await app.see('which cannot be read');
  await openPrint();
  await waitFor(async () => (await cards()).join() === '1:red', 'a red card');
  expect(await submitOff()).toBe(true);
  await closeDialog();
  writeFileSync(join(paths.folder, 'a.png'), png('top'));
  await readAgain();
  await shows('top');
  await openPrint();
  await printOn();
  expect(await cards()).toEqual(['1:']);
});

test('C15 changing between one picture and the list', async () => {
  app = await App.start();
  const embedded = png('left').toString('base64');
  const paths = files([imageObject({ data: embedded })], ['a.png'], {
    'a.png': png('top'),
    'other.png': png('right'),
  });
  const { fromList, onePicture, pictureFile, replacePicture } = texts.settings;
  await open(paths.path);
  await shows('left');
  await selectImage();
  expect([await chosen(onePicture), await chosen(fromList)]).toEqual(['on', 'off']);

  await app.click(source(fromList));
  await app.see(texts.objectError('image', 'has no picture.'));
  expect(await app.value(field(pictureFile))).toBe('');
  expect(await app.text()).not.toContain(replacePicture);
  await app.press(Key.Ctrl, 'z');
  await shows('left');
  expect(await chosen(onePicture)).toBe('on');
  expect(await app.count('aside input[dir="auto"]')).toBe(0);
  await app.see(replacePicture);

  await app.click(source(fromList));
  await app.fill(field(pictureFile), '{photo}');
  await shows('top');

  // Cancel changes nothing.
  await app.answerDialog('open', null);
  await app.click(source(onePicture));
  await sleep(500);
  expect(await app.value(field(pictureFile))).toBe('{photo}');
  expect(await chosen(fromList)).toBe('on');
  await shows('top');

  await app.answerDialog('open', join(paths.folder, 'other.png'));
  await app.click(source(onePicture));
  await shows('right');
  expect(await chosen(onePicture)).toBe('on');
  const one = await saved();
  expect(one.objects[0].file).toBeUndefined();
  expect(one.objects[0].data).toBe(png('right').toString('base64'));

  await selectImage();
  await app.click(source(fromList));
  await app.fill(field(pictureFile), '{photo}');
  await app.press(Key.Tab);
  const path = join(paths.folder, 'again.barchasb');
  await saveAs(app, path);
  await newLabel(app);
  await open(path);
  await shows('top');
  await selectImage();
  expect(await app.value(field(pictureFile))).toBe('{photo}');
  expect(await chosen(fromList)).toBe('on');
  expect(readFileSync(path).includes(png('right'))).toBe(false);

  // Without a list there is nothing to choose.
  await newLabel(app);
  await app.answerDialog('open', join(paths.folder, 'a.png'));
  await add(app, 'image');
  await app.see(replacePicture);
  expect(await app.text()).not.toContain(onePicture);
});

test('C16 wrong rows are yellow and red, nothing is printed, and right ones are', async () => {
  app = await App.start();
  const image = imageObject({ data: '', file: '{photo}' });
  const paths = files([LINE, image], ['a.png', '', 'missing.png', 'b.png', 'c.png'], {
    'a.png': png('left'),
    'b.png': 'this is only text',
    'c.png': '',
  });
  await open(paths.path);
  await openList();
  await openPrint();
  await waitFor(
    async () => (await cards()).join() === '1:,2:yellow,3:red,4:red,5:red',
    'the colours of the cards',
    10_000,
  ).catch(async () => {
    throw new Error(`the cards are ${await cards()}`);
  });
  expect(await submitOff()).toBe(true);
  await app.run((css: string) => document.querySelector<HTMLButtonElement>(css)!.click(), SUBMIT);
  await app.press(Key.Enter);
  await sleep(700);
  expect(app.printed()).toBeUndefined();
  await closeDialog();

  const halves: (Half | undefined)[] = ['left', undefined, 'right', 'top', 'bottom'];
  writeFileSync(join(paths.folder, 'missing.png'), png('right'));
  writeFileSync(join(paths.folder, 'b.png'), png('top'));
  writeFileSync(join(paths.folder, 'c.png'), png('bottom'));
  await readAgain();
  await openPrint();
  await printOn();
  expect(await cards()).toEqual(['1:', '2:yellow', '3:', '4:', '5:']);
  await app.click(SUBMIT);
  await dialogGone(app);
  const wanted = halves.map((half) => {
    const inside = half ? [LINE, imageObject({ data: png(half).toString('base64') })] : [LINE];
    return parseJob(commandBytes(app, label(inside))).labels[0].dots;
  });
  const job = parseJob(app.printed()!.bytes);
  expect(job.labels.map(({ dots }) => wanted.findIndex((one) => one.equals(dots)))).toEqual([
    0, 1, 2, 3, 4,
  ]);

  // A file that is deleted after the check, just before Print.
  rmSync(join(app.folder, 'args'));
  rmSync(join(app.folder, 'stdin'));
  await openPrint();
  await printOn();
  rmSync(join(paths.folder, 'missing.png'));
  await app.click(SUBMIT);
  await app.see(
    `Row 3: Object 2 (image) needs the picture ${join(paths.folder, 'missing.png')}, which cannot be read`,
  );
  await sleep(500);
  expect(app.printed()).toBeUndefined();
  expect(existsSync(join(app.folder, 'stdin'))).toBe(false);
});

test('C17 SVG, BMP, GIF and WebP files are added by Image and drawn', async () => {
  app = await App.start();
  const folder = mkdtempSync(join(app.folder, 'kinds-'));
  const kinds: [string, Buffer | string, Half, number[]][] = [
    ['drawing.svg', svg(), 'left', [30, 15]],
    ['picture.bmp', BMP_TOP, 'top', [30, 30]],
    ['picture.gif', GIF_RIGHT, 'right', [30, 30]],
    ['picture.webp', WEBP_BOTTOM, 'bottom', [30, 30]],
  ];
  for (const [name, content, half, size] of kinds) {
    writeFileSync(join(folder, name), content);
    await newLabel(app);
    await app.answerDialog('open', join(folder, name));
    await add(app, 'image');
    await shows(half);
    expect([await number(app, texts.settings.width), await number(app, texts.settings.height)], name).toEqual(size);
    const { objects } = await saved();
    expect(Buffer.from(objects[0].data, 'base64').equals(Buffer.from(content)), name).toBe(true);
  }

  await newLabel(app);
  const path = join(folder, 'words.svg');
  writeFileSync(path, '<svg xmlns="http://www.w3.org/2000/svg" width="9" height="9"><text>a</text></svg>');
  await app.answerDialog('open', path);
  await add(app, 'image');
  await app.see('words.svg has an SVG picture with text in it. Save it with the text as paths.');
  await app.click(button(texts.files.ok));
  await dialogGone(app);
  expect(await app.count('[data-object]')).toBe(0);
});

test('C23 a design with an image from the list is shown in the new window and opens with the picture', async () => {
  app = await App.start();
  const image = imageObject({ data: '', file: '{photo}' });
  const paths = files([LINE, image], ['a.png', 'b.png'], { 'a.png': png('left'), 'b.png': png('top') });
  await open(paths.path);
  await shows('left');
  await saveMenu(app, texts.topBar.saveAsDesign);
  await app.fill(`${DIALOG} input`, 'photos');
  await app.click(`//*[@role="dialog"]//button[normalize-space()="${texts.naming.save}"]`);
  await dialogGone(app);
  // The folder of this test, never the one of the user.
  const design = join(app.folder, 'data/barchasb/designs/photos.barchasb');
  await waitFor(() => existsSync(design), 'the design');

  // Another label, without a list, so what comes next is from the design.
  await newLabel(app);
  await app.click(icon(texts.topBar.new));
  await newWindow(app);
  const card = '//*[@role="dialog"]//button[.//*[normalize-space()="photos"]]';
  await waitFor(
    () =>
      app.run((xpath: string) => {
        const found = document.evaluate(xpath, document, null, XPathResult.FIRST_ORDERED_NODE_TYPE, null);
        const small = (found.singleNodeValue as Element | null)?.querySelector('img');
        return (small?.naturalWidth ?? 0) > 0;
      }, card),
    'the picture of the design',
  );
  expect(await app.count(EMPTY)).toBe(1);
  if (SHOTS) {
    mkdirSync(SHOTS, { recursive: true });
    await sleep(600);
    await app.screenshot(join(SHOTS, 'design-card.png'));
  }

  await app.click(card);
  await dialogGone(app);
  await shows('left');
  await app.press(Key.PageDown);
  await shows('top');
});

/** The elements whose own text holds `part`, when they do not fit: wider inside
    than outside, or beyond the box that they are in. */
const outside = (part: string) =>
  app.run((part: string) => {
    const found = [...document.querySelectorAll<HTMLElement>('body *')].filter((element) =>
      [...element.childNodes].some((node) => node.nodeType === 3 && node.textContent!.includes(part)),
    );
    return {
      found: found.length,
      outside: found.flatMap((element) => {
        const range = document.createRange();
        range.selectNodeContents(element);
        const text = range.getBoundingClientRect();
        const own = element.getBoundingClientRect();
        const box = element.parentElement!.closest('[role="dialog"], aside, [data-card]') ?? element;
        const around = box.getBoundingClientRect();
        const fits =
          text.left >= Math.max(own.left, around.left) - 1 &&
          text.right <= Math.min(own.right, around.right) + 1 &&
          around.left >= -1 &&
          around.right <= innerWidth + 1 &&
          element.scrollWidth <= element.clientWidth + 1;
        return fits
          ? []
          : [`${element.tagName} ${element.className}: text ${text.left}..${text.right}, own ${own.left}..${own.right}, box ${around.left}..${around.right}`];
      }),
    };
  }, part);

test.each(['light', 'dark'])('C19 in Persian, a long path stays in its box (%s)', async (theme) => {
  app = await App.start({ dark: theme === 'dark' });
  const shot = async (name: string) => {
    if (!SHOTS) return;
    mkdirSync(SHOTS, { recursive: true });
    await sleep(600);
    await app.screenshot(join(SHOTS, `${theme}-${name}.png`));
  };
  // No space in the path: nothing breaks it by itself.
  const long = `${'x'.repeat(100)}.png`;
  const paths = files(
    [imageObject({ data: '', file: '{photo}' })],
    [long, 'a.png'],
    { 'a.png': png('left') },
    join(app.folder, 'y'.repeat(100), 'z'.repeat(100)),
  );
  await app.click(button(texts.otherLanguage));
  useTexts('fa');
  await waitFor(() => app.count(icon(texts.topBar.new)), 'Persian');
  await open(paths.path);
  await add(app, 'image');
  await waitFor(() => app.count('[role="menu"]'), 'the menu');
  await app.see(texts.settings.onePicture);
  await app.see(texts.settings.fromList);
  await shot('menu');
  await app.press(Key.Escape);
  await waitFor(async () => (await app.count('[role="menu"]')) === 0, 'the menu to close');

  await selectImage();
  await app.see(texts.settings.pictureFile);
  await app.see('که خوانده نمی‌شود');
  await shot('message');
  const onLabel = await outside('zzzzzzzzzz');
  expect(onLabel.found, 'on the label and in the settings').toBe(2);
  expect(onLabel.outside).toEqual([]);
  expect(await app.run(() => document.querySelector('aside')!.scrollWidth - document.querySelector('aside')!.clientWidth)).toBe(0);

  await openList();
  await app.click(button(texts.topBar.print));
  await waitFor(() => app.count('[data-card][data-colour="red"]'), 'the red card');
  await shot('print-window');
  expect((await outside('zzzzzzzzzz')).outside).toEqual([]);
  const overflow = () =>
    app.run((css: string) => {
      const dialog = document.querySelector(css)!;
      return [dialog, ...dialog.querySelectorAll('*')]
        .filter((element) => element.scrollWidth > element.clientWidth + 1 && getComputedStyle(element).overflowX !== 'visible')
        // Cut off with dots on purpose, and what only a screen reader gets.
        .filter((element) => !element.matches('.truncate, .sr-only, input'))
        .map((element) => `${element.tagName} ${element.getAttribute('class')}`);
    }, DIALOG);
  expect(await overflow()).toEqual([]);
  await app.press(Key.Escape);
  await dialogGone(app);

  // The message of a print that stops, when the file goes after the check.
  writeFileSync(join(paths.folder, long), png('top'));
  await readAgain();
  await app.click(button(texts.topBar.print));
  await printOn();
  rmSync(join(paths.folder, long));
  await app.click(SUBMIT);
  await app.see('که خوانده نمی‌شود');
  await shot('print-error');
  const error = await outside('zzzzzzzzzz');
  expect(error.found).toBeGreaterThan(0);
  expect(error.outside).toEqual([]);
  expect(await overflow()).toEqual([]);
  expect(app.printed()).toBeUndefined();
  await app.press(Key.Escape);
  await dialogGone(app);
});

test('C19 in Persian, the error window keeps a long path in its box', async () => {
  app = await App.start();
  const bad = join(app.folder, `${'w'.repeat(200)}.png`);
  writeFileSync(bad, 'this is no picture');
  await app.click(button(texts.otherLanguage));
  useTexts('fa');
  await waitFor(() => app.count(icon(texts.topBar.new)), 'Persian');
  await app.answerDialog('open', bad);
  await add(app, 'image');
  await app.see(texts.files.problem);
  await sleep(600);
  if (SHOTS) await app.screenshot(join(SHOTS, 'error-window.png'));
  const error = await outside('wwwwwwwwww');
  expect(error.found).toBe(1);
  expect(error.outside).toEqual([]);
  expect(
    await app.run((css: string) => {
      const dialog = document.querySelector(css)!;
      return dialog.scrollWidth - dialog.clientWidth;
    }, DIALOG),
  ).toBeLessThanOrEqual(1);
});
