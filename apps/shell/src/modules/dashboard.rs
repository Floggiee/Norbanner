//! The drawer at the top of the screen: who is signed in and for how long,
//! the weather, a large clock, the month, the performance meters and what is
//! playing, all in one view. Clicking the weather card opens the full forecast.
//!
//! ```text
//! ┌─────────────────────────────┬───────────┬─────────┐
//! │ user · uptime               │  weather  │         │
//! ├────────┬────────────────────┼───────────┤  media  │
//! │ clock  │    calendar        │  meters   │         │
//! ├──────────────────────────────────────────────────┤
//! │ shelf: files kept at hand                        │
//! └──────────────────────────────────────────────────┘
//! ```

use crate::{
    actions::Action,
    icons,
    media::Control,
    notifications::{self, View},
    render::paint::TextStyle,
    state::{self, format_date},
    strings::{text, word},
    ui::{Ctx, Ui},
};
use norbanner_core::{
    anim::{Anim, Curve},
    calendar,
    geom::Rect,
};
use std::{
    cell::RefCell,
    collections::HashMap,
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};

mod media_page;
pub(crate) use media_page::line_slide;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Dashboard,
    /// The full forecast, opened from the summary or the bar's weather item.
    Weather,
    Workspaces,
    Media,
    Notifications,
}

impl Page {
    pub fn shows_media(self) -> bool {
        matches!(self, Self::Dashboard | Self::Media)
    }

    const ALL: [Self; 5] = [
        Self::Dashboard,
        Self::Workspaces,
        Self::Media,
        Self::Weather,
        Self::Notifications,
    ];

    fn index(self) -> usize {
        match self {
            Self::Dashboard => 0,
            Self::Workspaces => 1,
            Self::Media => 2,
            Self::Weather => 3,
            Self::Notifications => 4,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Dashboard => "tab_dashboard",
            Self::Weather => "tab_weather",
            Self::Workspaces => "tab_workspaces",
            Self::Media => "tab_media",
            Self::Notifications => "notification_center",
        }
    }
}

/// Shared dashboard geometry and motion. Values are logical pixels before
/// the dashboard density scale is applied.
mod theme {
    pub const TILE_ALPHA: f32 = 0.42;
    pub const CALENDAR_SLIDE_SECONDS: f32 = 0.26;
    pub const UPTIME_REFRESH: std::time::Duration = std::time::Duration::from_secs(60);
    pub const PROFILE_AVATAR_HEIGHT: f32 = 52.0;
    pub const CALENDAR_WEEKDAY_WIDTH: f32 = 0.72;
    pub const CALENDAR_MUTED_ALPHA: f32 = 0.46;
    pub const CALENDAR_MONTH_HEADER_EM: f32 = 2.0;
    pub const CALENDAR_BUTTON_EM: f32 = 0.9;
    pub const CALENDAR_WEEKDAY_ROW_EM: f32 = 0.8;
    pub const CALENDAR_ROWS: f32 = 6.0;
    pub const TODAY_MARKER_DIAMETER: f32 = 0.92;
    // Caelestia's DefaultSpatial animation token is 500 ms with the
    // expressiveDefaultSpatial cubic-bezier (0.38, 1.21, 0.22, 1).
    pub const PERFORMANCE_TWEEN_SECONDS: f32 = 0.5;
    pub const PERFORMANCE_MEMORY_WARNING: f32 = 0.85;
    pub const PERFORMANCE_STORAGE_WARNING: f32 = 0.9;
}

pub struct WorkspaceDrag {
    pub app_id: String,
    pub windows: Vec<isize>,
    pub source: windows::core::GUID,
    pub from: (f32, f32),
    pub moving: bool,
}

impl WorkspaceDrag {
    pub fn update(&mut self, (x, y): (f32, f32)) {
        self.moving |= (x - self.from.0).hypot(y - self.from.1) >= 5.0;
    }

    /// An icon can cover the destination card. Take the card hit even when
    /// the icon would normally receive the click.
    pub fn release(
        self,
        (x, y): (f32, f32),
        hits: &[crate::ui::Hit],
        desktops: &norbanner_shell::desktops::Desktops,
    ) -> Option<Action> {
        let index = hits.iter().rev().find_map(|hit| {
            if let crate::ui::HitKind::Click(Action::GoToDesktop(index)) = hit.kind
                && hit.rect.contains(x, y)
            {
                Some(index)
            } else {
                None
            }
        })?;
        self.drop_on(desktops.list.get(index)?.id)
    }

    fn drop_on(self, target: windows::core::GUID) -> Option<Action> {
        (self.moving && target != self.source).then_some(Action::MoveToDesktop {
            windows: self.windows,
            target,
        })
    }
}

#[derive(Default)]
pub struct DashState {
    pub workspace_drag: Option<WorkspaceDrag>,
    /// Virtual desktop currently being renamed inline (`(id, text)`).
    pub renaming: Option<(windows::core::GUID, String)>,
    /// Months away from the current one the calendar shows.
    pub month_offset: i32,
    /// The view shown in the dashboard.
    pub page: Page,
    previous_page: Option<Page>,
    page_slide: Option<Anim>,
    tab_indicator: Option<Anim>,
    workspace_emphasis: RefCell<HashMap<windows::core::GUID, Anim>>,
    pub notification_offset: usize,
    calendar_offset_seen: std::cell::Cell<i32>,
    calendar_changed: std::cell::Cell<Option<Instant>>,
    calendar_direction: std::cell::Cell<f32>,
    performance_tween: std::cell::Cell<PerformanceTween>,
}

#[derive(Clone, Copy, Debug, Default)]
struct PerformanceTween {
    from: [Option<f32>; 3],
    target: [Option<f32>; 3],
    started: Option<Instant>,
}

impl PerformanceTween {
    fn values(self, now: Instant) -> [Option<f32>; 3] {
        let Some(started) = self.started else {
            return self.target;
        };
        let progress = (now.saturating_duration_since(started).as_secs_f32()
            / theme::PERFORMANCE_TWEEN_SECONDS)
            .clamp(0.0, 1.0);
        let eased = expressive_default_spatial(progress);
        std::array::from_fn(|i| match (self.from[i], self.target[i]) {
            (Some(from), Some(target)) => Some(from + (target - from) * eased),
            (None, Some(target)) => Some(target * eased),
            (Some(from), None) => Some(from * (1.0 - eased)),
            (None, None) => None,
        })
    }

    fn animating(self, now: Instant) -> bool {
        self.started.is_some_and(|started| {
            now.saturating_duration_since(started)
                < Duration::from_secs_f32(theme::PERFORMANCE_TWEEN_SECONDS)
        })
    }
}

fn expressive_default_spatial(progress: f32) -> f32 {
    fn cubic(t: f32, p1: f32, p2: f32) -> f32 {
        let inverse = 1.0 - t;
        3.0 * inverse * inverse * t * p1 + 3.0 * inverse * t * t * p2 + t * t * t
    }

    // Invert the curve's x component before evaluating y, as CSS/QML's
    // cubic-bezier timing function does.
    let mut low = 0.0;
    let mut high = 1.0;
    for _ in 0..16 {
        let middle = (low + high) * 0.5;
        if cubic(middle, 0.38, 0.22) < progress {
            low = middle;
        } else {
            high = middle;
        }
    }
    cubic((low + high) * 0.5, 1.21, 1.0)
}

