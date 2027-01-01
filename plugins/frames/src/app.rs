//! The program: puts the frame over the user's picture, wherever Norbanner
//! says it is, and opens the panel.

use std::{
    cell::RefCell,
    sync::Arc,
    time::{Duration, Instant},
};

use anyhow::Result;
use windows::{
    Win32::{
        Foundation::{
            COLORREF, CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND, LPARAM,
            LRESULT, POINT, RECT, WPARAM,
        },
        Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint},
        System::{
            Com::{COINIT_APARTMENTTHREADED, CoInitializeEx},
            LibraryLoader::GetModuleHandleW,
            Power::{
                GetSystemPowerStatus, POWERBROADCAST_SETTING, RegisterPowerSettingNotification,
                SYSTEM_POWER_STATUS, UnregisterPowerSettingNotification,
            },
            RemoteDesktop::{
                NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification,
                WTSUnRegisterSessionNotification,
            },
            SystemServices::GUID_CONSOLE_DISPLAY_STATE,
            Threading::{
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, CreateMutexW, CreateWaitableTimerExW,
                SetWaitableTimer, TIMER_ALL_ACCESS,
            },
        },
        UI::{
            HiDpi::{
                DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor, MDT_EFFECTIVE_DPI,
                SetProcessDpiAwarenessContext,
            },
            Input::KeyboardAndMouse::{
                GetAsyncKeyState, ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT,
                TrackMouseEvent, VK_DOWN, VK_ESCAPE, VK_LBUTTON, VK_LEFT, VK_RBUTTON, VK_RIGHT,
                VK_UP,
            },
            WindowsAndMessaging::*,
        },
    },
    core::{PCWSTR, w},
};

use crate::{
    bar::{self, Framed, Place},
    film::Film,
    frames::FRAMES,
    gpu::{Gpu, Layer, Scene},
    living::{Life, Pointer},
    log,
    marks::{self, Mark},
    painter::{LIVING_ROOM, Painter, What},
    panel::{Choice, Need, Panel, SHADOW, Trouble},
    pictures,
    settings::{self, Settings},
    steam::{self, News, Steam},
    theme::Theme,
};

const CLASS: PCWSTR = w!("NorbannerFrames");
const PANEL: PCWSTR = w!("NorbannerFramesPanel");
/// A second start asks the first one for its panel.
const WM_COME: u32 = WM_APP + 1;

/// How Norbanner says that the user opened it: otherwise it opens on its own,
/// with Windows, and the panel stays closed.
const ASKED: &str = "--panel";

/// Thirty pictures a second: they move slowly.
const EVERY: Duration = Duration::from_micros(33_333);
/// Between two looks at what there is, and with nothing to draw.
const LOOKS: Duration = Duration::from_millis(500);
const IDLE: Duration = Duration::from_millis(200);
/// Until Steam is asked again for a frame that did not come.
const AGAIN: Duration = Duration::from_secs(60);
/// How long the panel takes to come, in seconds.
const COMES: f32 = 0.12;
/// Where the time starts, and where it goes back to the start: counted
/// for days, it would no longer be exact.
const START: f64 = 6.0;
const END: f64 = 3600.0;
/// They fade out and in around that, in seconds.
const TURN: f64 = 0.4;
/// The panel's picture, in pixels.
const PICTURE: u32 = 256;

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

/// Runs with the program's state; None while it is already in use, as when
/// Windows sends a message in the middle of a call.
fn with<R>(run: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|app| app.try_borrow_mut().ok()?.as_mut().map(run))
}

/// All that lives in the graphics card, made again if it goes away.
struct Stage {
    // Before what they are made with.
    marks: Vec<Mark>,
    panel: Option<(Scene, Layer, Layer)>,
    painter: Painter,
    gpu: Gpu,
}

struct Open {
    panel: Panel,
    hwnd: HWND,
    since: Instant,
}

