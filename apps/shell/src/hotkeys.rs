//! Global shortcuts.
//!
//! Tapping the Windows key on its own toggles the launcher, as tapping
//! Super does on Caelestia. A low-level keyboard hook sees the key go down
//! and up with nothing in between; it then holds the release back and sends
//! an unassigned key and only then the release, so Explorer sees "Windows +
//! something" and does not open Start. Sent after the real release, the
//! unassigned key came too late in some apps: Start showed for a moment.
//! Every other Windows shortcut keeps working.
//!
//! Ctrl+Esc is Windows' other way to open Start, for keyboards without that
//! key: while Start is off it opens the launcher too, and never reaches
//! Windows.
//!
//! Other shortcuts (`alt+space`, `ctrl+alt+end` …) use `RegisterHotKey`.
//!
//! Windows' own taskbar stays hidden while Norbanner runs, but it can still
//! end up with the keyboard focus (after a click on the desktop, Win+D, or
//! when the window in front closes), with its Start button selected: Enter
//! or Space then "pressed" that button and opened Start. Those two keys are
//! kept from the hidden taskbar.
//!
//! Win+1 … Win+9 open the bar's apps, as Windows' taskbar would if it
//! showed; Ctrl+Win+digit goes to a workspace. The settings can swap them.
//!
//! Win+Space goes to the shell while it shows the keyboard language, for its
//! own switcher to answer instead of Windows'.
//!
//! While Norbanner's sliders are on, the volume keys go to the shell, not
//! to Windows: Windows would show its own indicator for a frame or two
//! before the shell could hide it.

use std::{
    env,
    sync::{
        OnceLock, RwLock,
        atomic::{AtomicBool, AtomicU8, AtomicU16, AtomicU64, Ordering},
    },
    thread,
    time::Duration,
};

use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow},
    System::SystemInformation::GetTickCount64,
    UI::{
        Input::KeyboardAndMouse::{
            GetAsyncKeyState, HOT_KEY_MODIFIERS, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS,
            KEYBDINPUT, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
            MOD_SHIFT, MOD_WIN, RegisterHotKey, SendInput, UnregisterHotKey, VIRTUAL_KEY, VK_A,
            VK_APPS, VK_CAPITAL, VK_CONTROL, VK_DOWN, VK_ESCAPE, VK_LCONTROL, VK_LEFT, VK_LMENU,
            VK_LSHIFT, VK_LWIN, VK_MENU, VK_N, VK_NUMLOCK, VK_RCONTROL, VK_RETURN, VK_RIGHT,
            VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT, VK_SPACE, VK_UP, VK_VOLUME_DOWN,
            VK_VOLUME_MUTE, VK_VOLUME_UP,
        },
        WindowsAndMessaging::{
            CallNextHookEx, GetClassNameW, GetForegroundWindow, GetWindowRect, GetWindowTextW,
            HC_ACTION, HHOOK, KBDLLHOOKSTRUCT, LLKHF_INJECTED, SetWindowsHookExW,
            UnhookWindowsHookEx, WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP,
        },
    },
};

use crate::events::{self, Event};

/// An unassigned virtual key that masks the Windows key's release.
const MASK_KEY: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);

static LAUNCHER_SPACE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
static SPACE_HANDLED: AtomicBool = AtomicBool::new(false);

fn space_modifier(alt: bool, ctrl: bool, shift: bool, win: bool) -> u8 {
    match (alt, ctrl, shift, win) {
        (true, false, false, false) => 1,
        (false, true, false, false) => 2,
        _ => 0,
    }
}

static SUPER_TAP: AtomicBool = AtomicBool::new(false);
/// See [`set_start_off`].
static START_OFF: AtomicBool = AtomicBool::new(false);
/// Ctrl+Esc never reaches Windows (see the top).
static CTRL_ESC: AtomicBool = AtomicBool::new(false);
/// Star Play waits for PLAY: Enter and Space press it.
static STAR_PLAY: AtomicBool = AtomicBool::new(false);

/// Whether Enter and Space press Star Play's PLAY.
pub fn set_star_play(waiting: bool) {
    STAR_PLAY.store(waiting, Ordering::Relaxed);
}
/// The volume keys change the volume through the shell (see the top).
static VOLUME_KEYS: AtomicBool = AtomicBool::new(false);
/// Win+Space changes the keyboard language through the shell.
static LANGUAGE_KEY: AtomicBool = AtomicBool::new(false);
static NOTIFICATIONS_KEY: AtomicBool = AtomicBool::new(false);
static INSTANT_WORKSPACES: AtomicBool = AtomicBool::new(false);
static HANDLED_CHORDS: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
/// See [`set_number_desktops`].
static NUMBER_DESKTOPS: AtomicBool = AtomicBool::new(false);
/// See [`set_numbers_shown`].
static NUMBERS_SHOWN: AtomicBool = AtomicBool::new(false);
static WIN_DOWN: AtomicBool = AtomicBool::new(false);
static TRACE_ARROW_DOWN: AtomicBool = AtomicBool::new(false);
static WIN_ALONE: AtomicBool = AtomicBool::new(false);
/// Workspace (1-based) asked for with Ctrl+Win+digit, switched to once Windows
/// key is released (switching sends Ctrl+Win+arrows, which must not mix
/// with the Win key still held). 0 = none.
static PENDING_WORKSPACE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
/// The digit key whose release must be swallowed too.
static SWALLOWED: AtomicU16 = AtomicU16::new(0);

/// Custom Norbanner Super key state (opt-in chord such as `alt+space` or `f13`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SuperCommand {
    place: usize,
    vk: u16,
    ctrl: bool,
    alt: bool,
    shift: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct CustomSuper<'a> {
    pub enabled: bool,
    pub chord: &'a str,
    pub numbers_enabled: bool,
    pub number_desktops: bool,
    #[expect(dead_code, reason = "used by game-safe builds in hotkeys_safe.rs")]
    pub workspace_numbers_modifier: &'a str,
    #[expect(dead_code, reason = "used by game-safe builds in hotkeys_safe.rs")]
    pub volume_keys: bool,
}

static CUSTOM_SUPER_ENABLED: AtomicBool = AtomicBool::new(false);
static CUSTOM_SUPER_VK: AtomicU16 = AtomicU16::new(0);
/// Bitmask of modifiers that are part of the custom Super chord: 1=ctrl, 2=alt, 4=shift.
static CUSTOM_SUPER_MODS: AtomicU8 = AtomicU8::new(0);
static CUSTOM_SUPER_NUMBERS: AtomicBool = AtomicBool::new(false);
static CUSTOM_SUPER_NUMBER_DESKTOPS: AtomicBool = AtomicBool::new(false);
static CUSTOM_SUPER_HELD: AtomicBool = AtomicBool::new(false);
static CUSTOM_SUPER_USED: AtomicBool = AtomicBool::new(false);
static CUSTOM_SUPER_SWALLOWED: AtomicU16 = AtomicU16::new(0);
static CUSTOM_SUPER_HAS_COMMANDS: AtomicBool = AtomicBool::new(false);
/// Recent modifier keydown timestamps (ms from `GetTickCount64`) so 1-packet
/// HID remapped chords (e.g. `Alt+App` arriving <1ms apart) are recognized
/// before `GetAsyncKeyState` updates, without ever sticking after missed ups.
static LAST_CTRL_DOWN_MS: AtomicU64 = AtomicU64::new(0);
static LAST_ALT_DOWN_MS: AtomicU64 = AtomicU64::new(0);
static LAST_SHIFT_DOWN_MS: AtomicU64 = AtomicU64::new(0);
static CUSTOM_SUPER_COMMANDS: OnceLock<RwLock<Vec<SuperCommand>>> = OnceLock::new();

