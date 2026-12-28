// The sizes to choose for a new label: the common ones, those that the user has
// saved, and the last one used.

import { emptyLabel, type Size } from './label';

export type OwnSize = Size & { name: string };

/** Width and height: the sizes of the printer's driver, then some small ones. */
const SIDES: [number, number][] = [
  [100, 25], [100, 50], [100, 60], [100, 75], [100, 100], [100, 127],
  [100, 150], [100, 165], [100, 180], [100, 203], [100, 279], [100, 330],
  [89, 25],
  [82, 50], [82, 127], [82, 139], [82, 148], [82, 187],
  [76, 25], [76, 31], [76, 50], [76, 76], [76, 130],
  [70, 31],
  [63, 25], [63, 50],
  [60, 139],
  [57, 12], [57, 31], [57, 101], [57, 139],
  [50, 12], [50, 25], [50, 31], [50, 101], [50, 139],
  [50, 30], [40, 30], [40, 20], [30, 20],
];

export const COMMON: Size[] = SIDES.map(([width_mm, height_mm]) => ({
  width_mm,
  height_mm,
  gap_mm: 2,
}));

/** Only the size of a label or of a saved size. */
export function sizeOf({ width_mm, height_mm, gap_mm, rotation }: Size): Size {
  return { width_mm, height_mm, gap_mm, rotation };
}

export function ownSizes(): OwnSize[] {
  return JSON.parse(localStorage.getItem('sizes') ?? '[]');
}

function writeOwnSizes(sizes: OwnSize[]) {
  localStorage.setItem('sizes', JSON.stringify(sizes));
}

/** Replaces a size with this name. */
export function saveSize(name: string, size: Size) {
  const others = ownSizes().filter((own) => own.name !== name);
  writeOwnSizes([...others, { name, ...sizeOf(size) }]);
}

export function deleteSize(name: string) {
  writeOwnSizes(ownSizes().filter((own) => own.name !== name));
}

/** The size of the last empty label that was made. */
export function lastSize(): Size {
  const saved = localStorage.getItem('last-size');
  return saved ? JSON.parse(saved) : sizeOf(emptyLabel());
}

export function rememberSize(size: Size) {
  localStorage.setItem('last-size', JSON.stringify(sizeOf(size)));
}
