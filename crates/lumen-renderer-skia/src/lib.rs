//! Skia 渲染器实现

use anyhow::Result;
use lumen_core::Color;
use lumen_renderer::{FontConfig, NativeWindowHandle, RenderContext, Renderer};

mod backend;
mod cpu;
mod utils;

#[cfg(target_os = "windows")]
mod windows_gpu;

pub use backend::RenderBackend;

/// Skia渲染器配置选项
#[derive(Debug, Clone, Copy)]
pub struct SkiaRendererOptions {
    /// 是否启用垂直同步（vsync）
    pub vsync: bool,
}

impl Default for SkiaRendererOptions {
    fn default() -> Self {
        Self { vsync: true }
    }
}

/// Skia 渲染器（支持GPU和CPU模式）
pub struct SkiaRenderer {
    backend: RendererBackend,
}

/// 内部渲染后端枚举
enum RendererBackend {
    #[cfg(target_os = "windows")]
    WindowsGpu(windows_gpu::WindowsGpuRenderer),
    Cpu(cpu::CpuRenderer),
}

impl SkiaRenderer {
    /// 使用指定的渲染后端和字体配置创建渲染器
    pub fn new_with_backend(
        render_context: RenderContext,
        window_handle: NativeWindowHandle,
        font_config: FontConfig,
        preferred_backend: RenderBackend,
    ) -> Result<Self> {
        Self::new_with_backend_and_options(
            render_context,
            window_handle,
            font_config,
            preferred_backend,
            SkiaRendererOptions::default(),
        )
    }

    /// 使用指定的渲染后端、字体配置与选项创建渲染器
    pub fn new_with_backend_and_options(
        render_context: RenderContext,
        window_handle: NativeWindowHandle,
        font_config: FontConfig,
        preferred_backend: RenderBackend,
        options: SkiaRendererOptions,
    ) -> Result<Self> {
        // 尝试按照用户偏好创建渲染器
        let backend = match preferred_backend {
            RenderBackend::Gpu => {
                #[cfg(target_os = "windows")]
                {
                    match windows_gpu::WindowsGpuRenderer::new(
                        render_context.clone(),
                        window_handle,
                        font_config.clone(),
                        options.vsync,
                    ) {
                        Ok(renderer) => {
                            tracing::info!("Using GPU rendering backend");
                            RendererBackend::WindowsGpu(renderer)
                        }
                        Err(e) => {
                            tracing::warn!("GPU backend failed: {}, falling back to CPU", e);
                            let cpu_renderer =
                                cpu::CpuRenderer::new(render_context, window_handle, font_config)?;
                            RendererBackend::Cpu(cpu_renderer)
                        }
                    }
                }

                #[cfg(not(target_os = "windows"))]
                {
                    tracing::warn!("GPU rendering not available on this platform, using CPU");
                    let cpu_renderer =
                        cpu::CpuRenderer::new(render_context, window_handle, font_config)?;
                    RendererBackend::Cpu(cpu_renderer)
                }
            }
            RenderBackend::Cpu => {
                tracing::info!("Using CPU rendering backend (as configured)");
                let cpu_renderer =
                    cpu::CpuRenderer::new(render_context, window_handle, font_config)?;
                RendererBackend::Cpu(cpu_renderer)
            }
        };

        Ok(Self { backend })
    }
}

impl Renderer for SkiaRenderer {
    fn new(render_context: RenderContext, window_handle: NativeWindowHandle) -> Result<Self> {
        // 默认使用CPU渲染（更稳定）
        Self::new_with_backend(
            render_context,
            window_handle,
            FontConfig::default(),
            RenderBackend::Cpu,
        )
    }

    fn resize(&mut self, width: u32, height: u32) {
        match &mut self.backend {
            #[cfg(target_os = "windows")]
            RendererBackend::WindowsGpu(renderer) => renderer.resize(width, height),
            RendererBackend::Cpu(renderer) => renderer.resize(width, height),
        }
    }

    fn begin_frame(&mut self) {
        // 准备开始绘制
    }

    fn clear(&mut self, color: Color) {
        match &mut self.backend {
            #[cfg(target_os = "windows")]
            RendererBackend::WindowsGpu(renderer) => renderer.clear(color),
            RendererBackend::Cpu(renderer) => renderer.clear(color),
        }
    }

    fn draw_text(&mut self, text: &str, x: f32, y: f32, color: Color) {
        match &mut self.backend {
            #[cfg(target_os = "windows")]
            RendererBackend::WindowsGpu(renderer) => {
                renderer.draw_text_with_fallback(text, x, y, color)
            }
            RendererBackend::Cpu(renderer) => renderer.draw_text_with_fallback(text, x, y, color),
        }
    }

    fn draw_rect(&mut self, x: f32, y: f32, width: f32, height: f32, color: Color) {
        match &mut self.backend {
            #[cfg(target_os = "windows")]
            RendererBackend::WindowsGpu(renderer) => renderer.draw_rect(x, y, width, height, color),
            RendererBackend::Cpu(renderer) => renderer.draw_rect(x, y, width, height, color),
        }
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
        match &mut self.backend {
            #[cfg(target_os = "windows")]
            RendererBackend::WindowsGpu(renderer) => {
                renderer.draw_rounded_rect(x, y, width, height, radius, color)
            }
            RendererBackend::Cpu(renderer) => {
                renderer.draw_rounded_rect(x, y, width, height, radius, color)
            }
        }
    }

    fn draw_line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, width: f32, color: Color) {
        match &mut self.backend {
            #[cfg(target_os = "windows")]
            RendererBackend::WindowsGpu(renderer) => {
                renderer.draw_line(x1, y1, x2, y2, width, color)
            }
            RendererBackend::Cpu(renderer) => renderer.draw_line(x1, y1, x2, y2, width, color),
        }
    }

    fn end_frame(&mut self) -> Result<()> {
        match &mut self.backend {
            #[cfg(target_os = "windows")]
            RendererBackend::WindowsGpu(renderer) => renderer.present(),
            RendererBackend::Cpu(renderer) => renderer.present(),
        }
    }

    fn set_font(&mut self, config: FontConfig) -> Result<()> {
        match &mut self.backend {
            #[cfg(target_os = "windows")]
            RendererBackend::WindowsGpu(renderer) => renderer.set_font(config),
            RendererBackend::Cpu(renderer) => renderer.set_font(config),
        }
    }
}
