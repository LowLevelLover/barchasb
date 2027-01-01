//! What a screen reader gets: the tree of roles and names, in both languages.
//! What it says aloud of its own accord cannot be heard here.

use barchasb_app::objects::ObjectType::{Rectangle, Text};
use barchasb_app::texts::{ENGLISH, PERSIAN, Texts};
use nsh_core::AccessibilityRole::{self, Button, Combobox, Dialog, Header, Radiogroup, Toolbar};
use nsh_testing::Headless;

use crate::common::alone;
use crate::helpers::*;

const LANGUAGES: [(&str, &Texts); 2] = [("en", &ENGLISH), ("fa", &PERSIAN)];

/// A node of the tree: how deep it is, its role and its name.
type Node = (usize, Option<AccessibilityRole>, String);

/// All nodes, each before those inside it.
fn tree(app: &mut Headless) -> Vec<Node> {
    // What just opened or closed is done with that.
    app.wait(std::time::Duration::from_millis(600)).unwrap();
    let mut nodes = Vec::new();
    let mut left = vec![(0, app.screen().accessibility(None).unwrap().unwrap())];
    while let Some((depth, node)) = left.pop() {
        nodes.push((depth, node.role, node.name));
        left.extend(
            node.children
                .into_iter()
                .rev()
                .map(|child| (depth + 1, child)),
        );
    }
    nodes
}

fn inside(nodes: &[Node], at: usize) -> impl Iterator<Item = &Node> {
    let depth = nodes[at].0;
    nodes[at + 1..]
        .iter()
        .take_while(move |node| node.0 > depth)
}

/// The open dialogs: as many as expected, each with a name, which is also a
/// heading in it, and no button in them without a name.
fn dialogs(app: &mut Headless, open: usize, what: &str, wrong: &mut Vec<String>) {
    let nodes = tree(app);
    let found: Vec<usize> = (0..nodes.len())
        .filter(|&at| nodes[at].1 == Some(Dialog))
        .collect();
    if found.len() != open {
        let names: Vec<&str> = found.iter().map(|&at| nodes[at].2.as_str()).collect();
        wrong.push(format!(
            "{what}: {} dialogs, not {open}: {names:?}",
            found.len()
        ));
    }
    for at in found {
        let name = &nodes[at].2;
        if !inside(&nodes, at).any(|node| node.1 == Some(Header) && node.2 == *name) {
            wrong.push(format!("{what}: no heading is the name {name:?}"));
        }
        if inside(&nodes, at).any(|node| node.1 == Some(Button) && node.2.is_empty()) {
            wrong.push(format!("{what}: a button without a name in {name:?}"));
        }
    }
}

