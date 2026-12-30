//! New objects and labels, and what the window needs to know about each kind of
//! object.

use std::sync::atomic::{AtomicU32, Ordering};

use barchasb::label::{
    Area, Barcode, Code128, DEFAULT_FONT, DEFAULT_VALUE_SIZE_PT, DotSize, Ean13, Ellipse, Image,
    ImageStyle, Kind, Label, Line, Object, Qr, Rectangle, Text, ValuePlace, ValueText,
    VerticalAlign,
};
use serde::{Deserialize, Serialize};

use crate::texts::texts;

/// The size of a label, and how it lies on the roll.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
pub struct Size {
    pub width_mm: f32,
    pub height_mm: f32,
    pub gap_mm: f32,
    /// How far the label is turned when it is put on the roll.
    #[serde(default)]
    pub rotation: i32,
}

impl Default for Size {
    fn default() -> Size {
        Size {
            width_mm: 100.0,
            height_mm: 60.0,
            gap_mm: 2.0,
            rotation: 0,
        }
    }
}

impl Size {
    /// The size of this label.
    pub fn of(label: &Label) -> Size {
        Size {
            width_mm: label.width_mm,
            height_mm: label.height_mm,
            gap_mm: label.gap_mm,
            rotation: label.rotation,
        }
    }
}

pub fn empty_label(size: Size) -> Label {
    Label {
        width_mm: size.width_mm,
        height_mm: size.height_mm,
        gap_mm: size.gap_mm,
        rotation: size.rotation,
        list: None,
        columns: Default::default(),
        objects: Vec::new(),
    }
}

/// A number that no other object has had.
pub fn next_id() -> u32 {
    static LAST: AtomicU32 = AtomicU32::new(0);
    LAST.fetch_add(1, Ordering::Relaxed) + 1
}

/// Numbers the objects of a label that was read from a file.
pub fn give_ids(label: &mut Label) {
    for object in &mut label.objects {
        object.area_mut().id = next_id();
    }
}

/// The nine tools that add an object.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ObjectType {
    Text,
    Code128,
    Qr,
    Ean13,
    /// A barcode of “More codes”.
    Barcode,
    Rectangle,
    Ellipse,
    Line,
    Image,
}

impl ObjectType {
    pub fn of(object: &Object) -> ObjectType {
        match object {
            Object::Text(_) => ObjectType::Text,
            Object::Code128(_) => ObjectType::Code128,
            Object::Qr(_) => ObjectType::Qr,
            Object::Ean13(_) => ObjectType::Ean13,
            Object::Barcode(_) => ObjectType::Barcode,
            Object::Rectangle(_) => ObjectType::Rectangle,
            Object::Ellipse(_) => ObjectType::Ellipse,
            Object::Line(_) => ObjectType::Line,
            Object::Image(_) => ObjectType::Image,
        }
    }
}

/// The groups of the kinds of “More codes”.
#[derive(Clone, Copy, PartialEq)]
pub enum KindGroup {
    Shop,
    Stock,
    Square,
    Gs1,
}

/// The kinds with digits between their bars. Only the font of these can be chosen.
pub const SHOP_KINDS: [Kind; 4] = [Kind::UpcA, Kind::UpcE, Kind::Ean8, Kind::Isbn];

/// The 2D codes. Their value is never written.
pub const KINDS_WITHOUT_VALUE: [Kind; 4] = [
    Kind::DataMatrix,
    Kind::Pdf417,
    Kind::Aztec,
    Kind::Gs1DataMatrix,
];

/// All kinds, in the groups that the window shows.
pub const KIND_GROUPS: [(KindGroup, &[Kind]); 4] = [
    (KindGroup::Shop, &SHOP_KINDS),
    (
        KindGroup::Stock,
        &[Kind::Itf14, Kind::Code39, Kind::Code93, Kind::Codabar],
    ),
    (
        KindGroup::Square,
        &[Kind::DataMatrix, Kind::Pdf417, Kind::Aztec],
    ),
    (
        KindGroup::Gs1,
        &[
            Kind::Gs1_128,
            Kind::Gs1DataMatrix,
            Kind::DatabarOmni,
            Kind::DatabarStacked,
            Kind::DatabarStackedOmni,
            Kind::DatabarLimited,
            Kind::DatabarExpanded,
            Kind::DatabarExpandedStacked,
        ],
    ),
];

/// The title of a group of kinds, in the language of the window.
pub fn group_title(group: KindGroup) -> &'static str {
    let words = &texts().settings.kinds;
    match group {
        KindGroup::Shop => words.shop,
        KindGroup::Stock => words.stock,
        KindGroup::Square => words.square,
        KindGroup::Gs1 => words.gs1,
    }
}

/// The same in every language.
pub fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::UpcA => "UPC-A",
        Kind::UpcE => "UPC-E",
        Kind::Ean8 => "EAN-8",
        Kind::Isbn => "ISBN",
        Kind::Itf14 => "ITF-14",
        Kind::Code39 => "Code 39",
        Kind::Code93 => "Code 93",
        Kind::Codabar => "Codabar",
        Kind::DataMatrix => "Data Matrix",
        Kind::Pdf417 => "PDF417",
        Kind::Aztec => "Aztec",
        Kind::Gs1_128 => "GS1-128",
        Kind::Gs1DataMatrix => "GS1 Data Matrix",
        Kind::DatabarOmni => "DataBar Omni",
        Kind::DatabarStacked => "DataBar Stacked",
        Kind::DatabarStackedOmni => "DataBar Stacked Omni",
        Kind::DatabarLimited => "DataBar Limited",
        Kind::DatabarExpanded => "DataBar Expanded",
        Kind::DatabarExpandedStacked => "DataBar Expanded Stacked",
    }
}

