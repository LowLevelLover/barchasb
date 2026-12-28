//! GS1 data: fields that each begin with their number in brackets, such as (01)
//! for the product and (10) for the lot.

use qrcode_ai_gs1::{Gs1Element, element_string_of, parse_element_string};

/// The data as a code holds it: without brackets, and with the separator
/// `\u{1d}` only behind a field whose end cannot be known otherwise.
/// "(10)AB(17)261231" becomes "10AB\u{1d}17261231".
pub(crate) fn element_string(data: &str) -> Result<String, String> {
    let how = || "must be written as (01)09506000134352(10)ABC.".to_string();
    let fields = split(data).ok_or_else(how)?;
    let joined: Vec<String> = fields
        .iter()
        .map(|field| format!("{}{}", field.ai, field.value))
        .collect();
    let checked = parse_element_string(&joined.join("\u{1d}"));
    if let Some(issue) = checked.issues.first() {
        // Behind the sentence stands the rule of GS1 in brackets, which helps nobody here.
        let sentence = issue
            .rsplit_once(" (")
            .map_or(issue.as_str(), |(sentence, _rule)| sentence);
        return Err(format!("has wrong GS1 data. ({sentence})"));
    }
    // A forgotten bracket can still give right data: (01)0950600013435210ABC.
    if checked.elements != fields {
        return Err(how());
    }
    Ok(element_string_of(&fields))
}

/// The fields, or nothing when a bracket is missing.
fn split(data: &str) -> Option<Vec<Gs1Element>> {
    data.strip_prefix('(')?
        .split('(')
        .map(|field| {
            let (ai, value) = field.split_once(')')?;
            Some(Gs1Element {
                ai: ai.to_string(),
                value: value.to_string(),
            })
        })
        .collect()
}
