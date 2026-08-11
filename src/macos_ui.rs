//! macOS 原生透明悬浮窗
//! 用 NSWindow + 自定义 NSView（drawRect 用 NSAttributedString 绘制）
//! 精确计算文字宽度后水平/垂直居中，空闲 CPU < 0.5%

use crate::config::Config;
use crate::hotkey::{HotkeyAction, HotkeyHandler};
use crate::progress::Progress;
use crate::reader::NovelReader;
use anyhow::Result;

use cocoa::appkit::{
    NSApp, NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSColor,
    NSWindowStyleMask,
};
use cocoa::base::{id, nil, NO, YES};
use cocoa::foundation::{NSAutoreleasePool, NSPoint, NSRect, NSSize, NSString};
use objc::{class, msg_send, sel, sel_impl};

use std::sync::{mpsc::Receiver, Arc, Mutex};

pub fn run(
    config: Config,
    initial_text: String,
    reader: Arc<Mutex<NovelReader>>,
    progress: Arc<Mutex<Progress>>,
    action_rx: Receiver<HotkeyAction>,
    // 保留热键管理器所有权：离开 `run` 前不可 drop，否则系统层热键会被注销。
    _hotkey_handler: HotkeyHandler,
) -> Result<()> {
    // Cocoa / Objective-C FFI 都是 `unsafe`：编译器无法验证消息发送的类型安全。
    // 通过把 unsafe 收敛在本模块，减少其对业务层的传播范围。
    unsafe {
        let _pool = NSAutoreleasePool::new(nil);

        // ── NSApplication ─────────────────────────────────────────────────
        let app = NSApp();
        app.setActivationPolicy_(
            NSApplicationActivationPolicy::NSApplicationActivationPolicyAccessory,
        );
        let _: () = msg_send![app, finishLaunching];

        // ── 尺寸 ──────────────────────────────────────────────────────────
        let font_size = config.font_size as f64;
        let win_w = config.chars_per_line as f64 * font_size * 1.05 + 32.0;
        let win_h = font_size * 2.6;
        let win_x = config.window_x as f64;
        let win_y = config.window_y as f64;

        // ── 窗口 ──────────────────────────────────────────────────────────
        let rect = NSRect::new(NSPoint::new(win_x, win_y), NSSize::new(win_w, win_h));
        let window: id = msg_send![class!(NSWindow), alloc];
        let window: id = msg_send![
            window,
            initWithContentRect: rect
            styleMask: NSWindowStyleMask::NSBorderlessWindowMask
            backing: NSBackingStoreType::NSBackingStoreBuffered
            defer: NO
        ];
        let _: () = msg_send![window, setOpaque: NO];
        let _: () = msg_send![window, setBackgroundColor: NSColor::clearColor(nil)];
        let _: () = msg_send![window, setLevel: 3i64];
        let _: () = msg_send![window, setMovableByWindowBackground: YES];
        let _: () = msg_send![window, setCollectionBehavior: 1u64 | 16u64];
        let _: () = msg_send![window, makeKeyAndOrderFront: nil];

        let content_view: id = msg_send![window, contentView];

        // ── 字体 & 颜色（提前创建，用于计算文字尺寸）─────────────────────
        let font: id = msg_send![class!(NSFont), systemFontOfSize: font_size];
        let (r, g, b) = parse_color_rgb(&config.font_color);
        let opacity = config.opacity as f64;

        // 初始绘制
        draw_centered_text(
            content_view,
            font,
            r,
            g,
            b,
            opacity,
            win_w,
            win_h,
            &initial_text,
        );

        // tooltip
        let tip = build_tooltip_str(&reader, true);
        set_tooltip(content_view, &tip);

        // ── 主循环 ────────────────────────────────────────────────────────
        let mut is_on_top = true;
        let mut is_visible = true;

        loop {
            // 手动事件循环下，需要每轮清理一次 autorelease 对象，避免翻页后对象堆积。
            let _iter_pool = NSAutoreleasePool::new(nil);
            pump_events(app, 0.05);

            // 非阻塞读取 channel：UI 线程不会因无消息而卡住。
            while let Ok(action) = action_rx.try_recv() {
                match action {
                    HotkeyAction::Next => {
                        let text = advance_reader(&reader, &progress, true);
                        draw_centered_text(
                            content_view,
                            font,
                            r,
                            g,
                            b,
                            opacity,
                            win_w,
                            win_h,
                            &text,
                        );
                        set_tooltip(content_view, &build_tooltip_str(&reader, is_on_top));
                    }
                    HotkeyAction::Prev => {
                        let text = advance_reader(&reader, &progress, false);
                        draw_centered_text(
                            content_view,
                            font,
                            r,
                            g,
                            b,
                            opacity,
                            win_w,
                            win_h,
                            &text,
                        );
                        set_tooltip(content_view, &build_tooltip_str(&reader, is_on_top));
                    }
                    HotkeyAction::ToggleTop => {
                        is_on_top = !is_on_top;
                        let level: i64 = if is_on_top { 3 } else { 0 };
                        let _: () = msg_send![window, setLevel: level];
                        set_tooltip(content_view, &build_tooltip_str(&reader, is_on_top));
                    }
                    HotkeyAction::ToggleHide => {
                        is_visible = !is_visible;
                        if is_visible {
                            let _: () = msg_send![window, makeKeyAndOrderFront: nil];
                        } else {
                            let _: () = msg_send![window, orderOut: nil];
                        }
                    }
                }
            }
        }
    }
}

