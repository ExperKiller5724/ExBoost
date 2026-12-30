#![windows_subsystem = "windows"]

mod cleaner;
mod disk;
mod hardware;
mod network;
mod optimizer;
mod startup;

use cleaner::{build_clean_targets, clean_selected_targets, scan_targets, CleanTarget};
use disk::{find_largest_files, LargeFileEntry};
use eframe::egui::{self, Color32, RichText, Rounding, Stroke, Vec2};
use hardware::{detect_full_hardware, detect_live_metrics, HardwareProfile};
use network::{flush_dns_cache, ping_host, PingTargetResult};
use optimizer::{
    apply_selected_tweaks, compute_guided_tweaks, create_restore_point,
    open_core_isolation_settings, rollback_backup, GuidedTweak, ImpactTier,
};
use startup::{list_startup_entries, open_task_manager_startup, set_startup_enabled, StartupEntry};
use std::collections::VecDeque;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use sysinfo::{Disks, System};

const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Dashboard,
    Guide,
    Cleaner,
    Startup,
    Network,
    Disk,
    About,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lang {
    Tr,
    En,
}

struct ExBoostApp {
    tab: Tab,
    lang: Lang,
    hw: Arc<Mutex<HardwareProfile>>,
    hw_ready: Arc<Mutex<bool>>,
    sys: System,
    disks: Disks,
    last_refresh: Instant,
    cpu_history: VecDeque<f32>,
    ram_history: VecDeque<f32>,

    tweaks: Vec<GuidedTweak>,
    tweak_logs: Vec<String>,

    clean_targets: Vec<CleanTarget>,
    clean_status: String,

    startup_items: Vec<StartupEntry>,
    startup_status: String,

    custom_ping_host: String,
    ping_results: Arc<Mutex<Vec<PingTargetResult>>>,
    ping_busy: Arc<Mutex<bool>>,
    net_status: String,

    disk_root: PathBuf,
    large_files: Arc<Mutex<Vec<LargeFileEntry>>>,
    disk_busy: Arc<Mutex<bool>>,

    about_status: String,
}

impl ExBoostApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        configure_style(&cc.egui_ctx);

        let hw_arc = Arc::new(Mutex::new(HardwareProfile::default()));
        let ready_arc = Arc::new(Mutex::new(false));
        let hw_bg = Arc::clone(&hw_arc);
        let ready_bg = Arc::clone(&ready_arc);

        std::thread::spawn(move || {
            let detected = detect_full_hardware();
            if let Ok(mut guard) = hw_bg.lock() {
                *guard = detected;
            }
            if let Ok(mut r) = ready_bg.lock() {
                *r = true;
            }
        });

        let mut sys = System::new_all();
        let mut disks = Disks::new_with_refreshed_list();
        let mut initial_hw = HardwareProfile::default();
        detect_live_metrics(&mut sys, &mut disks, &mut initial_hw);

        let clean_targets = build_clean_targets();
        let startup_items = list_startup_entries();
        let user_home = std::env::var("USERPROFILE").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from("C:\\"));

        Self {
            tab: Tab::Dashboard,
            lang: Lang::Tr,
            hw: hw_arc,
            hw_ready: ready_arc,
            sys,
            disks,
            last_refresh: Instant::now(),
            cpu_history: VecDeque::from(vec![0.0; 45]),
            ram_history: VecDeque::from(vec![0.0; 45]),
            tweaks: compute_guided_tweaks(&initial_hw),
            tweak_logs: Vec::new(),
            clean_targets,
            clean_status: "Taramak için 'Tara' butonuna tıklayın.".into(),
            startup_items,
            startup_status: String::new(),
            custom_ping_host: "1.1.1.1".into(),
            ping_results: Arc::new(Mutex::new(Vec::new())),
            ping_busy: Arc::new(Mutex::new(false)),
            net_status: String::new(),
            disk_root: user_home,
            large_files: Arc::new(Mutex::new(Vec::new())),
            disk_busy: Arc::new(Mutex::new(false)),
            about_status: String::new(),
        }
    }

    fn tr<'a>(&self, tr_txt: &'a str, en_txt: &'a str) -> &'a str {
        match self.lang {
            Lang::Tr => tr_txt,
            Lang::En => en_txt,
        }
    }

    fn refresh_tweaks(&mut self) {
        if let Ok(hw) = self.hw.lock() {
            self.tweaks = compute_guided_tweaks(&hw);
        }
    }
}

