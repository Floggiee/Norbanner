//! The panel to choose the frames: made like Norbanner's own, with every
//! frame moving around the user's picture. What is chosen shows in the bar
//! at once.

use std::{collections::HashMap, sync::Arc};

use anyhow::Result;

use crate::{
    film::Film,
    frames::{FRAMES, GROUPS, Group, of},
    gpu::{Canvas, Gpu},
    living::{Life, Pointer},
    painter::{LIVING_ROOM, ROOM, Ring, STEAM_ROOM, What},
    paper::{Paper, Rect, Style},
    pictures::Picture,
    settings::{PACES, Settings},
    steam::{Item as Steams, Lot},
    theme::{Theme, faded},
    words::{self, Lang, word},
};

/// In logical pixels.
const WIDTH: f32 = 424.0;
const PAD: f32 = 16.0;
const INNER: f32 = WIDTH - 2.0 * PAD;
/// Room for its shadow.
pub const SHADOW: f32 = 18.0;
/// The square of the large one, and of those to choose.
const LARGE: f32 = 150.0;
const SMALL: f32 = 66.0;
const COLUMNS: usize = 5;
/// Of Steam's, in each page; and how many pages can be gone to at once.
const EACH: usize = 10;
const NUMBERS: usize = 5;
/// The height of each row of groups.
const TAB: f32 = 33.0;
const CELL: (f32, f32) = ((INNER - 4.0 * 6.0) / 5.0, 88.0);

const CLOSE: char = '\u{e5cd}';
const FRAME: char = '\u{e9c1}';
const PERSON: char = '\u{f20b}';
const NONE: char = '\u{f08c}';
const SHOP: char = '\u{ea12}';
const BEFORE: char = '\u{e5cb}';
const AFTER: char = '\u{e5cc}';

fn glyph(group: Group) -> char {
    match group {
        Group::Living => '\u{e91d}',
        Group::Terror => '\u{f89a}',
        Group::Jewel => '\u{ead5}',
        Group::Light => '\u{e3e4}',
        Group::Matter => '\u{e798}',
        Group::Cinema => '\u{e404}',
        Group::Games => '\u{ea28}',
        Group::Anime => '\u{e65f}',
    }
}

/// What a press asks the program for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Choice {
    /// The settings changed.
    Changed,
    Close,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Press {
    Close,
    None,
    Group(Group),
    Frame(usize),
    Steam,
    /// One of Steam's, and a page of them.
    Item(usize),
    Page(usize),
    Turn(bool),
    Pace(&'static str),
}

struct Item {
    rect: Rect,
    press: Press,
}

/// Why nothing shows in the bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    Closed,
    Older,
}

impl Trouble {
    fn word(self) -> &'static str {
        match self {
            Self::Closed => "closed",
            Self::Older => "older",
        }
    }
}

/// Steam's frames, as far as they have been asked for.
#[derive(Default)]
pub struct Shop {
    items: Vec<Steams>,
    next: Option<String>,
    total: usize,
    page: usize,
    /// Waiting for Steam.
    asked: bool,
    /// Steam did not answer.
    failed: bool,
    /// The small pictures, by their names; None while they are on their way.
    stills: HashMap<String, Option<Arc<Film>>>,
}

/// What the panel needs from Steam.
#[derive(Debug, PartialEq)]
pub enum Need {
    Lot(Option<String>),
    /// Small pictures, for this page.
    Stills(usize, Vec<Steams>),
}

impl Shop {
    fn pages(&self) -> usize {
        let all = if self.next.is_some() || self.asked {
            self.total.max(self.items.len())
        } else {
            self.items.len()
        };
        all.div_ceil(EACH).max(1)
    }

    /// Those of the page that are here.
    fn shown(&self) -> &[Steams] {
        let from = (self.page * EACH).min(self.items.len());
        &self.items[from..(from + EACH).min(self.items.len())]
    }

    /// The numbers to choose from: the page is in the middle, if it can.
    fn numbers(&self) -> std::ops::Range<usize> {
        let pages = self.pages();
        let most = NUMBERS.min(pages);
        let from = self.page.saturating_sub(NUMBERS / 2).min(pages - most);
        from..from + most
    }

    fn need(&mut self) -> Vec<Need> {
        let mut all = Vec::new();
        let first = self.items.is_empty() && self.total == 0;
        let short = self.items.len() < (self.page + 1) * EACH;
        if short && !self.asked && !self.failed && (first || self.next.is_some()) {
            self.asked = true;
            all.push(Need::Lot(self.next.clone()));
        }
        let new: Vec<Steams> = (self.shown().iter())
            .filter(|item| !self.stills.contains_key(&item.still))
            .cloned()
            .collect();
        if !new.is_empty() {
            self.stills
                .extend(new.iter().map(|item| (item.still.clone(), None)));
            all.push(Need::Stills(self.page, new));
        }
        all
    }

