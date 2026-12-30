//! What belongs together, and what is done with it as one.

use barchasb::label::Label;
use barchasb_app::State;
use barchasb_app::actions::*;
use barchasb_app::geometry::Side;
use barchasb_app::objects::{ObjectType, new_object};

use crate::common::{folder, run};
use crate::helpers::*;

/// Three rectangles of 10 x 10 mm, and their ids.
fn three() -> (State, [u32; 3]) {
    let state = State::new();
    for (x, y) in [(10.0, 10.0), (30.0, 20.0), (60.0, 40.0)] {
        let square = with(rectangle(state, x, y), |a| {
            (a.width_mm, a.height_mm) = (10.0, 10.0)
        });
        state.editor.add(square);
    }
    state.editor.select(vec![]);
    let ids = ids(state);
    (state, [ids[0], ids[1], ids[2]])
}

fn group(state: State, ids: &[u32]) {
    state.editor.select(ids.to_vec());
    group_selected(state);
}

fn selected(state: State) -> Vec<u32> {
    state.editor.selected.get_untracked()
}

#[test]
fn grouping_is_one_step_and_the_objects_stay_selected() {
    run(|| async {
        let (state, [a, b, _]) = three();
        group(state, &[a, b]);
        assert_eq!(groups(state), [Some(1), Some(1), None]);
        assert_eq!(selected(state), [a, b]);
        state.editor.undo();
        assert_eq!(groups(state), [None, None, None]);
        state.editor.redo();
        ungroup_selected(state);
        assert_eq!(groups(state), [None, None, None]);
        assert_eq!(selected(state), [a, b]);
    });
}

#[test]
fn group_is_only_for_more_than_one_and_not_for_what_is_a_group_already() {
    run(|| async {
        let (state, [a, b, c]) = three();
        let can = || (can_group(state), can_ungroup(state));
        assert_eq!(can(), (false, false));
        state.editor.select(vec![a]);
        assert_eq!(can(), (false, false));
        state.editor.select(vec![a, b]);
        assert_eq!(can(), (true, false));
        group_selected(state);
        assert_eq!(can(), (false, true));
        state.editor.select(vec![a, b, c]);
        assert_eq!(can(), (true, true));
    });
}

#[test]
fn a_group_in_another_one_becomes_part_of_it() {
    run(|| async {
        let (state, [a, b, c]) = three();
        group(state, &[a, b]);
        group(state, &[a, b, c]);
        let all = groups(state);
        assert!(all[0].is_some() && all[1] == all[0] && all[2] == all[0]);
        state.editor.select(vec![c]);
        ungroup_selected(state);
        assert_eq!(groups(state), [None, None, None]);
    });
}

#[test]
fn ungroup_leaves_other_groups_alone() {
    run(|| async {
        let (state, [a, b, _]) = three();
        group(state, &[a, b]);
        duplicate_selected(state);
        state.editor.select_whole(a);
        ungroup_selected(state);
        assert_eq!(groups(state), [None, None, None, Some(2), Some(2)]);
    });
}

#[test]
fn a_group_of_which_one_object_is_left_is_no_group() {
    run(|| async {
        let (state, [a, b, _]) = three();
        group(state, &[a, b]);
        state.editor.select(vec![b]);
        delete_selected(state);
        assert_eq!(groups(state), [None, None]);
        state.editor.undo();
        assert_eq!(groups(state), [Some(1), Some(1), None]);
    });
}

#[test]
fn a_group_of_one_in_a_file_is_no_group_and_opening_it_changes_nothing() {
    run(|| async {
        let state = State::new();
        let mut label: Label = state.editor.label.get_untracked();
        let mut lonely = new_object(ObjectType::Qr, &label);
        lonely.area_mut().group = Some(7);
        label.objects = vec![lonely];
        std::fs::create_dir_all(folder()).unwrap();
        let file = folder().join("lonely.json");
        std::fs::write(&file, serde_json::to_string(&label).unwrap()).unwrap();
        state
            .editor
            .open(file.to_str().unwrap().to_string())
            .await
            .unwrap();
        assert_eq!(groups(state), [None]);
        assert!(!state.editor.unsaved());
        assert!(!state.editor.can_undo());
    });
}

#[test]
fn one_object_selects_all_of_its_group_and_shift_adds_or_takes_out_all() {
    run(|| async {
        let (state, [a, b, c]) = three();
        group(state, &[a, b]);
        state.editor.select_whole(b);
        assert_eq!(selected(state), [a, b]);
        state.editor.select(vec![c]);
        state.editor.toggle(b);
        let mut all = selected(state);
        all.sort();
        assert_eq!(all, [a, b, c]);
        state.editor.toggle(a);
        assert_eq!(selected(state), [c]);
        // One object inside the group is selected: the others come to it.
        state.editor.select(vec![a]);
        state.editor.toggle(b);
        assert_eq!(selected(state), [a, b]);
    });
}

#[test]
fn a_group_moves_and_aligns_as_one() {
    run(|| async {
        let (state, [a, b, _]) = three();
        group(state, &[a, b]);
        move_selected(state, 500.0, 0.0);
        assert_eq!(places(state), [[70.0, 10.0], [90.0, 20.0], [60.0, 40.0]]);
        state.editor.undo();
        state.editor.select(vec![a, b]);
        // A group alone is aligned to the label.
        align_selected(state, Side::End);
        align_selected(state, Side::Bottom);
        assert_eq!(places(state)[..2], [[70.0, 40.0], [90.0, 50.0]]);

        // With others, it is aligned like one box.
        let (state, [a2, b2, c2]) = three();
        group(state, &[a2, b2]);
        state.editor.select(vec![a2, b2, c2]);
        align_selected(state, Side::Start);
        assert_eq!(places(state), [[10.0, 10.0], [30.0, 20.0], [10.0, 40.0]]);
        align_selected(state, Side::Middle);
        // All reaches from 10 to 50 mm, the group is 20 mm high.
        let ys: Vec<f32> = places(state).iter().map(|p| p[1]).collect();
        assert_eq!(ys, [20.0, 30.0, 25.0]);
    });
}

#[test]
fn copies_of_groups_are_groups_of_their_own() {
    run(|| async {
        let (state, [a, b, _]) = three();
        group(state, &[a, b]);
        duplicate_selected(state);
        assert_eq!(groups(state), [Some(1), Some(1), None, Some(2), Some(2)]);
        assert_eq!(selected(state), ids(state)[3..]);
        state.editor.select(ids(state));
        duplicate_selected(state);
        assert_eq!(
            groups(state),
            [
                Some(1),
                Some(1),
                None,
                Some(2),
                Some(2),
                Some(3),
                Some(3),
                None,
                Some(4),
                Some(4)
            ]
        );
    });
}

#[test]
fn the_copy_of_one_object_inside_a_group_belongs_to_that_group() {
    run(|| async {
        let (state, [a, b, _]) = three();
        group(state, &[a, b]);
        state.editor.select(vec![a]);
        duplicate_selected(state);
        assert_eq!(groups(state), [Some(1), Some(1), None, Some(1)]);
    });
}
