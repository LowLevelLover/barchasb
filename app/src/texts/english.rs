//! Every text of the window in English. `persian.rs` has the same in Persian.

use nsh_core::prelude::LayoutDirection;

use super::*;
use crate::grid::{STEPS_IN, STEPS_MM};
use crate::unit;

/// The names as they stand inside a sentence.
fn name_in_sentence(kind: ObjectType) -> &'static str {
    match kind {
        ObjectType::Text => "text",
        ObjectType::Code128 => "Code 128",
        ObjectType::Qr => "QR code",
        ObjectType::Ean13 => "EAN-13",
        ObjectType::Barcode => "barcode",
        ObjectType::Rectangle => "rectangle",
        ObjectType::Ellipse => "ellipse",
        ObjectType::Line => "line",
        ObjectType::Image => "image",
    }
}

fn one_row_or_more(count: usize) -> String {
    if count == 1 {
        "1 row".to_string()
    } else {
        format!("{count} rows")
    }
}

fn one_label_or_more(count: usize) -> String {
    if count == 1 {
        "1 label".to_string()
    } else {
        format!("{count} labels")
    }
}

/// A sentence that may start with a name, which stays left to right also when
/// the name is Persian.
fn left_to_right(sentence: String) -> String {
    format!("\u{200e}{sentence}")
}

