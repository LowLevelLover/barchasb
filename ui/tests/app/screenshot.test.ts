// Takes pictures of the window, for people to look at. Skipped unless asked:
//   SHOTS=/tmp/shots npx vitest run --project app screenshot
// The pictures of the window for a new label set the size of the hidden screen
// with `wlr-randr`, which must be in PATH (`nix shell nixpkgs#wlr-randr`).
import { execFileSync } from 'node:child_process';
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { afterEach, test } from 'vitest';
import { useTexts } from '../../src/lib/texts';
import { App, Key, ROOT, sleep, waitFor } from './driver';
import { manyProducts, writeSample, type Product } from './list';
import { add, button, DIALOG, dialogGone, field, icon, newWindow, object } from './ui';
import { saveMenu, setNumber, texts } from './ui';

const { SHOTS } = process.env;
const LOOKS = ['light', 'dark', 'persian'];

/** Starts the app in one of the looks. The tests then look for its texts. */
async function start(look: string): Promise<App> {
  const app = await App.start({ dark: look === 'dark' });
  if (look === 'persian') {
    await app.click(button(texts.otherLanguage));
    useTexts('fa');
  }
  return app;
}
afterEach(() => useTexts('en'));

test.runIf(SHOTS).each(LOOKS)(
  'screenshots of the window, %s',
  async (look) => {
    mkdirSync(SHOTS!, { recursive: true });
    const app = await start(look);
    const shot = async (name: string) => {
      await sleep(800);
      await app.screenshot(join(SHOTS!, `${look}-${name}.png`));
    };
    try {
      await app.answerDialog('open', join(ROOT, 'examples/all-objects.json'));
      await app.click(icon(texts.topBar.open));
      await shot('label');
      for (const name of ['turned-once', 'turned-twice', 'turned-three-times']) {
        await app.click(button(texts.settings.turnLabel));
        await shot(name);
      }
      await app.click(button(texts.settings.turnLabel));
      await app.clickAt(await app.center(object('text')));
      await shot('text-selected');

      const qr = await app.center(object('qr'));
      const to = { x: qr.x - 60, y: qr.y - 25 };
      await app.hold(qr, to);
      await shot('dragging');
      await app.release();
      await app.click(icon(texts.topBar.undo));

      const { x, y, width, height } = await app.rect('[data-label]');
      await app.hold({ x: x - 20, y: y - 20 }, { x: x + width * 0.82, y: y + height * 0.92 });
      await shot('selecting');
      await app.release();
      await shot('several-selected');
      await app.press(Key.Escape);
      for (let i = 0; i < 3; i++) await app.ctrlWheel(qr, -300);
      await shot('zoomed');
      await app.press(Key.Ctrl, '0');
      await add(app, 'code128');
      await app.fill(field(texts.settings.data), '');
      await shot('broken-object');
      await app.click(button(texts.topBar.print));
      await shot('print');
      await app.press(Key.Escape);
      await app.click(icon(texts.topBar.new));
      await shot('unsaved');
    } finally {
      await app.close();
    }
  },
);

test.runIf(SHOTS).each(LOOKS)(
  'screenshots of the settings of a text, %s',
  async (look) => {
    mkdirSync(SHOTS!, { recursive: true });
    const app = await start(look);
    /** The panel from its top, and scrolled to its end. */
    const shots = async (name: string) => {
      for (const [part, end] of [
        ['top', false],
        ['end', true],
      ] as const) {
        await app.run((down: boolean) => {
          for (const element of document.querySelectorAll('aside, aside *')) {
            element.scrollTop = down ? element.scrollHeight : 0;
          }
        }, end);
        await sleep(800);
        await app.screenshot(join(SHOTS!, `${look}-${name}-${part}.png`));
      }
    };
    try {
      const { settings } = texts;
      await add(app, 'text');
      await app.fill('textarea', 'زعفران قائنات Saffron');
      await app.press(Key.Tab);
      await shots('text-settings');
      await app.click(icon(settings.italic));
      await app.click(icon(settings.underline));
      // “Only with Enter” is the longest word of the buttons.
      await app.click(button(settings.wrapNone));
      await app.click(button(settings.black));
      await shots('text-white-on-black');
    } finally {
      await app.close();
    }
  },
);

/** Eight products: row 4 has a long name, row 6 a short barcode, row 8 a long weight. */
function eightProducts(): Product[] {
  const names = [
    'زعفران قائنات',
    'پسته اکبری',
    'چای لاهیجان',
    'زعفران سرگل ممتاز صادراتی قائنات در جعبه خاتم',
    'خرما مضافتی بم',
    'گلاب قمصر کاشان',
    'عسل گون خوانسار',
    'برنج هاشمی گیلان',
  ];
  return manyProducts(names.length).map((product, i) => ({
    ...product,
    name: names[i],
    barcode: i === 5 ? '20000000006' : product.barcode,
    weight: i === 7 ? '10 کیلوگرم خالص در کیسه' : '500 گرم',
    copies: i === 3 ? '2' : i === 7 ? '3' : '1',
  }));
}

