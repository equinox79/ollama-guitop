//! GitHub のリリースを使った更新。新しい版を確かめ、ダウンロードして SHA256SUMS.txt と照合し、
//! 実行ファイルを入れ替える。署名はしていないので、照合で分かるのは壊れていないことまで。
//! macOS で .app から動いているときは、.app を丸ごと入れ替える

use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::time::Duration;

use sha2::{Digest, Sha256};

const LATEST: &str = "https://api.github.com/repos/equinox79/ollama-watchtower/releases/latest";
/// ダウンロードはここにあるものだけを使う
const DOWNLOADS: &str = "https://github.com/equinox79/ollama-watchtower/releases/download/";
const AGENT: &str = concat!("ollama-watchtower/", env!("CARGO_PKG_VERSION"));
const MAX_SIZE: u64 = 200 << 20;
const BINARY: &str = if cfg!(windows) { "ollama-watchtower.exe" } else { "ollama-watchtower" };
/// 実行ファイルの隣にあれば、一緒に新しくする
const NOTICES: [&str; 2] = ["LICENSE", "THIRD-PARTY-LICENSES.txt"];
/// macOS 向けの tar.gz に入っている .app の名前と、その中の実行ファイル
const BUNDLE: &str = "ollama-watchtower.app";
const BUNDLE_BINARY: &str = "Contents/MacOS/ollama-watchtower";

#[derive(Clone, Debug)]
pub struct Release {
    /// "0.1.3" の形
    pub version: String,
    file: String,
    url: String,
    sums_url: String,
}

/// この OS と CPU 向けに配っているファイル名の末尾。配っていない組み合わせは None
fn suffix() -> Option<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => Some("windows-x64.zip"),
        ("macos", "aarch64") => Some("macos-arm64.tar.gz"),
        ("linux", "x86_64") => Some("linux-x64.tar.gz"),
        _ => None,
    }
}

fn numbers(version: &str) -> Option<[u64; 3]> {
    let mut parts = version.trim_start_matches('v').split('.').map(|p| p.parse().ok());
    let v = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(v)
}

fn is_newer(latest: &str, current: &str) -> bool {
    matches!((numbers(latest), numbers(current)), (Some(l), Some(c)) if l > c)
}

fn get(url: &str) -> Result<ureq::Response, String> {
    ureq::get(url).set("User-Agent", AGENT).timeout(Duration::from_secs(300)).call().map_err(|e| e.to_string())
}

fn download(url: &str) -> Result<Vec<u8>, String> {
    if !url.starts_with(DOWNLOADS) {
        return Err(format!("unexpected download address: {url}"));
    }
    let mut bytes = Vec::new();
    get(url)?.into_reader().take(MAX_SIZE).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    Ok(bytes)
}

/// 今より新しい版があれば返す
pub fn check() -> Result<Option<Release>, String> {
    let Some(suffix) = suffix() else { return Ok(None) };
    let body: serde_json::Value = get(LATEST)?.into_json().map_err(|e| e.to_string())?;
    Ok(pick(&body, suffix, env!("CARGO_PKG_VERSION")))
}

fn pick(body: &serde_json::Value, suffix: &str, current: &str) -> Option<Release> {
    let tag = body["tag_name"].as_str()?;
    if !is_newer(tag, current) {
        return None;
    }
    let url = |name: &str| {
        body["assets"].as_array()?.iter().find(|a| a["name"] == name)?["browser_download_url"].as_str().map(str::to_string)
    };
    let file = format!("ollama-watchtower-{tag}-{suffix}");
    Some(Release {
        version: tag.trim_start_matches('v').to_string(),
        url: url(&file)?,
        sums_url: url("SHA256SUMS.txt")?,
        file,
    })
}

/// SHA256SUMS.txt の行と一致するか
fn verify(data: &[u8], sums: &str, file: &str) -> Result<(), String> {
    let want = sums
        .lines()
        .filter_map(|line| line.split_once(char::is_whitespace))
        .find(|(_, name)| name.trim().trim_start_matches('*') == file)
        .map(|(hash, _)| hash.to_ascii_lowercase())
        .ok_or_else(|| format!("{file} is not listed in SHA256SUMS.txt"))?;
    let got: String = Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect();
    if got == want { Ok(()) } else { Err(format!("SHA-256 of {file} does not match")) }
}

/// アーカイブの一番上にある、指定した名前のファイルを取り出す
fn extract(data: &[u8], file: &str, wanted: &str) -> Result<Vec<u8>, String> {
    let err = |e: std::io::Error| e.to_string();
    let mut out = Vec::new();
    if file.ends_with(".zip") {
        let mut zip = zip::ZipArchive::new(Cursor::new(data)).map_err(|e| e.to_string())?;
        zip.by_name(wanted).map_err(|e| e.to_string())?.take(MAX_SIZE).read_to_end(&mut out).map_err(err)?;
        return Ok(out);
    }
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(data));
    for entry in tar.entries().map_err(err)? {
        let entry = entry.map_err(err)?;
        if entry.path().map_err(err)?.as_ref() == Path::new(wanted) {
            entry.take(MAX_SIZE).read_to_end(&mut out).map_err(err)?;
            return Ok(out);
        }
    }
    Err(format!("{wanted} is not in {file}"))
}

