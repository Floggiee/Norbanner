//! Default actions only. The toast's launch string belongs to the sender.
use windows::{
    Win32::{
        Storage::EnhancedStorage::PKEY_AppUserModel_ToastActivatorCLSID,
        System::{
            Com::{
                CLSCTX_LOCAL_SERVER, CLSIDFromString, COINIT_MULTITHREADED,
                CoAllowSetForegroundWindow, CoCreateInstance, CoInitializeEx, CoUninitialize,
            },
            Registry::{HKEY_CLASSES_ROOT, RRF_RT_REG_SZ, RegGetValueW},
        },
        UI::{
            Notifications::INotificationActivationCallback,
            Shell::{IShellItem2, SHCreateItemFromParsingName},
        },
    },
    core::{GUID, HSTRING, PCWSTR, w},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Activation {
    sender: String,
    launch: String,
}

impl Activation {
    pub(super) fn new(sender: &str, kind: Option<&str>, launch: String) -> Option<Self> {
        if sender.is_empty()
            || sender.contains(['\\', '/', ':', '\0'])
            || launch.trim().is_empty()
            || launch.contains('\0')
        {
            return None;
        }
        matches!(kind, None | Some("foreground")).then(|| Self {
            sender: sender.to_owned(),
            launch,
        })
    }

    pub(crate) fn invoke(&self) -> bool {
        // SAFETY: Balance COM on this dedicated worker after dropping the handler.
        unsafe {
            if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
                return false;
            }
            let handled = self.activate();
            CoUninitialize();
            handled
        }
    }

    fn activate(&self) -> bool {
        let Self { sender, launch } = self;
        let Some(class) = registered_class(sender) else {
            return false;
        };
        // SAFETY: Only the sender's registered out-of-process toast
        // handler receives its own arguments. Both strings live through the call.
        unsafe {
            let Ok(handler) = CoCreateInstance::<_, INotificationActivationCallback>(
                &class,
                None,
                CLSCTX_LOCAL_SERVER,
            ) else {
                return false;
            };
            // Grant foreground permission only to this click's handler.
            let _ = CoAllowSetForegroundWindow(&handler, None);
            handler
                .Activate(&HSTRING::from(sender), &HSTRING::from(launch), &[])
                .is_ok()
        }
    }
}

fn registered_class(sender: &str) -> Option<GUID> {
    let key = HSTRING::from(format!(r"AppUserModelId\{sender}"));
    let mut buffer = [0u16; 40];
    let mut size = size_of_val(&buffer) as u32;
    // SAFETY: RegGetValueW checks the byte capacity and terminates REG_SZ.
    // The fallback reads the installed shortcut's property on this COM thread.
    unsafe {
        if RegGetValueW(
            HKEY_CLASSES_ROOT,
            &key,
            w!("CustomActivator"),
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut size),
        )
        .is_ok()
            && buffer[0] == u16::from(b'{')
        {
            return CLSIDFromString(PCWSTR(buffer.as_ptr())).ok();
        }
        let path = HSTRING::from(format!(r"shell:AppsFolder\{sender}"));
        let item: IShellItem2 = SHCreateItemFromParsingName(&path, None).ok()?;
        item.GetCLSID(&PKEY_AppUserModel_ToastActivatorCLSID).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skip_background_actions_and_missing_context() {
        assert!(Activation::new("App", Some("protocol"), "example:target".into()).is_none());
        assert!(Activation::new("App", Some("background"), "delete".into()).is_none());
        assert!(Activation::new("App", None, String::new()).is_none());
        assert!(Activation::new(r"App\Other", None, "launch".into()).is_none());
    }
}
