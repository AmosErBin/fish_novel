use anyhow::{Context, Result};
use std::fs::File;
use std::io::{BufRead, BufReader, Seek, SeekFrom};

/// 一个显示页的位置：行字节偏移 + 该行内的段索引
#[derive(Clone, Debug)]
struct PageEntry {
    line_offset: u64,
    seg_index: usize,
}

pub struct NovelReader {
    // `BufReader<File>` 通过组合（composition）实现高效按行读取。
    reader: BufReader<File>,
    /// 已访问页的历史，支持前进/后退
    history: Vec<PageEntry>,
    /// 当前历史游标（不一定在末端）
    history_index: usize,
    /// 逻辑页号（仅用于进度显示）
    pub current_line: usize,
    pub file_size: u64,
    pub chars_per_line: usize,
}

impl NovelReader {
    pub fn new(path: &str, chars_per_line: usize) -> Result<Self> {
        anyhow::ensure!(chars_per_line > 0, "chars_per_line 必须大于 0");
        let file = File::open(path).with_context(|| format!("无法打开小说文件: {}", path))?;
        let file_size = file.metadata()?.len();
        let reader = BufReader::with_capacity(64 * 1024, file);
        Ok(NovelReader {
            reader,
            history: vec![PageEntry {
                line_offset: 0,
                seg_index: 0,
            }],
            history_index: 0,
            current_line: 0,
            file_size,
            chars_per_line,
        })
    }

    // `&mut self` 代表独占可变借用：调用期间其它借用都不能并存。
    pub fn seek_to(&mut self, byte_offset: u64, line_number: usize) -> Result<()> {
        self.reader.seek(SeekFrom::Start(byte_offset))?;
        self.history = vec![PageEntry {
            line_offset: byte_offset,
            seg_index: 0,
        }];
        self.history_index = 0;
        self.current_line = line_number;
        Ok(())
    }

    /// 读取指定偏移处的完整行，返回 (去掉换行符的内容, 原始字节数含换行)
    fn read_raw_line(&mut self, offset: u64) -> Result<(String, usize)> {
        self.reader.seek(SeekFrom::Start(offset))?;
        let mut raw = String::new();
        let bytes = self.reader.read_line(&mut raw)?;
        let content = raw.trim_end_matches(['\n', '\r']).to_string();
        Ok((content, bytes))
    }

    /// 将一行按 chars_per_line 切成等长段
    fn split_segments(line: &str, chars_per_line: usize) -> Vec<String> {
        // 先转 `Vec<char>`，避免直接按字节切片破坏 UTF-8 边界。
        let chars: Vec<char> = line.chars().collect();
        if chars.is_empty() {
            return vec![String::new()];
        }
        chars
            .chunks(chars_per_line)
            .map(|c| c.iter().collect())
            .collect()
    }

    /// 当前页内容（不移动游标）
    pub fn current_content(&mut self) -> Result<String> {
        // 先 clone 出 PageEntry，避免持有对 `self.history` 的借用后再调用 `&mut self` 方法。
        // 这属于 Rust 借用检查中的典型“缩短借用生命周期”写法。
        let entry = self.history[self.history_index].clone();
        let (raw, _) = self.read_raw_line(entry.line_offset)?;
        let segs = Self::split_segments(&raw, self.chars_per_line);
        Ok(segs.get(entry.seg_index).cloned().unwrap_or_default())
    }

    pub fn current_offset(&self) -> u64 {
        self.history[self.history_index].line_offset
    }

    /// 下一页
    pub fn next(&mut self) -> Result<String> {
        // ── 如果游标不在末端，说明曾经 prev 过，直接前进到下一条历史 ──
        if self.history_index < self.history.len() - 1 {
            self.history_index += 1;
            self.current_line += 1;
            return self.current_content();
        }

        // ── 游标在历史末端，需要计算并追加下一页 ────────────────────────
        let entry = self.history[self.history_index].clone();
        let (raw, bytes_read) = self.read_raw_line(entry.line_offset)?;

        if bytes_read == 0 {
            return Ok("[ 已到达末尾 ]".to_string());
        }

        let segs = Self::split_segments(&raw, self.chars_per_line);

        let next_entry = if entry.seg_index + 1 < segs.len() {
            // 同一行的下一段
            PageEntry {
                line_offset: entry.line_offset,
                seg_index: entry.seg_index + 1,
            }
        } else {
            // 跳到文件下一行
            let next_line_offset = entry.line_offset + bytes_read as u64;
            // 检查是否到达文件末尾
            let (_, check) = self.read_raw_line(next_line_offset)?;
            if check == 0 {
                return Ok("[ 已到达末尾 ]".to_string());
            }
            PageEntry {
                line_offset: next_line_offset,
                seg_index: 0,
            }
        };

        // 追加到历史，限制最大长度防止内存无限增长
        self.history.push(next_entry);
        if self.history.len() > 2000 {
            // `Vec::remove(0)` 是 O(n)；这里历史上限较小，可接受。
            self.history.remove(0);
            // remove(0) 把所有 index 都往前移了 1，history_index 也要跟着减 1
            // 但此时 history_index 指向的是刚刚追加的末端，减 1 后依然是末端
            if self.history_index > 0 {
                self.history_index -= 1;
            }
        }
        // 前进到末端（即刚追加的页）
        self.history_index = self.history.len() - 1;
        self.current_line += 1;

        self.current_content()
    }

    /// 上一页
    pub fn prev(&mut self) -> Result<String> {
        if self.history_index == 0 {
            return Ok("[ 已到达开头 ]".to_string());
        }
        self.history_index -= 1;
        if self.current_line > 0 {
            self.current_line -= 1;
        }
        self.current_content()
    }
}
