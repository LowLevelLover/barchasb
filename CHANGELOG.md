# Changelog

What changed in each version of Barchasb, for the people who use it. The format is that of [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the version numbers follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

The changelog begins with version 0.5.0. For the versions before it, see the [releases](https://github.com/LowLevelLover/barchasb/releases).

## [0.8.0] - 2027-01-02

### Added

- **Search in the list** (**Ctrl+F**): filters the rows shown in the table across file and calculated columns (case-insensitive, with Persian and Arabic digits and letters unified), **Enter** steps through matching rows on the label, and **Esc** clears the search.
- **Recent files**: the arrow beside **Open** lists up to 8 recently opened or saved labels.
- **A helper grid** beside the zoom buttons, with steps of 1, 2, 5 or 10 mm (or 1/16, 1/8, 1/4 or 1/2 in) and snapping while moving or resizing.
- **Inches beside millimetres**: switch **Unit** in the label settings to show and type lengths in inches (files and the command stay in millimetres).
- **Justified alignment** for text objects, stretching wrapped lines of a paragraph evenly across the box.

## [0.7.0] - 2026-12-30

### Changed

- **A new window**, made with GTK 4 and without a web view. It looks and works as before, and starts faster.
- **GTK 4.14 or newer is needed**: Ubuntu 24.04, Debian 13, Fedora 40 or newer. For an older system, stay with 0.6.0.
- **Pinned to a dock or task bar? Pin Barchasb again.** Its entry in the menu of programs has a new name, so that KDE shows the right icon.
- **The window forgets its saved choices once**: the language, light or dark, your own label sizes, the last size, the last font and the printer. Your labels, designs, printer settings and the log of the prints stay.
- In the question about unsaved changes, **Enter** now saves the label, so that one Enter too much loses nothing.
- The window can be made as small as 640 × 360, as in a tiling desktop: **List** and **Print** then show only their symbol, and the other windows and the list make room.
- The mouse wheel does not scroll or zoom while something is being dragged on the label.
- While a dialog is open, a screen reader can still read the window behind it.
- On Ubuntu 24.04 (GTK 4.14), thin upper strokes of small letters can look faint at a scale such as 125 %.

### Fixed

- With a list from an Excel file, choosing another sheet and then **Save** in the question showed the wrong data.
- A column `copies` that another program had just added to the list could be missed by the print window.
- After saving a list with empty rows in it, or undoing that, a tick could stand on another row than the one you had ticked.
- What you typed into a cell while the list was being read again was lost.
- After deleting an object while still holding its slider, one **Undo** took back too much.
- A design whose file another program had deleted stayed in the window for a new label, also after **Delete** on it.
- In the print window, going through with **Tab** could change which rows are printed and how often: the box of **These rows** and the number after **Always** were chosen just by being reached.

## [0.6.0] - 2026-12-29

### Added

- **A button when there is a newer version**, at the top of the window. It opens the page of the release, and nothing is installed by itself. To know it, the window asks GitHub when it starts. [How to switch that off](https://github.com/LowLevelLover/barchasb/blob/master/docs/guide.md#new-versions)
- **A package for Nix**: `nix profile add github:LowLevelLover/barchasb`.
- **A website** in [English](https://lowlevellover.github.io/barchasb/) and [Persian](https://lowlevellover.github.io/barchasb/fa/).

### Changed

- A new text begins with the font that you last chose for a text, also after a restart. If that font is not installed any more, the text has Dastkhat and a note says so.

### Fixed

- With a list of many or wide columns, the **Print** button and the settings of the label no longer leave the window. Only the table scrolls sideways.

## [0.5.0] - 2026-12-29

### Added

- **Eleven more kinds of codes** in **More codes**: Data Matrix, PDF417, Aztec, GS1-128, GS1 Data Matrix and the six kinds of GS1 DataBar.
- **GS1 data**, typed with brackets such as `(01)09506000134352(10)ABC`, also with columns of the list. Every field is checked, and wrong data stops the print.
- **A window for a new label** with 40 common sizes and six ready-made designs, in English and Persian: price tag, shelf label, food, address, asset tag and box label.
- **Your own sizes and designs**: keep them with **Save this size…** in the settings of the label and **Save as design…** in the menu of **Save as**.
- **SVG, BMP, GIF and WebP pictures**, besides PNG and JPEG. An SVG is sharp at every size.
- **Another picture for every row** of the list, from a column with file names or a path such as `pictures/{code}.jpg`.
- **More for texts**: italic, underline, the space between lines, how long lines break, and a white or black background.
- **Settings for each printer**: the darkness, the speed and a small shift. The `barchasb` command uses them too.
- **What the printer is doing**, such as "Ready" or "No paper", under its name in the print window.
- **A log of the prints**: when, on which printer, which label and how many. **Printed so far** shows the last 100.

### Changed

- **New** (Ctrl+N) opens the window for a new label. Enter there gives an empty label, as before.
- **Save as** opens a menu.
- Label files from before open and print the same. An older Barchasb cannot open a label that uses something new from this version.

### Fixed

- A long path in an error message no longer runs out of its window.

[Unreleased]: https://github.com/LowLevelLover/barchasb/compare/v0.8.0...HEAD
[0.8.0]: https://github.com/LowLevelLover/barchasb/compare/v0.7.0...v0.8.0
[0.7.0]: https://github.com/LowLevelLover/barchasb/compare/v0.6.0...v0.7.0
[0.6.0]: https://github.com/LowLevelLover/barchasb/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/LowLevelLover/barchasb/compare/v0.4.0...v0.5.0
