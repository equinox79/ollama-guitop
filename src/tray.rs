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
            "update-check" => return crate::settings::Settings::update(|s| s.no_update_check = !s.no_update_check),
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
    let show = MenuItem::with_id("toggle", crate::i18n::tr("表示 / 非表示", "Show / Hide"), true, None);
    let quit = MenuItem::with_id("quit", crate::i18n::tr("終了", "Quit"), true, None);
    let auto = CheckMenuItem::with_id("autostart", crate::i18n::tr("ログイン時に起動", "Start at login"), true, crate::autostart::enabled(), None);
    let reset = MenuItem::with_id("reset", crate::i18n::tr("位置をリセット", "Reset position"), true, None);
    let updates = CheckMenuItem::with_id(
        "update-check",
        crate::i18n::tr("更新を自動で確認", "Check for updates"),
        true,
        !crate::settings::Settings::load().no_update_check,
        None,
    );
    menu.append_items(&[&show, &reset, &auto, &updates, &quit]).ok()?;
    let mut b = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .with_tooltip("Ollama Watchtower");
    if let Ok(icon) = Icon::from_rgba(include_bytes!("../assets/tray-32.rgba").to_vec(), 32, 32) {
        b = b.with_icon(icon);
    }
    b.build().inspect_err(|e| eprintln!("tray: {e}")).ok()
}
