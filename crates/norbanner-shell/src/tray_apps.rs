//! Apps running in the background with an icon in the notification area.
//!
//! Windows does not let another program host or press those icons. What it
//! does keep, under `HKCU\Control Panel\NotifyIconSettings`, is one entry
//! per app that has shown a tray icon: its program and a picture of the
//! icon. Those whose program is running now are the ones in the tray.
//!
//! Icons are decoded with WIC: call [`running`] on a thread with COM.

#[cfg(not(feature = "game-safe"))]
use std::time::{Duration, Instant};

#[cfg(not(feature = "game-safe"))]
use windows::Win32::Foundation::WAIT_OBJECT_0;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
#[cfg(not(feature = "game-safe"))]
use windows::Win32::System::{
    ProcessStatus::K32EnumProcesses,
    Threading::{PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, TerminateProcess, WaitForSingleObject},
};
#[cfg(any(not(feature = "game-safe"), test))]
use windows::Win32::UI::WindowsAndMessaging::{GetWindowTextLengthW, IsWindowVisible};
use windows::{
    Win32::{
        Foundation::{CloseHandle, ERROR_SUCCESS},
        System::{
            Diagnostics::ToolHelp::{
                CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
                TH32CS_SNAPPROCESS,
            },
            Registry::{
                HKEY, HKEY_CURRENT_USER, KEY_READ, RRF_RT_REG_BINARY, RRF_RT_REG_SZ, RegCloseKey,
                RegEnumKeyExW, RegGetValueW, RegOpenKeyExW,
            },
            Threading::{
                OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
                QueryFullProcessImageNameW,
            },
        },
        UI::WindowsAndMessaging::{
            EnumWindows, GetWindowThreadProcessId, PostMessageW, WM_CLOSE,
        },
    },
    core::{BOOL, HSTRING, PCWSTR, PWSTR, w},
};

/// How long an app gets to close itself before it is ended.
#[cfg(not(feature = "game-safe"))]
const GRACE: Duration = Duration::from_secs(2);

