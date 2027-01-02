use std::{ffi::c_void, mem::transmute, ptr};

use windows::{
    Win32::{
        Foundation::E_POINTER,
        System::Com::{CLSCTX_LOCAL_SERVER, CoCreateInstance, IServiceProvider},
        UI::{
            Shell::Common::IObjectArray,
            WindowsAndMessaging::{
                SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
                SystemParametersInfoW,
            },
        },
    },
    core::{BOOL, GUID, HRESULT, IUnknown, Interface, Result},
};

const IMMERSIVE_SHELL: GUID = GUID::from_u128(0xc2f03a33_21f5_47fa_b4bb_156362a2f239);
const MANAGER_SERVICE: GUID = GUID::from_u128(0xc5e0cdca_7b6e_41b2_9fc4_d93975cc467b);

struct Layout {
    iid: GUID,
    desktop_iid: GUID,
    monitor_parameter: bool,
    create: usize,
    move_desktop: Option<usize>,
    remove_desktop: Option<usize>,
    set_name: Option<usize>,
    animated_switch: Option<usize>,
}

impl Layout {
    fn for_build(build: u32) -> Option<Self> {
        let desktop_11 = GUID::from_u128(0x3f07f4be_b107_441a_af0f_39d82529072c);
        let modern = GUID::from_u128(0x53f5ca0b_158f_4124_900c_057158060b27);
        // Explorer's private interfaces vary by release. The service must
        // return the matching IID before we call through any of these slots.
        // See MScholtes/VirtualDesktop for the interface layouts by release.
        let (
            iid,
            desktop_iid,
            monitor_parameter,
            create,
            move_desktop,
            remove_desktop,
            set_name,
            animated_switch,
        ) = match build {
            18362 | 18363 | 19041..=19045 => (
                GUID::from_u128(0xf31574d6_b682_4cdc_bd56_1827860abec6),
                GUID::from_u128(0xff72ffdd_be7e_43fc_9c03_ad81681e88e4),
                false,
                10,
                None,
                None,
                None,
                None,
            ),
            20348 => (
                GUID::from_u128(0x094afe11_44f2_4ba0_976f_29a97e263ee0),
                GUID::from_u128(0x62fdf88b_11ca_4afb_8bd8_2296dfae49e2),
                true,
                10,
                None,
                None,
                None,
                None,
            ),
            22000 => (
                GUID::from_u128(0xb2f925b9_5a0f_4d2e_9f4d_2b1507593c10),
                GUID::from_u128(0x536d3495_b208_4cc9_ae26_de8111275bf8),
                true,
                10,
                Some(11),
                Some(12),
                Some(15),
                None,
            ),
            22621 | 22631 => (
                modern,
                desktop_11,
                false,
                10,
                Some(11),
                Some(12),
                Some(15),
                Some(21),
            ),
            26100 | 26200 | 26300 => (
                modern,
                desktop_11,
                false,
                11,
                Some(12),
                Some(13),
                Some(16),
                Some(22),
            ),
            _ => return None,
        };
        Some(Self {
            iid,
            desktop_iid,
            monitor_parameter,
            create,
            move_desktop,
            remove_desktop,
            set_name,
            animated_switch,
        })
    }
}

struct Manager {
    provider: IServiceProvider,
    interface: IUnknown,
    layout: Layout,
}

impl Manager {
    fn open() -> Option<Self> {
        let mut layout = Layout::for_build(crate::system::windows_build_number()?)?;
        // SAFETY: The calling UI thread has initialized COM. QueryService
        // returns an owned interface pointer for the IID we requested.
        unsafe {
            let provider: IServiceProvider =
                CoCreateInstance(&IMMERSIVE_SHELL, None, CLSCTX_LOCAL_SERVER).ok()?;
            let query = |layout: &Layout| {
                let mut raw = ptr::null_mut();
                (Interface::vtable(&provider).QueryService)(
                    Interface::as_raw(&provider),
                    &MANAGER_SERVICE,
                    &layout.iid,
                    &mut raw,
                )
                .ok()
                .ok()?;
                (!raw.is_null()).then(|| IUnknown::from_raw(raw))
            };
            let interface = query(&layout).or_else(|| {
                if layout.animated_switch != Some(21) {
                    return None;
                }
                // Early 22H2/23H2 had a different IID and no animated slot.
                layout.iid = GUID::from_u128(0xa3175f2d_239c_4bd2_8aa0_eeba8b0b138e);
                layout.animated_switch = None;
                query(&layout)
            })?;
            Some(Self {
                provider,
                interface,
                layout,
            })
        }
    }