    fn lot(&mut self, lot: Option<Lot>) {
        self.asked = false;
        let Some(lot) = lot else {
            self.failed = true;
            return;
        };
        for item in lot.items {
            // One that came twice, as the list moved meanwhile.
            if !self.items.contains(&item) {
                self.items.push(item);
            }
        }
        (self.next, self.total) = (lot.next, lot.total);
        self.page = self.page.min(self.pages() - 1);
    }
}

pub struct Panel {
    pub settings: Settings,
    group: Group,
    /// Steam's are the ones that show, instead of the group.
    steam: bool,
    pub shop: Shop,
    /// The chosen one of Steam's, once it is here.
    pub film: Option<Arc<Film>>,
    pub trouble: Option<Trouble>,
    /// The user's; None when there is none.
    pub picture: Option<Picture>,
    pub theme: Theme,
    pub lang: Lang,
    pub scale: f32,
    items: Vec<Item>,
    hover: Option<usize>,
    held: Option<usize>,
    /// Where the pointer is, in its own measures, and whether it just
    /// touched something.
    at: Option<(f32, f32)>,
    touch: bool,
    /// The living ones that show: the large one or not, and which.
    lives: Vec<(bool, usize, Life)>,
    /// It has to be painted again.
    pub stale: bool,
}

/// Where everything is.
struct Page {
    title: Rect,
    close: Rect,
    large: Rect,
    name: Rect,
    kind: Rect,
    none: Rect,
    groups: Rect,
    grid: Rect,
    pace: Rect,
    paces: Rect,
    hint: Rect,
    height: f32,
}

impl Page {
    fn new(hint: bool) -> Self {
        let x = PAD;
        let mut y = PAD - 2.0;
        let title = Rect::new(x, y, INNER - 36.0, 30.0);
        let close = Rect::new(x + INNER - 30.0, y, 30.0, 30.0);
        y += 34.0;
        let large = Rect::new(x - 6.0, y, LARGE, LARGE);
        let beside = Rect::new(
            large.right() + 12.0,
            y,
            x + INNER - large.right() - 12.0,
            0.0,
        );
        let row = |top: f32, h: f32| Rect::new(beside.x, y + top, beside.w, h);
        let (name, kind) = (row(26.0, 30.0), row(55.0, 18.0));
        let none = row(90.0, 34.0);
        y += LARGE + 8.0;
        let groups = Rect::new(x, y, INNER, 2.0 * TAB);
        y += groups.h + 10.0;
        let grid = Rect::new(x, y, INNER, 2.0 * CELL.1 + 6.0);
        y += grid.h + 10.0;
        let pace = Rect::new(x + 2.0, y, 96.0, 34.0);
        let paces = Rect::new(x + 100.0, y, INNER - 100.0, 34.0);
        y += 34.0;
        let hint_at = Rect::new(x + 2.0, y + 10.0, INNER - 4.0, 32.0);
        if hint {
            y = hint_at.bottom();
        }
        Self {
            title,
            close,
            large,
            name,
            kind,
            none,
            groups,
            grid,
            pace,
            paces,
            hint: hint_at,
            height: y + PAD,
        }
    }

    /// The numbers of the pages, where the movement is in the others.
    fn pages(&self) -> Rect {
        self.paces
    }

    fn cell(&self, n: usize) -> Rect {
        let (w, h) = CELL;
        let (column, row) = ((n % COLUMNS) as f32, (n / COLUMNS) as f32);
        Rect::new(
            self.grid.x + column * (w + 6.0),
            self.grid.y + row * (h + 6.0),
            w,
            h,
        )
    }
}

/// The square a small frame is drawn in, inside of its cell.
fn ring_in(cell: Rect) -> Rect {
    Rect::new(cell.center().0 - SMALL / 2.0, cell.y + 1.0, SMALL, SMALL)
}

/// The picture a frame in this square goes around.
fn picture_in(square: Rect, room: f32) -> Rect {
    square.grown((square.w / room - square.w) / 2.0)
}

/// Where a large one of Steam's goes: they fill their square.
fn steam_in(large: Rect) -> Rect {
    large.grown(-large.w * 0.06)
}

/// The groups, in two rows; Steam's is twice as wide, at the end.
fn tabs(track: Rect) -> impl Iterator<Item = Rect> {
    let wide = track.w / COLUMNS as f32;
    (0..=GROUPS.len()).map(move |i| {
        let (column, row) = ((i % COLUMNS) as f32, (i / COLUMNS) as f32);
        let (x, y) = (track.x + column * wide, track.y + row * TAB);
        let last = if i == GROUPS.len() { 2.0 } else { 1.0 };
        Rect::new(x, y, wide * last, TAB)
    })
}