struct App {
    hwnd: HWND,
    stage: Option<Stage>,
    /// When to try the graphics card again.
    again: Instant,
    settings: Settings,
    open: Option<Open>,
    screens: Vec<HWND>,
    looked: Option<Instant>,
    /// What the bar was last told, and whether it understood.
    told: Option<(HWND, Framed)>,
    /// Who asks Steam, from the first time it is needed.
    steam: Option<Steam>,
    /// The chosen one of Steam's, by the name of its picture, and when to
    /// ask for it again while it has not come.
    film: Option<(String, Result<Arc<Film>, Instant>)>,
    trouble: Option<Trouble>,
    /// The one around the picture, when it is a living one.
    life: Option<(usize, Life)>,
    /// The mouse's button was down.
    down: bool,
    /// The frames' own time, in seconds.
    time: f64,
    /// It already went back to the start once.
    turned: bool,
    last: Instant,
    /// Windows' animations are off, or it saves battery.
    calm: bool,
    dark: bool,
    locked: bool,
}

pub fn run() -> Result<()> {
    // SAFETY: Plain calls at the start of the program; the mutex lives until
    // it ends.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _one = CreateMutexW(None, true, w!("Local\\NorbannerFrames"))?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if let Ok(other) = FindWindowW(CLASS, None) {
                // Only who has the user's attention may give it.
                let mut process = 0;
                GetWindowThreadProcessId(other, Some(&mut process));
                let _ = AllowSetForegroundWindow(process);
                PostMessageW(Some(other), WM_COME, WPARAM(0), LPARAM(0))?;
            }
            return Ok(());
        }
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    let hwnd = window()?;
    let kept = Settings::load();
    let first = kept.is_none();
    let settings = kept.unwrap_or_default();
    if first {
        settings.save();
    }
    APP.with(|app| *app.borrow_mut() = Some(App::new(hwnd, settings)));
    // The first time, or when it is the user who opens it.
    if first || std::env::args().any(|a| a == ASKED) {
        with(App::come);
    }
    // SAFETY: Our own window, on its thread; everything registered is undone
    // at the end.
    let ended = unsafe {
        let _ = WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);
        let screen = RegisterPowerSettingNotification(
            HANDLE(hwnd.0),
            &GUID_CONSOLE_DISPLAY_STATE,
            DEVICE_NOTIFY_WINDOW_HANDLE,
        );
        let ended = turns();
        if let Ok(screen) = screen {
            let _ = UnregisterPowerSettingNotification(screen);
        }
        let _ = WTSUnRegisterSessionNotification(hwnd);
        ended
    };
    let app = APP.with(|app| app.borrow_mut().take());
    if let Some(mut app) = app {
        app.leave();
    }
    // SAFETY: Our own window.
    unsafe {
        let _ = DestroyWindow(hwnd);
    }
    ended
}

/// Handles messages and draws until it is told to close.
fn turns() -> Result<()> {
    // SAFETY: A timer of our own, closed at the end; messages are handled as
    // Windows says to.
    unsafe {
        let timer = CreateWaitableTimerExW(
            None,
            None,
            CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
            TIMER_ALL_ACCESS.0,
        )?;
        let mut message = MSG::default();
        loop {
            while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                if message.message == WM_QUIT {
                    let _ = CloseHandle(timer);
                    return Ok(());
                }
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
            let wait = with(App::tick).unwrap_or(IDLE);
            let due = -i64::try_from(wait.as_nanos() / 100)
                .unwrap_or(500_000)
                .max(1);
            SetWaitableTimer(timer, &due, 0, None, None, false)?;
            MsgWaitForMultipleObjectsEx(Some(&[timer]), 1000, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
        }
    }
}

/// The program's own window, which never shows: it is told things.
fn window() -> Result<HWND> {
    // SAFETY: Classes and a window of our own.
    unsafe {
        let instance = GetModuleHandleW(None)?;
        for (name, procedure) in [
            (
                CLASS,
                procedure as unsafe extern "system" fn(_, _, _, _) -> _,
            ),
            (PANEL, on_panel),
            (marks::CLASS, procedure),
        ] {
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(procedure),
                hInstance: instance.into(),
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                hIcon: LoadIconW(Some(instance.into()), PCWSTR(1 as _)).unwrap_or_default(),
                lpszClassName: name,
                ..Default::default()
            });
        }
        Ok(CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            CLASS,
            w!("Norbanner frames"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance.into()),
            None,
        )?)
    }
}

