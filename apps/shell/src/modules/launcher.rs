//! The launcher at the bottom of the screen. Typing searches the Start
//! menu's apps; a leading `>` lists commands (calculator, wallpaper,
//! colour variant, light/dark, session actions); arithmetic shows its
//! result live.

use std::{
    cell::Cell,
    path::PathBuf,
    time::{Duration, Instant},
};

use norbanner_config::{Config, LauncherDesign};
use norbanner_core::{calc, fuzzy, geom::Rect, sdf::Blob};
use norbanner_shell::{apps::App, desktop_items, session, wallpaper::Folder};
use norbanner_theme::{Color, Palette};

use super::{
    categories::{self, Category},
    gallery::{self, Gallery},
};
use crate::{
    actions::Action,
    icons,
    render::paint::TextStyle,
    state,
    strings::{text, word},
    ui::{Ctx, Slider, Ui},
};

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    App(String),
    Calc(String),
    /// Puts this text in the search field (e.g. `>wallpaper `).
    Complete(String),
    Run(Action),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub kind: Kind,
    pub title: String,
    pub subtitle: String,
    pub glyph: char,
    /// A command's id, shown as what to type (`>neon`); empty otherwise.
    pub tag: &'static str,
    /// A command's group ([`WALLPAPERS`] … [`ENDING`]), for the dividers
    /// and colours; 0 otherwise.
    pub group: u8,
}

#[derive(Default)]
pub struct LauncherState {
    pub query: String,
    pub selected: usize,
    pub first: usize,
    pub items: Vec<Item>,
    /// How it is laid out, as Settings had it at the last refresh.
    pub look: Look,
    /// Nothing typed: the home view (greeting, shortcuts, frequent apps
    /// as a grid) instead of a result list.
    pub home: bool,
    /// Visible rows on the Windows-style home grid. Lists use the measured fit.
    grid_rows: Option<usize>,
    list_columns: usize,
    /// Whether the home view uses the Typebar/Spotlight list scrolling (`first`).
    list_home: bool,
    /// What the home view shows below the pinned apps.
    pub view: View,
    /// The apps by category, the categories in display order, empty ones
    /// left out.
    pub categories: Vec<(Category, Vec<Item>)>,
    /// The home view's grid: the most launched apps, then alphabetical.
    pub pinned: Vec<Item>,
    /// The apps shown when the typebar search is empty.
    pub typebar_starred: Vec<Item>,
    /// The apps used most beyond those of the grid.
    pub most: Vec<Item>,
    /// The home view's app list: "Most used", then every app under its
    /// letter.
    pub list: Vec<Row>,
    /// The first row of `list` shown.
    pub list_first: usize,
    /// Ids of the apps pinned to Windows' taskbar: the grid starts with
    /// them.
    pub taskbar: Vec<String>,
    /// How much Windows has seen each app used (runs and minutes in
    /// focus), by app id.
    pub windows_usage: std::collections::HashMap<String, u32>,
    /// How many times each app was opened from the launcher.
    usage: std::collections::HashMap<String, u32>,
    usage_loaded: bool,
    /// The wallpaper command's gallery, while it shows.
    pub gallery: Option<Gallery>,
    /// The rows of results that fit, as last drawn.
    pub fit: Cell<usize>,
    /// The same for the home view's scrolling list or grid.
    pub home_fit: Cell<usize>,
    /// The keyboard languages installed (handle, name) and the one in use,
    /// for `>keyboard `.
    pub layouts: Vec<(isize, String)>,
    pub layout: isize,
    /// The desktop item being renamed (its id and the name shown), for
    /// `>rename `.
    pub renaming: Option<(String, String)>,
    /// What the last command is doing or did, and since when.
    pub status: Option<(Status, Instant)>,
}

/// What a command is doing or did, shown over the bottom of the launcher.
#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    Working(String),
    Done(String),
    Failed(String),
}

/// How long a finished command's status stays.
pub const STATUS_SHOWN: Duration = Duration::from_millis(2600);

/// The launcher's layouts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    /// The pinned apps over a tile for each category.
    #[default]
    Classic,
    /// The categories down the left, their apps on the right.
    Sidebar,
    /// Every app as a large icon on a tile of its colour, the categories
    /// as chips over them.
    Grid,
    /// A narrow column: the pinned apps in a row, then the A–Z list.
    Compact,
}

impl Look {
    pub fn of(config: &Config) -> Self {
        match config.launcher.style.as_str() {
            "sidebar" => Self::Sidebar,
            "grid" => Self::Grid,
            "compact" => Self::Compact,
            _ => Self::Classic,
        }
    }

    /// Columns of its app grids.
    const fn columns(self) -> usize {
        match self {
            Self::Classic | Self::Compact => GRID_COLUMNS,
            Self::Sidebar => 5,
            Self::Grid => 7,
        }
    }

    /// How many apps lead the home view.
    const fn pins(self) -> usize {
        match self {
            Self::Classic => GRID_COLUMNS * GRID_ROWS,
            Self::Sidebar => 15,
            Self::Grid => 14,
            Self::Compact => GRID_COLUMNS,
        }
    }
}

/// The home view: pinned apps over the categories, one category's apps,
/// or every app A–Z.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Categories,
    Category(usize),
    List,
}

/// A row of the home view's app list.
#[derive(Clone, Debug, PartialEq)]
pub enum Row {
    Header(String),
    App(Item),
}

/// Columns and rows of the home view's app grid.
pub const GRID_COLUMNS: usize = 6;
pub const GRID_ROWS: usize = 2;
pub const GRID_ROWS_WITHOUT_CATEGORIES: usize = 5;

pub const fn home_grid_rows(show_categories: bool) -> usize {
    if show_categories {
        GRID_ROWS
    } else {
        GRID_ROWS_WITHOUT_CATEGORIES
    }
}

pub const fn home_grid_capacity(show_categories: bool) -> usize {
    GRID_COLUMNS * home_grid_rows(show_categories)
}
/// Help files, manuals, uninstallers and websites Start lists beside the
/// apps they belong to.
fn is_helper(name: &str) -> bool {
    let name = norbanner_core::fuzzy::fold(name);
    [
        "help",
        "ayuda",
        "aide",
        "ajuda",
        "uninstall",
        "desinstal",
        "readme",
        "leame",
        "lisezmoi",
        "manual",
        "documentation",
        "documentacion",
        "website",
        "sitio web",
        "release notes",
        "notas de la version",
        "license",
        "licencia",
        "faq",
        "what's new",
        "novedades",
    ]
    .iter()
    .any(|word| name.contains(word))
}

/// Apps most people open often, to fill the grid before any record of use.
fn is_well_known(id: &str) -> bool {
    let id = id.to_ascii_lowercase();
    [
        "microsoft.windows.explorer",
        "immersivecontrolpanel",
        "microsoft.windowsstore",
        "windowscalculator",
        "microsoft.windows.photos",
        "windowsnotepad",
        "windowsterminal",
        "msedge",
        "chrome",
        "firefox",
        "spotify",
        "discord",
        "steam",
        "whatsapp",
        "telegram",
        "vscode",
        "visualstudiocode",
        "winword",
        "excel",
        "powerpnt",
        "outlook",
        "msteams",
        "paint",
        "screensketch",
        "windowscamera",
    ]
    .iter()
    .any(|token| id.contains(token))
}

/// Rows in the "Most used" part of the app list.
const MOST_USED: usize = 5;

fn usage_path() -> std::path::PathBuf {
    norbanner_config::data_dir().join("launches.json")
}

/// Coalesces `launches.json` writes onto a single background worker thread so
/// launching an app never blocks the UI thread on synchronous disk I/O.
fn save_usage_async(json: String) {
    use std::sync::{OnceLock, mpsc};
    static WRITER: OnceLock<Option<mpsc::Sender<String>>> = OnceLock::new();
    let tx = WRITER.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<String>();
        let spawned = std::thread::Builder::new()
            .name("launcher-usage-save".into())
            .spawn(move || {
                while let Ok(mut latest) = rx.recv() {
                    while let Ok(newer) = rx.try_recv() {
                        latest = newer;
                    }
                    let path = usage_path();
                    if let Some(folder) = path.parent() {
                        let _ = std::fs::create_dir_all(folder);
                    }
                    let tmp = path.with_extension("json.tmp");
                    if std::fs::write(&tmp, latest.as_bytes()).is_ok() {
                        if std::fs::rename(&tmp, &path).is_err() {
                            let _ = std::fs::write(&path, latest.as_bytes());
                            let _ = std::fs::remove_file(&tmp);
                        }
                    }
                }
            });
        spawned.ok().map(|_| tx)
    });
    if let Some(tx) = tx {
        let _ = tx.send(json);
    }
}

/// Caches `wallpaper::folder()` for 2 seconds per configured path so typing `>`
/// commands doesn't hit `SHGetKnownFolderPath` + `Path::is_dir()` every keystroke.
fn cached_wallpaper_folder(dir: &str) -> Folder {
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant};
    static CACHE: OnceLock<Mutex<Option<(String, Instant, Folder)>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(None));
    let now = Instant::now();
    if let Ok(guard) = cache.lock()
        && let Some((cached_dir, at, folder)) = guard.as_ref()
        && cached_dir == dir
        && now.saturating_duration_since(*at) < Duration::from_secs(2)
    {
        return folder.clone();
    }
    let folder = norbanner_shell::wallpaper::folder(dir);
    if let Ok(mut guard) = cache.lock() {
        *guard = Some((dir.to_string(), now, folder.clone()));
    }
    folder
}

fn command(name: &str, desc: &str, glyph: char, kind: Kind) -> Item {
    Item {
        kind,
        title: name.to_string(),
        subtitle: desc.to_string(),
        glyph,
        tag: "",
        group: 0,
    }
}

impl LauncherState {
    /// The app a click on the launcher would open: in the search results or
    /// anywhere in the home view.
    pub fn app_of(&self, action: &Action) -> Option<String> {
        match action {
            Action::LauncherApp(id) => Some(id.clone()),
            Action::LauncherRun(index) => match &self.items.get(*index)?.kind {
                Kind::App(id) => Some(id.clone()),
                _ => None,
            },
            _ => None,
        }
    }

    pub fn set_status(&mut self, status: Status) {
        self.status = Some((status, Instant::now()));
    }

    /// Whether something in it moves on its own now (frames are needed): a
    /// wallpaper's card growing, or a command's status.
    pub fn animating(&self, now: Instant) -> bool {
        let growing = self.gallery.as_ref().is_some_and(|g| g.moving(now));
        let status = self.status.as_ref().is_some_and(|(status, since)| {
            matches!(status, Status::Working(_))
                || now.saturating_duration_since(*since) < STATUS_SHOWN + Duration::from_millis(300)
        });
        growing || status
    }

    pub fn clear(&mut self) {
        self.renaming = None;
        self.view = View::Categories;
        self.list_first = 0;
        self.query.clear();
        self.selected = 0;
        self.first = 0;
    }

    pub fn type_text(&mut self, text: &str) {
        self.query.push_str(text);
        self.selected = 0;
        self.first = 0;
    }

    pub fn backspace(&mut self, word: bool) {
        if word {
            let trimmed = self.query.trim_end().len();
            self.query.truncate(trimmed);
            let cut = self
                .query
                .rfind(|c: char| c.is_whitespace() || c == '>')
                .map_or(0, |i| i + 1);
            self.query.truncate(cut);
        } else {
            self.query.pop();
        }
        self.selected = 0;
        self.first = 0;
    }

    /// Rows of results that fit at once.
    fn shown(&self) -> usize {
        match self.fit.get() {
            0 => 8,
            fit => fit,
        }
    }

    fn uses_first_scroll(&self) -> bool {
        !self.home || self.grid_rows.is_some() || self.list_home
    }

    /// Moves the selection, and the rows shown after it.
    pub fn move_selection(&mut self, delta: i32) {
        if self.items.is_empty() {
            return;
        }
        let last = self.items.len() as i32 - 1;
        self.selected = (self.selected as i32 + delta).clamp(0, last) as usize;
        if self.uses_first_scroll() {
            self.follow_selection();
        } else {
            self.follow_home();
        }
    }

    pub fn dimensions(&self) -> (usize, usize) {
        if self.in_gallery() {
            (gallery::COLUMNS, gallery::ROWS)
        } else if let Some(rows) = self.grid_rows {
            (self.look.columns(), rows)
        } else {
            (self.list_columns.max(1), self.shown())
        }
    }

    /// A page up (−1) or down (1).
    pub fn page(&mut self, delta: i32) {
        let page = if self.uses_first_scroll() {
            let (columns, rows) = self.dimensions();
            columns * rows
        } else {
            let columns = if self.list_from().is_some() {
                1
            } else {
                self.look.columns()
            };
            self.home_fit.get().max(1) * columns
        };
        self.move_selection(delta * page as i32);
    }

    /// Keep the selection visible and the first item aligned to a row.
    fn follow_selection(&mut self) {
        let (columns, rows) = self.dimensions();
        let row = self.selected / columns;
        let last = self.items.len().div_ceil(columns).saturating_sub(rows);
        let first = (self.first / columns).clamp((row + 1).saturating_sub(rows), row);
        self.first = first.min(last) * columns;
        if let Some(gallery) = &mut self.gallery {
            gallery.touched();
        }
    }

    pub fn select(&mut self, index: usize) {
        self.selected = index.min(self.items.len().saturating_sub(1));
        self.follow_selection();
    }

    /// Whether the wallpaper cards show instead of rows.
    pub fn in_gallery(&self) -> bool {
        self.gallery.as_ref().is_some_and(|g| !g.is_empty())
    }

    /// The wheel: the rows move, and the selection stays among them.
    pub fn scroll(&mut self, delta: i32) {
        if self.in_gallery() {
            // A row of cards at a time, the selection going with it.
            self.move_selection(delta * gallery::COLUMNS as i32);
            return;
        }
        let (columns, _) = self.dimensions();
        self.scroll_to_row((self.first / columns).saturating_add_signed(delta as isize));
    }

    fn scroll_to_row(&mut self, row: usize) {
        let (columns, rows) = self.dimensions();
        let last = self.items.len().div_ceil(columns).saturating_sub(rows);
        self.first = row.min(last) * columns;
        self.selected = self
            .selected
            .clamp(self.first, self.first + columns * rows - 1)
            .min(self.items.len().saturating_sub(1));
    }

    /// Keep a grabbed thumb under the pointer. Clicking the track centres it.
    pub fn pin_drag_range(&self, track: Rect, y: f32) -> Option<Rect> {
        let (columns, rows) = self.dimensions();
        let total = self.items.len().div_ceil(columns);
        if !self.home || total <= rows || track.h <= 18.0 {
            return None;
        }
        let thumb = scroll_thumb(track, self.first / columns, rows, total);
        let grab = if (thumb.y..=thumb.bottom()).contains(&y) {
            y - thumb.y
        } else {
            thumb.h / 2.0
        };
        Some(Rect::new(
            track.x,
            track.y + grab,
            track.w,
            track.h - thumb.h,
        ))
    }

