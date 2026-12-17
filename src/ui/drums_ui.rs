use crate::drums::{DrumClip, DrumKitMode, DrumPreset, DRUM_BANKS, DRUM_STEPS, DRUM_VOICES, DRUM_VOICE_NAMES};
use crate::types::TransportCmd;
use crate::ui::{FihhlabApp, TE_AMBER, TE_CORAL, TE_CYAN, TE_MINT};
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke, Vec2};

const SLOT_LABELS: [&str; DRUM_BANKS] = ["PAT A", "PAT B", "PAT C", "PAT D"];
const SLOT_COLORS: [Color32; DRUM_BANKS] = [TE_CYAN, TE_AMBER, TE_MINT, TE_CORAL];

impl FihhlabApp {
    pub fn draw_drums_console(&mut self, ui: &mut egui::Ui, screen_h: f32) {
        let th = self.theme();
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), screen_h), Sense::hover());
        let p = ui.painter_at(rect);

        p.rect_filled(rect, 10.0, th.panel);
        p.rect_stroke(rect, 10.0, Stroke::new(1.2, th.panel_border), egui::StrokeKind::Inside);

        if self.telemetry.is_playing {
            if let Some(playing_slot) = self.telemetry.drum_playing_slot {
                let ps = playing_slot % DRUM_BANKS;
                if self.drum_active_slot != ps {
                    self.drum_active_slot = ps;
                    self.drum_preset = self.drum_slot_presets[ps];
                    self.drum_pattern = self.drum_slot_patterns[ps];
                    let _ = self.cmd_tx.push(TransportCmd::SetDrumSlot(ps));
                }
            }
        }
        let slot = self.drum_active_slot % DRUM_BANKS;
        let slot_col = SLOT_COLORS[slot];
        let active_preset = self.drum_slot_presets[slot];
        self.drum_preset = active_preset;

        ui.scope_builder(egui::UiBuilder::new().max_rect(rect.shrink(12.0)), |ui| {
            // === FILA 1: BANCOS A/B/C/D + PRESET + COMPÁS + CLIPS ===
            ui.horizontal(|ui| {
                let aud = self.telemetry.drum_audition;
                if Self::te_button(
                    ui,
                    if aud { "STOP" } else { "PREVIEW" },
                    aud,
                    TE_MINT,
                )
                .clicked()
                {
                    let _ = self.cmd_tx.push(TransportCmd::SetDrumAudition(!aud));
                }
                ui.add_space(4.0);
                for (s_idx, s_name) in SLOT_LABELS.iter().enumerate() {
                    let is_sel = slot == s_idx;
                    if Self::te_button(ui, s_name, is_sel, SLOT_COLORS[s_idx]).clicked() {
                        self.drum_slot_presets[slot] = self.drum_preset;
                        self.drum_slot_patterns[slot] = self.drum_pattern;
                        self.drum_active_slot = s_idx;
                        self.drum_preset = self.drum_slot_presets[s_idx];
                        self.drum_pattern = self.drum_slot_patterns[s_idx];
                        let _ = self.cmd_tx.push(TransportCmd::SetDrumSlot(s_idx));
                    }
                }

                ui.add_space(4.0);
                ui.separator();
                ui.add_space(4.0);

                let current_shown = self.drum_slot_presets[slot];
                let combo_label = format!("[{}] {}", current_shown.genre(), current_shown.label());
                egui::ComboBox::from_id_salt(("drum_preset_combo", slot))
                    .selected_text(
                        egui::RichText::new(combo_label.clone())
                            .monospace()
                            .size(10.0)
                            .color(slot_col),
                    )
                    .width((ui.available_width() * 0.28).clamp(160.0, 240.0))
                    .show_ui(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut self.drum_search_query)
                                    .hint_text("Search...")
                                    .desired_width(155.0),
                            );
                            if !self.drum_search_query.is_empty() && ui.small_button("X").clicked() {
                                self.drum_search_query.clear();
                            }
                        });
                        ui.separator();
                        let q = self.drum_search_query.trim().to_lowercase();
                        let mut current_genre = "";
                        for preset in DrumPreset::ALL {
                            if !q.is_empty()
                                && !preset.label().to_lowercase().contains(&q)
                                && !preset.genre().to_lowercase().contains(&q)
                            {
                                continue;
                            }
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
                                ui.close();
                            }
                        }
                    });

                ui.add_space(4.0);
                ui.separator();
                ui.add_space(4.0);

                if Self::te_button(ui, "+1B", false, slot_col)
                    .on_hover_text("Insert 1-bar drum clip at playhead")
                    .clicked()
                {
                    let spb = (((60.0 / self.telemetry.bpm.max(40.0)) * 4.0) * self.sample_rate).max(1.0);
                    let cur_bar = (self.telemetry.playhead as f32 / spb).floor() as usize;
                    let _ = self.cmd_tx.push(TransportCmd::AddDrumClip(DrumClip {
                        track: self.telemetry.active_track,
                        start_bar: cur_bar,
                        length_bars: 1,
                        pattern_slot: slot,
                    }));
                    self.set_banner(format!(
                        "ADDED PAT {} TO TRK {:02} @ BAR {}",
                        (b'A' + slot as u8) as char,
                        self.telemetry.active_track + 1,
                        cur_bar + 1
                    ));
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
                    egui::RichText::new(format!("{} · 1 BAR (16 STEPS)", SLOT_LABELS[slot]))
                        .monospace()
                        .size(10.0)
                        .color(slot_col),
                );
                ui.add_space(6.0);
                ui.label(egui::RichText::new("KIT").monospace().size(9.5).color(TE_AMBER));
                egui::ComboBox::from_id_salt("drum_kit_mode_combo")
                    .selected_text(
                        egui::RichText::new(self.drum_kit_mode.label())
                            .monospace()
                            .size(9.5)
                            .color(TE_MINT),
                    )
                    .width((ui.available_width() * 0.16).clamp(115.0, 165.0))
                    .show_ui(ui, |ui| {
                        for kit in DrumKitMode::ALL {
                            if ui.selectable_label(self.drum_kit_mode == kit, kit.label()).clicked() {
                                self.drum_kit_mode = kit;
                                let _ = self.cmd_tx.push(TransportCmd::SetDrumKitMode(kit));
                            }
                        }
                    });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let s_w = (ui.available_width() * 0.18).clamp(72.0, 135.0);
                    let mut vol_v = self.drum_vol;
                    if ui
                        .add_sized(
                            [s_w, 18.0],
                            egui::Slider::new(&mut vol_v, 0.0..=1.5)
                                .text("VOL")
                                .custom_formatter(|v, _| {
                                    if v <= 0.001 {
                                        "-inf dB".to_string()
                                    } else {
                                        format!("{:+.1} dB", 20.0 * (v as f32).log10())
                                    }
                                }),
                        )
                        .changed()
                    {
                        self.drum_vol = vol_v;
                        let _ = self.cmd_tx.push(TransportCmd::SetDrumVolume(vol_v));
                    }

                    ui.add_space(8.0);

                    let mut sw_v = self.drum_swing;
                    if ui
                        .add_sized(
                            [s_w, 18.0],
                            egui::Slider::new(&mut sw_v, 0.0..=0.4)
                                .text("SWG")
                                .custom_formatter(|v, _| format!("{:.0}%", (v / 0.4 * 100.0).clamp(0.0, 100.0))),
                        )
                        .changed()
                    {
                        self.drum_swing = sw_v;
                        let _ = self.cmd_tx.push(TransportCmd::SetDrumSwing(sw_v));
                    }

                    ui.add_space(8.0);

                    let mut tn_v = self.drum_tone;
                    if ui
                        .add_sized(
                            [s_w, 18.0],
                            egui::Slider::new(&mut tn_v, 0.0..=1.0)
                                .text("TONE")
                                .custom_formatter(|v, _| format!("{:.0}%", (v * 100.0).clamp(0.0, 100.0))),
                        )
                        .changed()
                    {
                        self.drum_tone = tn_v;
                        let _ = self.cmd_tx.push(TransportCmd::SetDrumTone(tn_v));
                    }
                });
            });

            ui.add_space(4.0);

            // === POCKET OPERATOR K.O! / MR. GAME & WATCH LCD ===
            let lcd_h = (ui.available_height() * 0.30).clamp(86.0, 145.0);
            let (bezel_r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), lcd_h), Sense::hover());
            let lp = ui.painter_at(bezel_r);
            let lcd_bg = Color32::from_rgb(174, 184, 152);
            let lcd_ghost = Color32::from_rgb(154, 164, 134);
            let lcd_ink = Color32::from_rgb(22, 28, 20);

            // Dark PCB / PO housing bezel + solder pins along top & bottom
            lp.rect_filled(bezel_r, 6.0, Color32::from_rgb(24, 25, 29));
            lp.rect_stroke(bezel_r, 6.0, Stroke::new(1.5, Color32::from_rgb(56, 58, 66)), egui::StrokeKind::Inside);
            let lcd_r = bezel_r.shrink2(Vec2::new(8.0, 6.0));
            let pin_count = 24;
            for i in 0..pin_count {
                let px = lcd_r.left() + 14.0 + (i as f32 / (pin_count - 1) as f32) * (lcd_r.width() - 28.0);
                lp.rect_filled(Rect::from_center_size(Pos2::new(px, bezel_r.top() + 3.0), Vec2::new(3.0, 4.0)), 0.5, Color32::from_rgb(175, 180, 188));
                lp.rect_filled(Rect::from_center_size(Pos2::new(px, bezel_r.bottom() - 3.0), Vec2::new(3.0, 4.0)), 0.5, Color32::from_rgb(175, 180, 188));
            }
            lp.rect_filled(lcd_r, 4.0, lcd_bg);
            lp.rect_stroke(lcd_r, 4.0, Stroke::new(1.5, Color32::from_rgb(42, 46, 38)), egui::StrokeKind::Inside);

            let drums_running = self.telemetry.is_playing || self.telemetry.drum_audition;
            let cur_step_opt = if drums_running {
                self.telemetry.drum_current_step.map(|s| s % DRUM_STEPS)
            } else {
                None
            };
            let kick_hit = cur_step_opt.map(|s| self.drum_pattern[0][s] > 0).unwrap_or(false);
            let snare_hit = cur_step_opt.map(|s| self.drum_pattern[1][s] > 0 || self.drum_pattern[5][s] > 0).unwrap_or(false);
            let chh_hit = cur_step_opt.map(|s| self.drum_pattern[2][s] > 0).unwrap_or(false);
            let ohh_hit = cur_step_opt.map(|s| self.drum_pattern[3][s] > 0).unwrap_or(false);
            let tom_hit = cur_step_opt.map(|s| self.drum_pattern[4][s] > 0).unwrap_or(false);

            let step_parity = cur_step_opt.map(|s| s % 2 == 1).unwrap_or(false);
            let groove_phase = if drums_running {
                if step_parity { 1.0f32 } else { -1.0f32 }
            } else {
                0.0f32
            };
            let head_bob = if drums_running {
                if kick_hit || snare_hit { 2.6 } else if step_parity { 1.4 } else { -0.8 }
            } else {
                0.0
            };

            // Mr. Game & Watch Drummer scaled cleanly to LCD height
            let gw_scale = (lcd_r.height() / 82.0).clamp(0.85, 1.6);
            let gw_cx = lcd_r.left() + lcd_r.width() * 0.21;
            let gw_bot = lcd_r.bottom() - 8.0 * gw_scale;
            let lean_x = groove_phase * 2.2 * gw_scale;
            let head_c = Pos2::new(gw_cx + lean_x * 0.9, gw_bot - (45.0 - head_bob) * gw_scale);
            let neck = Pos2::new(gw_cx + lean_x * 0.5, gw_bot - (36.0 - head_bob * 0.5) * gw_scale);
            let hip = Pos2::new(gw_cx, gw_bot - 17.0 * gw_scale);
            let hh_x = gw_cx + 40.0 * gw_scale;
            let crash_x = gw_cx - 46.0 * gw_scale;
            let kick_c = Pos2::new(gw_cx + 16.0 * gw_scale, gw_bot - 13.0 * gw_scale);
            let snare_p = Pos2::new(gw_cx - 22.0 * gw_scale, gw_bot - 22.0 * gw_scale);
            let tom_p = Pos2::new(gw_cx + 14.0 * gw_scale, gw_bot - 30.0 * gw_scale);

            // Ghost LCD segments matching EVERY moving Game & Watch element
            let crash_y_ghost = gw_bot - 45.0 * gw_scale;
            let rest_neck = Pos2::new(gw_cx, gw_bot - 36.0 * gw_scale);

            // Head & cap bob/lean ghosts
            for lx in [-2.0 * gw_scale, 2.0 * gw_scale] {
                let gh_c = Pos2::new(gw_cx + lx, gw_bot - (45.0 - 2.6) * gw_scale);
                lp.circle_filled(gh_c, 7.6 * gw_scale, lcd_ghost);
                lp.line_segment(
                    [Pos2::new(gh_c.x + 2.0 * gw_scale, gh_c.y - 4.0 * gw_scale), Pos2::new(gh_c.x + 11.0 * gw_scale, gh_c.y - 3.5 * gw_scale)],
                    Stroke::new(2.2 * gw_scale, lcd_ghost),
                );
            }

            // Kick shockwave + kick-hit leg + pedal beater ghosts
            lp.circle_stroke(kick_c, 16.5 * gw_scale, Stroke::new(1.2, lcd_ghost));
            let k_hit_knee = Pos2::new(gw_cx + 8.0 * gw_scale, gw_bot - 11.0 * gw_scale);
            let k_hit_foot = Pos2::new(gw_cx + 5.0 * gw_scale, gw_bot - 1.5 * gw_scale);
            lp.line_segment([hip, k_hit_knee], Stroke::new(2.8 * gw_scale, lcd_ghost));
            lp.line_segment([k_hit_knee, k_hit_foot], Stroke::new(2.6 * gw_scale, lcd_ghost));
            lp.line_segment(
                [Pos2::new(kick_c.x - 12.0 * gw_scale, gw_bot), Pos2::new(kick_c.x - 10.5 * gw_scale, kick_c.y + 1.0 * gw_scale)],
                Stroke::new(1.5, lcd_ghost),
            );

            // Crash tilted + vibration ghosts, and open hi-hat ghost
            lp.line_segment(
                [Pos2::new(crash_x - 10.5 * gw_scale, crash_y_ghost - 3.2 * gw_scale), Pos2::new(crash_x + 10.5 * gw_scale, crash_y_ghost + 3.2 * gw_scale)],
                Stroke::new(2.2 * gw_scale, lcd_ghost),
            );
            lp.line_segment(
                [Pos2::new(crash_x - 13.0 * gw_scale, crash_y_ghost - 6.0 * gw_scale), Pos2::new(crash_x - 7.0 * gw_scale, crash_y_ghost - 8.5 * gw_scale)],
                Stroke::new(1.2, lcd_ghost),
            );
            lp.line_segment(
                [Pos2::new(crash_x + 7.0 * gw_scale, crash_y_ghost - 6.5 * gw_scale), Pos2::new(crash_x + 13.0 * gw_scale, crash_y_ghost - 4.0 * gw_scale)],
                Stroke::new(1.2, lcd_ghost),
            );
            lp.line_segment(
                [Pos2::new(hh_x - 9.0 * gw_scale, gw_bot - 42.0 * gw_scale), Pos2::new(hh_x + 9.0 * gw_scale, gw_bot - 42.0 * gw_scale)],
                Stroke::new(1.8 * gw_scale, lcd_ghost),
            );

            // Left arm ghost poses (crash, snare, resting-up, resting-down)
            let l_crash_hand = Pos2::new(crash_x + 18.0 * gw_scale, crash_y_ghost + 2.0 * gw_scale);
            let l_crash_tip = Pos2::new(crash_x + 3.0 * gw_scale, crash_y_ghost - 0.5 * gw_scale);
            let l_snare_hand = Pos2::new(snare_p.x + 8.0 * gw_scale, snare_p.y - 6.0 * gw_scale);
            let l_snare_tip = Pos2::new(snare_p.x, snare_p.y - 2.5 * gw_scale);
            let l_rest_up_h = Pos2::new(gw_cx - 17.0 * gw_scale, gw_bot - (33.0 - 3.2) * gw_scale);
            let l_rest_up_t = Pos2::new(snare_p.x + 2.0 * gw_scale, snare_p.y - (10.0 - 3.2) * gw_scale);
            let l_rest_dn_h = Pos2::new(gw_cx - 17.0 * gw_scale, gw_bot - 33.0 * gw_scale);
            let l_rest_dn_t = Pos2::new(snare_p.x + 2.0 * gw_scale, snare_p.y - 10.0 * gw_scale);
            for (h, t) in [
                (l_crash_hand, l_crash_tip),
                (l_snare_hand, l_snare_tip),
                (l_rest_up_h, l_rest_up_t),
                (l_rest_dn_h, l_rest_dn_t),
            ] {
                lp.line_segment([rest_neck, h], Stroke::new(2.2 * gw_scale, lcd_ghost));
                lp.line_segment([h, t], Stroke::new(1.4 * gw_scale, lcd_ghost));
            }

            // Right arm ghost poses (hi-hat down/up, tom, resting-up, resting-down)
            let r_hh_hand = Pos2::new(hh_x - 15.0 * gw_scale, gw_bot - 41.0 * gw_scale);
            let r_hh_up_hand = Pos2::new(hh_x - 15.0 * gw_scale, gw_bot - (41.0 - 3.2) * gw_scale);
            let r_hh_tip = Pos2::new(hh_x - 1.0 * gw_scale, gw_bot - 39.0 * gw_scale);
            let r_tom_hand = Pos2::new(tom_p.x - 4.0 * gw_scale, tom_p.y - 7.0 * gw_scale);
            let r_tom_tip = Pos2::new(tom_p.x + 2.0 * gw_scale, tom_p.y - 3.0 * gw_scale);
            let r_rest_up_h = Pos2::new(gw_cx + 18.0 * gw_scale, gw_bot - (34.0 - 3.2) * gw_scale);
            let r_rest_up_t = Pos2::new(hh_x - 6.0 * gw_scale, gw_bot - (44.0 - 3.2) * gw_scale);
            let r_rest_dn_h = Pos2::new(gw_cx + 18.0 * gw_scale, gw_bot - 34.0 * gw_scale);
            let r_rest_dn_t = Pos2::new(hh_x - 6.0 * gw_scale, gw_bot - 44.0 * gw_scale);
            for (h, t) in [
                (r_hh_hand, r_hh_tip),
                (r_hh_up_hand, r_hh_tip),
                (r_tom_hand, r_tom_tip),
                (r_rest_up_h, r_rest_up_t),
                (r_rest_dn_h, r_rest_dn_t),
            ] {
                lp.line_segment([rest_neck, h], Stroke::new(2.2 * gw_scale, lcd_ghost));
                lp.line_segment([h, t], Stroke::new(1.4 * gw_scale, lcd_ghost));
            }

            // Impact & BOTH musical note ghost glyphs (♪ and ♫)
            lp.text(Pos2::new(crash_x, crash_y_ghost - 13.0 * gw_scale), egui::Align2::CENTER_CENTER, "*", egui::FontId::monospace(14.0 * gw_scale), lcd_ghost);
            lp.text(Pos2::new(snare_p.x - 10.0 * gw_scale, snare_p.y - 12.0 * gw_scale), egui::Align2::CENTER_CENTER, "*", egui::FontId::monospace(14.0 * gw_scale), lcd_ghost);
            lp.text(Pos2::new(hh_x + 12.0 * gw_scale, gw_bot - 43.0 * gw_scale), egui::Align2::CENTER_CENTER, "x", egui::FontId::monospace(13.0 * gw_scale), lcd_ghost);
            lp.text(Pos2::new(tom_p.x + 11.0 * gw_scale, tom_p.y - 11.0 * gw_scale), egui::Align2::CENTER_CENTER, "!", egui::FontId::monospace(12.0 * gw_scale), lcd_ghost);
            lp.text(Pos2::new(gw_cx + 58.0 * gw_scale, gw_bot - 49.0 * gw_scale), egui::Align2::CENTER_CENTER, "♪", egui::FontId::monospace(15.0 * gw_scale), lcd_ghost);
            lp.text(Pos2::new(gw_cx + 58.0 * gw_scale, gw_bot - 54.0 * gw_scale), egui::Align2::CENTER_CENTER, "♫", egui::FontId::monospace(15.0 * gw_scale), lcd_ghost);

            // Floor line
            lp.line_segment(
                [Pos2::new(crash_x - 14.0 * gw_scale, gw_bot), Pos2::new(hh_x + 18.0 * gw_scale, gw_bot)],
                Stroke::new(1.5, lcd_ink),
            );

            // Drum throne (stool) behind drummer
            lp.rect_filled(Rect::from_center_size(Pos2::new(gw_cx - 2.0 * gw_scale, gw_bot - 15.5 * gw_scale), Vec2::new(12.0 * gw_scale, 3.2 * gw_scale)), 1.0, lcd_ink);
            lp.line_segment([Pos2::new(gw_cx - 2.0 * gw_scale, gw_bot - 14.0 * gw_scale), Pos2::new(gw_cx - 2.0 * gw_scale, gw_bot)], Stroke::new(2.0, lcd_ink));

            // Drummer silhouette (chunky Game & Watch head + cap visor + torso + seated legs)
            lp.circle_filled(head_c, 7.8 * gw_scale, lcd_ink);
            lp.line_segment(
                [Pos2::new(head_c.x + 2.0 * gw_scale, head_c.y - 4.0 * gw_scale), Pos2::new(head_c.x + 11.0 * gw_scale, head_c.y - 3.5 * gw_scale)],
                Stroke::new(2.4 * gw_scale, lcd_ink),
            );
            lp.line_segment([neck, hip], Stroke::new(4.5 * gw_scale, lcd_ink));
            // Left planted leg
            lp.line_segment([hip, Pos2::new(gw_cx - 11.0 * gw_scale, gw_bot - 8.0 * gw_scale)], Stroke::new(3.0 * gw_scale, lcd_ink));
            lp.line_segment([Pos2::new(gw_cx - 11.0 * gw_scale, gw_bot - 8.0 * gw_scale), Pos2::new(gw_cx - 11.0 * gw_scale, gw_bot)], Stroke::new(2.8 * gw_scale, lcd_ink));
            // Right kick-pedal leg
            let kick_knee = Pos2::new(gw_cx + 8.0 * gw_scale, gw_bot - (if kick_hit { 11.0 } else { 14.0 }) * gw_scale);
            let kick_foot = Pos2::new(gw_cx + 5.0 * gw_scale, gw_bot - (if kick_hit { 1.5 } else { 5.0 }) * gw_scale);
            lp.line_segment([hip, kick_knee], Stroke::new(3.0 * gw_scale, lcd_ink));
            lp.line_segment([kick_knee, kick_foot], Stroke::new(2.8 * gw_scale, lcd_ink));

            // Kick drum + pedal beater + mounted rack tom
            lp.circle_stroke(kick_c, 12.0 * gw_scale, Stroke::new(2.4 * gw_scale, lcd_ink));
            lp.circle_filled(kick_c, 3.0 * gw_scale, lcd_ink);
            // Pedal & beater
            let beater_x = if kick_hit { kick_c.x - 10.5 * gw_scale } else { kick_c.x - 15.0 * gw_scale };
            lp.line_segment(
                [Pos2::new(kick_c.x - 12.0 * gw_scale, gw_bot), Pos2::new(beater_x, kick_c.y + 1.0 * gw_scale)],
                Stroke::new(1.6, lcd_ink),
            );
            lp.circle_filled(Pos2::new(beater_x, kick_c.y + 1.0 * gw_scale), 1.8 * gw_scale, lcd_ink);
            if kick_hit {
                lp.circle_stroke(kick_c, 16.5 * gw_scale, Stroke::new(1.4, lcd_ink));
            }
            lp.line_segment([Pos2::new(kick_c.x - 2.0 * gw_scale, kick_c.y - 12.0 * gw_scale), Pos2::new(tom_p.x, tom_p.y + 3.0 * gw_scale)], Stroke::new(1.8, lcd_ink));
            lp.rect_filled(Rect::from_center_size(tom_p, Vec2::new(14.0 * gw_scale, 6.0 * gw_scale)), 1.2, lcd_ink);

            // Snare on stand
            lp.rect_filled(Rect::from_center_size(snare_p, Vec2::new(16.0 * gw_scale, 5.2 * gw_scale)), 1.0, lcd_ink);
            lp.line_segment([Pos2::new(snare_p.x, snare_p.y + 2.6 * gw_scale), Pos2::new(snare_p.x, gw_bot)], Stroke::new(1.6, lcd_ink));

            // Crash cymbal on left stand (tilts and vibrates when struck!)
            let crash_y = gw_bot - 45.0 * gw_scale;
            lp.line_segment([Pos2::new(crash_x, gw_bot), Pos2::new(crash_x, crash_y)], Stroke::new(1.6, lcd_ink));
            let crash_tilt = if ohh_hit { 3.2 * gw_scale } else { 0.0 };
            let crash_l = Pos2::new(crash_x - 10.5 * gw_scale, crash_y - crash_tilt);
            let crash_r = Pos2::new(crash_x + 10.5 * gw_scale, crash_y + crash_tilt);
            lp.line_segment([crash_l, crash_r], Stroke::new(2.4 * gw_scale, lcd_ink));
            if ohh_hit {
                lp.line_segment(
                    [Pos2::new(crash_x - 13.0 * gw_scale, crash_y - 6.0 * gw_scale), Pos2::new(crash_x - 7.0 * gw_scale, crash_y - 8.5 * gw_scale)],
                    Stroke::new(1.3, lcd_ink),
                );
                lp.line_segment(
                    [Pos2::new(crash_x + 7.0 * gw_scale, crash_y - 6.5 * gw_scale), Pos2::new(crash_x + 13.0 * gw_scale, crash_y - 4.0 * gw_scale)],
                    Stroke::new(1.3, lcd_ink),
                );
            }

            // Hi-hat stand & cymbals
            lp.line_segment([Pos2::new(hh_x, gw_bot), Pos2::new(hh_x, gw_bot - 39.0 * gw_scale)], Stroke::new(1.8, lcd_ink));
            let hh_gap = if ohh_hit { 5.0 * gw_scale } else { 1.8 * gw_scale };
            lp.line_segment([Pos2::new(hh_x - 9.0 * gw_scale, gw_bot - 37.0 * gw_scale), Pos2::new(hh_x + 9.0 * gw_scale, gw_bot - 37.0 * gw_scale)], Stroke::new(2.0 * gw_scale, lcd_ink));
            lp.line_segment([Pos2::new(hh_x - 9.0 * gw_scale, gw_bot - 37.0 * gw_scale - hh_gap), Pos2::new(hh_x + 9.0 * gw_scale, gw_bot - 37.0 * gw_scale - hh_gap)], Stroke::new(2.0 * gw_scale, lcd_ink));

            // Arms + Drumsticks: physically reach and strike snare, crash cymbal, tom, and hi-hat!
            let l_elbow_bob = if drums_running && step_parity { -3.2 } else { 0.0 };
            let r_elbow_bob = if drums_running && !step_parity { -3.2 } else { 0.0 };
            let l_hand = if ohh_hit {
                Pos2::new(crash_x + 18.0 * gw_scale, crash_y + 2.0 * gw_scale)
            } else if snare_hit {
                Pos2::new(snare_p.x + 8.0 * gw_scale, snare_p.y - 6.0 * gw_scale)
            } else {
                Pos2::new(gw_cx - 17.0 * gw_scale, gw_bot - (33.0 + l_elbow_bob) * gw_scale)
            };
            let l_stick_tip = if ohh_hit {
                Pos2::new(crash_x + 3.0 * gw_scale, crash_y - 0.5 * gw_scale)
            } else if snare_hit {
                Pos2::new(snare_p.x, snare_p.y - 2.5 * gw_scale)
            } else {
                Pos2::new(snare_p.x + 2.0 * gw_scale, snare_p.y - (10.0 + l_elbow_bob) * gw_scale)
            };

            let r_hand = if chh_hit {
                Pos2::new(hh_x - 15.0 * gw_scale, gw_bot - (41.0 + r_elbow_bob) * gw_scale)
            } else if tom_hit {
                Pos2::new(tom_p.x - 4.0 * gw_scale, tom_p.y - 7.0 * gw_scale)
            } else {
                Pos2::new(gw_cx + 18.0 * gw_scale, gw_bot - (34.0 + r_elbow_bob) * gw_scale)
            };
            let r_stick_tip = if chh_hit {
                Pos2::new(hh_x - 1.0 * gw_scale, gw_bot - 39.0 * gw_scale)
            } else if tom_hit {
                Pos2::new(tom_p.x + 2.0 * gw_scale, tom_p.y - 3.0 * gw_scale)
            } else {
                Pos2::new(hh_x - 6.0 * gw_scale, gw_bot - (44.0 + r_elbow_bob) * gw_scale)
            };

            lp.line_segment([neck, l_hand], Stroke::new(2.6 * gw_scale, lcd_ink));
            lp.line_segment([l_hand, l_stick_tip], Stroke::new(1.6 * gw_scale, lcd_ink));
            lp.line_segment([neck, r_hand], Stroke::new(2.6 * gw_scale, lcd_ink));
            lp.line_segment([r_hand, r_stick_tip], Stroke::new(1.6 * gw_scale, lcd_ink));

            if snare_hit {
                lp.text(Pos2::new(snare_p.x - 10.0 * gw_scale, snare_p.y - 12.0 * gw_scale), egui::Align2::CENTER_CENTER, "*", egui::FontId::monospace(14.0 * gw_scale), lcd_ink);
            }
            if chh_hit {
                lp.text(Pos2::new(hh_x + 12.0 * gw_scale, gw_bot - 43.0 * gw_scale), egui::Align2::CENTER_CENTER, "x", egui::FontId::monospace(13.0 * gw_scale), lcd_ink);
            }
            if ohh_hit {
                lp.text(Pos2::new(crash_x, crash_y - 13.0 * gw_scale), egui::Align2::CENTER_CENTER, "*", egui::FontId::monospace(14.0 * gw_scale), lcd_ink);
            }
            if tom_hit {
                lp.text(Pos2::new(tom_p.x + 11.0 * gw_scale, tom_p.y - 11.0 * gw_scale), egui::Align2::CENTER_CENTER, "!", egui::FontId::monospace(12.0 * gw_scale), lcd_ink);
            }
            if drums_running {
                let note_y = gw_bot - (if step_parity { 54.0 } else { 49.0 }) * gw_scale;
                let note_glyph = if step_parity { "♫" } else { "♪" };
                lp.text(Pos2::new(gw_cx + 58.0 * gw_scale, note_y), egui::Align2::CENTER_CENTER, note_glyph, egui::FontId::monospace(15.0 * gw_scale), lcd_ink);
            }

            // Right side of LCD: PO-KO segmented status + mini VU + 16-step LCD bar
            let info_x = lcd_r.left() + lcd_r.width() * 0.44;
            let kit_lbl = self.drum_kit_mode.short_label();
            lp.text(
                Pos2::new(info_x, lcd_r.top() + 8.0),
                egui::Align2::LEFT_TOP,
                format!("DRUMS  {}  {}  BPM:{:.0}", SLOT_LABELS[slot], kit_lbl, self.telemetry.bpm),
                egui::FontId::monospace(12.0),
                lcd_ink,
            );
            lp.text(
                Pos2::new(info_x, lcd_r.top() + 26.0),
                egui::Align2::LEFT_TOP,
                format!("{}  1-BAR", self.drum_slot_presets[slot].label()),
                egui::FontId::monospace(10.0),
                lcd_ink,
            );

            // Mini LCD beat-level bars on top-right
            let vu_x = lcd_r.right() - 48.0;
            let hit_energy = (kick_hit as u8 + snare_hit as u8 + chh_hit as u8 + ohh_hit as u8 + tom_hit as u8) as usize;
            for b in 0..4 {
                let by = lcd_r.top() + 30.0 - b as f32 * 6.5;
                let br = Rect::from_min_size(Pos2::new(vu_x, by), Vec2::new(34.0, 4.5));
                lp.rect_filled(br, 1.0, if hit_energy > b { lcd_ink } else { lcd_ghost });
            }

            let bar_w = (lcd_r.right() - 14.0 - info_x).max(120.0);
            let seg_w = (bar_w - 15.0 * 2.0) / 16.0;
            for st in 0..16 {
                let sx = info_x + st as f32 * (seg_w + 2.0);
                let sr = Rect::from_min_size(Pos2::new(sx, lcd_r.bottom() - 16.0), Vec2::new(seg_w, 8.0));
                let active_s = cur_step_opt == Some(st);
                lp.rect_filled(sr, 1.0, if active_s { lcd_ink } else { lcd_ghost });
            }

            ui.add_space(4.0);

            // === MATRIZ TÁCTIL POCKET OPERATOR (6 VOCES x 16 MICRO-SWITCHES) ===
            let grid_area = ui.available_rect_before_wrap();
            let pad_w = (grid_area.width() * 0.075).clamp(52.0, 84.0);
            let gap = 4.0;
            let header_h = 14.0;
            let row_h = ((grid_area.height() - header_h - gap * DRUM_VOICES as f32) / DRUM_VOICES as f32).clamp(20.0, 68.0);
            let step_w = ((grid_area.width() - pad_w - gap * 16.0) / 16.0).max(16.0);

            // Step numbers 1..16 above the matrix
            for s in 0..16 {
                let x0 = grid_area.left() + pad_w + gap + s as f32 * (step_w + gap);
                let is_beat = s % 4 == 0;
                let is_now = cur_step_opt == Some(s);
                let num_col = if is_now {
                    th.text_primary
                } else if is_beat {
                    slot_col
                } else {
                    th.text_muted
                };
                p.text(
                    Pos2::new(x0 + step_w * 0.5, grid_area.top() + header_h * 0.5),
                    egui::Align2::CENTER_CENTER,
                    format!("{}", s + 1),
                    egui::FontId::monospace(9.0),
                    num_col,
                );
            }

            for v in 0..DRUM_VOICES {
                let y0 = grid_area.top() + header_h + v as f32 * (row_h + gap);

                let pad_rect = Rect::from_min_size(Pos2::new(grid_area.left(), y0), Vec2::new(pad_w, row_h));
                let pad_resp = ui.interact(pad_rect, ui.scope_id().with(("drum_pad", v)), Sense::click());
                if pad_resp.clicked() {
                    let _ = self.cmd_tx.push(TransportCmd::TriggerDrumVoice(v));
                }

                // Physical PO pad button
                p.rect_filled(pad_rect, 4.0, th.surface_alt);
                p.rect_stroke(
                    pad_rect,
                    4.0,
                    Stroke::new(
                        1.2,
                        if pad_resp.hovered() { slot_col } else { th.panel_border },
                    ),
                    egui::StrokeKind::Inside,
                );
                p.text(
                    pad_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    DRUM_VOICE_NAMES[v],
                    egui::FontId::monospace(9.5),
                    th.text_primary,
                );

                for s in 0..16 {
                    let global_step = s;
                    let x0 = grid_area.left() + pad_w + gap + s as f32 * (step_w + gap);
                    let cell_rect = Rect::from_min_size(Pos2::new(x0, y0), Vec2::new(step_w, row_h));

                    let cell_resp = ui.interact(
                        cell_rect,
                        ui.scope_id().with(("drum_cell", slot, v, global_step)),
                        Sense::click(),
                    );

                    let cur_vel = self.drum_pattern[v][global_step];
                    if cell_resp.secondary_clicked() && cur_vel > 0 {
                        self.drum_pattern[v][global_step] = 0;
                        self.drum_slot_patterns[slot][v][global_step] = 0;
                        let _ = self.cmd_tx.push(TransportCmd::SetDrumStep {
                            voice: v,
                            step: global_step,
                            vel: 0,
                        });
                    } else if cell_resp.clicked() {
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
                    let is_playhead_step = cur_step_opt == Some(global_step);

                    // Pocket Operator Micro-Switch: glowing ring underneath + silver square + black plunger
                    let ring_col = if is_playhead_step {
                        Color32::WHITE
                    } else if cur_vel > 0 {
                        let alpha = match cur_vel {
                            1 => 110,
                            2 => 185,
                            _ => 255,
                        };
                        Color32::from_rgba_unmultiplied(slot_col.r(), slot_col.g(), slot_col.b(), alpha)
                    } else if is_beat_start {
                        Color32::from_rgb(56, 58, 68)
                    } else {
                        Color32::from_rgb(32, 34, 40)
                    };

                    p.rect_filled(cell_rect, 4.0, ring_col);
                    let sw_rect = cell_rect.shrink(2.5);
                    let sw_fill = if cur_vel > 0 {
                        Color32::from_rgb(206, 210, 216)
                    } else {
                        Color32::from_rgb(138, 142, 150)
                    };
                    p.rect_filled(sw_rect, 2.5, sw_fill);
                    let plunger_r = (sw_rect.width().min(sw_rect.height()) * 0.28).clamp(3.0, 6.5);
                    p.circle_filled(sw_rect.center(), plunger_r, Color32::from_rgb(22, 24, 28));
                    if cur_vel > 0 {
                        p.circle_filled(
                            Pos2::new(sw_rect.center().x, sw_rect.top() + 3.0),
                            1.8,
                            slot_col,
                        );
                    }
                }
            }
        });
    }
}