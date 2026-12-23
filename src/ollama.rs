//! Ollama の状態。モデル一覧は /api/ps、生成中かどうかと tok/s は
//! モデルごとの llama-server が持つ /slots から取る（同じマシンで動いているときだけ）。

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use serde::Deserialize;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Activity {
    /// 実行プロセスが見えないので分からない
    Loaded,
    Idle,
    /// tok/s はまだ測れないとき（プロンプト処理中など）は None
    Busy(Option<f32>),
}

#[derive(Clone, Debug)]
pub struct Model {
    pub name: String,
    pub size: u64,
    pub size_vram: u64,
    pub context: Option<u64>,
    /// 解放までの秒数
    pub expires_in: Option<i64>,
    pub activity: Activity,
    /// 実行プロセスを測った値。測れないときは None
    pub measured: Option<Memory>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Memory {
    pub vram: u64,
    pub ram: u64,
}

impl Model {
    /// 表示するメモリ量。実測できなければ Ollama の報告値
    pub fn memory(&self) -> Memory {
        self.measured.unwrap_or(Memory { vram: self.size_vram, ram: self.size.saturating_sub(self.size_vram) })
    }
}

/// ローカルで動いている llama-server（コマンドラインから分かる分）
#[derive(Clone, Debug)]
pub struct Runner {
    /// --model に渡されたファイル名（sha256-…）
    pub blob: String,
    pub port: u16,
    pub ram: u64,
    /// GPU 専用メモリ。この環境で測れなければ None
    pub vram: Option<u64>,
    /// 起動してからの秒数
    pub secs: u64,
}

/// 読み込んでいる最中のモデル
#[derive(Clone, Debug, PartialEq)]
pub struct Loading {
    /// どのモデルか分からないときは None
    pub name: Option<String>,
    /// 実行プロセスが起動してからの秒数
    pub secs: u64,
}

impl Runner {
    pub fn from_args(args: &[String]) -> Option<Self> {
        let after = |flag: &str| args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1));
        Some(Self { blob: file_name(after("--model")?).to_string(), port: after("--port")?.parse().ok()?, ram: 0, vram: None, secs: 0 })
    }
}

fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// OLLAMA_HOST を接続先の URL にする。待ち受け用の 0.0.0.0 は自分自身に読み替える
pub fn base_url(env: Option<&str>) -> String {
    let raw = env.map(str::trim).filter(|s| !s.is_empty()).unwrap_or("127.0.0.1:11434");
    let (scheme, rest) = raw.split_once("://").unwrap_or(("http", raw));
    let rest = rest.trim_end_matches('/');
    let (host, port) = match rest.rsplit_once(':') {
        Some((h, p)) if p.parse::<u16>().is_ok() => (h, p),
        _ => (rest, "11434"),
    };
    let host = match host {
        "" | "0.0.0.0" | "[::]" => "127.0.0.1",
        h => h,
    };
    format!("{scheme}://{host}:{port}")
}

fn models_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("OLLAMA_MODELS").filter(|d| !d.is_empty()) {
        return Some(dir.into());
    }
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })?;
    Some(Path::new(&home).join(".ollama").join("models"))
}

/// 中断した取得の残りは数えないように、直近に書き込まれたものだけを見る
fn writing_partial(blobs: &Path, now: SystemTime) -> bool {
    let Ok(entries) = std::fs::read_dir(blobs) else { return false };
    entries.flatten().filter(|e| e.file_name().to_string_lossy().contains("-partial")).any(|e| {
        let modified = std::fs::metadata(e.path()).and_then(|m| m.modified());
        modified.is_ok_and(|t| now.duration_since(t).map_or(true, |age| age < Duration::from_secs(10)))
    })
}

#[derive(Deserialize)]
struct Ps {
    #[serde(default)]
    models: Vec<PsModel>,
}

#[derive(Deserialize)]
struct PsModel {
    name: String,
    size: u64,
    #[serde(default)]
    size_vram: u64,
    context_length: Option<u64>,
    expires_at: Option<String>,
}

#[derive(Deserialize)]
struct Slot {
    #[serde(default)]
    is_processing: bool,
    #[serde(default)]
    id_task: i64,
    #[serde(default)]
    next_token: Vec<NextToken>,
}

#[derive(Deserialize)]
struct NextToken {
    #[serde(default)]
    n_decoded: u64,
}

