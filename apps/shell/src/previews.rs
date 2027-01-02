//! Small pictures of windows for the windows panel, taken when it opens.
//!
//! `PrintWindow` with full-content rendering asks each window to draw
//! itself (GPU-drawn apps included) into a bitmap, which is scaled down to
//! a thumbnail. It runs on a worker thread: a window that does not answer
//! delays only its own picture, never the shell.
//!
//! Under `--features game-safe`, `PrintWindow` is compiled out completely so
//! no live pixel capture API exists in the binary; instead, [`DwmPreviewHost`]
//! uses Windows' standard DWM Thumbnail API (`DwmRegisterThumbnail`) so the
//! desktop compositor renders live previews directly without CPU pixel readback.

#[cfg(not(feature = "game-safe"))]
use norbanner_shell::icons::IconImage;

/// Centers a `src_w × src_h` source aspect ratio inside `dst`.
#[cfg_attr(
    not(feature = "game-safe"),
    expect(dead_code, reason = "used by game-safe DWM thumbnails and unit tests")
)]
fn aspect_fit_rect(
    src_w: i32,
    src_h: i32,
    dst: windows::Win32::Foundation::RECT,
) -> windows::Win32::Foundation::RECT {
    let dw = (dst.right - dst.left).max(1);
    let dh = (dst.bottom - dst.top).max(1);
    if src_w <= 0 || src_h <= 0 {
        return dst;
    }
    let fit = (dw as f32 / src_w as f32).min(dh as f32 / src_h as f32);
    let w = ((src_w as f32 * fit).round() as i32).clamp(1, dw);
    let h = ((src_h as f32 * fit).round() as i32).clamp(1, dh);
    let left = dst.left + (dw - w) / 2;
    let top = dst.top + (dh - h) / 2;
    windows::Win32::Foundation::RECT {
        left,
        top,
        right: left + w,
        bottom: top + h,
    }
}

/// Click-through, no-activate host window that lets DWM composite live window
/// thumbnails directly over the hover preview card without `PrintWindow` or
/// `BitBlt` pixel capture.
#[cfg(feature = "game-safe")]
#[derive(Default)]
pub struct DwmPreviewHost {
    hwnd: Option<windows::Win32::Foundation::HWND>,
    thumbs: std::collections::HashMap<isize, isize>,
    last_dests: std::collections::HashMap<isize, (windows::Win32::Foundation::RECT, u8)>,
    last_bounds: Option<windows::Win32::Foundation::RECT>,
    visible: bool,
}

