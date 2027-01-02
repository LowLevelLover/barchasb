# User guide

[Barchasb](../README.md) · [Label files](label-files.md) · [راهنمای فارسی](../README.fa.md)

- [The window](#the-window), with [sizes and designs for a new label](#a-new-label)
  and [new versions](#new-versions)
- [Lists](#lists): one label for every product, with [formulas](#columns-and-formulas)
- [The printer](#the-printer): its settings, its state, and the log of the prints
- [The command](#the-command)

## The window

The window speaks English and Persian: the button **فارسی** or **English** at
the top switches. At first it follows the language of your system.

Add objects with the buttons on the left, and change the selected one on the
right (in Persian the other way round). **More codes** opens a menu with the
other codes: barcodes of shops, cartons and stock, the 2D codes Data Matrix,
PDF417 and Aztec, and the GS1 codes (GS1-128, GS1 Data Matrix and six kinds of
DataBar). The kind can be changed later in the settings. What each kind can hold
is in [Label files](label-files.md#barcodes).

A button shows its key when the pointer rests on it (Save as shows it in its
menu):

- **Ctrl+N** new label, **Ctrl+O** open, **Ctrl+S** save, **Ctrl+Shift+S** save
  as, **Ctrl+P** print, **Ctrl+L** list.
- **Ctrl+Z** undo, **Ctrl+Shift+Z** redo.
- **Ctrl+plus** and **Ctrl+minus** show the label bigger and smaller, **Ctrl+0**
  fits it to the window.
- **Ctrl+D** makes a copy of the selected objects, **Del** deletes them.
- **Ctrl+G** and **Ctrl+Shift+G** group and ungroup, **Ctrl+]** and **Ctrl+[**
  bring to front and send to back.
- **Page Up** and **Page Down** show the label of another row of the list.

No button shows these:

- **Ctrl+Y** also redoes, **Backspace** also deletes.
- **Ctrl+F** searches the rows of the list (and opens it if needed).
- **Ctrl+A** selects all objects that are not locked.
- **Esc** selects nothing. During a drag it takes the drag back.
- **Alt** while dragging switches snapping off.
- A double click on an object of a group selects only that object.
- **Shift** with a click adds an object to the selection, or takes it out.
- **Ctrl** and the mouse wheel zoom.
- The arrow keys move the selected objects by 0.5 mm, with **Shift** by 5 mm.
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

The arrow beside **Open** lists up to 8 recently opened or saved files; a file
that is no longer there shows the usual error and leaves the list. The **Grid**
button beside the zoom switches a helper grid on or off, and its arrow chooses
the step: 1, 2, 5 or 10 mm (or 1/16, 1/8, 1/4, 1/2 in). When the grid is on,
moving and resizing snap to lines of the label or other objects first, or else
to the grid; **Alt** switches snapping off. The grid is only for the window and
is never printed.

When nothing is selected, **Unit** in the settings of the label switches lengths
between **mm** and **inch** (with 3 digits after the point). Files and the
command always stay in millimetres, and the arrow keys keep their steps (0.5 mm,
or 5 mm with **Shift**).

Below the field of a text are its settings. Beside the weight are **Italic** and
**Underline**. **Line spacing** says how far the lines are apart. **Alignment**
can be **Automatic**, **Left**, **Centre**, **Right** or **Justify** (stretching
wrapped lines of a paragraph to both sides). **Line
breaks** says where a long line breaks: **At words**, **Anywhere**, also inside
a word, or **Only with Enter**, so that a long line makes the text smaller. A
white or black **Background** fills the box and hides what is behind it; on
black the letters are white. A new text begins with the font that you last chose
for a text. If that font is not installed any more, the text has Dastkhat, and a
yellow note in its settings says so.

With **Lock aspect ratio** in its settings, an object keeps its width and height
in proportion when you change its size, with the mouse or in the fields. A new
picture is locked from the start, except one from the list.

The button **Image** adds a picture from a PNG, JPEG, BMP, GIF, WebP or SVG file;
of a GIF or WebP that moves, the first picture is taken. The picture is stored in
the label. An SVG file is sharp at every size, but it must not have text in it:
save it with the text as paths. A file that an SVG names by its path is not read.

If you do not want the movements of the window, switch off the animations in the
settings of your system.

### A new label

**New** (Ctrl+N) opens the window for a new label, with sizes on one side and
designs on the other. A click on a design, or on **Empty**, opens it. Enter at
once gives an empty label in the last used size.

A click on a size fills the fields for the width, the height and the gap, and you
can type them too. **Empty**, or Enter, then makes a label of that size. Measure
your label: the name on the box is often not exact.

**My sizes** are sizes with a name of your own. Make one with **Save this size…**
in the settings of the label, which you see while nothing is selected. It also
keeps how the label is turned on the roll. A width or height that you type is
another size, which is not turned. The button beside a size deletes it at once.

The ready-made designs are a price tag, a shelf label with EAN-13, a food label,
an address label, an asset tag with a QR code and a box label, in the language of
the window. A design opens as a new label without a file name, so it is never
written over: put your own words in place of the sample ones. The two dates of
the food label are calculated from today.

**Save as design…**, in the menu of **Save as**, keeps the label as a design of
your own. A design with the same name is replaced, after the window has said so.
The button on a design of your own deletes it, after a question. Your designs are
label files in `~/.local/share/barchasb/designs/`, so you can copy them into the
same folder on another computer. The pictures are inside them, except
[pictures from the list](#a-picture-for-every-row). A list is not: the design
holds the full path of its file.

### New versions

When the window starts, it asks GitHub for the newest release. If that is another
program than yours, a button such as **Get 0.6.0** at the top opens its page, with
what is new and the file to download. Nothing is installed by itself. To compare,
the window uses the checksum (SHA-256) of the program.

Nothing of you or your labels is sent, but GitHub sees your IP address, as for
every page. To switch it off, start the window with an empty `BARCHASB_LATEST`:

```sh
BARCHASB_LATEST= barchasb-app
```

A program that you have built yourself does not ask.

## Lists

With a list you print one label for each product. Press **List** (Ctrl+L) and
open a CSV or Excel file (`.csv`, `.tsv`, `.txt`, `.xlsx`, `.xlsm`, `.xls` or
`.ods`). The first row holds the names of the columns, every other row is one
product, and empty rows are skipped. A CSV file must be UTF-8 (in Excel: "CSV
UTF-8"). Of an Excel file with several sheets, choose the sheet beside the name
of the file, above the table. [examples/products.json](../examples/products.json)
is a label with the list [examples/products.csv](../examples/products.csv).

Write `{name}` in a text, barcode or QR code to get the value of the column
`name` there; the buttons under the field do it for you. `{today}` is today's
date, also without a list.

The GS1 codes can take their fields from columns too, such as
`(01){code}(17){expiry}`. `(01)` holds 14 digits: for an EAN-13 number write
`(01)0{code}`. A date in GS1 data is a Gregorian date in six digits: year, month,
day, so 31 December 2026 is `261231`. Keep such columns as text, as Excel drops a
0 in front.

You can search in the list (**Ctrl+F**) to show only the matching rows; Enter
steps through them on the label and Esc clears the search. You can also change
values and add rows and columns in the window. **Save list** writes the CSV
file. An Excel file is never written: its list is saved as a new CSV file, which
the label uses from then on. The file is read again when the label is opened and
before each print.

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

### A picture for every row

With a list, **Image** asks where the picture comes from. **One picture** is one
file, as above. **From the list** adds a picture that can be another one for every
row. In its settings, write the column with the file names, such as `{photo}`, or
a path around a column, such as `pictures/{code}.jpg`. A path that is not a full
one starts at the folder of the list. The setting **Picture** changes a picture
from one kind to the other.

These pictures are not stored in the label: the files must stay where they are. A
row with an empty value has no picture and is yellow. A row whose file is missing,
or is not a picture, is red. After you have changed a picture file, press **Read
again**: until then the window can show the old one. The print itself always reads
the files again.

[examples/products-with-pictures.json](../examples/products-with-pictures.json)
is a label with a picture for every row.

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

## The printer

In the print window, the gear beside the printer opens its settings. They are
kept for each printer, in `~/.config/barchasb/printers.json`.

- **Darkness** (0 to 15) and **Speed** (1 to 14 inches per second). With **as in
  the printer** (the default), nothing is sent for it, so the printer keeps what
  it was told last.
- **Shift right** and **Shift down** move the print by up to 10 mm, for a print
  that does not sit well on the label. Right and down are meant with the edge that
  comes out of the printer first at the top; a shift below 0 goes left or up.
  What is moved over the edge of the label is not printed, and the preview does
  not show the shift.

Under the printer, **The print system reports** says whether it is ready,
printing or stopped, and what is wrong, such as no paper. It is only a hint and
never stops a print: it can be old, and go on saying "No paper" after paper was
put in.

Every print is written into the log, `~/.local/share/barchasb/log.csv`, one line
with: the time, the printer, the full path of the label file (empty if it was
never saved), how many labels, and the rows of the list. It holds no values of
the list. **Printed so far** shows the last 100 prints. You can delete the file
at any time.

## The command

```sh
# Save a picture of the label.
barchasb preview examples/test-label.json label.png

# Print it: label file, printer name, number of copies.
barchasb print examples/test-label.json MY-PRINTER 1
```

`lpstat -e` lists the names of your printers. The command uses the settings of
the printer, and its prints are in the log too.

The command cannot fill in values. It refuses a label with a list, a formula or
`{today}`: print such a label from the window.