impl DashState {
    pub fn select(&mut self, page: Page, scale: f32, now: Instant) {
        if page == self.page {
            return;
        }
        self.workspace_drag = None;
        self.renaming = None;
        let indicator = self
            .tab_indicator
            .get_or_insert_with(|| Anim::new(self.page.index() as f32));
        if scale == 0.0 {
            indicator.snap(page.index() as f32);
            self.page_slide = None;
        } else {
            indicator.set(page.index() as f32, Curve::Emphasized, scale * 0.63, now);
            let mut slide = Anim::new(0.0);
            slide.set(1.0, Curve::StandardDecel, scale * 0.82, now);
            self.page_slide = Some(slide);
        }
        self.previous_page = Some(self.page);
        self.page = page;
    }

    pub fn animating(&self, now: Instant) -> bool {
        let page = self.page_slide.is_some_and(|slide| slide.animating(now))
            || self.tab_indicator.is_some_and(|tab| tab.animating(now));
        let workspaces = self.page == Page::Workspaces
            && self
                .workspace_emphasis
                .borrow()
                .values()
                .any(|anim| anim.animating(now));
        let dashboard_page = self.page == Page::Dashboard;
        let calendar = dashboard_page
            && (self.calendar_offset_seen.get() != self.month_offset
                || self.calendar_changed.get().is_some_and(|changed| {
                    now.saturating_duration_since(changed)
                        < Duration::from_secs_f32(theme::CALENDAR_SLIDE_SECONDS)
                }));
        let performance = dashboard_page && self.performance_tween.get().animating(now);
        page || workspaces || calendar || performance
    }

    fn performance_values(
        &self,
        target: [Option<f32>; 3],
        anim_scale: f32,
        now: Instant,
    ) -> [Option<f32>; 3] {
        let mut tween = self.performance_tween.get();
        if anim_scale == 0.0 {
            if tween.target != target || tween.started.is_some() {
                tween = PerformanceTween {
                    from: target,
                    target,
                    started: None,
                };
                self.performance_tween.set(tween);
            }
            return target;
        }
        if tween.target != target {
            let current = tween.values(now);
            tween = PerformanceTween {
                from: current,
                target,
                started: Some(now),
            };
            self.performance_tween.set(tween);
        }
        tween.values(now)
    }

    fn transition(&self, now: Instant) -> (f32, f32) {
        let Some(slide) = self.page_slide else {
            return (1.0, 0.0);
        };
        let from = self.previous_page.unwrap_or(self.page).index() as i32;
        let direction = (self.page.index() as i32 - from).signum() as f32;
        (slide.value(now), direction)
    }

    fn calendar_transition(&self, anim_scale: f32, now: Instant) -> (f32, f32) {
        let previous = self.calendar_offset_seen.get();
        if previous != self.month_offset {
            self.calendar_offset_seen.set(self.month_offset);
            self.calendar_direction
                .set((self.month_offset - previous).signum() as f32);
            self.calendar_changed
                .set((anim_scale > 0.0).then_some(now));
        }
        if anim_scale == 0.0 {
            self.calendar_changed.set(None);
            return (1.0, 0.0);
        }
        let Some(changed) = self.calendar_changed.get() else {
            return (1.0, 0.0);
        };
        let progress = (now.saturating_duration_since(changed).as_secs_f32()
            / theme::CALENDAR_SLIDE_SECONDS)
            .clamp(0.0, 1.0);
        (
            1.0 - (1.0 - progress).powi(3),
            self.calendar_direction.get(),
        )
    }
}

struct Layout {
    user_h: f32,
    row_h: f32,
    date_w: f32,
    calendar_w: f32,
    resources_w: f32,
    media_w: f32,
    shelf_h: f32,
}

fn layout(ui: &Ctx) -> Layout {
    let t = ui.t;
    // Compact: the calendar's cell sets the panel's height and much of its
    // width.
    let cell = t.font.normal * 1.85;
    // Base the compact clock column on the widest abbreviated weekday in
    // the user's locale, so even long native abbreviations fit cleanly.
    static WEEKDAY_ABBREVIATION_CHARS: OnceLock<usize> = OnceLock::new();
    let weekday_chars = *WEEKDAY_ABBREVIATION_CHARS.get_or_init(|| {
        (0..7)
            .map(|day| format_date(2023, 1, day + 1, "ddd").chars().count())
            .max()
            .unwrap_or(2)
    }) as f32;
    let date_w = t
        .dash_date_width
        .max(weekday_chars * t.font.normal * theme::CALENDAR_WEEKDAY_WIDTH + t.padding.large * 2.0);
    // The cover style wants room: the song takes more width.
    let front = ui.config.dashboard.media_style != "classic";
    let media = if front {
        t.dash_media_width * 1.1
    } else {
        t.dash_media_width
    };
    Layout {
        user_h: theme::PROFILE_AVATAR_HEIGHT + t.padding.large * 2.0,
        row_h: cell * 7.0 + t.font.large * 2.0 + t.padding.large * 2.0,
        date_w,
        calendar_w: cell * 7.0 + t.padding.large * 2.0,
        resources_w: t.font.normal * 10.5 + t.padding.large * 2.0,
        media_w: media,
        shelf_h: t.font.normal * 4.0,
    }
}

/// The drawer's natural size.
pub fn size(ui: &Ctx) -> (f32, f32) {
    let t = ui.t;
    let l = layout(ui);
    let gap = t.spacing.medium;
    let left = l.date_w + l.calendar_w + l.resources_w + gap * 2.0;
    let w = left + gap + l.media_w + t.padding.large * 2.0;
    let h =
        tabs_height(t) + gap + l.user_h + gap + l.row_h + gap + l.shelf_h + t.padding.large * 2.0;
    (w, h)
}

/// Kept for the drawer's placement: the dashboard and the forecast share one
/// size, so there is no jump when the weather card opens its full page.
pub fn animated_size(ui: &Ctx, _dash: &DashState, _now: Instant) -> (f32, f32) {
    size(ui)
}

pub fn draw(ui: &mut Ui, rect: Rect, dash: &DashState) {
    let t = *ui.t;
    let area = rect.inset(t.padding.large);
    tabs(ui, area, dash);
    let bounds = page_body(&t, rect);
    let (progress, direction) = if ui.config.appearance.anim() == 0.0 {
        (1.0, 0.0)
    } else {
        dash.transition(ui.now)
    };
    if progress <= 0.001 {
        return;
    }
    let before = ui.p.opacity;
    if dash.page != Page::Workspaces {
        ui.p.opacity *= progress;
    }
    let body = Rect::new(
        bounds.x + direction * (1.0 - progress) * t.spacing.large_increased,
        bounds.y,
        bounds.w,
        bounds.h,
    );
    ui.p.clip(bounds);
    let first_hit = ui.hits.len();
    match dash.page {
        Page::Weather => weather_page(ui, body),
        Page::Dashboard => dashboard_page(ui, body, dash),
        Page::Workspaces => workspaces_page(ui, body, dash, progress),
        Page::Media => media_page::draw(ui, body),
        Page::Notifications => {
            notifications::draw_panel(ui, body, View::Dashboard, dash.notification_offset)
        }
    }
    crate::ui::clip_hits(&mut ui.hits[first_hit..], bounds);
    ui.p.unclip();
    ui.p.opacity = before;
}

pub(crate) fn page_body(t: &crate::tokens::Tokens, rect: Rect) -> Rect {
    let area = rect.inset(t.padding.large);
    let top = tabs_height(t) + t.spacing.medium;
    Rect::new(area.x, area.y + top, area.w, (area.h - top).max(0.0))
}

fn tabs_height(t: &crate::tokens::Tokens) -> f32 {
    t.font.normal * 2.6
}

fn tab_width(t: &crate::tokens::Tokens) -> f32 {
    t.font.normal * 7.5
}

const TAB_INSET: f32 = 3.0;

