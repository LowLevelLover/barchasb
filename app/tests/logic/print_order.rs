//! Which rows are printed, how many copies of each, and in which order.

use std::collections::BTreeSet;

use barchasb_app::print::order::*;

#[test]
fn a_whole_number_is_digits_and_nothing_else() {
    let read = ["0", "3", " 12 ", "۱۲", "٤"].map(whole_number);
    assert_eq!(read, [Some(0), Some(3), Some(12), Some(12), Some(4)]);
    for wrong in [
        "", " ", "1,000", "1.5", "۱٫۵", "-1", "+1", "1e3", "1 2", "x", "0x1",
    ] {
        assert_eq!(whole_number(wrong), None, "{wrong:?}");
    }
}

#[test]
fn typed_rows_in_the_order_of_the_list_and_each_once() {
    for (text, rows) in [
        ("1-5, 8", vec![0, 1, 2, 3, 4, 7]),
        ("۱-۵، ۸", vec![0, 1, 2, 3, 4, 7]),
        ("8,1-3", vec![0, 1, 2, 7]),
        ("3, 3, 1-3, 2", vec![0, 1, 2]),
        ("4-4", vec![3]),
        ("1–3", vec![0, 1, 2]),
        (" 2 - 4 ", vec![1, 2, 3]),
        ("2,", vec![1]),
    ] {
        assert_eq!(typed_rows(text, 8), Some(rows), "{text:?}");
    }
    for wrong in [
        "",
        " ",
        ",",
        "0",
        "9",
        "1-9",
        "0-2",
        "5-3",
        "1-",
        "-3",
        "1-2-3",
        "a",
        "1.5",
        "1;2",
        "1 2",
        "2, x",
        "1-99999999999999999999",
        "99999999999999999999",
    ] {
        assert_eq!(typed_rows(wrong, 8), None, "{wrong:?}");
    }
}

fn choices(which: Which, parity: Parity, typed: &str) -> Choices {
    Choices {
        which,
        parity,
        typed: typed.to_string(),
        from_column: false,
        column: String::new(),
        fixed: "1".to_string(),
        together: true,
        last_first: false,
    }
}

#[test]
fn the_chosen_rows() {
    let ticked = BTreeSet::from([4, 0, 3]);
    let rows = |which, parity| chosen_rows(&choices(which, parity, "6,2-3"), 6, 3, &ticked);
    use Parity::{Even, Odd};
    for (which, parity, wanted) in [
        (Which::All, Parity::All, vec![0, 1, 2, 3, 4, 5]),
        (Which::Current, Parity::All, vec![3]),
        (Which::Ticked, Parity::All, vec![0, 3, 4]),
        (Which::Typed, Parity::All, vec![1, 2, 5]),
        // Odd and even are the numbers that the user sees.
        (Which::All, Odd, vec![0, 2, 4]),
        (Which::All, Even, vec![1, 3, 5]),
        (Which::Ticked, Even, vec![3]),
        (Which::Typed, Odd, vec![2]),
        (Which::Current, Odd, vec![]),
    ] {
        assert_eq!(rows(which, parity), Some(wanted), "{which:?} {parity:?}");
    }
    let wrong = choices(Which::Typed, Even, "7");
    assert_eq!(chosen_rows(&wrong, 6, 3, &ticked), None);
    for which in [Which::All, Which::Current, Which::Ticked] {
        let empty = choices(which, Parity::All, "");
        assert_eq!(
            chosen_rows(&empty, 0, 0, &BTreeSet::new()),
            Some(vec![]),
            "{which:?}"
        );
    }
}

#[test]
fn the_order_of_the_labels() {
    let copies = [2, 1, 0, 3];
    let order = |together, last_first| {
        label_order(&[0, 1, 2, 3], |row| copies[row], together, last_first)
            .iter()
            .map(|wanted| (wanted.row, wanted.copies))
            .collect::<Vec<_>>()
    };
    assert_eq!(order(true, false), [(0, 2), (1, 1), (3, 3)]);
    assert_eq!(order(true, true), [(3, 3), (1, 1), (0, 2)]);
    // 1 2 1 2 goes round while a row has copies left.
    assert_eq!(
        order(false, false),
        [(0, 1), (1, 1), (3, 1), (0, 1), (3, 1), (3, 1)]
    );
    assert_eq!(
        order(false, true),
        [(3, 1), (1, 1), (0, 1), (3, 1), (0, 1), (3, 1)]
    );
    for together in [true, false] {
        assert!(label_order(&[0, 1, 2], |_| 0, together, false).is_empty());
        assert!(label_order(&[], |_| 1, together, false).is_empty());
    }
}
