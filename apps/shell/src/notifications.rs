//! Shared notification history and the two views that display it.

use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    time::{Instant, SystemTime},
};

use norbanner_core::geom::Rect;
use serde::{Deserialize, Serialize};

use crate::{actions::Action, icons, render::paint::TextStyle, state::SystemState, ui::Ui};

mod activation;
pub(crate) use activation::Activation;
pub(crate) mod banners;
mod native;
mod panel;
pub(crate) use panel::{draw_panel, drawer_size, rows, scroll};
mod source;
pub(crate) use native::{hide_if_toast, set_replacing_banners};
pub(crate) use source::watch;

const MAX_BANNERS: usize = 3;
const FILETIME_EPOCH: i64 = 116_444_736_000_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum View {
    Drawer,
    Dashboard,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub(crate) struct Key {
    arrival: i64,
    id: i64,
}

#[derive(Clone, Debug)]
pub(crate) struct Notification {
    pub key: Key,
    app: String,
    title: String,
    body: String,
    activation: Option<Activation>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Preferences {
    quiet: bool,
    read_through: Key,
    cleared_through: Key,
    dismissed: BTreeSet<Key>,
}

struct Banner {
    entry: Notification,
    monitor: isize,
    shown: Instant,
}

#[derive(Default)]
pub(crate) struct Center {
    preferences: Preferences,
    path: PathBuf,
    entries: Vec<Notification>,
    banners: Vec<Banner>,
    newest: Option<Key>,
    fresh_after: Key,
    pub ready: bool,
}

#[cfg(test)]
pub(crate) fn sample(when: u64) -> Notification {
    Notification {
        key: Key {
            arrival: FILETIME_EPOCH + when as i64 * 10_000_000,
            id: 1,
        },
        app: "Calendar".into(),
        title: "Design review".into(),
        body: "Starts in 10 minutes".into(),
        activation: None,
    }
}

impl Center {
    pub fn load(config: &Path) -> Self {
        let path = config.with_file_name("notifications.json");
        let preferences = std::fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self {
            path,
            preferences,
            ..Self::default()
        }
    }

    fn save(&self) {
        use std::sync::{OnceLock, mpsc};
        static WRITER: OnceLock<Option<mpsc::Sender<(PathBuf, Vec<u8>)>>> = OnceLock::new();
        if self.path.as_os_str().is_empty() {
            return;
        }
        let Ok(bytes) = serde_json::to_vec(&self.preferences) else {
            return;
        };
        let tx = WRITER.get_or_init(|| {
            let (send, recv) = mpsc::channel::<(PathBuf, Vec<u8>)>();
            std::thread::Builder::new()
                .name("notifications-save".into())
                .spawn(move || {
                    crate::pace::in_background();
                    while let Ok(first) = recv.recv() {
                        // Coalesce burst saves to the latest snapshot.
                        let (path, bytes) = recv.try_iter().last().unwrap_or(first);
                        let write = || -> anyhow::Result<()> {
                            if let Some(parent) = path.parent() {
                                std::fs::create_dir_all(parent)?;
                            }
                            let temporary = path.with_extension("tmp");
                            std::fs::write(&temporary, &bytes)?;
                            std::fs::rename(&temporary, &path)?;
                            Ok(())
                        };
                        if let Err(error) = write() {
                            norbanner_shell::log::line(&format!(
                                "could not save notification preferences: {error}"
                            ));
                        }
                    }
                })
                .ok()
                .map(|_| send)
        });
        if let Some(tx) = tx {
            let _ = tx.send((self.path.clone(), bytes));
        }
    }

    pub fn reset(&mut self) {
        self.ready = false;
        self.newest = None;
        self.entries.clear();
        self.banners.clear();
    }

    pub fn receive(
        &mut self,
        entries: Option<Vec<Notification>>,
        banner_monitor: Option<isize>,
        viewing: bool,
    ) {
        self.ready = entries.is_some();
        let Some(mut entries) = entries else {
            return;
        };
        let last = self.newest;
        let newest = entries.first().map_or_else(Key::default, |entry| entry.key);
        self.newest = Some(last.unwrap_or_default().max(newest));
        entries.retain(|entry| {
            entry.key > self.preferences.cleared_through
                && !self.preferences.dismissed.contains(&entry.key)
        });
        if let Some((monitor, last)) = banner_monitor.zip(last)
            && !viewing
            && !self.preferences.quiet
        {
            let now = Instant::now();
            let cutoff = SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .ok()
                .map_or(i64::MAX, |t| {
                    (t.as_nanos() / 100) as i64 + FILETIME_EPOCH - 120_000_000
                });
            let fresh: Vec<_> = entries
                .iter()
                .take_while(|entry| entry.key > last && entry.key.arrival >= cutoff)
                .take(MAX_BANNERS)
                .cloned()
                .collect();
            self.banners
                .extend(fresh.into_iter().rev().map(|entry| Banner {
                    entry,
                    monitor,
                    shown: now,
                }));
            let excess = self.banners.len().saturating_sub(MAX_BANNERS);
            self.banners.drain(..excess);
        }
        self.entries = entries;
        if viewing {
            self.mark_read();
        }
    }

    fn viewed(&mut self) {
        self.fresh_after = self.preferences.read_through;
        self.banners.clear();
        self.mark_read();
    }

    fn mark_read(&mut self) {
        if let Some(key) = self
            .newest
            .filter(|key| *key > self.preferences.read_through)
        {
            self.preferences.read_through = key;
            self.save();
        }
    }

    pub fn toggle_quiet(&mut self) {
        self.preferences.quiet = !self.preferences.quiet;
        if self.preferences.quiet {
            self.banners.clear();
        }
        self.save();
    }

    pub fn clear(&mut self) {
        if let Some(key) = self.newest {
            self.preferences.cleared_through = self.preferences.cleared_through.max(key);
        }
        self.preferences.dismissed.clear();
        self.entries.clear();
        self.banners.clear();
        self.save();
    }

    pub fn dismiss(&mut self, key: Key) {
        self.entries.retain(|entry| entry.key != key);
        self.dismiss_banner(key);
        self.preferences.dismissed.insert(key);
        while self.preferences.dismissed.len() > 256 {
            self.preferences.dismissed.pop_first();
        }
        self.save();
    }

    pub fn dismiss_banner(&mut self, key: Key) {
        self.banners.retain(|banner| banner.entry.key != key);
    }

    pub fn click_target(
        &self,
        key: Key,
        apps: &[norbanner_shell::apps::App],
    ) -> Option<(String, Option<Activation>)> {
        // A popup can outlive its entry in the latest Windows snapshot.
        let entry = self
            .entries
            .iter()
            .chain(self.banners.iter().map(|b| &b.entry))
            .find(|entry| entry.key == key)?;
        let id = app_id(&entry.app, apps);
        (!id.is_empty()).then(|| (id.into_owned(), entry.activation.clone()))
    }

    pub fn quiet(&self) -> bool {
        self.preferences.quiet
    }

    pub fn unread(&self) -> usize {
        self.entries
            .iter()
            .take_while(|entry| entry.key > self.preferences.read_through)
            .count()
    }

    pub fn tick(&mut self, now: Instant) -> bool {
        let before = self.banners.len();
        self.banners.retain(|banner| {
            now.saturating_duration_since(banner.shown) < banners::NOTIFICATION_TIME
        });
        before != self.banners.len()
    }

    pub fn has_banners(&self) -> bool {
        !self.banners.is_empty()
    }

    pub fn animating(&self, monitor: isize, now: Instant, scale: f32) -> bool {
        self.banners
            .iter()
            .filter(|banner| banner.monitor == monitor)
            .any(|banner| banners::animating(banner.shown, banners::NOTIFICATION_TIME, now, scale))
    }
}

impl SystemState {
    pub(crate) fn view_notifications(&mut self) {
        self.notifications.viewed();
        self.inbox.open();
    }
}

fn close_button(ui: &mut Ui, rect: Rect, action: Action) {
    let size = ui.t.icon.medium + ui.t.padding.small * 2.0;
    let pad = ui.t.padding.small;
    ui.icon_button(
        Rect::new(rect.right() - size - pad, rect.y + pad, size, size),
        icons::CLOSE,
        ui.t.icon.small,
        1.0,
        None,
        ui.pal.on_surface_variant,
        action,
    );
}

fn app_id<'a>(
    sender: &'a str,
    apps: &'a [norbanner_shell::apps::App],
) -> std::borrow::Cow<'a, str> {
    use std::borrow::Cow;
    const APPS_FOLDER: &str = "shell:AppsFolder\\";
    let strip = |id: &'a str| {
        if id
            .get(..APPS_FOLDER.len())
            .is_some_and(|p| p.eq_ignore_ascii_case(APPS_FOLDER))
        {
            &id[APPS_FOLDER.len()..]
        } else {
            id
        }
    };
    let sender = sender.trim();
    if let Some(app) = apps
        .iter()
        .find(|app| strip(&app.id).eq_ignore_ascii_case(strip(sender)))
    {
        return Cow::Borrowed(&app.id);
    }
    let path = std::path::Path::new(sender);
    if path.is_absolute()
        && matches!(
            path.components().next(),
            Some(std::path::Component::Prefix(prefix))
                if matches!(prefix.kind(), std::path::Prefix::Disk(_) | std::path::Prefix::VerbatimDisk(_))
        )
        && norbanner_shell::tracker::is_program(sender)
    {
        return Cow::Borrowed(sender);
    }
    let id = strip(sender);
    if id.is_empty() || id.contains(['\\', '/', ':', '\0']) {
        return Cow::Borrowed("");
    }
    Cow::Owned(format!("{APPS_FOLDER}{id}"))
}

