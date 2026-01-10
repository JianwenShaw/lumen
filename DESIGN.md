# Lumen Terminal - 技术设计文档

## 1. 项目背景与目标

### 1.1 项目背景

Windows 平台缺乏兼具美观与性能的现代化终端模拟器。现有终端要么渲染质量不佳，要么性能低下，无法满足高分辨率高刷新率显示器的日常使用需求。

### 1.2 核心目标

- **美观至上**：顶级字体渲染质量，支持连字、子像素抗锯齿、彩色 emoji
- **性能优异**：在 4K 60Hz 屏幕上流畅运行，支持高刷新率显示器（144Hz+）
- **现代化体验**：支持透明度、模糊效果、自定义装饰栏等现代 UI 特性
- **技术务实**：选择成熟稳定的技术栈，避免过度造轮子

### 1.3 非目标

- 不追求终端性能排行榜（如极端日志输出场景）
- 不支持非 Windows 平台（初期）
- 不实现复杂的终端协议扩展（初期）

---

## 2. 技术栈

### 2.1 核心技术选型

| 组件        | 技术选择           | 版本          | 选择理由                   |
| ----------- | ------------------ | ------------- | -------------------------- |
| 编程语言    | Rust               | 1.75+         | 内存安全、高性能、生态成熟 |
| 渲染引擎    | Skia               | 0.91+         | Chrome 级字体渲染质量      |
| 窗口管理    | winit / windows-rs | 0.30+ / 0.62+ | 见备选方案说明             |
| 终端解析    | alacritty_terminal | 0.25+         | 久经考验，兼容性好         |
| Windows API | windows-rs         | 0.62+         | 官方 Rust 绑定             |
| 异步运行时  | tokio              | 1.49+         | 处理 PTY I/O               |

### 2.2 关键依赖说明

#### Skia-safe (渲染核心)

```toml
skia-safe = {
    version = "0.91",
    features = [
        "textlayout",  # 文本布局引擎
        "gpu",         # GPU 加速
        "d3d"          # Direct3D 后端（Windows 最优）
    ]
}
```

- **官方维护**：Skia C++ 库的官方 Rust 绑定
- **使用案例**：Zed 编辑器、Lapce（部分）
- **质量保证**：与 Chrome/Android 共享同一渲染引擎

#### alacritty_terminal (终端模拟器)

```toml
alacritty_terminal = "0.25"
vte = "0.13"  # 终端转义序列解析器
```

- **广泛使用**：Alacritty 验证，性能和兼容性出色
- **协议完整**：支持 VT100/VT220/xterm 等主流协议
- **分离式设计**：终端逻辑与渲染解耦

#### winit (窗口抽象) - 方案 A

```toml
winit = "0.30"
raw-window-handle = "0.6"
```

- **生态标准**：Rust GUI/游戏领域标配，Bevy/egui/wgpu 都在用
- **跨平台**：为未来 macOS/Linux 支持留余地
- **成熟稳定**：维护频率低是因为 API 已稳定，非活跃度问题
- **风险评估**：⚠️ 低频维护可能导致新 Windows API 支持滞后

#### windows-rs (原生窗口) - 方案 B (备选)

```toml
windows = { version = "0.62", features = [
    "Win32_UI_WindowsAndMessaging",
    "Win32_Graphics_Gdi",
    "Win32_System_LibraryLoader",
] }
```

- **官方支持**：微软官方维护，紧跟 Windows API 更新
- **零抽象开销**：直接调用 Win32 API，无中间层
- **最佳集成**：DWM、亚克力效果等 Windows 特性支持最好
- **劣势**：⚠️ 跨平台需要大量 #[cfg] 代码

**推荐决策**：

- 初期使用 **winit**（快速原型，代码简洁）
- 遇到 Windows 特性限制时切换到 **windows-rs**（架构已预留接口）

---

## 3. 架构设计

### 3.1 整体架构

