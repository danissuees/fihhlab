use crate::drums::{DrumClip, DRUM_BANKS};
use crate::presets::{AmpModel, CabModel, PedalSlot, TrackRole, AMP_PRESETS, VOCAL_PRESETS};
use crate::types::{
    eval_automation_lane, AutoPoint, DelayDiv, MasterAutoParam, ReverbType, TrackAutoParam, TransportCmd,
    MAX_SAMPLES, MAX_TRACKS, MIDI_STEPS_PER_BAR, PEAK_BUCKET_SIZE, TOTAL_BUCKETS, WAVEFORM_BINS,
};
use crate::ui::{
    AutoTarget, FihhlabApp, ScreenTab, UiThemeMode, TE_AMBER, TE_CORAL, TE_CYAN, TE_MINT,
    TE_ORANGE, TE_VIOLET, TRACK_COLORS,
};
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Shape, Stroke, Vec2};
use std::f32::consts::PI;

const SLOT_SHORT: [&str; DRUM_BANKS] = ["PAT A", "PAT B", "PAT C", "PAT D"];
const SLOT_BADGE_COLORS: [Color32; DRUM_BANKS] = [TE_CYAN, TE_AMBER, TE_MINT, TE_CORAL];

// (nombre, división, mix, feedback)
const DELAY_PRESETS: [(&str, DelayDiv, f32, f32); 20] = [
    ("01 SLAPBACK", DelayDiv::Sixteenth, 0.30, 0.12),
    ("02 TAPE ECHO", DelayDiv::Eighth, 0.35, 0.42),
    ("03 DOTTED DUB", DelayDiv::DottedEighth, 0.42, 0.55),
    ("04 QUARTER PULSE", DelayDiv::Quarter, 0.32, 0.38),
    ("05 PING SPREAD", DelayDiv::Eighth, 0.48, 0.62),
    ("06 MICRO PING", DelayDiv::ThirtySecond, 0.28, 0.25),
    ("07 AMBIENT TRAIL", DelayDiv::Quarter, 0.52, 0.72),
    ("08 LO-FI WASH", DelayDiv::Eighth, 0.40, 0.58),
    ("09 SYNC STUTTER", DelayDiv::Sixteenth, 0.45, 0.65),
    ("10 DEEP CAVERN", DelayDiv::DottedEighth, 0.55, 0.78),
    ("11 GUITAR LEAD", DelayDiv::Eighth, 0.26, 0.34),
    ("12 VOCAL DOUBLE", DelayDiv::Sixteenth, 0.22, 0.10),
    ("13 REGGAE SKANK", DelayDiv::DottedEighth, 0.46, 0.66),
    ("14 SPACE DRIFT", DelayDiv::Quarter, 0.58, 0.80),
    ("15 CRISP TICK", DelayDiv::ThirtySecond, 0.24, 0.20),
    ("16 WARM REPEAT", DelayDiv::Eighth, 0.36, 0.48),
    ("17 GLITCH TAP", DelayDiv::Sixteenth, 0.50, 0.70),
    ("18 SLOW SWELL", DelayDiv::Quarter, 0.44, 0.64),
    ("19 TIGHT BOUNCE", DelayDiv::Sixteenth, 0.32, 0.36),
    ("20 INFINITE TAIL", DelayDiv::DottedEighth, 0.60, 0.85),
];

// (nombre, tipo, decay, damp, mix)
const REVERB_PRESETS: [(&str, ReverbType, f32, f32, f32); 20] = [
    ("01 TIGHT ROOM", ReverbType::Room, 0.48, 0.55, 0.22),
    ("02 BRIGHT PLATE", ReverbType::Plate, 0.78, 0.14, 0.30),
    ("03 WARM HALL", ReverbType::Hall, 0.88, 0.32, 0.36),
    ("04 DEEP CAVERN", ReverbType::Cavern, 0.95, 0.22, 0.48),
    ("05 SNARE SNAP", ReverbType::Room, 0.42, 0.30, 0.28),
    ("06 VOCAL GLOSS", ReverbType::Plate, 0.72, 0.20, 0.26),
    ("07 CATHEDRAL", ReverbType::Hall, 0.94, 0.18, 0.52),
    ("08 DUSTY BUNKER", ReverbType::Cavern, 0.86, 0.68, 0.38),
    ("09 GUITAR SHIM", ReverbType::Plate, 0.85, 0.10, 0.34),
    ("10 DRY BOOTH", ReverbType::Room, 0.32, 0.70, 0.15),
    ("11 DREAM CLOUD", ReverbType::Hall, 0.92, 0.15, 0.50),
    ("12 ABYSSAL ECHO", ReverbType::Cavern, 0.97, 0.12, 0.60),
    ("13 WOODEN BOX", ReverbType::Room, 0.56, 0.48, 0.25),
    ("14 SILVER SHEET", ReverbType::Plate, 0.80, 0.12, 0.32),
    ("15 CONCERT STAGE", ReverbType::Hall, 0.84, 0.38, 0.30),
    ("16 SUBTERRANEAN", ReverbType::Cavern, 0.93, 0.42, 0.45),
    ("17 LO-FI CLOSET", ReverbType::Room, 0.52, 0.75, 0.30),
    ("18 GLASS CHAMBER", ReverbType::Plate, 0.89, 0.08, 0.38),
    ("19 ORCHESTRA", ReverbType::Hall, 0.90, 0.28, 0.42),
    ("20 ENDLESS VOID", ReverbType::Cavern, 0.97, 0.05, 0.65),
];

// (nombre, rate, depth, mix)
const CHORUS_PRESETS: [(&str, f32, f32, f32); 20] = [
    ("01 SUBTLE WIDE", 0.70, 0.25, 0.25),
    ("02 CLASSIC 80S", 1.40, 0.48, 0.38),
    ("03 DEEP SWIRL", 0.45, 0.72, 0.45),
    ("04 FAST VIBRATO", 4.50, 0.55, 0.40),
    ("05 CLEAN SHIMMER", 1.10, 0.35, 0.28),
    ("06 TAPE WARBLE", 0.85, 0.62, 0.42),
    ("07 GUITAR ENSEMBLE", 1.80, 0.44, 0.36),
    ("08 SLOW PHASE", 0.25, 0.80, 0.48),
    ("09 RADIO DETUNE", 2.20, 0.30, 0.32),
    ("10 LUSH PAD", 0.60, 0.65, 0.50),
    ("11 ROTARY SLOW", 1.20, 0.75, 0.44),
    ("12 ROTARY FAST", 5.20, 0.60, 0.42),
    ("13 GENTLE BREATH", 0.50, 0.20, 0.20),
    ("14 STEREO DOUBLER", 1.60, 0.38, 0.34),
    ("15 SEASICK WAVE", 0.90, 0.88, 0.52),
    ("16 TREBLE SPARK", 2.80, 0.32, 0.28),
    ("17 BASS THICKEN", 0.65, 0.40, 0.30),
    ("18 CRYSTAL LOOP", 1.90, 0.52, 0.40),
    ("19 RETRO SYNTH", 1.30, 0.58, 0.46),
    ("20 MAX MODULATION", 5.80, 0.95, 0.60),
];

// (nombre, crush, mix)
const CHIP_PRESETS: [(&str, f32, f32); 20] = [
    ("01 GAMEBOY 8-BIT", 0.55, 0.80),
    ("02 NES PULSE", 0.42, 0.72),
    ("03 SNES SAMPLE", 0.28, 0.60),
    ("04 AMIGA MOD", 0.35, 0.68),
    ("05 CRT TELETEXT", 0.72, 0.85),
    ("06 BROKEN RADIO", 0.64, 0.76),
    ("07 BITCRUNCH LITE", 0.18, 0.45),
    ("08 HEAVY DESTROY", 0.92, 0.95),
    ("09 CASSETTE CRACK", 0.48, 0.55),
    ("10 TELEPHONE", 0.50, 0.78),
    ("11 ARCADE CHIP", 0.60, 0.82),
    ("12 SOFT GRIT", 0.22, 0.50),
    ("13 CYBER STATIC", 0.84, 0.90),
    ("14 MODEM DIAL", 0.76, 0.84),
    ("15 VINTAGE DAC", 0.32, 0.62),
    ("16 COARSE SAW", 0.68, 0.78),
    ("17 ULTRA CRUSH", 0.98, 1.00),
    ("18 WHISPER BIT", 0.40, 0.42),
    ("19 DRUM GRINDER", 0.70, 0.86),
    ("20 PHANTOM BIT", 0.80, 0.75),
];

impl FihhlabApp {
    pub fn draw_op1_tape(&mut self, ui: &mut egui::Ui, screen_h: f32) {
        let th = self.theme();
        let (rect, deck_resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), screen_h), Sense::click_and_drag());

        let w = rect.width();
        let h = rect.height();
        let scale = (h / 320.0).clamp(0.8, 2.4);
        let radius = (72.0 * scale).min(w * 0.16);

        let center_y = rect.top() + h * 0.46;
        let left_center = Pos2::new(rect.left() + w * 0.28, center_y);
        let right_center = Pos2::new(rect.left() + w * 0.72, center_y);

        // Top-left minimal REV toggle button
        let rev_btn_r = Rect::from_min_size(Pos2::new(rect.left() + 14.0, rect.top() + 14.0), Vec2::new(62.0, 24.0));
        let rev_resp = ui.interact(rev_btn_r, ui.scope_id().with("tape_rev_btn"), Sense::click());
        if rev_resp.clicked() && !self.telemetry.is_recording {
            let next_rev = !self.telemetry.tape_reverse;
            let _ = self.cmd_tx.push(TransportCmd::SetTapeReverse(next_rev));
        }

        // Interactive Mouse Scrubbing & Flick-Reverse / Flick-Forward on the Reels & Tape Deck
        let dt = ui.input(|i| i.stable_dt).clamp(0.004, 0.08);
        if !self.telemetry.is_recording && !rev_resp.hovered() {
            if deck_resp.hovered() || self.tape_scrub_dragging {
                ui.ctx().set_cursor_icon(if self.tape_scrub_dragging {
                    egui::CursorIcon::Grabbing
                } else {
                    egui::CursorIcon::Grab
                });
            }
            if deck_resp.drag_started() {
                if let Some(pos) = deck_resp.interact_pointer_pos() {
                    let dl = pos.distance(left_center);
                    let dr = pos.distance(right_center);
                    if dl <= radius * 1.25 {
                        self.tape_drag_reel = Some(0);
                        self.tape_last_angle = (pos.y - left_center.y).atan2(pos.x - left_center.x);
                    } else if dr <= radius * 1.25 {
                        self.tape_drag_reel = Some(1);
                        self.tape_last_angle = (pos.y - right_center.y).atan2(pos.x - right_center.x);
                    } else {
                        self.tape_drag_reel = None;
                    }
                    self.tape_scrub_dragging = true;
                    self.tape_drag_vel = 0.0;
                    self.tape_flick_peak = 0.0;
                    let _ = self.cmd_tx.push(TransportCmd::TapeScrub { active: true, velocity: 0.0 });
                }
            }
            if deck_resp.dragged() && self.tape_scrub_dragging {
                let mut inst_vel = 0.0f32;
                if let Some(pos) = deck_resp.interact_pointer_pos() {
                    let delta = deck_resp.drag_delta();
                    if let Some(r_idx) = self.tape_drag_reel {
                        let c = if r_idx == 0 { left_center } else { right_center };
                        let dist = pos.distance(c);
                        if dist >= radius * 0.22 {
                            let ang = (pos.y - c.y).atan2(pos.x - c.x);
                            let mut d_ang = ang - self.tape_last_angle;
                            if d_ang > PI {
                                d_ang -= 2.0 * PI;
                            } else if d_ang < -PI {
                                d_ang += 2.0 * PI;
                            }
                            self.tape_last_angle = ang;
                            inst_vel = ((d_ang / dt) * 0.44).clamp(-4.2, 4.2);
                        } else {
                            inst_vel = ((delta.x / dt) * 0.0055).clamp(-4.2, 4.2);
                        }
                    } else {
                        inst_vel = ((delta.x / dt) * 0.0055).clamp(-4.2, 4.2);
                    }
                }
                self.tape_drag_vel = self.tape_drag_vel * 0.50 + inst_vel * 0.50;
                // Track recent flick peak (decays gently over ~140ms so release timing feels forgiving)
                self.tape_flick_peak *= (-dt * 7.5).exp();
                if self.tape_drag_vel.abs() >= self.tape_flick_peak.abs() {
                    self.tape_flick_peak = self.tape_drag_vel;
                }
                let _ = self.cmd_tx.push(TransportCmd::TapeScrub {
                    active: true,
                    velocity: self.tape_drag_vel,
                });
            }
            if deck_resp.drag_stopped() && self.tape_scrub_dragging {
                let flick = if self.tape_drag_vel.abs() >= self.tape_flick_peak.abs() {
                    self.tape_drag_vel
                } else {
                    self.tape_flick_peak
                };
                self.tape_scrub_dragging = false;
                self.tape_drag_reel = None;
                if flick <= -1.45 {
                    let _ = self.cmd_tx.push(TransportCmd::SetTapeReverse(true));
                } else if flick >= 1.45 {
                    let _ = self.cmd_tx.push(TransportCmd::SetTapeReverse(false));
                } else {
                    let _ = self.cmd_tx.push(TransportCmd::TapeScrub { active: false, velocity: 0.0 });
                }
                self.tape_drag_vel = 0.0;
                self.tape_flick_peak = 0.0;
            }
        } else if self.tape_scrub_dragging {
            self.tape_scrub_dragging = false;
            self.tape_drag_reel = None;
            let _ = self.cmd_tx.push(TransportCmd::TapeScrub { active: false, velocity: 0.0 });
        }

        let p = ui.painter_at(rect);

        p.rect_filled(rect, 10.0, th.surface);
        p.rect_stroke(rect, 10.0, Stroke::new(1.2, th.panel_border), egui::StrokeKind::Inside);

        let ph = self.telemetry.playhead;
        let tc = self.telemetry.track_count.min(MAX_TRACKS);
        let any_solo = self.telemetry.soloed[..tc].iter().any(|&s| s);
        let playing_reversed = self.telemetry.tape_reverse
            || self.telemetry.audio_clips.iter().any(|c| {
                c.reversed
                    && ph >= c.timeline_start
                    && ph < c.timeline_end()
                    && c.track < tc
                    && !self.telemetry.muted[c.track]
                    && (!any_solo || self.telemetry.soloed[c.track])
            });

        let live_vel = self.telemetry.tape_velocity;
        if live_vel.abs() > 0.005 {
            let dt_scale = (dt * 60.0).clamp(0.1, 3.0);
            let clip_dir = if !self.telemetry.tape_reverse && !self.telemetry.tape_scrub_active && playing_reversed {
                -1.0
            } else {
                1.0
            };
            self.reel_angle += 0.045 * live_vel * clip_dir * dt_scale;
        }

        let tape_ratio = (self.telemetry.playhead as f32 / MAX_SAMPLES as f32).clamp(0.0, 1.0);
        let left_tape_r = radius * (0.35 + (1.0 - tape_ratio) * 0.55);
        let right_tape_r = radius * (0.35 + tape_ratio * 0.55);

        for (idx, (center, tape_r)) in [(left_center, left_tape_r), (right_center, right_tape_r)].iter().enumerate() {
            let angle = if idx == 0 { self.reel_angle } else { self.reel_angle * 0.94 };
            let is_grabbed = self.tape_scrub_dragging && (self.tape_drag_reel == Some(idx) || self.tape_drag_reel.is_none());
            p.circle_filled(*center, *tape_r, th.surface_alt);
            p.circle_stroke(*center, *tape_r, Stroke::new(1.0, th.panel_border));

            let rim_col = if is_grabbed {
                if self.tape_drag_vel < -0.15 {
                    TE_CORAL
                } else if self.tape_drag_vel > 0.15 {
                    TE_CYAN
                } else {
                    TE_AMBER
                }
            } else if self.telemetry.tape_reverse {
                TE_CORAL
            } else {
                th.text_primary
            };
            if is_grabbed {
                p.circle_stroke(*center, radius + 4.5, Stroke::new(1.5, rim_col));
            }
            p.circle_stroke(*center, radius, Stroke::new(2.0 * scale.sqrt(), rim_col));
            p.circle_stroke(*center, radius * 0.32, Stroke::new(1.5, th.text_primary));
            p.circle_stroke(*center, radius * 0.12, Stroke::new(1.5, if self.telemetry.tape_reverse { TE_CORAL } else { TE_CYAN }));

            for k in 0..3 {
                let a = angle + (k as f32) * (2.0 * PI / 3.0);
                let p1 = Pos2::new(center.x + a.cos() * (radius * 0.32), center.y + a.sin() * (radius * 0.32));
                let p2 = Pos2::new(center.x + a.cos() * (radius * 0.90), center.y + a.sin() * (radius * 0.90));
                p.line_segment([p1, p2], Stroke::new(2.0 * scale.sqrt(), rim_col));
            }
        }

        // Paint minimal REV pill with LED dot
        let rev_on = self.telemetry.tape_reverse;
        p.rect_filled(
            rev_btn_r,
            5.5,
            if rev_on {
                Color32::from_rgba_unmultiplied(232, 72, 85, 38)
            } else if rev_resp.hovered() {
                th.surface_alt
            } else {
                th.surface
            },
        );
        p.rect_stroke(
            rev_btn_r,
            5.5,
            Stroke::new(1.0, if rev_on { TE_CORAL } else { th.panel_border }),
            egui::StrokeKind::Inside,
        );
        p.circle_filled(
            Pos2::new(rev_btn_r.left() + 13.0, rev_btn_r.center().y),
            3.0,
            if rev_on { TE_CORAL } else { th.panel_border },
        );
        p.text(
            Pos2::new(rev_btn_r.center().x + 6.0, rev_btn_r.center().y),
            egui::Align2::CENTER_CENTER,
            "REV",
            egui::FontId::monospace(10.0),
            if rev_on { TE_CORAL } else { th.text_muted },
        );

        let guide_y = rect.top() + h * 0.82;
        let g1 = Pos2::new(rect.left() + w * 0.22, guide_y);
        let g2 = Pos2::new(rect.left() + w * 0.36, guide_y);
        let head = Pos2::new(rect.left() + w * 0.50, guide_y - 6.0 * scale);
        let g3 = Pos2::new(rect.left() + w * 0.64, guide_y);
        let g4 = Pos2::new(rect.left() + w * 0.78, guide_y);

        for g in [g1, g2, g3, g4] {
            p.circle_stroke(g, 7.0 * scale.sqrt(), Stroke::new(1.5, th.text_primary));
        }

        let head_color = if self.telemetry.is_recording {
            TE_ORANGE
        } else if self.telemetry.count_in_beat > 0 {
            TE_AMBER
        } else if self.telemetry.tape_reverse {
            TE_CORAL
        } else {
            TE_MINT
        };
        p.rect_stroke(
            Rect::from_center_size(head, Vec2::splat(16.0 * scale.sqrt())),
            2.0,
            Stroke::new(2.0, head_color),
            egui::StrokeKind::Inside,
        );

        let tape_stroke = Stroke::new(1.3, th.text_muted);
        let sag = if self.tape_scrub_dragging {
            (live_vel.clamp(-3.0, 3.0)) * 1.4
        } else {
            0.0
        };
        let mid_l = Pos2::new((g1.x + g2.x) * 0.5, guide_y + sag.abs() * 0.8);
        let mid_r = Pos2::new((g3.x + g4.x) * 0.5, guide_y + sag.abs() * 0.8);
        p.line_segment([Pos2::new(left_center.x - radius, center_y), g1], tape_stroke);
        p.line_segment([g1, mid_l], tape_stroke);
        p.line_segment([mid_l, g2], tape_stroke);
        p.line_segment([g2, head], tape_stroke);
        p.line_segment([head, g3], tape_stroke);
        p.line_segment([g3, mid_r], tape_stroke);
        p.line_segment([mid_r, g4], tape_stroke);
        p.line_segment([g4, Pos2::new(right_center.x + radius, center_y)], tape_stroke);

        let header_txt = if self.telemetry.count_in_beat > 0 {
            format!("COUNT IN {}", self.telemetry.count_in_beat)
        } else {
            let secs = self.telemetry.playhead as f32 / self.sample_rate;
            let mins = (secs / 60.0).floor() as u32;
            let rem_secs = secs % 60.0;
            format!("{:02}:{:05.2} / 06:00", mins, rem_secs)
        };

        p.text(
            Pos2::new(rect.center().x, rect.top() + 26.0 * scale.sqrt()),
            egui::Align2::CENTER_CENTER,
            header_txt,
            egui::FontId::monospace((18.0 * scale.sqrt()).min(28.0)),
            if self.telemetry.count_in_beat > 0 {
                TE_AMBER
            } else if self.telemetry.tape_reverse {
                TE_CORAL
            } else {
                th.text_primary
            },
        );

        let meter_top = rect.top() + 24.0;
        let meter_bot = rect.bottom() - 28.0;
        let l_meter_r = Rect::from_min_max(
            Pos2::new(rect.right() - 21.0, meter_top),
            Pos2::new(rect.right() - 15.0, meter_bot),
        );
        let r_meter_r = Rect::from_min_max(
            Pos2::new(rect.right() - 13.0, meter_top),
            Pos2::new(rect.right() - 7.0, meter_bot),
        );
        Self::draw_vertical_led_meter(&p, l_meter_r, self.telemetry.master_peak_l, 26);
        Self::draw_vertical_led_meter(&p, r_meter_r, self.telemetry.master_peak_r, 26);
        p.text(
            Pos2::new(l_meter_r.center().x, meter_bot + 9.0),
            egui::Align2::CENTER_CENTER,
            "L",
            egui::FontId::monospace(8.5),
            Color32::from_gray(150),
        );
        p.text(
            Pos2::new(r_meter_r.center().x, meter_bot + 9.0),
            egui::Align2::CENTER_CENTER,
            "R",
            egui::FontId::monospace(8.5),
            Color32::from_gray(150),
        );
    }

    fn draw_automation_curve(
        painter: &egui::Painter,
        lane_rect: Rect,
        timeline_x: f32,
        usable_w: f32,
        view_start_samples: f32,
        view_samples: f32,
        points: &[AutoPoint],
        default_norm: f32,
        accent: Color32,
        enabled: bool,
        playhead: usize,
        value_label: Option<String>,
        dragged_idx: Option<usize>,
        format_fn: impl Fn(f32) -> String,
    ) {
        let top_pad = 10.0;
        let bot_pad = 10.0;
        let inner_top = lane_rect.top() + top_pad;
        let inner_h = (lane_rect.height() - top_pad - bot_pad).max(12.0);

        let norm_to_y = |n: f32| -> f32 { inner_top + (1.0 - n.clamp(0.0, 1.0)) * inner_h };
        let sample_to_x = |s: usize| -> f32 { timeline_x + ((s as f32 - view_start_samples) / view_samples) * usable_w };

        let line_col = if enabled {
            accent
        } else {
            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 95)
        };

        let def_y = norm_to_y(default_norm);
        painter.line_segment(
            [Pos2::new(timeline_x, def_y), Pos2::new(timeline_x + usable_w, def_y)],
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 28)),
        );

        if points.is_empty() {
            painter.line_segment(
                [Pos2::new(timeline_x, def_y), Pos2::new(timeline_x + usable_w, def_y)],
                Stroke::new(1.5, line_col),
            );
        } else {
            let mut prev_pos = Pos2::new(timeline_x, norm_to_y(points[0].value));
            for pt in points {
                let px = sample_to_x(pt.sample);
                let py = norm_to_y(pt.value);
                let cur_pos = Pos2::new(px, py);
                painter.line_segment([prev_pos, cur_pos], Stroke::new(2.0, line_col));
                prev_pos = cur_pos;
            }
            let right_edge = timeline_x + usable_w;
            if prev_pos.x < right_edge {
                let last_y = norm_to_y(points[points.len() - 1].value);
                painter.line_segment([prev_pos, Pos2::new(right_edge, last_y)], Stroke::new(2.0, line_col));
            }

            for (idx, pt) in points.iter().enumerate() {
                let px = sample_to_x(pt.sample);
                if px >= timeline_x - 6.0 && px <= timeline_x + usable_w + 6.0 {
                    let py = norm_to_y(pt.value);
                    let center = Pos2::new(px, py);
                    let is_dragged = dragged_idx == Some(idx);
                    painter.circle_filled(center, if is_dragged { 5.5 } else { 4.5 }, Color32::BLACK);
                    painter.circle_stroke(
                        center,
                        if is_dragged { 5.5 } else { 4.5 },
                        Stroke::new(1.8, if is_dragged { Color32::WHITE } else { line_col }),
                    );
                    painter.circle_filled(center, 2.2, Color32::WHITE);

                    if is_dragged {
                        let tag_y = if py > lane_rect.top() + 22.0 {
                            py - 14.0
                        } else {
                            py + 14.0
                        };
                        painter.text(
                            Pos2::new(px, tag_y),
                            egui::Align2::CENTER_CENTER,
                            format_fn(pt.value),
                            egui::FontId::monospace(9.5),
                            Color32::WHITE,
                        );
                    }
                }
            }
        }

        if let Some(cur_norm) = eval_automation_lane(points, playhead) {
            let hx = sample_to_x(playhead);
            if hx >= timeline_x && hx <= timeline_x + usable_w {
                let hy = norm_to_y(cur_norm);
                painter.circle_filled(Pos2::new(hx, hy), 3.5, TE_ORANGE);
            }
        }

        if let Some(lbl) = value_label {
            painter.text(
                Pos2::new(timeline_x + usable_w - 8.0, lane_rect.top() + 10.0),
                egui::Align2::RIGHT_CENTER,
                lbl,
                egui::FontId::monospace(9.0),
                line_col,
            );
        }
    }

    pub fn draw_logic_tracks(&mut self, ui: &mut egui::Ui, screen_h: f32) {
        let track_count = self.telemetry.track_count.clamp(1, MAX_TRACKS);
        let header_w = 236.0;
        let ruler_h = 26.0;
        let master_auto_h = if self.automation_mode { 78.0 } else { 0.0 };

        let min_lane_h = if self.automation_mode { 88.0 } else { 74.0 };
        let top_bar_h = 24.0;
        let hbar_h = 12.0;

        let (ctrl_held, shift_held, scroll_delta, scroll_x, pointer_pos, secondary_clicked_now, mid_down, mid_delta) = ui.ctx().input(|i| {
            let mut raw_y = 0.0f32;
            let mut raw_x = 0.0f32;
            for ev in &i.raw.events {
                if let egui::Event::MouseWheel { unit, delta, .. } = ev {
                    let scale = match unit {
                        egui::MouseWheelUnit::Line => 40.0,
                        egui::MouseWheelUnit::Page => 200.0,
                        egui::MouseWheelUnit::Point => 1.0,
                    };
                    raw_y += delta.y * scale;
                    raw_x += delta.x * scale;
                }
            }
            let dy = if raw_y.abs() > 0.01 {
                raw_y
            } else {
                i.smooth_scroll_delta.y
            };
            let dx = if raw_x.abs() > 0.01 {
                raw_x
            } else {
                i.smooth_scroll_delta.x
            };
            (
                i.modifiers.ctrl,
                i.modifiers.shift,
                dy,
                dx,
                i.pointer.latest_pos(),
                i.pointer.secondary_clicked(),
                i.pointer.middle_down(),
                i.pointer.delta(),
            )
        });

        let pointer_over_bottom_bar = pointer_pos
            .map(|p| p.y >= ui.ctx().content_rect().bottom() - 68.0)
            .unwrap_or(false);

        let sr_f = self.sample_rate.max(1.0);
        let spb_f = (((60.0 / self.telemetry.bpm.max(40.0)) * 4.0) * sr_f).round().max(4.0);
        let max_audio_s = self.telemetry.audio_clips.iter().map(|c| c.timeline_end()).max().unwrap_or(0) as f32;
        let max_drum_s = self.telemetry.drum_clips.iter().map(|c| (c.start_bar + c.length_bars) as f32 * spb_f).fold(0.0f32, f32::max);
        let max_midi_s = self.telemetry.midi_clips.iter().map(|c| (c.start_bar + c.total_bars()) as f32 * spb_f).fold(0.0f32, f32::max);
        let max_content_sec = max_audio_s
            .max(max_drum_s)
            .max(max_midi_s)
            .max(self.telemetry.playhead as f32)
            .max(self.telemetry.loop_end as f32)
            / sr_f;
        let song_total_sec = (max_content_sec + 32.0).clamp(180.0, (MAX_SAMPLES as f32 / sr_f).max(360.0));
        let max_start_sec = (song_total_sec - self.telemetry.view_seconds).max(0.0);

        let any_pointer_pressed_this_frame = ui.ctx().input(|i| i.pointer.any_pressed());

        let avail_w = ui.available_width().max(320.0);
        let full_area_rect = ui.allocate_exact_size(Vec2::new(avail_w, screen_h), Sense::hover()).0;

        let (tracks_outer_rect, roll_rect_opt) = if self.show_piano_roll {
            let gap = 6.0;
            let th_h = (screen_h * 0.47).max(150.0).min(screen_h - 190.0 - gap);
            let tr = Rect::from_min_size(full_area_rect.min, Vec2::new(avail_w, th_h));
            let rr = Rect::from_min_max(
                Pos2::new(full_area_rect.min.x, tr.max.y + gap),
                full_area_rect.max,
            );
            (tr, Some(rr))
        } else {
            (full_area_rect, None)
        };
        let top_bar_rect = Rect::from_min_size(tracks_outer_rect.min, Vec2::new(avail_w, top_bar_h));
        let pinned_ruler_strip = Rect::from_min_size(
            Pos2::new(tracks_outer_rect.min.x, top_bar_rect.max.y + 3.0),
            Vec2::new(avail_w, ruler_h),
        );
        let tracks_rect = Rect::from_min_max(
            Pos2::new(tracks_outer_rect.min.x, pinned_ruler_strip.max.y),
            Pos2::new(
                tracks_outer_rect.max.x,
                (tracks_outer_rect.max.y - hbar_h - 3.0).max(pinned_ruler_strip.max.y + 80.0),
            ),
        );
        let hbar_rect = Rect::from_min_max(
            Pos2::new(tracks_outer_rect.min.x, tracks_rect.max.y + 3.0),
            tracks_outer_rect.max,
        );
        let tracks_h = tracks_rect.height();
        let available_tracks_h = (tracks_h - master_auto_h).max(min_lane_h);
        let lane_h = if track_count <= 4 {
            available_tracks_h / track_count as f32
        } else {
            (available_tracks_h / 5.2).max(min_lane_h)
        };
        let total_content_h = master_auto_h + lane_h * track_count as f32;
        let content_w = (avail_w - 16.0).max(header_w + 80.0);
        let pinned_timeline_x = tracks_outer_rect.left() + header_w;
        let pinned_usable_w = (content_w - header_w - 14.0).max(1.0);

        let pointer_over_tracks = pointer_pos
            .map(|p| tracks_outer_rect.contains(p) && !pointer_over_bottom_bar)
            .unwrap_or(false);
        let tl_x_est = tracks_rect.left() + header_w;
        let tl_w_est = (tracks_rect.width() - header_w - 28.0).max(1.0);

        // Cursor-anchored Ctrl+Wheel zoom (zooms right into whatever bar the pointer is over)
        if ctrl_held && scroll_delta.abs() > 0.05 && pointer_over_tracks {
            let old_view = self.telemetry.view_seconds.clamp(2.0, 360.0);
            let steps = (scroll_delta / 36.0).clamp(-4.0, 4.0);
            let factor = 0.78f32.powf(steps);
            let next_view = (old_view * factor).clamp(2.0, 360.0);
            let anchor_frac = pointer_pos
                .map(|p| ((p.x - tl_x_est) / tl_w_est).clamp(0.0, 1.0))
                .unwrap_or(0.5);
            let anchor_sec = self.tracks_view_start_sec + anchor_frac * old_view;
            self.telemetry.view_seconds = next_view;
            let new_max_start = (song_total_sec - next_view).max(0.0);
            self.tracks_view_start_sec = (anchor_sec - anchor_frac * next_view).clamp(0.0, new_max_start);
            let _ = self.cmd_tx.push(TransportCmd::SetViewSeconds(next_view));
        } else if pointer_over_tracks {
            // Horizontal pan: Shift+Wheel, trackpad horizontal swipe, or middle-mouse drag
            let mut pan_sec = 0.0f32;
            if shift_held && scroll_delta.abs() > 0.05 {
                pan_sec -= (scroll_delta / 240.0) * self.telemetry.view_seconds;
            }
            if scroll_x.abs() > 0.05 {
                pan_sec -= (scroll_x / 240.0) * self.telemetry.view_seconds;
            }
            if mid_down && mid_delta.x.abs() > 0.1 {
                pan_sec -= (mid_delta.x / tl_w_est) * self.telemetry.view_seconds;
            }
            if pan_sec.abs() > 0.0001 {
                if self.telemetry.is_playing || self.telemetry.is_recording {
                    self.tracks_follow_playhead = false;
                }
                self.tracks_view_start_sec = (self.tracks_view_start_sec + pan_sec).clamp(0.0, max_start_sec);
            }
        }

        // Logic Pro X Catch / Follow Playhead (keeps locked zoom size and follows playhead during playback/recording)
        if self.tracks_follow_playhead && (self.telemetry.is_playing || self.telemetry.is_recording) {
            let ph_sec = self.telemetry.playhead as f32 / sr_f;
            let cur_view = self.telemetry.view_seconds.max(2.0);
            let cur_max_start = (song_total_sec - cur_view).max(0.0);
            if ph_sec < self.tracks_view_start_sec || ph_sec > self.tracks_view_start_sec + cur_view * 0.85 {
                self.tracks_view_start_sec = (ph_sec - cur_view * 0.15).clamp(0.0, cur_max_start);
            }
        }
        let max_start_sec = (song_total_sec - self.telemetry.view_seconds).max(0.0);
        self.tracks_view_start_sec = self.tracks_view_start_sec.clamp(0.0, max_start_sec);

        // Pinned top toolbar (outside vertical ScrollArea so buttons stay visible and never yank scroll)
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(top_bar_rect)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
            |ui| {
                ui.set_clip_rect(top_bar_rect);
                let th = self.theme();
                ui.horizontal(|ui| {
                    ui.add_space(4.0);
                    ui.spacing_mut().item_spacing.x = 4.0;
                    if Self::te_button(
                        ui,
                        if self.snap_enabled { "MAG" } else { "FREE" },
                        self.snap_enabled,
                        TE_CYAN,
                    )
                    .clicked()
                    {
                        self.snap_enabled = !self.snap_enabled;
                    }
                    if Self::te_button(ui, "AUTO", self.automation_mode, TE_VIOLET).clicked() {
                        self.automation_mode = !self.automation_mode;
                        self.dragging_auto_point = None;
                    }
                    if Self::te_button(ui, "ROLL", self.show_piano_roll, TE_CYAN).clicked() {
                        self.show_piano_roll = !self.show_piano_roll;
                    }
                    if Self::te_button(ui, "FOLLOW", self.tracks_follow_playhead, TE_ORANGE).clicked() {
                        self.tracks_follow_playhead = !self.tracks_follow_playhead;
                        if self.tracks_follow_playhead {
                            let ph_sec = self.telemetry.playhead as f32 / sr_f;
                            let cur_v = self.telemetry.view_seconds.max(2.0);
                            if ph_sec < self.tracks_view_start_sec || ph_sec > self.tracks_view_start_sec + cur_v * 0.9 {
                                self.tracks_view_start_sec = (ph_sec - cur_v * 0.15).clamp(0.0, (song_total_sec - cur_v).max(0.0));
                            }
                        }
                    }
                    let m_cnt = self.multi_clip_count();
                    if m_cnt > 1 {
                        if Self::te_button(ui, &format!("{} SEL", m_cnt), true, TE_AMBER).clicked() {
                            self.clear_multi_clip_selection();
                        }
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_space(4.0);
                        ui.spacing_mut().item_spacing.x = 4.0;
                        let zoom_around_anchor = |new_view: f32, this: &mut Self| {
                            let old_v = this.telemetry.view_seconds.max(2.0);
                            let ph_sec = this.telemetry.playhead as f32 / sr_f;
                            let anchor_sec = if ph_sec >= this.tracks_view_start_sec && ph_sec <= this.tracks_view_start_sec + old_v {
                                ph_sec
                            } else {
                                this.tracks_view_start_sec + old_v * 0.5
                            };
                            let frac = ((anchor_sec - this.tracks_view_start_sec) / old_v).clamp(0.0, 1.0);
                            this.telemetry.view_seconds = new_view;
                            let nmax = (song_total_sec - new_view).max(0.0);
                            this.tracks_view_start_sec = (anchor_sec - frac * new_view).clamp(0.0, nmax);
                            let _ = this.cmd_tx.push(TransportCmd::SetViewSeconds(new_view));
                        };
                        if Self::te_button(ui, "+", false, TE_CYAN).clicked() {
                            let next_v = (self.telemetry.view_seconds / 1.35).max(2.0);
                            zoom_around_anchor(next_v, self);
                        }
                        let zoom_pct = ((32.0 / self.telemetry.view_seconds.clamp(2.0, 360.0)) * 100.0).round() as i32;
                        let z_lbl = ui.add(
                            egui::Label::new(
                                egui::RichText::new(format!("{}%", zoom_pct))
                                    .monospace()
                                    .size(9.5)
                                    .color(th.text_primary),
                            )
                            .sense(Sense::click()),
                        );
                        if z_lbl.clicked() {
                            zoom_around_anchor(32.0, self);
                        }
                        if Self::te_button(ui, "-", false, TE_CYAN).clicked() {
                            let next_v = (self.telemetry.view_seconds * 1.35).min(360.0);
                            zoom_around_anchor(next_v, self);
                        }
                    });
                });
            },
        );

        // Pinned Bar Ruler + Loop Range (locked at top even when scrolling down to Track 12)
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(pinned_ruler_strip)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
            |ui| {
                ui.set_clip_rect(pinned_ruler_strip);
                let th = self.theme();
                let rp = ui.painter();
                let view_samples_r = (self.telemetry.view_seconds * sr_f).max(1.0);
                let view_start_r = self.tracks_view_start_sec * sr_f;
                let s_to_x = |s: f32| -> f32 { pinned_timeline_x + ((s - view_start_r) / view_samples_r) * pinned_usable_w };
                let x_to_s = |x: f32| -> f32 { (view_start_r + ((x - pinned_timeline_x) / pinned_usable_w) * view_samples_r).max(0.0) };

                let strip_box = Rect::from_min_size(pinned_ruler_strip.min, Vec2::new(content_w, ruler_h));
                rp.rect_filled(strip_box, egui::CornerRadius { nw: 8, ne: 8, sw: 0, se: 0 }, th.surface_alt);
                rp.rect_stroke(strip_box, egui::CornerRadius { nw: 8, ne: 8, sw: 0, se: 0 }, Stroke::new(1.5, th.panel_border), egui::StrokeKind::Inside);

                rp.text(
                    Pos2::new(strip_box.left() + 12.0, strip_box.center().y),
                    egui::Align2::LEFT_CENTER,
                    "TRACKS",
                    egui::FontId::monospace(9.0),
                    th.text_muted,
                );

                let ruler_rect = Rect::from_min_max(
                    Pos2::new(pinned_timeline_x, strip_box.top()),
                    Pos2::new(pinned_timeline_x + pinned_usable_w, strip_box.bottom()),
                );
                let rtp = rp.with_clip_rect(ruler_rect);

                // Bar ticks, beat subdivisions & numbers on pinned ruler
                let first_bar = (view_start_r / spb_f).floor().max(0.0) as usize;
                let last_bar = ((view_start_r + view_samples_r) / spb_f).ceil().max(0.0) as usize;
                let bar_px = (spb_f / view_samples_r) * pinned_usable_w;
                let bar_step = if bar_px < 10.0 { 4 } else if bar_px < 20.0 { 2 } else { 1 };
                let show_ruler_beats = bar_px >= 42.0;
                let show_ruler_beat_nums = bar_px >= 115.0;
                for bar in first_bar..=last_bar {
                    let bar_s = bar as f32 * spb_f;
                    let gx = s_to_x(bar_s);
                    if bar % bar_step == 0 && gx >= pinned_timeline_x - 2.0 && gx <= pinned_timeline_x + pinned_usable_w + 2.0 {
                        rtp.line_segment(
                            [Pos2::new(gx, ruler_rect.top()), Pos2::new(gx, ruler_rect.bottom())],
                            Stroke::new(1.0, Color32::from_gray(64)),
                        );
                        if bar_px * bar_step as f32 >= 20.0 {
                            rtp.text(
                                Pos2::new(gx + 5.0, ruler_rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                format!("{}", bar + 1),
                                egui::FontId::monospace(9.5),
                                th.text_primary,
                            );
                        }
                    }
                    if show_ruler_beats {
                        let beat_s_step = spb_f * 0.25;
                        for b in 1..4 {
                            let bx = s_to_x(bar_s + b as f32 * beat_s_step);
                            if bx >= pinned_timeline_x && bx <= pinned_timeline_x + pinned_usable_w {
                                rtp.line_segment(
                                    [Pos2::new(bx, ruler_rect.bottom() - 6.0), Pos2::new(bx, ruler_rect.bottom())],
                                    Stroke::new(1.0, Color32::from_gray(52)),
                                );
                                if show_ruler_beat_nums {
                                    rtp.text(
                                        Pos2::new(bx + 3.0, ruler_rect.center().y + 1.0),
                                        egui::Align2::LEFT_CENTER,
                                        format!("{}.{}", bar + 1, b + 1),
                                        egui::FontId::monospace(8.5),
                                        th.text_muted,
                                    );
                                }
                            }
                        }
                    }
                }

                // Loop cycle bar on pinned ruler
                if self.telemetry.loop_end > self.telemetry.loop_start {
                    let x_in = s_to_x(self.telemetry.loop_start as f32);
                    let x_out = s_to_x(self.telemetry.loop_end as f32);
                    let bar_col = if self.telemetry.loop_enabled { TE_CYAN } else { Color32::from_gray(90) };
                    rtp.rect_filled(
                        Rect::from_min_max(Pos2::new(x_in, ruler_rect.top() + 2.0), Pos2::new(x_out, ruler_rect.bottom() - 2.0)),
                        2.0,
                        bar_col,
                    );
                }

                // Orange playhead line on pinned ruler
                let ph_x = s_to_x(self.telemetry.playhead as f32);
                rtp.line_segment(
                    [Pos2::new(ph_x, ruler_rect.top()), Pos2::new(ph_x, ruler_rect.bottom())],
                    Stroke::new(2.0, TE_ORANGE),
                );

                // Ruler click = seek, drag = set loop range
                let ruler_resp = ui.interact(ruler_rect, ui.scope_id().with("bar_ruler"), Sense::click_and_drag());
                if let Some(pos) = ruler_resp.interact_pointer_pos() {
                    let raw_sample = x_to_s(pos.x.clamp(pinned_timeline_x, pinned_timeline_x + pinned_usable_w));
                    let bar_idx = (raw_sample / spb_f).floor() as usize;
                    if ruler_resp.clicked() {
                        let target_sample = if self.snap_enabled {
                            (bar_idx as f32 * spb_f) as usize
                        } else {
                            raw_sample as usize
                        };
                        let _ = self.cmd_tx.push(TransportCmd::Seek(target_sample));
                    } else if ruler_resp.drag_started() {
                        self.ruler_drag_start_bar = Some(bar_idx);
                        let _ = self.cmd_tx.push(TransportCmd::SetLoopBars(bar_idx, bar_idx + 1));
                    } else if ruler_resp.dragged() {
                        if let Some(anchor_bar) = self.ruler_drag_start_bar {
                            let min_b = anchor_bar.min(bar_idx);
                            let max_b = anchor_bar.max(bar_idx) + 1;
                            let _ = self.cmd_tx.push(TransportCmd::SetLoopBars(min_b, max_b));
                        }
                    }
                }
                if ruler_resp.drag_stopped() {
                    self.ruler_drag_start_bar = None;
                }
            },
        );

        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(tracks_rect)
                .layout(egui::Layout::top_down(egui::Align::LEFT)),
            |ui| {
                ui.set_clip_rect(tracks_rect);
                egui::ScrollArea::vertical()
                    .id_salt("logic_tracks_vertical_scroll")
                    .max_height(tracks_h)
                    .auto_shrink([false, false])
                    .animated(false)
                    .scroll_source(egui::scroll_area::ScrollSource::MOUSE_WHEEL | egui::scroll_area::ScrollSource::SCROLL_BAR)
                    .scroll([false, !pointer_over_bottom_bar && !ctrl_held && !shift_held])
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                    .show(ui, |ui| {
                let th = self.theme();
                let (rect, _) =
                    ui.allocate_exact_size(Vec2::new(content_w, total_content_h), Sense::hover());
                let p = ui.painter_at(rect);

                p.rect_filled(rect, egui::CornerRadius { nw: 0, ne: 0, sw: 8, se: 8 }, th.surface);
                p.rect_stroke(rect, egui::CornerRadius { nw: 0, ne: 0, sw: 8, se: 8 }, Stroke::new(1.5, th.panel_border), egui::StrokeKind::Inside);

                let timeline_x = rect.left() + header_w;
                let master_top = rect.top();
                let tracks_top = master_top + master_auto_h;
                let usable_w = (content_w - header_w - 14.0).max(1.0);
                let view_samples = (self.telemetry.view_seconds * self.sample_rate).max(1.0);
                let view_start_samples = self.tracks_view_start_sec * self.sample_rate;
                let sample_to_x = |s: f32| -> f32 { timeline_x + ((s - view_start_samples) / view_samples) * usable_w };
                let x_to_sample = |x: f32| -> f32 { (view_start_samples + ((x - timeline_x) / usable_w) * view_samples).max(0.0) };

                self.tracks_drop_geo = Some(crate::ui::TracksDropGeo {
                    timeline_x,
                    usable_w,
                    tracks_top,
                    lane_h,
                    track_count,
                    view_start_samples,
                });

                let samples_per_bar = (((60.0 / self.telemetry.bpm.max(40.0)) * 4.0) * self.sample_rate)
                    .round()
                    .max(4.0);
                let samples_per_beat = samples_per_bar / 4.0;

                let timeline_clip_rect = Rect::from_min_max(
                    Pos2::new(timeline_x, rect.top()),
                    Pos2::new(timeline_x + usable_w, rect.bottom()),
                );
                let tp = p.with_clip_rect(timeline_clip_rect);

                let (latest_pos, primary_down, primary_released, alt_held, multi_mod) = ui.ctx().input(|i| {
                    (
                        i.pointer.latest_pos(),
                        i.pointer.primary_down(),
                        i.pointer.primary_released(),
                        i.modifiers.alt,
                        i.modifiers.alt || i.modifiers.ctrl || i.modifiers.shift,
                    )
                });

                if primary_released || !primary_down {
                    self.looping_clip_id = None;
                    self.trimming_clip_edge = None;
                    self.dragging_clip_offset = None;
                    self.fading_clip_edge = None;
                    self.dragging_drum_clip = None;
                    self.resizing_drum_clip = None;
                    self.dragging_midi_clip = None;
                    self.resizing_midi_clip = None;
                    self.looping_midi_clip = None;
                    self.dragging_auto_point = None;
                    self.timeline_marquee_start = None;
                    self.group_loop_anchor = None;
                    self.group_move_anchor = None;
                }

                if self.automation_mode {
                    let master_lane_rect = Rect::from_min_size(
                        Pos2::new(rect.left(), master_top),
                        Vec2::new(rect.width(), master_auto_h),
                    );
                    p.rect_filled(
                        master_lane_rect,
                        0.0,
                        Color32::from_rgba_unmultiplied(255, 92, 36, 22),
                    );
                    p.line_segment(
                        [Pos2::new(rect.left(), tracks_top), Pos2::new(rect.right(), tracks_top)],
                        Stroke::new(1.5, TE_ORANGE),
                    );
                    p.rect_filled(
                        Rect::from_min_size(
                            Pos2::new(rect.left() + 2.0, master_top + 4.0),
                            Vec2::new(4.0, master_auto_h - 8.0),
                        ),
                        2.0,
                        TE_ORANGE,
                    );

                    let m_hdr = Rect::from_min_size(
                        Pos2::new(rect.left() + 12.0, master_top + 6.0),
                        Vec2::new(header_w - 18.0, master_auto_h - 12.0),
                    );
                    let m_enabled = self.telemetry.master_auto.enabled;
                    let m_param = self.master_auto_param;
                    ui.scope_builder(egui::UiBuilder::new().max_rect(m_hdr), |ui| {
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new("MASTER TAPE")
                                        .monospace()
                                        .size(10.0)
                                        .color(TE_ORANGE),
                                );
                                if Self::te_button(ui, if m_enabled { "ON" } else { "OFF" }, m_enabled, TE_ORANGE)
                                    .clicked()
                                {
                                    let _ = self.cmd_tx.push(TransportCmd::ToggleMasterAuto);
                                }
                                if Self::te_button(ui, "X", false, TE_CORAL).clicked() {
                                    let _ = self.cmd_tx.push(TransportCmd::ClearMasterAutoLane { param: m_param });
                                }
                            });
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                for mp in MasterAutoParam::ALL {
                                    if Self::te_button(ui, mp.label(), m_param == mp, TE_AMBER).clicked() {
                                        self.master_auto_param = mp;
                                        self.dragging_auto_point = None;
                                    }
                                }
                            });
                        });
                    });

                    let m_tl_rect = Rect::from_min_max(
                        Pos2::new(timeline_x, master_top),
                        Pos2::new(timeline_x + usable_w, tracks_top),
                    );
                    let m_resp = ui.interact(
                        m_tl_rect,
                        ui.scope_id().with("master_auto_lane"),
                        Sense::click_and_drag(),
                    );

                    let mut pts = self.telemetry.master_auto.lane(m_param).clone();
                    let top_pad = 10.0;
                    let inner_h = (m_tl_rect.height() - 20.0).max(12.0);

                    if m_resp.secondary_clicked() {
                        if let Some(pos) = m_resp.interact_pointer_pos() {
                            if let Some((idx, _)) = pts.iter().enumerate().min_by_key(|(_, pt)| {
                                let px = sample_to_x(pt.sample as f32);
                                let py = m_tl_rect.top() + top_pad + (1.0 - pt.value) * inner_h;
                                (((px - pos.x).powi(2) + (py - pos.y).powi(2)).sqrt()) as i32
                            }) {
                                let px = sample_to_x(pts[idx].sample as f32);
                                let py = m_tl_rect.top() + top_pad + (1.0 - pts[idx].value) * inner_h;
                                if ((px - pos.x).powi(2) + (py - pos.y).powi(2)).sqrt() <= 16.0 {
                                    pts.remove(idx);
                                    std::sync::Arc::make_mut(&mut self.telemetry.master_auto).lane_mut(m_param).clone_from(&pts);
                                    let _ = self.cmd_tx.push(TransportCmd::SetMasterAutoLane {
                                        param: m_param,
                                        points: pts.clone(),
                                    });
                                }
                            }
                        }
                    } else if m_resp.drag_started() || m_resp.clicked() || m_resp.double_clicked() {
                        if let Some(pos) = m_resp.interact_pointer_pos() {
                            let hit_idx = if m_resp.double_clicked() {
                                None
                            } else {
                                pts.iter().enumerate().find_map(|(idx, pt)| {
                                    let px = sample_to_x(pt.sample as f32);
                                    let py = m_tl_rect.top() + top_pad + (1.0 - pt.value) * inner_h;
                                    if ((px - pos.x).powi(2) + (py - pos.y).powi(2)).sqrt() <= 13.0 {
                                        Some(idx)
                                    } else {
                                        None
                                    }
                                })
                            };

                            if let Some(idx) = hit_idx {
                                self.dragging_auto_point = Some((AutoTarget::Master, idx));
                            } else {
                                let raw_s = x_to_sample(pos.x.clamp(timeline_x, timeline_x + usable_w)) as usize;
                                let sample = if self.snap_enabled {
                                    ((raw_s as f32 / samples_per_beat).round() * samples_per_beat) as usize
                                } else {
                                    raw_s
                                };
                                let value = (1.0 - ((pos.y - (m_tl_rect.top() + top_pad)) / inner_h)).clamp(0.0, 1.0);
                                pts.push(AutoPoint { sample, value });
                                pts.sort_by_key(|p| p.sample);
                                let new_idx = pts.iter().position(|p| p.sample == sample).unwrap_or(0);
                                self.dragging_auto_point = Some((AutoTarget::Master, new_idx));
                                std::sync::Arc::make_mut(&mut self.telemetry.master_auto).enabled = true;
                                std::sync::Arc::make_mut(&mut self.telemetry.master_auto).lane_mut(m_param).clone_from(&pts);
                                let _ = self.cmd_tx.push(TransportCmd::SetMasterAutoLane {
                                    param: m_param,
                                    points: pts.clone(),
                                });
                            }
                        }
                    }

                    if primary_down {
                        if let (Some((AutoTarget::Master, idx)), Some(pos)) = (self.dragging_auto_point, latest_pos) {
                            if idx < pts.len() {
                                let raw_s = x_to_sample(pos.x.clamp(timeline_x, timeline_x + usable_w)) as usize;
                                let sample = if self.snap_enabled {
                                    ((raw_s as f32 / samples_per_beat).round() * samples_per_beat) as usize
                                } else {
                                    raw_s
                                };
                                let value = (1.0 - ((pos.y - (m_tl_rect.top() + top_pad)) / inner_h)).clamp(0.0, 1.0);
                                pts[idx] = AutoPoint { sample, value };
                                std::sync::Arc::make_mut(&mut self.telemetry.master_auto).lane_mut(m_param).clone_from(&pts);
                                let _ = self.cmd_tx.push(TransportCmd::SetMasterAutoLane {
                                    param: m_param,
                                    points: pts,
                                });
                            }
                        }
                    }
                }

                let vis = ui.clip_rect();
                let tl_top = tracks_top.max(vis.top());
                let tl_bot = rect.bottom().min(vis.bottom()).max(tl_top);
                let timeline_rect = Rect::from_min_max(
                    Pos2::new(timeline_x, tl_top),
                    Pos2::new((timeline_x + usable_w).min(vis.right()), tl_bot),
                );
                let tl_resp = ui.interact(timeline_rect, ui.scope_id().with("logic_tl"), Sense::click_and_drag());

                let clips_snapshot = self.telemetry.audio_clips.clone();
                let drum_clips_snapshot = self.telemetry.drum_clips.clone();
                let mut clip_captured_pointer = false;

                if !self.automation_mode && !pointer_over_bottom_bar && secondary_clicked_now {
                    if let Some(pos) = latest_pos {
                        if pos.x >= timeline_x && pos.y >= tracks_top {
                            let t_clicked = (((pos.y - tracks_top) / lane_h).floor() as usize).min(track_count - 1);
                            let sample_clicked = x_to_sample(pos.x.clamp(timeline_x, timeline_x + usable_w)) as usize;
                            let bar_clicked = (sample_clicked as f32 / samples_per_bar).floor() as usize;
                            self.context_menu_target = Some((t_clicked, bar_clicked));

                            let hit_audio = clips_snapshot.iter().rev().find(|c| {
                                c.track == t_clicked
                                    && sample_clicked >= c.timeline_start
                                    && sample_clicked <= c.timeline_end()
                            });
                            if let Some(ac) = hit_audio {
                                self.selected_audio_clip_id = Some(ac.id);
                                self.selected_drum_clip_index = None;
                            } else {
                                let hit_drum = drum_clips_snapshot.iter().enumerate().rev().find(|(_, dc)| {
                                    dc.track == t_clicked
                                        && bar_clicked >= dc.start_bar
                                        && bar_clicked < dc.start_bar + dc.length_bars
                                });
                                if let Some((d_i, _)) = hit_drum {
                                    self.selected_drum_clip_index = Some(d_i);
                                    self.selected_audio_clip_id = None;
                                }
                            }
                        }
                    }
                }

                if !pointer_over_bottom_bar {
                    if self.automation_mode {
                        for t in 0..track_count {
                            let y_top = tracks_top + (t as f32) * lane_h;
                            let t_tl_rect = Rect::from_min_max(
                                Pos2::new(timeline_x, y_top.max(vis.top())),
                                Pos2::new(
                                    timeline_x + usable_w,
                                    (y_top + lane_h).min(vis.bottom()).max(y_top.max(vis.top())),
                                ),
                            );
                            let resp = ui.interact(
                                t_tl_rect,
                                ui.scope_id().with(("track_auto_lane", t)),
                                Sense::click_and_drag(),
                            );

                            let param = self.track_auto_param[t];
                            let mut pts = self.telemetry.track_auto[t].lane(param).clone();
                            let top_pad = 10.0;
                            let inner_h = (lane_h - 20.0).max(12.0);

                            if resp.secondary_clicked() {
                                clip_captured_pointer = true;
                                if let Some(pos) = resp.interact_pointer_pos() {
                                    if let Some((idx, _)) = pts.iter().enumerate().min_by_key(|(_, pt)| {
                                        let px = sample_to_x(pt.sample as f32);
                                        let py = y_top + top_pad + (1.0 - pt.value) * inner_h;
                                        (((px - pos.x).powi(2) + (py - pos.y).powi(2)).sqrt()) as i32
                                    }) {
                                        let px = sample_to_x(pts[idx].sample as f32);
                                        let py = y_top + top_pad + (1.0 - pts[idx].value) * inner_h;
                                        if ((px - pos.x).powi(2) + (py - pos.y).powi(2)).sqrt() <= 16.0 {
                                            pts.remove(idx);
                                            std::sync::Arc::make_mut(&mut self.telemetry.track_auto)[t].lane_mut(param).clone_from(&pts);
                                            let _ = self.cmd_tx.push(TransportCmd::SetTrackAutoLane {
                                                track: t,
                                                param,
                                                points: pts.clone(),
                                            });
                                        }
                                    }
                                }
                            } else if resp.drag_started() || resp.clicked() || resp.double_clicked() {
                                clip_captured_pointer = true;
                                if let Some(pos) = resp.interact_pointer_pos() {
                                    let hit_idx = if resp.double_clicked() {
                                        None
                                    } else {
                                        pts.iter().enumerate().find_map(|(idx, pt)| {
                                            let px = sample_to_x(pt.sample as f32);
                                            let py = y_top + top_pad + (1.0 - pt.value) * inner_h;
                                            if ((px - pos.x).powi(2) + (py - pos.y).powi(2)).sqrt() <= 13.0 {
                                                Some(idx)
                                            } else {
                                                None
                                            }
                                        })
                                    };

                                    if let Some(idx) = hit_idx {
                                        self.dragging_auto_point = Some((AutoTarget::Track(t), idx));
                                    } else {
                                        let raw_s = x_to_sample(pos.x.clamp(timeline_x, timeline_x + usable_w)) as usize;
                                        let sample = if self.snap_enabled {
                                            ((raw_s as f32 / samples_per_beat).round() * samples_per_beat) as usize
                                        } else {
                                            raw_s
                                        };
                                        let value = (1.0 - ((pos.y - (y_top + top_pad)) / inner_h)).clamp(0.0, 1.0);
                                        pts.push(AutoPoint { sample, value });
                                        pts.sort_by_key(|p| p.sample);
                                        let new_idx = pts.iter().position(|p| p.sample == sample).unwrap_or(0);
                                        self.dragging_auto_point = Some((AutoTarget::Track(t), new_idx));
                                        std::sync::Arc::make_mut(&mut self.telemetry.track_auto)[t].enabled = true;
                                        std::sync::Arc::make_mut(&mut self.telemetry.track_auto)[t].lane_mut(param).clone_from(&pts);
                                        let _ = self.cmd_tx.push(TransportCmd::SetTrackAutoLane {
                                            track: t,
                                            param,
                                            points: pts.clone(),
                                        });
                                    }
                                }
                            }

                            if primary_down {
                                if let (Some((AutoTarget::Track(drag_t), idx)), Some(pos)) =
                                    (self.dragging_auto_point, latest_pos)
                                {
                                    if drag_t == t && idx < pts.len() {
                                        clip_captured_pointer = true;
                                        let raw_s = x_to_sample(pos.x.clamp(timeline_x, timeline_x + usable_w)) as usize;
                                        let sample = if self.snap_enabled {
                                            ((raw_s as f32 / samples_per_beat).round() * samples_per_beat) as usize
                                        } else {
                                            raw_s
                                        };
                                        let value = (1.0 - ((pos.y - (y_top + top_pad)) / inner_h)).clamp(0.0, 1.0);
                                        pts[idx] = AutoPoint { sample, value };
                                        std::sync::Arc::make_mut(&mut self.telemetry.track_auto)[t].lane_mut(param).clone_from(&pts);
                                        let _ = self.cmd_tx.push(TransportCmd::SetTrackAutoLane {
                                            track: t,
                                            param,
                                            points: pts,
                                        });
                                    }
                                }
                            }
                        }
                    } else {
                        for (d_idx, dclip) in drum_clips_snapshot.iter().enumerate() {
                            if dclip.track >= track_count {
                                continue;
                            }
                            let y_top = tracks_top + (dclip.track as f32) * lane_h;
                            if y_top + 6.0 >= vis.bottom() || y_top + lane_h - 6.0 <= vis.top() {
                                continue;
                            }
                            let s0 = dclip.start_bar as f32 * samples_per_bar;
                            let s1 = (dclip.start_bar + dclip.length_bars) as f32 * samples_per_bar;
                            let cx0 = sample_to_x(s0);
                            let cx1 = sample_to_x(s1);
                            let visible_x0 = cx0.max(timeline_x);
                            let visible_x1 = cx1.min(timeline_x + usable_w);
                            if visible_x1 <= visible_x0 + 2.0 {
                                continue;
                            }

                            let hit_rect = Rect::from_min_max(
                                Pos2::new(visible_x0, (y_top + 6.0).max(vis.top())),
                                Pos2::new(
                                    (visible_x1 + 8.0).min(timeline_x + usable_w),
                                    (y_top + lane_h - 6.0).min(vis.bottom()),
                                ),
                            );
                            let resp = ui.interact(
                                hit_rect,
                                ui.scope_id().with(("drum_clip_box", d_idx)),
                                Sense::click_and_drag(),
                            );

                            let right_edge_x = (cx1 - 14.0).max(cx0 + (cx1 - cx0) * 0.65);

                            if resp.hovered() {
                                clip_captured_pointer = true;
                                if let Some(hp) = resp.hover_pos() {
                                    if hp.x >= right_edge_x {
                                        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                                    } else {
                                        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                                    }
                                }
                            }

                            if resp.clicked() && multi_mod {
                                self.promote_single_to_multi();
                                if let Some(pos) = self.multi_selected_drum_clips.iter().position(|&x| x == d_idx) {
                                    self.multi_selected_drum_clips.remove(pos);
                                } else {
                                    self.multi_selected_drum_clips.push(d_idx);
                                }
                                clip_captured_pointer = true;
                            } else if resp.clicked() || resp.secondary_clicked() || resp.drag_started() {
                                if !alt_held && !(resp.drag_started() && self.multi_selected_drum_clips.contains(&d_idx) && self.multi_clip_count() > 1) {
                                    self.clear_multi_clip_selection();
                                }
                                self.selected_drum_clip_index = Some(d_idx);
                                self.selected_audio_clip_id = None;
                                clip_captured_pointer = true;
                            }

                            if resp.drag_started() {
                                if let Some(pos) = ui.input(|i| i.pointer.press_origin()).or_else(|| resp.interact_pointer_pos()).or(latest_pos) {
                                    self.dragging_midi_clip = None;
                                    self.resizing_midi_clip = None;
                                    self.looping_midi_clip = None;
                                    self.looping_clip_id = None;
                                    self.trimming_clip_edge = None;
                                    self.dragging_clip_offset = None;
                                    self.fading_clip_edge = None;
                                    self.dragging_drum_clip = None;
                                    self.resizing_drum_clip = None;
                                    self.group_loop_anchor = None;
                                    self.group_move_anchor = None;

                                    if alt_held {
                                        self.timeline_marquee_start = Some(pos);
                                        self.clear_multi_clip_selection();
                                    } else if self.multi_selected_drum_clips.contains(&d_idx) && self.multi_clip_count() > 1 {
                                        if pos.x >= right_edge_x {
                                            let end_s = ((dclip.start_bar + dclip.length_bars) as f32 * samples_per_bar) as usize;
                                            self.start_group_loop(end_s);
                                        } else {
                                            let click_s = x_to_sample(pos.x) as usize;
                                            self.start_group_move(click_s);
                                        }
                                    } else if pos.x >= right_edge_x {
                                        self.resizing_drum_clip = Some(d_idx);
                                    } else {
                                        let click_bar = (x_to_sample(pos.x) / samples_per_bar).floor() as usize;
                                        self.dragging_drum_clip =
                                            Some((d_idx, click_bar.saturating_sub(dclip.start_bar)));
                                    }
                                }
                            }

                            let dclip_copy = *dclip;
                            resp.context_menu(|ui| {
                                let slot_i = dclip_copy.pattern_slot % DRUM_BANKS;
                                ui.label(
                                    egui::RichText::new(format!(
                                        "{} ({}B) - TRK {:02}",
                                        SLOT_SHORT[slot_i],
                                        dclip_copy.length_bars,
                                        dclip_copy.track + 1
                                    ))
                                    .monospace()
                                    .size(10.5)
                                    .color(SLOT_BADGE_COLORS[slot_i]),
                                );
                                ui.separator();
                                if ui.button("Loop +2 Bars").clicked() {
                                    let _ = self.cmd_tx.push(TransportCmd::ResizeDrumClip {
                                        index: d_idx,
                                        new_length_bars: (dclip_copy.length_bars + 2).min(64),
                                    });
                                    ui.close();
                                }
                                if dclip_copy.length_bars > 2 && ui.button("Shorten -2 Bars").clicked() {
                                    let _ = self.cmd_tx.push(TransportCmd::ResizeDrumClip {
                                        index: d_idx,
                                        new_length_bars: dclip_copy.length_bars - 2,
                                    });
                                    ui.close();
                                }
                                if ui.button("Edit Pattern in DRUMS Tab...").clicked() {
                                    let _ = self.cmd_tx.push(TransportCmd::SetDrumSlot(slot_i));
                                    let _ = self.cmd_tx.push(TransportCmd::SelectTrack(dclip_copy.track));
                                    self.switch_tab(ScreenTab::Drums);
                                    ui.close();
                                }
                                ui.separator();
                                if ui.button("Delete Drum Clip (Del)").clicked() {
                                    let _ = self.cmd_tx.push(TransportCmd::RemoveDrumClipAt {
                                        track: dclip_copy.track,
                                        bar: dclip_copy.start_bar,
                                    });
                                    self.selected_drum_clip_index = None;
                                    ui.close();
                                }
                            });
                        }

                        // Interactive MIDI Clips: top-right = loop, bottom-right = extend/shorten real space, body = move
                        let midi_clips_snapshot = self.telemetry.midi_clips.clone();
                        for mclip in midi_clips_snapshot.iter() {
                            if mclip.track >= track_count {
                                continue;
                            }
                            let y_top = tracks_top + (mclip.track as f32) * lane_h;
                            if y_top + 6.0 >= vis.bottom() || y_top + lane_h - 6.0 <= vis.top() {
                                continue;
                            }
                            let total_b = mclip.total_bars();
                            let s0 = mclip.start_bar as f32 * samples_per_bar;
                            let s1 = (mclip.start_bar + total_b) as f32 * samples_per_bar;
                            let cx0 = sample_to_x(s0);
                            let cx1 = sample_to_x(s1);
                            let visible_x0 = cx0.max(timeline_x);
                            let visible_x1 = cx1.min(timeline_x + usable_w);
                            if visible_x1 <= visible_x0 + 2.0 {
                                continue;
                            }

                            let hit_rect = Rect::from_min_max(
                                Pos2::new(visible_x0, (y_top + 6.0).max(vis.top())),
                                Pos2::new(
                                    (visible_x1 + 10.0).min(timeline_x + usable_w),
                                    (y_top + lane_h - 6.0).min(vis.bottom()),
                                ),
                            );
                            let resp = ui.interact(
                                hit_rect,
                                ui.scope_id().with(("midi_clip_interact", mclip.id)),
                                Sense::click_and_drag(),
                            );

                            let right_edge_x = (cx1 - 15.0).max(cx0 + (cx1 - cx0) * 0.65);
                            let mid_y = y_top + lane_h * 0.5;

                            if resp.hovered() {
                                clip_captured_pointer = true;
                                if let Some(hp) = resp.hover_pos() {
                                    if hp.x >= right_edge_x {
                                        if hp.y < mid_y {
                                            ui.ctx().set_cursor_icon(egui::CursorIcon::Copy);
                                        } else {
                                            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeEast);
                                        }
                                    } else {
                                        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                                    }
                                }
                            }

                            if resp.double_clicked() && !multi_mod {
                                self.clear_multi_clip_selection();
                                let _ = self.cmd_tx.push(TransportCmd::SelectTrack(mclip.track));
                                self.selected_midi_clip_id = Some(mclip.id);
                                self.show_piano_roll = true;
                                clip_captured_pointer = true;
                            } else if resp.clicked() && multi_mod {
                                self.promote_single_to_multi();
                                if let Some(pos) = self.multi_selected_midi_clips.iter().position(|&x| x == mclip.id) {
                                    self.multi_selected_midi_clips.remove(pos);
                                } else {
                                    self.multi_selected_midi_clips.push(mclip.id);
                                }
                                clip_captured_pointer = true;
                            } else if resp.clicked() || resp.secondary_clicked() || resp.drag_started() {
                                if !alt_held && !(resp.drag_started() && self.multi_selected_midi_clips.contains(&mclip.id) && self.multi_clip_count() > 1) {
                                    self.clear_multi_clip_selection();
                                }
                                self.selected_midi_clip_id = Some(mclip.id);
                                self.selected_drum_clip_index = None;
                                self.selected_audio_clip_id = None;
                                clip_captured_pointer = true;
                            }

                            if resp.drag_started() {
                                if let Some(pos) = ui.input(|i| i.pointer.press_origin()).or_else(|| resp.interact_pointer_pos()).or(latest_pos) {
                                    self.dragging_midi_clip = None;
                                    self.resizing_midi_clip = None;
                                    self.looping_midi_clip = None;
                                    self.dragging_drum_clip = None;
                                    self.resizing_drum_clip = None;
                                    self.looping_clip_id = None;
                                    self.trimming_clip_edge = None;
                                    self.dragging_clip_offset = None;
                                    self.fading_clip_edge = None;
                                    self.group_loop_anchor = None;
                                    self.group_move_anchor = None;

                                    if alt_held {
                                        self.timeline_marquee_start = Some(pos);
                                        self.clear_multi_clip_selection();
                                    } else if self.multi_selected_midi_clips.contains(&mclip.id) && self.multi_clip_count() > 1 {
                                        if pos.x >= right_edge_x {
                                            let end_s = ((mclip.start_bar + mclip.total_bars()) as f32 * samples_per_bar) as usize;
                                            self.start_group_loop(end_s);
                                        } else {
                                            let click_s = x_to_sample(pos.x) as usize;
                                            self.start_group_move(click_s);
                                        }
                                    } else if pos.x >= right_edge_x {
                                        // If clip is currently looped (repeats > 1), right-edge always adjusts loop repeats first
                                        // so shortening a loop NEVER trims the original clip!
                                        if pos.y < mid_y || mclip.repeats > 1 {
                                            self.looping_midi_clip = Some(mclip.id);
                                        } else {
                                            self.resizing_midi_clip = Some(mclip.id);
                                        }
                                    } else {
                                        let click_bar = (x_to_sample(pos.x) / samples_per_bar).floor() as usize;
                                        self.dragging_midi_clip =
                                            Some((mclip.id, click_bar.saturating_sub(mclip.start_bar)));
                                    }
                                }
                            }

                            let mclip_id = mclip.id;
                            let mclip_track = mclip.track;
                            let mclip_name = mclip.name.clone();
                            resp.context_menu(|ui| {
                                ui.label(
                                    egui::RichText::new(&mclip_name)
                                        .monospace()
                                        .size(10.5)
                                        .color(TRACK_COLORS[mclip_track % MAX_TRACKS]),
                                );
                                ui.separator();
                                if ui.button("EDIT").clicked() {
                                    let _ = self.cmd_tx.push(TransportCmd::SelectTrack(mclip_track));
                                    self.selected_midi_clip_id = Some(mclip_id);
                                    self.show_piano_roll = true;
                                    ui.close();
                                }
                                if ui.button("DUPLICATE").clicked() {
                                    let _ = self.cmd_tx.push(TransportCmd::DuplicateMidiClip { id: mclip_id });
                                    ui.close();
                                }
                                if ui.button("DELETE").clicked() {
                                    let _ = self.cmd_tx.push(TransportCmd::RemoveMidiClip { id: mclip_id });
                                    self.selected_midi_clip_id = None;
                                    ui.close();
                                }
                            });
                        }

                        for clip in clips_snapshot.iter() {
                            if clip.track >= track_count {
                                continue;
                            }
                            let y_top = tracks_top + (clip.track as f32) * lane_h;
                            if y_top + 4.0 >= vis.bottom() || y_top + lane_h - 4.0 <= vis.top() {
                                continue;
                            }
                            let cx0 = sample_to_x(clip.timeline_start as f32);
                            let cx1 = sample_to_x(clip.timeline_end() as f32);
                            let clip_w = cx1 - cx0;
                            let visible_x0 = cx0.max(timeline_x);
                            let visible_x1 = cx1.min(timeline_x + usable_w);
                            if visible_x1 <= visible_x0 + 2.0 {
                                continue;
                            }

                            let hit_rect = Rect::from_min_max(
                                Pos2::new((visible_x0 - 4.0).max(timeline_x), (y_top + 4.0).max(vis.top())),
                                Pos2::new(
                                    (visible_x1 + 10.0).min(timeline_x + usable_w),
                                    (y_top + lane_h - 4.0).min(vis.bottom()),
                                ),
                            );
                            let resp = ui.interact(
                                hit_rect,
                                ui.scope_id().with(("audio_clip_top", clip.id)),
                                Sense::click_and_drag(),
                            );

                            let total_len = clip.total_len().max(1) as f32;
                            let fi_x = cx0 + (clip.fade_in_samples as f32 / total_len).clamp(0.0, 0.5) * clip_w;
                            let fo_x = cx1 - (clip.fade_out_samples as f32 / total_len).clamp(0.0, 0.5) * clip_w;

                            let mid_y = y_top + lane_h * 0.52;
                            let loop_edge_x = (cx1 - 18.0).max(cx0 + clip_w * 0.62);
                            let trim_right_x = (cx1 - 14.0).max(cx0 + clip_w * 0.65);
                            let trim_left_x = (cx0 + 14.0).min(cx0 + clip_w * 0.35);

                            // Fade handles sit strictly inside the top bar, left of the top-right loop zone
                            let fi_handle = Rect::from_center_size(
                                Pos2::new(fi_x.max(cx0 + 7.0), y_top + 10.0),
                                Vec2::splat(13.0),
                            );
                            let fo_handle_x = if clip.fade_out_samples == 0 {
                                (cx1 - 26.0).max(cx0 + clip_w * 0.5)
                            } else {
                                fo_x.min(loop_edge_x - 6.0)
                            };
                            let fo_handle = Rect::from_center_size(
                                Pos2::new(fo_handle_x, y_top + 10.0),
                                Vec2::splat(13.0),
                            );

                            let classify_clip_zone = |pt: Pos2| -> u8 {
                                // 1 = top-right LOOP, 2 = bottom-left TRIM, 3 = bottom-right TRIM,
                                // 4 = fade-in, 5 = fade-out, 0 = move body
                                if pt.y < mid_y && pt.x >= loop_edge_x {
                                    1
                                } else if pt.y >= mid_y && pt.x >= trim_right_x {
                                    3
                                } else if pt.y >= mid_y && pt.x <= trim_left_x && clip_w > 22.0 {
                                    2
                                } else if clip_w > 46.0 && pt.y < mid_y && fi_handle.contains(pt) {
                                    4
                                } else if clip_w > 46.0 && pt.y < mid_y && fo_handle.contains(pt) {
                                    5
                                } else {
                                    0
                                }
                            };

                            if resp.hovered() {
                                clip_captured_pointer = true;
                                if let Some(hp) = resp.hover_pos() {
                                    match classify_clip_zone(hp) {
                                        1 => ui.ctx().set_cursor_icon(egui::CursorIcon::Copy),
                                        2 => ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeWest),
                                        3 => ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeEast),
                                        4 | 5 => ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal),
                                        _ => ui.ctx().set_cursor_icon(egui::CursorIcon::Grab),
                                    }
                                }
                            }

                            if resp.clicked() && multi_mod {
                                self.promote_single_to_multi();
                                if let Some(pos) = self.multi_selected_audio_clips.iter().position(|&x| x == clip.id) {
                                    self.multi_selected_audio_clips.remove(pos);
                                } else {
                                    self.multi_selected_audio_clips.push(clip.id);
                                }
                                clip_captured_pointer = true;
                            } else if resp.clicked() || resp.secondary_clicked() || resp.drag_started() {
                                if !alt_held && !(resp.drag_started() && self.multi_selected_audio_clips.contains(&clip.id) && self.multi_clip_count() > 1) {
                                    self.clear_multi_clip_selection();
                                }
                                self.selected_audio_clip_id = Some(clip.id);
                                self.selected_drum_clip_index = None;
                                clip_captured_pointer = true;
                            }

                            if resp.drag_started() {
                                if let Some(pos) = ui.input(|i| i.pointer.press_origin()).or_else(|| resp.interact_pointer_pos()).or(latest_pos) {
                                    self.looping_clip_id = None;
                                    self.trimming_clip_edge = None;
                                    self.dragging_clip_offset = None;
                                    self.fading_clip_edge = None;
                                    self.dragging_drum_clip = None;
                                    self.resizing_drum_clip = None;
                                    self.dragging_midi_clip = None;
                                    self.resizing_midi_clip = None;
                                    self.looping_midi_clip = None;
                                    self.group_loop_anchor = None;
                                    self.group_move_anchor = None;

                                    if alt_held {
                                        self.timeline_marquee_start = Some(pos);
                                        self.clear_multi_clip_selection();
                                    } else if self.multi_selected_audio_clips.contains(&clip.id) && self.multi_clip_count() > 1 {
                                        match classify_clip_zone(pos) {
                                            1 | 3 => {
                                                self.start_group_loop(clip.timeline_end());
                                            }
                                            _ => {
                                                let click_s = x_to_sample(pos.x) as usize;
                                                self.start_group_move(click_s);
                                            }
                                        }
                                    } else {
                                        match classify_clip_zone(pos) {
                                            1 => {
                                                self.looping_clip_id = Some(clip.id);
                                            }
                                            2 => {
                                                self.trimming_clip_edge = Some((clip.id, true));
                                            }
                                            3 => {
                                                // If audio clip is looped (repeats > 1), right-edge adjusts loop repeats first
                                                // so un-looping NEVER cuts the original clip!
                                                if clip.repeats > 1 {
                                                    self.looping_clip_id = Some(clip.id);
                                                } else {
                                                    self.trimming_clip_edge = Some((clip.id, false));
                                                }
                                            }
                                            4 => {
                                                self.fading_clip_edge = Some((clip.id, true));
                                            }
                                            5 => {
                                                self.fading_clip_edge = Some((clip.id, false));
                                            }
                                            _ => {
                                                let click_sample = x_to_sample(pos.x) as usize;
                                                self.dragging_clip_offset =
                                                    Some((clip.id, click_sample.saturating_sub(clip.timeline_start)));
                                            }
                                        }
                                    }
                                }
                            }

                            let clip_copy = clip.clone();
                            resp.context_menu(|ui| {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "REC #{} - TRK {:02}",
                                        clip_copy.id + 1,
                                        clip_copy.track + 1
                                    ))
                                    .monospace()
                                    .size(10.5)
                                    .color(TRACK_COLORS[clip_copy.track % MAX_TRACKS]),
                                );
                                ui.separator();
                                let rev_lbl = if clip_copy.reversed {
                                    "Unreverse Clip (V)"
                                } else {
                                    "Reverse Clip (V)"
                                };
                                if ui.button(rev_lbl).clicked() {
                                    let _ = self.cmd_tx.push(TransportCmd::ToggleAudioClipReverse(clip_copy.id));
                                    ui.close();
                                }
                                if ui.button("Split Clip at Playhead (S)").clicked() {
                                    let _ = self.cmd_tx.push(TransportCmd::SplitAudioClip {
                                        id: clip_copy.id,
                                        split_sample: self.telemetry.playhead,
                                    });
                                    ui.close();
                                }
                                if ui.button("Duplicate Clip (Ctrl+D)").clicked() {
                                    let _ = self.cmd_tx.push(TransportCmd::DuplicateAudioClip { id: clip_copy.id });
                                    ui.close();
                                }
                                if clip_copy.fade_in_samples > 0 || clip_copy.fade_out_samples > 0 {
                                    if ui.button("Reset Clip Fades").clicked() {
                                        let _ = self.cmd_tx.push(TransportCmd::SetAudioClipFades {
                                            id: clip_copy.id,
                                            fade_in: 0,
                                            fade_out: 0,
                                        });
                                        ui.close();
                                    }
                                }
                                ui.separator();
                                if ui.button("Copy Clip (Ctrl+C)").clicked() {
                                    self.copied_audio_clip = Some(clip_copy.clone());
                                    self.set_banner("CLIP COPIED");
                                    ui.close();
                                }
                                if ui.button("Delete Clip (Del)").clicked() {
                                    let _ = self.cmd_tx.push(TransportCmd::DeleteAudioClip(clip_copy.id));
                                    if self.selected_audio_clip_id == Some(clip_copy.id) {
                                        self.selected_audio_clip_id = None;
                                    }
                                    ui.close();
                                }
                            });
                        }

                        if primary_down {
                            if let Some(pos) = latest_pos {
                                if let Some(m_start) = self.timeline_marquee_start {
                                    clip_captured_pointer = true;
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
                                    let mrect = Rect::from_two_pos(m_start, pos);
                                    self.multi_selected_audio_clips.clear();
                                    self.multi_selected_drum_clips.clear();
                                    self.multi_selected_midi_clips.clear();
                                    for clip in clips_snapshot.iter() {
                                        if clip.track >= track_count { continue; }
                                        let y_top = tracks_top + (clip.track as f32) * lane_h;
                                        let cx0 = sample_to_x(clip.timeline_start as f32);
                                        let cx1 = sample_to_x(clip.timeline_end() as f32);
                                        let crect = Rect::from_min_max(Pos2::new(cx0, y_top + 4.0), Pos2::new(cx1, y_top + lane_h - 4.0));
                                        if mrect.intersects(crect) {
                                            self.multi_selected_audio_clips.push(clip.id);
                                        }
                                    }
                                    for (d_idx, dclip) in drum_clips_snapshot.iter().enumerate() {
                                        if dclip.track >= track_count { continue; }
                                        let y_top = tracks_top + (dclip.track as f32) * lane_h;
                                        let cx0 = sample_to_x(dclip.start_bar as f32 * samples_per_bar);
                                        let cx1 = sample_to_x((dclip.start_bar + dclip.length_bars) as f32 * samples_per_bar);
                                        let crect = Rect::from_min_max(Pos2::new(cx0, y_top + 6.0), Pos2::new(cx1, y_top + lane_h - 6.0));
                                        if mrect.intersects(crect) {
                                            self.multi_selected_drum_clips.push(d_idx);
                                        }
                                    }
                                    for mclip in midi_clips_snapshot.iter() {
                                        if mclip.track >= track_count { continue; }
                                        let y_top = tracks_top + (mclip.track as f32) * lane_h;
                                        let cx0 = sample_to_x(mclip.start_bar as f32 * samples_per_bar);
                                        let cx1 = sample_to_x((mclip.start_bar + mclip.total_bars()) as f32 * samples_per_bar);
                                        let crect = Rect::from_min_max(Pos2::new(cx0, y_top + 6.0), Pos2::new(cx1, y_top + lane_h - 6.0));
                                        if mrect.intersects(crect) {
                                            self.multi_selected_midi_clips.push(mclip.id);
                                        }
                                    }
                                } else if let Some((anchor_end_s, ref a_orig, ref d_orig, ref m_orig)) = self.group_loop_anchor {
                                    clip_captured_pointer = true;
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::Copy);
                                    let ptr_s = x_to_sample(pos.x) as usize;
                                    let delta_s = ptr_s as isize - anchor_end_s as isize;
                                    let delta_b = (delta_s as f32 / samples_per_bar).round() as isize;
                                    for &(aid, orig_reps) in a_orig {
                                        if let Some(clip) = clips_snapshot.iter().find(|c| c.id == aid) {
                                            let base_len = clip.cycle_len().max(1);
                                            let orig_total = base_len * orig_reps.max(1);
                                            let desired = (orig_total as isize + delta_s).max(base_len as isize) as usize;
                                            let new_reps = ((desired as f32 / base_len as f32).round() as usize).clamp(1, 4096);
                                            if new_reps != clip.repeats {
                                                let _ = self.cmd_tx.push(TransportCmd::SetAudioClipRepeats { id: aid, repeats: new_reps });
                                            }
                                        }
                                    }
                                    for &(mid, orig_reps) in m_orig {
                                        if let Some(mclip) = midi_clips_snapshot.iter().find(|c| c.id == mid) {
                                            let base_b = mclip.length_bars.max(1);
                                            let orig_total_b = base_b * orig_reps.max(1);
                                            let desired_b = (orig_total_b as isize + delta_b).max(base_b as isize) as usize;
                                            let new_reps = ((desired_b as f32 / base_b as f32).round() as usize).clamp(1, 4096);
                                            if new_reps != mclip.repeats.max(1) {
                                                let _ = self.cmd_tx.push(TransportCmd::SetMidiClipRepeats { id: mid, repeats: new_reps });
                                            }
                                        }
                                    }
                                    for &(didx, orig_len) in d_orig {
                                        if let Some(dclip) = drum_clips_snapshot.get(didx) {
                                            let new_len = (orig_len as isize + delta_b).clamp(1, 4096) as usize;
                                            if new_len != dclip.length_bars {
                                                let _ = self.cmd_tx.push(TransportCmd::ResizeDrumClip { index: didx, new_length_bars: new_len });
                                            }
                                        }
                                    }
                                } else if let Some((anchor_s, ref a_orig, ref d_orig, ref m_orig)) = self.group_move_anchor {
                                    clip_captured_pointer = true;
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                                    let ptr_s = x_to_sample(pos.x) as usize;
                                    let raw_delta_s = ptr_s as isize - anchor_s as isize;
                                    let delta_s = if self.snap_enabled {
                                        ((raw_delta_s as f32 / samples_per_beat).round() * samples_per_beat) as isize
                                    } else {
                                        raw_delta_s
                                    };
                                    let delta_b = (raw_delta_s as f32 / samples_per_bar).round() as isize;
                                    for &(aid, orig_trk, orig_start) in a_orig {
                                        let new_start = (orig_start as isize + delta_s).max(0) as usize;
                                        if clips_snapshot.iter().find(|c| c.id == aid).map(|c| c.timeline_start != new_start).unwrap_or(false) {
                                            let _ = self.cmd_tx.push(TransportCmd::MoveAudioClip { id: aid, new_track: orig_trk, new_start });
                                        }
                                    }
                                    for &(mid, orig_trk, orig_bar) in m_orig {
                                        let new_bar = (orig_bar as isize + delta_b).max(0) as usize;
                                        if midi_clips_snapshot.iter().find(|c| c.id == mid).map(|c| c.start_bar != new_bar).unwrap_or(false) {
                                            let _ = self.cmd_tx.push(TransportCmd::MoveMidiClip { id: mid, new_track: orig_trk, new_start_bar: new_bar });
                                        }
                                    }
                                    for &(didx, orig_trk, orig_bar) in d_orig {
                                        let new_bar = (orig_bar as isize + delta_b).max(0) as usize;
                                        if drum_clips_snapshot.get(didx).map(|c| c.start_bar != new_bar).unwrap_or(false) {
                                            let _ = self.cmd_tx.push(TransportCmd::MoveDrumClip { index: didx, new_track: orig_trk, new_start_bar: new_bar });
                                        }
                                    }
                                } else if let Some(d_idx) = self.resizing_drum_clip {
                                    clip_captured_pointer = true;
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                                    if let Some(dclip) = drum_clips_snapshot.get(d_idx) {
                                        let pointer_bar = (x_to_sample(pos.x) / samples_per_bar).round() as usize;
                                        let desired_len = pointer_bar.saturating_sub(dclip.start_bar).max(1);
                                        if desired_len != dclip.length_bars {
                                            let _ = self.cmd_tx.push(TransportCmd::ResizeDrumClip {
                                                index: d_idx,
                                                new_length_bars: desired_len,
                                            });
                                        }
                                    }
                                } else if let Some((d_idx, bar_offset)) = self.dragging_drum_clip {
                                    clip_captured_pointer = true;
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                                    if d_idx < drum_clips_snapshot.len() {
                                        let pointer_bar = (x_to_sample(pos.x) / samples_per_bar).round() as usize;
                                        let new_start_bar = pointer_bar.saturating_sub(bar_offset);
                                        let new_track = (((pos.y - tracks_top) / lane_h).floor().max(0.0) as usize)
                                            .min(track_count - 1);
                                        let _ = self.cmd_tx.push(TransportCmd::MoveDrumClip {
                                            index: d_idx,
                                            new_track,
                                            new_start_bar,
                                        });
                                    }
                                } else if let Some(m_id) = self.looping_midi_clip {
                                    clip_captured_pointer = true;
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::Copy);
                                    if let Some(mclip) = midi_clips_snapshot.iter().find(|c| c.id == m_id) {
                                        let pointer_bar = (x_to_sample(pos.x) / samples_per_bar).round() as usize;
                                        let base_b = mclip.length_bars.max(1);
                                        let desired_total = pointer_bar.saturating_sub(mclip.start_bar).max(base_b);
                                        let desired_reps = ((desired_total as f32 / base_b as f32).round() as usize).clamp(1, 4096);
                                        if desired_reps != mclip.repeats.max(1) {
                                            let _ = self.cmd_tx.push(TransportCmd::SetMidiClipRepeats {
                                                id: m_id,
                                                repeats: desired_reps,
                                            });
                                        }
                                    }
                                } else if let Some(m_id) = self.resizing_midi_clip {
                                    clip_captured_pointer = true;
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeEast);
                                    if let Some(mclip) = midi_clips_snapshot.iter().find(|c| c.id == m_id) {
                                        let pointer_bar = (x_to_sample(pos.x) / samples_per_bar).round() as usize;
                                        let reps = mclip.repeats.max(1);
                                        let desired_total = pointer_bar.saturating_sub(mclip.start_bar).max(reps);
                                        let desired_len = (desired_total / reps).clamp(1, 256);
                                        if desired_len != mclip.length_bars {
                                            let _ = self.cmd_tx.push(TransportCmd::ResizeMidiClip {
                                                id: m_id,
                                                new_length_bars: desired_len,
                                            });
                                        }
                                    }
                                } else if let Some((m_id, bar_offset)) = self.dragging_midi_clip {
                                    clip_captured_pointer = true;
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                                    let pointer_bar = (x_to_sample(pos.x) / samples_per_bar).round() as usize;
                                    let new_start_bar = pointer_bar.saturating_sub(bar_offset);
                                    let new_track = (((pos.y - tracks_top) / lane_h).floor().max(0.0) as usize)
                                        .min(track_count - 1);
                                    let _ = self.cmd_tx.push(TransportCmd::MoveMidiClip {
                                        id: m_id,
                                        new_track,
                                        new_start_bar,
                                    });
                                } else if let Some((fade_id, is_fade_in)) = self.fading_clip_edge {
                                    clip_captured_pointer = true;
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                                    if let Some(clip) = clips_snapshot.iter().find(|c| c.id == fade_id) {
                                        let pointer_sample = x_to_sample(pos.x) as usize;
                                        let max_fade = clip.total_len() / 2;
                                        if is_fade_in {
                                            let new_fi =
                                                pointer_sample.saturating_sub(clip.timeline_start).min(max_fade);
                                            let _ = self.cmd_tx.push(TransportCmd::SetAudioClipFades {
                                                id: clip.id,
                                                fade_in: new_fi,
                                                fade_out: clip.fade_out_samples,
                                            });
                                        } else {
                                            let new_fo =
                                                clip.timeline_end().saturating_sub(pointer_sample).min(max_fade);
                                            let _ = self.cmd_tx.push(TransportCmd::SetAudioClipFades {
                                                id: clip.id,
                                                fade_in: clip.fade_in_samples,
                                                fade_out: new_fo,
                                            });
                                        }
                                    }
                                } else if let Some((trim_id, is_left)) = self.trimming_clip_edge {
                                    clip_captured_pointer = true;
                                    ui.ctx().set_cursor_icon(if is_left {
                                        egui::CursorIcon::ResizeWest
                                    } else {
                                        egui::CursorIcon::ResizeEast
                                    });
                                    if let Some(clip) = clips_snapshot.iter().find(|c| c.id == trim_id) {
                                        let raw_ptr = x_to_sample(pos.x);
                                        let pointer_sample = if self.snap_enabled {
                                            ((raw_ptr / samples_per_beat).round() * samples_per_beat) as usize
                                        } else {
                                            raw_ptr as usize
                                        };
                                        let cur_cycle = clip.cycle_len();
                                        let max_total_src = if !clip.samples.is_empty() {
                                            clip.samples.len()
                                        } else {
                                            MAX_SAMPLES
                                        };
                                        const MIN_TRIM: usize = 256;
                                        if is_left {
                                            // Non-destructive left-edge trim (can shorten OR un-trim back to source_start == 0)
                                            let cur_end = clip.timeline_start + cur_cycle;
                                            let earliest_tl = clip.timeline_start.saturating_sub(clip.source_start);
                                            let latest_tl = cur_end.saturating_sub(MIN_TRIM);
                                            let new_tl = pointer_sample.clamp(earliest_tl, latest_tl);
                                            let delta_isize = new_tl as isize - clip.timeline_start as isize;
                                            let new_src_start = (clip.source_start as isize + delta_isize)
                                                .clamp(0, max_total_src.saturating_sub(MIN_TRIM) as isize)
                                                as usize;
                                            let new_src_len = (cur_cycle as isize - delta_isize)
                                                .clamp(MIN_TRIM as isize, max_total_src.saturating_sub(new_src_start) as isize)
                                                as usize;
                                            if new_tl != clip.timeline_start
                                                || new_src_start != clip.source_start
                                                || new_src_len != cur_cycle
                                            {
                                                let _ = self.cmd_tx.push(TransportCmd::TrimAudioClip {
                                                    id: clip.id,
                                                    new_source_start: new_src_start,
                                                    new_source_len: new_src_len,
                                                    new_timeline_start: new_tl,
                                                });
                                            }
                                        } else {
                                            // Non-destructive right-edge trim (shortens or restores cycle length)
                                            let reps = clip.repeats.max(1);
                                            let max_cycle = max_total_src.saturating_sub(clip.source_start).max(MIN_TRIM);
                                            let desired_total = pointer_sample.saturating_sub(clip.timeline_start);
                                            let new_src_len = (desired_total / reps).clamp(MIN_TRIM, max_cycle);
                                            if new_src_len != cur_cycle {
                                                let _ = self.cmd_tx.push(TransportCmd::TrimAudioClip {
                                                    id: clip.id,
                                                    new_source_start: clip.source_start,
                                                    new_source_len: new_src_len,
                                                    new_timeline_start: clip.timeline_start,
                                                });
                                            }
                                        }
                                    }
                                } else if let Some(loop_id) = self.looping_clip_id {
                                    clip_captured_pointer = true;
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::Copy);
                                    if let Some(clip) = clips_snapshot.iter().find(|c| c.id == loop_id) {
                                        let base_len = clip.cycle_len();
                                        let pointer_sample = x_to_sample(pos.x) as usize;
                                        let desired_total =
                                            pointer_sample.saturating_sub(clip.timeline_start).max(base_len);
                                        let new_repeats = ((desired_total as f32 / base_len as f32).round()
                                            as usize)
                                            .clamp(1, 4096);
                                        if new_repeats != clip.repeats {
                                            let _ = self.cmd_tx.push(TransportCmd::SetAudioClipRepeats {
                                                id: clip.id,
                                                repeats: new_repeats,
                                            });
                                        }
                                    }
                                } else if let Some((drag_id, offset_s)) = self.dragging_clip_offset {
                                    clip_captured_pointer = true;
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                                    if let Some(clip) = clips_snapshot.iter().find(|c| c.id == drag_id) {
                                        let pointer_sample = x_to_sample(pos.x) as usize;
                                        let raw_start = pointer_sample.saturating_sub(offset_s) as f32;
                                        let snapped_start = if self.snap_enabled {
                                            ((raw_start / samples_per_beat).round() * samples_per_beat) as usize
                                        } else {
                                            raw_start as usize
                                        };
                                        let new_track = (((pos.y - tracks_top) / lane_h).floor().max(0.0) as usize)
                                            .min(track_count - 1);
                                        let _ = self.cmd_tx.push(TransportCmd::MoveAudioClip {
                                            id: clip.id,
                                            new_track,
                                            new_start: snapped_start,
                                        });
                                    }
                                }
                            }
                        }
                    }

                    if !clip_captured_pointer
                        && !self.automation_mode
                        && !secondary_clicked_now
                        && tl_resp.double_clicked()
                    {
                        if let Some(pos) = tl_resp.interact_pointer_pos() {
                            if timeline_rect.contains(pos) && pos.y >= tracks_top {
                                let t_idx = (((pos.y - tracks_top) / lane_h).floor().max(0.0) as usize)
                                    .min(track_count - 1);
                                if self.telemetry.track_roles[t_idx] == TrackRole::Midi {
                                    let bar_idx = (x_to_sample(pos.x.clamp(timeline_x, timeline_x + usable_w)) / samples_per_bar).floor() as usize;
                                    let _ = self.cmd_tx.push(TransportCmd::SelectTrack(t_idx));
                                    let _ = self.cmd_tx.push(TransportCmd::CreateMidiClip {
                                        track: t_idx,
                                        start_bar: bar_idx,
                                        length_bars: 4,
                                    });
                                    self.show_piano_roll = true;
                                }
                            }
                        }
                    } else if !clip_captured_pointer
                        && !self.automation_mode
                        && alt_held
                        && tl_resp.drag_started()
                    {
                        if let Some(pos) = ui.input(|i| i.pointer.press_origin()).or_else(|| tl_resp.interact_pointer_pos()) {
                            if timeline_rect.contains(pos) && pos.y >= tracks_top {
                                self.timeline_marquee_start = Some(pos);
                                self.clear_multi_clip_selection();
                                self.selected_audio_clip_id = None;
                                self.selected_drum_clip_index = None;
                                self.selected_midi_clip_id = None;
                            }
                        }
                    } else if !clip_captured_pointer
                        && !any_pointer_pressed_this_frame
                        && !secondary_clicked_now
                        && (tl_resp.clicked() || tl_resp.dragged())
                    {
                        if tl_resp.clicked() {
                            self.selected_audio_clip_id = None;
                            self.selected_drum_clip_index = None;
                            self.selected_midi_clip_id = None;
                            self.clear_multi_clip_selection();
                        }
                        if let Some(pos) = tl_resp.interact_pointer_pos() {
                            if timeline_rect.contains(pos) {
                                let raw_sample = x_to_sample(pos.x.clamp(timeline_x, timeline_x + usable_w));
                                let target_sample = if self.snap_enabled {
                                    ((raw_sample / samples_per_beat).round() * samples_per_beat) as usize
                                } else {
                                    raw_sample as usize
                                };
                                let _ = self.cmd_tx.push(TransportCmd::Seek(target_sample));
                            }
                        }
                    }
                }

                if !self.automation_mode && !pointer_over_bottom_bar && tl_resp.secondary_clicked() {
                    if let Some(pos) = tl_resp.interact_pointer_pos() {
                        let t_clicked = (((pos.y - tracks_top) / lane_h).floor() as usize).min(track_count - 1);
                        let bar_clicked = (x_to_sample(pos.x.clamp(timeline_x, timeline_x + usable_w)) / samples_per_bar).floor() as usize;
                        self.context_menu_target = Some((t_clicked, bar_clicked));
                    }
                }
                tl_resp.context_menu(|ui| {
                    if let Some((t_idx, bar_idx)) = self.context_menu_target {
                        ui.label(
                            egui::RichText::new(format!("TRK {:02} - BAR {}", t_idx + 1, bar_idx + 1))
                                .monospace()
                                .size(10.5)
                                .color(TRACK_COLORS[t_idx % MAX_TRACKS]),
                        );
                        ui.separator();

                        if let Some(sel_id) = self.selected_audio_clip_id {
                            if let Some(c) = self.telemetry.audio_clips.iter().find(|c| c.id == sel_id).cloned() {
                                let rev_lbl = if c.reversed {
                                    "Unreverse Clip (V)"
                                } else {
                                    "Reverse Clip (V)"
                                };
                                if ui.button(rev_lbl).clicked() {
                                    let _ = self.cmd_tx.push(TransportCmd::ToggleAudioClipReverse(c.id));
                                    ui.close();
                                }
                                if ui.button("Split Clip at Playhead (S)").clicked() {
                                    let _ = self.cmd_tx.push(TransportCmd::SplitAudioClip {
                                        id: c.id,
                                        split_sample: self.telemetry.playhead,
                                    });
                                    ui.close();
                                }
                                if ui.button("Duplicate Clip in Next Free Space (Ctrl+D)").clicked() {
                                    let _ = self.cmd_tx.push(TransportCmd::DuplicateAudioClip { id: c.id });
                                    ui.close();
                                }
                                if c.fade_in_samples > 0 || c.fade_out_samples > 0 {
                                    if ui.button("Reset Clip Fades").clicked() {
                                        let _ = self.cmd_tx.push(TransportCmd::SetAudioClipFades {
                                            id: c.id,
                                            fade_in: 0,
                                            fade_out: 0,
                                        });
                                        ui.close();
                                    }
                                }
                                ui.separator();
                                if ui.button("Loop Clip +1 Repeat").clicked() {
                                    let _ = self.cmd_tx.push(TransportCmd::SetAudioClipRepeats {
                                        id: c.id,
                                        repeats: (c.repeats + 1).min(64),
                                    });
                                    ui.close();
                                }
                                if c.repeats > 1 && ui.button("Loop Clip -1 Repeat").clicked() {
                                    let _ = self.cmd_tx.push(TransportCmd::SetAudioClipRepeats {
                                        id: c.id,
                                        repeats: c.repeats - 1,
                                    });
                                    ui.close();
                                }
                                if ui.button("Copy Selected Audio Clip (Ctrl+C)").clicked() {
                                    self.copied_audio_clip = Some(c);
                                    self.set_banner("CLIP COPIED");
                                    ui.close();
                                }
                            }
                        }
                        if let Some(copied) = self.copied_audio_clip.clone() {
                            if ui.button("Paste Audio Clip Here (Ctrl+V)").clicked() {
                                let target_s = (bar_idx as f32 * samples_per_bar) as usize;
                                let _ = self.cmd_tx.push(TransportCmd::PasteAudioClip {
                                    clip: copied,
                                    target_track: t_idx,
                                    target_start: target_s,
                                });
                                ui.close();
                            }
                            ui.separator();
                        }

                        if self.telemetry.track_roles[t_idx] == TrackRole::Midi {
                            if ui.button("ADD MIDI CLIP").clicked() {
                                let _ = self.cmd_tx.push(TransportCmd::SelectTrack(t_idx));
                                let _ = self.cmd_tx.push(TransportCmd::CreateMidiClip {
                                    track: t_idx,
                                    start_bar: bar_idx,
                                    length_bars: 4,
                                });
                                self.show_piano_roll = true;
                                ui.close();
                            }
                            ui.separator();
                            let active_slot = self.drum_active_slot % DRUM_BANKS;
                            let slot_letters = ["A", "B", "C", "D"];
                            if ui.button(format!("ADD DRUM {}", slot_letters[active_slot])).clicked() {
                                let _ = self.cmd_tx.push(TransportCmd::AddDrumClip(DrumClip {
                                    track: t_idx,
                                    start_bar: bar_idx,
                                    length_bars: 1,
                                    pattern_slot: active_slot,
                                }));
                                ui.close();
                            }
                            for (s_i, s_let) in slot_letters.iter().enumerate() {
                                if s_i != active_slot {
                                    if ui.button(format!("ADD DRUM {}", s_let)).clicked() {
                                        let _ = self.cmd_tx.push(TransportCmd::AddDrumClip(DrumClip {
                                            track: t_idx,
                                            start_bar: bar_idx,
                                            length_bars: 1,
                                            pattern_slot: s_i,
                                        }));
                                        ui.close();
                                    }
                                }
                            }
                            ui.separator();
                            if ui.button("OPEN DRUMS").clicked() {
                                let _ = self.cmd_tx.push(TransportCmd::SelectTrack(t_idx));
                                self.switch_tab(ScreenTab::Drums);
                                ui.close();
                            }
                        } else {
                            if ui.button("SET MIDI").clicked() {
                                let _ = self.cmd_tx.push(TransportCmd::SelectTrack(t_idx));
                                self.apply_track_role_change(t_idx, TrackRole::Midi);
                                self.show_piano_roll = true;
                                ui.close();
                            }
                        }
                        if let Some(sel_id) = self.selected_audio_clip_id {
                            if ui.button("Delete Selected Audio Clip").clicked() {
                                let _ = self.cmd_tx.push(TransportCmd::DeleteAudioClip(sel_id));
                                self.selected_audio_clip_id = None;
                                ui.close();
                            }
                        }
                    }
                });

                let first_bar = (view_start_samples / samples_per_bar).floor().max(0.0) as usize;
                let last_bar = ((view_start_samples + view_samples) / samples_per_bar).ceil().max(0.0) as usize;
                let bar_px = (samples_per_bar / view_samples) * usable_w;
                let show_beats = bar_px >= 28.0;
                let show_eighths = bar_px >= 130.0;
                let show_sixteenths = bar_px >= 260.0;
                let bar_step = if bar_px < 10.0 {
                    4
                } else if bar_px < 20.0 {
                    2
                } else {
                    1
                };
                let alt_bar_shade = if th.dark {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 5)
                } else {
                    Color32::from_rgba_unmultiplied(0, 0, 0, 7)
                };

                for bar in first_bar..=last_bar {
                    let bar_sample = bar as f32 * samples_per_bar;
                    let gx = sample_to_x(bar_sample);
                    // Alternating subtle bar shading for instant visual bar counting
                    if bar % 2 == 1 && bar_px >= 12.0 {
                        let gx1 = sample_to_x(bar_sample + samples_per_bar);
                        let sx0 = gx.max(timeline_x);
                        let sx1 = gx1.min(timeline_x + usable_w);
                        if sx1 > sx0 {
                            tp.rect_filled(
                                Rect::from_min_max(Pos2::new(sx0, tracks_top), Pos2::new(sx1, rect.bottom())),
                                0.0,
                                alt_bar_shade,
                            );
                        }
                    }
                    if gx >= timeline_x - 2.0 && gx <= timeline_x + usable_w + 2.0 {
                        let is_major = bar % bar_step == 0;
                        tp.line_segment(
                            [
                                Pos2::new(gx, tracks_top),
                                Pos2::new(gx, rect.bottom()),
                            ],
                            Stroke::new(
                                if is_major { 1.1 } else { 0.8 },
                                if is_major {
                                    Color32::from_rgba_unmultiplied(150, 160, 178, if th.dark { 62 } else { 70 })
                                } else {
                                    Color32::from_rgba_unmultiplied(120, 130, 148, if th.dark { 28 } else { 36 })
                                },
                            ),
                        );
                    }

                    if show_beats {
                        let sub_divs = if show_sixteenths { 16 } else if show_eighths { 8 } else { 4 };
                        let sub_step = samples_per_bar / sub_divs as f32;
                        for sub in 1..sub_divs {
                            let is_beat = (sub * 4) % sub_divs == 0;
                            let bx = sample_to_x(bar_sample + sub as f32 * sub_step);
                            if bx >= timeline_x && bx <= timeline_x + usable_w {
                                tp.line_segment(
                                    [Pos2::new(bx, tracks_top), Pos2::new(bx, rect.bottom())],
                                    Stroke::new(
                                        if is_beat { 0.85 } else { 0.5 },
                                        if is_beat {
                                            Color32::from_rgba_unmultiplied(125, 135, 152, if th.dark { 34 } else { 40 })
                                        } else {
                                            Color32::from_rgba_unmultiplied(110, 120, 138, if th.dark { 17 } else { 22 })
                                        },
                                    ),
                                );
                            }
                        }
                    }
                }

                if self.automation_mode {
                    let m_tl_rect = Rect::from_min_max(
                        Pos2::new(timeline_x, master_top),
                        Pos2::new(timeline_x + usable_w, tracks_top),
                    );
                    let m_param = self.master_auto_param;
                    let pts = self.telemetry.master_auto.lane(m_param);
                    let active_norm = eval_automation_lane(pts, self.telemetry.playhead)
                        .unwrap_or_else(|| m_param.default_norm());
                    let lbl = format!("{}: {}", m_param.label(), m_param.format_real(active_norm));
                    let dragged_m = match self.dragging_auto_point {
                        Some((AutoTarget::Master, idx)) => Some(idx),
                        _ => None,
                    };
                    Self::draw_automation_curve(
                        &tp,
                        m_tl_rect,
                        timeline_x,
                        usable_w,
                        view_start_samples,
                        view_samples,
                        pts,
                        m_param.default_norm(),
                        TE_ORANGE,
                        self.telemetry.master_auto.enabled,
                        self.telemetry.playhead,
                        Some(lbl),
                        dragged_m,
                        |n| m_param.format_real(n),
                    );
                }

                if self.telemetry.loop_end > self.telemetry.loop_start {
                    let x_in = sample_to_x(self.telemetry.loop_start as f32);
                    let x_out = sample_to_x(self.telemetry.loop_end as f32);
                    let bar_col = if self.telemetry.loop_enabled {
                        TE_CYAN
                    } else {
                        Color32::from_gray(90)
                    };
                    let area_col = if self.telemetry.loop_enabled {
                        Color32::from_rgba_unmultiplied(76, 224, 255, 22)
                    } else {
                        Color32::from_rgba_unmultiplied(255, 255, 255, 10)
                    };
                    tp.rect_filled(
                        Rect::from_min_max(Pos2::new(x_in, rect.top()), Pos2::new(x_out, master_top)),
                        2.0,
                        bar_col,
                    );
                    tp.rect_filled(
                        Rect::from_min_max(Pos2::new(x_in, tracks_top), Pos2::new(x_out, rect.bottom())),
                        0.0,
                        area_col,
                    );
                }

                let clip_alpha_scale = if self.automation_mode { 0.35 } else { 1.0 };

                for t in 0..track_count {
                    let y_top = tracks_top + (t as f32) * lane_h;
                    let lane_rect = Rect::from_min_size(Pos2::new(rect.left(), y_top), Vec2::new(rect.width(), lane_h));
                    let is_active = self.telemetry.active_track == t;
                    let is_armed = self.telemetry.armed_tracks[t];
                    let t_color = TRACK_COLORS[t % MAX_TRACKS];

                    if is_armed {
                        p.rect_filled(
                            lane_rect,
                            0.0,
                            Color32::from_rgba_unmultiplied(t_color.r(), t_color.g(), t_color.b(), 26),
                        );
                    } else if is_active {
                        p.rect_filled(
                            lane_rect,
                            0.0,
                            Color32::from_rgba_unmultiplied(t_color.r(), t_color.g(), t_color.b(), 14),
                        );
                    }
                    p.line_segment(
                        [Pos2::new(rect.left(), y_top + lane_h), Pos2::new(rect.right(), y_top + lane_h)],
                        Stroke::new(1.0, Color32::from_gray(38)),
                    );

                    p.rect_filled(
                        Rect::from_min_size(Pos2::new(rect.left() + 2.0, y_top + 4.0), Vec2::new(4.0, lane_h - 8.0)),
                        2.0,
                        if is_active || is_armed {
                            t_color
                        } else {
                            Color32::from_rgba_unmultiplied(t_color.r(), t_color.g(), t_color.b(), 110)
                        },
                    );

                    let header_rect = Rect::from_min_size(
                        Pos2::new(rect.left() + 12.0, y_top + 5.0),
                        Vec2::new(header_w - 18.0, lane_h - 10.0),
                    );
                    ui.scope_builder(egui::UiBuilder::new().max_rect(header_rect), |ui| {
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                let label_color = if is_active || is_armed {
                                    t_color
                                } else {
                                    Color32::from_rgba_unmultiplied(t_color.r(), t_color.g(), t_color.b(), 190)
                                };
                                let lbl = ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(&self.telemetry.track_names[t])
                                            .monospace()
                                            .size(11.5)
                                            .color(label_color),
                                    )
                                    .sense(Sense::click()),
                                );
                                if lbl.double_clicked() {
                                    self.renaming_track = Some(t);
                                    self.rename_track_buf = self.telemetry.track_names[t].clone();
                                } else if lbl.clicked() {
                                    let _ = self.cmd_tx.push(TransportCmd::SelectTrack(t));
                                    self.rack_selected_track = t;
                                }

                                // Compact role badge right on the track header (STD / VOX / INST / MIDI)
                                let tr_role = self.telemetry.track_roles[t];
                                let role_c = match tr_role {
                                    TrackRole::Standard => Color32::from_gray(145),
                                    TrackRole::Vocal => TE_VIOLET,
                                    TrackRole::Instrument => TE_ORANGE,
                                    TrackRole::Midi => TE_CYAN,
                                };
                                let role_btn = ui.add(
                                    egui::Button::new(
                                        egui::RichText::new(tr_role.label())
                                            .monospace()
                                            .strong()
                                            .size(9.5)
                                            .color(if tr_role == TrackRole::Standard {
                                                th.text_muted
                                            } else {
                                                Color32::from_rgb(12, 14, 18)
                                            }),
                                    )
                                    .fill(if tr_role == TrackRole::Standard {
                                        th.surface_alt
                                    } else {
                                        role_c
                                    })
                                    .stroke(Stroke::new(1.0, role_c))
                                    .corner_radius(4.0)
                                    .min_size(Vec2::new(34.0, 17.0)),
                                );
                                if role_btn.clicked() {
                                    let next_r = tr_role.next();
                                    let _ = self.cmd_tx.push(TransportCmd::SelectTrack(t));
                                    self.rack_selected_track = t;
                                    self.apply_track_role_change(t, next_r);
                                    if next_r == TrackRole::Midi {
                                        self.show_piano_roll = true;
                                    }
                                }

                                if self.automation_mode {
                                    let auto_on = self.telemetry.track_auto[t].enabled;
                                    if Self::te_button(ui, if auto_on { "ON" } else { "OFF" }, auto_on, TE_VIOLET)
                                        .clicked()
                                    {
                                        let _ = self.cmd_tx.push(TransportCmd::ToggleTrackAuto(t));
                                    }
                                    let cur_p = self.track_auto_param[t];
                                    if Self::te_button(ui, "X", false, TE_CORAL).clicked() {
                                        let _ = self
                                            .cmd_tx
                                            .push(TransportCmd::ClearTrackAutoLane { track: t, param: cur_p });
                                    }
                                } else {
                                    let fx = self.track_fx_ui[t];
                                    if fx.delay_enabled
                                        || fx.reverb_enabled
                                        || fx.chorus_enabled
                                        || fx.chip_enabled
                                    {
                                        ui.label(
                                            egui::RichText::new("FX")
                                                .monospace()
                                                .size(8.5)
                                                .color(TE_VIOLET),
                                        );
                                    }
                                    if self.telemetry.track_auto[t].enabled {
                                        ui.label(
                                            egui::RichText::new("A")
                                                .monospace()
                                                .size(8.5)
                                                .color(TE_AMBER),
                                        );
                                    }
                                }
                            });

                            ui.add_space(2.0);

                            if self.automation_mode {
                                let cur_p = self.track_auto_param[t];
                                egui::ComboBox::from_id_salt(("track_auto_combo", t))
                                    .selected_text(
                                        egui::RichText::new(cur_p.label())
                                            .monospace()
                                            .size(10.0)
                                            .color(Color32::WHITE),
                                    )
                                    .width(header_w - 26.0)
                                    .show_ui(ui, |ui| {
                                        for ap in TrackAutoParam::ALL {
                                            if ui.selectable_label(cur_p == ap, ap.label()).clicked() {
                                                self.track_auto_param[t] = ap;
                                                self.dragging_auto_point = None;
                                            }
                                        }
                                    });
                                if cur_p == TrackAutoParam::VstParam {
                                    let cur_slot = self.telemetry.track_auto[t].vst_slot as usize;
                                    let cur_pidx = self.telemetry.track_auto[t].vst_param_idx as usize;
                                    let mut target_lbl = "NO VST".to_string();
                                    let mut has_any_vst_param = false;
                                    for s in 0..crate::vst_host::MAX_VST_SLOTS {
                                        if let Some(ref info) = self.track_vst_ui[t][s] {
                                            if !info.params.is_empty() {
                                                has_any_vst_param = true;
                                            }
                                            if s == cur_slot {
                                                if let Some(pm) = info.params.get(cur_pidx) {
                                                    let short_p: String = pm.name.chars().take(12).collect();
                                                    target_lbl = format!("S{}: {}", s + 1, short_p);
                                                }
                                            }
                                        }
                                    }
                                    if has_any_vst_param && target_lbl == "NO VST" {
                                        target_lbl = "PICK PARAM".to_string();
                                    }
                                    egui::ComboBox::from_id_salt(("track_auto_vst_param", t))
                                        .selected_text(
                                            egui::RichText::new(&target_lbl)
                                                .monospace()
                                                .size(9.0)
                                                .color(TE_CYAN),
                                        )
                                        .width(header_w - 26.0)
                                        .show_ui(ui, |ui| {
                                            if !has_any_vst_param {
                                                ui.label(
                                                    egui::RichText::new("Load a VST in RACK")
                                                        .monospace()
                                                        .size(9.0)
                                                        .color(th.text_muted),
                                                );
                                            }
                                            for s in 0..crate::vst_host::MAX_VST_SLOTS {
                                                if let Some(ref info) = self.track_vst_ui[t][s] {
                                                    let short_v: String = info.name.chars().take(12).collect();
                                                    for (pi, pm) in info.params.iter().enumerate() {
                                                        let selected = s == cur_slot && pi == cur_pidx;
                                                        let lbl = format!("S{} {} · {}", s + 1, short_v, pm.name);
                                                        if ui.selectable_label(selected, lbl).clicked() {
                                                            let _ = self.cmd_tx.push(TransportCmd::SetTrackAutoVstTarget {
                                                                track: t,
                                                                slot: s,
                                                                param_idx: pi,
                                                            });
                                                        }
                                                    }
                                                }
                                            }
                                        });
                                }
                            } else {
                                ui.horizontal(|ui| {
                                    let r_btn = egui::Button::new(
                                        egui::RichText::new("R")
                                            .monospace()
                                            .size(9.5)
                                            .color(if is_armed { Color32::BLACK } else { Color32::WHITE }),
                                    )
                                    .fill(if is_armed { TE_CORAL } else { Color32::from_gray(38) });
                                    let r_resp = ui.add(r_btn);
                                    if r_resp.has_focus() {
                                        r_resp.surrender_focus();
                                    }
                                    if r_resp.clicked() {
                                        let multi = ui.input(|i| i.modifiers.ctrl || i.modifiers.command);
                                        let _ = self.cmd_tx.push(if multi {
                                            TransportCmd::ToggleArmAdd(t)
                                        } else {
                                            TransportCmd::ToggleArm(t)
                                        });
                                        self.rack_selected_track = t;
                                    }

                                    let m_btn = egui::Button::new(
                                        egui::RichText::new("M")
                                            .monospace()
                                            .size(9.5)
                                            .color(if self.telemetry.muted[t] {
                                                Color32::BLACK
                                            } else {
                                                Color32::WHITE
                                            }),
                                    )
                                    .fill(if self.telemetry.muted[t] {
                                        TE_AMBER
                                    } else {
                                        Color32::from_gray(38)
                                    });
                                    let m_resp = ui.add(m_btn);
                                    if m_resp.has_focus() {
                                        m_resp.surrender_focus();
                                    }
                                    if m_resp.clicked() {
                                        let _ = self.cmd_tx.push(TransportCmd::ToggleMute(t));
                                    }

                                    let s_btn = egui::Button::new(
                                        egui::RichText::new("S")
                                            .monospace()
                                            .size(9.5)
                                            .color(if self.telemetry.soloed[t] {
                                                Color32::BLACK
                                            } else {
                                                Color32::WHITE
                                            }),
                                    )
                                    .fill(if self.telemetry.soloed[t] {
                                        TE_MINT
                                    } else {
                                        Color32::from_gray(38)
                                    });
                                    let s_resp = ui.add(s_btn);
                                    if s_resp.has_focus() {
                                        s_resp.surrender_focus();
                                    }
                                    if s_resp.clicked() {
                                        let multi = ui.input(|i| i.modifiers.ctrl || i.modifiers.command);
                                        let _ = self.cmd_tx.push(if multi {
                                            TransportCmd::ToggleSoloAdd(t)
                                        } else {
                                            TransportCmd::ToggleSolo(t)
                                        });
                                    }

                                    let mut pan_val = self.telemetry.pans[t];
                                    let pan_text = if pan_val.abs() < 0.05 {
                                        "C".to_string()
                                    } else if pan_val < 0.0 {
                                        format!("L{:.0}", pan_val.abs() * 100.0)
                                    } else {
                                        format!("R{:.0}", pan_val * 100.0)
                                    };
                                    let pan_resp = ui.add(
                                        egui::DragValue::new(&mut pan_val)
                                            .range(-1.0..=1.0)
                                            .speed(0.02)
                                            .custom_formatter(|_, _| pan_text.clone()),
                                    );
                                    if pan_resp.double_clicked() {
                                        let _ = self.cmd_tx.push(TransportCmd::SetTrackPan(t, 0.0));
                                    } else if pan_resp.changed() {
                                        let _ = self.cmd_tx.push(TransportCmd::SetTrackPan(t, pan_val));
                                    }
                                });
                            }
                        });
                    });

                    p.line_segment(
                        [Pos2::new(timeline_x, rect.top()), Pos2::new(timeline_x, rect.bottom())],
                        Stroke::new(1.0, Color32::from_gray(45)),
                    );

                    for (d_idx, clip) in self.telemetry.drum_clips.iter().enumerate() {
                        if clip.track == t {
                            let s0 = clip.start_bar as f32 * samples_per_bar;
                            let s1 = (clip.start_bar + clip.length_bars) as f32 * samples_per_bar;
                            let cx0 = sample_to_x(s0);
                            let cx1 = sample_to_x(s1);
                            if cx1 > timeline_x && cx0 < timeline_x + usable_w && cx1 > cx0 + 2.0 {
                                let is_d_sel = !self.automation_mode && self.is_drum_clip_selected(d_idx);
                                let slot_i = clip.pattern_slot % DRUM_BANKS;
                                let slot_c = SLOT_BADGE_COLORS[slot_i];
                                let c_rect = Rect::from_min_max(
                                    Pos2::new(cx0 + 1.0, y_top + 6.0),
                                    Pos2::new(cx1 - 1.0, y_top + lane_h - 6.0),
                                );
                                let fill_a = ((if is_d_sel { 72.0 } else { 42.0 }) * clip_alpha_scale) as u8;
                                let stroke_a = (255.0 * clip_alpha_scale) as u8;
                                tp.rect_filled(
                                    c_rect,
                                    4.0,
                                    Color32::from_rgba_unmultiplied(slot_c.r(), slot_c.g(), slot_c.b(), fill_a),
                                );
                                tp.rect_stroke(
                                    c_rect,
                                    4.0,
                                    Stroke::new(
                                        if is_d_sel { 2.0 } else { 1.2 },
                                        if is_d_sel {
                                            Color32::WHITE
                                        } else {
                                            Color32::from_rgba_unmultiplied(
                                                slot_c.r(),
                                                slot_c.g(),
                                                slot_c.b(),
                                                stroke_a,
                                            )
                                        },
                                    ),
                                    egui::StrokeKind::Inside,
                                );

                                if !self.automation_mode {
                                    if clip.length_bars > 1 {
                                        let bar_w_px = c_rect.width() / clip.length_bars as f32;
                                        for b_off in 1..clip.length_bars {
                                            let rx = c_rect.left() + b_off as f32 * bar_w_px;
                                            tp.line_segment(
                                                [Pos2::new(rx, c_rect.top()), Pos2::new(rx, c_rect.bottom())],
                                                Stroke::new(0.8, Color32::from_rgba_unmultiplied(255, 255, 255, 55)),
                                            );
                                        }
                                    }

                                    // Render real 6-voice drum pattern hits inside the Drum Clip!
                                    let pat = &self.telemetry.drum_patterns[slot_i];
                                    let body_top = c_rect.top() + 18.0;
                                    let body_h = (c_rect.bottom() - body_top - 4.0).max(12.0);
                                    let row_h = body_h / 6.0;
                                    let total_d_steps = (clip.length_bars.max(1) * crate::drums::DRUM_STEPS) as f32;
                                    let step_px = c_rect.width() / total_d_steps;
                                    // Order from top to bottom: OHH(3), CHH(2), TOM(4), RIM(5), SNARE(1), KICK(0)
                                    let voice_order: [(usize, Color32); 6] = [
                                        (3, Color32::from_rgb(130, 235, 255)),
                                        (2, Color32::from_rgb(200, 225, 240)),
                                        (4, TE_AMBER),
                                        (5, TE_VIOLET),
                                        (1, TE_CORAL),
                                        (0, TE_MINT),
                                    ];
                                    for b_i in 0..clip.length_bars.min(64) {
                                        let bar_step_off = (b_i * crate::drums::DRUM_STEPS) as f32;
                                        for (row_idx, &(v_idx, v_col)) in voice_order.iter().enumerate() {
                                            let y_mid = body_top + (row_idx as f32 + 0.5) * row_h;
                                            let hit_h = (row_h * 0.65).clamp(2.0, 5.5);
                                            for st in 0..crate::drums::DRUM_STEPS {
                                                let vel = pat[v_idx][st];
                                                if vel > 0 {
                                                    let hx0 = c_rect.left() + (bar_step_off + st as f32) * step_px;
                                                    let hw = (step_px * 0.72).clamp(2.0, 8.0);
                                                    let alpha = if vel >= 3 { 235 } else if vel == 2 { 175 } else { 115 };
                                                    tp.rect_filled(
                                                        Rect::from_min_size(
                                                            Pos2::new(hx0, y_mid - hit_h * 0.5),
                                                            Vec2::new(hw, hit_h),
                                                        ),
                                                        1.2,
                                                        Color32::from_rgba_unmultiplied(v_col.r(), v_col.g(), v_col.b(), alpha),
                                                    );
                                                }
                                            }
                                        }
                                    }

                                    tp.text(
                                        Pos2::new(c_rect.left() + 6.0, c_rect.top() + 10.0),
                                        egui::Align2::LEFT_CENTER,
                                        format!("{} ({}B)", SLOT_SHORT[slot_i], clip.length_bars),
                                        egui::FontId::monospace(8.5),
                                        Color32::WHITE,
                                    );
                                    tp.text(
                                        Pos2::new(c_rect.right() - 5.0, c_rect.top() + 10.0),
                                        egui::Align2::RIGHT_CENTER,
                                        "↻",
                                        egui::FontId::monospace(10.5),
                                        if is_d_sel { TE_AMBER } else { slot_c },
                                    );
                                }
                            }
                        }
                    }

                    // Render MIDI Clips (real length + optional top-edge loop repeats)
                    let midi_clips_snap = self.telemetry.midi_clips.clone();
                    for mc in midi_clips_snap.iter() {
                        if mc.track == t {
                            let total_b = mc.total_bars();
                            let reps = mc.repeats.max(1);
                            let s0 = mc.start_bar as f32 * samples_per_bar;
                            let s1 = (mc.start_bar + total_b) as f32 * samples_per_bar;
                            let cx0 = sample_to_x(s0);
                            let cx1 = sample_to_x(s1);
                            if cx1 > timeline_x && cx0 < timeline_x + usable_w && cx1 > cx0 + 2.0 {
                                let is_m_sel = !self.automation_mode && self.is_midi_clip_selected(mc.id);
                                let c_rect = Rect::from_min_max(
                                    Pos2::new(cx0 + 1.0, y_top + 6.0),
                                    Pos2::new(cx1 - 1.0, y_top + lane_h - 6.0),
                                );
                                let fill_a = ((if is_m_sel { 72.0 } else { 46.0 }) * clip_alpha_scale) as u8;
                                let stroke_a = (235.0 * clip_alpha_scale) as u8;
                                tp.rect_filled(
                                    c_rect,
                                    4.0,
                                    Color32::from_rgba_unmultiplied(t_color.r(), t_color.g(), t_color.b(), fill_a),
                                );
                                tp.rect_stroke(
                                    c_rect,
                                    4.0,
                                    Stroke::new(
                                        if is_m_sel { 2.0 } else { 1.2 },
                                        if is_m_sel {
                                            Color32::WHITE
                                        } else {
                                            Color32::from_rgba_unmultiplied(t_color.r(), t_color.g(), t_color.b(), stroke_a)
                                        },
                                    ),
                                    egui::StrokeKind::Inside,
                                );

                                // Repeat dividers ONLY when looped (repeats > 1)
                                if !self.automation_mode && reps > 1 {
                                    let rep_w = c_rect.width() / reps as f32;
                                    for r_i in 1..reps {
                                        let rx = c_rect.left() + r_i as f32 * rep_w;
                                        tp.line_segment(
                                            [Pos2::new(rx, c_rect.top()), Pos2::new(rx, c_rect.bottom())],
                                            Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 85)),
                                        );
                                    }
                                }

                                // Notes preview across real length & any loop repeats
                                let body_top = c_rect.top() + 18.0;
                                let body_h = (c_rect.bottom() - body_top - 4.0).max(8.0);
                                let cycle_steps = (mc.length_bars.max(1) as f32) * MIDI_STEPS_PER_BAR as f32;
                                let total_clip_steps = (total_b as f32) * MIDI_STEPS_PER_BAR as f32;
                                for rep in 0..reps.min(32) {
                                    let off = rep as f32 * cycle_steps;
                                    for n in &mc.notes {
                                        if (n.start_step as f32) >= cycle_steps {
                                            continue;
                                        }
                                        let ns = off + n.start_step as f32;
                                        if ns >= total_clip_steps {
                                            continue;
                                        }
                                        let clamped_len = (n.len_steps as f32).min(cycle_steps - n.start_step as f32);
                                        let ne = (ns + clamped_len).min(total_clip_steps);
                                        let nx0 = c_rect.left() + (ns / total_clip_steps) * c_rect.width();
                                        let nx1 = c_rect.left() + (ne / total_clip_steps) * c_rect.width();
                                        let pitch_norm = ((n.pitch as f32 - 36.0) / 48.0).clamp(0.0, 1.0);
                                        let ny = body_top + (1.0 - pitch_norm) * (body_h - 3.0);
                                        tp.rect_filled(
                                            Rect::from_min_max(Pos2::new(nx0, ny), Pos2::new(nx1.max(nx0 + 2.0), ny + 2.5)),
                                            1.0,
                                            Color32::from_rgba_unmultiplied(255, 255, 255, 210),
                                        );
                                    }
                                }

                                let base_lbl = if reps > 1 {
                                    format!("{} x{}", mc.name, reps)
                                } else {
                                    mc.name.clone()
                                };
                                let lbl_txt = if let Some(chords_doc) = super::midi_roll::format_clip_chords_summary(&mc.notes, mc.length_bars) {
                                    let max_chars = ((c_rect.width() - 28.0) / 5.5).floor().max(0.0) as usize;
                                    let full = format!("{}  |  {}", base_lbl, chords_doc);
                                    if full.chars().count() <= max_chars {
                                        full
                                    } else if max_chars > base_lbl.len() + 6 {
                                        let rem = max_chars.saturating_sub(base_lbl.len() + 6);
                                        let trunc: String = chords_doc.chars().take(rem).collect();
                                        format!("{}  |  {}..", base_lbl, trunc)
                                    } else {
                                        base_lbl
                                    }
                                } else {
                                    base_lbl
                                };
                                tp.text(
                                    Pos2::new(c_rect.left() + 6.0, c_rect.top() + 10.0),
                                    egui::Align2::LEFT_CENTER,
                                    lbl_txt,
                                    egui::FontId::monospace(8.5),
                                    Color32::WHITE,
                                );
                                if !self.automation_mode {
                                    // Top-right = Loop handle (↻), Bottom-right = Extend/Shorten bar
                                    tp.text(
                                        Pos2::new(c_rect.right() - 5.0, c_rect.top() + 10.0),
                                        egui::Align2::RIGHT_CENTER,
                                        "↻",
                                        egui::FontId::monospace(10.0),
                                        if is_m_sel { TE_AMBER } else { t_color },
                                    );
                                    tp.line_segment(
                                        [
                                            Pos2::new(c_rect.right() - 4.0, c_rect.center().y + 4.0),
                                            Pos2::new(c_rect.right() - 4.0, c_rect.bottom() - 5.0),
                                        ],
                                        Stroke::new(1.6, if is_m_sel { Color32::WHITE } else { t_color }),
                                    );
                                }
                            }
                        }
                    }

                    let base_wave_color = if self.telemetry.muted[t] {
                        Color32::from_gray(75)
                    } else {
                        t_color
                    };
                    let wave_color = Color32::from_rgba_unmultiplied(
                        base_wave_color.r(),
                        base_wave_color.g(),
                        base_wave_color.b(),
                        (255.0 * clip_alpha_scale) as u8,
                    );
                    let visible_buckets =
                        ((self.telemetry.view_seconds * self.sample_rate) as usize / PEAK_BUCKET_SIZE).max(1);

                    for clip in self.telemetry.audio_clips.iter() {
                        if clip.track == t {
                            let cx0 = sample_to_x(clip.timeline_start as f32);
                            let cx1 = sample_to_x(clip.timeline_end() as f32);
                            if cx1 > timeline_x && cx0 < timeline_x + usable_w && cx1 > cx0 + 2.0 {
                                let is_selected = !self.automation_mode && self.is_audio_clip_selected(clip.id);
                                let c_rect = Rect::from_min_max(
                                    Pos2::new(cx0 + 1.0, y_top + 4.0),
                                    Pos2::new(cx1 - 1.0, y_top + lane_h - 4.0),
                                );
                                let fill_a = ((if is_selected { 65.0 } else { 32.0 }) * clip_alpha_scale) as u8;
                                let stroke_a = (255.0 * clip_alpha_scale) as u8;

                                tp.rect_filled(
                                    c_rect,
                                    5.0,
                                    Color32::from_rgba_unmultiplied(t_color.r(), t_color.g(), t_color.b(), fill_a),
                                );
                                tp.rect_stroke(
                                    c_rect,
                                    5.0,
                                    Stroke::new(
                                        if is_selected { 2.0 } else { 1.2 },
                                        if is_selected {
                                            Color32::WHITE
                                        } else if clip.reversed {
                                            Color32::from_rgba_unmultiplied(
                                                TE_VIOLET.r(),
                                                TE_VIOLET.g(),
                                                TE_VIOLET.b(),
                                                stroke_a,
                                            )
                                        } else {
                                            Color32::from_rgba_unmultiplied(
                                                t_color.r(),
                                                t_color.g(),
                                                t_color.b(),
                                                stroke_a,
                                            )
                                        },
                                    ),
                                    egui::StrokeKind::Inside,
                                );

                                let center_y = c_rect.center().y + 4.0;
                                let max_amp = (lane_h - 22.0) * 0.45;
                                let clip_px_w = (cx1 - cx0).max(1.0);
                                let src_len = clip.cycle_len().max(1);
                                let total_s = (src_len * clip.repeats.max(1)).max(1);

                                // Subtle center zero-crossing reference line
                                let vis_x0 = c_rect.left().max(timeline_x);
                                let vis_x1 = c_rect.right().min(timeline_x + usable_w);
                                tp.line_segment(
                                    [Pos2::new(vis_x0, center_y), Pos2::new(vis_x1, center_y)],
                                    Stroke::new(0.7, Color32::from_rgba_unmultiplied(wave_color.r(), wave_color.g(), wave_color.b(), 55)),
                                );

                                // Pixel-locked true-peak waveform (never shifts or morphs when looping or trimming!)
                                let col_w = 2.0f32;
                                let start_col = ((vis_x0 - timeline_x) / col_w).floor().max(0.0) as usize;
                                let end_col = ((vis_x1 - timeline_x) / col_w).ceil().max(0.0) as usize;
                                let wave_fill = Color32::from_rgba_unmultiplied(
                                    wave_color.r(),
                                    wave_color.g(),
                                    wave_color.b(),
                                    (165.0 * clip_alpha_scale) as u8,
                                );
                                for col in start_col..=end_col {
                                    let x = timeline_x + col as f32 * col_w;
                                    if x < vis_x0 || x > vis_x1 {
                                        continue;
                                    }
                                    let s0_abs = x_to_sample(x) as usize;
                                    let s1_abs = (x_to_sample(x + col_w) as usize).max(s0_abs + 1);
                                    if s0_abs >= clip.timeline_start + total_s {
                                        continue;
                                    }
                                    let rel_s0 = s0_abs.saturating_sub(clip.timeline_start).min(total_s - 1);
                                    let rel_s1 = s1_abs.saturating_sub(clip.timeline_start).min(total_s).max(rel_s0 + 1);
                                    let sample_offset = rel_s0 % src_len;
                                    let col_span = (rel_s1 - rel_s0).min(src_len - sample_offset).max(1);

                                    let peak_val = if !clip.samples.is_empty() {
                                        let len = clip.samples.len();
                                        let stride = (col_span / 28).max(1);
                                        let mut max_s = 0.0f32;
                                        let mut k = 0usize;
                                        while k < col_span {
                                            let off = sample_offset + k;
                                            let eff = if clip.reversed {
                                                (src_len - 1).saturating_sub(off)
                                            } else {
                                                off
                                            };
                                            let idx = (clip.source_start + eff).min(len - 1);
                                            max_s = max_s.max(clip.samples[idx].abs());
                                            k += stride;
                                        }
                                        max_s
                                    } else {
                                        let eff_offset = if clip.reversed {
                                            (src_len - 1).saturating_sub(sample_offset)
                                        } else {
                                            sample_offset
                                        };
                                        let src_sample = clip.source_start + eff_offset;
                                        let bucket = (src_sample / PEAK_BUCKET_SIZE).min(TOTAL_BUCKETS - 1);
                                        let bin = ((bucket * WAVEFORM_BINS) / visible_buckets).min(WAVEFORM_BINS - 1);
                                        self.telemetry.peaks[t][bin]
                                    };

                                    let mut fade_gain = 1.0f32;
                                    if clip.fade_in_samples > 0 && rel_s0 < clip.fade_in_samples {
                                        let u = rel_s0 as f32 / clip.fade_in_samples as f32;
                                        fade_gain *= 0.5 * (1.0 - (PI * u).cos());
                                    }
                                    if clip.fade_out_samples > 0 {
                                        let rem = total_s.saturating_sub(rel_s0);
                                        if rem < clip.fade_out_samples {
                                            let u = rem as f32 / clip.fade_out_samples as f32;
                                            fade_gain *= 0.5 * (1.0 - (PI * u).cos());
                                        }
                                    }

                                    let amp = (peak_val * max_amp * 2.1 * fade_gain).clamp(0.6, max_amp);
                                    tp.rect_filled(
                                        Rect::from_min_max(
                                            Pos2::new(x, center_y - amp),
                                            Pos2::new((x + 1.5).min(vis_x1), center_y + amp),
                                        ),
                                        0.0,
                                        wave_fill,
                                    );
                                    if amp > 2.0 {
                                        tp.line_segment(
                                            [Pos2::new(x + 0.75, center_y - amp), Pos2::new(x + 0.75, center_y + amp)],
                                            Stroke::new(1.0, wave_color),
                                        );
                                    }
                                }

                                if !self.automation_mode {
                                    let fi_w =
                                        (clip.fade_in_samples as f32 / total_s as f32).clamp(0.0, 0.5) * clip_px_w;
                                    if fi_w > 2.0 {
                                        let segs = 16;
                                        let mut pts = Vec::with_capacity(segs + 2);
                                        pts.push(Pos2::new(c_rect.left(), c_rect.top()));
                                        for s in 0..=segs {
                                            let u = s as f32 / segs as f32;
                                            let curve = 0.5 * (1.0 - (PI * u).cos());
                                            let px = c_rect.left() + u * fi_w;
                                            let py = c_rect.bottom() - curve * c_rect.height();
                                            pts.push(Pos2::new(px, py));
                                        }
                                        tp.add(Shape::convex_polygon(
                                            pts.clone(),
                                            Color32::from_rgba_unmultiplied(6, 8, 12, 145),
                                            Stroke::NONE,
                                        ));
                                        for w_pts in pts[1..].windows(2) {
                                            tp.line_segment([w_pts[0], w_pts[1]], Stroke::new(1.5, TE_MINT));
                                        }
                                    }

                                    let fo_w =
                                        (clip.fade_out_samples as f32 / total_s as f32).clamp(0.0, 0.5) * clip_px_w;
                                    if fo_w > 2.0 {
                                        let segs = 16;
                                        let mut pts = Vec::with_capacity(segs + 2);
                                        pts.push(Pos2::new(c_rect.right(), c_rect.top()));
                                        for s in 0..=segs {
                                            let u = s as f32 / segs as f32;
                                            let curve = 0.5 * (1.0 + (PI * u).cos());
                                            let px = (c_rect.right() - fo_w) + u * fo_w;
                                            let py = c_rect.bottom() - curve * c_rect.height();
                                            pts.push(Pos2::new(px, py));
                                        }
                                        tp.add(Shape::convex_polygon(
                                            pts.clone(),
                                            Color32::from_rgba_unmultiplied(6, 8, 12, 145),
                                            Stroke::NONE,
                                        ));
                                        for w_pts in pts[1..].windows(2) {
                                            tp.line_segment([w_pts[0], w_pts[1]], Stroke::new(1.5, TE_MINT));
                                        }
                                    }

                                    if clip_px_w > 46.0 {
                                        let fi_hx = (c_rect.left() + fi_w).max(c_rect.left() + 7.0);
                                        let fo_hx = if clip.fade_out_samples == 0 {
                                            (c_rect.right() - 26.0).max(c_rect.center().x)
                                        } else {
                                            (c_rect.right() - fo_w).min(c_rect.right() - 24.0)
                                        };
                                        let hy = c_rect.top() + 5.5;
                                        tp.circle_filled(
                                            Pos2::new(fi_hx, hy),
                                            2.8,
                                            if clip.fade_in_samples > 0 {
                                                TE_MINT
                                            } else {
                                                Color32::from_rgba_unmultiplied(210, 214, 222, 165)
                                            },
                                        );
                                        tp.circle_filled(
                                            Pos2::new(fo_hx, hy),
                                            2.8,
                                            if clip.fade_out_samples > 0 {
                                                TE_MINT
                                            } else {
                                                Color32::from_rgba_unmultiplied(210, 214, 222, 165)
                                            },
                                        );
                                    }

                                    if clip.repeats > 1 {
                                        let rep_w = clip_px_w / clip.repeats as f32;
                                        for r in 1..clip.repeats {
                                            let rx = cx0 + r as f32 * rep_w;
                                            tp.line_segment(
                                                [Pos2::new(rx, c_rect.top()), Pos2::new(rx, c_rect.bottom())],
                                                Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 90)),
                                            );
                                        }
                                    }

                                    let mut title = if clip.repeats > 1 {
                                        format!("REC #{} x{}", clip.id + 1, clip.repeats)
                                    } else {
                                        format!("REC #{}", clip.id + 1)
                                    };
                                    if clip.reversed {
                                        title.push_str(" [REV]");
                                    }
                                    tp.text(
                                        Pos2::new(c_rect.left() + 14.0, c_rect.top() + 8.5),
                                        egui::Align2::LEFT_CENTER,
                                        title,
                                        egui::FontId::monospace(8.5),
                                        if clip.reversed { TE_VIOLET } else { Color32::WHITE },
                                    );

                                    // Top-right LOOP icon (`↻`)
                                    let is_looping_this = self.looping_clip_id == Some(clip.id);
                                    let loop_col = if is_looping_this {
                                        TE_AMBER
                                    } else if is_selected {
                                        Color32::from_rgb(255, 212, 120)
                                    } else {
                                        Color32::from_rgba_unmultiplied(240, 244, 250, 195)
                                    };
                                    tp.text(
                                        Pos2::new(c_rect.right() - 8.5, c_rect.top() + 9.0),
                                        egui::Align2::CENTER_CENTER,
                                        "↻",
                                        egui::FontId::monospace(11.0),
                                        loop_col,
                                    );

                                    // Bottom-left & bottom-right TRIM bracket handles (`[` / `]`)
                                    let is_trim_l = self.trimming_clip_edge == Some((clip.id, true));
                                    let is_trim_r = self.trimming_clip_edge == Some((clip.id, false));
                                    let trim_l_col = if is_trim_l {
                                        TE_CYAN
                                    } else if is_selected {
                                        Color32::from_rgba_unmultiplied(120, 224, 255, 190)
                                    } else {
                                        Color32::from_rgba_unmultiplied(210, 218, 228, 120)
                                    };
                                    let trim_r_col = if is_trim_r {
                                        TE_CYAN
                                    } else if is_selected {
                                        Color32::from_rgba_unmultiplied(120, 224, 255, 190)
                                    } else {
                                        Color32::from_rgba_unmultiplied(210, 218, 228, 120)
                                    };
                                    let by0 = c_rect.bottom() - 12.0;
                                    let by1 = c_rect.bottom() - 3.0;
                                    if clip_px_w > 22.0 {
                                        // Left trim bracket `[`
                                        let lx = c_rect.left() + 4.0;
                                        tp.line_segment([Pos2::new(lx, by0), Pos2::new(lx, by1)], Stroke::new(1.5, trim_l_col));
                                        tp.line_segment([Pos2::new(lx, by1), Pos2::new(lx + 4.5, by1)], Stroke::new(1.5, trim_l_col));
                                    }
                                    // Right trim bracket `]`
                                    let rx = c_rect.right() - 4.0;
                                    tp.line_segment([Pos2::new(rx, by0), Pos2::new(rx, by1)], Stroke::new(1.5, trim_r_col));
                                    tp.line_segment([Pos2::new(rx - 4.5, by1), Pos2::new(rx, by1)], Stroke::new(1.5, trim_r_col));
                                }
                            }
                        }
                    }

                    if self.automation_mode {
                        let t_tl_rect = Rect::from_min_max(
                            Pos2::new(timeline_x, y_top),
                            Pos2::new(timeline_x + usable_w, y_top + lane_h),
                        );
                        let param = self.track_auto_param[t];
                        let pts = self.telemetry.track_auto[t].lane(param);
                        let active_norm = eval_automation_lane(pts, self.telemetry.playhead)
                            .unwrap_or_else(|| param.default_norm());
                        let lbl = format!("{}: {}", param.label(), param.format_real(active_norm));
                        let dragged_t = match self.dragging_auto_point {
                            Some((AutoTarget::Track(dt), idx)) if dt == t => Some(idx),
                            _ => None,
                        };
                        Self::draw_automation_curve(
                            &tp,
                            t_tl_rect,
                            timeline_x,
                            usable_w,
                            view_start_samples,
                            view_samples,
                            pts,
                            param.default_norm(),
                            t_color,
                            self.telemetry.track_auto[t].enabled,
                            self.telemetry.playhead,
                            Some(lbl),
                            dragged_t,
                            |n| param.format_real(n),
                        );
                    }

                    if self.telemetry.is_recording && self.telemetry.armed_tracks[t] {
                        let center_y = y_top + lane_h * 0.5;
                        let bin_w = usable_w / WAVEFORM_BINS as f32;
                        for b in 0..WAVEFORM_BINS {
                            let amp = (self.telemetry.peaks[t][b] * lane_h * 0.85).min(lane_h * 0.44);
                            if amp > 0.5 {
                                let x = timeline_x + (b as f32) * bin_w;
                                tp.line_segment(
                                    [Pos2::new(x, center_y - amp), Pos2::new(x, center_y + amp)],
                                    Stroke::new(1.5, wave_color),
                                );
                            }
                        }
                    }
                }

                let head_x = sample_to_x(self.telemetry.playhead as f32);
                tp.line_segment(
                    [Pos2::new(head_x, rect.top()), Pos2::new(head_x, rect.bottom())],
                    Stroke::new(2.0, TE_ORANGE),
                );

                // Alt+Drag multi-clip marquee selection box
                if let (Some(m_start), Some(cur_pos)) = (self.timeline_marquee_start, latest_pos) {
                    let mrect = Rect::from_two_pos(m_start, cur_pos);
                    tp.rect_filled(
                        mrect,
                        2.0,
                        Color32::from_rgba_unmultiplied(TE_CYAN.r(), TE_CYAN.g(), TE_CYAN.b(), 36),
                    );
                    tp.rect_stroke(
                        mrect,
                        2.0,
                        Stroke::new(1.2, TE_CYAN),
                        egui::StrokeKind::Inside,
                    );
                }
            });
            },
        );

        // Clean horizontal timeline scrollbar strip (no extra buttons or clutter)
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(hbar_rect)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
            |ui| {
                ui.set_clip_rect(hbar_rect);
                let th = self.theme();
                let track_bar_rect = Rect::from_min_max(
                    Pos2::new(pinned_timeline_x, hbar_rect.min.y + 1.0),
                    Pos2::new((pinned_timeline_x + pinned_usable_w).max(pinned_timeline_x + 40.0), hbar_rect.max.y - 1.0),
                );

                // Right interactive horizontal timeline scrollbar
                let sb_resp = ui.interact(
                    track_bar_rect.expand2(Vec2::new(0.0, 3.0)),
                    ui.scope_id().with("tracks_hscrollbar"),
                    Sense::click_and_drag(),
                );
                let sb_w = track_bar_rect.width().max(1.0);
                let frac_vis = (self.telemetry.view_seconds / song_total_sec).clamp(0.04, 1.0);
                let thumb_w = (sb_w * frac_vis).clamp(24.0, sb_w);
                let max_thumb_travel = (sb_w - thumb_w).max(0.0);
                let start_ratio = if max_start_sec > 0.001 {
                    (self.tracks_view_start_sec / max_start_sec).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let thumb_x0 = track_bar_rect.left() + start_ratio * max_thumb_travel;
                let thumb_rect = Rect::from_min_size(
                    Pos2::new(thumb_x0, track_bar_rect.top()),
                    Vec2::new(thumb_w, track_bar_rect.height()),
                );

                if sb_resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                }
                if sb_resp.drag_started() {
                    if let Some(pos) = ui.input(|i| i.pointer.press_origin()).or_else(|| sb_resp.interact_pointer_pos()) {
                        if self.telemetry.is_playing || self.telemetry.is_recording {
                            self.tracks_follow_playhead = false;
                        }
                        if thumb_rect.expand(4.0).contains(pos) {
                            self.tracks_hscroll_drag = Some((pos.x, self.tracks_view_start_sec));
                        } else if max_thumb_travel > 0.5 {
                            let click_ratio = ((pos.x - track_bar_rect.left() - thumb_w * 0.5) / max_thumb_travel).clamp(0.0, 1.0);
                            self.tracks_view_start_sec = click_ratio * max_start_sec;
                            self.tracks_hscroll_drag = Some((pos.x, self.tracks_view_start_sec));
                        }
                    }
                } else if sb_resp.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                    if let (Some((start_x, orig_start_sec)), Some(cur_pos)) = (self.tracks_hscroll_drag, ui.input(|i| i.pointer.latest_pos())) {
                        if max_thumb_travel > 0.5 {
                            let dx = cur_pos.x - start_x;
                            let delta_sec = (dx / max_thumb_travel) * max_start_sec;
                            self.tracks_view_start_sec = (orig_start_sec + delta_sec).clamp(0.0, max_start_sec);
                        }
                    }
                } else if sb_resp.clicked() {
                    if let Some(pos) = sb_resp.interact_pointer_pos() {
                        if self.telemetry.is_playing || self.telemetry.is_recording {
                            self.tracks_follow_playhead = false;
                        }
                        if max_thumb_travel > 0.5 {
                            let click_ratio = ((pos.x - track_bar_rect.left() - thumb_w * 0.5) / max_thumb_travel).clamp(0.0, 1.0);
                            self.tracks_view_start_sec = click_ratio * max_start_sec;
                        }
                    }
                }
                if sb_resp.drag_stopped() || !ui.input(|i| i.pointer.primary_down()) {
                    self.tracks_hscroll_drag = None;
                }

                let sp = ui.painter();
                sp.rect_filled(track_bar_rect, 4.0, th.surface_alt);
                sp.rect_stroke(track_bar_rect, 4.0, Stroke::new(1.0, th.panel_border), egui::StrokeKind::Inside);

                // Orange playhead tick inside scrollbar overview
                let ph_ratio = ((self.telemetry.playhead as f32 / sr_f) / song_total_sec).clamp(0.0, 1.0);
                let ph_tick_x = track_bar_rect.left() + ph_ratio * sb_w;
                sp.line_segment(
                    [Pos2::new(ph_tick_x, track_bar_rect.top() + 1.0), Pos2::new(ph_tick_x, track_bar_rect.bottom() - 1.0)],
                    Stroke::new(2.0, TE_ORANGE),
                );

                // Draggable cyan viewport thumb
                let thumb_fill = if sb_resp.dragged() {
                    Color32::from_rgba_unmultiplied(TE_CYAN.r(), TE_CYAN.g(), TE_CYAN.b(), 190)
                } else if sb_resp.hovered() {
                    Color32::from_rgba_unmultiplied(TE_CYAN.r(), TE_CYAN.g(), TE_CYAN.b(), 145)
                } else {
                    Color32::from_rgba_unmultiplied(TE_CYAN.r(), TE_CYAN.g(), TE_CYAN.b(), 105)
                };
                sp.rect_filled(thumb_rect.shrink(1.0), 3.0, thumb_fill);
                sp.rect_stroke(thumb_rect.shrink(1.0), 3.0, Stroke::new(1.0, TE_CYAN), egui::StrokeKind::Inside);
            },
        );

        if let Some(roll_rect) = roll_rect_opt {
            ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(roll_rect)
                    .layout(egui::Layout::top_down(egui::Align::LEFT)),
                |ui| {
                    ui.set_clip_rect(roll_rect);
                    self.draw_midi_drawer(ui, roll_rect.height());
                },
            );
        }
    }

    fn knob_with_default(
        ui: &mut egui::Ui,
        label: &str,
        value: &mut f32,
        default_val: f32,
        min: f32,
        max: f32,
        accent: Color32,
        enabled: bool,
        size: f32,
    ) -> bool {
        let mut changed = false;
        let is_dark = ui.visuals().dark_mode;
        let active_col = if enabled { accent } else { Color32::from_gray(90) };

        ui.vertical_centered(|ui| {
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click_and_drag());
            if response.hovered() || response.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
            }
            if response.double_clicked() {
                *value = default_val.clamp(min, max);
                changed = true;
            } else if response.dragged() {
                let delta = -response.drag_delta().y * ((max - min) / 140.0);
                *value = (*value + delta).clamp(min, max);
                changed = true;
            }

            let p = ui.painter_at(rect);
            let center = rect.center();
            let radius = size * 0.43;
            let norm = ((*value - min) / (max - min)).clamp(0.0, 1.0);

            // Subtle recessed shadow + sleek machined encoder cap
            let cap_r = radius * 0.72;
            p.circle_filled(center + Vec2::new(0.0, 1.2), cap_r + 0.8, Color32::from_rgba_unmultiplied(0, 0, 0, if is_dark { 110 } else { 38 }));
            let cap_fill = if is_dark {
                if response.hovered() || response.dragged() {
                    Color32::from_rgb(44, 48, 58)
                } else {
                    Color32::from_rgb(32, 36, 44)
                }
            } else if response.hovered() || response.dragged() {
                Color32::from_rgb(244, 246, 250)
            } else {
                Color32::from_rgb(232, 235, 241)
            };
            let cap_rim = if is_dark {
                if response.hovered() || response.dragged() {
                    Color32::from_rgb(86, 94, 110)
                } else {
                    Color32::from_rgb(60, 66, 78)
                }
            } else {
                Color32::from_rgb(162, 168, 180)
            };
            p.circle_filled(center, cap_r, cap_fill);
            p.circle_stroke(center, cap_r, Stroke::new(1.1, cap_rim));

            let start_angle = PI * 0.75;
            let sweep = PI * 1.5;
            let segments = 18usize;
            let track_off = if is_dark { Color32::from_rgb(46, 50, 60) } else { Color32::from_rgb(196, 200, 208) };
            let mut bg_pts = Vec::with_capacity(segments + 1);
            for s in 0..=segments {
                let a = start_angle + (s as f32 / segments as f32) * sweep;
                bg_pts.push(Pos2::new(center.x + a.cos() * radius, center.y + a.sin() * radius));
            }
            p.add(Shape::line(bg_pts, Stroke::new(2.4, track_off)));
            if norm > 0.005 {
                let act_steps = ((norm * segments as f32).ceil() as usize).max(1);
                let mut act_pts = Vec::with_capacity(act_steps + 1);
                for s in 0..=act_steps {
                    let t = (s as f32 / act_steps as f32) * norm;
                    let a = start_angle + t * sweep;
                    act_pts.push(Pos2::new(center.x + a.cos() * radius, center.y + a.sin() * radius));
                }
                p.add(Shape::line(act_pts, Stroke::new(2.4, active_col)));
            }

            let cur_angle = start_angle + norm * sweep;
            let ind_start = Pos2::new(
                center.x + cur_angle.cos() * (cap_r * 0.24),
                center.y + cur_angle.sin() * (cap_r * 0.24),
            );
            let ind_end = Pos2::new(
                center.x + cur_angle.cos() * (cap_r * 0.86),
                center.y + cur_angle.sin() * (cap_r * 0.86),
            );
            p.line_segment([ind_start, ind_end], Stroke::new(2.0, active_col));

            let val_txt = match label {
                "RATE" => format!("{:.1} Hz", *value),
                "SPEED" | "SPD" => format!("{:.0}%", *value * 100.0),
                "MASTER" => {
                    if *value <= 0.001 {
                        "-inf dB".to_string()
                    } else {
                        format!("{:+.1} dB", 20.0 * value.log10())
                    }
                }
                _ => format!("{:.0}%", norm * 100.0),
            };
            let lbl_col = if is_dark { Color32::from_gray(186) } else { Color32::from_gray(58) };
            ui.label(egui::RichText::new(label).monospace().size(8.5).color(lbl_col));
            ui.label(egui::RichText::new(val_txt).monospace().size(9.0).color(active_col));
        });
        changed
    }

    fn channel_eq_knob(
        ui: &mut egui::Ui,
        label: &str,
        value: &mut f32,
        accent: Color32,
        size: f32,
    ) -> bool {
        let mut changed = false;
        let is_dark = ui.visuals().dark_mode;
        let min = -12.0f32;
        let max = 12.0f32;
        let (rect, response) = ui.allocate_exact_size(Vec2::new(size + 12.0, size + 11.0), Sense::click_and_drag());
        if response.hovered() || response.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
        }

        if response.double_clicked() {
            *value = 0.0;
            changed = true;
        } else if response.dragged() {
            let delta = -response.drag_delta().y * (24.0 / 110.0);
            *value = (*value + delta).clamp(min, max);
            changed = true;
        }

        let p = ui.painter_at(rect);
        let center = Pos2::new(rect.center().x, rect.top() + size * 0.5);
        let radius = size * 0.43;
        let cap_r = radius * 0.72;
        let norm = ((*value - min) / (max - min)).clamp(0.0, 1.0);

        p.circle_filled(
            center + Vec2::new(0.0, 1.0),
            cap_r + 0.6,
            Color32::from_rgba_unmultiplied(0, 0, 0, if is_dark { 95 } else { 32 }),
        );
        let cap_fill = if is_dark {
            if response.hovered() || response.dragged() {
                Color32::from_rgb(44, 48, 58)
            } else {
                Color32::from_rgb(32, 36, 44)
            }
        } else if response.hovered() || response.dragged() {
            Color32::from_rgb(244, 246, 250)
        } else {
            Color32::from_rgb(232, 235, 241)
        };
        let cap_rim = if is_dark {
            Color32::from_rgb(66, 72, 86)
        } else {
            Color32::from_rgb(162, 168, 180)
        };
        p.circle_filled(center, cap_r, cap_fill);
        p.circle_stroke(center, cap_r, Stroke::new(1.0, cap_rim));

        let start_angle = PI * 0.75;
        let sweep = PI * 1.5;
        let segments = 14usize;
        let track_off = if is_dark { Color32::from_rgb(48, 52, 62) } else { Color32::from_rgb(196, 200, 208) };
        let mut bg_pts = Vec::with_capacity(segments + 1);
        for s in 0..=segments {
            let a = start_angle + (s as f32 / segments as f32) * sweep;
            bg_pts.push(Pos2::new(center.x + a.cos() * radius, center.y + a.sin() * radius));
        }
        p.add(Shape::line(bg_pts, Stroke::new(2.0, track_off)));
        if value.abs() > 0.15 {
            let (t_lo, t_hi) = if *value >= 0.0 { (0.5, norm) } else { (norm, 0.5) };
            let span = (t_hi - t_lo).max(0.0);
            let act_steps = ((span * segments as f32).ceil() as usize).max(1);
            let mut act_pts = Vec::with_capacity(act_steps + 1);
            for s in 0..=act_steps {
                let t = t_lo + (s as f32 / act_steps as f32) * span;
                let a = start_angle + t * sweep;
                act_pts.push(Pos2::new(center.x + a.cos() * radius, center.y + a.sin() * radius));
            }
            p.add(Shape::line(act_pts, Stroke::new(2.0, accent)));
        }

        let cur_angle = start_angle + norm * sweep;
        let ind_start = Pos2::new(
            center.x + cur_angle.cos() * (cap_r * 0.22),
            center.y + cur_angle.sin() * (cap_r * 0.22),
        );
        let ind_end = Pos2::new(
            center.x + cur_angle.cos() * (cap_r * 0.86),
            center.y + cur_angle.sin() * (cap_r * 0.86),
        );
        let idle_ptr = if is_dark { Color32::from_rgb(218, 224, 234) } else { Color32::from_rgb(48, 52, 60) };
        p.line_segment([ind_start, ind_end], Stroke::new(1.8, if value.abs() > 0.15 { accent } else { idle_ptr }));

        let tag = if response.hovered() || response.dragged() {
            format!("{:+.0}", *value)
        } else {
            label.to_string()
        };
        let idle_lbl = if is_dark { Color32::from_gray(176) } else { Color32::from_gray(78) };
        p.text(
            Pos2::new(rect.center().x, rect.bottom() - 5.0),
            egui::Align2::CENTER_CENTER,
            tag,
            egui::FontId::monospace(8.0),
            if value.abs() > 0.15 { accent } else { idle_lbl },
        );

        changed
    }

    fn strip_mini_button(ui: &mut egui::Ui, label: &str, active: bool, led_color: Color32, max_w: f32) -> egui::Response {
        let is_dark = ui.visuals().dark_mode;
        let fill = if active {
            led_color
        } else if is_dark {
            Color32::from_rgb(32, 36, 44)
        } else {
            Color32::from_rgb(234, 237, 242)
        };
        let border = if active {
            led_color
        } else if is_dark {
            Color32::from_rgb(60, 66, 78)
        } else {
            Color32::from_rgb(184, 190, 200)
        };
        let text_col = if active {
            Color32::from_rgb(12, 14, 18)
        } else if is_dark {
            Color32::from_rgb(218, 224, 234)
        } else {
            Color32::from_rgb(32, 34, 40)
        };
        let btn = egui::Button::new(egui::RichText::new(label).monospace().size(8.5).color(text_col))
            .fill(fill)
            .stroke(Stroke::new(1.0, border))
            .corner_radius(4.0);
        let resp = ui.add_sized([max_w.clamp(22.0, 44.0), 16.0], btn);
        if resp.has_focus() {
            resp.surrender_focus();
        }
        resp
    }

    fn vertical_fader(
        ui: &mut egui::Ui,
        value: &mut f32,
        min: f32,
        max: f32,
        default_val: f32,
        cap_color: Color32,
        accent_line: Color32,
        height: f32,
        max_w: f32,
    ) -> bool {
        let mut changed = false;
        let is_dark = ui.visuals().dark_mode;
        let width = max_w.clamp(24.0, 36.0);
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click_and_drag());
        if resp.hovered() || resp.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
        }
        let p = ui.painter_at(rect);

        let track_top = rect.top() + 9.0;
        let track_bot = rect.bottom() - 9.0;
        let track_h = (track_bot - track_top).max(16.0);
        let cx = rect.center().x;

        if resp.double_clicked() {
            *value = default_val.clamp(min, max);
            changed = true;
        } else if resp.dragged() || resp.clicked() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let norm = (1.0 - ((pos.y - track_top) / track_h)).clamp(0.0, 1.0);
                *value = min + norm * (max - min);
                changed = true;
            }
        }

        // Recessed fader channel slot
        let slot_r = Rect::from_center_size(Pos2::new(cx, rect.center().y), Vec2::new(4.0, track_h + 6.0));
        p.rect_filled(slot_r, 2.0, if is_dark { Color32::from_rgb(10, 12, 16) } else { Color32::from_rgb(156, 162, 174) });
        p.rect_stroke(
            slot_r,
            2.0,
            Stroke::new(0.8, if is_dark { Color32::from_rgb(44, 48, 58) } else { Color32::from_rgb(192, 198, 208) }),
            egui::StrokeKind::Inside,
        );

        // Clean graduation ticks (5 major ticks including unity)
        let half_tick = (width * 0.36).min(11.5);
        let tick_col = if is_dark { Color32::from_gray(88) } else { Color32::from_gray(142) };
        let unity_col = if is_dark { Color32::from_gray(138) } else { Color32::from_gray(92) };
        for i in 0..=4 {
            let t = i as f32 / 4.0;
            let ty = track_top + t * track_h;
            let is_mid = i == 2;
            let tick_w = if is_mid { 5.0 } else { 3.2 };
            let c = if is_mid { unity_col } else { tick_col };
            p.line_segment([Pos2::new(cx - half_tick, ty), Pos2::new(cx - half_tick + tick_w, ty)], Stroke::new(1.0, c));
            p.line_segment([Pos2::new(cx + half_tick - tick_w, ty), Pos2::new(cx + half_tick, ty)], Stroke::new(1.0, c));
        }

        let norm = ((*value - min) / (max - min)).clamp(0.0, 1.0);
        let cap_y = track_top + (1.0 - norm) * track_h;
        let cap_w = (width - 5.0).clamp(17.0, 25.0);
        let cap_rect = Rect::from_center_size(Pos2::new(cx, cap_y), Vec2::new(cap_w, 13.0));

        p.rect_filled(
            cap_rect.translate(Vec2::new(0.0, 1.8)),
            3.0,
            Color32::from_rgba_unmultiplied(0, 0, 0, if is_dark { 130 } else { 52 }),
        );
        p.rect_filled(cap_rect, 3.0, cap_color);
        p.line_segment(
            [Pos2::new(cap_rect.left() + 2.5, cap_rect.top() + 1.0), Pos2::new(cap_rect.right() - 2.5, cap_rect.top() + 1.0)],
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 95)),
        );
        p.rect_stroke(
            cap_rect,
            3.0,
            Stroke::new(1.0, if resp.hovered() || resp.dragged() { Color32::from_gray(180) } else { Color32::from_gray(46) }),
            egui::StrokeKind::Inside,
        );
        p.line_segment(
            [Pos2::new(cap_rect.left() + 2.5, cap_y), Pos2::new(cap_rect.right() - 2.5, cap_y)],
            Stroke::new(2.0, accent_line),
        );

        changed
    }

    pub fn draw_fx_console(&mut self, ui: &mut egui::Ui, screen_h: f32) {
        let th = self.theme();
        let track_count = self.telemetry.track_count.clamp(1, MAX_TRACKS);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), screen_h), Sense::hover());
        let p = ui.painter_at(rect);

        let wood_w = 6.0f32;
        let chassis_bg = th.panel;
        let gold_panel = th.panel;
        let gold_dark = th.panel_border;

        p.rect_filled(rect, 10.0, chassis_bg);
        p.rect_stroke(rect, 10.0, Stroke::new(1.2, th.panel_border), egui::StrokeKind::Inside);

        let inner = rect.shrink2(Vec2::new(wood_w + 6.0, 6.0));
        let master_ratio = if track_count <= 4 {
            0.52
        } else if track_count <= 8 {
            0.44
        } else {
            0.36
        };
        let master_sec_w = (inner.width() * master_ratio)
            .min((inner.width() - 186.0).max(200.0))
            .clamp(200.0, 480.0);
        let mixer_w = (inner.width() - master_sec_w - 6.0).max(180.0);

        let mixer_rect = Rect::from_min_size(inner.min, Vec2::new(mixer_w, inner.height()));
        let master_rect = Rect::from_min_size(
            Pos2::new(mixer_rect.right() + 6.0, inner.top()),
            Vec2::new(master_sec_w, inner.height()),
        );

        let strip_gap = 3.0;
        let ideal_strip_w = (mixer_rect.width() - strip_gap * (track_count.saturating_sub(1) as f32))
            / track_count as f32;
        let strip_w = ideal_strip_w.max(44.0);
        let playhead = self.telemetry.playhead;
        let auto_on_global = self.automation_mode;

        // --- SECCIÓN IZQUIERDA: CANALES RESPONSIVOS CON KNOBS DE EQ + FADER ---
        ui.scope_builder(egui::UiBuilder::new().max_rect(mixer_rect), |ui| {
            egui::ScrollArea::horizontal()
                .id_salt("rack_mixer_hscroll")
                .scroll([ideal_strip_w < 36.0, false])
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = strip_gap;
                        for t in 0..track_count {
                            let t_col = TRACK_COLORS[t % MAX_TRACKS];
                            let is_sel = self.rack_selected_track == t;
                            let is_armed = self.telemetry.armed_tracks[t];
                            let is_muted = self.telemetry.muted[t];
                            let is_soloed = self.telemetry.soloed[t];

                            let mut fx = self.track_fx_ui[t];
                            let mut pan_live = self.telemetry.pans[t];
                            let auto = &self.telemetry.track_auto[t];
                            if auto.enabled {
                                if let Some(v) = eval_automation_lane(&auto.vol, playhead) {
                                    fx.volume = TrackAutoParam::Vol.norm_to_real(v);
                                }
                                if let Some(pn) = eval_automation_lane(&auto.pan, playhead) {
                                    pan_live = TrackAutoParam::Pan.norm_to_real(pn);
                                }
                            }

                            let (strip_r, _) =
                                ui.allocate_exact_size(Vec2::new(strip_w, mixer_rect.height()), Sense::hover());
                            let sp = ui.painter_at(strip_r);

                            sp.rect_filled(
                                strip_r,
                                5.0,
                                if is_sel {
                                    th.surface_alt
                                } else {
                                    th.panel
                                },
                            );
                            sp.rect_stroke(
                                strip_r,
                                5.0,
                                Stroke::new(
                                    if is_sel { 1.8 } else { 1.0 },
                                    if is_sel { t_col } else { th.panel_border },
                                ),
                                egui::StrokeKind::Inside,
                            );

                            let badge_h = 18.0;
                            let badge_r = Rect::from_min_size(strip_r.min, Vec2::new(strip_w, badge_h));
                            sp.rect_filled(badge_r, egui::CornerRadius { nw: 5, ne: 5, sw: 0, se: 0 }, t_col);
                            let role = self.telemetry.track_roles[t];
                            if role == TrackRole::Standard {
                                sp.text(
                                    badge_r.center(),
                                    egui::Align2::CENTER_CENTER,
                                    format!("{:02}", t + 1),
                                    egui::FontId::monospace(10.0),
                                    Color32::BLACK,
                                );
                            } else {
                                sp.text(
                                    Pos2::new(badge_r.left() + 6.0, badge_r.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    format!("{:02}", t + 1),
                                    egui::FontId::monospace(9.5),
                                    Color32::BLACK,
                                );
                                let ic = Pos2::new(badge_r.right() - 10.0, badge_r.center().y);
                                if role == TrackRole::Vocal {
                                    // Vector Microphone icon
                                    sp.rect_filled(
                                        Rect::from_center_size(Pos2::new(ic.x, ic.y - 2.0), Vec2::new(4.2, 6.0)),
                                        2.0,
                                        Color32::BLACK,
                                    );
                                    sp.line_segment(
                                        [Pos2::new(ic.x, ic.y + 1.5), Pos2::new(ic.x, ic.y + 4.8)],
                                        Stroke::new(1.3, Color32::BLACK),
                                    );
                                    sp.line_segment(
                                        [Pos2::new(ic.x - 2.5, ic.y + 4.8), Pos2::new(ic.x + 2.5, ic.y + 4.8)],
                                        Stroke::new(1.3, Color32::BLACK),
                                    );
                                } else {
                                    // Vector Amp/Cab icon for Instrument
                                    let cab_ic = Rect::from_center_size(ic, Vec2::new(10.0, 8.5));
                                    sp.rect_stroke(cab_ic, 1.5, Stroke::new(1.3, Color32::BLACK), egui::StrokeKind::Inside);
                                    sp.circle_stroke(Pos2::new(ic.x - 2.2, ic.y + 0.5), 1.6, Stroke::new(1.1, Color32::BLACK));
                                    sp.circle_stroke(Pos2::new(ic.x + 2.2, ic.y + 0.5), 1.6, Stroke::new(1.1, Color32::BLACK));
                                }
                            }

                            let body_r = Rect::from_min_max(
                                Pos2::new(strip_r.left() + 2.0, strip_r.top() + badge_h + 3.0),
                                Pos2::new(strip_r.right() - 2.0, strip_r.bottom() - 3.0),
                            );
                            let inner_w = body_r.width();
                            let eq_knob_sz = (inner_w * 0.44).clamp(18.0, 26.0);

                            ui.scope_builder(egui::UiBuilder::new().max_rect(body_r), |ui| {
                                ui.vertical_centered(|ui| {
                                    ui.spacing_mut().item_spacing.y = 2.0;

                                    let role_col = match role {
                                        TrackRole::Standard => Color32::from_gray(165),
                                        TrackRole::Vocal => TE_VIOLET,
                                        TrackRole::Instrument => TE_ORANGE,
                                        TrackRole::Midi => TE_CYAN,
                                    };
                                    if Self::strip_mini_button(
                                        ui,
                                        role.label(),
                                        role != TrackRole::Standard,
                                        role_col,
                                        inner_w,
                                    )
                                    .clicked()
                                    {
                                        let next_role = role.next();
                                        self.rack_selected_track = t;
                                        let _ = self.cmd_tx.push(TransportCmd::SelectTrack(t));
                                        if self.track_has_custom_fx_or_preset(t) {
                                            self.pending_role_change = Some((t, next_role));
                                        } else {
                                            self.apply_track_role_change(t, next_role);
                                        }
                                    }

                                    let has_fx = fx.delay_enabled
                                        || fx.reverb_enabled
                                        || fx.chorus_enabled
                                        || fx.chip_enabled;
                                    let fx_open_this = self.rack_fx_open == Some(t);
                                    if Self::strip_mini_button(
                                        ui,
                                        "FX",
                                        fx_open_this || has_fx,
                                        if fx_open_this { TE_CYAN } else { t_col },
                                        inner_w,
                                    )
                                    .clicked()
                                    {
                                        self.rack_selected_track = t;
                                        if self.rack_fx_open == Some(t) {
                                            self.rack_fx_open = None;
                                        } else {
                                            self.rack_fx_open = Some(t);
                                        }
                                        let _ = self.cmd_tx.push(TransportCmd::SelectTrack(t));
                                    }

                                    // 3 Knobs físicos de EQ por track (LO, MID, HI) con doble clic a 0.0 dB
                                    for (eq_lbl, cur_v, eq_col) in [
                                        ("LO", fx.eq_low, TE_CYAN),
                                        ("MID", fx.eq_mid, TE_AMBER),
                                        ("HI", fx.eq_high, TE_MINT),
                                    ] {
                                        let mut eq_val = cur_v;
                                        if Self::channel_eq_knob(ui, eq_lbl, &mut eq_val, eq_col, eq_knob_sz) {
                                            match eq_lbl {
                                                "LO" => fx.eq_low = eq_val,
                                                "MID" => fx.eq_mid = eq_val,
                                                _ => fx.eq_high = eq_val,
                                            }
                                            self.track_fx_ui[t] = fx;
                                            let _ = self.cmd_tx.push(TransportCmd::SetTrackFx(t, fx));
                                        }
                                    }

                                    let mut pan_edit = pan_live;
                                    let pan_txt = if pan_edit.abs() < 0.05 {
                                        "C".to_string()
                                    } else if pan_edit < 0.0 {
                                        format!("L{:.0}", pan_edit.abs() * 100.0)
                                    } else {
                                        format!("R{:.0}", pan_edit * 100.0)
                                    };
                                    let pan_resp = ui.add_sized(
                                        [inner_w.min(44.0), 15.0],
                                        egui::DragValue::new(&mut pan_edit)
                                            .range(-1.0..=1.0)
                                            .speed(0.02)
                                            .custom_formatter(|_, _| pan_txt.clone()),
                                    );
                                    if pan_resp.double_clicked() {
                                        let _ = self.cmd_tx.push(TransportCmd::SetTrackPan(t, 0.0));
                                    } else if pan_resp.changed() {
                                        let _ = self.cmd_tx.push(TransportCmd::SetTrackPan(t, pan_edit));
                                    }

                                    if Self::strip_mini_button(ui, "R", is_armed, TE_CORAL, inner_w).clicked() {
                                        let multi = ui.input(|i| i.modifiers.ctrl || i.modifiers.command);
                                        let _ = self.cmd_tx.push(if multi {
                                            TransportCmd::ToggleArmAdd(t)
                                        } else {
                                            TransportCmd::ToggleArm(t)
                                        });
                                        self.rack_selected_track = t;
                                        let _ = self.cmd_tx.push(TransportCmd::SelectTrack(t));
                                        if !has_fx && role != TrackRole::Vocal {
                                            self.rack_fx_open = None;
                                        }
                                    }
                                    if Self::strip_mini_button(ui, "M", is_muted, TE_AMBER, inner_w).clicked() {
                                        let _ = self.cmd_tx.push(TransportCmd::ToggleMute(t));
                                    }
                                    if Self::strip_mini_button(ui, "S", is_soloed, TE_MINT, inner_w).clicked() {
                                        let multi = ui.input(|i| i.modifiers.ctrl || i.modifiers.command);
                                        let _ = self.cmd_tx.push(if multi {
                                            TransportCmd::ToggleSoloAdd(t)
                                        } else {
                                            TransportCmd::ToggleSolo(t)
                                        });
                                    }

                                    let fader_h = (ui.available_height() - 16.0).max(52.0);
                                    let mut vol_edit = fx.volume;
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 3.0;
                                        let fader_w = (inner_w - 8.0).max(16.0);
                                        if Self::vertical_fader(
                                            ui,
                                            &mut vol_edit,
                                            0.0,
                                            1.5,
                                            1.0,
                                            Color32::from_rgb(236, 238, 242),
                                            t_col,
                                            fader_h,
                                            fader_w,
                                        ) {
                                            fx.volume = vol_edit;
                                            self.track_fx_ui[t] = fx;
                                            let _ = self.cmd_tx.push(TransportCmd::SetTrackFx(t, fx));
                                        }
                                        let (m_lr, _) =
                                            ui.allocate_exact_size(Vec2::new(9.0, fader_h), Sense::hover());
                                        let ml_r = Rect::from_min_max(
                                            m_lr.min,
                                            Pos2::new(m_lr.left() + 3.8, m_lr.bottom()),
                                        );
                                        let mr_r = Rect::from_min_max(
                                            Pos2::new(m_lr.right() - 3.8, m_lr.top()),
                                            m_lr.max,
                                        );
                                        Self::draw_vertical_led_meter(
                                            ui.painter(),
                                            ml_r,
                                            self.telemetry.track_peaks_l[t],
                                            20,
                                        );
                                        Self::draw_vertical_led_meter(
                                            ui.painter(),
                                            mr_r,
                                            self.telemetry.track_peaks_r[t],
                                            20,
                                        );
                                    });

                                    let vol_db = if fx.volume <= 0.001 {
                                        "-inf dB".to_string()
                                    } else {
                                        format!("{:+.1} dB", 20.0 * fx.volume.log10())
                                    };
                                    ui.label(
                                        egui::RichText::new(vol_db)
                                            .monospace()
                                            .size(9.0)
                                            .color(t_col),
                                    );
                                });
                            });
                        }
                    });
                });
        });

        // --- SECCIÓN DERECHA: MASTER TAPE + FADER MAIN GRANDE + 20 PRESETS POR EFECTO ---
        p.rect_filled(master_rect, 6.0, gold_panel);
        p.rect_stroke(master_rect, 6.0, Stroke::new(1.5, gold_dark), egui::StrokeKind::Inside);

        let m_inner = master_rect.shrink(7.0);
        let fx_open_track = self.rack_fx_open.map(|t| t.min(track_count - 1));
        let top_master_h = if fx_open_track.is_some() {
            (m_inner.height() * 0.34).clamp(145.0, 178.0)
        } else {
            m_inner.height()
        };
        let top_master_r = Rect::from_min_size(m_inner.min, Vec2::new(m_inner.width(), top_master_h));
        let bot_fx_r = Rect::from_min_max(
            Pos2::new(m_inner.left(), top_master_r.bottom() + 6.0),
            m_inner.max,
        );

        p.rect_filled(top_master_r, 6.0, th.surface);
        p.rect_stroke(top_master_r, 6.0, Stroke::new(1.2, th.panel_border), egui::StrokeKind::Inside);

        let mut live_drive = self.master_drive_ui;
        let mut live_grain = self.master_grain_ui;
        let mut live_speed = self.master_speed_ui;
        if self.telemetry.master_auto.enabled {
            if let Some(d) = eval_automation_lane(&self.telemetry.master_auto.drive, playhead) {
                live_drive = MasterAutoParam::Drive.norm_to_real(d);
            }
            if let Some(g) = eval_automation_lane(&self.telemetry.master_auto.grain, playhead) {
                live_grain = MasterAutoParam::Grain.norm_to_real(g);
            }
            if let Some(s) = eval_automation_lane(&self.telemetry.master_auto.speed, playhead) {
                live_speed = MasterAutoParam::Speed.norm_to_real(s);
            }
        }

        ui.scope_builder(egui::UiBuilder::new().max_rect(top_master_r.shrink(7.0)), |ui| {
            let expanded_master = top_master_r.height() > 260.0;
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    let left_w = (top_master_r.width() - 84.0).max(168.0);
                    ui.set_width(left_w);
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("MASTER TAPE")
                                .monospace()
                                .size(10.5)
                                .color(TE_ORANGE),
                        );
                        let m_on = self.telemetry.master_tape_enabled;
                        if Self::te_button(ui, if m_on { "ON" } else { "OFF" }, m_on, TE_ORANGE).clicked() {
                            let _ = self.cmd_tx.push(TransportCmd::ToggleMasterTape);
                        }
                        if expanded_master {
                            let rev_on = self.telemetry.tape_reverse;
                            if Self::te_button(ui, "REV", rev_on, TE_CORAL).clicked() && !self.telemetry.is_recording {
                                let _ = self.cmd_tx.push(TransportCmd::SetTapeReverse(!rev_on));
                            }
                        }
                        if (live_speed - 1.0).abs() > 0.01 {
                            if Self::te_button(ui, "1.0x", true, TE_AMBER).clicked() {
                                self.master_speed_ui = 1.0;
                                let _ = self.cmd_tx.push(TransportCmd::SetMasterSpeed(1.0));
                            }
                        }
                    });

                    if expanded_master {
                        ui.add_space(10.0);

                        // Dual Vintage Analog Needle VU Meters (L / R)
                        let vu_h = 104.0;
                        let (vu_row_r, _) = ui.allocate_exact_size(Vec2::new(left_w - 4.0, vu_h), Sense::hover());
                        let vp = ui.painter_at(vu_row_r);
                        let gap = 6.0;
                        let each_w = (vu_row_r.width() - gap) * 0.5;
                        for (ci, (lbl, peak_lin)) in [("VU L", self.telemetry.master_peak_l), ("VU R", self.telemetry.master_peak_r)].iter().enumerate() {
                            let r = Rect::from_min_size(
                                Pos2::new(vu_row_r.left() + ci as f32 * (each_w + gap), vu_row_r.top()),
                                Vec2::new(each_w, vu_h),
                            );
                            // Warm backlit vintage VU glass face
                            vp.rect_filled(r, 5.5, Color32::from_rgb(22, 20, 17));
                            vp.rect_stroke(r, 5.5, Stroke::new(1.0, Color32::from_rgb(58, 52, 42)), egui::StrokeKind::Inside);
                            let inner = r.shrink(4.0);
                            vp.rect_filled(inner, 3.5, Color32::from_rgb(30, 25, 19));

                            let pivot = Pos2::new(inner.center().x, inner.bottom() + 8.0);
                            let arc_r = (inner.width() * 0.44).min(inner.height() * 0.80);

                            // Scale arc (-20 dB .. 0 dB amber, 0 .. +3 dB coral) batched as 2 polylines
                            let a_start = -PI * 0.78;
                            let a_end = -PI * 0.22;
                            let split = 0.74f32;
                            let mut amber_pts = Vec::with_capacity(14);
                            for s in 0..=13 {
                                let t = (s as f32 / 13.0) * split;
                                let ang = egui::lerp(a_start..=a_end, t);
                                amber_pts.push(Pos2::new(pivot.x + ang.cos() * arc_r, pivot.y + ang.sin() * arc_r));
                            }
                            vp.add(Shape::line(amber_pts, Stroke::new(1.5, Color32::from_rgb(218, 180, 114))));
                            let mut red_pts = Vec::with_capacity(7);
                            for s in 0..=6 {
                                let t = split + (s as f32 / 6.0) * (1.0 - split);
                                let ang = egui::lerp(a_start..=a_end, t);
                                red_pts.push(Pos2::new(pivot.x + ang.cos() * arc_r, pivot.y + ang.sin() * arc_r));
                            }
                            vp.add(Shape::line(red_pts, Stroke::new(1.5, TE_CORAL)));
                            for (tick_norm, tick_lbl) in [(0.0f32, "-20"), (0.36, "-7"), (0.62, "-3"), (0.76, "0"), (1.0, "+3")] {
                                let ang = egui::lerp(a_start..=a_end, tick_norm);
                                let col = if tick_norm >= 0.74 { TE_CORAL } else { Color32::from_rgb(178, 148, 98) };
                                vp.line_segment(
                                    [
                                        Pos2::new(pivot.x + ang.cos() * (arc_r - 5.0), pivot.y + ang.sin() * (arc_r - 5.0)),
                                        Pos2::new(pivot.x + ang.cos() * (arc_r + 1.5), pivot.y + ang.sin() * (arc_r + 1.5)),
                                    ],
                                    Stroke::new(1.0, col),
                                );
                                vp.text(
                                    Pos2::new(pivot.x + ang.cos() * (arc_r + 9.0), pivot.y + ang.sin() * (arc_r + 9.0)),
                                    egui::Align2::CENTER_CENTER,
                                    tick_lbl,
                                    egui::FontId::monospace(6.8),
                                    col,
                                );
                            }

                            // Needle position (dB logarithmic curve)
                            let db = if *peak_lin > 0.0004 {
                                (20.0 * peak_lin.log10()).clamp(-36.0, 3.0)
                            } else {
                                -36.0
                            };
                            let needle_norm = ((db + 36.0) / 39.0).clamp(0.0, 1.0);
                            let n_ang = egui::lerp(a_start..=a_end, needle_norm);
                            let tip = Pos2::new(
                                pivot.x + n_ang.cos() * (arc_r + 2.0),
                                pivot.y + n_ang.sin() * (arc_r + 2.0),
                            );
                            let base = Pos2::new(
                                pivot.x + n_ang.cos() * (arc_r * 0.24),
                                pivot.y + n_ang.sin() * (arc_r * 0.24),
                            );
                            vp.line_segment([base, tip], Stroke::new(1.6, if needle_norm > 0.82 { TE_CORAL } else { Color32::from_rgb(245, 224, 182) }));

                            vp.text(
                                Pos2::new(inner.left() + 6.0, inner.bottom() - 8.0),
                                egui::Align2::LEFT_CENTER,
                                *lbl,
                                egui::FontId::monospace(8.0),
                                Color32::from_rgb(180, 154, 108),
                            );
                            let db_txt = if *peak_lin > 0.0008 {
                                format!("{:+.0} dB", db)
                            } else {
                                "-inf".to_string()
                            };
                            vp.text(
                                Pos2::new(inner.right() - 6.0, inner.bottom() - 8.0),
                                egui::Align2::RIGHT_CENTER,
                                db_txt,
                                egui::FontId::monospace(8.0),
                                if needle_norm > 0.82 { TE_CORAL } else { Color32::from_rgb(165, 146, 112) },
                            );
                        }

                        ui.add_space(14.0);

                        // 3 Hardware Rotary Knobs: DRIVE / GRAIN / SPEED (clean single readout)
                        let m_on = self.telemetry.master_tape_enabled;
                        ui.columns(3, |cols| {
                            let mut d_edit = live_drive;
                            if Self::knob_with_default(&mut cols[0], "DRIVE", &mut d_edit, 1.25, 1.0, 5.0, TE_ORANGE, m_on, 52.0) {
                                self.master_drive_ui = d_edit;
                                let _ = self.cmd_tx.push(TransportCmd::SetMasterDrive(d_edit));
                            }
                            let mut g_edit = live_grain;
                            if Self::knob_with_default(&mut cols[1], "GRAIN", &mut g_edit, 0.0, 0.0, 0.05, TE_AMBER, m_on, 52.0) {
                                self.master_grain_ui = g_edit;
                                let _ = self.cmd_tx.push(TransportCmd::SetMasterGrain(g_edit));
                            }
                            let mut s_edit = live_speed;
                            if Self::knob_with_default(&mut cols[2], "SPEED", &mut s_edit, 1.0, 0.40, 1.60, TE_CYAN, m_on, 52.0) {
                                self.master_speed_ui = s_edit;
                                let _ = self.cmd_tx.push(TransportCmd::SetMasterSpeed(s_edit));
                            }
                        });

                        ui.add_space(14.0);

                        // Full-height Reel-to-Reel Deck Bay filling cleanly down to the bottom margin
                        if self.telemetry.tape_velocity.abs() > 0.005 {
                            let dt_s = (ui.input(|i| i.stable_dt) * 60.0).clamp(0.1, 3.0);
                            self.reel_angle += 0.045 * self.telemetry.tape_velocity * dt_s;
                        }
                        let rem_h = (top_master_r.bottom() - ui.cursor().top() - 10.0).max(116.0);
                        let (bay_r, bay_resp) = ui.allocate_exact_size(Vec2::new(left_w - 4.0, rem_h), Sense::click());
                        if bay_resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if bay_resp.clicked() {
                            self.current_tab = ScreenTab::Tape;
                        }
                        let bp = ui.painter_at(bay_r);
                        bp.rect_filled(bay_r, 6.0, Color32::from_rgb(10, 12, 16));
                        bp.rect_stroke(
                            bay_r,
                            6.0,
                            Stroke::new(1.0, if bay_resp.hovered() { Color32::from_rgb(66, 74, 90) } else { Color32::from_rgb(38, 42, 52) }),
                            egui::StrokeKind::Inside,
                        );

                        let r_rad = (bay_r.height() * 0.30).min(bay_r.width() * 0.20).clamp(22.0, 56.0);
                        let cy = bay_r.center().y - 6.0;
                        let lc = Pos2::new(bay_r.left() + bay_r.width() * 0.28, cy);
                        let rc = Pos2::new(bay_r.left() + bay_r.width() * 0.72, cy);
                        let tape_ratio = (self.telemetry.playhead as f32 / MAX_SAMPLES as f32).clamp(0.0, 1.0);
                        let l_tape = r_rad * (0.36 + (1.0 - tape_ratio) * 0.54);
                        let r_tape = r_rad * (0.36 + tape_ratio * 0.54);
                        let reel_col = if self.telemetry.tape_reverse { TE_CORAL } else { Color32::from_rgb(188, 195, 208) };

                        for (ri, (c, tr)) in [(lc, l_tape), (rc, r_tape)].iter().enumerate() {
                            let ang = if ri == 0 { self.reel_angle } else { self.reel_angle * 0.94 };
                            bp.circle_filled(*c, *tr, Color32::from_rgb(24, 27, 34));
                            bp.circle_stroke(*c, *tr, Stroke::new(0.8, Color32::from_rgb(48, 54, 66)));
                            bp.circle_stroke(*c, r_rad, Stroke::new(1.6, reel_col));
                            bp.circle_stroke(*c, r_rad * 0.30, Stroke::new(1.2, reel_col));
                            bp.circle_filled(*c, 3.0, if self.telemetry.tape_reverse { TE_CORAL } else { TE_CYAN });
                            for k in 0..3 {
                                let a = ang + k as f32 * (2.0 * PI / 3.0);
                                bp.line_segment(
                                    [
                                        Pos2::new(c.x + a.cos() * (r_rad * 0.30), c.y + a.sin() * (r_rad * 0.30)),
                                        Pos2::new(c.x + a.cos() * (r_rad * 0.88), c.y + a.sin() * (r_rad * 0.88)),
                                    ],
                                    Stroke::new(1.5, reel_col),
                                );
                            }
                        }
                        // Guide rollers + tape path + head block
                        let hy = bay_r.bottom() - 22.0;
                        let g1 = Pos2::new(bay_r.left() + bay_r.width() * 0.22, hy);
                        let g2 = Pos2::new(bay_r.left() + bay_r.width() * 0.78, hy);
                        bp.line_segment([Pos2::new(lc.x - r_rad, cy), g1], Stroke::new(1.1, Color32::from_gray(96)));
                        bp.line_segment([g1, g2], Stroke::new(1.1, Color32::from_gray(96)));
                        bp.line_segment([g2, Pos2::new(rc.x + r_rad, cy)], Stroke::new(1.1, Color32::from_gray(96)));
                        bp.circle_stroke(g1, 4.5, Stroke::new(1.2, Color32::from_gray(145)));
                        bp.circle_stroke(g2, 4.5, Stroke::new(1.2, Color32::from_gray(145)));
                        bp.rect_filled(
                            Rect::from_center_size(Pos2::new(bay_r.center().x, hy - 3.0), Vec2::new(14.0, 9.0)),
                            2.0,
                            if self.telemetry.is_recording {
                                TE_ORANGE
                            } else if self.telemetry.tape_reverse {
                                TE_CORAL
                            } else {
                                TE_MINT
                            },
                        );

                        // Timecode + BPM readout
                        let secs = self.telemetry.playhead as f32 / self.sample_rate;
                        let mins = (secs / 60.0).floor() as u32;
                        let rem_s = secs % 60.0;
                        bp.text(
                            Pos2::new(bay_r.left() + 10.0, bay_r.top() + 12.0),
                            egui::Align2::LEFT_CENTER,
                            format!("{:02}:{:05.2}", mins, rem_s),
                            egui::FontId::monospace(9.5),
                            Color32::from_rgb(192, 198, 210),
                        );
                        bp.text(
                            Pos2::new(bay_r.right() - 10.0, bay_r.top() + 12.0),
                            egui::Align2::RIGHT_CENTER,
                            format!("{:.0} BPM", self.telemetry.bpm),
                            egui::FontId::monospace(9.5),
                            TE_AMBER,
                        );
                    } else {
                        // Compact mode when Track FX drawer is open below
                        ui.add_space(4.0);
                        let m_on = self.telemetry.master_tape_enabled;
                        ui.columns(3, |cols| {
                            let mut d_edit = live_drive;
                            if Self::knob_with_default(&mut cols[0], "DRV", &mut d_edit, 1.25, 1.0, 5.0, TE_ORANGE, m_on, 36.0) {
                                self.master_drive_ui = d_edit;
                                let _ = self.cmd_tx.push(TransportCmd::SetMasterDrive(d_edit));
                            }
                            let mut g_edit = live_grain;
                            if Self::knob_with_default(&mut cols[1], "GRN", &mut g_edit, 0.0, 0.0, 0.05, TE_AMBER, m_on, 36.0) {
                                self.master_grain_ui = g_edit;
                                let _ = self.cmd_tx.push(TransportCmd::SetMasterGrain(g_edit));
                            }
                            let mut s_edit = live_speed;
                            if Self::knob_with_default(&mut cols[2], "SPD", &mut s_edit, 1.0, 0.40, 1.60, TE_CYAN, m_on, 36.0) {
                                self.master_speed_ui = s_edit;
                                let _ = self.cmd_tx.push(TransportCmd::SetMasterSpeed(s_edit));
                            }
                        });
                    }
                });

                ui.separator();

                ui.vertical_centered(|ui| {
                    ui.label(egui::RichText::new("MAIN").monospace().size(9.0).color(TE_CORAL));
                    let main_fader_h = (top_master_r.height() - 44.0).max(88.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        if Self::vertical_fader(
                            ui,
                            &mut self.master_gain_ui,
                            0.25,
                            3.0,
                            1.45,
                            TE_CORAL,
                            Color32::WHITE,
                            main_fader_h,
                            30.0,
                        ) {
                            let _ = self.cmd_tx.push(TransportCmd::SetMasterGain(self.master_gain_ui));
                        }
                        let (mm_lr, _) =
                            ui.allocate_exact_size(Vec2::new(13.0, main_fader_h), Sense::hover());
                        let mml_r = Rect::from_min_max(
                            mm_lr.min,
                            Pos2::new(mm_lr.left() + 5.5, mm_lr.bottom()),
                        );
                        let mmr_r = Rect::from_min_max(
                            Pos2::new(mm_lr.right() - 5.5, mm_lr.top()),
                            mm_lr.max,
                        );
                        Self::draw_vertical_led_meter(
                            ui.painter(),
                            mml_r,
                            self.telemetry.master_peak_l,
                            24,
                        );
                        Self::draw_vertical_led_meter(
                            ui.painter(),
                            mmr_r,
                            self.telemetry.master_peak_r,
                            24,
                        );
                    });
                    let main_db = if self.master_gain_ui <= 0.001 {
                        "-inf dB".to_string()
                    } else {
                        format!("{:+.1} dB", 20.0 * self.master_gain_ui.log10())
                    };
                    ui.label(
                        egui::RichText::new(main_db)
                            .monospace()
                            .size(9.0)
                            .color(Color32::WHITE),
                    );
                });
            });
        });

        let Some(sel_t) = fx_open_track else {
            return;
        };

        p.rect_filled(bot_fx_r, 6.0, th.surface_alt);
        p.rect_stroke(bot_fx_r, 6.0, Stroke::new(1.2, th.panel_border), egui::StrokeKind::Inside);

        let sel_col = TRACK_COLORS[sel_t % MAX_TRACKS];
        let mut fx = self.track_fx_ui[sel_t];

        let sel_auto_enabled = self.telemetry.track_auto[sel_t].enabled;
        if sel_auto_enabled {
            let sel_auto = &self.telemetry.track_auto[sel_t];
            if let Some(dm) = eval_automation_lane(&sel_auto.delay_mix, playhead) {
                fx.delay_mix = TrackAutoParam::DelayMix.norm_to_real(dm);
            }
            if let Some(rm) = eval_automation_lane(&sel_auto.reverb_mix, playhead) {
                fx.reverb_mix = TrackAutoParam::ReverbMix.norm_to_real(rm);
            }
            if let Some(cc) = eval_automation_lane(&sel_auto.chip_crush, playhead) {
                fx.chip_crush = TrackAutoParam::ChipCrush.norm_to_real(cc);
            }
        }

        let mut fx_changed = false;
        let d_pre = DELAY_PRESETS[fx.delay_preset % DELAY_PRESETS.len()];
        let r_pre = REVERB_PRESETS[fx.reverb_preset % REVERB_PRESETS.len()];
        let c_pre = CHORUS_PRESETS[fx.chorus_preset % CHORUS_PRESETS.len()];
        let h_pre = CHIP_PRESETS[fx.chip_preset % CHIP_PRESETS.len()];

        ui.scope_builder(egui::UiBuilder::new().max_rect(bot_fx_r.shrink(7.0)), |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(&self.telemetry.track_names[sel_t])
                        .monospace()
                        .size(10.0)
                        .color(sel_col),
                );
                let vst_cnt = self.track_vst_ui[sel_t].iter().filter(|s| s.is_some()).count();
                let vst_lbl = if vst_cnt > 0 {
                    format!("PLUGINS {}", vst_cnt)
                } else {
                    "PLUGINS".to_string()
                };
                if Self::te_button(ui, "FX", !self.rack_vst_mode, sel_col).clicked() {
                    self.rack_vst_mode = false;
                }
                if Self::te_button(ui, &vst_lbl, self.rack_vst_mode, TE_CYAN).clicked() {
                    self.rack_vst_mode = true;
                    if !self.vst_scanned {
                        self.vst_catalog = crate::vst_host::scan_vst_plugins();
                        self.vst_scanned = true;
                    }
                }
                if auto_on_global || sel_auto_enabled {
                    ui.label(egui::RichText::new("[AUTO]").monospace().size(9.0).color(TE_AMBER));
                }

                let sel_role = self.telemetry.track_roles[sel_t];
                if sel_role == TrackRole::Vocal {
                    let v_idx = self.selected_vocal_preset[sel_t] % VOCAL_PRESETS.len();
                    let cur_vp = &VOCAL_PRESETS[v_idx];
                    egui::ComboBox::from_id_salt(("vox_preset_combo", sel_t))
                        .selected_text(egui::RichText::new(cur_vp.name).monospace().size(9.0))
                        .width(165.0)
                        .show_ui(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.vocal_search_query)
                                        .hint_text("Search...")
                                        .desired_width(135.0),
                                );
                                if !self.vocal_search_query.is_empty() && ui.small_button("X").clicked() {
                                    self.vocal_search_query.clear();
                                }
                            });
                            ui.separator();
                            let vq = self.vocal_search_query.trim().to_lowercase();
                            let mut last_cat = "";
                            for (idx, vp) in VOCAL_PRESETS.iter().enumerate() {
                                if !vq.is_empty()
                                    && !vp.name.to_lowercase().contains(&vq)
                                    && !vp.category.to_lowercase().contains(&vq)
                                {
                                    continue;
                                }
                                if vp.category != last_cat {
                                    if !last_cat.is_empty() {
                                        ui.separator();
                                    }
                                    last_cat = vp.category;
                                    ui.label(egui::RichText::new(last_cat).monospace().size(8.5).color(TE_VIOLET));
                                }
                                if ui.selectable_label(v_idx == idx, vp.name).clicked() {
                                    self.selected_vocal_preset[sel_t] = idx;
                                    let _ = self.cmd_tx.push(TransportCmd::SetTrackPresetIdx {
                                        track: sel_t,
                                        is_amp: false,
                                        idx: idx as u8,
                                    });
                                    vp.apply_to(&mut fx);
                                    fx_changed = true;
                                }
                            }
                        });
                } else if sel_role == TrackRole::Instrument {
                    if Self::te_button(ui, "OPEN AMP SIM", fx.amp.enabled, TE_ORANGE).clicked() {
                        self.switch_tab(ScreenTab::Amp);
                    }
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if Self::te_button(ui, "X", false, TE_CORAL).clicked() {
                        self.rack_fx_open = None;
                    }
                });
            });
            ui.separator();

            if self.rack_vst_mode {
                let open_plugins_folder = || {
                    let dir = crate::vst_host::plugins_dir();
                    #[cfg(target_os = "linux")]
                    let _ = std::process::Command::new("xdg-open").arg(&dir).spawn();
                    #[cfg(target_os = "windows")]
                    let _ = std::process::Command::new("explorer").arg(&dir).spawn();
                };

                if let Some(pick_slot) = self.vst_picker_slot {
                    ui.horizontal(|ui| {
                        if Self::te_button(ui, "< BACK", false, TE_AMBER).clicked() {
                            self.vst_picker_slot = None;
                        }
                        ui.label(
                            egui::RichText::new(format!("SLOT {:02}", pick_slot + 1))
                                .monospace()
                                .size(9.5)
                                .color(TE_CYAN),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if Self::te_button(ui, "FOLDER", false, TE_AMBER).clicked() {
                                open_plugins_folder();
                            }
                            if Self::te_button(ui, "SCAN", false, TE_MINT).clicked() {
                                self.vst_catalog = crate::vst_host::scan_vst_plugins();
                                self.vst_scanned = true;
                            }
                        });
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.vst_search_query)
                                .hint_text("Search...")
                                .desired_width(ui.available_width() - 28.0),
                        );
                        if !self.vst_search_query.is_empty() && Self::te_button(ui, "X", false, TE_CORAL).clicked() {
                            self.vst_search_query.clear();
                        }
                    });
                    ui.add_space(4.0);
                    // Format section filter tabs: ALL | VST3 | VST2 | CLAP | LADSPA
                    ui.horizontal_wrapped(|ui| {
                        let cnt_all = self.vst_catalog.len();
                        let cnt_vst3 = self.vst_catalog.iter().filter(|p| p.format == crate::vst_host::VstFormat::Vst3).count();
                        let cnt_vst2 = self.vst_catalog.iter().filter(|p| p.format == crate::vst_host::VstFormat::Vst2).count();
                        let cnt_clap = self.vst_catalog.iter().filter(|p| p.format == crate::vst_host::VstFormat::Clap).count();
                        let cnt_ladspa = self.vst_catalog.iter().filter(|p| p.format == crate::vst_host::VstFormat::Ladspa).count();

                        if Self::te_button(ui, &format!("ALL {}", cnt_all), self.vst_format_filter.is_none(), th.text_primary).clicked() {
                            self.vst_format_filter = None;
                        }
                        for (fmt, cnt, col) in [
                            (crate::vst_host::VstFormat::Vst3, cnt_vst3, TE_CYAN),
                            (crate::vst_host::VstFormat::Vst2, cnt_vst2, TE_AMBER),
                            (crate::vst_host::VstFormat::Clap, cnt_clap, TE_MINT),
                            (crate::vst_host::VstFormat::Ladspa, cnt_ladspa, TE_VIOLET),
                        ] {
                            if cnt == 0 && self.vst_format_filter != Some(fmt) {
                                continue;
                            }
                            let active = self.vst_format_filter == Some(fmt);
                            if Self::te_button(ui, &format!("{} {}", fmt.label(), cnt), active, col).clicked() {
                                self.vst_format_filter = if active { None } else { Some(fmt) };
                            }
                        }
                    });
                    ui.add_space(4.0);
                    let q = self.vst_search_query.trim().to_ascii_lowercase();
                    let list: Vec<crate::vst_host::VstPluginInfo> = self
                        .vst_catalog
                        .iter()
                        .filter(|p| {
                            if let Some(f) = self.vst_format_filter {
                                if p.format != f {
                                    return false;
                                }
                            }
                            q.is_empty()
                                || p.name.to_ascii_lowercase().contains(&q)
                                || p.vendor.to_ascii_lowercase().contains(&q)
                                || p.format.label().to_ascii_lowercase().contains(&q)
                        })
                        .cloned()
                        .collect();

                    if list.is_empty() {
                        ui.add_space(16.0);
                        ui.vertical_centered(|ui| {
                            ui.label(
                                egui::RichText::new("NO PLUGINS FOUND")
                                    .monospace()
                                    .size(9.5)
                                    .color(th.text_muted),
                            );
                            ui.add_space(6.0);
                            if Self::te_button(ui, "OPEN PLUGINS FOLDER", false, TE_CYAN).clicked() {
                                open_plugins_folder();
                            }
                        });
                    } else {
                        egui::ScrollArea::vertical()
                            .id_salt(("vst_browser_scroll", sel_t, pick_slot))
                            .max_height(ui.available_height().max(90.0))
                            .show(ui, |ui| {
                                // Group plugins by vendor into compact 2-column clickable tiles
                                let mut groups: Vec<(String, Vec<crate::vst_host::VstPluginInfo>)> = Vec::new();
                                for info in list {
                                    let vkey = info.vendor.to_ascii_uppercase();
                                    if let Some(last) = groups.last_mut() {
                                        if last.0 == vkey {
                                            last.1.push(info);
                                            continue;
                                        }
                                    }
                                    groups.push((vkey, vec![info]));
                                }

                                let mut load_pick: Option<crate::vst_host::VstPluginInfo> = None;
                                for (vendor_key, items) in groups {
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            egui::RichText::new(&vendor_key)
                                                .monospace()
                                                .size(8.5)
                                                .color(th.text_muted),
                                        );
                                        ui.separator();
                                    });
                                    ui.add_space(3.0);
                                    for row in items.chunks(2) {
                                        ui.columns(2, |cols| {
                                            for (ci, info) in row.iter().enumerate() {
                                                let badge_col = match info.format {
                                                    crate::vst_host::VstFormat::Vst3 => TE_CYAN,
                                                    crate::vst_host::VstFormat::Vst2 => TE_AMBER,
                                                    crate::vst_host::VstFormat::Clap => TE_MINT,
                                                    crate::vst_host::VstFormat::Ladspa => TE_VIOLET,
                                                };
                                                let col_ui = &mut cols[ci];
                                                let tile_w = col_ui.available_width();
                                                let (rect, resp) = col_ui.allocate_exact_size(
                                                    Vec2::new(tile_w, 48.0),
                                                    Sense::click(),
                                                );
                                                let fill = if resp.hovered() { th.surface_alt } else { th.surface };
                                                let stroke_col = if resp.hovered() { badge_col } else { th.panel_border };
                                                let p = col_ui.painter();
                                                p.rect_filled(rect, 5.0, fill);
                                                p.rect_stroke(rect, 5.0, Stroke::new(1.0, stroke_col), egui::StrokeKind::Inside);
                                                // Top-left format badge
                                                p.text(
                                                    Pos2::new(rect.left() + 8.0, rect.top() + 8.0),
                                                    egui::Align2::LEFT_TOP,
                                                    info.format.label(),
                                                    egui::FontId::monospace(8.0),
                                                    badge_col,
                                                );
                                                // Plugin name
                                                let short_name: String = info.name.chars().take(18).collect();
                                                p.text(
                                                    Pos2::new(rect.left() + 8.0, rect.bottom() - 10.0),
                                                    egui::Align2::LEFT_BOTTOM,
                                                    short_name,
                                                    egui::FontId::monospace(9.5),
                                                    th.text_primary,
                                                );
                                                if resp.clicked() {
                                                    load_pick = Some(info.clone());
                                                }
                                            }
                                        });
                                        ui.add_space(4.0);
                                    }
                                    ui.add_space(4.0);
                                }

                                if let Some(info) = load_pick {
                                    match crate::vst_host::load_vst_plugin(
                                        &info,
                                        self.sample_rate,
                                        self.buffer_size.max(512),
                                    ) {
                                        Ok(loaded) => {
                                            let ui_info = loaded.ui_info();
                                            if ui_info.params.is_empty() {
                                                if let Some(ref ed) = ui_info.editor {
                                                    let _ = ed.open();
                                                }
                                            }
                                            self.track_vst_ui[sel_t][pick_slot] = Some(ui_info);
                                            let holder = std::sync::Arc::new(
                                                std::sync::Mutex::new(Some(loaded)),
                                            );
                                            let _ = self.cmd_tx.push(TransportCmd::LoadTrackVst {
                                                track: sel_t,
                                                slot: pick_slot,
                                                plugin: holder,
                                            });
                                            self.vst_picker_slot = None;
                                            self.vst_edit_slot = Some(pick_slot);
                                            self.vst_param_query.clear();
                                        }
                                        Err(err) => {
                                            self.set_banner(err);
                                        }
                                    }
                                }
                            });
                    }
                } else if let Some(edit_slot) = self.vst_edit_slot {
                    let mut close_edit = false;
                    if let Some(slot_ui) = self.track_vst_ui[sel_t][edit_slot].as_mut() {
                        ui.horizontal(|ui| {
                            if Self::te_button(ui, "< BACK", false, TE_AMBER).clicked() {
                                close_edit = true;
                            }
                            ui.label(
                                egui::RichText::new(slot_ui.format.label())
                                    .monospace()
                                    .size(8.5)
                                    .color(TE_CYAN),
                            );
                            ui.label(
                                egui::RichText::new(&slot_ui.name)
                                    .monospace()
                                    .size(10.0)
                                    .color(th.text_primary),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if let Some(ref ed) = slot_ui.editor {
                                    let is_open = ed.is_open();
                                    if Self::te_button(ui, "VIEW", is_open, TE_ORANGE).clicked() {
                                        if is_open {
                                            ed.close();
                                        } else {
                                            let _ = ed.open();
                                        }
                                    }
                                }
                            });
                        });
                        if slot_ui.params.len() > 8 {
                            ui.add_space(4.0);
                            ui.add(
                                egui::TextEdit::singleline(&mut self.vst_param_query)
                                    .hint_text("Search...")
                                    .desired_width(ui.available_width()),
                            );
                        }
                        ui.add_space(4.0);
                        let pq = self.vst_param_query.trim().to_ascii_lowercase();
                        let enabled = slot_ui.enabled;
                        let matched: Vec<usize> = slot_ui
                            .params
                            .iter()
                            .enumerate()
                            .filter(|(_, pr)| pq.is_empty() || pr.name.to_ascii_lowercase().contains(&pq))
                            .map(|(i, _)| i)
                            .collect();

                        if matched.is_empty() {
                            ui.vertical_centered(|ui| {
                                ui.add_space(18.0);
                                if let Some(ref ed) = slot_ui.editor {
                                    let is_open = ed.is_open();
                                    if Self::te_button(
                                        ui,
                                        if is_open { "CLOSE PLUGIN WINDOW" } else { "OPEN PLUGIN WINDOW" },
                                        is_open,
                                        TE_ORANGE,
                                    )
                                    .clicked()
                                    {
                                        if is_open {
                                            ed.close();
                                        } else {
                                            let _ = ed.open();
                                        }
                                    }
                                } else {
                                    ui.label(
                                        egui::RichText::new("NO PARAMETERS")
                                            .monospace()
                                            .size(9.5)
                                            .color(th.text_muted),
                                    );
                                }
                            });
                        } else {
                            egui::ScrollArea::vertical()
                                .id_salt(("vst_params_scroll", sel_t, edit_slot))
                                .max_height(ui.available_height().max(90.0))
                                .show(ui, |ui| {
                                    for row in matched.chunks(3) {
                                        ui.columns(3, |cols| {
                                            for (ci, &p_idx) in row.iter().enumerate() {
                                                let pr = &mut slot_ui.params[p_idx];
                                                let short_lbl: String = pr.name.chars().take(10).collect();
                                                if Self::knob_with_default(
                                                    &mut cols[ci],
                                                    &short_lbl,
                                                    &mut pr.value,
                                                    pr.default_value,
                                                    0.0,
                                                    1.0,
                                                    TE_CYAN,
                                                    enabled,
                                                    36.0,
                                                ) {
                                                    let _ = self.cmd_tx.push(TransportCmd::SetTrackVstParam {
                                                        track: sel_t,
                                                        slot: edit_slot,
                                                        param_idx: p_idx,
                                                        value: pr.value,
                                                    });
                                                }
                                            }
                                        });
                                        ui.add_space(4.0);
                                    }
                                });
                        }
                    } else {
                        close_edit = true;
                    }
                    if close_edit {
                        self.vst_edit_slot = None;
                    }
                } else {
                    // 8-Slot Hardware Plugin Module Grid (2 columns x 4 rows)
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(format!("{} AVAILABLE", self.vst_catalog.len()))
                                .monospace()
                                .size(9.0)
                                .color(th.text_muted),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if Self::te_button(ui, "FOLDER", false, TE_AMBER).clicked() {
                                open_plugins_folder();
                            }
                            if Self::te_button(ui, "SCAN", false, TE_MINT).clicked() {
                                self.vst_catalog = crate::vst_host::scan_vst_plugins();
                                self.vst_scanned = true;
                            }
                        });
                    });
                    ui.add_space(6.0);
                    let avail_h = ui.available_height().max(220.0);
                    let tile_h = ((avail_h - 18.0) / 4.0).clamp(58.0, 92.0);
                    egui::ScrollArea::vertical()
                        .id_salt(("vst_slots_scroll", sel_t))
                        .max_height(avail_h)
                        .show(ui, |ui| {
                            for row_i in 0..4 {
                                ui.columns(2, |cols| {
                                    for col_i in 0..2 {
                                        let slot_i = row_i * 2 + col_i;
                                        if slot_i >= crate::vst_host::MAX_VST_SLOTS {
                                            continue;
                                        }
                                        let mut unload_slot = false;
                                        let col_ui = &mut cols[col_i];
                                        if let Some(slot_ui) = self.track_vst_ui[sel_t][slot_i].as_mut() {
                                            let bcol = match slot_ui.format {
                                                crate::vst_host::VstFormat::Vst3 => TE_CYAN,
                                                crate::vst_host::VstFormat::Vst2 => TE_AMBER,
                                                crate::vst_host::VstFormat::Clap => TE_MINT,
                                                crate::vst_host::VstFormat::Ladspa => TE_VIOLET,
                                            };
                                            egui::Frame::new()
                                                .fill(th.surface)
                                                .stroke(Stroke::new(
                                                    1.0,
                                                    if slot_ui.enabled { bcol } else { th.panel_border },
                                                ))
                                                .corner_radius(6.0)
                                                .inner_margin(egui::Margin::symmetric(8, 6))
                                                .show(col_ui, |ui| {
                                                    ui.set_min_height((tile_h - 12.0).max(46.0));
                                                    ui.horizontal(|ui| {
                                                        ui.label(
                                                            egui::RichText::new(format!("{:02}", slot_i + 1))
                                                                .monospace()
                                                                .size(8.5)
                                                                .color(th.text_muted),
                                                        );
                                                        ui.label(
                                                            egui::RichText::new(slot_ui.format.label())
                                                                .monospace()
                                                                .size(9.0)
                                                                .color(bcol),
                                                        );
                                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                            if Self::te_button(ui, "X", false, TE_CORAL).clicked() {
                                                                unload_slot = true;
                                                            }
                                                            if Self::te_button(
                                                                ui,
                                                                if slot_ui.enabled { "ON" } else { "OFF" },
                                                                slot_ui.enabled,
                                                                TE_MINT,
                                                            )
                                                            .clicked()
                                                            {
                                                                slot_ui.enabled = !slot_ui.enabled;
                                                                let _ = self.cmd_tx.push(TransportCmd::ToggleTrackVst {
                                                                    track: sel_t,
                                                                    slot: slot_i,
                                                                });
                                                            }
                                                        });
                                                    });
                                                    ui.add_space(4.0);
                                                    let short_nm: String = slot_ui.name.chars().take(18).collect();
                                                    let name_row = ui.horizontal(|ui| {
                                                        let name_resp = ui
                                                            .add(
                                                                egui::Label::new(
                                                                    egui::RichText::new(&short_nm)
                                                                        .monospace()
                                                                        .size(10.0)
                                                                        .color(th.text_primary),
                                                                )
                                                                .sense(Sense::click()),
                                                            );
                                                        if name_resp.hovered() {
                                                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                                        }
                                                        let open_opts = name_resp.clicked();
                                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                            if let Some(ref ed) = slot_ui.editor {
                                                                let is_open = ed.is_open();
                                                                if Self::te_button(ui, "VIEW", is_open, TE_ORANGE).clicked() {
                                                                    if is_open {
                                                                        ed.close();
                                                                    } else {
                                                                        if self.telemetry.dirty {
                                                                            let _ = self.cmd_tx.push(TransportCmd::SaveRecoverySnapshot);
                                                                        }
                                                                        let _ = ed.open();
                                                                    }
                                                                }
                                                            }
                                                        });
                                                        open_opts
                                                    });
                                                    if name_row.inner {
                                                        self.vst_edit_slot = Some(slot_i);
                                                        self.vst_param_query.clear();
                                                    }
                                                });
                                        } else {
                                            // Minimal empty hardware slot tile
                                            let w = col_ui.available_width();
                                            let (rect, resp) = col_ui.allocate_exact_size(
                                                Vec2::new(w, tile_h),
                                                Sense::click(),
                                            );
                                            let fill = if resp.hovered() { th.surface } else { th.surface_alt };
                                            let border = if resp.hovered() { TE_CYAN } else { th.panel_border };
                                            let p = col_ui.painter();
                                            p.rect_filled(rect, 6.0, fill);
                                            p.rect_stroke(rect, 6.0, Stroke::new(1.0, border), egui::StrokeKind::Inside);
                                            p.text(
                                                Pos2::new(rect.left() + 8.0, rect.top() + 7.0),
                                                egui::Align2::LEFT_TOP,
                                                format!("{:02}", slot_i + 1),
                                                egui::FontId::monospace(8.5),
                                                th.text_muted,
                                            );
                                            p.text(
                                                rect.center(),
                                                egui::Align2::CENTER_CENTER,
                                                "+",
                                                egui::FontId::monospace(16.0),
                                                if resp.hovered() { TE_CYAN } else { th.text_muted },
                                            );
                                            if resp.clicked() {
                                                if !self.vst_scanned {
                                                    self.vst_catalog = crate::vst_host::scan_vst_plugins();
                                                    self.vst_scanned = true;
                                                }
                                                self.vst_search_query.clear();
                                                self.vst_picker_slot = Some(slot_i);
                                            }
                                        }
                                        if unload_slot {
                                            self.track_vst_ui[sel_t][slot_i] = None;
                                            let _ = self.cmd_tx.push(TransportCmd::UnloadTrackVst {
                                                track: sel_t,
                                                slot: slot_i,
                                            });
                                        }
                                    }
                                });
                                ui.add_space(5.0);
                            }
                        });
                }
                return;
            }

            let grid_h = ui.available_height().max(120.0);
            let row_h = (grid_h - 6.0) * 0.5;
            let knob_sz = (row_h * 0.30).clamp(22.0, 32.0);

            let fx_box = egui::Frame::new()
                .fill(th.surface)
                .stroke(Stroke::new(1.0, th.panel_border))
                .corner_radius(5.0)
                .inner_margin(egui::Margin::same(5));

            ui.columns(2, |cols| {
                cols[0].allocate_ui(Vec2::new(cols[0].available_width(), row_h), |ui| {
                    fx_box.show(ui, |ui| {
                        ui.set_min_height(row_h - 10.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("DELAY")
                                    .monospace()
                                    .size(9.5)
                                    .color(if fx.delay_enabled { TE_CYAN } else { Color32::GRAY }),
                            );
                            if Self::te_button(
                                ui,
                                if fx.delay_enabled { "ON" } else { "OFF" },
                                fx.delay_enabled,
                                TE_CYAN,
                            )
                            .clicked()
                            {
                                fx.delay_enabled = !fx.delay_enabled;
                                fx_changed = true;
                            }
                        });
                        egui::ComboBox::from_id_salt(("dly_pre", sel_t))
                            .selected_text(egui::RichText::new(d_pre.0).monospace().size(8.5))
                            .width(ui.available_width())
                            .show_ui(ui, |ui| {
                                for (idx, p_item) in DELAY_PRESETS.iter().enumerate() {
                                    if ui.selectable_label(fx.delay_preset == idx, p_item.0).clicked() {
                                        fx.delay_preset = idx;
                                        fx.delay_div = p_item.1;
                                        fx.delay_mix = p_item.2;
                                        fx.delay_fb = p_item.3;
                                        fx_changed = true;
                                    }
                                }
                            });
                        ui.horizontal_wrapped(|ui| {
                            for div in [
                                DelayDiv::Quarter,
                                DelayDiv::Eighth,
                                DelayDiv::DottedEighth,
                                DelayDiv::Sixteenth,
                                DelayDiv::ThirtySecond,
                            ] {
                                if Self::te_button(ui, div.label(), fx.delay_div == div, TE_CYAN).clicked() {
                                    fx.delay_div = div;
                                    fx_changed = true;
                                }
                            }
                        });
                        ui.columns(2, |k| {
                            if Self::knob_with_default(
                                &mut k[0],
                                "MIX",
                                &mut fx.delay_mix,
                                d_pre.2,
                                0.0,
                                1.0,
                                TE_CYAN,
                                fx.delay_enabled,
                                knob_sz,
                            ) {
                                fx_changed = true;
                            }
                            if Self::knob_with_default(
                                &mut k[1],
                                "FDBK",
                                &mut fx.delay_fb,
                                d_pre.3,
                                0.0,
                                0.88,
                                TE_CYAN,
                                fx.delay_enabled,
                                knob_sz,
                            ) {
                                fx_changed = true;
                            }
                        });
                    });
                });

                cols[1].allocate_ui(Vec2::new(cols[1].available_width(), row_h), |ui| {
                    fx_box.show(ui, |ui| {
                        ui.set_min_height(row_h - 10.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("REVERB")
                                    .monospace()
                                    .size(9.5)
                                    .color(if fx.reverb_enabled { TE_MINT } else { Color32::GRAY }),
                            );
                            if Self::te_button(
                                ui,
                                if fx.reverb_enabled { "ON" } else { "OFF" },
                                fx.reverb_enabled,
                                TE_MINT,
                            )
                            .clicked()
                            {
                                fx.reverb_enabled = !fx.reverb_enabled;
                                fx_changed = true;
                            }
                        });
                        egui::ComboBox::from_id_salt(("rev_pre", sel_t))
                            .selected_text(egui::RichText::new(r_pre.0).monospace().size(8.5))
                            .width(ui.available_width())
                            .show_ui(ui, |ui| {
                                for (idx, p_item) in REVERB_PRESETS.iter().enumerate() {
                                    if ui.selectable_label(fx.reverb_preset == idx, p_item.0).clicked() {
                                        fx.reverb_preset = idx;
                                        fx.reverb_type = p_item.1;
                                        fx.reverb_decay = p_item.2;
                                        fx.reverb_damp = p_item.3;
                                        fx.reverb_mix = p_item.4;
                                        fx_changed = true;
                                    }
                                }
                            });
                        ui.columns(3, |k| {
                            if Self::knob_with_default(
                                &mut k[0],
                                "DEC",
                                &mut fx.reverb_decay,
                                r_pre.2,
                                0.10,
                                0.97,
                                TE_MINT,
                                fx.reverb_enabled,
                                knob_sz * 0.9,
                            ) {
                                fx_changed = true;
                            }
                            if Self::knob_with_default(
                                &mut k[1],
                                "DMP",
                                &mut fx.reverb_damp,
                                r_pre.3,
                                0.0,
                                0.90,
                                TE_MINT,
                                fx.reverb_enabled,
                                knob_sz * 0.9,
                            ) {
                                fx_changed = true;
                            }
                            if Self::knob_with_default(
                                &mut k[2],
                                "MIX",
                                &mut fx.reverb_mix,
                                r_pre.4,
                                0.0,
                                1.0,
                                TE_MINT,
                                fx.reverb_enabled,
                                knob_sz * 0.9,
                            ) {
                                fx_changed = true;
                            }
                        });
                    });
                });
            });

            ui.add_space(6.0);

            ui.columns(2, |cols| {
                cols[0].allocate_ui(Vec2::new(cols[0].available_width(), row_h), |ui| {
                    fx_box.show(ui, |ui| {
                        ui.set_min_height(row_h - 10.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("CHORUS")
                                    .monospace()
                                    .size(9.5)
                                    .color(if fx.chorus_enabled { TE_AMBER } else { Color32::GRAY }),
                            );
                            if Self::te_button(
                                ui,
                                if fx.chorus_enabled { "ON" } else { "OFF" },
                                fx.chorus_enabled,
                                TE_AMBER,
                            )
                            .clicked()
                            {
                                fx.chorus_enabled = !fx.chorus_enabled;
                                fx_changed = true;
                            }
                        });
                        egui::ComboBox::from_id_salt(("chr_pre", sel_t))
                            .selected_text(egui::RichText::new(c_pre.0).monospace().size(8.5))
                            .width(ui.available_width())
                            .show_ui(ui, |ui| {
                                for (idx, p_item) in CHORUS_PRESETS.iter().enumerate() {
                                    if ui.selectable_label(fx.chorus_preset == idx, p_item.0).clicked() {
                                        fx.chorus_preset = idx;
                                        fx.chorus_rate = p_item.1;
                                        fx.chorus_depth = p_item.2;
                                        fx.chorus_mix = p_item.3;
                                        fx_changed = true;
                                    }
                                }
                            });
                        ui.columns(3, |k| {
                            if Self::knob_with_default(
                                &mut k[0],
                                "RATE",
                                &mut fx.chorus_rate,
                                c_pre.1,
                                0.1,
                                6.0,
                                TE_AMBER,
                                fx.chorus_enabled,
                                knob_sz * 0.9,
                            ) {
                                fx_changed = true;
                            }
                            if Self::knob_with_default(
                                &mut k[1],
                                "DPTH",
                                &mut fx.chorus_depth,
                                c_pre.2,
                                0.0,
                                1.0,
                                TE_AMBER,
                                fx.chorus_enabled,
                                knob_sz * 0.9,
                            ) {
                                fx_changed = true;
                            }
                            if Self::knob_with_default(
                                &mut k[2],
                                "MIX",
                                &mut fx.chorus_mix,
                                c_pre.3,
                                0.0,
                                1.0,
                                TE_AMBER,
                                fx.chorus_enabled,
                                knob_sz * 0.9,
                            ) {
                                fx_changed = true;
                            }
                        });
                    });
                });

                cols[1].allocate_ui(Vec2::new(cols[1].available_width(), row_h), |ui| {
                    fx_box.show(ui, |ui| {
                        ui.set_min_height(row_h - 10.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("MICROCHIP")
                                    .monospace()
                                    .size(9.5)
                                    .color(if fx.chip_enabled { TE_VIOLET } else { Color32::GRAY }),
                            );
                            if Self::te_button(
                                ui,
                                if fx.chip_enabled { "ON" } else { "OFF" },
                                fx.chip_enabled,
                                TE_VIOLET,
                            )
                            .clicked()
                            {
                                fx.chip_enabled = !fx.chip_enabled;
                                fx_changed = true;
                            }
                        });
                        egui::ComboBox::from_id_salt(("chp_pre", sel_t))
                            .selected_text(egui::RichText::new(h_pre.0).monospace().size(8.5))
                            .width(ui.available_width())
                            .show_ui(ui, |ui| {
                                for (idx, p_item) in CHIP_PRESETS.iter().enumerate() {
                                    if ui.selectable_label(fx.chip_preset == idx, p_item.0).clicked() {
                                        fx.chip_preset = idx;
                                        fx.chip_crush = p_item.1;
                                        fx.chip_mix = p_item.2;
                                        fx_changed = true;
                                    }
                                }
                            });
                        ui.columns(2, |k| {
                            if Self::knob_with_default(
                                &mut k[0],
                                "CRUSH",
                                &mut fx.chip_crush,
                                h_pre.1,
                                0.0,
                                1.0,
                                TE_VIOLET,
                                fx.chip_enabled,
                                knob_sz,
                            ) {
                                fx_changed = true;
                            }
                            if Self::knob_with_default(
                                &mut k[1],
                                "MIX",
                                &mut fx.chip_mix,
                                h_pre.2,
                                0.0,
                                1.0,
                                TE_VIOLET,
                                fx.chip_enabled,
                                knob_sz,
                            ) {
                                fx_changed = true;
                            }
                        });
                    });
                });
            });
        });

        if fx_changed {
            self.track_fx_ui[sel_t] = fx;
            let _ = self.cmd_tx.push(TransportCmd::SetTrackFx(sel_t, fx));
        }
    }

    pub fn draw_notes_console(&mut self, ui: &mut egui::Ui, screen_h: f32) {
        let th = self.theme();
        let (outer_rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), screen_h), Sense::hover());
        let p = ui.painter_at(outer_rect);

        p.rect_filled(outer_rect, 10.0, th.panel);
        p.rect_stroke(outer_rect, 10.0, Stroke::new(2.0, th.panel_border), egui::StrokeKind::Inside);

        let (ctrl_held, scroll_delta, pointer_pos) = ui.ctx().input(|i| {
            let mut raw_y = 0.0f32;
            for ev in &i.raw.events {
                if let egui::Event::MouseWheel { delta, .. } = ev {
                    raw_y += delta.y;
                }
            }
            let d = if raw_y.abs() > 0.01 {
                raw_y
            } else {
                i.smooth_scroll_delta.y
            };
            (i.modifiers.ctrl, d, i.pointer.latest_pos())
        });

        if ctrl_held && scroll_delta.abs() > 0.05 {
            if let Some(pos) = pointer_pos {
                if outer_rect.contains(pos) {
                    let step = (scroll_delta / 40.0).clamp(-0.25, 0.25);
                    self.notes_zoom = (self.notes_zoom + step).clamp(0.65, 2.20);
                }
            }
        }

        let top_ctrl_h = 34.0;
        let top_ctrl_r = Rect::from_min_size(
            Pos2::new(outer_rect.left() + 12.0, outer_rect.top() + 8.0),
            Vec2::new(outer_rect.width() - 24.0, top_ctrl_h),
        );

        ui.scope_builder(egui::UiBuilder::new().max_rect(top_ctrl_r), |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("NOTES")
                        .monospace()
                        .size(11.0)
                        .color(TE_AMBER),
                );
                ui.separator();
                if Self::te_button(ui, "-", false, TE_CYAN).clicked() {
                    self.notes_zoom = (self.notes_zoom - 0.15).clamp(0.65, 2.20);
                }
                ui.label(
                    egui::RichText::new(format!("{:.0}%", self.notes_zoom * 100.0))
                        .monospace()
                        .size(10.5)
                        .color(th.text_primary),
                );
                if Self::te_button(ui, "+", false, TE_CYAN).clicked() {
                    self.notes_zoom = (self.notes_zoom + 0.15).clamp(0.65, 2.20);
                }
                if Self::te_button(ui, "100%", (self.notes_zoom - 1.0).abs() < 0.01, TE_MINT).clicked() {
                    self.notes_zoom = 1.0;
                }
                if Self::te_button(ui, "CLEAR", false, TE_CORAL).clicked() {
                    self.notes_text.clear();
                }
            });
        });

        let paper_r = Rect::from_min_max(
            Pos2::new(outer_rect.left() + 14.0, outer_rect.top() + top_ctrl_h + 14.0),
            Pos2::new(outer_rect.right() - 14.0, outer_rect.bottom() - 14.0),
        );

        let (paper_bg, paper_border, margin_line_col, rule_line_col, ink_col) = match self.theme_mode {
            UiThemeMode::Dark => (
                Color32::from_rgb(20, 22, 28),
                th.panel_border,
                Color32::from_rgba_unmultiplied(195, 78, 72, 105),
                Color32::from_rgba_unmultiplied(110, 120, 142, 42),
                th.text_primary,
            ),
            UiThemeMode::Field => (
                Color32::from_rgb(50, 54, 62),
                th.panel_border,
                Color32::from_rgba_unmultiplied(232, 102, 82, 110),
                Color32::from_rgba_unmultiplied(150, 160, 180, 42),
                th.text_primary,
            ),
            UiThemeMode::Wii => (
                Color32::from_rgb(250, 252, 255),
                th.panel_border,
                Color32::from_rgba_unmultiplied(52, 190, 237, 135),
                Color32::from_rgba_unmultiplied(182, 202, 220, 75),
                Color32::from_rgb(48, 56, 66),
            ),
            UiThemeMode::Light => (
                Color32::from_rgb(245, 240, 228),
                th.panel_border,
                Color32::from_rgba_unmultiplied(195, 78, 72, 130),
                Color32::from_rgba_unmultiplied(118, 102, 76, 65),
                Color32::from_rgb(32, 28, 24),
            ),
        };

        p.rect_filled(paper_r, 6.0, paper_bg);
        p.rect_stroke(paper_r, 6.0, Stroke::new(1.5, paper_border), egui::StrokeKind::Inside);

        let font_sz = (13.0 * self.notes_zoom).clamp(9.0, 28.0);
        let base_mono_sz = ui.text_style_height(&egui::TextStyle::Monospace).max(12.0);
        let row_h = (base_mono_sz * (font_sz / 13.0)).max(12.0);
        let font_id = egui::FontId::new(font_sz, egui::FontFamily::Monospace);
        let pad_top = 12.0;
        let margin_x = paper_r.left() + (42.0 * self.notes_zoom).clamp(26.0, 72.0);

        let clip_p = p.with_clip_rect(paper_r.shrink(2.0));
        clip_p.line_segment(
            [Pos2::new(margin_x, paper_r.top() + 2.0), Pos2::new(margin_x, paper_r.bottom() - 2.0)],
            Stroke::new(1.2, margin_line_col),
        );

        let scroll_r = Rect::from_min_max(
            Pos2::new(margin_x + 8.0, paper_r.top() + pad_top),
            Pos2::new(paper_r.right() - 10.0, paper_r.bottom() - 8.0),
        );

        ui.scope_builder(egui::UiBuilder::new().max_rect(scroll_r), |ui| {
            egui::ScrollArea::both()
                .id_salt("notes_parchment_scroll")
                .scroll([true, !ctrl_held])
                .show(ui, |ui| {
                    let s_rect = ui.max_rect();
                    let sp = ui.painter_at(s_rect).with_clip_rect(s_rect);
                    let content_top = ui.cursor().top();
                    let first_line = ((s_rect.top() - content_top) / row_h).floor() as i32;
                    let total_lines = ((s_rect.height().max(screen_h) / row_h).ceil() as i32) + 8;

                    for k in 0..total_lines {
                        let idx = first_line + k;
                        let y = content_top + (idx as f32 + 0.92) * row_h;
                        if y >= s_rect.top() && y <= s_rect.bottom() {
                            sp.line_segment(
                                [Pos2::new(s_rect.left() - 8.0, y), Pos2::new(s_rect.right() + 16.0, y)],
                                Stroke::new(1.0, rule_line_col),
                            );
                        }
                    }

                    let edit_w = (s_rect.width() - 12.0).max(200.0);
                    egui::Frame::NONE.show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::multiline(&mut self.notes_text)
                                .desired_width(edit_w)
                                .desired_rows((s_rect.height() / row_h).ceil().max(6.0) as usize)
                                .font(font_id)
                                .frame(egui::Frame::NONE)
                                .text_color(ink_col),
                        );
                    });
                });
        });
    }

    pub fn draw_shortcuts_console(&mut self, ui: &mut egui::Ui, screen_h: f32) {
        let th = self.theme();
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), screen_h), Sense::hover());
        let p = ui.painter_at(rect);

        p.rect_filled(rect, 10.0, th.surface);
        p.rect_stroke(rect, 10.0, Stroke::new(1.2, th.panel_border), egui::StrokeKind::Inside);

        let card_frame = egui::Frame::new()
            .fill(th.panel)
            .stroke(Stroke::new(1.0, th.panel_border))
            .corner_radius(6.0)
            .inner_margin(egui::Margin::same(14));

        ui.scope_builder(egui::UiBuilder::new().max_rect(rect.shrink(14.0)), |ui| {
            let draw_section = |ui: &mut egui::Ui, title: &str, title_col: Color32, items: &[(&str, &str, Color32)]| {
                ui.label(
                    egui::RichText::new(title)
                        .monospace()
                        .size(11.5)
                        .color(title_col),
                );
                ui.separator();
                ui.add_space(4.0);
                for (key, desc, col) in items {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(format!("[ {} ]", key))
                                .monospace()
                                .size(10.0)
                                .color(*col),
                        );
                        ui.label(
                            egui::RichText::new(format!("- {}", desc))
                                .monospace()
                                .size(9.5)
                                .color(th.text_primary),
                        );
                    });
                    ui.add_space(2.0);
                }
            };

            ui.columns(2, |cols| {
                cols[0].allocate_ui(Vec2::new(cols[0].available_width(), cols[0].available_height()), |ui| {
                    card_frame.show(ui, |ui| {
                        ui.set_min_height(ui.available_height());
                        draw_section(
                            ui,
                            "GENERAL (TODAS LAS SECCIONES)",
                            TE_CYAN,
                            &[
                                ("SPACE", "PLAY / STOP REPRODUCCIÓN", TE_MINT),
                                ("TAB", "CAMBIAR DE PESTAÑA (2x TAB EN NOTES)", TE_CYAN),
                                ("R", "GRABAR / PARAR GRABACIÓN", TE_ORANGE),
                                ("I", "ACTIVAR / DESACTIVAR MONITOREO (MON)", TE_AMBER),
                                ("K", "ACTIVAR / DESACTIVAR METRÓNOMO (MTR)", TE_MINT),
                                ("L", "ACTIVAR / DESACTIVAR LOOP", TE_CYAN),
                                ("<  /  >", "MOVER CABEZAL 1 COMPÁS (SHIFT: 4)", TE_CYAN),
                                ("1..0 - =", "ARMAR PISTAS T01 A T10 (' / / PARA T11-T12)", TE_MINT),
                                ("CTRL + Z", "DESHACER ÚLTIMO CAMBIO (UNDO)", TE_VIOLET),
                            ],
                        );
                        ui.add_space(10.0);
                        draw_section(
                            ui,
                            "TAPE Y TRACKS (EDICIÓN)",
                            TE_AMBER,
                            &[
                                ("A", "ABRIR / CERRAR CURVAS DE AUTOMATIZACIÓN", TE_VIOLET),
                                ("S", "CORTAR CLIP SELECCIONADO EN EL CABEZAL", TE_AMBER),
                                ("V", "INVERTIR (REVERSE) CLIP SELECCIONADO", TE_VIOLET),
                                ("CTRL + C / V", "COPIAR / PEGAR CLIP EN EL CABEZAL", TE_CYAN),
                                ("CTRL + D", "DUPLICAR CLIP EN SIGUIENTE HUECO LIBRE", TE_CYAN),
                                ("DEL / BACKSPACE", "BORRAR CLIP SELECCIONADO (AUDIO O DRUMS)", TE_CORAL),
                                ("CTRL + RUEDA", "ZOOM HORIZONTAL EN LÍNEA DE TIEMPO", TE_MINT),
                                ("REGLA (ARRASTRAR)", "MARCAR RANGO DE LOOP POR COMPASES", TE_CYAN),
                                ("AUTO: 2xCLIC / R-CLIC", "CREAR O BORRAR NODOS DE AUTOMATIZACIÓN", TE_VIOLET),
                            ],
                        );
                    });
                });

                cols[1].allocate_ui(Vec2::new(cols[1].available_width(), cols[1].available_height()), |ui| {
                    card_frame.show(ui, |ui| {
                        ui.set_min_height(ui.available_height());
                        draw_section(
                            ui,
                            "SYNTH",
                            TE_ORANGE,
                            &[
                                ("A S D F G H J K L ;", "TECLAS BLANCAS DEL PIANO / SYNTH", th.text_primary),
                                ("W E   T Y U   O P", "TECLAS NEGRAS DEL PIANO / SYNTH", TE_CYAN),
                                ("Z / X", "BAJAR / SUBIR OCTAVA (OCT 2..6)", TE_AMBER),
                                ("SHIFT", "PEDAL SUSTAIN MIENTRAS SE MANTIENE", TE_MINT),
                                ("FLECHAS (OMNICHORD)", "CAMBIAR ACORDE (MAJ / MIN / 7TH)", TE_ORANGE),
                                ("SONICSTRINGS (RATÓN)", "RASGUEAR CUERDAS EN OMNICHORD", TE_AMBER),
                            ],
                        );
                        ui.add_space(10.0);
                        draw_section(
                            ui,
                            "DRUMS, RACK, TUNER, NOTES Y FILE",
                            TE_MINT,
                            &[
                                ("DRUMS (PAT A-D)", "4 BANCOS DE BATERÍA + SECUENCIADOR 16 PASOS", TE_CORAL),
                                ("DRUMS EN TRACKS", "CLIC EN PISTA PARA COLOCAR/BORRAR CLIP", TE_CORAL),
                                ("RACK (FX)", "EQ, DRIVE, CHORUS, DELAY, REVERB Y TAPE MASTER", TE_MINT),
                                ("TUNER", "PRESETS (CHROM/GTR/BASS) + CLIC EN CUERDA = LOCK", TE_MINT),
                                ("NOTES", "BLOC DE NOTAS (CTRL+RUEDA ZOOM / 2x TAB SALIR)", TE_AMBER),
                                ("FILE / SETTINGS", "GUARDAR .FIHH, IMPORTAR WAV/MP3, EXPORTAR Y BUFFER", TE_CYAN),
                            ],
                        );
                    });
                });
            });
        });
    }

    fn track_has_custom_fx_or_preset(&self, t: usize) -> bool {
        let role = self.telemetry.track_roles[t];
        let fx = self.track_fx_ui[t];
        let mut baseline = crate::types::TrackFxSettings::default();
        baseline.volume = fx.volume;
        match role {
            TrackRole::Standard => {}
            TrackRole::Midi => {}
            TrackRole::Vocal => {
                if self.selected_vocal_preset[t] != 0 {
                    return true;
                }
                VOCAL_PRESETS[0].apply_to(&mut baseline);
            }
            TrackRole::Instrument => {
                if self.selected_amp_preset[t] != 0 {
                    return true;
                }
                AMP_PRESETS[0].apply_to(&mut baseline);
                baseline.amp.enabled = true;
            }
        }
        fx.delay_enabled != baseline.delay_enabled
            || fx.reverb_enabled != baseline.reverb_enabled
            || fx.chorus_enabled != baseline.chorus_enabled
            || fx.chip_enabled != baseline.chip_enabled
            || (fx.eq_low - baseline.eq_low).abs() > 0.05
            || (fx.eq_mid - baseline.eq_mid).abs() > 0.05
            || (fx.eq_high - baseline.eq_high).abs() > 0.05
            || (fx.amp.gain - baseline.amp.gain).abs() > 0.02
            || (fx.amp.bass - baseline.amp.bass).abs() > 0.02
            || (fx.amp.mid - baseline.amp.mid).abs() > 0.02
            || (fx.amp.treble - baseline.amp.treble).abs() > 0.02
            || (fx.amp.presence - baseline.amp.presence).abs() > 0.02
            || fx.amp.amp != baseline.amp.amp
            || fx.amp.cab != baseline.amp.cab
    }

    pub fn apply_track_role_change(&mut self, t: usize, next_role: TrackRole) {
        let vol = self.track_fx_ui[t].volume;
        let mut fx = crate::types::TrackFxSettings::default();
        fx.volume = vol;
        self.selected_vocal_preset[t] = 0;
        self.selected_amp_preset[t] = 0;
        match next_role {
            TrackRole::Standard => {
                self.rack_fx_open = None;
            }
            TrackRole::Midi => {
                self.rack_fx_open = None;
                if self.telemetry.track_synth_engine[t] == crate::types::SynthEngine::Omnichord {
                    let eng = crate::types::SynthEngine::Juno106;
                    let p0 = eng.presets().first().map(|p| p.params).unwrap_or_else(|| eng.default_params());
                    let _ = self.cmd_tx.push(TransportCmd::SetTrackSynth {
                        track: t,
                        engine: eng,
                        preset_idx: 0,
                        params: p0,
                    });
                }
            }
            TrackRole::Vocal => {
                VOCAL_PRESETS[0].apply_to(&mut fx);
                self.rack_fx_open = Some(t);
            }
            TrackRole::Instrument => {
                AMP_PRESETS[0].apply_to(&mut fx);
                fx.amp.enabled = true;
                self.rack_fx_open = Some(t);
            }
        }
        self.track_fx_ui[t] = fx;
        let _ = self.cmd_tx.push(TransportCmd::SetTrackRole(t, next_role));
        let _ = self.cmd_tx.push(TransportCmd::SetTrackPresetIdx {
            track: t,
            is_amp: true,
            idx: 0,
        });
        let _ = self.cmd_tx.push(TransportCmd::SetTrackPresetIdx {
            track: t,
            is_amp: false,
            idx: 0,
        });
        let _ = self.cmd_tx.push(TransportCmd::SetTrackFx(t, fx));
    }

    pub fn draw_amp_console(&mut self, ui: &mut egui::Ui, screen_h: f32) {
        let th = self.theme();
        let track_count = self.telemetry.track_count.clamp(1, MAX_TRACKS);
        let inst_tracks: Vec<usize> = (0..track_count)
            .filter(|&t| self.telemetry.track_roles[t] == TrackRole::Instrument)
            .collect();

        if !inst_tracks.is_empty() && !inst_tracks.contains(&self.rack_selected_track) {
            self.rack_selected_track = inst_tracks[0];
        }
        let sel_t = self.rack_selected_track.min(track_count - 1);
        let _sel_col = TRACK_COLORS[sel_t % MAX_TRACKS];
        let mut fx = self.track_fx_ui[sel_t];
        let mut changed = false;
        let trk_peak = self.telemetry.track_peaks[sel_t].clamp(0.0, 1.0);

        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), screen_h), Sense::hover());
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 10.0, th.panel);
        p.rect_stroke(rect, 10.0, Stroke::new(1.2, th.panel_border), egui::StrokeKind::Inside);

        ui.scope_builder(egui::UiBuilder::new().max_rect(rect.shrink(14.0)), |ui| {
            // === TOP BAR ===
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(format!("AMP TRK {:02}", sel_t + 1))
                        .monospace()
                        .size(12.5)
                        .color(th.text_primary),
                );
                if !inst_tracks.is_empty() {
                    ui.add_space(4.0);
                    for &it in &inst_tracks {
                        let c = TRACK_COLORS[it % MAX_TRACKS];
                        if Self::te_button(ui, &format!("T{:02}", it + 1), sel_t == it, c).clicked() {
                            self.rack_selected_track = it;
                            let _ = self.cmd_tx.push(TransportCmd::SelectTrack(it));
                        }
                    }
                }

                ui.add_space(6.0);
                if Self::te_button(
                    ui,
                    if fx.amp.enabled { "ACTIVE" } else { "BYPASS" },
                    fx.amp.enabled,
                    TE_ORANGE,
                )
                .clicked()
                {
                    fx.amp.enabled = !fx.amp.enabled;
                    changed = true;
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (m_r, _) = ui.allocate_exact_size(Vec2::new(7.0, 22.0), Sense::hover());
                    Self::draw_vertical_led_meter(ui.painter(), m_r, trk_peak, 10);
                    ui.label(
                        egui::RichText::new("OUT")
                            .monospace()
                            .size(9.5)
                            .color(th.text_muted),
                    );
                });
            });

            ui.add_space(6.0);

            // === CENTRAL CALM HERO STAGE: SCOPE + PRESET HEADER + ARROWS + AMP VISUAL + RIG SPECS ===
            let oled_h = (ui.available_height() * 0.31).clamp(112.0, 160.0);
            let (oled_r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), oled_h), Sense::hover());
            let op = ui.painter_at(oled_r);
            op.rect_filled(oled_r, 10.0, th.surface);
            op.rect_stroke(oled_r, 10.0, Stroke::new(1.5, th.panel_border), egui::StrokeKind::Inside);

            let left_w = oled_r.width() * 0.27;
            let right_w = oled_r.width() * 0.27;
            let split_l = oled_r.left() + left_w;
            let split_r = oled_r.right() - right_w;

            // Subtle calm dividers
            op.line_segment(
                [Pos2::new(split_l, oled_r.top() + 14.0), Pos2::new(split_l, oled_r.bottom() - 14.0)],
                Stroke::new(1.0, Color32::from_rgba_unmultiplied(120, 130, 145, 38)),
            );
            op.line_segment(
                [Pos2::new(split_r, oled_r.top() + 14.0), Pos2::new(split_r, oled_r.bottom() - 14.0)],
                Stroke::new(1.0, Color32::from_rgba_unmultiplied(120, 130, 145, 38)),
            );

            // Left: Calm Live Signal Scope
            let wave_r = Rect::from_min_max(
                Pos2::new(oled_r.left() + 12.0, oled_r.top() + 12.0),
                Pos2::new(split_l - 12.0, oled_r.bottom() - 12.0),
            );
            let mid_y = wave_r.center().y;
            let amp_scale = wave_r.height() * 0.40;
            let time_s = ui.input(|i| i.time) as f32;
            let scope = &self.telemetry.amp_scope;
            let scope_max = scope.iter().fold(0.0f32, |m, &s| m.max(s.abs()));
            op.line_segment(
                [Pos2::new(wave_r.left(), mid_y), Pos2::new(wave_r.right(), mid_y)],
                Stroke::new(0.8, Color32::from_rgba_unmultiplied(120, 130, 145, 35)),
            );
            let pts: Vec<Pos2> = (0..64)
                .map(|idx| {
                    let t = idx as f32 / 63.0;
                    let x = wave_r.left() + t * wave_r.width();
                    let sample = if scope_max > 0.001 {
                        (scope[idx] * 1.4).clamp(-1.0, 1.0)
                    } else {
                        0.0
                    };
                    let y = (mid_y - sample * amp_scale).clamp(wave_r.top() + 6.0, wave_r.bottom() - 6.0);
                    Pos2::new(x, y)
                })
                .collect();
            op.add(Shape::line(
                pts,
                Stroke::new(
                    1.8,
                    if fx.amp.enabled { TE_ORANGE } else { Color32::from_gray(110) },
                ),
            ));
            op.text(
                Pos2::new(wave_r.left() + 2.0, wave_r.top() + 2.0),
                egui::Align2::LEFT_TOP,
                "SIGNAL",
                egui::FontId::monospace(9.0),
                th.text_muted,
            );

            // Center: Preset Name Banner above Amp + Left/Right Quick-Step Arrows + Clickable Amp Visual
            let p_idx = self.selected_amp_preset[sel_t] % AMP_PRESETS.len();
            let cur_p = &AMP_PRESETS[p_idx];
            let center_r = Rect::from_min_max(
                Pos2::new(split_l + 8.0, oled_r.top() + 6.0),
                Pos2::new(split_r - 8.0, oled_r.bottom() - 6.0),
            );
            let banner_h = 22.0;
            let banner_r = Rect::from_min_max(
                Pos2::new(center_r.left() + 30.0, center_r.top()),
                Pos2::new(center_r.right() - 30.0, center_r.top() + banner_h),
            );
            let banner_resp = ui.interact(banner_r, ui.scope_id().with(("amp_preset_banner", sel_t)), Sense::click());
            op.rect_filled(
                banner_r,
                5.0,
                if banner_resp.hovered() {
                    Color32::from_rgba_unmultiplied(104, 210, 232, 34)
                } else {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 10)
                },
            );
            op.rect_stroke(
                banner_r,
                5.0,
                Stroke::new(
                    1.0,
                    if banner_resp.hovered() {
                        TE_CYAN
                    } else {
                        Color32::from_rgba_unmultiplied(120, 132, 148, 65)
                    },
                ),
                egui::StrokeKind::Inside,
            );
            op.text(
                banner_r.center(),
                egui::Align2::CENTER_CENTER,
                format!("{}  ·  {}", cur_p.category, cur_p.name),
                egui::FontId::monospace(9.5),
                if banner_resp.hovered() { TE_CYAN } else { th.text_primary },
            );

            // Side < and > quick-preset arrows flanking the amplifier
            let arrow_w = 26.0;
            let arrow_h = (center_r.height() - banner_h - 14.0).clamp(36.0, 56.0);
            let arrow_cy = center_r.top() + banner_h + (center_r.height() - banner_h) * 0.5;
            let prev_r = Rect::from_center_size(
                Pos2::new(center_r.left() + arrow_w * 0.5, arrow_cy),
                Vec2::new(arrow_w, arrow_h),
            );
            let next_r = Rect::from_center_size(
                Pos2::new(center_r.right() - arrow_w * 0.5, arrow_cy),
                Vec2::new(arrow_w, arrow_h),
            );
            let prev_resp = ui.interact(prev_r, ui.scope_id().with(("amp_prev_preset", sel_t)), Sense::click());
            let next_resp = ui.interact(next_r, ui.scope_id().with(("amp_next_preset", sel_t)), Sense::click());
            for (ar, resp, glyph) in [(prev_r, &prev_resp, "<"), (next_r, &next_resp, ">")] {
                op.rect_filled(
                    ar,
                    5.0,
                    if resp.hovered() {
                        Color32::from_rgba_unmultiplied(245, 130, 58, 42)
                    } else {
                        Color32::from_rgba_unmultiplied(255, 255, 255, 10)
                    },
                );
                op.rect_stroke(
                    ar,
                    5.0,
                    Stroke::new(
                        1.0,
                        if resp.hovered() {
                            TE_ORANGE
                        } else {
                            Color32::from_rgba_unmultiplied(120, 132, 148, 55)
                        },
                    ),
                    egui::StrokeKind::Inside,
                );
                op.text(
                    ar.center(),
                    egui::Align2::CENTER_CENTER,
                    glyph,
                    egui::FontId::monospace(14.0),
                    if resp.hovered() { TE_ORANGE } else { th.text_primary },
                );
            }
            if prev_resp.clicked() {
                let new_idx = (p_idx + AMP_PRESETS.len() - 1) % AMP_PRESETS.len();
                self.selected_amp_preset[sel_t] = new_idx;
                let _ = self.cmd_tx.push(TransportCmd::SetTrackPresetIdx {
                    track: sel_t,
                    is_amp: true,
                    idx: new_idx as u8,
                });
                AMP_PRESETS[new_idx].apply_to(&mut fx);
                changed = true;
            }
            if next_resp.clicked() {
                let new_idx = (p_idx + 1) % AMP_PRESETS.len();
                self.selected_amp_preset[sel_t] = new_idx;
                let _ = self.cmd_tx.push(TransportCmd::SetTrackPresetIdx {
                    track: sel_t,
                    is_amp: true,
                    idx: new_idx as u8,
                });
                AMP_PRESETS[new_idx].apply_to(&mut fx);
                changed = true;
            }

            // Amplifier Rig Artwork between the arrows & below the preset banner
            let amp_art_r = Rect::from_min_max(
                Pos2::new(prev_r.right() + 6.0, banner_r.bottom() + 4.0),
                Pos2::new(next_r.left() - 6.0, center_r.bottom()),
            );
            let amp_click = ui.interact(amp_art_r, ui.scope_id().with("amp_hero_stage"), Sense::click());
            Self::draw_amp_rig_graphic(&op, amp_art_r, fx.amp.amp, fx.amp.cab, fx.amp.enabled, trk_peak, time_s);
            if amp_click.hovered() {
                op.rect_stroke(
                    amp_art_r.shrink(1.0),
                    6.0,
                    Stroke::new(1.0, Color32::from_rgba_unmultiplied(104, 210, 232, 95)),
                    egui::StrokeKind::Inside,
                );
            }
            if amp_click.clicked() || banner_resp.clicked() {
                self.custom_amp_presets = crate::presets::CustomAmpPreset::load_all();
                self.amp_carousel_cat = None;
                self.amp_carousel_idx = self.selected_amp_preset[sel_t] % AMP_PRESETS.len();
                self.amp_carousel_drag_px = 0.0;
                self.show_amp_presets_modal = true;
            }

            // Right: Calm Rig Specs & Active Pedals Summary
            let info_r = Rect::from_min_max(
                Pos2::new(split_r + 12.0, oled_r.top() + 12.0),
                Pos2::new(oled_r.right() - 12.0, oled_r.bottom() - 12.0),
            );
            op.text(
                Pos2::new(info_r.left(), info_r.top() + 2.0),
                egui::Align2::LEFT_TOP,
                "RIG SPECS",
                egui::FontId::monospace(9.0),
                th.text_muted,
            );
            op.text(
                Pos2::new(info_r.left(), info_r.top() + 20.0),
                egui::Align2::LEFT_TOP,
                fx.amp.amp.label(),
                egui::FontId::monospace(11.5),
                if fx.amp.enabled { TE_ORANGE } else { th.text_muted },
            );
            op.text(
                Pos2::new(info_r.left(), info_r.top() + 38.0),
                egui::Align2::LEFT_TOP,
                format!("CAB · {}", fx.amp.cab.label()),
                egui::FontId::monospace(9.5),
                if fx.amp.enabled { TE_CYAN } else { th.text_muted },
            );
            let mut active_fx: Vec<String> = Vec::new();
            if fx.amp.tuner_mute { active_fx.push("MUTED".to_string()); }
            if fx.amp.pedals.pitch_on {
                active_fx.push(format!("PITCH({})", PedalSlot::pitch_tuning_short(fx.amp.pedals.pitch_shift)));
            }
            if fx.amp.pedals.comp_on { active_fx.push("COMP".to_string()); }
            if fx.amp.pedals.klon_on { active_fx.push("KLON".to_string()); }
            if fx.amp.pedals.od_on { active_fx.push("TS-9".to_string()); }
            if fx.amp.pedals.rat_on { active_fx.push("RAT".to_string()); }
            if fx.amp.pedals.dist_on { active_fx.push("DS-1".to_string()); }
            if fx.amp.pedals.fuzz_on { active_fx.push("MUFF".to_string()); }
            if fx.amp.pedals.ff_on { active_fx.push("FUZZF".to_string()); }
            if fx.amp.pedals.phaser_on { active_fx.push("PH-90".to_string()); }
            if fx.amp.pedals.flanger_on { active_fx.push("BF-2".to_string()); }
            if fx.amp.pedals.chorus_on { active_fx.push("CLONE".to_string()); }
            if fx.amp.pedals.trem_on { active_fx.push("TREM".to_string()); }
            if fx.amp.pedals.delay_on { active_fx.push("ECHO".to_string()); }
            if fx.amp.pedals.surfy_on { active_fx.push("SURFY".to_string()); }
            if fx.amp.pedals.reverb_on { active_fx.push("VERB".to_string()); }
            let fx_str = if active_fx.is_empty() {
                "DRY AMP RIG".to_string()
            } else {
                active_fx.join(" · ")
            };
            op.text(
                Pos2::new(info_r.left(), info_r.bottom() - 18.0),
                egui::Align2::LEFT_BOTTOM,
                fx_str,
                egui::FontId::monospace(8.5),
                if fx.amp.tuner_mute { TE_CORAL } else { TE_MINT },
            );

            ui.add_space(6.0);

            // === HARDWARE ENCODER DECK + INTEGRATED FX PEDALBOARD ===
            let deck_h = ui.available_height().max(150.0);
            let (deck_r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), deck_h), Sense::hover());
            let dp = ui.painter_at(deck_r);
            dp.rect_filled(deck_r, 8.0, th.surface_alt);
            dp.rect_stroke(deck_r, 8.0, Stroke::new(1.2, th.panel_border), egui::StrokeKind::Inside);

            ui.scope_builder(egui::UiBuilder::new().max_rect(deck_r.shrink(8.0)), |ui| {
                let knob_sz = (ui.available_height() * 0.12).clamp(20.0, 28.0);
                ui.columns(6, |k| {
                    if Self::knob_with_default(&mut k[0], "GAIN", &mut fx.amp.gain, 0.30, 0.0, 1.0, TE_ORANGE, fx.amp.enabled, knob_sz) {
                        changed = true;
                    }
                    if Self::knob_with_default(&mut k[1], "BASS", &mut fx.amp.bass, 0.50, 0.0, 1.0, TE_CYAN, fx.amp.enabled, knob_sz) {
                        changed = true;
                    }
                    if Self::knob_with_default(&mut k[2], "MID", &mut fx.amp.mid, 0.50, 0.0, 1.0, TE_AMBER, fx.amp.enabled, knob_sz) {
                        changed = true;
                    }
                    if Self::knob_with_default(&mut k[3], "TREBLE", &mut fx.amp.treble, 0.55, 0.0, 1.0, TE_MINT, fx.amp.enabled, knob_sz) {
                        changed = true;
                    }
                    if Self::knob_with_default(&mut k[4], "PRES", &mut fx.amp.presence, 0.45, 0.0, 1.0, TE_VIOLET, fx.amp.enabled, knob_sz) {
                        changed = true;
                    }
                    if Self::knob_with_default(&mut k[5], "MASTER", &mut fx.amp.master, 0.85, 0.0, 1.5, TE_CORAL, fx.amp.enabled, knob_sz) {
                        changed = true;
                    }
                });

                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("AMP").monospace().size(9.5).color(TE_ORANGE));
                    egui::ComboBox::from_id_salt(("amp_model_combo", sel_t))
                        .selected_text(egui::RichText::new(fx.amp.amp.label()).monospace().size(9.5))
                        .width((ui.available_width() * 0.16).clamp(110.0, 155.0))
                        .show_ui(ui, |ui| {
                            for am in AmpModel::ALL {
                                if ui.selectable_label(fx.amp.amp == am, am.label()).clicked() {
                                    fx.amp.amp = am;
                                    fx.amp.enabled = am != AmpModel::Bypass;
                                    changed = true;
                                }
                            }
                        });

                    ui.add_space(6.0);
                    ui.label(egui::RichText::new("CAB").monospace().size(9.5).color(TE_CYAN));
                    egui::ComboBox::from_id_salt(("cab_model_combo", sel_t))
                        .selected_text(egui::RichText::new(fx.amp.cab.label()).monospace().size(9.5))
                        .width((ui.available_width() * 0.16).clamp(110.0, 155.0))
                        .show_ui(ui, |ui| {
                            for cm in CabModel::ALL {
                                if ui.selectable_label(fx.amp.cab == cm, cm.label()).clicked() {
                                    fx.amp.cab = cm;
                                    changed = true;
                                }
                            }
                        });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let any_pedal = fx.amp.pedals.chain_len > 1;
                        if Self::te_button(ui, "CLEAR", false, if any_pedal { TE_CORAL } else { Color32::GRAY }).clicked()
                            && any_pedal
                        {
                            fx.amp.pedals.clear_to_empty_custom();
                            changed = true;
                        }
                        ui.add_space(4.0);
                        if Self::te_button(ui, "SAVE CUSTOM", false, TE_AMBER).clicked() {
                            self.custom_amp_name = format!("CUSTOM {}", self.custom_amp_presets.len() + 1);
                            self.show_save_custom_amp = true;
                        }
                        ui.add_space(4.0);
                        if Self::te_button(ui, "CUSTOM RIG", false, TE_MINT).clicked() {
                            fx.amp.enabled = true;
                            fx.amp.amp = AmpModel::TwinClean;
                            fx.amp.cab = CabModel::Cab2x12Twin;
                            fx.amp.gain = 0.28;
                            fx.amp.bass = 0.50;
                            fx.amp.mid = 0.50;
                            fx.amp.treble = 0.58;
                            fx.amp.presence = 0.50;
                            fx.amp.master = 0.88;
                            fx.amp.pedals.clear_to_empty_custom();
                            changed = true;
                            self.set_banner("CUSTOM RIG");
                        }
                        ui.add_space(4.0);
                        if Self::te_button(ui, "+ ADD PEDAL", true, TE_CYAN).clicked() {
                            self.show_add_pedal_modal = true;
                        }
                    });
                });

                ui.add_space(4.0);

                // Dedicated Guitar Stompbox Pedalboard (Independent from Rack FX + Reorderable Daisy Chain!)
                let pedal_h = (ui.available_height() - 4.0).clamp(112.0, 152.0);
                let pb_knob = (pedal_h * 0.18).clamp(17.0, 23.0);
                let board_bg = match self.theme_mode {
                    UiThemeMode::Dark => Color32::from_rgb(14, 16, 20),
                    UiThemeMode::Field => Color32::from_rgb(42, 46, 54),
                    UiThemeMode::Wii => Color32::from_rgb(42, 52, 64),
                    UiThemeMode::Light => Color32::from_rgb(34, 37, 44),
                };
                egui::Frame::new()
                    .fill(board_bg)
                    .stroke(Stroke::new(1.0, th.panel_border))
                    .corner_radius(7.0)
                    .inner_margin(egui::Margin::symmetric(8, 6))
                    .show(ui, |ui| {
                        // Live smoothed pitch detection for the Mini Stompbox Tuner (skip when silent)
                        let (raw_tuner_freq, raw_tuner_midi) = if self.telemetry.input_peak > 0.002 {
                            Self::analyze_tuner_buffer(&self.telemetry.tuner_samples, self.sample_rate)
                        } else {
                            (0.0, 0.0)
                        };
                        if raw_tuner_midi > 0.0 && raw_tuner_freq > 20.0 {
                            self.tuner_hold_frames = 12;
                            let smoothed = match self.tuner_smoothed_midi {
                                Some(prev) if (raw_tuner_midi - prev).abs() < 1.2 => {
                                    prev * 0.75 + raw_tuner_midi * 0.25
                                }
                                _ => raw_tuner_midi,
                            };
                            self.tuner_smoothed_midi = Some(smoothed);
                        } else if self.tuner_hold_frames > 0 {
                            self.tuner_hold_frames -= 1;
                        } else {
                            self.tuner_smoothed_midi = None;
                        }
                        let tuner_midi = self.tuner_smoothed_midi;

                        // Sleek, unobtrusive 1/4" daisy-chain patch cable between adjacent pedals
                        let draw_patch_cable = |ui: &mut egui::Ui, h: f32, active_flow: bool| {
                            let (cr, _) = ui.allocate_exact_size(Vec2::new(11.0, h), Sense::hover());
                            let cp = ui.painter_at(cr);
                            let jack_y = cr.top() + h * 0.45;
                            // Slim low-profile pancake 1/4" plug collars
                            let plug_col = Color32::from_rgb(154, 160, 172);
                            cp.rect_filled(
                                Rect::from_center_size(Pos2::new(cr.left() + 1.4, jack_y), Vec2::new(2.8, 7.5)),
                                1.0,
                                plug_col,
                            );
                            cp.rect_filled(
                                Rect::from_center_size(Pos2::new(cr.right() - 1.4, jack_y), Vec2::new(2.8, 7.5)),
                                1.0,
                                plug_col,
                            );
                            // Smooth thin curved patch cord
                            let x0 = cr.left() + 2.4;
                            let x1 = cr.right() - 2.4;
                            let cx = cr.center().x;
                            let pts = [
                                Pos2::new(x0, jack_y),
                                Pos2::new(egui::lerp(x0..=cx, 0.5), jack_y + 2.4),
                                Pos2::new(cx, jack_y + 3.4),
                                Pos2::new(egui::lerp(cx..=x1, 0.5), jack_y + 2.4),
                                Pos2::new(x1, jack_y),
                            ];
                            let outer = Color32::from_rgba_unmultiplied(10, 12, 16, 210);
                            let core = if active_flow {
                                Color32::from_rgb(72, 78, 90)
                            } else {
                                Color32::from_rgb(42, 46, 54)
                            };
                            cp.add(Shape::line(pts.to_vec(), Stroke::new(2.6, outer)));
                            cp.add(Shape::line(pts.to_vec(), Stroke::new(1.3, core)));
                        };

                        // Pedal visual styles:
                        // 0 = MXR/Boutique Chrome, 1 = Boss Rubber Treadle, 2 = Ibanez TS-9 Stepped,
                        // 3 = EHX Big Muff Stripe, 4 = SurfyBear Wide Spring Tank, 5 = Fuzz Face Round,
                        // 6 = Roland RE-201 Tape Echo Window, 7 = ProCo RAT Matte Black
                        let mut swap_req: Option<(usize, usize)> = None;
                        let mut remove_req: Option<usize> = None;
                        let mut drag_start_slot: Option<usize> = None;
                        let mut slot_rects: Vec<(usize, Rect)> = Vec::with_capacity(PedalSlot::MAX_SLOTS);
                        let dragging_now = self.dragging_pedal_slot;
                        let active_len = fx.amp.pedals.chain_len.clamp(1, PedalSlot::MAX_SLOTS);
                        let draw_stompbox = |ui: &mut egui::Ui,
                                             slot_pos: usize,
                                             pw: f32,
                                             id_tag: &str,
                                             title: &str,
                                             subtitle: &str,
                                             body_col: Color32,
                                             accent_col: Color32,
                                             light_body: bool,
                                             style: u8,
                                             on: &mut bool,
                                             k1_lbl: &str,
                                             k1_val: &mut f32,
                                             k1_def: f32,
                                             k2_lbl: &str,
                                             k2_val: &mut f32,
                                             k2_def: f32,
                                             k3_lbl: &str,
                                             k3_val: &mut f32,
                                             k3_def: f32,
                                             out_changed: &mut bool,
                                             out_swap: &mut Option<(usize, usize)>,
                                             out_remove: &mut Option<usize>,
                                             out_drag_start: &mut Option<usize>,
                                             out_rects: &mut Vec<(usize, Rect)>| {
                            let ph = (pedal_h - 14.0).max(98.0);
                            let (rect, _) = ui.allocate_exact_size(Vec2::new(pw, ph), Sense::hover());
                            out_rects.push((slot_pos, rect));
                            let p = ui.painter_at(rect);

                            // Drag-and-drop handle across the pedal nameplate/header band
                            let drag_r = Rect::from_min_max(
                                Pos2::new(rect.left() + 6.0, rect.top() + 16.0),
                                Pos2::new(rect.right() - 6.0, rect.top() + 38.0),
                            );
                            let drag_resp = ui.interact(
                                drag_r,
                                ui.scope_id().with(("pb_drag", id_tag, slot_pos, sel_t)),
                                Sense::drag(),
                            );
                            if drag_resp.drag_started() {
                                *out_drag_start = Some(slot_pos);
                            }
                            if drag_resp.hovered() && dragging_now.is_none() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                            }
                            let is_being_dragged = dragging_now == Some(slot_pos);

                            let fill_col = if *on {
                                body_col
                            } else {
                                Color32::from_rgb(
                                    (body_col.r() as f32 * 0.48 + 18.0) as u8,
                                    (body_col.g() as f32 * 0.48 + 18.0) as u8,
                                    (body_col.b() as f32 * 0.48 + 20.0) as u8,
                                )
                            };
                            let border_col = if *on {
                                accent_col
                            } else {
                                Color32::from_rgb(54, 58, 66)
                            };
                            let text_col = if light_body && *on {
                                Color32::from_rgb(22, 24, 30)
                            } else if light_body {
                                Color32::from_rgb(214, 218, 226)
                            } else {
                                Color32::from_rgb(246, 247, 250)
                            };

            let rounding = if style == 5 { 26.0 } else { 7.0 };
            // Ground drop shadow + side 1/4" chrome jack ferrules
            p.rect_filled(rect.translate(Vec2::new(0.0, 2.5)), rounding + 1.0, Color32::from_rgba_unmultiplied(0, 0, 0, 110));
            let jack_y = rect.center().y - 4.0;
            for jx in [rect.left() - 2.0, rect.right() - 1.5] {
                p.rect_filled(
                    Rect::from_min_size(Pos2::new(jx, jack_y - 5.0), Vec2::new(3.5, 10.0)),
                    1.0,
                    Color32::from_rgb(176, 182, 194),
                );
            }
            p.rect_filled(rect, rounding, fill_col);
            // Subtle metallic top sheen
            p.rect_filled(
                Rect::from_min_max(rect.min, Pos2::new(rect.right(), rect.top() + 18.0)),
                rounding,
                Color32::from_rgba_unmultiplied(255, 255, 255, if *on { 28 } else { 12 }),
            );
            // Style-specific authentic hardware details
            if style == 1 {
                // Boss recessed knob bay divider line
                p.line_segment(
                    [Pos2::new(rect.left() + 5.0, rect.top() + 38.0), Pos2::new(rect.right() - 5.0, rect.top() + 38.0)],
                    Stroke::new(1.0, Color32::from_rgba_unmultiplied(0, 0, 0, 95)),
                );
            } else if style == 3 {
                // EHX Big Muff crimson graphic band + vintage black pinstripe
                let band = Rect::from_min_max(
                    Pos2::new(rect.left() + 3.0, rect.top() + 17.0),
                    Pos2::new(rect.right() - 3.0, rect.top() + 32.0),
                );
                p.rect_filled(band, 2.0, Color32::from_rgba_unmultiplied(196, 32, 46, if *on { 230 } else { 115 }));
                p.line_segment(
                    [Pos2::new(band.left() + 2.0, band.bottom() + 1.5), Pos2::new(band.right() - 2.0, band.bottom() + 1.5)],
                    Stroke::new(1.0, Color32::from_rgba_unmultiplied(20, 22, 26, 160)),
                );
            } else if style == 4 {
                // SurfyBear Metal Spring Reverb: vintage dark grill strip + spring coils
                let strip = Rect::from_min_max(
                    Pos2::new(rect.left() + 5.0, rect.top() + 17.0),
                    Pos2::new(rect.right() - 5.0, rect.top() + 36.0),
                );
                p.rect_filled(strip, 3.0, Color32::from_rgba_unmultiplied(20, 26, 32, 190));
                p.rect_stroke(strip, 3.0, Stroke::new(0.8, Color32::from_rgba_unmultiplied(246, 234, 192, 95)), egui::StrokeKind::Inside);
                for s_i in 0..3 {
                    let sy = strip.top() + 4.5 + s_i as f32 * 5.0;
                    p.line_segment(
                        [Pos2::new(strip.left() + 7.0, sy), Pos2::new(strip.right() - 7.0, sy)],
                        Stroke::new(0.8, Color32::from_rgba_unmultiplied(140, 232, 214, 65)),
                    );
                }
            } else if style == 5 {
                // Dallas Arbiter Fuzz Face: iconic curved black smiley grip inlay
                let smile = Rect::from_min_max(
                    Pos2::new(rect.left() + 14.0, rect.bottom() - 27.0),
                    Pos2::new(rect.right() - 14.0, rect.bottom() - 4.0),
                );
                p.rect_filled(smile, 8.0, Color32::from_rgba_unmultiplied(16, 18, 22, 135));
            } else if style == 6 {
                // Roland RE-201 Space Echo: dark green tape window + 2 mini tape reels
                let win = Rect::from_min_max(
                    Pos2::new(rect.left() + 8.0, rect.top() + 17.0),
                    Pos2::new(rect.right() - 8.0, rect.top() + 35.0),
                );
                p.rect_filled(win, 2.5, Color32::from_rgb(12, 22, 16));
                p.rect_stroke(win, 2.5, Stroke::new(0.9, Color32::from_rgb(68, 178, 102)), egui::StrokeKind::Inside);
                for ox in [win.left() + 14.0, win.right() - 14.0] {
                    p.circle_stroke(Pos2::new(ox, win.center().y), 5.0, Stroke::new(0.9, Color32::from_rgba_unmultiplied(112, 232, 156, 140)));
                    p.circle_filled(Pos2::new(ox, win.center().y), 1.5, Color32::from_rgb(112, 232, 156));
                }
            } else if style == 7 {
                // ProCo RAT 2: white industrial outline box around RAT logo
                let box_r = Rect::from_min_max(
                    Pos2::new(rect.left() + 14.0, rect.top() + 17.0),
                    Pos2::new(rect.right() - 14.0, rect.top() + 33.0),
                );
                p.rect_stroke(box_r, 1.5, Stroke::new(1.1, Color32::from_rgba_unmultiplied(242, 244, 248, if *on { 230 } else { 105 })), egui::StrokeKind::Inside);
            } else if id_tag == "klon" {
                // Klon Centaur oxblood pinstripe accent
                p.line_segment(
                    [Pos2::new(rect.left() + 10.0, rect.top() + 36.5), Pos2::new(rect.right() - 10.0, rect.top() + 36.5)],
                    Stroke::new(1.4, Color32::from_rgba_unmultiplied(112, 24, 34, if *on { 210 } else { 95 })),
                );
            }
                            p.rect_stroke(
                                rect,
                                rounding,
                                Stroke::new(
                                    if is_being_dragged { 2.2 } else if *on { 1.6 } else { 1.0 },
                                    if is_being_dragged { TE_CYAN } else { border_col },
                                ),
                                egui::StrokeKind::Inside,
                            );

                            // 4 corner metallic enclosure screws
                            for (sx, sy) in [
                                (rect.left() + 5.0, rect.top() + 5.0),
                                (rect.right() - 5.0, rect.top() + 5.0),
                                (rect.left() + 5.0, rect.bottom() - 5.0),
                                (rect.right() - 5.0, rect.bottom() - 5.0),
                            ] {
                                p.circle_filled(Pos2::new(sx, sy), 1.5, Color32::from_rgba_unmultiplied(210, 216, 226, 130));
                            }

                            // Top-left `<` / `>` daisy-chain reorder controls + top-right `X` remove button
                            if slot_pos > 0 {
                                let lr = Rect::from_min_size(Pos2::new(rect.left() + 8.0, rect.top() + 2.5), Vec2::new(14.0, 13.0));
                                let lresp = ui.interact(lr, ui.scope_id().with(("pb_mv_l", id_tag, slot_pos, sel_t)), Sense::click());
                                if lresp.hovered() {
                                    p.rect_filled(lr, 3.0, Color32::from_rgba_unmultiplied(0, 0, 0, 120));
                                }
                                p.text(
                                    lr.center(),
                                    egui::Align2::CENTER_CENTER,
                                    "<",
                                    egui::FontId::monospace(9.5),
                                    if lresp.hovered() { TE_CYAN } else { Color32::from_rgba_unmultiplied(240, 244, 250, 175) },
                                );
                                if lresp.clicked() {
                                    *out_swap = Some((slot_pos, slot_pos - 1));
                                }
                            }
                            if slot_pos + 1 < active_len {
                                let rr = Rect::from_min_size(Pos2::new(rect.left() + 23.0, rect.top() + 2.5), Vec2::new(14.0, 13.0));
                                let rresp = ui.interact(rr, ui.scope_id().with(("pb_mv_r", id_tag, slot_pos, sel_t)), Sense::click());
                                if rresp.hovered() {
                                    p.rect_filled(rr, 3.0, Color32::from_rgba_unmultiplied(0, 0, 0, 120));
                                }
                                p.text(
                                    rr.center(),
                                    egui::Align2::CENTER_CENTER,
                                    ">",
                                    egui::FontId::monospace(9.5),
                                    if rresp.hovered() { TE_CYAN } else { Color32::from_rgba_unmultiplied(240, 244, 250, 175) },
                                );
                                if rresp.clicked() {
                                    *out_swap = Some((slot_pos, slot_pos + 1));
                                }
                            }
                            // Remove pedal button (`x`)
                            {
                                let xr = Rect::from_min_size(Pos2::new(rect.right() - 22.0, rect.top() + 2.5), Vec2::new(14.0, 13.0));
                                let xresp = ui.interact(xr, ui.scope_id().with(("pb_rm", id_tag, slot_pos, sel_t)), Sense::click());
                                if xresp.hovered() {
                                    p.rect_filled(xr, 3.0, Color32::from_rgba_unmultiplied(180, 32, 32, 190));
                                }
                                p.text(
                                    xr.center(),
                                    egui::Align2::CENTER_CENTER,
                                    "x",
                                    egui::FontId::monospace(9.0),
                                    if xresp.hovered() { Color32::WHITE } else { Color32::from_rgba_unmultiplied(240, 244, 250, 155) },
                                );
                                if xresp.clicked() {
                                    *out_remove = Some(slot_pos);
                                }
                            }

                            // Top jewel LED + glow
                            let led_pos = Pos2::new(rect.center().x, rect.top() + 9.5);
                            if *on {
                                p.circle_filled(led_pos, 7.5, Color32::from_rgba_unmultiplied(255, 68, 52, 72));
                                p.circle_filled(led_pos, 3.4, Color32::from_rgb(255, 76, 56));
                                p.circle_filled(led_pos + Vec2::new(-0.9, -0.9), 1.1, Color32::from_rgb(255, 228, 210));
                            } else {
                                p.circle_filled(led_pos, 3.0, Color32::from_rgb(42, 24, 24));
                                p.circle_stroke(led_pos, 3.0, Stroke::new(0.8, Color32::from_rgb(20, 22, 26)));
                            }

                            // Pedal model title & subtitle (or OLED Guitar Tuning Selector for style == 8 DROP PITCH)
                            p.text(
                                Pos2::new(rect.center().x, if style == 8 { rect.top() + 21.5 } else { rect.top() + 23.5 }),
                                egui::Align2::CENTER_CENTER,
                                title,
                                egui::FontId::monospace(9.5),
                                if style == 3 { Color32::WHITE } else { text_col },
                            );
                            if style == 8 {
                                // Dark OLED Guitar Tuning Bar: `-` [ B STD (-5) ▾ ] `+`
                                let bar_r = Rect::from_min_max(
                                    Pos2::new(rect.left() + 6.0, rect.top() + 29.0),
                                    Pos2::new(rect.right() - 6.0, rect.top() + 47.0),
                                );
                                p.rect_filled(bar_r, 3.5, Color32::from_rgb(14, 15, 19));
                                p.rect_stroke(
                                    bar_r,
                                    3.5,
                                    Stroke::new(1.0, if *on { Color32::from_rgb(255, 108, 108) } else { Color32::from_rgb(64, 52, 56) }),
                                    egui::StrokeKind::Inside,
                                );
                                let dn_r = Rect::from_min_max(bar_r.left_top(), Pos2::new(bar_r.left() + 18.0, bar_r.bottom()));
                                let up_r = Rect::from_min_max(Pos2::new(bar_r.right() - 18.0, bar_r.top()), bar_r.right_bottom());
                                let dn_resp = ui.interact(dn_r, ui.scope_id().with(("pitch_dn", sel_t)), Sense::click());
                                let up_resp = ui.interact(up_r, ui.scope_id().with(("pitch_up", sel_t)), Sense::click());
                                if dn_resp.hovered() {
                                    p.rect_filled(dn_r.shrink(1.0), 2.5, Color32::from_rgb(56, 26, 30));
                                }
                                if up_resp.hovered() {
                                    p.rect_filled(up_r.shrink(1.0), 2.5, Color32::from_rgb(56, 26, 30));
                                }
                                p.text(dn_r.center(), egui::Align2::CENTER_CENTER, "-", egui::FontId::monospace(11.0), Color32::WHITE);
                                p.text(up_r.center(), egui::Align2::CENTER_CENTER, "+", egui::FontId::monospace(11.0), Color32::WHITE);
                                let cur_st = PedalSlot::pitch_semitones(*k1_val);
                                if dn_resp.clicked() && cur_st > -12 {
                                    *k1_val = PedalSlot::pitch_norm_for_semitones(cur_st - 1);
                                    *out_changed = true;
                                }
                                if up_resp.clicked() && cur_st < 12 {
                                    *k1_val = PedalSlot::pitch_norm_for_semitones(cur_st + 1);
                                    *out_changed = true;
                                }
                                let mid_r = Rect::from_min_max(
                                    Pos2::new(dn_r.right() + 1.0, bar_r.top() + 1.0),
                                    Pos2::new(up_r.left() - 1.0, bar_r.bottom() - 1.0),
                                );
                                ui.scope_builder(egui::UiBuilder::new().max_rect(mid_r), |ui| {
                                    ui.visuals_mut().widgets.inactive.bg_fill = Color32::TRANSPARENT;
                                    ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
                                    ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::NONE;
                                    ui.visuals_mut().widgets.hovered.bg_fill = Color32::from_rgb(38, 22, 26);
                                    egui::ComboBox::from_id_salt(("pitch_tuning_combo", sel_t))
                                        .width(mid_r.width())
                                        .selected_text(
                                            egui::RichText::new(PedalSlot::pitch_tuning_short(*k1_val))
                                                .monospace()
                                                .size(9.0)
                                                .color(if *on { Color32::from_rgb(255, 198, 120) } else { Color32::from_gray(145) }),
                                        )
                                        .show_ui(ui, |ui| {
                                            for &(st, lbl) in &PedalSlot::PITCH_QUICK_TUNINGS {
                                                if ui.selectable_label(cur_st == st, egui::RichText::new(lbl).monospace().size(10.0)).clicked() {
                                                    *k1_val = PedalSlot::pitch_norm_for_semitones(st);
                                                    *out_changed = true;
                                                }
                                            }
                                        });
                                });
                            } else {
                                p.text(
                                    Pos2::new(rect.center().x, rect.top() + 34.5),
                                    egui::Align2::CENTER_CENTER,
                                    subtitle,
                                    egui::FontId::monospace(7.2),
                                    if light_body && *on {
                                        Color32::from_rgb(64, 68, 78)
                                    } else {
                                        Color32::from_rgba_unmultiplied(235, 238, 245, 175)
                                    },
                                );
                            }

                            // 3 Authentic Hardware Knobs area
                            let knobs_r = Rect::from_min_max(
                                Pos2::new(rect.left() + 4.0, if style == 8 { rect.top() + 49.0 } else { rect.top() + 39.0 }),
                                Pos2::new(rect.right() - 4.0, rect.bottom() - 29.0),
                            );
                            ui.scope_builder(egui::UiBuilder::new().max_rect(knobs_r), |ui| {
                                ui.columns(3, |k| {
                                    if Self::knob_with_default(&mut k[0], k1_lbl, k1_val, k1_def, 0.0, 1.0, accent_col, *on, pb_knob) {
                                        *out_changed = true;
                                    }
                                    if Self::knob_with_default(&mut k[1], k2_lbl, k2_val, k2_def, 0.0, 1.0, accent_col, *on, pb_knob) {
                                        *out_changed = true;
                                    }
                                    if Self::knob_with_default(&mut k[2], k3_lbl, k3_val, k3_def, 0.0, 1.0, accent_col, *on, pb_knob) {
                                        *out_changed = true;
                                    }
                                });
                            });

                            // Bottom brand-authentic footswitch
                            let sw_r = Rect::from_min_max(
                                Pos2::new(rect.left() + 10.0, rect.bottom() - 25.0),
                                Pos2::new(rect.right() - 10.0, rect.bottom() - 5.0),
                            );
                            let sw_resp = ui.interact(
                                sw_r,
                                ui.scope_id().with(("pb_sw", id_tag, sel_t)),
                                Sense::click(),
                            );
                            if style == 1 {
                                // Classic Boss black rubber treadle pad with horizontal grip ribs
                                let pad_bg = if sw_resp.hovered() {
                                    Color32::from_rgb(44, 46, 52)
                                } else {
                                    Color32::from_rgb(24, 26, 30)
                                };
                                p.rect_filled(sw_r, 3.5, pad_bg);
                                p.rect_stroke(
                                    sw_r,
                                    3.5,
                                    Stroke::new(1.0, if *on { accent_col } else { Color32::from_rgb(76, 80, 88) }),
                                    egui::StrokeKind::Inside,
                                );
                                for rib in 0..3 {
                                    let ry = sw_r.top() + 5.0 + rib as f32 * 5.0;
                                    p.line_segment(
                                        [Pos2::new(sw_r.left() + 6.0, ry), Pos2::new(sw_r.left() + 26.0, ry)],
                                        Stroke::new(1.2, Color32::from_rgb(58, 62, 70)),
                                    );
                                }
                                p.text(
                                    Pos2::new(sw_r.right() - 18.0, sw_r.center().y),
                                    egui::Align2::CENTER_CENTER,
                                    if *on { "ON" } else { "BYP" },
                                    egui::FontId::monospace(8.5),
                                    if *on { accent_col } else { Color32::from_gray(155) },
                                );
                            } else if style == 2 {
                                // Ibanez TS-9 stepped square stomp plate
                                p.rect_filled(
                                    sw_r,
                                    2.5,
                                    if sw_resp.hovered() {
                                        Color32::from_rgb(48, 52, 56)
                                    } else {
                                        Color32::from_rgb(28, 32, 34)
                                    },
                                );
                                p.rect_stroke(
                                    sw_r,
                                    2.5,
                                    Stroke::new(1.1, if *on { accent_col } else { Color32::from_rgb(74, 82, 78) }),
                                    egui::StrokeKind::Inside,
                                );
                                let sq = Rect::from_center_size(Pos2::new(sw_r.left() + 15.0, sw_r.center().y), Vec2::new(14.0, 12.0));
                                p.rect_filled(sq, 2.0, Color32::from_rgb(54, 58, 62));
                                p.rect_stroke(sq, 2.0, Stroke::new(0.8, Color32::from_rgb(108, 118, 114)), egui::StrokeKind::Inside);
                                p.text(
                                    Pos2::new(sw_r.center().x + 12.0, sw_r.center().y),
                                    egui::Align2::CENTER_CENTER,
                                    if *on { "ON" } else { "BYP" },
                                    egui::FontId::monospace(8.5),
                                    if *on { accent_col } else { Color32::from_gray(160) },
                                );
                            } else {
                                // Classic MXR / EHX / Boutique chrome stomp switch + hex washer
                                let sw_bg = if sw_resp.hovered() {
                                    Color32::from_rgb(56, 60, 68)
                                } else {
                                    Color32::from_rgb(32, 35, 42)
                                };
                                p.rect_filled(sw_r, 4.0, sw_bg);
                                p.rect_stroke(
                                    sw_r,
                                    4.0,
                                    Stroke::new(1.0, if *on { accent_col } else { Color32::from_rgb(82, 86, 96) }),
                                    egui::StrokeKind::Inside,
                                );
                                let cap_c = Pos2::new(sw_r.left() + 14.0, sw_r.center().y);
                                p.circle_filled(cap_c, 6.2, Color32::from_rgb(142, 148, 160));
                                p.circle_filled(cap_c, 4.2, Color32::from_rgb(226, 230, 238));
                                p.circle_stroke(cap_c, 6.2, Stroke::new(0.8, Color32::from_rgb(66, 70, 78)));
                                p.text(
                                    Pos2::new(sw_r.center().x + 10.0, sw_r.center().y),
                                    egui::Align2::CENTER_CENTER,
                                    if *on { "ON" } else { "BYP" },
                                    egui::FontId::monospace(8.5),
                                    if *on { accent_col } else { Color32::from_gray(160) },
                                );
                            }
                            if sw_resp.clicked() {
                                *on = !*on;
                                *out_changed = true;
                            }
                        };

                        egui::ScrollArea::horizontal()
                            .id_salt(("amp_pedalboard_scroll", sel_t))
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 0.0;
                                    let ph = (pedal_h - 14.0).max(98.0);

                                    // === 0. WORKING MINI STOMPBOX TUNER (Polytune / TU-3 White Chassis) ===
                                    {
                                        let tw = 108.0;
                                        let (tr, _) = ui.allocate_exact_size(Vec2::new(tw, ph), Sense::hover());
                                        let tp = ui.painter_at(tr);

                                        tp.rect_filled(tr.translate(Vec2::new(0.0, 2.0)), 8.0, Color32::from_rgba_unmultiplied(0, 0, 0, 95));
                                        tp.rect_filled(tr, 7.0, Color32::from_rgb(232, 235, 240));
                                        tp.rect_stroke(
                                            tr,
                                            7.0,
                                            Stroke::new(
                                                1.5,
                                                if fx.amp.tuner_mute { TE_CORAL } else { Color32::from_rgb(145, 152, 165) },
                                            ),
                                            egui::StrokeKind::Inside,
                                        );
                                        tp.text(
                                            Pos2::new(tr.center().x, tr.top() + 9.0),
                                            egui::Align2::CENTER_CENTER,
                                            "MINI TUNER",
                                            egui::FontId::monospace(8.5),
                                            Color32::from_rgb(36, 40, 48),
                                        );

                                        let scr = Rect::from_min_max(
                                            Pos2::new(tr.left() + 7.0, tr.top() + 17.0),
                                            Pos2::new(tr.right() - 7.0, tr.bottom() - 28.0),
                                        );
                                        tp.rect_filled(scr, 4.0, Color32::from_rgb(12, 15, 20));
                                        tp.rect_stroke(scr, 4.0, Stroke::new(1.0, Color32::from_rgb(48, 54, 66)), egui::StrokeKind::Inside);

                                        let (note_str, cents_opt) = if let Some(midi_f) = tuner_midi {
                                            let nearest = midi_f.round() as i32;
                                            let cents = (midi_f - nearest as f32) * 100.0;
                                            const NAMES: [&str; 12] = [
                                                "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
                                            ];
                                            let nm = NAMES[nearest.rem_euclid(12) as usize];
                                            let oct = (nearest / 12) - 1;
                                            (format!("{nm}{oct}"), Some(cents))
                                        } else {
                                            ("--".to_string(), None)
                                        };
                                        let in_tune = cents_opt.map_or(false, |c| c.abs() <= 5.0);
                                        let note_col = if in_tune {
                                            TE_MINT
                                        } else if cents_opt.is_some() {
                                            TE_CYAN
                                        } else {
                                            Color32::from_gray(90)
                                        };

                                        let led_y = scr.top() + 10.0;
                                        let active_slot: Option<i32> = cents_opt.map(|c| {
                                            ((c / 50.0).clamp(-1.0, 1.0) * 3.0).round() as i32
                                        });
                                        for slot in -3..=3 {
                                            let t_norm = (slot + 3) as f32 / 6.0;
                                            let lx = egui::lerp((scr.left() + 11.0)..=(scr.right() - 11.0), t_norm);
                                            let lit = active_slot == Some(slot);
                                            let c = if slot == 0 {
                                                if lit { TE_MINT } else { Color32::from_rgb(26, 54, 40) }
                                            } else if lit {
                                                TE_ORANGE
                                            } else {
                                                Color32::from_rgb(46, 36, 30)
                                            };
                                            tp.circle_filled(Pos2::new(lx, led_y), if slot == 0 { 3.2 } else { 2.4 }, c);
                                        }

                                        tp.text(
                                            Pos2::new(scr.center().x, scr.center().y + 2.0),
                                            egui::Align2::CENTER_CENTER,
                                            &note_str,
                                            egui::FontId::monospace(18.0),
                                            note_col,
                                        );

                                        let cents_txt = match cents_opt {
                                            Some(c) if c.abs() <= 5.0 => "IN TUNE".to_string(),
                                            Some(c) => format!("{:+.0}c", c),
                                            None => "PLAY NOTE".to_string(),
                                        };
                                        tp.text(
                                            Pos2::new(scr.center().x, scr.bottom() - 8.0),
                                            egui::Align2::CENTER_CENTER,
                                            cents_txt,
                                            egui::FontId::monospace(7.5),
                                            if in_tune { TE_MINT } else { Color32::from_gray(145) },
                                        );

                                        let sw_r = Rect::from_min_max(
                                            Pos2::new(tr.left() + 10.0, tr.bottom() - 25.0),
                                            Pos2::new(tr.right() - 10.0, tr.bottom() - 5.0),
                                        );
                                        let sw_resp = ui.interact(
                                            sw_r,
                                            ui.scope_id().with(("pb_tuner_mute", sel_t)),
                                            Sense::click(),
                                        );
                                        tp.rect_filled(
                                            sw_r,
                                            4.0,
                                            if sw_resp.hovered() {
                                                Color32::from_rgb(56, 60, 68)
                                            } else {
                                                Color32::from_rgb(34, 37, 44)
                                            },
                                        );
                                        tp.rect_stroke(
                                            sw_r,
                                            4.0,
                                            Stroke::new(
                                                1.0,
                                                if fx.amp.tuner_mute { TE_CORAL } else { TE_MINT },
                                            ),
                                            egui::StrokeKind::Inside,
                                        );
                                        let cap_c = Pos2::new(sw_r.left() + 14.0, sw_r.center().y);
                                        tp.circle_filled(cap_c, 6.0, Color32::from_rgb(156, 162, 174));
                                        tp.circle_filled(cap_c, 3.8, Color32::from_rgb(226, 230, 238));
                                        tp.text(
                                            Pos2::new(sw_r.center().x + 10.0, sw_r.center().y),
                                            egui::Align2::CENTER_CENTER,
                                            if fx.amp.tuner_mute { "MUTE" } else { "LIVE" },
                                            egui::FontId::monospace(8.5),
                                            if fx.amp.tuner_mute { TE_CORAL } else { TE_MINT },
                                        );
                                        if sw_resp.clicked() {
                                            fx.amp.tuner_mute = !fx.amp.tuner_mute;
                                            changed = true;
                                        }
                                    }

                                    // === DYNAMIC MODULAR DAISY CHAIN SLOTS ===
                                    let chain_copy = fx.amp.pedals.chain;
                                    for (slot_pos, slot) in chain_copy[..active_len].iter().copied().enumerate() {
                                        draw_patch_cable(ui, ph, fx.amp.enabled && !fx.amp.tuner_mute);

                                        match slot {
                                            PedalSlot::Comp => draw_stompbox(
                                                ui, slot_pos, 124.0, "comp", "DYNA COMP", "MXR COMP",
                                                Color32::from_rgb(186, 36, 32), Color32::from_rgb(255, 198, 176),
                                                false, 0, &mut fx.amp.pedals.comp_on,
                                                "SENS", &mut fx.amp.pedals.comp_sens, 0.45,
                                                "ATK", &mut fx.amp.pedals.comp_attack, 0.35,
                                                "OUT", &mut fx.amp.pedals.comp_level, 0.65,
                                                &mut changed, &mut swap_req, &mut remove_req, &mut drag_start_slot, &mut slot_rects,
                                            ),
                                            PedalSlot::Klon => draw_stompbox(
                                                ui, slot_pos, 154.0, "klon", "CENTAUR", "KLON GOLD",
                                                Color32::from_rgb(198, 166, 92), Color32::from_rgb(112, 24, 34),
                                                true, 0, &mut fx.amp.pedals.klon_on,
                                                "GAIN", &mut fx.amp.pedals.klon_gain, 0.42,
                                                "TREB", &mut fx.amp.pedals.klon_treble, 0.58,
                                                "OUT", &mut fx.amp.pedals.klon_out, 0.65,
                                                &mut changed, &mut swap_req, &mut remove_req, &mut drag_start_slot, &mut slot_rects,
                                            ),
                                            PedalSlot::Overdrive => draw_stompbox(
                                                ui, slot_pos, 126.0, "ts9", "TS-9 TUBE", "SCREAMER",
                                                Color32::from_rgb(28, 148, 72), Color32::from_rgb(185, 255, 200),
                                                false, 2, &mut fx.amp.pedals.od_on,
                                                "DRV", &mut fx.amp.pedals.od_drive, 0.48,
                                                "TONE", &mut fx.amp.pedals.od_tone, 0.58,
                                                "LVL", &mut fx.amp.pedals.od_level, 0.65,
                                                &mut changed, &mut swap_req, &mut remove_req, &mut drag_start_slot, &mut slot_rects,
                                            ),
                                            PedalSlot::Rat => draw_stompbox(
                                                ui, slot_pos, 128.0, "rat", "PROCO RAT", "RAT 2 DIST",
                                                Color32::from_rgb(24, 26, 30), Color32::from_rgb(236, 238, 244),
                                                false, 7, &mut fx.amp.pedals.rat_on,
                                                "DIST", &mut fx.amp.pedals.rat_dist, 0.60,
                                                "FLTR", &mut fx.amp.pedals.rat_filter, 0.42,
                                                "VOL", &mut fx.amp.pedals.rat_vol, 0.65,
                                                &mut changed, &mut swap_req, &mut remove_req, &mut drag_start_slot, &mut slot_rects,
                                            ),
                                            PedalSlot::Distortion => draw_stompbox(
                                                ui, slot_pos, 126.0, "ds1", "BOSS DS-1", "DISTORTION",
                                                Color32::from_rgb(228, 102, 18), Color32::from_rgb(255, 224, 155),
                                                false, 1, &mut fx.amp.pedals.dist_on,
                                                "DIST", &mut fx.amp.pedals.dist_gain, 0.62,
                                                "TONE", &mut fx.amp.pedals.dist_tone, 0.55,
                                                "LVL", &mut fx.amp.pedals.dist_level, 0.65,
                                                &mut changed, &mut swap_req, &mut remove_req, &mut drag_start_slot, &mut slot_rects,
                                            ),
                                            PedalSlot::Fuzz => draw_stompbox(
                                                ui, slot_pos, 156.0, "muff", "BIG MUFF", "PI FUZZ",
                                                Color32::from_rgb(206, 210, 218), Color32::from_rgb(198, 28, 42),
                                                true, 3, &mut fx.amp.pedals.fuzz_on,
                                                "SUS", &mut fx.amp.pedals.fuzz_sustain, 0.72,
                                                "TONE", &mut fx.amp.pedals.fuzz_tone, 0.52,
                                                "VOL", &mut fx.amp.pedals.fuzz_level, 0.65,
                                                &mut changed, &mut swap_req, &mut remove_req, &mut drag_start_slot, &mut slot_rects,
                                            ),
                                            PedalSlot::FuzzFace => draw_stompbox(
                                                ui, slot_pos, 134.0, "fface", "FUZZ FACE", "DALLAS FUZZ",
                                                Color32::from_rgb(32, 138, 164), Color32::from_rgb(208, 246, 255),
                                                false, 5, &mut fx.amp.pedals.ff_on,
                                                "VOL", &mut fx.amp.pedals.ff_vol, 0.65,
                                                "FUZZ", &mut fx.amp.pedals.ff_fuzz, 0.78,
                                                "BIAS", &mut fx.amp.pedals.ff_bias, 0.52,
                                                &mut changed, &mut swap_req, &mut remove_req, &mut drag_start_slot, &mut slot_rects,
                                            ),
                                            PedalSlot::Phaser => draw_stompbox(
                                                ui, slot_pos, 122.0, "ph90", "PHASE 90", "MXR PHASER",
                                                Color32::from_rgb(224, 88, 20), Color32::from_rgb(255, 216, 148),
                                                false, 0, &mut fx.amp.pedals.phaser_on,
                                                "RATE", &mut fx.amp.pedals.phaser_rate, 0.35,
                                                "DPTH", &mut fx.amp.pedals.phaser_depth, 0.60,
                                                "FDBK", &mut fx.amp.pedals.phaser_fb, 0.35,
                                                &mut changed, &mut swap_req, &mut remove_req, &mut drag_start_slot, &mut slot_rects,
                                            ),
                                            PedalSlot::AmpHead => {
                                                // Reorderable AMP HEAD + CAB node inside the daisy chain (supports drag-and-drop!)
                                                let aw = 66.0;
                                                let (ar, amp_drag) = ui.allocate_exact_size(Vec2::new(aw, ph), Sense::drag());
                                                slot_rects.push((slot_pos, ar));
                                                if amp_drag.drag_started() {
                                                    drag_start_slot = Some(slot_pos);
                                                }
                                                if amp_drag.hovered() && dragging_now.is_none() {
                                                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                                                }
                                                let is_drag = dragging_now == Some(slot_pos);
                                                let ap = ui.painter_at(ar);
                                                ap.rect_filled(ar.translate(Vec2::new(0.0, 2.0)), 7.0, Color32::from_rgba_unmultiplied(0, 0, 0, 95));
                                                ap.rect_filled(ar, 7.0, Color32::from_rgb(26, 29, 36));
                                                ap.rect_stroke(
                                                    ar,
                                                    7.0,
                                                    Stroke::new(
                                                        if is_drag { 2.2 } else { 1.5 },
                                                        if is_drag { TE_CYAN } else if fx.amp.enabled { TE_ORANGE } else { Color32::from_rgb(66, 72, 84) },
                                                    ),
                                                    egui::StrokeKind::Inside,
                                                );
                                                if slot_pos > 0 {
                                                    let lr = Rect::from_min_size(Pos2::new(ar.left() + 4.0, ar.top() + 4.0), Vec2::new(15.0, 14.0));
                                                    let lresp = ui.interact(lr, ui.scope_id().with(("pb_amp_l", slot_pos, sel_t)), Sense::click());
                                                    if lresp.hovered() {
                                                        ap.rect_filled(lr, 3.0, Color32::from_rgba_unmultiplied(245, 130, 58, 45));
                                                    }
                                                    ap.text(lr.center(), egui::Align2::CENTER_CENTER, "<", egui::FontId::monospace(9.5), TE_ORANGE);
                                                    if lresp.clicked() {
                                                        swap_req = Some((slot_pos, slot_pos - 1));
                                                    }
                                                }
                                                if slot_pos + 1 < active_len {
                                                    let rr = Rect::from_min_size(Pos2::new(ar.right() - 19.0, ar.top() + 4.0), Vec2::new(15.0, 14.0));
                                                    let rresp = ui.interact(rr, ui.scope_id().with(("pb_amp_r", slot_pos, sel_t)), Sense::click());
                                                    if rresp.hovered() {
                                                        ap.rect_filled(rr, 3.0, Color32::from_rgba_unmultiplied(245, 130, 58, 45));
                                                    }
                                                    ap.text(rr.center(), egui::Align2::CENTER_CENTER, ">", egui::FontId::monospace(9.5), TE_ORANGE);
                                                    if rresp.clicked() {
                                                        swap_req = Some((slot_pos, slot_pos + 1));
                                                    }
                                                }
                                                let jewel = Pos2::new(ar.center().x, ar.top() + 26.0);
                                                if fx.amp.enabled {
                                                    ap.circle_filled(jewel, 6.5, Color32::from_rgba_unmultiplied(245, 130, 58, 65));
                                                    ap.circle_filled(jewel, 3.2, TE_ORANGE);
                                                } else {
                                                    ap.circle_filled(jewel, 3.0, Color32::from_gray(65));
                                                }
                                                ap.text(
                                                    Pos2::new(ar.center().x, ar.center().y - 4.0),
                                                    egui::Align2::CENTER_CENTER,
                                                    "AMP",
                                                    egui::FontId::monospace(10.5),
                                                    TE_ORANGE,
                                                );
                                                ap.text(
                                                    Pos2::new(ar.center().x, ar.center().y + 10.0),
                                                    egui::Align2::CENTER_CENTER,
                                                    "& CAB",
                                                    egui::FontId::monospace(8.0),
                                                    TE_CYAN,
                                                );
                                                ap.text(
                                                    Pos2::new(ar.center().x, ar.bottom() - 12.0),
                                                    egui::Align2::CENTER_CENTER,
                                                    "FX LOOP",
                                                    egui::FontId::monospace(7.2),
                                                    Color32::from_gray(145),
                                                );
                                            }
                                            PedalSlot::Flanger => draw_stompbox(
                                                ui, slot_pos, 126.0, "bf2", "BOSS BF-2", "FLANGER",
                                                Color32::from_rgb(148, 42, 128), Color32::from_rgb(245, 195, 255),
                                                false, 1, &mut fx.amp.pedals.flanger_on,
                                                "MAN", &mut fx.amp.pedals.flanger_man, 0.48,
                                                "RATE", &mut fx.amp.pedals.flanger_rate, 0.32,
                                                "RES", &mut fx.amp.pedals.flanger_res, 0.45,
                                                &mut changed, &mut swap_req, &mut remove_req, &mut drag_start_slot, &mut slot_rects,
                                            ),
                                            PedalSlot::Chorus => draw_stompbox(
                                                ui, slot_pos, 132.0, "clone", "SMALL CLONE", "EHX CHORUS",
                                                Color32::from_rgb(36, 98, 138), Color32::from_rgb(175, 240, 255),
                                                false, 0, &mut fx.amp.pedals.chorus_on,
                                                "RATE", &mut fx.amp.pedals.chorus_rate, 0.38,
                                                "DPTH", &mut fx.amp.pedals.chorus_depth, 0.55,
                                                "MIX", &mut fx.amp.pedals.chorus_mix, 0.50,
                                                &mut changed, &mut swap_req, &mut remove_req, &mut drag_start_slot, &mut slot_rects,
                                            ),
                                            PedalSlot::Tremolo => draw_stompbox(
                                                ui, slot_pos, 126.0, "trem", "BOSS TR-2", "TREMOLO",
                                                Color32::from_rgb(24, 118, 86), Color32::from_rgb(175, 255, 215),
                                                false, 1, &mut fx.amp.pedals.trem_on,
                                                "RATE", &mut fx.amp.pedals.trem_rate, 0.44,
                                                "DPTH", &mut fx.amp.pedals.trem_depth, 0.50,
                                                "WAVE", &mut fx.amp.pedals.trem_wave, 0.25,
                                                &mut changed, &mut swap_req, &mut remove_req, &mut drag_start_slot, &mut slot_rects,
                                            ),
                                            PedalSlot::Delay => draw_stompbox(
                                                ui, slot_pos, 158.0, "delay", "RE-201 ECHO", "SPACE TAPE",
                                                Color32::from_rgb(28, 36, 32), Color32::from_rgb(112, 232, 156),
                                                false, 6, &mut fx.amp.pedals.delay_on,
                                                "TIME", &mut fx.amp.pedals.delay_time, 0.42,
                                                "RGN", &mut fx.amp.pedals.delay_fb, 0.40,
                                                "MIX", &mut fx.amp.pedals.delay_mix, 0.28,
                                                &mut changed, &mut swap_req, &mut remove_req, &mut drag_start_slot, &mut slot_rects,
                                            ),
                                            PedalSlot::SurfyBear => draw_stompbox(
                                                ui, slot_pos, 182.0, "surfy", "SURFYBEAR", "SPRING TANK",
                                                Color32::from_rgb(68, 168, 152), Color32::from_rgb(246, 234, 192),
                                                false, 4, &mut fx.amp.pedals.surfy_on,
                                                "DWELL", &mut fx.amp.pedals.surfy_dwell, 0.68,
                                                "TONE", &mut fx.amp.pedals.surfy_tone, 0.60,
                                                "MIX", &mut fx.amp.pedals.surfy_mix, 0.42,
                                                &mut changed, &mut swap_req, &mut remove_req, &mut drag_start_slot, &mut slot_rects,
                                            ),
                                            PedalSlot::Pitch => {
                                                let sub_txt = PedalSlot::pitch_tuning_label(fx.amp.pedals.pitch_shift);
                                                draw_stompbox(
                                                    ui, slot_pos, 158.0, "pitch", "DROP PITCH", sub_txt,
                                                    Color32::from_rgb(174, 24, 38), Color32::from_rgb(255, 224, 228),
                                                    false, 8, &mut fx.amp.pedals.pitch_on,
                                                    "TUNE", &mut fx.amp.pedals.pitch_shift, 0.50,
                                                    "TONE", &mut fx.amp.pedals.pitch_tone, 0.55,
                                                    "MIX", &mut fx.amp.pedals.pitch_mix, 1.0,
                                                    &mut changed, &mut swap_req, &mut remove_req, &mut drag_start_slot, &mut slot_rects,
                                                );
                                            }
                                            PedalSlot::Reverb => draw_stompbox(
                                                ui, slot_pos, 128.0, "verb", "HALL VERB", "REVERB",
                                                Color32::from_rgb(122, 28, 56), Color32::from_rgb(255, 184, 206),
                                                false, 0, &mut fx.amp.pedals.reverb_on,
                                                "DEC", &mut fx.amp.pedals.reverb_decay, 0.55,
                                                "TONE", &mut fx.amp.pedals.reverb_tone, 0.58,
                                                "MIX", &mut fx.amp.pedals.reverb_mix, 0.26,
                                                &mut changed, &mut swap_req, &mut remove_req, &mut drag_start_slot, &mut slot_rects,
                                            ),
                                        }
                                    }

                                    // Interactive "+ ADD PEDAL" drop-slot at the end of the board
                                    if active_len < PedalSlot::MAX_SLOTS {
                                        ui.add_space(10.0);
                                        let (addr, add_resp) = ui.allocate_exact_size(Vec2::new(78.0, ph), Sense::click());
                                        let ap = ui.painter_at(addr);
                                        ap.rect_filled(
                                            addr,
                                            7.0,
                                            if add_resp.hovered() {
                                                Color32::from_rgba_unmultiplied(104, 210, 232, 28)
                                            } else {
                                                Color32::from_rgba_unmultiplied(255, 255, 255, 6)
                                            },
                                        );
                                        ap.rect_stroke(
                                            addr,
                                            7.0,
                                            Stroke::new(
                                                1.2,
                                                if add_resp.hovered() { TE_CYAN } else { Color32::from_rgb(72, 78, 92) },
                                            ),
                                            egui::StrokeKind::Inside,
                                        );
                                        ap.text(
                                            Pos2::new(addr.center().x, addr.center().y - 10.0),
                                            egui::Align2::CENTER_CENTER,
                                            "+",
                                            egui::FontId::monospace(20.0),
                                            if add_resp.hovered() { TE_CYAN } else { Color32::from_gray(165) },
                                        );
                                        ap.text(
                                            Pos2::new(addr.center().x, addr.center().y + 12.0),
                                            egui::Align2::CENTER_CENTER,
                                            "ADD PEDAL",
                                            egui::FontId::monospace(8.0),
                                            if add_resp.hovered() { TE_CYAN } else { Color32::from_gray(145) },
                                        );
                                        if add_resp.clicked() {
                                            self.show_add_pedal_modal = true;
                                        }
                                    }
                                });
                            });
                        if let Some(ds) = drag_start_slot {
                            self.dragging_pedal_slot = Some(ds);
                        }
                        if let Some(from_idx) = self.dragging_pedal_slot {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                            let pointer_x = ui.input(|i| i.pointer.interact_pos().map(|p| p.x));
                            let mut target_idx = from_idx;
                            if let Some(px) = pointer_x {
                                target_idx = active_len.saturating_sub(1);
                                for &(pos, r) in &slot_rects {
                                    if px < r.center().x {
                                        target_idx = pos;
                                        break;
                                    }
                                }
                                // Draw bright cyan drop indicator bar
                                if let Some(&(_, r)) = slot_rects.iter().find(|&&(p, _)| p == target_idx) {
                                    let bar_x = if target_idx > from_idx { r.right() + 5.0 } else { r.left() - 5.0 };
                                    ui.painter().line_segment(
                                        [Pos2::new(bar_x, r.top() + 4.0), Pos2::new(bar_x, r.bottom() - 4.0)],
                                        Stroke::new(3.0, TE_CYAN),
                                    );
                                }
                            }
                            if !ui.input(|i| i.pointer.any_down()) {
                                if from_idx < active_len && target_idx < active_len && from_idx != target_idx {
                                    let moved = fx.amp.pedals.chain[from_idx];
                                    if from_idx < target_idx {
                                        for i in from_idx..target_idx {
                                            fx.amp.pedals.chain[i] = fx.amp.pedals.chain[i + 1];
                                        }
                                    } else {
                                        for i in (target_idx..from_idx).rev() {
                                            fx.amp.pedals.chain[i + 1] = fx.amp.pedals.chain[i];
                                        }
                                    }
                                    fx.amp.pedals.chain[target_idx] = moved;
                                    changed = true;
                                }
                                self.dragging_pedal_slot = None;
                            }
                        }
                        if let Some((a, b)) = swap_req {
                            fx.amp.pedals.chain.swap(a, b);
                            changed = true;
                        }
                        if let Some(rm_pos) = remove_req {
                            fx.amp.pedals.remove_at(rm_pos);
                            changed = true;
                        }
                    });
            });
        });

        // === DIRECT AMP PRESET BROWSER (1-Click Search & List) ===
        if self.show_amp_presets_modal {
            let mut close_req = false;
            let mut close_btn = false;
            let mut chosen_global_idx: Option<usize> = None;
            let mut chosen_custom_idx: Option<usize> = None;

            if ui.ctx().input(|i| i.key_pressed(egui::Key::Escape)) {
                close_req = true;
            }

            let aq = self.amp_search_query.trim().to_lowercase();
            let filtered: Vec<usize> = AMP_PRESETS
                .iter()
                .enumerate()
                .filter(|(_, ap)| {
                    if self.amp_carousel_cat == Some("CUSTOM") {
                        return false;
                    }
                    let cat_ok = self.amp_carousel_cat.map_or(true, |c| ap.category == c);
                    let q_ok = aq.is_empty()
                        || ap.name.to_lowercase().contains(&aq)
                        || ap.category.to_lowercase().contains(&aq)
                        || ap.amp.label().to_lowercase().contains(&aq)
                        || ap.cab.label().to_lowercase().contains(&aq);
                    cat_ok && q_ok
                })
                .map(|(i, _)| i)
                .collect();

            let filtered_custom: Vec<usize> = self
                .custom_amp_presets
                .iter()
                .enumerate()
                .filter(|(_, cp)| {
                    let cat_ok = self.amp_carousel_cat.is_none() || self.amp_carousel_cat == Some("CUSTOM");
                    let q_ok = aq.is_empty()
                        || cp.name.to_lowercase().contains(&aq)
                        || cp.settings.amp.label().to_lowercase().contains(&aq);
                    cat_ok && q_ok
                })
                .map(|(i, _)| i)
                .collect();

            Self::show_styled_modal(
                ui.ctx(),
                self.theme_mode,
                "amp_presets_browser_modal",
                "AMP PRESETS",
                TE_ORANGE,
                640.0,
                Some(&mut close_req),
                |ui| {
                    // Direct search bar
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.amp_search_query)
                                .hint_text("Search...")
                                .desired_width((ui.available_width() - 36.0).max(180.0)),
                        );
                        if !self.amp_search_query.is_empty() {
                            if Self::te_button(ui, "X", false, TE_CORAL).clicked() {
                                self.amp_search_query.clear();
                            }
                        }
                    });
                    ui.add_space(6.0);

                    // Direct category filter row
                    let cats: [(Option<&'static str>, &str, Color32); 10] = [
                        (None, "ALL", TE_CYAN),
                        (Some("CUSTOM"), "CUSTOM", TE_AMBER),
                        (Some("CLEAN"), "CLEAN", TE_CYAN),
                        (Some("CHORUS"), "CHORUS", TE_MINT),
                        (Some("SHOEGAZE"), "SHOEGAZE", TE_VIOLET),
                        (Some("CRUNCH"), "CRUNCH", TE_AMBER),
                        (Some("DISTORTION"), "DISTOR", TE_ORANGE),
                        (Some("FUZZ"), "FUZZ", TE_CORAL),
                        (Some("ACOUSTIC"), "ACOUSTIC", Color32::from_rgb(198, 152, 102)),
                        (Some("BASS"), "BASS", TE_MINT),
                    ];
                    ui.horizontal_wrapped(|ui| {
                        for (cat_opt, lbl, col) in cats {
                            if Self::te_button(ui, lbl, self.amp_carousel_cat == cat_opt, col).clicked() {
                                self.amp_carousel_cat = cat_opt;
                            }
                        }
                    });
                    ui.add_space(6.0);
                    ui.separator();
                    ui.add_space(6.0);

                    let cat_col_for = |cat: &str| -> Color32 {
                        match cat {
                            "CLEAN" => TE_CYAN,
                            "CHORUS" => TE_MINT,
                            "SHOEGAZE" => TE_VIOLET,
                            "CRUNCH" => TE_AMBER,
                            "DISTORTION" => TE_ORANGE,
                            "FUZZ" => TE_CORAL,
                            "ACOUSTIC" => Color32::from_rgb(198, 152, 102),
                            "BASS" => TE_MINT,
                            _ => TE_CYAN,
                        }
                    };

                    egui::ScrollArea::vertical()
                        .id_salt("amp_presets_direct_list")
                        .max_height(320.0)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if filtered.is_empty() && filtered_custom.is_empty() {
                                ui.add_space(24.0);
                                ui.vertical_centered(|ui| {
                                    ui.label(egui::RichText::new("NO RESULTS").monospace().size(10.5).color(th.text_muted));
                                });
                                return;
                            }

                            // Custom rigs first (if any match)
                            if !filtered_custom.is_empty() {
                                ui.label(egui::RichText::new("CUSTOM").monospace().size(9.0).color(TE_AMBER));
                                ui.add_space(3.0);
                                for &ci in &filtered_custom {
                                    let cp = &self.custom_amp_presets[ci];
                                    let row_r = ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::click());
                                    let p = ui.painter_at(row_r.0);
                                    p.rect_filled(
                                        row_r.0,
                                        4.0,
                                        if row_r.1.hovered() { th.surface_alt } else { th.surface },
                                    );
                                    p.rect_stroke(
                                        row_r.0,
                                        4.0,
                                        Stroke::new(1.0, if row_r.1.hovered() { TE_AMBER } else { th.panel_border }),
                                        egui::StrokeKind::Inside,
                                    );
                                    p.text(
                                        Pos2::new(row_r.0.left() + 8.0, row_r.0.center().y),
                                        egui::Align2::LEFT_CENTER,
                                        &cp.name,
                                        egui::FontId::monospace(10.0),
                                        TE_AMBER,
                                    );
                                    p.text(
                                        Pos2::new(row_r.0.right() - 8.0, row_r.0.center().y),
                                        egui::Align2::RIGHT_CENTER,
                                        cp.settings.amp.label(),
                                        egui::FontId::monospace(8.5),
                                        th.text_muted,
                                    );
                                    if row_r.1.clicked() {
                                        chosen_custom_idx = Some(ci);
                                    }
                                    ui.add_space(2.0);
                                }
                                ui.add_space(6.0);
                            }

                            // Direct 2-column grid of built-in song presets (1 click = load)
                            let cur_sel = self.selected_amp_preset[sel_t] % AMP_PRESETS.len();
                            for pair in filtered.chunks(2) {
                                ui.columns(2, |cols| {
                                    for (col_i, &g_idx) in pair.iter().enumerate() {
                                        let ap = &AMP_PRESETS[g_idx];
                                        let ccol = cat_col_for(ap.category);
                                        let is_cur = g_idx == cur_sel;
                                        let (r, resp) = cols[col_i].allocate_exact_size(
                                            Vec2::new(cols[col_i].available_width(), 28.0),
                                            Sense::click(),
                                        );
                                        let p = cols[col_i].painter_at(r);
                                        p.rect_filled(
                                            r,
                                            4.0,
                                            if is_cur || resp.hovered() { th.surface_alt } else { th.surface },
                                        );
                                        p.rect_stroke(
                                            r,
                                            4.0,
                                            Stroke::new(
                                                if is_cur { 1.4 } else { 1.0 },
                                                if is_cur || resp.hovered() { ccol } else { th.panel_border },
                                            ),
                                            egui::StrokeKind::Inside,
                                        );
                                        p.text(
                                            Pos2::new(r.left() + 7.0, r.top() + 9.0),
                                            egui::Align2::LEFT_CENTER,
                                            ap.name,
                                            egui::FontId::monospace(9.5),
                                            if is_cur { ccol } else { th.text_primary },
                                        );
                                        p.text(
                                            Pos2::new(r.left() + 7.0, r.bottom() - 7.5),
                                            egui::Align2::LEFT_CENTER,
                                            format!("{} · {}", ap.amp.label(), ap.cab.label()),
                                            egui::FontId::monospace(7.5),
                                            th.text_muted,
                                        );
                                        if resp.clicked() {
                                            chosen_global_idx = Some(g_idx);
                                        }
                                    }
                                });
                                ui.add_space(3.0);
                            }
                        });

                    ui.add_space(6.0);
                    if Self::te_button(ui, "CLOSE", false, Color32::GRAY).clicked() {
                        close_btn = true;
                    }
                },
            );

            if let Some(g_idx) = chosen_global_idx {
                let ap = &AMP_PRESETS[g_idx];
                self.selected_amp_preset[sel_t] = g_idx;
                let _ = self.cmd_tx.push(TransportCmd::SetTrackPresetIdx {
                    track: sel_t,
                    is_amp: true,
                    idx: g_idx as u8,
                });
                ap.apply_to(&mut fx);
                changed = true;
                self.show_amp_presets_modal = false;
            }
            if let Some(ci) = chosen_custom_idx {
                fx.amp = self.custom_amp_presets[ci].settings;
                fx.amp.enabled = true;
                changed = true;
                self.show_amp_presets_modal = false;
            }
            if close_req || close_btn {
                self.show_amp_presets_modal = false;
            }
        }

        // === ADD PEDAL CATALOG MODAL ===
        if self.show_add_pedal_modal {
            let mut close_req = false;
            let mut close_btn = false;
            Self::show_styled_modal(
                ui.ctx(),
                self.theme_mode,
                "add_pedal_catalog_modal",
                "ADD PEDAL",
                TE_CYAN,
                480.0,
                Some(&mut close_req),
                |ui| {
                    let catalog: [(PedalSlot, &str, &str, Color32); 15] = [
                        (PedalSlot::Pitch, "DROP PITCH", "PITCH / DROP", Color32::from_rgb(174, 24, 38)),
                        (PedalSlot::Comp, "DYNA COMP", "COMP", Color32::from_rgb(184, 38, 38)),
                        (PedalSlot::Klon, "CENTAUR", "GOLD OD", Color32::from_rgb(186, 150, 74)),
                        (PedalSlot::Overdrive, "TS-9 TUBE", "OVERDRIVE", Color32::from_rgb(38, 146, 66)),
                        (PedalSlot::Rat, "PROCO RAT", "LM308 DIST", Color32::from_rgb(48, 52, 60)),
                        (PedalSlot::Distortion, "DS-1 DIST", "DISTORTION", Color32::from_rgb(218, 102, 20)),
                        (PedalSlot::Fuzz, "BIG MUFF", "PI FUZZ", Color32::from_rgb(196, 202, 212)),
                        (PedalSlot::FuzzFace, "FUZZ FACE", "VINT FUZZ", Color32::from_rgb(38, 134, 154)),
                        (PedalSlot::Phaser, "PHASE 90", "PHASER", Color32::from_rgb(206, 74, 24)),
                        (PedalSlot::Flanger, "BF-2 FLANGE", "FLANGER", Color32::from_rgb(122, 46, 138)),
                        (PedalSlot::Chorus, "SMALL CLONE", "CHORUS", Color32::from_rgb(28, 126, 152)),
                        (PedalSlot::Tremolo, "TR-2 TREM", "TREMOLO", Color32::from_rgb(32, 106, 68)),
                        (PedalSlot::Delay, "RE-201 ECHO", "TAPE ECHO", Color32::from_rgb(34, 48, 42)),
                        (PedalSlot::SurfyBear, "SURFYBEAR", "SPRING TANK", Color32::from_rgb(54, 148, 136)),
                        (PedalSlot::Reverb, "HALL VERB", "HALL / CAV", Color32::from_rgb(136, 34, 66)),
                    ];
                    for pair in catalog.chunks(2) {
                        ui.columns(2, |cols| {
                            for (ci, &(slot, name, tag, col)) in pair.iter().enumerate() {
                                let on_board = fx.amp.pedals.contains(slot);
                                cols[ci].horizontal(|ui| {
                                    let (sw, _) = ui.allocate_exact_size(Vec2::new(12.0, 14.0), Sense::hover());
                                    ui.painter().rect_filled(sw, 3.0, col);
                                    if Self::te_button(
                                        ui,
                                        if on_board { "ON" } else { "+" },
                                        !on_board,
                                        if on_board { Color32::GRAY } else { TE_CYAN },
                                    )
                                    .clicked()
                                        && !on_board
                                    {
                                        fx.amp.pedals.add_pedal(slot);
                                        changed = true;
                                        close_btn = true;
                                    }
                                    ui.label(egui::RichText::new(name).monospace().size(9.5).color(th.text_primary));
                                    ui.label(egui::RichText::new(tag).monospace().size(9.0).color(th.text_muted));
                                });
                            }
                        });
                        ui.add_space(3.0);
                    }
                    ui.add_space(6.0);
                    if Self::te_button(ui, "CLOSE", false, Color32::GRAY).clicked() {
                        close_btn = true;
                    }
                },
            );
            if close_req || close_btn {
                self.show_add_pedal_modal = false;
            }
        }

        // === SAVE CUSTOM RIG MODAL ===
        if self.show_save_custom_amp {
            let mut close_req = false;
            let mut close_btn = false;
            Self::show_styled_modal(
                ui.ctx(),
                self.theme_mode,
                "save_custom_amp_modal",
                "SAVE CUSTOM AMP RIG",
                TE_AMBER,
                380.0,
                Some(&mut close_req),
                |ui| {
                    ui.label(
                        egui::RichText::new("Name your custom amp + daisy chain rig:")
                            .monospace()
                            .size(10.0)
                            .color(th.text_muted),
                    );
                    ui.add_space(6.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.custom_amp_name)
                            .desired_width(ui.available_width())
                            .hint_text("Preset name..."),
                    );
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if Self::te_button(ui, "SAVE RIG", true, TE_MINT).clicked() {
                            let nm = self.custom_amp_name.trim().to_uppercase();
                            let nm = if nm.is_empty() {
                                format!("CUSTOM {}", self.custom_amp_presets.len() + 1)
                            } else {
                                nm
                            };
                            if let Some(existing) = self.custom_amp_presets.iter_mut().find(|c| c.name == nm) {
                                existing.settings = fx.amp;
                            } else {
                                self.custom_amp_presets.push(crate::presets::CustomAmpPreset {
                                    name: nm.clone(),
                                    settings: fx.amp,
                                });
                            }
                            crate::presets::CustomAmpPreset::save_all(&self.custom_amp_presets);
                            self.set_banner(&format!("SAVED CUSTOM RIG: {}", nm));
                            close_btn = true;
                        }
                        if Self::te_button(ui, "CANCEL", false, Color32::GRAY).clicked() {
                            close_btn = true;
                        }
                    });
                    if !self.custom_amp_presets.is_empty() {
                        ui.add_space(10.0);
                        ui.separator();
                        ui.add_space(6.0);
                        ui.label(egui::RichText::new("CUSTOM RIGS").monospace().size(9.5).color(TE_AMBER));
                        ui.add_space(4.0);
                        let mut load_idx: Option<usize> = None;
                        let mut del_idx: Option<usize> = None;
                        for (ci, cp) in self.custom_amp_presets.iter().enumerate() {
                            ui.horizontal(|ui| {
                                if Self::te_button(ui, &cp.name, false, TE_CYAN).clicked() {
                                    load_idx = Some(ci);
                                }
                                if Self::te_button(ui, "X", false, TE_CORAL).clicked() {
                                    del_idx = Some(ci);
                                }
                            });
                        }
                        if let Some(li) = load_idx {
                            fx.amp = self.custom_amp_presets[li].settings;
                            fx.amp.enabled = true;
                            changed = true;
                            self.set_banner(&format!("LOADED CUSTOM RIG: {}", self.custom_amp_presets[li].name));
                            close_btn = true;
                        }
                        if let Some(di) = del_idx {
                            self.custom_amp_presets.remove(di);
                            crate::presets::CustomAmpPreset::save_all(&self.custom_amp_presets);
                        }
                    }
                },
            );
            if close_req || close_btn {
                self.show_save_custom_amp = false;
            }
        }

        if changed {
            self.fx_sync_hold_frames = 6;
            self.track_fx_ui[sel_t] = fx;
            let _ = self.cmd_tx.push(TransportCmd::SetTrackFx(sel_t, fx));
        }
    }

    pub fn draw_amp_rig_graphic(
        p: &egui::Painter,
        rect: Rect,
        amp: AmpModel,
        cab: CabModel,
        enabled: bool,
        peak: f32,
        time_s: f32,
    ) {
        let pulse = if enabled { 1.0 + peak * 0.08 * (time_s * 34.0).sin().abs() } else { 1.0 };
        let w = (rect.width() * 0.86).clamp(80.0, 210.0);
        let h = (rect.height() * 0.88).clamp(56.0, 128.0);
        let rig = Rect::from_center_size(rect.center(), Vec2::new(w, h));

        let dim = |c: Color32| -> Color32 {
            if enabled {
                c
            } else {
                Color32::from_rgb(
                    ((c.r() as u16 + 40) / 3) as u8,
                    ((c.g() as u16 + 40) / 3) as u8,
                    ((c.b() as u16 + 40) / 3) as u8,
                )
            }
        };

        let (tolex, faceplate, grill, accent, is_stack, is_bass_tower) = match amp {
            AmpModel::Bypass => (
                Color32::from_rgb(44, 48, 56),
                Color32::from_rgb(170, 178, 190),
                Color32::from_rgb(26, 28, 34),
                TE_MINT,
                false,
                false,
            ),
            AmpModel::TwinClean => (
                Color32::from_rgb(24, 26, 30),
                Color32::from_rgb(200, 206, 214), // Silverface chrome
                Color32::from_rgb(138, 144, 154), // Sparkling silver grill
                TE_CYAN,
                false,
                false,
            ),
            AmpModel::JazzChorus => (
                Color32::from_rgb(22, 24, 28),
                Color32::from_rgb(36, 42, 52),
                Color32::from_rgb(40, 44, 50),
                Color32::from_rgb(80, 185, 245), // JC blue chorus accent
                false,
                false,
            ),
            AmpModel::VoxChime => (
                Color32::from_rgb(30, 22, 24),
                Color32::from_rgb(130, 42, 46), // Burgundy Vox top
                Color32::from_rgb(92, 68, 48),  // Diamond brown/gold cloth
                Color32::from_rgb(235, 192, 95),
                false,
                false,
            ),
            AmpModel::TweedDeluxe => (
                Color32::from_rgb(194, 152, 82), // Vintage yellow-tan tweed
                Color32::from_rgb(210, 214, 220),
                Color32::from_rgb(112, 62, 42),  // Oxblood grill
                Color32::from_rgb(235, 76, 62),
                false,
                false,
            ),
            AmpModel::BritishCrunch | AmpModel::PlexiLead => (
                Color32::from_rgb(22, 22, 24),
                Color32::from_rgb(208, 174, 92), // Classic gold brass Plexi panel
                Color32::from_rgb(38, 36, 34),
                Color32::from_rgb(238, 196, 98),
                true,
                false,
            ),
            AmpModel::RectoHighGain => (
                Color32::from_rgb(20, 22, 26),
                Color32::from_rgb(168, 174, 184), // Diamond plate steel
                Color32::from_rgb(30, 30, 34),
                TE_CORAL,
                true,
                false,
            ),
            AmpModel::Peavey5150 => (
                Color32::from_rgb(18, 20, 24),
                Color32::from_rgb(38, 40, 46),
                Color32::from_rgb(28, 30, 34),
                Color32::from_rgb(240, 72, 62),
                true,
                false,
            ),
            AmpModel::FuzzFace => (
                Color32::from_rgb(36, 26, 48),
                Color32::from_rgb(152, 92, 210),
                Color32::from_rgb(44, 34, 56),
                TE_VIOLET,
                true,
                false,
            ),
            AmpModel::OrangeDoom => (
                Color32::from_rgb(228, 112, 32), // Iconic bright Orange tolex
                Color32::from_rgb(236, 226, 206),
                Color32::from_rgb(192, 168, 128), // Cream basketweave
                Color32::from_rgb(245, 148, 48),
                true,
                false,
            ),
            AmpModel::AcousticPreamp => (
                Color32::from_rgb(126, 78, 46), // Natural mahogany wood
                Color32::from_rgb(52, 38, 28),
                Color32::from_rgb(76, 56, 40),
                TE_AMBER,
                false,
                false,
            ),
            AmpModel::BassTube => (
                Color32::from_rgb(22, 24, 28),
                Color32::from_rgb(164, 172, 184),
                Color32::from_rgb(108, 118, 134), // Silver-blue sparkle 8x10
                TE_CYAN,
                true,
                true,
            ),
            AmpModel::BassModern => (
                Color32::from_rgb(24, 28, 34),
                Color32::from_rgb(42, 48, 58),
                Color32::from_rgb(32, 36, 44),
                TE_MINT,
                true,
                true,
            ),
        };

        if amp == AmpModel::Bypass {
            let di = Rect::from_center_size(rig.center(), Vec2::new(w * 0.62, h * 0.56));
            p.rect_filled(di, 6.0, dim(tolex));
            p.rect_stroke(di, 6.0, Stroke::new(1.5, dim(faceplate)), egui::StrokeKind::Inside);
            p.circle_filled(Pos2::new(di.left() + 14.0, di.center().y), 4.0, dim(accent));
            p.text(
                di.center(),
                egui::Align2::CENTER_CENTER,
                "STUDIO DI",
                egui::FontId::monospace(10.0),
                dim(faceplate),
            );
            return;
        }

        let badge_name = match amp {
            AmpModel::Bypass => "DI BOX",
            AmpModel::TwinClean => "TWIN",
            AmpModel::JazzChorus => "JC-120",
            AmpModel::VoxChime => "AC30",
            AmpModel::TweedDeluxe => "TWEED",
            AmpModel::BritishCrunch => "BRIT 800",
            AmpModel::PlexiLead => "PLEXI",
            AmpModel::RectoHighGain => "RECTO",
            AmpModel::Peavey5150 => "5150",
            AmpModel::FuzzFace => "FUZZ",
            AmpModel::OrangeDoom => "ORANGE",
            AmpModel::AcousticPreamp => "ACOUSTIC",
            AmpModel::BassTube => "SVT 8x10",
            AmpModel::BassModern => "BASS PRO",
        };

        // Helper: draw protective corner bumpers + rubber feet + leather handle
        let draw_corners = |r: Rect| {
            let cs = 5.5;
            let corner_col = Color32::from_rgb(14, 15, 18);
            for pt in [
                r.left_top(),
                Pos2::new(r.right() - cs, r.top()),
                Pos2::new(r.left(), r.bottom() - cs),
                Pos2::new(r.right() - cs, r.bottom() - cs),
            ] {
                p.rect_filled(Rect::from_min_size(pt, Vec2::splat(cs)), 1.5, corner_col);
            }
        };
        let draw_handle = |top_r: Rect| {
            let hw = (top_r.width() * 0.28).clamp(24.0, 52.0);
            let h_rect = Rect::from_center_size(
                Pos2::new(top_r.center().x, top_r.top() - 2.0),
                Vec2::new(hw, 4.5),
            );
            p.rect_filled(h_rect, 2.0, Color32::from_rgb(28, 28, 32));
            p.rect_filled(Rect::from_min_size(Pos2::new(h_rect.left() - 2.0, h_rect.top()), Vec2::new(4.0, 5.0)), 1.0, Color32::from_rgb(160, 166, 176));
            p.rect_filled(Rect::from_min_size(Pos2::new(h_rect.right() - 2.0, h_rect.top()), Vec2::new(4.0, 5.0)), 1.0, Color32::from_rgb(160, 166, 176));
        };
        let draw_feet = |bot_r: Rect| {
            for fx in [bot_r.left() + 12.0, bot_r.right() - 18.0] {
                p.rect_filled(Rect::from_min_size(Pos2::new(fx, bot_r.bottom()), Vec2::new(8.0, 3.0)), 1.0, Color32::from_rgb(12, 13, 16));
            }
        };
        let draw_jewel = |pos: Pos2| {
            if enabled {
                p.circle_filled(pos, 5.5, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 55));
                p.circle_filled(pos, 3.0, accent);
                p.circle_filled(Pos2::new(pos.x - 0.8, pos.y - 0.8), 1.0, Color32::WHITE);
            } else {
                p.circle_filled(pos, 2.8, Color32::from_gray(55));
            }
        };

        // Soft studio stage ground shadow under the amplifier
        p.rect_filled(
            Rect::from_center_size(Pos2::new(rig.center().x, rig.bottom() + 2.0), Vec2::new(w * 0.94, 6.0)),
            3.0,
            Color32::from_rgba_unmultiplied(0, 0, 0, 95),
        );

        if is_stack {
            // Head + Cabinet stack
            let head_h = (h * 0.34).clamp(22.0, 42.0);
            let head_r = Rect::from_min_size(
                Pos2::new(rig.left() + w * 0.06, rig.top() + 3.0),
                Vec2::new(w * 0.88, head_h),
            );
            let cab_r = Rect::from_min_max(
                Pos2::new(rig.left(), head_r.bottom() + 3.0),
                Pos2::new(rig.right(), rig.bottom() - 2.0),
            );

            draw_handle(head_r);
            // Amp Head
            p.rect_filled(head_r, 4.0, dim(tolex));
            let piping_col = if matches!(amp, AmpModel::BritishCrunch | AmpModel::PlexiLead) {
                Color32::from_rgba_unmultiplied(232, 224, 200, 145)
            } else if amp == AmpModel::OrangeDoom {
                Color32::from_rgba_unmultiplied(20, 20, 24, 185)
            } else {
                Color32::from_gray(64)
            };
            p.rect_stroke(head_r, 4.0, Stroke::new(1.3, piping_col), egui::StrokeKind::Inside);
            draw_corners(head_r);
            // Top subtle piping/vent
            p.line_segment(
                [Pos2::new(head_r.left() + 8.0, head_r.top() + 4.5), Pos2::new(head_r.right() - 8.0, head_r.top() + 4.5)],
                Stroke::new(1.0, Color32::from_rgba_unmultiplied(220, 224, 232, 55)),
            );
            let panel_r = Rect::from_min_max(
                Pos2::new(head_r.left() + 7.0, head_r.bottom() - head_h * 0.54),
                Pos2::new(head_r.right() - 7.0, head_r.bottom() - 4.0),
            );
            p.rect_filled(panel_r, 2.0, dim(faceplate));
            // Mesa Recto diamond-plate sheen lines
            if amp == AmpModel::RectoHighGain {
                let mut dx = panel_r.left() + 6.0;
                while dx < panel_r.right() - 6.0 {
                    p.line_segment(
                        [Pos2::new(dx, panel_r.top() + 2.0), Pos2::new(dx + 4.0, panel_r.bottom() - 2.0)],
                        Stroke::new(0.8, Color32::from_rgba_unmultiplied(255, 255, 255, 55)),
                    );
                    dx += 9.0;
                }
            }
            // Pointer knobs on head faceplate
            let knob_n = 6;
            for k in 0..knob_n {
                let kx = panel_r.left() + 10.0 + (k as f32 / (knob_n - 1) as f32) * (panel_r.width() - 34.0);
                let kc = Pos2::new(kx, panel_r.center().y);
                p.circle_filled(kc, 2.9, Color32::from_rgb(20, 22, 26));
                p.circle_stroke(kc, 2.9, Stroke::new(0.6, Color32::from_rgba_unmultiplied(220, 224, 232, 90)));
                p.line_segment([kc, Pos2::new(kc.x + 1.2, kc.y - 2.0)], Stroke::new(0.9, Color32::WHITE));
            }
            // Power rocker + Pilot jewel halo
            p.rect_filled(
                Rect::from_center_size(Pos2::new(panel_r.right() - 16.0, panel_r.center().y), Vec2::new(4.0, 6.0)),
                1.0,
                if enabled { TE_CORAL } else { Color32::from_gray(75) },
            );
            draw_jewel(Pos2::new(panel_r.right() - 7.5, panel_r.center().y));

            // Cabinet
            p.rect_filled(cab_r, 5.0, dim(tolex));
            p.rect_stroke(cab_r, 5.0, Stroke::new(1.3, piping_col), egui::StrokeKind::Inside);
            draw_corners(cab_r);
            draw_feet(cab_r);
            let cloth = cab_r.shrink(5.5);
            p.rect_filled(cloth, 3.0, dim(grill));
            p.rect_stroke(cloth, 3.0, Stroke::new(0.9, Color32::from_rgba_unmultiplied(0, 0, 0, 110)), egui::StrokeKind::Inside);
            // Subtle woven grill texture
            let mut gx = cloth.left() + 6.0;
            while gx < cloth.right() {
                p.line_segment([Pos2::new(gx, cloth.top()), Pos2::new(gx, cloth.bottom())], Stroke::new(0.5, Color32::from_rgba_unmultiplied(0, 0, 0, 28)));
                gx += 6.0;
            }
            // 3D Speaker cones behind grill (true 2x4 SVT tower for 8x10 Bass!)
            let cols = 2;
            let rows = if is_bass_tower && cab == CabModel::Cab8x10Bass { 4 } else { 2 };
            let r_spk = ((cloth.height() / (rows as f32 * 2.20)).min(cloth.width() / (cols as f32 * 2.35))) * pulse;
            for rx in 0..cols {
                for ry in 0..rows {
                    let sx = cloth.left() + cloth.width() * ((rx as f32 + 0.5) / cols as f32);
                    let sy = cloth.top() + cloth.height() * ((ry as f32 + 0.5) / rows as f32);
                    let sc = Pos2::new(sx, sy);
                    p.circle_filled(sc, r_spk, Color32::from_rgba_unmultiplied(10, 12, 16, 110));
                    p.circle_stroke(sc, r_spk, Stroke::new(1.2, Color32::from_rgba_unmultiplied(210, 216, 226, 58)));
                    p.circle_stroke(sc, r_spk * 0.68, Stroke::new(0.7, Color32::from_rgba_unmultiplied(160, 166, 178, 35)));
                    p.circle_filled(sc, r_spk * 0.30, Color32::from_rgba_unmultiplied(22, 24, 28, 190));
                }
            }
            // Crisp Nameplate Badge on cab
            let badge_r = Rect::from_center_size(Pos2::new(cloth.center().x, cloth.top() + 9.0), Vec2::new(50.0, 11.0));
            p.rect_filled(badge_r, 2.0, Color32::from_rgb(16, 18, 22));
            p.rect_stroke(badge_r, 2.0, Stroke::new(0.8, dim(accent)), egui::StrokeKind::Inside);
            p.text(badge_r.center(), egui::Align2::CENTER_CENTER, badge_name, egui::FontId::monospace(7.5), dim(accent));
        } else {
            // Classic Combo Amp (Twin, JC-120, Vox AC30, Tweed, Acoustic)
            let body_r = Rect::from_min_max(Pos2::new(rig.left(), rig.top() + 3.0), Pos2::new(rig.right(), rig.bottom() - 2.0));
            draw_handle(body_r);
            p.rect_filled(body_r, 6.0, dim(tolex));
            p.rect_stroke(body_r, 6.0, Stroke::new(1.3, Color32::from_gray(64)), egui::StrokeKind::Inside);
            draw_corners(body_r);
            draw_feet(body_r);
            let fp_h = (h * 0.24).clamp(15.0, 24.0);
            let fp_r = Rect::from_min_size(
                Pos2::new(body_r.left() + 7.0, body_r.top() + 5.0),
                Vec2::new(body_r.width() - 14.0, fp_h),
            );
            p.rect_filled(fp_r, 2.5, dim(faceplate));
            // Control knobs with pointer ticks
            for k in 0..6 {
                let kx = fp_r.left() + 12.0 + (k as f32 / 5.0) * (fp_r.width() - 36.0);
                let kc = Pos2::new(kx, fp_r.center().y);
                p.circle_filled(kc, 2.8, Color32::from_rgb(20, 22, 26));
                p.line_segment([kc, Pos2::new(kc.x + 1.1, kc.y - 2.0)], Stroke::new(0.8, Color32::WHITE));
            }
            // Glowing Pilot jewel halo
            draw_jewel(Pos2::new(fp_r.right() - 9.0, fp_r.center().y));

            // Grill cloth
            let cloth = Rect::from_min_max(
                Pos2::new(body_r.left() + 7.0, fp_r.bottom() + 4.0),
                Pos2::new(body_r.right() - 7.0, body_r.bottom() - 6.0),
            );
            p.rect_filled(cloth, 3.0, dim(grill));
            // Subtle woven grill lines
            let mut gx = cloth.left() + 6.0;
            while gx < cloth.right() {
                p.line_segment([Pos2::new(gx, cloth.top()), Pos2::new(gx, cloth.bottom())], Stroke::new(0.5, Color32::from_rgba_unmultiplied(0, 0, 0, 24)));
                gx += 6.0;
            }

            // Signature 3D speaker cones
            let is_twin = matches!(amp, AmpModel::TwinClean | AmpModel::JazzChorus | AmpModel::VoxChime)
                || matches!(cab, CabModel::Cab2x12Twin | CabModel::Cab2x12Alnico);
            if is_twin {
                let r_s = (cloth.height() * 0.36).min(cloth.width() * 0.21) * pulse;
                for ox in [-cloth.width() * 0.24, cloth.width() * 0.24] {
                    let c = Pos2::new(cloth.center().x + ox, cloth.center().y);
                    p.circle_filled(c, r_s, Color32::from_rgba_unmultiplied(12, 14, 18, 90));
                    p.circle_stroke(c, r_s, Stroke::new(1.3, Color32::from_rgba_unmultiplied(210, 216, 226, 55)));
                    let cap_col = if amp == AmpModel::JazzChorus {
                        dim(Color32::from_rgb(218, 226, 236))
                    } else if amp == AmpModel::VoxChime {
                        dim(Color32::from_rgb(66, 132, 206))
                    } else {
                        Color32::from_rgba_unmultiplied(20, 22, 26, 165)
                    };
                    p.circle_filled(c, r_s * 0.32, cap_col);
                }
            } else {
                let r_s = (cloth.height() * 0.38).min(cloth.width() * 0.32) * pulse;
                p.circle_filled(cloth.center(), r_s, Color32::from_rgba_unmultiplied(12, 14, 18, 95));
                p.circle_stroke(cloth.center(), r_s, Stroke::new(1.4, Color32::from_rgba_unmultiplied(210, 216, 226, 55)));
                p.circle_filled(cloth.center(), r_s * 0.28, Color32::from_rgba_unmultiplied(20, 22, 26, 165));
            }

            // Subtle Vox diamond weave accent lines
            if amp == AmpModel::VoxChime {
                let step = 11.0;
                let mut x = cloth.left();
                while x < cloth.right() {
                    p.line_segment(
                        [Pos2::new(x, cloth.top()), Pos2::new((x + cloth.height() * 0.5).min(cloth.right()), cloth.bottom())],
                        Stroke::new(0.6, Color32::from_rgba_unmultiplied(235, 192, 95, 48)),
                    );
                    x += step;
                }
            }

            // Crisp Nameplate Badge
            let badge_r = Rect::from_center_size(Pos2::new(cloth.center().x, cloth.top() + 9.0), Vec2::new(48.0, 11.0));
            p.rect_filled(badge_r, 2.0, Color32::from_rgb(16, 18, 22));
            p.rect_stroke(badge_r, 2.0, Stroke::new(0.8, dim(accent)), egui::StrokeKind::Inside);
            p.text(badge_r.center(), egui::Align2::CENTER_CENTER, badge_name, egui::FontId::monospace(7.5), dim(accent));
        }
    }
}