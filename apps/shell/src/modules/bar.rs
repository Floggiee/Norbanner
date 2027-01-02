//! The vertical bar on the left edge.
//!
//! Its look is Norbanner's own: two gradient orbs (the logo and power) close
//! the bar at each end; workspaces are numbered orbs, the current one glowing
//! in the wallpaper's colours, each with tiles for the apps on it; a record
//! disc for what is playing, with its progress ring; large gradient clock
//! digits; and a battery drawn as a capsule of liquid. Everything takes its
//! colours from the Material You scheme.
//!
//! With `bar.style` it goes without the frame instead: [`draw_pieces`] lays
//! the same items out in panes of their own over the bare desktop.

use std::time::Instant;

use norbanner_config::{
    ActiveWindowOverflow, Config, DesktopsPlacement, GnomeDockCorners, GnomeDockShape,
    OpenIndicatorStyle, Side, WorkspaceIndicatorScope, Workspaces,
};
use norbanner_core::{
    anim::{Anim, Curve, logo_key},
    geom::Rect,
};
use norbanner_shell::status::Network;
use norbanner_theme::Color;

use crate::{
    actions::Action,
    icons,
    layout::{self, Item, Justify},
    render::paint::TextStyle,
    state::{DesktopApp, image_key},
    ui::Ui,
};

/// Per-screen bar state that outlives a frame.
pub struct BarState {
    /// Where the active app's selector sits, relative to the workspace
    /// island; it slides between tiles.
    selector: Option<Anim>,
    /// Independent weights so skipping a workspace never lights it up.
    pill_tints: Vec<Anim>,
    /// Active desktop index animation for the GNOME-style desktop switcher.
    desktop_pill: Anim,
    desktop_pill_init: bool,
    last_desktop: Option<usize>,
    /// All visible app tiles last frame, including those on other workspaces.
    pub app_tiles: Vec<(Rect, DesktopApp)>,
    /// The tray button last frame, for the background apps bubble.
    pub tray: Option<Rect>,
    /// The audio icon last frame, for the bar-opened volume mixer.
    pub audio: Option<Rect>,
    /// The network icon last frame, for the Wi-Fi panel.
    pub network: Option<Rect>,
    /// The Bluetooth icon last frame, for the Bluetooth panel.
    pub bluetooth: Option<Rect>,
    /// The keyboard language last frame, for its bubble.
    pub keyboard: Option<Rect>,
    /// The battery icon last frame, for the battery panel.
    pub battery: Option<Rect>,
    /// The bell last frame, for the notification drawer.
    pub notifications: Option<Rect>,
    pub status_area: Option<Rect>,
    /// The power button (the user's picture) last frame, for the session
    /// bubble.
    pub power: Option<Rect>,
    /// The logo last frame, which an animated GIF redraws as it moves.
    pub logo: Option<Rect>,
    /// The logo's picture is left out, to be drawn over the rest as it moves
    /// ([`logo_picture`]).
    pub logo_apart: bool,
    /// The app folders' tiles last frame (with each folder's place), and
    /// the + that makes one.
    pub folder_tiles: Vec<(Rect, usize)>,
    pub add_folder: Option<Rect>,
    /// The folder whose bubble is open (or closing), or [`MORE`].
    pub folder_open: Option<usize>,
    /// The apps there was no room for, each with its desktop: the [`MORE`]
    /// bubble shows them.
    pub hidden: Vec<(usize, DesktopApp)>,
}

/// The place, among the app folders', of the button that shows the apps the
/// bar has no room for.
pub const MORE: usize = usize::MAX;

/// The sections shown on this bar, with the desktop each tile activates.
type Apps = [Vec<(usize, DesktopApp)>];

impl Default for BarState {
    fn default() -> Self {
        Self {
            selector: None,
            pill_tints: Vec::new(),
            desktop_pill: Anim::new(0.0),
            desktop_pill_init: false,
            last_desktop: None,
            app_tiles: Vec::new(),
            tray: None,
            audio: None,
            network: None,
            bluetooth: None,
            keyboard: None,
            battery: None,
            notifications: None,
            status_area: None,
            power: None,
            logo: None,
            logo_apart: false,
            folder_tiles: Vec::new(),
            add_folder: None,
            folder_open: None,
            hidden: Vec::new(),
        }
    }
}

impl BarState {
    pub fn animating(&self, now: Instant) -> bool {
        self.selector.is_some_and(|s| s.animating(now))
            || self.desktop_pill.animating(now)
            || self.pill_tints.iter().any(|tint| tint.animating(now))
    }

    fn update_pills(&mut self, count: usize, current: usize, scale: f32, now: Instant) {
        let reset = self.pill_tints.len() != count || scale == 0.;
        self.pill_tints.resize_with(count, || Anim::new(0.));
        for (index, tint) in self.pill_tints.iter_mut().enumerate() {
            let target = if index == current { 1. } else { 0. };
            if reset {
                tint.snap(target);
            } else {
                tint.set(target, Curve::WorkspaceSlide, scale, now);
            }
        }
    }

    fn selector_position(
        &mut self,
        target: Option<f32>,
        settings: &Workspaces,
        desktop_switched: bool,
        scale: f32,
        now: Instant,
    ) -> Option<f32> {
        let Some(at) = target else {
            // Explorer may briefly report no foreground during a switch.
            // Keep the slide origin through that gap, without drawing a
            // stale selection on an empty desktop.
            if (desktop_switched && settings.switch_animation)
                || self.pill_tints.iter().any(|tint| tint.animating(now))
            {
                if let Some(selector) = &mut self.selector {
                    selector.snap(selector.value(now));
                }
            } else {
                self.selector = None;
            }
            return None;
        };
        let selector = self.selector.get_or_insert_with(|| Anim::new(at));
        if scale == 0. || (desktop_switched && !settings.switch_animation) {
            selector.snap(at);
        } else {
            let curve = if settings.pills() || desktop_switched {
                Curve::WorkspaceSlide
            } else {
                Curve::ExpressiveFastSpatial
            };
            selector.set(at, curve, scale, now);
        }
        Some(selector.value(now))
    }

    fn desktop_position(&mut self, current: usize, scale: f32, now: Instant) -> f32 {
        let target = current as f32;
        if !self.desktop_pill_init || scale == 0.0 {
            self.desktop_pill.snap(target);
            self.desktop_pill_init = true;
        } else {
            // Emphasized concentrates most of the travel in a few frames
            // at reduced animation scales. Ease out from the first frame.
            self.desktop_pill
                .set(target, Curve::ExpressiveSlowEffects, scale, now);
        }
        self.desktop_pill.value(now)
    }

    pub fn clear_for_draw(&mut self) {
        self.app_tiles.clear();
        self.folder_tiles.clear();
        self.hidden.clear();
        self.add_folder = None;
        self.tray = None;
        self.audio = None;
        self.network = None;
        self.bluetooth = None;
        self.keyboard = None;
        self.battery = None;
        self.notifications = None;
        self.status_area = None;
        self.power = None;
        self.logo = None;
    }

    /// Forgets where its items were last drawn: for a screen whose bar is
    /// hidden, so none of its hover spots or drop targets linger.
    pub fn clear(&mut self) {
        self.app_tiles.clear();
        self.tray = None;
        self.audio = None;
        self.network = None;
        self.bluetooth = None;
        self.keyboard = None;
        self.battery = None;
        self.notifications = None;
        self.status_area = None;
        self.power = None;
        self.folder_tiles.clear();
        self.add_folder = None;
        self.folder_open = None;
        self.logo = None;
        self.hidden.clear();
    }
}

/// Height of the slimmer top bar in `gnome` style.
pub fn gnome_top_bar_height(config: &Config, screen_scale: f32) -> f32 {
    let t = crate::tokens::Tokens::for_gnome_top_bar(config, screen_scale);
    t.bar_inner + t.padding.extra_small * 2.0
}

/// Height of the bottom dock area in `gnome` style, including any gap
/// between an `Island` dock and the bottom screen edge.
pub fn gnome_dock_height(config: &Config, screen_scale: f32) -> f32 {
    let t = crate::tokens::Tokens::for_bar(config, screen_scale);
    match config.bar.gnome_dock_shape {
        GnomeDockShape::Island => {
            t.bar_inner + (config.bar.gnome_dock_margin * t.density).max(0.0)
        }
        GnomeDockShape::Notch => t.bar_inner + t.padding.small,
    }
}

fn gnome_dock_radius(t: &crate::tokens::Tokens, config: &Config, dock_height: f32) -> f32 {
    match config.bar.gnome_dock_corners {
        GnomeDockCorners::Pill => dock_height / 2.0,
        GnomeDockCorners::Rounded => match config.bar.gnome_dock_shape {
            GnomeDockShape::Notch => t.rounding.large_increased,
            GnomeDockShape::Island => t.rounding.large,
        },
    }
}

fn gnome_top_zones(entries: &[Entry], placement: DesktopsPlacement) -> (Vec<Entry>, bool, Vec<Entry>) {
    let mut left = Vec::new();
    let mut has_clock = false;
    let mut right = Vec::new();
    for &e in entries {
        match e {
            Entry::Spacer | Entry::Workspaces => {}
            Entry::Desktops if placement == DesktopsPlacement::TopBar => left.push(e),
            Entry::Desktops => {}
            Entry::Logo | Entry::ActiveWindow => left.push(e),
            Entry::Clock => has_clock = true,
            _ => right.push(e),
        }
    }
    (left, has_clock, right)
}

fn gnome_dock_entries(entries: &[Entry], placement: DesktopsPlacement) -> Vec<Entry> {
    entries
        .iter()
        .copied()
        .filter(|e| {
            matches!(e, Entry::Workspaces)
                || (*e == Entry::Desktops && placement == DesktopsPlacement::Dock)
        })
        .collect()
}

fn gnome_dock_geometry(
    screen_w: f32,
    screen_h: f32,
    dock_area_h: f32,
    inner: f32,
    content_len: f32,
    pad: f32,
    radius: f32,
    shape: GnomeDockShape,
    bottom_margin: f32,
    reveal: f32,
) -> (Rect, Rect, f32) {
    let dock_w = (content_len + pad * 2.0).min(screen_w);
    let x = (screen_w - dock_w) / 2.0;
    let slide = (1.0 - reveal.clamp(0.0, 1.0)) * dock_area_h;
    match shape {
        GnomeDockShape::Island => {
            let y = screen_h - bottom_margin.max(0.0) - inner + slide;
            let rect = Rect::new(x, y, dock_w, inner);
            (rect, rect, y)
        }
        GnomeDockShape::Notch => {
            let extra = (dock_area_h - inner).max(0.0);
            let y = screen_h - inner - extra + slide;
            let pane_rect = Rect::new(x, y, dock_w, inner + extra + radius);
            let visible_rect = Rect::new(x, y, dock_w, (screen_h - y).max(0.0));
            (pane_rect, visible_rect, y + extra / 2.0)
        }
    }
}

fn gnome_clock_text(ui: &Ui) -> String {
    let clock = ui.state.clock;
    let twelve = ui.config.services.use_twelve_hour_clock;
    let mut time = format!("{}:{:02}", clock.hour_text(twelve), clock.minute);
    if ui.config.bar.clock.show_seconds {
        time.push_str(&format!(":{:02}", clock.second));
    }
    if twelve {
        time.push_str(if clock.hour >= 12 { " PM" } else { " AM" });
    }
    if ui.config.bar.clock.show_date {
        let date = crate::state::format_date(clock.year, clock.month, clock.day, "ddd d MMM")
            .replace('.', "");
        format!("{date}  {time}")
    } else {
        time
    }
}

fn gnome_clock_length(ui: &mut Ui, text: &str) -> f32 {
    let widest: String = text
        .chars()
        .map(|c| if c.is_ascii_digit() { '0' } else { c })
        .collect();
    let style = TextStyle::new(ui.t.font.normal).weight(600.0).center();
    ui.p.measure(&widest, style).0 + ui.t.padding.medium * 2.0
}

fn gnome_clock(ui: &mut Ui, rect: Rect, text: &str) {
    let pal = *ui.pal;
    ui.button(
        rect,
        rect.h / 2.0,
        pal.on_surface,
        Action::ToggleDashboard,
    );
    let style = TextStyle::new(ui.t.font.normal).weight(600.0).center();
    ui.p.text(text, rect, style, pal.on_surface);
}

/// Draws the GNOME-inspired dual bar: a slimmer full-width top bar (left
/// logo/switcher/active title, centered date+time opening Dashboard, right
/// status/info/power) and a centered, content-sized bottom dock (notch or
/// floating island, rounded or pill corners, with full workspace arrangements).
#[allow(clippy::too_many_arguments)]
pub fn draw_gnome(
    ui: &mut Ui,
    top_tokens: &crate::tokens::Tokens,
    dock_tokens: &crate::tokens::Tokens,
    top_bar: Option<Rect>,
    screen_size: (f32, f32),
    dock_area_h: f32,
    dock_reveal: f32,
    state: &mut BarState,
    monitor: isize,
) -> Option<Rect> {
    state.clear_for_draw();
    let entries = visible_entries(ui.config);
    let placement = ui.config.bar.gnome_desktops_placement;

    // 1. Top bar
    if let Some(bar_rect) = top_bar {
        let mut top_ui = Ui {
            p: &mut *ui.p,
            pal: ui.pal,
            t: top_tokens,
            config: ui.config,
            state: ui.state,
            hits: &mut *ui.hits,
            pointer: ui.pointer,
            pressed: ui.pressed,
            now: ui.now,
            layer: ui.layer,
        };
        let t = *top_ui.t;
        let inner = t.bar_inner.min(bar_rect.h);
        let cross = bar_rect.y + (bar_rect.h - inner) / 2.0;
        let pad_x = t.padding.small.max(6.0);
        let gap = t.spacing.small;

        // The SDF surface draws the top bar's fill and border highlight so
        // top-bar popups melt seamlessly into it.
        top_ui.block(bar_rect);
        let (first_half, second_half) = halves(bar_rect, Along::Horizontal);
        let scroll = &top_ui.config.bar.scroll_actions;
        if scroll.volume {
            top_ui.scroll(first_half, Action::VolumeStep(0));
        }
        if scroll.brightness {
            top_ui.scroll(second_half, Action::BrightnessStep(monitor, 0));
        }

        let (left_entries, has_clock, right_entries) = gnome_top_zones(&entries, placement);
        let mut top_entries = Vec::with_capacity(left_entries.len() + right_entries.len());
        top_entries.extend_from_slice(&left_entries);
        top_entries.extend_from_slice(&right_entries);
        let sizes = Sizes::of(&mut top_ui, &top_entries, Along::Horizontal, monitor);
        let fit = Fit {
            max_tiles: top_ui.config.bar.workspaces.max_window_icons as usize,
            no_weekday: false,
        };

        let start = bar_rect.x + pad_x;
        let available = (bar_rect.w - pad_x * 2.0).max(0.0);
        let clock_label = has_clock.then(|| gnome_clock_text(&top_ui));
        let clock_w = clock_label
            .as_deref()
            .map_or(0.0, |text| gnome_clock_length(&mut top_ui, text));

        // Measure fixed items on left and right first so activeWindow only
        // takes the remaining room before the centered clock.
        let right_items: Vec<(Entry, f32)> = right_entries
            .into_iter()
            .filter_map(|e| Some((e, sizes.length(&top_ui, e, fit, Along::Horizontal)?)))
            .filter(|(_, len)| *len > 0.0)
            .collect();
        let right_len: f32 = right_items.iter().map(|(_, len)| len).sum::<f32>()
            + gap * right_items.len().saturating_sub(1) as f32;

        let left_fixed_len: f32 = left_entries
            .iter()
            .filter(|e| **e != Entry::ActiveWindow)
            .filter_map(|e| sizes.length(&top_ui, *e, fit, Along::Horizontal))
            .filter(|&len| len > 0.0)
            .map(|len| len + gap)
            .sum();

        let clock_centered_x = bar_rect.x + (bar_rect.w - clock_w) / 2.0;
        let max_clock_x = (start + available
            - right_len
            - if right_len > 0.0 { gap } else { 0.0 }
            - clock_w)
            .max(start);
        let clock_x = if has_clock {
            clock_centered_x
                .min(max_clock_x)
                .max(start + left_fixed_len)
        } else {
            start + available - right_len
        };

        let left_budget = if has_clock {
            (clock_x - gap - start - left_fixed_len).max(0.0)
        } else {
            (start + available - right_len - gap - start - left_fixed_len).max(0.0)
        };

        let mut x = start;
        for entry in left_entries {
            if entry == Entry::ActiveWindow {
                let style = TextStyle::new(t.font.normal).weight(600.0);
                let natural = top_ui.p.measure(&active_label(&top_ui), style).0 + 6.0;
                let len = natural.min(left_budget);
                if len >= 20.0 {
                    active_window(&mut top_ui, Rect::new(x, cross, len, inner), Along::Horizontal);
                    x += len + gap;
                }
            } else if let Some(len) = sizes.length(&top_ui, entry, fit, Along::Horizontal)
                && len > 0.0
            {
                let rect = Rect::new(x, cross, len, inner);
                item(
                    &mut top_ui,
                    entry,
                    rect,
                    state,
                    &sizes,
                    fit,
                    Along::Horizontal,
                    monitor,
                );
                x += len + gap;
            }
        }

        if let Some(text) = clock_label.as_deref() {
            gnome_clock(&mut top_ui, Rect::new(clock_x, cross, clock_w, inner), text);
        }

        let mut rx = start + available - right_len;
        for (entry, len) in right_items {
            let rect = Rect::new(rx, cross, len, inner);
            item(
                &mut top_ui,
                entry,
                rect,
                state,
                &sizes,
                fit,
                Along::Horizontal,
                monitor,
            );
            rx += len + gap;
        }
    }

    // 2. Bottom dock (content-sized, centered)
    if dock_reveal <= 0.01 || dock_area_h <= 1.0 {
        return None;
    }
    let dock_entries = gnome_dock_entries(&entries, placement);
    if dock_entries.is_empty() {
        return None;
    }
    let mut dock_ui = Ui {
        p: &mut *ui.p,
        pal: ui.pal,
        t: dock_tokens,
        config: ui.config,
        state: ui.state,
        hits: &mut *ui.hits,
        pointer: ui.pointer,
        pressed: ui.pressed,
        now: ui.now,
        layer: ui.layer,
    };
    let (screen_w, screen_h) = screen_size;
    let t = *dock_ui.t;
    let inner = t.bar_inner;
    let gap = t.spacing.small;
    let pad = t.padding.extra_small;
    let sizes = Sizes::of(&mut dock_ui, &dock_entries, Along::Horizontal, monitor);
    let available = (screen_w - t.padding.large * 2.0 - pad * 2.0).max(0.0);
    let measure = |fit: Fit| {
        let items: Vec<(Entry, f32)> = dock_entries
            .iter()
            .filter_map(|&e| Some((e, sizes.length(&dock_ui, e, fit, Along::Horizontal)?)))
            .filter(|(_, len)| *len > 0.0)
            .collect();
        let content_len = items.iter().map(|(_, len)| len).sum::<f32>()
            + gap * items.len().saturating_sub(1) as f32;
        (items, content_len)
    };
    let levels = Fit::levels(dock_ui.config.bar.workspaces.max_window_icons as usize);
    let (fit, (items, content_len)) = levels
        .iter()
        .map(|&f| (f, measure(f)))
        .find(|(_, (_, len))| *len <= available)
        .unwrap_or_else(|| {
            let f = levels[levels.len() - 1];
            (f, measure(f))
        });
    if items.is_empty() {
        return None;
    }
    let radius = gnome_dock_radius(&t, dock_ui.config, inner);
    let bottom_margin = (dock_ui.config.bar.gnome_dock_margin * t.density).max(0.0);
    let (pane_rect, visible_rect, content_y) = gnome_dock_geometry(
        screen_w,
        screen_h,
        dock_area_h,
        inner,
        content_len,
        pad,
        radius,
        dock_ui.config.bar.gnome_dock_shape,
        bottom_margin,
        dock_reveal,
    );
    gnome_pane(&mut dock_ui, pane_rect, radius);
    dock_ui.block(visible_rect);
    let mut x = pane_rect.x + pad;
    for (entry, len) in items {
        let rect = Rect::new(x, content_y, len, inner);
        item(
            &mut dock_ui,
            entry,
            rect,
            state,
            &sizes,
            fit,
            Along::Horizontal,
            monitor,
        );
        x += len + gap;
    }
    Some(visible_rect)
}