fn super_commands() -> &'static RwLock<Vec<SuperCommand>> {
    CUSTOM_SUPER_COMMANDS.get_or_init(|| RwLock::new(Vec::new()))
}

pub fn custom_super_held() -> bool {
    CUSTOM_SUPER_HELD.load(Ordering::Relaxed)
}

/// Checks live hardware state for the custom Super trigger key.
pub fn custom_super_vk_down() -> bool {
    let vk = CUSTOM_SUPER_VK.load(Ordering::Relaxed);
    // SAFETY: Read-only asynchronous key state query.
    vk != 0 && unsafe { GetAsyncKeyState(i32::from(vk)) } < 0
}

/// Marks the custom Super key as held when `WM_HOTKEY` arrived while an
/// elevated foreground window was blocking `WH_KEYBOARD_LL`; once Norbanner
/// takes foreground, the hook receives the subsequent chord key and release.
pub fn begin_custom_super_hold() {
    CUSTOM_SUPER_USED.store(false, Ordering::Relaxed);
    CUSTOM_SUPER_HELD.store(true, Ordering::Relaxed);
}

/// Marks the currently held custom Super press as consumed so its release
/// will not emit a second `CustomSuperTap`.
pub fn mark_custom_super_used() {
    CUSTOM_SUPER_USED.store(true, Ordering::Relaxed);
}

/// Whether any hold-chords (`super+<key>` commands or `super+1..9`) are active.
pub fn custom_super_has_chords() -> bool {
    CUSTOM_SUPER_NUMBERS.load(Ordering::Relaxed)
        || CUSTOM_SUPER_HAS_COMMANDS.load(Ordering::Relaxed)
}

pub fn super_numbers_enabled() -> bool {
    CUSTOM_SUPER_ENABLED.load(Ordering::Relaxed) && CUSTOM_SUPER_NUMBERS.load(Ordering::Relaxed)
}

pub fn super_number_desktops() -> bool {
    CUSTOM_SUPER_NUMBER_DESKTOPS.load(Ordering::Relaxed)
}

fn modifier_bits(modifiers: HOT_KEY_MODIFIERS) -> u8 {
    let mut bits = 0u8;
    if modifiers.0 & MOD_CONTROL.0 != 0 {
        bits |= 1;
    }
    if modifiers.0 & MOD_ALT.0 != 0 {
        bits |= 2;
    }
    if modifiers.0 & MOD_SHIFT.0 != 0 {
        bits |= 4;
    }
    bits
}

fn is_modifier_vk(vk: VIRTUAL_KEY) -> bool {
    matches!(
        vk,
        VK_CONTROL
            | VK_LCONTROL
            | VK_RCONTROL
            | VK_MENU
            | VK_LMENU
            | VK_RMENU
            | VK_SHIFT
            | VK_LSHIFT
            | VK_RSHIFT
            | VK_LWIN
            | VK_RWIN
    )
}

fn super_mods_match(
    super_mods: u8,
    cmd_ctrl: bool,
    cmd_alt: bool,
    cmd_shift: bool,
    held_ctrl: bool,
    held_alt: bool,
    held_shift: bool,
) -> bool {
    let ctrl_ok = (super_mods & 1 != 0) || (held_ctrl == cmd_ctrl);
    let alt_ok = (super_mods & 2 != 0) || (held_alt == cmd_alt);
    let shift_ok = (super_mods & 4 != 0) || (held_shift == cmd_shift);
    ctrl_ok && alt_ok && shift_ok
}

pub const HOTKEY_LAUNCHER: i32 = 1;
pub const HOTKEY_SESSION: i32 = 2;
pub const HOTKEY_SUPER: i32 = 3;
pub const HOTKEY_VOLUME_UP: i32 = 10;
pub const HOTKEY_VOLUME_DOWN: i32 = 11;
pub const HOTKEY_VOLUME_MUTE: i32 = 12;
/// Direct workspace hotkeys (`modifier + 1..9`) used in game-safe builds.
pub const HOTKEY_WORKSPACE_BASE: i32 = 20;
/// Shortcuts of launcher commands have ids from here on, in the order they
/// were given to [`Hooks::configure`].
pub const HOTKEY_COMMANDS: i32 = 100;

/// Whether Windows' Start menu never opens: neither the Windows key nor
/// Ctrl+Esc, which opens the launcher if that key does. Ctrl+Esc is left
/// alone when a command has it.
pub fn set_start_off(off: bool, commands: &[&str]) {
    let own = [MOD_CONTROL.0 | MOD_NOREPEAT.0, u32::from(VK_ESCAPE.0)];
    let free = !commands
        .iter()
        .any(|spec| parse(spec).is_some_and(|(m, key)| [m.0, key] == own));
    START_OFF.store(off, Ordering::Relaxed);
    CTRL_ESC.store(off && free, Ordering::Relaxed);
}

/// See [`set_start_off`].
pub fn start_off() -> bool {
    START_OFF.load(Ordering::Relaxed)
}

/// Whether the shell takes the volume keys from Windows.
pub fn set_volume_keys(enabled: bool) {
    VOLUME_KEYS.store(enabled, Ordering::Relaxed);
}

/// Whether the shell answers Win+Space instead of Windows.
pub fn set_language_key(enabled: bool) {
    LANGUAGE_KEY.store(enabled, Ordering::Relaxed);
}

pub fn set_notifications_key(enabled: bool) {
    NOTIFICATIONS_KEY.store(enabled, Ordering::Relaxed);
}

pub fn set_instant_workspaces(enabled: bool) {
    INSTANT_WORKSPACES.store(enabled, Ordering::Relaxed);
}

/// See [`set_language_key`].
pub fn language_key() -> bool {
    LANGUAGE_KEY.load(Ordering::Relaxed)
}

/// Whether the Windows key alone opens the shell's launcher.
pub fn super_opens_launcher() -> bool {
    SUPER_TAP.load(Ordering::Relaxed)
}

/// Whether Win+digit goes to that desktop, and Ctrl+Win+digit to that app of
/// the bar, instead of the other way round.
pub fn set_number_desktops(enabled: bool) {
    NUMBER_DESKTOPS.store(enabled, Ordering::Relaxed);
}

/// See [`set_number_desktops`].
pub fn number_desktops() -> bool {
    NUMBER_DESKTOPS.load(Ordering::Relaxed)
}

/// Whether Win+digit, with these keys too, goes to a desktop and not to an
/// app. With Shift alone it always opens another window of the app.
fn to_desktop(swapped: bool, ctrl: bool, shift: bool) -> bool {
    if swapped { !ctrl && !shift } else { ctrl }
}

