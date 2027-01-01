//! Confirm a known destination as soon as Explorer reports it. Only changes
//! made outside Norbanner need a quiet interval to group intermediate IDs.

use super::*;
use crate::state::DesktopTransition;
use desktops::{Desktops, Destination};
use norbanner_core::anim::Curve;

const EXTERNAL_SETTLE: Duration = Duration::from_millis(32);
const RETRY: Duration = Duration::from_millis(16);
const TIMEOUT: Duration = Duration::from_millis(500);
const DISPATCH_TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Clone, Copy)]
pub(super) struct Request {
    started: Instant,
    target: Destination,
    hop: bool,
    animate: bool,
}

fn index_of(target: Destination, desktops: &Desktops) -> Option<usize> {
    match target {
        Destination::Existing(id) => desktops.list.iter().position(|d| d.id == id),
        Destination::Create(index) => Some(index),
    }
}

impl Request {
    fn run_on_worker(self) -> Option<Destination> {
        if self.started.elapsed() >= DISPATCH_TIMEOUT {
            return None;
        }
        // SAFETY: Create and release the shell interfaces on this thread.
        // Leave the apartment before sleeping without a message pump.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().ok()? };
        let result = self.dispatch();
        // SAFETY: Balances the successful initialization above.
        unsafe { windows::Win32::System::Com::CoUninitialize() };
        result
    }

    fn dispatch(&self) -> Option<Destination> {
        // A queued request may have outlived a desktop reorder or removal.
        let index = index_of(self.target, &desktops::read())?;
        if self.hop {
            desktops::hop(index, self.animate)
        } else {
            desktops::go_to(index, self.animate)
        }
    }
}

/// Explorer's switch is synchronous and may wait on the outgoing app.
/// Serialize calls, skipping superseded destinations while Explorer is busy.
pub(super) fn start_switcher(
    tx: Sender<Work>,
    notify: impl Fn() + Send + 'static,
) -> Option<Sender<Request>> {
    spawn_switcher(move |request| {
        let dispatched = Instant::now();
        let result = request.run_on_worker();
        let elapsed = dispatched.elapsed();
        if elapsed >= Duration::from_millis(100)
            || std::env::var_os("NORBANNER_TRACE_DESKTOPS").is_some()
        {
            norbanner_shell::log::line(&format!(
                "desktop request: queued {:?}, switch call {:?}",
                dispatched - request.started,
                elapsed
            ));
        }
        if tx
            .send(Work::DesktopSwitch(request.started, result))
            .is_ok()
        {
            notify();
        }
    })
}

fn spawn_switcher(dispatch: impl Fn(Request) + Send + 'static) -> Option<Sender<Request>> {
    let (send, receive) = mpsc::channel::<Request>();
    thread::Builder::new()
        .name("desktop-switch".into())
        .spawn(move || {
            while let Ok(first) = receive.recv() {
                dispatch(receive.try_iter().last().unwrap_or(first));
            }
        })
        .ok()?;
    Some(send)
}

fn selector_deadline(now: Instant, scale: f32) -> Instant {
    // Keep slow animation settings from holding up real focus changes.
    let ms = Curve::ExpressiveFastSpatial.duration_ms() as f32 * scale.clamp(0.0, 1.0);
    now + Duration::from_secs_f32(ms / 1000.0)
}

pub(super) struct Pending {
    started: Instant,
    deadline: Instant,
    ready_at: Instant,
    target: Option<Destination>,
    activate: Vec<isize>,
    launch: Option<String>,
}

impl Pending {
    fn new(started: Instant, target: Option<Destination>, activate: Vec<isize>) -> Self {
        Self {
            started,
            deadline: started + TIMEOUT,
            ready_at: started,
            target,
            activate,
            launch: None,
        }
    }

    fn registry_changed(&mut self, now: Instant) {
        if self.target.is_none() {
            self.ready_at = (now + EXTERNAL_SETTLE).min(self.started + TIMEOUT);
        }
    }

    fn retry_in(&self, now: Instant, observed: Option<&Desktops>) -> Option<Duration> {
        if now < self.ready_at {
            return Some(self.ready_at - now);
        }
        let deadline = self.deadline;
        if now >= deadline || observed.is_some_and(|d| self.target.is_none_or(|t| t.matches(d))) {
            return None;
        }
        Some(RETRY.min(deadline - now))
    }

