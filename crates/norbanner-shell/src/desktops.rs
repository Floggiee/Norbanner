//! Windows virtual desktops as the bar's workspaces.
//!
//! Windows offers no documented API to list or switch desktops, but Explorer
//! keeps their ids and the current one in the registry, and the documented
//! `IVirtualDesktopManager` says which desktop a window is on. The internal
//! shell service switches directly to the chosen desktop on known builds.
//! System shortcuts cover builds where Explorer exposes a different service.

mod switcher;
pub use switcher::{DesktopSharing, move_windows, remove, rename, reorder};

use std::{
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

#[cfg(not(feature = "game-safe"))]
use windows::Win32::UI::Input::KeyboardAndMouse::{VIRTUAL_KEY, VK_LEFT, VK_RIGHT};
use windows::{
    Win32::{
        Foundation::HWND,
        System::{
            Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
            Registry::{HKEY_CURRENT_USER, RRF_RT_REG_BINARY, RRF_RT_REG_SZ, RegGetValueW},
            RemoteDesktop::ProcessIdToSessionId,
        },
        UI::{
            Input::KeyboardAndMouse::{VK_CONTROL, VK_D, VK_LWIN},
            Shell::{IVirtualDesktopManager, VirtualDesktopManager},
        },
    },
    core::{GUID, HSTRING, PCWSTR, w},
};

/// Registry key (under HKCU) whose changes mean the desktops changed.
pub const WATCH_KEY: PCWSTR =
    w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\VirtualDesktops");
const KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\VirtualDesktops";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Desktop {
    pub id: GUID,
    /// The name the user gave it, if any.
    pub name: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Desktops {
    pub list: Vec<Desktop>,
    /// Index of the current desktop in `list`.
    pub current: usize,
}

fn read_binary(key: &str, value: PCWSTR) -> Option<Vec<u8>> {
    let key = HSTRING::from(key);
    let mut size = 0u32;
    // SAFETY: First call only measures; second fills a buffer of that size.
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &key,
            value,
            RRF_RT_REG_BINARY,
            None,
            None,
            Some(&mut size),
        )
        .ok()
        .ok()?;
        let mut data = vec![0u8; size as usize];
        RegGetValueW(
            HKEY_CURRENT_USER,
            &key,
            value,
            RRF_RT_REG_BINARY,
            None,
            Some(data.as_mut_ptr().cast()),
            Some(&mut size),
        )
        .ok()
        .ok()?;
        data.truncate(size as usize);
        Some(data)
    }
}

fn read_string(key: &str, value: PCWSTR) -> Option<String> {
    let key = HSTRING::from(key);
    let mut buffer = [0u16; 260];
    let mut size = (buffer.len() * 2) as u32;
    // SAFETY: The buffer and its byte size are valid.
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &key,
            value,
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut size),
        )
        .ok()
        .ok()?;
    }
    let len = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    let text = String::from_utf16_lossy(&buffer[..len]);
    (!text.is_empty()).then_some(text)
}

fn guids(bytes: &[u8]) -> Vec<GUID> {
    bytes
        .as_chunks::<16>()
        .0
        .iter()
        .map(|raw| {
            GUID::from_values(
                u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]),
                u16::from_le_bytes([raw[4], raw[5]]),
                u16::from_le_bytes([raw[6], raw[7]]),
                [
                    raw[8], raw[9], raw[10], raw[11], raw[12], raw[13], raw[14], raw[15],
                ],
            )
        })
        .collect()
}

fn braced(id: &GUID) -> String {
    format!("{{{id:?}}}").to_uppercase()
}

/// The desktops and which one is current. With a single desktop Windows
/// may not have written the list yet; that reads as one desktop.
#[must_use]
pub fn read() -> Desktops {
    snapshot().0
}

/// Explorer can update the list and the current ID in separate writes.
/// The startup fallback to index zero must never confirm a switch.
pub fn read_confirmed() -> Option<Desktops> {
    let (desktops, confirmed) = snapshot();
    confirmed.then_some(desktops)
}

fn snapshot() -> (Desktops, bool) {
    let ids = read_binary(KEY, w!("VirtualDesktopIDs"))
        .map(|bytes| guids(&bytes))
        .unwrap_or_default();
    // Windows 11 keeps the current desktop next to the list; Windows 10 in
    // the session's own key.
    let current = read_binary(KEY, w!("CurrentVirtualDesktop")).or_else(|| {
        let mut session = 0u32;
        // SAFETY: Out-pointer is a valid u32.
        unsafe { ProcessIdToSessionId(std::process::id(), &mut session) }.ok()?;
        read_binary(
            &format!(
                "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\SessionInfo\\{session}\\VirtualDesktops"
            ),
            w!("CurrentVirtualDesktop"),
        )
    });
    let current = current
        .and_then(|bytes| guids(&bytes).first().copied())
        .filter(|id| *id != GUID::zeroed());
    from_ids(ids, current)
}

