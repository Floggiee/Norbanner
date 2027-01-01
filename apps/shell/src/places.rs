//! The user's picture in the bar, for the plugins that draw around it. Where
//! it is, is a property of the screen's window, which any program reads
//! without a message or a file; and a plugin that frames it says so with a
//! command, to have it round, or square, and without the bar's own ring (see
//! `plugins/README.md`).

use norbanner_core::geom::Rect;
use windows::{
    Win32::{
        Foundation::{HANDLE, HWND},
        UI::WindowsAndMessaging::{IsWindow, RemovePropW, SetPropW},
    },
    core::{PCWSTR, w},
};

const AVATAR: PCWSTR = w!("NorbannerAvatar");

/// How much of its place in the bar a framed picture takes: the rest is for
/// the frame.
const ROUND: f32 = 0.86;

/// The circle, or the square, a framed picture is in, inside its place in the bar.
pub fn round(rect: Rect) -> Rect {
    let side = rect.w.min(rect.h) * ROUND;
    rect.centered(side, side)
}

/// Whether a plugin frames it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Frames {
    /// The plugin's window: once it is gone, so is its frame.
    by: isize,
    avatar: bool,
    square: bool,
}

impl Frames {
    /// From the words after `frames`: the plugin's window, `avatar` when it
    /// frames it, and `square` when its frame is.
    pub fn read(words: &[&str]) -> Option<Self> {
        let (by, framed) = words.split_first()?;
        let mut frames = Self {
            by: by.parse().ok()?,
            ..Self::default()
        };
        for name in framed {
            match *name {
                "avatar" => frames.avatar = true,
                "square" => frames.square = true,
                _ => return None,
            }
        }
        Some(frames)
    }

    fn there(self) -> bool {
        // SAFETY: Asks whether it is a window, whatever the number.
        unsafe { IsWindow(Some(HWND(self.by as *mut _))) }.as_bool()
    }

    pub fn avatar(self) -> bool {
        self.avatar && self.there()
    }

    /// The radius of the corners of a framed picture, this wide.
    pub fn corners(self, side: f32) -> f32 {
        if self.square { 0.0 } else { side / 2.0 }
    }
}

/// From the lowest bit: twice its middle's x and y and four times its side,
/// in pixels of the window (16 bits each), and how solid it is (0–100).
/// Nothing, 0, when it does not show.
fn pack(rect: Rect, solid: f32) -> u64 {
    let short = |v: f32| u64::from(v.round().clamp(0.0, 65535.0) as u16);
    let solid = (solid * 100.0).round().clamp(0.0, 100.0) as u64;
    let (x, y) = rect.center();
    if solid == 0 || x < 0.0 || y < 0.0 {
        return 0;
    }
    short(x * 2.0) | short(y * 2.0) << 16 | short(rect.w * 4.0) << 32 | solid << 48
}

/// What was told last, to tell only what is new.
#[derive(Default)]
pub struct Told(u64);

impl Told {
    /// Where the bar has it, in logical pixels of `scale`, and how much of
    /// it shows (0–1).
    pub fn tell(&mut self, hwnd: HWND, avatar: Option<Rect>, scale: f32, solid: f32) {
        let now = avatar.map_or(0, |r| pack(round(r).scale(scale), solid));
        if now == self.0 {
            return;
        }
        // SAFETY: A property of our own window; the value is a number.
        unsafe {
            if now == 0 {
                let _ = RemovePropW(hwnd, AVATAR);
            } else {
                let _ = SetPropW(hwnd, AVATAR, Some(HANDLE(now as usize as *mut _)));
            }
        }
        self.0 = now;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_fits_in_a_number() {
        let told = pack(Rect::new(10.0, 1000.5, 36.0, 36.0), 0.5);
        assert_eq!(told & 0xffff, 56);
        assert_eq!(told >> 16 & 0xffff, 2037);
        assert_eq!(told >> 32 & 0xffff, 144);
        assert_eq!(told >> 48, 50);
        // One that is not there says nothing.
        assert_eq!(pack(Rect::new(10.0, 10.0, 36.0, 36.0), 0.0), 0);
        assert_eq!(pack(Rect::new(-60.0, 0.0, 36.0, 36.0), 1.0), 0);
    }

    #[test]
    fn a_frame_goes_with_its_plugin() {
        let frames = Frames::read(&["0", "avatar"]).unwrap_or_default();
        assert!(frames.avatar);
        // No such window: the bar keeps its own ring.
        assert!(!frames.avatar());
        assert_eq!(frames.corners(30.0), 15.0);
        let square = Frames::read(&["0", "avatar", "square"]).unwrap_or_default();
        assert!(square.avatar && square.corners(30.0) == 0.0);
        assert_eq!(Frames::read(&["12"]).map(|f| f.avatar), Some(false));
        assert_eq!(Frames::read(&["12", "logo"]), None);
        assert_eq!(Frames::read(&["me", "avatar"]), None);
        assert_eq!(Frames::read(&[]), None);
    }
}