    pub fn scroll_pins(&mut self, fraction: f32) {
        if self.home {
            let (columns, rows) = self.dimensions();
            let last = self.items.len().div_ceil(columns).saturating_sub(rows);
            self.scroll_to_row((fraction.clamp(0.0, 1.0) * last as f32).round() as usize);
        }
    }

    /// Counts a launch of `id`, so it rises among the frequent apps.
    pub fn record(&mut self, id: &str) {
        self.load_usage();
        *self.usage.entry(id.to_string()).or_insert(0) += 1;
        if let Ok(text) = serde_json::to_string(&self.usage) {
            save_usage_async(text);
        }
    }

    fn load_usage(&mut self) {
        if self.usage_loaded {
            return;
        }
        self.usage_loaded = true;
        if let Ok(text) = std::fs::read_to_string(usage_path()) {
            self.usage = serde_json::from_str(&text).unwrap_or_default();
        }
    }

    /// Builds the home view: the grid, "Most used" and the A–Z list.
    fn build_home(&mut self, apps: &[App], config: &Config) {
        self.load_usage();
        let item = |app: &App| app_item(app, false);
        let mut alphabetical: Vec<&App> = apps.iter().collect();
        alphabetical.sort_by_key(|app| app.name.to_lowercase());
        // Launches from here weigh more than Windows' record of runs and
        // minutes in focus.
        let score = |app: &&App| {
            self.usage.get(&app.id).copied().unwrap_or(0) * 5
                + self.windows_usage.get(&app.id).copied().unwrap_or(0)
        };
        let start_pins: Vec<&App> = config
            .launcher
            .pins
            .iter()
            .filter_map(|id| apps.iter().find(|app| app.id.eq_ignore_ascii_case(id)))
            .collect();
        let taskbar_pins: Vec<&App> = self
            .taskbar
            .iter()
            .filter_map(|id| apps.iter().find(|app| &app.id == id))
            .collect();
        let is_pin = |app: &&App| {
            start_pins.iter().any(|p| p.id == app.id) || taskbar_pins.iter().any(|p| p.id == app.id)
        };
        let mut used: Vec<&App> = alphabetical
            .iter()
            .copied()
            .filter(|a| score(a) > 0 && !is_helper(&a.name))
            .collect();
        used.sort_by_key(|app| std::cmp::Reverse(score(app)));
        // "Most used" leaves out the pins, which lead the grid anyway.
        let most: Vec<&App> = used
            .iter()
            .copied()
            .filter(|a| !is_pin(a))
            .take(MOST_USED)
            .collect();
        // The grid: launcher and taskbar pins, then what is used most, then well
        // known apps, then the rest; never help files or uninstallers.
        let capacity = home_grid_capacity(config.launcher.show_categories);
        // Only suggested apps are limited to the first page.
        let mut pinned = start_pins.clone();
        for app in taskbar_pins {
            if !pinned.iter().any(|p| p.id == app.id) {
                pinned.push(app);
            }
        }
        let well_known = alphabetical
            .iter()
            .copied()
            .filter(|a| is_well_known(&a.id));
        let rest = alphabetical.iter().copied().filter(|a| !is_helper(&a.name));
        let target_pins = if self.look == Look::Classic {
            capacity
        } else {
            self.look.pins()
        };
        for app in used
            .iter()
            .copied()
            .filter(|a| !most.iter().any(|m| m.id == a.id))
            .chain(well_known)
            .chain(rest)
        {
            if pinned.len() >= target_pins {
                break;
            }
            if !pinned.iter().any(|p| p.id == app.id) {
                pinned.push(app);
            }
        }
        if self.look != Look::Classic {
            pinned.truncate(self.look.pins());
        }
        self.pinned = pinned.into_iter().map(item).collect();
        self.typebar_starred = start_pins
            .iter()
            .map(|app| app_item(app, show_app_category(config)))
            .collect();
        self.most = most.iter().map(|app| item(app)).collect();
        let mut list = Vec::new();
        if !most.is_empty() {
            list.push(Row::Header(text().most_used.to_string()));
            list.extend(most.into_iter().map(|a| Row::App(item(a))));
        }
        let mut letter = String::new();
        // Help files and uninstallers stay reachable by searching.
        for app in alphabetical.into_iter().filter(|a| !is_helper(&a.name)) {
            let first = app
                .name
                .chars()
                .next()
                .filter(|c| c.is_alphabetic())
                .map_or("#".to_string(), |c| c.to_uppercase().collect());
            if first != letter {
                letter = first.clone();
                list.push(Row::Header(first));
            }
            list.push(Row::App(item(app)));
        }
        self.list = list;
        self.list_first = self.list_first.min(self.list.len().saturating_sub(1));
        // Categories: most used first inside each.
        let mut ranked: Vec<&App> = apps.iter().filter(|a| !is_helper(&a.name)).collect();
        ranked.sort_by_key(|app| (std::cmp::Reverse(score(app)), app.name.to_lowercase()));
        self.categories = categories::ALL
            .iter()
            .map(|&category| {
                let items: Vec<Item> = ranked
                    .iter()
                    .copied()
                    .filter(|app| categories::classify(&app.name, &app.id) == category)
                    .map(item)
                    .collect();
                (category, items)
            })
            .filter(|(_, items)| !items.is_empty())
            .collect();
    }

    /// Scrolls the A–Z list, or a category's grid, by `delta` rows.
    pub fn scroll_list(&mut self, delta: i32) {
        let last = if self.list_from().is_some() {
            self.list.len().saturating_sub(1)
        } else if self.grid_scrolls() {
            // The last row stays at the bottom.
            let rows = self.items.len().div_ceil(self.look.columns());
            rows.saturating_sub(self.home_fit.get().max(1))
        } else {
            0
        };
        self.list_first = (self.list_first as i32 + delta).clamp(0, last as i32) as usize;
    }

    /// Shows `view` in the home view, from its top.
    pub fn show(&mut self, view: View) {
        self.view = view;
        self.list_first = 0;
        self.selected = 0;
        if self.home {
            self.items = self.home_items();
        }
    }

    /// The apps the home view shows, in the order the arrows go through
    /// them.
    fn home_items(&self) -> Vec<Item> {
        let listed = || {
            self.list.iter().filter_map(|row| match row {
                Row::App(item) => Some(item),
                Row::Header(_) => None,
            })
        };
        match (self.view, self.look) {
            (View::Category(i), _) => self
                .categories
                .get(i)
                .map_or_else(Vec::new, |(_, items)| items.clone()),
            (View::List, _) => listed().cloned().collect(),
            (View::Categories, Look::Classic) => self.pinned.clone(),
            (View::Categories, Look::Sidebar) => {
                self.pinned.iter().chain(&self.most).cloned().collect()
            }
            (View::Categories, Look::Compact) => {
                self.pinned.iter().chain(listed()).cloned().collect()
            }
            (View::Categories, Look::Grid) => {
                // The list has the most used ones twice.
                let mut seen = std::collections::HashSet::new();
                self.pinned
                    .iter()
                    .chain(listed())
                    .filter(|item| match &item.kind {
                        Kind::App(id) => seen.insert(id.clone()),
                        _ => true,
                    })
                    .cloned()
                    .collect()
            }
        }
    }

    /// Where, among the home view's apps, those of the A–Z list start;
    /// `None` while it shows none.
    fn list_from(&self) -> Option<usize> {
        match (self.view, self.look) {
            (View::List, _) => Some(0),
            (View::Categories, Look::Compact) => Some(self.pinned.len()),
            _ => None,
        }
    }

    /// Whether the home view is a grid that scrolls.
    fn grid_scrolls(&self) -> bool {
        matches!(
            (self.view, self.look),
            (View::Category(_), _) | (View::Categories, Look::Grid)
        )
    }

    /// Scrolls the home view just enough for the selection to show.
    fn follow_home(&mut self) {
        let fit = self.home_fit.get().max(1);
        let row = if let Some(from) = self.list_from() {
            let Some(at) = self.selected.checked_sub(from) else {
                self.list_first = 0;
                return;
            };
            let mut apps = (0..self.list.len()).filter(|&n| matches!(self.list[n], Row::App(_)));
            let Some(row) = apps.nth(at) else { return };
            // Upwards, its letter shows too.
            if row <= self.list_first && row > 0 && matches!(self.list[row - 1], Row::Header(_)) {
                row - 1
            } else {
                row
            }
        } else if self.grid_scrolls() {
            self.selected / self.look.columns()
        } else {
            return;
        };
        self.list_first = self.list_first.clamp((row + 1).saturating_sub(fit), row);
    }

    /// Move by the visible column count in grids, lists and the gallery.
    pub fn move_grid(&mut self, dx: i32, dy: i32) {
        if self.items.is_empty() {
            return;
        }
        if self.uses_first_scroll() {
            self.move_selection(dx + dy * self.dimensions().0 as i32);
            return;
        }
        let last = self.items.len() as i32 - 1;
        let at = self.selected as i32;
        let next = match self.list_from().map(|from| from as i32) {
            // From the row of pinned apps down into the list, and back.
            Some(from) if at < from && dy > 0 => from,
            Some(from) if at < from => at + dx,
            Some(from) if at == from && dy < 0 => 0,
            Some(_) => at + dx + dy,
            None => at + dx + dy * self.look.columns() as i32,
        };
        self.selected = next.clamp(0, last) as usize;
        self.follow_home();
    }

    /// Rebuilds the rows for the current query.
    pub fn refresh(&mut self, apps: &[App], config: &Config) {
        let prefix = config.launcher.action_prefix.as_str();
        let query = self.query.clone();
        self.home = query.trim().is_empty();
        self.look = Look::of(config);
        self.list_home = self.home && config.launcher.design.is_list();
        self.list_columns = if config.launcher.design.is_list()
            && (self.home || !config.launcher.columns_pinned_only)
        {
            config.launcher.columns.clamp(1, 3) as usize
        } else {
            1
        };
        self.grid_rows = (self.home
            && config.launcher.design == LauncherDesign::Windows
            && self.look == Look::Classic
            && self.view == View::Categories)
            .then(|| home_grid_rows(config.launcher.show_categories));
        if self.home {
            self.gallery = None;
            self.build_home(apps, config);
            self.items = if config.launcher.design.is_list() {
                self.typebar_starred.clone()
            } else {
                self.home_items()
            };
            self.selected = self.selected.min(self.items.len().saturating_sub(1));
            self.first = 0;
            if self.grid_rows.is_some() || config.launcher.design.is_list() {
                self.select(self.selected);
            }
            return;
        }
        self.items = if let Some(rest) = query.strip_prefix(prefix) {
            let (name, argument) = split_command(rest);
            if argument.is_none() || name != "wallpaper" {
                self.gallery = None;
            }
            if let ("wallpaper", Some(filter)) = (name.as_str(), argument) {
                return self.show_gallery(filter, config);
            }
            match (name.as_str(), argument) {
                ("keyboard", Some(filter)) => self.languages(filter),
                ("rename", Some(name)) if self.renaming.is_some() => {
                    let old = self.renaming.as_ref().map_or("", |(_, shown)| shown);
                    vec![rename_row(old, name)]
                }
                _ => commands(rest, config),
            }
        } else {
            self.gallery = None;
            let mut items = Vec::new();
            if config.launcher.enable_calculator && calc::looks_like_math(&query) {
                items.push(calc_item(&query));
            }
            let web = Item {
                kind: Kind::Run(Action::WebSearch(query.trim().to_string())),
                title: text().search_web.replace("{}", query.trim()),
                subtitle: String::new(),
                glyph: icons::TRAVEL_EXPLORE,
                tag: "",
                group: 0,
            };
            items.extend(
                fuzzy::rank(&query, apps, |a| &a.search)
                    .into_iter()
                    .map(|(app, _)| app_item(app, show_app_category(config))),
            );
            items.push(web);
            items
        };
        self.selected = self.selected.min(self.items.len().saturating_sub(1));
        self.first = self.first.min(self.items.len().saturating_sub(1));
        self.follow_selection();
    }

    /// `>wallpaper `: the folder is listed as the gallery opens, starting on
    /// the wallpaper set now; what is typed then filters it.
    fn show_gallery(&mut self, filter: &str, config: &Config) {
        let opened = !self.gallery.as_ref().is_some_and(|g| g.is_of(config));
        let gallery = if opened {
            self.gallery.insert(Gallery::open(config))
        } else {
            self.gallery.get_or_insert_with(|| Gallery::open(config))
        };
        self.items = gallery.items(filter);
        if opened && let Some(index) = gallery.current_index(&self.items) {
            self.selected = index;
        }
        self.selected = self.selected.min(self.items.len().saturating_sub(1));
        self.follow_selection();
    }

    /// `>keyboard `: the languages installed in Windows.
    fn languages(&self, filter: &str) -> Vec<Item> {
        let query = fuzzy::fold(filter.trim());
        let mut items: Vec<Item> = self
            .layouts
            .iter()
            .filter(|(_, name)| fuzzy::score(&query, &fuzzy::fold(name)).is_some())
            .map(|(handle, name)| {
                let on = *handle == self.layout;
                command(
                    name,
                    if on { word("wall_current") } else { "" },
                    if on {
                        icons::CHECK
                    } else {
                        icons::TRAVEL_EXPLORE
                    },
                    Kind::Run(Action::SetKeyboard(*handle)),
                )
            })
            .collect();
        items.push(command(
            word("keyboard_settings"),
            "",
            icons::SETTINGS,
            Kind::Run(Action::OpenKeyboardSettings),
        ));
        items
    }

    /// What running row `index` does: an action for the app, or `None`
    /// when it only changed the query (the caller refreshes).
    pub fn run(&mut self, index: usize, config: &Config) -> Option<Action> {
        let item = self.items.get(index)?.clone();
        match item.kind {
            Kind::App(id) => Some(Action::Launch(id)),
            Kind::Calc(result) => Some(Action::CopyText(result)),
            Kind::Complete(text) => {
                self.query = format!("{}{text}", config.launcher.action_prefix);
                self.selected = 0;
                self.first = 0;
                None
            }
            Kind::Run(action) => Some(action),
        }
    }
}

fn show_app_category(config: &Config) -> bool {
    config.launcher.design == LauncherDesign::Spotlight && config.launcher.show_app_category
}

fn app_item(app: &App, show_category: bool) -> Item {
    let mut subtitle = String::new();
    if show_category {
        let category = categories::classify(&app.name, &app.id);
        if category != Category::Other {
            subtitle.push_str(category.label());
        }
    }
    Item {
        kind: Kind::App(app.id.clone()),
        title: app.name.clone(),
        subtitle,
        glyph: icons::APPS,
        tag: "",
        group: 0,
    }
}

fn calc_item(expression: &str) -> Item {
    let result = calc::eval(expression).map(calc::format).unwrap_or_default();
    Item {
        kind: Kind::Calc(result.clone()),
        title: format!("{} = {result}", expression.trim()),
        subtitle: text().copy_result.to_string(),
        glyph: icons::CALCULATE,
        tag: "",
        group: 0,
    }
}

/// `wallpaper sea` → `wallpaper` and `sea`; without a space there is no
/// argument yet. Commands are written in any case.
fn split_command(rest: &str) -> (String, Option<&str>) {
    let rest = rest.trim_start();
    match rest.split_once(' ') {
        Some((name, argument)) => (fuzzy::fold(name), Some(argument)),
        None => (fuzzy::fold(rest), None),
    }
}

