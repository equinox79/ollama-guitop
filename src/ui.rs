//! ポップオーバーの画面

use crate::i18n::tr;
use std::collections::{HashSet, VecDeque};
use std::f32::consts::TAU;
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use gpui::{
    App, Background, Context, Entity, FontWeight, Image, ImageFormat, img, LineCap, LineJoin, MouseButton, PathBuilder, PathStyle, Pixels, Point,
    ObjectFit, SharedString, Size, StrokeOptions, Window, WindowAppearance, WindowControlArea, canvas, div, point,
    prelude::*, px, relative, rgb, rgba,
};

use crate::larry;
use crate::ollama::{Activity, Loading, Memory, Model};
use crate::sampler::Snapshot;
use crate::update::Release;
use crate::theme::{Theme, light_now, pal, set_light};
use crate::settings::Settings;
use crate::window::{COMPACT_GAP, COMPACT_MODEL, Mode, Placed, anchor, fit, place, wanted_size};

const HISTORY: usize = 60;
/// 取得中は、書きかけのファイルが消えてもこの回数（1 回 = 1 秒）は保つ。ファイルの切り替わりでちらつくため
const PULL_HOLD: u8 = 4;

/// 見出しのアイコン
static LOGO: LazyLock<Arc<Image>> =
    LazyLock::new(|| Arc::new(Image::from_bytes(ImageFormat::Png, include_bytes!("../assets/icon-48.png").to_vec())));

/// 画面に出す値と、グラフ用の直近の履歴。窓を閉じている間も更新する
#[derive(Default)]
pub struct Monitor {
    pub snap: Snapshot,
    cpu: VecDeque<f32>,
    gpu: VecDeque<f32>,
    vram: VecDeque<f32>,
    /// 固定中は、他の窓を触っても閉じない
    pub pinned: bool,
    pub mode: Mode,
    pub theme: Theme,
    /// モデルが解放されたことを見せる残り回数（1 回 = 1 秒）
    unloaded: u8,
    pull_hold: u8,
    /// unload を頼んで、まだ一覧から消えていないモデル
    unloading: HashSet<String>,
    update: Option<Update>,
}

/// 見つかった新しい版と、入れ替えの進み具合
struct Update {
    release: Release,
    busy: bool,
    failed: bool,
}

impl Monitor {
    /// 一覧に並ぶカードの数。読み込み中のモデルも 1 枚に数える
    pub fn model_count(&self) -> usize {
        self.snap.models.as_ref().map_or(0, Vec::len) + usize::from(self.snap.loading.is_some())
    }

    pub fn offer(&mut self, release: Release) {
        if !self.update.as_ref().is_some_and(|u| u.busy) {
            self.update = Some(Update { release, busy: false, failed: false });
        }
    }

    pub fn push(&mut self, mut snap: Snapshot) {
        self.pull_hold = if snap.pulling { PULL_HOLD + 1 } else { self.pull_hold.saturating_sub(1) };
        snap.pulling = self.pull_hold > 0;
        let mut add = |h: fn(&mut Self) -> &mut VecDeque<f32>, v: f32| {
            let h = h(self);
            h.push_back(v);
            if h.len() > HISTORY {
                h.pop_front();
            }
        };
        add(|m| &mut m.cpu, snap.cpu / 100.);
        if let Some(g) = &snap.gpu {
            add(|m| &mut m.gpu, g.util / 100.);
            add(|m| &mut m.vram, ratio(g.vram_used, g.vram_total));
        }
        let gone = match (&self.snap.models, &snap.models) {
            (Some(before), Some(now)) => before.iter().any(|b| now.iter().all(|n| n.name != b.name)),
            _ => false,
        };
        self.unloaded = if gone { 5 } else { self.unloaded.saturating_sub(1) };
        self.unloading.retain(|name| snap.models.iter().flatten().any(|m| &m.name == name));
        self.snap = snap;
    }
}

pub struct Popover {
    monitor: Entity<Monitor>,
    was_active: bool,
    /// 最後に窓へ指定した大きさ
    size: Size<Pixels>,
    placed: Placed,
    /// 続けて動かしている間は保存を待つための番号
    moves: u64,
}

impl Popover {
    pub fn new(monitor: Entity<Monitor>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe(&monitor, |_, _, cx| cx.notify()).detach();
        cx.observe_window_appearance(window, |_, _, cx| cx.notify()).detach();
        // 常駐ポップオーバーなので、他の窓に移ったら閉じる
        cx.observe_window_activation(window, |this, window, cx| {
            if window.is_window_active() {
                this.was_active = true;
            } else if this.was_active && !this.monitor.read(cx).pinned {
                crate::closed_by_focus_loss(cx);
                window.remove_window();
            }
        })
        .detach();
        let m = monitor.read(cx);
        let size = wanted_size(m.mode, m.model_count());
        let placed = Placed::default();
        place(window, Settings::load().position, size, placed.clone(), cx);
        cx.observe_window_bounds(window, |this, window, cx| this.moved(window, cx)).detach();
        Self { monitor, was_active: false, size, placed, moves: 0 }
    }
}

