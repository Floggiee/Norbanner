//! The compact notification feed shared by the bar drawer and dashboard.

use norbanner_core::geom::Rect;
use norbanner_theme::Color;

use crate::{
    actions::Action,
    icons,
    inbox::{Entry, Kind, ago, now},
    modules::wifi::pill,
    render::paint::TextStyle,
    state::SystemState,
    strings::word,
    tokens::Tokens,
    ui::Ui,
};

use super::{FILETIME_EPOCH, Notification, View, app_id, sender_name};

const ROWS: usize = 6;

#[derive(Clone, Copy)]
enum Item<'a> {
    Windows(&'a Notification),
    Local(&'a Entry),
}

fn arrival(entry: &Notification) -> u64 {
    entry.key.arrival.saturating_sub(FILETIME_EPOCH).max(0) as u64 / 10_000_000
}

// Both sources already supply newest-first lists. Merge only as far as the
// visible page, without cloning messages or persisting Windows content.
fn feed(state: &SystemState) -> impl Iterator<Item = Item<'_>> {
    let mut windows = state.notifications.entries.iter().peekable();
    let mut local = state.inbox.entries.iter().peekable();
    std::iter::from_fn(move || match (windows.peek(), local.peek()) {
        (Some(win), Some(own)) if arrival(win) < own.when => local.next().map(Item::Local),
        (Some(_), _) => windows.next().map(Item::Windows),
        _ => local.next().map(Item::Local),
    })
}

fn count(state: &SystemState) -> usize {
    state.notifications.entries.len() + state.inbox.entries.len()
}

fn row_height(t: &Tokens) -> f32 {
    t.font.normal * 4.4
}

fn header_height(t: &Tokens) -> f32 {
    t.font.normal * 2.6
}

fn button_height(t: &Tokens) -> f32 {
    t.font.normal * 2.5
}

fn chrome(t: &Tokens) -> f32 {
    header_height(t) + button_height(t) + t.spacing.medium + t.padding.medium * 2.
}

pub(crate) fn rows(t: &Tokens, height: f32) -> usize {
    (((height - chrome(t) + 0.01) / row_height(t)) as usize).clamp(1, ROWS)
}

pub(crate) fn scroll(state: &SystemState, offset: usize, step: i32, visible: usize) -> usize {
    let last = count(state).saturating_sub(visible);
    offset
        .min(last)
        .saturating_add_signed(step as isize)
        .min(last)
}

pub(crate) fn drawer_size(t: &Tokens, available: Rect, state: &SystemState) -> (f32, f32) {
    let room = available.h * 0.9;
    let n = match count(state) {
        0 => 1.8,
        n => n.min(rows(t, room)) as f32,
    };
    (
        (t.font.normal * 26.0 + t.padding.medium * 2.).min(available.w * 0.9),
        (chrome(t) + n * row_height(t)).min(room),
    )
}

fn look(kind: Kind, ui: &Ui) -> (char, Color) {
    let pal = ui.pal;
    match kind {
        Kind::Done => (icons::CHECK, pal.primary),
        Kind::Info => (icons::NOTIFICATIONS, pal.tertiary),
        Kind::Failed => (icons::ERROR, pal.error),
        Kind::Timer => (icons::TIMER, pal.tertiary),
        Kind::Charger => (icons::POWER, pal.primary),
        Kind::LowBattery => (icons::BATTERY_ALERT, pal.error),
        Kind::Update => (icons::DEPLOYED_CODE, pal.primary),
    }
}

