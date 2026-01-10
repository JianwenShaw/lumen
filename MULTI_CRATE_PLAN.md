# Lumen 多 Crate 架构建议

## 当前问题

目前项目是单一 crate 结构，随着项目增大会遇到以下问题：

- **编译时间长**：每次修改都需要重新编译整个项目
- **依赖混乱**：所有模块共享相同的依赖
- **代码耦合**：难以强制模块边界和依赖关系

## 建议的多 Crate 架构

```
lumen/
├── Cargo.toml                    # Workspace根配置
├── crates/
│   ├── lumen-core/              # 核心类型和trait定义
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── color.rs         # 颜色类型
│   │       └── error.rs         # 错误类型
│   │
│   ├── lumen-renderer/          # 渲染引擎抽象
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── traits.rs        # Renderer trait
│   │       └── context.rs       # RenderContext
│   │
│   ├── lumen-renderer-skia/     # Skia渲染实现
│   │   ├── Cargo.toml           # 只依赖skia-safe
│   │   └── src/
│   │       ├── lib.rs
│   │       └── skia_renderer.rs
│   │
│   ├── lumen-terminal/          # 终端核心逻辑
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── grid.rs
│   │       └── cursor.rs
│   │
│   ├── lumen-ui/                # UI层和窗口管理
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── window.rs
│   │       ├── input.rs
│   │       └── events.rs
│   │
│   ├── lumen-system/            # 系统交互(PTY, config)
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── pty.rs
│   │       └── config.rs
│   │
│   └── lumen/                   # 主应用程序
│       ├── Cargo.toml
│       └── src/
│           └── main.rs
│
└── README.md
```

## Workspace Cargo.toml 示例

```toml
[workspace]
members = [
    "crates/lumen-core",
    "crates/lumen-renderer",
    "crates/lumen-renderer-skia",
    "crates/lumen-terminal",
    "crates/lumen-ui",
    "crates/lumen-system",
    "crates/lumen",
]
resolver = "2"

[workspace.package]
version = "0.1.0"
edition = "2024"
authors = ["Lumen Team"]
license = "MIT"

# 共享依赖版本
[workspace.dependencies]
anyhow = "1.0"
thiserror = "2.0"
tracing = "0.1.44"
tracing-subscriber = { version = "0.3", features = ["env-filter"] }
tokio = { version = "1.49", features = ["full"] }

# 内部crate依赖
lumen-core = { path = "crates/lumen-core" }
lumen-renderer = { path = "crates/lumen-renderer" }
lumen-renderer-skia = { path = "crates/lumen-renderer-skia" }
lumen-terminal = { path = "crates/lumen-terminal" }
lumen-ui = { path = "crates/lumen-ui" }
lumen-system = { path = "crates/lumen-system" }

[profile.release]
opt-level = 3
lto = "thin"  # 对多crate使用thin LTO
codegen-units = 16  # 并行编译
strip = true

[profile.dev]
opt-level = 1
```

## 各 Crate 职责

### lumen-core

- **职责**：核心数据类型和 trait 定义
- **依赖**：无（或仅标准库）
- **优势**：被所有其他 crate 依赖，修改频率低

### lumen-renderer

- **职责**：定义渲染器接口
- **依赖**：lumen-core
- **优势**：允许多种渲染后端实现

### lumen-renderer-skia

- **职责**：Skia 渲染实现
- **依赖**：lumen-core, lumen-renderer, skia-safe
- **优势**：隔离 skia-safe 这个大型依赖的编译

### lumen-terminal

- **职责**：终端模拟逻辑
- **依赖**：lumen-core, alacritty_terminal
- **优势**：独立开发和测试终端功能

### lumen-ui

- **职责**：窗口管理和事件处理
- **依赖**：lumen-core, winit, raw-window-handle
- **优势**：UI 层变更不影响终端核心

### lumen-system

- **职责**：系统调用、PTY、配置
- **依赖**：lumen-core, windows-rs, tokio
- **优势**：平台相关代码集中管理

### lumen (主程序)

- **职责**：组装所有模块
- **依赖**：所有上述 crate
- **优势**：薄薄的集成层

## 编译优势

### 增量编译

```bash
# 只修改终端逻辑
$ cargo build -p lumen-terminal  # 只编译这个crate

# 只修改渲染器
$ cargo build -p lumen-renderer-skia  # 不重编译terminal
```

### 并行编译

- Cargo 自动并行编译独立的 crate
- 比如 lumen-terminal 和 lumen-ui 可以同时编译

### 缓存利用

- 未修改的 crate 完全不重编译
- 特别有用对于 skia-safe 这种大依赖

## 实施步骤

1. **创建 workspace 结构**

   ```bash
   mkdir -p crates/{lumen-core,lumen-renderer,lumen-renderer-skia,lumen-terminal,lumen-ui,lumen-system,lumen}
   ```

2. **提取 lumen-core**

   - 移动 utils/color.rs -> lumen-core
   - 创建通用错误类型

3. **提取 lumen-renderer**

   - 移动 renderer/mod.rs 中的 trait 定义
   - 保持接口纯净

4. **提取 lumen-renderer-skia**

   - 移动 renderer/skia.rs
   - 独立管理 skia 依赖

5. **逐步迁移其他模块**

   - terminal -> lumen-terminal
   - ui -> lumen-ui
   - system -> lumen-system

6. **更新主程序**
   - main.rs 变成集成代码
   - 使用 workspace 依赖

## 何时采用

**现在适合吗？**

- ✅ **适合**：项目已有清晰的模块划分
- ✅ **适合**：有大型依赖（skia-safe）
- ⚠️ **考虑**：项目还在快速原型阶段

**建议时机：**

1. **立即做**：创建 workspace 结构，但暂不拆分
2. **MVP 后**：当基本功能稳定后再拆分
3. **感到编译慢时**：编译时间>10 秒考虑拆分

## 渐进式迁移

不需要一次性全部拆分，可以逐步进行：

```toml
# 阶段1：只拆分渲染器
[workspace]
members = [".", "crates/lumen-renderer-skia"]

# 阶段2：再拆分终端
members = [".", "crates/lumen-renderer-skia", "crates/lumen-terminal"]

# 阶段3：完全拆分
members = ["crates/*"]
```

## 总结

**优势：**

- 🚀 大幅提升增量编译速度
- 📦 清晰的模块边界和依赖管理
- 🔧 独立开发和测试各模块
- ♻️ 代码复用（可发布独立 crate）

**劣势：**

- 📁 目录结构更复杂
- 🔄 重构时需要修改多个 Cargo.toml
- 🎯 初期设置工作量

**建议：**
对于 Lumen 项目，**建议在完成当前 MVP 后立即采用多 crate 架构**，因为：

1. skia-safe 编译很慢，独立隔离很有价值
2. 模块划分已经很清晰
3. 未来肯定会继续增长
