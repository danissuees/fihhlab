pub mod drums_ui;
pub mod synth_ui;
pub mod views;

use crate::drums::{DrumPreset, DRUM_BANKS, DRUM_STEPS, DRUM_VOICES};
use crate::types::{
    projects_dir, AudioClip, ChordQuality, ExportFormat, TrackFxSettings, TransportCmd, UiTelemetry,
    MAX_TRACKS, STRUM_STRINGS,
};
use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, Pos2, Rect, Sense, Stroke, Vec2};
use jack::Client;
use rtrb::{Consumer, Producer};
use std::f32::consts::PI;
use std::time::{Duration, Instant};

#[derive(PartialEq, Clone, Copy)]
pub enum ScreenTab {
    Tape,
    Tracks,
    Rack,
    Synth,
    Drums,
    Keys,
}

#[derive(PartialEq, Clone, Copy)]
pub enum LauncherTab {
    New,
    Load,
    Settings,
}

pub const TE_CHASSIS: Color32 = Color32::from_rgb(214, 217, 222);
pub const TE_PANEL_DARK: Color32 = Color32::from_rgb(24, 25, 29);
pub const TE_OLED_BG: Color32 = Color32::from_rgb(6, 7, 9);
pub const TE_ORANGE: Color32 = Color32::from_rgb(255, 92, 36);
pub const TE_CYAN: Color32 = Color32::from_rgb(76, 224, 255);
pub const TE_MINT: Color32 = Color32::from_rgb(74, 232, 138);
pub const TE_AMBER: Color32 = Color32::from_rgb(255, 184, 77);
pub const TE_CORAL: Color32 = Color32::from_rgb(255, 107, 139);
pub const TE_VIOLET: Color32 = Color32::from_rgb(192, 132, 252);

pub const TRACK_COLORS: [Color32; MAX_TRACKS] = [
    Color32::from_rgb(76, 224, 255),  // T01: Cian
    Color32::from_rgb(255, 184, 77),  // T02: Ámbar
    Color32::from_rgb(74, 232, 138),  // T03: Menta
    Color32::from_rgb(255, 107, 139), // T04: Coral
    Color32::from_rgb(192, 132, 252), // T05: Violeta
    Color32::from_rgb(255, 92, 36),   // T06: Naranja
    Color32::from_rgb(250, 230, 85),  // T07: Amarillo
    Color32::from_rgb(94, 234, 212),  // T08: Turquesa
    Color32::from_rgb(244, 114, 182), // T09: Magenta
    Color32::from_rgb(163, 230, 53),  // T10: Lima
    Color32::from_rgb(96, 165, 250),  // T11: Azul cielo
    Color32::from_rgb(251, 146, 60),  // T12: Mandarina
];

pub struct FihhlabApp {
    pub cmd_tx: Producer<TransportCmd>,
    pub ui_rx: Consumer<UiTelemetry>,
    pub telemetry: UiTelemetry,
    pub sample_rate: f32,
    pub reel_angle: f32,
    pub current_tab: ScreenTab,
    pub jack_ctrl: Client,
    pub available_inputs: Vec<String>,
    pub available_outputs: Vec<String>,
    pub selected_input: String,
    pub selected_out_l: String,
    pub selected_out_r: String,
    pub show_audio_settings: bool,
    pub show_launcher: bool,
    pub launcher_tab: LauncherTab,
    pub launcher_track_choice: usize,
    pub show_export_modal: bool,
    pub export_filename: String,
    pub export_format: ExportFormat,
    pub show_save_modal: bool,
    pub show_load_modal: bool,
    pub project_filename: String,
    pub overwrite_confirmed: bool,
    pub available_fihh_files: Vec<String>,
    pub show_close_confirm: bool,
    pub allow_quit: bool,
    pub snap_enabled: bool,
    pub ruler_drag_start_bar: Option<usize>,
    pub context_menu_target: Option<(usize, usize)>,
    pub selected_audio_clip_id: Option<usize>,
    pub copied_audio_clip: Option<AudioClip>,
    pub dragging_clip_offset: Option<(usize, usize)>,
    pub looping_clip_id: Option<usize>,
    pub rack_selected_track: usize,
    pub track_fx_ui: [TrackFxSettings; MAX_TRACKS],
    pub master_drive_ui: f32,
    pub master_grain_ui: f32,
    pub master_speed_ui: f32,
    pub chord_root: i32,
    pub chord_quality: ChordQuality,
    pub chord_held_ui: bool,
    pub last_strummed_string: Option<usize>,
    pub string_flash: [f32; STRUM_STRINGS],
    pub synth_vol: f32,
    pub synth_rel: f32,
    pub synth_color: f32,
    pub synth_detune: f32,
    pub drum_active_slot: usize,
    pub drum_slot_presets: [DrumPreset; DRUM_BANKS],
    pub drum_slot_patterns: [[[u8; DRUM_STEPS]; DRUM_VOICES]; DRUM_BANKS],
    pub drum_preset: DrumPreset,
    pub drum_pattern: [[u8; DRUM_STEPS]; DRUM_VOICES],
    pub drum_edit_bar: usize,
    pub drum_tone: f32,
    pub drum_swing: f32,
    pub drum_vol: f32,
    pub bpm_ui: f32,
    pub status_msg: String,
    pub status_timer: Option<Instant>,
}

impl FihhlabApp {
    pub fn set_banner(&mut self, msg: impl Into<String>) {
        self.status_msg = msg.into();
        self.status_timer = Some(Instant::now());
    }

    pub fn switch_tab(&mut self, next_tab: ScreenTab) {
        if self.current_tab != next_tab {
            self.current_tab = next_tab;
            let _ = self
                .cmd_tx
                .push(TransportCmd::SetSynthFocus(next_tab == ScreenTab::Synth));
            let _ = self
                .cmd_tx
                .push(TransportCmd::SetDrumsFocus(next_tab == ScreenTab::Drums));
        }
    }

