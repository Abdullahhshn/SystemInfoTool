use std::time::{Duration, Instant};

use eframe::egui::{self, Align, Color32, Layout, RichText, Stroke, Vec2};
use sysinfo::{Disks, Networks, System};

const BG: Color32 = Color32::from_rgb(13, 15, 18);
const PANEL: Color32 = Color32::from_rgb(22, 25, 29);
const PANEL_2: Color32 = Color32::from_rgb(28, 32, 37);
const BORDER: Color32 = Color32::from_rgb(43, 49, 55);
const TEXT: Color32 = Color32::from_rgb(239, 242, 245);
const MUTED: Color32 = Color32::from_rgb(145, 153, 162);
const ACCENT: Color32 = Color32::from_rgb(28, 205, 166);
const BLUE: Color32 = Color32::from_rgb(93, 194, 245);
const GB: f64 = 1024.0 * 1024.0 * 1024.0;
const MB: f64 = 1024.0 * 1024.0;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([1050.0, 700.0]),
        ..Default::default()
    };

    eframe::run_native(
        "SystemInfoTool",
        options,
        Box::new(|cc| Ok(Box::new(SystemInfoApp::new(cc)))),
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Home,
    Processes,
    Hardware,
    Network,
}

struct ProcessRow {
    name: String,
    pid: u32,
    memory_mb: f64,
    cpu: f32,
}

struct Snapshot {
    host: String,
    os: String,
    cpu: f32,
    ram_used: f64,
    ram_total: f64,
    disk_used: f64,
    disk_total: f64,
    down: f64,
    up: f64,
    process_count: usize,
    processes: Vec<ProcessRow>,
}

struct SystemInfoApp {
    sys: System,
    disks: Disks,
    networks: Networks,
    last_refresh: Instant,
    previous_received: u64,
    previous_transmitted: u64,
    snapshot: Snapshot,
    page: Page,
    process_filter: String,
    network_history: Vec<f32>,
}

