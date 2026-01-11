//! 标签页组件

use lumen_core::Color;

/// 标签栏高度（逻辑像素/点）
pub const TABSTRIP_HEIGHT: f32 = 34.0;

const TAB_WIDTH: f32 = 180.0;
const TAB_GAP: f32 = 6.0;
const TAB_PADDING_X: f32 = 12.0;

const CLOSE_SIZE: f32 = 10.0;
const CLOSE_PADDING_RIGHT: f32 = 10.0;

fn scaled(value: f32, scale_factor: f32) -> f32 {
    let scale = scale_factor.max(0.5);
    value * scale
}

/// 计算tabstrip高度（物理像素）
pub fn tabstrip_height(scale_factor: f32) -> f32 {
    // 对齐到整数物理像素，避免 HiDPI 下叠加布局产生 0.5px 偏移，导致正文文本发糊
    scaled(TABSTRIP_HEIGHT, scale_factor).round()
}

#[derive(Debug, Clone)]
pub struct Tab {
    pub id: u64,
    pub title: String,
}

/// TabStrip状态
pub struct TabStripState {
    pub tabs: Vec<Tab>,
    pub active: usize,

    hovered_tab: Option<usize>,
    hovered_close: Option<usize>,
    pressed_tab: Option<usize>,
    pressed_close: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabStripAction {
    Activate(usize),
    Close(usize),
}

impl TabStripState {
    /// 默认情况下只有一个标签页（用于“单会话”模式）。
    pub fn new_single(title: impl Into<String>) -> Self {
        Self {
            tabs: vec![Tab {
                id: 1,
                title: title.into(),
            }],
            active: 0,
            hovered_tab: None,
            hovered_close: None,
            pressed_tab: None,
            pressed_close: None,
        }
    }

    /// 是否需要渲染 tabstrip（只有多个标签页时才显示）
    pub fn should_render(&self) -> bool {
        self.tabs.len() > 1
    }

    pub fn new_demo() -> Self {
        Self {
            tabs: vec![
                Tab {
                    id: 1,
                    title: "Welcome".to_string(),
                },
                Tab {
                    id: 2,
                    title: "Shell".to_string(),
                },
                Tab {
                    id: 3,
                    title: "Settings".to_string(),
                },
            ],
            active: 0,
            hovered_tab: None,
            hovered_close: None,
            pressed_tab: None,
            pressed_close: None,
        }
    }

    pub fn is_in_tabstrip(&self, _x: f64, y: f64, scale_factor: f32, y_offset: f32) -> bool {
        let top = y_offset as f64;
        let bottom = (y_offset + tabstrip_height(scale_factor)) as f64;
        y >= top && y < bottom
    }

    fn tab_rect(&self, index: usize, scale_factor: f32, y_offset: f32) -> (f32, f32, f32, f32) {
        let x = scaled(TAB_GAP, scale_factor)
            + index as f32 * (scaled(TAB_WIDTH, scale_factor) + scaled(TAB_GAP, scale_factor));
        let y = y_offset;
        let w = scaled(TAB_WIDTH, scale_factor);
        let h = tabstrip_height(scale_factor);
        (x, y, w, h)
    }

    fn close_rect(&self, index: usize, scale_factor: f32, y_offset: f32) -> (f32, f32, f32, f32) {
        let (x, y, w, h) = self.tab_rect(index, scale_factor, y_offset);
        let size = scaled(CLOSE_SIZE, scale_factor);
        let cx = x + w - scaled(CLOSE_PADDING_RIGHT, scale_factor) - size;
        let cy = y + (h - size) / 2.0;
        (cx, cy, size, size)
    }

    fn tab_at(&self, x: f64, y: f64, scale_factor: f32, y_offset: f32) -> Option<usize> {
        if !self.is_in_tabstrip(x, y, scale_factor, y_offset) {
            return None;
        }

        for i in 0..self.tabs.len() {
            let (tx, ty, tw, th) = self.tab_rect(i, scale_factor, y_offset);
            if x >= tx as f64 && x <= (tx + tw) as f64 && y >= ty as f64 && y <= (ty + th) as f64 {
                return Some(i);
            }
        }
        None
    }

    fn close_at(&self, x: f64, y: f64, scale_factor: f32, y_offset: f32) -> Option<usize> {
        if !self.is_in_tabstrip(x, y, scale_factor, y_offset) {
            return None;
        }

        for i in 0..self.tabs.len() {
            let (cx, cy, cw, ch) = self.close_rect(i, scale_factor, y_offset);
            if x >= cx as f64 && x <= (cx + cw) as f64 && y >= cy as f64 && y <= (cy + ch) as f64 {
                return Some(i);
            }
        }
        None
    }

    pub fn handle_mouse_move(&mut self, x: f64, y: f64, scale_factor: f32, y_offset: f32) {
        self.hovered_close = self.close_at(x, y, scale_factor, y_offset);
        self.hovered_tab = self.tab_at(x, y, scale_factor, y_offset);
    }

