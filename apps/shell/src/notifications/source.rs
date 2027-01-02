//! Read-only snapshots of the current user's Windows toast history.

use std::{
    ffi::{CString, c_char, c_int, c_void},
    path::{Path, PathBuf},
    ptr, slice,
    sync::mpsc::{self, RecvTimeoutError, Sender},
    thread,
    time::Duration,
};

use windows::{
    Data::Xml::Dom::{XmlDocument, XmlLoadSettings},
    Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize},
    core::HSTRING,
};

use super::{Key, Notification};

const SQLITE_OK: c_int = 0;
const SQLITE_BUSY: c_int = 5;
const SQLITE_LOCKED: c_int = 6;
const SQLITE_ROW: c_int = 100;
const SQLITE_DONE: c_int = 101;
const SQLITE_OPEN_READONLY: c_int = 1;
const QUERY: &std::ffi::CStr = c"
    SELECT n.Id, n.ArrivalTime, h.PrimaryId, n.Payload
    FROM Notification n
    JOIN NotificationHandler h ON h.RecordId = n.HandlerId
    WHERE n.Type = 'toast' AND length(n.Payload) <= 65536
    ORDER BY n.ArrivalTime DESC, n.Id DESC
    LIMIT 60
";

#[link(name = "winsqlite3")]
unsafe extern "C" {
    fn sqlite3_open_v2(
        name: *const c_char,
        db: *mut *mut c_void,
        flags: c_int,
        vfs: *const c_char,
    ) -> c_int;
    fn sqlite3_close(db: *mut c_void) -> c_int;
    fn sqlite3_busy_timeout(db: *mut c_void, ms: c_int) -> c_int;
    fn sqlite3_prepare_v2(
        db: *mut c_void,
        sql: *const c_char,
        length: c_int,
        stmt: *mut *mut c_void,
        tail: *mut *const c_char,
    ) -> c_int;
    fn sqlite3_finalize(stmt: *mut c_void) -> c_int;
    fn sqlite3_step(stmt: *mut c_void) -> c_int;
    fn sqlite3_column_int64(stmt: *mut c_void, col: c_int) -> i64;
    fn sqlite3_column_text(stmt: *mut c_void, col: c_int) -> *const u8;
    fn sqlite3_column_bytes(stmt: *mut c_void, col: c_int) -> c_int;
}

struct Database(*mut c_void);

impl Drop for Database {
    fn drop(&mut self) {
        // SAFETY: Owns this SQLite connection.
        unsafe { sqlite3_close(self.0) };
    }
}

struct Statement(*mut c_void);

impl Drop for Statement {
    fn drop(&mut self) {
        // SAFETY: Owns this prepared statement. It drops before the database.
        unsafe { sqlite3_finalize(self.0) };
    }
}

impl Statement {
    fn text(&self, column: c_int) -> String {
        // SAFETY: The current row's text is valid until the next step. Copy it
        // now, using SQLite's byte count to preserve embedded NULs.
        unsafe {
            let data = sqlite3_column_text(self.0, column);
            if data.is_null() {
                return String::new();
            }
            let len = sqlite3_column_bytes(self.0, column) as usize;
            String::from_utf8_lossy(slice::from_raw_parts(data, len)).into_owned()
        }
    }
}

#[derive(PartialEq, Eq)]
struct Row {
    key: Key,
    app: String,
    xml: String,
}

enum ReadResult {
    Rows(Vec<Row>),
    Busy,
    Unavailable,
}

fn db_stamp(path: &Path) -> Option<[(Option<std::time::SystemTime>, u64); 2]> {
    let wal = PathBuf::from(format!("{}-wal", path.display()));
    let stat = |p: &Path| {
        let meta = std::fs::metadata(p).ok()?;
        Some((meta.modified().ok(), meta.len()))
    };
    let main = stat(path)?;
    let wal = stat(&wal).unwrap_or((None, 0));
    Some([main, wal])
}

fn read(path: &Path) -> ReadResult {
    let Some(name) = path.to_str().and_then(|s| CString::new(s).ok()) else {
        return ReadResult::Unavailable;
    };
    let mut raw = ptr::null_mut();
    // SAFETY: SQLite receives a NUL-terminated UTF-8 path and valid output
    // pointers. The query owns no external data, and the connection is read-only.
    unsafe {
        let status = sqlite3_open_v2(name.as_ptr(), &mut raw, SQLITE_OPEN_READONLY, ptr::null());
        let db = Database(raw);
        if status != SQLITE_OK {
            return if status == SQLITE_BUSY || status == SQLITE_LOCKED {
                ReadResult::Busy
            } else {
                ReadResult::Unavailable
            };
        }
        let _ = sqlite3_busy_timeout(db.0, 200);
        let mut stmt = ptr::null_mut();
        let prep = sqlite3_prepare_v2(db.0, QUERY.as_ptr(), -1, &mut stmt, ptr::null_mut());
        if prep != SQLITE_OK {
            return if prep == SQLITE_BUSY || prep == SQLITE_LOCKED {
                ReadResult::Busy
            } else {
                ReadResult::Unavailable
            };
        }
        let stmt = Statement(stmt);
        let mut rows = Vec::new();
        loop {
            match sqlite3_step(stmt.0) {
                SQLITE_ROW => rows.push(Row {
                    key: Key {
                        arrival: sqlite3_column_int64(stmt.0, 1),
                        id: sqlite3_column_int64(stmt.0, 0),
                    },
                    app: stmt.text(2),
                    xml: stmt.text(3),
                }),
                SQLITE_DONE => return ReadResult::Rows(rows),
                SQLITE_BUSY | SQLITE_LOCKED => return ReadResult::Busy,
                _ => return ReadResult::Unavailable,
            }
        }
    }
}

