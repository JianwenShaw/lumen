//! Winit 窗口后端实现

use super::{EventResponse, Key, KeyCode, Modifiers, MouseButton, WindowBackend, WindowEvent};
use anyhow::{Context, Result};
use lumen_renderer::NativeWindowHandle;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::sync::{Arc, Mutex};
use winit::{
    application::ApplicationHandler,
    event::{ElementState, MouseButton as WinitMouseButton, WindowEvent as WinitWindowEvent},
    event_loop::{ActiveEventLoop, EventLoop},
    window::{Window, WindowAttributes},
};

/// Winit 窗口后端
pub struct WinitBackend {
    window: Arc<Window>,
    event_loop: Option<EventLoop<()>>,
}

impl WindowBackend for WinitBackend {
    fn new(title: &str, width: u32, height: u32) -> Result<Self> {
        let event_loop = EventLoop::new().context("Failed to create event loop")?;

        let window_attributes = WindowAttributes::default()
            .with_title(title)
            .with_inner_size(winit::dpi::PhysicalSize::new(width, height))
            .with_decorations(false) // 禁用系统装饰栏，使用自定义
            .with_transparent(true); // 启用透明度支持

        // 在事件循环外创建窗口（保持与渲染器初始化的兼容性）
        // 注意：这需要在进入事件循环前完成窗口和渲染器的设置
        #[allow(deprecated)]
        let window = event_loop
            .create_window(window_attributes)
            .context("Failed to create window")?;

        // 在Windows上设置圆角窗口
        #[cfg(target_os = "windows")]
        if let Ok(handle) = window.window_handle() {
            if let raw_window_handle::RawWindowHandle::Win32(win32_handle) = handle.as_raw() {
                use windows::Win32::Foundation::HWND;
                use windows::Win32::Graphics::Dwm::*;
                unsafe {
                    let hwnd = HWND(win32_handle.hwnd.get() as _);
                    // 设置圆角窗口（Windows 11）
                    let preference = DWM_WINDOW_CORNER_PREFERENCE(DWMWCP_ROUND.0);
                    let _ = DwmSetWindowAttribute(
                        hwnd,
                        DWMWA_WINDOW_CORNER_PREFERENCE,
                        &preference as *const _ as _,
                        std::mem::size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
                    );
                }
            }
        }

        Ok(Self {
            window: Arc::new(window),
            event_loop: Some(event_loop),
        })
    }

    fn native_handle(&self) -> NativeWindowHandle {
        #[cfg(target_os = "windows")]
        {
            if let Ok(handle) = self.window.window_handle() {
                if let RawWindowHandle::Win32(win32_handle) = handle.as_raw() {
                    return NativeWindowHandle::Windows(win32_handle.hwnd.get());
                }
            }
        }

        NativeWindowHandle::Unsupported
    }

    fn size(&self) -> (u32, u32) {
        let size = self.window.inner_size();
        (size.width, size.height)
    }

    fn scale_factor(&self) -> f32 {
        self.window.scale_factor() as f32
    }

    fn set_title(&mut self, title: &str) {
        self.window.set_title(title);
    }

    fn set_transparent(&mut self, transparent: bool) -> Result<()> {
        #[cfg(target_os = "windows")]
        {
            if let Ok(handle) = self.window.window_handle() {
                if let RawWindowHandle::Win32(win32_handle) = handle.as_raw() {
                    use windows::Win32::Foundation::HWND;
                    use windows::Win32::Graphics::Dwm::*;
                    unsafe {
                        let hwnd = HWND(win32_handle.hwnd.get() as _);
                        let _ = DwmEnableBlurBehindWindow(
                            hwnd,
                            &DWM_BLURBEHIND {
                                dwFlags: DWM_BB_ENABLE,
                                fEnable: transparent.into(),
                                ..Default::default()
                            },
                        );
                    }
                }
            }
        }
        Ok(())
    }

    fn request_redraw(&self) {
        self.window.request_redraw();
    }

    fn drag_window(&self) -> Result<()> {
        self.window.drag_window().context("Failed to drag window")
    }

