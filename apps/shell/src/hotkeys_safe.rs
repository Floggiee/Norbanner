//! Global shortcuts for `--features game-safe` builds.
//!
//! Uses only standard Win32 `RegisterHotKey` / `UnregisterHotKey`:
//! - Zero `SetWindowsHookExW` (`WH_KEYBOARD_LL`)
//! - Zero `SendInput`
//! - Zero synthetic input or global key interception
//!
//! `Super + <key>` hold-chords and bare Windows-key taps are intentionally
//! absent in this profile; bind shortcuts as standard chords (e.g. `alt+space`,
//! `alt+apps`, `ctrl+alt+d`).

use std::sync::atomic::{AtomicBool, Ordering};

use windows::Win32::{
    Foundation::HWND,
    UI::Input::KeyboardAndMouse::{
        HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, RegisterHotKey,
        UnregisterHotKey, VIRTUAL_KEY, VK_APPS, VK_DOWN, VK_LEFT, VK_RIGHT, VK_UP, VK_VOLUME_DOWN,
        VK_VOLUME_MUTE, VK_VOLUME_UP,
    },
};

#[derive(Clone, Copy, Debug, Default)]
pub struct CustomSuper<'a> {
    pub enabled: bool,
    pub chord: &'a str,
    pub numbers_enabled: bool,
    pub number_desktops: bool,
    pub workspace_numbers_modifier: &'a str,
    pub volume_keys: bool,
}

static SUPER_NUMBERS_ENABLED: AtomicBool = AtomicBool::new(false);
static SUPER_NUMBER_DESKTOPS: AtomicBool = AtomicBool::new(false);

pub const HOTKEY_LAUNCHER: i32 = 1;
pub const HOTKEY_SESSION: i32 = 2;
pub const HOTKEY_SUPER: i32 = 3;
pub const HOTKEY_VOLUME_UP: i32 = 10;
pub const HOTKEY_VOLUME_DOWN: i32 = 11;
pub const HOTKEY_VOLUME_MUTE: i32 = 12;
/// Direct workspace hotkeys (`modifier + 1..9`) registered via `RegisterHotKey`.
pub const HOTKEY_WORKSPACE_BASE: i32 = 20;
/// Shortcuts of launcher commands have ids from here on, in the order they
/// were given to [`Hooks::configure`].
pub const HOTKEY_COMMANDS: i32 = 100;