/// The bar's full width for these tokens and border.
pub fn width(ui_inner: f32, border: f32, padding_small: f32) -> f32 {
    ui_inner + padding_small.max(border) * 2.0
}

/// The bar's full width on a screen Windows scales by `screen_scale`, at
/// the user's size for it.
pub fn width_for(config: &Config, screen_scale: f32) -> f32 {
    let t = crate::tokens::Tokens::for_bar(config, screen_scale);
    width(t.bar_inner, config.frame_depth(), t.padding.small)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Entry {
    Logo,
    Workspaces,
    Desktops,
    Spacer,
    ActiveWindow,
    Tray,
    Weather,
    ClaudeQuota,
    Clock,
    StatusIcons,
    Power,
    Music,
}

fn visible_entries(config: &Config) -> Vec<Entry> {
    config
        .bar
        .entries
        .iter()
        .filter(|e| e.enabled)
        .filter_map(|e| entry(&e.id))
        .collect()
}

fn entry(id: &str) -> Option<Entry> {
    Some(match id {
        "logo" => Entry::Logo,
        "workspaces" => Entry::Workspaces,
        "desktops" => Entry::Desktops,
        "spacer" => Entry::Spacer,
        "activeWindow" => Entry::ActiveWindow,
        "tray" => Entry::Tray,
        "weather" => Entry::Weather,
        "claudeQuota" => Entry::ClaudeQuota,
        "clock" => Entry::Clock,
        "statusIcons" => Entry::StatusIcons,
        "power" => Entry::Power,
        "music" => Entry::Music,
        _ => return None,
    })
}

/// What the bar leaves out when the screen is too short for everything.
/// The open apps go last: first the weekday, then fewer
/// app tiles. Weather stays visible because it is a configured bar item.
#[derive(Clone, Copy, Debug)]
struct Fit {
    max_tiles: usize,
    no_weekday: bool,
}

impl Fit {
    /// From roomiest to tightest.
    fn levels(max_tiles: usize) -> Vec<Self> {
        let full = Self {
            max_tiles,
            no_weekday: false,
        };
        let mut levels = vec![
            full,
            Self {
                no_weekday: true,
                ..full
            },
        ];
        let tightest = levels[levels.len() - 1];
        for tiles in (0..max_tiles).rev() {
            levels.push(Self {
                max_tiles: tiles,
                ..tightest
            });
        }
        levels
    }
}

/// The two accent colours every gradient runs between.
/// The bar's two accents, for its gradients: the main colour and the
/// tertiary, each as it is whenever it stands out on the bar. A tertiary that
/// does not (a dark grey on a black bar) gives way to a lighter main colour,
/// so a gradient never fades into the bar.
fn accents(ui: &Ui) -> (Color, Color) {
    let ground = ui.pal.surface;
    let a = ui.pal.primary.legible_large_on(ground);
    let b = if ui.pal.tertiary.stands_out_on(ground) {
        ui.pal.tertiary
    } else {
        a.towards_ink_of(ground, 0.4)
    };
    (a, b)
}

/// The bar's long axis: vertical on the left and right edges, horizontal on
/// the top and bottom ones.
use layout::Axis as Along;

/// How long each item is, but for what depends on the [`Fit`].
struct Sizes<'a> {
    weather: f32,
    quota: Vec<(&'a str, String, f32)>,
    quota_widths: Vec<f32>,
    clock: f32,
    keyboard: f32,
    music: f32,
    apps: Vec<Vec<(usize, DesktopApp)>>,
}

impl<'a> Sizes<'a> {
    fn of(ui: &mut Ui<'a, '_>, entries: &[Entry], along: Along, monitor: isize) -> Self {
        let t = *ui.t;
        let vertical = matches!(along, Along::Vertical);
        let has = |entry| entries.contains(&entry);
        let weather = if has(Entry::Weather) {
            super::weather::chip_length(ui, vertical)
        } else {
            0.0
        };
        let system = ui.state;
        let quota = match &system.claude_quota {
            Some(quota) if has(Entry::ClaudeQuota) => quota.bar_rows(
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |since| since.as_secs() as i64),
            ),
            _ => Vec::new(),
        };
        let quota_widths = quota
            .iter()
            .map(|(name, percent, _)| {
                if vertical {
                    0.0
                } else {
                    ui.p.measure(&quota_label(name, percent), quota_style(&t)).0
                }
            })
            .collect();
        let clock = if vertical || !has(Entry::Clock) {
            0.0
        } else if ui.config.bar.frameless() && !ui.config.bar.gnome() {
            two_line_clock_length(ui)
        } else {
            clock_length(ui)
        };
        Self {
            weather,
            quota,
            quota_widths,
            clock,
            keyboard: if vertical || !has(Entry::StatusIcons) {
                0.0
            } else {
                keyboard_width(ui)
            },
            music: if has(Entry::Music) {
                music_length(ui, vertical)
            } else {
                0.0
            },
            apps: if has(Entry::Workspaces) {
                taskbar_sections_from(
                    &ui.state.bar_apps(ui.config, monitor),
                    &ui.state.bar_pins(ui.config, monitor),
                    ui.state.desktops.current,
                    ui.config.bar.workspaces.app_display,
                    ui.config.bar.workspaces.show_windows,
                )
            } else {
                Vec::new()
            },
        }
    }

    /// The length of `entry`; `None` for those that take what is left.
    fn length(&self, ui: &Ui, entry: Entry, fit: Fit, along: Along) -> Option<f32> {
        let inner = ui.t.bar_inner;
        let vertical = matches!(along, Along::Vertical);
        Some(match entry {
            Entry::Spacer | Entry::ActiveWindow => return None,
            Entry::Music => self.music,
            Entry::Logo | Entry::Power => inner,
            Entry::Desktops => desktops_height(ui, along),
            Entry::Workspaces => workspaces_height(ui, &self.apps, fit),
            Entry::Tray => inner * 0.6,
            Entry::Weather => self.weather,
            Entry::ClaudeQuota => quota_length(ui.t, vertical, &self.quota_widths),
            Entry::Clock if vertical => clock_height(ui, fit),
            Entry::Clock => self.clock,
            Entry::StatusIcons => status_height(ui, along, self.keyboard),
        })
    }
}

/// Draws one item in its place.
#[allow(clippy::too_many_arguments)]
fn item(
    ui: &mut Ui,
    entry: Entry,
    rect: Rect,
    state: &mut BarState,
    sizes: &Sizes,
    fit: Fit,
    along: Along,
    monitor: isize,
) {
    match entry {
        Entry::Logo => {
            state.logo = Some(rect);
            ui.click(rect, Action::ToggleLauncher);
            if !state.logo_apart {
                logo_picture(ui, rect);
            }
        }
        Entry::Desktops => desktops(ui, rect, state, along),
        Entry::Workspaces => workspaces(ui, rect, state, &sizes.apps, fit, along, monitor),
        Entry::Spacer => {}
        Entry::ActiveWindow => active_window(ui, rect, along),
        Entry::Tray => {
            state.tray = Some(rect);
            tray(ui, rect);
        }
        Entry::Weather => super::weather::chip(ui, rect, matches!(along, Along::Vertical)),
        Entry::ClaudeQuota => claude_quota(ui, rect, &sizes.quota, &sizes.quota_widths, along),
        Entry::Clock if along == Along::Horizontal && ui.config.bar.frameless() => {
            two_line_clock(ui, rect);
        }
        Entry::Clock => clock(ui, rect, fit, along),
        Entry::StatusIcons => status_icons(ui, rect, state, along, sizes.keyboard),
        Entry::Power => {
            state.power = Some(rect);
            power_button(ui, rect);
        }
        Entry::Music => music(ui, rect, along),
    }
}

/// The two halves of the bar: scrolling over the first one changes the
/// volume, over the second the brightness.
fn halves(bar: Rect, along: Along) -> (Rect, Rect) {
    match along {
        Along::Vertical => (
            Rect::new(bar.x, bar.y, bar.w, bar.h / 2.0),
            Rect::new(bar.x, bar.y + bar.h / 2.0, bar.w, bar.h / 2.0),
        ),
        Along::Horizontal => (
            Rect::new(bar.x, bar.y, bar.w / 2.0, bar.h),
            Rect::new(bar.x + bar.w / 2.0, bar.y, bar.w / 2.0, bar.h),
        ),
    }
}

pub fn draw(ui: &mut Ui, bar: Rect, state: &mut BarState, monitor: isize) {
    state.clear_for_draw();
    if let Some(style) = Pieces::of(ui.config) {
        draw_pieces(ui, bar, state, monitor, style);
        return;
    }
    let t = *ui.t;
    let inner = t.bar_inner;
    let along = Along::of(bar);
    let (cross_start, cross_len) = along.cross(bar);
    let cross = cross_start + (cross_len - inner) / 2.0;
    let entries = visible_entries(ui.config);

    // Heights of fixed entries. The active window takes what its name
    // needs (up to what is left); spacers share the rest. Entries with
    // nothing to show take no room at all.
    let active_natural = {
        let style = TextStyle::new(t.font.normal).weight(600.0);
        let (w, _) = ui.p.measure(&active_label(ui), style);
        // A little slack: text laid out at exactly its width gets ellipsised.
        w + 6.0
    };
    let has_active = entries.iter().any(|e| matches!(e, Entry::ActiveWindow));
    let spacing = t.spacing.medium;
    let centered = ui.config.bar.centered;
    let v_padding = t.padding.large;
    let sizes = Sizes::of(ui, &entries, along, monitor);
    let heights_for = |fit: Fit| -> Vec<Option<f32>> {
        entries
            .iter()
            .map(|e| match e {
                // Gathered in the middle: no room between the items.
                Entry::Spacer if centered => Some(0.0),
                e => sizes.length(ui, *e, fit, along),
            })
            .collect()
    };
    // The app's name at an end of the bar with a spacer beside it (the
    // icons and the name swapped): the name takes that spacer's room and
    // sits in the middle of the gap, not against the edge.
    let last = entries.len().saturating_sub(1);
    let absorbed = if centered || entries.len() < 2 {
        None
    } else if matches!(entries[0], Entry::ActiveWindow) && matches!(entries[1], Entry::Spacer) {
        Some(1)
    } else if matches!(entries[last], Entry::ActiveWindow)
        && matches!(entries[last - 1], Entry::Spacer)
    {
        Some(last - 1)
    } else {
        None
    };
    // Each entry as a flex item: a fixed length, or a share of the rest.
    let items_for = |heights: &[Option<f32>], active_h: f32| -> Vec<Item> {
        entries
            .iter()
            .zip(heights)
            .enumerate()
            .map(|(n, (entry, height))| match (entry, height) {
                _ if absorbed == Some(n) => Item::fixed(0.0),
                (_, Some(h)) => Item::fixed(*h),
                (Entry::ActiveWindow, None) if absorbed.is_some() => Item::grow(1.0),
                (Entry::ActiveWindow, None) => Item::fixed(active_h),
                _ => Item::grow(1.0),
            })
            .collect()
    };
    let fixed_for = |heights: &[Option<f32>]| layout::needed(&items_for(heights, 0.0), spacing);
    // Only the legacy mode reserves title space before fitting the apps.
    let overflow = ui.config.bar.active_window_overflow;
    let wanted_name = if has_active && overflow == ActiveWindowOverflow::Reserve {
        active_natural.min(t.bar_inner * 4.0) + spacing
    } else {
        0.0
    };
    // The roomiest layout that fits.
    let available = along.span(bar).1 - v_padding * 2.0;
    let levels = Fit::levels(ui.config.bar.workspaces.max_window_icons as usize);
    let (fit, heights) = levels
        .iter()
        .map(|&fit| (fit, heights_for(fit)))
        .find(|(_, heights)| fixed_for(heights) + wanted_name <= available)
        .unwrap_or_else(|| {
            let fit = levels[levels.len() - 1];
            (fit, heights_for(fit))
        });
    let fixed = fixed_for(&heights);
    let left = (available - fixed).max(0.0);
    // A fixed label adds a gap. A label replacing a spacer already
    // participates in the layout and shares free space with other spacers.
    let room = if absorbed.is_some() {
        let shares = items_for(&heights, 0.)
            .iter()
            .map(|item| item.grow)
            .sum::<f32>();
        left / shares.max(1.)
    } else if fixed > 0. {
        (left - spacing).max(0.)
    } else {
        left
    };
    let active_h = title_length(overflow, active_natural, room);
    let items = items_for(&heights, active_h);
    let slots = layout::flex(
        &items,
        along.span(bar).0 + v_padding,
        available,
        spacing,
        if centered {
            Justify::Center
        } else {
            Justify::Start
        },
    );

    // Scrolling: workspaces over the workspace island, volume over the
    // first half, brightness over the second.
    let (first_half, second_half) = halves(bar, along);
    if ui.config.bar.scroll_actions.volume {
        ui.scroll(first_half, Action::VolumeStep(0));
    }
    if ui.config.bar.scroll_actions.brightness {
        ui.scroll(second_half, Action::BrightnessStep(monitor, 0));
    }

    // The items sit in the frame itself, whole or gathered in the middle:
    // the bar is one with it, with no pane, edge or island of its own.
    for (entry, slot) in entries.iter().zip(&slots) {
        let Some(slot) = *slot else { continue };
        let rect = along.rect(slot, (cross, inner));
        item(ui, *entry, rect, state, &sizes, fit, along, monitor);
    }
}

/// The looks without a frame (`bar.style`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Pieces {
    /// Every app, and every item at the start, on a square of its own; the
    /// rest together at the end.
    Islands,
    /// See-through panes with a thin line of light around.
    Glass,
    /// One pane along the whole edge, away from it.
    Float,
    /// The apps on a dock that stands on the edge; the rest beside it.
    Dock,
    /// Full-width slim top bar plus a centered content-sized bottom dock.
    Gnome,
}

/// What an item goes with in the looks without a frame.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Zone {
    /// The logo and the apps: at the bar's start, or in its middle when the
    /// user has it centred.
    Apps,
    /// What tells something (the weather, the music): at the start with the
    /// apps centred, else after them.
    Info,
    /// The rest, at the bar's end.
    End,
}

impl Pieces {
    fn of(config: &Config) -> Option<Self> {
        Some(match config.bar.style.as_str() {
            "islands" => Self::Islands,
            "glass" => Self::Glass,
            "float" => Self::Float,
            "dock" => Self::Dock,
            "gnome" => Self::Gnome,
            _ => return None,
        })
    }

    /// The items keep the user's order inside their zone. The name of the
    /// app in front and the spacers have no place in the single-strip looks;
    /// `Gnome` places `activeWindow` in the top bar's left zone instead.
    fn zone(self, entry: Entry) -> Option<Zone> {
        Some(match (entry, self) {
            (Entry::Spacer, _) => return None,
            (Entry::ActiveWindow, Self::Gnome) => Zone::Apps,
            (Entry::ActiveWindow, _) => return None,
            (Entry::Logo | Entry::Workspaces, _) => Zone::Apps,
            (Entry::Weather | Entry::Music | Entry::ClaudeQuota, Self::Float) => Zone::End,
            (Entry::Weather | Entry::Music | Entry::ClaudeQuota, _) => Zone::Info,
            _ => Zone::End,
        })
    }

    /// Whether the items of `zone` are each on a pane of their own.
    fn apart(self, zone: Zone) -> bool {
        match zone {
            Zone::Info => self != Self::Float,
            Zone::Apps => self == Self::Islands,
            Zone::End => false,
        }
    }
}

/// How the apps are set out: the side of each one's cell, the gap between
/// them and the room at both ends.
#[derive(Clone, Copy)]
struct Cells {
    side: f32,
    gap: f32,
    pad: f32,
}

