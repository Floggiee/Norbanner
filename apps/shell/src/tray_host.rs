//! The notification area's icons, received the way a taskbar receives them,
//! so the background apps bubble can press them.
//!
//! An app shows a tray icon with `Shell_NotifyIcon`, which sends a
//! `WM_COPYDATA` to the first window of class `Shell_TrayWnd`. The shell
//! keeps a hidden window of that class in front of Explorer's, as other
//! taskbars do: it notes each icon (its window, id, callback message and
//! version) and passes every message on to Explorer, so Windows' own tray
//! keeps working and takes over again when the shell exits. Knowing the
//! callback, the bubble sends an app the same clicks Explorer would.
//!
//! Without this, an app whose window only opens from its tray icon (a
//! sound card's control panel inside `rundll32.exe`) could not be opened
//! at all: starting its program again does nothing.

use std::{
    ffi::c_void,
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicIsize, AtomicU32, AtomicU64, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use norbanner_shell::taskbar;
use windows::{
    Win32::{
        Foundation::{CloseHandle, HANDLE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        System::{
            Com::CoTaskMemFree,
            DataExchange::COPYDATASTRUCT,
            Diagnostics::Debug::ReadProcessMemory,
            LibraryLoader::GetModuleHandleW,
            Memory::{
                MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE, VirtualAllocEx, VirtualFreeEx,
            },
            Threading::{
                IsWow64Process, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
                PROCESS_VM_OPERATION, PROCESS_VM_READ, QueryFullProcessImageNameW,
            },
        },
        UI::{
            Shell::{
                KF_FLAG_DEFAULT, SHAllocShared, SHFreeShared, SHGetKnownFolderPath, SHLockShared,
                SHUnlockShared,
            },
            WindowsAndMessaging::{
                AllowSetForegroundWindow, ChangeWindowMessageFilterEx, CopyIcon, CreateWindowExW,
                DefWindowProcW, DestroyIcon, DestroyWindow, FindWindowExW, FindWindowW,
                GetCursorPos, GetWindowThreadProcessId, HICON, HWND_BROADCAST, HWND_TOPMOST,
                IsWindow, MSGFLT_ALLOW, PostMessageW, RegisterClassW, RegisterWindowMessageW,
                SMTO_ABORTIFHUNG, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SendMessageTimeoutW,
                SendNotifyMessageW, SetForegroundWindow, SetWindowPos, WM_COMMAND, WM_CONTEXTMENU,
                WM_COPYDATA, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_RBUTTONDOWN,
                WM_RBUTTONUP, WM_USER, WNDCLASSW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
            },
        },
    },
    core::{BOOL, GUID, PWSTR, w},
};

/// `dwData` of an `SHAppBarMessage` `WM_COPYDATA` message.
const APPBAR_DATA: usize = 0;
/// `dwData` of a `Shell_NotifyIcon` message.
const TRAY_DATA: usize = 1;
/// What starts a `Shell_NotifyIcon` message's data.
const SIGNATURE: u32 = 0x3475_3423;
const NIM_ADD: u32 = 0;
const NIM_MODIFY: u32 = 1;
const NIM_DELETE: u32 = 2;
const NIM_SETVERSION: u32 = 4;
const NIF_MESSAGE: u32 = 0x01;
const NIF_ICON: u32 = 0x02;
const NIF_TIP: u32 = 0x04;
const NIF_STATE: u32 = 0x08;
const NIF_INFO: u32 = 0x10;
const NIF_GUID: u32 = 0x20;
const NIS_HIDDEN: u32 = 0x01;
/// Toolbar messages used to inspect Windows 10 Explorer's notification area.
const TB_GETBUTTON: u32 = 0x0417;
const TB_BUTTONCOUNT: u32 = 0x0418;
const TBSTATE_HIDDEN: u8 = 0x08;
/// Defensive upper bound on Explorer toolbar buttons read in a single pass.
const MAX_TOOLBAR_BUTTONS: usize = 256;
/// Fixed header size of Explorer's 64-bit `TRAYDATA` struct before `szExePath`.
const EXPLORER_TRAYDATA_HEADER: usize = 48;
/// Windows 2000 `NOTIFYICON_VERSION`: context menu uses `WM_CONTEXTMENU`.
const VERSION_3: u32 = 3;
/// From `NOTIFYICON_VERSION_4` on, callbacks carry the icon's id in the
/// high word and the anchor point in `wParam`.
const VERSION_4: u32 = 4;
/// A click or Enter on a version 3+ icon.
const NIN_SELECT: u32 = WM_USER;
/// Minimum interval between manual `TaskbarCreated` re-broadcasts.
const ANNOUNCE_COOLDOWN_MS: u64 = 4_000;

/// `NOTIFYICONDATAW` as it travels between processes: handles are 32 bits.
#[repr(C)]
#[derive(Clone, Copy)]
struct IconData {
    size: u32,
    hwnd: u32,
    id: u32,
    flags: u32,
    callback: u32,
    icon: u32,
    tip: [u16; 128],
    state: u32,
    state_mask: u32,
    info: [u16; 256],
    version: u32,
    info_title: [u16; 64],
    info_flags: u32,
    guid: GUID,
    balloon_icon: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct TrayData {
    signature: u32,
    message: u32,
    icon: IconData,
}

/// An icon in the notification area.
struct Icon {
    hwnd: isize,
    id: u32,
    guid: Option<GUID>,
    callback: u32,
    version: u32,
    hidden: bool,
    /// Our copy of its picture (destroyed with it).
    picture: isize,
    pid: u32,
    /// The program that shows it.
    path: String,
}

impl Icon {
    #[cfg(test)]
    fn is(&self, data: &IconData) -> bool {
        match (self.guid, guid_of(data)) {
            (Some(mine), Some(theirs)) => mine == theirs,
            (None, None) => self.hwnd == data.hwnd as isize && self.id == data.id,
            (Some(_), None) => self.hwnd == data.hwnd as isize && self.id == data.id,
            (None, Some(_)) => false,
        }
    }

    fn release(&mut self) {
        if self.picture != 0 {
            // SAFETY: Our own copy of the icon obtained via `CopyIcon`.
            unsafe {
                let _ = DestroyIcon(HICON(self.picture as *mut _));
            }
            self.picture = 0;
        }
    }
}

impl Drop for Icon {
    fn drop(&mut self) {
        self.release();
    }
}

/// Owned `HICON` copy destroyed automatically on drop so decoding off-lock
/// can never leak a GDI handle.
struct OwnedIcon(isize);

impl OwnedIcon {
    /// Transfers ownership of the raw `HICON` handle out without destroying it.
    fn into_raw(mut self) -> isize {
        let raw = self.0;
        self.0 = 0;
        raw
    }
}

impl Drop for OwnedIcon {
    fn drop(&mut self) {
        if self.0 != 0 {
            // SAFETY: `self.0` is an `HICON` cloned via `CopyIcon`.
            unsafe {
                let _ = DestroyIcon(HICON(self.0 as *mut _));
            }
            self.0 = 0;
        }
    }
}

/// Snapshot of an icon's addressing fields copied out under lock before any
/// Win32 message or focus call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct TargetIcon {
    hwnd: isize,
    id: u32,
    callback: u32,
    version: u32,
    pid: u32,
}

static ICONS: Mutex<Vec<Icon>> = Mutex::new(Vec::new());
/// Monotonic counter bumped whenever `ICONS` meaningfully changes (add,
/// visible/icon/callback/version update, delete, or dead-window sweep).
static REVISION: AtomicU64 = AtomicU64::new(1);
/// Shell control window and message posted asynchronously when `REVISION`
/// advances, waking the UI thread without polling.
static NOTIFY_HWND: AtomicIsize = AtomicIsize::new(0);
static NOTIFY_MSG: AtomicU32 = AtomicU32::new(0);
/// When the shell last asked apps to show their icons again (ms since the
/// epoch): that `TaskbarCreated` is its own, not Explorer restarting.
static ANNOUNCED: AtomicU64 = AtomicU64::new(0);
/// Tracks whether `Shell_TrayWnd` precedence is currently lost so warnings
/// are emitted once on transition rather than every second.
static PRECEDENCE_LOST: AtomicBool = AtomicBool::new(false);
/// Set whenever Explorer may hold newer tray state than `ICONS` (e.g. brief
/// `Shell_TrayWnd` Z-order race, unknown `NIM_MODIFY` without `NIF_MESSAGE`,
/// or elevated process whose path could not be queried directly).
static NEEDS_EXPLORER_SYNC: AtomicBool = AtomicBool::new(false);
/// Coalesces background Explorer toolbar scans so at most one runs at a time.
static EXPLORER_SYNCING: AtomicBool = AtomicBool::new(false);
/// Tracks the last `(hwnd, id)` whose context menu was opened so programs with
/// multiple tray icons (such as two OneDrive accounts) cycle through all of them.
static LAST_MENU: Mutex<Option<(isize, u32)>> = Mutex::new(None);

/// Current tray-icon revision; changes whenever icons are added, modified,
/// removed or pruned.
pub fn revision() -> u64 {
    REVISION.load(Ordering::Acquire)
}

/// Bumps the revision counter and notifies the shell asynchronously. Must
/// never be called while holding `ICONS`.
fn bump_revision() {
    REVISION.fetch_add(1, Ordering::Release);
    let target = NOTIFY_HWND.load(Ordering::Acquire);
    let msg = NOTIFY_MSG.load(Ordering::Relaxed);
    if target != 0 && msg != 0 {
        // SAFETY: Posts a dataless notification to our own control window.
        unsafe {
            let _ = PostMessageW(Some(HWND(target as *mut _)), msg, WPARAM(0), LPARAM(0));
        }
    }
}

fn is_window_alive(hwnd: isize) -> bool {
    if hwnd == 0 {
        return false;
    }
    // SAFETY: Read-only window validity check.
    unsafe { IsWindow(Some(HWND(hwnd as *mut _))) }.as_bool()
}

/// Locates an existing icon matching `nid`. When `nid` carries `NIF_GUID`,
/// only GUID equality matches; otherwise `(hwnd, id)` matches without
/// letting a plain `NIM_ADD` clobber a distinct GUID-keyed icon.
fn find_icon_index(icons: &[Icon], nid: &IconData, adding: bool) -> Option<usize> {
    if let Some(guid) = guid_of(nid) {
        return icons.iter().position(|icon| icon.guid == Some(guid));
    }
    let hwnd = nid.hwnd as isize;
    if let Some(idx) = icons
        .iter()
        .position(|icon| icon.guid.is_none() && icon.hwnd == hwnd && icon.id == nid.id)
    {
        return Some(idx);
    }
    if adding {
        return None;
    }
    icons
        .iter()
        .position(|icon| icon.hwnd == hwnd && icon.id == nid.id)
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64)
}

fn guid_of(data: &IconData) -> Option<GUID> {
    (data.flags & NIF_GUID != 0 && data.guid != GUID::zeroed()).then_some(data.guid)
}

fn program_of(pid: u32) -> String {
    // SAFETY: Queries another process's image name with a limited handle,
    // closed before returning; the buffer has the size passed.
    unsafe {
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return String::new();
        };
        let mut buffer = [0u16; 1024];
        let mut len = buffer.len() as u32;
        let ok = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &raw mut len,
        )
        .is_ok();
        let _ = CloseHandle(process);
        if ok {
            String::from_utf16_lossy(&buffer[..len as usize])
        } else {
            String::new()
        }
    }
}