impl Render for Popover {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let system_is_light = matches!(window.appearance(), WindowAppearance::Light | WindowAppearance::VibrantLight);
        let m = self.monitor.read(cx);
        set_light(m.theme.is_light(system_is_light));
        let (mode, wanted) = (m.mode, wanted_size(m.mode, m.model_count()));
        if wanted != self.size {
            self.size = wanted;
            fit(window, wanted, self.placed.clone(), cx);
        }
        let header = self.header(cx);
        let root = div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(pal().bg))
            .text_color(rgb(pal().text))
            .text_size(px(12.))
            .when(cfg!(windows), |d| d.font_family("Segoe UI"));
        let m = self.monitor.read(cx);
        let s = &m.snap;
        if mode == Mode::Compact {
            return root
                .gap(px(COMPACT_GAP))
                .p(px(12.))
                .child(header)
                .child(compact_meters(s))
                .child(div().flex_none().h(px(1.)).bg(rgb(pal().line)))
                .child(compact_models(m, &self.monitor));
        }
        if mode == Mode::Larry {
            return root.gap(px(10.)).p(px(14.)).child(header).child(larry_view(m, &self.monitor));
        }
        let gpu = s.gpu.as_ref();

        let cpu_sub = match s.cpu_temp {
            Some(t) => format!("{} · {t:.0}°C", s.cpu_name),
            None => s.cpu_name.clone(),
        };
        let gpu_sub = gpu_sub(s);
        let vram_sub = vram_sub(s);


        root.gap(px(10.))
            .p(px(14.))
            .child(header)
            .child(
                div()
                    .flex()
                    .gap(px(10.))
                    .child(gauge("CPU", Some(s.cpu / 100.), pal().blue, cpu_sub, &m.cpu))
                    .child(gauge("GPU", gpu.map(|g| g.util / 100.), pal().green, gpu_sub, &m.gpu))
                    .child(gauge(
                        "VRAM",
                        gpu.filter(|g| g.vram_total > 0).map(|g| ratio(g.vram_used, g.vram_total)),
                        pal().purple,
                        vram_sub,
                        &m.vram,
                    )),
            )
            .child(memory(s))
            .child(models(m, &self.monitor))
            .child(footer(s))

    }
}