pub(crate) fn draw_panel(ui: &mut Ui, rect: Rect, view: View, offset: usize) {
    let t = *ui.t;
    let pal = *ui.pal;
    let (header_h, row_h, button_h) = (header_height(&t), row_height(&t), button_height(&t));
    let area = rect.inset(t.padding.medium);
    let state = ui.state;
    let total = count(state);
    let visible = rows(&t, rect.h);
    ui.click(rect, Action::NotificationPanel);
    let header = Rect::new(area.x, area.y, area.w, header_h - t.spacing.small);
    let mut right = header.right();
    if view == View::Drawer {
        right -= header.h;
        ui.icon_button(
            Rect::new(right, header.y, header.h, header.h),
            icons::CLOSE,
            t.icon.small,
            0.,
            None,
            pal.on_surface_variant,
            Action::ToggleNotifications,
        );
    }
    let quiet = state.notifications.quiet();
    right -= header.h;
    ui.icon_button(
        Rect::new(right, header.y, header.h, header.h),
        icons::NOTIFICATIONS_OFF,
        t.icon.small,
        1.,
        quiet.then_some(pal.secondary_container),
        if quiet {
            pal.on_secondary_container
        } else {
            pal.on_surface_variant
        },
        Action::ToggleNotificationQuiet,
    );
    if total > 0 {
        let style = TextStyle::new(t.font.small).weight(650.0).center();
        let label = word("notification_clear");
        let w = ui.p.measure(label, style).0 + t.padding.large * 1.5;
        right -= w;
        let clear = Rect::new(right, header.y, w, header.h);
        ui.button(
            clear,
            clear.h / 2.0,
            pal.primary,
            Action::ClearNotifications,
        );
        ui.p.text(label, clear, style, pal.primary);
    }
    ui.p.text(
        word("notification_center"),
        Rect::new(
            header.x + t.spacing.small,
            header.y,
            (right - header.x - t.spacing.small).max(0.),
            header.h,
        ),
        TextStyle::new(t.font.normal * 1.05).weight(700.0),
        pal.on_surface,
    );
    let list = Rect::new(
        area.x,
        area.y + header_h,
        area.w,
        area.h - header_h - button_h - t.spacing.medium,
    );
    if total == 0 {
        let (cx, _) = list.center();
        let icon = t.font.normal * 2.6;
        let y = list.center().1 - t.font.normal * 1.2;
        ui.p.icon(icons::NOTIFICATIONS, cx, y, icon, 0.0, pal.outline);
        ui.p.text(
            word(if state.notifications.ready {
                "notification_empty"
            } else {
                "notification_waiting"
            }),
            Rect::new(list.x, y + icon * 0.7, list.w, t.font.normal * 1.6),
            TextStyle::new(t.font.normal).center(),
            pal.on_surface_variant,
        );
    }
    let first = scroll(state, offset, 0, visible);
    let now = now();
    for (n, entry) in feed(state).skip(first).take(visible).enumerate() {
        let at = Rect::new(list.x, list.y + row_h * n as f32, list.w, row_h - 4.0);
        row(ui, at, entry, now);
    }
    if total > visible {
        ui.scroll(list, Action::ScrollNotifications(view, 0));
        // Where in the list this is.
        let track = Rect::new(rect.right() - 6.0, list.y, 2.5, list.h - 4.0);
        let part = visible as f32 / total as f32;
        let from = first as f32 / total as f32;
        ui.p.rect(
            Rect::new(track.x, track.y + track.h * from, track.w, track.h * part),
            1.25,
            pal.outline.with_alpha(0.6),
        );
    }

    let button = Rect::new(area.x, area.bottom() - button_h, area.w, button_h);
    pill(
        ui,
        button,
        word("inbox_windows"),
        true,
        Action::OpenWindowsNotifications,
    );
}

