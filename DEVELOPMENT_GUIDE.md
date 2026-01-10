# Lumen 多 Crate 开发指南

## 快速开始

### 编译和运行

```bash
# 完整编译
cargo build

# 增量编译（只编译修改的crate）
cargo build

# 运行
cargo run

# 发布版本
cargo build --release
```

### 并行开发

由于采用了多 crate 架构，你可以同时在不同模块上工作：

```bash
# 终端1: 开发渲染器
cd crates/lumen-renderer-skia
cargo watch -x check

# 终端2: 开发UI
cd crates/lumen-ui
cargo watch -x check

# 终端3: 运行主程序
cargo run
```

## Crate 职责

### `lumen-core` - 基础设施

**职责**：提供所有 crate 共享的基础类型

- `Color`: RGBA 颜色类型
- `Error/Result`: 错误处理

**依赖**：无（或仅标准库）

**何时修改**：添加新的通用类型

### `lumen-renderer` - 渲染抽象

**职责**：定义渲染器接口

- `Renderer` trait
- `RenderContext`
- `FontConfig`

**依赖**：lumen-core

**何时修改**：需要新的渲染功能时

### `lumen-renderer-skia` - Skia 实现

**职责**：使用 Skia 实现 Renderer trait

- `SkiaRenderer`

**依赖**：lumen-core, lumen-renderer, skia-safe

**何时修改**：优化渲染性能、修复渲染 bug

**注意**：这个 crate 编译最慢（skia-safe 很大），独立隔离避免频繁重编译

### `lumen-ui` - 窗口管理

**职责**：窗口和事件处理

- `WindowBackend` trait
- `WinitBackend` 实现
- 事件类型定义

**依赖**：lumen-core, lumen-renderer, winit

**何时修改**：改进窗口功能、添加新事件类型

### `lumen-terminal` - 终端核心

**职责**：终端模拟逻辑

- 网格管理
- 光标控制
- 文本处理

**依赖**：lumen-core, alacritty_terminal

**何时修改**：实现终端功能

### `lumen-system` - 系统交互

**职责**：操作系统集成

- PTY 管理
- 配置文件
- Windows API 调用

**依赖**：lumen-core, windows, tokio

**何时修改**：添加系统级功能

### `lumen` - 主应用

**职责**：组装所有模块

- 程序入口
- 初始化流程
- 事件循环

**依赖**：所有上述 crate

**何时修改**：改变应用架构、添加新功能集成

## 添加新功能的流程

### 示例：添加新的颜色主题功能

1. **在`lumen-core`添加类型**（如果需要）

```rust
// crates/lumen-core/src/theme.rs
pub struct Theme {
    pub background: Color,
    pub foreground: Color,
    // ...
}
```

2. **在`lumen-renderer`添加接口**

```rust
// crates/lumen-renderer/src/lib.rs
pub trait Renderer {
    // 现有方法...
    fn set_theme(&mut self, theme: Theme);
}
```

3. **在`lumen-renderer-skia`实现**

```rust
// crates/lumen-renderer-skia/src/lib.rs
impl Renderer for SkiaRenderer {
    fn set_theme(&mut self, theme: Theme) {
        // Skia特定实现
    }
}
```

4. **在`lumen`中使用**

```rust
// crates/lumen/src/main.rs
let theme = Theme::default();
renderer.set_theme(theme);
```

## 常见任务

### 添加新依赖

在 workspace 根的`Cargo.toml`中定义版本：

```toml
[workspace.dependencies]
new-crate = "1.0"
```

在具体 crate 的`Cargo.toml`中使用：

```toml
[dependencies]
new-crate = { workspace = true }
```

### 运行特定 crate 的测试

```bash
cargo test -p lumen-core
cargo test -p lumen-renderer
```

### 检查特定 crate

```bash
cargo check -p lumen-renderer-skia
```

### 清理特定 crate

```bash
cargo clean -p lumen-renderer-skia
```

## 性能提示

### 利用并行编译

Cargo 会自动并行编译独立的 crate。例如：

- `lumen-core`编译完成后
- `lumen-renderer`, `lumen-terminal`, `lumen-ui`, `lumen-system` 会并行编译

### 增量编译

只修改`lumen-ui`时，其他 crate 不会重新编译。

### 发布优化

```toml
[profile.release]
opt-level = 3
lto = "thin"      # 适合多crate的LTO
codegen-units = 16 # 并行代码生成
```

## 故障排查

### "cannot find type X in this scope"

检查：

1. 该 crate 的`Cargo.toml`是否包含正确的依赖
2. 导入语句是否正确（如`use lumen_core::Color`）

### 编译很慢

1. 检查是否修改了`lumen-core`（会触发重编译所有 crate）
2. 使用`cargo build -p <specific-crate>`编译特定 crate
3. 考虑使用`sccache`或`mold`链接器

### 依赖循环

多 crate 架构强制单向依赖：

```
lumen-core ← lumen-renderer ← lumen-renderer-skia ← lumen
```

如果出现循环依赖，需要重新设计模块边界。

## 最佳实践

1. **保持 lumen-core 轻量**：避免在 core 中添加重依赖
2. **明确 crate 边界**：每个 crate 有单一职责
3. **利用 workspace 依赖**：在根 Cargo.toml 统一管理版本
4. **增量开发**：在特定 crate 中开发新功能，最后集成到主程序

## 参考资料

- [MULTI_CRATE_PLAN.md](MULTI_CRATE_PLAN.md) - 架构设计文档
- [MIGRATION_COMPLETE.md](MIGRATION_COMPLETE.md) - 迁移完成报告
