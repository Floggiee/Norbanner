//! A wallpaper of its own for a screen, over the one every screen shows: a
//! picture, a GIF or a video, set by the screen's number in the settings.
//! While that screen is drawn, its wallpaper takes the place of the shared
//! one in the state, so its glass and its boxes are made of it too.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Arc,
    thread,
    time::Instant,
};

use norbanner_shell::{icons::IconImage, wallpaper};
use windows::Win32::{
    Foundation::HWND,
    System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx},
};

use super::{App, Work, wake};
use crate::{
    live_wallpaper::Live, modules::notice::Kind, render::paint, state::SystemState, strings::word,
};

/// The numbers of these pictures start here: never one of the shared
/// wallpaper's, whose count starts at 0.
const FIRST: u32 = 1 << 30;

type Numbered = Option<(u32, Arc<IconImage>)>;

pub struct ScreenWall {
    path: PathBuf,
    /// The picture (or a video's still) at the screen's size, and small and
    /// blurred, for the glass.
    still: Numbered,
    glass: Numbered,
    live: Option<Live>,
    /// The animated one has a frame to show.
    moving: bool,
    before: Option<(u32, Arc<IconImage>, Instant)>,
}

pub type ScreenWalls = BTreeMap<u32, ScreenWall>;

impl ScreenWall {
    /// The animated one, if it has a frame to show (`moving`, which is in the
    /// state while this wallpaper is on).
    pub fn live(&self, moving: bool) -> Option<&Live> {
        self.live.as_ref().filter(|_| moving)
    }

    fn swap(&mut self, state: &mut SystemState) {
        std::mem::swap(&mut state.wallpaper, &mut self.still);
        std::mem::swap(&mut state.backdrop, &mut self.glass);
        std::mem::swap(&mut state.wallpaper_before, &mut self.before);
        std::mem::swap(&mut state.live, &mut self.moving);
    }
}

/// Puts screen `number`'s own wallpaper in the state, if it has one ready;
/// [`take_off`] puts the shared one back, and must follow when `true`.
pub fn put_on(state: &mut SystemState, walls: &mut ScreenWalls, number: u32) -> bool {
    let Some(wall) = walls
        .get_mut(&number)
        .filter(|wall| wall.still.is_some() || wall.moving)
    else {
        return false;
    };
    state.own_wall = Some(wall.moving);
    wall.swap(state);
    true
}

pub fn take_off(state: &mut SystemState, walls: &mut ScreenWalls, number: u32) {
    if let Some(wall) = walls.get_mut(&number) {
        wall.swap(state);
        state.own_wall = None;
    }
}

fn forget(wall: &ScreenWall) {
    for (kind, image) in [("desk-wallpaper", &wall.still), ("desk-glass", &wall.glass)] {
        if let Some((number, _)) = image {
            paint::forget_image(crate::state::image_key(&format!("{kind}:{number}")));
        }
    }
}

impl App {
    /// Reads, starts or lets go of each screen's own wallpaper to match the
    /// settings; an animated one rests while its screen is covered.
    pub(super) fn sync_screen_walls(&mut self) {
        let wanted: BTreeMap<u32, (PathBuf, u32, bool)> = (0..self.desks.len())
            .filter_map(|i| {
                let number = self.desk_number(i);
                let path = Path::new(self.config.desktop.own_wallpaper(number));
                let desk = &self.desks[i];
                let side = (desk.rect.right - desk.rect.left)
                    .max(desk.rect.bottom - desk.rect.top)
                    .max(640) as u32;
                path.is_file().then(|| {
                    let covered = desk.covered && !desk.raised();
                    (number, (path.to_path_buf(), side, covered))
                })
            })
            .collect();
        let before = self.screen_walls.len();
        self.screen_walls.retain(|number, wall| {
            let stays = wanted
                .get(number)
                .is_some_and(|(path, ..)| *path == wall.path);
            if !stays {
                forget(wall);
            }
            stays
        });
        let mut changed = self.screen_walls.len() != before;
        for (number, (path, side, covered)) in wanted {
            if let Some(wall) = self.screen_walls.get_mut(&number) {
                if let Some(live) = wall.live.as_mut() {
                    live.set_paused(covered);
                    live.sleep(Instant::now());
                    if live.failed() {
                        // Its still stays.
                        wall.live = None;
                        wall.moving = false;
                        changed = true;
                    }
                }
                continue;
            }
            let moves = wallpaper::media(&path).is_some_and(wallpaper::Media::moves);
            let live = moves
                .then(|| Live::open(&path.to_string_lossy(), side, &self.gpu))
                .flatten();
            self.read_screen_wall(number, path.clone(), side);
            self.screen_walls.insert(
                number,
                ScreenWall {
                    path,
                    still: None,
                    glass: None,
                    live,
                    moving: false,
                    before: None,
                },
            );
            changed = true;
        }
        if changed {
            self.rest_soon();
            self.mark_all_dirty();
        }
    }