    pub fn scan_fihh_projects(&mut self) {
        self.available_fihh_files.clear();
        let dir = projects_dir();
        let mut items_with_time: Vec<(String, std::time::SystemTime)> = Vec::new();

        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                if let Some(name) = entry.file_name().to_str() {
                    if name.ends_with(".fihh") {
                        let mtime = entry
                            .metadata()
                            .and_then(|m| m.modified())
                            .unwrap_or(std::time::UNIX_EPOCH);
                        items_with_time.push((name.to_string(), mtime));
                    }
                }
            }
        }
        items_with_time.sort_by(|a, b| b.1.cmp(&a.1));
        self.available_fihh_files = items_with_time.into_iter().map(|(n, _)| n).collect();
    }

    pub fn check_name_collision(&self, raw_name: &str) -> Option<String> {
        let trimmed = raw_name.trim();
        if trimmed.is_empty() {
            return None;
        }
        let target_fname = if trimmed.ends_with(".fihh") {
            trimmed.to_string()
        } else {
            format!("{}.fihh", trimmed)
        };
        let is_same_open = self
            .telemetry
            .current_project_file
            .as_deref()
            .map(|cur| cur == target_fname)
            .unwrap_or(false);
        if is_same_open {
            return None;
        }
        if projects_dir().join(&target_fname).exists() {
            Some(target_fname)
        } else {
            None
        }
    }

    pub fn setup_pixel_font(ctx: &egui::Context) {
        let mut fonts = FontDefinitions::default();
        fonts.font_data.insert(
            "pixel_font".to_owned(),
            std::sync::Arc::new(FontData::from_static(include_bytes!("../../assets/pixel.ttf"))),
        );
        fonts
            .families
            .entry(FontFamily::Monospace)
            .or_default()
            .insert(0, "pixel_font".to_owned());
        fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .insert(0, "pixel_font".to_owned());
        ctx.set_fonts(fonts);
    }

    pub fn note_name(midi: i32) -> &'static str {
        match midi % 12 {
            0 => "C",
            1 => "C#",
            2 => "D",
            3 => "D#",
            4 => "E",
            5 => "F",
            6 => "F#",
            7 => "G",
            8 => "G#",
            9 => "A",
            10 => "A#",
            _ => "B",
        }
    }

    pub fn refresh_audio_ports(&mut self) {
        self.available_inputs = self
            .jack_ctrl
            .ports(None, None, jack::PortFlags::IS_OUTPUT)
            .into_iter()
            .filter(|p| !p.starts_with("fihhlab:"))
            .collect();

        self.available_outputs = self
            .jack_ctrl
            .ports(None, None, jack::PortFlags::IS_INPUT)
            .into_iter()
            .filter(|p| !p.starts_with("fihhlab:"))
            .collect();
    }

    pub fn apply_audio_routing(&mut self) {
        for inp in &self.available_inputs {
            let _ = self.jack_ctrl.disconnect_ports_by_name(inp, "fihhlab:in_mono");
        }
        if !self.selected_input.is_empty() {
            let _ = self
                .jack_ctrl
                .connect_ports_by_name(&self.selected_input, "fihhlab:in_mono");
        }

        for outp in &self.available_outputs {
            let _ = self.jack_ctrl.disconnect_ports_by_name("fihhlab:out_l", outp);
            let _ = self.jack_ctrl.disconnect_ports_by_name("fihhlab:out_r", outp);
        }
        if !self.selected_out_l.is_empty() {
            let _ = self
                .jack_ctrl
                .connect_ports_by_name("fihhlab:out_l", &self.selected_out_l);
        }
        if !self.selected_out_r.is_empty() {
            let _ = self
                .jack_ctrl
                .connect_ports_by_name("fihhlab:out_r", &self.selected_out_r);
        }
        self.set_banner("I/O ROUTED");
    }

    pub fn te_button(ui: &mut egui::Ui, label: &str, active: bool, led_color: Color32) -> egui::Response {
        let fill = if active {
            led_color
        } else {
            Color32::from_rgb(238, 240, 244)
        };
        let text_col = if active {
            Color32::BLACK
        } else {
            Color32::from_rgb(30, 32, 38)
        };
        let btn = egui::Button::new(egui::RichText::new(label).monospace().size(10.5).color(text_col))
            .fill(fill)
            .stroke(Stroke::new(1.2, Color32::from_rgb(130, 134, 142)))
            .corner_radius(5.0);
        let resp = ui.add(btn);
        if resp.has_focus() {
            resp.surrender_focus();
        }
        resp
    }

    pub fn rotary_knob(
        ui: &mut egui::Ui,
        label: &str,
        value: &mut f32,
        min: f32,
        max: f32,
        accent: Color32,
        enabled: bool,
        size: f32,
    ) -> bool {
        let mut changed = false;
        let active_col = if enabled { accent } else { Color32::from_gray(90) };

        ui.vertical_centered(|ui| {
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::drag());
            if response.dragged() {
                let delta = -response.drag_delta().y * ((max - min) / 140.0);
                *value = (*value + delta).clamp(min, max);
                changed = true;
            }
            if response.double_clicked() {
                *value = if min < 1.0 && max > 1.0 { 1.0 } else { min };
                changed = true;
            }

            let p = ui.painter_at(rect);
            let center = rect.center();
            let radius = size * 0.42;
            let norm = ((*value - min) / (max - min)).clamp(0.0, 1.0);

            p.circle_filled(center, radius * 0.74, Color32::from_rgb(232, 234, 238));
            p.circle_stroke(center, radius * 0.74, Stroke::new(1.5, Color32::from_gray(60)));

            let start_angle = PI * 0.75;
            let sweep = PI * 1.5;
            let segments = 32;
            for s in 0..segments {
                let t0 = s as f32 / segments as f32;
                let t1 = (s + 1) as f32 / segments as f32;
                let a0 = start_angle + t0 * sweep;
                let a1 = start_angle + t1 * sweep;
                let p0 = Pos2::new(center.x + a0.cos() * radius, center.y + a0.sin() * radius);
                let p1 = Pos2::new(center.x + a1.cos() * radius, center.y + a1.sin() * radius);
                let col = if t1 <= norm { active_col } else { Color32::from_gray(50) };
                p.line_segment([p0, p1], Stroke::new(3.2, col));
            }

            let cur_angle = start_angle + norm * sweep;
            let ind_start = Pos2::new(
                center.x + cur_angle.cos() * (radius * 0.22),
                center.y + cur_angle.sin() * (radius * 0.22),
            );
            let ind_end = Pos2::new(
                center.x + cur_angle.cos() * (radius * 0.72),
                center.y + cur_angle.sin() * (radius * 0.72),
            );
            p.line_segment([ind_start, ind_end], Stroke::new(2.5, active_col));

            ui.label(egui::RichText::new(label).monospace().size(9.5).color(Color32::from_gray(200)));
            ui.label(egui::RichText::new(format!("{:.2}", *value)).monospace().size(10.5).color(active_col));
        });
        changed
    }

    pub fn draw_affinity_launcher_modal(&mut self, ctx: &egui::Context) {
        let screen_rect = ctx.content_rect();
        let bg_painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Middle,
            egui::Id::new("launcher_backdrop"),
        ));
        bg_painter.rect_filled(screen_rect, 0.0, Color32::from_rgba_unmultiplied(6, 7, 10, 195));

        let modal_w = 640.0f32.min(screen_rect.width() - 40.0);
        let modal_h = 390.0f32.min(screen_rect.height() - 40.0);

        egui::Area::new(egui::Id::new("affinity_launcher_modal"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(modal_w, modal_h), Sense::hover());
                let p = ui.painter_at(rect);

                p.rect_filled(rect, 12.0, Color32::from_rgb(13, 14, 18));
                p.rect_stroke(
                    rect,
                    12.0,
                    Stroke::new(1.5, Color32::from_rgb(200, 184, 129)),
                    egui::StrokeKind::Inside,
                );

                let top_bar_h = 46.0;
                let top_rect = Rect::from_min_size(rect.min, Vec2::new(rect.width(), top_bar_h));
                p.rect_filled(
                    top_rect,
                    egui::CornerRadius {
                        nw: 12,
                        ne: 12,
                        sw: 0,
                        se: 0,
                    },
                    Color32::from_rgb(20, 22, 28),
                );
                p.line_segment(
                    [
                        Pos2::new(rect.left(), rect.top() + top_bar_h),
                        Pos2::new(rect.right(), rect.top() + top_bar_h),
                    ],
                    Stroke::new(1.0, Color32::from_gray(45)),
                );

                ui.scope_builder(
                    egui::UiBuilder::new().max_rect(top_rect.shrink2(Vec2::new(18.0, 8.0))),
                    |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("FIHHLAB")
                                    .monospace()
                                    .size(15.0)
                                    .color(Color32::from_rgb(200, 184, 129)),
                            );
                            ui.add_space(16.0);

                            for (tab, label, accent) in [
                                (LauncherTab::New, "NEW", TE_AMBER),
                                (LauncherTab::Load, "LOAD", TE_CYAN),
                                (LauncherTab::Settings, "SETTINGS", TE_MINT),
                            ] {
                                let active = self.launcher_tab == tab;
                                if Self::te_button(ui, label, active, accent).clicked() {
                                    self.launcher_tab = tab;
                                    if tab == LauncherTab::Load {
                                        self.scan_fihh_projects();
                                    } else if tab == LauncherTab::Settings {
                                        self.refresh_audio_ports();
                                    }
                                }
                                ui.add_space(4.0);
                            }

                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if Self::te_button(ui, "X", false, TE_CORAL).clicked() {
                                    self.show_launcher = false;
                                }
                            });
                        });
                    },
                );

                let body_rect = Rect::from_min_max(
                    Pos2::new(rect.left(), rect.top() + top_bar_h),
                    rect.max,
                )
                .shrink(22.0);

                ui.scope_builder(egui::UiBuilder::new().max_rect(body_rect), |ui| {
                    match self.launcher_tab {
                        LauncherTab::New => {
                            ui.label(
                                egui::RichText::new("CREATE NEW SESSION")
                                    .monospace()
                                    .size(13.0)
                                    .color(Color32::WHITE),
                            );
                            ui.label(
                                egui::RichText::new("SELECT TRACK COUNT TO INITIALIZE WORKSPACE")
                                    .monospace()
                                    .size(10.0)
                                    .color(Color32::from_gray(150)),
                            );
                            ui.add_space(18.0);

                            ui.columns(3, |cols| {
                                for (idx, (count, title, sub, accent)) in [
                                    (4, "4 TRACKS", "COMPACT TAPE", TE_CYAN),
                                    (8, "8 TRACKS", "STUDIO BAND", TE_AMBER),
                                    (12, "12 TRACKS", "FULL ARRANGEMENT", TE_MINT),
                                ]
                                .iter()
                                .enumerate()
                                {
                                    cols[idx].vertical(|ui| {
                                        let selected = self.launcher_track_choice == *count;
                                        let (card_r, resp) = ui.allocate_exact_size(
                                            Vec2::new(ui.available_width(), 135.0),
                                            Sense::click(),
                                        );
                                        if resp.clicked() {
                                            self.launcher_track_choice = *count;
                                        }
                                        let cp = ui.painter_at(card_r);
                                        cp.rect_filled(
                                            card_r,
                                            8.0,
                                            if selected {
                                                Color32::from_rgba_unmultiplied(
                                                    accent.r(),
                                                    accent.g(),
                                                    accent.b(),
                                                    36,
                                                )
                                            } else {
                                                Color32::from_rgb(20, 22, 28)
                                            },
                                        );
                                        cp.rect_stroke(
                                            card_r,
                                            8.0,
                                            Stroke::new(
                                                if selected { 2.0 } else { 1.0 },
                                                if selected { *accent } else { Color32::from_gray(55) },
                                            ),
                                            egui::StrokeKind::Inside,
                                        );

                                        cp.text(
                                            Pos2::new(card_r.center().x, card_r.top() + 34.0),
                                            egui::Align2::CENTER_CENTER,
                                            format!("{}", count),
                                            egui::FontId::monospace(28.0),
                                            if selected { *accent } else { Color32::WHITE },
                                        );
                                        cp.text(
                                            Pos2::new(card_r.center().x, card_r.top() + 72.0),
                                            egui::Align2::CENTER_CENTER,
                                            *title,
                                            egui::FontId::monospace(11.5),
                                            Color32::WHITE,
                                        );
                                        cp.text(
                                            Pos2::new(card_r.center().x, card_r.top() + 94.0),
                                            egui::Align2::CENTER_CENTER,
                                            *sub,
                                            egui::FontId::monospace(9.0),
                                            Color32::from_gray(160),
                                        );
                                    });
                                }
                            });

                            ui.add_space(22.0);
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new("FILES SAVE TO: ~/Documents/fihhlab")
                                        .monospace()
                                        .size(9.5)
                                        .color(Color32::from_gray(140)),
                                );
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if Self::te_button(ui, "START SESSION", true, TE_AMBER).clicked() {
                                        let _ = self.cmd_tx.push(TransportCmd::NewProject {
                                            track_count: self.launcher_track_choice,
                                        });
                                        self.project_filename = "untitled".to_string();
                                        self.overwrite_confirmed = false;
                                        self.rack_selected_track = 0;
                                        self.selected_audio_clip_id = None;
                                        self.show_launcher = false;
                                        self.switch_tab(ScreenTab::Tracks);
                                    }
                                });
                            });
                        }

                        LauncherTab::Load => {
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new("SAVED PROJECTS (~/Documents/fihhlab)")
                                        .monospace()
                                        .size(12.0)
                                        .color(Color32::WHITE),
                                );
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if Self::te_button(ui, "REFRESH", false, TE_CYAN).clicked() {
                                        self.scan_fihh_projects();
                                    }
                                });
                            });
                            ui.add_space(10.0);

                            if self.available_fihh_files.is_empty() {
                                ui.add_space(30.0);
                                ui.vertical_centered(|ui| {
                                    ui.label(
                                        egui::RichText::new("NO .FIHH PROJECTS FOUND IN DOCUMENTS/FIHHLAB")
                                            .monospace()
                                            .size(11.0)
                                            .color(Color32::from_gray(150)),
                                    );
                                });
                            } else {
                                egui::ScrollArea::vertical().max_height(230.0).show(ui, |ui| {
                                    let files = self.available_fihh_files.clone();
                                    for fname in files {
                                        ui.horizontal(|ui| {
                                            if Self::te_button(ui, "OPEN", true, TE_CYAN).clicked() {
                                                self.project_filename =
                                                    fname.trim_end_matches(".fihh").to_string();
                                                self.overwrite_confirmed = false;
                                                let _ = self.cmd_tx.push(TransportCmd::LoadProject {
                                                    path: fname.clone(),
                                                });
                                                self.rack_selected_track = 0;
                                                self.selected_audio_clip_id = None;
                                                self.show_launcher = false;
                                                self.switch_tab(ScreenTab::Tracks);
                                            }
                                            ui.add_space(6.0);
                                            ui.label(
                                                egui::RichText::new(&fname)
                                                    .monospace()
                                                    .size(11.5)
                                                    .color(Color32::WHITE),
                                            );
                                        });
                                        ui.add_space(6.0);
                                    }
                                });
                            }
                        }

                        LauncherTab::Settings => {
                            ui.label(
                                egui::RichText::new("AUDIO INTERFACE & JACK ROUTING")
                                    .monospace()
                                    .size(12.0)
                                    .color(Color32::WHITE),
                            );
                            ui.add_space(12.0);

                            ui.label(
                                egui::RichText::new("INPUT (MIC / GUITAR INTERFACE)")
                                    .monospace()
                                    .size(10.0)
                                    .color(TE_AMBER),
                            );
                            egui::ComboBox::from_id_salt("launcher_in_combo")
                                .selected_text(&self.selected_input)
                                .width(420.0)
                                .show_ui(ui, |ui| {
                                    for p in &self.available_inputs {
                                        ui.selectable_value(&mut self.selected_input, p.clone(), p);
                                    }
                                });

                            ui.add_space(10.0);
                            ui.label(
                                egui::RichText::new("OUTPUT LEFT")
                                    .monospace()
                                    .size(10.0)
                                    .color(TE_CYAN),
                            );
                            egui::ComboBox::from_id_salt("launcher_out_l_combo")
                                .selected_text(&self.selected_out_l)
                                .width(420.0)
                                .show_ui(ui, |ui| {
                                    for p in &self.available_outputs {
                                        ui.selectable_value(&mut self.selected_out_l, p.clone(), p);
                                    }
                                });

                            ui.add_space(10.0);
                            ui.label(
                                egui::RichText::new("OUTPUT RIGHT")
                                    .monospace()
                                    .size(10.0)
                                    .color(TE_CYAN),
                            );
                            egui::ComboBox::from_id_salt("launcher_out_r_combo")
                                .selected_text(&self.selected_out_r)
                                .width(420.0)
                                .show_ui(ui, |ui| {
                                    for p in &self.available_outputs {
                                        ui.selectable_value(&mut self.selected_out_r, p.clone(), p);
                                    }
                                });

                            ui.add_space(18.0);
                            ui.horizontal(|ui| {
                                if Self::te_button(ui, "REFRESH PORTS", false, TE_CYAN).clicked() {
                                    self.refresh_audio_ports();
                                }
                                if Self::te_button(ui, "APPLY ROUTING", true, TE_MINT).clicked() {
                                    self.apply_audio_routing();
                                }
                            });
                        }
                    }
                });
            });
    }
}

