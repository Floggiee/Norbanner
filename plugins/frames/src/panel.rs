//! The panel to choose the frames: made like Norbanner's own, with every
//! frame moving around the user's picture. What is chosen shows in the bar
//! at once.

use anyhow::Result;

use crate::{
    bar::{SPOTS, Spot},
    frames::{FRAMES, GROUPS, Group, of},
    gpu::{Canvas, Gpu},
    painter::{ROOM, Ring},
    paper::{Paper, Rect, Style},
    pictures::Picture,
    settings::{PACES, Settings},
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
const CELL: (f32, f32) = ((INNER - 4.0 * 6.0) / 5.0, 88.0);

const CLOSE: char = '\u{e5cd}';
const FRAME: char = '\u{e9c1}';
const PERSON: char = '\u{f20b}';
const LOGO: char = '\u{f720}';
const NONE: char = '\u{f08c}';

fn glyph(group: Group) -> char {
    match group {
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
    Spot(Spot),
    None,
    Group(Group),
    Frame(usize),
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

pub struct Panel {
    pub settings: Settings,
    pub spot: Spot,
    group: Group,
    pub trouble: Option<Trouble>,
    /// The user's picture and the logo.
    pub pictures: [Option<Picture>; 2],
    pub theme: Theme,
    pub lang: Lang,
    pub scale: f32,
    items: Vec<Item>,
    hover: Option<usize>,
    held: Option<usize>,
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
    spots: Rect,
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
        let (name, kind) = (row(12.0, 30.0), row(41.0, 18.0));
        let (spots, none) = (row(68.0, 34.0), row(108.0, 32.0));
        y += LARGE + 8.0;
        let groups = Rect::new(x, y, INNER, 48.0);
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
            spots,
            none,
            groups,
            grid,
            pace,
            paces,
            hint: hint_at,
            height: y + PAD,
        }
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
fn picture_in(square: Rect) -> Rect {
    square.grown((square.w / ROOM - square.w) / 2.0)
}

/// `n` equal parts of a track.
fn parts(track: Rect, n: usize) -> impl Iterator<Item = Rect> {
    let wide = track.w / n as f32;
    (0..n).map(move |i| Rect::new(track.x + i as f32 * wide, track.y, wide, track.h))
}

impl Panel {
    pub fn open(settings: Settings, lang: Lang, theme: Theme, scale: f32) -> Self {
        let spot = if settings.avatar.is_empty() && !settings.logo.is_empty() {
            Spot::Logo
        } else {
            Spot::Avatar
        };
        let group = settings
            .frame(spot)
            .map_or(Group::Jewel, |i| FRAMES[i].group);
        let mut panel = Self {
            settings,
            spot,
            group,
            trouble: None,
            pictures: [None, None],
            theme,
            lang,
            scale,
            items: Vec::new(),
            hover: None,
            held: None,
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
        for (rect, spot) in parts(page.spots, 2).zip(SPOTS) {
            put(rect, Press::Spot(spot));
        }
        put(page.none, Press::None);
        for (rect, group) in parts(page.groups, GROUPS.len()).zip(GROUPS) {
            put(rect, Press::Group(group));
        }
        for (n, frame) in of(self.group).enumerate() {
            put(page.cell(n), Press::Frame(frame));
        }
        for (rect, (name, _)) in parts(page.paces, PACES.len()).zip(PACES) {
            put(rect, Press::Pace(name));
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
        let hover = at.and_then(|at| self.item_at(at));
        if hover != self.hover {
            self.hover = hover;
            self.stale = true;
        }
    }

    pub fn press(&mut self, at: (i32, i32)) {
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
            Press::Spot(spot) => {
                self.spot = spot;
                if let Some(frame) = self.settings.frame(spot) {
                    self.group = FRAMES[frame].group;
                }
            }
            Press::None => self.settings.put(self.spot, None),
            Press::Group(group) => self.group = group,
            Press::Frame(frame) => self.settings.put(self.spot, Some(frame)),
            Press::Pace(name) => self.settings.pace = name.into(),
        }
        self.arrange();
        (self.settings != before).then_some(Choice::Changed)
    }

    /// The one `by` places after the chosen one, from a group to the next.
    pub fn step(&mut self, by: isize) -> Option<Choice> {
        let all: Vec<usize> = GROUPS.into_iter().flat_map(of).collect();
        let now = self.settings.frame(self.spot);
        let at = now.and_then(|frame| all.iter().position(|i| *i == frame));
        let next = match at {
            Some(at) => (at as isize + by).rem_euclid(all.len() as isize) as usize,
            None => 0,
        };
        self.group = FRAMES[all[next]].group;
        self.pick(Press::Frame(all[next]))
    }

    /// The frames that show, in pixels of its layer.
    pub fn rings(&self) -> Vec<Ring> {
        let page = self.page();
        let ring = |frame, square: Rect| Ring {
            frame,
            corner: (
                (square.x + SHADOW) * self.scale,
                (square.y + SHADOW) * self.scale,
            ),
            side: square.w * self.scale,
            solid: 1.0,
        };
        let large = self.settings.frame(self.spot);
        large
            .map(|frame| ring(frame, page.large))
            .into_iter()
            .chain(
                of(self.group)
                    .enumerate()
                    .map(|(n, i)| ring(i, ring_in(page.cell(n)))),
            )
            .collect()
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

        self.picture(paper, moved(page.large))?;
        let chosen = self.settings.frame(self.spot);
        let name = chosen.map_or("none", |i| FRAMES[i].key);
        paper.text(
            self.word(name),
            moved(page.name),
            self.style(21.0, 700.0),
            t.ink,
        )?;
        if let Some(i) = chosen {
            let kind = self.word(words::group(FRAMES[i].group));
            paper.text(kind, moved(page.kind), self.style(12.5, 500.0), t.soft_ink)?;
        }
        let quiet = faded(t.ink, 0.09);
        let round = 11.0 * t.rounding;
        for track in [page.spots, page.groups, page.paces] {
            paper.rect(moved(track), round, quiet)?;
        }
        let pace = self.style(12.5, 600.0);
        paper.text(self.word("pace"), moved(page.pace), pace, t.soft_ink)?;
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
            Press::Spot(spot) => {
                let fg = part(spot == self.spot)?;
                let (name, glyph) = match spot {
                    Spot::Avatar => ("avatar", PERSON),
                    Spot::Logo => ("logo", LOGO),
                };
                self.with_icon(paper, r, glyph, self.word(name), fg)
            }
            Press::None => {
                let on = self.settings.frame(self.spot).is_none();
                paper.rect(r, round, faded(t.ink, if on { 0.16 } else { 0.05 }))?;
                if hover > 0.0 {
                    paper.rect(r, round, faded(t.ink, hover))?;
                }
                self.with_icon(paper, r, NONE, self.word("none"), t.ink)
            }
            Press::Group(group) => {
                let fg = part(group == self.group)?;
                paper.icon(glyph(group), (cx, r.y + 17.0), 19.0, fg)?;
                let words = Rect::new(r.x + 2.0, r.y + 28.0, r.w - 4.0, 14.0);
                paper.text(self.word(words::group(group)), words, centered(10.5), fg)
            }
            Press::Frame(frame) => {
                let on = self.settings.frame(self.spot) == Some(frame);
                let round = 14.0 * t.rounding;
                if on {
                    paper.rect(r, round, faded(t.primary, 0.16))?;
                    paper.outline(r, round, 1.5, t.primary)?;
                }
                if hover > 0.0 {
                    paper.rect(r, round, faded(t.ink, hover))?;
                }
                self.picture(paper, ring_in(r))?;
                let words = Rect::new(r.x + 1.0, r.bottom() - 21.0, r.w - 2.0, 16.0);
                let ink = if on { t.ink } else { t.soft_ink };
                paper.text(self.word(FRAMES[frame].key), words, centered(10.5), ink)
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
        ink: crate::theme::Ink,
    ) -> Result<()> {
        let (cx, cy) = r.center();
        let style = self.style(12.0, 600.0);
        let wide = crate::paper::width(paper.gpu, name, style)?.min(r.w - 28.0);
        let left = cx - (wide + 22.0) / 2.0;
        paper.icon(glyph, (left + 8.5, cy), 17.0, ink)?;
        paper.text(
            name,
            Rect::new(left + 22.0, r.y, wide + 2.0, r.h),
            style,
            ink,
        )
    }

    /// What the frame of this square goes around.
    fn picture(&self, paper: &Paper, square: Rect) -> Result<()> {
        let t = &self.theme;
        let r = picture_in(square);
        match &self.pictures[self.spot as usize] {
            Some(picture) if picture.own => {
                paper.rect(r, r.w / 2.0, faded(t.ink, 0.12))?;
                let inside = r.grown(-r.w * 0.17);
                paper.picture(&picture.pixels, picture.side, inside, 0.0)
            }
            Some(picture) => paper.picture(&picture.pixels, picture.side, r, r.w / 2.0),
            None => {
                paper.rect(r, r.w / 2.0, faded(t.ink, 0.12))?;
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
    fn a_frame_is_chosen_for_each_one() {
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
        click(&mut panel, Press::Spot(Spot::Logo));
        click(&mut panel, Press::Group(Group::Light));
        let comet = named("comet").unwrap_or(0);
        assert_eq!(
            click(&mut panel, Press::Frame(comet)),
            Some(Choice::Changed)
        );
        assert_eq!(
            click(&mut panel, Press::Pace("slow")),
            Some(Choice::Changed)
        );
        // Back to the picture, on its own group.
        click(&mut panel, Press::Spot(Spot::Avatar));
        assert_eq!(panel.group, Group::Games);
        assert_eq!(click(&mut panel, Press::None), Some(Choice::Changed));
        let now = &panel.settings;
        assert_eq!((now.avatar.as_str(), now.logo.as_str()), ("", "comet"));
        assert_eq!(now.pace, "slow");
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
            let frame = panel.settings.frame(Spot::Avatar);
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
            for group in GROUPS {
                panel.group = group;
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
                check(words::group(group), 10.5, 600.0, INNER / 6.0 - 4.0)?;
            }
            for (name, _) in PACES {
                check(name, 12.0, 600.0, page.paces.w / 4.0 - 4.0)?;
            }
            for name in ["avatar", "logo"] {
                check(name, 12.0, 600.0, page.spots.w / 2.0 - 28.0)?;
            }
            check("none", 12.0, 600.0, page.none.w - 28.0)?;
            check("pace", 12.5, 600.0, page.pace.w)?;
            for name in ["older", "closed"] {
                // Two lines of it.
                check(name, 12.0, 500.0, page.hint.w * 1.85)?;
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
        Ok(())
    }
}
