# ⚡ ExBoost — Hardware-Aware Rust Windows Optimizer

[🇹🇷 Türkçe](README.md) | **🇬🇧 English**

![Version](https://img.shields.io/badge/version-1.1.0-10b981)
![Language](https://img.shields.io/badge/Rust-1.101-orange?logo=rust)
![Platform](https://img.shields.io/badge/platform-Windows-0078d4)
![License](https://img.shields.io/badge/license-MIT-3b82f6)

**ExBoost** is a lightweight, single-EXE portable Windows gaming & system optimizer built in pure **Rust** (`eframe` / `egui`). Instead of applying blind "FPS booster" snake oil, it profiles your actual hardware and guides you with **benchmark-backed, reversible recommendations**.

Every modification is backed up (`exboost_backup.json`) and can be reverted in one click.

---

## Key Features

- **🧭 Hardware-Aware Guided Optimizer:**
  - **Laptop vs Desktop Detection:** Recommends **Balanced** on laptops to avoid thermal throttling during long sessions.
  - **AMD X3D Awareness:** Keeps **Balanced** on X3D CPUs for proper V-Cache core parking.
  - **GPU-Aware HAGS:** Recommends HAGS on modern RTX/RX GPUs (required for Frame Generation), while avoiding unnecessary stutters on older/integrated GPUs.
  - **Fact vs Myth Badges:** Game DVR OFF (`🟢 Real Impact`), Game Mode ON (`🔵 Keep ON`), Raw Mouse Input (`🟢 Esports`), SysMain myth check (`⚪ Leave Default`), and VBS / Core Isolation (`🟡 Optional — Security Trade-off`).
  - **Backup & 1-Click Rollback:** Restore original registry and power plan values anytime.
- **📊 Live Dashboard:** Real-time CPU & RAM sparklines, disk bar, full hardware summary, and optimization score.
- **🧹 Safe Dry-Run Cleaner:** Scan before deleting (`%TEMP%`, `Windows\Temp`, DX/NVIDIA shader caches, browser caches without touching passwords/cookies, Recycle Bin).
- **🚀 Startup Manager:** Safely toggles Windows startup items using `StartupApproved` without deleting registry entries.
- **🌐 Network & DNS:** One-click `ipconfig /flushdns` and latency tester (Cloudflare, Google, Quad9, custom host).
- **💾 Fast Disk Analyzer:** Quickly locates the Top 25 largest files in any folder.
- **🛡 Restore Point & Report Export:** Create a Windows Restore Point and export a `.txt` hardware/audit report (`TR / EN` UI).

---

## Download

Grab the standalone portable executable from [**Releases**](https://github.com/ExperKiller5724/ExBoost/releases/latest).

## Build from Source

```bash
git clone https://github.com/ExperKiller5724/ExBoost.git
cd ExBoost
cargo test
cargo build --release
```

Output: `target/release/exboost.exe`

## License

[MIT](LICENSE)