/// Reads a `Shell_NotifyIcon` message out of `bytes`; data from older
/// Windows is shorter, and what it lacks reads as zero.
fn parse(bytes: &[u8]) -> Option<TrayData> {
    if bytes.len() < 8 + 24 {
        return None;
    }
    let mut data = TrayData {
        signature: 0,
        message: 0,
        icon: IconData {
            size: 0,
            hwnd: 0,
            id: 0,
            flags: 0,
            callback: 0,
            icon: 0,
            tip: [0; 128],
            state: 0,
            state_mask: 0,
            info: [0; 256],
            version: 0,
            info_title: [0; 64],
            info_flags: 0,
            guid: GUID::zeroed(),
            balloon_icon: 0,
        },
    };
    let len = bytes.len().min(size_of::<TrayData>());
    // SAFETY: Copies at most the struct's size into a plain-data struct
    // whose every bit pattern is valid.
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), (&raw mut data).cast::<u8>(), len);
    }
    (data.signature == SIGNATURE).then_some(data)
}

/// Applies one `Shell_NotifyIcon` message; returns whether it succeeded.
fn apply(data: &TrayData) -> bool {
    let nid = &data.icon;
    let (ok, changed, diagnostic) = {
        let Ok(mut icons) = ICONS.lock() else {
            return false;
        };
        match data.message {
            NIM_ADD => {
                let prev_version = find_icon_index(&icons, nid, true)
                    .map(|i| icons.remove(i).version)
                    .unwrap_or(0);
                let mut icon = new_icon(nid);
                if icon.version == 0 && prev_version >= VERSION_3 {
                    icon.version = prev_version;
                }
                if icon.path.is_empty() && icon.hwnd != 0 {
                    NEEDS_EXPLORER_SYNC.store(true, Ordering::Release);
                }
                let note = (!icon.path.is_empty()).then(|| {
                    format!(
                        "tray: + {} (id={}, cb=0x{:x}, v={}, hidden={})",
                        icon.path, icon.id, icon.callback, icon.version, icon.hidden
                    )
                });
                icons.push(icon);
                (true, true, note)
            }
            NIM_MODIFY => match find_icon_index(&icons, nid, false) {
                Some(i) => {
                    let was_hidden = icons[i].hidden;
                    let changed = modify(&mut icons[i], nid);
                    let note =
                        (was_hidden != icons[i].hidden && !icons[i].path.is_empty()).then(|| {
                            let state = if icons[i].hidden { "hide" } else { "show" };
                            format!("tray: {state} {} (id={})", icons[i].path, icons[i].id)
                        });
                    (true, changed, note)
                }
                // An icon added before the shell started: most apps update
                // theirs now and then, and a change that names its callback
                // tells all the shell needs.
                None if nid.flags & NIF_MESSAGE != 0 && nid.hwnd != 0 => {
                    let icon = new_icon(nid);
                    if icon.path.is_empty() {
                        NEEDS_EXPLORER_SYNC.store(true, Ordering::Release);
                    }
                    let note = (!icon.path.is_empty()).then(|| {
                        format!(
                            "tray: ~ {} (discovered, id={}, cb=0x{:x}, v={}, hidden={})",
                            icon.path, icon.id, icon.callback, icon.version, icon.hidden
                        )
                    });
                    icons.push(icon);
                    (false, true, note)
                }
                // Unknown icon updating tooltip/icon/state without `NIF_MESSAGE`:
                // flag an Explorer toolbar sync so we import its full record.
                None if nid.hwnd != 0 => {
                    NEEDS_EXPLORER_SYNC.store(true, Ordering::Release);
                    (false, false, None)
                }
                None => (false, false, None),
            },
            NIM_DELETE => match find_icon_index(&icons, nid, false) {
                Some(i) => {
                    let removed = icons.remove(i);
                    let note = (!removed.path.is_empty())
                        .then(|| format!("tray: - {} (id={})", removed.path, removed.id));
                    (true, true, note)
                }
                None => (false, false, None),
            },
            NIM_SETVERSION => match find_icon_index(&icons, nid, false) {
                Some(i) => {
                    let prev = icons[i].version;
                    let changed = prev != nid.version;
                    icons[i].version = nid.version;
                    let note = (!icons[i].path.is_empty()).then(|| {
                        format!(
                            "tray: ver {} (id={}, v={} -> {})",
                            icons[i].path, icons[i].id, prev, nid.version
                        )
                    });
                    (true, changed, note)
                }
                None => (false, false, None),
            },
            // NIM_SETFOCUS and anything newer: nothing to keep.
            _ => (true, false, None),
        }
    };
    if let Some(line) = diagnostic {
        norbanner_shell::log::line(&line);
    }
    if changed {
        bump_revision();
    }
    ok
}

/// Extracts a valid protocol version (`NOTIFYICON_VERSION` or
/// `NOTIFYICON_VERSION_4`) from a non-balloon `NOTIFYICONDATA` packet.
///
/// `uVersion` shares a C union with `uTimeout` (used when `NIF_INFO` is set),
/// so balloon packets are ignored; Qt 6's `initNotifyIconData` sets
/// `uVersion = 4` on every `NIM_ADD`/`NIM_MODIFY` without `NIF_INFO`.
fn inferred_version(nid: &IconData) -> Option<u32> {
    if nid.flags & NIF_INFO != 0 {
        return None;
    }
    (nid.version == VERSION_3 || nid.version == VERSION_4).then_some(nid.version)
}

fn new_icon(nid: &IconData) -> Icon {
    let mut pid = 0;
    // SAFETY: Read-only query on the app's window.
    unsafe {
        GetWindowThreadProcessId(HWND(nid.hwnd as isize as *mut _), Some(&raw mut pid));
    }
    let mut icon = Icon {
        hwnd: nid.hwnd as isize,
        id: nid.id,
        guid: guid_of(nid),
        callback: 0,
        version: inferred_version(nid).unwrap_or(0),
        hidden: false,
        picture: 0,
        pid,
        path: program_of(pid),
    };
    let _ = modify(&mut icon, nid);
    icon
}

/// Applies `nid` updates to `icon`. Returns whether any state that affects
/// the tray bubble or callback dispatch changed (tooltip-only updates return
/// false so noisy apps do not trigger needless bubble refreshes).
fn modify(icon: &mut Icon, nid: &IconData) -> bool {
    let mut changed = false;
    if nid.flags & NIF_MESSAGE != 0 && icon.callback != nid.callback {
        icon.callback = nid.callback;
        changed = true;
    }
    if icon.version == 0
        && let Some(version) = inferred_version(nid)
    {
        icon.version = version;
        changed = true;
    }
    if let Some(guid) = guid_of(nid)
        && icon.guid != Some(guid)
    {
        icon.guid = Some(guid);
        changed = true;
    }
    if nid.flags & NIF_ICON != 0 {
        icon.release();
        if nid.icon != 0 {
            // SAFETY: Icons are shared between processes of a session;
            // the copy is ours to destroy.
            icon.picture = unsafe { CopyIcon(HICON(nid.icon as isize as *mut _)) }
                .map_or(0, |copy| copy.0 as isize);
        }
        changed = true;
    }
    if nid.flags & NIF_STATE != 0 && nid.state_mask & NIS_HIDDEN != 0 {
        let hidden = nid.state & NIS_HIDDEN != 0;
        if icon.hidden != hidden {
            icon.hidden = hidden;
            changed = true;
        }
    }
    // The tooltip is not needed: the bubble names apps from the process/registry.
    let _ = NIF_TIP;
    changed
}

/// `APPBARDATA` as `SHAppBarMessage` packs it over `WM_COPYDATA` (`hWnd` is 32 bits).
#[repr(C)]
#[derive(Clone, Copy)]
struct AppBarData64 {
    cb_size: u32,
    hwnd: u32,
    callback: u32,
    edge: u32,
    rc: RECT,
    lparam: usize,
}

/// `APPBARMSGDATAV3` sent by 64-bit `SHAppBarMessage` (`cbData == 64`).
#[repr(C)]
#[derive(Clone, Copy)]
struct AppBarMsgData64 {
    abd: AppBarData64,
    message: u32,
    _pad0: u32,
    shared_memory: usize,
    source_pid: u32,
    _pad1: u32,
}

/// `APPBARDATA` as a 32-bit caller packs it over `WM_COPYDATA`.
#[repr(C)]
#[derive(Clone, Copy)]
struct AppBarData32 {
    cb_size: u32,
    hwnd: u32,
    callback: u32,
    edge: u32,
    rc: RECT,
    lparam: u32,
}

/// `APPBARMSGDATA` sent by 32-bit `SHAppBarMessage` (`cbData == 48`).
#[repr(C)]
#[derive(Clone, Copy)]
struct AppBarMsgData32 {
    abd: AppBarData32,
    message: u32,
    shared_memory: u32,
    source_pid: u32,
}

/// Copies `size` bytes from `src` (in `src_pid`) into a fresh shared-memory
/// block in `dst_pid`.
fn clone_shared_into(src: HANDLE, src_pid: u32, size: u32, dst_pid: u32) -> Option<HANDLE> {
    // SAFETY: `src` is a shared-memory handle valid in `src_pid`; unlocked before returning.
    unsafe {
        let ptr = SHLockShared(src, src_pid);
        if ptr.is_null() {
            return None;
        }
        let cloned = SHAllocShared(Some(ptr), size, dst_pid);
        let _ = SHUnlockShared(ptr);
        (!cloned.is_invalid()).then_some(cloned)
    }
}

/// Copies `size` bytes back from `src` (in `src_pid`) to `dst` (in `dst_pid`).
fn copy_shared_back(src: HANDLE, src_pid: u32, dst: HANDLE, dst_pid: u32, size: u32) {
    // SAFETY: Both handles belong to their stated processes and hold at least `size` bytes.
    unsafe {
        let src_ptr = SHLockShared(src, src_pid);
        let dst_ptr = SHLockShared(dst, dst_pid);
        if !src_ptr.is_null() && !dst_ptr.is_null() {
            std::ptr::copy_nonoverlapping(
                src_ptr.cast::<u8>(),
                dst_ptr.cast::<u8>(),
                size as usize,
            );
        }
        if !dst_ptr.is_null() {
            let _ = SHUnlockShared(dst_ptr);
        }
        if !src_ptr.is_null() {
            let _ = SHUnlockShared(src_ptr);
        }
    }
}

