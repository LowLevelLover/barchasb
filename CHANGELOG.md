# Changelog

What changed in each version of Barchasb, for the people who use it. The format is that of [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the version numbers follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

The changelog begins with version 0.5.0. For the versions before it, see the [releases](https://github.com/LowLevelLover/barchasb/releases).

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

[0.6.0]: https://github.com/LowLevelLover/barchasb/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/LowLevelLover/barchasb/compare/v0.4.0...v0.5.0