    fn output<T: Interface>(&self, slot: usize) -> Result<T> {
        let this = self.interface.as_raw();
        let mut output = ptr::null_mut::<c_void>();
        // SAFETY: GetDesktops and CreateDesktop return a COM pointer through
        // the final argument. Older layouts take a null monitor before it.
        unsafe {
            let method = (*this.cast::<*const *const c_void>()).add(slot).read();
            if self.layout.monitor_parameter {
                let call: unsafe extern "system" fn(_, _, _) -> HRESULT = transmute(method);
                call(this, ptr::null_mut::<c_void>(), &mut output).ok()?;
            } else {
                let call: unsafe extern "system" fn(_, _) -> HRESULT = transmute(method);
                call(this, &mut output).ok()?;
            }
            if output.is_null() {
                return Err(E_POINTER.into());
            }
            Ok(T::from_raw(output))
        }
    }

    fn switch_to(&self, desktop: &IUnknown, animate: bool) -> Result<()> {
        let mut system_animate = BOOL(1);
        // SAFETY: SPI_GETCLIENTAREAANIMATION writes a BOOL.
        unsafe {
            let _ = SystemParametersInfoW(
                SPI_GETCLIENTAREAANIMATION,
                0,
                Some(ptr::from_mut(&mut system_animate).cast()),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            );
        }
        let slot = self
            .layout
            .animated_switch
            .filter(|_| animate && system_animate.as_bool())
            .unwrap_or(9);
        let this = self.interface.as_raw();
        // SAFETY: Both switching methods take the desktop interface
        // returned by Explorer. The monitor argument is present only on the
        // older monitor-aware versions of regular SwitchDesktop.
        unsafe {
            let method = (*this.cast::<*const *const c_void>()).add(slot).read();
            if self.layout.monitor_parameter {
                let call: unsafe extern "system" fn(_, _, _) -> HRESULT = transmute(method);
                call(this, ptr::null_mut::<c_void>(), desktop.as_raw()).ok()
            } else {
                let call: unsafe extern "system" fn(_, _) -> HRESULT = transmute(method);
                call(this, desktop.as_raw()).ok()
            }
        }
    }

    fn existing(&self, desktops: &IObjectArray, index: usize) -> Result<IUnknown> {
        let mut desktop = ptr::null_mut();
        // SAFETY: Explorer checks the index and returns the requested desktop IID.
        unsafe {
            (desktops.vtable().GetAt)(
                desktops.as_raw(),
                index as u32,
                &self.layout.desktop_iid,
                &mut desktop,
            )
            .ok()?;
            if desktop.is_null() {
                return Err(E_POINTER.into());
            }
            Ok(IUnknown::from_raw(desktop))
        }
    }

    fn destination(&self, desktops: &IObjectArray, index: usize) -> Result<IUnknown> {
        // SAFETY: The array comes from GetDesktops and contains this build's
        // desktop interfaces. IObjectArray::GetAt<T> hard-codes T's IID.
        let count = unsafe { desktops.GetCount()? } as usize;
        if index < count {
            return self.existing(desktops, index);
        }
        for _ in count..index {
            self.output::<IUnknown>(self.layout.create)?;
        }
        self.output(self.layout.create)
    }
    fn find_by_id(&self, desktops: &IObjectArray, target: GUID) -> Result<IUnknown> {
        use windows::Win32::Foundation::E_FAIL;
        // SAFETY: The array and desktop interfaces come from the version-checked
        // manager above. IVirtualDesktop::GetId follows IsViewVisible on each IID.
        unsafe {
            for i in 0..desktops.GetCount()? {
                let item = self.existing(desktops, i as usize)?;
                let raw = item.as_raw();
                let get_id: unsafe extern "system" fn(*mut c_void, *mut GUID) -> HRESULT =
                    transmute((*raw.cast::<*const *const c_void>()).add(4).read());
                let mut id = GUID::default();
                get_id(raw, &mut id).ok()?;
                if id == target {
                    return Ok(item);
                }
            }
            Err(E_FAIL.into())
        }
    }
}