/// Sends `message` to `target` with a timeout so a hung taskbar never stalls the shell.
fn forward_raw(target: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
    let mut result = 0usize;
    // SAFETY: For WM_COPYDATA `lparam` points to the data being handled,
    // which Windows copies again for Explorer; other forwarded messages
    // carry plain numbers.
    let sent = unsafe {
        SendMessageTimeoutW(
            target,
            message,
            wparam,
            lparam,
            SMTO_ABORTIFHUNG,
            2000,
            Some(&raw mut result),
        )
    };
    (sent.0 != 0).then_some(LRESULT(result as isize))
}

/// Sends `message` on to Explorer's taskbar; its answer, if it gave one.
fn forward(message: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
    let explorer = taskbar::explorer_tray()?;
    forward_raw(explorer, message, wparam, lparam)
}

/// Re-homes `SHAppBarMessage`'s shared memory from the host's process into
/// Explorer's process before forwarding, then copies Explorer's reply back.
///
/// `SHAppBarMessage` allocates `hSharedMemory` in the process of whichever
/// `Shell_TrayWnd` it found first (this host), whereas Explorer expects the
/// handle to live in its own process (`dwSourceProcessId`); forwarding the raw
/// handle caused `ABM_QUERYPOS`/`ABM_SETPOS` to fail silently.
fn forward_appbar_shared(
    explorer: HWND,
    explorer_pid: u32,
    wparam: WPARAM,
    orig_mem: usize,
    orig_pid: u32,
    abd_size: u32,
    build_copy: impl FnOnce(usize) -> COPYDATASTRUCT,
) -> Option<LRESULT> {
    if orig_mem == 0 {
        let copy = build_copy(0);
        return forward_raw(
            explorer,
            WM_COPYDATA,
            wparam,
            LPARAM(std::ptr::from_ref(&copy) as isize),
        );
    }
    let orig_handle = HANDLE(orig_mem as *mut _);
    let new_handle = clone_shared_into(orig_handle, orig_pid, abd_size, explorer_pid)?;
    let copy = build_copy(new_handle.0 as usize);
    let answer = forward_raw(
        explorer,
        WM_COPYDATA,
        wparam,
        LPARAM(std::ptr::from_ref(&copy) as isize),
    );
    copy_shared_back(new_handle, explorer_pid, orig_handle, orig_pid, abd_size);
    // SAFETY: `new_handle` was created in `explorer_pid` by `clone_shared_into`.
    unsafe {
        let _ = SHFreeShared(new_handle, explorer_pid);
    }
    answer
}

fn forward_appbar(wparam: WPARAM, copy: &COPYDATASTRUCT) -> Option<LRESULT> {
    let explorer = taskbar::explorer_tray()?;
    let mut explorer_pid = 0u32;
    // SAFETY: Read-only query on Explorer's taskbar window.
    unsafe {
        GetWindowThreadProcessId(explorer, Some(&raw mut explorer_pid));
    }
    let fallback = || {
        forward_raw(
            explorer,
            WM_COPYDATA,
            wparam,
            LPARAM(std::ptr::from_ref(copy) as isize),
        )
    };
    if explorer_pid == 0 || copy.lpData.is_null() {
        return fallback();
    }
    let size = copy.cbData as usize;
    if size == size_of::<AppBarMsgData64>() {
        // SAFETY: `copy.cbData` equals `size_of::<AppBarMsgData64>()`.
        let mut msg = unsafe { std::ptr::read_unaligned(copy.lpData.cast::<AppBarMsgData64>()) };
        let answer = forward_appbar_shared(
            explorer,
            explorer_pid,
            wparam,
            msg.shared_memory,
            msg.source_pid,
            size_of::<AppBarData64>() as u32,
            |new_mem| {
                msg.shared_memory = new_mem;
                msg.source_pid = explorer_pid;
                COPYDATASTRUCT {
                    dwData: APPBAR_DATA,
                    cbData: size_of::<AppBarMsgData64>() as u32,
                    lpData: (&raw mut msg).cast(),
                }
            },
        );
        return answer.or_else(fallback);
    }
    if size == size_of::<AppBarMsgData32>() {
        // SAFETY: `copy.cbData` equals `size_of::<AppBarMsgData32>()`.
        let mut msg = unsafe { std::ptr::read_unaligned(copy.lpData.cast::<AppBarMsgData32>()) };
        let answer = forward_appbar_shared(
            explorer,
            explorer_pid,
            wparam,
            msg.shared_memory as usize,
            msg.source_pid,
            size_of::<AppBarData32>() as u32,
            |new_mem| {
                msg.shared_memory = new_mem as u32;
                msg.source_pid = explorer_pid;
                COPYDATASTRUCT {
                    dwData: APPBAR_DATA,
                    cbData: size_of::<AppBarMsgData32>() as u32,
                    lpData: (&raw mut msg).cast(),
                }
            },
        );
        return answer.or_else(fallback);
    }
    fallback()
}

unsafe extern "system" fn host_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_COPYDATA => {
            // SAFETY: For WM_COPYDATA, lparam points to a COPYDATASTRUCT
            // valid while the message is handled.
            let copy = unsafe { (lparam.0 as *const COPYDATASTRUCT).as_ref() };
            if let Some(copy) = copy.filter(|copy| copy.dwData == APPBAR_DATA) {
                return forward_appbar(wparam, copy).unwrap_or(LRESULT(0));
            }
            let ours = copy
                .filter(|copy| copy.dwData == TRAY_DATA)
                .and_then(|copy| {
                    if copy.lpData.is_null() {
                        return None;
                    }
                    // SAFETY: As above; `cbData` bytes at `lpData`.
                    let bytes = unsafe {
                        std::slice::from_raw_parts(copy.lpData.cast::<u8>(), copy.cbData as usize)
                    };
                    parse(bytes).map(|data| apply(&data))
                });
            let explorer = forward(msg, wparam, lparam);
            match ours {
                // An icon message: it worked if it worked here or there.
                Some(ok) => LRESULT(isize::from(ok || explorer.is_some_and(|r| r.0 != 0))),
                // Icon queries and anything else: Explorer's answer.
                None => explorer.unwrap_or(LRESULT(0)),
            }
        }
        // Commands some programs send the taskbar (minimize all…).
        m if m == WM_COMMAND || (WM_USER..0x8000).contains(&m) => {
            forward(msg, wparam, lparam).unwrap_or(LRESULT(0))
        }
        // SAFETY: Default handling for everything else.
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// The hidden `Shell_TrayWnd` receiving the icons.
pub struct TrayHost {
    hwnd: HWND,
}

impl TrayHost {
    /// Starts receiving tray icons, registers `control`/`notify_msg` for
    /// reactive refresh notifications, and asks every app to show its icons
    /// again so they reach the shell too.
    pub fn start(control: HWND, notify_msg: u32) -> Option<Self> {
        NOTIFY_HWND.store(control.0 as isize, Ordering::Release);
        NOTIFY_MSG.store(notify_msg, Ordering::Relaxed);
        // SAFETY: Registers our class and creates a hidden, never-shown
        // popup on this thread, destroyed in Drop.
        let hwnd = unsafe {
            let instance = GetModuleHandleW(None).ok()?;
            let class = WNDCLASSW {
                lpfnWndProc: Some(host_proc),
                hInstance: instance.into(),
                lpszClassName: w!("Shell_TrayWnd"),
                ..Default::default()
            };
            RegisterClassW(&raw const class);
            CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
                w!("Shell_TrayWnd"),
                taskbar::HOST_TITLE,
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
            .ok()?
        };
        // SAFETY: Allows elevated / cross-integrity processes (such as MSI
        // Afterburner, Sunshine, Radeon Software) to deliver `Shell_NotifyIcon`
        // `WM_COPYDATA` packets to our `Shell_TrayWnd`, matching Explorer.
        unsafe {
            let _ = ChangeWindowMessageFilterEx(hwnd, WM_COPYDATA, MSGFLT_ALLOW, None);
        }
        let host = Self { hwnd };
        host.keep_first();
        // Seed icons already registered in Windows 10 Explorer's notification
        // toolbars before Norbanner started (e.g. Steam, Epic, KDE Connect),
        // then broadcast `TaskbarCreated` for apps that prefer re-registering.
        sync_from_explorer(false);
        host.announce();
        Some(host)
    }

    /// Keeps the host ahead of Explorer's taskbar, where apps look first,
    /// and forgets icons whose app has gone. Cheap: call it every second.
    pub fn keep_first(&self) {
        // SAFETY: Z-order of our own hidden window; read-only lookups.
        unsafe {
            let mut first = FindWindowW(w!("Shell_TrayWnd"), None).ok();
            if first != Some(self.hwnd) {
                // Explorer briefly sat ahead of us and may have received
                // `NIM_ADD`/`NIM_MODIFY` (such as unhiding a late startup app).
                NEEDS_EXPLORER_SYNC.store(true, Ordering::Release);
                let _ = SetWindowPos(
                    self.hwnd,
                    Some(HWND_TOPMOST),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
                );
                first = FindWindowW(w!("Shell_TrayWnd"), None).ok();
            }
            if first != Some(self.hwnd) {
                if !PRECEDENCE_LOST.swap(true, Ordering::Relaxed) {
                    let first_raw = first.map_or(0usize, |h| h.0 as usize);
                    norbanner_shell::log::line(&format!(
                        "tray: Shell_TrayWnd precedence lost (first=0x{first_raw:x}, ours=0x{:x})",
                        self.hwnd.0 as usize
                    ));
                }
            } else if PRECEDENCE_LOST.swap(false, Ordering::Relaxed) {
                norbanner_shell::log::line(&format!(
                    "tray: Shell_TrayWnd precedence restored (ours=0x{:x})",
                    self.hwnd.0 as usize
                ));
            }
        }
        let mut removed = Vec::new();
        if let Ok(mut icons) = ICONS.lock() {
            icons.retain(|icon| {
                let alive = is_window_alive(icon.hwnd);
                if !alive && !icon.path.is_empty() {
                    removed.push(icon.path.clone());
                }
                alive
            });
        }
        if !removed.is_empty() {
            norbanner_shell::log::line(&format!(
                "tray: pruned dead icon(s): {}",
                removed.join(", ")
            ));
            bump_revision();
        }
    }

    /// Asks every app to show its tray icons again (`TaskbarCreated`), as
    /// Explorer does when it starts.
    pub fn announce(&self) {
        ANNOUNCED.store(now_ms(), Ordering::Relaxed);
        // SAFETY: Posts a registered message without data.
        unsafe {
            let message = RegisterWindowMessageW(w!("TaskbarCreated"));
            let _ = SendNotifyMessageW(HWND_BROADCAST, message, WPARAM(0), LPARAM(0));
        }
    }

