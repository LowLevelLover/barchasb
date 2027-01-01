//! Units (mm / inch) and number rounding.

use barchasb_app::numbers::{round_decimals, show_number};
use barchasb_app::texts::{Language, set_language};
use barchasb_app::unit::{Unit, shown, to_mm, value};

use crate::common::run;

#[test]
fn values_convert_and_round_without_negative_zero() {
    assert_eq!(value(25.4, Unit::Inch), 1.0);
    assert_eq!(value(100.0, Unit::Inch), 3.937);
    assert_eq!(value(-0.0001, Unit::Inch), 0.0);
    assert_eq!(value(-0.0001, Unit::Mm), 0.0);
    assert_eq!(value(12.346, Unit::Mm), 12.35);
    assert_eq!(round_decimals(-0.0004, 3), 0.0);
    assert_eq!(round_decimals(1.2345, 2), 1.23);
    assert!((to_mm(2.0, Unit::Inch) - 50.8).abs() < 1e-4);
    assert!((to_mm(12.5, Unit::Mm) - 12.5).abs() < 1e-4);
    assert_eq!(Unit::from_code("in"), Unit::Inch);
    assert_eq!(Unit::from_code("mm"), Unit::Mm);
    assert_eq!(Unit::from_code("anything"), Unit::Mm);
    assert_eq!((Unit::Mm.code(), Unit::Inch.code()), ("mm", "in"));
}

#[test]
fn shown_formats_in_english_and_persian() {
    run(|| async {
        set_language(Language::English);
        assert_eq!(shown(25.4, Unit::Inch), "1");
        assert_eq!(shown(100.0, Unit::Inch), "3.937");
        assert_eq!(shown(-0.0001, Unit::Inch), "0");
        assert_eq!(show_number(12.346), "12.35");

        set_language(Language::Persian);
        assert_eq!(shown(25.4, Unit::Inch), "۱");
        assert_eq!(shown(100.0, Unit::Inch), "۳٫۹۳۷");
        assert_eq!(shown(-0.0001, Unit::Inch), "۰");
        assert_eq!(show_number(-2.456), "-۲٫۴۶");
    });
}
