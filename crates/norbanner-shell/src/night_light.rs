//! Windows' night light: warmer colours, easier on the eyes at night.
//!
//! Windows has no documented call for it, but keeps whether it is on in a
//! value of the registry that it follows as it changes. The value is only
//! written when all of it is as known; anything else is left alone, and the
//! caller opens Windows' own page instead.

use std::time::{SystemTime, UNIX_EPOCH};

use windows::{
    Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_BINARY, RRF_RT_REG_BINARY, RegCloseKey,
        RegGetValueW, RegOpenKeyExW, RegSetValueExW,
    },
    core::{PCWSTR, w},
};

/// Registry key (under HKCU) whose changes mean it went on or off.
pub const WATCH_KEY: PCWSTR = w!(
    "Software\\Microsoft\\Windows\\CurrentVersion\\CloudStore\\Store\\DefaultAccount\\Current\\default$windows.data.bluelightreduction.bluelightreductionstate\\windows.data.bluelightreduction.bluelightreductionstate"
);
const VALUE: PCWSTR = w!("Data");

/// What both the value and the part inside it start with.
const MARK: [u8; 4] = [0x43, 0x42, 0x01, 0x00];
/// Between the mark and the time it last changed.
const BEFORE_TIME: [u8; 6] = [0x0a, 0x02, 0x01, 0x00, 0x2a, 0x06];
/// Between that time and the length of the part inside.
const BEFORE_LENGTH: [u8; 3] = [0x2a, 0x2b, 0x0e];
/// After the inner mark, only while it is on.
const ON: [u8; 2] = [0x10, 0x00];
const TIME: usize = MARK.len() + BEFORE_TIME.len();
/// Seconds since 1970 take this many bytes, seven bits each, until 3058.
const TIME_BYTES: usize = 5;
const LENGTH: usize = TIME + TIME_BYTES + BEFORE_LENGTH.len();
const INNER: usize = LENGTH + 1;
const FLAG: usize = INNER + MARK.len();

/// Whether `data` says it is on; `None` when it is not as known.
fn parse(data: &[u8]) -> Option<bool> {
    let known = data.starts_with(&MARK)
        && data.get(MARK.len()..TIME)? == BEFORE_TIME
        && data.get(LENGTH - BEFORE_LENGTH.len()..LENGTH)? == BEFORE_LENGTH
        && data.get(INNER..FLAG)? == MARK;
    let time = data.get(TIME..TIME + TIME_BYTES)?;
    let whole =
        time[..TIME_BYTES - 1].iter().all(|b| b & 0x80 != 0) && time[TIME_BYTES - 1] & 0x80 == 0;
    // The part inside, then nothing but zeros.
    let length = usize::from(*data.get(LENGTH)?);
    let rest = data.get(INNER + length..)?;
    let ends = length > MARK.len() && length < 0x7e && rest.iter().all(|&b| b == 0);
    (known && whole && ends).then(|| data[FLAG..INNER + length].starts_with(&ON))
}

fn time_of(data: &[u8]) -> u64 {
    data[TIME..TIME + TIME_BYTES]
        .iter()
        .rev()
        .fold(0, |sum, b| sum << 7 | u64::from(b & 0x7f))
}

/// `data` with it turned on or off at `now` (seconds since 1970); `None`
/// when `data` is not as known.
fn turned(data: &[u8], on: bool, now: u64) -> Option<Vec<u8>> {
    let was = parse(data)?;
    let mut out = data.to_vec();
    if on && !was {
        out.splice(FLAG..FLAG, ON);
        out[LENGTH] += ON.len() as u8;
    } else if !on && was {
        out.drain(FLAG..FLAG + ON.len());
        out[LENGTH] -= ON.len() as u8;
    }
    // Windows takes a value only if it is newer than the one it has.
    let mut time = now.max(time_of(data) + 1);
    for (k, byte) in out[TIME..TIME + TIME_BYTES].iter_mut().enumerate() {
        let more = if k + 1 < TIME_BYTES { 0x80 } else { 0 };
        *byte = (time & 0x7f) as u8 | more;
        time >>= 7;
    }
    (time == 0 && parse(&out) == Some(on)).then_some(out)
}

fn read_value() -> Option<Vec<u8>> {
    let mut data = vec![0u8; 512];
    let mut size = data.len() as u32;
    // SAFETY: `data` and `size` describe a valid buffer.
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            WATCH_KEY,
            VALUE,
            RRF_RT_REG_BINARY,
            None,
            Some(data.as_mut_ptr().cast()),
            Some(&raw mut size),
        )
        .ok()
        .ok()?;
    }
    data.truncate(size as usize);
    Some(data)
}