impl SystemInfoApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        apply_theme(&cc.egui_ctx);

        let mut sys = System::new_all()
            .or_else(|_| System::new())
            .expect("System başlatılamadı");
        let disks = Disks::new_with_refreshed_list()
            .or_else(|_| Disks::new())
            .expect("Disks başlatılamadı");
        let networks = Networks::new_with_refreshed_list()
            .or_else(|_| Networks::new())
            .expect("Networks başlatılamadı");

        let previous_received = networks.iter().map(|(_, data)| data.received()).sum();
        let previous_transmitted = networks.iter().map(|(_, data)| data.transmitted()).sum();

        std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
        sys.refresh_all();

        let mut app = Self {
            sys,
            disks,
            networks,
            last_refresh: Instant::now(),
            previous_received,
            previous_transmitted,
            snapshot: empty_snapshot(),
            page: Page::Home,
            process_filter: String::new(),
            network_history: vec![0.0; 48],
        };
        app.refresh_live_data();
        app
    }

    fn refresh_live_data(&mut self) {
        let elapsed = self.last_refresh.elapsed().as_secs_f64().max(0.1);
        self.last_refresh = Instant::now();
        self.sys.refresh_all();
        self.disks.refresh(true);
        self.networks.refresh(true);

        let mut received = 0_u64;
        let mut transmitted = 0_u64;
        for (_, data) in &self.networks {
            received = received.saturating_add(data.received());
            transmitted = transmitted.saturating_add(data.transmitted());
        }
        let down = received.saturating_sub(self.previous_received) as f64 / MB / elapsed;
        let up = transmitted.saturating_sub(self.previous_transmitted) as f64 / MB / elapsed;
        self.previous_received = received;
        self.previous_transmitted = transmitted;

        let total_disk: u64 = self.disks.iter().map(|d| d.total_space()).sum();
        let available_disk: u64 = self.disks.iter().map(|d| d.available_space()).sum();
        let used_disk = total_disk.saturating_sub(available_disk);

        let mut processes: Vec<ProcessRow> = self
            .sys
            .processes()
            .iter()
            .map(|(pid, p)| ProcessRow {
                name: p.name().to_string_lossy().into_owned(),
                pid: pid.as_u32(),
                memory_mb: p.memory() as f64 / MB,
                cpu: p.cpu_usage(),
            })
            .collect();
        processes.sort_by(|a, b| b.memory_mb.total_cmp(&a.memory_mb));
        let process_count = processes.len();
        processes.truncate(100);

        self.snapshot = Snapshot {
            host: System::host_name().unwrap_or_else(|_| "Bilinmeyen bilgisayar".to_owned()),
            os: System::long_os_version()
                .unwrap_or_else(|_| "Windows / İşletim sistemi bilgisi".to_owned()),
            cpu: self.sys.global_cpu_usage(),
            ram_used: self.sys.used_memory() as f64 / GB,
            ram_total: self.sys.total_memory() as f64 / GB,
            disk_used: used_disk as f64 / GB,
            disk_total: total_disk as f64 / GB,
            down,
            up,
            process_count,
            processes,
        };

        self.network_history.push((down + up) as f32);
        if self.network_history.len() > 48 {
            self.network_history.remove(0);
        }
    }

    fn header(&self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("SYSTEM MONITOR")
                        .size(10.0)
                        .strong()
                        .color(ACCENT),
                );
                ui.label(
                    RichText::new(match self.page {
                        Page::Home => "Genel Bakış",
                        Page::Processes => "Çalışan İşlemler",
                        Page::Hardware => "Donanım",
                        Page::Network => "Ağ İzleme",
                    })
                    .size(27.0)
                    .strong()
                    .color(TEXT),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new("●  CANLI İZLEME")
                        .size(11.0)
                        .strong()
                        .color(ACCENT),
                );
                ui.add_space(18.0);
                ui.label(RichText::new(&self.snapshot.host).color(MUTED));
            });
        });
    }

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("◈  SYSTEM").size(20.0).strong().color(TEXT));
            ui.label(RichText::new("INFO").size(10.0).strong().color(ACCENT));
        });
        ui.label(RichText::new("DESKTOP MONITOR").size(9.0).color(MUTED));
        ui.add_space(24.0);
        ui.label(
            RichText::new("ÇALIŞMA ALANI")
                .size(10.0)
                .strong()
                .color(MUTED),
        );
        ui.add_space(8.0);
        self.nav_button(ui, "⌂", "Genel Bakış", Page::Home);
        self.nav_button(ui, "▦", "İşlemler", Page::Processes);
        self.nav_button(ui, "▤", "Donanım", Page::Hardware);
        self.nav_button(ui, "⌁", "Ağ İzleme", Page::Network);
        ui.add_space(20.0);
        ui.separator();
        ui.add_space(14.0);
        ui.label(
            RichText::new("SİSTEM DURUMU")
                .size(10.0)
                .strong()
                .color(MUTED),
        );
        ui.add_space(10.0);
        ui.label(RichText::new("●  İzleme aktif").size(12.0).color(ACCENT));
        ui.label(
            RichText::new(format!("{} işlem izleniyor", self.snapshot.process_count))
                .size(11.0)
                .color(MUTED),
        );
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            ui.add_space(10.0);
            ui.label(
                RichText::new("RUST  •  EGUI  •  SYSINFO")
                    .size(9.0)
                    .color(MUTED),
            );
            ui.label(RichText::new("SystemInfoTool v0.2").size(11.0).color(TEXT));
        });
    }

    fn nav_button(&mut self, ui: &mut egui::Ui, icon: &str, label: &str, page: Page) {
        let selected = self.page == page;
        let fill = if selected {
            Color32::from_rgb(24, 53, 49)
        } else {
            Color32::TRANSPARENT
        };
        let stroke = if selected {
            Stroke::new(1.0, Color32::from_rgb(25, 112, 91))
        } else {
            Stroke::NONE
        };
        let response = egui::Frame::default()
            .fill(fill)
            .stroke(stroke)
            .inner_margin(egui::Margin::symmetric(12, 11))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(icon)
                            .size(17.0)
                            .color(if selected { ACCENT } else { MUTED }),
                    );
                    ui.label(
                        RichText::new(label)
                            .size(13.0)
                            .color(if selected { TEXT } else { MUTED }),
                    );
                });
            })
            .response;
        if ui
    .interact(response.rect, ui.scope_id().with(label), egui::Sense::click())
    .clicked()
{
    self.page = page;
}
        ui.add_space(5.0);
    }

    fn metric_card(
        ui: &mut egui::Ui,
        title: &str,
        subtitle: &str,
        value: &str,
        percent: f32,
        color: Color32,
    ) {
        panel(ui, |ui| {
            ui.set_min_height(142.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(title).size(15.0).strong().color(TEXT));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new("● NORMAL").size(9.0).strong().color(ACCENT));
                });
            });
            ui.label(RichText::new(subtitle).size(10.0).color(MUTED));
            ui.add_space(12.0);
            ui.label(RichText::new(value).size(27.0).strong().color(TEXT));
            ui.add_space(8.0);
            ui.add(
                egui::ProgressBar::new(percent.clamp(0.0, 1.0))
                    .desired_height(6.0)
                    .fill(color)
                    .text(""),
            );
            ui.label(
                RichText::new(format!("Kullanım  {:.0}%", percent.clamp(0.0, 1.0) * 100.0))
                    .size(10.0)
                    .color(MUTED),
            );
        });
    }

    fn home_page(&mut self, ui: &mut egui::Ui) {
        ui.columns(3, |cols| {
            Self::metric_card(
                &mut cols[0],
                "İŞLEMCİ",
                "Genel CPU kullanımı",
                &format!("{:.1}%", self.snapshot.cpu),
                self.snapshot.cpu / 100.0,
                BLUE,
            );
            Self::metric_card(
                &mut cols[1],
                "BELLEK",
                "Kullanılan / toplam RAM",
                &format!(
                    "{:.1} / {:.1} GB",
                    self.snapshot.ram_used, self.snapshot.ram_total
                ),
                ratio(self.snapshot.ram_used, self.snapshot.ram_total),
                ACCENT,
            );
            Self::metric_card(
                &mut cols[2],
                "DEPOLAMA",
                "Tüm bağlı diskler",
                &format!(
                    "{:.0} / {:.0} GB",
                    self.snapshot.disk_used, self.snapshot.disk_total
                ),
                ratio(self.snapshot.disk_used, self.snapshot.disk_total),
                Color32::from_rgb(180, 143, 255),
            );
        });
        ui.add_space(12.0);
        ui.columns(2, |cols| {
            panel(&mut cols[0], |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("AĞ TRAFİĞİ").size(15.0).strong().color(TEXT));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!(
                                "↓ {:.2} MB/s    ↑ {:.2} MB/s",
                                self.snapshot.down, self.snapshot.up
                            ))
                            .size(11.0)
                            .color(ACCENT),
                        );
                    });
                });
                ui.label(RichText::new("Anlık toplam ağ trafiği").size(10.0).color(MUTED));
                ui.add_space(8.0);
                sparkline(ui, &self.network_history, Color32::from_rgb(178, 126, 235));
            });
            panel(&mut cols[1], |ui| {
                ui.label(RichText::new("SİSTEM ÖZETİ").size(15.0).strong().color(TEXT));
                ui.add_space(8.0);
                info_row(ui, "Bilgisayar", &self.snapshot.host);
                info_row(ui, "İşletim sistemi", &self.snapshot.os);
                info_row(
                    ui,
                    "Çalışan işlem",
                    &self.snapshot.process_count.to_string(),
                );
                info_row(ui, "İzleme aralığı", "1 saniye");
            });
        });
        ui.add_space(12.0);
        panel(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("EN ÇOK BELLEK KULLANAN İŞLEMLER")
                        .size(15.0)
                        .strong()
                        .color(TEXT),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .link(RichText::new("Tümünü görüntüle  →").color(ACCENT))
                        .clicked()
                    {
                        self.page = Page::Processes;
                    }
                });
            });
            ui.add_space(8.0);
            process_table(ui, &self.snapshot.processes, "");
        });
    }

    fn processes_page(&mut self, ui: &mut egui::Ui) {
        panel(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("İşlem listesi").size(17.0).strong().color(TEXT));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_sized(
                        [250.0, 30.0],
                        egui::TextEdit::singleline(&mut self.process_filter)
                            .hint_text("İşlem ara..."),
                    );
                });
            });
            ui.label(
                RichText::new(format!(
                    "Toplam {} çalışan işlem • Bellek kullanımına göre sıralı",
                    self.snapshot.process_count
                ))
                .size(11.0)
                .color(MUTED),
            );
            ui.add_space(10.0);
            process_table(ui, &self.snapshot.processes, &self.process_filter);
        });
    }

    fn hardware_page(&self, ui: &mut egui::Ui) {
        ui.columns(2, |cols| {
            Self::metric_card(
                &mut cols[0],
                "İŞLEMCİ",
                "Anlık genel kullanım",
                &format!("{:.1}%", self.snapshot.cpu),
                self.snapshot.cpu / 100.0,
                BLUE,
            );
            Self::metric_card(
                &mut cols[1],
                "BELLEK",
                "RAM doluluk oranı",
                &format!(
                    "{:.1} / {:.1} GB",
                    self.snapshot.ram_used, self.snapshot.ram_total
                ),
                ratio(self.snapshot.ram_used, self.snapshot.ram_total),
                ACCENT,
            );
        });
        ui.add_space(12.0);
        panel(ui, |ui| {
            ui.label(
                RichText::new("DEPOLAMA ÖZETİ")
                    .size(15.0)
                    .strong()
                    .color(TEXT),
            );
            ui.add_space(10.0);
            info_row(
                ui,
                "Kullanılan alan",
                &format!("{:.1} GB", self.snapshot.disk_used),
            );
            info_row(
                ui,
                "Toplam kapasite",
                &format!("{:.1} GB", self.snapshot.disk_total),
            );
            info_row(
                ui,
                "Boş alan",
                &format!(
                    "{:.1} GB",
                    (self.snapshot.disk_total - self.snapshot.disk_used).max(0.0)
                ),
            );
        });
        ui.add_space(12.0);
        panel(ui, |ui| {
            ui.label(RichText::new("GPU İZLEME").size(15.0).strong().color(TEXT));
            ui.label(
                RichText::new("GPU sıcaklığı ve kullanımını göstermek için Windows donanım sensörü entegrasyonu henüz eklenmedi. Bu alanda sahte değer gösterilmiyor.")
                    .size(11.0)
                    .color(MUTED),
            );
        });
    }

    fn network_page(&self, ui: &mut egui::Ui) {
        ui.columns(2, |cols| {
            Self::metric_card(
                &mut cols[0],
                "İNDİRME HIZI",
                "Anlık gelen trafik",
                &format!("{:.2} MB/s", self.snapshot.down),
                0.0,
                BLUE,
            );
            Self::metric_card(
                &mut cols[1],
                "YÜKLEME HIZI",
                "Anlık giden trafik",
                &format!("{:.2} MB/s", self.snapshot.up),
                0.0,
                ACCENT,
            );
        });
        ui.add_space(12.0);
        panel(ui, |ui| {
            ui.label(
                RichText::new("CANLI TRAFİK GRAFİĞİ")
                    .size(15.0)
                    .strong()
                    .color(TEXT),
            );
            ui.add_space(10.0);
            sparkline(ui, &self.network_history, Color32::from_rgb(178, 126, 235));
        });
    }
}