/// モデルをメモリから降ろす（ファイルは残る）。embedding のモデルもこの呼び方でよい。
/// 生成中のモデルは、その要求が終わってから降りる
pub fn unload(model: &str) -> Result<(), String> {
    let base = base_url(std::env::var("OLLAMA_HOST").ok().as_deref());
    ureq::post(&format!("{base}/api/generate"))
        .timeout(Duration::from_secs(30))
        .send_json(serde_json::json!({ "model": model, "keep_alive": 0 }))
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[derive(Deserialize)]
struct Tags {
    #[serde(default)]
    models: Vec<Tag>,
}

#[derive(Deserialize)]
struct Tag {
    name: String,
}

pub struct Client {
    pub base: String,
    agent: ureq::Agent,
    /// モデル名 → そのモデルが使う blob ファイル名
    blobs: HashMap<String, Vec<String>>,
    /// ポートごとの前回の (時刻, タスク番号, 生成済みトークン数)
    last: HashMap<u16, (Instant, i64, u64)>,
    /// 一度でも準備ができた実行プロセスのポート
    ready: HashSet<u16>,
    /// 最後に取れたモデルの一覧
    listed: Vec<Model>,
}

impl Client {
    pub fn new() -> Self {
        Self {
            base: base_url(std::env::var("OLLAMA_HOST").ok().as_deref()),
            agent: ureq::AgentBuilder::new().timeout(Duration::from_millis(900)).build(),
            blobs: HashMap::new(),
            last: HashMap::new(),
            ready: HashSet::new(),
            listed: Vec::new(),
        }
    }

    /// サーバーに届かなければ None。
    /// 実行プロセスがある間は、応答が遅いだけとみなして前回の一覧を返す
    pub fn models(&mut self, runners: &[Runner]) -> Option<Vec<Model>> {
        match self.fetch(runners) {
            Some(models) => self.listed = models,
            None if runners.is_empty() => return None,
            None => {}
        }
        Some(self.listed.clone())
    }

    fn fetch(&mut self, runners: &[Runner]) -> Option<Vec<Model>> {
        let ps: Ps = self.agent.get(&format!("{}/api/ps", self.base)).call().ok()?.into_json().ok()?;
        let now = chrono::Utc::now();
        let mut out = Vec::with_capacity(ps.models.len());
        for m in ps.models {
            let runner = if runners.is_empty() {
                None
            } else {
                let blobs = self.blobs_of(&m.name);
                runners.iter().find(|r| blobs.contains(&r.blob)).cloned()
            };
            let measured = runner.as_ref().and_then(|r| Some(Memory { vram: r.vram?, ram: r.ram }));
            let activity = runner.map(|r| self.activity(r.port)).unwrap_or(Activity::Loaded);
            let expires_in = m
                .expires_at
                .as_deref()
                .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
                .map(|t| (t.with_timezone(&chrono::Utc) - now).num_seconds());
            out.push(Model { name: m.name, size: m.size, size_vram: m.size_vram, context: m.context_length, expires_in, activity, measured });
        }
        // /api/ps の順は使うたびに変わるので、カードが入れ替わらないように名前順にする
        out.sort_by(|a, b| a.name.cmp(&b.name));
        Some(out)
    }

    /// 読み込み中の実行プロセスは、/health に 503 を返す。
    /// 起動した直後は応答もしないので、一度も準備ができていなければ読み込み中とみなす
    pub fn loading(&mut self, runners: &[Runner]) -> Option<Loading> {
        self.ready.retain(|port| runners.iter().any(|r| r.port == *port));
        let mut found = None;
        for r in runners {
            match self.agent.get(&format!("http://127.0.0.1:{}/health", r.port)).call() {
                Err(ureq::Error::Status(503, _)) => {}
                Err(ureq::Error::Transport(_)) if !self.ready.contains(&r.port) => {}
                Err(ureq::Error::Transport(_)) => continue,
                _ => {
                    self.ready.insert(r.port);
                    continue;
                }
            }
            found.get_or_insert(r);
        }
        let r = found?;
        Some(Loading { name: self.name_of(&r.blob), secs: r.secs })
    }

    /// 取得済みのモデルから、この blob を使うものを探す
    fn name_of(&mut self, blob: &str) -> Option<String> {
        let tags: Tags = self.agent.get(&format!("{}/api/tags", self.base)).call().ok()?.into_json().ok()?;
        tags.models.into_iter().map(|t| t.name).find(|name| self.blobs_of(name).iter().any(|b| b == blob))
    }

    /// 取得中かどうかは API では分からないので、モデル置き場の書きかけのファイルを見る
    pub fn pulling(&self) -> bool {
        let local = self.base.contains("//127.0.0.1:") || self.base.contains("//localhost:");
        local && models_dir().is_some_and(|d| writing_partial(&d.join("blobs"), SystemTime::now()))
    }

    fn blobs_of(&mut self, model: &str) -> Vec<String> {
        if let Some(b) = self.blobs.get(model) {
            return b.clone();
        }
        let reply: Option<serde_json::Value> = self
            .agent
            .post(&format!("{}/api/show", self.base))
            .send_json(serde_json::json!({ "model": model }))
            .ok()
            .and_then(|r| r.into_json().ok());
        let Some(file) = reply.as_ref().and_then(|v| v["modelfile"].as_str()) else { return Vec::new() };
        let blobs: Vec<String> =
            file.lines().filter_map(|l| l.strip_prefix("FROM ")).map(|p| file_name(p.trim()).to_string()).collect();
        self.blobs.insert(model.to_string(), blobs.clone());
        blobs
    }

    fn activity(&mut self, port: u16) -> Activity {
        let slots: Option<Vec<Slot>> = self
            .agent
            .get(&format!("http://127.0.0.1:{port}/slots"))
            .call()
            .ok()
            .and_then(|r| r.into_json().ok());
        let Some(slots) = slots else { return Activity::Loaded };
        let Some(busy) = slots.iter().find(|s| s.is_processing) else {
            self.last.remove(&port);
            return Activity::Idle;
        };
        let decoded = slots.iter().filter(|s| s.is_processing).flat_map(|s| &s.next_token).map(|t| t.n_decoded).sum();
        let now = Instant::now();
        let rate = match self.last.insert(port, (now, busy.id_task, decoded)) {
            Some((at, task, before)) if task == busy.id_task && decoded > before => {
                Some((decoded - before) as f32 / now.duration_since(at).as_secs_f32())
            }
            _ => None,
        };
        Activity::Busy(rate)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_forms() {
        assert_eq!(base_url(None), "http://127.0.0.1:11434");
        assert_eq!(base_url(Some("0.0.0.0")), "http://127.0.0.1:11434");
        assert_eq!(base_url(Some("0.0.0.0:8080")), "http://127.0.0.1:8080");
        assert_eq!(base_url(Some("https://example.test/")), "https://example.test:11434");
        assert_eq!(base_url(Some(":9000")), "http://127.0.0.1:9000");
    }

    #[test]
    fn only_fresh_partial_files_count() {
        let dir = std::env::temp_dir().join(format!("ollama-watchtower-partial-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("sha256-abc"), "x").unwrap();
        assert!(!writing_partial(&dir, SystemTime::now()));
        std::fs::write(dir.join("sha256-def-partial-0"), "x").unwrap();
        assert!(writing_partial(&dir, SystemTime::now()));
        assert!(!writing_partial(&dir, SystemTime::now() + Duration::from_secs(60)));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn runner_from_command_line() {
        let args: Vec<String> =
            ["llama-server", "--model", r"D:\m\blobs\sha256-abc", "--port", "57567"].map(String::from).to_vec();
        let r = Runner::from_args(&args).unwrap();
        assert_eq!((r.blob.as_str(), r.port), ("sha256-abc", 57567));
        assert!(Runner::from_args(&args[..3]).is_none());
    }

    fn runner(port: u16) -> Runner {
        Runner { blob: "sha256-abc".into(), port, ram: 0, vram: None, secs: 7 }
    }

    /// 何も待ち受けていないポート
    fn closed_port() -> u16 {
        std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
    }

    #[test]
    fn slow_server_is_not_offline_while_a_runner_exists() {
        let mut c = Client::new();
        c.base = format!("http://127.0.0.1:{}", closed_port());
        assert!(c.models(&[]).is_none());
        assert!(c.models(&[runner(1)]).is_some_and(|m| m.is_empty()));
    }

    #[test]
    fn silent_runner_is_loading_until_it_has_been_ready() {
        use std::io::{Read, Write};
        let mut c = Client::new();
        c.base = format!("http://127.0.0.1:{}", closed_port());
        // 応答しないうちは読み込み中
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let _ = stream.read(&mut [0; 1024]).unwrap();
            stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
        });
        assert_eq!(c.loading(&[runner(closed_port())]), Some(Loading { name: None, secs: 7 }));
        // 一度 200 を返した後は、応答がなくても読み込み中にしない
        assert_eq!(c.loading(&[runner(port)]), None);
        server.join().unwrap();
        assert_eq!(c.loading(&[runner(port)]), None);
    }
}