    fn read_screen_wall(&self, number: u32, path: PathBuf, side: u32) {
        let tx = self.work_tx.clone();
        let control = self.control.0 as isize;
        let _ = thread::Builder::new()
            .name("screen-wallpaper".into())
            .spawn(move || {
                // SAFETY: COM for this worker thread only.
                let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
                let Some(sharp) = wallpaper::full(&path, side) else {
                    norbanner_shell::log::line("a screen's own wallpaper could not be read");
                    return;
                };
                let mut glass = crate::backdrop::shrink(&sharp, 360);
                let radius = (glass.width.max(glass.height) / 30).max(2) as usize;
                crate::backdrop::blur(&mut glass, radius);
                let _ = tx.send(Work::ScreenWall(number, path, sharp, glass));
                wake(control);
            });
    }

    pub(super) fn screen_wall_read(
        &mut self,
        number: u32,
        path: &Path,
        sharp: IconImage,
        glass: IconImage,
    ) {
        let Some(wall) = self
            .screen_walls
            .get_mut(&number)
            .filter(|wall| wall.path == path)
        else {
            // Another one was chosen since.
            return;
        };
        forget(wall);
        let id = FIRST + self.screen_wall_count;
        self.screen_wall_count += 1;
        wall.still = Some((id, Arc::new(sharp)));
        wall.glass = Some((id, Arc::new(glass)));
        self.rest_soon();
        self.mark_all_dirty();
    }

    /// The newest frame of each screen's animated wallpaper. Whether any
    /// changed.
    pub(super) fn advance_screen_walls(&mut self, now: Instant) -> bool {
        let mut changed = false;
        for wall in self.screen_walls.values_mut() {
            if let Some(live) = wall.live.as_mut() {
                changed |= live.advance(&self.gpu, now);
                wall.moving = live.shown();
            }
        }
        changed
    }

    pub(super) fn any_live(&self) -> bool {
        self.live.is_some() || self.screen_walls.values().any(|w| w.live.is_some())
    }

    /// Every animated wallpaper there is.
    pub(super) fn lives(&self) -> impl Iterator<Item = &Live> {
        self.live
            .iter()
            .chain(self.screen_walls.values().filter_map(|w| w.live.as_ref()))
    }

    /// Gives screen `number` a wallpaper of its own, or (empty) the shared
    /// one again.
    pub(super) fn set_screen_wall(&mut self, number: u32, path: String) {
        self.save_config(|c| {
            c.desktop
                .screens
                .entry(number.to_string())
                .or_default()
                .wallpaper
                .clone_from(&path);
        });
        self.config
            .desktop
            .screens
            .entry(number.to_string())
            .or_default()
            .wallpaper = path;
        self.sync_screen_walls();
    }

    /// Asks for a screen's own wallpaper.
    pub(super) fn pick_screen_wall(&mut self, number: u32, owner: HWND) {
        let Some(path) = crate::picker::wallpaper(owner, word("screen_wall")) else {
            return;
        };
        if wallpaper::media(Path::new(&path)).is_none() {
            return self.tell(
                Kind::Failed,
                word("wall_failed"),
                word("wall_unsupported_body"),
            );
        }
        self.set_screen_wall(number, path);
    }
}
