//! The movements of the canvas: objects glide to a new place, the label turns
//! and zooms in steps from where it was seen, the roll moves on for another row,
//! and what is removed fades.
//!
//! The state always changes at once; only what is seen follows.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use barchasb::label::{Area, Object};
use nsh_core::element::{
    AnimatedValue, Animation, ImageSrc, LayoutTransition, Spring, Timing, animated_value,
};
use nsh_core::prelude::*;

use super::smear::{Seen, Way, label_picture, smeared};
use super::{CORNER_MM, Canvas};
use crate::commands::in_background;
use crate::groups::ids;
use crate::motion::{quick, smooth, snappy, still};
use crate::pictures::Picture;
use crate::view::{NOT_PRINTED_OPACITY, pixel_box};

/// Rows that follow each other faster than this are shown without a movement:
/// the key is being held down.
const FAST_ROWS: Duration = Duration::from_millis(150);
/// How long the pictures of a new row are waited for.
const WAIT_FOR_PICTURES: Duration = Duration::from_millis(200);
/// How long the blur is seen.
const BLUR: Duration = Duration::from_millis(200);
/// How long a removed object is still seen.
const FADE_AWAY: Duration = Duration::from_millis(160);

/// What moves as a whole: the label with its roll, or the roll. It takes its new
/// place at once; `from` puts it back to where it was seen, and from there it
/// springs to the new place.
#[derive(Clone, Copy)]
pub(super) struct Movable {
    x: AnimatedValue,
    y: AnimatedValue,
    scale: AnimatedValue,
    degrees: AnimatedValue,
}

impl Movable {
    pub(super) fn new() -> Movable {
        Movable {
            x: animated_value(0.0),
            y: animated_value(0.0),
            scale: animated_value(1.0),
            degrees: animated_value(0.0),
        }
    }

    pub(super) fn bind(self, element: View) -> View {
        element
            .bind_translate_x(&self.x)
            .bind_translate_y(&self.y)
            .bind_scale(&self.scale)
            .bind_rotate(&self.degrees)
    }

    /// It was seen `x` and `y` points from its new place, `scale` times as big
    /// and turned by `degrees`. A movement that still runs goes on from where it
    /// is.
    fn from(self, x: f32, y: f32, scale: f32, degrees: f32, spring: Spring) {
        if still() {
            return;
        }
        add_way(self.x, x, 0.0, spring);
        add_way(self.y, y, 0.0, spring);
        add_way(self.scale, scale - 1.0, 1.0, spring);
        add_way(self.degrees, degrees, 0.0, spring);
    }

    /// Puts it where it belongs, at once.
    pub(super) fn stop(self) {
        self.x.set(0.0);
        self.y.set(0.0);
        self.scale.set(1.0);
        self.degrees.set(0.0);
    }
}

/// The shorter way round for a turn of `degrees`: -180 to 179 degrees.
fn shorter_turn(degrees: i32) -> f32 {
    ((degrees + 540) % 360 - 180) as f32
}

/// Moves `value` this much further from `rest`, and lets it spring back.
fn add_way(value: AnimatedValue, way: f32, rest: f32, spring: Spring) {
    value.set_offset(way);
    value.flatten_offset();
    value.spring(rest, spring);
}

/// A picture that only passes: the old label of a row change, a blur, or a
/// removed object. All its places are in points on the label.
#[derive(Clone, PartialEq)]
pub(super) struct Passing {
    number: u32,
    source: ImageSrc,
    place: [f32; 4],
    kind: Kind,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// The label of the row before, which fades while it moves away.
    OldLabel,
    Blur,
    /// A removed object, which fades and shrinks.
    Removed,
}

impl Passing {
    pub(super) fn number(&self) -> u32 {
        self.number
    }
}

/// The picture of an object as it is in the window now.
#[derive(Clone)]
pub(super) struct Shown {
    pub picture: Picture,
    pub source: ImageSrc,
    /// How far the object was turned when the picture was drawn.
    pub rotation: i32,
}

/// What the movements look at after every change.
#[derive(Clone)]
struct Before {
    layout: super::Layout,
    opened: u32,
    steps: u32,
    /// The width, height and gap of the label.
    size: [f32; 3],
    /// For the id, box and rotation of every object.
    objects: Vec<Object>,
    /// Whether the list was open when the canvas got this size.
    list_open: bool,
}