/// Where the pointer is for the one in this square, if it is there.
fn pointer_in(square: Rect, at: Option<(f32, f32)>, touch: bool) -> Option<Pointer> {
    let (x, y) = at.filter(|at| square.holds(*at))?;
    let (cx, cy) = square.center();
    let radius = square.w / LIVING_ROOM / 2.0;
    Some(Pointer {
        at: ((x - cx) / radius, (cy - y) / radius),
        touch,
    })
}

/// `n` equal parts of a track.
fn parts(track: Rect, n: usize) -> impl Iterator<Item = Rect> {
    let wide = track.w / n as f32;
    (0..n).map(move |i| Rect::new(track.x + i as f32 * wide, track.y, wide, track.h))
}

impl Panel {
    pub fn open(settings: Settings, lang: Lang, theme: Theme, scale: f32) -> Self {
        let group = settings.frame().map_or(GROUPS[0], |i| FRAMES[i].group);
        let steam = settings.steam().is_some();
        let mut panel = Self {
            settings,
            group,
            steam,
            shop: Shop::default(),
            film: None,
            trouble: None,
            picture: None,
            theme,
            lang,
            scale,
            items: Vec::new(),
            hover: None,
            held: None,
            at: None,
            touch: false,
            lives: Vec::new(),
            stale: true,
        };
        panel.arrange();
        panel
    }

    fn page(&self) -> Page {
        Page::new(self.trouble.is_some())
    }

    /// Where everything that can be pressed is.
    pub fn arrange(&mut self) {
        let page = self.page();
        let mut items = vec![Item {
            rect: page.close,
            press: Press::Close,
        }];
        let mut put = |rect, press| items.push(Item { rect, press });
        put(page.none, Press::None);
        let groups = GROUPS.map(Press::Group).into_iter().chain([Press::Steam]);
        for (rect, press) in tabs(page.groups).zip(groups) {
            put(rect, press);
        }
        if self.steam {
            for n in 0..self.shop.shown().len() {
                put(page.cell(n), Press::Item(n));
            }
            if !self.shop.items.is_empty() {
                let numbers = self.shop.numbers();
                let mut all = parts(page.pages(), NUMBERS + 2);
                let first = all.next().filter(|_| self.shop.page > 0);
                if let Some(rect) = first {
                    put(rect, Press::Turn(false));
                }
                let last = self.shop.page + 1 < self.shop.pages();
                for (rect, number) in all.by_ref().zip(numbers) {
                    put(rect, Press::Page(number));
                }
                if let Some(rect) = parts(page.pages(), NUMBERS + 2).last().filter(|_| last) {
                    put(rect, Press::Turn(true));
                }
            }
        } else {
            for (n, frame) in of(self.group).enumerate() {
                put(page.cell(n), Press::Frame(frame));
            }
            for (rect, (name, _)) in parts(page.paces, PACES.len()).zip(PACES) {
                put(rect, Press::Pace(name));
            }
        }
        self.items = items;
        self.stale = true;
    }

    /// Its layer, in pixels.
    pub fn size(&self) -> (u32, u32) {
        let whole = |v: f32| ((v + 2.0 * SHADOW) * self.scale).ceil() as u32;
        (whole(WIDTH), whole(self.page().height))
    }

    /// From a pixel of its window to its own measures.
    fn inside(&self, (x, y): (i32, i32)) -> (f32, f32) {
        (
            x as f32 / self.scale - SHADOW,
            y as f32 / self.scale - SHADOW,
        )
    }

    fn item_at(&self, at: (i32, i32)) -> Option<usize> {
        let at = self.inside(at);
        self.items.iter().position(|i| i.rect.holds(at))
    }

    /// Whether what is under the pointer can be pressed.
    pub fn offers(&self) -> bool {
        self.hover.is_some()
    }

    pub fn pointer(&mut self, at: Option<(i32, i32)>) {
        self.at = at.map(|at| self.inside(at));
        let hover = at.and_then(|at| self.item_at(at));
        if hover != self.hover {
            self.hover = hover;
            self.stale = true;
        }
    }

    pub fn press(&mut self, at: (i32, i32)) {
        (self.at, self.touch) = (Some(self.inside(at)), true);
        self.held = self.item_at(at);
        self.stale = true;
    }

    pub fn release(&mut self, at: (i32, i32)) -> Option<Choice> {
        let held = self.held.take()?;
        self.stale = true;
        if self.item_at(at) != Some(held) {
            return None;
        }
        self.pick(self.items[held].press)
    }

