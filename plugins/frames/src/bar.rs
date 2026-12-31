//! Norbanner's bar: where it says the user's picture and the logo are, and
//! telling it which of them have a frame.

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, RECT, WPARAM},
        System::DataExchange::COPYDATASTRUCT,
        UI::WindowsAndMessaging::{
            FindWindowExW, FindWindowW, GetPropW, GetWindowRect, SMTO_ABORTIFHUNG,
            SendMessageTimeoutW, WM_COPYDATA,
        },
    },
    core::{PCWSTR, w},
};

const SCREEN: PCWSTR = w!("NorbannerShellSurface");
const CONTROL: PCWSTR = w!("NorbannerShellControl");
/// Marks a command, as its `dwData`.
const COMMAND: usize = 0x4D55_454C;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    Avatar,
    Logo,
}

pub const SPOTS: [Spot; 2] = [Spot::Avatar, Spot::Logo];

/// A round picture on the desktop, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub center: (f32, f32),
    pub side: f32,
    /// How much of it shows, 0–1.
    pub solid: f32,
}

/// What Norbanner says, in a number: twice its middle's x and y and four
/// times its side (16 bits each), and how solid it is (0–100).
fn unpack(told: u64, corner: (i32, i32)) -> Option<Place> {
    let short = |n: u32| (told >> n & 0xffff) as f32;
    let (side, solid) = (short(32) / 4.0, (told >> 48 & 0xff) as f32 / 100.0);
    (side >= 4.0 && solid > 0.0).then(|| Place {
        center: (
            corner.0 as f32 + short(0) / 2.0,
            corner.1 as f32 + short(16) / 2.0,
        ),
        side,
        solid: solid.min(1.0),
    })
}

/// The bar's window on each screen.
pub fn screens() -> Vec<HWND> {
    let mut all = Vec::new();
    let mut last = None;
    // SAFETY: Plain search; the one before is only where to go on from.
    while let Ok(found) = unsafe { FindWindowExW(None, last, SCREEN, None) } {
        // One that closed meanwhile would begin again from the first.
        if found.is_invalid() || all.contains(&found) || all.len() > 32 {
            break;
        }
        all.push(found);
        last = Some(found);
    }
    all
}

/// Where this is in that screen's bar, if it shows.
pub fn place(screen: HWND, spot: Spot) -> Option<Place> {
    let name = match spot {
        Spot::Avatar => w!("NorbannerAvatar"),
        Spot::Logo => w!("NorbannerLogo"),
    };
    // SAFETY: Reads a number kept in the window, and where the window is.
    unsafe {
        let told = GetPropW(screen, name).0 as usize as u64;
        if told == 0 {
            return None;
        }
        let mut rect = RECT::default();
        GetWindowRect(screen, &mut rect).ok()?;
        unpack(told, (rect.left, rect.top))
    }
}

/// The window that takes commands, while Norbanner is open.
pub fn control() -> Option<HWND> {
    // SAFETY: Plain search.
    unsafe { FindWindowW(CONTROL, None) }.ok()
}

/// Tells the bar what is framed, so that it draws it round and without its
/// own ring, while the window `by` is there. False when it does not know of
/// frames: an older Norbanner.
pub fn tell(control: HWND, by: HWND, framed: &[Spot]) -> bool {
    let mut words = format!("frames {}", by.0 as isize);
    for spot in framed {
        words += match spot {
            Spot::Avatar => " avatar",
            Spot::Logo => " logo",
        };
    }
    let data = COPYDATASTRUCT {
        dwData: COMMAND,
        cbData: words.len() as u32,
        lpData: words.as_ptr() as *mut _,
    };
    let mut answer = 0;
    // SAFETY: The data outlives the call, which waits for the answer.
    unsafe {
        SendMessageTimeoutW(
            control,
            WM_COPYDATA,
            WPARAM(by.0 as usize),
            LPARAM(&raw const data as isize),
            SMTO_ABORTIFHUNG,
            1000,
            Some(&mut answer),
        );
    }
    answer != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_norbanner_says_is_understood() {
        let told = 56 | 2037 << 16 | 144 << 32 | 50 << 48;
        let place = unpack(told, (-1920, 100));
        assert_eq!(
            place,
            Some(Place {
                center: (-1892.0, 1118.5),
                side: 36.0,
                solid: 0.5
            })
        );
        assert_eq!(unpack(0, (0, 0)), None);
        assert_eq!(unpack(56 | 2037 << 16 | 144 << 32, (0, 0)), None);
    }
}