fn cells(ui: &Ui) -> Cells {
    let t = ui.t;
    match Pieces::of(ui.config) {
        None => Cells {
            side: t.bar_tile,
            gap: 2.0,
            pad: t.padding.small,
        },
        Some(Pieces::Islands) => Cells {
            side: t.bar_inner,
            gap: t.spacing.small * 0.75,
            pad: 0.0,
        },
        Some(_) => Cells {
            side: t.bar_tile,
            gap: t.spacing.small * 0.75,
            pad: t.padding.extra_small,
        },
    }
}

/// Where the three zones, `lengths` long, start in `length` from `start`:
/// the second one right after the first or, `centred`, in the very middle,
/// moved only as far as the others need.
fn zone_starts(start: f32, length: f32, lengths: [f32; 3], gap: f32, centred: bool) -> [f32; 3] {
    let [first, middle, last] = lengths;
    let last_at = start + length - last;
    let after = |len: f32| if len > 0.0 { len + gap } else { 0.0 };
    let low = start + after(first);
    if !centred {
        return [start, low, last_at];
    }
    let high = start + length - after(last) - middle;
    let middle_at = (start + (length - middle) / 2.0).min(high).max(low);
    [start, middle_at, last_at]
}

/// One of the panes the items stand on.
fn pane(ui: &mut Ui, r: Rect, radius: f32, style: Pieces) {
    let pal = *ui.pal;
    let radius = radius.min(r.w.min(r.h) / 2.0);
    if style == Pieces::Glass {
        if !ui.p.lens(r, radius) {
            // Dark words need more behind them than light ones.
            let s = pal.surface;
            let dark = 0.2126 * s.r + 0.7152 * s.g + 0.0722 * s.b < 0.5;
            ui.p.rect(r, radius, s.with_alpha(if dark { 0.42 } else { 0.62 }));
        }
        ui.p.grain(
            r,
            radius,
            ui.config.appearance.film_grain,
            ui.config.appearance.film_grain_size,
        );
        ui.p.outline(r.inset(0.5), radius, 1.0, pal.on_surface.with_alpha(0.26));
    } else {
        ui.p.rect(r, radius, pal.surface.with_alpha(0.92));
        ui.p.grain(
            r,
            radius,
            ui.config.appearance.film_grain,
            ui.config.appearance.film_grain_size,
        );
        ui.p.outline(r.inset(0.5), radius, 1.0, pal.outline_variant.fade(0.5));
    }
}

/// Bottom dock pane for `bar.style = "gnome"`, matching the framed bar's
/// background color with an optional border highlight.
fn gnome_pane(ui: &mut Ui, r: Rect, radius: f32) {
    let pal = *ui.pal;
    let transparency = &ui.config.appearance.transparency;
    let alpha = if transparency.enabled {
        transparency.base
    } else {
        1.0
    };
    let bg = pal.surface.with_alpha(alpha);
    let radius = radius.min(r.w.min(r.h) / 2.0);
    if ui.config.theme.liquid_glass {
        if !ui.p.lens(r, radius) {
            ui.p.rect(r, radius, bg);
        }
    } else {
        ui.p.rect(r, radius, bg);
    }
    ui.p.grain(
            r,
            radius,
            ui.config.appearance.film_grain,
            ui.config.appearance.film_grain_size,
        );
    if ui.config.bar.gnome_bar_highlight {
        let stroke = 1.5;
        let line = if ui.config.theme.liquid_glass {
            pal.on_surface.with_alpha(0.26)
        } else {
            pal.outline_variant
        };
        ui.p.outline(r.inset(stroke / 2.0), radius, stroke, line);
    }
}

/// The bar without a frame: its items on panes over the bare desktop, on any
/// edge of the screen. Only the panes take the mouse; between them it is the
/// desktop's.
fn draw_pieces(ui: &mut Ui, bar: Rect, state: &mut BarState, monitor: isize, style: Pieces) {
    let t = *ui.t;
    let inner = t.bar_inner;
    let along = Along::of(bar);
    let (cross_start, cross_len) = along.cross(bar);
    let margin = (cross_len - inner) / 2.0;
    let cross = cross_start + margin;
    // The panes are the items' background: no other inside them.
    ui.layer = ui.layer.with_alpha(0.0);
    let entries = visible_entries(ui.config);
    let sizes = Sizes::of(ui, &entries, along, monitor);
    let gap = t.spacing.small;
    let cells = cells(ui);
    let pad = t.padding.extra_small;
    let centred = ui.config.bar.centered;
    let zones = if centred {
        [Zone::Info, Zone::Apps, Zone::End]
    } else {
        [Zone::Apps, Zone::Info, Zone::End]
    };
    let spacing = |zone| {
        if style == Pieces::Islands && zone == Zone::Apps {
            cells.gap
        } else {
            gap
        }
    };
    // Each zone's items with their lengths, and the length of it all.
    let measured = |fit: Fit| {
        zones.map(|zone| {
            let items: Vec<(Entry, f32)> = entries
                .iter()
                .filter(|e| style.zone(**e) == Some(zone))
                .filter_map(|e| Some((*e, sizes.length(ui, *e, fit, along)?)))
                .filter(|(_, len)| *len > 0.0)
                .collect();
            let ends = if style.apart(zone) || items.is_empty() {
                0.0
            } else {
                pad * 2.0
            };
            let between = spacing(zone) * items.len().saturating_sub(1) as f32;
            let length = items.iter().map(|(_, len)| len).sum::<f32>() + between + ends;
            (items, length)
        })
    };
    let (start, length) = along.span(bar);
    let (start, available) = (start + margin, length - margin * 2.0);
    let needs = |zones: &[(Vec<(Entry, f32)>, f32); 3]| {
        let shown = zones.iter().filter(|(_, len)| *len > 0.0).count();
        zones.iter().map(|(_, len)| len).sum::<f32>() + gap * shown.saturating_sub(1) as f32
    };
    let levels = Fit::levels(ui.config.bar.workspaces.max_window_icons as usize);
    let (fit, groups) = levels
        .iter()
        .map(|&fit| (fit, measured(fit)))
        .find(|(_, zones)| needs(zones) <= available)
        .unwrap_or_else(|| {
            let fit = levels[levels.len() - 1];
            (fit, measured(fit))
        });
    let lengths = [groups[0].1, groups[1].1, groups[2].1];
    let starts = zone_starts(start, available, lengths, gap, centred);

    let (first_half, second_half) = halves(bar, along);
    let on_pane = |ui: &mut Ui, r: Rect, radius: f32| {
        pane(ui, r, radius, style);
        let scroll = &ui.config.bar.scroll_actions;
        let (volume, brightness) = (scroll.volume, scroll.brightness);
        if let Some(r) = shared(r, first_half).filter(|_| volume) {
            ui.scroll(r, Action::VolumeStep(0));
        }
        if let Some(r) = shared(r, second_half).filter(|_| brightness) {
            ui.scroll(r, Action::BrightnessStep(monitor, 0));
        }
    };
    let radius = t.rounding.large;
    if style == Pieces::Float {
        on_pane(ui, along.rect((start, available), (cross, inner)), radius);
    }
    for ((zone, (items, length)), at) in zones.into_iter().zip(groups).zip(starts) {
        if items.is_empty() {
            continue;
        }
        let mut cross = cross;
        let mut pos = at;
        if !style.apart(zone) {
            pos += pad;
            if style == Pieces::Dock && zone == Zone::Apps {
                // It goes on past the screen's edge, so only the corners on
                // the inside are round; its items stand nearer to the edge.
                let beyond = margin + t.rounding.extra_large;
                let near = matches!(ui.config.bar.side, Side::Left | Side::Top);
                let from = if near { cross - beyond } else { cross };
                cross += margin / 2.0 * if near { -1.0 } else { 1.0 };
                let dock = along.rect((at, length), (from, inner + beyond));
                on_pane(ui, dock, t.rounding.large_increased);
            } else if style != Pieces::Float {
                on_pane(ui, along.rect((at, length), (cross, inner)), radius);
            }
        }
        for (entry, len) in items {
            let rect = along.rect((pos, len), (cross, inner));
            pos += len + spacing(zone);
            // The apps on islands have each a square of its own.
            if style.apart(zone) && entry != Entry::Workspaces {
                let radius = if entry == Entry::Logo {
                    t.rounding.medium
                } else {
                    radius
                };
                on_pane(ui, rect, radius);
            }
            item(ui, entry, rect, state, &sizes, fit, along, monitor);
        }
    }
}

/// What two rectangles have in common, if anything.
fn shared(a: Rect, b: Rect) -> Option<Rect> {
    let (x, y) = (a.x.max(b.x), a.y.max(b.y));
    let (w, h) = (a.right().min(b.right()) - x, a.bottom().min(b.bottom()) - y);
    (w > 0.0 && h > 0.0).then(|| Rect::new(x, y, w, h))
}

/// The corners of the apps' group: squarer than a pill, so the tiles inside
/// read as tiles.
fn group_radius(t: &crate::tokens::Tokens, rect: Rect) -> f32 {
    t.rounding.medium.min(rect.w / 2.0)
}

/// How long the music item is: its cover, words and button along a top or
/// bottom bar; nothing on a side bar or while nothing plays.
fn music_length(ui: &Ui, vertical: bool) -> f32 {
    // Only on a top or bottom bar: a side bar has no room for it.
    if vertical || ui.state.media.is_none() {
        return 0.0;
    }
    // Room for previous, play/pause and next too.
    ui.t.bar_inner * 7.6
}

/// Three little bars dancing to what plays: the sound when it is analysed,
/// otherwise a gentle dance; still while paused.
pub fn equalizer(ui: &mut Ui, eq: Rect, main: Color, playing: bool) {
    const BARS: usize = 3;
    let sound = ui.state.spectrum;
    let clock = ui
        .now
        .duration_since(*EQ_START.get_or_init(Instant::now))
        .as_secs_f32();
    for k in 0..BARS {
        let v = if !playing {
            0.2
        } else if sound.level > 0.01 {
            sound.bands[[6, 28, 60][k]].clamp(0.15, 1.0)
        } else {
            0.35 + 0.3 * (clock * (5.0 + k as f32 * 1.7) + k as f32).sin().abs()
        };
        let bw = eq.w / (BARS as f32 * 1.6);
        let h = eq.h * v;
        let x = eq.x + k as f32 * bw * 1.6;
        ui.p.rect(Rect::new(x, eq.bottom() - h, bw, h), bw / 2.0, main);
    }
}

/// The song playing: its cover (with a little equalizer while it plays),
/// title and artist, play/pause, and its progress as a thin line. A click
/// on it brings the player forward.
fn music(ui: &mut Ui, rect: Rect, along: Along) {
    let Some(track) = ui.state.media.clone() else {
        return;
    };
    let t = *ui.t;
    let pal = *ui.pal;
    let now = ui.now;
    let main = ui.state.cover_color.unwrap_or(pal.primary);
    let progress = track
        .timeline
        .map(|line| line.position_at(now).as_secs_f32() / line.duration.as_secs_f32().max(1.0));
    let side = rect.w.min(rect.h);
    let cover = Rect::new(rect.x, rect.y + (rect.h - side) / 2.0, side, side);
    let radius = side * 0.28;
    let hovered = ui.hovered(rect);
    let art_key = image_key(&format!(
        "barcover:{}:{}",
        track.title,
        track.artwork.as_ref().map_or(0, |a| a.width)
    ));
    let draw_cover = |ui: &mut Ui, r: Rect| match track.artwork.clone() {
        Some(art) => ui.p.image(art_key, &art, r, radius),
        None => {
            ui.p.rect(r, radius, main.with_alpha(0.85));
            ui.p.icon(
                icons::MUSIC_NOTE,
                r.center().0,
                r.center().1,
                r.w * 0.5,
                1.0,
                pal.on_primary,
            );
        }
    };
    if matches!(along, Along::Vertical) {
        return;
    }
    // A soft glass pill under it all; it lights up under the pointer.
    // On a bar without a frame its pane is there already.
    let (lit, round) = match (ui.config.bar.frameless(), hovered) {
        (false, true) => (0.12, rect.h / 2.0),
        (false, false) => (0.06, rect.h / 2.0),
        (true, true) => (0.08, t.rounding.large.min(rect.h / 2.0)),
        (true, false) => (0.0, 0.0),
    };
    ui.p.rect(rect, round, pal.on_surface.with_alpha(lit));
    let art = cover.inset(side * 0.12);
    draw_cover(ui, art);
    // The equalizer beside the cover: the sound when it is analysed,
    // otherwise a gentle dance; still while paused.
    let eq_w = side * 0.32;
    let eq = Rect::new(
        art.right() + side * 0.18,
        rect.y + side * 0.3,
        eq_w,
        side * 0.4,
    );
    equalizer(ui, eq, main, track.playing);
    // The words, then previous, play/pause and next.
    let small = side * 0.78;
    let next = Rect::new(
        rect.right() - small - side * 0.12,
        rect.y + (side - small) / 2.0,
        small,
        small,
    );
    let button = Rect::new(next.x - side, rect.y, side, side);
    let previous = Rect::new(button.x - small, next.y, small, small);
    let text_x = eq.right() + side * 0.22;
    let text_w = (previous.x - text_x - 4.0).max(0.0);
    let two_lines = rect.h >= 30.0;
    if two_lines {
        let line = rect.h * 0.36;
        ui.p.text(
            &track.title,
            Rect::new(text_x, rect.y + rect.h * 0.13, text_w, line),
            TextStyle::new(t.font.small).weight(650.0),
            pal.on_surface,
        );
        ui.p.text(
            &track.artist,
            Rect::new(text_x, rect.y + rect.h * 0.13 + line, text_w, line),
            TextStyle::new(t.font.small * 0.92),
            pal.on_surface_variant,
        );
    } else {
        ui.p.text(
            &format!("{} · {}", track.title, track.artist),
            Rect::new(text_x, rect.y, text_w, rect.h),
            TextStyle::new(t.font.small).weight(600.0),
            pal.on_surface,
        );
    }
    ui.click(
        Rect::new(rect.x, rect.y, previous.x - rect.x, rect.h),
        Action::OpenPlayer,
    );
    // The wheel moves between the apps playing (music, a video in a browser).
    ui.scroll(rect, Action::Media(crate::media::Control::Source(0)));
    // Skipping back and forward, dimmed when the player can't.
    for (r, glyph, can, control) in [
        (
            previous,
            icons::SKIP_PREVIOUS,
            track.previous,
            crate::media::Control::Previous,
        ),
        (
            next,
            icons::SKIP_NEXT,
            track.next,
            crate::media::Control::Next,
        ),
    ] {
        if can && ui.hovered(r) {
            ui.p.circle(
                r.center().0,
                r.center().1,
                r.w * 0.42,
                pal.on_surface.with_alpha(0.1),
            );
        }
        ui.p.icon(
            glyph,
            r.center().0,
            r.center().1,
            r.w * 0.55,
            1.0,
            pal.on_surface.with_alpha(if can { 0.9 } else { 0.3 }),
        );
        if can {
            ui.click(r, Action::Media(control));
        }
    }
    let button_hovered = ui.hovered(button);
    if button_hovered {
        ui.p.circle(
            button.center().0,
            button.center().1,
            side * 0.38,
            pal.on_surface.with_alpha(0.1),
        );
    }
    ui.p.icon(
        if track.playing {
            icons::PAUSE
        } else {
            icons::PLAY_ARROW
        },
        button.center().0,
        button.center().1,
        side * 0.55,
        1.0,
        pal.on_surface,
    );
    if track.toggle {
        ui.click(button, Action::Media(crate::media::Control::PlayPause));
    }
    // The progress, a thin line along the bottom of the pill.
    if let Some(progress) = progress {
        let inset = rect.h / 2.0;
        let y = rect.bottom() - 2.5;
        let w = rect.w - inset * 2.0;
        ui.p.rect(
            Rect::new(rect.x + inset, y, w, 1.5),
            0.75,
            pal.on_surface.with_alpha(0.12),
        );
        ui.p.rect(
            Rect::new(rect.x + inset, y, w * progress.clamp(0.0, 1.0), 1.5),
            0.75,
            main,
        );
    }
}

static EQ_START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();

const QUOTA_LINE: f32 = 3.0;
const QUOTA_SLACK: f32 = 8.0;

fn quota_style(t: &crate::tokens::Tokens) -> TextStyle {
    TextStyle::new(t.font.small * 0.85).weight(700.0).center()
}

fn quota_text_line(t: &crate::tokens::Tokens) -> f32 {
    t.font.small * 1.3
}

fn quota_label(name: &str, percent: &str) -> String {
    format!("{name} {percent}")
}

fn quota_items(t: &crate::tokens::Tokens, vertical: bool, widths: &[f32]) -> Vec<Item> {
    let stacked = quota_text_line(t) * 2.0 + QUOTA_LINE;
    std::iter::once(t.icon.small)
        .chain(
            widths
                .iter()
                .map(|&w| if vertical { stacked } else { w + QUOTA_SLACK }),
        )
        .map(Item::fixed)
        .collect()
}

fn quota_length(t: &crate::tokens::Tokens, vertical: bool, widths: &[f32]) -> f32 {
    if widths.is_empty() {
        return 0.0;
    }
    layout::needed(&quota_items(t, vertical, widths), t.spacing.small) + t.padding.small * 2.0
}

/// Claude Code's plan quota: its icon, then each window's name and percent
/// (`7d 27%` along a top or bottom bar, stacked on a side bar) over a thin
/// line filled as far as the window is used.
fn claude_quota(
    ui: &mut Ui,
    rect: Rect,
    quota: &[(&str, String, f32)],
    widths: &[f32],
    along: Along,
) {
    let t = *ui.t;
    let pal = *ui.pal;
    let (a, _) = accents(ui);
    let vertical = along == Along::Vertical;
    let style = quota_style(&t);
    let line = quota_text_line(&t);
    let (start, length) = along.span(rect);
    let slots = layout::flex(
        &quota_items(&t, vertical, widths),
        start + t.padding.small,
        length - t.padding.small * 2.0,
        t.spacing.small,
        Justify::Start,
    );
    let mut cells = slots
        .into_iter()
        .flatten()
        .map(|slot| along.rect(slot, along.cross(rect)));
    if let Some(icon) = cells.next() {
        let (cx, cy) = icon.center();
        ui.p.icon(icons::TERMINAL, cx, cy, t.icon.small, 1.0, a);
    }
    for (cell, (name, percent, used)) in cells.zip(quota) {
        let words = if vertical {
            vec![
                (name.to_string(), pal.on_surface_variant),
                (percent.clone(), pal.on_surface),
            ]
        } else {
            vec![(quota_label(name, percent), pal.on_surface)]
        };
        let below = line * words.len() as f32;
        let top = cell.center().1 - (below + QUOTA_LINE) / 2.0;
        for (n, (text, colour)) in words.iter().enumerate() {
            let at = Rect::new(cell.x, top + line * n as f32, cell.w, line);
            ui.p.text(text, at, style, *colour);
        }
        let w = if vertical {
            cell.w * 0.6
        } else {
            cell.w - QUOTA_SLACK
        };
        let track = Rect::new(cell.center().0 - w / 2.0, top + below, w, QUOTA_LINE);
        ui.p.rect(track, QUOTA_LINE / 2.0, pal.on_surface.with_alpha(0.12));
        ui.p.rect(
            Rect::new(track.x, track.y, w * used, QUOTA_LINE),
            QUOTA_LINE / 2.0,
            pal.primary,
        );
    }
}

