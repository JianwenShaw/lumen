//! Lumen Renderer - 渲染抽象层
//! 
//! 定义渲染器的trait接口，允许不同的渲染后端实现

use anyhow::Result;
use lumen_core::Color;

pub mod config;

pub use config::{FontConfig, FontWeight, RenderContext};

/// 渲染器抽象trait
/// 
/// 这个 trait 定义了渲染系统的核心接口，可以由不同的实现提供：
/// - SkiaRenderer: 基于 Skia 的高质量渲染
/// - WgpuRenderer: 基于 WGPU 的高性能渲染（未来）
pub trait Renderer {
    /// 创建渲染器
    /// 
    /// # 参数
    /// - `context`: 渲染上下文（窗口尺寸等）
    /// - `window_handle`: 原生窗口句柄
    fn new(context: RenderContext, window_handle: NativeWindowHandle) -> Result<Self>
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
    
    /// 绘制线条
    fn draw_line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, width: f32, color: Color);
    
    /// 结束帧渲染并显示到屏幕
    fn end_frame(&mut self) -> Result<()>;
    
    /// 设置字体
    fn set_font(&mut self, config: FontConfig) -> Result<()>;
}

/// 原生窗口句柄
#[derive(Debug, Clone, Copy)]
pub enum NativeWindowHandle {
    Windows(isize),
    #[allow(dead_code)]
    Unsupported,
}