fn row(ui: &mut Ui, at: Rect, item: Item, now: u64) {
    let t = *ui.t;
    let pal = *ui.pal;
    let radius = t.rounding.medium;
    let (title, body, when, fresh, glyph, ink, dismiss) = match item {
        Item::Local(entry) => {
            let (glyph, ink) = look(entry.kind, ui);
            (
                &entry.title,
                &entry.body,
                entry.when,
                ui.state.inbox.is_fresh(entry),
                glyph,
                ink,
                Action::InboxRemove(entry.id),
            )
        }
        Item::Windows(entry) => (
            &entry.title,
            &entry.body,
            arrival(entry),
            entry.key > ui.state.notifications.fresh_after,
            icons::NOTIFICATIONS,
            pal.primary,
            Action::DismissNotification(entry.key),
        ),
    };
    ui.p.rect(at, radius, ui.layer);
    if fresh {
        ui.p.rect(at, radius, ink.with_alpha(0.1));
    }
    match item {
        Item::Windows(entry) => {
            ui.button(
                at,
                radius,
                pal.on_surface,
                Action::OpenNotification(entry.key),
            );
        }
        Item::Local(entry) if entry.kind == Kind::Update && ui.state.update.is_some() => {
            ui.button(at, radius, pal.on_surface, Action::InstallUpdate);
        }
        Item::Local(_) => {}
    }
    let pad = t.spacing.medium;
    let dot = t.font.normal * 2.3;
    let (cx, cy) = (at.x + pad + dot / 2.0, at.center().1);
    ui.p.circle(cx, cy, dot / 2.0, ink.with_alpha(0.16));
    let sender = if let Item::Windows(entry) = item {
        let id = app_id(&entry.app, &ui.state.apps);
        if let Some(image) = (!id.is_empty()).then(|| ui.state.icons.get(&id)).flatten() {
            ui.p.image_fit(
                crate::state::image_key(&id),
                &image,
                Rect::new(cx - dot * 0.36, cy - dot * 0.36, dot * 0.72, dot * 0.72),
            );
        } else {
            ui.p.icon(glyph, cx, cy, dot * 0.6, 1.0, ink);
        }
        Some(sender_name(ui.state, entry, &id))
    } else {
        ui.p.icon(glyph, cx, cy, dot * 0.6, 1.0, ink);
        None
    };
    let side = t.font.normal * 1.9;
    let close = Rect::new(at.right() - side - 4.0, at.y + 4.0, side, side);
    let time = ago(when, now);
    let time_style = TextStyle::new(t.font.small * 0.92);
    let time_w = ui.p.measure(&time, time_style).0 + 4.0;
    let x = at.x + pad * 2.0 + dot;
    let title_h = t.font.normal * 1.45;
    let line = t.font.small * 1.35;
    let words = close.x - x - t.spacing.small;
    let lines = if body.is_empty() {
        0.0
    } else {
        let style = TextStyle::new(t.font.small);
        if sender.is_none() && ui.p.measure(body, style).0 > words {
            2.0
        } else {
            1.0
        }
    };
    let mut y = cy - (title_h + line * (lines + if sender.is_some() { 1. } else { 0. })) / 2.0;
    if let Some(name) = sender {
        ui.p.text(
            &name,
            Rect::new(x, y, words, line),
            time_style,
            pal.on_surface_variant,
        );
        y += line;
    }
    ui.p.text(
        title,
        Rect::new(x, y, words - time_w - t.spacing.small, title_h),
        TextStyle::new(t.font.normal).weight(650.0),
        pal.on_surface,
    );
    ui.p.text(
        &time,
        Rect::new(close.x - time_w - 2.0, y, time_w, title_h),
        time_style,
        pal.on_surface_variant,
    );
    if lines > 0.0 {
        ui.p.text(
            body,
            Rect::new(x, y + title_h, words, line * lines + 2.0),
            TextStyle::new(t.font.small).wrap(),
            pal.on_surface_variant,
        );
    }
    ui.icon_button(
        close,
        icons::CLOSE,
        t.icon.small * 0.8,
        0.0,
        None,
        pal.on_surface_variant,
        dismiss,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notifications::sample;

    #[test]
    fn windows_and_local_notices_share_order_and_scroll_limits() {
        let mut state = SystemState::default();
        state
            .notifications
            .receive(Some(vec![sample(40), sample(20)]), None, false);
        state.inbox.push(Kind::Timer, "timer", "", 10);
        state.inbox.push(Kind::Done, "done", "", 30);
        let timestamps: Vec<_> = feed(&state)
            .map(|item| match item {
                Item::Windows(n) => arrival(n),
                Item::Local(n) => n.when,
            })
            .collect();
        assert_eq!(timestamps, [40, 30, 20, 10]);
        assert_eq!(scroll(&state, 0, 7, 2), 2);
        assert_eq!(scroll(&state, 2, -1, 2), 1);
        assert_eq!(scroll(&state, 2, 0, ROWS), 0);
    }

    #[test]
    fn opening_marks_both_sources_seen_and_dismissals_are_independent() {
        let mut state = SystemState::default();
        let windows = sample(10);
        state
            .notifications
            .receive(Some(vec![windows.clone()]), None, false);
        state.inbox.push(Kind::Info, "local", "", 10);
        assert_eq!(state.inbox.unread() + state.notifications.unread(), 2);
        state.view_notifications();
        assert_eq!(state.inbox.unread() + state.notifications.unread(), 0);
        assert!(windows.key > state.notifications.fresh_after);
        assert!(state.inbox.is_fresh(&state.inbox.entries[0]));
        state.inbox.remove(state.inbox.entries[0].id);
        assert!(matches!(feed(&state).next(), Some(Item::Windows(_))));
        state.inbox.push(Kind::Info, "new", "", 11);
        state.notifications.dismiss(windows.key);
        assert_eq!(count(&state), 1);
        assert!(matches!(feed(&state).next(), Some(Item::Local(_))));
    }
}
