// The printer in the print window: its settings, what the print system says
// about it, and the log of what was printed. `lp` and `lpstat` are the fake
// ones, and the settings and the log are in the folder of the app: see the driver.
//
// The pictures of check C15:
//   SHOTS=/tmp/shots npx vitest run --project app printer -t C15
import { execFileSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync } from 'node:fs';
import { rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { afterEach, describe, expect, test } from 'vitest';
import { useTexts } from '../../src/lib/texts';
import { App, CLI, commandEnvironment, Key, PRINTERS, ROOT, sleep, waitFor } from './driver';
import type { Rect } from './driver';
import { manyProducts, parseJob, typedLabel, writeSample } from './list';
import { add, button, DIALOG, dialogGone, field, icon, newLabel, saveAs, texts } from './ui';

const { print, printed, printer, topBar } = texts;
const [FIRST, SECOND] = PRINTERS;
const HOME_KEY = '\uE011';
const END_KEY = '\uE010';
const SUBMIT = '[role="dialog"] button[type="submit"]';

let app: App;
afterEach(async () => {
  useTexts('en');
  await app?.close();
});

async function start(options: Parameters<typeof App.start>[0] = {}) {
  app = await App.start(options);
}

const settingsFile = () => join(app.folder, 'config/barchasb/printers.json');
const logFile = () => join(app.folder, 'data/barchasb/log.csv');

function writeSettings(content: unknown) {
  mkdirSync(join(app.folder, 'config/barchasb'), { recursive: true });
  writeFileSync(settingsFile(), typeof content === 'string' ? content : JSON.stringify(content));
}

const stored = () => JSON.parse(readFileSync(settingsFile(), 'utf8'));
/** The lines of the log, as the fields of each. No test label has a comma. */
const logged = () =>
  existsSync(logFile())
    ? readFileSync(logFile(), 'utf8').split('\n').filter(Boolean)
    : ([] as string[]);

/** What the fake `lpstat -l -p` answers for a printer from now on. */
function answers(name: string, first: string, alerts: string) {
  const answer = `printer ${name} ${first}\n\tForm mounted:\n\tContent types: any\n\tDescription: ${name}\n\tAlerts: ${alerts}\n\tLocation: \n`;
  writeFileSync(join(app.folder, `state-${name}`), answer);
}
const IDLE = 'is idle.  enabled since Sat Dec 26 04:42:31 2026';
const STOPPED = 'disabled since Sat Dec 26 04:42:31 2026 -';

/** What the `barchasb` command sends for this file, with the settings of the app. */
function byCommand(
  label: string,
  name: string,
  copies: number,
  folder = mkdtempSync(join(app.folder, 'command-')),
): Buffer {
  const env = commandEnvironment(folder);
  if (existsSync(settingsFile())) {
    mkdirSync(join(folder, 'config/barchasb'), { recursive: true });
    copyFileSync(settingsFile(), join(folder, 'config/barchasb/printers.json'));
  }
  execFileSync(CLI, ['print', label, name, String(copies)], { env });
  return readFileSync(join(folder, 'stdin'));
}

/** The words of the start of the job, before the first label. */
const header = (bytes: Buffer) => parseJob(bytes).start;
const forget = () => rmSync(join(app.folder, 'args'), { force: true });

const dialogs = () =>
  app.run(() =>
    [...document.querySelectorAll<HTMLElement>('[role="dialog"]')].map((dialog) => dialog.innerText),
  );
const openDialogs = async (count: number) =>
  waitFor(async () => (await app.count(DIALOG)) === count, `${count} open dialogs`);

const ready = () =>
  waitFor(
    () =>
      app.run(
        (css: string) => document.querySelector<HTMLButtonElement>(css)?.disabled === false,
        SUBMIT,
      ),
    'Print to be on',
    10_000,
  );

async function openPrint() {
  await app.click(button(texts.topBar.print));
  await ready();
}

/** Closes every window. A tooltip can take an Escape of its own. */
async function closeAll() {
  for (let i = 0; i < 6 && (await app.count(DIALOG)); i++) {
    await app.press(Key.Escape);
    await sleep(500);
  }
  await openDialogs(0);
}

/** Presses Print and waits until the window has closed. */
async function send() {
  forget();
  await app.click(SUBMIT);
  await dialogGone(app);
  return app.printed()!.bytes;
}

async function choosePrinter(name: string) {
  await app.click(`[aria-label="${print.printer}"]`);
  await app.click(`[role="option"][data-value="${name}"]`);
  await waitFor(() => app.count(`[aria-label="${texts.printer.title(name)}"]`), 'the other printer');
}

/** The switch beside `text`, and whether it is on. */
const SWITCH = (text: string) => `//label[contains(., "${text}")]//button[@role="switch"]`;
const isOn = (text: string) =>
  app.run((name: string) => {
    const label = [...document.querySelectorAll('label')].find((l) => l.innerText.includes(name))!;
    return label.querySelector('[role="switch"]')!.getAttribute('aria-checked') === 'true';
  }, text);
const darknessThumb = () => `[role="slider"][aria-label="${printer.darkness}"]`;
const darkness = () =>
  app.run((css: string) => {
    const thumb = document.querySelector(css);
    return thumb && Number(thumb.getAttribute('aria-valuenow'));
  }, darknessThumb());
const value = (name: string) => app.value(field(name));
/** Types a number into a field and leaves it. */
async function typeNumber(name: string, text: string) {
  await app.fill(field(name), text);
  await app.press(Key.Tab);
}

/** Opens the settings of the chosen printer, above the print window. */
async function openSettings(name = FIRST) {
  await app.click(icon(texts.printer.title(name)));
  await openDialogs(2);
  await waitFor(() => app.count('[role="switch"]'), 'the settings');
}
async function save() {
  await app.click(`//div[@role="dialog"]//button[normalize-space()="${texts.printer.save}"]`);
  await openDialogs(1);
}

/** A label with one text, saved under `name` in the folder of the app. */
async function savedLabel(name: string) {
  await add(app, 'text');
  const path = join(app.folder, name);
  await saveAs(app, path);
  return path;
}

describe('the settings of a printer', () => {
  test('C9 are saved, shown again, and used for the print of that printer only', async () => {
    await start();
    const label = await savedLabel('set.json');
    await openPrint();
    await openSettings();
    expect(await dialogs()).toContainEqual(expect.stringContaining(printer.title(FIRST)));
    expect(await isOn(printer.darknessAsIs)).toBe(true);
    expect(await isOn(printer.speedAsIs)).toBe(true);
    expect(await darkness()).toBeNull();
    expect([await value(printer.shiftRight), await value(printer.shiftDown)]).toEqual(['0', '0']);

    await app.click(SWITCH(printer.darknessAsIs));
    await waitFor(async () => (await darkness()) === 8, 'darkness 8');
    await app.click(darknessThumb());
    await app.press(Key.Right);
    await app.press(Key.Right);
    await waitFor(async () => (await darkness()) === 10, 'darkness 10: one step each');
    await app.click(SWITCH(printer.speedAsIs));
    expect(await value(printer.speed)).toBe('3');
    await typeNumber(printer.shiftRight, '1');
    await typeNumber(printer.shiftDown, '-2');
    await save();
    const wanted = { darkness: 10, speed: 3, shift_x_mm: 1, shift_y_mm: -2 };
    expect(stored()).toEqual({ [FIRST]: wanted });

    await openSettings();
    expect(await isOn(printer.darknessAsIs)).toBe(false);
    expect(await isOn(printer.speedAsIs)).toBe(false);
    expect(await darkness()).toBe(10);
    expect(await value(printer.speed)).toBe('3');
    expect([await value(printer.shiftRight), await value(printer.shiftDown)]).toEqual(['1', '-2']);
    await app.press(Key.Escape);
    await openDialogs(1);

    await choosePrinter(SECOND);
    await openSettings(SECOND);
    expect(await isOn(printer.darknessAsIs)).toBe(true);
    expect(await isOn(printer.speedAsIs)).toBe(true);
    expect([await value(printer.shiftRight), await value(printer.shiftDown)]).toEqual(['0', '0']);
    await app.press(Key.Escape);
    await openDialogs(1);
    const second = await send();
    expect(header(second)).not.toMatch(/DENSITY|SPEED/);
    expect(second.equals(byCommand(label, SECOND, 1))).toBe(true);
    expect(stored()).toEqual({ [FIRST]: wanted });

    await openPrint();
    await choosePrinter(FIRST);
    const first = await send();
    expect(header(first)).toContain('SET PEEL OFF\r\nDENSITY 10\r\nSPEED 3\r\n');
    expect(first.equals(byCommand(label, FIRST, 1))).toBe(true);
    expect(first.equals(second)).toBe(false);
  });

  test('C9 are used for every label of a list', async () => {
    await start();
    writeSettings({ [FIRST]: { darkness: 4, speed: 1.5, shift_x_mm: -3, shift_y_mm: 2 } });
    const products = manyProducts(3);
    const paths = writeSample(app, products);
    await app.answerDialog('open', paths.label);
    await app.click(icon(topBar.open));
    await app.see('products.json');
    await openPrint();
    const job = parseJob(await send());
    expect(job.start).toContain('DENSITY 4\r\nSPEED 1.5\r\n');
    expect(job.labels).toHaveLength(3);
    products.forEach((product, i) => {
      const file = join(app.folder, `typed-${i}.json`);
      writeFileSync(file, JSON.stringify(typedLabel(product)));
      const [expected] = parseJob(byCommand(file, FIRST, 1)).labels;
      expect(job.labels[i].dots.equals(expected.dots), `row ${i + 1}`).toBe(true);
    });
  });

  test('C17 a .barchasb label prints as the command prints it, and the log has its path', async () => {
    await start();
    writeSettings({ [FIRST]: { darkness: 10, speed: 3, shift_x_mm: 1, shift_y_mm: -2 } });
    // A picture and a text: the two are kept in different parts of the file.
    await add(app, 'text');
    await app.answerDialog('open', join(ROOT, 'app/icons/32x32.png'));
    await add(app, 'image');
    await waitFor(async () => (await app.count('[data-object]')) === 2, 'the picture');
    const label = join(app.folder, 'برچسب قفسه.barchasb');
    await saveAs(app, label);
    expect(readFileSync(label).subarray(0, 2).toString()).toBe('PK');
    // Opened again, as on the next day.
    await newLabel(app);
    await app.answerDialog('open', label);
    await app.click(icon(topBar.open));
    await waitFor(async () => (await app.count('[data-object]')) === 2, 'the label');

    await openPrint();
    const bytes = await send();
    expect(header(bytes)).toContain('DENSITY 10\r\nSPEED 3\r\n');
    const folder = join(app.folder, 'by-command');
    expect(bytes.equals(byCommand(label, FIRST, 1, folder))).toBe(true);
    const commandLog = readFileSync(join(folder, 'data/barchasb/log.csv'), 'utf8');
    for (const line of [logged()[0], commandLog.trim()]) {
      expect(line.split(',').slice(1)).toEqual([FIRST, label, '1', '']);
    }
  });

  test('C10 a broken file is said, nothing is saved and nothing is printed', async () => {
    await start();
    writeSettings('{ broken');
    const message = `The printer settings in ${settingsFile()} are not valid: `;
    await openPrint();
    await app.click(icon(printer.title(FIRST)));
    await openDialogs(2);
    await waitFor(async () => (await dialogs())[1]?.includes(message), 'the message');
    expect(await app.count('[role="dialog"] [role="alert"]')).toBe(1);
    expect(await app.count('[role="switch"]')).toBe(0);
    expect(await app.count(`${DIALOG} button[type="submit"]`)).toBe(1); // Print's own.
    expect((await dialogs())[1]).not.toContain(printer.save);
    await app.press(Key.Enter);
    await app.press(Key.Escape);
    await openDialogs(1);

    await app.click(SUBMIT);
    await app.see(message);
    await sleep(1000);
    expect(app.printed()).toBeUndefined();
    expect(await app.count(DIALOG)).toBe(1);
    expect(readFileSync(settingsFile(), 'utf8')).toBe('{ broken');
    expect(logged()).toEqual([]);
  });

  test('C10 a file that becomes broken while the dialog is open is not written over', async () => {
    await start();
    await openPrint();
    await openSettings();
    writeSettings('{ broken');
    await app.click(`//div[@role="dialog"]//button[normalize-space()="${printer.save}"]`);
    await app.see('are not valid');
    expect(await app.count(DIALOG)).toBe(2);
    expect(readFileSync(settingsFile(), 'utf8')).toBe('{ broken');
  });

  test('the app itself refuses values outside the limits', async () => {
    await start();
    writeSettings({ [FIRST]: { darkness: 5 } });
    const before = readFileSync(settingsFile(), 'utf8');
    for (const [wrong, message] of [
      [{ darkness: 16 }, 'The darkness must be from 0 to 15.'],
      [{ speed: 0.5 }, 'The speed must be from 1 to 14 inches per second.'],
      [{ speed: 14.5 }, 'The speed must be from 1 to 14 inches per second.'],
      [{ shift_x_mm: -10.5 }, 'The shift must be from -10 to 10 mm.'],
      [{ shift_y_mm: 10.5 }, 'The shift must be from -10 to 10 mm.'],
    ] as const) {
      const settings = { shift_x_mm: 0, shift_y_mm: 0, ...wrong };
      const saved = app.invoke('save_printer_settings', { printer: FIRST, settings });
      await expect(saved).rejects.toThrow(message);
    }
    expect(readFileSync(settingsFile(), 'utf8')).toBe(before);
  });

  test('C14 numbers outside the limits become the limit', async () => {
    await start();
    await openPrint();
    await openSettings();
    await app.click(SWITCH(printer.speedAsIs));
    for (const [typed, shown] of [
      ['20', '14'],
      ['0', '1'],
      ['-5', '1'],
      ['abc', '1'],
      ['', '1'],
      ['1.5', '1.5'],
    ]) {
      await typeNumber(printer.speed, typed);
      expect(await value(printer.speed), `speed ${typed}`).toBe(shown);
    }
    for (const name of [printer.shiftRight, printer.shiftDown]) {
      for (const [typed, shown] of [
        ['11', '10'],
        ['-11', '-10'],
        ['99999999', '10'],
        ['۱٫۵', '1.5'],
      ]) {
        await typeNumber(name, typed);
        expect(await value(name), `${name} ${typed}`).toBe(shown);
      }
    }
    await app.click(SWITCH(printer.darknessAsIs));
    await app.click(darknessThumb());
    await app.press(END_KEY);
    await app.press(Key.Right);
    expect(await darkness()).toBe(15);
    await app.press(HOME_KEY);
    await app.press(Key.Left);
    expect(await darkness()).toBe(0);
    await save();
    expect(stored()).toEqual({
      [FIRST]: { darkness: 0, speed: 1.5, shift_x_mm: 1.5, shift_y_mm: 1.5 },
    });

    // Save straight from a field that was not left.
    await openSettings();
    await app.fill(field(printer.speed), '20');
    await save();
    expect(stored()[FIRST].speed).toBe(14);
    await openSettings();
    await app.fill(field(printer.shiftDown), '-11');
    await save();
    expect(stored()[FIRST].shift_y_mm).toBe(-10);

    // Enter in a field keeps what was typed, whether or not it saves.
    await openSettings();
    await app.fill(field(printer.shiftRight), '3');
    await app.press(Key.Enter);
    await sleep(500);
    if ((await app.count(DIALOG)) === 2) await save();
    expect(stored()[FIRST].shift_x_mm).toBe(3);
    expect(app.printed()).toBeUndefined();
  });

  test('C14 Cancel and Escape save nothing and leave the print window open', async () => {
    await start();
    await openPrint();
    const change = async () => {
      await openSettings();
      expect(await isOn(printer.darknessAsIs), 'nothing was kept').toBe(true);
      expect(await value(printer.shiftRight)).toBe('0');
      await app.click(SWITCH(printer.darknessAsIs));
      await app.fill(field(printer.shiftRight), '5');
    };
    await change();
    await app.click(`//div[@role="dialog"]//button[normalize-space()="${printer.cancel}"]`);
    await openDialogs(1);
    await change();
    await app.press(Key.Escape); // The focus is in a field.
    await openDialogs(1);
    await change();
    await app.press(Key.Tab);
    await app.press(Key.Escape);
    await openDialogs(1);
    await openSettings();
    expect(await value(printer.shiftRight)).toBe('0');
    await sleep(500);
    expect(await dialogs()).toHaveLength(2);
    expect((await dialogs())[0]).toContain(print.title);
    expect(existsSync(settingsFile())).toBe(false);
    expect(app.printed()).toBeUndefined();
  });

  test('C14 back to "as in the printer", no darkness and speed are sent', async () => {
    await start();
    writeSettings({
      [FIRST]: { darkness: 12, speed: 5, shift_x_mm: 0.5, shift_y_mm: 0 },
      Elsewhere: { darkness: 1, shift_x_mm: 0, shift_y_mm: 0 },
    });
    await openPrint();
    expect(header(await send())).toContain('DENSITY 12\r\nSPEED 5\r\n');
    await openPrint();
    await openSettings();
    expect(await darkness()).toBe(12);
    await app.click(SWITCH(printer.darknessAsIs));
    await app.click(SWITCH(printer.speedAsIs));
    expect(await darkness()).toBeNull();
    await save();
    // The other printer, which is not there now, keeps its settings.
    expect(stored()).toEqual({
      [FIRST]: { shift_x_mm: 0.5, shift_y_mm: 0 },
      Elsewhere: { darkness: 1, shift_x_mm: 0, shift_y_mm: 0 },
    });
    expect(header(await send())).not.toMatch(/DENSITY|SPEED/);
  });

  test('the darkness slider leaves the undo steps of the label as they were', async () => {
    await start();
    await openPrint();
    await openSettings();
    await app.click(SWITCH(printer.darknessAsIs));
    // A press on the knob without moving it, and a pull.
    await app.click(darknessThumb());
    const at = await app.center(darknessThumb());
    await app.drag(at, { x: at.x + 300, y: at.y });
    expect(await darkness()).toBe(15);
    await app.click(darknessThumb());
    await closeAll();

    await add(app, 'text');
    await add(app, 'qr');
    await app.click(icon(topBar.undo));
    await waitFor(async () => (await app.count('[data-object="qr"]')) === 0, 'the QR code gone');
    expect(await app.count('[data-object="text"]'), 'one undo takes back one step').toBe(1);
  });
});

/** The line with what the print system says, or nothing. */
const line = () =>
  app.run((start: string) => {
    const found = [...document.querySelectorAll<HTMLElement>('[role="dialog"] p')].find((p) =>
      p.innerText.trim().startsWith(start),
    );
    return found ? found.innerText.trim().replace(/\s+/g, ' ') : '';
  }, texts.print.reports);
const says = (words: string, timeout = 6500) =>
  waitFor(
    async () => (await line()) === `${texts.print.reports} ${words}`,
    `the line "${words}"`,
    timeout,
  );
/** Whether the words of the line are marked with a colour. */
const marked = () =>
  app.run((start: string) => {
    const found = [...document.querySelectorAll<HTMLElement>('[role="dialog"] p')].find((p) =>
      p.innerText.trim().startsWith(start),
    )!;
    const colour = getComputedStyle(found.querySelector('span')!).backgroundColor;
    return colour !== 'rgba(0, 0, 0, 0)' && colour !== 'transparent';
  }, texts.print.reports);

describe('what the print system says', () => {
  test('C11 is shown, is asked again, and never stops a print', async () => {
    // The fake `lpstat` answers in French unless it is asked with LC_ALL=C.
    await start({ variables: { LC_ALL: 'fr_FR.UTF-8' } });
    expect(app.env.LC_ALL).toBe('fr_FR.UTF-8');
    answers(FIRST, IDLE, 'media-empty-warning');
    await openPrint();
    await says(`${print.statuses.idle} · No paper`, 3000);
    expect(await marked()).toBe(true);
    await send();

    answers(FIRST, IDLE, 'none');
    await openPrint();
    await says(print.statuses.idle, 3000);
    expect(await marked()).toBe(false);

    const calls = await app.countCalls('printer_state');
    answers(FIRST, STOPPED, 'paused');
    await says(print.statuses.stopped);
    expect(await marked()).toBe(true);
    await ready();
    answers(FIRST, 'now printing Test_printer-12.  enabled since today', 'toner-low-report');
    await says(`${print.statuses.printing} · toner-low`);
    expect(await marked()).toBe(true);
    answers(FIRST, STOPPED, 'media-empty-error door-open-report offline-report paused');
    await says(`${print.statuses.stopped} · No paper · Open · Offline`);
    // Every 5 seconds, not more often.
    expect(await calls()).toBeLessThanOrEqual(4);
    await send();

    // Closed: nobody asks any more.
    const after = await calls();
    await sleep(6500);
    expect(await calls()).toBe(after);
  });

  test('C11 is left out when lpstat fails or is not understood', async () => {
    await start();
    writeFileSync(join(app.folder, 'state-fail'), 'lpstat: Unknown destination');
    await openPrint();
    await sleep(1500);
    expect(await line()).toBe('');
    expect(await app.text()).not.toContain('Unknown destination');
    await send();

    rmSync(join(app.folder, 'state-fail'));
    await openPrint();
    await says(print.statuses.idle, 3000);
    // An answer that is not understood takes the line away again.
    answers(FIRST, 'waits for something.', 'none');
    await waitFor(async () => (await line()) === '', 'no line', 6500);
    await send();
  });

  test('C11 the line is always about the chosen printer', async () => {
    await start();
    answers(FIRST, IDLE, 'none');
    answers(SECOND, STOPPED, 'media-empty-error paused');
    await openPrint();
    await says(print.statuses.idle, 3000);
    await choosePrinter(SECOND);
    await says(`${print.statuses.stopped} · No paper`, 2000);
    await choosePrinter(FIRST);
    await says(print.statuses.idle, 2000);
    await sleep(5500);
    expect(await line()).toBe(`${print.reports} ${print.statuses.idle}`);
  });
});

/** The rows of the table of "Printed so far", as the texts of their cells. */
const table = () =>
  app.run(() =>
    [...document.querySelectorAll('[role="dialog"] tbody tr')].map((row) =>
      [...row.querySelectorAll('td')].map((cell) => cell.innerText.trim()),
    ),
  );
async function openPrinted() {
  await app.click(`//div[@role="dialog"]//button[normalize-space()="${texts.print.printedSoFar}"]`);
  await openDialogs(2);
}
/** Local time as the log writes it. */
const clock = () => new Date().toLocaleString('sv-SE');

describe('the log', () => {
  test('C12 each print is a line, shown with the newest first', async () => {
    await start();
    await openPrint();
    await openPrinted();
    await app.see(printed.nothing);
    await app.see(printed.last);
    await app.press(Key.Escape);
    await openDialogs(1);

    // A label that was never saved.
    await app.fill(`${DIALOG} input`, '2');
    const before = clock();
    await send();
    expect(logged()).toHaveLength(1);
    const label = await savedLabel('shelf.json');
    await openPrint();
    await send();
    const after = clock();

    const lines = logged().map((text) => text.split(','));
    expect(lines.map((fields) => fields.slice(1))).toEqual([
      [FIRST, '', '2', ''],
      [FIRST, label, '1', ''],
    ]);
    for (const [time] of lines) {
      expect(time).toMatch(/^\d{4}-\d\d-\d\d \d\d:\d\d:\d\d$/);
      expect(time >= before && time <= after, `${before} <= ${time} <= ${after}`).toBe(true);
    }

    // A print that fails adds nothing.
    writeFileSync(join(app.folder, 'fail'), 'lp: The printer is on fire.');
    await openPrint();
    await app.click(SUBMIT);
    await app.see('The printer is on fire.');
    expect(logged()).toHaveLength(2);

    await openPrinted();
    await waitFor(async () => (await table()).length === 2, 'two lines');
    expect(await table()).toEqual([
      [lines[1][0], FIRST, 'shelf.json', '1', ''],
      [lines[0][0], FIRST, topBar.untitled, '2', ''],
    ]);
    // The full path is in the tooltip.
    expect(await app.count(`[role="dialog"] tbody [title="${label}"]`)).toBe(1);
    for (const head of [printed.time, printed.printer, printed.label, printed.labels, printed.rows]) {
      expect((await dialogs())[1]).toContain(head);
    }
    await app.press(Key.Escape);
    await openDialogs(1);
    expect((await dialogs())[0]).toContain(print.title);
  });

  test('C12 the rows of a list are in it, and none of its values', async () => {
    await start();
    const products = manyProducts(6).map((product, i) => ({
      ...product,
      copies: i === 1 ? '3' : '1',
    }));
    const paths = writeSample(app, products);
    await app.answerDialog('open', paths.label);
    await app.click(icon(topBar.open));
    await app.see('products.json');
    await openPrint();
    await app.fill(`${DIALOG} input${icon(print.typed)}`, '5, 1-3');
    await waitFor(
      async () => (await app.text()).includes(print.printLabels(6)),
      'six labels',
    );
    await ready();
    const job = parseJob(await send());
    expect(job.labels.reduce((sum, label) => sum + label.copies, 0)).toBe(6);

    const [fields] = logged();
    expect(fields.endsWith(`,${FIRST},${paths.label},6,"1-3, 5"`), fields).toBe(true);
    const file = readFileSync(logFile(), 'utf8');
    for (const product of products) {
      for (const secret of [product.name, product.barcode, String(product.price)]) {
        expect(file).not.toContain(secret);
      }
    }
    await openPrint();
    await openPrinted();
    await waitFor(async () => (await table()).length === 1, 'one line');
    expect((await table())[0].slice(2)).toEqual(['products.json', '6', '1-3, 5']);
  });

  test('C13 a log that cannot be written is said, after the labels are sent', async () => {
    await start();
    mkdirSync(logFile(), { recursive: true });
    await openPrint();
    await app.click(SUBMIT);
    await app.see(print.sent(FIRST));
    await app.see(print.notLogged);
    await app.see(`Could not save ${logFile()}`);
    await sleep(2500);
    expect(await app.count(DIALOG), 'the window stays').toBe(1);
    expect(await app.count('[role="dialog"] [role="alert"]')).toBe(1);
    expect(app.printed()!.bytes.toString('latin1').match(/PRINT 1,/g)).toHaveLength(1);

    // Print is off now, so the same labels are not sent twice.
    forget();
    await app.run((css: string) => document.querySelector<HTMLButtonElement>(css)!.click(), SUBMIT);
    await app.press(Key.Enter);
    await sleep(700);
    expect(app.printed()).toBeUndefined();

    await openPrinted();
    await app.see('Could not read');
    await closeAll();
    // The next print window starts clean.
    await openPrint();
    expect(await app.text()).not.toContain(print.notLogged);
  });

  /** Writes `count` lines, the last one with everything long. */
  function writeLog(count: number) {
    mkdirSync(join(app.folder, 'data/barchasb'), { recursive: true });
    const lines = Array.from(
      { length: count },
      (_, i) => `2026-12-28 10:00:${String(i % 60).padStart(2, '0')},${FIRST},/a/${i}.json,${i + 1},`,
    );
    const rows = Array.from({ length: 300 }, (_, i) => i * 2 + 1).join(', ');
    const long = 'برچسب قیمت فروشگاه مرکزی با نامی بسیار بسیار بلند و طولانی';
    lines.push(
      `2026-12-28 11:00:00,A_printer_with_a_very_long_name_that_goes_on_and_on_and_on_4B_3044TH,/home/x/${long}.json,9999,"${rows}"`,
    );
    writeFileSync(logFile(), `${lines.join('\n')}\n`);
  }

  test('lines of the log that are not a print are left out', async () => {
    await start();
    mkdirSync(join(app.folder, 'data/barchasb'), { recursive: true });
    const good = (labels: number) => `2026-12-28 10:00:00,${FIRST},/a.json,${labels},`;
    const lines = [
      good(1),
      '2026-12-28 10:00:00,P',
      'not a print',
      `2026-12-28 10:00:00,${FIRST},/a.json,many,`,
      good(2),
    ];
    writeFileSync(logFile(), `${lines.join('\n')}\n`);
    const prints = await app.invoke<{ labels: number }[]>('last_printed');
    expect(prints.map((print) => print.labels)).toEqual([2, 1]);
  });

  test('a line that was cut off inside quotes does not hide the later prints', async () => {
    await start();
    mkdirSync(join(app.folder, 'data/barchasb'), { recursive: true });
    const old = `2026-12-28 10:00:00,${FIRST},/a/old.json,7,`;
    writeFileSync(logFile(), `${old}\n2026-12-28 10:00:01,${FIRST},/a/cut.json,6,"1-3\n`);
    for (const copies of ['2', '3']) {
      await openPrint();
      await app.fill(`${DIALOG} input`, copies);
      await ready();
      await send();
    }
    await openPrint();
    await openPrinted();
    await waitFor(async () => (await table()).length >= 3, 'the lines');
    const shown = (await table()).map((cells) => cells.slice(2, 4));
    expect(shown.slice(0, 2)).toEqual([
      [topBar.untitled, '3'],
      [topBar.untitled, '2'],
    ]);
    expect(shown.at(-1)).toEqual(['old.json', '7']);
  });

  test('"Printed so far", opened right after a print, stays open', async () => {
    await start();
    await openPrint();
    await app.click(SUBMIT);
    await app.see(print.sent(FIRST));
    await openPrinted();
    await sleep(2500);
    expect(await app.count(DIALOG)).toBe(2);
    expect(await table()).toHaveLength(1);
  });

  test('a long log shows the last 100 and stays inside the window', async () => {
    await start();
    writeLog(150);
    await openPrint();
    await openPrinted();
    await waitFor(async () => (await table()).length === 100, '100 lines');
    expect((await table())[99][3]).toBe('52');
    const sizes = await app.run(() => {
      const dialog = document.querySelectorAll('[role="dialog"]')[1];
      const box = dialog.getBoundingClientRect();
      const scroller = dialog.querySelector('table')!.parentElement!;
      return {
        inside: box.top >= 0 && box.bottom <= innerHeight && box.left >= 0 && box.right <= innerWidth,
        down: scroller.scrollHeight > scroller.clientHeight,
        sideways: scroller.scrollWidth - scroller.clientWidth,
      };
    });
    expect(sizes).toEqual({ inside: true, down: true, sideways: 0 });
  });

  test('Ctrl+P and then Enter still print, with the two new buttons in the window', async () => {
    await start();
    const press = async () => {
      forget();
      await app.press(Key.Ctrl, 'p');
      await ready();
      await sleep(500);
      await app.press(Key.Enter);
      await app.see(print.sent(FIRST));
      await dialogGone(app);
      expect(app.printed()).toBeDefined();
    };
    await press();
    // Again, now that the printers are known to the window.
    await press();
    // With a list the focus is on the first choice, as before: not on a button
    // that opens another window.
    const paths = writeSample(app, manyProducts(3));
    await app.answerDialog('open', paths.label);
    await app.click(icon(topBar.open));
    await app.see('products.json');
    await app.press(Key.Ctrl, 'p');
    await ready();
    const focused = await app.run(() => document.activeElement!.getAttribute('role'));
    expect(focused).toBe('radio');
    expect(logged()).toHaveLength(2);
  });

  // The pictures of the log for check C15 use the same long lines.
  const { SHOTS } = process.env;
  const LOOKS = ['light', 'dark', 'persian'];

  /** Where the elements are, and whether two of them lie over each other. */
  const overlap = (a: Rect, b: Rect) =>
    a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height;

  describe.each(LOOKS)('C15 %s', (look) => {
    async function startIn(variables = {}) {
      await start({ dark: look === 'dark', variables });
      if (look === 'persian') {
        await app.click(button(texts.otherLanguage));
        useTexts('fa');
        await waitFor(() => app.count(icon(texts.topBar.new)), 'Persian');
      }
    }
    async function shot(name: string) {
      if (!SHOTS) return;
      mkdirSync(SHOTS, { recursive: true });
      await sleep(900);
      await app.screenshot(join(SHOTS, `${look}-${name}.png`));
    }
    const printButton = () => app.rect(SUBMIT);
    const gear = (name: string) => `[aria-label="${texts.printer.title(name)}"]`;
    const heading = () =>
      `//div[@role="dialog"]//button[normalize-space()="${texts.print.printedSoFar}"]`;
    const headingButton = () =>
      app.run((name: string) => {
        const found = [...document.querySelectorAll('[role="dialog"] button')].find(
          (b) => b.textContent!.trim() === name,
        )!;
        const box = found.getBoundingClientRect();
        return { x: box.x, y: box.y, width: box.width, height: box.height };
      }, texts.print.printedSoFar);
    /** Everything in the first dialog lies inside it. */
    const spills = () =>
      app.run(() => {
        const dialog = document.querySelector('[role="dialog"]')!;
        const outer = dialog.getBoundingClientRect();
        return [...dialog.querySelectorAll<HTMLElement>('form button, form p, form input, form label')]
          .filter((element) => !element.closest('section, [data-card]'))
          .filter((element) => {
            const box = element.getBoundingClientRect();
            return box.width > 0 && (box.left < outer.left - 1 || box.right > outer.right + 1);
          })
          .map((element) => element.outerHTML.slice(0, 120));
      });

    /** The line comes late: Print must be where it was before. */
    async function stateArrives(name: string) {
      writeFileSync(join(app.folder, 'state-fail'), 'lpstat: not yet');
      await app.click(button(texts.topBar.print));
      await ready();
      await sleep(900);
      const before = await printButton();
      expect(await line()).toBe('');
      answers(FIRST, STOPPED, 'media-empty-error paused');
      rmSync(join(app.folder, 'state-fail'));
      await says(
        `${texts.print.statuses.stopped} · ${texts.print.alerts['media-empty']}`,
        7000,
      );
      await sleep(300);
      expect(await printButton(), `Print moved, ${name}`).toEqual(before);
    }

    test('the print window, the settings and the log without a list', async () => {
      await startIn();
      writeLog(3);
      await stateArrives('without a list');
      expect(await spills()).toEqual([]);
      const close = await app.rect('[role="dialog"] [data-slot="dialog-close"]');
      expect(overlap(await headingButton(), close), 'the heading button under the X').toBe(false);
      await shot('print-stopped');
      await app.click(gear(FIRST));
      await openDialogs(2);
      await waitFor(() => app.count('[role="switch"]'), 'the settings');
      await shot('settings-as-is');
      await app.click(SWITCH(texts.printer.darknessAsIs));
      await app.click(SWITCH(texts.printer.speedAsIs));
      await shot('settings');
      await app.press(Key.Escape);
      await openDialogs(1);
      await app.click(heading());
      await openDialogs(2);
      await waitFor(async () => (await table()).length === 4, 'the log');
      await shot('log');
      if (look === 'persian') {
        const shown = (await table()).flat().join(' ');
        expect(shown).toContain('۱۴۰۵');
        expect((await table())[0][3]).toBe('۹۹۹۹');
        expect((await table())[1][3]).toBe('۳');
        const shownWords = (await dialogs())[1];
        for (const text of [printed.title, printed.last, printed.time, printed.rows]) {
          expect(shownWords).not.toContain(text);
        }
      }
    });

    test('the print window with a list', async () => {
      await startIn();
      const paths = writeSample(app, manyProducts(4));
      await app.answerDialog('open', paths.label);
      await app.click(icon(texts.topBar.open));
      await app.see('products.json');
      await stateArrives('with a list');
      expect(await spills()).toEqual([]);
      await shot('print-list-stopped');
      answers(FIRST, IDLE, 'none');
      await says(texts.print.statuses.idle);
      await shot('print-list');
    });

    test('a very long printer name pushes nothing out', async () => {
      const long = `Label_printer_of_the_shop_${'very_long_'.repeat(8)}end`;
      await startIn({ FAKE_LPSTAT_PRINTERS: long });
      answers(long, IDLE, 'media-empty-error door-open-report offline-report connecting-to-device');
      await app.click(button(texts.topBar.print));
      await ready();
      await sleep(900);
      expect(await spills()).toEqual([]);
      await shot('long-name');
      await app.click(gear(long));
      await openDialogs(2);
      await waitFor(() => app.count('[role="switch"]'), 'the settings');
      await shot('long-name-settings');
      const wide = await app.run(() => {
        const dialog = document.querySelectorAll('[role="dialog"]')[1];
        return dialog.scrollWidth - dialog.clientWidth;
      });
      expect(wide, 'wider than the dialog').toBe(0);
    });
  });

  test('C8 the messages of the printer and of the log are in Persian', async () => {
    await start();
    await app.click(button(texts.otherLanguage));
    useTexts('fa');
    await waitFor(() => app.count(icon(texts.topBar.new)), 'Persian');
    mkdirSync(logFile(), { recursive: true });
    await openPrint();
    await app.click(SUBMIT);
    await app.see(texts.print.notLogged);
    const alert = await app.run(
      () => document.querySelector<HTMLElement>('[role="dialog"] [role="alert"]')!.innerText,
    );
    expect(alert).toContain('ذخیره نشد');
    expect(alert).not.toContain('Could not save');
    await app.click(`//div[@role="dialog"]//button[normalize-space()="${texts.print.printedSoFar}"]`);
    await openDialogs(2);
    await waitFor(async () => (await dialogs())[1].includes('خوانده نشد'), 'the message');
    await app.press(Key.Escape);
    await openDialogs(1);

    writeSettings({ [FIRST]: { darkness: 16 } });
    await app.click(icon(texts.printer.title(FIRST)));
    await openDialogs(2);
    await waitFor(async () => (await dialogs())[1].includes('پررنگی باید'), 'the message');
    const message = (await dialogs())[1];
    expect(message).toContain('تنظیمات چاپگرها در');
    expect(message).not.toMatch(/darkness|not valid/);
  });
});
