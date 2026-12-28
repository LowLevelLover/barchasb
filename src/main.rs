//! The `barchasb` command.

use std::process::ExitCode;

use barchasb::bitmap::Bitmap;
use barchasb::file::read_label;
use barchasb::label::Label;
use barchasb::log;
use barchasb::printer;
use barchasb::render::render;
use barchasb::settings;
use barchasb::text::load_fonts;
use barchasb::tspl::to_tspl;

const USAGE: &str = "barchasb preview <label.barchasb> <picture.png>
barchasb print <label.barchasb> <printer> <copies>";

fn main() -> ExitCode {
    // `args_os`, because `args` crashes on an argument that is not UTF-8.
    let arguments: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect();

    match run(&arguments) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn run(arguments: &[String]) -> Result<(), String> {
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match arguments.as_slice() {
        ["preview", label_file, picture_file] => preview(label_file, picture_file),
        ["print", label_file, printer_name, copies] => print(label_file, printer_name, copies),
        _ => Err(USAGE.to_string()),
    }
}

fn preview(label_file: &str, picture_file: &str) -> Result<(), String> {
    // Stops a swapped or repeated name from overwriting the label file.
    if !picture_file.ends_with(".png") {
        return Err("The picture name must end with .png.".to_string());
    }
    let (_, bitmap) = draw(label_file)?;
    std::fs::write(picture_file, bitmap.to_png()?)
        .map_err(|error| format!("Could not write {picture_file}: {error}"))
}

fn print(label_file: &str, printer_name: &str, copies: &str) -> Result<(), String> {
    let copies = match copies.parse::<u32>() {
        Ok(number) if number >= 1 => number,
        _ => return Err("The number of copies must be a whole number of 1 or more.".to_string()),
    };
    let settings = settings::read(printer_name)?;
    let (label, bitmap) = draw(label_file)?;
    printer::send(printer_name, &to_tspl(&label, &bitmap, copies, &settings))?;

    // The log has the full path, or the name as typed if there is none.
    let path = std::path::absolute(label_file).map_or_else(
        |_| label_file.to_string(),
        |path| path.to_string_lossy().into_owned(),
    );
    // The labels are printed, so a log that cannot be written is no failure.
    if let Err(error) = log::add(printer_name, &path, u64::from(copies), "") {
        eprintln!("The labels are printed, but this print is not in the log. {error}");
    }
    Ok(())
}

/// Reads a label file and draws the label.
fn draw(label_file: &str) -> Result<(Label, Bitmap), String> {
    let file = std::fs::read(label_file)
        .map_err(|error| format!("Could not read {label_file}: {error}"))?;
    let label = read_label(&file)?;
    // It must never print "{price}" instead of a price.
    if label.needs_values() {
        return Err(
            "This label takes values from a list, a formula or {today}. \
                    The barchasb command cannot fill them in: print it from the window."
                .to_string(),
        );
    }
    let bitmap = render(&label, &mut load_fonts())?;
    Ok((label, bitmap))
}
