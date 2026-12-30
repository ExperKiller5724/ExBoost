use std::os::windows::process::CommandExt;
use std::process::Command;

const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Debug, Clone)]
pub struct PingTargetResult {
    pub label: String,
    pub host: String,
    pub avg_ms: Option<u32>,
    #[allow(dead_code)]
    pub loss_pct: u32,
    pub raw_line: String,
}

pub fn flush_dns_cache() -> Result<String, String> {
    let out = Command::new("ipconfig")
        .arg("/flushdns")
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("ipconfig çalıştırılamadı: {e}"))?;
    let txt = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if out.status.success() {
        Ok(if txt.is_empty() { "DNS önbelleği temizlendi.".into() } else { txt })
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

pub fn ping_host(label: &str, host: &str) -> PingTargetResult {
    let clean = host.trim();
    let out = Command::new("ping")
        .args(["-n", "3", "-w", "1500", clean])
        .creation_flags(CREATE_NO_WINDOW)
        .output();

    let Ok(out) = out else {
        return PingTargetResult {
            label: label.into(),
            host: clean.into(),
            avg_ms: None,
            loss_pct: 100,
            raw_line: "Ping çalıştırılamadı".into(),
        };
    };

    let txt = String::from_utf8_lossy(&out.stdout).to_string();
    let mut avg_ms = None;
    let mut loss_pct = 100u32;

    for line in txt.lines() {
        let low = line.to_lowercase();
        if let Some(pct_pos) = low.find('%') {
            let prefix = &low[..pct_pos];
            if let Some(num) = prefix.split(|c: char| !c.is_ascii_digit()).rfind(|s| !s.is_empty()) {
                if let Ok(v) = num.parse::<u32>() {
                    loss_pct = v;
                }
            }
        }
        // Works on both English ("Average = 18ms") and Turkish ("Ortalama = 18ms") Windows
        if low.contains("average") || low.contains("ortalama") {
            if let Some(last) = low.split('=').last() {
                let digits: String = last.chars().filter(|c| c.is_ascii_digit()).collect();
                if let Ok(ms) = digits.parse::<u32>() {
                    avg_ms = Some(ms);
                }
            }
        }
    }

    let summary = match avg_ms {
        Some(ms) => format!("{ms} ms (Kayıp %{loss_pct})"),
        None => format!("Zaman aşımı (Kayıp %{loss_pct})"),
    };

    PingTargetResult {
        label: label.into(),
        host: clean.into(),
        avg_ms,
        loss_pct,
        raw_line: summary,
    }
}