pub fn set_star_play(_waiting: bool) {}
pub fn set_start_off(_off: bool, _commands: &[&str]) {}
pub fn start_off() -> bool {
    false
}
pub fn set_volume_keys(_enabled: bool) {}
pub fn set_language_key(_enabled: bool) {}
pub fn set_notifications_key(_enabled: bool) {}
pub fn set_instant_workspaces(_enabled: bool) {}
pub fn language_key() -> bool {
    false
}
pub fn super_opens_launcher() -> bool {
    false
}
pub fn set_number_desktops(_enabled: bool) {}
pub fn number_desktops() -> bool {
    false
}
pub fn set_numbers_shown(_shown: bool) {}
pub fn win_held() -> bool {
    false
}
pub fn custom_super_held() -> bool {
    false
}
pub fn custom_super_vk_down() -> bool {
    false
}
pub fn begin_custom_super_hold() {}
pub fn mark_custom_super_used() {}
pub fn custom_super_has_chords() -> bool {
    false
}
pub fn super_numbers_enabled() -> bool {
    SUPER_NUMBERS_ENABLED.load(Ordering::Relaxed)
}
pub fn super_number_desktops() -> bool {
    SUPER_NUMBER_DESKTOPS.load(Ordering::Relaxed)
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

fn parse_workspace_modifier(spec: &str) -> Option<HOT_KEY_MODIFIERS> {
    match spec.trim().to_ascii_lowercase().as_str() {
        "ctrl+win" => Some(MOD_NOREPEAT | MOD_CONTROL | MOD_WIN),
        "ctrl+alt" => Some(MOD_NOREPEAT | MOD_CONTROL | MOD_ALT),
        "alt" => Some(MOD_NOREPEAT | MOD_ALT),
        "" | "none" => None,
        _ => None,
    }
}

fn has_super_token(spec: &str) -> bool {
    spec.to_ascii_lowercase()
        .split('+')
        .map(str::trim)
        .any(|part| part == "super")
}

fn is_windows_navigation(modifiers: HOT_KEY_MODIFIERS, key: u32) -> bool {
    modifiers.0 & MOD_WIN.0 != 0
        && matches!(
            VIRTUAL_KEY(key as u16),
            VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN
        )
}

fn types_nothing(modifiers: HOT_KEY_MODIFIERS, key: u32) -> bool {
    modifiers.0 & (MOD_CONTROL.0 | MOD_ALT.0 | MOD_WIN.0) != 0
        || (0x70..=0x87).contains(&key)
        || key == u32::from(VK_APPS.0)
}

pub struct Hooks {
    hwnd: HWND,
    registered: Vec<i32>,
}

impl Hooks {
    pub fn new(hwnd: HWND) -> Self {
        Self {
            hwnd,
            registered: Vec::new(),
        }
    }

    /// Registers `RegisterHotKey` shortcuts only (no global keyboard hook).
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
        let mut taken = Vec::new();
        let mut custom_super_chord: Option<(HOT_KEY_MODIFIERS, u32)> = None;

        SUPER_NUMBERS_ENABLED.store(
            custom_super.enabled && custom_super.numbers_enabled,
            Ordering::Relaxed,
        );
        SUPER_NUMBER_DESKTOPS.store(custom_super.number_desktops, Ordering::Relaxed);

        if custom_super.volume_keys {
            for (id, mods, vk) in [
                (
                    HOTKEY_VOLUME_UP,
                    HOT_KEY_MODIFIERS(0),
                    u32::from(VK_VOLUME_UP.0),
                ),
                (
                    HOTKEY_VOLUME_DOWN,
                    HOT_KEY_MODIFIERS(0),
                    u32::from(VK_VOLUME_DOWN.0),
                ),
                (
                    HOTKEY_VOLUME_MUTE,
                    MOD_NOREPEAT,
                    u32::from(VK_VOLUME_MUTE.0),
                ),
            ] {
                // SAFETY: Registers standard media volume hotkeys so Explorer's
                // native volume flyout never opens while Norbanner's OSD is on.
                if unsafe { RegisterHotKey(Some(self.hwnd), id, mods, vk) }.is_ok() {
                    self.registered.push(id);
                }
            }
        }

        if let Some(modifiers) = parse_workspace_modifier(custom_super.workspace_numbers_modifier) {
            for n in 0..9i32 {
                let id = HOTKEY_WORKSPACE_BASE + n;
                let vk = u32::from(b'1') + n as u32;
                // SAFETY: Registers a standard modifier+digit hotkey for this window.
                match unsafe { RegisterHotKey(Some(self.hwnd), id, modifiers, vk) } {
                    Ok(()) => self.registered.push(id),
                    Err(_) => {
                        norbanner_shell::log::line(&format!(
                            "workspace shortcut `{}+{}` is taken by another app",
                            custom_super.workspace_numbers_modifier.trim(),
                            n + 1
                        ));
                    }
                }
            }
        }

        if custom_super.enabled {
            let chord = custom_super.chord.trim().to_ascii_lowercase();
            match parse(&chord) {
                Some((modifiers, key))
                    if types_nothing(modifiers, key) && !is_windows_navigation(modifiers, key) =>
                {
                    // SAFETY: Registers the custom Super chord via RegisterHotKey.
                    match unsafe { RegisterHotKey(Some(self.hwnd), HOTKEY_SUPER, modifiers, key) } {
                        Ok(()) => {
                            self.registered.push(HOTKEY_SUPER);
                            custom_super_chord = Some((modifiers, key));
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
            // Hold-chords (`super+d`) require WH_KEYBOARD_LL, which is omitted
            // in game-safe builds; skip them rather than stealing Win+<key>.
            if id >= HOTKEY_COMMANDS && has_super_token(spec) {
                continue;
            }
            let registered = match parse(spec) {
                Some(chord) if id == HOTKEY_LAUNCHER && custom_super_chord == Some(chord) => {
                    continue;
                }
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
                Ok(()) => self.registered.push(id),
                Err(why) => {
                    norbanner_shell::log::line(&format!("shortcut `{spec}` {why}"));
                    taken.push(spec.to_string());
                }
            }
        }
        taken
    }
}

impl Drop for Hooks {
    fn drop(&mut self) {
        self.configure("none", "none", &[], CustomSuper::default());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_game_safe_register_hotkeys() {
        assert_eq!(parse("alt+space"), Some((MOD_NOREPEAT | MOD_ALT, 0x20)));
        assert_eq!(
            parse("alt+apps"),
            Some((MOD_NOREPEAT | MOD_ALT, u32::from(VK_APPS.0)))
        );
        assert_eq!(
            parse("ctrl+alt+d"),
            Some((MOD_NOREPEAT | MOD_CONTROL | MOD_ALT, u32::from(b'D')))
        );
        assert!(has_super_token("super+d"));
        assert!(!has_super_token("ctrl+alt+d"));
    }

    #[test]
    fn parses_workspace_number_modifiers() {
        assert_eq!(
            parse_workspace_modifier("ctrl+win"),
            Some(MOD_NOREPEAT | MOD_CONTROL | MOD_WIN)
        );
        assert_eq!(
            parse_workspace_modifier("CTRL+ALT"),
            Some(MOD_NOREPEAT | MOD_CONTROL | MOD_ALT)
        );
        assert_eq!(parse_workspace_modifier("alt"), Some(MOD_NOREPEAT | MOD_ALT));
        assert_eq!(parse_workspace_modifier("none"), None);
        assert_eq!(parse_workspace_modifier(""), None);
        assert_eq!(parse_workspace_modifier("win"), None);
    }
}