/// The command with this id (`neon`), for shortcuts; none that ends the
/// session, which one key pressed by mistake must not do.
pub fn by_id(id: &str, config: &Config) -> Option<Item> {
    catalogue(config)
        .into_iter()
        .find(|item| item.tag == id && item.group != ENDING)
}

/// The groups commands show in, with a line between them. Those that end
/// the session take the error colour.
const WALLPAPERS: u8 = 1;
const LOOK: u8 = 2;
const DESKTOP: u8 = 3;
const TOOLS: u8 = 4;
const SESSION: u8 = 5;
const ENDING: u8 = 6;

/// Every command. Ids are in English and work in every language ("wall",
/// "shut"), beside the names.
fn catalogue(config: &Config) -> Vec<Item> {
    use crate::actions::Desk;
    let s = text();
    let folder = cached_wallpaper_folder(&config.paths.wallpaper_dir);
    // Says whether the wallpapers folder has been chosen.
    let wallpapers = match &folder {
        Folder::Chosen(path) => word("wall_folder_is").replace("{}", &path.to_string_lossy()),
        Folder::Missing(path) => word("wall_folder_missing").replace("{}", &path.to_string_lossy()),
        Folder::Pictures(_) | Folder::None => word("wall_folder_unset").into(),
    };
    let complete = |text: &str| Kind::Complete(text.into());
    let session = |action| Kind::Run(Action::Session(action));
    let mut all = Vec::new();
    let mut add = |group: u8, tag: &'static str, title: &str, about: &str, glyph, kind| {
        all.push(Item {
            tag,
            group,
            ..command(title, about, glyph, kind)
        });
    };
    add(
        WALLPAPERS,
        "wallpaper",
        s.action_wallpaper,
        &wallpapers,
        icons::WALLPAPER,
        complete("wallpaper "),
    );
    add(
        WALLPAPERS,
        "next",
        word("cmd_next_wallpaper"),
        word("cmd_next_wallpaper_desc"),
        icons::SKIP_NEXT,
        Kind::Run(Action::NextWallpaper),
    );
    add(
        WALLPAPERS,
        "live",
        word("cmd_live"),
        word("cmd_live_desc"),
        icons::MOVIE,
        Kind::Run(Action::PickLiveWallpaper),
    );
    add(
        WALLPAPERS,
        "music",
        word(if config.desktop.music_wallpaper {
            "music_wall_take_off"
        } else {
            "music_wall"
        }),
        word("music_wall_desc"),
        icons::MUSIC_NOTE,
        Kind::Run(Action::ToggleMusicWall),
    );
    if !config.desktop.live_wallpaper.is_empty() {
        add(
            WALLPAPERS,
            "still",
            word("live_wallpaper_off"),
            word("cmd_still_desc"),
            icons::CLOSE,
            Kind::Run(Action::StopLiveWallpaper),
        );
    }
    add(
        WALLPAPERS,
        "walls",
        word("wall_choose_folder"),
        word("cmd_walls_desc"),
        icons::FOLDER,
        Kind::Run(Action::ChooseWallpaperFolder),
    );
    add(
        LOOK,
        "dark",
        s.action_dark,
        s.action_dark_desc,
        icons::DARK_MODE,
        Kind::Run(Action::SetMode(true)),
    );
    add(
        LOOK,
        "light",
        s.action_light,
        s.action_light_desc,
        icons::LIGHT_MODE,
        Kind::Run(Action::SetMode(false)),
    );
    add(
        LOOK,
        "variant",
        s.action_variant,
        s.action_variant_desc,
        icons::PALETTE,
        complete("variant "),
    );
    add(
        LOOK,
        "neon",
        word("neon_frame"),
        word(if config.appearance.neon_frame {
            "neon_turn_off"
        } else {
            "neon_turn_on"
        }),
        icons::BRIGHTNESS_HIGH,
        Kind::Run(Action::ToggleNeon),
    );
    add(
        LOOK,
        "glass",
        word("liquid_glass"),
        word("liquid_glass_desc"),
        icons::WATER_DROP,
        Kind::Run(Action::ToggleLiquidGlass),
    );
    add(
        DESKTOP,
        "widgets",
        s.action_desktop,
        s.action_desktop_desc,
        icons::SCHEDULE,
        Kind::Run(Action::Desk(Desk::Edit(true))),
    );
    add(
        DESKTOP,
        "icons",
        word("cmd_icons"),
        word(if config.desktop.icons {
            "cmd_icons_hide"
        } else {
            "cmd_icons_show"
        }),
        icons::IMAGE,
        Kind::Run(Action::ToggleDesktopIcons),
    );
    add(
        DESKTOP,
        "folder",
        word("new_folder"),
        word("new_folder_desc"),
        icons::APPS,
        complete("folder "),
    );
    add(
        TOOLS,
        "calc",
        s.action_calc,
        s.action_calc_desc,
        icons::CALCULATE,
        complete("calc "),
    );
    add(
        TOOLS,
        "keyboard",
        word("keyboard_title"),
        word("cmd_keyboard_desc"),
        icons::TRAVEL_EXPLORE,
        complete("keyboard "),
    );
    add(
        TOOLS,
        "screenshot",
        word("cmd_screenshot"),
        word("cmd_screenshot_desc"),
        icons::SCREENSHOT_REGION,
        Kind::Run(Action::Screenshot),
    );
    add(
        TOOLS,
        "dashboard",
        word("cmd_dashboard"),
        word("cmd_dashboard_desc"),
        icons::GRAPHIC_EQ,
        Kind::Run(Action::OpenDashboardPage(
            crate::modules::dashboard::Page::Dashboard,
        )),
    );
    add(
        TOOLS,
        "weather",
        word("tab_weather"),
        word("cmd_dashboard_desc"),
        icons::LIGHT_MODE,
        Kind::Run(Action::OpenDashboardPage(
            crate::modules::dashboard::Page::Weather,
        )),
    );
    add(
        TOOLS,
        "workspaces",
        word("tab_workspaces"),
        word("cmd_dashboard_desc"),
        icons::WORK,
        Kind::Run(Action::OpenDashboardPage(
            crate::modules::dashboard::Page::Workspaces,
        )),
    );
    add(
        TOOLS,
        "media",
        word("tab_media"),
        word("cmd_dashboard_desc"),
        icons::MUSIC_NOTE,
        Kind::Run(Action::OpenDashboardPage(
            crate::modules::dashboard::Page::Media,
        )),
    );
    add(
        TOOLS,
        "notifications",
        word("notification_center"),
        word("cmd_dashboard_desc"),
        icons::NOTIFICATIONS,
        Kind::Run(Action::OpenDashboardPage(
            crate::modules::dashboard::Page::Notifications,
        )),
    );
    add(
        TOOLS,
        "monitor_left",
        word("action_monitor_left"),
        word("action_monitor_focus_desc"),
        icons::CHEVRON_LEFT,
        Kind::Run(Action::FocusMonitor(-1)),
    );
    add(
        TOOLS,
        "monitor_right",
        word("action_monitor_right"),
        word("action_monitor_focus_desc"),
        icons::CHEVRON_RIGHT,
        Kind::Run(Action::FocusMonitor(1)),
    );
    add(
        TOOLS,
        "tasks",
        s.task_manager,
        word("cmd_tasks_desc"),
        icons::MEMORY,
        Kind::Run(Action::TaskManager),
    );
    add(
        TOOLS,
        "settings",
        s.action_settings,
        s.action_settings_desc,
        icons::SETTINGS,
        Kind::Run(Action::OpenSettings),
    );
    add(
        SESSION,
        "lock",
        s.action_lock,
        s.action_lock_desc,
        icons::LOCK,
        session(session::Action::Lock),
    );
    add(
        SESSION,
        "sleep",
        s.action_sleep,
        s.action_sleep_desc,
        icons::BEDTIME,
        session(session::Action::Sleep),
    );
    add(
        ENDING,
        "logout",
        s.action_logout,
        s.action_logout_desc,
        icons::LOGOUT,
        session(session::Action::Logout),
    );
    add(
        ENDING,
        "reboot",
        s.action_reboot,
        s.action_reboot_desc,
        icons::RESTART_ALT,
        session(session::Action::Reboot),
    );
    add(
        ENDING,
        "shutdown",
        s.action_shutdown,
        s.action_shutdown_desc,
        icons::POWER_SETTINGS_NEW,
        session(session::Action::Shutdown),
    );
    add(
        ENDING,
        "windows",
        word("return_windows"),
        word("return_windows_desc"),
        icons::LOGOUT,
        Kind::Run(Action::ReturnToWindows),
    );
    #[cfg(feature = "game-safe")]
    add(
        TOOLS,
        "gamepause",
        word("action_game_pause"),
        word("action_game_pause_desc"),
        icons::PAUSE,
        Kind::Run(Action::ToggleGamePause),
    );
    add(
        ENDING,
        "quit",
        s.action_quit,
        s.action_quit_desc,
        icons::CLOSE,
        Kind::Run(Action::Quit),
    );
    all
}

/// The row that renames a desktop item to what is typed, or says why not.
fn rename_row(old: &str, typed: &str) -> Item {
    let typed = typed.trim();
    let from = word("rename_from").replace("{}", old);
    if desktop_items::valid_name(typed) {
        let run = Kind::Run(Action::RenameItem(typed.to_string()));
        return command(typed, &from, icons::EDIT, run);
    }
    let problem = word(if typed.is_empty() {
        "rename_type_name"
    } else {
        "rename_invalid"
    });
    let again = Kind::Complete(format!("rename {typed}"));
    command(problem, &from, icons::EDIT, again)
}

fn commands(rest: &str, config: &Config) -> Vec<Item> {
    let s = text();
    match split_command(rest) {
        (name, Some(argument)) if name == "calc" => {
            return if argument.trim().is_empty() {
                vec![command(
                    s.calculator,
                    s.action_calc_desc,
                    icons::CALCULATE,
                    Kind::Complete("calc ".into()),
                )]
            } else {
                vec![calc_item(argument)]
            };
        }
        // `>folder Games`: a new app folder in the bar.
        (name, Some(argument)) if name == "folder" => {
            let name = argument.trim();
            return vec![if name.is_empty() {
                command(
                    word("folder_type_name"),
                    word("new_folder_desc"),
                    icons::APPS,
                    Kind::Complete("folder ".into()),
                )
            } else {
                command(
                    name,
                    word("folder_create"),
                    icons::APPS,
                    Kind::Run(Action::CreateFolder(name.to_string())),
                )
            }];
        }
        (name, Some(argument)) if name == "variant" => {
            return norbanner_theme::Variant::ALL
                .iter()
                .filter(|v| {
                    fuzzy::score(&fuzzy::fold(argument.trim()), &fuzzy::fold(v.id())).is_some()
                })
                .map(|v| {
                    let on = config.theme.variant == v.id();
                    command(
                        v.id(),
                        if on { word("wall_current") } else { "" },
                        if on { icons::CHECK } else { icons::PALETTE },
                        Kind::Run(Action::SetVariant(v.id().to_string())),
                    )
                })
                .collect();
        }
        _ => {}
    }
    let query = fuzzy::fold(rest.trim());
    let mut ranked: Vec<(i32, Item)> = catalogue(config)
        .into_iter()
        .filter_map(|item| {
            let by_name = fuzzy::score(&query, &fuzzy::fold(&item.title));
            let by_id = fuzzy::score(&query, item.tag);
            by_name.max(by_id).map(|score| (score, item))
        })
        .collect();
    if !query.is_empty() {
        ranked.sort_by_key(|entry| std::cmp::Reverse(entry.0));
    }
    ranked.into_iter().map(|(_, item)| item).collect()
}

// ---- The start menu -------------------------------------------------------
//
// Frosted glass, one column, compact:
//
// ┌──────────────────────────────────────────────────────┐
// │ [ 🔍 Search apps and commands                      ] │
// │ Pinned                                               │
// │  ▣    ▣    ▣    ▣    ▣    ▣                          │
// │  ▣    ▣    ▣    ▣    ▣    ▣                          │
// │ All                          [ Categories | A–Z ]    │
// │ ┌──────┐ ┌──────┐ ┌──────┐ ┌──────┐                  │
// │ │ ▣ ▣  │ │ ▣ ▣  │ │ ▣ ▣  │ │ ▣ ▣  │  a category: its │
// │ │ ▣ +5 │ │ ▣ ▣  │ │ ▣    │ │ ▣ ▣  │  first apps and  │
// │ └Games─┘ └──────┘ └──────┘ └──────┘  how many more   │
// │ ┌──────┐ ┌──────┐ ┌──────┐ ┌──────┐                  │
// │ └──────┘ └──────┘ └──────┘ └──────┘                  │
// ├──────────────────────────────────────────────────────┤
// │ (●) Name                    ✂  📋  ☺ │ 📁  ⚙  ⏻      │
// └──────────────────────────────────────────────────────┘
//
// A category opens in place as a grid; "A–Z" lists every app; typing
// shows the matches instead.

/// Sizes shared by `size`, `backdrop` and `draw`.
struct Metrics {
    look: Look,
    d: f32,
    width: f32,
    height: f32,
    pad: f32,
    search: f32,
    title: f32,
    cell_h: f32,
    icon: f32,
    tile_h: f32,
    gap: f32,
    strip: f32,
    row: f32,
    item_scale: f32,
    header: f32,
}

const SPOTLIGHT_ROWS: usize = 10;

fn metrics(ui: &Ctx, launcher: &LauncherState, bounds: Option<Rect>) -> Metrics {
    let design = ui.config.launcher.design;
    let look = Look::of(ui.config);
    let rows = match design {
        LauncherDesign::Spotlight => SPOTLIGHT_ROWS as f32,
        LauncherDesign::Typebar => ui.config.launcher.max_shown.max(1) as f32,
        LauncherDesign::Windows => 0.,
    };
    // Both lists use the original Typebar footprint, including the space
    // previously reserved for the section header. Fit controls inside it
    // when the screen limits the requested drawer size.
    let (pad, search, title, gap, strip, header) = (22., 42., 34., 10., 60., 28.);
    let fixed = pad * 2. + search + strip;
    let preferred_height = if launcher.in_gallery() {
        let gaps = if design == LauncherDesign::Spotlight {
            gap * 2.
        } else {
            0.
        };
        fixed + gallery::height(1.) + gaps
    } else {
        fixed + 8. + title + header + 44. * rows
    };
    let mut d = ui.t.bar_inner / 44.;
    if design.is_list()
        && let Some(rect) = bounds
    {
        d = d.min(rect.w / 640.).min(rect.h / preferred_height);
    }
    let [pad, search, title, gap, strip, header] =
        [pad, search, title, gap, strip, header].map(|v| v * d);
    // The sidebar has the height for two whole lines of name.
    let cell_h = d * if !design.is_list() && look == Look::Sidebar {
        88.0
    } else {
        84.0
    };
    let tile_h = 118.0 * d;
    let width = if design.is_list() {
        640.0 * d
    } else {
        d * match look {
            Look::Classic => 640.0,
            Look::Sidebar => 784.0,
            Look::Grid => 760.0,
            Look::Compact => 400.0,
        }
    };
    let height = if design.is_list() || launcher.in_gallery() {
        preferred_height * d
    } else {
        pad + search
            + 8.0 * d
            + title
            + cell_h * GRID_ROWS as f32
            + 6.0 * d
            + title
            + tile_h * 2.0
            + gap
            + pad
            + strip
    };
    let mut item_scale = 1.;
    let row = if design.is_list() {
        let heading = if design == LauncherDesign::Spotlight {
            gap * 2.
        } else {
            8. * d + title
        };
        let available = bounds.map_or(height, |r| r.h) - pad * 2. - search - strip - heading;
        use norbanner_config::LauncherItemSize;
        let standard = (available / rows).max(1.);
        let space = if !launcher.home && design == LauncherDesign::Typebar {
            available + title
        } else {
            available
        };
        let target = match ui.config.launcher.item_size {
            LauncherItemSize::Small => standard * 0.8,
            LauncherItemSize::Standard => standard,
            LauncherItemSize::Large => standard * 1.25,
            LauncherItemSize::Custom => {
                standard * ui.config.launcher.custom_item_scale as f32 / 100.
            }
        };
        let height = if ui.config.launcher.item_size == LauncherItemSize::Custom {
            target.min(space)
        } else {
            space / (space / target).round().max(1.)
        }
        .max(1.);
        item_scale = height / standard;
        height
    } else {
        44. * d
    };
    Metrics {
        look,
        d,
        width,
        height,
        pad,
        search,
        title,
        cell_h,
        icon: 36.0 * d,
        tile_h,
        gap,
        strip,
        row,
        item_scale,
        header,
    }
}

