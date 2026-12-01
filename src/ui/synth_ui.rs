use crate::types::{
    ChordQuality, TransportCmd, PEAK_BUCKET_SIZE, PIANO_KEYS_COUNT, STRUM_STRINGS, TOTAL_BUCKETS, WAVEFORM_BINS,
};
use crate::ui::{FihhlabApp, TE_AMBER, TE_CYAN, TE_OLED_BG, TE_ORANGE, TE_PANEL_DARK, TRACK_COLORS};
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke, Vec2};
use std::f32::consts::PI;

impl FihhlabApp {
    /// Encoder rotatorio estilo OP-1: cavidad circular en el chasis con perilla central de color
    fn op1_color_encoder(
        ui: &mut egui::Ui,
        label: &str,
        value: &mut f32,
        min: f32,
        max: f32,
        cap_color: Color32,
        cell_size: Vec2,
    ) -> bool {
        let mut changed = false;
        let (rect, resp) = ui.allocate_exact_size(cell_size, Sense::drag());

        if resp.dragged() {
            let delta = -resp.drag_delta().y * ((max - min) / 130.0);
            *value = (*value + delta).clamp(min, max);
            changed = true;
        }
        if resp.double_clicked() {
            *value = (min + max) * 0.5;
            changed = true;
        }
        if resp.hovered() || resp.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
        }

        let p = ui.painter_at(rect);
        p.rect_filled(rect, 4.0, Color32::from_rgb(224, 226, 230));
        p.rect_stroke(
            rect,
            4.0,
            Stroke::new(1.0, Color32::from_rgb(168, 172, 178)),
            egui::StrokeKind::Inside,
        );

        let center = Pos2::new(rect.center().x, rect.center().y - 6.0);
        let outer_r = (cell_size.x.min(cell_size.y) * 0.34).clamp(18.0, 34.0);
        let cap_r = outer_r * 0.52;
        let norm = ((*value - min) / (max - min)).clamp(0.0, 1.0);

        p.circle_filled(center, outer_r, Color32::from_rgb(212, 215, 220));
        p.circle_stroke(center, outer_r, Stroke::new(1.2, Color32::from_rgb(155, 160, 168)));

        let start_a = PI * 0.75;
        let sweep = PI * 1.5;
        let segs = 24;
        for s in 0..segs {
            let t0 = s as f32 / segs as f32;
            let t1 = (s + 1) as f32 / segs as f32;
            let a0 = start_a + t0 * sweep;
            let a1 = start_a + t1 * sweep;
            let p0 = Pos2::new(center.x + a0.cos() * (outer_r - 2.5), center.y + a0.sin() * (outer_r - 2.5));
            let p1 = Pos2::new(center.x + a1.cos() * (outer_r - 2.5), center.y + a1.sin() * (outer_r - 2.5));
            let col = if t1 <= norm {
                cap_color
            } else {
                Color32::from_rgb(185, 189, 196)
            };
            p.line_segment([p0, p1], Stroke::new(2.0, col));
        }

        p.circle_filled(
            Pos2::new(center.x + 1.5, center.y + 2.0),
            cap_r,
            Color32::from_rgba_unmultiplied(0, 0, 0, 55),
        );
        p.circle_filled(center, cap_r, cap_color);
        p.circle_stroke(
            center,
            cap_r,
            Stroke::new(1.2, Color32::from_rgba_unmultiplied(255, 255, 255, 80)),
        );

        let cur_a = start_a + norm * sweep;
        let m0 = Pos2::new(
            center.x + cur_a.cos() * (cap_r * 0.25),
            center.y + cur_a.sin() * (cap_r * 0.25),
        );
        let m1 = Pos2::new(
            center.x + cur_a.cos() * (cap_r * 0.85),
            center.y + cur_a.sin() * (cap_r * 0.85),
        );
        p.line_segment([m0, m1], Stroke::new(2.0, Color32::WHITE));

        p.text(
            Pos2::new(rect.center().x, rect.bottom() - 9.0),
            egui::Align2::CENTER_CENTER,
            label,
            egui::FontId::monospace(8.5),
            Color32::from_rgb(55, 58, 66),
        );

