//! The order of the objects, objects that are pasted or duplicated, and objects
//! that are locked, not printed or flipped. That a locked object is copied but not
//! cut is in the window tests.

use barchasb::label::Object;
use barchasb_app::State;
use barchasb_app::actions::*;
use barchasb_app::geometry::Side;
use barchasb_app::objects::ObjectType;

use crate::common::run;
use crate::helpers::*;

/// Four objects, told apart by their x.
fn four() -> State {
    let state = State::new();
    let four: Vec<Object> = (0..4).map(|x| rectangle(state, x as f32, 0.0)).collect();
    place(state, &four);
    state
}

fn order(state: State) -> Vec<f32> {
    places(state).iter().map(|place| place[0]).collect()
}

fn select_at(state: State, xs: &[f32]) {
    let ids = objects(state)
        .iter()
        .filter(|object| xs.contains(&object.area().x_mm))
        .map(|object| object.area().id)
        .collect();
    state.editor.select(ids);
}

#[test]
fn to_the_front_and_to_the_back_in_one_step() {
    run(|| async {
        for (where_to, xs, expected) in [
            (Place::Front, vec![1.0], [0.0, 2.0, 3.0, 1.0]),
            (Place::Back, vec![2.0], [2.0, 0.0, 1.0, 3.0]),
            (Place::Front, vec![2.0, 0.0], [1.0, 3.0, 0.0, 2.0]),
            (Place::Back, vec![3.0, 1.0], [1.0, 3.0, 0.0, 2.0]),
        ] {
            let state = four();
            select_at(state, &xs);
            let mut ids = state.editor.selected.get_untracked();
            ids.sort();
            order_selected(state, where_to);
            assert_eq!(order(state), expected, "{xs:?}");
            let mut after = state.editor.selected.get_untracked();
            after.sort();
            assert_eq!(after, ids, "the selection stays");
            state.editor.undo();
            assert_eq!(order(state), [0.0, 1.0, 2.0, 3.0]);
            state.editor.redo();
            assert_eq!(order(state), expected);
        }
    });
}

#[test]
fn an_order_that_changes_nothing_is_no_step() {
    run(|| async {
        let state = four();
        select_at(state, &[1.0]);
        order_selected(state, Place::Front);
        let before = version(state);
        order_selected(state, Place::Front);
        select_at(state, &[0.0, 2.0]);
        order_selected(state, Place::Back);
        state.editor.select(vec![]);
        order_selected(state, Place::Back);
        order_selected(state, Place::Front);
        assert_eq!(version(state), before);
        // So one undo takes back the only change.
        state.editor.undo();
        assert_eq!(order(state), [0.0, 1.0, 2.0, 3.0]);
    });
}

#[test]
fn a_pasted_object_keeps_a_free_place_and_takes_2_mm_more_from_a_taken_one() {
    run(|| async {
        let state = State::new();
        let one = rectangle(state, 10.0, 10.0);
        add_pasted(state, std::slice::from_ref(&one));
        assert_eq!(places(state), [[10.0, 10.0]]);
        assert_eq!(selected_places(state), [[10.0, 10.0]]);
        add_pasted(state, std::slice::from_ref(&one));
        assert_eq!(places(state), [[10.0, 10.0], [12.0, 12.0]]);
        assert_eq!(selected_places(state), [[12.0, 12.0]]);
        add_pasted(state, std::slice::from_ref(&one));
        assert_eq!(places(state)[2], [14.0, 14.0]);
        let mut all = ids(state);
        all.sort();
        all.dedup();
        assert_eq!(all.len(), 3, "each has its own id");
        // Each paste is one step.
        state.editor.undo();
        assert_eq!(objects(state).len(), 2);
        state.editor.undo();
        assert_eq!(places(state), [[10.0, 10.0]]);
    });
}

