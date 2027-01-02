//! The panel listing an app's open windows, out of the bar beside the app's
//! tile while the pointer rests on it: a picture of each window (taken when
//! the panel opens) and its title. Click a row to bring that window
//! forward, or its ✕ to close it. When the app is the one playing music, a
//! small player (the cover, the song, its bars and the buttons) follows the
//! rows, taking one row's place in the cap.

use norbanner_core::geom::Rect;
use norbanner_theme::Color;

use crate::{
    actions::Action,
    icons,
    media::Track,
    render::paint::TextStyle,
    state::{DesktopApp, SystemState},
    ui::{Ctx, Ui},
};

/// At most this many rows; more windows than that is unusual.
const MAX_ROWS: usize = 6;

/// The window pictures' size, 16:9.
fn thumb_size(ui: &Ctx) -> (f32, f32) {
    let k = ui.t.bar_inner / 44.0;
    (136.0 * k, 76.5 * k)
}

fn row_height(ui: &Ctx) -> f32 {
    thumb_size(ui).1 + ui.t.padding.small * 2.0
}

fn header_height(ui: &Ctx) -> f32 {
    ui.t.bar_inner * 0.85
}

fn controls_height(ui: &Ctx) -> f32 {
    ui.t.bar_inner * 2.5
}

/// What `app` is playing, when it is the app the player controls belong to.
fn playing<'a>(state: &'a SystemState, app: &DesktopApp) -> Option<&'a Track> {
    state
        .media
        .as_ref()
        .filter(|track| track.belongs_to(&app.app_id))
}

const MAX_DESTINATIONS: usize = 2;

#[derive(Default)]
pub struct DestinationScroll(std::collections::HashMap<(isize, bool), usize>);

impl DestinationScroll {
    pub fn scroll(&mut self, state: &SystemState, hwnd: isize, workspaces: bool, delta: i32) {
        let count = if workspaces {
            state.desktops.list.len()
        } else {
            state.monitors.len()
        };
        let last = count.saturating_sub(1 + MAX_DESTINATIONS);
        let offset = self.0.entry((hwnd, workspaces)).or_default();
        *offset = (*offset)
            .min(last)
            .saturating_add_signed(delta as isize)
            .min(last);
    }
}

fn destinations(count: usize, source: usize, offset: usize) -> impl Iterator<Item = usize> {
    let count = count.saturating_sub(1);
    let first = offset.min(count.saturating_sub(MAX_DESTINATIONS));
    (first..count)
        .take(MAX_DESTINATIONS)
        .map(move |index| index + usize::from(index >= source))
}

fn column_slot(column: Rect, count: usize, index: usize) -> Rect {
    let side = column.w;
    Rect::new(
        column.x,
        column.center().1 + (index as f32 - count as f32 * 0.5) * side,
        side,
        side,
    )
}

fn arrows(
    ui: &mut Ui,
    column: Rect,
    hwnd: isize,
    workspaces: bool,
    offset: usize,
    last: usize,
    ink: Color,
) {
    let action = |delta| Action::ScrollDestinations {
        hwnd,
        workspaces,
        delta,
    };
    ui.scroll(column, action(0));
    let h = (column.h - column.w * MAX_DESTINATIONS as f32) / 2.0;
    for (down, enabled) in [(false, offset > 0), (true, offset < last)] {
        let y = if down { column.bottom() - h } else { column.y };
        let r = Rect::new(column.x, y, column.w, h);
        let dir = if down { 1 } else { -1 };
        if enabled {
            ui.button(r, h / 2.0, ink, action(dir));
        } else {
            // Consume clicks at the limit so they can't focus the window behind the arrow.
            ui.click(r, action(0));
        }
        let (x, y) = r.center();
        let dx = r.w * 0.15;
        let dy = dx * 0.5 * dir as f32;
        ui.p.polyline(
            &[(x - dx, y - dy), (x, y + dy), (x + dx, y - dy)],
            (r.w * 0.065).max(1.0),
            if enabled { ink } else { ink.fade(0.3) },
        );
    }
}

