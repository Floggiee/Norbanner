//! Moving round frames for the user's picture in Norbanner's
//! bar: a plugin of Norbanner. Each frame is a small window over the bar,
//! see-through and out of the mouse's way.
//!
//! `norbanner-frames.exe` puts them; when it is already open, or it is its
//! first time, it opens the panel to choose them. Closing its window
//! (`WM_CLOSE`), as Norbanner does before it updates or removes a plugin,
//! takes them away.

#![windows_subsystem = "windows"]

mod app;
mod bar;
mod film;
mod frames;
mod gpu;
mod living;
mod marks;
mod painter;
mod panel;
mod paper;
mod pictures;
mod settings;
mod steam;
#[cfg(test)]
mod tests;
mod theme;
mod words;

use std::{fs, io::Write, path::PathBuf};

fn main() {
    if let Err(error) = app::run() {
        log(&format!("the frames cannot be here: {error:#}"));
        std::process::exit(1);
    }
}

/// Adds a line to `%LOCALAPPDATA%\Norbanner\frames.log`: only what goes
/// wrong.
fn log(line: &str) {
    let file = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default())
        .join("Norbanner")
        .join("frames.log");
    let long = fs::metadata(&file).is_ok_and(|m| m.len() > 128 * 1024);
    let opened = fs::OpenOptions::new()
        .create(true)
        .append(!long)
        .write(true)
        .truncate(long)
        .open(file);
    if let Ok(mut file) = opened {
        let _ = writeln!(file, "{line}");
    }
}