/// The bar's apps show their numbers: the Windows key was held to see them,
/// so letting go of it opens nothing.
pub fn set_numbers_shown(shown: bool) {
    NUMBERS_SHOWN.store(shown, Ordering::Relaxed);
}

/// Whether a Windows key is down: its real state, not what the hook
/// remembers, as it can miss a release.
pub fn win_held() -> bool {
    // SAFETY: Reads key states.
    [VK_LWIN, VK_RWIN]
        .into_iter()
        .any(|key| unsafe { GetAsyncKeyState(i32::from(key.0)) } < 0)
}

/// The volume step a key asks for: +1, −1, or 0 for mute.
fn volume_key(vk: VIRTUAL_KEY) -> Option<i32> {
    match vk {
        VK_VOLUME_UP => Some(1),
        VK_VOLUME_DOWN => Some(-1),
        VK_VOLUME_MUTE => Some(0),
        _ => None,
    }
}

pub struct Hooks {
    hook: Option<HHOOK>,
    hwnd: HWND,
    registered: Vec<i32>,
}

fn send_mask() {
    let key = |flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: MASK_KEY,
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    let inputs = [key(KEYBD_EVENT_FLAGS(0)), key(KEYEVENTF_KEYUP)];
    // SAFETY: The array lives for the duration of the call.
    unsafe {
        SendInput(&inputs, size_of::<INPUT>() as i32);
    }
}

static FG_ELEVATED: AtomicBool = AtomicBool::new(false);

/// Caches whether the current foreground window belongs to an elevated process
/// (updated off the low-level keyboard hook on `Event::Foreground`).
pub fn set_foreground_elevated(elevated: bool) {
    FG_ELEVATED.store(elevated, Ordering::Relaxed);
}

/// Ends a Windows key press without opening Start: the unassigned key, then
/// the release (`vk`, `scan`) held back from Explorer, in that order.
/// `false` when that cannot be done and the real release must go on: input
/// sent to a program running as administrator is dropped (UIPI), and the
/// Windows key would stay down.
fn release_masked(vk: VIRTUAL_KEY, scan: u32) -> bool {
    static ELEVATED: OnceLock<bool> = OnceLock::new();
    let elevated = *ELEVATED
        .get_or_init(|| norbanner_shell::launcher::process_is_elevated(std::process::id()));
    if !elevated && FG_ELEVATED.load(Ordering::Relaxed) {
        send_mask();
        return false;
    }
    let key = |vk: VIRTUAL_KEY, scan: u32, flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: scan as u16,
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    let inputs = [
        key(MASK_KEY, 0, KEYBD_EVENT_FLAGS(0)),
        key(MASK_KEY, 0, KEYEVENTF_KEYUP),
        key(vk, scan, KEYEVENTF_KEYUP | KEYEVENTF_EXTENDEDKEY),
    ];
    // SAFETY: The array lives for the duration of the call.
    let sent = unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
    sent == inputs.len() as u32
}

/// Whether the window in front is Windows' (hidden) taskbar.
fn taskbar_in_front() -> bool {
    let mut name = [0u16; 32];
    // SAFETY: Read-only queries into a bounded local buffer.
    let len = unsafe { GetClassNameW(GetForegroundWindow(), &mut name) }.max(0) as usize;
    let name = String::from_utf16_lossy(&name[..len]);
    name == "Shell_TrayWnd" || name == "Shell_SecondaryTrayWnd"
}

fn key_trace_enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| env::var("NORBANNER_KEY_TRACE").is_ok_and(|value| value == "1"))
}

fn is_trace_key(vk: u16) -> bool {
    matches!(vk, 0x5B | 0x5C | 0x25..=0x28 | 0x10..=0x12 | 0xA0..=0xA5)
        || (CUSTOM_SUPER_ENABLED.load(Ordering::Relaxed)
            && vk != 0
            && vk == CUSTOM_SUPER_VK.load(Ordering::Relaxed))
}

/// Captures the foreground window and its monitor work area. Called only
/// when key tracing is explicitly enabled.
fn foreground_snapshot() -> String {
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.0.is_null() {
        return "foreground=none".to_string();
    }

    let mut class = [0u16; 128];
    let class_len = unsafe { GetClassNameW(hwnd, &mut class) }.max(0) as usize;
    let mut title = [0u16; 512];
    let title_len = unsafe { GetWindowTextW(hwnd, &mut title) }.max(0) as usize;
    let mut rect = RECT::default();
    let rect_text = if unsafe { GetWindowRect(hwnd, &mut rect) }.is_ok() {
        format!("{},{},{},{}", rect.left, rect.top, rect.right, rect.bottom)
    } else {
        "unavailable".to_string()
    };

    let monitor = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
    let work_text = if monitor.is_invalid() {
        "unavailable".to_string()
    } else {
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
            format!(
                "{},{},{},{}",
                info.rcWork.left, info.rcWork.top, info.rcWork.right, info.rcWork.bottom
            )
        } else {
            "unavailable".to_string()
        }
    };

    format!(
        "hwnd={} class={:?} title={:?} rect={} work={}",
        hwnd.0 as isize,
        String::from_utf16_lossy(&class[..class_len]),
        String::from_utf16_lossy(&title[..title_len]),
        rect_text,
        work_text
    )
}

/// Tracing wraps the real callback so timing and decisions include every
/// early-return path without changing the hook's input handling.
unsafe extern "system" fn keyboard(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if !key_trace_enabled() {
        // SAFETY: Tracing is disabled; use the original callback directly.
        return unsafe { keyboard_inner(code, wparam, lparam).0 };
    }
    let started = std::time::Instant::now();
    let trace = if code == HC_ACTION as i32 {
        // SAFETY: For HC_ACTION, lparam points to a KBDLLHOOKSTRUCT.
        let info = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        let vk = info.vkCode as u16;
        is_trace_key(vk).then(|| {
            let message = wparam.0 as u32;
            let down = message == WM_KEYDOWN || message == WM_SYSKEYDOWN;
            let up = message == WM_KEYUP || message == WM_SYSKEYUP;
            let win_before = WIN_DOWN.load(Ordering::Relaxed);
            let async_key = unsafe { GetAsyncKeyState(i32::from(vk)) };
            let async_left = unsafe { GetAsyncKeyState(i32::from(VK_LWIN.0)) };
            let async_right = unsafe { GetAsyncKeyState(i32::from(VK_RWIN.0)) };
            let arrow_with_win =
                matches!(vk, 0x25..=0x28) && (win_before || async_left < 0 || async_right < 0);
            let snapshot = if matches!(vk, 0x25..=0x28) && up {
                TRACE_ARROW_DOWN.store(false, Ordering::Relaxed);
                None
            } else if arrow_with_win && down && !TRACE_ARROW_DOWN.swap(true, Ordering::Relaxed) {
                Some(foreground_snapshot())
            } else {
                None
            };
            (
                vk,
                info.flags.0,
                down,
                up,
                win_before,
                async_key,
                async_left,
                async_right,
                snapshot,
            )
        })
    } else {
        None
    };

    // SAFETY: The original callback owns the hook event and handles all
    // existing shortcut behavior unchanged.
    let (result, swallowed) = unsafe { keyboard_inner(code, wparam, lparam) };

    if let Some((vk, flags, down, up, win_before, async_key, async_left, async_right, snapshot)) =
        trace
    {
        let win_after = WIN_DOWN.load(Ordering::Relaxed);
        let decision = if swallowed { "swallow" } else { "pass" };
        norbanner_shell::log::line(&format!(
            "key-trace vk=0x{vk:02X} flags=0x{flags:02X} injected={} extended={} action={} WIN_DOWN={win_before}->{win_after} async_vk=0x{:04X} async_lwin=0x{:04X} async_rwin=0x{:04X} decision={decision} callback_us={}",
            flags & LLKHF_INJECTED.0 != 0,
            flags & 0x01 != 0,
            if down {
                "down"
            } else if up {
                "up"
            } else {
                "other"
            },
            async_key as u16,
            async_left as u16,
            async_right as u16,
            started.elapsed().as_micros()
        ));
        if let Some(before) = snapshot {
            norbanner_shell::log::line(&format!("key-trace snap-before {before}"));
            let _ = thread::Builder::new()
                .name("norbanner-key-trace".into())
                .spawn(|| {
                    thread::sleep(Duration::from_millis(300));
                    norbanner_shell::log::line(&format!(
                        "key-trace snap-after {}",
                        foreground_snapshot()
                    ));
                });
        }
    }

    result
}