/// The logo, on its own (no background): the image set in `bar.logo`, or
/// Norbanner's, with the corners set in `bar.logo_rounding`. It grows a little under the pointer. Click: the launcher.
pub fn logo_picture(ui: &mut Ui, rect: Rect) {
    let hovered = ui.hovered(rect);
    ui.click(rect, Action::ToggleLauncher);
    let custom = ui.state.logo.as_ref().is_some_and(|(_, logo)| !logo.own);
    let scale = if custom {
        ui.config.bar.logo_size
    } else {
        0.82
    };
    let side = rect.w.min(rect.h) * (scale + if hovered { 0.1 } else { 0. }).min(1.);
    let image = rect.centered(side, side);
    if let Some((n, logo)) = ui.state.logo.clone() {
        let rounding = if logo.own {
            0.0
        } else {
            ui.config.bar.logo_rounding
        };
        let (i, _) = logo.frame(ui.now);
        if let Some(frame) = logo.frames.get(i) {
            let key = image_key(&logo_key(n, i));
            ui.p.image(key, frame, image, side * rounding);
        }
    } else {
        let (cx, cy) = rect.center();
        let colour = ui.pal.primary;
        ui.p.icon(icons::DEPLOYED_CODE, cx, cy, side * 0.8, 1.0, colour);
    }
}

/// Win+digit follows the visible order of the numbered tiles. Other
/// desktops only contribute their pins, even in grouped mode.
pub(crate) fn numbered_app(
    pins: &[crate::state::PinnedApp],
    desktops: &[Vec<crate::state::DesktopApp>],
    current: usize,
    index: usize,
) -> Option<(usize, crate::state::DesktopApp)> {
    taskbar_sections_from(
        desktops,
        pins,
        current,
        norbanner_config::WorkspaceAppDisplay::Current,
        true,
    )
    .into_iter()
    .flatten()
    .nth(index)
}

fn taskbar_sections_from(
    desktop_apps: &[Vec<crate::state::DesktopApp>],
    pinned_apps: &[crate::state::PinnedApp],
    current: usize,
    mode: norbanner_config::WorkspaceAppDisplay,
    show_windows: bool,
) -> Vec<Vec<(usize, crate::state::DesktopApp)>> {
    if !show_windows {
        return Vec::new();
    }
    let pins: Vec<_> = pinned_apps
        .iter()
        .map(|pin| {
            (
                pin.desktop,
                crate::state::DesktopApp {
                    app_id: pin.id.clone(),
                    windows: pin.windows.clone(),
                    pinned: true,
                    elsewhere: pin.elsewhere.clone(),
                },
            )
        })
        .collect();
    let mut sections = Vec::new();
    if !pins.is_empty() {
        sections.push(pins);
    }
    let running_apps = |index: usize| {
        desktop_apps
            .get(index)
            .into_iter()
            .flatten()
            .filter(|app| !app.pinned)
            .cloned()
            .map(|app| (index, app))
            .collect::<Vec<_>>()
    };
    match mode {
        norbanner_config::WorkspaceAppDisplay::Pills => {
            let count = desktop_apps.len().max(1);
            let mut groups = vec![Vec::new(); count];
            for group in sections {
                for (desktop, pin) in group {
                    let home = if desktop < count { desktop } else { 0 };
                    groups[home].push((home, pin));
                }
            }
            for (desktop, group) in groups.iter_mut().enumerate() {
                group.extend(running_apps(desktop));
            }
            return groups;
        }
        norbanner_config::WorkspaceAppDisplay::Grouped => {
            for (index, desktop) in desktop_apps.iter().enumerate() {
                if !desktop.iter().any(|app| !app.pinned) {
                    continue;
                }
                let apps = running_apps(index);
                if !apps.is_empty() {
                    sections.push(apps);
                }
            }
        }
        norbanner_config::WorkspaceAppDisplay::Current => {
            let apps = running_apps(current);
            if !apps.is_empty() {
                sections.push(apps);
            }
        }
        norbanner_config::WorkspaceAppDisplay::All => {
            let mut indexes: Vec<_> = desktop_apps
                .iter()
                .enumerate()
                .filter_map(|(index, apps)| apps.iter().any(|app| !app.pinned).then_some(index))
                .collect();
            if let Some(position) = indexes.iter().position(|&index| index == current) {
                indexes.swap(0, position);
            }
            let apps: Vec<_> = indexes.into_iter().flat_map(running_apps).collect();
            if !apps.is_empty() {
                sections.push(apps);
            }
        }
    }
    sections
}

fn apps_hidden(apps: &Apps, fit: Fit) -> Vec<(usize, DesktopApp)> {
    apps.iter()
        .flat_map(|group| group.iter().skip(fit.max_tiles))
        .cloned()
        .collect()
}

// Use the same slot lengths for measuring and painting, including a
// clickable dot when a desktop is empty or all its apps overflow.
fn pill_layout(
    cells: Cells,
    group: &[(usize, DesktopApp)],
    fit: Fit,
    divider: f32,
) -> (f32, Option<usize>) {
    let Cells { side, gap, pad } = cells;
    let visible = group.len().min(fit.max_tiles);
    if visible == 0 {
        return (
            if fit.max_tiles == 0 {
                side * 0.45
            } else {
                side
            },
            None,
        );
    }
    let split = if divider > 0. {
        group[..visible]
            .iter()
            .position(|(_, app)| !app.pinned)
            .filter(|&n| n > 0)
    } else {
        None
    };
    let extra = if split.is_some() { divider } else { 0. };
    (visible as f32 * (side + gap) - gap + pad + extra, split)
}

fn pin_divider(ui: &Ui) -> f32 {
    if ui.config.bar.workspaces.separate_workspace_pins {
        (group_gap(ui.t) - cells(ui).gap).max(4.)
    } else {
        0.
    }
}

fn pill_add(bar: &norbanner_config::Bar, count: usize) -> bool {
    // The standalone switcher owns the add button when both are shown.
    bar.workspaces.pills()
        && bar.show_add_desktop
        && count < 20
        && !bar.entries.iter().any(|e| e.enabled && e.id == "desktops")
}

fn workspaces_height(ui: &Ui, apps: &Apps, fit: Fit) -> f32 {
    let t = ui.t;
    let Cells { side, gap, pad } = cells(ui);
    if ui.config.bar.workspaces.pills() {
        let more = apps.iter().any(|g| g.len() > fit.max_tiles);
        let folders = folder_slots(&ui.config.bar) + usize::from(more);
        let add = usize::from(pill_add(&ui.config.bar, apps.len()));
        let length: f32 = apps
            .iter()
            .map(|g| pill_layout(cells(ui), g, fit, pin_divider(ui)).0)
            .sum();
        return length
            + (apps.len() + add + usize::from(folders > 0)).saturating_sub(1) as f32
                * group_gap(t)
            + side * add as f32
            + folders as f32 * side
            + folders.saturating_sub(1) as f32 * gap
            + pad * 2.;
    }
    let mut groups: Vec<f32> = apps
        .iter()
        .map(|apps| (apps.len().min(fit.max_tiles) as f32 * (side + gap) - gap).max(0.0))
        .filter(|&h| h > 0.0)
        .collect();
    let more = apps.iter().any(|group| group.len() > fit.max_tiles);
    let n = folder_slots(&ui.config.bar) + usize::from(more);
    if n > 0 {
        groups.push(n as f32 * (side + gap) - gap);
    }
    if groups.is_empty() {
        return 0.;
    }
    groups.iter().sum::<f32>() + group_gap(t) * (groups.len() - 1) as f32 + pad * 2.
}

fn folder_slots(bar: &norbanner_config::Bar) -> usize {
    bar.folders.len() + usize::from(bar.show_add_folder)
}

struct DesktopMetrics {
    dot: f32,
    active_len: f32,
    sideways: bool,
    hit_len: f32,
    add_hit: f32,
}

fn desktop_metrics(
    t: &crate::tokens::Tokens,
    count: usize,
    bar: &norbanner_config::Bar,
    along: Along,
) -> DesktopMetrics {
    let dot = (t.icon.small * 0.42).clamp(6.0, 10.0);
    let active_len = dot * 2.8;
    let gap = if along == Along::Vertical {
        t.spacing.small.max(8.)
    } else {
        t.spacing.extra_small.max(4.)
    };
    let sideways = bar.horizontal_desktop_pill && along == Along::Vertical;
    let hit_len = if sideways {
        dot + gap
    } else {
        desktop_hit_length(active_len, gap)
    };
    let add_hit = if !bar.show_add_desktop || count >= 20 {
        0.
    } else {
        hit_len.max(dot * 1.4 + gap)
    };
    DesktopMetrics {
        dot,
        active_len,
        sideways,
        hit_len,
        add_hit,
    }
}

fn desktops_height(ui: &Ui, along: Along) -> f32 {
    let t = ui.t;
    let count = ui.state.desktops.list.len().max(1);
    let m = desktop_metrics(t, count, &ui.config.bar, along);
    t.padding.small * 2.0 + count as f32 * m.hit_len + m.add_hit
}

const MIN_DESKTOP_HIT_LENGTH: f32 = 28.0;

fn desktop_hit_length(active_len: f32, gap: f32) -> f32 {
    (active_len + gap).max(MIN_DESKTOP_HIT_LENGTH)
}

/// GNOME-style pill switcher for Windows virtual desktops: dots for inactive
/// desktops, an elongated gradient pill for the active one, and a `+` button
/// to add a new desktop.
fn desktops(ui: &mut Ui, rect: Rect, state: &mut BarState, along: Along) {
    let t = *ui.t;
    let pal = *ui.pal;
    let (a, b) = accents(ui);
    ui.p.rect(rect, t.full, ui.layer);
    if ui.config.bar.scroll_actions.workspaces {
        ui.scroll(rect, Action::StepDesktop(0));
    }

    let count = ui.state.desktops.list.len().max(1);
    let current = ui.state.desktops.current.min(count - 1);
    let scale = if ui.config.bar.workspaces.switch_animation {
        ui.config.appearance.anim()
    } else {
        0.0
    };
    let active_pos = state
        .desktop_position(current, scale, ui.now)
        .clamp(0.0, (count - 1) as f32);

    let DesktopMetrics {
        dot,
        active_len,
        sideways,
        hit_len,
        add_hit,
    } = desktop_metrics(&t, count, &ui.config.bar, along);
    let (cross_start, cross_len) = along.cross(rect);
    let cross_mid = cross_start + cross_len / 2.0;
    let mut pos = along.span(rect).0 + t.padding.small;
    let active_center = pos + (active_pos + 0.5) * hit_len;
    let (length, breadth) = if sideways {
        (
            dot,
            active_len
                .min((cross_len - 2. * t.padding.small).max(dot))
                .min(cross_len),
        )
    } else {
        (active_len, dot)
    };
    let pill = along.rect(
        (active_center - length / 2.0, length),
        (cross_mid - breadth / 2.0, breadth),
    );

    for i in 0..count {
        let hit = along.rect((pos, hit_len), (cross_start, cross_len));
        ui.click(hit, Action::GoToDesktop(i));
        let hovered = ui.hovered(hit);

        let has_windows = ui
            .state
            .desktop_apps
            .get(i)
            .is_some_and(|apps| apps.iter().any(|app| !app.windows.is_empty()));
        let center = pos + hit_len / 2.0;
        let dot_rect = along.rect((center - dot / 2.0, dot), (cross_mid - dot / 2.0, dot));
        let covered = ((length + dot) / 2.0 - (center - active_center).abs()).clamp(0.0, dot) / dot;
        let base_alpha = if hovered {
            0.85
        } else if has_windows {
            0.65
        } else {
            0.35
        };
        ui.p.rect(
            dot_rect,
            dot / 2.0,
            pal.on_surface_variant
                .with_alpha(base_alpha * (1.0 - covered)),
        );
        pos += hit_len;
    }
    if ui.hovered(pill) {
        ui.p.glow(pill, dot / 2.0, a.with_alpha(0.45), 6.0);
    }
    ui.p.rect_gradient(pill, dot / 2.0, a, b);

    if add_hit > 0. {
        let hit = along.rect((pos, add_hit), (cross_start, cross_len));
        ui.click(hit, Action::GoToDesktop(count));
        let hovered = ui.hovered(hit);
        let add_len = dot * 1.4;
        let add_pos = pos + (add_hit - add_len) / 2.0;
        let add_rect = along.rect((add_pos, add_len), (cross_mid - add_len / 2.0, add_len));
        let (ax, ay) = add_rect.center();
        if hovered {
            ui.p.circle(ax, ay, add_len * 0.65, pal.on_surface.with_alpha(0.1));
        }
        ui.p.icon(
            icons::ADD,
            ax,
            ay,
            dot * 1.45,
            1.0,
            pal.on_surface_variant
                .with_alpha(if hovered { 0.95 } else { 0.45 }),
        );
    }
}

/// Space between two workspaces' apps, with a divider in it.
fn group_gap(t: &crate::tokens::Tokens) -> f32 {
    t.spacing.medium
}

pub(super) fn taskbar_app_opacity(
    dim_inactive: bool,
    has_windows: bool,
    is_front: bool,
    here: bool,
) -> f32 {
    if !dim_inactive {
        1.0
    } else if !has_windows {
        0.65
    } else if is_front || here {
        1.0
    } else {
        0.5
    }
}

const APP_MARKER_THICKNESS: f32 = 3.0;

/// The active bar and the open-app dot share the same center line.
fn edge_marker(config: &Config, along: Along, island: Rect, tile: Rect, length: f32) -> Rect {
    let (start, size) = along.span(tile);
    mark(config, island, along, start + size / 2., length)
}

/// Keep the theme's foreground contrast without its hue.
fn neutral_marker(foreground: Color) -> Color {
    let gray = 0.2126 * foreground.r + 0.7152 * foreground.g + 0.0722 * foreground.b;
    Color::rgba(gray, gray, gray, foreground.a)
}

fn open_app_dot(
    settings: &Workspaces,
    app: &crate::state::DesktopApp,
    current: usize,
    tile_desktop: usize,
    is_front: bool,
) -> Option<OpenIndicatorStyle> {
    // Pin resolution already handles shortcut aliases, whose IDs may differ
    // from every tracked window ID. Use the resolved windows directly.
    if !settings.show_open_indicators
        || app.windows.is_empty()
        || (tile_desktop != current
            && settings.open_indicator_scope == WorkspaceIndicatorScope::Current)
        || (is_front && settings.open_indicator_style == OpenIndicatorStyle::Edge)
    {
        return None;
    }
    Some(settings.open_indicator_style)
}

