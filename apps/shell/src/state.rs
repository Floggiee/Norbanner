//! What the shell shows about the system, gathered from the services and
//! refreshed when they report a change. Drawing only reads this.

use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    sync::{
        Arc,
        mpsc::{self, Receiver, Sender},
    },
    thread,
    time::{Duration, Instant},
};

use norbanner_shell::{
    apps::App,
    desktops::Desktops,
    icons::IconImage,
    status::{Network, Volume},
    sysinfo::Usage,
    system::Battery,
};
use norbanner_theme::Color;
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, SYSTEMTIME, WPARAM},
        Globalization::{GetDateFormatEx, GetLocaleInfoEx, LOCALE_IFIRSTDAYOFWEEK},
        System::{
            Com::{COINIT_APARTMENTTHREADED, CoInitializeEx},
            SystemInformation::GetLocalTime,
        },
        UI::WindowsAndMessaging::PostMessageW,
    },
    core::{HSTRING, PCWSTR},
};

use crate::media::Track;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Clock {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    /// 0 = Sunday.
    pub weekday: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

impl Clock {
    pub fn now() -> Self {
        Self::now_ms().0
    }

    /// Now, and the milliseconds into its second (for what moves within a
    /// second, as a flip clock's cards).
    pub fn now_ms() -> (Self, u32) {
        // SAFETY: Read-only.
        let t = unsafe { GetLocalTime() };
        (
            Self {
                year: i32::from(t.wYear),
                month: u32::from(t.wMonth),
                day: u32::from(t.wDay),
                weekday: u32::from(t.wDayOfWeek),
                hour: u32::from(t.wHour),
                minute: u32::from(t.wMinute),
                second: u32::from(t.wSecond),
            },
            u32::from(t.wMilliseconds),
        )
    }

    pub fn hour_text(&self, twelve: bool) -> String {
        let hour = if twelve {
            match self.hour % 12 {
                0 => 12,
                h => h,
            }
        } else {
            self.hour
        };
        format!("{hour:02}")
    }
}

/// Formats a date with a Windows date picture ("dddd", "d MMMM", "MMMM yyyy")
/// in the user's locale. Results are cached so per-frame painting does not
/// invoke `GetDateFormatEx` repeatedly for the same day/picture.
pub fn format_date(year: i32, month: u32, day: u32, picture: &str) -> String {
    use std::sync::{Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<(i32, u32, u32, String), String>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let key = (year, month, day, picture.to_string());
    if let Ok(guard) = cache.lock()
        && let Some(hit) = guard.get(&key)
    {
        return hit.clone();
    }
    let date = SYSTEMTIME {
        wYear: year as u16,
        wMonth: month as u16,
        wDay: day as u16,
        wDayOfWeek: norbanner_core::calendar::weekday(year, month, day) as u16,
        ..Default::default()
    };
    let mut buffer = [0u16; 128];
    // SAFETY: The buffer and picture live for the call.
    let len = unsafe {
        GetDateFormatEx(
            None,
            Default::default(),
            Some(&date),
            &HSTRING::from(picture),
            Some(&mut buffer),
            None,
        )
    };
    let formatted = String::from_utf16_lossy(&buffer[..(len - 1).max(0) as usize]);
    if let Ok(mut guard) = cache.lock() {
        if guard.len() >= 128 {
            guard.clear();
        }
        guard.insert(key, formatted.clone());
    }
    formatted
}

/// The user's first day of the week, 0 = Sunday.
pub fn first_weekday() -> u32 {
    use std::sync::OnceLock;
    static FIRST: OnceLock<u32> = OnceLock::new();
    *FIRST.get_or_init(|| {
        let mut buffer = [0u16; 4];
        // SAFETY: The buffer is valid for its length.
        let len =
            unsafe { GetLocaleInfoEx(PCWSTR::null(), LOCALE_IFIRSTDAYOFWEEK, Some(&mut buffer)) };
        if len <= 1 {
            return 1;
        }
        // Windows: 0 = Monday … 6 = Sunday.
        let windows_day = u32::from(buffer[0].saturating_sub(u16::from(b'0'))).min(6);
        (windows_day + 1) % 7
    })
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ActiveWindow {
    pub hwnd: isize,
    pub title: String,
    pub app_id: String,
}

/// An app with windows on one virtual desktop.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DesktopApp {
    pub app_id: String,
    pub windows: Vec<isize>,
    /// Its windows on other monitors, when the bar shows only its own.
    pub elsewhere: Vec<isize>,
    /// Pinned to the bar: it shows with no window too.
    pub pinned: bool,
}

impl DesktopApp {
    /// What a click on it does: its windows forward (those of another
    /// monitor when it has none here), or opens it.
    #[must_use]
    pub fn action(&self, desktop: usize) -> crate::actions::Action {
        let windows = if self.windows.is_empty() {
            &self.elsewhere
        } else {
            &self.windows
        };
        if windows.is_empty() {
            crate::actions::Action::LaunchPin(desktop, self.app_id.clone())
        } else {
            crate::actions::Action::ActivateApp {
                desktop,
                windows: windows.clone(),
            }
        }
    }
}

fn split_windows(
    windows: &[isize],
    monitors: &HashMap<isize, isize>,
    monitor: isize,
) -> (Vec<isize>, Vec<isize>) {
    windows
        .iter()
        .partition(|hwnd| monitors.get(hwnd).is_none_or(|&m| m == monitor))
}

/// The apps a bar shows on `monitor`: those with a window on it, and the
/// pinned ones. A window whose monitor is not known shows on every bar.
fn on_monitor(
    apps: &[DesktopApp],
    monitors: &HashMap<isize, isize>,
    monitor: isize,
) -> Vec<DesktopApp> {
    apps.iter()
        .filter_map(|app| {
            let (windows, elsewhere) = split_windows(&app.windows, monitors, monitor);
            (app.pinned || !windows.is_empty()).then(|| DesktopApp {
                app_id: app.app_id.clone(),
                windows,
                elsewhere,
                pinned: app.pinned,
            })
        })
        .collect()
}

/// A pinned app in its fixed taskbar position and the desktop with its
/// windows, if it is currently open.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PinnedApp {
    pub id: String,
    pub desktop: usize,
    pub windows: Vec<isize>,
    pub elsewhere: Vec<isize>,
}

/// The keyboard layouts the user can change between.
#[derive(Default)]
pub struct KeyboardView {
    pub layouts: Vec<norbanner_shell::keyboard::Layout>,
    /// The handle of the one the window in front uses.
    pub current: isize,
}

impl KeyboardView {
    /// What the bar shows; nothing with a single layout, as there is no
    /// choice to show.
    #[must_use]
    pub fn code(&self) -> Option<&str> {
        if self.layouts.len() < 2 {
            return None;
        }
        self.layouts
            .iter()
            .find(|l| l.handle == self.current)
            .or(self.layouts.first())
            .map(|l| l.code.as_str())
    }

    /// The one of the installed layouts an app using `layout` types with:
    /// some report the same keyboard under another country (Mexico for the
    /// Latin American one).
    #[must_use]
    pub fn installed(&self, layout: isize) -> isize {
        let has = |same: &dyn Fn(isize) -> bool| {
            self.layouts
                .iter()
                .map(|l| l.handle)
                .find(|&handle| same(handle))
        };
        has(&|h| h == layout)
            .or_else(|| has(&|h| h as u32 >> 16 == layout as u32 >> 16))
            // The same language: the low ten bits.
            .or_else(|| has(&|h| h as u32 & 0x3FF == layout as u32 & 0x3FF))
            .unwrap_or(layout)
    }

    /// The layout `by` places from the current one, going around.
    #[must_use]
    pub fn step(&self, by: i32) -> Option<isize> {
        let n = self.layouts.len() as i32;
        if n < 2 {
            return None;
        }
        let at = self.layouts.iter().position(|l| l.handle == self.current);
        let next = at.map_or(0, |at| (at as i32 + by).rem_euclid(n));
        self.layouts.get(next as usize).map(|l| l.handle)
    }
}

/// The control centre's timer, running.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Countdown {
    pub ends: Instant,
    /// How long it was asked for, with the minutes added since.
    pub total: Duration,
}

