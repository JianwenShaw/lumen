//! CPU光栅化渲染实现

use anyhow::Result;
use lumen_core::Color;
use lumen_renderer::{FontConfig, RenderContext};
use skia_safe::surfaces;
use skia_safe::{Font, Paint, Rect, Surface};

use crate::utils::to_skia_color;

/// CPU光栅化渲染器
pub struct CpuRenderer {
    surface: Surface,
    paint: Paint,
    font: Font,
    fallback_fonts: Vec<Font>,
    width: u32,
    height: u32,
    #[cfg(target_os = "windows")]
    hwnd: windows::Win32::Foundation::HWND,
}

impl CpuRenderer {
    /// 创建CPU渲染器
    pub fn new(
        render_context: RenderContext,
        window_handle: lumen_renderer::NativeWindowHandle,
        font_config: FontConfig,
    ) -> Result<Self> {
        #[cfg(target_os = "windows")]
        {
            use anyhow::bail;
            use windows::Win32::Foundation::HWND;

            let hwnd = match window_handle {
                lumen_renderer::NativeWindowHandle::Windows(hwnd) => HWND(hwnd as _),
                _ => bail!("Invalid window handle for Windows"),
            };

            let image_info = skia_safe::ImageInfo::new(
                (render_context.width as i32, render_context.height as i32),
                skia_safe::ColorType::RGBA8888,
                skia_safe::AlphaType::Premul,
                None,
            );
            let surface = surfaces::raster(&image_info, None, None)
                .ok_or_else(|| anyhow::anyhow!("Failed to create CPU raster surface"))?;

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

            tracing::info!("✓ CPU raster rendering initialized");

            Ok(Self {
                surface,
                paint,
                font,
                fallback_fonts,
                width: render_context.width,
                height: render_context.height,
                hwnd,
            })
        }

        #[cfg(not(target_os = "windows"))]
        {
            anyhow::bail!("CPU renderer only supports Windows currently")
        }
    }

    /// 绘制文本（带字体回退）
    pub fn draw_text_with_fallback(&mut self, text: &str, x: f32, y: f32, color: Color) {
        let canvas = self.surface.canvas();
        self.paint.set_color(to_skia_color(color));
        // 文字绘制必须使用 Fill。
        // 否则如果上一笔绘制把 paint 切到 Stroke，这里会以描边方式画字导致发糊。
        self.paint.set_style(skia_safe::PaintStyle::Fill);

        let chars: Vec<char> = text.chars().collect();
        if chars.is_empty() {
            return;
        }

        // 预先选择每个字符的字体索引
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

        // 按相同字体段绘制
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

    /// Present到窗口（Windows GDI）
    #[cfg(target_os = "windows")]
    pub fn present(&mut self) -> Result<()> {
        use std::ptr;
        use windows::Win32::Graphics::Gdi::{
            BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleDC, CreateDIBSection,
            DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, HGDIOBJ, ReleaseDC, SRCCOPY,
            SelectObject,
        };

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

            if hbitmap.is_err() || bits.is_null() {
                let _ = DeleteDC(mem_dc);
                let _ = ReleaseDC(Some(self.hwnd), hdc);
                return Ok(());
            }
            let hbitmap = hbitmap.unwrap();

            let image = self.surface.image_snapshot();
            let info = skia_safe::ImageInfo::new(
                (self.width as i32, self.height as i32),
                skia_safe::ColorType::BGRA8888,
                skia_safe::AlphaType::Premul,
                None,
            );

            let row_bytes = self.width as usize * 4;
            if image.read_pixels(
                &info,
                std::slice::from_raw_parts_mut(bits as *mut u8, row_bytes * self.height as usize),
                row_bytes,
                (0, 0),
                skia_safe::image::CachingHint::Allow,
            ) {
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
            }

            let _ = DeleteObject(HGDIOBJ(hbitmap.0));
            let _ = DeleteDC(mem_dc);
            let _ = ReleaseDC(Some(self.hwnd), hdc);
        }
        Ok(())
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.width = width;
        self.height = height;

        let image_info = skia_safe::ImageInfo::new(
            (width as i32, height as i32),
            skia_safe::ColorType::RGBA8888,
            skia_safe::AlphaType::Premul,
            None,
        );

        if let Some(surface) = surfaces::raster(&image_info, None, None) {
            self.surface = surface;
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
        self.font
            .set_edging(skia_safe::font::Edging::SubpixelAntiAlias);
        self.font.set_hinting(skia_safe::FontHinting::Full);
        Ok(())
    }
}