/// Closes the program at `path` politely (`WM_CLOSE` only) under
/// `--features game-safe`, without `PROCESS_TERMINATE` or scanning all PIDs.
#[cfg(feature = "game-safe")]
pub fn quit(path: &str) -> bool {
    if crate::tracker::is_game_paused() || crate::tracker::is_anti_cheat_active() {
        return false;
    }
    let target = leaf(path);
    if target.is_empty() {
        return false;
    }
    let mut leaves = std::collections::HashSet::with_capacity(1);
    leaves.insert(target);
    let pids: Vec<u32> = running_programs_matching(&leaves)
        .into_iter()
        .filter(|(_, running)| running.eq_ignore_ascii_case(path))
        .map(|(pid, _)| pid)
        .collect();
    if pids.is_empty() {
        return true;
    }
    unsafe extern "system" fn ask(hwnd: HWND, data: LPARAM) -> BOOL {
        // SAFETY: `data` is the address of `pids` for this enumeration.
        let pids = unsafe { &*(data.0 as *const Vec<u32>) };
        let mut pid = 0u32;
        // SAFETY: Plain window queries; the message is posted by value.
        unsafe {
            GetWindowThreadProcessId(hwnd, Some(&raw mut pid));
            if pids.contains(&pid) {
                let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
        BOOL(1)
    }
    // SAFETY: `pids` outlives the synchronous enumeration.
    unsafe {
        let _ = EnumWindows(Some(ask), LPARAM(&raw const pids as isize));
    }
    true
}

/// Closes the program at `path` for good: asks each of its windows (hidden
/// ones too, where tray apps keep theirs) to close, so that it can save what
/// it has, and ends whatever is still running after a moment, as Task
/// Manager does. Its helpers go with it (see [`helpers`]). Whether nothing
/// is left: a program running as administrator cannot be ended from here.
/// Blocks: call it off the UI thread.
#[cfg(not(feature = "game-safe"))]
pub fn quit(path: &str) -> bool {
    let programs = running_programs();
    let mut pids: Vec<u32> = programs
        .iter()
        .filter(|(_, running)| running.eq_ignore_ascii_case(path))
        .map(|(pid, _)| *pid)
        .collect();
    // Before it closes: then nobody could tell whose helpers they were.
    let helpers = helpers(path, &pids, &programs, &parents(), &Places::here());
    unsafe extern "system" fn ask(hwnd: HWND, data: LPARAM) -> BOOL {
        // SAFETY: `data` is the address of `pids` for this enumeration.
        let pids = unsafe { &*(data.0 as *const Vec<u32>) };
        let mut pid = 0u32;
        // SAFETY: Plain window queries; the message is posted by value.
        unsafe {
            GetWindowThreadProcessId(hwnd, Some(&raw mut pid));
            if pids.contains(&pid) {
                let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
        BOOL(1)
    }
    // What the user has open of its own (a game, for a launcher) stays.
    let visible = visible_window_pids();
    let helpers: Vec<u32> = helpers
        .into_iter()
        .filter(|pid| !visible.contains(pid))
        .collect();
    let expected: std::collections::HashMap<u32, &str> = programs
        .iter()
        .map(|(pid, p)| (*pid, p.as_str()))
        .collect();
    let mut all = true;
    // SAFETY: `pids` outlives the enumeration, which is synchronous. Handles
    // are verified against their expected image path before waiting/terminating,
    // preventing PID-reuse termination of an unrelated process.
    unsafe {
        let asked = pids.clone();
        pids.extend(helpers);
        let mut open = Vec::new();
        for pid in pids {
            match OpenProcess(
                PROCESS_SYNCHRONIZE | PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION,
                false,
                pid,
            ) {
                Ok(process) => {
                    let mut buf = [0u16; 1024];
                    let mut len = buf.len() as u32;
                    let matches = QueryFullProcessImageNameW(
                        process,
                        PROCESS_NAME_WIN32,
                        PWSTR(buf.as_mut_ptr()),
                        &raw mut len,
                    )
                    .is_ok()
                        && expected.get(&pid).is_some_and(|want| {
                            String::from_utf16_lossy(&buf[..len as usize]).eq_ignore_ascii_case(want)
                        });
                    if matches {
                        open.push(process);
                    } else {
                        let _ = CloseHandle(process);
                    }
                }
                Err(error) => {
                    all = false;
                    crate::log::line(&format!("tray: cannot end {path} ({pid}): {error}"));
                }
            }
        }
        let _ = EnumWindows(Some(ask), LPARAM(&raw const asked as isize));
        let end = Instant::now() + GRACE;
        for process in open {
            let left = end.saturating_duration_since(Instant::now()).as_millis() as u32;
            if WaitForSingleObject(process, left) != WAIT_OBJECT_0
                && let Err(error) = TerminateProcess(process, 0)
                // It may have closed just now.
                && WaitForSingleObject(process, 500) != WAIT_OBJECT_0
            {
                all = false;
                crate::log::line(&format!("tray: cannot end {path}: {error}"));
            }
            let _ = CloseHandle(process);
        }
    }
    all
}

/// The processes started by `pids`, or by those in turn, whose program is in
/// the folder of `path`: what a launcher or a browser inside an app leaves
/// behind. What it started from elsewhere is another program.
#[cfg(any(not(feature = "game-safe"), test))]
fn helpers(
    path: &str,
    pids: &[u32],
    programs: &[(u32, String)],
    parents: &[(u32, u32)],
    places: &Places,
) -> Vec<u32> {
    let Some((folder, _)) = path.rsplit_once('\\') else {
        return Vec::new();
    };
    let folder = format!("{}\\", folder.to_lowercase());
    // Windows' own programs live together: none is another's helper.
    if folder.starts_with(&places.windows) {
        return Vec::new();
    }
    let mut family = pids.to_vec();
    // In a folder that is only the app's, also those left by one that closed.
    let own = |root: &String| folder.len() > root.len() && folder.starts_with(root);
    if places.apps.iter().any(own) {
        let alone = |pid: u32| {
            parents
                .iter()
                .find(|(p, _)| *p == pid)
                .is_some_and(|(_, of)| !parents.iter().any(|(p, _)| p == of))
        };
        for (pid, program) in programs {
            if program.to_lowercase().starts_with(&folder) && !family.contains(pid) && alone(*pid) {
                family.push(*pid);
            }
        }
    }
    let mut next = 0;
    while let Some(&parent) = family.get(next) {
        next += 1;
        for &(pid, _) in parents.iter().filter(|(_, of)| *of == parent) {
            let ours = programs
                .iter()
                .any(|(p, program)| *p == pid && program.to_lowercase().starts_with(&folder));
            if ours && !family.contains(&pid) {
                family.push(pid);
            }
        }
    }
    family.split_off(pids.len())
}

/// Folders that say whose the programs in them are; lower case, ending in `\`.
#[cfg(any(not(feature = "game-safe"), test))]
struct Places {
    windows: String,
    /// Where each installed app has a folder of its own.
    apps: Vec<String>,
}

#[cfg(not(feature = "game-safe"))]
impl Places {
    fn here() -> Self {
        let folder = |name: &str| {
            let path = std::env::var(name).ok()?.to_lowercase();
            (!path.is_empty()).then(|| format!("{}\\", path.trim_end_matches('\\')))
        };
        Self {
            windows: folder("SystemRoot").unwrap_or_else(|| r"c:\windows\".into()),
            apps: ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"]
                .into_iter()
                .filter_map(folder)
                .collect(),
        }
    }
}

/// Every process with the one that started it.
#[cfg(not(feature = "game-safe"))]
fn parents() -> Vec<(u32, u32)> {
    let mut all = Vec::new();
    // SAFETY: A snapshot read into an entry of the size it says, and closed.
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return all;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut more = Process32FirstW(snapshot, &raw mut entry).is_ok();
        while more {
            all.push((entry.th32ProcessID, entry.th32ParentProcessID));
            more = Process32NextW(snapshot, &raw mut entry).is_ok();
        }
        let _ = CloseHandle(snapshot);
    }
    all
}

/// PIDs of processes that currently own a visible, titled, non-cloaked window.
#[cfg(any(not(feature = "game-safe"), test))]
fn visible_window_pids() -> std::collections::HashSet<u32> {
    unsafe extern "system" fn look(hwnd: HWND, data: LPARAM) -> BOOL {
        // SAFETY: `data` points to `found` for the duration of this synchronous enum.
        let found = unsafe { &mut *(data.0 as *mut std::collections::HashSet<u32>) };
        // SAFETY: Plain window queries.
        unsafe {
            if IsWindowVisible(hwnd).as_bool()
                && GetWindowTextLengthW(hwnd) > 0
                && !crate::tracker::is_cloaked(hwnd)
            {
                let mut pid = 0u32;
                GetWindowThreadProcessId(hwnd, Some(&raw mut pid));
                if pid != 0 {
                    found.insert(pid);
                }
            }
        }
        BOOL(1)
    }
    let mut found = std::collections::HashSet::new();
    // SAFETY: `found` outlives the synchronous enumeration.
    unsafe {
        let _ = EnumWindows(Some(look), LPARAM(&raw mut found as isize));
    }
    found
}

use crate::{icons::IconImage, imagery};

/// An app with a tray icon whose program is running.
pub struct TrayApp {
    /// The running program's full path (opens it again).
    pub path: String,
    /// Its tooltip's first line, or the program's name.
    pub name: String,
    pub icon: Option<IconImage>,
}

/// The tray's apps, in the order Windows lists them.
#[must_use]
pub fn running() -> Vec<TrayApp> {
    let items = entry_stubs();
    #[cfg(feature = "game-safe")]
    let processes = {
        let leaves: std::collections::HashSet<String> = items
            .iter()
            .map(|entry| leaf(&entry.program))
            .filter(|name| !name.is_empty() && name != "explorer.exe")
            .collect();
        running_programs_matching(&leaves)
    };
    #[cfg(not(feature = "game-safe"))]
    let processes = running_programs();
    let processes_lower: Vec<(String, &str)> = processes
        .iter()
        .map(|(_, path)| (path.to_lowercase(), path.as_str()))
        .collect();
    let mut seen = std::collections::HashSet::new();
    let mut matched = Vec::new();
    for entry in items {
        // Explorer draws the system's own icons (volume, network…).
        if leaf(&entry.program) == "explorer.exe" {
            continue;
        }
        let Some((path_lower, path)) = processes_lower
            .iter()
            .find(|(lower, _)| same_program_lower(&entry.program, lower))
        else {
            continue;
        };
        if !seen.insert(path_lower.clone()) {
            continue;
        }
        matched.push((entry.subkey, (*path).to_string()));
    }
    if matched.is_empty() {
        return Vec::new();
    }
    // Only open/read tooltips and potentially large IconSnapshot blobs for
    // programs that are actually running.
    let mut apps = Vec::with_capacity(matched.len());
    // SAFETY: Registry handle is closed before returning.
    unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, SETTINGS, None, KEY_READ, &raw mut key) != ERROR_SUCCESS
        {
            return apps;
        }
        for (sub, path) in matched {
            let tooltip = string(key, &sub, w!("InitialTooltip")).unwrap_or_default();
            let icon = binary(key, &sub, w!("IconSnapshot"));
            let name = tooltip
                .lines()
                .next()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map_or_else(|| stem(&path), str::to_string);
            apps.push(TrayApp {
                path,
                name,
                icon: icon.and_then(|png| imagery::decode(&png, 64, 1_000_000)),
            });
        }
        let _ = RegCloseKey(key);
    }
    apps
}

fn same_program_lower(program: &str, path_lower: &str) -> bool {
    let program = program.trim().to_lowercase().replace('/', "\\");
    match program
        .strip_prefix('{')
        .and_then(|rest| rest.split_once('}'))
    {
        Some((_, rest)) if rest.len() > 1 && rest.starts_with('\\') => path_lower.ends_with(rest),
        _ => !program.is_empty() && path_lower == program,
    }
}

/// Whether the registry's `program` is the running `path`. The registry
/// writes known folders as GUIDs (`{…}\Steam\steam.exe`), so what follows
/// the GUID must end the path; a plain path must be the whole path.
#[cfg(test)]
fn same_program(program: &str, path: &str) -> bool {
    same_program_lower(program, &path.to_lowercase())
}

/// The file name of a path, lower case (`C:\A\Steam.exe` → `steam.exe`).
fn leaf(path: &str) -> String {
    path.rsplit(['\\', '/'])
        .next()
        .unwrap_or_default()
        .trim()
        .to_lowercase()
}

/// The file name without its extension, as written.
fn stem(path: &str) -> String {
    let file = path.rsplit(['\\', '/']).next().unwrap_or_default();
    file.rsplit_once('.')
        .map_or(file, |(stem, _)| stem)
        .to_string()
}

struct EntryStub {
    subkey: HSTRING,
    program: String,
}

const SETTINGS: PCWSTR = w!(r"Control Panel\NotifyIconSettings");

fn entry_stubs() -> Vec<EntryStub> {
    let mut out = Vec::new();
    // SAFETY: Registry reads into buffers of the sizes passed; the key is
    // closed before returning.
    unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, SETTINGS, None, KEY_READ, &raw mut key) != ERROR_SUCCESS
        {
            return out;
        }
        for index in 0..u32::MAX {
            let mut name = [0u16; 128];
            let mut len = name.len() as u32;
            if RegEnumKeyExW(
                key,
                index,
                Some(PWSTR(name.as_mut_ptr())),
                &raw mut len,
                None,
                None,
                None,
                None,
            ) != ERROR_SUCCESS
            {
                break;
            }
            let subkey = HSTRING::from_wide(&name[..len as usize]);
            let Some(program) = string(key, &subkey, w!("ExecutablePath")) else {
                continue;
            };
            out.push(EntryStub { subkey, program });
        }
        let _ = RegCloseKey(key);
    }
    out
}

