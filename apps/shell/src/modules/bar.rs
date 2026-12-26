//! The vertical bar on the left edge.
//!
//! Its look is Norbanner's own: two gradient orbs (the logo and power) close
//! the bar at each end; workspaces are numbered orbs, the current one glowing
//! in the wallpaper's colours, each with tiles for the apps on it; a record
//! disc for what is playing, with its progress ring; large gradient clock
//! digits; and a battery drawn as a capsule of liquid. Everything takes its
//! colours from the Material You scheme.

use crate::modules::material::Slot;
use std::time::Instant;

use norbanner_config::{
    ActiveWindowOverflow, Config, OpenIndicatorStyle, WorkspaceIndicatorScope, Workspaces,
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
    selector: Anim,
    selector_shown: bool,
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
            selector: Anim::new(0.0),
            selector_shown: false,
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
            folder_tiles: Vec::new(),
            add_folder: None,
            folder_open: None,
            hidden: Vec::new(),
        }
    }
}

impl BarState {
    pub fn animating(&self, now: Instant) -> bool {
        self.selector.animating(now) || self.desktop_pill.animating(now)
    }

    fn desktop_position(&mut self, current: usize, scale: f32, now: Instant) -> f32 {
        let target = current as f32;
        if !self.desktop_pill_init || scale == 0.0 {
            self.desktop_pill.snap(target);
            self.desktop_pill_init = true;
        } else {
            self.desktop_pill
                .set(target, Curve::Emphasized, scale * 0.7, now);
        }
        self.desktop_pill.value(now)
    }

    /// Forgets where its items were last drawn: for a screen whose bar is
    /// hidden, so none of its hover spots or drop targets linger.
    pub fn clear(&mut self) {
        self.app_tiles.clear();
        self.tray = None;
        self.network = None;
        self.bluetooth = None;
        self.keyboard = None;
        self.battery = None;
        self.power = None;
        self.folder_tiles.clear();
        self.add_folder = None;
        self.folder_open = None;
        self.hidden.clear();
    }
}

/// The bar's full width for these tokens and border.
pub fn width(ui_inner: f32, border: f32, padding_small: f32) -> f32 {
    ui_inner + padding_small.max(border) * 2.0
}

/// The bar's full width on a screen Windows scales by `screen_scale`, at
/// the user's size for it.
pub fn width_for(config: &Config, screen_scale: f32) -> f32 {
    let t = crate::tokens::Tokens::for_bar(config, screen_scale);
    t.bar_width(config.border.thickness)
}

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
/// The open apps go last: first the weekday and the tray button, then fewer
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
    if ui.t.material {
        return (ui.pal.primary, ui.pal.primary);
    }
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