#[cfg(feature = "game-safe")]
impl DwmPreviewHost {
    fn ensure_window(&mut self) -> Option<windows::Win32::Foundation::HWND> {
        use std::sync::Once;
        use windows::{
            Win32::{
                Foundation::{COLORREF, HWND, LPARAM, LRESULT, WPARAM},
                Graphics::Gdi::{BLACK_BRUSH, GetStockObject, HBRUSH},
                System::LibraryLoader::GetModuleHandleW,
                UI::WindowsAndMessaging::{
                    CreateWindowExW, DefWindowProcW, HTTRANSPARENT, LWA_COLORKEY, MA_NOACTIVATE,
                    RegisterClassW, SetLayeredWindowAttributes, WM_MOUSEACTIVATE, WM_NCHITTEST,
                    WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
                    WS_EX_TRANSPARENT, WS_POPUP,
                },
            },
            core::w,
        };

        if let Some(hwnd) = self.hwnd {
            return Some(hwnd);
        }

        unsafe extern "system" fn wndproc(
            hwnd: HWND,
            msg: u32,
            wparam: WPARAM,
            lparam: LPARAM,
        ) -> LRESULT {
            match msg {
                WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
                WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
                // SAFETY: Default window procedure for our own host window.
                _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
            }
        }

        static REGISTER: Once = Once::new();
        let class = w!("NorbannerDwmPreview");
        // SAFETY: Registers a window class and creates our own click-through
        // color-keyed popup window (never activated, no redirection suppression).
        let hwnd = unsafe {
            let instance = GetModuleHandleW(None).ok()?;
            REGISTER.call_once(|| {
                let wc = WNDCLASSW {
                    lpfnWndProc: Some(wndproc),
                    hInstance: instance.into(),
                    hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0),
                    lpszClassName: class,
                    ..Default::default()
                };
                let _ = RegisterClassW(&wc);
            });
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW
                    | WS_EX_TOPMOST
                    | WS_EX_NOACTIVATE
                    | WS_EX_TRANSPARENT
                    | WS_EX_LAYERED,
                class,
                w!("NorbannerPreview"),
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                Some(instance.into()),
                None,
            )
            .ok()?;
            // Color-key black pixels transparent so only DWM thumbnails show.
            let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_COLORKEY);
            hwnd
        };
        self.hwnd = Some(hwnd);
        Some(hwnd)
    }

    /// Synchronizes DWM thumbnails with the currently rendered hover preview
    /// slots on a non-fullscreen screen. Protected/fullscreen PIDs and
    /// minimized windows are skipped.
    pub fn sync(
        &mut self,
        screen_rect: windows::Win32::Foundation::RECT,
        scale: f32,
        alpha: f32,
        slots: &[(isize, norbanner_core::geom::Rect)],
    ) {
        use windows::{
            Win32::{
                Foundation::{HWND, RECT},
                Graphics::Dwm::{
                    DWM_THUMBNAIL_PROPERTIES, DWM_TNP_OPACITY, DWM_TNP_RECTDESTINATION,
                    DWM_TNP_VISIBLE, DwmQueryThumbnailSourceSize, DwmRegisterThumbnail,
                    DwmUnregisterThumbnail, DwmUpdateThumbnailProperties,
                },
                UI::WindowsAndMessaging::{
                    GetWindowThreadProcessId, HWND_TOPMOST, IsIconic, IsWindow, SWP_NOACTIVATE,
                    SWP_SHOWWINDOW, SetWindowPos,
                },
            },
            core::BOOL,
        };

        if slots.is_empty() || alpha <= 0.02 {
            self.hide();
            return;
        }

        let mut valid: Vec<(isize, RECT)> = Vec::with_capacity(slots.len());
        for &(src_raw, rect) in slots {
            let src = HWND(src_raw as *mut _);
            // SAFETY: Read-only window state and PID queries.
            let skip = unsafe {
                if !IsWindow(Some(src)).as_bool() || IsIconic(src).as_bool() {
                    true
                } else {
                    let mut pid = 0u32;
                    GetWindowThreadProcessId(src, Some(&raw mut pid));
                    norbanner_shell::tracker::is_protected_pid(pid)
                        || norbanner_shell::tracker::is_fullscreen_pid(pid)
                }
            };
            if skip {
                continue;
            }
            let left = screen_rect.left + (rect.x * scale).round() as i32;
            let top = screen_rect.top + (rect.y * scale).round() as i32;
            let right = screen_rect.left + (rect.right() * scale).round() as i32;
            let bottom = screen_rect.top + (rect.bottom() * scale).round() as i32;
            if right > left && bottom > top {
                valid.push((
                    src_raw,
                    RECT {
                        left,
                        top,
                        right,
                        bottom,
                    },
                ));
            }
        }

        if valid.is_empty() {
            self.hide();
            return;
        }

        let Some(host) = self.ensure_window() else {
            return;
        };

        let mut bounds = valid[0].1;
        for &(_, r) in &valid[1..] {
            bounds.left = bounds.left.min(r.left);
            bounds.top = bounds.top.min(r.top);
            bounds.right = bounds.right.max(r.right);
            bounds.bottom = bounds.bottom.max(r.bottom);
        }

        if !self.visible || self.last_bounds != Some(bounds) {
            // SAFETY: Repositions our own click-through host window without focus.
            unsafe {
                let _ = SetWindowPos(
                    host,
                    Some(HWND_TOPMOST),
                    bounds.left,
                    bounds.top,
                    (bounds.right - bounds.left).max(1),
                    (bounds.bottom - bounds.top).max(1),
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            }
            self.visible = true;
            self.last_bounds = Some(bounds);
        }

        self.thumbs.retain(|&src, &mut thumb| {
            let keep = valid.iter().any(|&(s, _)| s == src);
            if !keep {
                // SAFETY: Unregisters a DWM thumbnail handle owned by us.
                unsafe {
                    let _ = DwmUnregisterThumbnail(thumb);
                }
                self.last_dests.remove(&src);
            }
            keep
        });

        let opacity = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
        let mut stale = Vec::new();
        for &(src_raw, phys) in &valid {
            let local = RECT {
                left: phys.left - bounds.left,
                top: phys.top - bounds.top,
                right: phys.right - bounds.left,
                bottom: phys.bottom - bounds.top,
            };
            let existed = self.thumbs.contains_key(&src_raw);
            if existed && self.last_dests.get(&src_raw) == Some(&(local, opacity)) {
                continue;
            }
            let thumb = match self.thumbs.get(&src_raw).copied() {
                Some(existing) => existing,
                None => {
                    // SAFETY: Registers a compositor-only DWM thumbnail onto our host.
                    match unsafe { DwmRegisterThumbnail(host, HWND(src_raw as *mut _)) } {
                        Ok(handle) => {
                            self.thumbs.insert(src_raw, handle);
                            handle
                        }
                        Err(_) => continue,
                    }
                }
            };
            // SAFETY: Queries source size and updates destination rect/opacity.
            let updated = unsafe {
                let fitted = DwmQueryThumbnailSourceSize(thumb)
                    .map_or(local, |size| aspect_fit_rect(size.cx, size.cy, local));
                let props = DWM_THUMBNAIL_PROPERTIES {
                    dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_OPACITY | DWM_TNP_VISIBLE,
                    rcDestination: fitted,
                    opacity,
                    fVisible: BOOL(1),
                    ..Default::default()
                };
                DwmUpdateThumbnailProperties(thumb, &raw const props).is_ok()
            };
            if updated {
                self.last_dests.insert(src_raw, (local, opacity));
            } else {
                stale.push(src_raw);
            }
        }
        for src_raw in stale {
            if let Some(thumb) = self.thumbs.remove(&src_raw) {
                // SAFETY: Unregisters a failed/stale DWM thumbnail owned by us.
                unsafe {
                    let _ = DwmUnregisterThumbnail(thumb);
                }
            }
            self.last_dests.remove(&src_raw);
        }
    }

    pub fn hide(&mut self) {
        use windows::Win32::{
            Graphics::Dwm::DwmUnregisterThumbnail,
            UI::WindowsAndMessaging::{SW_HIDE, ShowWindow},
        };
        if !self.thumbs.is_empty() {
            for (_, thumb) in self.thumbs.drain() {
                // SAFETY: Unregisters DWM thumbnail owned by us.
                unsafe {
                    let _ = DwmUnregisterThumbnail(thumb);
                }
            }
        }
        self.last_dests.clear();
        self.last_bounds = None;
        if self.visible {
            if let Some(host) = self.hwnd {
                // SAFETY: Hides our own host window.
                unsafe {
                    let _ = ShowWindow(host, SW_HIDE);
                }
            }
            self.visible = false;
        }
    }
}