fn parse(row: &Row, options: &XmlLoadSettings) -> windows::core::Result<Option<Notification>> {
    let doc = XmlDocument::new()?;
    doc.LoadXmlWithSettings(&HSTRING::from(&row.xml), options)?;
    // Only the toast body was clicked. Ignore action buttons and reply fields.
    let attribute = |name: &str| {
        doc.SelectSingleNode(&HSTRING::from(format!("/toast/@{name}")))
            .ok()?
            .InnerText()
            .ok()
            .map(|value| value.to_string())
    };
    let activation = attribute("launch").and_then(|launch| {
        super::Activation::new(&row.app, attribute("activationType").as_deref(), launch)
    });
    let nodes = doc.SelectNodes(&HSTRING::from("/toast/visual/binding/text"))?;
    let mut text = nodes.into_iter().filter_map(|node| {
        let value = node.InnerText().ok()?.to_string();
        let value = value.trim();
        (!value.is_empty()).then(|| value.chars().take(500).collect::<String>())
    });
    let title = text.next().or_else(|| {
        let header = doc.SelectSingleNode(&HSTRING::from("/toast/header")).ok()?;
        let title = header
            .Attributes()
            .ok()?
            .GetNamedItem(&HSTRING::from("title"))
            .ok()?;
        Some(
            title
                .InnerText()
                .ok()?
                .to_string()
                .chars()
                .take(500)
                .collect(),
        )
    });
    Ok(title
        .filter(|title| !title.is_empty())
        .map(|title| Notification {
            key: row.key,
            activation,
            app: row.app.clone(),
            title,
            body: text.take(4).collect::<Vec<_>>().join("\n"),
        }))
}

/// Dropping the sender stops the worker and releases the database.
pub(crate) fn watch(
    send: impl Fn(Option<Vec<Notification>>) + Send + 'static,
) -> Option<Sender<()>> {
    let path = PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
        .join(r"Microsoft\Windows\Notifications\wpndatabase.db");
    let (stop, receiver) = mpsc::channel();
    thread::Builder::new()
        .name("notifications".into())
        .spawn(move || {
            // SAFETY: COM is initialized and balanced on this worker thread.
            if unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_err() {
                send(None);
                return;
            }
            if let Ok(options) = XmlLoadSettings::new().and_then(|options| {
                options.SetProhibitDtd(true)?;
                Ok(options)
            }) {
                let mut previous: Option<Vec<Row>> = None;
                let mut last_stamp = None;
                let mut parsed_cache: std::collections::HashMap<Key, (String, Option<Notification>)> =
                    std::collections::HashMap::new();
                let mut failed = false;
                loop {
                    let stamp = db_stamp(&path);
                    let need_read = failed || previous.is_none() || stamp != last_stamp;
                    if need_read {
                        match read(&path) {
                            ReadResult::Rows(rows) => {
                                last_stamp = stamp;
                                if failed || previous.as_ref() != Some(&rows) {
                                    let mut next_cache =
                                        std::collections::HashMap::with_capacity(rows.len());
                                    let mut entries = Vec::with_capacity(rows.len());
                                    for row in &rows {
                                        let cached = parsed_cache
                                            .get(&row.key)
                                            .filter(|(xml, _)| xml == &row.xml)
                                            .map(|(_, entry)| entry.clone());
                                        let entry = match cached {
                                            Some(entry) => entry,
                                            None => parse(row, &options).ok().flatten(),
                                        };
                                        if let Some(n) = &entry {
                                            entries.push(n.clone());
                                        }
                                        next_cache.insert(row.key, (row.xml.clone(), entry));
                                    }
                                    parsed_cache = next_cache;
                                    send(Some(entries));
                                    previous = Some(rows);
                                }
                                failed = false;
                            }
                            ReadResult::Busy => {
                                // Transient SQLite write lock from WpnUserService:
                                // retry on next tick without flapping native toasts.
                            }
                            ReadResult::Unavailable => {
                                last_stamp = None;
                                if !failed {
                                    send(None);
                                    failed = true;
                                }
                            }
                        }
                    }
                    if receiver.recv_timeout(Duration::from_millis(750))
                        != Err(RecvTimeoutError::Timeout)
                    {
                        break;
                    }
                }
            } else {
                send(None);
            }
            unsafe { CoUninitialize() };
        })
        .ok()?;
    Some(stop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_visual_text_without_using_action_labels() -> anyhow::Result<()> {
        // SAFETY: Initializes COM for this test thread only.
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()? };
        let result = (|| {
            let options = XmlLoadSettings::new()?;
            options.SetProhibitDtd(true)?;
            parse(&Row {
                key: Key::default(),
                app: "Example.App".into(),
                xml: r#"<toast launch="page=7&amp;item=2"><visual><binding template="ToastGeneric">
                    <text>Tea &amp; coffee</text><text>First line</text><text>Second line</text>
                    </binding></visual><actions><action content="Reply" arguments="open"/></actions></toast>"#.into(),
            }, &options)
        })();
        // SAFETY: Balances the call above after all WinRT objects drop.
        unsafe { CoUninitialize() };
        let notification = result?.ok_or_else(|| anyhow::anyhow!("expected a toast"))?;
        assert_eq!(
            notification.activation,
            super::super::Activation::new("Example.App", None, "page=7&item=2".into())
        );
        assert_eq!(
            (notification.title.as_str(), notification.body.as_str()),
            ("Tea & coffee", "First line\nSecond line")
        );
        Ok(())
    }

    #[test]
    #[ignore = "requires a Windows user session with a notification database"]
    fn reads_the_windows_database_without_exposing_its_contents() {
        let path = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default())
            .join(r"Microsoft\Windows\Notifications\wpndatabase.db");
        assert!(matches!(read(&path), ReadResult::Rows(_)));
    }
}