```
┌─────────────────────────────────────────────────────┐
│                   Lumen Terminal                    │
├─────────────────────────────────────────────────────┤
│  UI Layer (Presentation)                            │
│  ├─ WindowManager      ← winit 窗口事件            │
│  ├─ TitleBar           ← 自定义装饰栏               │
│  ├─ TabStrip           ← 标签页管理                 │
│  └─ ScrollBar          ← 滚动条                     │
├─────────────────────────────────────────────────────┤
│  Rendering Layer                                    │
│  ├─ SkiaRenderer       ← Skia 渲染管线             │
│  │   ├─ TextRenderer   ← 字体光栅化 + 布局         │
│  │   ├─ ShapeRenderer  ← 装饰元素（圆角、阴影）    │
│  │   └─ GlyphCache     ← 字形纹理缓存              │
│  └─ CompositionManager ← 多层合成                  │
├─────────────────────────────────────────────────────┤
│  Terminal Layer                                     │
│  ├─ Terminal           ← alacritty_terminal         │
│  ├─ Grid               ← 字符网格状态               │
│  └─ Cursor             ← 光标管理                   │
├─────────────────────────────────────────────────────┤
│  System Layer                                       │
│  ├─ PtyManager         ← PTY 进程管理 (conpty)     │
│  ├─ EventLoop          ← tokio 异步运行时          │
│  └─ ConfigManager      ← 配置热重载                 │
└─────────────────────────────────────────────────────┘
```

### 3.2 模块职责边界

#### 3.2.1 UI Layer

**职责**：处理用户输入、窗口事件、UI 元素绘制  
**边界**：

- ✅ 键盘/鼠标事件处理
- ✅ 窗口生命周期管理
- ✅ 装饰栏/标签页 UI 逻辑
- ❌ 不直接操作终端状态
- ❌ 不处理 PTY 通信

**关键接口**：

```rust
trait UIComponent {
    fn handle_event(&mut self, event: &WindowEvent) -> EventResponse;
    fn render(&self, canvas: &Canvas);
    fn layout(&mut self, bounds: Rect);
}
```

#### 3.2.2 Rendering Layer

**职责**：将终端状态转换为屏幕像素  
**边界**：

- ✅ Skia Canvas 管理
- ✅ 字形缓存与纹理管理
- ✅ 渲染优化（脏矩形、增量渲染）
- ❌ 不处理终端逻辑
- ❌ 不直接响应输入事件

**关键接口**：

```rust
trait Renderer {
    fn render_frame(&mut self, terminal: &Terminal, dirty: &DirtyRegion);
    fn resize(&mut self, width: u32, height: u32);
    fn set_font(&mut self, font: Font);
}
```

#### 3.2.3 Terminal Layer

**职责**：维护终端状态，处理转义序列  
**边界**：

- ✅ 字符网格管理
- ✅ VTE 序列解析
- ✅ 光标状态跟踪
- ❌ 不关心如何渲染
- ❌ 不处理 PTY I/O

**关键接口**：

```rust
// 直接使用 alacritty_terminal::Term
impl Terminal {
    fn process_input(&mut self, data: &[u8]);
    fn get_grid(&self) -> &Grid;
    fn get_cursor(&self) -> Cursor;
}
```

#### 3.2.4 System Layer

**职责**：操作系统交互、进程管理  
**边界**：

- ✅ PTY 创建与销毁
- ✅ 异步 I/O 调度
- ✅ 配置文件管理
- ❌ 不处理渲染
- ❌ 不处理 UI 逻辑

---

### 3.3 项目目录结构

```
lumen/
├── Cargo.toml
├── Cargo.lock
├── DESIGN.md              # 本文档
├── README.md
│
├── src/
│   ├── main.rs            # 程序入口，事件循环
│   │
│   ├── ui/                # UI Layer
│   │   ├── mod.rs
│   │   ├── window.rs      # WindowManager
│   │   ├── titlebar.rs    # 自定义装饰栏
│   │   ├── tabstrip.rs    # 标签页
│   │   └── input.rs       # 输入处理
│   │
│   ├── renderer/          # Rendering Layer
│   │   ├── mod.rs
│   │   ├── skia.rs        # SkiaRenderer
│   │   ├── text.rs        # TextRenderer (字体渲染)
│   │   ├── glyph_cache.rs # 字形缓存
│   │   └── compositor.rs  # 多层合成
│   │
│   ├── terminal/          # Terminal Layer
│   │   ├── mod.rs
│   │   ├── grid.rs        # 字符网格封装
│   │   └── cursor.rs      # 光标管理
│   │
│   ├── system/            # System Layer
│   │   ├── mod.rs
│   │   ├── pty.rs         # PTY 管理 (Windows conpty)
│   │   ├── config.rs      # 配置管理
│   │   └── platform/      # 平台特定代码
│   │       └── windows.rs # Windows API 封装
│   │
│   └── utils/             # 工具模块
│       ├── mod.rs
│       ├── color.rs       # 颜色转换
│       └── metrics.rs     # 性能监控
│
├── assets/                # 资源文件
│   ├── fonts/             # 内置字体
│   └── icons/             # 图标
│
├── config/                # 默认配置
│   └── default.toml
│
└── tests/                 # 集成测试
    ├── rendering_test.rs
    └── terminal_test.rs
```