#[test]
fn only_the_same_type_at_the_same_place_takes_the_place() {
    run(|| async {
        let state = State::new();
        place(state, &[rectangle(state, 10.0, 10.0)]);
        add_pasted(state, &[copied(state, ObjectType::Ellipse, 10.0, 10.0)]);
        add_pasted(
            state,
            &[with(rectangle(state, 10.0, 10.0), |a| a.width_mm = 25.0)],
        );
        add_pasted(
            state,
            &[with(rectangle(state, 10.0, 10.0), |a| a.height_mm = 15.0)],
        );
        add_pasted(state, &[rectangle(state, 10.5, 10.0)]);
        assert_eq!(
            places(state),
            [
                [10.0, 10.0],
                [10.0, 10.0],
                [10.0, 10.0],
                [10.0, 10.0],
                [10.5, 10.0]
            ]
        );
        // A label that was just opened can have longer numbers than a corrected one.
        state.editor.new_label(Default::default());
        place(state, &[rectangle(state, 10.004, 9.996)]);
        add_pasted(state, &[rectangle(state, 10.0, 10.0)]);
        assert_eq!(*places(state).last().unwrap(), [12.0, 12.0]);
    });
}

#[test]
fn objects_that_are_pasted_together_move_together() {
    run(|| async {
        let state = State::new();
        place(state, &[rectangle(state, 10.0, 10.0)]);
        add_pasted(
            state,
            &[
                copied(state, ObjectType::Qr, 40.0, 20.0),
                rectangle(state, 10.0, 10.0),
            ],
        );
        assert_eq!(places(state)[1..], [[42.0, 22.0], [12.0, 12.0]]);
    });
}

#[test]
fn pasting_ends_in_the_corner_and_stays_inside_the_label() {
    run(|| async {
        let state = State::new();
        let corner = rectangle(state, 80.0, 50.0);
        place(state, std::slice::from_ref(&corner));
        add_pasted(state, std::slice::from_ref(&corner));
        add_pasted(state, std::slice::from_ref(&corner));
        assert_eq!(places(state), [[80.0, 50.0]; 3]);
        // With room in one direction only, it goes that way as far as it can.
        state.editor.new_label(Default::default());
        let near = rectangle(state, 79.0, 50.0);
        place(state, std::slice::from_ref(&near));
        add_pasted(state, std::slice::from_ref(&near));
        add_pasted(state, std::slice::from_ref(&near));
        assert_eq!(places(state), [[79.0, 50.0], [80.0, 50.0], [80.0, 50.0]]);
    });
}

#[test]
fn what_does_not_fit_is_made_to_fit_before_a_free_place_is_looked_for() {
    run(|| async {
        let state = State::new();
        state.editor.change(|label| label.width_mm = 50.0);
        add_pasted(
            state,
            &[with(rectangle(state, 5.0, 10.0), |a| a.width_mm = 90.0)],
        );
        let first = objects(state)[0].clone();
        assert_eq!((first.area().x_mm, first.area().width_mm), (0.0, 50.0));
        state.editor.new_label(Default::default());
        place(state, &[rectangle(state, 80.0, 10.0)]);
        // From a bigger label: kept inside, it would lie exactly on the other one.
        add_pasted(state, &[rectangle(state, 90.0, 10.0)]);
        assert_eq!(*places(state).last().unwrap(), [80.0, 12.0]);
        state.editor.undo();
        assert_eq!(places(state), [[80.0, 10.0]]);
    });
}

fn group_of_two(state: State) -> [Object; 2] {
    [
        with(rectangle(state, 10.0, 10.0), |a| a.group = Some(1)),
        with(copied(state, ObjectType::Qr, 50.0, 10.0), |a| {
            a.group = Some(1)
        }),
    ]
}

#[test]
fn a_pasted_group_is_a_new_group_also_when_it_is_pasted_twice() {
    run(|| async {
        let state = State::new();
        let group = group_of_two(state);
        place(state, &group);
        add_pasted(state, &group);
        add_pasted(state, &group);
        let all = groups(state);
        assert_eq!([all[1], all[3], all[5]], [all[0], all[2], all[4]]);
        let mut numbers = vec![all[0], all[2], all[4]];
        assert!(numbers.iter().all(Option::is_some));
        numbers.sort();
        numbers.dedup();
        assert_eq!(numbers.len(), 3);
        assert_eq!(state.editor.selected.get_untracked(), ids(state)[4..]);
    });
}

