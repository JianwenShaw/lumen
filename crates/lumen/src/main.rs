//! Lumen Terminal - 主程序入口

use anyhow::Result;
use lumen_core::Color;
use lumen_renderer::{RenderContext, Renderer};
use lumen_renderer_skia::SkiaRenderer;
use lumen_ui::{EventResponse, WinitBackend, WindowBackend, WindowEvent};
use std::sync::{Arc, Mutex};

mod utils;
use utils::metrics::FrameMetrics;

fn main() -> Result<()> {
    // 初始化日志
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::from_default_env()
                .add_directive(tracing::Level::INFO.into())
        )
        .init();

    tracing::info!("Starting Lumen Terminal v{}", env!("CARGO_PKG_VERSION"));

    // 创建窗口
    let window = WinitBackend::new("Lumen Terminal", 1200, 800)?;
    let window_handle = window.native_handle();
    let (width, height) = window.size();

    // 创建渲染上下文
    let render_context = RenderContext {
        width,
        height,
        scale_factor: 1.0,
    };

    // 创建渲染器
    let renderer = SkiaRenderer::new(render_context, window_handle)?;
    let renderer = Arc::new(Mutex::new(renderer));

    // 性能监控
    let metrics = Arc::new(Mutex::new(FrameMetrics::new()));

    tracing::info!("Initialization complete, entering event loop");

    // 运行事件循环
    let renderer_clone = renderer.clone();
    let metrics_clone = metrics.clone();

    window.run(move |event| {
        match event {
            WindowEvent::Resized { width, height } => {
                tracing::info!("Window resized: {}x{}", width, height);
                renderer_clone.lock().unwrap().resize(width, height);
                EventResponse::Redraw
            }

            WindowEvent::RedrawRequested => {
                let mut renderer = renderer_clone.lock().unwrap();
                let mut metrics = metrics_clone.lock().unwrap();

                metrics.begin_frame();

                // 开始渲染
                renderer.begin_frame();

                // 清空背景
                renderer.clear(Color::rgb(30, 30, 40));

                // 绘制一些示例内容
                renderer.draw_text(
                    "Lumen Terminal - MVP",
                    50.0,
                    50.0,
                    Color::rgb(255, 255, 255),
                );

                renderer.draw_text(
                    "Press ESC to exit",
                    50.0,
                    80.0,
                    Color::rgb(200, 200, 200),
                );

                // 绘制性能指标
                let fps = metrics.fps();
                let fps_text = format!("FPS: {fps:.1}");
                renderer.draw_text(&fps_text, 50.0, 110.0, Color::rgb(100, 255, 100));

                // 绘制装饰性矩形
                renderer.draw_rounded_rect(
                    50.0,
                    150.0,
                    300.0,
                    200.0,
                    10.0,
                    Color::rgb(50, 50, 80),
                );

                renderer.draw_text(
                    "This is a rounded rectangle",
                    70.0,
                    200.0,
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

            WindowEvent::KeyboardInput { pressed, .. } => {
                if pressed {
                    // 简化：任意按键退出（待完善键盘处理）
                    tracing::info!("Key pressed, exiting");
                    EventResponse::Exit
                } else {
                    EventResponse::Continue
                }
            }

            WindowEvent::MouseMove { x: _x, y: _y } => {
                // tracing::trace!("Mouse moved: ({}, {})", x, y);
                EventResponse::Continue
            }

            _ => EventResponse::Continue,
        }
    })?;

    Ok(())
}
