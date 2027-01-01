//! Draws the frames with the graphics card.

use std::sync::{Arc, Weak};

use anyhow::{Context, Result};
use windows::Win32::Graphics::{
    Direct3D::{D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST, D3D11_SRV_DIMENSION_TEXTURE2DARRAY},
    Direct3D11::*,
    Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_R16G16_UNORM, DXGI_SAMPLE_DESC},
};

use crate::{
    film::Film,
    frames::FRAMES,
    gpu::{Canvas, Gpu},
    living::Pose,
};

static CORNERS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/vs.cso"));

static PICTURES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/steam.cso"));

/// The side of a frame's square, for a picture 1 wide.
pub const ROOM: f32 = 1.5;
/// The same for the living ones, which go further out.
pub const LIVING_ROOM: f32 = 1.8;
/// The same for Steam's: a picture of 184 in a frame of 224.
pub const STEAM_ROOM: f32 = 224.0 / 184.0;
/// How many looks for each pixel of a living one, across and down.
const LOOKS: i32 = 2;
/// The noise all of them are made with is this wide and high.
const NOISE: usize = 256;

/// As `cbuffer Place` in `common.hlsl` and in `living/common.hlsl`.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Place {
    corner: [f32; 2],
    side: f32,
    time: f32,
    solid: f32,
    slice: f32,
    /// Always nought.
    zero: i32,
    /// For the living ones: how many looks for each pixel, across and down,
    /// and how they are.
    looks: i32,
    k: [f32; 16],
}

/// A frame to draw.
#[derive(Clone)]
pub enum What {
    /// Which of [`FRAMES`]: around a round picture.
    Own(usize),
    /// One of Steam's: around a square picture.
    Film(Arc<Film>),
}