/// Move the selected windows without switching or creating desktops. A closed
/// window in a group does not prevent the remaining windows from moving.
pub fn move_windows(windows: &[isize], target: GUID) -> Result<()> {
    use windows::Win32::Foundation::E_NOINTERFACE;
    let manager = Manager::open().ok_or(E_NOINTERFACE)?;
    let desktops = manager.output::<IObjectArray>(7)?;
    let desktop = manager.find_by_id(&desktops, target)?;
    let views = application_views(&manager.provider)?;
    let this = manager.interface.as_raw();
    // SAFETY: MoveViewToDesktop follows GetCount on every supported manager.
    let move_view: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut c_void) -> HRESULT =
        unsafe { transmute((*this.cast::<*const *const c_void>()).add(4).read()) };
    let mut result = Ok(());
    for &hwnd in windows {
        if let Err(error) = application_view(&views, hwnd).and_then(|view| {
            // SAFETY: Both Explorer interfaces live through the call.
            unsafe { move_view(this, view.as_raw(), desktop.as_raw()).ok() }
        }) {
            result = Err(error);
        }
    }
    result
}

fn application_views(provider: &IServiceProvider) -> Result<IUnknown> {
    const VIEWS: GUID = GUID::from_u128(0x1841c6d7_4f9d_42c0_af41_8747538f10e5);
    // SAFETY: Query the exact IApplicationViewCollection IID. The returned
    // pointer owns one reference and has the standard IUnknown prefix.
    unsafe {
        let mut raw = ptr::null_mut();
        (provider.vtable().QueryService)(provider.as_raw(), &VIEWS, &VIEWS, &mut raw).ok()?;
        if raw.is_null() {
            return Err(E_POINTER.into());
        }
        Ok(IUnknown::from_raw(raw))
    }
}

fn application_view(views: &IUnknown, hwnd: isize) -> Result<IUnknown> {
    // SAFETY: GetViewForHwnd follows the three GetViews methods on the
    // collection returned by application_views. It returns an owned view.
    unsafe {
        let raw = views.as_raw();
        let get_view: unsafe extern "system" fn(*mut c_void, isize, *mut *mut c_void) -> HRESULT =
            transmute((*raw.cast::<*const *const c_void>()).add(6).read());
        let mut view = ptr::null_mut();
        get_view(raw, hwnd, &mut view).ok()?;
        if view.is_null() {
            return Err(E_POINTER.into());
        }
        Ok(IUnknown::from_raw(view))
    }
}

mod sharing;
pub use sharing::DesktopSharing;

pub(super) fn available() -> bool {
    Manager::open().is_some_and(|manager| {
        manager.output::<IObjectArray>(7).is_ok_and(|desktops| {
            // SAFETY: This array was returned by Explorer's GetDesktops.
            let has_desktops = unsafe { desktops.GetCount().is_ok_and(|count| count > 0) };
            has_desktops && manager.destination(&desktops, 0).is_ok()
        })
    })
}

pub(super) fn create() -> Option<Result<()>> {
    let manager = Manager::open()?;
    Some(manager.output::<IUnknown>(manager.layout.create).map(|_| ()))
}