impl Popover {
    fn header(&self, cx: &mut Context<Self>) -> gpui::Div {
        let m = self.monitor.read(cx);
        let online = m.snap.models.is_some();
        let (pinned, current) = (m.pinned, m.mode);
        let compact = current == Mode::Compact;
        let status = if m.snap.host.is_empty() {
            tr("接続中…", "connecting…").to_string()
        } else {
            String::from(if online { tr("稼働中", "running") } else { tr("停止中", "stopped") })
        };
        let button = |id: &'static str, label: &'static str, on: bool| {
            // 見出しに収まるように、横の余白は小さめ
            div()
                .id(id)
                .px(px(7.))
                .py(px(2.))
                .rounded(px(6.))
                .text_color(rgb(if on { pal().blue } else { pal().muted }))
                .when(on, |d| d.bg(rgba((pal().blue << 8) | 0x26)))
                .cursor_pointer()
                .hover(|d| d.bg(rgb(pal().track)))
                .occlude()
                .child(label)
        };
        let mode = |id: &'static str, label: &'static str, value: Mode| {
            let on = current == value;
            div()
                .id(id)
                .flex()
                .items_center()
                .gap(px(3.))
                .px(px(if compact { 6. } else { 8. }))
                .py(px(1.))
                .rounded(px(6.))
                .text_color(rgb(if on { 0xffffff } else { pal().muted }))
                .when(on, |d| d.bg(rgb(pal().blue)))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| this.set_mode(value, cx)))
                .when(value == Mode::Larry, |d| d.child(img(LOGO.clone()).size(px(14.)).flex_none()))
                // 小型は幅が狭いので、ラリーは絵だけにする
                .when(!(compact && value == Mode::Larry), |d| d.child(label))
        };
        let modes = div()
            .flex()
            .flex_none()
            .gap(px(2.))
            .p(px(2.))
            .rounded(px(8.))
            .bg(rgb(pal().track))
            .child(mode("detail", tr("詳細", "Detail"), Mode::Detail))
            .child(mode("compact", tr("小型", "Mini"), Mode::Compact))
            .child(mode("larry", tr("ラリー", "Larry"), Mode::Larry));
        let update = update_button(m, &self.monitor);
        let title = if compact {
            // 小型では、稼働状態を見出しの代わりにする。新しい版があるときは、更新のボタンに替える
            div().flex().items_center().gap(px(8.)).child(dot(if online { pal().green } else { pal().red })).child(
                match update {
                    Some(button) => div().child(button),
                    None => div().text_color(rgb(pal().muted)).text_size(px(13.)).child(format!("Ollama {status}")),
                },
            )
        } else {
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(img(LOGO.clone()).size(px(28.)).flex_none())
                .child(div().text_size(px(15.)).font_weight(FontWeight::BOLD).child(
                    // ラリーモードは幅が広いので、略さずに書く
                    if current == Mode::Larry { "ollama-watchtower" } else { "OWT" },
                ))
                .children(update)
        };
        div()
            .flex()
            .flex_none()
            .h(px(28.))
            .items_center()
            .gap(px(6.))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .items_center()
                    .gap(px(8.))
                    .window_control_area(WindowControlArea::Drag)
                    .on_mouse_down(MouseButton::Left, |_, window, _| window.start_window_move())
                    .child(title),
            )
            // 詳細では点だけ。停止中かどうかは左下にも出す
            .when(!compact, |d| d.child(dot(if online { pal().green } else { pal().red })))
            .child(modes)
            .child(button("theme", if light_now() { "☀" } else { "☾" }, false).on_click(cx.listener(|this, _, _, cx| {
                this.monitor.update(cx, |m, cx| {
                    m.theme = Theme::toggled(light_now());
                    let theme = m.theme;
                    Settings::update(|s| s.theme = theme);
                    cx.notify();
                })
            })))
            .child(button("pin", tr("固定", "Pin"), pinned).on_click(cx.listener(|this, _, _, cx| {
                this.monitor.update(cx, |m, cx| {
                    m.pinned = !m.pinned;
                    let pinned = m.pinned;
                    Settings::update(|s| s.pinned = pinned);
                    cx.notify();
                })
            })))
            .child(button("close", "✕", false).on_click(|_, window, _| window.remove_window()))
    }
    /// 利用者が窓を動かしたら、落ち着いたところで位置を保存する
    fn moved(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(now) = anchor(window) else { return };
        match self.placed.get() {
            Some(ours) if ours != now => {}
            _ => return,
        }
        self.moves += 1;
        let this_move = self.moves;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(300)).await;
            // 閉じた後でも、最後の位置は保存する
            if this.update(cx, |this, _| this.moves == this_move).unwrap_or(true) {
                Settings::update(|s| s.position = Some(now));
            }
        })
        .detach();
    }

    fn set_mode(&mut self, mode: Mode, cx: &mut Context<Self>) {
        self.monitor.update(cx, |m, cx| {
            if m.mode != mode {
                m.mode = mode;
                Settings::update(|s| {
                    s.compact = mode == Mode::Compact;
                    s.larry = mode == Mode::Larry;
                });
                cx.notify();
            }
        })
    }
}

/// 新しい版があるときに見出しに出すボタン。押すとダウンロードして入れ替え、起動し直す
fn update_button(m: &Monitor, monitor: &Entity<Monitor>) -> Option<gpui::Stateful<gpui::Div>> {
    let u = m.update.as_ref()?;
    let label = if u.busy {
        tr("更新中…", "Updating…").to_string()
    } else if u.failed {
        tr("更新に失敗・再試行", "Failed, retry").to_string()
    } else {
        trf!("v{} に更新", "Get v{}", u.release.version)
    };
    let color = if u.failed { pal().red } else { pal().blue };
    let monitor = monitor.clone();
    Some(
        div()
            .id("update")
            .flex_none()
            .px(px(6.))
            .rounded(px(6.))
            .border_1()
            .border_color(rgb(color))
            .text_size(px(11.))
            .text_color(rgb(color))
            .occlude()
            .child(label)
            .when(!u.busy, |d| {
                d.cursor_pointer()
                    .hover(|d| d.bg(rgb(pal().track)))
                    .on_click(move |_, _, cx| install_update(&monitor, cx))
            }),
    )
}

fn install_update(monitor: &Entity<Monitor>, cx: &mut App) {
    let release = monitor.update(cx, |m, cx| {
        let u = m.update.as_mut()?;
        (u.busy, u.failed) = (true, false);
        cx.notify();
        Some(u.release.clone())
    });
    let Some(release) = release else { return };
    let monitor = monitor.clone();
    cx.spawn(async move |cx| {
        let result = cx.background_executor().spawn(async move { crate::update::install(&release) }).await;
        cx.update(|cx| {
            // 同じ引数で起動し直す。前のプロセスの終了を待つように伝える
            let restarted = result.and_then(|exe| {
                std::process::Command::new(exe)
                    .args(std::env::args().skip(1).filter(|a| a != "--after-update"))
                    .arg("--after-update")
                    .spawn()
                    .map_err(|e| e.to_string())
            });
            match restarted {
                Ok(_) => cx.quit(),
                Err(e) => {
                    eprintln!("update: {e}");
                    monitor.update(cx, |m, cx| {
                        if let Some(u) = m.update.as_mut() {
                            (u.busy, u.failed) = (false, true);
                        }
                        cx.notify();
                    });
                }
            }
        });
    })
    .detach();
}

