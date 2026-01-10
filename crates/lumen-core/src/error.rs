//! 错误类型定义

use std::fmt;

/// Lumen错误类型
#[derive(Debug)]
pub enum Error {
    /// 渲染错误
    Render(String),
    /// 窗口错误
    Window(String),
    /// 终端错误
    Terminal(String),
    /// 系统错误
    System(String),
    /// 其他错误
    Other(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Render(msg) => write!(f, "Render error: {}", msg),
            Error::Window(msg) => write!(f, "Window error: {}", msg),
            Error::Terminal(msg) => write!(f, "Terminal error: {}", msg),
            Error::System(msg) => write!(f, "System error: {}", msg),
            Error::Other(msg) => write!(f, "Error: {}", msg),
        }
    }
}

impl std::error::Error for Error {}

/// Result类型别名
pub type Result<T> = std::result::Result<T, Error>;
