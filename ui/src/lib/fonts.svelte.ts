// All fonts, and the one that new texts begin with.

import { fontNames } from './backend';

/** The fonts do not change while the app runs, so they are asked for once. */
export const allFonts = fontNames();

const KEY = 'last-font';

/** The font that was last chosen for a text. */
class LastFont {
  /** Set when a new text, the object `id`, could not have this font, because it
      is not installed any more. */
  missing = $state<{ id: number; font: string }>();

  remember(font: string) {
    localStorage.setItem(KEY, font);
    this.missing = undefined;
  }

  /** Gives a new text this font. If it is not installed any more, the text keeps
      the font it has, and the missing one is forgotten, so that this is said once. */
  async giveTo(text: { id: number; font: string }) {
    const font = localStorage.getItem(KEY);
    if (!font) return;
    if ((await allFonts).includes(font)) {
      text.font = font;
    } else {
      this.missing = { id: text.id, font };
      localStorage.removeItem(KEY);
    }
  }
}

export const lastFont = new LastFont();
