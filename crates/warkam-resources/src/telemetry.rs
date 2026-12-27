//! Real cross-platform safe-Rust hardware telemetry (CPU, RAM, GPU/VRAM via nvidia-smi, disk, NPU probe).

use chrono::Utc;
use std::path::Path;
use std::process::Command;
use warkam_core::{ResourceProfile, ResourceSnapshot};

#[derive(Debug, Clone, Default)]
pub struct HardwareTelemetryCollector;

impl HardwareTelemetryCollector {
    pub fn new() -> Self {
        Self
    }

    /// Collects live telemetry without unsafe code. Falls back cleanly with honest source labels.
    pub fn collect(&self, workspace_path: &Path) -> ResourceSnapshot {
        let cpu_cores_logical = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1);

        let (total_ram_mb, free_ram_mb, cpu_usage_pct, ram_source) = probe_memory_and_cpu();
        let (gpu_name, total_vram_mb, free_vram_mb, temperature_c) = probe_nvidia_gpu();
        let (npu_detected, npu_details) = probe_npu();
        let disk_free_mb = probe_disk_free_mb(workspace_path);
        let thermal_throttling = temperature_c.is_some_and(|t| t >= 87.0);

        let profile = classify_profile(total_ram_mb, free_ram_mb, free_vram_mb, thermal_throttling);

        let telemetry_source = if gpu_name.is_some() {
            format!("{ram_source}+nvidia-smi")
        } else {
            ram_source
        };

        ResourceSnapshot {
            captured_at: Utc::now(),
            cpu_cores_logical,
            cpu_usage_pct,
            total_ram_mb,
            free_ram_mb,
            gpu_name,
            total_vram_mb,
            free_vram_mb,
            npu_detected,
            npu_details,
            disk_free_mb,
            battery_pct: None,
            temperature_c,
            thermal_throttling,
            network_available: false, // Verified lazily by explicit network checks; default offline-safe.
            profile,
            telemetry_source,
        }
    }

    /// Constructs a synthetic constrained snapshot for deterministic testing and simulation.
    pub fn synthetic_snapshot(
        free_ram_mb: u64,
        free_vram_mb: Option<u64>,
        thermal_throttling: bool,
    ) -> ResourceSnapshot {
        let total_ram_mb = 16_000;
        let profile = classify_profile(total_ram_mb, free_ram_mb, free_vram_mb, thermal_throttling);
        ResourceSnapshot {
            captured_at: Utc::now(),
            cpu_cores_logical: 8,
            cpu_usage_pct: Some(if free_ram_mb < 2048 { 91.0 } else { 32.0 }),
            total_ram_mb,
            free_ram_mb,
            gpu_name: free_vram_mb.map(|_| "Synthetic GPU".to_string()),
            total_vram_mb: free_vram_mb.map(|_| 6144),
            free_vram_mb,
            npu_detected: false,
            npu_details: Some("simulated-no-npu".to_string()),
            disk_free_mb: Some(40_000),
            battery_pct: Some(if free_ram_mb < 2048 { 18.0 } else { 85.0 }),
            temperature_c: Some(if thermal_throttling { 91.0 } else { 54.0 }),
            thermal_throttling,
            network_available: false,
            profile,
            telemetry_source: "synthetic-simulation".to_string(),
        }
    }
}

pub fn classify_profile(
    total_ram_mb: u64,
    free_ram_mb: u64,
    free_vram_mb: Option<u64>,
    thermal_throttling: bool,
) -> ResourceProfile {
    if total_ram_mb == 0 && !thermal_throttling {
        return ResourceProfile::Constrained;
    }
    if thermal_throttling || free_ram_mb < 1536 {
        return ResourceProfile::Critical;
    }
    if free_ram_mb < 4096 || free_vram_mb.is_some_and(|v| v < 2048) {
        return ResourceProfile::Constrained;
    }
    if free_ram_mb >= 10_240 && free_vram_mb.is_some_and(|v| v >= 6000) {
        return ResourceProfile::HighCapacity;
    }
    ResourceProfile::Balanced
}