/// Follows every change of the label and of how it is shown, and starts the
/// movements. Call it while the canvas is built.
pub(super) fn follow_changes(canvas: Canvas) {
    let state = canvas.state;
    let last = stored(None::<Before>);
    effect(move || {
        let layout = canvas.layout.get();
        let opened = state.editor.opened.get();
        let steps = state.view.steps.get();
        let (size, objects) = state.editor.label.with(|label| {
            let size = [label.width_mm, label.height_mm, label.gap_mm];
            (size, label.objects.clone())
        });
        untracked(|| {
            let before = last.replace(None);
            // The canvas gets its new size a moment after the list opens or closes.
            let list_open = match &before {
                Some(before) if before.layout.canvas == layout.canvas => before.list_open,
                _ => state.list.open.get(),
            };
            let now = Before {
                layout,
                opened,
                steps,
                size,
                objects,
                list_open,
            };
            if let Some(before) = before
                && before.layout.scale > 0.0
            {
                move_from(canvas, &before, &now);
            }
            let there = ids(&now.objects);
            canvas
                .shown
                .with(|shown| shown.retain(|id, _| there.contains(id)));
            canvas.known.replace((opened, there));
            last.replace(Some(now));
        });
    });
    follow_rows(canvas);
}

fn move_from(canvas: Canvas, before: &Before, now: &Before) {
    let scrolled_before = canvas.scrolled(before.layout);
    if before.layout.scale != now.layout.scale {
        canvas.keep_point(before.layout, now.layout);
        end_page(canvas);
    }
    if now.opened != before.opened {
        canvas.sheet.stop();
        end_page(canvas);
        canvas.come_up_label();
        return;
    }
    remove_away(canvas, before, now);
    // A turn, a zoom in one step, or the list that takes or gives back its place:
    // the label goes there from where it was seen.
    let stepped = now.layout.rotation != before.layout.rotation || now.steps != before.steps;
    if stepped || now.list_open != before.list_open {
        end_page(canvas);
        // Turned clockwise, the label has less rotation on the roll.
        let degrees = shorter_turn(now.layout.rotation - before.layout.rotation);
        // Where the middle of the label is seen on the canvas.
        let middle = |layout: super::Layout, scrolled: (f32, f32)| {
            (
                layout.left + layout.label_width / 2.0 - scrolled.0,
                layout.top + layout.label_height / 2.0 - scrolled.1,
            )
        };
        let was = middle(before.layout, scrolled_before);
        let is = middle(now.layout, canvas.scrolled(now.layout));
        canvas.sheet.from(
            was.0 - is.0,
            was.1 - is.1,
            before.layout.scale / now.layout.scale,
            degrees,
            // As long as the list takes to rise.
            if stepped { quick() } else { smooth() },
        );
        canvas.hide_shadow();
        if degrees != 0.0 && !still() {
            blur_turn(canvas, degrees);
        }
    } else if now.size != before.size {
        // Another size of the label: all parts grow or shrink to their new places.
        if !still() {
            canvas
                .sheet_element
                .animate_layout(LayoutTransition::spring(smooth()));
        }
    } else if !canvas.state.live.pressed.get_untracked() && !still() && glides(before, now) {
        canvas
            .sheet_element
            .animate_layout(LayoutTransition::spring(snappy()));
    }
}

/// Whether objects stand at other places or have other sizes, and none was
/// turned: a turned one is turned by its own movement.
fn glides(before: &Before, now: &Before) -> bool {
    let was: HashMap<u32, &Area> = before
        .objects
        .iter()
        .map(|object| (object.area().id, object.area()))
        .collect();
    let mut moved = false;
    for object in &now.objects {
        let area = object.area();
        let Some(old) = was.get(&area.id) else {
            continue;
        };
        if old.rotation != area.rotation {
            return false;
        }
        moved |= old.x_mm != area.x_mm
            || old.y_mm != area.y_mm
            || old.width_mm != area.width_mm
            || old.height_mm != area.height_mm;
    }
    moved
}

/// Lets the pictures of removed objects fade where they were.
fn remove_away(canvas: Canvas, before: &Before, now: &Before) {
    if still() {
        return;
    }
    let now_there = ids(&now.objects);
    for object in &before.objects {
        let area = object.area();
        if now_there.contains(&area.id) {
            continue;
        }
        let shown = canvas.shown.with(|shown| shown.get(&area.id).cloned());
        if let Some(shown) = shown {
            let number = canvas.add_passing(
                shown.source,
                pixel_box(area, now.layout.scale),
                Kind::Removed,
            );
            canvas.remove_later(number, FADE_AWAY);
        }
    }
}

