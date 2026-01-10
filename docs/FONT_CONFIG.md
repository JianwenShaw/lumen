# 字体配置指南

## 字体回退机制

Lumen Terminal 实现了类似 VSCode 的智能字体回退机制。当主字体不支持某个字符（如中文、emoji）时，会自动尝试使用备用字体列表中的字体。

## 配置方式

在 `config/default.toml` 中配置：

```toml
[font]
family = "Cascadia Code"  # 主字体（用于英文、数字、符号）
size = 14.0
fallback = []              # 留空使用平台默认值
```

### 自定义字体回退

如果需要自定义字体回退列表：

```toml
[font]
family = "JetBrains Mono"
size = 14.0
fallback = [
    "Consolas",
    "Microsoft YaHei UI",    # 中文支持
    "Segoe UI Emoji"         # Emoji 支持
]
```

## 平台默认配置

### Windows

- **主字体**: Consolas, Courier New
- **中文**: Microsoft YaHei UI, Microsoft YaHei
- **Emoji**: Segoe UI Emoji, Segoe UI Symbol
- **备选**: Arial Unicode MS, Segoe UI

### macOS

- **主字体**: Menlo, Monaco
- **中文**: PingFang SC
- **Emoji**: Apple Color Emoji
- **备选**: SF Pro, Helvetica Neue

### Linux

- **主字体**: DejaVu Sans Mono, Liberation Mono
- **中文**: Noto Sans CJK SC
- **Emoji**: Noto Color Emoji
- **备选**: DejaVu Sans, FreeSans

## 工作原理

1. 渲染文本时逐字符检查
2. 如果主字体支持该字符，使用主字体
3. 如果不支持，按顺序尝试 fallback 列表中的字体
4. 使用第一个支持该字符的字体进行渲染

这样可以确保：

- 英文和代码使用等宽字体，保持对齐
- 中文自动切换到合适的中文字体
- Emoji 和特殊符号正确显示

## 推荐字体

### 等宽编程字体

- JetBrains Mono
- Cascadia Code
- Fira Code
- Source Code Pro
- Consolas (Windows)
- Menlo (macOS)

### 中文字体

- Microsoft YaHei (Windows)
- PingFang SC (macOS)
- Noto Sans CJK SC (Linux)

查看 `config/example-custom-fonts.toml` 获取更多配置示例。