/// A missed Win release after switching layouts must not turn a typed
/// letter into Win+N or Win+A. Only the live keys authorize a shortcut.
fn win_modifier(vk: VIRTUAL_KEY, physical_press: bool, held: impl Fn(VIRTUAL_KEY) -> bool) -> bool {
    let down = held(VK_LWIN) || held(VK_RWIN);
    if physical_press
        && !down
        && !matches!(vk, VK_LWIN | VK_RWIN)
        && WIN_DOWN.load(Ordering::Relaxed)
    {
        WIN_DOWN.store(false, Ordering::Relaxed);
        WIN_ALONE.store(false, Ordering::Relaxed);
        PENDING_WORKSPACE.store(0, Ordering::Relaxed);
    }
    down
}

unsafe fn keyboard_inner(code: i32, wparam: WPARAM, lparam: LPARAM) -> (LRESULT, bool) {
    if code == HC_ACTION as i32 {
        // SAFETY: For HC_ACTION, lparam points to a KBDLLHOOKSTRUCT.
        let info = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        let injected = info.flags.0 & LLKHF_INJECTED.0 != 0;
        let vk = VIRTUAL_KEY(info.vkCode as u16);
        let message = wparam.0 as u32;
        let down = message == WM_KEYDOWN || message == WM_SYSKEYDOWN;
        let up = message == WM_KEYUP || message == WM_SYSKEYUP;
        // SAFETY: Read-only queries for the current asynchronous key state.
        let held = |key: VIRTUAL_KEY| unsafe { GetAsyncKeyState(i32::from(key.0)) } < 0;
        let win_down = win_modifier(vk, !injected && down, held);
        if !injected {
            let chord = match vk {
                VK_LEFT => Some((1, Event::WorkspaceStep(-1))),
                VK_RIGHT => Some((2, Event::WorkspaceStep(1))),
                VK_N if norbanner_shell::system::is_windows_11() => Some((4, Event::Notifications)),
                VK_A if !norbanner_shell::system::is_windows_11() => {
                    Some((4, Event::Notifications))
                }
                _ => None,
            };
            if let Some((flag, event)) = chord {
                if up && HANDLED_CHORDS.fetch_and(!flag, Ordering::Relaxed) & flag != 0 {
                    return (LRESULT(1), true);
                }
                let enabled = match event {
                    Event::Notifications => {
                        NOTIFICATIONS_KEY.load(Ordering::Relaxed) && !held(VK_CONTROL)
                    }
                    _ => INSTANT_WORKSPACES.load(Ordering::Relaxed) && held(VK_CONTROL),
                };
                if down && win_down && enabled && !held(VK_SHIFT) && !held(VK_MENU) {
                    WIN_ALONE.store(false, Ordering::Relaxed);
                    let first = HANDLED_CHORDS.fetch_or(flag, Ordering::Relaxed) & flag == 0;
                    if first {
                        send_mask();
                    }
                    if first || flag != 4 {
                        events::push(event);
                    }
                    return (LRESULT(1), true);
                }
                if down && HANDLED_CHORDS.load(Ordering::Relaxed) & flag != 0 {
                    if held(vk) {
                        return (LRESULT(1), true);
                    }
                    // Stale flag from a missed key-up over an elevated window.
                    HANDLED_CHORDS.fetch_and(!flag, Ordering::Relaxed);
                }
            }
        }
        // Windows still receives its regular Snap and virtual desktop chords.
        if matches!(vk, VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN) && win_down {
            WIN_ALONE.store(false, Ordering::Relaxed);
            // SAFETY: The system chord is forwarded unchanged.
            return (unsafe { CallNextHookEx(None, code, wparam, lparam) }, false);
        }
        // Injected ones too: many keyboards' media keys arrive that way
        // (translated by a driver or Windows' HID service, scan code 0).
        // The shell never injects volume keys itself.
        if VOLUME_KEYS.load(Ordering::Relaxed)
            && let Some(step) = volume_key(vk)
        {
            // Held down, the key repeats: one step per repeat.
            if down {
                events::push(Event::VolumeKey(step));
            }
            return (LRESULT(1), true);
        }
        // Custom Norbanner Super key: RegisterHotKey catches the trigger key
        // on down (granting foreground rights and swallowing it from games),
        // while this hook tracks hold chords (`super+<key>`, `super+1..9`)
        // and emits tap on release.
        if CUSTOM_SUPER_ENABLED.load(Ordering::Relaxed) {
            // SAFETY: Monotonic millisecond clock query.
            let now_ms = unsafe { GetTickCount64() };
            if down {
                match vk {
                    VK_CONTROL | VK_LCONTROL | VK_RCONTROL => {
                        LAST_CTRL_DOWN_MS.store(now_ms, Ordering::Relaxed);
                    }
                    VK_MENU | VK_LMENU | VK_RMENU => {
                        LAST_ALT_DOWN_MS.store(now_ms, Ordering::Relaxed);
                    }
                    VK_SHIFT | VK_LSHIFT | VK_RSHIFT => {
                        LAST_SHIFT_DOWN_MS.store(now_ms, Ordering::Relaxed);
                    }
                    _ => {}
                }
            } else if up {
                match vk {
                    VK_CONTROL | VK_LCONTROL | VK_RCONTROL => {
                        LAST_CTRL_DOWN_MS.store(0, Ordering::Relaxed);
                    }
                    VK_MENU | VK_LMENU | VK_RMENU => {
                        LAST_ALT_DOWN_MS.store(0, Ordering::Relaxed);
                    }
                    VK_SHIFT | VK_LSHIFT | VK_RSHIFT => {
                        LAST_SHIFT_DOWN_MS.store(0, Ordering::Relaxed);
                    }
                    _ => {}
                }
            }
            let recent = |stamp: &AtomicU64| {
                let at = stamp.load(Ordering::Relaxed);
                at != 0 && now_ms.saturating_sub(at) <= 30
            };
            let super_vk = CUSTOM_SUPER_VK.load(Ordering::Relaxed);
            let super_mods = CUSTOM_SUPER_MODS.load(Ordering::Relaxed);
            let mod_ctrl = held(VK_CONTROL) || recent(&LAST_CTRL_DOWN_MS);
            let mod_alt = held(VK_MENU) || recent(&LAST_ALT_DOWN_MS);
            let mod_shift = held(VK_SHIFT) || recent(&LAST_SHIFT_DOWN_MS);
            if CUSTOM_SUPER_HELD.load(Ordering::Relaxed)
                && down
                && vk.0 != super_vk
                && !held(VIRTUAL_KEY(super_vk))
            {
                CUSTOM_SUPER_HELD.store(false, Ordering::Relaxed);
                CUSTOM_SUPER_USED.store(false, Ordering::Relaxed);
                CUSTOM_SUPER_SWALLOWED.store(0, Ordering::Relaxed);
                events::push(Event::CustomSuperKey(false));
            }
            if up && vk.0 != 0 && CUSTOM_SUPER_SWALLOWED.load(Ordering::Relaxed) == vk.0 {
                CUSTOM_SUPER_SWALLOWED.store(0, Ordering::Relaxed);
                return (LRESULT(1), true);
            }
            if down && vk.0 == super_vk {
                let mods_down = (super_mods & 1 == 0 || mod_ctrl)
                    && (super_mods & 2 == 0 || mod_alt)
                    && (super_mods & 4 == 0 || mod_shift)
                    && !win_down;
                if mods_down {
                    // `!held(vk)` self-heals a missed key-up over an elevated window.
                    if !CUSTOM_SUPER_HELD.swap(true, Ordering::Relaxed) || !held(vk) {
                        CUSTOM_SUPER_USED.store(false, Ordering::Relaxed);
                        CUSTOM_SUPER_SWALLOWED.store(0, Ordering::Relaxed);
                        events::push(Event::CustomSuperKey(true));
                        // Pass the first down to RegisterHotKey so Windows
                        // swallows it from the foreground app and grants
                        // Norbanner foreground permission.
                        // SAFETY: Passes the event on unchanged.
                        return (unsafe { CallNextHookEx(None, code, wparam, lparam) }, false);
                    }
                    // Swallow key-repeat while held.
                    return (LRESULT(1), true);
                }
            } else if up
                && vk.0 == super_vk
                && CUSTOM_SUPER_HELD.swap(false, Ordering::Relaxed)
            {
                if !CUSTOM_SUPER_USED.swap(false, Ordering::Relaxed)
                    && !NUMBERS_SHOWN.load(Ordering::Relaxed)
                {
                    events::push(Event::CustomSuperTap);
                }
                events::push(Event::CustomSuperKey(false));
                // Swallow the release so keys like VK_APPS never trigger
                // context menus (WM_CONTEXTMENU fires on WM_KEYUP) in apps
                // like Explorer. HOTKEY_SUPER is registered without
                // MOD_NOREPEAT so swallowing UP never blocks future presses.
                return (LRESULT(1), true);
            } else if CUSTOM_SUPER_HELD.load(Ordering::Relaxed) && down && !is_modifier_vk(vk) {
                if CUSTOM_SUPER_SWALLOWED.load(Ordering::Relaxed) == vk.0 {
                    if held(vk) {
                        return (LRESULT(1), true);
                    }
                    CUSTOM_SUPER_SWALLOWED.store(0, Ordering::Relaxed);
                }
                let matched_cmd = super_commands()
                    .read()
                    .ok()
                    .and_then(|cmds| {
                        cmds.iter()
                            .find(|c| {
                                c.vk == vk.0
                                    && super_mods_match(
                                        super_mods, c.ctrl, c.alt, c.shift, mod_ctrl, mod_alt,
                                        mod_shift,
                                    )
                            })
                            .map(|c| c.place)
                    });
                if let Some(place) = matched_cmd {
                    CUSTOM_SUPER_USED.store(true, Ordering::Relaxed);
                    CUSTOM_SUPER_SWALLOWED.store(vk.0, Ordering::Relaxed);
                    events::push(Event::CustomSuperCommand(place));
                    return (LRESULT(1), true);
                }
                if (0x31..=0x39).contains(&vk.0)
                    && CUSTOM_SUPER_NUMBERS.load(Ordering::Relaxed)
                {
                    let extra_alt = (super_mods & 2 == 0) && mod_alt;
                    if !extra_alt {
                        let ctrl = (super_mods & 1 == 0) && mod_ctrl;
                        let shift = (super_mods & 4 == 0) && mod_shift;
                        CUSTOM_SUPER_USED.store(true, Ordering::Relaxed);
                        CUSTOM_SUPER_SWALLOWED.store(vk.0, Ordering::Relaxed);
                        let number = usize::from(vk.0 - 0x30);
                        let linux = CUSTOM_SUPER_NUMBER_DESKTOPS.load(Ordering::Relaxed);
                        let desktop = to_desktop(linux, ctrl, shift);
                        if desktop && linux {
                            events::push(Event::Hop(number - 1));
                        } else if desktop {
                            events::push(Event::Workspace(number - 1));
                        } else {
                            events::push(Event::AppKey {
                                index: number - 1,
                                new: shift,
                            });
                        }
                        return (LRESULT(1), true);
                    }
                }
            }
        }
        // The hidden taskbar and overlay must never consume a modified
        // Space. Route our own focused windows before their local key handlers.
        let mut plain_action = false;
        if !injected && matches!(vk, VK_SPACE | VK_RETURN) {
            let (alt, ctrl, shift) = (held(VK_MENU), held(VK_CONTROL), held(VK_SHIFT));
            plain_action = !alt && !ctrl && !shift && !win_down;
            if vk == VK_SPACE {
                if up && SPACE_HANDLED.swap(false, Ordering::Relaxed) {
                    return (LRESULT(1), true);
                }
                if down && SPACE_HANDLED.load(Ordering::Relaxed) {
                    if held(VK_SPACE) {
                        return (LRESULT(1), true);
                    }
                    SPACE_HANDLED.store(false, Ordering::Relaxed);
                }
                let mode = space_modifier(alt, ctrl, shift, win_down);
                if down && mode != 0 && mode == LAUNCHER_SPACE.load(Ordering::Relaxed) {
                    let mut pid = 0;
                    // SAFETY: the foreground HWND is queried only, pid is writable.
                    unsafe {
                        windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(
                            GetForegroundWindow(),
                            Some(&mut pid),
                        );
                    }
                    if pid == std::process::id() || taskbar_in_front() {
                        SPACE_HANDLED.store(true, Ordering::Relaxed);
                        events::push(Event::Hotkey(HOTKEY_LAUNCHER));
                        return (LRESULT(1), true);
                    }
                }
            }
        }
        if plain_action && STAR_PLAY.load(Ordering::Relaxed) {
            if down {
                events::push(Event::Service(crate::app::WM_STAR_PLAY));
            }
            return (LRESULT(1), true);
        }
        // Star Play's arrows move between YES and NO.
        if !injected
            && STAR_PLAY.load(Ordering::Relaxed)
            && matches!(vk, VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN)
        {
            if down {
                events::push(Event::Service(crate::app::WM_STAR_TOGGLE));
            }
            return (LRESULT(1), true);
        }
        if !injected {
            // Enter and Space never reach the hidden taskbar (see the top).
            // Injected ones still do: opening the hidden icons sends Enter.
            if plain_action && taskbar_in_front() {
                return (LRESULT(1), true);
            }
            let is_win = vk == VK_LWIN || vk == VK_RWIN;
            if is_win && down {
                // `!win_down` self-heals a missed Win key-up over an elevated window.
                if !WIN_DOWN.swap(true, Ordering::Relaxed) || !win_down {
                    WIN_ALONE.store(true, Ordering::Relaxed);
                    events::push(Event::WinKey(true));
                }
            } else if is_win && up {
                WIN_DOWN.store(false, Ordering::Relaxed);
                events::push(Event::WinKey(false));
                let workspace = PENDING_WORKSPACE.swap(0, Ordering::Relaxed);
                let masked = if workspace > 0 {
                    events::push(Event::Workspace(workspace - 1));
                    true
                } else if WIN_ALONE.swap(false, Ordering::Relaxed)
                    && (super_opens_launcher() || start_off())
                {
                    if super_opens_launcher() && !NUMBERS_SHOWN.load(Ordering::Relaxed) {
                        events::push(Event::SuperTap);
                    }
                    true
                } else {
                    false
                };
                // Masked so Explorer does not open Start (see the top).
                if masked && release_masked(vk, info.scanCode) {
                    return (LRESULT(1), true);
                }
            } else if down {
                WIN_ALONE.store(false, Ordering::Relaxed);
                if SWALLOWED.load(Ordering::Relaxed) == vk.0 && !held(vk) {
                    // Self-heal a missed key-up over an elevated window so
                    // normal typing is never silently eaten.
                    SWALLOWED.store(0, Ordering::Relaxed);
                }
                if vk == VK_SPACE && LANGUAGE_KEY.load(Ordering::Relaxed) {
                    let repeat = SWALLOWED.load(Ordering::Relaxed) == vk.0;
                    // Held down it repeats: one step per press.
                    if win_down && !repeat {
                        SWALLOWED.store(vk.0, Ordering::Relaxed);
                        // Explorer never sees the space: without another key
                        // it would open Start on the release.
                        send_mask();
                        let step = if held(VK_SHIFT) { -1 } else { 1 };
                        events::push(Event::LanguageKey(step));
                    }
                    if win_down || repeat {
                        return (LRESULT(1), true);
                    }
                }
                if vk == VK_ESCAPE && CTRL_ESC.load(Ordering::Relaxed) {
                    // SAFETY: Reads key states.
                    let held = |key: VIRTUAL_KEY| unsafe { GetAsyncKeyState(i32::from(key.0)) } < 0;
                    // With Shift it is Task Manager's; with Alt or Windows,
                    // Windows' own too.
                    let start =
                        held(VK_CONTROL) && !held(VK_SHIFT) && !held(VK_MENU) && !win_held();
                    let repeat = SWALLOWED.load(Ordering::Relaxed) == vk.0;
                    if start && !repeat {
                        SWALLOWED.store(vk.0, Ordering::Relaxed);
                        // The last input is the shell's: Windows lets the
                        // launcher have the keyboard.
                        send_mask();
                        if super_opens_launcher() {
                            events::push(Event::SuperTap);
                        }
                    }
                    if start || repeat {
                        return (LRESULT(1), true);
                    }
                }
                // Win+1 … Win+9: the bar's apps, as on Windows' taskbar, which
                // is hidden. With Ctrl, workspaces; or the other way round.
                if (0x31..=0x39).contains(&vk.0) {
                    let repeat = SWALLOWED.load(Ordering::Relaxed) == vk.0;
                    // SAFETY: Reads key states.
                    let held = |key: VIRTUAL_KEY| unsafe { GetAsyncKeyState(i32::from(key.0)) } < 0;
                    if win_held() && !held(VK_MENU) {
                        if !repeat {
                            let number = usize::from(vk.0 - 0x30);
                            SWALLOWED.store(vk.0, Ordering::Relaxed);
                            let linux = number_desktops();
                            let desktop = to_desktop(linux, held(VK_CONTROL), held(VK_SHIFT));
                            if desktop && linux {
                                send_mask();
                                events::push(Event::Hop(number - 1));
                            } else if desktop {
                                PENDING_WORKSPACE.store(number, Ordering::Relaxed);
                            } else {
                                // Explorer never sees the digit: the release
                                // would open Start.
                                send_mask();
                                events::push(Event::AppKey {
                                    index: number - 1,
                                    new: held(VK_SHIFT),
                                });
                            }
                        }
                        return (LRESULT(1), true);
                    }
                    if repeat {
                        return (LRESULT(1), true);
                    }
                }
            } else if up && vk.0 != 0 && SWALLOWED.load(Ordering::Relaxed) == vk.0 {
                SWALLOWED.store(0, Ordering::Relaxed);
                return (LRESULT(1), true);
            }
            if up && (vk == VK_CAPITAL || vk == VK_NUMLOCK) {
                events::push(Event::Service(crate::app::WM_LOCK_KEYS));
            }
        }
    }
    // SAFETY: Passes the event on unchanged.
    (unsafe { CallNextHookEx(None, code, wparam, lparam) }, false)
}