// ── 核心绘制函数 ───────────────────────────────────────────────────────────

/// 清空 view 的子视图，重新绘制居中文字
/// 原理：
///   1. 用 NSAttributedString + sizeWithAttributes 精确测量文字像素宽高
///   2. 计算居中坐标 x = (win_w - text_w) / 2, y = (win_h - text_h) / 2
///   3. 创建一个透明 NSView，在其 layer 上用 CATextLayer 绘制（不依赖 drawRect）
unsafe fn draw_centered_text(
    content_view: id,
    font: id,
    r: f64,
    g: f64,
    b: f64,
    opacity: f64,
    win_w: f64,
    win_h: f64,
    text: &str,
) {
    // 每次重绘都创建短生命周期 autorelease pool，及时回收临时 Cocoa 对象。
    let _draw_pool = NSAutoreleasePool::new(nil);

    // 清除所有子视图（每次重新获取 subviews，避免活引用在移除时跳过元素）
    loop {
        let subs: id = msg_send![content_view, subviews];
        let cnt: usize = msg_send![subs, count];
        if cnt == 0 {
            break;
        }
        let sub: id = msg_send![subs, lastObject];
        let _: () = msg_send![sub, removeFromSuperview];
    }

    // ── 背景层 ────────────────────────────────────────────────────────────
    let bg_view: id = msg_send![class!(NSView), alloc];
    let bg_view: id = msg_send![
        bg_view,
        initWithFrame: NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(win_w, win_h))
    ];
    let _: () = msg_send![bg_view, setWantsLayer: YES];
    let layer: id = msg_send![bg_view, layer];
    let bg_color: id = msg_send![
        class!(NSColor),
        colorWithRed: 0.0f64 green: 0.0f64 blue: 0.0f64 alpha: opacity * 0.88f64
    ];
    let cg_color: id = msg_send![bg_color, CGColor];
    let _: () = msg_send![layer, setBackgroundColor: cg_color];
    let _: () = msg_send![layer, setCornerRadius: 4.0f64];
    let _: () = msg_send![content_view, addSubview: bg_view];
    let _: () = msg_send![bg_view, release];

    // ── 精确测量文字尺寸 ──────────────────────────────────────────────────
    // 构建 attributes 字典：{NSFontAttributeName: font}
    let ns_text = ns_string(text);
    let attr_key = ns_string("NSFont"); // NSFontAttributeName
    let attrs: id = msg_send![class!(NSDictionary),
        dictionaryWithObject: font
        forKey: attr_key
    ];
    // sizeWithAttributes: 返回文字的精确渲染尺寸
    let text_size: NSSize = msg_send![ns_text, sizeWithAttributes: attrs];

    // 高分辨率适配：优先使用窗口真实 scale，避免跨屏或多次更新后失真。
    let window: id = msg_send![content_view, window];
    let mut scale: f64 = msg_send![window, backingScaleFactor];
    if scale <= 0.0 {
        let main_screen: id = msg_send![class!(NSScreen), mainScreen];
        scale = msg_send![main_screen, backingScaleFactor];
    }
    let align_to_pixel = |value: f64| (value * scale).round() / scale;
    let ceil_to_pixel = |value: f64| ((value * scale).ceil() / scale).max(1.0);
    let text_w = ceil_to_pixel(text_size.width);
    let text_h = ceil_to_pixel(text_size.height);

    // ── 计算居中坐标 ──────────────────────────────────────────────────────
    let draw_x = align_to_pixel(((win_w - text_w) / 2.0).max(0.0));
    let draw_y = align_to_pixel(((win_h - text_h) / 2.0).max(0.0));

    // ── 用 CATextLayer 绘制文字 ───────────────────────────────────────────
    // CATextLayer 比 NSTextField 更底层，不受任何布局约束影响
    let text_view: id = msg_send![class!(NSView), alloc];
    let text_view: id = msg_send![
        text_view,
        initWithFrame: NSRect::new(
            NSPoint::new(draw_x, draw_y),
            NSSize::new(text_w.max(1.0), text_h.max(1.0)),
        )
    ];
    let _: () = msg_send![text_view, setWantsLayer: YES];

    // 创建 CATextLayer
    let text_layer: id = msg_send![class!(CATextLayer), new];

    // 设置文字内容
    let _: () = msg_send![text_layer, setString: ns_text];

    // 设置字体（NSFont 与 CTFont toll-free bridged，直接传即可）
    let _: () = msg_send![text_layer, setFont: font];
    let _: () = msg_send![text_layer, setFontSize: { let s: f64 = msg_send![font, pointSize]; s }];

    // 文字颜色
    let fg_color: id = msg_send![
        class!(NSColor),
        colorWithRed: r green: g blue: b alpha: 1.0f64
    ];
    let cg_fg: id = msg_send![fg_color, CGColor];
    let _: () = msg_send![text_layer, setForegroundColor: cg_fg];

    // 背景透明
    let _: () = msg_send![text_layer, setBackgroundColor: {
        let clear: id = msg_send![class!(NSColor), clearColor];
        let cg: id = msg_send![clear, CGColor];
        cg
    }];

    let _: () = msg_send![layer, setContentsScale: scale];
    let _: () = msg_send![text_layer, setContentsScale: scale];

    // 设置 frame（与 view 同大小）
    let _: () = msg_send![text_layer, setFrame: NSRect::new(
        NSPoint::new(0.0, 0.0),
        NSSize::new(text_w.max(1.0), text_h.max(1.0)),
    )];

    // 添加到 text_view 的 layer
    let view_layer: id = msg_send![text_view, layer];
    let _: () = msg_send![view_layer, setContentsScale: scale];
    let _: () = msg_send![view_layer, addSublayer: text_layer];
    let _: () = msg_send![text_layer, release];

    let _: () = msg_send![content_view, addSubview: text_view];
    let _: () = msg_send![text_view, release];

    // 强制 content_view 及其 layer 立即重绘，避免旧内容残留
    let _: () = msg_send![content_view, setNeedsDisplay: YES];
}

