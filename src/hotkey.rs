use anyhow::Result;
use global_hotkey::{
    hotkey::{Code, HotKey, Modifiers},
    GlobalHotKeyManager,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeyAction {
    Next,
    Prev,
    ToggleTop,
    ToggleHide,
}

pub struct HotkeyHandler {
    // 该字段本身不直接读取，但必须持有以保证热键注册在进程生命周期内有效。
    _manager: GlobalHotKeyManager,
    pub next_id: u32,
    pub prev_id: u32,
    pub toggle_top_id: u32,
    pub toggle_hide_id: u32,
}

impl HotkeyHandler {
    pub fn new(
        hotkey_next: &str,
        hotkey_prev: &str,
        hotkey_toggle_top: &str,
        hotkey_hide: &str,
    ) -> Result<Self> {
        let manager = GlobalHotKeyManager::new()?;

        // 解析配置字符串 -> 强类型 HotKey，非法配置会通过 `?` 直接上抛。
        let next_hk = parse_hotkey(hotkey_next)?;
        let prev_hk = parse_hotkey(hotkey_prev)?;
        let top_hk = parse_hotkey(hotkey_toggle_top)?;
        let hide_hk = parse_hotkey(hotkey_hide)?;

        let next_id = next_hk.id();
        let prev_id = prev_hk.id();
        let toggle_top_id = top_hk.id();
        let toggle_hide_id = hide_hk.id();

        manager.register(next_hk)?;
        manager.register(prev_hk)?;
        manager.register(top_hk)?;
        manager.register(hide_hk)?;

        Ok(HotkeyHandler {
            _manager: manager,
            next_id,
            prev_id,
            toggle_top_id,
            toggle_hide_id,
        })
    }
}

/// 解析快捷键字符串，如 "Alt+Right", "Alt+T", "Alt+H"
fn parse_hotkey(s: &str) -> Result<HotKey> {
    let parts: Vec<&str> = s.split('+').collect();
    // `Modifiers` 是位标志(bitflags)，可用 `|=` 叠加多个修饰键。
    let mut modifiers = Modifiers::empty();
    let mut code = Code::KeyA;

    for part in &parts {
        match part.to_lowercase().as_str() {
            "alt" => modifiers |= Modifiers::ALT,
            "ctrl" | "control" => modifiers |= Modifiers::CONTROL,
            "shift" => modifiers |= Modifiers::SHIFT,
            "meta" | "super" => modifiers |= Modifiers::META,
            key => {
                code = parse_key_code(key)?;
            }
        }
    }

    Ok(HotKey::new(Some(modifiers), code))
}

fn parse_key_code(key: &str) -> Result<Code> {
    let code = match key {
        "a" => Code::KeyA,
        "b" => Code::KeyB,
        "c" => Code::KeyC,
        "d" => Code::KeyD,
        "e" => Code::KeyE,
        "f" => Code::KeyF,
        "g" => Code::KeyG,
        "h" => Code::KeyH,
        "i" => Code::KeyI,
        "j" => Code::KeyJ,
        "k" => Code::KeyK,
        "l" => Code::KeyL,
        "m" => Code::KeyM,
        "n" => Code::KeyN,
        "o" => Code::KeyO,
        "p" => Code::KeyP,
        "q" => Code::KeyQ,
        "r" => Code::KeyR,
        "s" => Code::KeyS,
        "t" => Code::KeyT,
        "u" => Code::KeyU,
        "v" => Code::KeyV,
        "w" => Code::KeyW,
        "x" => Code::KeyX,
        "y" => Code::KeyY,
        "z" => Code::KeyZ,
        "left" | "arrowleft" => Code::ArrowLeft,
        "right" | "arrowright" => Code::ArrowRight,
        "up" | "arrowup" => Code::ArrowUp,
        "down" | "arrowdown" => Code::ArrowDown,
        "space" => Code::Space,
        "enter" | "return" => Code::Enter,
        "escape" | "esc" => Code::Escape,
        "tab" => Code::Tab,
        "f1" => Code::F1,
        "f2" => Code::F2,
        "f3" => Code::F3,
        "f4" => Code::F4,
        "f5" => Code::F5,
        "f6" => Code::F6,
        "f7" => Code::F7,
        "f8" => Code::F8,
        "f9" => Code::F9,
        "f10" => Code::F10,
        "f11" => Code::F11,
        "f12" => Code::F12,
        other => anyhow::bail!("不支持的按键: {}", other),
    };
    Ok(code)
}
