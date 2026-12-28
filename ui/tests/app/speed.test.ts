// A long list must not make the window slow: typing on the label, dragging, and
// opening and scrolling the list. The numbers are printed for people to read.
import { mkdtempSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { afterEach, expect, test } from 'vitest';
import { App, Key, ROOT, sleep, waitFor, type Point } from './driver';
import { manyProducts, writeSample } from './list';
import { centerWhenStill, icon, object, texts } from './ui';

const { list, print, topBar } = texts;

let app: App;
afterEach(() => app.close());

/** Opens the label with a list of this many products and shows the list. Gives
    how long that took, in milliseconds. */
async function open(rows: number, more: object = {}) {
  // With the animations, as the user has it.
  app = await App.start({ motion: true });
  const paths = writeSample(app, manyProducts(rows), more);
  await app.answerDialog('open', paths.label);
  await app.click(`button[title="${topBar.listHint}"]`);
  const start = Date.now();
  await app.click(icon(topBar.open));
  await waitFor(() => app.count('[data-list] [data-row]'), 'the rows', 30_000);
  return Date.now() - start;
}

/** From the input event to the drawn picture and one frame, 20 times. */
const typing = (app: App, pause: number) =>
  app.run(async (pause: number) => {
    const area = document.querySelector('textarea')!;
    area.focus();
    let drawn: (() => void) | undefined;
    const original = CanvasRenderingContext2D.prototype.drawImage;
    CanvasRenderingContext2D.prototype.drawImage = function (this: any, ...args: any[]) {
      (original as any).apply(this, args);
      drawn?.();
    } as any;
    const times: number[] = [];
    let value = '';
    for (let i = 0; i < 20; i++) {
      value += i % 5 === 4 ? ' ' : 'a';
      const done = new Promise<void>((resolve) => (drawn = resolve));
      const start = performance.now();
      area.value = value;
      area.dispatchEvent(new Event('input', { bubbles: true }));
      await done;
      await new Promise((resolve) => requestAnimationFrame(resolve));
      times.push(Math.round(performance.now() - start));
      await new Promise((resolve) => setTimeout(resolve, pause));
    }
    CanvasRenderingContext2D.prototype.drawImage = original;
    times.sort((a, b) => a - b);
    return { median: times[10], worst: times[19] };
  }, pause);

/** Selects the text object with the name of the product. */
async function selectName() {
  await app.clickAt(await centerWhenStill(app, object('text')));
  await waitFor(() => app.count('textarea'), 'the text field');
}

test('1000 rows: typing on the label stays fast, also while the rows are checked', async () => {
  await open(1000);
  await selectName();
  // A short pause lets no check start, a long one starts it between two keys.
  for (const pause of [60, 450]) {
    const times = await typing(app, pause);
    console.log(`typing with 1000 rows, pause ${pause} ms:`, times);
    expect(times.median, `pause ${pause}`).toBeLessThan(50);
  }
}, 90_000);

/** Five different photos of 2000 x 1500 pixels, written by the window itself. */
async function photos(app: App, folder: string) {
  for (let i = 0; i < 5; i++) {
    const url = await app.run((seed: number) => {
      const canvas = Object.assign(document.createElement('canvas'), { width: 2000, height: 1500 });
      const context = canvas.getContext('2d')!;
      for (let y = 0; y < 1500; y += 10) {
        for (let x = 0; x < 2000; x += 10) {
          const shade = ((x * 7 + y * 13 + seed * 50) % 256) ^ ((x * y) % 97);
          context.fillStyle = `rgb(${shade}, ${(shade + seed * 40) % 256}, ${255 - shade})`;
          context.fillRect(x, y, 10, 10);
        }
      }
      return canvas.toDataURL('image/jpeg', 0.9);
    }, i);
    expect(url.startsWith('data:image/jpeg;base64,')).toBe(true);
    writeFileSync(join(folder, `photo-${i}.jpg`), Buffer.from(url.split(',')[1], 'base64'));
  }
}

test('C18 1000 rows with photos: typing on the label stays fast while the rows are checked', async () => {
  app = await App.start({ motion: true });
  const folder = mkdtempSync(join(app.folder, 'photos-'));
  await photos(app, folder);
  const rows = Array.from({ length: 1000 }, (_, i) => `p${i + 1},photo-${i % 5}.jpg`);
  writeFileSync(join(folder, 'list.csv'), ['name,photo', ...rows, ''].join('\r\n'));
  const box = (x: number, y: number, width: number, height: number) => ({
    x_mm: x,
    y_mm: y,
    width_mm: width,
    height_mm: height,
  });
  const label = join(folder, 'label.json');
  writeFileSync(
    label,
    JSON.stringify({
      width_mm: 100,
      height_mm: 60,
      gap_mm: 2,
      list: { file: 'list.csv' },
      objects: [
        { type: 'text', ...box(5, 5, 45, 20), text: '{name}', font: 'Dastkhat', size_pt: 14, weight: 400, vertical_align: 'middle' },
        { type: 'image', ...box(52, 10, 45, 40), data: '', file: '{photo}' },
      ],
    }),
  );
  await app.answerDialog('open', label);
  await app.click(`button[title="${topBar.listHint}"]`);
  await app.click(icon(topBar.open));
  await waitFor(() => app.count('[data-list] [data-row]'), 'the rows', 30_000);
  await selectName();
  // A short pause lets no new check start, a long one starts it between two keys.
  for (const pause of [60, 450]) {
    const times = await typing(app, pause);
    console.log(`typing with 1000 photos, pause ${pause} ms:`, times);
    expect(times.median, `pause ${pause}`).toBeLessThan(150);
  }
  // The check must still have been running, or nothing was measured.
  await app.click(`//button[normalize-space()="${topBar.print}"]`);
  await waitFor(() => app.count('[role="dialog"] button[type="submit"]'), 'the print window');
  const said = await app.run(() => document.querySelector<HTMLElement>('[role="dialog"]')!.innerText);
  const progress = /Checking [\d,]+ of [\d,]+/.exec(said)?.[0];
  console.log('after typing:', progress ?? 'every row was checked');
  expect(progress, 'the rows were still being checked').toBeDefined();
}, 180_000);

test('1000 rows: a drag adds, removes and draws nothing, also while rows are checked', async () => {
  await open(1000);
  const from = await centerWhenStill(app, object('ean13'));
  const to = (step: number): Point => ({ x: from.x + step, y: from.y - step });
  const calls = [];
  for (const command of ['draw_object', 'calculate', 'check_rows']) {
    calls.push(await app.countCalls(command));
  }
  await app.hold(from, to(8));
  // The check of the 1000 rows is still running now, or about to start.
  await app.run(() => {
    const seen = { changes: [] as string[], gaps: [] as number[] };
    Object.assign(window, { seen });
    new MutationObserver((records) => {
      for (const record of records) {
        for (const node of [...record.addedNodes, ...record.removedNodes]) {
          seen.changes.push(`${node.nodeName} in ${(record.target as Element).outerHTML.slice(0, 80)}`);
        }
      }
    }).observe(document.body, { childList: true, subtree: true });
    let last = performance.now();
    const tick = (now: number) => {
      seen.gaps.push(now - last);
      last = now;
      requestAnimationFrame(tick);
    };
    requestAnimationFrame(tick);
  });
  const before = [];
  for (const count of calls) before.push(await count());
  const places = [await app.center(object('ean13'))];
  for (let step = 9; step <= 70; step++) {
    await app.moveTo(to(step));
    places.push(await app.center(object('ean13')));
  }
  const after = [];
  for (const count of calls) after.push(await count());
  const { changes, gaps } = await app.run(() => (window as any).seen);
  await app.release();

  gaps.sort((a: number, b: number) => a - b);
  let longest = 0;
  for (let i = 1; i < places.length; i++) {
    longest = Math.max(longest, Math.abs(places[i].x - places[i - 1].x));
  }
  console.log('drag with 1000 rows:', {
    frames: gaps.length,
    medianGap: gaps[gaps.length >> 1],
    longestGap: gaps.at(-1),
    longestStep: longest,
  });
  // Without this, a press beside the object would pass as a smooth drag.
  expect(places.at(-1)!.x - places[0].x, 'the object moved').toBeGreaterThan(50);
  expect(changes).toEqual([]);
  expect(after, 'draw_object, calculate, check_rows').toEqual(before);
  expect(longest).toBeLessThanOrEqual(2);
  expect(gaps[gaps.length >> 1]).toBeLessThan(40);
}, 90_000);

test('all objects: a drag of the big frame, alone or with all others, is smooth', async () => {
  app = await App.start({ motion: true });
  await app.answerDialog('open', join(ROOT, 'examples/all-objects.json'));
  await app.click(icon(topBar.open));
  await waitFor(async () => (await app.count(object('qr'))) === 1, 'the label');
  await centerWhenStill(app, object('qr'));
  const label = await app.rect('[data-label]');
  // A place of the frame with no other object on it, in mm of the 100 mm label.
  const from = { x: label.x + (label.width * 17.8) / 100, y: label.y + (label.width * 40) / 100 };
  // To and fro by a few pixels: the frame has little room on the label.
  const wave = (step: number) => Math.abs((step % 32) - 16) - 8;

  for (const what of ['the big frame', 'all objects']) {
    if (what === 'all objects') await app.press(Key.Ctrl, 'a');
    const draws = await app.countCalls('draw_object');
    await app.hold(from, { x: from.x + 8, y: from.y }, Key.Alt);
    await sleep(100);
    await app.run(() => {
      const seen = { changes: [] as string[], gaps: [] as number[], painted: 0, on: true };
      Object.assign(window, { seen });
      const observer = new MutationObserver((records) => {
        if (!seen.on) return;
        for (const record of records) {
          for (const node of [...record.addedNodes, ...record.removedNodes]) {
            seen.changes.push(`${node.nodeName} in ${(record.target as Element).nodeName}`);
          }
        }
      });
      // Not the whole page: a tooltip of the button that was clicked may still go.
      for (const part of document.querySelectorAll('main, aside')) {
        observer.observe(part, { childList: true, subtree: true });
      }
      const context = CanvasRenderingContext2D.prototype as any;
      for (const name of ['drawImage', 'putImageData', 'fillRect']) {
        const real = context[name];
        context[name] = function (this: unknown, ...args: unknown[]) {
          if (seen.on) seen.painted += 1;
          return real.apply(this, args);
        };
      }
      let last = performance.now();
      const tick = (now: number) => {
        if (!seen.on) return;
        seen.gaps.push(now - last);
        last = now;
        requestAnimationFrame(tick);
      };
      requestAnimationFrame(tick);
    });
    const places = new Set<number>();
    for (let step = 16; step <= 144; step++) {
      await app.moveTo({ x: from.x + wave(step), y: from.y + wave(step + 8) });
      // The first rectangle is the frame.
      places.add(Math.round((await app.rect(object('rectangle'))).x));
    }
    const { changes, gaps, painted } = await app.run(() => {
      const { seen } = window as any;
      seen.on = false;
      return seen;
    });
    await app.release();

    gaps.sort((a: number, b: number) => a - b);
    console.log(`drag on all objects, ${what}:`, {
      frames: gaps.length,
      medianGap: gaps[gaps.length >> 1],
      longestGap: gaps.at(-1),
    });
    // Without this, a press beside the frame would pass as a smooth drag.
    expect(places.size, `${what} moved`).toBeGreaterThan(5);
    expect(gaps[gaps.length >> 1], what).toBeLessThan(40);
    expect(changes, what).toEqual([]);
    expect(painted, `${what}: painted`).toBe(0);
    expect(await draws(), `${what}: drawn`).toBe(0);
    await app.press(Key.Ctrl, 'z');
    await sleep(500);
  }
}, 90_000);

test('10000 rows open and scroll well, and only the rows in view exist', async () => {
  const opened = await open(10_000);
  console.log('10000 rows opened in', opened, 'ms');
  expect(opened).toBeLessThan(5000);
  await app.see(list.rows(10_000));
  expect(await app.count('[data-list] [data-row]')).toBeLessThan(60);

  const scroll = await app.run(async () => {
    let box = document.querySelector('[data-list] [data-row]')!.parentElement!;
    while (box.scrollHeight <= box.clientHeight || getComputedStyle(box).overflowY !== 'auto') {
      box = box.parentElement!;
    }
    const times: number[] = [];
    const rows: number[] = [];
    for (let i = 1; i <= 20; i++) {
      const start = performance.now();
      box.scrollTop = (box.scrollHeight * i) / 20;
      await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));
      times.push(Math.round(performance.now() - start));
      rows.push(document.querySelectorAll('[data-list] [data-row]').length);
    }
    times.sort((a, b) => a - b);
    const last = [...document.querySelectorAll('[data-list] [data-row]')].map((row) =>
      Number(row.getAttribute('data-row')),
    );
    return { median: times[10], worst: times[19], most: Math.max(...rows), last: Math.max(...last) };
  });
  console.log('scrolling 10000 rows:', scroll);
  expect(scroll.median).toBeLessThan(100);
  expect(scroll.most).toBeLessThan(60);
  expect(scroll.last).toBe(10_000);

  // The print window opens at once and makes only the cards in view.
  const start = Date.now();
  await app.click(`//button[normalize-space()="${topBar.print}"]`);
  await waitFor(() => app.count('[data-card]'), 'the cards', 30_000);
  console.log('print window with 10000 rows after', Date.now() - start, 'ms');
  await sleep(1000);
  expect(await app.count('[data-card]')).toBeLessThan(40);
  await app.see(print.all(10_000));
}, 120_000);