unsafe extern "system" fn procedure(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_COME => {
            with(App::come);
        }
        WM_DISPLAYCHANGE | WM_SETTINGCHANGE => {
            with(|app| app.looked = None);
        }
        WM_WTSSESSION_CHANGE => {
            with(|app| match wparam.0 as u32 {
                WTS_SESSION_LOCK => app.locked = true,
                WTS_SESSION_UNLOCK => app.locked = false,
                _ => {}
            });
        }
        WM_POWERBROADCAST if wparam.0 as u32 == PBT_POWERSETTINGCHANGE => {
            // SAFETY: Windows hands the setting with this message.
            if let Some(setting) = unsafe { (lparam.0 as *const POWERBROADCAST_SETTING).as_ref() }
                && setting.PowerSetting == GUID_CONSOLE_DISPLAY_STATE
            {
                with(|app| app.dark = setting.Data[0] == 0);
            }
        }
        // SAFETY: Ends our own loop.
        WM_CLOSE => unsafe { PostQuitMessage(0) },
        // SAFETY: As above.
        WM_ENDSESSION if wparam.0 != 0 => unsafe { PostQuitMessage(0) },
        // SAFETY: Everything else is Windows' to handle.
        _ => return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
    LRESULT(0)
}

unsafe extern "system" fn on_panel(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let at = (
        i32::from(lparam.0 as i16),
        i32::from((lparam.0 >> 16) as i16),
    );
    let panel = |run: &mut dyn FnMut(&mut Panel) -> Option<Choice>| {
        let choice = with(|app| app.open.as_mut().and_then(|open| run(&mut open.panel)));
        if let Some(Some(choice)) = choice {
            chosen(choice);
        }
    };
    match message {
        WM_MOUSEMOVE => {
            panel(&mut |p| {
                p.pointer(Some(at));
                None
            });
            let mut leave = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            // SAFETY: Our own window.
            unsafe {
                let _ = TrackMouseEvent(&mut leave);
            }
        }
        // WM_MOUSELEAVE
        0x02a3 => panel(&mut |p| {
            p.pointer(None);
            None
        }),
        WM_LBUTTONDOWN => {
            // SAFETY: Our own window.
            unsafe { SetCapture(hwnd) };
            panel(&mut |p| {
                p.press(at);
                None
            });
        }
        WM_LBUTTONUP => {
            // SAFETY: Plain call.
            unsafe {
                let _ = ReleaseCapture();
            }
            panel(&mut |p| p.release(at));
        }
        WM_MOUSEWHEEL => {
            let down = (wparam.0 >> 16) as u16 as i16;
            if down != 0 {
                panel(&mut |p| p.turn(down < 0));
            }
        }
        WM_KEYDOWN => {
            let key = wparam.0 as u16;
            if key == VK_ESCAPE.0 {
                chosen(Choice::Close);
            }
            let steps = [(VK_LEFT, -1), (VK_RIGHT, 1), (VK_UP, -5), (VK_DOWN, 5)];
            if let Some((_, by)) = steps.into_iter().find(|(k, _)| k.0 == key) {
                panel(&mut |p| p.step(by));
            }
        }
        // A hand on what can be pressed.
        WM_SETCURSOR
            if with(|app| app.open.as_ref().is_some_and(|o| o.panel.offers())) == Some(true) =>
        {
            // SAFETY: Windows' own cursor.
            unsafe {
                SetCursor(LoadCursorW(None, IDC_HAND).ok());
            }
            return LRESULT(1);
        }
        // Something else has the user's attention.
        WM_ACTIVATE if wparam.0 & 0xffff == WA_INACTIVE as usize => chosen(Choice::Close),
        WM_CLOSE => chosen(Choice::Close),
        // SAFETY: Everything else is Windows' to handle.
        _ => return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
    LRESULT(0)
}

fn chosen(choice: Choice) {
    match choice {
        Choice::Changed => {
            with(App::changed);
        }
        Choice::Close => {
            // Out of the program's state first: closing a window sends
            // messages.
            let open = with(|app| {
                if let Some(stage) = &mut app.stage {
                    stage.panel = None;
                }
                app.open.take()
            });
            if let Some(Some(open)) = open {
                // SAFETY: Our own window.
                unsafe {
                    let _ = DestroyWindow(open.hwnd);
                }
            }
        }
    }
}

/// The work area around a point, and how large things are there.
fn area(at: Option<(f32, f32)>) -> (RECT, f32) {
    let at = at.map_or(POINT::default(), |(x, y)| POINT {
        x: x as i32,
        y: y as i32,
    });
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let (mut dpi, mut same) = (96, 96);
    // SAFETY: Out-pointers to locals.
    unsafe {
        let monitor = MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST);
        let _ = GetMonitorInfoW(monitor, &mut info);
        let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut same);
    }
    (info.rcWork, dpi as f32 / 96.0)
}