        changed
    }

    pub fn draw_synth_console(&mut self, ui: &mut egui::Ui, screen_h: f32) {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), screen_h), Sense::hover());
        let p = ui.painter_at(rect);

        p.rect_filled(rect, 10.0, Color32::from_rgb(206, 209, 214));
        p.rect_stroke(rect, 10.0, Stroke::new(1.5, Color32::from_gray(120)), egui::StrokeKind::Inside);

        let chromatic_keys: [(egui::Key, i32, &str, bool); PIANO_KEYS_COUNT] = [
            (egui::Key::A, 60, "A", false),
            (egui::Key::W, 61, "W", true),
            (egui::Key::S, 62, "S", false),
            (egui::Key::E, 63, "E", true),
            (egui::Key::D, 64, "D", false),
            (egui::Key::F, 65, "F", false),
            (egui::Key::T, 66, "T", true),
            (egui::Key::G, 67, "G", false),
            (egui::Key::Y, 68, "Y", true),
            (egui::Key::H, 69, "H", false),
            (egui::Key::U, 70, "U", true),
            (egui::Key::J, 71, "J", false),
            (egui::Key::K, 72, "K", false),
            (egui::Key::O, 73, "O", true),
            (egui::Key::L, 74, "L", false),
            (egui::Key::P, 75, "P", true),
            (egui::Key::Semicolon, 76, ";", false),
        ];

        let mut any_kb_held = false;
        let mut quality_changed_by_arrow = false;

        ui.ctx().input(|i| {
            if i.key_pressed(egui::Key::ArrowRight) || i.key_pressed(egui::Key::ArrowDown) {
                self.chord_quality = self.chord_quality.next();
                quality_changed_by_arrow = true;
            }
            if i.key_pressed(egui::Key::ArrowLeft) || i.key_pressed(egui::Key::ArrowUp) {
                self.chord_quality = self.chord_quality.prev();
                quality_changed_by_arrow = true;
            }

            for (key, midi, _, _) in &chromatic_keys {
                if i.key_down(*key) {
                    self.chord_root = *midi;
                    any_kb_held = true;
                }
            }
        });

        let mut mouse_piano_held = false;

        ui.scope_builder(egui::UiBuilder::new().max_rect(rect.shrink(12.0)), |ui| {
            let total_h = ui.available_height();
            let top_deck_h = (total_h * 0.36).clamp(105.0, 165.0);

            ui.horizontal(|ui| {
                let full_w = ui.available_width();
                let encoders_total_w = (full_w * 0.44).clamp(280.0, 440.0);
                let oled_w = (full_w - encoders_total_w - 10.0).max(200.0);

                let (mon_rect, mon_resp) =
                    ui.allocate_exact_size(Vec2::new(oled_w, top_deck_h), Sense::click_and_drag());

                let view_samples = (self.telemetry.view_seconds * self.sample_rate).max(1.0);
                let wave_x0 = mon_rect.left() + 12.0;
                let wave_w = (mon_rect.width() - 24.0).max(1.0);

                if mon_resp.clicked() || mon_resp.dragged() {
                    if let Some(pos) = mon_resp.interact_pointer_pos() {
                        let norm_x = ((pos.x - wave_x0) / wave_w).clamp(0.0, 1.0);
                        let target_sample = (norm_x * view_samples) as usize;
                        let _ = self.cmd_tx.push(TransportCmd::Seek(target_sample));
                    }
                }

                let mp = ui.painter_at(mon_rect);
                mp.rect_filled(mon_rect, 8.0, TE_OLED_BG);
                mp.rect_stroke(
                    mon_rect,
                    8.0,
                    Stroke::new(
                        2.0,
                        if self.telemetry.is_recording {
                            TE_ORANGE
                        } else if self.telemetry.count_in_beat > 0 {
                            TE_AMBER
                        } else {
                            TE_PANEL_DARK
                        },
                    ),
                    egui::StrokeKind::Inside,
                );

                let target_t = self.telemetry.armed_track.unwrap_or(self.telemetry.active_track);
                let t_col = TRACK_COLORS[target_t % TRACK_COLORS.len()];

                let status_txt = if self.telemetry.count_in_beat > 0 {
                    format!("COUNT IN: {} // T{:02}", self.telemetry.count_in_beat, target_t + 1)
                } else if self.telemetry.is_recording {
                    format!("● REC // T{:02}", target_t + 1)
                } else {
                    format!("OP-SYNTH // T{:02}", target_t + 1)
                };
                mp.text(
                    Pos2::new(mon_rect.left() + 12.0, mon_rect.top() + 14.0),
                    egui::Align2::LEFT_CENTER,
                    status_txt,
                    egui::FontId::monospace(10.0),
                    if self.telemetry.count_in_beat > 0 {
                        TE_AMBER
                    } else if self.telemetry.is_recording {
                        TE_ORANGE
                    } else {
                        t_col
                    },
                );

                let chord_display = format!(
                    "{}{}",
                    Self::note_name(self.chord_root),
                    self.chord_quality.label()
                );
                mp.text(
                    Pos2::new(mon_rect.center().x + 16.0, mon_rect.top() + 14.0),
                    egui::Align2::CENTER_CENTER,
                    chord_display,
                    egui::FontId::monospace(13.0),
                    TE_AMBER,
                );

                let secs = self.telemetry.playhead as f32 / self.sample_rate;
                let mins = (secs / 60.0).floor() as u32;
                let rem_secs = secs % 60.0;
                mp.text(
                    Pos2::new(mon_rect.right() - 12.0, mon_rect.top() + 14.0),
                    egui::Align2::RIGHT_CENTER,
                    format!("{:02}:{:05.2}", mins, rem_secs),
                    egui::FontId::monospace(10.0),
                    Color32::WHITE,
                );

                let wave_top = mon_rect.top() + 26.0;
                let wave_bot = mon_rect.bottom() - 8.0;
                let wave_mid_y = (wave_top + wave_bot) * 0.5;
                let wave_half_h = (wave_bot - wave_top) * 0.45;
                mp.line_segment(
                    [Pos2::new(wave_x0, wave_mid_y), Pos2::new(wave_x0 + wave_w, wave_mid_y)],
                    Stroke::new(1.0, Color32::from_gray(35)),
                );

                // Dibujar ÚNICAMENTE los clips activos de esta pista (nunca residuos borrados)
                let visible_buckets =
                    ((self.telemetry.view_seconds * self.sample_rate) as usize / PEAK_BUCKET_SIZE).max(1);
                for clip in &self.telemetry.audio_clips {
                    if clip.track == target_t && clip.source_len > 0 {
                        let cx0 = wave_x0 + (clip.timeline_start as f32 / view_samples).clamp(0.0, 1.0) * wave_w;
                        let cx1 = wave_x0 + (clip.timeline_end() as f32 / view_samples).clamp(0.0, 1.0) * wave_w;
                        if cx1 > cx0 + 2.0 {
                            let c_rect =
                                Rect::from_min_max(Pos2::new(cx0, wave_top + 2.0), Pos2::new(cx1, wave_bot - 2.0));
                            mp.rect_filled(
                                c_rect,
                                3.0,
                                Color32::from_rgba_unmultiplied(t_col.r(), t_col.g(), t_col.b(), 28),
                            );
                            mp.rect_stroke(
                                c_rect,
                                3.0,
                                Stroke::new(1.0, Color32::from_rgba_unmultiplied(t_col.r(), t_col.g(), t_col.b(), 140)),
                                egui::StrokeKind::Inside,
                            );

                            let clip_px_w = (cx1 - cx0).max(1.0);
                            let steps = (clip_px_w as usize).min(260);
                            for step in 0..steps {
                                let frac = step as f32 / steps as f32;
                                let sample_offset =
                                    ((frac * clip.total_len() as f32) as usize) % clip.source_len.max(1);
                                let src_sample = clip.source_start + sample_offset;
                                let bucket = (src_sample / PEAK_BUCKET_SIZE).min(TOTAL_BUCKETS - 1);
                                let bin = ((bucket * WAVEFORM_BINS) / visible_buckets).min(WAVEFORM_BINS - 1);
                                let amp = (self.telemetry.peaks[target_t][bin] * wave_half_h * 1.8).min(wave_half_h);
                                if amp > 0.5 {
                                    let x = cx0 + frac * clip_px_w;
                                    mp.line_segment(
                                        [Pos2::new(x, wave_mid_y - amp), Pos2::new(x, wave_mid_y + amp)],
                                        Stroke::new(1.3, t_col),
                                    );
                                }
                            }
                        }
                    }
                }

                // Al grabar en vivo, dibujar solo el avance actual hasta el playhead
                if self.telemetry.is_recording && self.telemetry.armed_track == Some(target_t) {
                    let head_bin = (((self.telemetry.playhead as f32 / view_samples).clamp(0.0, 1.0))
                        * WAVEFORM_BINS as f32) as usize;
                    let bin_w = wave_w / WAVEFORM_BINS as f32;
                    for b in 0..=head_bin.min(WAVEFORM_BINS - 1) {
                        let amp = (self.telemetry.peaks[target_t][b] * wave_half_h * 1.8).min(wave_half_h);
                        if amp > 0.5 {
                            let x = wave_x0 + (b as f32) * bin_w;
                            mp.line_segment(
                                [Pos2::new(x, wave_mid_y - amp), Pos2::new(x, wave_mid_y + amp)],
                                Stroke::new(1.5, TE_ORANGE),
                            );
                        }
                    }
                }

                let progress = (self.telemetry.playhead as f32 / view_samples).clamp(0.0, 1.0);
                let head_x = wave_x0 + progress * wave_w;
                mp.line_segment(
                    [Pos2::new(head_x, wave_top), Pos2::new(head_x, wave_bot)],
                    Stroke::new(1.8, TE_ORANGE),
                );

                // === 4 ENCODERS DE COLORES ESTILO OP-1 ===
                let gap = 4.0;
                let cell_w = ((encoders_total_w - gap * 3.0) / 4.0).max(56.0);
                let cell_size = Vec2::new(cell_w, top_deck_h);

                if Self::op1_color_encoder(
                    ui,
                    "VOL",
                    &mut self.synth_vol,
                    0.0,
                    1.0,
                    Color32::from_rgb(36, 52, 82),
                    cell_size,
                ) {
                    let _ = self.cmd_tx.push(TransportCmd::SetSynthVolume(self.synth_vol));
                }

                let mut decay_norm = 1.0 - ((self.synth_rel - 0.00004) / (0.0012 - 0.00004)).clamp(0.0, 1.0);
                if Self::op1_color_encoder(
                    ui,
                    "DECAY",
                    &mut decay_norm,
                    0.0,
                    1.0,
                    Color32::from_rgb(174, 134, 82),
                    cell_size,
                ) {
                    self.synth_rel = 0.00004 + (1.0 - decay_norm) * (0.0012 - 0.00004);
                    let _ = self.cmd_tx.push(TransportCmd::SetSynthRelease(self.synth_rel));
                }

                if Self::op1_color_encoder(
                    ui,
                    "COLOR",
                    &mut self.synth_color,
                    0.0,
                    1.0,
                    Color32::from_rgb(112, 116, 124),
                    cell_size,
                ) {
                    let _ = self.cmd_tx.push(TransportCmd::SetSynthColor(self.synth_color));
                }

                if Self::op1_color_encoder(
                    ui,
                    "DETUNE",
                    &mut self.synth_detune,
                    0.0,
                    1.0,
                    TE_ORANGE,
                    cell_size,
                ) {
                    let _ = self.cmd_tx.push(TransportCmd::SetSynthDetune(self.synth_detune));
                }
            });

            ui.add_space(6.0);

            ui.horizontal(|ui| {
                for q in [ChordQuality::Major, ChordQuality::Minor, ChordQuality::Seventh] {
                    let active = self.chord_quality == q;
                    if Self::te_button(ui, q.label(), active, TE_ORANGE).clicked() {
                        self.chord_quality = q;
                        quality_changed_by_arrow = true;
                    }
                }
                ui.label(
                    egui::RichText::new("[←/→] CHORD TYPE")
                        .monospace()
                        .size(9.5)
                        .color(Color32::from_rgb(65, 70, 78)),
                );
            });

            ui.add_space(6.0);

            let area = ui.available_rect_before_wrap();
            let split_gap = 12.0;
            let kb_w = area.width() * 0.62;
            let strum_w = area.width() - kb_w - split_gap;

            let kb_rect = Rect::from_min_size(area.min, Vec2::new(kb_w, area.height()));
            let strum_rect = Rect::from_min_size(
                Pos2::new(kb_rect.right() + split_gap, area.top()),
                Vec2::new(strum_w, area.height()),
            );

            p.rect_filled(kb_rect, 6.0, Color32::from_rgb(186, 190, 196));
            p.rect_stroke(kb_rect, 6.0, Stroke::new(1.2, Color32::from_gray(125)), egui::StrokeKind::Inside);

            let white_keys: Vec<_> = chromatic_keys.iter().filter(|k| !k.3).collect();
            let num_white = white_keys.len() as f32;
            let cell_gap = 3.0;
            let inner = kb_rect.shrink(5.0);
            let top_row_h = inner.height() * 0.42;
            let bot_row_h = inner.height() - top_row_h - cell_gap;
            let col_w = (inner.width() - cell_gap * (num_white - 1.0)) / num_white;

            let black_positions: [(usize, i32, &str); 7] = [
                (0, 61, "W"),
                (1, 63, "E"),
                (3, 66, "T"),
                (4, 68, "Y"),
                (5, 70, "U"),
                (7, 73, "O"),
                (8, 75, "P"),
            ];

            for (white_idx, midi, hint) in black_positions {
                let x_center = inner.left() + (white_idx as f32 + 1.0) * (col_w + cell_gap) - cell_gap * 0.5;
                let cell_w = col_w * 0.94;
                let cell_rect = Rect::from_min_size(
                    Pos2::new(x_center - cell_w * 0.5, inner.top()),
                    Vec2::new(cell_w, top_row_h),
                );

                let resp = ui.interact(
                    cell_rect,
                    ui.scope_id().with(("op1_b_key", midi)),
                    Sense::click_and_drag(),
                );
                if resp.is_pointer_button_down_on() {
                    self.chord_root = midi;
                    mouse_piano_held = true;
                }

                let is_selected = self.chord_root == midi;

                p.rect_filled(cell_rect, 4.0, Color32::from_rgb(220, 222, 226));
                p.rect_stroke(
                    cell_rect,
                    4.0,
                    Stroke::new(1.0, Color32::from_rgb(160, 164, 172)),
                    egui::StrokeKind::Inside,
                );

                let btn_r = (cell_w.min(top_row_h) * 0.36).clamp(11.0, 24.0);
                let btn_center = cell_rect.center();

                p.circle_filled(
                    Pos2::new(btn_center.x + 1.0, btn_center.y + 1.5),
                    btn_r,
                    Color32::from_rgba_unmultiplied(0, 0, 0, 65),
                );
                p.circle_filled(
                    btn_center,
                    btn_r,
                    if is_selected {
                        TE_ORANGE
                    } else {
                        Color32::from_rgb(24, 25, 29)
                    },
                );
                p.circle_stroke(
                    btn_center,
                    btn_r,
                    Stroke::new(
                        1.2,
                        if is_selected { Color32::WHITE } else { Color32::from_gray(75) },
                    ),
                );

                p.text(
                    btn_center,
                    egui::Align2::CENTER_CENTER,
                    hint,
                    egui::FontId::monospace(8.5),
                    Color32::WHITE,
                );
            }

            let bot_y = inner.top() + top_row_h + cell_gap;
            for (idx, (_, midi, hint, _)) in white_keys.iter().enumerate() {
                let cell_x = inner.left() + idx as f32 * (col_w + cell_gap);
                let cell_rect = Rect::from_min_size(Pos2::new(cell_x, bot_y), Vec2::new(col_w, bot_row_h));

                let resp = ui.interact(
                    cell_rect,
                    ui.scope_id().with(("op1_w_key", *midi)),
                    Sense::click_and_drag(),
                );
                if resp.is_pointer_button_down_on() {
                    self.chord_root = *midi;
                    mouse_piano_held = true;
                }

                let is_selected = self.chord_root == *midi;

                p.rect_filled(
                    cell_rect,
                    4.0,
                    if is_selected {
                        Color32::from_rgb(255, 210, 190)
                    } else {
                        Color32::from_rgb(218, 220, 225)
                    },
                );
                p.rect_stroke(
                    cell_rect,
                    4.0,
                    Stroke::new(1.0, Color32::from_rgb(156, 160, 168)),
                    egui::StrokeKind::Inside,
                );

                let pill_rect = cell_rect.shrink2(Vec2::new(4.5, 6.0));
                let pill_radius = (pill_rect.width() * 0.48).min(18.0);

                p.rect_filled(
                    pill_rect.translate(Vec2::new(0.8, 1.5)),
                    pill_radius,
                    Color32::from_rgba_unmultiplied(0, 0, 0, 35),
                );
                p.rect_filled(
                    pill_rect,
                    pill_radius,
                    if is_selected {
                        TE_ORANGE
                    } else {
                        Color32::from_rgb(245, 246, 248)
                    },
                );
                p.rect_stroke(
                    pill_rect,
                    pill_radius,
                    Stroke::new(
                        1.0,
                        if is_selected {
                            Color32::WHITE
                        } else {
                            Color32::from_rgb(185, 188, 195)
                        },
                    ),
                    egui::StrokeKind::Inside,
                );

                p.text(
                    Pos2::new(pill_rect.center().x, pill_rect.center().y - 7.0),
                    egui::Align2::CENTER_CENTER,
                    Self::note_name(*midi),
                    egui::FontId::monospace(9.5),
                    if is_selected { Color32::WHITE } else { Color32::from_rgb(40, 42, 48) },
                );
                p.text(
                    Pos2::new(pill_rect.center().x, pill_rect.center().y + 8.0),
                    egui::Align2::CENTER_CENTER,
                    *hint,
                    egui::FontId::monospace(8.0),
                    if is_selected { Color32::WHITE } else { Color32::from_gray(125) },
                );
            }

            p.rect_filled(strum_rect, 8.0, TE_OLED_BG);
            p.rect_stroke(strum_rect, 8.0, Stroke::new(1.5, TE_CYAN), egui::StrokeKind::Inside);

            p.text(
                Pos2::new(strum_rect.center().x, strum_rect.top() + 11.0),
                egui::Align2::CENTER_CENTER,
                "STRUMPLATE",
                egui::FontId::monospace(9.0),
                TE_CYAN,
            );

            let plate_inner = Rect::from_min_max(
                Pos2::new(strum_rect.left() + 8.0, strum_rect.top() + 22.0),
                Pos2::new(strum_rect.right() - 8.0, strum_rect.bottom() - 6.0),
            );
            let band_h = plate_inner.height() / STRUM_STRINGS as f32;
            let intervals = self.chord_quality.intervals();

            let pointer_pos = ui.ctx().input(|i| i.pointer.hover_pos());
            let mut hovered_band: Option<usize> = None;

            if let Some(pos) = pointer_pos {
                if plate_inner.contains(pos) {
                    let rel_y = (pos.y - plate_inner.top()).max(0.0);
                    let idx_from_top = (rel_y / band_h).floor() as usize;
                    if idx_from_top < STRUM_STRINGS {
                        hovered_band = Some(STRUM_STRINGS - 1 - idx_from_top);
                    }
                }
            }

            if hovered_band != self.last_strummed_string {
                if let Some(s) = hovered_band {
                    let _ = self.cmd_tx.push(TransportCmd::StrumString(s));
                    self.string_flash[s] = 1.0;
                }
                self.last_strummed_string = hovered_band;
            }

            for s in 0..STRUM_STRINGS {
                let row = STRUM_STRINGS - 1 - s;
                let y0 = plate_inner.top() + row as f32 * band_h;
                let band_rect = Rect::from_min_size(
                    Pos2::new(plate_inner.left(), y0 + 0.8),
                    Vec2::new(plate_inner.width(), (band_h - 1.6).max(1.5)),
                );

                self.string_flash[s] = (self.string_flash[s] - 0.05).max(0.0);
                let flash = self.string_flash[s];

                let bg = if flash > 0.05 {
                    Color32::from_rgba_unmultiplied(76, 224, 255, (flash * 200.0) as u8)
                } else {
                    Color32::from_rgb(20, 22, 28)
                };
                p.rect_filled(band_rect, 2.0, bg);

                let octave = (s / intervals.len()) as i32;
                let deg = intervals[s % intervals.len()];
                let note_midi = self.chord_root + octave * 12 + deg;
                p.text(
                    Pos2::new(band_rect.left() + 8.0, band_rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    Self::note_name(note_midi),
                    egui::FontId::monospace(8.0),
                    if flash > 0.3 { Color32::BLACK } else { Color32::from_gray(130) },
                );
            }
        });

        let held_now = any_kb_held || mouse_piano_held;
        if held_now != self.chord_held_ui || held_now || quality_changed_by_arrow {
            self.chord_held_ui = held_now;
            let _ = self.cmd_tx.push(TransportCmd::SetChord {
                root_midi: self.chord_root,
                quality: self.chord_quality,
                held: held_now,
            });
        }
    }
}