/// From left to right: workspaces, monitors, close. Each column has its own offset.
fn move_buttons(
    ui: &mut Ui,
    hwnd: isize,
    monitor: isize,
    close: Rect,
    ink: Color,
    scroll: &DestinationScroll,
) -> f32 {
    let state = ui.state;
    let here = state.window_monitors.get(&hwnd).copied().unwrap_or(monitor);
    let mut x = close.x;
    for workspaces in [false, true] {
        let (count, source) = if workspaces {
            if !ui.config.bar.workspaces.show_workspace_buttons {
                continue;
            }
            (state.desktops.list.len(), state.window_workspace(hwnd))
        } else {
            (
                state.monitors.len(),
                state.monitors.iter().position(|&(id, _)| id == here),
            )
        };
        let Some(source) = source.filter(|&i| i < count && count > 1) else {
            continue;
        };
        x -= close.w;
        let column = Rect::new(x, close.y - close.h, close.w, close.h * 3.0);
        let last = count.saturating_sub(1 + MAX_DESTINATIONS);
        let offset = scroll
            .0
            .get(&(hwnd, workspaces))
            .copied()
            .unwrap_or(0)
            .min(last);
        if last > 0 {
            arrows(ui, column, hwnd, workspaces, offset, last, ink);
        }
        for (index, i) in destinations(count, source, offset).enumerate() {
            let r = column_slot(column, (count - 1).min(MAX_DESTINATIONS), index);
            if workspaces {
                ui.button(
                    r,
                    r.w / 2.0,
                    ink,
                    Action::MoveToDesktop {
                        windows: vec![hwnd],
                        target: state.desktops.list[i].id,
                    },
                );
                let badge = r.inset(r.w * 0.19);
                ui.p.outline(badge, badge.w * 0.28, 1.3, ink);
                ui.p.text(
                    &(i + 1).to_string(),
                    badge,
                    TextStyle::new(badge.h * 0.68).weight(700.0).center(),
                    ink,
                );
            } else {
                let (to, number) = state.monitors[i];
                monitor_button(
                    ui,
                    r,
                    number,
                    ink,
                    Action::MoveWindows {
                        windows: vec![hwnd],
                        monitor: to,
                    },
                );
            }
        }
    }
    x
}

fn row_count(windows: usize, player: bool) -> usize {
    windows.clamp(1, MAX_ROWS - usize::from(player))
}

fn player_top(rows: usize, row_h: f32, gap: f32) -> f32 {
    rows as f32 * row_h + gap
}

fn body_height(rows: usize, row_h: f32, gap: f32, player: Option<f32>) -> f32 {
    player.map_or(rows as f32 * row_h, |h| player_top(rows, row_h, gap) + h)
}

pub fn size(ui: &Ctx, app: Option<&DesktopApp>) -> (f32, f32) {
    let t = ui.t;
    // Narrower out of a top or bottom bar: it rises over the windows, and
    // a wide panel there reads as a strip across the screen.
    let horizontal = matches!(
        ui.config.bar.side,
        norbanner_config::Side::Top | norbanner_config::Side::Bottom
    );
    let base = if horizontal { 310.0 } else { 380.0 };
    // The original width already includes space for one destination.
    let count = usize::from(ui.state.monitors.len() > 1)
        + usize::from(
            ui.config.bar.workspaces.show_workspace_buttons && ui.state.desktops.list.len() > 1,
        );
    let w = count.saturating_sub(1) as f32 * t.bar_inner * 0.6
        + base * (t.bar_inner / 44.0)
        + t.padding.medium * 2.0;
    let player = app.is_some_and(|a| playing(ui.state, a).is_some());
    let rows = row_count(app.map_or(1, |a| a.windows.len()), player);
    let body = body_height(
        rows,
        row_height(ui),
        t.spacing.small,
        player.then_some(controls_height(ui)),
    );
    let h = t.padding.medium * 2.0 + header_height(ui) + body;
    (w, h)
}

/// The button that takes a window to monitor `number`: a little screen with
/// its number.
fn monitor_button(ui: &mut Ui, r: Rect, number: u32, ink: Color, action: Action) {
    ui.button(r, r.w / 2.0, ink, action);
    let (x, y) = r.center();
    let (w, h) = (r.w * 0.62, r.h * 0.46);
    let screen = Rect::new(x - w / 2.0, y - h / 2.0 - r.h * 0.05, w, h);
    ui.p.outline(screen, h * 0.22, 1.3, ink);
    let foot = Rect::new(x - w * 0.22, screen.bottom() + h * 0.16, w * 0.44, 1.5);
    ui.p.rect(foot, 0.75, ink);
    let text = TextStyle::new(h * 0.78).weight(700.0).center();
    ui.p.text(&number.to_string(), screen, text, ink);
}

