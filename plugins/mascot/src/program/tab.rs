//! Where she hides, a tab grows out of the bar with her little face in it:
//! the bar's own colour, as if it had been made with it.

use anyhow::Result;
use norbanner_mascot::{
    Cast,
    roam::{Area, Nook, Side},
};
use windows::Win32::Graphics::Direct2D::{
    Common::{D2D1_BEZIER_SEGMENT, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_END_CLOSED},
    ID2D1PathGeometry,
};
use windows_numerics::Vector2;

use super::{
    gpu::{Canvas, Gpu},
    paper::Paper,
    puppet::Place,
    theme::{Ink, faded},
};

/// In logical pixels: along the bar, and out of it.
const LONG: f32 = 92.0;
const OUT: f32 = 58.0;
/// How much further out with the pointer on it.
const LEANS: f32 = 8.0;
/// Room for hair that goes out of it.
const HAIR: f32 = 12.0;
/// Its foot on the bar, and its corner.
const FOOT: f32 = 14.0;
const CORNER: f32 = 20.0;
/// How tall her head is in it.
const HEAD: f32 = 44.0;
/// Seconds it takes to grow.
const GROWS: f32 = 0.28;

/// A tab at an edge of a screen.
#[derive(Clone, Debug)]
pub struct Tab {
    side: Side,
    /// Its middle on that edge, on the desktop.
    at: [f64; 2],
    scale: f32,
    /// How far out it is (0–1), and how much it leans to the pointer.
    grown: f32,
    leans: f32,
    /// Seconds since it came.
    age: f32,
}

impl Tab {
    /// For who hides at `nook`, her feet at `feet`.
    pub fn new(nook: Nook, feet: [f64; 2], unit: f64, scale: f64) -> Self {
        let Area {
            left,
            top,
            right,
            bottom,
        } = nook.area;
        // Whole, and away from the corners.
        let half = f64::from(LONG) / 2.0 * scale + 16.0 * scale;
        let keep = |v: f64, from: f64, to: f64| v.clamp(from + half, (to - half).max(from + half));
        let head = keep(feet[1] - 430.0 * unit, top, bottom);
        let at = match nook.side {
            Side::Left => [left, head],
            Side::Right => [right, head],
            Side::Top => [keep(feet[0], left, right), top],
            Side::Bottom => [keep(feet[0], left, right), bottom],
        };
        Self {
            side: nook.side,
            at: at.map(f64::round),
            scale: scale as f32,
            grown: 0.0,
            leans: 0.0,
            age: 0.0,
        }
    }

    /// The bar or the screen changed: where it goes now.
    pub fn follow(&mut self, now: &Self) {
        (self.side, self.at, self.scale) = (now.side, now.at, now.scale);
    }

    /// Whether it is back in the bar.
    pub fn gone(&self) -> bool {
        self.grown <= 0.0
    }

    fn upright(&self) -> bool {
        matches!(self.side, Side::Left | Side::Right)
    }

    /// Its layer's size, in pixels.
    pub fn size(&self) -> (u32, u32) {
        let side = |v: f32| (v * self.scale).ceil() as u32;
        let (long, out) = (side(LONG), side(OUT + LEANS + HAIR));
        if self.upright() {
            (out, long)
        } else {
            (long, out)
        }
    }

    /// Its layer's corner on the desktop.
    pub fn corner(&self) -> [f64; 2] {
        let (w, h) = self.size();
        let (w, h) = (f64::from(w), f64::from(h));
        let [x, y] = self.at;
        match self.side {
            Side::Left => [x, y - (h / 2.0).round()],
            Side::Right => [x - w, y - (h / 2.0).round()],
            Side::Top => [x - (w / 2.0).round(), y],
            Side::Bottom => [x - (w / 2.0).round(), y - h],
        }
    }

    /// All of it on the desktop: left, top, right, bottom.
    pub fn bounds(&self) -> [f64; 4] {
        let ([x, y], (w, h)) = (self.corner(), self.size());
        [x, y, x + f64::from(w), y + f64::from(h)]
    }

    pub fn holds(&self, [x, y]: [f64; 2]) -> bool {
        let [left, top, right, bottom] = self.bounds();
        self.grown > 0.5 && x >= left && x < right && y >= top && y < bottom
    }

    /// Where her face's middle is, on the desktop.
    pub fn face(&self) -> [f64; 2] {
        let ([x, y], (w, h)) = (self.corner(), self.size());
        [x + f64::from(w) / 2.0, y + f64::from(h) / 2.0]
    }