    /// Prunes dead icons, ensures Z-order precedence, syncs any pre-existing
    /// Windows 10 Explorer toolbar icons, and re-announces `TaskbarCreated` if
    /// the cooldown has elapsed. Returns whether `TaskbarCreated` was broadcast.
    pub fn refresh(&self) -> bool {
        self.keep_first();
        sync_from_explorer(true);
        let elapsed = now_ms().saturating_sub(ANNOUNCED.load(Ordering::Relaxed));
        if elapsed >= ANNOUNCE_COOLDOWN_MS {
            self.announce();
            true
        } else {
            false
        }
    }
}

impl Drop for TrayHost {
    fn drop(&mut self) {
        NOTIFY_HWND.store(0, Ordering::Release);
        NOTIFY_MSG.store(0, Ordering::Relaxed);
        PRECEDENCE_LOST.store(false, Ordering::Relaxed);
        // SAFETY: Destroys our own window; apps then reach Explorer again.
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
        if let Ok(mut icons) = ICONS.lock() {
            icons.clear();
        }
    }
}

/// 64-bit `TBBUTTON` layout read from Windows 10 `explorer.exe`'s
/// `ToolbarWindow32` notification controls.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct TbButton64 {
    bitmap: i32,
    command: i32,
    state: u8,
    style: u8,
    _pad: [u8; 6],
    data: usize,
    string: isize,
}

/// Parsed fixed header (`+0..+48`) of Explorer's 64-bit `TRAYDATA` struct.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ExplorerTrayHeader {
    hwnd: isize,
    id: u32,
    callback: u32,
    version: u32,
    hicon: isize,
    guid: Option<GUID>,
}

/// A live tray icon discovered directly from Windows 10 Explorer's toolbars.
struct ExplorerIcon {
    hwnd: isize,
    id: u32,
    guid: Option<GUID>,
    callback: u32,
    version: u32,
    picture: OwnedIcon,
    pid: u32,
    path: String,
}

/// RAII wrapper ensuring an opened Explorer process handle is always closed.
struct ProcessGuard(HANDLE);

impl Drop for ProcessGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: Handle opened by `OpenProcess` in `read_explorer_toolbar`.
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

/// RAII wrapper ensuring memory allocated via `VirtualAllocEx` inside
/// Explorer is always released before the process handle closes.
struct RemoteBuffer {
    process: HANDLE,
    ptr: *mut c_void,
}

impl Drop for RemoteBuffer {
    fn drop(&mut self) {
        if !self.ptr.is_null() {
            // SAFETY: `self.ptr` was allocated in `self.process` with
            // `VirtualAllocEx`; `ProcessGuard` is declared before `RemoteBuffer`
            // so `self.process` remains valid until after `VirtualFreeEx`.
            unsafe {
                let _ = VirtualFreeEx(self.process, self.ptr, 0, MEM_RELEASE);
            }
            self.ptr = std::ptr::null_mut();
        }
    }
}

/// Decodes and filters a 48-byte Windows 10 Explorer `TRAYDATA` header.
/// Returns `None` for hidden buttons (`TBSTATE_HIDDEN` / `NIS_HIDDEN`),
/// invalid handles, or out-of-range callbacks.
fn parse_explorer_tray_data(
    tb_state: u8,
    bytes: &[u8; EXPLORER_TRAYDATA_HEADER],
) -> Option<ExplorerTrayHeader> {
    if tb_state & TBSTATE_HIDDEN != 0 {
        return None;
    }
    let hwnd = u64::from_le_bytes([
        bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
    ]) as isize;
    let id = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
    let callback = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]);
    let dw_state = u32::from_le_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let raw_version = u32::from_le_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    let hicon = u64::from_le_bytes([
        bytes[24], bytes[25], bytes[26], bytes[27], bytes[28], bytes[29], bytes[30], bytes[31],
    ]) as isize;
    let guid = GUID::from_values(
        u32::from_le_bytes([bytes[32], bytes[33], bytes[34], bytes[35]]),
        u16::from_le_bytes([bytes[36], bytes[37]]),
        u16::from_le_bytes([bytes[38], bytes[39]]),
        [
            bytes[40], bytes[41], bytes[42], bytes[43], bytes[44], bytes[45], bytes[46], bytes[47],
        ],
    );

    if hwnd == 0 || dw_state & NIS_HIDDEN != 0 || !(WM_USER..=0xFFFF).contains(&callback) {
        return None;
    }
    let version = if raw_version == VERSION_3 || raw_version == VERSION_4 {
        raw_version
    } else {
        0
    };
    Some(ExplorerTrayHeader {
        hwnd,
        id,
        callback,
        version,
        hicon,
        guid: (guid != GUID::zeroed()).then_some(guid),
    })
}