impl eframe::App for SystemInfoApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if self.last_refresh.elapsed() >= Duration::from_secs(1) {
            self.refresh_live_data();
        }

        ui.ctx().request_repaint_after(Duration::from_millis(500));

        egui::CentralPanel::default()
            .frame(egui::Frame::default().fill(BG).inner_margin(0.0))
            .show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    egui::Panel::left("sidebar")
    .resizable(false)
    .exact_size(218.0)
    .frame(
        egui::Frame::default()
            .fill(Color32::from_rgb(16, 18, 21))
            .inner_margin(egui::Margin::same(18)),
    )
    .show_inside(ui, |ui| self.sidebar(ui));

                    ui.vertical(|ui| {
                        ui.set_width(ui.available_width());

                        egui::Frame::default()
                            .fill(BG)
                            .inner_margin(egui::Margin::symmetric(24, 20))
                            .show(ui, |ui| {
                                self.header(ui);
                                ui.add_space(18.0);

                                egui::ScrollArea::vertical()
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        match self.page {
                                            Page::Home => self.home_page(ui),
                                            Page::Processes => self.processes_page(ui),
                                            Page::Hardware => self.hardware_page(ui),
                                            Page::Network => self.network_page(ui),
                                        }

                                        ui.add_space(16.0);

                                        ui.with_layout(
                                            Layout::right_to_left(Align::Center),
                                            |ui| {
                                                ui.label(
                                                    RichText::new(
                                                        "SYSTEMINFOTOOL  •  RUST POWERED",
                                                    )
                                                    .size(9.0)
                                                    .color(MUTED),
                                                );
                                            },
                                        );
                                    });
                            });
                    });
                });
            });
    }
}