#[test]
fn every_dialog_is_one_dialog_with_its_title_as_name_and_heading() {
    let _one = alone();
    let mut wrong = Vec::new();
    for (language, w) in LANGUAGES {
        let _two = own_designs();
        let start = |file: Option<&std::path::Path>| start_with(file, &[("language", language)]);
        let mut look = |app: &mut Headless, open: usize, what: &str| {
            dialogs(app, open, &format!("{language} {what}"), &mut wrong);
        };

        let mut app = start(None);
        press_words(&mut app, w.settings.save_size);
        see(&mut app, w.naming.size);
        look(&mut app, 1, "the name of a size");
        key(&mut app, "escape");
        press(&mut app, &(w.add_bar)(Rectangle));
        press(&mut app, w.top_bar.save_as);
        press(&mut app, w.top_bar.save_as_design);
        see(&mut app, w.naming.design);
        look(&mut app, 1, "the name of a design");
        app.type_text(&format!("role:dialog >> label:{}", w.naming.name), "Mine")
            .unwrap();
        key(&mut app, "enter");
        gone(&mut app, &format!("label:{}", w.naming.name));
        press(&mut app, &(w.add_bar)(Rectangle));
        key(&mut app, "ctrl+n");
        see(&mut app, w.unsaved.title);
        look(&mut app, 1, "unsaved changes");
        app.press(&format!(
            "role:dialog >> role:button[{}]",
            w.unsaved.discard
        ))
        .unwrap();
        see(&mut app, w.new_label.common_sizes);
        look(&mut app, 1, "a new label");
        press(&mut app, &(w.new_label.delete_design)("Mine"));
        see(&mut app, w.new_label.delete_body);
        look(&mut app, 2, "the question before a design is deleted");

        let broken = scratch().join("broken.json");
        std::fs::write(&broken, "{ broken").unwrap();
        let mut app = start(Some(&broken));
        see(&mut app, w.files.problem);
        look(&mut app, 1, "an error");

        let own = scratch();
        std::fs::write(own.join("p.csv"), "name\nA\nB\n").unwrap();
        std::fs::write(
            own.join("p.json"),
            r#"{"width_mm":100,"height_mm":60,"gap_mm":2,"list":{"file":"p.csv"},
            "objects":[{"type":"text","x_mm":5,"y_mm":2,"width_mm":60,"height_mm":15,
            "text":"{name}","size_pt":20}]}"#,
        )
        .unwrap();
        let mut app = start(Some(&own.join("p.json")));
        app.press(&format!("role:button[{}]", w.top_bar.list))
            .unwrap();
        press(&mut app, &(w.list.settings)("name"));
        see(&mut app, &(w.column.title)("name"));
        look(&mut app, 1, "the settings of a column");
        key(&mut app, "escape");
        gone(&mut app, &format!("text:{}", (w.column.title)("name")));
        key(&mut app, "ctrl+p");
        see(&mut app, w.print.printed_so_far);
        look(&mut app, 1, "the print window");
        press_words(&mut app, w.print.printed_so_far);
        look(&mut app, 2, "what was printed so far");
        key(&mut app, "escape");
        press(&mut app, &(w.printer.title)("Test_printer"));
        see(&mut app, w.printer.shift_hint);
        look(&mut app, 2, "the settings of the printer");
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The names of the nodes with this role.
fn named(nodes: &[Node], role: AccessibilityRole) -> Vec<&str> {
    let found = nodes.iter().filter(|node| node.1 == Some(role));
    found.map(|node| node.2.as_str()).collect()
}

/// NSH drops the name of the open list of fonts, and the choice of the weight
/// has no title: both are known limits and are not asked for.
#[test]
fn the_font_box_and_choices_have_names_and_the_titles_of_the_settings_are_headings() {
    let _one = alone();
    let own = scratch();
    std::fs::write(own.join("p.csv"), "name\nA\nB\n").unwrap();
    std::fs::write(
        own.join("p.json"),
        r#"{"width_mm":100,"height_mm":60,"gap_mm":2,"list":{"file":"p.csv"},"objects":[]}"#,
    )
    .unwrap();
    let mut wrong = Vec::new();
    for (language, w) in LANGUAGES {
        let mut app = start_with(Some(&own.join("p.json")), &[("language", language)]);
        let mut says = |found: Vec<&str>, wanted: &[&str], what: &str| {
            if wanted.iter().any(|name| !found.contains(name)) {
                wrong.push(format!("{language} {what}: {found:?}, not {wanted:?}"));
            }
        };
        let s = &w.settings;
        says(
            named(&tree(&mut app), Header),
            &[s.label],
            "the headings of the label",
        );
        says(
            named(&tree(&mut app), Toolbar),
            &[s.unit],
            "the unit choice of the label",
        );

        press(&mut app, &(w.add_bar)(Text));
        let nodes = tree(&mut app);
        says(named(&nodes, Combobox), &[s.font], "the box of the font");
        let titles = [s.text_align, s.vertical_align, s.wrap, s.background];
        says(named(&nodes, Toolbar), &titles, "the choices of a text");
        assert_eq!(named(&nodes, Header).len(), 1, "{language}");

        press(&mut app, &(w.add_bar)(Rectangle));
        let nodes = tree(&mut app);
        says(
            named(&nodes, Toolbar),
            &[s.inside],
            "the choice of a rectangle",
        );
        assert_eq!(named(&nodes, Header).len(), 1, "{language}");

        key(&mut app, "ctrl+p");
        see(&mut app, w.print.printed_so_far);
        let groups = [w.print.products, w.print.copies_of_each];
        says(
            named(&tree(&mut app), Radiogroup),
            &groups,
            "the groups of the print window",
        );
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
