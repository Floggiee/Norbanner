//! Window procedures and hooks only record what happened; the main loop
//! handles it afterwards. That keeps every handler free of re-entrancy:
//! Windows calls window procedures from inside many APIs the shell uses
//! (focusing, showing, resizing windows).

use std::{
    cell::RefCell,
    collections::VecDeque,
    time::{Duration, Instant},
};

#[cfg_attr(
    feature = "game-safe",
    expect(dead_code, reason = "hook-driven variants are omitted in game-safe builds")
)]
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    MouseMove {
        hwnd: isize,
        x: i32,
        y: i32,
    },
    MouseDown {
        hwnd: isize,
        x: i32,
        y: i32,
        right: bool,
    },
    MouseUp {
        hwnd: isize,
        x: i32,
        y: i32,
        right: bool,
    },
    Wheel {
        hwnd: isize,
        x: i32,
        y: i32,
        delta: i32,
    },
    CaptureLost {
        hwnd: isize,
    },
    MouseLeave {
        hwnd: isize,
    },
    Key {
        vk: u16,
        ctrl: bool,
        shift: bool,
        win: bool,
    },
    KeyUp {
        vk: u16,
    },
    Char(char),
    Deactivated {
        hwnd: isize,
    },
    Command(String),
    /// A service posted its message (see `app::WM_*`).
    Service(u32),
    SettingChange {
        action: u32,
        area: String,
    },
    DisplayChange,
    /// The screens were turned on or off.
    ScreensOn(bool),
    Timer(usize),
    /// The Windows key was tapped on its own.
    SuperTap,
    /// The custom Norbanner Super chord was tapped on its own.
    CustomSuperTap,
    /// The custom Norbanner Super chord went down or up.
    CustomSuperKey(bool),
    /// A `super+<key>` command shortcut fired while the custom Super chord was held.
    CustomSuperCommand(usize),
    /// Win+digit, if the settings say so: go to this desktop (0-based) while
    /// the Windows key is still held.
    Hop(usize),
    /// Ctrl+Win+digit: switch to this workspace (0-based).
    Workspace(usize),
    WorkspaceStep(i32),
    Notifications,
    /// Win+digit: the bar's app with that place (0-based); with Shift,
    /// another window of it.
    AppKey {
        index: usize,
        new: bool,
    },
    /// The Windows key went down or up.
    WinKey(bool),
    /// Win+Space: the next keyboard language (+1), or the previous (−1).
    LanguageKey(i32),
    /// A volume key the shell took from Windows: +1, −1, or 0 for mute.
    VolumeKey(i32),
    Hotkey(i32),
    Foreground,
    /// The mouse moved somewhere on the screen (raw input): time to look
    /// where the pointer is.
    PointerMoved,
    /// Files dragged from another program are over the dashboard, or left.
    FilesOver(bool),
    /// Files, a picture or text were let go on the dashboard.
    FilesDropped(crate::draft::Taken),
    /// Something dragged from another program is over a desktop window, at a
    /// point of it (its pixels); `None`: it left.
    DeskDragged {
        hwnd: isize,
        at: Option<(i32, i32)>,
    },
    /// It was let go there, and Windows takes it to the Desktop folder. The
    /// files it had, if they are files.
    DeskDropped {
        hwnd: isize,
        at: (i32, i32),
        files: Vec<std::path::PathBuf>,
    },
    WindowsChanged,
    /// The order of the windows on the screen changed.
    Reordered,
    TaskbarCreated,
    /// Time to see whether the graphics card is still there.
    CheckGpu,
    Quit,
}

impl Event {
    /// Identify slow callbacks without recording keys, titles or commands.
    fn timing_label(&self) -> (&'static str, usize) {
        match self {
            Self::Timer(id) => ("timer", *id),
            Self::Service(id) => ("service", *id as usize),
            Self::Foreground => ("foreground", 0),
            Self::Reordered => ("reorder", 0),
            Self::Workspace(_) | Self::WorkspaceStep(_) | Self::Hop(_) => ("workspace", 0),
            Self::MouseDown { .. } | Self::MouseUp { .. } | Self::AppKey { .. } => ("click", 0),
            Self::MouseMove { .. } | Self::PointerMoved | Self::Wheel { .. } => ("pointer", 0),
            Self::SettingChange { .. } | Self::DisplayChange => ("settings", 0),
            _ => ("other", 0),
        }
    }
}

thread_local! {
    static QUEUE: RefCell<VecDeque<Event>> = const { RefCell::new(VecDeque::new()) };
}

pub fn push(event: Event) {
    QUEUE.with(|q| {
        let mut q = q.borrow_mut();
        // Coalesce pointer motion: only the latest position matters.
        if let Event::MouseMove { hwnd, .. } = event
            && let Some(Event::MouseMove { hwnd: last, .. }) = q.back()
            && *last == hwnd
        {
            q.pop_back();
        }
        if matches!(
            event,
            Event::WindowsChanged | Event::Foreground | Event::Reordered
        ) && q.contains(&event)
        {
            return;
        }
        q.push_back(event);
    });
}

impl Event {
    /// What this is, if it is something the shell does by itself: one that
    /// takes long is worth a line in the log. None of these opens a menu.
    pub fn chore(&self) -> Option<&'static str> {
        Some(match self {
            Self::DisplayChange => "following the screens",
            Self::ScreensOn(_) => "waking up with the screens",
            Self::WindowsChanged | Self::Foreground | Self::Reordered => "looking at the windows",
            Self::PointerMoved => "following the pointer",
            Self::Timer(_) => "a timer",
            Self::SettingChange { .. } => "a changed setting of Windows",
            Self::TaskbarCreated => "File Explorer starting",
            _ => return None,
        })
    }
}

pub fn pop() -> Option<Event> {
    QUEUE.with(|q| q.borrow_mut().pop_front())
}

pub fn has_pending() -> bool {
    QUEUE.with(|q| !q.borrow().is_empty())
}

pub struct Batch {
    pub more: bool,
    pub slowest: (Duration, (&'static str, usize)),
}

/// Always make progress, then yield to the renderer. Handlers can enqueue
/// more events, so never hold a queue borrow while invoking one.
#[cfg(test)]
pub fn dispatch_for(budget: Duration, mut handle: impl FnMut(Event)) -> Batch {
    dispatch_until(budget, |event| {
        handle(event);
        true
    })
}

/// Dispatches queued events up to `budget`, stopping early if `handle` returns
/// `false` (e.g. `Event::Quit`).
pub fn dispatch_until(budget: Duration, mut handle: impl FnMut(Event) -> bool) -> Batch {
    let start = Instant::now();
    let mut slowest = (Duration::ZERO, ("none", 0));
    while let Some(event) = pop() {
        let label = event.timing_label();
        let at = Instant::now();
        let keep_going = handle(event);
        let done = Instant::now();
        if done - at > slowest.0 {
            slowest = (done - at, label);
        }
        if !keep_going || done - start >= budget {
            break;
        }
    }
    Batch {
        more: has_pending(),
        slowest,
    }
}

#[test]
fn a_busy_handler_yields_without_losing_or_reordering_input() {
    push(Event::Workspace(1));
    push(Event::Workspace(2));
    let batch = dispatch_for(Duration::ZERO, |event| {
        assert_eq!(event, Event::Workspace(1));
        push(Event::Foreground);
    });
    assert!(batch.more);
    assert_eq!(pop(), Some(Event::Workspace(2)));
    assert_eq!(pop(), Some(Event::Foreground));
    assert!(!dispatch_for(Duration::ZERO, |_| unreachable!()).more);
}