fn tabs(ui: &mut Ui, area: Rect, dash: &DashState) {
    let t = *ui.t;
    let pal = *ui.pal;
    let count = if ui.config.notifications.enabled {
        Page::ALL.len()
    } else {
        Page::ALL.len() - 1
    };
    let available = (area.w - TAB_INSET * 2.0) / count as f32;
    let width = if ui.config.dashboard.full_width_tabs {
        available
    } else {
        tab_width(&t).min(available)
    };
    if width <= 0.0 {
        return;
    }
    let track = Rect::new(
        area.x,
        area.y,
        width * count as f32 + TAB_INSET * 2.0,
        tabs_height(&t),
    );
    if ui.config.dashboard.full_width_tabs {
        ui.p.rect(
            Rect::new(track.x, track.bottom(), track.w, 1.0),
            0.0,
            pal.outline_variant,
        );
    } else {
        ui.p.rect(track, track.h / 2.0, pal.surface_container_high);
    }
    let target = dash.page.index() as f32;
    let active = if ui.config.appearance.anim() == 0.0 {
        target
    } else {
        dash.tab_indicator.map_or(target, |tab| tab.value(ui.now))
    }
    .clamp(0.0, (count - 1) as f32);
    let cell = |index: f32| {
        Rect::new(
            track.x + TAB_INSET + width * index,
            track.y + TAB_INSET,
            width,
            track.h - TAB_INSET * 2.0,
        )
    };
    let pill = cell(active);
    if ui.config.dashboard.full_width_tabs {
        ui.p.rect(
            Rect::new(pill.x + width * 0.2, track.bottom() - 3.0, width * 0.6, 3.0),
            1.5,
            pal.primary,
        );
    } else {
        ui.p.rect(pill, pill.h / 2.0, pal.secondary_container);
    }
    let style = TextStyle::new(t.font.normal).weight(600.).center();
    let size = t.icon.small * 0.85;
    // Reserve room for the icons even when a translated label needs ellipsis.
    let mut widths = [0.; Page::ALL.len()];
    let label_room = width - size - t.spacing.extra_small - t.padding.small;
    let show_icons = ui.config.dashboard.full_width_tabs && label_room >= t.font.normal * 2.;
    if show_icons {
        for (index, page) in Page::ALL.iter().take(count).enumerate() {
            widths[index] = (ui.p.measure(word(page.label()), style).0 + 6.).min(label_room);
        }
    }
    for (index, page) in Page::ALL.into_iter().take(count).enumerate() {
        let pill = cell(index as f32);
        if dash.page != page {
            ui.button(
                pill,
                pill.h / 2.0,
                pal.on_surface,
                Action::DashboardPage(page),
            );
        }
        let label = word(page.label());
        let strength = (1.0 - (active - index as f32).abs()).max(0.0);
        let ink = pal.on_surface_variant.mix(
            if ui.config.dashboard.full_width_tabs {
                pal.primary
            } else {
                pal.on_secondary_container
            },
            strength,
        );
        let mut text_rect = pill;
        if show_icons {
            let glyph = match page {
                Page::Dashboard => icons::APPS,
                Page::Weather => icons::LIGHT_MODE,
                Page::Media => icons::MUSIC_NOTE,
                Page::Workspaces => icons::WORK,
                Page::Notifications => icons::NOTIFICATIONS,
            };
            let label_w = widths[index];
            let group_w = size + t.spacing.extra_small + label_w;
            let group = pill.centered(group_w, pill.h);
            ui.p.icon(
                glyph,
                group.x + size / 2.,
                group.center().1,
                size,
                strength,
                ink,
            );
            text_rect = Rect::new(group.right() - label_w, group.y, label_w, group.h);
        }
        ui.p.text(label, text_rect, style, ink);
    }
}

/// The full weather forecast, a click away from the summary and the bar's
/// weather item: the forecast and a refresh button.
fn weather_page(ui: &mut Ui, area: Rect) {
    let t = *ui.t;
    let pal = *ui.pal;
    let gap = t.spacing.medium;
    let head = t.font.normal * 2.6;
    ui.icon_button(
        Rect::new(area.right() - head, area.y, head, head),
        icons::CACHED,
        t.icon.medium,
        0.0,
        Some(pal.surface_container_high),
        pal.on_surface_variant,
        Action::RefreshWeather,
    );
    ui.p.text(
        word("tab_weather"),
        Rect::new(area.x, area.y, area.w - head - gap, head),
        TextStyle::new(t.font.large).weight(600.0),
        pal.on_surface,
    );
    let body = Rect::new(area.x, area.y + head + gap, area.w, area.h - head - gap);
    super::weather::page(ui, body);
}

fn open_workspace_apps(
    desktop_apps: &[Vec<crate::state::DesktopApp>],
) -> Vec<(usize, Vec<crate::state::DesktopApp>)> {
    desktop_apps
        .iter()
        .enumerate()
        .map(|(index, apps)| {
            let apps: Vec<_> = apps
                .iter()
                .filter(|app| !app.windows.is_empty())
                .cloned()
                .collect();
            // Empty desktops are still drop targets.
            (index, apps)
        })
        .collect()
}

