//! Windows' Start menu, put out of sight while Norbanner's launcher takes
//! its place, and given back when the shell stops.
//!
//! Start is one window that Windows keeps, cloaked, between uses. Made fully
//! transparent and click-through (as the taskbar is), it shows nothing
//! whatever opens it. Nothing is saved to disk and no policy is changed: a
//! new sign-in, or Start's own restart, has it back as it was.
//!
//! Changing another program's window waits for that program, and Windows may
//! have Start suspended: it is always done from a thread of its own.

use std::{
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicBool, AtomicIsize, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

#[cfg(not(feature = "game-safe"))]
use windows::Win32::{
    Foundation::CloseHandle,
    System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        QueryFullProcessImageNameW,
    },
};
use windows::{
    Win32::{
        Foundation::{COLORREF, HWND},
        UI::WindowsAndMessaging::{
            FindWindowExW, GWL_EXSTYLE, GetClassNameW, GetLayeredWindowAttributes,
            GetWindowLongPtrW, GetWindowThreadProcessId, IsWindow, LWA_ALPHA,
            SetLayeredWindowAttributes, SetWindowLongPtrW, WS_EX_LAYERED, WS_EX_TRANSPARENT,
        },
    },
    core::w,
};
#[cfg(not(feature = "game-safe"))]
use windows::core::PWSTR;

#[cfg(not(feature = "game-safe"))]
const HOST: &str = "\\startmenuexperiencehost.exe";
const HIDDEN: isize = (WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0) as isize;
/// How long a shell that is closing waits for Start to be given back.
const PATIENCE: Duration = Duration::from_millis(1500);

/// Cached Start `HWND` + owning PID so repeated `needs_hiding()` checks do not
/// scan `CoreWindow`s or take ToolHelp snapshots on the UI thread.
static CACHED_START: AtomicIsize = AtomicIsize::new(0);
/// Desired hidden state serialized across the single coalesced worker.
static WANT_HIDDEN: AtomicBool = AtomicBool::new(false);
static START_LOCK: Mutex<()> = Mutex::new(());
static WORKER_TX: OnceLock<Option<mpsc::SyncSender<Option<mpsc::Sender<()>>>>> = OnceLock::new();

#[cfg(feature = "game-safe")]
fn start_host_pids() -> Vec<u32> {
    use windows::Win32::{
        Foundation::CloseHandle,
        System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
            TH32CS_SNAPPROCESS,
        },
    };
    const TARGET: &[u8] = b"startmenuexperiencehost.exe";
    let mut pids = Vec::new();
    // SAFETY: Read-only ToolHelp snapshot; closed before returning.
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return pids;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut more = Process32FirstW(snapshot, &raw mut entry).is_ok();
        while more {
            let end = entry
                .szExeFile
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(entry.szExeFile.len());
            let wide = &entry.szExeFile[..end];
            if wide.len() == TARGET.len()
                && wide
                    .iter()
                    .zip(TARGET)
                    .all(|(&w, &b)| w <= 0x7f && (w as u8).eq_ignore_ascii_case(&b))
            {
                pids.push(entry.th32ProcessID);
            }
            more = Process32NextW(snapshot, &raw mut entry).is_ok();
        }
        let _ = CloseHandle(snapshot);
    }
    pids
}

fn is_core_window(hwnd: HWND) -> bool {
    let mut class = [0u16; 32];
    // SAFETY: Read-only class lookup on a handle.
    let len = unsafe { GetClassNameW(hwnd, &mut class) }.max(0) as usize;
    // SAFETY: Static NUL-terminated wide string.
    unsafe { class[..len] == *w!("Windows.UI.Core.CoreWindow").as_wide() }
}

/// Start's window, once Windows has made it.
#[must_use]
pub fn window() -> Option<HWND> {
    let cached = CACHED_START.load(Ordering::Acquire);
    if cached != 0 {
        let hwnd = HWND(cached as *mut _);
        // SAFETY: Read-only window check; verifies HWND has not been reused.
        if unsafe { IsWindow(Some(hwnd)).as_bool() } && is_core_window(hwnd) {
            return Some(hwnd);
        }
        CACHED_START.store(0, Ordering::Release);
    }
    #[cfg(feature = "game-safe")]
    let host_pids = start_host_pids();
    #[cfg(feature = "game-safe")]
    if host_pids.is_empty() {
        return None;
    }
    let mut previous = None;
    // SAFETY: Read-only window lookups with valid static strings.
    while let Ok(hwnd) =
        unsafe { FindWindowExW(None, previous, w!("Windows.UI.Core.CoreWindow"), None) }
    {
        #[cfg(feature = "game-safe")]
        let matched = {
            let mut pid = 0u32;
            unsafe { GetWindowThreadProcessId(hwnd, Some(&raw mut pid)) };
            pid != 0 && host_pids.contains(&pid)
        };
        #[cfg(not(feature = "game-safe"))]
        let matched = is_start(hwnd);
        if matched {
            CACHED_START.store(hwnd.0 as isize, Ordering::Release);
            return Some(hwnd);
        }
        previous = Some(hwnd);
    }
    None
}

