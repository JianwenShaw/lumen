//! Windows平台GPU加速渲染（D3D12）

use anyhow::{Context, Result};
use lumen_core::Color;
use lumen_renderer::{FontConfig, RenderContext};
use skia_safe::{Font, Paint, Rect, Surface};
use windows::Win32::Foundation::HWND;

use crate::utils::to_skia_color;

/// Windows D3D12 GPU渲染器
pub struct WindowsGpuRenderer {
    surface: Surface,
    direct_context: skia_safe::gpu::DirectContext,
    paint: Paint,
    font: Font,
    fallback_fonts: Vec<Font>,
    width: u32,
    height: u32,
    hwnd: HWND,
}

impl WindowsGpuRenderer {
    /// 创建Windows GPU渲染器
    pub fn new(
        render_context: RenderContext,
        window_handle: lumen_renderer::NativeWindowHandle,
        font_config: FontConfig,
    ) -> Result<Self> {
        use anyhow::bail;

        let hwnd = match window_handle {
            lumen_renderer::NativeWindowHandle::Windows(hwnd) => HWND(hwnd as _),
            _ => bail!("Invalid window handle for Windows"),
        };

        let (surface, direct_context) =
            Self::create_gpu_surface(render_context.width, render_context.height, hwnd)?;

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

        let mut fallback_fonts = Vec::new();
        for family in &font_config.fallback_families {
            if let Some(typeface) =
                font_mgr.match_family_style(family, skia_safe::FontStyle::normal())
            {
                let mut fallback_font = Font::new(typeface, font_config.size);
                fallback_font.set_subpixel(true);
                fallback_fonts.push(fallback_font);
            }
        }

        tracing::info!("✓ GPU rendering initialized (Direct3D 12)");

        Ok(Self {
            surface,
            direct_context,
            paint,
            font,
            fallback_fonts,
            width: render_context.width,
            height: render_context.height,
            hwnd,
        })
    }

    fn create_gpu_surface(
        width: u32,
        height: u32,
        _hwnd: HWND,
    ) -> Result<(Surface, skia_safe::gpu::DirectContext)> {
        use skia_safe::gpu::{DirectContext, SurfaceOrigin, d3d::BackendContext};
        use windows::Win32::Graphics::{Direct3D::D3D_FEATURE_LEVEL_11_0, Direct3D12::*, Dxgi::*};

        unsafe {
            let factory: IDXGIFactory4 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0))
                .context("Failed to create DXGI factory - D3D12 not available")?;

            let adapter: IDXGIAdapter1 =
                factory.EnumAdapters1(0).context("No GPU adapter found")?;

            let device: ID3D12Device = {
                let mut result = None;
                D3D12CreateDevice(&adapter, D3D_FEATURE_LEVEL_11_0, &mut result)
                    .context("Failed to create D3D12 device")?;
                result.context("D3D12 device is null")?
            };

            let queue_desc = D3D12_COMMAND_QUEUE_DESC {
                Type: D3D12_COMMAND_LIST_TYPE_DIRECT,
                Priority: 0,
                Flags: D3D12_COMMAND_QUEUE_FLAG_NONE,
                NodeMask: 0,
            };
            let command_queue: ID3D12CommandQueue = device
                .CreateCommandQueue(&queue_desc)
                .context("Failed to create command queue")?;

            let backend_context = BackendContext {
                adapter,
                device: device.clone(),
                queue: command_queue.clone(),
                memory_allocator: None,
                protected_context: skia_safe::gpu::Protected::No,
            };

            let mut direct_context = DirectContext::new_d3d(&backend_context, None)
                .ok_or_else(|| anyhow::anyhow!("Failed to create D3D DirectContext"))?;

            let image_info = skia_safe::ImageInfo::new(
                (width as i32, height as i32),
                skia_safe::ColorType::RGBA8888,
                skia_safe::AlphaType::Premul,
                None,
            );

            let surface = skia_safe::gpu::surfaces::render_target(
                &mut direct_context,
                skia_safe::gpu::Budgeted::Yes,
                &image_info,
                Some(1),
                SurfaceOrigin::TopLeft,
                None,
                false,
                None,
            )
            .ok_or_else(|| anyhow::anyhow!("Failed to create GPU render target surface"))?;

