// Copy, cut and paste of objects, through the clipboard of the computer.

import { readText, writeText } from '@tauri-apps/plugin-clipboard-manager';
import { addPasted, deleteSelected } from './actions';
import { readObjects, toFileObject } from './backend';
import { editor } from './editor.svelte';
import { files } from './files.svelte';
import type { LabelObject } from './label';

/** One after the other, so that a paste right after a copy gets the copied objects. */
let last: Promise<void> = Promise.resolve();

/** Starts the action when the one before it is done. */
function inTurn(action: () => Promise<void>) {
  last = last.then(action).catch((message) => {
    files.error = String(message);
  });
}

function copy(objects: LabelObject[]) {
  if (objects.length === 0) return;
  // Made now: the objects can be other ones when its turn comes.
  const text = JSON.stringify({ barchasb: 1, objects: objects.map(toFileObject) });
  inTurn(() => writeText(text));
}

export function copySelected() {
  copy(editor.selectedObjects);
}

/** A locked object stays on the label, so it is not copied either. */
export function cutSelected() {
  copy(editor.changeable);
  deleteSelected();
}

export function paste() {
  inTurn(async () => {
    // It fails when the clipboard is empty or holds a picture: that is as good as
    // no text.
    const text = await readText().catch(() => '');
    const objects = await readObjects(text);
    if (objects?.length) addPasted(objects);
  });
}
