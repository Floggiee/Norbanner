//! Volume and brightness sliders on the right edge (on the left one when the
//! bar is on the right). They show when the level changes (keys, another
//! app) or when the pointer rests on that edge, and can be dragged or
//! scrolled.
//!
//! Each slider is a slim column: the percentage on top, a narrow track
//! filling with the accent gradient and a knob at the level, the icon
//! underneath. Under them, a button opens the volume mixer beside it.

use std::time::Instant;

use norbanner_core::geom::Rect;

use crate::{
    actions::Action,
    icons,
    modules::{bar::volume_icon, mixer},
    render::paint::TextStyle,
    tokens::Tokens,
    ui::{Ctx, Slider, Ui},
};

#[derive(Default)]
pub struct OsdState {
    /// When the OSD should hide again unless hovered.
    pub until: Option<Instant>,
}

fn sliders(ui: &Ctx, monitor: isize) -> usize {
    let mut n = 1;
    if ui.config.osd.enable_brightness && ui.state.brightness.contains_key(&monitor) {
        n += 1;
    }
    n
}

/// A slider column's width: wide enough for the percentage and to grab.
fn column_width(t: &Tokens) -> f32 {
    t.osd_slider_width * 2.2
}

fn label_height(t: &Tokens) -> f32 {
    t.font.small * 1.4
}

fn column_height(t: &Tokens) -> f32 {
    label_height(t) + t.spacing.small + t.osd_slider_height + t.spacing.small + t.icon.small
}

/// The mixer button's height (none with the mixer off).
fn button_height(ui: &Ctx) -> f32 {
    if ui.config.osd.enable_mixer {
        ui.t.icon.small * 1.6 + ui.t.spacing.large
    } else {
        0.0
    }
}

pub fn size(ui: &Ctx, monitor: isize) -> (f32, f32) {
    let t = ui.t;
    let n = sliders(ui, monitor) as f32;
    let w = column_width(t) + t.padding.medium * 2.0;
    let h = n * column_height(t)
        + (n - 1.0) * t.spacing.large
        + button_height(ui)
        + t.padding.medium * 2.0;
    (w, h)
}

fn slider(ui: &mut Ui, column: Rect, value: f32, glyph: char, target: Slider, scroll: Action) {
    let t = *ui.t;
    let pal = *ui.pal;
    let (a, b) = (pal.primary, pal.tertiary);
    let value = value.clamp(0.0, 1.0);
    let (cx, _) = column.center();

    // Percentage on top.
    let label = Rect::new(column.x, column.y, column.w, label_height(&t));
    ui.p.text(
        &format!("{}", (value * 100.0).round() as u32),
        label,
        TextStyle::new(t.font.small).weight(600.0).center(),
        pal.on_surface,
    );

    // The track: dark groove, gradient fill from the bottom, knob on top.
    let w = t.osd_slider_width;
    let track = Rect::new(
        cx - w / 2.0,
        label.bottom() + t.spacing.small,
        w,
        t.osd_slider_height,
    );
    ui.p.rect(track, w / 2.0, pal.surface_container_highest);
    let filled = (track.h * value).max(w);
    let fill = Rect::new(track.x, track.bottom() - filled, w, filled);
    ui.p.rect_gradient(fill, w / 2.0, b, a);
    let knob_y = fill.y + w / 2.0;
    let hovered = ui.hovered(column);
    let knob = w * if hovered { 0.62 } else { 0.5 };
    ui.p.circle(cx, knob_y, knob, pal.on_primary);
    ui.p.circle(cx, knob_y, knob * 0.45, a);

    // The icon underneath.
    let icon_y = track.bottom() + t.spacing.small + t.icon.small / 2.0;
    ui.p.icon(glyph, cx, icon_y, t.icon.small, 1.0, a);

    // Grab anywhere in the column's track height; scroll over the column.
    ui.slider(Rect::new(column.x, track.y, column.w, track.h), target);
    ui.scroll(column, scroll);
}

/// The button that opens the mixer: three little sliders, lit while it is
/// open.
fn mixer_button(ui: &mut Ui, rect: Rect, open: bool) {
    let t = *ui.t;
    let pal = *ui.pal;
    let side = t.icon.small * 1.6;
    let (cx, _) = rect.center();
    let b = Rect::new(cx - side / 2.0, rect.bottom() - side, side, side);
    let over = ui.hovered(b);
    let fill = if open {
        pal.primary
    } else if over {
        pal.on_surface.with_alpha(0.12)
    } else {
        pal.on_surface.with_alpha(0.06)
    };
    ui.p.rect(b, side / 2.0, fill);
    ui.click(b, Action::ToggleMixer);
    let ink = if open { pal.on_primary } else { pal.primary };
    let (bx, by) = b.center();
    mixer::tune_glyph(ui, bx, by, t.icon.small * 0.95, ink);
}

