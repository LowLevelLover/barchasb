//! The grid shown on the label and snapped to while moving or resizing.

use nsh_core::prelude::*;
use serde::{Deserialize, Serialize};

use crate::remembered;
use crate::unit::{MM_PER_INCH, Unit};

pub const STEPS_MM: [u32; 4] = [1, 2, 5, 10];
pub const STEPS_IN: [(u32, u32); 4] = [(1, 16), (1, 8), (1, 4), (1, 2)];
pub const DEFAULT_STEP: usize = 2; // 5 mm / 1/4 in
const KEY: &str = "grid";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedGrid {
    pub on: bool,
    pub step: usize,
}

impl Default for SavedGrid {
    fn default() -> Self {
        Self {
            on: false,
            step: DEFAULT_STEP,
        }
    }
}

/// Distance between two grid lines in millimetres for the chosen step slot and unit.
pub fn step_mm_for(step: usize, unit: Unit) -> f32 {
    let index = step.min(STEPS_MM.len() - 1);
    match unit {
        Unit::Mm => STEPS_MM[index] as f32,
        Unit::Inch => {
            let (top, bottom) = STEPS_IN[index];
            (f64::from(top) / f64::from(bottom) * MM_PER_INCH) as f32
        }
    }
}

#[derive(Clone, Copy)]
pub struct Grid {
    pub on: Signal<bool>,
    pub step: Signal<usize>,
}

impl Grid {
    pub fn new() -> Grid {
        let saved = load();
        Grid {
            on: signal(saved.on),
            step: signal(saved.step),
        }
    }

    pub fn toggle(self) {
        let on = !self.on.get_untracked();
        let step = self.step.get_untracked();
        self.on.set(on);
        save(SavedGrid { on, step });
    }

    pub fn set_step(self, step: usize) {
        let step = step.min(STEPS_MM.len() - 1);
        self.step.set(step);
        self.on.set(true);
        save(SavedGrid { on: true, step });
    }

    /// Reactive step in millimetres while the grid is on.
    pub fn step_mm(self, unit: Unit) -> Option<f32> {
        self.on.get().then(|| step_mm_for(self.step.get(), unit))
    }

    /// Non-reactive step in millimetres while the grid is on, for gestures.
    pub fn step_mm_untracked(self, unit: Unit) -> Option<f32> {
        self.on
            .get_untracked()
            .then(|| step_mm_for(self.step.get_untracked(), unit))
    }
}

impl Default for Grid {
    fn default() -> Self {
        Self::new()
    }
}

fn load() -> SavedGrid {
    remembered::get(KEY)
        .and_then(|saved| serde_json::from_str::<SavedGrid>(&saved).ok())
        .map(|saved| SavedGrid {
            on: saved.on,
            step: saved.step.min(STEPS_MM.len() - 1),
        })
        .unwrap_or_default()
}

fn save(grid: SavedGrid) {
    if let Ok(json) = serde_json::to_string(&grid) {
        remembered::set(KEY, &json);
    }
}