fn apply_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = PANEL;
    visuals.panel_fill = BG;
    visuals.extreme_bg_color = Color32::from_rgb(10, 12, 14);
    visuals.faint_bg_color = PANEL_2;
    visuals.override_text_color = Some(TEXT);
    visuals.selection.bg_fill = Color32::from_rgb(20, 92, 76);
    visuals.widgets.noninteractive.bg_fill = PANEL;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, MUTED);
    visuals.widgets.inactive.bg_fill = PANEL_2;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(36, 46, 48);
    visuals.widgets.active.bg_fill = Color32::from_rgb(20, 92, 76);
    ctx.set_visuals(visuals);
}

fn panel<R>(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::group(ui.style())
        .fill(PANEL)
        .stroke(Stroke::new(1.0, BORDER))
        .inner_margin(egui::Margin::same(16))
        .show(ui, |ui| add_contents(ui))
        .inner
}

fn info_row(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(11.0).color(MUTED));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(value).size(11.0).strong().color(TEXT));
        });
    });
    ui.add_space(5.0);
}

fn process_table(ui: &mut egui::Ui, processes: &[ProcessRow], filter: &str) {
    egui::Grid::new(ui.scope_id().with("process_table"))
        .num_columns(4)
        .striped(true)
        .spacing(Vec2::new(18.0, 7.0))
        .show(ui, |ui| {
            for heading in ["İŞLEM ADI", "PID", "CPU", "BELLEK"] {
                ui.label(RichText::new(heading).size(10.0).strong().color(MUTED));
            }
            ui.end_row();
            let needle = filter.to_lowercase();
            let mut shown = 0;
            for p in processes {
                if !p.name.to_lowercase().contains(&needle) {
                    continue;
                }
                ui.label(RichText::new(&p.name).size(11.0).color(TEXT));
                ui.label(RichText::new(p.pid.to_string()).size(11.0).color(MUTED));
                ui.label(RichText::new(format!("{:.1}%", p.cpu)).size(11.0).color(MUTED));
                ui.label(
                    RichText::new(format!("{:.1} MB", p.memory_mb))
                        .size(11.0)
                        .color(TEXT),
                );
                ui.end_row();
                shown += 1;
                if shown >= 25 {
                    break;
                }
            }
            if shown == 0 {
                ui.label(RichText::new("Eşleşen işlem bulunamadı.").color(MUTED));
            }
        });
}