/// Whether it is on; `None` where Windows does not say it in a known way.
#[must_use]
pub fn is_on() -> Option<bool> {
    parse(&read_value()?)
}

/// Turns it on or off. `false` when nothing was changed because the value
/// is not as known.
#[must_use]
pub fn set(on: bool) -> bool {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    let Some(data) = read_value().and_then(|data| turned(&data, on, now)) else {
        return false;
    };
    let mut key = HKEY::default();
    // SAFETY: An existing key, closed before returning; `data` lives through
    // the call.
    unsafe {
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            WATCH_KEY,
            None,
            KEY_SET_VALUE,
            &raw mut key,
        )
        .is_err()
        {
            return false;
        }
        let result = RegSetValueExW(key, VALUE, None, REG_BINARY, Some(&data));
        let _ = RegCloseKey(key);
        result.is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known(data: Option<Vec<u8>>) -> Vec<u8> {
        assert!(data.is_some(), "a known value");
        data.unwrap_or_default()
    }

    /// As Windows leaves it before it is ever set up.
    const NEW: [u8; 27] = [
        0x43, 0x42, 0x01, 0x00, 0x0a, 0x02, 0x01, 0x00, 0x2a, 0x06, 0xe7, 0xc6, 0xf6, 0xd7, 0x06,
        0x2a, 0x2b, 0x0e, 0x05, 0x43, 0x42, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00,
    ];

    /// Once used: it also keeps when it last changed on its own.
    fn used(on: bool) -> Vec<u8> {
        let mut data = NEW[..LENGTH].to_vec();
        data.push(if on { 0x15 } else { 0x13 });
        data.extend(MARK);
        if on {
            data.extend(ON);
        }
        data.extend([
            0xd0, 0x0a, 0x02, 0xc6, 0x14, 0x89, 0xe8, 0xd3, 0xc5, 0xe7, 0xc2, 0xf0, 0xec, 0x01,
            0x00, 0x00, 0x00, 0x00,
        ]);
        data
    }

    #[test]
    fn whether_it_is_on_is_read() {
        assert_eq!(parse(&NEW), Some(false));
        assert_eq!(parse(&used(false)), Some(false));
        assert_eq!(parse(&used(true)), Some(true));
        assert_eq!((used(false).len(), used(true).len()), (41, 43));
    }

    #[test]
    fn turning_it_on_and_off_again_changes_only_the_time() {
        let now = time_of(&NEW) + 1000;
        for off in [NEW.to_vec(), used(false)] {
            let on = known(turned(&off, true, now));
            assert_eq!(on.len(), off.len() + 2);
            assert_eq!(parse(&on), Some(true));
            assert_eq!(time_of(&on), now);
            let back = known(turned(&on, false, now + 1));
            assert_eq!(time_of(&back), now + 1);
            assert_eq!(back[..TIME], off[..TIME]);
            assert_eq!(back[TIME + TIME_BYTES..], off[TIME + TIME_BYTES..]);
        }
        assert_eq!(
            known(turned(&used(false), true, now))[LENGTH..],
            used(true)[LENGTH..]
        );
    }

    #[test]
    fn the_time_always_moves_on() {
        // A clock set back must not leave Windows with an older value.
        let next = known(turned(&NEW, true, 5));
        assert_eq!(time_of(&next), time_of(&NEW) + 1);
        // Asked for what it already is: the same, only newer.
        let same = known(turned(&used(true), true, time_of(&NEW) + 9));
        assert_eq!(same[LENGTH..], used(true)[LENGTH..]);
    }

    #[test]
    fn what_is_not_as_known_is_left_alone() {
        for at in [0, 5, 9, 10, 14, 16, 18, 20, 26] {
            let mut odd = NEW.to_vec();
            odd[at] ^= 0x81;
            assert_eq!(turned(&odd, true, 2_000_000_000), None, "byte {at}");
        }
        for length in 0..NEW.len() - 3 {
            assert_eq!(turned(&NEW[..length], true, 2_000_000_000), None);
        }
        assert_eq!(turned(&[], true, 1), None);
    }

    #[test]
    #[ignore = "Reads this computer's night light"]
    fn this_computer_says_whether_it_is_on() {
        println!("night light on: {:?}", is_on());
        assert!(is_on().is_some());
    }
}