fn gpu_sub(s: &Snapshot) -> String {
    let Some(g) = &s.gpu else { return tr("GPU 情報なし", "No GPU info").into() };
    let mut parts = vec![g.name.clone()];
    parts.extend(g.temp.map(|t| format!("{t}°C")));
    parts.extend(g.power_w.map(|w| format!("{w:.0}W")));
    parts.join(" · ")
}

fn vram_sub(s: &Snapshot) -> String {
    match &s.gpu {
        Some(g) if g.vram_total > 0 => format!("{:.1} / {:.1} GB", gib(g.vram_used), gib(g.vram_total)),
        Some(g) => trf!("{:.1} GB 使用", "{:.1} GB used", gib(g.vram_used)),
        None => "—".into(),
    }
}

fn footer(s: &Snapshot) -> gpui::Div {
    div()
        .flex()
        .flex_none()
        .justify_between()
        .text_size(px(11.))
        .text_color(rgb(pal().gray))
        .child(trf!("{} {} · 更新 1秒間隔", "{} {} · every 1s", if s.models.is_some() { tr("稼働中", "Running") } else { tr("停止中", "Stopped") }, s.host))
        .child(tr("トレイ常駐 · クリックで開閉", "In the tray · click to toggle"))
}

/// ラリーモード。左に状態の絵、右に数値
fn larry_view(m: &Monitor, monitor: &Entity<Monitor>) -> gpui::Div {
    let s = &m.snap;
    let (pose, status) = larry::choose(s, m.unloaded > 0);
    let gpu = s.gpu.as_ref();
    let vram = gpu.filter(|g| g.vram_total > 0).map(|g| ratio(g.vram_used, g.vram_total));
    let art = card()
        .flex()
        .flex_col()
        .flex_none()
        .w(px(264.))
        // 絵の縦横比で枠が伸びないように、絵は枠の上に重ねて置く
        .child(
            div().relative().flex_1().min_h_0().m(px(8.)).overflow_hidden().child(
                img(pose.image(!light_now())).absolute().top_0().left_0().size_full().object_fit(ObjectFit::Contain),
            ),
        )
        .child(div().flex_none().h(px(1.)).bg(rgb(pal().line)))
        .child(div().flex().flex_none().justify_center().py(px(8.)).child(trf!("状態: {status}", "Status: {status}")));
    let stats = div()
        .flex()
        .flex_none()
        .gap(px(8.))
        .child(stat("CPU", Some(s.cpu / 100.), pal().blue, s.cpu_name.clone(), &m.cpu))
        .child(stat("GPU", gpu.map(|g| g.util / 100.), pal().green, gpu_sub(s), &m.gpu))
        .child(stat("VRAM", vram, pal().purple, vram_sub(s), &m.vram));
    div().flex().flex_1().min_h_0().gap(px(10.)).child(art).child(
        div().flex().flex_col().flex_1().min_w_0().min_h_0().gap(px(8.)).child(stats).child(memory(s)).child(models(m, monitor)).child(footer(s)),
    )
}

/// ラリーモードの数値。円の代わりに、数字と折れ線だけにする
fn stat(label: &'static str, value: Option<f32>, color: u32, sub: String, history: &VecDeque<f32>) -> gpui::Div {
    card()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .gap(px(2.))
        .px(px(10.))
        .py(px(7.))
        .child(
            div()
                .flex()
                .justify_between()
                .child(div().text_color(rgb(pal().muted)).child(label))
                .child(div().font_weight(FontWeight::BOLD).child(value.map_or_else(|| "—".into(), |v| format!("{:.0}%", v * 100.)))),
        )
        .child(div().truncate().text_size(px(10.)).text_color(rgb(pal().muted)).child(SharedString::from(sub)))
        .child(sparkline(history.iter().copied().collect(), color))
}

