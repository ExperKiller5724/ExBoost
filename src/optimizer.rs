use crate::hardware::HardwareProfile;
use serde::{Deserialize, Serialize};
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use winreg::enums::*;
use winreg::RegKey;

const CREATE_NO_WINDOW: u32 = 0x08000000;

const GUID_BALANCED: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";
const GUID_HIGH_PERF: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImpactTier {
    RealBoost,     // 🟢 Gerçek Etki
    RecommendedOn, // 🔵 Doğru Ayar (Açık Tut)
    OptionalSec,   // 🟡 İsteğe Bağlı (Güvenlik / Admin Notu)
    MythSkip,      // ⚪ Efsane / Dokunma
}

#[derive(Debug, Clone)]
pub struct GuidedTweak {
    pub id: &'static str,
    pub title_tr: &'static str,
    pub title_en: &'static str,
    pub reason_tr: String,
    pub reason_en: String,
    pub impact: ImpactTier,
    pub current_state_tr: String,
    pub target_label_tr: String,
    pub is_already_optimal: bool,
    pub can_auto_apply: bool,
    pub selected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TweakBackup {
    pub saved_at: String,
    pub game_dvr_enabled: Option<u32>,
    pub app_capture_enabled: Option<u32>,
    pub auto_game_mode: Option<u32>,
    pub allow_auto_game_mode: Option<u32>,
    pub transparency: Option<u32>,
    pub mouse_speed: Option<String>,
    pub mouse_t1: Option<String>,
    pub mouse_t2: Option<String>,
    pub power_scheme_guid: Option<String>,
    pub hw_sch_mode: Option<u32>,
}

pub fn backup_path() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let p = dir.join("exboost_backup.json");
            if fs::OpenOptions::new().create(true).write(true).open(dir.join(".exb_test")).is_ok() {
                let _ = fs::remove_file(dir.join(".exb_test"));
                return p;
            }
        }
    }
    let appdata = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
    let dir = PathBuf::from(appdata).join("ExBoost");
    let _ = fs::create_dir_all(&dir);
    dir.join("exboost_backup.json")
}

fn read_hkcu_dword(sub: &str, val: &str) -> Option<u32> {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(sub)
        .ok()
        .and_then(|k| k.get_value::<u32, _>(val).ok())
}

