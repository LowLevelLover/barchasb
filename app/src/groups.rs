//! Objects that belong together. Those of one group have the same `group` number.

use std::collections::HashMap;

use barchasb::label::{Label, Object};

/// The objects by what acts as one: a whole group, or an object by itself.
pub fn units<'a>(objects: impl IntoIterator<Item = &'a Object>) -> Vec<Vec<&'a Object>> {
    let mut groups: HashMap<u32, usize> = HashMap::new();
    let mut all: Vec<Vec<&Object>> = Vec::new();
    for object in objects {
        let group = object.area().group;
        if let Some(&unit) = group.and_then(|group| groups.get(&group)) {
            all[unit].push(object);
            continue;
        }
        if let Some(group) = group {
            groups.insert(group, all.len());
        }
        all.push(vec![object]);
    }
    all
}

/// The ids of these objects.
pub fn ids<'a>(objects: impl IntoIterator<Item = &'a Object>) -> Vec<u32> {
    objects.into_iter().map(|object| object.area().id).collect()
}

/// The ids of the object and of all others in its group.
pub fn with_group(label: &Label, id: u32) -> Vec<u32> {
    let unit = units(&label.objects)
        .into_iter()
        .find(|unit| unit.iter().any(|object| object.area().id == id));
    unit.map(ids).unwrap_or_default()
}

/// The smallest number that no group of these objects has.
pub fn free_group<'a>(objects: impl IntoIterator<Item = &'a Object>) -> u32 {
    let taken: Vec<u32> = objects
        .into_iter()
        .filter_map(|object| object.area().group)
        .collect();
    let mut group = 1;
    while taken.contains(&group) {
        group += 1;
    }
    group
}

/// An object that is alone in its group, as the others were deleted, has none.
pub fn drop_single_groups(label: &mut Label) {
    let single: Vec<u32> = units(&label.objects)
        .into_iter()
        .filter(|unit| unit.len() == 1)
        .map(|unit| unit[0].area().id)
        .collect();
    for object in &mut label.objects {
        let area = object.area_mut();
        if single.contains(&area.id) {
            area.group = None;
        }
    }
}
