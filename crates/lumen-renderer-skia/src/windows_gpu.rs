//! Windows平台GPU加速渲染（D3D12 + DXGI SwapChain）

use anyhow::{Context, Result};
use lumen_core::Color;
use lumen_renderer::{FontConfig, RenderContext};
use skia_safe::{Font, Paint, Rect, Surface};
use windows::Win32::{
    Foundation::HWND,
    Graphics::{Direct3D::D3D_FEATURE_LEVEL_11_0, Direct3D12::*, Dxgi::Common::*, Dxgi::*},
};
use windows::core::Interface;

use crate::utils::to_skia_color;

type SwapchainSurface = (Surface, skia_safe::gpu::BackendRenderTarget);
type SwapchainSurfaces = Vec<SwapchainSurface>;

/// Windows D3D12 GPU渲染器（使用DXGI SwapChain直接显示）
pub struct WindowsGpuRenderer {
    direct_context: skia_safe::gpu::DirectContext,
    paint: Paint,
    font: Font,
    fallback_fonts: Vec<Font>,
    width: u32,
    height: u32,
    vsync: bool,
    #[allow(dead_code)]
    hwnd: HWND,
    // DXGI SwapChain + Skia surfaces (one per back buffer)
    swap_chain: IDXGISwapChain3,
    surfaces: SwapchainSurfaces,
}

impl WindowsGpuRenderer {
    /// 创建Windows GPU渲染器（带SwapChain）
    pub fn new(
        render_context: RenderContext,
        window_handle: lumen_renderer::NativeWindowHandle,
        font_config: FontConfig,
        vsync: bool,
    ) -> Result<Self> {
        use anyhow::bail;

        let hwnd = match window_handle {
            lumen_renderer::NativeWindowHandle::Windows(hwnd) => HWND(hwnd as _),
            _ => bail!("Invalid window handle for Windows"),
        };

        let (direct_context, swap_chain, surfaces) = Self::create_gpu_surfaces_with_swapchain(
            render_context.width,
            render_context.height,
            hwnd,
        )?;

        let mut paint = Paint::default();
        paint.set_anti_alias(true);

        let font_mgr = skia_safe::FontMgr::new();
        let primary_typeface = font_mgr
            .match_family_style(&font_config.family, skia_safe::FontStyle::normal())
            .unwrap_or_else(|| {
                font_mgr
                    .legacy_make_typeface(None, skia_safe::FontStyle::normal())
                    .unwrap()
            });

        let mut font = Font::new(primary_typeface, font_config.size);
        font.set_subpixel(true);
        font.set_edging(skia_safe::font::Edging::SubpixelAntiAlias);
        font.set_hinting(skia_safe::FontHinting::Full);

        let mut fallback_fonts = Vec::new();
        for family in &font_config.fallback_families {
            if let Some(typeface) =
                font_mgr.match_family_style(family, skia_safe::FontStyle::normal())
            {
                let mut fallback_font = Font::new(typeface, font_config.size);
                fallback_font.set_subpixel(true);
                fallback_font.set_edging(skia_safe::font::Edging::SubpixelAntiAlias);
                fallback_font.set_hinting(skia_safe::FontHinting::Full);
                fallback_fonts.push(fallback_font);
            }
        }

        tracing::info!("✓ GPU rendering initialized (Direct3D 12 + DXGI SwapChain)");

        Ok(Self {
            direct_context,
            paint,
            font,
            fallback_fonts,
            width: render_context.width,
            height: render_context.height,
            vsync,
            hwnd,
            swap_chain,
            surfaces,
        })
    }

    const BUFFER_COUNT: usize = 2;

    fn create_gpu_surfaces_with_swapchain(
        width: u32,
        height: u32,
        hwnd: HWND,
    ) -> Result<(
        skia_safe::gpu::DirectContext,
        IDXGISwapChain3,
        SwapchainSurfaces,
    )> {
        use skia_safe::ColorType;
        use skia_safe::gpu::{
            BackendRenderTarget, DirectContext, Protected, SurfaceOrigin,
            d3d::{BackendContext, TextureResourceInfo},
            surfaces,
        };

        unsafe {
            // 1. 创建DXGI Factory
            let factory: IDXGIFactory4 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0))
                .context("Failed to create DXGI factory")?;