fn workspaces_page(ui: &mut Ui, area: Rect, dash: &DashState, progress: f32) {
    let t = *ui.t;
    let pal = *ui.pal;
    let gap = t.spacing.medium;
    // Narrow vertical strip sized only for the + icon instead of a full card.
    let add_w = (t.icon.large * 1.4).max(36.0 * t.density);
    let grid = Rect::new(area.x, area.y, (area.w - add_w - gap).max(0.0), area.h);
    let add_rect = Rect::new(area.right() - add_w, area.y, add_w, area.h);
    let add_hovered = ui.hovered(add_rect);
    ui.p.rect(
        add_rect,
        t.rounding.extra_large,
        if add_hovered {
            pal.secondary_container
        } else {
            ui.layer
        },
    );
    ui.button(
        add_rect,
        t.rounding.extra_large,
        pal.on_surface,
        Action::AddDesktop,
    );
    ui.p.icon(
        icons::ADD,
        add_rect.center().0,
        add_rect.center().1,
        t.icon.medium,
        1.0,
        if add_hovered {
            pal.on_secondary_container
        } else {
            pal.on_surface_variant
        },
    );
    let desktops = open_workspace_apps(&ui.state.desktop_apps);
    if desktops.is_empty() {
        ui.p.text(
            word("workspaces_empty"),
            grid,
            TextStyle::new(t.font.normal).center(),
            pal.on_surface_variant,
        );
        return;
    }
    let columns = desktops.len().min(5);
    let rows = desktops.len().div_ceil(columns);
    let card_w = (grid.w - gap * (columns - 1) as f32) / columns as f32;
    let card_h = (grid.h - gap * (rows - 1) as f32) / rows as f32;
    let current = ui.state.desktops.current;
    let desktops_list = &ui.state.desktops.list;
    let desktop_count = desktops_list.len();
    let scale = if ui.config.bar.workspaces.switch_animation {
        ui.config.appearance.anim()
    } else {
        0.0
    };
    let drag = dash.workspace_drag.as_ref().filter(|drag| drag.moving);
    let mut emphasis = dash.workspace_emphasis.borrow_mut();
    emphasis.retain(|id, _| desktops_list.iter().any(|desktop| desktop.id == *id));
    for (slot, (index, apps)) in desktops.into_iter().enumerate() {
        let column = slot % columns;
        let row = slot / columns;
        let delay = (row + column).min(5) as f32 * 0.055;
        let visibility = Curve::ExpressiveFastEffects.ease((progress - delay) / (1.0 - delay));
        if visibility <= 0.001 {
            continue;
        }
        let before = ui.p.opacity;
        ui.p.opacity *= visibility;
        let card = Rect::new(
            grid.x + column as f32 * (card_w + gap),
            grid.y + row as f32 * (card_h + gap) + (1.0 - visibility) * t.spacing.medium,
            card_w,
            card_h,
        );
        let desktop_id = desktops_list.get(index).map(|d| d.id);
        let target = if index == current { 1.0 } else { 0.0 };
        let selected = desktops_list.get(index).map_or(target, |desktop| {
            let anim = emphasis
                .entry(desktop.id)
                .or_insert_with(|| Anim::new(target));
            if scale == 0.0 {
                anim.snap(target);
            } else {
                anim.set(target, Curve::ExpressiveDefaultEffects, scale, ui.now);
            }
            anim.value(ui.now)
        });
        ui.p.rect(
            card,
            t.rounding.extra_large,
            ui.layer.mix(pal.secondary_container, selected),
        );
        if let Some(drag) = drag
            && desktop_id.is_some_and(|id| id != drag.source)
            && ui.hovered(card)
        {
            ui.p.outline(card, t.rounding.extra_large, 2.0, pal.primary);
        }
        ui.button(
            card,
            t.rounding.extra_large,
            pal.on_surface,
            Action::GoToDesktop(index),
        );
        let ink = pal.on_surface.mix(pal.on_secondary_container, selected);
        let header_h = t.font.normal * 2.0;
        let header = Rect::new(
            card.x + t.padding.small,
            card.y + t.padding.medium,
            (card.w - t.padding.small * 2.0).max(0.0),
            header_h,
        );
        let btn_s = (header_h * 0.85).min((header.w * 0.18).max(0.0));
        let renaming_here = desktop_id
            .zip(dash.renaming.as_ref())
            .filter(|(id, (rid, _))| *id == *rid)
            .map(|(_, (_, buf))| buf.as_str());
        let name = desktops_list
            .get(index)
            .and_then(|desktop| desktop.name.as_deref())
            .filter(|s| !s.trim().is_empty())
            .map_or_else(
                || format!("{} {}", word("workspace"), index + 1),
                str::to_owned,
            );
        if let Some(buf) = renaming_here {
            let input = header.inset(2.0);
            ui.p.rect(input, input.h / 2.0, pal.surface_container_highest);
            ui.p.outline(input.inset(0.75), input.h / 2.0, 1.5, pal.primary);
            let shown = format!("{buf}|");
            ui.p.text(
                &shown,
                input.inset(t.padding.small),
                TextStyle::new(t.font.smaller).weight(600.0).center(),
                pal.on_surface,
            );
        } else {
            let left_r = Rect::new(header.x, header.center().1 - btn_s / 2.0, btn_s, btn_s);
            let right_r = Rect::new(
                header.right() - btn_s,
                header.center().1 - btn_s / 2.0,
                btn_s,
                btn_s,
            );
            if let Some(id) = desktop_id {
                if index > 0 && btn_s >= 14.0 {
                    ui.icon_button(
                        left_r,
                        icons::CHEVRON_LEFT,
                        btn_s * 0.72,
                        1.0,
                        None,
                        ink.with_alpha(0.75),
                        Action::ReorderDesktop {
                            id,
                            index: index - 1,
                        },
                    );
                }
                if index + 1 < desktop_count && btn_s >= 14.0 {
                    ui.icon_button(
                        right_r,
                        icons::CHEVRON_RIGHT,
                        btn_s * 0.72,
                        1.0,
                        None,
                        ink.with_alpha(0.75),
                        Action::ReorderDesktop {
                            id,
                            index: index + 1,
                        },
                    );
                }
            }
            let title_x = left_r.right() + 2.0;
            let title_w = (right_r.x - 2.0 - title_x).max(0.0);
            ui.p.text(
                &name,
                Rect::new(title_x, header.y, title_w, header.h),
                TextStyle::new(t.font.normal).weight(600.0).center(),
                ink,
            );
        }
        let footer_s = (t.font.normal * 1.7).min((card.w * 0.2).max(0.0));
        let footer_reserve = if desktop_id.is_some() && footer_s >= 14.0 {
            footer_s + t.padding.small
        } else {
            0.0
        };
        if let Some(id) = desktop_id
            && footer_s >= 14.0
            && renaming_here.is_none()
        {
            let fy = card.bottom() - t.padding.small - footer_s;
            let mut rx = card.right() - t.padding.small - footer_s;
            if desktop_count > 1 {
                let del_r = Rect::new(rx, fy, footer_s, footer_s);
                let del_ink = if ui.hovered(del_r) {
                    pal.error
                } else {
                    ink.with_alpha(0.6)
                };
                ui.icon_button(
                    del_r,
                    icons::DELETE,
                    footer_s * 0.58,
                    1.0,
                    None,
                    del_ink,
                    Action::RemoveDesktop(id),
                );
                rx -= footer_s + 2.0;
            }
            let edit_r = Rect::new(rx, fy, footer_s, footer_s);
            ui.icon_button(
                edit_r,
                icons::EDIT,
                footer_s * 0.56,
                1.0,
                None,
                ink.with_alpha(0.65),
                Action::StartRenameDesktop(id),
            );
        }
        let icon = t.icon.large * 1.2;
        let tile_gap = t.spacing.medium;
        let cols = ((card.w - t.padding.large * 2.0) / (icon + tile_gap))
            .floor()
            .max(1.0) as usize;
        let start_y = header.bottom() + t.padding.small;
        let rows = ((card.bottom() - t.padding.small - footer_reserve - start_y) / (icon + tile_gap))
            .floor()
            .max(0.0) as usize;
        for (n, app) in apps.into_iter().take(cols.saturating_mul(rows)).enumerate() {
            let col = n % cols;
            let row = n / cols;
            let tile = Rect::new(
                card.x + t.padding.large + col as f32 * (icon + tile_gap),
                start_y + row as f32 * (icon + tile_gap),
                icon,
                icon,
            );
            if drag.is_some_and(|d| d.windows == app.windows) {
                ui.p.opacity *= 0.35;
            }
            ui.button(
                tile,
                t.rounding.medium,
                pal.on_surface,
                Action::ActivateApp {
                    desktop: index,
                    windows: app.windows,
                },
            );
            if let Some(image) = ui.state.icons.get(&app.app_id) {
                ui.p.image_fit(
                    state::image_key(&app.app_id),
                    &image,
                    tile.inset(t.padding.small),
                );
            } else {
                let (cx, cy) = tile.center();
                ui.p.circle(cx, cy, icon * 0.18, pal.outline);
            }
            ui.p.opacity = before * visibility;
        }
        ui.p.opacity = before;
    }
    if let Some(drag) = drag
        && let Some((x, y)) = ui.pointer
    {
        let side = t.icon.large * 1.2;
        let tile = Rect::new(x - side / 2., y - side / 2., side, side);
        ui.p.rect(tile, t.rounding.medium, pal.primary_container);
        if let Some(image) = ui.state.icons.get(&drag.app_id) {
            ui.p.image_fit(
                state::image_key(&drag.app_id),
                &image,
                tile.inset(t.padding.small),
            );
        } else {
            ui.p.circle(x, y, side * 0.18, pal.primary);
        }
    }
}

