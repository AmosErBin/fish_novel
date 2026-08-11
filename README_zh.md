# fish_novel

[English](README.md) | 简体中文

基于 Rust 的透明悬浮窗小说阅读器，当前实现为 macOS 原生窗口版本。

## 当前实现状态

- 仅支持 macOS（`src/macos_ui.rs`）
- 透明无边框悬浮窗，单行显示文本
- 全局热键翻页、置顶切换、隐藏/显示
- 自动保存阅读进度并在下次启动恢复

## 功能说明

### 1) 阅读行为

- 从本地 `.txt` 文件按需读取，不会一次性加载全文
- 按“行”读取后，再按 `chars_per_line` 切分成多个片段显示
- 下一页/上一页基于“片段历史”导航（不是整章分页）
- 到开头或末尾时会显示提示：`[ 已到达开头 ]`、`[ 已到达末尾 ]`

### 2) 窗口行为

- 无边框透明窗口，可拖动
- 支持置顶/取消置顶
- 支持隐藏/显示窗口
- 鼠标悬停 tooltip 显示：页号、百分比进度、置顶状态

### 3) 进度行为

- 进度文件：`progress.json`
- 保存字段：`novel_path`、`byte_offset`、`line_number`
- 仅在翻页时更新并落盘
- 如果更换了 `novel_path`，进度会自动重置

## 快速开始

### 环境要求

- Rust stable（edition 2021）
- macOS（需可编译 Cocoa/ObjC 依赖）

### 运行

1. 在项目根目录准备 `config.json`（不存在会自动生成默认配置）
2. 修改 `config.json` 中的 `novel_path` 为你的小说路径
3. 启动：

```bash
cargo run --release
```

## 配置文件

配置文件路径：`./config.json`

| 字段 | 类型 | 说明 |
|------|------|------|
| `novel_path` | string | 小说文件路径 |
| `opacity` | float | 背景透明度（建议 `0.0 ~ 1.0`） |
| `font_size` | u32 | 字号（px） |
| `chars_per_line` | usize | 每屏显示字符数（按字符切片） |
| `font_color` | string | 字体颜色（`#RRGGBB`） |
| `window_x` | i32 | 初始 X 坐标 |
| `window_y` | i32 | 初始 Y 坐标 |
| `hotkey_next` | string | 下一页快捷键 |
| `hotkey_prev` | string | 上一页快捷键 |
| `hotkey_toggle_top` | string | 置顶切换快捷键 |
| `hotkey_hide` | string | 隐藏/显示快捷键 |

默认快捷键：

- `Alt+Right`: 下一页
- `Alt+Left`: 上一页
- `Alt+T`: 置顶切换
- `Alt+H`: 隐藏/显示

支持修饰键：`Alt`、`Ctrl`、`Shift`、`Meta`。  
支持主键：`A-Z`、方向键、`Space`、`Enter`、`Esc`、`Tab`、`F1-F12`。

## 项目结构

```text
fish_novel/
├── Cargo.toml
├── config.json          # 运行配置（可自动生成）
├── progress.json        # 阅读进度（运行时生成）
├── src/
│   ├── main.rs
│   ├── config.rs
│   ├── reader.rs
│   ├── progress.rs
│   ├── hotkey.rs
│   └── macos_ui.rs
└── README.md
```

## 已知限制

- 非 macOS 平台当前仅打印提示，不会启动 UI
- 文本读取流程按 UTF-8 读取，GBK 文本建议先转码
- `progress.json` 固定保存在当前工作目录