/// Focus can trail a confirmed switch, even when no app was clicked.
#[derive(Clone, Copy, Debug)]
pub struct DesktopTransition {
    pub target: Option<isize>,
    pub until: Instant,
}

/// Everything the modules draw.
#[derive(Default)]
pub struct SystemState {
    pub notifications: crate::notifications::Center,
    pub workspace_notice: Option<crate::notifications::banners::WorkspaceNotice>,
    pub clock: Clock,
    /// What a plugin frames in the bar.
    pub frames: crate::places::Frames,
    pub volume: Option<Volume>,
    pub network: Option<Network>,
    pub bluetooth: Option<bool>,
    pub battery: Option<Battery>,
    /// The charger was just plugged in (`true`) or out, and when: the
    /// battery's short animation and notice. Only real changes set it.
    pub plug: Option<(bool, Instant)>,
    pub timer: Option<Countdown>,
    /// The timer ended: when, and how many minutes it was.
    pub timer_done: Option<(Instant, u64)>,
    /// How the screens show the picture, read as the control centre opens.
    pub projection: norbanner_shell::projection::Report,
    /// Windows' night light; `None` where it cannot be told.
    pub night_light: Option<bool>,
    pub weather: WeatherView,
    pub caps_lock: bool,
    pub num_lock: bool,
    /// The keyboard layouts installed, and the one in use.
    pub keyboard: KeyboardView,
    pub desktops: Desktops,
    /// Listed on desktop one, but focusable from every desktop.
    pub shared_windows: HashSet<isize>,
    /// App ids of the windows on each desktop, in `desktops.list` order.
    pub desktop_apps: Vec<Vec<DesktopApp>>,
    /// Pinned apps stay in this order rather than moving between desktops.
    pub pinned_apps: Vec<PinnedApp>,
    /// The monitor each app window is on (`HMONITOR`).
    pub window_monitors: HashMap<isize, isize>,
    /// The monitors and the number Windows gives each, in that order.
    pub monitors: Vec<(isize, u32)>,
    /// The Windows key is held: the bar's apps show their numbers.
    pub app_numbers: bool,
    /// The only monitor whose bar shows them; `None` for every bar.
    pub numbers_on: Option<isize>,
    pub active: Option<ActiveWindow>,
    /// Temporary bar destination while Windows hands focus to a window
    /// on a newly confirmed desktop. Other UI still uses the real foreground.
    pub desktop_transition: Option<DesktopTransition>,
    pub media: Option<Track>,
    /// Apps running in the background with a tray icon, for the bubble.
    pub tray: Vec<TrayEntry>,
    /// Apps with sound on the default speakers, for the mixer.
    pub mixer: Vec<MixerEntry>,
    /// The speakers and microphones, for the mixer (default first).
    pub outputs: Vec<norbanner_shell::audio_devices::Device>,
    pub inputs: Vec<norbanner_shell::audio_devices::Device>,
    /// The microphone's level while the mixer's test runs.
    pub mic_level: Option<f32>,
    /// The liquid the drip music widgets leave on the desktop.
    pub drip: crate::modules::drip::Liquid,
    /// Every kept note, also those no widget shows.
    pub notes: crate::notes::Notes,
    /// The files kept at hand in the dashboard.
    pub shelf: crate::shelf::Shelf,
    /// The intro or the Game Over, while one fills the screens.
    pub overlay: Option<crate::modules::overlay::Overlay>,
    /// A shut down or restart waiting for the user to confirm it in-shell.
    pub confirm_power: Option<crate::modules::confirm::Confirm>,
    /// The Wi-Fi panel.
    pub wifi: WifiView,
    /// The Bluetooth panel.
    pub bt_panel: BluetoothView,
    /// Pictures of windows for the windows panel: the image cache key and
    /// the picture, per window handle.
    pub previews: HashMap<isize, (u64, Arc<IconImage>)>,
    /// The playing song's synced lyrics, while the lyrics island is on.
    pub lyrics: Option<LyricsView>,
    pub usage: Usage,
    pub user_name: String,
    pub avatar: Option<Arc<IconImage>>,
    /// The bar's logo; the number changes with each new one (its frames'
    /// image cache keys).
    pub logo: Option<(u32, Arc<Logo>)>,
    /// The wallpaper, small and blurred, for frosted panels; the number
    /// changes with each new one (the image cache key).
    pub backdrop: Option<(u32, Arc<IconImage>)>,
    /// The wallpaper at the screen's size, for Norbanner's own desktop; the
    /// number changes with each new one.
    pub wallpaper: Option<(u32, Arc<IconImage>)>,
    /// The screen being drawn, by its number (0 = main): what follows is
    /// what it shows.
    pub screen: u32,
    /// While a screen with a wallpaper of its own is drawn, with that one in
    /// place of the shared one here: whether it moves.
    pub own_wall: Option<bool>,
    /// The one it took the place of, while it fades in over it.
    pub wallpaper_before: Option<(u32, Arc<IconImage>, Instant)>,
    /// What stands out in that wallpaper, for the widgets in depth, with the
    /// wallpaper's number; none when nothing does.
    pub subject: Option<(u32, Option<Arc<norbanner_shell::subject::Subject>>)>,
    /// How the user wants that found, with the wallpaper's number.
    pub depth_choice: Option<(u32, norbanner_shell::subject::Choice)>,
    /// How far looking for it has gone.
    pub depth_search: crate::modules::depth::Search,
    /// The brush, while the user paints what stands out.
    pub brush: Option<crate::modules::depth::Brush>,
    /// The playing song's cover as a soft wash of colour, for the music
    /// widgets' backgrounds: the cover's identity and the wash.
    pub ambient: Option<(usize, Arc<IconImage>)>,
    /// The playing song's cover's liveliest colour: the drip, the audio
    /// visualizer and the neon frame take it.
    pub cover_color: Option<norbanner_theme::Color>,
    /// The sound playing, analysed, while something shows it (an audio
    /// visualizer or the neon frame).
    pub spectrum: norbanner_shell::spectrum::Frame,
    /// Where the pointer is from the desktop being drawn, even out of it: the
    /// visualizer's eye follows it.
    pub gaze: Option<(f32, f32)>,
    /// Where the musical wallpaper is with the beats.
    pub beats: crate::modules::music_wall::Beats,
    /// The panel of its colours, while it is open.
    pub wall_panel: Option<crate::modules::music_wall::Panel>,
    /// Claude Code's tokens, for the desktop's Claude widget.
    pub claude: Option<norbanner_shell::claude_usage::Usage>,
    /// Claude Code's plan quota, as its status line last saved it.
    pub claude_quota: Option<norbanner_config::quota::Quota>,
    pub apps: Arc<Vec<App>>,
    pub icons: Icons,
    /// Brightness per HMONITOR, 0–1, for screens that support DDC/CI.
    pub brightness: HashMap<isize, f32>,
    pub started: Option<Instant>,
    /// A newer Norbanner on GitHub (its version), until the user opens
    /// Settings to install it or closes the bubble.
    pub update: Option<String>,
    /// Wallpaper Engine shows one: its (moving) wallpaper has priority and shows
    /// through Norbanner's desktop.
    pub engine: bool,
    /// The animated wallpaper (a GIF, a video) has a frame on the desktop:
    /// the still one is not drawn under it.
    pub live: bool,
    /// What was told to the user, for the notification centre.
    pub inbox: crate::inbox::Inbox,
    /// What was just done, or why it could not be.
    pub notice: Option<crate::modules::notice::Notice>,
    /// How that update is going.
    pub update_status: crate::modules::update::UpdateStatus,
}