---

## 4. 性能优化策略

### 4.1 当前架构下的优化

#### 4.1.1 增量渲染

```rust
// 仅重绘变化区域
struct DirtyRegion {
    lines: RangeSet,  // 变化的行范围
    full_redraw: bool,
}

impl Renderer {
    fn render_incremental(&mut self, dirty: &DirtyRegion) {
        if dirty.full_redraw {
            self.render_all();
        } else {
            for line in dirty.lines {
                self.render_line(line);
            }
        }
    }
}
```

#### 4.1.2 字形缓存优化

```rust
// 三级缓存策略
struct GlyphCache {
    // L1: 热点字形（ASCII）- 直接内存
    hot_glyphs: HashMap<char, SkImage>,

    // L2: 常用字形 - GPU 纹理图集
    atlas: TextureAtlas,

    // L3: 冷字形 - 按需光栅化
    cold_cache: LruCache<char, SkImage>,
}
```

#### 4.1.3 异步光栅化

```rust
// 将字形光栅化移到后台线程
async fn preload_glyphs(chars: Vec<char>) {
    tokio::task::spawn_blocking(move || {
        for ch in chars {
            rasterize_glyph(ch);
        }
    });
}
```

### 4.2 性能不足时的迁移方案

#### 方案 A：混合渲染架构 (推荐)

**触发条件**：4K 144Hz+ 下滚动卡顿（>16ms/frame）

**改造方案**：

```
保留：Skia 用于装饰栏、UI 元素
新增：WGPU 专门渲染文本区域
```

**实施步骤**：

1. 引入 `wgpu` + `glyphon`
2. 将字形缓存从 Skia 迁移到 GPU 纹理
3. 文本渲染改用 WGPU compute shader
4. Skia 渲染到离屏纹理，WGPU 合成

**代码改动量**：中等（~2000 行，主要在 renderer/ 模块）

**性能预期**：3-5x 提升

---

#### 方案 B：Skia GPU 后端优化

**触发条件**：字形缓存命中率低

**改造方案**：

```toml
skia-safe = {
    features = ["d3d", "vulkan"]  # 启用更多 GPU 后端
}
```

**优化点**：

- 使用 Skia 的 GPU 表面（`Surface::new_render_target`）
- 启用 Skia 的 GrDirectContext 共享
- 使用 MSAA/SSAA 提升质量的同时利用 GPU

**代码改动量**：小（~500 行）

**性能预期**：1.5-2x 提升

---

#### 方案 C：完全迁移到 WGPU (最后手段)

**触发条件**：Skia 根本无法满足需求

**改造方案**：

```
替换：skia-safe → wgpu + glyphon + lyon
文本：使用 swash 离线生成高质量字形纹理
UI：使用 lyon 进行 2D 路径光栅化
```

**实施步骤**：

1. 保留现有架构，只替换 Renderer 层
2. 重写 text.rs 使用 glyphon
3. 重写 titlebar.rs 使用 lyon
4. 调整 glyph_cache.rs 适配 GPU 纹理

**代码改动量**：大（~5000 行）

**性能预期**：5-10x 提升，但字体质量可能下降 10-15%

---

### 4.3 性能监控指标

```rust
struct PerformanceMetrics {
    frame_time: Duration,        // 每帧耗时
    glyph_cache_hit_rate: f32,   // 缓存命中率
    dirty_region_ratio: f32,     // 脏区域占比
    skia_raster_time: Duration,  // Skia 光栅化耗时
}

// 目标指标
const TARGET_METRICS: PerformanceMetrics = {
    frame_time: Duration::from_millis(8),  // 4K 60Hz 允许 16ms，留 50% 余量
    glyph_cache_hit_rate: 0.95,            // 95% 缓存命中
    dirty_region_ratio: 0.1,               // 仅 10% 区域重绘
};
```

---

## 5. 第三方依赖选择标准

### 5.1 必须满足的条件

