//! Draws the frames with the graphics card.

use anyhow::{Context, Result};
use windows::Win32::Graphics::{
    Direct3D::D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST,
    Direct3D11::*,
    Dxgi::Common::{DXGI_FORMAT_R16G16_UNORM, DXGI_SAMPLE_DESC},
};

use crate::{
    frames::FRAMES,
    gpu::{Canvas, Gpu},
};

static CORNERS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/vs.cso"));

/// The side of a frame's square, for a picture 1 wide.
pub const ROOM: f32 = 1.5;
/// The noise all of them are made with is this wide and high.
const NOISE: usize = 256;

/// As `cbuffer Place` in `common.hlsl`.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Place {
    corner: [f32; 2],
    side: f32,
    time: f32,
    solid: f32,
    _rest: [f32; 3],
}

/// One to draw.
#[derive(Clone, Copy)]
pub struct Ring {
    /// Which of [`FRAMES`].
    pub frame: usize,
    /// Its square's corner in the layer and its side, in pixels.
    pub corner: (f32, f32),
    pub side: f32,
    pub solid: f32,
}

pub struct Painter {
    corners: ID3D11VertexShader,
    shaders: Vec<Option<ID3D11PixelShader>>,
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

impl Painter {
    pub fn new(gpu: &Gpu) -> Result<Self> {
        let noise = noise();
        let (mut corners, mut place, mut texture) = (None, None, None);
        let (mut view, mut smooth, mut flat) = (None, None, None);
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
            place: place.context("no buffer")?,
            noise: view.context("no view of the noise")?,
            smooth: smooth.context("no sampler")?,
            flat: flat.context("no rasterizer")?,
        })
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
            ctx.PSSetSamplers(0, Some(&[Some(self.smooth.clone())]));
            ctx.PSSetConstantBuffers(0, Some(&[Some(self.place.clone())]));
            ctx.OMSetRenderTargets(Some(&[Some(view)]), None);
            for ring in rings {
                let shader = match &self.shaders[ring.frame] {
                    Some(shader) => shader.clone(),
                    None => {
                        let mut made = None;
                        gpu.d3d.CreatePixelShader(
                            FRAMES[ring.frame].shader,
                            None,
                            Some(&mut made),
                        )?;
                        let made = made.context("no pixel shader")?;
                        self.shaders[ring.frame].insert(made).clone()
                    }
                };
                let (x, y) = (
                    part.left as f32 + ring.corner.0,
                    part.top as f32 + ring.corner.1,
                );
                let place = Place {
                    corner: [x, y],
                    side: ring.side,
                    time,
                    solid: ring.solid,
                    ..Default::default()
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