pub fn draw(
    ui: &mut Ui,
    rect: Rect,
    app: Option<&DesktopApp>,
    monitor: isize,
    scroll: &DestinationScroll,
    clip: Rect,
    thumb_slots: &mut Vec<(isize, Rect)>,
) {
    let Some(app) = app else { return };
    let t = *ui.t;
    let pal = *ui.pal;
    let (a, b) = (pal.primary, pal.tertiary);
    let ctx = ui.ctx();
    let header_h = header_height(&ctx);
    let row_h = row_height(&ctx);
    let (tw, th) = thumb_size(&ctx);
    let controls_h = controls_height(&ctx);
    let area = rect.inset(t.padding.medium);

    // Header: icon and the app's name.
    let icon_side = t.bar_inner * 0.85 * 0.62;
    let icon = Rect::new(
        area.x + t.padding.small,
        area.y + (header_h - icon_side) / 2.0,
        icon_side,
        icon_side,
    );
    ui.app_icon(&app.app_id, icon, &ui.config.bar.icon_theme, 1.);
    let name = ui.state.icons.name(&app.app_id).unwrap_or_else(|| {
        app.app_id
            .rsplit(['\\', '/'])
            .next()
            .unwrap_or("")
            .to_string()
    });
    let name_x = icon.right() + t.spacing.medium;
    ui.p.text(
        &name,
        Rect::new(name_x, area.y, (area.right() - name_x).max(0.0), header_h),
        TextStyle::new(t.font.normal).weight(700.0),
        a,
    );

    let track = playing(ui.state, app);
    let rows = row_count(app.windows.len(), track.is_some());
    // One row per window.
    let front = ui.state.active.as_ref().map(|w| w.hwnd);
    let mut y = area.y + header_h;
    for &hwnd in app.windows.iter().take(rows) {
        let row = Rect::new(area.x, y, area.w, row_h - 2.0);
        let is_front = front == Some(hwnd);
        if is_front {
            ui.p.rect(row, t.rounding.medium, a.with_alpha(0.12));
            ui.p.rect_gradient(
                Rect::new(row.x + 4.0, row.y + row.h * 0.25, 3.0, row.h * 0.5),
                1.5,
                a,
                b,
            );
        }
        let hovered = ui.button(
            row,
            t.rounding.medium,
            pal.on_surface,
            Action::FocusWindow(hwnd),
        );
        // Close button at the row's end, pushed after the row so it wins
        // the click.
        let close_side = (t.bar_inner * 0.6).min(row.h / 3.0);
        let close = Rect::new(
            row.right() - close_side - (row.h - close_side) / 2.0,
            row.y + (row.h - close_side) / 2.0,
            close_side,
            close_side,
        );
        ui.icon_button(
            close,
            icons::CLOSE,
            close_side * 0.6,
            0.0,
            None,
            if hovered || is_front {
                pal.on_surface
            } else {
                pal.on_surface_variant.with_alpha(0.6)
            },
            Action::CloseWindow(hwnd),
        );
        let ink = if hovered || is_front {
            pal.on_surface
        } else {
            pal.on_surface_variant.with_alpha(0.6)
        };
        let free = move_buttons(ui, hwnd, monitor, close, ink, scroll);
        // The window's picture, or the app's icon until there is one (and
        // for minimized windows, which cannot draw themselves).
        let thumb = Rect::new(row.x + t.padding.medium, row.y + (row.h - th) / 2.0, tw, th);
        if thumb.x >= clip.x - 1.0
            && thumb.y >= clip.y - 1.0
            && thumb.right() <= clip.right() + 1.0
            && thumb.bottom() <= clip.bottom() + 1.0
        {
            thumb_slots.push((hwnd, thumb));
        }
        match ui.state.previews.get(&hwnd) {
            Some((key, image)) => {
                let (iw, ih) = (image.width as f32, image.height as f32);
                let fit = (tw / iw).min(th / ih);
                let (w, h) = (iw * fit, ih * fit);
                let r = Rect::new(thumb.x + (tw - w) / 2.0, thumb.y + (th - h) / 2.0, w, h);
                ui.p.rect(thumb, t.rounding.small, pal.surface_container_highest);
                ui.p.image(*key, image, r, t.rounding.small);
            }
            None => {
                ui.p.rect(thumb, t.rounding.small, pal.surface_container_highest);
                let side = th * 0.45;
                ui.app_icon(
                    &app.app_id,
                    thumb.centered(side, side),
                    &ui.config.bar.icon_theme,
                    1.,
                );
            }
        }
        let mut title = cached_window_title(hwnd, ui.now);
        if title.trim().is_empty() {
            title.clone_from(&name);
        }
        let text_x = thumb.right() + t.spacing.medium;
        ui.p.text(
            &title,
            Rect::new(
                text_x,
                row.y + t.padding.small,
                (free - text_x - t.spacing.small).max(0.0),
                row.h - t.padding.small * 2.0,
            ),
            TextStyle::new(t.font.smaller)
                .weight(if is_front { 600.0 } else { 400.0 })
                .wrap(),
            if is_front {
                pal.on_surface
            } else {
                pal.on_surface_variant
            },
        );
        y += row_h;
    }

    if let Some(track) = track {
        let card = Rect::new(
            area.x,
            area.y + header_h + player_top(rows, row_h, t.spacing.small),
            area.w,
            controls_h,
        );
        ui.p.rect(card, t.rounding.large, pal.surface_container_high);
        crate::modules::widgets::player_card(ui, track, card.inset(t.padding.small * 1.5));
    }
}

