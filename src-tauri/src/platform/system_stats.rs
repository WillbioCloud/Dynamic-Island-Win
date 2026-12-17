use serde::Serialize;
use std::sync::Mutex;
use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;

#[derive(Debug, Clone, Serialize)]
pub struct SystemStats {
    pub cpu_percent: f32,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    pub ram_percent: f32,
}

#[derive(Default)]
struct CpuSample {
    idle: u64,
    kernel: u64,
    user: u64,
}

pub struct SystemStatsState {
    prev_cpu: Mutex<CpuSample>,
}

impl SystemStatsState {
    pub fn new() -> Self {
        Self {
            prev_cpu: Mutex::new(CpuSample::default()),
        }
    }

    pub fn read_now(&self) -> SystemStats {
        let cpu_percent = self.sample_cpu();
        let (ram_used_gb, ram_total_gb, ram_percent) = sample_ram();
        SystemStats {
            cpu_percent,
            ram_used_gb,
            ram_total_gb,
            ram_percent,
        }
    }

    fn sample_cpu(&self) -> f32 {
        let mut idle = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();

        unsafe {
            if GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).is_err() {
                return 0.0;
            }
        }

        let cur_idle = ft_to_u64(idle);
        let cur_kernel = ft_to_u64(kernel);
        let cur_user = ft_to_u64(user);

        let mut prev = self.prev_cpu.lock().unwrap();
        let delta_idle = cur_idle.saturating_sub(prev.idle);
        let delta_total = cur_kernel
            .saturating_sub(prev.kernel)
            .saturating_add(cur_user.saturating_sub(prev.user));

        prev.idle = cur_idle;
        prev.kernel = cur_kernel;
        prev.user = cur_user;

        if delta_total == 0 {
            return 0.0;
        }

        let busy = delta_total.saturating_sub(delta_idle);
        ((busy as f64 / delta_total as f64) * 100.0).clamp(0.0, 100.0) as f32
    }
}

fn ft_to_u64(ft: FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
}

fn sample_ram() -> (f32, f32, f32) {
    let mut mem = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };

    unsafe {
        if GlobalMemoryStatusEx(&mut mem).is_err() {
            return (0.0, 0.0, 0.0);
        }
    }

    let total_gb = mem.ullTotalPhys as f64 / (1024.0 * 1024.0 * 1024.0);
    let avail_gb = mem.ullAvailPhys as f64 / (1024.0 * 1024.0 * 1024.0);
    let used_gb = (total_gb - avail_gb).max(0.0);
    let percent = mem.dwMemoryLoad as f32;

    (used_gb as f32, total_gb as f32, percent)
}
