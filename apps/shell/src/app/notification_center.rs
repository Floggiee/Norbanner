use super::*;
use crate::{
    modules::dashboard::{self, Page},
    notifications::{self, Notification, View},
};
use norbanner_shell::pins::Pin;

fn sender_window(state: &SystemState, id: &str, pin: Option<&Pin>) -> Option<isize> {
    state
        .desktop_apps
        .iter()
        .enumerate()
        .flat_map(|(desktop, apps)| {
            apps.iter().filter_map(move |app| {
                let exact = app.app_id.eq_ignore_ascii_case(id);
                if !exact && !pin.is_some_and(|p| p.owns(&app.app_id)) {
                    return None;
                }
                let hwnd = app.windows.first().copied()?;
                Some((exact, desktop == state.desktops.current, hwnd))
            })
        })
        .max_by_key(|&(exact, here, _)| (exact, here))
        .map(|(_, _, hwnd)| hwnd)
}

impl App {
    fn open_windows_notifications(&mut self) {
        if let Some(i) = self.pointer_screen()
            && self.screens[i].dashboard.wanted
            && self.screens[i].dash_state.page == Page::Notifications
        {
            self.toggle_dashboard();
        }
        self.close_keyboard_drawers();
        shell_launcher::open_notifications();
    }

    fn open_notification(&mut self, key: notifications::Key) {
        let sender = self.state.notifications.click_target(key, &self.state.apps);
        self.state.notifications.dismiss_banner(key);
        self.notification_click = self.notification_click.wrapping_add(1);
        let Some((id, activation)) = sender else {
            self.open_windows_notifications();
            return;
        };
        if let Some(action) = activation {
            let tx = self.work_tx.clone();
            let control = self.control.0 as isize;
            let click = self.notification_click;
            let fallback = id.clone();
            // The sender's COM server can take time to start.
            if thread::Builder::new()
                .name("toast-click".into())
                .spawn(move || {
                    if !action.invoke()
                        && tx.send(Work::NotificationFallback(click, fallback)).is_ok()
                    {
                        wake(control);
                    }
                })
                .is_ok()
            {
                self.close_drawers(Instant::now());
                return;
            }
        }
        self.open_sender(id);
    }

    pub(super) fn open_sender(&mut self, id: String) {
        // Only launch a known app or pin. Never execute a path or arguments
        // supplied by the toast. Resolve shortcuts only on an actual click.
        let pin = self
            .pins
            .iter()
            .find(|pin| pin.owns(&id))
            .cloned()
            .or_else(|| {
                self.state
                    .apps
                    .iter()
                    .find(|app| app.id.eq_ignore_ascii_case(&id))
                    .map(|app| Pin::new(&app.id))
            });
        let window = sender_window(&self.state, &id, pin.as_ref()).or_else(|| {
            self.refresh_desktop_apps();
            sender_window(&self.state, &id, pin.as_ref())
        });
        if let Some(hwnd) = window {
            self.close_drawers(Instant::now());
            self.perform(Action::FocusWindow(hwnd));
        } else if let Some(pin) = pin {
            self.close_drawers(Instant::now());
            shell_launcher::open_detached(&pin.id);
        } else {
            self.open_windows_notifications();
        }
    }

    pub(super) fn configure_notifications(&mut self) {
        hotkeys::set_notifications_key(self.config.notifications.enabled);
        if self.config.notifications.enabled == self.notifications_watch.is_some() {
            return;
        }
        self.notifications_generation = self.notifications_generation.wrapping_add(1);
        notifications::set_replacing_banners(false);
        if self
            .screens
            .iter()
            .any(|screen| screen.notifications.wanted)
        {
            self.close_keyboard_drawers();
        }
        self.state.notifications.reset();
        if !self.config.notifications.enabled {
            self.notifications_watch = None;
            let now = Instant::now();
            for screen in &mut self.screens {
                if screen.dash_state.page == Page::Notifications {
                    screen.dash_state.select(Page::Dashboard, 0.0, now);
                    screen.dirty = true;
                }
            }
            return;
        }
        let control = self.control.0 as isize;
        let generation = self.notifications_generation;
        let tx = self.work_tx.clone();
        self.notifications_watch = notifications::watch(move |history| {
            if tx.send(Work::Notifications(generation, history)).is_ok() {
                // SAFETY: Posts a wake-up to the shell's control window.
                unsafe {
                    use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
                    let _ = PostMessageW(
                        Some(HWND(control as *mut _)),
                        WM_WORKER,
                        WPARAM(0),
                        LPARAM(0),
                    );
                }
            }
        });
    }

