//! What the tests of the editor share.

use barchasb::label::Object;
use barchasb_app::State;
use barchasb_app::objects::{ObjectType, new_object, next_id};

/// An object as it comes from the clipboard: 20 x 10 mm.
pub fn copied(state: State, object_type: ObjectType, x_mm: f32, y_mm: f32) -> Object {
    let mut object = state
        .editor
        .label
        .with_untracked(|label| new_object(object_type, label));
    let area = object.area_mut();
    (area.x_mm, area.y_mm, area.width_mm, area.height_mm) = (x_mm, y_mm, 20.0, 10.0);
    object
}

pub fn rectangle(state: State, x_mm: f32, y_mm: f32) -> Object {
    copied(state, ObjectType::Rectangle, x_mm, y_mm)
}

/// The object with something else set.
pub fn with(mut object: Object, change: impl FnOnce(&mut barchasb::label::Area)) -> Object {
    change(object.area_mut());
    object
}

/// Puts objects on the label without the rules of pasting, all in one step, or
/// the first object of a group would be a group of one.
pub fn place(state: State, objects: &[Object]) {
    let objects = objects.to_vec();
    state.editor.change(|label| {
        label.objects.extend(objects.into_iter().map(|mut object| {
            object.area_mut().id = next_id();
            object
        }));
    });
}

pub fn objects(state: State) -> Vec<Object> {
    state.editor.label.get_untracked().objects
}

/// The objects without their ids, to compare what they are.
pub fn state_of(state: State) -> Vec<Object> {
    let mut objects = objects(state);
    for object in &mut objects {
        object.area_mut().id = 0;
    }
    objects
}

pub fn places(state: State) -> Vec<[f32; 2]> {
    objects(state)
        .iter()
        .map(|object| [object.area().x_mm, object.area().y_mm])
        .collect()
}

pub fn selected_places(state: State) -> Vec<[f32; 2]> {
    state
        .editor
        .selected_objects()
        .iter()
        .map(|object| [object.area().x_mm, object.area().y_mm])
        .collect()
}

pub fn groups(state: State) -> Vec<Option<u32>> {
    objects(state).iter().map(|o| o.area().group).collect()
}

pub fn ids(state: State) -> Vec<u32> {
    objects(state).iter().map(|o| o.area().id).collect()
}

/// Selects the objects at these places in the order of the label.
pub fn pick(state: State, indexes: &[usize]) {
    let ids = ids(state);
    state
        .editor
        .select(indexes.iter().map(|&i| ids[i]).collect());
}

pub fn version(state: State) -> u32 {
    state.editor.version.get_untracked()
}

/// That the action changes nothing and makes no undo step.
pub fn nothing(state: State, what: &str, action: impl FnOnce()) {
    let (before_version, before) = (version(state), state_of(state));
    action();
    assert_eq!(state_of(state), before, "{what}");
    assert_eq!(version(state), before_version, "{what}");
}