fn parse_key_name(part: &str) -> Option<u32> {
    match part {
        "space" => Some(0x20),
        "enter" | "return" => Some(0x0D),
        "end" => Some(0x23),
        "home" => Some(0x24),
        "delete" | "del" => Some(0x2E),
        "insert" | "ins" => Some(0x2D),
        "escape" | "esc" => Some(0x1B),
        "tab" => Some(0x09),
        "apps" | "menu" => Some(VK_APPS.0 as u32),
        "left" => Some(VK_LEFT.0 as u32),
        "right" => Some(VK_RIGHT.0 as u32),
        "up" => Some(VK_UP.0 as u32),
        "down" => Some(VK_DOWN.0 as u32),
        f if f.len() >= 2
            && f.starts_with('f')
            && f[1..].parse::<u32>().is_ok_and(|n| (1..=24).contains(&n)) =>
        {
            f[1..].parse::<u32>().ok().map(|n| 0x6F + n)
        }
        c if c.len() == 1 => {
            let ch = c.chars().next()?.to_ascii_uppercase();
            ch.is_ascii_alphanumeric().then_some(ch as u32)
        }
        _ => None,
    }
}

/// Parses `ctrl+alt+end` style shortcuts.
fn parse(spec: &str) -> Option<(HOT_KEY_MODIFIERS, u32)> {
    let mut modifiers = MOD_NOREPEAT;
    let mut key = None;
    for part in spec.to_ascii_lowercase().split('+').map(str::trim) {
        match part {
            "ctrl" | "control" => modifiers |= MOD_CONTROL,
            "alt" => modifiers |= MOD_ALT,
            "shift" => modifiers |= MOD_SHIFT,
            "win" | "super" | "meta" => modifiers |= MOD_WIN,
            other => {
                key = Some(parse_key_name(other)?);
            }
        }
    }
    key.map(|key| (modifiers, key))
}

