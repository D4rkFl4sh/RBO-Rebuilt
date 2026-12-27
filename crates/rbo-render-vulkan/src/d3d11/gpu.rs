//! Owned native D3D11 resources. No Vulkan instance/device or original code.
use crate::Result;
use std::collections::BTreeMap;
use windows::{
    core::{ComInterface, PCSTR},
    Win32::{
        Foundation::{HMODULE, HWND, RECT},
        Graphics::{Direct3D::Fxc::*, Direct3D::*, Direct3D11::*, Dxgi::Common::*, Dxgi::*},
    },
};
trait Rbo<T> {
    fn rbo(self) -> Result<T>;
}
impl<T> Rbo<T> for windows::core::Result<T> {
    fn rbo(self) -> Result<T> {
        self.map_err(|e| format!("D3D11: {e}"))
    }
}
impl Rbo<()> for windows::core::HRESULT {
    fn rbo(self) -> Result<()> {
        self.ok().rbo()
    }
}
pub struct Image {
    pub texture: ID3D11Texture2D,
    pub view: ID3D11ShaderResourceView,
    pub width: u32,
    pub height: u32,
}
pub struct Target {
    pub image: Image,
    pub color: ID3D11RenderTargetView,
    pub depth: ID3D11DepthStencilView,
}
pub struct Gpu {
    pub name: String,
    pub max_texture: u32,
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    layout: ID3D11InputLayout,
    present_vs: ID3D11VertexShader,
    present_ps: ID3D11PixelShader,
    constants: ID3D11Buffer,
    vertices: Option<(ID3D11Buffer, usize)>,
    raster: ID3D11RasterizerState,
    samplers: Vec<ID3D11SamplerState>,
    blends: BTreeMap<[u32; 3], ID3D11BlendState>,
    depths: BTreeMap<([u32; 3], [u32; 5]), ID3D11DepthStencilState>,
    swap: Option<IDXGISwapChain>,
    back: Option<ID3D11RenderTargetView>,
    size: [u32; 2],
}
fn compile(entry: &[u8], profile: &[u8]) -> Result<Vec<u8>> {
    unsafe {
        let source = include_bytes!("shader.hlsl");
        let (mut code, mut errors) = (None, None);
        let result = D3DCompile(
            source.as_ptr().cast(),
            source.len(),
            PCSTR::null(),
            None,
            None,
            PCSTR(entry.as_ptr()),
            PCSTR(profile.as_ptr()),
            D3DCOMPILE_ENABLE_STRICTNESS | D3DCOMPILE_IEEE_STRICTNESS,
            0,
            &mut code,
            Some(&mut errors),
        );
        if let Err(e) = result {
            return Err(format!(
                "D3D11 shader: {e}; {}",
                errors
                    .map(|b| String::from_utf8_lossy(std::slice::from_raw_parts(
                        b.GetBufferPointer().cast::<u8>(),
                        b.GetBufferSize()
                    ))
                    .into_owned())
                    .unwrap_or_default()
            ));
        }
        let blob = code.ok_or("Missing compiled D3D11 shader")?;
        Ok(
            std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize())
                .to_vec(),
        )
    }
}
impl Gpu {
    pub fn supports_depth16(&self) -> bool {
        unsafe {
            self.device
                .CheckFormatSupport(DXGI_FORMAT_D16_UNORM)
                .is_ok_and(|s| s & D3D11_FORMAT_SUPPORT_DEPTH_STENCIL.0 as u32 != 0)
        }
    }
    pub fn pipeline_count(&self) -> usize {
        self.blends.len() + self.depths.len()
    }
    pub fn vertex_capacity(&self) -> usize {
        self.vertices.as_ref().map_or(0, |v| v.1)
    }

