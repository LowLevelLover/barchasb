//! How the label is shown: it fits the window, or it has a zoom.

use barchasb::bitmap::mm_to_dots;
use barchasb::label::Area;
use nsh_core::prelude::*;

use crate::geometry::DOTS_PER_MM;

/// Points per millimetre at 100 percent: the size a screen takes as real.
const REAL_SCALE: f32 = 96.0 / 25.4;
/// How much one step of zoom changes the size.
const ZOOM_STEP: f32 = 1.25;
const SMALLEST_PERCENT: f32 = 10.0;
const BIGGEST_PERCENT: f32 = 2000.0;
/// A zoom by less than this comes from fingers on a touchpad, which already
/// move evenly. A notch of a mouse wheel is more.
const SMALLEST_STEP: f32 = 1.08;
/// How dark an object that is not printed is shown.
pub const NOT_PRINTED_OPACITY: f32 = 0.4;

/// On a whole pixel of the screen, so that nothing is blurred.
pub fn snap_to_pixel(points: f32) -> f32 {
    round_to_nearest_pixel(px(points)).0
}

/// A box of the label in whole printer dots, as printed: x, y, width and height,
/// in points. `scale` is in points per millimetre.
pub fn dot_box(area: &Area, scale: f32) -> [f32; 4] {
    let points_per_dot = scale / DOTS_PER_MM;
    let points = |dots: i32| dots as f32 * points_per_dot;
    [
        points(mm_to_dots(area.x_mm)),
        points(mm_to_dots(area.y_mm)),
        points(mm_to_dots(area.width_mm).max(1)),
        points(mm_to_dots(area.height_mm).max(1)),
    ]
}

/// Where the box is on the screen: its corner and its sides on whole pixels, so
/// that its picture is not blurred.
pub fn pixel_box(area: &Area, scale: f32) -> [f32; 4] {
    let [x, y, width, height] = dot_box(area, scale);
    // At least one pixel, so that a thin line does not go away.
    let side = |points: f32| snap_to_pixel(points).max(1.0 / pixel_ratio());
    [
        snap_to_pixel(x),
        snap_to_pixel(y),
        side(width),
        side(height),
    ]
}

/// `Copy`: closures take it as they take a signal. `scale` and `percent` are
/// followed when a binding calls them.
#[derive(Clone, Copy)]
pub struct ViewScale {
    /// Points per millimetre at which the label fits. The canvas sets it.
    pub fit_scale: Signal<f32>,
    /// Counts the zooms in one step. The canvas makes each an even movement.
    pub steps: Signal<u32>,
    /// Points per millimetre, or not set to fit the window.
    zoom: Signal<Option<f32>>,
}

impl ViewScale {
    /// Call it only while a component is built.
    pub fn new() -> ViewScale {
        ViewScale {
            fit_scale: signal(0.0),
            steps: signal(0),
            zoom: signal(None),
        }
    }

    /// Points per millimetre.
    pub fn scale(self) -> f32 {
        self.scale_to_fit(self.fit_scale.get())
    }

    /// The scale of a label that fits at `fit`: the zoom, if one was chosen.
    pub fn scale_to_fit(self, fit: f32) -> f32 {
        self.zoom.get().unwrap_or(fit)
    }

    pub fn percent(self) -> i32 {
        (self.scale() / REAL_SCALE * 100.0).round() as i32
    }

    pub fn zoom_in(self) {
        self.zoom_by(ZOOM_STEP);
    }

    pub fn zoom_out(self) {
        self.zoom_by(1.0 / ZOOM_STEP);
    }

    pub fn fit(self) {
        batch(|| {
            self.steps.update(|steps| *steps += 1);
            self.zoom.set(None);
        });
    }

    pub fn zoom_by(self, factor: f32) {
        batch(|| {
            if factor.max(1.0 / factor) >= SMALLEST_STEP {
                self.steps.update(|steps| *steps += 1);
            }
            let smallest = REAL_SCALE * SMALLEST_PERCENT / 100.0;
            let biggest = REAL_SCALE * BIGGEST_PERCENT / 100.0;
            let scale = untracked(|| self.scale()) * factor;
            self.zoom.set(Some(scale.max(smallest).min(biggest)));
        });
    }
}

impl Default for ViewScale {
    fn default() -> Self {
        Self::new()
    }
}
