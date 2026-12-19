use super::*;
use crate::{
    modules::dashboard::{self, Page},
    notifications::{self, Notification, View},
};

impl App {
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
        let viewing = self.screens.iter().any(|screen| {
            !screen.is_fullscreen
                && (screen.notifications.wanted
                    || (screen.dashboard.wanted && screen.dash_state.page == Page::Notifications))
        });
        self.state.notifications.receive(history, monitor, viewing);
        self.mark_all_dirty();
    }

    pub(super) fn notification_action(&mut self, action: Action) {
        if !self.config.notifications.enabled {
            return;
        }
        match action {
            Action::ToggleNotifications => {
                if self
                    .screens
                    .iter()
                    .any(|screen| screen.notifications_pinned)
                {
                    self.return_focus();
                    self.close_keyboard_drawers();
                    for screen in &mut self.screens {
                        screen.notifications_dismissed = true;
                    }
                } else if let Some(i) = self
                    .pointer_screen()
                    .filter(|&i| !self.screens[i].is_fullscreen)
                {
                    let was_open = self.screens[i].notifications.wanted;
                    self.close_keyboard_drawers();
                    let now = Instant::now();
                    let scale = self.config.appearance.anim();
                    let front = tracker::foreground_window();
                    if !self.screens.iter().any(|screen| screen.id() == front) {
                        self.previous_front = front;
                    }
                    let screen = &mut self.screens[i];
                    screen.dashboard.set(false, scale, now);
                    screen.dashboard_pinned = false;
                    screen.notifications.set(true, scale, now);
                    screen.notifications_pinned = true;
                    if !was_open {
                        screen.notification_offset = 0;
                    }
                    self.state.notifications.viewed();
                    screen.set_activatable(true);
                    self.keyboard = Some(screen.id());
                    take_focus(screen.hwnd);
                }
            }
            Action::NotificationPanel => return,
            Action::ToggleNotificationQuiet => self.state.notifications.toggle_quiet(),
            Action::ClearNotifications => self.state.notifications.clear(),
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
                *offset = self.state.notifications.scroll(*offset, step, rows);
            }
            Action::OpenWindowsNotifications => {
                if let Some(i) = self.pointer_screen()
                    && self.screens[i].dashboard.wanted
                    && self.screens[i].dash_state.page == Page::Notifications
                {
                    self.toggle_dashboard();
                }
                self.close_keyboard_drawers();
                shell_launcher::open_notifications();
            }
            _ => return,
        }
        self.mark_all_dirty();
    }
}
