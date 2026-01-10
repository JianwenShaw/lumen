//! Lumen Core - 核心类型定义
//!
//! 提供所有其他crate共享的基础类型

pub mod color;
pub mod error;

pub use color::Color;
pub use error::{Error, Result};
