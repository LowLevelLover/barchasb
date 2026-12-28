//! The samples in `examples/`: the label with every object, and what the three
//! labels of the sample list show.

use std::fs;
use std::path::Path;

use barchasb::columns::calculate;
use barchasb::dates::parse_day;
use barchasb::fill::fill;
use barchasb::label::{Label, Object};
use barchasb::list::read_list;
use barchasb::painter::Painter;

use crate::helpers::*;

const EXAMPLES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/examples");

#[test]
fn every_barcode_of_the_sample_with_all_objects_is_read() {
    let json = fs::read_to_string(Path::new(EXAMPLES).join("all-objects.json")).unwrap();
    let label = Label::from_json(&json).unwrap();
    let codes: Vec<&str> = label
        .objects
        .iter()
        .filter_map(|object| match object {
            Object::Barcode(barcode) => Some(barcode.data.as_str()),
            _ => None,
        })
        .collect();
    let [code] = codes[..] else {
        panic!("expected one barcode of the other kinds: {codes:?}");
    };

    let picture = temp_dir("examples-all-objects").join("all-objects.png");
    fs::write(&picture, draw_json(&json).unwrap().to_png().unwrap()).unwrap();
    let read = zbar(&picture);
    let mut read: Vec<&str> = read.lines().collect();
    read.sort_unstable();
    let mut expected = [
        "LOT-1405-0231",
        "https://example.com/saffron",
        "6261234567897",
        code,
    ];
    expected.sort_unstable();
    assert_eq!(read, expected);
}

#[test]
fn the_sample_list_gives_three_labels_without_a_problem() {
    let folder = Path::new(EXAMPLES);
    let json = fs::read_to_string(folder.join("products.json")).unwrap();
    let label = Label::from_json(&json).unwrap();
    let list_file = folder.join(&label.list.as_ref().unwrap().file);
    let table = read_list(&list_file, None).unwrap().table;
    let day = parse_day("2026-12-25").unwrap();
    let values = calculate(&table, &label.columns, day);

    let products = [
        ("زعفران قائنات", "۱٬۲۵۰٬۰۰۰", "۴٫۶", "2000000000015"),
        ("پسته اکبری", "۷۸۰٬۰۰۰", "۵۰۰", "2000000000022"),
        ("چای لاهیجان", "۳۲۰٬۰۰۰", "۴۵۰", "2000000000039"),
    ];
    assert_eq!(values.rows.len(), products.len());
    let pictures = temp_dir("examples-products");
    with_fonts(|fonts| {
        let painter = Painter::new(&label, fonts);
        for (cells, (name, price, weight, barcode)) in values.rows.iter().zip(products) {
            assert_eq!(painter.check(&values.names, cells, fonts), [], "{name}");

            let texts: Vec<String> = label
                .objects
                .iter()
                .filter_map(|object| {
                    match fill(object, &values.names, cells, label.list.as_ref()).unwrap() {
                        Object::Text(text) => Some(text.text),
                        _ => None,
                    }
                })
                .collect();
            let expected = [
                name.to_string(),
                format!("{price} تومان"),
                format!("وزن: {weight} گرم"),
                "تاریخ: ۱۴۰۵/۱۰/۰۴".to_string(),
            ];
            assert_eq!(texts, expected);

            let picture = pictures.join(format!("{barcode}.png"));
            let bitmap = painter.paint(&values.names, cells, fonts).unwrap();
            fs::write(&picture, bitmap.to_png().unwrap()).unwrap();
            assert_eq!(zbar(&picture), format!("{barcode}\n"), "{name}");
        }
    });
}

#[test]
fn the_sample_with_pictures_gives_three_labels_without_a_problem() {
    let folder = Path::new(EXAMPLES);
    let json = fs::read_to_string(folder.join("products-with-pictures.json")).unwrap();
    let mut label = Label::from_json(&json).unwrap();
    assert_eq!((label.width_mm, label.height_mm), (100.0, 60.0));
    let list = label.list.as_mut().unwrap();
    let list_file = folder.join(&list.file);
    // As the app does when it opens the label: the pictures are beside the list.
    list.file = list_file.to_str().unwrap().to_string();
    assert!(
        fs::read(&list_file)
            .unwrap()
            .starts_with("\u{feff}".as_bytes()),
        "Excel needs the BOM"
    );
    let table = read_list(&list_file, None).unwrap().table;
    assert_eq!(table.names, ["name", "price", "picture"]);
    let products = read_list(&folder.join("products.csv"), None).unwrap().table;
    let day = parse_day("2026-12-25").unwrap();
    let values = calculate(&table, &label.columns, day);

    // The same label with the pictures hidden.
    let mut without = label.clone();
    without
        .objects
        .retain(|object| !matches!(object, Object::Image(_)));
    assert_eq!(without.objects.len() + 1, label.objects.len());

    let mut painted = Vec::new();
    with_fonts(|fonts| {
        let painter = Painter::new(&label, fonts);
        let plain = Painter::new(&without, fonts);
        for (row, cells) in values.rows.iter().enumerate() {
            assert_eq!(painter.check(&values.names, cells, fonts), [], "row {row}");
            assert_eq!(table.rows[row][0], products.rows[row][0]);
            let bitmap = dots(&painter.paint(&values.names, cells, fonts).unwrap());
            let empty = dots(&plain.paint(&values.names, cells, fonts).unwrap());
            assert_ne!(bitmap, empty, "row {row} has no picture");
            painted.push(bitmap);
        }
    });
    assert_eq!(painted.len(), 3);
    assert!(painted[0] != painted[1] && painted[1] != painted[2] && painted[0] != painted[2]);
}