/// Where the panel goes: beside the picture, away from the nearest edge, or
/// in the middle when there is none.
fn beside(
    place: Option<Place>,
    screen: RECT,
    (width, height): (u32, u32),
    shadow: f32,
) -> (i32, i32) {
    let (w, h) = (width as f32, height as f32);
    let [l, t, r, b] = [screen.left, screen.top, screen.right, screen.bottom].map(|v| v as f32);
    let (mut x, mut y) = ((l + r - w) / 2.0, (t + b - h) / 2.0);
    if let Some(place) = place {
        let ((cx, cy), out) = (place.center, place.side * 0.8);
        (x, y) = (cx - w / 2.0, cy - h / 2.0);
        let edges = [cx - l, r - cx, cy - t, b - cy];
        let nearest = (0..4).min_by(|a, b| edges[*a].total_cmp(&edges[*b]));
        match nearest {
            Some(0) => x = cx + out - shadow,
            Some(1) => x = cx - out - w + shadow,
            Some(2) => y = cy + out - shadow,
            _ => y = cy - out - h + shadow,
        }
    }
    // Its shadow may go off the screen.
    let within =
        |v: f32, from: f32, to: f32, long: f32| v.min(to - long + shadow).max(from - shadow);
    (within(x, l, r, w) as i32, within(y, t, b, h) as i32)
}

impl Stage {
    fn new() -> Result<Self> {
        let gpu = Gpu::new()?;
        Ok(Self {
            marks: Vec::new(),
            panel: None,
            painter: Painter::new(&gpu)?,
            gpu,
        })
    }
}

impl App {
    fn new(hwnd: HWND, settings: Settings) -> Self {
        let now = Instant::now();
        Self {
            hwnd,
            stage: None,
            again: now,
            settings,
            open: None,
            screens: Vec::new(),
            looked: None,
            told: None,
            steam: None,
            film: None,
            trouble: None,
            life: None,
            down: false,
            time: START,
            turned: false,
            last: now,
            calm: false,
            dark: false,
            locked: false,
        }
    }

    /// The frame around the picture, if it has one and it is here.
    fn what(&self) -> Option<What> {
        if let Some(frame) = self.settings.frame() {
            return Some(What::Own(frame));
        }
        let item = self.settings.steam()?;
        match &self.film {
            Some((name, Ok(film))) if *name == item.moving => Some(What::Film(film.clone())),
            _ => None,
        }
    }

    /// Asks Steam for what is missing, and takes what came.
    fn shop(&mut self, now: Instant) {
        let chosen = self.settings.steam();
        match (chosen, &self.film) {
            (None, _) => self.film = None,
            (Some(item), Some((name, film)))
                if *name == item.moving && film.as_ref().err().is_none_or(|at| now < *at) => {}
            (Some(item), _) => {
                // On its way: no sooner than that, again.
                self.film = Some((item.moving.clone(), Err(now + AGAIN)));
                self.steam.get_or_insert_with(Steam::new).film(item.clone());
            }
        }
        if let Some(open) = &mut self.open {
            let lang = open.panel.lang;
            for need in open.panel.needs() {
                let steam = self.steam.get_or_insert_with(Steam::new);
                match need {
                    Need::Lot(from) => steam.lot(from, lang),
                    Need::Stills(page, items) => steam.stills(page, items.into_iter()),
                }
            }
        }
        while let Some(news) = self.steam.as_ref().and_then(Steam::news) {
            let panel = self.open.as_mut().map(|open| &mut open.panel);
            match (news, panel) {
                (News::Lot(lot), Some(panel)) => panel.lot(lot),
                (News::Still(name, film), Some(panel)) => panel.still(name, film),
                (News::Film(name, Some(film)), _) => {
                    if let Some((wanted, here)) = &mut self.film
                        && *wanted == name
                    {
                        *here = Ok(film);
                        // The bar is told at once.
                        self.looked = None;
                    }
                }
                _ => {}
            }
        }
        if let Some(open) = &mut self.open {
            let film = self.film.as_ref().and_then(|(_, film)| film.as_ref().ok());
            open.panel.film = film.cloned();
        }
    }

