//! 1 秒ごとの計測。専用スレッドで集めて、画面側へチャネルで送る

use std::time::{Duration, Instant};

use futures::channel::mpsc::{UnboundedReceiver, unbounded};
use sysinfo::{Components, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

use crate::gpu::{Gpu, GpuStat};
use crate::gpu_procs::GpuProcs;
use crate::ollama::{Client, Loading, Model, Runner};

pub const INTERVAL: Duration = Duration::from_secs(1);

#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub cpu: f32,
    pub cpu_name: String,
    pub cpu_temp: Option<f32>,
    pub mem_used: u64,
    pub mem_total: u64,
    /// Ollama のプロセス（サーバーと実行プロセス）が使っているメモリ
    pub mem_ollama: u64,
    pub gpu: Option<GpuStat>,
    pub host: String,
    /// None はサーバーに接続できない
    pub models: Option<Vec<Model>>,
    /// 実行プロセスがモデルを読み込んでいる最中
    pub loading: Option<Loading>,
    /// モデルを取得（pull）している最中。同じマシンのときだけ分かる
    pub pulling: bool,
}

pub fn start() -> UnboundedReceiver<Snapshot> {
    let (tx, rx) = unbounded();
    std::thread::spawn(move || {
        let (Ok(mut sys), Ok(mut components)) = (System::new(), Components::new_with_refreshed_list()) else {
            eprintln!("{}", crate::i18n::tr("このOSではシステム情報を取得できません", "System information is not available on this OS"));
            return;
        };
        let gpu = Gpu::new();
        let mut gpu_procs = GpuProcs::new();
        let mut ollama = Client::new();
        sys.refresh_cpu_all();
        let cpu_name = short_cpu_name(sys.cpus().first().map(|c| c.brand()).unwrap_or(""));
        let me = sysinfo::get_current_pid().ok();
        loop {
            let started = Instant::now();
            sys.refresh_cpu_usage();
            sys.refresh_memory();
            sys.refresh_processes_specifics(
                ProcessesToUpdate::All,
                true,
                ProcessRefreshKind::nothing().with_memory().with_cmd(UpdateKind::OnlyIfNotSet).without_tasks(),
            );
            components.refresh(false);

            let gpu_memory = gpu_procs.sample();
            let mut mem_ollama = 0;
            let mut runners = Vec::new();
            for (pid, p) in sys.processes() {
                let name = p.name().to_string_lossy().to_lowercase();
                // 自分の名前も "ollama" で始まるので除く
                if Some(*pid) == me || name.starts_with("ollama-watch") {
                    continue;
                }
                // llama-server は他のアプリも使うので、Ollama が起動したものだけを数える
                let parent = p.parent().and_then(|id| sys.process(id)).map(|p| p.name().to_string_lossy().to_lowercase());
                if is_ollama(&name, parent.as_deref()) {
                    mem_ollama += p.memory();
                    let args: Vec<String> = p.cmd().iter().map(|a| a.to_string_lossy().into_owned()).collect();
                    runners.extend(Runner::from_args(&args).map(|r| Runner {
                        ram: p.memory(),
                        secs: p.run_time(),
                        vram: gpu_memory.as_ref().map(|m| m.get(&pid.as_u32()).copied().unwrap_or(0)),
                        ..r
                    }));
                }
            }

            let snap = Snapshot {
                cpu: sys.global_cpu_usage(),
                cpu_name: cpu_name.clone(),
                cpu_temp: cpu_temp(&components),
                mem_used: sys.used_memory(),
                mem_total: sys.total_memory(),
                mem_ollama,
                gpu: gpu.sample(),
                host: ollama.base.split("://").nth(1).unwrap_or(&ollama.base).replace("127.0.0.1", "localhost"),
                models: ollama.models(&runners),
                loading: ollama.loading(&runners),
                pulling: ollama.pulling(),
            };
            if tx.unbounded_send(snap).is_err() {
                return;
            }
            std::thread::sleep(INTERVAL.saturating_sub(started.elapsed()));
        }
    });
    rx
}

fn is_ollama(name: &str, parent: Option<&str>) -> bool {
    name.starts_with("ollama") || (name.starts_with("llama-server") && parent.is_some_and(|p| p.starts_with("ollama")))
}

/// CPU の温度。取れない環境（Windows で管理者権限がないときなど）は None
fn cpu_temp(components: &Components) -> Option<f32> {
    components
        .iter()
        .filter(|c| {
            let l = c.label().to_lowercase();
            ["cpu", "tctl", "tdie", "package", "k10temp", "coretemp"].iter().any(|k| l.contains(k))
        })
        .filter_map(|c| c.temperature())
        .filter(|t| t.is_finite() && *t > 0.)
        .reduce(f32::max)
}

/// "AMD Ryzen 9 5900X 12-Core Processor" → "Ryzen 9 5900X"
pub fn short_cpu_name(brand: &str) -> String {
    let mut s = brand.replace("(R)", "").replace("(TM)", "");
    for cut in [" @", " CPU", " with ", " w/ ", " Processor"] {
        if let Some(i) = s.find(cut) {
            s.truncate(i);
        }
    }
    s.split_whitespace()
        .filter(|w| !matches!(*w, "AMD" | "Intel" | "Core") && !w.ends_with("-Core") && !w.ends_with("th") && *w != "Gen")
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::{is_ollama, short_cpu_name};

    #[test]
    fn only_ollama_runners() {
        assert!(is_ollama("ollama.exe", None));
        assert!(is_ollama("llama-server.exe", Some("ollama.exe")));
        assert!(!is_ollama("llama-server.exe", Some("mimir-wand.exe")));
        assert!(!is_ollama("llama-server.exe", None));
    }

    #[test]
    fn cpu_names() {
        assert_eq!(short_cpu_name("AMD Ryzen 9 5900X 12-Core Processor"), "Ryzen 9 5900X");
        assert_eq!(short_cpu_name("13th Gen Intel(R) Core(TM) i7-13700K"), "i7-13700K");
        assert_eq!(short_cpu_name("Apple M3 Pro"), "Apple M3 Pro");
    }
}
