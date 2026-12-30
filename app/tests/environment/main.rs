//! What needs another environment for the whole program than the other window
//! tests: an address that is asked for a newer release, and a computer without a
//! printer. The answers of the address are given by the test.

#[path = "../common/mod.rs"]
#[allow(dead_code)] // Not every test program needs all of it.
mod common;
#[path = "../window/helpers.rs"]
#[allow(dead_code)]
mod helpers;

use std::sync::Arc;
use std::time::Duration;

use barchasb_app::texts::{ENGLISH, PERSIAN, Texts};
use nsh_engine::{EngineConfig, Points, Size};
use nsh_testing::{Headless, MemoryStorage, StubNetwork, StubResponse};

use helpers::*;

const LATEST: &str = "http://test.invalid/latest.json";
const PRINTERS: &str = "";

/// A window whose question for a newer release gets this answer.
fn start_answered(status: u16, body: &str) -> Headless {
    start_answered_in("en", words(), status, body)
}

fn start_answered_in(language: &str, words: &Texts, status: u16, body: &str) -> Headless {
    common::assert_safe();
    let mut response = StubResponse::default();
    response.status = status;
    response.body = body.as_bytes().to_vec();
    let network = Arc::new(StubNetwork::new([(format!("GET {LATEST}"), response)]));
    // `Environment` cannot be built as a whole outside its own crate.
    #[allow(clippy::field_reassign_with_default)]
    let environment = {
        let mut environment = nsh_core::platform::Environment::default();
        environment.os = nsh_core::platform::Os::Linux;
        environment
    };
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(1280.0), Points(800.0)),
        environment,
        network: Some(network.clone()),
        storage: Some(MemoryStorage::new([(
            "language".to_string(),
            language.to_string(),
        )])),
        ..EngineConfig::new(barchasb_app::root(None))
    })
    .unwrap();
    see(&mut app, words.top_bar.untitled);
    // What a test then expects not to show begins after the question.
    wait(&mut app, "the question for a newer release", |_| {
        !network.requests().is_empty()
    });
    app
}

fn latest(version: &str, checksum: &str) -> String {
    serde_json::json!({"version": version, "checksum": checksum}).to_string()
}

/// The checksum of the program that runs, as a release says it. Reading this test
/// program itself would take too long, so it is given, as `flake.nix` does it.
const OWN: &str = "1111111111111111111111111111111111111111111111111111111111111111";

extern "C" fn own_checksum() {
    // SAFETY: nothing else runs yet.
    unsafe { std::env::set_var("BARCHASB_CHECKSUM", OWN) }
}

#[used]
#[unsafe(link_section = ".init_array")]
static OWN_CHECKSUM: extern "C" fn() = own_checksum;

const OTHER: &str = "0000000000000000000000000000000000000000000000000000000000000000";
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Newer than this program, but not in the order of the alphabet.
fn newer() -> String {
    let mut parts = VERSION.split('.').map(|part| part.parse::<u32>().unwrap());
    let (major, minor) = (parts.next().unwrap(), parts.next().unwrap());
    format!("{major}.{}.0", minor + 10)
}

fn button(version: &str) -> String {
    format!("text:{}", (words().top_bar.newer_release)(version))
}

fn shows_nothing(mut app: Headless, version: &str) {
    app.wait(Duration::from_millis(1500)).unwrap();
    assert!(
        !app.screen().matches(&button(version)).unwrap(),
        "{version} is shown"
    );
    assert!(!app.shows(words().files.problem));
}

#[test]
fn a_newer_release_is_shown_and_a_press_opens_its_page() {
    let mut app = start_answered(200, &latest(&newer(), OTHER));
    app.wait_for_within(&button(&newer()), WAIT).unwrap();
    app.press(&button(&newer())).unwrap();
    wait(&mut app, "the browser", |app| {
        !app.screen().opened_urls().is_empty()
    });
    app.wait(Duration::from_millis(300)).unwrap();
    assert_eq!(
        app.screen().opened_urls(),
        ["https://github.com/LowLevelLover/barchasb/releases/latest"]
    );
}

#[test]
fn another_program_with_the_same_version_is_shown() {
    let mut app = start_answered(200, &latest(VERSION, OTHER));
    app.wait_for_within(&button(VERSION), WAIT).unwrap();
}

#[test]
fn the_release_that_is_running_and_an_older_one_are_not_shown() {
    shows_nothing(start_answered(200, &latest(VERSION, OWN)), VERSION);
    shows_nothing(start_answered(200, &latest("0.0.9", OTHER)), "0.0.9");
}

#[test]
fn a_release_without_the_file_or_with_a_broken_one_shows_nothing() {
    shows_nothing(start_answered(404, &latest(&newer(), OTHER)), &newer());
    shows_nothing(start_answered(200, "<html>"), &newer());
}

#[test]
fn without_a_printer_this_is_said_and_print_is_off() {
    let _one = common::printing();
    common::nothing_sent();
    let mut app = start_answered(404, "");
    let p = &words().print;
    key(&mut app, "ctrl+p");
    see(&mut app, p.no_printer);
    see(&mut app, p.look_again);
    assert!(
        !app.screen()
            .enabled(&format!("role:button[{}]", (p.print_labels)(1)))
            .unwrap_or(false)
    );
    press_words(&mut app, p.look_again);
    see(&mut app, p.no_printer);
    assert_eq!(common::sent(), None);
}

#[test]
fn a_small_window_keeps_every_button_of_the_top_bar_beside_a_newer_release() {
    let mut wrong = Vec::new();
    for size in [(640.0, 360.0), (700.0, 500.0), (960.0, 540.0)] {
        for (language, words) in [("en", &ENGLISH), ("fa", &PERSIAN)] {
            let mut app = start_answered_in(language, words, 200, &latest(&newer(), OTHER));
            let get = (words.top_bar.newer_release)(&newer());
            app.wait_for_within(&format!("text:{get}"), WAIT).unwrap();
            app.set_viewport(Size::new(Points(size.0), Points(size.1)))
                .unwrap();
            let names: Vec<String> = top_bar(words)
                .into_iter()
                .chain([format!("role:button[{get}]")])
                .collect();
            let case = format!("{}x{} {language}", size.0, size.1);
            for name in &names {
                if let Some(what) = outside(&app, name, size) {
                    wrong.push(format!("{case}: {what}"));
                }
            }
            for what in overlapping(&app, &names) {
                wrong.push(format!("{case}: {what}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
