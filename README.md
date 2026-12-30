<div align="center">

<img src="app/icons/icon.svg" alt="" width="144" height="144" />

# Barchasb

**Design labels with the mouse. Print one, or one for every row of a spreadsheet.**

[![Release](https://img.shields.io/github/v/release/LowLevelLover/barchasb?color=ffb300&label=release)](https://github.com/LowLevelLover/barchasb/releases)
[![Licence: GPL-3.0-or-later](https://img.shields.io/badge/licence-GPL--3.0--or--later-2b2c33)](LICENSE)
[![Platform: Linux x86-64](https://img.shields.io/badge/platform-Linux%20x86--64-2b2c33)](#installation)

[Website](https://lowlevellover.github.io/barchasb/) ·
[Installation](#installation) ·
[Quick start](#quick-start) ·
[User guide](docs/guide.md) ·
[Label files](docs/label-files.md) ·
[Roadmap](#roadmap) ·
[فارسی](README.fa.md)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/editor-dark.png" />
  <img src="docs/images/editor-light.png" alt="The Barchasb window: a coffee label with a price, a barcode and a QR code, above the list of products it is filled from" />
</picture>

</div>

Barchasb (برچسب, Persian for “label”) is a free label designer for TSPL label
printers. It has a window to draw and print labels, and a `barchasb` command that
previews and prints the same files. Everything runs on your own computer, without
an account.

## Features

- **What you see is what is printed.** The window shows the same dots that go to
  the printer.
- **Sizes and designs to start from.** Common label sizes and your own, and
  ready-made designs for price tags, shelves, food, addresses, assets and boxes.
  Save your own designs too.
- **Labels from a list.** Open a CSV or Excel file, write `{name}` or `{price}`
  on the label, and print one label for each row, also with another picture on
  each.
- **Formulas.** Calculate prices and dates: `round({price} * 1.1, -3)` or
  `months({today}, 6)`.
- **A check before every print.** You see each label first. A value that cannot
  be printed stops the print, and a text that had to shrink is marked.
- **Settings for each printer.** Darkness, speed and a small shift, what the print
  system says about the printer, and a log of every print.
- **Twenty-two kinds of codes.** QR, Code 128, EAN-13, EAN-8, UPC-A, UPC-E,
  ISBN, ITF-14, Code 39, Code 93, Codabar, Data Matrix, PDF417, Aztec, GS1-128,
  GS1 Data Matrix and six kinds of GS1 DataBar.
- **A real editor.** Snapping, groups, locks, alignment, undo, copy and paste
  between windows, and italic, underlined or white-on-black text.
- **Pictures for thermal paper.** PNG, JPEG, BMP, GIF, WebP and SVG files, and
  three ways to turn logos and photos into clean black and white.
- **Persian and English.** Both in the window and on the label, with right-to-left
  text, Persian digits and the Persian calendar.
- **Open files.** A `.barchasb` file is a ZIP file with JSON and pictures inside,
  and [fully described](docs/label-files.md).

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/print-dark.png" />
  <img src="docs/images/print-light.png" alt="The print window: a picture of each of eight labels. One is marked, because its name was made smaller to fit" />
</picture>

## Printers

Barchasb prints on label printers that understand **TSPL**, have **300 dpi**, and
are set up in CUPS. A label can be up to **108 mm** wide. It is tested with the
**Meva MBP-4300 Pro**, which is the same printer as the 4BARCODE 4B-3044TH.

Printers with 203 and 600 dpi, and with ZPL, are [planned](roadmap/printing.md).

## Installation

Barchasb runs on Linux (x86-64): Ubuntu 24.04 or newer, Debian 13 or newer,
Fedora 40 or newer. It needs GTK 4.14 or newer for the window and CUPS for
printing. For an older system, such as Ubuntu 22.04 or Debian 12, take
[version 0.6.0](https://github.com/LowLevelLover/barchasb/releases/tag/v0.6.0),
which needs `libwebkit2gtk-4.1-0` in place of `libgtk-4-1` below.

The window can be made as small as 640 × 360, as a tiling desktop may do. It is
tried with Hyprland, Sway, openbox (X11), GNOME Shell and KDE's KWin, the last
two without a full desktop around them.

1. Install what it needs:

   ```sh
   sudo apt install libgtk-4-1 cups-client desktop-file-utils
   ```

   On Fedora: `sudo dnf install gtk4 cups-client desktop-file-utils`

2. Download `barchasb-linux-x86_64.tar.gz` from the
   [releases](https://github.com/LowLevelLover/barchasb/releases).

3. Unpack and install it:

   ```sh
   tar -xzf barchasb-linux-x86_64.tar.gz
   ./barchasb/install.sh
   ```

`install.sh` puts Barchasb into the menu of programs and opens `.barchasb` files
with a double click. It is only for your user, in `~/.local`, and needs no root.
You can also start `./barchasb/barchasb-app` without installing it.

When it starts, the window asks GitHub if there is a newer version, and then shows
a button for it at the top. [How to switch that off](docs/guide.md#new-versions)

### With Nix

```sh
nix profile add github:LowLevelLover/barchasb
nix profile upgrade barchasb # later, for a new version
```

To open `.barchasb` files with a double click too, run this once and log in again:

```sh
install -D -m 644 ~/.nix-profile/share/mime/packages/barchasb.xml ~/.local/share/mime/packages/barchasb.xml
update-mime-database ~/.local/share/mime
xdg-mime default org.barchasb.designer.desktop application/x-barchasb
```

To build it yourself, see [Development](#development).

## Quick start

**In the window**

1. Press **New** and pick a design. For an empty label, pick the size of your
   labels, or type their width, height and gap, and press **Empty**.
2. Add texts, codes, shapes and pictures with the buttons on the left.
3. Press **List** and open a CSV or Excel file, if you want a label for each row.
   The buttons under a text put the columns into it.
4. Press **Print**, look at the labels, and print them.

[examples/products.json](examples/products.json) is a finished label with a list
to try.

**In the terminal**

```sh
# Save a picture of the label.
barchasb preview examples/test-label.json label.png

# Print it: label file, printer name, number of copies.
barchasb print examples/test-label.json MY-PRINTER 1
```

The command prints single labels. A label with a list, a formula or `{today}` is
printed from the window.

## Documentation

| Page | What is in it |
|---|---|
| [User guide](docs/guide.md) | The window and its keys, lists, formulas, the printer, and the command |
| [Label files](docs/label-files.md) | Every field of a label, to write one by hand or from another program |
| [راهنمای فارسی](README.fa.md) | The user guide in Persian |
| [Examples](examples) | Labels to open and change |

## Development

Barchasb is written in Rust. The window is made with
[NSH (Native Shell)](https://github.com/longbridge/nsh), which draws it with
GTK 4. The tools come from [Nix](https://nixos.org):

```sh
nix develop
cargo build --release -p barchasb-app   # the window: target/release/barchasb-app
cargo build --release                   # the command: target/release/barchasb
```

| Folder | What is in it |
|---|---|
| `src` | The core (labels, drawing, codes, lists, TSPL) and the command |
| `app` | The window |
| `tests`, `app/tests` | The tests of the core, and of the window |
| `site` | The website. `app/tests/site.py` makes its pictures from the real window |

Run the tests in the same shell. None of them can reach a real printer:

```sh
cargo test                                # reads the printed codes back with zbarimg and ZXing
cargo test -p barchasb-app                # the window, without a screen
python3 app/tests/real_window.py check    # uses the real window like a person, on a hidden screen
```

Bug reports and ideas are welcome in the
[issues](https://github.com/LowLevelLover/barchasb/issues). For a bug, add the
label file and the name of your printer if you can. Before a larger change, read
the [rules](roadmap/README.md#rules-for-every-part) that all parts follow.

## Roadmap

These features are planned, not built yet. Each area has a complete
[plan](roadmap/README.md).

| Area | What comes |
|---|---|
| [Barcodes](roadmap/barcodes.md) | MSI and postal codes |
| [Editing](roadmap/editing.md) | Recent files, a grid, and inches |
| [Shapes and pictures](roadmap/shapes-and-pictures.md) | More lines and shapes, shadows, tables |
| [Text](roadmap/text.md) | Several styles in one text, lines without a value left out, symbols, text effects, text around shapes |
| [Data](roadmap/data.md) | The time and more dates, conditions, own values without a list, values asked for or scanned when printing, serial numbers |
| [Printing and labels](roadmap/printing.md) | PDF and PNG files, several labels side by side, round labels and continuous rolls, 203 and 600 dpi, ZPL, normal printers, sheets |
| [Templates and platforms](roadmap/templates-and-platform.md) | Lists in the command, Windows and macOS |

## Licence

Barchasb is free software under the [GNU General Public License](LICENSE),
version 3 or later. The built-in Dastkhat font is under the
[SIL Open Font License](assets/fonts/OFL.txt).
