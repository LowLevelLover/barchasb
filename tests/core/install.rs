//! `app/linux/install.sh`, in a home folder of its own.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

use barchasb::file::write_label;
use barchasb::label::Label;

use crate::helpers::*;

/// A program that writes what it was started with into the file `started`.
const PROGRAM: &str = "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"$HOME/started\"\n";

/// Runs a program that sees `home` and nothing of the user. Returns its output.
fn run(home: &Path, program: &str, arguments: &[&str]) -> String {
    let output = Command::new(program)
        .args(arguments)
        .env("HOME", home)
        .env("XDG_DATA_HOME", home.join("data"))
        .env("XDG_CONFIG_HOME", home.join("config"))
        .env("XDG_CACHE_HOME", home.join("cache"))
        .env("XDG_DATA_DIRS", home.join("none"))
        .env("DBUS_SESSION_BUS_ADDRESS", "disabled:")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .output()
        .unwrap_or_else(|error| panic!("{program}: {error}"));
    let text = String::from_utf8_lossy(&[output.stdout, output.stderr].concat()).into_owned();
    assert!(output.status.success(), "{program}: {text}");
    text
}

#[test]
fn after_installing_a_label_file_opens_with_the_app() {
    let home = temp_dir("install my home");
    // The folder as .github/workflows/release.yml packs it.
    let folder = home.join("barchasb");
    fs::create_dir(&folder).unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for file in fs::read_dir(root.join("app/linux")).unwrap() {
        let file = file.unwrap();
        fs::copy(file.path(), folder.join(file.file_name())).unwrap();
    }
    fs::copy(root.join("app/icons/icon.svg"), folder.join("barchasb.svg")).unwrap();
    for name in ["barchasb", "barchasb-app"] {
        fs::write(folder.join(name), PROGRAM).unwrap();
    }
    let install = folder.join("install.sh");
    // What version 0.6.0 left: its menu entry, chosen as the program for labels.
    let applications = home.join("data/applications");
    fs::create_dir_all(&applications).unwrap();
    let old_entry = applications.join("barchasb.desktop");
    fs::write(
        &old_entry,
        "[Desktop Entry]\nType=Application\nName=Barchasb\nExec=false\n",
    )
    .unwrap();
    fs::create_dir_all(home.join("config")).unwrap();
    fs::write(
        home.join("config/mimeapps.list"),
        "[Default Applications]\napplication/x-barchasb=barchasb.desktop\n",
    )
    .unwrap();
    // A second time, as for a new version.
    for _ in 0..2 {
        run(&home, install.to_str().unwrap(), &[]);
    }
    fs::remove_dir_all(&folder).unwrap();
    // Left there, the menu would show Barchasb twice.
    assert!(
        !old_entry.exists(),
        "the menu entry of 0.6.0 is still there"
    );
    assert!(applications.join("org.barchasb.designer.desktop").is_file());
    let app = home.join(".local/bin/barchasb-app");
    assert_eq!(app.metadata().unwrap().permissions().mode() & 0o777, 0o755);

    let label = Label::from_json(&label_json(100.0, 60.0, &[])).unwrap();
    // The second one has no ending: the system must know it by its first bytes.
    for name in ["برچسب من.barchasb", "no ending"] {
        let file = home.join(name);
        fs::write(&file, write_label(&label, &file).unwrap()).unwrap();
        let file = file.to_str().unwrap();
        let info = run(
            &home,
            "gio",
            &["info", "-a", "standard::content-type", file],
        );
        assert!(info.contains("application/x-barchasb"), "{info}");

        let started = home.join("started");
        run(&home, "gio", &["open", file]);
        // `gio` does not wait for the program.
        for _ in 0..200 {
            if fs::read_to_string(&started).is_ok_and(|text| !text.is_empty()) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert_eq!(fs::read_to_string(&started).unwrap(), format!("{file}\n"));
        fs::remove_file(&started).unwrap();
    }
}
