// Makes the pictures of the page on GitHub Pages (`site/images`), in both
// languages. Skipped unless asked:
//   nix shell nixpkgs#{wlr-randr,wf-recorder,ffmpeg,gifsicle}
//   SITE=1 npx vitest run --project app site.test
// Run it again when the window looks different.
import { execFileSync, spawn } from 'node:child_process';
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterEach, test } from 'vitest';
import { useTexts, type LanguageCode } from '../../src/lib/texts';
import { App, CLI, Key, ROOT, sleep, waitFor, type Point } from './driver';
import { persianDigits, price as shownPrice } from './list';
import { button, DIALOG, dialogGone, EMPTY, icon, object, saveAs, texts } from './ui';

const { SITE } = process.env;
const IMAGES = join(ROOT, 'site/images');
const SAMPLE = join(ROOT, 'tests/data/site');

type Size = { width: number; height: number };
/** Sizes of the window, in pixels of the page. The pictures have twice as many. */
const BIG = { width: 1280, height: 800 };
const MEDIUM = { width: 1120, height: 640 };
const SMALL = { width: 960, height: 620 };
/** Two labels fit beside each other in the print window. */
const PRINT = { width: 1010, height: 720 };
const SHARP = 2;
/** The parts of the window beside the label: see `App.svelte`. */
const TOP = 48;
const SETTINGS = 288;

afterEach(() => useTexts('en'));

const run = (program: string, ...args: string[]) =>
  execFileSync(program, args, { stdio: ['ignore', 'ignore', 'inherit'] });

type Options = { size: Size; dark?: boolean; motion?: boolean };

/** Starts the app in a window of this size, in this language. */
async function start(code: LanguageCode, { size, dark = false, motion = true }: Options) {
  const variables = { GDK_SCALE: String(SHARP), FAKE_LPSTAT_PRINTERS: 'Label_printer' };
  const app = await App.start({ dark, motion, variables });
  const mode = `${size.width * SHARP}x${size.height * SHARP}`;
  execFileSync('wlr-randr', ['--output', 'HEADLESS-1', '--custom-mode', mode], { env: app.env });
  await waitFor(() => app.run((width: number) => innerWidth === width, size.width), 'the size');
  if (code === 'fa') {
    await app.click(button(texts.otherLanguage));
    useTexts('fa');
  }
  return app;
}

/** Opens the coffee label. `change` can take something away from it first. */
async function openCoffee(app: App, code: LanguageCode, change = (_label: any) => {}) {
  const folder = mkdtempSync(join(app.folder, 'coffee-'));
  for (const name of ['bean.svg', `coffee.${code}.csv`]) {
    copyFileSync(join(SAMPLE, name), join(folder, name.replace(`.${code}`, '')));
  }
  const label = JSON.parse(readFileSync(join(SAMPLE, `coffee.${code}.json`), 'utf8'));
  label.list.file = 'coffee.csv';
  change(label);
  const file = join(folder, 'coffee.json');
  writeFileSync(file, JSON.stringify(label));
  await app.answerDialog('open', file);
  await app.click(icon(texts.topBar.open));
  await waitFor(() => app.count('[data-object]'), 'the label');
  await saveAs(app, join(folder, 'coffee.barchasb'));
}

const openList = (app: App) => app.click(`button[title="${texts.topBar.listHint}"]`);

/** Saves what the window shows as a WebP picture. */
async function shot(app: App, name: string) {
  await sleep(1200);
  const png = join(app.folder, 'shot.png');
  await app.screenshot(png);
  run('ffmpeg', '-v', 'error', '-y', '-i', png, '-quality', '88', join(IMAGES, `${name}.webp`));
}

// ---- Films ----

/** How wide the films are, in pixels. The page shows them half as wide. */
const FILM_WIDTH = 1280;

/** Where the pointer is. */
let pointer: Point = { x: 0, y: 0 };