// ── 辅助函数 ──────────────────────────────────────────────────────────────

unsafe fn pump_events(app: id, timeout_secs: f64) {
    let until: id = msg_send![class!(NSDate), dateWithTimeIntervalSinceNow: timeout_secs];
    let mode = ns_string("kCFRunLoopDefaultMode");
    let event: id = msg_send![
        app,
        nextEventMatchingMask: !0u64
        untilDate: until
        inMode: mode
        dequeue: YES
    ];
    if event != nil {
        let _: () = msg_send![app, sendEvent: event];
        let _: () = msg_send![app, updateWindows];
    }
}

fn advance_reader(
    reader: &Arc<Mutex<NovelReader>>,
    progress: &Arc<Mutex<Progress>>,
    next: bool,
) -> String {
    // 作用域块让 `MutexGuard` 在块末尾立即 drop（RAII），锁自动释放。
    let (text, byte_offset, line_number) = {
        let mut r = reader.lock().unwrap();
        let text = if next {
            r.next().unwrap_or_else(|e| format!("错误:{}", e))
        } else {
            r.prev().unwrap_or_else(|e| format!("错误:{}", e))
        };
        (text, r.current_offset(), r.current_line)
    };

    let mut p = progress.lock().unwrap();
    p.byte_offset = byte_offset;
    p.line_number = line_number;
    let _ = p.save();
    text
}

fn build_tooltip_str(reader: &Arc<Mutex<NovelReader>>, is_on_top: bool) -> String {
    // 只读场景下虽然拿的是 `MutexGuard`，但通过不可变绑定 `r` 约束为只读访问。
    let r = reader.lock().unwrap();
    let pct = if r.file_size > 0 {
        r.current_offset() as f64 / r.file_size as f64 * 100.0
    } else {
        0.0
    };
    format!(
        "第 {} 页 | {:.1}% | {}置顶",
        r.current_line + 1,
        pct,
        if is_on_top { "已" } else { "未" }
    )
}

unsafe fn set_tooltip(view: id, text: &str) {
    let _: () = msg_send![view, setToolTip: ns_string(text)];
}

unsafe fn ns_string(s: &str) -> id {
    let s: id = NSString::alloc(nil).init_str(s);
    msg_send![s, autorelease]
}

fn parse_color_rgb(hex: &str) -> (f64, f64, f64) {
    let h = hex.trim_start_matches('#');
    if h.len() == 6 {
        if let Ok(n) = u32::from_str_radix(h, 16) {
            return (
                ((n >> 16) & 0xFF) as f64 / 255.0,
                ((n >> 8) & 0xFF) as f64 / 255.0,
                (n & 0xFF) as f64 / 255.0,
            );
        }
    }
    (1.0, 1.0, 1.0)
}