/// Parses a `{XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX}` Known Folder GUID prefix
/// from an Explorer `szExePath` string, returning the GUID and trailing suffix.
fn parse_braced_guid(text: &str) -> Option<(GUID, &str)> {
    let rest = text.strip_prefix('{')?;
    let (guid_str, suffix) = rest.split_once('}')?;
    let mut parts = guid_str.split('-');
    let p1 = parts.next()?;
    let p2 = parts.next()?;
    let p3 = parts.next()?;
    let p4 = parts.next()?;
    let p5 = parts.next()?;
    if parts.next().is_some()
        || p1.len() != 8
        || p2.len() != 4
        || p3.len() != 4
        || p4.len() != 4
        || p5.len() != 12
    {
        return None;
    }
    let d1 = u32::from_str_radix(p1, 16).ok()?;
    let d2 = u16::from_str_radix(p2, 16).ok()?;
    let d3 = u16::from_str_radix(p3, 16).ok()?;
    let mut d4 = [0u8; 8];
    d4[0] = u8::from_str_radix(&p4[0..2], 16).ok()?;
    d4[1] = u8::from_str_radix(&p4[2..4], 16).ok()?;
    for i in 0..6 {
        d4[2 + i] = u8::from_str_radix(&p5[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some((GUID::from_values(d1, d2, d3, d4), suffix))
}

/// Resolves `{KNOWN_FOLDER_GUID}\subpath` strings stored in Explorer's
/// `TRAYDATA+48` into real filesystem paths (fallback for elevated processes
/// where `OpenProcess` is denied).
fn resolve_explorer_exe_path(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let Some((guid, suffix)) = parse_braced_guid(trimmed) else {
        return trimmed.to_string();
    };
    // SAFETY: `SHGetKnownFolderPath` allocates a wide string freed via `CoTaskMemFree`.
    let base = unsafe {
        let Ok(pwstr) = SHGetKnownFolderPath(&guid, KF_FLAG_DEFAULT, None) else {
            return String::new();
        };
        let converted = pwstr.to_string().unwrap_or_default();
        CoTaskMemFree(Some(pwstr.0.cast()));
        converted
    };
    if base.is_empty() {
        return String::new();
    }
    format!("{base}{suffix}")
}

/// Reads an optional NUL-terminated UTF-16 path starting at `remote_addr` in
/// `process`, chunked in 64-byte slices so reads never fail on a page edge.
fn read_remote_utf16_path(process: HANDLE, remote_addr: usize) -> String {
    if remote_addr == 0 {
        return String::new();
    }
    let mut units = Vec::new();
    let mut chunk = [0u16; 32];
    for step in 0..9 {
        let Some(addr) = remote_addr.checked_add(step * size_of_val(&chunk)) else {
            break;
        };
        let mut read = 0usize;
        // SAFETY: Reads into our local `chunk` buffer with exact byte size.
        let ok = unsafe {
            ReadProcessMemory(
                process,
                addr as *const c_void,
                chunk.as_mut_ptr().cast(),
                size_of_val(&chunk),
                Some(&raw mut read),
            )
            .is_ok()
        };
        if !ok || read < 2 {
            break;
        }
        let count = (read / 2).min(chunk.len());
        if let Some(nul) = chunk[..count].iter().position(|&ch| ch == 0) {
            units.extend_from_slice(&chunk[..nul]);
            break;
        }
        units.extend_from_slice(&chunk[..count]);
    }
    String::from_utf16_lossy(&units)
}

/// Reads live, visible, non-Explorer tray icons from a single Windows 10
/// `ToolbarWindow32` control hosted by `explorer.exe`.
fn read_explorer_toolbar(toolbar: HWND, out: &mut Vec<ExplorerIcon>) {
    if size_of::<usize>() != 8 || toolbar.0.is_null() {
        return;
    }
    let mut explorer_pid = 0u32;
    // SAFETY: Read-only window PID query.
    unsafe {
        GetWindowThreadProcessId(toolbar, Some(&raw mut explorer_pid));
    }
    if explorer_pid == 0 {
        return;
    }
    let mut count_raw = 0usize;
    // SAFETY: Dataless toolbar count query with a short timeout.
    let got_count = unsafe {
        SendMessageTimeoutW(
            toolbar,
            TB_BUTTONCOUNT,
            WPARAM(0),
            LPARAM(0),
            SMTO_ABORTIFHUNG,
            500,
            Some(&raw mut count_raw),
        )
        .0 != 0
    };
    let count = count_raw.min(MAX_TOOLBAR_BUTTONS);
    if !got_count || count == 0 {
        return;
    }
    // SAFETY: Opens Explorer only for read/allocate operations required by
    // `TB_GETBUTTON`; closed automatically by `ProcessGuard`.
    let Ok(proc_handle) = (unsafe {
        OpenProcess(
            PROCESS_VM_OPERATION | PROCESS_VM_READ | PROCESS_QUERY_LIMITED_INFORMATION,
            false,
            explorer_pid,
        )
    }) else {
        return;
    };
    let process = ProcessGuard(proc_handle);
    let mut wow64 = BOOL(0);
    // SAFETY: Checks that Explorer is 64-bit before interpreting `TbButton64`.
    if unsafe { IsWow64Process(process.0, &raw mut wow64) }.is_err() || wow64.as_bool() {
        return;
    }
    // SAFETY: Allocates one `TbButton64` inside Explorer; freed by `RemoteBuffer`
    // before `process` drops.
    let remote_ptr = unsafe {
        VirtualAllocEx(
            process.0,
            None,
            size_of::<TbButton64>(),
            MEM_COMMIT | MEM_RESERVE,
            PAGE_READWRITE,
        )
    };
    if remote_ptr.is_null() {
        return;
    }
    let remote = RemoteBuffer {
        process: process.0,
        ptr: remote_ptr,
    };

    for index in 0..count {
        let mut ok = 0usize;
        // SAFETY: `remote.ptr` holds `size_of::<TbButton64>()` writable bytes
        // inside Explorer's address space.
        let sent = unsafe {
            SendMessageTimeoutW(
                toolbar,
                TB_GETBUTTON,
                WPARAM(index),
                LPARAM(remote.ptr as isize),
                SMTO_ABORTIFHUNG,
                500,
                Some(&raw mut ok),
            )
            .0 != 0
        };
        if !sent || ok == 0 {
            continue;
        }
        let mut button = TbButton64::default();
        let mut read = 0usize;
        // SAFETY: Copies `size_of::<TbButton64>()` bytes from `remote.ptr`
        // into our local `TbButton64`.
        let read_btn = unsafe {
            ReadProcessMemory(
                process.0,
                remote.ptr.cast_const(),
                (&raw mut button).cast(),
                size_of::<TbButton64>(),
                Some(&raw mut read),
            )
            .is_ok()
        };
        if !read_btn || read < size_of::<TbButton64>() || button.data == 0 {
            continue;
        }
        if button.state & TBSTATE_HIDDEN != 0 {
            continue;
        }
        let mut header_bytes = [0u8; EXPLORER_TRAYDATA_HEADER];
        let mut header_read = 0usize;
        // SAFETY: Reads the fixed 48-byte `TRAYDATA` header at `button.data`.
        let read_hdr = unsafe {
            ReadProcessMemory(
                process.0,
                button.data as *const c_void,
                header_bytes.as_mut_ptr().cast(),
                header_bytes.len(),
                Some(&raw mut header_read),
            )
            .is_ok()
        };
        if !read_hdr || header_read < header_bytes.len() {
            continue;
        }
        let Some(header) = parse_explorer_tray_data(button.state, &header_bytes) else {
            continue;
        };
        if !is_window_alive(header.hwnd) {
            continue;
        }
        let mut icon_pid = 0u32;
        // SAFETY: Read-only query on a live window.
        unsafe {
            GetWindowThreadProcessId(HWND(header.hwnd as *mut _), Some(&raw mut icon_pid));
        }
        if icon_pid == 0 || icon_pid == explorer_pid {
            continue;
        }
        let mut path = program_of(icon_pid);
        if path.is_empty()
            && let Some(exe_addr) = button.data.checked_add(EXPLORER_TRAYDATA_HEADER)
        {
            let raw_exe = read_remote_utf16_path(process.0, exe_addr);
            path = resolve_explorer_exe_path(&raw_exe);
        }
        if path.is_empty() {
            continue;
        }
        let file = path.rsplit(['\\', '/']).next().unwrap_or_default();
        if file.eq_ignore_ascii_case("explorer.exe") {
            continue;
        }
        let picture = if header.hicon != 0 {
            // SAFETY: Clones the shared session `HICON` into an owned handle.
            let copied = unsafe { CopyIcon(HICON(header.hicon as *mut _)) }
                .map_or(0, |copy| copy.0 as isize);
            OwnedIcon(copied)
        } else {
            OwnedIcon(0)
        };
        out.push(ExplorerIcon {
            hwnd: header.hwnd,
            id: header.id,
            guid: header.guid,
            callback: header.callback,
            version: header.version,
            picture,
            pid: icon_pid,
            path,
        });
    }
}

/// Finds Windows 10 Explorer's notification toolbars (visible taskbar area
/// and overflow popup) without heap allocation. Returns `[None, None]` on
/// Windows 11 (where the XAML taskbar has no `ToolbarWindow32` controls).
fn explorer_toolbars() -> [Option<HWND>; 2] {
    let mut toolbars = [None, None];
    // SAFETY: Read-only window hierarchy lookups with static class names.
    unsafe {
        if let Some(explorer) = taskbar::explorer_tray()
            && let Ok(notify) = FindWindowExW(Some(explorer), None, w!("TrayNotifyWnd"), None)
            && let Ok(pager) = FindWindowExW(Some(notify), None, w!("SysPager"), None)
            && let Ok(tb) = FindWindowExW(Some(pager), None, w!("ToolbarWindow32"), None)
        {
            toolbars[0] = Some(tb);
        }
        if let Ok(overflow) = FindWindowW(w!("NotifyIconOverflowWindow"), None)
            && let Ok(tb) = FindWindowExW(Some(overflow), None, w!("ToolbarWindow32"), None)
        {
            toolbars[1] = Some(tb);
        }
    }
    toolbars
}

/// Scans both Windows 10 Explorer notification toolbars (visible taskbar area
/// and overflow popup) completely off-lock. On Windows 11 these controls do
/// not exist and this returns an empty vector cheaply.
fn read_explorer_icons() -> Vec<ExplorerIcon> {
    let mut icons = Vec::new();
    for tb in explorer_toolbars().into_iter().flatten() {
        read_explorer_toolbar(tb, &mut icons);
    }
    icons
}

/// Non-destructively merges icons discovered from Explorer's toolbars into
/// `icons`: fills missing entries, upgrades `version == 0` when Explorer knows
/// `uVersion` (e.g. Qt 6 `VERSION_4`), and backfills missing `picture`/`path`.
fn merge_explorer_icons(
    icons: &mut Vec<Icon>,
    discovered: Vec<ExplorerIcon>,
) -> (bool, Vec<String>) {
    let mut changed = false;
    let mut logs = Vec::new();
    for entry in discovered {
        let existing_idx = if let Some(guid) = entry.guid {
            icons.iter().position(|icon| icon.guid == Some(guid))
        } else {
            icons
                .iter()
                .position(|icon| icon.hwnd == entry.hwnd && icon.id == entry.id)
        };
        if let Some(i) = existing_idx {
            let icon = &mut icons[i];
            // Explorer's toolbar parser already rejected `TBSTATE_HIDDEN` and
            // `NIS_HIDDEN`, so any entry present here is visible right now.
            // Apps like Qt 6 (KDE Connect, OBS) and Tailscale often `NIM_ADD`
            // with `NIS_HIDDEN` and later unhide; clear `hidden` if missed.
            if icon.hidden {
                logs.push(format!(
                    "tray: explorer show {} (id={}, hidden=true -> false)",
                    if icon.path.is_empty() {
                        &entry.path
                    } else {
                        &icon.path
                    },
                    icon.id
                ));
                icon.hidden = false;
                changed = true;
            }
            if icon.version == 0 && entry.version != 0 {
                logs.push(format!(
                    "tray: explorer ~ {} (id={}, v=0 -> {})",
                    icon.path, icon.id, entry.version
                ));
                icon.version = entry.version;
                changed = true;
            }
            if icon.callback == 0 && entry.callback != 0 {
                icon.callback = entry.callback;
                changed = true;
            }
            if icon.path.is_empty() && !entry.path.is_empty() {
                icon.path = entry.path;
                changed = true;
            }
            if icon.picture == 0 && entry.picture.0 != 0 {
                icon.picture = entry.picture.into_raw();
                changed = true;
            }
        } else {
            logs.push(format!(
                "tray: explorer + {} (id={}, cb=0x{:x}, v={}, hidden=false)",
                entry.path, entry.id, entry.callback, entry.version
            ));
            icons.push(Icon {
                hwnd: entry.hwnd,
                id: entry.id,
                guid: entry.guid,
                callback: entry.callback,
                version: entry.version,
                hidden: false,
                picture: entry.picture.into_raw(),
                pid: entry.pid,
                path: entry.path,
            });
            changed = true;
        }
    }
    (changed, logs)
}

/// Imports any live icons already registered in Windows 10 Explorer's
/// `ToolbarWindow32` controls. Safe to call off the UI thread; never holds
/// `ICONS` during Win32 cross-process reads.
fn sync_from_explorer(notify: bool) -> bool {
    let discovered = read_explorer_icons();
    if discovered.is_empty() {
        return false;
    }
    let (changed, logs) = {
        let Ok(mut icons) = ICONS.lock() else {
            return false;
        };
        merge_explorer_icons(&mut icons, discovered)
    };
    for line in logs {
        norbanner_shell::log::line(&line);
    }
    if changed && notify {
        bump_revision();
    }
    changed
}

/// Runs a lightweight background Explorer toolbar sync when flagged (after a
/// momentary `Shell_TrayWnd` Z-order race or unknown `NIM_MODIFY`) or on a
/// periodic heartbeat so late-starting MSIX/elevated/unhidden apps appear in
/// the bubble automatically without waiting for a manual refresh.
pub fn poll_explorer_sync(periodic: bool) {
    let flagged = NEEDS_EXPLORER_SYNC.swap(false, Ordering::AcqRel);
    if !flagged && !periodic {
        return;
    }
    // Fast zero-thread bailout on Windows 11 (where Explorer's XAML taskbar
    // has no `ToolbarWindow32` controls).
    if explorer_toolbars().iter().all(Option::is_none) {
        return;
    }
    if EXPLORER_SYNCING.swap(true, Ordering::AcqRel) {
        if flagged {
            NEEDS_EXPLORER_SYNC.store(true, Ordering::Release);
        }
        return;
    }
    struct SyncReset;
    impl Drop for SyncReset {
        fn drop(&mut self) {
            EXPLORER_SYNCING.store(false, Ordering::Release);
        }
    }
    let spawned = std::thread::Builder::new()
        .name("tray-explorer".into())
        .spawn(move || {
            let _reset = SyncReset;
            let _ = sync_from_explorer(true);
        });
    if spawned.is_err() {
        EXPLORER_SYNCING.store(false, Ordering::Release);
    }
}

/// Whether a `TaskbarCreated` now is the shell's own (see [`TrayHost::announce`]).
pub fn announced_recently() -> bool {
    now_ms().saturating_sub(ANNOUNCED.load(Ordering::Relaxed))
        < Duration::from_secs(3).as_millis() as u64
}

/// What a click on an app in the bubble does to its tray icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Click {
    /// A double click: what opens most tray apps' windows.
    Open,
    /// A right click: the app's own menu.
    Menu,
}

/// Collects all distinct live, visible, clickable tray icons for `path` (for
/// programs with multiple tray icons, such as two OneDrive accounts), ordered
/// oldest-to-newest and preferring entries with a valid `HICON` when duplicate
/// `(hwnd, id)` / `guid` slots exist.
fn select_active_icons<'a>(
    icons: &'a [Icon],
    path: &str,
    mut is_alive: impl FnMut(isize) -> bool,
) -> Vec<&'a Icon> {
    let mut selected: Vec<&'a Icon> = Vec::new();
    for icon in icons {
        if icon.hidden || icon.callback == 0 || !icon.path.eq_ignore_ascii_case(path) {
            continue;
        }
        if !is_alive(icon.hwnd) {
            continue;
        }
        let same_slot = selected
            .iter()
            .position(|prev| match (prev.guid, icon.guid) {
                (Some(a), Some(b)) => a == b,
                _ => prev.hwnd == icon.hwnd && prev.id == icon.id,
            });
        if let Some(pos) = same_slot {
            if icon.picture != 0 || selected[pos].picture == 0 {
                selected[pos] = icon;
            }
        } else {
            selected.push(icon);
        }
    }
    selected
}