/// Short-TTL cache for window titles shown in the hover preview list so
/// animation frames don't invoke `GetWindowTextW` repeatedly per window.
fn cached_window_title(hwnd: isize, now: std::time::Instant) -> String {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant};
    static CACHE: OnceLock<Mutex<HashMap<isize, (String, Instant)>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock()
        && let Some((title, at)) = guard.get(&hwnd)
        && now.saturating_duration_since(*at) < Duration::from_millis(500)
    {
        return title.clone();
    }
    let title = norbanner_shell::tracker::title(hwnd);
    if let Ok(mut guard) = cache.lock() {
        if guard.len() >= 64 {
            guard.retain(|_, (_, at)| now.saturating_duration_since(*at) < Duration::from_secs(2));
            if guard.len() >= 64 {
                guard.clear();
            }
        }
        guard.insert(hwnd, (title.clone(), now));
    }
    title
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_player_takes_one_row_of_the_cap() {
        assert_eq!(row_count(0, false), 1);
        assert_eq!(row_count(1, false), 1);
        assert_eq!(row_count(1, true), 1);
        assert_eq!(row_count(2, true), 2);
        assert_eq!(row_count(MAX_ROWS, false), MAX_ROWS);
        assert_eq!(row_count(MAX_ROWS, true), MAX_ROWS - 1);
        assert_eq!(row_count(MAX_ROWS + 4, true), MAX_ROWS - 1);
    }

    #[test]
    fn the_player_follows_the_rows() {
        let (row_h, gap, player) = (92.5, 8.0, 110.0);
        assert_eq!(body_height(2, row_h, gap, None), 2.0 * row_h);
        for windows in 1..=MAX_ROWS + 2 {
            let rows = row_count(windows, true);
            let top = player_top(rows, row_h, gap);
            assert!(top >= rows as f32 * row_h, "{windows}");
            assert_eq!(body_height(rows, row_h, gap, Some(player)), top + player);
        }
        let list = body_height(row_count(MAX_ROWS, false), row_h, gap, None);
        let both = body_height(row_count(MAX_ROWS, true), row_h, gap, Some(player));
        assert!(both - list < row_h / 2.0);
    }

    #[test]
    fn pages_skip_the_source_and_reach_every_other_destination() {
        for count in 1..10 {
            for source in 0..count {
                let mut seen = Vec::new();
                for offset in 0..count {
                    let page = destinations(count, source, offset).collect::<Vec<_>>();
                    assert_eq!(page.len(), (count - 1).min(2));
                    seen.extend(page);
                }
                seen.sort_unstable();
                seen.dedup();
                assert_eq!(
                    seen,
                    (0..count).filter(|&i| i != source).collect::<Vec<_>>()
                );
            }
        }
    }

    #[test]
    fn scrolling_is_independent_for_each_column_and_window() {
        let mut state = SystemState {
            monitors: vec![(1, 1), (2, 2), (3, 3), (4, 4)],
            ..Default::default()
        };
        state.desktops.list = (1..=5)
            .map(|id| norbanner_shell::desktops::Desktop {
                id: windows::core::GUID::from_u128(id),
                name: None,
            })
            .collect();
        let mut scroll = DestinationScroll::default();
        scroll.scroll(&state, 11, false, 1);
        scroll.scroll(&state, 11, true, 5);
        scroll.scroll(&state, 22, true, -1);
        assert_eq!(scroll.0[&(11, false)], 1);
        assert_eq!(scroll.0[&(11, true)], 2);
        assert_eq!(scroll.0[&(22, true)], 0);
        state.desktops.list.pop();
        scroll.scroll(&state, 11, true, -1);
        assert_eq!(scroll.0[&(11, true)], 0);
    }

    #[test]
    fn one_button_or_the_boundary_between_two_is_centered() {
        let column = Rect::new(12., 20., 26., 78.);
        let y = column.center().1;
        assert_eq!(column_slot(column, 1, 0).center().1, y);
        assert_eq!(column_slot(column, 2, 0).bottom(), y);
        assert_eq!(column_slot(column, 2, 1).y, y);
    }
}
