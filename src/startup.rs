use std::os::windows::process::CommandExt;
use std::process::Command;
use winreg::enums::*;
use winreg::RegKey;

const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Debug, Clone)]
pub struct StartupEntry {
    pub name: String,
    pub command: String,
    pub scope: &'static str, // HKCU | HKLM
    pub enabled: bool,
}

fn is_approved_enabled(root: RegKey, subkey: &str, name: &str) -> bool {
    if let Ok(key) = root.open_subkey(subkey) {
        if let Ok(val) = key.get_raw_value(name) {
            if !val.bytes.is_empty() {
                // In Windows StartupApproved, 0x02 (or even byte) = Enabled, 0x03 / odd = Disabled
                return val.bytes[0] == 0x02 || val.bytes[0] % 2 == 0;
            }
        }
    }
    true
}

pub fn list_startup_entries() -> Vec<StartupEntry> {
    let mut list = Vec::new();
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok(run_key) = hkcu.open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run") {
        for (name, val) in run_key.enum_values().flatten() {
            let cmd = val.to_string();
            let enabled = is_approved_enabled(
                RegKey::predef(HKEY_CURRENT_USER),
                r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
                &name,
            );
            list.push(StartupEntry {
                name,
                command: cmd,
                scope: "HKCU",
                enabled,
            });
        }
    }

    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    if let Ok(run_key) = hklm.open_subkey(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run") {
        for (name, val) in run_key.enum_values().flatten() {
            let cmd = val.to_string();
            let enabled = is_approved_enabled(
                RegKey::predef(HKEY_LOCAL_MACHINE),
                r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
                &name,
            );
            list.push(StartupEntry {
                name,
                command: cmd,
                scope: "HKLM",
                enabled,
            });
        }
    }
    list
}

pub fn set_startup_enabled(entry: &StartupEntry, enable: bool) -> Result<(), String> {
    let root = if entry.scope == "HKCU" {
        RegKey::predef(HKEY_CURRENT_USER)
    } else {
        RegKey::predef(HKEY_LOCAL_MACHINE)
    };
    let path = if entry.scope == "HKCU" {
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"
    } else {
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"
    };
    let (key, _) = root
        .create_subkey(path)
        .map_err(|e| format!("Kayıt defteri açılamadı (yönetici gerekebilir): {e}"))?;

    let mut bytes = [0u8; 12];
    bytes[0] = if enable { 0x02 } else { 0x03 };
    let val = winreg::RegValue {
        vtype: REG_BINARY,
        bytes: bytes.to_vec(),
    };
    key.set_raw_value(&entry.name, &val)
        .map_err(|e| format!("Değişiklik kaydedilemedi: {e}"))?;
    Ok(())
}

pub fn open_task_manager_startup() {
    let _ = Command::new("taskmgr")
        .args(["/0", "/startup"])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}