    /// Looks at what there is: the bars, and how the computer is.
    fn look(&mut self, now: Instant) {
        if self.looked.is_some_and(|at| now - at < LOOKS) {
            return;
        }
        self.looked = Some(now);
        self.screens = bar::screens();
        self.trouble = match bar::control() {
            None => {
                self.told = None;
                Some(Trouble::Closed)
            }
            Some(control) => {
                let framed = match self.what() {
                    None => Framed::No,
                    Some(what) if what.square() => Framed::Square,
                    Some(_) => Framed::Round,
                };
                let news = (control, framed);
                if self.told == Some(news) {
                    self.trouble.filter(|t| *t != Trouble::Closed)
                } else {
                    let knows = bar::tell(control, self.hwnd, news.1);
                    self.told = Some(news);
                    (!knows).then_some(Trouble::Older)
                }
            }
        };
        if let Some(stage) = &self.stage {
            let ours: Vec<HWND> = stage.marks.iter().map(|m| m.hwnd).collect();
            for mark in &stage.marks {
                mark.rise(&ours);
            }
        }
        let mut power = SYSTEM_POWER_STATUS::default();
        let mut moves = windows::core::BOOL::from(true);
        // SAFETY: Out-pointers to locals of the right types.
        unsafe {
            let _ = GetSystemPowerStatus(&mut power);
            let _ = SystemParametersInfoW(
                SPI_GETCLIENTAREAANIMATION,
                0,
                Some((&raw mut moves).cast()),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            );
        }
        self.calm = power.SystemStatusFlag == 1 || !moves.as_bool();
        if let Some(open) = &mut self.open {
            let theme = Theme::load();
            if theme != open.panel.theme || self.trouble != open.panel.trouble {
                open.panel.theme = theme;
                open.panel.trouble = self.trouble;
                open.panel.arrange();
            }
        }
    }

    /// Goes on, and says how long until the next time.
    fn tick(&mut self) -> Duration {
        let now = Instant::now();
        let gone = now.saturating_duration_since(self.last);
        let shows = self.open.is_some()
            || (self.stage.as_ref()).is_some_and(|s| s.marks.iter().any(Mark::shows));
        if shows && gone < EVERY.mul_f32(0.9) {
            return EVERY - gone;
        }
        if self.dark || self.locked {
            self.last = now;
            return LOOKS;
        }
        self.last = now;
        self.shop(now);
        self.look(now);
        // In the panel they always move: that is what it is for.
        let pace = if self.calm && self.open.is_none() {
            0.0
        } else {
            self.settings.pace()
        };
        self.time += gone.as_secs_f64().min(0.1) * pace;
        if self.time > END {
            (self.time, self.turned) = (START, true);
            self.life = None;
            if let Some(open) = &mut self.open {
                open.panel.renew();
            }
        }
        self.live(gone.as_secs_f64().min(0.1) * pace);
        match self.draw(now) {
            Ok(true) if pace > 0.0 || self.open.is_some() => EVERY
                .saturating_sub(now.elapsed())
                .max(Duration::from_millis(1)),
            Ok(_) => IDLE,
            Err(error) => {
                log(&format!("they cannot be drawn: {error:#}"));
                // The graphics card may have gone (a new driver): all again.
                self.stage = None;
                self.again = now + Duration::from_secs(2);
                LOOKS
            }
        }
    }