/// # Safety
/// `key` is an open registry key.
unsafe fn string(key: HKEY, sub: &HSTRING, value: PCWSTR) -> Option<String> {
    let mut buffer = [0u16; 1024];
    let mut size = (buffer.len() * 2) as u32;
    // SAFETY: Reads at most `size` bytes into `buffer`.
    let result = unsafe {
        RegGetValueW(
            key,
            sub,
            value,
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&raw mut size),
        )
    };
    if result != ERROR_SUCCESS {
        return None;
    }
    let chars = (size as usize / 2).saturating_sub(1);
    Some(String::from_utf16_lossy(&buffer[..chars.min(buffer.len())]))
}

/// # Safety
/// `key` is an open registry key.
unsafe fn binary(key: HKEY, sub: &HSTRING, value: PCWSTR) -> Option<Vec<u8>> {
    let mut size = 0u32;
    // SAFETY: A size query, then a read into a buffer of that size.
    unsafe {
        if RegGetValueW(
            key,
            sub,
            value,
            RRF_RT_REG_BINARY,
            None,
            None,
            Some(&raw mut size),
        ) != ERROR_SUCCESS
            || size == 0
            || size > 1024 * 1024
        {
            return None;
        }
        let mut bytes = vec![0u8; size as usize];
        if RegGetValueW(
            key,
            sub,
            value,
            RRF_RT_REG_BINARY,
            None,
            Some(bytes.as_mut_ptr().cast()),
            Some(&raw mut size),
        ) != ERROR_SUCCESS
        {
            return None;
        }
        bytes.truncate(size as usize);
        Some(bytes)
    }
}