/// The data of a new barcode.
pub fn sample(kind: Kind) -> &'static str {
    match kind {
        Kind::UpcA => "03600029145",
        Kind::UpcE => "0123456",
        Kind::Ean8 => "9638507",
        Kind::Isbn => "978-0-306-40615-7",
        Kind::Itf14 => "0952123454321",
        Kind::Code39 | Kind::Code93 | Kind::Codabar => "12345678",
        Kind::DataMatrix | Kind::Pdf417 | Kind::Aztec => "barchasb",
        Kind::DatabarOmni
        | Kind::DatabarStacked
        | Kind::DatabarStackedOmni
        | Kind::DatabarLimited => "0950600013435",
        Kind::Gs1_128
        | Kind::Gs1DataMatrix
        | Kind::DatabarExpanded
        | Kind::DatabarExpandedStacked => "(01)09506000134352(10)ABC",
    }
}

/// The width and height in mm of a new barcode of this kind.
fn kind_size(kind: Kind) -> (f32, f32) {
    match kind {
        Kind::DataMatrix | Kind::Aztec | Kind::Gs1DataMatrix => (15.0, 15.0),
        Kind::DatabarStackedOmni | Kind::DatabarExpandedStacked => (35.0, 23.0),
        _ => (50.0, 15.0),
    }
}

/// A box of this size in the middle of the label, with an id of its own.
fn middle(label: &Label, width: f32, height: f32) -> Area {
    let width_mm = width.min(label.width_mm);
    let height_mm = height.min(label.height_mm);
    Area {
        id: next_id(),
        x_mm: ((label.width_mm - width_mm) * 5.0).round() / 10.0,
        y_mm: ((label.height_mm - height_mm) * 5.0).round() / 10.0,
        width_mm,
        height_mm,
        ..Area::default()
    }
}

fn value_text() -> ValueText {
    ValueText {
        show_text: true,
        value_font: DEFAULT_FONT.to_string(),
        value_size_pt: DEFAULT_VALUE_SIZE_PT,
        value_place: ValuePlace::Below,
    }
}

/// A new object with good starting values, in the middle of the label. A barcode
/// of “More codes” is made by `new_barcode`.
pub fn new_object(object_type: ObjectType, label: &Label) -> Object {
    let at = |width, height| middle(label, width, height);
    match object_type {
        ObjectType::Text => Object::Text(Text {
            area: at(40.0, 10.0),
            text: texts().new_text.to_string(),
            font: DEFAULT_FONT.to_string(),
            size_pt: 14.0,
            weight: 400,
            italic: false,
            underline: false,
            align: None,
            vertical_align: VerticalAlign::Middle,
            line_spacing: 1.0,
            wrap: Default::default(),
            background: Default::default(),
        }),
        ObjectType::Code128 => Object::Code128(Code128 {
            area: at(50.0, 15.0),
            data: "12345678".to_string(),
            value: value_text(),
        }),
        ObjectType::Qr => Object::Qr(Qr {
            area: at(15.0, 15.0),
            data: "barchasb".to_string(),
        }),
        ObjectType::Ean13 => Object::Ean13(Ean13 {
            area: at(40.0, 20.0),
            data: "400638133393".to_string(),
            value: value_text(),
        }),
        ObjectType::Barcode => new_barcode(Kind::Code39, label),
        ObjectType::Rectangle => Object::Rectangle(Rectangle {
            area: at(30.0, 15.0),
            line_mm: 0.5,
            filled: false,
            white_inside: false,
            corner_mm: 0.0,
        }),
        ObjectType::Ellipse => Object::Ellipse(Ellipse {
            area: at(20.0, 15.0),
            line_mm: 0.5,
            filled: false,
            white_inside: false,
        }),
        ObjectType::Line => Object::Line(Line {
            area: at(40.0, 0.5),
        }),
        ObjectType::Image => Object::Image(Image {
            area: at(20.0, 20.0),
            data: Default::default(),
            file: String::new(),
            style: ImageStyle::Sharp,
            lightness: 0,
            detail: 50,
            dot_size: DotSize::Small,
        }),
    }
}

/// A new barcode of “More codes”.
pub fn new_barcode(kind: Kind, label: &Label) -> Object {
    let (width, height) = kind_size(kind);
    Object::Barcode(Barcode {
        area: middle(label, width, height),
        kind,
        data: sample(kind).to_string(),
        value: value_text(),
    })
}

/// The name of an object that is on the label. For a barcode of “More codes” it
/// is its kind.
pub fn object_name(object: &Object) -> &'static str {
    match object {
        Object::Barcode(barcode) => kind_name(barcode.kind),
        _ => (texts().object_names)(ObjectType::of(object)),
    }
}

/// An image that takes another picture for every row of the list. One without a
/// picture and without a path is such an image whose path is not typed yet.
pub fn takes_picture_from_list(object: &Object) -> bool {
    matches!(object, Object::Image(image) if !image.file.is_empty() || image.data.is_empty())
}
