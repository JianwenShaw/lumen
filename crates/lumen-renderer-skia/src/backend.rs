//! 渲染后端类型定义

/// 渲染后端类型
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderBackend {
    /// GPU加速（Windows: D3D12, macOS: Metal, Linux: Vulkan）
    Gpu,
    /// CPU光栅化
    Cpu,
}

impl RenderBackend {
    /// 从配置字符串解析
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "gpu" => Some(Self::Gpu),
            "cpu" => Some(Self::Cpu),
            _ => None,
        }
    }

    /// 转换为字符串
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Gpu => "gpu",
            Self::Cpu => "cpu",
        }
    }
}
