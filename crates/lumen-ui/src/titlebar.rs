//! macOS Kitty 风格的自定义装饰栏
//!
//! 实现红绿灯样式的窗口控制按钮

use lumen_core::Color;

/// 装饰栏高度（像素）
pub const TITLEBAR_HEIGHT: f32 = 36.0;

/// 按钮大小
const BUTTON_SIZE: f32 = 12.0;
const BUTTON_SPACING: f32 = 8.0;
const BUTTON_MARGIN_LEFT: f32 = 12.0;
const BUTTON_MARGIN_TOP: f32 = 12.0;

/// 窗口控制按钮类型
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TitlebarButton {
    Close,
    Minimize,
    Maximize,
}

/// 装饰栏状态
pub struct TitlebarState {
    /// 鼠标悬停的按钮
    pub hovered_button: Option<TitlebarButton>,
    /// 按下的按钮
    pub pressed_button: Option<TitlebarButton>,
    /// 是否正在拖动窗口
    pub is_dragging: bool,
    /// 拖动起始位置
    drag_start: Option<(f64, f64)>,
}

impl TitlebarState {
    pub fn new() -> Self {
        Self {
            hovered_button: None,
            pressed_button: None,
            is_dragging: false,
            drag_start: None,
        }
    }

    /// 检查坐标是否在装饰栏区域内
    pub fn is_in_titlebar(&self, _x: f64, y: f64) -> bool {
        y < TITLEBAR_HEIGHT as f64
    }

    /// 获取坐标对应的按钮
    pub fn get_button_at(&self, x: f64, y: f64) -> Option<TitlebarButton> {
        if !self.is_in_titlebar(x, y) {
            return None;
        }

        let buttons = [
            (TitlebarButton::Close, 0),
            (TitlebarButton::Minimize, 1),
            (TitlebarButton::Maximize, 2),
        ];

        for (button, index) in buttons {
            let btn_x = BUTTON_MARGIN_LEFT + (BUTTON_SIZE + BUTTON_SPACING) * index as f32;
            let btn_y = BUTTON_MARGIN_TOP;

            if x >= btn_x as f64
                && x <= (btn_x + BUTTON_SIZE) as f64
                && y >= btn_y as f64
                && y <= (btn_y + BUTTON_SIZE) as f64
            {
                return Some(button);
            }
        }

        None
    }

    /// 处理鼠标移动
    pub fn handle_mouse_move(&mut self, x: f64, y: f64) {
        if self.is_dragging {
            return;
        }
        self.hovered_button = self.get_button_at(x, y);
    }

    /// 处理鼠标按下
    pub fn handle_mouse_down(&mut self, x: f64, y: f64) -> Option<TitlebarAction> {
        if let Some(button) = self.get_button_at(x, y) {
            self.pressed_button = Some(button);
            None
        } else if self.is_in_titlebar(x, y) {
            // 在装饰栏空白区域，开始拖动
            self.is_dragging = true;
            self.drag_start = Some((x, y));
            Some(TitlebarAction::StartDrag)
        } else {
            None
        }
    }

    /// 处理鼠标释放
    pub fn handle_mouse_up(&mut self, x: f64, y: f64) -> Option<TitlebarAction> {
        self.is_dragging = false;
        self.drag_start = None;

        let action = if let Some(pressed) = self.pressed_button {
            if self.get_button_at(x, y) == Some(pressed) {
                // 按钮被点击
                Some(match pressed {
                    TitlebarButton::Close => TitlebarAction::Close,
                    TitlebarButton::Minimize => TitlebarAction::Minimize,
                    TitlebarButton::Maximize => TitlebarAction::Maximize,
                })
            } else {
                None
            }
        } else {
            None
        };

        self.pressed_button = None;
        action
    }
}

impl Default for TitlebarState {
    fn default() -> Self {
        Self::new()
    }
}

/// 装饰栏动作
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TitlebarAction {
    Close,
    Minimize,
    Maximize,
    StartDrag,
}

/// 获取按钮颜色
pub fn get_button_color(button: TitlebarButton, is_hovered: bool, is_pressed: bool) -> Color {
    match button {
        TitlebarButton::Close => {
            if is_pressed {
                Color::rgb(200, 50, 50) // 深红色
            } else if is_hovered {
                Color::rgb(255, 96, 92) // 亮红色
            } else {
                Color::rgb(255, 95, 86) // 标准红色
            }
        }
        TitlebarButton::Minimize => {
            if is_pressed {
                Color::rgb(200, 160, 40) // 深黄色
            } else if is_hovered {
                Color::rgb(255, 189, 68) // 亮黄色
            } else {
                Color::rgb(255, 189, 46) // 标准黄色
            }
        }
        TitlebarButton::Maximize => {
            if is_pressed {
                Color::rgb(40, 180, 60) // 深绿色
            } else if is_hovered {
                Color::rgb(52, 199, 89) // 亮绿色
            } else {
                Color::rgb(40, 201, 64) // 标准绿色
            }
        }
    }
}