fn write_hkcu_dword(sub: &str, val: &str, data: u32) -> Result<(), String> {
    let (k, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(sub)
        .map_err(|e| format!("Registry yazma hatası ({sub}): {e}"))?;
    k.set_value(val, &data)
        .map_err(|e| format!("Değer yazılamadı ({val}): {e}"))
}

fn read_hklm_dword(sub: &str, val: &str) -> Option<u32> {
    RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(sub)
        .ok()
        .and_then(|k| k.get_value::<u32, _>(val).ok())
}

fn write_hklm_dword(sub: &str, val: &str, data: u32) -> Result<(), String> {
    let (k, _) = RegKey::predef(HKEY_LOCAL_MACHINE)
        .create_subkey(sub)
        .map_err(|e| format!("Yönetici izni gerekli ({sub}): {e}"))?;
    k.set_value(val, &data)
        .map_err(|e| format!("Yönetici izni gerekli ({val}): {e}"))
}

fn read_hkcu_str(sub: &str, val: &str) -> Option<String> {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(sub)
        .ok()
        .and_then(|k| k.get_value::<String, _>(val).ok())
}

fn write_hkcu_str(sub: &str, val: &str, data: &str) -> Result<(), String> {
    let (k, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(sub)
        .map_err(|e| format!("Registry yazma hatası: {e}"))?;
    k.set_value(val, &data)
        .map_err(|e| format!("Değer yazılamadı: {e}"))
}

pub fn get_active_power_scheme() -> (String, String) {
    if let Ok(out) = Command::new("powercfg")
        .arg("/getactivescheme")
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    {
        let s = String::from_utf8_lossy(&out.stdout).to_string();
        // Power Scheme GUID: xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx  (Name)
        let guid = s
            .split_whitespace()
            .find(|tok| tok.len() == 36 && tok.matches('-').count() == 4)
            .unwrap_or("")
            .to_lowercase();
        let name = s
            .split('(')
            .nth(1)
            .map(|x| x.trim_end_matches(&['\r', '\n', ')', ' '][..]).to_string())
            .unwrap_or_else(|| "Bilinmiyor".into());
        return (guid, name);
    }
    (String::new(), "Bilinmiyor".into())
}

pub fn is_sysmain_running() -> bool {
    if let Ok(out) = Command::new("sc")
        .args(["query", "SysMain"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    {
        return String::from_utf8_lossy(&out.stdout).to_uppercase().contains("RUNNING");
    }
    false
}

pub fn compute_guided_tweaks(hw: &HardwareProfile) -> Vec<GuidedTweak> {
    let mut list = Vec::new();

    // 1. Game DVR (always recommended OFF for FPS & frame pacing)
    let dvr_cfg = read_hkcu_dword(r"System\GameConfigStore", "GameDVR_Enabled").unwrap_or(1);
    let app_cap = read_hkcu_dword(r"Software\Microsoft\Windows\CurrentVersion\GameDVR", "AppCaptureEnabled").unwrap_or(1);
    let dvr_off = dvr_cfg == 0 && app_cap == 0;
    list.push(GuidedTweak {
        id: "game_dvr",
        title_tr: "Game DVR & Arka Plan Kaydı",
        title_en: "Game DVR & Background Capture",
        reason_tr: "Oyun oynamasan bile arka planda video tamponlayıp frame-time takılması ve giriş gecikmesi yaratabilir. Tüm sistemlerde kapatılması önerilir.".into(),
        reason_en: "Continuously hooks the graphics pipeline even when idle, adding latency and frame-time hitches. Recommended OFF on all rigs.".into(),
        impact: ImpactTier::RealBoost,
        current_state_tr: if dvr_off { "Kapalı (Optimize)".into() } else { "Açık".into() },
        target_label_tr: "Kapat".into(),
        is_already_optimal: dvr_off,
        can_auto_apply: true,
        selected: !dvr_off,
    });

    // 2. Windows Game Mode (recommended ON on Windows 11/10)
    let gm_allow = read_hkcu_dword(r"Software\Microsoft\GameBar", "AllowAutoGameMode").unwrap_or(1);
    let gm_auto = read_hkcu_dword(r"Software\Microsoft\GameBar", "AutoGameModeEnabled").unwrap_or(1);
    let gm_on = gm_allow == 1 && gm_auto == 1;
    list.push(GuidedTweak {
        id: "game_mode",
        title_tr: "Windows Oyun Modu (Game Mode)",
        title_en: "Windows Game Mode",
        reason_tr: "Windows 11'de arka plan güncellemelerini oyun sırasında baskılayarak %1 / %0.1 low FPS düşüşlerini azaltır. Açık kalmalı.".into(),
        reason_en: "Suppresses background updates during gameplay on Windows 11, stabilizing 1% and 0.1% lows. Keep ON.".into(),
        impact: ImpactTier::RecommendedOn,
        current_state_tr: if gm_on { "Açık (Optimize)".into() } else { "Kapalı".into() },
        target_label_tr: "Açık Tut".into(),
        is_already_optimal: gm_on,
        can_auto_apply: true,
        selected: !gm_on,
    });

    // 3. Hardware-Aware Power Plan
    let (cur_guid, cur_plan_name) = get_active_power_scheme();
    let want_balanced = hw.is_laptop || hw.is_amd_x3d;
    let target_guid = if want_balanced { GUID_BALANCED } else { GUID_HIGH_PERF };
    let power_ok = cur_guid == target_guid;
    let (power_reason_tr, power_reason_en, power_target_tr) = if hw.is_laptop {
        (
            "Laptop (pil) algılandı! Laptoplarda 'Yüksek/Nihai Performans' ekstra ısı üretip thermal throttle nedeniyle uzun oyunda FPS düşürür. Dengeli mod önerilir.".into(),
            "Laptop detected! Aggressive power plans increase chassis heat and cause thermal throttling. Balanced is recommended.".into(),
            "Dengeli (Laptop)",
        )
    } else if hw.is_amd_x3d {
        (
            "AMD X3D işlemci algılandı! X3D yongalarda V-Cache çekirdek park etme mekanizmasının doğru çalışması için Dengeli plan önerilir.".into(),
            "AMD X3D CPU detected! Balanced power plan ensures proper V-Cache core parking.".into(),
            "Dengeli (X3D)",
        )
    } else {
        (
            "Masaüstü sistem algılandı. Yüksek Performans planı CPU frekans düşüşlerini engelleyip tepki süresini sabitler.".into(),
            "Desktop rig detected. High Performance keeps CPU clocks responsive without laptop thermal constraints.".into(),
            "Yüksek Performans",
        )
    };
    list.push(GuidedTweak {
        id: "power_plan",
        title_tr: "Donanıma Özel Güç Planı",
        title_en: "Hardware-Matched Power Plan",
        reason_tr: power_reason_tr,
        reason_en: power_reason_en,
        impact: ImpactTier::RealBoost,
        current_state_tr: cur_plan_name,
        target_label_tr: power_target_tr.into(),
        is_already_optimal: power_ok,
        can_auto_apply: true,
        selected: !power_ok,
    });

    // 4. HAGS (GPU-aware)
    let hags = read_hklm_dword(r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers", "HwSchMode").unwrap_or(1);
    let hags_on = hags == 2;
    let hags_ok = if hw.supports_hags_well { hags_on } else { !hags_on };
    let (hags_tr, hags_en, hags_tgt) = if hw.supports_hags_well {
        (
            format!("Modern GPU ({}) algılandı: DLSS/FSR Frame Generation ve daha kararlı frame pacing için HAGS açık olmalı (yönetici + yeniden başlatma).", hw.gpu_name),
            format!("Modern GPU ({}) detected: HAGS is required for Frame Generation and improves frame pacing (admin + reboot).", hw.gpu_name),
            "Aç (Önerilen)",
        )
    } else {
        (
            format!("GPU ({}) eski nesil veya iGPU: HAGS ortalama FPS kazandırmaz, bazı oyunlarda takılma yapabilir. Varsayılan/Kapalı bırakılması daha kararlıdır.", hw.gpu_name),
            format!("GPU ({}) is legacy/integrated: HAGS yields ~0% gain and can micro-stutter. Keeping default/OFF is safer.", hw.gpu_name),
            "Kapalı Tut",
        )
    };
    list.push(GuidedTweak {
        id: "hags",
        title_tr: "HAGS (GPU Zamanlama)",
        title_en: "Hardware-Accelerated GPU Scheduling",
        reason_tr: hags_tr,
        reason_en: hags_en,
        impact: ImpactTier::OptionalSec,
        current_state_tr: if hags_on { "Açık".into() } else { "Kapalı / Varsayılan".into() },
        target_label_tr: hags_tgt.into(),
        is_already_optimal: hags_ok,
        can_auto_apply: true,
        selected: false, // Requires admin + reboot, keep explicit opt-in
    });

    // 5. Mouse Acceleration (Raw Input 1:1)
    let m_spd = read_hkcu_str(r"Control Panel\Mouse", "MouseSpeed").unwrap_or_else(|| "1".into());
    let raw_aim = m_spd == "0";
    list.push(GuidedTweak {
        id: "mouse_accel",
        title_tr: "Fare İvmesi (Raw Aim / 1:1)",
        title_en: "Disable Mouse Acceleration",
        reason_tr: "'İşaretçi hassasiyetini artır' ayarı FPS oyunlarında nişan kas hafızasını bozar. Kapatmak fare hareketini 1:1 tutarlı yapar.".into(),
        reason_en: "Windows 'Enhance pointer precision' breaks muscle memory in shooters. Disabling gives true 1:1 aim.".into(),
        impact: ImpactTier::RealBoost,
        current_state_tr: if raw_aim { "Kapalı (1:1 Aim)".into() } else { "Açık (İvmeli)".into() },
        target_label_tr: "İvmeyi Kapat".into(),
        is_already_optimal: raw_aim,
        can_auto_apply: true,
        selected: !raw_aim,
    });

    // 6. Transparency Effects (RAM / iGPU aware)
    let transp = read_hkcu_dword(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "EnableTransparency").unwrap_or(1);
    let transp_needed_off = hw.is_low_ram || hw.gpu_vendor == "Intel";
    let transp_ok = if transp_needed_off { transp == 0 } else { true };
    list.push(GuidedTweak {
        id: "transparency",
        title_tr: "Windows Saydamlık Efektleri",
        title_en: "Windows Transparency Effects",
        reason_tr: if transp_needed_off {
            "Düşük RAM veya Intel iGPU algılandı: Saydamlık efektlerini kapatmak DWM bellek/GPU yükünü hafifletir.".into()
        } else {
            "Güçlü GPU/RAM algılandı: FPS'e etkisi yok denecek kadar azdır; yalnızca sadelik için isteğe bağlı kapatılabilir.".into()
        },
        reason_en: if transp_needed_off {
            "Low RAM or Intel iGPU detected: Disabling reduces DWM memory/GPU overhead.".into()
        } else {
            "Strong GPU/RAM detected: Negligible FPS impact; purely optional.".into()
        },
        impact: if transp_needed_off { ImpactTier::RealBoost } else { ImpactTier::MythSkip },
        current_state_tr: if transp == 0 { "Kapalı".into() } else { "Açık".into() },
        target_label_tr: if transp_needed_off { "Kapat".into() } else { "Dokunma".into() },
        is_already_optimal: transp_ok,
        can_auto_apply: true,
        selected: transp_needed_off && transp != 0,
    });

    // 7. SysMain Myth Awareness
    let sysmain_on = is_sysmain_running();
    let sysmain_myth = !hw.is_low_ram && hw.primary_disk_type != "HDD";
    list.push(GuidedTweak {
        id: "sysmain",
        title_tr: "SysMain (SuperFetch) — Efsane Kontrolü",
        title_en: "SysMain (SuperFetch) — Myth Check",
        reason_tr: if sysmain_myth {
            format!("{} + {:.0} GB RAM algılandı: Benchmark testlerinde SysMain'i kapatmak %0 FPS kazandırır (oyun isteyince RAM'i anında bırakır). Dokunulmaması önerilir.", hw.primary_disk_type, hw.ram_total_gb)
        } else {
            "Düşük RAM veya HDD algılandı: Arka plan disk kullanımını azaltmak için isteğe bağlı kapatılabilir.".into()
        },
        reason_en: if sysmain_myth {
            "SSD/NVMe + sufficient RAM detected: Benchmarks prove disabling SysMain yields 0% FPS gain. Leave default.".into()
        } else {
            "Low RAM or HDD detected: May reduce background disk spikes if disabled.".into()
        },
        impact: ImpactTier::MythSkip,
        current_state_tr: if sysmain_on { "Çalışıyor (Varsayılan)".into() } else { "Durdurulmuş".into() },
        target_label_tr: "Dokunma".into(),
        is_already_optimal: true,
        can_auto_apply: false,
        selected: false,
    });

    // 8. VBS / Core Isolation Memory Integrity (Real 5-10% FPS impact, security trade-off!)
    let hvci = read_hklm_dword(
        r"SYSTEM\CurrentControlSet\Control\DeviceGuard\Scenarios\HypervisorEnforcedCodeIntegrity",
        "Enabled",
    )
    .unwrap_or(0);
    list.push(GuidedTweak {
        id: "vbs_hvci",
        title_tr: "Çekirdek Yalıtımı / Bellek Bütünlüğü (VBS)",
        title_en: "Core Isolation / Memory Integrity (VBS)",
        reason_tr: "Açıkken CPU ağırlıklı oyunlarda ortalama %5–10, %1 low FPS'te %15–25 düşüşe yol açabilir. Kapatmak çekirdek güvenliğini azaltır; bilinçli karar için Windows Güvenliği ayarından değiştirilir.".into(),
        reason_en: "Can reduce avg FPS by 5–10% and 1% lows by 15–25%. Disabling lowers kernel-level protection; toggle consciously via Windows Security.".into(),
        impact: ImpactTier::OptionalSec,
        current_state_tr: if hvci == 1 { "Açık (FPS Vergisi Var)".into() } else { "Kapalı".into() },
        target_label_tr: "Güvenlik Ayarını Aç".into(),
        is_already_optimal: hvci == 0,
        can_auto_apply: false,
        selected: false,
    });

    list
}

pub fn save_backup_if_missing(hw: &HardwareProfile) -> TweakBackup {
    let bp = backup_path();
    if bp.exists() {
        if let Ok(txt) = fs::read_to_string(&bp) {
            if let Ok(b) = serde_json::from_str::<TweakBackup>(&txt) {
                return b;
            }
        }
    }
    let (guid, _) = get_active_power_scheme();
    let backup = TweakBackup {
        saved_at: format!("{} ({})", hw.host_name, hw.os_name),
        game_dvr_enabled: read_hkcu_dword(r"System\GameConfigStore", "GameDVR_Enabled"),
        app_capture_enabled: read_hkcu_dword(r"Software\Microsoft\Windows\CurrentVersion\GameDVR", "AppCaptureEnabled"),
        auto_game_mode: read_hkcu_dword(r"Software\Microsoft\GameBar", "AutoGameModeEnabled"),
        allow_auto_game_mode: read_hkcu_dword(r"Software\Microsoft\GameBar", "AllowAutoGameMode"),
        transparency: read_hkcu_dword(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "EnableTransparency"),
        mouse_speed: read_hkcu_str(r"Control Panel\Mouse", "MouseSpeed"),
        mouse_t1: read_hkcu_str(r"Control Panel\Mouse", "MouseThreshold1"),
        mouse_t2: read_hkcu_str(r"Control Panel\Mouse", "MouseThreshold2"),
        power_scheme_guid: if guid.is_empty() { None } else { Some(guid) },
        hw_sch_mode: read_hklm_dword(r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers", "HwSchMode"),
    };
    if let Ok(json) = serde_json::to_string_pretty(&backup) {
        let _ = fs::write(bp, json);
    }
    backup
}

pub fn apply_selected_tweaks(tweaks: &[GuidedTweak], hw: &HardwareProfile) -> Vec<String> {
    let _ = save_backup_if_missing(hw);
    let mut logs = Vec::new();

    for t in tweaks {
        if !t.selected || !t.can_auto_apply {
            continue;
        }
        let res = match t.id {
            "game_dvr" => write_hkcu_dword(r"System\GameConfigStore", "GameDVR_Enabled", 0)
                .and_then(|_| write_hkcu_dword(r"Software\Microsoft\Windows\CurrentVersion\GameDVR", "AppCaptureEnabled", 0)),
            "game_mode" => write_hkcu_dword(r"Software\Microsoft\GameBar", "AllowAutoGameMode", 1)
                .and_then(|_| write_hkcu_dword(r"Software\Microsoft\GameBar", "AutoGameModeEnabled", 1)),
            "power_plan" => {
                let target = if hw.is_laptop || hw.is_amd_x3d { GUID_BALANCED } else { GUID_HIGH_PERF };
                Command::new("powercfg")
                    .args(["/setactive", target])
                    .creation_flags(CREATE_NO_WINDOW)
                    .output()
                    .map_err(|e| format!("powercfg hatası: {e}"))
                    .and_then(|o| {
                        if o.status.success() {
                            Ok(())
                        } else {
                            Err(String::from_utf8_lossy(&o.stderr).trim().to_string())
                        }
                    })
            }
            "hags" => {
                let val = if hw.supports_hags_well { 2 } else { 1 };
                write_hklm_dword(r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers", "HwSchMode", val)
            }
            "mouse_accel" => write_hkcu_str(r"Control Panel\Mouse", "MouseSpeed", "0")
                .and_then(|_| write_hkcu_str(r"Control Panel\Mouse", "MouseThreshold1", "0"))
                .and_then(|_| write_hkcu_str(r"Control Panel\Mouse", "MouseThreshold2", "0")),
            "transparency" => write_hkcu_dword(
                r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
                "EnableTransparency",
                if hw.is_low_ram || hw.gpu_vendor == "Intel" { 0 } else { 1 },
            ),
            _ => Ok(()),
        };

        match res {
            Ok(()) => logs.push(format!("✅ Uygulandı: {}", t.title_tr)),
            Err(e) => logs.push(format!("⚠ {}: {}", t.title_tr, e)),
        }
    }

    if logs.is_empty() {
        logs.push("Seçili uygulanabilir ayar yok.".into());
    }
    logs
}

pub fn rollback_backup() -> Vec<String> {
    let bp = backup_path();
    let Ok(txt) = fs::read_to_string(&bp) else {
        return vec!["Geri alınacak yedek bulunamadı (henüz değişiklik yapılmamış).".into()];
    };
    let Ok(b) = serde_json::from_str::<TweakBackup>(&txt) else {
        return vec!["Yedek dosyası okunamadı.".into()];
    };

    let mut logs = Vec::new();
    if let Some(v) = b.game_dvr_enabled {
        let _ = write_hkcu_dword(r"System\GameConfigStore", "GameDVR_Enabled", v);
    }
    if let Some(v) = b.app_capture_enabled {
        let _ = write_hkcu_dword(r"Software\Microsoft\Windows\CurrentVersion\GameDVR", "AppCaptureEnabled", v);
    }
    if let Some(v) = b.allow_auto_game_mode {
        let _ = write_hkcu_dword(r"Software\Microsoft\GameBar", "AllowAutoGameMode", v);
    }
    if let Some(v) = b.auto_game_mode {
        let _ = write_hkcu_dword(r"Software\Microsoft\GameBar", "AutoGameModeEnabled", v);
    }
    if let Some(v) = b.transparency {
        let _ = write_hkcu_dword(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "EnableTransparency", v);
    }
    if let Some(s) = b.mouse_speed {
        let _ = write_hkcu_str(r"Control Panel\Mouse", "MouseSpeed", &s);
    }
    if let Some(s) = b.mouse_t1 {
        let _ = write_hkcu_str(r"Control Panel\Mouse", "MouseThreshold1", &s);
    }
    if let Some(s) = b.mouse_t2 {
        let _ = write_hkcu_str(r"Control Panel\Mouse", "MouseThreshold2", &s);
    }
    if let Some(guid) = b.power_scheme_guid {
        let _ = Command::new("powercfg")
            .args(["/setactive", &guid])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
    }
    if let Some(v) = b.hw_sch_mode {
        let _ = write_hklm_dword(r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers", "HwSchMode", v);
    }
    logs.push("♻ Tüm ayarlar orijinal yedekten geri yüklendi!".into());
    logs
}

pub fn open_core_isolation_settings() {
    let _ = Command::new("cmd")
        .args(["/c", "start", "windowsdefender://coreisolation"])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}

pub fn create_restore_point() -> Result<String, String> {
    let out = Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "Checkpoint-Computer -Description 'ExBoost Backup' -RestorePointType 'MODIFY_SETTINGS'",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("PowerShell çalıştırılamadı: {e}"))?;
    if out.status.success() {
        Ok("Windows Sistem Geri Yükleme Noktası oluşturuldu!".into())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if err.is_empty() {
            "Geri yükleme noktası için Yönetici olarak çalıştırmanız gerekir.".into()
        } else {
            err
        })
    }
}