/// 実行中のファイルは上書きできないので、名前を変えてから新しいものを置く。失敗したら元に戻す
fn replace(exe: &Path, binary: &[u8]) -> std::io::Result<()> {
    let (new, old) = (exe.with_extension("new"), exe.with_extension("old"));
    std::fs::write(&new, binary)?;
    #[cfg(unix)]
    std::fs::set_permissions(&new, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
    let _ = std::fs::remove_file(&old);
    std::fs::rename(exe, &old)?;
    std::fs::rename(&new, exe).inspect_err(|_| {
        let _ = std::fs::rename(&old, exe);
    })
}

/// 実行ファイルが X.app/Contents/MacOS/ の中にあれば、X.app の場所
fn bundle_of(exe: &Path) -> Option<PathBuf> {
    let macos = exe.parent()?;
    let contents = macos.parent()?;
    let bundle = contents.parent()?;
    let is_app = bundle.extension().is_some_and(|e| e == "app");
    (macos.file_name()? == "MacOS" && contents.file_name()? == "Contents" && is_app).then(|| bundle.to_path_buf())
}

/// 前の更新で退避した .app の置き場所。隠しフォルダーにして、次に起動したときに消す
fn old_bundle(bundle: &Path) -> PathBuf {
    let name = bundle.file_name().unwrap_or_default().to_string_lossy();
    bundle.with_file_name(format!(".{name}.old"))
}

/// tar.gz の中の ollama-watchtower.app/ 以下を、dest に .app として取り出す
fn unpack_bundle(data: &[u8], file: &str, dest: &Path) -> Result<(), String> {
    let err = |e: std::io::Error| e.to_string();
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(data));
    let mut found = false;
    for entry in tar.entries().map_err(err)? {
        let mut entry = entry.map_err(err)?;
        let path = entry.path().map_err(err)?.into_owned();
        let Ok(inner) = path.strip_prefix(BUNDLE) else { continue };
        // ../ や絶対パスで .app の外に書き出さない
        if !inner.components().all(|c| matches!(c, std::path::Component::Normal(_))) {
            return Err(format!("unexpected path in {file}: {}", path.display()));
        }
        let target = dest.join(inner);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(err)?;
        }
        entry.unpack(&target).map_err(err)?;
        found = true;
    }
    if found && dest.join(BUNDLE_BINARY).is_file() {
        Ok(())
    } else {
        Err(format!("{BUNDLE} is not in {file}"))
    }
}

/// 新しい .app を隣に取り出してから、名前を入れ替える。失敗したら元に戻す
fn replace_bundle(bundle: &Path, data: &[u8], file: &str) -> Result<(), String> {
    let err = |e: std::io::Error| e.to_string();
    let name = bundle.file_name().unwrap_or_default().to_string_lossy();
    let new = bundle.with_file_name(format!(".{name}.new"));
    let old = old_bundle(bundle);
    let _ = std::fs::remove_dir_all(&new);
    unpack_bundle(data, file, &new).inspect_err(|_| {
        let _ = std::fs::remove_dir_all(&new);
    })?;
    let _ = std::fs::remove_dir_all(&old);
    std::fs::rename(bundle, &old).map_err(err)?;
    std::fs::rename(&new, bundle).map_err(|e| {
        let _ = std::fs::rename(&old, bundle);
        e.to_string()
    })
}

/// ダウンロードして照合し、実行ファイルを入れ替える。返すのは入れ替えた実行ファイルの場所
pub fn install(release: &Release) -> Result<PathBuf, String> {
    // 名前を変えた後は current_exe の答えが変わる OS があるので、先に調べる
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let archive = download(&release.url)?;
    let sums = String::from_utf8(download(&release.sums_url)?).map_err(|e| e.to_string())?;
    verify(&archive, &sums, &release.file)?;
    if cfg!(target_os = "macos") && let Some(bundle) = bundle_of(&exe) {
        replace_bundle(&bundle, &archive, &release.file)?;
        return Ok(exe);
    }
    let binary = extract(&archive, &release.file, BINARY)?;
    replace(&exe, &binary).map_err(|e| e.to_string())?;
    for name in NOTICES {
        let path = exe.with_file_name(name);
        if path.is_file() && let Ok(text) = extract(&archive, &release.file, name) {
            let _ = std::fs::write(path, text);
        }
    }
    Ok(exe)
}