fn configure_style(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = Color32::from_rgb(11, 15, 23);
    visuals.panel_fill = Color32::from_rgb(11, 15, 23);
    visuals.faint_bg_color = Color32::from_rgb(19, 25, 36);
    visuals.extreme_bg_color = Color32::from_rgb(15, 20, 30);
    visuals.widgets.noninteractive.bg_fill = Color32::from_rgb(19, 25, 36);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(35, 45, 65));
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(28, 36, 52);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(42, 56, 80);
    visuals.widgets.active.bg_fill = Color32::from_rgb(16, 185, 129);
    visuals.selection.bg_fill = Color32::from_rgb(16, 185, 129);
    ctx.set_visuals(visuals);
}

fn format_bytes(b: u64) -> String {
    let f = b as f64;
    if f >= 1024.0 * 1024.0 * 1024.0 {
        format!("{:.2} GB", f / (1024.0 * 1024.0 * 1024.0))
    } else if f >= 1024.0 * 1024.0 {
        format!("{:.1} MB", f / (1024.0 * 1024.0))
    } else if f >= 1024.0 {
        format!("{:.0} KB", f / 1024.0)
    } else {
        format!("{b} B")
    }
}

fn card_frame() -> egui::Frame {
    egui::Frame::none()
        .fill(Color32::from_rgb(19, 25, 36))
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(34, 44, 64)))
        .rounding(Rounding::same(10.0))
        .inner_margin(egui::Margin::same(14.0))
}

fn draw_sparkline(ui: &mut egui::Ui, data: &VecDeque<f32>, color: Color32, height: f32) {
    let desired = Vec2::new(ui.available_width(), height);
    let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 6.0, Color32::from_rgb(13, 17, 25));

    if data.len() < 2 {
        return;
    }
    let step = rect.width() / (data.len() - 1) as f32;
    let pts: Vec<egui::Pos2> = data
        .iter()
        .enumerate()
        .map(|(i, val)| {
            let x = rect.left() + i as f32 * step;
            let clamped = val.clamp(0.0, 100.0) / 100.0;
            let y = rect.bottom() - clamped * (rect.height() - 6.0) - 3.0;
            egui::pos2(x, y)
        })
        .collect();
    painter.add(egui::Shape::line(pts, Stroke::new(2.0_f32, color)));
}

