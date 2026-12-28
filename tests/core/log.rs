//! The log of what was printed.

use barchasb::log;

#[test]
fn rows_are_written_as_the_user_writes_them() {
    assert_eq!(log::row_ranges([4, 0, 1, 2, 7, 7]), "1-3, 5, 8");
    assert_eq!(log::row_ranges([2]), "3");
    assert_eq!(log::row_ranges([]), "");
    assert_eq!(log::row_ranges([0, 1]), "1-2");
    assert_eq!(log::row_ranges(0..1000), "1-1000");
}