    fn activation(&self, observed: &Desktops) -> Option<&[isize]> {
        (!self.activate.is_empty() && self.target.is_some_and(|t| t.matches(observed)))
            .then_some(&self.activate)
    }
}

pub(super) struct SwitchTiming {
    started: Instant,
    confirmed: Instant,
    updated: Instant,
}

#[derive(Default)]
pub(super) struct SlideTrace {
    focus: Option<Instant>,
    first_frame: Duration,
    last_drawn: Option<Instant>,
    max_gap: Duration,
    max_render: Duration,
    frames: u32,
}

impl SlideTrace {
    fn report(&self) -> bool {
        self.first_frame.max(self.max_gap) >= Duration::from_millis(40)
            || std::env::var_os("NORBANNER_TRACE_DESKTOPS").is_some()
    }

    pub(super) fn focus(now: Instant) -> Self {
        Self {
            focus: Some(now),
            ..Default::default()
        }
    }
}

pub(super) fn pin_home(desktops: &Desktops, id: Option<&str>) -> usize {
    id.and_then(|id| windows::core::GUID::try_from(id).ok())
        .and_then(|id| desktops.list.iter().position(|desktop| desktop.id == id))
        .unwrap_or(0)
}

impl App {
    pub(super) fn go_to_desktop(&mut self, index: usize, activate: Vec<isize>) {
        self.request_desktop(index, false, activate, None);
    }

    pub(super) fn step_desktop(&mut self, delta: i32) {
        let desktops = &self.state.desktops;
        let from = self
            .desktop_switch
            .as_ref()
            .and_then(|p| p.target)
            .and_then(|target| index_of(target, desktops))
            .unwrap_or(desktops.current);
        let index = from
            .saturating_add_signed(delta as isize)
            .min(desktops.list.len().saturating_sub(1));
        if index != from {
            self.go_to_desktop(index, Vec::new());
        }
    }

    pub(super) fn request_desktop(
        &mut self,
        index: usize,
        hop: bool,
        activate: Vec<isize>,
        launch: Option<String>,
    ) {
        let started = Instant::now();
        let list = &self.state.desktops.list;
        if hop && index > list.len() {
            return;
        }
        let target = list
            .get(index)
            .map_or(Destination::Create(index), |d| Destination::Existing(d.id));
        if index != self.state.desktops.current {
            self.hold_fullscreen_bar(started);
        }
        let request = Request {
            started,
            target,
            hop,
            animate: self.config.bar.workspaces.windows_switch_animation,
        };
        // Superseding a request also discards its pending window activation.
        self.pending_group = None;
        self.state.desktop_transition = None;
        self.desktop_switch = Some(Pending {
            launch,
            deadline: started + DISPATCH_TIMEOUT,
            ..Pending::new(started, Some(target), activate)
        });
        if let Some(tx) = &self.desktop_tx
            && tx.send(request).is_ok()
        {
            self.desktop_dispatch = Some(started);
            // Registry confirmation can arrive before Explorer returns. A
            // single watchdog covers a missing callback or a stalled service.
            // SAFETY: This timer belongs to the shell's control window.
            let timer = unsafe {
                SetTimer(
                    Some(self.control),
                    TIMER_DESKTOPS,
                    DISPATCH_TIMEOUT.as_millis() as u32,
                    None,
                )
            };
            if timer == 0 {
                self.check_desktop_switch();
            }
        } else {
            // Preserve switching on systems that cannot start the worker.
            self.switch_returned(started, request.dispatch());
        }
    }

    pub(super) fn switch_returned(&mut self, started: Instant, result: Option<Destination>) {
        if self.desktop_dispatch == Some(started) {
            self.desktop_dispatch = None;
        }
        let Some(pending) = self
            .desktop_switch
            .as_mut()
            .filter(|p| p.started == started)
        else {
            return;
        };
        // Do not let an old completion activate a superseded window. A
        // successful dispatch still requires confirmation from the registry.
        pending.deadline = if result.is_some() && result == pending.target {
            Instant::now() + TIMEOUT
        } else {
            pending.activate.clear();
            pending.launch = None;
            Instant::now()
        };
        self.check_desktop_switch();
    }

    pub(super) fn desktop_registry_changed(&mut self) {
        let now = Instant::now();
        // Direct switches often finish before their notification arrives.
        if self.desktop_switch.is_none()
            && desktops::read_confirmed().as_ref() == Some(&self.state.desktops)
        {
            return;
        }
        // A new external switch supersedes the last clicked app.
        self.state.desktop_transition = None;
        self.desktop_switch
            .get_or_insert_with(|| Pending::new(now, None, Vec::new()))
            .registry_changed(now);
        self.check_desktop_switch();
    }

