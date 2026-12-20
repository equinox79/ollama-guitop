//! GPU の使用率・VRAM・温度・電力。
//! NVIDIA は NVML、Linux の AMD は sysfs、macOS は ioreg から読む。どれも無ければ None。

#[derive(Clone, Debug, Default)]
pub struct GpuStat {
    pub name: String,
    pub util: f32,
    pub vram_used: u64,
    /// 0 は「専用 VRAM の量が分からない」
    pub vram_total: u64,
    pub temp: Option<u32>,
    pub power_w: Option<f32>,
}

pub struct Gpu {
    #[cfg(any(windows, target_os = "linux"))]
    nvml: Option<nvml_wrapper::Nvml>,
}

impl Gpu {
    pub fn new() -> Self {
        Self {
            #[cfg(any(windows, target_os = "linux"))]
            nvml: nvml_wrapper::Nvml::init().ok(),
        }
    }

    pub fn sample(&self) -> Option<GpuStat> {
        #[cfg(any(windows, target_os = "linux"))]
        if let Some(s) = self.sample_nvml() {
            return Some(s);
        }
        #[cfg(target_os = "linux")]
        return sample_amd();
        #[cfg(target_os = "macos")]
        return sample_macos();
        #[allow(unreachable_code)]
        None
    }

    #[cfg(any(windows, target_os = "linux"))]
    fn sample_nvml(&self) -> Option<GpuStat> {
        use nvml_wrapper::enum_wrappers::device::TemperatureSensor;
        let dev = self.nvml.as_ref()?.device_by_index(0).ok()?;
        let mem = dev.memory_info().ok()?;
        let name = dev.name().unwrap_or_else(|_| "NVIDIA GPU".into());
        Some(GpuStat {
            name: name.trim_start_matches("NVIDIA ").trim_start_matches("GeForce ").to_string(),
            util: dev.utilization_rates().map(|u| u.gpu as f32).unwrap_or(0.),
            vram_used: mem.used,
            vram_total: mem.total,
            temp: dev.temperature(TemperatureSensor::Gpu).ok(),
            power_w: dev.power_usage().ok().map(|mw| mw as f32 / 1000.),
        })
    }
}

#[cfg(target_os = "linux")]
fn sample_amd() -> Option<GpuStat> {
    let read = |p: std::path::PathBuf| std::fs::read_to_string(p).ok()?.trim().parse::<u64>().ok();
    for card in std::fs::read_dir("/sys/class/drm").ok()?.flatten() {
        let dev = card.path().join("device");
        let Some(util) = read(dev.join("gpu_busy_percent")) else { continue };
        let hwmon = std::fs::read_dir(dev.join("hwmon")).ok().and_then(|mut d| d.next()?.ok()).map(|e| e.path());
        return Some(GpuStat {
            name: "AMD GPU".into(),
            util: util as f32,
            vram_used: read(dev.join("mem_info_vram_used")).unwrap_or(0),
            vram_total: read(dev.join("mem_info_vram_total")).unwrap_or(0),
            temp: hwmon.as_ref().and_then(|h| read(h.join("temp1_input"))).map(|t| (t / 1000) as u32),
            power_w: hwmon.as_ref().and_then(|h| read(h.join("power1_average"))).map(|p| p as f32 / 1e6),
        });
    }
    None
}

/// Apple Silicon はユニファイドメモリなので、VRAM の総量は出さない
#[cfg(target_os = "macos")]
fn sample_macos() -> Option<GpuStat> {
    let out = std::process::Command::new("ioreg").args(["-r", "-d", "1", "-c", "IOAccelerator"]).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let value = |key: &str| -> Option<u64> {
        let rest = &text[text.find(&format!("\"{key}\"="))? + key.len() + 3..];
        rest.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()
    };
    Some(GpuStat {
        name: "Apple GPU".into(),
        util: value("Device Utilization %")? as f32,
        vram_used: value("In use system memory").unwrap_or(0),
        ..Default::default()
    })
}
