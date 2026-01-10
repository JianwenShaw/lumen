# GPU 渲染实现总结

本文档记录了 Lumen 终端模拟器中 GPU 加速渲染的实现过程、遇到的问题和解决方案。

## 技术栈

- **Skia Graphics Library**: 2D 图形渲染引擎
  - Version: skia-safe 0.91
  - Features: `["textlayout", "gpu", "d3d"]`
- **Direct3D 12**: Windows 平台 GPU 后端
- **GDI (Graphics Device Interface)**: Windows 传统图形 API，用于最终呈现

## 架构设计

### 渲染后端枚举

```rust
#[derive(Debug, Clone, Copy)]
enum RenderBackend {
    Gpu,  // GPU 加速（Windows: D3D12, macOS: Metal, Linux: Vulkan）
    Cpu,  // CPU 光栅化（回退方案）
}
```

### 初始化流程

1. **创建 D3D12 设备**
   ```rust
   // DXGI Factory -> Adapter -> D3D12 Device -> Command Queue
   let factory: IDXGIFactory4 = CreateDXGIFactory2(...)
   let adapter: IDXGIAdapter1 = factory.EnumAdapters1(0)
   let device: ID3D12Device = D3D12CreateDevice(...)
   let command_queue: ID3D12CommandQueue = device.CreateCommandQueue(...)
   ```

2. **创建 Skia DirectContext**
   ```rust
   let backend_context = BackendContext {
       adapter, device, queue,
       memory_allocator: None,
       protected_context: Protected::No,
   };
   let direct_context = DirectContext::new_d3d(&backend_context, None)
   ```

3. **创建 GPU 渲染表面**
   ```rust
   let surface = gpu::surfaces::render_target(
       &mut direct_context,
       Budgeted::Yes,
       &image_info,
       Some(1),  // MSAA samples
       SurfaceOrigin::TopLeft,
       None, false, None,
   )
   ```

## 核心问题与解决方案

### 问题 1: GPU 表面像素无法读取 ❌

**现象**：
```
WARN lumen_renderer_skia: Failed to read GPU pixels
```

**原因**：
- GPU 渲染目标（Render Target）表面的像素数据存储在 GPU 显存中
- `image.read_pixels()` 直接从 GPU 表面读取会失败
- D3D12 的渲染目标没有 CPU 可访问的映射

**错误实现**：
```rust
// ❌ 错误：直接从 GPU 表面读取
let image = self.surface.image_snapshot();
let success = image.read_pixels(&image_info, dst_buffer, ...);  // 返回 false
```

### 解决方案 1: GPU → CPU 表面中转 ✅

**关键思路**：创建中间 CPU 表面，将 GPU 渲染结果复制到 CPU 可读的内存区域

```rust
fn end_frame(&mut self) -> Result<()> {
    // 1. 刷新 GPU 命令队列
    ctx.flush_and_submit();
    
    // 2. 创建 CPU 可读的临时表面
    let image_info = ImageInfo::new(
        (width, height),
        ColorType::BGRA8888,  // GDI 需要 BGRA 格式
        AlphaType::Premul,
        None,
    );
    let mut cpu_surface = surfaces::raster(&image_info, None, None)?;
    
    // 3. 从 GPU 表面获取快照并绘制到 CPU 表面
    let image = self.surface.image_snapshot();
    cpu_surface.canvas().draw_image(&image, (0, 0), None);
    
    // 4. 从 CPU 表面读取像素（安全可靠）
    let pixmap = cpu_surface.peek_pixels()?;
    let bytes = pixmap.bytes()?;
    
    // 5. 复制到 GDI DIB Section 并呈现
    // ... (详见下方 GDI 呈现部分)
}
```

**性能说明**：
- GPU 渲染本身仍然是加速的（绘制命令在 GPU 执行）
- 仅最后的像素读取需要 GPU → CPU 传输
- 对于 60fps 渲染，开销可接受（每帧 ~1-2ms）

---

### 问题 2: RGBA/BGRA 颜色格式混淆 🎨

**现象**：窗口显示颜色错误（红蓝通道互换）

**原因**：
- Skia GPU 表面通常使用 `RGBA8888` 格式
- Windows GDI 的 `CreateDIBSection` 要求 `BGRA8888` 格式（小端序下的 `BI_RGB`）

**解决方案**：
```rust
// 方案 A: 创建 BGRA 格式的 CPU 表面（推荐）
let image_info = ImageInfo::new(
    (width, height),
    ColorType::BGRA8888,  // ✅ 直接匹配 GDI
    AlphaType::Premul,
    None,
);

// 方案 B: 手动转换颜色通道（备选）
for chunk in pixels.chunks_exact_mut(4) {
    chunk.swap(0, 2);  // R ↔ B
}
```

---

### 问题 3: GDI 呈现管线 🖼️

**完整呈现流程**：