    pub(super) fn check_desktop_switch(&mut self) {
        // SAFETY: One-shot timer on our own control window.
        unsafe {
            let _ = KillTimer(Some(self.control), TIMER_DESKTOPS);
        }
        let Some(pending) = self.desktop_switch.take() else {
            return;
        };
        let now = Instant::now();
        let observed = if now >= pending.ready_at {
            desktops::read_confirmed()
        } else {
            None
        };
        if let Some(wait) = pending.retry_in(now, observed.as_ref()) {
            // SAFETY: An old queued tick rechecks the current request's deadline.
            let timer = unsafe {
                SetTimer(
                    Some(self.control),
                    TIMER_DESKTOPS,
                    wait.as_millis().max(1) as u32,
                    None,
                )
            };
            if timer != 0 {
                self.desktop_switch = Some(pending);
                return;
            }
        }
        if let Some(current) = observed {
            let confirmed = Instant::now();
            self.state.desktop_transition = None;
            let activate = pending.activation(&current);
            if let Some(windows) = activate {
                self.pending_group = shell_launcher::activate_group(windows);
            }
            let target = activate.and_then(|windows| windows.first().copied());
            let landed = pending.target.is_some_and(|t| t.matches(&current));
            self.apply_desktops(current, pending.started, confirmed, target);
            if landed && let Some(id) = pending.launch {
                self.perform(Action::Launch(id));
            }
        } else {
            // Never highlight a guessed desktop or activate an unconfirmed window.
            self.refresh_active();
            self.schedule_window_refresh();
        }
    }

    fn apply_desktops(
        &mut self,
        current: Desktops,
        started: Instant,
        confirmed: Instant,
        target: Option<isize>,
    ) {
        if current == self.state.desktops {
            self.refresh_active();
            return;
        }
        if let Some(label) =
            crate::notifications::banners::workspace_change(&self.state.desktops, &current)
        {
            // Scroll, shortcut and external switches have no clicked app, but
            // Explorer can still report the old foreground during their slide.
            let scale = self.config.appearance.anim();
            self.state.desktop_transition = (self.config.bar.workspaces.switch_animation
                && scale > 0.)
                .then(|| DesktopTransition {
                    target,
                    until: selector_deadline(Instant::now(), scale),
                });
            self.state.workspace_notice = self
                .pointer_screen()
                .filter(|&i| !tracker::foreground_is_fullscreen(self.screens[i].rect))
                .map(|i| crate::notifications::banners::WorkspaceNotice {
                    label,
                    monitor: self.screens[i].monitor,
                    shown: confirmed,
                });
            if self.state.switch_target(Instant::now()).is_none() {
                self.state.active = None;
            }
        }
        let remapped = remap_apps(&self.state.desktops, &current, &mut self.state.desktop_apps);
        self.state.desktops = current;
        // Pill pins belong to a desktop ID. Changing just the active index
        // leaves their homes and cached windows intact.
        if remapped || !self.config.bar.workspaces.pills() {
            self.refresh_pinned_apps();
        }
        self.desktop_frame = Some(SwitchTiming {
            started,
            confirmed,
            updated: Instant::now(),
        });
        // Guard the gap before the first draw starts the pill animation.
        // Foreground events in this gap used to scan windows synchronously.
        self.refresh_active();
        // When leaving a fullscreen desktop, reconcile fullscreen immediately
        // even if `refresh_active` skipped a stale foreground from the old
        // desktop; skip the EnumWindows scan when no monitor is fullscreen so
        // the pill animation starts on the very first frame.
        if self.screens.iter().any(|s| s.is_fullscreen) {
            self.refresh_fullscreen(tracker::foreground_window(), confirmed);
        }
        self.request_bar_frame();
    }

