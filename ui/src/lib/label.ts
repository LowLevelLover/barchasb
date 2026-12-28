// The types of the label file, and new objects.

import { texts } from './texts';

/** The longest sides the printer can print: across the roll and along it. */
export const MAX_ACROSS_MM = 108;
export const MAX_ALONG_MM = 2286;

/** How finely the printer draws: 300 dots per inch. */
export const DOTS_PER_MM = 300 / 25.4;

export type Box = { x_mm: number; y_mm: number; width_mm: number; height_mm: number };

/** Degrees clockwise. Not set means 0. */
export type Rotation = 0 | 90 | 180 | 270;

/** The box of an object, as seen on the label. Only the content turns inside it.
    With `lock_aspect`, a new size keeps the width and height in proportion.
    Objects with the same `group` belong together. A `locked` object cannot be
    moved, changed or deleted in the window. One that is `not_printed` is shown
    there, but is not on paper. The two flips mirror the content, before it is
    turned. A field that is off is not set. */
type Area = Box & {
  rotation?: Rotation;
  lock_aspect?: boolean;
  group?: number;
  locked?: boolean;
  not_printed?: boolean;
  flip_horizontal?: boolean;
  flip_vertical?: boolean;
};

export type TextObject = Area & {
  type: 'text';
  text: string;
  font: string;
  size_pt: number;
  weight: number;
  italic?: boolean;
  underline?: boolean;
  /** Not set: follows the text direction, so Persian goes right. */
  align?: 'left' | 'center' | 'right';
  vertical_align: 'top' | 'middle' | 'bottom';
  /** From 0.5 to 3: how far the lines are apart. Not set means 1. */
  line_spacing?: number;
  /** Where a line that is too long breaks. Not set means `words`. */
  wrap?: 'words' | 'letters' | 'none';
  /** The box behind the letters; it hides what is behind it. Not set means `none`. */
  background?: 'none' | 'black' | 'white';
};
/** How the value of a barcode is written. Not set means the default. */
type ValueText = {
  show_text: boolean;
  value_font?: string;
  value_size_pt?: number;
  value_place?: 'below' | 'above';
};
export type Code128Object = Area & ValueText & { type: 'code128'; data: string };
export type QrObject = Area & { type: 'qr'; data: string };
export type Ean13Object = Area & ValueText & { type: 'ean13'; data: string };

/** The kinds of the button “More codes”. */
export type Kind =
  | 'upc_a'
  | 'upc_e'
  | 'ean8'
  | 'isbn'
  | 'itf14'
  | 'code39'
  | 'code93'
  | 'codabar'
  | 'data_matrix'
  | 'pdf417'
  | 'aztec'
  | 'gs1_128'
  | 'gs1_data_matrix'
  | 'databar_omni'
  | 'databar_stacked'
  | 'databar_stacked_omni'
  | 'databar_limited'
  | 'databar_expanded'
  | 'databar_expanded_stacked';
export type BarcodeObject = Area & ValueText & { type: 'barcode'; kind: Kind; data: string };

/** The kinds with digits between their bars. Only the font of these can be chosen. */
export const SHOP_KINDS: Kind[] = ['upc_a', 'upc_e', 'ean8', 'isbn'];

/** The 2D codes. Their value is never written. */
export const KINDS_WITHOUT_VALUE: Kind[] = ['data_matrix', 'pdf417', 'aztec', 'gs1_data_matrix'];

/** All kinds, in the groups that the window shows. */
export const KIND_GROUPS: { group: 'shop' | 'stock' | 'square' | 'gs1'; kinds: Kind[] }[] = [
  { group: 'shop', kinds: SHOP_KINDS },
  { group: 'stock', kinds: ['itf14', 'code39', 'code93', 'codabar'] },
  { group: 'square', kinds: ['data_matrix', 'pdf417', 'aztec'] },
  {
    group: 'gs1',
    kinds: [
      'gs1_128',
      'gs1_data_matrix',
      'databar_omni',
      'databar_stacked',
      'databar_stacked_omni',
      'databar_limited',
      'databar_expanded',
      'databar_expanded_stacked',
    ],
  },
];

/** The same in every language. */
export const KIND_NAMES: Record<Kind, string> = {
  upc_a: 'UPC-A',
  upc_e: 'UPC-E',
  ean8: 'EAN-8',
  isbn: 'ISBN',
  itf14: 'ITF-14',
  code39: 'Code 39',
  code93: 'Code 93',
  codabar: 'Codabar',
  data_matrix: 'Data Matrix',
  pdf417: 'PDF417',
  aztec: 'Aztec',
  gs1_128: 'GS1-128',
  gs1_data_matrix: 'GS1 Data Matrix',
  databar_omni: 'DataBar Omni',
  databar_stacked: 'DataBar Stacked',
  databar_stacked_omni: 'DataBar Stacked Omni',
  databar_limited: 'DataBar Limited',
  databar_expanded: 'DataBar Expanded',
  databar_expanded_stacked: 'DataBar Expanded Stacked',
};

/** The data of a new barcode. */
export const SAMPLES: Record<Kind, string> = {
  upc_a: '03600029145',
  upc_e: '0123456',
  ean8: '9638507',
  isbn: '978-0-306-40615-7',
  itf14: '0952123454321',
  code39: '12345678',
  code93: '12345678',
  codabar: '12345678',
  data_matrix: 'barchasb',
  pdf417: 'barchasb',
  aztec: 'barchasb',
  gs1_128: '(01)09506000134352(10)ABC',
  gs1_data_matrix: '(01)09506000134352(10)ABC',
  databar_omni: '0950600013435',
  databar_stacked: '0950600013435',
  databar_stacked_omni: '0950600013435',
  databar_limited: '0950600013435',
  databar_expanded: '(01)09506000134352(10)ABC',
  databar_expanded_stacked: '(01)09506000134352(10)ABC',
};