fn from_ids(ids: Vec<GUID>, current: Option<GUID>) -> (Desktops, bool) {
    if ids.is_empty() {
        let desktops = Desktops {
            list: vec![Desktop {
                id: current.unwrap_or_default(),
                name: None,
            }],
            current: 0,
        };
        return (desktops, current.is_some());
    }
    let index = current.and_then(|current| ids.iter().position(|id| *id == current));
    let list: Vec<Desktop> = ids
        .into_iter()
        .map(|id| Desktop {
            id,
            name: read_string(&format!("{KEY}\\Desktops\\{}", braced(&id)), w!("Name")),
        })
        .collect();
    (
        Desktops {
            list,
            current: index.unwrap_or(0),
        },
        index.is_some(),
    )
}

/// Explorer returns these special IDs for "show on all desktops".
/// They are not real desktops. Keep failed lookups distinct from both.
pub fn is_shared(id: GUID) -> bool {
    const APP: GUID = GUID::from_u128(0xbb64d5b7_4de3_4ab2_a87c_db7601aea7dc);
    const WINDOW: GUID = GUID::from_u128(0xc2ddea68_66f2_4cf9_8264_1bfd00fbbbac);
    id == APP || id == WINDOW
}

/// Asks which desktop windows are on. Create once per UI thread (COM must
/// be initialized there).
pub struct WindowDesktops(IVirtualDesktopManager);

impl WindowDesktops {
    #[must_use]
    pub fn new() -> Option<Self> {
        // SAFETY: Creates the documented in-process shell object.
        unsafe { CoCreateInstance(&VirtualDesktopManager, None, CLSCTX_INPROC_SERVER) }
            .ok()
            .map(Self)
    }

    /// A desktop ID, a shared ID, or None when no ID is available.
    #[must_use]
    pub fn desktop_of(&self, window: isize) -> Option<GUID> {
        // SAFETY: Read-only query for a window handle.
        unsafe { self.0.GetWindowDesktopId(HWND(window as *mut _)) }
            .ok()
            .filter(|id| *id != GUID::zeroed())
    }

    #[must_use]
    pub fn is_on_current(&self, window: isize) -> bool {
        // SAFETY: Read-only query for a window handle.
        unsafe {
            self.0
                .IsWindowOnCurrentVirtualDesktop(HWND(window as *mut _))
        }
        .map_or(true, |on| on.as_bool())
    }
}

/// Moves `steps` desktops right (positive) or left (negative).
#[cfg(not(feature = "game-safe"))]
fn shortcut_step(steps: i32) {
    let arrow = if steps > 0 { VK_RIGHT } else { VK_LEFT };
    for _ in 0..steps.unsigned_abs().min(20) {
        crate::launcher::tap(&[VK_CONTROL, VK_LWIN, arrow]);
    }
}

/// Existing desktops keep their identity across reorders. A new desktop
/// has no ID until Explorer adds it to the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Destination {
    Existing(GUID),
    Create(usize),
}

impl Destination {
    pub fn matches(self, desktops: &Desktops) -> bool {
        let Some(active) = desktops.list.get(desktops.current) else {
            return false;
        };
        match self {
            Self::Existing(id) => active.id == id,
            Self::Create(index) => desktops.current == index,
        }
    }
}

/// Switches to desktop `index`, creating desktops if needed up to it.
pub fn go_to(index: usize, animate: bool) -> Option<Destination> {
    let desktops = read();
    switch(&desktops, index, animate, None)
}

/// Moves relative to the current desktop, stopping at either end.
pub fn step(steps: i32, animate: bool) -> Option<Destination> {
    let desktops = read();
    let index = desktops
        .current
        .saturating_add_signed(steps as isize)
        .min(desktops.list.len() - 1);
    switch(&desktops, index, animate, None)
}

/// Creates a new virtual desktop without switching away when Explorer exposes
/// its internal service; falls back to the system shortcut otherwise.
pub fn create() {
    if let Some(result) = switcher::create() {
        if let Err(error) = result {
            crate::log::line(&format!("could not create virtual desktop: {error}"));
        }
        return;
    }
    crate::launcher::tap(&[VK_CONTROL, VK_LWIN, VK_D]);
}

/// Whether Explorer exposes a direct switch on this machine.
pub fn can_switch_directly() -> bool {
    switcher::available()
}

fn switch(
    desktops: &Desktops,
    index: usize,
    animate: bool,
    held_win: Option<Hop>,
) -> Option<Destination> {
    const CREATE_LIMIT: usize = 20;
    let target = match desktops.list.get(index) {
        Some(desktop) => Destination::Existing(desktop.id),
        None if index < CREATE_LIMIT => Destination::Create(index),
        None => return None,
    };
    if held_win.is_none() && index == desktops.current {
        return Some(target);
    }
    if let Some(result) = switcher::go_to(index, animate) {
        if let Err(error) = result {
            crate::log::line(&format!("could not switch virtual desktop: {error}"));
            return None;
        }
        return Some(target);
    }
    // Under `game-safe`, `SendInput` fallback is compiled out: report failure
    // instead of returning a bogus destination and poisoning `HOPPED`.
    #[cfg(feature = "game-safe")]
    {
        let _ = held_win;
        return None;
    }
    #[cfg(not(feature = "game-safe"))]
    {
        // On older builds inject only the other keys during a hop. The
        // ordinary shortcut fallback would release the held Windows key.
        if let Some(hop) = held_win {
            match hop {
                Hop::Steps(steps) => {
                    let arrow = if steps > 0 { VK_RIGHT } else { VK_LEFT };
                    for _ in 0..steps.unsigned_abs() {
                        with_win(arrow);
                    }
                }
                Hop::New => with_win(VK_D),
                Hop::Nowhere => return None,
            }
            return Some(target);
        }
        let mut count = desktops.list.len();
        while count <= index {
            // Creating a desktop also switches to it.
            crate::launcher::tap(&[VK_CONTROL, VK_LWIN, VK_D]);
            count += 1;
        }
        let current = if count == desktops.list.len() {
            desktops.current
        } else {
            count - 1
        };
        shortcut_step(index as i32 - current as i32);
        Some(target)
    }
}

