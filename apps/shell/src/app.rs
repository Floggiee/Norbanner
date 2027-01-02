//! The shell: one hidden control window that receives system notifications
//! and IPC commands, one [`Screen`] per monitor, the services they draw and
//! everything the user can do.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    thread,
    time::{Duration, Instant, SystemTime},
};

#[cfg(debug_assertions)]
use std::net::{SocketAddr, TcpStream};

use anyhow::{Context, Result};
use norbanner_config::{Config, Mode, SchemeSource, Side};
use norbanner_shell::{
    desktops::{self, WindowDesktops},
    icons::IconImage,
    launcher as shell_launcher, monitors as displays, session as shell_session, shell_link,
    start_menu,
    status::{AudioWatch, NetworkWatch},
    sysinfo::Sampler,
    system, taskbar,
    tracker::{self, WindowTracker},
    watch::{FileWatch, RegistryWatch},
    workarea::{self, Reserve},
};
use norbanner_theme::{Theme, Variant};
use windows::{
    Win32::{
        Foundation::{HANDLE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::Gdi::{GetMonitorInfoW, HMONITOR, MONITORINFO},
        System::{
            Com::{COINIT_APARTMENTTHREADED, COINIT_MULTITHREADED, CoInitializeEx},
            DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData},
            LibraryLoader::GetModuleHandleW,
            Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock},
            Ole::CF_UNICODETEXT,
        },
        UI::{
            Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent},
            Input::KeyboardAndMouse::{
                GetKeyState, SetFocus, VK_BACK, VK_CAPITAL, VK_DOWN, VK_END, VK_ESCAPE, VK_HOME,
                VK_LEFT, VK_LMENU, VK_MENU, VK_NEXT, VK_NUMLOCK, VK_PRIOR, VK_RETURN, VK_RIGHT,
                VK_RMENU, VK_TAB, VK_UP,
            },
            Shell::ShellExecuteW,
            WindowsAndMessaging::{
                CreateWindowExW, DefWindowProcW, EVENT_OBJECT_CREATE, EVENT_OBJECT_DESTROY,
                EVENT_OBJECT_HIDE, EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_NAMECHANGE,
                EVENT_OBJECT_REORDER, EVENT_OBJECT_SHOW, EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MOVESIZEEND,
                GWL_EXSTYLE, GWL_STYLE, GetCursorPos, GetDesktopWindow, GetForegroundWindow,
                GetWindowLongW, GetWindowThreadProcessId, IsWindow, IsWindowVisible, KillTimer,
                OBJID_WINDOW, PostQuitMessage, RegisterClassW, RegisterWindowMessageW,
                SW_SHOWNORMAL, SetForegroundWindow, SetTimer, WINEVENT_OUTOFCONTEXT,
                WINEVENT_SKIPOWNPROCESS, WM_APP, WM_CLOSE, WM_COPYDATA, WM_DISPLAYCHANGE,
                WM_ENDSESSION, WM_HOTKEY, WM_POWERBROADCAST, WM_QUERYENDSESSION, WM_SETTINGCHANGE,
                WM_TIMER, WNDCLASSW, WS_CHILD, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW, WS_POPUP,
            },
        },
    },
    core::{HSTRING, PCWSTR, w},
};

use crate::{
    actions::Action,
    bluetooth, events,
    events::Event,
    hotkeys::{self, Hooks},
    live_wallpaper::Live,
    media::{self, Control},
    modules::{Edge, bar, launcher::LauncherState, session::SessionState},
    render::{Gpu, paint},
    screen::{self, BarDrop, Drag, Screen, StatusPanel},
    state::{ActiveWindow, Clock, DesktopApp, Logo, LyricsView, SystemState},
    strings,
    tokens::Tokens,
    ui::{HitKind, Slider},
};

mod depth;
mod desk;
mod desk_icons;
mod notification_center;
mod screen_walls;
mod wallpaper;
mod workspaces;

pub const HEALTH_CHECK: u32 = WM_APP + 1;
pub const WM_AUDIO: u32 = WM_APP + 10;
pub const WM_NETWORK: u32 = WM_APP + 11;
pub const WM_BLUETOOTH: u32 = WM_APP + 12;
pub const WM_MEDIA: u32 = WM_APP + 13;
pub const WM_DESKTOPS: u32 = WM_APP + 14;
pub const WM_WORKER: u32 = WM_APP + 15;
pub const WM_LOCK_KEYS: u32 = WM_APP + 17;
/// Enter or Space while Star Play waits: PLAY.
pub const WM_STAR_PLAY: u32 = WM_APP + 41;
/// An arrow key on Star Play: YES ↔ NO.
pub const WM_STAR_TOGGLE: u32 = WM_APP + 42;
pub const WM_CONFIG: u32 = WM_APP + 18;
/// The wallpaper's registry key changed.
pub const WM_WALLPAPER: u32 = WM_APP + 19;
/// Wallpaper Engine's own wallpaper changed.
const WM_ENGINE_WALLPAPER: u32 = WM_APP + 22;
/// A lyrics lookup ended.
pub const WM_LYRICS: u32 = WM_APP + 20;
/// Explorer showed a possible volume or brightness indicator.
const WM_SYSTEM_OSD: u32 = WM_APP + 21;
/// Windows' language switcher came up and was hidden.
const WM_LANGUAGE: u32 = WM_APP + 43;
/// The built-in panel's brightness jumped (a brightness key, not the light
/// sensor's small steps).
const WM_BRIGHTNESS: u32 = WM_APP + 44;
/// Windows' night light went on or off.
const WM_NIGHT_LIGHT: u32 = WM_APP + 45;

const TIMER_POLL: usize = 1;
const TIMER_SECOND: usize = 2;
const TIMER_WINDOWS: usize = 3;
/// Checks a pending destination or settles a switch initiated outside Norbanner.
const TIMER_DESKTOPS: usize = 12;
const TIMER_OSD: usize = 4;
/// A moment after the wallpaper's key changes, so the new file is in place.
const TIMER_WALLPAPER: usize = 5;
/// When the next line of the lyrics starts.
const TIMER_LYRICS: usize = 6;
/// Animates the playing island or wakes it once to hide after a pause.
const TIMER_WAVE: usize = 7;
/// Moves what animates on the desktop (a turning record, waves, hover
/// effects, drop places), only while something does.
pub(crate) const TIMER_DESK_ANIM: usize = 8;
/// How long nothing must have been open before memory is given back.
const REST_AFTER: Duration = Duration::from_secs(12);
/// At rest with more RAM than this, what is not in use goes too.
const REST_RAM: usize = 64 * 1024 * 1024;
/// How often it is given back anyway while nothing is open: songs, notices
/// and menus take some too.
const REST_EVERY: Duration = Duration::from_secs(5 * 60);
/// A look at the pointer, a moment after a burst of mouse movement.
const TIMER_POINTER: usize = 10;
const TIMER_LOGO: usize = 11;
const LOGO_EVERY: u32 = 40;
/// The pointer may have rested long enough on an edge shared with another
/// monitor.
const TIMER_DWELL: usize = 40;
/// The keyboard languages bubble may have to go.
const TIMER_KEYBOARD: usize = 41;
/// A keyboard language was asked for: did the app in front take it?
const TIMER_LANGUAGE: usize = 42;
/// Is the panel of Windows that came to the front its Start menu?
const TIMER_START: usize = 43;
/// The Windows key held for a moment: the bar's apps show their numbers.
const TIMER_NUMBERS: usize = 44;
/// A bar that hides may have to go: the pointer left it a moment ago.
const TIMER_BAR: usize = 70;
/// How long a bar that hides waits for the pointer to come back.
const BAR_LEFT: Duration = Duration::from_millis(350);
/// The visualizer's eye is about to blink.
pub(crate) const TIMER_BLINK: usize = 45;
/// Waits for Alt to be released before handing focus back to the previous app.
const TIMER_RETURN_FOCUS: usize = 46;
/// Ends the custom Super tap-then-press leader window in game-safe builds.
const TIMER_SUPER_LEADER: usize = 47;
/// Defers single-tap launcher open when waiting for a double-tap or leader key.
const TIMER_SUPER_SINGLE_TAP: usize = 48;
/// Watchdog for an ultra-fast custom Super tap whose `WM_KEYUP` occurred before
/// our window finished taking focus in `game-safe` builds.
#[cfg(feature = "game-safe")]
const TIMER_SUPER_HOLD: usize = 49;
/// Start reaches the front a little before Windows says it is open.
const START_CHECKS: u8 = 8;
/// How long the launcher holds on to the keyboard after taking Start's
/// place: closing, Start hands it to the app that had it.
const START_GRACE: Duration = Duration::from_millis(600);
/// How long the languages stay after Win+Space, and after the pointer
/// leaves them.
const KEYBOARD_SHOWN: Duration = Duration::from_millis(1600);
const KEYBOARD_LEFT: Duration = Duration::from_millis(500);
/// How long that is: longer than crossing to the other monitor takes.
const EDGE_DWELL: Duration = Duration::from_millis(280);
/// How often the pointer is looked at, at most, while the mouse moves.
const POINTER_EVERY: Duration = Duration::from_millis(8);
/// How long the poll keeps running after the mouse last moved (hover
/// delays and drawers settling).
const POINTER_LINGER: Duration = Duration::from_millis(1500);

/// A mouse movement is waiting to be looked at (set by `WM_INPUT`, cleared
/// when handled), so a burst of them makes one event.
static POINTER_PENDING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Raw mouse input could not be had: the pointer poll always runs.
static NO_RAW_MOUSE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Mirrors `App::game_paused` so `WM_COPYDATA` can answer `game-pause status` synchronously.
#[cfg(feature = "game-safe")]
static GAME_PAUSED_FLAG: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Lines show this much early, so their slide is under way as they are
/// sung (the word sweep itself follows the exact position).
const LYRICS_LEAD: Duration = Duration::from_millis(80);

static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);
static CONFIG_CHANGED: AtomicU32 = AtomicU32::new(0);

/// Results from background workers.
enum Work {
    DesktopSwitch(Instant, Option<desktops::Destination>),
    NotificationFallback(u32, String),
    Notifications(u64, Option<Vec<crate::notifications::Notification>>),
    /// The mascot's widget is no more: she is a plugin.
    MascotLeft,
    Theme(u64, u32),
    /// Every app, the ids of those pinned to Windows' taskbar, and how
    /// much Windows has seen each used.
    Apps(
        Vec<norbanner_shell::apps::App>,
        Vec<norbanner_shell::pins::Pin>,
        std::collections::HashMap<String, u32>,
    ),
    Avatar(IconImage),
    Logo(u64, Logo),
    Backdrop(u64, IconImage),
    /// A screen's own wallpaper: the screen, its file, sharp and blurred.
    ScreenWall(u32, PathBuf, IconImage, IconImage),
    /// The colours beside the corners of the windows' hole, per monitor.
    #[cfg(not(feature = "game-safe"))]
    Corners(Vec<(isize, [[f32; 4]; 4])>),
    /// Pictures of windows for the windows panel.
    #[cfg_attr(
        feature = "game-safe",
        expect(dead_code, reason = "game-safe uses DWM thumbnails instead of PrintWindow previews")
    )]
    Previews(Vec<(isize, Option<IconImage>)>),
    /// The apps running in the background, for the tray bubble, tagged with
    /// the `tray_host::revision()` captured before scanning.
    Tray(u64, Vec<norbanner_shell::tray_apps::TrayApp>),
    /// The apps with sound, for the volume mixer.
    Mixer(Vec<norbanner_shell::mixer::AppVolume>),
    /// The speakers and the microphones, for the volume mixer.
    AudioDevices(
        Vec<norbanner_shell::audio_devices::Device>,
        Vec<norbanner_shell::audio_devices::Device>,
    ),
    /// A Wi-Fi scan.
    Wifi(norbanner_shell::wifi::Report),
    /// How joining a network went.
    WifiJoined(String, norbanner_shell::wifi::Outcome),
    /// A Bluetooth look; `true` when it included a search nearby.
    Bluetooth(norbanner_shell::bluetooth::Report, bool),
    /// How a change to a device went: its id, whether it worked, and the
    /// words' key for when it did not.
    BluetoothDone(String, bool, &'static str),
    Brightness(isize, f32),
    /// How the screens show the picture, and whether changing it worked.
    Projection(norbanner_shell::projection::Report, bool),
    /// The weather, with the place of the settings it was asked for.
    Weather(String, Result<crate::weather::Report, String>),
    /// Off-thread Wallpaper Engine presence/folder check.
    Engine(Option<PathBuf>),
    /// Off-thread anti-cheat service/process detection result in `game-safe` builds.
    #[cfg(feature = "game-safe")]
    AntiCheat(bool),
    /// The bar's pins, rebuilt after `bar.pins` changed.
    Pins(Vec<norbanner_shell::pins::Pin>),
    /// An app to add to the bar's pins (asked for from its menu).
    Pinned(norbanner_shell::pins::Pin, Option<String>),
    /// Shortcuts in the bar and what takes their place (see
    /// `keep_shortcuts`).
    Kept(Vec<(String, String)>),
    /// The wallpaper at the screens' size, for the desktop.
    Wallpaper(u64, norbanner_shell::icons::IconImage),
    /// What stands out in a wallpaper.
    Subject(Box<depth::Found>),
    /// Claude Code's tokens and plan quota, for the Claude widget; a quota
    /// that could not be read keeps the last one.
    Claude(
        norbanner_shell::claude_usage::Usage,
        std::io::Result<Option<norbanner_config::quota::Quota>>,
    ),
    /// A picture of a file on the dashboard's shelf.
    ShelfThumb(PathBuf, Option<IconImage>),
    /// A picture for the shelf was fetched from its link.
    ShelfKept(Vec<PathBuf>),
    /// A wallpaper's picture for the launcher's gallery.
    WallThumb(PathBuf, Option<IconImage>),
    /// A wallpaper was set (or not).
    WallpaperSet(PathBuf, bool),
    /// What the Desktop folder holds, and (the first time) where Windows'
    /// desktop showed it.
    DeskItems(
        Vec<norbanner_shell::desktop_items::DesktopItem>,
        Vec<(String, i32, i32)>,
    ),
}

/// What the volume mixer's worker does, off the UI thread.
enum MixerJob {
    /// Look again at the apps playing and the sound devices.
    Refresh,
    /// Set an app's level (above zero also unmutes it).
    SetLevel(String, f32),
    /// Mute or unmute an app.
    SetMute(String, bool),
}

/// The answer to `weather now`: 1, with 2 more while it rains and 4 while it
/// is cold. Plugins ask it.
static WEATHER_NOW: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);

/// How long after starting the plugins open and news is told: once the
/// desktop is there.
const SETTLED: Duration = Duration::from_secs(6);

unsafe extern "system" fn control_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_COPYDATA => {
            // SAFETY: This is a WM_COPYDATA being handled.
            let Some(command) = (unsafe { shell_link::read_command(lparam) }) else {
                return LRESULT(0);
            };
            #[cfg(feature = "game-safe")]
            if command.trim() == "game-pause status" {
                return LRESULT(if GAME_PAUSED_FLAG.load(Ordering::Relaxed) {
                    2
                } else {
                    1
                });
            }
            // A question: only it has more to answer than whether it is known.
            if command.trim() == "weather now" {
                return LRESULT(WEATHER_NOW.load(Ordering::Relaxed) as isize);
            }
            let known = is_known_command(&command);
            if known {
                events::push(Event::Command(command));
            }
            LRESULT(isize::from(known))
        }
        HEALTH_CHECK => {
            // Every few seconds, so a still screen notices it too.
            events::push(Event::CheckGpu);
            LRESULT(1)
        }
        // The mouse moved, anywhere (raw input, see `listen_to_mouse`).
        windows::Win32::UI::WindowsAndMessaging::WM_INPUT => {
            if !POINTER_PENDING.swap(true, Ordering::AcqRel) {
                events::push(Event::PointerMoved);
            }
            // SAFETY: Default handling frees the raw input.
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_TIMER => {
            events::push(Event::Timer(wparam.0));
            LRESULT(0)
        }
        WM_HOTKEY => {
            events::push(Event::Hotkey(wparam.0 as i32));
            LRESULT(0)
        }
        WM_SETTINGCHANGE => {
            let area = if lparam.0 == 0 {
                String::new()
            } else {
                // SAFETY: For WM_SETTINGCHANGE, a non-null lparam is a string.
                unsafe {
                    PCWSTR(lparam.0 as *const u16)
                        .to_string()
                        .unwrap_or_default()
                }
            };
            events::push(Event::SettingChange {
                action: wparam.0 as u32,
                area,
            });
            LRESULT(0)
        }
        WM_DISPLAYCHANGE => {
            events::push(Event::DisplayChange);
            LRESULT(0)
        }
        WM_POWERBROADCAST => {
            // SAFETY: This is a WM_POWERBROADCAST being handled.
            if let Some(on) = unsafe { norbanner_shell::power::display_on(wparam.0, lparam.0) } {
                events::push(Event::ScreensOn(on));
            }
            LRESULT(1)
        }
        WM_QUERYENDSESSION => LRESULT(1),
        WM_ENDSESSION | WM_CLOSE => {
            events::push(Event::Quit);
            LRESULT(0)
        }
        m if (WM_APP + 10..WM_APP + 60).contains(&m) => {
            events::push(Event::Service(m));
            LRESULT(0)
        }
        m if m != 0 && m == TASKBAR_CREATED.load(Ordering::Relaxed) => {
            events::push(Event::TaskbarCreated);
            LRESULT(0)
        }
        m if m != 0 && m == CONFIG_CHANGED.load(Ordering::Relaxed) => {
            events::push(Event::Service(WM_CONFIG));
            LRESULT(0)
        }
        // SAFETY: Default handling for everything else.
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

unsafe extern "system" fn win_event(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    object: i32,
    child: i32,
    _thread: u32,
    _time: u32,
) {
    // The order of the windows changed (told of the desktop window that
    // holds them all): Win+D may have put Windows' desktop over ours, with no
    // other window opening, closing or coming to the front.
    if event == EVENT_OBJECT_REORDER {
        // SAFETY: Plain query.
        if hwnd == unsafe { GetDesktopWindow() } {
            events::push(Event::Reordered);
        }
        return;
    }
    if object != OBJID_WINDOW.0 || child != 0 || hwnd.is_invalid() {
        return;
    }
    if matches!(event, EVENT_OBJECT_SHOW | EVENT_OBJECT_LOCATIONCHANGE) {
        taskbar::repair_if_shown(hwnd);
    }
    if event == EVENT_OBJECT_LOCATIONCHANGE {
        return;
    }
    // An administrator prompt left in the taskbar Norbanner hides.
    if matches!(event, EVENT_OBJECT_SHOW | EVENT_SYSTEM_MINIMIZESTART) {
        norbanner_shell::elevation::raise_if_prompt(hwnd);
    }
    match event {
        EVENT_OBJECT_SHOW | EVENT_OBJECT_NAMECHANGE
            if crate::notifications::hide_if_toast(hwnd) => {}
        // The desktop name can match the same island geometry. Verify
        // the levels before showing our sliders.
        EVENT_OBJECT_SHOW if crate::flyouts::hide_if_indicator(hwnd) => {
            events::push(Event::Service(WM_SYSTEM_OSD));
        }
        EVENT_OBJECT_SHOW if crate::flyouts::hide_if_language_switcher(hwnd) => {
            events::push(Event::Service(WM_LANGUAGE));
        }
        EVENT_SYSTEM_FOREGROUND => events::push(Event::Foreground),
        EVENT_OBJECT_NAMECHANGE => {
            // SAFETY: Read-only query.
            if unsafe { GetForegroundWindow() } == hwnd {
                events::push(Event::Foreground);
            }
        }
        _ => {
            // Filter transient child, hidden-on-create, and tool windows so
            // background apps (browsers, Discord, Steam, Task Manager) do not
            // trigger full `EnumWindows` + COM virtual desktop scans.
            // SAFETY: Read-only window style/visibility queries.
            let relevant = unsafe {
                if event == EVENT_OBJECT_CREATE && !IsWindowVisible(hwnd).as_bool() {
                    false
                } else if IsWindow(Some(hwnd)).as_bool() {
                    let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
                    let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
                    (style & WS_CHILD.0) == 0
                        && ((ex & WS_EX_TOOLWINDOW.0) == 0 || (ex & WS_EX_APPWINDOW.0) != 0)
                } else {
                    true
                }
            };
            if relevant {
                events::push(Event::WindowsChanged);
            }
        }
    }
}

/// Whether the shell understands `command` (checked in the window procedure
/// so the sender gets an immediate answer).
pub fn is_known_command(command: &str) -> bool {
    let words: Vec<&str> = command.split_whitespace().collect();
    matches!(
        words.as_slice(),
        ["drawers", "close"]
            | [
                "drawers",
                "toggle" | "open" | "close",
                "launcher" | "session" | "dashboard" | "wifi" | "bluetooth" | "battery"
            ]
            | [
                "launcher" | "session" | "dashboard",
                "toggle" | "open" | "close"
            ]
            | ["quit"]
            | ["reload"]
            | ["apps", "reload"]
            | ["wallpaper", "set", ..]
            | ["shelf", "add", _, ..]
            | ["weather", "now"]
            | ["frames", _, ..]
            | ["scheme", "variant" | "mode", _]
            | ["mpris", "playPause" | "next" | "previous"]
            | ["lyrics", "toggle"]
            | ["desktop", "edit", "on" | "off"]
            | ["workspace", _]
            | ["osd", "show" | "mixer"]
            | ["notifications", "toggle"]
            | [
                "wifi" | "bluetooth" | "battery",
                "toggle" | "open" | "close"
            ]
            | ["update", "available" | "progress", _]
            | ["update", "installing" | "failed"]
            | ["game-pause", "on" | "off" | "toggle" | "status"]
    )
}

/// Ids of the lyrics source menu: automatic, each service after it, and
/// looking the song up again. Above those of the desktop widgets' menus.
const LYRICS_MENU: u32 = 900;
const LYRICS_AGAIN: u32 = 950;
/// "Every service", then each of [`crate::lyrics::SOURCES`].
const LYRICS_SERVER: u32 = 960;

/// How long an app started with Win+number may take to show a window
/// before pressing again starts it once more.
const APP_KEY_STARTING: Duration = Duration::from_secs(5);

/// Whether `app_id` was started by Win+number a moment ago and may still be
/// on its way: `last` is the last one started and when.
fn starting(last: Option<&(String, Instant)>, app_id: &str, now: Instant) -> bool {
    last.is_some_and(|(id, at)| {
        id == app_id && now.saturating_duration_since(*at) < APP_KEY_STARTING
    })
}

/// Whether a mouse button is down (its real state).
#[cfg(feature = "game-safe")]
fn mouse_button_held() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_LBUTTON, VK_RBUTTON};
    // SAFETY: Reads key states.
    [VK_LBUTTON, VK_RBUTTON]
        .into_iter()
        .any(|key| unsafe { GetKeyState(i32::from(key.0)) } < 0)
}

/// Whether a mouse button is down (its real state).
#[cfg(not(feature = "game-safe"))]
fn mouse_button_held() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
    // SAFETY: Reads key states.
    [VK_LBUTTON, VK_RBUTTON]
        .into_iter()
        .any(|key| unsafe { GetAsyncKeyState(i32::from(key.0)) } < 0)
}

/// Whether the window at `point` (screen pixels) is an app's: not the
/// shell's, the desktop or the hidden taskbar.
fn belongs_to_an_app(point: POINT) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{
        GA_ROOT, GetAncestor, GetClassNameW, WindowFromPoint,
    };
    // SAFETY: Read-only queries into a bounded local buffer.
    unsafe {
        let window = GetAncestor(WindowFromPoint(point), GA_ROOT);
        if window.0.is_null() {
            return false;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(window, Some(&mut pid));
        if pid == std::process::id() {
            return false;
        }
        let mut name = [0u16; 64];
        let len = GetClassNameW(window, &mut name).max(0) as usize;
        let class = String::from_utf16_lossy(&name[..len]);
        !matches!(
            class.as_str(),
            "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
        )
    }
}

/// Moves the pointer to `point` (screen pixels) and clicks there.
#[cfg(feature = "game-safe")]
fn click_at(_point: POINT) {}

/// Moves the pointer to `point` (screen pixels) and clicks there.
#[cfg(not(feature = "game-safe"))]
fn click_at(point: POINT) {
    use windows::Win32::UI::{
        Input::KeyboardAndMouse::{
            INPUT, INPUT_0, INPUT_MOUSE, MOUSE_EVENT_FLAGS, MOUSEEVENTF_LEFTDOWN,
            MOUSEEVENTF_LEFTUP, MOUSEINPUT, SendInput,
        },
        WindowsAndMessaging::SetCursorPos,
    };
    let button = |flags: MOUSE_EVENT_FLAGS| INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dwFlags: flags,
                ..Default::default()
            },
        },
    };
    // SAFETY: Moves our own pointer; the array lives for the call.
    unsafe {
        let _ = SetCursorPos(point.x, point.y);
        SendInput(
            &[button(MOUSEEVENTF_LEFTDOWN), button(MOUSEEVENTF_LEFTUP)],
            size_of::<INPUT>() as i32,
        );
    }
}

/// What identifies a song for its lyrics; `None` until the player has
/// reported its length.
fn song_of(track: &media::Track) -> Option<crate::lyrics::Song> {
    let length = track.timeline?.duration;
    Some(crate::lyrics::Song {
        title: track.title.clone(),
        artist: track.artist.clone(),
        album: track.album.clone(),
        seconds: length.as_secs(),
    })
}

/// The monitors with their numbers, 1 on, in the order Windows names them
/// (`\\\\.\\DISPLAY1`…).
fn numbered(monitors: impl Iterator<Item = isize>) -> Vec<(isize, u32)> {
    let mut list: Vec<(isize, u32)> = monitors
        .map(|monitor| {
            let mut info = windows::Win32::Graphics::Gdi::MONITORINFOEXW::default();
            info.monitorInfo.cbSize =
                size_of::<windows::Win32::Graphics::Gdi::MONITORINFOEXW>() as u32;
            // SAFETY: The structure says its full size and outlives the call.
            let found = unsafe {
                GetMonitorInfoW(
                    HMONITOR(monitor as *mut _),
                    (&raw mut info).cast::<MONITORINFO>(),
                )
            };
            let name = String::from_utf16_lossy(&info.szDevice);
            let digits: String = name.chars().filter(char::is_ascii_digit).collect();
            let number = digits.parse().unwrap_or(u32::MAX);
            (monitor, if found.as_bool() { number } else { u32::MAX })
        })
        .collect();
    list.sort_by_key(|(_, number)| *number);
    for (place, (_, number)) in list.iter_mut().enumerate() {
        *number = place as u32 + 1;
    }
    list
}

/// Strips non-alphanumeric characters and lowercases for safe executable-stem
/// matching against Start Menu app names (`zenlesszonezero` == `Zenless Zone Zero`).
#[cfg_attr(
    not(feature = "game-safe"),
    expect(dead_code, reason = "used by game-safe app index matching and unit tests")
)]
fn normalize_alnum(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

/// Resolves a bare executable filename (e.g. `zenlesszonezero.exe` from a
/// ToolHelp snapshot, zero `OpenProcess`) to a known full app id or Start Menu
/// `shell:AppsFolder\…` entry so protected/fullscreen apps get their real icon
/// and grouping in the bar.
#[cfg_attr(
    not(feature = "game-safe"),
    expect(dead_code, reason = "used by game-safe app index matching and unit tests")
)]
fn match_exe_to_app_id<'a>(
    bare_exe: &str,
    known: &HashMap<String, String>,
    pin_ids: impl IntoIterator<Item = &'a str>,
    apps: &[norbanner_shell::apps::App],
) -> Option<String> {
    let lower = bare_exe.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return None;
    }
    if let Some(id) = known.get(&lower) {
        return Some(id.clone());
    }
    if let Some(pin_id) = pin_ids.into_iter().find(|id| {
        id.rsplit(['\\', '/'])
            .next()
            .is_some_and(|leaf| leaf.eq_ignore_ascii_case(&lower))
    }) {
        return Some(pin_id.to_string());
    }
    if let Some(app) = apps.iter().find(|a| {
        a.id.rsplit(['\\', '/'])
            .next()
            .is_some_and(|leaf| leaf.eq_ignore_ascii_case(&lower))
    }) {
        return Some(app.id.clone());
    }
    let stem = normalize_alnum(lower.strip_suffix(".exe").unwrap_or(&lower));
    if stem.len() >= 3
        && let Some(app) = apps.iter().find(|a| normalize_alnum(&a.search) == stem)
    {
        return Some(app.id.clone());
    }
    None
}

/// What a single tap of the custom Super key opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CustomSuperTarget {
    None,
    Launcher,
    Dashboard,
    Workspaces,
}

/// Picks the adjacent monitor index in spatial left-to-right order (`direction < 0`
/// moves left, `direction > 0` moves right, wrapping around).
fn pick_adjacent_monitor(current_idx: usize, origins: &[(i32, i32)], direction: i8) -> Option<usize> {
    if origins.len() < 2 || current_idx >= origins.len() {
        return None;
    }
    let mut order: Vec<usize> = (0..origins.len()).collect();
    order.sort_by_key(|&i| (origins[i].0, origins[i].1, i));
    let pos = order.iter().position(|&i| i == current_idx)?;
    let next_pos = if direction < 0 {
        (pos + order.len() - 1) % order.len()
    } else {
        (pos + 1) % order.len()
    };
    Some(order[next_pos])
}

/// Picks the configured fallback monitor for `preferred` if connected and not
/// fullscreen; otherwise falls back to the lowest-numbered non-fullscreen screen.
#[cfg_attr(
    not(feature = "game-safe"),
    expect(dead_code, reason = "used by game-safe routing and unit tests")
)]
fn pick_fallback_screen(
    preferred: Option<usize>,
    screens: &[(isize, &str, bool)],
    monitors: &[(isize, u32)],
    fallbacks: &std::collections::BTreeMap<String, String>,
) -> Option<usize> {
    if let Some(p) = preferred
        && let Some(&(_, source_id, _)) = screens.get(p)
        && let Some(target_id) = fallbacks.get(source_id)
        && let Some(j) = screens
            .iter()
            .position(|&(_, id, is_fullscreen)| id == target_id && !is_fullscreen)
    {
        return Some(j);
    }
    let pairs: Vec<(isize, bool)> = screens.iter().map(|&(m, _, f)| (m, f)).collect();
    pick_lowest_non_fullscreen(&pairs, monitors)
}

/// Picks the lowest-numbered screen that does not have a fullscreen app on it.
#[cfg_attr(
    not(feature = "game-safe"),
    expect(dead_code, reason = "used by game-safe routing and unit tests")
)]
fn pick_lowest_non_fullscreen(
    screens: &[(isize, bool)],
    monitors: &[(isize, u32)],
) -> Option<usize> {
    screens
        .iter()
        .enumerate()
        .filter(|&(_, &(_, is_fullscreen))| !is_fullscreen)
        .map(|(idx, &(monitor, _))| {
            let number = monitors
                .iter()
                .find(|&&(m, _)| m == monitor)
                .map_or(idx as u32 + 1, |&(_, n)| n);
            (idx, number)
        })
        .min_by_key(|&(idx, number)| (number, idx))
        .map(|(idx, _)| idx)
}

/// Notes a screen's size and scale, to tell from the log what someone has.
fn log_screen(rect: RECT, scale: f32) {
    norbanner_shell::log::line(&format!(
        "screen: {}x{} at {},{}, scale {:.0} %",
        rect.right - rect.left,
        rect.bottom - rect.top,
        rect.left,
        rect.top,
        scale * 100.0
    ));
}

fn monitors() -> Vec<displays::Monitor> {
    displays::list()
}

/// Gives `hwnd` the keyboard without `AttachThreadInput` or `SendInput`
/// (in `game-safe` builds, `WM_HOTKEY` grants foreground natively).
#[cfg(feature = "game-safe")]
pub(crate) fn take_focus(hwnd: HWND) {
    // SAFETY: Standard foreground/focus request on our own window.
    unsafe {
        let _ = SetForegroundWindow(hwnd);
        if GetForegroundWindow() == hwnd {
            let _ = SetFocus(Some(hwnd));
        }
    }
}

/// Gives `hwnd` the keyboard even though another app is in front: Windows
/// only lets the foreground thread do that, so borrow its input state.
#[cfg(not(feature = "game-safe"))]
pub(crate) fn take_focus(hwnd: HWND) {
    use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    // SAFETY: Thread attachment is undone before returning.
    unsafe {
        let front = GetForegroundWindow();
        let front_thread = GetWindowThreadProcessId(front, None);
        let me = GetCurrentThreadId();
        let ask = || {
            let _ = SetForegroundWindow(hwnd);
            if GetForegroundWindow() != hwnd {
                // Refused (the bare desktop in front does it): asked again as
                // the program behind the last input.
                shell_launcher::claim_input();
                let _ = SetForegroundWindow(hwnd);
            }
        };
        // A game's input is not borrowed unless there is no other way:
        // sharing it mixes its hidden pointer with ours, and the pointer
        // could stay on screen when going back to it.
        let game = full_screen_app();
        if game {
            ask();
        }
        let attached = front_thread != 0
            && front_thread != me
            && GetForegroundWindow() != hwnd
            && AttachThreadInput(me, front_thread, true).as_bool();
        if GetForegroundWindow() != hwnd {
            ask();
        }
        // Refused again, the focus would be lost at once, and what was just
        // opened would close with it.
        if GetForegroundWindow() == hwnd {
            let _ = SetFocus(Some(hwnd));
        }
        if attached {
            let _ = AttachThreadInput(me, front_thread, false);
        }
    }
}

/// The wallpaper file and when it was written, to notice a new wallpaper
/// even when Windows reuses the same path.
fn wallpaper_stamp() -> Option<(PathBuf, Option<std::time::SystemTime>)> {
    let path = norbanner_shell::wallpaper::current()?;
    let written = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
    Some((path, written))
}

fn wallpaper_result_is_current(current: u64, received: u64) -> bool {
    current == received
}

fn bar_audio_enabled(config: &Config) -> bool {
    config
        .bar
        .entries
        .iter()
        .any(|e| e.enabled && e.id == "statusIcons")
        && config
            .bar
            .status_icons
            .iter()
            .any(|e| e.enabled && e.id == "audio")
}

fn should_poll_mixer(config: &Config, mixer_open: bool) -> bool {
    (config.osd.enabled && config.osd.enable_mixer) || bar_audio_enabled(config) || mixer_open
}

/// Whether a panel of Windows (Start, search, notifications) is in front.
fn windows_panel_in_front() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::GetClassNameW;
    let mut class = [0u16; 64];
    // SAFETY: Read-only queries on the window in front.
    let len = unsafe { GetClassNameW(GetForegroundWindow(), &mut class) };
    String::from_utf16_lossy(&class[..len.max(0) as usize]) == "Windows.UI.Core.CoreWindow"
}

/// Whether Windows' Start menu is open. Start keeps its search box in
/// front, which is also what Win+S shows on its own: only Windows knows
/// which of the two it is.
fn start_menu_open() -> bool {
    use windows::Win32::{
        System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
        UI::Shell::{AppVisibility, IAppVisibility},
    };
    // SAFETY: A read-only query; this thread has COM.
    unsafe {
        CoCreateInstance::<_, IAppVisibility>(&AppVisibility, None, CLSCTX_INPROC_SERVER)
            .and_then(|apps| apps.IsLauncherVisible())
            .is_ok_and(|shown| shown.as_bool())
    }
}

/// Whether a click is away from an open panel, and not on the button that
/// closes it by itself (`own`).
fn clicked_outside(
    content: norbanner_core::geom::Rect,
    point: (f32, f32),
    action: Option<&Action>,
    own: &Action,
) -> bool {
    !content.contains(point.0, point.1) && action != Some(own)
}

/// Menu ids from here on put an app in an app folder (or take it out).
const FOLDER_ITEMS: u32 = 100;
/// Those from here on take it to another monitor (by its number).
const MONITOR_ITEMS: u32 = 50;

/// Whether the desktop item `id` can be let go at `drop`: the bar takes
/// programs, a folder any file or folder too (not the Recycle Bin and other
/// places of Windows, which have no path).
pub(super) fn lands(drop: BarDrop, id: &str) -> bool {
    match drop {
        BarDrop::Pins => pinnable_path(id),
        BarDrop::Folder(_) => !id.starts_with("::"),
    }
}

/// Whether a desktop item can be pinned to the bar: a program, a shortcut
/// or a script.
pub(super) fn pinnable_path(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    [".exe", ".lnk", ".url", ".bat", ".cmd"]
        .iter()
        .any(|ext| lower.ends_with(ext))
}

/// Changes each id that has a new one in `kept`, without repeating any.
fn replace_ids(ids: &mut Vec<String>, kept: &[(String, String)]) {
    let old = std::mem::take(ids);
    for id in old {
        let new = kept
            .iter()
            .find(|(from, _)| *from == id)
            .map_or(id, |(_, to)| to.clone());
        if !ids.iter().any(|known| known.eq_ignore_ascii_case(&new)) {
            ids.push(new);
        }
    }
}

/// Whether a full-screen app (a game, a presentation) is in front: the
/// screen then shows it, not the wallpaper behind the card.
fn full_screen_app() -> bool {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
    };
    use windows::Win32::UI::Shell::{
        QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetClassNameW, GetForegroundWindow, GetWindowRect,
    };
    // SAFETY: plain queries; the monitor info is filled by Windows.
    unsafe {
        // Exclusive full screen and presentations are reported...
        if matches!(
            SHQueryUserNotificationState(),
            Ok(QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE)
        ) {
            return true;
        }
        // ...but borderless full screen is not: a foreground window that
        // covers its monitor whole, and is not the desktop, the bar or one
        // of ours, counts as one.
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return false;
        }
        let mut class = [0u16; 64];
        let len = GetClassNameW(hwnd, &mut class).max(0) as usize;
        let class = String::from_utf16_lossy(&class[..len]);
        if matches!(
            class.as_str(),
            "Progman" | "WorkerW" | "Shell_TrayWnd" | "Norbanner"
        ) {
            return false;
        }
        let mut r = RECT::default();
        if GetWindowRect(hwnd, &mut r).is_err() {
            return false;
        }
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(monitor, &mut info).as_bool() {
            return false;
        }
        let m = info.rcMonitor;
        r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom
    }
}

/// The desktop layers, hidden for a capture and shown again when this goes
/// out of scope - even if the capture panics midway.
struct HiddenLayers {
    layers: Vec<isize>,
}

impl HiddenLayers {
    fn hide(layers: Vec<isize>) -> Self {
        use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, ShowWindow};
        for &layer in &layers {
            // SAFETY: Hides our own windows only.
            unsafe {
                let _ = ShowWindow(HWND(layer as *mut _), SW_HIDE);
            }
        }
        Self { layers }
    }
}

impl Drop for HiddenLayers {
    fn drop(&mut self) {
        use windows::Win32::UI::WindowsAndMessaging::{SW_SHOWNOACTIVATE, ShowWindow};
        for &layer in &self.layers {
            // SAFETY: Shows our own windows only.
            unsafe {
                let _ = ShowWindow(HWND(layer as *mut _), SW_SHOWNOACTIVATE);
            }
        }
    }
}

/// The bar's logo: the image at `path` (any format Windows decodes, PNG
/// with transparency included) as a square, filled with `cover` or else whole;
/// Norbanner's own when empty or unreadable. Requires COM on the calling thread.
fn load_logo(path: &str, cover: bool) -> Option<Logo> {
    static BUNDLED: &[u8] = include_bytes!("../../../assets/brand/norbanner-1024.png");
    let path = Path::new(path.trim());
    let (frames, delays): (Vec<IconImage>, Vec<u32>) = if path.as_os_str().is_empty() {
        (Vec::new(), Vec::new())
    } else if let Some(frames) = crate::live_wallpaper::logo_frames(path, 128) {
        frames
            .into_iter()
            .map(|(image, delay)| (image, delay.as_millis() as u32))
            .unzip()
    } else {
        if norbanner_shell::wallpaper::media(path) == Some(norbanner_shell::wallpaper::Media::Gif) {
            norbanner_shell::log::line(&format!(
                "logo: {} will not animate (unreadable, a single frame, or too large or long)",
                path.file_name().unwrap_or_default().display()
            ));
        }
        let still = norbanner_shell::wallpaper::thumbnail(path, 512);
        (still.into_iter().collect(), Vec::new())
    };
    let own = frames.is_empty();
    let frames = if own {
        vec![norbanner_shell::imagery::decode(BUNDLED, 128, 4_000_000)?]
    } else {
        norbanner_shell::imagery::squared(frames, cover)
    };
    Some(Logo {
        own,
        frames,
        delays,
        start: Instant::now(),
    })
}

fn shows_logo(screen: &Screen, border: f32) -> bool {
    !screen.is_fullscreen
        && screen.bar_state.logo.is_some()
        && screen.placements.bar_width > border + 1.0
}

/// Norbanner's Settings app, installed beside the shell.
fn settings_exe() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join("norbanner-settings.exe")))
        .filter(|path| path.is_file())
}

/// In debug builds the Settings WebView needs the Vite server. When it is not
/// running, open the shell config directly instead of a dead localhost page.
fn settings_dev_server_available() -> bool {
    #[cfg(debug_assertions)]
    {
        let address = SocketAddr::from(([127, 0, 0, 1], 1420));
        TcpStream::connect_timeout(&address, Duration::from_millis(200)).is_ok()
    }
    #[cfg(not(debug_assertions))]
    {
        true
    }
}

/// How long between background looks for a newer version.
const UPDATE_EVERY: Duration = Duration::from_secs(20 * 60 * 60);
/// How long without input counts as the user being away (an install
/// restarts the shell).
const UPDATE_IDLE: Duration = Duration::from_secs(5 * 60);

/// What the shell remembers about updates between runs: when Settings last
/// looked, and the version whose bubble the user closed. Kept beside
/// `shell.json` as two lines (Unix seconds, version).
#[derive(Debug, Default, PartialEq, Eq)]
struct UpdateCheck {
    last: Option<SystemTime>,
    dismissed: Option<String>,
    /// A newer version known to be out and not installed yet.
    pending: Option<String>,
    /// Until when the user put its bubble off ("Later").
    snoozed: Option<SystemTime>,
}

impl UpdateCheck {
    fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .map(|text| Self::parse(&text))
            .unwrap_or_default()
    }

    fn parse(text: &str) -> Self {
        let mut lines = text.lines().map(str::trim);
        let last = lines
            .next()
            .and_then(|secs| secs.parse::<u64>().ok())
            .map(|secs| SystemTime::UNIX_EPOCH + Duration::from_secs(secs));
        let version = |line: Option<&str>| {
            line.filter(|version| !version.is_empty())
                .map(str::to_string)
        };
        let dismissed = version(lines.next());
        let pending = version(lines.next());
        let snoozed = lines
            .next()
            .and_then(|secs| secs.parse::<u64>().ok())
            .filter(|&secs| secs > 0)
            .map(|secs| SystemTime::UNIX_EPOCH + Duration::from_secs(secs));
        Self {
            last,
            dismissed,
            pending,
            snoozed,
        }
    }

    fn text(&self) -> String {
        let secs = |at: Option<SystemTime>| {
            at.and_then(|at| at.duration_since(SystemTime::UNIX_EPOCH).ok())
                .map_or(0, |since| since.as_secs())
        };
        format!(
            "{}\n{}\n{}\n{}\n",
            secs(self.last),
            self.dismissed.as_deref().unwrap_or(""),
            self.pending.as_deref().unwrap_or(""),
            secs(self.snoozed),
        )
    }

    fn save(&self, path: &Path) {
        if let Err(error) = std::fs::write(path, self.text()) {
            norbanner_shell::log::line(&format!("could not save the update check: {error}"));
        }
    }

    /// Whether it is time to look again. A clock set back counts as due.
    fn due(&self, now: SystemTime) -> bool {
        self.last.is_none_or(|last| match now.duration_since(last) {
            Ok(since) => since >= UPDATE_EVERY,
            Err(_) => true,
        })
    }
}

/// How often the unified background monitor checks Wallpaper Engine (and
/// active anti-cheat in `game-safe`).
const ENGINE_CHECK: Duration = Duration::from_secs(5);
/// How often the screen sample behind the glass is taken again.
const CAPTURE_REFRESH: Duration = Duration::from_secs(10);

/// How long "Later" puts the update bubble off.
const UPDATE_SNOOZE: Duration = Duration::from_secs(6 * 60 * 60);
/// How long the "updated" bubble stays.
const UPDATE_DONE_SHOWN: Duration = Duration::from_secs(12);

/// Whether version `a` is newer than `b` (`major.minor.patch`).
fn newer(a: &str, b: &str) -> bool {
    let parts = |v: &str| -> Vec<u64> {
        v.trim_start_matches('v')
            .split('.')
            .map(|n| n.parse().unwrap_or(0))
            .collect()
    };
    parts(a) > parts(b)
}

fn update_check_path(config_path: &Path) -> PathBuf {
    config_path.with_file_name("update-check.txt")
}

/// How long since the user last touched the keyboard or mouse.
fn idle_for() -> Duration {
    let mut info = windows::Win32::UI::Input::KeyboardAndMouse::LASTINPUTINFO {
        cbSize: size_of::<windows::Win32::UI::Input::KeyboardAndMouse::LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    // SAFETY: Out-pointer is a valid local of the size given.
    unsafe {
        if !windows::Win32::UI::Input::KeyboardAndMouse::GetLastInputInfo(&raw mut info).as_bool() {
            return Duration::ZERO;
        }
        let now = windows::Win32::System::SystemInformation::GetTickCount();
        Duration::from_millis(u64::from(now.wrapping_sub(info.dwTime)))
    }
}

fn open_uri(uri: &str) {
    // SAFETY: The strings live for the call.
    unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            &HSTRING::from(uri),
            None,
            None,
            SW_SHOWNORMAL,
        );
    }
}

/// A click dismisses a hover panel until the pointer leaves its button.
fn hover_panel(dismissed: &mut bool, over_button: bool, over_panel: bool, busy: bool) -> bool {
    if !over_button {
        *dismissed = false;
    }
    !busy && !*dismissed && (over_button || over_panel)
}

/// All monitors and panels share one timer. Wake for the earliest pending hover.
fn hover_ready(delay: Duration, elapsed: Duration, next: &mut Option<Duration>) -> bool {
    let remaining = delay.saturating_sub(elapsed);
    if remaining.is_zero() {
        return true;
    }
    *next = Some(next.map_or(remaining, |old| old.min(remaining)));
    false
}

/// Delay only a new opening. Leaving the trigger cancels the wait.
fn hover_open(
    want: bool,
    open: bool,
    since: &mut Option<Instant>,
    now: Instant,
    delay: Duration,
    next: &mut Option<Duration>,
) -> bool {
    let start = since.take().unwrap_or(now);
    if want && !open && !hover_ready(delay, now.duration_since(start), next) {
        *since = Some(start);
        return false;
    }
    want
}

/// Moving to another button starts a fresh wait, even without crossing a gap.
fn hover_target<T: Copy + Eq>(
    target: Option<T>,
    open: bool,
    pending: &mut Option<(T, Instant)>,
    now: Instant,
    delay: Duration,
    next: &mut Option<Duration>,
) -> Option<T> {
    let previous = pending.take();
    let target = target?;
    let mut since = previous.filter(|(id, _)| *id == target).map(|(_, at)| at);
    let ready = hover_open(true, open, &mut since, now, delay, next);
    *pending = since.map(|at| (target, at));
    ready.then_some(target)
}

/// Dismissal belongs to one button, so moving straight to a neighbour
/// can open it without reopening the drawer that was just closed.
fn status_target(
    enabled: bool,
    previous: Option<StatusPanel>,
    over: Option<StatusPanel>,
    reached: bool,
    dismissed: &mut Option<StatusPanel>,
) -> Option<StatusPanel> {
    if *dismissed != over {
        *dismissed = None;
    }
    if !enabled || dismissed.is_some() {
        return None;
    }
    over.or(previous.filter(|_| reached))
}

/// How near its edge the pointer brings out a bar that hides, with a frame
/// `frame` deep. Another monitor past the edge does not stop the pointer
/// there, so it needs more room to be seen on its way.
fn hidden_bar_reach(frame: f32, shared: bool) -> f32 {
    frame.max(if shared { 14.0 } else { 6.0 })
}

/// Whether the pointer is on `bubble` (hanging off `edge`) or on the way
/// there from `button`, the bar icon it grows out of.
fn bubble_reached(
    pointer: Option<(f32, f32)>,
    bubble: norbanner_core::geom::Rect,
    button: Option<norbanner_core::geom::Rect>,
    edge: Edge,
) -> bool {
    let Some((x, y)) = pointer else {
        return false;
    };
    let (bx, br, by, bb) = match button {
        Some(r) => (
            bubble.x.min(r.x),
            bubble.right().max(r.right()),
            bubble.y.min(r.y),
            bubble.bottom().max(r.bottom()),
        ),
        None => (bubble.x, bubble.right(), bubble.y, bubble.bottom()),
    };
    match edge {
        // The near side (toward the bar) is left open for the crossing,
        // widening across the button's span so icons inset past PANEL_GAP
        // remain reachable on diagonal drags.
        Edge::Left => {
            if x < bubble.x {
                x <= bubble.right() && y >= by && y <= bb
            } else {
                x <= bubble.right() && y >= bubble.y && y <= bubble.bottom()
            }
        }
        Edge::Right => {
            if x > bubble.right() {
                x >= bubble.x && y >= by && y <= bb
            } else {
                x >= bubble.x && y >= bubble.y && y <= bubble.bottom()
            }
        }
        Edge::Top => {
            if y < bubble.y {
                x >= bx && x <= br && y >= button.map_or(bubble.y, |r| r.y)
            } else {
                x >= bubble.x && x <= bubble.right() && y <= bubble.bottom()
            }
        }
        Edge::Bottom => {
            if y > bubble.bottom() {
                x >= bx && x <= br && y <= button.map_or(bubble.bottom(), |r| r.bottom())
            } else {
                x >= bubble.x && x <= bubble.right() && y >= bubble.y
            }
        }
    }
}

/// What in the bar opens a bubble while the pointer rests on it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum BarSpot {
    Tray,
    Power,
    Status(StatusPanel),
    Other,
    App,
    Folder,
}

/// Whether `runas` can work on this app id: it needs a file behind it, and
/// packaged (Store) apps have none.
fn can_run_as_admin(id: &str) -> bool {
    id.contains(":\\")
}

/// Whether the bar's app `app_id` (a lowercase program path, or
/// `shell:AppsFolder\<id>`) is the player Windows names `source` ("Spotify.exe",
/// "Chrome", a Store app's id).
pub(crate) fn plays_from(app_id: &str, source: &str) -> bool {
    let id = app_id.to_lowercase();
    let source = source.to_lowercase();
    if source.contains(['\\', '/']) {
        return id == source;
    }
    if id == format!("shell:appsfolder\\{source}") {
        return true;
    }
    // A Store app: the same package. Its window may be known by its program
    // path, where the version sits between the package's name and its
    // publisher (`…\windowsapps\spotifyab.spotifymusic_1.2.3_x64__zpdnek…\
    // spotify.exe`), or by the program's name alone.
    if let Some((family, app)) = source.split_once('!') {
        if id.contains(family) {
            return true;
        }
        if let Some((name, publisher)) = family.rsplit_once('_')
            && id.contains(&format!("{name}_"))
            && id.contains(&format!("__{publisher}"))
        {
            return true;
        }
        let leaf = id.rsplit(['\\', '/']).next().unwrap_or_default();
        return leaf.trim_end_matches(".exe") == app;
    }
    // A browser's web app when the player is the browser ("Brave" and
    // `shell:AppsFolder\Brave._crx_…`).
    if id.starts_with(&format!("shell:appsfolder\\{source}.")) {
        return true;
    }
    // A program: its file name, without ".exe"; a web app's id counts as
    // its browser's ("Brave._crx_…" plays in brave.exe).
    let leaf = id.rsplit(['\\', '/']).next().unwrap_or_default();
    let stem = |s: &str| s.split('.').next().unwrap_or_default().to_string();
    !leaf.is_empty() && stem(leaf) == stem(&source)
}

/// A session identifies an app, not an individual browser tab. Prefer a
/// window already showing the track, then one on the current desktop.
fn player_window(
    state: &SystemState,
    track: &media::Track,
    title: impl Fn(isize) -> String,
) -> Option<(usize, isize)> {
    let song = track.title.trim().to_lowercase();
    state
        .desktop_apps
        .iter()
        .enumerate()
        .flat_map(|(desktop, apps)| {
            apps.iter()
                .filter(|app| track.belongs_to(&app.app_id))
                .flat_map(move |app| app.windows.iter().map(move |&hwnd| (desktop, hwnd)))
        })
        .max_by_key(|&(desktop, hwnd)| {
            (
                !song.is_empty() && title(hwnd).to_lowercase().contains(&song),
                desktop == state.desktops.current,
                state
                    .active
                    .as_ref()
                    .is_some_and(|active| active.hwnd == hwnd),
            )
        })
}

/// The text on the clipboard, if any.
fn clipboard_text(owner: HWND) -> Option<String> {
    use windows::Win32::System::DataExchange::GetClipboardData;
    // SAFETY: The clipboard is opened and closed here; the block is only
    // read while locked.
    unsafe {
        OpenClipboard(Some(owner)).ok()?;
        let text = GetClipboardData(u32::from(CF_UNICODETEXT.0))
            .ok()
            .and_then(|data| {
                let block = windows::Win32::Foundation::HGLOBAL(data.0);
                let source = GlobalLock(block).cast::<u16>();
                if source.is_null() {
                    return None;
                }
                let mut len = 0;
                while *source.add(len) != 0 {
                    len += 1;
                }
                let text = String::from_utf16_lossy(std::slice::from_raw_parts(source, len));
                let _ = GlobalUnlock(block);
                Some(text)
            });
        let _ = CloseClipboard();
        text
    }
}

fn copy_to_clipboard(owner: HWND, text: &str) {
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: The global block is sized for the text and handed to the
    // clipboard, which then owns it.
    unsafe {
        if OpenClipboard(Some(owner)).is_err() {
            return;
        }
        let _ = EmptyClipboard();
        if let Ok(block) = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2) {
            let target = GlobalLock(block).cast::<u16>();
            if !target.is_null() {
                std::ptr::copy_nonoverlapping(wide.as_ptr(), target, wide.len());
                let _ = GlobalUnlock(block);
                let _ = SetClipboardData(u32::from(CF_UNICODETEXT.0), Some(HANDLE(block.0)));
            }
        }
        let _ = CloseClipboard();
    }
}

pub struct App {
    gpu: Gpu,
    control: HWND,
    /// Tells when the screens are turned on or off, and since when they are
    /// off: nothing is drawn meanwhile (see `rests_in_the_dark`).
    _displays: Option<norbanner_shell::power::DisplayWatch>,
    dark: Option<Instant>,
    screens: Vec<Screen>,
    /// Norbanner's desktop, one layer per screen (see `desk`).
    desks: Vec<crate::desktop::DesktopLayer>,
    /// The desktop is being edited.
    desk_editing: bool,
    /// How far each box is scrolled, by category key (not saved).
    fence_scroll: std::collections::BTreeMap<String, f32>,
    /// The notes widget being written in.
    desk_note: Option<usize>,
    /// The widget the editor's inspector shows.
    desk_focus: Option<usize>,
    /// The inspector: how far it is scrolled, its open list and how far
    /// that is.
    desk_panel_scroll: f32,
    desk_list: Option<crate::actions::DeskList>,
    desk_list_scroll: f32,
    /// The other mode's palette (light when the theme is dark, and the
    /// reverse), for widgets whose text sits right on the wallpaper.
    theme_other: Theme,
    /// What the Desktop folder holds, and when its folders last changed.
    desk_items: Vec<norbanner_shell::desktop_items::DesktopItem>,
    desk_items_stamp: Vec<Option<SystemTime>>,
    /// The selected desktop item, the last click on one (for double
    /// clicks) and an item being dragged.
    desk_selected: Vec<String>,
    /// A selection rectangle being drawn: its layer, corners, and what was
    /// selected before it.
    desk_band: Option<desk_icons::Band>,
    desk_click: Option<(Instant, String)>,
    desk_icon_drag: Option<desk_icons::IconDrag>,
    desk_fence_drag: Option<desk_icons::FenceDrag>,
    /// The item under the pointer and since when, and the one it left
    /// (for the hover effect to fade in and out).
    desk_hover: Option<(String, Instant)>,
    desk_hover_left: Option<(String, Instant)>,
    /// The desktop's animation timer runs, and how often.
    desk_anim: bool,
    desk_anim_ms: u32,
    /// When the drip liquid last moved on.
    drip_last: Option<Instant>,
    /// Follows Claude Code's logs between refreshes, on a worker.
    claude: Arc<std::sync::Mutex<norbanner_shell::claude_usage::Tracker>>,
    claude_busy: Arc<std::sync::atomic::AtomicBool>,
    config: Config,
    config_path: PathBuf,
    config_stamp: Option<SystemTime>,
    tokens: Tokens,
    theme: Theme,
    wallpaper_source: Option<u32>,
    /// Rejects wallpaper results from an older file change.
    wallpaper_generation: u64,
    /// Rejects logo results from an older configuration change.
    logo_generation: u64,
    /// The screen the wallpaper gallery was opened for, from its menu.
    wall_target: Option<u32>,
    /// Files to drag out of the shelf, once this event is handled.
    pub drag_out: Option<Vec<PathBuf>>,
    /// The desktop items those files are, when they come from there.
    carried_out: Option<desk_icons::IconDrag>,
    /// The unseen window that has the keyboard after a click on the desktop.
    desk_keys: Option<desk_icons::DeskKeys>,
    state: SystemState,
    launcher: LauncherState,
    session: SessionState,
    audio: Option<AudioWatch>,
    _network: Option<NetworkWatch>,
    _brightness: Option<norbanner_shell::power::BrightnessWatch>,
    /// When a brightness key may have been pressed: the sliders come out on
    /// the screen whose brightness turns out to have changed.
    brightness_key: Option<Instant>,
    bluetooth: Option<bluetooth::Monitor>,
    media: Option<media::Watch>,
    lyrics: Option<crate::lyrics::Fetcher>,
    /// Numbers the window pictures, for their image cache keys.
    preview_counter: u64,
    island_timer: Option<IslandTimer>,
    paused_since: Option<Instant>,
    /// Timing corrections the user made per song this session, in ms.
    lyrics_offsets: std::collections::HashMap<crate::lyrics::Song, i32>,
    /// The app Win+number last started and when: while it has no window
    /// yet, pressing again must not start it once more.
    app_key_launch: Option<(String, Instant)>,
    desktops_watch: Option<RegistryWatch>,
    desktop_switch: Option<workspaces::Pending>,
    desktop_tx: Option<Sender<workspaces::Request>>,
    desktop_dispatch: Option<Instant>,
    pending_group: Option<shell_launcher::PendingGroup>,
    focus_pending: bool,
    desktop_frame: Option<workspaces::SwitchTiming>,
    desktop_trace: Option<workspaces::SlideTrace>,
    /// `Control Panel\Desktop`, where Windows records the wallpaper however
    /// it is changed (Settings, slideshow, Spotlight, another app).
    wallpaper_watch: Option<RegistryWatch>,
    night_light_watch: Option<RegistryWatch>,
    /// Wallpaper Engine's folder, while it runs: its wallpaper decides the
    /// colours, and it changes without Windows' wallpaper changing.
    engine_watch: Option<FileWatch>,
    /// The wallpaper Wallpaper Engine showed when the colours were last
    /// made.
    engine_wallpaper: Option<PathBuf>,
    /// Dropping this sender signals the persistent `"bg-monitor"` thread to exit.
    _bg_monitor_stop: Option<Sender<()>>,
    #[cfg(not(feature = "game-safe"))]
    corners_pending: bool,
    projection_pending: bool,
    captured_at: Instant,
    /// The sound's analysis, while a song plays and something shows it.
    spectrum: Option<norbanner_shell::spectrum::Spectrum>,
    /// The pointer, and where the visualizer's eye looks on its way to it, in
    /// pixels of the whole desktop.
    eye_target: (f32, f32),
    eye_look: (f32, f32),
    /// The musical wallpaper moved in the last frame.
    wall_moved: bool,
    /// When the open dashboard was last redrawn for what moves in it.
    dashboard_tick: Instant,
    /// When the mouse last moved, when the pointer was last looked at, and
    /// whether a look is due shortly.
    pointer_seen: Instant,
    pointer_polled: Option<Instant>,
    pointer_timer: bool,
    /// Whether the pointer poll runs now.
    poll_running: bool,
    poll_interval_ms: u32,
    logo_running: bool,
    /// When to give back the memory that opening things took: a while after
    /// the last of them closed.
    rest_at: Option<Instant>,
    /// The next wallpaper read must not be skipped as unchanged.
    wallpaper_forced: bool,
    /// The wallpaper the colours and the glass were last made from: its
    /// path and when the file was written.
    wallpaper_stamp: Option<(PathBuf, Option<std::time::SystemTime>)>,
    window_desktops: Option<WindowDesktops>,
    tracker: WindowTracker,
    sampler: Sampler,
    hooks: Hooks,
    win_hooks: Vec<HWINEVENTHOOK>,
    /// Where Explorer moves its windows (see `watch_taskbar`).
    taskbar_hook: Option<HWINEVENTHOOK>,
    work_tx: Sender<Work>,
    work_rx: Receiver<Work>,
    brightness_tx: Option<Sender<(isize, Option<f32>)>>,
    /// When Settings last looked for a newer version in the background,
    /// and the version whose bubble the user closed.
    update_check: UpdateCheck,
    /// When the "updated" bubble came out.
    update_done: Option<Instant>,
    /// When a lost work-area reservation was last put back (at most every
    /// few seconds, so Windows and the shell never fight over it).
    reservation_repaired: Option<Instant>,
    /// When our windows were last fitted to the screens again.
    screens_repaired: Option<Instant>,
    /// When the reservation was put back lately, and until when putting it
    /// back is paused after a fight.
    reservation_repairs: Vec<Instant>,
    reservation_paused: Option<Instant>,
    /// Receives the notification area's icons while the shell replaces the
    /// taskbar, so the background apps bubble can press them.
    tray_host: Option<crate::tray_host::TrayHost>,
    /// Last `tray_host::revision()` applied to `self.state.tray`, and whether
    /// a background refresh worker is currently in flight.
    tray_revision: u64,
    tray_pending: bool,
    /// The screen whose window has the keyboard (launcher/session open).
    keyboard: Option<isize>,
    /// Whether media timeline updates are subscribed (only while a
    /// dashboard shows the progress arc).
    media_progress: bool,
    /// Apps pinned to Windows' taskbar: always in the bar, first.
    pins: Vec<norbanner_shell::pins::Pin>,
    /// The window in front before the launcher took the keyboard, for
    /// tools (clipboard history, emoji) that act on it.
    previous_front: isize,
    /// Looks left at the panel of Windows in front (see `TIMER_START`).
    start_checks: u8,
    /// The last app in front: opening, Start puts windows of its own there.
    last_app: isize,
    /// When the launcher took the place of Start (see `START_GRACE`).
    start_replaced: Option<Instant>,
    /// When the custom Super key was last tapped, for double-tap detection.
    super_tap_at: Option<Instant>,
    /// Last unhandled-hook `WM_HOTKEY(HOTKEY_SUPER)` timestamp to filter OS key-repeat.
    #[cfg(not(feature = "game-safe"))]
    super_hotkey_at: Option<Instant>,
    /// Screen index holding invisible foreground ownership while the custom
    /// Super key is held, so tap-on-release and chords keep `WM_HOTKEY`'s
    /// foreground grant without flashing any panel.
    super_armed: Option<usize>,
    /// Previous foreground window waiting for focus return once Alt is released.
    pending_focus_return: Option<(isize, Instant)>,
    /// Deadline of the custom Super tap-then-press leader window (`game-safe`).
    super_leader_until: Option<Instant>,
    /// True while waiting for `TIMER_SUPER_SINGLE_TAP` before opening launcher.
    super_single_tap_pending: bool,
    /// True while our window is invisibly holding focus for a custom Super hold
    /// in `game-safe` builds, awaiting either a `super+<key>` chord or `WM_KEYUP`.
    #[cfg(feature = "game-safe")]
    super_holding: bool,
    /// True once a chord fired during the current `game-safe` custom Super hold.
    #[cfg(feature = "game-safe")]
    super_hold_used: bool,
    /// The keyboard language just asked for, and the window it was asked of.
    language_asked: Option<(norbanner_shell::keyboard::Context, isize)>,
    /// When each app and window was first seen, so the bar keeps them in
    /// opening order instead of Windows' most-recently-used order.
    first_seen: std::collections::HashMap<String, u64>,
    window_seen: std::collections::HashMap<isize, u64>,
    seen_counter: u64,
    /// When the mixer's apps were last asked for, and whether the answer
    /// is still on its way.
    mixer_asked: Option<Instant>,
    mixer_pending: bool,
    /// Asks the mixer's worker to look again, or to change an app's level.
    mixer_tx: Option<Sender<MixerJob>>,
    /// The mixer's microphone test, while it runs.
    mic_test: Option<norbanner_shell::audio_devices::MicTest>,
    /// The session action waiting for the Game Over to end.
    after_overlay: Option<shell_session::Action>,
    /// When the Wi-Fi panel last asked for a scan.
    wifi_scanned: Option<Instant>,
    /// The weather error most recently written to the shell log.
    weather_error_logged: Option<String>,
    /// The Claude quota error most recently written to the shell log.
    claude_quota_error_logged: Option<String>,
    /// When the Bluetooth panel last looked.
    bluetooth_looked: Option<Instant>,
    pub quit: bool,
    /// Quitting because the graphics card went away: the guard brings the
    /// shell back.
    pub gpu_lost: bool,
    /// Quitting to go back to Windows: the taskbar is given back and File
    /// Explorer restarted on the way out.
    return_to_windows: bool,
    /// The app folder the launcher's `>folder` renames, when asked from
    /// its menu; a new folder otherwise.
    renaming_folder: Option<usize>,
    /// The animated wallpaper playing behind the desktop, if any.
    live: Option<Live>,
    /// The wallpapers some screens have of their own, by their number, and
    /// how many were read (their pictures' numbers).
    screen_walls: screen_walls::ScreenWalls,
    screen_wall_count: u32,
    /// Where what is dropped on a desktop will show once it is there.
    desk_landing: Option<desk_icons::Landing>,
    /// Something of another program is dragged over a desktop: its layer
    /// and the point, in logical pixels.
    desk_visitor: Option<(usize, (f32, f32))>,
    /// The launcher commands with a shortcut (id, keys), in the order they
    /// were registered, and the shortcuts Windows refused.
    shortcuts: Vec<(String, String)>,
    shortcuts_taken: Vec<String>,
    /// The picture being set in Windows now: shown before it answers.
    wall_setting: Option<PathBuf>,
    /// Since when the wallpaper's picture is being read.
    wall_reading: Option<Instant>,
    /// Whether liquid glass was on when the colours were last worked out.
    liquid: bool,
    /// When the music last redrew the frame and the bar.
    music_tick: Instant,
    notifications_watch: Option<Sender<()>>,
    notifications_generation: u64,
    notification_click: u32,
    /// Maps lowercase executable filename (`chrome.exe`) to its previously
    /// observed full `app_id`, used in `game-safe` without `OpenProcess`.
    known_exe_ids: HashMap<String, String>,
    #[cfg(feature = "game-safe")]
    dwm_previews: crate::previews::DwmPreviewHost,
    #[cfg(feature = "game-safe")]
    bounded_osd: crate::modules::osd::BoundedOsd,
    window_icon_tried: std::collections::HashSet<String>,
    #[cfg(feature = "game-safe")]
    game_paused: bool,
    #[cfg(feature = "game-safe")]
    raw_mouse_active: bool,
    last_poll_point: Option<(i32, i32)>,
    last_desk_poll_point: Option<(i32, i32)>,
}

/// Apps running in the background: preserves Windows 11's
/// `HKCU\Control Panel\NotifyIconSettings` order and friendly tooltip names
/// first (backfilling any missing icon from live `TrayHost` icons), then
/// appends any live icons not listed in the registry (all icons on Windows 10,
/// plus freshly started/updated apps on Windows 11).
fn running_tray_apps() -> Vec<norbanner_shell::tray_apps::TrayApp> {
    let mut apps = norbanner_shell::tray_apps::running();
    let mut by_path: std::collections::HashMap<String, usize> = apps
        .iter()
        .enumerate()
        .map(|(i, app)| (app.path.to_lowercase(), i))
        .collect();
    for live in crate::tray_host::running() {
        let key = live.path.to_lowercase();
        if let Some(&idx) = by_path.get(&key) {
            if apps[idx].icon.is_none() && live.icon.is_some() {
                apps[idx].icon = live.icon;
            }
        } else {
            by_path.insert(key, apps.len());
            apps.push(live);
        }
    }
    apps
}

impl App {
    /// `recovered`: the guard brings it back after a failure, so it returns
    /// quietly, without the intro over what the user was doing.
    pub fn new(recovered: bool) -> Result<Self> {
        let config_path = norbanner_config::default_path();
        let mascot_left = norbanner_config::retire_mascot(&config_path).unwrap_or_else(|error| {
            norbanner_shell::log::line(&format!("the mascot's widget stays saved: {error}"));
            false
        });
        let (config, error) = norbanner_config::load_or_default(&config_path);
        if let Some(error) = error {
            norbanner_shell::log::line(&format!("{error}; using defaults"));
        }
        strings::set_language(config.general.language);
        paint::with_cache(|cache| cache.set_fonts(&config.appearance.font));
        let gpu = Gpu::new()?;
        screen::register_class()?;
        // SAFETY: Registers the control class and creates its hidden
        // window; registered message ids are process-wide constants.
        let control = unsafe {
            let instance = GetModuleHandleW(None)?;
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(control_proc),
                hInstance: instance.into(),
                lpszClassName: shell_link::WINDOW_CLASS,
                ..Default::default()
            });
            TASKBAR_CREATED.store(
                RegisterWindowMessageW(w!("TaskbarCreated")),
                Ordering::Relaxed,
            );
            CONFIG_CHANGED.store(
                RegisterWindowMessageW(shell_link::CONFIG_CHANGED),
                Ordering::Relaxed,
            );
            CreateWindowExW(
                WS_EX_TOOLWINDOW,
                shell_link::WINDOW_CLASS,
                w!("Norbanner"),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(instance.into()),
                None,
            )
            .context("could not create the control window")?
        };
        let (work_tx, work_rx) = mpsc::channel();
        let tokens = Tokens::new(&config);
        let mut app = Self {
            gpu,
            control,
            screens: Vec::new(),
            desks: Vec::new(),
            desk_editing: false,
            fence_scroll: std::collections::BTreeMap::new(),
            desk_note: None,
            desk_focus: None,
            desk_panel_scroll: 0.0,
            desk_list: None,
            desk_list_scroll: 0.0,
            theme_other: Theme::default(),
            desk_items: Vec::new(),
            desk_items_stamp: Vec::new(),
            desk_selected: Vec::new(),
            desk_band: None,
            desk_click: None,
            desk_icon_drag: None,
            desk_fence_drag: None,
            desk_hover: None,
            desk_hover_left: None,
            desk_anim: false,
            desk_anim_ms: 0,
            drip_last: None,
            claude: Arc::default(),
            claude_busy: Arc::default(),
            tokens,
            theme: Theme::default(),
            wallpaper_source: None,
            wallpaper_generation: 0,
            logo_generation: 0,
            wall_target: None,
            drag_out: None,
            carried_out: None,
            desk_keys: None,
            state: SystemState {
                shelf: crate::shelf::Shelf::load(),
                inbox: crate::inbox::Inbox::load(crate::inbox::path()),
                ..Default::default()
            },
            launcher: LauncherState::default(),
            session: SessionState::default(),
            audio: AudioWatch::new(control.0 as isize, WM_AUDIO),
            _network: NetworkWatch::new(control.0 as isize, WM_NETWORK),
            _displays: norbanner_shell::power::DisplayWatch::new(control.0 as isize),
            dark: None,
            _brightness: norbanner_shell::power::BrightnessWatch::new(
                control.0 as isize,
                WM_BRIGHTNESS,
            ),
            brightness_key: None,
            bluetooth: bluetooth::Monitor::new(control.0 as isize, WM_BLUETOOTH).ok(),
            media: media::Watch::start(control, WM_MEDIA),
            lyrics: crate::lyrics::Fetcher::start(control, WM_LYRICS),
            lyrics_offsets: std::collections::HashMap::new(),
            desktop_switch: None,
            desktop_tx: None,
            desktop_dispatch: None,
            pending_group: None,
            focus_pending: false,
            desktop_frame: None,
            desktop_trace: None,
            app_key_launch: None,
            preview_counter: 0,
            island_timer: None,
            paused_since: None,
            desktops_watch: RegistryWatch::new(
                desktops::WATCH_KEY,
                true,
                control.0 as isize,
                WM_DESKTOPS,
            ),
            night_light_watch: RegistryWatch::new(
                norbanner_shell::night_light::WATCH_KEY,
                false,
                control.0 as isize,
                WM_NIGHT_LIGHT,
            ),
            wallpaper_watch: RegistryWatch::new(
                w!(r"Control Panel\Desktop"),
                false,
                control.0 as isize,
                WM_WALLPAPER,
            ),
            engine_watch: None,
            engine_wallpaper: None,
            _bg_monitor_stop: None,
            #[cfg(not(feature = "game-safe"))]
            corners_pending: false,
            projection_pending: false,
            captured_at: Instant::now(),
            spectrum: None,
            eye_target: (0.0, 0.0),
            eye_look: (0.0, 0.0),
            wall_moved: false,
            dashboard_tick: Instant::now(),
            pointer_seen: Instant::now(),
            pointer_polled: None,
            pointer_timer: false,
            poll_running: false,
            poll_interval_ms: 0,
            logo_running: false,
            rest_at: Some(Instant::now() + REST_AFTER),
            wallpaper_forced: false,
            wallpaper_stamp: wallpaper_stamp(),
            window_desktops: WindowDesktops::new(),
            tracker: WindowTracker::default(),
            sampler: Sampler::default(),
            hooks: Hooks::new(control),
            win_hooks: Vec::new(),
            taskbar_hook: None,
            work_tx,
            work_rx,
            brightness_tx: None,
            update_check: UpdateCheck::load(&update_check_path(&config_path)),
            update_done: None,
            reservation_repaired: None,
            screens_repaired: None,
            reservation_repairs: Vec::new(),
            reservation_paused: None,
            tray_host: None,
            tray_revision: 0,
            tray_pending: false,
            keyboard: None,
            media_progress: false,
            pins: Vec::new(),
            previous_front: 0,
            start_checks: 0,
            last_app: 0,
            start_replaced: None,
            super_tap_at: None,
            #[cfg(not(feature = "game-safe"))]
            super_hotkey_at: None,
            super_armed: None,
            pending_focus_return: None,
            super_leader_until: None,
            super_single_tap_pending: false,
            #[cfg(feature = "game-safe")]
            super_holding: false,
            #[cfg(feature = "game-safe")]
            super_hold_used: false,
            language_asked: None,
            first_seen: std::collections::HashMap::new(),
            window_seen: std::collections::HashMap::new(),
            seen_counter: 0,
            mixer_asked: None,
            mixer_pending: false,
            mixer_tx: None,
            mic_test: None,
            after_overlay: None,
            wifi_scanned: None,
            weather_error_logged: None,
            claude_quota_error_logged: None,
            bluetooth_looked: None,
            quit: false,
            gpu_lost: false,
            return_to_windows: false,
            renaming_folder: None,
            live: None,
            screen_walls: screen_walls::ScreenWalls::new(),
            screen_wall_count: 0,
            desk_landing: None,
            desk_visitor: None,
            shortcuts: Vec::new(),
            shortcuts_taken: Vec::new(),
            wall_setting: None,
            wall_reading: None,
            liquid: false,
            music_tick: Instant::now(),
            notifications_watch: None,
            notifications_generation: 0,
            notification_click: 0,
            known_exe_ids: HashMap::new(),
            #[cfg(feature = "game-safe")]
            dwm_previews: crate::previews::DwmPreviewHost::default(),
            #[cfg(feature = "game-safe")]
            bounded_osd: crate::modules::osd::BoundedOsd::default(),
            window_icon_tried: std::collections::HashSet::new(),
            #[cfg(feature = "game-safe")]
            game_paused: false,
            #[cfg(feature = "game-safe")]
            raw_mouse_active: false,
            last_poll_point: None,
            last_desk_poll_point: None,
            config_stamp: std::fs::metadata(&config_path)
                .and_then(|m| m.modified())
                .ok(),
            config_path,
            config,
        };
        app.state.started = Some(Instant::now());
        app.state.notifications = crate::notifications::Center::load(&app.config_path);
        app.configure_notifications();
        hotkeys::set_instant_workspaces(
            !app.config.bar.workspaces.windows_switch_animation && desktops::can_switch_directly(),
        );
        app.state.user_name = norbanner_shell::user::display_name();
        app.state.icons.start(control);
        app.install_win_events();
        app.configure_hotkeys();
        crate::flyouts::set_enabled(app.config.osd.enabled);
        hotkeys::set_volume_keys(app.config.osd.enabled && app.audio.is_some());
        hotkeys::set_number_desktops(app.config.launcher.win_numbers == "desktops");
        app.update_language_key();
        taskbar::set_off(app.config.general.taskbar_off);
        if app.config.general.replace_taskbar {
            taskbar::take_over();
            app.tray_host = crate::tray_host::TrayHost::start();
        }
        app.sync_screens()?;
        app.sync_desks();
        app.refresh_all();
        app.start_workers();
        app.recompute_theme();
        // SAFETY: Timers on our own window. The quick ones (the poll, the
        // avatar's beat) run only while needed: see `keep_polling`.
        unsafe {
            SetTimer(Some(control), TIMER_SECOND, 1000, None);
        }
        listen_to_mouse(control);
        #[cfg(feature = "game-safe")]
        {
            app.raw_mouse_active = !NO_RAW_MOUSE.load(Ordering::Relaxed);
        }
        app.reserve_space();
        // `SHAppBarMessage` inside `reserve_space` interacts with Explorer's
        // taskbar; re-assert our `Shell_TrayWnd` Z-order precedence afterward.
        if let Some(host) = &app.tray_host {
            host.keep_first();
        }
        // Notes live apart from their widgets; widgets' text joins them.
        app.state.notes = crate::notes::Notes::load();
        app.adopt_notes();
        app.request_shelf_thumbs();
        app.resume_update();
        // Wallpaper Engine, if it already runs, has the desktop's wallpaper.
        let engine = norbanner_shell::wallpaper::engine_showing();
        if engine.is_some() {
            app.engine_changed(engine);
        }
        // The intro covers the screens while everything else settles.
        if app.config.appearance.startup_animation && !recovered {
            app.state.overlay = Some(crate::modules::overlay::Overlay::star_play());
            crate::hotkeys::set_star_play(true);
        }
        let (tx, control) = (app.work_tx.clone(), app.control.0 as isize);
        norbanner_shell::launcher::off_thread("the plugins", move || {
            thread::sleep(SETTLED);
            norbanner_shell::plugins::start();
            if mascot_left {
                let _ = tx.send(Work::MascotLeft);
                wake(control);
            }
        });
        Ok(app)
    }

    fn install_win_events(&mut self) {
        let ranges = [
            (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
            (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
            (EVENT_OBJECT_CREATE, EVENT_OBJECT_HIDE),
            // Dragged somewhere, maybe another monitor.
            (EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZEEND),
            (EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_NAMECHANGE),
            (EVENT_OBJECT_REORDER, EVENT_OBJECT_REORDER),
        ];
        let _ = (EVENT_OBJECT_DESTROY, EVENT_OBJECT_SHOW);
        for (min, max) in ranges {
            // SAFETY: Out-of-context hooks call back on this thread's
            // message loop; removed in Drop.
            let hook = unsafe {
                SetWinEventHook(
                    min,
                    max,
                    None,
                    Some(win_event),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
                )
            };
            if !hook.is_invalid() {
                self.win_hooks.push(hook);
            }
        }
        self.watch_taskbar();
    }

    /// Listens to where Explorer moves its windows, to hide its taskbar again
    /// the moment it slides in. Only Explorer's: every program's would be a
    /// call for each step of each window. Again when Explorer restarts.
    fn watch_taskbar(&mut self) {
        if let Some(old) = self.taskbar_hook.take() {
            // SAFETY: Removes the hook set below.
            unsafe {
                let _ = UnhookWinEvent(old);
            }
        }
        let Some(explorer) = taskbar::explorer_pid() else {
            return;
        };
        // SAFETY: As in `install_win_events`; removed in Drop.
        let hook = unsafe {
            SetWinEventHook(
                EVENT_OBJECT_LOCATIONCHANGE,
                EVENT_OBJECT_LOCATIONCHANGE,
                None,
                Some(win_event),
                explorer,
                0,
                WINEVENT_OUTOFCONTEXT,
            )
        };
        self.taskbar_hook = (!hook.is_invalid()).then_some(hook);
    }

    fn start_workers(&mut self) {
        crate::pace::watch();
        let control = self.control.0 as isize;
        let notify = move || {
            // SAFETY: Posting to a possibly destroyed window is harmless.
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                    Some(HWND(control as *mut _)),
                    WM_WORKER,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        };
        self.desktop_tx = workspaces::start_switcher(self.work_tx.clone(), notify);
        self.load_backdrop(self.wallpaper_generation);
        // Apps, the account picture and the logo, once.
        let tx = self.work_tx.clone();
        let logo_path = self.config.bar.logo.clone();
        let logo_covers = self.config.bar.logo_covers();
        let logo_generation = self.logo_generation;
        let own_pins = self.config.bar.pins.clone();
        let _ = thread::Builder::new()
            .name("catalogue".into())
            .spawn(move || {
                // SAFETY: COM for this worker thread only.
                let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
                if let Some(logo) = load_logo(&logo_path, logo_covers) {
                    let _ = tx.send(Work::Logo(logo_generation, logo));
                }
                if let Some(avatar) = norbanner_shell::user::picture()
                    .and_then(|p| norbanner_shell::wallpaper::thumbnail(&p, 160))
                {
                    let _ = tx.send(Work::Avatar(avatar));
                }
                notify();
                crate::pace::in_background();
                let apps = norbanner_shell::apps::list();
                // The bar's own pins once it has them, else the taskbar's.
                let pins = match &own_pins {
                    Some(ids) => norbanner_shell::pins::configured(ids),
                    None => norbanner_shell::pins::taskbar(&apps),
                };
                let used = norbanner_shell::userassist::scores(&apps);
                let _ = tx.send(Work::Apps(apps, pins, used));
                notify();
            });
        // Brightness over DDC/CI is slow: one worker owns it.
        let (btx, brx) = mpsc::channel::<(isize, Option<f32>)>();
        let tx = self.work_tx.clone();
        let monitors: Vec<isize> = self.screens.iter().map(|s| s.monitor).collect();
        let spawned = thread::Builder::new()
            .name("brightness".into())
            .spawn(move || {
                for monitor in monitors {
                    if let Some(value) = norbanner_shell::brightness::get(monitor) {
                        let _ = tx.send(Work::Brightness(monitor, value));
                        notify();
                    }
                }
                while let Ok(first) = brx.recv() {
                    // Only the latest request of each kind per screen in a
                    // burst matters: a drag's last value, one read per
                    // screen (all of them are asked at once).
                    let mut burst = vec![first];
                    while let Ok(next) = brx.try_recv() {
                        burst.retain(|&(monitor, request): &(isize, Option<f32>)| {
                            monitor != next.0 || request.is_some() != next.1.is_some()
                        });
                        burst.push(next);
                    }
                    for (monitor, request) in burst {
                        match request {
                            Some(value) => {
                                norbanner_shell::brightness::set(monitor, value);
                            }
                            None => {
                                if let Some(value) = norbanner_shell::brightness::get(monitor) {
                                    let _ = tx.send(Work::Brightness(monitor, value));
                                    notify();
                                }
                            }
                        }
                    }
                }
            });
        if spawned.is_ok() {
            self.brightness_tx = Some(btx);
        }
        // The volume mixer: one worker owns its audio sessions, so a drag
        // never waits on COM in the UI thread nor starts a thread per look.
        let (mtx, mrx) = mpsc::channel::<MixerJob>();
        let tx = self.work_tx.clone();
        let control = self.control.0 as isize;
        let spawned = thread::Builder::new().name("mixer".into()).spawn(move || {
            // SAFETY: COM for this worker thread only.
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            let mut mixer = norbanner_shell::mixer::MixerControl::new();
            while let Ok(first) = mrx.recv() {
                // Everything already waiting goes in the same batch. A drag
                // can send many levels; only the last one matters.
                let mut batch = vec![first];
                while let Ok(next) = mrx.try_recv() {
                    batch.push(next);
                }
                let mut levels: HashMap<String, f32> = HashMap::new();
                let mut mutes: HashMap<String, bool> = HashMap::new();
                let mut refresh = false;
                for job in batch {
                    match job {
                        MixerJob::Refresh => refresh = true,
                        MixerJob::SetLevel(path, level) => {
                            levels.insert(path, level);
                        }
                        MixerJob::SetMute(path, muted) => {
                            mutes.insert(path, muted);
                        }
                    }
                }
                // Levels first: setting one above zero unmutes it, then the
                // newest explicit mute (if any) has the last word.
                for (path, level) in &levels {
                    mixer.set_level(path, *level);
                }
                for (path, muted) in &mutes {
                    mixer.set_mute(path, *muted);
                }
                if refresh {
                    use norbanner_shell::audio_devices::{Flow, list};
                    let _ = tx.send(Work::Mixer(mixer.apps()));
                    let _ = tx.send(Work::AudioDevices(list(Flow::Output), list(Flow::Input)));
                    // SAFETY: Posting to a possibly destroyed window is harmless.
                    unsafe {
                        let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                            Some(HWND(control as *mut _)),
                            WM_WORKER,
                            WPARAM(0),
                            LPARAM(0),
                        );
                    }
                }
            }
        });
        if spawned.is_ok() {
            self.mixer_tx = Some(mtx);
        }

        // One persistent low-priority background monitor thread for Wallpaper
        // Engine (and active anti-cheat detection in `game-safe`), sharing a
        // single ToolHelp snapshot and waking the UI thread ONLY on changes.
        let (stop_tx, stop_rx) = mpsc::channel::<()>();
        let tx = self.work_tx.clone();
        let control = self.control.0 as isize;
        let initial_engine = self.state.engine;
        let bg_spawned = thread::Builder::new().name("bg-monitor".into()).spawn(move || {
            crate::pace::in_background();
            #[cfg(feature = "game-safe")]
            let mut last_ac: Option<bool> = None;
            let mut last_engine_active: Option<bool> = Some(initial_engine);
            loop {
                match stop_rx.recv_timeout(ENGINE_CHECK) {
                    Ok(()) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                }
                let mut woke = false;
                #[cfg(feature = "game-safe")]
                let folder = {
                    let (active, engine_pid) = tracker::probe_anti_cheat_and_engine();
                    if last_ac != Some(active) {
                        last_ac = Some(active);
                        let _ = tx.send(Work::AntiCheat(active));
                        woke = true;
                    }
                    norbanner_shell::wallpaper::engine_showing_for_pid(engine_pid, active)
                };
                #[cfg(not(feature = "game-safe"))]
                let folder = norbanner_shell::wallpaper::engine_showing();

                let active = folder.is_some();
                if last_engine_active != Some(active) {
                    last_engine_active = Some(active);
                    let _ = tx.send(Work::Engine(folder));
                    woke = true;
                }
                if woke {
                    wake(control);
                }
            }
        });
        if bg_spawned.is_ok() {
            self._bg_monitor_stop = Some(stop_tx);
        }
    }

    /// Follows a new wallpaper: the colours (when they come from it) and the
    /// launcher's glass are made again from it. Unless `force`, does nothing
    /// when the wallpaper file is the same as last time.
    fn wallpaper_changed(&mut self, force: bool) {
        // The picture being set is already on its way.
        if self.wall_setting.is_some() {
            return;
        }
        let stamp = wallpaper_stamp();
        // Wallpaper Engine's choice too: it rewrites its settings file for
        // many reasons, and only a new wallpaper there counts.
        let engine = if self.state.engine {
            norbanner_shell::wallpaper::engine()
        } else {
            None
        };
        let engine_same = engine == self.engine_wallpaper;
        if stamp == self.wallpaper_stamp && engine_same && !force {
            return;
        }
        self.engine_wallpaper = engine;
        self.wallpaper_stamp = stamp;
        self.read_wallpaper();
    }

    /// Reads the wallpaper again. The picture and the colours shown stay
    /// until the new ones are ready.
    fn read_wallpaper(&mut self) {
        self.wallpaper_generation = self.wallpaper_generation.wrapping_add(1);
        self.wall_reading = Some(Instant::now());
        self.load_backdrop(self.wallpaper_generation);
    }

    /// Reads the wallpaper once, off the UI thread, for all that needs it:
    /// the desktop and the lens (sharp), the frosted glass (blurred) and the
    /// theme (its colours).
    fn load_backdrop(&self, generation: u64) {
        let tx = self.work_tx.clone();
        let control = self.control.0 as isize;
        // The desktop shows the wallpaper itself, at the largest screen's
        // size - and the liquid glass lens needs it sharp even when a
        // wallpaper program draws its own.
        let needed = self.config.desktop.enabled || self.config.theme.liquid_glass;
        let full_side = needed.then(|| {
            self.screens
                .iter()
                .map(|s| (s.rect.right - s.rect.left).max(s.rect.bottom - s.rect.top))
                .max()
                .unwrap_or(1920)
                .max(640) as u32
        });
        // The screen itself is the source when the desktop does not paint
        // the wallpaper: a wallpaper program draws its own picture, and a
        // preview can look nothing like it.
        let from_screen = self.samples_screen();
        let rect = self
            .screens
            .iter()
            .find(|s| s.rect.left == 0 && s.rect.top == 0)
            .or(self.screens.first())
            .map_or(windows::Win32::Foundation::RECT::default(), |s| s.rect);
        // Our own layers, out of the way while the screen is captured.
        let files = self.wallpaper_files();
        let layers: Vec<isize> = if from_screen {
            self.desks.iter().map(|desk| desk.hwnd.0 as isize).collect()
        } else {
            Vec::new()
        };
        let _ = thread::Builder::new()
            .name("backdrop".into())
            .spawn(move || {
                // SAFETY: COM for this worker thread only.
                let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
                use norbanner_shell::wallpaper;
                let sharp = if from_screen {
                    // A game in front is not what is behind the card: keep
                    // the last picture instead of photographing it.
                    if full_screen_app() {
                        return;
                    }
                    let layers = HiddenLayers::hide(layers);
                    std::thread::sleep(Duration::from_millis(120));
                    // The capture is of this rect: scale it to its own
                    // size, not the largest monitor's.
                    let side = (rect.right - rect.left)
                        .max(rect.bottom - rect.top)
                        .max(640) as u32;
                    let captured = wallpaper::capture(rect, side);
                    drop(layers);
                    captured
                } else {
                    // A file that cannot be read (a scene of Wallpaper
                    // Engine's, a damaged one) leaves its place to the next.
                    files().iter().find_map(|path| match full_side {
                        Some(side) => wallpaper::full(path, side),
                        None => wallpaper::thumbnail(path, 360),
                    })
                };
                let glass = sharp.map(|sharp| {
                    let small = crate::backdrop::shrink(&sharp, 360);
                    let colours = crate::backdrop::shrink(&small, 128);
                    let pixels = wallpaper::pixels_of(&colours);
                    if let Some(source) = norbanner_theme::source_from_pixels(&pixels) {
                        let _ = tx.send(Work::Theme(generation, source));
                    }
                    if from_screen || full_side.is_some() {
                        let _ = tx.send(Work::Wallpaper(generation, sharp));
                    }
                    wake(control);
                    small
                });
                let Some(mut image) = glass else {
                    return;
                };
                let radius = (image.width.max(image.height) / 30).max(2) as usize;
                crate::backdrop::blur(&mut image, radius);
                let _ = tx.send(Work::Backdrop(generation, image));
                wake(control);
            });
    }

    /// Rebuilds the colour scheme from the configured source.
    fn recompute_theme(&mut self) {
        let dark = self.is_dark();
        let variant = Variant::ALL
            .into_iter()
            .find(|v| v.id() == self.config.theme.variant)
            .unwrap_or_default();
        let source = match self.config.theme.source {
            // Read with the wallpaper's picture, whatever the source is.
            SchemeSource::Wallpaper => self.wallpaper_source,
            SchemeSource::Accent => system::accent_color()
                .map(|[r, g, b]| (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b)),
            SchemeSource::Custom => norbanner_config::parse_hex(&self.config.theme.source_color),
        }
        .unwrap_or(norbanner_theme::DEFAULT_SOURCE);
        let picked = &self.config.theme;
        let custom = if picked.source == SchemeSource::Custom {
            norbanner_theme::Custom {
                primary: norbanner_config::parse_hex(&picked.source_color),
                secondary: norbanner_config::parse_hex(&picked.custom_secondary),
                tertiary: norbanner_config::parse_hex(&picked.custom_tertiary),
                surface: norbanner_config::parse_hex(&picked.custom_surface),
                text: norbanner_config::parse_hex(&picked.custom_text),
            }
        } else {
            norbanner_theme::Custom::default()
        };
        // The opposite theme is for what needs the other contrast: it takes
        // the accents, not the background and its text.
        let accents = norbanner_theme::Custom {
            surface: None,
            text: None,
            ..custom
        };
        self.theme = Theme::from_source(source, dark, variant).customized(&custom);
        self.theme_other =
            Theme::from_source(source, !self.theme.dark, variant).customized(&accents);
        if self.config.theme.liquid_glass {
            self.theme = self.theme.liquid(&custom);
            self.theme_other = self.theme_other.liquid(&accents);
        }
        crate::look::publish(&self.theme, &self.config.appearance);
        // The glass bends the sharp wallpaper, which is otherwise loaded
        // only for Norbanner's own desktop.
        if self.config.theme.liquid_glass != self.liquid {
            self.liquid = self.config.theme.liquid_glass;
            if self.liquid && self.state.wallpaper.is_none() {
                self.load_backdrop(self.wallpaper_generation);
            }
        }
        self.mark_all_dirty();
    }

    fn mark_all_dirty(&mut self) {
        self.mark_screens_dirty();
        self.mark_desks_dirty();
    }

    /// The bar and its panels live on separate surfaces from desktop widgets.
    // A changed selection or title only affects the edge strips. Preserve
    // any full invalidation already requested by a panel or layout change.
    fn request_bar_frame(&mut self) {
        for screen in &mut self.screens {
            screen.invalidate_bar();
            screen.tick = true;
        }
    }

    /// Requests an edge-strip frame for bar-only hover/press updates while
    /// preserving full redraws whenever a panel, drag, or overlay is active.
    fn touch_hit(screen: &mut Screen, full: bool) {
        if full || screen.panel_wanted() || screen.covered {
            screen.dirty = true;
        } else {
            screen.invalidate_bar();
            screen.tick = true;
        }
    }

    fn mark_screens_dirty(&mut self) {
        for screen in &mut self.screens {
            screen.dirty = true;
        }
    }
    /// Creates, moves or removes screens to match the monitors.
    fn sync_screens(&mut self) -> Result<()> {
        let monitors = monitors();
        let rects: Vec<RECT> = monitors.iter().map(displays::Monitor::rect).collect();
        let keyboard_removed = self.keyboard.is_some_and(|id| {
            self.screens.iter().any(|screen| {
                screen.id() == id && !monitors.iter().any(|monitor| monitor.key == screen.monitor)
            })
        });
        self.screens
            .retain(|s| monitors.iter().any(|m| m.key == s.monitor));
        // Guard against stale screen indices or orphaned bounded OSD after hotplug.
        self.super_armed = None;
        #[cfg(feature = "game-safe")]
        if let Some(mon) = self.bounded_osd.active_monitor()
            && !self.screens.iter().any(|s| s.monitor == mon)
        {
            self.bounded_osd.hide();
        }
        if keyboard_removed {
            self.close_keyboard_drawers();
        }
        for monitor in monitors {
            let (rect, scale) = (monitor.rect(), monitor.scale);
            if let Some(screen) = self.screens.iter_mut().find(|s| s.monitor == monitor.key) {
                screen.monitor_id.clone_from(&monitor.id);
                screen.primary = monitor.primary;
                if screen.rect != rect
                    || (screen.scale - scale).abs() > f32::EPSILON
                    || screen::out_of_place(screen.hwnd, rect)
                {
                    log_screen(rect, scale);
                    screen.relocate(&self.gpu, rect, scale)?;
                }
            } else {
                log_screen(rect, scale);
                let mut screen = Screen::new(&self.gpu, monitor.key, rect, scale)?;
                screen.monitor_id = monitor.id;
                screen.primary = monitor.primary;
                self.screens.push(screen);
            }
        }
        // Which edges another monitor continues past.
        for screen in &mut self.screens {
            let r = screen.rect;
            let overlaps_v = |o: &RECT| o.top < r.bottom && o.bottom > r.top;
            let overlaps_h = |o: &RECT| o.left < r.right && o.right > r.left;
            screen.right_shared = rects.iter().any(|o| o.left == r.right && overlaps_v(o));
            screen.left_shared = rects.iter().any(|o| o.right == r.left && overlaps_v(o));
            screen.top_shared = rects.iter().any(|o| o.bottom == r.top && overlaps_h(o));
            screen.bottom_shared = rects.iter().any(|o| o.top == r.bottom && overlaps_h(o));
        }
        self.state.monitors = numbered(self.screens.iter().map(|s| s.monitor));
        self.apply_bar_monitors();
        Ok(())
    }

    /// Fits everything to the monitors as they are now.
    fn follow_displays(&mut self) {
        let synced = self.sync_screens();
        self.sync_desks();
        if let Err(error) = synced {
            norbanner_shell::log::line(&format!("could not follow the displays: {error:#}"));
        }
        self.reserve_space();
        self.mark_all_dirty();
    }

    /// The screens are on: everything is drawn again, over the monitors as
    /// they are now.
    fn lights_on(&mut self) {
        let Some(since) = self.dark.take() else {
            return;
        };
        norbanner_shell::log::line(&format!(
            "the screens were off for {} s; drawing again",
            since.elapsed().as_secs()
        ));
        self.repair_screens();
        self.mark_all_dirty();
    }

    /// Whether to draw nothing because the screens are off: frames nobody
    /// sees would only pile up for when they come back. What has to end by
    /// itself (the goodbye before shutting down) goes on.
    fn rests_in_the_dark(&self) -> bool {
        self.dark.is_some()
            && self.state.overlay.is_none()
            && self.after_overlay.is_none()
            && self.state.confirm_power.is_none()
    }

    /// Puts our windows back over their whole monitors if Windows moved or
    /// resized them, or changed a monitor, without a word (waking up, a
    /// display plugged in, a new scale).
    fn repair_screens(&mut self) {
        if self
            .screens_repaired
            .is_some_and(|at| at.elapsed() < Duration::from_secs(5))
        {
            return;
        }
        let monitors = monitors();
        let fits = monitors.len() == self.screens.len()
            && monitors.iter().all(|m| {
                self.screens.iter().any(|s| {
                    s.monitor == m.key
                        && s.rect == m.rect()
                        && (s.scale - m.scale).abs() <= f32::EPSILON
                        && !screen::out_of_place(s.hwnd, m.rect())
                })
            })
            && self
                .desks
                .iter()
                .all(|d| !screen::out_of_place(d.hwnd, d.rect));
        if fits {
            return;
        }
        self.screens_repaired = Some(Instant::now());
        norbanner_shell::log::line("our windows no longer fit the screens; fitting them again");
        self.follow_displays();
    }

    /// Applies `bar.monitors` to the screens: which ones draw, hit-test and
    /// reserve the bar. Returns whether any screen changed.
    fn apply_bar_monitors(&mut self) -> bool {
        let monitors: Vec<(&str, bool)> = self
            .screens
            .iter()
            .map(|s| (s.monitor_id.as_str(), s.primary))
            .collect();
        let shown = self.config.bar.monitors.visible(&monitors);
        let mut changed = false;
        for (screen, &show) in self.screens.iter_mut().zip(&shown) {
            if screen.show_bar != show {
                screen.show_bar = show;
                screen.dirty = true;
                changed = true;
            }
            if !show {
                screen.bar_hovered = false;
                screen.bar_state.clear();
                if screen.bar_drop.is_some() || screen.desk_ghost.is_some() {
                    screen.bar_drop = None;
                    screen.desk_ghost = None;
                    screen.dirty = true;
                }
            }
        }
        if changed {
            self.mark_desks_dirty();
        }
        changed
    }

    /// Whether the screen at `monitor` shows the bar.
    fn screen_shows_bar(&self, monitor: isize) -> bool {
        self.screens
            .iter()
            .find(|s| s.monitor == monitor)
            .is_some_and(|s| s.show_bar)
    }

    /// Keeps maximized windows inside the frame.
    fn reserve_space(&mut self) {
        self.reserve_space_with(false);
    }

    /// Reserves the bar and frame along every monitor's edges (its work area), or
    /// releases them when `general.reserveSpace` is off.
    fn reserve_space_with(&mut self, force: bool) {
        let enabled = self.config.general.reserve_space;
        let border = self.config.frame_depth();
        for screen in &mut self.screens {
            let s = screen.scale;
            let px = |v: f32| screen::edge_px(v, s);
            let reserve = enabled.then(|| {
                if self.config.bar.gnome() {
                    let hides = screen.show_bar && !self.config.bar.persistent;
                    let top = if screen.show_bar && self.config.bar.persistent {
                        bar::gnome_top_bar_height(&self.config, s)
                    } else if hides {
                        1.0 / s
                    } else {
                        0.0
                    };
                    let bottom = if screen.show_bar
                        && !self.config.bar.gnome_dock_auto_hide
                        && self.config.bar.gnome_dock_reserve
                    {
                        bar::gnome_dock_height(&self.config, s)
                    } else {
                        0.0
                    };
                    Reserve {
                        left: 0,
                        top: px(top),
                        right: 0,
                        bottom: px(bottom),
                    }
                } else {
                    let bar = if screen.show_bar && self.config.bar.persistent {
                        bar::width_for(&self.config, s)
                    } else {
                        border
                    };
                    // A bar that hides keeps at least a line of its edge: a maximized
                    // window over all of the screen passes for a full-screen app, and
                    // the bar would never come out over it.
                    let hides = screen.show_bar && !self.config.bar.persistent;
                    let bar = if hides { bar.max(1.0 / s) } else { bar };
                    Reserve {
                        left: px(match self.config.bar.side {
                            Side::Left => bar,
                            _ => border,
                        }),
                        top: px(match self.config.bar.side {
                            Side::Top => bar,
                            _ => border,
                        }),
                        right: px(match self.config.bar.side {
                            Side::Right => bar,
                            _ => border,
                        }),
                        bottom: px(match self.config.bar.side {
                            Side::Bottom => bar,
                            _ => border,
                        }),
                    }
                }
            });
            screen.exclusive.set(screen.rect, reserve, force);
        }
    }

    /// Puts the bar's and frame's reservation back on screens where Windows
    /// dropped it, and lays the desktop out again inside it.
    fn repair_reservation(&mut self) {
        // Setting the work area is cheap, so it goes back almost at once;
        // but a program that keeps resetting it gets its way for a minute
        // rather than a fight.
        let now = Instant::now();
        if !self.config.general.reserve_space
            || self
                .reservation_repaired
                .is_some_and(|at| at.elapsed() < Duration::from_secs(1))
            || self.reservation_paused.is_some_and(|until| now < until)
        {
            return;
        }
        let lost: Vec<usize> = (0..self.screens.len())
            .filter(|&i| !self.screens[i].exclusive.holds())
            .collect();
        if lost.is_empty() {
            return;
        }
        norbanner_shell::log::line(&format!(
            "Windows dropped the space reserved for the bar on {} screen(s); reserving it again",
            lost.len()
        ));
        self.reservation_repaired = Some(now);
        self.reservation_repairs
            .retain(|at| now.duration_since(*at) < Duration::from_secs(30));
        self.reservation_repairs.push(now);
        if self.reservation_repairs.len() > 6 {
            norbanner_shell::log::line(
                "another program keeps resetting the work area; leaving it for a minute",
            );
            self.reservation_repairs.clear();
            self.reservation_paused = Some(now + Duration::from_secs(60));
            return;
        }
        self.reserve_space_with(true);
        for desk in &mut self.desks {
            desk.dirty = true;
        }
    }

    fn refresh_all(&mut self) {
        self.state.clock = Clock::now();
        self.state.battery = system::battery();
        self.state.network = Some(norbanner_shell::status::network());
        self.state.bluetooth = self.bluetooth.as_ref().map(bluetooth::Monitor::is_on);
        self.state.volume = self.audio.as_mut().and_then(AudioWatch::volume);
        self.state.media = self.media.as_ref().and_then(media::Watch::snapshot);
        self.update_ambient();
        self.refresh_keyboard();
        self.refresh_lock_keys();
        self.state.desktops = desktops::read();
        self.refresh_desktop_apps();
        self.refresh_active();
    }

    fn refresh_lock_keys(&mut self) {
        let before = (self.state.caps_lock, self.state.num_lock);
        // SAFETY: Read-only key state.
        unsafe {
            self.state.caps_lock = GetKeyState(i32::from(VK_CAPITAL.0)) & 1 != 0;
            self.state.num_lock = GetKeyState(i32::from(VK_NUMLOCK.0)) & 1 != 0;
        }
        if before != (self.state.caps_lock, self.state.num_lock) {
            self.mark_screens_dirty();
        }
    }

    fn resolve_safe_app_id(&mut self, app_id: String) -> String {
        if (app_id.contains('\\') || app_id.contains('/'))
            && app_id.to_ascii_lowercase().ends_with(".exe")
            && let Some(leaf) = app_id.rsplit(['\\', '/']).next()
        {
            self.known_exe_ids
                .insert(leaf.to_ascii_lowercase(), app_id.clone());
            return app_id;
        }
        #[cfg(feature = "game-safe")]
        if !app_id.contains('\\')
            && !app_id.contains('/')
            && !app_id.starts_with("shell:")
            && !app_id.starts_with("protected:")
            && let Some(matched) = match_exe_to_app_id(
                &app_id,
                &self.known_exe_ids,
                self.state.pinned_apps.iter().map(|p| p.id.as_str()),
                &self.state.apps,
            )
        {
            return matched;
        }
        app_id
    }

    fn refresh_desktop_apps(&mut self) {
        let count = self.state.desktops.list.len();
        let previous_shared = self.state.shared_windows.clone();
        let previous_pins = self.state.pinned_apps.clone();
        let previous_monitors = self.state.window_monitors.clone();
        let mut apps: Vec<Vec<DesktopApp>> = vec![Vec::new(); count];
        self.state.shared_windows.clear();
        for window in self.tracker.list_with_workspaces(true) {
            if tracker::is_empty_frame(window.hwnd)
                && self
                    .window_desktops
                    .as_ref()
                    .is_none_or(|d| d.is_on_current(window.hwnd))
            {
                continue;
            }
            let resolved_id = self.resolve_safe_app_id(window.app_id);
            let index = self
                .window_desktops
                .as_ref()
                .and_then(|d| d.desktop_of(window.hwnd))
                .and_then(|id| {
                    if desktops::is_shared(id) {
                        self.state.shared_windows.insert(window.hwnd);
                        Some(0)
                    } else {
                        self.state.desktops.list.iter().position(|d| d.id == id)
                    }
                })
                .unwrap_or(self.state.desktops.current);
            let Some(list) = apps.get_mut(index) else {
                continue;
            };
            match list.iter_mut().find(|app| app.app_id == resolved_id) {
                Some(app) => app.windows.push(window.hwnd),
                None => list.push(DesktopApp {
                    app_id: resolved_id,
                    windows: vec![window.hwnd],
                    ..Default::default()
                }),
            }
        }
        // Stable order: apps (and each app's windows) where they first
        // appeared; switching between them never reshuffles the bar.
        let mut alive_apps = std::collections::HashSet::new();
        let mut alive_windows = std::collections::HashSet::new();
        for list in &mut apps {
            for app in list.iter_mut() {
                alive_apps.insert(app.app_id.clone());
                for &hwnd in &app.windows {
                    alive_windows.insert(hwnd);
                    if !self.window_seen.contains_key(&hwnd) {
                        self.seen_counter += 1;
                        self.window_seen.insert(hwnd, self.seen_counter);
                    }
                }
                if !self.first_seen.contains_key(&app.app_id) {
                    self.seen_counter += 1;
                    self.first_seen
                        .insert(app.app_id.clone(), self.seen_counter);
                }
                app.windows
                    .sort_by_key(|hwnd| self.window_seen.get(hwnd).copied().unwrap_or(u64::MAX));
            }
            list.sort_by_key(|app| {
                self.first_seen
                    .get(&app.app_id)
                    .copied()
                    .unwrap_or(u64::MAX)
            });
        }
        // Forget what closed, so an app reopened later goes to the end.
        self.first_seen.retain(|id, _| alive_apps.contains(id));
        self.window_seen
            .retain(|hwnd, _| alive_windows.contains(hwnd));
        #[cfg(feature = "game-safe")]
        self.window_icon_tried.retain(|id| alive_apps.contains(id));
        let previous_apps = std::mem::replace(&mut self.state.desktop_apps, apps);
        self.refresh_pinned_apps();
        #[cfg_attr(not(feature = "game-safe"), allow(unused_mut))]
        let mut new_icon = false;
        for list in &self.state.desktop_apps {
            for app in list {
                let _ = self.state.icons.get(&app.app_id);
                #[cfg(feature = "game-safe")]
                if !app.app_id.contains('\\')
                    && !app.app_id.contains('/')
                    && !app.app_id.starts_with("shell:")
                    && !self.state.icons.has(&app.app_id)
                    && let Some(&hwnd) = app.windows.first()
                    && self.window_icon_tried.insert(app.app_id.clone())
                    && let Some(icon) = norbanner_shell::icons::window_icon(hwnd)
                {
                    let name = tracker::title(hwnd);
                    self.state.icons.insert_fallback(&app.app_id, icon, name);
                    new_icon = true;
                }
            }
        }
        for pin in &self.state.pinned_apps {
            let _ = self.state.icons.get(&pin.id);
        }
        self.state.window_monitors = self.window_monitors();
        self.sync_window_panels(&previous_apps);
        if self.state.desktop_apps != previous_apps
            || self.state.pinned_apps != previous_pins
            || self.state.shared_windows != previous_shared
            || self.state.window_monitors != previous_monitors
            || new_icon
        {
            self.mark_screens_dirty();
        }
    }

    fn refresh_pinned_apps(&mut self) {
        let pills = self.config.bar.workspaces.pills();
        let homes: Vec<_> = self
            .pins
            .iter()
            .map(|pin| {
                if pills {
                    self.pin_home(pin)
                } else {
                    self.state.desktops.current
                }
            })
            .collect();
        for (index, apps) in self.state.desktop_apps.iter_mut().enumerate() {
            for app in apps {
                app.pinned = self
                    .pins
                    .iter()
                    .zip(&homes)
                    .any(|(pin, home)| (!pills || *home == index) && pin.owns(&app.app_id));
            }
        }
        let apps = &self.state.desktop_apps;
        self.state.pinned_apps = self
            .pins
            .iter()
            .zip(homes)
            .map(|(pin, home)| {
                let windows_on = |desktop: usize| {
                    apps.get(desktop)?
                        .iter()
                        .find(|app| pin.owns(&app.app_id))
                        .map(|app| (desktop, app.windows.clone()))
                };
                let (desktop, windows) = windows_on(home)
                    .or_else(|| {
                        if pills {
                            None
                        } else {
                            (0..apps.len()).find_map(windows_on)
                        }
                    })
                    .unwrap_or((home, Vec::new()));
                crate::state::PinnedApp {
                    id: pin.id.clone(),
                    desktop,
                    windows,
                    elsewhere: Vec::new(),
                }
            })
            .collect();
    }

    /// The monitor each app window is on now. A minimized one is on none: it
    /// stays where it was last seen, or where it will come back.
    fn window_monitors(&self) -> HashMap<isize, isize> {
        use windows::Win32::Graphics::Gdi::{
            MONITOR_DEFAULTTONEAREST, MonitorFromRect, MonitorFromWindow,
        };
        let known = |monitor: &isize| self.state.monitors.iter().any(|(m, _)| m == monitor);
        let windows = self.state.desktop_apps.iter().flatten();
        windows
            .flat_map(|app| app.windows.iter().copied())
            .filter_map(|key| {
                let hwnd = HWND(key as *mut _);
                // SAFETY: Read-only queries; a closed window has no monitor.
                let monitor = unsafe {
                    if windows::Win32::UI::WindowsAndMessaging::IsIconic(hwnd).as_bool() {
                        let last = self.state.window_monitors.get(&key).copied();
                        last.filter(known).or_else(|| {
                            let rect = tracker::normal_rect(key)?;
                            Some(MonitorFromRect(&rect, MONITOR_DEFAULTTONEAREST).0 as isize)
                        })
                    } else {
                        Some(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST).0 as isize)
                    }
                };
                Some((key, monitor.filter(known)?))
            })
            .collect()
    }

    /// Keeps each open windows panel in step with the app's windows: a
    /// closed window leaves its list, and the panel closes with the app's
    /// last window. Pictures of windows that closed are dropped.
    fn sync_window_panels(&mut self, previous_apps: &[Vec<DesktopApp>]) {
        let now = Instant::now();
        let scale = self.config.appearance.anim();
        let state = &self.state;
        let config = &self.config;
        for screen in &mut self.screens {
            let Some((rect, shown)) = screen.window_app.clone() else {
                continue;
            };
            match state.preview_app(config, screen.monitor, previous_apps, &shown) {
                Some(app) => {
                    if app != shown {
                        screen.window_app = Some((rect, app));
                        screen.dirty = true;
                    }
                }
                None => {
                    screen.windows.set(false, scale, now);
                    screen.dirty = true;
                }
            }
        }
        let alive: std::collections::HashSet<isize> = self
            .state
            .desktop_apps
            .iter()
            .flatten()
            .flat_map(|app| app.windows.iter().copied())
            .collect();
        self.state.previews.retain(|hwnd, (key, _)| {
            let keep = alive.contains(hwnd);
            if !keep {
                paint::forget_image(*key);
            }
            keep
        });
    }

    /// Finds the apps running in the background, off the UI thread.
    fn request_tray(&mut self) {
        if self.tray_pending {
            return;
        }
        self.tray_pending = true;
        let rev = crate::tray_host::revision();
        let tx = self.work_tx.clone();
        let control = self.control.0 as isize;
        let spawned = thread::Builder::new().name("tray".into()).spawn(move || {
            // SAFETY: COM for this worker thread only (icons decode with WIC).
            let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
            let _ = tx.send(Work::Tray(rev, running_tray_apps()));
            // SAFETY: As in `start_workers`.
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                    Some(HWND(control as *mut _)),
                    WM_WORKER,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
        });
        if spawned.is_err() {
            self.tray_pending = false;
        }
    }

    /// Once a second: looks for the background apps again while their bubble
    /// is out and something changed. Closed, it costs nothing, and opening it
    /// looks anyway.
    fn keep_tray(&mut self, periodic: bool) {
        if !self.tray_pending
            && self.screens.iter().any(|s| s.tray.wanted)
            && (crate::tray_host::revision() != self.tray_revision
                || crate::tray_host::explorer_may_know_more(periodic))
        {
            self.request_tray();
        }
    }

    /// Asks for the mixer's apps off the UI thread: every second while the
    /// mixer is open and every 2.5 s while the OSD is visible. When neither
    /// is shown, stays idle so WASAPI/CoreAudio isn't polled in the background
    /// (opening the mixer or OSD triggers an immediate refresh).
    fn mixer_tick(&mut self) {
        let mixer_open = self.screens.iter().any(|s| s.mixer.wanted);
        let osd_shown = self.screens.iter().any(|s| s.osd.wanted);
        #[cfg(feature = "game-safe")]
        let osd_shown = osd_shown || self.bounded_osd.active_monitor().is_some();
        if (!mixer_open && !osd_shown) || !should_poll_mixer(&self.config, mixer_open) {
            return;
        }
        if self.mixer_pending {
            return;
        }
        let now = Instant::now();
        let every = Duration::from_millis(if mixer_open { 1000 } else { 2500 });
        if self
            .mixer_asked
            .is_some_and(|asked| now.duration_since(asked) < every)
        {
            return;
        }
        self.request_mixer_refresh(now);
    }

    /// Sends one refresh of the mixer's apps and sound devices. The worker
    /// coalesces it with whatever else is already waiting.
    fn request_mixer_refresh(&mut self, now: Instant) {
        let mixer_open = self.screens.iter().any(|s| s.mixer.wanted);
        if !should_poll_mixer(&self.config, mixer_open) {
            return;
        }
        let Some(tx) = &self.mixer_tx else {
            return;
        };
        self.mixer_asked = Some(now);
        self.mixer_pending = true;
        let _ = tx.send(MixerJob::Refresh);
    }

    /// Sends an app's level or mute change to the mixer's worker, without
    /// waiting for COM in the UI thread.
    fn mixer_job(&self, job: MixerJob) {
        if let Some(tx) = &self.mixer_tx {
            let _ = tx.send(job);
        }
    }

    /// Marks the screens that show the mixer (or its volume slider) for
    /// redrawing. A change in the apps' list does not touch the other screens.
    fn mark_mixer_dirty(&mut self) {
        for screen in &mut self.screens {
            if screen.mixer.wanted || screen.osd.wanted {
                screen.dirty = true;
            }
        }
    }

    /// Takes pictures of `windows` for the windows panel, off the UI thread.
    fn request_previews(&self, windows: Vec<isize>) {
        // Under `game-safe`, live thumbnails are composited directly by DWM
        // via `DwmPreviewHost` without `PrintWindow` worker threads.
        #[cfg(feature = "game-safe")]
        {
            let _ = windows;
        }
        #[cfg(not(feature = "game-safe"))]
        {
            let tx = self.work_tx.clone();
            let control = self.control.0 as isize;
            let _ = thread::Builder::new()
                .name("previews".into())
                .spawn(move || {
                    let pictures = windows
                        .into_iter()
                        .map(|hwnd| (hwnd, crate::previews::capture(hwnd)))
                        .collect();
                    let _ = tx.send(Work::Previews(pictures));
                    // SAFETY: As in `start_workers`.
                    unsafe {
                        let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                            Some(HWND(control as *mut _)),
                            WM_WORKER,
                            WPARAM(0),
                            LPARAM(0),
                        );
                    }
                });
        }
    }

    fn refresh_active(&mut self) {
        let foreground = tracker::foreground_window();
        let now = Instant::now();
        if self.state.transient_foreground(foreground, now) {
            return;
        }
        if let Some(group) = self.pending_group.take() {
            self.pending_group = group.finish(foreground);
        }
        let own = self.screens.iter().any(|s| s.id() == foreground)
            || foreground == self.control.0 as isize;
        if own {
            return;
        }
        // Straight from the window: one just opened may not be listed yet.
        // SAFETY: Read-only queries on the window in front.
        let tool = unsafe {
            use windows::Win32::UI::WindowsAndMessaging::{
                GWL_EXSTYLE, GetWindowLongW, WS_EX_TOOLWINDOW,
            };
            GetWindowLongW(HWND(foreground as *mut _), GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0
        };
        let title = tracker::title(foreground);
        if !tool && !windows_panel_in_front() && !title.is_empty() {
            self.last_app = foreground;
        }
        let active = self
            .tracker
            .visible_app_id(foreground)
            .map(|app_id| ActiveWindow {
                hwnd: foreground,
                title,
                app_id: self.resolve_safe_app_id(app_id),
            });
        // Keep the title and bar layout stable through an empty foreground
        // between desktops. The post-slide scan settles a failed activation.
        if active.is_none() && self.state.switch_target(now).is_some() {
            return;
        }
        let same_hwnd = self.state.active.as_ref().map(|w| w.hwnd) == active.as_ref().map(|w| w.hwnd);
        // Title-only updates (`EVENT_OBJECT_NAMECHANGE`) on the same foreground
        // window when no monitor is fullscreen cannot make an unrelated monitor
        // fullscreen — only check if foreground itself entered fullscreen.
        if !same_hwnd
            || self.screens.iter().any(|s| s.is_fullscreen)
            || (foreground != 0
                && self
                    .screens
                    .iter()
                    .any(|s| tracker::window_is_fullscreen(foreground, s.rect)))
        {
            self.refresh_fullscreen(foreground, Instant::now());
        }
        if !same_hwnd {
            // Cover the gap before draw starts the selector, including
            // same-desktop activations and Alt+Tab. Check other windows once
            // after the last frame, even when animations are disabled.
            self.focus_pending = true;
            if self.desktop_frame.is_none() && self.state.transition(now).is_none() {
                self.desktop_trace = Some(workspaces::SlideTrace::focus(now));
            }
        } else if !self.defer_window_scan() {
            self.see_maximized(foreground);
        }
        if self.state.active == active {
            return;
        }
        self.state.active = active;
        if let Some(active) = &self.state.active {
            let _ = self.state.icons.get(&active.app_id);
        }
        self.request_bar_frame();
    }

    pub(super) fn refresh_fullscreen(&mut self, foreground: isize, now: Instant) {
        let on_current_desktop = |hwnd: isize| {
            self.state
                .window_workspace(hwnd)
                .is_none_or(|w| w == self.state.desktops.current)
                && self
                    .window_desktops
                    .as_ref()
                    .is_none_or(|d| d.is_on_current(hwnd))
        };
        // Avoid an out-of-process COM RPC to Explorer on normal window focus
        // clicks: only ask whether `foreground` is on the current virtual
        // desktop if it actually fills a monitor.
        let mut fg_on_current: Option<bool> = None;
        #[cfg(feature = "game-safe")]
        {
            if self.game_paused {
                self.bounded_osd.hide();
                for screen in &mut self.screens {
                    screen.allow_fullscreen_overlay = false;
                    screen.set_fullscreen(true, self.config.appearance.anim(), now);
                }
                for desk in &mut self.desks {
                    let _ = desk.set_fullscreen_hidden(true);
                }
                tracker::set_game_paused(true);
                self.sync_raw_mouse();
                return;
            }
            let rects: Vec<RECT> = self.screens.iter().map(|s| s.rect).collect();
            let per_monitor = tracker::fullscreen_windows_per_monitor(&rects, on_current_desktop);
            let mut pids = Vec::new();
            let mut fg_pid: Option<u32> = None;
            let allow_fs_overlay = !self.game_paused && self.config.osd.overlay_fullscreen;
            for (i, screen) in self.screens.iter_mut().enumerate() {
                screen.allow_fullscreen_overlay = allow_fs_overlay;
                let fg_full = foreground != 0
                    && tracker::window_is_fullscreen(foreground, screen.rect)
                    && *fg_on_current.get_or_insert_with(|| on_current_desktop(foreground));
                let mon_pid = per_monitor.get(i).copied().flatten();
                if let Some(pid) = mon_pid {
                    pids.push(pid);
                }
                if fg_full {
                    let pid = *fg_pid.get_or_insert_with(|| tracker::window_pid(foreground));
                    if pid != 0 {
                        pids.push(pid);
                    }
                }
                let fullscreen = mon_pid.is_some() || fg_full;
                screen.set_fullscreen(fullscreen, self.config.appearance.anim(), now);
            }
            tracker::set_fullscreen_pids(&pids);
            if let Some(mon) = self.bounded_osd.active_monitor()
                && self
                    .screens
                    .iter()
                    .find(|s| s.monitor == mon)
                    .is_none_or(|s| !s.is_fullscreen)
            {
                self.bounded_osd.hide();
            }
            self.sync_raw_mouse();
        }
        #[cfg(not(feature = "game-safe"))]
        {
            let mut any = false;
            for screen in &mut self.screens {
                let fullscreen = foreground != 0
                    && tracker::window_is_fullscreen(foreground, screen.rect)
                    && *fg_on_current.get_or_insert_with(|| on_current_desktop(foreground));
                any |= fullscreen;
                screen.set_fullscreen(fullscreen, self.config.appearance.anim(), now);
            }
            tracker::set_fullscreen_pid(if any {
                tracker::window_pid(foreground)
            } else {
                0
            });
        }
        let mut desk_shown = false;
        for desk in &mut self.desks {
            let hide = self
                .screens
                .iter()
                .find(|s| s.monitor == desk.monitor)
                .is_some_and(|s| s.is_fullscreen);
            desk_shown |= desk.set_fullscreen_hidden(hide);
        }
        if desk_shown {
            self.keep_desks_low();
        }
    }

    #[cfg(feature = "game-safe")]
    fn sync_raw_mouse(&mut self) {
        if NO_RAW_MOUSE.load(Ordering::Relaxed) {
            self.raw_mouse_active = false;
            return;
        }
        let want_raw = !self.game_paused
            && !tracker::is_anti_cheat_active()
            && !self.screens.iter().any(|s| s.is_fullscreen);
        if want_raw != self.raw_mouse_active {
            if want_raw {
                listen_to_mouse(self.control);
            } else {
                unlisten_to_mouse();
            }
            self.raw_mouse_active = want_raw;
        }
    }

    #[cfg(feature = "game-safe")]
    fn set_game_paused(&mut self, paused: bool) {
        if self.game_paused == paused {
            return;
        }
        self.game_paused = paused;
        GAME_PAUSED_FLAG.store(paused, Ordering::Relaxed);
        tracker::set_game_paused(paused);
        if paused {
            self.dwm_previews.hide();
            self.bounded_osd.hide();
            self.close_keyboard_drawers();
        }
        self.refresh_fullscreen(tracker::foreground_window(), Instant::now());
        if !paused {
            self.tell(
                crate::modules::notice::Kind::Info,
                strings::word("game_pause_off"),
                "",
            );
        }
        self.mark_all_dirty();
    }

    #[cfg(not(feature = "game-safe"))]
    fn set_game_paused(&mut self, _paused: bool) {}

    /// Which screens have a maximized window: the frame covers its square
    /// corners.
    fn see_maximized(&mut self, foreground: isize) {
        use windows::Win32::{
            Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromWindow},
            UI::WindowsAndMessaging::{IsIconic, IsZoomed},
        };
        // A visible-only tracker scan would evict the cached app IDs on
        // every other desktop. Include a new foreground even before the
        // next window-list update.
        let monitors: Vec<isize> = self
            .state
            .desktop_apps
            .get(self.state.desktops.current)
            .into_iter()
            .flatten()
            .flat_map(|app| app.windows.iter().copied())
            .chain(
                self.state
                    .shared_windows
                    .iter()
                    .copied()
                    .filter(|_| self.state.desktops.current != 0),
            )
            .filter(|&hwnd| hwnd != foreground)
            .chain(std::iter::once(foreground))
            .map(|hwnd| HWND(hwnd as *mut _))
            // SAFETY: Read-only queries; a closed window answers no.
            .filter(|&w| unsafe { IsZoomed(w).as_bool() && !IsIconic(w).as_bool() })
            .filter(|w| self.tracker.visible_app_id(w.0 as isize).is_some())
            .map(|w| unsafe { MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST) }.0 as isize)
            .collect();
        let mut changed = false;
        for screen in &mut self.screens {
            let filled = monitors.contains(&screen.monitor);
            if screen.filled != filled {
                screen.filled = filled;
                screen.dirty = true;
                changed |= filled;
            }
        }
        if changed {
            self.look_at_corners();
        }
    }

    /// Reads, off the UI thread, the colours beside the corners of the hole
    /// where a maximized window fills it. Over a moving wallpaper they stand
    /// for the picture there is none of, where the window's square corners
    /// are covered.
    fn look_at_corners(&mut self) {
        // Under `game-safe`, `wallpaper::colour_at()` is compiled out to return
        // `None` (no screen pixel readback), so skip spawning the thread at all.
        #[cfg(feature = "game-safe")]
        {
            return;
        }
        #[cfg(not(feature = "game-safe"))]
        {
        if self.corners_pending || crate::ui::still_wallpaper(&self.config, &self.state) {
            return;
        }
        let holes: Vec<(isize, [i32; 4])> = self
            .screens
            .iter()
            .filter(|s| s.filled && s.scene.inner.w > 0.0 && !self.config.bar.frameless())
            .map(|s| {
                let hole = s.scene.inner.scale(s.scale);
                let (x, y) = (s.rect.left as f32, s.rect.top as f32);
                let edges = [x + hole.x, y + hole.y, x + hole.right(), y + hole.bottom()];
                (s.monitor, edges.map(|v| v.round() as i32))
            })
            .collect();
        if holes.is_empty() || full_screen_app() {
            return;
        }
        self.corners_pending = true;
        let tx = self.work_tx.clone();
        let control = self.control.0 as isize;
        if thread::Builder::new()
            .name("corners".into())
            .spawn(move || {
                let read = holes
                    .into_iter()
                    .map(|(monitor, [left, top, right, bottom])| {
                        let colours = [
                            (left, top, -1, -1),
                            (right, top, 1, -1),
                            (left, bottom, -1, 1),
                            (right, bottom, 1, 1),
                        ]
                        .map(|(x, y, dx, dy)| {
                            // On the frame: past the corner, and along each side.
                            let places = [
                                (x + dx * 3, y + dy * 3),
                                (x + dx * 3, y - dy * 8),
                                (x - dx * 8, y + dy * 3),
                            ];
                            norbanner_shell::wallpaper::colour_at(&places)
                                .map_or([0.0; 4], |[r, g, b]| [r, g, b, 1.0])
                        });
                        (monitor, colours)
                    })
                    .collect();
                let _ = tx.send(Work::Corners(read));
                wake(control);
            })
            .is_err()
        {
            self.corners_pending = false;
        }
        }
    }

    fn reload_config(&mut self) {
        let (config, error) = norbanner_config::load_or_default(&self.config_path);
        if let Some(error) = error {
            norbanner_shell::log::line(&format!("{error}; keeping the previous configuration"));
            return;
        }
        let theme_changed = config.theme != self.config.theme;
        let cover = config.bar.logo_covers();
        if config.bar.logo != self.config.bar.logo || cover != self.config.bar.logo_covers() {
            self.logo_generation = self.logo_generation.wrapping_add(1);
            let generation = self.logo_generation;
            let tx = self.work_tx.clone();
            let control = self.control.0 as isize;
            let path = config.bar.logo.clone();
            let _ = thread::Builder::new().name("logo".into()).spawn(move || {
                // SAFETY: COM for this worker thread only.
                let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
                if let Some(logo) = load_logo(&path, cover) {
                    let _ = tx.send(Work::Logo(generation, logo));
                    // SAFETY: Posting to a possibly destroyed window is harmless.
                    unsafe {
                        let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                            Some(HWND(control as *mut _)),
                            WM_WORKER,
                            WPARAM(0),
                            LPARAM(0),
                        );
                    }
                }
            });
        }
        if config.bar.pins != self.config.bar.pins {
            self.rebuild_pins(config.bar.pins.clone());
        }
        let desktop_changed = config.desktop != self.config.desktop;
        // What is on the desktop, and how the shell reads it.
        let wallpaper = |c: &Config| {
            let d = &c.desktop;
            (
                d.enabled,
                d.wallpaper,
                d.sample_screen,
                d.live_wallpaper.clone(),
                d.music_wallpaper,
            )
        };
        let musical = !self.config.desktop.music_wallpaper && config.desktop.music_wallpaper;
        let wallpaper_changed = wallpaper(&config) != wallpaper(&self.config);
        let moved = config.services.weather_location != self.config.services.weather_location;
        self.config = config;
        self.refresh_pinned_apps();
        self.configure_notifications();
        hotkeys::set_instant_workspaces(
            !self.config.bar.workspaces.windows_switch_animation && desktops::can_switch_directly(),
        );
        // Only if it was asked for already: who does not look at the weather
        // sends nothing.
        if moved && self.state.weather.fetched.is_some() {
            self.weather_work();
        }
        if !self.config.session.confirm_power && self.state.confirm_power.take().is_some() {
            self.release_confirm_focus();
        }
        // Which screens show the bar may have changed; do it before the
        // reservation below so a screen that lost its bar gets the space back.
        self.apply_bar_monitors();
        if desktop_changed {
            self.desk_note = None;
            self.sync_desks();
        }
        if musical && self.state.engine {
            // Turned on from the settings, over Wallpaper Engine's.
            self.save_music_wall(false);
            self.tell(
                crate::modules::notice::Kind::Failed,
                strings::word("music_wall_failed"),
                strings::word("music_wall_engine_body"),
            );
        }
        if wallpaper_changed {
            self.music_wall_changed();
        }
        self.config_stamp = std::fs::metadata(&self.config_path)
            .and_then(|m| m.modified())
            .ok();
        self.tokens = Tokens::new(&self.config);
        strings::set_language(self.config.general.language);
        paint::with_cache(|cache| cache.set_fonts(&self.config.appearance.font));
        self.configure_hotkeys();
        crate::flyouts::set_enabled(self.config.osd.enabled);
        hotkeys::set_volume_keys(self.config.osd.enabled && self.audio.is_some());
        hotkeys::set_number_desktops(self.config.launcher.win_numbers == "desktops");
        self.update_language_key();
        taskbar::set_off(self.config.general.taskbar_off);
        if self.config.general.replace_taskbar {
            taskbar::take_over();
            if self.tray_host.is_none() {
                self.tray_host = crate::tray_host::TrayHost::start();
            }
        } else {
            self.tray_host = None;
            taskbar::give_back();
        }
        if theme_changed {
            self.recompute_theme();
        } else {
            // Its letter or its corners may be others.
            crate::look::publish(&self.theme, &self.config.appearance);
        }
        self.launcher.refresh(&self.state.apps, &self.config);
        self.reserve_space();
        // The file watcher and command-line reload bypass WM_CONFIG.
        self.sync_lyrics();
        self.mark_all_dirty();
    }

    /// Registers the shortcuts of the settings, and says which could not be.
    fn configure_hotkeys(&mut self) {
        let launcher = &self.config.launcher;
        // Only those of commands there are: the place among them is the id.
        self.shortcuts = launcher
            .shortcuts
            .iter()
            .filter(|(id, _)| crate::modules::launcher::by_id(id, &self.config).is_some())
            .map(|(id, keys)| (id.clone(), keys.clone()))
            .collect();
        let keys: Vec<&str> = self.shortcuts.iter().map(|(_, k)| k.as_str()).collect();
        let general = &self.config.general;
        // With no launcher, or with Windows' own taskbar, Start is needed.
        let start_off = general.hide_start && general.replace_taskbar && launcher.enabled;
        let was_off = hotkeys::start_off();
        hotkeys::set_start_off(start_off, &keys);
        if start_off {
            start_menu::hide();
        } else if was_off || cfg!(feature = "game-safe") {
            start_menu::give_back();
        }
        let taken = self.hooks.configure(
            &launcher.hotkey,
            &self.config.session.hotkey,
            &keys,
            hotkeys::CustomSuper {
                enabled: launcher.super_key_enabled,
                chord: &launcher.super_key,
                numbers_enabled: launcher.super_numbers_enabled,
                number_desktops: launcher.super_numbers == "desktops",
                workspace_numbers_modifier: &launcher.workspace_numbers_modifier,
                volume_keys: self.config.osd.enabled && self.audio.is_some(),
            },
        );
        // Once for each: saving other settings must not repeat it.
        if !taken.is_empty() && taken != self.shortcuts_taken {
            self.tell(
                crate::modules::notice::Kind::Failed,
                strings::word("shortcut_taken"),
                &strings::word("shortcut_taken_body").replace("{}", &taken.join(", ")),
            );
        }
        self.shortcuts_taken = taken;
    }

    /// A command's shortcut: it runs, or the launcher opens on it when it
    /// asks for something more.
    fn run_shortcut(&mut self, place: usize) {
        use crate::modules::launcher::{Kind, by_id};
        let Some((id, _)) = self.shortcuts.get(place).cloned() else {
            return;
        };
        // Straight to the next language, as Win+Space does.
        if id == "keyboard" {
            return self.handle(Event::LanguageKey(1));
        }
        let Some(item) = by_id(&id, &self.config) else {
            return;
        };
        match item.kind {
            Kind::Complete(command) => {
                // Pressed again, it closes what it opened.
                let typed = format!("{}{command}", self.config.launcher.action_prefix);
                if self.screens.iter().any(|s| s.launcher.wanted) && self.launcher.query == typed {
                    self.toggle_launcher();
                } else {
                    self.open_launcher_at(&command);
                }
            }
            Kind::Run(Action::OpenDashboardPage(page)) => {
                self.open_dashboard_page_from_hotkey(page);
            }
            Kind::Run(Action::ToggleDashboard) => self.toggle_dashboard_from_hotkey(),
            Kind::Run(action) => self.perform(action),
            Kind::App(_) | Kind::Calc(_) => {}
        }
    }

    /// Lists the apps again (a plugin was installed or removed).
    fn reload_apps(&self) {
        let tx = self.work_tx.clone();
        let control = self.control.0 as isize;
        let own_pins = self.config.bar.pins.clone();
        let _ = thread::Builder::new().name("apps".into()).spawn(move || {
            // SAFETY: COM for this worker thread only.
            let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
            crate::pace::in_background();
            let apps = norbanner_shell::apps::list();
            let pins = match &own_pins {
                Some(ids) => norbanner_shell::pins::configured(ids),
                None => norbanner_shell::pins::taskbar(&apps),
            };
            let used = norbanner_shell::userassist::scores(&apps);
            let _ = tx.send(Work::Apps(apps, pins, used));
            wake(control);
        });
    }

    fn save_config(&mut self, edit: impl FnOnce(&mut Config)) {
        let mut config = self.config.clone();
        edit(&mut config);
        match norbanner_config::update(&self.config_path, |mut saved| {
            saved.theme = config.theme.clone();
            saved.dashboard.lyrics = config.dashboard.lyrics;
            saved
                .dashboard
                .lyrics_source
                .clone_from(&config.dashboard.lyrics_source);
            saved.bar.pins.clone_from(&config.bar.pins);
            saved.bar.pin_desktops.clone_from(&config.bar.pin_desktops);
            saved.bar.folders.clone_from(&config.bar.folders);
            // The bar's menu swaps the app icons and the app's name.
            saved.bar.entries.clone_from(&config.bar.entries);
            saved.launcher.settings_seen = config.launcher.settings_seen;
            saved.launcher.pins.clone_from(&config.launcher.pins);
            // The wallpapers folder, chosen from the gallery.
            saved
                .paths
                .wallpaper_dir
                .clone_from(&config.paths.wallpaper_dir);
            // The neon frame's switch (the desktop's menu, `>neon`).
            saved.appearance.neon_frame = config.appearance.neon_frame;
            // The desktop is the shell's to keep (widgets, icon places).
            saved.desktop.widgets.clone_from(&config.desktop.widgets);
            saved.desktop.icons = config.desktop.icons;
            saved.desktop.overlap = config.desktop.overlap;
            saved.desktop.tools_compact = config.desktop.tools_compact;
            saved.desktop.tools_x = config.desktop.tools_x;
            saved.desktop.tools_y = config.desktop.tools_y;
            saved.desktop.arrange.clone_from(&config.desktop.arrange);
            saved.desktop.fences.clone_from(&config.desktop.fences);
            saved
                .desktop
                .live_wallpaper
                .clone_from(&config.desktop.live_wallpaper);
            saved.desktop.music_wallpaper = config.desktop.music_wallpaper;
            saved
                .desktop
                .music_color
                .clone_from(&config.desktop.music_color);
            saved
                .desktop
                .music_left
                .clone_from(&config.desktop.music_left);
            saved
                .desktop
                .music_right
                .clone_from(&config.desktop.music_right);
            // Each arrangement of screens keeps its widgets; this one's are
            // always the current ones.
            saved.desktop.layouts.clone_from(&config.desktop.layouts);
            saved
                .desktop
                .layout_key
                .clone_from(&config.desktop.layout_key);
            if !config.desktop.layout_key.is_empty() {
                saved.desktop.layouts.insert(
                    config.desktop.layout_key.clone(),
                    config.desktop.widgets.clone(),
                );
            }
            saved
                .desktop
                .icon_categories
                .clone_from(&config.desktop.icon_categories);
            saved
                .desktop
                .icon_cells
                .clone_from(&config.desktop.icon_cells);
            saved
                .desktop
                .icon_screens
                .clone_from(&config.desktop.icon_screens);
            saved.desktop.screens.clone_from(&config.desktop.screens);
            saved.desktop.spread = config.desktop.spread;
            saved
        }) {
            Ok(saved) => {
                self.config.desktop.widgets = saved.desktop.widgets;
                self.config.desktop.icons = saved.desktop.icons;
                self.config.desktop.arrange = saved.desktop.arrange;
                self.config.desktop.fences = saved.desktop.fences;
                self.config.desktop.live_wallpaper = saved.desktop.live_wallpaper;
                self.config.desktop.music_wallpaper = saved.desktop.music_wallpaper;
                self.config.desktop.music_color = saved.desktop.music_color;
                self.config.desktop.music_left = saved.desktop.music_left;
                self.config.desktop.music_right = saved.desktop.music_right;
                self.config.desktop.layouts = saved.desktop.layouts;
                self.config.desktop.layout_key = saved.desktop.layout_key;
                self.config.desktop.icon_categories = saved.desktop.icon_categories;
                self.config.desktop.icon_cells = saved.desktop.icon_cells;
                self.config.desktop.icon_screens = saved.desktop.icon_screens;
                self.config.desktop.screens = saved.desktop.screens;
                self.config.desktop.spread = saved.desktop.spread;
                self.config.theme = saved.theme;
                self.config.dashboard.lyrics = saved.dashboard.lyrics;
                self.config.bar.pins = saved.bar.pins;
                self.config.bar.pin_desktops = saved.bar.pin_desktops;
                self.config.bar.folders = saved.bar.folders;
                self.config.bar.entries = saved.bar.entries;
                self.config.launcher.settings_seen = saved.launcher.settings_seen;
                self.config.launcher.pins = saved.launcher.pins;
                self.config.paths.wallpaper_dir = saved.paths.wallpaper_dir;
                self.config.appearance.neon_frame = saved.appearance.neon_frame;
            }
            Err(error) => {
                norbanner_shell::log::line(&format!("could not save the configuration: {error}"));
                self.config.theme = config.theme;
                self.config.dashboard.lyrics = config.dashboard.lyrics;
                self.config.bar.pins = config.bar.pins;
                self.config.bar.pin_desktops = config.bar.pin_desktops;
                self.config.bar.folders = config.bar.folders;
                self.config.bar.entries = config.bar.entries;
                self.config.launcher.settings_seen = config.launcher.settings_seen;
                self.config.launcher.pins = config.launcher.pins;
                self.config.paths.wallpaper_dir = config.paths.wallpaper_dir;
                self.config.appearance.neon_frame = config.appearance.neon_frame;
                self.config.desktop.widgets = config.desktop.widgets;
                self.config.desktop.icons = config.desktop.icons;
                self.config.desktop.live_wallpaper = config.desktop.live_wallpaper;
                self.config.desktop.music_wallpaper = config.desktop.music_wallpaper;
                self.config.desktop.music_color = config.desktop.music_color;
                self.config.desktop.music_left = config.desktop.music_left;
                self.config.desktop.music_right = config.desktop.music_right;
                self.config.desktop.icon_cells = config.desktop.icon_cells;
                self.config.desktop.icon_screens = config.desktop.icon_screens;
                self.config.desktop.screens = config.desktop.screens;
                self.config.desktop.spread = config.desktop.spread;
                self.config.desktop.layouts = config.desktop.layouts;
                self.config.desktop.layout_key = config.desktop.layout_key;
            }
        }
        self.config_stamp = std::fs::metadata(&self.config_path)
            .and_then(|m| m.modified())
            .ok();
    }

    /// Uses `pins` as the bar's pins: they lead the bar and the launcher.
    fn set_pins(&mut self, pins: Vec<norbanner_shell::pins::Pin>) {
        self.launcher.taskbar = pins.iter().map(|p| p.id.clone()).collect();
        self.pins = pins;
        self.refresh_desktop_apps();
        self.launcher.refresh(&self.state.apps, &self.config);
        self.mark_all_dirty();
    }

    /// A pinned app dragged along the bar: past a few pixels it is a drag,
    /// and it swaps places with the pinned app under the pointer.
    fn drag_pin(&mut self, i: usize, lx: f32, ly: f32) {
        let vertical = matches!(self.config.bar.side, Side::Left | Side::Right);
        let screen = &mut self.screens[i];
        let Some(mut drag) = screen.pin_drag else {
            return;
        };
        if !drag.moving {
            let (dx, dy) = (lx - drag.from.0, ly - drag.from.1);
            if dx * dx + dy * dy < 36.0 {
                return;
            }
            // A drag now: the press opens nothing on release.
            drag.moving = true;
            screen.pressed = None;
        }
        // The pinned tile under the pointer, along the bar (the pointer
        // may wander off the bar sideways).
        let target = screen
            .bar_state
            .app_tiles
            .iter()
            .find(|(tile, _)| {
                if vertical {
                    ly >= tile.y && ly <= tile.bottom()
                } else {
                    lx >= tile.x && lx <= tile.right()
                }
            })
            .filter(|(_, app)| app.pinned)
            .and_then(|(_, app)| self.pins.iter().position(|p| p.owns(&app.app_id)));
        let moved = match target {
            Some(to) if to != drag.index && drag.index < self.pins.len() => {
                let pin = self.pins.remove(drag.index);
                self.pins.insert(to, pin);
                drag.index = to;
                true
            }
            _ => false,
        };
        self.screens[i].pin_drag = Some(drag);
        if moved {
            self.launcher.taskbar = self.pins.iter().map(|p| p.id.clone()).collect();
            self.refresh_desktop_apps();
            self.mark_all_dirty();
        }
    }

    /// Saves `pins` as the bar's own list.
    fn store_pins(&mut self, pins: &[norbanner_shell::pins::Pin]) {
        let ids: Vec<String> = pins.iter().map(|p| p.id.clone()).collect();
        self.save_config(|c| {
            c.bar.pin_desktops.retain(|id, _| ids.contains(id));
            c.bar.pins = Some(ids);
        });
    }

    /// Rebuilds the pins for `bar.pins` off the UI thread (they resolve
    /// shortcuts).
    fn rebuild_pins(&self, ids: Option<Vec<String>>) {
        let tx = self.work_tx.clone();
        let apps = Arc::clone(&self.state.apps);
        let control = self.control.0 as isize;
        let _ = thread::Builder::new().name("pins".into()).spawn(move || {
            // SAFETY: COM for this worker thread only.
            let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
            let pins = match &ids {
                Some(ids) => norbanner_shell::pins::configured(ids),
                None => norbanner_shell::pins::taskbar(&apps),
            };
            let _ = tx.send(Work::Pins(pins));
            wake(control);
        });
    }

    /// Pins the app `app_id` (an app's id or a window's) to the bar, or
    /// unpins it. The first change starts the bar's own list from the pins
    /// it showed, which were the Windows taskbar's.
    fn pin_home(&self, pin: &norbanner_shell::pins::Pin) -> usize {
        // A shared instance replaces the shortcut in the first group.
        // Leave the saved home intact for when the window closes or unshares.
        if !self.state.shared_windows.is_empty()
            && self.state.desktop_apps.first().is_some_and(|apps| {
                apps.iter().any(|app| {
                    app.windows
                        .iter()
                        .any(|hwnd| self.state.shared_windows.contains(hwnd))
                        && pin.owns(&app.app_id)
                })
            })
        {
            return 0;
        }
        workspaces::pin_home(
            &self.state.desktops,
            self.config
                .bar
                .pin_desktops
                .get(&pin.id)
                .map(String::as_str),
        )
    }

    fn pin_destination(&self, desktop: usize) -> Option<String> {
        self.state
            .desktops
            .list
            .get(desktop)
            .filter(|_| self.config.bar.workspaces.pills())
            .map(|d| format!("{:?}", d.id))
    }

    fn toggle_pin(&mut self, app_id: &str) {
        self.toggle_pin_at(app_id, self.state.desktops.current);
    }

    fn toggle_pin_at(&mut self, app_id: &str, desktop: usize) {
        if let Some(i) = self
            .pins
            .iter()
            .position(|p| p.id.eq_ignore_ascii_case(app_id) || p.owns(app_id))
        {
            if let Some(home) = self.pin_destination(desktop)
                && self.pin_home(&self.pins[i]) != desktop
            {
                let id = self.pins[i].id.clone();
                self.save_config(|c| {
                    c.bar.pin_desktops.insert(id, home);
                });
                self.refresh_pinned_apps();
                self.mark_screens_dirty();
                return;
            }
            let mut pins = self.pins.clone();
            pins.remove(i);
            self.store_pins(&pins);
            self.set_pins(pins);
            return;
        }
        let home = self.pin_destination(desktop);
        let tx = self.work_tx.clone();
        let apps = Arc::clone(&self.state.apps);
        let app_id = app_id.to_string();
        let control = self.control.0 as isize;
        let _ = thread::Builder::new().name("pin".into()).spawn(move || {
            // SAFETY: COM for this worker thread only.
            let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
            let id = norbanner_shell::pins::app_for_window(&apps, &app_id);
            let _ = tx.send(Work::Pinned(norbanner_shell::pins::Pin::new(&id), home));
            wake(control);
        });
    }

    fn toggle_launcher_pin(&mut self, app_id: &str) {
        let mut pins = self.config.launcher.pins.clone();
        if let Some(index) = pins.iter().position(|id| id.eq_ignore_ascii_case(app_id)) {
            pins.remove(index);
        } else {
            pins.push(app_id.to_owned());
        }
        self.save_config(|config| config.launcher.pins = pins);
        self.launcher.refresh(&self.state.apps, &self.config);
        if let Some(index) = self.launcher.items.iter().position(|item| {
            matches!(&item.kind, crate::modules::launcher::Kind::App(id) if id.eq_ignore_ascii_case(app_id))
        }) {
            self.launcher.select(index);
            self.request_visible_icons();
        }
        self.mark_all_dirty();
    }

    /// Pins an app by its id (a launcher entry), unless it already is.
    fn pin_app(&mut self, app_id: &str) {
        let pinned = self.pins.iter().any(|p| {
            (p.id.eq_ignore_ascii_case(app_id) || p.owns(app_id))
                && (!self.config.bar.workspaces.pills()
                    || self.pin_home(p) == self.state.desktops.current)
        });
        if !pinned {
            self.toggle_pin(app_id);
        }
    }

    /// Opens the launcher on `>folder ` to name a new app folder, or the
    /// folder at `rename` (its name already typed).
    fn ask_folder_name(&mut self, rename: Option<usize>) {
        let name = rename
            .and_then(|k| self.config.bar.folders.get(k))
            .map(|f| f.name.clone())
            .unwrap_or_default();
        self.renaming_folder = rename;
        self.open_launcher_at(&format!("folder {name}"));
    }

    /// Puts the app `app_id` in the folder at `k`, or takes it out.
    fn toggle_in_folder(&mut self, k: usize, app_id: &str) {
        let _ = self.state.icons.get(app_id);
        let app_id = app_id.to_string();
        self.save_config(|c| {
            if let Some(folder) = c.bar.folders.get_mut(k) {
                match folder
                    .apps
                    .iter()
                    .position(|a| a.eq_ignore_ascii_case(&app_id))
                {
                    Some(n) => {
                        folder.apps.remove(n);
                    }
                    None => folder.apps.push(app_id),
                }
            }
        });
        self.mark_all_dirty();
    }

    /// Puts the app `app_id` in the folder at `k`, unless it is there.
    pub(super) fn add_to_folder(&mut self, k: usize, app_id: &str) {
        let there = self
            .config
            .bar
            .folders
            .get(k)
            .is_none_or(|f| f.apps.iter().any(|a| a.eq_ignore_ascii_case(app_id)));
        if !there {
            self.toggle_in_folder(k, app_id);
            self.keep_shortcuts();
        }
    }

    /// Copies the shortcuts in the bar and its folders that are still files
    /// of the desktop, off the UI thread, so that they open whatever happens
    /// to those.
    fn keep_shortcuts(&self) {
        let bar = &self.config.bar;
        let loose: Vec<String> = bar
            .pins
            .iter()
            .flatten()
            .chain(bar.folders.iter().flat_map(|folder| &folder.apps))
            .filter(|id| norbanner_shell::pins::is_loose(id))
            .cloned()
            .collect();
        if loose.is_empty() {
            return;
        }
        let tx = self.work_tx.clone();
        let apps = Arc::clone(&self.state.apps);
        let control = self.control.0 as isize;
        let _ = thread::Builder::new()
            .name("keep-pins".into())
            .spawn(move || {
                let kept: Vec<(String, String)> = loose
                    .into_iter()
                    .filter_map(|id| {
                        let kept = norbanner_shell::pins::keep(&id, &apps)?;
                        Some((id, kept))
                    })
                    .collect();
                if !kept.is_empty() {
                    let _ = tx.send(Work::Kept(kept));
                    wake(control);
                }
            });
    }

    /// Puts what was kept in the place of the shortcuts it is of.
    fn use_kept(&mut self, kept: &[(String, String)]) {
        let pins = self.config.bar.pins.clone();
        self.save_config(|c| {
            if let Some(pins) = &mut c.bar.pins {
                replace_ids(pins, kept);
                for (old, new) in kept {
                    if let Some(home) = c.bar.pin_desktops.remove(old) {
                        c.bar.pin_desktops.insert(new.clone(), home);
                    }
                }
            }
            for folder in &mut c.bar.folders {
                replace_ids(&mut folder.apps, kept);
            }
        });
        if self.config.bar.pins != pins {
            self.rebuild_pins(self.config.bar.pins.clone());
        }
        self.mark_all_dirty();
    }

    /// The menu entries putting `app_id` in each app folder or taking it out,
    /// with ids from `FOLDER_ITEMS`.
    fn folder_entries(&self, app_id: &str) -> Vec<(u32, String)> {
        self.config
            .bar
            .folders
            .iter()
            .enumerate()
            .map(|(k, f)| {
                let inside = f.apps.iter().any(|a| a.eq_ignore_ascii_case(app_id));
                let label = strings::word(if inside {
                    "folder_remove"
                } else {
                    "folder_add"
                })
                .replace("{}", &format!("«{}»", f.name));
                (FOLDER_ITEMS + k as u32, label)
            })
            .collect()
    }

    /// The right-click menu of an app folder in the bar: rename or delete it.
    fn folder_menu(&mut self, i: usize, k: usize, x: i32, y: i32) {
        use crate::menu::Entry;
        const RENAME: u32 = 1;
        const DELETE: u32 = 2;
        let entries = vec![
            Entry::Icon(
                RENAME,
                strings::word("folder_rename").into(),
                crate::icons::EDIT,
            ),
            Entry::Separator,
            Entry::Icon(
                DELETE,
                strings::word("folder_delete").into(),
                crate::icons::DELETE,
            ),
        ];
        let screen = &self.screens[i];
        let (owner, left, top) = (screen.hwnd, screen.rect.left, screen.rect.top);
        match crate::menu::show_entries(self.menu_ctx(), owner, left + x, top + y, &entries) {
            Some(RENAME) => self.ask_folder_name(Some(k)),
            Some(DELETE) => {
                for screen in &mut self.screens {
                    screen.folder.set(false, 1.0, Instant::now());
                    screen.bar_state.folder_open = None;
                }
                self.save_config(|c| {
                    if k < c.bar.folders.len() {
                        c.bar.folders.remove(k);
                    }
                });
            }
            _ => {}
        }
        self.mark_all_dirty();
    }

    /// Follows an app dragged out of the launcher, or desktop items dragged
    /// over the bar: past a small threshold it is a drag, and the bar lights
    /// up while the pointer is over it.
    fn drag_to_bar(&mut self, i: usize, lx: f32, ly: f32) {
        let side = self.config.bar.side;
        let desk_ids = self
            .desk_icon_drag
            .as_ref()
            .filter(|d| d.moved)
            .map(|d| d.ids.clone());
        let screen = &mut self.screens[i];
        let mut held = false;
        if let Some(drag) = screen.launch_drag.as_mut() {
            drag.at = (lx, ly);
            let (dx, dy) = (lx - drag.from.0, ly - drag.from.1);
            if !drag.moving && dx * dx + dy * dy > 36.0 {
                drag.moving = true;
                // A drag is not a click: the launcher item is not run.
                screen.pressed = None;
            }
            held |= drag.moving;
            if drag.moving {
                screen.dirty = true;
            }
        }
        let lit = screen.drop_at(lx, ly, side).filter(|drop| {
            held || desk_ids
                .as_ref()
                .is_some_and(|ids| ids.iter().any(|id| lands(*drop, id)))
        });
        if lit != screen.bar_drop {
            screen.bar_drop = lit;
            screen.dirty = true;
        }
    }

    /// A file pressed on the shelf and moved a little: the main loop hands
    /// it to Windows' drag and drop.
    fn drag_from_shelf(&mut self, i: usize, lx: f32, ly: f32) {
        let screen = &mut self.screens[i];
        let moved = screen.shelf_drag.as_ref().is_some_and(|d| {
            let (dx, dy) = (lx - d.from.0, ly - d.from.1);
            dx * dx + dy * dy > 36.0
        });
        if !moved {
            return;
        }
        // Not a click any more, and the window must let the pointer through
        // to whatever is under it.
        screen.pressed = None;
        let Some(drag) = screen.shelf_drag.take() else {
            return;
        };
        if drag.path.exists() {
            self.drag_out = Some(vec![drag.path]);
        } else {
            // Deleted or moved since: nothing to take out.
            self.perform(Action::ShelfRemove(drag.path));
        }
    }

    /// The files dragged out were let go somewhere (or the drag was given
    /// up). `nowhere`: no program took them where they were let go.
    pub fn drag_ended(&mut self, nowhere: bool) {
        self.state.shelf.receiving = false;
        crate::dragdrop::set_own_items(false);
        if let Some(icons) = self.carried_out.take()
            && nowhere
        {
            self.bring_back(&icons);
        }
        self.poll_pointer();
        self.mark_all_dirty();
    }

    /// Puts what was dropped or pasted on the shelf; a picture that is only
    /// a link is fetched first, on a worker.
    fn keep_on_shelf(&mut self, taken: crate::draft::Taken) {
        let crate::draft::Taken { files, picture } = taken;
        if let Some(link) = picture {
            let tx = self.work_tx.clone();
            let control = self.control.0 as isize;
            let _ = thread::Builder::new()
                .name("shelf-picture".into())
                .spawn(move || {
                    let kept = match crate::draft::fetch(&link) {
                        Some(path) => {
                            // Made for the shelf, and not needed now.
                            for file in files {
                                let _ = std::fs::remove_file(file);
                            }
                            vec![path]
                        }
                        None => files,
                    };
                    let _ = tx.send(Work::ShelfKept(kept));
                    wake(control);
                });
            return;
        }
        if files.is_empty() {
            return;
        }
        self.state.shelf.add(files);
        self.state.shelf.save();
        self.request_shelf_thumbs();
        self.mark_all_dirty();
    }

    /// Reads the shelf's pictures that are not there yet, on a worker.
    fn request_shelf_thumbs(&mut self) {
        let shelf = &self.state.shelf;
        let wanted: Vec<PathBuf> = shelf
            .items
            .iter()
            .filter(|p| crate::shelf::is_picture(p) && !shelf.thumbs.contains_key(*p))
            .cloned()
            .collect();
        if wanted.is_empty() {
            return;
        }
        let tx = self.work_tx.clone();
        let control = self.control.0 as isize;
        let _ = thread::Builder::new()
            .name("shelf-thumbs".into())
            .spawn(move || {
                // SAFETY: COM for this worker thread only.
                let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
                for path in wanted {
                    let image = norbanner_shell::wallpaper::thumbnail(&path, 128);
                    let _ = tx.send(Work::ShelfThumb(path, image));
                    wake(control);
                }
            });
    }

    /// Lets desktop items go on the bar: pinned, or put in the folder.
    pub(super) fn drop_on_bar(&mut self, drop: BarDrop, ids: &[String]) {
        for id in ids.iter().filter(|id| lands(drop, id)) {
            match drop {
                BarDrop::Folder(k) => self.add_to_folder(k, id),
                BarDrop::Pins => self.pin_path(id),
            }
        }
    }

    /// Pins a program or shortcut chosen by its path (a game's launcher),
    /// unless it already is.
    pub(super) fn pin_path(&mut self, path: &str) {
        if self
            .pins
            .iter()
            .any(|p| p.id.eq_ignore_ascii_case(path) || p.owns(path))
        {
            return;
        }
        let home = self.pin_destination(self.state.desktops.current);
        let tx = self.work_tx.clone();
        let path = path.to_string();
        let control = self.control.0 as isize;
        let _ = thread::Builder::new().name("pin".into()).spawn(move || {
            // SAFETY: COM for this worker thread only.
            let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
            let _ = tx.send(Work::Pinned(norbanner_shell::pins::Pin::new(&path), home));
            wake(control);
        });
    }

    /// The right-click menu of the app under the pointer, in the bar or the
    /// launcher: pin or unpin it, open another window, close its windows.
    /// (`lx`, `ly`) is the pointer in logical pixels, (`x`, `y`) in the
    /// screen window's pixels.
    fn app_menu(&mut self, i: usize, lx: f32, ly: f32, x: i32, y: i32) {
        use crate::modules::launcher::Kind;
        const PIN: u32 = 1;
        const NEW: u32 = 2;
        const CLOSE: u32 = 3;
        const END: u32 = 5;
        const BRING: u32 = 6;
        const PIN_START: u32 = 7;
        const SHARE_APP: u32 = 8;
        const SHARE_WINDOW: u32 = 9;
        let screen = &self.screens[i];
        let tile = screen
            .bar_state
            .app_tiles
            .iter()
            .find(|(rect, _)| rect.contains(lx, ly))
            .map(|(_, app)| app.clone());
        let on_lyrics = screen
            .hit_at(lx, ly, |k| {
                matches!(k, HitKind::Scroll(Action::LyricsOffset(_)))
            })
            .is_some();
        if tile.is_none() && on_lyrics {
            return self.lyrics_menu(i, x, y);
        }
        let mut from_launcher = false;
        let mut elsewhere = Vec::new();
        let (app_id, windows) = match tile {
            Some(app) => {
                elsewhere = app.elsewhere;
                (app.app_id, app.windows)
            }
            None => {
                let action = screen
                    .hit_at(lx, ly, |k| matches!(k, HitKind::Click(_)))
                    .and_then(|h| match &h.kind {
                        HitKind::Click(action) => Some(action.clone()),
                        _ => None,
                    });
                match action {
                    Some(Action::OpenTrayApp(path)) => {
                        return self.tray_menu(i, &path, x, y);
                    }
                    Some(Action::ShowTrayBubble | Action::RefreshTray) => {
                        return self.tray_bubble_menu(i, x, y);
                    }
                    Some(Action::OpenFolder(crate::modules::bar::MORE)) => return,
                    // One of the apps the bar has no room for.
                    Some(action @ Action::ActivateApp { .. }) => {
                        let hidden = &screen.bar_state.hidden;
                        match hidden.iter().find(|(d, app)| app.action(*d) == action) {
                            Some((_, app)) => {
                                elsewhere.clone_from(&app.elsewhere);
                                (app.app_id.clone(), app.windows.clone())
                            }
                            None => return,
                        }
                    }
                    Some(Action::OpenFolder(k)) => {
                        return self.folder_menu(i, k, x, y);
                    }
                    Some(Action::Launch(id) | Action::LaunchPin(_, id)) => (id, Vec::new()),
                    Some(Action::LauncherApp(id)) => {
                        from_launcher = true;
                        (id, Vec::new())
                    }
                    Some(Action::LauncherRun(n)) => match self.launcher.items.get(n) {
                        Some(item) => match &item.kind {
                            Kind::App(id) => {
                                from_launcher = true;
                                (id.clone(), Vec::new())
                            }
                            _ => return,
                        },
                        None => return,
                    },
                    Some(_) => return,
                    None => {
                        // Right-clicking empty margin inside the open tray
                        // bubble offers the tray refresh menu.
                        if screen.tray.wanted && screen.placements.tray.clip.contains(lx, ly) {
                            return self.tray_bubble_menu(i, x, y);
                        }
                        // The launcher's empty space is not the bar: the
                        // Start menu offers nothing there.
                        if screen.launcher.wanted {
                            return;
                        }
                        // Nothing under the pointer: the menu Windows'
                        // taskbar offers on a right-click of empty space.
                        const TASK_MANAGER: u32 = 1;
                        const PIN_SHORTCUT: u32 = 2;
                        const SWAP: u32 = 3;
                        let s = strings::text();
                        let mut items: Vec<crate::menu::Item> =
                            vec![Some((PIN_SHORTCUT, strings::word("pin_shortcut")))];
                        let shows = |id: &str| {
                            self.config
                                .bar
                                .entries
                                .iter()
                                .any(|e| e.id == id && e.enabled)
                        };
                        if shows("workspaces") && shows("activeWindow") {
                            items.push(Some((SWAP, strings::word("swap_apps_name"))));
                        }
                        items.push(Some((TASK_MANAGER, s.task_manager)));
                        let (owner, left, top) = (screen.hwnd, screen.rect.left, screen.rect.top);
                        match crate::menu::show(self.menu_ctx(), owner, left + x, top + y, &items) {
                            Some(TASK_MANAGER) => self.perform(Action::TaskManager),
                            // The app icons and the app's name trade places
                            // along the bar, on any edge.
                            Some(SWAP) => {
                                self.save_config(|c| {
                                    norbanner_config::swap_apps_and_name(&mut c.bar.entries);
                                });
                            }
                            // Any program or shortcut (a game's launcher):
                            // it joins the bar's pins, at the end.
                            Some(PIN_SHORTCUT) => {
                                if let Some(path) = crate::picker::program(
                                    owner,
                                    strings::word("pin_shortcut_title"),
                                ) {
                                    self.pin_path(&path);
                                }
                            }
                            _ => {}
                        }
                        self.mark_all_dirty();
                        return;
                    }
                }
            }
        };
        let pin = self
            .pins
            .iter()
            .find(|p| p.id.eq_ignore_ascii_case(&app_id) || p.owns(&app_id));
        let pills = self.config.bar.workspaces.pills();
        let desktop = if pills && !from_launcher {
            windows
                .first()
                .or_else(|| elsewhere.first())
                .and_then(|&hwnd| self.state.display_workspace(hwnd))
                .or_else(|| pin.map(|p| self.pin_home(p)))
                .unwrap_or(self.state.desktops.current)
        } else {
            self.state.desktops.current
        };
        let pinned = pin.is_some_and(|p| !pills || self.pin_home(p) == desktop);
        let start_pinned = self
            .config
            .launcher
            .pins
            .iter()
            .any(|id| id.eq_ignore_ascii_case(&app_id));
        let s = strings::text();
        if from_launcher {
            // The Start menu's menu: Windows' own commands for the app,
            // with ours above them (run as administrator, pin).
            use crate::menu::{Entry, ShellChoice, ShellTarget};
            const RUN_AS_ADMIN: u32 = 4;
            let mut ours = vec![
                Entry::Item(
                    PIN_START,
                    if start_pinned {
                        s.unpin_from_start.to_string()
                    } else {
                        s.pin_to_start.to_string()
                    },
                ),
                Entry::Item(
                    PIN,
                    if pinned {
                        s.unpin_from_bar.to_string()
                    } else {
                        s.pin_to_bar.to_string()
                    },
                ),
            ];
            // `runas` works on a file: packaged (Store) apps have none behind
            // their id, so the entry would only fail.
            if can_run_as_admin(&app_id) {
                ours.push(Entry::Item(RUN_AS_ADMIN, s.run_as_admin.to_string()));
            }
            for (id, label) in self.folder_entries(&app_id) {
                ours.push(Entry::Item(id, label));
            }
            let (owner, left, top) = (screen.hwnd, screen.rect.left, screen.rect.top);
            let chosen = crate::menu::show_shell(
                self.menu_ctx(),
                owner,
                left + x,
                top + y,
                &ShellTarget::Item(&app_id),
                &ours,
                false,
            );
            match chosen {
                ShellChoice::Ours(RUN_AS_ADMIN) => self.perform(Action::LaunchAsAdmin(app_id)),
                ShellChoice::Ours(PIN) => self.perform(Action::TogglePin(app_id)),
                ShellChoice::Ours(PIN_START) => self.perform(Action::ToggleLauncherPin(app_id)),
                ShellChoice::Ours(n) if n >= FOLDER_ITEMS => {
                    self.toggle_in_folder((n - FOLDER_ITEMS) as usize, &app_id);
                }
                _ => {}
            }
            self.mark_all_dirty();
            return;
        }
        use crate::menu::Entry;
        let mut items = vec![Entry::Item(
            PIN,
            if pinned {
                s.unpin_from_bar
            } else {
                s.pin_to_bar
            }
            .to_string(),
        )];
        if !windows.is_empty() || !elsewhere.is_empty() {
            items.push(Entry::Item(NEW, s.new_window.to_string()));
        }
        // To the other monitors, or here from them.
        let here = screen.monitor;
        let others: Vec<(u32, isize, String)> = self
            .state
            .monitors
            .iter()
            .filter(|(monitor, _)| *monitor != here)
            .map(|&(monitor, n)| {
                let label = strings::word("move_to_monitor").replace("{}", &n.to_string());
                (
                    MONITOR_ITEMS + n.min(FOLDER_ITEMS - MONITOR_ITEMS - 1),
                    monitor,
                    label,
                )
            })
            .collect();
        if !windows.is_empty() && !others.is_empty() {
            items.push(Entry::Separator);
            items.extend(
                others
                    .iter()
                    .map(|(id, _, label)| Entry::Item(*id, label.clone())),
            );
        }
        // Keep the GUID with the menu item, even if the desktop order changes
        // while the menu is open. An off-monitor pin can still be moved.
        let group = if windows.is_empty() {
            &elsewhere
        } else {
            &windows
        };
        let source = group
            .first()
            .and_then(|hwnd| self.state.window_workspace(*hwnd));
        let workspaces: Vec<_> = self
            .state
            .desktops
            .list
            .iter()
            .enumerate()
            .filter(|(index, _)| source.is_some_and(|from| from != *index))
            .map(|(index, desktop)| {
                let number = (index + 1).to_string();
                let name = desktop
                    .name
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .unwrap_or(&number);
                let label = strings::word("move_to_workspace").replace("{}", name);
                (desktop.id, label)
            })
            .collect();
        let folder_entries = self.folder_entries(&app_id);
        let workspace_start = FOLDER_ITEMS + self.config.bar.folders.len() as u32;
        let sharing = desktops::DesktopSharing::for_windows(group);
        let app_shared = sharing
            .as_ref()
            .and_then(desktops::DesktopSharing::app_shared);
        let window_shared = sharing
            .as_ref()
            .and_then(desktops::DesktopSharing::window_shared);
        if app_shared.is_some() || window_shared.is_some() || !workspaces.is_empty() {
            items.push(Entry::Separator);
        }
        if let Some(on) = app_shared {
            items.push(Entry::Check(
                SHARE_APP,
                strings::word("share_app").into(),
                on,
            ));
        }
        if let Some(on) = window_shared {
            items.push(Entry::Check(
                SHARE_WINDOW,
                strings::word("share_window").into(),
                on,
            ));
        }
        if app_shared != Some(true) && window_shared != Some(true) {
            items.extend(workspaces.iter().enumerate().map(|(index, (_, label))| {
                Entry::Item(workspace_start + index as u32, label.clone())
            }));
        }
        if !elsewhere.is_empty() {
            items.push(Entry::Separator);
            items.push(Entry::Item(BRING, strings::word("bring_here").into()));
        }
        if !windows.is_empty() {
            items.push(Entry::Separator);
            let close = if windows.len() > 1 {
                s.close_windows
            } else {
                s.close_window
            };
            items.push(Entry::Item(CLOSE, close.into()));
            items.push(Entry::Item(END, strings::word("end_task").into()));
        }
        if !folder_entries.is_empty() {
            items.push(Entry::Separator);
            items.extend(
                folder_entries
                    .into_iter()
                    .map(|(id, label)| Entry::Item(id, label)),
            );
        }
        let (owner, left, top) = (screen.hwnd, screen.rect.left, screen.rect.top);
        let chosen = crate::menu::show_entries(self.menu_ctx(), owner, left + x, top + y, &items);
        match chosen {
            Some(PIN) => self.toggle_pin_at(&app_id, desktop),
            Some(action @ (SHARE_APP | SHARE_WINDOW)) if let Some(sharing) = sharing => {
                let result = if action == SHARE_APP {
                    sharing.toggle_app()
                } else {
                    sharing.toggle_window()
                };
                if let Err(error) = result {
                    norbanner_shell::log::line(&format!(
                        "Could not change desktop sharing: {error}"
                    ));
                }
                self.reconcile_desktops();
            }
            Some(n) if n >= workspace_start => {
                if let Some((target, _)) = workspaces.get((n - workspace_start) as usize) {
                    self.perform(Action::MoveToDesktop {
                        windows: group.clone(),
                        target: *target,
                    });
                }
            }
            Some(n) if n >= FOLDER_ITEMS => {
                self.toggle_in_folder((n - FOLDER_ITEMS) as usize, &app_id);
            }
            Some(BRING) => self.perform(Action::MoveWindows {
                windows: elsewhere,
                monitor: here,
            }),
            Some(n) if n >= MONITOR_ITEMS => {
                if let Some(&(_, monitor, _)) = others.iter().find(|(id, _, _)| *id == n) {
                    self.perform(Action::MoveWindows { windows, monitor });
                }
            }
            Some(NEW) => self.perform(Action::Launch(app_id)),
            Some(CLOSE) => shell_launcher::close(&windows),
            Some(END) => self.end_task(&app_id, &windows),
            _ => {}
        }
        self.mark_all_dirty();
    }

    /// Ends an app that does not close, once the user agrees: what was not
    /// saved is lost.
    fn end_task(&mut self, app_id: &str, windows: &[isize]) {
        let title = match self.state.icons.name(app_id) {
            Some(name) => format!("{}: {name}", strings::word("end_task")),
            None => strings::word("end_task").to_string(),
        };
        if !confirm(&title, strings::word("end_task_body")) {
            return;
        }
        if !shell_launcher::end(windows) {
            self.tell(
                crate::modules::notice::Kind::Failed,
                strings::word("end_task_failed"),
                strings::word("end_task_failed_body"),
            );
        }
    }

    /// Context menu for the tray button or empty space in the tray bubble.
    fn tray_bubble_menu(&mut self, i: usize, x: i32, y: i32) {
        use crate::menu::Entry;
        let entries = [Entry::Icon(
            1,
            crate::strings::word("refresh").into(),
            crate::icons::CACHED,
        )];
        let screen = &self.screens[i];
        let (owner, left, top) = (screen.hwnd, screen.rect.left, screen.rect.top);
        if crate::menu::show_entries(self.menu_ctx(), owner, left + x, top + y, &entries) == Some(1)
        {
            self.perform(Action::RefreshTray);
        }
        self.mark_all_dirty();
    }

    /// The menu of an app in the background apps bubble: bring it forward,
    /// open its own menu, show its program in its folder, refresh the tray,
    /// or close it.
    fn tray_menu(&mut self, i: usize, path: &str, x: i32, y: i32) {
        use crate::menu::Entry;
        let word = crate::strings::word;
        let mut entries = vec![Entry::Icon(1, word("open").into(), crate::icons::APPS)];
        // The app's own tray menu, when its icon reached the shell.
        if crate::tray_host::has_icon(path) {
            entries.push(Entry::Icon(
                4,
                word("app_menu").into(),
                crate::icons::SETTINGS,
            ));
        }
        entries.extend([
            Entry::Icon(2, word("reveal").into(), crate::icons::FOLDER),
            Entry::Icon(5, word("refresh").into(), crate::icons::CACHED),
            Entry::Separator,
            Entry::Icon(3, strings::text().tray_close.into(), crate::icons::CLOSE),
        ]);
        let screen = &self.screens[i];
        let (owner, left, top) = (screen.hwnd, screen.rect.left, screen.rect.top);
        let chosen = crate::menu::show_entries(self.menu_ctx(), owner, left + x, top + y, &entries);
        match chosen {
            Some(1) => self.perform(Action::OpenTrayApp(path.to_string())),
            Some(2) => norbanner_shell::desktop_items::reveal(std::path::Path::new(path)),
            Some(3) => self.perform(Action::CloseTrayApp(path.to_string())),
            Some(4) => {
                // Close Norbanner's topmost tray bubble before opening the
                // app's own popup menu so it does not cover or steal focus.
                for screen in &mut self.screens {
                    screen.tray.close_now();
                    screen.dirty = true;
                }
                self.render();
                crate::tray_host::click(path, crate::tray_host::Click::Menu);
                return;
            }
            Some(5) => self.perform(Action::RefreshTray),
            _ => {}
        }
        self.mark_all_dirty();
    }

    /// What menus need to draw themselves.
    fn menu_ctx(&self) -> crate::menu::Ctx<'_> {
        crate::menu::Ctx {
            gpu: &self.gpu,
            palette: self.theme.palette,
            glass: crate::ui::glass(&self.config, &self.theme.palette)
                .map(|(_, c)| (self.config.theme.glass_tint, c)),
            moving: crate::ui::desktop_moves(&self.config, &self.state),
            rounding: self.config.appearance.rounding.scale,
        }
    }

    /// Whether the shell is in its dark mode.
    fn is_dark(&self) -> bool {
        match self.config.theme.mode {
            Mode::Dark => true,
            Mode::Light => false,
            Mode::System => !system::uses_light_theme(),
        }
    }

    /// The Media page shares the lyrics already requested for the island or widgets.
    fn lyrics_wanted(&self) -> bool {
        self.config.dashboard.lyrics || self.desk_wants_lyrics()
    }

    /// The menu of where `song`'s lyrics come from: the services that have
    /// them, and how finely each is timed. `None` until it is looked up.
    fn lyrics_entries(&self, song: &crate::lyrics::Song) -> Option<Vec<crate::menu::Entry>> {
        use crate::menu::Entry;
        let word = crate::strings::word;
        let fetcher = self.lyrics.as_ref()?;
        let Some((versions, auto)) = fetcher.versions(song) else {
            // Still looking: where to look can be changed already.
            return Some(vec![self.lyrics_servers()]);
        };
        // A chosen service that has nothing now leaves the automatic one.
        let chosen = fetcher
            .chosen(song)
            .filter(|&chosen| versions.iter().any(|v| v.source == chosen));
        let name = |source: usize| crate::lyrics::SOURCES[source].0;
        let mut entries = Vec::new();
        if let Some(auto) = versions.get(auto) {
            entries.push(Entry::Check(
                LYRICS_MENU,
                word("lyrics_auto").replace("{}", name(auto.source)),
                chosen.is_none(),
            ));
            entries.push(Entry::Separator);
        }
        entries.extend(versions.iter().map(|version| {
            let timing = word(if norbanner_core::lyrics::word_timed(&version.lines) {
                "lyrics_by_word"
            } else {
                "lyrics_by_line"
            });
            Entry::Check(
                LYRICS_MENU + 1 + version.source as u32,
                timing.replace("{}", name(version.source)),
                chosen == Some(version.source),
            )
        }));
        if !versions.is_empty() {
            entries.push(Entry::Separator);
        }
        entries.push(self.lyrics_servers());
        entries.push(Entry::Icon(
            LYRICS_AGAIN,
            word("lyrics_again").into(),
            crate::icons::RESTART_ALT,
        ));
        Some(entries)
    }

    /// The submenu of where lyrics are looked up: every service, or one.
    fn lyrics_servers(&self) -> crate::menu::Entry {
        use crate::menu::Entry;
        let word = crate::strings::word;
        let only = crate::lyrics::source_of(&self.config.dashboard.lyrics_source);
        let mut servers = vec![
            Entry::Check(LYRICS_SERVER, word("lyrics_all").into(), only.is_none()),
            Entry::Separator,
        ];
        servers.extend(
            crate::lyrics::SOURCES
                .iter()
                .enumerate()
                .map(|(i, (name, ..))| {
                    Entry::Check(
                        LYRICS_SERVER + 1 + i as u32,
                        (*name).to_string(),
                        only == Some(i),
                    )
                }),
        );
        Entry::SubIcon(
            word("lyrics_servers").into(),
            crate::icons::TRAVEL_EXPLORE,
            servers,
        )
    }

    /// Does what was picked in the menu of [`Self::lyrics_entries`].
    fn lyrics_chosen(&mut self, song: &crate::lyrics::Song, id: u32) {
        if id >= LYRICS_SERVER {
            let key = (id - LYRICS_SERVER)
                .checked_sub(1)
                .and_then(|i| crate::lyrics::SOURCES.get(i as usize))
                .map_or("auto", |(_, key, _)| *key);
            self.config.dashboard.lyrics_source = key.into();
            self.save_config(|config| config.dashboard.lyrics_source = key.into());
            self.lyrics_offsets.remove(song);
            self.sync_lyrics();
            self.mark_desks_dirty();
            return;
        }
        let Some(fetcher) = &mut self.lyrics else {
            return;
        };
        if id == LYRICS_AGAIN {
            fetcher.again(song, Some(Duration::from_secs(song.seconds)));
        } else {
            let source = id.checked_sub(LYRICS_MENU + 1).map(|n| n as usize);
            if fetcher.chosen(song) != source {
                fetcher.choose(song, source);
                // It corrected the other version's timing.
                self.lyrics_offsets.remove(song);
            }
        }
        self.sync_lyrics();
        self.mark_desks_dirty();
    }

    /// A click on the bare frame goes to the window beside it, as a click
    /// on the screen's edge does without a frame: the close button of a
    /// maximized window is in the corner, the browser's tabs at the top.
    /// `true` when it went on.
    fn click_through_frame(&mut self, i: usize, lx: f32, ly: f32) -> bool {
        let screen = &mut self.screens[i];
        let (w, h) = screen.placements.size;
        let bar = screen.placements.bar_width;
        let on_bar = screen.show_bar
            && match self.config.bar.side {
                Side::Left => lx < bar,
                Side::Right => lx > w - bar,
                Side::Top => ly < bar,
                Side::Bottom => ly > h - bar,
            };
        if on_bar || screen.is_fullscreen || !screen.scene_bare_frame(lx, ly) {
            return false;
        }
        let (tx, ty) = screen.scene_into_hole(lx, ly);
        let s = screen.scale;
        let target = POINT {
            x: screen.rect.left + (tx * s).round() as i32,
            y: screen.rect.top + (ty * s).round() as i32,
        };
        // The shell lets the mouse through there first: until then the
        // point is the shell's own.
        screen.pointer = Some((tx, ty));
        screen.update_transparency(Some((tx, ty)));
        if !belongs_to_an_app(target) {
            screen.pointer = Some((lx, ly));
            screen.update_transparency(Some((lx, ly)));
            return false;
        }
        click_at(target);
        true
    }

    /// The right-click menu of the lyrics island.
    fn lyrics_menu(&mut self, i: usize, x: i32, y: i32) {
        let Some(song) = self.state.media.as_ref().and_then(song_of) else {
            return;
        };
        let Some(entries) = self.lyrics_entries(&song) else {
            return;
        };
        let screen = &self.screens[i];
        let chosen = crate::menu::show_entries(
            self.menu_ctx(),
            screen.hwnd,
            screen.rect.left + x,
            screen.rect.top + y,
            &entries,
        );
        if let Some(id) = chosen {
            self.lyrics_chosen(&song, id);
        }
    }

    /// Brings the lyrics island up to date with the playing song: looks the
    /// song up if needed, picks the line and word being sung, and sets a
    /// one-shot timer for the next change. Nothing runs in between.
    fn sync_lyrics(&mut self) {
        let now = Instant::now();
        let track = self.state.media.as_ref().filter(|_| self.lyrics_wanted());
        // Only once the player has said how long the song is: without it
        // another recording's timings could be taken (and kept).
        let song = track.and_then(song_of);
        // `None` while not known yet (looking, or the last look failed);
        // `Some(None)` when the song has no synced lyrics.
        if let Some(fetcher) = &mut self.lyrics {
            fetcher.use_source(crate::lyrics::source_of(
                &self.config.dashboard.lyrics_source,
            ));
        }
        let looked = match (&mut self.lyrics, track, &song) {
            (Some(fetcher), Some(track), Some(song)) => {
                fetcher.get(song, track.timeline.map(|timeline| timeline.duration))
            }
            _ => None,
        };
        let waiting = track.is_some() && self.lyrics.is_some() && looked.is_none();
        let lines = looked.flatten();
        let timeline = track.and_then(|track| track.timeline);
        let (Some(lines), Some(song)) = (lines, song) else {
            // SAFETY: Re-arms or stops our own timer.
            unsafe {
                if waiting {
                    // Ask again in a moment: a busy worker, a failed look
                    // (no network yet, the service slow) or a length still
                    // to come all clear up on their own.
                    SetTimer(Some(self.control), TIMER_LYRICS, 5000, None);
                } else {
                    let _ = KillTimer(Some(self.control), TIMER_LYRICS);
                }
            }
            if self.state.lyrics.take().is_some() {
                self.mark_all_dirty();
            }
            return;
        };
        let offset_ms = self.lyrics_offsets.get(&song).copied().unwrap_or(0);
        let position = timeline.map(|timeline| {
            let at = timeline.position_at(now) + LYRICS_LEAD;
            if offset_ms >= 0 {
                at + Duration::from_millis(offset_ms.unsigned_abs().into())
            } else {
                at.saturating_sub(Duration::from_millis(offset_ms.unsigned_abs().into()))
            }
        });
        let current =
            position.and_then(|position| norbanner_core::lyrics::index_at(&lines, position));
        // Whole-line animations need no word steps (and no wake-ups for them).
        let island_by_word =
            crate::modules::lyrics::Mode::from(&self.config.dashboard.lyrics_animation).by_word();
        // The musical wallpaper goes word by word, where it is seen.
        let by_word = island_by_word
            || (self.music_wall() && self.desks.iter().any(|d| !d.covered || d.raised()));
        let words = current
            .zip(position)
            .filter(|_| by_word)
            .map_or(0, |(i, position)| {
                norbanner_core::lyrics::words_at(&lines[i], position)
            });
        let mut dirty = false;
        let mut word_only = false;
        match &mut self.state.lyrics {
            Some(view) if Arc::ptr_eq(&view.lines, &lines) => {
                if view.current != current {
                    view.previous = view.current;
                    view.current = current;
                    view.changed = now;
                    view.previous_words = 0;
                    view.words = words;
                    view.word_changed = now;
                    dirty = true;
                } else if view.words != words {
                    view.previous_words = view.words;
                    view.words = words;
                    view.word_changed = now;
                    word_only = true;
                }
                if view.offset_ms != offset_ms {
                    view.offset_ms = offset_ms;
                    view.offset_changed = Some(now);
                    dirty = true;
                }
            }
            _ => {
                self.state.lyrics = Some(LyricsView {
                    lines: lines.clone(),
                    current,
                    previous: None,
                    changed: now,
                    words,
                    previous_words: 0,
                    word_changed: now,
                    offset_ms,
                    offset_changed: None,
                });
                dirty = true;
            }
        }
        if dirty || (word_only && island_by_word) {
            self.mark_all_dirty();
        } else if word_only {
            self.mark_desks_dirty();
        }
        let next = timeline
            .filter(|timeline| timeline.advancing(now))
            .zip(position)
            .and_then(|(_, position)| {
                let next = if by_word {
                    norbanner_core::lyrics::next_change(&lines, position)
                } else {
                    lines
                        .get(lines.partition_point(|line| line.at <= position))
                        .map(|line| line.at)
                };
                next.map(|next| next.saturating_sub(position))
            });
        // SAFETY: (Re)arms or stops a timer on our own window.
        unsafe {
            match next {
                Some(wait) => {
                    let ms = wait.as_millis().clamp(16, 60_000) as u32;
                    SetTimer(Some(self.control), TIMER_LYRICS, ms, None);
                }
                None => {
                    let _ = KillTimer(Some(self.control), TIMER_LYRICS);
                }
            }
        }
    }

    /// The screen under the pointer, else the first.
    fn pointer_screen(&self) -> Option<usize> {
        let mut point = POINT::default();
        // SAFETY: Out-pointer is a valid local.
        if unsafe { GetCursorPos(&mut point) }.is_ok()
            && let Some(i) = self.screens.iter().position(|s| {
                point.x >= s.rect.left
                    && point.x < s.rect.right
                    && point.y >= s.rect.top
                    && point.y < s.rect.bottom
            })
        {
            return Some(i);
        }
        (!self.screens.is_empty()).then_some(0)
    }

    fn screen_index(&self, hwnd: isize) -> Option<usize> {
        self.screens.iter().position(|s| s.id() == hwnd)
    }

    // ---- drawers -------------------------------------------------------

    fn open_keyboard_drawer(&mut self, index: usize, launcher: bool) {
        self.cancel_pending_focus_return();
        self.cancel_pending_super_tap();
        self.wall_target = None;
        self.close_keyboard_languages();
        let now = Instant::now();
        let scale = self.config.appearance.anim();
        for (i, screen) in self.screens.iter_mut().enumerate() {
            screen.notifications.set(false, scale, now);
            screen.notifications_pinned = false;
            screen.session_pinned = false;
            if let Some(panel) = screen.status_preview.take() {
                panel.drawer(screen).close_now();
            }
            if i != index {
                screen.launcher.set(false, scale, now);
                screen.session.set(false, scale, now);
                screen.battery.set(false, scale, now);
                screen
                    .dash_state
                    .select(crate::modules::dashboard::Page::Dashboard, scale, now);
                screen.set_activatable(false);
            }
        }
        let screen = &mut self.screens[index];
        if launcher {
            screen.session.set(false, scale, now);
            screen.battery.set(false, scale, now);
            if screen.mixer_pinned {
                screen.mixer.set(false, scale, now);
                screen.mixer_pinned = false;
            }
            screen
                .dash_state
                .select(crate::modules::dashboard::Page::Dashboard, scale, now);
            // The dashboard hangs from the top; on short screens the two
            // would meet in the middle, so only one shows.
            screen.dashboard.set(false, scale, now);
            screen.dashboard_pinned = false;
            // The bar's bubbles too, even with the pointer over a window that
            // hides it from the shell (one run as administrator).
            screen.windows.set(false, scale, now);
            screen.folder.set(false, scale, now);
            screen.launcher.set(true, scale, now);
            self.launcher.clear();
            self.launcher.refresh(&self.state.apps, &self.config);
        } else {
            screen.launcher.close_now();
            // The other panels on that side make way for it.
            screen.wifi.set(false, scale, now);
            screen.bluetooth.set(false, scale, now);
            screen.battery.set(false, scale, now);
            screen.mixer.set(false, scale, now);
            screen.mixer_pinned = false;
            screen.session.set(true, scale, now);
            screen.session_pinned = true;
            self.session.focused = None;
        }
        screen.set_activatable(true);
        screen.reveal();
        screen.dirty = true;
        let hwnd = screen.hwnd;
        let id = screen.id();
        let front = tracker::foreground_window();
        if !self.screens.iter().any(|s| s.id() == front) && front != self.control.0 as isize {
            self.previous_front = front;
        }
        self.super_armed = None;
        self.keyboard = Some(id);
        if launcher {
            self.request_visible_icons();
        }
        take_focus(hwnd);
    }

    fn close_keyboard_drawers(&mut self) {
        self.close_keyboard_drawers_inner(false);
    }

    fn close_keyboard_drawers_inner(&mut self, keep_activatable: bool) {
        let now = Instant::now();
        let scale = self.config.appearance.anim();
        self.close_keyboard_languages();
        // The Wi-Fi panel forgets what was typed in it.
        self.state.wifi.password.clear();
        self.state.wifi.selected = None;
        self.state.wifi.reveal = false;
        self.state.bt_panel.selected = None;
        self.state.bt_panel.problem = None;
        for screen in &mut self.screens {
            screen.launcher.set(false, scale, now);
            screen.session.set(false, scale, now);
            screen.session_pinned = false;
            screen.wifi.set(false, scale, now);
            screen.bluetooth.set(false, scale, now);
            screen.battery.set(false, scale, now);
            screen.notifications.set(false, scale, now);
            screen.notifications_pinned = false;
            if let Some(panel) = screen.status_preview.take() {
                panel.drawer(screen).close_now();
            }
            if screen.mixer_pinned {
                screen.mixer.set(false, scale, now);
                screen.mixer_pinned = false;
            }
            if !screen.dashboard.wanted {
                screen
                    .dash_state
                    .select(crate::modules::dashboard::Page::Dashboard, scale, now);
            }
            if !keep_activatable {
                screen.set_activatable(false);
            }
            screen.dirty = true;
        }
        self.keyboard = None;
    }

    fn alt_held() -> bool {
        // SAFETY: Read-only thread key-state query for Alt.
        [VK_MENU, VK_LMENU, VK_RMENU]
            .into_iter()
            .any(|key| unsafe { GetKeyState(i32::from(key.0)) } < 0)
    }

    fn cancel_pending_focus_return(&mut self) {
        if self.pending_focus_return.take().is_some() {
            // SAFETY: Cancels our own window's timer.
            unsafe {
                let _ = KillTimer(Some(self.control), TIMER_RETURN_FOCUS);
            }
        }
    }

    fn close_and_return_focus(&mut self) {
        if Self::alt_held() && self.keyboard.is_some() && self.previous_front != 0 {
            let target = self.previous_front;
            self.close_keyboard_drawers_inner(true);
            self.pending_focus_return = Some((target, Instant::now()));
            // SAFETY: Polls until Alt is released so the previous app never sees Alt key-up.
            unsafe {
                SetTimer(Some(self.control), TIMER_RETURN_FOCUS, 25, None);
            }
        } else {
            self.cancel_pending_focus_return();
            self.close_keyboard_drawers();
            self.return_focus();
        }
    }

    fn clear_super_leader(&mut self) {
        if self.super_leader_until.take().is_some() {
            // SAFETY: Cancels our own window's timer.
            unsafe {
                let _ = KillTimer(Some(self.control), TIMER_SUPER_LEADER);
            }
            if self.state.app_numbers {
                self.show_app_numbers(false);
            }
        }
    }

    fn cancel_pending_super_tap(&mut self) {
        if self.super_single_tap_pending {
            self.super_single_tap_pending = false;
            // SAFETY: Cancels our own window's one-shot timer.
            unsafe {
                let _ = KillTimer(Some(self.control), TIMER_SUPER_SINGLE_TAP);
            }
        }
    }

    fn close_drawers(&mut self, now: Instant) {
        self.close_keyboard_drawers();
        let scale = self.config.appearance.anim();
        for screen in &mut self.screens {
            screen.dashboard.set(false, scale, now);
            screen.dashboard_pinned = false;
            screen.osd.set(false, scale, now);
        }
    }

    fn start_desktop_rename(&mut self, id: windows::core::GUID) {
        let Some(i) = self
            .pointer_screen()
            .or_else(|| self.screens.iter().position(|s| s.dashboard.wanted))
        else {
            return;
        };
        let initial = self
            .state
            .desktops
            .list
            .iter()
            .find(|d| d.id == id)
            .and_then(|d| d.name.clone())
            .unwrap_or_default();
        let front = tracker::foreground_window();
        if !self.screens.iter().any(|s| s.id() == front) {
            self.previous_front = front;
        }
        for (idx, screen) in self.screens.iter_mut().enumerate() {
            if idx == i {
                screen.dash_state.renaming = Some((id, initial.clone()));
                screen.dashboard_pinned = true;
                screen.set_activatable(true);
                screen.dirty = true;
            } else if screen.dash_state.renaming.take().is_some() {
                screen.dashboard_pinned = false;
                screen.set_activatable(false);
                screen.dirty = true;
            }
        }
        let hwnd = self.screens[i].hwnd;
        self.keyboard = Some(self.screens[i].id());
        take_focus(hwnd);
    }

    fn cancel_desktop_rename(&mut self) {
        let mut released = false;
        for screen in &mut self.screens {
            if screen.dash_state.renaming.take().is_some() {
                screen.dashboard_pinned = false;
                screen.set_activatable(false);
                screen.dirty = true;
                released = true;
            }
        }
        if released {
            self.keyboard = None;
            self.return_focus();
        }
    }

    fn close_battery(&mut self) {
        let now = Instant::now();
        let scale = self.config.appearance.anim();
        for screen in &mut self.screens {
            if screen.battery.wanted {
                screen.battery.set(false, scale, now);
                if screen.status_preview == Some(StatusPanel::Battery) {
                    screen.status_preview = None;
                }
                screen.set_activatable(false);
                screen.dirty = true;
            }
        }
        self.keyboard = None;
    }

    /// Hover previews never take focus. A click on a preview keeps its
    /// position and contents, including any scroll or slider state.
    fn toggle_status(&mut self, panel: StatusPanel) {
        let Some(i) = self.pointer_screen() else {
            return;
        };
        if (panel == StatusPanel::Battery && self.state.battery.is_none())
            || (panel == StatusPanel::Notifications
                && (!self.config.notifications.enabled || self.screens[i].is_fullscreen))
        {
            return;
        }
        let preview = self.screens[i].status_preview == Some(panel);
        if !preview
            && self.screens.iter_mut().any(|s| {
                s.status_preview != Some(panel)
                    && (panel != StatusPanel::Audio || s.mixer_pinned)
                    && panel.drawer(s).wanted
            })
        {
            if panel == StatusPanel::Notifications {
                self.return_focus();
            }
            self.close_keyboard_drawers();
            self.screens[i].status_dismissed = Some(panel);
            return;
        }
        if !preview {
            let before = self.leave_control_centre(i);
            let scale = self.config.appearance.anim();
            let now = Instant::now();
            let screen = &mut self.screens[i];
            let drawer = panel.drawer(screen);
            drawer.set(true, scale, now);
            drawer.open_from(before, scale, now);
            if panel == StatusPanel::Notifications {
                screen.dashboard.set(false, scale, now);
                screen.dashboard_pinned = false;
                screen.notification_offset = 0;
                self.state.view_notifications();
            }
        }
        self.pin_status(i, panel);
    }

    fn pin_status(&mut self, i: usize, panel: StatusPanel) {
        let screen = &mut self.screens[i];
        screen.status_preview = None;
        screen.status_dismissed = None;
        screen.dirty = true;
        if panel == StatusPanel::Keyboard {
            // The chosen language applies to the foreground app.
            self.show_keyboard_languages(KEYBOARD_SHOWN);
            return;
        }
        if panel == StatusPanel::Audio {
            screen.mixer_pinned = true;
            screen.mixer_from_bar = true;
        }
        screen.notifications_pinned = panel == StatusPanel::Notifications;
        screen.set_activatable(true);
        let (hwnd, id) = (screen.hwnd, screen.id());
        let front = tracker::foreground_window();
        if !self.screens.iter().any(|s| s.id() == front) && front != self.control.0 as isize {
            self.previous_front = front;
        }
        self.super_armed = None;
        self.keyboard = Some(id);
        take_focus(hwnd);
        match panel {
            StatusPanel::Wifi => {
                self.state.wifi.problem = None;
                self.state.wifi.asks_password = false;
                self.refresh_wifi_if_stale(Duration::from_secs(2));
            }
            StatusPanel::Bluetooth if !self.state.bt_panel.searching => {
                self.bluetooth_work(|| None, true)
            }
            StatusPanel::Audio => {
                self.mixer_asked = None;
                self.mixer_tick();
            }
            _ => {}
        }
    }

    /// Focuses the topmost visible window on the adjacent monitor (-1 = left, 1 = right).
    /// Uses only standard `EnumWindows` + `SetForegroundWindow` (zero hooks, zero `SendInput`).
    fn focus_monitor(&mut self, direction: i8) {
        use windows::Win32::{
            Foundation::{HWND, LPARAM},
            Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromWindow},
            UI::WindowsAndMessaging::{EnumWindows, GetShellWindow, IsIconic},
        };
        use windows::core::BOOL;

        if self.screens.len() < 2 {
            return;
        }
        let front = tracker::foreground_window();
        let current_idx = if front != 0 {
            // SAFETY: Read-only monitor lookup for the current foreground window.
            let mon =
                unsafe { MonitorFromWindow(HWND(front as *mut _), MONITOR_DEFAULTTONEAREST) }.0
                    as isize;
            self.screens
                .iter()
                .position(|s| s.monitor == mon)
                .or_else(|| self.pointer_screen())
        } else {
            self.pointer_screen()
        };
        let Some(current_idx) = current_idx else {
            return;
        };
        let origins: Vec<(i32, i32)> = self
            .screens
            .iter()
            .map(|s| (s.rect.left, s.rect.top))
            .collect();
        let Some(target_idx) = pick_adjacent_monitor(current_idx, &origins, direction) else {
            return;
        };
        let target_monitor = self.screens[target_idx].monitor;

        let mut candidates: std::collections::HashSet<isize> = std::collections::HashSet::new();
        if let Some(list) = self.state.desktop_apps.get(self.state.desktops.current) {
            for app in list {
                for &hwnd in &app.windows {
                    if self.state.window_monitors.get(&hwnd) == Some(&target_monitor) {
                        candidates.insert(hwnd);
                    }
                }
            }
        }
        for &hwnd in &self.state.shared_windows {
            if self.state.window_monitors.get(&hwnd) == Some(&target_monitor) {
                candidates.insert(hwnd);
            }
        }

        // Walk Windows' Z-order top-to-bottom to pick the topmost visible window.
        struct Search<'a> {
            candidates: &'a std::collections::HashSet<isize>,
            found: Option<isize>,
        }
        unsafe extern "system" fn first_match(hwnd: HWND, param: LPARAM) -> BOOL {
            // SAFETY: `param` points to `Search` on the caller's stack for this synchronous call.
            let search = unsafe { &mut *(param.0 as *mut Search<'_>) };
            let raw = hwnd.0 as isize;
            if search.candidates.contains(&raw) {
                // SAFETY: Read-only minimized check.
                if !unsafe { IsIconic(hwnd) }.as_bool() {
                    search.found = Some(raw);
                    return BOOL(0);
                }
            }
            BOOL(1)
        }
        let mut search = Search {
            candidates: &candidates,
            found: None,
        };
        // SAFETY: `search` lives for the entire synchronous EnumWindows call.
        unsafe {
            let _ = EnumWindows(Some(first_match), LPARAM(&raw mut search as isize));
        }

        self.close_keyboard_drawers();
        if let Some(hwnd) = search.found {
            shell_launcher::activate(&[hwnd]);
        } else {
            // Empty target monitor: focus the desktop shell so a game releases cursor lock.
            // SAFETY: Standard foreground call on Explorer's desktop shell window.
            unsafe {
                let shell = GetShellWindow();
                if !shell.is_invalid() {
                    let _ = SetForegroundWindow(shell);
                }
            }
        }
    }

    /// Gives the keyboard back to the app a panel of the shell took it from.
    fn return_focus(&mut self) {
        let front = tracker::foreground_window();
        let app = HWND(self.previous_front as *mut _);
        // SAFETY: A read-only query; a window that is gone reads as false.
        let minimized = unsafe { windows::Win32::UI::WindowsAndMessaging::IsIconic(app) }.as_bool();
        if !minimized && !app.is_invalid() && self.screens.iter().any(|s| s.id() == front) {
            shell_launcher::activate(&[self.previous_front]);
        }
    }

    fn update_language_key(&self) {
        hotkeys::set_language_key(
            self.config.keyboard_switcher() && self.state.keyboard.layouts.len() > 1,
        );
    }

    /// The layouts installed and the one the window in front uses.
    fn refresh_keyboard(&mut self) {
        use norbanner_shell::keyboard;
        let installed = keyboard::installed();
        let known = self.state.keyboard.layouts.iter().map(|l| l.handle);
        let mut changed = !known.eq(installed);
        if changed {
            self.state.keyboard.layouts = keyboard::layouts(strings::word("keyboard_title"));
            self.update_language_key();
        }
        // One just asked for shows at once; the app takes it a moment later.
        // Console windows do not tell theirs (zero).
        if self.language_asked.is_none()
            && let Some(layout) = keyboard::Context::current().map(|c| c.layout)
            && layout != 0
            && let layout = self.state.keyboard.installed(layout)
            && layout != self.state.keyboard.current
        {
            self.state.keyboard.current = layout;
            changed = true;
        }
        let keyboard = &self.state.keyboard;
        self.launcher.layout = keyboard.current;
        if changed {
            self.launcher.layouts = keyboard
                .layouts
                .iter()
                .map(|l| (l.handle, l.name.clone()))
                .collect();
            if self
                .screens
                .iter()
                .any(|s| s.keyboard.wanted || s.launcher.wanted)
            {
                self.mark_screens_dirty();
            } else {
                self.request_bar_frame();
            }
        }
    }

    /// Opens the keyboard languages on the pointer's screen, or closes them.
    /// They never take the focus: the window in front is the one that
    /// changes language.
    fn toggle_keyboard(&mut self) {
        if let Some(i) = self.pointer_screen()
            && self.screens[i].status_preview == Some(StatusPanel::Keyboard)
        {
            self.pin_status(i, StatusPanel::Keyboard);
            return;
        }
        if self.screens.iter().any(|s| s.keyboard.wanted) {
            self.close_keyboard_languages();
            if let Some(i) = self.pointer_screen() {
                self.screens[i].status_dismissed = Some(StatusPanel::Keyboard);
            }
            return;
        }
        self.close_keyboard_drawers();
        self.return_focus();
        self.refresh_keyboard();
        self.show_keyboard_languages(KEYBOARD_SHOWN);
    }

    /// Shows the languages for `time`, and on while the pointer is there.
    fn show_keyboard_languages(&mut self, time: Duration) {
        let Some(i) = self.panel_screen() else {
            return;
        };
        let (scale, now) = (self.config.appearance.anim(), Instant::now());
        for (n, screen) in self.screens.iter_mut().enumerate() {
            // Not over a panel of the same side; the bar's letters tell.
            let busy = screen.wifi.wanted
                || screen.bluetooth.wanted
                || screen.battery.wanted
                || screen.notifications_pinned
                || screen.session_pinned;
            let show = n == i && !screen.is_fullscreen && !busy;
            if screen.status_preview == Some(StatusPanel::Keyboard) {
                screen.status_preview = None;
            }
            screen.keyboard.set(show, scale, now);
            screen.keyboard_until = show.then_some(now + time);
            screen.dirty = true;
        }
        self.keyboard_timer(time);
    }

    fn close_keyboard_languages(&mut self) {
        let (scale, now) = (self.config.appearance.anim(), Instant::now());
        for screen in &mut self.screens {
            if screen.keyboard.wanted {
                if screen.status_preview == Some(StatusPanel::Keyboard) {
                    screen.status_preview = None;
                }
                screen.keyboard.set(false, scale, now);
                screen.keyboard_until = None;
                screen.dirty = true;
            }
        }
    }

    fn keyboard_timer(&self, time: Duration) {
        // SAFETY: One-shot timer on our window.
        unsafe {
            SetTimer(
                Some(self.control),
                TIMER_KEYBOARD,
                time.as_millis() as u32 + 20,
                None,
            );
        }
    }

    /// Asks the window in front to type with the installed layout `layout`.
    fn set_keyboard(&mut self, layout: isize) {
        let Some(context) = norbanner_shell::keyboard::Context::current() else {
            return;
        };
        // Programs running as administrator refuse: the timer sees it.
        let _ = context.request(layout);
        self.language_asked = Some((context, layout));
        self.state.keyboard.current = layout;
        self.mark_all_dirty();
        // SAFETY: One-shot timer on our window.
        unsafe {
            SetTimer(Some(self.control), TIMER_LANGUAGE, 180, None);
        }
    }

    /// A moment after asking: a window that did not change language gets it
    /// through the session, from the shell's own window, and the focus back.
    fn check_language(&mut self) {
        let Some((context, layout)) = self.language_asked.take() else {
            return;
        };
        let now = context.layout_now();
        let front = tracker::foreground_window();
        if self.state.keyboard.installed(now) != layout
            && now != 0
            && front == context.window()
            && let Some(i) = self.pointer_screen()
        {
            self.screens[i].set_activatable(true);
            take_focus(self.screens[i].hwnd);
            if let Err(error) = norbanner_shell::keyboard::activate_session(layout) {
                norbanner_shell::log::line(&format!("keyboard language: {error}"));
            }
            shell_launcher::activate(&[front]);
            self.screens[i].set_activatable(false);
        }
        self.refresh_keyboard();
    }

    /// Windows' Start menu came up although the Windows key opens the
    /// launcher: with a program running as administrator in front (Task
    /// Manager, an installer) Windows keeps the keys from the shell. The
    /// launcher takes its place; Start closes as it loses the focus.
    fn replace_start_menu(&mut self) {
        // SAFETY: One-shot timer on our window.
        unsafe {
            let _ = KillTimer(Some(self.control), TIMER_START);
        }
        if self.start_replaced.is_some() {
            self.hold_launcher_focus();
            return;
        }
        if self.start_checks == 0 || !windows_panel_in_front() {
            self.start_checks = 0;
            return;
        }
        if !start_menu_open() {
            self.start_checks -= 1;
            // SAFETY: As above.
            unsafe {
                SetTimer(Some(self.control), TIMER_START, 40, None);
            }
            return;
        }
        self.start_checks = 0;
        if start_menu::needs_hiding() {
            start_menu::hide();
        }
        if !hotkeys::super_opens_launcher() {
            // Nothing takes its place: it only goes away.
            shell_launcher::press_escape();
            return;
        }
        let Some(i) = self.pointer_screen() else {
            return;
        };
        shell_launcher::claim_input();
        self.start_replaced = Some(Instant::now());
        self.open_keyboard_drawer(i, true);
        self.previous_front = self.last_app;
        self.hold_launcher_focus();
    }

    /// Keeps the keyboard in the launcher while Start closes.
    fn hold_launcher_focus(&mut self) {
        let Some(at) = self.start_replaced else {
            return;
        };
        let launcher = self.screens.iter().find(|s| s.launcher.wanted);
        let Some(hwnd) = launcher
            .map(|s| s.hwnd)
            .filter(|_| at.elapsed() < START_GRACE)
        else {
            self.start_replaced = None;
            return;
        };
        if tracker::foreground_window() != hwnd.0 as isize {
            // Start is still there: Esc closes it.
            if at.elapsed() > Duration::from_millis(150) && windows_panel_in_front() {
                shell_launcher::press_escape();
            }
            shell_launcher::claim_input();
            take_focus(hwnd);
        }
        // SAFETY: One-shot timer on our window.
        unsafe {
            SetTimer(Some(self.control), TIMER_START, 40, None);
        }
    }

    fn refresh_paired_devices(&mut self) {
        if !self.state.bt_panel.searching
            && self.state.bt_panel.busy.is_none()
            && self
                .bluetooth_looked
                .is_none_or(|at| at.elapsed() > Duration::from_secs(20))
        {
            self.bluetooth_work(|| None, false);
        }
    }

    /// Keeps what the user was told, for the notification centre.
    fn remember(&mut self, kind: crate::inbox::Kind, title: &str, body: &str) {
        if !self.config.notifications.enabled {
            return;
        }
        let now = crate::inbox::now();
        self.state.inbox.push(kind, title, body, now);
        // Already in front of the user.
        if self.viewing_notifications() {
            self.state.inbox.see();
        }
        self.mark_all_dirty();
    }

    /// Runs `job` (a Bluetooth change), then a quick look at the paired
    /// devices, and with `search` a search nearby; off the UI thread.
    fn bluetooth_work(
        &mut self,
        job: impl FnOnce() -> Option<Work> + Send + 'static,
        search: bool,
    ) {
        self.bluetooth_looked = Some(Instant::now());
        if search {
            self.state.bt_panel.searching = true;
        }
        let tx = self.work_tx.clone();
        let control = self.control.0 as isize;
        let _ = thread::Builder::new()
            .name("bluetooth".into())
            .spawn(move || {
                // SAFETY: COM for this worker thread only.
                let _ = unsafe {
                    CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED)
                };
                let post = || {
                    // SAFETY: As in `start_workers`.
                    unsafe {
                        let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                            Some(HWND(control as *mut _)),
                            WM_WORKER,
                            WPARAM(0),
                            LPARAM(0),
                        );
                    }
                };
                if let Some(work) = job() {
                    let _ = tx.send(work);
                    post();
                }
                let _ = tx.send(Work::Bluetooth(
                    norbanner_shell::bluetooth::look(None),
                    false,
                ));
                post();
                if search {
                    let found = norbanner_shell::bluetooth::look(Some(Duration::from_secs(8)));
                    let _ = tx.send(Work::Bluetooth(found, true));
                    post();
                }
            });
    }

    /// Runs `job` (a Wi-Fi change) and then a scan, off the UI thread.
    fn wifi_work(&mut self, job: impl FnOnce() -> Option<Work> + Send + 'static) {
        self.state.wifi.scanning = true;
        self.wifi_scanned = Some(Instant::now());
        let tx = self.work_tx.clone();
        let control = self.control.0 as isize;
        let _ = thread::Builder::new().name("wifi".into()).spawn(move || {
            // SAFETY: COM for this worker thread only.
            let _ =
                unsafe { CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) };
            let post = || {
                // SAFETY: As in `start_workers`.
                unsafe {
                    let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                        Some(HWND(control as *mut _)),
                        WM_WORKER,
                        WPARAM(0),
                        LPARAM(0),
                    );
                }
            };
            if let Some(work) = job() {
                let _ = tx.send(work);
                post();
            }
            let _ = tx.send(Work::Wifi(norbanner_shell::wifi::scan()));
            post();
        });
    }

    fn weather_work(&mut self) {
        if self.state.weather.loading {
            return;
        }
        self.state.weather.loading = true;
        self.state.weather.error = None;
        let tx = self.work_tx.clone();
        let control = self.control.0 as isize;
        let location = self.config.services.weather_location.clone();
        let _ = thread::Builder::new()
            .name("weather".into())
            .spawn(move || {
                let result = crate::weather::fetch(&location);
                let _ = tx.send(Work::Weather(location, result));
                wake(control);
            });
    }

    /// Joins the open row's network, with the typed password if it asks
    /// for one (handed to Windows and dropped here).
    fn wifi_connect(&mut self) {
        let view = &mut self.state.wifi;
        let Some(ssid) = view.selected.clone() else {
            return;
        };
        let connected = view
            .report
            .as_ref()
            .is_some_and(|r| r.networks.iter().any(|n| n.ssid == ssid && n.connected));
        if view.joining.is_some() || connected {
            return;
        }
        let password = if view.asks_password {
            if view.password.is_empty() {
                return;
            }
            Some(std::mem::take(&mut view.password))
        } else {
            None
        };
        view.joining = Some(ssid.clone());
        view.problem = None;
        view.reveal = false;
        self.mark_all_dirty();
        self.wifi_work(move || {
            let outcome = norbanner_shell::wifi::connect(&ssid, password.as_deref());
            Some(Work::WifiJoined(ssid, outcome))
        });
    }

    /// A key while the Wi-Fi panel is open; `false` if it is not its.
    fn wifi_key(
        &mut self,
        vk: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY,
        ctrl: bool,
    ) -> bool {
        match vk {
            VK_ESCAPE => {
                if self.state.wifi.selected.is_some() {
                    self.state.wifi.selected = None;
                    self.state.wifi.password.clear();
                } else {
                    self.close_keyboard_drawers();
                }
            }
            VK_RETURN => self.wifi_connect(),
            VK_BACK => {
                if ctrl {
                    self.state.wifi.password.clear();
                } else {
                    self.state.wifi.password.pop();
                }
            }
            _ if ctrl && vk.0 == u16::from(b'V') => {
                let typing = self.state.wifi.asks_password && self.state.wifi.selected.is_some();
                if typing && let Some(text) = clipboard_text(self.control) {
                    let text: String = text.chars().filter(|c| !c.is_control()).collect();
                    self.state.wifi.password.push_str(&text);
                }
            }
            _ => return false,
        }
        self.mark_all_dirty();
        true
    }

    /// Configured fallback screen for `preferred`, or the highest-numbered
    /// screen that does not currently have a fullscreen app.
    #[cfg(feature = "game-safe")]
    fn fallback_non_fullscreen_screen(&self, preferred: Option<usize>) -> Option<usize> {
        if self.game_paused {
            return None;
        }
        let screens: Vec<(isize, &str, bool)> = self
            .screens
            .iter()
            .map(|s| (s.monitor, s.monitor_id.as_str(), s.is_fullscreen))
            .collect();
        pick_fallback_screen(
            preferred,
            &screens,
            &self.state.monitors,
            &self.config.bar.monitors.fullscreen_fallbacks,
        )
    }

    /// Screen where a user-invoked panel (launcher, dashboard, session) should
    /// open. Under `--features game-safe`, redirects away from any fullscreen
    /// game monitor to the configured fallback (or highest-numbered
    /// non-fullscreen monitor) so the game stays uncovered while cleanly
    /// releasing cursor lock.
    pub(super) fn panel_screen(&self) -> Option<usize> {
        let preferred = self.pointer_screen()?;
        #[cfg(feature = "game-safe")]
        if self.game_paused {
            return None;
        }
        #[cfg(feature = "game-safe")]
        if self.screens[preferred].is_fullscreen {
            if self.config.osd.overlay_fullscreen {
                return Some(preferred);
            }
            return self.fallback_non_fullscreen_screen(Some(preferred));
        }
        Some(preferred)
    }

    fn toggle_launcher(&mut self) {
        if !self.config.launcher.enabled {
            return;
        }
        let open = self.screens.iter().any(|s| s.launcher.wanted);
        if open {
            self.close_and_return_focus();
        } else if let Some(i) = self.panel_screen() {
            self.open_keyboard_drawer(i, true);
        } else {
            // All monitors are fullscreen under `game-safe`: focus the desktop
            // cleanly via WM_HOTKEY so the game releases cursor lock without
            // revealing any overlay over it.
            #[cfg(feature = "game-safe")]
            unsafe {
                let shell = windows::Win32::UI::WindowsAndMessaging::GetShellWindow();
                if !shell.is_invalid() {
                    let _ = SetForegroundWindow(shell);
                }
            }
        }
    }

    fn custom_super_target(&self) -> CustomSuperTarget {
        let l = &self.config.launcher;
        if !l.super_key_enabled {
            return CustomSuperTarget::None;
        }
        let matches = |val: &str| {
            val == "custom_super" || val.trim().eq_ignore_ascii_case(l.super_key.trim())
        };
        if matches(&l.hotkey) {
            CustomSuperTarget::Launcher
        } else if l.shortcuts.get("dashboard").is_some_and(|v| matches(v)) {
            CustomSuperTarget::Dashboard
        } else if l.shortcuts.get("workspaces").is_some_and(|v| matches(v)) {
            CustomSuperTarget::Workspaces
        } else {
            CustomSuperTarget::None
        }
    }

    fn trigger_custom_super_target(&mut self, target: CustomSuperTarget) {
        match target {
            CustomSuperTarget::Launcher => self.toggle_launcher(),
            CustomSuperTarget::Dashboard => self.toggle_dashboard_from_hotkey(),
            CustomSuperTarget::Workspaces => {
                self.open_dashboard_page_from_hotkey(crate::modules::dashboard::Page::Workspaces)
            }
            CustomSuperTarget::None => {}
        }
    }

    /// Claims foreground ownership invisibly inside `WM_HOTKEY` while the
    /// custom Super key is held, so a tap on release or a `Super + <key>`
    /// chord can open over any window without flashing the launcher first.
    /// Returns `true` if our shell window now owns foreground.
    fn arm_custom_super(&mut self) -> bool {
        if self.keyboard.is_some() {
            return true;
        }
        #[cfg(feature = "game-safe")]
        let target = self.panel_screen();
        #[cfg(not(feature = "game-safe"))]
        let target = self.pointer_screen();
        let Some(i) = target else {
            return false;
        };
        let front = tracker::foreground_window();
        if !self.screens.iter().any(|s| s.id() == front) && front != self.control.0 as isize {
            self.previous_front = front;
        }
        let screen = &mut self.screens[i];
        screen.set_activatable(true);
        #[cfg(feature = "game-safe")]
        {
            screen.super_holding = true;
        }
        screen.reveal();
        let hwnd = screen.hwnd;
        self.super_armed = Some(i);
        take_focus(hwnd);
        let focused = tracker::foreground_window() == hwnd.0 as isize;
        if !focused {
            self.super_armed = None;
            let screen = &mut self.screens[i];
            screen.set_activatable(false);
            #[cfg(feature = "game-safe")]
            {
                screen.super_holding = false;
                screen.dirty = true;
            }
        }
        focused
    }

    fn disarm_custom_super(&mut self, restore_focus: bool) {
        let Some(i) = self.super_armed.take() else {
            return;
        };
        #[cfg(feature = "game-safe")]
        if let Some(screen) = self.screens.get_mut(i)
            && screen.super_holding
        {
            screen.super_holding = false;
            screen.dirty = true;
        }
        if self.keyboard.is_none()
            && let Some(screen) = self.screens.get_mut(i)
        {
            if restore_focus && !screen.dashboard.wanted {
                if Self::alt_held() && self.previous_front != 0 {
                    let target = self.previous_front;
                    self.pending_focus_return = Some((target, Instant::now()));
                    // SAFETY: Polls until Alt is released so the previous app never sees Alt key-up.
                    unsafe {
                        SetTimer(Some(self.control), TIMER_RETURN_FOCUS, 25, None);
                    }
                } else {
                    screen.set_activatable(false);
                    self.return_focus();
                }
            } else {
                screen.set_activatable(false);
            }
        }
    }

    #[cfg(feature = "game-safe")]
    fn keyboard_repeat_delay_ms() -> u32 {
        use windows::Win32::UI::WindowsAndMessaging::{
            SPI_GETKEYBOARDDELAY, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
        };
        let mut delay = 1u32;
        // SAFETY: Reads the user's configured keyboard repeat delay (0..=3 => 250..=1000 ms).
        let ok = unsafe {
            SystemParametersInfoW(
                SPI_GETKEYBOARDDELAY,
                0,
                Some((&raw mut delay).cast()),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
            .is_ok()
        };
        let step = if ok { delay.min(3) } else { 1 };
        (step + 1) * 250
    }

    #[cfg(feature = "game-safe")]
    fn begin_safe_super_hold(&mut self) {
        self.super_holding = true;
        self.super_hold_used = false;
        // Wait past the OS initial keyboard repeat delay before assuming a
        // WM_KEYUP was lost; once repeats arrive, WM_HOTKEY refreshes the
        // watchdog indefinitely while the user holds Super.
        let initial_ms = Self::keyboard_repeat_delay_ms() + 250;
        // SAFETY: One-shot watchdog / hint timers on our own control window.
        unsafe {
            SetTimer(Some(self.control), TIMER_SUPER_HOLD, initial_ms, None);
            if hotkeys::super_numbers_enabled() && !hotkeys::super_number_desktops() {
                SetTimer(Some(self.control), TIMER_NUMBERS, 350, None);
            }
        }
    }

    #[cfg(feature = "game-safe")]
    fn end_safe_super_hold(&mut self) {
        self.super_holding = false;
        self.super_hold_used = false;
        // SAFETY: Stops watchdog / hint timers on our own control window.
        unsafe {
            let _ = KillTimer(Some(self.control), TIMER_SUPER_HOLD);
            let _ = KillTimer(Some(self.control), TIMER_NUMBERS);
        }
        self.show_app_numbers(false);
        for screen in &mut self.screens {
            if screen.super_holding {
                screen.super_holding = false;
                screen.dirty = true;
            }
        }
    }

    fn key_up(&mut self, vk: u16) {
        #[cfg(feature = "game-safe")]
        if self.super_holding && hotkeys::is_custom_super_release(vk) {
            let used = self.super_hold_used;
            self.end_safe_super_hold();
            if !used {
                self.handle_custom_super_tap();
            } else if self.keyboard.is_none() {
                self.disarm_custom_super(true);
            }
        }
        #[cfg(not(feature = "game-safe"))]
        let _ = vk;
    }

    fn handle_custom_super_tap(&mut self) {
        let now = Instant::now();
        let action = self.config.launcher.super_double_tap.clone();
        let grace = Duration::from_millis(u64::from(
            self.config.launcher.super_double_tap_ms.clamp(100, 600),
        ));
        let double = action != "none"
            && self
                .super_tap_at
                .is_some_and(|prev| now.duration_since(prev) <= grace);
        if double {
            self.cancel_pending_super_tap();
            self.clear_super_leader();
            self.super_tap_at = None;
            match action.as_str() {
                "launcher" => self.toggle_launcher(),
                "commands" => {
                    let prefix = self.config.launcher.action_prefix.clone();
                    if self.screens.iter().any(|s| s.launcher.wanted)
                        && self.launcher.query == prefix
                    {
                        self.toggle_launcher();
                    } else {
                        self.open_launcher_at("");
                    }
                }
                "dashboard" => self.toggle_dashboard_from_hotkey(),
                "workspaces" => {
                    self.open_dashboard_page_from_hotkey(crate::modules::dashboard::Page::Workspaces)
                }
                _ => {}
            }
            if !self
                .screens
                .iter()
                .any(|s| s.launcher.wanted || s.dashboard.wanted)
            {
                self.disarm_custom_super(true);
            } else {
                self.super_armed = None;
            }
            return;
        }
        self.super_tap_at = (action != "none").then_some(now);
        let target = self.custom_super_target();
        let target_open = match target {
            CustomSuperTarget::Launcher => self.screens.iter().any(|s| s.launcher.wanted),
            CustomSuperTarget::Dashboard | CustomSuperTarget::Workspaces => {
                self.screens.iter().any(|s| s.dashboard.wanted)
            }
            CustomSuperTarget::None => false,
        };
        let has_double = action != "none";
        #[cfg(feature = "game-safe")]
        let has_leader = self.config.launcher.super_numbers_enabled;
        #[cfg(not(feature = "game-safe"))]
        let has_leader = false;
        let defer = self.config.launcher.super_defer_launcher
            && target != CustomSuperTarget::None
            && !target_open
            && (has_double || has_leader);
        if defer && self.arm_custom_super() {
            let wait_ms = self.config.launcher.super_double_tap_ms.clamp(100, 600);
            self.super_single_tap_pending = true;
            // SAFETY: One-shot timer on our own window to open target if no
            // second tap or leader digit arrives in time.
            unsafe {
                SetTimer(Some(self.control), TIMER_SUPER_SINGLE_TAP, wait_ms, None);
            }
            #[cfg(feature = "game-safe")]
            if has_leader {
                let leader_ms = self.config.launcher.super_leader_ms.clamp(250, 3000);
                self.super_leader_until =
                    Some(Instant::now() + Duration::from_millis(u64::from(leader_ms)));
                if self.config.launcher.super_numbers != "desktops" {
                    self.show_app_numbers(true);
                }
                // SAFETY: One-shot leader window timer on our own window.
                unsafe {
                    SetTimer(Some(self.control), TIMER_SUPER_LEADER, leader_ms, None);
                }
            }
            return;
        }
        #[cfg(feature = "game-safe")]
        {
            let leader_enabled = self.config.launcher.super_numbers_enabled;
            let leader_ms = self.config.launcher.super_leader_ms.clamp(250, 3000);
            let show_nums = self.config.launcher.super_numbers != "desktops";
            if target != CustomSuperTarget::None {
                self.trigger_custom_super_target(target);
                let open = match target {
                    CustomSuperTarget::Launcher => self.screens.iter().any(|s| s.launcher.wanted),
                    CustomSuperTarget::Dashboard | CustomSuperTarget::Workspaces => {
                        self.screens.iter().any(|s| s.dashboard.wanted)
                    }
                    CustomSuperTarget::None => false,
                };
                if open {
                    self.super_armed = None;
                    if leader_enabled {
                        self.super_leader_until =
                            Some(Instant::now() + Duration::from_millis(u64::from(leader_ms)));
                        if show_nums {
                            self.show_app_numbers(true);
                        }
                        // SAFETY: One-shot leader window timer on our own window.
                        unsafe {
                            SetTimer(Some(self.control), TIMER_SUPER_LEADER, leader_ms, None);
                        }
                    } else {
                        self.clear_super_leader();
                    }
                } else {
                    self.clear_super_leader();
                    self.disarm_custom_super(true);
                }
            } else if leader_enabled && self.arm_custom_super() {
                self.super_leader_until =
                    Some(Instant::now() + Duration::from_millis(u64::from(leader_ms)));
                if show_nums {
                    self.show_app_numbers(true);
                }
                // SAFETY: One-shot leader window timer on our own window.
                unsafe {
                    SetTimer(Some(self.control), TIMER_SUPER_LEADER, leader_ms, None);
                }
            } else {
                self.disarm_custom_super(true);
            }
            return;
        }
        #[cfg(not(feature = "game-safe"))]
        {
            self.trigger_custom_super_target(target);
            if !self
                .screens
                .iter()
                .any(|s| s.launcher.wanted || s.dashboard.wanted)
            {
                self.disarm_custom_super(true);
            } else {
                self.super_armed = None;
            }
        }
    }

    /// Reads how the screens show the picture, after changing it to `mode`
    /// if one is given: Windows can take some seconds over it.
    fn projection_work(&mut self, mode: Option<norbanner_shell::projection::Projection>) {
        use norbanner_shell::projection;
        if mode.is_none() && self.projection_pending {
            return;
        }
        self.projection_pending = true;
        let tx = self.work_tx.clone();
        let control = self.control.0 as isize;
        if thread::Builder::new()
            .name("projection".into())
            .spawn(move || {
                let done = mode.is_none_or(projection::set);
                let _ = tx.send(Work::Projection(projection::read(), done));
                // SAFETY: As in `start_workers`.
                unsafe {
                    let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                        Some(HWND(control as *mut _)),
                        WM_WORKER,
                        WPARAM(0),
                        LPARAM(0),
                    );
                }
            })
            .is_err()
        {
            self.projection_pending = false;
        }
    }

    fn read_night_light(&mut self) {
        let on = norbanner_shell::night_light::is_on();
        if self.state.night_light != on {
            self.state.night_light = on;
            self.mark_all_dirty();
        }
    }

    fn control_centre_opened(&mut self) {
        self.session.projecting = false;
        self.read_night_light();
        self.projection_work(None);
        self.refresh_wifi_if_stale(Duration::from_secs(30));
    }

    /// Share a recent scan between the control centre and the Wi-Fi drawer.
    fn refresh_wifi_if_stale(&mut self, max_age: Duration) {
        if !self.state.wifi.scanning
            && self.state.wifi.joining.is_none()
            && self.wifi_scanned.is_none_or(|at| at.elapsed() > max_age)
        {
            self.wifi_work(|| None);
        }
    }

    /// Closes every panel, for another to open on screen `index`. One asked
    /// for from the control centre comes out of the same place: it takes
    /// over at once and goes on from where that was, which is returned.
    fn leave_control_centre(&mut self, index: usize) -> f32 {
        let now = Instant::now();
        let before = self.screens[index].session.progress(now).clamp(0.0, 1.0);
        self.close_keyboard_drawers();
        self.screens[index].session.close_now();
        self.screens[index].notifications.close_now();
        self.screens[index].tray.close_now();
        before
    }

    /// The timer, once a second: what is left of it, or its end.
    fn timer_tick(&mut self, now: Instant) {
        if let Some(timer) = self.state.timer {
            if now >= timer.ends {
                self.state.timer = None;
                let minutes = timer.total.as_secs().div_ceil(60);
                self.state.timer_done = Some((now, minutes));
                norbanner_shell::sound::alarm();
                self.remember(
                    crate::inbox::Kind::Timer,
                    strings::word("timer_done"),
                    &format!("{minutes} min"),
                );
                self.mark_all_dirty();
            }
            for screen in &mut self.screens {
                screen.dirty |= screen.session.wanted;
            }
        }
        if let Some((at, _)) = self.state.timer_done
            && now.duration_since(at) > Duration::from_secs(60)
        {
            self.state.timer_done = None;
            self.mark_all_dirty();
        }
    }

    fn toggle_session(&mut self) {
        if !self.config.session.enabled {
            return;
        }
        // Opened by the pointer over the power button: the click keeps it.
        let pinned = self
            .screens
            .iter()
            .any(|s| s.session.wanted && s.session_pinned);
        if pinned {
            self.close_and_return_focus();
            for screen in &mut self.screens {
                screen.session_dismissed = true;
            }
        } else if let Some(i) = self.panel_screen() {
            self.open_keyboard_drawer(i, false);
            self.control_centre_opened();
        }
    }

    fn focus_dashboard_screen(&mut self, index: usize) {
        self.cancel_pending_focus_return();
        let front = tracker::foreground_window();
        if !self.screens.iter().any(|s| s.id() == front) && front != self.control.0 as isize {
            self.previous_front = front;
        }
        let screen = &mut self.screens[index];
        screen.set_activatable(true);
        screen.reveal();
        let (hwnd, id) = (screen.hwnd, screen.id());
        self.keyboard = Some(id);
        take_focus(hwnd);
    }

    fn toggle_dashboard_from_hotkey(&mut self) {
        if !self.config.dashboard.enabled {
            return;
        }
        let Some(i) = self.panel_screen() else {
            #[cfg(feature = "game-safe")]
            unsafe {
                let shell = windows::Win32::UI::WindowsAndMessaging::GetShellWindow();
                if !shell.is_invalid() {
                    let _ = SetForegroundWindow(shell);
                }
            }
            return;
        };
        self.toggle_dashboard();
        if self.screens[i].dashboard.wanted {
            self.focus_dashboard_screen(i);
        } else {
            self.close_and_return_focus();
        }
    }

    fn open_dashboard_page_from_hotkey(&mut self, page: crate::modules::dashboard::Page) {
        if !self.config.dashboard.enabled {
            return;
        }
        let Some(i) = self.panel_screen() else {
            #[cfg(feature = "game-safe")]
            unsafe {
                let shell = windows::Win32::UI::WindowsAndMessaging::GetShellWindow();
                if !shell.is_invalid() {
                    let _ = SetForegroundWindow(shell);
                }
            }
            return;
        };
        self.open_dashboard_page(page);
        if self.screens[i].dashboard.wanted {
            self.focus_dashboard_screen(i);
        } else {
            self.close_and_return_focus();
        }
    }

    fn toggle_dashboard(&mut self) {
        if !self.config.dashboard.enabled {
            return;
        }
        let Some(i) = self.panel_screen() else {
            return;
        };
        let now = Instant::now();
        let scale = self.config.appearance.anim();
        let screen = &mut self.screens[i];
        let open = !screen.dashboard.wanted;
        let notification_open = screen.notifications.wanted;
        let launcher_open = screen.launcher.wanted;
        if open && launcher_open {
            // Hand off in one frame so the two drawers never overlap.
            screen.launcher.close_now();
        }
        screen.dashboard.set(open, scale, now);
        screen.dashboard_pinned = open;
        if open {
            screen.reveal();
        }
        screen.dirty = true;
        if open {
            match screen.dash_state.page {
                crate::modules::dashboard::Page::Dashboard => {
                    self.state.usage = self.sampler.sample()
                }
                crate::modules::dashboard::Page::Notifications => self.state.view_notifications(),
                _ => {}
            }
            // Keep the launcher's focus until the dashboard closes. Giving
            // it back now would immediately hide the shell over a game.
            if notification_open {
                self.return_focus();
            }
            if launcher_open || notification_open {
                self.close_keyboard_drawers();
            }
        } else {
            screen
                .dash_state
                .select(crate::modules::dashboard::Page::Dashboard, scale, now);
            if self.keyboard.is_none() {
                self.return_focus();
            }
        }
        self.keep_spectrum();
        self.sync_lyrics();
        if open && self.weather_stale() {
            self.weather_work();
        }
    }

    /// Opens the dashboard directly on `page` (and pins it); pressing the same
    /// tab's shortcut again while it is already showing closes the dashboard.
    fn open_dashboard_page(&mut self, page: crate::modules::dashboard::Page) {
        use crate::modules::dashboard::Page;
        if !self.config.dashboard.enabled {
            return;
        }
        if page == Page::Notifications && !self.config.notifications.enabled {
            return;
        }
        let Some(i) = self.panel_screen() else {
            return;
        };
        let now = Instant::now();
        let scale = self.config.appearance.anim();
        if self.screens[i].dashboard.wanted && self.screens[i].dash_state.page == page {
            self.toggle_dashboard();
            return;
        }
        // Never both: the dashboard asks the launcher to make way (which
        // also resets the page, so this comes first).
        let notification_open = self.screens[i].notifications.wanted;
        if notification_open {
            self.return_focus();
        }
        if self.screens[i].launcher.wanted || notification_open {
            self.close_keyboard_drawers();
        }
        let screen = &mut self.screens[i];
        screen.dash_state.select(page, scale, now);
        screen.dashboard.set(true, scale, now);
        screen.dashboard_pinned = true;
        screen.reveal();
        screen.dirty = true;
        match page {
            Page::Dashboard => {
                self.state.usage = self.sampler.sample();
                self.keep_spectrum();
            }
            Page::Weather => {
                if self.weather_stale() {
                    self.weather_work();
                }
            }
            Page::Media => self.keep_spectrum(),
            Page::Notifications => self.state.view_notifications(),
            Page::Workspaces => {}
        }
    }

    /// The bar's weather item: the dashboard opens (and stays, as after a
    /// click) on its weather page; a second click closes it again.
    fn open_weather(&mut self) {
        self.open_dashboard_page(crate::modules::dashboard::Page::Weather);
    }

    /// Whether the weather should be looked up again: never looked up, or
    /// the last look is old (sooner after a failure).
    fn weather_stale(&self) -> bool {
        let view = &self.state.weather;
        if view.loading {
            return false;
        }
        let wait = if view.error.is_some() { 120 } else { 30 * 60 };
        view.fetched
            .is_none_or(|at| at.elapsed() > Duration::from_secs(wait))
    }

    /// Whether the bar shows the weather, so it is kept up to date without
    /// the dashboard being open.
    fn bar_shows_weather(&self) -> bool {
        self.config
            .bar
            .entries
            .iter()
            .any(|e| e.enabled && e.id == "weather")
    }

    /// Whether the bar shows Claude Code's plan quota, so it is kept up to
    /// date without a desktop widget.
    fn bar_shows_claude(&self) -> bool {
        self.config
            .bar
            .entries
            .iter()
            .any(|e| e.enabled && e.id == "claudeQuota")
    }

    /// Settings found a newer version (and the user installs by hand): it
    /// is remembered as pending, and its bubble comes out unless the user
    /// put it off a moment ago.
    fn update_available(&mut self, version: &str) {
        let version = version.trim_start_matches('v');
        if !self.config.general.check_updates || !newer(version, env!("CARGO_PKG_VERSION")) {
            return;
        }
        if self.update_check.pending.as_deref() != Some(version) {
            self.update_check.pending = Some(version.to_string());
            self.update_check.snoozed = None;
            self.update_check
                .save(&update_check_path(&self.config_path));
        }
        self.remind_update();
    }

    /// Wallpaper Engine started (`folder`: its folder) or closed. While it
    /// runs its wallpaper has priority: Norbanner's desktop stops drawing
    /// its own over it, so the moving wallpaper shows, and the shell's
    /// colours follow it (its config file is watched). Once it closes,
    /// Norbanner's wallpaper comes back.
    fn engine_changed(&mut self, folder: Option<PathBuf>) {
        self.state.engine = folder.is_some();
        self.engine_wallpaper = None;
        self.wallpaper_stamp = None;
        self.engine_watch = folder.and_then(|folder| {
            FileWatch::new(&folder, self.control.0 as isize, WM_ENGINE_WALLPAPER)
        });
        self.wallpaper_forced = true;
        // SAFETY: One-shot timer on our window: the colours are read again.
        unsafe {
            SetTimer(Some(self.control), TIMER_WALLPAPER, 400, None);
        }
        self.mark_desks_dirty();
        self.mark_all_dirty();
    }

    /// At start: a pending version that is now the running one was just
    /// installed, and the bubble says so; one still waiting comes back.
    fn resume_update(&mut self) {
        let current = env!("CARGO_PKG_VERSION");
        if let Some(pending) = self.update_check.pending.clone()
            && !newer(&pending, current)
        {
            self.update_check.pending = None;
            self.update_check.snoozed = None;
            self.update_check
                .save(&update_check_path(&self.config_path));
            if pending == current {
                self.remember(
                    crate::inbox::Kind::Update,
                    &format!("Norbanner {pending}"),
                    strings::word("inbox_updated"),
                );
                self.state.update = Some(pending);
                self.state.update_status = crate::modules::update::UpdateStatus::Done;
                self.update_done = Some(Instant::now());
            }
        }
        self.remind_update();
    }

    /// Brings the bubble of the pending update back once "Later" is over.
    fn remind_update(&mut self) {
        if self.state.update.is_some() || !self.config.general.check_updates {
            return;
        }
        let Some(pending) = self.update_check.pending.clone() else {
            return;
        };
        if self
            .update_check
            .snoozed
            .is_some_and(|until| SystemTime::now() < until)
            || !newer(&pending, env!("CARGO_PKG_VERSION"))
        {
            return;
        }
        if self.state.update.as_ref() != Some(&pending) {
            self.remember(
                crate::inbox::Kind::Update,
                &format!("Norbanner {pending}"),
                strings::word("inbox_update"),
            );
        }
        self.state.update = Some(pending);
        self.state.update_status = crate::modules::update::UpdateStatus::Offered;
        self.mark_all_dirty();
    }

    /// Once a day, while the user is away, starts Settings in the
    /// background: it looks for a newer version, then installs it or tells
    /// the shell (Settings → automatic updates). The shell itself never
    /// touches the network.
    fn maybe_check_for_update(&mut self) {
        if !self.config.general.check_updates
            || self.state.update.is_some()
            || !self.update_check.due(SystemTime::now())
            || idle_for() < UPDATE_IDLE
        {
            return;
        }
        let Some(settings) = settings_exe() else {
            return;
        };
        // Recorded first: a failing start is not retried every minute.
        self.update_check.last = Some(SystemTime::now());
        self.update_check
            .save(&update_check_path(&self.config_path));
        if let Err(error) = std::process::Command::new(&settings)
            .arg("--update")
            .spawn()
        {
            norbanner_shell::log::line(&format!("could not look for updates: {error}"));
        }
    }

    fn show_osd_unless_bar_mixer(&mut self) {
        let target = {
            #[cfg(feature = "game-safe")]
            {
                let pointer = self.pointer_screen();
                if !self.game_paused
                    && self.config.osd.overlay_fullscreen
                    && pointer.is_some_and(|i| self.screens[i].is_fullscreen)
                {
                    pointer
                } else {
                    self.osd_target_screen(pointer)
                }
            }
            #[cfg(not(feature = "game-safe"))]
            {
                self.pointer_screen()
            }
        };
        if target.is_some_and(|i| self.screens[i].mixer_from_bar) {
            return;
        }
        if let Some(i) = target {
            self.show_osd_on(i);
        }
    }

    #[cfg(feature = "game-safe")]
    fn osd_target_screen(&self, preferred: Option<usize>) -> Option<usize> {
        if self.game_paused {
            return None;
        }
        let i = preferred?;
        if self.screens[i].is_fullscreen {
            self.fallback_non_fullscreen_screen(Some(i))
        } else {
            Some(i)
        }
    }

    /// Asks for every screen's brightness, which arrives as work.
    fn read_brightness(&self) {
        if let Some(tx) = &self.brightness_tx {
            for screen in &self.screens {
                let _ = tx.send((screen.monitor, None));
            }
        }
    }

    /// Brings the sliders out on the pointer's screen (or, under `game-safe`,
    /// the highest-numbered non-fullscreen monitor if the pointer is on a game).
    fn show_osd(&mut self) {
        if let Some(i) = self.pointer_screen() {
            self.show_osd_on(i);
        }
    }

    fn show_osd_on(&mut self, i: usize) {
        #[cfg(feature = "game-safe")]
        {
            if !self.game_paused
                && self.config.osd.enabled
                && self.config.osd.overlay_fullscreen
                && self.screens.get(i).is_some_and(|s| s.is_fullscreen)
                && !self.screens.iter().any(|s| s.session.wanted)
            {
                let screen = &self.screens[i];
                self.bounded_osd.request(
                    &self.config,
                    screen.rect,
                    screen.scale,
                    screen.monitor,
                    Instant::now(),
                );
                // SAFETY: One-shot timer on our window (re-armed on every change).
                unsafe {
                    SetTimer(
                        Some(self.control),
                        TIMER_OSD,
                        self.config.osd.hide_delay + 20,
                        None,
                    );
                }
                return;
            }
            self.bounded_osd.hide();
        }
        #[cfg(feature = "game-safe")]
        let Some(i) = self.osd_target_screen(Some(i)) else {
            return;
        };
        // The control centre has the same sliders.
        if !self.config.osd.enabled || self.screens.iter().any(|s| s.session.wanted) {
            return;
        }
        let now = Instant::now();
        let delay = Duration::from_millis(u64::from(self.config.osd.hide_delay));
        let screen = &mut self.screens[i];
        screen.osd_state.until = Some(now + delay);
        screen.osd.set(true, self.config.appearance.anim(), now);
        screen.dirty = true;
        if self.config.osd.enable_mixer && !self.mixer_pending {
            self.request_mixer_refresh(now);
        }
        // SAFETY: One-shot timer on our window (re-armed on every change).
        unsafe {
            SetTimer(
                Some(self.control),
                TIMER_OSD,
                self.config.osd.hide_delay + 20,
                None,
            );
        }
    }

    // ---- actions -------------------------------------------------------

    /// A session action from the control centre, the launcher or IPC. Shut
    /// down and restart ask first when `session.confirm_power` is on; once
    /// confirmed (or when they do not ask) they run as they always did.
    fn session_action(&mut self, action: shell_session::Action) {
        // A request already waiting for its answer is not asked again, and no
        // other session action runs behind the question.
        if self.state.confirm_power.is_some() {
            return;
        }
        self.perform(Action::CloseDrawers);
        if self.config.session.confirm_power
            && crate::modules::confirm::needs_confirmation(action)
            && self.after_overlay.is_none()
        {
            self.state.confirm_power = Some(crate::modules::confirm::Confirm::new(action));
            self.focus_confirm();
            self.mark_all_dirty();
            return;
        }
        self.run_session(action);
    }

    /// Gives the keyboard to the main screen (where the power confirmation's
    /// card shows) so Esc and Enter reach it even when the control centre was
    /// only hovered open; without a primary flag, the pointer's screen.
    fn focus_confirm(&mut self) {
        let primary = self
            .screens
            .iter()
            .position(|s| s.primary)
            .or_else(|| self.pointer_screen());
        #[cfg(feature = "game-safe")]
        let Some(i) = primary.and_then(|i| {
            if self.game_paused || self.screens[i].is_fullscreen {
                self.fallback_non_fullscreen_screen(Some(i))
            } else {
                Some(i)
            }
        }) else {
            return;
        };
        #[cfg(not(feature = "game-safe"))]
        let Some(i) = primary else {
            return;
        };
        let front = tracker::foreground_window();
        if !self.screens.iter().any(|s| s.id() == front) {
            self.previous_front = front;
        }
        let screen = &mut self.screens[i];
        screen.set_activatable(true);
        let (hwnd, id) = (screen.hwnd, screen.id());
        self.keyboard = Some(id);
        take_focus(hwnd);
    }

    /// Lets the keyboard go back to the app it came from when the
    /// confirmation closes.
    fn release_confirm_focus(&mut self) {
        for screen in &mut self.screens {
            screen.set_activatable(false);
        }
        self.keyboard = None;
        self.return_focus();
    }

    /// Does a session action now: its Game Over screen first when the
    /// shutdown animation is on, then Windows' own action.
    fn run_session(&mut self, action: shell_session::Action) {
        use crate::modules::overlay::{Farewell, Overlay};
        let farewell = match action {
            shell_session::Action::Shutdown => Some(Farewell::Shutdown),
            shell_session::Action::Reboot => Some(Farewell::Restart),
            shell_session::Action::Logout => Some(Farewell::Logout),
            shell_session::Action::Sleep | shell_session::Action::Hibernate => {
                Some(Farewell::Sleep)
            }
            shell_session::Action::Lock => None,
        };
        if let Some(farewell) = farewell
            && self.config.appearance.shutdown_animation
            && self.after_overlay.is_none()
        {
            self.after_overlay = Some(action);
            self.state.overlay = Some(Overlay::Bye(Instant::now(), farewell));
            self.mark_all_dirty();
            return;
        }
        if let Err(error) = shell_session::run_with_window(action, self.control) {
            norbanner_shell::log::line(&format!("session action failed: {error}"));
        }
    }

    pub fn perform(&mut self, action: Action) {
        let now = Instant::now();
        // While the power confirmation shows, only its own answers act: clicks
        // and shortcuts must not reach the UI behind it.
        if self.state.confirm_power.is_some()
            && !matches!(
                action,
                Action::ConfirmPower
                    | Action::CancelPower
                    | Action::IgnoreClick
                    | Action::Session(_)
            )
        {
            return;
        }
        match action {
            Action::ToggleNotifications => self.toggle_status(StatusPanel::Notifications),
            Action::NotificationPanel
            | Action::ToggleNotificationQuiet
            | Action::ScrollNotifications(_, _)
            | Action::OpenNotification(_)
            | Action::DismissNotification(_)
            | Action::DismissBanner(_)
            | Action::InboxRemove(_)
            | Action::ClearNotifications
            | Action::OpenWindowsNotifications => self.notification_action(action),
            Action::ToggleLauncher => self.toggle_launcher(),
            Action::LauncherCommands => self.open_launcher_at(""),
            Action::ToggleSession => self.toggle_session(),
            Action::ToggleDashboard => self.toggle_dashboard(),
            Action::DashboardPage(page) => {
                let Some(i) = self.pointer_screen() else {
                    return;
                };
                if page == crate::modules::dashboard::Page::Notifications {
                    if !self.config.notifications.enabled {
                        return;
                    }
                    self.state.view_notifications();
                }
                let now = Instant::now();
                let visible = self.screens[i].dashboard.wanted;
                self.screens[i]
                    .dash_state
                    .select(page, self.config.appearance.anim(), now);
                if visible && matches!(page, crate::modules::dashboard::Page::Dashboard) {
                    self.state.usage = self.sampler.sample();
                }
                self.screens[i].dirty = true;
                if visible {
                    self.keep_spectrum();
                    self.sync_lyrics();
                }
                if visible
                    && page == crate::modules::dashboard::Page::Weather
                    && self.weather_stale()
                {
                    self.weather_work();
                }
            }
            Action::OpenDashboardPage(page) => self.open_dashboard_page(page),
            Action::OpenWeather => self.open_weather(),
            Action::RefreshWeather => self.weather_work(),
            Action::CloseDrawers => {
                if self.keyboard.is_none() && self.screens.iter().any(|s| s.dashboard.wanted) {
                    self.return_focus();
                }
                self.close_drawers(now);
            }
            Action::LaunchPin(index, id)
                if self.config.bar.workspaces.pills()
                    && (index != self.state.desktops.current || self.desktop_switch.is_some()) =>
            {
                self.close_keyboard_drawers();
                self.request_desktop(index, false, Vec::new(), Some(id));
            }
            Action::LaunchPin(_, id) | Action::Launch(id) | Action::LauncherApp(id) => {
                self.launcher.record(&id);
                self.close_keyboard_drawers();
                shell_launcher::open_detached(&id);
            }
            Action::LaunchAsAdmin(id) => {
                self.launcher.record(&id);
                self.close_keyboard_drawers();
                shell_launcher::open_as_admin_detached(&id);
            }
            Action::LauncherRun(index) => match self.launcher.run(index, &self.config) {
                Some(action) => {
                    // Commands that show their result in the launcher keep
                    // it open (the look, the wallpaper gallery); the rest
                    // close it first, so what they open isn't behind it.
                    let stays = matches!(
                        action,
                        Action::SetVariant(_)
                            | Action::SetMode(_)
                            | Action::ToggleNeon
                            | Action::ToggleLiquidGlass
                            | Action::ToggleDesktopIcons
                            | Action::NextWallpaper
                            | Action::StopLiveWallpaper
                            | Action::ToggleMusicWall
                            | Action::SetWallpaper(_)
                    );
                    if !stays && !matches!(action, Action::CopyText(_) | Action::Launch(_)) {
                        self.close_keyboard_drawers();
                        // The window that was in front is the one that
                        // changes language.
                        if matches!(action, Action::SetKeyboard(_)) {
                            self.return_focus();
                        }
                    }
                    self.perform(action);
                    if stays && !self.launcher.in_gallery() {
                        // "Turn on" becomes "turn off".
                        self.refresh_launcher();
                    }
                }
                None => self.refresh_launcher(),
            },
            Action::LauncherListScroll(delta) => {
                self.launcher.scroll_list(delta * 3);
                self.request_visible_icons();
                self.mark_all_dirty();
            }
            Action::LauncherView(view) => {
                // From the sidebar, over the results of a search.
                if !self.launcher.home {
                    self.launcher.clear();
                    self.refresh_launcher();
                }
                self.launcher.show(view);
                self.request_visible_icons();
                self.mark_all_dirty();
            }
            Action::Screenshot => {
                self.close_keyboard_drawers();
                // After the launcher has slid away, or it would be in the
                // picture.
                let _ = thread::Builder::new().name("screenshot".into()).spawn(|| {
                    thread::sleep(Duration::from_millis(320));
                    open_uri("ms-screenclip:");
                });
            }
            Action::ClipboardHistory | Action::EmojiPanel => {
                self.close_keyboard_drawers();
                // Give the keyboard back to the app in front, then open the
                // panel for it.
                let front = self.previous_front;
                if front != 0 {
                    shell_launcher::activate(&[front]);
                }
                let clipboard = action == Action::ClipboardHistory;
                let _ = thread::Builder::new().name("panel".into()).spawn(move || {
                    thread::sleep(Duration::from_millis(180));
                    if clipboard {
                        shell_launcher::open_clipboard_history();
                    } else {
                        shell_launcher::open_emoji_panel();
                    }
                });
            }
            Action::WebSearch(query) => {
                self.close_keyboard_drawers();
                let encoded: String = query
                    .bytes()
                    .map(|b| match b {
                        b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                            (b as char).to_string()
                        }
                        b' ' => "+".to_string(),
                        _ => format!("%{b:02X}"),
                    })
                    .collect();
                open_uri(&format!("https://www.google.com/search?q={encoded}"));
            }
            Action::ShelfRemove(path) => {
                self.state.shelf.remove(&path);
                self.state.shelf.save();
                self.mark_all_dirty();
            }
            Action::ShelfPaste => self.keep_on_shelf(crate::draft::take_clipboard()),
            Action::ShelfClear => {
                self.state.shelf.clear();
                self.state.shelf.save();
                self.mark_all_dirty();
            }
            Action::ShelfScroll(step) => {
                let shelf = &mut self.state.shelf;
                let last = shelf.items.len().saturating_sub(1);
                shelf.first = shelf.first.saturating_add_signed(step as isize).min(last);
                self.mark_all_dirty();
            }
            Action::OpenPath(path) => {
                self.close_keyboard_drawers();
                shell_launcher::open_detached(&path.display().to_string());
            }
            Action::LauncherSelect(index) => {
                self.launcher.select(index);
                self.mark_all_dirty();
            }
            Action::Session(action) => self.session_action(action),
            Action::ConfirmPower => {
                let Some(pending) = self.state.confirm_power.take() else {
                    return;
                };
                self.release_confirm_focus();
                self.run_session(pending.action);
            }
            Action::CancelPower => {
                if self.state.confirm_power.take().is_some() {
                    self.release_confirm_focus();
                    self.mark_all_dirty();
                }
            }
            Action::IgnoreClick => {}
            Action::ToggleProjection => {
                self.session.projecting = !self.session.projecting;
                if self.session.projecting {
                    // A screen may have been connected since it opened.
                    self.projection_work(None);
                }
                self.mark_all_dirty();
            }
            Action::Project(mode) => {
                // The screens are about to change under the panel.
                self.close_keyboard_drawers();
                self.session.projecting = false;
                self.projection_work(Some(mode));
            }
            Action::ProjectWireless => {
                self.close_keyboard_drawers();
                open_uri("ms-settings-connectabledevices:devicediscovery");
            }
            Action::NightLight(on) => {
                if norbanner_shell::night_light::set(on) {
                    self.read_night_light();
                } else {
                    self.close_keyboard_drawers();
                    open_uri("ms-settings:nightlight");
                }
            }
            Action::OpenNightLightSettings => {
                self.close_keyboard_drawers();
                open_uri("ms-settings:nightlight");
            }
            Action::TimerStart(minutes) => {
                let total = Duration::from_secs(u64::from(minutes) * 60);
                self.state.timer = Some(crate::state::Countdown {
                    ends: Instant::now() + total,
                    total,
                });
                self.state.timer_done = None;
                self.mark_all_dirty();
            }
            Action::TimerAdd(minutes) => {
                if let Some(timer) = &mut self.state.timer {
                    let more = Duration::from_secs(u64::from(minutes) * 60);
                    timer.ends += more;
                    timer.total += more;
                }
                self.mark_all_dirty();
            }
            Action::TimerStop => {
                self.state.timer = None;
                self.mark_all_dirty();
            }
            Action::TimerDismiss => {
                self.state.timer_done = None;
                norbanner_shell::sound::stop();
                self.mark_all_dirty();
            }
            Action::ActivateApp { desktop, windows } => {
                self.activate_app(desktop, &windows);
                return;
            }
            Action::StepDesktop(delta) => {
                self.step_desktop(delta);
                return;
            }
            Action::GoToDesktop(index) => {
                self.cancel_desktop_rename();
                self.go_to_desktop(index, Vec::new());
                return;
            }
            Action::Media(control) => {
                if let (Some(watch), Some(track)) = (&self.media, &self.state.media) {
                    watch.send(track, control);
                }
            }
            Action::ToggleLyrics => {
                self.save_config(|c| c.dashboard.lyrics = !c.dashboard.lyrics);
                self.sync_lyrics();
                self.mark_all_dirty();
            }
            Action::LyricsOffset(step) => {
                if let Some(track) = &self.state.media {
                    let Some(song) = song_of(track) else {
                        return;
                    };
                    let offset = self.lyrics_offsets.entry(song).or_insert(0);
                    *offset = (*offset + step * 250).clamp(-10_000, 10_000);
                }
                self.sync_lyrics();
            }
            Action::ToggleMute => {
                if let Some(audio) = &mut self.audio {
                    let _ = audio.toggle_mute();
                }
            }
            Action::VolumeStep(delta) => {
                if let Some(audio) = &mut self.audio
                    && let Some(volume) = self.state.volume
                {
                    let step = (self.config.services.audio_increment * 100.0).round() as i32;
                    let max = (self.config.services.max_volume * 100.0).round() as i32;
                    let next = (i32::from(volume.percent) + delta * step).clamp(0, max);
                    // Changing the level unmutes, as Windows' volume keys do.
                    if volume.muted && delta != 0 {
                        let _ = audio.toggle_mute();
                    }
                    if audio.set_percent(next as u8).is_ok()
                        && let Some(volume) = &mut self.state.volume
                    {
                        // At once, not when Windows reports it: quick
                        // presses each take a step from the last one.
                        volume.percent = next as u8;
                        volume.muted = false;
                    }
                }
                self.show_osd();
            }
            Action::BrightnessStep(monitor, delta) => {
                let step = self.config.services.brightness_increment;
                if let Some(value) = self.state.brightness.get(&monitor).copied() {
                    self.set_brightness(monitor, value + delta as f32 * step);
                }
                self.show_osd();
            }
            // A double click on its tray icon, as in Windows' own tray.
            Action::OpenTrayApp(path)
                if crate::tray_host::click(&path, crate::tray_host::Click::Open) =>
            {
                for screen in &mut self.screens {
                    screen
                        .tray
                        .set(false, self.config.appearance.anim(), Instant::now());
                }
                self.mark_all_dirty();
            }
            Action::OpenTrayApp(path) => {
                // Its window if it has one open; otherwise open the program
                // again, which brings most tray apps back.
                let window = self
                    .state
                    .desktop_apps
                    .iter()
                    .flatten()
                    .find(|app| app.app_id.eq_ignore_ascii_case(&path))
                    .and_then(|app| app.windows.first().copied());
                match window {
                    Some(hwnd) => self.perform(Action::FocusWindow(hwnd)),
                    None => {
                        shell_launcher::open_detached(&path);
                    }
                }
                for screen in &mut self.screens {
                    screen
                        .tray
                        .set(false, self.config.appearance.anim(), Instant::now());
                }
                self.mark_all_dirty();
            }
            Action::CloseTrayApp(path) => {
                // It leaves the bubble at once; the list is read again once
                // the app has closed.
                self.state.tray.retain(|app| app.path != path);
                self.mark_all_dirty();
                let tx = self.work_tx.clone();
                let control = self.control.0 as isize;
                let _ = thread::Builder::new()
                    .name("tray-quit".into())
                    .spawn(move || {
                        norbanner_shell::tray_apps::quit(&path);
                        // SAFETY: COM for this worker thread only (icons decode with WIC).
                        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
                        let rev = crate::tray_host::revision();
                        let _ = tx.send(Work::Tray(rev, running_tray_apps()));
                        // SAFETY: As in `start_workers`.
                        unsafe {
                            let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                                Some(HWND(control as *mut _)),
                                WM_WORKER,
                                WPARAM(0),
                                LPARAM(0),
                            );
                        }
                    });
            }
            Action::RefreshTray => {
                if let Some(host) = &self.tray_host {
                    host.refresh();
                }
                self.request_tray();
            }
            Action::ShowTrayBubble => {
                // The bubble already opens on hover; a click (or a touch)
                // opens it too, on the screen under the pointer, closing a
                // panel it would cover.
                if self.screens.iter().any(|s| {
                    s.wifi.wanted
                        || s.bluetooth.wanted
                        || s.battery.wanted
                        || (s.mixer.wanted && s.mixer_pinned)
                        || s.launcher.wanted
                        || s.session.wanted
                        || s.notifications.wanted
                }) {
                    self.close_keyboard_drawers();
                }
                if let Some(i) = self.pointer_screen() {
                    self.screens[i].session.close_now();
                    self.screens[i].notifications.close_now();
                    let scale = self.config.appearance.anim();
                    let screen = &mut self.screens[i];
                    if !screen.tray.wanted {
                        screen.tray.set(true, scale, Instant::now());
                        screen.dirty = true;
                        self.request_tray();
                    }
                }
            }
            Action::OpenNetworkSettings => open_uri("ms-settings:network"),
            Action::OpenVpnSettings => open_uri("ms-settings:network-vpn"),
            Action::OpenBluetoothSettings => open_uri("ms-settings:bluetooth"),
            Action::OpenSoundSettings => open_uri("ms-settings:sound"),
            Action::OpenPowerSettings => {
                self.close_battery();
                open_uri("ms-settings:powersleep");
            }
            Action::OpenDateSettings => open_uri("ms-settings:dateandtime"),
            Action::TaskManager => {
                shell_launcher::open_detached("taskmgr.exe");
            }
            Action::AppVolumeStep(id, delta) => {
                let step = self.config.services.audio_increment;
                let job = self.state.mixer.iter_mut().find(|a| a.id == id).map(|app| {
                    app.level = (app.level + delta as f32 * step).clamp(0.0, 1.0);
                    if app.level > 0.0 {
                        app.muted = false;
                    }
                    MixerJob::SetLevel(app.path.clone(), app.level)
                });
                if let Some(job) = job {
                    self.mixer_job(job);
                }
                self.show_osd_unless_bar_mixer();
                self.mark_mixer_dirty();
            }
            Action::SetAudioDevice(id) => {
                if norbanner_shell::audio_devices::set_default(&id) {
                    for device in self.state.outputs.iter_mut().chain(&mut self.state.inputs) {
                        if device.id == id {
                            device.default = true;
                        }
                    }
                    // The other devices of its kind are no longer the default.
                    let is_output = self.state.outputs.iter().any(|d| d.id == id);
                    let list = if is_output {
                        &mut self.state.outputs
                    } else {
                        &mut self.state.inputs
                    };
                    for device in list.iter_mut() {
                        device.default = device.id == id;
                    }
                    // A new microphone: the test listens to it instead.
                    if !is_output && self.mic_test.is_some() {
                        self.mic_test = Some(norbanner_shell::audio_devices::MicTest::start());
                    }
                }
                // Fresh lists and levels for the new device.
                self.mixer_asked = None;
                self.request_mixer_refresh(Instant::now());
                self.show_osd_unless_bar_mixer();
                self.mark_mixer_dirty();
            }
            Action::ToggleMicTest => {
                self.mic_test = match self.mic_test.take() {
                    Some(_) => None,
                    None => Some(norbanner_shell::audio_devices::MicTest::start()),
                };
                self.state.mic_level = self.mic_test.as_ref().map(|_| 0.0);
                self.show_osd_unless_bar_mixer();
                self.mark_mixer_dirty();
            }
            Action::OpenSpatialSound => {
                open_uri("ms-settings:sound-defaultoutputproperties");
            }
            Action::MixerMute(id) => {
                let job = self.state.mixer.iter_mut().find(|a| a.id == id).map(|app| {
                    // The UI follows the click at once; the worker applies
                    // it and the next look corrects it if Windows refused.
                    app.muted = !app.muted;
                    MixerJob::SetMute(app.path.clone(), app.muted)
                });
                if let Some(job) = job {
                    self.mixer_job(job);
                }
                self.show_osd_unless_bar_mixer();
                self.mark_mixer_dirty();
            }
            Action::ToggleWifi => self.toggle_status(StatusPanel::Wifi),
            Action::WifiRefresh => {
                if !self.state.wifi.scanning {
                    self.wifi_work(|| None);
                    self.mark_all_dirty();
                }
            }
            Action::WifiRadio(on) => {
                if let Some(report) = &mut self.state.wifi.report {
                    report.on = on;
                    if !on {
                        report.networks.clear();
                    }
                }
                self.state.wifi.selected = None;
                self.mark_all_dirty();
                self.wifi_work(move || {
                    norbanner_shell::wifi::set_radio(on);
                    None
                });
            }
            Action::WifiSelect(ssid) => {
                let view = &mut self.state.wifi;
                if view.selected.as_deref() == Some(ssid.as_str()) {
                    view.selected = None;
                } else {
                    view.asks_password = view.report.as_ref().is_some_and(|r| {
                        r.networks
                            .iter()
                            .any(|n| n.ssid == ssid && n.secured && !n.saved && !n.connected)
                    });
                    view.selected = Some(ssid);
                }
                view.password.clear();
                view.problem = None;
                view.reveal = false;
                self.mark_all_dirty();
            }
            Action::WifiConnect => self.wifi_connect(),
            Action::WifiDisconnect => {
                self.state.wifi.selected = None;
                self.mark_all_dirty();
                self.wifi_work(|| {
                    norbanner_shell::wifi::disconnect();
                    None
                });
            }
            Action::WifiForget(ssid) => {
                self.state.wifi.selected = None;
                self.mark_all_dirty();
                self.wifi_work(move || {
                    norbanner_shell::wifi::forget(&ssid);
                    None
                });
            }
            Action::WifiReveal => {
                self.state.wifi.reveal = !self.state.wifi.reveal;
                self.mark_all_dirty();
            }
            Action::OpenLocationSettings => {
                self.close_keyboard_drawers();
                open_uri("ms-settings:privacy-location");
            }
            Action::OpenPlayer => self.open_player(),
            Action::ToggleBluetooth => self.toggle_status(StatusPanel::Bluetooth),
            Action::ToggleBattery => self.toggle_status(StatusPanel::Battery),
            Action::ToggleKeyboard => self.toggle_keyboard(),
            Action::SetKeyboard(layout) => {
                self.set_keyboard(layout);
                // A moment to see the mark move.
                self.show_keyboard_languages(KEYBOARD_LEFT);
            }
            Action::OpenKeyboardSettings => {
                self.close_keyboard_languages();
                open_uri("ms-settings:regionlanguage");
            }
            Action::BluetoothSearch => {
                if !self.state.bt_panel.searching {
                    self.bluetooth_work(|| None, true);
                    self.mark_all_dirty();
                }
            }
            Action::BluetoothRadio(on) => {
                if let Some(report) = &mut self.state.bt_panel.report {
                    report.on = on;
                    if !on {
                        report.devices.clear();
                    }
                }
                self.state.bt_panel.selected = None;
                self.mark_all_dirty();
                self.bluetooth_work(
                    move || {
                        norbanner_shell::bluetooth::set_radio(on);
                        None
                    },
                    on,
                );
            }
            Action::BluetoothSelect(id) => {
                let view = &mut self.state.bt_panel;
                view.selected = if view.selected.as_deref() == Some(id.as_str()) {
                    None
                } else {
                    Some(id)
                };
                view.problem = None;
                self.mark_all_dirty();
            }
            Action::BluetoothPair(id) => {
                self.state.bt_panel.busy = Some(id.clone());
                self.state.bt_panel.problem = None;
                self.mark_all_dirty();
                self.bluetooth_work(
                    move || {
                        let ok = norbanner_shell::bluetooth::pair(&id);
                        Some(Work::BluetoothDone(id, ok, "bt_pair_failed"))
                    },
                    false,
                );
            }
            Action::BluetoothUnpair(id) => {
                self.state.bt_panel.busy = Some(id.clone());
                self.state.bt_panel.problem = None;
                self.mark_all_dirty();
                self.bluetooth_work(
                    move || {
                        let ok = norbanner_shell::bluetooth::unpair(&id);
                        Some(Work::BluetoothDone(id, ok, "bt_unpair_failed"))
                    },
                    false,
                );
            }
            Action::BluetoothSwitch(id, connect) => {
                let container = self.state.bt_panel.report.as_ref().and_then(|r| {
                    r.devices
                        .iter()
                        .find(|d| d.id == id)
                        .and_then(|d| d.container)
                });
                if let Some(container) = container {
                    self.state.bt_panel.busy = Some(id.clone());
                    self.state.bt_panel.problem = None;
                    self.mark_all_dirty();
                    self.bluetooth_work(
                        move || {
                            let ok = norbanner_shell::bluetooth::switch_audio(container, connect);
                            // The link takes a moment to come up or go down.
                            thread::sleep(Duration::from_secs(4));
                            Some(Work::BluetoothDone(id, ok, "bt_switch_failed"))
                        },
                        false,
                    );
                }
            }
            Action::CloseMixer => {
                if let Some(i) = self.pointer_screen() {
                    if self.screens[i].mixer_pinned {
                        self.close_keyboard_drawers();
                    } else {
                        self.screens[i]
                            .mixer
                            .set(false, self.config.appearance.anim(), now);
                        self.screens[i].dirty = true;
                    }
                }
            }
            Action::ToggleMixer => {
                if self.screens.iter().any(|s| s.mixer_pinned) {
                    self.close_keyboard_drawers();
                }
                let (scale, now) = (self.config.appearance.anim(), Instant::now());
                let mut opened = false;
                if let Some(i) = self.pointer_screen() {
                    let screen = &mut self.screens[i];
                    let open = !screen.mixer.wanted;
                    screen.mixer_pinned = false;
                    screen.mixer_from_bar = false;
                    screen.mixer.set(open, scale, now);
                    screen.dirty = true;
                    opened = open;
                }
                // Fresh levels as it opens; its worker rebuilds the session
                // cache when the default sound device has changed.
                self.mixer_asked = None;
                if opened {
                    self.request_mixer_refresh(Instant::now());
                }
            }
            Action::ToggleBarMixer => self.toggle_status(StatusPanel::Audio),
            Action::OpenSettings => {
                self.close_keyboard_drawers();
                if !self.config.launcher.settings_seen {
                    // Found: its button in the launcher stops glowing.
                    self.save_config(|c| c.launcher.settings_seen = true);
                }
                if !settings_dev_server_available() {
                    norbanner_shell::log::line(
                        "Settings dev server is unavailable; opening shell configuration",
                    );
                    open_uri(&self.config_path.display().to_string());
                } else {
                    match settings_exe() {
                        Some(path) => {
                            if let Err(error) = std::process::Command::new(path).spawn() {
                                norbanner_shell::log::line(&format!(
                                    "could not open Settings: {error}"
                                ));
                                open_uri(&self.config_path.display().to_string());
                            }
                        }
                        None => open_uri(&self.config_path.display().to_string()),
                    }
                }
            }
            Action::StarChoose(yes) => {
                if let Some(overlay) = self.state.overlay
                    && overlay.waiting(Instant::now())
                    && overlay.says_no() == yes
                {
                    self.state.overlay = Some(overlay.toggled(Instant::now()));
                }
                self.perform(Action::StarPlay);
            }
            // NO at the start: plain Windows, its taskbar back, and the
            // shell leaves.
            Action::StarPlay
                if self
                    .state
                    .overlay
                    .is_some_and(|o| o.says_no() && o.waiting(Instant::now())) =>
            {
                crate::hotkeys::set_star_play(false);
                self.state.overlay = None;
                self.return_to_windows = true;
                self.quit = true;
            }
            Action::StarPlay => {
                // YES: going in starts now (once).
                if let Some(crate::modules::overlay::Overlay::StarPlay {
                    start,
                    pressed: None,
                    ..
                }) = self.state.overlay
                    && self
                        .state
                        .overlay
                        .is_some_and(|o| o.waiting(Instant::now()))
                {
                    self.state.overlay = Some(crate::modules::overlay::Overlay::StarPlay {
                        start,
                        pressed: Some(Instant::now()),
                        no: false,
                    });
                    crate::hotkeys::set_star_play(false);
                    self.mark_all_dirty();
                }
            }
            Action::InstallUpdate => {
                // Settings downloads and installs it in the background and
                // tells the bubble how far it got ("update progress …").
                let started = settings_exe().is_some_and(|settings| {
                    std::process::Command::new(settings)
                        .arg("--install-update")
                        .spawn()
                        .is_ok()
                });
                if started {
                    self.state.update_status =
                        crate::modules::update::UpdateStatus::Downloading(0.0);
                } else {
                    // Settings shows the update and installs it there.
                    self.state.update = None;
                    self.perform(Action::OpenSettings);
                }
                self.mark_all_dirty();
            }
            Action::DismissUpdate => {
                // "Later": the bubble goes, the update stays pending.
                let done = self.state.update_status == crate::modules::update::UpdateStatus::Done;
                if self.state.update.take().is_some() && !done {
                    self.update_check.snoozed = Some(SystemTime::now() + UPDATE_SNOOZE);
                    self.update_check
                        .save(&update_check_path(&self.config_path));
                }
                self.state.update_status = crate::modules::update::UpdateStatus::Offered;
                self.update_done = None;
                self.mark_all_dirty();
            }
            Action::FocusWindow(hwnd) => {
                if !tracker::is_fullscreen_pid(tracker::window_pid(hwnd)) {
                    self.hold_fullscreen_bar(Instant::now());
                }
                if let Some(desktop) = self.state.window_workspace(hwnd)
                    && desktop != self.state.desktops.current
                {
                    self.go_to_desktop(desktop, vec![hwnd]);
                } else {
                    shell_launcher::activate(&[hwnd]);
                }
            }
            Action::CloseWindow(hwnd) => shell_launcher::close(&[hwnd]),
            // The bars follow within a second (see `tick`).
            Action::ScrollDestinations {
                hwnd,
                workspaces,
                delta,
            } => {
                if let Some(i) = self.pointer_screen() {
                    let screen = &mut self.screens[i];
                    screen
                        .destination_scroll
                        .scroll(&self.state, hwnd, workspaces, delta);
                    screen.dirty = true;
                }
            }
            Action::AddDesktop => {
                self.cancel_desktop_rename();
                desktops::create();
                self.reconcile_desktops();
            }
            Action::StartRenameDesktop(id) => {
                self.start_desktop_rename(id);
            }
            Action::ReorderDesktop { id, index } => {
                self.cancel_desktop_rename();
                if let Err(error) = desktops::reorder(id, index) {
                    norbanner_shell::log::line(&format!("Could not reorder desktop: {error}"));
                }
                self.reconcile_desktops();
            }
            Action::RemoveDesktop(id) => {
                self.cancel_desktop_rename();
                if let Err(error) = desktops::remove(id) {
                    norbanner_shell::log::line(&format!("Could not remove desktop: {error}"));
                }
                self.reconcile_desktops();
            }
            Action::MoveToDesktop { windows, target } => {
                if let Err(error) = desktops::move_windows(&windows, target) {
                    norbanner_shell::log::line(&format!(
                        "Could not move windows to desktop: {error}"
                    ));
                }
                self.reconcile_desktops();
            }
            Action::MoveWindows { windows, monitor } => {
                shell_launcher::move_to_monitor(&windows, monitor);
            }
            Action::TogglePin(app_id) => self.toggle_pin(&app_id),
            Action::ToggleLauncherPin(app_id) => self.toggle_launcher_pin(&app_id),
            Action::NewFolder => self.ask_folder_name(None),
            Action::OpenFolder(k) => {
                if let Some(i) = self.pointer_screen() {
                    let scale = self.config.appearance.anim();
                    let screen = &mut self.screens[i];
                    screen.bar_state.folder_open = Some(k);
                    screen.dirty = true;
                    // A click bypasses the hover delay, including for the overflow strip.
                    if k != bar::MORE || !screen.strip_blocked() {
                        screen.folder.set(true, scale, Instant::now());
                    }
                    self.hover(Instant::now());
                }
            }
            Action::CreateFolder(name) => {
                let renaming = self.renaming_folder.take();
                self.save_config(|c| match renaming.and_then(|k| c.bar.folders.get_mut(k)) {
                    Some(folder) => folder.name = name,
                    None => c.bar.folders.push(norbanner_config::BarFolder {
                        name,
                        apps: Vec::new(),
                    }),
                });
                self.close_keyboard_drawers();
                self.mark_all_dirty();
            }
            Action::RenameItem(name) => {
                // A name that is taken leaves the field open for another.
                if self.rename_icon(&name) {
                    self.close_keyboard_drawers();
                }
            }
            Action::Desk(action) => self.desk_perform(action),
            Action::CalendarMonth(delta) => {
                for screen in &mut self.screens {
                    if screen.dashboard.wanted {
                        screen.dash_state.month_offset += delta;
                        screen.dirty = true;
                    }
                }
            }
            Action::SetWallpaper(path) => self.set_wallpaper_on(self.wall_target, path),
            Action::NextWallpaper => self.next_wallpaper(),
            Action::PickLiveWallpaper => {
                let target = self.wall_target;
                self.close_keyboard_drawers();
                self.pick_live_wallpaper(self.control, target);
            }
            Action::StopLiveWallpaper => self.stop_live_on(self.wall_target),
            Action::ToggleMusicWall => {
                let on = !self
                    .config
                    .desktop
                    .music_on(self.wall_target.unwrap_or(0), false);
                self.set_music_wall(self.wall_target, on);
            }
            Action::ChooseWallpaperFolder => {
                self.close_keyboard_drawers();
                self.choose_wallpaper_folder(self.control);
            }
            Action::ToggleDesktopIcons => {
                let on = !self.config.desktop.icons;
                self.config.desktop.icons = on;
                self.save_config(|c| c.desktop.icons = on);
                self.request_desk_items();
            }
            Action::SetVariant(variant) => {
                self.save_config(|c| c.theme.variant = variant);
                self.recompute_theme();
                self.launcher.refresh(&self.state.apps, &self.config);
                self.launcher
                    .set_status(crate::modules::launcher::Status::Done(
                        strings::word("cmd_done").into(),
                    ));
            }
            Action::SetMode(dark) => {
                self.save_config(|c| c.theme.mode = if dark { Mode::Dark } else { Mode::Light });
                self.recompute_theme();
                self.launcher
                    .set_status(crate::modules::launcher::Status::Done(
                        strings::word("cmd_done").into(),
                    ));
            }
            Action::CopyText(text) => {
                copy_to_clipboard(self.control, &text);
                self.close_keyboard_drawers();
            }
            Action::Quit => self.quit = true,
            Action::ToggleGamePause => {
                #[cfg(feature = "game-safe")]
                self.set_game_paused(!self.game_paused);
            }
            Action::FocusMonitor(direction) => self.focus_monitor(direction),
            Action::ReturnToWindows => {
                self.close_keyboard_drawers();
                if confirm(
                    strings::word("return_windows_title"),
                    strings::word("return_windows_body"),
                ) {
                    self.return_to_windows = true;
                    self.quit = true;
                }
            }
            Action::ToggleLiquidGlass => {
                self.save_config(|c| c.theme.liquid_glass = !c.theme.liquid_glass);
                self.recompute_theme();
                self.launcher
                    .set_status(crate::modules::launcher::Status::Done(
                        strings::word("cmd_done").into(),
                    ));
            }
            Action::ToggleNeon => {
                let on = !self.config.appearance.neon_frame;
                self.save_config(|c| c.appearance.neon_frame = on);
                self.keep_spectrum();
                self.launcher
                    .set_status(crate::modules::launcher::Status::Done(
                        strings::word(if on { "neon_on" } else { "neon_off" }).into(),
                    ));
            }
        }
        self.mark_all_dirty();
    }

    /// Brings the app that is playing to the front, on whatever desktop it
    /// is; opens it when it has no window.
    fn open_player(&mut self) {
        let Some(track) = self.state.media.clone() else {
            return;
        };
        if track.app.is_empty() {
            return;
        }
        let found = player_window(&self.state, &track, tracker::title).or_else(|| {
            // Media events can arrive before the debounced window scan.
            self.refresh_desktop_apps();
            player_window(&self.state, &track, tracker::title)
        });
        // Hand focus directly to the player, skipping the previous app.
        self.close_drawers(Instant::now());
        match found {
            Some((desktop, hwnd)) => {
                if desktop == self.state.desktops.current
                    || self.state.shared_windows.contains(&hwnd)
                {
                    shell_launcher::activate(&[hwnd]);
                } else {
                    self.go_to_desktop(desktop, vec![hwnd]);
                }
            }
            None => {
                // No window: open it (Store and web apps by their id).
                let source = track.app;
                let id = if source.to_lowercase().ends_with(".exe") {
                    source
                } else {
                    format!("shell:AppsFolder\\{source}")
                };
                self.perform(Action::Launch(id));
            }
        }
    }

    /// Win+1 … Win+9: that app of the bar, counting the current desktop's as
    /// they show. Opened if it is not; in front already, its next window, or
    /// put away when it has only one. `new`: another window of it.
    fn app_key(&mut self, index: usize, new: bool) {
        // With a bar per monitor, the one under the pointer, or the one
        // showing the numbers.
        let monitor = self
            .state
            .numbers_on
            .filter(|_| self.state.app_numbers)
            .or_else(|| self.pointer_screen().map(|i| self.screens[i].monitor));
        let Some((desktop, app)) = monitor.and_then(|monitor| {
            bar::numbered_app(
                &self.state.bar_pins(&self.config, monitor),
                &self.state.bar_apps(&self.config, monitor),
                self.state.desktops.current,
                index,
            )
        }) else {
            return;
        };
        let windows = if app.windows.is_empty() {
            &app.elsewhere
        } else {
            &app.windows
        };
        self.close_keyboard_drawers();
        // Windows lets only who had the last input bring a window forward,
        // and the hook kept this key from everybody.
        shell_launcher::claim_input();
        if new {
            self.perform(Action::LaunchPin(desktop, app.app_id));
        } else if windows.is_empty() {
            let now = Instant::now();
            if !starting(self.app_key_launch.as_ref(), &app.app_id, now) {
                self.app_key_launch = Some((app.app_id.clone(), now));
                self.perform(Action::LaunchPin(desktop, app.app_id));
            }
        } else {
            self.activate_app(desktop, windows);
        }
    }

    /// Shows on the bar's apps the number that opens each, or hides them.
    fn show_app_numbers(&mut self, show: bool) {
        if self.state.app_numbers != show {
            self.state.app_numbers = show;
            self.state.numbers_on = (show && self.state.bars_differ(&self.config))
                .then(|| self.pointer_screen().map(|i| self.screens[i].monitor))
                .flatten();
            hotkeys::set_numbers_shown(show);
            self.mark_all_dirty();
        }
    }

    /// Briefly holds a surfaced fullscreen bar open during an app or workspace
    /// switch away from a fullscreen game so the bar does not start closing
    /// before `set_fullscreen(false)` arrives.
    pub(super) fn hold_fullscreen_bar(&mut self, now: Instant) {
        const HANDOFF: Duration = Duration::from_millis(250);
        for screen in &mut self.screens {
            if screen.is_fullscreen && screen.fs_bar_reveal_active(now) {
                screen.fs_bar_hold_until = Some(now + HANDOFF);
            }
        }
    }

    fn activate_app(&mut self, desktop: usize, windows: &[isize]) {
        self.pending_group = None;
        self.state.desktop_transition = None;
        if windows.is_empty() {
            return;
        }
        let switching_away_from_fs = desktop != self.state.desktops.current
            || !windows
                .iter()
                .any(|&hwnd| tracker::is_fullscreen_pid(tracker::window_pid(hwnd)));
        if switching_away_from_fs {
            self.hold_fullscreen_bar(Instant::now());
        }
        // A second click can arrive while Explorer is still leaving the
        // current desktop. Let it supersede the first click and its focus.
        if self.desktop_switch.is_some() && desktop == self.state.desktops.current {
            self.go_to_desktop(desktop, windows.to_vec());
            return;
        }
        // A tile can combine shared and local windows of the same app.
        // From another desktop, cycle only through the ones visible here.
        let shared;
        let windows = if desktop != self.state.desktops.current {
            shared = windows
                .iter()
                .copied()
                .filter(|h| self.state.shared_windows.contains(h))
                .collect::<Vec<_>>();
            if shared.is_empty() {
                self.go_to_desktop(desktop, windows.to_vec());
                return;
            }
            shared.as_slice()
        } else {
            windows
        };
        // Just minimized, with nothing else to go to, Windows still calls it
        // the one in front: it has to come back then, not go away again.
        let front = Some(tracker::foreground_window()).filter(|&hwnd| {
            // SAFETY: A read-only query; a window that is gone reads as false.
            !unsafe { windows::Win32::UI::WindowsAndMessaging::IsIconic(HWND(hwnd as *mut _)) }
                .as_bool()
        });
        match windows.iter().position(|&w| Some(w) == front) {
            // In front with one window: minimize, as the taskbar does.
            Some(_) if windows.len() == 1 => shell_launcher::minimize(windows),
            // In front with several: the next one.
            Some(i) => shell_launcher::activate(&[windows[(i + 1) % windows.len()]]),
            None => self.pending_group = shell_launcher::activate_group(windows),
        }
        // Windows often completes activation inside the click handler.
        // Draw the confirmed app without waiting for the queued WinEvent.
        let current = tracker::foreground_window();
        if current != 0 && Some(current) != front && windows.contains(&current) {
            self.refresh_active();
        }
    }

    fn set_brightness(&mut self, monitor: isize, value: f32) {
        let value = value.clamp(0.0, 1.0);
        self.state.brightness.insert(monitor, value);
        if let Some(tx) = &self.brightness_tx {
            let _ = tx.send((monitor, Some(value)));
        }
        self.mark_all_dirty();
    }

    fn slide(&mut self, drag: Drag, x: f32, y: f32) {
        let value = if drag.horizontal {
            (x - drag.rect.x) / drag.rect.w
        } else {
            (drag.rect.bottom() - y) / drag.rect.h
        }
        .clamp(0.0, 1.0);
        match drag.slider {
            Slider::LauncherPins => {
                let before = self.launcher.first;
                self.launcher.scroll_pins(1.0 - value);
                if before != self.launcher.first {
                    self.request_visible_icons();
                    self.mark_all_dirty();
                }
                return;
            }
            Slider::Volume => {
                if let Some(audio) = &mut self.audio {
                    let max = self.config.services.max_volume;
                    let _ = audio.set_percent((value * max * 100.0).round() as u8);
                }
            }
            Slider::Brightness(monitor) => self.set_brightness(monitor, value),
            Slider::MediaSeek => {
                if let (Some(watch), Some(track)) = (&self.media, &self.state.media) {
                    watch.seek(track, value);
                }
            }
            Slider::App(id) => {
                let job = self.state.mixer.iter_mut().find(|a| a.id == id).map(|app| {
                    app.level = value;
                    if value > 0.0 {
                        app.muted = false;
                    }
                    MixerJob::SetLevel(app.path.clone(), value)
                });
                if let Some(job) = job {
                    // The worker coalesces this drag's values, so the UI
                    // never waits for audio COM on every pointer move.
                    self.mixer_job(job);
                }
                self.mark_mixer_dirty();
            }
        }
        // A slider of another panel leaves the edge's alone.
        if let Some(i) = self.pointer_screen()
            && self.screens[i].osd.wanted
            && !self.screens[i].mixer_from_bar
        {
            let delay = Duration::from_millis(u64::from(self.config.osd.hide_delay));
            self.screens[i].osd_state.until = Some(Instant::now() + delay);
        }
    }

    fn command(&mut self, command: &str) {
        let words: Vec<&str> = command.split_whitespace().collect();
        match words.as_slice() {
            ["drawers", "close"] => self.perform(Action::CloseDrawers),
            ["drawers", verb, name, ..] | [name, verb]
                if matches!(*verb, "toggle" | "open" | "close") =>
            {
                let name = name.trim();
                let open_now = match name {
                    "launcher" => self.screens.iter().any(|s| s.launcher.wanted),
                    "session" => self.screens.iter().any(|s| s.session.wanted),
                    "dashboard" => self.screens.iter().any(|s| s.dashboard.wanted),
                    "wifi" => self.screens.iter().any(|s| s.wifi.wanted),
                    "bluetooth" => self.screens.iter().any(|s| s.bluetooth.wanted),
                    "battery" => self.screens.iter().any(|s| s.battery.wanted),
                    "notifications" => self.screens.iter().any(|s| s.notifications.wanted),
                    _ => false,
                };
                let want = match *verb {
                    "open" => true,
                    "close" => false,
                    _ => !open_now,
                };
                if want != open_now {
                    match name {
                        "launcher" => self.toggle_launcher(),
                        "session" => self.toggle_session(),
                        "dashboard" => self.toggle_dashboard(),
                        "wifi" => self.toggle_status(StatusPanel::Wifi),
                        "bluetooth" => self.toggle_status(StatusPanel::Bluetooth),
                        "battery" => self.toggle_status(StatusPanel::Battery),
                        "notifications" => self.toggle_status(StatusPanel::Notifications),
                        _ => {}
                    }
                }
            }
            ["quit"] => self.quit = true,
            ["game-pause", "on"] => self.set_game_paused(true),
            ["game-pause", "off"] => self.set_game_paused(false),
            ["game-pause", "toggle"] => {
                #[cfg(feature = "game-safe")]
                self.set_game_paused(!self.game_paused);
            }
            ["reload"] => self.reload_config(),
            ["apps", "reload"] => self.reload_apps(),
            ["osd", "show"] => self.show_osd(),
            ["osd", "mixer"] => {
                self.show_osd();
                if !self
                    .screens
                    .iter()
                    .any(|s| s.mixer.wanted && !s.mixer_pinned)
                {
                    self.perform(Action::ToggleMixer);
                }
            }
            ["update", "available", version] => self.update_available(version),
            ["update", "progress", done] => {
                if let Ok(done) = done.parse::<f32>()
                    && self.state.update.is_some()
                {
                    self.state.update_status =
                        crate::modules::update::UpdateStatus::Downloading(done.clamp(0.0, 1.0));
                    self.mark_all_dirty();
                }
            }
            ["update", "installing"] if self.state.update.is_some() => {
                self.state.update_status = crate::modules::update::UpdateStatus::Installing;
                self.mark_all_dirty();
            }
            ["update", "failed"] if self.state.update.is_some() => {
                self.state.update_status = crate::modules::update::UpdateStatus::Failed;
                self.mark_all_dirty();
            }
            ["wallpaper", "set", rest @ ..] => {
                self.perform(Action::SetWallpaper(PathBuf::from(rest.join(" "))))
            }
            // As it came: a path may have two spaces together.
            ["shelf", "add", ..] => {
                let path = (command.trim_start().strip_prefix("shelf"))
                    .and_then(|rest| rest.trim_start().strip_prefix("add"))
                    .map(|path| PathBuf::from(path.trim()));
                if let Some(path) = path.filter(|path| path.is_absolute() && path.exists()) {
                    self.keep_on_shelf(crate::draft::Taken {
                        files: vec![path],
                        picture: None,
                    });
                }
            }
            // A plugin that draws around the user's picture.
            ["frames", rest @ ..] => {
                if let Some(frames) = crate::places::Frames::read(rest) {
                    self.state.frames = frames;
                    self.mark_all_dirty();
                }
            }
            ["scheme", "variant", v] => self.perform(Action::SetVariant((*v).to_string())),
            ["scheme", "mode", m] => self.perform(Action::SetMode(*m != "light")),
            ["mpris", "playPause"] => self.perform(Action::Media(Control::PlayPause)),
            ["mpris", "next"] => self.perform(Action::Media(Control::Next)),
            ["mpris", "previous"] => self.perform(Action::Media(Control::Previous)),
            ["lyrics", "toggle"] => self.perform(Action::ToggleLyrics),
            ["desktop", "edit", on] => {
                self.perform(Action::Desk(crate::actions::Desk::Edit(*on != "off")))
            }
            ["workspace", n] => {
                if let Ok(n) = n.parse::<usize>() {
                    self.perform(Action::GoToDesktop(n.saturating_sub(1)));
                }
            }
            _ => {}
        }
    }

    // ---- events ----------------------------------------------------------

    pub fn handle(&mut self, event: Event) {
        let now = Instant::now();
        let confirming = self.state.confirm_power.is_some();
        // While the power confirmation shows, desktop windows stay out of the
        // way: the modal on the screens owns the pointer.
        if confirming {
            let on_desk = match &event {
                Event::MouseMove { hwnd, .. }
                | Event::MouseDown { hwnd, .. }
                | Event::MouseUp { hwnd, .. }
                | Event::Wheel { hwnd, .. }
                | Event::Deactivated { hwnd } => self.desk_index(*hwnd).is_some(),
                _ => false,
            };
            if on_desk {
                return;
            }
        }
        // The desktop's own windows.
        match event {
            Event::MouseMove { hwnd, x, y } if let Some(i) = self.desk_index(hwnd) => {
                return self.desk_mouse_move(i, x, y);
            }
            Event::MouseDown { hwnd, x, y, right } if let Some(i) = self.desk_index(hwnd) => {
                return self.desk_mouse_down(i, x, y, right);
            }
            Event::MouseUp { hwnd, x, y, right } if let Some(i) = self.desk_index(hwnd) => {
                return self.desk_mouse_up(i, x, y, right);
            }
            Event::Wheel { hwnd, x, y, delta } if let Some(i) = self.desk_index(hwnd) => {
                self.desk_wheel(i, x, y, delta);
                self.desk_scroll(i, x, y, delta);
            }
            Event::Deactivated { hwnd } if self.desk_index(hwnd).is_some() => {
                return self.finish_note();
            }
            Event::Key { vk, ctrl, .. } if !confirming && self.note_key(vk, ctrl) => return,
            Event::Key { vk, ctrl, .. } if !confirming && self.desk_key(vk, ctrl) => return,
            Event::Char(c) if !confirming && self.note_char(c) => return,
            _ => {}
        }
        match event {
            // The power confirmation owns the input: shortcuts and typing do
            // not reach the UI behind it. Enter and Escape are handled by
            // `key`, and pointer events land on the modal's own hits.
            Event::SuperTap
            | Event::CustomSuperTap
            | Event::CustomSuperKey(_)
            | Event::CustomSuperCommand(_)
            | Event::Hotkey(_)
            | Event::Workspace(_)
            | Event::AppKey { .. }
            | Event::WinKey(_)
            | Event::VolumeKey(_)
            | Event::LanguageKey(_)
            | Event::Char(_)
                if confirming => {}
            Event::MouseMove { hwnd, x, y } => {
                if let Some(i) = self.screen_index(hwnd) {
                    let (lx, ly) = self.screens[i].to_logical(x, y);
                    if !confirming {
                        if let Some(drag) = self.screens[i].drag {
                            self.slide(drag, lx, ly);
                        }
                        self.drag_pin(i, lx, ly);
                        self.drag_to_bar(i, lx, ly);
                        self.drag_from_shelf(i, lx, ly);
                    }
                    self.pointer_moved(i, Some((lx, ly)));
                }
            }
            Event::MouseDown { hwnd, x, y, right } => {
                let Some(i) = self.screen_index(hwnd) else {
                    return;
                };
                let (lx, ly) = self.screens[i].to_logical(x, y);
                let screen = &self.screens[i];
                if !right
                    && let Some(panel) = screen.status_preview
                    && panel.placement(&screen.placements).clip.contains(lx, ly)
                {
                    self.pin_status(i, panel);
                }
                let screen = &mut self.screens[i];
                screen.pointer = Some((lx, ly));
                if right {
                    return;
                }
                if confirming {
                    // Only the confirmation's own hits answer while it shows.
                    let hit = screen
                        .hit_at(lx, ly, |k| matches!(k, HitKind::Click(_)))
                        .cloned();
                    screen.pressed = match hit.map(|h| h.kind) {
                        Some(HitKind::Click(action)) => Some(action),
                        _ => None,
                    };
                    screen.dirty = true;
                    return;
                }
                let hit = screen
                    .hit_at(lx, ly, |k| {
                        matches!(
                            k,
                            HitKind::Click(_) | HitKind::VSlider(_) | HitKind::HSlider(_)
                        )
                    })
                    .cloned();
                screen.dash_state.workspace_drag = match hit.as_ref().map(|h| &h.kind) {
                    Some(HitKind::Click(Action::ActivateApp { desktop, windows }))
                        if screen.dashboard.wanted
                            && screen.dash_state.page
                                == crate::modules::dashboard::Page::Workspaces
                            && screen.placements.dashboard.clip.contains(lx, ly) =>
                    {
                        self.state.desktops.list.get(*desktop).and_then(|source| {
                            let app = self
                                .state
                                .desktop_apps
                                .get(*desktop)?
                                .iter()
                                .find(|app| &app.windows == windows)?;
                            Some(crate::modules::dashboard::WorkspaceDrag {
                                app_id: app.app_id.clone(),
                                source: source.id,
                                windows: windows.clone(),
                                from: (lx, ly),
                                moving: false,
                            })
                        })
                    }
                    _ => None,
                };
                // A pinned app in the bar may be dragged to a new place.
                screen.pin_drag = screen
                    .bar_state
                    .app_tiles
                    .iter()
                    .find(|(tile, _)| tile.contains(lx, ly))
                    .filter(|(_, app)| app.pinned)
                    .and_then(|(_, app)| self.pins.iter().position(|p| p.owns(&app.app_id)))
                    .map(|index| crate::screen::PinDrag {
                        index,
                        from: (lx, ly),
                        moving: false,
                    });
                // A file on the shelf may be dragged out of Norbanner.
                screen.shelf_drag = match hit.as_ref().map(|h| &h.kind) {
                    Some(HitKind::Click(Action::OpenPath(path)))
                        if screen.dashboard.wanted && self.state.shelf.items.contains(path) =>
                    {
                        Some(crate::screen::ShelfDrag {
                            path: path.clone(),
                            from: (lx, ly),
                        })
                    }
                    _ => None,
                };
                // An app in the launcher may be dragged onto the bar.
                screen.launch_drag = match hit.as_ref().map(|h| &h.kind) {
                    Some(HitKind::Click(action)) => self.launcher.app_of(action),
                    _ => None,
                }
                .map(|app_id| crate::screen::LaunchDrag {
                    app_id,
                    from: (lx, ly),
                    at: (lx, ly),
                    moving: false,
                });
                match hit.map(|h| (h.rect, h.kind)) {
                    Some((_, HitKind::Click(action))) => screen.pressed = Some(action),
                    Some((rect, HitKind::VSlider(slider))) => {
                        let rect = if slider == Slider::LauncherPins {
                            let Some(range) = self.launcher.pin_drag_range(rect, ly) else {
                                return;
                            };
                            range
                        } else {
                            rect
                        };
                        let drag = Drag {
                            rect,
                            slider,
                            horizontal: false,
                        };
                        screen.drag = Some(drag);
                        self.slide(drag, lx, ly);
                    }
                    Some((rect, HitKind::HSlider(slider))) => {
                        let drag = Drag {
                            rect,
                            slider,
                            horizontal: true,
                        };
                        screen.drag = Some(drag);
                        self.slide(drag, lx, ly);
                    }
                    _ => {}
                }
                let full = self.screens[i].drag.is_some();
                Self::touch_hit(&mut self.screens[i], full);
            }
            Event::MouseUp { hwnd, x, y, right } => {
                let Some(i) = self.screen_index(hwnd) else {
                    return;
                };
                let (lx, ly) = self.screens[i].to_logical(x, y);
                if confirming {
                    // The modal owns the pointer: let go of any drag and only
                    // answer its own buttons and scrim.
                    let screen = &mut self.screens[i];
                    screen.drag = None;
                    screen.shelf_drag = None;
                    screen.bar_drop = None;
                    screen.desk_ghost = None;
                    screen.launch_drag = None;
                    screen.pin_drag = None;
                    let pressed = screen.pressed.take();
                    screen.dirty = true;
                    let released = screen
                        .hit_at(lx, ly, |k| matches!(k, HitKind::Click(_)))
                        .and_then(|h| match &h.kind {
                            HitKind::Click(action) => Some(action.clone()),
                            _ => None,
                        });
                    if !right
                        && let (Some(pressed), Some(released)) = (pressed, released)
                        && pressed == released
                    {
                        self.perform(pressed);
                    }
                    return;
                }
                let screen = &mut self.screens[i];
                let was_dragging = screen.drag.take().is_some();
                screen.shelf_drag = None;
                let pressed = screen.pressed.take();
                let had_overlay = screen.bar_drop.take().is_some()
                    || screen.desk_ghost.take().is_some()
                    || screen.launch_drag.as_ref().is_some_and(|d| d.moving)
                    || screen.pin_drag.as_ref().is_some_and(|d| d.moving);
                Self::touch_hit(screen, was_dragging || had_overlay);
                if let Some(mut drag) = screen.dash_state.workspace_drag.take() {
                    drag.update((lx, ly));
                    if drag.moving {
                        if !right
                            && screen.dashboard.wanted
                            && screen.placements.dashboard.clip.contains(lx, ly)
                            && let Some(action) =
                                drag.release((lx, ly), &screen.hits, &self.state.desktops)
                        {
                            self.perform(action);
                        }
                        return;
                    }
                }
                // An app from the launcher, or desktop items, let go: pinned
                // when over the bar; a drag elsewhere does nothing.
                let side = self.config.bar.side;
                // Over an app folder: into it, not the pins.
                let drop = screen.drop_at(lx, ly, side);
                if let Some(drag) = screen.launch_drag.take().filter(|d| d.moving) {
                    match drop {
                        Some(BarDrop::Folder(k)) => self.add_to_folder(k, &drag.app_id),
                        Some(BarDrop::Pins) => self.pin_app(&drag.app_id),
                        None => self.app_to_desktop(i, &drag.app_id, (x, y)),
                    }
                    return;
                }
                if self.desk_icon_drag.as_ref().is_some_and(|d| d.moved) {
                    let drag = self.desk_icon_drag.take();
                    if let (Some(drop), Some(drag)) = (drop, drag) {
                        self.drop_on_bar(drop, &drag.ids);
                    }
                    self.mark_desks_dirty();
                    return;
                }
                let screen = &mut self.screens[i];
                // A pinned app dropped in its new place: the order is kept.
                if screen.pin_drag.take().is_some_and(|d| d.moving) {
                    let pins = self.pins.clone();
                    self.store_pins(&pins);
                    return;
                }
                if right {
                    self.app_menu(i, lx, ly, x, y);
                    return;
                }
                let released = screen
                    .hit_at(lx, ly, |k| matches!(k, HitKind::Click(_)))
                    .and_then(|h| match &h.kind {
                        HitKind::Click(action) => Some(action.clone()),
                        _ => None,
                    });
                let battery_outside = !was_dragging
                    && screen.battery.wanted
                    && clicked_outside(
                        screen.placements.battery.content,
                        (lx, ly),
                        released.as_ref(),
                        &Action::ToggleBattery,
                    );
                let mixer_outside = !was_dragging
                    && screen.mixer.wanted
                    && screen.mixer_pinned
                    && clicked_outside(
                        screen.placements.mixer.content,
                        (lx, ly),
                        released.as_ref(),
                        &Action::ToggleBarMixer,
                    );
                let notifications_outside = !was_dragging
                    && screen.notifications_pinned
                    && clicked_outside(
                        screen.placements.notifications.clip,
                        (lx, ly),
                        released.as_ref(),
                        &Action::ToggleNotifications,
                    );
                if battery_outside {
                    self.close_battery();
                }
                if notifications_outside {
                    self.return_focus();
                }
                if mixer_outside || notifications_outside {
                    self.close_keyboard_drawers();
                }
                if pressed.is_none() && released.is_none() && self.click_through_frame(i, lx, ly) {
                    return;
                }
                if let (Some(pressed), Some(released)) = (pressed, released)
                    && pressed == released
                {
                    self.perform(pressed);
                }
            }
            Event::Wheel { hwnd, x, y, delta } => {
                let Some(i) = self.screen_index(hwnd) else {
                    return;
                };
                if confirming {
                    return;
                }
                let screen = &self.screens[i];
                // Wheel coordinates are screen coordinates.
                let (lx, ly) = screen.to_logical(x - screen.rect.left, y - screen.rect.top);
                let up = delta > 0;
                let target = screen
                    .hit_at(lx, ly, |k| matches!(k, HitKind::Scroll(_)))
                    .and_then(|h| match &h.kind {
                        HitKind::Scroll(action) => Some(action.clone()),
                        _ => None,
                    });
                let step = if up { 1 } else { -1 };
                match target {
                    Some(Action::VolumeStep(_)) => self.perform(Action::VolumeStep(step)),
                    Some(Action::AppVolumeStep(id, _)) => {
                        self.perform(Action::AppVolumeStep(id, step));
                    }
                    Some(Action::BrightnessStep(m, _)) => {
                        self.perform(Action::BrightnessStep(m, step))
                    }
                    Some(Action::ScrollDestinations {
                        hwnd, workspaces, ..
                    }) => {
                        self.perform(Action::ScrollDestinations {
                            hwnd,
                            workspaces,
                            delta: -step,
                        });
                    }
                    Some(Action::StepDesktop(_)) => self.perform(Action::StepDesktop(-step)),
                    Some(Action::ScrollNotifications(view, _)) => {
                        self.perform(Action::ScrollNotifications(view, -step))
                    }
                    Some(Action::Media(Control::Source(_))) => {
                        self.perform(Action::Media(Control::Source(-step)));
                    }
                    Some(Action::CalendarMonth(_)) => self.perform(Action::CalendarMonth(-step)),
                    Some(Action::LyricsOffset(_)) => self.perform(Action::LyricsOffset(step)),
                    Some(Action::ShelfScroll(_)) => self.perform(Action::ShelfScroll(-step)),
                    Some(Action::LauncherListScroll(_)) => {
                        self.perform(Action::LauncherListScroll(-step));
                    }
                    Some(Action::LauncherSelect(_)) => {
                        self.launcher.scroll(-step);
                        self.request_wall_thumbs();
                        self.request_visible_icons();
                        self.mark_all_dirty();
                    }
                    _ => {}
                }
            }
            // The pointer gone off the shell: what follows it closes at once.
            Event::CaptureLost { hwnd } => {
                if let Some(i) = self.screen_index(hwnd) {
                    let screen = &mut self.screens[i];
                    if screen.dash_state.workspace_drag.take().is_some() {
                        screen.pressed = None;
                        screen.dirty = true;
                    }
                }
            }
            Event::MouseLeave { .. } => self.poll_pointer(),
            Event::Key {
                vk,
                ctrl,
                shift,
                win,
            } => self.key(vk, ctrl, shift, win),
            Event::KeyUp { vk } => self.key_up(vk),
            Event::Char(c) => {
                #[cfg(feature = "game-safe")]
                if self.super_holding {
                    return;
                }
                if let Some(screen) = self
                    .screens
                    .iter_mut()
                    .find(|s| s.dash_state.renaming.is_some())
                {
                    if let Some((_, buf)) = &mut screen.dash_state.renaming
                        && !c.is_control()
                        && buf.chars().count() < 48
                    {
                        buf.push(c);
                        screen.dirty = true;
                    }
                    return;
                }
                if self.screens.iter().any(|s| s.wifi.wanted) {
                    let view = &mut self.state.wifi;
                    if view.asks_password
                        && view.selected.is_some()
                        && view.joining.is_none()
                        && !c.is_control()
                        && view.password.chars().count() < 64
                    {
                        view.password.push(c);
                        self.mark_all_dirty();
                    }
                    return;
                }
                if self.screens.iter().any(|s| s.launcher.wanted) {
                    self.launcher.type_text(&c.to_string());
                    self.refresh_launcher();
                }
            }
            Event::Deactivated { hwnd } => {
                #[cfg(feature = "game-safe")]
                if self.super_holding && self.screens.iter().any(|s| s.id() == hwnd) {
                    self.end_safe_super_hold();
                    self.disarm_custom_super(false);
                }
                if self.super_single_tap_pending
                    && self.screens.iter().any(|s| s.id() == hwnd)
                {
                    self.cancel_pending_super_tap();
                    self.clear_super_leader();
                    self.disarm_custom_super(false);
                }
                if self.pending_focus_return.is_some()
                    && self.screens.iter().any(|s| s.id() == hwnd)
                {
                    self.cancel_pending_focus_return();
                    self.close_keyboard_drawers();
                } else if self.keyboard == Some(hwnd) && self.start_replaced.is_none() {
                    self.close_keyboard_drawers();
                }
            }
            Event::Command(command) => self.command(&command),
            Event::Service(message) => self.service(message),
            Event::SettingChange { action, area } => {
                // SPI_SETDESKWALLPAPER
                if action == 0x0014 {
                    self.wallpaper_changed(false);
                }
                // SPI_SETWORKAREA: desktop icons follow the free space, and
                // a reservation Windows dropped is put back.
                if action == 0x002F {
                    for desk in &mut self.desks {
                        desk.dirty = true;
                    }
                    self.repair_reservation();
                }
                if area == "ImmersiveColorSet" {
                    self.recompute_theme();
                }
            }
            Event::DisplayChange => self.follow_displays(),
            Event::ScreensOn(false) => self.dark = Some(Instant::now()),
            Event::ScreensOn(true) => self.lights_on(),
            Event::FilesOver(over) => {
                self.state.shelf.receiving = over;
                self.mark_all_dirty();
            }
            Event::FilesDropped(taken) => {
                self.keep_on_shelf(taken);
            }
            Event::DeskDragged { hwnd, at } => self.desk_dragged(hwnd, at),
            Event::DeskDropped { hwnd, at, files } => self.desk_dropped(hwnd, at, &files),
            Event::PointerMoved => {
                POINTER_PENDING.store(false, Ordering::Release);
                // Someone is there, whatever Windows said of the screens.
                self.lights_on();
                let now = Instant::now();
                self.pointer_seen = now;
                if self
                    .pointer_polled
                    .is_some_and(|at| now.duration_since(at) < POINTER_EVERY)
                {
                    // Looked a moment ago: once more shortly, for where it
                    // ends up.
                    if !self.pointer_timer {
                        self.pointer_timer = true;
                        // SAFETY: One-shot timer on our window.
                        unsafe {
                            SetTimer(
                                Some(self.control),
                                TIMER_POINTER,
                                POINTER_EVERY.as_millis() as u32,
                                None,
                            );
                        }
                    }
                } else {
                    self.pointer_polled = Some(now);
                    self.poll_pointer();
                    self.desk_poll();
                }
            }
            Event::Timer(TIMER_DWELL) => {
                // SAFETY: One-shot: stop it.
                unsafe {
                    let _ = KillTimer(Some(self.control), TIMER_DWELL);
                }
                self.poll_pointer();
            }
            Event::Timer(TIMER_BAR) => {
                // SAFETY: One-shot: stop it.
                unsafe {
                    let _ = KillTimer(Some(self.control), TIMER_BAR);
                }
                self.poll_pointer();
            }
            Event::Timer(TIMER_POINTER) => {
                // SAFETY: One-shot: stop it.
                unsafe {
                    let _ = KillTimer(Some(self.control), TIMER_POINTER);
                }
                self.pointer_timer = false;
                self.pointer_polled = Some(Instant::now());
                self.poll_pointer();
                self.desk_poll();
            }
            Event::Timer(TIMER_POLL) => {
                let now = Instant::now();
                for screen in &mut self.screens {
                    if screen.fs_bar_hold_until.is_some_and(|until| now >= until) {
                        screen.fs_bar_hold_until = None;
                        screen.dirty = true;
                    }
                }
                let notice_expired = self.state.workspace_notice.as_ref().is_some_and(|notice| {
                    now.saturating_duration_since(notice.shown)
                        >= crate::notifications::banners::WORKSPACE_TIME
                });
                if notice_expired {
                    self.state.workspace_notice = None;
                }
                if self.state.notifications.tick(now) || notice_expired {
                    self.mark_screens_dirty();
                }
                // Only tick the dashboard at 10 Hz while the Media page is
                // actively playing with synced lyrics; static dashboard views
                // and 1 s media progress are driven by `second()` instead.
                let media_playing = self.state.media.as_ref().is_some_and(|t| t.playing);
                let dashboard_lyrics = media_playing
                    && self.state.lyrics.is_some()
                    && self.screens.iter().any(|screen| {
                        screen.dashboard.wanted
                            && !screen.is_fullscreen
                            && screen.dash_state.page == crate::modules::dashboard::Page::Media
                    });
                if dashboard_lyrics
                    && now.duration_since(self.dashboard_tick) >= Duration::from_millis(100)
                {
                    self.dashboard_tick = now;
                    for screen in &mut self.screens {
                        if screen.dashboard.wanted
                            && !screen.is_fullscreen
                            && screen.dash_state.page == crate::modules::dashboard::Page::Media
                        {
                            screen.dirty = true;
                        }
                    }
                }
                // The sound, for the visualizers and the neon frame (the
                // desktop's widgets redraw on their own while music plays).
                if let Some(spectrum) = &self.spectrum {
                    self.state.spectrum = spectrum.frame(now);
                    // Not behind a full-screen app, where it doesn't show.
                    let dashboard_music = self.screens.iter().any(|screen| {
                        screen.dashboard.wanted
                            && matches!(
                                screen.dash_state.page,
                                crate::modules::dashboard::Page::Dashboard
                            )
                    });
                    let neon = self.neon_shows();
                    let bar_music = self.bar_music();
                    // The frame and the bar follow the music at a calmer
                    // rate than the pointer poll: each redraw covers whole
                    // screens, and 30 a second kept a core busy.
                    let every = crate::pace::frame(match self.config.appearance.performance() {
                        norbanner_config::Performance::Max => 125,
                        norbanner_config::Performance::Balanced => 66,
                        norbanner_config::Performance::Visual => 33,
                    });
                    let every = Duration::from_millis(every.into());
                    let centre = self.screens.iter().any(|s| s.session.wanted);
                    let due = now.duration_since(self.music_tick) >= every;
                    if due && (neon || bar_music || dashboard_music || centre) {
                        self.music_tick = now;
                        for screen in &mut self.screens {
                            let music_page = screen.dashboard.wanted
                                && matches!(
                                    screen.dash_state.page,
                                    crate::modules::dashboard::Page::Dashboard
                                );
                            screen.dirty |=
                                !screen.is_fullscreen && (music_page || screen.session.wanted);
                            screen.tick |= !screen.is_fullscreen && (neon || bar_music);
                        }
                    }
                }
                // The charger's animation and notice run for a moment.
                if self.state.plug.is_some_and(|(_, at)| {
                    at.elapsed() < crate::modules::battery::PLUG_SHOWN + Duration::from_millis(150)
                }) {
                    for screen in &mut self.screens {
                        screen.dirty = true;
                    }
                }
                // So does a notice.
                if let Some(notice) = &self.state.notice {
                    if !notice.alive(now) {
                        self.state.notice = None;
                    }
                    for screen in &mut self.screens {
                        screen.dirty = true;
                    }
                }
                // The Wi-Fi and Bluetooth panels' spinners turn while they
                // work.
                if self.state.wifi.scanning || self.state.wifi.joining.is_some() {
                    for screen in &mut self.screens {
                        screen.dirty |= screen.wifi.wanted
                            || (screen.session.wanted && self.state.wifi.joining.is_some());
                    }
                }
                if self.state.bt_panel.searching || self.state.bt_panel.busy.is_some() {
                    for screen in &mut self.screens {
                        screen.dirty |= screen.bluetooth.wanted;
                    }
                }
                // A wallpaper's card growing and a command's status, and the
                // gallery's pictures, read as they come into view.
                if self.launcher.animating(Instant::now()) {
                    for screen in &mut self.screens {
                        screen.dirty |= screen.launcher.wanted;
                    }
                }
                if self.screens.iter().any(|s| s.launcher.wanted) {
                    self.request_wall_thumbs();
                }
                // The launcher's Settings button breathes until it is used.
                if !self.config.launcher.settings_seen {
                    for screen in &mut self.screens {
                        screen.dirty |= screen.launcher.wanted;
                    }
                }
                self.poll_pointer();
                self.desk_poll();
            }
            Event::Timer(TIMER_SECOND) => {
                self.second();
                self.look_at_corners();
                // The screen sample ages: take it again now and then, unless
                // something full-screen is in front (never active in `game-safe`
                // since `samples_screen()` returns false).
                if self.samples_screen()
                    && self.captured_at.elapsed() >= CAPTURE_REFRESH
                    && !full_screen_app()
                {
                    self.captured_at = Instant::now();
                    self.wallpaper_changed(true);
                }
            }
            Event::Timer(TIMER_WINDOWS) => {
                // SAFETY: One-shot: stop it.
                unsafe {
                    let _ = KillTimer(Some(self.control), TIMER_WINDOWS);
                }
                self.reconcile_desktops();
                self.keep_desks_low();
                self.look_for_cover();
            }
            Event::Timer(TIMER_DESKTOPS) => self.check_desktop_switch(),
            Event::Timer(TIMER_WALLPAPER) => {
                // SAFETY: One-shot: stop it.
                unsafe {
                    let _ = KillTimer(Some(self.control), TIMER_WALLPAPER);
                }
                let force = std::mem::take(&mut self.wallpaper_forced);
                self.wallpaper_changed(force);
            }
            Event::Timer(TIMER_LYRICS) => self.sync_lyrics(),
            Event::Timer(TIMER_DESK_ANIM) => self.desk_anim_tick(),
            Event::Timer(TIMER_BLINK) => {
                // SAFETY: One-shot: stop it.
                unsafe {
                    let _ = KillTimer(Some(self.control), TIMER_BLINK);
                }
            }
            Event::Timer(TIMER_LOGO) => {
                if self.logo_running
                    && let Some((_, logo)) = &self.state.logo
                {
                    let (_, left) = logo.frame(now);
                    let next =
                        norbanner_core::anim::next_tick(left, crate::pace::frame(LOGO_EVERY));
                    // SAFETY: Retimes our own window's timer.
                    unsafe { SetTimer(Some(self.control), TIMER_LOGO, next, None) };
                }
                let border = self.config.frame_depth();
                for screen in &mut self.screens {
                    screen.tick |= shows_logo(screen, border);
                }
            }
            Event::Timer(TIMER_WAVE) => {
                if matches!(self.island_timer, Some(IslandTimer::Hide(_))) {
                    self.island_timer = None;
                    // SAFETY: Stops one-shot hide timer so early coalescing re-arms cleanly.
                    unsafe {
                        let _ = KillTimer(Some(self.control), TIMER_WAVE);
                    }
                }
                for screen in &mut self.screens {
                    screen.tick |= screen.lyrics.wanted;
                }
            }
            Event::Timer(TIMER_KEYBOARD) => {
                // SAFETY: One-shot: stop it.
                unsafe {
                    let _ = KillTimer(Some(self.control), TIMER_KEYBOARD);
                }
                self.poll_pointer();
            }
            Event::Timer(TIMER_START) => self.replace_start_menu(),
            Event::Timer(TIMER_LANGUAGE) => {
                // SAFETY: One-shot: stop it.
                unsafe {
                    let _ = KillTimer(Some(self.control), TIMER_LANGUAGE);
                }
                self.check_language();
            }
            Event::Timer(TIMER_OSD) => {
                // SAFETY: One-shot: stop it.
                unsafe {
                    let _ = KillTimer(Some(self.control), TIMER_OSD);
                }
                #[cfg(feature = "game-safe")]
                if self.bounded_osd.expired(now) {
                    self.bounded_osd.hide();
                }
                self.hover(now);
            }
            Event::Timer(TIMER_NUMBERS) => {
                // SAFETY: One-shot: stop it.
                unsafe {
                    let _ = KillTimer(Some(self.control), TIMER_NUMBERS);
                }
                // They are what the Windows / custom Super key opens: not while
                // it goes to desktops.
                let win = hotkeys::win_held() && !hotkeys::number_desktops();
                #[cfg(feature = "game-safe")]
                let custom_held = self.super_holding;
                #[cfg(not(feature = "game-safe"))]
                let custom_held = hotkeys::custom_super_held();
                let custom = custom_held
                    && hotkeys::super_numbers_enabled()
                    && !hotkeys::super_number_desktops();
                self.show_app_numbers(win || custom);
            }
            Event::Timer(TIMER_RETURN_FOCUS) => {
                let Some((target, since)) = self.pending_focus_return else {
                    // SAFETY: Stop stale timer.
                    unsafe {
                        let _ = KillTimer(Some(self.control), TIMER_RETURN_FOCUS);
                    }
                    return;
                };
                if !Self::alt_held() || since.elapsed() >= Duration::from_millis(600) {
                    self.cancel_pending_focus_return();
                    let front = tracker::foreground_window();
                    self.close_keyboard_drawers();
                    let app = HWND(target as *mut _);
                    // SAFETY: Read-only query; a window that is gone reads as false.
                    let minimized =
                        unsafe { windows::Win32::UI::WindowsAndMessaging::IsIconic(app) }.as_bool();
                    if !minimized
                        && !app.is_invalid()
                        && self.screens.iter().any(|s| s.id() == front)
                    {
                        shell_launcher::activate(&[target]);
                    }
                }
            }
            Event::Timer(TIMER_SUPER_LEADER) => {
                self.clear_super_leader();
                let open = self
                    .screens
                    .iter()
                    .any(|s| s.launcher.wanted || s.session.wanted);
                if self.super_armed.is_some() && !open && !self.super_single_tap_pending {
                    self.disarm_custom_super(true);
                }
            }
            Event::Timer(TIMER_SUPER_SINGLE_TAP) => {
                self.cancel_pending_super_tap();
                let target = self.custom_super_target();
                let open = match target {
                    CustomSuperTarget::Launcher => self.screens.iter().any(|s| s.launcher.wanted),
                    CustomSuperTarget::Dashboard | CustomSuperTarget::Workspaces => {
                        self.screens.iter().any(|s| s.dashboard.wanted)
                    }
                    CustomSuperTarget::None => true,
                };
                if !open {
                    self.trigger_custom_super_target(target);
                }
            }
            #[cfg(feature = "game-safe")]
            Event::Timer(TIMER_SUPER_HOLD) => {
                if self.super_holding {
                    let used = self.super_hold_used;
                    self.end_safe_super_hold();
                    if !used {
                        self.handle_custom_super_tap();
                    } else if self.keyboard.is_none() {
                        self.disarm_custom_super(true);
                    }
                }
            }
            Event::Timer(_) => {}
            Event::SuperTap | Event::Hotkey(hotkeys::HOTKEY_LAUNCHER) => self.toggle_launcher(),
            Event::Hotkey(hotkeys::HOTKEY_SUPER) => {
                #[cfg(feature = "game-safe")]
                {
                    if self.super_holding {
                        // OS key-repeat of HOTKEY_SUPER proves the key is still
                        // held down: keep the lost-keyup watchdog alive until
                        // release (450 ms exceeds Windows' slowest repeat rate).
                        // SAFETY: Resets one-shot watchdog timer on our own window.
                        unsafe {
                            SetTimer(Some(self.control), TIMER_SUPER_HOLD, 450, None);
                        }
                        return;
                    }
                    if hotkeys::custom_super_has_chords() && self.arm_custom_super() {
                        self.begin_safe_super_hold();
                    } else {
                        self.handle_custom_super_tap();
                    }
                    return;
                }
                #[cfg(not(feature = "game-safe"))]
                if !hotkeys::custom_super_held() {
                    // HOTKEY_SUPER is registered without MOD_NOREPEAT; filter
                    // ~30ms OS auto-repeats if the key is held over an elevated app.
                    let now = Instant::now();
                    let repeat = self
                        .super_hotkey_at
                        .is_some_and(|at| now.duration_since(at) < Duration::from_millis(60));
                    self.super_hotkey_at = Some(now);
                    if repeat {
                        return;
                    }
                    if hotkeys::custom_super_has_chords() && self.arm_custom_super() {
                        // Now that our own window is foreground, Windows
                        // unblocks WH_KEYBOARD_LL even after an elevated game.
                        // If the key is still down, wait for a chord or release;
                        // if already released (very fast tap), fire immediately.
                        if hotkeys::custom_super_vk_down() {
                            hotkeys::begin_custom_super_hold();
                        } else {
                            self.handle_custom_super_tap();
                        }
                    } else {
                        self.handle_custom_super_tap();
                    }
                } else if !hotkeys::custom_super_has_chords() {
                    hotkeys::mark_custom_super_used();
                    self.handle_custom_super_tap();
                } else {
                    self.arm_custom_super();
                }
            }
            Event::CustomSuperTap => self.handle_custom_super_tap(),
            Event::CustomSuperCommand(place) => {
                self.run_shortcut(place);
                self.disarm_custom_super(true);
            }
            Event::CustomSuperKey(down) => {
                // SAFETY: One-shot timer on our own window.
                unsafe {
                    if down && hotkeys::super_numbers_enabled() {
                        SetTimer(Some(self.control), TIMER_NUMBERS, 350, None);
                    } else {
                        let _ = KillTimer(Some(self.control), TIMER_NUMBERS);
                    }
                }
                if !down {
                    self.show_app_numbers(false);
                    self.disarm_custom_super(true);
                }
            }
            Event::Hotkey(hotkeys::HOTKEY_SESSION) => self.toggle_session(),
            Event::Hotkey(hotkeys::HOTKEY_VOLUME_UP) => self.perform(Action::VolumeStep(1)),
            Event::Hotkey(hotkeys::HOTKEY_VOLUME_DOWN) => self.perform(Action::VolumeStep(-1)),
            Event::Hotkey(hotkeys::HOTKEY_VOLUME_MUTE) => {
                self.perform(Action::ToggleMute);
                self.show_osd();
            }
            Event::Hotkey(id)
                if (hotkeys::HOTKEY_WORKSPACE_BASE..hotkeys::HOTKEY_WORKSPACE_BASE + 9)
                    .contains(&id) =>
            {
                self.disarm_custom_super(false);
                self.request_desktop(
                    (id - hotkeys::HOTKEY_WORKSPACE_BASE) as usize,
                    true,
                    Vec::new(),
                    None,
                );
            }
            Event::Hotkey(id) if id >= hotkeys::HOTKEY_COMMANDS => {
                self.run_shortcut((id - hotkeys::HOTKEY_COMMANDS) as usize);
            }
            Event::Hop(index) => {
                self.disarm_custom_super(false);
                self.request_desktop(index, true, Vec::new(), None);
            }
            Event::Workspace(index) => {
                self.disarm_custom_super(false);
                self.perform(Action::GoToDesktop(index));
            }
            Event::WorkspaceStep(step) => self.perform(Action::StepDesktop(step)),
            Event::Notifications => self.perform(Action::ToggleNotifications),
            Event::AppKey { index, new } => {
                self.disarm_custom_super(false);
                self.app_key(index, new);
            }
            Event::WinKey(down) => {
                // SAFETY: One-shot timer on our own window.
                unsafe {
                    if down {
                        SetTimer(Some(self.control), TIMER_NUMBERS, 350, None);
                    } else {
                        let _ = KillTimer(Some(self.control), TIMER_NUMBERS);
                    }
                }
                if !down {
                    self.show_app_numbers(false);
                }
            }
            Event::VolumeKey(0) => {
                self.perform(Action::ToggleMute);
                self.show_osd();
            }
            Event::VolumeKey(step) => self.perform(Action::VolumeStep(step)),
            Event::LanguageKey(step) => {
                self.refresh_keyboard();
                if let Some(layout) = self.state.keyboard.step(step) {
                    self.set_keyboard(layout);
                    self.show_keyboard_languages(KEYBOARD_SHOWN);
                }
            }
            Event::Hotkey(_) => {}
            Event::Foreground => {
                #[cfg(not(feature = "game-safe"))]
                hotkeys::set_foreground_elevated(shell_launcher::foreground_is_elevated());
                self.refresh_lock_keys();
                if hotkeys::start_off() && self.start_replaced.is_none() && windows_panel_in_front()
                {
                    self.start_checks = START_CHECKS;
                    self.replace_start_menu();
                }
                self.refresh_keyboard();
                if self.desktop_switch.is_none() {
                    self.refresh_active();
                }
                if !self.defer_window_scan() {
                    self.keep_desks_low();
                    self.look_for_cover();
                }
            }
            Event::Reordered => {
                if self.keep_desks_low() {
                    self.look_for_cover();
                }
            }
            // Keep the scan scheduled after the slide even during window bursts.
            Event::WindowsChanged if self.state.transition(Instant::now()).is_some() => {}
            Event::WindowsChanged => {
                // Bursts of window events: refresh once they settle.
                // SAFETY: Timer on our own window.
                unsafe {
                    SetTimer(Some(self.control), TIMER_WINDOWS, 250, None);
                }
            }
            // The shell's own call for tray icons: nothing restarted, but
            // Explorer may forget the AppBars on hearing it.
            Event::TaskbarCreated if crate::tray_host::announced_recently() => {
                self.reserve_space_with(true);
            }
            Event::TaskbarCreated => {
                hotkeys::set_instant_workspaces(
                    !self.config.bar.workspaces.windows_switch_animation
                        && desktops::can_switch_directly(),
                );
                self.watch_taskbar();
                if self.config.general.replace_taskbar {
                    taskbar::take_over();
                }
                // Explorer restarted and forgot every AppBar.
                self.reserve_space_with(true);
                // Apps showed their icons to the new Explorer: ahead of it
                // again, the shell asks them once more.
                if let Some(host) = &self.tray_host {
                    host.keep_first();
                    host.announce();
                }
            }
            Event::CheckGpu => {
                self.check_gpu();
            }
            Event::Quit => self.quit = true,
        }
    }

    fn request_visible_icons(&self) {
        // As many as the home grid or the results ever show.
        let (columns, rows) = self.launcher.dimensions();
        let shown = (columns * (rows + 2)).max(crate::modules::launcher::home_grid_capacity(
            self.config.launcher.show_categories,
        ));
        for item in self
            .launcher
            .items
            .iter()
            .skip(self.launcher.first)
            .take(shown)
        {
            if let crate::modules::launcher::Kind::App(id) = &item.kind {
                let _ = self.state.icons.get(id);
            }
        }
    }

    fn key(&mut self, vk: u16, ctrl: bool, shift: bool, win: bool) {
        // The confirmation owns the keyboard while it shows: Enter confirms,
        // Escape cancels, and nothing else reaches the UI behind it.
        if self.state.confirm_power.is_some() {
            if vk == VK_ESCAPE.0 {
                self.perform(Action::CancelPower);
            } else if vk == VK_RETURN.0
                // Not the same press that asked for it (from the launcher),
                // repeating while it is held.
                && self
                    .state
                    .confirm_power
                    .is_some_and(|c| c.at.elapsed() > Duration::from_millis(700))
            {
                self.perform(Action::ConfirmPower);
            }
            return;
        }
        // Windows owns Win+Arrow for Snap and virtual desktop navigation.
        // Do not let an active keyboard drawer treat those arrows as UI input.
        if is_windows_arrow(vk, win) {
            return;
        }
        let launcher_open = self.screens.iter().any(|s| s.launcher.wanted);
        let session_open = self.screens.iter().any(|s| s.session.wanted);

        #[cfg(feature = "game-safe")]
        if self.super_holding {
            use windows::Win32::UI::Input::KeyboardAndMouse::{
                VIRTUAL_KEY, VK_CONTROL, VK_LCONTROL, VK_LSHIFT, VK_LWIN, VK_RCONTROL, VK_RSHIFT,
                VK_RWIN, VK_SHIFT,
            };
            // OS key-repeat of the held custom Super key proves it is still
            // down: refresh the lost-keyup watchdog and stay armed.
            if hotkeys::is_custom_super_vk(vk) {
                // SAFETY: Resets one-shot watchdog timer on our own window.
                unsafe {
                    SetTimer(Some(self.control), TIMER_SUPER_HOLD, 450, None);
                }
                return;
            }
            let bare_mod = matches!(
                VIRTUAL_KEY(vk),
                VK_MENU
                    | VK_LMENU
                    | VK_RMENU
                    | VK_CONTROL
                    | VK_LCONTROL
                    | VK_RCONTROL
                    | VK_SHIFT
                    | VK_LSHIFT
                    | VK_RSHIFT
                    | VK_LWIN
                    | VK_RWIN
            );
            if bare_mod {
                // SAFETY: Keep watchdog alive while user presses chord modifiers.
                unsafe {
                    SetTimer(Some(self.control), TIMER_SUPER_HOLD, 450, None);
                }
                return;
            }
            if vk == VK_ESCAPE.0 {
                self.end_safe_super_hold();
                if !launcher_open && !session_open {
                    self.disarm_custom_super(true);
                }
                return;
            }
            let alt = Self::alt_held();
            if let Some(place) = hotkeys::match_super_chord(vk, ctrl, shift, alt) {
                self.super_hold_used = true;
                self.cancel_pending_super_tap();
                self.clear_super_leader();
                // SAFETY: Keep a short release watchdog in case the chord moves
                // focus away before WM_KEYUP arrives, so super_holding resets.
                unsafe {
                    SetTimer(Some(self.control), TIMER_SUPER_HOLD, 450, None);
                    let _ = KillTimer(Some(self.control), TIMER_NUMBERS);
                }
                self.show_app_numbers(false);
                self.run_shortcut(place);
                return;
            }
            if hotkeys::super_numbers_enabled() && (0x31..=0x39).contains(&vk) && !ctrl && !win {
                let index = (vk - 0x31) as usize;
                self.super_hold_used = true;
                self.cancel_pending_super_tap();
                self.clear_super_leader();
                // SAFETY: Keep a short release watchdog in case app activation
                // steals WM_KEYUP, so super_holding clears cleanly.
                unsafe {
                    SetTimer(Some(self.control), TIMER_SUPER_HOLD, 450, None);
                    let _ = KillTimer(Some(self.control), TIMER_NUMBERS);
                }
                self.show_app_numbers(false);
                if launcher_open {
                    self.close_keyboard_drawers();
                }
                self.disarm_custom_super(false);
                if self.config.launcher.super_numbers == "desktops" {
                    self.request_desktop(index, true, Vec::new(), None);
                } else {
                    self.app_key(index, shift);
                }
                return;
            }
            // Any other key pressed while holding Super cancels the tap so we
            // don't accidentally pop open the launcher on release.
            self.super_hold_used = true;
            return;
        }

        if let Some(deadline) = self.super_leader_until {
            if Instant::now() <= deadline {
                use windows::Win32::UI::Input::KeyboardAndMouse::{
                    VIRTUAL_KEY, VK_CONTROL, VK_LCONTROL, VK_LSHIFT, VK_LWIN, VK_RCONTROL,
                    VK_RSHIFT, VK_RWIN, VK_SHIFT,
                };
                let bare_mod = matches!(
                    VIRTUAL_KEY(vk),
                    VK_MENU
                        | VK_LMENU
                        | VK_RMENU
                        | VK_CONTROL
                        | VK_LCONTROL
                        | VK_RCONTROL
                        | VK_SHIFT
                        | VK_LSHIFT
                        | VK_RSHIFT
                        | VK_LWIN
                        | VK_RWIN
                );
                if bare_mod {
                    return;
                }
                #[cfg(feature = "game-safe")]
                if !launcher_open
                    && let Some(place) =
                        hotkeys::match_super_chord(vk, ctrl, shift, Self::alt_held())
                {
                    self.cancel_pending_super_tap();
                    self.clear_super_leader();
                    self.run_shortcut(place);
                    if self.keyboard.is_none() {
                        self.disarm_custom_super(true);
                    }
                    return;
                }
                if (0x31..=0x39).contains(&vk)
                    && !ctrl
                    && !win
                    && (!launcher_open || self.launcher.query.is_empty())
                {
                    let index = (vk - 0x31) as usize;
                    self.cancel_pending_super_tap();
                    self.clear_super_leader();
                    if launcher_open {
                        self.close_keyboard_drawers();
                    }
                    self.disarm_custom_super(false);
                    if self.config.launcher.super_numbers == "desktops" {
                        self.request_desktop(index, true, Vec::new(), None);
                    } else {
                        self.app_key(index, shift);
                    }
                    return;
                }
                if vk == VK_ESCAPE.0 && self.super_armed.is_some() && !launcher_open {
                    self.cancel_pending_super_tap();
                    self.clear_super_leader();
                    self.disarm_custom_super(true);
                    return;
                }
            }
            self.clear_super_leader();
        }

        let vk = windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY(vk);
        if self
            .screens
            .iter()
            .any(|screen| screen.notifications_pinned)
        {
            use crate::notifications::View::Drawer;
            match vk {
                VK_ESCAPE => {
                    self.return_focus();
                    self.close_keyboard_drawers();
                }
                VK_UP => self.perform(Action::ScrollNotifications(Drawer, -1)),
                VK_DOWN => self.perform(Action::ScrollNotifications(Drawer, 1)),
                _ => {}
            }
            return;
        }
        if let Some(i) = self
            .screens
            .iter()
            .position(|s| s.dash_state.renaming.is_some())
        {
            match vk {
                VK_RETURN => {
                    if let Some((id, buf)) = self.screens[i].dash_state.renaming.take() {
                        let name = buf.trim();
                        if let Err(error) = desktops::rename(id, name) {
                            norbanner_shell::log::line(&format!(
                                "Could not rename desktop: {error}"
                            ));
                        }
                        self.screens[i].dashboard_pinned = false;
                        self.screens[i].set_activatable(false);
                        self.screens[i].dirty = true;
                        self.keyboard = None;
                        self.return_focus();
                        self.reconcile_desktops();
                    }
                }
                VK_ESCAPE => self.cancel_desktop_rename(),
                VK_BACK => {
                    if let Some((_, buf)) = &mut self.screens[i].dash_state.renaming {
                        buf.pop();
                        self.screens[i].dirty = true;
                    }
                }
                _ => {}
            }
            return;
        }
        if self.screens.iter().any(|s| s.wifi.wanted) && self.wifi_key(vk, ctrl) {
            return;
        }
        if self.screens.iter().any(|s| s.bluetooth.wanted) && vk == VK_ESCAPE {
            if self.state.bt_panel.selected.take().is_none() {
                self.close_keyboard_drawers();
            }
            self.mark_all_dirty();
            return;
        }
        if self
            .screens
            .iter()
            .any(|s| s.mixer.wanted && s.mixer_pinned)
            && vk == VK_ESCAPE
        {
            self.close_keyboard_drawers();
            self.mark_all_dirty();
            return;
        }
        if self.keyboard.is_none()
            && vk == VK_ESCAPE
            && self.screens.iter().any(|s| s.dashboard.wanted)
        {
            self.perform(Action::CloseDrawers);
            return;
        }
        if !launcher_open
            && !session_open
            && vk == VK_ESCAPE
            && self
                .screens
                .iter()
                .any(|s| s.dashboard_pinned && s.dashboard.wanted)
        {
            let now = Instant::now();
            let scale = self.config.appearance.anim();
            for screen in &mut self.screens {
                if screen.dashboard.wanted {
                    screen.dashboard.set(false, scale, now);
                    screen.dashboard_pinned = false;
                    screen.dash_state.select(
                        crate::modules::dashboard::Page::Dashboard,
                        scale,
                        now,
                    );
                    screen.dirty = true;
                }
            }
            self.close_and_return_focus();
            return;
        }
        if launcher_open {
            match vk {
                VK_ESCAPE | VK_BACK
                    if self.launcher.home
                        && !self.config.launcher.design.is_list()
                        && self.launcher.view != crate::modules::launcher::View::Categories =>
                {
                    self.launcher
                        .show(crate::modules::launcher::View::Categories);
                }
                VK_ESCAPE => {
                    self.close_keyboard_drawers();
                    self.return_focus();
                }
                VK_RETURN => self.perform(Action::LauncherRun(self.launcher.selected)),
                VK_UP => self.launcher.move_grid(0, -1),
                VK_DOWN => self.launcher.move_grid(0, 1),
                VK_LEFT if self.launcher.dimensions().0 > 1 => self.launcher.move_grid(-1, 0),
                VK_RIGHT if self.launcher.dimensions().0 > 1 => self.launcher.move_grid(1, 0),
                VK_PRIOR => self.launcher.page(-1),
                VK_NEXT => self.launcher.page(1),
                VK_HOME => self.launcher.move_selection(i32::MIN / 2),
                VK_END => self.launcher.move_selection(i32::MAX / 2),
                VK_TAB => self.launcher.move_selection(if shift { -1 } else { 1 }),
                VK_BACK => {
                    self.launcher.backspace(ctrl);
                    self.refresh_launcher();
                }
                _ if ctrl && vk.0 == u16::from(b'J') => self.launcher.move_selection(1),
                _ if ctrl && vk.0 == u16::from(b'K') => self.launcher.move_selection(-1),
                _ => return,
            }
            self.request_wall_thumbs();
            self.request_visible_icons();
        } else if session_open {
            match vk {
                VK_ESCAPE => self.close_keyboard_drawers(),
                VK_UP | VK_LEFT => self.session.move_focus(-1),
                VK_DOWN | VK_RIGHT | VK_TAB => self.session.move_focus(if shift { -1 } else { 1 }),
                VK_RETURN => {
                    // Nothing chosen with the arrows: Enter does nothing.
                    if let Some(at) = self.session.focused {
                        let (action, _) = crate::modules::session::BUTTONS[at];
                        self.perform(Action::Session(action));
                    }
                }
                _ => return,
            }
        }
        self.mark_all_dirty();
    }

    fn service(&mut self, message: u32) {
        match message {
            WM_AUDIO | WM_SYSTEM_OSD => {
                let before = self.state.volume;
                self.state.volume = self.audio.as_mut().and_then(AudioWatch::volume);
                let dragging = self.screens.iter().any(|s| s.drag.is_some());
                if level_changed(before, self.state.volume) && !dragging {
                    self.show_osd_unless_bar_mixer();
                }
                // Brightness keys bypass the audio callback. Confirm changes
                // on the worker since reading a monitor can be slow.
                if message == WM_SYSTEM_OSD {
                    self.brightness_key = Some(Instant::now());
                    self.read_brightness();
                }
                if before != self.state.volume {
                    self.mark_screens_dirty();
                }
            }
            WM_NETWORK => {
                let next = Some(norbanner_shell::status::network());
                if next != self.state.network {
                    self.state.network = next;
                    self.mark_screens_dirty();
                }
            }
            WM_BLUETOOTH => {
                let next = self.bluetooth.as_ref().map(bluetooth::Monitor::is_on);
                if next != self.state.bluetooth {
                    self.state.bluetooth = next;
                    self.mark_screens_dirty();
                }
            }
            WM_MEDIA => {
                self.state.media = self.media.as_ref().and_then(media::Watch::snapshot);
                self.update_ambient();
                self.sync_lyrics();
                let show_on_screens = self.bar_music()
                    || self.screens.iter().any(|s| {
                        s.dashboard.wanted || s.lyrics.wanted || s.windows.wanted
                    });
                if show_on_screens {
                    self.mark_screens_dirty();
                }
                if self.desk_shows_media() || self.music_wall() || self.lyrics_wanted() {
                    self.mark_desks_dirty();
                }
            }
            WM_LYRICS => {
                if let Some(fetcher) = &mut self.lyrics {
                    fetcher.collect();
                }
                self.sync_lyrics();
                if self.screens.iter().any(|s| {
                    s.lyrics.wanted
                        || (s.dashboard.wanted && s.dash_state.page.shows_media())
                }) {
                    self.mark_screens_dirty();
                }
                if self.lyrics_wanted() {
                    self.mark_desks_dirty();
                }
            }
            WM_DESKTOPS => {
                if let Some(watch) = &mut self.desktops_watch {
                    watch.arm();
                }
                self.desktop_registry_changed();
            }
            WM_NIGHT_LIGHT => {
                if let Some(watch) = &mut self.night_light_watch {
                    watch.arm();
                }
                self.read_night_light();
            }
            WM_WALLPAPER => {
                if let Some(watch) = &mut self.wallpaper_watch {
                    watch.arm();
                }
                // SAFETY: One-shot timer on our window, restarted by each change.
                unsafe {
                    SetTimer(Some(self.control), TIMER_WALLPAPER, 400, None);
                }
            }
            WM_ENGINE_WALLPAPER => {
                if let Some(watch) = &mut self.engine_watch {
                    watch.arm();
                }
                // Do NOT force `wallpaper_forced = true` here: Wallpaper Engine
                // writes unrelated state files in its folder, and `engine_same`
                // compares the actual active wallpaper entry before reloading.
                // SAFETY: One-shot timer on our window, restarted by each change.
                unsafe {
                    SetTimer(Some(self.control), TIMER_WALLPAPER, 400, None);
                }
            }
            WM_LOCK_KEYS => {
                self.refresh_lock_keys();
            }
            WM_LANGUAGE => {
                self.refresh_keyboard();
                self.show_keyboard_languages(KEYBOARD_SHOWN);
            }
            WM_STAR_PLAY => {
                self.perform(Action::StarPlay);
                self.mark_screens_dirty();
            }
            // An arrow on Star Play: the other answer.
            WM_STAR_TOGGLE => {
                if let Some(overlay) = self.state.overlay
                    && overlay.waiting(Instant::now())
                {
                    self.state.overlay = Some(overlay.toggled(Instant::now()));
                    self.mark_all_dirty();
                }
            }
            // Over a full-screen app Windows may not bring its indicator up,
            // which is what tells of the brightness keys elsewhere.
            WM_BRIGHTNESS => {
                if self.screens.iter().any(|s| s.is_fullscreen) {
                    self.brightness_key = Some(Instant::now());
                    self.read_brightness();
                }
            }
            WM_CONFIG => {
                self.reload_config();
                self.mark_all_dirty();
            }
            crate::state::WM_ICONS => {
                if self.state.icons.receive() {
                    self.mark_all_dirty();
                }
            }
            WM_WORKER => self.receive_work(),
            _ => {}
        }
    }

    /// Lets go of the wallpaper that was shown before the one there is now.
    fn drop_old_wallpaper(&mut self) {
        if let Some((old, ..)) = self.state.wallpaper_before.take() {
            paint::forget_image(crate::state::image_key(&format!("desk-wallpaper:{old}")));
            self.mark_desks_dirty();
        }
    }

    fn receive_work(&mut self) {
        let now = Instant::now();
        // Each variant invalidates only the surfaces whose visible state
        // actually changed, avoiding idle multi-monitor + desktop redraws on
        // no-op 3s/6s background results (AntiCheat, Engine, Mixer, etc.).
        while let Ok(work) = self.work_rx.try_recv() {
            match work {
                Work::DesktopSwitch(started, result) => self.switch_returned(started, result),
                Work::NotificationFallback(click, id) => {
                    if self.notification_click == click && self.config.notifications.enabled {
                        self.open_sender(id);
                    }
                }
                Work::Theme(generation, source) => {
                    if !wallpaper_result_is_current(self.wallpaper_generation, generation) {
                        continue;
                    }
                    self.wallpaper_source = Some(source);
                    self.recompute_theme();
                    self.mark_all_dirty();
                }
                Work::Apps(apps, pins, used) => {
                    self.state.apps = Arc::new(apps);
                    self.launcher.windows_usage = used;
                    self.set_pins(pins);
                    self.keep_shortcuts();
                    self.mark_all_dirty();
                }
                Work::Pins(pins) => {
                    self.set_pins(pins);
                    self.keep_shortcuts();
                    self.mark_screens_dirty();
                }
                Work::Kept(kept) => {
                    self.use_kept(&kept);
                    self.mark_all_dirty();
                }
                Work::Wallpaper(generation, image) => {
                    if !wallpaper_result_is_current(self.wallpaper_generation, generation) {
                        continue;
                    }
                    let next = self.state.wallpaper.as_ref().map_or(0, |(n, _)| n + 1);
                    self.drop_old_wallpaper();
                    // The new one fades in over the old one.
                    let fades = self.config.appearance.anim() > 0.0 && !self.state.live;
                    self.state.wallpaper_before =
                        self.state.wallpaper.take().map(|(n, old)| (n, old, now));
                    if !fades {
                        self.drop_old_wallpaper();
                    }
                    self.state.wallpaper = Some((next, Arc::new(image)));
                    self.rest_soon();
                    // The animated one it replaces can go now.
                    self.wall_reading = None;
                    self.sync_live();
                    self.mark_desks_dirty();
                    if self.config.theme.liquid_glass {
                        self.mark_all_dirty();
                    }
                }
                Work::Subject(found) => {
                    self.subject_found(*found);
                    self.mark_desks_dirty();
                }
                Work::DeskItems(items, layout) => self.desk_items_arrived(items, &layout),
                Work::Notifications(generation, history) => {
                    self.notifications_arrived(generation, history)
                }
                Work::ShelfKept(files) => {
                    self.keep_on_shelf(crate::draft::Taken {
                        files,
                        picture: None,
                    });
                    self.mark_all_dirty();
                }
                Work::MascotLeft => {
                    self.tell(
                        crate::modules::notice::Kind::Info,
                        strings::word("mascot_left"),
                        strings::word("mascot_left_body"),
                    );
                    self.mark_screens_dirty();
                }
                Work::ShelfThumb(path, image) => {
                    if let Some(image) = image
                        && self.state.shelf.items.contains(&path)
                    {
                        self.state.shelf.thumbs.insert(path, Arc::new(image));
                        self.mark_all_dirty();
                    }
                }
                Work::WallThumb(path, image) => {
                    if let Some(gallery) = &mut self.launcher.gallery {
                        gallery.arrived(&path, image);
                    }
                    for screen in &mut self.screens {
                        screen.dirty |= screen.launcher.wanted;
                    }
                }
                Work::WallpaperSet(path, ok) => {
                    self.wallpaper_set(&path, ok);
                    self.mark_all_dirty();
                }
                Work::Claude(usage, quota) => {
                    let quota = match quota {
                        Ok(quota) => {
                            self.claude_quota_error_logged = None;
                            quota
                        }
                        Err(error) => {
                            let error = error.to_string();
                            if self.claude_quota_error_logged.as_deref() != Some(error.as_str()) {
                                norbanner_shell::log::line(&format!("claude quota: {error}"));
                                self.claude_quota_error_logged = Some(error);
                            }
                            self.state.claude_quota.clone()
                        }
                    };
                    if self.state.claude.as_ref() != Some(&usage)
                        || self.state.claude_quota != quota
                    {
                        self.state.claude = Some(usage);
                        self.state.claude_quota = quota;
                        if self.bar_shows_claude() {
                            self.mark_all_dirty();
                        } else {
                            self.mark_desks_dirty();
                        }
                    }
                }
                Work::Pinned(pin, home) => {
                    if !self.pins.iter().any(|p| p.id.eq_ignore_ascii_case(&pin.id)) {
                        let mut pins = self.pins.clone();
                        if let Some(home) = home {
                            self.config.bar.pin_desktops.insert(pin.id.clone(), home);
                        }
                        pins.push(pin);
                        self.store_pins(&pins);
                        self.set_pins(pins);
                        self.keep_shortcuts();
                        self.mark_screens_dirty();
                    }
                }
                Work::Avatar(image) => {
                    self.state.avatar = Some(Arc::new(image));
                    self.mark_screens_dirty();
                }
                Work::Logo(generation, logo) => {
                    if !wallpaper_result_is_current(self.logo_generation, generation) {
                        continue;
                    }
                    let next = self.state.logo.as_ref().map_or(0, |(n, _)| n + 1);
                    if let Some((old, before)) = &self.state.logo {
                        for i in 0..before.frames.len() {
                            paint::forget_image(crate::state::image_key(
                                &norbanner_core::anim::logo_key(*old, i),
                            ));
                        }
                    }
                    self.state.logo = Some((next, Arc::new(logo)));
                    self.mark_screens_dirty();
                }
                #[cfg(not(feature = "game-safe"))]
                Work::Corners(read) => {
                    self.corners_pending = false;
                    for (monitor, colours) in read {
                        for screen in &mut self.screens {
                            let far = screen
                                .corners
                                .iter()
                                .flatten()
                                .zip(colours.iter().flatten())
                                .any(|(old, new)| (old - new).abs() > 0.025);
                            if screen.monitor == monitor && far {
                                screen.corners = colours;
                                screen.dirty = true;
                            }
                        }
                    }
                }
                Work::Backdrop(generation, image) => {
                    if !wallpaper_result_is_current(self.wallpaper_generation, generation) {
                        continue;
                    }
                    let next = self.state.backdrop.as_ref().map_or(0, |(n, _)| n + 1);
                    if let Some((old, _)) = &self.state.backdrop {
                        paint::forget_image(crate::state::image_key(&format!("desk-glass:{old}")));
                    }
                    self.state.backdrop = Some((next, Arc::new(image)));
                    self.mark_all_dirty();
                }
                Work::ScreenWall(number, path, sharp, glass) => {
                    self.screen_wall_read(number, &path, sharp, glass);
                    self.mark_desks_dirty();
                }
                Work::Previews(pictures) => {
                    for (hwnd, picture) in pictures {
                        let Some(picture) = picture else { continue };
                        for screen in &mut self.screens {
                            if screen.windows.wanted
                                && screen
                                    .window_app
                                    .as_ref()
                                    .is_some_and(|(_, app)| app.windows.contains(&hwnd))
                            {
                                screen.dirty = true;
                            }
                        }
                        self.preview_counter += 1;
                        let key = crate::state::image_key(&format!(
                            "preview:{hwnd}:{}",
                            self.preview_counter
                        ));
                        if let Some((old, _)) =
                            self.state.previews.insert(hwnd, (key, Arc::new(picture)))
                        {
                            paint::forget_image(old);
                        }
                    }
                }
                Work::Projection(report, done) => {
                    self.projection_pending = false;
                    if self.state.projection != report {
                        self.state.projection = report;
                        self.mark_all_dirty();
                    }
                    if !done {
                        self.tell(
                            crate::modules::notice::Kind::Failed,
                            strings::word("project_failed"),
                            "",
                        );
                    }
                }
                Work::Wifi(mut report) => {
                    let view = &mut self.state.wifi;
                    view.scanning = false;
                    // Rows keep their places between scans (signals wander):
                    // the connected one first, then as they were, new ones
                    // after.
                    if let Some(old) = &view.report {
                        let rank = |ssid: &str| {
                            old.networks
                                .iter()
                                .position(|n| n.ssid == ssid)
                                .unwrap_or(usize::MAX)
                        };
                        report
                            .networks
                            .sort_by_key(|n| (!n.connected, rank(&n.ssid)));
                    }
                    // The open row stays open while its network is listed.
                    if let Some(selected) = &view.selected
                        && view.joining.is_none()
                        && !report.networks.iter().any(|n| &n.ssid == selected)
                    {
                        view.selected = None;
                    }
                    view.report = Some(report);
                    self.mark_all_dirty();
                }
                Work::Bluetooth(mut report, searched) => {
                    let view = &mut self.state.bt_panel;
                    if searched {
                        view.searching = false;
                    } else if let Some(old) = &view.report {
                        // A quick look keeps what the last search found.
                        let known: Vec<String> =
                            report.devices.iter().map(|d| d.id.clone()).collect();
                        report.devices.extend(
                            old.devices
                                .iter()
                                .filter(|d| !d.paired && !known.contains(&d.id))
                                .cloned(),
                        );
                    }
                    if let Some(selected) = &view.selected
                        && view.busy.is_none()
                        && !report.devices.iter().any(|d| &d.id == selected)
                    {
                        view.selected = None;
                    }
                    view.report = Some(report);
                    self.mark_all_dirty();
                }
                Work::BluetoothDone(id, ok, problem) => {
                    let view = &mut self.state.bt_panel;
                    view.busy = None;
                    view.problem = (!ok).then_some((id, problem));
                    self.mark_all_dirty();
                }
                Work::WifiJoined(ssid, outcome) => {
                    use norbanner_shell::wifi::Outcome;
                    let view = &mut self.state.wifi;
                    view.joining = None;
                    match outcome {
                        Outcome::Connected => {
                            if view.selected.as_deref() == Some(ssid.as_str()) {
                                view.selected = None;
                            }
                            view.problem = None;
                        }
                        Outcome::NeedsPassword => {
                            view.selected = Some(ssid);
                            view.asks_password = true;
                            view.problem = None;
                        }
                        other => {
                            view.selected = Some(ssid);
                            if other == Outcome::WrongPassword {
                                view.asks_password = true;
                            }
                            view.problem = Some(other);
                        }
                    }
                    self.mark_all_dirty();
                }
                Work::Mixer(apps) => {
                    self.mixer_pending = false;
                    if self.window_icon_tried.len() > 256 {
                        self.window_icon_tried.clear();
                    }
                    let entries: Vec<crate::state::MixerEntry> = apps
                        .into_iter()
                        .map(|app| {
                            let mut name = app.name;
                            let mut icon = app.icon.map(Arc::new);
                            if icon.is_none() {
                                let resolved = self.resolve_safe_app_id(app.path.clone());
                                if let Some(cached) = self.state.icons.get(&resolved) {
                                    icon = Some(cached);
                                } else if app.pid != 0 && self.window_icon_tried.insert(resolved.clone()) {
                                    // Try non-blocking class-icon lookup at most once per app_id
                                    // and cache it in `state.icons` so subsequent polls cost zero.
                                    let win_icon = self
                                        .state
                                        .desktop_apps
                                        .iter()
                                        .flatten()
                                        .flat_map(|a| a.windows.iter().copied())
                                        .find(|&hwnd| tracker::window_pid(hwnd) == app.pid)
                                        .and_then(norbanner_shell::icons::window_icon);
                                    if let Some(img) = win_icon {
                                        let arc = Arc::new(img);
                                        self.state.icons.insert_icon(&resolved, arc.clone());
                                        icon = Some(arc);
                                    }
                                }
                                if !app.path.contains('\\')
                                    && !app.path.contains('/')
                                    && let Some(known) = self
                                        .state
                                        .apps
                                        .iter()
                                        .find(|a| a.id.eq_ignore_ascii_case(&resolved))
                                {
                                    name = known.name.clone();
                                }
                            }
                            crate::state::MixerEntry {
                                id: crate::state::image_key(&format!(
                                    "mixer:{}",
                                    app.path.to_lowercase()
                                )),
                                key: crate::state::image_key(&format!("mixer-icon:{}", app.path)),
                                path: app.path,
                                name,
                                level: app.level,
                                muted: app.muted,
                                active: app.active,
                                icon,
                            }
                        })
                        .collect();
                    let changed = entries.len() != self.state.mixer.len()
                        || entries.iter().zip(&self.state.mixer).any(|(a, b)| {
                            a.id != b.id
                                || a.name != b.name
                                || (a.level - b.level).abs() > 0.004
                                || a.muted != b.muted
                                || a.active != b.active
                                || a.icon.is_some() != b.icon.is_some()
                        });
                    self.state.mixer = entries;
                    if changed {
                        self.mark_mixer_dirty();
                    }
                }
                Work::AudioDevices(outputs, inputs) => {
                    if outputs != self.state.outputs || inputs != self.state.inputs {
                        self.state.outputs = outputs;
                        self.state.inputs = inputs;
                        self.mark_mixer_dirty();
                    }
                }
                Work::Tray(rev, apps) => {
                    self.tray_pending = false;
                    if rev < self.tray_revision {
                        continue;
                    }
                    self.tray_revision = rev;
                    self.state.tray = apps
                        .into_iter()
                        .map(|app| crate::state::TrayEntry {
                            key: crate::state::image_key(&format!(
                                "tray:{}:{}",
                                app.path,
                                app.icon.as_ref().map_or(0, |i| i.bgra.len())
                            )),
                            path: app.path,
                            icon: app.icon.map(Arc::new),
                        })
                        .collect();
                    self.mark_all_dirty();
                }
                Work::Brightness(monitor, value) => {
                    let before = self.state.brightness.insert(monitor, value);
                    if before != Some(value) {
                        for screen in &mut self.screens {
                            screen.dirty |= screen.osd.wanted || screen.session.wanted;
                        }
                    }
                    // The keys change the built-in panel, which may not be
                    // the screen with the pointer.
                    if before.is_some_and(|before| (before - value).abs() > 0.02)
                        && self
                            .brightness_key
                            .is_some_and(|at| at.elapsed() < Duration::from_secs(2))
                        && !self.screens.iter().any(|s| s.drag.is_some())
                        && let Some(i) = self.screens.iter().position(|s| s.monitor == monitor)
                    {
                        self.show_osd_on(i);
                    }
                }
                Work::Engine(folder) => {
                    if folder.is_some() != self.state.engine {
                        // Nothing is played over it: the user is told.
                        if folder.is_some() && self.state.live {
                            self.tell(
                                crate::modules::notice::Kind::Info,
                                strings::word("wall_engine_took_over"),
                                strings::word("wall_engine_took_over_body"),
                            );
                        } else if folder.is_some() && self.music_wall() {
                            self.tell(
                                crate::modules::notice::Kind::Info,
                                strings::word("wall_engine_took_over"),
                                strings::word("music_wall_waits_body"),
                            );
                        }
                        self.engine_changed(folder);
                        self.sync_live();
                    }
                }
                #[cfg(feature = "game-safe")]
                Work::AntiCheat(active) => {
                    if active != tracker::is_anti_cheat_active() {
                        tracker::set_anti_cheat_active(active);
                        norbanner_shell::log::line(if active {
                            "game-safe: active anti-cheat detected; pausing cross-process queries and raw mouse input"
                        } else {
                            "game-safe: anti-cheat no longer active; resuming normal game-safe operation"
                        });
                    }
                    self.sync_raw_mouse();
                }
                Work::Weather(place, result) => {
                    self.state.weather.loading = false;
                    // Another place was chosen meanwhile.
                    if place != self.config.services.weather_location {
                        self.weather_work();
                        continue;
                    }
                    self.state.weather.fetched = Some(Instant::now());
                    match result {
                        Ok(report) => {
                            self.weather_error_logged = None;
                            WEATHER_NOW.store(crate::weather::bits(&report), Ordering::Relaxed);
                            self.state.weather.report = Some(report);
                            self.state.weather.error = None;
                        }
                        Err(error) => {
                            if self.weather_error_logged.as_deref() != Some(error.as_str()) {
                                norbanner_shell::log::line(&format!(
                                    "weather lookup failed: {error}"
                                ));
                                self.weather_error_logged = Some(error.clone());
                            }
                            self.state.weather.error = Some(error);
                        }
                    }
                    self.mark_all_dirty();
                }
            }
        }
    }

    /// Whether the bar shows the music item: only along the top or the
    /// bottom, as a side bar has no room for it.
    fn bar_music(&self) -> bool {
        self.config.bar.shows_music()
    }

    /// Whether the neon light is on and has an edge to be on: without a
    /// frame only the panels that are out have one.
    fn neon_shows(&self) -> bool {
        self.config.appearance.neon()
            && (!self.config.bar.frameless()
                || self.screens.iter().any(|s| !s.scene.blobs.is_empty()))
    }

    /// Starts the sound's analysis while a song plays and an audio
    /// visualizer, the neon frame, or a visible Dashboard music panel needs
    /// it; stops it otherwise.
    fn keep_spectrum(&mut self) {
        let playing = self.state.media.as_ref().is_some_and(|t| t.playing);
        let dashboard_music = self.screens.iter().any(|screen| {
            screen.dashboard.wanted
                && matches!(
                    screen.dash_state.page,
                    crate::modules::dashboard::Page::Dashboard
                )
        });
        let shown = self.neon_shows()
            || (self.bar_music() && self.config.appearance.glass())
            || dashboard_music
            || self.screens.iter().any(|s| s.session.wanted)
            // Not under windows that cover the desktop.
            || (self.desks.iter().any(|d| !d.covered || d.raised())
                && (self.music_wall()
                    || self.config.desktop.widgets.iter().any(|w| {
                        w.kind == "visualizer" || (w.kind == "music" && w.style == "spectrum")
                    })));
        let wanted = playing && shown;
        if wanted == self.spectrum.is_some() {
            return;
        }
        self.spectrum = wanted.then(norbanner_shell::spectrum::Spectrum::start);
        if !wanted {
            self.state.spectrum = norbanner_shell::spectrum::Frame::default();
            for screen in &mut self.screens {
                screen.dirty = true;
            }
            self.mark_desks_dirty();
        }
    }

    /// Something large is gone: its memory goes back after the usual wait.
    fn rest_soon(&mut self) {
        self.rest_at = Some(Instant::now() + REST_AFTER);
    }

    /// A while after the last panel closed, the memory they took goes back
    /// to Windows: the pictures Direct2D and the graphics driver keep in
    /// case they are drawn again, and the holes in the heap.
    fn rest(&mut self) {
        let now = Instant::now();
        let open = self.state.overlay.is_some()
            || self.state.confirm_power.is_some()
            || self
                .screens
                .iter()
                .any(|s| s.panel_wanted() || s.animating(now));
        if open {
            self.rest_soon();
        } else if self.rest_at.is_some_and(|at| now >= at) {
            self.rest_at = Some(now + REST_EVERY);
            // A video needs what it has.
            let still = self.live.as_ref().is_none_or(Live::idle);
            if still {
                self.gpu.rest();
            }
            norbanner_shell::power::release_heap();
            if still {
                norbanner_shell::power::trim_memory_over(REST_RAM);
            }
        }
    }

    /// Once a second: the clock, battery, resources and the config file.
    fn second(&mut self) {
        // Keep secondary bars in sync if a game swallowed the key-up event.
        self.refresh_lock_keys();
        self.timer_tick(Instant::now());
        // Media progress changes at one-second precision in the dashboard.
        // Invalidate only that page on its visible tick; the renderer does
        // not need an animation frame for every playing track.
        let now = Instant::now();
        let media_visible = self
            .screens
            .iter()
            .any(|screen| screen.dashboard.wanted && screen.dash_state.page.shows_media());
        let media_advancing = media_visible
            && self
                .state
                .media
                .as_ref()
                .and_then(|track| track.timeline)
                .is_some_and(|timeline| timeline.advancing(now));
        if media_advancing {
            for screen in &mut self.screens {
                if screen.dashboard.wanted && screen.dash_state.page.shows_media() {
                    screen.dirty = true;
                }
            }
        }
        // The gallery's pictures go once the launcher has closed.
        if self.launcher.gallery.is_some()
            && !self
                .screens
                .iter()
                .any(|s| s.launcher.wanted || s.launcher.progress(now) > 0.0)
        {
            self.launcher.clear();
            self.launcher.refresh(&self.state.apps, &self.config);
        }
        self.rest();
        self.keep_spectrum();
        // The volume mixer's list, kept fresh (it paces itself).
        self.mixer_tick();
        // The open Wi-Fi panel looks again now and then.
        let wifi_open = self.screens.iter().any(|s| s.wifi.wanted);
        if wifi_open {
            self.refresh_wifi_if_stale(Duration::from_secs(15));
        }
        // The open Bluetooth panel looks at the paired devices now and then.
        let bluetooth_open = self.screens.iter().any(|s| s.bluetooth.wanted);
        if bluetooth_open {
            self.refresh_paired_devices();
        }
        // The weather summary in the open dashboard, and the bar's weather
        // item, look the weather up on their own (the location lookup and
        // Open-Meteo see this machine's address).
        let dashboard_shown = self.screens.iter().any(|s| s.dashboard.wanted);
        if (dashboard_shown || self.bar_shows_weather()) && self.weather_stale() {
            self.weather_work();
        }
        let clock = Clock::now();
        // Some changes (a slideshow, Spotlight) may not announce themselves.
        // Skip when Wallpaper Engine's folder watch is already active.
        if clock.second.is_multiple_of(10) && (!self.state.engine || self.engine_watch.is_none()) {
            self.wallpaper_changed(false);
        }
        if self.bar_shows_claude()
            && (self.state.claude.is_none() || clock.second.is_multiple_of(30))
        {
            self.request_claude();
        }
        let show_seconds = self.config.bar.clock.show_seconds;
        let minute_changed =
            clock.minute != self.state.clock.minute || clock.day != self.state.clock.day;
        if minute_changed {
            self.mark_all_dirty();
        } else if show_seconds {
            self.request_bar_frame();
        }
        self.state.clock = clock;
        self.desk_second(minute_changed);
        let battery = system::battery();
        if battery != self.state.battery {
            let before = self.state.battery;
            self.state.battery = battery;
            if let (Some(before), Some(after)) = (before, battery) {
                let percent = format!("{} %", after.percent);
                if before.charging != after.charging {
                    self.state.plug = Some((after.charging, Instant::now()));
                    let word = if after.charging {
                        "battery_charging"
                    } else {
                        "plug_unplugged"
                    };
                    self.remember(crate::inbox::Kind::Charger, strings::word(word), &percent);
                }
                if !after.charging && crate::inbox::went_low(before.percent, after.percent) {
                    self.tell_as(
                        crate::modules::notice::Kind::LowBattery,
                        crate::inbox::Kind::LowBattery,
                        &format!("{} · {percent}", strings::word("battery_low")),
                        strings::word("battery_low_body"),
                    );
                }
            }
            self.mark_all_dirty();
        }
        let resources_visible = self.screens.iter().any(|screen| {
            screen.dashboard.wanted
                && matches!(
                    screen.dash_state.page,
                    crate::modules::dashboard::Page::Dashboard
                )
        });
        if resources_visible
            && (!self.state.usage.cpu_available || clock.second.is_multiple_of(2))
        {
            let prev = self.state.usage;
            let usage = self.sampler.sample();
            let pct = |v: f32| (v.clamp(0.0, 1.0) * 100.0).round() as u32;
            let gb_bucket = |bytes: u64| {
                let gb = bytes as f64 / 1_073_741_824.0;
                if gb >= 100.0 {
                    (gb.round() as u64) * 10
                } else {
                    (gb * 10.0).round() as u64
                }
            };
            let display_changed = prev.cpu_available != usage.cpu_available
                || (usage.cpu_available && pct(prev.cpu) != pct(usage.cpu))
                || (prev.memory_total > 0) != (usage.memory_total > 0)
                || pct(prev.memory()) != pct(usage.memory())
                || gb_bucket(prev.memory_used) != gb_bucket(usage.memory_used)
                || (prev.disk_total > 0) != (usage.disk_total > 0)
                || pct(prev.disk()) != pct(usage.disk())
                || gb_bucket(prev.disk_used) != gb_bucket(usage.disk_used);
            self.state.usage = usage;
            if display_changed {
                for screen in &mut self.screens {
                    if screen.dashboard.wanted
                        && matches!(
                            screen.dash_state.page,
                            crate::modules::dashboard::Page::Dashboard
                        )
                    {
                        screen.dirty = true;
                    }
                }
            }
        }
        // A window taken to another monitor by its program or by a key.
        if !self.defer_window_scan()
            && self.state.bars_differ(&self.config)
            && self.window_monitors() != self.state.window_monitors
        {
            self.refresh_desktop_apps();
        }
        // A release of the Windows key the hook missed (the lock screen).
        // Preserve numbers while custom Super hold or leader window is active.
        #[cfg(feature = "game-safe")]
        let custom_super_active = self.super_holding || self.super_leader_until.is_some();
        #[cfg(not(feature = "game-safe"))]
        let custom_super_active = hotkeys::custom_super_held() || self.super_leader_until.is_some();
        if self.state.app_numbers && !hotkeys::win_held() && !custom_super_active {
            self.show_app_numbers(false);
        }
        self.refresh_keyboard();
        // Hand edits to shell.json apply live (Settings notifies via WM_CONFIG).
        if clock.second.is_multiple_of(5) {
            let stamp = std::fs::metadata(&self.config_path)
                .and_then(|m| m.modified())
                .ok();
            if stamp != self.config_stamp {
                self.config_stamp = stamp;
                self.reload_config();
            }
        }
        if clock.second.is_multiple_of(10) && self.config.general.replace_taskbar {
            taskbar::request_repair();
        }
        // Windows restarted Start, or had not made it yet.
        if clock.second.is_multiple_of(5) && hotkeys::start_off() && start_menu::needs_hiding() {
            start_menu::hide();
        }
        if let Some(host) = &self.tray_host {
            host.keep_first();
        }
        self.keep_tray(clock.second.is_multiple_of(5));
        if clock.second == 0 {
            self.remind_update();
            self.maybe_check_for_update();
        }
        if self
            .update_done
            .is_some_and(|since| since.elapsed() >= UPDATE_DONE_SHOWN)
        {
            self.perform(Action::DismissUpdate);
        }
        if clock.second.is_multiple_of(10) {
            self.repair_screens();
            // In case Windows changed their order without a word.
            self.keep_desks_low();
        }
        // Cheap (one monitor query each): a dropped reservation is put
        // back promptly, before maximized windows stay under the bar.
        if clock.second.is_multiple_of(5) {
            self.repair_reservation();
        }
        // Full-screen state also changes without a foreground change
        // (a video going full screen). Poll every 1 s while fullscreen is
        // active and every 2 s as an idle safety net.
        let any_fullscreen = self.screens.iter().any(|s| s.is_fullscreen);
        if any_fullscreen || clock.second.is_multiple_of(2) {
            let now = Instant::now();
            let foreground = tracker::foreground_window();
            if self.desktop_switch.is_none() && !self.state.transient_foreground(foreground, now) {
                self.refresh_fullscreen(foreground, now);
            }
        }
    }

    fn poll_pointer(&mut self) {
        let mut point = POINT::default();
        // SAFETY: Out-pointer is a valid local.
        if unsafe { GetCursorPos(&mut point) }.is_err() {
            return;
        }
        let mut drag_released = false;
        for screen in &mut self.screens {
            // A slider let go where its release never reached us (the
            // capture taken by another window) is not held any more: it
            // would keep the control centre open.
            if screen.drag.is_some() && !mouse_button_held() {
                screen.drag = None;
                drag_released = true;
            }
        }
        let moved = self.last_poll_point != Some((point.x, point.y));
        if !moved && !drag_released {
            if self.screens.iter().any(Screen::has_pending_hover) {
                self.hover(Instant::now());
            }
            return;
        }
        self.last_poll_point = Some((point.x, point.y));
        for i in 0..self.screens.len() {
            let s = &self.screens[i];
            let inside = point.x >= s.rect.left
                && point.x < s.rect.right
                && point.y >= s.rect.top
                && point.y < s.rect.bottom;
            let logical = inside.then(|| s.to_logical(point.x - s.rect.left, point.y - s.rect.top));
            self.update_screen_pointer(i, logical);
        }
        self.hover(Instant::now());
    }

    fn update_screen_pointer(&mut self, index: usize, pointer: Option<(f32, f32)>) {
        let screen = &mut self.screens[index];
        if let Some(drag) = &mut screen.dash_state.workspace_drag
            && pointer != screen.pointer
        {
            if let Some(at) = pointer {
                drag.update(at);
            }
            if drag.moving {
                screen.pressed = None;
                screen.dirty = true;
            }
        }
        let previous_hit = screen
            .pointer
            .and_then(|(x, y)| screen.hit_at(x, y, |_| true).map(|h| h.rect));
        let hit = pointer.and_then(|(x, y)| screen.hit_at(x, y, |_| true).map(|h| h.rect));
        if previous_hit != hit {
            Self::touch_hit(screen, false);
        }
        screen.pointer = pointer;
        screen.update_transparency(pointer);
    }

    fn pointer_moved(&mut self, index: usize, pointer: Option<(f32, f32)>) {
        self.update_screen_pointer(index, pointer);
        self.hover(Instant::now());
    }

    /// Opens and closes the drawers that follow the pointer.
    fn hover(&mut self, now: Instant) {
        // The power confirmation covers the shell: nothing opens behind it.
        if self.state.confirm_power.is_some() {
            return;
        }
        let config = &self.config;
        let scale = config.appearance.anim();
        let rounding = config.border.rounding;
        let mut wanted_previews: Option<Vec<isize>> = None;
        let mut wanted_tray = false;
        let mut wanted_session = false;
        let mut refresh_audio = false;
        let mut refresh_wifi = false;
        let mut refresh_bluetooth = false;
        let delay = config.bar.hover_duration();
        let mut next_dwell = None;
        let mut wanted_keyboard = false;
        let mut dashboard_closed = false;
        let mut wanted_bar_left = false;
        // While something is carried over the bar only the folders open, to
        // take it.
        let carrying = self.desk_icon_drag.as_ref().is_some_and(|d| d.moved);
        for screen in &mut self.screens {
            let full_bar = bar::width_for(config, screen.scale);
            let pointer = screen.pointer;
            let bar_edge = if config.bar.gnome() {
                Edge::Top
            } else {
                Edge::from(config.bar.side)
            };
            let dock_edge = if config.bar.gnome() {
                Edge::Bottom
            } else {
                bar_edge
            };
            let p = screen.placements;
            // The buttons of a bar that is away are not there to rest on.
            let on_bar = pointer.filter(|_| config.bar.persistent || screen.bar_hovered);
            let on_dock = if config.bar.gnome() {
                pointer.filter(|_| !config.bar.gnome_dock_auto_hide || screen.dock_hovered)
            } else {
                on_bar
            };
            if screen.is_fullscreen && !screen.has_overlay_panel() {
                screen.dashboard_dwell = None;
                screen.osd_dwell = None;
                screen.status_dwell = None;
                screen.tray_dwell = None;
                screen.session_dwell = None;
                screen.folder_dwell = None;
                screen.preview_dwell = None;
                // Only the sliders come out, for a moment, when the volume or
                // the brightness changes: the pointer is the app's.
                let timed = screen.osd_state.until.is_some_and(|until| now < until);
                if screen.osd.wanted && !timed {
                    screen.osd.set(false, scale, now);
                    screen.dirty = true;
                }
                continue;
            }
            // Dashboard: the edge it opens from, the hover notch, and the drawer itself.
            if config.dashboard.enabled && config.dashboard.show_on_hover {
                let (w, h) = p.size;
                let edge = if config.bar.gnome() {
                    Edge::Top
                } else {
                    Edge::from(config.dashboard.side)
                };
                let open = p.dashboard_open;
                let open_len = match edge {
                    Edge::Top | Edge::Bottom => open.h,
                    Edge::Left | Edge::Right => open.w,
                };
                let clip_len = match edge {
                    Edge::Top | Edge::Bottom => p.dashboard.clip.h,
                    Edge::Left | Edge::Right => p.dashboard.clip.w,
                };
                let shown = if screen.dashboard.wanted {
                    clip_len.max(open_len * 0.5)
                } else {
                    0.0
                };
                // Not over an open launcher: the two would collide. Only the
                // top edge knows whether another monitor shares it.
                let shared = matches!(edge, Edge::Top) && screen.top_shared;
                // Nor over the second bar, or its button.
                let strip = screen.folder.wanted && screen.strip_over(open)
                    || pointer.is_some_and(|(x, y)| {
                        let mut tiles = screen.bar_state.folder_tiles.iter();
                        tiles.any(|(r, k)| *k == bar::MORE && r.contains(x, y))
                    });
                let reachable = (screen.dashboard.wanted || !shared)
                    && !screen.launcher.wanted
                    && !screen.notifications.wanted
                    && (screen.dashboard.wanted || !strip);
                let over_notch = p
                    .dashboard_notch
                    .is_some_and(|n| pointer.is_some_and(|(x, y)| n.hit.contains(x, y)));
                // The strip hugs the drawer's own edge of the hole, so it
                // stays outside the bar when they share a side.
                let inside = reachable
                    && (over_notch
                        || pointer.is_some_and(|(x, y)| match edge {
                            Edge::Top => {
                                x >= open.x - rounding
                                    && x <= open.right() + rounding
                                    && y < open.y.max(3.0) + shown
                            }
                            Edge::Bottom => {
                                x >= open.x - rounding
                                    && x <= open.right() + rounding
                                    && y > open.bottom().min(h - 3.0) - shown
                            }
                            Edge::Left => {
                                y >= open.y - rounding
                                    && y <= open.bottom() + rounding
                                    && x < open.x.max(3.0) + shown
                            }
                            Edge::Right => {
                                y >= open.y - rounding
                                    && y <= open.bottom() + rounding
                                    && x > open.right().min(w - 3.0) - shown
                            }
                        }));
                let inside = hover_open(
                    inside,
                    screen.dashboard.wanted,
                    &mut screen.dashboard_dwell,
                    now,
                    delay,
                    &mut next_dwell,
                );
                // When dashboard surfaces over a fullscreen game alongside the
                // bar, moving onto the bar (or across the gap toward it) keeps
                // both open instead of vanishing mid-travel. Never let the
                // leave grace unpin a hotkey-opened dashboard before the
                // pointer has actually reached the dashboard or bar.
                let over_surfaced_bar = screen.is_fullscreen
                    && screen.dashboard.wanted
                    && (screen.bar_menu_open()
                        || pointer.is_some_and(|(x, y)| {
                            let (bw, (sw, sh)) = (p.bar_width, p.size);
                            let in_bar = bw > 1.0
                                && match bar_edge {
                                    Edge::Left => x <= bw + 8.0,
                                    Edge::Right => x >= sw - bw - 8.0,
                                    Edge::Top => y <= bw + 8.0,
                                    Edge::Bottom => y >= sh - bw - 8.0,
                                };
                            let in_dock = p.dock_rect.is_some_and(|r| r.contains(x, y));
                            in_bar || in_dock
                        }));
                let real_inside = inside || over_surfaced_bar;
                if screen.dashboard_pinned {
                    screen.dashboard_leave_at = None;
                    if real_inside {
                        screen.dashboard_pinned = false;
                    }
                } else {
                    let mut keep_open = real_inside;
                    if screen.is_fullscreen && screen.dashboard.wanted {
                        if real_inside {
                            screen.dashboard_leave_at = None;
                        } else {
                            let left_at = *screen.dashboard_leave_at.get_or_insert(now);
                            let grace = Duration::from_millis(450);
                            let elapsed = now.duration_since(left_at);
                            if elapsed < grace {
                                keep_open = true;
                                let rem = grace - elapsed;
                                if next_dwell.is_none_or(|d| rem < d) {
                                    next_dwell = Some(rem);
                                }
                            }
                        }
                    } else {
                        screen.dashboard_leave_at = None;
                    }
                    if keep_open != screen.dashboard.wanted
                        && screen.dash_state.workspace_drag.is_none()
                    {
                        screen.dashboard.set(keep_open, scale, now);
                        if keep_open {
                            if screen.dash_state.page
                                == crate::modules::dashboard::Page::Notifications
                            {
                                self.state.view_notifications();
                            }
                        } else {
                            dashboard_closed = true;
                            screen.dash_state.select(
                                crate::modules::dashboard::Page::Dashboard,
                                scale,
                                now,
                            );
                        }
                        screen.dirty = true;
                    }
                }
            } else {
                screen.dashboard_dwell = None;
            }
            // OSD: its screen edge, hover notch, drawer or recent volume change.
            if config.osd.enabled {
                let (w, _) = p.size;
                let open = p.osd_open;
                let shown = if screen.osd.wanted { open.w } else { 0.0 };
                let on_left = crate::screen::indicator_edge(config.bar.side) == Edge::Left;
                let shared = if on_left {
                    screen.left_shared
                } else {
                    screen.right_shared
                };
                let depth = p.border.max(3.0) + shown;
                let mix = p.mixer_open;
                let mixing = screen.mixer.wanted && !screen.mixer_from_bar;
                let mut hovered = p
                    .osd_notch
                    .is_some_and(|n| pointer.is_some_and(|(x, y)| n.hit.contains(x, y)));
                hovered |= pointer.is_some_and(|(x, y)| {
                    let at_edge = if on_left { x < depth } else { x > w - depth };
                    let at_mixer = if on_left {
                        x <= mix.right() + 8.0
                    } else {
                        x >= mix.x - 8.0
                    };
                    (at_edge && y >= open.y && y <= open.bottom())
                        || (mixing && at_mixer && y >= mix.y - 8.0 && y <= mix.bottom() + 8.0)
                });
                // Only resting at the edge counts, not crossing it to another
                // monitor or reaching for a window's scroll bar; and never
                // with a button held, dragging that scroll bar.
                if hovered && !screen.osd.wanted && mouse_button_held() {
                    hovered = false;
                }
                let edge_delay = if shared { delay.max(EDGE_DWELL) } else { delay };
                hovered = hover_open(
                    hovered,
                    screen.osd.wanted,
                    &mut screen.osd_dwell,
                    now,
                    edge_delay,
                    &mut next_dwell,
                );
                let timed = screen.osd_state.until.is_some_and(|until| now < until);
                let dragging = screen.drag.is_some() && !screen.mixer_from_bar && screen.osd.wanted;
                let want = hovered || timed || dragging;
                if want != screen.osd.wanted {
                    screen.osd.set(want, scale, now);
                    screen.dirty = true;
                }
                if !want && mixing {
                    screen.mixer.set(false, scale, now);
                    screen.dirty = true;
                }
            } else {
                screen.osd_dwell = None;
            }
            // Update bubble: out while a newer version waits.
            let want = self.state.update.is_some();
            if want != screen.update.wanted {
                screen.update.set(want, scale, now);
                screen.dirty = true;
            }
            // The bar's own thing under the pointer. An open bubble reaches
            // back over the bar, for the pointer to cross to it; resting on
            // something else there means that thing's bubble instead.
            let spot = pointer.and_then(|(x, y)| {
                let on =
                    |r: Option<norbanner_core::geom::Rect>| r.is_some_and(|r| r.contains(x, y));
                let bar = &screen.bar_state;
                let top_ok = on_bar.is_some();
                let dock_ok = on_dock.is_some();
                if top_ok && on(bar.tray) {
                    Some(BarSpot::Tray)
                } else if top_ok && on(bar.power) {
                    Some(BarSpot::Power)
                } else if let Some(panel) = top_ok.then(|| StatusPanel::at(bar, x, y)).flatten() {
                    Some(BarSpot::Status(panel))
                } else if top_ok && on(bar.status_area) {
                    Some(BarSpot::Other)
                } else if dock_ok
                    && bar
                        .app_tiles
                        .iter()
                        .any(|(r, app)| r.contains(x, y) && !app.windows.is_empty())
                {
                    Some(BarSpot::App)
                } else if dock_ok && bar.folder_tiles.iter().any(|(r, _)| r.contains(x, y)) {
                    Some(BarSpot::Folder)
                } else {
                    None
                }
            });
            let free_for = |own: BarSpot| spot.is_none_or(|s| s == own);
            // The control centre that a click keeps open, or with one of its
            // sliders held, stays: nothing opens over it.
            let centre_stays =
                screen.session.wanted && (screen.session_pinned || screen.drag.is_some());
            // The keyboard languages stay while the pointer is over them (or
            // their indicator), and a moment longer.
            if screen.keyboard.wanted && screen.status_preview != Some(StatusPanel::Keyboard) {
                let button = screen.bar_state.keyboard;
                let over = pointer.is_some_and(|(x, y)| {
                    p.keyboard.content.contains(x, y) || button.is_some_and(|r| r.contains(x, y))
                });
                if over {
                    let until = now + KEYBOARD_LEFT;
                    if screen.keyboard_until.is_none_or(|at| at < until) {
                        screen.keyboard_until = Some(until);
                    }
                    wanted_keyboard = true;
                } else if screen.keyboard_until.is_none_or(|at| now >= at) {
                    screen.keyboard.set(false, scale, now);
                    screen.keyboard_until = None;
                    screen.dirty = true;
                }
            }

            // The six status drawers share one hover preview. Pinned panels
            // and the keyboard shortcut's timed popup take priority.
            let previous = screen.status_preview;
            let busy = centre_stays
                || carrying
                || screen.launcher.wanted
                || screen.dashboard.wanted
                || (screen.wifi.wanted && previous != Some(StatusPanel::Wifi))
                || (screen.bluetooth.wanted && previous != Some(StatusPanel::Bluetooth))
                || (screen.battery.wanted && previous != Some(StatusPanel::Battery))
                || (screen.mixer.wanted && previous != Some(StatusPanel::Audio))
                || (screen.keyboard.wanted && previous != Some(StatusPanel::Keyboard))
                || screen.notifications_pinned;
            let over = match spot {
                Some(BarSpot::Status(panel)) => Some(panel),
                _ => None,
            };
            let reached = previous.is_some_and(|panel| {
                free_for(BarSpot::Status(panel))
                    && bubble_reached(
                        pointer,
                        panel.placement(&p).content,
                        panel.button(&screen.bar_state),
                        bar_edge,
                    )
            });
            let next = status_target(
                config.bar.hover_panels && !busy,
                previous,
                over,
                reached,
                &mut screen.status_dismissed,
            );
            let next = hover_target(
                next,
                previous.is_some(),
                &mut screen.status_dwell,
                now,
                delay,
                &mut next_dwell,
            );
            if previous != next {
                if let Some(panel) = previous {
                    if spot.is_some() || busy {
                        panel.drawer(screen).close_now();
                    } else {
                        panel.drawer(screen).set(false, scale, now);
                    }
                }
                screen.status_preview = next;
                screen.dirty = true;
                if let Some(panel) = next {
                    // Switching buttons should not stack two moving panels.
                    screen.session.close_now();
                    screen.tray.close_now();
                    screen.windows.close_now();
                    screen.folder.close_now();
                    panel.drawer(screen).set(true, scale, now);
                    match panel {
                        StatusPanel::Audio => {
                            screen.mixer_from_bar = true;
                            refresh_audio = true;
                        }
                        StatusPanel::Wifi => refresh_wifi = true,
                        StatusPanel::Bluetooth => refresh_bluetooth = true,
                        StatusPanel::Notifications => {
                            screen.notification_offset = 0;
                            self.state.view_notifications();
                        }
                        StatusPanel::Keyboard => screen.keyboard_until = None,
                        StatusPanel::Battery => {}
                    }
                }
            }
            // Background apps bubble: over the tray button or the bubble.
            {
                let button = screen.bar_state.tray;
                let bubble = p.tray.content;
                let over_button =
                    button.is_some_and(|r| on_bar.is_some_and(|(x, y)| r.contains(x, y)));
                let over_bubble = screen.tray.wanted
                    && free_for(BarSpot::Tray)
                    && bubble_reached(pointer, bubble, button, bar_edge);
                // Not over a panel that is open (Wi-Fi, Bluetooth, battery,
                // the launcher): it would cover it, and the pointer moving
                // over the panel would keep it out.
                let panel_open = screen.wifi.wanted
                    || screen.bluetooth.wanted
                    || screen.battery.wanted
                    || screen.notifications.wanted
                    || (screen.mixer.wanted && screen.mixer_from_bar)
                    || screen.keyboard.wanted
                    || screen.launcher.wanted
                    || centre_stays;
                let want = ((config.bar.hover_panels || screen.tray.wanted) && over_button
                    || over_bubble)
                    && !panel_open
                    && !carrying;
                let want = hover_open(
                    want,
                    screen.tray.wanted,
                    &mut screen.tray_dwell,
                    now,
                    delay,
                    &mut next_dwell,
                );
                if want != screen.tray.wanted {
                    screen.tray.set(want, scale, now);
                    screen.dirty = true;
                    if want {
                        wanted_tray = true;
                    }
                }
            }
            // Session bubble: over the power button or the bubble, unless a
            // click or a shortcut opened it (then it stays).
            if config.session.enabled && !screen.session_pinned {
                let bubble = p.session.content;
                let over_button = screen
                    .bar_state
                    .power
                    .is_some_and(|r| on_bar.is_some_and(|(x, y)| r.contains(x, y)));
                let over_bubble = screen.session.wanted
                    && free_for(BarSpot::Power)
                    && bubble_reached(pointer, bubble, screen.bar_state.power, bar_edge);
                // Not over another open panel (Wi-Fi, Bluetooth, the mixer,
                // the launcher): the two would draw over each other.
                let busy = screen.wifi.wanted
                    || screen.bluetooth.wanted
                    || !config.bar.hover_panels
                    || screen.battery.wanted
                    || screen.notifications.wanted
                    || screen.mixer.wanted
                    || screen.keyboard.wanted
                    || screen.launcher.wanted;
                // Held by one of its sliders, wherever the pointer goes.
                let held = screen.session.wanted && screen.drag.is_some();
                let want = hover_panel(
                    &mut screen.session_dismissed,
                    over_button,
                    over_bubble || held,
                    busy,
                );
                let want = hover_open(
                    want,
                    screen.session.wanted,
                    &mut screen.session_dwell,
                    now,
                    delay,
                    &mut next_dwell,
                );
                if want != screen.session.wanted {
                    wanted_session |= want;
                    screen.session.set(want, scale, now);
                    screen.dirty = true;
                }
            } else {
                screen.session_dwell = None;
            }
            // The panels a click opens beside the bar: nothing covers them.
            let panel_open = screen.wifi.wanted
                || screen.bluetooth.wanted
                || screen.battery.wanted
                || screen.notifications.wanted
                || (screen.mixer.wanted && screen.mixer_from_bar)
                || screen.keyboard.wanted
                || centre_stays;
            // Windows panel: over an app tile (which one it lists follows
            // the pointer), or over the panel itself.
            {
                let mut tile = on_dock.and_then(|(x, y)| {
                    screen
                        .bar_state
                        .app_tiles
                        .iter()
                        // A pinned app with no window has nothing to list.
                        .find(|(rect, app)| rect.contains(x, y) && !app.windows.is_empty())
                        .cloned()
                });
                // Only resting on an app opens the card, not crossing the bar.
                // With the card already out, moving to another app is at once.
                if let Some((_, app)) = &tile
                    && !screen.windows.wanted
                {
                    let since = match &screen.preview_dwell {
                        Some((on, since)) if *on == app.app_id => *since,
                        _ => {
                            screen.preview_dwell = Some((app.app_id.clone(), now));
                            now
                        }
                    };
                    if !hover_ready(delay, now.duration_since(since), &mut next_dwell) {
                        tile = None;
                    }
                } else {
                    screen.preview_dwell = None;
                }
                let panel = p.windows.content;
                let over_panel = screen.windows.wanted
                    && free_for(BarSpot::App)
                    && bubble_reached(
                        pointer,
                        panel,
                        screen.window_app.as_ref().map(|(r, _)| *r),
                        dock_edge,
                    );
                if let Some((rect, app)) = &tile {
                    let changed = screen
                        .window_app
                        .as_ref()
                        .is_none_or(|(anchor, shown)| anchor != rect || shown != app);
                    if changed {
                        screen.destination_scroll = Default::default();
                        screen.window_app = Some((*rect, app.clone()));
                        screen.dirty = true;
                        wanted_previews = Some(app.windows.clone());
                    }
                }
                // The launcher may reach over where it comes out.
                let want = (tile.is_some() || over_panel)
                    && !panel_open
                    && !carrying
                    && !screen.launcher.wanted;
                if want != screen.windows.wanted {
                    if want {
                        screen.destination_scroll = Default::default();
                    }
                    screen.windows.set(want, scale, now);
                    screen.dirty = true;
                    // Fresh pictures each time the panel opens.
                    if want && wanted_previews.is_none() {
                        wanted_previews = screen
                            .window_app
                            .as_ref()
                            .map(|(_, app)| app.windows.clone());
                    }
                }
            }
            // App folder bubble: over a folder's tile (which one follows the
            // pointer), or over the bubble itself.
            {
                let tile = on_dock.and_then(|(x, y)| {
                    screen
                        .bar_state
                        .folder_tiles
                        .iter()
                        .find(|(r, _)| r.contains(x, y))
                        .copied()
                });
                let anchor = screen.bar_state.folder_open.and_then(|k| {
                    screen
                        .bar_state
                        .folder_tiles
                        .iter()
                        .find(|(_, n)| *n == k)
                        .map(|(r, _)| *r)
                });
                // The last hidden app closed, or there is room again.
                let gone = screen.bar_state.folder_open == Some(crate::modules::bar::MORE)
                    && screen.bar_state.hidden.is_empty();
                // The second bar may stand a little off its button: what is
                // between them is part of it.
                let mut reach = p.folder.content;
                if let (Some(_), Some(r)) = (p.strip_open, anchor) {
                    if matches!(dock_edge, Edge::Left | Edge::Right) {
                        let end = reach.bottom().max(r.bottom());
                        reach.y = reach.y.min(r.y);
                        reach.h = end - reach.y;
                    } else {
                        let end = reach.right().max(r.right());
                        reach.x = reach.x.min(r.x);
                        reach.w = end - reach.x;
                    }
                }
                let over_bubble = !gone
                    && screen.folder.wanted
                    && free_for(BarSpot::Folder)
                    && bubble_reached(pointer, reach, anchor, dock_edge);
                let tile = hover_target(
                    tile.map(|(_, k)| k)
                        .filter(|&k| !panel_open && (!screen.launcher.wanted || k == bar::MORE)),
                    screen.folder.wanted || carrying,
                    &mut screen.folder_dwell,
                    now,
                    delay,
                    &mut next_dwell,
                );
                if let Some(k) = tile
                    && screen.bar_state.folder_open != Some(k)
                {
                    screen.bar_state.folder_open = Some(k);
                    screen.dirty = true;
                }
                // The second bar gives way to any panel it would be over.
                let is_more = tile == Some(bar::MORE)
                    || screen.bar_state.folder_open == Some(bar::MORE);
                let blocked =
                    screen.bar_state.folder_open == Some(bar::MORE) && screen.strip_blocked();
                let want = (tile.is_some() || over_bubble)
                    && !panel_open
                    && (!screen.launcher.wanted || is_more)
                    && !blocked;
                if want != screen.folder.wanted {
                    screen.folder.set(want, scale, now);
                    screen.dirty = true;
                }
            }
            // From one bubble to the next: the old one gives way at once.
            if crate::modules::hand_over(
                &mut [
                    &mut screen.tray,
                    &mut screen.session,
                    &mut screen.windows,
                    &mut screen.folder,
                ],
                panel_open,
                scale,
                now,
            ) {
                screen.dirty = true;
            }
            // A non-persistent bar slides out on hover, only where this
            // screen shows the bar at all.
            let bar_side = if config.bar.gnome() {
                Side::Top
            } else {
                config.bar.side
            };
            let top_full = if config.bar.gnome() {
                bar::gnome_top_bar_height(config, screen.scale)
            } else {
                full_bar
            };
            if screen.show_bar && !config.bar.persistent && config.bar.show_on_hover {
                let reach = if screen.bar_hovered {
                    top_full
                } else {
                    let shared = match bar_side {
                        Side::Left => screen.left_shared,
                        Side::Right => screen.right_shared,
                        Side::Top => screen.top_shared,
                        Side::Bottom => screen.bottom_shared,
                    };
                    hidden_bar_reach(config.frame_depth(), shared)
                };
                let over = pointer.is_some_and(|(x, y)| {
                    let (w, h) = screen.logical_size();
                    match bar_side {
                        Side::Left => x < reach,
                        Side::Right => x > w - reach,
                        Side::Top => y < reach,
                        Side::Bottom => y > h - reach,
                    }
                });
                // It stays with a bubble of its own out, or something held.
                let busy = screen.bar_hovered
                    && (screen.tray.wanted
                        || screen.session.wanted && screen.bar_state.power.is_some()
                        || screen.wifi.wanted
                        || screen.bluetooth.wanted
                        || screen.battery.wanted
                        || screen.notifications.wanted
                        || screen.keyboard.wanted
                        || (!config.bar.gnome() && (screen.windows.wanted || screen.folder.wanted))
                        || screen.drag.is_some()
                        || screen.pressed.is_some());
                let hovered = if over || busy {
                    screen.bar_left = None;
                    true
                } else if screen.bar_hovered {
                    // Slipping off it for a moment does not send it away.
                    let since = *screen.bar_left.get_or_insert_with(|| {
                        wanted_bar_left = true;
                        now
                    });
                    now.duration_since(since) < BAR_LEFT
                } else {
                    false
                };
                if hovered != screen.bar_hovered {
                    screen.bar_hovered = hovered;
                    screen.bar_left = None;
                    screen.dirty = true;
                }
            } else if screen.bar_hovered {
                screen.bar_hovered = false;
                screen.dirty = true;
            }
            // Independent auto-hide for the GNOME bottom dock.
            if screen.show_bar && config.bar.gnome() && config.bar.gnome_dock_auto_hide {
                let over_dock = pointer.is_some_and(|(x, y)| {
                    let (w, h) = screen.logical_size();
                    if screen.dock_hovered
                        && let Some(dock) = screen.placements.dock_rect
                    {
                        dock.inset(-8.0).contains(x, y)
                    } else {
                        let reach = hidden_bar_reach(0.0, screen.bottom_shared).max(6.0);
                        let trigger_w = (w * 0.45).max(220.0);
                        x >= (w - trigger_w) / 2.0
                            && x <= (w + trigger_w) / 2.0
                            && y > h - reach
                    }
                });
                let dock_busy = screen.dock_hovered
                    && (screen.windows.wanted
                        || screen.folder.wanted
                        || screen.bar_drop.is_some()
                        || screen.pressed.is_some());
                let hovered = if over_dock || dock_busy {
                    screen.dock_left = None;
                    true
                } else if screen.dock_hovered {
                    let since = *screen.dock_left.get_or_insert_with(|| {
                        wanted_bar_left = true;
                        now
                    });
                    now.duration_since(since) < BAR_LEFT
                } else {
                    false
                };
                if hovered != screen.dock_hovered {
                    screen.dock_hovered = hovered;
                    screen.dock_left = None;
                    screen.dirty = true;
                }
            } else if screen.dock_hovered {
                screen.dock_hovered = false;
                screen.dirty = true;
            }
        }
        if dashboard_closed
            && self.keyboard.is_none()
            && !self.screens.iter().any(|s| s.dashboard.wanted)
        {
            self.return_focus();
        }
        if wanted_keyboard {
            self.keyboard_timer(KEYBOARD_LEFT);
        }
        if wanted_bar_left {
            // SAFETY: One-shot timer on our window.
            unsafe {
                SetTimer(
                    Some(self.control),
                    TIMER_BAR,
                    BAR_LEFT.as_millis() as u32 + 20,
                    None,
                );
            }
        }
        if let Some(remaining) = next_dwell {
            // SAFETY: One-shot timer on our window.
            unsafe {
                SetTimer(
                    Some(self.control),
                    TIMER_DWELL,
                    remaining.as_millis() as u32 + 1,
                    None,
                );
            }
        }
        if let Some(windows) = wanted_previews {
            self.request_previews(windows);
        }
        if wanted_tray {
            self.request_tray();
        }
        if refresh_audio {
            self.mixer_tick();
        }
        if refresh_bluetooth {
            self.refresh_paired_devices();
        }
        if wanted_session {
            self.session.focused = None;
            self.control_centre_opened();
        } else if refresh_wifi {
            self.refresh_wifi_if_stale(Duration::from_secs(30));
        }
    }

    // ---- frames ----------------------------------------------------------

    /// Draws every screen that changed. Returns whether another frame is
    /// needed right away (something is animating).
    /// The graphics driver restarted (an update, a heavy app, a card that
    /// stopped answering): nothing can be drawn with the old device, so the
    /// guard is asked for a fresh shell.
    fn check_gpu(&mut self) {
        if self.gpu_lost || self.quit || !self.gpu.is_lost() {
            return;
        }
        norbanner_shell::log::line("the graphics card was lost; starting again");
        // Signal restart non-blockingly via `guard.signal_restart()` in main.rs
        // right as the loop exits (avoids blocking the UI thread for 2 s).
        self.gpu_lost = true;
        self.quit = true;
    }

    pub fn present_time(&self) -> Duration {
        self.gpu.present_time.get()
    }

    pub fn render(&mut self) -> bool {
        self.gpu.present_time.set(Duration::ZERO);
        let now = Instant::now();
        self.gpu.new_round();
        let media_dashboard_visible = self
            .screens
            .iter()
            .any(|s| s.dashboard.wanted && s.dash_state.page.shows_media());
        // The lyrics follow the song's position too.
        let lyrics_on = self.config.dashboard.lyrics && self.state.media.is_some();
        let playing = self.state.media.as_ref().is_some_and(|track| track.playing);
        let dashboard = &self.config.dashboard;
        let deadline = pause_deadline(
            &mut self.paused_since,
            lyrics_on && !playing,
            dashboard.lyrics_hide_paused,
            dashboard.lyrics_pause_seconds,
            now,
        );
        let show_island = lyrics_on
            && (!dashboard.lyrics_desktop_only || self.state.active.is_none())
            && deadline.is_none_or(|at| now < at);
        // The desktop's music and lyrics widgets follow the position too.
        let progress = media_dashboard_visible
            || lyrics_on
            || (self.state.media.is_some() && (self.desk_shows_media() || self.lyrics_wanted()));
        if progress != self.media_progress {
            self.media_progress = progress;
            if let Some(media) = &self.media {
                media.show_progress(progress);
            }
        }
        // Keep the island out of the way of the dashboard and fullscreen apps.
        let anim_scale = self.config.appearance.anim();
        for screen in &mut self.screens {
            // The second bar goes before the lyrics where both would be.
            let strip = screen.folder.wanted && screen.strip_over(screen.placements.lyrics_open);
            let want = show_island && !screen.dashboard.wanted && !screen.is_fullscreen && !strip;
            if want != screen.lyrics.wanted {
                screen.lyrics.set(want, anim_scale, now);
                screen.dirty = true;
            }
        }
        self.drip_tick(now);
        self.draw_desks(now);
        self.keep_desk_animating(now);
        let mut animating = false;
        let mut lost = false;
        let numbers: HashMap<isize, u32> = if self.screen_walls.is_empty() {
            HashMap::new()
        } else {
            (0..self.desks.len())
                .map(|i| (self.desks[i].monitor, self.desk_number(i)))
                .collect()
        };
        for screen in &mut self.screens {
            let lyrics_moving = self.state.lyrics.as_ref().is_some_and(|view| {
                (screen.lyrics.wanted && crate::modules::lyrics::moving(view, anim_scale, now))
                    || (screen.dashboard.wanted
                        && screen.dash_state.page == crate::modules::dashboard::Page::Media
                        && crate::modules::dashboard::line_slide(view, anim_scale, now).is_some())
            });
            let moving = screen.animating(now)
                || lyrics_moving
                || crate::notifications::banners::stack_animating(
                    &self.state,
                    screen,
                    now,
                    anim_scale,
                );
            // Noted here too: a bubble may come and go within a second.
            if moving {
                self.rest_at = Some(now + REST_AFTER);
            }
            if !(screen.dirty || screen.tick || moving || screen.lingers(&self.state, now)) {
                continue;
            }
            let tokens = Tokens::for_scale(&self.config, screen.scale);
            let number = numbers.get(&screen.monitor).copied().unwrap_or(0);
            screen_walls::put_on(&mut self.state, &mut self.screen_walls, number);
            let drawn = screen.draw(
                &self.gpu,
                &self.config,
                &tokens,
                &self.theme.palette,
                &self.state,
                &self.launcher,
                &self.session,
                now,
            );
            crate::pace::note_frame();
            screen_walls::take_off(&mut self.state, &mut self.screen_walls);
            if let Err(error) = drawn {
                norbanner_shell::log::line(&format!("could not draw: {error:#}"));
                lost |= self.gpu.is_lost();
            }
            // draw consumes dirty/tick. Request the next frame afterwards so
            // wants_frame keeps running through the final settled position.
            screen.tick |= lyrics_moving;
            animating |= moving || screen.animating(now);
        }
        self.desktop_frame_drawn(now);
        #[cfg(feature = "game-safe")]
        {
            self.bounded_osd
                .flush(&self.gpu, &self.config, &self.theme.palette, &self.state, now);
            self.sync_dwm_previews(now);
        }
        if self.focus_pending && !self.screens.iter().any(|s| s.switching_windows(now)) {
            self.focus_pending = false;
            if !self.defer_window_scan() {
                self.see_maximized(tracker::foreground_window());
                self.keep_desks_low();
                self.look_for_cover();
            }
        }
        self.follow_panels();
        if lost {
            self.check_gpu();
        }
        let timer = if !self.screens.iter().any(|s| s.lyrics.wanted) {
            None
        } else if playing {
            Some(IslandTimer::Wave(crate::pace::frame(
                self.config.appearance.frame_ms(true),
            )))
        } else {
            deadline.map(IslandTimer::Hide)
        };
        // Keep the absolute deadline across progress updates and incidental redraws.
        if timer != self.island_timer {
            self.island_timer = timer;
            // SAFETY: Replaces or stops a timer on our own window.
            unsafe {
                if let Some(timer) = timer {
                    let ms = match timer {
                        IslandTimer::Wave(ms) => ms,
                        IslandTimer::Hide(at) => {
                            at.saturating_duration_since(Instant::now()).as_millis() as u32 + 1
                        }
                    };
                    SetTimer(Some(self.control), TIMER_WAVE, ms, None);
                } else {
                    let _ = KillTimer(Some(self.control), TIMER_WAVE);
                }
            }
        }
        // The intro or the Game Over: every screen, every frame, until it
        // ends; then the session action it was waiting for.
        let confirming = self.state.confirm_power.is_some();
        if let Some(overlay) = self.state.overlay {
            if overlay.done(now) {
                match self.after_overlay.take() {
                    Some(action) => {
                        if let Err(error) = shell_session::run_with_window(action, self.control) {
                            norbanner_shell::log::line(&format!("session action failed: {error}"));
                            self.state.overlay = None;
                        }
                    }
                    // A shutdown stays black briefly while Windows acts, or
                    // restores the screens if Windows refuses it.
                    None if matches!(
                        overlay,
                        crate::modules::overlay::Overlay::Bye(_, farewell)
                            if farewell != crate::modules::overlay::Farewell::Sleep
                    ) && overlay.elapsed(now) < overlay.length() + 20.0 => {}
                    None => self.state.overlay = None,
                }
            }
            for screen in &mut self.screens {
                screen.covered = self.state.overlay.is_some() || confirming;
                screen.dirty = true;
            }
            // Enter and Space press PLAY only while Star Play waits and no
            // power confirmation covers it.
            crate::hotkeys::set_star_play(
                !confirming && self.state.overlay.is_some_and(|o| o.waiting(now)),
            );
            animating |= self.state.overlay.is_some();
        }
        // The power confirmation keeps every screen covered and redrawing
        // while it shows: its scrim, fade and hovered buttons.
        if confirming {
            for screen in &mut self.screens {
                screen.covered = true;
                screen.dirty = true;
            }
            animating = true;
        }
        // Neither the intro/Game Over nor the confirmation shows: the screens
        // own only their frame and hits again.
        if self.state.overlay.is_none() && !confirming {
            for screen in &mut self.screens {
                screen.covered = false;
            }
        }
        // The window panel's player: its bars move with the song (only when
        // hovering the actual playing media app, not unrelated app tiles).
        if let Some(track) = self.state.media.as_ref().filter(|t| t.playing) {
            for screen in &mut self.screens {
                if screen.windows.wanted
                    && screen
                        .window_app
                        .as_ref()
                        .is_some_and(|(_, app)| track.belongs_to(&app.app_id))
                {
                    screen.dirty = true;
                    animating = true;
                }
            }
        }
        // The microphone test: only while the mixer shows it.
        if self.mic_test.is_some() && !self.screens.iter().any(|s| s.mixer.wanted) {
            self.mic_test = None;
            self.state.mic_level = None;
        }
        if let Some(test) = &self.mic_test {
            self.state.mic_level = Some(test.level());
            for screen in &mut self.screens {
                if screen.mixer.wanted {
                    screen.dirty = true;
                    animating = true;
                }
            }
        }
        animating
    }

    #[cfg(feature = "game-safe")]
    fn sync_dwm_previews(&mut self, now: Instant) {
        if self.game_paused {
            self.dwm_previews.hide();
            return;
        }
        let target = self
            .screens
            .iter()
            .find(|s| {
                !s.is_fullscreen
                    && s.windows.progress(now) > 0.02
                    && !s.window_thumb_slots.is_empty()
            })
            .map(|s| {
                (
                    s.rect,
                    s.scale,
                    s.windows.progress(now).clamp(0.0, 1.0),
                    s.window_thumb_slots.clone(),
                )
            });
        match target {
            Some((rect, scale, alpha, slots)) => {
                self.dwm_previews.sync(rect, scale, alpha, &slots);
            }
            None => self.dwm_previews.hide(),
        }
    }

    /// Runs the quick timer only while something needs it, so an idle shell
    /// sleeps in its message loop until something happens: the pointer poll
    /// while the mouse has just moved or something on the screens moves on
    /// its own.
    pub fn keep_polling(&mut self) {
        let now = Instant::now();
        let launcher = self.screens.iter().any(|s| s.launcher.wanted);
        #[cfg_attr(
            not(feature = "game-safe"),
            expect(unused_mut, reason = "mutated only in game-safe builds")
        )]
        let mut poll = NO_RAW_MOUSE.load(Ordering::Relaxed)
            || now.duration_since(self.pointer_seen) < POINTER_LINGER
            || self.state.notifications.has_banners()
            || self.state.workspace_notice.is_some()
            || self.spectrum.is_some()
            || (self.state.media.as_ref().is_some_and(|t| t.playing)
                && self.state.lyrics.is_some()
                && self.screens.iter().any(|screen| {
                    screen.dashboard.wanted
                        && !screen.is_fullscreen
                        && screen.dash_state.page == crate::modules::dashboard::Page::Media
                }))
            || self.state.plug.is_some_and(|(_, at)| {
                at.elapsed() < crate::modules::battery::PLUG_SHOWN + Duration::from_millis(150)
            })
            || self.state.notice.is_some()
            || self.state.confirm_power.is_some()
            || self.state.wifi.scanning
            || self.state.wifi.joining.is_some()
            || self.state.bt_panel.searching
            || self.state.bt_panel.busy.is_some()
            || launcher
            // Track pointer exits even when the cursor leaves the shell window.
            || self
                .screens
                .iter()
                .any(|s| (s.session.wanted && !s.session_pinned) || s.status_preview.is_some() || s.tray.wanted)
            || self
                .screens
                .iter()
                .any(|s| s.drag.is_some() || s.pressed.is_some() || s.fs_bar_hold_until.is_some())
            || self.desks.iter().any(|d| d.drag.is_some());
        #[cfg(feature = "game-safe")]
        let all_hidden = self.game_paused
            || self
                .screens
                .iter()
                .all(|s| s.is_fullscreen && !s.has_overlay_panel());
        #[cfg(feature = "game-safe")]
        let poll_interval = if !poll && !self.raw_mouse_active && !all_hidden {
            poll = true;
            100
        } else {
            33
        };
        #[cfg(feature = "game-safe")]
        if all_hidden {
            poll = false;
        }
        #[cfg(not(feature = "game-safe"))]
        let poll_interval = 33;
        let border = self.config.frame_depth();
        let logo = self
            .state
            .logo
            .as_ref()
            .is_some_and(|(_, logo)| logo.frames.len() > 1)
            && self.screens.iter().any(|s| shows_logo(s, border));
        for (timer, want, running, every) in [
            (TIMER_POLL, poll, &mut self.poll_running, poll_interval),
            (TIMER_LOGO, logo, &mut self.logo_running, LOGO_EVERY),
        ] {
            let interval_changed = timer == TIMER_POLL && want && every != self.poll_interval_ms;
            if want == *running && !interval_changed {
                continue;
            }
            *running = want;
            if timer == TIMER_POLL {
                self.poll_interval_ms = if want { every } else { 0 };
            }
            // SAFETY: Starts or stops a timer on our own window.
            unsafe {
                if want {
                    SetTimer(Some(self.control), timer, every, None);
                } else {
                    let _ = KillTimer(Some(self.control), timer);
                }
            }
        }
    }

    pub fn wants_frame(&self) -> bool {
        if self.rests_in_the_dark() {
            return false;
        }
        let now = Instant::now();
        let bounded_osd_dirty = {
            #[cfg(feature = "game-safe")]
            {
                self.bounded_osd.is_dirty()
            }
            #[cfg(not(feature = "game-safe"))]
            {
                false
            }
        };
        bounded_osd_dirty
            || self.screens.iter().any(|s| {
                s.dirty
                    || s.tick
                    || s.animating(now)
                    || crate::notifications::banners::stack_animating(
                        &self.state,
                        s,
                        now,
                        self.config.appearance.anim(),
                    )
            })
            || self.desk_wants_frame()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum IslandTimer {
    Wave(u32),
    Hide(Instant),
}

fn pause_deadline(
    since: &mut Option<Instant>,
    paused: bool,
    hide: bool,
    seconds: u32,
    now: Instant,
) -> Option<Instant> {
    if !paused || !hide {
        *since = None;
        return None;
    }
    Some(*since.get_or_insert(now) + Duration::from_secs(u64::from(seconds.clamp(1, 60))))
}

#[test]
fn island_pause_deadline_survives_updates_and_resets_on_resume() {
    let now = Instant::now();
    let later = now + Duration::from_secs(2);
    let mut since = None;
    assert_eq!(pause_deadline(&mut since, true, false, 5, now), None);
    let end = Some(now + Duration::from_secs(5));
    assert_eq!(pause_deadline(&mut since, true, true, 5, now), end);
    assert_eq!(pause_deadline(&mut since, true, true, 5, later), end);
    assert_eq!(pause_deadline(&mut since, false, true, 5, later), None);
    assert_eq!(
        pause_deadline(&mut since, true, true, 5, later),
        Some(later + Duration::from_secs(5))
    );
}

/// First readings and temporarily unavailable devices are not adjustments.
fn level_changed<T: PartialEq>(before: Option<T>, after: Option<T>) -> bool {
    before.zip(after).is_some_and(|(old, new)| old != new)
}

fn is_windows_arrow(vk: u16, win: bool) -> bool {
    win && matches!(vk, 0x25..=0x28)
}

impl Drop for App {
    fn drop(&mut self) {
        crate::notifications::set_replacing_banners(false);
        for hook in self.win_hooks.drain(..).chain(self.taskbar_hook.take()) {
            // SAFETY: Removes hooks installed in `install_win_events`.
            unsafe {
                let _ = UnhookWinEvent(hook);
            }
        }
        self.screens.clear();
        // Windows' volume and brightness indicator, visible again.
        crate::flyouts::restore();
        // Windows' desktop icons, if Norbanner's desktop hid them.
        crate::desktop::hide_windows_icons(false);
        start_menu::give_back();
        // Work area first: giving the taskbar back then lets Explorer
        // reserve the taskbar's strip itself.
        workarea::restore_all();
        if self.return_to_windows {
            // Windows' own taskbar back whatever the settings, then File
            // Explorer restarted so it is the desktop again, fresh.
            taskbar::give_back();
            restart_explorer();
        } else if self.config.general.replace_taskbar {
            taskbar::give_back_on_exit();
        }
        // SAFETY: Ends the message loop if it is still running.
        unsafe { PostQuitMessage(0) };
    }
}

/// Asks a yes/no question in Windows' own dialog. "No" is the answer of a
/// stray Enter.
fn confirm(title: &str, body: &str) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{
        IDYES, MB_DEFBUTTON2, MB_ICONQUESTION, MB_SETFOREGROUND, MB_TOPMOST, MB_YESNO, MessageBoxW,
    };
    let (title, body) = (HSTRING::from(title), HSTRING::from(body));
    // SAFETY: The strings outlive the modal dialog.
    unsafe {
        MessageBoxW(
            None,
            &body,
            &title,
            MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION | MB_TOPMOST | MB_SETFOREGROUND,
        ) == IDYES
    }
}

/// Ends File Explorer and starts it again: with no other shell running,
/// the new one becomes the desktop and taskbar.
fn restart_explorer() {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let _ = std::process::Command::new("taskkill.exe")
        .args(["/f", "/im", "explorer.exe"])
        .creation_flags(CREATE_NO_WINDOW)
        .status();
    if let Err(error) = std::process::Command::new("explorer.exe").spawn() {
        norbanner_shell::log::line(&format!("could not start File Explorer again: {error}"));
    }
}

/// Wakes the main loop from a worker that sent its work.
/// Asks Windows to tell the control window of every mouse movement, even
/// while another app has the focus (raw input, no hook: nothing slows the
/// mouse down). The pointer is looked at only when it moves.
fn listen_to_mouse(control: HWND) {
    use windows::Win32::UI::Input::{RAWINPUTDEVICE, RIDEV_INPUTSINK, RegisterRawInputDevices};
    let device = RAWINPUTDEVICE {
        usUsagePage: 0x01, // Generic desktop
        usUsage: 0x02,     // Mouse
        dwFlags: RIDEV_INPUTSINK,
        hwndTarget: control,
    };
    // SAFETY: One valid device description for the call.
    let registered =
        unsafe { RegisterRawInputDevices(&[device], size_of::<RAWINPUTDEVICE>() as u32) };
    if let Err(error) = registered {
        // Without it the pointer poll would never run: keep it always on.
        norbanner_shell::log::line(&format!("raw mouse input: {error}"));
        NO_RAW_MOUSE.store(true, Ordering::Relaxed);
    }
}

/// Unregisters raw mouse input while a fullscreen game or anti-cheat is active.
#[cfg(feature = "game-safe")]
fn unlisten_to_mouse() {
    use windows::Win32::UI::Input::{RAWINPUTDEVICE, RIDEV_REMOVE, RegisterRawInputDevices};
    let device = RAWINPUTDEVICE {
        usUsagePage: 0x01,
        usUsage: 0x02,
        dwFlags: RIDEV_REMOVE,
        hwndTarget: HWND::default(),
    };
    // SAFETY: Valid device descriptor removing our own process's raw mouse sink.
    let _ = unsafe { RegisterRawInputDevices(&[device], size_of::<RAWINPUTDEVICE>() as u32) };
}

fn wake(control: isize) {
    // SAFETY: Posting to a possibly destroyed window is harmless.
    unsafe {
        let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
            Some(HWND(control as *mut _)),
            WM_WORKER,
            WPARAM(0),
            LPARAM(0),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hover_timer_tracks_the_earliest_deadline_and_skips_immediate_opens() {
        let ms = Duration::from_millis;
        let mut next = None;
        assert!(hover_ready(Duration::ZERO, Duration::ZERO, &mut next));
        assert_eq!(next, None);
        assert!(!hover_ready(ms(400), ms(40), &mut next));
        assert_eq!(next, Some(ms(360)));
        assert!(!hover_ready(ms(400), ms(350), &mut next));
        assert!(!hover_ready(ms(400), ms(10), &mut next));
        assert_eq!(next, Some(ms(50)));
        assert!(hover_ready(ms(400), ms(401), &mut next));
    }

    #[test]
    fn a_new_hover_target_gets_its_own_delay() {
        use StatusPanel::{Audio, Wifi};
        let start = Instant::now();
        let delay = Duration::from_millis(400);
        let mut pending = None;
        let mut check = |target, open, ms| {
            hover_target(
                target,
                open,
                &mut pending,
                start + Duration::from_millis(ms),
                delay,
                &mut None,
            )
        };
        assert_eq!(check(Some(Audio), false, 0), None);
        assert_eq!(check(Some(Wifi), false, 350), None);
        assert_eq!(check(Some(Wifi), false, 400), None);
        assert_eq!(check(Some(Wifi), false, 750), Some(Wifi));
        assert_eq!(check(Some(Audio), true, 751), Some(Audio));
        assert_eq!(check(None, true, 752), None);
    }

    #[test]
    fn leaving_cancels_the_wait_and_a_click_bypasses_it() {
        let start = Instant::now();
        let delay = Duration::from_millis(100);
        let mut pending = None;
        let mut check = |want, open, ms| {
            hover_open(
                want,
                open,
                &mut pending,
                start + Duration::from_millis(ms),
                delay,
                &mut None,
            )
        };
        assert!(!check(true, false, 0));
        assert!(!check(false, false, 90));
        assert!(!check(true, false, 110));
        assert!(check(true, true, 120));
        assert!(!check(false, true, 121));
        assert!(pending.is_none());
    }

    #[test]
    fn status_hover_follows_the_button_and_stays_dismissed_until_exit() {
        use StatusPanel::*;
        let mut dismissed = None;
        for panel in [Audio, Keyboard, Wifi, Bluetooth, Battery, Notifications] {
            let button = Some(panel);
            assert_eq!(
                status_target(false, None, button, false, &mut dismissed),
                None
            );
            assert_eq!(
                status_target(true, None, button, false, &mut dismissed),
                button
            );
            assert_eq!(
                status_target(true, button, None, true, &mut dismissed),
                button
            );
            assert_eq!(
                status_target(true, button, None, false, &mut dismissed),
                None
            );
            dismissed = button;
            assert_eq!(
                status_target(true, None, button, false, &mut dismissed),
                None
            );
            let neighbour = Some(if panel == Wifi { Audio } else { Wifi });
            assert_eq!(
                status_target(true, button, neighbour, true, &mut dismissed),
                neighbour
            );
            assert_eq!(dismissed, None);
        }
    }

    #[test]
    fn hover_panels_stay_dismissed_until_the_pointer_leaves() {
        let mut dismissed = true;
        assert!(!hover_panel(&mut dismissed, true, true, false));
        assert!(!hover_panel(&mut dismissed, false, false, false));
        assert!(!hover_panel(&mut dismissed, true, false, true));
        assert!(hover_panel(&mut dismissed, true, false, false));
        assert!(hover_panel(&mut dismissed, false, true, false));
        assert!(!hover_panel(&mut dismissed, false, false, false));
    }

    #[test]
    fn a_shell_popup_without_a_level_change_does_not_trigger_the_osd() {
        let level = Some(norbanner_shell::status::Volume {
            muted: false,
            level: 2,
            percent: 45,
        });
        assert!(!level_changed(level, level));
        assert!(!level_changed(level, None));
        assert!(!level_changed(None, Some(60_u8)));
        assert!(!level_changed(Some(60_u8), Some(60)));
        assert!(level_changed(Some(60_u8), Some(61)));
        assert!(level_changed(
            level,
            level.map(|v| norbanner_shell::status::Volume { muted: true, ..v })
        ));
    }

    #[test]
    fn logo_trim_preserves_the_aspect_ratio_of_the_visible_pixels() {
        let mut image = IconImage {
            width: 5,
            height: 3,
            bgra: vec![0; 5 * 3 * 4],
        };
        image.bgra[24..36].fill(255);
        let cropped = norbanner_shell::imagery::squared(vec![image], false).remove(0);
        assert_eq!((cropped.width, cropped.height), (3, 3));
        assert_eq!(cropped.bgra, [[0; 12], [255; 12], [0; 12]].concat());
    }

    #[test]
    fn an_app_on_its_way_is_not_started_twice() {
        let now = Instant::now();
        let last = ("brave".to_string(), now);
        assert!(starting(Some(&last), "brave", now + Duration::from_secs(1)));
        assert!(!starting(
            Some(&last),
            "store",
            now + Duration::from_secs(1)
        ));
        assert!(!starting(Some(&last), "brave", now + APP_KEY_STARTING));
        assert!(!starting(None, "brave", now));
    }

    #[test]
    fn a_hidden_bar_has_more_room_to_be_found_beside_another_monitor() {
        assert_eq!(hidden_bar_reach(0.0, false), 6.0);
        assert_eq!(hidden_bar_reach(0.0, true), 14.0);
        // The whole frame brings it out.
        assert_eq!(hidden_bar_reach(25.0, false), 25.0);
    }

    #[test]
    fn a_kept_shortcut_takes_its_place_once() {
        let kept = [("desk/a.lnk".to_string(), "pins/a.lnk".to_string())];
        let mut ids = ["x", "desk/a.lnk", "y", "PINS/a.lnk"]
            .map(String::from)
            .to_vec();
        replace_ids(&mut ids, &kept);
        assert_eq!(ids, ["x", "pins/a.lnk", "y"]);
    }

    #[test]
    fn win_arrows_are_left_to_windows() {
        assert!(is_windows_arrow(0x25, true));
        assert!(is_windows_arrow(0x26, true));
        assert!(is_windows_arrow(0x27, true));
        assert!(is_windows_arrow(0x28, true));
        assert!(!is_windows_arrow(0x25, false));
        assert!(!is_windows_arrow(0x41, true));
    }

    #[test]
    fn only_path_backed_apps_can_run_as_admin() {
        assert!(can_run_as_admin(
            r"shell:AppsFolder\C:\Program Files\App\app.exe"
        ));
        assert!(!can_run_as_admin(
            r"shell:AppsFolder\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"
        ));
    }

    #[test]
    fn player_prefers_the_track_title_then_the_current_desktop() {
        let window = |app: &str, hwnd| DesktopApp {
            app_id: app.into(),
            windows: vec![hwnd],
            ..Default::default()
        };
        let mut state = SystemState::default();
        state.desktops.current = 1;
        state.desktop_apps = vec![
            vec![window(r"c:\browser\zen.exe", 1)],
            vec![window(r"c:\browser\zen.exe", 2), window("editor.exe", 3)],
        ];
        let mut track = media::Track::default();
        track.app = "Zen.exe".into();
        track.title = "Evening".into();
        let title = |hwnd| match hwnd {
            1 => "EVENING - Zen Browser".into(),
            3 => "Evening".into(),
            _ => "Other tab".into(),
        };
        assert_eq!(player_window(&state, &track, title), Some((0, 1)));
        track.title.clear();
        assert_eq!(player_window(&state, &track, title), Some((1, 2)));
        track.app = "Another.exe".into();
        assert_eq!(player_window(&state, &track, title), None);
    }

    #[test]
    fn players_match_their_apps() {
        assert!(plays_from(r"c:\browser\zen.exe", r"C:\Browser\Zen.exe"));
        // Programs by their file name, with or without ".exe".
        assert!(plays_from(
            r"c:\users\a\appdata\roaming\spotify\spotify.exe",
            "Spotify.exe"
        ));
        assert!(plays_from(
            r"c:\program files\google\chrome\application\chrome.exe",
            "Chrome"
        ));
        assert!(!plays_from(r"c:\windows\explorer.exe", "Chrome"));
        // A Store app's window known by its program's path (the version
        // between its name and publisher).
        assert!(plays_from(
            r"c:\program files\windowsapps\spotifyab.spotifymusic_1.255.505.0_x64__zpdnekdrzrea0\spotify.exe",
            "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"
        ));
        // Browsers and their web apps, either way round.
        assert!(plays_from(r"shell:AppsFolder\Brave._crx_abc", "Brave"));
        assert!(plays_from(
            r"c:\program files\bravesoftware\brave-browser\application\brave.exe",
            "Brave._crx_abc"
        ));
        // Store apps by their package.
        assert!(plays_from(
            r"shell:AppsFolder\SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify",
            "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"
        ));
        assert!(!plays_from(
            r"shell:AppsFolder\Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic",
            "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"
        ));
    }

    #[test]
    fn knows_its_commands() {
        assert!(is_known_command("drawers toggle launcher"));
        assert!(is_known_command("launcher toggle"));
        assert!(is_known_command("scheme variant vibrant"));
        assert!(is_known_command("wallpaper set C:\\walls\\a b.jpg"));
        assert!(is_known_command("shelf add C:\\my  files\\a.txt"));
        assert!(is_known_command("weather now"));
        assert!(!is_known_command("shelf add"));
        assert!(!is_known_command("rm -rf"));
        assert!(is_known_command("drawers close"));
        assert!(is_known_command("osd show"));
        assert!(is_known_command("update available 0.1.36"));
        assert!(!is_known_command("update available"));
        assert!(!is_known_command(""));
    }

    #[test]
    fn validates_drawer_commands() {
        assert!(is_known_command("drawers toggle launcher"));
        assert!(is_known_command("drawers open wifi"));
        assert!(is_known_command("drawers close bluetooth"));
        assert!(is_known_command("drawers toggle battery"));
        assert!(is_known_command("battery toggle"));
        assert!(is_known_command("launcher toggle"));
        assert!(!is_known_command("drawers toggle"));
        assert!(!is_known_command("drawers toggle unknown"));
        assert!(!is_known_command("drawers toggle launcher extra"));
        assert!(!is_known_command("drawers toggle unknown extra"));
    }

    #[test]
    fn popout_clicks_only_close_outside_the_popout() {
        let content = norbanner_core::geom::Rect::new(100.0, 100.0, 200.0, 200.0);
        assert!(!clicked_outside(
            content,
            (150.0, 150.0),
            None,
            &Action::ToggleBattery
        ));
        assert!(clicked_outside(
            content,
            (50.0, 50.0),
            None,
            &Action::ToggleBattery
        ));
        assert!(!clicked_outside(
            content,
            (50.0, 50.0),
            Some(&Action::ToggleBattery),
            &Action::ToggleBattery
        ));
        assert!(!clicked_outside(
            content,
            (50.0, 50.0),
            Some(&Action::ToggleBarMixer),
            &Action::ToggleBarMixer
        ));
    }

    #[test]
    fn mixer_polls_when_bar_audio_icon_is_enabled() {
        let mut config = Config::default();
        config.osd.enabled = false;
        config.osd.enable_mixer = false;
        assert!(!should_poll_mixer(&config, false));
        assert!(should_poll_mixer(&config, true));

        for icon in &mut config.bar.status_icons {
            if icon.id == "audio" {
                icon.enabled = true;
            }
        }
        assert!(bar_audio_enabled(&config));
        assert!(should_poll_mixer(&config, false));
    }

    #[test]
    fn rejects_stale_wallpaper_results() {
        assert!(wallpaper_result_is_current(7, 7));
        assert!(!wallpaper_result_is_current(7, 6));
    }

    #[test]
    fn the_update_check_survives_a_restart() {
        let check = UpdateCheck {
            last: Some(SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000)),
            dismissed: Some("0.1.36".into()),
            pending: Some("0.1.70".into()),
            snoozed: Some(SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_003_600)),
        };
        // A file written by an older version (two lines) still reads.
        assert_eq!(UpdateCheck::parse("1800000000\n0.1.36\n").pending, None);
        assert!(newer("0.1.65", "0.1.64"));
        assert!(newer("0.2.0", "0.1.99"));
        assert!(!newer("0.1.64", "0.1.64"));
        assert!(!newer("0.1.9", "0.1.10"));
        assert_eq!(UpdateCheck::parse(&check.text()), check);
        // Nothing saved yet, or a damaged file: look now, nothing closed.
        assert_eq!(UpdateCheck::parse(""), UpdateCheck::default());
        assert_eq!(UpdateCheck::parse("garbage"), UpdateCheck::default());
    }

    #[test]
    fn the_update_check_comes_once_a_day() {
        let last = SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000);
        let check = UpdateCheck {
            last: Some(last),
            ..UpdateCheck::default()
        };
        assert!(UpdateCheck::default().due(last));
        assert!(!check.due(last + Duration::from_secs(60 * 60)));
        assert!(check.due(last + UPDATE_EVERY));
        // A clock set back does not hold the next look off.
        assert!(check.due(last - Duration::from_secs(60)));
    }

    #[test]
    fn picks_lowest_numbered_non_fullscreen_screen() {
        let screens = [(10, true), (20, false), (30, false), (40, true)];
        let monitors = [(10, 1), (20, 2), (30, 3), (40, 4)];
        // Monitor 1 is fullscreen -> lowest free is monitor 2 (index 1).
        assert_eq!(pick_lowest_non_fullscreen(&screens, &monitors), Some(1));
        // Monitor numbering independent of Vec order.
        let monitors_reordered = [(10, 4), (20, 3), (30, 1), (40, 2)];
        assert_eq!(
            pick_lowest_non_fullscreen(&screens, &monitors_reordered),
            Some(2)
        );
        // All fullscreen -> None.
        let all_full = [(10, true), (20, true)];
        assert_eq!(pick_lowest_non_fullscreen(&all_full, &monitors), None);
    }

    #[test]
    fn picks_configured_fallback_screen_when_not_fullscreen() {
        let screens = [
            (10, "mon-1", true),
            (20, "mon-2", false),
            (30, "mon-3", false),
        ];
        let monitors = [(10, 1), (20, 2), (30, 3)];
        let mut fallbacks = std::collections::BTreeMap::new();
        fallbacks.insert("mon-1".into(), "mon-3".into());
        // Configured fallback mon-3 is available -> pick it over lowest free (mon-2).
        assert_eq!(
            pick_fallback_screen(Some(0), &screens, &monitors, &fallbacks),
            Some(2)
        );
        // When configured fallback is also fullscreen -> fall back to lowest non-fullscreen.
        let screens_fb_full = [
            (10, "mon-1", true),
            (20, "mon-2", false),
            (30, "mon-3", true),
        ];
        assert_eq!(
            pick_fallback_screen(Some(0), &screens_fb_full, &monitors, &fallbacks),
            Some(1)
        );
        // Without a configured fallback -> lowest non-fullscreen (mon-2).
        assert_eq!(
            pick_fallback_screen(Some(0), &screens, &monitors, &std::collections::BTreeMap::new()),
            Some(1)
        );
    }

    #[test]
    fn matches_bare_exe_to_cached_apps_and_pins() {
        let mut known = HashMap::new();
        known.insert(
            "code.exe".into(),
            r"c:\users\dev\appdata\local\programs\microsoft vs code\code.exe".into(),
        );
        let pins = [r"c:\program files\google\chrome\application\chrome.exe"];
        let apps = vec![
            norbanner_shell::apps::App {
                id: r"shell:AppsFolder\HoYoPlay.ZenlessZoneZero".into(),
                name: "Zenless Zone Zero".into(),
                search: "zenless zone zero".into(),
            },
            norbanner_shell::apps::App {
                id: r"shell:AppsFolder\{1AC14E77}\notepad.exe".into(),
                name: "Notepad".into(),
                search: "notepad".into(),
            },
        ];
        // Known path cache hit.
        assert_eq!(
            match_exe_to_app_id("Code.exe", &known, pins, &apps).as_deref(),
            Some(r"c:\users\dev\appdata\local\programs\microsoft vs code\code.exe")
        );
        // Pinned exe leaf match.
        assert_eq!(
            match_exe_to_app_id("chrome.exe", &known, pins, &apps).as_deref(),
            Some(r"c:\program files\google\chrome\application\chrome.exe")
        );
        // Start Menu exact exe leaf match.
        assert_eq!(
            match_exe_to_app_id("notepad.exe", &known, pins, &apps).as_deref(),
            Some(r"shell:AppsFolder\{1AC14E77}\notepad.exe")
        );
        // Start Menu normalized stem match (`zenlesszonezero` == `Zenless Zone Zero`).
        assert_eq!(
            match_exe_to_app_id("ZenlessZoneZero.exe", &known, pins, &apps).as_deref(),
            Some(r"shell:AppsFolder\HoYoPlay.ZenlessZoneZero")
        );
        // Unmatched returns None.
        assert_eq!(match_exe_to_app_id("unknown_tool.exe", &known, pins, &apps), None);
    }

    #[test]
    fn picks_adjacent_monitor_spatially() {
        // Screen 0 is main (0,0), Screen 1 is left (-1920,0), Screen 2 is right (1920,0).
        let origins = [(0, 0), (-1920, 0), (1920, 0)];
        // From main (0): left -> 1, right -> 2.
        assert_eq!(pick_adjacent_monitor(0, &origins, -1), Some(1));
        assert_eq!(pick_adjacent_monitor(0, &origins, 1), Some(2));
        // From left (1): right -> 0, left wraps -> 2.
        assert_eq!(pick_adjacent_monitor(1, &origins, 1), Some(0));
        assert_eq!(pick_adjacent_monitor(1, &origins, -1), Some(2));
        // Single monitor -> None.
        assert_eq!(pick_adjacent_monitor(0, &[(0, 0)], -1), None);
    }
}
