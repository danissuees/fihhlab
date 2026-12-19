use crate::types::{
    ChordQuality, LfoTarget, SynthCategory, SynthEngine, SynthParams, SynthPreviewStyle,
    SynthUiLayout, SynthWave, TransportCmd, PEAK_BUCKET_SIZE, PIANO_KEYS_COUNT, STRUM_STRINGS,
    TOTAL_BUCKETS, WAVEFORM_BINS,
};
use crate::ui::orchid::{OrchidBase, OrchidMode};
use crate::ui::{FihhlabApp, UiTheme, TE_AMBER, TE_CYAN, TE_MINT, TE_ORANGE, TE_VIOLET, TRACK_COLORS};
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke, Vec2};
use std::f32::consts::PI;

impl FihhlabApp {
    /// Encoder rotatorio estilo OP-1 adaptado a tema oscuro/claro
    fn op1_color_encoder(
        ui: &mut egui::Ui,
        th: &UiTheme,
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
        p.rect_filled(rect, 4.0, th.surface_alt);
        p.rect_stroke(
            rect,
            4.0,
            Stroke::new(1.0, th.panel_border),
            egui::StrokeKind::Inside,
        );

        let center = Pos2::new(rect.center().x, rect.center().y - 6.0);
        let outer_r = (cell_size.x.min(cell_size.y) * 0.34).clamp(18.0, 34.0);
        let cap_r = outer_r * 0.52;
        let norm = ((*value - min) / (max - min)).clamp(0.0, 1.0);

        p.circle_filled(center, outer_r, th.panel);
        p.circle_stroke(center, outer_r, Stroke::new(1.2, th.panel_border));

        let start_a = PI * 0.75;
        let sweep = PI * 1.5;
        let segs = 24;
        for s in 0..segs {
            let t0 = s as f32 / segs as f32;
            let t1 = (s + 1) as f32 / segs as f32;
            let a0 = start_a + t0 * sweep;
            let a1 = start_a + t1 * sweep;
            let p0 = Pos2::new(
                center.x + a0.cos() * (outer_r - 2.5),
                center.y + a0.sin() * (outer_r - 2.5),
            );
            let p1 = Pos2::new(
                center.x + a1.cos() * (outer_r - 2.5),
                center.y + a1.sin() * (outer_r - 2.5),
            );
            let col = if t1 <= norm { cap_color } else { th.grid_line };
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
            th.text_primary,
        );

        changed
    }

