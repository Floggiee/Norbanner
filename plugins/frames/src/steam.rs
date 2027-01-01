//! The frames of Steam's points shop. Nothing of them comes with the plugin:
//! they are read from Steam, a page at a time and only while the user looks
//! at them, and the chosen one is kept on this computer.

use std::{
    fs,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc::{Receiver, Sender, channel},
    },
    thread,
};

use serde::{Deserialize, Serialize};
use windows::{
    Win32::Networking::WinHttp::{
        INTERNET_DEFAULT_HTTPS_PORT, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
        WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle, WinHttpConnect,
        WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable, WinHttpQueryHeaders,
        WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetTimeouts,
    },
    core::{HSTRING, PCWSTR, w},
};

use crate::{
    film::{Film, KEPT},
    words::Lang,
};

const SHOP: &str = "api.steampowered.com";
const PICTURES: &str = "shared.fastly.steamstatic.com";
/// How many are asked for at once.
const LOT: usize = 50;
/// As wide as the small ones are kept.
const SMALL: u32 = 128;

/// One of them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    pub title: String,
    /// The game it is of, and its pictures' names.
    pub app: u32,
    pub moving: String,
    #[serde(skip)]
    pub still: String,
}

/// A picture's name is a number of forty digits: nothing else may become
/// part of an address or of a file's name.
fn sound(name: &str) -> bool {
    name.strip_suffix(".png")
        .is_some_and(|n| n.len() == 40 && n.bytes().all(|c| c.is_ascii_hexdigit()))
}

impl Item {
    pub fn is_sound(&self) -> bool {
        sound(&self.moving)
    }

    fn file(&self) -> PathBuf {
        folder().join(&self.moving)
    }
}

fn folder() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default())
        .join("Norbanner")
        .join("frames")
}

/// Some of them, and where the next ones begin.
#[derive(Debug, Default, PartialEq)]
pub struct Lot {
    pub items: Vec<Item>,
    pub next: Option<String>,
    /// How many there are in all.
    pub total: usize,
}

enum Ask {
    Lot(Option<String>, Lang),
    /// The small picture of one, for that page of the panel.
    Still(usize, Item),
    Film(Item),
}

pub enum News {
    Lot(Option<Lot>),
    /// By the name of its picture; None when it did not come.
    Still(String, Option<Arc<Film>>),
    Film(String, Option<Arc<Film>>),
}

/// Asks Steam, without making anybody wait.
pub struct Steam {
    lists: Sender<Ask>,
    films: Sender<Ask>,
    news: Receiver<News>,
    /// The page the user is on: the small ones of others no longer matter.
    page: Arc<AtomicUsize>,
}

impl Steam {
    pub fn new() -> Self {
        let (tell, news) = channel();
        let page = Arc::new(AtomicUsize::new(0));
        let worker = |tell: Sender<News>, page: Arc<AtomicUsize>| {
            let (ask, asked) = channel();
            thread::spawn(move || work(&asked, &tell, &page));
            ask
        };
        Self {
            lists: worker(tell.clone(), page.clone()),
            films: worker(tell, page.clone()),
            news,
            page,
        }
    }

    pub fn lot(&self, from: Option<String>, lang: Lang) {
        let _ = self.lists.send(Ask::Lot(from, lang));
    }

    pub fn stills(&self, page: usize, items: impl Iterator<Item = Item>) {
        self.page.store(page, Ordering::Relaxed);
        for item in items {
            let _ = self.lists.send(Ask::Still(page, item));
        }
    }

    pub fn film(&self, item: Item) {
        let _ = self.films.send(Ask::Film(item));
    }

    pub fn news(&self) -> Option<News> {
        self.news.try_recv().ok()
    }
}

fn work(asked: &Receiver<Ask>, tell: &Sender<News>, page: &AtomicUsize) {
    let mut web = Web::default();
    while let Ok(ask) = asked.recv() {
        let news = match ask {
            Ask::Lot(from, lang) => News::Lot(said(lot(&mut web, from.as_deref(), lang))),
            Ask::Still(of, item) => {
                // It is asked for again if the user comes back to its page.
                let film = if of == page.load(Ordering::Relaxed) {
                    said(still(&mut web, &item))
                } else {
                    None
                };
                News::Still(item.still, film.map(Arc::new))
            }
            Ask::Film(item) => {
                let film = said(film(&mut web, &item));
                News::Film(item.moving, film.map(Arc::new))
            }
        };
        if tell.send(news).is_err() {
            return;
        }
    }
}

fn said<T>(made: Result<T, String>) -> Option<T> {
    made.inspect_err(|error| crate::log(&format!("Steam: {error}")))
        .ok()
}

