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
    /// 字体回退列表 - 当主字体不支持某些字符时使用
    pub fallback_families: Vec<String>,
}

impl Default for FontConfig {
    fn default() -> Self {
        Self::platform_default()
    }
}

impl FontConfig {
    /// 获取平台特定的默认字体配置
    pub fn platform_default() -> Self {
        #[cfg(target_os = "windows")]
        {
            Self {
                family: "Consolas".to_string(),
                size: 18.0,
                weight: FontWeight::Normal,
                fallback_families: vec![
                    "Courier New".to_string(),
                    "Microsoft YaHei UI".to_string(),
                    "Microsoft YaHei".to_string(),
                    "Segoe UI Emoji".to_string(),
                    "Segoe UI Symbol".to_string(),
                    "Arial Unicode MS".to_string(),
                    "Segoe UI".to_string(),
                ],
            }
        }

        #[cfg(target_os = "macos")]
        {
            Self {
                family: "Menlo".to_string(),
                size: 18.0,
                weight: FontWeight::Normal,
                fallback_families: vec![
                    "Monaco".to_string(),
                    "SF Pro".to_string(),
                    "PingFang SC".to_string(),
                    "Apple Color Emoji".to_string(),
                    "Helvetica Neue".to_string(),
                ],
            }
        }

        #[cfg(target_os = "linux")]
        {
            Self {
                family: "DejaVu Sans Mono".to_string(),
                size: 18.0,
                weight: FontWeight::Normal,
                fallback_families: vec![
                    "Liberation Mono".to_string(),
                    "Courier New".to_string(),
                    "Noto Sans CJK SC".to_string(),
                    "Noto Color Emoji".to_string(),
                    "DejaVu Sans".to_string(),
                    "FreeSans".to_string(),
                ],
            }
        }

        #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
        {
            Self {
                family: "monospace".to_string(),
                size: 18.0,
                weight: FontWeight::Normal,
                fallback_families: vec!["sans-serif".to_string()],
            }
        }
    }
}

/// 字体粗细
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontWeight {
    Normal,
    Bold,
}