    /// Whether what is said comes from above it; below, at the top.
    pub fn speaks_up(&self) -> bool {
        self.side != Side::Top
    }

    /// `dt` seconds go by; `true` while it changes. Without anybody in it
    /// (`stays`), it goes back.
    pub fn pass(&mut self, dt: f32, stays: bool, near: bool, still: bool) -> bool {
        let before = (self.grown, self.leans);
        self.age += dt;
        if still {
            (self.grown, self.leans) = (if stays { 1.0 } else { 0.0 }, 0.0);
        } else {
            let step = dt / GROWS * if stays { 1.0 } else { -1.0 };
            self.grown = (self.grown + step).clamp(0.0, 1.0);
            let to = if near { 1.0 } else { 0.0 };
            self.leans += (to - self.leans) * (1.0 - (-dt * 14.0).exp());
            if (to - self.leans).abs() < 0.01 {
                self.leans = to;
            }
        }
        before != (self.grown, self.leans) || self.ducks() > 0.0
    }

    /// Now and then she ducks behind the bar and looks out again (0–1).
    fn ducks(&self) -> f32 {
        const EVERY: f32 = 7.5;
        const LONG: f32 = 1.1;
        let t = self.age % EVERY - (EVERY - LONG);
        if t <= 0.0 || self.leans > 0.5 {
            return 0.0;
        }
        let t = t / LONG;
        // Down fast, a moment there, and up slowly.
        (t / 0.2).min((1.0 - t) / 0.35).clamp(0.0, 1.0)
    }

    /// How far out it is now, in logical pixels, a little more on its way.
    fn out(&self) -> f32 {
        let t = self.grown - 1.0;
        let grown = 1.0 + 2.2 * t * t * t + 1.2 * t * t;
        OUT * grown + LEANS * self.leans
    }

    /// From along the bar and out of it to the layer, in logical pixels.
    fn place(&self, along: f32, out: f32) -> Vector2 {
        let (w, h) = self.size();
        let (w, h) = (w as f32 / self.scale, h as f32 / self.scale);
        let (x, y) = match self.side {
            Side::Left => (out, along),
            Side::Right => (w - out, along),
            Side::Top => (along, out),
            Side::Bottom => (along, h - out),
        };
        Vector2 { X: x, Y: y }
    }

    /// The tab itself; her face goes over it.
    pub fn draw(&self, gpu: &Gpu, canvas: &Canvas, bar: Ink, ink: Ink) -> Result<()> {
        Paper::draw(gpu, canvas, self.scale, |paper| {
            let shape = self.shape(gpu)?;
            let (fill, light) = (paper.brush(bar)?, paper.brush(faded(ink, 0.05))?);
            // SAFETY: Between BeginDraw and EndDraw, with this device's own.
            unsafe {
                gpu.dc.FillGeometry(&shape, &fill, None);
                gpu.dc.FillGeometry(&shape, &light, None);
            }
            Ok(())
        })
    }

    /// Where her head's middle, (330, 260) of her own units, goes in the
    /// layer's texture.
    pub fn head(&self, canvas: &Canvas, cast: Cast) -> Place {
        let sunk = self.ducks() * (OUT + 6.0);
        let middle = self.place(LONG / 2.0, self.out() - OUT / 2.0 - 1.0 - sunk);
        let unit = HEAD / 330.0 * self.scale * cast.close() as f32;
        Place {
            scale: unit,
            offset: (
                canvas.at.x as f32 + middle.X * self.scale - 330.0 * unit,
                canvas.at.y as f32 + middle.Y * self.scale
                    - (if cast.dressed() { 262.0 } else { 232.0 }) * unit,
            ),
            hard: true,
        }
    }