pub static ENGLISH: Texts = Texts {
    direction: LayoutDirection::Ltr,
    other_language: "فارسی",
    number: |number| number.to_string(),
    with_unit: |name, unit| match unit {
        Unit::Mm => format!("{name} (mm)"),
        Unit::Inch => format!("{name} (in)"),
    },
    message: |message| left_to_right(message.to_string()),
    close: "Close",
    object_names: |kind| match kind {
        ObjectType::Text => "Text",
        ObjectType::Code128 => "Code 128",
        ObjectType::Qr => "QR code",
        ObjectType::Ean13 => "EAN-13",
        ObjectType::Barcode => "More codes",
        ObjectType::Rectangle => "Rectangle",
        ObjectType::Ellipse => "Ellipse",
        ObjectType::Line => "Line",
        ObjectType::Image => "Image",
    },
    object_error: |kind, message| format!("This {} {message}", name_in_sentence(kind)),
    new_text: "Text",
    canvas: Canvas {
        out_of_printer: "Out of the printer",
    },
    top_bar: TopBar {
        new: "New (Ctrl+N)",
        open: "Open (Ctrl+O)",
        recent: "Recent files",
        save: "Save (Ctrl+S)",
        save_as: "Save as",
        save_as_file: "Save as… (Ctrl+Shift+S)",
        save_as_design: "Save as design…",
        undo: "Undo (Ctrl+Z)",
        redo: "Redo (Ctrl+Shift+Z)",
        zoom_in: "Zoom in (Ctrl+plus)",
        zoom_out: "Zoom out (Ctrl+minus)",
        fit: "Fit to window (Ctrl+0)",
        zoom: |percent| format!("{percent}%"),
        grid: "Grid",
        grid_size: "Grid size",
        grid_step: |step, unit| match unit {
            Unit::Mm => format!("{} mm", STEPS_MM[step]),
            Unit::Inch => {
                let (top, bottom) = STEPS_IN[step];
                format!("{top}/{bottom} in")
            }
        },
        light_theme: "Light theme",
        dark_theme: "Dark theme",
        list: "List",
        list_hint: "List (Ctrl+L)",
        print: "Print",
        print_hint: "Print (Ctrl+P)",
        newer_release: |version| format!("Get {version}"),
        newer_release_hint: |version| format!("Barchasb {version} is out. Open its page on GitHub"),
        untitled: "Untitled",
        unsaved: "Unsaved changes",
    },
    add_bar: |kind| format!("Add {}", name_in_sentence(kind)),
    new_label: NewLabel {
        title: "New label",
        own_sizes: "My sizes",
        common_sizes: "Common sizes",
        measure: "Measure your label: the name on the box is often not exact.",
        size: |width, height, unit| {
            format!(
                "{} × {}",
                unit::value(width, unit),
                unit::value(height, unit)
            )
        },
        delete_size: |name| format!("Delete the size {name}"),
        empty: "Empty",
        designs: |name| match name {
            "price-tag" => Some("Price tag"),
            "shelf-label" => Some("Shelf label"),
            "food" => Some("Food"),
            "address" => Some("Address"),
            "asset-tag" => Some("Asset tag"),
            "box-label" => Some("Box label"),
            _ => None,
        },
        delete_design: |name| format!("Delete the design {name}"),
        delete_question: |name| format!("Delete the design “{name}”?"),
        delete_body: "It cannot be brought back.",
        delete: "Delete",
        cancel: "Cancel",
    },
    naming: Naming {
        size: "Save this size",
        design: "Save as design",
        name: "Name",
        taken: "This name is taken. The old one will be replaced.",
        cancel: "Cancel",
        save: "Save",
        replace: "Replace",
    },
    settings: Settings {
        label: "Label",
        width: "Width",
        height: "Height",
        gap: "Gap",
        turn_label: "Turn label",
        save_size: "Save this size…",
        unit: "Unit",
        mm: "mm",
        inch: "inch",
        lock_aspect: "Lock aspect ratio",
        x: "X",
        y: "Y",
        several: |count| format!("{count} objects selected"),
        group: |count| format!("Group of {count} objects"),
        align_start: "Align left",
        align_centre: "Align centre",
        align_end: "Align right",
        align_top: "Align top",
        align_middle: "Align middle",
        align_bottom: "Align bottom",
        rotate: "Rotate",
        duplicate: "Duplicate (Ctrl+D)",
        to_front: "Bring to front (Ctrl+])",
        to_back: "Send to back (Ctrl+[)",
        lock: "Lock",
        unlock: "Unlock",
        not_printed: "Do not print",
        flip_horizontal: "Flip left to right",
        flip_vertical: "Flip top to bottom",
        make_group: "Group (Ctrl+G)",
        ungroup: "Ungroup (Ctrl+Shift+G)",
        delete: "Delete (Del)",
        text: "Text",
        font: "Font",
        no_font: "No font has this name.",
        font_missing: |font, instead| {
            format!(
                "The font \"{font}\" is not installed any more. This text has {instead} instead."
            )
        },
        size: "Size (pt)",
        regular: "Regular",
        bold: "Bold",
        italic: "Italic",
        underline: "Underline",
        line_spacing: "Line spacing",
        text_align: "Alignment",
        automatic: "Automatic",
        automatic_hint: "Persian to the right, English to the left",
        left: "Left",
        center: "Centre",
        right: "Right",
        justify: "Justify",
        vertical_align: "Vertical alignment",
        top: "Top",
        middle: "Middle",
        bottom: "Bottom",
        wrap: "Line breaks",
        wrap_words: "At words",
        wrap_letters: "Anywhere",
        wrap_none: "Only with Enter",
        background: "Background",
        background_none: "None",
        data: "Data",
        show_text: "Show the value",
        kind: "Kind",
        kinds: Kinds {
            shop: "Shop",
            stock: "Cartons and stock",
            square: "2D",
            gs1: "GS1",
        },
        value_place: "Place of the value",
        below: "Below",
        above: "Above",
        inside: "Inside",
        see_through: "See-through",
        white: "White",
        black: "Black",
        line: "Line",
        corner: "Corner",
        picture: "Picture",
        one_picture: "One picture",
        from_list: "From the list",
        picture_file: "File (in the folder of the list)",
        replace_picture: "Replace picture",
        style: "Black and white",
        sharp: "Sharp",
        sharp_hint: "For logos and drawings without shading",
        smooth: "Smooth",
        smooth_hint: "For logos with jagged edges",
        dots: "Dots",
        dots_hint: "For photos and drawings with shading",
        lightness: "Lightness",
        detail: "Detail",
        dot_size: "Dot size",
        small: "Small",
        medium: "Medium",
        large: "Large",
    },
    files: Files {
        label_files: "Label files",
        pictures: "Pictures",
        new_name: "label.barchasb",
        lists: "Lists",
        problem: "That did not work",
        ok: "OK",
    },
    unsaved: Unsaved {
        title: "Save your changes?",
        body: "The label has changes that are not saved.",
        list_body: "The list has changes that are not saved.",
        both_body: "The label and the list have changes that are not saved.",
        save: "Save",
        discard: "Don't save",
        cancel: "Cancel",
    },
    list: List {
        open: "Open list…",
        change: "Change list…",
        read_again: "Read again",
        remove: "Remove the list",
        save: "Save list",
        row: "Row",
        column: "Column",
        rows: one_row_or_more,
        matching_rows: |shown, total| format!("{shown} of {}", one_row_or_more(total)),
        search: "Search",
        search_hint: "Search…",
        clear_search: "Clear search",
        no_matches: "No matching rows",
        not_saved: "not saved",
        no_list: "No list",
        sheet: "Sheet",
        fill: "Fill the page",
        back: "Show the label",
        close: "Close the list (Ctrl+L)",
        height: "Height of the list",
        tick: |row| format!("Tick row {row}"),
        cell: |column, row| left_to_right(format!("{column}, row {row}")),
        settings: |column| format!("Settings of {column}"),
        formula: "Calculated",
        missing: |file, message| {
            format!(
                "The list of this label could not be read: {file}. Choose it again with \
                 \"Change list…\". {message}"
            )
        },
        changed: "The list has changed. Look again, then print.",
        changed_unsaved: "The list file was changed by another program, and your own changes \
                          are not saved. Press “Read again” to get the new values. Your own \
                          changes are then lost.",
        unreadable: |file, message| format!("Could not read {file}. {message}"),
    },
    pager: Pager {
        row: "Row",
        of: "of",
        previous: "Previous row (Page Up)",
        next: "Next row (Page Down)",
        yellow: |count| format!("{} to look at", one_row_or_more(count)),
        red: |count| format!("{} cannot be printed", one_row_or_more(count)),
    },
    insert: Insert {
        from_list: "Insert from the list",
        other: "Insert",
        value: |column| format!("Insert {column}"),
    },
    column: Column {
        title: |name| format!("Column “{name}”"),
        new_title: "New column",
        name: "Name",
        show_as: "Show as",
        text: "Text",
        number: "Number",
        date: "Date",
        barcode: "Barcode",
        digits: "Digits",
        decimals: "Digits after the point",
        as_in_list: "As in the list",
        thousands: |persian| {
            let number = if persian {
                "۱٬۲۵۰٬۰۰۰"
            } else {
                "1,250,000"
            };
            format!("Separate the thousands ({number})")
        },
        date_style: "Style",
        formula: "Formula (empty: the value from the list)",
        new_formula: "Formula (empty: an empty column)",
        own_formula: "Formula",
        removes: "Without a formula this column is removed.",
        becomes: |row, value| {
            let value = if value.is_empty() { "empty" } else { value };
            format!("Row {row}: {value} becomes")
        },
        new: |row| format!("Row {row} becomes"),
        wrong_name: "A name cannot hold { } or \".",
        name_taken: "There is already a column with this name.",
        cancel: "Cancel",
        done: "Done",
    },
    print: Print {
        title: "Print",
        printer: "Printer",
        copies: "Copies",
        print: "Print",
        print_labels: |count| format!("Print {}", one_label_or_more(count)),
        looking: "Looking for printers…",
        no_printer: "No printer was found.",
        look_again: "Look again",
        wrong_copies: "Copies must be a whole number from 1 to 9999.",
        too_many: "At most 9999 labels can be printed at once.",
        fix_first: "Fix this first:",
        sent: |printer| format!("Sent to {printer}."),
        products: "Products",
        all: |count| format!("All {count}"),
        current: |row| format!("Only the one on the label (row {row})"),
        ticked: |count| format!("The rows ticked in the list ({count})"),
        typed: "These rows:",
        typed_hint: "1-5, 8",
        wrong_rows: |count| format!("Write rows from 1 to {count}, such as 1-5, 8."),
        of_these: "Of these",
        parity_all: "All",
        odd: "Odd (1, 3, 5)",
        even: "Even (2, 4, 6)",
        copies_of_each: "Copies of each",
        from_column: "From the column",
        column: "Column",
        always: "Always",
        order: "Order",
        together: "1 1 2 2 3 3",
        rounds: "1 2 3 1 2 3",
        last_first: "Last row first",
        summary: |products| {
            if products == 1 {
                "1 product, ".to_string()
            } else {
                format!("{products} products, ")
            }
        },
        will_be_used: one_label_or_more,
        used: " will be used",
        checking: |done, total| format!("Checking {done} of {total}…"),
        must_fix: |rows| format!("{rows} must be fixed first."),
        row_names: |rows| {
            let names: Vec<String> = rows.iter().take(5).map(usize::to_string).collect();
            let names = names.join(", ");
            if rows.len() > 5 {
                format!("Rows {names} and {} more", rows.len() - 5)
            } else if rows.len() == 1 {
                format!("Row {names}")
            } else {
                format!("Rows {names}")
            }
        },
        bad_copies: |row| format!("Row {row}: the number of copies is not a whole number."),
        filter_all: |count| format!("All {count}"),
        filter_problems: |count| format!("With problems {count}"),
        must_be_fixed: "must be fixed",
        please_look: "please look",
        show_row: |row| format!("Show row {row} on the label"),
        smaller: |name, from, to| {
            left_to_right(format!("{name} is smaller to fit: {from} → {to} pt"))
        },
        overlaps: |name, other| left_to_right(format!("{name} and {other} overlap")),
        empty: |column| left_to_right(format!("{column} is empty")),
        the_object: |kind| format!("the {}", name_in_sentence(kind)),
        printed_so_far: "Printed so far",
        reports: "The print system reports:",
        statuses: Statuses {
            idle: "Ready",
            printing: "Printing",
            stopped: "Stopped",
        },
        alerts: |word| match word {
            "media-empty" => Some("No paper"),
            "door-open" => Some("Open"),
            "offline" => Some("Offline"),
            "connecting-to-device" => Some("Connecting"),
            _ => None,
        },
        not_logged: "This print is not in the log:",
    },
    printer: Printer {
        title: |printer| format!("Settings of {printer}"),
        darkness: "Darkness",
        darkness_as_is: "Darkness: as in the printer",
        speed: "Speed (inches per second)",
        speed_as_is: "Speed: as in the printer",
        shift_right: "Shift right",
        shift_down: "Shift down",
        shift_hint: "Right and down are meant with the edge that comes out of the printer first \
                     at the top. A shift below 0 goes left or up.",
        cancel: "Cancel",
        save: "Save",
    },
    printed: Printed {
        title: "Printed so far",
        last: "The last 100 prints, the newest first.",
        nothing: "Nothing was printed yet.",
        time: "Time",
        printer: "Printer",
        label: "Label",
        labels: "Labels",
        rows: "Rows",
    },
};
