//! Skia 渲染器实现

use anyhow::{Context, Result, bail};
use lumen_core::Color;
use lumen_renderer::{FontConfig, NativeWindowHandle, RenderContext, Renderer};
use skia_safe::surfaces;
use skia_safe::{Font, Paint, Rect, Surface};

#[cfg(target_os = "windows")]
use windows::Win32::Foundation::HWND;

/// Skia 渲染器
pub struct SkiaRenderer {
    surface: Surface,
    paint: Paint,
    font: Font,
    fallback_fonts: Vec<Font>,
    width: u32,
    height: u32,
    #[cfg(target_os = "windows")]
    hwnd: HWND,
}

impl SkiaRenderer {
    /// 使用指定的字体配置创建渲染器
    pub fn new_with_font_config(
        render_context: RenderContext,
        window_handle: NativeWindowHandle,
        font_config: FontConfig,
    ) -> Result<Self> {
        #[cfg(target_os = "windows")]
        {
            let hwnd = match window_handle {
                NativeWindowHandle::Windows(hwnd) => HWND(hwnd as _),
                _ => bail!("Invalid window handle for Windows"),
            };

            // 创建渲染表面 - 目前使用CPU渲染
            // TODO: 实现正确的D3D GPU加速
            let image_info = skia_safe::ImageInfo::new(
                (render_context.width as i32, render_context.height as i32),
                skia_safe::ColorType::RGBA8888,
                skia_safe::AlphaType::Premul,
                None,
            );

            let surface =
                surfaces::raster(&image_info, None, None).context("Failed to create surface")?;

            // 创建默认绘制对象
            let mut paint = Paint::default();
            paint.set_anti_alias(true);

            // 创建字体回退链 - 从配置读取
            let font_mgr = skia_safe::FontMgr::new();
            let font_size = font_config.size;

            // 主字体
            let primary_typeface = font_mgr
                .match_family_style(&font_config.family, skia_safe::FontStyle::normal())
                .unwrap_or_else(|| {
                    font_mgr
                        .legacy_make_typeface(None, skia_safe::FontStyle::normal())
                        .unwrap()
                });
            let mut font = Font::new(primary_typeface, font_size);
            font.set_subpixel(true);

            // 备用字体：从配置中的 fallback 列表创建
            let mut fallback_fonts = Vec::new();
            for family in &font_config.fallback_families {
                if let Some(typeface) =
                    font_mgr.match_family_style(family, skia_safe::FontStyle::normal())
                {
                    let mut fallback_font = Font::new(typeface, font_size);
                    fallback_font.set_subpixel(true);
                    fallback_fonts.push(fallback_font);
                }
            }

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
            bail!("Skia renderer only supports Windows for now")
        }
    }
}

impl Renderer for SkiaRenderer {
    fn new(render_context: RenderContext, window_handle: NativeWindowHandle) -> Result<Self> {
        // 使用默认字体配置
        Self::new_with_font_config(render_context, window_handle, FontConfig::default())
    }