fn dashboard_page(ui: &mut Ui, area: Rect, dash: &DashState) {
    let t = *ui.t;
    let l = layout(&ui.ctx());
    let gap = t.spacing.medium;
    let shelf = Rect::new(area.x, area.bottom() - l.shelf_h, area.w, l.shelf_h);
    super::shelf::draw(ui, shelf);
    let area = Rect::new(area.x, area.y, area.w, area.h - l.shelf_h - gap);
    let media_x = area.right() - l.media_w;
    let main_w = media_x - gap - area.x;
    // The weather summary gets a little room for its icon badge and its
    // temperature; the profile card keeps the rest of the top row.
    let weather_w = (main_w * 0.32).max(l.date_w * 1.2).min(main_w * 0.40);
    let weather = Rect::new(area.x, area.y, weather_w, l.user_h);
    let user_x = weather.right() + gap;
    let user = Rect::new(user_x, area.y, (media_x - gap - user_x).max(1.0), l.user_h);
    let row_y = area.y + l.user_h + gap;
    let row_h = area.bottom() - row_y;
    let date = Rect::new(area.x, row_y, l.date_w, row_h);
    let calendar_x = date.right() + gap;
    let calendar = Rect::new(calendar_x, row_y, l.calendar_w, row_h);
    let resources_x = calendar.right() + gap;
    let resources = Rect::new(resources_x, row_y, media_x - gap - resources_x, row_h);
    let media = Rect::new(media_x, area.y, l.media_w, area.h);
    super::weather::summary(ui, weather);
    user_card(ui, user);
    date_card(ui, date);
    calendar_card(ui, calendar, dash);
    resources_card(ui, resources, dash);
    media_card(ui, media);
}

fn user_card(ui: &mut Ui, rect: Rect) {
    let t = *ui.t;
    let pal = *ui.pal;
    ui.card(rect, t.rounding.extra_large);
    let side = rect.h - t.padding.large * 2.0;
    let avatar = Rect::new(
        rect.x + t.padding.large,
        rect.y + t.padding.large,
        side,
        side,
    );
    if let Some(image) = ui.state.avatar.clone() {
        ui.p.image(state::image_key("avatar"), &image, avatar, side / 2.0);
    } else {
        ui.p.circle(
            avatar.x + side / 2.0,
            avatar.y + side / 2.0,
            side / 2.0,
            pal.primary_container,
        );
        ui.p.icon(
            icons::ACCOUNT_CIRCLE,
            avatar.x + side / 2.0,
            avatar.y + side / 2.0,
            side * 0.7,
            1.0,
            pal.on_primary_container,
        );
    }
    let x = avatar.right() + t.spacing.large;
    let w = (rect.right() - t.padding.large - x).max(1.0);
    // Name, how long the machine has been on, and which Windows: three
    // lines beside the avatar, with the whole card's width for them.
    let name = ui.state.user_name.clone();
    let name_style = TextStyle::new(t.font.large).weight(600.0);
    let name_h = t.font.large * 1.3;
    let line_font = t.font.smaller;
    let line_h = line_font * 1.45;
    static OS_LABEL: OnceLock<Option<String>> = OnceLock::new();
    let system = OS_LABEL.get_or_init(|| {
        norbanner_shell::system::windows_name().map(|name| {
            let name = short_windows_name(&name);
            match norbanner_shell::system::windows_build_number() {
                Some(build) => format!("{name} · {} {build}", text().os_build),
                None => name,
            }
        })
    });
    let lines = if system.is_some() { 2.0 } else { 1.0 };
    let group_h = name_h + line_h * lines + t.spacing.extra_small;
    let mut y = rect.y + (rect.h - group_h) / 2.0;
    ui.p.text(
        &name,
        Rect::new(x, y, w, name_h),
        name_style,
        pal.on_surface,
    );
    y += name_h + t.spacing.extra_small;
    let uptime = format!("{} {}", text().up_for, format_uptime(cached_uptime(ui.now)));
    let info = [
        Some((icons::SCHEDULE, uptime.as_str(), pal.tertiary)),
        system.as_deref().map(|s| (icons::SETTINGS, s, pal.primary)),
    ];
    for (glyph, label, ink) in info.into_iter().flatten() {
        ui.p.icon(
            glyph,
            x + t.icon.small / 2.0,
            y + line_h / 2.0,
            t.icon.small * 0.9,
            0.0,
            ink,
        );
        let tx = x + t.icon.small + t.spacing.small;
        ui.p.text(
            label,
            Rect::new(tx, y, (x + w - tx).max(1.0), line_h),
            TextStyle::new(line_font),
            pal.on_surface_variant,
        );
        y += line_h;
    }
}

fn cached_uptime(now: Instant) -> Duration {
    static CACHE: OnceLock<Mutex<Option<(Instant, Duration)>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(None));
    let Ok(mut cached) = cache.lock() else {
        return norbanner_shell::sysinfo::uptime();
    };
    if let Some((sampled, uptime)) = *cached
        && now.saturating_duration_since(sampled) < theme::UPTIME_REFRESH
    {
        return uptime;
    }
    let uptime = norbanner_shell::sysinfo::uptime();
    *cached = Some((now, uptime));
    uptime
}

fn format_uptime(uptime: std::time::Duration) -> String {
    let s = text();
    let minutes = uptime.as_secs() / 60;
    let (days, hours, mins) = (minutes / 1440, (minutes / 60) % 24, minutes % 60);
    let unit = |n: u64, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    if days > 0 {
        format!(
            "{}, {}",
            unit(days, s.day, s.days),
            unit(hours, s.hour, s.hours)
        )
    } else if hours > 0 {
        format!(
            "{}, {}",
            unit(hours, s.hour, s.hours),
            unit(mins, s.minute, s.minutes)
        )
    } else {
        unit(mins, s.minute, s.minutes)
    }
}

fn date_card(ui: &mut Ui, rect: Rect) {
    let t = *ui.t;
    let pal = *ui.pal;
    ui.card(rect, t.rounding.large);
    ui.click(rect, Action::OpenDateSettings);
    let clock = ui.state.clock;
    let twelve = ui.config.services.use_twelve_hour_clock;
    let big = TextStyle::new(t.font.extra_large * 1.25)
        .weight(600.0)
        .center();
    let line = big.size * 1.2;
    let total = line * 2.0 + t.font.normal * 1.6 + t.font.normal * 1.4 + t.spacing.small * 2.0;
    let mut y = rect.y + (rect.h - total) / 2.0;
    ui.p.text(
        &clock.hour_text(twelve),
        Rect::new(rect.x, y, rect.w, line),
        big,
        pal.secondary,
    );
    y += line;
    ui.p.text(
        "•••",
        Rect::new(rect.x, y - line * 0.25, rect.w, line * 0.5),
        TextStyle::new(t.font.small).center(),
        pal.primary,
    );
    ui.p.text(
        &format!("{:02}", clock.minute),
        Rect::new(rect.x, y, rect.w, line),
        big,
        pal.secondary,
    );
    y += line + t.spacing.small;
    let weekday = format_date(clock.year, clock.month, clock.day, "ddd");
    let day = format_date(clock.year, clock.month, clock.day, "d MMM");
    let weekday_font = t.font.normal.min(
        (rect.w / (weekday.chars().count().max(1) as f32 * theme::CALENDAR_WEEKDAY_WIDTH))
            .max(t.font.small),
    );
    ui.p.text(
        &weekday,
        Rect::new(rect.x, y, rect.w, t.font.normal * 1.6),
        TextStyle::new(weekday_font).weight(500.0).center(),
        pal.tertiary,
    );
    y += t.font.normal * 1.6;
    ui.p.text(
        &day,
        Rect::new(rect.x, y, rect.w, t.font.normal * 1.4),
        TextStyle::new(t.font.smaller).center(),
        pal.on_surface_variant,
    );
}