/** Draws a pointer into the window, at `at`: the hidden screen has none. */
async function showPointer(app: App, at: Point) {
  pointer = at;
  // Also the real one, so that no button is still under it.
  await app.moveTo(at);
  await app.run(
    (x: number, y: number) => {
      const make = (name: string, attributes: object) => {
        const element = document.createElementNS('http://www.w3.org/2000/svg', name);
        for (const [key, value] of Object.entries(attributes)) element.setAttribute(key, value);
        return element;
      };
      const arrow = make('svg', { width: 24, height: 24, viewBox: '0 0 24 24' });
      arrow.append(
        make('path', {
          d: 'M3 2L3 19L7.6 15L10.6 21.6L13.8 20.2L10.8 13.8L17 13.4Z',
          fill: '#111',
          stroke: '#fff',
          'stroke-width': 1.6,
          'stroke-linejoin': 'round',
        }),
      );
      const place = (x: number, y: number) => (arrow.style.translate = `${x - 3}px ${y - 2}px`);
      Object.assign(arrow.style, {
        position: 'fixed',
        left: '0',
        top: '0',
        zIndex: '2147483647',
        pointerEvents: 'none',
        transformOrigin: '3px 2px',
        transition: 'scale 120ms',
      });
      place(x, y);
      document.documentElement.append(arrow);
      addEventListener('pointermove', (event) => place(event.clientX, event.clientY), true);
      addEventListener('pointerdown', () => (arrow.style.scale = '0.8'), true);
      addEventListener('pointerup', () => (arrow.style.scale = '1'), true);
    },
    pointer.x,
    pointer.y,
  );
}

/** Moves the pointer like a hand: slowly, fast, slowly. With `press` it drags. */
async function glide(app: App, to: Point, { press = false, time = 550 } = {}) {
  const from = pointer;
  const steps = Math.round(time / 16);
  const move = (part: number, duration = 16) => {
    const eased = part < 0.5 ? 4 * part ** 3 : 1 - (2 - 2 * part) ** 3 / 2;
    return {
      type: 'pointerMove',
      x: Math.round(from.x + (to.x - from.x) * eased),
      y: Math.round(from.y + (to.y - from.y) * eased),
      duration,
    };
  };
  const moves = Array.from({ length: steps }, (_, i) => move((i + 1) / steps));
  const wait = { type: 'pause', duration: 180 };
  const actions = press
    ? // The driver forgets the place of the mouse between two orders.
      [move(0, 0), { type: 'pointerDown', button: 0 }, wait, ...moves, wait, { type: 'pointerUp', button: 0 }]
    : moves;
  await app['actions']({
    type: 'pointer',
    id: 'mouse',
    parameters: { pointerType: 'mouse' },
    actions,
  });
  pointer = to;
}

/** Goes to an element and clicks it. */
async function press(app: App, selector: string) {
  await glide(app, await middle(app, selector));
  await sleep(120);
  await app.clickAt(pointer);
}

/** The middle of what the CSS selector or XPath finds. */
async function middle(app: App, selector: string): Promise<Point> {
  return waitFor(
    () =>
      app.run((find: string) => {
        const found = find.startsWith('//')
          ? document.evaluate(find, document, null, XPathResult.FIRST_ORDERED_NODE_TYPE).singleNodeValue
          : document.querySelector(find);
        if (!found) return null;
        const box = (found as Element).getBoundingClientRect();
        return { x: box.x + box.width / 2, y: box.y + box.height / 2 };
      }, selector),
    selector,
  );
}

/** Types like a person. */
async function typeSlowly(app: App, text: string) {
  for (const letter of text) {
    await app.press(letter);
    await sleep(90);
  }
}

/**
 * Films this part of the window while `act` runs, and saves a GIF and its last
 * picture. The last picture is for people who want no movement.
 */
async function film(app: App, name: string, part: Point & Size, act: () => Promise<void>) {
  await showPointer(app, { x: part.x + part.width / 2, y: part.y + part.height * 0.62 });
  await sleep(900);
  const video = join(app.folder, 'film.mkv');
  const recorder = spawn(
    'wf-recorder',
    ['-y', '-D', '-r', '30', '-c', 'libx264rgb', '-p', 'crf=0', '-p', 'preset=ultrafast', '-f', video],
    { env: { ...app.env, PATH: process.env.PATH }, stdio: 'ignore' },
  );
  const ended = new Promise((resolve) => recorder.on('close', resolve));
  await sleep(900);
  await act();
  await sleep(1600);
  recorder.kill('SIGINT');
  await ended;

  const gif = join(IMAGES, `${name}.gif`);
  const [width, height, x, y] = [part.width, part.height, part.x, part.y].map((side) => side * SHARP);
  const scale = `crop=${width}:${height}:${x}:${y},scale=${FILM_WIDTH}:-2:flags=lanczos`;
  const colours = 'split[a][b];[a]palettegen=max_colors=128:stats_mode=full[p];[b][p]paletteuse=dither=none';
  run('ffmpeg', '-v', 'error', '-y', '-i', video, '-vf', `fps=15,${scale},${colours}`, gif);
  run('gifsicle', '-b', '-O3', '--lossy=30', gif);
  run('ffmpeg', '-v', 'error', '-y', '-sseof', '-0.3', '-i', video, '-frames:v', '1', '-vf', scale,
    '-quality', '85', join(IMAGES, `${name}.webp`));
}

