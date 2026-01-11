//! 配置管理

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// 应用配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default)]
    pub window: WindowConfig,
    #[serde(default)]
    pub font: FontConfigData,
    #[serde(default)]
    pub colors: ColorConfig,
    #[serde(default)]
    pub terminal: TerminalConfig,
    #[serde(default)]
    pub renderer: RendererConfig,

    /// 键盘快捷键映射（可在配置文件中覆盖/新增）
    /// 示例：ctrl+c = "quit.window"
    #[serde(default)]
    pub keybindings: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RendererConfig {
    /// 渲染后端: "gpu" 或 "cpu"
    #[serde(default = "default_renderer_backend")]
    pub backend: String,

    /// 是否启用垂直同步（vsync）。
    /// - true: 更平滑、无撕裂，但帧率通常被显示器刷新率限制
    /// - false: 帧率不受限制（更适合做性能测试），但可能撕裂
    #[serde(default = "default_renderer_vsync")]
    pub vsync: bool,
}

impl Default for RendererConfig {
    fn default() -> Self {
        Self {
            backend: default_renderer_backend(),
            vsync: default_renderer_vsync(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WindowConfig {
    #[serde(default = "default_window_width")]
    pub width: u32,
    #[serde(default = "default_window_height")]
    pub height: u32,
    #[serde(default)]
    pub transparent: bool,
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            width: default_window_width(),
            height: default_window_height(),
            transparent: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FontConfigData {
    #[serde(default = "default_font_family")]
    pub family: String,
    #[serde(default = "default_font_size")]
    pub size: f32,
    #[serde(default)]
    pub fallback: Vec<String>,
}

impl Default for FontConfigData {
    fn default() -> Self {
        Self {
            family: default_font_family(),
            size: default_font_size(),
            fallback: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ColorConfig {
    #[serde(default = "default_background")]
    pub background: String,
    #[serde(default = "default_foreground")]
    pub foreground: String,
}

impl Default for ColorConfig {
    fn default() -> Self {
        Self {
            background: default_background(),
            foreground: default_foreground(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TerminalConfig {
    #[serde(default = "default_shell")]
    pub shell: String,
    #[serde(default = "default_columns")]
    pub columns: u32,
    #[serde(default = "default_rows")]
    pub rows: u32,
}

impl Default for TerminalConfig {
    fn default() -> Self {
        Self {
            shell: default_shell(),
            columns: default_columns(),
            rows: default_rows(),
        }
    }
}

// 默认值函数
fn default_window_width() -> u32 {
    1200
}
fn default_window_height() -> u32 {
    800
}
fn default_font_family() -> String {
    "Cascadia Code".to_string()
}
fn default_font_size() -> f32 {
    18.0
}
fn default_background() -> String {
    "#1e1e28".to_string()
}
fn default_foreground() -> String {
    "#ffffff".to_string()
}

#[cfg(target_os = "windows")]
fn default_shell() -> String {
    "powershell.exe".to_string()
}
#[cfg(target_os = "macos")]
fn default_shell() -> String {
    "/bin/zsh".to_string()
}
#[cfg(target_os = "linux")]
fn default_shell() -> String {
    "/bin/bash".to_string()
}
#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
fn default_shell() -> String {
    "sh".to_string()
}

fn default_columns() -> u32 {
    80
}
fn default_rows() -> u32 {
    24
}
fn default_renderer_backend() -> String {
    "cpu".to_string() // 默认使用CPU渲染，更稳定
}

fn default_renderer_vsync() -> bool {
    true
}

fn default_keybindings() -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    map.insert("ctrl+c".to_string(), "quit.window".to_string());
    map
}

fn merge_keybindings(user: BTreeMap<String, String>) -> BTreeMap<String, String> {
    let mut merged = default_keybindings();
    for (k, v) in user {
        merged.insert(k, v);
    }
    merged
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            window: WindowConfig::default(),
            font: FontConfigData::default(),
            colors: ColorConfig::default(),
            terminal: TerminalConfig::default(),
            renderer: RendererConfig::default(),
            keybindings: default_keybindings(),
        }
    }
}

impl AppConfig {
    /// 获取平台特定的配置文件路径
    /// - Windows: ~/lumen.config.toml
    /// - macOS/Linux: ~/.config/lumen/lumen.config.toml
    pub fn default_config_path() -> Result<PathBuf> {
        #[cfg(target_os = "windows")]
        {
            let home = std::env::var("USERPROFILE")
                .or_else(|_| std::env::var("HOME"))
                .context("Cannot find home directory")?;
            Ok(PathBuf::from(home).join("lumen.config.toml"))
        }

        #[cfg(not(target_os = "windows"))]
        {
            let home = std::env::var("HOME").context("Cannot find home directory")?;
            let config_dir = PathBuf::from(home).join(".config").join("lumen");
            Ok(config_dir.join("lumen.config.toml"))
        }
    }

    /// 生成默认配置文件的 TOML 内容
    fn default_config_toml() -> String {
        let default = Self::default();
        toml::to_string_pretty(&default).unwrap_or_else(|_| {
            // 如果序列化失败，提供一个手写的默认配置
            concat!(
                "# Lumen Terminal 配置文件\n",
                "\n",
                "[window]\n",
                "width = 1200\n",
                "height = 800\n",
                "transparent = false\n",
                "\n",
                "[font]\n",
                "family = \"Cascadia Code\"\n",
                "size = 18.0\n",
                "# 字体回退列表 - 当主字体不支持某些字符时按顺序尝试这些字体\n",
                "# 留空则使用平台默认值（Windows/macOS/Linux 各有不同的默认字体）\n",
                "# 示例: fallback = [\"Consolas\", \"Microsoft YaHei UI\", \"Segoe UI Emoji\"]\n",
                "fallback = []\n",
                "\n",
                "[colors]\n",
                "background = \"#1e1e28\"\n",
                "foreground = \"#ffffff\"\n",
                "\n",
                "[terminal]\n",
                "shell = \"powershell.exe\"\n",
                "columns = 80\n",
                "rows = 24\n",
                "\n",
                "[renderer]\n",
                "# 渲染后端: \"gpu\" 或 \"cpu\"\n",
                "# - \"gpu\": 使用GPU加速（Windows: D3D12, macOS: Metal, Linux: Vulkan）\n",
                "#   注意: GPU模式使用SwapChain back buffer直绘（推荐开启vsync避免撕裂）\n",
                "# - \"cpu\": 使用CPU光栅化（推荐，更稳定）\n",
                "backend = \"cpu\"\n",
                "\n",
                "# 是否启用垂直同步（vsync）。关闭可用于跑分，但可能撕裂\n",
                "vsync = true\n",
                "\n",
                "[keybindings]\n",
                "# 键盘快捷键（默认可在此覆盖/新增）\n",
                "# 格式: <modifiers>+<key> = \"action\"\n",
                "# 例: ctrl+c = \"quit.window\"\n",
                "ctrl+c = \"quit.window\"\n",
            )
            .to_string()
        })
    }

    /// 确保配置文件存在，如果不存在则创建默认配置
    pub fn ensure_config_exists(path: &Path) -> Result<()> {
        if !path.exists() {
            // 确保父目录存在
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).context("Failed to create config directory")?;
            }

            // 创建默认配置文件
            let default_content = Self::default_config_toml();
            std::fs::write(path, default_content).context("Failed to write default config file")?;

            tracing::info!("Created default config file at: {}", path.display());
        }
        Ok(())
    }

    /// 从 TOML 文件加载配置
    pub fn load_from_file<P: AsRef<Path>>(path: P) -> Result<Self> {
        let content = std::fs::read_to_string(path).context("Failed to read config file")?;
        let mut config: AppConfig =
            toml::from_str(&content).context("Failed to parse config file")?;
        // 允许用户仅覆盖部分键位：始终在默认键位上做 overlay
        config.keybindings = merge_keybindings(std::mem::take(&mut config.keybindings));
        Ok(config)
    }

    /// 加载配置，失败时返回默认值
    pub fn load_or_default<P: AsRef<Path>>(path: P) -> Self {
        Self::load_from_file(path).unwrap_or_default()
    }

    /// 加载用户配置（使用平台默认路径）
    /// 如果配置文件不存在，会自动创建
    pub fn load_user_config() -> Result<Self> {
        let config_path = Self::default_config_path()?;

        // 确保配置文件存在
        Self::ensure_config_exists(&config_path)?;

        // 加载配置
        let config = Self::load_from_file(&config_path)
            .with_context(|| format!("Failed to load config from {}", config_path.display()))?;

        tracing::info!("Loaded config from: {}", config_path.display());
        Ok(config)
    }
}
