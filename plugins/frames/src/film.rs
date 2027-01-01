//! A frame that comes as a picture: a PNG, which may move (APNG).

use std::io::Cursor;

use anyhow::{Context, Result, ensure};
use png::{BlendOp, ColorType, Decoder, DisposeOp, Transformations};

/// The most pictures one keeps, and the largest it may come.
const MOST: usize = 160;
const LARGEST: u32 = 1024;
/// As wide as they are kept: enough for the panel's large one.
pub const KEPT: u32 = 168;

/// Square pictures one after another, blue first and premultiplied.
pub struct Film {
    pub side: u32,
    pub pictures: Vec<Vec<[u8; 4]>>,
    /// When each one ends, in seconds from the start.
    ends: Vec<f64>,
}

impl Film {
    /// From a PNG, no wider than `side`.
    pub fn read(bytes: &[u8], side: u32) -> Result<Self> {
        let mut decoder = Decoder::new_with_limits(
            Cursor::new(bytes),
            png::Limits {
                bytes: 64 * 1024 * 1024,
            },
        );
        decoder.set_transformations(Transformations::normalize_to_color8());
        let mut reader = decoder.read_info()?;
        let (wide, high) = (reader.info().width, reader.info().height);
        ensure!(wide == high && (8..=LARGEST).contains(&wide), "not square");
        let side = side.min(wide);
        let moves = reader.info().animation_control().map(|a| a.num_frames);
        let count = moves.unwrap_or(1).max(1) as usize;
        // A very long one goes with fewer pictures, each for longer.
        let every = count.div_ceil(MOST);
        let mut buffer = vec![0; reader.output_buffer_size().context("too large")?];
        let mut whole = vec![[0_u8; 4]; (wide * high) as usize];
        let (mut pictures, mut ends) = (Vec::new(), Vec::new());
        let (mut time, mut n) = (0.0, 0);
        while n < count {
            let told = reader.next_frame(&mut buffer)?;
            let control = reader.info().frame_control().copied();
            // What those who cannot move it show is not part of it.
            if moves.is_some() && control.is_none() {
                continue;
            }
            let (x, y) = control.map_or((0, 0), |c| (c.x_offset, c.y_offset));
            let (w, h) = (told.width, told.height);
            ensure!(x + w <= wide && y + h <= high, "out of its square");
            let blend = control.map_or(BlendOp::Source, |c| c.blend_op);
            let dispose = control.map_or(DisposeOp::None, |c| c.dispose_op);
            let before = (dispose == DisposeOp::Previous).then(|| whole.clone());
            let each = told.color_type.samples();
            for row in 0..h {
                let line = &buffer[row as usize * told.line_size..][..w as usize * each];
                let to = ((y + row) * wide + x) as usize;
                for (from, to) in line.chunks_exact(each).zip(&mut whole[to..]) {
                    let new = ready(from, told.color_type);
                    *to = if blend == BlendOp::Over {
                        over(new, *to)
                    } else {
                        new
                    };
                }
            }
            if n % every == 0 {
                pictures.push(smaller(&whole, wide, side));
                ends.push(0.0);
            }
            time += control.map_or(1.0, |c| {
                let parts = if c.delay_den == 0 { 100 } else { c.delay_den };
                // One of no time at all would be as fast as it can.
                (f64::from(c.delay_num) / f64::from(parts)).max(0.01)
            });
            if let Some(end) = ends.last_mut() {
                *end = time;
            }
            match (before, dispose) {
                (Some(before), _) => whole = before,
                (None, DisposeOp::Background) => {
                    for row in y..y + h {
                        whole[(row * wide + x) as usize..][..w as usize].fill([0; 4]);
                    }
                }
                _ => {}
            }
            n += 1;
        }
        Ok(Self {
            side,
            pictures,
            ends,
        })
    }

