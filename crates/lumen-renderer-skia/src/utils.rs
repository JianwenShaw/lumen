//! 工具函数

use lumen_core::Color;

/// 将我们的 Color 转换为 Skia Color
pub fn to_skia_color(color: Color) -> skia_safe::Color {
    skia_safe::Color::from_argb(color.a, color.r, color.g, color.b)
}