#[derive(Default)]
pub struct WeatherView {
    pub report: Option<crate::weather::Report>,
    pub loading: bool,
    pub error: Option<String>,
    /// When `report` was fetched, to look again once it is stale.
    pub fetched: Option<Instant>,
}

/// The Bluetooth panel's state.
#[derive(Default)]
pub struct BluetoothView {
    /// The last look: the radio, paired devices and those found nearby.
    pub report: Option<norbanner_shell::bluetooth::Report>,
    /// Looking for devices nearby.
    pub searching: bool,
    /// The device whose row is open.
    pub selected: Option<String>,
    /// The device being paired, unpaired, connected or disconnected.
    pub busy: Option<String>,
    /// What went wrong with a device (its id and the words' key).
    pub problem: Option<(String, &'static str)>,
}

/// The Wi-Fi panel's state.
#[derive(Default)]
pub struct WifiView {
    /// The last scan.
    pub report: Option<norbanner_shell::wifi::Report>,
    pub scanning: bool,
    /// The network whose row is open (its buttons, its password field).
    pub selected: Option<String>,
    /// The open row asks for a password.
    pub asks_password: bool,
    /// What is typed in the password field. It lives only while the panel
    /// is open (it is handed to Windows on connecting); never saved or
    /// logged.
    pub password: String,
    /// The password shows as text instead of dots.
    pub reveal: bool,
    /// The network being joined.
    pub joining: Option<String>,
    /// What went wrong joining the open row.
    pub problem: Option<norbanner_shell::wifi::Outcome>,
}

/// What the panel draws of `WifiView`: the password itself only when it
/// is shown, its length otherwise.
pub struct WifiLight {
    pub joining: Option<String>,
    pub asks_password: bool,
    pub problem: Option<norbanner_shell::wifi::Outcome>,
    pub reveal: bool,
    pub length: usize,
    pub shown: String,
}

impl WifiView {
    #[must_use]
    pub fn light(&self) -> WifiLight {
        WifiLight {
            joining: self.joining.clone(),
            asks_password: self.asks_password,
            problem: self.problem,
            reveal: self.reveal,
            length: self.password.chars().count(),
            shown: if self.reveal {
                self.password.clone()
            } else {
                String::new()
            },
        }
    }
}

/// An app in the volume mixer.
#[derive(Clone, Debug)]
pub struct MixerEntry {
    /// Stable id of the app (from its path), for sliders and clicks.
    pub id: u64,
    /// The program's full path.
    pub path: String,
    pub name: String,
    /// 0–1.
    pub level: f32,
    pub muted: bool,
    /// Whether the app is making sound now.
    pub active: bool,
    /// Image cache key of its icon.
    pub key: u64,
    pub icon: Option<Arc<IconImage>>,
}

/// An app in the background apps bubble.
#[derive(Clone)]
pub struct TrayEntry {
    /// The running program, opened again on a click.
    pub path: String,
    /// Image cache key of its icon.
    pub key: u64,
    pub icon: Option<Arc<IconImage>>,
}

/// The lyrics island's content: the song's lines, the one being sung and
/// the one before it, and when they last changed (for the slide between);
/// how many words of the line are sung (for the colour sweep) and since
/// when; and the user's timing correction for this song.
#[derive(Clone)]
pub struct LyricsView {
    pub lines: Arc<Vec<norbanner_core::lyrics::Line>>,
    pub current: Option<usize>,
    pub previous: Option<usize>,
    pub changed: Instant,
    pub words: usize,
    pub previous_words: usize,
    pub word_changed: Instant,
    /// Milliseconds added to the song's position (scroll on the island).
    pub offset_ms: i32,
    /// When the correction last changed: it shows for a moment.
    pub offset_changed: Option<Instant>,
}

/// What the icon worker sends back: the app id and, if found, its icon
/// and display name.
type Loaded = (String, Option<(IconImage, String)>);

/// App icons, loaded off the UI thread (the shell can take a quarter of a
/// second per app the first time).
#[derive(Default)]
pub struct Icons {
    loaded: RefCell<HashMap<String, Arc<IconImage>>>,
    names: RefCell<HashMap<String, String>>,
    /// The main colour of each icon that has one (see [`main_colour`]).
    tints: RefCell<HashMap<String, Color>>,
    requested: RefCell<HashSet<String>>,
    tx: Option<Sender<String>>,
    rx: Option<Receiver<Loaded>>,
}

/// Message the icon worker posts to the control window when icons arrive.
pub const WM_ICONS: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 40;

impl Icons {
    pub fn start(&mut self, notify: HWND) {
        let (tx, worker_rx) = mpsc::channel::<String>();
        let (worker_tx, rx) = mpsc::channel();
        let notify = notify.0 as isize;
        let cache_dir = norbanner_config::data_dir().join("icons");
        let spawned = thread::Builder::new().name("icons".into()).spawn(move || {
            // SAFETY: Initializes COM for this worker thread only.
            let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
            crate::pace::in_background();
            let cache = norbanner_shell::icon_cache::IconCache::new(cache_dir);
            while let Ok(id) = worker_rx.recv() {
                let icon = if let Some(path) = id.strip_prefix('\0') {
                    norbanner_shell::wallpaper::thumbnail(std::path::Path::new(path), 128)
                        .map(|image| (image, String::new()))
                } else {
                    cache.get(&id, 64).ok().map(|mut visual| {
                        norbanner_shell::icons::tidy(&mut visual.icon);
                        (visual.icon, visual.name)
                    })
                };
                if worker_tx.send((id, icon)).is_err() {
                    break;
                }
                // SAFETY: Posting to a window handle is safe even if it
                // has been destroyed meanwhile.
                unsafe {
                    let _ =
                        PostMessageW(Some(HWND(notify as *mut _)), WM_ICONS, WPARAM(0), LPARAM(0));
                }
            }
        });
        if spawned.is_ok() {
            self.tx = Some(tx);
            self.rx = Some(rx);
        }
    }

