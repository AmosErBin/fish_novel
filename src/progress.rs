use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

const PROGRESS_FILE: &str = "progress.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Progress {
    /// 当前阅读的小说文件路径
    pub novel_path: String,
    /// 当前行在文件中的字节偏移量
    pub byte_offset: u64,
    /// 当前显示的行号（用于显示进度信息）
    pub line_number: usize,
}

impl Progress {
    // `&str` 作为借用参数，调用方仍保留字符串所有权。
    pub fn new(novel_path: &str) -> Self {
        Progress {
            novel_path: novel_path.to_string(),
            byte_offset: 0,
            line_number: 0,
        }
    }

    pub fn load(novel_path: &str) -> Self {
        // 这里选择“容错恢复”策略：任何 I/O / JSON 错误都回退到默认进度。
        if !Path::new(PROGRESS_FILE).exists() {
            return Progress::new(novel_path);
        }
        let content = match fs::read_to_string(PROGRESS_FILE) {
            Ok(c) => c,
            Err(_) => return Progress::new(novel_path),
        };
        let progress: Progress = match serde_json::from_str(&content) {
            Ok(p) => p,
            Err(_) => return Progress::new(novel_path),
        };
        // 如果小说路径变更，重置进度
        if progress.novel_path != novel_path {
            return Progress::new(novel_path);
        }
        progress
    }

    pub fn save(&self) -> Result<()> {
        // `&self` 只读借用，不会转移 Progress 的所有权。
        let content = serde_json::to_string_pretty(self)?;
        fs::write(PROGRESS_FILE, content)?;
        Ok(())
    }
}