fn language(lang: Lang) -> &'static str {
    match lang {
        Lang::Es => "spanish",
        Lang::Fr => "french",
        Lang::Pt => "brazilian",
        Lang::Zh => "schinese",
        Lang::Ar => "arabic",
        // Steam does not speak the others.
        Lang::En | Lang::Hi | Lang::Bn => "english",
    }
}

/// Frames around a picture, without those of games for adults only.
fn address(from: Option<&str>, lang: Lang) -> String {
    let mut path = format!(
        "/ILoyaltyRewardsService/QueryRewardItems/v1/?community_item_classes%5B0%5D=14\
         &excluded_content_descriptors%5B0%5D=3&excluded_content_descriptors%5B1%5D=4\
         &count={LOT}&language={}",
        language(lang)
    );
    if let Some(from) = from {
        path += "&cursor=";
        for byte in from.bytes() {
            if byte.is_ascii_alphanumeric() {
                path.push(byte as char);
            } else {
                path += &format!("%{byte:02X}");
            }
        }
    }
    path
}

fn lot(web: &mut Web, from: Option<&str>, lang: Lang) -> Result<Lot, String> {
    let body = web.get(SHOP, &address(from, lang), 4 * 1024 * 1024)?;
    read(&body, from)
}

fn read(body: &[u8], from: Option<&str>) -> Result<Lot, String> {
    #[derive(Deserialize)]
    struct Answer {
        response: Response,
    }
    #[derive(Deserialize)]
    struct Response {
        #[serde(default)]
        definitions: Vec<Definition>,
        #[serde(default)]
        total_count: usize,
        next_cursor: Option<String>,
    }
    #[derive(Deserialize)]
    struct Definition {
        appid: u32,
        #[serde(default)]
        community_item_data: Data,
    }
    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct Data {
        item_name: String,
        item_title: String,
        item_image_small: String,
        item_image_large: String,
    }
    let answer: Answer =
        serde_json::from_slice(body).map_err(|e| format!("not understood: {e}"))?;
    let all = answer.response;
    // After the last one it gives the same place again, or none.
    let next = (all.next_cursor)
        .filter(|next| !next.is_empty() && Some(next.as_str()) != from)
        .filter(|_| !all.definitions.is_empty());
    let items = (all.definitions.into_iter())
        .map(|one| {
            let data = one.community_item_data;
            let title = if data.item_title.is_empty() {
                data.item_name
            } else {
                data.item_title
            };
            Item {
                title,
                app: one.appid,
                moving: data.item_image_small,
                still: data.item_image_large,
            }
        })
        .filter(Item::is_sound)
        .collect();
    Ok(Lot {
        items,
        next,
        total: all.total_count,
    })
}

fn picture(web: &mut Web, app: u32, name: &str) -> Result<Vec<u8>, String> {
    if !sound(name) {
        return Err("a picture with an odd name".into());
    }
    let path = format!("/community_assets/images/items/{app}/{name}");
    web.get(PICTURES, &path, 24 * 1024 * 1024)
}

fn still(web: &mut Web, item: &Item) -> Result<Film, String> {
    let bytes = picture(web, item.app, &item.still)?;
    Film::read(&bytes, SMALL).map_err(|e| e.to_string())
}

/// From this computer, or from Steam the first time.
fn film(web: &mut Web, item: &Item) -> Result<Film, String> {
    if !item.is_sound() {
        return Err("a frame with an odd name".into());
    }
    let file = item.file();
    let open = |bytes: &[u8]| Film::read(bytes, KEPT).map_err(|e| e.to_string());
    if let Some(film) = fs::read(&file).ok().and_then(|bytes| open(&bytes).ok()) {
        return Ok(film);
    }
    let bytes = picture(web, item.app, &item.moving)?;
    let film = open(&bytes)?;
    // Through a temporary file, so a crash halfway leaves no half of it.
    let half = file.with_extension("tmp");
    if fs::create_dir_all(folder()).is_ok() && fs::write(&half, bytes).is_ok() {
        let _ = fs::rename(half, file);
    }
    Ok(film)
}

/// Keeps only the chosen one on this computer.
pub fn forget_others(chosen: Option<&Item>) {
    let Ok(all) = fs::read_dir(folder()) else {
        return;
    };
    for file in all.filter_map(Result::ok) {
        let name = file.file_name().to_string_lossy().into_owned();
        if sound(&name) && chosen.is_none_or(|c| c.moving != name) {
            let _ = fs::remove_file(file.path());
        }
    }
}

struct Handle(*mut core::ffi::c_void);

