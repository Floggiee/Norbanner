//! Shared notification history and the two views that display it.

use crate::modules::material::{Shape, Slot};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    time::{Instant, SystemTime},
};

use norbanner_core::geom::Rect;
use serde::{Deserialize, Serialize};

use crate::{
    actions::Action, icons, render::paint::TextStyle, strings::word, tokens::Tokens, ui::Ui,
};

pub(crate) mod banners;
mod native;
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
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
    pub ready: bool,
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
        let write = || -> anyhow::Result<()> {
            if let Some(parent) = self.path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let temporary = self.path.with_extension("tmp");
            std::fs::write(&temporary, serde_json::to_vec(&self.preferences)?)?;
            std::fs::rename(temporary, &self.path)?;
            Ok(())
        };
        if let Err(error) = write() {
            norbanner_shell::log::line(&format!(
                "could not save notification preferences: {error}"
            ));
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

    pub fn viewed(&mut self) {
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

    pub fn scroll(&self, offset: usize, step: i32, visible_rows: usize) -> usize {
        let last = self.entries.len().saturating_sub(visible_rows);
        offset
            .min(last)
            .saturating_add_signed(step as isize)
            .min(last)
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

    pub fn animating(
        &self,
        monitor: isize,
        now: Instant,
        appearance: &norbanner_config::Appearance,
    ) -> bool {
        self.banners
            .iter()
            .filter(|banner| banner.monitor == monitor)
            .any(|banner| {
                banners::animating(banner.shown, banners::NOTIFICATION_TIME, now, appearance)
            })
    }
}

pub(crate) fn bell(ui: &mut Ui, cell: Rect) {
    let center = &ui.state.notifications;
    let (x, y) = cell.center();
    let quiet = center.preferences.quiet;
    let unread = center
        .entries
        .iter()
        .any(|entry| entry.key > center.preferences.read_through);
    let size = ui.t.icon.small;
    if ui.t.material {
        ui.click(cell, Action::ToggleNotifications);
    } else {
        ui.button(cell, ui.t.full, ui.pal.primary, Action::ToggleNotifications);
    }
    ui.p.icon(
        if quiet {
            icons::NOTIFICATIONS_OFF
        } else {
            icons::NOTIFICATIONS
        },
        x,
        y,
        size,
        1.0,
        ui.pal.primary,
    );
    if unread {
        let (bx, by) = (x + size * 0.38, y - size * 0.32);
        let size = if ui.t.material {
            size * ui.material_value(
                Slot::Badge,
                true,
                norbanner_core::anim::Curve::ExpressiveFastSpatial,
            )
        } else {
            size
        };
        ui.p.circle(bx, by, size * 0.24, ui.layer);
        ui.p.circle(bx, by, size * 0.18, ui.pal.error);
    }
}

/// A compact history drawer leaves room for the rest of the screen even
/// when opening from a narrow bar or when dashboard text is scaled up.
pub(crate) fn drawer_size(t: &Tokens, available: Rect, center: &Center) -> (f32, f32) {
    let width = (t.font.normal * 27.0).min(available.w * 0.9);
    let room = available.h * 0.9;
    let count = rows(t, room).min(center.entries.len().max(1));
    (
        width,
        (list_chrome(t) + count as f32 * row_pitch(t)).min(room),
    )
}

fn row_pitch(t: &Tokens) -> f32 {
    t.font.normal * 6.7 + t.spacing.small
}

fn list_chrome(t: &Tokens) -> f32 {
    t.padding.medium * 2.0 + t.font.normal * 5.6 + t.spacing.small * 2.0
}

pub(crate) fn rows(t: &Tokens, height: f32) -> usize {
    ((height - list_chrome(t)) / row_pitch(t)).floor().max(1.0) as usize
}

/// The same history controls and cards fit inside both the drawer and its
/// dashboard page. Each caller supplies its own scroll position.
pub(crate) fn draw_panel(ui: &mut Ui, rect: Rect, view: View, scroll: usize) {
    let center = &ui.state.notifications;
    let t = *ui.t;
    let pal = *ui.pal;
    let area = rect.inset(t.padding.medium);
    let header = t.font.normal * 3.2;
    let button = t.font.normal * 2.4;
    let gap = t.spacing.small;
    if area.w < button * 5.0 || area.h < header + button + gap * 2.0 {
        return;
    }
    let footer_y = area.bottom() - button;

    ui.click(rect, Action::NotificationPanel);
    ui.scroll(rect, Action::ScrollNotifications(view, 0));
    let mark = Rect::new(area.x, area.y, header, header);
    if t.material {
        ui.mark(Slot::Notification, Shape::Cookie9, mark, pal.primary, 40.0);
    } else {
        ui.p.rect(
            mark,
            t.rounding.large.min(header / 2.0),
            pal.primary_container,
        );
    }
    let (mx, my) = mark.center();
    ui.p.icon(
        icons::NOTIFICATIONS,
        mx,
        my,
        t.icon.medium,
        1.0,
        if t.material {
            pal.on_primary
        } else {
            pal.on_primary_container
        },
    );
    let close_width = if view == View::Drawer {
        button + gap
    } else {
        0.0
    };
    let quiet_button = Rect::new(
        area.right() - close_width - button,
        area.y + (header - button) / 2.0,
        button,
        button,
    );
    let label_x = mark.right() + t.spacing.medium;
    let label_w = (quiet_button.x - label_x - gap).max(0.0);
    ui.p.text(
        word("notification_center"),
        Rect::new(label_x, area.y, label_w, header * 0.56),
        TextStyle::new(t.font.large).weight(650.0),
        pal.on_surface,
    );
    let subtitle = word(if center.preferences.quiet {
        "notification_quiet_on"
    } else {
        "notification_quiet_off"
    });
    ui.p.text(
        subtitle,
        Rect::new(label_x, area.y + header * 0.56, label_w, header * 0.44),
        TextStyle::new(t.font.small),
        pal.on_surface_variant,
    );
    // The drawer has a close button after the bell. Anchor both the
    // ornament and the glyph to the same button in either view.
    if t.material {
        ui.mark(
            Slot::Ornament,
            Shape::Flower,
            quiet_button,
            if center.preferences.quiet {
                pal.secondary_container
            } else {
                pal.primary.with_alpha(0.12)
            },
            60.0,
        );
    }
    ui.icon_button(
        quiet_button,
        icons::NOTIFICATIONS_OFF,
        t.icon.small,
        1.0,
        (!t.material && center.preferences.quiet).then_some(pal.secondary_container),
        if center.preferences.quiet {
            pal.on_secondary_container
        } else {
            pal.on_surface_variant
        },
        Action::ToggleNotificationQuiet,
    );
    if view == View::Drawer {
        let close = Rect::new(area.right() - button, quiet_button.y, button, button);
        ui.icon_button(
            close,
            icons::CLOSE,
            t.icon.small,
            1.0,
            None,
            pal.on_surface_variant,
            Action::ToggleNotifications,
        );
    }

    let count = rows(&t, rect.h);
    let offset = center.scroll(scroll, 0, count);
    let list_y = area.y + header + gap;
    let mut card = Rect::new(
        area.x,
        list_y,
        area.w,
        (row_pitch(&t) - gap).min(footer_y - gap - list_y),
    );
    if card.h > t.font.normal * 2.0 {
        if center.entries.is_empty() {
            let status = word(if center.ready {
                "notification_empty"
            } else {
                "notification_waiting"
            });
            ui.card(card, t.rounding.large);
            ui.p.text(
                status,
                card.inset(t.padding.medium),
                TextStyle::new(t.font.normal).center(),
                pal.on_surface_variant,
            );
        }
        for entry in center.entries.iter().skip(offset).take(count) {
            ui.card(card, t.rounding.large);
            card_contents(ui, card, entry, false);
            close_button(ui, card, Action::DismissNotification(entry.key));
            card.y += row_pitch(&t);
        }
    }

    let label_w = (t.font.normal * 5.6).min((area.w - button * 2.0 - gap * 3.0) / 2.0);
    label_button(
        ui,
        Rect::new(area.x, footer_y, label_w, button),
        "Windows",
        Action::OpenWindowsNotifications,
    );
    if !center.entries.is_empty() {
        label_button(
            ui,
            Rect::new(area.right() - label_w, footer_y, label_w, button),
            word("notification_clear"),
            Action::ClearNotifications,
        );
    }
    let center_x = area.center().0;
    for (enabled, x, glyph, step) in [
        (
            offset > 0,
            center_x - button - gap * 0.5,
            icons::CHEVRON_LEFT,
            -1,
        ),
        (
            offset + count < center.entries.len(),
            center_x + gap * 0.5,
            icons::CHEVRON_RIGHT,
            1,
        ),
    ] {
        if enabled {
            ui.icon_button(
                Rect::new(x, footer_y, button, button),
                glyph,
                t.icon.small,
                1.0,
                None,
                pal.on_surface,
                Action::ScrollNotifications(view, step),
            );
        }
    }
}

fn label_button(ui: &mut Ui, rect: Rect, label: &str, action: Action) {
    ui.p.rect(rect, rect.h / 2.0, ui.pal.secondary_container);
    ui.button(rect, rect.h / 2.0, ui.pal.on_secondary_container, action);
    ui.p.text(
        label,
        rect,
        TextStyle::new(ui.t.font.small).weight(600.0).center(),
        ui.pal.on_secondary_container,
    );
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

fn card_contents(ui: &mut Ui, rect: Rect, entry: &Notification, banner: bool) {
    let t = *ui.t;
    let pal = *ui.pal;
    let id = app_id(&entry.app, &ui.state.apps);
    let name = ui
        .state
        .apps
        .iter()
        .find(|app| app.id == id)
        .map(|app| std::borrow::Cow::Borrowed(app.name.as_str()))
        .or_else(|| {
            (!id.is_empty())
                .then(|| ui.state.icons.name(&id))
                .flatten()
                .map(std::borrow::Cow::Owned)
        })
        .unwrap_or_else(|| {
            let sender = entry.app.rsplit('\\').next().unwrap_or(&entry.app);
            let family = sender.split_once('!').map_or(sender, |(family, _)| family);
            std::borrow::Cow::Borrowed(family.split_once('_').map_or(family, |(label, _)| label))
        });
    let toast = banner && t.material;
    let side = t.icon.large + t.padding.small * 2.0;
    let mark = if toast {
        Rect::new(rect.x + 10.0, rect.center().1 - side / 2.0, side, side)
    } else {
        Rect::new(
            rect.x + t.padding.medium,
            rect.y + t.padding.medium,
            side,
            side,
        )
    };
    if t.material {
        ui.p.rect(mark, t.full, pal.primary_container);
    } else {
        ui.p.rect(mark, t.rounding.medium, pal.secondary_container);
    }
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
            if t.material {
                pal.on_primary_container
            } else {
                pal.on_secondary_container
            },
        );
    }
    let x = mark.right()
        + if toast {
            t.padding.medium
        } else {
            t.spacing.small
        };
    let top = rect.y + t.padding.small;
    let line = t.font.normal * 1.4;
    let width = (rect.right() - x - side).max(0.0);
    ui.p.text(
        &name,
        Rect::new(x, top, width, line),
        TextStyle::new(t.font.small).weight(600.0),
        if t.material {
            pal.primary
        } else {
            pal.on_surface_variant
        },
    );
    ui.p.text(
        &entry.title,
        Rect::new(x, top + line, width, line),
        if toast {
            TextStyle::new(t.font.normal * 14.0 / 13.0).weight(500.0)
        } else {
            TextStyle::new(t.font.normal).weight(650.0)
        },
        pal.on_surface,
    );
    let y = top + line * 2.0 + t.spacing.extra_small;
    let style = TextStyle::new(if toast {
        t.font.normal * 12.5 / 13.0
    } else {
        t.font.small
    });
    ui.p.text(
        &entry.body,
        Rect::new(
            x,
            y,
            (rect.right() - x - t.padding.medium).max(0.0),
            (rect.bottom() - y - t.padding.small).max(0.0),
        ),
        if banner { style } else { style.wrap() },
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