test.runIf(SHOTS).each(LOOKS)(
  'screenshots of the list and the print window, %s',
  async (look) => {
    mkdirSync(SHOTS!, { recursive: true });
    const app = await start(look);
    const shot = async (name: string) => {
      await sleep(1500);
      await app.screenshot(join(SHOTS!, `${look}-${name}.png`));
    };
    try {
      const paths = writeSample(app, eightProducts());
      await app.answerDialog('open', paths.label);
      await app.click(icon(texts.topBar.open));
      await app.click(`button[title="${texts.topBar.listHint}"]`);
      await app.clickAt(await app.center(object('text')));
      await shot('list');
      await app.click(`[data-list] ${icon(texts.list.cell('price', 1))}`);
      await shot('list-editing');
      await app.press(Key.Escape);
      await app.click(`[data-list] ${icon(texts.list.fill)}`);
      await shot('list-full');
      await app.click(`[data-list] ${icon(texts.list.back)}`);
      await app.click(`[data-list] [role="columnheader"] ${icon(texts.list.settings('price'))}`);
      await shot('column-number');
      await app.press(Key.Escape);
      await app.click(`//section[@data-list]//button[normalize-space()="${texts.list.column}"]`);
      await shot('column-new');
      await app.press(Key.Escape);
      await app.click(button(texts.topBar.print));
      await shot('print');
      await app.press(Key.Escape);
    } finally {
      await app.close();
    }
  },
);

/** Gives the hidden screen, and with it the window, this size. */
async function resize(app: App, width: number, height: number) {
  execFileSync('wlr-randr', ['--output', 'HEADLESS-1', '--custom-mode', `${width}x${height}`], {
    env: app.env,
  });
  await waitFor(
    () => app.run((w: number, h: number) => innerWidth === w && innerHeight === h, width, height),
    `a window of ${width} x ${height}`,
  );
}

test.runIf(SHOTS).each(LOOKS)(
  'screenshots of the window for a new label, %s',
  async (look) => {
    mkdirSync(SHOTS!, { recursive: true });
    const app = await start(look);
    const shot = async (name: string) => {
      await sleep(1500);
      await app.screenshot(join(SHOTS!, `${look}-${name}.png`));
    };
    const openNew = async () => {
      await app.click(icon(texts.topBar.new));
      await waitFor(() => app.count(DIALOG), 'a dialog');
      if (!(await app.count(`${DIALOG} form`))) await app.click(button(texts.unsaved.discard));
      await newWindow(app);
    };
    const close = async () => {
      await app.press(Key.Escape);
      await dialogGone(app);
    };
    const giveName = async (name: string) => {
      await app.fill(`${DIALOG} input`, name);
      await app.click(`//*[@role="dialog"]//button[normalize-space()="${texts.naming.save}"]`);
      await dialogGone(app);
    };
    try {
      await resize(app, 1280, 800);
      // As at the first start, with nothing of the user.
      await openNew();
      await shot('new-label-first');
      await resize(app, 940, 600);
      await shot('new-label-first-940');
      await close();
      await resize(app, 1280, 800);

      const persian = look === 'persian';
      for (const [name, width] of [
        [persian ? 'رول مغازه' : 'Shop roll', '80'],
        [persian ? 'برچسب‌های کوچک انبار پشتی، قفسهٔ دوم' : 'Small labels of the back room, second shelf', '40'],
      ]) {
        await setNumber(app, texts.settings.width, width);
        await app.click(button(texts.settings.saveSize));
        await giveName(name);
      }
      await app.click(button(texts.settings.saveSize));
      await app.fill(`${DIALOG} input`, persian ? 'رول مغازه' : 'Shop roll');
      await shot('name-size');
      await close();

      await add(app, 'text');
      await add(app, 'qr');
      for (const name of persian
        ? ['قیمت زعفران', 'برچسب ارسال برای مشتریان همیشگی فروشگاه']
        : ['Saffron price', 'Shipping label for the regular customers']) {
        await saveMenu(app, texts.topBar.saveAsDesign);
        await giveName(name);
      }
      await app.click(icon(texts.topBar.saveAs));
      await shot('save-as-menu');
      await app.press(Key.Escape);
      await saveMenu(app, texts.topBar.saveAsDesign);
      await waitFor(() => app.count(`${DIALOG} input`), 'the window for a name');
      await shot('name-design-empty');
      await app.fill(`${DIALOG} input`, persian ? 'قیمت زعفران' : 'Saffron price');
      await shot('name-design-taken');
      await close();
      await app.press(Key.Escape);
      await shot('label-settings');

      writeFileSync(join(app.folder, 'data/barchasb/designs/rubbish.barchasb'), 'rubbish');
      await openNew();
      await shot('new-label');
      await resize(app, 940, 600);
      await shot('new-label-940');
      // The designs from their end.
      await app.run(() => {
        for (const element of document.querySelectorAll('[role="dialog"] *')) {
          element.scrollTop = element.scrollHeight;
        }
      });
      await shot('new-label-940-end');
      await resize(app, 1280, 800);
      await app.click(icon(texts.newLabel.deleteDesign('rubbish')));
      await shot('delete-design');
    } finally {
      await app.close();
    }
  },
);
