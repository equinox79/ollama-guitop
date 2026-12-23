//! Ollama と CPU / GPU / メモリを見る常駐モニター
//!
//! 起動すると画面の隅にポップオーバーを出し、トレイに残る。`--hidden` で出さずに常駐、
//! `--pinned` で固定（他の窓に移っても閉じない）状態で始める。`--lang=en` で表示の言語を指定する。

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[macro_use]
mod i18n;
mod autostart;
mod gpu;
mod gpu_procs;
mod larry;
mod ollama;
mod sampler;
mod settings;
mod theme;
mod tray;
mod ui;
mod update;
mod window;

use std::time::{Duration, Instant};

use futures::StreamExt;
use gpui::{
    App, Bounds, Entity, Global, QuitMode, WindowBounds, WindowHandle, WindowKind, WindowOptions, prelude::*,
    px,
};
use gpui_platform::application;

/// 二重起動を防ぐために、このポートを握っておく
const INSTANCE_PORT: u16 = 47_611;

struct Shell {
    monitor: Entity<ui::Monitor>,
    window: Option<WindowHandle<ui::Popover>>,
    /// 窓を開いている最中（開く処理は非同期）
    opening: bool,
    /// フォーカスが外れて閉じた時刻
    lost_focus: Option<Instant>,
}

impl Global for Shell {}

/// 開いたままトレイを押すと、先にフォーカスが外れて閉じる。直後の「開閉」で開き直さないために覚えておく
pub fn closed_by_focus_loss(cx: &mut App) {
    cx.global_mut::<Shell>().lost_focus = Some(Instant::now());
}

fn toggle(cx: &mut App) {
    let shell = cx.global_mut::<Shell>();
    let just_closed = shell.lost_focus.take().is_some_and(|t| t.elapsed() < Duration::from_millis(400));
    if let Some(window) = shell.window.take()
        && window.update(cx, |_, window, _| window.remove_window()).is_ok()
    {
        return;
    }
    if !just_closed {
        open(cx);
    }
}

fn reset_position(cx: &mut App) {
    settings::Settings::update(|s| s.position = None);
    if let Some(window) = cx.global_mut::<Shell>().window.take() {
        let _ = window.update(cx, |_, window, _| window.remove_window());
    }
    open(cx);
}

fn show(cx: &mut App) {
    let shown = cx.global::<Shell>().window.is_some_and(|w| w.update(cx, |_, window, _| window.activate_window()).is_ok());
    if shown {
        cx.activate(true);
    } else {
        open(cx);
    }
}

fn open(cx: &mut App) {
    if std::mem::replace(&mut cx.global_mut::<Shell>().opening, true) {
        return;
    }
    let monitor = cx.global::<Shell>().monitor.clone();
    let (bounds, display_id) = initial_bounds(cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        display_id,
        titlebar: None,
        kind: WindowKind::PopUp,
        is_resizable: false,
        is_minimizable: false,
        is_movable: true,
        // Windows は、位置と大きさを決めてから出す
        show: !cfg!(windows),
        app_id: Some("ollama-watchtower".into()),
        ..Default::default()
    };
    let opened = cx.open_window(options, |window, cx| {
        window::round_corners(window);
        if !cfg!(windows) {
            window.activate_window();
        }
        cx.new(|cx| ui::Popover::new(monitor, window, cx))
    });
    cx.spawn(async move |cx| {
        let result = opened.await;
        cx.update(|cx| {
            cx.global_mut::<Shell>().opening = false;
            match result {
                Ok(window) => cx.global_mut::<Shell>().window = Some(window),
                Err(e) => eprintln!("window: {e}"),
            }
            cx.activate(true);
        });
    })
    .detach();
}

/// 保存した位置があればそこ、無い（画面の外になった）ならトレイの近く。
/// macOS はメニューバーが上なので右上、ほかは右下。Windows は開いた後に window::place で置き直す
fn initial_bounds(cx: &App) -> (Bounds<gpui::Pixels>, Option<gpui::DisplayId>) {
    let m = cx.global::<Shell>().monitor.read(cx);
    let want = window::wanted_size(m.mode, m.model_count());
    #[cfg(not(windows))]
    if let Some(anchor) = settings::Settings::load().position {
        let displays = cx.displays();
        let round = |p: gpui::Pixels| f32::from(p).round() as i32;
        let areas: Vec<_> = displays
            .iter()
            .map(|d| {
                let b = d.visible_bounds();
                window::Area { x: round(b.origin.x), y: round(b.origin.y), w: round(b.size.width), h: round(b.size.height) }
            })
            .collect();
        if let Some((i, (x, y))) = window::restore(anchor, (round(want.width), round(want.height)), &areas) {
            let origin = gpui::point(px(x as f32), px(y as f32));
            return (Bounds::new(origin, want), Some(displays[i].id()));
        }
    }
    let Some(display) = cx.primary_display() else { return (Bounds::centered(None, want, cx), None) };
    let area = display.visible_bounds();
    let margin = px(12.);
    let x = area.origin.x + area.size.width - want.width - margin;
    let y = if cfg!(target_os = "macos") {
        area.origin.y + margin
    } else {
        area.origin.y + area.size.height - want.height - margin
    };
    (Bounds::new(gpui::point(x, y), want), Some(display.id()))
}
fn bind_instance(retries: u32) -> std::io::Result<std::net::TcpListener> {
    let mut result = std::net::TcpListener::bind(("127.0.0.1", INSTANCE_PORT));
    for _ in 0..retries {
        if result.is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(200));
        result = std::net::TcpListener::bind(("127.0.0.1", INSTANCE_PORT));
    }
    result
}

