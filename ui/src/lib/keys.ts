// The keys of the window.

import {
  deleteSelected,
  duplicateSelected,
  groupSelected,
  moveSelected,
  orderSelected,
  ungroupSelected,
} from './actions';
import { copySelected, cutSelected, paste } from './clipboard';
import { editor } from './editor.svelte';
import { files } from './files.svelte';
import { list } from './list.svelte';
import { view } from './view.svelte';

/** How far the arrow keys move, without and with Shift. */
const STEP_MM = 0.5;
const BIG_STEP_MM = 5;

const ARROWS: Record<string, [number, number] | undefined> = {
  ArrowLeft: [-1, 0],
  ArrowRight: [1, 0],
  ArrowUp: [0, -1],
  ArrowDown: [0, 1],
};

/** The name of the key: a small letter also with a Persian or other keyboard. */
function keyName(event: KeyboardEvent): string {
  if (/^[a-z]$/i.test(event.key)) return event.key.toLowerCase();
  if (event.code.startsWith('Key')) return event.code.slice(3).toLowerCase();
  if (event.code === 'Digit0' || event.code === 'Numpad0') return '0';
  // A Persian keyboard gives other letters for the two brackets. Another sign
  // stays what it is: on a German keyboard `+` is where `]` is on an English one.
  const isSign = /^[!-~]$/.test(event.key);
  if (!isSign && event.code === 'BracketRight') return ']';
  if (!isSign && event.code === 'BracketLeft') return '[';
  return event.key;
}

/** File, print, list and zoom: these also work while the user types in a field. */
function anywhere(event: KeyboardEvent): (() => unknown) | undefined {
  if (!event.ctrlKey) return;
  switch (keyName(event)) {
    case 'n':
      return () => files.askNewLabel();
    case 'o':
      return () => files.openLabel();
    case 's':
      return () => (event.shiftKey ? files.saveAs() : files.save());
    case 'p':
      return () => files.askPrint();
    case 'l':
      return () => list.toggle();
    case '+':
    case '=':
      return () => view.zoomIn();
    case '-':
      return () => view.zoomOut();
    case '0':
      return () => view.fit();
  }
}

/** What acts on the objects. In a field or an open menu, these keys belong to it. */
function outsideFields(event: KeyboardEvent): (() => unknown) | undefined {
  if (event.ctrlKey) {
    switch (keyName(event)) {
      case 'z':
        return () => (event.shiftKey ? editor.redo() : editor.undo());
      case 'y':
        return () => editor.redo();
    }
  }
  // Under a list that fills the page, nothing of the label can be seen, so no
  // key may change its objects.
  if (list.full) return;
  if (event.ctrlKey) {
    switch (keyName(event)) {
      case 'd':
        return duplicateSelected;
      case 'g':
        return event.shiftKey ? ungroupSelected : groupSelected;
      case 'a':
        return () => {
          const free = editor.label.objects.filter((object) => !object.locked);
          editor.select(free.map((object) => object.id));
        };
      case 'c':
        return copySelected;
      case 'x':
        return cutSelected;
      case 'v':
        return paste;
      case ']':
        return () => orderSelected('front');
      case '[':
        return () => orderSelected('back');
    }
    return;
  }
  if (list.hasList && event.key === 'PageUp') return () => (list.current -= 1);
  if (list.hasList && event.key === 'PageDown') return () => (list.current += 1);
  const arrow = ARROWS[event.key];
  if (arrow) {
    const step = event.shiftKey ? BIG_STEP_MM : STEP_MM;
    return () => moveSelected(arrow[0] * step, arrow[1] * step);
  }
  if (event.key === 'Delete' || event.key === 'Backspace') return deleteSelected;
  if (event.key === 'Escape') return () => editor.select([]);
}

export function pressKey(event: KeyboardEvent) {
  // Someone else has used the key, such as an open list or a drag.
  if (event.defaultPrevented || files.dialogOpen || files.busy) return;
  const inField = (event.target as Element).closest(
    'input, textarea, select, [contenteditable], [role="listbox"], [role="combobox"]',
  );
  // Asked for the whole window: just after it opened, the focus is not in the menu yet.
  const menuOpen = document.querySelector('[role="menu"][data-state="open"]');
  const action = anywhere(event) ?? (inField || menuOpen ? undefined : outsideFields(event));
  if (!action) return;
  event.preventDefault();
  action();
}