    /// Whether an icon for `app_id` is already loaded.
    #[cfg_attr(
        not(feature = "game-safe"),
        expect(dead_code, reason = "used by game-safe WM_GETICON fallback")
    )]
    pub fn has(&self, app_id: &str) -> bool {
        self.loaded.borrow().contains_key(app_id)
    }

    /// Inserts an icon resolved without `OpenProcess` (e.g. via `WM_GETICON`)
    /// if no icon is cached for `app_id` yet.
    #[cfg_attr(
        not(feature = "game-safe"),
        expect(dead_code, reason = "used by game-safe WM_GETICON fallback")
    )]
    pub fn insert_fallback(&self, app_id: &str, icon: IconImage, name: String) {
        if !self.loaded.borrow().contains_key(app_id) {
            if !name.is_empty() {
                self.names.borrow_mut().insert(app_id.to_string(), name);
            }
            self.loaded.borrow_mut().insert(app_id.to_string(), Arc::new(icon));
        }
    }

    /// Inserts an already-wrapped icon into the cache if not present yet.
    pub fn insert_icon(&self, app_id: &str, icon: Arc<IconImage>) {
        self.loaded
            .borrow_mut()
            .entry(app_id.to_string())
            .or_insert(icon);
    }

    /// The icon of `app_id`, asking the worker for it the first time.
    pub fn get(&self, app_id: &str) -> Option<Arc<IconImage>> {
        if let Some(icon) = self.loaded.borrow().get(app_id) {
            return Some(icon.clone());
        }
        if self.requested.borrow_mut().insert(app_id.to_string())
            && let Some(tx) = &self.tx
        {
            let _ = tx.send(app_id.to_string());
        }
        None
    }

    /// NUL cannot occur in a Windows shell ID. Keep artwork distinct from
    /// the program icon and never load files on the drawing thread.
    pub fn artwork(&self, path: &str) -> Option<(u64, Arc<IconImage>)> {
        let key = format!("\0{path}");
        self.get(&key).map(|image| (image_key(&key), image))
    }

    /// The app's display name ("Google Chrome"), once its icon was loaded.
    pub fn name(&self, app_id: &str) -> Option<String> {
        let _ = self.get(app_id);
        self.names.borrow().get(app_id).cloned()
    }

    /// The main colour of the app's icon; `None` for a grey one, or until
    /// it has loaded.
    pub fn tint(&self, app_id: &str) -> Option<Color> {
        self.tints.borrow().get(app_id).copied()
    }

    /// Takes in icons the worker finished. Returns whether any arrived.
    pub fn receive(&mut self) -> bool {
        let Some(rx) = &self.rx else { return false };
        let mut any = false;
        while let Ok((id, icon)) = rx.try_recv() {
            if let Some((icon, name)) = icon {
                if !name.is_empty() {
                    self.names.borrow_mut().insert(id.clone(), name);
                }
                if let Some(tint) = main_colour(&icon) {
                    self.tints.borrow_mut().insert(id.clone(), tint);
                }
                self.loaded.borrow_mut().insert(id, Arc::new(icon));
                any = true;
            }
        }
        any
    }
}

