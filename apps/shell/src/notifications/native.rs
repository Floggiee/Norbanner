//! Recognizes the shell's native toast popup without touching the Windows
//! notification store or its other panels.

use std::sync::atomic::{AtomicBool, Ordering};

#[cfg(not(feature = "game-safe"))]
use windows::Win32::{
    Foundation::CloseHandle,
    System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        QueryFullProcessImageNameW,
    },
};
use windows::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{
        GetClassNameW, GetWindowThreadProcessId, InternalGetWindowText, IsWindowVisible, SW_HIDE,
        ShowWindowAsync,
    },
};
#[cfg(not(feature = "game-safe"))]
use windows::core::PWSTR;

static REPLACING: AtomicBool = AtomicBool::new(false);

pub(crate) fn set_replacing_banners(replacing: bool) {
    REPLACING.store(replacing, Ordering::Relaxed);
}

pub(crate) fn hide_if_toast(hwnd: HWND) -> bool {
    if !REPLACING.load(Ordering::Relaxed) {
        return false;
    }
    let mut buffer = [0u16; 64];
    // SAFETY: Bounded queries on the window supplied by the WinEvent hook.
    unsafe {
        let len = GetClassNameW(hwnd, &mut buffer).max(0) as usize;
        if String::from_utf16_lossy(&buffer[..len]) != "Windows.UI.Core.CoreWindow" {
            return false;
        }
        if !IsWindowVisible(hwnd).as_bool() {
            return false;
        }
        let len = InternalGetWindowText(hwnd, &mut buffer).max(0) as usize;
        // The banner and the notification center share a class and owner.
        // Require the banner's title as well, and fail open on unknown titles.
        if !matches!(
            String::from_utf16_lossy(&buffer[..len]).trim_matches(['\u{200e}', '\u{200f}']),
            "New notification"
                | "Neue Benachrichtigung"
                | "Nouvelle notification"
                | "Nueva notificación"
                | "Notificación nueva"
                | "Nova notificação"
                | "Notifica nuova"
                | "Nieuwe melding"
                | "Nowe powiadomienie"
                | "Новое уведомление"
                | "新通知"
                | "新しい通知"
                | "새 알림"
                | "إعلام جديد"
                | "नई अधिसूचना"
                | "নতুন বিজ্ঞপ্তি"
        ) {
            return false;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return false;
        }
        #[cfg(feature = "game-safe")]
        let shell = norbanner_shell::tracker::process_name_by_pid(pid)
            .is_some_and(|name| name.eq_ignore_ascii_case("shellexperiencehost.exe"));
        #[cfg(not(feature = "game-safe"))]
        let shell = {
            let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
                return false;
            };
            let mut path = [0u16; 1024];
            let mut length = path.len() as u32;
            let image = QueryFullProcessImageNameW(
                process,
                PROCESS_NAME_WIN32,
                PWSTR(path.as_mut_ptr()),
                &mut length,
            );
            let _ = CloseHandle(process);
            if image.is_err() {
                return false;
            }
            let path = String::from_utf16_lossy(&path[..length as usize]);
            path.rsplit('\\')
                .next()
                .is_some_and(|name| name.eq_ignore_ascii_case("ShellExperienceHost.exe"))
        };
        // Only hide this showing. Explorer remains free to show later toasts
        // after Norbanner exits or the replacement is turned off.
        shell && ShowWindowAsync(hwnd, SW_HIDE).as_bool()
    }
}
