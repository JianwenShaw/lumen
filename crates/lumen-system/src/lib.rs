//! 系统层抽象 - PTY 和平台相关功能

use anyhow::Result;
use tokio::sync::mpsc;

pub mod pty;
pub mod config;
#[cfg(target_os = "windows")]
pub mod platform;

/// PTY 后端抽象
/// 
/// 封装平台相关的伪终端实现
pub trait PtyBackend {
    /// 创建 PTY 进程
    fn spawn(shell: &str) -> Result<Self>
    where
        Self: Sized;
    
    /// 写入数据到 PTY
    fn write(&mut self, data: &[u8]) -> Result<()>;
    
    /// 启动异步读取循环
    /// 
    /// 返回一个接收器，会持续接收 PTY 的输出
    fn start_read_loop(&mut self) -> mpsc::Receiver<Vec<u8>>;
    
    /// 调整 PTY 大小
    fn resize(&mut self, cols: u16, rows: u16) -> Result<()>;
}