    fn shape(&self, gpu: &Gpu) -> Result<ID2D1PathGeometry> {
        let out = self.out().max(1.0);
        let foot = FOOT.min(out / 2.0);
        let corner = CORNER.min(out - foot);
        // A circle's quarter, as a curve.
        const ROUND: f32 = 0.552;
        let at = |along: f32, out: f32| self.place(along, out);
        // SAFETY: The sink is closed before the geometry is used.
        unsafe {
            let shape = gpu.factory.CreatePathGeometry()?;
            let sink = shape.Open()?;
            let bend = |a: Vector2, b: Vector2, c: Vector2| {
                sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                    point1: a,
                    point2: b,
                    point3: c,
                });
            };
            sink.BeginFigure(at(0.0, 0.0), D2D1_FIGURE_BEGIN_FILLED);
            bend(
                at(foot * ROUND, 0.0),
                at(foot, foot * (1.0 - ROUND)),
                at(foot, foot),
            );
            sink.AddLine(at(foot, out - corner));
            bend(
                at(foot, out - corner * (1.0 - ROUND)),
                at(foot + corner * (1.0 - ROUND), out),
                at(foot + corner, out),
            );
            let far = LONG - foot;
            sink.AddLine(at(far - corner, out));
            bend(
                at(far - corner * (1.0 - ROUND), out),
                at(far, out - corner * (1.0 - ROUND)),
                at(far, out - corner),
            );
            sink.AddLine(at(far, foot));
            bend(
                at(far, foot * (1.0 - ROUND)),
                at(LONG - foot * ROUND, 0.0),
                at(LONG, 0.0),
            );
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            sink.Close()?;
            Ok(shape.into())
        }
    }
}

#[cfg(test)]
mod tests {
    use norbanner_mascot::Mascot;
    use windows::Win32::Foundation::POINT;

    use super::{
        super::{puppet::Pipeline, settings::Settings, tests, theme::Theme},
        *,
    };

    const AREA: Area = Area {
        left: 59.0,
        top: 10.0,
        right: 1910.0,
        bottom: 1070.0,
    };

    fn tab(side: Side, feet: [f64; 2]) -> Tab {
        let (area, deep) = (AREA, 59.0);
        let mut tab = Tab::new(Nook { area, side, deep }, feet, 0.4, 1.5);
        for _ in 0..60 {
            tab.pass(1.0 / 60.0, true, false, false);
        }
        tab
    }

    #[test]
    fn it_is_whole_on_the_screen_and_touches_the_bar() {
        for side in [Side::Left, Side::Right, Side::Top, Side::Bottom] {
            for feet in [[60.0, 200.0], [900.0, 700.0], [1900.0, 1070.0]] {
                let [left, top, right, bottom] = tab(side, feet).bounds();
                assert!(left >= 59.0 && top >= 10.0 && right <= 1910.0 && bottom <= 1070.0);
                let touches = match side {
                    Side::Left => left == 59.0,
                    Side::Right => right == 1910.0,
                    Side::Top => top == 10.0,
                    Side::Bottom => bottom == 1070.0,
                };
                assert!(touches, "{side:?}: {left} {top} {right} {bottom}");
            }
        }
    }

    /// Everybody's face in it, at every edge: `MASCOT_PICTURES=<folder>`
    /// keeps them.
    #[test]
    fn her_face_looks_out_of_it() -> Result<()> {
        let gpu = Gpu::new()?;
        let pipeline = Pipeline::new(&gpu.d3d, &gpu.factory, &gpu.dc)?;
        let theme = Theme::load();
        for (n, cast) in Cast::CHOICES.into_iter().enumerate() {
            let settings = Settings::of(cast);
            let mut her = Mascot::new(5);
            her.cast = cast;
            for side in [Side::Left, Side::Right, Side::Top, Side::Bottom] {
                let tab = tab(side, [900.0, 700.0]);
                let size = tab.size();
                let whole = (size.0 + 40, size.1 + 30);
                let texture = tests::texture(&gpu, whole, false)?;
                let canvas = Canvas {
                    texture: &texture,
                    at: POINT {
                        x: tests::AT.0,
                        y: tests::AT.1,
                    },
                    size,
                };
                tab.draw(&gpu, &canvas, theme.bar, theme.ink)?;
                let bare = tests::pixels(&gpu, &texture, whole)?;
                pipeline.dye(settings.dyes());
                let face = her.bust(settings.outfit(), settings.accessory());
                pipeline.over(&gpu, &canvas, &face, tab.head(&canvas, cast))?;
                let all = tests::pixels(&gpu, &texture, whole)?;
                tests::save(&format!("tab-{n}-{side:?}"), whole, &all)?;
                let changed = all.iter().zip(&bare).filter(|(a, b)| a != b).count();
                assert!(changed > 1500, "{cast:?} {side:?}: {changed}");
                let r = canvas.rect();
                for (i, pixel) in all.iter().enumerate() {
                    let (x, y) = ((i % whole.0 as usize) as i32, (i / whole.0 as usize) as i32);
                    let inside = (r.left..r.right).contains(&x) && (r.top..r.bottom).contains(&y);
                    assert!(inside || pixel[3] == 0, "{side:?} at {x}, {y}");
                }
            }
        }
        Ok(())
    }
}
