//! Ollama と CPU / GPU / メモリを見る常駐モニター
//!
//! 起動すると画面の隅にポップオーバーを出し、トレイに残る。`--hidden` で出さずに常駐、
//! `--pinned` で固定（他の窓に移っても閉じない）状態で始める。

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod gpu;
mod gpu_procs;
mod ollama;
mod sampler;
mod settings;
mod tray;
mod ui;
mod window;

use std::time::{Duration, Instant};

use futures::StreamExt;
use gpui::{
    App, Bounds, Entity, Global, QuitMode, WindowBounds, WindowHandle, WindowKind, WindowOptions, point, prelude::*,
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

fn open(cx: &mut App) {
    if std::mem::replace(&mut cx.global_mut::<Shell>().opening, true) {
        return;
    }
    let monitor = cx.global::<Shell>().monitor.clone();
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(corner(cx))),
        titlebar: None,
        kind: WindowKind::PopUp,
        is_resizable: false,
        is_minimizable: false,
        is_movable: true,
        app_id: Some("ollama-guitop".into()),
        ..Default::default()
    };
    let opened = cx.open_window(options, |window, cx| {
        window::round_corners(window);
        window.activate_window();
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

/// トレイの近く。macOS はメニューバーが上なので右上、ほかは右下
fn corner(cx: &App) -> Bounds<gpui::Pixels> {
    let m = cx.global::<Shell>().monitor.read(cx);
    let want = window::wanted_size(m.compact, m.model_count());
    let Some(display) = cx.primary_display() else { return Bounds::centered(None, want, cx) };
    let area = display.visible_bounds();
    let margin = px(12.);
    let x = area.origin.x + area.size.width - want.width - margin;
    let y = if cfg!(target_os = "macos") {
        area.origin.y + margin
    } else {
        area.origin.y + area.size.height - want.height - margin
    };
    Bounds::new(point(x, y), want)
}

fn main() {
    let Ok(_instance) = std::net::TcpListener::bind(("127.0.0.1", INSTANCE_PORT)) else {
        eprintln!("すでに起動しています");
        return;
    };
    let hidden = std::env::args().any(|a| a == "--hidden");
    let pinned = std::env::args().any(|a| a == "--pinned");

    application().with_quit_mode(QuitMode::Explicit).run(move |cx: &mut App| {
        // macOS: Dock に出さず、メニューバーにだけ常駐する
        #[cfg(target_os = "macos")]
        cx.set_activation_policy(gpui::ActivationPolicy::Accessory);

        let monitor = cx.new(|_| {
            let mut m = ui::Monitor::default();
            m.pinned = pinned;
            m.compact = settings::Settings::load().compact;
            m
        });
        cx.set_global(Shell { monitor: monitor.clone(), window: None, opening: false, lost_focus: None });

        let (tray, mut commands) = tray::start();
        cx.spawn(async move |cx| {
            while let Some(cmd) = commands.next().await {
                cx.update(|cx| match cmd {
                    tray::Cmd::Toggle => toggle(cx),
                    tray::Cmd::Quit => cx.quit(),
                });
            }
        })
        .detach();

        let mut samples = sampler::start();
        cx.spawn(async move |cx| {
            while let Some(snap) = samples.next().await {
                let mut tip = format!("Ollama Monitor\nCPU {:.0}%", snap.cpu);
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

        if !hidden {
            open(cx);
        }
    });
}