/// Parses a `super+<key>` shortcut for Norbanner's custom Super key.
/// Returns `None` if `spec` does not include `super` or cannot be parsed.
fn parse_super_command(spec: &str, place: usize) -> Option<SuperCommand> {
    let mut has_super = false;
    let mut ctrl = false;
    let mut alt = false;
    let mut shift = false;
    let mut key = None;
    for part in spec.to_ascii_lowercase().split('+').map(str::trim) {
        match part {
            "super" => has_super = true,
            "ctrl" | "control" => ctrl = true,
            "alt" => alt = true,
            "shift" => shift = true,
            "win" | "meta" => return None,
            other => {
                key = Some(parse_key_name(other)? as u16);
            }
        }
    }
    (has_super && key.is_some()).then(|| SuperCommand {
        place,
        vk: key.unwrap_or(0),
        ctrl,
        alt,
        shift,
    })
}

fn has_super_token(spec: &str) -> bool {
    spec.to_ascii_lowercase()
        .split('+')
        .map(str::trim)
        .any(|part| part == "super")
}

/// Windows' own window and desktop navigation must not be claimed by a
/// user-configured Norbanner shortcut.
fn is_windows_navigation(modifiers: HOT_KEY_MODIFIERS, key: u32) -> bool {
    modifiers.0 & MOD_WIN.0 != 0
        && matches!(
            VIRTUAL_KEY(key as u16),
            VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN
        )
}