    /// The living ones go on.
    fn live(&mut self, d: f64) {
        if let Some(open) = &mut self.open {
            open.panel.live(d);
        }
        let frame = (self.settings.frame()).filter(|i| FRAMES[*i].group.lives());
        let Some(frame) = frame else {
            self.life = None;
            return;
        };
        let pointer = self.pointer();
        match &mut self.life {
            Some((of, life)) if *of == frame => life.go(d, pointer),
            _ => self.life = Life::new(FRAMES[frame].key).map(|life| (frame, life)),
        }
    }

    /// The mouse, when it is over the picture in the bar or around it.
    fn pointer(&mut self) -> Option<Pointer> {
        let mut at = POINT::default();
        // SAFETY: Looks at where the mouse is and at its main button.
        let pressed = unsafe {
            GetCursorPos(&mut at).ok()?;
            let main = if GetSystemMetrics(SM_SWAPBUTTON) != 0 {
                VK_RBUTTON
            } else {
                VK_LBUTTON
            };
            // It is down, or was since the last time.
            GetAsyncKeyState(i32::from(main.0)) as u16 & 0x8001 != 0
        };
        let touch = pressed && !self.down;
        self.down = pressed;
        let near = |place: Place| {
            let radius = place.side / 2.0;
            let x = (at.x as f32 + 0.5 - place.center.0) / radius;
            let y = (place.center.1 - at.y as f32 - 0.5) / radius;
            (x.hypot(y) < LIVING_ROOM).then(|| Pointer {
                at: (x, y),
                touch: touch && x.hypot(y) < 1.1,
            })
        };
        (self.screens.iter())
            .filter_map(|screen| bar::place(*screen))
            .find_map(near)
    }

    /// How solid they are: they fade as the time goes back to the start.
    fn solid(&self) -> f32 {
        let turn = (self.time - END + TURN) / TURN;
        let back = if self.turned {
            (self.time - START) / TURN
        } else {
            1.0
        };
        (1.0 - turn).min(back).clamp(0.0, 1.0) as f32
    }

    /// Draws all that shows. False when nothing does.
    fn draw(&mut self, now: Instant) -> Result<bool> {
        let what = self.what();
        let wanted: Vec<(HWND, Place)> = (self.screens.iter())
            .filter(|_| what.is_some())
            .filter_map(|&screen| Some((screen, bar::place(screen)?)))
            .collect();
        if self.stage.is_none() {
            if wanted.is_empty() && self.open.is_none() || now < self.again {
                return Ok(false);
            }
            self.stage = Some(Stage::new()?);
            if let Some(open) = &mut self.open {
                open.panel.stale = true;
            }
        }
        let (time, turn) = (self.time as f32, self.solid());
        let pose = self.life.as_ref().map(|(_, life)| life.pose());
        let Some(stage) = &mut self.stage else {
            return Ok(false);
        };
        let screens = &self.screens;
        stage.marks.retain(|m| screens.contains(&m.screen));
        for mark in &mut stage.marks {
            if !wanted.iter().any(|(screen, _)| *screen == mark.screen) {
                mark.hide();
            }
        }
        let mut changed = false;
        for (screen, mut place) in wanted.iter().copied() {
            let Some(what) = &what else {
                break;
            };
            place.solid *= turn;
            let at = (stage.marks.iter()).position(|m| m.screen == screen);
            let at = match at {
                Some(at) => at,
                None => {
                    stage.marks.push(Mark::new(&stage.gpu, screen)?);
                    stage.marks.len() - 1
                }
            };
            let (gpu, painter) = (&stage.gpu, &mut stage.painter);
            changed |= stage.marks[at].draw(gpu, painter, (what, pose), place, time)?;
        }
        if let Some(open) = &mut self.open {
            if stage.panel.is_none() {
                let scene = Scene::new(&stage.gpu, open.hwnd)?;
                let (ground, rings) = (scene.layer()?, scene.layer()?);
                stage.panel = Some((scene, ground, rings));
                open.panel.stale = true;
            }
            if let Some((scene, ground, rings)) = &mut stage.panel {
                let (gpu, painter, panel) = (&stage.gpu, &mut stage.painter, &mut open.panel);
                if panel.stale {
                    ground.draw(scene, panel.size(), |canvas| panel.draw(gpu, canvas))?;
                }
                // One new one each time: see `Painter::has`.
                let (mut all, mut new) = (panel.rings(), false);
                all.retain(|r| painter.has(&r.what) || !std::mem::replace(&mut new, true));
                rings.draw(scene, panel.size(), |canvas| {
                    painter.draw(gpu, canvas, &all, time)
                })?;
                let come = (now - open.since).as_secs_f32() / COMES;
                for layer in [ground, rings] {
                    layer.place((0, 0), come.clamp(0.0, 1.0))?;
                }
                changed = true;
            }
        }
        if changed {
            stage.gpu.show()?;
        }
        Ok(!wanted.is_empty() || self.open.is_some())
    }