/// Running programs whose executable filename matches `leaves`, resolved
/// without calling `OpenProcess` on unrelated processes (games, anti-cheats).
#[cfg(feature = "game-safe")]
fn running_programs_matching(leaves: &std::collections::HashSet<String>) -> Vec<(u32, String)> {
    let mut map = Vec::new();
    if leaves.is_empty()
        || crate::tracker::is_game_paused()
        || crate::tracker::is_anti_cheat_active()
    {
        return map;
    }
    // SAFETY: Snapshot and process handles are closed before returning.
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return map;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut more = Process32FirstW(snapshot, &raw mut entry).is_ok();
        while more {
            let pid = entry.th32ProcessID;
            let end = entry
                .szExeFile
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(entry.szExeFile.len());
            let name = String::from_utf16_lossy(&entry.szExeFile[..end]).to_lowercase();
            if leaves.contains(&name)
                && !crate::tracker::is_protected_pid(pid)
                && let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid)
            {
                let mut buffer = [0u16; 1024];
                let mut len = buffer.len() as u32;
                if QueryFullProcessImageNameW(
                    process,
                    PROCESS_NAME_WIN32,
                    PWSTR(buffer.as_mut_ptr()),
                    &raw mut len,
                )
                .is_ok()
                {
                    map.push((pid, String::from_utf16_lossy(&buffer[..len as usize])));
                }
                let _ = CloseHandle(process);
            }
            more = Process32NextW(snapshot, &raw mut entry).is_ok();
        }
        let _ = CloseHandle(snapshot);
    }
    map
}

