//! 渲染配置类型

/// 渲染上下文
/// 
/// 包含渲染所需的基本信息
#[derive(Debug, Clone)]
pub struct RenderContext {
    pub width: u32,
    pub height: u32,
    pub scale_factor: f32,
}

/// 字体配置
#[derive(Debug, Clone)]
pub struct FontConfig {
    pub family: String,
    pub size: f32,
    pub weight: FontWeight,
}

/// 字体粗细
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontWeight {
    Normal,
    Bold,
}