    /// Opens the panel, or brings it to the front.
    fn come(&mut self) {
        self.looked = None;
        self.look(Instant::now());
        if self.open.is_none() {
            match self.show() {
                Ok(open) => self.open = Some(open),
                Err(error) => log(&format!("the panel does not open: {error:#}")),
            }
        }
        if let Some(open) = &self.open {
            // SAFETY: Our own window.
            unsafe {
                let _ = SetForegroundWindow(open.hwnd);
            }
        }
    }

    fn show(&self) -> Result<Open> {
        let place = self.screens.iter().find_map(|screen| bar::place(*screen));
        let (screen, mut scale) = area(place.map(|p| p.center));
        let mut panel = Panel::open(
            self.settings.clone(),
            settings::language(),
            Theme::load(),
            scale,
        );
        panel.trouble = self.trouble;
        // On a small screen, all of it still shows.
        let high = panel.size().1 as f32 - 2.0 * SHADOW * scale;
        let room = (screen.bottom - screen.top) as f32;
        if high > room {
            scale *= room / high;
            panel.scale = scale;
        }
        panel.picture = pictures::picture(PICTURE);
        panel.arrange();
        let size = panel.size();
        let (x, y) = beside(place, screen, size, SHADOW * scale);
        // SAFETY: A popup of our own class, destroyed when it closes.
        let hwnd = unsafe {
            let hwnd = CreateWindowExW(
                WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED,
                PANEL,
                w!("Norbanner frames"),
                WS_POPUP,
                x,
                y,
                size.0 as i32,
                size.1 as i32,
                None,
                None,
                Some(GetModuleHandleW(None)?.into()),
                None,
            )?;
            SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA)?;
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            hwnd
        };
        Ok(Open {
            panel,
            hwnd,
            since: Instant::now(),
        })
    }

    /// Something was chosen in the panel.
    fn changed(&mut self) {
        if let Some(open) = &self.open {
            self.settings = open.panel.settings.clone();
            self.settings.save();
            self.looked = None;
            steam::forget_others(self.settings.steam());
        }
    }

    /// The bar has its own ring back.
    fn leave(&mut self) {
        self.stage = None;
        if let Some(open) = self.open.take() {
            // SAFETY: Our own window.
            unsafe {
                let _ = DestroyWindow(open.hwnd);
            }
        }
        if let Some(control) = bar::control() {
            bar::tell(control, self.hwnd, Framed::No);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: RECT = RECT {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
    };

    #[test]
    fn the_panel_opens_beside_the_picture() {
        let size = (460, 580);
        let at = |x, y| {
            Some(Place {
                center: (x, y),
                side: 40.0,
                solid: 1.0,
            })
        };
        // On each edge, with the picture at its end.
        for (x, y) in [
            (28.0, 1040.0),
            (1892.0, 1040.0),
            (900.0, 28.0),
            (900.0, 1052.0),
        ] {
            let (px, py) = beside(at(x, y), SCREEN, size, 18.0);
            let (l, t) = (px as f32 + 18.0, py as f32 + 18.0);
            let (r, b) = (l + 460.0 - 36.0, t + 580.0 - 36.0);
            assert!(
                l >= -1.0 && t >= -1.0 && r <= 1921.0 && b <= 1081.0,
                "{x} {y}"
            );
            let covers = x + 24.0 > l && x - 24.0 < r && y + 24.0 > t && y - 24.0 < b;
            assert!(!covers, "over the picture at {x}, {y}");
        }
        assert_eq!(beside(None, SCREEN, size, 18.0), (730, 250));
    }
}
