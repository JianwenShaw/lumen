//! 性能监控

use std::time::{Duration, Instant};

/// 帧性能指标
pub struct FrameMetrics {
    frame_start: Instant,
    frame_times: Vec<Duration>,
    max_samples: usize,
}

impl FrameMetrics {
    pub fn new() -> Self {
        Self {
            frame_start: Instant::now(),
            frame_times: Vec::with_capacity(60),
            max_samples: 60,
        }
    }
    
    /// 标记帧开始
    pub fn begin_frame(&mut self) {
        self.frame_start = Instant::now();
    }
    
    /// 标记帧结束并记录时间
    pub fn end_frame(&mut self) {
        let elapsed = self.frame_start.elapsed();
        self.frame_times.push(elapsed);
        
        if self.frame_times.len() > self.max_samples {
            self.frame_times.remove(0);
        }
    }
    
    /// 获取平均帧时间
    pub fn average_frame_time(&self) -> Duration {
        if self.frame_times.is_empty() {
            return Duration::ZERO;
        }
        
        let total: Duration = self.frame_times.iter().sum();
        total / self.frame_times.len() as u32
    }
    
    /// 获取 FPS
    pub fn fps(&self) -> f32 {
        let avg = self.average_frame_time();
        if avg.is_zero() {
            return 0.0;
        }
        
        1.0 / avg.as_secs_f32()
    }
}

impl Default for FrameMetrics {
    fn default() -> Self {
        Self::new()
    }
}