/// 小型モードの CPU・GPU・VRAM・RAM
fn compact_meters(s: &Snapshot) -> impl IntoElement {
    let row = |label: &'static str, bar: gpui::Div, value: String| {
        div()
            .flex()
            .items_center()
            .h(px(18.))
            .child(div().w(px(46.)).text_color(rgb(pal().muted)).child(label))
            .child(div().flex_1().child(bar))
            .child(div().w(px(48.)).flex().justify_end().text_size(px(13.)).font_weight(FontWeight::BOLD).child(value))
    };
    let one = |share: f32, color: u32| bar(&[(share, rgb(color).into())]).h(px(6.));
    let gpu = s.gpu.as_ref();
    let vram_share = gpu.map_or(0., |g| ratio(g.vram_used, g.vram_total));
    let ollama = s.mem_ollama.min(s.mem_used);
    let ram = bar(&[
        (ratio(ollama, s.mem_total), rgb(pal().cyan).into()),
        (ratio(s.mem_used - ollama, s.mem_total), rgb(pal().other).into()),
    ])
    .h(px(6.));
    div()
        .flex()
        .flex_col()
        .flex_none()
        .gap(px(6.))
        .child(row("CPU", one(s.cpu / 100., pal().blue), format!("{:.0}%", s.cpu)))
        .child(row(
            "GPU",
            one(gpu.map_or(0., |g| g.util / 100.), pal().green),
            gpu.map_or("—".into(), |g| format!("{:.0}%", g.util)),
        ))
        .child(row("VRAM", one(vram_share, pal().purple), gpu.map_or("—".into(), |g| format!("{:.1}G", gib(g.vram_used)))))
        .child(row("RAM", ram, format!("{:.0}G", gib(s.mem_used))))
}

fn compact_models(m: &Monitor, monitor: &Entity<Monitor>) -> impl IntoElement {
    let s = &m.snap;
    let list = s.models.as_deref().unwrap_or_default();
    let empty = match &s.models {
        None => Some(tr("Ollama に接続できません", "Can't reach Ollama")),
        Some(m) if m.is_empty() && s.loading.is_none() => Some(tr("ロード済のモデルはありません", "No models loaded")),
        _ => None,
    };
    div()
        .id("compact-models")
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .gap(px(COMPACT_GAP))
        .overflow_y_scroll()
        .children(s.loading.as_ref().map(compact_loading))
        .children(list.iter().map(|model| compact_model(model, unload_button(m, monitor, &model.name))))
        .children(empty.map(|text| {
            div().flex().flex_none().h(px(COMPACT_MODEL)).items_center().justify_center().text_color(rgb(pal().gray)).child(text)
        }))
}

fn compact_model(m: &Model, unload: gpui::Stateful<gpui::Div>) -> impl IntoElement {
    let color = match m.activity {
        Activity::Busy(_) => pal().green,
        Activity::Idle => pal().yellow,
        Activity::Loaded => pal().blue,
    };
    let mut note: Vec<String> = m.context.map(|c| format!("ctx {}", tokens(c))).into_iter().collect();
    match m.activity {
        Activity::Busy(Some(rate)) => note.push(format!("{rate:.0} tok/s")),
        Activity::Busy(None) => note.push(tr("処理中", "working").into()),
        _ => {}
    }
    let ttl = match m.activity {
        Activity::Busy(_) => None,
        _ => m.expires_in.map(remaining),
    };
    let mem = m.memory();
    // 実測できないときだけ、値の出どころを書く
    let source = if m.measured.is_some() { "" } else { tr("（報告値）", " (reported)") };
    let indent = px(16.);
    div()
        .flex()
        .flex_col()
        .flex_none()
        .h(px(COMPACT_MODEL))
        .justify_between()
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(dot(color))
                .child(div().min_w_0().truncate().text_size(px(13.)).font_weight(FontWeight::BOLD).child(m.name.clone()))
                .child(div().flex_none().text_size(px(11.)).text_color(rgb(pal().muted)).child(note.join(" · ")))
                .child(div().flex_1())
                .child(div().flex_none().font_weight(FontWeight::BOLD).child(format!("{:.1} GB", gib(mem.vram + mem.ram)))),
        )
        .child(div().pl(indent).child(bar(&model_parts(m)).h(px(6.))))
        .child(
            div()
                .flex()
                .justify_between()
                .pl(indent)
                .text_size(px(11.))
                .text_color(rgb(pal().muted))
                .child(
                    div()
                        .flex()
                        .gap(px(10.))
                        .child(legend(pal().purple, format!("VRAM {:.1}G", gib(mem.vram))))
                        .child(legend(pal().cyan, format!("RAM {:.1}G{source}", gib(mem.ram)))),
                )
                .child(div().flex().items_center().gap(px(6.)).children(ttl).child(unload)),
        )
}

/// モデルをメモリから降ろすボタン。頼んでから一覧から消えるまでは「解放中」
fn unload_button(m: &Monitor, monitor: &Entity<Monitor>, name: &str) -> gpui::Stateful<gpui::Div> {
    let pending = m.unloading.contains(name);
    let (monitor, name) = (monitor.clone(), name.to_string());
    div()
        .id(SharedString::from(format!("unload-{name}")))
        .flex_none()
        .px(px(6.))
        .rounded(px(5.))
        .border_1()
        .border_color(rgb(pal().line))
        .text_size(px(11.))
        .text_color(rgb(if pending { pal().gray } else { pal().muted }))
        .child(if pending { tr("解放中", "Unloading") } else { tr("解放", "Unload") })
        .when(!pending, |d| {
            d.cursor_pointer()
                .hover(|d| d.bg(rgb(pal().track)))
                .on_click(move |_, _, cx| unload_model(&monitor, name.clone(), cx))
        })
}