impl eframe::App for ExBoostApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.last_refresh.elapsed() >= Duration::from_millis(900) {
            self.last_refresh = Instant::now();
            if let Ok(mut hw) = self.hw.lock() {
                detect_live_metrics(&mut self.sys, &mut self.disks, &mut hw);
                if self.cpu_history.len() >= 45 {
                    self.cpu_history.pop_front();
                }
                self.cpu_history.push_back(hw.cpu_usage);
                let ram_pct = if hw.ram_total_gb > 0.0 {
                    (hw.ram_used_gb / hw.ram_total_gb) * 100.0
                } else {
                    0.0
                };
                if self.ram_history.len() >= 45 {
                    self.ram_history.pop_front();
                }
                self.ram_history.push_back(ram_pct);
            }
            let mut should_refresh = false;
            if let Ok(mut ready) = self.hw_ready.lock() {
                if *ready {
                    *ready = false;
                    should_refresh = true;
                }
            }
            if should_refresh {
                self.refresh_tweaks();
            }
        }
        ctx.request_repaint_after(Duration::from_millis(500));

        // Left Sidebar
        egui::SidePanel::left("sidebar")
            .resizable(false)
            .exact_width(215.0)
            .frame(egui::Frame::none().fill(Color32::from_rgb(15, 20, 30)).inner_margin(egui::Margin::same(14.0)))
            .show(ctx, |ui| {
                ui.add_space(6.0);
                ui.label(RichText::new("⚡ ExBoost").size(22.0).strong().color(Color32::from_rgb(16, 185, 129)));
                ui.label(RichText::new("Rust Hardware Optimizer v1.0").size(11.0).color(Color32::from_rgb(148, 163, 184)));
                ui.add_space(18.0);

                let nav_items = [
                    (Tab::Dashboard, self.tr("📊  Pano & Donanım", "📊  Dashboard")),
                    (Tab::Guide, self.tr("🧭  Akıllı Rehber", "🧭  Smart Guide")),
                    (Tab::Cleaner, self.tr("🧹  Temizleyici", "🧹  Cleaner")),
                    (Tab::Startup, self.tr("🚀  Başlangıç", "🚀  Startup")),
                    (Tab::Network, self.tr("🌐  Ağ & DNS", "🌐  Network & DNS")),
                    (Tab::Disk, self.tr("💾  Disk Analiz", "💾  Disk Analyzer")),
                    (Tab::About, self.tr("⚙  Rapor & Hakkında", "⚙  Report & About")),
                ];

                for (t, label) in nav_items {
                    let active = self.tab == t;
                    let fill = if active {
                        Color32::from_rgb(16, 185, 129)
                    } else {
                        Color32::TRANSPARENT
                    };
                    let txt_col = if active { Color32::BLACK } else { Color32::from_rgb(226, 232, 240) };
                    let btn = egui::Button::new(RichText::new(label).size(13.5).strong().color(txt_col))
                        .fill(fill)
                        .min_size(Vec2::new(ui.available_width(), 36.0))
                        .rounding(8.0);
                    if ui.add(btn).clicked() {
                        self.tab = t;
                        if t == Tab::Guide {
                            self.refresh_tweaks();
                        }
                    }
                    ui.add_space(4.0);
                }

                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.label(RichText::new("ExperKiller5724/ExBoost").size(10.5).color(Color32::from_rgb(100, 116, 139)));
                    ui.horizontal(|ui| {
                        if ui.selectable_label(self.lang == Lang::Tr, "TR").clicked() {
                            self.lang = Lang::Tr;
                        }
                        if ui.selectable_label(self.lang == Lang::En, "EN").clicked() {
                            self.lang = Lang::En;
                        }
                    });
                });
            });

        // Main Content
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(Color32::from_rgb(11, 15, 23)).inner_margin(egui::Margin::same(18.0)))
            .show(ctx, |ui| match self.tab {
                Tab::Dashboard => self.ui_dashboard(ui),
                Tab::Guide => self.ui_guide(ui),
                Tab::Cleaner => self.ui_cleaner(ui),
                Tab::Startup => self.ui_startup(ui),
                Tab::Network => self.ui_network(ui),
                Tab::Disk => self.ui_disk(ui),
                Tab::About => self.ui_about(ui),
            });
    }
}

