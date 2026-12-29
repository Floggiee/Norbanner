//! Task View's two sharing options, queried only when opening the bar menu.

use super::{IMMERSIVE_SHELL, Layout, application_view, application_views};
use std::{ffi::c_void, mem::transmute};
use windows::{
    Win32::System::Com::{CLSCTX_LOCAL_SERVER, CoCreateInstance, CoTaskMemFree, IServiceProvider},
    core::{BOOL, GUID, HRESULT, IUnknown, IUnknown_Vtbl, Interface, PCWSTR, PWSTR, Result},
};

const PINNED_APPS: GUID = GUID::from_u128(0xb5a399e7_1c87_46b8_88e9_fc5747b171bd);

// Explorer's IVirtualDesktopPinnedApps layout (see VirtualDesktopAccessor).
#[windows_core::interface("4ce81583-1e4c-4632-a621-07a53543148f")]
unsafe trait IVirtualDesktopPinnedApps: IUnknown {
    unsafe fn is_app_pinned(&self, id: PCWSTR, pinned: *mut BOOL) -> HRESULT;
    unsafe fn pin_app(&self, id: PCWSTR) -> HRESULT;
    unsafe fn unpin_app(&self, id: PCWSTR) -> HRESULT;
    unsafe fn is_view_pinned(&self, view: *mut c_void, pinned: *mut BOOL) -> HRESULT;
    unsafe fn pin_view(&self, view: *mut c_void) -> HRESULT;
    unsafe fn unpin_view(&self, view: *mut c_void) -> HRESULT;
}

/// Keep Explorer's original view and application identity for the lifetime
/// of the menu. A reused HWND must never redirect the user's choice.
pub struct DesktopSharing {
    service: IVirtualDesktopPinnedApps,
    view: IUnknown,
    app: Option<(Vec<u16>, bool)>,
    window: Option<bool>,
}

impl DesktopSharing {
    #[must_use]
    pub fn for_windows(windows: &[isize]) -> Option<Self> {
        let (&first, rest) = windows.split_first()?;
        Layout::for_build(crate::system::windows_build_number()?)?;
        // SAFETY: Called on the shell's COM thread. QueryService requests
        // the pinned apps IID, and the collection returns live views.
        unsafe {
            let provider: IServiceProvider =
                CoCreateInstance(&IMMERSIVE_SHELL, None, CLSCTX_LOCAL_SERVER).ok()?;
            let service: IVirtualDesktopPinnedApps = provider.QueryService(&PINNED_APPS).ok()?;
            let views = application_views(&provider).ok()?;
            let view = application_view(&views, first).ok()?;
            let mut pinned = BOOL::default();
            let app = model_id(&view).and_then(|id| {
                service
                    .is_app_pinned(PCWSTR(id.as_ptr()), &mut pinned)
                    .ok()
                    .ok()?;
                Some((id, pinned.as_bool()))
            });
            let window = if rest.is_empty() && !app.as_ref().is_some_and(|(_, on)| *on) {
                let mut on = BOOL::default();
                service
                    .is_view_pinned(view.as_raw(), &mut on)
                    .ok()
                    .ok()
                    .map(|()| on.as_bool())
            } else {
                None
            };
            Some(Self {
                service,
                view,
                app,
                window,
            })
        }
    }

    pub fn app_shared(&self) -> Option<bool> {
        self.app.as_ref().map(|(_, on)| *on)
    }

    pub fn window_shared(&self) -> Option<bool> {
        self.window
    }

    pub fn toggle_app(&self) -> Result<()> {
        let Some((id, on)) = &self.app else {
            return Ok(());
        };
        let id = PCWSTR(id.as_ptr());
        // SAFETY: The nul-terminated model ID is owned by self.
        unsafe {
            if *on {
                self.service.unpin_app(id)
            } else {
                self.service.pin_app(id)
            }
            .ok()
        }
    }

    pub fn toggle_window(&self) -> Result<()> {
        let Some(on) = self.window else { return Ok(()) };
        // SAFETY: The original IApplicationView is retained by self.
        unsafe {
            if on {
                self.service.unpin_view(self.view.as_raw())
            } else {
                self.service.pin_view(self.view.as_raw())
            }
            .ok()
        }
    }
}

// Norbanner shortcut IDs can be paths. Explorer requires the view's AUMID.
fn model_id(view: &IUnknown) -> Option<Vec<u16>> {
    // SAFETY: On supported builds IApplicationView::GetAppUserModelId is
    // slot 17 including IInspectable. Copy and free its COM-allocated string.
    unsafe {
        let raw = view.as_raw();
        let get: unsafe extern "system" fn(*mut c_void, *mut PWSTR) -> HRESULT =
            transmute((*raw.cast::<*const *const c_void>()).add(17).read());
        let mut id = PWSTR::null();
        get(raw, &mut id).ok().ok()?;
        if id.is_null() {
            return None;
        }
        let mut result = id.as_wide().to_vec();
        CoTaskMemFree(Some(id.0.cast()));
        if result.is_empty() {
            return None;
        }
        result.push(0);
        Some(result)
    }
}

#[test]
#[ignore = "requires Explorer; run alone with a dedicated test app identity"]
fn native_sharing_round_trip() -> Result<()> {
    use windows::{Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID, core::w};
    let identity = w!("Norbanner.Tests.DesktopSharing");
    // SAFETY: Only this isolated test process gets the fixture identity.
    unsafe { SetCurrentProcessExplicitAppUserModelID(identity)? };
    super::tests::with_fixture(|hwnd| {
        let read = || DesktopSharing::for_windows(&[hwnd]).expect("test window in Task View");
        let initial = (0..50)
            .find_map(|_| {
                std::thread::sleep(std::time::Duration::from_millis(20));
                DesktopSharing::for_windows(&[hwnd])
            })
            .expect("Explorer sharing service");
        // Never change a real application's sharing preference.
        let (id, on) = initial.app.as_ref().expect("application identity");
        assert_eq!(
            String::from_utf16_lossy(&id[..id.len() - 1]),
            "Norbanner.Tests.DesktopSharing"
        );
        assert!(!on);
        assert_eq!(initial.window_shared(), Some(false));
        initial.toggle_window()?;
        let shared = read();
        shared.toggle_window()?;
        assert_eq!(shared.window_shared(), Some(true));
        assert_eq!(read().window_shared(), Some(false));
        initial.toggle_app()?;
        let shared = DesktopSharing::for_windows(&[hwnd]);
        // SAFETY: Always remove the dedicated test identity before assertions.
        unsafe { initial.service.unpin_app(identity).ok()? };
        assert_eq!(shared.unwrap().app_shared(), Some(true));
        assert_eq!(read().app_shared(), Some(false));
        Ok(())
    })
}