#[test]
fn one_object_out_of_a_group_has_no_group_and_joins_none() {
    run(|| async {
        let state = State::new();
        place(state, &group_of_two(state));
        add_pasted(
            state,
            &[with(copied(state, ObjectType::Ellipse, 30.0, 30.0), |a| {
                a.group = Some(1)
            })],
        );
        assert_eq!(groups(state), [Some(1), Some(1), None]);
        add_pasted(
            state,
            &[with(rectangle(state, 10.0, 40.0), |a| a.group = Some(7))],
        );
        assert_eq!(groups(state), [Some(1), Some(1), None, None]);
    });
}

#[test]
fn all_the_settings_come_with_a_pasted_object() {
    run(|| async {
        let state = State::new();
        let mut words = copied(state, ObjectType::Text, 10.0, 10.0);
        words.area_mut().rotation = 90;
        let Object::Text(text) = &mut words else {
            panic!("a text");
        };
        (text.text, text.size_pt) = ("{price}".to_string(), 9.0);
        add_pasted(state, std::slice::from_ref(&words));
        words.area_mut().id = 0;
        assert_eq!(state_of(state), [words]);
    });
}

#[test]
fn duplicates_lie_2_mm_further_but_not_outside_and_are_selected() {
    run(|| async {
        let state = State::new();
        place(
            state,
            &[
                rectangle(state, 10.0, 10.0),
                copied(state, ObjectType::Qr, 79.0, 50.0),
            ],
        );
        state.editor.select(ids(state));
        duplicate_selected(state);
        // Only 1 mm to the right and none down, so that both keep their places.
        assert_eq!(
            places(state),
            [[10.0, 10.0], [79.0, 50.0], [11.0, 10.0], [80.0, 50.0]]
        );
        assert_eq!(selected_places(state), [[11.0, 10.0], [80.0, 50.0]]);
        state.editor.undo();
        assert_eq!(objects(state).len(), 2);
    });
}

#[test]
fn a_duplicate_stays_where_an_object_of_the_same_type_already_stands() {
    run(|| async {
        let state = State::new();
        place(
            state,
            &[rectangle(state, 10.0, 10.0), rectangle(state, 12.0, 12.0)],
        );
        pick(state, &[0]);
        duplicate_selected(state);
        assert_eq!(*places(state).last().unwrap(), [12.0, 12.0]);
    });
}

#[test]
fn after_a_group_is_deleted_down_to_one_object_its_copy_has_no_group() {
    run(|| async {
        let state = State::new();
        place(
            state,
            &[
                rectangle(state, 10.0, 10.0),
                copied(state, ObjectType::Qr, 50.0, 10.0),
            ],
        );
        state.editor.select(ids(state));
        group_selected(state);
        pick(state, &[1]);
        delete_selected(state);
        pick(state, &[0]);
        duplicate_selected(state);
        assert_eq!(groups(state), [None, None]);
    });
}