            // 2. 选择硬件适配器 + 创建D3D12设备
            let (adapter, device) = {
                let mut i = 0;
                loop {
                    let adapter: IDXGIAdapter1 = factory
                        .EnumAdapters1(i)
                        .context("No suitable GPU adapter found")?;

                    let desc = adapter.GetDesc1().context("Failed to get adapter desc")?;
                    let is_software = (DXGI_ADAPTER_FLAG(desc.Flags as _)
                        & DXGI_ADAPTER_FLAG_SOFTWARE)
                        != DXGI_ADAPTER_FLAG_NONE;
                    if is_software {
                        i += 1;
                        continue;
                    }

                    let mut device: Option<ID3D12Device> = None;
                    if D3D12CreateDevice(&adapter, D3D_FEATURE_LEVEL_11_0, &mut device).is_ok() {
                        break (adapter, device.context("D3D12 device is null")?);
                    }
                    i += 1;
                }
            };

            // 3. 创建命令队列
            let queue_desc = D3D12_COMMAND_QUEUE_DESC {
                Type: D3D12_COMMAND_LIST_TYPE_DIRECT,
                Priority: 0,
                Flags: D3D12_COMMAND_QUEUE_FLAG_NONE,
                NodeMask: 0,
            };
            let command_queue: ID3D12CommandQueue = device
                .CreateCommandQueue(&queue_desc)
                .context("Failed to create command queue")?;