/// The same size whatever is shown, so the drawer never jumps.
pub fn size(ui: &Ctx, launcher: &LauncherState) -> (f32, f32) {
    let m = metrics(ui, launcher, None);
    if !ui.config.launcher.design.is_list() && launcher.in_gallery() {
        let height = m.pad + gallery::height(m.d) + m.search + m.pad + m.strip;
        return (m.width.max(640.0 * m.d), height);
    }
    (m.width, m.height)
}

/// Over the glass (drawn by the surface shader), which keeps one tone
/// throughout: a hairline above the bottom strip.
pub fn backdrop(ui: &mut Ui, blob: Blob, content: Rect, launcher: &LauncherState) {
    if ui.config.launcher.design == LauncherDesign::Spotlight {
        return;
    }
    let pal = *ui.pal;
    let m = metrics(&ui.ctx(), launcher, Some(content));
    let strip_y = content.bottom() - m.strip;
    if strip_y > blob.rect.y {
        ui.p.rect(
            Rect::new(blob.rect.x, strip_y, blob.rect.w, 1.0),
            0.0,
            pal.outline_variant.fade(0.5),
        );
    }
}

fn button_colors(pal: &Palette, highlighted: bool) -> (Option<Color>, Color) {
    if highlighted {
        (Some(pal.secondary_container), pal.on_secondary_container)
    } else {
        (None, pal.on_surface)
    }
}

pub fn draw(ui: &mut Ui, rect: Rect, launcher: &LauncherState) {
    let ctx = ui.ctx();
    let m = metrics(&ctx, launcher, Some(rect));
    if ui.config.launcher.design == LauncherDesign::Spotlight {
        spotlight(ui, rect, m, launcher);
        return;
    }
    let inner = Rect::new(
        rect.x + m.pad,
        rect.y + m.pad,
        rect.w - m.pad * 2.0,
        rect.h - m.pad - m.strip,
    );
    let wallpaper_gallery = launcher.in_gallery();
    let inner = if !ui.config.launcher.design.is_list()
        && m.look == Look::Sidebar
        && !wallpaper_gallery
    {
        let (rail, rest) = inner.take_left(216.0 * m.d);
        let rail = Rect::new(rail.x, rail.y, rail.w, rail.h - 14.0 * m.d);
        sidebar(ui, rail, &m, launcher);
        let gap = 16.0 * m.d;
        Rect::new(rest.x + gap, rest.y, rest.w - gap, rest.h)
    } else {
        inner
    };
    let search = Rect::new(
        inner.x,
        inner.y,
        if ui.config.launcher.show_commands {
            inner.w - m.search - m.gap
        } else {
            inner.w
        },
        m.search,
    );
    search_field(ui, search, launcher);
    if ui.config.launcher.show_commands {
        let commands = Rect::new(search.right() + m.gap, search.y, m.search, m.search);
        let (background, ink) = button_colors(ui.pal, ui.config.launcher.highlight_commands);
        ui.icon_button(
            commands,
            icons::TERMINAL,
            m.search * 0.54,
            1.0,
            background,
            ink,
            Action::LauncherCommands,
        );
    }
    let body = if wallpaper_gallery {
        let top = search.bottom();
        Rect::new(inner.x, top, inner.w, inner.bottom() - m.pad - top)
    } else {
        Rect::new(
            inner.x,
            search.bottom() + 8.0 * m.d,
            inner.w,
            inner.bottom() - search.bottom() - 8.0 * m.d - m.pad,
        )
    };
    if wallpaper_gallery && let Some(gallery) = &launcher.gallery {
        gallery::draw(ui, body, m.d, launcher, gallery);
    } else if ui.config.launcher.design == LauncherDesign::Typebar {
        if launcher.home {
            typebar_home(ui, body, &m, launcher);
        } else {
            results(ui, body, &m, launcher);
        }
    } else if !launcher.home {
        results(ui, body, &m, launcher);
    } else {
        match launcher.view {
            _ if m.look == Look::Grid => grid_view(ui, body, &m, launcher),
            View::Categories if m.look == Look::Sidebar => sidebar_home(ui, body, &m, launcher),
            View::Categories if m.look == Look::Compact => compact_home(ui, body, &m, launcher),
            View::Categories => {
                if ui.config.launcher.show_categories {
                    let rows = home_grid_rows(true);
                    let pinned_h = m.title + m.cell_h * rows as f32;
                    pinned(
                        ui,
                        Rect::new(body.x, body.y, body.w, pinned_h),
                        &m,
                        launcher,
                        rows,
                        false,
                    );
                    let rest = Rect::new(
                        body.x,
                        body.y + pinned_h + 6.0 * m.d,
                        body.w,
                        body.h - pinned_h - 6.0 * m.d,
                    );
                    category_tiles(ui, rest, &m, launcher);
                } else {
                    pinned(ui, body, &m, launcher, home_grid_rows(false), true);
                }
            }
            View::Category(index) => category_view(ui, body, &m, launcher, index),
            View::List => list_view(ui, body, &m, launcher),
        }
    }
    strip(
        ui,
        Rect::new(
            rect.x + m.pad,
            rect.bottom() - m.strip,
            rect.w - m.pad * 2.0,
            m.strip,
        ),
        &m,
    );
    status(
        ui,
        Rect::new(inner.x, rect.bottom() - m.strip - m.pad, inner.w, m.pad),
        &m,
        launcher,
    );
}

fn spotlight(ui: &mut Ui, rect: Rect, m: Metrics, launcher: &LauncherState) {
    let inner = rect.inset(m.pad);
    let header = Rect::new(inner.x, inner.y, inner.w, m.strip);
    spotlight_header(ui, header, &m, launcher);
    let search = Rect::new(inner.x, inner.bottom() - m.search, inner.w, m.search);
    search_field(ui, search, launcher);
    let top = header.bottom() + m.gap;
    let body = Rect::new(inner.x, top, inner.w, (search.y - m.gap - top).max(0.));
    if let Some(gallery) = launcher.gallery.as_ref().filter(|_| launcher.in_gallery()) {
        gallery::draw(ui, body, m.d, launcher, gallery);
    } else {
        if launcher.home && launcher.items.is_empty() {
            ui.p.text(
                text().launcher_no_starred,
                body,
                TextStyle::new(ui.t.font.smaller).center(),
                ui.pal.on_surface_variant,
            );
        } else {
            results(ui, body, &m, launcher);
        }
    }
    status(
        ui,
        Rect::new(inner.x, search.y - m.pad, inner.w, m.pad),
        &m,
        launcher,
    );
}

fn spotlight_heading(launcher: &LauncherState, prefix: &str) -> (char, &'static str) {
    let s = text();
    if launcher.home {
        return (icons::STAR, s.launcher_starred);
    }
    if let Some(rest) = launcher.query.strip_prefix(prefix) {
        let (name, argument) = split_command(rest);
        return match (name.as_str(), argument) {
            ("wallpaper", Some(_)) => (icons::WALLPAPER, s.action_wallpaper),
            ("keyboard", Some(_)) => (icons::TRAVEL_EXPLORE, word("keyboard_title")),
            ("folder", Some(_)) => (icons::FOLDER, word("new_folder")),
            ("variant", Some(_)) => (icons::PALETTE, s.action_variant),
            ("calc", Some(_)) => (icons::CALCULATE, s.calculator),
            ("rename", Some(_)) if launcher.renaming.is_some() => {
                (icons::EDIT, word("folder_rename"))
            }
            _ => (icons::TERMINAL, word("launcher_commands")),
        };
    }
    if matches!(
        launcher.items.first().map(|item| &item.kind),
        Some(Kind::Calc(_))
    ) {
        return (icons::CALCULATE, s.calculator);
    }
    (icons::SEARCH, word("launcher_search"))
}

fn spotlight_header(ui: &mut Ui, rect: Rect, m: &Metrics, launcher: &LauncherState) {
    let pal = *ui.pal;
    let t = *ui.t;
    let d = m.d;
    let cy = rect.center().1;
    let side = (32. * d).min(rect.w / 13.);
    let gap = 2. * d;
    let settings = &ui.config.launcher;
    let count = usize::from(settings.show_commands)
        + usize::from(settings.show_profile && ui.config.session.enabled)
        + usize::from(ui.config.dashboard.enabled) * settings.dashboard_width as usize;
    let width = tools_width(ui.config, side, gap, d) + count as f32 * (side + gap) + 8. * d;
    let pill = Rect::new(
        rect.right() - width - 8. * d,
        cy - side / 2. - 4. * d,
        width,
        side + 8. * d,
    );
    ui.p.rect(rect, t.rounding.large, pal.surface_container_high);
    ui.p.rect(pill, pill.h / 2., pal.surface_container_highest);
    let mut x = pill.x + 4. * d;
    for (enabled, glyph, highlighted, action) in [
        (
            ui.config.session.enabled && settings.show_profile,
            icons::ACCOUNT_CIRCLE,
            settings.highlight_profile,
            Action::ToggleSession,
        ),
        (
            ui.config.dashboard.enabled,
            icons::APPS,
            settings.highlight_dashboard,
            Action::ToggleDashboard,
        ),
        (
            settings.show_commands,
            icons::TERMINAL,
            settings.highlight_commands,
            Action::LauncherCommands,
        ),
    ] {
        if !enabled {
            continue;
        }
        let span = if glyph == icons::APPS {
            settings.dashboard_width
        } else {
            1
        };
        let tile = Rect::new(x, cy - side / 2., span as f32 * (side + gap) - gap, side);
        let (bg, ink) = button_colors(&pal, highlighted);
        ui.icon_button(tile, glyph, side * 0.6, 1., bg, ink, action);
        if glyph == icons::ACCOUNT_CIRCLE
            && let Some(image) = &ui.state.avatar
        {
            ui.p.image(
                state::image_key("avatar"),
                image,
                tile.inset(4. * d),
                side / 2.,
            );
        }
        x = tile.right() + gap;
    }
    draw_tools(ui, x, cy, side, gap, m);
    let clock = ui.state.clock;
    let (glyph, heading) = spotlight_heading(launcher, &settings.action_prefix);
    let title = if !settings.show_greeting {
        heading
    } else if settings.greeting.trim().is_empty() {
        word(match clock.hour {
            5..=11 => "good_morning",
            12..=17 => "good_afternoon",
            _ => "good_evening",
        })
    } else {
        settings.greeting.trim()
    };
    let style = TextStyle::new((t.font.normal * 1.15).min(21. * d)).weight(650.);
    let mut box_x = rect.x + 10. * d;
    if pill.x - box_x - m.gap >= 100. * d {
        let badge = Rect::new(box_x, cy - 20. * d, 40. * d, 40. * d);
        ui.p.rect(badge, t.rounding.medium, pal.primary_container);
        ui.p.icon(
            glyph,
            badge.center().0,
            cy,
            24. * d,
            1.,
            pal.on_primary_container,
        );
        box_x = badge.right() + 10. * d;
    }
    let label = Rect::new(box_x, rect.y, (pill.x - box_x - m.gap).max(0.), rect.h);
    let title_box = if settings.show_greeting {
        let date = state::format_date(clock.year, clock.month, clock.day, "ddd, d MMMM");
        let line = (22. * d).min(t.font.normal * 1.3);
        ui.p.text(
            &date,
            Rect::new(label.x, cy, label.w, line),
            TextStyle::new(t.font.small.min(line * 0.8)),
            pal.on_surface_variant,
        );
        Rect::new(label.x, cy - line, label.w, line)
    } else {
        label
    };
    ui.p.text(title, title_box, style, pal.on_surface);
}