    pub(super) fn desktop_frame_drawn(&mut self, frame_start: Instant) {
        if let Some(timing) = self.desktop_frame.take() {
            let trace = SlideTrace {
                first_frame: timing.started.elapsed(),
                ..Default::default()
            };
            if trace.report() {
                norbanner_shell::log::line(&format!(
                    "desktop change: confirmed {:?}, apps updated {:?}, frame {:?} since request or first event",
                    timing.confirmed - timing.started,
                    timing.updated - timing.started,
                    trace.first_frame,
                ));
            }
            self.desktop_trace = Some(trace);
            self.schedule_window_refresh();
        }
        // Only measure intervals where the bar requested another frame.
        // A quiet interval before the window timer fires is not a dropped frame.
        if let Some(trace) = &mut self.desktop_trace
            && (trace.frames == 0 || trace.last_drawn.is_some())
        {
            let drawn = Instant::now();
            if let Some(last) = trace.last_drawn {
                trace.max_gap = trace.max_gap.max(drawn - last);
            } else if let Some(focus) = trace.focus {
                trace.first_frame = drawn - focus;
            }
            trace.frames += 1;
            trace.max_render = trace.max_render.max(drawn - frame_start);
            trace.last_drawn = self
                .screens
                .iter()
                .any(|s| s.switching_windows(frame_start))
                .then_some(drawn);
            if trace.focus.is_some() && trace.last_drawn.is_none() {
                if trace.report() {
                    norbanner_shell::log::line(&format!(
                        "app switch: foreground to frame {:?}, {} frames, longest gap {:?}, longest render {:?}",
                        trace.first_frame, trace.frames, trace.max_gap, trace.max_render
                    ));
                }
                self.desktop_trace = None;
            }
        }
    }

    pub(super) fn schedule_window_refresh(&self) {
        // Enumerating every window and querying its desktop on the UI thread
        // can stall the slide. The cached desktop lists already have its target.
        let delay = self.state.desktop_transition.map_or(32, |slide| {
            (slide
                .until
                .saturating_duration_since(Instant::now())
                .as_millis() as u32
                + 1)
            .max(32)
        });
        // SAFETY: Coalesce with window events, after the first frame was drawn.
        unsafe {
            SetTimer(Some(self.control), TIMER_WINDOWS, delay, None);
        }
    }

    /// Also used by foreground and periodic checks, which otherwise enumerate
    /// the same windows independently of TIMER_WINDOWS.
    pub(super) fn defer_window_scan(&self) -> bool {
        let now = Instant::now();
        self.focus_pending
            || self.desktop_frame.is_some()
            || self.desktop_switch.is_some()
            // The registry can publish the target before the COM call returns.
            // Don't immediately block the UI querying that same shell service.
            || self.desktop_dispatch.is_some_and(|at| now.duration_since(at) < DISPATCH_TIMEOUT)
            || self.state.transition(now).is_some()
            // Same-desktop clicks have no pending switch, and a slow first
            // frame or animation scale above 1 can outlast the focus guard.
            || self
                .screens
                .iter()
                .any(|screen| screen.switching_windows(now))
    }

    pub(super) fn reconcile_desktops(&mut self) {
        if self.desktop_frame.is_some() {
            return; // Rendering will schedule a fresh scan.
        }
        // A tick already in the queue can outlive a timer reset.
        if self.defer_window_scan() {
            self.schedule_window_refresh();
            return;
        }
        // Also catches desktop changes if the registry watch was unavailable.
        self.state.desktop_transition = None;
        let started = Instant::now();
        if let Some(current) = desktops::read_confirmed()
            && current != self.state.desktops
        {
            self.apply_desktops(current, started, Instant::now(), None);
            return;
        }
        let scan = Instant::now();
        self.refresh_desktop_apps();
        if let Some(trace) = self.desktop_trace.take()
            && (trace.report() || scan.elapsed() >= Duration::from_millis(40))
        {
            norbanner_shell::log::line(&format!(
                "desktop slide: {} frames, longest gap {:?}, longest render {:?}, window scan {:?}",
                trace.frames,
                trace.max_gap,
                trace.max_render,
                scan.elapsed()
            ));
        }
        self.refresh_active();
    }
}

