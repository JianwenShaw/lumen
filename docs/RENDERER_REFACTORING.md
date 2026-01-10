# 渲染器架构重构说明

## 问题分析

### FPS 下降原因

之前 GPU 渲染的 FPS 从 700+降到 200+，主要原因是：

1. **GPU→CPU 回读瓶颈**：每一帧都需要从 GPU 读取像素数据到 CPU

   - `flush_and_submit()` 同步等待 GPU 完成所有渲染
   - 创建临时 CPU surface 用于回读
   - 从 GPU surface 读取像素到 CPU surface（额外拷贝）
   - 从 CPU surface 读取到 GDI bitmap（又一次拷贝）

2. **双重内存复制**：

   ```
   GPU Surface → CPU Surface → GDI Bitmap → Window
   ```

   相比之下，CPU 渲染只需：

   ```
   CPU Surface → GDI Bitmap → Window
   ```

3. **同步等待开销**：GPU 渲染本应异步，但为了通过 GDI 显示，必须同步等待

**结论**：当前的 GPU 渲染实现因为需要通过 GDI 回读显示，比纯 CPU 渲染更慢。真正的 GPU 加速需要 SwapChain 或其他直接显示机制（如 DXGI 或 Metal Layer）。

## 架构重构

### 1. 模块化设计

将渲染器代码按功能和平台分离到独立模块：

```
lumen-renderer-skia/
├── src/
│   ├── lib.rs           # 主入口，渲染器抽象
│   ├── backend.rs       # 后端类型定义
│   ├── utils.rs         # 工具函数
│   ├── cpu.rs           # CPU光栅化实现
│   └── windows_gpu.rs   # Windows GPU实现（可扩展macos_gpu.rs等）
```

### 2. 配置驱动

添加渲染器配置选项：

```toml
[renderer]
# 渲染后端: "gpu" 或 "cpu"
# - "gpu": 使用GPU加速（Windows: D3D12, macOS: Metal, Linux: Vulkan）
#   注意: GPU模式目前通过回读显示，性能可能不如CPU模式
# - "cpu": 使用CPU光栅化（推荐，更稳定）
backend = "cpu"
```

### 3. 优雅的回退机制

实现了配置驱动的渲染器选择：

```rust
pub fn new_with_backend(
    render_context: RenderContext,
    window_handle: NativeWindowHandle,
    font_config: FontConfig,
    preferred_backend: RenderBackend,
) -> Result<Self>
```

- 用户指定 `backend = "gpu"` 时，尝试创建 GPU 渲染器
- 如果 GPU 初始化失败，自动回退到 CPU 渲染
- 用户指定 `backend = "cpu"` 时，直接使用 CPU 渲染
- 跨平台支持：非 Windows 平台自动使用 CPU

### 4. 平台扩展性

新架构为未来的平台支持留出空间：

- `windows_gpu.rs` - Windows D3D12 实现（已完成）
- `macos_gpu.rs` - 未来 macOS Metal 实现
- `linux_gpu.rs` - 未来 Linux Vulkan 实现
- `cpu.rs` - 跨平台 CPU 实现

## 性能对比

| 模式             | FPS  | 说明                      |
| ---------------- | ---- | ------------------------- |
| CPU 渲染         | 700+ | 单次内存复制，稳定高效    |
| GPU 渲染（回读） | 200+ | 三次复制+同步等待，不推荐 |

## 使用建议

1. **默认配置**：使用 CPU 渲染（`backend = "cpu"`）

   - 性能稳定，FPS 可达 700+
   - 跨平台兼容性好
   - 资源占用低

2. **实验性 GPU**：设置 `backend = "gpu"`
   - 目前性能不如 CPU
   - 等待未来实现 SwapChain 直接显示

## 未来改进

**当前 GPU 渲染状态（已实现 SwapChain 但仍需优化）**:

目前 GPU 渲染使用了 DXGI SwapChain 基础设施，但 present 阶段仍需要 GPU→CPU 回读：

```
Skia GPU Surface → CPU Surface (回读) → GDI Bitmap → Window
```

这比纯 CPU 渲染还慢，因为增加了 GPU 同步开销。

**下一步优化方向**:

要真正发挥 GPU 和 SwapChain 的优势，需要：

1. **GPU-to-GPU 复制**: 将 Skia 渲染的 GPU 纹理直接复制到 SwapChain 的 D3D12 后台缓冲

   - 使用 D3D12 CommandList 复制资源
   - 避免 CPU 回读，完全在 GPU 上完成
   - 预期性能：数千 FPS

2. **直接渲染**: 让 Skia 直接渲染到 SwapChain 的后台缓冲资源

   - 需要为每一帧重建 Skia Surface（指向当前 back buffer）
   - 架构复杂但性能最优

3. **平台特定实现**:
   - **Windows**: 如上所述的 D3D12 GPU-to-GPU 复制
   - **macOS**: 使用 Metal Layer 直接显示
   - **Linux**: 使用 Vulkan SwapChain

**当前建议**:

- 对于稳定性和简单性：使用 CPU 渲染（700+ FPS）
- 对于实验和未来优化：使用 GPU 渲染（当前 200+ FPS，优化后可达数千 FPS）

## 代码改进

1. ✅ 模块化：将平台相关代码分离
2. ✅ 配置化：支持运行时选择渲染后端
3. ✅ 回退机制：GPU 失败自动降级
4. ✅ 扩展性：为 macOS/Linux 预留接口
5. ⚠️ 性能优化：等待实现原生 SwapChain
