//! Drawn into memory, with nothing on the screen.

use std::{
    fs,
    path::Path,
    time::{Duration, Instant},
};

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
    film::Film,
    frames::{FRAMES, Frame, GROUPS, named, of},
    gpu::{Canvas, Gpu},
    living::{Life, Pose},
    painter::{Painter, Ring, What},
    panel::{Need, Panel, Trouble},
    pictures::Picture,
    settings::Settings,
    steam::{News, Steam},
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

/// How that one is after some time, if it is a living one.
fn posed(frame: usize, after: f64) -> Option<Pose> {
    let mut life = Life::new(FRAMES[frame].key)?;
    for _ in 0..(after * 30.0) as usize {
        life.go(1.0 / 30.0, None);
    }
    Some(life.pose())
}

/// Every ring, large and as in the bar: one that hides nothing of the
/// picture, perfectly round, inside its square, and that moves.
#[test]
fn every_frame_is_a_ring() -> Result<()> {
    let (gpu, mut painter) = easel()?;
    for side in [57_u32, 240] {
        for (frame, Frame { key, .. }) in FRAMES.iter().enumerate() {
            if FRAMES[frame].group.lives() {
                continue;
            }
            let ring = Ring {
                what: What::Own(frame),
                corner: (0.0, 0.0),
                side: side as f32,
                solid: 1.0,
                pose: None,
            };
            let mut before = Vec::new();
            for time in [6.0, 9.5, 3599.0] {
                let (whole, all) = drawn(&gpu, (side, side), |canvas| {
                    painter.draw(&gpu, canvas, std::slice::from_ref(&ring), time)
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

/// Every living one: there, around a picture that can still be seen, never
/// out of its square, and each time another way.
#[test]
fn every_living_one_is_there() -> Result<()> {
    let (gpu, mut painter) = easel()?;
    let side = 90_u32;
    let living = (0..FRAMES.len()).filter(|i| FRAMES[*i].group.lives());
    for frame in living {
        let key = FRAMES[frame].key;
        let mut before = Vec::new();
        for after in [0.0, 2.3, 6.1] {
            let ring = Ring {
                what: What::Own(frame),
                corner: (0.0, 0.0),
                side: side as f32,
                solid: 1.0,
                pose: posed(frame, after),
            };
            let (whole, all) = drawn(&gpu, (side, side), |canvas| {
                painter.draw(&gpu, canvas, std::slice::from_ref(&ring), 6.0)
            })?;
            let (mut there, mut over) = (0.0, 0.0);
            let middle = side as f32 / 2.0;
            for (i, pixel) in all.iter().enumerate() {
                let x = (i % whole.0 as usize) as f32 + 0.5 - AT.0 as f32 - middle;
                let y = (i / whole.0 as usize) as f32 + 0.5 - AT.1 as f32 - middle;
                let pixel = pixel.map(f32::from);
                assert!(pixel[..3].iter().all(|c| *c <= pixel[3] + 2.0), "{key}");
                let solid = pixel[3] / 255.0;
                if x.abs().max(y.abs()) > middle {
                    assert_eq!(solid, 0.0, "{key} goes out of its square");
                }
                there += solid;
                if x.hypot(y) < middle / 1.8 {
                    over += solid;
                }
            }
            let picture = std::f32::consts::PI * (middle / 1.8).powi(2);
            assert!(there > picture * 0.05, "{key} is not there");
            println!("{key} at {after}: {:.2} over the picture", over / picture);
            assert_ne!(all, before, "{key} does not move");
            before = all;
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
            what: What::Own(frame),
            corner: ((frame % 11) as f32 * side, (frame / 11) as f32 * side),
            side,
            solid: 1.0,
            pose: posed(frame, 2.0),
        })
        .collect();
    let (whole, all) = drawn(&gpu, (11 * 130, 6 * 130), |canvas| {
        painter.draw(&gpu, canvas, &rings, 6.0)
    })?;
    save("all", whole, &all)?;
    let row = |y: i32| ((y + AT.1) as u32 * whole.0) as usize;
    // Between two rows of rings: the living ones come first.
    assert!(all[row(390)..row(391)].iter().all(|p| p[3] == 0));
    let small: Vec<Ring> = (rings.iter().enumerate())
        .map(|(i, r)| Ring {
            corner: ((i % 11) as f32 * 57.0, (i / 11) as f32 * 57.0),
            side: 57.0,
            ..r.clone()
        })
        .collect();
    let (whole, all) = drawn(&gpu, (11 * 57, 6 * 57), |canvas| {
        painter.draw(&gpu, canvas, &small, 6.0)
    })?;
    save("small", whole, &all)?;
    // For the plugin's icon.
    let icon = Ring {
        what: What::Own(named("silk").context("no silk")?),
        corner: (0.0, 0.0),
        side: 336.0,
        solid: 1.0,
        pose: None,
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
    }
}

/// The living ones in two rows, each around somebody, for the README.
#[test]
#[ignore = "writes a picture; needs FRAMES_PICTURES"]
fn living_for_the_readme() -> Result<()> {
    let (gpu, mut painter) = easel()?;
    let side = 210.0;
    let living = (0..FRAMES.len()).filter(|i| FRAMES[*i].group.lives());
    let rings: Vec<Ring> = living
        .enumerate()
        .map(|(n, frame)| Ring {
            what: What::Own(frame),
            corner: if n < 7 {
                (n as f32 * side, 0.0)
            } else {
                ((n as f32 - 6.5) * side, side)
            },
            side,
            solid: 1.0,
            pose: posed(frame, [0.0, 7.1, 3.1, 4.4][n % 4]),
        })
        .collect();
    let (whole, mut all) = drawn(&gpu, (1470, 420), |canvas| {
        painter.draw(&gpu, canvas, &rings, 6.0)
    })?;
    let radius = side / 1.8 / 2.0;
    let picture = somebody((radius * 2.0) as u32);
    for ring in &rings {
        let (left, top) = (
            AT.0 as f32 + ring.corner.0 + side / 2.0 - radius,
            AT.1 as f32 + ring.corner.1 + side / 2.0 - radius,
        );
        for (i, under) in picture.pixels.iter().enumerate() {
            let (x, y) = (i as u32 % picture.side, i as u32 / picture.side);
            let far = (x as f32 + 0.5 - radius).hypot(y as f32 + 0.5 - radius);
            let round = (radius - far).clamp(0.0, 1.0);
            let at = (top as u32 + y) * whole.0 + left as u32 + x;
            let over = &mut all[at as usize];
            let left = round * (1.0 - f32::from(over[3]) / 255.0);
            for (o, u) in over.iter_mut().zip(under) {
                *o = (f32::from(*o) + f32::from(*u) * left).min(255.0) as u8;
            }
        }
    }
    save("living", whole, &all)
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
    let names = std::env::var("FRAMES_NAMES").unwrap_or_else(|_| "gold".into());
    let mut rings = Vec::new();
    for (line, name) in places.lines().zip(names.split(' ')) {
        let numbers: Vec<f32> = (line.split(' '))
            .map(str::parse)
            .collect::<Result<_, _>>()?;
        let &[x, y, side] = numbers.as_slice() else {
            anyhow::bail!("not a place: {line}");
        };
        let frame = named(name).context("no such frame")?;
        let what = What::Own(frame);
        let side = side * what.room();
        rings.push(Ring {
            what,
            corner: (x - side / 2.0, y - side / 2.0),
            side,
            solid: 1.0,
            pose: posed(frame, 2.0),
        });
    }
    let (whole, all) = drawn(&gpu, (1920, 1080), |canvas| {
        painter.draw(&gpu, canvas, &rings, 6.0)
    })?;
    save("framed-rings", whole, &all)
}

/// The panel with its frames over it.
fn panel_drawn(gpu: &Gpu, painter: &mut Painter, panel: &mut Panel, time: f32) -> Result<Drawing> {
    panel.live(1.0 / 30.0);
    let (whole, mut ground) = drawn(gpu, panel.size(), |canvas| panel.draw(gpu, canvas))?;
    let (_, rings) = drawn(gpu, panel.size(), |canvas| {
        painter.draw(gpu, canvas, &panel.rings(), time)
    })?;
    for (under, over) in ground.iter_mut().zip(&rings) {
        let left = 255 - u32::from(over[3]);
        for (u, o) in under.iter_mut().zip(over) {
            *u = (u32::from(*o) + u32::from(*u) * left / 255).min(255) as u8;
        }
    }
    Ok((whole, ground))
}

/// Steam's own, as the user sees them: the first page, a later one, and a
/// chosen one.
#[test]
#[ignore = "asks Steam"]
fn steam_s_are_drawn() -> Result<()> {
    // SAFETY: Plain call, for the pictures.
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let (gpu, mut painter) = easel()?;
    let steam = Steam::new();
    let mut panel = Panel::open(Settings::default(), Lang::Es, Theme::load(), 1.25);
    panel.picture = Some(somebody(256));
    panel.show_steam();
    for page in [0_usize, 5] {
        let from = Instant::now();
        while panel.at_page() < page {
            panel.turn(true);
            settle(&mut panel, &steam, &from)?;
        }
        settle(&mut panel, &steam, &from)?;
        println!("page {}: {:?}", page + 1, from.elapsed());
        assert_eq!(panel.rings().iter().filter(|r| r.what.square()).count(), 10);
        let (whole, all) = panel_drawn(&gpu, &mut painter, &mut panel, 6.0)?;
        save(&format!("steam-{page}"), whole, &all)?;
    }
    // The one that moves the most, of three.
    let mut best: Option<std::sync::Arc<Film>> = None;
    for n in 0..3 {
        panel.take(n);
        let item = panel.settings.steam().context("none is chosen")?.clone();
        steam.film(item.clone());
        let from = Instant::now();
        let film = loop {
            match steam.news() {
                Some(News::Film(name, film)) if name == item.moving => break film,
                _ => std::thread::sleep(Duration::from_millis(5)),
            }
            anyhow::ensure!(from.elapsed().as_secs() < 40, "it does not come");
        };
        let film = film.context("it is not a frame")?;
        println!(
            "{}: {} pictures in {:?}",
            item.title,
            film.pictures.len(),
            from.elapsed()
        );
        if best
            .as_ref()
            .is_none_or(|b| film.pictures.len() > b.pictures.len())
        {
            best = Some(film.clone());
            panel.film = Some(film);
            let (whole, all) = panel_drawn(&gpu, &mut painter, &mut panel, 6.0)?;
            save("steam-chosen", whole, &all)?;
        }
    }
    let film = best.context("none came")?;
    let what = What::Film(film);
    let side = (46.0 * what.room()) as u32;
    let texture = texture(&gpu, (side, side), false)?;
    let canvas = Canvas {
        texture: &texture,
        at: POINT::default(),
        size: (side, side),
    };
    let ring = Ring {
        what,
        corner: (0.0, 0.0),
        side: side as f32,
        solid: 1.0,
        pose: None,
    };
    painter.draw(&gpu, &canvas, std::slice::from_ref(&ring), 6.0)?;
    pixels(&gpu, &texture, (side, side))?;
    let from = Instant::now();
    for i in 0..200 {
        painter.draw(&gpu, &canvas, std::slice::from_ref(&ring), i as f32 / 30.0)?;
    }
    pixels(&gpu, &texture, (side, side))?;
    println!("each time: {:?}", from.elapsed() / 200);
    Ok(())
}

/// Until all the panel needs is here.
fn settle(panel: &mut Panel, steam: &Steam, from: &Instant) -> Result<()> {
    loop {
        for need in panel.needs() {
            match need {
                Need::Lot(next) => steam.lot(next, Lang::Es),
                Need::Stills(page, items) => steam.stills(page, items.into_iter()),
            }
        }
        while let Some(news) = steam.news() {
            match news {
                News::Lot(lot) => panel.lot(Some(lot.context("Steam did not answer")?)),
                News::Still(name, film) => panel.still(name, film),
                News::Film(..) => {}
            }
        }
        if panel.is_whole() {
            return Ok(());
        }
        anyhow::ensure!(from.elapsed().as_secs() < 40, "they do not come");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The panel, with each group, in several languages.
#[test]
fn the_panel_is_drawn() -> Result<()> {
    // SAFETY: Plain call, for the pictures.
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let (gpu, mut painter) = easel()?;
    let langs = [
        Lang::Es,
        Lang::Es,
        Lang::En,
        Lang::Fr,
        Lang::Pt,
        Lang::Zh,
        Lang::Ar,
        Lang::Hi,
    ];
    for ((n, group), lang) in GROUPS.into_iter().enumerate().zip(langs) {
        let mut settings = Settings::default();
        settings.put(of(group).nth(1));
        let mut panel = Panel::open(settings, lang, Theme::load(), 1.25);
        // The second one, as who has no picture sees it.
        panel.picture = (n != 3).then(|| somebody(256));
        panel.trouble = (n == 4).then_some(Trouble::Older);
        panel.arrange();
        let (whole, ground) = panel_drawn(&gpu, &mut painter, &mut panel, 6.0)?;
        assert!(!panel.stale);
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
    // Twice: at the beginning the graphics card is still half asleep.
    let all = || FRAMES.iter().enumerate();
    for (n, (frame, one)) in all().chain(all()).enumerate() {
        let what = What::Own(frame);
        let side = (38.0 * what.room()) as u32;
        let ring = Ring {
            what,
            corner: (0.0, 0.0),
            side: side as f32,
            solid: 1.0,
            pose: posed(frame, 2.0),
        };
        let texture = texture(&gpu, (side, side), false)?;
        let canvas = Canvas {
            texture: &texture,
            at: POINT::default(),
            size: (side, side),
        };
        painter.draw(&gpu, &canvas, std::slice::from_ref(&ring), 6.0)?;
        pixels(&gpu, &texture, (side, side))?;
        let from = Instant::now();
        for i in 0..200 {
            painter.draw(
                &gpu,
                &canvas,
                std::slice::from_ref(&ring),
                6.0 + i as f32 / 30.0,
            )?;
        }
        pixels(&gpu, &texture, (side, side))?;
        let each = from.elapsed().as_secs_f64() * 1000.0 / 200.0;
        if n >= FRAMES.len() {
            println!("{:12} {each:.3} ms", one.key);
        }
    }
    Ok(())
}
