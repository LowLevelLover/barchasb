//! Recent file list helpers.

use barchasb_app::recent::{MAX_RECENT, push_path, split_path};

#[test]
fn push_path_keeps_eight_newest_first_without_duplicates() {
    assert_eq!(MAX_RECENT, 8);
    let mut paths = Vec::new();
    for i in 1..=9 {
        push_path(&mut paths, format!("/tmp/label-{i}.barchasb"));
    }
    let expected: Vec<String> = (2..=9)
        .rev()
        .map(|i| format!("/tmp/label-{i}.barchasb"))
        .collect();
    assert_eq!(paths, expected);

    // Re-adding an existing entry moves it to the front without duplicates.
    push_path(&mut paths, "/tmp/label-5.barchasb".to_string());
    assert_eq!(paths.len(), MAX_RECENT);
    assert_eq!(paths[0], "/tmp/label-5.barchasb");
    assert_eq!(
        paths
            .iter()
            .filter(|p| *p == "/tmp/label-5.barchasb")
            .count(),
        1
    );
    assert_eq!(paths[1], "/tmp/label-9.barchasb");
}

#[test]
fn split_path_separates_file_name_and_folder() {
    assert_eq!(
        split_path("/home/user/labels/price.barchasb"),
        ("price.barchasb", "/home/user/labels")
    );
    assert_eq!(split_path("price.barchasb"), ("price.barchasb", ""));
    assert_eq!(split_path("/price.barchasb"), ("price.barchasb", "/"));
}