fn sparkline(ui: &mut egui::Ui, values: &[f32], color: Color32) {
    let desired = Vec2::new(ui.available_width().max(100.0), 112.0);
    let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
    let painter = ui.painter_at(rect);
    for i in 1..4 {
        let y = rect.top() + rect.height() * i as f32 / 4.0;
        painter.line_segment(
            [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
            Stroke::new(1.0, BORDER),
        );
    }
    if values.len() < 2 {
        return;
    }
    let max = values.iter().copied().fold(1.0_f32, f32::max).max(0.1);
    let points: Vec<egui::Pos2> = values
        .iter()
        .enumerate()
        .map(|(i, value)| {
            let x = rect.left() + rect.width() * i as f32 / (values.len() - 1) as f32;
            let y = rect.bottom() - (value / max).clamp(0.0, 1.0) * (rect.height() - 8.0) - 4.0;
            egui::pos2(x, y)
        })
        .collect();
    painter.add(egui::Shape::line(points, Stroke::new(2.0, color)));
}

fn ratio(used: f64, total: f64) -> f32 {
    if total > 0.0 {
        (used / total) as f32
    } else {
        0.0
    }
}

fn empty_snapshot() -> Snapshot {
    Snapshot {
        host: "".into(),
        os: "".into(),
        cpu: 0.0,
        ram_used: 0.0,
        ram_total: 0.0,
        disk_used: 0.0,
        disk_total: 0.0,
        down: 0.0,
        up: 0.0,
        process_count: 0,
        processes: Vec::new(),
    }
}