fn unload_model(monitor: &Entity<Monitor>, name: String, cx: &mut App) {
    monitor.update(cx, |m, cx| {
        m.unloading.insert(name.clone());
        cx.notify();
    });
    let monitor = monitor.clone();
    let task = cx.background_executor().spawn({
        let name = name.clone();
        async move { crate::ollama::unload(&name) }
    });
    cx.spawn(async move |cx| {
        if let Err(e) = task.await {
            eprintln!("unload {name}: {e}");
            // もう一度押せるように戻す
            monitor.update(cx, |m, cx| {
                m.unloading.remove(&name);
                cx.notify();
            });
        }
    })
    .detach();
}

/// 色の四角と、その意味
fn legend(color: u32, text: String) -> gpui::Div {
    div().flex().items_center().gap(px(4.)).child(div().flex_none().size(px(8.)).rounded(px(2.)).bg(rgb(color))).child(text)
}

/// モデルのメモリの内訳。紫が VRAM、水色が RAM
fn model_parts(m: &Model) -> Vec<(f32, Background)> {
    let Memory { vram, ram } = m.memory();
    let total = vram + ram;
    // CPU で実行しているかは、Ollama の配置の報告で判断する（実測には CUDA の初期化分が少し乗る）
    if m.size_vram == 0 {
        vec![(1., rgb(pal().cyan).into())]
    } else if ram == 0 {
        vec![(1., rgb(pal().purple).into())]
    } else {
        vec![(ratio(vram, total), rgb(pal().purple).into()), (ratio(ram, total), rgb(pal().cyan).into())]
    }
}

fn card() -> gpui::Div {
    div().bg(rgb(pal().card)).border_1().border_color(rgb(pal().line)).rounded(px(12.))
}

fn dot(color: u32) -> gpui::Div {
    div().flex_none().size(px(8.)).rounded_full().bg(rgb(color))
}

/// 円形ゲージと、直下の折れ線
fn gauge(label: &'static str, value: Option<f32>, color: u32, sub: String, history: &VecDeque<f32>) -> impl IntoElement {
    let number = value.map(|v| format!("{:.0}%", v * 100.)).unwrap_or_else(|| "—".into());
    card()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(6.))
        .p(px(10.))
        .child(
            div()
                .relative()
                .size(px(84.))
                .child(ring(value.unwrap_or(0.).clamp(0., 1.), color))
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .child(div().text_size(px(19.)).font_weight(FontWeight::BOLD).child(number))
                        .child(div().text_size(px(10.)).text_color(rgb(pal().muted)).child(label)),
                ),
        )
        .child(div().w_full().flex().justify_center().text_size(px(10.5)).text_color(rgb(pal().muted)).child(
            div().truncate().child(SharedString::from(sub)),
        ))
        .child(sparkline(history.iter().copied().collect(), color))
}

fn stroke(width: f32) -> PathBuilder {
    PathBuilder::stroke(px(width)).with_style(PathStyle::Stroke(StrokeOptions {
        line_width: width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Default::default()
    }))
}

fn ring(value: f32, color: u32) -> impl IntoElement {
    const WIDTH: f32 = 8.;
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let center = bounds.center();
            let r = f32::from(bounds.size.width) / 2. - WIDTH / 2.;
            // 12 時の位置から時計回りに、割合 t の点
            let at = |t: f32| -> Point<Pixels> {
                let a = t * TAU - TAU / 4.;
                center + point(px(r * a.cos()), px(r * a.sin()))
            };
            let mut arc = |to: f32, color: u32| {
                let mut path = stroke(WIDTH);
                path.move_to(at(0.));
                // 1 周ぶんは 1 本の弧で描けないので、半周ずつに分ける
                let steps = (to / 0.5).ceil().max(1.) as usize;
                for i in 1..=steps {
                    path.arc_to(point(px(r), px(r)), px(0.), false, true, at(to * i as f32 / steps as f32));
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, rgb(color));
                }
            };
            arc(1., pal().track);
            if value > 0.005 {
                arc(value, color);
            }
        },
    )
    .size_full()
}

/// 値は 0〜1。右端が最新
fn sparkline(values: Vec<f32>, color: u32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            if values.len() < 2 {
                return;
            }
            let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
            let step = w / (HISTORY - 1) as f32;
            let first = w - step * (values.len() - 1) as f32;
            let at = |i: usize| {
                bounds.origin
                    + point(px(first + step * i as f32), px(1. + (h - 2.) * (1. - values[i].clamp(0., 1.))))
            };
            let mut area = PathBuilder::fill();
            area.move_to(bounds.origin + point(px(first), px(h)));
            for i in 0..values.len() {
                area.line_to(at(i));
            }
            area.line_to(bounds.origin + point(px(w), px(h)));
            area.close();
            if let Ok(path) = area.build() {
                window.paint_path(path, rgba((color << 8) | 0x22));
            }
            let mut line = stroke(1.8);
            line.move_to(at(0));
            for i in 1..values.len() {
                line.line_to(at(i));
            }
            if let Ok(path) = line.build() {
                window.paint_path(path, rgb(color));
            }
        },
    )
    .w_full()
    .h(px(30.))
}