fn workspaces(
    ui: &mut Ui,
    rect: Rect,
    state: &mut BarState,
    apps: &Apps,
    fit: Fit,
    along: Along,
    monitor: isize,
) {
    let t = *ui.t;
    let pal = *ui.pal;
    let (a, b) = accents(ui);
    let scale = ui.config.appearance.anim();
    let pills = ui.config.bar.workspaces.pills();
    let rounded = ui.config.bar.workspaces.round_app_icons;
    if !pills {
        let radius = if rounded {
            t.full
        } else {
            group_radius(&t, rect)
        };
        ui.p.rect(rect, radius, ui.layer);
    }
    if ui.config.bar.scroll_actions.workspaces {
        ui.scroll(rect, Action::StepDesktop(0));
    }
    let current = ui.state.desktops.current;
    let desktop_switched = state
        .last_desktop
        .replace(current)
        .is_some_and(|last| last != current)
        || ui.state.transition(ui.now).is_some();
    let front = ui.state.bar_foreground(ui.now);
    let style = Pieces::of(ui.config);
    let Cells { side, gap, pad } = cells(ui);
    // On an island of its own every cell is a pane, and the icon in it as
    // large as anywhere else.
    let islands = style == Some(Pieces::Islands);
    let round = if rounded {
        side / 2.
    } else if islands {
        t.rounding.medium.min(side / 2.0)
    } else {
        side * 0.24
    };
    let (cx, cy) = rect.center();
    let start = along.span(rect).0;

    // Lay out each workspace's apps, a divider between workspaces.
    let mut tiles: Vec<(usize, Rect, DesktopApp)> = Vec::new();
    let mut pos = start + pad;
    let mut first = true;
    if pills {
        let speed = if ui.config.bar.workspaces.switch_animation {
            scale
        } else {
            0.
        };
        state.update_pills(apps.len(), current, speed, ui.now);
    } else {
        state.pill_tints.clear();
    }
    let (cross, width) = along.cross(rect);
    let mid = cross + width / 2.;
    for (index, group) in apps.iter().enumerate() {
        if pills {
            if !first {
                pos += group_gap(&t);
            }
            first = false;
            let divider = pin_divider(ui);
            let (length, split) = pill_layout(cells(ui), group, fit, divider);
            let depth = (side + pad).min(width);
            let pill = along.rect((pos, length), (mid - depth / 2., depth));
            let hit = along.rect((pos, length), (cross, width));
            ui.click(hit, Action::GoToDesktop(index));
            let active = state.pill_tints[index].value(ui.now).clamp(0., 1.);
            let hover = if ui.hovered(hit) { 0.12 } else { 0. };
            let base = ui.layer.mix(pal.on_surface, hover);
            let count = group.len().min(fit.max_tiles);
            if count == 0 {
                let (x, y) = hit.center();
                let radius = side.min(length) * (0.13 + 0.12 * active + hover * 0.5);
                ui.p.circle(
                    x,
                    y,
                    radius,
                    pal.on_surface.with_alpha(0.42 + hover).mix(a, active),
                );
            } else {
                let radius = if rounded {
                    t.full
                } else {
                    group_radius(&t, pill)
                };
                let background = base.mix(a, active * 0.36);
                ui.p.rect(pill, radius, background);
                let mut at = pos + pad / 2.;
                for (n, (desktop, app)) in group.iter().take(count).enumerate() {
                    if split == Some(n) {
                        let center = at + (divider - gap) / 2.;
                        let line = along.rect((center - 0.75, 1.5), (mid - side * 0.3, side * 0.6));
                        let color = pal.outline_variant.legible_large_on(background);
                        ui.p.rect(line, 0.75, color);
                        at += divider;
                    }
                    tiles.push((
                        *desktop,
                        along.rect((at, side), (mid - side / 2., side)),
                        app.clone(),
                    ));
                    at += side + gap;
                }
            }
            pos += length;
            continue;
        }
        if fit.max_tiles == 0 {
            break;
        }
        if !first {
            let apart = group_gap(&t);
            let divider = match along {
                Along::Vertical => {
                    Rect::new(cx - side * 0.3, pos + apart / 2.0 - 0.75, side * 0.6, 1.5)
                }
                Along::Horizontal => {
                    Rect::new(pos + apart / 2.0 - 0.75, cy - side * 0.3, 1.5, side * 0.6)
                }
            };
            if !islands && !pills {
                ui.p.rect(divider, 0.75, pal.outline_variant);
            }
            pos += apart;
        }
        first = false;
        for (desktop, app) in group.iter().take(fit.max_tiles) {
            let tile = match along {
                Along::Vertical => Rect::new(cx - side / 2.0, pos, side, side),
                Along::Horizontal => Rect::new(pos, cy - side / 2.0, side, side),
            };
            tiles.push((*desktop, tile, app.clone()));
            pos += side + gap;
        }
        pos -= gap;
    }
    if pill_add(&ui.config.bar, apps.len()) {
        if !first {
            pos += group_gap(&t);
        }
        let tile = along.rect((pos, side), (mid - side / 2., side));
        ui.button(
            tile,
            t.full,
            pal.on_surface,
            Action::GoToDesktop(apps.len()),
        );
        let (x, y) = tile.center();
        ui.p.icon(icons::ADD, x, y, side * 0.46, 1., pal.on_surface_variant);
        first = false;
        pos += side;
    }
    state.hidden = apps_hidden(apps, fit);
    let more = (!state.hidden.is_empty()).then_some(MORE);
    // The app folders and the +, after a divider, then the hidden apps'.
    let mut folder_tiles: Vec<(usize, Rect)> = Vec::new();
    let slots = folder_slots(&ui.config.bar);
    if slots > 0 || more.is_some() {
        if !first {
            let apart = group_gap(&t);
            let divider = match along {
                Along::Vertical => {
                    Rect::new(cx - side * 0.3, pos + apart / 2.0 - 0.75, side * 0.6, 1.5)
                }
                Along::Horizontal => {
                    Rect::new(pos + apart / 2.0 - 0.75, cy - side * 0.3, 1.5, side * 0.6)
                }
            };
            if !islands && !pills {
                ui.p.rect(divider, 0.75, pal.outline_variant);
            }
            pos += apart;
        }
        for k in (0..slots).chain(more) {
            let tile = match along {
                Along::Vertical => Rect::new(cx - side / 2.0, pos, side, side),
                Along::Horizontal => Rect::new(pos, cy - side / 2.0, side, side),
            };
            folder_tiles.push((k, tile));
            pos += side + gap;
        }
    }

    let settings = &ui.config.bar.workspaces;
    let neutral = neutral_marker(pal.on_surface);
    let (bar_start, bar_end) = if settings.theme_active_indicator {
        (a, b)
    } else {
        (neutral, neutral)
    };
    let dot_color = if settings.theme_open_indicators {
        pal.primary
    } else {
        neutral
    };
    match style {
        _ if pills => {}
        Some(style @ Pieces::Islands) => {
            for tile in tiles
                .iter()
                .map(|(_, tile, _)| tile)
                .chain(folder_tiles.iter().map(|(_, tile)| tile))
            {
                pane(ui, *tile, round, style);
            }
        }
        // Every app stands on a light tile.
        Some(Pieces::Glass) => {
            for (_, tile, _) in &tiles {
                ui.p.rect(*tile, round, pal.on_surface.with_alpha(0.12));
            }
        }
        _ => {}
    }

    // The selector slides to the app in front: a soft tinted square with a
    // short accent bar on the island's edge.
    let target = tiles
        .iter()
        .find(|(_, _, app)| front.is_some_and(|hwnd| app.windows.contains(&hwnd)))
        .map(|(_, tile, _)| *tile)
        .or_else(|| {
            // It is one of those with no room: their button.
            let hidden = |hwnd| state.hidden.iter().any(|(_, a)| a.windows.contains(&hwnd));
            let more = folder_tiles.last().filter(|(k, _)| *k == MORE)?;
            front.is_some_and(hidden).then_some(more.1)
        })
        .map(|tile| match along {
            Along::Vertical => tile.y - rect.y,
            Along::Horizontal => tile.x - rect.x,
        });
    if let Some(offset) = state.selector_position(target, settings, desktop_switched, scale, ui.now)
    {
        let at = start + offset;
        let square = match along {
            Along::Vertical => Rect::new(cx - side / 2.0, at, side, side),
            Along::Horizontal => Rect::new(at, cy - side / 2.0, side, side),
        };
        ui.p.rect(
            square,
            round,
            if pills {
                pal.surface
            } else {
                bar_start.with_alpha(0.22)
            },
        );
        let long = if islands { side * 0.36 } else { side * 0.5 };
        let accent = mark(ui.config, rect, along, at + side / 2.0, long);
        ui.p.rect_gradient(accent, APP_MARKER_THICKNESS / 2., bar_start, bar_end);
    }

    // The numbers show on the bar whose apps the keys open.
    let numbers = ui.state.app_numbers && ui.state.numbers_on.is_none_or(|shown| shown == monitor);
    let mut number = 0;
    for (i, tile, app) in tiles {
        let here = i == current;
        let is_front = front.is_some_and(|hwnd| app.windows.contains(&hwnd));
        // A pinned app with no window opens it.
        let action = app.action(i);
        let open = !app.windows.is_empty();
        // An open app stands on a tile of its own; a pinned one does not.
        if open && !is_front && here && style.is_none() && !pills {
            ui.p.rect(tile, round, pal.on_surface.with_alpha(0.07));
        }
        let hovered = ui.button(tile, round, pal.on_surface, action);
        let icon = tile
            .centered(t.bar_tile, t.bar_tile)
            .inset(t.bar_tile * if hovered { 0.06 } else { 0.1 });
        // Pinned apps that are not open are dimmed a little, and those on
        // other workspaces more.
        let opacity = taskbar_app_opacity(
            ui.config.bar.workspaces.dim_inactive_apps && !hovered,
            !app.windows.is_empty(),
            is_front,
            here,
        );
        if !ui.shaped_app_icon(
            &app.app_id,
            icon,
            &ui.config.bar.icon_theme,
            opacity,
            rounded,
        ) {
            let (tx, ty) = tile.center();
            ui.p.circle(tx, ty, side / 6.0, pal.outline);
        }
        let count_badge = app.windows.len() > 1 && !numbers;
        match open_app_dot(settings, &app, current, i, is_front) {
            Some(OpenIndicatorStyle::Corner) if count_badge => {}
            Some(OpenIndicatorStyle::Corner) => {
                let radius = (side * 0.075).max(2.0);
                let x = tile.right() - side * 0.12;
                let y = tile.bottom() - side * 0.12;
                ui.p.circle(x, y, radius + 1.2, pal.surface);
                ui.p.circle(x, y, radius, dot_color);
            }
            Some(OpenIndicatorStyle::Edge) => {
                let dot = edge_marker(ui.config, along, rect, tile, 5.0);
                ui.p.rect(
                    dot,
                    APP_MARKER_THICKNESS / 2.0,
                    dot_color.with_alpha(opacity * 0.8),
                );
            }
            None => {}
        }
        // How many windows it has, unless the numbers of the keys show.
        if count_badge {
            let before = ui.p.opacity;
            ui.p.opacity = before * if here { 1.0 } else { 0.6 };
            windows_badge(ui, tile, app.windows.len());
            ui.p.opacity = before;
        }
        // The Windows key is held: the number that opens it.
        if app.pinned || here {
            // Pins in the overflow menu still own their Win+digit shortcuts.
            if !app.pinned {
                number = number.max(ui.state.pinned_apps.len());
            }
            number += 1;
            let number = if pills && app.pinned {
                ui.state
                    .pinned_apps
                    .iter()
                    .position(|pin| pin.id == app.app_id)
                    .map_or(number, |i| i + 1)
            } else {
                number
            };
            if numbers && number <= 9 {
                let ink = (pal.inverse_surface, pal.inverse_on_surface);
                corner_badge(ui.p, tile, Corner::Top, &number.to_string(), ink);
            }
        }
        state.app_tiles.push((tile, app));
    }
    // The folders' own drawing is as large as an app's tile.
    for (_, tile) in &mut folder_tiles {
        *tile = tile.centered(t.bar_tile, t.bar_tile);
    }
    folders(ui, state, &folder_tiles, t.bar_tile, a, along);
}

/// The line or dot, `long` along the bar around `middle`, that tells an app
/// is open. In the frame it is where it has always been; on a bar without
/// one, on the side of the screen's edge.
fn mark(config: &Config, rect: Rect, along: Along, middle: f32, long: f32) -> Rect {
    const THICK: f32 = APP_MARKER_THICKNESS;
    let (from, depth) = along.cross(rect);
    let side = if config.bar.gnome() {
        Side::Bottom
    } else {
        config.bar.side
    };
    let far = config.bar.frameless() && matches!(side, Side::Right | Side::Bottom);
    let cross = if far {
        from + depth - 1.5 - THICK
    } else {
        from + 1.5
    };
    along.rect((middle - long / 2.0, long), (cross, THICK))
}

/// What the badge of an app with `windows` windows says.
fn count_label(windows: usize) -> String {
    if windows > 9 {
        "9+".into()
    } else {
        windows.to_string()
    }
}

/// How many windows an app has, on its tile's lower corner.
pub(super) fn windows_badge(ui: &mut Ui, tile: Rect, windows: usize) {
    let ink = (ui.pal.primary, ui.pal.on_primary);
    corner_badge(ui.p, tile, Corner::Bottom, &count_label(windows), ink);
}

/// Which of a tile's right corners a badge sits on.
#[derive(Clone, Copy)]
enum Corner {
    Top,
    Bottom,
}

/// A small pill with a number on a corner of `tile`.
fn corner_badge(
    p: &mut crate::render::Painter,
    tile: Rect,
    corner: Corner,
    text: &str,
    (fill, ink): (Color, Color),
) {
    let h = (tile.h * 0.42).max(11.0);
    let style = TextStyle::new(h * 0.76).weight(700.0).center();
    let w = (p.measure(text, style).0 + h * 0.5).max(h);
    let y = match corner {
        Corner::Top => tile.y - 1.0,
        Corner::Bottom => tile.bottom() - h + 1.0,
    };
    let badge = Rect::new(tile.right() - w + 2.0, y, w, h);
    // A thin shade all around sets it off whatever icon is under it.
    p.rect(
        badge.inset(-1.25),
        h / 2.0 + 1.25,
        crate::modules::clocks::black(0.3),
    );
    p.rect(badge, h / 2.0, fill);
    p.text(text, badge, style, ink);
}

/// The button of the apps there is no room for: an arrow to where their
/// bubble comes out, and how many they are.
fn more_button(
    ui: &mut Ui,
    tile: Rect,
    side: f32,
    hidden: usize,
    along: Along,
    radius: impl Fn(f32) -> f32,
) {
    let pal = *ui.pal;
    ui.button(tile, radius(0.24), pal.on_surface, Action::OpenFolder(MORE));
    ui.p.rect(
        tile.inset(side * 0.1),
        radius(0.22),
        pal.surface_container_highest.fade(0.85),
    );
    // Down is the arrow up turned: the font has only that one.
    let edge = if ui.config.bar.gnome() {
        Side::Bottom
    } else {
        ui.config.bar.side
    };
    let (glyph, turn) = match (along, edge) {
        (Along::Vertical, Side::Right) => (icons::CHEVRON_LEFT, false),
        (Along::Vertical, _) => (icons::CHEVRON_RIGHT, false),
        (Along::Horizontal, edge) => (icons::EXPAND_LESS, matches!(edge, Side::Top)),
    };
    let (x, y) = tile.center();
    let size = side * 0.62;
    ui.p.rotated(if turn { 180.0 } else { 0.0 }, x, y, |p| {
        p.icon(glyph, x, y, size, 0.0, pal.on_surface);
    });
    windows_badge(ui, tile, hidden);
}

/// The app folders' tiles (up to four of their apps' icons in a square)
/// and the + that makes one.
fn folders(
    ui: &mut Ui,
    state: &mut BarState,
    tiles: &[(usize, Rect)],
    side: f32,
    a: Color,
    along: Along,
) {
    let pal = *ui.pal;
    let rounded = ui.config.bar.workspaces.round_app_icons;
    let full = ui.t.full;
    let radius = |fraction| if rounded { full } else { side * fraction };
    let count = ui.config.bar.folders.len();
    for &(k, tile) in tiles {
        if k == count {
            state.add_folder = Some(tile);
            ui.button(tile, radius(0.24), pal.on_surface, Action::NewFolder);
            let (x, y) = tile.center();
            ui.p.outline(
                tile.inset(side * 0.14),
                radius(0.2),
                1.2,
                pal.outline.with_alpha(0.6),
            );
            ui.p.icon(
                crate::icons::ADD,
                x,
                y,
                side * 0.5,
                0.0,
                pal.on_surface_variant,
            );
            continue;
        }
        state.folder_tiles.push((tile, k));
        if k == MORE {
            more_button(ui, tile, side, state.hidden.len(), along, radius);
            continue;
        }
        let open = state.folder_open == Some(k) && ui.hovered(tile);
        ui.button(tile, radius(0.24), pal.on_surface, Action::OpenFolder(k));
        let square = tile.inset(side * 0.1);
        ui.p.rect(
            square,
            radius(0.22),
            if open {
                a.with_alpha(0.24)
            } else {
                pal.surface_container_highest.fade(0.85)
            },
        );
        let apps: Vec<String> = ui.config.bar.folders[k]
            .apps
            .iter()
            .take(4)
            .cloned()
            .collect();
        // A little gallery: four places in a square, filled with the first
        // apps' icons.
        let inner = square.inset(side * 0.1);
        let mini = inner.w / 2.0 - 1.0;
        for n in 0..4 {
            let (col, row) = ((n % 2) as f32, (n / 2) as f32);
            let at = Rect::new(
                inner.x + col * (mini + 2.0),
                inner.y + row * (mini + 2.0),
                mini,
                mini,
            );
            let Some(id) = apps.get(n) else {
                // Still empty. A group with no apps at all shows its four
                // places in the accent colour, so it reads as a gallery.
                let (colour, alpha) = if apps.is_empty() {
                    (a, 0.75)
                } else {
                    (pal.on_surface, 0.1)
                };
                ui.p.rect(
                    at.inset(1.0),
                    if rounded { mini / 2. } else { mini * 0.28 },
                    colour.with_alpha(alpha),
                );
                continue;
            };
            if !ui.shaped_app_icon(id, at, &ui.config.bar.icon_theme, 1., rounded) {
                let (x, y) = at.center();
                ui.p.circle(x, y, mini / 3.0, pal.outline);
            }
        }
    }
}

/// The active app's name ("Antigravity IDE"), not its window title. Until
/// the name is known, the part of the title after the last " - ", which is
/// where most apps put their own name.
fn app_label(ui: &Ui, active: &crate::state::ActiveWindow) -> String {
    ui.state.icons.name(&active.app_id).unwrap_or_else(|| {
        active
            .title
            .rsplit(" - ")
            .next()
            .unwrap_or(&active.title)
            .trim()
            .to_string()
    })
}

/// What the active-window entry reads: the active app's name, or the
/// configured desktop title on the bare desktop, so the bar is never left
/// empty there.
fn active_label(ui: &Ui) -> String {
    ui.state.active.as_ref().map_or_else(
        || desktop_label(&ui.config.bar.default_title),
        |active| app_label(ui, active),
    )
}

/// The desktop title, trimmed; blank falls back to Norbanner's own name.
fn desktop_label(configured: &str) -> String {
    let title = configured.trim();
    if title.is_empty() {
        norbanner_config::DEFAULT_BAR_TITLE.to_string()
    } else {
        title.to_string()
    }
}

fn title_length(mode: ActiveWindowOverflow, natural: f32, room: f32) -> f32 {
    if room < 20. || (mode == ActiveWindowOverflow::Hide && natural > room) {
        0.
    } else {
        natural.min(room)
    }
}

fn active_window(ui: &mut Ui, rect: Rect, along: Along) {
    let active = ui.state.active.clone();
    let t = *ui.t;
    // Just the app's name, reading along the bar in the main colour: plain,
    // so every letter reads (a gradient faded its end into the bar).
    let (a, _) = accents(ui);
    let label = active_label(ui);
    let style = TextStyle::new(t.font.normal).weight(600.0);
    let (text_w, _) = ui.p.measure(&label, style);
    let shown = (text_w + 6.0).min(along.span(rect).1);
    if shown < 20.0 {
        return;
    }
    let line = t.font.normal * 1.5;
    match along {
        Along::Vertical => {
            let (cx, _) = rect.center();
            if let Some(active) = active {
                ui.click(
                    Rect::new(rect.x, rect.center().1 - shown / 2.0, rect.w, shown),
                    Action::FocusWindow(active.hwnd),
                );
            }
            // In the middle of its room (which is the name's own length,
            // or a whole gap at an end of the bar).
            let cy = rect.center().1;
            let text_rect = Rect::new(cx - shown / 2.0, cy - line / 2.0, shown, line);
            ui.p.rotated(90.0, cx, cy, |p| {
                p.text(&label, text_rect, style, a);
            });
        }
        Along::Horizontal => {
            let (_, cy) = rect.center();
            if let Some(active) = active {
                ui.click(
                    Rect::new(rect.center().0 - shown / 2.0, rect.y, shown, rect.h),
                    Action::FocusWindow(active.hwnd),
                );
            }
            let cx = rect.center().0;
            let text_rect = Rect::new(cx - shown / 2.0, cy - line / 2.0, shown, line);
            ui.p.text(&label, text_rect, style, a);
        }
    }
}

