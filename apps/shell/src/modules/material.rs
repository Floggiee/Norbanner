//! Material ornaments share Stellaria's polar shapes and point order so that
//! interrupted morphs can continue from the outline currently on screen.
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    f32::consts::TAU,
    sync::LazyLock,
    time::Instant,
};

use crate::ui::Ui;
use norbanner_core::{
    anim::{Anim, Curve},
    geom::Rect,
};
use norbanner_theme::Color;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Slot {
    SearchArt,
    Today,
    Uptime,
    Meter(usize),
    Session(usize),
    Launcher,
    Mixer,
    Folder(usize),
    Tray(usize),
    Notification,
    Media,
    Clock,
    Profile,
    Wifi,
    Bluetooth,
    Badge,
    Desktop(usize),
    Status(usize),
    Ornament,
    Widget(usize, usize),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Sunny,
    Cookie4,
    Cookie9,
    Burst,
    Gem,
    Shell,
    Flower,
}

const N: usize = 240;
type Outline = [(f32, f32); N];
static SHAPES: LazyLock<[Outline; 7]> = LazyLock::new(|| {
    [
        (8., 0.075),
        (4., 0.12),
        (9., 0.07),
        (10., 0.11),
        (6., 0.05),
        (2., 0.08),
        (5., 0.16),
    ]
    .map(|(lobes, amplitude)| {
        std::array::from_fn(|i| {
            let a = TAU * i as f32 / N as f32;
            let radius = (1.0 + amplitude * (lobes * a).sin()) / (1.0 + amplitude);
            (radius * a.cos(), radius * a.sin())
        })
    })
});

impl Shape {
    pub fn usage(value: Option<f32>) -> Self {
        match value {
            Some(v) if v >= 0.8 => Self::Burst,
            Some(v) if v >= 0.4 => Self::Sunny,
            _ => Self::Cookie4,
        }
    }
}

struct Morph {
    from: Box<Outline>,
    to: Shape,
    progress: Anim,
}

impl Morph {
    fn point(&self, i: usize, progress: f32) -> (f32, f32) {
        let (x, y) = self.from[i];
        let (u, v) = SHAPES[self.to as usize][i];
        (x + (u - x) * progress, y + (v - y) * progress)
    }
    fn target(&mut self, shape: Shape, scale: f32, now: Instant) {
        if scale == 0.0 {
            self.to = shape;
            self.progress.snap(1.0);
        } else if shape != self.to {
            let p = self.progress.value(now);
            for i in 0..N {
                self.from[i] = self.point(i, p);
            }
            self.to = shape;
            self.progress.snap(0.0);
            self.progress
                .set(1.0, Curve::ExpressiveDefaultSpatial, scale, now);
        }
    }
}

struct State {
    seen: bool,
    start: Instant,
    value: Anim,
    morph: Option<Morph>,
}

/// One per monitor. Remove slots that weren't painted so closed drawers
/// neither request frames nor inherit a previous opening's entrance.
#[derive(Default)]
pub struct Motion {
    slots: RefCell<HashMap<Slot, State>>,
    moving: Cell<bool>,
}

impl Motion {
    pub fn begin(&mut self) {
        self.moving.set(false);
        for state in self.slots.get_mut().values_mut() {
            state.seen = false;
        }
    }
    pub fn finish(&mut self) {
        self.slots.get_mut().retain(|_, state| state.seen);
    }
    pub fn moving(&self) -> bool {
        self.moving.get()
    }
    fn update<R>(
        &self,
        slot: Slot,
        now: Instant,
        initial: f32,
        f: impl FnOnce(&mut State) -> R,
    ) -> R {
        let mut slots = self.slots.borrow_mut();
        let state = slots.entry(slot).or_insert_with(|| State {
            seen: true,
            start: now,
            value: Anim::new(initial),
            morph: None,
        });
        state.seen = true;
        let result = f(state);
        if state.value.animating(now)
            || state
                .morph
                .as_ref()
                .is_some_and(|m| m.progress.animating(now))
        {
            self.moving.set(true);
        }
        result
    }
}

impl Ui<'_, '_> {
    pub fn drawer_tile(&mut self, slot: Slot, tile: Rect, hovered: bool) {
        let amount = self.material_value(slot, hovered, Curve::ExpressiveFastSpatial);
        let radius = tile.w * (0.45 - 0.13 * amount);
        let fill = self
            .layer
            .mix(self.pal.secondary_container, amount.clamp(0.0, 1.0));
        self.p.rect(tile, radius, fill);
        self.state_layer(tile, radius, self.pal.on_secondary_container);
    }

