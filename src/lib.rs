//! Lumen Terminal - 核心抽象层
//!
//! 这个模块定义了所有关键的 trait 接口，确保底层实现可以随时替换

pub mod renderer;
pub mod system;
pub mod terminal;
pub mod ui;
pub mod utils;

// 重新导出关键类型
pub use renderer::{RenderContext, Renderer};
pub use system::PtyBackend;
pub use terminal::TerminalBackend;
pub use ui::{EventResponse, WindowBackend, WindowEvent};
