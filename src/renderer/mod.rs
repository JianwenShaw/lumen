//! 渲染层抽象
//! 
//! 定义渲染器接口，支持 Skia/WGPU 切换

use anyhow::Result;

pub mod skia;
pub mod text;
pub mod glyph_cache;
pub mod compositor;

// 重新导出
pub use skia::SkiaRenderer;

/// 渲染上下文
/// 
/// 包含渲染所需的基本信息
pub struct RenderContext {
    pub width: u32,
    pub height: u32,
    pub scale_factor: f32,
}

/// 颜色定义
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }
    
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self::new(r, g, b, 255)
    }
    
    pub const BLACK: Color = Color::rgb(0, 0, 0);
    pub const WHITE: Color = Color::rgb(255, 255, 255);
}

/// 字体配置
#[derive(Debug, Clone)]
pub struct FontConfig {
    pub family: String,
    pub size: f32,
    pub weight: FontWeight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontWeight {
    Normal,
    Bold,
}

/// 渲染器抽象
/// 
/// 这个 trait 定义了渲染系统的核心接口，可以由不同的实现提供：
/// - SkiaRenderer: 基于 Skia 的高质量渲染
/// - WgpuRenderer: 基于 WGPU 的高性能渲染（未来）
pub trait Renderer {
    /// 创建渲染器
    fn new(context: RenderContext, window_handle: super::ui::NativeWindowHandle) -> Result<Self>
    where
        Self: Sized;
    
    /// 调整渲染器尺寸
    fn resize(&mut self, width: u32, height: u32);
    
    /// 开始一帧渲染
    fn begin_frame(&mut self);
    
    /// 清空画布
    fn clear(&mut self, color: Color);
    
    /// 绘制文本
    fn draw_text(&mut self, text: &str, x: f32, y: f32, color: Color);
    
    /// 绘制矩形
    fn draw_rect(&mut self, x: f32, y: f32, width: f32, height: f32, color: Color);
    
    /// 绘制圆角矩形
    fn draw_rounded_rect(
        &mut self,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        radius: f32,
        color: Color,
    );
    
    /// 结束帧渲染并显示到屏幕
    fn end_frame(&mut self) -> Result<()>;
    
    /// 设置字体
    fn set_font(&mut self, config: FontConfig) -> Result<()>;
}
