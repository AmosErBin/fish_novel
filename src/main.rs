mod config;
mod hotkey;
mod progress;
mod reader;

// 条件编译：仅在 macOS 目标下编译该模块（语法特性 #[cfg(...)]）。
#[cfg(target_os = "macos")]
mod macos_ui;

use anyhow::Result;
use config::Config;
use global_hotkey::{GlobalHotKeyEvent, HotKeyState};
use hotkey::{HotkeyAction, HotkeyHandler};
use progress::Progress;
use reader::NovelReader;
use std::sync::{mpsc, Arc, Mutex};

const CONFIG_FILE: &str = "config.json";

/// main 返回 `Result<()>`，可直接用 `?` 做错误传播，减少样板 `match`。
fn main() -> Result<()> {
    let config = Config::load(CONFIG_FILE)?;

    // 加载进度和读取器
    let progress = Progress::load(&config.novel_path);
    let mut reader = NovelReader::new(&config.novel_path, config.chars_per_line)?;
    reader.seek_to(progress.byte_offset, progress.line_number)?;
    let initial_text = reader
        .current_content()
        .unwrap_or_else(|_| "读取失败".to_string());

    // `Arc<T>`：原子引用计数智能指针，用于跨线程共享所有权。
    // `Mutex<T>`：内部可变性 + 互斥访问，保证同一时刻只有一个可变借用。
    let reader = Arc::new(Mutex::new(reader));
    let progress = Arc::new(Mutex::new(progress));

    // 注册全局热键
    let hotkey_handler = HotkeyHandler::new(
        &config.hotkey_next,
        &config.hotkey_prev,
        &config.hotkey_toggle_top,
        &config.hotkey_hide,
    )?;

    // `mpsc::channel`：多生产者单消费者；发送端和接收端都通过所有权移动到对应线程。
    let (action_tx, action_rx) = mpsc::channel::<HotkeyAction>();

    let next_id = hotkey_handler.next_id;
    let prev_id = hotkey_handler.prev_id;
    let toggle_top_id = hotkey_handler.toggle_top_id;
    let toggle_hide_id = hotkey_handler.toggle_hide_id;

    // 热键监听线程：闭包前的 `move` 会把捕获变量所有权转移到新线程，生命周期与线程一致。
    std::thread::Builder::new()
        .name("hotkey-listener".into())
        .spawn(move || {
            let gh_rx = GlobalHotKeyEvent::receiver();
            while let Ok(event) = gh_rx.recv() {
                if event.state != HotKeyState::Pressed {
                    continue;
                }
                let action = if event.id == next_id {
                    HotkeyAction::Next
                } else if event.id == prev_id {
                    HotkeyAction::Prev
                } else if event.id == toggle_top_id {
                    HotkeyAction::ToggleTop
                } else if event.id == toggle_hide_id {
                    HotkeyAction::ToggleHide
                } else {
                    continue;
                };
                if action_tx.send(action).is_err() {
                    break;
                }
            }
        })
        .expect("failed to spawn hotkey-listener");

    // macOS UI 事件循环必须运行在主线程；这里按值移动 `config/reader/progress/action_rx`。
    #[cfg(target_os = "macos")]
    macos_ui::run(
        config,
        initial_text,
        reader,
        progress,
        action_rx,
        hotkey_handler,
    )?;

    // 非 macOS 平台只编译这条分支。
    #[cfg(not(target_os = "macos"))]
    eprintln!("目前仅支持 macOS，Windows/Linux 支持待后续添加");

    Ok(())
}
