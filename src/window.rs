//! 窓の大きさと、OS ごとの窓の扱い

use std::cell::Cell;
use std::rc::Rc;

use gpui::{Context, Pixels, Size, Window, px, size};

/// こちらで置いた窓の右下。これと違う位置になったら、利用者が動かしたとみなす
pub type Placed = Rc<Cell<Option<(i32, i32)>>>;

/// 左上 (x, y) と大きさ (w, h)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Area {
    /// 大きさ (w, h) の窓の左上を、この範囲に収まるようにずらす
    pub fn clamp(&self, (x, y): (i32, i32), (w, h): (i32, i32)) -> (i32, i32) {
        (x.min(self.x + self.w - w).max(self.x), y.min(self.y + self.h - h).max(self.y))
    }

    #[cfg(any(not(windows), test))]
    fn overlap(&self, o: &Area) -> i64 {
        let w = (self.x + self.w).min(o.x + o.w) - self.x.max(o.x);
        let h = (self.y + self.h).min(o.y + o.h) - self.y.max(o.y);
        i64::from(w.max(0)) * i64::from(h.max(0))
    }
}

/// 保存した右下の位置から、窓を置く画面と左上を決める。どの画面にも掛からなければ None（迷子）
#[cfg(any(not(windows), test))]
pub fn restore(anchor: (i32, i32), size: (i32, i32), areas: &[Area]) -> Option<(usize, (i32, i32))> {
    let want = Area { x: anchor.0 - size.0, y: anchor.1 - size.1, w: size.0, h: size.1 };
    let (i, area) = areas.iter().enumerate().filter(|(_, a)| a.overlap(&want) > 0).max_by_key(|(_, a)| a.overlap(&want))?;
    Some((i, area.clamp((want.x, want.y), size)))
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Mode {
    #[default]
    Detail,
    Compact,
    Larry,
}

const DETAIL: (f32, f32) = (460., 570.);
const LARRY: (f32, f32) = (720., 500.);
const COMPACT_WIDTH: f32 = 340.;
/// 小型モードの 1 モデル分の高さと、その間隔
pub const COMPACT_MODEL: f32 = 50.;
pub const COMPACT_GAP: f32 = 8.;
/// これより多いモデルはスクロールする
const COMPACT_VISIBLE: usize = 5;

/// 小型モードはロード中のモデルの数に高さを合わせる
pub fn wanted_size(mode: Mode, models: usize) -> Size<Pixels> {
    match mode {
        Mode::Detail => return size(px(DETAIL.0), px(DETAIL.1)),
        Mode::Larry => return size(px(LARRY.0), px(LARRY.1)),
        Mode::Compact => {}
    }
    // 余白・見出し・4 本のバー・区切り線
    let fixed = 12. * 2. + 28. + 90. + 1. + COMPACT_GAP * 3.;
    let n = models.clamp(1, COMPACT_VISIBLE) as f32;
    size(px(COMPACT_WIDTH), px(fixed + n * COMPACT_MODEL + (n - 1.) * COMPACT_GAP))
}

/// 窓の大きさを変える。Windows は右下の位置を保つ（トレイの近くから離れないように）
#[cfg(windows)]
pub fn fit<T: 'static>(window: &mut Window, to: Size<Pixels>, placed: Placed, cx: &mut Context<T>) {
    use raw_window_handle::RawWindowHandle;
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowRect, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos};

    let Some(RawWindowHandle::Win32(handle)) = raw(window) else { return };
    let hwnd = handle.hwnd.get() as windows_sys::Win32::Foundation::HWND;
    let now = window.viewport_size();
    let scale = window.scale_factor();
    let dw = (f32::from(to.width - now.width) * scale).round() as i32;
    let dh = (f32::from(to.height - now.height) * scale).round() as i32;
    // 描画の途中で WM_SIZE が届かないよう、後で変える
    cx.foreground_executor()
        .spawn(async move {
            let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            // SAFETY: 自分の窓の hwnd。閉じた後なら失敗を返すだけ
            unsafe {
                if GetWindowRect(hwnd, &mut r) != 0 {
                    let size = (r.right - r.left + dw, r.bottom - r.top + dh);
                    let mut at = (r.left - dw, r.top - dh);
                    // 上へ伸びて画面からはみ出さないようにする
                    if let Some(area) = win::work_area(&r) {
                        at = area.clamp(at, size);
                    }
                    placed.set(Some((at.0 + size.0, at.1 + size.1)));
                    SetWindowPos(hwnd, std::ptr::null_mut(), at.0, at.1, size.0, size.1, SWP_NOZORDER | SWP_NOACTIVATE);
                }
            }
        })
        .detach();
}