pub fn draw(ui: &mut Ui, bar: Rect, state: &mut BarState, monitor: isize) {
    let t = *ui.t;
    let inner = t.bar_inner;
    let along = Along::of(bar);
    let (cross_start, cross_len) = along.cross(bar);
    let cross = cross_start + (cross_len - inner) / 2.0;
    let entries: Vec<Entry> = ui
        .config
        .bar
        .entries
        .iter()
        .filter(|e| e.enabled)
        .filter_map(|e| entry(&e.id))
        .collect();

    // Heights of fixed entries. The active window takes what its name
    // needs (up to what is left); spacers share the rest. Entries with
    // nothing to show take no room at all.
    let active_natural = {
        let style = TextStyle::new(t.font.normal).weight(600.0);
        let (w, _) = ui.p.measure(&active_label(ui), style);
        // A little slack: text laid out at exactly its width gets ellipsised.
        let text_width = w + 6.0;
        if t.material {
            text_width.max(20.0) + title_padding(&t)
        } else {
            text_width
        }
    };
    let has_active = entries.iter().any(|e| matches!(e, Entry::ActiveWindow));
    let vertical = matches!(along, Along::Vertical);
    let weather_len = if entries.iter().any(|e| matches!(e, Entry::Weather)) {
        super::weather::chip_length(ui, vertical)
    } else {
        0.0
    };
    let quota = match &ui.state.claude_quota {
        Some(quota) if entries.iter().any(|e| matches!(e, Entry::ClaudeQuota)) => quota.bar_rows(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |since| since.as_secs() as i64),
        ),
        _ => Vec::new(),
    };
    let quota_widths: Vec<f32> = quota
        .iter()
        .map(|(name, percent, _)| {
            if vertical {
                0.0
            } else {
                ui.p.measure(&quota_label(name, percent), quota_style(&t)).0
            }
        })
        .collect();
    let quota_len = quota_length(&t, vertical, &quota_widths);
    let clock_len = if !vertical && entries.iter().any(|e| matches!(e, Entry::Clock)) {
        clock_length(ui)
    } else {
        0.0
    };
    let keyboard_w = if vertical { 0.0 } else { keyboard_width(ui) };
    let spacing = t.spacing.medium;
    let v_padding = if t.material {
        t.spacing.medium
    } else {
        t.padding.large
    };
    let centered = ui.config.bar.centered;
    let apps = taskbar_sections_from(
        &ui.state.bar_apps(ui.config, monitor),
        &ui.state.bar_pins(ui.config, monitor),
        ui.state.desktops.current,
        ui.config.bar.workspaces.app_display,
        ui.config.bar.workspaces.show_windows,
    );
    let music_len = if entries.iter().any(|e| matches!(e, Entry::Music)) {
        music_length(ui, vertical)
    } else {
        0.0
    };
    let heights_for = |fit: Fit| -> Vec<Option<f32>> {
        entries
            .iter()
            .map(|e| match e {
                // Gathered in the middle: no room between the items.
                Entry::Spacer if centered => Some(0.0),
                Entry::Spacer | Entry::ActiveWindow => None,
                Entry::Music => Some(music_len),
                Entry::Logo => Some(inner),
                Entry::Workspaces => Some(workspaces_height(ui, &apps, fit)),
                Entry::Desktops => Some(desktops_height(ui)),
                Entry::Tray => Some(if t.material { inner } else { inner * 0.6 }),
                Entry::Weather => Some(weather_len),
                Entry::ClaudeQuota => Some(quota_len),
                Entry::Clock => Some(if vertical {
                    clock_height(ui, fit)
                } else {
                    clock_len
                }),
                Entry::StatusIcons => Some(status_height(ui, along, keyboard_w)),
                Entry::Power => Some(inner),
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
    let active_h = if room < title_padding(&t) + 20.0 {
        0.0
    } else {
        title_length(overflow, active_natural, room)
    };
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
    let (first_half, second_half) = match along {
        Along::Vertical => (
            Rect::new(bar.x, bar.y, bar.w, bar.h / 2.0),
            Rect::new(bar.x, bar.y + bar.h / 2.0, bar.w, bar.h / 2.0),
        ),
        Along::Horizontal => (
            Rect::new(bar.x, bar.y, bar.w / 2.0, bar.h),
            Rect::new(bar.x + bar.w / 2.0, bar.y, bar.w / 2.0, bar.h),
        ),
    };
    if ui.config.bar.scroll_actions.volume {
        ui.scroll(first_half, Action::VolumeStep(0));
    }
    if ui.config.bar.scroll_actions.brightness {
        ui.scroll(second_half, Action::BrightnessStep(monitor, 0));
    }

    state.app_tiles.clear();
    state.folder_tiles.clear();
    state.hidden.clear();
    state.add_folder = None;
    state.tray = None;
    state.audio = None;
    state.network = None;
    state.bluetooth = None;
    state.keyboard = None;
    state.battery = None;
    state.notifications = None;
    state.status_area = None;
    state.power = None;
    state.logo = None;
    // The items sit in the frame itself, whole or gathered in the middle:
    // the bar is one with it, with no pane, edge or island of its own.
    for (entry, slot) in entries.iter().zip(&slots) {
        let Some(slot) = *slot else { continue };
        let rect = along.rect(slot, (cross, inner));
        if t.material && matches!(entry, Entry::Tray | Entry::Clock) {
            ui.p.rect(rect, t.full, ui.layer);
        }
        match entry {
            Entry::Logo => {
                state.logo = Some(rect);
                logo(ui, rect);
            }
            Entry::Workspaces => {
                workspaces(ui, rect, state, &apps, fit, along, monitor);
            }
            Entry::Desktops => desktops(ui, rect, state, along),
            Entry::Spacer => {}
            Entry::ActiveWindow => {
                if active_h > 0. {
                    let title = if t.material {
                        let pill = title_pill(rect, along, active_h);
                        ui.p.rect(pill, t.full, ui.layer);
                        pill
                    } else {
                        rect
                    };
                    active_window(ui, title, along);
                }
            }
            Entry::Tray => {
                state.tray = Some(rect);
                tray(ui, rect);
            }
            Entry::Weather => super::weather::chip(ui, rect, vertical),
            Entry::ClaudeQuota => claude_quota(ui, rect, &quota, &quota_widths, along),
            Entry::Clock => clock(ui, rect, fit, along),
            Entry::StatusIcons => status_icons(ui, rect, state, along, keyboard_w),
            Entry::Power => {
                state.power = Some(rect);
                power_button(ui, rect);
            }
            Entry::Music => music(ui, rect, along),
        }
    }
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
    let lit = if hovered { 0.12 } else { 0.06 };
    ui.p.rect(rect, rect.h / 2.0, pal.on_surface.with_alpha(lit));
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
fn logo(ui: &mut Ui, rect: Rect) {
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

fn workspaces_height(ui: &Ui, apps: &Apps, fit: Fit) -> f32 {
    let t = ui.t;
    let mut groups: Vec<f32> = apps
        .iter()
        .map(|apps| {
            let side = t.bar_tile;
            (apps.len().min(fit.max_tiles) as f32 * (side + 2.0) - 2.0).max(0.0)
        })
        .filter(|&h| h > 0.0)
        .collect();
    let more = apps.iter().any(|group| group.len() > fit.max_tiles);
    let n = folder_slots(&ui.config.bar) + usize::from(more);
    if n > 0 {
        groups.push(n as f32 * (t.bar_tile + 2.) - 2.);
    }
    if groups.is_empty() {
        return 0.;
    }
    groups.iter().sum::<f32>() + group_gap(t) * (groups.len() - 1) as f32 + t.padding.small * 2.
}

fn folder_slots(bar: &norbanner_config::Bar) -> usize {
    bar.folders.len() + usize::from(bar.show_add_folder)
}

/// GNOME-style virtual desktop switcher metrics: `(dot, active_len, gap, add_len, show_add)`.
fn desktop_metrics(
    t: &crate::tokens::Tokens,
    count: usize,
    add: bool,
) -> (f32, f32, f32, f32, bool) {
    let show_add = add && count < 20;
    if t.material {
        let unit = t.icon.small / 24.0;
        return (12.0 * unit, 22.0 * unit, 6.0 * unit, 16.0 * unit, show_add);
    }
    let dot = (t.icon.small * 0.42).clamp(6.0, 10.0);
    let active_len = dot * 2.8;
    let gap = t.spacing.extra_small.max(4.0);
    let add_len = dot * 1.4;
    (dot, active_len, gap, add_len, show_add)
}

fn desktops_height(ui: &Ui) -> f32 {
    let t = ui.t;
    let count = ui.state.desktops.list.len().max(1);
    let (_, active_len, gap, _, show_add) =
        desktop_metrics(t, count, ui.config.bar.show_add_desktop);
    let slots = count + usize::from(show_add);
    t.padding.small * 2.0 + slots as f32 * desktop_hit_length(active_len, gap)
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

    let (dot, active_len, gap, add_len, show_add) =
        desktop_metrics(&t, count, ui.config.bar.show_add_desktop);
    let hit_len = desktop_hit_length(active_len, gap);
    let (cross_start, cross_len) = along.cross(rect);
    let cross_mid = cross_start + cross_len / 2.0;
    let mut pos = along.span(rect).0 + t.padding.small;
    let active_center = pos + (active_pos + 0.5) * hit_len;
    let pill = along.rect(
        (active_center - active_len / 2.0, active_len),
        (cross_mid - dot / 2.0, dot),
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
        let hover = if t.material {
            ui.material_value(Slot::Desktop(i), hovered, Curve::ExpressiveDefaultSpatial)
        } else {
            0.0
        };
        let diameter = if t.material {
            dot * (2.0 + hover) / 3.0
        } else {
            dot
        };
        let dot_rect = along.rect(
            (center - diameter / 2.0, diameter),
            (cross_mid - diameter / 2.0, diameter),
        );
        let covered =
            ((active_len + dot) / 2.0 - (center - active_center).abs()).clamp(0.0, dot) / dot;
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
            if t.material {
                pal.outline_variant
                    .mix(pal.on_surface, hover.clamp(0.0, 1.0))
                    .with_alpha(1.0 - covered)
            } else {
                pal.on_surface_variant
                    .with_alpha(base_alpha * (1.0 - covered))
            },
        );
        pos += hit_len;
    }
    if !t.material && ui.hovered(pill) {
        ui.p.glow(pill, dot / 2.0, a.with_alpha(0.45), 6.0);
    }
    ui.p.rect_gradient(pill, dot / 2.0, a, b);

    if show_add {
        let hit = along.rect((pos, hit_len), (cross_start, cross_len));
        ui.click(hit, Action::GoToDesktop(count));
        let hovered = ui.hovered(hit);
        let add_pos = pos + (hit_len - add_len) / 2.0;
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
fn edge_marker(along: Along, island: Rect, tile: Rect, length: f32) -> Rect {
    let (start, size) = along.span(tile);
    let edge = along.cross(island).0;
    along.rect(
        (start + (size - length) / 2.0, length),
        (edge + APP_MARKER_THICKNESS / 2.0, APP_MARKER_THICKNESS),
    )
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
    // Squarer than a pill, so the tiles inside read as tiles.
    ui.p.rect(
        rect,
        if t.material {
            t.full
        } else {
            group_radius(&t, rect)
        },
        ui.layer,
    );
    if ui.config.bar.scroll_actions.workspaces {
        ui.scroll(rect, Action::StepDesktop(0));
    }
    let current = ui.state.desktops.current;
    let desktop_switched = state
        .last_desktop
        .replace(current)
        .is_some_and(|last| last != current);
    let front = ui.state.bar_foreground(ui.now);
    let side = t.bar_tile;
    let (cx, cy) = rect.center();
    let start = along.span(rect).0;

    // Pins form one stable section; running apps follow in the selected mode.
    let mut tiles: Vec<(usize, Rect, crate::state::DesktopApp)> = Vec::new();
    let mut pos = start + t.padding.small;
    let mut first = true;
    for group in apps {
        if fit.max_tiles == 0 {
            break;
        }
        if !first {
            let gap = group_gap(&t);
            let divider = match along {
                Along::Vertical => {
                    Rect::new(cx - side * 0.3, pos + gap / 2.0 - 0.75, side * 0.6, 1.5)
                }
                Along::Horizontal => {
                    Rect::new(pos + gap / 2.0 - 0.75, cy - side * 0.3, 1.5, side * 0.6)
                }
            };
            ui.p.rect(divider, 0.75, pal.outline_variant);
            pos += gap;
        }
        first = false;
        for (desktop, app) in group.iter().take(fit.max_tiles) {
            let tile = match along {
                Along::Vertical => Rect::new(cx - side / 2.0, pos, side, side),
                Along::Horizontal => Rect::new(pos, cy - side / 2.0, side, side),
            };
            tiles.push((*desktop, tile, app.clone()));
            pos += side + 2.0;
        }
        pos -= 2.0;
    }
    state.hidden = apps_hidden(apps, fit);
    let more = (!state.hidden.is_empty()).then_some(MORE);
    // The app folders and the +, after a divider, then the hidden apps'.
    let mut folder_tiles: Vec<(usize, Rect)> = Vec::new();
    let slots = folder_slots(&ui.config.bar);
    if slots > 0 || more.is_some() {
        if !first {
            let gap = group_gap(&t);
            let divider = match along {
                Along::Vertical => {
                    Rect::new(cx - side * 0.3, pos + gap / 2.0 - 0.75, side * 0.6, 1.5)
                }
                Along::Horizontal => {
                    Rect::new(pos + gap / 2.0 - 0.75, cy - side * 0.3, 1.5, side * 0.6)
                }
            };
            ui.p.rect(divider, 0.75, pal.outline_variant);
            pos += gap;
        }
        for k in (0..slots).chain(more) {
            let tile = match along {
                Along::Vertical => Rect::new(cx - side / 2.0, pos, side, side),
                Along::Horizontal => Rect::new(pos, cy - side / 2.0, side, side),
            };
            folder_tiles.push((k, tile));
            pos += side + 2.0;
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
    match target {
        Some(at) if !state.selector_shown => {
            state.selector.snap(at);
            state.selector_shown = true;
        }
        Some(at) if desktop_switched && !ui.config.bar.workspaces.switch_animation => {
            state.selector.snap(at);
        }
        Some(at) => state
            .selector
            .set(at, Curve::ExpressiveFastSpatial, scale, ui.now),
        None => state.selector_shown = false,
    }
    if state.selector_shown {
        let at = start + state.selector.value(ui.now);
        let square = match along {
            Along::Vertical => Rect::new(cx - side / 2.0, at, side, side),
            Along::Horizontal => Rect::new(at, cy - side / 2.0, side, side),
        };
        if t.material {
            let fill = if settings.theme_active_indicator {
                pal.secondary_container
            } else {
                neutral_marker(pal.secondary_container)
            };
            ui.p.rect(square, side * 0.36, fill);
        } else {
            ui.p.rect(square, side * 0.24, bar_start.with_alpha(0.22));
        }
        let accent = edge_marker(along, rect, square, side * 0.5);
        ui.p.rect_gradient(accent, APP_MARKER_THICKNESS / 2.0, bar_start, bar_end);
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
        if open && !is_front && here {
            ui.p.rect(
                tile,
                side * if t.material { 0.36 } else { 0.24 },
                pal.on_surface.with_alpha(0.07),
            );
        }
        let hovered = ui.button(
            tile,
            side * if t.material { 0.36 } else { 0.24 },
            pal.on_surface,
            action,
        );
        let icon = tile.inset(side * if hovered { 0.06 } else { 0.1 });
        // Pinned apps that are not open are dimmed a little, and those on
        // other workspaces more.
        let opacity = taskbar_app_opacity(
            ui.config.bar.workspaces.dim_inactive_apps && !hovered,
            !app.windows.is_empty(),
            is_front,
            here,
        );
        if let Some(image) = ui.state.icons.get(&app.app_id) {
            ui.p.faded(opacity, |p| {
                p.image_fit(image_key(&app.app_id), &image, icon);
            });
        } else {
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
                let dot = edge_marker(along, rect, tile, 5.0);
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
            if numbers && number <= 9 {
                let ink = (pal.inverse_surface, pal.inverse_on_surface);
                corner_badge(ui.p, tile, Corner::Top, &number.to_string(), ink);
            }
        }
        state.app_tiles.push((tile, app));
    }
    folders(ui, state, &folder_tiles, side, a, along);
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
fn more_button(ui: &mut Ui, tile: Rect, side: f32, hidden: usize, along: Along) {
    let pal = *ui.pal;
    ui.button(tile, side * 0.24, pal.on_surface, Action::OpenFolder(MORE));
    ui.p.rect(
        tile.inset(side * 0.1),
        side * 0.22,
        pal.surface_container_highest.fade(0.85),
    );
    // Down is the arrow up turned: the font has only that one.
    let (glyph, turn) = match (along, ui.config.bar.side) {
        (Along::Vertical, norbanner_config::Side::Right) => (icons::CHEVRON_LEFT, false),
        (Along::Vertical, _) => (icons::CHEVRON_RIGHT, false),
        (Along::Horizontal, side) => (
            icons::EXPAND_LESS,
            matches!(side, norbanner_config::Side::Top),
        ),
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
    let count = ui.config.bar.folders.len();
    for &(k, tile) in tiles {
        if k == count {
            state.add_folder = Some(tile);
            ui.button(tile, side * 0.24, pal.on_surface, Action::NewFolder);
            let (x, y) = tile.center();
            if ui.t.material {
                ui.p.rect(
                    tile.inset(side * 0.14),
                    side * 0.24,
                    pal.surface_container_highest,
                );
            } else {
                ui.p.outline(
                    tile.inset(side * 0.14),
                    side * 0.2,
                    1.2,
                    pal.outline.with_alpha(0.6),
                );
            }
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
            more_button(ui, tile, side, state.hidden.len(), along);
            continue;
        }
        let open = state.folder_open == Some(k) && ui.hovered(tile);
        ui.button(tile, side * 0.24, pal.on_surface, Action::OpenFolder(k));
        let square = tile.inset(side * 0.1);
        ui.p.rect(
            square,
            side * 0.22,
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
                ui.p.rect(at.inset(1.0), mini * 0.28, colour.with_alpha(alpha));
                continue;
            };
            if let Some(image) = ui.state.icons.get(id) {
                ui.p.image_fit(image_key(id), &image, at);
            } else {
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

fn title_padding(t: &crate::tokens::Tokens) -> f32 {
    if t.material {
        2.0 * t.padding.medium
    } else {
        0.0
    }
}

// At either end of the bar the slot can include a flexible spacer.
fn title_pill(slot: Rect, along: Along, length: f32) -> Rect {
    match along {
        Along::Horizontal => slot.centered(length, slot.h),
        Along::Vertical => slot.centered(slot.w, length),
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
    let shown = if t.material {
        along.span(rect).1 - title_padding(&t)
    } else {
        (ui.p.measure(&label, style).0 + 6.0).min(along.span(rect).1)
    };
    if shown < 20.0 {
        return;
    }
    if let Some(active) = active {
        if t.material {
            ui.button(
                rect,
                t.full,
                ui.pal.on_surface,
                Action::FocusWindow(active.hwnd),
            );
        } else {
            ui.click(
                title_pill(rect, along, shown),
                Action::FocusWindow(active.hwnd),
            );
        }
    }
    let text_rect = rect.centered(shown, t.font.normal * 1.5);
    let (cx, cy) = rect.center();
    let draw = |p: &mut crate::render::paint::Painter| {
        p.text(&label, text_rect, style.center(), a);
    };
    match along {
        Along::Vertical => ui.p.rotated(90., cx, cy, draw),
        Along::Horizontal => draw(ui.p),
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
    // Fixed digit slots keep the horizontal Material clock steady as the time changes.
    let compact = t.material && matches!(along, Along::Horizontal);
    let digits = if compact {
        t.font.large * 1.58
    } else {
        digit_line(t)
    };
    let extra = |line| {
        if compact {
            t.font.normal * 1.6 + t.spacing.small
        } else {
            line
        }
    };
    let mut pieces = Vec::new();
    if weekday && c.show_icon && matches!(along, Along::Vertical) {
        let day = crate::state::format_date(clock.year, clock.month, clock.day, "ddd")
            .trim_end_matches('.')
            .to_uppercase();
        pieces.push(ClockPiece::Text {
            text: day.chars().take(3).collect(),
            style: TextStyle::new(t.font.small * 0.85)
                .weight(700.0)
                .center()
                .clock(t.material),
            line: t.font.small * 1.25,
            colour: hour_colour,
        });
    }
    if c.show_date {
        pieces.push(ClockPiece::Text {
            text: clock.day.to_string(),
            style: TextStyle::new(t.font.normal)
                .weight(500.0)
                .center()
                .clock(t.material),
            line: extra(t.font.normal * 1.4),
            colour: pal.on_surface_variant,
        });
    }
    let twelve = ui.config.services.use_twelve_hour_clock;
    let size = t.font.large * 1.0;
    pieces.push(ClockPiece::Text {
        text: clock.hour_text(twelve),
        style: TextStyle::new(size)
            .weight(CLOCK_WEIGHT)
            .center()
            .clock(t.material),
        line: digits,
        colour: hour_colour,
    });
    pieces.push(ClockPiece::Dots);
    pieces.push(ClockPiece::Text {
        text: format!("{:02}", clock.minute),
        style: TextStyle::new(size)
            .weight(CLOCK_WEIGHT)
            .center()
            .clock(t.material),
        line: digits,
        colour: pal.on_surface,
    });
    if c.show_seconds {
        pieces.push(ClockPiece::Text {
            text: format!("{:02}", clock.second),
            style: TextStyle::new(t.font.normal).center().clock(t.material),
            line: extra(t.font.normal * 1.2),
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
    if ui.t.material || matches!(along, Along::Vertical) {
        return line;
    }
    let (tw, _) = ui.p.measure(text, style);
    tw.max(line) + 8.0
}

fn clock_length(ui: &mut Ui) -> f32 {
    let pieces = clock_pieces(ui, false, Along::Horizontal);
    let len: f32 = pieces
        .iter()
        .map(|piece| clock_piece_length(ui, piece, Along::Horizontal))
        .sum();
    let pad = if ui.t.material {
        ui.t.padding.medium
    } else {
        ui.t.padding.small
    };
    pad * 2.0 + len
}

fn clock(ui: &mut Ui, rect: Rect, fit: Fit, along: Along) {
    let t = *ui.t;
    let pal = *ui.pal;
    let (hour_colour, _) = accents(ui);
    let minute_colour = pal.on_surface;
    ui.button(
        rect,
        if t.material { t.full } else { t.rounding.large },
        pal.on_surface,
        Action::ToggleDashboard,
    );
    let compact = t.material && matches!(along, Along::Horizontal);
    let mut pos = along.span(rect).0
        + if compact {
            t.padding.medium
        } else {
            t.padding.small
        };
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
    for (index, status) in statuses(ui).into_iter().enumerate() {
        let len = status_row(&t, status, along, keyboard_w);
        let cell = along.rect((pos, len), along.cross(rect));
        let (cx, cy) = cell.center();
        let hover = if t.material && !matches!(status, Status::Battery) {
            let hover = ui.material_value(
                Slot::Status(index),
                ui.hovered(cell),
                Curve::ExpressiveFastEffects,
            );
            if hover > 0.0 {
                let radius = t.icon.small * 0.62;
                ui.p.circle(cx, cy, radius, pal.on_surface.with_alpha(0.08 * hover));
            }
            hover
        } else {
            // The standard bell draws its own state layer.
            if !matches!(status, Status::Notifications) {
                ui.state_layer(cell, t.full, pal.primary);
            }
            0.0
        };
        if hover > 0.0 {
            ui.p.push_scale(1.0 + 0.08 * hover, cx, cy);
        }
        match status {
            Status::Lock => {
                ui.p.icon(icons::KEYBOARD_CAPSLOCK, cx, cy, t.icon.small, 1.0, a);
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
                crate::notifications::bell(ui, cell);
            }
        }
        if hover > 0.0 {
            ui.p.pop_transform();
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
    if ui.t.material {
        ui.p.image(
            crate::state::image_key("avatar"),
            picture,
            shape,
            side / 2.0,
        );
        ui.state_layer(shape, side / 2.0, ui.pal.on_surface);
        return;
    }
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
    if let Some(picture) = ui.state.avatar.clone() {
        avatar(ui, shape, &picture, (a, b), hovered);
        return;
    }
    if ui.t.material {
        ui.p.circle(cx, cy, side / 2.0, pal.error_container);
        ui.state_layer(shape, side / 2.0, pal.on_error_container);
        ui.p.icon(
            icons::POWER_SETTINGS_NEW,
            cx,
            cy,
            ui.t.icon.medium,
            0.0,
            pal.on_error_container,
        );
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
    ui.p.rect_gradient(shape, side / 2.0, a, b);
    ui.p.circle(cx, cy, side / 2.0 - 2.5, inner);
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
        assert_eq!(folder_slots(&c.bar), 1);
        c.bar.show_add_folder = false;
        assert_eq!(folder_slots(&c.bar), 0);
        c.bar.folders.push(Default::default());
        assert_eq!(folder_slots(&c.bar), 1);
        for design in [
            norbanner_config::Design::default(),
            norbanner_config::Design::MaterialYou,
        ] {
            c.appearance.design = design;
            let t = crate::tokens::Tokens::new(&c);
            assert!(desktop_metrics(&t, 2, c.bar.show_add_desktop).4);
            assert!(!desktop_metrics(&t, 20, true).4);
            assert!(!desktop_metrics(&t, 2, false).4);
        }
    }

    #[test]
    fn title_pill_stays_centered_when_a_spacer_is_absorbed() {
        for (axis, slot) in [
            (Along::Horizontal, Rect::new(44., 6., 400., 70.)),
            (Along::Vertical, Rect::new(6., 44., 70., 400.)),
        ] {
            for length in [60., 155., 400.] {
                let pill = title_pill(slot, axis, length);
                assert_eq!(axis.span(pill).1, length);
                assert_eq!(pill.center(), slot.center());
                assert_eq!(axis.cross(pill), axis.cross(slot));
            }
        }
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
            let bar = edge_marker(axis, island, tile, 20.0);
            let dot = edge_marker(axis, island, tile, APP_MARKER_THICKNESS);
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