impl Hooks {
    pub fn new(hwnd: HWND) -> Self {
        // SAFETY: A low-level hook needs no module; it runs on this thread,
        // which pumps messages.
        let hook = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard), None, 0) }.ok();
        Self {
            hook,
            hwnd,
            registered: Vec::new(),
        }
    }

    /// Registers the launcher's and the session menu's shortcuts and those
    /// of `commands` (see [`HOTKEY_COMMANDS`]). Returns the ones that could
    /// not be: another program or Windows has them.
    pub fn configure(
        &mut self,
        launcher: &str,
        session: &str,
        commands: &[&str],
        custom_super: CustomSuper<'_>,
    ) -> Vec<String> {
        for id in self.registered.drain(..) {
            // SAFETY: Unregisters a hotkey this window registered.
            unsafe {
                let _ = UnregisterHotKey(Some(self.hwnd), id);
            }
        }
        let launcher = launcher.trim().to_ascii_lowercase();
        LAUNCHER_SPACE.store(0, Ordering::Relaxed);
        SUPER_TAP.store(launcher == "super", Ordering::Relaxed);

        CUSTOM_SUPER_ENABLED.store(false, Ordering::Relaxed);
        CUSTOM_SUPER_VK.store(0, Ordering::Relaxed);
        CUSTOM_SUPER_MODS.store(0, Ordering::Relaxed);
        CUSTOM_SUPER_NUMBERS.store(false, Ordering::Relaxed);
        CUSTOM_SUPER_NUMBER_DESKTOPS.store(false, Ordering::Relaxed);
        CUSTOM_SUPER_HELD.store(false, Ordering::Relaxed);
        CUSTOM_SUPER_USED.store(false, Ordering::Relaxed);
        CUSTOM_SUPER_SWALLOWED.store(0, Ordering::Relaxed);
        CUSTOM_SUPER_HAS_COMMANDS.store(false, Ordering::Relaxed);
        LAST_CTRL_DOWN_MS.store(0, Ordering::Relaxed);
        LAST_ALT_DOWN_MS.store(0, Ordering::Relaxed);
        LAST_SHIFT_DOWN_MS.store(0, Ordering::Relaxed);
        let mut super_cmds = Vec::new();
        let mut taken = Vec::new();

        let mut custom_super_chord: Option<(HOT_KEY_MODIFIERS, u32)> = None;
        if custom_super.enabled {
            let chord = custom_super.chord.trim().to_ascii_lowercase();
            match parse(&chord) {
                Some((modifiers, key))
                    if types_nothing(modifiers, key) && !is_windows_navigation(modifiers, key) =>
                {
                    // Register without MOD_NOREPEAT because the hook swallows
                    // the key-up (preventing VK_APPS context menus in Explorer);
                    // the hook already swallows desktop key-repeats.
                    let super_reg_mods = HOT_KEY_MODIFIERS(modifiers.0 & !MOD_NOREPEAT.0);
                    // SAFETY: Registers the custom Super chord for this window.
                    let ok =
                        unsafe { RegisterHotKey(Some(self.hwnd), HOTKEY_SUPER, super_reg_mods, key) };
                    match ok {
                        Ok(()) => {
                            self.registered.push(HOTKEY_SUPER);
                            custom_super_chord = Some((modifiers, key));
                            CUSTOM_SUPER_VK.store(key as u16, Ordering::Relaxed);
                            CUSTOM_SUPER_MODS.store(modifier_bits(modifiers), Ordering::Relaxed);
                            CUSTOM_SUPER_NUMBERS
                                .store(custom_super.numbers_enabled, Ordering::Relaxed);
                            CUSTOM_SUPER_NUMBER_DESKTOPS
                                .store(custom_super.number_desktops, Ordering::Relaxed);
                            CUSTOM_SUPER_ENABLED.store(true, Ordering::Relaxed);
                        }
                        Err(_) => {
                            norbanner_shell::log::line(&format!(
                                "custom super shortcut `{chord}` is taken by another app"
                            ));
                            taken.push(chord);
                        }
                    }
                }
                _ => {
                    norbanner_shell::log::line(&format!(
                        "custom super shortcut `{chord}` could not be used"
                    ));
                    if !chord.is_empty() {
                        taken.push(chord);
                    }
                }
            }
        }

        let commands = (HOTKEY_COMMANDS..).zip(commands.iter().copied());
        for (id, spec) in [
            (HOTKEY_LAUNCHER, launcher.as_str()),
            (HOTKEY_SESSION, session),
        ]
        .into_iter()
        .chain(commands)
        {
            if spec == "super" || spec == "custom_super" || spec == "none" || spec.is_empty() {
                continue;
            }
            if id >= HOTKEY_COMMANDS && has_super_token(spec) {
                if CUSTOM_SUPER_ENABLED.load(Ordering::Relaxed)
                    && let Some(cmd) =
                        parse_super_command(spec, (id - HOTKEY_COMMANDS) as usize)
                {
                    super_cmds.push(cmd);
                }
                continue;
            }
            let registered = match parse(spec) {
                // Skip duplicate registration when launcher uses the exact
                // same chord as the active custom Super key.
                Some(chord) if id == HOTKEY_LAUNCHER && custom_super_chord == Some(chord) => {
                    continue;
                }
                // A key alone (or with Shift) would be taken from typing.
                Some((modifiers, key)) if !types_nothing(modifiers, key) => Err("types text"),
                Some((modifiers, key)) if is_windows_navigation(modifiers, key) => {
                    Err("is reserved for Windows window and desktop navigation")
                }
                // SAFETY: Registers a hotkey for this window.
                Some((modifiers, key)) => unsafe {
                    RegisterHotKey(Some(self.hwnd), id, modifiers, key)
                        .map_err(|_| "is taken by another app")
                },
                None => Err("could not be read"),
            };
            match registered {
                Ok(()) => {
                    self.registered.push(id);
                    if id == HOTKEY_LAUNCHER {
                        let mode = match spec {
                            "alt+space" => 1,
                            "ctrl+space" => 2,
                            _ => 0,
                        };
                        LAUNCHER_SPACE.store(mode, Ordering::Relaxed);
                    }
                }
                Err(why) => {
                    norbanner_shell::log::line(&format!("shortcut `{spec}` {why}"));
                    taken.push(spec.to_string());
                }
            }
        }
        CUSTOM_SUPER_HAS_COMMANDS.store(!super_cmds.is_empty(), Ordering::Relaxed);
        if let Ok(mut guard) = super_commands().write() {
            *guard = super_cmds;
        }
        taken
    }
}

