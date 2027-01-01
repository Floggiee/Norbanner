//! A frame on the screen: a small window over the bar, which the mouse goes
//! through, right above the one it is drawn around.

use anyhow::Result;
use windows::{
    Win32::{
        Foundation::{COLORREF, HWND},
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, GW_HWNDPREV, GetWindow, HWND_TOPMOST, LWA_ALPHA,
            SW_HIDE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW,
            SetLayeredWindowAttributes, SetWindowPos, ShowWindow, WINDOW_EX_STYLE, WS_EX_LAYERED,
            WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
            WS_EX_TRANSPARENT, WS_POPUP,
        },
    },
    core::{PCWSTR, w},
};

use crate::{
    bar::Place,
    gpu::{Gpu, Layer, Scene},
    living::Pose,
    painter::{Painter, Ring, What},
};

pub const CLASS: PCWSTR = w!("NorbannerFramesMark");

const STYLE: WINDOW_EX_STYLE = WINDOW_EX_STYLE(
    WS_EX_NOREDIRECTIONBITMAP.0
        | WS_EX_LAYERED.0
        | WS_EX_TRANSPARENT.0
        | WS_EX_TOPMOST.0
        | WS_EX_TOOLWINDOW.0
        | WS_EX_NOACTIVATE.0,
);

pub struct Mark {
    /// The bar's window it goes over.
    pub screen: HWND,
    pub hwnd: HWND,
    scene: Scene,
    layer: Layer,
    /// Its window's corner and side, while it shows.
    shown: Option<(i32, i32, i32)>,
    /// What was drawn last: a still one is not drawn again.
    drawn: Option<(What, Place, f32)>,
}

impl Mark {
    pub fn new(gpu: &Gpu, screen: HWND) -> Result<Self> {
        // SAFETY: A popup of our own class, destroyed with the mark.
        let hwnd = unsafe {
            CreateWindowExW(
                STYLE,
                CLASS,
                w!("Norbanner frame"),
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                Some(GetModuleHandleW(None)?.into()),
                None,
            )?
        };
        // SAFETY: Our own window.
        unsafe { SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA)? };
        let scene = Scene::new(gpu, hwnd)?;
        let mut layer = scene.layer()?;
        layer.place((0, 0), 1.0)?;
        Ok(Self {
            screen,
            hwnd,
            scene,
            layer,
            shown: None,
            drawn: None,
        })
    }

    pub fn shows(&self) -> bool {
        self.shown.is_some()
    }

    pub fn hide(&mut self) {
        self.drawn = None;
        if self.shown.take().is_some() {
            // SAFETY: Our own window.
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
            let _ = self.layer.clear();
        }
    }

    /// Draws it there. False when it is already as it has to be.
    pub fn draw(
        &mut self,
        gpu: &Gpu,
        painter: &mut Painter,
        (what, pose): (&What, Option<Pose>),
        place: Place,
        time: f32,
    ) -> Result<bool> {
        let moment = pose.map_or_else(|| what.moment(time), |pose| pose.time);
        let now = Some((what.clone(), place, moment));
        if self.drawn == now {
            return Ok(false);
        }
        self.drawn = now;
        let side = place.side * what.room();
        let (left, top) = (place.center.0 - side / 2.0, place.center.1 - side / 2.0);
        let (x, y) = (left.floor() as i32, top.floor() as i32);
        let whole = side.ceil() as i32 + 1;
        let ring = Ring {
            what: what.clone(),
            corner: (left - x as f32, top - y as f32),
            side,
            solid: place.solid,
            pose,
        };
        self.layer
            .draw(&self.scene, (whole as u32, whole as u32), |canvas| {
                painter.draw(gpu, canvas, &[ring], time)
            })?;
        if self.shown != Some((x, y, whole)) {
            // SAFETY: Our own window.
            unsafe {
                let flags = SWP_NOACTIVATE | SWP_SHOWWINDOW;
                SetWindowPos(self.hwnd, Some(HWND_TOPMOST), x, y, whole, whole, flags)?;
            }
            self.shown = Some((x, y, whole));
            self.rise(&[]);
        }
        Ok(true)
    }

    /// Right above the bar, under whatever covers it. `ours` may be between.
    pub fn rise(&self, ours: &[HWND]) {
        if self.shown.is_none() {
            return;
        }
        // SAFETY: Looks at the windows' order, and moves only our own.
        unsafe {
            let before = |hwnd| GetWindow(hwnd, GW_HWNDPREV).ok();
            let mut above = before(self.screen);
            while let Some(other) = above {
                if other == self.hwnd {
                    return;
                }
                if !ours.contains(&other) {
                    break;
                }
                above = before(other);
            }
            let flags = SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE;
            let after = before(self.screen).unwrap_or(HWND_TOPMOST);
            let _ = SetWindowPos(self.hwnd, Some(after), 0, 0, 0, 0, flags);
        }
    }
}

impl Drop for Mark {
    fn drop(&mut self) {
        // SAFETY: Our own window, on its thread.
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}