/// One element of the passing pictures, with its movement.
pub(super) fn passing_picture(canvas: Canvas, passing: ReadSignal<Passing>) -> View {
    let Passing {
        number,
        source,
        place,
        kind,
    } = passing.get_untracked();
    let picture = image(source)
        .absolute()
        .object_fit(ResizeMode::Stretch)
        .left(px(place[0]))
        .top(px(place[1]))
        .w(px(place[2]))
        .h(px(place[3]))
        .on_load(move |_: &_| {
            canvas.loaded.replace(number);
        });
    let opacity = animated_value(1.0);
    let wrapper = view().absolute().inset_0().bind_opacity(&opacity);
    match kind {
        Kind::OldLabel => {
            // It fades once it moves away.
            canvas.old_opacity.replace(Some(opacity));
            let drag = canvas.roll_back;
            wrapper
                .bind_translate_x(&drag.0)
                .bind_translate_y(&drag.1)
                .child(picture)
        }
        Kind::Blur => {
            opacity.set(0.0);
            Animation::sequence([
                Animation::timing(&opacity, 1.0, Timing::new(30.0, Easing::Linear)),
                Animation::delay(70.0),
                Animation::timing(&opacity, 0.0, Timing::new(100.0, Easing::Linear)),
            ])
            .start();
            wrapper.child(picture)
        }
        Kind::Removed => {
            let scale = animated_value(1.0);
            scale.timing(0.9, FADE_AWAY.as_millis() as f32, Easing::EaseOut);
            opacity.timing(0.0, FADE_AWAY.as_millis() as f32, Easing::EaseOut);
            view()
                .absolute()
                .left(px(place[0]))
                .top(px(place[1]))
                .w(px(place[2]))
                .h(px(place[3]))
                .bind_opacity(&opacity)
                .bind_scale(&scale)
                .child(picture.left_0().top_0())
        }
    }
}

/// What the label looks like now.
fn seen(canvas: Canvas) -> (f32, f32, Vec<Seen>) {
    canvas.state.editor.label.with_untracked(|label| {
        let seen = label.objects.iter().filter_map(|object| {
            let area = *object.area();
            // An object with an error has no picture.
            let shown = canvas.shown.with(|shown| shown.get(&area.id).cloned())?;
            Some(Seen {
                area,
                picture: shown.picture,
                turned: area.rotation - shown.rotation,
                opacity: if area.not_printed {
                    NOT_PRINTED_OPACITY
                } else {
                    1.0
                },
            })
        });
        (label.width_mm, label.height_mm, seen.collect())
    })
}

async fn compose(canvas: Canvas) -> Option<Picture> {
    let (width, height, seen) = seen(canvas);
    in_background(move || Ok(label_picture(width, height, CORNER_MM, &seen)))
        .await
        .ok()
}

/// Lays the blur of a movement over the label, `shift` points from its place.
/// It is left out if the movement, which `began` then, has ended or was
/// interrupted by now.
async fn blur(
    canvas: Canvas,
    picture: Picture,
    way: Way,
    shift: (f32, f32),
    (page, began): (u32, Instant),
) {
    let Ok((smear, margin)) = in_background(move || Ok(smeared(&picture, way))).await else {
        return;
    };
    if canvas.page.with(|now| *now) != page || began.elapsed() >= BLUR {
        return;
    }
    let layout = canvas.layout.get_untracked();
    let (beside, above) = (
        margin.0 * layout.label_width,
        margin.1 * layout.label_height,
    );
    let place = [
        shift.0 - beside,
        shift.1 - above,
        layout.label_width + 2.0 * beside,
        layout.label_height + 2.0 * above,
    ];
    let number = canvas.add_passing(smear.source(), place, Kind::Blur);
    canvas.remove_later(number, BLUR);
}

fn blur_turn(canvas: Canvas, degrees: f32) {
    let movement = (canvas.page.with(|page| *page), Instant::now());
    canvas.owner.run(|| {
        spawn(async move {
            // A moment later, when the objects are turned too.
            timer(Duration::from_millis(1)).await;
            if let Some(picture) = compose(canvas).await {
                let way = Way {
                    degrees,
                    ..Way::default()
                };
                blur(canvas, picture, way, (0.0, 0.0), movement).await;
            }
        })
    });
}

/// Ends the change of a row and the blur: the roll is in its place, at once.
pub(super) fn end_page(canvas: Canvas) {
    canvas.page.with(|page| *page += 1);
    canvas.passing.set(Vec::new());
    canvas.roll.stop();
}

/// Another row: the roll moves on by one label, as when it is printed.
fn follow_rows(canvas: Canvas) {
    let list = canvas.state.list;
    let last = stored(None::<(usize, u32)>);
    let since = stored(None::<Instant>);
    effect(move || {
        let now = (list.current(), list.resets.get());
        let Some(before) = last.replace(Some(now)) else {
            return;
        };
        if now.0 == before.0 || now.1 != before.1 {
            return;
        }
        let fast = since
            .replace(Some(Instant::now()))
            .is_some_and(|since| since.elapsed() < FAST_ROWS);
        untracked(|| {
            end_page(canvas);
            if !fast && !still() {
                turn_page(canvas, now.0 > before.0);
            }
        });
    });
}

