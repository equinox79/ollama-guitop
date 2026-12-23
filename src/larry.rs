//! ラリーモード: いまの状態を 1 つ選んで、Larry の絵と言葉にする

use crate::i18n::tr;
use std::sync::{Arc, LazyLock};

use gpui::{Image, ImageFormat};

use crate::ollama::Activity;
use crate::sampler::Snapshot;

/// これ以上の GPU / CPU の温度は「熱い」
const GPU_HOT: u32 = 80;
const CPU_HOT: f32 = 90.;
/// これ以上の使用率は「メモリが残りわずか」
const RAM_FULL: f64 = 0.90;
const VRAM_FULL: f64 = 0.95;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pose {
    Offline,
    Hot,
    Memory,
    Loading,
    Generating,
    Pulling,
    Unloading,
    Watching,
    Idle,
}

/// 複数が当てはまるときは、上のものほど優先する。unloaded はモデルが解放された直後
pub fn choose(s: &Snapshot, unloaded: bool) -> (Pose, String) {
    let Some(models) = &s.models else {
        let text = if s.host.is_empty() { tr("接続中…", "Connecting…") } else { tr("Ollama に接続できません", "Can't reach Ollama") };
        return (Pose::Offline, text.into());
    };
    let gpu = s.gpu.as_ref();
    if let Some(t) = gpu.and_then(|g| g.temp).filter(|t| *t >= GPU_HOT) {
        return (Pose::Hot, trf!("GPU が熱い ({t}°C)", "GPU is hot ({t}°C)"));
    }
    if let Some(t) = s.cpu_temp.filter(|t| *t >= CPU_HOT) {
        return (Pose::Hot, trf!("CPU が熱い ({t:.0}°C)", "CPU is hot ({t:.0}°C)"));
    }
    let share = |used: u64, total: u64| if total == 0 { 0. } else { used as f64 / total as f64 };
    let vram = gpu.map_or(0., |g| share(g.vram_used, g.vram_total));
    let ram = share(s.mem_used, s.mem_total);
    if vram >= VRAM_FULL {
        return (Pose::Memory, trf!("VRAM が残りわずか ({:.0}%)", "VRAM almost full ({:.0}%)", vram * 100.));
    }
    if ram >= RAM_FULL {
        return (Pose::Memory, trf!("メモリが残りわずか ({:.0}%)", "Memory almost full ({:.0}%)", ram * 100.));
    }
    if s.loading.is_some() {
        return (Pose::Loading, tr("モデルを読み込み中", "Loading a model").into());
    }
    if let Some(rate) = models.iter().find_map(|m| match m.activity {
        Activity::Busy(rate) => Some(rate),
        _ => None,
    }) {
        let text = rate.map_or_else(|| tr("処理中", "Working").into(), |r| trf!("生成中 ({r:.0} tok/s)", "Generating ({r:.0} tok/s)"));
        return (Pose::Generating, text);
    }
    if s.pulling {
        return (Pose::Pulling, tr("モデルを取得中", "Pulling a model").into());
    }
    if unloaded {
        return (Pose::Unloading, tr("モデルを解放しました", "Model unloaded").into());
    }
    if models.is_empty() {
        return (Pose::Idle, tr("ひと休み (モデルなし)", "Resting (no models)").into());
    }
    let text = match gpu {
        Some(_) if vram > 0. => trf!("監視中 (VRAM {:.0}%)", "Watching (VRAM {:.0}%)", vram * 100.),
        _ => tr("監視中", "Watching").into(),
    };
    (Pose::Watching, text)
}

macro_rules! png {
    ($file:expr) => {{
        static IMAGE: LazyLock<Arc<Image>> = LazyLock::new(|| {
            Arc::new(Image::from_bytes(ImageFormat::Png, include_bytes!(concat!("../assets/larry/", $file)).to_vec()))
        });
        IMAGE.clone()
    }};
}

/// 暗い画面には、紙の白を落とした版を使う
macro_rules! art {
    ($name:literal, $dark:ident) => {
        if $dark { png!(concat!($name, "-dark.png")) } else { png!(concat!($name, ".png")) }
    };
}

impl Pose {
    pub fn image(self, dark: bool) -> Arc<Image> {
        match self {
            Self::Offline => art!("offline", dark),
            Self::Hot => art!("hot", dark),
            Self::Memory => art!("memory", dark),
            Self::Loading => art!("loading", dark),
            Self::Generating => art!("generating", dark),
            Self::Pulling => art!("pulling", dark),
            Self::Unloading => art!("unloading", dark),
            Self::Watching => art!("watching", dark),
            Self::Idle => art!("idle", dark),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gpu::GpuStat;
    use crate::ollama::Model;

    fn model(activity: Activity) -> Model {
        Model { name: "m".into(), size: 1, size_vram: 1, context: None, expires_in: None, activity, measured: None }
    }

    fn snap(models: Vec<Model>) -> Snapshot {
        Snapshot { host: "localhost".into(), mem_used: 10, mem_total: 100, models: Some(models), ..Default::default() }
    }

    #[test]
    fn picks_one_state_by_priority() {
        let pose = |s: &Snapshot, unloaded| choose(s, unloaded).0;
        assert_eq!(pose(&Snapshot::default(), false), Pose::Offline);
        assert_eq!(pose(&snap(vec![]), false), Pose::Idle);
        assert_eq!(pose(&snap(vec![]), true), Pose::Unloading);
        assert_eq!(pose(&snap(vec![model(Activity::Idle)]), false), Pose::Watching);

        let mut s = snap(vec![model(Activity::Busy(Some(80.)))]);
        s.pulling = true;
        assert_eq!(pose(&s, true), Pose::Generating);
        s.loading = Some(crate::ollama::Loading { name: None, secs: 0 });
        assert_eq!(pose(&s, true), Pose::Loading);
        s.mem_used = 95;
        assert_eq!(pose(&s, true), Pose::Memory);
        s.gpu = Some(GpuStat { name: "g".into(), util: 0., vram_used: 0, vram_total: 8, temp: Some(85), power_w: None });
        assert_eq!(pose(&s, true), Pose::Hot);
    }
}