    fn pick(&mut self, press: Press) -> Option<Choice> {
        let before = self.settings.clone();
        match press {
            Press::Close => return Some(Choice::Close),
            Press::None => self.settings.put(None),
            Press::Group(group) => (self.group, self.steam) = (group, false),
            Press::Frame(frame) => self.settings.put(Some(frame)),
            // Again, when Steam did not answer.
            Press::Steam => (self.steam, self.shop.failed) = (true, false),
            Press::Item(n) => {
                if let Some(item) = self.shop.shown().get(n) {
                    self.settings.put_steam(item.clone());
                }
            }
            Press::Page(page) => self.go(page),
            Press::Turn(on) => return self.turn(on),
            Press::Pace(name) => self.settings.pace = name.into(),
        }
        self.arrange();
        (self.settings != before).then_some(Choice::Changed)
    }

    fn go(&mut self, page: usize) {
        self.shop.page = page.min(self.shop.pages() - 1);
        self.shop.failed = false;
        (self.hover, self.held) = (None, None);
    }

    /// To the next page of Steam's, or to the one before.
    pub fn turn(&mut self, on: bool) -> Option<Choice> {
        if self.steam {
            let page = self.shop.page;
            self.go(if on { page + 1 } else { page.saturating_sub(1) });
            self.arrange();
        }
        None
    }

    /// What has to be asked of Steam, if the user is looking at its frames.
    pub fn needs(&mut self) -> Vec<Need> {
        if self.steam {
            self.shop.need()
        } else {
            Vec::new()
        }
    }

    pub fn lot(&mut self, lot: Option<Lot>) {
        self.shop.lot(lot);
        self.arrange();
    }

    /// A small picture came. Without it, it is asked for again the next
    /// time its page shows.
    pub fn still(&mut self, name: String, film: Option<Arc<Film>>) {
        match film {
            Some(film) => {
                self.shop.stills.insert(name, Some(film));
            }
            None if !self.shop.shown().iter().any(|item| item.still == name) => {
                self.shop.stills.remove(&name);
            }
            None => {}
        }
    }

    /// The one `by` places after the chosen one, from a group to the next.
    /// Among Steam's it goes from page to page.
    pub fn step(&mut self, by: isize) -> Option<Choice> {
        if self.steam {
            return self.turn(by > 0);
        }
        let all: Vec<usize> = GROUPS.into_iter().flat_map(of).collect();
        let now = self.settings.frame();
        let at = now.and_then(|frame| all.iter().position(|i| *i == frame));
        let next = match at {
            Some(at) => (at as isize + by).rem_euclid(all.len() as isize) as usize,
            None => 0,
        };
        self.group = FRAMES[all[next]].group;
        self.pick(Press::Frame(all[next]))
    }

    /// The living ones go on for `d` seconds, each with the pointer when it
    /// is over it.
    pub fn live(&mut self, d: f64) {
        let page = self.page();
        let touch = std::mem::take(&mut self.touch);
        let mut all: Vec<(bool, usize, Rect)> = Vec::new();
        all.extend(self.settings.frame().map(|i| (true, i, page.large)));
        if !self.steam {
            let small = of(self.group).enumerate();
            all.extend(small.map(|(n, i)| (false, i, ring_in(page.cell(n)))));
        }
        all.retain(|(_, i, _)| FRAMES[*i].group.lives());
        self.lives
            .retain(|(large, i, _)| all.iter().any(|a| (a.0, a.1) == (*large, *i)));
        for (large, i, square) in all {
            let pointer = pointer_in(square, self.at, touch);
            let here = self.lives.iter_mut().find(|l| (l.0, l.1) == (large, i));
            if let Some((.., life)) = here {
                life.go(d, pointer);
            } else if let Some(life) = Life::new(FRAMES[i].key) {
                self.lives.push((large, i, life));
            }
        }
    }

    /// The living ones begin again.
    pub fn renew(&mut self) {
        self.lives.clear();
    }

    /// The frames that show, in pixels of its layer.
    pub fn rings(&self) -> Vec<Ring> {
        let page = self.page();
        let pose = |large: bool, what: &What| {
            let of = |life: &&(bool, usize, Life)| life.0 == large && *what == What::Own(life.1);
            self.lives.iter().find(of).map(|(.., life)| life.pose())
        };
        let ring = |large, what, square: Rect| Ring {
            pose: pose(large, &what),
            what,
            corner: (
                (square.x + SHADOW) * self.scale,
                (square.y + SHADOW) * self.scale,
            ),
            side: square.w * self.scale,
            solid: 1.0,
        };
        let large = match (self.settings.frame(), self.settings.steam(), &self.film) {
            (Some(frame), ..) => Some(ring(true, What::Own(frame), page.large)),
            (_, Some(_), Some(film)) => {
                let film = What::Film(film.clone());
                Some(ring(true, film, steam_in(page.large)))
            }
            _ => None,
        };
        let mut all: Vec<Ring> = large.into_iter().collect();
        if self.steam {
            for (n, item) in self.shop.shown().iter().enumerate() {
                if let Some(Some(film)) = self.shop.stills.get(&item.still) {
                    let film = What::Film(film.clone());
                    all.push(ring(false, film, ring_in(page.cell(n))));
                }
            }
        } else {
            for (n, i) in of(self.group).enumerate() {
                all.push(ring(false, What::Own(i), ring_in(page.cell(n))));
            }
        }
        all
    }

