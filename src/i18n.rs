//! 表示の言語。日本語の OS では日本語、それ以外では英語にする。
//! `--lang=ja` / `--lang=en` か、環境変数 `OLLAMA_WATCHTOWER_LANG` で指定もできる

use std::sync::OnceLock;

pub fn japanese() -> bool {
    // テストは、実行する OS の言語に左右されないようにする
    if cfg!(test) {
        return true;
    }
    static JAPANESE: OnceLock<bool> = OnceLock::new();
    *JAPANESE.get_or_init(|| {
        let chosen = std::env::args()
            .find_map(|a| a.strip_prefix("--lang=").map(str::to_string))
            .or_else(|| std::env::var("OLLAMA_WATCHTOWER_LANG").ok())
            .filter(|s| !s.is_empty())
            .or_else(sys_locale::get_locale);
        chosen.is_some_and(|l| is_japanese(&l))
    })
}

/// "ja"、"ja-JP"、"ja_JP.UTF-8" などの形
fn is_japanese(locale: &str) -> bool {
    locale.split(['-', '_', '.']).next().is_some_and(|l| l.eq_ignore_ascii_case("ja"))
}

pub fn tr(ja: &'static str, en: &'static str) -> &'static str {
    if japanese() { ja } else { en }
}

/// 値を埋め込む文。日本語、英語の順に書く
macro_rules! trf {
    ($ja:literal, $en:literal $(, $arg:expr)* $(,)?) => {
        if $crate::i18n::japanese() { format!($ja $(, $arg)*) } else { format!($en $(, $arg)*) }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locales() {
        assert!(is_japanese("ja-JP"));
        assert!(is_japanese("ja_JP.UTF-8"));
        assert!(is_japanese("JA"));
        assert!(!is_japanese("en-US"));
        assert!(!is_japanese("jv-ID"));
    }
}