    pub fn new(preference: crate::modern::GpuPreference) -> Result<Self> {
        use crate::modern::GpuPreference;
        unsafe {
            let preferred = match preference {
                GpuPreference::Automatic => None,
                GpuPreference::Device { vendor, device } => {
                    CreateDXGIFactory1::<IDXGIFactory1>().ok().and_then(|factory| {
                        (0..).map_while(|index| factory.EnumAdapters(index).ok()).find(|adapter| {
                            let mut desc = DXGI_ADAPTER_DESC::default();
                            adapter.GetDesc(&mut desc).is_ok()
                                && desc.VendorId == vendor && desc.DeviceId == device
                        })
                    })
                }
                preference => {
                    let priority = if matches!(preference, GpuPreference::Integrated) {
                        DXGI_GPU_PREFERENCE_MINIMUM_POWER
                    } else {
                        DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE
                    };
                    CreateDXGIFactory1::<IDXGIFactory6>().ok().and_then(|factory| {
                        factory.EnumAdapterByGpuPreference::<IDXGIAdapter>(0, priority).ok()
                    })
                }
            };
            let (mut d, mut c) = (None, None);
            let mut level = D3D_FEATURE_LEVEL_10_0;
            D3D11CreateDevice(
                preferred.as_ref(),
                if preferred.is_some() { D3D_DRIVER_TYPE_UNKNOWN } else { D3D_DRIVER_TYPE_HARDWARE },
                HMODULE(0),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                Some(&[
                    D3D_FEATURE_LEVEL_11_0,
                    D3D_FEATURE_LEVEL_10_1,
                    D3D_FEATURE_LEVEL_10_0,
                ]),
                D3D11_SDK_VERSION,
                Some(&mut d),
                Some(&mut level),
                Some(&mut c),
            )
            .rbo()?;
            let device = d.ok_or("No D3D11 hardware device")?;
            let context = c.ok_or("No D3D11 immediate context")?;
            let dxgi: IDXGIDevice = device.cast().rbo()?;
            let adapter = dxgi.GetAdapter().rbo()?;
            let mut desc = DXGI_ADAPTER_DESC::default();
            adapter.GetDesc(&mut desc).rbo()?;
            let name = String::from_utf16_lossy(
                &desc.Description[..desc.Description.iter().position(|x| *x == 0).unwrap_or(128)],
            );
            let mut vs = None;
            let bytes = compile(b"vertex_main\0", b"vs_4_0\0")?;
            device
                .CreateVertexShader(&bytes, None, Some(&mut vs))
                .rbo()?;
            let mut ps = None;
            device
                .CreatePixelShader(
                    &compile(b"fragment_main\0", b"ps_4_0\0")?,
                    None,
                    Some(&mut ps),
                )
                .rbo()?;
            let attrs = [
                (
                    b"POSITION\0".as_slice(),
                    0,
                    DXGI_FORMAT_R32G32B32A32_FLOAT,
                    0,
                ),
                (b"COLOR\0", 0, DXGI_FORMAT_R8G8B8A8_UNORM, 16),
                (b"COLOR\0", 1, DXGI_FORMAT_R8G8B8A8_UNORM, 20),
                (b"TEXCOORD\0", 0, DXGI_FORMAT_R32G32_FLOAT, 24),
            ]
            .map(|(name, index, format, offset)| D3D11_INPUT_ELEMENT_DESC {
                SemanticName: PCSTR(name.as_ptr()),
                SemanticIndex: index,
                Format: format,
                InputSlot: 0,
                AlignedByteOffset: offset,
                InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
                InstanceDataStepRate: 0,
            });
            let mut layout = None;
            device
                .CreateInputLayout(&attrs, &bytes, Some(&mut layout))
                .rbo()?;
            let mut present_vs = None;
            device
                .CreateVertexShader(
                    &compile(b"present_vertex\0", b"vs_4_0\0")?,
                    None,
                    Some(&mut present_vs),
                )
                .rbo()?;
            let mut present_ps = None;
            device
                .CreatePixelShader(
                    &compile(b"present_fragment\0", b"ps_4_0\0")?,
                    None,
                    Some(&mut present_ps),
                )
                .rbo()?;
            let mut constants = None;
            device
                .CreateBuffer(
                    &D3D11_BUFFER_DESC {
                        ByteWidth: 32,
                        Usage: D3D11_USAGE_DEFAULT,
                        BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                        ..Default::default()
                    },
                    None,
                    Some(&mut constants),
                )
                .rbo()?;
            let mut raster = None;
            device
                .CreateRasterizerState(
                    &D3D11_RASTERIZER_DESC {
                        FillMode: D3D11_FILL_SOLID,
                        CullMode: D3D11_CULL_NONE,
                        DepthClipEnable: true.into(),
                        ScissorEnable: true.into(),
                        ..Default::default()
                    },
                    Some(&mut raster),
                )
                .rbo()?;
            let mut samplers = Vec::new();
            for filter in [
                D3D11_FILTER_MIN_MAG_MIP_POINT,
                D3D11_FILTER_MIN_LINEAR_MAG_MIP_POINT,
                D3D11_FILTER_MIN_POINT_MAG_LINEAR_MIP_POINT,
                D3D11_FILTER_MIN_MAG_LINEAR_MIP_POINT,
            ] {
                let mut sampler = None;
                device
                    .CreateSamplerState(
                        &D3D11_SAMPLER_DESC {
                            Filter: filter,
                            AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
                            AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
                            AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
                            MaxLOD: f32::MAX,
                            ComparisonFunc: D3D11_COMPARISON_NEVER,
                            ..Default::default()
                        },
                        Some(&mut sampler),
                    )
                    .rbo()?;
                samplers.push(sampler.unwrap());
            }
            Ok(Self {
                name,
                max_texture: if level.0 >= D3D_FEATURE_LEVEL_11_0.0 {
                    16384
                } else {
                    8192
                },
                device,
                context,
                vs: vs.unwrap(),
                ps: ps.unwrap(),
                layout: layout.unwrap(),
                present_vs: present_vs.unwrap(),
                present_ps: present_ps.unwrap(),
                constants: constants.unwrap(),
                vertices: None,
                raster: raster.unwrap(),
                samplers,
                blends: Default::default(),
                depths: Default::default(),
                swap: None,
                back: None,
                size: [0; 2],
            })
        }
    }
    pub(super) fn log_memory_segments(&self) {
        if std::env::var_os("RBO_PRIVATE_DIAGNOSTICS").as_deref() == Some(std::ffi::OsStr::new("1")) {
            return;
        }
        let query = || -> windows::core::Result<()> {
            let device: IDXGIDevice = self.device.cast()?;
            // The device still owns its adapter; the OS writes into live locals.
            let adapter: IDXGIAdapter3 = unsafe { device.GetAdapter()? }.cast()?;
            let mut local = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
            let mut nonlocal = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
            unsafe {
                adapter.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut local)?;
                adapter.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_NON_LOCAL, &mut nonlocal)?;
            }
            rbo_diagnostics::line(format_args!(
                "RBO_RENDER DXGI local_usage_bytes={} local_budget_bytes={} nonlocal_usage_bytes={} nonlocal_budget_bytes={}",
                local.CurrentUsage, local.Budget, nonlocal.CurrentUsage, nonlocal.Budget,
            ));
            Ok(())
        };
        // Older adapters may lack IDXGIAdapter3. Diagnostics must never fail a frame.
        let _ = query();
    }

    pub fn image(&self, w: u32, h: u32, rgba: Option<&[u8]>) -> Result<Image> {
        unsafe {
            if w == 0
                || h == 0
                || w > self.max_texture
                || h > self.max_texture
                || rgba.is_some_and(|p| p.len() != w as usize * h as usize * 4)
            {
                return Err("D3D11 image dimensions/bytes".into());
            }
            let mut texture = None;
            let initial = rgba.map(|p| D3D11_SUBRESOURCE_DATA {
                pSysMem: p.as_ptr().cast(),
                SysMemPitch: w * 4,
                SysMemSlicePitch: 0,
            });
            self.device
                .CreateTexture2D(
                    &D3D11_TEXTURE2D_DESC {
                        Width: w,
                        Height: h,
                        MipLevels: 1,
                        ArraySize: 1,
                        Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                        SampleDesc: DXGI_SAMPLE_DESC {
                            Count: 1,
                            Quality: 0,
                        },
                        Usage: D3D11_USAGE_DEFAULT,
                        BindFlags: (D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE).0 as u32,
                        ..Default::default()
                    },
                    initial.as_ref().map(|p| p as *const _),
                    Some(&mut texture),
                )
                .rbo()?;
            let texture = texture.unwrap();
            let mut view = None;
            self.device
                .CreateShaderResourceView(&texture, None, Some(&mut view))
                .rbo()?;
            Ok(Image {
                texture,
                view: view.unwrap(),
                width: w,
                height: h,
            })
        }
    }
    pub fn target(&self, w: u32, h: u32) -> Result<Target> {
        unsafe {
            let image = self.image(w, h, None)?;
            let mut color = None;
            self.device
                .CreateRenderTargetView(&image.texture, None, Some(&mut color))
                .rbo()?;
            let mut depth = None;
            self.device
                .CreateTexture2D(
                    &D3D11_TEXTURE2D_DESC {
                        Width: w,
                        Height: h,
                        MipLevels: 1,
                        ArraySize: 1,
                        Format: DXGI_FORMAT_D24_UNORM_S8_UINT,
                        SampleDesc: DXGI_SAMPLE_DESC {
                            Count: 1,
                            Quality: 0,
                        },
                        Usage: D3D11_USAGE_DEFAULT,
                        BindFlags: D3D11_BIND_DEPTH_STENCIL.0 as u32,
                        ..Default::default()
                    },
                    None,
                    Some(&mut depth),
                )
                .rbo()?;
            let mut view = None;
            self.device
                .CreateDepthStencilView(&depth.unwrap(), None, Some(&mut view))
                .rbo()?;
            Ok(Target {
                image,
                color: color.unwrap(),
                depth: view.unwrap(),
            })
        }
    }
    pub fn clear(&self, target: &Target, flags: u32, color: u32) {
        unsafe {
            if flags & 1 != 0 {
                let rgba = [
                    ((color >> 16) & 255) as f32 / 255.,
                    ((color >> 8) & 255) as f32 / 255.,
                    (color & 255) as f32 / 255.,
                    (color >> 24) as f32 / 255.,
                ];
                self.context.ClearRenderTargetView(&target.color, &rgba);
            }
            let depth_stencil_flags = flags >> 1 & 3;
            if depth_stencil_flags != 0 {
                self.context.ClearDepthStencilView(
                    &target.depth,
                    depth_stencil_flags,
                    1.,
                    0xff,
                );
            }
        }
    }
    pub fn update(&self, image: &Image, rgba: &[u8]) -> Result<()> {
        if rgba.len() != image.width as usize * image.height as usize * 4 {
            return Err("D3D11 upload size".into());
        }
        unsafe {
            self.context.UpdateSubresource(
                &image.texture,
                0,
                None,
                rgba.as_ptr().cast(),
                image.width * 4,
                0,
            );
        }
        Ok(())
    }
    pub fn patch(&self, image: &Image, rect: [u32; 4], rgba: &[u8]) -> Result<()> {
        let w = rect[2] - rect[0];
        let h = rect[3] - rect[1];
        if rgba.len() != w as usize * h as usize * 4 {
            return Err("D3D11 patch size".into());
        }
        let area = D3D11_BOX {
            left: rect[0],
            top: rect[1],
            right: rect[2],
            bottom: rect[3],
            front: 0,
            back: 1,
        };
        unsafe {
            self.context.UpdateSubresource(
                &image.texture,
                0,
                Some(&area),
                rgba.as_ptr().cast(),
                w * 4,
                0,
            );
        }
        Ok(())
    }
    pub fn copy(&self, src: &Image, dst: &Image, rect: [u32; 4], origin: [u32; 2]) {
        unsafe {
            self.context.OMSetRenderTargets(None, None);
            self.context.PSSetShaderResources(0, Some(&[None]));
            self.context.CopySubresourceRegion(
                &dst.texture,
                0,
                origin[0],
                origin[1],
                0,
                &src.texture,
                0,
                Some(&D3D11_BOX {
                    left: rect[0],
                    top: rect[1],
                    right: rect[2],
                    bottom: rect[3],
                    front: 0,
                    back: 1,
                }),
            );
        }
    }
    pub fn readback(&self, image: &Image) -> Result<Vec<u8>> {
        unsafe {
            let mut staging = None;
            self.device
                .CreateTexture2D(
                    &D3D11_TEXTURE2D_DESC {
                        Width: image.width,
                        Height: image.height,
                        MipLevels: 1,
                        ArraySize: 1,
                        Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                        SampleDesc: DXGI_SAMPLE_DESC {
                            Count: 1,
                            Quality: 0,
                        },
                        Usage: D3D11_USAGE_STAGING,
                        CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                        ..Default::default()
                    },
                    None,
                    Some(&mut staging),
                )
                .rbo()?;
            let staging = staging.unwrap();
            self.context.OMSetRenderTargets(None, None);
            self.context.CopyResource(&staging, &image.texture);
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            self.context
                .Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))
                .rbo()?;
            let mut bytes = Vec::with_capacity(image.width as usize * image.height as usize * 4);
            for y in 0..image.height {
                bytes.extend_from_slice(std::slice::from_raw_parts(
                    (mapped.pData as *const u8).add(y as usize * mapped.RowPitch as usize),
                    image.width as usize * 4,
                ));
            }
            self.context.Unmap(&staging, 0);
            Ok(bytes)
        }
    }
    pub fn draw(
        &mut self,
        target: &Target,
        texture: &Image,
        bytes: &[u8],
        state: [u32; 64],
        logical: [f32; 4],
        viewport: [u32; 6],
        clip: [u32; 4],
        linear: [bool; 2],
        textured: bool,
    ) -> Result<()> {
        unsafe {
            if self.vertices.as_ref().is_none_or(|v| v.1 < bytes.len()) {
                let size = bytes.len().next_power_of_two().max(4096);
                let mut buffer = None;
                self.device
                    .CreateBuffer(
                        &D3D11_BUFFER_DESC {
                            ByteWidth: size as u32,
                            Usage: D3D11_USAGE_DYNAMIC,
                            BindFlags: D3D11_BIND_VERTEX_BUFFER.0 as u32,
                            CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                            ..Default::default()
                        },
                        None,
                        Some(&mut buffer),
                    )
                    .rbo()?;
                self.vertices = Some((buffer.unwrap(), size));
            }
            let buffer = &self.vertices.as_ref().unwrap().0;
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            self.context
                .Map(buffer, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut mapped))
                .rbo()?;
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), mapped.pData.cast(), bytes.len());
            self.context.Unmap(buffer, 0);
            let params = [
                logical[0].to_bits(),
                logical[1].to_bits(),
                logical[2].to_bits(),
                logical[3].to_bits(),
                state[15],
                state[25],
                state[24],
                textured as u32,
            ];
            self.context
                .UpdateSubresource(&self.constants, 0, None, params.as_ptr().cast(), 0, 0);
            let bkey = [state[19], state[20], state[27]];
            if !self.blends.contains_key(&bkey) {
                let factor = |v: u32, alpha: bool| -> Result<D3D11_BLEND> {
                    Ok(match v {
                        1 => D3D11_BLEND_ZERO,
                        2 => D3D11_BLEND_ONE,
                        4 => {
                            if alpha {
                                D3D11_BLEND_INV_SRC_ALPHA
                            } else {
                                D3D11_BLEND_INV_SRC_COLOR
                            }
                        }
                        5 => D3D11_BLEND_SRC_ALPHA,
                        6 => D3D11_BLEND_INV_SRC_ALPHA,
                        10 => {
                            if alpha {
                                D3D11_BLEND_INV_DEST_ALPHA
                            } else {
                                D3D11_BLEND_INV_DEST_COLOR
                            }
                        }
                        _ => return Err(format!("D3D11 blend {v}")),
                    })
                };
                let mut desc = D3D11_BLEND_DESC::default();
                desc.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
                    BlendEnable: (state[27] != 0).into(),
                    SrcBlend: factor(state[19], false)?,
                    DestBlend: factor(state[20], false)?,
                    BlendOp: D3D11_BLEND_OP_ADD,
                    SrcBlendAlpha: factor(state[19], true)?,
                    DestBlendAlpha: factor(state[20], true)?,
                    BlendOpAlpha: D3D11_BLEND_OP_ADD,
                    RenderTargetWriteMask: 15,
                };
                let mut b = None;
                self.device.CreateBlendState(&desc, Some(&mut b)).rbo()?;
                self.blends.insert(bkey, b.unwrap());
            }
            let stencil = crate::frontend::stencil_key(&state);
            let dkey = ([state[7], state[14], state[23]], stencil);
            if !self.depths.contains_key(&dkey) {
                if !(1..=8).contains(&state[23]) {
                    return Err("D3D11 depth comparison".into());
                }
                let face = D3D11_DEPTH_STENCILOP_DESC {
                    StencilFailOp: D3D11_STENCIL_OP(stencil[1].max(1) as i32),
                    StencilDepthFailOp: D3D11_STENCIL_OP(stencil[2].max(1) as i32),
                    StencilPassOp: D3D11_STENCIL_OP(stencil[3].max(1) as i32),
                    StencilFunc: D3D11_COMPARISON_FUNC(if stencil[0] == 0 { 8 } else { stencil[4] as i32 }),
                };
                let mut depth = None;
                self.device
                    .CreateDepthStencilState(
                        &D3D11_DEPTH_STENCIL_DESC {
                            DepthEnable: true.into(),
                            DepthWriteMask: if state[7] != 0 && state[14] != 0 {
                                D3D11_DEPTH_WRITE_MASK_ALL
                            } else {
                                D3D11_DEPTH_WRITE_MASK_ZERO
                            },
                            DepthFunc: if state[7] != 0 {
                                D3D11_COMPARISON_FUNC(state[23] as i32)
                            } else {
                                D3D11_COMPARISON_ALWAYS
                            },
                            StencilEnable: (stencil[0] != 0).into(),
                            StencilReadMask: 0xff,
                            StencilWriteMask: 0xff,
                            FrontFace: face,
                            BackFace: face,
                        },
                        Some(&mut depth),
                    )
                    .rbo()?;
                self.depths.insert(dkey, depth.unwrap());
            }
            self.context.PSSetShaderResources(0, Some(&[None]));
            self.context
                .OMSetRenderTargets(Some(&[Some(target.color.clone())]), &target.depth);
            self.context
                .OMSetBlendState(&self.blends[&bkey], None, u32::MAX);
            self.context.OMSetDepthStencilState(&self.depths[&dkey], state[57] & 0xff);
            self.context.RSSetState(&self.raster);
            self.context.RSSetViewports(Some(&[D3D11_VIEWPORT {
                TopLeftX: viewport[0] as f32,
                TopLeftY: viewport[1] as f32,
                Width: viewport[2] as f32,
                Height: viewport[3] as f32,
                MinDepth: f32::from_bits(viewport[4]),
                MaxDepth: f32::from_bits(viewport[5]),
            }]));
            self.context.RSSetScissorRects(Some(&[RECT {
                left: clip[0] as i32,
                top: clip[1] as i32,
                right: (clip[0] + clip[2]) as i32,
                bottom: (clip[1] + clip[3]) as i32,
            }]));
            self.context.IASetInputLayout(&self.layout);
            self.context
                .IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            self.context.IASetVertexBuffers(
                0,
                1,
                Some([Some(buffer.clone())].as_ptr()),
                Some(&32),
                Some(&0),
            );
            self.context.VSSetShader(&self.vs, None);
            self.context.PSSetShader(&self.ps, None);
            self.context
                .VSSetConstantBuffers(0, Some(&[Some(self.constants.clone())]));
            self.context
                .PSSetConstantBuffers(0, Some(&[Some(self.constants.clone())]));
            self.context
                .PSSetShaderResources(0, Some(&[Some(texture.view.clone())]));
            self.context.PSSetSamplers(
                0,
                Some(&[Some(
                    self.samplers[linear[0] as usize + 2 * linear[1] as usize].clone(),
                )]),
            );
            self.context.Draw((bytes.len() / 32) as u32, 0);
            Ok(())
        }
    }
    pub fn attach(&mut self, hwnd: isize, width: u32, height: u32) -> Result<()> {
        unsafe {
            if hwnd == 0 || width == 0 || height == 0 {
                return Err("Invalid D3D11 window".into());
            }
            let dxgi: IDXGIDevice = self.device.cast().rbo()?;
            let factory: IDXGIFactory = dxgi.GetAdapter().rbo()?.GetParent().rbo()?;
            let desc = DXGI_SWAP_CHAIN_DESC {
                BufferDesc: DXGI_MODE_DESC {
                    Width: width,
                    Height: height,
                    Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                    ..Default::default()
                },
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                OutputWindow: HWND(hwnd),
                Windowed: true.into(),
                SwapEffect: DXGI_SWAP_EFFECT_DISCARD,
                Flags: 0,
            };
            let mut swap = None;
            factory
                .CreateSwapChain(&self.device, &desc, &mut swap)
                .rbo()?;
            factory
                .MakeWindowAssociation(HWND(hwnd), DXGI_MWA_NO_ALT_ENTER)
                .rbo()?;
            self.swap = swap;
            self.resize(width, height)
        }
    }
    fn resize(&mut self, width: u32, height: u32) -> Result<()> {
        unsafe {
            self.context.ClearState();
            self.back = None;
            let swap = self.swap.as_ref().ok_or("D3D11 swapchain missing")?;
            swap.ResizeBuffers(2, width, height, DXGI_FORMAT_R8G8B8A8_UNORM, 0)
                .rbo()?;
            let buffer: ID3D11Texture2D = swap.GetBuffer(0).rbo()?;
            let mut view = None;
            self.device
                .CreateRenderTargetView(&buffer, None, Some(&mut view))
                .rbo()?;
            self.back = view;
            self.size = [width, height];
            Ok(())
        }
    }
    /// The same composition path serves the HWND and synthetic offscreen tests.
    pub fn compose(
        &self,
        back: &ID3D11RenderTargetView,
        image: &Image,
        width: u32,
        height: u32,
        output: ([f32; 4], [u32; 4]),
        bezel: Option<(&Image, [f32; 4])>,
    ) {
        unsafe {
            self.context.PSSetShaderResources(0, Some(&[None]));
            self.context
                .OMSetRenderTargets(Some(&[Some(back.clone())]), None);
            self.context.ClearRenderTargetView(back, &[0., 0., 0., 1.]);
            self.context.OMSetBlendState(None, None, u32::MAX);
            self.context.OMSetDepthStencilState(None, 0);
            self.context.RSSetState(&self.raster);
            self.context.IASetInputLayout(None);
            self.context
                .IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            self.context.VSSetShader(&self.present_vs, None);
            self.context.PSSetShader(&self.present_ps, None);
            self.context
                .PSSetSamplers(0, Some(&[Some(self.samplers[3].clone())]));
            if let Some((b, v)) = bezel {
                self.context.RSSetViewports(Some(&[D3D11_VIEWPORT {
                    TopLeftX: v[0],
                    TopLeftY: v[1],
                    Width: v[2],
                    Height: v[3],
                    MinDepth: 0.,
                    MaxDepth: 1.,
                }]));
                self.context.RSSetScissorRects(Some(&[RECT {
                    left: 0,
                    top: 0,
                    right: width as i32,
                    bottom: height as i32,
                }]));
                self.context
                    .PSSetShaderResources(0, Some(&[Some(b.view.clone())]));
                self.context.Draw(3, 0);
            }
            let (v, c) = output;
            self.context.RSSetViewports(Some(&[D3D11_VIEWPORT {
                TopLeftX: v[0],
                TopLeftY: v[1],
                Width: v[2],
                Height: v[3],
                MinDepth: 0.,
                MaxDepth: 1.,
            }]));
            self.context.RSSetScissorRects(Some(&[RECT {
                left: c[0] as i32,
                top: c[1] as i32,
                right: (c[0] + c[2]) as i32,
                bottom: (c[1] + c[3]) as i32,
            }]));
            self.context
                .PSSetShaderResources(0, Some(&[Some(image.view.clone())]));
            self.context.Draw(3, 0);
        }
    }
    pub fn present(
        &mut self,
        image: &Image,
        width: u32,
        height: u32,
        output: ([f32; 4], [u32; 4]),
        bezel: Option<(&Image, [f32; 4])>,
    ) -> Result<bool> {
        unsafe {
            if width == 0 || height == 0 {
                return Ok(false);
            }
            if self.size != [width, height] {
                self.resize(width, height)?;
            }
            let back = self.back.as_ref().ok_or("D3D11 backbuffer missing")?;
            self.compose(back, image, width, height, output, bezel);
            let result = self
                .swap
                .as_ref()
                .ok_or("D3D11 swapchain missing")?
                .Present(0, 0);
            if result.is_err() {
                let reason = self.device.GetDeviceRemovedReason();
                return Err(format!("D3D11 Present: {result:?}; device={reason:?}"));
            }
            Ok(true)
        }
    }
}
impl Drop for Gpu {
    fn drop(&mut self) {
        unsafe {
            self.context.ClearState();
            self.context.Flush();
        }
    }
}