/// How long Windows may take to say it is on the desktop it was sent to.
const SETTLES: Duration = Duration::from_millis(700);

/// Where the last [`hop`] went, and when.
static HOPPED: Mutex<Option<(usize, Instant)>> = Mutex::new(None);

/// Switches to desktop `index` at once, with the Windows key still held, as
/// Linux desktops do: 1, 2, 3 can follow one another without letting go. It
/// adds that desktop if it is the next one, never several.
pub fn hop(index: usize, animate: bool) -> Option<Destination> {
    let desktops = read();
    let now = Instant::now();
    // Read `HOPPED` without holding the lock across the Explorer COM RPC.
    let going = {
        let hopped = HOPPED.lock().unwrap_or_else(PoisonError::into_inner);
        hopped
            .filter(|(_, at)| now.duration_since(*at) < SETTLES)
            .map(|(to, _)| to)
    };
    let hop = hop_from(desktops.current, desktops.list.len(), going, index);
    if matches!(hop, Hop::Steps(0) | Hop::Nowhere) {
        return None;
    }
    let target = switch(&desktops, index, animate, Some(hop))?;
    *HOPPED.lock().unwrap_or_else(PoisonError::into_inner) = Some((index, Instant::now()));
    Some(target)
}

#[derive(Debug, PartialEq, Eq)]
enum Hop {
    Steps(i32),
    New,
    Nowhere,
}

/// How to reach desktop `to` from `current`, of `count`; `going` is where
/// the last hop, still under way, ends.
fn hop_from(current: usize, count: usize, going: Option<usize>, to: usize) -> Hop {
    let current = going.unwrap_or(current);
    let count = count.max(current + 1);
    if to < count {
        Hop::Steps(to as i32 - current as i32)
    } else if to == count {
        Hop::New
    } else {
        Hop::Nowhere
    }
}

/// Presses Ctrl+Win+`key`. A Windows key already held is left as it is:
/// released here, the next number would be typed in the app in front.
#[cfg(not(feature = "game-safe"))]
fn with_win(key: VIRTUAL_KEY) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_RWIN};
    // SAFETY: Reads key states.
    let held = [VK_LWIN, VK_RWIN]
        .into_iter()
        .any(|win| unsafe { GetAsyncKeyState(i32::from(win.0)) } < 0);
    if held {
        crate::launcher::tap(&[VK_CONTROL, key]);
    } else {
        crate::launcher::tap(&[VK_CONTROL, VK_LWIN, key]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hops_follow_one_another() {
        // On the first of three.
        assert_eq!(hop_from(0, 3, None, 2), Hop::Steps(2));
        assert_eq!(hop_from(0, 3, None, 0), Hop::Steps(0));
        // Windows has not caught up with the last hop, to the third.
        assert_eq!(hop_from(0, 3, Some(2), 1), Hop::Steps(-1));
        // Only the next desktop is added, also after one just added.
        assert_eq!(hop_from(0, 3, None, 3), Hop::New);
        assert_eq!(hop_from(0, 3, None, 4), Hop::Nowhere);
        assert_eq!(hop_from(0, 3, Some(3), 4), Hop::New);
    }

    #[test]
    fn reads_little_endian_guids() {
        let id = GUID::from_u128(0x0011_2233_4455_6677_8899_aabb_ccdd_eeff);
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&id.data1.to_le_bytes());
        bytes.extend_from_slice(&id.data2.to_le_bytes());
        bytes.extend_from_slice(&id.data3.to_le_bytes());
        bytes.extend_from_slice(&id.data4);
        assert_eq!(guids(&bytes), vec![id]);
    }

    #[test]
    fn incomplete_registry_writes_cannot_confirm_the_first_desktop() {
        let ids = vec![GUID::from_u128(1), GUID::from_u128(2)];
        assert!(!from_ids(ids.clone(), None).1);
        assert!(!from_ids(ids.clone(), Some(GUID::from_u128(3))).1);
        assert!(from_ids(ids, Some(GUID::from_u128(1))).1);
    }

    #[test]
    fn always_reports_a_desktop() {
        let desktops = read();
        assert!(!desktops.list.is_empty());
        assert!(desktops.current < desktops.list.len());
    }
}
