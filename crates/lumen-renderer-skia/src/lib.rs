//! Skia 渲染器实现

use anyhow::{bail, Context, Result};
use lumen_core::Color;
use lumen_renderer::{FontConfig, NativeWindowHandle, RenderContext, Renderer};
use skia_safe::surfaces;
use skia_safe::{Font, Paint, Rect, Surface};

/// Skia 渲染器
pub struct SkiaRenderer {
    surface: Surface,
    paint: Paint,
    font: Font,
    width: u32,
    height: u32,
}

impl Renderer for SkiaRenderer {
    fn new(render_context: RenderContext, window_handle: NativeWindowHandle) -> Result<Self> {
        #[cfg(target_os = "windows")]
        {
            let _hwnd = match window_handle {
                NativeWindowHandle::Windows(hwnd) => hwnd,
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

            // 创建默认字体
            let font_mgr = skia_safe::FontMgr::new();
            let typeface = font_mgr
                .match_family_style("Consolas", skia_safe::FontStyle::normal())
                .unwrap_or_else(|| {
                    font_mgr
                        .legacy_make_typeface(None, skia_safe::FontStyle::normal())
                        .unwrap()
                });
            let mut font = Font::new(typeface, 14.0);
            font.set_subpixel(true);

            Ok(Self {
                surface,
                paint,
                font,
                width: render_context.width,
                height: render_context.height,
            })
        }

        #[cfg(not(target_os = "windows"))]
        {
            bail!("Skia renderer only supports Windows for now")
        }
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
        canvas.draw_str(text, (x, y), &self.font, &self.paint);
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
        // Surface 会自动刷新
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
