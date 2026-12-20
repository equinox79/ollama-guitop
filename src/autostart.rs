//! ログイン時の自動起動。起動時は画面を出さずに常駐する（--hidden）。
//! Windows は HKCU の Run、macOS は LaunchAgents、Linux は XDG autostart に登録する。
//! 登録するのは今の実行ファイルの場所なので、移動したら登録し直す

const NAME: &str = "ollama-watchtower";

pub fn enabled() -> bool {
    os::enabled(NAME)
}

pub fn set(on: bool) {
    if let Err(e) = os::set(NAME, on) {
        eprintln!("autostart: {e}");
    }
}

#[cfg(windows)]
mod os {
    use std::io::{Error, Result};

    use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows_sys::Win32::System::Registry::{
        HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
    };

    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }

    pub fn enabled(name: &str) -> bool {
        let (key, name) = (wide(RUN), wide(name));
        // SAFETY: 文字列は NUL 終端。値の中身は受け取らず、有無だけを見る
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                RRF_RT_REG_SZ,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        status == ERROR_SUCCESS
    }

    pub fn set(name: &str, on: bool) -> Result<()> {
        let (key, name) = (wide(RUN), wide(name));
        let status = if on {
            let command = wide(&format!("\"{}\" --hidden", std::env::current_exe()?.display()));
            // SAFETY: 文字列は NUL 終端。大きさは終端を含むバイト数
            unsafe {
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    key.as_ptr(),
                    name.as_ptr(),
                    REG_SZ,
                    command.as_ptr().cast(),
                    (command.len() * 2) as u32,
                )
            }
        } else {
            // SAFETY: 文字列は NUL 終端
            unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()) }
        };
        match status {
            ERROR_SUCCESS => Ok(()),
            ERROR_FILE_NOT_FOUND if !on => Ok(()),
            code => Err(Error::from_raw_os_error(code as i32)),
        }
    }
}

#[cfg(not(windows))]
mod os {
    use std::io::{Error, ErrorKind, Result};
    use std::path::PathBuf;

    fn file(name: &str) -> Option<PathBuf> {
        let home = PathBuf::from(std::env::var_os("HOME")?);
        Some(if cfg!(target_os = "macos") {
            home.join("Library/LaunchAgents").join(format!("{name}.plist"))
        } else {
            let config = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()).map(PathBuf::from);
            config.unwrap_or_else(|| home.join(".config")).join("autostart").join(format!("{name}.desktop"))
        })
    }

    pub fn enabled(name: &str) -> bool {
        file(name).is_some_and(|f| f.exists())
    }

    pub fn set(name: &str, on: bool) -> Result<()> {
        let file = file(name).ok_or_else(|| Error::new(ErrorKind::NotFound, crate::i18n::tr("HOME がありません", "HOME is not set")))?;
        if !on {
            return match std::fs::remove_file(file) {
                Err(e) if e.kind() != ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            };
        }
        let exe = std::env::current_exe()?.display().to_string();
        let body = if cfg!(target_os = "macos") {
            let exe = exe.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
            format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key><string>{name}</string>
    <key>ProgramArguments</key><array><string>{exe}</string><string>--hidden</string></array>
    <key>RunAtLoad</key><true/>
</dict>
</plist>
"#
            )
        } else {
            let exe = exe.replace('\\', r"\\").replace('"', "\\\"");
            format!("[Desktop Entry]\nType=Application\nName={name}\nExec=\"{exe}\" --hidden\n")
        };
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(file, body)
    }
}

#[cfg(test)]
mod tests {
    use super::os;

    /// 本物の登録に触れないよう、別の名前で登録して消す
    #[test]
    fn register_and_remove() {
        let name = "ollama-watchtower-test";
        os::set(name, true).unwrap();
        assert!(os::enabled(name));
        os::set(name, false).unwrap();
        assert!(!os::enabled(name));
        os::set(name, false).unwrap();
    }
}