fn turn_page(canvas: Canvas, forward: bool) {
    // The picture of the old label is made from what is seen now, before the
    // pictures of the new row come.
    let (width, height, seen_before) = seen(canvas);
    let page = canvas.page.with(|page| *page);
    canvas.owner.run(|| {
        spawn(async move {
            let Ok(old) =
                in_background(move || Ok(label_picture(width, height, CORNER_MM, &seen_before)))
                    .await
            else {
                return;
            };
            if canvas.page.with(|now| *now) != page {
                return;
            }
            // The old label lies over the new one until all of that is drawn.
            let layout = canvas.layout.get_untracked();
            let whole = [0.0, 0.0, layout.label_width, layout.label_height];
            canvas.roll_back.0.set(0.0);
            canvas.roll_back.1.set(0.0);
            let number = canvas.add_passing(old.source(), whole, Kind::OldLabel);
            let started = Instant::now();
            while (canvas.loaded.with(|loaded| *loaded) < number
                || canvas.drawing.with(|drawing| *drawing) > 0)
                && started.elapsed() < WAIT_FOR_PICTURES
            {
                timer(Duration::from_millis(4)).await;
            }
            // It was ended early, or there is yet another row.
            if canvas.page.with(|now| *now) != page {
                return;
            }
            // The next label comes from the printer, and the label before goes
            // back into it. Along the roll that is up or down; the roll itself is
            // turned.
            let way = if forward { layout.step } else { -layout.step };
            let angle = (layout.rotation as f32).to_radians();
            let (x, y) = (angle.sin().round() * way, angle.cos().round() * way);
            canvas.roll.from(x, y, 1.0, 0.0, quick());
            let began = Instant::now();
            canvas.hide_shadow();
            canvas.roll_back.0.set(-x);
            canvas.roll_back.1.set(-y);
            // In its new place it is a label like the others there: an empty one.
            if let Some(opacity) = canvas.old_opacity.replace(None) {
                opacity.timing(0.0, 250.0, Easing::EaseInOut);
            }
            canvas.remove_later(number, Duration::from_millis(250));

            // The same way in widths and heights of the label.
            let part = Way {
                x: x / layout.label_width,
                y: y / layout.label_height,
                degrees: 0.0,
            };
            let movement = (page, began);
            blur(canvas, old, part, (-x, -y), movement).await;
            if let Some(new) = compose(canvas).await {
                blur(canvas, new, part, (0.0, 0.0), movement).await;
            }
        })
    });
}

impl Canvas {
    fn add_passing(self, source: ImageSrc, place: [f32; 4], kind: Kind) -> u32 {
        let number = self.numbers.with(|number| {
            *number += 1;
            *number
        });
        self.passing.update(|passing| {
            passing.push(Passing {
                number,
                source,
                place,
                kind,
            })
        });
        number
    }

    fn remove_later(self, number: u32, after: Duration) {
        self.owner.run(|| {
            set_timeout(after, move || {
                self.passing
                    .update(|passing| passing.retain(|p| p.number != number));
            });
        });
    }

    /// The label has no shadow while it moves: painting it would hold up the
    /// first pictures of the movement.
    fn hide_shadow(self) {
        if still() {
            return;
        }
        self.shadow.set(false);
        self.owner.run(|| {
            set_timeout(Duration::from_millis(250), move || self.shadow.set(true));
        });
    }

    /// A label that opens comes up.
    fn come_up_label(self) {
        if still() {
            return;
        }
        let (scale, opacity) = self.label_in;
        scale.set(0.94);
        opacity.set(0.0);
        scale.spring(1.0, snappy());
        opacity.timing(1.0, 150.0, Easing::EaseOut);
    }

    /// An object that is added comes up.
    pub(super) fn come_up_if_added(self, id: u32, element: View) -> View {
        let opened = self.state.editor.opened.get_untracked();
        let added = self
            .known
            .with(|(then, ids)| *then == opened && !ids.contains(&id));
        if added {
            crate::motion::come_up(element, 0.8)
        } else {
            element
        }
    }

    /// A turned object is seen turning from where it was: this is the angle of
    /// that movement.
    pub(super) fn turn_of(self, object: ReadSignal<Object>) -> AnimatedValue {
        let turn = animated_value(0.0);
        let last = stored(None::<(i32, i32)>);
        effect(move || {
            let rotation = object.with(|object| object.area().rotation);
            let label = untracked(|| self.state.editor.label.with(|label| label.rotation));
            let Some((before, label_before)) = last.replace(Some((rotation, label))) else {
                return;
            };
            // With the label, everything moves as one.
            if before == rotation || label_before != label || still() {
                return;
            }
            add_way(turn, -shorter_turn(rotation - before), 0.0, snappy());
        });
        turn
    }
}