/// 前の更新で名前を変えた、古い実行ファイル (macOS では .app) を消す
pub fn remove_old() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::fs::remove_file(exe.with_extension("old"));
        if let Some(bundle) = bundle_of(&exe) {
            let _ = std::fs::remove_dir_all(old_bundle(&bundle));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn versions() {
        assert!(is_newer("v0.1.3", "0.1.2"));
        assert!(is_newer("v0.10.0", "0.9.9"));
        assert!(!is_newer("v0.1.2", "0.1.2"));
        assert!(!is_newer("v0.1.1", "0.1.2"));
        assert!(!is_newer("nightly", "0.1.2"));
    }

    #[test]
    fn picks_the_file_for_this_os() {
        let body = serde_json::json!({"tag_name": "v9.0.0", "assets": [
            {"name": "ollama-watchtower-v9.0.0-windows-x64.zip", "browser_download_url": "a"},
            {"name": "SHA256SUMS.txt", "browser_download_url": "s"},
        ]});
        let r = pick(&body, "windows-x64.zip", "0.1.2").unwrap();
        assert_eq!((r.version.as_str(), r.url.as_str(), r.sums_url.as_str()), ("9.0.0", "a", "s"));
        assert!(pick(&body, "linux-x64.tar.gz", "0.1.2").is_none());
        assert!(pick(&body, "windows-x64.zip", "9.0.0").is_none());
    }

    #[test]
    fn checks_the_hash() {
        let sums = "BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD  a.zip\n";
        assert!(verify(b"abc", sums, "a.zip").is_ok());
        assert!(verify(b"abd", sums, "a.zip").is_err());
        assert!(verify(b"abc", sums, "b.zip").is_err());
    }

    #[test]
    fn extracts_from_both_archive_kinds() {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        zip.start_file("app", zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(b"zipped").unwrap();
        let zip = zip.finish().unwrap().into_inner();
        assert_eq!(extract(&zip, "x.zip", "app").unwrap(), b"zipped");

        let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(Vec::new(), Default::default()));
        let mut header = tar::Header::new_gnu();
        header.set_size(6);
        header.set_mode(0o755);
        header.set_cksum();
        tar.append_data(&mut header, "app", &b"tarred"[..]).unwrap();
        let tgz = tar.into_inner().unwrap().finish().unwrap();
        assert_eq!(extract(&tgz, "x.tar.gz", "app").unwrap(), b"tarred");
        assert!(extract(&tgz, "x.tar.gz", "other").is_err());
    }

    fn tgz(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(Vec::new(), Default::default()));
        for (name, data) in files {
            let mut header = tar::Header::new_gnu();
            header.set_size(data.len() as u64);
            header.set_mode(0o755);
            header.set_cksum();
            tar.append_data(&mut header, name, *data).unwrap();
        }
        tar.into_inner().unwrap().finish().unwrap()
    }

    #[test]
    fn finds_the_app_bundle() {
        let exe = Path::new("/Applications/ollama-watchtower.app/Contents/MacOS/ollama-watchtower");
        assert_eq!(bundle_of(exe).unwrap(), Path::new("/Applications/ollama-watchtower.app"));
        assert!(bundle_of(Path::new("/usr/local/bin/ollama-watchtower")).is_none());
        assert!(bundle_of(Path::new("/tmp/x/Contents/MacOS/ollama-watchtower")).is_none());
    }

    #[test]
    fn swaps_the_whole_app_bundle() {
        let dir = std::env::temp_dir().join(format!("owt-bundle-test-{}", std::process::id()));
        let bundle = dir.join("ollama-watchtower.app");
        std::fs::create_dir_all(bundle.join("Contents/MacOS")).unwrap();
        std::fs::write(bundle.join("Contents/MacOS/ollama-watchtower"), b"old").unwrap();
        std::fs::write(bundle.join("Contents/stale"), b"x").unwrap();

        let data = tgz(&[
            ("ollama-watchtower", b"loose"),
            ("ollama-watchtower.app/Contents/Info.plist", b"plist"),
            ("ollama-watchtower.app/Contents/MacOS/ollama-watchtower", b"new"),
        ]);
        replace_bundle(&bundle, &data, "x.tar.gz").unwrap();
        assert_eq!(std::fs::read(bundle.join("Contents/MacOS/ollama-watchtower")).unwrap(), b"new");
        assert_eq!(std::fs::read(bundle.join("Contents/Info.plist")).unwrap(), b"plist");
        assert!(!bundle.join("Contents/stale").exists());
        assert!(old_bundle(&bundle).join("Contents/stale").exists());

        // .app の入っていないアーカイブでは、今の .app に手を付けない
        assert!(replace_bundle(&bundle, &tgz(&[("ollama-watchtower", b"loose")]), "x.tar.gz").is_err());
        assert_eq!(std::fs::read(bundle.join("Contents/MacOS/ollama-watchtower")).unwrap(), b"new");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn swaps_the_file_and_keeps_the_old_one() {
        let dir = std::env::temp_dir().join(format!("owt-update-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("app.exe");
        std::fs::write(&exe, b"old").unwrap();
        replace(&exe, b"new").unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"new");
        assert_eq!(std::fs::read(exe.with_extension("old")).unwrap(), b"old");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