/** The part of a medium window with the tools, the label and the list. */
const withoutSettings = (code: LanguageCode) => ({
  x: code === 'fa' ? SETTINGS : 0,
  y: TOP,
  width: MEDIUM.width - SETTINGS,
  height: MEDIUM.height - TOP,
});

const LANGUAGES: LanguageCode[] = ['en', 'fa'];
/** Every picture has an app of its own, so one can be made alone with `-t`. */
function picture(name: string, make: (code: LanguageCode) => Promise<void>) {
  test.runIf(SITE).each(LANGUAGES)(`${name}, %s`, { timeout: 60_000 }, async (code) => {
    mkdirSync(join(IMAGES, code), { recursive: true });
    await make(code);
  });
}

/** Starts the app, and closes it at the end in any case. */
async function withApp(code: LanguageCode, options: Options, act: (app: App) => Promise<void>) {
  const app = await start(code, options);
  try {
    await act(app);
  } finally {
    await app.close();
  }
}

for (const dark of [false, true]) {
  const look = dark ? 'dark' : 'light';
  picture(`editor ${look}`, (code) =>
    withApp(code, { size: BIG, dark, motion: false }, async (app) => {
      await openCoffee(app, code);
      await openList(app);
      await sleep(600);
      await app.clickAt(await app.center(object('text')));
      await shot(app, `${code}/editor-${look}`);
      // What other sites show beside a link to the page. Not all of them know WebP.
      if (!dark) {
        const from = join(IMAGES, `${code}/editor-light.webp`);
        const top = 'crop=iw:iw*630/1200:0:0,scale=1200:630:flags=lanczos';
        run('ffmpeg', '-v', 'error', '-y', '-i', from, '-vf', top, '-q:v', '3', join(IMAGES, `${code}/social.jpg`));
      }
    }),
  );
}

picture('film of a new label', (code) =>
  withApp(code, { size: SMALL }, async (app) => {
    await film(app, `${code}/new`, { x: 0, y: 0, ...SMALL }, async () => {
      await press(app, icon(texts.topBar.new));
      await waitFor(() => app.count(EMPTY), 'the window for a new label');
      await sleep(1300);
      const card = (name: string) => `//*[@role="dialog"]//button[.//*[normalize-space()="${name}"]]`;
      await glide(app, await middle(app, card(texts.newLabel.designs['price-tag'])));
      await sleep(500);
      await press(app, card(texts.newLabel.designs.food));
      await dialogGone(app);
      await sleep(700);
    });
  }),
);

picture('film of drawing', (code) =>
  withApp(code, { size: MEDIUM }, async (app) => {
    // The film adds the QR code. The text beside it is not needed.
    await openCoffee(app, code, (label) => {
      label.objects = label.objects.filter(
        ({ type, y_mm }: any) => type !== 'qr' && !(type === 'text' && y_mm > 44 && y_mm < 47.5),
      );
    });
    await film(app, `${code}/draw`, withoutSettings(code), async () => {
      await press(app, icon(texts.addBar('qr')));
      await sleep(900);
      const label = await app.rect('[data-label]');
      const mm = label.width / 100;
      const qr = await app.rect(object('qr'));
      // Smaller first, from its corner, then into the free place.
      const size = 12 * mm;
      await glide(app, { x: qr.x + qr.width, y: qr.y + qr.height });
      await glide(app, { x: qr.x + size, y: qr.y + size }, { press: true, time: 700 });
      await sleep(500);
      await glide(app, { x: qr.x + size / 2, y: qr.y + size / 2 });
      const x = code === 'fa' ? 5 + 6 : 95 - 6;
      await glide(app, { x: label.x + x * mm, y: label.y + 51 * mm }, { press: true, time: 1100 });
      await sleep(500);
    });
  }),
);