/// The colour an icon is remembered by: the average of its most present
/// hue. An average of everything would turn a colourful icon brown. `None`
/// when it is grey, black or white.
fn main_colour(icon: &IconImage) -> Option<Color> {
    const HUES: usize = 12;
    // Red, green, blue and weight of each hue.
    let mut hues = [[0.0_f32; 4]; HUES];
    let mut opaque = 0.0;
    for pixel in icon.bgra.as_chunks::<4>().0 {
        let alpha = f32::from(pixel[3]) / 255.0;
        if alpha < 0.3 {
            continue;
        }
        opaque += alpha;
        // Premultiplied.
        let [b, g, r] = [0, 1, 2].map(|n| (f32::from(pixel[n]) / 255.0 / alpha).min(1.0));
        let (most, least) = (r.max(g).max(b), r.min(g).min(b));
        let chroma = most - least;
        if chroma < 0.12 {
            continue;
        }
        let sextant = if most == r {
            ((g - b) / chroma).rem_euclid(6.0)
        } else if most == g {
            (b - r) / chroma + 2.0
        } else {
            (r - g) / chroma + 4.0
        };
        let hue = (sextant / 6.0 * HUES as f32).round() as usize % HUES;
        let weight = chroma * alpha;
        for (sum, value) in hues[hue].iter_mut().zip([r, g, b, 1.0]) {
            *sum += value * weight;
        }
    }
    let [r, g, b, weight] = hues.into_iter().max_by(|a, b| a[3].total_cmp(&b[3]))?;
    (weight > opaque * 0.03 && weight > 0.0)
        .then(|| Color::rgba(r / weight, g / weight, b / weight, 1.0))
}