/// 渲染装饰栏
pub fn render_titlebar<R>(renderer: &mut R, width: u32, state: &TitlebarState)
where
    R: lumen_renderer::Renderer,
{
    // 绘制装饰栏背景
    renderer.draw_rect(
        0.0,
        0.0,
        width as f32,
        TITLEBAR_HEIGHT,
        Color::rgb(40, 40, 45), // 深色背景
    );

    // 绘制分隔线
    renderer.draw_rect(
        0.0,
        TITLEBAR_HEIGHT - 1.0,
        width as f32,
        1.0,
        Color::rgb(60, 60, 65),
    );

    // 绘制按钮
    let buttons = [
        TitlebarButton::Close,
        TitlebarButton::Minimize,
        TitlebarButton::Maximize,
    ];

    for (index, button) in buttons.iter().enumerate() {
        let x = BUTTON_MARGIN_LEFT + (BUTTON_SIZE + BUTTON_SPACING) * index as f32;
        let y = BUTTON_MARGIN_TOP;

        let is_hovered = state.hovered_button == Some(*button);
        let is_pressed = state.pressed_button == Some(*button);
        let color = get_button_color(*button, is_hovered, is_pressed);

        // 绘制圆形按钮
        renderer.draw_rounded_rect(
            x,
            y,
            BUTTON_SIZE,
            BUTTON_SIZE,
            BUTTON_SIZE / 2.0, // 圆形
            color,
        );

        // 悬停时显示符号
        if is_hovered || is_pressed {
            let symbol_color = Color::rgba(70, 40, 40, 180);
            let center_x = x + BUTTON_SIZE / 2.0;
            let center_y = y + BUTTON_SIZE / 2.0;
            let line_width = 1.2;
            let size = 5.0;

            match button {
                TitlebarButton::Close => {
                    // × 符号 - 两条对角线
                    // 左上到右下
                    let offset = size / 2.0;
                    renderer.draw_line(
                        center_x - offset,
                        center_y - offset,
                        center_x + offset,
                        center_y + offset,
                        line_width,
                        symbol_color,
                    );
                    // 右上到左下
                    renderer.draw_line(
                        center_x + offset,
                        center_y - offset,
                        center_x - offset,
                        center_y + offset,
                        line_width,
                        symbol_color,
                    );
                }
                TitlebarButton::Minimize => {
                    // - 符号 - 水平线
                    renderer.draw_rect(
                        center_x - size / 2.0,
                        center_y - line_width / 2.0,
                        size,
                        line_width,
                        symbol_color,
                    );
                }
                TitlebarButton::Maximize => {
                    // ⬌ 符号 - 两个相对的箭头或全屏图标
                    // 绘制四个角的小L形
                    let corner_size = 2.5;

                    
                    // 左上角
                    renderer.draw_rect(
                        center_x - size / 2.0,
                        center_y - size / 2.0,
                        corner_size,
                        line_width,
                        symbol_color,
                    );
                    renderer.draw_rect(
                        center_x - size / 2.0,
                        center_y - size / 2.0,
                        line_width,
                        corner_size,
                        symbol_color,
                    );
                    
                    // 右上角
                    renderer.draw_rect(
                        center_x + size / 2.0 - corner_size,
                        center_y - size / 2.0,
                        corner_size,
                        line_width,
                        symbol_color,
                    );
                    renderer.draw_rect(
                        center_x + size / 2.0 - line_width,
                        center_y - size / 2.0,
                        line_width,
                        corner_size,
                        symbol_color,
                    );
                    
                    // 左下角
                    renderer.draw_rect(
                        center_x - size / 2.0,
                        center_y + size / 2.0 - line_width,
                        corner_size,
                        line_width,
                        symbol_color,
                    );
                    renderer.draw_rect(
                        center_x - size / 2.0,
                        center_y + size / 2.0 - corner_size,
                        line_width,
                        corner_size,
                        symbol_color,
                    );
                    
                    // 右下角
                    renderer.draw_rect(
                        center_x + size / 2.0 - corner_size,
                        center_y + size / 2.0 - line_width,
                        corner_size,
                        line_width,
                        symbol_color,
                    );
                    renderer.draw_rect(
                        center_x + size / 2.0 - line_width,
                        center_y + size / 2.0 - corner_size,
                        line_width,
                        corner_size,
                        symbol_color,
                    );
                }
            }
        }
    }
}
