//! プロセスごとの GPU 専用メモリの実測。
//! Windows は OS のパフォーマンスカウンター（WDDM では NVML がプロセス別の値を返さないため）、
//! Linux は NVML（NVIDIA のみ）。測れない環境は None。

use std::collections::HashMap;

#[cfg(windows)]
pub struct GpuProcs {
    /// (クエリ, カウンター)。開けなければ None
    handles: Option<(*mut core::ffi::c_void, *mut core::ffi::c_void)>,
}

#[cfg(windows)]
impl GpuProcs {
    pub fn new() -> Self {
        use windows_sys::Win32::System::Performance::{PdhAddEnglishCounterW, PdhOpenQueryW};
        let path: Vec<u16> = "\\GPU Process Memory(*)\\Dedicated Usage\0".encode_utf16().collect();
        let (mut query, mut counter) = (std::ptr::null_mut(), std::ptr::null_mut());
        // SAFETY: 出力先は有効な変数、path は NUL 終端。クエリはプロセスの終了まで使う
        let ok = unsafe {
            PdhOpenQueryW(std::ptr::null(), 0, &mut query) == 0
                && PdhAddEnglishCounterW(query, path.as_ptr(), 0, &mut counter) == 0
        };
        Self { handles: ok.then_some((query, counter)) }
    }

    /// PID → バイト数。載せていないプロセスは含まれない
    pub fn sample(&mut self) -> Option<HashMap<u32, u64>> {
        use windows_sys::Win32::System::Performance::{
            PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_LARGE, PDH_MORE_DATA, PdhCollectQueryData,
            PdhGetFormattedCounterArrayW,
        };
        let (query, counter) = self.handles?;
        let (mut bytes, mut count) = (0u32, 0u32);
        // SAFETY: 1 回目は必要な大きさを聞くだけ。2 回目はその大きさ以上で、8 バイト境界の領域を渡す。
        // 返る配列と名前の文字列は buffer の中を指し、buffer が生きている間だけ読む
        unsafe {
            if PdhCollectQueryData(query) != 0 {
                return None;
            }
            let status =
                PdhGetFormattedCounterArrayW(counter, PDH_FMT_LARGE, &mut bytes, &mut count, std::ptr::null_mut());
            if status != PDH_MORE_DATA {
                return None;
            }
            let mut buffer = vec![0u64; (bytes as usize).div_ceil(8)];
            let items = buffer.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
            if PdhGetFormattedCounterArrayW(counter, PDH_FMT_LARGE, &mut bytes, &mut count, items) != 0 {
                return None;
            }
            let mut out = HashMap::new();
            for item in std::slice::from_raw_parts(items, count as usize) {
                let len = (0..).take_while(|&i| *item.szName.add(i) != 0).count();
                let name = String::from_utf16_lossy(std::slice::from_raw_parts(item.szName, len));
                if let Some(pid) = pid_of(&name) {
                    let value = item.FmtValue.Anonymous.largeValue.max(0) as u64;
                    // 複数の GPU に載っていれば足す
                    *out.entry(pid).or_insert(0) += value;
                }
            }
            Some(out)
        }
    }
}

/// "pid_48172_luid_0x00000000_0x0000E1F3_phys_0" → 48172
#[cfg(any(windows, test))]
fn pid_of(instance: &str) -> Option<u32> {
    instance.strip_prefix("pid_")?.split('_').next()?.parse().ok()
}

#[cfg(target_os = "linux")]
pub struct GpuProcs {
    nvml: Option<nvml_wrapper::Nvml>,
}

#[cfg(target_os = "linux")]
impl GpuProcs {
    pub fn new() -> Self {
        Self { nvml: nvml_wrapper::Nvml::init().ok() }
    }

    pub fn sample(&mut self) -> Option<HashMap<u32, u64>> {
        use nvml_wrapper::enums::device::UsedGpuMemory;
        let nvml = self.nvml.as_ref()?;
        let mut out = HashMap::new();
        for i in 0..nvml.device_count().ok()? {
            let dev = nvml.device_by_index(i).ok()?;
            // CUDA は compute、Vulkan は graphics の一覧に出る。両方に出るプロセスは 1 回だけ数える
            let mut on_device = HashMap::new();
            let lists = [dev.running_compute_processes(), dev.running_graphics_processes()];
            for p in lists.into_iter().flatten().flatten() {
                if let UsedGpuMemory::Used(bytes) = p.used_gpu_memory {
                    on_device.insert(p.pid, bytes);
                }
            }
            for (pid, bytes) in on_device {
                *out.entry(pid).or_insert(0) += bytes;
            }
        }
        Some(out)
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
pub struct GpuProcs;

#[cfg(not(any(windows, target_os = "linux")))]
impl GpuProcs {
    pub fn new() -> Self {
        Self
    }

    pub fn sample(&mut self) -> Option<HashMap<u32, u64>> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::pid_of;

    #[test]
    fn instance_names() {
        assert_eq!(pid_of("pid_48172_luid_0x00000000_0x0000E1F3_phys_0"), Some(48172));
        assert_eq!(pid_of("_total"), None);
    }
}
