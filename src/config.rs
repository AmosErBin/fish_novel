use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

// derive 宏会在编译期生成 trait 实现：
// - Serialize/Deserialize：支持 JSON 编解码
// - Debug/Clone：便于调试和按值复制
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    /// 小说文件路径
    pub novel_path: String,
    /// 窗口透明度 (0.0 ~ 1.0)
    pub opacity: f32,
    /// 字体大小 (px)
    pub font_size: u32,
    /// 每行展示字符数
    pub chars_per_line: usize,
    /// 字体颜色 (十六进制 #RRGGBB)
    pub font_color: String,
    /// 窗口初始 X 坐标
    pub window_x: i32,
    /// 窗口初始 Y 坐标
    pub window_y: i32,
    /// 下一页快捷键
    pub hotkey_next: String,
    /// 上一页快捷键
    pub hotkey_prev: String,
    /// 置顶切换快捷键
    pub hotkey_toggle_top: String,
    /// 隐藏/显示快捷键
    pub hotkey_hide: String,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            novel_path: "novel.txt".to_string(),
            opacity: 0.85,
            font_size: 18,
            chars_per_line: 40,
            font_color: "#E8E8E8".to_string(),
            window_x: 100,
            window_y: 50,
            hotkey_next: "Alt+Right".to_string(),
            hotkey_prev: "Alt+Left".to_string(),
            hotkey_toggle_top: "Alt+T".to_string(),
            hotkey_hide: "Alt+H".to_string(),
        }
    }
}

impl Config {
    pub fn load(path: &str) -> Result<Self> {
        // `Path::new` 只借用 `&str`，不获取所有权；零拷贝创建路径视图。
        if !Path::new(path).exists() {
            let default = Config::default();
            default.save(path)?;
            return Ok(default);
        }
        let content = fs::read_to_string(path)?;
        let config: Config = serde_json::from_str(&content)?;
        // 运行期防御：避免 split/chunks 接收 0 触发 panic。
        anyhow::ensure!(config.chars_per_line > 0, "chars_per_line 必须大于 0");
        Ok(config)
    }

    pub fn save(&self, path: &str) -> Result<()> {
        let content = serde_json::to_string_pretty(self)?;
        fs::write(path, content)?;
        Ok(())
    }
}
