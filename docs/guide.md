# User guide

[Barchasb](../README.md) · [Label files](label-files.md) · [راهنمای فارسی](../README.fa.md)

- [The window](#the-window)
- [Lists](#lists): one label for every product, with [formulas](#columns-and-formulas)
- [The printer](#the-printer): its settings, its state, and the log of the prints
- [The command](#the-command)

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

Below the field of a text are its settings. Beside the weight are **Italic** and
**Underline**. **Line spacing** says how far the lines are apart. **Line
breaks** says where a long line breaks: **At words**, **Anywhere**, also inside
a word, or **Only with Enter**, so that a long line makes the text smaller. A
white or black **Background** fills the box and hides what is behind it; on
black the letters are white.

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
UTF-8"). [examples/products.json](../examples/products.json) is a label with the
list [examples/products.csv](../examples/products.csv).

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