#[cfg(not(windows))]
pub fn fit<T: 'static>(window: &mut Window, to: Size<Pixels>, placed: Placed, _: &mut Context<T>) {
    // 大きさを変えると右下が動くので、利用者の移動と区別できるよう一度忘れる
    placed.set(None);
    window.resize(to);
}

/// 常駐中のプロセスが窓を前面に出せるようにする（Windows は、起動されたばかりの側が許可する）
#[cfg(windows)]
pub fn allow_foreground() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};
    // SAFETY: 引数は値だけ
    unsafe { AllowSetForegroundWindow(ASFW_ANY) };
}

#[cfg(not(windows))]
pub fn allow_foreground() {}

#[cfg(windows)]
fn raw(window: &Window) -> Option<raw_window_handle::RawWindowHandle> {
    use raw_window_handle::HasWindowHandle;
    Some(HasWindowHandle::window_handle(window).ok()?.as_raw())
}

#[cfg(windows)]
pub fn round_corners(window: &Window) {
    use raw_window_handle::RawWindowHandle;
    use windows_sys::Win32::Graphics::Dwm::{DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute};
    let Some(RawWindowHandle::Win32(h)) = raw(window) else { return };
    let preference = DWMWCP_ROUND;
    // SAFETY: hwnd は開いたばかりの自分の窓。渡すのは値とその大きさ
    unsafe {
        DwmSetWindowAttribute(
            h.hwnd.get() as _,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            (&raw const preference).cast(),
            size_of_val(&preference) as u32,
        );
    }
}

#[cfg(not(windows))]
pub fn round_corners(_: &Window) {}

/// 窓の右下の位置
#[cfg(windows)]
pub fn anchor(window: &Window) -> Option<(i32, i32)> {
    use raw_window_handle::RawWindowHandle;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect;
    let Some(RawWindowHandle::Win32(h)) = raw(window) else { return None };
    let mut r = Default::default();
    // SAFETY: 自分の窓の hwnd と、有効な出力先
    (unsafe { GetWindowRect(h.hwnd.get() as _, &mut r) } != 0).then_some((r.right, r.bottom))
}

#[cfg(not(windows))]
pub fn anchor(window: &Window) -> Option<(i32, i32)> {
    let b = window.bounds();
    Some((
        f32::from(b.origin.x + b.size.width).round() as i32,
        f32::from(b.origin.y + b.size.height).round() as i32,
    ))
}

/// 隠して開いた窓を、保存した位置（無い、または画面の外ならトレイの近く）に置いて出す。
/// モニターごとに拡大率が違うので、移してから大きさを決める
#[cfg(windows)]
pub fn place<T: 'static>(
    window: &mut Window,
    saved: Option<(i32, i32)>,
    want: Size<Pixels>,
    placed: Placed,
    cx: &mut Context<T>,
) {
    use raw_window_handle::RawWindowHandle;
    let Some(RawWindowHandle::Win32(h)) = raw(window) else { return };
    let hwnd = h.hwnd.get() as windows_sys::Win32::Foundation::HWND;
    let want = (f32::from(want.width), f32::from(want.height));
    cx.foreground_executor().spawn(async move { win::place(hwnd, saved, want, &placed) }).detach();
}

/// Windows 以外は、開くときに位置を指定する
#[cfg(not(windows))]
pub fn place<T: 'static>(
    window: &mut Window,
    _: Option<(i32, i32)>,
    _: Size<Pixels>,
    placed: Placed,
    _: &mut Context<T>,
) {
    placed.set(anchor(window));
}