    #[cfg(test)]
    pub fn show_steam(&mut self) {
        self.pick(Press::Steam);
    }

    #[cfg(test)]
    pub fn take(&mut self, n: usize) {
        self.pick(Press::Item(n));
    }

    #[cfg(test)]
    pub fn at_page(&self) -> usize {
        self.shop.page
    }

    /// All of its page of Steam's came.
    #[cfg(test)]
    pub fn is_whole(&self) -> bool {
        let here = |item: &Steams| matches!(self.shop.stills.get(&item.still), Some(Some(_)));
        !self.shop.shown().is_empty() && self.shop.shown().iter().all(here)
    }

    pub fn draw(&mut self, gpu: &Gpu, canvas: &Canvas) -> Result<()> {
        Paper::draw(gpu, canvas, self.scale, |paper| self.paint(paper))?;
        self.stale = false;
        Ok(())
    }

    fn style(&self, size: f32, weight: f32) -> Style<'_> {
        Style {
            font: &self.theme.font,
            size,
            weight,
            center: false,
            wrap: false,
        }
    }

    fn paint(&self, paper: &Paper) -> Result<()> {
        let t = &self.theme;
        let page = self.page();
        let card = Rect::new(SHADOW, SHADOW, WIDTH, page.height);
        let radius = 24.0 * t.rounding;
        paper.glow(card, radius, faded(t.shadow, 0.55), SHADOW * 0.9)?;
        paper.rect(card, radius, faded(t.card, 0.985))?;
        // Lighter at the top, as Norbanner's menus.
        let light = (faded(t.ink, 0.07), faded(t.ink, 0.0));
        paper.gradient(card, radius, light, true)?;

        let title = moved(page.title);
        let (_, cy) = title.center();
        paper.icon(FRAME, (title.x + 11.0, cy), 21.0, t.primary)?;
        let words = Rect::new(title.x + 30.0, title.y, title.w - 30.0, title.h);
        paper.text(self.word("title"), words, self.style(16.0, 700.0), t.ink)?;

        let chosen = self.settings.frame();
        let steam = self.settings.steam();
        let large = moved(page.large);
        if steam.is_some() {
            self.portrait(paper, steam_in(large), STEAM_ROOM)?;
        } else {
            let room = chosen.map_or(ROOM, |i| What::Own(i).room());
            self.portrait(paper, large, room)?;
        }
        let name = match (chosen, steam) {
            (Some(i), _) => self.word(FRAMES[i].key),
            (None, Some(item)) => &item.title,
            (None, None) => self.word("none"),
        };
        paper.text(name, moved(page.name), self.style(21.0, 700.0), t.ink)?;
        let kind = match (chosen, steam) {
            (Some(i), _) => Some(self.word(words::group(FRAMES[i].group))),
            (None, Some(_)) => Some("Steam"),
            (None, None) => None,
        };
        if let Some(kind) = kind {
            paper.text(kind, moved(page.kind), self.style(12.5, 500.0), t.soft_ink)?;
        }
        let quiet = faded(t.ink, 0.09);
        let round = 11.0 * t.rounding;
        paper.rect(moved(page.groups), round, quiet)?;
        let beside = self.style(12.5, 600.0);
        if self.steam {
            self.shelf(paper, &page)?;
        } else {
            paper.rect(moved(page.paces), round, quiet)?;
            paper.text(self.word("pace"), moved(page.pace), beside, t.soft_ink)?;
        }
        for (i, item) in self.items.iter().enumerate() {
            let hover = match (self.held, self.hover) {
                (Some(held), Some(hover)) if held == i && hover == i => 0.12,
                (None, Some(hover)) if hover == i => 0.07,
                _ => 0.0,
            };
            self.item(paper, item, hover)?;
        }
        if let Some(trouble) = self.trouble {
            let style = Style {
                wrap: true,
                ..self.style(12.0, 500.0)
            };
            paper.text(
                self.word(trouble.word()),
                moved(page.hint),
                style,
                t.soft_ink,
            )?;
        }
        Ok(())
    }

    /// What goes with Steam's frames: how many pages there are, or why there
    /// is none.
    fn shelf(&self, paper: &Paper, page: &Page) -> Result<()> {
        let t = &self.theme;
        if !self.shop.items.is_empty() {
            let round = 11.0 * t.rounding;
            paper.rect(moved(page.pages()), round, faded(t.ink, 0.09))?;
            let words = format!("{} / {}", self.shop.page + 1, self.shop.pages());
            let style = self.style(12.5, 600.0);
            paper.text(&words, moved(page.pace), style, t.soft_ink)?;
        }
        if self.shop.shown().is_empty() {
            let style = Style {
                center: true,
                ..self.style(13.0, 500.0)
            };
            let why = if self.shop.failed { "silent" } else { "coming" };
            paper.text(self.word(why), moved(page.grid), style, t.soft_ink)?;
        }
        Ok(())
    }

    fn word(&self, key: &'static str) -> &'static str {
        word(key, self.lang)
    }

    fn item(&self, paper: &Paper, item: &Item, hover: f32) -> Result<()> {
        let t = &self.theme;
        let r = moved(item.rect);
        let (cx, cy) = r.center();
        let round = 11.0 * t.rounding;
        let centered = |size: f32| Style {
            center: true,
            ..self.style(size, 600.0)
        };
        // The one that is on, and what a pointer on it adds.
        let part = |on: bool| -> Result<_> {
            let fg = if on { t.on_primary } else { t.ink };
            if on {
                paper.rect(r.grown(-2.0), 9.0 * t.rounding, t.primary)?;
            }
            if hover > 0.0 {
                paper.rect(r, round, faded(fg, hover))?;
            }
            Ok(fg)
        };
        match item.press {
            Press::Close => {
                if hover > 0.0 {
                    paper.circle((cx, cy), r.w / 2.0, faded(t.ink, hover))?;
                }
                paper.icon(CLOSE, (cx, cy), 18.0, t.soft_ink)
            }
            Press::None => {
                let on = self.settings.frame().is_none();
                paper.rect(r, round, faded(t.ink, if on { 0.16 } else { 0.05 }))?;
                if hover > 0.0 {
                    paper.rect(r, round, faded(t.ink, hover))?;
                }
                self.with_icon(paper, r, NONE, self.word("none"), (12.0, t.ink))
            }
            Press::Group(group) => {
                let fg = part(!self.steam && group == self.group)?;
                let name = self.word(words::group(group));
                self.with_icon(paper, r, glyph(group), name, (11.0, fg))
            }
            Press::Steam => {
                let fg = part(self.steam)?;
                self.with_icon(paper, r, SHOP, "Steam", (11.0, fg))
            }
            Press::Page(number) => {
                let fg = part(number == self.shop.page)?;
                paper.text(&(number + 1).to_string(), r, centered(12.0), fg)
            }
            Press::Turn(on) => {
                let fg = part(false)?;
                paper.icon(if on { AFTER } else { BEFORE }, (cx, cy), 19.0, fg)
            }
            Press::Frame(_) | Press::Item(_) => {
                let (name, on, room) = match item.press {
                    Press::Item(n) => {
                        let Some(one) = self.shop.shown().get(n) else {
                            return Ok(());
                        };
                        let chosen = self.settings.steam();
                        let on = chosen.is_some_and(|c| c.moving == one.moving);
                        (one.title.as_str(), on, STEAM_ROOM)
                    }
                    Press::Frame(frame) => {
                        let on = self.settings.frame() == Some(frame);
                        (self.word(FRAMES[frame].key), on, What::Own(frame).room())
                    }
                    _ => return Ok(()),
                };
                let round = 14.0 * t.rounding;
                if on {
                    paper.rect(r, round, faded(t.primary, 0.16))?;
                    paper.outline(r, round, 1.5, t.primary)?;
                }
                if hover > 0.0 {
                    paper.rect(r, round, faded(t.ink, hover))?;
                }
                self.portrait(paper, ring_in(r), room)?;
                let words = Rect::new(r.x + 1.0, r.bottom() - 21.0, r.w - 2.0, 16.0);
                let ink = if on { t.ink } else { t.soft_ink };
                paper.text(name, words, centered(10.5), ink)
            }
            Press::Pace(name) => {
                let fg = part(name == self.settings.pace)?;
                paper.text(self.word(name), r, centered(12.0), fg)
            }
        }
    }

    /// An icon and a name, together in the middle.
    fn with_icon(
        &self,
        paper: &Paper,
        r: Rect,
        glyph: char,
        name: &str,
        (size, ink): (f32, crate::theme::Ink),
    ) -> Result<()> {
        let (cx, cy) = r.center();
        let style = self.style(size, 600.0);
        // The icon, and some air after it.
        let (icon, beside) = (size * 1.42, size * 1.8);
        let wide = crate::paper::width(paper.gpu, name, style)?.min(r.w - beside - 6.0);
        let left = cx - (wide + beside) / 2.0;
        paper.icon(glyph, (left + icon / 2.0, cy), icon, ink)?;
        paper.text(
            name,
            Rect::new(left + beside, r.y, wide + 2.0, r.h),
            style,
            ink,
        )
    }

    /// What the frame of this square goes around, as large as `room` says: a
    /// round picture, or a square one for Steam's.
    fn portrait(&self, paper: &Paper, place: Rect, room: f32) -> Result<()> {
        let t = &self.theme;
        let r = picture_in(place, room);
        let round = if room == STEAM_ROOM { 0.0 } else { r.w / 2.0 };
        match &self.picture {
            Some(picture) => paper.picture(&picture.pixels, picture.side, r, round),
            None => {
                paper.rect(r, round, faded(t.ink, 0.12))?;
                paper.icon(PERSON, r.center(), r.w * 0.8, faded(t.ink, 0.6))
            }
        }
    }
}