impl ExBoostApp {
    fn ui_dashboard(&mut self, ui: &mut egui::Ui) {
        let hw = self.hw.lock().map(|g| g.clone()).unwrap_or_default();
        let optimal_count = self.tweaks.iter().filter(|t| t.is_already_optimal).count();
        let total_tweaks = self.tweaks.len().max(1);
        let score = (optimal_count * 100) / total_tweaks;

        ui.horizontal(|ui| {
            ui.heading(RichText::new(self.tr("Sistem & Donanım Panosu", "System & Hardware Dashboard")).size(22.0).strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(format!("Optimizasyon Skoru: %{score}")).size(14.0).strong().color(Color32::from_rgb(16, 185, 129)));
            });
        });
        ui.label(RichText::new(&hw.tier_label).size(12.5).color(Color32::from_rgb(96, 165, 250)));
        ui.add_space(12.0);

        // Live metrics row
        ui.columns(3, |cols| {
            card_frame().show(&mut cols[0], |ui| {
                ui.label(RichText::new("CPU Kullanımı").size(12.0).color(Color32::GRAY));
                ui.label(RichText::new(format!("{:.1}%", hw.cpu_usage)).size(24.0).strong().color(Color32::from_rgb(59, 130, 246)));
                draw_sparkline(ui, &self.cpu_history, Color32::from_rgb(59, 130, 246), 46.0);
            });
            card_frame().show(&mut cols[1], |ui| {
                ui.label(RichText::new("RAM Kullanımı").size(12.0).color(Color32::GRAY));
                ui.label(RichText::new(format!("{:.1} / {:.1} GB", hw.ram_used_gb, hw.ram_total_gb)).size(24.0).strong().color(Color32::from_rgb(16, 185, 129)));
                draw_sparkline(ui, &self.ram_history, Color32::from_rgb(16, 185, 129), 46.0);
            });
            card_frame().show(&mut cols[2], |ui| {
                ui.label(RichText::new("Disk (C:)").size(12.0).color(Color32::GRAY));
                ui.label(RichText::new(format!("{:.0} GB Boş", hw.disk_free_gb)).size(24.0).strong().color(Color32::from_rgb(245, 158, 11)));
                let used_frac = if hw.disk_total_gb > 0.0 {
                    (hw.disk_total_gb - hw.disk_free_gb) / hw.disk_total_gb
                } else {
                    0.0
                };
                ui.add_space(10.0);
                ui.add(egui::ProgressBar::new(used_frac).text(format!("{:.0} / {:.0} GB", hw.disk_total_gb - hw.disk_free_gb, hw.disk_total_gb)));
                ui.add_space(14.0);
            });
        });

        ui.add_space(12.0);
        card_frame().show(ui, |ui| {
            ui.label(RichText::new(self.tr("Algılanan Donanım Profili", "Detected Hardware Profile")).size(15.0).strong());
            ui.add_space(6.0);
            egui::Grid::new("hw_grid").num_columns(2).spacing([20.0, 6.0]).show(ui, |ui| {
                ui.label(RichText::new("İşlemci (CPU):").color(Color32::GRAY));
                ui.label(format!("{} ({} çekirdek / {} iş parçacığı)", hw.cpu_name, hw.cpu_cores, hw.cpu_threads));
                ui.end_row();
                ui.label(RichText::new("Ekran Kartı (GPU):").color(Color32::GRAY));
                ui.label(format!("{} ({})", hw.gpu_name, hw.gpu_vendor));
                ui.end_row();
                ui.label(RichText::new("Sistem Türü & Disk:").color(Color32::GRAY));
                ui.label(format!("{}  •  {}", if hw.is_laptop { "Laptop (Batarya)" } else { "Masaüstü" }, hw.primary_disk_type));
                ui.end_row();
                ui.label(RichText::new("İşletim Sistemi:").color(Color32::GRAY));
                ui.label(format!("{}  •  Uptime: {:.1} saat", hw.os_name, hw.uptime_hours));
                ui.end_row();
            });
        });

        ui.add_space(12.0);
        ui.horizontal(|ui| {
            if ui.button(RichText::new("🧭 Donanıma Özel Rehbere Git").size(14.0)).clicked() {
                self.refresh_tweaks();
                self.tab = Tab::Guide;
            }
            if ui.button(RichText::new("🧹 Hızlı Temizlik Tara").size(14.0)).clicked() {
                scan_targets(&mut self.clean_targets);
                let total: u64 = self.clean_targets.iter().map(|t| t.bytes_found).sum();
                self.clean_status = format!("Bulunan temizlenebilir alan: {}", format_bytes(total));
                self.tab = Tab::Cleaner;
            }
        });
    }

    fn ui_guide(&mut self, ui: &mut egui::Ui) {
        let hw = self.hw.lock().map(|g| g.clone()).unwrap_or_default();
        ui.heading(RichText::new(self.tr("Akıllı Donanım Rehberi (Benchmark Destekli)", "Smart Hardware Guide (Benchmark-Backed)")).size(21.0).strong());
        ui.label(RichText::new(format!("Profil: {} — Her ayarın yanında gerçek etkisi ve donanım gerekçesi yer alır.", hw.tier_label)).size(12.0).color(Color32::GRAY));
        ui.add_space(10.0);

        ui.horizontal(|ui| {
            if ui.add(egui::Button::new(RichText::new("⚡ Seçilenleri Uygula").strong().color(Color32::BLACK)).fill(Color32::from_rgb(16, 185, 129))).clicked() {
                self.tweak_logs = apply_selected_tweaks(&self.tweaks, &hw);
                self.refresh_tweaks();
            }
            if ui.button("♻ Tümünü Geri Al (Rollback)").clicked() {
                self.tweak_logs = rollback_backup();
                self.refresh_tweaks();
            }
            if ui.button("🔄 Yeniden Tara").clicked() {
                self.refresh_tweaks();
            }
        });
        ui.add_space(10.0);

        egui::ScrollArea::vertical().max_height(ui.available_height() - 105.0).show(ui, |ui| {
            for t in &mut self.tweaks {
                card_frame().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if t.can_auto_apply {
                            ui.checkbox(&mut t.selected, "");
                        }
                        let (badge, bcol) = match t.impact {
                            ImpactTier::RealBoost => ("🟢 Gerçek Etki", Color32::from_rgb(16, 185, 129)),
                            ImpactTier::RecommendedOn => ("🔵 Doğru Ayar", Color32::from_rgb(59, 130, 246)),
                            ImpactTier::OptionalSec => ("🟡 İsteğe Bağlı", Color32::from_rgb(245, 158, 11)),
                            ImpactTier::MythSkip => ("⚪ Efsane / Dokunma", Color32::from_rgb(148, 163, 184)),
                        };
                        ui.label(RichText::new(badge).size(11.5).strong().color(bcol));
                        ui.label(RichText::new(if self.lang == Lang::Tr { t.title_tr } else { t.title_en }).size(14.5).strong());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let st_col = if t.is_already_optimal { Color32::from_rgb(16, 185, 129) } else { Color32::from_rgb(245, 158, 11) };
                            ui.label(RichText::new(format!("Durum: {}", t.current_state_tr)).size(12.0).color(st_col));
                        });
                    });
                    ui.label(RichText::new(if self.lang == Lang::Tr { &t.reason_tr } else { &t.reason_en }).size(12.0).color(Color32::from_rgb(203, 213, 225)));
                    if t.id == "vbs_hvci" {
                        ui.add_space(4.0);
                        if ui.button("🛡 Windows Çekirdek Yalıtımı Ayarını Aç").clicked() {
                            open_core_isolation_settings();
                        }
                    }
                });
                ui.add_space(6.0);
            }
        });

        if !self.tweak_logs.is_empty() {
            ui.add_space(6.0);
            card_frame().show(ui, |ui| {
                for line in &self.tweak_logs {
                    ui.label(RichText::new(line).size(12.0));
                }
            });
        }
    }

    fn ui_cleaner(&mut self, ui: &mut egui::Ui) {
        ui.heading(RichText::new(self.tr("Güvenli Sistem Temizleyici", "Safe System Cleaner")).size(21.0).strong());
        ui.label(RichText::new("Önce 'Tara' ile ne kadar yer açılacağını görün. Şifreler, çerezler ve kişisel dosyalar ASLA silinmez.").size(12.0).color(Color32::GRAY));
        ui.add_space(10.0);

        ui.horizontal(|ui| {
            if ui.add(egui::Button::new(RichText::new("🔍 Tara").strong().color(Color32::BLACK)).fill(Color32::from_rgb(59, 130, 246))).clicked() {
                scan_targets(&mut self.clean_targets);
                let total: u64 = self.clean_targets.iter().map(|t| t.bytes_found).sum();
                self.clean_status = format!("Bulunan temizlenebilir alan: {}", format_bytes(total));
            }
            if ui.add(egui::Button::new(RichText::new("🧹 Seçilenleri Temizle").strong().color(Color32::BLACK)).fill(Color32::from_rgb(16, 185, 129))).clicked() {
                let res = clean_selected_targets(&self.clean_targets);
                scan_targets(&mut self.clean_targets);
                self.clean_status = format!(
                    "✅ {} dosya temizlendi ({} kazanıldı, {} kullanımda/kilitli atlandı).",
                    res.removed_files,
                    format_bytes(res.freed_bytes),
                    res.skipped_locked
                );
            }
            ui.label(RichText::new(&self.clean_status).color(Color32::from_rgb(16, 185, 129)));
        });
        ui.add_space(10.0);

        egui::ScrollArea::vertical().show(ui, |ui| {
            for t in &mut self.clean_targets {
                card_frame().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut t.selected, "");
                        ui.label(RichText::new(if self.lang == Lang::Tr { t.name_tr } else { t.name_en }).size(14.0).strong());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let info = if t.is_recycle_bin {
                                "Geri Dönüşüm".into()
                            } else {
                                format!("{} ({} dosya)", format_bytes(t.bytes_found), t.files_found)
                            };
                            ui.label(RichText::new(info).color(Color32::from_rgb(96, 165, 250)));
                        });
                    });
                    ui.label(RichText::new(if self.lang == Lang::Tr { t.desc_tr } else { t.desc_en }).size(12.0).color(Color32::GRAY));
                });
                ui.add_space(6.0);
            }
        });
    }

    fn ui_startup(&mut self, ui: &mut egui::Ui) {
        ui.heading(RichText::new(self.tr("Başlangıç Yöneticisi (Startup)", "Startup Manager")).size(21.0).strong());
        ui.label(RichText::new("Windows Görev Yöneticisi ile aynı güvenli yöntemi (StartupApproved) kullanır; kayıtları silmeden açıp kapatır.").size(12.0).color(Color32::GRAY));
        ui.add_space(8.0);

        ui.horizontal(|ui| {
            if ui.button("🔄 Listeyi Yenile").clicked() {
                self.startup_items = list_startup_entries();
            }
            if ui.button("📋 Görev Yöneticisi Başlangıç'ı Aç").clicked() {
                open_task_manager_startup();
            }
            if !self.startup_status.is_empty() {
                ui.label(RichText::new(&self.startup_status).color(Color32::from_rgb(16, 185, 129)));
            }
        });
        ui.add_space(8.0);

        let mut toggle_idx: Option<(usize, bool)> = None;
        egui::ScrollArea::vertical().show(ui, |ui| {
            for (idx, item) in self.startup_items.iter().enumerate() {
                card_frame().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let st_txt = if item.enabled { "🟢 Açık" } else { "⚫ Kapalı" };
                        ui.label(RichText::new(st_txt).size(12.0));
                        ui.label(RichText::new(&item.name).size(13.5).strong());
                        ui.label(RichText::new(format!("[{}]", item.scope)).size(11.0).color(Color32::GRAY));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let btn_txt = if item.enabled { "Devre Dışı Bırak" } else { "Etkinleştir" };
                            if ui.button(btn_txt).clicked() {
                                toggle_idx = Some((idx, !item.enabled));
                            }
                        });
                    });
                    ui.label(RichText::new(&item.command).size(11.0).color(Color32::GRAY));
                });
                ui.add_space(5.0);
            }
        });

        if let Some((idx, new_state)) = toggle_idx {
            if let Some(entry) = self.startup_items.get(idx) {
                match set_startup_enabled(entry, new_state) {
                    Ok(()) => {
                        self.startup_status = format!("✅ '{}' güncellendi.", entry.name);
                        self.startup_items = list_startup_entries();
                    }
                    Err(e) => self.startup_status = format!("⚠ {e}"),
                }
            }
        }
    }

    fn ui_network(&mut self, ui: &mut egui::Ui) {
        ui.heading(RichText::new(self.tr("Ağ & DNS Araçları", "Network & DNS Tools")).size(21.0).strong());
        ui.add_space(8.0);

        card_frame().show(ui, |ui| {
            ui.horizontal(|ui| {
                if ui.add(egui::Button::new(RichText::new("🧹 DNS Önbelleği Temizle").strong().color(Color32::BLACK)).fill(Color32::from_rgb(16, 185, 129))).clicked() {
                    match flush_dns_cache() {
                        Ok(msg) => self.net_status = format!("✅ {msg}"),
                        Err(e) => self.net_status = format!("⚠ {e}"),
                    }
                }
                ui.label(RichText::new(&self.net_status).color(Color32::from_rgb(96, 165, 250)));
            });
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.label("Özel Sunucu:");
                ui.text_edit_singleline(&mut self.custom_ping_host);
                let busy = *self.ping_busy.lock().unwrap();
                ui.add_enabled_ui(!busy, |ui| {
                    if ui.button("📡 Ping Testi Başlat").clicked() {
                        let host = self.custom_ping_host.clone();
                        let res_arc = Arc::clone(&self.ping_results);
                        let busy_arc = Arc::clone(&self.ping_busy);
                        *busy_arc.lock().unwrap() = true;
                        std::thread::spawn(move || {
                            let targets = vec![
                                ("Cloudflare DNS", "1.1.1.1"),
                                ("Google DNS", "8.8.8.8"),
                                ("Quad9 DNS", "9.9.9.9"),
                                ("Özel Hedef", host.as_str()),
                            ];
                            let mut out = Vec::new();
                            for (lbl, h) in targets {
                                if !h.trim().is_empty() {
                                    out.push(ping_host(lbl, h));
                                }
                            }
                            *res_arc.lock().unwrap() = out;
                            *busy_arc.lock().unwrap() = false;
                        });
                    }
                });
                if busy {
                    ui.spinner();
                }
            });
        });
        ui.add_space(10.0);

        let results = self.ping_results.lock().unwrap().clone();
        for r in results {
            card_frame().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&r.label).strong());
                    ui.label(RichText::new(format!("({})", r.host)).color(Color32::GRAY));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let col = match r.avg_ms {
                            Some(ms) if ms < 40 => Color32::from_rgb(16, 185, 129),
                            Some(ms) if ms < 90 => Color32::from_rgb(245, 158, 11),
                            _ => Color32::from_rgb(239, 68, 68),
                        };
                        ui.label(RichText::new(&r.raw_line).strong().color(col));
                    });
                });
            });
            ui.add_space(5.0);
        }
    }

    fn ui_disk(&mut self, ui: &mut egui::Ui) {
        ui.heading(RichText::new(self.tr("Hızlı Disk Analizi (En Büyük Dosyalar)", "Fast Disk Analyzer (Largest Files)")).size(21.0).strong());
        ui.add_space(8.0);

        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("Klasör: {}", self.disk_root.display())).color(Color32::from_rgb(203, 213, 225)));
            if ui.button("📁 Klasör Seç...").clicked() {
                if let Some(p) = rfd::FileDialog::new().set_directory(&self.disk_root).pick_folder() {
                    self.disk_root = p;
                }
            }
            let busy = *self.disk_busy.lock().unwrap();
            ui.add_enabled_ui(!busy, |ui| {
                if ui.add(egui::Button::new(RichText::new("🔍 En Büyük 25 Dosyayı Bul").strong().color(Color32::BLACK)).fill(Color32::from_rgb(16, 185, 129))).clicked() {
                    let root = self.disk_root.clone();
                    let out_arc = Arc::clone(&self.large_files);
                    let busy_arc = Arc::clone(&self.disk_busy);
                    *busy_arc.lock().unwrap() = true;
                    std::thread::spawn(move || {
                        let found = find_largest_files(&root, 25);
                        *out_arc.lock().unwrap() = found;
                        *busy_arc.lock().unwrap() = false;
                    });
                }
            });
            if busy {
                ui.spinner();
            }
        });
        ui.add_space(8.0);

        let files = self.large_files.lock().unwrap().clone();
        egui::ScrollArea::vertical().show(ui, |ui| {
            for f in files {
                card_frame().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format_bytes(f.size_bytes)).strong().color(Color32::from_rgb(245, 158, 11)));
                        ui.label(RichText::new(&f.name).strong());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Klasörde Göster").clicked() {
                                let _ = Command::new("explorer")
                                    .args(["/select,", &f.path.to_string_lossy()])
                                    .creation_flags(CREATE_NO_WINDOW)
                                    .spawn();
                            }
                        });
                    });
                    ui.label(RichText::new(f.path.to_string_lossy()).size(11.0).color(Color32::GRAY));
                });
                ui.add_space(5.0);
            }
        });
    }

    fn ui_about(&mut self, ui: &mut egui::Ui) {
        let hw = self.hw.lock().map(|g| g.clone()).unwrap_or_default();
        ui.heading(RichText::new("ExBoost — Rapor, Yedek & Hakkında").size(21.0).strong());
        ui.add_space(10.0);

        card_frame().show(ui, |ui| {
            ui.label(RichText::new("Güvenlik & Yedekleme").size(15.0).strong());
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("🛡 Sistem Geri Yükleme Noktası Al").clicked() {
                    match create_restore_point() {
                        Ok(m) => self.about_status = format!("✅ {m}"),
                        Err(e) => self.about_status = format!("⚠ {e}"),
                    }
                }
                if ui.button("📄 Sistem Raporu Kaydet (.txt)").clicked() {
                    if let Some(path) = rfd::FileDialog::new().set_file_name("exboost_rapor.txt").save_file() {
                        let mut report = format!(
                            "ExBoost v1.0 Sistem Raporu\nProfil: {}\nCPU: {} ({}c/{}t)\nGPU: {}\nRAM: {:.1}/{:.1} GB\nOS: {}\n\nAyarlar:\n",
                            hw.tier_label, hw.cpu_name, hw.cpu_cores, hw.cpu_threads, hw.gpu_name, hw.ram_used_gb, hw.ram_total_gb, hw.os_name
                        );
                        for t in &self.tweaks {
                            report.push_str(&format!("- {}: {} ({})\n", t.title_tr, t.current_state_tr, t.reason_tr));
                        }
                        if std::fs::write(&path, report).is_ok() {
                            self.about_status = format!("✅ Rapor kaydedildi: {}", path.display());
                        }
                    }
                }
            });
            if !self.about_status.is_empty() {
                ui.add_space(6.0);
                ui.label(RichText::new(&self.about_status).color(Color32::from_rgb(16, 185, 129)));
            }
        });
        ui.add_space(10.0);

        card_frame().show(ui, |ui| {
            ui.label(RichText::new("ExBoost v1.0.0 — MIT Lisansı").size(14.0).strong());
            ui.label("Geliştirici: ExperKiller5724");
            ui.label("GitHub: https://github.com/ExperKiller5724/ExBoost");
            ui.label("Sahte 'RAM booster' veya tehlikeli sistem dosyası silme içermez. Tüm değişiklikler yedeklenir ve tek tıkla geri alınabilir.");
        });
    }
}