#[cfg(windows)]
mod win {
    use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL, MONITOR_DEFAULTTOPRIMARY,
        MONITORINFO, MonitorFromPoint, MonitorFromRect,
    };
    use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetClientRect, GetWindowRect, SW_SHOW, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetForegroundWindow,
        SetWindowPos, ShowWindow,
    };

    use super::{Area, Placed};

    /// モニターの作業領域（タスクバーを除く）
    fn area_of(monitor: HMONITOR) -> Option<Area> {
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        // SAFETY: cbSize を入れた有効な出力先
        (unsafe { GetMonitorInfoW(monitor, &mut info) } != 0).then(|| {
            let r = info.rcWork;
            Area { x: r.left, y: r.top, w: r.right - r.left, h: r.bottom - r.top }
        })
    }

    pub fn work_area(rect: &RECT) -> Option<Area> {
        // SAFETY: 有効な矩形を読むだけ
        area_of(unsafe { MonitorFromRect(rect, MONITOR_DEFAULTTONEAREST) })
    }

    pub fn place(hwnd: HWND, saved: Option<(i32, i32)>, (lw, lh): (f32, f32), placed: &Placed) {
        // SAFETY: 自分の窓の hwnd。渡す構造体はこの関数内の有効な変数
        unsafe {
            // 保存した位置のすぐ内側がどの画面にも無ければ、迷子とみなして主画面に戻す
            let found = saved.and_then(|(right, bottom)| {
                let inside = RECT { left: right - 100, top: bottom - 100, right, bottom };
                let monitor = MonitorFromRect(&inside, MONITOR_DEFAULTTONULL);
                (!monitor.is_null()).then_some((monitor, (right, bottom)))
            });
            let (monitor, anchor) = match found {
                Some((m, a)) => (m, Some(a)),
                None => (MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY), None),
            };
            if let Some(area) = area_of(monitor) {
                SetWindowPos(hwnd, std::ptr::null_mut(), area.x, area.y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
                let (mut dpi, mut dpi_y) = (96u32, 96u32);
                if GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y) != 0 {
                    dpi = 96;
                }
                let k = dpi as f32 / 96.;
                // 枠の分（窓の大きさと中身の大きさの差）を足す
                let (mut outer, mut inner) = (RECT::default(), RECT::default());
                GetWindowRect(hwnd, &mut outer);
                GetClientRect(hwnd, &mut inner);
                let border = (outer.right - outer.left - inner.right, outer.bottom - outer.top - inner.bottom);
                let size = ((lw * k).round() as i32 + border.0, (lh * k).round() as i32 + border.1);
                let margin = (12. * k).round() as i32;
                let (right, bottom) = anchor.unwrap_or((area.x + area.w - margin, area.y + area.h - margin));
                let at = area.clamp((right - size.0, bottom - size.1), size);
                placed.set(Some((at.0 + size.0, at.1 + size.1)));
                SetWindowPos(hwnd, std::ptr::null_mut(), at.0, at.1, size.0, size.1, SWP_NOZORDER | SWP_NOACTIVATE);
            }
            ShowWindow(hwnd, SW_SHOW);
            SetForegroundWindow(hwnd);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Area, restore};

    const MAIN: Area = Area { x: 0, y: 0, w: 1920, h: 1040 };
    const SUB: Area = Area { x: -1280, y: 200, w: 1280, h: 680 };

    #[test]
    fn keeps_position_on_each_monitor() {
        assert_eq!(restore((1900, 1000), (400, 500), &[MAIN, SUB]), Some((0, (1500, 500))));
        assert_eq!(restore((-100, 850), (400, 500), &[MAIN, SUB]), Some((1, (-500, 350))));
    }

    #[test]
    fn pulls_back_a_partly_hidden_window() {
        assert_eq!(restore((2100, 1200), (400, 500), &[MAIN]), Some((0, (1520, 540))));
    }

    #[test]
    fn lost_window_has_no_monitor() {
        assert_eq!(restore((-100, 850), (400, 500), &[MAIN]), None);
    }
}
