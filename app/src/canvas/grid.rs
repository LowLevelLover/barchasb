//! The vector grid drawn on the label under all objects. Never printed.

use nsh_core::element::{Painter, pixel_ratio};
use nsh_core::prelude::*;

use super::{CORNER_MM, Canvas};
use crate::view::snap_to_pixel;

/// Skip drawing when lines would sit closer than this many screen points.
const MIN_SPACING_POINTS: f32 = 3.0;
const GRID_COLOR: u32 = 0x0000_0024;

pub(super) fn grid(canvas: Canvas) -> impl IntoElement {
    when(
        move || canvas.state.grid.on.get(),
        move || {
            view()
                .absolute()
                .inset_0()
                .overflow_hidden()
                .rounded(move || px(CORNER_MM * canvas.layout.get().scale))
                .pointer_events(PointerEvents::None)
                .test_id("grid")
                .child(nsh_core::prelude::canvas(move || draw_grid(canvas)).size_full())
        },
    )
}

fn draw_grid(canvas: Canvas) -> Painter {
    let layout = canvas.layout.get();
    let unit = canvas.state.unit.get();
    let Some(step_mm) = canvas.state.grid.step_mm(unit) else {
        return Painter::new();
    };
    if step_mm * layout.scale < MIN_SPACING_POINTS {
        return Painter::new();
    }
    let (width_mm, height_mm) = canvas
        .state
        .editor
        .label
        .with(|label| (label.width_mm, label.height_mm));
    let line = 1.0 / pixel_ratio();
    let half = line / 2.0;

    let mut painter = Painter::new().begin_path();
    let mut k = 1u32;
    while (k as f32) * step_mm < width_mm - 1e-4 {
        let x = snap_to_pixel((k as f32) * step_mm * layout.scale) + half;
        painter = painter.move_to(x, 0.0).line_to(x, layout.label_height);
        k += 1;
    }
    let mut k = 1u32;
    while (k as f32) * step_mm < height_mm - 1e-4 {
        let y = snap_to_pixel((k as f32) * step_mm * layout.scale) + half;
        painter = painter.move_to(0.0, y).line_to(layout.label_width, y);
        k += 1;
    }
    painter
        .stroke_color(rgba(GRID_COLOR))
        .line_width(line)
        .stroke()
}