/// Deterministically selects the best clickable tray icon for `path`:
/// newest live, visible icon with a non-zero callback, preferring one that
/// carries a valid icon picture (`picture != 0`).
#[cfg_attr(not(test), allow(dead_code))]
fn select_active_icon<'a>(
    icons: &'a [Icon],
    path: &str,
    mut is_alive: impl FnMut(isize) -> bool,
) -> Option<&'a Icon> {
    let mut fallback = None;
    for icon in icons.iter().rev() {
        if icon.hidden || icon.callback == 0 || !icon.path.eq_ignore_ascii_case(path) {
            continue;
        }
        if !is_alive(icon.hwnd) {
            continue;
        }
        if icon.picture != 0 {
            return Some(icon);
        }
        if fallback.is_none() {
            fallback = Some(icon);
        }
    }
    fallback
}

/// Packs virtual-screen coordinates (including negative multimonitor values)
/// into the signed 16-bit `MAKEWPARAM(x, y)` anchor expected by `VERSION_4`.
fn pack_anchor(x: i32, y: i32) -> usize {
    let lo = (x.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16 as u16) as usize;
    let hi = (y.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16 as u16) as usize;
    (hi << 16) | lo
}

/// Encodes `(wParam, lParam)` for a `Shell_NotifyIcon` callback according to
/// the icon's negotiated version (`NOTIFYICON_VERSION_4` vs legacy).
fn pack_callback(version: u32, id: u32, event: u32, anchor: (i32, i32)) -> (WPARAM, LPARAM) {
    if version >= VERSION_4 {
        (
            WPARAM(pack_anchor(anchor.0, anchor.1)),
            LPARAM((((id as usize & 0xFFFF) << 16) | (event as usize & 0xFFFF)) as isize),
        )
    } else {
        (WPARAM(id as usize), LPARAM(event as isize))
    }
}

/// Exact callback event sequence for `click` given the icon's protocol
/// version (`0` legacy, `3` Win2000, `4` Vista+/Qt/Electron).
///
/// For `Click::Menu`:
/// - `version >= 3` (`NOTIFYICON_VERSION` / `NOTIFYICON_VERSION_4`) sends only
///   `WM_CONTEXTMENU`, avoiding double-firing or cancelling menus in Qt
///   (`QSystemTrayIcon`, e.g. KDE Connect) and modern Win32/Electron apps.
/// - `version < 3` (legacy `0`) sends `WM_RBUTTONDOWN` + `WM_RBUTTONUP`.
fn click_events(version: u32, click: Click) -> &'static [u32] {
    match (click, version) {
        (Click::Menu, v) if v >= VERSION_3 => &[WM_CONTEXTMENU],
        (Click::Menu, _) => &[WM_RBUTTONDOWN, WM_RBUTTONUP],
        (Click::Open, v) if v >= VERSION_3 => &[
            WM_LBUTTONDOWN,
            WM_LBUTTONUP,
            NIN_SELECT,
            WM_LBUTTONDBLCLK,
            WM_LBUTTONUP,
        ],
        (Click::Open, _) => &[WM_LBUTTONDOWN, WM_LBUTTONUP, WM_LBUTTONDBLCLK, WM_LBUTTONUP],
    }
}

/// Whether the program at `path` has a live, visible tray icon the shell can press.
pub fn has_icon(path: &str) -> bool {
    ICONS
        .lock()
        .is_ok_and(|icons| !select_active_icons(&icons, path, is_window_alive).is_empty())
}

/// Live tray icons received directly by the hidden `Shell_TrayWnd` (plus any
/// pre-existing Windows 10 Explorer toolbar icons), so the bubble works even
/// on Windows 10 where `HKCU\Control Panel\NotifyIconSettings` does not exist.
pub fn running() -> Vec<norbanner_shell::tray_apps::TrayApp> {
    // Runs on the background `tray` worker thread: pick up any icons that
    // already lived in Windows 10 Explorer before Norbanner started or that
    // ignored `TaskbarCreated` (e.g. Steam, Epic), without re-waking the UI.
    sync_from_explorer(false);

    // Snapshot live, visible entries and clone their HICONs under lock, then
    // decode bitmaps off-lock so GDI work never stalls `host_proc`.
    let entries: Vec<(String, String, OwnedIcon)> = {
        let Ok(icons) = ICONS.lock() else {
            return Vec::new();
        };
        let mut by_path: std::collections::HashMap<String, usize> =
            std::collections::HashMap::new();
        let mut list: Vec<(String, String, OwnedIcon)> = Vec::new();
        for icon in icons.iter() {
            if icon.hidden || icon.path.is_empty() || !is_window_alive(icon.hwnd) {
                continue;
            }
            let file = icon.path.rsplit(['\\', '/']).next().unwrap_or_default();
            if file.eq_ignore_ascii_case("explorer.exe") {
                continue;
            }
            let clone_icon = |pic: isize| -> OwnedIcon {
                if pic == 0 {
                    return OwnedIcon(0);
                }
                // SAFETY: `pic` is our live `HICON` copy under `ICONS` lock;
                // the clone is owned by `OwnedIcon` and destroyed on drop.
                let copied =
                    unsafe { CopyIcon(HICON(pic as *mut _)) }.map_or(0, |copy| copy.0 as isize);
                OwnedIcon(copied)
            };
            let key = icon.path.to_lowercase();
            if let Some(&existing) = by_path.get(&key) {
                if list[existing].2.0 == 0 && icon.picture != 0 {
                    list[existing].2 = clone_icon(icon.picture);
                }
                continue;
            }
            let name = file
                .rsplit_once('.')
                .map_or(file, |(stem, _)| stem)
                .to_string();
            by_path.insert(key, list.len());
            list.push((icon.path.clone(), name, clone_icon(icon.picture)));
        }
        list
    };

    entries
        .into_iter()
        .map(|(path, name, owned)| {
            let image = (owned.0 != 0)
                .then(|| {
                    let mut img = norbanner_shell::icons::icon_image(HICON(owned.0 as *mut _))?;
                    norbanner_shell::icons::tidy(&mut img);
                    Some(img)
                })
                .flatten();
            norbanner_shell::tray_apps::TrayApp {
                path,
                name,
                icon: image,
            }
        })
        .collect()
}

/// Presses the tray icons of the program at `path` as Explorer would;
/// returns false when it has none the shell knows.
///
/// When a single program owns multiple live tray icons (such as two OneDrive
/// accounts), `Click::Open` activates all of them and `Click::Menu` cycles to
/// the next icon on repeated invocations.
pub fn click(path: &str, click: Click) -> bool {
    let targets: Vec<TargetIcon> = {
        let Ok(icons) = ICONS.lock() else {
            return false;
        };
        let active = select_active_icons(&icons, path, is_window_alive);
        if active.is_empty() {
            Vec::new()
        } else if active.len() == 1 {
            vec![TargetIcon {
                hwnd: active[0].hwnd,
                id: active[0].id,
                callback: active[0].callback,
                version: active[0].version,
                pid: active[0].pid,
            }]
        } else {
            match click {
                Click::Open => active
                    .into_iter()
                    .map(|icon| TargetIcon {
                        hwnd: icon.hwnd,
                        id: icon.id,
                        callback: icon.callback,
                        version: icon.version,
                        pid: icon.pid,
                    })
                    .collect(),
                Click::Menu => {
                    let next = LAST_MENU
                        .lock()
                        .ok()
                        .map(|mut last| {
                            let idx = (*last)
                                .and_then(|(hwnd, id)| {
                                    active
                                        .iter()
                                        .position(|icon| icon.hwnd == hwnd && icon.id == id)
                                })
                                .map_or(0, |at| (at + 1) % active.len());
                            *last = Some((active[idx].hwnd, active[idx].id));
                            idx
                        })
                        .unwrap_or(0);
                    let chosen = active[next];
                    vec![TargetIcon {
                        hwnd: chosen.hwnd,
                        id: chosen.id,
                        callback: chosen.callback,
                        version: chosen.version,
                        pid: chosen.pid,
                    }]
                }
            }
        }
    };
    if targets.is_empty() {
        if click == Click::Menu {
            norbanner_shell::log::line(&format!(
                "tray: click(Menu) failed for `{path}`: no live visible icon with callback"
            ));
        }
        return false;
    }

    let mut any_posted = false;
    for target in targets {
        any_posted |= dispatch_click(path, click, target);
    }
    any_posted
}

fn dispatch_click(path: &str, click: Click, target: TargetIcon) -> bool {
    let hwnd = HWND(target.hwnd as *mut _);
    let alive = is_window_alive(target.hwnd);
    let v4 = target.version >= VERSION_4;
    if !alive {
        if click == Click::Menu {
            norbanner_shell::log::line(&format!(
                "tray: click(Menu) failed for `{path}` (v={}, cb=0x{:x}, alive=false, v4={v4})",
                target.version, target.callback
            ));
        }
        return false;
    }

    let mut point = POINT::default();
    // SAFETY: Out-pointer is a valid local; hands foreground rights to the
    // target process so popup menus (Qt `QMenu`, Win32 `TrackPopupMenu`,
    // Electron) stay open and dismiss cleanly on click-away.
    //
    // For `VERSION_4` apps (like Qt 6 / KDE Connect), Explorer only grants
    // `AllowSetForegroundWindow(pid)` and lets the app activate its own popup
    // window (`QWindowsWindow::setVisible` / `QWindowsSystemTrayIcon`); calling
    // `SetForegroundWindow` on the hidden tray window from our process is only
    // needed for legacy (`< VERSION_4`) apps.
    let (asfw, sfw) = unsafe {
        let _ = GetCursorPos(&raw mut point);
        let first_asfw = AllowSetForegroundWindow(target.pid).is_ok();
        let asfw = if first_asfw {
            true
        } else {
            norbanner_shell::launcher::claim_input();
            AllowSetForegroundWindow(target.pid).is_ok()
        };
        let sfw = if target.version < VERSION_4 {
            SetForegroundWindow(hwnd).as_bool()
        } else {
            false
        };
        (asfw, sfw)
    };

    let mut posted_any = false;
    let mut last_err = None;
    let events = click_events(target.version, click);
    for &event in events {
        let (wparam, lparam) = pack_callback(target.version, target.id, event, (point.x, point.y));
        // SAFETY: Posts the app's own callback message asynchronously to its
        // message queue (matching Explorer's taskbar) without blocking the UI
        // thread or holding any mutex.
        match unsafe { PostMessageW(Some(hwnd), target.callback, wparam, lparam) } {
            Ok(()) => posted_any = true,
            Err(err) => last_err = Some(err),
        }
    }
    if click == Click::Menu {
        norbanner_shell::log::line(&format!(
            "tray: click(Menu) -> `{path}` (hwnd=0x{:x}, pid={}, id={}, cb=0x{:x}, v={}, v4={v4}, pt=({},{}), asfw={asfw}, sfw={sfw}, events={events:x?}, posted={posted_any}, err={last_err:?})",
            target.hwnd as usize,
            target.pid,
            target.id,
            target.callback,
            target.version,
            point.x,
            point.y
        ));
    }
    posted_any
}