/// 横の積み上げバー。parts は (全体に対する割合, 色)
fn bar(parts: &[(f32, Background)]) -> gpui::Div {
    let mut track = div().flex().w_full().h(px(8.)).rounded_full().overflow_hidden().bg(rgb(pal().track));
    let last = parts.len().saturating_sub(1);
    for (i, (share, fill)) in parts.iter().enumerate() {
        track = track.child(
            div()
                .flex_none()
                .h_full()
                .w(relative(share.clamp(0., 1.)))
                .bg(*fill)
                .when(i == 0, |d| d.rounded_l(px(4.)))
                .when(i == last, |d| d.rounded_r(px(4.))),
        );
    }
    track
}

fn memory(s: &Snapshot) -> impl IntoElement {
    let ollama = s.mem_ollama.min(s.mem_used);
    let other = s.mem_used - ollama;
    card()
        .flex()
        .flex_col()
        .gap(px(7.))
        .px(px(14.))
        .py(px(10.))
        .child(
            div()
                .flex()
                .justify_between()
                .child(div().text_color(rgb(pal().muted)).child(tr("システムメモリ", "System memory")))
                .child(
                    div()
                        .font_weight(FontWeight::BOLD)
                        .child(format!("{:.1} / {:.0} GB", gib(s.mem_used), gib(s.mem_total))),
                ),
        )
        .child(bar(&[
            (ratio(ollama, s.mem_total), rgb(pal().cyan).into()),
            (ratio(other, s.mem_total), rgb(pal().other).into()),
        ]))
        .child(
            div()
                .flex()
                .gap(px(14.))
                .text_size(px(11.))
                .text_color(rgb(pal().muted))
                .child(legend(pal().cyan, format!("Ollama {:.1}GB", gib(ollama))))
                .child(legend(pal().other, trf!("その他 {:.1}GB", "Other {:.1}GB", gib(other))))
                .child(div().flex_1())
                .child(trf!("空き {:.1}GB", "Free {:.1}GB", gib(s.mem_total.saturating_sub(s.mem_used)))),
        )
}

fn models(m: &Monitor, monitor: &Entity<Monitor>) -> impl IntoElement {
    let s = &m.snap;
    let list = s.models.as_deref().unwrap_or_default();
    let empty = match &s.models {
        None => Some(tr("Ollama に接続できません", "Can't reach Ollama")),
        Some(m) if m.is_empty() && s.loading.is_none() => Some(tr("ロード済のモデルはありません", "No models loaded")),
        _ => None,
    };
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .gap(px(8.))
        .child(div().text_color(rgb(pal().muted)).child(trf!("ロード済モデル {}", "Loaded models {}", list.len())))
        .child(
            div()
                .id("models")
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .gap(px(8.))
                .overflow_y_scroll()
                .children(s.loading.as_ref().map(loading_card))
                .children(list.iter().map(|model| model_card(model, unload_button(m, monitor, &model.name))))
                .children(empty.map(|text| card().flex().justify_center().py(px(24.)).text_color(rgb(pal().gray)).child(text))),
        )
}