            // 4. 创建SwapChain
            let swap_chain_desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: width,
                Height: height,
                // 与Skia的ColorType::RGBA8888匹配
                Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                Stereo: false.into(),
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: Self::BUFFER_COUNT as u32,
                // 禁用缩放：如果发生尺寸不匹配时，STRETCH 会导致整帧被 DWM 线性缩放，从而“全局发糊”。
                Scaling: DXGI_SCALING_NONE,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
                AlphaMode: DXGI_ALPHA_MODE_IGNORE,
                Flags: 0,
            };

            let swap_chain1: IDXGISwapChain1 = factory
                .CreateSwapChainForHwnd(&command_queue, hwnd, &swap_chain_desc, None, None)
                .context("Failed to create SwapChain")?;

            let swap_chain: IDXGISwapChain3 = swap_chain1
                .cast()
                .context("Failed to cast to IDXGISwapChain3")?;

            // 禁用Alt+Enter全屏切换
            factory
                .MakeWindowAssociation(hwnd, DXGI_MWA_NO_ALT_ENTER)
                .ok();

            // 5. 创建Skia DirectContext
            let backend_context = BackendContext {
                adapter,
                device: device.clone(),
                queue: command_queue.clone(),
                memory_allocator: None,
                protected_context: skia_safe::gpu::Protected::No,
            };

            let mut direct_context = DirectContext::new_d3d(&backend_context, None)
                .ok_or_else(|| anyhow::anyhow!("Failed to create D3D DirectContext"))?;

            // 6. 为每个SwapChain back buffer创建Skia Surface
            let mut surfaces_vec: SwapchainSurfaces = Vec::with_capacity(Self::BUFFER_COUNT);
            for i in 0..Self::BUFFER_COUNT {
                let resource: ID3D12Resource = swap_chain
                    .GetBuffer(i as u32)
                    .context("Failed to get swap chain buffer")?;

                let backend_render_target = BackendRenderTarget::new_d3d(
                    (width as i32, height as i32),
                    &TextureResourceInfo {
                        resource,
                        alloc: None,
                        resource_state: D3D12_RESOURCE_STATE_COMMON,
                        format: DXGI_FORMAT_R8G8B8A8_UNORM,
                        sample_count: 1,
                        level_count: 0,
                        sample_quality_pattern: DXGI_STANDARD_MULTISAMPLE_QUALITY_PATTERN,
                        protected: Protected::No,
                    },
                );

                let surface = surfaces::wrap_backend_render_target(
                    &mut direct_context,
                    &backend_render_target,
                    SurfaceOrigin::TopLeft,
                    ColorType::RGBA8888,
                    None,
                    None,
                )
                .ok_or_else(|| {
                    anyhow::anyhow!("Failed to wrap swapchain backbuffer as Skia Surface")
                })?;

                surfaces_vec.push((surface, backend_render_target));
            }

            Ok((direct_context, swap_chain, surfaces_vec))
        }
    }

    fn rebuild_surfaces(&mut self) -> Result<()> {
        use skia_safe::ColorType;
        use skia_safe::gpu::{
            BackendRenderTarget, Protected, SurfaceOrigin, d3d::TextureResourceInfo, surfaces,
        };

        self.surfaces.clear();
        self.surfaces.reserve(Self::BUFFER_COUNT);

        for i in 0..Self::BUFFER_COUNT {
            let resource: ID3D12Resource = unsafe { self.swap_chain.GetBuffer(i as u32) }
                .context("Failed to get swap chain buffer")?;

            let backend_render_target = BackendRenderTarget::new_d3d(
                (self.width as i32, self.height as i32),
                &TextureResourceInfo {
                    resource,
                    alloc: None,
                    resource_state: D3D12_RESOURCE_STATE_COMMON,
                    format: DXGI_FORMAT_R8G8B8A8_UNORM,
                    sample_count: 1,
                    level_count: 0,
                    sample_quality_pattern: DXGI_STANDARD_MULTISAMPLE_QUALITY_PATTERN,
                    protected: Protected::No,
                },
            );

            let surface = surfaces::wrap_backend_render_target(
                &mut self.direct_context,
                &backend_render_target,
                SurfaceOrigin::TopLeft,
                ColorType::RGBA8888,
                None,
                None,
            )
            .ok_or_else(|| {
                anyhow::anyhow!("Failed to wrap swapchain backbuffer as Skia Surface")
            })?;

            self.surfaces.push((surface, backend_render_target));
        }

        Ok(())
    }

    pub fn draw_text_with_fallback(&mut self, text: &str, x: f32, y: f32, color: Color) {
        self.paint.set_color(to_skia_color(color));
        // 文字绘制必须使用 Fill。
        // 否则如果上一笔绘制（例如 TabStrip 的 close “X”）把 paint 切到 Stroke，
        // 这里会以描边方式画字，看起来像“晕染/发糊”。
        self.paint.set_style(skia_safe::PaintStyle::Fill);

        let chars: Vec<char> = text.chars().collect();
        if chars.is_empty() {
            return;
        }

        let font_indices: Vec<usize> = chars
            .iter()
            .map(|&ch| {
                let typeface = self.font.typeface();
                if typeface.unichar_to_glyph(ch as i32) != 0 {
                    return 0;
                }

                for (idx, fallback_font) in self.fallback_fonts.iter().enumerate() {
                    let tf = fallback_font.typeface();
                    if tf.unichar_to_glyph(ch as i32) != 0 {
                        return idx + 1;
                    }
                }

                0
            })
            .collect();

        let index = unsafe { self.swap_chain.GetCurrentBackBufferIndex() } as usize;
        let (surface, _) = &mut self.surfaces[index];
        let canvas = surface.canvas();

        let mut current_x = x;
        let mut run_start = 0;

        for i in 0..chars.len() {
            let current_font_idx = font_indices[i];
            let is_last = i == chars.len() - 1;
            let font_changes = !is_last && font_indices[i + 1] != current_font_idx;

            if font_changes || is_last {
                let run_end = i + 1;
                let run_text: String = chars[run_start..run_end].iter().collect();

                let font = if current_font_idx == 0 {
                    &self.font
                } else {
                    &self.fallback_fonts[current_font_idx - 1]
                };

                let width = font.measure_str(&run_text, Some(&self.paint)).0;
                canvas.draw_str(&run_text, (current_x, y), font, &self.paint);
                current_x += width;

                run_start = run_end;
            }
        }
    }

    /// Present到窗口（使用DXGI SwapChain直接显示）
    pub fn present(&mut self) -> Result<()> {
        let index = unsafe { self.swap_chain.GetCurrentBackBufferIndex() } as usize;
        let surface = &mut self.surfaces[index].0;

        // 将当前surface上的所有Skia GPU命令提交到D3D12队列
        self.direct_context.flush_and_submit_surface(surface, None);

        // Present swapchain
        let sync_interval = if self.vsync { 1 } else { 0 };
        unsafe { self.swap_chain.Present(sync_interval, DXGI_PRESENT(0)) }.ok()?;
        Ok(())
    }

    pub fn clear(&mut self, color: Color) {
        let index = unsafe { self.swap_chain.GetCurrentBackBufferIndex() } as usize;
        let canvas = self.surfaces[index].0.canvas();
        canvas.clear(to_skia_color(color));
    }

    pub fn draw_rect(&mut self, x: f32, y: f32, width: f32, height: f32, color: Color) {
        self.paint.set_color(to_skia_color(color));
        self.paint.set_style(skia_safe::PaintStyle::Fill);

        let index = unsafe { self.swap_chain.GetCurrentBackBufferIndex() } as usize;
        let canvas = self.surfaces[index].0.canvas();
        canvas.draw_rect(Rect::from_xywh(x, y, width, height), &self.paint);
    }

    pub fn draw_rounded_rect(
        &mut self,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        radius: f32,
        color: Color,
    ) {
        self.paint.set_color(to_skia_color(color));
        self.paint.set_style(skia_safe::PaintStyle::Fill);

        let index = unsafe { self.swap_chain.GetCurrentBackBufferIndex() } as usize;
        let canvas = self.surfaces[index].0.canvas();
        canvas.draw_round_rect(
            Rect::from_xywh(x, y, width, height),
            radius,
            radius,
            &self.paint,
        );
    }

    pub fn draw_line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, width: f32, color: Color) {
        self.paint.set_color(to_skia_color(color));
        self.paint.set_style(skia_safe::PaintStyle::Stroke);
        self.paint.set_stroke_width(width);
        self.paint.set_stroke_cap(skia_safe::PaintCap::Round);

        let index = unsafe { self.swap_chain.GetCurrentBackBufferIndex() } as usize;
        let canvas = self.surfaces[index].0.canvas();
        canvas.draw_line((x1, y1), (x2, y2), &self.paint);
    }

    pub fn set_font(&mut self, config: FontConfig) -> Result<()> {
        let font_mgr = skia_safe::FontMgr::new();
        let typeface = font_mgr
            .match_family_style(&config.family, skia_safe::FontStyle::normal())
            .unwrap_or_else(|| {
                font_mgr
                    .legacy_make_typeface(None, skia_safe::FontStyle::normal())
                    .unwrap()
            });

        self.font = Font::new(typeface, config.size);
        self.font.set_subpixel(true);
        self.font
            .set_edging(skia_safe::font::Edging::SubpixelAntiAlias);
        self.font.set_hinting(skia_safe::FontHinting::Full);
        Ok(())
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }

        // 先flush，避免持有旧back buffer引用导致ResizeBuffers失败
        self.direct_context.flush_and_submit();

        self.width = width;
        self.height = height;

        // 重建SwapChain需要释放所有对back buffer surface/render target的引用
        self.surfaces.clear();

        unsafe {
            // 调整SwapChain大小
            if let Err(e) = self.swap_chain.ResizeBuffers(
                0, // 保持缓冲数量不变
                width,
                height,
                DXGI_FORMAT_R8G8B8A8_UNORM,
                DXGI_SWAP_CHAIN_FLAG(0),
            ) {
                tracing::error!("Failed to resize swap chain: {:?}", e);
                return;
            }
        }

        // 重新创建每个back buffer对应的Skia Surface
        if let Err(e) = self.rebuild_surfaces() {
            tracing::warn!("Failed to recreate GPU swapchain surfaces after resize: {e}");
        } else {
            tracing::debug!("GPU swapchain surfaces resized to {}x{}", width, height);
        }
    }
}