fn load_app_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../assets/app_icon.ico");
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

fn main() -> eframe::Result<()> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1040.0, 700.0])
        .with_min_inner_size([860.0, 560.0])
        .with_title("ExBoost — Donanıma Özel Rust Optimizasyon Aracı");
    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "ExBoost",
        options,
        Box::new(|cc| Ok(Box::new(ExBoostApp::new(cc)))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guided_tweaks_adapt_to_laptop_and_x3d() {
        let mut laptop = HardwareProfile::default();
        laptop.is_laptop = true;
        laptop.gpu_vendor = "NVIDIA".into();
        laptop.gpu_name = "NVIDIA GeForce RTX 4060 Laptop GPU".into();
        laptop.supports_hags_well = true;
        laptop.ram_total_gb = 16.0;

        let tweaks = compute_guided_tweaks(&laptop);
        let power = tweaks.iter().find(|t| t.id == "power_plan").unwrap();
        assert!(power.target_label_tr.contains("Laptop"));
        let hags = tweaks.iter().find(|t| t.id == "hags").unwrap();
        assert_eq!(hags.target_label_tr, "Aç (Önerilen)");

        let mut desktop_x3d = HardwareProfile::default();
        desktop_x3d.is_laptop = false;
        desktop_x3d.is_amd_x3d = true;
        desktop_x3d.ram_total_gb = 32.0;
        let tweaks_x3d = compute_guided_tweaks(&desktop_x3d);
        let power_x3d = tweaks_x3d.iter().find(|t| t.id == "power_plan").unwrap();
        assert!(power_x3d.target_label_tr.contains("X3D"));
    }

    #[test]
    fn clean_targets_build_safely() {
        let targets = build_clean_targets();
        assert!(!targets.is_empty());
        assert!(targets.iter().any(|t| t.id == "win_temp"));
        assert!(targets.iter().any(|t| t.id == "recycle_bin"));
    }
}
