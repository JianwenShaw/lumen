//! 终端层抽象

use anyhow::Result;

pub mod grid;
pub mod cursor;

/// 终端后端抽象
/// 
/// 封装 alacritty_terminal 或其他终端实现
pub trait TerminalBackend {
    /// 创建终端
    fn new(cols: usize, rows: usize) -> Result<Self>
    where
        Self: Sized;
    
    /// 处理输入数据
    fn process_input(&mut self, data: &[u8]);
    
    /// 获取字符网格
    fn get_content(&self) -> &dyn GridContent;
    
    /// 获取光标位置
    fn cursor_position(&self) -> (usize, usize);
    
    /// 调整大小
    fn resize(&mut self, cols: usize, rows: usize);
}

/// 网格内容接口
pub trait GridContent {
    fn cell_at(&self, col: usize, row: usize) -> Cell;
    fn dimensions(&self) -> (usize, usize);
}

/// 单元格数据
#[derive(Debug, Clone)]
pub struct Cell {
    pub character: char,
    pub fg_color: crate::renderer::Color,
    pub bg_color: crate::renderer::Color,
    pub bold: bool,
    pub italic: bool,
}
