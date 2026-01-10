# Lumen Terminal

一个美观、高性能的 Windows 终端模拟器

## 特性

- 🎨 **顶级字体渲染** - 基于 Skia，Chrome 级别的渲染质量
- ⚡ **高性能** - 针对 4K 高刷新率显示器优化
- 🏗️ **模块化架构** - 高度抽象，组件可随时替换
- 🔧 **可扩展** - 清晰的接口设计，易于添加新功能

## 快速开始

### 前置要求

- Rust 1.75 或更高版本
- Windows 10/11
- Visual Studio Build Tools (用于编译 Skia)

### 编译

```powershell
# 克隆仓库
git clone <repository-url>
cd lumen

# 首次编译（需要 10-30 分钟，Skia 编译较慢）
cargo build --release

# 运行
cargo run --release
```

### 开发模式

```powershell
# 开发编译（已优化速度）
cargo build

# 运行并查看日志
$env:RUST_LOG="info"
cargo run
```

## 架构概览

```
lumen/
├── src/
│   ├── ui/           # UI 层（窗口、事件）
│   ├── renderer/     # 渲染层（Skia）
│   ├── terminal/     # 终端层（逻辑）
│   ├── system/       # 系统层（PTY）
│   └── utils/        # 工具模块
```

## 当前状态 (Phase 1: MVP)

✅ 项目骨架完成  
✅ 核心抽象层定义  
✅ Winit 窗口后端  
✅ Skia 渲染器基础  
🚧 终端模拟器集成（待实现）  
🚧 PTY 支持（待实现）  
🚧 字体渲染优化（待实现）

## 技术栈

- **渲染**: Skia 0.91 (GPU 加速)
- **窗口**: winit 0.30 (可切换到 windows-rs)
- **终端**: alacritty_terminal 0.25
- **异步**: tokio 1.49
- **语言**: Rust 2021

详细设计见 [DESIGN.md](DESIGN.md)

## 开发计划

查看 [DESIGN.md](DESIGN.md) 中的开发阶段规划

## License

MIT
