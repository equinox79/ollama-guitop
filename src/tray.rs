//! トレイ（メニューバー）アイコン。左クリックで開閉、右クリックでメニュー。
//! Linux は左クリックが通知されないことが多いので、メニューからも開けるようにしている

use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

pub enum Cmd {
    Toggle,
    /// 開いていなければ開き、開いていれば前に出す
    Show,
    /// 保存した位置を忘れて、トレイの近くに出し直す
    ResetPosition,
    Quit,
}

pub struct Tray {
    /// Linux ではアイコンが GTK のスレッドにあるので、ここには持たない
    icon: Option<TrayIcon>,
}

impl Tray {
    pub fn set_tooltip(&self, text: &str) {
        if let Some(i) = &self.icon {
            let _ = i.set_tooltip(Some(text));
        }
    }
}

pub fn start() -> (Tray, UnboundedSender<Cmd>, UnboundedReceiver<Cmd>) {
    let (tx, rx) = unbounded();
    let commands = tx.clone();
    let menu_tx = tx.clone();
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
        let cmd = match e.id.0.as_str() {
            // チェックの表示はメニュー側が切り替えるので、登録を合わせるだけ
            "autostart" => return crate::autostart::set(!crate::autostart::enabled()),
            "reset" => Cmd::ResetPosition,
            "quit" => Cmd::Quit,
            _ => Cmd::Toggle,
        };
        let _ = menu_tx.unbounded_send(cmd);
    })));
    TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
            let _ = tx.unbounded_send(Cmd::Toggle);
        }
    }));

    #[cfg(not(target_os = "linux"))]
    let icon = build();
    #[cfg(target_os = "linux")]
    let icon = {
        std::thread::spawn(|| {
            if gtk::init().is_ok() {
                let _icon = build();
                gtk::main();
            }
        });
        None
    };
    (Tray { icon }, commands, rx)
}

fn build() -> Option<TrayIcon> {
    let menu = Menu::new();
    let show = MenuItem::with_id("toggle", "表示 / 非表示", true, None);
    let quit = MenuItem::with_id("quit", "終了", true, None);
    let auto = CheckMenuItem::with_id("autostart", "ログイン時に起動", true, crate::autostart::enabled(), None);
    let reset = MenuItem::with_id("reset", "位置をリセット", true, None);
    menu.append_items(&[&show, &reset, &auto, &quit]).ok()?;
    let mut b = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .with_tooltip("Ollama Monitor");
    if let Ok(icon) = Icon::from_rgba(icon_pixels(32), 32, 32) {
        b = b.with_icon(icon);
    }
    b.build().inspect_err(|e| eprintln!("tray: {e}")).ok()
}

/// 青から紫の角丸の地に、白い輪
fn icon_pixels(n: u32) -> Vec<u8> {
    let half = n as f32 / 2.;
    let radius = n as f32 / 4.;
    let mut out = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let (dx, dy) = (x as f32 + 0.5 - half, y as f32 + 0.5 - half);
            let corner = (dx.abs() - (half - radius)).max(0.).hypot((dy.abs() - (half - radius)).max(0.));
            let alpha = (radius - corner + 0.5).clamp(0., 1.);
            let ring = (n as f32 * 0.09 - (dx.hypot(dy) - n as f32 * 0.24).abs() + 0.5).clamp(0., 1.);
            let t = x as f32 / n as f32;
            for (from, to) in [(0x4b, 0x7c), (0x8d, 0x5c), (0xff, 0xff)] {
                let base = from as f32 + (to - from) as f32 * t;
                out.push((base + (255. - base) * ring) as u8);
            }
            out.push((alpha * 255.) as u8);
        }
    }
    out
}