/// The last command's status, a pill over the bottom of the launcher: a
/// spinner while it works, then a tick (or a warning) that fades.
fn status(ui: &mut Ui, area: Rect, m: &Metrics, launcher: &LauncherState) {
    let Some((status, since)) = &launcher.status else {
        return;
    };
    let t = *ui.t;
    let pal = *ui.pal;
    let age = ui.now.saturating_duration_since(*since).as_secs_f32();
    let (label, glyph, colour) = match status {
        Status::Working(label) => (label, None, pal.primary),
        Status::Done(label) => (label, Some(icons::CHECK), pal.primary),
        Status::Failed(label) => (label, Some(icons::ERROR), pal.error),
    };
    let shown = STATUS_SHOWN.as_secs_f32();
    let fade = if glyph.is_some() {
        (1.0 - (age - shown) / 0.3).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let appear = (age / 0.18).clamp(0.0, 1.0);
    let alpha = fade * appear;
    if alpha <= 0.0 {
        return;
    }
    let style = TextStyle::new(t.font.small).weight(600.0);
    let (tw, _) = ui.p.measure(label, style);
    let h = 30.0 * m.d;
    let w = tw + h + 26.0 * m.d;
    let pill = Rect::new(
        area.x + (area.w - w) / 2.0,
        area.y + (area.h - h) / 2.0 + (1.0 - appear) * 6.0,
        w,
        h,
    );
    let before = ui.p.opacity;
    ui.p.opacity = before * alpha;
    ui.p.glow(pill, h / 2.0, pal.shadow.with_alpha(0.35), 10.0);
    ui.p.rect(pill, h / 2.0, pal.surface_container_high);
    ui.p.outline(pill, h / 2.0, 1.0, colour.with_alpha(0.45));
    let (icx, cy) = (pill.x + h * 0.62, pill.y + h / 2.0);
    match glyph {
        Some(glyph) => ui.p.icon(glyph, icx, cy, h * 0.55, 1.0, colour),
        None => {
            // A spinner: an arc going round.
            let turn = age * std::f32::consts::TAU * 1.2;
            ui.p.arc(icx, cy, h * 0.22, turn, 4.2, 2.2 * m.d, colour);
        }
    }
    ui.p.text(
        label,
        Rect::new(pill.x + h * 1.05, pill.y, tw + 8.0, h),
        style,
        pal.on_surface,
    );
    ui.p.opacity = before;
}

fn title(ui: &mut Ui, rect: Rect, text: &str) {
    let t = *ui.t;
    let pal = *ui.pal;
    ui.p.text(
        text,
        rect,
        TextStyle::new(t.font.smaller).weight(700.0),
        pal.on_surface,
    );
}

/// A title (with an icon, if any) after a "‹" button that goes back to
/// the categories.
fn back_title(ui: &mut Ui, rect: Rect, m: &Metrics, text: &str, glyph: Option<char>) {
    let t = *ui.t;
    let pal = *ui.pal;
    let side = rect.h;
    let back = Rect::new(rect.x - 6.0 * m.d, rect.y, side, side);
    ui.button(
        back,
        t.rounding.small,
        pal.on_surface,
        Action::LauncherView(View::Categories),
    );
    ui.p.icon(
        icons::CHEVRON_LEFT,
        back.center().0,
        back.center().1,
        side * 0.7,
        0.0,
        pal.on_surface,
    );
    let mut x = back.right();
    if let Some(glyph) = glyph {
        ui.p.icon(
            glyph,
            x + side * 0.4,
            rect.y + rect.h / 2.0,
            side * 0.62,
            1.0,
            pal.primary,
        );
        x += side * 0.9;
    }
    title(ui, Rect::new(x, rect.y, rect.right() - x, rect.h), text);
}

/// An app's icon (or the item's glyph) centred in `rect`.
fn item_icon(ui: &mut Ui, item: &Item, rect: Rect) {
    let pal = *ui.pal;
    if let Kind::App(id) = &item.kind
        && ui.app_icon(id, rect, &ui.config.launcher.icon_theme, 1.)
    {
        return;
    }
    let (cx, cy) = rect.center();
    ui.p.icon(item.glyph, cx, cy, rect.w * 0.8, 1.0, pal.primary);
}

/// What clicking an item does.
fn item_action(item: &Item, index: usize) -> Action {
    match &item.kind {
        Kind::App(id) => Action::LauncherApp(id.clone()),
        _ => Action::LauncherRun(index),
    }
}

/// An app as a large icon over its name (up to two lines).
fn app_cell(ui: &mut Ui, cell: Rect, m: &Metrics, item: &Item, action: Action, selected: bool) {
    let t = *ui.t;
    let pal = *ui.pal;
    let hovered = ui.hovered(cell);
    if selected {
        ui.p.rect(cell, t.rounding.small, pal.primary.with_alpha(0.16));
    } else if hovered {
        ui.p.rect(cell, t.rounding.small, pal.on_surface.with_alpha(0.07));
    }
    ui.click(cell, action);
    let icon = Rect::new(
        cell.x + (cell.w - m.icon) / 2.0,
        cell.y + 8.0 * m.d,
        m.icon,
        m.icon,
    );
    item_icon(ui, item, icon);
    ui.p.text(
        &item.title,
        Rect::new(
            cell.x + 2.0,
            icon.bottom() + 5.0 * m.d,
            cell.w - 4.0,
            t.font.small * 2.6,
        ),
        TextStyle::new(t.font.small).center().wrap(),
        pal.on_surface,
    );
}

/// The home grid. When categories are hidden, the A–Z shortcut sits in its
/// heading and the grid expands into the freed space.
fn pinned(
    ui: &mut Ui,
    area: Rect,
    m: &Metrics,
    launcher: &LauncherState,
    rows: usize,
    show_list_button: bool,
) {
    let s = text();
    let head = Rect::new(area.x, area.y, area.w, m.title);
    title(ui, head, s.pinned);
    if show_list_button {
        list_button(ui, head, m);
    }
    let top = head.bottom();
    let columns = m.look.columns();
    let grid = Rect::new(area.x, top, area.w, rows as f32 * m.cell_h);
    let grid = if m.look == Look::Classic {
        pin_scrollbar(ui, grid, launcher, m.d)
    } else {
        grid
    };
    let cell_w = grid.w / columns as f32;
    let skip = if m.look == Look::Classic {
        launcher.first
    } else {
        0
    };
    let take = if m.look == Look::Classic {
        columns * rows
    } else {
        launcher.pinned.len()
    };
    for (slot, item) in launcher.pinned.iter().skip(skip).take(take).enumerate() {
        let index = skip + slot;
        let cell = Rect::new(
            grid.x + (slot % columns) as f32 * cell_w,
            top + (slot / columns) as f32 * m.cell_h,
            cell_w,
            m.cell_h,
        )
        .inset(2.0 * m.d);
        let selected = index == launcher.selected;
        app_cell(ui, cell, m, item, item_action(item, index), selected);
    }
}

fn list_button(ui: &mut Ui, head: Rect, m: &Metrics) {
    let t = *ui.t;
    let pal = *ui.pal;
    let s = text();
    let style = TextStyle::new(t.font.small).weight(600.0);
    let (w, _) = ui.p.measure(s.view_list, style);
    let pill_w = w + t.icon.small + 22.0 * m.d;
    let pill = Rect::new(
        head.right() - pill_w,
        head.y + head.h * 0.14,
        pill_w,
        head.h * 0.72,
    );
    ui.p.rect(
        pill,
        t.rounding.small,
        pal.surface_container_highest.fade(0.6),
    );
    ui.button(
        pill,
        t.rounding.small,
        pal.on_surface,
        Action::LauncherView(View::List),
    );
    ui.p.icon(
        icons::SORT_BY_ALPHA,
        pill.x + 8.0 * m.d + t.icon.small / 2.0,
        pill.center().1,
        t.icon.small * 0.9,
        0.0,
        pal.primary,
    );
    ui.p.text(
        s.view_list,
        Rect::new(pill.x + 12.0 * m.d + t.icon.small, pill.y, w + 4.0, pill.h),
        style,
        pal.on_surface,
    );
}

/// "All" with the view switch on the right, and the category tiles.
fn category_tiles(ui: &mut Ui, area: Rect, m: &Metrics, launcher: &LauncherState) {
    let t = *ui.t;
    let pal = *ui.pal;
    let s = text();
    let head = Rect::new(area.x, area.y, area.w, m.title);
    title(ui, head, s.everything);
    list_button(ui, head, m);

    let top = head.bottom();
    let columns = 4;
    let tile_w = (area.w - m.gap * (columns as f32 - 1.0)) / columns as f32;
    for (index, (category, items)) in launcher.categories.iter().enumerate().take(8) {
        let tile = Rect::new(
            area.x + (index % columns) as f32 * (tile_w + m.gap),
            top + (index / columns) as f32 * (m.tile_h + m.gap),
            tile_w,
            m.tile_h,
        );
        let hovered = ui.hovered(tile);
        ui.p.rect(
            tile,
            t.rounding.medium,
            pal.surface_container_highest
                .fade(if hovered { 0.75 } else { 0.5 }),
        );
        ui.click(tile, Action::LauncherView(View::Category(index)));
        // Up to four app icons, two by two; the fourth spot counts the
        // rest when there are more.
        let label_h = t.font.small * 1.9;
        let grid = Rect::new(
            tile.x + tile.w * 0.18,
            tile.y + 10.0 * m.d,
            tile.w * 0.64,
            tile.h - label_h - 14.0 * m.d,
        );
        let side = (grid.w / 2.0).min(grid.h / 2.0);
        let icon = side * 0.62;
        let more = items.len() > 4;
        for (k, item) in items.iter().take(if more { 3 } else { 4 }).enumerate() {
            let cx = grid.x + grid.w / 4.0 + (k % 2) as f32 * grid.w / 2.0;
            let cy = grid.y + side / 2.0 + (k / 2) as f32 * side;
            item_icon(
                ui,
                item,
                Rect::new(cx - icon / 2.0, cy - icon / 2.0, icon, icon),
            );
        }
        if more {
            let cx = grid.x + grid.w * 0.75;
            let cy = grid.y + side * 1.5;
            // Wide enough for "+12".
            let w = icon * 1.3;
            let r = Rect::new(cx - w / 2.0, cy - icon / 2.0, w, icon);
            ui.p.rect(r, t.rounding.small, pal.primary.with_alpha(0.18));
            ui.p.text(
                &format!("+{}", items.len() - 3),
                r,
                TextStyle::new(t.font.small * 0.9).weight(700.0).center(),
                pal.primary,
            );
        }
        ui.p.text(
            category.label(),
            Rect::new(
                tile.x + 6.0,
                tile.bottom() - label_h - 4.0 * m.d,
                tile.w - 12.0,
                label_h,
            ),
            TextStyle::new(t.font.small).weight(600.0).center(),
            pal.on_surface,
        );
    }
}

/// One category's apps as a scrolling grid.
fn category_view(ui: &mut Ui, area: Rect, m: &Metrics, launcher: &LauncherState, index: usize) {
    let t = *ui.t;
    let pal = *ui.pal;
    let s = text();
    let Some((category, items)) = launcher.categories.get(index) else {
        return;
    };
    let head = Rect::new(area.x, area.y, area.w, m.title);
    if m.look == Look::Sidebar {
        title(ui, head, category.label());
    } else {
        back_title(ui, head, m, category.label(), Some(category.glyph()));
    }
    let count = s.apps_count.replace("{}", &items.len().to_string());
    let style = TextStyle::new(t.font.small);
    let w = ui.p.measure(&count, style).0 + 2.0;
    ui.p.text(
        &count,
        Rect::new(head.right() - w, head.y, w, head.h),
        style,
        pal.on_surface_variant,
    );
    let grid = Rect::new(area.x, head.bottom(), area.w, area.bottom() - head.bottom());
    app_grid(ui, grid, m, launcher, items, m.cell_h, app_cell);
}

/// Draws one app of a grid: its place, the sizes, the app, what a click
/// does and whether it is selected.
type CellDraw = fn(&mut Ui, Rect, &Metrics, &Item, Action, bool);

/// `items` as a grid that scrolls by rows, with a mark of how far.
fn app_grid(
    ui: &mut Ui,
    grid: Rect,
    m: &Metrics,
    launcher: &LauncherState,
    items: &[Item],
    cell_h: f32,
    draw: CellDraw,
) {
    ui.scroll(grid, Action::LauncherListScroll(0));
    let columns = m.look.columns();
    let cell_w = grid.w / columns as f32;
    let rows = ((grid.h / cell_h).floor() as usize).max(1);
    launcher.home_fit.set(rows);
    let first = launcher.list_first * columns;
    for (k, item) in items.iter().enumerate().skip(first).take(rows * columns) {
        let slot = k - first;
        let cell = Rect::new(
            grid.x + (slot % columns) as f32 * cell_w,
            grid.y + (slot / columns) as f32 * cell_h,
            cell_w,
            cell_h,
        )
        .inset(2.0 * m.d);
        draw(
            ui,
            cell,
            m,
            item,
            item_action(item, 0),
            k == launcher.selected,
        );
    }
    // In the margin, clear of the apps.
    let all = items.len().div_ceil(columns);
    let beside = Rect::new(grid.x, grid.y, grid.w + 12.0 * m.d, rows as f32 * cell_h);
    scroll_mark(ui, beside, launcher.list_first, rows, all);
}

/// The glyph of a category beside "All", which has the squares.
fn chip_glyph(category: Category) -> char {
    match category {
        Category::Other => icons::DEPLOYED_CODE,
        category => category.glyph(),
    }
}

/// The sidebar's rail: the pinned apps, the A–Z list and each category with
/// how many apps it has.
fn sidebar(ui: &mut Ui, rail: Rect, m: &Metrics, launcher: &LauncherState) {
    let t = *ui.t;
    let pal = *ui.pal;
    let s = text();
    ui.p.rect(
        rail,
        t.rounding.large,
        pal.surface_container_highest.fade(0.45),
    );
    let area = rail.inset(8.0 * m.d);
    let mut rows = vec![
        (View::Categories, icons::APPS, s.pinned, None),
        (View::List, icons::SORT_BY_ALPHA, s.view_list, None),
    ];
    for (index, (category, items)) in launcher.categories.iter().enumerate() {
        rows.push((
            View::Category(index),
            chip_glyph(*category),
            category.label(),
            Some(items.len()),
        ));
    }
    let gap = 13.0 * m.d;
    let row_h = ((area.h - gap) / rows.len() as f32).min(46.0 * m.d);
    let mut y = area.y;
    for (index, (view, glyph, label, count)) in rows.into_iter().enumerate() {
        if index == 2 {
            ui.p.rect(
                Rect::new(area.x + 8.0 * m.d, y + gap / 2.0, area.w - 16.0 * m.d, 1.0),
                0.0,
                pal.outline_variant.fade(0.6),
            );
            y += gap;
        }
        let r = Rect::new(area.x, y, area.w, row_h).inset_xy(0.0, 2.0 * m.d);
        y += row_h;
        // While something is typed, none of them is what shows.
        let chosen = launcher.home && launcher.view == view;
        if chosen {
            ui.p.rect(r, t.rounding.medium, pal.primary.with_alpha(0.18));
            let mark = Rect::new(r.x, r.y + r.h * 0.28, 3.0 * m.d, r.h * 0.44);
            ui.p.rect(mark, mark.w / 2.0, pal.primary);
        } else if ui.hovered(r) {
            ui.p.rect(r, t.rounding.medium, pal.on_surface.with_alpha(0.07));
        }
        ui.click(r, Action::LauncherView(view));
        let ink = if chosen { pal.primary } else { pal.on_surface };
        let size = 20.0 * m.d;
        let x = r.x + 20.0 * m.d;
        let fill = if chosen { 1.0 } else { 0.0 };
        ui.p.icon(glyph, x, r.center().1, size, fill, ink);
        let mut right = r.right() - 10.0 * m.d;
        if let Some(count) = count {
            let style = TextStyle::new(t.font.small);
            let count = count.to_string();
            let w = ui.p.measure(&count, style).0 + 2.0;
            right -= w;
            ui.p.text(
                &count,
                Rect::new(right, r.y, w, r.h),
                style,
                if chosen {
                    pal.primary
                } else {
                    pal.on_surface_variant
                },
            );
        }
        let x = x + size / 2.0 + 10.0 * m.d;
        ui.p.text(
            label,
            Rect::new(x, r.y, right - x - 4.0 * m.d, r.h),
            TextStyle::new(t.font.small).weight(if chosen { 700.0 } else { 500.0 }),
            ink,
        );
    }
}

/// The sidebar's first page: the pinned apps, then those used most.
fn sidebar_home(ui: &mut Ui, area: Rect, m: &Metrics, launcher: &LauncherState) {
    let columns = m.look.columns();
    let rows = launcher.pinned.len().div_ceil(columns);
    let pinned_h = m.title + m.cell_h * rows as f32;
    pinned(
        ui,
        Rect::new(area.x, area.y, area.w, pinned_h),
        m,
        launcher,
        rows,
        false,
    );
    if launcher.most.is_empty() {
        return;
    }
    let y = area.y + pinned_h + 6.0 * m.d;
    title(ui, Rect::new(area.x, y, area.w, m.title), text().most_used);
    let cell_w = area.w / columns as f32;
    for (k, item) in launcher.most.iter().take(columns).enumerate() {
        let x = area.x + k as f32 * cell_w;
        let cell = Rect::new(x, y + m.title, cell_w, m.cell_h).inset(2.0 * m.d);
        let index = launcher.pinned.len() + k;
        let selected = index == launcher.selected;
        app_cell(ui, cell, m, item, item_action(item, index), selected);
    }
}

/// The compact launcher: the pinned apps as a row of icons, then every app
/// in a single column.
fn compact_home(ui: &mut Ui, area: Rect, m: &Metrics, launcher: &LauncherState) {
    let t = *ui.t;
    let pal = *ui.pal;
    let columns = m.look.columns();
    let w = area.w / columns as f32;
    for (index, item) in launcher.pinned.iter().enumerate() {
        let cell = Rect::new(area.x + index as f32 * w, area.y, w, 56.0 * m.d);
        let spot = cell.centered(50.0 * m.d, 50.0 * m.d);
        if index == launcher.selected {
            ui.p.rect(spot, t.rounding.medium, pal.primary.with_alpha(0.16));
        } else if ui.hovered(cell) {
            ui.p.rect(spot, t.rounding.medium, pal.on_surface.with_alpha(0.07));
        }
        ui.click(cell, item_action(item, index));
        item_icon(ui, item, spot.centered(m.icon, m.icon));
    }
    let top = area.y + 64.0 * m.d;
    ui.p.rect(
        Rect::new(area.x, top, area.w, 1.0),
        0.0,
        pal.outline_variant.fade(0.6),
    );
    let top = top + 6.0 * m.d;
    let list = Rect::new(area.x, top, area.w, area.bottom() - top);
    app_list(ui, list, m, launcher, 1);
}

/// The categories as chips, the chosen one with its name, over every app
/// (or that category's) as a large icon on a tile of its own colour.
fn grid_view(ui: &mut Ui, area: Rect, m: &Metrics, launcher: &LauncherState) {
    let t = *ui.t;
    let pal = *ui.pal;
    let h = 36.0 * m.d;
    let style = TextStyle::new(t.font.small).weight(700.0);
    let chips = std::iter::once((View::Categories, icons::APPS, text().everything)).chain(
        launcher
            .categories
            .iter()
            .enumerate()
            .map(|(k, (c, _))| (View::Category(k), chip_glyph(*c), c.label())),
    );
    let mut x = area.x;
    let y = area.y + 4.0 * m.d;
    for (view, glyph, label) in chips {
        let chosen = launcher.view == view;
        let name_w = if chosen {
            ui.p.measure(label, style).0 + 14.0 * m.d
        } else {
            0.0
        };
        let chip = Rect::new(x, y, h * 1.25 + name_w, h);
        x = chip.right() + 7.0 * m.d;
        let (ground, ink) = if chosen {
            (pal.primary, pal.on_primary)
        } else if ui.hovered(chip) {
            (pal.on_surface.with_alpha(0.14), pal.on_surface)
        } else {
            (pal.surface_container_highest.fade(0.7), pal.on_surface)
        };
        ui.p.rect(chip, h / 2.0, ground);
        ui.click(chip, Action::LauncherView(view));
        let glyph_x = chip.x + h * 0.625;
        let fill = if chosen { 1.0 } else { 0.0 };
        ui.p.icon(glyph, glyph_x, chip.center().1, h * 0.56, fill, ink);
        if chosen {
            let at = Rect::new(glyph_x + h * 0.42, chip.y, name_w, h);
            ui.p.text(label, at, style, ink);
        }
    }
    let count = text()
        .apps_count
        .replace("{}", &launcher.items.len().to_string());
    let small = TextStyle::new(t.font.small);
    let w = ui.p.measure(&count, small).0 + 2.0;
    if x + w < area.right() {
        ui.p.text(
            &count,
            Rect::new(area.right() - w, y, w, h),
            small,
            pal.on_surface_variant,
        );
    }
    let top = y + h + 12.0 * m.d;
    let grid = Rect::new(area.x, top, area.w, area.bottom() - top);
    // Whole rows, spread over all the height there is.
    let rows = (grid.h / (108.0 * m.d)).floor().max(1.0);
    app_grid(
        ui,
        grid,
        m,
        launcher,
        &launcher.items,
        grid.h / rows,
        tile_cell,
    );
}

/// An app on a tile of its icon's colour, its name under it.
fn tile_cell(ui: &mut Ui, cell: Rect, m: &Metrics, item: &Item, action: Action, selected: bool) {
    let t = *ui.t;
    let pal = *ui.pal;
    let over = ui.hovered(cell);
    if selected {
        ui.p.rect(cell, t.rounding.medium, pal.primary.with_alpha(0.16));
    }
    ui.click(cell, action);
    let side = 58.0 * m.d;
    let tile = Rect::new(
        cell.x + (cell.w - side) / 2.0,
        cell.y + 6.0 * m.d,
        side,
        side,
    );
    if let Kind::App(id) = &item.kind {
        super::folder::colour_tile(ui, id, tile, 0.62, over);
    } else {
        item_icon(ui, item, tile.centered(m.icon, m.icon));
    }
    ui.p.text(
        &item.title,
        Rect::new(
            cell.x + 3.0,
            tile.bottom() + 5.0 * m.d,
            cell.w - 6.0,
            cell.bottom() - tile.bottom() - 5.0 * m.d,
        ),
        TextStyle::new(t.font.small).center().wrap(),
        pal.on_surface,
    );
}

/// Every app A–Z ("Most used" first), in two columns of rows.
fn list_view(ui: &mut Ui, area: Rect, m: &Metrics, launcher: &LauncherState) {
    let s = text();
    let head = Rect::new(area.x, area.y, area.w, m.title);
    if m.look == Look::Sidebar {
        title(ui, head, s.all_apps);
    } else {
        back_title(ui, head, m, s.all_apps, None);
    }
    let list = Rect::new(area.x, head.bottom(), area.w, area.bottom() - head.bottom());
    app_list(ui, list, m, launcher, 2);
}

/// The A–Z list's rows, from the first one shown, in `columns` columns.
fn app_list(ui: &mut Ui, list: Rect, m: &Metrics, launcher: &LauncherState, columns: usize) {
    let t = *ui.t;
    let pal = *ui.pal;
    ui.scroll(list, Action::LauncherListScroll(0));
    ui.p.clip(list);
    let col_w = (list.w - m.gap * (columns - 1) as f32) / columns as f32;
    let mut column = 0;
    let mut y = list.y;
    let above = &launcher.list[..launcher.list_first.min(launcher.list.len())];
    // The place of the next app among those the arrows go through.
    let mut index = launcher.list_from().unwrap_or(0)
        + above.iter().filter(|r| matches!(r, Row::App(_))).count();
    let mut shown = 0;
    for row in launcher.list.iter().skip(launcher.list_first) {
        let h = match row {
            Row::Header(_) => m.header,
            Row::App(_) => m.row,
        };
        if y + h > list.bottom() + 0.5 {
            if column + 1 == columns {
                break;
            }
            column += 1;
            y = list.y;
        }
        shown += 1;
        let x = list.x + column as f32 * (col_w + m.gap);
        match row {
            Row::Header(label) => ui.p.text(
                label,
                Rect::new(x + 4.0 * m.d, y, col_w, h),
                TextStyle::new(t.font.smaller).weight(700.0),
                pal.primary,
            ),
            Row::App(item) => {
                let r = Rect::new(x, y, col_w, h).inset_xy(0.0, 1.0);
                let selected = index == launcher.selected;
                app_row(ui, r, m, item, item_action(item, index), selected);
                index += 1;
            }
        }
        y += h;
    }
    ui.p.unclip();
    launcher.home_fit.set(shown);
}

fn typebar_home(ui: &mut Ui, area: Rect, m: &Metrics, launcher: &LauncherState) {
    let t = *ui.t;
    let pal = *ui.pal;
    let head = Rect::new(area.x, area.y, area.w, m.title);
    title(ui, head, text().launcher_starred);
    typebar_rows(
        ui,
        Rect::new(area.x, head.bottom(), area.w, area.bottom() - head.bottom()),
        m,
        launcher,
    );
    if launcher.items.is_empty() {
        ui.p.text(
            text().launcher_no_starred,
            Rect::new(area.x, head.bottom(), area.w, m.row),
            TextStyle::new(t.font.smaller).center(),
            pal.on_surface_variant,
        );
    }
}

fn typebar_rows(ui: &mut Ui, area: Rect, m: &Metrics, launcher: &LauncherState) {
    let fit = (((area.h + 0.01) / m.row).floor() as usize).max(1);
    launcher.fit.set(fit);
    let area = if launcher.home {
        pin_scrollbar(ui, area, launcher, m.d)
    } else {
        ui.scroll(area, Action::LauncherSelect(usize::MAX));
        area
    };
    ui.p.clip(area);
    let (columns, _) = launcher.dimensions();
    let gap = m.gap * 0.6;
    let width = (area.w + gap) / columns as f32 - gap;
    let first = launcher
        .first
        .min(launcher.items.len().div_ceil(columns).saturating_sub(fit) * columns);
    for (slot, item) in launcher
        .items
        .iter()
        .skip(first)
        .take(columns * fit)
        .enumerate()
    {
        let index = first + slot;
        let x = area.x + (slot % columns) as f32 * (width + gap);
        let y = area.y + (slot / columns) as f32 * m.row;
        typebar_row(
            ui,
            Rect::new(x, y, width, m.row).inset_xy(0., 1.),
            m,
            item,
            index,
            index == launcher.selected,
        );
    }
    ui.p.unclip();
}

fn typebar_row(ui: &mut Ui, row: Rect, m: &Metrics, item: &Item, index: usize, selected: bool) {
    let Kind::App(id) = &item.kind else {
        app_row(ui, row, m, item, Action::LauncherRun(index), selected);
        return;
    };
    let palette = *ui.pal;
    let button_side = (32.0 * m.d * m.item_scale).min(row.h).min(row.w * 0.21);
    let star_rect = Rect::new(
        row.right() - button_side,
        row.y + (row.h - button_side) / 2.0,
        button_side,
        button_side,
    );
    let app_area = Rect::new(row.x, row.y, row.w - button_side - 4.0 * m.d, row.h);
    app_row(ui, app_area, m, item, Action::LauncherRun(index), selected);
    let starred = ui
        .config
        .launcher
        .pins
        .iter()
        .any(|pin| pin.eq_ignore_ascii_case(id));
    ui.icon_button(
        star_rect,
        icons::STAR,
        ui.t.icon.small.min(button_side * 0.68),
        if starred { 1.0 } else { 0.0 },
        None,
        if starred {
            palette.primary
        } else {
            palette.on_surface_variant
        },
        Action::ToggleLauncherPin(id.clone()),
    );
}

fn search_field(ui: &mut Ui, search: Rect, launcher: &LauncherState) {
    let t = *ui.t;
    let pal = *ui.pal;
    let a = pal.primary;
    let s = text();
    ui.p.rect(
        search,
        search.h / 2.0,
        pal.surface_container_highest.fade(0.8),
    );
    let icon_x = search.x + t.padding.large + t.icon.small / 2.0;
    let (_, cy) = search.center();
    ui.p.icon(icons::SEARCH, icon_x, cy, t.icon.small, 0.0, a);
    let text_x = icon_x + t.icon.small / 2.0 + t.spacing.medium;
    let text_rect = Rect::new(
        text_x,
        search.y,
        search.right() - t.padding.large - text_x,
        search.h,
    );
    let style = TextStyle::new(t.font.smaller);
    let caret = |x: f32| Rect::new(x, search.y + search.h * 0.28, 1.5, search.h * 0.44);
    if launcher.query.is_empty() {
        ui.p.rect(caret(text_rect.x), 0.75, a);
        ui.p.text(
            s.launcher_placeholder,
            text_rect.offset(t.spacing.small, 0.0),
            style,
            pal.on_surface_variant,
        );
    } else {
        ui.p.text(&launcher.query, text_rect, style, pal.on_surface);
        let (w, _) = ui.p.measure(&launcher.query, style);
        ui.p.rect(
            caret((text_rect.x + w + 1.0).min(text_rect.right())),
            0.75,
            a,
        );
    }
}

/// An app (or result) row: icon and name, highlighted when `selected`.
fn app_row(ui: &mut Ui, r: Rect, m: &Metrics, item: &Item, action: Action, selected: bool) {
    let t = *ui.t;
    let pal = *ui.pal;
    let hovered = ui.hovered(r);
    if selected {
        ui.p.rect(r, t.rounding.small, pal.primary.with_alpha(0.16));
    } else if hovered {
        ui.p.rect(r, t.rounding.small, pal.on_surface.with_alpha(0.07));
    }
    ui.click(r, action);
    let list = ui.config.launcher.design.is_list();
    let side = if list {
        (34.0 * m.d * m.item_scale).min(r.h * 0.75).min(r.w * 0.3)
    } else {
        28.0 * m.d
    };
    let icon = Rect::new(r.x + 8.0 * m.d, r.y + (r.h - side) / 2.0, side, side);
    let mut right = r.right() - 6.0 * m.d;
    if item.tag.is_empty() {
        item_icon(ui, item, icon);
    } else {
        // A command: its glyph on a tinted tile (the error colour for
        // those that end the session), and what to type on the right.
        let ink = if item.group == ENDING {
            pal.error
        } else {
            pal.primary
        };
        ui.p.rect(
            icon,
            8.0 * m.d,
            ink.with_alpha(if selected { 0.24 } else { 0.14 }),
        );
        let (cx, cy) = icon.center();
        ui.p.icon(item.glyph, cx, cy, side * 0.62, 1.0, ink);
        let label = format!("{}{}", ui.config.launcher.action_prefix, item.tag);
        let style = TextStyle::new(t.font.small * 0.92).weight(600.0).mono();
        let (w, _) = ui.p.measure(&label, style);
        if w + side + 110. * m.d < r.w {
            let chip_h = (20.0 * m.d).min(r.h);
            let chip = Rect::new(
                right - w - 14.0 * m.d,
                r.y + (r.h - chip_h) / 2.0,
                w + 14.0 * m.d,
                chip_h,
            );
            ui.p.rect(
                chip,
                chip_h / 2.0,
                pal.on_surface
                    .with_alpha(if selected { 0.12 } else { 0.06 }),
            );
            ui.p.text(
                &label,
                chip,
                style.center(),
                if selected {
                    pal.on_surface
                } else {
                    pal.on_surface_variant
                },
            );
            right = chip.x - 8.0 * m.d;
        }
    }
    let tx = icon.right() + 12.0 * m.d;
    let tw = right - tx;
    let font = if list {
        (t.font.normal * m.item_scale).min(r.h * 0.39)
    } else {
        t.font.smaller
    };
    let style = TextStyle::new(font).weight(if selected { 600.0 } else { 500.0 });
    let subtitle = if ui.config.launcher.design == LauncherDesign::Typebar
        && matches!(item.kind, Kind::App(_))
        && item.subtitle.is_empty()
    {
        word("launcher_app")
    } else {
        item.subtitle.as_str()
    };
    if subtitle.is_empty() {
        ui.p.text(
            &item.title,
            Rect::new(tx, r.y, tw, r.h),
            style,
            pal.on_surface,
        );
    } else {
        // Keep the two lines together even when the launcher has tall rows.
        let half = if list {
            (r.h / 2.).min(font * 1.45)
        } else {
            r.h / 2.
        };
        let top = r.center().1 - half;
        ui.p.text(
            &item.title,
            Rect::new(tx, top + half * 0.15, tw, half),
            style,
            pal.on_surface,
        );
        ui.p.text(
            subtitle,
            Rect::new(tx, top + half * 0.95, tw, half * 0.8),
            TextStyle::new(if list {
                (t.font.small * m.item_scale).min(r.h * 0.29)
            } else {
                t.font.small
            }),
            pal.on_surface_variant,
        );
    }
}

/// Something typed: the matches, the selected one highlighted, in two
/// columns.
fn results(ui: &mut Ui, area: Rect, m: &Metrics, launcher: &LauncherState) {
    let t = *ui.t;
    let pal = *ui.pal;
    let s = text();
    if launcher.items.is_empty() {
        ui.p.text(
            s.no_results,
            Rect::new(area.x, area.y, area.w, m.row),
            TextStyle::new(t.font.smaller).center(),
            pal.on_surface_variant,
        );
        return;
    }
    if ui.config.launcher.design.is_list() {
        typebar_rows(ui, area, m, launcher);
        return;
    }
    ui.scroll(area, Action::LauncherSelect(usize::MAX));
    let fit = ((area.h / m.row).floor() as usize).max(1);
    launcher.fit.set(fit);
    scroll_mark(ui, area, launcher.first, fit, launcher.items.len());
    let area = Rect::new(area.x, area.y, area.w - 10.0 * m.d, area.h);
    for (row, index) in (launcher.first..launcher.items.len()).take(fit).enumerate() {
        let item = &launcher.items[index];
        let r = Rect::new(area.x, area.y + row as f32 * m.row, area.w, m.row).inset_xy(0.0, 1.0);
        // Commands in groups: a thin line where a new group starts.
        if row > 0
            && item.group != 0
            && launcher.items[index - 1].group != 0
            && launcher.items[index - 1].group != item.group
        {
            ui.p.rect(
                Rect::new(r.x + 44.0 * m.d, r.y - 1.0, r.w - 52.0 * m.d, 1.0),
                0.0,
                pal.outline_variant.fade(0.6),
            );
        }
        app_row(
            ui,
            r,
            m,
            item,
            Action::LauncherRun(index),
            index == launcher.selected,
        );
    }
}

/// Reserve a hit target beside the last tile or star only when pins overflow.
fn pin_scrollbar(ui: &mut Ui, area: Rect, launcher: &LauncherState, scale: f32) -> Rect {
    let (columns, rows) = launcher.dimensions();
    let total = launcher.items.len().div_ceil(columns);
    if total <= rows {
        return area;
    }
    let width = (14.0 * scale).max(10.0).min(area.w);
    let track = Rect::new(area.right() - width, area.y, width, area.h);
    ui.scroll(area, Action::LauncherSelect(usize::MAX));
    ui.slider(track, Slider::LauncherPins);
    scroll_mark(
        ui,
        track.centered(3.0, track.h),
        launcher.first / columns,
        rows,
        total,
    );
    Rect::new(area.x, area.y, area.w - width, area.h)
}

fn scroll_thumb(track: Rect, first: usize, shown: usize, total: usize) -> Rect {
    let h = (track.h * shown as f32 / total as f32)
        .max(18.0)
        .min(track.h);
    let at = (first as f32 / (total - shown) as f32).min(1.0);
    Rect::new(track.x, track.y + (track.h - h) * at, track.w, h)
}

/// Where the rows shown are among all of them: a thin mark on the right
/// edge of `area`. Nothing when they all fit.
pub fn scroll_mark(ui: &mut Ui, area: Rect, first: usize, shown: usize, total: usize) {
    if total <= shown || shown == 0 {
        return;
    }
    let pal = *ui.pal;
    let w = 3.0;
    let track = Rect::new(area.right() - w, area.y, w, area.h);
    ui.p.rect(track, w / 2.0, pal.on_surface.with_alpha(0.06));
    ui.p.rect(
        scroll_thumb(track, first, shown, total),
        w / 2.0,
        pal.primary.with_alpha(0.6),
    );
}

/// How lit the Settings button is now (0–1), breathing every 1.6 s.
fn settings_pulse(now: std::time::Instant) -> f32 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    let t = now.duration_since(*START.get_or_init(|| now)).as_secs_f32();
    0.5 - 0.5 * (t * std::f32::consts::TAU / 1.6).cos()
}