impl PartialEq for What {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Own(a), Self::Own(b)) => a == b,
            (Self::Film(a), Self::Film(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl What {
    /// The side of its square, for a picture 1 wide.
    pub fn room(&self) -> f32 {
        match self {
            Self::Own(frame) if FRAMES[*frame].group.lives() => LIVING_ROOM,
            Self::Own(_) => ROOM,
            Self::Film(_) => STEAM_ROOM,
        }
    }

    pub fn square(&self) -> bool {
        matches!(self, Self::Film(_))
    }

    /// What of the time changes how it looks.
    pub fn moment(&self, time: f32) -> f32 {
        match self {
            Self::Own(_) => time,
            Self::Film(film) => film.at(time) as f32,
        }
    }
}

/// One to draw.
#[derive(Clone)]
pub struct Ring {
    pub what: What,
    /// Its square's corner in the layer and its side, in pixels.
    pub corner: (f32, f32),
    pub side: f32,
    pub solid: f32,
    /// How it is, when it lives.
    pub pose: Option<Pose>,
}

pub struct Painter {
    corners: ID3D11VertexShader,
    shaders: Vec<Option<ID3D11PixelShader>>,
    pictures: ID3D11PixelShader,
    /// Those in the graphics card, while somebody has them.
    films: Vec<(Weak<Film>, ID3D11ShaderResourceView)>,
    clean: ID3D11SamplerState,
    place: ID3D11Buffer,
    noise: ID3D11ShaderResourceView,
    smooth: ID3D11SamplerState,
    flat: ID3D11RasterizerState,
}

/// The same numbers every time.
fn noise() -> Vec<[u16; 2]> {
    let mut seed = 7_u32;
    let values: Vec<u16> = (0..NOISE * NOISE)
        .map(|_| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (((seed >> 8) % 65521) as f32 / 65521.0 * 65535.0) as u16
        })
        .collect();
    let at = |x: usize, y: usize| values[(y % NOISE) * NOISE + x % NOISE];
    // The second is the next slice of a noise with three sides.
    (0..NOISE * NOISE)
        .map(|i| (i % NOISE, i / NOISE))
        .map(|(x, y)| [at(x, y), at(x + 37, y + 239)])
        .collect()
}

/// All its pictures, each also smaller and smaller, for the bar.
fn film_view(gpu: &Gpu, film: &Film) -> Result<ID3D11ShaderResourceView> {
    let (mut texture, mut view) = (None, None);
    let count = film.pictures.len() as u32;
    // SAFETY: Plain creation on our own device; each picture is as large as
    // told.
    unsafe {
        gpu.d3d.CreateTexture2D(
            &D3D11_TEXTURE2D_DESC {
                Width: film.side,
                Height: film.side,
                MipLevels: 0,
                ArraySize: count,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32,
                MiscFlags: D3D11_RESOURCE_MISC_GENERATE_MIPS.0 as u32,
                ..Default::default()
            },
            None,
            Some(&mut texture),
        )?;
        let texture = texture.context("no room for the frame")?;
        let levels = film.side.ilog2() + 1;
        for (i, picture) in film.pictures.iter().enumerate() {
            let (at, line) = (i as u32 * levels, film.side * 4);
            (gpu.ctx).UpdateSubresource(&texture, at, None, picture.as_ptr().cast(), line, 0);
        }
        gpu.d3d.CreateShaderResourceView(
            &texture,
            Some(&D3D11_SHADER_RESOURCE_VIEW_DESC {
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                ViewDimension: D3D11_SRV_DIMENSION_TEXTURE2DARRAY,
                Anonymous: D3D11_SHADER_RESOURCE_VIEW_DESC_0 {
                    Texture2DArray: D3D11_TEX2D_ARRAY_SRV {
                        MostDetailedMip: 0,
                        MipLevels: u32::MAX,
                        FirstArraySlice: 0,
                        ArraySize: count,
                    },
                },
            }),
            Some(&mut view),
        )?;
        let view = view.context("no view of the frame")?;
        gpu.ctx.GenerateMips(&view);
        Ok(view)
    }
}

impl Painter {
    pub fn new(gpu: &Gpu) -> Result<Self> {
        let noise = noise();
        let (mut corners, mut place, mut texture) = (None, None, None);
        let (mut view, mut smooth, mut flat) = (None, None, None);
        let (mut clean, mut pictures) = (None, None);
        // SAFETY: Plain creation on our own device; what is described
        // outlives the calls.
        unsafe {
            gpu.d3d
                .CreateVertexShader(CORNERS, None, Some(&mut corners))?;
            gpu.d3d.CreateBuffer(
                &D3D11_BUFFER_DESC {
                    ByteWidth: size_of::<Place>() as u32,
                    Usage: D3D11_USAGE_DEFAULT,
                    BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                    ..Default::default()
                },
                None,
                Some(&mut place),
            )?;
            gpu.d3d.CreateTexture2D(
                &D3D11_TEXTURE2D_DESC {
                    Width: NOISE as u32,
                    Height: NOISE as u32,
                    MipLevels: 1,
                    ArraySize: 1,
                    Format: DXGI_FORMAT_R16G16_UNORM,
                    SampleDesc: DXGI_SAMPLE_DESC {
                        Count: 1,
                        Quality: 0,
                    },
                    Usage: D3D11_USAGE_IMMUTABLE,
                    BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                    ..Default::default()
                },
                Some(&D3D11_SUBRESOURCE_DATA {
                    pSysMem: noise.as_ptr().cast(),
                    SysMemPitch: (NOISE * 4) as u32,
                    SysMemSlicePitch: 0,
                }),
                Some(&mut texture),
            )?;
            let texture = texture.context("no noise")?;
            gpu.d3d
                .CreateShaderResourceView(&texture, None, Some(&mut view))?;
            gpu.d3d.CreateSamplerState(
                &D3D11_SAMPLER_DESC {
                    Filter: D3D11_FILTER_MIN_MAG_LINEAR_MIP_POINT,
                    AddressU: D3D11_TEXTURE_ADDRESS_WRAP,
                    AddressV: D3D11_TEXTURE_ADDRESS_WRAP,
                    AddressW: D3D11_TEXTURE_ADDRESS_WRAP,
                    MaxLOD: f32::MAX,
                    ..Default::default()
                },
                Some(&mut smooth),
            )?;
            gpu.d3d.CreateSamplerState(
                &D3D11_SAMPLER_DESC {
                    Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
                    AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
                    AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
                    AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
                    MaxLOD: f32::MAX,
                    ..Default::default()
                },
                Some(&mut clean),
            )?;
            gpu.d3d
                .CreatePixelShader(PICTURES, None, Some(&mut pictures))?;
            gpu.d3d.CreateRasterizerState(
                &D3D11_RASTERIZER_DESC {
                    FillMode: D3D11_FILL_SOLID,
                    CullMode: D3D11_CULL_NONE,
                    ScissorEnable: true.into(),
                    ..Default::default()
                },
                Some(&mut flat),
            )?;
        }
        Ok(Self {
            corners: corners.context("no vertex shader")?,
            shaders: vec![None; FRAMES.len()],
            pictures: pictures.context("no pixel shader")?,
            films: Vec::new(),
            clean: clean.context("no sampler")?,
            place: place.context("no buffer")?,
            noise: view.context("no view of the noise")?,
            smooth: smooth.context("no sampler")?,
            flat: flat.context("no rasterizer")?,
        })
    }

    /// Its pictures in the graphics card.
    fn film(&mut self, gpu: &Gpu, film: &Arc<Film>) -> Result<ID3D11ShaderResourceView> {
        self.films.retain(|(of, _)| of.strong_count() > 0);
        let here = self
            .films
            .iter()
            .find(|(of, _)| of.as_ptr() == Arc::as_ptr(film));
        if let Some((_, view)) = here {
            return Ok(view.clone());
        }
        let view = film_view(gpu, film)?;
        self.films.push((Arc::downgrade(film), view.clone()));
        Ok(view)
    }

    fn shader(&mut self, gpu: &Gpu, frame: usize) -> Result<ID3D11PixelShader> {
        if let Some(shader) = &self.shaders[frame] {
            return Ok(shader.clone());
        }
        let mut made = None;
        // SAFETY: Plain creation on our own device.
        unsafe {
            gpu.d3d
                .CreatePixelShader(FRAMES[frame].shader, None, Some(&mut made))?;
        }
        let made = made.context("no pixel shader")?;
        Ok(self.shaders[frame].insert(made).clone())
    }

    /// Whether that one can be drawn at once. The first time, the graphics
    /// card needs a while for a living one.
    pub fn has(&self, what: &What) -> bool {
        match what {
            What::Own(frame) => self.shaders[*frame].is_some(),
            What::Film(_) => true,
        }
    }

    /// Wipes the layer and draws these on it. They do not overlap.
    pub fn draw(&mut self, gpu: &Gpu, canvas: &Canvas, rings: &[Ring], time: f32) -> Result<()> {
        let (view, whole) = canvas.target(gpu)?;
        let part = canvas.rect();
        // SAFETY: Resources of this device; what is drawn stays in the
        // layer's own part, which the scissor keeps.
        unsafe {
            let ctx = &gpu.ctx;
            ctx.ClearState();
            ctx.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            ctx.VSSetShader(&self.corners, None);
            ctx.RSSetState(&self.flat);
            ctx.RSSetViewports(Some(&[D3D11_VIEWPORT {
                Width: whole.0 as f32,
                Height: whole.1 as f32,
                MaxDepth: 1.0,
                ..Default::default()
            }]));
            ctx.PSSetShaderResources(0, Some(&[Some(self.noise.clone())]));
            ctx.PSSetSamplers(
                0,
                Some(&[Some(self.smooth.clone()), Some(self.clean.clone())]),
            );
            ctx.PSSetConstantBuffers(0, Some(&[Some(self.place.clone())]));
            ctx.OMSetRenderTargets(Some(&[Some(view)]), None);
            for ring in rings {
                let shader = match &ring.what {
                    What::Own(frame) => self.shader(gpu, *frame)?,
                    What::Film(film) => {
                        let view = self.film(gpu, film)?;
                        ctx.PSSetShaderResources(1, Some(&[Some(view)]));
                        self.pictures.clone()
                    }
                };
                let (x, y) = (
                    part.left as f32 + ring.corner.0,
                    part.top as f32 + ring.corner.1,
                );
                let place = Place {
                    corner: [x, y],
                    side: ring.side,
                    time: ring.pose.map_or(time, |pose| pose.time),
                    solid: ring.solid,
                    slice: ring.what.moment(time),
                    zero: 0,
                    looks: LOOKS,
                    k: ring.pose.unwrap_or_default().k,
                };
                ctx.UpdateSubresource(&self.place, 0, None, (&raw const place).cast(), 0, 0);
                let mut only = part;
                only.left = only.left.max(x.floor() as i32);
                only.top = only.top.max(y.floor() as i32);
                only.right = only.right.min((x + ring.side).ceil() as i32);
                only.bottom = only.bottom.min((y + ring.side).ceil() as i32);
                ctx.RSSetScissorRects(Some(&[only]));
                ctx.PSSetShader(&shader, None);
                ctx.Draw(3, 0);
            }
            ctx.ClearState();
        }
        Ok(())
    }
}