/// Renames virtual desktop `target` via Explorer's internal service on
/// supported Windows 11 builds.
pub fn rename(target: GUID, name: &str) -> Result<()> {
    use windows::Win32::Foundation::E_NOINTERFACE;
    let manager = Manager::open().ok_or(E_NOINTERFACE)?;
    let slot = manager.layout.set_name.ok_or(E_NOINTERFACE)?;
    let desktops = manager.output::<IObjectArray>(7)?;
    let desktop = manager.find_by_id(&desktops, target)?;
    let hname = windows::core::HSTRING::from(name);
    let this = manager.interface.as_raw();
    // SAFETY: `SetDesktopName` takes `(IVirtualDesktop*, HSTRING)` by value;
    // `windows::core::HSTRING` is layout-compatible with a WinRT `HSTRING`
    // pointer and stays alive for the duration of the call.
    unsafe {
        let raw_name = *ptr::from_ref(&hname).cast::<*mut c_void>();
        let set_name: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut c_void) -> HRESULT =
            transmute((*this.cast::<*const *const c_void>()).add(slot).read());
        set_name(this, desktop.as_raw(), raw_name).ok()
    }
}

/// Reorders virtual desktop `target` to `index` via Explorer's internal
/// service on supported Windows 11 builds.
pub fn reorder(target: GUID, index: usize) -> Result<()> {
    use windows::Win32::Foundation::E_NOINTERFACE;
    let manager = Manager::open().ok_or(E_NOINTERFACE)?;
    let slot = manager.layout.move_desktop.ok_or(E_NOINTERFACE)?;
    let desktops = manager.output::<IObjectArray>(7)?;
    // SAFETY: Returned by Explorer's `GetDesktops`.
    let count = unsafe { desktops.GetCount()? } as usize;
    if count == 0 {
        return Ok(());
    }
    let clamped = index.min(count - 1) as i32;
    let desktop = manager.find_by_id(&desktops, target)?;
    let this = manager.interface.as_raw();
    // SAFETY: `MoveDesktop` takes `(IVirtualDesktop*, HMONITOR, int nIndex)` on
    // monitor-aware layouts (Win11 21H2 build 22000) and `(IVirtualDesktop*, int)`
    // on later builds.
    unsafe {
        let method = (*this.cast::<*const *const c_void>()).add(slot).read();
        if manager.layout.monitor_parameter {
            let move_desktop: unsafe extern "system" fn(
                *mut c_void,
                *mut c_void,
                *mut c_void,
                i32,
            ) -> HRESULT = transmute(method);
            move_desktop(this, desktop.as_raw(), ptr::null_mut(), clamped).ok()
        } else {
            let move_desktop: unsafe extern "system" fn(*mut c_void, *mut c_void, i32) -> HRESULT =
                transmute(method);
            move_desktop(this, desktop.as_raw(), clamped).ok()
        }
    }
}

/// Removes virtual desktop `target` via Explorer's internal service on
/// supported Windows 11 builds, moving its windows to the adjacent fallback
/// desktop (never removing the last remaining desktop).
pub fn remove(target: GUID) -> Result<()> {
    use windows::Win32::Foundation::{E_FAIL, E_NOINTERFACE};
    let manager = Manager::open().ok_or(E_NOINTERFACE)?;
    let slot = manager.layout.remove_desktop.ok_or(E_NOINTERFACE)?;
    let desktops = manager.output::<IObjectArray>(7)?;
    // SAFETY: Returned by Explorer's `GetDesktops`.
    let count = unsafe { desktops.GetCount()? } as usize;
    if count <= 1 {
        return Err(E_FAIL.into());
    }
    let mut target_index = None;
    let mut target_obj = None;
    // SAFETY: Reads `IVirtualDesktop::GetId` on each version-checked desktop.
    unsafe {
        for i in 0..count {
            let item = manager.existing(&desktops, i)?;
            let raw = item.as_raw();
            let get_id: unsafe extern "system" fn(*mut c_void, *mut GUID) -> HRESULT =
                transmute((*raw.cast::<*const *const c_void>()).add(4).read());
            let mut id = GUID::default();
            get_id(raw, &mut id).ok()?;
            if id == target {
                target_index = Some(i);
                target_obj = Some(item);
                break;
            }
        }
    }
    let index = target_index.ok_or(E_FAIL)?;
    let desktop = target_obj.ok_or(E_FAIL)?;
    let fallback_index = if index > 0 { index - 1 } else { 1 };
    let fallback = manager.existing(&desktops, fallback_index)?;
    let this = manager.interface.as_raw();
    // SAFETY: `RemoveDesktop` takes `(IVirtualDesktop* remove, IVirtualDesktop* fallback)`.
    unsafe {
        let remove_desktop: unsafe extern "system" fn(
            *mut c_void,
            *mut c_void,
            *mut c_void,
        ) -> HRESULT = transmute((*this.cast::<*const *const c_void>()).add(slot).read());
        remove_desktop(this, desktop.as_raw(), fallback.as_raw()).ok()
    }
}

