//! Whether a plugin is open, and closing it as its own window would: it may
//! save, ask or say goodbye.

use std::{
    path::Path,
    time::{Duration, Instant},
};

#[cfg(not(feature = "game-safe"))]
use windows::Win32::System::ProcessStatus::EnumProcesses;
use windows::{
    Win32::{
        Foundation::{CloseHandle, HWND, LPARAM, MAX_PATH, WPARAM},
        System::Threading::{
            OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
            QueryFullProcessImageNameW,
        },
        UI::WindowsAndMessaging::{EnumWindows, GetWindowThreadProcessId, PostMessageW, WM_CLOSE},
    },
    core::{BOOL, PWSTR},
};

/// What a process runs.
fn program(pid: u32) -> Option<String> {
    #[cfg(feature = "game-safe")]
    if crate::tracker::is_protected_pid(pid) || crate::tracker::is_fullscreen_pid(pid) {
        return None;
    }
    // SAFETY: The handle is closed here; the buffer is as long as told.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut path = [0_u16; 2 * MAX_PATH as usize];
        let mut length = path.len() as u32;
        let read = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(path.as_mut_ptr()),
            &mut length,
        );
        let _ = CloseHandle(process);
        read.ok()?;
        Some(String::from_utf16_lossy(&path[..length as usize]))
    }
}

/// Returns `(pid, full_path)` for running processes whose filename matches one
/// of `target_names` (case-insensitive), using a single ToolHelp snapshot so
/// `OpenProcess` is only called on matching plugin processes under `game-safe`.
#[cfg(feature = "game-safe")]
pub fn matching_names(target_names: &[&str]) -> Vec<(u32, String)> {
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };

    if target_names.is_empty()
        || crate::tracker::is_game_paused()
        || crate::tracker::is_anti_cheat_active()
    {
        return Vec::new();
    }
    let mut matched_pids = Vec::new();
    // SAFETY: Read-only ToolHelp snapshot; closed before returning.
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return Vec::new();
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut more = Process32FirstW(snapshot, &raw mut entry).is_ok();
        while more {
            let pid = entry.th32ProcessID;
            if pid != 0 {
                let end = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let wide = &entry.szExeFile[..end];
                let hit = target_names.iter().any(|target| {
                    wide.len() == target.len()
                        && wide
                            .iter()
                            .zip(target.bytes())
                            .all(|(&w, b)| w <= 0x7f && (w as u8).eq_ignore_ascii_case(&b))
                });
                if hit {
                    matched_pids.push(pid);
                }
            }
            more = Process32NextW(snapshot, &raw mut entry).is_ok();
        }
        let _ = CloseHandle(snapshot);
    }
    matched_pids
        .into_iter()
        .filter_map(|pid| Some((pid, program(pid)?)))
        .collect()
}

/// Every process with the program it runs.
#[cfg(not(feature = "game-safe"))]
pub fn all() -> Vec<(u32, String)> {
    let mut pids = vec![0_u32; 4096];
    let mut bytes = 0;
    // SAFETY: The list is as large as told.
    let listed = unsafe {
        EnumProcesses(
            pids.as_mut_ptr(),
            size_of_val(pids.as_slice()) as u32,
            &mut bytes,
        )
    };
    if listed.is_err() {
        return Vec::new();
    }
    pids.truncate(bytes as usize / size_of::<u32>());
    pids.into_iter()
        .filter(|pid| *pid != 0)
        .filter_map(|pid| Some((pid, program(pid)?)))
        .collect()
}

/// The processes of the program at `path`.
pub fn of(path: &str) -> Vec<u32> {
    if path.is_empty() {
        return Vec::new();
    }
    let path = Path::new(path);
    #[cfg(feature = "game-safe")]
    {
        let Some(target_name) = path.file_name().and_then(|n| n.to_str()) else {
            return Vec::new();
        };
        return matching_names(&[target_name])
            .into_iter()
            .filter(|(_, p)| {
                path.as_os_str()
                    .eq_ignore_ascii_case(Path::new(p).as_os_str())
            })
            .map(|(pid, _)| pid)
            .collect();
    }
    #[cfg(not(feature = "game-safe"))]
    all()
        .into_iter()
        .filter(|(_, p)| {
            path.as_os_str()
                .eq_ignore_ascii_case(Path::new(p).as_os_str())
        })
        .map(|(pid, _)| pid)
        .collect()
}

/// Asks the program at `path` to close and waits a few seconds for it.
/// Whether it is closed.
pub fn close(path: &str) -> bool {
    #[cfg(feature = "game-safe")]
    if crate::tracker::is_game_paused() || crate::tracker::is_anti_cheat_active() {
        return false;
    }
    unsafe extern "system" fn each(hwnd: HWND, pids: LPARAM) -> BOOL {
        // SAFETY: `pids` is the list below, which outlives the enumeration.
        let pids = unsafe { &*(pids.0 as *const Vec<u32>) };
        let mut pid = 0;
        // SAFETY: Read-only query, and a message that only asks.
        unsafe {
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pids.contains(&pid) {
                let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
        true.into()
    }
    let pids = of(path);
    if pids.is_empty() {
        return true;
    }
    // SAFETY: The callback only reads the list.
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&raw const pids as isize));
    }
    let asked = Instant::now();
    while asked.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(100));
        if of(path).is_empty() {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    #[test]
    fn this_program_is_running_and_another_is_not() -> std::io::Result<()> {
        let me = std::env::current_exe()?;
        assert!(super::of(&me.display().to_string()).contains(&std::process::id()));
        assert!(super::of("C:\\nowhere\\nothing.exe").is_empty());
        assert!(super::close("C:\\nowhere\\nothing.exe"));
        Ok(())
    }
}