impl Handle {
    fn new(raw: *mut core::ffi::c_void) -> Option<Self> {
        (!raw.is_null()).then_some(Self(raw))
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: The handle came from WinHTTP and is closed once.
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}

/// The connections, kept open from one picture to the next. They close
/// before the session they are of.
#[derive(Default)]
struct Web {
    open: Vec<(&'static str, Handle)>,
    session: Option<Handle>,
}

impl Web {
    /// The body of `https://host/path`, if it answers 200 with no more than
    /// `max` bytes.
    fn get(&mut self, host: &'static str, path: &str, max: usize) -> Result<Vec<u8>, String> {
        let fail = || format!("{host} is out of reach");
        // SAFETY: Plain WinHTTP calls on handles of our own; each buffer
        // outlives the call that fills it.
        unsafe {
            if self.session.is_none() {
                let session = Handle::new(WinHttpOpen(
                    w!("Norbanner Frames"),
                    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                    PCWSTR::null(),
                    PCWSTR::null(),
                    0,
                ))
                .ok_or_else(fail)?;
                WinHttpSetTimeouts(session.0, 10_000, 10_000, 15_000, 30_000)
                    .map_err(|_| fail())?;
                self.session = Some(session);
            }
            let session = self.session.as_ref().ok_or_else(fail)?.0;
            if !self.open.iter().any(|(name, _)| *name == host) {
                let name = HSTRING::from(host);
                let made = WinHttpConnect(session, &name, INTERNET_DEFAULT_HTTPS_PORT, 0);
                self.open.push((host, Handle::new(made).ok_or_else(fail)?));
            }
            let connection = (self.open.iter())
                .find(|(name, _)| *name == host)
                .ok_or_else(fail)?;
            let request = Handle::new(WinHttpOpenRequest(
                connection.1.0,
                w!("GET"),
                &HSTRING::from(path),
                PCWSTR::null(),
                PCWSTR::null(),
                std::ptr::null(),
                WINHTTP_FLAG_SECURE,
            ))
            .ok_or_else(fail)?;
            WinHttpSendRequest(request.0, None, None, 0, 0, 0).map_err(|_| fail())?;
            WinHttpReceiveResponse(request.0, std::ptr::null_mut()).map_err(|_| fail())?;
            let mut status = 0_u32;
            let mut size = size_of::<u32>() as u32;
            WinHttpQueryHeaders(
                request.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                PCWSTR::null(),
                Some((&raw mut status).cast()),
                &raw mut size,
                std::ptr::null_mut(),
            )
            .map_err(|_| fail())?;
            if status != 200 {
                return Err(format!("{host} answered {status}"));
            }
            let mut body = Vec::new();
            loop {
                let mut available = 0_u32;
                WinHttpQueryDataAvailable(request.0, &raw mut available).map_err(|_| fail())?;
                if available == 0 {
                    return Ok(body);
                }
                let start = body.len();
                if start + available as usize > max {
                    return Err(format!("{host} sent too much"));
                }
                body.resize(start + available as usize, 0);
                let mut read = 0_u32;
                WinHttpReadData(
                    request.0,
                    body[start..].as_mut_ptr().cast(),
                    available,
                    &raw mut read,
                )
                .map_err(|_| fail())?;
                body.truncate(start + read as usize);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_steam_says_is_understood() {
        let (a, b) = ("a".repeat(40) + ".png", "b".repeat(40) + ".png");
        let body = format!(
            r#"{{"response":{{"definitions":[
            {{"appid":7,"community_item_data":{{"item_name":"Orbit","item_title":"Órbita",
              "item_image_small":"{a}","item_image_large":"{b}"}}}},
            {{"appid":8,"community_item_data":{{"item_image_small":"../../x.png"}}}},
            {{"appid":9}}],"total_count":1585,"next_cursor":"Ao+/="}}}}"#
        );
        let lot = read(body.as_bytes(), None).unwrap_or_default();
        let item = Item {
            title: "Órbita".into(),
            app: 7,
            moving: a,
            still: b,
        };
        assert_eq!(lot.items, [item]);
        assert_eq!((lot.total, lot.next.as_deref()), (1585, Some("Ao+/=")));
        // The same place again: there are no more.
        let last = read(body.as_bytes(), Some("Ao+/=")).unwrap_or_default();
        assert_eq!(last.next, None);
        assert!(read(b"<html>", None).is_err());
        assert!(address(Some("Ao+/="), Lang::Es).ends_with("spanish&cursor=Ao%2B%2F%3D"));
    }

    #[test]
    fn only_a_picture_s_name_is_taken() {
        for odd in ["", ".png", "../a.png", "a.png"] {
            assert!(!sound(odd), "{odd}");
        }
        assert!(!sound(&("g".repeat(40) + ".png")));
        assert!(sound(&("0".repeat(40) + ".png")));
    }
}
