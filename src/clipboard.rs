//! The objects that the window puts on the clipboard.

use serde::Deserialize;

use crate::label::Object;

/// What the window puts on the clipboard: `{"barchasb":1,"objects":[…]}`.
#[derive(Deserialize)]
struct Copied {
    barchasb: u32,
    objects: Vec<serde_json::Value>,
}

/// The objects in a text of the clipboard, checked as in a label file. Not set
/// for a text that was not copied in Barchasb.
pub fn read_objects(text: &str) -> Result<Option<Vec<Object>>, String> {
    let Ok(copied) = serde_json::from_str::<Copied>(text) else {
        return Ok(None);
    };
    if copied.barchasb != 1 {
        return Ok(None);
    }
    let mut objects = Vec::new();
    for (index, value) in copied.objects.into_iter().enumerate() {
        let object: Object = serde_json::from_value(value)
            .map_err(|error| format!("The copied objects are not valid: {error}"))?;
        object
            .check()
            .map_err(|problem| object.error(index, &problem))?;
        objects.push(object);
    }
    Ok(Some(objects))
}