pub fn draw(ui: &mut Ui, rect: Rect, monitor: isize, mixer_open: bool) {
    if ui.config.osd.enable_mixer {
        mixer_button(ui, rect.inset(ui.t.padding.medium), mixer_open);
    }
    let t = *ui.t;
    let x = rect.x + t.padding.medium;
    let mut y = rect.y + t.padding.medium;
    let column = |y: f32| Rect::new(x, y, column_width(&t), column_height(&t));
    let (volume, muted) = ui
        .state
        .volume
        .map_or((0.0, true), |v| (f32::from(v.percent) / 100.0, v.muted));
    let max = ui.config.services.max_volume;
    slider(
        ui,
        column(y),
        volume / max,
        volume_icon(volume, muted),
        Slider::Volume,
        Action::VolumeStep(0),
    );
    y += column_height(&t) + t.spacing.large;
    if ui.config.osd.enable_brightness
        && let Some(&brightness) = ui.state.brightness.get(&monitor)
    {
        let glyph = if brightness < 0.34 {
            icons::BRIGHTNESS_LOW
        } else if brightness < 0.67 {
            icons::BRIGHTNESS_MEDIUM
        } else {
            icons::BRIGHTNESS_HIGH
        };
        slider(
            ui,
            column(y),
            brightness,
            glyph,
            Slider::Brightness(monitor),
            Action::BrightnessStep(monitor, 0),
        );
    }
}

/// Small, dynamically-bounded click-through popup that shows the audio/brightness
/// OSD directly on a fullscreen game monitor in `game-safe` builds (opt-in via
/// `osd.overlay_fullscreen`) without unhiding a full-monitor transparent canvas.
#[cfg(feature = "game-safe")]
#[derive(Default)]
pub struct BoundedOsd {
    hwnd: Option<windows::Win32::Foundation::HWND>,
    surface: Option<crate::render::Surface>,
    size_px: (u32, u32),
    visible: bool,
    dirty: bool,
    until: Option<Instant>,
    monitor: Option<isize>,
    screen_rect: Option<windows::Win32::Foundation::RECT>,
    scale: f32,
}

