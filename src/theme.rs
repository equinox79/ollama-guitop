//! 配色（ライトとダーク）

use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};

/// 利用者の選択。ボタンを押すまでは Auto で、OS の設定に合わせる
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Auto,
    Light,
    Dark,
}

impl Theme {
    /// ボタンを押したあとの選択。今の見た目の反対にする
    pub fn toggled(light_now: bool) -> Self {
        if light_now { Self::Dark } else { Self::Light }
    }

    pub fn is_light(self, system_is_light: bool) -> bool {
        match self {
            Self::Auto => system_is_light,
            Self::Light => true,
            Self::Dark => false,
        }
    }
}
pub struct Palette {
    pub bg: u32,
    pub card: u32,
    /// 生成中のモデルのカード
    pub card_busy: u32,
    pub line: u32,
    pub track: u32,
    pub text: u32,
    pub muted: u32,
    pub blue: u32,
    pub green: u32,
    pub purple: u32,
    pub yellow: u32,
    /// RAM の色。VRAM は purple。緑と黄はモデルの状態だけに使う
    pub cyan: u32,
    pub red: u32,
    pub gray: u32,
    /// メモリのバーの「その他」
    pub other: u32,
}

const DARK: Palette = Palette {
    bg: 0x14161d,
    card: 0x1d2029,
    card_busy: 0x1a2430,
    line: 0x2c303c,
    track: 0x282d3a,
    text: 0xe8eaf0,
    muted: 0x8b93a7,
    blue: 0x4b8dff,
    green: 0x3ddc84,
    purple: 0xb58cff,
    yellow: 0xf5c542,
    cyan: 0x2ec5d3,
    red: 0xff6b6b,
    gray: 0x5b6780,
    other: 0x3b4358,
};

/// 白地でも文字が読めるように、強調色は濃くする
const LIGHT: Palette = Palette {
    bg: 0xf4f5f8,
    card: 0xffffff,
    card_busy: 0xeefaf2,
    line: 0xdde0e8,
    track: 0xe6e9f0,
    text: 0x171a22,
    muted: 0x5d6577,
    blue: 0x2563eb,
    green: 0x15803d,
    purple: 0x7c3aed,
    yellow: 0xa16207,
    cyan: 0x0891b2,
    red: 0xdc2626,
    gray: 0x7b8498,
    other: 0xaab1c2,
};

static IS_LIGHT: AtomicBool = AtomicBool::new(false);

/// 描く前に、今の配色を決める
pub fn set_light(light: bool) {
    IS_LIGHT.store(light, Ordering::Relaxed);
}

pub fn light_now() -> bool {
    IS_LIGHT.load(Ordering::Relaxed)
}

pub fn pal() -> &'static Palette {
    if light_now() { &LIGHT } else { &DARK }
}

#[cfg(test)]
mod tests {
    use super::Theme;

    #[test]
    fn follows_system_until_toggled() {
        assert!(Theme::Auto.is_light(true));
        assert!(!Theme::Auto.is_light(false));
        assert_eq!(Theme::toggled(true), Theme::Dark);
        assert_eq!(Theme::toggled(false), Theme::Light);
    }
}