/// The bar's logo: a still picture, or the frames of an animated GIF.
pub struct Logo {
    /// The pictures, all of one size; a still logo has one.
    pub frames: Vec<IconImage>,
    /// How long each frame shows, in milliseconds; empty for a still logo.
    pub delays: Vec<u32>,
    /// When it started moving.
    pub start: Instant,
    /// Norbanner's own, which is drawn as it is: only the user's image takes
    /// the corners chosen in Settings.
    pub own: bool,
}

impl Logo {
    /// Whether it moves by itself.
    pub fn animated(&self) -> bool {
        self.delays.len() > 1
    }

    /// The frame shown at `now`, and the milliseconds until the next one.
    pub fn frame(&self, now: Instant) -> (usize, u32) {
        let elapsed = now.saturating_duration_since(self.start).as_millis();
        norbanner_core::anim::frame_at(&self.delays, u64::try_from(elapsed).unwrap_or(u64::MAX))
    }
}

/// A stable cache key for an image identified by text.
pub fn image_key(text: &str) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}

impl SystemState {
    pub fn transition(&self, now: Instant) -> Option<DesktopTransition> {
        self.desktop_transition.filter(|slide| now < slide.until)
    }

    pub fn switch_target(&self, now: Instant) -> Option<isize> {
        self.transition(now)?.target
    }

    pub fn bar_foreground(&self, now: Instant) -> Option<isize> {
        self.switch_target(now)
            .or_else(|| self.active.as_ref().map(|app| app.hwnd))
    }

