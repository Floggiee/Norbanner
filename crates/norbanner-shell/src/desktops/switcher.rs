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
    animated_switch: Option<usize>,
}

impl Layout {
    fn for_build(build: u32) -> Option<Self> {
        let desktop_11 = GUID::from_u128(0x3f07f4be_b107_441a_af0f_39d82529072c);
        let modern = GUID::from_u128(0x53f5ca0b_158f_4124_900c_057158060b27);
        // Explorer's private interfaces vary by release. The service must
        // return the matching IID before we call through any of these slots.
        // See MScholtes/VirtualDesktop for the interface layouts by release.
        let (iid, desktop_iid, monitor_parameter, create, animated_switch) = match build {
            18362 | 18363 | 19041..=19045 => (
                GUID::from_u128(0xf31574d6_b682_4cdc_bd56_1827860abec6),
                GUID::from_u128(0xff72ffdd_be7e_43fc_9c03_ad81681e88e4),
                false,
                10,
                None,
            ),
            20348 => (
                GUID::from_u128(0x094afe11_44f2_4ba0_976f_29a97e263ee0),
                GUID::from_u128(0x62fdf88b_11ca_4afb_8bd8_2296dfae49e2),
                true,
                10,
                None,
            ),
            22000 => (
                GUID::from_u128(0xb2f925b9_5a0f_4d2e_9f4d_2b1507593c10),
                GUID::from_u128(0x536d3495_b208_4cc9_ae26_de8111275bf8),
                true,
                10,
                None,
            ),
            22621 | 22631 => (modern, desktop_11, false, 10, Some(21)),
            26100 | 26200 | 26300 => (modern, desktop_11, false, 11, Some(22)),
            _ => return None,
        };
        Some(Self {
            iid,
            desktop_iid,
            monitor_parameter,
            create,
            animated_switch,
        })
    }
}

struct Manager {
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
            Some(Self { interface, layout })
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

    fn destination(&self, desktops: &IObjectArray, index: usize) -> Result<IUnknown> {
        // SAFETY: The array comes from GetDesktops and contains this build's
        // desktop interfaces. IObjectArray::GetAt<T> hard-codes T's IID.
        let count = unsafe { desktops.GetCount()? } as usize;
        if index < count {
            let mut desktop = ptr::null_mut();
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
                return Ok(IUnknown::from_raw(desktop));
            }
        }
        for _ in count..index {
            self.output::<IUnknown>(self.layout.create)?;
        }
        self.output(self.layout.create)
    }
}

pub(super) fn available() -> bool {
    Manager::open().is_some_and(|manager| {
        manager.output::<IObjectArray>(7).is_ok_and(|desktops| {
            // SAFETY: This array was returned by Explorer's GetDesktops.
            let has_desktops = unsafe { desktops.GetCount().is_ok_and(|count| count > 0) };
            has_desktops && manager.destination(&desktops, 0).is_ok()
        })
    })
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
        unsafe { CoUninitialize() };
        assert!(available);
        Ok(())
    }
}
