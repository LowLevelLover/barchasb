//! Asks GitHub if the newest release is another program than this one. It only
//! says so: a new version is downloaded by hand.

use std::{env, fs};

use serde::Deserialize;
use soup::gio::{AppInfo, AppLaunchContext, Cancellable};
use soup::glib::{ChecksumType, compute_checksum_for_data};
use soup::prelude::*;
use soup::{Message, Session, Status};

const PAGE: &str = "https://github.com/LowLevelLover/barchasb/releases/latest";
/// `.github/workflows/release.yml` writes this file.
const LATEST: &str =
    "https://github.com/LowLevelLover/barchasb/releases/latest/download/latest.json";

/// The newest release.
#[derive(Deserialize)]
struct Latest {
    version: String,
    /// The SHA-256 of `barchasb-app` in it.
    checksum: String,
}

/// The version of the newest release if it is not this program. Not set too if
/// GitHub cannot be asked: nobody can work on that, and the next start asks again.
pub fn newer_release() -> Option<String> {
    let latest: Latest = serde_json::from_slice(&download(&address()?)?).ok()?;
    let is_older = numbers(&latest.version)? < numbers(env!("CARGO_PKG_VERSION"))?;
    (!is_older && latest.checksum != own_checksum()?).then_some(latest.version)
}

/// Opens the page of the newest release in the browser.
pub fn open_page() -> Result<(), String> {
    AppInfo::launch_default_for_uri(PAGE, None::<&AppLaunchContext>)
        .map_err(|error| format!("Could not open {PAGE}: {error}"))
}

/// Where to ask. `BARCHASB_LATEST` changes it, and nothing is asked if that is
/// empty. A program that was not built for a release is never the same as one, so
/// it does not ask by itself.
fn address() -> Option<String> {
    match env::var("BARCHASB_LATEST") {
        Ok(address) => (!address.is_empty()).then_some(address),
        Err(_) => option_env!("BARCHASB_RELEASE").map(|_| LATEST.to_string()),
    }
}

fn download(address: &str) -> Option<Vec<u8>> {
    let message = Message::new("GET", address).ok()?;
    let body = Session::builder()
        .timeout(10)
        .build()
        .send_and_read(&message, Cancellable::NONE)
        .ok()?;
    (message.status() == Status::Ok).then(|| body.to_vec())
}

/// Nix changes the program when it installs it, so `flake.nix` gives the checksum
/// from before.
fn own_checksum() -> Option<String> {
    env::var("BARCHASB_CHECKSUM").ok().or_else(|| {
        let program = fs::read(env::current_exe().ok()?).ok()?;
        compute_checksum_for_data(ChecksumType::Sha256, &program).map(String::from)
    })
}

/// "0.10.0" as numbers, because it is newer than "0.9.0".
fn numbers(version: &str) -> Option<Vec<u32>> {
    version.split('.').map(|part| part.parse().ok()).collect()
}