    pub fn handle_mouse_down(
        &mut self,
        x: f64,
        y: f64,
        scale_factor: f32,
        y_offset: f32,
    ) -> Option<TabStripAction> {
        self.pressed_close = self.close_at(x, y, scale_factor, y_offset);
        self.pressed_tab = self.tab_at(x, y, scale_factor, y_offset);

        // 鼠标按下不立即触发动作，等待 mouse_up 确认
        None
    }

    pub fn handle_mouse_up(
        &mut self,
        x: f64,
        y: f64,
        scale_factor: f32,
        y_offset: f32,
    ) -> Option<TabStripAction> {
        let close_now = self.close_at(x, y, scale_factor, y_offset);
        let tab_now = self.tab_at(x, y, scale_factor, y_offset);

        let action = if self.pressed_close.is_some() && self.pressed_close == close_now {
            close_now.map(TabStripAction::Close)
        } else if self.pressed_tab.is_some() && self.pressed_tab == tab_now {
            tab_now.map(TabStripAction::Activate)
        } else {
            None
        };

        self.pressed_close = None;
        self.pressed_tab = None;
        action
    }

    pub fn apply_action(&mut self, action: TabStripAction) {
        match action {
            TabStripAction::Activate(index) => {
                if index < self.tabs.len() {
                    self.active = index;
                }
            }
            TabStripAction::Close(index) => {
                if self.tabs.len() <= 1 {
                    return;
                }
                if index < self.tabs.len() {
                    self.tabs.remove(index);
                    if self.active >= self.tabs.len() {
                        self.active = self.tabs.len() - 1;
                    } else if index < self.active {
                        self.active = self.active.saturating_sub(1);
                    }
                }
            }
        }
    }
}

/// 渲染标签栏（DPI缩放版本）
pub fn render_tabstrip_scaled<R>(
    renderer: &mut R,
    width: u32,
    state: &TabStripState,
    scale_factor: f32,
    y_offset: f32,
) where
    R: lumen_renderer::Renderer,
{
    let h = tabstrip_height(scale_factor);

    // 背景
    renderer.draw_rect(0.0, y_offset, width as f32, h, Color::rgb(34, 34, 38));

    // 分割线
    renderer.draw_rect(
        0.0,
        y_offset + h - scaled(1.0, scale_factor),
        width as f32,
        scaled(1.0, scale_factor),
        Color::rgb(55, 55, 60),
    );

    for i in 0..state.tabs.len() {
        let (x, y, w, th) = state.tab_rect(i, scale_factor, y_offset);
        let is_active = i == state.active;
        let is_hovered = state.hovered_tab == Some(i);

        let bg = if is_active {
            Color::rgb(60, 60, 68)
        } else if is_hovered {
            Color::rgb(48, 48, 54)
        } else {
            Color::rgb(40, 40, 46)
        };

        renderer.draw_rounded_rect(
            x,
            y + scaled(4.0, scale_factor),
            w,
            th - scaled(8.0, scale_factor),
            scaled(8.0, scale_factor),
            bg,
        );

        // 标题文本（不做精确测量，简单裁剪靠右留出close区域）
        let text_x = (x + scaled(TAB_PADDING_X, scale_factor)).round();
        let text_y = (y + th / 2.0 + scaled(6.0, scale_factor)).round();
        let text_color = if is_active {
            Color::rgb(235, 235, 240)
        } else {
            Color::rgb(200, 200, 210)
        };
        renderer.draw_text(&state.tabs[i].title, text_x, text_y, text_color);

        // Close 按钮（用两条线画 X）
        let (cx, cy, cs, _) = state.close_rect(i, scale_factor, y_offset);
        let close_hovered = state.hovered_close == Some(i);
        let close_pressed = state.pressed_close == Some(i);
        let close_bg = if close_pressed {
            Color::rgba(255, 255, 255, 30)
        } else if close_hovered {
            Color::rgba(255, 255, 255, 18)
        } else {
            Color::rgba(0, 0, 0, 0)
        };
        renderer.draw_rounded_rect(
            cx - scaled(4.0, scale_factor),
            cy - scaled(4.0, scale_factor),
            cs + scaled(8.0, scale_factor),
            cs + scaled(8.0, scale_factor),
            scaled(6.0, scale_factor),
            close_bg,
        );

        let line = if close_hovered {
            Color::rgb(240, 240, 245)
        } else {
            Color::rgb(180, 180, 190)
        };
        let pad = scaled(2.0, scale_factor);
        let lw = scaled(1.4, scale_factor);
        renderer.draw_line(cx + pad, cy + pad, cx + cs - pad, cy + cs - pad, lw, line);
        renderer.draw_line(cx + cs - pad, cy + pad, cx + pad, cy + cs - pad, lw, line);
    }
}