const TOOL_COUNT: usize = 7;

fn tools() -> [(char, Action); TOOL_COUNT] {
    [
        (icons::SCREENSHOT_REGION, Action::Screenshot),
        (icons::CONTENT_PASTE, Action::ClipboardHistory),
        (icons::MOOD, Action::EmojiPanel),
        (
            icons::FOLDER,
            Action::OpenPath(PathBuf::from("explorer.exe")),
        ),
        (icons::SETTINGS, Action::OpenSettings),
        // Back to Windows as it was (asks first).
        (icons::LOGOUT, Action::ReturnToWindows),
        (icons::POWER_SETTINGS_NEW, Action::ToggleSession),
    ]
}

fn tools_width(config: &Config, side: f32, gap: f32, d: f32) -> f32 {
    let hide_clipboard = cfg!(feature = "game-safe");
    let hide_emoji = !config.launcher.show_emoji || cfg!(feature = "game-safe");
    let count = TOOL_COUNT
        - usize::from(hide_clipboard)
        - usize::from(hide_emoji)
        - usize::from(!config.launcher.show_return_to_windows);
    count as f32 * (side + gap) - gap + 10. * d
}

/// The account on the left; tools, files, settings and power on the right.
fn strip(ui: &mut Ui, rect: Rect, m: &Metrics) {
    let t = *ui.t;
    let pal = *ui.pal;
    let side = 34.0 * m.d;
    let cy = rect.y + rect.h / 2.0;
    let avatar = Rect::new(rect.x, cy - side / 2.0, side, side);
    let gap = 4.0 * m.d;
    let total = tools_width(ui.config, side, gap, m.d);
    let available = (rect.w - total - gap * 3.0).max(0.0);
    let profile = ui.config.launcher.show_profile;
    let account_w = if profile && ui.config.dashboard.enabled {
        (available - gap * 2.0) / 2.0
    } else {
        available
    };
    let account = Rect::new(rect.x, avatar.y, account_w, side);
    if profile {
        let (background, profile_ink) = button_colors(&pal, ui.config.launcher.highlight_profile);
        if let Some(fill) = background {
            ui.p.rect(account, side / 2.0, fill);
        }
        if ui.config.session.enabled {
            ui.button(account, side / 2.0, profile_ink, Action::ToggleSession);
        }
        if let Some(image) = &ui.state.avatar {
            ui.p.image(state::image_key("avatar"), image, avatar, side / 2.0);
        } else {
            ui.p.rect(avatar, side / 2.0, pal.primary_container);
            ui.p.icon(
                icons::ACCOUNT_CIRCLE,
                avatar.center().0,
                cy,
                side * 0.8,
                1.0,
                pal.on_primary_container,
            );
        }
        let name_w = account.w - side - 16.0 * m.d;
        // The compact launcher has no room for the user name.
        if name_w > 40.0 * m.d {
            ui.p.text(
                &ui.state.user_name,
                Rect::new(avatar.right() + 10.0 * m.d, rect.y, name_w, rect.h),
                TextStyle::new(t.font.smaller).weight(600.0),
                profile_ink,
            );
        }
    }
    if ui.config.dashboard.enabled {
        let dashboard = if profile {
            account.offset(account.w + gap * 2.0, 0.0)
        } else {
            account
        };
        let (background, ink) = button_colors(&pal, ui.config.launcher.highlight_dashboard);
        if let Some(fill) = background {
            ui.p.rect(dashboard, side / 2.0, fill);
        }
        ui.button(dashboard, side / 2.0, ink, Action::ToggleDashboard);
        let style = TextStyle::new(t.font.smaller).weight(600.0).center();
        let label = word("tab_dashboard");
        let icon = side * 0.5;
        let width =
            (ui.p.measure(label, style).0 + gap).min((dashboard.w - icon - gap * 4.0).max(0.0));
        let group = dashboard.centered(icon + gap + width, side);
        ui.p.icon(icons::APPS, group.x + icon / 2.0, cy, icon, 1.0, ink);
        ui.p.text(
            label,
            Rect::new(group.right() - width, group.y, width, side),
            style,
            ink,
        );
    }
    draw_tools(ui, rect.right() - total, cy, side, gap, m);
}

