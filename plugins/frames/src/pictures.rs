//! The user's picture and the logo, to show the frames around them in the
//! panel. They are only read.

use std::path::{Path, PathBuf};

use windows::{
    Win32::{
        Foundation::{CloseHandle, GENERIC_READ, HANDLE, HLOCAL, LocalFree},
        Graphics::Imaging::{
            CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICBitmapFrameDecode,
            IWICImagingFactory, WICBitmapDitherTypeNone, WICBitmapInterpolationModeFant,
            WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand,
        },
        Security::{
            Authorization::ConvertSidToStringSidW, GetTokenInformation, TOKEN_QUERY, TOKEN_USER,
            TokenUser,
        },
        System::{
            Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
            Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW},
            Threading::{GetCurrentProcess, OpenProcessToken},
        },
        UI::Shell::SHCreateMemStream,
    },
    core::{HSTRING, PWSTR},
};

use crate::{bar::Spot, settings};

static NORBANNER: &[u8] = include_bytes!("../art/norbanner.png");

/// A square one, blue first and premultiplied.
pub struct Picture {
    pub side: u32,
    pub pixels: Vec<[u8; 4]>,
    /// Norbanner's own logo, which is not round: it goes on a tile.
    pub own: bool,
}

/// What is framed there, `side` pixels wide. None: the user has no picture.
pub fn of(spot: Spot, side: u32) -> Option<Picture> {
    let made = |pixels, own| Picture { side, pixels, own };
    match spot {
        Spot::Avatar => read(&user()?, side).map(|p| made(p, false)),
        Spot::Logo => settings::logo()
            .and_then(|path| read(&path, side))
            .map(|p| made(p, false))
            .or_else(|| square(Source::Bytes(NORBANNER), side).map(|p| made(p, true))),
    }
}

fn read(path: &Path, side: u32) -> Option<Vec<[u8; 4]>> {
    square(Source::File(path), side)
}

enum Source<'a> {
    File(&'a Path),
    Bytes(&'a [u8]),
}

/// The middle of the picture, as large as fits, `side` pixels wide.
fn square(source: Source, side: u32) -> Option<Vec<[u8; 4]>> {
    // SAFETY: Everything lives until the pixels are copied, into a place as
    // large as told.
    unsafe {
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let decoder = match source {
            Source::File(path) => factory.CreateDecoderFromFilename(
                &HSTRING::from(path),
                None,
                GENERIC_READ,
                WICDecodeMetadataCacheOnDemand,
            ),
            Source::Bytes(bytes) => factory.CreateDecoderFromStream(
                &SHCreateMemStream(Some(bytes))?,
                std::ptr::null(),
                WICDecodeMetadataCacheOnDemand,
            ),
        }
        .ok()?;
        let frame: IWICBitmapFrameDecode = decoder.GetFrame(0).ok()?;
        let (mut width, mut height) = (0, 0);
        frame.GetSize(&mut width, &mut height).ok()?;
        let least = width.min(height);
        if least == 0 || u64::from(width) * u64::from(height) > 80_000_000 {
            return None;
        }
        let scaled = |v: u32| (u64::from(v) * u64::from(side)).div_ceil(u64::from(least)) as u32;
        let (wide, high) = (scaled(width), scaled(height));
        let scaler = factory.CreateBitmapScaler().ok()?;
        scaler
            .Initialize(&frame, wide, high, WICBitmapInterpolationModeFant)
            .ok()?;
        let converter = factory.CreateFormatConverter().ok()?;
        converter
            .Initialize(
                &scaler,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )
            .ok()?;
        let part = windows::Win32::Graphics::Imaging::WICRect {
            X: ((wide - side) / 2) as i32,
            Y: ((high - side) / 2) as i32,
            Width: side as i32,
            Height: side as i32,
        };
        let mut pixels = vec![[0_u8; 4]; (side * side) as usize];
        converter
            .CopyPixels(&part, side * 4, pixels.as_flattened_mut())
            .ok()?;
        Some(pixels)
    }
}

/// The picture Norbanner shows as the user's: a `~/.face` one, or else the
/// one Windows has for the account.
fn user() -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("USERPROFILE")?);
    let face = [".face", ".face.png", ".face.jpg"].map(|name| home.join(name));
    if let Some(face) = face.into_iter().find(|path| path.is_file()) {
        return Some(face);
    }
    if let Some(sid) = sid() {
        if let Some(path) = registered(&sid) {
            return Some(path);
        }
        if let Some(public) = std::env::var_os("PUBLIC")
            && let Some(path) = largest(&PathBuf::from(public).join("AccountPictures").join(sid))
        {
            return Some(path);
        }
    }
    let own = PathBuf::from(std::env::var_os("APPDATA")?);
    largest(&own.join(r"Microsoft\Windows\AccountPictures"))
}

/// The account's identifier, by which Windows keeps its picture.
fn sid() -> Option<String> {
    // SAFETY: The token is closed and the text given back; the buffer is
    // aligned for what Windows writes in it.
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).ok()?;
        let mut buffer = [0_u64; 32];
        let mut length = 0;
        let read = GetTokenInformation(
            token,
            TokenUser,
            Some(buffer.as_mut_ptr().cast()),
            size_of_val(&buffer) as u32,
            &mut length,
        );
        let _ = CloseHandle(token);
        read.ok()?;
        let user = &*buffer.as_ptr().cast::<TOKEN_USER>();
        let mut text = PWSTR::null();
        ConvertSidToStringSidW(user.User.Sid, &mut text).ok()?;
        let sid = text.to_string().ok();
        LocalFree(Some(HLOCAL(text.0.cast())));
        sid
    }
}

fn registered(sid: &str) -> Option<PathBuf> {
    let key = HSTRING::from(format!(
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\AccountPicture\Users\{sid}"
    ));
    ["Image448", "Image424", "Image240", "Image1080", "Image192"]
        .into_iter()
        .find_map(|value| {
            let mut buffer = [0_u16; 1024];
            let mut size = size_of_val(&buffer) as u32;
            // SAFETY: The buffer and its size in bytes are valid.
            let read = unsafe {
                RegGetValueW(
                    HKEY_LOCAL_MACHINE,
                    &key,
                    &HSTRING::from(value),
                    RRF_RT_REG_SZ,
                    None,
                    Some(buffer.as_mut_ptr().cast()),
                    Some(&mut size),
                )
            };
            read.ok().ok()?;
            let length = buffer.iter().position(|&c| c == 0)?;
            let path = PathBuf::from(String::from_utf16_lossy(&buffer[..length]));
            path.is_file().then_some(path)
        })
}

fn largest(folder: &Path) -> Option<PathBuf> {
    let picture = |path: &Path| {
        let kind = path.extension().unwrap_or_default().to_ascii_lowercase();
        ["png", "jpg", "jpeg", "bmp"].iter().any(|k| kind == *k)
    };
    std::fs::read_dir(folder)
        .ok()?
        .filter_map(Result::ok)
        .filter(|file| picture(&file.path()))
        .max_by_key(|file| file.metadata().map_or(0, |m| m.len()))
        .map(|file| file.path())
}