    fn resize(&mut self, width: u32, height: u32) {
        self.width = width;
        self.height = height;

        // 重新创建表面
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

    fn begin_frame(&mut self) {
        // 准备开始绘制
    }

    fn clear(&mut self, color: Color) {
        let canvas = self.surface.canvas();
        canvas.clear(to_skia_color(color));
    }

    fn draw_text(&mut self, text: &str, x: f32, y: f32, color: Color) {
        let canvas = self.surface.canvas();
        self.paint.set_color(to_skia_color(color));

        // 优化的字体回退渲染 - 按段绘制相同字体的文本
        let chars: Vec<char> = text.chars().collect();
        if chars.is_empty() {
            return;
        }

        // 预先选择每个字符的字体索引
        let font_indices: Vec<usize> = chars
            .iter()
            .map(|&ch| {
                // 检查主字体
                let typeface = self.font.typeface();
                if typeface.unichar_to_glyph(ch as i32) != 0 {
                    return 0; // 主字体
                }

                // 检查备用字体
                for (idx, fallback_font) in self.fallback_fonts.iter().enumerate() {
                    let tf = fallback_font.typeface();
                    if tf.unichar_to_glyph(ch as i32) != 0 {
                        return idx + 1; // 备用字体索引 + 1
                    }
                }

                0 // 默认使用主字体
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
                let run_end = if is_last { i + 1 } else { i + 1 };
                let run_text: String = chars[run_start..run_end].iter().collect();

                // 选择字体
                let font = if current_font_idx == 0 {
                    &self.font
                } else {
                    &self.fallback_fonts[current_font_idx - 1]
                };

                // 绘制文本段
                let width = font.measure_str(&run_text, Some(&self.paint)).0;
                canvas.draw_str(&run_text, (current_x, y), font, &self.paint);
                current_x += width;

                run_start = run_end;
            }
        }
    }

    fn draw_rect(&mut self, x: f32, y: f32, width: f32, height: f32, color: Color) {
        let canvas = self.surface.canvas();
        self.paint.set_color(to_skia_color(color));
        self.paint.set_style(skia_safe::PaintStyle::Fill);

        let rect = Rect::from_xywh(x, y, width, height);
        canvas.draw_rect(rect, &self.paint);
    }

    fn draw_rounded_rect(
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

        let rect = Rect::from_xywh(x, y, width, height);
        canvas.draw_round_rect(rect, radius, radius, &self.paint);
    }

    fn end_frame(&mut self) -> Result<()> {
        // 将 Surface 的内容显示到窗口
        #[cfg(target_os = "windows")]
        {
            use std::ptr;
            use windows::Win32::Graphics::Gdi::{
                BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleDC, CreateDIBSection,
                DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, HGDIOBJ, ReleaseDC, SRCCOPY,
                SelectObject,
            };

            unsafe {
                // 获取窗口 DC
                let hdc = GetDC(Some(self.hwnd));
                if hdc.is_invalid() {
                    return Ok(()); // 忽略错误，继续运行
                }

                // 创建内存 DC
                let mem_dc = CreateCompatibleDC(Some(hdc));
                if mem_dc.is_invalid() {
                    let _ = ReleaseDC(Some(self.hwnd), hdc);
                    return Ok(());
                }

                // 准备 BITMAPINFO
                let bmi = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: self.width as i32,
                        biHeight: -(self.height as i32), // 负值表示 top-down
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

                // 创建 DIB Section
                let mut bits: *mut std::ffi::c_void = ptr::null_mut();
                let hbitmap = CreateDIBSection(Some(hdc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0);

                if hbitmap.is_err() {
                    let _ = DeleteDC(mem_dc);
                    let _ = ReleaseDC(Some(self.hwnd), hdc);
                    return Ok(());
                }
                let hbitmap = hbitmap.unwrap();
                if bits.is_null() {
                    let _ = DeleteDC(mem_dc);
                    let _ = ReleaseDC(Some(self.hwnd), hdc);
                    return Ok(());
                }

                // 获取 Skia Surface 的像素数据
                let image = self.surface.image_snapshot();
                let info = skia_safe::ImageInfo::new(
                    (self.width as i32, self.height as i32),
                    skia_safe::ColorType::BGRA8888, // Windows 使用 BGRA
                    skia_safe::AlphaType::Premul,
                    None,
                );

                let row_bytes = self.width as usize * 4;
                if image.read_pixels(
                    &info,
                    std::slice::from_raw_parts_mut(
                        bits as *mut u8,
                        row_bytes * self.height as usize,
                    ),
                    row_bytes,
                    (0, 0),
                    skia_safe::image::CachingHint::Allow,
                ) {
                    // 选择 bitmap 到 DC
                    let old_bitmap = SelectObject(mem_dc, HGDIOBJ(hbitmap.0));

                    // 复制到窗口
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

                    // 清理
                    SelectObject(mem_dc, old_bitmap);
                }

                // 清理资源
                let _ = DeleteObject(HGDIOBJ(hbitmap.0));
                let _ = DeleteDC(mem_dc);
                let _ = ReleaseDC(Some(self.hwnd), hdc);
            }
        }

        Ok(())
    }

    fn set_font(&mut self, config: FontConfig) -> Result<()> {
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

/// 将我们的 Color 转换为 Skia Color
fn to_skia_color(color: Color) -> skia_safe::Color {
    skia_safe::Color::from_argb(color.a, color.r, color.g, color.b)
}