pub(super) fn go_to(index: usize, animate: bool) -> Option<Result<()>> {
    let manager = Manager::open()?;
    let desktops = manager.output::<IObjectArray>(7).ok()?;
    Some(
        manager
            .destination(&desktops, index)
            .and_then(|desktop| manager.switch_to(&desktop, animate)),
    )
}

#[cfg(test)]
mod tests {
    pub(super) fn with_fixture(
        test: impl FnOnce(isize) -> windows::core::Result<()>,
    ) -> windows::core::Result<()> {
        use windows::{
            Win32::{
                Foundation::HWND,
                System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize},
                UI::WindowsAndMessaging::*,
            },
            core::w,
        };
        struct Apartment;
        impl Drop for Apartment {
            fn drop(&mut self) {
                // SAFETY: Balanced with the successful initialization below.
                unsafe { CoUninitialize() };
            }
        }
        struct Fixture(HWND);
        impl Drop for Fixture {
            fn drop(&mut self) {
                // SAFETY: Only our test window, created on this thread.
                unsafe {
                    let _ = DestroyWindow(self.0);
                }
            }
        }
        // SAFETY: The apartment lives longer than all Explorer interfaces.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
        let _apartment = Apartment;
        // SAFETY: A stock top-level window shown off screen without taking focus.
        let window = unsafe {
            let fixture = Fixture(CreateWindowExW(
                WS_EX_APPWINDOW,
                w!("STATIC"),
                w!("Norbanner workspace test"),
                WS_OVERLAPPEDWINDOW,
                -30000,
                -30000,
                200,
                120,
                None,
                None,
                None,
                None,
            )?);
            let _ = ShowWindow(fixture.0, SW_SHOWNOACTIVATE);
            fixture
        };
        test(window.0.0 as isize)
    }

    #[test]
    #[ignore = "creates a temporary window and requires two existing Windows desktops"]
    fn moves_only_the_fixture_to_another_workspace() -> windows::core::Result<()> {
        with_fixture(|hwnd| {
            let desktops = super::super::read();
            let Some(target) = desktops
                .list
                .iter()
                .enumerate()
                .find(|(i, _)| *i != desktops.current)
                .map(|(_, d)| d.id)
            else {
                return Err(windows::core::Error::new(
                    windows::Win32::Foundation::E_FAIL,
                    "Two existing desktops required",
                ));
            };
            let Some(manager) = super::super::WindowDesktops::new() else {
                return Err(windows::Win32::Foundation::E_NOINTERFACE.into());
            };
            let wait_for = |id| {
                (0..50).any(|_| {
                    std::thread::sleep(std::time::Duration::from_millis(20));
                    manager.desktop_of(hwnd) == Some(id)
                })
            };
            assert!(wait_for(desktops.list[desktops.current].id));
            super::move_windows(&[hwnd], target)?;
            assert!(wait_for(target));
            Ok(())
        })
    }

    #[test]
    #[ignore = "requires the Windows Explorer desktop service in an interactive session"]
    fn opens_the_native_desktop_service() -> windows::core::Result<()> {
        use windows::Win32::System::Com::{
            COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize,
        };
        // SAFETY: Initializes COM for the test thread, and releases it after
        // the probe's COM objects have been dropped.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
        let available = super::available();
        // Resolve an existing GUID and the view collection without moving a window.
        let desktops = super::super::read();
        let probe = desktops
            .list
            .get(desktops.current)
            .map(|d| super::move_windows(&[], d.id));
        unsafe { CoUninitialize() };
        assert!(available);
        assert!(matches!(probe, Some(Ok(()))), "{probe:?}");
        Ok(())
    }
}
