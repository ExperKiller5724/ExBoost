use serde::{Deserialize, Serialize};
use std::os::windows::process::CommandExt;
use std::process::Command;
use sysinfo::{Disks, System};

const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HardwareProfile {
    pub cpu_name: String,
    pub cpu_cores: usize,
    pub cpu_threads: usize,
    pub is_amd_x3d: bool,
    pub gpu_name: String,
    pub gpu_vendor: String, // NVIDIA | AMD | Intel | Unknown
    pub gpu_vram_gb: f32,
    pub supports_hags_well: bool,
    pub ram_total_gb: f32,
    pub ram_used_gb: f32,
    pub is_low_ram: bool,
    pub is_laptop: bool,
    pub primary_disk_type: String, // NVMe | SSD | HDD | Unknown
    pub os_name: String,
    pub host_name: String,
    pub uptime_hours: f32,
    pub cpu_usage: f32,
    pub disk_free_gb: f32,
    pub disk_total_gb: f32,
    pub tier_label: String,
}

impl Default for HardwareProfile {
    fn default() -> Self {
        Self {
            cpu_name: "Taranıyor...".into(),
            cpu_cores: 0,
            cpu_threads: 0,
            is_amd_x3d: false,
            gpu_name: "Taranıyor...".into(),
            gpu_vendor: "Unknown".into(),
            gpu_vram_gb: 0.0,
            supports_hags_well: false,
            ram_total_gb: 0.0,
            ram_used_gb: 0.0,
            is_low_ram: false,
            is_laptop: false,
            primary_disk_type: "SSD".into(),
            os_name: "Windows".into(),
            host_name: String::new(),
            uptime_hours: 0.0,
            cpu_usage: 0.0,
            disk_free_gb: 0.0,
            disk_total_gb: 0.0,
            tier_label: "Analiz ediliyor...".into(),
        }
    }
}

pub fn detect_live_metrics(sys: &mut System, disks: &mut Disks, profile: &mut HardwareProfile) {
    sys.refresh_cpu_usage();
    sys.refresh_memory();
    disks.refresh(true);

    profile.cpu_usage = sys.global_cpu_usage();
    profile.ram_total_gb = sys.total_memory() as f32 / (1024.0 * 1024.0 * 1024.0);
    profile.ram_used_gb = sys.used_memory() as f32 / (1024.0 * 1024.0 * 1024.0);
    profile.is_low_ram = profile.ram_total_gb > 0.1 && profile.ram_total_gb <= 9.0;
    profile.uptime_hours = System::uptime() as f32 / 3600.0;

    let mut free = 0u64;
    let mut total = 0u64;
    for d in disks.list() {
        let mp = d.mount_point().to_string_lossy();
        if mp.starts_with("C:") || total == 0 {
            free = d.available_space();
            total = d.total_space();
            if mp.starts_with("C:") {
                break;
            }
        }
    }
    profile.disk_free_gb = free as f32 / (1024.0 * 1024.0 * 1024.0);
    profile.disk_total_gb = total as f32 / (1024.0 * 1024.0 * 1024.0);
}

pub fn detect_full_hardware() -> HardwareProfile {
    let mut sys = System::new_all();
    std::thread::sleep(std::time::Duration::from_millis(200));
    sys.refresh_cpu_usage();
    sys.refresh_memory();
    let mut disks = Disks::new_with_refreshed_list();

    let mut p = HardwareProfile::default();
    p.cpu_threads = sys.cpus().len();
    p.cpu_cores = sys.physical_core_count().unwrap_or(p.cpu_threads / 2).max(1);
    if let Some(first_cpu) = sys.cpus().first() {
        p.cpu_name = first_cpu.brand().trim().to_string();
    }
    p.is_amd_x3d = p.cpu_name.to_uppercase().contains("X3D");
    p.os_name = System::long_os_version().unwrap_or_else(|| "Windows 11/10".into());
    p.host_name = System::host_name().unwrap_or_default();

    detect_live_metrics(&mut sys, &mut disks, &mut p);

    // Query GPU, Battery (Laptop detection), and Physical Disk bus/media via PowerShell CIM
    let ps = r#"
$gpu = Get-CimInstance Win32_VideoController | Where-Object { $_.Name -notmatch 'Microsoft Basic|Parsec|Virtual' } | Select-Object -First 1 Name,AdapterRAM
$bat = Get-CimInstance Win32_Battery -ErrorAction SilentlyContinue
$disk = Get-PhysicalDisk -ErrorAction SilentlyContinue | Select-Object -First 1 MediaType,BusType
Write-Output ("GPU=" + ($gpu.Name -join ' '))
Write-Output ("VRAM=" + ($gpu.AdapterRAM))
Write-Output ("BAT=" + ($(if ($bat) { '1' } else { '0' })))
Write-Output ("DISK=" + ($disk.BusType) + "|" + ($disk.MediaType))
"#;

    if let Ok(out) = Command::new("powershell")
        .args(["-NoProfile", "-Command", ps])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    {
        let txt = String::from_utf8_lossy(&out.stdout);
        for line in txt.lines() {
            let line = line.trim();
            if let Some(val) = line.strip_prefix("GPU=") {
                if !val.trim().is_empty() {
                    p.gpu_name = val.trim().to_string();
                }
            } else if let Some(val) = line.strip_prefix("VRAM=") {
                if let Ok(bytes) = val.trim().parse::<u64>() {
                    p.gpu_vram_gb = bytes as f32 / (1024.0 * 1024.0 * 1024.0);
                }
            } else if let Some(val) = line.strip_prefix("BAT=") {
                p.is_laptop = val.trim() == "1";
            } else if let Some(val) = line.strip_prefix("DISK=") {
                let up = val.to_uppercase();
                if up.contains("NVME") {
                    p.primary_disk_type = "NVMe".into();
                } else if up.contains("SSD") {
                    p.primary_disk_type = "SSD".into();
                } else if up.contains("HDD") {
                    p.primary_disk_type = "HDD".into();
                }
            }
        }
    }

    let gpu_up = p.gpu_name.to_uppercase();
    if gpu_up.contains("NVIDIA") || gpu_up.contains("GEFORCE") || gpu_up.contains("RTX") || gpu_up.contains("GTX") {
        p.gpu_vendor = "NVIDIA".into();
        p.supports_hags_well = gpu_up.contains("RTX") || gpu_up.contains("GTX 16");
    } else if gpu_up.contains("AMD") || gpu_up.contains("RADEON") {
        p.gpu_vendor = "AMD".into();
        p.supports_hags_well = gpu_up.contains("RX 6") || gpu_up.contains("RX 7") || gpu_up.contains("RX 9");
    } else if gpu_up.contains("INTEL") {
        p.gpu_vendor = "Intel".into();
        p.supports_hags_well = gpu_up.contains("ARC");
    }

    let ff = if p.is_laptop { "Laptop" } else { "Masaüstü" };
    let ram_tag = if p.is_low_ram { "Düşük RAM" } else { &format!("{:.0} GB RAM", p.ram_total_gb.round()) };
    p.tier_label = format!("{}  •  {}  •  {}  •  {}", ff, p.gpu_vendor, ram_tag, p.primary_disk_type);
    p
}