/// Every running program: its process id and full path.
#[cfg(not(feature = "game-safe"))]
fn running_programs() -> Vec<(u32, String)> {
    let mut map = Vec::new();
    let mut pids = vec![0u32; 4096];
    let mut needed = 0u32;
    // SAFETY: The id buffer has the size passed; each process handle is
    // closed after its name is read.
    unsafe {
        if !K32EnumProcesses(pids.as_mut_ptr(), (pids.len() * 4) as u32, &raw mut needed).as_bool()
        {
            return map;
        }
        pids.truncate(needed as usize / 4);
        for pid in pids {
            let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
                continue;
            };
            let mut buffer = [0u16; 1024];
            let mut len = buffer.len() as u32;
            if QueryFullProcessImageNameW(
                process,
                PROCESS_NAME_WIN32,
                PWSTR(buffer.as_mut_ptr()),
                &raw mut len,
            )
            .is_ok()
            {
                map.push((pid, String::from_utf16_lossy(&buffer[..len as usize])));
            }
            let _ = CloseHandle(process);
        }
    }
    map
}

#[cfg(test)]
mod tests {
    #[cfg(not(feature = "game-safe"))]
    use super::quit;
    use super::{Places, helpers, leaf, same_program, stem, visible_window_pids};

    #[cfg(not(feature = "game-safe"))]
    #[test]
    fn closing_a_program_ends_it_and_its_helpers() -> std::io::Result<()> {
        use std::{fs, os::windows::process::CommandExt, process};
        // Programs that no message closes: consoles waiting to be written to.
        let folder = std::env::temp_dir().join(format!("norbanner-quit-{}", process::id()));
        fs::create_dir_all(folder.join("bin"))?;
        let shell = std::env::var_os("ComSpec").unwrap_or_default();
        let (tool, helper) = (folder.join("tool.exe"), folder.join("bin\\helper.exe"));
        fs::copy(&shell, &tool)?;
        fs::copy(&shell, &helper)?;
        let mut child = process::Command::new(&tool)
            .args(["/d", "/c", "bin\\helper.exe /d /k"])
            .current_dir(&folder)
            .stdin(process::Stdio::piped())
            .stdout(process::Stdio::null())
            .creation_flags(0x0800_0000)
            .spawn()?;
        let running = |path: &std::path::Path| {
            let path = path.to_string_lossy();
            super::running_programs()
                .iter()
                .any(|(_, program)| program.eq_ignore_ascii_case(&path))
        };
        let start = std::time::Instant::now();
        while !running(&helper) && start.elapsed().as_secs() < 10 {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let began = running(&tool) && running(&helper);
        let ended = quit(&tool.to_string_lossy());
        child.wait()?;
        let left = running(&tool) || running(&helper);
        let _ = fs::remove_dir_all(folder);
        assert!(began && ended && !left);
        Ok(())
    }

    #[test]
    fn helpers_are_what_a_program_started_from_its_own_folder() {
        let programs = [
            (1, r"C:\App\app.exe".to_string()),
            (2, r"C:\App\bin\web.exe".to_string()),
            (3, r"C:\App\bin\gpu.exe".to_string()),
            (4, r"C:\Other\game.exe".to_string()),
            (5, r"C:\App\bin\web.exe".to_string()),
        ];
        // The last one was started by someone else.
        let parents = [(1, 9), (2, 1), (3, 2), (4, 1), (5, 9), (9, 1)];
        let places = |apps: &str| Places {
            windows: r"c:\windows\".into(),
            apps: vec![apps.into()],
        };
        let find = |parents: &[(u32, u32)], places: &Places| {
            helpers(r"c:\app\app.exe", &[1], &programs, parents, places)
        };
        assert_eq!(find(&parents, &places(r"d:\")), [2, 3]);
        // The one that started it closed: it is the app's, if the folder is.
        let left = [(1, 9), (2, 1), (3, 2), (4, 1), (5, 8), (9, 1)];
        assert_eq!(find(&left, &places(r"d:\")), [2, 3]);
        assert_eq!(find(&left, &places(r"c:\")), [5, 2, 3]);
        // Never among Windows' own.
        let system = [
            (1, r"C:\Windows\System32\tray.exe".to_string()),
            (2, r"C:\Windows\System32\other.exe".to_string()),
        ];
        let path = r"C:\Windows\System32\tray.exe";
        assert!(helpers(path, &[1], &system, &[(1, 9), (2, 1)], &places(r"c:\")).is_empty());
    }

    #[test]
    fn a_program_showing_a_window_is_told_from_one_that_hid() -> windows::core::Result<()> {
        use windows::{
            Win32::UI::WindowsAndMessaging::{
                CreateWindowExW, DestroyWindow, SW_HIDE, SW_SHOWNOACTIVATE, ShowWindow,
                WS_EX_NOACTIVATE, WS_POPUP,
            },
            core::w,
        };
        let pid = [std::process::id()];
        // SAFETY: A window of this test, destroyed before it ends.
        let (hidden, shown, hidden_again) = unsafe {
            let window = CreateWindowExW(
                WS_EX_NOACTIVATE,
                w!("STATIC"),
                w!("Save changes?"),
                WS_POPUP,
                0,
                0,
                20,
                20,
                None,
                None,
                None,
                None,
            )?;
            let hidden = visible_window_pids().contains(&pid[0]);
            let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
            let shown = visible_window_pids().contains(&pid[0]);
            let _ = ShowWindow(window, SW_HIDE);
            let again = visible_window_pids().contains(&pid[0]);
            DestroyWindow(window)?;
            (hidden, shown, again)
        };
        assert!(!hidden && shown && !hidden_again);
        Ok(())
    }

    #[test]
    fn names_programs() {
        assert_eq!(leaf(r"{GUID}\Some App\App.EXE"), "app.exe");
        assert_eq!(leaf("plain.exe"), "plain.exe");
        assert_eq!(stem(r"C:\Tools\My Tool.exe"), "My Tool");
        assert_eq!(stem("noext"), "noext");
    }

    #[test]
    fn matches_programs_by_their_path() {
        let packaged = r"{6D809377-0000}\WindowsApps\Some_1.0_x64\app\tool.exe";
        assert!(same_program(
            packaged,
            r"C:\Program Files\WindowsApps\Some_1.0_x64\app\Tool.exe"
        ));
        // The same file name, another program.
        assert!(!same_program(packaged, r"C:\Users\me\bin\tool.exe"));
        assert!(same_program(r"C:\A\b.exe", r"c:\a\B.EXE"));
        assert!(!same_program(r"C:\A\b.exe", r"C:\X\b.exe"));
        assert!(!same_program("", r"C:\A\b.exe"));
    }
}