fn calendar_card(ui: &mut Ui, rect: Rect, dash: &DashState) {
    let t = *ui.t;
    let pal = *ui.pal;
    ui.card(rect, t.rounding.extra_large);
    let today = ui.state.clock;
    let (year, month) = calendar::add_months(today.year, today.month, dash.month_offset);
    let area = rect.inset(t.padding.large);
    ui.scroll(rect, Action::CalendarMonth(0));
    let (month_progress, month_direction) =
        dash.calendar_transition(ui.config.appearance.anim(), ui.now);

    // Header: month name between previous/next buttons.
    let header_h = t.font.large * theme::CALENDAR_MONTH_HEADER_EM;
    let title = format_date(year, month, 1, "MMMM yyyy");
    let button = header_h * theme::CALENDAR_BUTTON_EM;
    ui.icon_button(
        Rect::new(area.x, area.y + (header_h - button) / 2.0, button, button),
        icons::CHEVRON_LEFT,
        t.icon.medium,
        0.0,
        None,
        pal.tertiary,
        Action::CalendarMonth(-1),
    );
    ui.icon_button(
        Rect::new(
            area.right() - button,
            area.y + (header_h - button) / 2.0,
            button,
            button,
        ),
        icons::CHEVRON_RIGHT,
        t.icon.medium,
        0.0,
        None,
        pal.tertiary,
        Action::CalendarMonth(1),
    );
    let title_rect = Rect::new(area.x + button, area.y, area.w - button * 2.0, header_h);
    let month_slide = month_direction * (1.0 - month_progress) * t.spacing.large_increased;
    ui.p.clip(area);
    let opacity = ui.p.opacity;
    ui.p.opacity *= month_progress;
    ui.click(
        Rect::new(
            title_rect.x + month_slide,
            title_rect.y,
            title_rect.w,
            title_rect.h,
        ),
        Action::CalendarMonth(-dash.month_offset),
    );
    ui.p.text(
        &title,
        Rect::new(
            title_rect.x + month_slide,
            title_rect.y,
            title_rect.w,
            title_rect.h,
        ),
        TextStyle::new(t.font.normal).weight(500.0).center(),
        pal.primary,
    );

    let first = state::first_weekday();
    let cell = area.w / 7.0;
    let mut y = area.y + header_h;
    // Weekday initials.
    for i in 0..7u32 {
        let wd = (first + i) % 7;
        // 2023-01-01 was a Sunday: day 1 + wd is that weekday.
        let name = format_date(2023, 1, 1 + wd, "ddd");
        let short = name;
        let weekday_font = t.font.smaller.min(
            (cell / (short.chars().count().max(1) as f32 * theme::CALENDAR_WEEKDAY_WIDTH))
                .max(t.font.small),
        );
        let c = if wd == 0 || wd == 6 {
            pal.secondary
        } else {
            pal.on_surface_variant
        };
        ui.p.text(
            &short,
            Rect::new(
                area.x + cell * i as f32 + month_slide,
                y,
                cell,
                cell * theme::CALENDAR_WEEKDAY_ROW_EM,
            ),
            TextStyle::new(weekday_font).weight(500.0).center(),
            c,
        );
    }
    y += cell * theme::CALENDAR_WEEKDAY_ROW_EM;
    let rows = (area.bottom() - y) / theme::CALENDAR_ROWS;
    for (i, day) in calendar::grid(year, month, first).iter().enumerate() {
        let col = (i % 7) as f32;
        let row = (i / 7) as f32;
        let cell_rect = Rect::new(
            area.x + col * cell + month_slide,
            y + row * rows,
            cell,
            rows,
        );
        let is_today = day.in_month && dash.month_offset == 0 && day.day == today.day;
        let mut colour = if day.in_month {
            pal.on_surface
        } else {
            pal.on_surface_variant
                .with_alpha(theme::CALENDAR_MUTED_ALPHA)
        };
        if is_today {
            let side = cell.min(rows) * theme::TODAY_MARKER_DIAMETER;
            let (cx, cy) = cell_rect.center();
            ui.p.circle(cx, cy, side / 2.0, pal.primary);
            colour = pal.on_primary;
        }
        let style =
            TextStyle::new(t.font.smaller)
                .center()
                .weight(if is_today { 600.0 } else { 400.0 });
        const DAY_STRINGS: [&str; 31] = [
            "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16",
            "17", "18", "19", "20", "21", "22", "23", "24", "25", "26", "27", "28", "29", "30",
            "31",
        ];
        if let Some(day_str) = DAY_STRINGS.get(day.day.saturating_sub(1) as usize) {
            ui.p.text(day_str, cell_rect, style, colour);
        } else {
            ui.p.text(&day.day.to_string(), cell_rect, style, colour);
        }
    }
    ui.p.opacity = opacity;
    ui.p.unclip();
}

/// The performance meters: three channel strips, each with a tonal icon, its
/// name, the live percentage and a vertical bar that fills from the bottom.
/// Values glide to their new level instead of jumping.
fn resources_card(ui: &mut Ui, rect: Rect, dash: &DashState) {
    let t = *ui.t;
    let pal = *ui.pal;
    ui.card(rect, t.rounding.extra_large);

    let usage = ui.state.usage;
    // Quantize to whole-percent steps matching the displayed `{:.0}%` labels
    // so sub-1% noise never restarts a 500 ms full-screen tween animation.
    let quantize = |v: f32| (v.clamp(0.0, 1.0) * 100.0).round() / 100.0;
    let targets = [
        usage.cpu_available.then(|| quantize(usage.cpu)),
        (usage.memory_total > 0).then(|| quantize(usage.memory())),
        (usage.disk_total > 0).then(|| quantize(usage.disk())),
    ];
    let values = dash.performance_values(targets, ui.config.appearance.anim(), ui.now);
    let accents = [
        pal.primary,
        if targets[1].is_some_and(|v| v >= theme::PERFORMANCE_MEMORY_WARNING) {
            pal.error
        } else {
            pal.secondary
        },
        if targets[2].is_some_and(|v| v >= theme::PERFORMANCE_STORAGE_WARNING) {
            pal.error
        } else {
            pal.tertiary
        },
    ];
    // Each meter is told by its icon (chip, memory, drive) rather than a
    // title, which kept the panel wide.
    let glyphs = [icons::MEMORY, icons::MEMORY_ALT, icons::HARD_DRIVE];

    let area = rect.inset(t.padding.medium);
    let gap = t.spacing.small;
    let column_w = (area.w - gap * 2.0) / 3.0;
    // Measure "100%" once for all three columns of identical width.
    let room = column_w - t.padding.small * 2.0;
    let mut pct_size = t.font.normal * 1.45;
    let widest =
        ui.p.measure("100%", TextStyle::new(pct_size).weight(800.0))
            .0
            .max(1.0);
    if widest > room {
        pct_size *= room / widest;
    }
    let pct_style = TextStyle::new(pct_size).weight(800.0).center();
    for index in 0..3 {
        let tile = Rect::new(
            area.x + index as f32 * (column_w + gap),
            area.y,
            column_w,
            area.h,
        );
        ui.p.rect(
            tile,
            t.rounding.large,
            pal.surface_container_high.fade(theme::TILE_ALPHA),
        );
        let accent = accents[index];
        let cx = tile.center().0;
        let label_y = tile.y + t.padding.medium;
        let label_h = t.font.small * 1.35;
        ui.p.icon(
            glyphs[index],
            cx,
            label_y + label_h / 2.0,
            t.icon.small,
            0.0,
            pal.on_surface_variant,
        );

        let value = values[index];
        let percent = value.map_or_else(|| "—".to_string(), |v| format!("{:.0}%", v * 100.0));
        let pct_y = label_y + label_h + t.spacing.extra_small;
        let pct_h = t.font.normal * 1.75;
        ui.p.text(
            &percent,
            Rect::new(tile.x + 1.0, pct_y, tile.w - 2.0, pct_h),
            pct_style,
            pal.on_surface,
        );
        // How much, under the share: memory and disk in use, in GB.
        let detail_y = pct_y + pct_h;
        let detail_h = t.font.small * 1.2;
        let used = match index {
            1 => (usage.memory_total > 0).then_some(usage.memory_used),
            2 => (usage.disk_total > 0).then_some(usage.disk_used),
            _ => None,
        };
        if let Some(bytes) = used {
            ui.p.text(
                &gigabytes(bytes),
                Rect::new(tile.x + 2.0, detail_y, tile.w - 4.0, detail_h),
                TextStyle::new(t.font.small * 0.9).weight(600.0).center(),
                pal.on_surface_variant,
            );
        }

        // The bar: a tall rounded track with a faint quarter scale and a
        // gradient fill whose upper edge marks the current level.
        let track_top = detail_y + detail_h + t.spacing.small;
        let track_bottom = tile.bottom() - t.padding.medium;
        let track_h = (track_bottom - track_top).max(t.font.small);
        let bar_w = (tile.w * 0.24).clamp(t.dash_progress * 1.6, t.osd_slider_width * 1.1);
        for step in 1..4 {
            let y = track_top + track_h * (step as f32 / 4.0);
            ui.p.line(
                (tile.x + t.padding.small, y),
                (tile.right() - t.padding.small, y),
                1.0,
                pal.on_surface.with_alpha(0.05),
            );
        }
        let track = Rect::new(cx - bar_w / 2.0, track_top, bar_w, track_h);
        ui.p.rect(track, bar_w / 2.0, pal.on_surface.with_alpha(0.09));
        if let Some(value) = value {
            let filled = (track.h * value.clamp(0.0, 1.0)).max(bar_w).min(track.h);
            let fill = Rect::new(track.x, track.bottom() - filled, bar_w, filled);
            ui.p.rect_gradient(fill, bar_w / 2.0, accent, accent.with_alpha(0.55));
        }
    }
}