```rust
unsafe {
    // 1. 获取窗口设备上下文
    let hdc = GetDC(Some(hwnd));
    
    // 2. 创建内存 DC（用于离屏绘制）
    let mem_dc = CreateCompatibleDC(Some(hdc));
    
    // 3. 定义位图信息头
    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biWidth: width as i32,
            biHeight: -(height as i32),  // ⚠️ 负值 = top-down（与 Skia 一致）
            biBitCount: 32,
            biCompression: BI_RGB.0,
            // ...
        },
        // ...
    };
    
    // 4. 创建 DIB Section（设备无关位图）
    let mut bits: *mut c_void = null_mut();
    let hbitmap = CreateDIBSection(Some(hdc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0)?;
    
    // 5. 复制像素数据到 DIB
    let dst = slice::from_raw_parts_mut(bits as *mut u8, bytes.len());
    dst.copy_from_slice(bytes);
    
    // 6. 选择位图到内存 DC
    let old_bitmap = SelectObject(mem_dc, HGDIOBJ(hbitmap.0));
    
    // 7. BitBlt（位块传输）到窗口
    BitBlt(hdc, 0, 0, width, height, Some(mem_dc), 0, 0, SRCCOPY);
    
    // 8. 清理资源
    SelectObject(mem_dc, old_bitmap);
    DeleteObject(HGDIOBJ(hbitmap.0));
    DeleteDC(mem_dc);
    ReleaseDC(Some(hwnd), hdc);
}
```

**关键点**：
- `biHeight` 为负值表示 top-down 扫描（像素从上到下），与 Skia 的 `SurfaceOrigin::TopLeft` 对应
- `DIB_RGB_COLORS` 表示使用实际 RGB 值（而非调色板索引）
- `SRCCOPY` 是简单的源复制（无混合）

---

## 性能优化建议

### 1. 避免不必要的表面重建
```rust
fn resize(&mut self, width: u32, height: u32) {
    // ✅ 仅在尺寸变化时重建
    if self.width == width && self.height == height {
        return;
    }
    
    // 重建 GPU 表面...
}
```

### 2. 复用 CPU 表面（待实现）
```rust
struct SkiaRenderer {
    // ...
    readback_surface: Option<Surface>,  // 缓存的 CPU 表面
}

// 仅在尺寸变化时重建
if self.readback_surface.is_none() || size_changed {
    self.readback_surface = Some(surfaces::raster(...));
}
```

### 3. 异步 GPU → CPU 传输（未来）
- 使用 fence/signal 异步等待 GPU 完成
- 双缓冲/三缓冲策略
- 避免 `flush_submit_and_sync_cpu()`（改用 `flush_and_submit()`）

---

## 回退策略

### GPU 初始化失败自动回退 CPU
```rust
let (surface, direct_context, backend) =
    Self::create_gpu_surface(width, height, hwnd)
        .unwrap_or_else(|e| {
            tracing::warn!("GPU init failed: {}, fallback to CPU", e);
            let image_info = ImageInfo::new(..., RGBA8888, ...);
            let surface = surfaces::raster(&image_info, None, None)?;
            (surface, None, RenderBackend::Cpu)
        });
```

### 常见失败原因
- D3D12 驱动不可用（旧系统、虚拟机）
- GPU 设备不支持所需功能级别（< D3D_FEATURE_LEVEL_11_0）
- 显存不足
- 图形驱动崩溃/重置

---

## 调试技巧

### 1. 启用 Skia 日志
```rust
// 在 create_gpu_surface 中添加
tracing::debug!("Creating D3D12 device with adapter: {:?}", adapter_desc);
```

### 2. 验证像素数据
```rust
let bytes = pixmap.bytes()?;
tracing::debug!("First pixel BGRA: {:02X} {:02X} {:02X} {:02X}", 
    bytes[0], bytes[1], bytes[2], bytes[3]);
```

### 3. 检查 D3D12 设备状态
```rust
let removed_reason = device.GetDeviceRemovedReason();
if removed_reason.is_err() {
    tracing::error!("Device removed: {:?}", removed_reason);
}
```

---

## 已知限制

1. **平台支持**：
   - ✅ Windows 10+ (Direct3D 12)
   - ❌ macOS (Metal - 待实现)
   - ❌ Linux (Vulkan - 待实现)

2. **窗口系统**：
   - 当前使用 GDI 呈现（兼容性好但性能一般）
   - 更好的方案：DXGI Swap Chain 直接呈现（待迁移）

3. **颜色空间**：
   - 当前假设 sRGB 色彩空间
   - 不支持 HDR/广色域（需扩展）

---

## 未来改进方向

### 短期（1-2 周）
- [ ] 迁移到 DXGI Swap Chain（消除 GDI 开销）
- [ ] 复用 readback 表面（减少内存分配）
- [ ] 添加 FPS 计数器和性能监控

### 中期（1-2 月）
- [ ] macOS Metal 后端支持
- [ ] Linux Vulkan 后端支持
- [ ] 异步渲染管线（解耦 UI 线程）

### 长期（3+ 月）
- [ ] GPU 文本光栅化（TextBlob + Atlas）
- [ ] 硬件光标支持
- [ ] HDR 渲染支持

---

## 参考资料

- [Skia Graphics Library](https://skia.org/)
- [skia-safe Rust bindings](https://docs.rs/skia-safe/)
- [Direct3D 12 Programming Guide](https://docs.microsoft.com/en-us/windows/win32/direct3d12/)
- [Windows GDI Reference](https://docs.microsoft.com/en-us/windows/win32/gdi/)

---

**最后更新**: 2026-01-10  
**维护者**: Lumen Terminal Team
