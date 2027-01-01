//! What the user chose, in `%APPDATA%\Norbanner\plugins\frames.json`.

use std::{fs, path::PathBuf};

use serde::{Deserialize, Serialize};

use crate::{frames::named, steam::Item, words::Lang};

/// What `avatar` says when it is one of Steam's.
const STEAM: &str = "steam";

/// The paces, and how quick each one goes.
pub const PACES: [(&str, f64); 4] = [
    ("still", 0.0),
    ("slow", 0.55),
    ("normal", 1.0),
    ("fast", 1.6),
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// The frame around the user's picture; empty for none.
    pub avatar: String,
    /// The last one chosen of Steam's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub steam: Option<Item>,
    pub pace: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            avatar: "titanium".into(),
            steam: None,
            pace: "normal".into(),
        }
    }
}

fn norbanner() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Norbanner")
}

/// Something of Norbanner's own settings.
fn chosen(group: &str, key: &str) -> Option<String> {
    let all = fs::read(norbanner().join("shell.json")).ok()?;
    let all: serde_json::Value = serde_json::from_slice(&all).ok()?;
    Some(all.get(group)?.get(key)?.as_str()?.to_owned())
}

impl Settings {
    /// Another place in `NORBANNER_FRAMES_SETTINGS`, to try things.
    fn file() -> PathBuf {
        std::env::var_os("NORBANNER_FRAMES_SETTINGS")
            .map_or_else(|| norbanner().join("plugins/frames.json"), PathBuf::from)
    }

    /// None the first time.
    pub fn load() -> Option<Self> {
        let bytes = fs::read(Self::file()).ok()?;
        Some(serde_json::from_slice(&bytes).unwrap_or_default())
    }

    /// Through a temporary file, so a crash halfway leaves the old one.
    pub fn save(&self) {
        let file = Self::file();
        let temporary = file.with_extension("tmp");
        let Ok(bytes) = serde_json::to_vec_pretty(self) else {
            return;
        };
        if let Some(folder) = file.parent()
            && fs::create_dir_all(folder).is_ok()
            && fs::write(&temporary, bytes).is_ok()
        {
            let _ = fs::rename(temporary, file);
        }
    }

    /// The frame around the picture, if it has one.
    pub fn frame(&self) -> Option<usize> {
        named(&self.avatar)
    }

    pub fn put(&mut self, frame: Option<usize>) {
        self.avatar = frame.map_or("", |i| crate::frames::FRAMES[i].key).into();
    }

    /// Steam's frame around the picture, if it has one of those.
    pub fn steam(&self) -> Option<&Item> {
        let on = self.avatar == STEAM;
        self.steam.as_ref().filter(|item| on && item.is_sound())
    }

    pub fn put_steam(&mut self, item: Item) {
        self.avatar = STEAM.into();
        self.steam = Some(item);
    }

    pub fn pace(&self) -> f64 {
        let pace = PACES.iter().find(|(name, _)| *name == self.pace);
        pace.map_or(1.0, |(_, pace)| *pace)
    }
}

/// The language chosen in Norbanner, or Windows'.
pub fn language() -> Lang {
    if let Some(code) = chosen("general", "language").filter(|code| code != "system") {
        return Lang::of(&code);
    }
    let mut name = [0_u16; 85];
    // SAFETY: The buffer is as long as Windows asks for.
    let length = unsafe { windows::Win32::Globalization::GetUserDefaultLocaleName(&mut name) };
    Lang::of(&String::from_utf16_lossy(
        &name[..usize::try_from(length).unwrap_or(0)],
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_not_known_is_the_usual() {
        let odd: Settings =
            serde_json::from_str(r#"{"avatar":"nothing","pace":"never"}"#).unwrap_or_default();
        assert_eq!(odd.frame(), None);
        assert_eq!(odd.pace(), 1.0);
        assert_eq!(Settings::default().frame(), named("titanium"));
    }

    #[test]
    fn a_frame_is_put_and_taken_away() {
        let mut some = Settings::default();
        some.put(named("comet"));
        assert_eq!(
            (some.avatar.as_str(), some.frame()),
            ("comet", named("comet"))
        );
        some.put(None);
        assert_eq!(some.frame(), None);
        some.put_steam(Item {
            moving: "0".repeat(40) + ".png",
            ..Item::default()
        });
        assert!(some.steam().is_some() && some.frame().is_none());
        some.put(named("comet"));
        assert!(some.steam().is_none());
    }
}