/** The width and height in mm of a new barcode of these kinds. All others are 50 x 15. */
const KIND_BOXES: Partial<Record<Kind, [width: number, height: number]>> = {
  data_matrix: [15, 15],
  aztec: [15, 15],
  gs1_data_matrix: [15, 15],
  databar_stacked_omni: [35, 23],
  databar_expanded_stacked: [35, 23],
};
export type RectangleObject = Area & {
  type: 'rectangle';
  line_mm: number;
  filled: boolean;
  /** The inside of the outline is white and hides what is behind it. Without
      meaning when `filled`. */
  white_inside?: boolean;
  corner_mm: number;
};
export type EllipseObject = Area & {
  type: 'ellipse';
  line_mm: number;
  filled: boolean;
  /** As in `RectangleObject`. */
  white_inside?: boolean;
};
export type LineObject = Area & { type: 'line' };
export type ImageObject = Area & {
  type: 'image';
  data: string;
  /** The path of the picture for each row, such as `{photo}`. Not set: the
      picture is in `data`. */
  file?: string;
  style: 'sharp' | 'smooth' | 'dots';
  /** From -100 to 100: above 0, fewer greys become black. */
  lightness: number;
  /** Only for `dots`, from 0 to 100: how much thin lines and edges stand out. */
  detail: number;
  /** Only for `dots`. */
  dot_size: 'small' | 'medium' | 'large';
};

/** An object as the label file holds it. */
export type FileObject =
  | TextObject
  | Code128Object
  | QrObject
  | Ean13Object
  | BarcodeObject
  | RectangleObject
  | EllipseObject
  | LineObject
  | ImageObject;

export type ObjectType = FileObject['type'];

/** An object in the window. The `id` tells the objects apart and is not saved. */
export type LabelObject = FileObject & { id: number };

/** A barcode or a QR code, which a scanner has to read. */
export type CodeObject = LabelObject & (Code128Object | QrObject | Ean13Object | BarcodeObject);

export function isCode(object: LabelObject): object is CodeObject {
  return (
    object.type === 'code128' ||
    object.type === 'qr' ||
    object.type === 'ean13' ||
    object.type === 'barcode'
  );
}

/** An image that takes another picture for every row of the list. */
export function fromList(object: LabelObject): boolean {
  return object.type === 'image' && object.file !== undefined;
}

/** A CSV or Excel file with one label in each row. In the window `file` is the
    full path. `sheet` is only for Excel files. */
export type ListFile = { file: string; sheet?: string };

export type DateStyle = 'persian' | 'persian_month' | 'gregorian';

/** How one column is put on the label. A setting that is not set has its
    default: a text with no formula, in the style `persian` if it is a date. */
export type Column = {
  show?: 'text' | 'number' | 'date' | 'barcode';
  persian_digits?: boolean;
  thousands?: boolean;
  /** 0 to 6. Not set: as in the list. */
  decimals?: number;
  style?: DateStyle;
  formula?: string;
};

export type Size = {
  width_mm: number;
  height_mm: number;
  gap_mm: number;
  /** How far the label is turned when it is put on the roll. */
  rotation?: Rotation;
};
type Setup = Size & {
  list?: ListFile;
  /** By the name of the column. */
  columns?: Record<string, Column>;
};
export type FileLabel = Setup & { objects: FileObject[] };
export type Label = Setup & { objects: LabelObject[] };

let lastId = 0;

export function newId(): number {
  lastId += 1;
  return lastId;
}

export function emptyLabel(size: Size = { width_mm: 100, height_mm: 60, gap_mm: 2 }): Label {
  return { ...size, objects: [] };
}

/** The name of an object that is on the label. For a barcode of “More codes” it is its kind. */
export function objectName(object: LabelObject): string {
  return object.type === 'barcode' ? KIND_NAMES[object.kind] : texts.objectNames[object.type];
}

/** A new object with good starting values, in the middle of the label. `kind` is
    only for a barcode of “More codes”. */
export function newObject(type: ObjectType, label: Label, kind: Kind = 'code39'): LabelObject {
  const box = (width: number, height: number): Box => {
    const width_mm = Math.min(width, label.width_mm);
    const height_mm = Math.min(height, label.height_mm);
    return {
      x_mm: Math.round((label.width_mm - width_mm) * 5) / 10,
      y_mm: Math.round((label.height_mm - height_mm) * 5) / 10,
      width_mm,
      height_mm,
    };
  };
  const id = newId();

  switch (type) {
    case 'text':
      return {
        id,
        type,
        ...box(40, 10),
        text: texts.newText,
        font: 'Dastkhat',
        size_pt: 14,
        weight: 400,
        vertical_align: 'middle',
      };
    case 'code128':
      return { id, type, ...box(50, 15), data: '12345678', show_text: true };
    case 'qr':
      return { id, type, ...box(15, 15), data: 'barchasb' };
    case 'ean13':
      return { id, type, ...box(40, 20), data: '400638133393', show_text: true };
    case 'barcode': {
      const [width, height] = KIND_BOXES[kind] ?? [50, 15];
      return { id, type, ...box(width, height), kind, data: SAMPLES[kind], show_text: true };
    }
    case 'rectangle':
      return { id, type, ...box(30, 15), line_mm: 0.5, filled: false, corner_mm: 0 };
    case 'ellipse':
      return { id, type, ...box(20, 15), line_mm: 0.5, filled: false };
    case 'line':
      return { id, type, ...box(40, 0.5) };
    case 'image':
      return {
        id,
        type,
        ...box(20, 20),
        data: '',
        style: 'sharp',
        lightness: 0,
        detail: 50,
        dot_size: 'small',
      };
  }
}