#[cfg(test)]
mod tests {
    use anyhow::Context;

    use super::*;

    /// Serializes tests that mutate the global `ICONS`/`REVISION` state.
    static TEST_LOCK: Mutex<()> = Mutex::new(());

    fn message(kind: u32, flags: u32, version: u32) -> Vec<u8> {
        let mut bytes = Vec::new();
        for value in [SIGNATURE, kind, 956, 0x1234, 7, flags, 0x8000 + 5, 0] {
            bytes.extend_from_slice(&u32::to_le_bytes(value));
        }
        // Tip (128 chars), state, mask, info (256), then the version.
        bytes.resize(8 + 24 + 256 + 8 + 512, 0);
        bytes.extend_from_slice(&version.to_le_bytes());
        bytes
    }

    #[test]
    fn reads_shell_notify_icon_data_even_when_short() -> anyhow::Result<()> {
        let data = parse(&message(NIM_ADD, NIF_MESSAGE, 4)).context("valid")?;
        assert_eq!(data.message, NIM_ADD);
        assert_eq!(data.icon.hwnd, 0x1234);
        assert_eq!(data.icon.id, 7);
        assert_eq!(data.icon.callback, 0x8005);
        assert_eq!(data.icon.version, 4);
        // Windows 2000's shorter structure: what it lacks is zero.
        let short = message(NIM_MODIFY, NIF_TIP, 4)[..8 + 152].to_vec();
        let data = parse(&short).context("valid short")?;
        assert_eq!(data.icon.version, 0);
        // Not a Shell_NotifyIcon message.
        let mut wrong = message(NIM_ADD, 0, 0);
        wrong[0] = 0;
        assert!(parse(&wrong).is_none());
        assert!(parse(&[0; 16]).is_none());
        Ok(())
    }

    #[test]
    fn icons_are_added_changed_and_removed() -> anyhow::Result<()> {
        let _guard = TEST_LOCK.lock().map_err(|_| anyhow::anyhow!("poisoned"))?;
        let add = parse(&message(NIM_ADD, NIF_MESSAGE, 0)).context("add")?;
        assert!(apply(&add));
        let version = parse(&message(NIM_SETVERSION, 0, 4)).context("version")?;
        assert!(apply(&version));
        {
            let icons = ICONS.lock().map_err(|_| anyhow::anyhow!("poisoned"))?;
            let icon = icons
                .iter()
                .find(|icon| icon.is(&add.icon))
                .context("added")?;
            assert_eq!((icon.callback, icon.version), (0x8005, 4));
        }
        let delete = parse(&message(NIM_DELETE, 0, 0)).context("delete")?;
        assert!(apply(&delete));
        assert!(!apply(&delete));
        // Added before the shell started: a change naming its callback
        // makes it known (still a failure for the app, as for Explorer).
        let change = parse(&message(NIM_MODIFY, NIF_MESSAGE, 0)).context("modify")?;
        assert!(!apply(&change));
        assert!(apply(&change));
        assert!(apply(&delete));
        Ok(())
    }

    #[test]
    fn appbar_msg_layouts_match_shell32_wire_format() {
        assert_eq!(size_of::<AppBarData32>(), 36);
        assert_eq!(size_of::<AppBarMsgData32>(), 48);
        assert_eq!(size_of::<AppBarData64>(), 40);
        assert_eq!(size_of::<AppBarMsgData64>(), 64);
    }

    #[test]
    fn appbar_shared_memory_round_trips_updated_rect() -> anyhow::Result<()> {
        let pid = std::process::id();
        let initial = AppBarData64 {
            cb_size: size_of::<AppBarData64>() as u32,
            hwnd: 0x1234,
            callback: 0x801E,
            edge: 0,
            rc: RECT {
                left: 0,
                top: 0,
                right: 66,
                bottom: 720,
            },
            lparam: 0,
        };
        let size = size_of::<AppBarData64>() as u32;
        // SAFETY: Valid local struct of `size` bytes allocated for our own PID.
        let orig = unsafe { SHAllocShared(Some((&raw const initial).cast()), size, pid) };
        anyhow::ensure!(!orig.is_invalid(), "SHAllocShared failed");
        let cloned = clone_shared_into(orig, pid, size, pid).context("clone_shared_into")?;
        // Simulate Explorer trimming the returned rectangle inside the cloned block.
        unsafe {
            let ptr = SHLockShared(cloned, pid).cast::<AppBarData64>();
            anyhow::ensure!(!ptr.is_null(), "SHLockShared(cloned) failed");
            (*ptr).rc.top = 13;
            (*ptr).rc.bottom = 707;
            let _ = SHUnlockShared(ptr.cast());
        }
        copy_shared_back(cloned, pid, orig, pid, size);
        // SAFETY: Reading back from `orig` after `copy_shared_back`, then freeing both.
        let updated = unsafe {
            let ptr = SHLockShared(orig, pid).cast::<AppBarData64>();
            anyhow::ensure!(!ptr.is_null(), "SHLockShared(orig) failed");
            let copy = *ptr;
            let _ = SHUnlockShared(ptr.cast());
            let _ = SHFreeShared(cloned, pid);
            let _ = SHFreeShared(orig, pid);
            copy
        };
        assert_eq!(updated.rc.top, 13);
        assert_eq!(updated.rc.bottom, 707);
        Ok(())
    }

    fn test_icon(
        hwnd: isize,
        id: u32,
        callback: u32,
        hidden: bool,
        picture: isize,
        path: &str,
    ) -> Icon {
        Icon {
            hwnd,
            id,
            guid: None,
            callback,
            version: 4,
            hidden,
            picture,
            pid: 42,
            path: path.to_string(),
        }
    }

    #[test]
    fn select_active_icon_picks_live_visible_callback_with_picture() {
        let path = r"C:\Program Files\KDE Connect\bin\kdeconnect-indicator.exe";
        let mut icons = vec![
            // Hidden icon with valid callback.
            test_icon(100, 1, 0x8001, true, 0, path),
            // Visible icon without callback.
            test_icon(101, 2, 0, false, 0, path),
            // Visible icon with callback, no picture.
            test_icon(102, 3, 0x8002, false, 0, path),
            // Visible icon with callback and picture, but dead HWND.
            test_icon(103, 4, 0x8003, false, 0, path),
            // Visible live icon with callback and non-zero marker (cleared before drop).
            test_icon(104, 5, 0x8004, false, 0, path),
            // Another app's icon.
            test_icon(200, 6, 0x8005, false, 0, r"C:\Other\app.exe"),
        ];
        // Give icon 104 a synthetic picture sentinel only during selection,
        // then zero it before drop so `DestroyIcon` is never called on it.
        icons[4].picture = 999;
        let picked = select_active_icon(&icons, &path.to_uppercase(), |hwnd| hwnd != 103)
            .map(|icon| (icon.hwnd, icon.id, icon.callback));
        icons[4].picture = 0;
        assert_eq!(picked, Some((104, 5, 0x8004)));

        // If 104 is also dead, falls back deterministically to 102 (visible, callback != 0).
        let fallback = select_active_icon(&icons, path, |hwnd| hwnd != 103 && hwnd != 104)
            .map(|icon| (icon.hwnd, icon.id, icon.callback));
        assert_eq!(fallback, Some((102, 3, 0x8002)));
    }

    #[test]
    fn packs_callback_params_for_v4_and_legacy_including_negative_coords() {
        let (w_v4, l_v4) = pack_callback(VERSION_4, 0x1234, WM_CONTEXTMENU, (-320, -48));
        let x = (w_v4.0 & 0xFFFF) as u16 as i16;
        let y = ((w_v4.0 >> 16) & 0xFFFF) as u16 as i16;
        assert_eq!((x, y), (-320, -48));
        assert_eq!((l_v4.0 as usize) & 0xFFFF, WM_CONTEXTMENU as usize);
        assert_eq!(((l_v4.0 as usize) >> 16) & 0xFFFF, 0x1234);

        let (w_legacy, l_legacy) = pack_callback(0, 77, WM_RBUTTONUP, (-320, -48));
        assert_eq!(w_legacy.0, 77);
        assert_eq!(l_legacy.0 as usize, WM_RBUTTONUP as usize);

        let (w_v3, l_v3) = pack_callback(VERSION_3, 99, WM_CONTEXTMENU, (100, 200));
        assert_eq!(w_v3.0, 99);
        assert_eq!(l_v3.0 as usize, WM_CONTEXTMENU as usize);
    }

    #[test]
    fn click_events_follow_version_protocol_without_duplicating_menu() {
        assert_eq!(
            click_events(0, Click::Menu),
            &[WM_RBUTTONDOWN, WM_RBUTTONUP]
        );
        assert_eq!(click_events(VERSION_3, Click::Menu), &[WM_CONTEXTMENU]);
        assert_eq!(click_events(VERSION_4, Click::Menu), &[WM_CONTEXTMENU]);
        assert!(click_events(VERSION_4, Click::Open).contains(&NIN_SELECT));
        assert!(!click_events(0, Click::Open).contains(&NIN_SELECT));
    }

    #[test]
    fn revision_increments_on_add_modify_version_and_delete() -> anyhow::Result<()> {
        let _guard = TEST_LOCK.lock().map_err(|_| anyhow::anyhow!("poisoned"))?;
        let msg = |kind: u32, hwnd: u32, id: u32, flags: u32, cb: u32, version: u32| {
            let mut bytes = Vec::new();
            for value in [SIGNATURE, kind, 956, hwnd, id, flags, cb, 0] {
                bytes.extend_from_slice(&u32::to_le_bytes(value));
            }
            bytes.resize(8 + 24 + 256 + 8 + 512, 0);
            bytes.extend_from_slice(&version.to_le_bytes());
            bytes
        };

        let r0 = revision();
        let add = parse(&msg(NIM_ADD, 0x7777, 42, NIF_MESSAGE, 0x8010, 0)).context("add")?;
        assert!(apply(&add));
        let r1 = revision();
        assert!(r1 > r0, "NIM_ADD should bump revision");

        // Tooltip-only update does not affect bubble display or callbacks.
        let tip_only = parse(&msg(NIM_MODIFY, 0x7777, 42, NIF_TIP, 0x8010, 0)).context("tip")?;
        assert!(apply(&tip_only));
        assert_eq!(revision(), r1, "tooltip-only NIM_MODIFY should be a no-op");

        let set_ver = parse(&msg(NIM_SETVERSION, 0x7777, 42, 0, 0, VERSION_4)).context("ver")?;
        assert!(apply(&set_ver));
        let r2 = revision();
        assert!(r2 > r1, "NIM_SETVERSION change should bump revision");

        let cb_change =
            parse(&msg(NIM_MODIFY, 0x7777, 42, NIF_MESSAGE, 0x8020, 0)).context("cb")?;
        assert!(apply(&cb_change));
        let r3 = revision();
        assert!(r3 > r2, "callback change should bump revision");

        let del = parse(&msg(NIM_DELETE, 0x7777, 42, 0, 0, 0)).context("del")?;
        assert!(apply(&del));
        let r4 = revision();
        assert!(r4 > r3, "NIM_DELETE should bump revision");
        Ok(())
    }