fn tray(ui: &mut Ui, rect: Rect) {
    let pal = *ui.pal;
    let t = *ui.t;
    let side = rect.w.min(rect.h) * 0.75;
    ui.icon_button(
        rect.centered(side, side),
        icons::EXPAND_LESS,
        t.icon.medium * 0.9,
        0.0,
        None,
        pal.outline,
        Action::ShowTrayBubble,
    );
}

/// The bell of the notification centre, with how many notices are unread.
fn bell(ui: &mut Ui, rect: Rect, colour: Color) {
    let pal = *ui.pal;
    let side = rect.w.min(rect.h);
    let unread = ui.state.inbox.unread() + ui.state.notifications.unread();
    ui.icon_button(
        rect,
        if ui.state.notifications.quiet() {
            icons::NOTIFICATIONS_OFF
        } else {
            icons::NOTIFICATIONS
        },
        ui.t.icon.small,
        1.0,
        None,
        colour,
        Action::ToggleNotifications,
    );
    if unread > 0 {
        let ink = (pal.error, pal.on_error);
        let tile = rect.centered(side * 0.95, side * 0.95);
        corner_badge(ui.p, tile, Corner::Top, &count_label(unread), ink);
    }
}

fn digit_line(t: &crate::tokens::Tokens) -> f32 {
    t.font.large * 1.12
}

fn clock_height(ui: &Ui, fit: Fit) -> f32 {
    let t = ui.t;
    let c = &ui.config.bar.clock;
    let mut h = t.padding.small * 2.0 + digit_line(t) * 2.0 + t.spacing.extra_small;
    if c.show_icon && !fit.no_weekday {
        h += t.font.small * 1.25;
    }
    if c.show_date {
        h += t.font.normal * 1.4;
    }
    if c.show_seconds {
        h += t.font.normal * 1.2;
    }
    h
}

/// The weight of the bar clock's digits, hours and minutes alike.
const CLOCK_WEIGHT: f32 = 650.0;

enum ClockPiece {
    Text {
        text: String,
        style: TextStyle,
        line: f32,
        colour: Color,
    },
    Dots,
}

fn clock_pieces(ui: &Ui, weekday: bool, along: Along) -> Vec<ClockPiece> {
    let t = ui.t;
    let pal = ui.pal;
    let (hour_colour, _) = accents(ui);
    let c = &ui.config.bar.clock;
    let clock = ui.state.clock;
    let mut pieces = Vec::new();
    if weekday && c.show_icon && matches!(along, Along::Vertical) {
        let day = crate::state::format_date(clock.year, clock.month, clock.day, "ddd")
            .trim_end_matches('.')
            .to_uppercase();
        pieces.push(ClockPiece::Text {
            text: day.chars().take(3).collect(),
            style: TextStyle::new(t.font.small * 0.85).weight(700.0).center(),
            line: t.font.small * 1.25,
            colour: hour_colour,
        });
    }
    if c.show_date {
        pieces.push(ClockPiece::Text {
            text: clock.day.to_string(),
            style: TextStyle::new(t.font.normal).weight(500.0).center(),
            line: t.font.normal * 1.4,
            colour: pal.on_surface_variant,
        });
    }
    let twelve = ui.config.services.use_twelve_hour_clock;
    let size = t.font.large * 1.0;
    pieces.push(ClockPiece::Text {
        text: clock.hour_text(twelve),
        style: TextStyle::new(size).weight(CLOCK_WEIGHT).center(),
        line: digit_line(t),
        colour: hour_colour,
    });
    pieces.push(ClockPiece::Dots);
    pieces.push(ClockPiece::Text {
        text: format!("{:02}", clock.minute),
        style: TextStyle::new(size).weight(CLOCK_WEIGHT).center(),
        line: digit_line(t),
        colour: pal.on_surface,
    });
    if c.show_seconds {
        pieces.push(ClockPiece::Text {
            text: format!("{:02}", clock.second),
            style: TextStyle::new(t.font.normal).center(),
            line: t.font.normal * 1.2,
            colour: pal.on_surface_variant,
        });
    }
    pieces
}

fn clock_piece_length(ui: &mut Ui, piece: &ClockPiece, along: Along) -> f32 {
    let (text, style, line) = match piece {
        ClockPiece::Text {
            text, style, line, ..
        } => (text, *style, *line),
        ClockPiece::Dots => return ui.t.spacing.extra_small,
    };
    let (tw, _) = ui.p.measure(text, style);
    match along {
        Along::Vertical => line,
        Along::Horizontal => tw.max(line) + 8.0,
    }
}

fn clock_length(ui: &mut Ui) -> f32 {
    let pieces = clock_pieces(ui, false, Along::Horizontal);
    let len: f32 = pieces
        .iter()
        .map(|piece| clock_piece_length(ui, piece, Along::Horizontal))
        .sum();
    ui.t.padding.small * 2.0 + len
}

fn clock(ui: &mut Ui, rect: Rect, fit: Fit, along: Along) {
    let t = *ui.t;
    let pal = *ui.pal;
    let (hour_colour, _) = accents(ui);
    let minute_colour = pal.on_surface;
    ui.button(
        rect,
        t.rounding.large,
        pal.on_surface,
        Action::ToggleDashboard,
    );
    let mut pos = along.span(rect).0 + t.padding.small;
    // A piece of the clock, `len` long along the bar.
    let segment = |pos: &mut f32, len: f32| -> Rect {
        let r = match along {
            Along::Vertical => Rect::new(rect.x, *pos, rect.w, len),
            Along::Horizontal => Rect::new(*pos, rect.y, len, rect.h),
        };
        *pos += len;
        r
    };
    let (cx, cy) = rect.center();
    for piece in clock_pieces(ui, !fit.no_weekday, along) {
        let len = clock_piece_length(ui, &piece, along);
        let slot = segment(&mut pos, len);
        match piece {
            ClockPiece::Text {
                text,
                style,
                colour,
                ..
            } => ui.p.text(&text, slot, style, colour),
            ClockPiece::Dots => match along {
                Along::Vertical => {
                    let dot_y = slot.y + slot.h / 2.0;
                    ui.p.circle(cx - 4.0, dot_y, 1.8, hour_colour);
                    ui.p.circle(cx + 4.0, dot_y, 1.8, minute_colour);
                }
                Along::Horizontal => {
                    let dot_x = slot.x + slot.w / 2.0;
                    ui.p.circle(dot_x, cy - 4.0, 1.8, hour_colour);
                    ui.p.circle(dot_x, cy + 4.0, 1.8, minute_colour);
                }
            },
        }
    }
}

/// The time and the date as a bar without a frame shows them lying down, one
/// over the other, each with its style.
fn two_lines(ui: &Ui) -> [(String, TextStyle, Color); 2] {
    let t = ui.t;
    let clock = ui.state.clock;
    let twelve = ui.config.services.use_twelve_hour_clock;
    let mut time = format!("{}:{:02}", clock.hour_text(twelve), clock.minute);
    if ui.config.bar.clock.show_seconds {
        time.push_str(&format!(":{:02}", clock.second));
    }
    if twelve {
        time.push_str(if clock.hour >= 12 { " PM" } else { " AM" });
    }
    let date = crate::state::format_date(clock.year, clock.month, clock.day, "ddd d MMM");
    let time = (
        time,
        TextStyle::new(t.font.normal).weight(CLOCK_WEIGHT).center(),
        ui.pal.on_surface,
    );
    let date = (
        date.replace('.', ""),
        TextStyle::new(t.font.small).weight(500.0).center(),
        ui.pal.on_surface_variant,
    );
    if Pieces::of(ui.config) == Some(Pieces::Islands) {
        [date, time]
    } else {
        [time, date]
    }
}

fn two_line_clock_length(ui: &mut Ui) -> f32 {
    let mut longest: f32 = 0.0;
    for (text, style, _) in two_lines(ui) {
        // As wide whatever the digits, so nothing moves as time goes by.
        let widest: String = text
            .chars()
            .map(|c| if c.is_ascii_digit() { '0' } else { c })
            .collect();
        longest = longest.max(ui.p.measure(&widest, style).0);
    }
    // Slack: text laid out at exactly its width gets ellipsised.
    longest + 6.0 + ui.t.padding.small * 2.0
}

fn two_line_clock(ui: &mut Ui, rect: Rect) {
    let on = ui.pal.on_surface;
    ui.button(rect, ui.t.rounding.medium, on, Action::ToggleDashboard);
    let lines = two_lines(ui);
    let heights = lines.each_ref().map(|(_, style, _)| style.size * 1.3);
    let mut y = rect.center().1 - (heights[0] + heights[1]) / 2.0;
    for ((text, style, colour), h) in lines.into_iter().zip(heights) {
        ui.p.text(&text, Rect::new(rect.x, y, rect.w, h), style, colour);
        y += h;
    }
}

#[derive(Clone, Copy)]
enum Status {
    Lock,
    Audio,
    Microphone,
    KbLayout,
    Network,
    Bluetooth,
    Battery,
    Notifications,
}

fn statuses(ui: &Ui) -> Vec<Status> {
    ui.config
        .bar
        .status_icons
        .iter()
        .filter(|e| e.enabled)
        .filter_map(|e| {
            Some(match e.id.as_str() {
                "lockStatus" if ui.state.caps_lock || ui.state.num_lock => Status::Lock,
                "audio" => Status::Audio,
                "microphone" => Status::Microphone,
                "kbLayout" if ui.state.keyboard.code().is_some() => Status::KbLayout,
                "network" => Status::Network,
                "bluetooth" if ui.state.bluetooth.is_some() => Status::Bluetooth,
                "battery" if ui.state.battery.is_some() => Status::Battery,
                "notifications" if ui.config.notifications.enabled => Status::Notifications,
                _ => return None,
            })
        })
        .collect()
}

/// Height of one status row; the battery capsule is taller.
fn status_row(t: &crate::tokens::Tokens, status: Status, along: Along, keyboard_w: f32) -> f32 {
    match (status, along) {
        // Standing: the capsule with the percentage under it.
        (Status::Battery, Along::Vertical) => {
            t.icon.small * 1.1 + t.spacing.extra_small + t.font.small * 1.3
        }
        // Lying down: the capsule, its terminal, then the percentage.
        (Status::Battery, Along::Horizontal) => {
            t.icon.small * 1.1 + 3.0 + t.spacing.extra_small * 2.0 + t.font.small * 1.7
        }
        (Status::KbLayout, Along::Horizontal) => {
            t.icon.small.max(keyboard_w + t.padding.small) + t.spacing.small
        }
        _ => t.icon.small + t.spacing.small,
    }
}

fn keyboard_style(t: &crate::tokens::Tokens, code: &str) -> TextStyle {
    let size = if code.len() > 2 {
        t.font.small * 0.95
    } else {
        t.font.smaller
    };
    TextStyle::new(size).weight(700.0).center()
}

fn keyboard_width(ui: &mut Ui) -> f32 {
    let code = ui.state.keyboard.code().unwrap_or_default();
    let (w, _) = ui.p.measure(code, keyboard_style(ui.t, code));
    w
}

fn status_height(ui: &Ui, along: Along, keyboard_w: f32) -> f32 {
    let t = ui.t;
    let shown = statuses(ui);
    // With nothing to show, the group takes no place.
    if shown.is_empty() {
        return 0.0;
    }
    let rows: f32 = shown
        .iter()
        .map(|&s| status_row(t, s, along, keyboard_w))
        .sum();
    rows.max(t.icon.small) + t.padding.medium * 2.0
}

pub fn network_icon(network: Option<Network>) -> char {
    match network {
        Some(Network::Ethernet) => icons::LAN,
        Some(Network::Wifi { bars, .. }) => match bars {
            0 => icons::SIGNAL_WIFI_0_BAR,
            1 => icons::NETWORK_WIFI_1_BAR,
            2 => icons::NETWORK_WIFI_2_BAR,
            3 => icons::NETWORK_WIFI_3_BAR,
            _ => icons::SIGNAL_WIFI_4_BAR,
        },
        Some(Network::Offline) | None => icons::WIFI_OFF,
    }
}

pub fn volume_icon(percent: f32, muted: bool) -> char {
    if muted {
        icons::VOLUME_OFF
    } else if percent >= 0.5 {
        icons::VOLUME_UP
    } else if percent > 0.0 {
        icons::VOLUME_DOWN
    } else {
        icons::VOLUME_MUTE
    }
}

/// A lightning bolt in a unit square, standing.
const BOLT: [(f32, f32); 6] = [
    (0.62, 0.0),
    (0.08, 0.58),
    (0.46, 0.58),
    (0.38, 1.0),
    (0.92, 0.40),
    (0.54, 0.40),
];

/// The battery as a capsule of liquid: standing on a vertical bar, with the
/// percentage under it; lying down on a horizontal one, with the percentage
/// beside it.
fn battery_capsule(ui: &mut Ui, area: Rect, percent: u8, charging: bool, along: Along) {
    let t = *ui.t;
    let pal = *ui.pal;
    let (a, b) = accents(ui);
    let low = percent <= 15 && !charging;
    let (from, to) = if low { (pal.error, pal.error) } else { (b, a) };
    let long = t.icon.small * 1.1;
    let thick = long * 0.58;
    let standing = along == Along::Vertical;
    let (cx, cy) = area.center();
    let (body, nub) = if standing {
        let body = Rect::new(
            cx - thick / 2.0,
            area.y + t.spacing.extra_small,
            thick,
            long,
        );
        let nub = Rect::new(cx - thick * 0.2, body.y - 2.5, thick * 0.4, 3.0);
        (body, nub)
    } else {
        let body = Rect::new(
            area.x + t.spacing.extra_small,
            cy - thick / 2.0,
            long,
            thick,
        );
        let nub = Rect::new(body.right() - 0.5, cy - thick * 0.2, 3.0, thick * 0.4);
        (body, nub)
    };
    // Terminal nub, shell, then the liquid.
    ui.p.rect(nub, 1.5, pal.outline);
    ui.p.rect(body, thick * 0.3, pal.surface_container_highest);
    let inner = body.inset(2.5);
    let fill = f32::from(percent.min(100)) / 100.0;
    let level = if standing { inner.h } else { inner.w } * fill;
    // The charger just plugged in or out: a few seconds of animation.
    let plug = crate::modules::battery::plug_phase(ui.state, ui.now);
    if let Some((plugged, t)) = plug {
        let fade = (1.0 - t).powf(0.6);
        let colour = if plugged { a } else { pal.outline };
        ui.p.glow(
            body,
            thick * 0.3,
            colour.with_alpha(0.55 * fade),
            6.0 + 4.0 * fade,
        );
    }
    if level > 0.5 {
        // Filling up from the bottom, or from the left.
        let liquid = if standing {
            Rect::new(inner.x, inner.bottom() - level, inner.w, level)
        } else {
            Rect::new(inner.x, inner.y, level, inner.h)
        };
        let radius = (inner.w.min(inner.h) * 0.3).min(level / 2.0);
        ui.p.rect_gradient(liquid, radius, from, to);
        // Plugged in: light runs along the liquid, twice.
        if let Some((true, t)) = plug {
            let run = (t * 2.0).fract();
            let clear = Color::rgba(1.0, 1.0, 1.0, 0.0);
            let light = Color::rgba(1.0, 1.0, 1.0, 0.55 * (1.0 - t));
            ui.p.clip(liquid);
            if standing {
                let band = inner.h * 0.35;
                let top = inner.bottom() - run * (inner.h + band);
                ui.p.rect_vgradient(Rect::new(inner.x, top, inner.w, band), 0.0, clear, light);
            } else {
                let band = inner.w * 0.35;
                let left = inner.x - band + run * (inner.w + band);
                ui.p.rect_gradient(Rect::new(left, inner.y, band, inner.h), 0.0, clear, light);
            }
            ui.p.unclip();
        }
    }
    // The bolt: beats in when plugged in, shrinks away when plugged out.
    let bolt = match plug {
        Some((true, t)) => Some(1.0 + 0.3 * (-((t - 0.08) * 14.0).powi(2)).exp()),
        Some((false, t)) => Some((1.0 - t * 3.0).max(0.0)),
        None => charging.then_some(1.0),
    };
    if let Some(scale) = bolt.filter(|s| *s > 0.01) {
        let (lx, ly) = body.center();
        // A small bolt lying along the battery, inside it, as light or dark
        // as what is under it asks.
        let tall = thick * 1.02 * scale;
        let points = BOLT.map(|(x, y)| {
            let (x, y) = ((x - 0.5) * tall * 0.72, (y - 0.5) * tall * 1.25);
            if standing {
                (lx + x, ly + y)
            } else {
                (lx + y, ly - x)
            }
        });
        // Dark on bright liquid, white on dark; where there is little
        // liquid, as the text.
        let light = 0.2126 * (from.r + to.r) + 0.7152 * (from.g + to.g) + 0.0722 * (from.b + to.b);
        let ink = if fill <= 0.5 {
            pal.on_surface
        } else if light > 0.9 {
            Color::rgba(0.06, 0.06, 0.07, 1.0)
        } else {
            Color::rgba(1.0, 1.0, 1.0, 1.0)
        };
        ui.p.shape(&points, ink, ink, None);
    }
    let label = if standing {
        Rect::new(area.x, body.bottom() + 2.0, area.w, t.font.small * 1.3)
    } else {
        let x = nub.right() + t.spacing.extra_small;
        Rect::new(x, area.y, (area.right() - x).max(0.0), area.h)
    };
    ui.p.text(
        &percent.to_string(),
        label,
        TextStyle::new(t.font.small * 0.85).weight(700.0).center(),
        if low { pal.error } else { pal.on_surface },
    );
}