fn model_card(m: &Model, unload: gpui::Stateful<gpui::Div>) -> impl IntoElement {
    let (color, badge) = match m.activity {
        Activity::Busy(Some(rate)) => (pal().green, trf!("生成中 {rate:.0} tok/s", "Generating {rate:.0} tok/s")),
        Activity::Busy(None) => (pal().green, tr("処理中", "Working").into()),
        Activity::Idle => (pal().yellow, tr("待機中", "Idle").into()),
        Activity::Loaded => (pal().blue, tr("ロード済", "Loaded").into()),
    };
    let mem = m.memory();
    let source = if m.measured.is_some() { tr("実測", "Measured") } else { tr("Ollama報告値", "Reported by Ollama") };
    let mut note = source.to_string();
    if m.size_vram == 0 {
        note.push_str(tr("（CPUで実行）", " (on CPU)"));
    } else if m.size > m.size_vram {
        note.push_str(tr("（一部CPU）", " (partly CPU)"));
    }
    let mut meta = Vec::new();
    meta.extend(m.context.map(|c| format!("ctx {}", tokens(c))));
    let busy = matches!(m.activity, Activity::Busy(_));
    // 処理中は Ollama の解放タイマーが止まっていて、期限の値は古いので出さない
    if !busy {
        meta.extend(m.expires_in.map(remaining));
    }

    card()
        .flex_none()
        .flex()
        .flex_col()
        .gap(px(7.))
        .px(px(14.))
        .py(px(10.))
        .when(busy, |d| d.border_color(rgba((pal().green << 8) | 0x66)).bg(rgb(pal().card_busy)))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(dot(color))
                .child(
                    div().min_w_0().truncate().text_size(px(14.)).font_weight(FontWeight::BOLD).child(m.name.clone()),
                )
                .child(
                    div()
                        .flex_none()
                        .px(px(8.))
                        .rounded_full()
                        .border_1()
                        .border_color(rgba((color << 8) | 0x66))
                        .text_size(px(11.))
                        .text_color(rgb(color))
                        .child(badge),
                )
                .child(div().flex_1())
                // VRAM と RAM を足した値だと分かるようにする
                .child(div().flex_none().text_size(px(11.)).text_color(rgb(pal().muted)).child(tr("合計", "Total")))
                .child(
                    div()
                        .flex_none()
                        .text_size(px(15.))
                        .font_weight(FontWeight::BOLD)
                        .child(format!("{:.1} GB", gib(mem.vram + mem.ram))),
                )
                .child(unload),
        )
        .child(bar(&model_parts(m)))
        .child(
            div()
                .flex()
                .justify_between()
                .text_size(px(11.))
                .text_color(rgb(pal().muted))
                .child(
                    div()
                        .flex()
                        .gap(px(10.))
                        .child(legend(pal().purple, format!("VRAM {:.1}GB", gib(mem.vram))))
                        .child(legend(pal().cyan, format!("RAM {:.1}GB", gib(mem.ram))))
                        .child(note),
                )
                .child(meta.join(" · ")),
        )
}

fn loading_name(l: &Loading) -> String {
    l.name.clone().unwrap_or_else(|| tr("モデル", "Model").into())
}

/// 進み具合は API では分からないので、経過時間だけを出す
fn loading_note(l: &Loading) -> String {
    trf!("読み込み中 · {}:{:02} 経過", "Loading · {}:{:02} elapsed", l.secs / 60, l.secs % 60)
}

/// 詳細とラリーで、読み込んでいる最中のモデルを見せるカード
fn loading_card(l: &Loading) -> gpui::Div {
    card()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(8.))
        .px(px(14.))
        .py(px(14.))
        .border_color(rgba((pal().blue << 8) | 0x66))
        .child(dot(pal().blue))
        .child(div().min_w_0().truncate().text_size(px(14.)).font_weight(FontWeight::BOLD).child(loading_name(l)))
        .child(div().flex_1())
        .child(div().flex_none().text_color(rgb(pal().blue)).child(loading_note(l)))
}

fn compact_loading(l: &Loading) -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .flex_none()
        .h(px(COMPACT_MODEL))
        .justify_center()
        .gap(px(4.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(dot(pal().blue))
                .child(div().min_w_0().truncate().text_size(px(13.)).font_weight(FontWeight::BOLD).child(loading_name(l))),
        )
        .child(div().pl(px(16.)).text_size(px(11.)).text_color(rgb(pal().blue)).child(loading_note(l)))
}

fn gib(bytes: u64) -> f64 {
    bytes as f64 / (1u64 << 30) as f64
}

fn ratio(part: u64, total: u64) -> f32 {
    if total == 0 { 0. } else { (part as f64 / total as f64) as f32 }
}

fn tokens(n: u64) -> String {
    if n >= 1024 { format!("{}k", n / 1024) } else { n.to_string() }
}

fn remaining(secs: i64) -> String {
    match secs {
        // keep_alive を無期限にすると、期限はずっと先になる
        86_400.. => tr("常駐", "No expiry").into(),
        3600.. => trf!("残り {}時間{}分", "{}h {}m left", secs / 3600, secs % 3600 / 60),
        0.. => trf!("残り {}:{:02}", "{}:{:02} left", secs / 60, secs % 60),
        _ => tr("解放中", "Unloading").into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels() {
        assert_eq!(remaining(272), "残り 4:32");
        assert_eq!(remaining(-1), "解放中");
        assert_eq!(remaining(1_000_000), "常駐");
        assert_eq!(tokens(32768), "32k");
    }
}

#[cfg(test)]
mod pull_tests {
    use super::{Monitor, PULL_HOLD};
    use crate::sampler::Snapshot;

    #[test]
    fn pulling_survives_short_gaps() {
        let mut m = Monitor::default();
        let mut push = |pulling| {
            m.push(Snapshot { pulling, ..Default::default() });
            m.snap.pulling
        };
        assert!(!push(false));
        assert!(push(true));
        // 途切れても保つ
        for _ in 0..PULL_HOLD {
            assert!(push(false));
        }
        // それより長く途切れたら終わり
        assert!(!push(false));
    }
}