/// "Windows 11 CoreSingleLanguage" → "Windows 11": the edition is noise
/// on a one-line label. Names without a version number stay whole.
fn short_windows_name(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().collect();
    match words
        .iter()
        .position(|w| w.chars().all(|c| c.is_ascii_digit()))
    {
        Some(i) => words[..=i].join(" "),
        None => name.to_string(),
    }
}

/// Bytes as gigabytes, short enough for a narrow meter: "8.1 GB", "349 GB".
fn gigabytes(bytes: u64) -> String {
    let gb = bytes as f64 / 1_073_741_824.0;
    if gb >= 100.0 {
        format!("{gb:.0} GB")
    } else {
        format!("{gb:.1} GB")
    }
}

fn media_front(ui: &mut Ui, rect: Rect) {
    let t = *ui.t;
    let pal = *ui.pal;
    let radius = t.rounding.extra_large * 2.0;
    ui.card(rect, radius);
    let widget = norbanner_config::Widget {
        kind: "music".into(),
        style: "front".into(),
        ..Default::default()
    };
    super::widgets::music_front_at(ui, &widget, rect, rect.inset(t.padding.large), radius);
    // The lyrics switch, readable over any cover.
    let lyrics_on = ui.config.dashboard.lyrics;
    let switch = t.icon.medium + t.padding.small * 2.0;
    ui.icon_button(
        Rect::new(
            rect.right() - switch - t.padding.medium,
            rect.y + t.padding.medium,
            switch,
            switch,
        ),
        icons::MUSIC_NOTE,
        t.icon.medium,
        if lyrics_on { 1.0 } else { 0.0 },
        Some(if lyrics_on {
            pal.secondary_container
        } else {
            norbanner_theme::Color::rgba(0.0, 0.0, 0.0, 0.4)
        }),
        if lyrics_on {
            pal.on_secondary_container
        } else {
            norbanner_theme::Color::rgba(1.0, 1.0, 1.0, 0.92)
        },
        Action::ToggleLyrics,
    );
}

