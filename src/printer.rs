//! Lists the printers, says how they are, and hands bytes to the print queue.

use std::io::Write;
use std::process::{Command, Stdio};

use serde::Serialize;

/// What the print system says about a printer. It can be old: CUPS can go on
/// saying "media-empty" after paper was put in.
#[derive(Debug, Serialize)]
pub struct PrinterState {
    pub status: Status,
    pub alerts: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Idle,
    Printing,
    Stopped,
}

/// The names of the printers, as `lp` knows them.
pub fn names() -> Result<Vec<String>, String> {
    let names = answer_of(Command::new("lpstat").arg("-e"))?;
    Ok(names.lines().map(str::to_string).collect())
}

/// Not set if the print system says nothing that is understood.
pub fn state(printer: &str) -> Option<PrinterState> {
    // `LC_ALL=C`, so the answer is in English.
    let mut lpstat = Command::new("lpstat");
    lpstat.args(["-l", "-p", printer]).env("LC_ALL", "C");
    let answer = answer_of(&mut lpstat).ok()?;

    // The first line is "printer NAME is idle. ...", "printer NAME now printing
    // NAME-12. ..." or "printer NAME disabled since ...".
    let status = match answer.lines().next()?.split_whitespace().nth(2)? {
        "is" => Status::Idle,
        "now" => Status::Printing,
        "disabled" => Status::Stopped,
        _ => return None,
    };
    let words = answer
        .lines()
        .find_map(|line| line.trim().strip_prefix("Alerts:"))
        .unwrap_or("");
    let alerts = words
        .split_whitespace()
        .map(without_ending)
        // A stopped printer is always "paused".
        .filter(|alert| !["none", "paused"].contains(alert))
        .map(str::to_string)
        .collect();
    Some(PrinterState { status, alerts })
}

/// An alert without its ending: "media-empty-error" is "media-empty".
fn without_ending(alert: &str) -> &str {
    ["-error", "-warning", "-report"]
        .iter()
        .find_map(|ending| alert.strip_suffix(ending))
        .unwrap_or(alert)
}

/// Runs `lpstat` and gives back what it prints. The message of a failure is for
/// `names`; `state` shows none.
fn answer_of(lpstat: &mut Command) -> Result<String, String> {
    let output = lpstat
        .output()
        .map_err(|error| format!("Could not run the lpstat program: {error}"))?;
    if !output.status.success() {
        let message = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "Could not list the printers ({}): {}",
            output.status,
            message.trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Sends the bytes to the printer unchanged, with the `lp` program.
pub fn send(printer: &str, data: &[u8]) -> Result<(), String> {
    // Without a name, the label could end up on an office printer.
    if printer.trim().is_empty() {
        return Err("The printer name is empty.".to_string());
    }
    let mut lp = Command::new("lp")
        .args(["-d", printer, "-o", "raw"])
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("Could not run the lp program: {error}"))?;

    // The input is closed at the end of this line, so lp knows the job is complete.
    let written = lp
        .stdin
        .take()
        .expect("lp was started with a pipe as its input")
        .write_all(data);

    // Look at how lp ended first: its message says more than a failed write.
    let result = lp
        .wait_with_output()
        .map_err(|error| format!("Could not run the lp program: {error}"))?;
    if !result.status.success() {
        let message = String::from_utf8_lossy(&result.stderr);
        return Err(format!(
            "Printing failed ({}): {}",
            result.status,
            message.trim()
        ));
    }
    written.map_err(|error| format!("Could not send the label to lp: {error}"))
}
