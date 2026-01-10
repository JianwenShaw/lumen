//! Lumen Terminal - 主程序入口

use anyhow::Result;
use lumen_core::Color;
use lumen_renderer::{FontConfig, RenderContext, Renderer};
use lumen_renderer_skia::{RenderBackend, SkiaRenderer};
use lumen_system::config::AppConfig;
use lumen_ui::{
    EventResponse, TITLEBAR_HEIGHT, TitlebarAction, TitlebarState, WindowBackend, WindowEvent,
    WinitBackend, render_titlebar,
};
use std::sync::{Arc, Mutex};

mod utils;
use utils::metrics::FrameMetrics;

fn main() -> Result<()> {
    // 初始化日志
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::from_default_env()
                .add_directive(tracing::Level::INFO.into()),
        )
        .init();

    tracing::info!("Starting Lumen Terminal v{}", env!("CARGO_PKG_VERSION"));

    // 加载用户配置（平台特定路径）
    let config = AppConfig::load_user_config().unwrap_or_else(|e| {
        tracing::warn!("Failed to load user config: {}, using defaults", e);
        AppConfig::default()
    });

    // 创建字体配置
    let font_config = if config.font.fallback.is_empty() {
        // 如果配置文件没有指定 fallback，使用平台默认值
        let mut platform_default = FontConfig::platform_default();
        platform_default.family = config.font.family.clone();
        platform_default.size = config.font.size;
        platform_default
    } else {
        // 使用配置文件中的值
        FontConfig {
            family: config.font.family.clone(),
            size: config.font.size,
            weight: lumen_renderer::FontWeight::Normal,
            fallback_families: config.font.fallback.clone(),
        }
    };

    tracing::info!(
        "Font config - Primary: {} ({}pt), Fallbacks: {:?}",
        font_config.family,
        font_config.size,
        font_config.fallback_families
    );

    // 解析渲染后端配置
    let backend = RenderBackend::parse(&config.renderer.backend).unwrap_or_else(|| {
        tracing::warn!(
            "Invalid renderer backend '{}', using CPU",
            config.renderer.backend
        );
        RenderBackend::Cpu
    });

    tracing::info!("Renderer backend: {}", backend.as_str());

    // 创建窗口
    let window = WinitBackend::new("Lumen Terminal", config.window.width, config.window.height)?;
    let window_handle = window.native_handle();
    let (width, height) = window.size();

    // 创建渲染上下文
    let render_context = RenderContext {
        width,
        height,
        scale_factor: 1.0,
    };

    // 创建渲染器（使用字体配置和渲染后端配置）
    let renderer = SkiaRenderer::new_with_backend_and_options(
        render_context,
        window_handle,
        font_config,
        backend,
        lumen_renderer_skia::SkiaRendererOptions {
            vsync: config.renderer.vsync,
        },
    )?;
    #[allow(clippy::arc_with_non_send_sync)]
    let renderer = Arc::new(Mutex::new(renderer));

    // 性能监控
    let metrics = Arc::new(Mutex::new(FrameMetrics::new()));

    // 装饰栏状态
    let titlebar_state = Arc::new(Mutex::new(TitlebarState::new()));

    tracing::info!("Initialization complete, entering event loop");

    // 运行事件循环
    let renderer_clone = renderer.clone();
    let metrics_clone = metrics.clone();
    let titlebar_clone = titlebar_state.clone();

    window.run(move |event, window| {
        match event {
            WindowEvent::Resized { width, height } => {
                tracing::info!("Window resized: {}x{}", width, height);
                renderer_clone.lock().unwrap().resize(width, height);
                EventResponse::Redraw
            }

            WindowEvent::RedrawRequested => {
                let mut renderer = renderer_clone.lock().unwrap();
                let mut metrics = metrics_clone.lock().unwrap();
                let titlebar = titlebar_clone.lock().unwrap();

                metrics.begin_frame();

                // 开始渲染
                renderer.begin_frame();

                // 清空背景
                renderer.clear(Color::rgb(30, 30, 40));

                // 绘制自定义装饰栏
                let (width, _) = window.inner_size().into();
                render_titlebar(&mut *renderer, width, &titlebar);

                // 绘制内容区域（装饰栏下方）
                let content_y = TITLEBAR_HEIGHT + 20.0;

                renderer.draw_text(
                    "Lumen Terminal - 自定义装饰栏",
                    50.0,
                    content_y + 20.0,
                    Color::rgb(255, 255, 255),
                );

                renderer.draw_text(
                    "🚦 macOS Kitty 风格红绿灯 - 悬停查看符号",
                    50.0,
                    content_y + 55.0,
                    Color::rgb(200, 200, 200),
                );

                // 绘制性能指标
                let fps = metrics.fps();
                let fps_text = format!("FPS: {fps:.1}");
                renderer.draw_text(&fps_text, 50.0, content_y + 90.0, Color::rgb(100, 255, 100));

                // 绘制装饰性矩形
                renderer.draw_rounded_rect(
                    50.0,
                    content_y + 110.0,
                    300.0,
                    200.0,
                    10.0,
                    Color::rgb(50, 50, 80),
                );

                renderer.draw_text(
                    "点击红绿灯按钮控制窗口",
                    70.0,
                    content_y + 160.0,
                    Color::rgb(255, 255, 255),
                );

                // 结束渲染
                if let Err(e) = renderer.end_frame() {
                    tracing::error!("Render error: {}", e);
                }

                metrics.end_frame();

                // 持续重绘以显示 FPS
                EventResponse::Redraw
            }

            WindowEvent::CloseRequested => {
                tracing::info!("Close requested, exiting");
                EventResponse::Exit
            }

            WindowEvent::MouseMove { x, y } => {
                let mut titlebar = titlebar_clone.lock().unwrap();
                titlebar.handle_mouse_move(x, y);
                EventResponse::Redraw
            }

            WindowEvent::MouseButton {
                button,
                pressed,
                x,
                y,
            } => {
                if button == lumen_ui::MouseButton::Left {
                    let mut titlebar = titlebar_clone.lock().unwrap();

                    if pressed {
                        if let Some(action) = titlebar.handle_mouse_down(x, y) {
                            match action {
                                TitlebarAction::Close => {
                                    tracing::info!("Close button clicked");
                                    return EventResponse::Exit;
                                }
                                TitlebarAction::Minimize => {
                                    tracing::info!("Minimize button clicked (not implemented)");
                                }
                                TitlebarAction::Maximize => {
                                    tracing::info!("Maximize button clicked (not implemented)");
                                }
                                TitlebarAction::StartDrag => {
                                    if let Err(e) = window.drag_window() {
                                        tracing::error!("Failed to drag window: {}", e);
                                    }
                                }
                            }
                        }
                    } else if let Some(action) = titlebar.handle_mouse_up(x, y) {
                        match action {
                            TitlebarAction::Close => {
                                tracing::info!("Close button clicked");
                                return EventResponse::Exit;
                            }
                            TitlebarAction::Minimize => {
                                tracing::info!("Minimize button clicked");
                            }
                            TitlebarAction::Maximize => {
                                tracing::info!("Maximize button clicked");
                            }
                            _ => {}
                        }
                    }
                    EventResponse::Redraw
                } else {
                    EventResponse::Continue
                }
            }

            WindowEvent::KeyboardInput { pressed, .. } => {
                if pressed {
                    // 简化：任意按键退出（待完善键盘处理）
                    tracing::info!("Key pressed, exiting");
                    EventResponse::Exit
                } else {
                    EventResponse::Continue
                }
            }

            _ => EventResponse::Continue,
        }
    })?;

    Ok(())
}