fn status_icons(ui: &mut Ui, rect: Rect, state: &mut BarState, along: Along, keyboard_w: f32) {
    let t = *ui.t;
    let pal = *ui.pal;
    let (a, _) = accents(ui);
    ui.p.rect(rect, t.full, ui.layer);
    let mut pos = along.span(rect).0 + t.padding.medium;
    state.status_area = Some(rect);
    for status in statuses(ui) {
        let len = status_row(&t, status, along, keyboard_w);
        let (cell, cx, cy) = match along {
            Along::Vertical => (
                Rect::new(rect.x, pos, rect.w, len),
                rect.center().0,
                pos + len / 2.0,
            ),
            Along::Horizontal => (
                Rect::new(pos, rect.y, len, rect.h),
                pos + len / 2.0,
                rect.center().1,
            ),
        };
        if !matches!(status, Status::Notifications) {
            ui.state_layer(cell, t.full, pal.primary);
        }
        match status {
            Status::Lock => {
                if ui.state.caps_lock {
                    ui.p.icon(icons::KEYBOARD_CAPSLOCK, cx, cy, t.icon.small, 1.0, a);
                } else {
                    ui.p.text(
                        "123",
                        cell,
                        TextStyle::new(t.icon.small * 0.52).weight(700.).center(),
                        a,
                    );
                }
            }
            Status::Audio => {
                let (percent, muted) = ui
                    .state
                    .volume
                    .map_or((0.0, true), |v| (f32::from(v.percent) / 100.0, v.muted));
                ui.p.icon(volume_icon(percent, muted), cx, cy, t.icon.small, 1.0, a);
                state.audio = Some(cell);
                ui.click(cell, Action::ToggleBarMixer);
            }
            Status::Microphone => {
                ui.p.icon(icons::MIC, cx, cy, t.icon.small, 1.0, a);
                ui.click(cell, Action::OpenSoundSettings);
            }
            Status::KbLayout => {
                let code = ui.state.keyboard.code().unwrap_or_default();
                let slot = match along {
                    Along::Vertical => cell,
                    Along::Horizontal => {
                        Rect::new(cell.x, cell.y, cell.w - t.spacing.small, cell.h)
                    }
                };
                ui.p.text(code, slot, keyboard_style(&t, code), a);
                // The languages come out beside it.
                state.keyboard = Some(cell);
                ui.click(cell, Action::ToggleKeyboard);
            }
            Status::Network => {
                let online = !matches!(ui.state.network, Some(Network::Offline) | None);
                let colour = if online { a } else { pal.outline };
                let icon = network_icon(ui.state.network);
                ui.p.icon(icon, cx, cy, t.icon.small, 1.0, colour);
                // The Wi-Fi panel comes out beside it.
                state.network = Some(cell);
                ui.click(cell, Action::ToggleWifi);
            }
            Status::Bluetooth => {
                let (icon, colour) = if ui.state.bluetooth == Some(true) {
                    (icons::BLUETOOTH, a)
                } else {
                    (icons::BLUETOOTH_DISABLED, pal.outline)
                };
                ui.p.icon(icon, cx, cy, t.icon.small, 1.0, colour);
                // The Bluetooth panel comes out beside it.
                state.bluetooth = Some(cell);
                ui.click(cell, Action::ToggleBluetooth);
            }
            Status::Battery => {
                if let Some(battery) = ui.state.battery {
                    battery_capsule(ui, cell, battery.percent, battery.charging, along);
                    state.battery = Some(cell);
                    ui.click(cell, Action::ToggleBattery);
                }
            }
            Status::Notifications => {
                state.notifications = Some(cell);
                bell(ui, cell, a);
            }
        }
        pos += len;
    }
}

/// The user's picture in a gradient ring, brighter under the pointer.
pub fn avatar(
    ui: &mut Ui,
    shape: Rect,
    picture: &norbanner_shell::icons::IconImage,
    (a, b): (Color, Color),
    hovered: bool,
) {
    let side = shape.w;
    ui.p.glow(
        shape,
        side / 2.0,
        a.with_alpha(if hovered { 0.75 } else { 0.2 }),
        if hovered { 12.0 } else { 5.0 },
    );
    ui.p.rect_gradient(shape, side / 2.0, a, b);
    let inner = shape.inset((side * 0.07).max(2.0));
    ui.p.image(
        crate::state::image_key("avatar"),
        picture,
        inner,
        inner.w / 2.0,
    );
}