    /// Explorer can briefly report a window from a different desktop while
    /// focus catches up. Don't fold the bar for a game on that desktop.
    pub fn transient_foreground(&self, hwnd: isize, now: Instant) -> bool {
        self.transition(now).is_some_and(|slide| {
            Some(hwnd) != slide.target
                && self
                    .window_workspace(hwnd)
                    .is_some_and(|i| i != self.desktops.current)
        })
    }

    /// The apps on each desktop as the bar of `monitor` shows them.
    #[must_use]
    pub fn bar_apps(
        &self,
        config: &norbanner_config::Config,
        monitor: isize,
    ) -> Vec<Vec<DesktopApp>> {
        let mut lists: Vec<Vec<DesktopApp>> = if self.bars_differ(config) {
            self.desktop_apps
                .iter()
                .map(|apps| on_monitor(apps, &self.window_monitors, monitor))
                .collect()
        } else {
            self.desktop_apps.clone()
        };
        // The current-only layout still needs every window visible here.
        // Leave the canonical list used by the notch and pills untouched.
        let current = self.desktops.current;
        if config.bar.workspaces.app_display == norbanner_config::WorkspaceAppDisplay::Current
            && current > 0
            && current < lists.len()
            && !self.shared_windows.is_empty()
        {
            let (before, here) = lists.split_at_mut(current);
            for app in before[0].iter().filter(|a| !a.pinned) {
                let shared: Vec<_> = app
                    .windows
                    .iter()
                    .copied()
                    .filter(|h| self.shared_windows.contains(h))
                    .collect();
                if shared.is_empty() {
                    continue;
                }
                if let Some(local) = here[0].iter_mut().find(|a| a.app_id == app.app_id) {
                    local.windows.extend(shared);
                } else {
                    here[0].push(DesktopApp {
                        app_id: app.app_id.clone(),
                        windows: shared,
                        ..Default::default()
                    });
                }
            }
        }
        lists
    }

    /// Keep every pin in place, even when its windows are on another monitor.
    pub fn bar_pins(&self, config: &norbanner_config::Config, monitor: isize) -> Vec<PinnedApp> {
        let mut pins = self.pinned_apps.clone();
        if self.bars_differ(config) {
            for pin in &mut pins {
                (pin.windows, pin.elsewhere) =
                    split_windows(&pin.windows, &self.window_monitors, monitor);
            }
        }
        pins
    }

    /// Follow the hovered tile's workspace through a refresh, even if its
    /// first window just closed or moved to another desktop.
    pub fn preview_app(
        &self,
        config: &norbanner_config::Config,
        monitor: isize,
        previous: &[Vec<DesktopApp>],
        shown: &DesktopApp,
    ) -> Option<DesktopApp> {
        let hwnd = shown.windows.first()?;
        let (desktop, old) = previous.iter().enumerate().find_map(|(i, apps)| {
            apps.iter()
                .find(|app| app.windows.contains(hwnd))
                .map(|app| (i, app))
        })?;
        let app = self
            .desktop_apps
            .get(desktop)?
            .iter()
            .find(|app| app.app_id == old.app_id)?;
        let (windows, elsewhere) = if self.bars_differ(config) {
            split_windows(&app.windows, &self.window_monitors, monitor)
        } else {
            (app.windows.clone(), Vec::new())
        };
        (!windows.is_empty()).then(|| DesktopApp {
            // A pinned shortcut's icon can use a different ID from the running app.
            app_id: shown.app_id.clone(),
            pinned: app.pinned,
            windows,
            elsewhere,
        })
    }

    /// Only windows exclusive to one desktop need a switch or move destination.
    pub fn window_workspace(&self, hwnd: isize) -> Option<usize> {
        if self.shared_windows.contains(&hwnd) {
            return None;
        }
        self.display_workspace(hwnd)
    }

    pub fn display_workspace(&self, hwnd: isize) -> Option<usize> {
        self.desktop_apps
            .iter()
            .position(|apps| apps.iter().any(|app| app.windows.contains(&hwnd)))
    }