#[cfg(target_os = "windows")]
fn probe_memory_and_cpu() -> (u64, u64, Option<f32>, String) {
    let script = "$os = Get-CimInstance Win32_OperatingSystem; $cpu = (Get-CimInstance Win32_Processor | Measure-Object -Property LoadPercentage -Average).Average; \"$($os.TotalVisibleMemorySize)|$($os.FreePhysicalMemory)|$cpu\"";
    if let Ok(output) = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .output()
    {
        if output.status.success() {
            let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
            let parts: Vec<&str> = text.split('|').collect();
            if parts.len() >= 2 {
                let total_kb = parts[0].trim().parse::<u64>().unwrap_or(0);
                let free_kb = parts[1].trim().parse::<u64>().unwrap_or(0);
                let cpu = parts.get(2).and_then(|s| s.trim().parse::<f32>().ok());
                if total_kb > 0 {
                    return (
                        total_kb / 1024,
                        free_kb / 1024,
                        cpu,
                        "windows-cim".to_string(),
                    );
                }
            }
        }
    }
    (0, 0, None, "unavailable".to_string())
}

#[cfg(any(target_os = "linux", target_os = "android"))]
fn probe_memory_and_cpu() -> (u64, u64, Option<f32>, String) {
    if let Ok(content) = std::fs::read_to_string("/proc/meminfo") {
        let mut total_kb = 0u64;
        let mut avail_kb = 0u64;
        for line in content.lines() {
            if let Some(rest) = line.strip_prefix("MemTotal:") {
                total_kb = rest
                    .split_whitespace()
                    .next()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0);
            } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
                avail_kb = rest
                    .split_whitespace()
                    .next()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0);
            }
        }
        if total_kb > 0 {
            let source = if cfg!(target_os = "android") {
                "android-proc-meminfo"
            } else {
                "linux-proc-meminfo"
            };
            return (total_kb / 1024, avail_kb / 1024, None, source.to_string());
        }
    }
    (0, 0, None, "unavailable".to_string())
}

#[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "android")))]
fn probe_memory_and_cpu() -> (u64, u64, Option<f32>, String) {
    (0, 0, None, "unsupported-os-probe".to_string())
}

fn probe_nvidia_gpu() -> (Option<String>, Option<u64>, Option<u64>, Option<f32>) {
    let output = Command::new("nvidia-smi")
        .args([
            "--query-gpu=name,memory.total,memory.free,temperature.gpu",
            "--format=csv,noheader,nounits",
        ])
        .output();
    if let Ok(out) = output {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            if let Some(first_line) = text.lines().next() {
                let parts: Vec<&str> = first_line.split(',').map(str::trim).collect();
                if parts.len() >= 3 {
                    let name = Some(parts[0].to_string());
                    let total = parts[1].parse::<u64>().ok();
                    let free = parts[2].parse::<u64>().ok();
                    let temp = parts.get(3).and_then(|v| v.parse::<f32>().ok());
                    return (name, total, free, temp);
                }
            }
        }
    }
    (None, None, None, None)
}

fn probe_npu() -> (bool, Option<String>) {
    #[cfg(target_os = "linux")]
    {
        if Path::new("/dev/accel").exists() {
            return (
                true,
                Some("linux /dev/accel device node present".to_string()),
            );
        }
        (false, Some("no /dev/accel NPU node detected".to_string()))
    }
    #[cfg(not(target_os = "linux"))]
    {
        (
            false,
            Some("NPU probe unavailable on this platform".to_string()),
        )
    }
}

#[cfg(target_os = "windows")]
fn probe_disk_free_mb(path: &Path) -> Option<u64> {
    let drive = path
        .to_string_lossy()
        .chars()
        .next()
        .filter(|c| c.is_ascii_alphabetic())
        .unwrap_or('C');
    let cmd = format!("(Get-PSDrive -Name '{drive}' -ErrorAction SilentlyContinue).Free");
    let out = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &cmd])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let bytes = String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse::<u64>()
        .ok()?;
    Some(bytes / (1024 * 1024))
}

#[cfg(not(target_os = "windows"))]
fn probe_disk_free_mb(_path: &Path) -> Option<u64> {
    None
}
