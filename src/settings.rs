//! 次の起動に引き継ぐ設定。OS ごとの設定フォルダーの settings.json に置く

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::theme::Theme;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// 小型モードで開く
    pub compact: bool,
    /// 窓の右下の位置（画面全体の座標。Windows は物理ピクセル）。None はトレイの近く
    pub position: Option<(i32, i32)>,
    pub theme: Theme,
    /// ラリーモード。true のときは compact より優先する
    pub larry: bool,
    /// 新しい版の自動確認を止める
    pub no_update_check: bool,
    /// 固定して開く
    pub pinned: bool,
}

impl Settings {
    /// ファイルが無い、壊れているときは既定値
    pub fn load() -> Self {
        path().and_then(|p| std::fs::read_to_string(p).ok()).map(|s| Self::parse(&s)).unwrap_or_default()
    }

    /// 保存してある設定の一部を書き換える
    pub fn update(change: impl FnOnce(&mut Self)) {
        let mut s = Self::load();
        change(&mut s);
        s.save();
    }

    fn save(self) {
        let Some(path) = path() else { return };
        let write = || -> std::io::Result<()> {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir)?;
            }
            std::fs::write(&path, serde_json::to_string_pretty(&self)?)
        };
        if let Err(e) = write() {
            eprintln!("settings: {e}");
        }
    }

    fn parse(text: &str) -> Self {
        serde_json::from_str(text).unwrap_or_default()
    }
}

fn path() -> Option<PathBuf> {
    let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    let base = if cfg!(windows) {
        var("APPDATA")?
    } else if cfg!(target_os = "macos") {
        var("HOME")?.join("Library/Application Support")
    } else {
        var("XDG_CONFIG_HOME").or_else(|| Some(var("HOME")?.join(".config")))?
    };
    Some(base.join("ollama-watchtower").join("settings.json"))
}

#[cfg(test)]
mod tests {
    use super::Settings;

    #[test]
    fn parse() {
        assert!(Settings::parse(r#"{"compact":true}"#).compact);
        assert_eq!(Settings::parse("{}"), Settings::default());
        assert_eq!(Settings::parse("broken"), Settings::default());
    }
}