    fn run<F>(mut self, event_handler: F) -> Result<()>
    where
        F: FnMut(WindowEvent, &Window) -> EventResponse + 'static,
    {
        let event_loop = self
            .event_loop
            .take()
            .context("Event loop already consumed")?;

        let window = self.window.clone();
        let event_handler = Arc::new(Mutex::new(event_handler));

        struct AppHandler<F>
        where
            F: FnMut(WindowEvent, &Window) -> EventResponse + 'static,
        {
            window: Arc<Window>,
            event_handler: Arc<Mutex<F>>,
            cursor_position: Arc<Mutex<(f64, f64)>>,
            modifiers: Modifiers,
        }

        impl<F> ApplicationHandler for AppHandler<F>
        where
            F: FnMut(WindowEvent, &Window) -> EventResponse + 'static,
        {
            fn resumed(&mut self, _event_loop: &ActiveEventLoop) {
                // 窗口已在 new() 中创建
            }

            fn window_event(
                &mut self,
                event_loop: &ActiveEventLoop,
                _window_id: winit::window::WindowId,
                event: WinitWindowEvent,
            ) {
                let custom_event = match event {
                    WinitWindowEvent::ModifiersChanged(m) => {
                        // winit 的 ModifiersState 可直接取当前状态
                        self.modifiers = Modifiers {
                            ctrl: m.state().control_key(),
                            shift: m.state().shift_key(),
                            alt: m.state().alt_key(),
                            logo: m.state().super_key(),
                        };
                        None
                    }
                    WinitWindowEvent::Resized(size) => Some(WindowEvent::Resized {
                        width: size.width,
                        height: size.height,
                    }),

                    WinitWindowEvent::CloseRequested => Some(WindowEvent::CloseRequested),

                    WinitWindowEvent::RedrawRequested => Some(WindowEvent::RedrawRequested),

                    WinitWindowEvent::CursorMoved { position, .. } => {
                        *self.cursor_position.lock().unwrap() = (position.x, position.y);
                        Some(WindowEvent::MouseMove {
                            x: position.x,
                            y: position.y,
                        })
                    }

                    WinitWindowEvent::MouseInput { state, button, .. } => {
                        let button = match button {
                            WinitMouseButton::Left => MouseButton::Left,
                            WinitMouseButton::Right => MouseButton::Right,
                            WinitMouseButton::Middle => MouseButton::Middle,
                            _ => return,
                        };
                        let (x, y) = *self.cursor_position.lock().unwrap();
                        Some(WindowEvent::MouseButton {
                            button,
                            pressed: state == ElementState::Pressed,
                            x,
                            y,
                        })
                    }

                    WinitWindowEvent::KeyboardInput { event, .. } => {
                        use winit::keyboard::{Key as WinitKey, NamedKey};

                        let code = match &event.logical_key {
                            WinitKey::Character(s) => s.chars().next().map(KeyCode::Character),
                            WinitKey::Named(NamedKey::Enter) => Some(KeyCode::Enter),
                            WinitKey::Named(NamedKey::Backspace) => Some(KeyCode::Backspace),
                            WinitKey::Named(NamedKey::Tab) => Some(KeyCode::Tab),
                            WinitKey::Named(NamedKey::Escape) => Some(KeyCode::Escape),
                            WinitKey::Named(NamedKey::ArrowUp) => Some(KeyCode::Up),
                            WinitKey::Named(NamedKey::ArrowDown) => Some(KeyCode::Down),
                            WinitKey::Named(NamedKey::ArrowLeft) => Some(KeyCode::Left),
                            WinitKey::Named(NamedKey::ArrowRight) => Some(KeyCode::Right),
                            _ => None,
                        };

                        let Some(code) = code else { return; };

                        let key = Key {
                            code,
                            modifiers: self.modifiers,
                        };
                        Some(WindowEvent::KeyboardInput {
                            key,
                            pressed: event.state == ElementState::Pressed,
                        })
                    }

                    WinitWindowEvent::Focused(focused) => Some(WindowEvent::Focused(focused)),

                    _ => None,
                };

                if let Some(event) = custom_event {
                    let mut handler = self.event_handler.lock().unwrap();
                    let response = handler(event, &self.window);

                    match response {
                        EventResponse::Continue => {}
                        EventResponse::Redraw => {
                            self.window.request_redraw();
                        }
                        EventResponse::Exit => event_loop.exit(),
                    }
                }
            }
        }

        let mut app = AppHandler {
            window,
            event_handler,
            cursor_position: Arc::new(Mutex::new((0.0, 0.0))),
            modifiers: Modifiers::default(),
        };

        event_loop.run_app(&mut app)?;
        Ok(())
    }
}