picture('film of a list', (code) =>
  withApp(code, { size: MEDIUM }, async (app) => {
    await openCoffee(app, code);
    await openList(app);
    await sleep(900);
    await film(app, `${code}/list`, withoutSettings(code), async () => {
      const next = icon(texts.pager.next);
      await press(app, next);
      await sleep(800);
      await app.clickAt(pointer);
      await sleep(900);
      await press(app, `[data-list] ${icon(texts.list.cell('price', 3))}`);
      await sleep(300);
      await app.press(Key.Ctrl, 'a');
      // The label follows every key. No Enter: it would go to the next row.
      await glide(app, { x: pointer.x + 40, y: pointer.y + 45 }, { time: 300 });
      await typeSlowly(app, code === 'fa' ? '1050000' : '18.5');
      await sleep(1200);
    });
  }),
);

picture('film of the print window', (code) =>
  withApp(code, { size: PRINT }, async (app) => {
    await openCoffee(app, code);
    await film(app, `${code}/print`, { x: 0, y: 0, ...PRINT }, async () => {
      await press(app, button(texts.topBar.print));
      await waitFor(() => app.count(DIALOG), 'the print window');
      await sleep(1700);
      await press(app, button(texts.print.filterProblems(1)));
      await sleep(1500);
      await press(app, button(texts.print.filterAll(8)));
      await sleep(600);
    });
  }),
);

/** Saves a label as it is printed, drawn by the `barchasb` command. */
function printed(label: object, name: string) {
  const folder = mkdtempSync(join(tmpdir(), 'barchasb-label-'));
  try {
    const file = join(folder, 'label.json');
    writeFileSync(file, JSON.stringify(label));
    run(CLI, 'preview', file, join(IMAGES, `${name}.png`));
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

/** Puts these values into the label: the command fills nothing in. */
function filled(label: any, values: Record<string, string>) {
  const { columns: _columns, list: _list, ...rest } = label;
  const text = JSON.stringify(rest).replace(/\{([^{}"]+)\}/g, (_, name) => {
    if (!values[name]) throw new Error(`no value for ${name}`);
    return values[name];
  });
  return JSON.parse(text);
}

picture('ready-made designs', async (code) => {
  const dates =
    code === 'fa'
      ? { today: '۱۴۰۵/۱۰/۰۸', انقضا: '۱۴۰۶/۰۴/۰۸' }
      : { today: '2026-12-29', best_before: '2027-06-29' };
  for (const name of ['price-tag', 'shelf-label', 'food', 'address', 'asset-tag', 'box-label']) {
    const label = JSON.parse(readFileSync(join(ROOT, `designs/${name}.${code}.json`), 'utf8'));
    printed(filled(label, dates), `${code}/${name}`);
  }
});

picture('coffee labels of the roll', async (code) => {
  const label = JSON.parse(readFileSync(join(SAMPLE, `coffee.${code}.json`), 'utf8'));
  // A picture in the label itself: without a list, no file can be named.
  const bean = readFileSync(join(SAMPLE, 'bean.svg')).toString('base64');
  for (const object of label.objects) {
    if (object.type === 'image') {
      delete object.file;
      object.data = bean;
    }
  }
  const [, ...rows] = readFileSync(join(SAMPLE, `coffee.${code}.csv`), 'utf8').trim().split('\n');
  for (const row of [1, 2, 3]) {
    const [name, notes, weight, price, barcode] = rows[row - 1]
      .match(/"[^"]*"|[^,]+/g)!
      .map((value) => value.replaceAll('"', ''));
    const values =
      code === 'fa'
        ? { price: shownPrice(Number(price)), weight: persianDigits(weight), best_before: '۱۴۰۶/۰۷/۰۸' }
        : { price: Number(price).toFixed(2), weight, best_before: '2027-09-29' };
    printed(filled(label, { name, notes, barcode, ...values }), `${code}/coffee-${row}`);
  }
});