/// The power button: the user's picture in a ring, or, without
/// one, a dark well with the power symbol drawn in. The pointer over it
/// opens the control centre beside it; a click keeps it open.
pub fn power_button(ui: &mut Ui, rect: Rect) {
    let pal = *ui.pal;
    let (a, b) = accents(ui);
    let hovered = ui.hovered(rect);
    ui.click(rect, Action::ToggleSession);
    let side = rect.w.min(rect.h) * 0.9;
    let shape = rect.centered(side, side);
    let (cx, cy) = shape.center();
    // A plugin's frame takes the place of the ring.
    let framed = ui.state.frames.avatar();
    let round = crate::places::round(rect);
    if let Some(picture) = ui.state.avatar.clone() {
        if framed {
            let key = crate::state::image_key("avatar");
            let corners = ui.state.frames.corners(round.w);
            ui.p.image(key, &picture, round, corners);
            return;
        }
        avatar(ui, shape, &picture, (a, b), hovered);
        return;
    }
    // A gradient ring around a dark well; under the pointer the well turns
    // to the error colour, warning that this ends the session.
    let (inner, ink, ink2) = if hovered {
        ui.p.glow(shape, side / 2.0, pal.error, 10.0);
        (pal.error_container, pal.error, pal.error)
    } else {
        (pal.surface_container_high, a, b)
    };
    if framed {
        ui.p.rect(round, ui.state.frames.corners(round.w), inner);
    } else {
        ui.p.rect_gradient(shape, side / 2.0, a, b);
        ui.p.circle(cx, cy, side / 2.0 - 2.5, inner);
    }
    // The power symbol, drawn: an open ring and a stem through its gap.
    let r = side * 0.24;
    let stroke = (side * 0.075).max(2.0);
    let gap = 0.75;
    ui.p.arc(
        cx,
        cy,
        r,
        gap,
        std::f32::consts::TAU - gap * 2.0,
        stroke,
        ink,
    );
    ui.p.rect(
        Rect::new(cx - stroke / 2.0, cy - r * 1.3, stroke, r * 1.1),
        stroke / 2.0,
        ink2,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(id: &str, pinned: bool) -> crate::state::DesktopApp {
        crate::state::DesktopApp {
            app_id: id.into(),
            windows: vec![1],
            pinned,
            ..Default::default()
        }
    }

    fn taskbar_fixture() -> (
        Vec<Vec<crate::state::DesktopApp>>,
        Vec<crate::state::PinnedApp>,
    ) {
        (
            vec![
                vec![app("pinned", true), app("first", false)],
                vec![app("second", false)],
            ],
            vec![crate::state::PinnedApp {
                id: "pinned".into(),
                desktop: 0,
                windows: vec![1],
                ..Default::default()
            }],
        )
    }

    #[test]
    fn desktop_switcher_hit_area_fits_the_pill_and_minimum_target() {
        for (pill, gap) in [(12.0, 4.0), (28.0, 4.0)] {
            let hit_length = desktop_hit_length(pill, gap);
            assert!(hit_length >= MIN_DESKTOP_HIT_LENGTH);
            assert!(hit_length >= pill + gap);
        }
    }

    #[test]
    fn sideways_pill_only_reserves_the_dot_and_gap_on_side_bars() {
        let mut c = norbanner_config::Config::default();
        let t = crate::tokens::Tokens::new(&c);
        let normal = desktop_metrics(&t, 4, &c.bar, Along::Vertical);
        c.bar.horizontal_desktop_pill = true;
        let compact = desktop_metrics(&t, 4, &c.bar, Along::Vertical);
        assert_eq!(compact.hit_len, compact.dot + 8.);
        assert!(compact.hit_len < normal.hit_len);
        assert!(compact.add_hit >= compact.dot * 1.4);
        let top = desktop_metrics(&t, 4, &c.bar, Along::Horizontal);
        assert_eq!(top.hit_len, desktop_hit_length(top.active_len, 4.));
        assert_eq!(normal.hit_len, desktop_hit_length(normal.active_len, 8.));
        assert!(normal.hit_len > top.hit_len);
    }

    #[test]
    fn a_missed_switch_frame_keeps_the_grouped_selector_and_gnome_pill_on_wall_time() {
        let settings = Workspaces::default();
        let mut state = BarState::default();
        let start = Instant::now();
        state.desktop_position(0, 0.6, start);
        state.selector_position(Some(0.), &settings, false, 0.6, start);
        state.desktop_position(3, 0.6, start);
        assert_eq!(
            state.selector_position(None, &settings, true, 0.6, start),
            None
        );
        assert_eq!(
            state.selector_position(Some(400.), &settings, true, 0.6, start),
            Some(0.)
        );

        let after_stall = start + std::time::Duration::from_millis(75);
        let app = state
            .selector_position(Some(400.), &settings, true, 0.6, after_stall)
            .unwrap();
        let desktop = state.desktop_position(3, 0.6, after_stall);
        assert!(app > 100. && app < 400., "app={app}");
        assert!(desktop > 1.2 && desktop < 3., "desktop={desktop}");
        let settled = start + std::time::Duration::from_millis(210);
        assert!(!state.animating(settled));
        assert_eq!(state.desktop_position(3, 0.6, settled), 3.);
        assert_eq!(
            state.selector_position(Some(400.), &settings, false, 0.6, settled),
            Some(400.)
        );
    }

    #[test]
    fn workspace_slide_spreads_travel_across_frames_at_max_performance() {
        let settings = Workspaces {
            app_display: norbanner_config::WorkspaceAppDisplay::Pills,
            ..Default::default()
        };
        let mut state = BarState::default();
        let start = Instant::now();
        let mut position = |at, now| {
            state
                .selector_position(Some(at), &settings, false, 0.6, now)
                .unwrap()
        };
        assert_eq!(position(0., start), 0.);
        let mut previous = position(400., start);
        let mut peak = 0_f32;
        for frame in 1..=13 {
            let now = start + std::time::Duration::from_secs_f32(frame as f32 / 60.);
            let next = position(400., now);
            assert!((next - previous).abs() < 400. * 0.16);
            peak = peak.max(next);
            previous = next;
        }
        assert!(peak > 400. && peak < 416.);
        assert_eq!(previous, 400.);
    }

    #[test]
    fn workspace_pills_skip_intermediate_groups_and_bridge_a_focus_gap() {
        let mut settings = Workspaces {
            app_display: norbanner_config::WorkspaceAppDisplay::Pills,
            ..Default::default()
        };
        let mut state = BarState::default();
        let start = Instant::now();
        state.update_pills(4, 0, 1., start);
        state.selector_position(Some(20.), &settings, false, 1., start);
        state.update_pills(4, 3, 1., start);
        assert_eq!(
            state.selector_position(None, &settings, true, 1., start),
            None
        );
        let focus = start + std::time::Duration::from_millis(32);
        assert_eq!(
            state.selector_position(Some(420.), &settings, false, 1., focus),
            Some(20.)
        );
        let mid = start + std::time::Duration::from_millis(100);
        assert_eq!(state.pill_tints[1].value(mid), 0.);
        assert_eq!(state.pill_tints[2].value(mid), 0.);
        let tint = state.pill_tints[3].value(mid);
        assert!(tint > 0. && tint < 1.);
        let pos = state
            .selector_position(Some(420.), &settings, false, 1., mid)
            .unwrap();
        assert!(pos > 20. && pos < 420.);
        state.update_pills(4, 0, 1., mid);
        assert_eq!(state.pill_tints[3].value(mid), tint);
        assert_eq!(
            state.selector_position(Some(20.), &settings, true, 1., mid),
            Some(pos)
        );
        settings.switch_animation = false;
        state.update_pills(4, 3, 0., mid);
        assert_eq!(
            state.selector_position(Some(420.), &settings, true, 1., mid),
            Some(420.)
        );
        assert!(!state.animating(mid));
        assert_eq!(
            state.selector_position(None, &settings, false, 1., mid),
            None
        );
        assert!(state.selector.is_none());
    }

    #[test]
    fn desktop_pill_moves_evenly_on_an_empty_bar_at_max_performance() {
        let mut state = BarState::default();
        let start = Instant::now();
        state.desktop_position(0, 0.6, start);
        state.desktop_position(3, 0.6, start);
        let mut previous = 0.0;
        for frame in 1..=11 {
            let now = start + std::time::Duration::from_secs_f32(frame as f32 / 60.0);
            let position = state.desktop_position(3, 0.6, now);
            assert!(position > previous && position - previous < 0.75);
            previous = position;
        }
        assert_eq!(previous, 3.0);
    }

    #[test]
    fn desktop_pill_crosses_the_intervening_slots_and_reverses_without_a_jump() {
        let mut state = BarState::default();
        let start = Instant::now();
        state.desktop_position(0, 1.0, start);
        state.desktop_position(3, 1.0, start);

        let halfway = start + std::time::Duration::from_millis(100);
        let position = state.desktop_position(3, 1.0, halfway);
        assert!(position > 1.0 && position < 3.0);
        assert_eq!(state.desktop_position(0, 1.0, halfway), position);
        assert_eq!(state.desktop_position(0, 0.0, halfway), 0.0);
    }

    #[test]
    fn the_desktop_label_uses_the_configured_title() {
        assert_eq!(desktop_label("My PC"), "My PC");
        assert_eq!(desktop_label("  Mi escritorio  "), "Mi escritorio");
        // Blank leaves the bar with Norbanner's own name, never empty.
        assert_eq!(desktop_label(""), norbanner_config::DEFAULT_BAR_TITLE);
        assert_eq!(desktop_label("   "), norbanner_config::DEFAULT_BAR_TITLE);
    }

    #[test]
    fn the_middle_zone_stays_in_the_middle_while_it_fits() {
        // Room on both sides: the very middle.
        assert_eq!(
            zone_starts(10.0, 1000.0, [100.0, 200.0, 300.0], 8.0, true),
            [10.0, 410.0, 710.0]
        );
        // The end is long: moved just clear of it, and the other way round.
        assert_eq!(
            zone_starts(0.0, 1000.0, [100.0, 400.0, 400.0], 8.0, true)[1],
            192.0
        );
        assert_eq!(
            zone_starts(0.0, 1000.0, [400.0, 400.0, 100.0], 8.0, true)[1],
            408.0
        );
        // Nothing at the sides takes no room.
        assert_eq!(
            zone_starts(0.0, 500.0, [0.0, 500.0, 0.0], 8.0, true),
            [0.0, 0.0, 500.0]
        );
    }

    #[test]
    fn nothing_is_left_empty_at_the_start_unless_centred() {
        assert_eq!(
            zone_starts(10.0, 1000.0, [200.0, 100.0, 300.0], 8.0, false),
            [10.0, 218.0, 710.0]
        );
        // With no apps shown the next ones are first.
        assert_eq!(
            zone_starts(10.0, 1000.0, [0.0, 100.0, 300.0], 8.0, false)[1],
            10.0
        );
    }

    #[test]
    fn every_item_has_its_zone_in_the_looks_without_a_frame() {
        use Zone::{Apps, End, Info};
        for style in [Pieces::Islands, Pieces::Glass, Pieces::Dock] {
            assert_eq!(style.zone(Entry::Logo), Some(Apps));
            assert_eq!(style.zone(Entry::Workspaces), Some(Apps));
            assert_eq!(style.zone(Entry::Weather), Some(Info));
            assert_eq!(style.zone(Entry::Clock), Some(End));
            assert_eq!(style.zone(Entry::Spacer), None);
        }
        assert_eq!(Pieces::Float.zone(Entry::Workspaces), Some(Apps));
        assert_eq!(Pieces::Float.zone(Entry::Music), Some(End));
        // Every one the settings know has its drawing.
        for name in norbanner_config::Bar::FRAMELESS {
            let mut config = Config::default();
            config.bar.style = name.into();
            assert!(Pieces::of(&config).is_some(), "{name}");
        }
        assert!(Pieces::of(&Config::default()).is_none());
    }

    #[test]
    fn the_marks_are_on_the_side_of_the_edge_without_a_frame() {
        let rect = Rect::new(100.0, 1028.0, 300.0, 44.0);
        let mut config = Config::default();
        config.bar.side = Side::Bottom;
        let y = |config: &Config| mark(config, rect, Along::Horizontal, 200.0, 5.0).y;
        // In the frame, as always.
        assert_eq!(y(&config), 1029.5);
        config.bar.style = "dock".into();
        assert_eq!(y(&config), 1067.5);
        config.bar.style = "gnome".into();
        config.bar.side = Side::Top;
        assert_eq!(y(&config), 1067.5);
        config.bar.style = "dock".into();
        config.bar.side = Side::Top;
        assert_eq!(y(&config), 1029.5);
    }

    #[test]
    fn gnome_zones_split_top_bar_and_bottom_dock_and_follow_switcher_placement() {
        let entries = [
            Entry::Logo,
            Entry::Workspaces,
            Entry::Desktops,
            Entry::Spacer,
            Entry::ActiveWindow,
            Entry::Music,
            Entry::Clock,
            Entry::StatusIcons,
            Entry::Power,
        ];
        let (left, has_clock, right) = gnome_top_zones(&entries, DesktopsPlacement::TopBar);
        assert_eq!(left, vec![Entry::Logo, Entry::Desktops, Entry::ActiveWindow]);
        assert!(has_clock);
        assert_eq!(right, vec![Entry::Music, Entry::StatusIcons, Entry::Power]);
        assert_eq!(
            gnome_dock_entries(&entries, DesktopsPlacement::TopBar),
            vec![Entry::Workspaces]
        );

        let (left, _, _) = gnome_top_zones(&entries, DesktopsPlacement::Dock);
        assert_eq!(left, vec![Entry::Logo, Entry::ActiveWindow]);
        assert_eq!(
            gnome_dock_entries(&entries, DesktopsPlacement::Dock),
            vec![Entry::Workspaces, Entry::Desktops]
        );
    }

    #[test]
    fn gnome_dock_geometry_supports_island_notch_and_pill_corners() {
        let t = tokens();
        let mut cfg = Config::default();
        cfg.bar.style = "gnome".into();
        cfg.bar.gnome_dock_shape = GnomeDockShape::Island;
        cfg.bar.gnome_dock_corners = GnomeDockCorners::Rounded;
        let r_island = gnome_dock_radius(&t, &cfg, 44.0);
        let (pane, vis, _) = gnome_dock_geometry(
            1920.0,
            1080.0,
            52.0,
            44.0,
            200.0,
            4.0,
            r_island,
            GnomeDockShape::Island,
            8.0,
            1.0,
        );
        assert_eq!(pane.w, 208.0);
        assert_eq!(pane.x, (1920.0 - 208.0) / 2.0);
        assert_eq!(pane.bottom(), 1072.0);
        assert_eq!(pane, vis);

        let (flush_pane, flush_vis, _) = gnome_dock_geometry(
            1920.0,
            1080.0,
            44.0,
            44.0,
            200.0,
            4.0,
            r_island,
            GnomeDockShape::Island,
            0.0,
            1.0,
        );
        assert_eq!(flush_pane.bottom(), 1080.0);
        assert_eq!(flush_pane, flush_vis);

        cfg.bar.gnome_dock_shape = GnomeDockShape::Notch;
        cfg.bar.gnome_dock_corners = GnomeDockCorners::Pill;
        assert_eq!(gnome_dock_radius(&t, &cfg, 44.0), 22.0);
        let (notch_pane, notch_vis, _) = gnome_dock_geometry(
            1920.0,
            1080.0,
            52.0,
            44.0,
            200.0,
            4.0,
            22.0,
            GnomeDockShape::Notch,
            0.0,
            1.0,
        );
        assert!(notch_pane.bottom() > 1080.0);
        assert_eq!(notch_vis.bottom(), 1080.0);
    }

    #[test]
    fn many_windows_fit_the_badge() {
        assert_eq!(count_label(2), "2");
        assert_eq!(count_label(9), "9");
        assert_eq!(count_label(23), "9+");
    }

    #[test]
    fn the_axis_follows_the_bar_shape() {
        let tall = Rect::new(0.0, 0.0, 40.0, 800.0);
        let wide = Rect::new(0.0, 0.0, 800.0, 40.0);
        assert!(matches!(Along::of(tall), Along::Vertical));
        assert!(matches!(Along::of(wide), Along::Horizontal));
        assert_eq!(Along::Vertical.span(tall), (0.0, 800.0));
        assert_eq!(Along::Horizontal.span(wide), (0.0, 800.0));
    }

    #[test]
    fn plus_buttons_release_their_slots_independently() {
        let mut c = norbanner_config::Config::default();
        let t = crate::tokens::Tokens::new(&c);
        assert_eq!(folder_slots(&c.bar), 1);
        c.bar.show_add_folder = false;
        assert_eq!(folder_slots(&c.bar), 0);
        c.bar.folders.push(Default::default());
        assert_eq!(folder_slots(&c.bar), 1);
        assert!(desktop_metrics(&t, 2, &c.bar, Along::Vertical).add_hit > 0.);
        assert_eq!(desktop_metrics(&t, 20, &c.bar, Along::Vertical).add_hit, 0.);
        c.bar.show_add_desktop = false;
        assert_eq!(desktop_metrics(&t, 2, &c.bar, Along::Vertical).add_hit, 0.);
    }

    #[test]
    fn title_reappears_only_when_the_selected_policy_fits() {
        use ActiveWindowOverflow::{Hide, Truncate};
        for mode in [Truncate, Hide] {
            assert_eq!(title_length(mode, 120., 10.), 0.);
            assert_eq!(title_length(mode, 120., 120.), 120.);
            assert_eq!(title_length(mode, 120., 250.), 120.);
        }
        assert_eq!(title_length(Truncate, 120., 70.), 70.);
        assert_eq!(title_length(Hide, 120., 70.), 0.);
    }

    #[test]
    fn fit_levels_keep_tray_and_reduce_optional_content() {
        let levels = Fit::levels(3);
        assert_eq!(levels.len(), 5);
        assert_eq!((levels[0].max_tiles, levels[0].no_weekday), (3, false));
        assert_eq!((levels[1].max_tiles, levels[1].no_weekday), (3, true));
        assert_eq!(
            levels.iter().map(|fit| fit.max_tiles).collect::<Vec<_>>(),
            vec![3, 3, 2, 1, 0]
        );
    }

    #[test]
    fn disabling_inactive_app_dimming_keeps_all_tiles_fully_opaque() {
        assert_eq!(taskbar_app_opacity(false, false, false, false), 1.0);
        assert_eq!(taskbar_app_opacity(false, true, false, false), 1.0);
    }

    #[test]
    fn inactive_app_dimming_preserves_existing_opacity_levels() {
        assert_eq!(taskbar_app_opacity(true, false, false, false), 0.65);
        assert_eq!(taskbar_app_opacity(true, true, false, false), 0.5);
        assert_eq!(taskbar_app_opacity(true, true, false, true), 1.0);
        assert_eq!(taskbar_app_opacity(true, true, true, false), 1.0);
    }

    #[test]
    fn edge_dot_is_centered_on_the_active_bar_in_both_orientations() {
        let island = Rect::new(8.0, 20.0, 56.0, 200.0);
        let tile = Rect::new(16.0, 40.0, 40.0, 40.0);
        for axis in [Along::Horizontal, Along::Vertical] {
            let bar = edge_marker(&Config::default(), axis, island, tile, 20.0);
            let dot = edge_marker(&Config::default(), axis, island, tile, APP_MARKER_THICKNESS);
            assert_eq!(dot.center(), bar.center());
            assert_eq!(dot.w, dot.h);
            assert_eq!(dot.w, axis.cross(bar).1);
        }
    }

    #[test]
    fn active_bar_replaces_only_the_edge_dot() {
        let tile = app("app", false);
        let mut settings = Workspaces {
            show_open_indicators: false,
            open_indicator_style: OpenIndicatorStyle::Corner,
            ..Workspaces::default()
        };
        assert_eq!(open_app_dot(&settings, &tile, 0, 0, false), None);
        settings.show_open_indicators = true;
        assert_eq!(
            open_app_dot(&settings, &tile, 0, 0, true),
            Some(OpenIndicatorStyle::Corner)
        );
        settings.open_indicator_style = OpenIndicatorStyle::Edge;
        assert_eq!(open_app_dot(&settings, &tile, 0, 0, true), None);
        assert_eq!(
            open_app_dot(&settings, &tile, 0, 0, false),
            Some(OpenIndicatorStyle::Edge)
        );
    }

    #[test]
    fn neutral_markers_follow_foreground_brightness_without_a_tint() {
        let light = neutral_marker(Color::from_u32(0xffe6f4));
        let dark = neutral_marker(Color::from_u32(0x132344));
        assert!(light.r > dark.r);
        for color in [light, dark] {
            assert_eq!(color.r, color.g);
            assert_eq!(color.g, color.b);
        }
    }

    #[test]
    fn open_indicator_scope_selects_current_or_all_workspaces() {
        for pinned in [false, true] {
            let mut tile = app("shortcut-alias", pinned);
            tile.windows = vec![42, 43];
            for style in [OpenIndicatorStyle::Corner, OpenIndicatorStyle::Edge] {
                let mut settings = Workspaces {
                    show_open_indicators: true,
                    open_indicator_style: style,
                    ..Default::default()
                };
                assert_eq!(open_app_dot(&settings, &tile, 1, 1, false), Some(style));
                assert_eq!(open_app_dot(&settings, &tile, 0, 1, false), None);
                settings.open_indicator_scope = WorkspaceIndicatorScope::All;
                assert_eq!(open_app_dot(&settings, &tile, 0, 1, false), Some(style));
                let mut closed = tile.clone();
                closed.windows.clear();
                assert_eq!(open_app_dot(&settings, &closed, 1, 1, false), None);
            }
        }
    }

    #[test]
    fn monitor_filter_keeps_pins_and_shortcuts_in_sync_with_overflow() {
        let mut config = norbanner_config::Config::default();
        let mut local = app("local", false);
        local.windows = vec![2];
        let state = crate::state::SystemState {
            monitors: vec![(10, 1), (20, 2)],
            window_monitors: [(1, 20), (2, 10)].into(),
            pinned_apps: vec![crate::state::PinnedApp {
                id: "pin".into(),
                desktop: 1,
                windows: vec![1],
                ..Default::default()
            }],
            desktop_apps: vec![vec![local, app("remote", false)], vec![app("pin", true)]],
            ..Default::default()
        };
        for separate in [true, false] {
            config.bar.workspaces.per_monitor = separate;
            let pins = state.bar_pins(&config, 10);
            let apps = state.bar_apps(&config, 10);
            let (desktop, pin) =
                numbered_app(&pins, &apps, 0, 0).expect("first shortcut is the pin");
            assert_eq!(pin.windows.is_empty(), separate);
            assert_eq!(
                pin.action(desktop),
                Action::ActivateApp {
                    desktop: 1,
                    windows: vec![1]
                }
            );
            assert_eq!(
                numbered_app(&pins, &apps, 0, 1)
                    .expect("second shortcut is the local app")
                    .1
                    .app_id,
                "local"
            );
            let sections = taskbar_sections_from(
                &apps,
                &pins,
                0,
                norbanner_config::WorkspaceAppDisplay::Grouped,
                true,
            );
            let hidden = apps_hidden(&sections, Fit::levels(1)[0]);
            assert_eq!(
                hidden,
                numbered_app(&pins, &apps, 0, 2)
                    .into_iter()
                    .collect::<Vec<_>>()
            );
            assert_eq!(hidden.len(), usize::from(!separate));
            if !separate {
                assert_eq!(apps, state.bar_apps(&config, 20));
                assert_eq!(hidden[0].1.app_id, "remote");
            }
        }
    }

    #[test]
    fn shortcuts_follow_pins_then_current_apps_without_duplicates() {
        let (desktops, pins) = taskbar_fixture();
        for (current, name) in [(0, "first"), (1, "second")] {
            assert!(
                numbered_app(&pins, &desktops, current, 0)
                    .is_some_and(|(desk, app)| desk == 0 && app.app_id == "pinned")
            );
            assert!(
                numbered_app(&pins, &desktops, current, 1)
                    .is_some_and(|(desk, app)| desk == current && app.app_id == name)
            );
            assert!(numbered_app(&pins, &desktops, current, 2).is_none());
        }
    }

    #[test]
    fn divider_needs_visible_apps_on_both_sides() {
        let cells = Cells {
            side: 32.,
            gap: 2.,
            pad: 6.,
        };
        let group = [(0, app("pinned", true)), (0, app("running", false))];
        let mut fit = Fit {
            max_tiles: 2,
            no_weekday: false,
        };
        assert_eq!(pill_layout(cells, &group, fit, 0.), (72., None));
        assert_eq!(pill_layout(cells, &group, fit, 8.), (80., Some(1)));
        assert_eq!(pill_layout(cells, &group[1..], fit, 8.), (38., None));
        fit.max_tiles = 1;
        assert_eq!(pill_layout(cells, &group, fit, 8.), (38., None));
        assert_eq!(pill_layout(cells, &[], fit, 8.), (32., None));
    }

    #[test]
    fn pills_keep_empty_desktops_and_other_instances_of_a_pinned_app() {
        let (mut apps, mut pins) = taskbar_fixture();
        apps[1].push(app("pinned", false));
        apps.push(vec![]);
        apps.push(vec![]);
        pins.push(crate::state::PinnedApp {
            id: "closed".into(),
            desktop: 3,
            ..Default::default()
        });
        let groups = taskbar_sections_from(
            &apps,
            &pins,
            2,
            norbanner_config::WorkspaceAppDisplay::Pills,
            true,
        );
        assert_eq!(groups.len(), 4);
        assert_eq!(groups[0].len(), 2);
        assert!(groups[0][0].1.pinned);
        assert_eq!(groups[1][1].1.app_id, "pinned");
        assert!(!groups[1][1].1.pinned);
        assert!(groups[2].is_empty());
        assert_eq!(
            groups[3][0].1.action(3),
            Action::LaunchPin(3, "closed".into())
        );
        let hidden = apps_hidden(
            &groups,
            Fit {
                max_tiles: 1,
                no_weekday: true,
            },
        );
        assert_eq!(hidden.iter().map(|(i, _)| *i).collect::<Vec<_>>(), [0, 1]);
    }

    #[test]
    fn pills_respect_the_standalone_switcher_and_share_its_add_button() {
        let mut config = Config::default();
        config.bar.show_add_desktop = true;
        for entry in &mut config.bar.entries {
            if entry.id == "desktops" {
                entry.enabled = true;
            }
        }
        let original = visible_entries(&config);
        assert!(original.contains(&Entry::Desktops));
        config.bar.workspaces.app_display = norbanner_config::WorkspaceAppDisplay::Pills;
        assert_eq!(visible_entries(&config), original);
        assert!(!pill_add(&config.bar, 3));
        config
            .bar
            .entries
            .iter_mut()
            .find(|e| e.id == "desktops")
            .unwrap()
            .enabled = false;
        assert!(pill_add(&config.bar, 3));
        assert!(!visible_entries(&config).contains(&Entry::Desktops));
        assert!(visible_entries(&config).contains(&Entry::Workspaces));
    }

    #[test]
    fn grouped_taskbar_keeps_pins_fixed_and_groups_other_apps() {
        let (desktops, pins) = taskbar_fixture();
        let sections = taskbar_sections_from(
            &desktops,
            &pins,
            0,
            norbanner_config::WorkspaceAppDisplay::Grouped,
            true,
        );
        let ids: Vec<Vec<_>> = sections
            .iter()
            .map(|section| section.iter().map(|(_, app)| app.app_id.as_str()).collect())
            .collect();
        assert_eq!(ids, vec![vec!["pinned"], vec!["first"], vec!["second"]]);
    }

    #[test]
    fn current_workspace_taskbar_keeps_pins_and_limits_running_apps() {
        let (desktops, pins) = taskbar_fixture();
        let sections = taskbar_sections_from(
            &desktops,
            &pins,
            1,
            norbanner_config::WorkspaceAppDisplay::Current,
            true,
        );
        let ids: Vec<Vec<_>> = sections
            .iter()
            .map(|section| section.iter().map(|(_, app)| app.app_id.as_str()).collect())
            .collect();
        assert_eq!(ids, vec![vec!["pinned"], vec!["second"]]);
    }

    #[test]
    fn all_workspace_taskbar_flattens_running_apps_after_pins() {
        let (desktops, pins) = taskbar_fixture();
        let sections = taskbar_sections_from(
            &desktops,
            &pins,
            1,
            norbanner_config::WorkspaceAppDisplay::All,
            true,
        );
        let ids: Vec<Vec<_>> = sections
            .iter()
            .map(|section| section.iter().map(|(_, app)| app.app_id.as_str()).collect())
            .collect();
        assert_eq!(ids, vec![vec!["pinned"], vec!["second", "first"]]);
    }

    fn tokens() -> crate::tokens::Tokens {
        crate::tokens::Tokens::new(&norbanner_config::Config::default())
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    #[test]
    fn the_claude_quota_label_is_the_window_then_its_percent() {
        assert_eq!(quota_label("7d", "27%"), "7d 27%");
        assert_eq!(quota_label("5h", "100%"), "5h 100%");
    }

    #[test]
    fn the_claude_quota_takes_no_room_without_a_window() {
        let t = tokens();
        assert_eq!(quota_length(&t, false, &[]), 0.0);
        assert_eq!(quota_length(&t, true, &[]), 0.0);
    }

    #[test]
    fn the_claude_quota_has_its_icon_then_each_window_along_a_top_bar() {
        let t = tokens();
        let (pad, gap) = (t.padding.small, t.spacing.small);
        let one = quota_length(&t, false, &[40.0]);
        assert!(close(
            one,
            pad * 2.0 + t.icon.small + gap + 40.0 + QUOTA_SLACK
        ));
        let two = quota_length(&t, false, &[40.0, 30.0]);
        assert!(close(two, one + gap + 30.0 + QUOTA_SLACK));
    }

    #[test]
    fn the_claude_quota_stacks_each_window_on_a_side_bar() {
        let t = tokens();
        let (pad, gap) = (t.padding.small, t.spacing.small);
        let stacked = quota_text_line(&t) * 2.0 + QUOTA_LINE;
        let one = quota_length(&t, true, &[40.0]);
        assert!(close(one, pad * 2.0 + t.icon.small + gap + stacked));
        assert_eq!(quota_length(&t, true, &[90.0]), one);
        let two = quota_length(&t, true, &[40.0, 90.0]);
        assert!(close(two, one + gap + stacked));
    }

    #[test]
    fn the_claude_quota_pieces_end_where_its_length_does() {
        let t = tokens();
        let pad = t.padding.small;
        for vertical in [false, true] {
            let widths = [42.0, 51.5];
            let length = quota_length(&t, vertical, &widths);
            let slots = layout::flex(
                &quota_items(&t, vertical, &widths),
                10.0 + pad,
                length - pad * 2.0,
                t.spacing.small,
                Justify::Start,
            );
            let ends: Vec<f32> = slots.iter().flatten().map(|(at, len)| at + len).collect();
            assert_eq!(ends.len(), 3);
            assert!(close(ends[2] + pad, 10.0 + length));
        }
    }

    #[test]
    fn a_wide_keyboard_code_widens_its_cell_only_on_a_horizontal_bar() {
        let t = crate::tokens::Tokens::new(&norbanner_config::Config::default());
        let icon_cell = t.icon.small + t.spacing.small;
        let wide = t.icon.small * 2.0;
        assert_eq!(
            status_row(&t, Status::KbLayout, Along::Horizontal, 0.0),
            icon_cell
        );
        assert_eq!(
            status_row(&t, Status::KbLayout, Along::Horizontal, wide),
            wide + t.padding.small + t.spacing.small
        );
        assert_eq!(
            status_row(&t, Status::KbLayout, Along::Vertical, wide),
            icon_cell
        );
    }
}
