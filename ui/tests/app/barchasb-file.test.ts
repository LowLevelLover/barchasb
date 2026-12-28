// `.barchasb` files in the window, and starting the app with a file, as a double
// click on it does.
import { readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { afterEach, beforeEach, expect, test } from 'vitest';
import { App, ROOT, waitFor } from './driver';
import { writeSample } from './list';
import { add, button, dialogGone, icon, saveAs, texts } from './ui';

const { files, list, topBar } = texts;
const PICTURE = join(ROOT, 'app/icons/32x32.png');

let app: App;
beforeEach(async () => {
  app = await App.start();
});
afterEach(() => app.close());

const objects = (on: App) => on.count('[data-object]');
const marked = async (on: App) => (await on.count(`[title="${topBar.unsaved}"]`)) === 1;

/** Starts a second app with a file, and closes it at the end. */
async function startedWith(path: string, check: (on: App) => Promise<void>) {
  const second = await App.start({ args: [path] });
  try {
    await check(second);
  } finally {
    await second.close();
  }
}

test('a saved label with a picture opens when the app is started with it', async () => {
  const path = join(app.folder, 'برچسب من.barchasb');
  await add(app, 'qr');
  await app.answerDialog('open', PICTURE);
  await add(app, 'image');
  await waitFor(async () => (await objects(app)) === 2, 'the picture');
  await saveAs(app, path);

  const file = readFileSync(path);
  expect(file.subarray(30, 60).toString()).toBe('mimetypeapplication/x-barchasb');
  // The picture is in it as it was, not as text.
  expect(file.includes(readFileSync(PICTURE))).toBe(true);
  const label = await app.invoke<any>('open_label', { path });
  expect(label.objects[1].data).toBe(readFileSync(PICTURE).toString('base64'));

  await startedWith(path, async (second) => {
    await second.see('برچسب من.barchasb');
    expect([await objects(second), await marked(second)]).toEqual([2, false]);
    // Save goes into the same file, without a question.
    await add(second, 'line');
    await second.click(icon(topBar.save));
    await waitFor(async () => !(await marked(second)), 'saved');
    expect(await second.dialogsAsked()).toEqual([]);
  });
  expect((await app.invoke<any>('open_label', { path })).objects).toHaveLength(3);
});

test('a label that the app is started with finds the list beside it', async () => {
  const { folder, label: json } = writeSample(app);
  const path = join(folder, 'products.barchasb');
  await app.invoke('save_label', { path, label: await app.invoke('open_label', { path: json }) });
  rmSync(json);
  await startedWith(path, async (second) => {
    await second.see('products.barchasb');
    expect((await second.invoke<any>('open_label', { path })).list.file).toBe(
      join(folder, 'products.csv'),
    );
    await second.click(`button[title="${topBar.listHint}"]`);
    await waitFor(() => second.count('[data-list] [data-row]'), 'the rows of the list');
    expect(await second.text()).not.toContain(list.rows(0));
  });
});

test('starting with a file that cannot be opened shows why, over an empty label', async () => {
  const path = join(app.folder, 'broken.barchasb');
  writeFileSync(path, 'PK and nothing more');
  await startedWith(path, async (second) => {
    await second.see(files.problem);
    await second.see('not valid');
    await second.click(button(files.ok));
    await dialogGone(second);
    await second.see(topBar.untitled);
    expect(await objects(second)).toBe(0);
  });
});
