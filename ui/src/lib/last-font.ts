// The font that was last chosen for a text. New texts begin with it.

/** Not set until a font was chosen. */
export function lastFont(): string | undefined {
  return localStorage.getItem('last-font') ?? undefined;
}

export function rememberFont(font: string) {
  localStorage.setItem('last-font', font);
}
