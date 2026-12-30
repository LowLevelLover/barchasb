//! Asks GitHub if the newest release is another program than this one. It only
//! says so: a new version is downloaded by hand.

use std::future::{Future, poll_fn};
use std::pin::pin;
use std::task::Poll;
use std::time::Duration;
use std::{env, fs};

use nsh_core::prelude::*;
use serde::Deserialize;
use sha2::{Digest, Sha256};

const PAGE: &str = "https://github.com/LowLevelLover/barchasb/releases/latest";
/// `.github/workflows/release.yml` writes this file.
const LATEST: &str =
    "https://github.com/LowLevelLover/barchasb/releases/latest/download/latest.json";
/// How long GitHub may take to answer.
const TIMEOUT: Duration = Duration::from_secs(10);

/// The newest release.
#[derive(Deserialize)]
struct Latest {
    version: String,
    /// The SHA-256 of `barchasb-app` in it.
    checksum: String,
}

/// The version of the newest release if it is not this program. Not set too if
/// GitHub cannot be asked: nobody can work on that, and the next start asks again.
pub async fn newer_release() -> Option<String> {
    let latest: Latest = serde_json::from_slice(&download(&address()?).await?).ok()?;
    let is_older = numbers(&latest.version)? < numbers(env!("CARGO_PKG_VERSION"))?;
    if is_older {
        return None;
    }
    // Reading the whole program takes a while.
    let own = blocking(own_checksum).await.ok()??;
    (latest.checksum != own).then_some(latest.version)
}

/// Opens the page of the newest release in the browser.
pub async fn open_page() -> Result<(), String> {
    if open_url(PAGE).await {
        Ok(())
    } else {
        Err(format!("Could not open {PAGE}."))
    }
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

/// What the address holds. Not set if it does not answer in time.
async fn download(address: &str) -> Option<Vec<u8>> {
    let mut answer = pin!(fetch(address));
    let mut too_late = pin!(timer(TIMEOUT));
    // A request has no time limit of its own: the first of the two wins.
    poll_fn(|context| match answer.as_mut().poll(context) {
        Poll::Ready(answer) => Poll::Ready(
            answer
                .ok()
                .filter(|response| response.status() == 200)
                .map(|response| response.body),
        ),
        Poll::Pending => too_late.as_mut().poll(context).map(|()| None),
    })
    .await
}

/// Nix changes the program when it installs it, so `flake.nix` gives the checksum
/// from before.
fn own_checksum() -> Option<String> {
    env::var("BARCHASB_CHECKSUM").ok().or_else(|| {
        let program = fs::read(env::current_exe().ok()?).ok()?;
        let sum = Sha256::digest(&program);
        Some(sum.iter().map(|byte| format!("{byte:02x}")).collect())
    })
}

/// "0.10.0" as numbers, because it is newer than "0.9.0".
fn numbers(version: &str) -> Option<Vec<u32>> {
    version.split('.').map(|part| part.parse().ok()).collect()
}