    /// Which picture shows at that time, in seconds: it goes round and round.
    pub fn at(&self, time: f32) -> usize {
        let long = self.ends.last().copied().unwrap_or(1.0);
        let time = f64::from(time).rem_euclid(long);
        let after = self.ends.partition_point(|end| *end <= time);
        after.min(self.pictures.len() - 1)
    }
}

/// As the graphics card wants it.
fn ready(from: &[u8], kind: ColorType) -> [u8; 4] {
    let [r, g, b, a] = match (kind, from) {
        (ColorType::Grayscale, &[v]) => [v, v, v, 255],
        (ColorType::GrayscaleAlpha, &[v, a]) => [v, v, v, a],
        (ColorType::Rgb, &[r, g, b]) => [r, g, b, 255],
        (_, &[r, g, b, a]) => [r, g, b, a],
        _ => [0; 4],
    };
    let by = |v: u8| ((u32::from(v) * u32::from(a) + 127) / 255) as u8;
    [by(b), by(g), by(r), a]
}

fn over(new: [u8; 4], old: [u8; 4]) -> [u8; 4] {
    let left = 255 - u32::from(new[3]);
    std::array::from_fn(|i| {
        (u32::from(new[i]) + (u32::from(old[i]) * left + 127) / 255).min(255) as u8
    })
}

/// The same, `side` wide: each pixel is all that is under it.
fn smaller(from: &[[u8; 4]], wide: u32, side: u32) -> Vec<[u8; 4]> {
    if side == wide {
        return from.to_vec();
    }
    let step = wide as f32 / side as f32;
    // For each new place, the old ones under it and how much of each.
    let parts: Vec<Vec<(usize, f32)>> = (0..side)
        .map(|i| {
            let (a, b) = (i as f32 * step, (i + 1) as f32 * step);
            (a as u32..(b.ceil() as u32).min(wide))
                .map(|k| {
                    let part = b.min((k + 1) as f32) - a.max(k as f32);
                    (k as usize, part / step)
                })
                .collect()
        })
        .collect();
    let mut to = Vec::with_capacity((side * side) as usize);
    for rows in &parts {
        for columns in &parts {
            let mut sum = [0.5_f32; 4];
            for (y, high) in rows {
                for (x, long) in columns {
                    let pixel = from[y * wide as usize + x];
                    for (s, v) in sum.iter_mut().zip(pixel) {
                        *s += f32::from(v) * high * long;
                    }
                }
            }
            to.push(sum.map(|v| v as u8));
        }
    }
    to
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A moving one: a red square, then blue only at its corner.
    pub fn moving() -> Result<Vec<u8>> {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, 32, 32);
        encoder.set_color(ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_animated(2, 0)?;
        encoder.set_frame_delay(1, 10)?;
        let mut writer = encoder.write_header()?;
        writer.write_image_data(&[255, 0, 0, 255].repeat(32 * 32))?;
        writer.set_frame_dimension(8, 8)?;
        writer.set_blend_op(BlendOp::Over)?;
        writer.write_image_data(&[0, 0, 255, 128].repeat(8 * 8))?;
        writer.finish()?;
        Ok(bytes)
    }

    #[test]
    fn a_moving_one_is_put_together() -> Result<()> {
        let film = Film::read(&moving()?, 16)?;
        assert_eq!((film.side, film.pictures.len()), (16, 2));
        assert_eq!(film.pictures[0][0], [0, 0, 255, 255]);
        // Half blue over the red of before, and the rest as it was.
        assert_eq!(film.pictures[1][0], [128, 0, 127, 255]);
        assert_eq!(film.pictures[1][255], [0, 0, 255, 255]);
        assert_eq!([0.0, 0.05, 0.15, 0.25].map(|t| film.at(t)), [0, 0, 1, 0]);
        Ok(())
    }

    #[test]
    fn what_is_not_a_picture_is_refused() {
        assert!(Film::read(b"<html>", 16).is_err());
        assert!(moving().is_ok_and(|all| Film::read(&all[..all.len() / 2], 16).is_err()));
    }
}