    pub(super) fn viewing_notifications(&self) -> bool {
        self.screens.iter().any(|screen| {
            !screen.is_fullscreen
                && (screen.notifications.wanted
                    || (screen.dashboard.wanted && screen.dash_state.page == Page::Notifications))
        })
    }

    pub(super) fn notifications_arrived(
        &mut self,
        generation: u64,
        history: Option<Vec<Notification>>,
    ) {
        if generation != self.notifications_generation || !self.config.notifications.enabled {
            return;
        }
        notifications::set_replacing_banners(history.is_some());
        let monitor = if full_screen_app() {
            None
        } else {
            self.pointer_screen().map(|i| self.screens[i].monitor)
        };
        let viewing = self.viewing_notifications();
        self.state.notifications.receive(history, monitor, viewing);
        self.mark_all_dirty();
    }

    pub(super) fn notification_action(&mut self, action: Action) {
        if !self.config.notifications.enabled {
            return;
        }
        match action {
            Action::NotificationPanel => return,
            Action::OpenNotification(key) => self.open_notification(key),
            Action::ToggleNotificationQuiet => self.state.notifications.toggle_quiet(),
            Action::ClearNotifications => {
                self.state.notifications.clear();
                self.state.inbox.clear();
            }
            Action::InboxRemove(id) => self.state.inbox.remove(id),
            Action::DismissNotification(key) => self.state.notifications.dismiss(key),
            Action::DismissBanner(key) => self.state.notifications.dismiss_banner(key),
            Action::ScrollNotifications(view, step) => {
                let i = match view {
                    View::Drawer => self
                        .screens
                        .iter()
                        .position(|screen| screen.notifications.wanted),
                    View::Dashboard => self.pointer_screen().filter(|&i| {
                        let screen = &self.screens[i];
                        screen.dashboard.wanted && screen.dash_state.page == Page::Notifications
                    }),
                };
                let Some(screen) = i.and_then(|i| self.screens.get_mut(i)) else {
                    return;
                };
                let (offset, rows) = match view {
                    View::Drawer => {
                        let tokens = Tokens::for_scale(&self.config, screen.scale);
                        (
                            &mut screen.notification_offset,
                            notifications::rows(&tokens, screen.placements.notifications.content.h),
                        )
                    }
                    View::Dashboard => {
                        let tokens = Tokens::for_dashboard(&self.config, screen.scale);
                        let body =
                            dashboard::page_body(&tokens, screen.placements.dashboard.content);
                        (
                            &mut screen.dash_state.notification_offset,
                            notifications::rows(&tokens, body.h),
                        )
                    }
                };
                *offset = notifications::scroll(&self.state, *offset, step, rows);
            }
            Action::OpenWindowsNotifications => self.open_windows_notifications(),
            _ => return,
        }
        self.mark_all_dirty();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sender_prefers_local_windows_and_can_follow_an_app_to_another_desktop() {
        let app = |id: &str, hwnd| DesktopApp {
            app_id: id.into(),
            windows: vec![hwnd],
            ..Default::default()
        };
        let mut state = SystemState::default();
        let id = r"shell:AppsFolder\Example!App";
        state.desktop_apps = vec![vec![app("unrelated", 1), app(id, 2)], vec![app(id, 3)]];
        assert_eq!(sender_window(&state, &id.to_lowercase(), None), Some(2));
        state.desktop_apps[0].pop();
        assert_eq!(sender_window(&state, id, None), Some(3));
        assert_eq!(sender_window(&state, "Example", None), None);
    }
}
