//! Drawn into memory, with nothing on the screen.

use std::{fs, path::Path, time::Instant};

use anyhow::{Context, Result};
use windows::Win32::{
    Foundation::POINT,
    Graphics::{
        Direct3D11::{
            D3D11_BIND_RENDER_TARGET, D3D11_CPU_ACCESS_READ, D3D11_MAP_READ,
            D3D11_MAPPED_SUBRESOURCE, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT,
            D3D11_USAGE_STAGING, ID3D11Texture2D,
        },
        Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC},
    },
    System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx},
};

use crate::{
    bar::Spot,
    frames::{FRAMES, Frame, GROUPS, named, of},
    gpu::{Canvas, Gpu},
    painter::{Painter, ROOM, Ring},
    panel::{Panel, Trouble},
    pictures::{self, Picture},
    settings::Settings,
    theme::Theme,
    words::Lang,
};

/// Where the layer is inside of the texture, as Windows may put it.
const AT: (i32, i32) = (13, 7);

fn texture(gpu: &Gpu, (width, height): (u32, u32), read: bool) -> Result<ID3D11Texture2D> {
    let desc = D3D11_TEXTURE2D_DESC {
        Width: width,
        Height: height,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Usage: if read {
            D3D11_USAGE_STAGING
        } else {
            D3D11_USAGE_DEFAULT
        },
        BindFlags: if read {
            0
        } else {
            D3D11_BIND_RENDER_TARGET.0 as u32
        },
        CPUAccessFlags: if read {
            D3D11_CPU_ACCESS_READ.0 as u32
        } else {
            0
        },
        MiscFlags: 0,
    };
    let mut made = None;
    // SAFETY: A plain description and an out-pointer to a local.
    unsafe { gpu.d3d.CreateTexture2D(&desc, None, Some(&mut made))? };
    made.context("no texture")
}
/// The texture's pixels, blue first.
fn pixels(gpu: &Gpu, from: &ID3D11Texture2D, size: (u32, u32)) -> Result<Vec<[u8; 4]>> {
    let copy = texture(gpu, size, true)?;
    let mut all = Vec::with_capacity((size.0 * size.1) as usize);
    // SAFETY: Both are of this device and as large; the rows are read while
    // the copy is mapped.
    unsafe {
        gpu.ctx.CopyResource(&copy, from);
        let mut map = D3D11_MAPPED_SUBRESOURCE::default();
        gpu.ctx.Map(&copy, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
        for y in 0..size.1 {
            let row = map.pData.cast::<u8>().add((y * map.RowPitch) as usize);
            all.extend_from_slice(std::slice::from_raw_parts(row.cast(), size.0 as usize));
        }
        gpu.ctx.Unmap(&copy, 0);
    }
    Ok(all)
}

/// Saves the pixels for whoever wants to see them, in `FRAMES_PICTURES`:
/// raw, blue first, with the size in the name.
fn save(name: &str, (width, height): (u32, u32), all: &[[u8; 4]]) -> Result<()> {
    if let Some(folder) = std::env::var_os("FRAMES_PICTURES") {
        let file = Path::new(&folder).join(format!("{name}.{width}x{height}.bgra"));
        fs::write(file, all.as_flattened())?;
    }
    Ok(())
}

fn easel() -> Result<(Gpu, Painter)> {
    let gpu = Gpu::new()?;
    let painter = Painter::new(&gpu)?;
    Ok((gpu, painter))
}

/// As large as it says, and its pixels.
type Drawing = ((u32, u32), Vec<[u8; 4]>);

/// Draws in a layer `size` large inside of a larger texture.
fn drawn(
    gpu: &Gpu,
    size: (u32, u32),
    paint: impl FnOnce(&Canvas) -> Result<()>,
) -> Result<Drawing> {
    let whole = (size.0 + 30, size.1 + 20);
    let texture = texture(gpu, whole, false)?;
    paint(&Canvas {
        texture: &texture,
        at: POINT { x: AT.0, y: AT.1 },
        size,
    })?;
    Ok((whole, pixels(gpu, &texture, whole)?))
}

/// Every frame, large and as in the bar: a ring that hides nothing of the
/// picture, perfectly round, inside its square, and that moves.
#[test]
fn every_frame_is_a_ring() -> Result<()> {
    let (gpu, mut painter) = easel()?;
    for side in [57_u32, 240] {
        for (frame, Frame { key, .. }) in FRAMES.iter().enumerate() {
            let ring = Ring {
                frame,
                corner: (0.0, 0.0),
                side: side as f32,
                solid: 1.0,
            };
            let mut before = Vec::new();
            for time in [6.0, 9.5, 3599.0] {
                let (whole, all) = drawn(&gpu, (side, side), |canvas| {
                    painter.draw(&gpu, canvas, &[ring], time)
                })?;
                let mut covered = 0.0;
                let middle = side as f32 / 2.0;
                for (i, pixel) in all.iter().enumerate() {
                    let x = (i % whole.0 as usize) as f32 + 0.5 - AT.0 as f32 - middle;
                    let y = (i / whole.0 as usize) as f32 + 0.5 - AT.1 as f32 - middle;
                    let far = x.hypot(y) / middle * 1.5;
                    let pixel = pixel.map(f32::from);
                    assert!(pixel[..3].iter().all(|c| *c <= pixel[3] + 2.0), "{key}");
                    let solid = pixel[3] / 255.0;
                    if far < 0.80 {
                        assert!(solid < 0.35, "{key} hides the picture: {solid} at {far}");
                    } else if far > 1.5 {
                        assert_eq!(solid, 0.0, "{key} goes out of its square");
                    } else if far > 1.32 {
                        assert!(solid < 0.30, "{key} sticks out: {solid} at {far}");
                    } else if far > 1.0 {
                        covered += solid;
                    }
                }
                let ring = std::f32::consts::PI * (middle / 1.5).powi(2);
                assert!(covered > ring * 0.03, "{key} is not there");
                assert_ne!(all, before, "{key} does not move");
                before = all;
            }
        }
    }
    Ok(())
}

/// Drawn beside each other, each one stays in its place.
#[test]
fn many_are_drawn_at_once() -> Result<()> {
    let (gpu, mut painter) = easel()?;
    let side = 130.0;
    let rings: Vec<Ring> = (0..FRAMES.len())
        .map(|frame| Ring {
            frame,
            corner: ((frame % 11) as f32 * side, (frame / 11) as f32 * side),
            side,
            solid: 1.0,
        })
        .collect();
    let (whole, all) = drawn(&gpu, (11 * 130, 4 * 130), |canvas| {
        painter.draw(&gpu, canvas, &rings, 6.0)
    })?;
    save("all", whole, &all)?;
    let row = |y: i32| ((y + AT.1) as u32 * whole.0) as usize;
    assert!(all[row(130)..row(131)].iter().all(|p| p[3] == 0));
    let small: Vec<Ring> = (rings.iter())
        .map(|r| Ring {
            corner: ((r.frame % 11) as f32 * 57.0, (r.frame / 11) as f32 * 57.0),
            side: 57.0,
            ..*r
        })
        .collect();
    let (whole, all) = drawn(&gpu, (11 * 57, 4 * 57), |canvas| {
        painter.draw(&gpu, canvas, &small, 6.0)
    })?;
    save("small", whole, &all)?;
    // For the plugin's icon.
    let icon = Ring {
        frame: named("silk").context("no silk")?,
        corner: (0.0, 0.0),
        side: 336.0,
        solid: 1.0,
    };
    let (whole, all) = drawn(&gpu, (336, 336), |canvas| {
        painter.draw(&gpu, canvas, &[icon], 6.0)
    })?;
    save("icon", whole, &all)
}

/// Somebody, for the pictures of the README: nobody's own picture.
fn somebody(side: u32) -> Picture {
    let half = side as f32 / 2.0;
    let pixels = (0..side * side).map(|i| {
        let at = |v: u32| (v as f32 + 0.5 - half) / half;
        let (x, y) = (at(i % side), at(i / side));
        let head = x.hypot(y + 0.22) - 0.34;
        let body = (x / 1.25).hypot(y - 0.92) - 0.52;
        let ink = (0.5 - head.min(body) * half).clamp(0.0, 1.0);
        let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let down = (y + 1.0) / 2.0;
        let ground = [
            mix(196.0, 122.0, down),
            mix(142.0, 78.0, down),
            mix(122.0, 74.0, down),
        ];
        let [b, g, r] =
            [(0, 246.0), (1, 236.0), (2, 232.0)].map(|(c, light)| mix(ground[c], light, ink) as u8);
        [b, g, r, 255]
    });
    Picture {
        side,
        pixels: pixels.collect(),
        own: false,
    }
}

/// The rings around what `NORBANNER_PREVIEW`'s `framed_pictures` of the shell
/// says in `framed.txt`, to put over its picture of the bar.
#[test]
#[ignore = "writes a picture; needs FRAMES_PICTURES with framed.txt"]
fn around_the_bar() -> Result<()> {
    let Some(folder) = std::env::var_os("FRAMES_PICTURES") else {
        return Ok(());
    };
    let places = fs::read_to_string(Path::new(&folder).join("framed.txt"))?;
    let (gpu, mut painter) = easel()?;
    let names = std::env::var("FRAMES_NAMES").unwrap_or_else(|_| "gold comet".into());
    let mut rings = Vec::new();
    for (line, name) in places.lines().zip(names.split(' ')) {
        let numbers: Vec<f32> = (line.split(' '))
            .map(str::parse)
            .collect::<Result<_, _>>()?;
        let &[x, y, side] = numbers.as_slice() else {
            anyhow::bail!("not a place: {line}");
        };
        let side = side * ROOM;
        rings.push(Ring {
            frame: named(name).context("no such frame")?,
            corner: (x - side / 2.0, y - side / 2.0),
            side,
            solid: 1.0,
        });
    }
    let (whole, all) = drawn(&gpu, (1920, 1080), |canvas| {
        painter.draw(&gpu, canvas, &rings, 6.0)
    })?;
    save("framed-rings", whole, &all)
}

/// The panel, with each group, in several languages.
#[test]
fn the_panel_is_drawn() -> Result<()> {
    // SAFETY: Plain call, for the pictures.
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let (gpu, mut painter) = easel()?;
    let langs = [Lang::Es, Lang::En, Lang::Fr, Lang::Zh, Lang::Ar, Lang::Hi];
    for ((n, group), lang) in GROUPS.into_iter().enumerate().zip(langs) {
        let mut settings = Settings::default();
        settings.put(Spot::Avatar, of(group).nth(1));
        settings.put(Spot::Logo, named("comet"));
        let mut panel = Panel::open(settings, lang, Theme::load(), 1.25);
        let logo = pictures::of(Spot::Logo, 256);
        assert!(logo.is_some(), "there is always a logo");
        panel.pictures = [Some(somebody(256)), logo];
        if n == 1 {
            panel.spot = Spot::Logo;
        }
        panel.trouble = (n == 2).then_some(Trouble::Older);
        panel.arrange();
        let (whole, mut ground) = drawn(&gpu, panel.size(), |canvas| panel.draw(&gpu, canvas))?;
        assert!(!panel.stale);
        let (_, rings) = drawn(&gpu, panel.size(), |canvas| {
            painter.draw(&gpu, canvas, &panel.rings(), 6.0)
        })?;
        for (under, over) in ground.iter_mut().zip(&rings) {
            let left = 255 - u32::from(over[3]);
            for (u, o) in under.iter_mut().zip(over) {
                *u = (u32::from(*o) + u32::from(*u) * left / 255).min(255) as u8;
            }
        }
        assert!(ground.iter().filter(|p| p[3] > 200).count() > 200_000);
        save(&format!("panel-{n}"), whole, &ground)?;
    }
    Ok(())
}

/// How long each one takes, as in the bar: run it with `--ignored`.
#[test]
#[ignore = "a measure, not a check"]
fn how_long_they_take() -> Result<()> {
    let (gpu, mut painter) = easel()?;
    for (frame, one) in FRAMES.iter().enumerate() {
        let ring = Ring {
            frame,
            corner: (0.0, 0.0),
            side: 57.0,
            solid: 1.0,
        };
        let texture = texture(&gpu, (57, 57), false)?;
        let canvas = Canvas {
            texture: &texture,
            at: POINT::default(),
            size: (57, 57),
        };
        painter.draw(&gpu, &canvas, &[ring], 6.0)?;
        pixels(&gpu, &texture, (57, 57))?;
        let from = Instant::now();
        for i in 0..200 {
            painter.draw(&gpu, &canvas, &[ring], 6.0 + i as f32 / 30.0)?;
        }
        pixels(&gpu, &texture, (57, 57))?;
        let each = from.elapsed().as_secs_f64() * 1000.0 / 200.0;
        println!("{:12} {each:.3} ms", one.key);
    }
    Ok(())
}