fn sender_name<'a>(
    state: &'a SystemState,
    entry: &'a Notification,
    id: &str,
) -> std::borrow::Cow<'a, str> {
    state
        .apps
        .iter()
        .find(|app| app.id == id)
        .map(|app| std::borrow::Cow::Borrowed(app.name.as_str()))
        .or_else(|| {
            (!id.is_empty())
                .then(|| state.icons.name(id))
                .flatten()
                .map(std::borrow::Cow::Owned)
        })
        .unwrap_or_else(|| {
            let sender = entry.app.rsplit('\\').next().unwrap_or(&entry.app);
            let family = sender.split_once('!').map_or(sender, |(family, _)| family);
            std::borrow::Cow::Borrowed(family.split_once('_').map_or(family, |(label, _)| label))
        })
}

fn card_contents(ui: &mut Ui, rect: Rect, entry: &Notification) {
    let t = *ui.t;
    let pal = *ui.pal;
    let id = app_id(&entry.app, &ui.state.apps);
    let name = sender_name(ui.state, entry, &id);
    let side = t.icon.large + t.padding.small * 2.0;
    let mark = Rect::new(
        rect.x + t.padding.medium,
        rect.y + t.padding.medium,
        side,
        side,
    );
    ui.p.rect(mark, t.rounding.medium, pal.secondary_container);
    if let Some(image) = (!id.is_empty()).then(|| ui.state.icons.get(&id)).flatten() {
        ui.p.image_fit(
            crate::state::image_key(&id),
            &image,
            mark.inset(t.padding.small),
        );
    } else {
        ui.p.icon(
            icons::NOTIFICATIONS,
            mark.center().0,
            mark.center().1,
            t.icon.small,
            1.0,
            pal.on_secondary_container,
        );
    }
    let x = mark.right() + t.spacing.small;
    let top = rect.y + t.padding.small;
    let line = t.font.normal * 1.4;
    let width = (rect.right() - x - side).max(0.0);
    ui.p.text(
        &name,
        Rect::new(x, top, width, line),
        TextStyle::new(t.font.small).weight(600.0),
        pal.on_surface_variant,
    );
    ui.p.text(
        &entry.title,
        Rect::new(x, top + line, width, line),
        TextStyle::new(t.font.normal).weight(650.0),
        pal.on_surface,
    );
    let y = top + line * 2.0 + t.spacing.extra_small;
    let style = TextStyle::new(t.font.small);
    ui.p.text(
        &entry.body,
        Rect::new(
            x,
            y,
            (rect.right() - x - t.padding.medium).max(0.0),
            (rect.bottom() - y - t.padding.small).max(0.0),
        ),
        style,
        pal.on_surface_variant,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notification_sender_ids_keep_paths_and_use_the_installed_app_key() {
        let installed = [norbanner_shell::apps::App {
            id: r"shell:AppsFolder\Example.Package!App".into(),
            name: "Example".into(),
            search: "example".into(),
        }];
        assert_eq!(app_id("example.package!app", &installed), installed[0].id);
        assert_eq!(
            app_id(r"C:\Apps\example.exe", &installed),
            r"C:\Apps\example.exe"
        );
        assert_eq!(
            app_id("Windows.Example!App", &[]),
            r"shell:AppsFolder\Windows.Example!App"
        );
        assert!(app_id(r"\\server\share\example.exe", &[]).is_empty());
    }
}
