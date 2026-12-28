// The parts of the window, as the tests find them.
import { texts } from '../../src/lib/texts';
import type { ObjectType } from '../../src/lib/label';
import { App, sleep, waitFor, type Point } from './driver';

export { texts };

export const button = (name: string) => `//button[normalize-space()="${name}"]`;
export const icon = (name: string) => `[aria-label="${name}"]`;
export const field = (name: string) =>
  `//label[span[normalize-space()="${name}"]]//*[self::input or self::textarea]`;
export const object = (type: ObjectType) => `[data-object="${type}"]`;
/** The picture of the objects that `box` finds: it lies just before each box. */
export const picture = (box: string) => `canvas:has(+ ${box})`;
/** The button of one of the three looks of the inside of a rectangle or ellipse. */
export const inside = (name: string) =>
  `//div[span[normalize-space()="${texts.settings.inside}"]]//button[normalize-space()="${name}"]`;
/** The switch that locks the aspect ratio of the selected object. */
export const LOCK = `//label[contains(., "${texts.settings.lockAspect}")]//button[@role="switch"]`;
export const DIALOG = '[role="dialog"]';

export const add = (app: App, type: ObjectType) => app.click(icon(texts.addBar(type)));

export const dialogGone = (app: App) =>
  waitFor(async () => (await app.count(DIALOG)) === 0, 'the dialog to close');

/** **Empty** in the window for a new label: its only button that sends the form. */
export const EMPTY = `${DIALOG} button[type="submit"]:has(svg rect)`;
/** An entry of an open menu. */
export const menuItem = (name: string) => `//*[@role="menuitem"][normalize-space()="${name}"]`;

/** Waits for the window for a new label. */
export const newWindow = (app: App) =>
  waitFor(() => app.count(EMPTY), 'the window for a new label');

/** Takes the empty label of the window for a new label, in the last used size. */
export async function takeEmpty(app: App) {
  await newWindow(app);
  await app.click(EMPTY);
  await dialogGone(app);
}

/** Starts a new, empty label. Unsaved changes are given up. */
export async function newLabel(app: App) {
  await app.click(icon(texts.topBar.new));
  await waitFor(() => app.count(DIALOG), 'a dialog');
  if (!(await app.count(EMPTY))) await app.click(button(texts.unsaved.discard));
  await takeEmpty(app);
  await waitFor(async () => (await app.count('[data-object]')) === 0, 'an empty label');
}

/** A value of one of the number fields, such as `texts.settings.x`. */
export const number = async (app: App, name: string) => Number(await app.value(field(name)));

/** Types a number into a field and presses Enter. */
export async function setNumber(app: App, name: string, value: string) {
  await app.fill(field(name), value);
  await app.press('\uE007');
}

/** Chooses an entry of the menu of the "Save as" button. */
export async function saveMenu(app: App, entry: string) {
  await app.click(icon(texts.topBar.saveAs));
  await app.click(menuItem(entry));
}

/** Saves the label to `path` through the "Save as" button. */
export async function saveAs(app: App, path: string) {
  await app.answerDialog('save', path);
  await saveMenu(app, texts.topBar.saveAsFile);
  await app.see(path.split('/').pop()!);
}

/**
 * The middle of an object, once the label stands still. When a list opens, the
 * label is still being fitted while the rows are already there, and a press at
 * the first place would miss.
 */
export async function centerWhenStill(app: App, selector: string): Promise<Point> {
  let at = await app.center(selector);
  await waitFor(async () => {
    const before = at;
    await sleep(300);
    at = await app.center(selector);
    return at.x === before.x && at.y === before.y;
  }, 'the label to stand still');
  return at;
}
