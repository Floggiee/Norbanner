//! Keeps the shell's own use of the computer in check: past half of one
//! processor core drawing, or half of the graphics card, what moves on the
//! desktop and the bar takes fewer frames until it is back under. Work in
//! the background gives way to everything else instead.

use std::{
    mem::size_of,
    sync::atomic::{AtomicU32, AtomicU64, Ordering},
    time::{Duration, Instant},
};

use windows::{
    Win32::{
        Foundation::{CloseHandle, FILETIME, HANDLE},
        System::{
            Performance::{
                PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY,
                PdhAddEnglishCounterW, PdhCollectQueryData, PdhGetFormattedCounterArrayW,
                PdhOpenQueryW,
            },
            Threading::{
                GetCurrentProcessId, GetCurrentThread, GetCurrentThreadId, GetThreadTimes,
                OpenThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL,
                THREAD_QUERY_LIMITED_INFORMATION,
            },
        },
    },
    core::HSTRING,
};

/// As much as it should use, of a core or of the graphics card.
const MOST: f32 = 0.5;
/// How long between looks.
const EVERY: Duration = Duration::from_secs(5);
/// The slowest it goes: a quarter of the frames.
const SLOWEST: u32 = 400;

/// How much longer a frame lasts than it would, in per cent.
static SLOW: AtomicU32 = AtomicU32::new(100);
/// Monotonic counter incremented whenever a frame is rendered, so the pace
/// monitor skips expensive wildcard PDH `\GPU Engine` queries while idle.
static FRAMES: AtomicU64 = AtomicU64::new(0);

/// Records that at least one surface rendered a frame.
pub fn note_frame() {
    FRAMES.fetch_add(1, Ordering::Relaxed);
}

/// The milliseconds between frames, `ms` when all is well.
pub fn frame(ms: u32) -> u32 {
    ms * SLOW.load(Ordering::Relaxed) / 100
}

/// Makes the calling thread give way to the interface and to other programs:
/// for long work nobody is waiting on.
pub fn in_background() {
    // SAFETY: Changes only the calling thread.
    let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL) };
}

/// How long the interface may take over one thing before the log says so.
const LONG: Duration = Duration::from_secs(1);

/// Times something the interface waits for, until dropped: nothing answers
/// meanwhile, so what took long is written down.
pub struct Timed(&'static str, Instant);

pub fn timed(what: &'static str) -> Timed {
    Timed(what, Instant::now())
}

impl Drop for Timed {
    fn drop(&mut self) {
        let took = self.1.elapsed();
        if took >= LONG {
            norbanner_shell::log::line(&format!(
                "the interface did not answer for {:.1} s: {}",
                took.as_secs_f32(),
                self.0
            ));
        }
    }
}

/// Watches the calling thread, the one that draws, from a thread of its own
/// for as long as the shell runs. Only drawing counts: fewer frames would
/// not make the rest (listing the apps, reading icons) any lighter.
pub fn watch() {
    let Some(drawing) = Drawing::this_thread() else {
        return;
    };
    let _ = std::thread::Builder::new().name("pace".into()).spawn(move || {
        in_background();
        let mut gpu = Gpu::open();
        let (mut used, mut at) = (drawing.cpu_time(), Instant::now());
        let mut last_frames = FRAMES.load(Ordering::Relaxed);
        let mut load = 0.0;
        loop {
            std::thread::sleep(EVERY);
            let (now_used, now) = (drawing.cpu_time(), Instant::now());
            let cpu =
                now_used.saturating_sub(used).as_secs_f32() / now.duration_since(at).as_secs_f32();
            (used, at) = (now_used, now);
            let now_frames = FRAMES.load(Ordering::Relaxed);
            let drew = now_frames != last_frames;
            last_frames = now_frames;
            let slow = SLOW.load(Ordering::Relaxed);
            // Skip wildcard `\GPU Engine` PDH enumeration when nothing rendered
            // and we are already at full speed (100%): Windows PerfLib walks
            // every GPU engine system-wide on each `PdhCollectQueryData`.
            if !drew && slow == 100 && cpu < 0.02 {
                load = 0.0;
                continue;
            }
            let gpu = if drew || slow > 100 {
                gpu.as_mut().map_or(0.0, Gpu::load)
            } else {
                0.0
            };
            // A panel opening is not a habit: half of what it was counts.
            load = (load + cpu.max(gpu)) / 2.0;
            let next = next(slow, load);
            if next != slow {
                SLOW.store(next, Ordering::Relaxed);
                norbanner_shell::log::line(&format!(
                    "pace: drawing takes {:.0}% of a core, {:.0}% of the graphics card; frames last {next}%",
                    cpu * 100.0,
                    gpu * 100.0
                ));
            }
        }
    });
}

/// How slow to go after using `load` at `slow`.
fn next(slow: u32, load: f32) -> u32 {
    const STEP: u32 = 25;
    if load > MOST {
        let want = slow as f32 * (load / MOST).min(2.0);
        return ((want / STEP as f32).ceil() as u32 * STEP)
            .clamp(slow + STEP, SLOWEST.max(slow + STEP))
            .min(SLOWEST);
    }
    // Faster again only when that would still be well under.
    let faster = slow.saturating_sub(STEP).max(100);
    if load * (slow as f32 / faster as f32) < MOST * 0.8 {
        faster
    } else {
        slow
    }
}

/// The processor time this whole process has used, for measuring.
#[cfg(test)]
pub fn cpu_time() -> Duration {
    use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
    let [mut made, mut ended, mut kernel, mut user] = [FILETIME::default(); 4];
    // SAFETY: Out-pointers are valid locals; the handle is our own.
    let read = unsafe {
        GetProcessTimes(
            GetCurrentProcess(),
            &mut made,
            &mut ended,
            &mut kernel,
            &mut user,
        )
    };
    if read.is_err() {
        return Duration::ZERO;
    }
    let ticks = |t: FILETIME| u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime);
    Duration::from_nanos((ticks(kernel) + ticks(user)) * 100)
}

