# Label files

[Barchasb](../README.md) · [User guide](guide.md)

- [The file](#the-file)
- [The label](#the-label)
- [Lists and columns](#lists-and-columns)
- [Objects](#objects): [text](#text), [barcodes](#barcodes), [shapes](#shapes), [images](#images)

## The file

A label is saved as a `.barchasb` file. It is a ZIP file that holds everything of
the label but its list:

| In the file | What it is |
|---|---|
| `mimetype` | `application/x-barchasb`, first and not compressed |
| `barchasb.json` | The version of the format: `{"version":1}`. A file with a higher version is refused. |
| `label.json` | The label, as described below |
| `pictures/` | The pictures, as the files that were added. `data` of an image is the name of its picture, such as `pictures/1.png` or `pictures/2.svg`. |

A label can also be a plain `.json` file, which is easy to write by hand or with
another program. It has the same content as `label.json`, only with the pictures
written into `data`. The window and the command open both kinds. A `.json` file
stays one when you save it; **Save as** makes a `.barchasb` file of it, or a
`.json` file if the name ends with that.

## The label

All sizes are in millimetres. `gap_mm` is the space between two labels on the
roll. Each object is drawn inside its own box: `x_mm` and `y_mm` are the top
left corner of the box, `width_mm` and `height_mm` are its size. A later object
lies on top of an earlier one.
[examples/all-objects.json](../examples/all-objects.json) is a label with every
kind of object.

`rotation` on the label says how far it is turned clockwise when it is put on
the roll: 90, 180 or 270 degrees (the default is 0). Use it for an upright label
on a wide roll: a 60 x 100 label with `"rotation": 270` prints on a 100 x 60
roll. `width_mm` and `height_mm` stay the label as you read it, and so does the
preview. Across the roll a label is at most 108 mm, along the roll at most
2286 mm.

`rotation` turns the content of any object clockwise by 90, 180 or 270 degrees
(the default is 0). The box stays the box as you see it on the label, so for 90
and 270 the content is drawn as wide as the box is high.

`lock_aspect` on any object is only for the window: with `true`, the width and
height stay in proportion when the size is changed there. The default is `false`.

`group` on any object is also only for the window: objects with the same number
are one group there. Leave it out for an object that is in no group.

`locked`, `not_printed`, `flip_horizontal` and `flip_vertical` can be set on any
object, and are `false` by default. `locked` is only for the window: with `true`,
the object cannot be moved, changed or deleted there. With `not_printed`, it is
shown in the window but is not on paper. The two flips mirror its content left to
right and top to bottom, before `rotation` turns it. A barcode or QR code is
never flipped.

```json
{
  "width_mm": 100,
  "height_mm": 60,
  "gap_mm": 2,
  "objects": [
    { "type": "text", "x_mm": 5, "y_mm": 3, "width_mm": 90, "height_mm": 13,
      "text": "برچسب آزمایشی", "size_pt": 24, "weight": 700 },
    { "type": "code128", "x_mm": 15, "y_mm": 20, "width_mm": 70, "height_mm": 17,
      "data": "BARCHASB-0123456789" },
    { "type": "qr", "x_mm": 5, "y_mm": 40, "width_mm": 15, "height_mm": 15,
      "data": "barchasb-test" }
  ]
}
```

## Lists and columns

**List** (`"list"`, only for a label with a list):

```json
"list": { "file": "products.xlsx", "sheet": "Sheet1" },
"columns": {
  "price": { "show": "number", "persian_digits": true, "thousands": true,
             "decimals": 0, "formula": "{price} * 1.1" },
  "expiry": { "show": "date", "style": "persian", "formula": "months({today}, 6)" }
}
```

`file` is relative to the folder of the label when the list lies in it or below
it, else it is the full path. `sheet` is only for Excel files.

**Columns** (`"columns"`): the settings of the columns, by name. A setting with
its default is left out. A column with a formula that is not in the list is a
calculated column.

| Field | Meaning |
|---|---|
| `show` | `text` (the default), `number`, `date` or `barcode`. `barcode` is for the data of any barcode: spaces around it are dropped, and it always has the digits 0 to 9. Each barcode checks by itself what it can hold. |
| `persian_digits` | For text and numbers. The default is `false`. |
| `thousands` | For numbers: 1,250,000. The default is `false`. |
| `decimals` | For numbers: 0 to 6 digits after the point. Left out: as in the list. |
| `style` | For dates: `persian` (the default, ۱۴۰۵/۱۰/۰۴), `persian_month` (۴ دی ۱۴۰۵) or `gregorian` (2026-12-25). |
| `formula` | Calculates the value. |

## Objects

### Text

**Text** (`"type": "text"`)

| Field | Meaning |
|---|---|
| `text` | The text. Long lines break (see `wrap`), then the text shrinks until it fits. Phone and card numbers with spaces or dashes keep the order in which they were typed, also inside a Persian line. |
| `size_pt` | The largest font size. |
| `font` | `Dastkhat` (the default, built in) or the name of an installed font. |
| `weight` | 100 to 900. The default is 400, bold is 700. If the font does not have this weight, the nearest one is used. A variable font (all weights in one file) prints in its normal weight. |
| `align` | `left`, `center`, `right` or `justify`. If not set, Persian text and Persian numbers go right, Latin text goes left. With `justify`, wrapped lines of a paragraph stretch to both sides and its last line stays on its natural side. |
| `vertical_align` | `top`, `middle` (the default) or `bottom`. |
| `italic` | `true` for letters that lean to the right. If the font has no italic for all letters of the text (many have no Persian ones), its normal letters are slanted. The default is `false`. |
| `underline` | `true` for a line under the text. The default is `false`. |
| `line_spacing` | 0.5 to 3: how far the lines are apart. The default, 1, is the usual distance. |
| `wrap` | Where a line that is too long breaks: `words` (the default), `letters` (anywhere, also inside a word) or `none` (only where the text has a line break). |
| `background` | `none` (the default), `white` or `black`. A white or black box hides what is behind the text; on black the letters are white. |

### Barcodes

**Code 128** (`"type": "code128"`): `data` holds English letters, digits and
signs. `show_text` prints the value; it is `true` by default. The bars must be
at least 3 mm high, and the value takes 4 mm more at its default size. How the
value looks is said under **The value of a barcode** below.

**QR code** (`"type": "qr"`): `data` can hold any text, also Persian.

**EAN-13** (`"type": "ean13"`), the barcode of shop products: `data` is 12 or
13 digits. With 12 digits the check digit is added; with 13 the last one must be
right. A value from a list must have all 13 digits. `show_text` prints the
digits under the bars; it is `true` by default.

**More codes** (`"type": "barcode"`), all the other codes: `kind` says which
one, `data` what it holds, and `show_text` whether the value is written (`true`
by default).

| `kind` | Code | `data` |
|---|---|---|
| `upc_a` | UPC-A | 11 digits, or 12 with the right last one. |
| `upc_e` | UPC-E | 7 digits, or 8 with the right last one. The first is 0 or 1. |
| `ean8` | EAN-8 | 7 digits, or 8 with the right last one. |
| `isbn` | ISBN | 13 digits that start with 978 or 979, or an old ISBN with 10. Dashes and spaces are allowed. It is drawn as an EAN-13, with the ISBN as typed above the bars. |
| `itf14` | ITF-14 | 13 digits, or 14 with the right last one. It has a black bar above and below. |
| `code39` | Code 39 | Capital English letters, digits, spaces and `- . $ / + %`. |
| `code93` | Code 93 | English letters, digits and signs. |
| `codabar` | Codabar | Digits and `- $ : / . +`, and if you like a letter A to D at both ends. Without these letters, `A` is added at both ends of the bars. |
| `data_matrix` | Data Matrix | Any text, also Persian. |
| `pdf417` | PDF417 | Any text, also Persian. |
| `aztec` | Aztec | Any text, also Persian. |
| `gs1_128` | GS1-128 | [GS1 data](#gs1-data), at most 48 characters without the brackets. A field without a fixed length, such as the lot, takes one more when another field follows it. |
| `gs1_data_matrix` | GS1 Data Matrix | [GS1 data](#gs1-data). |
| `databar_omni` | DataBar Omni | 13 digits, or 14 with the right last one. |
| `databar_stacked` | DataBar Stacked | As `databar_omni`. |
| `databar_stacked_omni` | DataBar Stacked Omni | As `databar_omni`. |
| `databar_limited` | DataBar Limited | As `databar_omni`, and the first digit is 0 or 1. |
| `databar_expanded` | DataBar Expanded | [GS1 data](#gs1-data). |
| `databar_expanded_stacked` | DataBar Expanded Stacked | [GS1 data](#gs1-data). |

Data Matrix, PDF417, Aztec and GS1 Data Matrix are as big as fits in the box, in
the middle. A DataBar in one row is as high as its box allows. A stacked DataBar
keeps its shape and stands in the middle.

A value from a list must have all digits for UPC-A (12), UPC-E (8), EAN-8 (8),
ITF-14 (14), and DataBar Omni, Stacked, Stacked Omni and Limited (14), as for
EAN-13: the last one is not added. Excel drops a 0 in front, so store such a
column as text.

A DataBar takes 13 digits as a number without its last digit. So an EAN-13
number needs a `0` in front of it, also from a list: `0{code}`.

**The value of a barcode**: Code 128, ITF-14, Code 39, Code 93, Codabar, GS1-128
and the DataBar kinds write it below the bars, or above them with
`"value_place": "above"` (the default is `below`). `value_size_pt` is its size, 7
by default, which takes 4 mm of the box; another size takes more or less in
proportion. `value_font` is its font, as `font` of a text. GS1 data is written as
typed, with its brackets. The DataBar kinds that hold digits write `(01)` and all
14 digits. EAN-13, UPC-A, UPC-E, EAN-8 and ISBN write their digits between the
bars, at a size that follows the bars: for them only `value_font` can be chosen.
Data Matrix, PDF417, Aztec and GS1 Data Matrix never write their value, also with
`show_text` set to `true`.

#### GS1 data

GS1 data is written as it is printed on goods: each field begins with its number
in brackets. In `(01)09506000134352(17)261231(10)ABC123`, `01` is the number of
the product (14 digits), `17` the expiry date (six digits: year, month, day) and
`10` the lot.

Every field is checked. An unknown number, a wrong length, a wrong last digit or
a date that does not exist stops the print. A `(` inside a value cannot be
written. The numbers that a shop makes up for its own goods are not GS1 numbers
and are refused: these are the ones where the last 13 of the 14 digits begin with
02, 04 or 20 to 29.

### Shapes

**Rectangle** (`"type": "rectangle"`): an outline `line_mm` thick, or all black
if `filled` is `true`. With `white_inside` set to `true`, the inside of the
outline is white and hides what is behind it (the default is `false`; it has no
meaning with `filled`). `corner_mm` is the radius of rounded corners; the default
is 0, and it is never more than half of the shorter side.

**Ellipse** (`"type": "ellipse"`): `line_mm`, `filled` and `white_inside`, as for
a rectangle.

**Line** (`"type": "line"`): the whole box is black, so its short side is the
thickness of the line.

### Images

**Image** (`"type": "image"`): `data` is a PNG, JPEG, BMP, GIF, WebP or SVG file
written as base64, or in a `.barchasb` file the name of the picture. Of a GIF or
WebP that moves, the first picture is used. An SVG is sharp at every size. It
must have no text in it (save the text as paths), and it cannot reach other
files: a picture that it names by a path is missing.

An image can take another picture for every row of the list instead. Then
`file` is the path of the picture, with the values of the row in it, such as
`"{photo}"` or `"pictures/{code}.jpg"`, and `data` is empty or left out. A path
that is not a full one starts at the folder of the list. The pictures are not
stored in the label: they are read from these files when a row is drawn and
printed. A row with an empty value in the path has no picture, and a row whose
file cannot be read cannot be printed.
[examples/products-with-pictures.json](../examples/products-with-pictures.json)
is such a label:

```json
{ "type": "image", "x_mm": 5, "y_mm": 10, "width_mm": 40, "height_mm": 40,
  "file": "{picture}" }
```

The picture is as big as fits in the box, in its own shape, and in the middle.
See-through parts are white. A phone photo is turned the right way up. `style`
says how it becomes black and white: `sharp` (the default, for logos) makes
everything darker than half grey black, `smooth` does the same and takes the
stair steps out of the edges (for logos with too few pixels), `dots` uses many
small dots that look like grey (for photos, and for drawings with shading). Do
not use `smooth` for a picture of a barcode or QR code: it rounds the corners a
little.

`lightness` from -100 to 100 (0 by default) changes how many of the greys become
black. On paper the ink spreads a little: if a print is too dark, make it
lighter. Two more fields are only for `dots`. `detail` from 0 to 100 (50 by
default) says how much thin lines and edges stand out. `dot_size` is `small`
(the default, the finest picture), `medium` or `large`: bigger dots help when
the printer leaves out single dots.
