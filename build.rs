fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    // Windows の exe にアイコンを埋め込む
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.compile().expect("アイコンを埋め込めません");
    }
}