/// From the card to its layer, which has room for the shadow.
fn moved(r: Rect) -> Rect {
    Rect::new(r.x + SHADOW, r.y + SHADOW, r.w, r.h)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{frames::named, words::LANGS};

    fn opened(lang: Lang) -> Panel {
        Panel::open(Settings::default(), lang, Theme::load(), 1.5)
    }

    fn click(panel: &mut Panel, press: Press) -> Option<Choice> {
        let item = panel.items.iter().find(|i| i.press == press);
        let (x, y) = item.map_or((-99.0, -99.0), |i| i.rect.center());
        let at = (
            ((x + SHADOW) * panel.scale) as i32,
            ((y + SHADOW) * panel.scale) as i32,
        );
        panel.pointer(Some(at));
        panel.press(at);
        panel.release(at)
    }

    #[test]
    fn a_frame_is_chosen() {
        let mut panel = opened(Lang::Es);
        assert_eq!(click(&mut panel, Press::Group(Group::Games)), None);
        let turbo = named("turbo").unwrap_or(0);
        assert_eq!(
            click(&mut panel, Press::Frame(turbo)),
            Some(Choice::Changed)
        );
        assert_eq!(panel.settings.avatar, "turbo");
        // Again, it is the same.
        assert_eq!(click(&mut panel, Press::Frame(turbo)), None);
        assert_eq!(
            click(&mut panel, Press::Pace("slow")),
            Some(Choice::Changed)
        );
        assert_eq!(click(&mut panel, Press::None), Some(Choice::Changed));
        assert_eq!(panel.settings.avatar, "");
        assert_eq!(panel.settings.pace, "slow");
        assert_eq!(click(&mut panel, Press::Close), Some(Choice::Close));
    }

    #[test]
    fn a_press_that_slips_off_does_nothing() {
        let mut panel = opened(Lang::En);
        panel.press((60, 60));
        assert_eq!(panel.release((-5, 0)), None);
        assert_eq!(panel.settings, Settings::default());
    }

    #[test]
    fn the_keys_go_through_all_of_them() {
        let mut panel = opened(Lang::En);
        let first = panel.settings.avatar.clone();
        for _ in 0..FRAMES.len() {
            assert_eq!(panel.step(1), Some(Choice::Changed));
            let frame = panel.settings.frame();
            assert_eq!(frame.map(|i| FRAMES[i].group), Some(panel.group));
        }
        assert_eq!(panel.settings.avatar, first);
        panel.step(-1);
        assert_eq!(panel.settings.avatar, "tide");
    }

    #[test]
    fn nothing_covers_anything() {
        for trouble in [None, Some(Trouble::Older)] {
            let mut panel = opened(Lang::Es);
            panel.trouble = trouble;
            panel.lot(Some(lot(0..50, Some("more"))));
            panel.shop.page = 2;
            for group in GROUPS.map(Some).into_iter().chain([None]) {
                panel.group = group.unwrap_or(Group::Jewel);
                panel.steam = group.is_none();
                panel.arrange();
                let card = Rect::new(0.0, 0.0, WIDTH, panel.page().height);
                for (i, a) in panel.items.iter().enumerate() {
                    let (x, y) = (a.rect.right() - 0.1, a.rect.bottom() - 0.1);
                    assert!(card.holds((a.rect.x, a.rect.y)) && card.holds((x, y)));
                    for b in &panel.items[i + 1..] {
                        let apart = a.rect.right() <= b.rect.x + 0.01
                            || b.rect.right() <= a.rect.x + 0.01
                            || a.rect.bottom() <= b.rect.y + 0.01
                            || b.rect.bottom() <= a.rect.y + 0.01;
                        assert!(apart, "{:?} and {:?}", a.press, b.press);
                    }
                }
            }
        }
    }

    fn lot(n: std::ops::Range<usize>, next: Option<&str>) -> Lot {
        let item = |n: usize| Steams {
            title: format!("Frame {n}"),
            app: 1,
            moving: format!("{n:040}.png"),
            still: format!("{n:039}a.png"),
        };
        Lot {
            items: n.map(item).collect(),
            next: next.map(Into::into),
            total: 73,
        }
    }

    /// Steam is asked only for what the user looks at.
    #[test]
    fn steam_s_come_a_page_at_a_time() {
        let mut panel = opened(Lang::Es);
        assert_eq!(panel.needs(), []);
        click(&mut panel, Press::Steam);
        assert_eq!(panel.needs(), [Need::Lot(None)]);
        assert_eq!(panel.needs(), []);
        panel.lot(Some(lot(0..50, Some("more"))));
        assert_eq!(panel.shop.pages(), 8);
        let needs = panel.needs();
        assert!(matches!(&needs[..], [Need::Stills(0, all)] if all.len() == 10));
        assert_eq!(panel.shop.numbers(), 0..5);
        assert_eq!(click(&mut panel, Press::Item(3)), Some(Choice::Changed));
        let chosen = panel.settings.steam().map(|i| i.title.clone());
        assert_eq!(chosen.as_deref(), Some("Frame 3"));
        assert_eq!(panel.settings.frame(), None);
        // The fifth page is here; the sixth is not yet.
        click(&mut panel, Press::Page(4));
        assert!(matches!(&panel.needs()[..], [Need::Stills(4, _)]));
        click(&mut panel, Press::Turn(true));
        assert_eq!(panel.needs(), [Need::Lot(Some("more".into()))]);
        assert!(panel.shop.shown().is_empty());
        panel.lot(Some(lot(49..73, None)));
        assert_eq!((panel.shop.items.len(), panel.shop.page), (73, 5));
        assert_eq!(panel.shop.numbers(), 3..8);
        click(&mut panel, Press::Page(7));
        assert_eq!(panel.shop.shown().len(), 3);
        assert!(panel.items.iter().all(|i| i.press != Press::Turn(true)));
        // Back to the others.
        click(&mut panel, Press::Group(Group::Games));
        assert_eq!(panel.needs(), []);
    }

    #[test]
    fn steam_may_not_answer() {
        let mut panel = opened(Lang::En);
        click(&mut panel, Press::Steam);
        assert_eq!(panel.needs().len(), 1);
        panel.lot(None);
        assert_eq!(panel.needs(), []);
        click(&mut panel, Press::Steam);
        assert_eq!(panel.needs(), [Need::Lot(None)]);
    }

    /// The font inside the program has only some icons: the rest would come
    /// out as an empty box.
    #[test]
    fn every_icon_is_in_the_font() -> Result<()> {
        let gpu = Gpu::new()?;
        let own = [CLOSE, FRAME, PERSON, NONE, SHOP, BEFORE, AFTER];
        for icon in own.into_iter().chain(GROUPS.map(glyph)) {
            assert!(crate::paper::has_icon(&gpu, icon)?, "{icon:?}");
        }
        assert!(!crate::paper::has_icon(&gpu, '\u{e000}')?);
        Ok(())
    }

    /// No word is cut, in any language.
    #[test]
    fn every_word_fits() -> Result<()> {
        let gpu = Gpu::new()?;
        let page = Page::new(true);
        let mut wrong = Vec::new();
        for lang in LANGS {
            let panel = opened(lang);
            let mut check = |key, size, weight, room: f32| -> Result<()> {
                let name = word(key, lang);
                let wide = crate::paper::width(&gpu, name, panel.style(size, weight))?;
                if wide > room {
                    wrong.push(format!("{lang:?} {name}: {wide} of {room}"));
                }
                Ok(())
            };
            for frame in FRAMES {
                check(frame.key, 10.5, 600.0, CELL.0 - 2.0)?;
                check(frame.key, 21.0, 700.0, page.name.w)?;
            }
            for group in GROUPS {
                check(
                    words::group(group),
                    11.0,
                    600.0,
                    INNER / 5.0 - 11.0 * 1.8 - 6.0,
                )?;
            }
            for (name, _) in PACES {
                check(name, 12.0, 600.0, page.paces.w / 4.0 - 4.0)?;
            }
            check("none", 12.0, 600.0, page.none.w - 28.0)?;
            check("pace", 12.5, 600.0, page.pace.w)?;
            check("silent", 13.0, 500.0, page.grid.w)?;
            check("coming", 13.0, 500.0, page.grid.w)?;
            for name in ["older", "closed"] {
                // Two lines of it.
                check(name, 12.0, 500.0, page.hint.w * 1.85)?;
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
        Ok(())
    }
}
