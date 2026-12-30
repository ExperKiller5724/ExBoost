use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Debug, Clone)]
pub struct CleanTarget {
    pub id: &'static str,
    pub name_tr: &'static str,
    pub name_en: &'static str,
    pub desc_tr: &'static str,
    pub desc_en: &'static str,
    pub paths: Vec<PathBuf>,
    pub is_recycle_bin: bool,
    pub selected: bool,
    pub bytes_found: u64,
    pub files_found: usize,
}

#[derive(Debug, Clone, Default)]
pub struct CleanResult {
    pub removed_files: usize,
    pub freed_bytes: u64,
    pub skipped_locked: usize,
}

pub fn build_clean_targets() -> Vec<CleanTarget> {
    let local = std::env::var("LOCALAPPDATA").unwrap_or_default();
    let temp = std::env::var("TEMP").unwrap_or_default();
    let mut targets = Vec::new();

    if !temp.is_empty() {
        targets.push(CleanTarget {
            id: "user_temp",
            name_tr: "Kullanıcı Geçici Dosyaları (%TEMP%)",
            name_en: "User Temp Files (%TEMP%)",
            desc_tr: "Uygulamaların bıraktığı geçici kurulum ve önbellek dosyaları.",
            desc_en: "Temporary installer and app scratch files.",
            paths: vec![PathBuf::from(&temp)],
            is_recycle_bin: false,
            selected: true,
            bytes_found: 0,
            files_found: 0,
        });
    }

    targets.push(CleanTarget {
        id: "win_temp",
        name_tr: "Windows Temp Klasörü",
        name_en: "Windows Temp Folder",
        desc_tr: "C:\\Windows\\Temp içindeki güvenli geçici dosyalar.",
        desc_en: "Safe temporary files inside C:\\Windows\\Temp.",
        paths: vec![PathBuf::from(r"C:\Windows\Temp")],
        is_recycle_bin: false,
        selected: true,
        bytes_found: 0,
        files_found: 0,
    });

    if !local.is_empty() {
        targets.push(CleanTarget {
            id: "gpu_shader",
            name_tr: "DirectX & GPU Shader Önbelleği",
            name_en: "DirectX & GPU Shader Cache",
            desc_tr: "Bozuk veya eski shader önbelleğini temizler (oyunlar yeniden derler).",
            desc_en: "Clears stale DX/NVIDIA shader caches (safely rebuilt on launch).",
            paths: vec![
                PathBuf::from(&local).join("D3DSCache"),
                PathBuf::from(&local).join(r"NVIDIA\DXCache"),
                PathBuf::from(&local).join(r"NVIDIA\GLCache"),
            ],
            is_recycle_bin: false,
            selected: false,
            bytes_found: 0,
            files_found: 0,
        });

        targets.push(CleanTarget {
            id: "browser_cache",
            name_tr: "Tarayıcı Önbellekleri (Şifre/Çerez Silmez)",
            name_en: "Browser Caches (Keeps Passwords & Cookies)",
            desc_tr: "Chrome, Edge, Brave, Opera geçici web önbellekleri.",
            desc_en: "Chrome, Edge, Brave, Opera temporary cache folders only.",
            paths: vec![
                PathBuf::from(&local).join(r"Google\Chrome\User Data\Default\Cache\Cache_Data"),
                PathBuf::from(&local).join(r"Google\Chrome\User Data\Default\Code Cache"),
                PathBuf::from(&local).join(r"Microsoft\Edge\User Data\Default\Cache\Cache_Data"),
                PathBuf::from(&local).join(r"Microsoft\Edge\User Data\Default\Code Cache"),
                PathBuf::from(&local).join(r"BraveSoftware\Brave-Browser\User Data\Default\Cache\Cache_Data"),
            ],
            is_recycle_bin: false,
            selected: true,
            bytes_found: 0,
            files_found: 0,
        });
    }

    targets.push(CleanTarget {
        id: "recycle_bin",
        name_tr: "Geri Dönüşüm Kutusu",
        name_en: "Recycle Bin",
        desc_tr: "Silinmiş dosyaları kalıcı olarak temizler.",
        desc_en: "Permanently empties the Windows Recycle Bin.",
        paths: vec![],
        is_recycle_bin: true,
        selected: false,
        bytes_found: 0,
        files_found: 0,
    });

    targets
}

fn scan_dir(path: &Path) -> (u64, usize) {
    let mut bytes = 0u64;
    let mut count = 0usize;
    let Ok(entries) = fs::read_dir(path) else {
        return (0, 0);
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if let Ok(meta) = entry.metadata() {
            if meta.is_file() {
                bytes += meta.len();
                count += 1;
            } else if meta.is_dir() {
                let (b, c) = scan_dir(&p);
                bytes += b;
                count += c;
            }
        }
    }
    (bytes, count)
}

pub fn scan_targets(targets: &mut [CleanTarget]) {
    for t in targets.iter_mut() {
        if t.is_recycle_bin {
            t.bytes_found = 0;
            t.files_found = 0;
            continue;
        }
        let mut total_b = 0u64;
        let mut total_c = 0usize;
        for p in &t.paths {
            if p.exists() {
                let (b, c) = scan_dir(p);
                total_b += b;
                total_c += c;
            }
        }
        t.bytes_found = total_b;
        t.files_found = total_c;
    }
}

fn clean_dir_contents(path: &Path, res: &mut CleanResult) {
    let Ok(entries) = fs::read_dir(path) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if let Ok(meta) = entry.metadata() {
            if meta.is_file() {
                let len = meta.len();
                if fs::remove_file(&p).is_ok() {
                    res.removed_files += 1;
                    res.freed_bytes += len;
                } else {
                    res.skipped_locked += 1;
                }
            } else if meta.is_dir() {
                clean_dir_contents(&p, res);
                let _ = fs::remove_dir(&p);
            }
        }
    }
}

pub fn clean_selected_targets(targets: &[CleanTarget]) -> CleanResult {
    let mut res = CleanResult::default();
    for t in targets {
        if !t.selected {
            continue;
        }
        if t.is_recycle_bin {
            let _ = Command::new("powershell")
                .args(["-NoProfile", "-Command", "Clear-RecycleBin -Force -ErrorAction SilentlyContinue"])
                .creation_flags(CREATE_NO_WINDOW)
                .output();
            continue;
        }
        for p in &t.paths {
            if p.exists() {
                clean_dir_contents(p, &mut res);
            }
        }
    }
    res
}