/// 起動時と 1 日 1 回、新しい版を確かめる。トレイで切ってある間は接続しない
fn check_for_updates() -> futures::channel::mpsc::UnboundedReceiver<update::Release> {
    let (tx, rx) = futures::channel::mpsc::unbounded();
    std::thread::spawn(move || {
        let mut last: Option<Instant> = None;
        loop {
            let due = last.is_none_or(|t| t.elapsed() >= Duration::from_secs(24 * 3600));
            if due && !settings::Settings::load().no_update_check {
                last = Some(Instant::now());
                match update::check() {
                    Ok(Some(release)) => {
                        if tx.unbounded_send(release).is_err() {
                            return;
                        }
                    }
                    Ok(None) => {}
                    Err(e) => eprintln!("update check: {e}"),
                }
            }
            std::thread::sleep(Duration::from_secs(60));
        }
    });
    rx
}

fn main() {    let hidden = std::env::args().any(|a| a == "--hidden");
    // 更新で起動し直した直後は、前のプロセスが終わるのを待つ
    let after_update = std::env::args().any(|a| a == "--after-update");
    let Ok(instance) = bind_instance(if after_update { 50 } else { 0 }) else {
        // すでに常駐している。接続するだけで、そちらが画面を出す
        if !hidden {
            window::allow_foreground();
            let _ = std::net::TcpStream::connect(("127.0.0.1", INSTANCE_PORT));
        }
        return;
    };
    let pinned = std::env::args().any(|a| a == "--pinned");
    update::remove_old();

    let app = application().with_quit_mode(QuitMode::Explicit);
    // macOS: 常駐中に Finder や Spotlight からアプリをもう一度開くと、新しいプロセスは起動せずにここが呼ばれる
    app.on_reopen(|cx| {
        if cx.has_global::<Shell>() {
            show(cx);
        }
    });
    app.run(move |cx: &mut App| {
        // macOS: Dock に出さず、メニューバーにだけ常駐する
        #[cfg(target_os = "macos")]
        cx.set_activation_policy(gpui::ActivationPolicy::Accessory);

        let monitor = cx.new(|_| {
            let mut m = ui::Monitor::default();
            let saved = settings::Settings::load();
            // `--pinned` を付けたときは、保存した状態にかかわらず固定する
            m.pinned = pinned || saved.pinned;
            m.mode = match (saved.larry, saved.compact) {
                (true, _) => window::Mode::Larry,
                (false, true) => window::Mode::Compact,
                _ => window::Mode::Detail,
            };
            m.theme = saved.theme;
            m
        });
        cx.set_global(Shell { monitor: monitor.clone(), window: None, opening: false, lost_focus: None });

        let (tray, sender, mut commands) = tray::start();
        std::thread::spawn(move || {
            for _ in instance.incoming().flatten() {
                let _ = sender.unbounded_send(tray::Cmd::Show);
            }
        });
        cx.spawn(async move |cx| {
            while let Some(cmd) = commands.next().await {
                cx.update(|cx| match cmd {
                    tray::Cmd::Toggle => toggle(cx),
                    tray::Cmd::Show => show(cx),
                    tray::Cmd::ResetPosition => reset_position(cx),
                    tray::Cmd::Quit => cx.quit(),
                });
            }
        })
        .detach();

        let mut samples = sampler::start();
        cx.spawn(async move |cx| {
            while let Some(snap) = samples.next().await {
                let mut tip = format!("Ollama Watchtower\nCPU {:.0}%", snap.cpu);
                if let Some(g) = &snap.gpu {
                    tip += &format!("  GPU {:.0}%", g.util);
                }
                tray.set_tooltip(&tip);
                monitor.update(cx, |m, cx| {
                    m.push(snap);
                    cx.notify();
                });
            }
        })
        .detach();

        let mut releases = check_for_updates();
        let found = cx.global::<Shell>().monitor.clone();
        cx.spawn(async move |cx| {
            while let Some(release) = releases.next().await {
                found.update(cx, |m, cx| {
                    m.offer(release);
                    cx.notify();
                });
            }
        })
        .detach();

        if !hidden {
            open(cx);
        }
    });
}