#[cfg(feature = "game-safe")]
impl Drop for DwmPreviewHost {
    fn drop(&mut self) {
        self.hide();
        if let Some(host) = self.hwnd.take() {
            // SAFETY: Destroys our own host window on shutdown.
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::DestroyWindow(host);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::aspect_fit_rect;
    use windows::Win32::Foundation::RECT;

    #[test]
    fn aspect_fit_centers_wide_and_tall_sources() {
        let dst = RECT {
            left: 10,
            top: 20,
            right: 170,
            bottom: 110,
        };
        // 16:9 inside 160x90 fills cleanly.
        assert_eq!(aspect_fit_rect(1920, 1080, dst), dst);
        // Square 100x100 inside 160x90 fits height (90x90) centered horizontally.
        assert_eq!(
            aspect_fit_rect(100, 100, dst),
            RECT {
                left: 45,
                top: 20,
                right: 135,
                bottom: 110,
            }
        );
    }
}

/// A picture of `hwnd`, or `None` if it is minimized or cannot draw itself.
#[cfg(not(feature = "game-safe"))]
pub fn capture(hwnd: isize) -> Option<IconImage> {
    use windows::Win32::{
        Foundation::{HWND, RECT},
        Graphics::Gdi::{
            BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleBitmap, CreateCompatibleDC,
            CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, HALFTONE, HGDIOBJ,
            ReleaseDC, SRCCOPY, SelectObject, SetStretchBltMode, StretchBlt,
        },
        Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow},
        UI::WindowsAndMessaging::{GetWindowRect, IsIconic, PW_RENDERFULLCONTENT},
    };

    /// Thumbnails are at most this wide and tall, in pixels.
    const MAX_W: i32 = 360;
    const MAX_H: i32 = 220;

    let window = HWND(hwnd as *mut _);
    // SAFETY: Plain GDI on objects created and released here; `bits` points
    // into the DIB section, which lives until it is deleted below.
    unsafe {
        if IsIconic(window).as_bool() {
            return None;
        }
        let mut rect = RECT::default();
        GetWindowRect(window, &raw mut rect).ok()?;
        let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
        if w < 8 || h < 8 || w > 16_384 || h > 16_384 {
            return None;
        }
        let scale = (MAX_W as f32 / w as f32)
            .min(MAX_H as f32 / h as f32)
            .min(1.0);
        let (tw, th) = (
            ((w as f32 * scale) as i32).max(1),
            ((h as f32 * scale) as i32).max(1),
        );

        let screen = GetDC(None);
        let full_dc = CreateCompatibleDC(Some(screen));
        let full = CreateCompatibleBitmap(screen, w, h);
        let small_dc = CreateCompatibleDC(Some(screen));
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: tw,
                // Negative: rows top to bottom.
                biHeight: -th,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let small = CreateDIBSection(
            Some(screen),
            &raw const info,
            DIB_RGB_COLORS,
            &raw mut bits,
            None,
            0,
        );

        let mut image = None;
        if let Ok(small) = small {
            if !full.is_invalid()
                && !bits.is_null()
                && !screen.is_invalid()
                && !full_dc.is_invalid()
                && !small_dc.is_invalid()
            {
                let old_full = SelectObject(full_dc, HGDIOBJ(full.0));
                let old_small = SelectObject(small_dc, HGDIOBJ(small.0));
                if PrintWindow(window, full_dc, PRINT_WINDOW_FLAGS(PW_RENDERFULLCONTENT)).as_bool() {
                    SetStretchBltMode(small_dc, HALFTONE);
                    if StretchBlt(small_dc, 0, 0, tw, th, Some(full_dc), 0, 0, w, h, SRCCOPY)
                        .as_bool()
                    {
                        let len = (tw * th * 4) as usize;
                        let mut bgra = std::slice::from_raw_parts(bits.cast::<u8>(), len).to_vec();
                        // GDI leaves alpha undefined; a window is opaque.
                        for px in bgra.as_chunks_mut::<4>().0 {
                            px[3] = 255;
                        }
                        // A window that drew nothing comes back all black.
                        if bgra
                            .as_chunks::<4>()
                            .0
                            .iter()
                            .any(|px| px[0] | px[1] | px[2] != 0)
                        {
                            image = Some(IconImage {
                                width: tw as u32,
                                height: th as u32,
                                bgra,
                            });
                        }
                    }
                }
                SelectObject(full_dc, old_full);
                SelectObject(small_dc, old_small);
            }
            let _ = DeleteObject(HGDIOBJ(small.0));
        }
        if !full.is_invalid() {
            let _ = DeleteObject(HGDIOBJ(full.0));
        }
        if !small_dc.is_invalid() {
            let _ = DeleteDC(small_dc);
        }
        if !full_dc.is_invalid() {
            let _ = DeleteDC(full_dc);
        }
        if !screen.is_invalid() {
            ReleaseDC(None, screen);
        }
        image
    }
}
