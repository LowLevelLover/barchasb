# Barchasb (برچسب)

[راهنمای فارسی](README.fa.md)

Barchasb (Persian for “label”) is a label designer for TSPL label printers
(300 dpi, up to 108 mm wide). It has a window, where you make a label with the
mouse and print it, and a `barchasb` command, which previews and prints the same
label files.

## Download

[Releases](https://github.com/LowLevelLover/barchasb/releases) has both programs
for Linux (x86-64, Ubuntu 22.04 or newer, Debian 12 or newer). They need
WebKitGTK for the window and CUPS for printing:

```sh
sudo apt install libwebkit2gtk-4.1-0 cups-client desktop-file-utils
tar -xzf barchasb-linux-x86_64.tar.gz
./barchasb/install.sh
```

`install.sh` puts Barchasb into the menu of programs and opens `.barchasb` files
with a double click. It is only for your user, in `~/.local`, and needs no root.
You can also start `./barchasb/barchasb-app` without installing it.

## Build

The project uses Nix. Enter the dev shell and build the command:

```sh
nix develop
cargo build --release
```

Build the window in the same shell, then start it there:

```sh
npm ci --prefix ui
cargo tauri build --no-bundle
./target/release/barchasb-app
```

`cargo test` runs the tests of the library and the command. Run them inside the
dev shell: they read the barcodes back with `zbarimg`.

## The window

The window speaks English and Persian: the button **فارسی** or **English** at
the top switches. At first it follows the language of your system.

Add objects with the buttons on the left, and change the selected one on the
right (in Persian the other way round). **More codes** opens a menu with the
other barcodes of shops, cartons and stock; the kind can be changed later in the
settings. The buttons at the top show their keys. These are not shown anywhere:

- **Alt** while dragging switches snapping off.
- A double click on an object of a group selects only that object.
- **Shift** with a click adds an object to the selection, or takes it out.
- **Ctrl** and the mouse wheel zoom.
- The arrow keys move the selected objects by 0.5 mm, with **Shift** by 5 mm.
- **Page Up** and **Page Down** show the label of another row of the list.
- **Ctrl+C**, **Ctrl+X** and **Ctrl+V** copy, cut and paste objects, also between
  two labels and two windows. A pasted object stands where it was, or 2 mm
  further if that place is taken.

**Group** (Ctrl+G) joins the selected objects: from then on they are selected,
moved, aligned, copied and deleted as one. A group put into another group becomes
part of it. **Ungroup** (Ctrl+Shift+G) takes a group apart.

A new object lies on top of the others. **Bring to front** (Ctrl+]) and **Send to
back** (Ctrl+[) change that for the selected objects. The **Inside** of a
rectangle or ellipse is see-through, white or black. A white inside hides what is
behind it.

**Lock** keeps objects from being moved, changed or deleted by accident, until
you press **Unlock**. A group is locked as a whole. A locked frame or background
is not in the way: a click finds what else lies there first, and a drag that
begins on it draws a selection rectangle. A copy of a locked object is not
locked. When you align it together with other objects, they move to it and it
stays.

**Do not print** is for notes and helper lines: such an object is paler in the
window and is not on paper. **Flip left to right** and **Flip top to bottom**
mirror one object. A barcode or QR code cannot be flipped, because no scanner
could read it.

With **Lock aspect ratio** in its settings, an object keeps its width and height
in proportion when you change its size, with the mouse or in the fields. A new
picture is locked from the start.

If you do not want the movements of the window, switch off the animations in the
settings of your system.

## Lists

With a list you print one label for each product. Press **List** (Ctrl+L) and
open a CSV or Excel file (`.csv`, `.tsv`, `.txt`, `.xlsx`, `.xlsm`, `.xls` or
`.ods`). The first row holds the names of the columns, every other row is one
product, and empty rows are skipped. A CSV file must be UTF-8 (in Excel: "CSV
UTF-8"). [examples/products.json](examples/products.json) is a label with the
list [examples/products.csv](examples/products.csv).

Write `{name}` in a text, barcode or QR code to get the value of the column
`name` there; the buttons under the field do it for you. `{today}` is today's
date, also without a list.

You can change values and add rows and columns in the window. **Save list**
writes the CSV file. An Excel file is never written: its list is saved as a new
CSV file, which the label uses from then on. The file is read again when the
label is opened and before each print.

### Columns and formulas

The gear of a column says how its values are shown: as text, a number (with
Persian digits, separated thousands and a fixed number of decimals), a date or
a barcode. A column can also have a formula, one for all rows, that calculates
its values:

```
{price} * 1.1
round({price} * 1.1, -3)
months({today}, 6)
{name} & " " & {weight}
```

A formula has `+ - * /`, brackets, numbers, `"text"` and names of columns. `&`
joins texts, with each column as the label shows it. `round(x, digits)` rounds
as in Excel, and `months(date, n)` adds Persian months. A date and a number
give a date that many days later or earlier, and two dates subtracted give the
number of days between them.

### Printing a list

Choose which rows are printed (all, the one on the label, the ticked ones, or
rows such as `1-5, 8`; of these all, odd or even), the copies of each (from a
column or a fixed number) and their order (1 1 2 2 or 1 2 1 2, and last row
first if you like). A row with 0 copies is left out. The button says how many
labels come out. Every row to print is shown as a picture:

- **Red** cannot be printed. While a row to print is red, nothing is printed.
- **Yellow** can be printed, but look at it first: a text or the value written
  with a barcode was made smaller to fit, a value lies on another object or is
  hidden under one, or a value is empty.

## The command

```sh
# Save a picture of the label.
./target/release/barchasb preview examples/test-label.json label.png

# Print it: label file, printer name, number of copies.
./target/release/barchasb print examples/test-label.json MY-PRINTER 1
```

`lpstat -e` lists the names of your printers.

The command cannot fill in values. It refuses a label with a list, a formula or
`{today}`: print such a label from the window.

## Label files

A label is saved as a `.barchasb` file. It is a ZIP file that holds everything of
the label but its list:

| In the file | What it is |
|---|---|
| `mimetype` | `application/x-barchasb`, first and not compressed |
| `barchasb.json` | The version of the format: `{"version":1}`. A file with a higher version is refused. |
| `label.json` | The label, as described below |
| `pictures/` | The pictures, as PNG and JPEG files. `data` of an image is the name of its picture, such as `pictures/1.png`. |

A label can also be a plain `.json` file, which is easy to write by hand or with
another program. It has the same content as `label.json`, only with the pictures
written into `data`. The window and the command open both kinds. A `.json` file
stays one when you save it; **Save as** makes a `.barchasb` file of it, or a
`.json` file if the name ends with that.

All sizes are in millimetres. `gap_mm` is the space between two labels on the
roll. Each object is drawn inside its own box: `x_mm` and `y_mm` are the top
left corner of the box, `width_mm` and `height_mm` are its size. A later object
lies on top of an earlier one.
[examples/all-objects.json](examples/all-objects.json) is a label with every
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

**Text** (`"type": "text"`)

| Field | Meaning |
|---|---|
| `text` | The text. Lines wrap at words, then the text shrinks until it fits. Phone and card numbers with spaces or dashes keep the order in which they were typed, also inside a Persian line. |
| `size_pt` | The largest font size. |
| `font` | `Dastkhat` (the default, built in) or the name of an installed font. |
| `weight` | 100 to 900. The default is 400, bold is 700. If the font does not have this weight, the nearest one is used. A variable font (all weights in one file) prints in its normal weight. |
| `align` | `left`, `center` or `right`. If not set, Persian text and Persian numbers go right, Latin text goes left. |
| `vertical_align` | `top`, `middle` (the default) or `bottom`. |

**Code 128** (`"type": "code128"`): `data` holds English letters, digits and
signs. `show_text` prints the value; it is `true` by default. The bars must be
at least 3 mm high, and the value takes 4 mm more at its default size. How the
value looks is said under **The value of a barcode** below.

**QR code** (`"type": "qr"`): `data` can hold any text, also Persian.

**EAN-13** (`"type": "ean13"`), the barcode of shop products: `data` is 12 or
13 digits. With 12 digits the check digit is added; with 13 the last one must be
right. A value from a list must have all 13 digits. `show_text` prints the
digits under the bars; it is `true` by default.

**More codes** (`"type": "barcode"`), the other barcodes of shops, cartons and
stock: `kind` says which one, `data` what it holds, and `show_text` whether the
value is written (`true` by default).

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

A value from a list must have all digits for UPC-A (12), UPC-E (8), EAN-8 (8) and
ITF-14 (14), as for EAN-13: the last one is not added. Excel drops a 0 in front,
so store such a column as text.

**The value of a barcode**: Code 128 and the last four kinds of the table write
it below the bars, or above them with `"value_place": "above"` (the default is
`below`). `value_size_pt` is its size, 7 by default, which takes 4 mm of the box;
another size takes more or less in proportion. `value_font` is its font, as
`font` of a text. EAN-13, UPC-A, UPC-E, EAN-8 and ISBN write their digits between
the bars, at a size that follows the bars: for them only `value_font` can be
chosen.

**Rectangle** (`"type": "rectangle"`): an outline `line_mm` thick, or all black
if `filled` is `true`. With `white_inside` set to `true`, the inside of the
outline is white and hides what is behind it (the default is `false`; it has no
meaning with `filled`). `corner_mm` is the radius of rounded corners; the default
is 0, and it is never more than half of the shorter side.

**Ellipse** (`"type": "ellipse"`): `line_mm`, `filled` and `white_inside`, as for
a rectangle.

**Line** (`"type": "line"`): the whole box is black, so its short side is the
thickness of the line.

**Image** (`"type": "image"`): `data` is a PNG or JPEG file written as base64, or
in a `.barchasb` file the name of the picture.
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

## Future plans

These features are planned, not built yet. Each section has a complete plan in
[roadmap](roadmap/README.md), which is built with the `/agent-team` skill of
Claude Code.

**[Barcodes](roadmap/barcodes.md)**

- Data Matrix, PDF417 and Aztec
- GS1-128, GS1 Data Matrix and GS1 DataBar
- MSI and postal codes

**[Editing](roadmap/editing.md)**

- Recent files, a grid, and inches

**[Shapes and pictures](roadmap/shapes-and-pictures.md)**

- SVG, BMP, GIF and WebP pictures
- Another picture for every row of a list
- Diagonal, dashed and dotted lines
- Triangle, star, arrow and more shapes, and shadows
- Tables

**[Text](roadmap/text.md)**

- Italic, underline, line spacing, and how lines break
- White text on black
- Several styles in one text
- Lines without a value are left out
- A library of symbols
- Text effects, and text around shapes

**[Data](roadmap/data.md)**

- The time, and more ways to write a date
- Conditions in formulas, and objects that are shown only when a condition is
  true
- Own values without a list
- Values that are typed or scanned when you print
- Serial numbers that go on from the last print

**[Printing and labels](roadmap/printing.md)**

- Darkness, speed and position for each printer
- The state of the printer, and a log of what was printed
- PDF and PNG files
- Several labels side by side on a roll
- Round and oval labels, continuous rolls and black marks
- Other printers: 203 and 600 dpi, ZPL, and normal printers
- Sheets of labels

**[Templates, the command, Windows and Mac](roadmap/templates-and-platform.md)**

- Common label sizes, and your own
- Ready-made designs
- Lists, formulas and values in the `barchasb` command
- Barchasb for Windows and macOS

## Licence

Barchasb is free software under the [GNU General Public License](LICENSE),
version 3 or later.

The built-in Dastkhat font is under the
[SIL Open Font License](assets/fonts/OFL.txt).