/// The thread that draws, to ask how much processor it has used.
struct Drawing(HANDLE);

// SAFETY: A thread handle can be used from any thread.
unsafe impl Send for Drawing {}

impl Drop for Drawing {
    fn drop(&mut self) {
        // SAFETY: Our own handle, closed once.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

impl Drawing {
    fn this_thread() -> Option<Self> {
        // SAFETY: Opens the calling thread, only to read its times.
        unsafe {
            OpenThread(
                THREAD_QUERY_LIMITED_INFORMATION,
                false,
                GetCurrentThreadId(),
            )
        }
        .ok()
        .map(Self)
    }

    fn cpu_time(&self) -> Duration {
        let [mut made, mut ended, mut kernel, mut user] = [FILETIME::default(); 4];
        // SAFETY: Out-pointers are valid locals; the handle is open.
        let read = unsafe { GetThreadTimes(self.0, &mut made, &mut ended, &mut kernel, &mut user) };
        if read.is_err() {
            return Duration::ZERO;
        }
        let ticks = |t: FILETIME| u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime);
        Duration::from_nanos((ticks(kernel) + ticks(user)) * 100)
    }
}

/// Windows' count of how busy this process keeps the graphics card.
struct Gpu {
    query: PDH_HQUERY,
    counter: PDH_HCOUNTER,
    items: Vec<PDH_FMT_COUNTERVALUE_ITEM_W>,
}

impl Gpu {
    fn open() -> Option<Self> {
        let mut gpu = Self {
            query: PDH_HQUERY::default(),
            counter: PDH_HCOUNTER::default(),
            items: Vec::new(),
        };
        // SAFETY: Out-pointers are valid; the query lives as long as the
        // program. Zero is success.
        unsafe {
            let path = HSTRING::from(format!(
                r"\GPU Engine(pid_{}_*engtype_3D)\Utilization Percentage",
                GetCurrentProcessId()
            ));
            if PdhOpenQueryW(None, 0, &mut gpu.query) != 0
                || PdhAddEnglishCounterW(gpu.query, &path, 0, &mut gpu.counter) != 0
            {
                return None;
            }
            PdhCollectQueryData(gpu.query);
        }
        Some(gpu)
    }

    /// Since the last look, 0–1.
    fn load(&mut self) -> f32 {
        let (mut bytes, mut count) = (0, 0);
        // SAFETY: The first call only tells the size; the buffer given to
        // the second has at least that many bytes, aligned for its items.
        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                return 0.0;
            }
            PdhGetFormattedCounterArrayW(
                self.counter,
                PDH_FMT_DOUBLE,
                &mut bytes,
                &mut count,
                None,
            );
            let item = size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
            let needed = (bytes as usize).div_ceil(item);
            if needed == 0 {
                return 0.0;
            }
            if self.items.len() < needed {
                self.items
                    .resize(needed, PDH_FMT_COUNTERVALUE_ITEM_W::default());
            }
            if PdhGetFormattedCounterArrayW(
                self.counter,
                PDH_FMT_DOUBLE,
                &mut bytes,
                &mut count,
                Some(self.items.as_mut_ptr()),
            ) != 0
            {
                return 0.0;
            }
            let all: f64 = self
                .items
                .iter()
                .take(count as usize)
                .map(|item| item.FmtValue.Anonymous.doubleValue)
                .sum();
            (all / 100.0) as f32
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where it settles when full speed would use `full`.
    fn settled(full: f32) -> (u32, f32) {
        let mut slow = 100;
        for _ in 0..50 {
            slow = next(slow, full * 100.0 / slow as f32);
        }
        (slow, full * 100.0 / slow as f32)
    }

    #[test]
    fn a_light_load_is_left_alone() {
        assert_eq!(settled(0.1).0, 100);
        assert_eq!(settled(0.49).0, 100);
    }

    #[test]
    fn a_heavy_load_settles_under_half() {
        for full in [0.6, 0.9, 1.4, 1.9] {
            let (slow, load) = settled(full);
            assert!(load <= MOST && load > 0.35, "{full}: {slow} {load}");
        }
        assert_eq!(settled(9.0).0, SLOWEST);
    }

    #[test]
    fn it_comes_back_when_the_load_goes() {
        let mut slow = SLOWEST;
        for _ in 0..20 {
            slow = next(slow, 0.02);
        }
        assert_eq!(slow, 100);
    }

    #[test]
    fn it_can_look() {
        let drawing = Drawing::this_thread();
        // Another thread's work is not this one's.
        let other = std::thread::spawn(|| {
            let began = Instant::now();
            while began.elapsed() < Duration::from_millis(60) {
                std::hint::spin_loop();
            }
        });
        assert!(other.join().is_ok());
        let before = drawing.as_ref().map(Drawing::cpu_time);
        assert!(before.is_some_and(|used| used < Duration::from_millis(45)));
        let began = Instant::now();
        let mut spin = 0_u64;
        while began.elapsed() < Duration::from_millis(60) {
            spin = std::hint::black_box(spin.wrapping_add(1));
        }
        let after = drawing.as_ref().map(Drawing::cpu_time);
        assert!(after.is_some_and(|used| used > Duration::from_millis(30)));
        if let Some(mut gpu) = Gpu::open() {
            let began = Instant::now();
            assert!((0.0..=2.0).contains(&gpu.load()));
            println!("a look at the card: {:?}", began.elapsed());
        }
    }
}