#[cfg(any(not(feature = "game-safe"), test))]
fn is_start(hwnd: HWND) -> bool {
    let mut pid = 0;
    // SAFETY: Read-only window PID query.
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&raw mut pid));
    }
    if pid == 0 {
        return false;
    }
    #[cfg(feature = "game-safe")]
    {
        crate::tracker::process_name_by_pid(pid)
            .is_some_and(|name| name.eq_ignore_ascii_case("startmenuexperiencehost.exe"))
    }
    #[cfg(not(feature = "game-safe"))]
    {
        let mut path = [0u16; 1024];
        let mut len = path.len() as u32;
        // SAFETY: Read-only queries; the handle is closed before returning.
        unsafe {
            let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
                return false;
            };
            let read = QueryFullProcessImageNameW(
                process,
                PROCESS_NAME_WIN32,
                PWSTR(path.as_mut_ptr()),
                &raw mut len,
            );
            let _ = CloseHandle(process);
            read.is_ok()
                && String::from_utf16_lossy(&path[..len as usize])
                    .to_lowercase()
                    .ends_with(HOST)
        }
    }
}

/// Whether `hwnd` shows nothing.
fn is_hidden(hwnd: HWND) -> bool {
    let (mut alpha, mut flags) = (255, Default::default());
    // SAFETY: Read-only queries; a window that is gone fails them.
    unsafe {
        GetWindowLongPtrW(hwnd, GWL_EXSTYLE) & HIDDEN == HIDDEN
            && GetLayeredWindowAttributes(hwnd, None, Some(&raw mut alpha), Some(&raw mut flags))
                .is_ok()
            && alpha == 0
            && flags.contains(LWA_ALPHA)
    }
}

fn change(hwnd: HWND, hide: bool) {
    // SAFETY: Style changes on another program's window, found just now; if
    // it is gone they do nothing.
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        if hide {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style | HIDDEN);
            if SetLayeredWindowAttributes(hwnd, COLORREF(0), 0, LWA_ALPHA).is_err() {
                // Never left there taking no clicks.
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style);
            }
        } else if style & HIDDEN != 0 {
            let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style & !HIDDEN);
        }
    }
}

fn apply_wanted() {
    let _guard = START_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let hide = WANT_HIDDEN.load(Ordering::Acquire);
    if let Some(hwnd) = window()
        && (!hide || !is_hidden(hwnd))
    {
        change(hwnd, hide);
    }
}

/// Changes Start on a single coalesced background thread so overlapping
/// `hide()` / `give_back()` calls never race or pile up threads.
fn work(hide: bool) -> mpsc::Receiver<()> {
    WANT_HIDDEN.store(hide, Ordering::Release);
    let (done, wait) = mpsc::channel();
    let tx = WORKER_TX.get_or_init(|| {
        let (send, recv) = mpsc::sync_channel::<Option<mpsc::Sender<()>>>(4);
        thread::Builder::new()
            .name("norbanner-start".into())
            .spawn(move || {
                while let Ok(first) = recv.recv() {
                    let mut waiters = Vec::new();
                    if let Some(w) = first {
                        waiters.push(w);
                    }
                    while let Ok(next) = recv.try_recv() {
                        if let Some(w) = next {
                            waiters.push(w);
                        }
                    }
                    apply_wanted();
                    for w in waiters {
                        let _ = w.send(());
                    }
                }
            })
            .ok()
            .map(|_| send)
    });
    if let Some(tx) = tx {
        let _ = tx.try_send(Some(done));
    } else {
        let _ = done.send(());
    }
    wait
}

/// Whether Windows made a Start that can still be seen.
#[must_use]
pub fn needs_hiding() -> bool {
    window().is_some_and(|hwnd| !is_hidden(hwnd))
}

/// Puts Start out of sight. It can be asked again at any time.
pub fn hide() {
    drop(work(true));
}

/// Gives Start back as Windows had it, waiting for it a moment: for a shell
/// that is closing, and for its watchdog.
pub fn give_back() {
    let _ = work(false).recv_timeout(PATIENCE);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_that_is_not_start_is_left_alone() {
        assert!(!is_start(HWND::default()));
        assert!(!is_hidden(HWND::default()));
    }

    /// `cargo test -p norbanner-shell -- --ignored start_goes`: with the
    /// shell closed or not, Start ends as it was.
    #[test]
    #[ignore = "Changes the user's Start menu for a moment"]
    fn start_goes_and_comes_back() {
        let Some(hwnd) = window() else {
            panic!("Start has no window");
        };
        let style = || unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) };
        let (before, was) = (style(), is_hidden(hwnd));
        assert!(work(true).recv_timeout(PATIENCE).is_ok());
        assert!(is_hidden(hwnd) && !needs_hiding());
        if !was {
            give_back();
            assert_eq!(style(), before);
        }
    }
}