    #[test]
    fn tb_button_layout_matches_win64_abi() {
        assert_eq!(size_of::<TbButton64>(), 32);
    }

    #[test]
    fn nim_modify_discovery_preserves_v4_and_ignores_balloon_timeout() -> anyhow::Result<()> {
        let _guard = TEST_LOCK.lock().map_err(|_| anyhow::anyhow!("poisoned"))?;
        let msg = |kind: u32, hwnd: u32, id: u32, flags: u32, cb: u32, version: u32| {
            let mut bytes = Vec::new();
            for value in [SIGNATURE, kind, 956, hwnd, id, flags, cb, 0] {
                bytes.extend_from_slice(&u32::to_le_bytes(value));
            }
            bytes.resize(8 + 24 + 256 + 8 + 512, 0);
            bytes.extend_from_slice(&version.to_le_bytes());
            bytes
        };

        // Qt 6 sends NIM_MODIFY with `uVersion = 4` (no NIF_INFO) even when
        // discovered mid-session: version 4 must be captured immediately.
        let qt_mod = parse(&msg(
            NIM_MODIFY,
            0x5555,
            0,
            NIF_MESSAGE | NIF_TIP,
            0x8065,
            VERSION_4,
        ))
        .context("qt_mod")?;
        assert!(!apply(&qt_mod));
        {
            let icons = ICONS.lock().map_err(|_| anyhow::anyhow!("poisoned"))?;
            let found = icons
                .iter()
                .find(|icon| icon.hwnd == 0x5555 && icon.id == 0)
                .context("discovered qt icon")?;
            assert_eq!(found.version, VERSION_4);
        }

        // Balloon notification carries `uTimeout` in the same union as
        // `uVersion` and must not clobber or fabricate a version.
        let balloon = parse(&msg(
            NIM_MODIFY,
            0x5556,
            1,
            NIF_MESSAGE | NIF_INFO,
            0x401,
            VERSION_4,
        ))
        .context("balloon")?;
        assert!(!apply(&balloon));
        {
            let icons = ICONS.lock().map_err(|_| anyhow::anyhow!("poisoned"))?;
            let found = icons
                .iter()
                .find(|icon| icon.hwnd == 0x5556 && icon.id == 1)
                .context("discovered balloon icon")?;
            assert_eq!(found.version, 0);
        }

        // Clean up both synthetic entries.
        let del1 = parse(&msg(NIM_DELETE, 0x5555, 0, 0, 0, 0)).context("del1")?;
        let del2 = parse(&msg(NIM_DELETE, 0x5556, 1, 0, 0, 0)).context("del2")?;
        assert!(apply(&del1));
        assert!(apply(&del2));
        Ok(())
    }

    #[test]
    fn parse_explorer_tray_data_filters_hidden_and_keeps_version_and_guid() {
        let build = |hwnd: u64, id: u32, cb: u32, dw_state: u32, ver: u32, hicon: u64| {
            let mut raw = [0u8; EXPLORER_TRAYDATA_HEADER];
            raw[0..8].copy_from_slice(&hwnd.to_le_bytes());
            raw[8..12].copy_from_slice(&id.to_le_bytes());
            raw[12..16].copy_from_slice(&cb.to_le_bytes());
            raw[16..20].copy_from_slice(&dw_state.to_le_bytes());
            raw[20..24].copy_from_slice(&ver.to_le_bytes());
            raw[24..32].copy_from_slice(&hicon.to_le_bytes());
            raw
        };

        // KDE Connect: visible overflow button (state=0x24), uVersion=4.
        let kde = build(0x5033A, 0, 0x8065, 0x0040_0000, VERSION_4, 0x1AFE_035D);
        let parsed = parse_explorer_tray_data(0x24, &kde);
        assert_eq!(
            parsed,
            Some(ExplorerTrayHeader {
                hwnd: 0x5033A,
                id: 0,
                callback: 0x8065,
                version: VERSION_4,
                hicon: 0x1AFE_035D,
                guid: None,
            })
        );

        // Steam: visible main toolbar button (state=0x04), uVersion=0.
        let steam = build(0x40C3C, 1, 0x0401, 0x00C0_0000, 0, 0x07C1_0A4F);
        assert_eq!(
            parse_explorer_tray_data(0x04, &steam).map(|h| (h.hwnd, h.id, h.callback, h.version)),
            Some((0x40C3C, 1, 0x0401, 0))
        );

        // Filtered out: TBSTATE_HIDDEN, NIS_HIDDEN, callback < WM_USER, or null HWND.
        assert!(parse_explorer_tray_data(TBSTATE_HIDDEN, &kde).is_none());
        let hidden = build(0x5033A, 0, 0x8065, NIS_HIDDEN, VERSION_4, 0);
        assert!(parse_explorer_tray_data(0x24, &hidden).is_none());
        let low_cb = build(0x5033A, 0, 0x0010, 0, 0, 0);
        assert!(parse_explorer_tray_data(0x24, &low_cb).is_none());
        let no_hwnd = build(0, 0, 0x8065, 0, VERSION_4, 0);
        assert!(parse_explorer_tray_data(0x24, &no_hwnd).is_none());
    }

    #[test]
    fn merge_explorer_icons_adds_missing_and_upgrades_version_without_duplicating() {
        let mut icons = vec![Icon {
            hwnd: 0x5033A,
            id: 0,
            guid: None,
            callback: 0x8065,
            version: 0,
            hidden: false,
            picture: 0,
            pid: 33848,
            path: r"C:\Program Files\KDE\kdeconnect-indicator.exe".to_string(),
        }];

        let discovered = vec![
            ExplorerIcon {
                hwnd: 0x5033A,
                id: 0,
                guid: None,
                callback: 0x8065,
                version: VERSION_4,
                picture: OwnedIcon(0),
                pid: 33848,
                path: r"C:\Program Files\KDE\kdeconnect-indicator.exe".to_string(),
            },
            ExplorerIcon {
                hwnd: 0x40C3C,
                id: 1,
                guid: None,
                callback: 0x0401,
                version: 0,
                picture: OwnedIcon(0),
                pid: 19436,
                path: r"C:\Program Files (x86)\Steam\steam.exe".to_string(),
            },
        ];

        let (changed, logs) = merge_explorer_icons(&mut icons, discovered);
        assert!(changed);
        assert_eq!(icons.len(), 2);
        assert_eq!(icons[0].version, VERSION_4);
        assert_eq!(icons[1].hwnd, 0x40C3C);
        assert_eq!(logs.len(), 2);

        // Merging the same Explorer snapshot again is an idempotent no-op.
        let again = vec![ExplorerIcon {
            hwnd: 0x40C3C,
            id: 1,
            guid: None,
            callback: 0x0401,
            version: 0,
            picture: OwnedIcon(0),
            pid: 19436,
            path: r"C:\Program Files (x86)\Steam\steam.exe".to_string(),
        }];
        let (changed_again, logs_again) = merge_explorer_icons(&mut icons, again);
        assert!(!changed_again);
        assert!(logs_again.is_empty());
        assert_eq!(icons.len(), 2);
    }

    #[test]
    fn merge_explorer_icons_unhides_initially_hidden_startup_apps() {
        let mut icons = vec![Icon {
            hwnd: 0x9001,
            id: 0,
            guid: None,
            callback: 0x0403,
            version: 0,
            hidden: true,
            picture: 0,
            pid: 4200,
            path: r"C:\Program Files\Tailscale\tailscale-ipn.exe".to_string(),
        }];
        let discovered = vec![ExplorerIcon {
            hwnd: 0x9001,
            id: 0,
            guid: None,
            callback: 0x0403,
            version: VERSION_4,
            picture: OwnedIcon(0),
            pid: 4200,
            path: r"C:\Program Files\Tailscale\tailscale-ipn.exe".to_string(),
        }];
        let (changed, logs) = merge_explorer_icons(&mut icons, discovered);
        assert!(changed);
        assert!(!icons[0].hidden);
        assert_eq!(icons[0].version, VERSION_4);
        assert!(logs.iter().any(|l| l.contains("explorer show")));
    }

    #[test]
    fn unknown_nim_modify_without_callback_flags_explorer_sync() -> anyhow::Result<()> {
        let _guard = TEST_LOCK.lock().map_err(|_| anyhow::anyhow!("poisoned"))?;
        NEEDS_EXPLORER_SYNC.store(false, Ordering::Release);
        let tip_only = parse(&message(NIM_MODIFY, NIF_TIP, 0)).context("tip modify")?;
        assert!(!apply(&tip_only));
        assert!(NEEDS_EXPLORER_SYNC.swap(false, Ordering::AcqRel));
        Ok(())
    }

    #[test]
    fn select_active_icons_keeps_all_distinct_live_icons_for_multi_account_apps() {
        let icons = vec![
            Icon {
                hwnd: 0x1001,
                id: 501,
                guid: None,
                callback: 0x8064,
                version: VERSION_4,
                hidden: false,
                picture: 11,
                pid: 800,
                path: r"C:\Program Files\Microsoft OneDrive\OneDrive.exe".to_string(),
            },
            Icon {
                hwnd: 0x1002,
                id: 502,
                guid: None,
                callback: 0x8064,
                version: VERSION_4,
                hidden: false,
                picture: 22,
                pid: 801,
                path: r"C:\Program Files\Microsoft OneDrive\OneDrive.exe".to_string(),
            },
            Icon {
                hwnd: 0x1003,
                id: 503,
                guid: None,
                callback: 0x8064,
                version: VERSION_4,
                hidden: true,
                picture: 33,
                pid: 802,
                path: r"C:\Program Files\Microsoft OneDrive\OneDrive.exe".to_string(),
            },
        ];
        let active = select_active_icons(
            &icons,
            r"c:\program files\microsoft onedrive\onedrive.exe",
            |_| true,
        );
        assert_eq!(active.len(), 2);
        assert_eq!((active[0].hwnd, active[1].hwnd), (0x1001, 0x1002));
    }

    #[test]
    fn parse_braced_guid_extracts_known_folder_prefix() {
        let parsed = parse_braced_guid(r"{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E}\Steam\steam.exe");
        assert_eq!(
            parsed,
            Some((
                GUID::from_values(
                    0x7C5A_40EF,
                    0xA0FB,
                    0x4BFC,
                    [0x87, 0x4A, 0xC0, 0xF2, 0xE0, 0xB9, 0xFA, 0x8E],
                ),
                r"\Steam\steam.exe",
            ))
        );
        assert!(parse_braced_guid(r"C:\Program Files (x86)\Steam\steam.exe").is_none());
        assert!(parse_braced_guid("{not-a-guid}\\app.exe").is_none());
    }
}