    /// Whether each monitor's bar shows its own apps.
    #[must_use]
    pub fn bars_differ(&self, config: &norbanner_config::Config) -> bool {
        config.bar.workspaces.per_monitor && self.monitors.len() > 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_stays_on_the_hovered_workspace_and_monitor() {
        let editor = |windows: &[isize]| DesktopApp {
            app_id: "editor".into(),
            windows: windows.to_vec(),
            ..Default::default()
        };
        let previous = vec![vec![editor(&[1])], vec![editor(&[2, 3, 4])]];
        let mut state = SystemState {
            desktop_apps: vec![vec![editor(&[1, 2])], vec![editor(&[3, 4])]],
            monitors: vec![(10, 1), (20, 2)],
            window_monitors: [(1, 10), (2, 10), (3, 10), (4, 20)].into(),
            ..Default::default()
        };
        let mut config = norbanner_config::Config::default();
        config.bar.workspaces.per_monitor = true;
        let shown = editor(&[2, 3]);
        assert_eq!(
            state
                .preview_app(&config, 10, &previous, &shown)
                .map(|app| app.windows),
            Some(vec![3])
        );
        config.bar.workspaces.per_monitor = false;
        assert_eq!(
            state.preview_app(&config, 10, &previous, &shown),
            Some(editor(&[3, 4]))
        );
        state.desktop_apps[1].clear();
        assert_eq!(state.preview_app(&config, 10, &previous, &shown), None);
    }

    #[test]
    fn shared_window_has_one_display_slot_but_never_requires_a_switch() {
        let mut state = SystemState::default();
        state.shared_windows.insert(7);
        state.desktop_apps = vec![
            vec![DesktopApp {
                app_id: "editor".into(),
                windows: vec![7, 8],
                ..Default::default()
            }],
            vec![],
        ];
        state.desktops.current = 1;
        assert_eq!(state.display_workspace(7), Some(0));
        assert_eq!(state.window_workspace(7), None);
        assert_eq!(state.window_workspace(8), Some(0));
        let mut config = norbanner_config::Config::default();
        config.bar.workspaces.app_display = norbanner_config::WorkspaceAppDisplay::Current;
        assert_eq!(state.bar_apps(&config, 0)[1][0].windows, vec![7]);
        config.bar.workspaces.app_display = norbanner_config::WorkspaceAppDisplay::Pills;
        assert!(state.bar_apps(&config, 0)[1].is_empty());
    }

    #[test]
    fn an_icon_is_known_by_its_most_present_hue() {
        // Blue, green and red pixels, opaque.
        let icon = |pixels: &[[u8; 3]]| IconImage {
            width: pixels.len() as u32,
            height: 1,
            bgra: pixels
                .iter()
                .flat_map(|&[b, g, r]| [b, g, r, 255])
                .collect(),
        };
        let (red, green, white) = ([20, 20, 220], [20, 200, 20], [255; 3]);
        let tint = main_colour(&icon(&[red, red, green, white, white]));
        assert!(
            tint.is_some_and(|c| c.r > 0.8 && c.g < 0.1 && c.b < 0.1),
            "{tint:?}"
        );
        // Grey, black and white icons have none, nor does an empty one.
        assert_eq!(main_colour(&icon(&[white, [0; 3], [128; 3]])), None);
        assert_eq!(main_colour(&icon(&[])), None);
    }

    #[test]
    fn each_bar_shows_its_monitors_apps() {
        let app = |id: &str, windows: &[isize], pinned| DesktopApp {
            app_id: id.into(),
            windows: windows.to_vec(),
            pinned,
            ..Default::default()
        };
        let apps = [
            app("pin", &[], true),
            app("both", &[1, 2], false),
            app("second", &[3], false),
            app("pin-second", &[4], true),
            app("unknown", &[5], false),
        ];
        let monitors = HashMap::from([(1, 10), (2, 20), (3, 20), (4, 20)]);
        let ids = |list: &[DesktopApp]| -> Vec<String> {
            list.iter().map(|a| a.app_id.clone()).collect()
        };
        let first = on_monitor(&apps, &monitors, 10);
        assert_eq!(ids(&first), ["pin", "both", "pin-second", "unknown"]);
        assert_eq!(
            (&first[1].windows, &first[1].elsewhere),
            (&vec![1], &vec![2])
        );
        // Open on the other monitor only: a click goes to that window.
        assert!(first[2].windows.is_empty());
        assert_eq!(
            first[2].action(0),
            crate::actions::Action::ActivateApp {
                desktop: 0,
                windows: vec![4]
            }
        );
        let second = on_monitor(&apps, &monitors, 20);
        assert_eq!(
            ids(&second),
            ["pin", "both", "second", "pin-second", "unknown"]
        );
    }

    #[test]
    fn keyboards_step_around_and_match_other_countries() {
        let layout = |handle| norbanner_shell::keyboard::Layout {
            handle,
            name: String::new(),
            language: String::new(),
            code: String::new(),
        };
        let view = KeyboardView {
            layouts: vec![layout(0x080A_240A), layout(0x0409_0409)],
            current: 0x0409_0409,
        };
        assert_eq!(view.step(1), Some(0x080A_240A));
        assert_eq!(view.step(-1), Some(0x080A_240A));
        assert_eq!(view.installed(0x080A_080A), 0x080A_240A);
        assert_eq!(view.installed(0x040A_0C0A), 0x080A_240A);
        assert_eq!(view.installed(0x0409_0409), 0x0409_0409);
        assert_eq!(view.installed(0x0407_0407), 0x0407_0407);
    }
}
