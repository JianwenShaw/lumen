//! UI 层抽象 - 窗口和事件处理
//!
//! 这个模块定义了窗口后端的抽象接口，可以切换 winit/windows-rs

use anyhow::Result;
use lumen_renderer::NativeWindowHandle;

pub mod input;
pub mod tabstrip;
pub mod titlebar;
pub mod window;

// 重新导出
pub use tabstrip::{
    TABSTRIP_HEIGHT, Tab, TabStripAction, TabStripState, render_tabstrip_scaled, tabstrip_height,
};
pub use titlebar::{
    TITLEBAR_HEIGHT, TitlebarAction, TitlebarButton, TitlebarState, render_titlebar,
    render_titlebar_scaled, titlebar_height,
};
pub use window::WinitBackend;
pub use winit::window::Window as WinitWindow;

pub use input::{Action as UiAction, match_action as match_keybinding_action, normalize_keybinding_str};

/// 窗口事件
#[derive(Debug, Clone)]
pub enum WindowEvent {
    /// 窗口大小改变
    Resized { width: u32, height: u32 },

    /// 需要重绘
    RedrawRequested,

    /// 窗口关闭请求
    CloseRequested,

    /// 鼠标移动
    MouseMove { x: f64, y: f64 },

    /// 鼠标按钮
    MouseButton {
        button: MouseButton,
        pressed: bool,
        x: f64,
        y: f64,
    },

    /// 键盘输入
    KeyboardInput { key: Key, pressed: bool },

    /// 字符输入
    ReceivedCharacter(char),

    /// 滚轮滚动
    MouseWheel { delta: f32 },

    /// 焦点改变
    Focused(bool),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Key {
    pub code: KeyCode,
    pub modifiers: Modifiers,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyCode {
    Character(char),
    Enter,
    Backspace,
    Tab,
    Escape,
    Up,
    Down,
    Left,
    Right,
    // ... 更多按键
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Modifiers {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub logo: bool,
}

/// 事件处理结果
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventResponse {
    /// 继续事件循环
    Continue,

    /// 请求重绘
    Redraw,

    /// 退出应用
    Exit,
}

/// 窗口后端抽象
///
/// 这个 trait 定义了窗口系统的核心接口，可以由不同的实现提供：
/// - WinitBackend: 基于 winit 的跨平台实现
/// - WindowsRsBackend: 基于 windows-rs 的 Windows 原生实现
pub trait WindowBackend: Sized {
    /// 创建窗口
    fn new(title: &str, width: u32, height: u32) -> Result<Self>;

    /// 获取原生窗口句柄（用于 Skia 渲染）
    fn native_handle(&self) -> NativeWindowHandle;

    /// 获取窗口尺寸
    fn size(&self) -> (u32, u32);

    /// 获取窗口DPI缩放因子
    fn scale_factor(&self) -> f32;

    /// 设置窗口标题
    fn set_title(&mut self, title: &str);

    /// 设置窗口透明度
    fn set_transparent(&mut self, transparent: bool) -> Result<()>;

    /// 请求重绘
    fn request_redraw(&self);

    /// 开始拖动窗口
    fn drag_window(&self) -> Result<()>;

    /// 运行事件循环
    ///
    /// 这个方法会阻塞，直到窗口关闭
    fn run<F>(self, event_handler: F) -> Result<()>
    where
        F: FnMut(WindowEvent, &WinitWindow) -> EventResponse + 'static;
}