#[test]
fn a_locked_object_alone_is_changed_by_no_action_and_there_is_no_step() {
    run(|| async {
        type Action = (&'static str, fn(State));
        let actions: [Action; 12] = [
            ("move", |s| move_selected(s, 5.0, 5.0)),
            ("to the front", |s| order_selected(s, Place::Front)),
            ("to the back", |s| order_selected(s, Place::Back)),
            ("delete", delete_selected),
            ("rotate", rotate_selected),
            ("not printed", toggle_not_printed),
            ("align", |s| align_selected(s, Side::Start)),
            ("align to the bottom", |s| align_selected(s, Side::Bottom)),
            ("flip", |s| flip_selected(s, Direction::Horizontal)),
            ("flip downwards", |s| flip_selected(s, Direction::Vertical)),
            ("group", group_selected),
            ("ungroup", ungroup_selected),
        ];
        for (what, action) in actions {
            let state = State::new();
            place(
                state,
                &[
                    with(rectangle(state, 30.0, 10.0), |a| a.locked = true),
                    rectangle(state, 5.0, 30.0),
                    rectangle(state, 60.0, 30.0),
                ],
            );
            pick(state, &[0]);
            nothing(state, what, || action(state));
            assert_eq!(
                state.editor.selected.get_untracked(),
                [ids(state)[0]],
                "{what}"
            );
        }
    });
}

/// A locked text in front of two others, the first two selected.
fn two_with_a_locked_one() -> (State, Vec<Object>) {
    let state = State::new();
    let text = |x, y| copied(state, ObjectType::Text, x, y);
    place(
        state,
        &[
            with(text(30.0, 10.0), |a| a.locked = true),
            text(5.0, 30.0),
            text(60.0, 30.0),
        ],
    );
    pick(state, &[0, 1]);
    (state, state_of(state))
}

#[test]
fn a_locked_object_stays_when_the_others_are_moved_ordered_deleted_or_turned() {
    run(|| async {
        let (state, before) = two_with_a_locked_one();
        move_selected(state, 5.0, 2.0);
        let moved = with(before[1].clone(), |a| (a.x_mm, a.y_mm) = (10.0, 32.0));
        assert_eq!(
            state_of(state),
            [before[0].clone(), moved, before[2].clone()]
        );

        let (state, before) = two_with_a_locked_one();
        order_selected(state, Place::Front);
        assert_eq!(
            state_of(state),
            [before[0].clone(), before[2].clone(), before[1].clone()]
        );
        state.editor.undo();
        place(state, &[copied(state, ObjectType::Text, 1.0, 1.0)]);
        pick(state, &[3, 0]);
        order_selected(state, Place::Back);
        // The locked one does not go back with the other one.
        assert_eq!(order(state), [1.0, 30.0, 5.0, 60.0]);

        let (state, before) = two_with_a_locked_one();
        delete_selected(state);
        assert_eq!(state_of(state), [before[0].clone(), before[2].clone()]);

        // It is not turned: the other one is, as if it were alone.
        let (state, before) = two_with_a_locked_one();
        rotate_selected(state);
        let after = state_of(state);
        assert_eq!(after[0], before[0]);
        let turned = after[1].area();
        assert_eq!(
            (turned.rotation, turned.width_mm, turned.height_mm),
            (90, 10.0, 20.0)
        );
        assert_eq!(after[2], before[2]);

        let (state, before) = two_with_a_locked_one();
        toggle_not_printed(state);
        let off = with(before[1].clone(), |a| a.not_printed = true);
        assert_eq!(state_of(state), [before[0].clone(), off, before[2].clone()]);
    });
}

#[test]
fn a_locked_object_is_left_out_by_group_and_ungroup() {
    run(|| async {
        let state = State::new();
        place(
            state,
            &[
                with(rectangle(state, 1.0, 1.0), |a| a.locked = true),
                rectangle(state, 2.0, 2.0),
                rectangle(state, 3.0, 3.0),
            ],
        );
        pick(state, &[0, 1]);
        assert!(!can_group(state));
        pick(state, &[0, 1, 2]);
        assert!(can_group(state));
        group_selected(state);
        let all = groups(state);
        assert_eq!(all[0], None);
        assert!(all[1].is_some());
        assert_eq!(all[2], all[1]);

        state.editor.new_label(Default::default());
        let of = |x: f32, group, locked| {
            with(rectangle(state, x, x), |a| {
                (a.group, a.locked) = (Some(group), locked)
            })
        };
        place(
            state,
            &[
                of(1.0, 1, true),
                of(2.0, 1, true),
                of(3.0, 2, false),
                of(4.0, 2, false),
            ],
        );
        pick(state, &[0, 1]);
        assert!(!can_ungroup(state));
        pick(state, &[0, 1, 2, 3]);
        assert!(can_ungroup(state));
        ungroup_selected(state);
        assert_eq!(groups(state), [Some(1), Some(1), None, None]);
    });
}

#[test]
fn copies_of_a_locked_object_are_not_locked_and_keep_all_other_settings() {
    run(|| async {
        let state = State::new();
        let flipped = with(copied(state, ObjectType::Text, 10.0, 10.0), |a| {
            (a.locked, a.not_printed) = (true, true);
            (a.flip_horizontal, a.flip_vertical) = (true, true);
        });
        place(state, &[flipped]);
        pick(state, &[0]);
        duplicate_selected(state);
        let first = state_of(state)[0].clone();
        add_pasted(state, &[first]);
        let all = objects(state);
        assert_eq!(all.len(), 3);
        for copy in &all[1..] {
            let area = copy.area();
            assert!(!area.locked);
            assert!(area.not_printed && area.flip_horizontal && area.flip_vertical);
        }
        assert!(all[0].area().locked);
    });
}

#[test]
fn others_are_aligned_to_the_locked_ones_which_stay() {
    run(|| async {
        let state = State::new();
        let locked = |x, y| with(rectangle(state, x, y), |a| a.locked = true);
        place(state, &[locked(30.0, 10.0), rectangle(state, 5.0, 30.0)]);
        pick(state, &[0, 1]);
        align_selected(state, Side::Start);
        assert_eq!(places(state), [[30.0, 10.0], [30.0, 30.0]]);
        align_selected(state, Side::Top);
        assert_eq!(places(state), [[30.0, 10.0], [30.0, 10.0]]);

        state.editor.new_label(Default::default());
        place(
            state,
            &[
                locked(30.0, 10.0),
                locked(50.0, 20.0),
                rectangle(state, 5.0, 30.0),
                rectangle(state, 75.0, 40.0),
            ],
        );
        pick(state, &[0, 1, 2, 3]);
        align_selected(state, Side::Start);
        assert_eq!(order(state), [30.0, 50.0, 30.0, 30.0]);
        align_selected(state, Side::End);
        assert_eq!(order(state), [30.0, 50.0, 50.0, 50.0]);

        // Without a locked one, as before.
        state.editor.new_label(Default::default());
        place(
            state,
            &[rectangle(state, 30.0, 10.0), rectangle(state, 5.0, 30.0)],
        );
        pick(state, &[0, 1]);
        align_selected(state, Side::Start);
        assert_eq!(order(state), [5.0, 5.0]);
        // One object alone goes to the edge of the label.
        pick(state, &[0]);
        align_selected(state, Side::End);
        assert_eq!(order(state), [80.0, 5.0]);
    });
}

#[test]
fn an_aligned_group_stays_inside_the_label_and_keeps_its_shape() {
    run(|| async {
        for (side, across, wanted, locked_at) in [
            (Side::Start, 0, [60.0, 90.0], 95.0),
            (Side::Top, 1, [20.0, 50.0], 55.0),
        ] {
            let state = State::new();
            let spot = |value: f32, size: f32| {
                let (x, y) = if across == 0 {
                    (value, 1.0)
                } else {
                    (1.0, value)
                };
                with(rectangle(state, x, y), |a| {
                    (a.width_mm, a.height_mm) = (size, size)
                })
            };
            let grouped = |value| with(spot(value, 10.0), |a| a.group = Some(1));
            place(
                state,
                &[
                    with(spot(locked_at, 5.0), |a| a.locked = true),
                    grouped(10.0),
                    grouped(40.0),
                ],
            );
            pick(state, &[0, 1, 2]);
            align_selected(state, side);
            let got: Vec<f32> = places(state).iter().map(|p| p[across]).collect();
            assert_eq!(got, [locked_at, wanted[0], wanted[1]]);
        }
    });
}

#[test]
fn locking_one_of_a_group_locks_all_of_it_and_one_undo_takes_it_back() {
    run(|| async {
        let state = State::new();
        let locks = |state| {
            objects(state)
                .iter()
                .map(|o| o.area().locked)
                .collect::<Vec<_>>()
        };
        let grouped = |x| with(rectangle(state, x, x), |a| a.group = Some(1));
        place(
            state,
            &[grouped(1.0), grouped(2.0), rectangle(state, 3.0, 3.0)],
        );
        pick(state, &[0]);
        toggle_lock(state);
        assert_eq!(locks(state), [true, true, false]);
        state.editor.undo();
        assert_eq!(locks(state), [false, false, false]);
        state.editor.redo();
        pick(state, &[1]);
        toggle_lock(state);
        assert_eq!(locks(state), [false, false, false]);

        // A mixture is locked, and only when all are locked they are unlocked.
        state.editor.new_label(Default::default());
        place(
            state,
            &[
                with(rectangle(state, 1.0, 1.0), |a| a.locked = true),
                rectangle(state, 2.0, 2.0),
            ],
        );
        pick(state, &[0, 1]);
        toggle_lock(state);
        assert_eq!(locks(state), [true, true]);
        toggle_lock(state);
        assert_eq!(locks(state), [false, false]);
        state.editor.undo();
        assert_eq!(locks(state), [true, true]);

        // Without a selection there is no step.
        state.editor.select(vec![]);
        nothing(state, "lock", || toggle_lock(state));
        nothing(state, "not printed", || toggle_not_printed(state));
    });
}

#[test]
fn all_selected_are_taken_off_the_print_and_only_then_put_back() {
    run(|| async {
        let state = State::new();
        place(
            state,
            &[
                with(rectangle(state, 1.0, 1.0), |a| a.not_printed = true),
                copied(state, ObjectType::Qr, 30.0, 1.0),
            ],
        );
        let off = |state| {
            objects(state)
                .iter()
                .map(|o| o.area().not_printed)
                .collect::<Vec<_>>()
        };
        pick(state, &[0, 1]);
        assert!(!not_printed(state));
        toggle_not_printed(state);
        assert_eq!(off(state), [true, true]);
        assert!(not_printed(state));
        toggle_not_printed(state);
        assert_eq!(off(state), [false, false]);
        assert!(!not_printed(state));
        state.editor.undo();
        assert_eq!(off(state), [true, true]);
    });
}

#[test]
fn a_flip_is_as_the_eye_sees_it_on_a_turned_object_too() {
    run(|| async {
        // By the rotation: which flags a horizontal and a vertical flip set.
        for (rotation, horizontal, vertical) in [
            (0, (true, false), (false, true)),
            (90, (false, true), (true, false)),
            (180, (true, false), (false, true)),
            (270, (false, true), (true, false)),
        ] {
            let state = State::new();
            let text = with(copied(state, ObjectType::Text, 10.0, 10.0), |a| {
                a.rotation = rotation
            });
            place(state, &[text]);
            pick(state, &[0]);
            let before = state_of(state);
            let flips = || {
                let area = *objects(state)[0].area();
                (area.flip_horizontal, area.flip_vertical)
            };
            for (direction, wanted) in [
                (Direction::Horizontal, horizontal),
                (Direction::Vertical, vertical),
            ] {
                assert!(can_flip(state));
                flip_selected(state, direction);
                assert_eq!(flips(), wanted, "turned by {rotation}");
                flip_selected(state, direction);
                assert_eq!(state_of(state), before, "twice, turned by {rotation}");
            }
            flip_selected(state, Direction::Horizontal);
            state.editor.undo();
            assert_eq!(state_of(state), before);
        }
    });
}

#[test]
fn shapes_and_texts_can_be_flipped_codes_and_several_objects_cannot() {
    run(|| async {
        use ObjectType::*;
        for object_type in [Rectangle, Ellipse, Line, Image, Code128, Qr, Ean13, Barcode] {
            let state = State::new();
            place(state, &[copied(state, object_type, 10.0, 10.0)]);
            pick(state, &[0]);
            let flips = matches!(object_type, Rectangle | Ellipse | Line | Image);
            assert_eq!(can_flip(state), flips, "{object_type:?}");
            if flips {
                flip_selected(state, Direction::Horizontal);
                assert!(objects(state)[0].area().flip_horizontal, "{object_type:?}");
            } else {
                nothing(state, "horizontal", || {
                    flip_selected(state, Direction::Horizontal)
                });
                nothing(state, "vertical", || {
                    flip_selected(state, Direction::Vertical)
                });
            }
        }
        let state = State::new();
        place(
            state,
            &[rectangle(state, 1.0, 1.0), rectangle(state, 30.0, 1.0)],
        );
        pick(state, &[0, 1]);
        assert!(!can_flip(state));
        nothing(state, "two", || flip_selected(state, Direction::Horizontal));
        pick(state, &[0]);
        toggle_lock(state);
        assert!(!can_flip(state));
    });
}
