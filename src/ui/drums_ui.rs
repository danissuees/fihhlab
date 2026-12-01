use crate::drums::{DrumClip, DrumPreset, DRUM_BANKS, DRUM_STEPS, DRUM_VOICES, DRUM_VOICE_NAMES};
use crate::types::TransportCmd;
use crate::ui::{FihhlabApp, TE_AMBER, TE_CORAL, TE_CYAN, TE_MINT, TE_OLED_BG, TE_ORANGE, TE_PANEL_DARK};
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke, Vec2};

const SLOT_LABELS: [&str; DRUM_BANKS] = ["PAT A", "PAT B", "PAT C", "PAT D"];
const SLOT_COLORS: [Color32; DRUM_BANKS] = [TE_CYAN, TE_AMBER, TE_MINT, TE_CORAL];

impl FihhlabApp {
    pub fn draw_drums_console(&mut self, ui: &mut egui::Ui, screen_h: f32) {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), screen_h), Sense::hover());
        let p = ui.painter_at(rect);

        p.rect_filled(rect, 10.0, TE_OLED_BG);
        p.rect_stroke(rect, 10.0, Stroke::new(2.0, TE_PANEL_DARK), egui::StrokeKind::Inside);

        let slot = self.drum_active_slot % DRUM_BANKS;
        let slot_col = SLOT_COLORS[slot];
        let active_preset = self.drum_slot_presets[slot];

        ui.scope_builder(egui::UiBuilder::new().max_rect(rect.shrink(12.0)), |ui| {
            // === FILA 1: BANCOS A/B/C/D + PRESET + COMPÁS + CLIPS ===
            ui.horizontal(|ui| {
                for (s_idx, s_name) in SLOT_LABELS.iter().enumerate() {
                    let is_sel = slot == s_idx;
                    if Self::te_button(ui, s_name, is_sel, SLOT_COLORS[s_idx]).clicked() {
                        self.drum_active_slot = s_idx;
                        self.drum_slot_presets[slot] = self.drum_preset;
                        self.drum_preset = self.drum_slot_presets[s_idx];
                        self.drum_pattern = self.drum_slot_patterns[s_idx];
                        let _ = self.cmd_tx.push(TransportCmd::SetDrumSlot(s_idx));
                    }
                }

                ui.add_space(4.0);
                ui.separator();
                ui.add_space(4.0);

                let combo_id = ui.make_persistent_id(format!("drum_preset_combo_{}", slot));
                let combo_label = format!("[{}] {}", active_preset.genre(), active_preset.label());
                egui::ComboBox::from_id_salt(combo_id)
                    .selected_text(egui::RichText::new(combo_label).monospace().size(10.0).color(Color32::WHITE))
                    .width(190.0)
                    .show_ui(ui, |ui| {
                        let mut current_genre = "";
                        for preset in DrumPreset::ALL {
                            if preset.genre() != current_genre {
                                if !current_genre.is_empty() {
                                    ui.separator();
                                }
                                current_genre = preset.genre();
                                ui.label(
                                    egui::RichText::new(current_genre)
                                        .monospace()
                                        .size(9.0)
                                        .color(TE_AMBER),
                                );
                            }
                            let label = format!("  {}", preset.label());
                            let selected_now = self.drum_slot_presets[slot] == preset;
                            if ui.selectable_label(selected_now, label).clicked() {
                                self.drum_slot_presets[slot] = preset;
                                self.drum_preset = preset;
                                let pat = preset.pattern();
                                self.drum_slot_patterns[slot] = pat;
                                self.drum_pattern = pat;
                                let _ = self.cmd_tx.push(TransportCmd::SetDrumPattern(pat));
                            }
                        }
                    });

                ui.add_space(4.0);
                ui.separator();
                ui.add_space(4.0);

                if Self::te_button(ui, "BAR 1", self.drum_edit_bar == 0, TE_CYAN).clicked() {
                    self.drum_edit_bar = 0;
                }
                if Self::te_button(ui, "BAR 2", self.drum_edit_bar == 1, TE_CYAN).clicked() {
                    self.drum_edit_bar = 1;
                }

                ui.add_space(4.0);
                ui.separator();
                ui.add_space(4.0);

                if Self::te_button(ui, "+2B", false, slot_col).clicked() {
                    let spb = (((60.0 / self.telemetry.bpm.max(40.0)) * 4.0) * self.sample_rate).max(1.0);
                    let cur_bar = (self.telemetry.playhead as f32 / spb).floor() as usize;
                    let _ = self.cmd_tx.push(TransportCmd::AddDrumClip(DrumClip {
                        track: self.telemetry.active_track,
                        start_bar: cur_bar,
                        length_bars: 2,
                        pattern_slot: slot,
                    }));
                }
                if Self::te_button(ui, "+4B", false, slot_col).clicked() {
                    let spb = (((60.0 / self.telemetry.bpm.max(40.0)) * 4.0) * self.sample_rate).max(1.0);
                    let cur_bar = (self.telemetry.playhead as f32 / spb).floor() as usize;
                    let _ = self.cmd_tx.push(TransportCmd::AddDrumClip(DrumClip {
                        track: self.telemetry.active_track,
                        start_bar: cur_bar,
                        length_bars: 4,
                        pattern_slot: slot,
                    }));
                }

                if Self::te_button(ui, "CLR", false, TE_CORAL).clicked() {
                    let empty = [[0u8; DRUM_STEPS]; DRUM_VOICES];
                    self.drum_slot_patterns[slot] = empty;
                    self.drum_pattern = empty;
                    let _ = self.cmd_tx.push(TransportCmd::SetDrumPattern(empty));
                }
            });

            ui.add_space(6.0);

            // === FILA 2: CONTROLES DE TONO, SWING Y VOLUMEN CON ESPACIO LIMPIO ===
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(format!("{} // BAR {}", SLOT_LABELS[slot], self.drum_edit_bar + 1))
                        .monospace()
                        .size(10.0)
                        .color(slot_col),
                );

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let mut vol_v = self.drum_vol;
                    if ui
                        .add_sized(
                            [135.0, 18.0],
                            egui::Slider::new(&mut vol_v, 0.0..=1.5)
                                .text("VOL")
                                .fixed_decimals(2),
                        )
                        .changed()
                    {
                        self.drum_vol = vol_v;
                        let _ = self.cmd_tx.push(TransportCmd::SetDrumVolume(vol_v));
                    }

                    ui.add_space(10.0);

                    let mut sw_v = self.drum_swing;
                    if ui
                        .add_sized(
                            [135.0, 18.0],
                            egui::Slider::new(&mut sw_v, 0.0..=0.4)
                                .text("SWG")
                                .fixed_decimals(2),
                        )
                        .changed()
                    {
                        self.drum_swing = sw_v;
                        let _ = self.cmd_tx.push(TransportCmd::SetDrumSwing(sw_v));
                    }

                    ui.add_space(10.0);

                    let mut tn_v = self.drum_tone;
                    if ui
                        .add_sized(
                            [135.0, 18.0],
                            egui::Slider::new(&mut tn_v, 0.0..=1.0)
                                .text("TONE")
                                .fixed_decimals(2),
                        )
                        .changed()
                    {
                        self.drum_tone = tn_v;
                        let _ = self.cmd_tx.push(TransportCmd::SetDrumTone(tn_v));
                    }
                });
            });

            ui.add_space(8.0);

            // === MATRIZ DE 6 VOCES x 16 PASOS ===
            let grid_area = ui.available_rect_before_wrap();
            let pad_w = 76.0;
            let gap = 4.0;
            let row_h = ((grid_area.height() - gap * (DRUM_VOICES as f32 - 1.0)) / DRUM_VOICES as f32).max(24.0);
            let step_w = ((grid_area.width() - pad_w - gap * 16.0) / 16.0).max(16.0);
            let step_offset = self.drum_edit_bar * 16;

            for v in 0..DRUM_VOICES {
                let y0 = grid_area.top() + v as f32 * (row_h + gap);

                let pad_rect = Rect::from_min_size(Pos2::new(grid_area.left(), y0), Vec2::new(pad_w, row_h));
                let pad_resp = ui.interact(pad_rect, ui.scope_id().with(("drum_pad", v)), Sense::click());
                if pad_resp.clicked() {
                    let _ = self.cmd_tx.push(TransportCmd::TriggerDrumVoice(v));
                }

                p.rect_filled(pad_rect, 4.0, Color32::from_rgb(24, 26, 32));
                p.rect_stroke(
                    pad_rect,
                    4.0,
                    Stroke::new(
                        1.0,
                        if pad_resp.hovered() {
                            slot_col
                        } else {
                            Color32::from_gray(55)
                        },
                    ),
                    egui::StrokeKind::Inside,
                );
                p.text(
                    pad_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    DRUM_VOICE_NAMES[v],
                    egui::FontId::monospace(9.5),
                    Color32::WHITE,
                );

                for s in 0..16 {
                    let global_step = step_offset + s;
                    let x0 = grid_area.left() + pad_w + gap + s as f32 * (step_w + gap);
                    let cell_rect = Rect::from_min_size(Pos2::new(x0, y0), Vec2::new(step_w, row_h));

                    let cell_resp = ui.interact(
                        cell_rect,
                        ui.scope_id().with(("drum_cell", slot, v, global_step)),
                        Sense::click(),
                    );

                    let cur_vel = self.drum_pattern[v][global_step];
                    if cell_resp.clicked() {
                        let next_vel = (cur_vel + 1) % 4;
                        self.drum_pattern[v][global_step] = next_vel;
                        self.drum_slot_patterns[slot][v][global_step] = next_vel;
                        let _ = self.cmd_tx.push(TransportCmd::SetDrumStep {
                            voice: v,
                            step: global_step,
                            vel: next_vel,
                        });
                        if next_vel > 0 {
                            let _ = self.cmd_tx.push(TransportCmd::TriggerDrumVoice(v));
                        }
                    }

                    let is_beat_start = s % 4 == 0;
                    let is_playhead_step =
                        self.telemetry.is_playing && self.telemetry.drum_current_step == Some(global_step);

                    let fill = match cur_vel {
                        0 => {
                            if is_beat_start {
                                Color32::from_rgb(24, 26, 32)
                            } else {
                                Color32::from_rgb(16, 17, 21)
                            }
                        }
                        1 => Color32::from_rgba_unmultiplied(slot_col.r(), slot_col.g(), slot_col.b(), 85),
                        2 => Color32::from_rgba_unmultiplied(slot_col.r(), slot_col.g(), slot_col.b(), 165),
                        _ => slot_col,
                    };

                    p.rect_filled(cell_rect, 3.0, fill);
                    p.rect_stroke(
                        cell_rect,
                        3.0,
                        Stroke::new(
                            if is_playhead_step { 2.0 } else { 1.0 },
                            if is_playhead_step {
                                Color32::WHITE
                            } else if cur_vel > 0 {
                                slot_col
                            } else {
                                Color32::from_gray(38)
                            },
                        ),
                        egui::StrokeKind::Inside,
                    );
                }
            }
        });
    }
}