/// Whether a chord writes nothing in a text: with Ctrl, Alt or Windows, a
/// function key, or the Menu/Apps key.
fn types_nothing(modifiers: HOT_KEY_MODIFIERS, key: u32) -> bool {
    modifiers.0 & (MOD_CONTROL.0 | MOD_ALT.0 | MOD_WIN.0) != 0
        || (0x70..=0x87).contains(&key)
        || key == u32::from(VK_APPS.0)
}

impl Drop for Hooks {
    fn drop(&mut self) {
        self.configure("none", "none", &[], CustomSuper::default());
        if let Some(hook) = self.hook.take() {
            // SAFETY: Removes the hook installed in `new`.
            unsafe {
                let _ = UnhookWindowsHookEx(hook);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_keys_go_to_apps_or_desktops() {
        // As they come: Win, Ctrl+Win, Shift+Win.
        assert!(!to_desktop(false, false, false));
        assert!(to_desktop(false, true, false));
        assert!(!to_desktop(false, false, true));
        // Swapped in the settings.
        assert!(to_desktop(true, false, false));
        assert!(!to_desktop(true, true, false));
        assert!(!to_desktop(true, false, true));
    }

    #[test]
    fn parses_shortcuts() {
        assert_eq!(parse("alt+space"), Some((MOD_NOREPEAT | MOD_ALT, 0x20)));
        assert_eq!(
            parse("ctrl+alt+end"),
            Some((MOD_NOREPEAT | MOD_CONTROL | MOD_ALT, 0x23))
        );
        assert_eq!(parse("win+f5"), Some((MOD_NOREPEAT | MOD_WIN, 0x74)));
        assert_eq!(
            parse("ctrl+x"),
            Some((MOD_NOREPEAT | MOD_CONTROL, u32::from(b'X')))
        );
        assert_eq!(parse("ctrl+banana"), None);
    }

    #[test]
    fn ctrl_esc_is_the_shells_while_start_is_off() {
        let takes = |off, commands: &[&str]| {
            set_start_off(off, commands);
            CTRL_ESC.load(Ordering::Relaxed)
        };
        assert!(takes(true, &["ctrl+shift+esc", "alt+k"]));
        assert!(!takes(true, &["alt+k", "ctrl+esc"]));
        assert!(start_off());
        assert!(!takes(false, &[]) && !start_off());
    }

    #[test]
    fn a_shortcut_never_takes_a_key_from_typing() {
        let ok = |spec| parse(spec).is_some_and(|(m, k)| types_nothing(m, k));
        assert!(ok("ctrl+shift+w") && ok("alt+k") && ok("f8") && ok("win+f5"));
        assert!(ok("apps") && ok("menu") && ok("alt+apps"));
        assert!(!ok("w") && !ok("shift+a") && !ok("space"));
    }

    #[test]
    fn key_trace_filter_covers_modifiers_and_navigation_keys_only() {
        for key in [
            0x5B, 0x5C, 0x25, 0x26, 0x27, 0x28, 0x10, 0x11, 0x12, 0xA0, 0xA1, 0xA2, 0xA3, 0xA4,
            0xA5,
        ] {
            assert!(is_trace_key(key), "missing trace key 0x{key:02X}");
        }
        for key in [0x31, 0x41, 0x5A, 0x2D, 0x70] {
            assert!(!is_trace_key(key), "unexpected trace key 0x{key:02X}");
        }
    }

    #[test]
    fn keeps_windows_arrow_chords_for_windows() {
        for key in ["left", "right", "up", "down"] {
            let Some(chord) = parse(&format!("win+{key}")) else {
                panic!("known Windows navigation chord should parse: win+{key}");
            };
            assert!(is_windows_navigation(chord.0, chord.1));
        }
        let Some(plain) = parse("ctrl+alt+end") else {
            panic!("known shortcut should parse: ctrl+alt+end");
        };
        assert!(!is_windows_navigation(plain.0, plain.1));
    }
    #[test]
    fn typing_after_a_missed_win_release_does_not_trigger_notifications() {
        for letter in [VK_N, VK_A] {
            WIN_DOWN.store(true, Ordering::Relaxed);
            assert!(win_modifier(VK_SPACE, true, |key| key == VK_LWIN));
            // No Win-up event was delivered, but neither key is held now.
            assert!(!win_modifier(letter, true, |_| false));
            assert!(!WIN_DOWN.load(Ordering::Relaxed));
            assert!(win_modifier(letter, true, |key| key == VK_RWIN));
        }
    }

    #[test]
    fn launcher_space_requires_exact_modifiers() {
        assert_eq!(space_modifier(true, false, false, false), 1);
        assert_eq!(space_modifier(false, true, false, false), 2);
        for modifiers in [
            (false, false, false, false),
            (true, true, false, false),
            (true, false, true, false),
            (false, true, false, true),
        ] {
            let (a, c, s, w) = modifiers;
            assert_eq!(space_modifier(a, c, s, w), 0);
        }
    }

    #[test]
    fn parses_custom_super_commands() {
        assert_eq!(
            parse_super_command("super+d", 3),
            Some(SuperCommand {
                place: 3,
                vk: u16::from(b'D'),
                ctrl: false,
                alt: false,
                shift: false,
            })
        );
        assert_eq!(
            parse_super_command("ctrl+super+shift+w", 1),
            Some(SuperCommand {
                place: 1,
                vk: u16::from(b'W'),
                ctrl: true,
                alt: false,
                shift: true,
            })
        );
        assert_eq!(parse_super_command("ctrl+shift+w", 0), None);
        assert_eq!(parse_super_command("super+win+d", 0), None);
    }

    #[test]
    fn custom_super_modifier_matching_ignores_super_chord_modifiers() {
        // Super = Alt+Space (alt bit = 2).
        let alt_super = modifier_bits(MOD_ALT);
        // `super+d` matches while Alt is held.
        assert!(super_mods_match(alt_super, false, false, false, false, true, false));
        // `super+d` does NOT match if extra Shift is held.
        assert!(!super_mods_match(alt_super, false, false, false, false, true, true));
        // `super+shift+d` requires Shift in addition to Alt.
        assert!(super_mods_match(alt_super, false, false, true, false, true, true));
        // Super = F13 (no modifiers = 0).
        let f13_super = modifier_bits(MOD_NOREPEAT);
        assert!(super_mods_match(f13_super, false, false, false, false, false, false));
        assert!(!super_mods_match(f13_super, false, false, false, true, false, false));
        assert!(super_mods_match(f13_super, true, false, false, true, false, false));
    }
}
