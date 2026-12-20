//! 窓の大きさと、OS ごとの窓の扱い

use gpui::{Context, Pixels, Size, Window, px, size};

const DETAIL: (f32, f32) = (460., 570.);
const COMPACT_WIDTH: f32 = 340.;
/// 小型モードの 1 モデル分の高さと、その間隔
pub const COMPACT_MODEL: f32 = 50.;
pub const COMPACT_GAP: f32 = 8.;
/// これより多いモデルはスクロールする
const COMPACT_VISIBLE: usize = 5;

/// 小型モードはロード中のモデルの数に高さを合わせる
pub fn wanted_size(compact: bool, models: usize) -> Size<Pixels> {
    if !compact {
        return size(px(DETAIL.0), px(DETAIL.1));
    }
    // 余白・見出し・4 本のバー・区切り線
    let fixed = 12. * 2. + 28. + 90. + 1. + COMPACT_GAP * 3.;
    let n = models.clamp(1, COMPACT_VISIBLE) as f32;
    size(px(COMPACT_WIDTH), px(fixed + n * COMPACT_MODEL + (n - 1.) * COMPACT_GAP))
}

/// 窓の大きさを変える。Windows は右下の位置を保つ（トレイの近くから離れないように）
#[cfg(windows)]
pub fn fit<T: 'static>(window: &mut Window, to: Size<Pixels>, cx: &mut Context<T>) {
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
                    SetWindowPos(
                        hwnd,
                        std::ptr::null_mut(),
                        r.left - dw,
                        r.top - dh,
                        r.right - r.left + dw,
                        r.bottom - r.top + dh,
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                }
            }
        })
        .detach();
}

#[cfg(not(windows))]
pub fn fit<T: 'static>(window: &mut Window, to: Size<Pixels>, _: &mut Context<T>) {
    window.resize(to);
}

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