    pub fn material_value(&self, slot: Slot, on: bool, curve: Curve) -> f32 {
        let target = if on { 1.0 } else { 0.0 };
        let scale = self.config.appearance.anim();
        self.motion.update(
            slot,
            self.now,
            if matches!(slot, Slot::Wifi | Slot::Bluetooth) {
                target
            } else {
                0.0
            },
            |state| {
                if scale == 0.0 {
                    state.value.snap(target);
                } else {
                    state.value.set(target, curve, scale, self.now);
                }
                state.value.value(self.now)
            },
        )
    }

    /// Draw a rotating mark, leaving the glyph and interaction region fixed.
    pub fn mark(&mut self, slot: Slot, shape: Shape, rect: Rect, color: Color, period: f32) {
        let scale = self.config.appearance.anim();
        let spin = scale > 0.0
            && period > 0.0
            && self.config.appearance.performance() != norbanner_config::Performance::Max;
        let entrance = matches!(slot, Slot::Notification | Slot::Launcher | Slot::Profile);
        let points: Outline = self.motion.update(slot, self.now, 0.0, |state| {
            let morph = state.morph.get_or_insert_with(|| Morph {
                from: Box::new(SHAPES[shape as usize]),
                to: shape,
                progress: Anim::new(1.0),
            });
            morph.target(shape, scale, self.now);
            let p = morph.progress.value(self.now);
            let elapsed = if scale > 0.0 {
                self.now
                    .saturating_duration_since(state.start)
                    .as_secs_f32()
                    / scale
            } else {
                1.0
            };
            let mut size = rect.w.min(rect.h) * 0.5;
            let mut angle = 0.0;
            if entrance || matches!(slot, Slot::Session(_)) {
                let t = if entrance {
                    if elapsed < 0.7 {
                        self.motion.moving.set(true);
                    }
                    Curve::ExpressiveDefaultSpatial.ease(elapsed / 0.7)
                } else {
                    state.value.value(self.now)
                };
                size *= 0.3 + 0.7 * t;
                angle = (t - 1.0) * TAU / 3.0;
            }
            if spin {
                self.motion.moving.set(true);
                angle += (elapsed - if entrance { 0.7 } else { 0.0 }).max(0.0) * TAU / period;
            }
            let (sin, cos) = angle.sin_cos();
            let (cx, cy) = rect.center();
            std::array::from_fn(|i| {
                let (x, y) = morph.point(i, p);
                (
                    cx + size * (x * cos - y * sin),
                    cy + size * (x * sin + y * cos),
                )
            })
        });
        self.p.solid_shape(&points, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shapes_follow_usage_thresholds() {
        assert!(Shape::usage(None) == Shape::Cookie4);
        assert!(Shape::usage(Some(0.399)) == Shape::Cookie4);
        assert!(Shape::usage(Some(0.4)) == Shape::Sunny);
        assert!(Shape::usage(Some(0.8)) == Shape::Burst);
        for outline in SHAPES.iter() {
            assert!(outline.iter().all(|(x, y)| x.hypot(*y) <= 1.00001));
        }
    }
    #[test]
    fn morph_retargets_from_current_outline_and_snaps_when_disabled() {
        let start = Instant::now();
        let mut morph = Morph {
            from: Box::new(SHAPES[0]),
            to: Shape::Sunny,
            progress: Anim::new(1.0),
        };
        morph.target(Shape::Flower, 1.0, start);
        let mid = start + std::time::Duration::from_millis(125);
        let before: Outline = std::array::from_fn(|i| morph.point(i, morph.progress.value(mid)));
        morph.target(Shape::Gem, 1.0, mid);
        for (i, p) in before.into_iter().enumerate() {
            assert_eq!(p, morph.point(i, morph.progress.value(mid)));
        }
        morph.target(Shape::Shell, 0.0, mid);
        assert_eq!(morph.progress.value(mid), 1.0);
        assert!(!morph.progress.animating(mid));
    }

    #[test]
    fn closed_drawers_release_animation_state() {
        let mut motion = Motion::default();
        let now = Instant::now();
        motion.begin();
        motion.update(Slot::Launcher, now, 0.0, |s| {
            s.value.set(1.0, Curve::Standard, 1.0, now)
        });
        motion.finish();
        assert!(motion.moving());
        motion.begin();
        motion.finish();
        assert!(!motion.moving());
        assert!(motion.slots.borrow().is_empty());
    }
}