fn media_card(ui: &mut Ui, rect: Rect) {
    let t = *ui.t;
    let pal = *ui.pal;
    if ui.config.dashboard.media_style != "classic" {
        media_front(ui, rect);
        return;
    }
    ui.card(rect, t.rounding.extra_large * 2.0);
    let track = ui.state.media.clone();
    let cover = t.dash_cover.min(rect.w - t.padding.large * 2.0);
    let (cx, _) = rect.center();
    let cy = rect.y + t.padding.large * 1.5 + cover / 2.0;
    // Progress arc around the cover: half a turn, starting bottom-left.
    let ring = cover / 2.0 + t.dash_progress * 1.5;
    let sweep = std::f32::consts::PI;
    let start = std::f32::consts::PI * 1.25;
    ui.p.arc(
        cx,
        cy,
        ring,
        start,
        sweep,
        t.dash_progress,
        pal.secondary_container,
    );
    if let Some(track) = &track
        && let Some(timeline) = track.timeline
    {
        let duration = timeline.duration.as_secs_f32();
        if duration > 0.0 {
            let progress =
                (timeline.position_at(ui.now).as_secs_f32() / duration).clamp(0.0, 1.0);
            ui.p.arc(
                cx,
                cy,
                ring,
                start,
                sweep * progress,
                t.dash_progress,
                pal.primary,
            );
        }
    }

    // A click on the cover brings the player forward (the lyrics switch,
    // after it, keeps its corner).
    if track.is_some() {
        ui.click(
            Rect::new(cx - cover / 2.0, cy - cover / 2.0, cover, cover),
            Action::OpenPlayer,
        );
    }
    // Lyrics island switch, in the corner: filled while it is on.
    let lyrics_on = ui.config.dashboard.lyrics;
    let switch = t.icon.medium + t.padding.small * 2.0;
    ui.icon_button(
        Rect::new(
            rect.right() - switch - t.padding.medium,
            rect.y + t.padding.medium,
            switch,
            switch,
        ),
        icons::MUSIC_NOTE,
        t.icon.medium,
        if lyrics_on { 1.0 } else { 0.0 },
        lyrics_on.then_some(pal.secondary_container),
        if lyrics_on {
            pal.on_secondary_container
        } else {
            pal.on_surface_variant
        },
        Action::ToggleLyrics,
    );
    let cover_rect = Rect::new(cx - cover / 2.0, cy - cover / 2.0, cover, cover);
    match track.as_ref().and_then(|track| track.artwork.clone()) {
        Some(art) => {
            let key = state::image_key(&format!(
                "cover:{}:{}",
                track.as_ref().map_or("", |t| &t.title),
                art.width
            ));
            ui.p.image(key, &art, cover_rect, cover / 2.0);
        }
        None => {
            ui.p.circle(cx, cy, cover / 2.0, pal.surface_container_high);
            ui.p.icon(
                icons::MUSIC_NOTE,
                cx,
                cy,
                cover * 0.4,
                1.0,
                pal.on_surface_variant,
            );
        }
    }

    let mut y = cy + cover / 2.0 + t.spacing.extra_large;
    let text_w = rect.w - t.padding.large * 2.0;
    let x = rect.x + t.padding.large;
    let s = text();
    let (title, artist) = match &track {
        Some(track) => (
            track.title.clone(),
            if track.artist.is_empty() {
                s.unknown_artist.to_string()
            } else {
                track.artist.clone()
            },
        ),
        None => (s.nothing_playing.to_string(), String::new()),
    };
    ui.p.text(
        &title,
        Rect::new(x, y, text_w, t.font.normal * 1.6),
        TextStyle::new(t.font.normal).weight(500.0).center(),
        pal.primary,
    );
    y += t.font.normal * 1.6;
    ui.p.text(
        &artist,
        Rect::new(x, y, text_w, t.font.normal * 1.4),
        TextStyle::new(t.font.smaller).center(),
        pal.secondary,
    );
    y += t.font.normal * 1.4 + t.spacing.medium;

    // Previous, play/pause, next.
    let button = t.icon.large + t.padding.small * 2.0;
    let playing = track.as_ref().is_some_and(|t| t.playing);
    let row_w = button * 3.0 + t.spacing.small * 2.0;
    let mut bx = cx - row_w / 2.0;
    let controls = [
        (
            icons::SKIP_PREVIOUS,
            Control::Previous,
            track.as_ref().is_some_and(|t| t.previous),
        ),
        (
            if playing {
                icons::PAUSE
            } else {
                icons::PLAY_ARROW
            },
            Control::PlayPause,
            track.as_ref().is_some_and(|t| t.toggle),
        ),
        (
            icons::SKIP_NEXT,
            Control::Next,
            track.as_ref().is_some_and(|t| t.next),
        ),
    ];
    for (glyph, control, enabled) in controls {
        let b = Rect::new(bx, y, button, button);
        let is_play = control == Control::PlayPause;
        let (bg, fg) = if is_play {
            (Some(pal.primary), pal.on_primary)
        } else {
            (None, pal.on_surface)
        };
        if enabled {
            ui.icon_button(b, glyph, t.icon.large, 1.0, bg, fg, Action::Media(control));
        } else {
            let (bcx, bcy) = b.center();
            ui.p.icon(glyph, bcx, bcy, t.icon.large, 1.0, pal.outline);
        }
        bx += button + t.spacing.small;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_name_drops_the_edition() {
        assert_eq!(
            short_windows_name("Windows 11 CoreSingleLanguage"),
            "Windows 11"
        );
        assert_eq!(short_windows_name("Windows 11 Pro"), "Windows 11");
        assert_eq!(short_windows_name("Windows Server"), "Windows Server");
    }

    #[test]
    fn gigabytes_stay_short() {
        assert_eq!(gigabytes(8_700_000_000), "8.1 GB");
        assert_eq!(gigabytes(374_500_000_000), "349 GB");
    }

    #[test]
    fn calendar_month_changes_slide_and_finish() {
        let now = Instant::now();
        let dash = DashState {
            month_offset: 1,
            ..DashState::default()
        };

        assert!(dash.animating(now));
        let (progress, direction) = dash.calendar_transition(1.0, now);
        assert_eq!(direction, 1.0);
        assert!(progress < 1.0);

        let later = now + Duration::from_millis(300);
        let (progress, _) = dash.calendar_transition(1.0, later);
        assert_eq!(progress, 1.0);
        assert!(!dash.animating(later));
    }

    #[test]
    fn workspace_drag_requires_motion_and_a_different_destination() {
        let source = windows::core::GUID::from_u128(1);
        let target = windows::core::GUID::from_u128(2);
        let make = || WorkspaceDrag {
            app_id: "editor".into(),
            windows: vec![4, 5],
            source,
            from: (10., 10.),
            moving: false,
        };
        let mut click = make();
        click.update((13., 12.));
        assert_eq!(click.drop_on(target), None);
        let mut drag = make();
        drag.update((22., 10.));
        drag.update((10., 10.));
        assert!(drag.moving);
        assert_eq!(drag.drop_on(source), None);
        let mut drag = make();
        drag.update((30., 10.));
        assert_eq!(
            drag.drop_on(target),
            Some(Action::MoveToDesktop {
                windows: vec![4, 5],
                target
            })
        );
    }

    #[test]
    fn dropping_on_an_icon_or_an_empty_part_of_its_card_moves_the_same_windows() {
        use crate::ui::{Hit, HitKind};
        use norbanner_shell::desktops::{Desktop, Desktops};
        let desktops = Desktops {
            list: (1..=2)
                .map(|id| Desktop {
                    id: windows::core::GUID::from_u128(id),
                    name: None,
                })
                .collect(),
            current: 0,
        };
        let hits = [
            Hit {
                rect: Rect::new(100., 0., 100., 200.),
                kind: HitKind::Click(Action::GoToDesktop(1)),
            },
            Hit {
                rect: Rect::new(120., 10., 30., 30.),
                kind: HitKind::Click(Action::ActivateApp {
                    desktop: 1,
                    windows: vec![8],
                }),
            },
        ];
        let drop_at = |at| {
            let mut drag = WorkspaceDrag {
                app_id: "editor".into(),
                windows: vec![4, 5],
                source: desktops.list[0].id,
                from: (10., 10.),
                moving: false,
            };
            drag.update(at);
            drag.release(at, &hits, &desktops)
        };
        let expected = Some(Action::MoveToDesktop {
            windows: vec![4, 5],
            target: desktops.list[1].id,
        });
        assert_eq!(drop_at((130., 20.)), expected);
        assert_eq!(drop_at((180., 150.)), expected);
        assert_eq!(drop_at((220., 50.)), None);
    }

    #[test]
    fn workspace_page_lists_open_programs_but_not_unlaunched_pins() {
        let desktop_apps = vec![
            vec![
                crate::state::DesktopApp {
                    app_id: "open-pinned".into(),
                    windows: vec![1],
                    pinned: true,
                    ..Default::default()
                },
                crate::state::DesktopApp {
                    app_id: "not-open".into(),
                    windows: Vec::new(),
                    pinned: true,
                    ..Default::default()
                },
            ],
            vec![crate::state::DesktopApp {
                app_id: "open-app".into(),
                windows: vec![2],
                pinned: false,
                ..Default::default()
            }],
        ];
        let mut desktop_apps = desktop_apps;
        desktop_apps.push(vec![]);
        let workspaces = open_workspace_apps(&desktop_apps);
        assert_eq!(
            workspaces
                .iter()
                .map(|(index, apps)| (
                    *index,
                    apps.iter()
                        .map(|app| app.app_id.as_str())
                        .collect::<Vec<_>>()
                ))
                .collect::<Vec<_>>(),
            vec![(0, vec!["open-pinned"]), (1, vec!["open-app"]), (2, vec![])]
        );
    }

    #[test]
    fn every_tab_has_a_label() {
        for (index, page) in Page::ALL.into_iter().enumerate() {
            assert_eq!(page.index(), index);
            let key = page.label();
            assert_ne!(crate::strings::word(key), key);
        }
    }

    #[test]
    fn page_selection_animates_the_page_change() {
        let now = Instant::now();
        let mut dash = DashState::default();

        dash.select(Page::Weather, 1.0, now);

        assert_eq!(dash.page, Page::Weather);
        assert!(dash.animating(now));
        assert!(!dash.animating(now + Duration::from_millis(350)));
    }

    #[test]
    fn workspace_page_can_be_selected() {
        let now = Instant::now();
        let mut dash = DashState::default();

        dash.select(Page::Workspaces, 1.0, now);

        assert_eq!(dash.page, Page::Workspaces);
        assert!(dash.animating(now));
    }

    #[test]
    fn tab_indicator_retargets_from_its_current_position() {
        let now = Instant::now();
        let mut dash = DashState::default();
        dash.select(Page::Notifications, 1.0, now);
        let mid = now + Duration::from_millis(100);
        let position = dash.tab_indicator.map(|tab| tab.value(mid));
        dash.select(Page::Workspaces, 1.0, mid);
        assert_eq!(dash.tab_indicator.map(|tab| tab.value(mid)), position);
        dash.select(Page::Weather, 0.0, mid);
        assert_eq!(dash.tab_indicator.map(|tab| tab.value(mid)), Some(3.0));
    }
}
