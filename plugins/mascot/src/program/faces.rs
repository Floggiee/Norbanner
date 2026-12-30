//! Everybody's face, for the panel to choose from: painted once into
//! memory, when it is first needed.

use anyhow::{Context, Result};
use norbanner_mascot::{Cast, Mascot};
use windows::Win32::{
    Foundation::POINT,
    Graphics::{
        Direct3D11::{
            D3D11_BIND_RENDER_TARGET, D3D11_CPU_ACCESS_READ, D3D11_MAP_READ,
            D3D11_MAPPED_SUBRESOURCE, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT,
            D3D11_USAGE_STAGING,
        },
        Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC},
    },
};

use super::{
    gpu::{Canvas, Gpu},
    puppet::{Pipeline, Place},
    settings::Settings,
};

/// Square pictures, blue first and premultiplied, in the order of
/// [`Cast::CHOICES`].
#[derive(Default)]
pub struct Faces {
    pub side: u32,
    pub all: Vec<Vec<[u8; 4]>>,
}

impl Faces {
    pub fn paint(gpu: &Gpu, pipeline: &Pipeline, settings: &Settings, side: u32) -> Result<Self> {
        let many = Cast::CHOICES.len() as u32;
        let make = |read: bool| {
            let (usage, bind, cpu) = if read {
                (D3D11_USAGE_STAGING, 0, D3D11_CPU_ACCESS_READ.0 as u32)
            } else {
                (D3D11_USAGE_DEFAULT, D3D11_BIND_RENDER_TARGET.0 as u32, 0)
            };
            let desc = D3D11_TEXTURE2D_DESC {
                Width: side * many,
                Height: side,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                Usage: usage,
                BindFlags: bind,
                CPUAccessFlags: cpu,
                MiscFlags: 0,
            };
            let mut made = None;
            // SAFETY: A plain description and an out-pointer to a local.
            unsafe { gpu.d3d.CreateTexture2D(&desc, None, Some(&mut made))? };
            made.context("no texture for the faces")
        };
        let (texture, copy) = (make(false)?, make(true)?);
        for (n, cast) in Cast::CHOICES.into_iter().enumerate() {
            let one = Settings {
                character: cast.key().into(),
                ..settings.clone()
            };
            let mut her = Mascot::new(1);
            her.cast = cast;
            pipeline.dye(one.dyes());
            let canvas = Canvas {
                texture: &texture,
                at: POINT {
                    x: (n as u32 * side) as i32,
                    y: 0,
                },
                size: (side, side),
            };
            if n == 0 {
                let whole = Canvas {
                    size: (side * many, side),
                    ..canvas
                };
                whole.target(gpu)?;
            }
            // Her hair fills it: some of it is cut.
            let unit = side as f32 / 372.0 * cast.close() as f32;
            let place = Place {
                scale: unit,
                offset: (
                    canvas.at.x as f32 + side as f32 / 2.0 - 330.0 * unit,
                    side as f32 / 2.0 - (if cast.dressed() { 256.0 } else { 226.0 }) * unit,
                ),
                hard: true,
            };
            pipeline.over(
                gpu,
                &canvas,
                &her.bust(one.outfit(), one.accessory()),
                place,
            )?;
        }
        pipeline.dye(settings.dyes());
        let mut all = vec![Vec::with_capacity((side * side) as usize); Cast::CHOICES.len()];
        // SAFETY: Both are of this device and as large; the rows are read
        // while the copy is mapped.
        unsafe {
            gpu.ctx.CopyResource(&copy, &texture);
            let mut map = D3D11_MAPPED_SUBRESOURCE::default();
            gpu.ctx.Map(&copy, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
            let side = side as usize;
            for y in 0..side {
                let row = map.pData.cast::<u8>().add(y * map.RowPitch as usize);
                let row = std::slice::from_raw_parts(row.cast::<[u8; 4]>(), side * all.len());
                for (one, part) in all.iter_mut().zip(row.chunks_exact(side)) {
                    one.extend_from_slice(part);
                }
            }
            gpu.ctx.Unmap(&copy, 0);
        }
        Ok(Self { side, all })
    }
}