    fn modular_knob(
        ui: &mut egui::Ui,
        label: &str,
        value: &mut f32,
        default_val: f32,
        accent: Color32,
        knob_sz: f32,
    ) -> bool {
        let mut changed = false;
        ui.vertical(|ui| {
            ui.set_width((knob_sz + 14.0).max(40.0));
            let (rect, resp) = ui.allocate_exact_size(Vec2::splat(knob_sz), Sense::drag());
            if resp.dragged() {
                let delta = -resp.drag_delta().y / 110.0;
                *value = (*value + delta).clamp(0.0, 1.0);
                changed = true;
            }
            if resp.double_clicked() {
                *value = default_val;
                changed = true;
            }
            if resp.hovered() || resp.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
            }

            let p = ui.painter_at(rect);
            let c = rect.center();
            let r = knob_sz * 0.42;
            let norm = value.clamp(0.0, 1.0);
            let start_a = PI * 0.75;
            let sweep = PI * 1.5;

            for s in 0..18 {
                let t0 = s as f32 / 18.0;
                let t1 = (s + 1) as f32 / 18.0;
                let a0 = start_a + t0 * sweep;
                let a1 = start_a + t1 * sweep;
                let p0 = Pos2::new(c.x + a0.cos() * (r + 3.0), c.y + a0.sin() * (r + 3.0));
                let p1 = Pos2::new(c.x + a1.cos() * (r + 3.0), c.y + a1.sin() * (r + 3.0));
                p.line_segment(
                    [p0, p1],
                    Stroke::new(2.0, if t1 <= norm { accent } else { Color32::from_gray(52) }),
                );
            }

            p.circle_filled(c, r, Color32::from_rgb(20, 22, 28));
            p.circle_stroke(c, r, Stroke::new(1.1, Color32::from_gray(85)));
            let cur_a = start_a + norm * sweep;
            p.line_segment(
                [
                    Pos2::new(c.x + cur_a.cos() * (r * 0.2), c.y + cur_a.sin() * (r * 0.2)),
                    Pos2::new(c.x + cur_a.cos() * (r * 0.85), c.y + cur_a.sin() * (r * 0.85)),
                ],
                Stroke::new(2.0, Color32::WHITE),
            );

            ui.label(
                egui::RichText::new(label)
                    .monospace()
                    .size(9.0)
                    .color(Color32::from_gray(200)),
            );
        });
        changed
    }

    fn draw_synth_preview_icon(
        p: &egui::Painter,
        rect: Rect,
        style: SynthPreviewStyle,
        accent: Color32,
    ) {
        match style {
            SynthPreviewStyle::Omnichord => {
                p.rect_filled(rect, 4.0, Color32::from_rgb(226, 218, 198));
                p.rect_stroke(
                    rect,
                    4.0,
                    Stroke::new(1.0, Color32::from_rgb(138, 128, 108)),
                    egui::StrokeKind::Inside,
                );
                // 3 rows of chord buttons on left
                for r in 0..3 {
                    for c in 0..6 {
                        let cx = rect.left() + 5.0 + c as f32 * 4.2;
                        let cy = rect.top() + 7.0 + r as f32 * 6.5;
                        p.circle_filled(
                            Pos2::new(cx, cy),
                            1.5,
                            if r == 0 && c == 0 { TE_ORANGE } else { Color32::from_rgb(64, 62, 58) },
                        );
                    }
                }
                // Metallic SonicStrings plate on right
                let plate = Rect::from_min_size(
                    Pos2::new(rect.right() - 14.0, rect.top() + 4.0),
                    Vec2::new(10.0, rect.height() - 8.0),
                );
                p.rect_filled(plate, 2.0, Color32::from_rgb(176, 182, 190));
                for s in 0..4 {
                    let sy = plate.top() + 3.0 + s as f32 * 4.2;
                    p.line_segment(
                        [Pos2::new(plate.left() + 1.5, sy), Pos2::new(plate.right() - 1.5, sy)],
                        Stroke::new(1.0, Color32::from_rgb(90, 96, 106)),
                    );
                }
            }
            SynthPreviewStyle::Op1 => {
                p.rect_filled(rect, 3.0, Color32::from_rgb(225, 228, 234));
                p.rect_stroke(
                    rect,
                    3.0,
                    Stroke::new(1.0, Color32::from_rgb(130, 136, 148)),
                    egui::StrokeKind::Inside,
                );
                let oled = Rect::from_min_size(
                    Pos2::new(rect.left() + 4.0, rect.top() + 3.5),
                    Vec2::new(rect.width() * 0.40, rect.height() * 0.34),
                );
                p.rect_filled(oled, 1.5, Color32::from_rgb(12, 14, 18));
                let knob_cols = [TE_CYAN, TE_AMBER, Color32::from_gray(140), TE_ORANGE];
                let kx0 = oled.right() + 3.0;
                let kw = ((rect.right() - 4.0 - kx0) / 4.0).max(3.0);
                for (i, &kc) in knob_cols.iter().enumerate() {
                    let c = Pos2::new(kx0 + (i as f32 + 0.5) * kw, oled.center().y);
                    p.circle_filled(c, (kw * 0.36).clamp(1.8, 3.2), kc);
                }
                let kb_y = oled.bottom() + 3.0;
                let kb_h = (rect.bottom() - 3.5 - kb_y).max(4.0);
                let kw_btn = ((rect.width() - 8.0) / 7.0).max(3.0);
                for i in 0..7 {
                    let bx = rect.left() + 4.0 + i as f32 * kw_btn;
                    p.rect_filled(
                        Rect::from_min_size(Pos2::new(bx, kb_y), Vec2::new((kw_btn - 1.0).max(2.0), kb_h)),
                        1.0,
                        Color32::from_rgb(245, 246, 249),
                    );
                }
            }
            SynthPreviewStyle::Piano => {
                p.rect_filled(rect, 3.0, Color32::from_rgb(22, 24, 30));
                p.rect_stroke(rect, 3.0, Stroke::new(1.0, accent), egui::StrokeKind::Inside);
                let inner = rect.shrink(3.0);
                let w_n = 7;
                let ww = inner.width() / w_n as f32;
                for i in 0..w_n {
                    let kr = Rect::from_min_size(
                        Pos2::new(inner.left() + i as f32 * ww, inner.top()),
                        Vec2::new((ww - 0.8).max(2.0), inner.height()),
                    );
                    p.rect_filled(kr, 1.0, Color32::from_rgb(242, 243, 246));
                }
                let bw = ww * 0.62;
                let bh = inner.height() * 0.58;
                for b_idx in [0, 1, 3, 4, 5] {
                    let cx = inner.left() + (b_idx as f32 + 1.0) * ww;
                    p.rect_filled(
                        Rect::from_min_size(Pos2::new(cx - bw * 0.5, inner.top()), Vec2::new(bw, bh)),
                        1.0,
                        Color32::from_rgb(20, 22, 26),
                    );
                }
            }
            SynthPreviewStyle::ModSynth => {
                p.rect_filled(rect, 3.0, Color32::from_rgb(26, 28, 36));
                p.rect_stroke(rect, 3.0, Stroke::new(1.0, accent), egui::StrokeKind::Inside);
                let inner = rect.shrink(3.0);
                let panel_h = inner.height() * 0.44;
                for i in 0..4 {
                    let cx = inner.left() + (i as f32 + 0.5) * (inner.width() / 4.0);
                    let cy = inner.top() + panel_h * 0.5;
                    p.circle_filled(Pos2::new(cx, cy), 2.3, if i == 0 { accent } else { Color32::from_gray(180) });
                }
                let ky = inner.top() + panel_h + 1.5;
                let kh = (inner.bottom() - ky).max(3.0);
                let ww = inner.width() / 6.0;
                for i in 0..6 {
                    p.rect_filled(
                        Rect::from_min_size(Pos2::new(inner.left() + i as f32 * ww, ky), Vec2::new((ww - 0.8).max(2.0), kh)),
                        1.0,
                        Color32::from_rgb(236, 238, 242),
                    );
                }
                for b_idx in [0, 1, 3, 4] {
                    let cx = inner.left() + (b_idx as f32 + 1.0) * ww;
                    p.rect_filled(
                        Rect::from_min_size(Pos2::new(cx - ww * 0.3, ky), Vec2::new(ww * 0.6, kh * 0.58)),
                        0.8,
                        Color32::from_rgb(18, 20, 24),
                    );
                }
            }
        }
    }

    pub fn current_ui_synth_params(&self) -> SynthParams {
        SynthParams {
            sound: self.synth_params_bank[self.synth_engine as usize].sound,
            volume: self.synth_vol,
            release_speed: self.synth_rel,
            color: self.synth_color,
            detune: self.synth_detune,
            resonance: self.synth_reso,
            mod_rate: self.synth_mod_rate,
            mod_depth: self.synth_mod_depth,
            attack: self.synth_attack,
            osc_wave: self.synth_wave,
            sub_level: self.synth_sub,
            filter_env_amt: self.synth_filter_env,
            drive: self.synth_drive,
            lfo_target: self.synth_lfo_target,
            glide: self.synth_glide,
            mono_mode: self.synth_mono,
            osc2_interval: self.synth_osc2_interval,
            filter_24db: self.synth_filter_24db,
            noise_level: self.synth_noise,
        }
    }

    pub fn save_synth_ui_to_bank(&mut self) {
        let p = self.current_ui_synth_params();
        self.synth_params_bank[self.synth_engine as usize] = p;
    }

    pub fn load_synth_ui_from_bank(&mut self, eng: SynthEngine) {
        let p = self.synth_params_bank[eng as usize];
        self.synth_vol = p.volume;
        self.synth_rel = p.release_speed;
        self.synth_color = p.color;
        self.synth_detune = p.detune;
        self.synth_reso = p.resonance;
        self.synth_mod_rate = p.mod_rate;
        self.synth_mod_depth = p.mod_depth;
        self.synth_attack = p.attack;
        self.synth_wave = p.osc_wave;
        self.synth_sub = p.sub_level;
        self.synth_filter_env = p.filter_env_amt;
        self.synth_drive = p.drive;
        self.synth_lfo_target = p.lfo_target;
        self.synth_glide = p.glide;
        self.synth_mono = p.mono_mode;
        self.synth_osc2_interval = p.osc2_interval;
        self.synth_filter_24db = p.filter_24db;
        self.synth_noise = p.noise_level;
    }

    fn is_current_synth_dirty(&self) -> bool {
        !self
            .current_ui_synth_params()
            .approx_eq(&self.synth_baseline_bank[self.synth_engine as usize])
    }

    fn switch_synth_engine_now(&mut self, new_eng: SynthEngine) {
        self.release_all_synth_inputs();
        self.save_synth_ui_to_bank();
        self.synth_engine = new_eng;
        self.load_synth_ui_from_bank(new_eng);
        let t = self.synth_ui_track.min(crate::types::MAX_TRACKS - 1);
        let pre = self.synth_preset_bank[new_eng as usize];
        let par = self.synth_params_bank[new_eng as usize];
        self.track_synth_engine[t] = new_eng;
        self.track_synth_preset[t] = pre;
        self.track_synth_params[t] = par;
        let _ = self.cmd_tx.push(TransportCmd::SetTrackSynth {
            track: t,
            engine: new_eng,
            preset_idx: pre,
            params: par,
        });
    }

    fn release_all_synth_inputs(&mut self) {
        if self.chord_held_ui {
            self.chord_held_ui = false;
            let _ = self.cmd_tx.push(TransportCmd::SetChord {
                root_midi: self.chord_root,
                quality: self.chord_quality,
                held: false,
            });
        }
        for m in 0..128usize {
            if self.poly_notes_down[m] {
                self.poly_notes_down[m] = false;
                let _ = self.cmd_tx.push(TransportCmd::SynthNoteOff(m as i32));
            }
        }
        let mut orchid_offs = Vec::new();
        self.orchid.release_all(&mut orchid_offs);
        for m in orchid_offs {
            let _ = self.cmd_tx.push(TransportCmd::SynthNoteOff(m));
        }
    }

    /// Authentic Telepathic Instruments ORC-1 Orchid hardware deck:
    /// Champagne-gold chassis + matte-black faceplate + yellow/red caps + OLED chord display +
    /// 2x4 sculpted chord matrix + big Voicing wheel + 13-key all-matte-black keyboard + REC button.
    fn draw_orchid_hardware_deck(&mut self, ui: &mut egui::Ui, p: &egui::Painter, rect: Rect) -> Option<i32> {
        // 1. Outer champagne-gold hardware body
        let gold_main = Color32::from_rgb(200, 172, 122);
        let gold_edge = Color32::from_rgb(156, 128, 84);
        let gold_slot = Color32::from_rgb(138, 112, 72);
        let matte_black = Color32::from_rgb(16, 18, 22);
        let matte_panel = Color32::from_rgb(23, 25, 30);
        let yellow_cap = Color32::from_rgb(245, 184, 46);
        let red_cap = Color32::from_rgb(234, 66, 52);

        p.rect_filled(rect, 14.0, gold_main);
        p.rect_stroke(rect, 14.0, Stroke::new(1.5, gold_edge), egui::StrokeKind::Inside);

        // Top subtle grille vents on the champagne bezel (left & right, just like ORC-1)
        let bezel_top = 12.0;
        for side in 0..2 {
            let start_x = if side == 0 { rect.left() + 26.0 } else { rect.right() - 122.0 };
            for g in 0..10 {
                let gx = start_x + g as f32 * 9.0;
                p.line_segment(
                    [Pos2::new(gx, rect.top() + 3.5), Pos2::new(gx + 3.0, rect.top() + bezel_top - 2.5)],
                    Stroke::new(1.5, gold_slot),
                );
            }
        }

        // 2. Inner matte-black faceplate
        let face = Rect::from_min_max(
            Pos2::new(rect.left() + 8.0, rect.top() + bezel_top),
            Pos2::new(rect.right() - 8.0, rect.bottom() - 8.0),
        );
        p.rect_filled(face, 10.0, matte_black);
        p.rect_stroke(face, 10.0, Stroke::new(1.2, Color32::from_rgb(42, 45, 52)), egui::StrokeKind::Inside);

        let top_h = (face.height() * 0.34).clamp(50.0, 74.0);
        let top_bar = Rect::from_min_size(face.min, Vec2::new(face.width(), top_h));
        let bot_deck = Rect::from_min_max(
            Pos2::new(face.left() + 10.0, top_bar.bottom() + 4.0),
            Pos2::new(face.right() - 10.0, face.bottom() - 8.0),
        );

        // Subtle slope divider line between top control bar and lower deck
        p.line_segment(
            [Pos2::new(face.left() + 12.0, top_bar.bottom()), Pos2::new(face.right() - 12.0, top_bar.bottom())],
            Stroke::new(1.0, Color32::from_rgb(34, 37, 44)),
        );

        // Helper for Orchid hardware round cap buttons/encoders
        let draw_cap = |ui: &mut egui::Ui, center: Pos2, radius: f32, cap_col: Color32, ring_col: Color32, title: &str, sub: &str, id_salt: &str| -> egui::Response {
            let hit = Rect::from_center_size(center, Vec2::new(radius * 2.4, radius * 2.5 + 18.0));
            let resp = ui.interact(hit, ui.scope_id().with(id_salt), Sense::click_and_drag());
            let hp = ui.painter_at(hit.expand(8.0));
            // Drop shadow
            hp.circle_filled(Pos2::new(center.x + 1.5, center.y + 2.2), radius, Color32::from_rgba_unmultiplied(0, 0, 0, 140));
            // Outer dark knob barrel
            hp.circle_filled(center, radius, Color32::from_rgb(30, 33, 40));
            hp.circle_stroke(center, radius, Stroke::new(1.2, ring_col), );
            // Top colored cap
            hp.circle_filled(center, radius * 0.72, cap_col);
            hp.text(
                Pos2::new(center.x, center.y + radius + 8.0),
                egui::Align2::CENTER_CENTER,
                title,
                egui::FontId::monospace(8.0),
                Color32::from_rgb(176, 180, 190),
            );
            if !sub.is_empty() {
                hp.text(
                    Pos2::new(center.x, center.y + radius + 17.0),
                    egui::Align2::CENTER_CENTER,
                    sub,
                    egui::FontId::monospace(7.5),
                    cap_col,
                );
            }
            resp
        };

        // === TOP CONTROL BAR ===
        let cy = top_bar.top() + top_bar.height() * 0.40;
        let cap_r = (top_bar.height() * 0.22).clamp(10.0, 14.0);
        let left_x0 = top_bar.left() + 34.0;
        let spacing = ((top_bar.width() * 0.34) / 4.0).clamp(42.0, 68.0);

        // Yellow cap 1: PERFORM (cycles CHORD/STRUM/SLOP/ARP/HARP/PAT)
        let r_perf = draw_cap(
            ui,
            Pos2::new(left_x0, cy),
            cap_r,
            yellow_cap,
            Color32::from_rgb(90, 74, 34),
            "Perform",
            self.orchid.mode.label(),
            "orc_cap_perf",
        );
        if r_perf.clicked() {
            self.orchid.mode = self.orchid.mode.next();
            self.orchid.last_chord_sig = (-1, 0, 0, 0, false);
        }

        // Yellow cap 2: RATE / AMT (drag vertically for strum/slop/harp/gate, click for arp div)
        let amt_sub = match self.orchid.mode {
            OrchidMode::Arp => self.orchid.div.label().to_string(),
            _ => format!("{}%", (self.orchid.amount * 100.0).round() as i32),
        };
        let r_amt = draw_cap(
            ui,
            Pos2::new(left_x0 + spacing, cy),
            cap_r,
            yellow_cap,
            Color32::from_rgb(90, 74, 34),
            if self.orchid.mode == OrchidMode::Arp { "Div" } else { "Amount" },
            &amt_sub,
            "orc_cap_amt",
        );
        if r_amt.dragged() {
            let d = -r_amt.drag_delta().y / 90.0;
            self.orchid.amount = (self.orchid.amount + d).clamp(0.0, 1.0);
        } else if r_amt.clicked() && self.orchid.mode == OrchidMode::Arp {
            self.orchid.div = self.orchid.div.next();
        }

        // Yellow cap 3: DIR / PAT / CLR
        let (dir_title, dir_sub) = match self.orchid.mode {
            OrchidMode::Arp => ("Dir", self.orchid.arp_dir.label()),
            OrchidMode::Pattern => ("Pattern", self.orchid.pattern.label()),
            _ => ("Ext", "CLR"),
        };
        let r_dir = draw_cap(
            ui,
            Pos2::new(left_x0 + spacing * 2.0, cy),
            cap_r,
            yellow_cap,
            Color32::from_rgb(90, 74, 34),
            dir_title,
            dir_sub,
            "orc_cap_dir",
        );
        if r_dir.clicked() {
            match self.orchid.mode {
                OrchidMode::Arp => self.orchid.arp_dir = self.orchid.arp_dir.next(),
                OrchidMode::Pattern => self.orchid.pattern = self.orchid.pattern.next(),
                _ => {
                    self.orchid.base_locked = None;
                    self.orchid.ext_6_locked = false;
                    self.orchid.ext_m7_locked = false;
                    self.orchid.ext_maj7_locked = false;
                    self.orchid.ext_9_locked = false;
                }
            }
        }

        // Dark cap 4: OCTAVE (click cycles / drag up-down)
        let oct_sub = format!("O{}", self.synth_octave);
        let r_oct = draw_cap(
            ui,
            Pos2::new(left_x0 + spacing * 3.0, cy),
            cap_r,
            Color32::from_rgb(48, 52, 60),
            Color32::from_rgb(80, 84, 96),
            "Key",
            &oct_sub,
            "orc_cap_oct",
        );
        if r_oct.clicked() {
            self.synth_octave = if self.synth_octave >= 6 { 2 } else { self.synth_octave + 1 };
        }

        // === CENTER OLED CHORD DISPLAY (Bold Crisp White like ORC-1) ===
        let oled_w = (top_bar.width() * 0.22).clamp(115.0, 195.0);
        let oled_r = Rect::from_center_size(
            Pos2::new(top_bar.center().x - 8.0, top_bar.center().y),
            Vec2::new(oled_w, top_bar.height() - 10.0),
        );
        p.rect_filled(oled_r, 6.0, Color32::from_rgb(7, 8, 10));
        p.rect_stroke(oled_r, 6.0, Stroke::new(1.0, Color32::from_rgb(38, 42, 50)), egui::StrokeKind::Inside);

        let chord_txt = if self.orchid.has_chord_active() {
            let root_for_lbl = self.orchid.active_root.unwrap_or((self.synth_octave + 1) * 12);
            self.orchid.chord_name(root_for_lbl).to_uppercase()
        } else {
            let held: Vec<String> = self
                .poly_notes_down
                .iter()
                .enumerate()
                .filter(|(_, d)| **d)
                .take(4)
                .map(|(m, _)| Self::note_with_octave(m as i32))
                .collect();
            if held.is_empty() {
                "FREE".to_string()
            } else {
                held.join(" ")
            }
        };
        p.text(
            Pos2::new(oled_r.center().x, oled_r.center().y - 6.0),
            egui::Align2::CENTER_CENTER,
            chord_txt,
            egui::FontId::monospace(if self.orchid.has_chord_active() { 21.0 } else { 15.0 }),
            Color32::WHITE,
        );
        p.text(
            Pos2::new(oled_r.center().x, oled_r.bottom() - 9.0),
            egui::Align2::CENTER_CENTER,
            if self.orchid.has_chord_active() {
                format!("{} · {}", self.orchid.voicing_label(), self.orchid.mode.label())
            } else {
                format!("FREE PLAY · OCT {}", self.synth_octave)
            },
            egui::FontId::monospace(8.5),
            Color32::from_rgb(200, 172, 122),
        );

        // === RIGHT CONTROL CAPS (RED BASS + REC + HOLD + BPM + Orchid wordmark) ===
        let right_x0 = oled_r.right() + 34.0;
        let r_spacing = ((top_bar.right() - right_x0 - 52.0) / 3.0).clamp(44.0, 70.0);

        // Iconic Red-capped BASS toggle
        let r_bass = draw_cap(
            ui,
            Pos2::new(right_x0, cy),
            cap_r,
            if self.orchid.bass_on { red_cap } else { Color32::from_rgb(76, 36, 36) },
            if self.orchid.bass_on { Color32::from_rgb(255, 130, 120) } else { Color32::from_rgb(65, 42, 42) },
            "Bass",
            if self.orchid.bass_on { "ON" } else { "OFF" },
            "orc_cap_bass",
        );
        if r_bass.clicked() {
            self.orchid.bass_on = !self.orchid.bass_on;
        }

        // Dedicated REC button right on the Orchid hardware bar!
        let is_rec = self.telemetry.is_recording || self.telemetry.count_in_beat > 0;
        let r_rec = draw_cap(
            ui,
            Pos2::new(right_x0 + r_spacing, cy),
            cap_r,
            if is_rec { Color32::from_rgb(255, 58, 68) } else { Color32::from_rgb(44, 46, 52) },
            if is_rec { Color32::WHITE } else { Color32::from_rgb(160, 54, 58) },
            "Rec",
            if is_rec { "● REC" } else { "ARM" },
            "orc_cap_rec",
        );
        if r_rec.clicked() {
            let _ = self.cmd_tx.push(TransportCmd::RecordToggle);
        }

        // HOLD / Latch cap
        let r_hold = draw_cap(
            ui,
            Pos2::new(right_x0 + r_spacing * 2.0, cy),
            cap_r,
            if self.orchid.hold { TE_MINT } else { Color32::from_rgb(44, 48, 56) },
            if self.orchid.hold { Color32::WHITE } else { Color32::from_rgb(74, 78, 88) },
            "Hold",
            if self.orchid.hold { "LATCH" } else { "OFF" },
            "orc_cap_hold",
        );
        if r_hold.clicked() {
            self.orchid.hold = !self.orchid.hold;
        }

        // BPM readout + Orchid wordmark
        p.text(
            Pos2::new(top_bar.right() - 18.0, top_bar.top() + 17.0),
            egui::Align2::RIGHT_CENTER,
            "Orchid",
            egui::FontId::proportional(13.0),
            Color32::from_rgb(228, 224, 214),
        );
        p.text(
            Pos2::new(top_bar.right() - 18.0, top_bar.bottom() - 12.0),
            egui::Align2::RIGHT_CENTER,
            format!("{:.0} BPM", self.telemetry.bpm),
            egui::FontId::monospace(8.5),
            Color32::from_rgb(145, 150, 162),
        );

        // === BOTTOM HARDWARE DECK (SIDE-BY-SIDE: 2x4 MATRIX | VOICING WHEEL | 13-KEY MATTE-BLACK PIANO) ===
        let deck_w = bot_deck.width();
        let left_w = (deck_w * 0.35).clamp(180.0, 320.0);
        let mid_w = (deck_w * 0.14).clamp(76.0, 128.0);
        let right_w = (deck_w - left_w - mid_w - 16.0).max(200.0);

        let mat_rect = Rect::from_min_size(bot_deck.min, Vec2::new(left_w, bot_deck.height()));
        let wheel_rect = Rect::from_min_size(
            Pos2::new(mat_rect.right() + 8.0, bot_deck.top()),
            Vec2::new(mid_w, bot_deck.height()),
        );
        let kb_rect = Rect::from_min_size(
            Pos2::new(wheel_rect.right() + 8.0, bot_deck.top()),
            Vec2::new(right_w, bot_deck.height()),
        );

        // --- LEFT: 2x4 MATTE-BLACK SCULPTED CHORD MATRIX ---
        let eff_base = self.orchid.effective_base();
        let (e6, em7, emaj7, e9) = self.orchid.effective_exts();
        let pad_gap = 6.0;
        let pad_w = ((mat_rect.width() - pad_gap * 3.0) / 4.0).max(28.0);
        let pad_h = ((mat_rect.height() - 34.0 - pad_gap) * 0.5).clamp(24.0, 56.0);
        let row1_y = mat_rect.top() + 14.0;
        let row2_y = row1_y + pad_h + pad_gap;

        // Top row: Dim / Min / Maj / Sus (keys 1-4) with sculpted circular dish (click toggles lock on/off!)
        for (i, b) in OrchidBase::ALL.iter().enumerate() {
            let x = mat_rect.left() + i as f32 * (pad_w + pad_gap);
            let r = Rect::from_min_size(Pos2::new(x, row1_y), Vec2::new(pad_w, pad_h));
            let active = eff_base == Some(*b);
            let resp = ui.interact(r, ui.scope_id().with(("orc_hw_base", i)), Sense::click());
            if resp.clicked() {
                self.orchid.base_locked = if self.orchid.base_locked == Some(*b) {
                    None
                } else {
                    Some(*b)
                };
            }
            // Label above keycap (like ORC-1)
            p.text(
                Pos2::new(r.center().x, r.top() - 7.0),
                egui::Align2::CENTER_CENTER,
                b.label(),
                egui::FontId::monospace(8.5),
                if active { TE_ORANGE } else { Color32::from_rgb(165, 170, 180) },
            );
            // Sculpted matte-black keycap + recessed circular dimple
            p.rect_filled(r.translate(Vec2::new(0.0, 2.0)), 6.0, Color32::from_rgba_unmultiplied(0, 0, 0, 150));
            p.rect_filled(r, 6.0, if active { Color32::from_rgb(38, 28, 22) } else { matte_panel });
            p.rect_stroke(
                r,
                6.0,
                Stroke::new(if active { 1.8 } else { 1.0 }, if active { TE_ORANGE } else { Color32::from_rgb(50, 54, 64) }),
                egui::StrokeKind::Inside,
            );
            let dish_r = (pad_w.min(pad_h) * 0.30).clamp(6.0, 15.0);
            p.circle_filled(r.center(), dish_r, if active { TE_ORANGE } else { Color32::from_rgb(16, 18, 22) });
            p.circle_stroke(
                r.center(),
                dish_r,
                Stroke::new(1.0, if active { Color32::WHITE } else { Color32::from_rgb(44, 48, 56) }),
            );
            p.text(
                r.center(),
                egui::Align2::CENTER_CENTER,
                b.key_hint(),
                egui::FontId::monospace(8.5),
                if active { Color32::BLACK } else { Color32::from_rgb(130, 136, 148) },
            );
        }

        // Bottom row: 6 / 7 / MAJ7 / 9 (keys Q W E R) flat tactile square keycaps
        let exts: [(&str, &str, bool, usize); 4] = [
            ("6", "Q", e6, 0),
            ("7", "W", em7, 1),
            ("MAJ7", "E", emaj7, 2),
            ("9", "R", e9, 3),
        ];
        for (i, (lbl, hint, active, idx)) in exts.iter().enumerate() {
            let x = mat_rect.left() + i as f32 * (pad_w + pad_gap);
            let r = Rect::from_min_size(Pos2::new(x, row2_y), Vec2::new(pad_w, pad_h));
            let resp = ui.interact(r, ui.scope_id().with(("orc_hw_ext", *idx)), Sense::click());
            if resp.clicked() {
                match *idx {
                    0 => self.orchid.ext_6_locked = !self.orchid.ext_6_locked,
                    1 => self.orchid.ext_m7_locked = !self.orchid.ext_m7_locked,
                    2 => self.orchid.ext_maj7_locked = !self.orchid.ext_maj7_locked,
                    _ => self.orchid.ext_9_locked = !self.orchid.ext_9_locked,
                }
            }
            p.rect_filled(r.translate(Vec2::new(0.0, 2.0)), 6.0, Color32::from_rgba_unmultiplied(0, 0, 0, 150));
            p.rect_filled(r, 6.0, if *active { Color32::from_rgb(20, 36, 44) } else { matte_panel });
            p.rect_stroke(
                r,
                6.0,
                Stroke::new(if *active { 1.8 } else { 1.0 }, if *active { TE_CYAN } else { Color32::from_rgb(50, 54, 64) }),
                egui::StrokeKind::Inside,
            );
            p.text(
                r.center(),
                egui::Align2::CENTER_CENTER,
                *hint,
                egui::FontId::monospace(9.0),
                if *active { TE_CYAN } else { Color32::from_rgb(130, 136, 148) },
            );
            // Label underneath keycap (like ORC-1)
            p.text(
                Pos2::new(r.center().x, r.bottom() + 9.0),
                egui::Align2::CENTER_CENTER,
                *lbl,
                egui::FontId::monospace(8.5),
                if *active { TE_CYAN } else { Color32::from_rgb(165, 170, 180) },
            );
        }

        // --- CENTER: BIG KNURLED MATTE-BLACK VOICING DIAL ---
        let wheel_r = (wheel_rect.width().min(wheel_rect.height() * 0.54) * 0.42).clamp(18.0, 32.0);
        let wheel_c = Pos2::new(wheel_rect.center().x, wheel_rect.top() + wheel_r + 12.0);
        let wheel_hit = Rect::from_center_size(wheel_c, Vec2::splat(wheel_r * 2.2));
        let w_resp = ui.interact(wheel_hit, ui.scope_id().with("orc_hw_voicing_wheel"), Sense::click_and_drag());
        if w_resp.dragged() {
            let delta = -w_resp.drag_delta().y;
            if delta > 6.0 {
                self.orchid.voicing = (self.orchid.voicing + 1) % 9;
            } else if delta < -6.0 {
                self.orchid.voicing = if self.orchid.voicing == 0 { 8 } else { self.orchid.voicing - 1 };
            }
        } else if w_resp.clicked() {
            self.orchid.voicing = (self.orchid.voicing + 1) % 9;
        }
        if ui.rect_contains_pointer(wheel_rect) {
            let scroll_y: f32 = ui.ctx().input(|i| {
                i.events
                    .iter()
                    .filter_map(|e| match e {
                        egui::Event::MouseWheel { delta, .. } => Some(delta.y),
                        _ => None,
                    })
                    .sum()
            });
            if scroll_y > 0.1 {
                self.orchid.voicing = (self.orchid.voicing + 1) % 9;
            } else if scroll_y < -0.1 {
                self.orchid.voicing = if self.orchid.voicing == 0 { 8 } else { self.orchid.voicing - 1 };
            }
        }
        p.circle_filled(Pos2::new(wheel_c.x + 2.0, wheel_c.y + 3.0), wheel_r, Color32::from_rgba_unmultiplied(0, 0, 0, 170));
        p.circle_filled(wheel_c, wheel_r, Color32::from_rgb(24, 26, 32));
        p.circle_stroke(wheel_c, wheel_r, Stroke::new(2.0, Color32::from_rgb(68, 72, 84)));
        // Indicator line on voicing dial
        let angle = -2.35 + (self.orchid.voicing as f32 / 8.0) * 4.70;
        let tip = Pos2::new(
            wheel_c.x + angle.sin() * (wheel_r - 5.0),
            wheel_c.y - angle.cos() * (wheel_r - 5.0),
        );
        p.line_segment([wheel_c, tip], Stroke::new(2.2, gold_main));
        p.circle_filled(wheel_c, 3.5, Color32::from_rgb(42, 46, 54));
        p.text(
            Pos2::new(wheel_c.x, wheel_c.y + wheel_r + 11.0),
            egui::Align2::CENTER_CENTER,
            "VOICING",
            egui::FontId::monospace(8.5),
            Color32::from_rgb(185, 190, 200),
        );
        p.text(
            Pos2::new(wheel_c.x, wheel_c.y + wheel_r + 22.0),
            egui::Align2::CENTER_CENTER,
            format!("{} [5/6]", self.orchid.voicing_label()),
            egui::FontId::monospace(8.0),
            gold_main,
        );

        // --- RIGHT: ICONIC ALL-MATTE-BLACK 13-KEY ORCHID KEYBOARD (C..C+1) ---
        let kb_resp = ui.interact(kb_rect, ui.scope_id().with("orc_hw_kb"), Sense::click_and_drag());
        let base_c = (self.synth_octave + 1) * 12;
        const W_SEMI: [i32; 8] = [0, 2, 4, 5, 7, 9, 11, 12];
        const W_HINT: [&str; 8] = ["C", "V", "B", "N", "M", ",", ".", "/"];
        const B_SPEC: [(usize, i32, &str); 5] = [
            (0, 1, "F"),
            (1, 3, "G"),
            (3, 6, "J"),
            (4, 8, "K"),
            (5, 10, "L"),
        ];

        let gap = 3.0;
        let wk_w = ((kb_rect.width() - gap * 7.0) / 8.0).max(16.0);
        let bk_w = wk_w * 0.60;
        let bk_h = kb_rect.height() * 0.56;

        let mut mouse_hit: Option<i32> = None;
        if kb_resp.is_pointer_button_down_on() {
            if let Some(pos) = kb_resp.interact_pointer_pos() {
                if kb_rect.contains(pos) {
                    for &(wi, semi, _) in &B_SPEC {
                        let xc = kb_rect.left() + (wi as f32 + 1.0) * (wk_w + gap) - gap * 0.5;
                        let br = Rect::from_min_size(Pos2::new(xc - bk_w * 0.5, kb_rect.top()), Vec2::new(bk_w, bk_h));
                        if br.contains(pos) {
                            mouse_hit = Some(base_c + semi);
                            break;
                        }
                    }
                    if mouse_hit.is_none() {
                        let idx = (((pos.x - kb_rect.left()) / (wk_w + gap)).floor() as usize).min(7);
                        mouse_hit = Some(base_c + W_SEMI[idx]);
                    }
                }
            }
        }

        // Draw 8 matte-charcoal natural keys
        for (idx, &semi) in W_SEMI.iter().enumerate() {
            let midi = (base_c + semi).clamp(0, 127);
            let x = kb_rect.left() + idx as f32 * (wk_w + gap);
            let kr = Rect::from_min_size(Pos2::new(x, kb_rect.top()), Vec2::new(wk_w, kb_rect.height()));
            let is_root = self.orchid.active_root == Some(midi);
            let is_bass = self.orchid.bass_note == Some(midi);
            let is_tone = self.poly_notes_down[midi as usize];

            let fill = if is_root {
                TE_ORANGE
            } else if is_bass {
                TE_AMBER
            } else if is_tone {
                TE_MINT
            } else {
                Color32::from_rgb(28, 30, 36)
            };
            p.rect_filled(kr, 4.0, fill);
            p.rect_stroke(
                kr,
                4.0,
                Stroke::new(1.0, if is_root || is_tone { Color32::WHITE } else { Color32::from_rgb(48, 52, 62) }),
                egui::StrokeKind::Inside,
            );
            // Bottom matte bevel
            let lip = Rect::from_min_max(
                Pos2::new(kr.left() + 2.0, kr.bottom() - 6.0),
                Pos2::new(kr.right() - 2.0, kr.bottom() - 2.0),
            );
            p.rect_filled(lip, 2.0, Color32::from_rgba_unmultiplied(0, 0, 0, 55));
            p.text(
                Pos2::new(kr.center().x, kr.bottom() - 22.0),
                egui::Align2::CENTER_CENTER,
                Self::note_name(midi),
                egui::FontId::monospace(9.0),
                if is_root || is_tone || is_bass { Color32::BLACK } else { Color32::from_rgb(172, 178, 190) },
            );
            p.text(
                Pos2::new(kr.center().x, kr.bottom() - 10.0),
                egui::Align2::CENTER_CENTER,
                W_HINT[idx],
                egui::FontId::monospace(8.0),
                if is_root || is_tone || is_bass { Color32::from_rgb(20, 20, 20) } else { Color32::from_rgb(104, 110, 122) },
            );
        }

        // Draw 5 glossy obsidian sharp keys
        for &(wi, semi, hint) in &B_SPEC {
            let midi = (base_c + semi).clamp(0, 127);
            let xc = kb_rect.left() + (wi as f32 + 1.0) * (wk_w + gap) - gap * 0.5;
            let br = Rect::from_min_size(Pos2::new(xc - bk_w * 0.5, kb_rect.top()), Vec2::new(bk_w, bk_h));
            let is_root = self.orchid.active_root == Some(midi);
            let is_bass = self.orchid.bass_note == Some(midi);
            let is_tone = self.poly_notes_down[midi as usize];

            p.rect_filled(br.translate(Vec2::new(1.5, 3.0)), 4.0, Color32::from_rgba_unmultiplied(0, 0, 0, 165));
            p.rect_filled(
                br,
                4.0,
                if is_root {
                    TE_ORANGE
                } else if is_bass {
                    TE_AMBER
                } else if is_tone {
                    TE_MINT
                } else {
                    Color32::from_rgb(11, 12, 15)
                },
            );
            // Glossy top-left sheen
            p.line_segment(
                [Pos2::new(br.left() + 3.0, br.top() + 4.0), Pos2::new(br.left() + 3.0, br.bottom() - 10.0)],
                Stroke::new(1.2, Color32::from_rgba_unmultiplied(255, 255, 255, 35)),
            );
            p.rect_stroke(
                br,
                4.0,
                Stroke::new(1.0, if is_root || is_tone { Color32::WHITE } else { Color32::from_rgb(56, 60, 72) }),
                egui::StrokeKind::Inside,
            );
            p.text(
                Pos2::new(br.center().x, br.bottom() - 12.0),
                egui::Align2::CENTER_CENTER,
                hint,
                egui::FontId::monospace(8.0),
                if is_root || is_tone || is_bass { Color32::BLACK } else { Color32::from_rgb(155, 160, 172) },
            );
        }

        mouse_hit
    }

    fn draw_real_piano_keybed(
        &mut self,
        ui: &mut egui::Ui,
        p: &egui::Painter,
        kb_rect: Rect,
        accent: Color32,
        next_poly_down: &mut [bool; 128],
        orchid_mode: bool,
        orchid_root: Option<i32>,
        orchid_bass: Option<i32>,
    ) -> Option<i32> {
        let kb_resp = ui.interact(kb_rect, ui.scope_id().with("real_piano_kb"), Sense::click_and_drag());

        // Chasis del piano con barra superior de madera/fieltro rojo
        p.rect_filled(kb_rect, 6.0, Color32::from_rgb(16, 18, 23));
        p.rect_stroke(kb_rect, 6.0, Stroke::new(1.5, Color32::from_rgb(62, 50, 42)), egui::StrokeKind::Inside);

        let rail_h = 8.0;
        let wood_rail = Rect::from_min_size(
            Pos2::new(kb_rect.left() + 3.0, kb_rect.top() + 3.0),
            Vec2::new(kb_rect.width() - 6.0, rail_h - 2.0),
        );
        p.rect_filled(wood_rail, 2.0, Color32::from_rgb(58, 34, 22));
        let felt_rail = Rect::from_min_size(
            Pos2::new(kb_rect.left() + 3.0, kb_rect.top() + rail_h),
            Vec2::new(kb_rect.width() - 6.0, 2.5),
        );
        p.rect_filled(felt_rail, 0.0, if orchid_mode { TE_MINT } else { Color32::from_rgb(156, 36, 44) });

        let inner = Rect::from_min_max(
            Pos2::new(kb_rect.left() + 6.0, felt_rail.bottom() + 1.5),
            Pos2::new(kb_rect.right() - 6.0, kb_rect.bottom() - 6.0),
        );

        let base_c = (self.synth_octave + 1) * 12;
        const WHITE_SEMITONES: [i32; 15] = [0, 2, 4, 5, 7, 9, 11, 12, 14, 16, 17, 19, 21, 23, 24];
        const WHITE_HINTS_STD: [&str; 15] = ["A", "S", "D", "F", "G", "H", "J", "K", "L", ";", "", "", "", "", ""];
        const WHITE_HINTS_ORCHID: [&str; 15] = ["C", "V", "B", "N", "M", ",", ".", "/", "", "", "", "", "", "", ""];
        const BLACK_SPECS_STD: [(usize, i32, &str); 10] = [
            (0, 1, "W"),
            (1, 3, "E"),
            (3, 6, "T"),
            (4, 8, "Y"),
            (5, 10, "U"),
            (7, 13, "O"),
            (8, 15, "P"),
            (10, 18, ""),
            (11, 20, ""),
            (12, 22, ""),
        ];
        const BLACK_SPECS_ORCHID: [(usize, i32, &str); 10] = [
            (0, 1, "F"),
            (1, 3, "G"),
            (3, 6, "J"),
            (4, 8, "K"),
            (5, 10, "L"),
            (7, 13, ""),
            (8, 15, ""),
            (10, 18, ""),
            (11, 20, ""),
            (12, 22, ""),
        ];
        let white_hints = if orchid_mode { &WHITE_HINTS_ORCHID } else { &WHITE_HINTS_STD };
        let black_specs = if orchid_mode { &BLACK_SPECS_ORCHID } else { &BLACK_SPECS_STD };

        let white_gap = 2.0;
        let num_w = WHITE_SEMITONES.len() as f32;
        let w_key_w = ((inner.width() - white_gap * (num_w - 1.0)) / num_w).max(10.0);
        let b_key_w = w_key_w * 0.62;
        let b_key_h = inner.height() * 0.60;

        let hover_pos = ui.ctx().input(|i| i.pointer.hover_pos());
        let mut hovered_midi: Option<i32> = None;
        if let Some(pos) = hover_pos {
            if inner.contains(pos) {
                for &(w_idx, semi, _) in black_specs {
                    let x_center = inner.left() + (w_idx as f32 + 1.0) * (w_key_w + white_gap) - white_gap * 0.5;
                    let b_rect = Rect::from_min_size(
                        Pos2::new(x_center - b_key_w * 0.5, inner.top()),
                        Vec2::new(b_key_w, b_key_h),
                    );
                    if b_rect.contains(pos) {
                        hovered_midi = Some(base_c + semi);
                        break;
                    }
                }
                if hovered_midi.is_none() {
                    let idx = (((pos.x - inner.left()) / (w_key_w + white_gap)).floor() as usize)
                        .min(WHITE_SEMITONES.len() - 1);
                    hovered_midi = Some(base_c + WHITE_SEMITONES[idx]);
                }
            }
        }

        let mut mouse_hit_midi: Option<i32> = None;
        if kb_resp.is_pointer_button_down_on() {
            if let Some(pos) = kb_resp.interact_pointer_pos() {
                if inner.contains(pos) {
                    let mut hit_midi: Option<i32> = None;
                    for &(w_idx, semi, _) in black_specs {
                        let x_center = inner.left() + (w_idx as f32 + 1.0) * (w_key_w + white_gap) - white_gap * 0.5;
                        let b_rect = Rect::from_min_size(
                            Pos2::new(x_center - b_key_w * 0.5, inner.top()),
                            Vec2::new(b_key_w, b_key_h),
                        );
                        if b_rect.contains(pos) {
                            hit_midi = Some(base_c + semi);
                            break;
                        }
                    }
                    if hit_midi.is_none() {
                        let idx = (((pos.x - inner.left()) / (w_key_w + white_gap)).floor() as usize)
                            .min(WHITE_SEMITONES.len() - 1);
                        hit_midi = Some(base_c + WHITE_SEMITONES[idx]);
                    }
                    if let Some(m) = hit_midi {
                        if (0..128).contains(&m) {
                            mouse_hit_midi = Some(m);
                            if !orchid_mode {
                                next_poly_down[m as usize] = true;
                            }
                        }
                    }
                }
            }
        }

        for (idx, &semi) in WHITE_SEMITONES.iter().enumerate() {
            let midi = (base_c + semi).clamp(0, 127);
            let x = inner.left() + idx as f32 * (w_key_w + white_gap);
            let key_r = Rect::from_min_size(Pos2::new(x, inner.top()), Vec2::new(w_key_w, inner.height()));
            let is_root = orchid_mode && orchid_root == Some(midi);
            let is_bass = orchid_mode && orchid_bass == Some(midi);
            let pressed = if orchid_mode {
                self.poly_notes_down[midi as usize] || is_root
            } else {
                next_poly_down[midi as usize]
            };
            let hovered = hovered_midi == Some(midi);

            let fill = if is_root {
                TE_ORANGE
            } else if is_bass {
                TE_AMBER
            } else if pressed {
                if orchid_mode { TE_MINT } else { accent }
            } else if hovered {
                Color32::from_rgb(230, 238, 248)
            } else {
                Color32::from_rgb(245, 245, 247)
            };
            p.rect_filled(key_r, 3.0, fill);
            let lip_r = Rect::from_min_max(
                Pos2::new(key_r.left() + 1.0, key_r.bottom() - if pressed { 3.0 } else { 8.0 }),
                Pos2::new(key_r.right() - 1.0, key_r.bottom() - 1.0),
            );
            p.rect_filled(
                lip_r,
                2.0,
                if pressed {
                    Color32::from_rgba_unmultiplied(0, 0, 0, 55)
                } else {
                    Color32::from_rgb(208, 212, 222)
                },
            );
            p.rect_stroke(
                key_r,
                3.0,
                Stroke::new(1.0, Color32::from_rgb(125, 130, 142)),
                egui::StrokeKind::Inside,
            );

            let note_lbl = Self::note_with_octave(midi);
            p.text(
                Pos2::new(key_r.center().x, key_r.bottom() - 25.0),
                egui::Align2::CENTER_CENTER,
                note_lbl,
                egui::FontId::monospace(8.5),
                if pressed { Color32::BLACK } else { Color32::from_rgb(46, 50, 60) },
            );
            let hint = white_hints[idx];
            if !hint.is_empty() {
                p.text(
                    Pos2::new(key_r.center().x, key_r.bottom() - 12.0),
                    egui::Align2::CENTER_CENTER,
                    hint,
                    egui::FontId::monospace(8.0),
                    if pressed { Color32::BLACK } else { Color32::from_rgb(130, 136, 148) },
                );
            }
        }

        for &(w_idx, semi, hint) in black_specs {
            let midi = (base_c + semi).clamp(0, 127);
            let x_center = inner.left() + (w_idx as f32 + 1.0) * (w_key_w + white_gap) - white_gap * 0.5;
            let b_rect = Rect::from_min_size(
                Pos2::new(x_center - b_key_w * 0.5, inner.top()),
                Vec2::new(b_key_w, b_key_h),
            );
            let is_root = orchid_mode && orchid_root == Some(midi);
            let is_bass = orchid_mode && orchid_bass == Some(midi);
            let pressed = if orchid_mode {
                self.poly_notes_down[midi as usize] || is_root
            } else {
                next_poly_down[midi as usize]
            };
            let hovered = hovered_midi == Some(midi);

            p.rect_filled(
                b_rect.translate(Vec2::new(1.5, 2.5)),
                3.0,
                Color32::from_rgba_unmultiplied(0, 0, 0, 115),
            );
            p.rect_filled(
                b_rect,
                3.0,
                if is_root {
                    TE_ORANGE
                } else if is_bass {
                    TE_AMBER
                } else if pressed {
                    if orchid_mode { TE_MINT } else { TE_ORANGE }
                } else if hovered {
                    Color32::from_rgb(44, 48, 58)
                } else {
                    Color32::from_rgb(20, 22, 28)
                },
            );
            // Brillo sutil superior tipo tecla negra real
            p.line_segment(
                [
                    Pos2::new(b_rect.left() + 3.0, b_rect.top() + 4.0),
                    Pos2::new(b_rect.left() + 3.0, b_rect.bottom() - 11.0),
                ],
                Stroke::new(1.2, Color32::from_rgba_unmultiplied(255, 255, 255, 38)),
            );
            let bevel = Rect::from_min_max(
                Pos2::new(b_rect.left() + 2.0, b_rect.bottom() - if pressed { 4.0 } else { 9.0 }),
                Pos2::new(b_rect.right() - 2.0, b_rect.bottom() - 2.0),
            );
            p.rect_filled(
                bevel,
                2.0,
                if pressed {
                    Color32::from_rgb(200, 72, 24)
                } else {
                    Color32::from_rgb(42, 46, 56)
                },
            );
            p.rect_stroke(
                b_rect,
                3.0,
                Stroke::new(1.0, Color32::from_rgb(68, 74, 86)),
                egui::StrokeKind::Inside,
            );

            if !hint.is_empty() {
                p.text(
                    Pos2::new(b_rect.center().x, b_rect.bottom() - 16.0),
                    egui::Align2::CENTER_CENTER,
                    hint,
                    egui::FontId::monospace(8.0),
                    if pressed { Color32::BLACK } else { Color32::from_gray(185) },
                );
            }
        }
        mouse_hit_midi
    }

    pub fn draw_synth_console(&mut self, ui: &mut egui::Ui, screen_h: f32) {
        let cur_target_t = self
            .telemetry
            .armed_track
            .unwrap_or(self.telemetry.active_track)
            .min(crate::types::MAX_TRACKS - 1);
        if cur_target_t != self.synth_ui_track {
            self.release_all_synth_inputs();
            self.save_synth_ui_to_bank();
            let old_t = self.synth_ui_track.min(crate::types::MAX_TRACKS - 1);
            self.track_synth_engine[old_t] = self.synth_engine;
            self.track_synth_preset[old_t] = self.synth_preset_bank[self.synth_engine as usize];
            self.track_synth_params[old_t] = self.synth_params_bank[self.synth_engine as usize];

            self.synth_ui_track = cur_target_t;
            let new_eng = self.track_synth_engine[cur_target_t];
            let new_pre = self.track_synth_preset[cur_target_t];
            let new_par = self.track_synth_params[cur_target_t];
            self.synth_engine = new_eng;
            self.synth_preset_bank[new_eng as usize] = new_pre;
            self.synth_params_bank[new_eng as usize] = new_par;
            self.synth_baseline_bank[new_eng as usize] = new_par;
            self.load_synth_ui_from_bank(new_eng);
            let _ = self.cmd_tx.push(TransportCmd::SetTrackSynth {
                track: cur_target_t,
                engine: new_eng,
                preset_idx: new_pre,
                params: new_par,
            });
        }

        let th = self.theme();
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), screen_h), Sense::hover());
        let p = ui.painter_at(rect);

        p.rect_filled(rect, 10.0, th.panel);
        p.rect_stroke(rect, 10.0, Stroke::new(1.2, th.panel_border), egui::StrokeKind::Inside);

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

        let layout = self.synth_engine.ui_layout();
        let is_omni_strum = layout == SynthUiLayout::OmnichordHardware;
        let supports_orchid = matches!(layout, SynthUiLayout::RealPiano | SynthUiLayout::ModularSynth);
        let orchid_active = supports_orchid && self.orchid.enabled;
        let mut any_kb_held = false;
        let mut quality_changed_by_arrow = false;
        let mut next_poly_down = [false; 128];
        let mut shift_down = false;
        let mut orchid_kb_root: Option<i32> = None;
        let mut orchid_mouse_root: Option<i32> = None;

        // Clear live-held Orchid modifiers each frame; re-read from keyboard below
        self.orchid.base_held = None;
        self.orchid.ext_6_held = false;
        self.orchid.ext_m7_held = false;
        self.orchid.ext_maj7_held = false;
        self.orchid.ext_9_held = false;

        if !self.is_any_modal_open() && !ui.ctx().egui_wants_keyboard_input() {
            ui.ctx().input(|i| {
                shift_down = i.modifiers.shift;
                if i.modifiers.ctrl || i.modifiers.alt {
                    return;
                }
                if is_omni_strum {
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
                } else if orchid_active {
                    // Shift tap cycles Orchid performance mode (CHORD -> STRUM -> SLOP -> ARP -> HARP -> PAT)
                    if shift_down && !self.orchid.prev_shift_down {
                        self.orchid.mode = self.orchid.mode.next();
                        self.orchid.last_chord_sig = (-1, 0, 0, 0, false);
                    }
                    self.orchid.prev_shift_down = shift_down;

                    if i.key_pressed(egui::Key::Z) {
                        self.synth_octave = (self.synth_octave - 1).clamp(2, 6);
                    }
                    if i.key_pressed(egui::Key::X) {
                        self.synth_octave = (self.synth_octave + 1).clamp(2, 6);
                    }
                    if i.key_pressed(egui::Key::ArrowUp) || i.key_pressed(egui::Key::Num6) {
                        self.orchid.voicing = (self.orchid.voicing + 1) % 9;
                    }
                    if i.key_pressed(egui::Key::ArrowDown) || i.key_pressed(egui::Key::Num5) {
                        self.orchid.voicing = if self.orchid.voicing == 0 { 8 } else { self.orchid.voicing - 1 };
                    }
                    if i.key_pressed(egui::Key::ArrowRight) {
                        self.orchid.mode = self.orchid.mode.next();
                        self.orchid.last_chord_sig = (-1, 0, 0, 0, false);
                    }
                    if i.key_pressed(egui::Key::ArrowLeft) {
                        self.orchid.mode = self.orchid.mode.prev();
                        self.orchid.last_chord_sig = (-1, 0, 0, 0, false);
                    }
                    if i.key_pressed(egui::Key::Tab) {
                        self.orchid.hold = !self.orchid.hold;
                    }
                    if i.key_pressed(egui::Key::T) {
                        self.orchid.bass_on = !self.orchid.bass_on;
                    }
                    if i.key_pressed(egui::Key::A) {
                        match self.orchid.mode {
                            OrchidMode::Arp => self.orchid.arp_dir = self.orchid.arp_dir.next(),
                            OrchidMode::Pattern => self.orchid.pattern = self.orchid.pattern.next(),
                            _ => {}
                        }
                    }
                    if i.key_pressed(egui::Key::S) {
                        if self.orchid.mode == OrchidMode::Arp {
                            self.orchid.div = self.orchid.div.next();
                        }
                    }
                    if i.key_pressed(egui::Key::D) {
                        self.orchid.ext_6_locked = false;
                        self.orchid.ext_m7_locked = false;
                        self.orchid.ext_maj7_locked = false;
                        self.orchid.ext_9_locked = false;
                    }

                    // Left hand: 1-4 Chord Type (live hold), Q-R Extensions (live hold)
                    if i.key_down(egui::Key::Num1) {
                        self.orchid.base_held = Some(OrchidBase::Dim);
                    } else if i.key_down(egui::Key::Num2) {
                        self.orchid.base_held = Some(OrchidBase::Min);
                    } else if i.key_down(egui::Key::Num3) {
                        self.orchid.base_held = Some(OrchidBase::Maj);
                    } else if i.key_down(egui::Key::Num4) {
                        self.orchid.base_held = Some(OrchidBase::Sus);
                    }
                    self.orchid.ext_6_held = i.key_down(egui::Key::Q);
                    self.orchid.ext_m7_held = i.key_down(egui::Key::W);
                    self.orchid.ext_maj7_held = i.key_down(egui::Key::E);
                    self.orchid.ext_9_held = i.key_down(egui::Key::R);

                    // Right hand: authentic 13-key Orchid piano (C..C+1, US & LATAM safe)
                    let base_c = (self.synth_octave + 1) * 12;
                    const ORCHID_PIANO: [(egui::Key, i32); 14] = [
                        (egui::Key::C, 0),
                        (egui::Key::F, 1),
                        (egui::Key::V, 2),
                        (egui::Key::G, 3),
                        (egui::Key::B, 4),
                        (egui::Key::N, 5),
                        (egui::Key::J, 6),
                        (egui::Key::M, 7),
                        (egui::Key::K, 8),
                        (egui::Key::Comma, 9),
                        (egui::Key::L, 10),
                        (egui::Key::Period, 11),
                        (egui::Key::Slash, 12),
                        (egui::Key::Minus, 12),
                    ];
                    for &(k, semi) in &ORCHID_PIANO {
                        if i.key_down(k) {
                            let m = (base_c + semi).clamp(36, 96);
                            orchid_kb_root = Some(m);
                            next_poly_down[m as usize] = true;
                        }
                    }
                } else {
                    if i.key_pressed(egui::Key::Z) {
                        self.synth_octave = (self.synth_octave - 1).clamp(2, 6);
                    }
                    if i.key_pressed(egui::Key::X) {
                        self.synth_octave = (self.synth_octave + 1).clamp(2, 6);
                    }
                    let oct_shift = (self.synth_octave - 4) * 12;
                    for (key, base_midi, _, _) in &chromatic_keys {
                        if i.key_down(*key) {
                            let m = (*base_midi + oct_shift).clamp(24, 108) as usize;
                            next_poly_down[m] = true;
                        }
                    }
                }
            });
        }

        let mut mouse_omni_held = false;

        ui.scope_builder(egui::UiBuilder::new().max_rect(rect.shrink(12.0)), |ui| {
            let total_h = ui.available_height();
            let top_deck_h = (total_h * 0.30).clamp(90.0, 140.0);

            ui.horizontal(|ui| {
                let full_w = ui.available_width();
                let encoders_total_w = (full_w * 0.44).clamp(280.0, 440.0);
                let oled_w = (full_w - encoders_total_w - 10.0).max(200.0);

                let target_t = self
                    .telemetry
                    .armed_track
                    .unwrap_or(self.telemetry.active_track)
                    .min(crate::types::MAX_TRACKS - 1);
                let t_col = TRACK_COLORS[target_t % TRACK_COLORS.len()];

                let max_clip_end = self
                    .telemetry
                    .audio_clips
                    .iter()
                    .filter(|c| c.track == target_t && c.source_len > 0)
                    .map(|c| c.timeline_end())
                    .max()
                    .unwrap_or(0);
                let active_pos = if self.telemetry.is_recording || self.telemetry.is_playing {
                    self.telemetry.playhead
                } else {
                    0
                };
                let spb = (((60.0 / self.telemetry.bpm.max(40.0)) * 4.0) * self.sample_rate).max(1.0);
                let content_end = max_clip_end.max(active_pos) as f32;
                let dyn_view_samples = if content_end > 0.0 {
                    (content_end * 1.10).max(spb)
                } else {
                    spb * 2.0
                };

                let (mon_rect, mon_resp) =
                    ui.allocate_exact_size(Vec2::new(oled_w, top_deck_h), Sense::click_and_drag());

                let wave_x0 = mon_rect.left() + 12.0;
                let wave_w = (mon_rect.width() - 24.0).max(1.0);

                if mon_resp.clicked() || mon_resp.dragged() {
                    if let Some(pos) = mon_resp.interact_pointer_pos() {
                        let norm_x = ((pos.x - wave_x0) / wave_w).clamp(0.0, 1.0);
                        let target_sample = (norm_x * dyn_view_samples) as usize;
                        let _ = self.cmd_tx.push(TransportCmd::Seek(target_sample));
                    }
                }

                let mp = ui.painter_at(mon_rect);
                mp.rect_filled(mon_rect, 8.0, th.surface);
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
                            th.panel_border
                        },
                    ),
                    egui::StrokeKind::Inside,
                );

                let status_txt = if self.telemetry.count_in_beat > 0 {
                    format!("COUNT IN: {} - T{:02}", self.telemetry.count_in_beat, target_t + 1)
                } else if self.telemetry.is_recording {
                    format!("REC - T{:02}", target_t + 1)
                } else {
                    format!("{} - T{:02}", self.synth_engine.label(), target_t + 1)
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

                let center_display = if is_omni_strum {
                    format!("{}{}", Self::note_name(self.chord_root), self.chord_quality.label())
                } else if orchid_active {
                    if self.orchid.has_chord_active() {
                        let r = self.orchid.active_root.unwrap_or((self.synth_octave + 1) * 12);
                        format!(
                            "{} · {} · {}",
                            self.orchid.chord_name(r),
                            self.orchid.voicing_label(),
                            self.orchid.mode.label()
                        )
                    } else {
                        format!("ORCHID FREE · OCT {}", self.synth_octave)
                    }
                } else {
                    let active_names: Vec<String> = self
                        .poly_notes_down
                        .iter()
                        .enumerate()
                        .filter(|(_, d)| **d)
                        .take(4)
                        .map(|(m, _)| Self::note_with_octave(m as i32))
                        .collect();
                    if active_names.is_empty() {
                        format!("OCT {}", self.synth_octave)
                    } else {
                        active_names.join(" ")
                    }
                };
                mp.text(
                    Pos2::new(mon_rect.center().x + 28.0, mon_rect.top() + 14.0),
                    egui::Align2::CENTER_CENTER,
                    center_display,
                    egui::FontId::monospace(12.0),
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
                    th.text_primary,
                );

                let wave_top = mon_rect.top() + 26.0;
                let wave_bot = mon_rect.bottom() - 8.0;
                let wave_mid_y = (wave_top + wave_bot) * 0.5;
                let wave_half_h = (wave_bot - wave_top) * 0.45;

                let num_bars = (dyn_view_samples / spb).ceil().max(1.0) as usize;
                for b in 1..num_bars.min(32) {
                    let bx = wave_x0 + ((b as f32 * spb) / dyn_view_samples) * wave_w;
                    if bx > wave_x0 && bx < wave_x0 + wave_w {
                        mp.line_segment(
                            [Pos2::new(bx, wave_top), Pos2::new(bx, wave_bot)],
                            Stroke::new(0.8, th.grid_line),
                        );
                    }
                }
                mp.line_segment(
                    [Pos2::new(wave_x0, wave_mid_y), Pos2::new(wave_x0 + wave_w, wave_mid_y)],
                    Stroke::new(1.0, th.grid_line),
                );

                let visible_buckets =
                    ((self.telemetry.view_seconds * self.sample_rate) as usize / PEAK_BUCKET_SIZE).max(1);
                let sample_peak_from_cache = |src_sample: usize| -> f32 {
                    let bucket = (src_sample / PEAK_BUCKET_SIZE).min(TOTAL_BUCKETS - 1);
                    let bin = ((bucket * WAVEFORM_BINS) / visible_buckets).min(WAVEFORM_BINS - 1);
                    let mut pv = self.telemetry.peaks[target_t][bin];
                    if bin + 1 < WAVEFORM_BINS {
                        pv = pv.max(self.telemetry.peaks[target_t][bin + 1]);
                    }
                    if bin > 0 {
                        pv = pv.max(self.telemetry.peaks[target_t][bin - 1]);
                    }
                    pv
                };

                for clip in self.telemetry.audio_clips.iter() {
                    if clip.track == target_t && clip.source_len > 0 {
                        let cx0 = wave_x0 + (clip.timeline_start as f32 / dyn_view_samples).clamp(0.0, 1.0) * wave_w;
                        let cx1 = wave_x0 + (clip.timeline_end() as f32 / dyn_view_samples).clamp(0.0, 1.0) * wave_w;
                        if cx1 > cx0 + 1.5 {
                            let c_rect =
                                Rect::from_min_max(Pos2::new(cx0, wave_top + 2.0), Pos2::new(cx1, wave_bot - 2.0));
                            mp.rect_filled(
                                c_rect,
                                3.0,
                                Color32::from_rgba_unmultiplied(t_col.r(), t_col.g(), t_col.b(), 32),
                            );
                            mp.rect_stroke(
                                c_rect,
                                3.0,
                                Stroke::new(1.0, Color32::from_rgba_unmultiplied(t_col.r(), t_col.g(), t_col.b(), 155)),
                                egui::StrokeKind::Inside,
                            );

                            let clip_px_w = (cx1 - cx0).max(1.0);
                            let total_s = clip.total_len().max(1);
                            let src_len = clip.cycle_len();
                            let steps = (clip_px_w.ceil() as usize).clamp(16, 480);
                            for step in 0..steps {
                                let frac = step as f32 / steps as f32;
                                let rel_s = (frac * total_s as f32) as usize;
                                let sample_offset = rel_s % src_len;
                                let eff_offset = if clip.reversed {
                                    (src_len - 1).saturating_sub(sample_offset)
                                } else {
                                    sample_offset
                                };

                                let peak_val = if !clip.samples.is_empty() {
                                    let span = (total_s / steps).max(1).min(96);
                                    let mut max_s = 0.0f32;
                                    for k in 0..span {
                                        let idx = (clip.source_start + eff_offset + k).min(clip.samples.len() - 1);
                                        max_s = max_s.max(clip.samples[idx].abs());
                                    }
                                    max_s
                                } else {
                                    sample_peak_from_cache(clip.source_start + eff_offset)
                                };

                                let mut fade_gain = 1.0f32;
                                if clip.fade_in_samples > 0 && rel_s < clip.fade_in_samples {
                                    let u = rel_s as f32 / clip.fade_in_samples as f32;
                                    fade_gain *= 0.5 * (1.0 - (PI * u).cos());
                                }
                                if clip.fade_out_samples > 0 {
                                    let rem = total_s.saturating_sub(rel_s);
                                    if rem < clip.fade_out_samples {
                                        let u = rem as f32 / clip.fade_out_samples as f32;
                                        fade_gain *= 0.5 * (1.0 - (PI * u).cos());
                                    }
                                }

                                let amp = (peak_val * fade_gain * wave_half_h * 1.9).min(wave_half_h);
                                if amp > 0.5 {
                                    let x = cx0 + frac * clip_px_w;
                                    mp.line_segment(
                                        [Pos2::new(x, wave_mid_y - amp), Pos2::new(x, wave_mid_y + amp)],
                                        Stroke::new(1.5, t_col),
                                    );
                                }
                            }
                        }
                    }
                }

                if self.telemetry.is_recording && self.telemetry.armed_track == Some(target_t) {
                    let rx0 = wave_x0;
                    let rx1 = wave_x0 + (self.telemetry.playhead as f32 / dyn_view_samples).clamp(0.0, 1.0) * wave_w;
                    let rec_px_w = (rx1 - rx0).max(0.0);
                    let steps = (rec_px_w.ceil() as usize).clamp(1, 480);
                    if rec_px_w > 1.0 {
                        for step in 0..steps {
                            let frac = step as f32 / steps as f32;
                            let src_sample = (frac * self.telemetry.playhead as f32) as usize;
                            let peak_val = sample_peak_from_cache(src_sample);
                            let amp = (peak_val * wave_half_h * 1.9).min(wave_half_h);
                            if amp > 0.5 {
                                let x = rx0 + frac * rec_px_w;
                                mp.line_segment(
                                    [Pos2::new(x, wave_mid_y - amp), Pos2::new(x, wave_mid_y + amp)],
                                    Stroke::new(1.6, TE_ORANGE),
                                );
                            }
                        }
                    }
                }

                let progress = (self.telemetry.playhead as f32 / dyn_view_samples).clamp(0.0, 1.0);
                let head_x = wave_x0 + progress * wave_w;
                mp.line_segment(
                    [Pos2::new(head_x, wave_top), Pos2::new(head_x, wave_bot)],
                    Stroke::new(1.8, TE_ORANGE),
                );

                // === 4 ENCODERS DE COLORES ===
                let gap = 4.0;
                let cell_w = ((encoders_total_w - gap * 3.0) / 4.0).max(56.0);
                let cell_size = Vec2::new(cell_w, top_deck_h);

                if Self::op1_color_encoder(
                    ui,
                    &th,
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
                    &th,
                    if is_omni_strum { "DECAY" } else { "RELEASE" },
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
                    &th,
                    if is_omni_strum {
                        "COLOR"
                    } else if self.synth_engine.uses_modulation() {
                        "CUTOFF"
                    } else {
                        "TONE"
                    },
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
                    &th,
                    if is_omni_strum { "DETUNE" } else { "CHORUS" },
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

            // === BARRA DE INSTRUMENTO + PRESETS + RESET + MODAL POR CATEGORÍAS ===
            ui.horizontal(|ui| {
                if Self::te_button(
                    ui,
                    &format!("INSTRUMENTS: {}", self.synth_engine.label()),
                    self.show_synth_instruments_modal,
                    TE_CYAN,
                )
                .clicked()
                {
                    self.synth_carousel_idx = self.synth_engine as usize;
                    self.synth_carousel_drag_px = 0.0;
                    self.show_synth_instruments_modal = !self.show_synth_instruments_modal;
                }
                let (prev_r, _) = ui.allocate_exact_size(Vec2::new(40.0, 22.0), Sense::hover());
                let prev_accent = match self.synth_engine.category() {
                    SynthCategory::Op1 => TE_ORANGE,
                    SynthCategory::Modular => TE_VIOLET,
                    SynthCategory::Keyboards => TE_CYAN,
                    SynthCategory::Cumbia => TE_MINT,
                };
                Self::draw_synth_preview_icon(ui.painter(), prev_r, self.synth_engine.preview_style(), prev_accent);

                let eng = self.synth_engine;
                let eng_idx = eng as usize;
                let presets = eng.presets();
                let cur_pre_idx = (self.synth_preset_bank[eng_idx] as usize).min(presets.len().saturating_sub(1));
                let cur_pre_name = presets.get(cur_pre_idx).map(|p| p.name).unwrap_or("DEFAULT");

                egui::ComboBox::from_id_salt(("synth_preset_combo", eng_idx))
                    .selected_text(
                        egui::RichText::new(format!("PRESET: {}", cur_pre_name))
                            .monospace()
                            .size(9.5)
                            .color(th.text_primary),
                    )
                    .width(210.0)
                    .show_ui(ui, |ui| {
                        for (p_idx, p_def) in presets.iter().enumerate() {
                            if ui.selectable_label(cur_pre_idx == p_idx, p_def.name).clicked() {
                                self.synth_preset_bank[eng_idx] = p_idx as u8;
                                self.synth_params_bank[eng_idx] = p_def.params;
                                self.synth_baseline_bank[eng_idx] = p_def.params;
                                self.track_synth_engine[cur_target_t] = eng;
                                self.track_synth_preset[cur_target_t] = p_idx as u8;
                                self.track_synth_params[cur_target_t] = p_def.params;
                                self.load_synth_ui_from_bank(eng);
                                let _ = self.cmd_tx.push(TransportCmd::SetTrackSynth {
                                    track: cur_target_t,
                                    engine: eng,
                                    preset_idx: p_idx as u8,
                                    params: p_def.params,
                                });
                            }
                        }
                    });

                let is_dirty = self.is_current_synth_dirty();
                if Self::te_button(ui, "RESET", is_dirty, TE_AMBER).clicked() {
                    let def_p = presets.get(cur_pre_idx).map(|p| p.params).unwrap_or_else(|| eng.default_params());
                    self.synth_params_bank[eng_idx] = def_p;
                    self.synth_baseline_bank[eng_idx] = def_p;
                    self.track_synth_engine[cur_target_t] = eng;
                    self.track_synth_preset[cur_target_t] = cur_pre_idx as u8;
                    self.track_synth_params[cur_target_t] = def_p;
                    self.load_synth_ui_from_bank(eng);
                    let _ = self.cmd_tx.push(TransportCmd::SetTrackSynth {
                        track: cur_target_t,
                        engine: eng,
                        preset_idx: cur_pre_idx as u8,
                        params: def_p,
                    });
                }

                ui.label(
                    egui::RichText::new(format!("[{}]", eng.category().label()))
                        .monospace()
                        .size(9.0)
                        .color(th.text_muted),
                );
            });

            ui.add_space(5.0);

            match layout {
                SynthUiLayout::OmnichordHardware => {
                    // === DISEÑO AUTÉNTICO SUZUKI OMNICHORD OM-84 ===
                    let area = ui.available_rect_before_wrap();
                    let body_bg = if th.dark {
                        Color32::from_rgb(44, 42, 38)
                    } else {
                        Color32::from_rgb(228, 222, 206)
                    };
                    let deck_bg = Color32::from_rgb(218, 212, 194);
                    let border_col = Color32::from_rgb(132, 124, 106);

                    p.rect_filled(area, 12.0, body_bg);
                    p.rect_stroke(area, 12.0, Stroke::new(2.0, border_col), egui::StrokeKind::Inside);

                    let inner = area.shrink(10.0);
                    let split_gap = 12.0;
                    let matrix_w = inner.width() * 0.65;
                    let plate_w = inner.width() - matrix_w - split_gap;

                    let matrix_rect = Rect::from_min_size(inner.min, Vec2::new(matrix_w, inner.height()));
                    let plate_outer = Rect::from_min_size(
                        Pos2::new(matrix_rect.right() + split_gap, inner.top()),
                        Vec2::new(plate_w, inner.height()),
                    );

                    // Panel izquierdo: Matriz de 36 acordes (MAJ / MIN / 7TH x 12 notas)
                    p.rect_filled(matrix_rect, 8.0, deck_bg);
                    p.rect_stroke(matrix_rect, 8.0, Stroke::new(1.2, border_col), egui::StrokeKind::Inside);

                    p.text(
                        Pos2::new(matrix_rect.left() + 12.0, matrix_rect.top() + 12.0),
                        egui::Align2::LEFT_CENTER,
                        "CHORD MATRIX",
                        egui::FontId::monospace(9.5),
                        Color32::from_rgb(66, 62, 54),
                    );

                    const NOTE_LABELS: [&str; 12] = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];
                    const QUAL_ROWS: [(ChordQuality, &str, Color32); 3] = [
                        (ChordQuality::Major, "MAJ", Color32::from_rgb(232, 92, 46)),
                        (ChordQuality::Minor, "MIN", Color32::from_rgb(56, 152, 198)),
                        (ChordQuality::Seventh, "7TH", Color32::from_rgb(212, 148, 38)),
                    ];

                    let grid_r = Rect::from_min_max(
                        Pos2::new(matrix_rect.left() + 10.0, matrix_rect.top() + 24.0),
                        Pos2::new(matrix_rect.right() - 10.0, matrix_rect.bottom() - 8.0),
                    );
                    let lbl_w = 34.0;
                    let cols = 12usize;
                    let rows = 3usize;
                    let btn_gap = 4.0;
                    let btn_w = ((grid_r.width() - lbl_w - btn_gap * (cols as f32 - 1.0)) / cols as f32).max(16.0);
                    let btn_h = ((grid_r.height() - btn_gap * (rows as f32 - 1.0)) / rows as f32).max(18.0);

                    for (r_idx, (qual, q_lbl, q_col)) in QUAL_ROWS.iter().enumerate() {
                        let y0 = grid_r.top() + r_idx as f32 * (btn_h + btn_gap);
                        p.text(
                            Pos2::new(grid_r.left() + lbl_w * 0.45, y0 + btn_h * 0.5),
                            egui::Align2::CENTER_CENTER,
                            *q_lbl,
                            egui::FontId::monospace(9.5),
                            *q_col,
                        );

                        for c_idx in 0..cols {
                            let x0 = grid_r.left() + lbl_w + c_idx as f32 * (btn_w + btn_gap);
                            let pad_r = Rect::from_min_size(Pos2::new(x0, y0), Vec2::new(btn_w, btn_h));
                            let midi = 60 + c_idx as i32;
                            let resp = ui.interact(
                                pad_r,
                                ui.scope_id().with(("omni_mat", r_idx, c_idx)),
                                Sense::click_and_drag(),
                            );
                            if resp.is_pointer_button_down_on() {
                                self.chord_root = midi;
                                self.chord_quality = *qual;
                                mouse_omni_held = true;
                            }
                            let is_active = (self.chord_root - 60).rem_euclid(12) == c_idx as i32
                                && self.chord_quality == *qual;

                            p.rect_filled(
                                pad_r.translate(Vec2::new(0.8, 1.5)),
                                6.0,
                                Color32::from_rgba_unmultiplied(0, 0, 0, 45),
                            );
                            p.rect_filled(
                                pad_r,
                                6.0,
                                if is_active {
                                    *q_col
                                } else if resp.hovered() {
                                    Color32::from_rgb(244, 240, 228)
                                } else {
                                    Color32::from_rgb(236, 232, 218)
                                },
                            );
                            p.rect_stroke(
                                pad_r,
                                6.0,
                                Stroke::new(1.1, if is_active { Color32::WHITE } else { border_col }),
                                egui::StrokeKind::Inside,
                            );
                            p.text(
                                pad_r.center(),
                                egui::Align2::CENTER_CENTER,
                                NOTE_LABELS[c_idx],
                                egui::FontId::monospace(9.0),
                                if is_active { Color32::WHITE } else { Color32::from_rgb(42, 40, 36) },
                            );
                        }
                    }

                    // Panel derecho: SonicStrings metálico capacitivo
                    p.rect_filled(plate_outer, 8.0, Color32::from_rgb(176, 182, 190));
                    p.rect_stroke(plate_outer, 8.0, Stroke::new(1.5, Color32::from_rgb(95, 102, 114)), egui::StrokeKind::Inside);
                    p.text(
                        Pos2::new(plate_outer.center().x, plate_outer.top() + 11.0),
                        egui::Align2::CENTER_CENTER,
                        "SONICSTRINGS",
                        egui::FontId::monospace(9.0),
                        Color32::from_rgb(36, 40, 48),
                    );

                    let plate_inner = Rect::from_min_max(
                        Pos2::new(plate_outer.left() + 8.0, plate_outer.top() + 22.0),
                        Pos2::new(plate_outer.right() - 8.0, plate_outer.bottom() - 8.0),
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
                            Pos2::new(plate_inner.left(), y0 + 1.0),
                            Vec2::new(plate_inner.width(), (band_h - 2.0).max(2.0)),
                        );
                        self.string_flash[s] = (self.string_flash[s] - 0.05).max(0.0);
                        let flash = self.string_flash[s];
                        let bg = if flash > 0.05 {
                            Color32::from_rgba_unmultiplied(255, 184, 77, (flash * 235.0) as u8)
                        } else {
                            Color32::from_rgb(138, 144, 154)
                        };
                        p.rect_filled(band_rect, 2.0, bg);
                        p.rect_stroke(
                            band_rect,
                            2.0,
                            Stroke::new(0.8, Color32::from_rgb(94, 100, 110)),
                            egui::StrokeKind::Inside,
                        );
                        let octave = (s / intervals.len()) as i32;
                        let deg = intervals[s % intervals.len()];
                        let note_midi = self.chord_root + octave * 12 + deg;
                        p.text(
                            Pos2::new(band_rect.left() + 8.0, band_rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            Self::note_name(note_midi),
                            egui::FontId::monospace(8.0),
                            if flash > 0.3 { Color32::BLACK } else { Color32::from_rgb(32, 36, 42) },
                        );
                    }
                }
                SynthUiLayout::Op1Keys => {
                    // === DISEÑO OP-1 (PARA OP-1 SYNTH) ===
                    {
                        ui.horizontal(|ui| {
                            if Self::te_button(ui, "OCT -", false, TE_ORANGE).clicked() {
                                self.synth_octave = (self.synth_octave - 1).clamp(2, 6);
                            }
                            ui.label(
                                egui::RichText::new(format!("OCT {}", self.synth_octave))
                                    .monospace()
                                    .size(10.0)
                                    .color(TE_AMBER),
                            );
                            if Self::te_button(ui, "OCT +", false, TE_ORANGE).clicked() {
                                self.synth_octave = (self.synth_octave + 1).clamp(2, 6);
                            }
                            let sustain_active = self.synth_sustain_latched || shift_down;
                            if Self::te_button(ui, "SUSTAIN", sustain_active, TE_MINT).clicked() {
                                self.synth_sustain_latched = !self.synth_sustain_latched;
                            }
                            if self.synth_engine.uses_modulation() {
                                ui.separator();
                                ui.label(egui::RichText::new("RESO").monospace().size(8.5).color(th.text_muted));
                                if ui.add(egui::Slider::new(&mut self.synth_reso, 0.0..=1.0).show_value(false)).changed() {
                                    let _ = self.cmd_tx.push(TransportCmd::SetSynthResonance(self.synth_reso));
                                }
                                ui.label(egui::RichText::new("LFO").monospace().size(8.5).color(th.text_muted));
                                if ui.add(egui::Slider::new(&mut self.synth_mod_depth, 0.0..=1.0).show_value(false)).changed() {
                                    let _ = self.cmd_tx.push(TransportCmd::SetSynthModDepth(self.synth_mod_depth));
                                }
                            }
                        });
                    }

                    ui.add_space(6.0);

                    let kb_rect = ui.available_rect_before_wrap();

                    p.rect_filled(kb_rect, 6.0, th.surface_alt);
                    p.rect_stroke(kb_rect, 6.0, Stroke::new(1.2, th.panel_border), egui::StrokeKind::Inside);

                    let white_keys: Vec<_> = chromatic_keys.iter().filter(|k| !k.3).collect();
                    let num_white = white_keys.len() as f32;
                    let cell_gap = 3.0;
                    let inner = kb_rect.shrink(5.0);
                    let top_row_h = inner.height() * 0.42;
                    let bot_row_h = inner.height() - top_row_h - cell_gap;
                    let col_w = (inner.width() - cell_gap * (num_white - 1.0)) / num_white;
                    let oct_shift = (self.synth_octave - 4) * 12;

                    let black_positions: [(usize, i32, &str); 7] = [
                        (0, 61, "W"),
                        (1, 63, "E"),
                        (3, 66, "T"),
                        (4, 68, "Y"),
                        (5, 70, "U"),
                        (7, 73, "O"),
                        (8, 75, "P"),
                    ];

                    for (white_idx, base_midi, hint) in black_positions {
                        let midi = (base_midi + oct_shift).clamp(24, 108);
                        let x_center = inner.left() + (white_idx as f32 + 1.0) * (col_w + cell_gap) - cell_gap * 0.5;
                        let cell_w = col_w * 0.94;
                        let cell_rect = Rect::from_min_size(
                            Pos2::new(x_center - cell_w * 0.5, inner.top()),
                            Vec2::new(cell_w, top_row_h),
                        );

                        let resp = ui.interact(
                            cell_rect,
                            ui.scope_id().with(("op1_b_key", base_midi)),
                            Sense::click_and_drag(),
                        );
                        if resp.is_pointer_button_down_on() {
                            next_poly_down[midi as usize] = true;
                        }

                        let is_selected = next_poly_down[midi as usize];

                        p.rect_filled(cell_rect, 4.0, th.panel);
                        p.rect_stroke(cell_rect, 4.0, Stroke::new(1.0, th.panel_border), egui::StrokeKind::Inside);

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
                            if is_selected { TE_ORANGE } else { Color32::from_rgb(24, 25, 29) },
                        );
                        p.circle_stroke(
                            btn_center,
                            btn_r,
                            Stroke::new(1.2, if is_selected { Color32::WHITE } else { Color32::from_gray(75) }),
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
                    for (idx, (_, base_midi, hint, _)) in white_keys.iter().enumerate() {
                        let midi = (*base_midi + oct_shift).clamp(24, 108);
                        let cell_x = inner.left() + idx as f32 * (col_w + cell_gap);
                        let cell_rect = Rect::from_min_size(Pos2::new(cell_x, bot_y), Vec2::new(col_w, bot_row_h));

                        let resp = ui.interact(
                            cell_rect,
                            ui.scope_id().with(("op1_w_key", *base_midi)),
                            Sense::click_and_drag(),
                        );
                        if resp.is_pointer_button_down_on() {
                            next_poly_down[midi as usize] = true;
                        }

                        let is_selected = next_poly_down[midi as usize];

                        p.rect_filled(
                            cell_rect,
                            4.0,
                            if is_selected { Color32::from_rgb(255, 210, 190) } else { th.panel },
                        );
                        p.rect_stroke(cell_rect, 4.0, Stroke::new(1.0, th.panel_border), egui::StrokeKind::Inside);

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
                            if is_selected { TE_ORANGE } else { Color32::from_rgb(245, 246, 248) },
                        );
                        p.rect_stroke(
                            pill_rect,
                            pill_radius,
                            Stroke::new(1.0, if is_selected { Color32::WHITE } else { Color32::from_rgb(185, 188, 195) }),
                            egui::StrokeKind::Inside,
                        );
                        p.text(
                            Pos2::new(pill_rect.center().x, pill_rect.center().y - 7.0),
                            egui::Align2::CENTER_CENTER,
                            Self::note_with_octave(midi),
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

                }

                SynthUiLayout::RealPiano => {
                    // === DISEÑO PIANO REAL + MODO ORCHID ===
                    ui.horizontal(|ui| {
                        if Self::te_button(ui, "OCT -", false, TE_CYAN).clicked() {
                            self.synth_octave = (self.synth_octave - 1).clamp(2, 6);
                        }
                        ui.label(
                            egui::RichText::new(format!("OCT {}", self.synth_octave))
                                .monospace()
                                .size(10.5)
                                .color(TE_AMBER),
                        );
                        if Self::te_button(ui, "OCT +", false, TE_CYAN).clicked() {
                            self.synth_octave = (self.synth_octave + 1).clamp(2, 6);
                        }
                        ui.add_space(6.0);
                        let sustain_active = self.synth_sustain_latched || shift_down;
                        if Self::te_button(ui, "SUSTAIN", sustain_active, TE_MINT).clicked() {
                            self.synth_sustain_latched = !self.synth_sustain_latched;
                        }
                        ui.add_space(6.0);
                        if Self::te_button(ui, "ORCHID", self.orchid.enabled, TE_ORANGE)
                            .on_hover_text("Toggle Orchid chord & performance engine")
                            .clicked()
                        {
                            self.release_all_synth_inputs();
                            self.orchid.enabled = !self.orchid.enabled;
                        }
                        if self.synth_engine.uses_modulation() {
                            ui.add_space(4.0);
                            if Self::te_button(ui, if self.synth_mono { "MONO" } else { "POLY" }, self.synth_mono, TE_AMBER)
                                .on_hover_text("Toggle Mono glide vs Poly chords")
                                .clicked()
                            {
                                self.synth_mono = !self.synth_mono;
                                let _ = self.cmd_tx.push(TransportCmd::SetSynthMono(self.synth_mono));
                            }
                        }
                    });
                    ui.add_space(5.0);
                    let area_rect = ui.available_rect_before_wrap();
                    if self.orchid.enabled {
                        orchid_mouse_root = self.draw_orchid_hardware_deck(ui, &p, area_rect);
                    } else {
                        let _ = self.draw_real_piano_keybed(
                            ui,
                            &p,
                            area_rect,
                            TE_CYAN,
                            &mut next_poly_down,
                            false,
                            None,
                            None,
                        );
                    }
                }

                SynthUiLayout::ModularSynth => {
                    // === ANALOG MODULAR RACK + ORCHID MODE ===
                    ui.horizontal(|ui| {
                        if Self::te_button(ui, "MODULAR", !self.orchid.enabled, TE_VIOLET).clicked() {
                            if self.orchid.enabled {
                                self.release_all_synth_inputs();
                                self.orchid.enabled = false;
                            }
                        }
                        if Self::te_button(ui, "ORCHID", self.orchid.enabled, TE_ORANGE)
                            .on_hover_text("Toggle Orchid chord & performance engine")
                            .clicked()
                        {
                            if !self.orchid.enabled {
                                self.release_all_synth_inputs();
                                self.orchid.enabled = true;
                            }
                        }
                        ui.add_space(6.0);
                        if Self::te_button(ui, "OCT -", false, TE_CYAN).clicked() {
                            self.synth_octave = (self.synth_octave - 1).clamp(2, 6);
                        }
                        ui.label(
                            egui::RichText::new(format!("OCT {}", self.synth_octave))
                                .monospace()
                                .size(9.5)
                                .color(TE_AMBER),
                        );
                        if Self::te_button(ui, "OCT +", false, TE_CYAN).clicked() {
                            self.synth_octave = (self.synth_octave + 1).clamp(2, 6);
                        }
                        let sustain_active = self.synth_sustain_latched || shift_down;
                        if Self::te_button(ui, "SUSTAIN", sustain_active, TE_MINT).clicked() {
                            self.synth_sustain_latched = !self.synth_sustain_latched;
                        }
                    });
                    ui.add_space(4.0);
                    let rack_rect = ui.available_rect_before_wrap();
                    let mod_h = (rack_rect.height() * 0.45)
                        .min((rack_rect.height() - 48.0).max(40.0))
                        .clamp(40.0, 122.0);
                    let mod_rect = Rect::from_min_size(rack_rect.min, Vec2::new(rack_rect.width(), mod_h));
                    let kb_rect = Rect::from_min_max(
                        Pos2::new(rack_rect.left(), mod_rect.bottom() + 6.0),
                        rack_rect.max,
                    );

                    if self.orchid.enabled {
                        orchid_mouse_root = self.draw_orchid_hardware_deck(ui, &p, rack_rect);
                    } else {
                    // Panel modular con laterales de nogal (wood cheeks)
                    let cheek_w = 10.0;
                    p.rect_filled(mod_rect, 5.0, Color32::from_rgb(20, 22, 28));
                    p.rect_filled(
                        Rect::from_min_size(mod_rect.min, Vec2::new(cheek_w, mod_rect.height())),
                        3.0,
                        Color32::from_rgb(92, 54, 32),
                    );
                    p.rect_filled(
                        Rect::from_min_size(
                            Pos2::new(mod_rect.right() - cheek_w, mod_rect.top()),
                            Vec2::new(cheek_w, mod_rect.height()),
                        ),
                        3.0,
                        Color32::from_rgb(92, 54, 32),
                    );
                    p.rect_stroke(mod_rect, 5.0, Stroke::new(1.2, Color32::from_gray(55)), egui::StrokeKind::Inside);

                    let mod_inner = Rect::from_min_max(
                        Pos2::new(mod_rect.left() + cheek_w + 6.0, mod_rect.top() + 5.0),
                        Pos2::new(mod_rect.right() - cheek_w - 6.0, mod_rect.bottom() - 5.0),
                    );

                    let mod_box = egui::Frame::new()
                        .fill(Color32::from_rgb(28, 31, 38))
                        .stroke(Stroke::new(1.0, Color32::from_gray(52)))
                        .corner_radius(4.0)
                        .inner_margin(egui::Margin::symmetric(6, 4));
                    let knob_sz = (mod_inner.height() * 0.36).clamp(24.0, 32.0);

                    ui.scope_builder(egui::UiBuilder::new().max_rect(mod_inner), |ui| {
                        ui.columns(3, |cols| {
                            // MÓDULO 1: OSCILADOR & VOICING
                            cols[0].allocate_ui(Vec2::new(cols[0].available_width(), mod_inner.height()), |ui| {
                                mod_box.show(ui, |ui| {
                                    ui.set_min_height(mod_inner.height() - 8.0);
                                    ui.horizontal(|ui| {
                                        ui.label(egui::RichText::new("OSC").monospace().size(8.5).color(TE_AMBER));
                                        for w in [SynthWave::Mix, SynthWave::Saw, SynthWave::Pulse, SynthWave::Tri] {
                                            if Self::te_button(ui, w.label(), self.synth_wave == w, TE_AMBER).clicked() {
                                                self.synth_wave = w;
                                                let _ = self.cmd_tx.push(TransportCmd::SetSynthWave(w));
                                            }
                                        }
                                    });
                                    ui.horizontal(|ui| {
                                        if Self::modular_knob(ui, "SUB", &mut self.synth_sub, 0.35, TE_AMBER, knob_sz) {
                                            let _ = self.cmd_tx.push(TransportCmd::SetSynthSub(self.synth_sub));
                                        }
                                        if Self::modular_knob(ui, "GLIDE", &mut self.synth_glide, 0.0, TE_CYAN, knob_sz) {
                                            let _ = self.cmd_tx.push(TransportCmd::SetSynthGlide(self.synth_glide));
                                        }
                                        ui.vertical(|ui| {
                                            ui.horizontal(|ui| {
                                                if Self::te_button(ui, if self.synth_mono { "MONO" } else { "POLY" }, self.synth_mono, TE_ORANGE).clicked() {
                                                    self.synth_mono = !self.synth_mono;
                                                    let _ = self.cmd_tx.push(TransportCmd::SetSynthMono(self.synth_mono));
                                                }
                                                let iv_lbl = match self.synth_osc2_interval {
                                                    7 => "+5TH",
                                                    12 => "+OCT",
                                                    -12 => "-OCT",
                                                    _ => "UNI",
                                                };
                                                if Self::te_button(ui, iv_lbl, self.synth_osc2_interval != 0, TE_AMBER)
                                                    .on_hover_text("OSC 2 Interval (UNI / +5TH / +OCT / -OCT)")
                                                    .clicked()
                                                {
                                                    self.synth_osc2_interval = match self.synth_osc2_interval {
                                                        0 => 7,
                                                        7 => 12,
                                                        12 => -12,
                                                        _ => 0,
                                                    };
                                                    let _ = self.cmd_tx.push(TransportCmd::SetSynthOsc2Interval(self.synth_osc2_interval));
                                                }
                                            });
                                            ui.horizontal(|ui| {
                                                if Self::te_button(ui, "-", false, TE_CYAN).clicked() {
                                                    self.synth_octave = (self.synth_octave - 1).clamp(2, 6);
                                                }
                                                ui.label(egui::RichText::new(format!("O{}", self.synth_octave)).monospace().size(8.5).color(Color32::WHITE));
                                                if Self::te_button(ui, "+", false, TE_CYAN).clicked() {
                                                    self.synth_octave = (self.synth_octave + 1).clamp(2, 6);
                                                }
                                            });
                                        });
                                    });
                                });
                            });

                            // MODULE 2: FILTER (VCF) & DRIVE
                            cols[1].allocate_ui(Vec2::new(cols[1].available_width(), mod_inner.height()), |ui| {
                                mod_box.show(ui, |ui| {
                                    ui.set_min_height(mod_inner.height() - 8.0);
                                    ui.horizontal(|ui| {
                                        ui.label(egui::RichText::new("VCF").monospace().size(8.5).color(TE_ORANGE));
                                        let slope_lbl = if self.synth_filter_24db { "24dB" } else { "12dB" };
                                        if Self::te_button(ui, slope_lbl, self.synth_filter_24db, TE_ORANGE)
                                            .on_hover_text("Filter Slope: 24dB/oct Moog Ladder vs 12dB/oct 2-Pole")
                                            .clicked()
                                        {
                                            self.synth_filter_24db = !self.synth_filter_24db;
                                            let _ = self.cmd_tx.push(TransportCmd::SetSynthFilter24db(self.synth_filter_24db));
                                        }
                                        let sustain_active = self.synth_sustain_latched || shift_down;
                                        if Self::te_button(ui, "SUS", sustain_active, TE_MINT).clicked() {
                                            self.synth_sustain_latched = !self.synth_sustain_latched;
                                        }
                                    });
                                    ui.horizontal(|ui| {
                                        if Self::modular_knob(ui, "RESO", &mut self.synth_reso, 0.28, TE_ORANGE, knob_sz) {
                                            let _ = self.cmd_tx.push(TransportCmd::SetSynthResonance(self.synth_reso));
                                        }
                                        if Self::modular_knob(ui, "ENV", &mut self.synth_filter_env, 0.35, TE_ORANGE, knob_sz) {
                                            let _ = self.cmd_tx.push(TransportCmd::SetSynthFilterEnv(self.synth_filter_env));
                                        }
                                        if Self::modular_knob(ui, "DRV", &mut self.synth_drive, 0.25, TE_ORANGE, knob_sz) {
                                            let _ = self.cmd_tx.push(TransportCmd::SetSynthDrive(self.synth_drive));
                                        }
                                        if Self::modular_knob(ui, "NOISE", &mut self.synth_noise, 0.0, TE_CYAN, knob_sz) {
                                            let _ = self.cmd_tx.push(TransportCmd::SetSynthNoise(self.synth_noise));
                                        }
                                    });
                                });
                            });

                            // MÓDULO 3: LFO MODULATION & ENVELOPE
                            cols[2].allocate_ui(Vec2::new(cols[2].available_width(), mod_inner.height()), |ui| {
                                mod_box.show(ui, |ui| {
                                    ui.set_min_height(mod_inner.height() - 8.0);
                                    ui.horizontal(|ui| {
                                        ui.label(egui::RichText::new("LFO").monospace().size(8.5).color(TE_VIOLET));
                                        for tgt in [LfoTarget::Filter, LfoTarget::Pitch, LfoTarget::Pwm] {
                                            if Self::te_button(ui, tgt.label(), self.synth_lfo_target == tgt, TE_VIOLET).clicked() {
                                                self.synth_lfo_target = tgt;
                                                let _ = self.cmd_tx.push(TransportCmd::SetSynthLfoTarget(tgt));
                                            }
                                        }
                                    });
                                    ui.horizontal(|ui| {
                                        if Self::modular_knob(ui, "RATE", &mut self.synth_mod_rate, 0.35, TE_VIOLET, knob_sz) {
                                            let _ = self.cmd_tx.push(TransportCmd::SetSynthModRate(self.synth_mod_rate));
                                        }
                                        if Self::modular_knob(ui, "AMT", &mut self.synth_mod_depth, 0.25, TE_VIOLET, knob_sz) {
                                            let _ = self.cmd_tx.push(TransportCmd::SetSynthModDepth(self.synth_mod_depth));
                                        }
                                        if Self::modular_knob(ui, "ATK", &mut self.synth_attack, 0.12, TE_MINT, knob_sz) {
                                            let _ = self.cmd_tx.push(TransportCmd::SetSynthAttack(self.synth_attack));
                                        }
                                    });
                                });
                            });
                        });
                    });

                    let _ = self.draw_real_piano_keybed(
                        ui,
                        &p,
                        kb_rect,
                        TE_VIOLET,
                        &mut next_poly_down,
                        false,
                        None,
                        None,
                    );
                    }
                }
            }
        });

        if self.show_synth_instruments_modal {
            let mut close_req = false;
            let mut chosen: Option<SynthEngine> = None;
            let mut chosen_preset: Option<(SynthEngine, usize)> = None;
            let total = SynthEngine::ALL.len();

            if !ui.ctx().egui_wants_keyboard_input() && self.synth_search_query.trim().is_empty() {
                ui.ctx().input(|i| {
                    if i.key_pressed(egui::Key::ArrowLeft) {
                        self.synth_carousel_idx = (self.synth_carousel_idx + total - 1) % total;
                    }
                    if i.key_pressed(egui::Key::ArrowRight) {
                        self.synth_carousel_idx = (self.synth_carousel_idx + 1) % total;
                    }
                    if i.key_pressed(egui::Key::Enter) {
                        chosen = Some(SynthEngine::ALL[self.synth_carousel_idx % total]);
                    }
                });
            }
            if ui.ctx().input(|i| i.key_pressed(egui::Key::Escape)) {
                close_req = true;
            }

            Self::show_styled_modal(
                ui.ctx(),
                self.theme_mode,
                "synth_instruments_modal",
                "SELECT INSTRUMENT & PRESETS",
                TE_CYAN,
                720.0,
                Some(&mut close_req),
                |ui| {
                    let cat_color_for = |cat: SynthCategory| -> Color32 {
                        match cat {
                            SynthCategory::Op1 => TE_ORANGE,
                            SynthCategory::Modular => TE_VIOLET,
                            SynthCategory::Keyboards => TE_CYAN,
                            SynthCategory::Cumbia => TE_MINT,
                        }
                    };

                    // Global Instrument & Preset Search Bar
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("SEARCH:").monospace().size(10.0).color(TE_CYAN));
                        ui.add(
                            egui::TextEdit::singleline(&mut self.synth_search_query)
                                .hint_text("Search...")
                                .desired_width((ui.available_width() - 48.0).max(180.0)),
                        );
                        if !self.synth_search_query.is_empty() {
                            if Self::te_button(ui, "X", false, TE_ORANGE).clicked() {
                                self.synth_search_query.clear();
                            }
                        }
                    });
                    ui.add_space(8.0);

                    let q = self.synth_search_query.trim().to_lowercase();
                    if !q.is_empty() {
                        let mut matches: Vec<(SynthEngine, usize, &'static str)> = Vec::new();
                        for eng in SynthEngine::ALL {
                            let eng_match = eng.label().to_lowercase().contains(&q)
                                || eng.subtitle().to_lowercase().contains(&q);
                            for (pi, pr) in eng.presets().iter().enumerate() {
                                if eng_match || pr.name.to_lowercase().contains(&q) {
                                    matches.push((eng, pi, pr.name));
                                }
                            }
                        }
                        ui.label(
                            egui::RichText::new(format!("{} MATCHING PRESETS", matches.len()))
                                .monospace()
                                .size(9.5)
                                .color(th.text_muted),
                        );
                        ui.add_space(4.0);
                        egui::ScrollArea::vertical()
                            .id_salt("synth_search_results_scroll")
                            .max_height(250.0)
                            .show(ui, |ui| {
                                if matches.is_empty() {
                                    ui.label(
                                        egui::RichText::new("NO RESULTS")
                                            .monospace()
                                            .size(10.5)
                                            .color(th.text_muted),
                                    );
                                } else {
                                    for (eng, pi, pname) in matches {
                                        let col = cat_color_for(eng.category());
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                egui::RichText::new(format!("[{}]", eng.label()))
                                                    .monospace()
                                                    .size(9.5)
                                                    .color(col),
                                            );
                                            if ui
                                                .selectable_label(
                                                    self.synth_engine == eng
                                                        && self.synth_preset_bank[eng as usize] as usize == pi,
                                                    egui::RichText::new(pname).monospace().size(10.5),
                                                )
                                                .clicked()
                                            {
                                                chosen_preset = Some((eng, pi));
                                            }
                                        });
                                    }
                                }
                            });
                        return;
                    }

                    let cur_idx = self.synth_carousel_idx % total;
                    let prev_idx = (cur_idx + total - 1) % total;
                    let next_idx = (cur_idx + 1) % total;

                    let (car_rect, car_resp) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), 248.0),
                        Sense::drag(),
                    );
                    if car_resp.dragged() {
                        self.synth_carousel_drag_px += car_resp.drag_delta().x;
                        if self.synth_carousel_drag_px <= -55.0 {
                            self.synth_carousel_idx = (self.synth_carousel_idx + 1) % total;
                            self.synth_carousel_drag_px = 0.0;
                        } else if self.synth_carousel_drag_px >= 55.0 {
                            self.synth_carousel_idx = (self.synth_carousel_idx + total - 1) % total;
                            self.synth_carousel_drag_px = 0.0;
                        }
                    } else if car_resp.drag_stopped() {
                        self.synth_carousel_drag_px = 0.0;
                    }

                    let cp = ui.painter_at(car_rect);
                    let arrow_w = 38.0;
                    let left_arrow_r = Rect::from_min_size(
                        Pos2::new(car_rect.left() + 4.0, car_rect.center().y - 36.0),
                        Vec2::new(arrow_w, 72.0),
                    );
                    let right_arrow_r = Rect::from_min_size(
                        Pos2::new(car_rect.right() - arrow_w - 4.0, car_rect.center().y - 36.0),
                        Vec2::new(arrow_w, 72.0),
                    );

                    // Left / Right side peeking cards (responsive so arrows never overlap)
                    let hero_w = (car_rect.width() * 0.44).clamp(220.0, 290.0);
                    let hero_h = 228.0;
                    let side_w = ((car_rect.width() - arrow_w * 2.0 - hero_w - 36.0) * 0.5).clamp(84.0, 122.0);
                    let side_h = 178.0;

                    let draw_side_card = |idx: usize, card_r: Rect| {
                        let eng = SynthEngine::ALL[idx];
                        let cat_col = cat_color_for(eng.category());
                        let resp = ui.interact(card_r, ui.scope_id().with(("car_side", idx)), Sense::click());
                        cp.rect_filled(card_r, 8.0, th.surface_alt);
                        cp.rect_stroke(
                            card_r,
                            8.0,
                            Stroke::new(1.0, if resp.hovered() { cat_col } else { th.panel_border }),
                            egui::StrokeKind::Inside,
                        );
                        let icon_r = Rect::from_center_size(
                            Pos2::new(card_r.center().x, card_r.center().y - 16.0),
                            Vec2::new(92.0, 56.0),
                        );
                        Self::draw_synth_preview_icon(&cp, icon_r, eng.preview_style(), cat_col);
                        cp.text(
                            Pos2::new(card_r.center().x, card_r.bottom() - 28.0),
                            egui::Align2::CENTER_CENTER,
                            eng.label(),
                            egui::FontId::monospace(9.0),
                            th.text_muted,
                        );
                        resp.clicked()
                    };

                    let left_card_r = Rect::from_center_size(
                        Pos2::new(car_rect.center().x - hero_w * 0.5 - side_w * 0.5 - 12.0, car_rect.center().y),
                        Vec2::new(side_w, side_h),
                    );
                    let right_card_r = Rect::from_center_size(
                        Pos2::new(car_rect.center().x + hero_w * 0.5 + side_w * 0.5 + 12.0, car_rect.center().y),
                        Vec2::new(side_w, side_h),
                    );
                    if draw_side_card(prev_idx, left_card_r) {
                        self.synth_carousel_idx = prev_idx;
                    }
                    if draw_side_card(next_idx, right_card_r) {
                        self.synth_carousel_idx = next_idx;
                    }

                    // Center Hero Card
                    let hero_eng = SynthEngine::ALL[cur_idx];
                    let hero_cat = hero_eng.category();
                    let hero_col = cat_color_for(hero_cat);
                    let hero_r = Rect::from_center_size(car_rect.center(), Vec2::new(hero_w, hero_h));
                    let hero_resp = ui.interact(hero_r, ui.scope_id().with("car_hero"), Sense::click());
                    let is_active = self.synth_engine == hero_eng;

                    cp.rect_filled(hero_r, 10.0, th.panel);
                    cp.rect_stroke(
                        hero_r,
                        10.0,
                        Stroke::new(2.2, if hero_resp.hovered() || is_active { hero_col } else { th.panel_border }),
                        egui::StrokeKind::Inside,
                    );
                    cp.text(
                        Pos2::new(hero_r.center().x, hero_r.top() + 18.0),
                        egui::Align2::CENTER_CENTER,
                        hero_cat.label(),
                        egui::FontId::monospace(9.0),
                        hero_col,
                    );
                    let hero_icon_r = Rect::from_center_size(
                        Pos2::new(hero_r.center().x, hero_r.center().y - 12.0),
                        Vec2::new(196.0, 108.0),
                    );
                    Self::draw_synth_preview_icon(&cp, hero_icon_r, hero_eng.preview_style(), hero_col);
                    cp.text(
                        Pos2::new(hero_r.center().x, hero_r.bottom() - 42.0),
                        egui::Align2::CENTER_CENTER,
                        hero_eng.label(),
                        egui::FontId::monospace(14.0),
                        th.text_primary,
                    );
                    cp.text(
                        Pos2::new(hero_r.center().x, hero_r.bottom() - 22.0),
                        egui::Align2::CENTER_CENTER,
                        hero_eng.subtitle(),
                        egui::FontId::monospace(8.5),
                        th.text_muted,
                    );
                    if hero_resp.clicked() {
                        chosen = Some(hero_eng);
                    }

                    // Big < and > Arrow Buttons
                    let l_resp = ui.interact(left_arrow_r, ui.scope_id().with("car_prev"), Sense::click());
                    cp.rect_filled(left_arrow_r, 6.0, if l_resp.hovered() { th.surface_alt } else { th.modal_hdr });
                    cp.rect_stroke(left_arrow_r, 6.0, Stroke::new(1.2, if l_resp.hovered() { TE_CYAN } else { th.panel_border }), egui::StrokeKind::Inside);
                    cp.text(left_arrow_r.center(), egui::Align2::CENTER_CENTER, "<", egui::FontId::monospace(20.0), th.text_primary);
                    if l_resp.clicked() {
                        self.synth_carousel_idx = prev_idx;
                    }

                    let r_resp = ui.interact(right_arrow_r, ui.scope_id().with("car_next"), Sense::click());
                    cp.rect_filled(right_arrow_r, 6.0, if r_resp.hovered() { th.surface_alt } else { th.modal_hdr });
                    cp.rect_stroke(right_arrow_r, 6.0, Stroke::new(1.2, if r_resp.hovered() { TE_CYAN } else { th.panel_border }), egui::StrokeKind::Inside);
                    cp.text(right_arrow_r.center(), egui::Align2::CENTER_CENTER, ">", egui::FontId::monospace(20.0), th.text_primary);
                    if r_resp.clicked() {
                        self.synth_carousel_idx = next_idx;
                    }

                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        for (idx, &eng) in SynthEngine::ALL.iter().enumerate() {
                            let sel = idx == cur_idx;
                            let col = cat_color_for(eng.category());
                            let (dot_r, d_resp) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::click());
                            ui.painter().circle_filled(
                                dot_r.center(),
                                if sel { 5.0 } else { 3.2 },
                                if sel { col } else { th.panel_border },
                            );
                            if d_resp.clicked() {
                                self.synth_carousel_idx = idx;
                            }
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if Self::te_button(ui, "SELECT INSTRUMENT", true, hero_col).clicked() {
                                chosen = Some(hero_eng);
                            }
                        });
                    });
                },
            );
            if let Some((eng, pi)) = chosen_preset {
                let presets = eng.presets();
                let safe_pi = pi.min(presets.len().saturating_sub(1));
                let pr_params = presets[safe_pi].params;
                let eidx = eng as usize;
                self.synth_engine = eng;
                self.synth_preset_bank[eidx] = safe_pi as u8;
                self.synth_params_bank[eidx] = pr_params;
                self.synth_baseline_bank[eidx] = pr_params;
                self.load_synth_ui_from_bank(eng);
                let target_t = self.synth_ui_track.min(crate::types::MAX_TRACKS - 1);
                self.track_synth_engine[target_t] = eng;
                self.track_synth_preset[target_t] = safe_pi as u8;
                self.track_synth_params[target_t] = pr_params;
                let _ = self.cmd_tx.push(TransportCmd::SetTrackSynth {
                    track: target_t,
                    engine: eng,
                    preset_idx: safe_pi as u8,
                    params: pr_params,
                });
                self.set_banner(format!("{}: {}", eng.label(), presets[safe_pi].name));
                self.synth_search_query.clear();
                self.show_synth_instruments_modal = false;
            }
            if let Some(eng) = chosen {
                if self.synth_engine != eng {
                    if self.is_current_synth_dirty() {
                        self.pending_synth_switch = Some(eng);
                    } else {
                        self.switch_synth_engine_now(eng);
                    }
                }
                self.show_synth_instruments_modal = false;
            }
            if close_req {
                self.show_synth_instruments_modal = false;
            }
        }

        if let Some(target_eng) = self.pending_synth_switch {
            let mut close_req = false;
            let mut action: Option<u8> = None;
            Self::show_styled_modal(
                ui.ctx(),
                self.theme_mode,
                "synth_dirty_switch_modal",
                "UNSAVED INSTRUMENT CHANGES",
                TE_AMBER,
                410.0,
                Some(&mut close_req),
                |ui| {
                    ui.label(
                        egui::RichText::new(format!(
                            "You modified parameters in {}. Save changes before switching to {}?",
                            self.synth_engine.label(),
                            target_eng.label()
                        ))
                        .monospace()
                        .size(10.5)
                        .color(th.text_primary),
                    );
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if Self::te_button(ui, "SAVE & SWITCH", true, TE_MINT).clicked() {
                            action = Some(1);
                        }
                        if Self::te_button(ui, "DISCARD", false, TE_ORANGE).clicked() {
                            action = Some(2);
                        }
                        if Self::te_button(ui, "CANCEL", false, Color32::GRAY).clicked() {
                            action = Some(0);
                        }
                    });
                },
            );
            match action {
                Some(1) => {
                    let cur = self.synth_engine;
                    let idx = cur as usize;
                    let p = self.current_ui_synth_params();
                    self.synth_params_bank[idx] = p;
                    self.synth_baseline_bank[idx] = p;
                    let _ = self.cmd_tx.push(TransportCmd::SetSynthParams {
                        engine: cur,
                        preset_idx: self.synth_preset_bank[idx],
                        params: p,
                    });
                    self.switch_synth_engine_now(target_eng);
                    self.pending_synth_switch = None;
                }
                Some(2) => {
                    let cur = self.synth_engine;
                    let idx = cur as usize;
                    let base = self.synth_baseline_bank[idx];
                    self.synth_params_bank[idx] = base;
                    self.load_synth_ui_from_bank(cur);
                    let _ = self.cmd_tx.push(TransportCmd::SetSynthParams {
                        engine: cur,
                        preset_idx: self.synth_preset_bank[idx],
                        params: base,
                    });
                    self.switch_synth_engine_now(target_eng);
                    self.pending_synth_switch = None;
                }
                Some(0) => {
                    self.pending_synth_switch = None;
                }
                _ => {}
            }
            if close_req {
                self.pending_synth_switch = None;
            }
        }

        if is_omni_strum {
            let held_now = any_kb_held || mouse_omni_held;
            if held_now != self.chord_held_ui || held_now || quality_changed_by_arrow {
                self.chord_held_ui = held_now;
                let _ = self.cmd_tx.push(TransportCmd::SetChord {
                    root_midi: self.chord_root,
                    quality: self.chord_quality,
                    held: held_now,
                });
            }
        } else if orchid_active {
            // In Orchid mode Shift cycles performance modes; Sustain is controlled via SUSTAIN button
            let sustain_now = self.synth_sustain_latched;
            if sustain_now != self.synth_sustain {
                self.synth_sustain = sustain_now;
                let _ = self.cmd_tx.push(TransportCmd::SetSynthSustain(sustain_now));
            }
            if self.orchid.has_chord_active() {
                let pressed_root = orchid_mouse_root.or(orchid_kb_root);
                let (ons, offs) = self.orchid.update(pressed_root, self.telemetry.bpm);
                for m in offs {
                    if (0..128).contains(&m) {
                        self.poly_notes_down[m as usize] = false;
                    }
                    let _ = self.cmd_tx.push(TransportCmd::SynthNoteOff(m));
                }
                for m in ons {
                    if (0..128).contains(&m) {
                        self.poly_notes_down[m as usize] = true;
                    }
                    let _ = self.cmd_tx.push(TransportCmd::SynthNoteOn(m));
                }
            } else {
                // No chord buttons held/locked -> free polyphonic note-by-note play on the 13-key Orchid keyboard!
                if self.orchid.active_root.is_some()
                    || !self.orchid.sounding_notes.is_empty()
                    || self.orchid.bass_note.is_some()
                {
                    let mut offs = Vec::new();
                    self.orchid.release_all(&mut offs);
                    for m in offs {
                        if (0..128).contains(&m) {
                            self.poly_notes_down[m as usize] = false;
                        }
                        let _ = self.cmd_tx.push(TransportCmd::SynthNoteOff(m));
                    }
                }
                if let Some(m) = orchid_mouse_root {
                    if (0..128).contains(&m) {
                        next_poly_down[m as usize] = true;
                    }
                }
                for m in 0..128usize {
                    if next_poly_down[m] != self.poly_notes_down[m] {
                        self.poly_notes_down[m] = next_poly_down[m];
                        if next_poly_down[m] {
                            let _ = self.cmd_tx.push(TransportCmd::SynthNoteOn(m as i32));
                        } else {
                            let _ = self.cmd_tx.push(TransportCmd::SynthNoteOff(m as i32));
                        }
                    }
                }
            }
        } else {
            let sustain_now = self.synth_sustain_latched || shift_down;
            if sustain_now != self.synth_sustain {
                self.synth_sustain = sustain_now;
                let _ = self.cmd_tx.push(TransportCmd::SetSynthSustain(sustain_now));
            }
            for m in 0..128usize {
                if next_poly_down[m] != self.poly_notes_down[m] {
                    self.poly_notes_down[m] = next_poly_down[m];
                    if next_poly_down[m] {
                        let _ = self.cmd_tx.push(TransportCmd::SynthNoteOn(m as i32));
                    } else {
                        let _ = self.cmd_tx.push(TransportCmd::SynthNoteOff(m as i32));
                    }
                }
            }
        }
    }
}
