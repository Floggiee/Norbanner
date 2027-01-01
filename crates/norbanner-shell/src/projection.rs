//! Which screens show the picture, as Windows' own `Win+P` chooses it: only
//! this one, the same on both, one desktop over both, or only the second.

use windows::Win32::{
    Devices::Display::{
        DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_TOPOLOGY_CLONE,
        DISPLAYCONFIG_TOPOLOGY_EXTEND, DISPLAYCONFIG_TOPOLOGY_EXTERNAL, DISPLAYCONFIG_TOPOLOGY_ID,
        DISPLAYCONFIG_TOPOLOGY_INTERNAL, GetDisplayConfigBufferSizes, QDC_ALL_PATHS,
        QDC_DATABASE_CURRENT, QUERY_DISPLAY_CONFIG_FLAGS, QueryDisplayConfig, SDC_APPLY,
        SDC_TOPOLOGY_CLONE, SDC_TOPOLOGY_EXTEND, SDC_TOPOLOGY_EXTERNAL, SDC_TOPOLOGY_INTERNAL,
        SetDisplayConfig,
    },
    Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Projection {
    /// Only the computer's own screen.
    Internal,
    /// The same on every screen.
    Clone,
    /// One desktop over every screen.
    Extend,
    /// Only the second screen.
    External,
}

impl Projection {
    pub const ALL: [Self; 4] = [Self::Internal, Self::Clone, Self::Extend, Self::External];

    fn of(id: DISPLAYCONFIG_TOPOLOGY_ID) -> Option<Self> {
        match id {
            DISPLAYCONFIG_TOPOLOGY_INTERNAL => Some(Self::Internal),
            DISPLAYCONFIG_TOPOLOGY_CLONE => Some(Self::Clone),
            DISPLAYCONFIG_TOPOLOGY_EXTEND => Some(Self::Extend),
            DISPLAYCONFIG_TOPOLOGY_EXTERNAL => Some(Self::External),
            _ => None,
        }
    }
}

/// The screens as they are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// How they show the picture, where Windows says.
    pub mode: Option<Projection>,
    /// How many are connected, whether or not they show anything.
    pub connected: usize,
}

/// The display paths `flags` ask for, and the topology where they ask for it.
fn query(
    flags: QUERY_DISPLAY_CONFIG_FLAGS,
) -> Option<(Vec<DISPLAYCONFIG_PATH_INFO>, DISPLAYCONFIG_TOPOLOGY_ID)> {
    // A screen can come or go between measuring and asking.
    for _ in 0..3 {
        let (mut paths, mut modes) = (0u32, 0u32);
        // SAFETY: Out-pointers for the two counts.
        if unsafe { GetDisplayConfigBufferSizes(flags, &raw mut paths, &raw mut modes) }
            != ERROR_SUCCESS
        {
            return None;
        }
        let mut path_list = vec![DISPLAYCONFIG_PATH_INFO::default(); paths as usize];
        let mut mode_list = vec![DISPLAYCONFIG_MODE_INFO::default(); modes as usize];
        let mut topology = DISPLAYCONFIG_TOPOLOGY_ID::default();
        // SAFETY: The arrays have the sizes passed; the topology may be asked
        // for only from the database.
        let result = unsafe {
            QueryDisplayConfig(
                flags,
                &raw mut paths,
                path_list.as_mut_ptr(),
                &raw mut modes,
                mode_list.as_mut_ptr(),
                (flags == QDC_DATABASE_CURRENT).then_some(&raw mut topology),
            )
        };
        if result == ERROR_SUCCESS {
            path_list.truncate(paths as usize);
            return Some((path_list, topology));
        }
        if result != ERROR_INSUFFICIENT_BUFFER {
            return None;
        }
    }
    None
}

/// How the screens are now. It can take some milliseconds: not for the
/// thread that draws.
#[must_use]
pub fn read() -> Report {
    let mode = query(QDC_DATABASE_CURRENT).and_then(|(_, id)| Projection::of(id));
    // Every way each screen could be driven comes as a path of its own.
    let mut screens: Vec<(i32, u32, u32)> = query(QDC_ALL_PATHS)
        .map(|(paths, _)| paths)
        .unwrap_or_default()
        .iter()
        .map(|path| &path.targetInfo)
        .filter(|target| target.targetAvailable.as_bool())
        .map(|t| (t.adapterId.HighPart, t.adapterId.LowPart, t.id))
        .collect();
    screens.sort_unstable();
    screens.dedup();
    Report {
        mode,
        connected: screens.len(),
    }
}

/// Changes how the screens show the picture, as `Win+P` does: Windows takes
/// the sizes and places it last used that way. It takes up to some seconds.
/// Whether it was done.
#[must_use]
pub fn set(mode: Projection) -> bool {
    let topology = match mode {
        Projection::Internal => SDC_TOPOLOGY_INTERNAL,
        Projection::Clone => SDC_TOPOLOGY_CLONE,
        Projection::Extend => SDC_TOPOLOGY_EXTEND,
        Projection::External => SDC_TOPOLOGY_EXTERNAL,
    };
    // SAFETY: A topology from the database takes no arrays.
    unsafe { SetDisplayConfig(None, None, SDC_APPLY | topology) == 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "Reads the screens of this computer"]
    fn the_screens_are_read() {
        let report = read();
        println!("{report:?}");
        assert!(report.connected >= 1);
    }
}
