//! The icons: Lucide (ISC, see `app/icons/lucide/LICENSE`), drawn in the colour
//! of the text around them.

use nsh_core::element::ImageSrc;
use nsh_core::prelude::*;

macro_rules! icons {
    ($($name:ident = $file:literal,)*) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Icon {
            $($name,)*
        }

        impl Icon {
            fn markup(self) -> &'static str {
                match self {
                    $(Icon::$name => include_str!(concat!("../../icons/lucide/", $file, ".svg")),)*
                }
            }
        }
    };
}

nsh_core::static_reactive!(Icon: Icon);

icons! {
    AlignCenterHorizontal = "align-center-horizontal",
    AlignCenterVertical = "align-center-vertical",
    AlignEndHorizontal = "align-end-horizontal",
    AlignEndVertical = "align-end-vertical",
    AlignStartHorizontal = "align-start-horizontal",
    AlignStartVertical = "align-start-vertical",
    AlignVerticalJustifyCenter = "align-vertical-justify-center",
    AlignVerticalJustifyEnd = "align-vertical-justify-end",
    AlignVerticalJustifyStart = "align-vertical-justify-start",
    Barcode = "barcode",
    BookmarkPlus = "bookmark-plus",
    BringToFront = "bring-to-front",
    Check = "check",
    ChevronDown = "chevron-down",
    ChevronLeft = "chevron-left",
    ChevronRight = "chevron-right",
    ChevronsUpDown = "chevrons-up-down",
    Circle = "circle",
    Copy = "copy",
    Download = "download",
    Ellipsis = "ellipsis",
    FilePlus = "file-plus",
    FolderOpen = "folder-open",
    Grid3x3 = "grid-3x3",
    Group = "group",
    Image = "image",
    Italic = "italic",
    Lock = "lock",
    LockOpen = "lock-open",
    Maximize = "maximize",
    Maximize2 = "maximize-2",
    Minimize2 = "minimize-2",
    Minus = "minus",
    Moon = "moon",
    Plus = "plus",
    Printer = "printer",
    PrinterX = "printer-x",
    QrCode = "qr-code",
    Redo2 = "redo-2",
    RotateCw = "rotate-cw",
    RotateCwSquare = "rotate-cw-square",
    Save = "save",
    SavePen = "save-pen",
    ScanBarcode = "scan-barcode",
    Search = "search",
    SendToBack = "send-to-back",
    Settings = "settings",
    Square = "square",
    SquareAxisDashedHorizontal = "square-axis-dashed-horizontal",
    SquareAxisDashedVertical = "square-axis-dashed-vertical",
    Sun = "sun",
    Table = "table",
    TextAlignCenter = "text-align-center",
    TextAlignEnd = "text-align-end",
    TextAlignJustify = "text-align-justify",
    TextAlignStart = "text-align-start",
    Trash = "trash",
    Trash2 = "trash-2",
    Type = "type",
    Underline = "underline",
    Undo2 = "undo-2",
    Ungroup = "ungroup",
    Unlink = "unlink",
    X = "x",
    ZoomIn = "zoom-in",
    ZoomOut = "zoom-out",
}

/// The icon at 16 points; chain `.size(..)` for another. It can change with a
/// closure.
pub fn icon(icon: impl IntoReactive<Icon> + 'static) -> Svg {
    let icon = icon.into_reactive();
    svg(move || ImageSrc::svg_markup(icon.get().markup()))
        .size(px(16.0))
        .flex_shrink_0()
}
