//! Never in the way: her window covers the whole desktop, so a program that
//! stops answering (a graphics driver that hangs, say) would keep every click
//! for itself. A thread of its own watches that she goes on, and ends the
//! program if she does not.

use std::{
    process::Command,
    sync::atomic::{AtomicBool, AtomicU64, Ordering},
    time::{Duration, Instant},
};

use windows::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};

use super::log;

/// Told to the program that takes the place of a stuck one: the other may
/// need a moment to be gone.
pub const AGAIN: &str = "--again";

static BEATS: AtomicU64 = AtomicU64::new(0);
static LEAVING: AtomicBool = AtomicBool::new(false);

const EVERY: Duration = Duration::from_millis(500);
/// Looks without a beat until she is stuck. The driver takes some seconds to
/// recover by itself; one that leaves has less, as Norbanner waits for her.
const STUCK: u32 = 16;
const STUCK_LEAVING: u32 = 5;
/// One that got stuck sooner than this would only do it again.
const LASTED: Duration = Duration::from_secs(60);

/// She goes on.
pub fn beat() {
    BEATS.fetch_add(1, Ordering::Relaxed);
}

/// She is on her way out: from now on it may not take long.
pub fn leaving() {
    LEAVING.store(true, Ordering::Relaxed);
}

/// Counts looks, not time: a computer that slept did not get stuck.
#[derive(Default)]
struct Watch {
    seen: u64,
    still: u32,
}

impl Watch {
    fn stuck(&mut self, beats: u64, leaving: bool) -> bool {
        if beats == self.seen {
            self.still += 1;
        } else {
            (self.seen, self.still) = (beats, 0);
        }
        self.still >= if leaving { STUCK_LEAVING } else { STUCK }
    }
}

pub fn watch() {
    let began = Instant::now();
    let _ = std::thread::Builder::new()
        .name("guard".into())
        .stack_size(128 * 1024)
        .spawn(move || {
            let mut watch = Watch::default();
            loop {
                std::thread::sleep(EVERY);
                let leaving = LEAVING.load(Ordering::Relaxed);
                if !watch.stuck(BEATS.load(Ordering::Relaxed), leaving) {
                    continue;
                }
                if !leaving {
                    log("she stopped answering: closed, to give the desktop back");
                    if began.elapsed() > LASTED
                        && let Ok(program) = std::env::current_exe()
                    {
                        let _ = Command::new(program).arg(AGAIN).spawn();
                    }
                }
                // SAFETY: Ends this program: whatever it waits for would
                // never let it end by itself.
                unsafe {
                    let _ = TerminateProcess(GetCurrentProcess(), 0);
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_that_does_not_go_on_is_stuck() {
        let mut watch = Watch::default();
        for beats in 1..100 {
            assert!(!watch.stuck(beats, false));
        }
        for _ in 1..STUCK {
            assert!(!watch.stuck(99, false));
        }
        assert!(watch.stuck(99, false));
        // One look with a beat, and it counts from the start.
        assert!(!watch.stuck(100, false));
        // On her way out it takes less.
        for _ in 1..STUCK_LEAVING {
            assert!(!watch.stuck(100, true));
        }
        assert!(watch.stuck(100, true));
    }
}