            Ok((surface, direct_context))
        }
    }

    pub fn draw_text_with_fallback(&mut self, text: &str, x: f32, y: f32, color: Color) {
        let canvas = self.surface.canvas();
        self.paint.set_color(to_skia_color(color));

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

    /// Present到窗口（通过GDI回读 - 临时方案）
    pub fn present(&mut self) -> Result<()> {
        use skia_safe::surfaces;
        use std::ptr;
        use windows::Win32::Graphics::Gdi::{
            BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleDC, CreateDIBSection,
            DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, HGDIOBJ, ReleaseDC, SRCCOPY,
            SelectObject,
        };

        // 刷新GPU命令
        self.direct_context.flush_and_submit();

        // 创建临时CPU surface用于回读
        let image_info = skia_safe::ImageInfo::new(
            (self.width as i32, self.height as i32),
            skia_safe::ColorType::BGRA8888,
            skia_safe::AlphaType::Premul,
            None,
        );

        let mut cpu_surface = surfaces::raster(&image_info, None, None)
            .ok_or_else(|| anyhow::anyhow!("Failed to create CPU surface for readback"))?;

        let image = self.surface.image_snapshot();
        cpu_surface.canvas().draw_image(&image, (0, 0), None);

        let pixmap = cpu_surface
            .peek_pixels()
            .ok_or_else(|| anyhow::anyhow!("Failed to peek pixels"))?;

        unsafe {
            let hdc = GetDC(Some(self.hwnd));
            if hdc.is_invalid() {
                return Ok(());
            }

            let mem_dc = CreateCompatibleDC(Some(hdc));
            if mem_dc.is_invalid() {
                let _ = ReleaseDC(Some(self.hwnd), hdc);
                return Ok(());
            }

            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: self.width as i32,
                    biHeight: -(self.height as i32),
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    biSizeImage: 0,
                    biXPelsPerMeter: 0,
                    biYPelsPerMeter: 0,
                    biClrUsed: 0,
                    biClrImportant: 0,
                },
                bmiColors: [Default::default()],
            };

            let mut bits: *mut std::ffi::c_void = ptr::null_mut();
            let hbitmap = CreateDIBSection(Some(hdc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0);

            if hbitmap.is_ok() && !bits.is_null() {
                let hbitmap = hbitmap.unwrap();

                let src_bytes = pixmap
                    .bytes()
                    .ok_or_else(|| anyhow::anyhow!("Failed to get bytes from pixmap"))?;
                let dst_pixels = std::slice::from_raw_parts_mut(bits as *mut u8, src_bytes.len());
                dst_pixels.copy_from_slice(src_bytes);

                let old_bitmap = SelectObject(mem_dc, HGDIOBJ(hbitmap.0));
                let _ = BitBlt(
                    hdc,
                    0,
                    0,
                    self.width as i32,
                    self.height as i32,
                    Some(mem_dc),
                    0,
                    0,
                    SRCCOPY,
                );
                SelectObject(mem_dc, old_bitmap);
                let _ = DeleteObject(HGDIOBJ(hbitmap.0));
            }
            let _ = DeleteDC(mem_dc);
            let _ = ReleaseDC(Some(self.hwnd), hdc);
        }
        Ok(())
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.width = width;
        self.height = height;

        if let Ok((surface, direct_context)) = Self::create_gpu_surface(width, height, self.hwnd) {
            self.surface = surface;
            self.direct_context = direct_context;
            tracing::debug!("GPU surface resized to {}x{}", width, height);
        } else {
            tracing::warn!("GPU surface resize failed");
        }
    }

    pub fn clear(&mut self, color: Color) {
        let canvas = self.surface.canvas();
        canvas.clear(to_skia_color(color));
    }

    pub fn draw_rect(&mut self, x: f32, y: f32, width: f32, height: f32, color: Color) {
        let canvas = self.surface.canvas();
        self.paint.set_color(to_skia_color(color));
        self.paint.set_style(skia_safe::PaintStyle::Fill);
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
        let canvas = self.surface.canvas();
        self.paint.set_color(to_skia_color(color));
        self.paint.set_style(skia_safe::PaintStyle::Fill);
        canvas.draw_round_rect(
            Rect::from_xywh(x, y, width, height),
            radius,
            radius,
            &self.paint,
        );
    }

    pub fn draw_line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, width: f32, color: Color) {
        let canvas = self.surface.canvas();
        self.paint.set_color(to_skia_color(color));
        self.paint.set_style(skia_safe::PaintStyle::Stroke);
        self.paint.set_stroke_width(width);
        self.paint.set_stroke_cap(skia_safe::PaintCap::Round);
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
        Ok(())
    }
}