/// Keep cached windows attached to the same desktop through creation,
/// removal and reordering. A normal switch needs no moves or allocations.
fn remap_apps(before: &Desktops, after: &Desktops, apps: &mut Vec<Vec<DesktopApp>>) -> bool {
    if before
        .list
        .iter()
        .map(|d| d.id)
        .eq(after.list.iter().map(|d| d.id))
    {
        return false;
    }
    *apps = after
        .list
        .iter()
        .map(|desktop| {
            before
                .list
                .iter()
                .position(|old| old.id == desktop.id)
                .and_then(|i| apps.get_mut(i))
                .map(std::mem::take)
                .unwrap_or_default()
        })
        .collect();
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use desktops::Desktop;
    use windows::core::GUID;

    fn snapshot(ids: &[u128], current: usize) -> Desktops {
        Desktops {
            list: ids
                .iter()
                .map(|&id| Desktop {
                    id: GUID::from_u128(id),
                    name: None,
                })
                .collect(),
            current,
        }
    }

    #[test]
    fn a_blocked_switch_does_not_block_the_sender_or_replay_intermediate_clicks() {
        let (seen, requests) = mpsc::channel();
        let (release, wait) = mpsc::channel();
        let worker = spawn_switcher(move |request| {
            seen.send(request.target).unwrap();
            if request.target == Destination::Create(1) {
                wait.recv_timeout(DISPATCH_TIMEOUT).unwrap();
            }
        })
        .unwrap();
        let submit = |index| {
            worker
                .send(Request {
                    started: Instant::now(),
                    target: Destination::Create(index),
                    hop: false,
                    animate: false,
                })
                .unwrap()
        };
        submit(1);
        assert_eq!(
            requests.recv_timeout(DISPATCH_TIMEOUT).unwrap(),
            Destination::Create(1)
        );
        submit(2);
        submit(3);
        release.send(()).unwrap();
        assert_eq!(
            requests.recv_timeout(DISPATCH_TIMEOUT).unwrap(),
            Destination::Create(3)
        );
    }

    #[test]
    fn pin_follows_its_desktop_and_falls_back_to_first_when_removed() {
        let home = format!("{:?}", GUID::from_u128(2));
        assert_eq!(pin_home(&snapshot(&[1, 2, 3], 0), Some(&home)), 1);
        assert_eq!(pin_home(&snapshot(&[1, 3, 2], 0), Some(&home)), 2);
        assert_eq!(pin_home(&snapshot(&[1, 3], 1), Some(&home)), 0);
        assert_eq!(pin_home(&snapshot(&[1], 0), Some(&home)), 0);
        assert_eq!(pin_home(&snapshot(&[1, 2], 1), None), 0);
    }

    #[test]
    fn selector_keeps_its_destination_across_transient_foregrounds() {
        let start = Instant::now();
        let end = selector_deadline(start, 1.0);
        let mut state = SystemState {
            desktop_transition: Some(DesktopTransition {
                target: Some(7),
                until: end,
            }),
            ..Default::default()
        };
        assert_eq!(state.bar_foreground(start), Some(7));
        state.active = Some(crate::state::ActiveWindow {
            hwnd: 3,
            title: String::new(),
            app_id: String::new(),
        });
        assert_eq!(state.bar_foreground(start + RETRY), Some(7));
        assert_eq!(state.bar_foreground(end), Some(3));
        state.desktop_transition = None;
        assert_eq!(state.bar_foreground(start + RETRY), Some(3));
    }

    #[test]
    fn switching_without_an_app_filters_stale_focus_but_accepts_shared_windows() {
        let now = Instant::now();
        let end = selector_deadline(now, 0.6);
        let state = SystemState {
            desktop_apps: vec![
                vec![DesktopApp {
                    windows: vec![11, 12],
                    ..Default::default()
                }],
                vec![],
            ],
            shared_windows: [12].into(),
            desktops: snapshot(&[1, 2], 1),
            desktop_transition: Some(DesktopTransition {
                target: None,
                until: end,
            }),
            ..Default::default()
        };
        assert!(state.transient_foreground(11, now));
        assert!(!state.transient_foreground(12, now));
        assert!(!state.transient_foreground(13, now));
        assert!(!state.transient_foreground(11, end));
        assert_eq!(state.bar_foreground(now), None);
    }

    #[test]
    fn jumping_over_a_game_ignores_only_off_desktop_foregrounds_during_the_slide() {
        let now = Instant::now();
        let end = selector_deadline(now, 1.0);
        let apps = [11, 22, 33].map(|hwnd| {
            vec![DesktopApp {
                windows: vec![hwnd],
                ..Default::default()
            }]
        });
        let mut state = SystemState {
            desktop_apps: apps.into(),
            desktops: snapshot(&[1, 2, 3], 2),
            desktop_transition: Some(DesktopTransition {
                target: Some(33),
                until: end,
            }),
            ..Default::default()
        };
        assert!(state.transient_foreground(11, now));
        assert!(state.transient_foreground(22, now));
        assert!(!state.transient_foreground(33, now));
        assert!(!state.transient_foreground(44, now));
        assert!(!state.transient_foreground(22, end));

        state.desktops.current = 0;
        state.desktop_transition = Some(DesktopTransition {
            target: Some(11),
            until: end,
        });
        assert!(state.transient_foreground(22, now));
        assert!(!state.transient_foreground(11, now));

        // A deliberate switch to the game must still hide the bar.
        state.desktops.current = 1;
        state.desktop_transition = Some(DesktopTransition {
            target: Some(22),
            until: end,
        });
        assert!(!state.transient_foreground(22, now));
    }

    #[test]
    fn selector_handoff_scales_but_never_outlasts_a_normal_slide() {
        let start = Instant::now();
        assert_eq!(selector_deadline(start, 0.0), start);
        assert!(selector_deadline(start, 0.6) < selector_deadline(start, 1.0));
        assert_eq!(selector_deadline(start, 5.0), selector_deadline(start, 1.0));
    }

    #[test]
    fn direct_jump_finishes_on_the_first_matching_read() {
        let start = Instant::now();
        let mut pending = Pending::new(
            start,
            Some(Destination::Existing(GUID::from_u128(3))),
            vec![7],
        );
        let mut current = snapshot(&[1, 2, 3], 0);
        assert_eq!(pending.retry_in(start, None), Some(RETRY));
        current.current = 1;
        pending.registry_changed(start);
        assert_eq!(pending.retry_in(start, Some(&current)), Some(RETRY));
        assert_eq!(pending.activation(&current), None);
        current.current = 2;
        assert_eq!(pending.retry_in(start, Some(&current)), None);
        assert_eq!(pending.activation(&current), Some([7].as_slice()));
    }

    #[test]
    fn reordered_destination_is_matched_by_id() {
        let now = Instant::now();
        let pending = Pending::new(
            now,
            Some(Destination::Existing(GUID::from_u128(2))),
            vec![8],
        );
        let reordered = snapshot(&[2, 1], 0);
        assert_eq!(pending.retry_in(now, Some(&reordered)), None);
        assert!(pending.activation(&reordered).is_some());
    }

    #[test]
    fn create_waits_for_the_last_new_desktop() {
        let now = Instant::now();
        let pending = Pending::new(now, Some(Destination::Create(2)), Vec::new());
        assert_eq!(
            pending.retry_in(now, Some(&snapshot(&[1, 2], 1))),
            Some(RETRY)
        );
        assert_eq!(pending.retry_in(now, Some(&snapshot(&[1, 2, 3], 2))), None);
    }

    #[test]
    fn missed_destination_expires_without_activating_another_desktop() {
        let start = Instant::now();
        let mut pending = Pending::new(
            start,
            Some(Destination::Existing(GUID::from_u128(2))),
            vec![9],
        );
        let actual = snapshot(&[1, 3], 1);
        pending.registry_changed(start + TIMEOUT - RETRY);
        assert_eq!(pending.retry_in(start + TIMEOUT, Some(&actual)), None);
        assert_eq!(pending.retry_in(start + TIMEOUT, None), None);
        assert_eq!(pending.activation(&actual), None);
    }

    #[test]
    fn external_burst_restarts_only_the_short_wait() {
        let start = Instant::now();
        let mut pending = Pending::new(start, None, Vec::new());
        let actual = snapshot(&[1, 2], 1);
        pending.registry_changed(start);
        pending.registry_changed(start + RETRY);
        let stale_tick = start + EXTERNAL_SETTLE;
        assert_eq!(pending.retry_in(stale_tick, Some(&actual)), Some(RETRY));
        assert_eq!(pending.retry_in(stale_tick + RETRY, Some(&actual)), None);
        pending.registry_changed(start + TIMEOUT - RETRY);
        assert_eq!(pending.retry_in(start + TIMEOUT, Some(&actual)), None);
    }

    #[test]
    fn cached_apps_follow_surviving_desktops() {
        let app = DesktopApp {
            windows: vec![42],
            ..Default::default()
        };
        let mut apps = vec![vec![], vec![app.clone()]];
        let switched = snapshot(&[1, 2], 1);
        assert!(!remap_apps(&snapshot(&[1, 2], 0), &switched, &mut apps));
        assert!(remap_apps(&switched, &snapshot(&[2, 3], 1), &mut apps));
        assert_eq!(apps, vec![vec![app], vec![]]);
    }
}