#[cfg(feature = "game-safe")]
impl BoundedOsd {
    fn ensure_window(
        &mut self,
        gpu: &crate::render::Gpu,
        w: u32,
        h: u32,
    ) -> Option<(windows::Win32::Foundation::HWND, &mut crate::render::Surface)> {
        use std::sync::Once;
        use windows::{
            Win32::{
                Foundation::{COLORREF, HWND, LPARAM, LRESULT, WPARAM},
                System::LibraryLoader::GetModuleHandleW,
                UI::WindowsAndMessaging::{
                    CreateWindowExW, DefWindowProcW, HTTRANSPARENT, LWA_ALPHA, MA_NOACTIVATE,
                    RegisterClassW, SetLayeredWindowAttributes, WM_MOUSEACTIVATE, WM_NCHITTEST,
                    WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP,
                    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
                },
            },
            core::w,
        };

        if self.hwnd.is_none() {
            unsafe extern "system" fn wndproc(
                hwnd: HWND,
                msg: u32,
                wparam: WPARAM,
                lparam: LPARAM,
            ) -> LRESULT {
                match msg {
                    WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
                    WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
                    // SAFETY: Default window procedure for our own popup window.
                    _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
                }
            }
            static REGISTER: Once = Once::new();
            let class = w!("NorbannerBoundedOsd");
            // SAFETY: Creates our own small click-through popup window.
            let hwnd = unsafe {
                let instance = GetModuleHandleW(None).ok()?;
                REGISTER.call_once(|| {
                    let wc = WNDCLASSW {
                        lpfnWndProc: Some(wndproc),
                        hInstance: instance.into(),
                        lpszClassName: class,
                        ..Default::default()
                    };
                    let _ = RegisterClassW(&wc);
                });
                let hwnd = CreateWindowExW(
                    WS_EX_NOREDIRECTIONBITMAP
                        | WS_EX_TOOLWINDOW
                        | WS_EX_TOPMOST
                        | WS_EX_NOACTIVATE
                        | WS_EX_LAYERED
                        | WS_EX_TRANSPARENT,
                    class,
                    w!("NorbannerOsd"),
                    WS_POPUP,
                    0,
                    0,
                    w as i32,
                    h as i32,
                    None,
                    None,
                    Some(instance.into()),
                    None,
                )
                .ok()?;
                let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA);
                hwnd
            };
            let surface = match gpu.surface(hwnd, w, h) {
                Ok(surface) => surface,
                Err(_) => {
                    // SAFETY: Clean up the newly created popup if surface init fails.
                    unsafe {
                        let _ = windows::Win32::UI::WindowsAndMessaging::DestroyWindow(hwnd);
                    }
                    return None;
                }
            };
            self.hwnd = Some(hwnd);
            self.surface = Some(surface);
            self.size_px = (w, h);
        } else if self.size_px != (w, h)
            && let Some(surface) = self.surface.as_mut()
        {
            surface.resize(gpu, w, h).ok()?;
            self.size_px = (w, h);
        }
        Some((self.hwnd?, self.surface.as_mut()?))
    }

    /// Schedules the bounded OSD to be drawn on the next `App::render()` pass
    /// so we never block event handling with a synchronous VSync `Present(1, 0)`.
    pub fn request(
        &mut self,
        config: &norbanner_config::Config,
        screen_rect: windows::Win32::Foundation::RECT,
        scale: f32,
        monitor: isize,
        now: Instant,
    ) {
        self.monitor = Some(monitor);
        self.screen_rect = Some(screen_rect);
        self.scale = scale;
        self.until = Some(now + std::time::Duration::from_millis(u64::from(config.osd.hide_delay)));
        self.dirty = true;
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// Renders and shows the bounded OSD if a `request()` is pending.
    pub fn flush(
        &mut self,
        gpu: &crate::render::Gpu,
        config: &norbanner_config::Config,
        palette: &norbanner_theme::Palette,
        state: &crate::state::SystemState,
        now: Instant,
    ) {
        if !self.dirty {
            return;
        }
        self.dirty = false;
        let (Some(monitor), Some(screen_rect)) = (self.monitor, self.screen_rect) else {
            return;
        };
        let scale = self.scale.max(0.5);
        use windows::Win32::UI::WindowsAndMessaging::{
            HWND_TOPMOST, SWP_NOACTIVATE, SWP_SHOWWINDOW, SetWindowPos,
        };

        let tokens = Tokens::for_scale(config, scale);
        let ctx = Ctx {
            t: &tokens,
            config,
            state,
        };
        let (cw, ch) = size(&ctx, monitor);
        let margin = 14.0;
        let on_left =
            crate::screen::indicator_edge(config.bar.side) == crate::modules::Edge::Left;
        let left_pad = if on_left { 0.0 } else { margin };
        let right_pad = if on_left { margin } else { 0.0 };
        let win_w = cw + left_pad + right_pad;
        let win_h = ch + margin * 2.0;
        let pw = (win_w * scale).ceil().max(1.0) as u32;
        let ph = (win_h * scale).ceil().max(1.0) as u32;

        // Attach flush to the monitor's edge (flat on the screen side, rounded
        // on the inner side) so it melts into the side of the screen.
        let x = if on_left {
            screen_rect.left
        } else {
            screen_rect.right - pw as i32
        };
        let sh = screen_rect.bottom - screen_rect.top;
        let y = match config.osd.position.as_str() {
            "top" => screen_rect.top + (sh as f32 * 0.14).round() as i32,
            "bottom" => screen_rect.bottom - ph as i32 - (sh as f32 * 0.14).round() as i32,
            _ => screen_rect.top + (sh - ph as i32) / 2,
        };

        let Some((hwnd, surface)) = self.ensure_window(gpu, pw, ph) else {
            return;
        };

        let mut hits = Vec::new();
        let card = Rect::new(left_pad, margin, cw, ch);
        let radius = tokens.rounding.extra_large;
        let bg_rect = if on_left {
            Rect::new(-radius, margin, cw + radius, ch)
        } else {
            Rect::new(left_pad, margin, cw + radius, ch)
        };
        let surface_alpha = if config.appearance.transparency.enabled {
            config.appearance.transparency.base
        } else {
            1.0
        };
        let drawn = gpu.frame_clear(surface, 96.0 * scale, |p| {
            p.glow(bg_rect, radius, palette.shadow.with_alpha(0.45), margin * 0.85);
            p.rect(bg_rect, radius, palette.surface.with_alpha(surface_alpha));
            if config.border.highlight {
                p.outline(bg_rect.inset(0.75), radius, 1.25, palette.outline_variant);
            }
            let mut ui = Ui {
                p,
                pal: palette,
                t: &tokens,
                config,
                state,
                hits: &mut hits,
                pointer: None,
                pressed: false,
                now,
                layer: palette.surface.with_alpha(surface_alpha),
            };
            draw(&mut ui, card, monitor, false);
        });
        if drawn.is_err() {
            return;
        }

        // SAFETY: Positions our own small click-through popup without taking focus.
        unsafe {
            let _ = SetWindowPos(
                hwnd,
                Some(HWND_TOPMOST),
                x,
                y,
                pw as i32,
                ph as i32,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
        self.visible = true;
    }

    pub fn active_monitor(&self) -> Option<isize> {
        (self.visible || self.dirty).then_some(self.monitor).flatten()
    }

    pub fn expired(&self, now: Instant) -> bool {
        (self.visible || self.dirty) && self.until.is_some_and(|u| now >= u)
    }

    pub fn hide(&mut self) {
        self.dirty = false;
        if self.visible {
            if let Some(hwnd) = self.hwnd {
                // SAFETY: Hides our own popup window.
                unsafe {
                    let _ = windows::Win32::UI::WindowsAndMessaging::ShowWindow(
                        hwnd,
                        windows::Win32::UI::WindowsAndMessaging::SW_HIDE,
                    );
                }
            }
            self.visible = false;
        }
        self.until = None;
        self.monitor = None;
        self.screen_rect = None;
    }
}

#[cfg(feature = "game-safe")]
impl Drop for BoundedOsd {
    fn drop(&mut self) {
        self.hide();
        self.surface = None;
        if let Some(hwnd) = self.hwnd.take() {
            // SAFETY: Destroys our own popup window on shutdown.
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::DestroyWindow(hwnd);
            }
        }
    }
}