1. ✅ **官方或广泛使用**：GitHub Star > 500 或被知名项目采用
2. ✅ **活跃维护**：最近 6 个月内有提交
3. ✅ **文档完善**：有 docs.rs 文档和示例
4. ✅ **稳定版本**：版本号 ≥ 0.3（或明确标注 production-ready）

### 5.2 已选依赖评估

| 依赖               | Stars       | 最近更新 | 使用案例   | 评级       |
| ------------------ | ----------- | -------- | ---------- | ---------- |
| skia-safe          | 800+        | 活跃     | Zed, Servo | ⭐⭐⭐⭐⭐ |
| winit              | 4.5k+       | 活跃     | Bevy, egui | ⭐⭐⭐⭐⭐ |
| alacritty_terminal | 包含在 55k+ | 活跃     | Alacritty  | ⭐⭐⭐⭐⭐ |
| windows-rs         | 10k+        | 官方维护 | 微软官方   | ⭐⭐⭐⭐⭐ |
| tokio              | 26k+        | 活跃     | 行业标准   | ⭐⭐⭐⭐⭐ |

### 5.3 备选依赖（性能优化时）

| 依赖        | 用途          | 条件           |
| ----------- | ------------- | -------------- |
| wgpu        | GPU 渲染      | 性能不足时     |
| glyphon     | WGPU 文本渲染 | 迁移到 WGPU    |
| lyon        | 2D 路径光栅化 | 需要自定义形状 |
| cosmic-text | 文本布局      | 需要更多控制   |

---

## 6. 开发阶段规划

### Phase 1: MVP (2-3 周)

- [x] 项目脚手架
- [ ] Skia + winit 窗口初始化
- [ ] 基础文本渲染（单色、无装饰）
- [ ] PTY 集成
- [ ] 基本输入处理

**验收标准**：能运行 `dir` 命令并正确显示输出

---

### Phase 2: 美化 (2-3 周)

- [ ] 字体渲染优化（子像素抗锯齿、连字）
- [ ] 自定义装饰栏
- [ ] 透明度/模糊效果
- [ ] 配置系统
- [ ] 主题支持

**验收标准**：视觉效果达到设计预期

---

### Phase 3: 优化 (1-2 周)

- [ ] 字形缓存
- [ ] 增量渲染
- [ ] 性能监控
- [ ] 4K 高刷测试

**验收标准**：4K 60Hz 下 <8ms/frame

---

### Phase 4: 完善 (持续)

- [ ] 标签页支持
- [ ] 分屏
- [ ] 快捷键系统
- [ ] 性能优化迭代

---

## 7. 风险评估

| 风险               | 概率 | 影响 | 缓解措施                           |
| ------------------ | ---- | ---- | ---------------------------------- |
| Skia 编译困难      | 中   | 高   | 使用预编译二进制，准备 Docker 环境 |
| 性能不达标         | 低   | 中   | 已准备混合/迁移方案                |
| Windows API 兼容性 | 低   | 中   | 使用 windows-rs 官方绑定           |
| 字形缓存内存占用   | 中   | 低   | 实现 LRU 策略，设置上限            |

---

## 8. 成功指标

### 8.1 性能指标

- 4K 60Hz 下平均帧时间 < 8ms
- 字形缓存命中率 > 95%
- 冷启动时间 < 500ms
- 内存占用 < 200MB（单窗口）

### 8.2 质量指标

- 字体渲染主观评分 ≥ VSCode
- 支持 Fira Code / Cascadia Code 连字
- 支持彩色 emoji (Segoe UI Emoji)
- 无明显渲染瑕疵

### 8.3 开发指标

- 单元测试覆盖率 > 60%
- 文档完整度 > 80%
- 编译时间（首次）< 5 分钟
- 编译时间（增量）< 10 秒

---

## 9. 参考资源

### 9.1 学习资源

- [Skia 官方文档](https://skia.org/docs/)
- [Alacritty 源码分析](https://github.com/alacritty/alacritty)
- [VTE 协议规范](https://vt100.net/)
- [Windows Terminal 源码](https://github.com/microsoft/terminal)

### 9.2 类似项目

- Alacritty (Rust + OpenGL)
- Wezterm (Rust + OpenGL)
- Zed (Rust + Metal + Skia)
- Lapce (Rust + WGPU)

---

**文档版本**: v1.0  
**最后更新**: 2026-01-10  
**维护者**: Lumen Team