impl eframe::App for FihhlabApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        while let Ok(t) = self.ui_rx.pop() {
            if let Some(msg) = &t.status_banner {
                self.set_banner(msg.clone());
            }
            self.track_fx_ui = t.track_fx;
            self.master_drive_ui = t.master_drive;
            self.master_grain_ui = t.master_grain;
            self.master_speed_ui = t.master_speed;
            self.bpm_ui = t.bpm;
            if self.rack_selected_track >= t.track_count {
                self.rack_selected_track = 0;
            }
            self.telemetry = t;
        }

        if let Some(started) = self.status_timer {
            if started.elapsed() >= Duration::from_millis(2500) {
                self.status_msg.clear();
                self.status_timer = None;
            }
        }

        if self.telemetry.quit_ready {
            self.allow_quit = true;
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }

        if ui.ctx().input(|i| i.viewport().close_requested()) {
            if self.telemetry.dirty && !self.allow_quit {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.overwrite_confirmed = false;
                self.show_close_confirm = true;
            }
        }

        ui.ctx().request_repaint_after(Duration::from_millis(16));

        let typing_in_modal =
            self.show_launcher || self.show_export_modal || self.show_save_modal || self.show_load_modal;
        if !typing_in_modal {
            ui.ctx().input(|i| {
                if i.key_pressed(egui::Key::Space) {
                    if self.telemetry.is_playing || self.telemetry.count_in_beat > 0 {
                        let _ = self.cmd_tx.push(TransportCmd::Stop);
                    } else {
                        let _ = self.cmd_tx.push(TransportCmd::Play);
                    }
                }
                if i.key_pressed(egui::Key::Tab) {
                    let next = match self.current_tab {
                        ScreenTab::Tape => ScreenTab::Tracks,
                        ScreenTab::Tracks => ScreenTab::Rack,
                        ScreenTab::Rack => ScreenTab::Synth,
                        ScreenTab::Synth => ScreenTab::Drums,
                        ScreenTab::Drums => ScreenTab::Keys,
                        ScreenTab::Keys => ScreenTab::Tape,
                    };
                    self.switch_tab(next);
                }

                if i.modifiers.ctrl && i.key_pressed(egui::Key::C) {
                    if let Some(sel_id) = self.selected_audio_clip_id {
                        if let Some(clip) = self.telemetry.audio_clips.iter().find(|c| c.id == sel_id) {
                            self.copied_audio_clip = Some(*clip);
                            self.set_banner("CLIP COPIED");
                        }
                    }
                }
                if i.modifiers.ctrl && i.key_pressed(egui::Key::V) {
                    if let Some(clip) = self.copied_audio_clip {
                        let _ = self.cmd_tx.push(TransportCmd::PasteAudioClip {
                            clip,
                            target_track: self.telemetry.active_track,
                            target_start: self.telemetry.playhead,
                        });
                    }
                }

                if i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace) {
                    if let Some(sel_id) = self.selected_audio_clip_id.take() {
                        let _ = self.cmd_tx.push(TransportCmd::DeleteAudioClip(sel_id));
                    }
                }

                if self.current_tab != ScreenTab::Synth && !i.modifiers.ctrl {
                    if i.key_pressed(egui::Key::R) {
                        let _ = self.cmd_tx.push(TransportCmd::RecordToggle);
                    }
                    if i.key_pressed(egui::Key::I) {
                        let _ = self.cmd_tx.push(TransportCmd::ToggleMonitor);
                    }
                    if i.key_pressed(egui::Key::K) {
                        let _ = self.cmd_tx.push(TransportCmd::ToggleMetronome);
                    }
                    if i.key_pressed(egui::Key::L) {
                        let _ = self.cmd_tx.push(TransportCmd::ToggleLoop);
                    }

                    let number_row_keys: [egui::Key; 12] = [
                        egui::Key::Num1,
                        egui::Key::Num2,
                        egui::Key::Num3,
                        egui::Key::Num4,
                        egui::Key::Num5,
                        egui::Key::Num6,
                        egui::Key::Num7,
                        egui::Key::Num8,
                        egui::Key::Num9,
                        egui::Key::Num0,
                        egui::Key::Minus,
                        egui::Key::Equals,
                    ];

                    for (idx, k) in number_row_keys.iter().enumerate() {
                        if idx < self.telemetry.track_count && i.key_pressed(*k) {
                            let _ = self.cmd_tx.push(TransportCmd::ToggleArm(idx));
                            self.rack_selected_track = idx;
                        }
                    }

                    if self.telemetry.track_count >= 11 && i.key_pressed(egui::Key::Quote) {
                        let _ = self.cmd_tx.push(TransportCmd::ToggleArm(10));
                        self.rack_selected_track = 10;
                    }
                    if self.telemetry.track_count >= 12 && i.key_pressed(egui::Key::Slash) {
                        let _ = self.cmd_tx.push(TransportCmd::ToggleArm(11));
                        self.rack_selected_track = 11;
                    }
                }
            });
        }

        let mut visuals = egui::Visuals::light();
        visuals.panel_fill = TE_CHASSIS;
        ui.ctx().set_visuals(visuals);

        if self.show_close_confirm {
            egui::Window::new("UNSAVED CHANGES")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ui.ctx(), |ui| {
                    ui.label(
                        egui::RichText::new("TIENES CAMBIOS SIN GUARDAR EN DOCUMENTS/FIHHLAB.")
                            .monospace()
                            .size(11.0),
                    );
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new("PROJECT NAME (.fihh)").monospace().size(10.0));
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut self.project_filename)
                                .desired_width(240.0)
                                .font(egui::FontId::monospace(12.0)),
                        )
                        .changed()
                    {
                        self.overwrite_confirmed = false;
                    }

                    let collision = self.check_name_collision(&self.project_filename);
                    if let Some(ref existing_f) = collision {
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new(format!("⚠ YA EXISTE '{}'.", existing_f))
                                .monospace()
                                .size(10.0)
                                .color(TE_ORANGE),
                        );
                    }

                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if collision.is_some() && !self.overwrite_confirmed {
                            if Self::te_button(ui, "OVERWRITE & QUIT", true, TE_CORAL).clicked() {
                                let _ = self.cmd_tx.push(TransportCmd::SaveProject {
                                    path: self.project_filename.clone(),
                                    overwrite: true,
                                    quit_after: true,
                                });
                                self.show_close_confirm = false;
                            }
                        } else if Self::te_button(ui, "SAVE & QUIT", true, TE_MINT).clicked() {
                            let _ = self.cmd_tx.push(TransportCmd::SaveProject {
                                path: self.project_filename.clone(),
                                overwrite: false,
                                quit_after: true,
                            });
                            self.show_close_confirm = false;
                        }
                        if Self::te_button(ui, "DISCARD & QUIT", true, TE_ORANGE).clicked() {
                            self.allow_quit = true;
                            self.show_close_confirm = false;
                            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        if Self::te_button(ui, "CANCEL", false, Color32::GRAY).clicked() {
                            self.show_close_confirm = false;
                        }
                    });
                });
        }

        if self.show_save_modal {
            let mut open = self.show_save_modal;
            egui::Window::new("SAVE PROJECT (~/Documents/fihhlab)")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .show(ui.ctx(), |ui| {
                    ui.label(egui::RichText::new("PROJECT NAME").monospace().size(10.5));
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut self.project_filename)
                                .desired_width(240.0)
                                .font(egui::FontId::monospace(12.0)),
                        )
                        .changed()
                    {
                        self.overwrite_confirmed = false;
                    }

                    let collision = self.check_name_collision(&self.project_filename);
                    if let Some(ref existing_f) = collision {
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new(format!(
                                "⚠ YA EXISTE '{}'. CAMBIA EL NOMBRE O REEMPLAZA:",
                                existing_f
                            ))
                            .monospace()
                            .size(9.5)
                            .color(TE_ORANGE),
                        );
                    }

                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if collision.is_some() {
                            if Self::te_button(ui, "REPLACE EXISTING", true, TE_CORAL).clicked() {
                                let _ = self.cmd_tx.push(TransportCmd::SaveProject {
                                    path: self.project_filename.clone(),
                                    overwrite: true,
                                    quit_after: false,
                                });
                                self.show_save_modal = false;
                            }
                        } else if Self::te_button(ui, "SAVE .FIHH", true, TE_MINT).clicked() {
                            let _ = self.cmd_tx.push(TransportCmd::SaveProject {
                                path: self.project_filename.clone(),
                                overwrite: false,
                                quit_after: false,
                            });
                            self.show_save_modal = false;
                        }
                        if Self::te_button(ui, "CANCEL", false, Color32::GRAY).clicked() {
                            self.show_save_modal = false;
                        }
                    });
                });
            if !open {
                self.show_save_modal = false;
            }
        }

        if self.show_load_modal {
            let mut open = self.show_load_modal;
            egui::Window::new("OPEN PROJECT (~/Documents/fihhlab)")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .show(ui.ctx(), |ui| {
                    if !self.available_fihh_files.is_empty() {
                        ui.label(egui::RichText::new("SAVED PROJECTS:").monospace().size(10.0));
                        for f in &self.available_fihh_files {
                            if ui.selectable_label(self.project_filename == *f, f).clicked() {
                                self.project_filename = f.trim_end_matches(".fihh").to_string();
                            }
                        }
                        ui.add_space(6.0);
                    }
                    ui.label(egui::RichText::new("FILE NAME").monospace().size(10.0));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.project_filename)
                            .desired_width(240.0)
                            .font(egui::FontId::monospace(12.0)),
                    );
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if Self::te_button(ui, "LOAD .FIHH", true, TE_CYAN).clicked() {
                            let _ = self.cmd_tx.push(TransportCmd::LoadProject {
                                path: self.project_filename.clone(),
                            });
                            self.show_load_modal = false;
                        }
                        if Self::te_button(ui, "CANCEL", false, Color32::GRAY).clicked() {
                            self.show_load_modal = false;
                        }
                    });
                });
            if !open {
                self.show_load_modal = false;
            }
        }

        if self.show_export_modal {
            let mut open = self.show_export_modal;
            egui::Window::new("EXPORT AUDIO (~/Documents/fihhlab)")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .show(ui.ctx(), |ui| {
                    ui.label(egui::RichText::new("FILE NAME").monospace().size(10.5));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.export_filename)
                            .desired_width(240.0)
                            .font(egui::FontId::monospace(12.0)),
                    );

                    ui.add_space(8.0);
                    ui.label(egui::RichText::new("FORMAT").monospace().size(10.5));
                    ui.horizontal(|ui| {
                        if Self::te_button(
                            ui,
                            "WAV (24-BIT)",
                            self.export_format == ExportFormat::Wav,
                            TE_CYAN,
                        )
                        .clicked()
                        {
                            self.export_format = ExportFormat::Wav;
                        }
                        if Self::te_button(
                            ui,
                            "MP3 (320K)",
                            self.export_format == ExportFormat::Mp3,
                            TE_ORANGE,
                        )
                        .clicked()
                        {
                            self.export_format = ExportFormat::Mp3;
                        }
                    });

                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if Self::te_button(ui, "EXPORT NOW", true, TE_MINT).clicked() {
                            let _ = self.cmd_tx.push(TransportCmd::ExportAudio {
                                filename: self.export_filename.clone(),
                                format: self.export_format,
                            });
                            self.show_export_modal = false;
                        }
                        if Self::te_button(ui, "CANCEL", false, Color32::GRAY).clicked() {
                            self.show_export_modal = false;
                        }
                    });
                });
            if !open {
                self.show_export_modal = false;
            }
        }

        if self.show_audio_settings {
            let mut open = self.show_audio_settings;
            egui::Window::new("AUDIO SETTINGS")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .show(ui.ctx(), |ui| {
                    ui.label(egui::RichText::new("INPUT (MIC / INTERFACE)").monospace().size(10.0));
                    egui::ComboBox::from_id_salt("in_combo")
                        .selected_text(&self.selected_input)
                        .width(300.0)
                        .show_ui(ui, |ui| {
                            for p in &self.available_inputs {
                                ui.selectable_value(&mut self.selected_input, p.clone(), p);
                            }
                        });

                    ui.add_space(8.0);
                    ui.label(egui::RichText::new("OUTPUT L").monospace().size(10.0));
                    egui::ComboBox::from_id_salt("out_l_combo")
                        .selected_text(&self.selected_out_l)
                        .width(300.0)
                        .show_ui(ui, |ui| {
                            for p in &self.available_outputs {
                                ui.selectable_value(&mut self.selected_out_l, p.clone(), p);
                            }
                        });

                    ui.add_space(8.0);
                    ui.label(egui::RichText::new("OUTPUT R").monospace().size(10.0));
                    egui::ComboBox::from_id_salt("out_r_combo")
                        .selected_text(&self.selected_out_r)
                        .width(300.0)
                        .show_ui(ui, |ui| {
                            for p in &self.available_outputs {
                                ui.selectable_value(&mut self.selected_out_r, p.clone(), p);
                            }
                        });

                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if Self::te_button(ui, "REFRESH", false, TE_CYAN).clicked() {
                            self.refresh_audio_ports();
                        }
                        if Self::te_button(ui, "APPLY", true, TE_MINT).clicked() {
                            self.apply_audio_routing();
                        }
                    });
                });
            self.show_audio_settings = open;
        }

        egui::Panel::bottom("transport_bar")
            .frame(
                egui::Frame::new()
                    .fill(TE_CHASSIS)
                    .inner_margin(egui::Margin::symmetric(12, 8)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if Self::te_button(ui, "|<", false, TE_CYAN).clicked() {
                        let _ = self.cmd_tx.push(TransportCmd::Rewind);
                    }
                    if Self::te_button(ui, "PLAY", self.telemetry.is_playing && !self.telemetry.is_recording, TE_MINT)
                        .clicked()
                    {
                        let _ = self.cmd_tx.push(TransportCmd::Play);
                    }
                    if Self::te_button(ui, "STOP", false, TE_CYAN).clicked() {
                        let _ = self.cmd_tx.push(TransportCmd::Stop);
                    }
                    let rec_label = if self.telemetry.count_in_beat > 0 {
                        format!("REC ({})", self.telemetry.count_in_beat)
                    } else {
                        "REC".to_string()
                    };
                    if Self::te_button(
                        ui,
                        &rec_label,
                        self.telemetry.is_recording || self.telemetry.count_in_beat > 0,
                        TE_ORANGE,
                    )
                    .clicked()
                    {
                        let _ = self.cmd_tx.push(TransportCmd::RecordToggle);
                    }

                    if self.current_tab != ScreenTab::Synth && self.current_tab != ScreenTab::Drums {
                        if Self::te_button(ui, "MON", self.telemetry.monitor_enabled, TE_AMBER).clicked() {
                            let _ = self.cmd_tx.push(TransportCmd::ToggleMonitor);
                        }
                    }

                    if Self::te_button(
                        ui,
                        if self.telemetry.overdub_mode { "OVERDUB" } else { "REPLACE" },
                        self.telemetry.overdub_mode,
                        TE_AMBER,
                    )
                    .clicked()
                    {
                        let _ = self.cmd_tx.push(TransportCmd::ToggleOverdub);
                    }

                    ui.separator();

                    if Self::te_button(ui, "LOOP", self.telemetry.loop_enabled, TE_CYAN).clicked() {
                        let _ = self.cmd_tx.push(TransportCmd::ToggleLoop);
                    }

                    if self.current_tab != ScreenTab::Tracks {
                        ui.separator();
                        let cur_t = self.telemetry.armed_track.unwrap_or(self.telemetry.active_track);
                        let t_col = TRACK_COLORS[cur_t % MAX_TRACKS];
                        if Self::te_button(ui, "<", false, t_col).clicked() {
                            let prev = if cur_t == 0 { self.telemetry.track_count - 1 } else { cur_t - 1 };
                            let _ = self.cmd_tx.push(TransportCmd::ToggleArm(prev));
                            self.rack_selected_track = prev;
                        }
                        if Self::te_button(
                            ui,
                            &format!("TRK {:02}/{}", cur_t + 1, self.telemetry.track_count),
                            self.telemetry.armed_track.is_some(),
                            t_col,
                        )
                        .clicked()
                        {
                            let _ = self.cmd_tx.push(TransportCmd::ToggleArm(cur_t));
                        }
                        if Self::te_button(ui, ">", false, t_col).clicked() {
                            let next = (cur_t + 1) % self.telemetry.track_count;
                            let _ = self.cmd_tx.push(TransportCmd::ToggleArm(next));
                            self.rack_selected_track = next;
                        }
                    }

                    ui.separator();

                    if Self::te_button(ui, "CLR", false, TE_ORANGE).clicked() {
                        let _ = self.cmd_tx.push(TransportCmd::ClearTrack(self.telemetry.active_track));
                    }
                });
            });

        egui::CentralPanel::default().show(ui, |ui| {
            ui.horizontal(|ui| {
                let title = if self.telemetry.dirty { "fihhlab*" } else { "fihhlab" };
                ui.label(
                    egui::RichText::new(title)
                        .monospace()
                        .size(15.0)
                        .color(Color32::from_rgb(24, 26, 30)),
                );

                ui.menu_button(
                    egui::RichText::new("FILE")
                        .monospace()
                        .size(10.5)
                        .color(Color32::from_rgb(24, 26, 30)),
                    |ui| {
                        if ui.button("Project Hub (NEW / LOAD / SETTINGS)...").clicked() {
                            self.scan_fihh_projects();
                            self.launcher_tab = LauncherTab::New;
                            self.show_launcher = true;
                            ui.close();
                        }
                        ui.separator();
                        if ui.button("Save Project (.fihh)...").clicked() {
                            self.overwrite_confirmed = false;
                            self.show_save_modal = true;
                            ui.close();
                        }
                        if ui.button("Open Project (.fihh)...").clicked() {
                            self.scan_fihh_projects();
                            self.show_load_modal = true;
                            ui.close();
                        }
                        ui.separator();
                        if ui.button("Export Audio (WAV / MP3)...").clicked() {
                            self.show_export_modal = true;
                            ui.close();
                        }
                    },
                );

                if Self::te_button(ui, "SETTINGS", self.show_audio_settings, TE_CYAN).clicked() {
                    self.refresh_audio_ports();
                    self.show_audio_settings = !self.show_audio_settings;
                }

                ui.separator();

                if Self::te_button(ui, "COUNT", self.telemetry.count_in_enabled, TE_AMBER).clicked() {
                    let _ = self.cmd_tx.push(TransportCmd::ToggleCountIn);
                }

                if Self::te_button(ui, "METRO", self.telemetry.metro_enabled, TE_MINT).clicked() {
                    let _ = self.cmd_tx.push(TransportCmd::ToggleMetronome);
                }

                if ui
                    .add(
                        egui::DragValue::new(&mut self.bpm_ui)
                            .range(40.0..=240.0)
                            .speed(0.5)
                            .suffix(" BPM"),
                    )
                    .changed()
                {
                    let _ = self.cmd_tx.push(TransportCmd::SetBpm(self.bpm_ui));
                }

                if self.current_tab == ScreenTab::Tracks {
                    ui.separator();
                    if Self::te_button(ui, "-", false, TE_CYAN).clicked() {
                        let _ = self
                            .cmd_tx
                            .push(TransportCmd::SetViewSeconds((self.telemetry.view_seconds * 1.5).min(360.0)));
                    }
                    ui.label(
                        egui::RichText::new(format!("{:.0}s", self.telemetry.view_seconds))
                            .monospace()
                            .size(10.0)
                            .color(Color32::from_rgb(55, 58, 66)),
                    );
                    if Self::te_button(ui, "+", false, TE_CYAN).clicked() {
                        let _ = self
                            .cmd_tx
                            .push(TransportCmd::SetViewSeconds((self.telemetry.view_seconds / 1.5).max(8.0)));
                    }
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    for (tab, name, led) in [
                        (ScreenTab::Keys, "KEYS", TE_VIOLET),
                        (ScreenTab::Drums, "DRUMS", TE_CORAL),
                        (ScreenTab::Synth, "SYNTH", TE_ORANGE),
                        (ScreenTab::Rack, "RACK", TE_MINT),
                        (ScreenTab::Tracks, "TRACKS", TE_CYAN),
                        (ScreenTab::Tape, "TAPE", TE_AMBER),
                    ] {
                        let active = self.current_tab == tab;
                        if Self::te_button(ui, name, active, led).clicked() {
                            self.switch_tab(tab);
                        }
                    }

                    if !self.status_msg.is_empty() {
                        ui.label(
                            egui::RichText::new(&self.status_msg)
                                .monospace()
                                .size(10.0)
                                .color(Color32::from_rgb(20, 120, 60)),
                        );
                    }
                });
            });

            ui.add_space(6.0);

            let screen_h = ui.available_height().max(180.0);

            match self.current_tab {
                ScreenTab::Tape => self.draw_op1_tape(ui, screen_h),
                ScreenTab::Tracks => self.draw_logic_tracks(ui, screen_h),
                ScreenTab::Rack => self.draw_fx_console(ui, screen_h),
                ScreenTab::Synth => self.draw_synth_console(ui, screen_h),
                ScreenTab::Drums => self.draw_drums_console(ui, screen_h),
                ScreenTab::Keys => self.draw_shortcuts_console(ui, screen_h),
            }
        });

        if self.show_launcher {
            self.draw_affinity_launcher_modal(ui.ctx());
        }
    }
}