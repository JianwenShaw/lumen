//! 颜色工具

use crate::renderer::Color;

/// 从 RGB 值创建颜色
pub fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::rgb(r, g, b)
}

/// 从 RGBA 值创建颜色
pub fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color {
    Color::new(r, g, b, a)
}

/// 从十六进制字符串解析颜色 (e.g., "#FF0000")
pub fn from_hex(hex: &str) -> Option<Color> {
    let hex = hex.strip_prefix('#')?;
    
    if hex.len() != 6 {
        return None;
    }
    
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    
    Some(Color::rgb(r, g, b))
}