fn draw_tools(ui: &mut Ui, mut x: f32, cy: f32, side: f32, gap: f32, m: &Metrics) {
    let pal = *ui.pal;
    for (k, (glyph, action)) in tools().into_iter().enumerate() {
        if (glyph == icons::CONTENT_PASTE && cfg!(feature = "game-safe"))
            || (glyph == icons::MOOD
                && (!ui.config.launcher.show_emoji || cfg!(feature = "game-safe")))
            || (glyph == icons::LOGOUT && !ui.config.launcher.show_return_to_windows)
        {
            continue;
        }
        // A thin divider between the tools and the system buttons.
        if k == 3 {
            ui.p.rect(
                Rect::new(x + 4.0 * m.d, cy - side * 0.3, 1.0, side * 0.6),
                0.0,
                pal.outline_variant,
            );
            x += 10.0 * m.d;
        }
        let r = Rect::new(x, cy - side / 2.0, side, side);
        let hovered = ui.button(r, side / 2., pal.on_surface, action);
        // Settings breathes until it has been opened once: the gear itself
        // fills, takes the accent, turns a little and glows (a halo of the
        // same glyph), with no box behind it.
        let beckon = glyph == icons::SETTINGS && !ui.config.launcher.settings_seen;
        let (icx, size) = (r.center().0, side * 0.56);
        if beckon {
            let pulse = settings_pulse(ui.now);
            let ink = pal.on_surface.mix(pal.primary, 0.35 + 0.65 * pulse);
            ui.p.rotated(pulse * 45.0, icx, cy, |p| {
                for (grow, alpha) in [(1.5, 0.12), (1.3, 0.2), (1.14, 0.3)] {
                    p.icon(
                        glyph,
                        icx,
                        cy,
                        size * (1.0 + (grow - 1.0) * pulse),
                        1.0,
                        pal.primary.with_alpha(alpha * pulse),
                    );
                }
                p.icon(glyph, icx, cy, size * (1.0 + 0.08 * pulse), pulse, ink);
            });
        } else {
            ui.p.icon(
                glyph,
                icx,
                cy,
                size,
                0.0,
                if hovered { pal.primary } else { pal.on_surface },
            );
        }
        x += side + gap;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(count: usize) -> LauncherState {
        let item = || command("row", "", icons::APPS, Kind::Complete(String::new()));
        LauncherState {
            items: (0..count).map(|_| item()).collect(),
            fit: Cell::new(5),
            ..Default::default()
        }
    }

    #[test]
    fn a_desktop_item_is_renamed_from_its_own_row_only() {
        let config = Config::default();
        let mut launcher = LauncherState {
            query: format!("{}rename Notas 2", config.launcher.action_prefix),
            ..Default::default()
        };
        let rename = Kind::Run(Action::RenameItem("Notas 2".into()));
        launcher.refresh(&[], &config);
        assert!(launcher.items.iter().all(|item| item.kind != rename));

        launcher.renaming = Some(("c:\\notas.txt".into(), "Notas".into()));
        launcher.refresh(&[], &config);
        assert_eq!(launcher.items.len(), 1);
        assert_eq!(launcher.items[0].kind, rename);

        launcher.query = format!("{}rename a/b", config.launcher.action_prefix);
        launcher.refresh(&[], &config);
        assert!(matches!(launcher.items[0].kind, Kind::Complete(_)));

        launcher.clear();
        assert_eq!(launcher.renaming, None);
    }

    #[test]
    fn apps_can_be_dragged_with_or_without_a_search() {
        let launcher = LauncherState {
            items: vec![
                command("a", "", 'a', Kind::App("one".into())),
                command("b", "", 'b', Kind::Run(Action::OpenSettings)),
            ],
            ..Default::default()
        };
        let app = |action: Action| launcher.app_of(&action);
        assert_eq!(
            app(Action::LauncherApp("two".into())).as_deref(),
            Some("two")
        );
        assert_eq!(app(Action::LauncherRun(0)).as_deref(), Some("one"));
        assert_eq!(app(Action::LauncherRun(1)), None);
        assert_eq!(app(Action::LauncherRun(9)), None);
    }

    #[test]
    fn the_selection_reaches_the_last_row_and_stays_in_view() {
        let mut launcher = rows(12);
        for _ in 0..20 {
            launcher.move_selection(1);
            let shown = launcher.first..launcher.first + 5;
            assert!(shown.contains(&launcher.selected));
        }
        assert_eq!((launcher.selected, launcher.first), (11, 7));
        launcher.page(-1);
        assert_eq!((launcher.selected, launcher.first), (6, 6));
        launcher.page(-9);
        assert_eq!((launcher.selected, launcher.first), (0, 0));
    }

    /// A home view of `count` apps in `look`, with a page of 3 rows.
    fn home(look: &str, count: usize) -> LauncherState {
        let apps: Vec<App> = (0..count)
            .map(|n| App {
                id: format!("app{n:02}"),
                name: format!("{} {n:02}", char::from(b'A' + (n / 3) as u8)),
                search: String::new(),
            })
            .collect();
        let mut config = Config::default();
        config.launcher.style = look.into();
        let mut launcher = LauncherState {
            // Never the record of this computer.
            usage_loaded: true,
            home_fit: Cell::new(3),
            ..Default::default()
        };
        launcher.refresh(&apps, &config);
        launcher
    }

    #[test]
    fn the_arrows_reach_every_app_of_each_look_and_it_stays_in_view() {
        for (look, all) in [
            ("classic", 12),
            ("sidebar", 15),
            ("grid", 60),
            ("compact", 66),
        ] {
            let mut launcher = home(look, 60);
            assert_eq!(launcher.items.len(), all, "{look}");
            for _ in 0..200 {
                launcher.move_grid(0, 1);
                let columns = launcher.look.columns();
                if launcher.grid_scrolls() {
                    let row = launcher.selected / columns;
                    let first = launcher.list_first;
                    assert!(
                        (first..first + 3).contains(&row),
                        "{look}: {row} of {first}"
                    );
                }
            }
            assert_eq!(launcher.selected, all - 1, "{look}");
            for _ in 0..200 {
                launcher.move_grid(0, -1);
            }
            for _ in 0..10 {
                launcher.move_grid(-1, 0);
            }
            assert_eq!((launcher.selected, launcher.list_first), (0, 0), "{look}");
        }
    }

    #[test]
    fn enter_opens_what_the_view_shows() {
        let mut launcher = home("sidebar", 60);
        launcher.selected = 4;
        launcher.show(View::Category(0));
        let shown = launcher.categories[0].1.clone();
        assert_eq!((launcher.selected, &launcher.items), (0, &shown));
        launcher.show(View::List);
        assert_eq!(launcher.items.len(), 60);
        // The wheel stops with the last row at the bottom.
        let mut launcher = home("grid", 60);
        launcher.scroll_list(99);
        assert_eq!(launcher.list_first, 60_usize.div_ceil(7) - 3);
    }

    #[test]
    fn the_wheel_never_leaves_the_selection_out_of_the_list() {
        let mut launcher = rows(3);
        launcher.scroll(1);
        assert!(launcher.selected < 3 && launcher.first == 0);
        let mut launcher = rows(0);
        launcher.scroll(1);
        assert_eq!(launcher.selected, 0);
    }

    #[test]
    fn the_gallery_scrolls_past_its_first_rows() -> std::io::Result<()> {
        let dir = std::env::temp_dir().join(format!("norbanner-gallery-{}", std::process::id()));
        std::fs::create_dir_all(&dir)?;
        for n in 0..23 {
            std::fs::write(dir.join(format!("wall-{n:02}.png")), b"x")?;
        }
        let mut config = Config::default();
        config.paths.wallpaper_dir = dir.to_string_lossy().into_owned();
        let mut launcher = LauncherState {
            query: ">Wallpaper ".into(),
            ..Default::default()
        };
        launcher.refresh(&[], &config);
        assert!(launcher.in_gallery());
        assert_eq!(launcher.items.len(), 23);
        // Wheel: a row of cards at a time, down to the last one.
        for _ in 0..10 {
            launcher.scroll(1);
        }
        assert_eq!(launcher.selected, 22);
        // Six rows of four; the last three show.
        assert_eq!(launcher.first, 12);
        // Typing filters what was listed.
        launcher.type_text("07");
        launcher.refresh(&[], &config);
        assert_eq!(launcher.items.len(), 1);
        std::fs::remove_dir_all(&dir)?;
        launcher.clear();
        launcher.refresh(&[], &config);
        assert!(launcher.home && launcher.gallery.is_none());
        Ok(())
    }

    #[test]
    fn grid_scrolls_to_all_pins_in_whole_rows() {
        let apps: Vec<App> = (0..40)
            .map(|i| App {
                id: format!("app-{i}"),
                name: format!("App {i}"),
                search: format!("app {i}"),
            })
            .collect();
        let mut config = Config::default();
        for categories in [true, false] {
            config.launcher.show_categories = categories;
            let capacity = home_grid_capacity(categories);
            config.launcher.pins = apps
                .iter()
                .take(capacity + GRID_COLUMNS)
                .map(|a| a.id.clone())
                .collect();
            let mut launcher = LauncherState {
                usage_loaded: true,
                taskbar: vec![apps[0].id.clone(), apps[39].id.clone()],
                ..Default::default()
            };
            launcher.refresh(&apps, &config);
            let last = capacity + GRID_COLUMNS;
            assert_eq!(launcher.items.len(), last + 1);
            assert!(matches!(&launcher.items[last].kind,Kind::App(id) if id == "app-39"));
            launcher.scroll(1);
            assert_eq!(launcher.first, GRID_COLUMNS);
            launcher.scroll(100);
            assert_eq!(launcher.first, 2 * GRID_COLUMNS);
            launcher.scroll(-100);
            assert_eq!(launcher.first, 0);
            assert!(launcher.selected < capacity);
            launcher.select(0);
            launcher.page(1);
            assert_eq!(
                (launcher.selected, launcher.first),
                (capacity, GRID_COLUMNS)
            );
            launcher.move_grid(0, 1);
            assert_eq!(
                (launcher.selected, launcher.first),
                (last, 2 * GRID_COLUMNS)
            );
            launcher.scroll_pins(0.0);
            assert!(launcher.selected < capacity);
            launcher.scroll_pins(1.0);
            assert_eq!(launcher.first, 2 * GRID_COLUMNS);
            launcher.taskbar.clear();
            config.launcher.pins.truncate(capacity);
            launcher.refresh(&apps, &config);
            assert_eq!(launcher.first, 0);
            assert!(
                launcher
                    .pin_drag_range(Rect::new(0., 0., 12., 200.), 50.)
                    .is_none()
            );
        }
    }

    #[test]
    fn typebar_thumb_keeps_its_grab_point_and_reaches_both_ends() {
        let mut launcher = rows(15);
        launcher.home = true;
        let track = Rect::new(100., 20., 12., 300.);
        launcher.scroll_pins(0.5);
        assert_eq!(launcher.first, 5);
        let thumb = scroll_thumb(track, 5, 5, 15);
        let y = thumb.y + 8.0;
        let Some(range) = launcher.pin_drag_range(track, y) else {
            panic!("expected scrollable pins")
        };
        assert_eq!((y - range.y) / range.h, 0.5);
        assert_eq!(range.y, track.y + 8.0);
        assert_eq!(range.bottom(), track.bottom() - thumb.h + 8.0);
        launcher.scroll_pins(1.0);
        assert_eq!(launcher.first, 10);
        launcher.scroll_pins(0.0);
        assert_eq!(launcher.first, 0);
        launcher.fit.set(15);
        assert!(launcher.pin_drag_range(track, y).is_none());
    }

    #[test]
    fn hiding_categories_expands_the_home_grid() {
        let apps: Vec<App> = (0..36)
            .map(|index| App {
                id: format!("example-{index}"),
                name: format!("Example app {index}"),
                search: format!("example app {index}"),
            })
            .collect();
        let mut launcher = LauncherState {
            usage_loaded: true,
            ..Default::default()
        };
        let mut config = Config::default();
        config.launcher.show_categories = false;

        launcher.refresh(&apps, &config);

        assert_eq!(home_grid_rows(false), 5);
        assert_eq!(launcher.pinned.len(), 30);
        assert_eq!(launcher.items.len(), 30);
    }

    #[test]
    fn explicit_start_pins_keep_order_and_precede_taskbar_pins() {
        let apps: Vec<App> = (0..5)
            .map(|index| App {
                id: format!("example-{index}"),
                name: format!("Example app {index}"),
                search: format!("example app {index}"),
            })
            .collect();
        let mut launcher = LauncherState {
            usage_loaded: true,
            taskbar: vec!["example-1".into(), "example-2".into()],
            ..Default::default()
        };
        let mut config = Config::default();
        config.launcher.pins = vec!["example-3".into(), "example-1".into()];

        launcher.refresh(&apps, &config);

        assert_eq!(
            launcher
                .pinned
                .iter()
                .take(3)
                .map(|item| match &item.kind {
                    Kind::App(id) => id.as_str(),
                    _ => "",
                })
                .collect::<Vec<_>>(),
            ["example-3", "example-1", "example-2"]
        );
    }

    #[test]
    fn list_columns_follow_search_scope_and_scroll_in_complete_rows() {
        let apps: Vec<_> = (0..35)
            .map(|i| App {
                id: format!("app-{i}"),
                name: format!("App {i}"),
                search: format!("app {i}"),
            })
            .collect();
        let mut config = Config::default();
        config.launcher.pins = apps.iter().map(|app| app.id.clone()).collect();
        config.launcher.columns = 3;
        for design in [LauncherDesign::Typebar, LauncherDesign::Spotlight] {
            config.launcher.design = design;
            config.launcher.columns_pinned_only = true;
            let mut launcher = LauncherState {
                usage_loaded: true,
                ..Default::default()
            };
            launcher.fit.set(5);
            launcher.refresh(&apps, &config);
            assert_eq!(launcher.dimensions(), (3, 5));
            launcher.page(1);
            assert_eq!((launcher.selected, launcher.first), (15, 3));
            launcher.scroll_pins(1.);
            assert_eq!(launcher.first, 21);
            launcher.type_text("app");
            launcher.refresh(&apps, &config);
            assert_eq!(launcher.dimensions(), (1, 5));
            config.launcher.columns_pinned_only = false;
            launcher.refresh(&apps, &config);
            assert_eq!(launcher.dimensions(), (3, 5));
            launcher.scroll(1);
            assert_eq!(launcher.first, 3);
        }
    }

    #[test]
    fn list_presets_fill_the_available_height_on_home_and_search() {
        use norbanner_config::LauncherItemSize::{Large, Small, Standard};
        let state = state::SystemState::default();
        let mut config = Config::default();
        for design in [LauncherDesign::Typebar, LauncherDesign::Spotlight] {
            config.launcher.design = design;
            for home in [true, false] {
                for scale in [0.72, 1.] {
                    let t = crate::tokens::Tokens::with_density(&config, scale);
                    let launcher = LauncherState {
                        home,
                        ..Default::default()
                    };
                    let mut previous = 0.;
                    for preset in [Small, Standard, Large] {
                        config.launcher.item_size = preset;
                        let ctx = Ctx {
                            t: &t,
                            config: &config,
                            state: &state,
                        };
                        let (w, h) = size(&ctx, &launcher);
                        let m = metrics(&ctx, &launcher, Some(Rect::new(0., 0., w, h)));
                        let heading = if design == LauncherDesign::Spotlight {
                            2. * m.gap
                        } else {
                            8. * m.d + if home { m.title } else { 0. }
                        };
                        let rows = (h - 2. * m.pad - m.strip - m.search - heading) / m.row;
                        assert!((rows - rows.round()).abs() < 0.001);
                        assert!(m.row > previous);
                        previous = m.row;
                    }
                }
            }
        }
    }

    #[test]
    fn list_launchers_keep_typebar_dimensions_and_fit_the_requested_pins() {
        let mut config = Config::default();
        let state = state::SystemState::default();
        for thickness in [32., 75., 96.] {
            config.bar.thickness = thickness;
            let t = crate::tokens::Tokens::new(&config);
            for (design, rows) in [
                (LauncherDesign::Typebar, 7.),
                (LauncherDesign::Spotlight, 10.),
            ] {
                config.launcher.design = design;
                let ctx = Ctx {
                    t: &t,
                    config: &config,
                    state: &state,
                };
                let launcher = LauncherState {
                    home: true,
                    ..Default::default()
                };
                let (w, h) = size(&ctx, &launcher);
                assert_eq!(w, 640. * (t.bar_inner / 44.));
                assert_eq!(h, (216. + 44. * rows) * (t.bar_inner / 44.));
                for height in [h, h.min(740.)] {
                    let m = metrics(&ctx, &launcher, Some(Rect::new(0., 0., w, height)));
                    let heading = if design == LauncherDesign::Spotlight {
                        2. * m.gap
                    } else {
                        m.title + 8. * m.d
                    };
                    let body = height - 2. * m.pad - m.strip - m.search - heading;
                    assert!((body - rows * m.row).abs() < 0.01);
                }
            }
        }
    }

    #[test]
    fn spotlight_only_labels_recognized_apps_when_enabled() {
        let mut config = Config::default();
        config.launcher.design = LauncherDesign::Spotlight;
        let apps = ["Steam", "Zzzqqq"].map(|name| App {
            id: name.into(),
            name: name.into(),
            search: name.to_ascii_lowercase(),
        });
        config.launcher.pins = apps.iter().map(|a| a.id.clone()).collect();
        let mut launcher = LauncherState {
            usage_loaded: true,
            ..Default::default()
        };
        launcher.refresh(&apps, &config);
        assert_eq!(launcher.items[0].subtitle, text().cat_games);
        assert!(launcher.items[1].subtitle.is_empty());
        launcher.query = "steam".into();
        launcher.refresh(&apps, &config);
        assert_eq!(launcher.items[0].subtitle, text().cat_games);
        config.launcher.show_app_category = false;
        launcher.refresh(&apps, &config);
        assert!(launcher.items[0].subtitle.is_empty());
        launcher.query.clear();
        launcher.refresh(&apps, &config);
        assert!(launcher.items.iter().all(|i| i.subtitle.is_empty()));
    }

    #[test]
    fn spotlight_heading_follows_the_view_and_configured_command_prefix() {
        let mut config = Config::default();
        config.launcher.design = LauncherDesign::Spotlight;
        config.launcher.action_prefix = "!".into();
        let mut launcher = LauncherState {
            usage_loaded: true,
            ..Default::default()
        };
        for (query, icon, heading) in [
            ("", icons::STAR, text().launcher_starred),
            ("steam", icons::SEARCH, word("launcher_search")),
            ("!", icons::TERMINAL, word("launcher_commands")),
            ("!calc 2+3", icons::CALCULATE, text().calculator),
            ("!FOLDER Games", icons::FOLDER, word("new_folder")),
            ("!keyboard ", icons::TRAVEL_EXPLORE, word("keyboard_title")),
            ("!variant ", icons::PALETTE, text().action_variant),
            ("2+3", icons::CALCULATE, text().calculator),
            ("  ", icons::STAR, text().launcher_starred),
        ] {
            launcher.query = query.into();
            launcher.refresh(&[], &config);
            assert_eq!(
                spotlight_heading(&launcher, "!"),
                (icon, heading),
                "{query}"
            );
        }
    }

    #[test]
    fn lists_show_only_starred_apps_at_home_and_search_results_when_typing() {
        fn app_ids(items: &[Item]) -> Vec<&str> {
            items
                .iter()
                .filter_map(|item| match &item.kind {
                    Kind::App(id) => Some(id.as_str()),
                    _ => None,
                })
                .collect()
        }

        let apps: Vec<App> = [
            ("app-charlie", "Charlie", "charlie"),
            ("app-alpha", "Alpha", "alpha"),
            ("app-delta", "Delta", "delta"),
            ("app-bravo", "Bravo", "bravo"),
        ]
        .into_iter()
        .map(|(id, name, search)| App {
            id: id.into(),
            name: name.into(),
            search: format!("example {search}"),
        })
        .collect();
        let mut launcher = LauncherState {
            usage_loaded: true,
            ..Default::default()
        };
        let mut config = Config::default();
        for design in [LauncherDesign::Typebar, LauncherDesign::Spotlight] {
            config.launcher.design = design;
            config.launcher.pins = vec!["app-delta".into(), "app-alpha".into()];

            launcher.refresh(&apps, &config);

            assert_eq!(app_ids(&launcher.items), ["app-delta", "app-alpha"]);

            launcher.query = "brav".into();
            launcher.refresh(&apps, &config);

            assert_eq!(app_ids(&launcher.items), ["app-bravo"]);

            launcher.query.clear();
            launcher.refresh(&apps, &config);
            assert_eq!(app_ids(&launcher.items), ["app-delta", "app-alpha"]);
        }
    }

    #[test]
    fn commands_are_unique_and_found_by_id_in_any_case() {
        let config = Config::default();
        let all = catalogue(&config);
        let mut ids: Vec<_> = all.iter().map(|item| item.tag).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), all.len());
        for item in &all {
            let found = commands(&item.tag.to_uppercase(), &config);
            assert_eq!(found.first().map(|i| i.tag), Some(item.tag));
            // No word was left without its text.
            assert!(!item.title.contains('_'), "{}", item.title);
            assert!(!item.subtitle.contains('_'), "{}", item.subtitle);
        }
        // A shortcut may not end the session.
        assert!(by_id("neon", &config).is_some());
        assert!(by_id("shutdown", &config).is_none());
    }
}
