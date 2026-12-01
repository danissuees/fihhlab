use crate::drums::{DrumClip, DRUM_BANKS};
use crate::types::{
    DelayDiv, ReverbType, TransportCmd, MAX_SAMPLES, MAX_TRACKS, PEAK_BUCKET_SIZE, TOTAL_BUCKETS, WAVEFORM_BINS,
};
use crate::ui::{
    FihhlabApp, ScreenTab, TE_AMBER, TE_CORAL, TE_CYAN, TE_MINT, TE_OLED_BG, TE_ORANGE, TE_PANEL_DARK,
    TE_VIOLET, TRACK_COLORS,
};
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke, Vec2};
use std::f32::consts::PI;

const SLOT_SHORT: [&str; DRUM_BANKS] = ["PAT A", "PAT B", "PAT C", "PAT D"];
const SLOT_BADGE_COLORS: [Color32; DRUM_BANKS] = [TE_CYAN, TE_AMBER, TE_MINT, TE_CORAL];

impl FihhlabApp {
    pub fn draw_op1_tape(&mut self, ui: &mut egui::Ui, screen_h: f32) {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), screen_h), Sense::hover());
        let p = ui.painter_at(rect);

        p.rect_filled(rect, 10.0, TE_OLED_BG);
        p.rect_stroke(rect, 10.0, Stroke::new(2.0, TE_PANEL_DARK), egui::StrokeKind::Inside);

        let w = rect.width();
        let h = rect.height();
        let scale = (h / 320.0).clamp(0.8, 2.4);
        let radius = (72.0 * scale).min(w * 0.16);

        let center_y = rect.top() + h * 0.46;
        let left_center = Pos2::new(rect.left() + w * 0.28, center_y);
        let right_center = Pos2::new(rect.left() + w * 0.72, center_y);

        let active_speed = if self.telemetry.master_tape_enabled {
            self.telemetry.master_speed
        } else {
            1.0
        };

        if self.telemetry.is_playing {
            self.reel_angle += 0.045 * active_speed;
        }

        let tape_ratio = (self.telemetry.playhead as f32 / MAX_SAMPLES as f32).clamp(0.0, 1.0);
        let left_tape_r = radius * (0.35 + (1.0 - tape_ratio) * 0.55);
        let right_tape_r = radius * (0.35 + tape_ratio * 0.55);

        for (idx, (center, tape_r)) in [(left_center, left_tape_r), (right_center, right_tape_r)].iter().enumerate() {
            let angle = if idx == 0 { self.reel_angle } else { self.reel_angle * 0.94 };
            p.circle_filled(*center, *tape_r, Color32::from_rgb(20, 22, 26));
            p.circle_stroke(*center, *tape_r, Stroke::new(1.0, Color32::from_gray(85)));

            p.circle_stroke(*center, radius, Stroke::new(2.0 * scale.sqrt(), Color32::WHITE));
            p.circle_stroke(*center, radius * 0.32, Stroke::new(1.5, Color32::WHITE));
            p.circle_stroke(*center, radius * 0.12, Stroke::new(1.5, TE_CYAN));

            for k in 0..3 {
                let a = angle + (k as f32) * (2.0 * PI / 3.0);
                let p1 = Pos2::new(center.x + a.cos() * (radius * 0.32), center.y + a.sin() * (radius * 0.32));
                let p2 = Pos2::new(center.x + a.cos() * (radius * 0.90), center.y + a.sin() * (radius * 0.90));
                p.line_segment([p1, p2], Stroke::new(2.0 * scale.sqrt(), Color32::WHITE));
            }
        }

        let guide_y = rect.top() + h * 0.82;
        let g1 = Pos2::new(rect.left() + w * 0.22, guide_y);
        let g2 = Pos2::new(rect.left() + w * 0.36, guide_y);
        let head = Pos2::new(rect.left() + w * 0.50, guide_y - 6.0 * scale);
        let g3 = Pos2::new(rect.left() + w * 0.64, guide_y);
        let g4 = Pos2::new(rect.left() + w * 0.78, guide_y);

        for g in [g1, g2, g3, g4] {
            p.circle_stroke(g, 7.0 * scale.sqrt(), Stroke::new(1.5, Color32::WHITE));
        }

        let head_color = if self.telemetry.is_recording {
            TE_ORANGE
        } else if self.telemetry.count_in_beat > 0 {
            TE_AMBER
        } else {
            TE_MINT
        };
        p.rect_stroke(
            Rect::from_center_size(head, Vec2::splat(16.0 * scale.sqrt())),
            2.0,
            Stroke::new(2.0, head_color),
            egui::StrokeKind::Inside,
        );

        let tape_stroke = Stroke::new(1.3, Color32::from_rgb(200, 200, 200));
        p.line_segment([Pos2::new(left_center.x - radius, center_y), g1], tape_stroke);
        p.line_segment([g1, g2], tape_stroke);
        p.line_segment([g2, head], tape_stroke);
        p.line_segment([head, g3], tape_stroke);
        p.line_segment([g3, g4], tape_stroke);
        p.line_segment([g4, Pos2::new(right_center.x + radius, center_y)], tape_stroke);

        let header_txt = if self.telemetry.count_in_beat > 0 {
            format!("COUNT IN // {}", self.telemetry.count_in_beat)
        } else {
            let secs = self.telemetry.playhead as f32 / self.sample_rate;
            let mins = (secs / 60.0).floor() as u32;
            let rem_secs = secs % 60.0;
            if (active_speed - 1.0).abs() > 0.01 {
                format!("{:02}:{:05.2} / 06:00  [{:.2}x]", mins, rem_secs, active_speed)
            } else {
                format!("{:02}:{:05.2} / 06:00", mins, rem_secs)
            }
        };

        p.text(
            Pos2::new(rect.center().x, rect.top() + 26.0 * scale.sqrt()),
            egui::Align2::CENTER_CENTER,
            header_txt,
            egui::FontId::monospace((18.0 * scale.sqrt()).min(28.0)),
            if self.telemetry.count_in_beat > 0 || (active_speed - 1.0).abs() > 0.01 {
                TE_AMBER
            } else {
                Color32::WHITE
            },
        );

        let meter_h = (self.telemetry.input_peak * (h - 48.0)).min(h - 48.0);
        p.rect_filled(
            Rect::from_min_max(
                Pos2::new(rect.right() - 16.0, rect.bottom() - 24.0 - meter_h),
                Pos2::new(rect.right() - 9.0, rect.bottom() - 24.0),
            ),
            2.0,
            head_color,
        );
    }

    pub fn draw_logic_tracks(&mut self, ui: &mut egui::Ui, screen_h: f32) {
        let track_count = self.telemetry.track_count.clamp(1, MAX_TRACKS);
        let header_w = 178.0;
        let ruler_h = 26.0;

        let min_lane_h = 74.0f32;
        let available_tracks_h = (screen_h - ruler_h).max(min_lane_h);
        let lane_h = if track_count <= 4 {
            available_tracks_h / track_count as f32
        } else {
            (available_tracks_h / 5.2).max(min_lane_h)
        };
        let total_content_h = ruler_h + lane_h * track_count as f32;

        egui::ScrollArea::vertical()
            .max_height(screen_h)
            .show(ui, |ui| {
                let (rect, _) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), total_content_h), Sense::hover());
                let p = ui.painter_at(rect);

                p.rect_filled(rect, 10.0, TE_OLED_BG);
                p.rect_stroke(rect, 10.0, Stroke::new(2.0, TE_PANEL_DARK), egui::StrokeKind::Inside);

                let timeline_x = rect.left() + header_w;
                let tracks_top = rect.top() + ruler_h;
                let usable_w = (rect.width() - header_w - 12.0).max(1.0);
                let view_samples = (self.telemetry.view_seconds * self.sample_rate).max(1.0);

                let samples_per_beat = (60.0 / self.telemetry.bpm.max(40.0)) * self.sample_rate;
                let samples_per_bar = (samples_per_beat * 4.0).max(1.0);

                let ruler_rect = Rect::from_min_max(
                    Pos2::new(timeline_x, rect.top()),
                    Pos2::new(rect.right() - 12.0, tracks_top),
                );
                p.rect_filled(ruler_rect, 0.0, Color32::from_rgb(16, 18, 22));
                p.line_segment(
                    [Pos2::new(rect.left(), tracks_top), Pos2::new(rect.right(), tracks_top)],
                    Stroke::new(1.0, Color32::from_gray(55)),
                );

                let snap_rect = Rect::from_min_size(
                    Pos2::new(rect.left() + 8.0, rect.top() + 3.0),
                    Vec2::new(header_w - 16.0, ruler_h - 6.0),
                );
                ui.scope_builder(egui::UiBuilder::new().max_rect(snap_rect), |ui| {
                    ui.horizontal(|ui| {
                        if Self::te_button(
                            ui,
                            if self.snap_enabled { "MAGNET: ON" } else { "MAGNET: OFF" },
                            self.snap_enabled,
                            TE_CYAN,
                        )
                        .clicked()
                        {
                            self.snap_enabled = !self.snap_enabled;
                        }
                    });
                });

                let ruler_resp = ui.interact(ruler_rect, ui.scope_id().with("bar_ruler"), Sense::click_and_drag());
                if let Some(pos) = ruler_resp.interact_pointer_pos() {
                    let norm_x = ((pos.x - timeline_x) / usable_w).clamp(0.0, 1.0);
                    let raw_sample = norm_x * view_samples;
                    let bar_idx = (raw_sample / samples_per_bar).floor() as usize;

                    if ruler_resp.drag_started() || ruler_resp.clicked() {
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

                let timeline_rect = Rect::from_min_max(Pos2::new(timeline_x, tracks_top), rect.max);

                let tl_resp = ui.interact(timeline_rect, ui.scope_id().with("logic_tl"), Sense::click_and_drag());

                let clips_snapshot = self.telemetry.audio_clips.clone();
                let (latest_pos, primary_down, primary_released) = ui.ctx().input(|i| {
                    (
                        i.pointer.latest_pos(),
                        i.pointer.primary_down(),
                        i.pointer.primary_released(),
                    )
                });

                if primary_released {
                    self.looping_clip_id = None;
                    self.dragging_clip_offset = None;
                }

                let mut clip_captured_pointer = false;

                for clip in &clips_snapshot {
                    if clip.track >= track_count {
                        continue;
                    }
                    let y_top = tracks_top + (clip.track as f32) * lane_h;
                    let cx0 = timeline_x + (clip.timeline_start as f32 / view_samples).clamp(0.0, 1.0) * usable_w;
                    let cx1 = timeline_x + (clip.timeline_end() as f32 / view_samples).clamp(0.0, 1.0) * usable_w;
                    if cx1 <= cx0 + 2.0 {
                        continue;
                    }

                    let hit_rect = Rect::from_min_max(
                        Pos2::new(cx0, y_top + 4.0),
                        Pos2::new(cx1 + 10.0, y_top + lane_h - 4.0),
                    );
                    let resp = ui.interact(
                        hit_rect,
                        ui.scope_id().with(("audio_clip_top", clip.id)),
                        Sense::click_and_drag(),
                    );

                    let right_edge_x = (cx1 - 16.0).max(cx0 + (cx1 - cx0) * 0.60);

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

                    if resp.clicked() || resp.drag_started() {
                        self.selected_audio_clip_id = Some(clip.id);
                        clip_captured_pointer = true;
                        if let Some(pos) = resp.interact_pointer_pos().or(latest_pos) {
                            if pos.x >= right_edge_x {
                                self.looping_clip_id = Some(clip.id);
                                self.dragging_clip_offset = None;
                            } else {
                                let click_sample =
                                    (((pos.x - timeline_x) / usable_w).clamp(0.0, 1.0) * view_samples) as usize;
                                self.dragging_clip_offset =
                                    Some((clip.id, click_sample.saturating_sub(clip.timeline_start)));
                                self.looping_clip_id = None;
                            }
                        }
                    }
                }

                if primary_down {
                    if let Some(pos) = latest_pos {
                        if let Some(loop_id) = self.looping_clip_id {
                            clip_captured_pointer = true;
                            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                            if let Some(clip) = clips_snapshot.iter().find(|c| c.id == loop_id) {
                                let pointer_sample =
                                    (((pos.x - timeline_x) / usable_w).clamp(0.0, 1.0) * view_samples) as usize;
                                let desired_total =
                                    pointer_sample.saturating_sub(clip.timeline_start).max(clip.source_len);
                                let new_repeats = ((desired_total as f32 / clip.source_len.max(1) as f32).round()
                                    as usize)
                                    .clamp(1, 64);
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
                                let pointer_sample =
                                    (((pos.x - timeline_x) / usable_w).clamp(0.0, 1.0) * view_samples) as usize;
                                let raw_start = pointer_sample.saturating_sub(offset_s) as f32;
                                let snapped_start = if self.snap_enabled {
                                    ((raw_start / samples_per_beat).round() * samples_per_beat) as usize
                                } else {
                                    raw_start as usize
                                };
                                let _ = self.cmd_tx.push(TransportCmd::MoveAudioClip {
                                    id: clip.id,
                                    new_track: clip.track,
                                    new_start: snapped_start,
                                });
                            }
                        }
                    }
                }

                if !clip_captured_pointer && (tl_resp.clicked() || tl_resp.dragged()) {
                    if let Some(pos) = tl_resp.interact_pointer_pos() {
                        let norm_x = ((pos.x - timeline_x) / usable_w).clamp(0.0, 1.0);
                        let raw_sample = norm_x * view_samples;
                        let target_sample = if self.snap_enabled {
                            ((raw_sample / samples_per_beat).round() * samples_per_beat) as usize
                        } else {
                            raw_sample as usize
                        };
                        let _ = self.cmd_tx.push(TransportCmd::Seek(target_sample));
                    }
                }

                if tl_resp.secondary_clicked() {
                    if let Some(pos) = tl_resp.interact_pointer_pos() {
                        let t_clicked = (((pos.y - tracks_top) / lane_h).floor() as usize).min(track_count - 1);
                        let norm_x = ((pos.x - timeline_x) / usable_w).clamp(0.0, 1.0);
                        let bar_clicked = ((norm_x * view_samples) / samples_per_bar).floor() as usize;
                        self.context_menu_target = Some((t_clicked, bar_clicked));
                    }
                }
                tl_resp.context_menu(|ui| {
                    if let Some((t_idx, bar_idx)) = self.context_menu_target {
                        ui.label(
                            egui::RichText::new(format!("TRK {:02} // BAR {}", t_idx + 1, bar_idx + 1))
                                .monospace()
                                .size(10.5)
                                .color(TRACK_COLORS[t_idx % MAX_TRACKS]),
                        );
                        ui.separator();

                        if let Some(sel_id) = self.selected_audio_clip_id {
                            if let Some(c) = self.telemetry.audio_clips.iter().find(|c| c.id == sel_id).cloned() {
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
                        if let Some(copied) = self.copied_audio_clip {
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

                        // Insertar clips de batería según el patrón seleccionado (A, B, C o D)
                        let active_slot = self.drum_active_slot % DRUM_BANKS;
                        if ui
                            .button(format!("Insert {} (2 Bars)", SLOT_SHORT[active_slot]))
                            .clicked()
                        {
                            let _ = self.cmd_tx.push(TransportCmd::AddDrumClip(DrumClip {
                                track: t_idx,
                                start_bar: bar_idx,
                                length_bars: 2,
                                pattern_slot: active_slot,
                            }));
                            ui.close();
                        }
                        if ui
                            .button(format!("Insert {} (4 Bars)", SLOT_SHORT[active_slot]))
                            .clicked()
                        {
                            let _ = self.cmd_tx.push(TransportCmd::AddDrumClip(DrumClip {
                                track: t_idx,
                                start_bar: bar_idx,
                                length_bars: 4,
                                pattern_slot: active_slot,
                            }));
                            ui.close();
                        }
                        for (s_i, s_lbl) in SLOT_SHORT.iter().enumerate() {
                            if s_i != active_slot {
                                if ui.button(format!("Insert {} (2 Bars)", s_lbl)).clicked() {
                                    let _ = self.cmd_tx.push(TransportCmd::AddDrumClip(DrumClip {
                                        track: t_idx,
                                        start_bar: bar_idx,
                                        length_bars: 2,
                                        pattern_slot: s_i,
                                    }));
                                    ui.close();
                                }
                            }
                        }
                        if ui.button("Edit Pattern in DRUMS Tab...").clicked() {
                            let _ = self.cmd_tx.push(TransportCmd::SelectTrack(t_idx));
                            self.switch_tab(ScreenTab::Drums);
                            ui.close();
                        }
                        ui.separator();
                        if ui.button("Remove Drum Clip Here").clicked() {
                            let _ = self.cmd_tx.push(TransportCmd::RemoveDrumClipAt {
                                track: t_idx,
                                bar: bar_idx,
                            });
                            ui.close();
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

                let beats_visible = (view_samples / samples_per_beat).floor() as usize;
                if beats_visible > 0 && beats_visible <= 256 {
                    let beat_w = usable_w / (view_samples / samples_per_beat);
                    for b in 0..=beats_visible {
                        let gx = timeline_x + (b as f32) * beat_w;
                        let is_bar = b % 4 == 0;
                        p.line_segment(
                            [Pos2::new(gx, if is_bar { rect.top() } else { tracks_top }), Pos2::new(gx, rect.bottom())],
                            Stroke::new(
                                1.0,
                                if is_bar {
                                    Color32::from_gray(45)
                                } else {
                                    Color32::from_gray(20)
                                },
                            ),
                        );
                        if is_bar && beat_w * 4.0 > 22.0 {
                            let bar_num = (b / 4) + 1;
                            p.text(
                                Pos2::new(gx + 5.0, rect.top() + ruler_h * 0.5),
                                egui::Align2::LEFT_CENTER,
                                format!("{}", bar_num),
                                egui::FontId::monospace(9.5),
                                Color32::from_gray(170),
                            );
                        }
                    }
                }

                if self.telemetry.loop_end > self.telemetry.loop_start {
                    let x_in = timeline_x + (self.telemetry.loop_start as f32 / view_samples).clamp(0.0, 1.0) * usable_w;
                    let x_out = timeline_x + (self.telemetry.loop_end as f32 / view_samples).clamp(0.0, 1.0) * usable_w;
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
                    p.rect_filled(
                        Rect::from_min_max(Pos2::new(x_in, rect.top()), Pos2::new(x_out, tracks_top)),
                        2.0,
                        bar_col,
                    );
                    p.rect_filled(
                        Rect::from_min_max(Pos2::new(x_in, tracks_top), Pos2::new(x_out, rect.bottom())),
                        0.0,
                        area_col,
                    );
                }

                for t in 0..track_count {
                    let y_top = tracks_top + (t as f32) * lane_h;
                    let lane_rect = Rect::from_min_size(Pos2::new(rect.left(), y_top), Vec2::new(rect.width(), lane_h));
                    let is_active = self.telemetry.active_track == t;
                    let is_armed = self.telemetry.armed_track == Some(t);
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
                                        egui::RichText::new(format!("TRK {:02}", t + 1))
                                            .monospace()
                                            .size(11.5)
                                            .color(label_color),
                                    )
                                    .sense(Sense::click()),
                                );
                                if lbl.clicked() {
                                    let _ = self.cmd_tx.push(TransportCmd::SelectTrack(t));
                                    self.rack_selected_track = t;
                                }

                                let fx = self.track_fx_ui[t];
                                if fx.delay_enabled || fx.reverb_enabled || fx.chip_enabled {
                                    ui.label(
                                        egui::RichText::new("FX")
                                            .monospace()
                                            .size(8.5)
                                            .color(TE_VIOLET),
                                    );
                                }
                            });

                            ui.add_space(2.0);

                            ui.horizontal(|ui| {
                                let r_btn = egui::Button::new(
                                    egui::RichText::new("R")
                                        .monospace()
                                        .size(9.5)
                                        .color(if is_armed { Color32::BLACK } else { Color32::WHITE }),
                                )
                                .fill(if is_armed { t_color } else { Color32::from_gray(38) });
                                let r_resp = ui.add(r_btn);
                                if r_resp.has_focus() {
                                    r_resp.surrender_focus();
                                }
                                if r_resp.clicked() {
                                    let _ = self.cmd_tx.push(TransportCmd::ToggleArm(t));
                                    self.rack_selected_track = t;
                                }

                                let m_btn = egui::Button::new(
                                    egui::RichText::new("M")
                                        .monospace()
                                        .size(9.5)
                                        .color(if self.telemetry.muted[t] { Color32::BLACK } else { Color32::WHITE }),
                                )
                                .fill(if self.telemetry.muted[t] { TE_AMBER } else { Color32::from_gray(38) });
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
                                        .color(if self.telemetry.soloed[t] { Color32::BLACK } else { Color32::WHITE }),
                                )
                                .fill(if self.telemetry.soloed[t] { TE_MINT } else { Color32::from_gray(38) });
                                let s_resp = ui.add(s_btn);
                                if s_resp.has_focus() {
                                    s_resp.surrender_focus();
                                }
                                if s_resp.clicked() {
                                    let _ = self.cmd_tx.push(TransportCmd::ToggleSolo(t));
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
                        });
                    });

                    p.line_segment(
                        [Pos2::new(timeline_x, rect.top()), Pos2::new(timeline_x, rect.bottom())],
                        Stroke::new(1.0, Color32::from_gray(45)),
                    );

                    for clip in &self.telemetry.drum_clips {
                        if clip.track == t {
                            let s0 = clip.start_bar as f32 * samples_per_bar;
                            let s1 = (clip.start_bar + clip.length_bars) as f32 * samples_per_bar;
                            let cx0 = timeline_x + (s0 / view_samples).clamp(0.0, 1.0) * usable_w;
                            let cx1 = timeline_x + (s1 / view_samples).clamp(0.0, 1.0) * usable_w;
                            if cx1 > cx0 + 2.0 {
                                let slot_i = clip.pattern_slot % DRUM_BANKS;
                                let slot_c = SLOT_BADGE_COLORS[slot_i];
                                let c_rect = Rect::from_min_max(
                                    Pos2::new(cx0 + 1.0, y_top + 6.0),
                                    Pos2::new(cx1 - 1.0, y_top + lane_h - 6.0),
                                );
                                p.rect_filled(
                                    c_rect,
                                    4.0,
                                    Color32::from_rgba_unmultiplied(slot_c.r(), slot_c.g(), slot_c.b(), 42),
                                );
                                p.rect_stroke(c_rect, 4.0, Stroke::new(1.2, slot_c), egui::StrokeKind::Inside);
                                p.text(
                                    Pos2::new(c_rect.left() + 6.0, c_rect.top() + 10.0),
                                    egui::Align2::LEFT_CENTER,
                                    format!("{} ({}B)", SLOT_SHORT[slot_i], clip.length_bars),
                                    egui::FontId::monospace(8.5),
                                    Color32::WHITE,
                                );
                            }
                        }
                    }

                    let wave_color = if self.telemetry.muted[t] {
                        Color32::from_gray(75)
                    } else {
                        t_color
                    };
                    let visible_buckets =
                        ((self.telemetry.view_seconds * self.sample_rate) as usize / PEAK_BUCKET_SIZE).max(1);

                    for clip in &self.telemetry.audio_clips {
                        if clip.track == t {
                            let cx0 = timeline_x + (clip.timeline_start as f32 / view_samples).clamp(0.0, 1.0) * usable_w;
                            let cx1 = timeline_x + (clip.timeline_end() as f32 / view_samples).clamp(0.0, 1.0) * usable_w;
                            if cx1 > cx0 + 2.0 {
                                let is_selected = self.selected_audio_clip_id == Some(clip.id);
                                let c_rect = Rect::from_min_max(
                                    Pos2::new(cx0 + 1.0, y_top + 4.0),
                                    Pos2::new(cx1 - 1.0, y_top + lane_h - 4.0),
                                );

                                p.rect_filled(
                                    c_rect,
                                    5.0,
                                    Color32::from_rgba_unmultiplied(
                                        t_color.r(),
                                        t_color.g(),
                                        t_color.b(),
                                        if is_selected { 65 } else { 32 },
                                    ),
                                );
                                p.rect_stroke(
                                    c_rect,
                                    5.0,
                                    Stroke::new(
                                        if is_selected { 2.0 } else { 1.2 },
                                        if is_selected { Color32::WHITE } else { t_color },
                                    ),
                                    egui::StrokeKind::Inside,
                                );

                                let center_y = c_rect.center().y + 4.0;
                                let max_amp = (lane_h - 22.0) * 0.45;
                                let clip_px_w = (cx1 - cx0).max(1.0);
                                let steps = (clip_px_w as usize).min(400);
                                for step in 0..steps {
                                    let frac = step as f32 / steps as f32;
                                    let sample_offset =
                                        ((frac * clip.total_len() as f32) as usize) % clip.source_len.max(1);
                                    let src_sample = clip.source_start + sample_offset;
                                    let bucket = (src_sample / PEAK_BUCKET_SIZE).min(TOTAL_BUCKETS - 1);
                                    let bin = ((bucket * WAVEFORM_BINS) / visible_buckets).min(WAVEFORM_BINS - 1);
                                    // Tomar el máximo en el entorno cercano del bin para no perder transientes del synth
                                    let win_b = bin.min(WAVEFORM_BINS - 1);
                                    let mut peak_val = self.telemetry.peaks[t][win_b];
                                    if win_b + 1 < WAVEFORM_BINS {
                                        peak_val = peak_val.max(self.telemetry.peaks[t][win_b + 1]);
                                    }
                                    if win_b > 0 {
                                        peak_val = peak_val.max(self.telemetry.peaks[t][win_b - 1]);
                                    }
                                    let amp = (peak_val * max_amp * 2.2).clamp(1.2, max_amp);
                                    let x = cx0 + frac * clip_px_w;
                                    p.line_segment(
                                        [Pos2::new(x, center_y - amp), Pos2::new(x, center_y + amp)],
                                        Stroke::new(1.3, wave_color),
                                    );
                                }

                                if clip.repeats > 1 {
                                    let rep_w = clip_px_w / clip.repeats as f32;
                                    for r in 1..clip.repeats {
                                        let rx = cx0 + r as f32 * rep_w;
                                        p.line_segment(
                                            [Pos2::new(rx, c_rect.top()), Pos2::new(rx, c_rect.bottom())],
                                            Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 90)),
                                        );
                                    }
                                }

                                let title = if clip.repeats > 1 {
                                    format!("REC #{} x{}", clip.id + 1, clip.repeats)
                                } else {
                                    format!("REC #{}", clip.id + 1)
                                };
                                p.text(
                                    Pos2::new(c_rect.left() + 6.0, c_rect.top() + 8.0),
                                    egui::Align2::LEFT_CENTER,
                                    title,
                                    egui::FontId::monospace(8.5),
                                    Color32::WHITE,
                                );
                                p.text(
                                    Pos2::new(c_rect.right() - 5.0, c_rect.top() + 9.0),
                                    egui::Align2::RIGHT_CENTER,
                                    "↻",
                                    egui::FontId::monospace(11.0),
                                    if is_selected { TE_AMBER } else { Color32::WHITE },
                                );
                            }
                        }
                    }

                    if self.telemetry.is_recording && self.telemetry.armed_track == Some(t) {
                        let center_y = y_top + lane_h * 0.5;
                        let bin_w = usable_w / WAVEFORM_BINS as f32;
                        for b in 0..WAVEFORM_BINS {
                            let amp = (self.telemetry.peaks[t][b] * lane_h * 0.85).min(lane_h * 0.44);
                            if amp > 0.5 {
                                let x = timeline_x + (b as f32) * bin_w;
                                p.line_segment(
                                    [Pos2::new(x, center_y - amp), Pos2::new(x, center_y + amp)],
                                    Stroke::new(1.5, wave_color),
                                );
                            }
                        }
                    }
                }

                let progress = (self.telemetry.playhead as f32 / view_samples).clamp(0.0, 1.0);
                let head_x = timeline_x + progress * usable_w;
                p.line_segment(
                    [Pos2::new(head_x, rect.top()), Pos2::new(head_x, rect.bottom())],
                    Stroke::new(2.0, TE_ORANGE),
                );
            });
    }

    pub fn draw_fx_console(&mut self, ui: &mut egui::Ui, screen_h: f32) {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), screen_h), Sense::hover());
        let p = ui.painter_at(rect);

        p.rect_filled(rect, 10.0, TE_OLED_BG);
        p.rect_stroke(rect, 10.0, Stroke::new(2.0, TE_PANEL_DARK), egui::StrokeKind::Inside);

        let knob_size = (screen_h * 0.22).clamp(44.0, 74.0);
        let card_frame = egui::Frame::new()
            .fill(Color32::from_rgb(16, 17, 21))
            .stroke(Stroke::new(1.0, Color32::from_gray(45)))
            .corner_radius(6.0)
            .inner_margin(egui::Margin::same(12));

        ui.scope_builder(egui::UiBuilder::new().max_rect(rect.shrink(14.0)), |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("RACK:")
                        .monospace()
                        .size(11.0)
                        .color(Color32::WHITE),
                );
                for t in 0..self.telemetry.track_count {
                    let active = self.rack_selected_track == t;
                    if Self::te_button(ui, &format!("T{:02}", t + 1), active, TRACK_COLORS[t % MAX_TRACKS]).clicked() {
                        self.rack_selected_track = t;
                        let _ = self.cmd_tx.push(TransportCmd::SelectTrack(t));
                    }
                }

                ui.separator();

                let sel_t = self.rack_selected_track;
                let mut fx = self.track_fx_ui[sel_t];
                let t_col = TRACK_COLORS[sel_t % MAX_TRACKS];

                ui.label(
                    egui::RichText::new(format!("VOL T{:02}:", sel_t + 1))
                        .monospace()
                        .size(10.5)
                        .color(t_col),
                );
                if ui
                    .add(
                        egui::Slider::new(&mut fx.volume, 0.0..=1.5)
                            .show_value(true)
                            .fixed_decimals(2),
                    )
                    .changed()
                {
                    self.track_fx_ui[sel_t] = fx;
                    let _ = self.cmd_tx.push(TransportCmd::SetTrackFx(sel_t, fx));
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let m_on = self.telemetry.master_tape_enabled;
                    if Self::te_button(
                        ui,
                        if m_on { "MASTER TAPE: ON" } else { "MASTER TAPE: OFF" },
                        m_on,
                        TE_ORANGE,
                    )
                    .clicked()
                    {
                        let _ = self.cmd_tx.push(TransportCmd::ToggleMasterTape);
                    }
                });
            });

            ui.add_space(8.0);

            let sel_t = self.rack_selected_track;
            let mut fx = self.track_fx_ui[sel_t];
            let mut fx_changed = false;

            ui.columns(4, |cols| {
                cols[0].allocate_ui(Vec2::new(cols[0].available_width(), cols[0].available_height()), |ui| {
                    card_frame.show(ui, |ui| {
                        ui.set_min_height(ui.available_height());
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("DELAY")
                                    .monospace()
                                    .size(11.5)
                                    .color(if fx.delay_enabled { TE_CYAN } else { Color32::GRAY }),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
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
                        });

                        ui.separator();
                        ui.add_space(4.0);

                        ui.horizontal_wrapped(|ui| {
                            for div in [
                                DelayDiv::Quarter,
                                DelayDiv::Eighth,
                                DelayDiv::DottedEighth,
                                DelayDiv::Sixteenth,
                                DelayDiv::ThirtySecond,
                            ] {
                                let active = fx.delay_div == div;
                                let col = if fx.delay_enabled { TE_CYAN } else { Color32::from_gray(130) };
                                if Self::te_button(ui, div.label(), active, col).clicked() {
                                    fx.delay_div = div;
                                    fx_changed = true;
                                }
                            }
                        });

                        ui.add_space(10.0);

                        ui.columns(2, |kcols| {
                            if Self::rotary_knob(
                                &mut kcols[0],
                                "MIX",
                                &mut fx.delay_mix,
                                0.0,
                                1.0,
                                TE_CYAN,
                                fx.delay_enabled,
                                knob_size,
                            ) {
                                fx_changed = true;
                            }
                            if Self::rotary_knob(
                                &mut kcols[1],
                                "FDBK",
                                &mut fx.delay_fb,
                                0.0,
                                0.88,
                                TE_CYAN,
                                fx.delay_enabled,
                                knob_size,
                            ) {
                                fx_changed = true;
                            }
                        });
                    });
                });

                cols[1].allocate_ui(Vec2::new(cols[1].available_width(), cols[1].available_height()), |ui| {
                    card_frame.show(ui, |ui| {
                        ui.set_min_height(ui.available_height());
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("REVERB")
                                    .monospace()
                                    .size(11.5)
                                    .color(if fx.reverb_enabled { TE_MINT } else { Color32::GRAY }),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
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
                        });

                        ui.separator();
                        ui.add_space(4.0);

                        ui.horizontal_wrapped(|ui| {
                            for rt in [
                                ReverbType::Room,
                                ReverbType::Plate,
                                ReverbType::Hall,
                                ReverbType::Cavern,
                            ] {
                                let active = fx.reverb_type == rt;
                                let col = if fx.reverb_enabled { TE_MINT } else { Color32::from_gray(130) };
                                if Self::te_button(ui, rt.label(), active, col).clicked() {
                                    fx.reverb_type = rt;
                                    fx_changed = true;
                                }
                            }
                        });

                        ui.add_space(10.0);

                        ui.vertical_centered(|ui| {
                            if Self::rotary_knob(
                                ui,
                                "MIX",
                                &mut fx.reverb_mix,
                                0.0,
                                1.0,
                                TE_MINT,
                                fx.reverb_enabled,
                                knob_size,
                            ) {
                                fx_changed = true;
                            }
                        });
                    });
                });

                cols[2].allocate_ui(Vec2::new(cols[2].available_width(), cols[2].available_height()), |ui| {
                    card_frame.show(ui, |ui| {
                        ui.set_min_height(ui.available_height());
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("MICROCHIP")
                                    .monospace()
                                    .size(11.5)
                                    .color(if fx.chip_enabled { TE_VIOLET } else { Color32::GRAY }),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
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
                        });

                        ui.separator();
                        ui.add_space(24.0);

                        ui.columns(2, |kcols| {
                            if Self::rotary_knob(
                                &mut kcols[0],
                                "CRUSH",
                                &mut fx.chip_crush,
                                0.0,
                                1.0,
                                TE_VIOLET,
                                fx.chip_enabled,
                                knob_size,
                            ) {
                                fx_changed = true;
                            }
                            if Self::rotary_knob(
                                &mut kcols[1],
                                "MIX",
                                &mut fx.chip_mix,
                                0.0,
                                1.0,
                                TE_VIOLET,
                                fx.chip_enabled,
                                knob_size,
                            ) {
                                fx_changed = true;
                            }
                        });
                    });
                });

                cols[3].allocate_ui(Vec2::new(cols[3].available_width(), cols[3].available_height()), |ui| {
                    card_frame.show(ui, |ui| {
                        ui.set_min_height(ui.available_height());
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("MASTER TAPE")
                                    .monospace()
                                    .size(11.5)
                                    .color(if self.telemetry.master_tape_enabled {
                                        TE_ORANGE
                                    } else {
                                        Color32::GRAY
                                    }),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if (self.master_speed_ui - 1.0).abs() > 0.01 {
                                    if Self::te_button(ui, "1.0x", true, TE_AMBER).clicked() {
                                        self.master_speed_ui = 1.0;
                                        let _ = self.cmd_tx.push(TransportCmd::SetMasterSpeed(1.0));
                                    }
                                }
                            });
                        });

                        ui.separator();
                        ui.add_space(10.0);

                        ui.columns(3, |kcols| {
                            if Self::rotary_knob(
                                &mut kcols[0],
                                "DRIVE",
                                &mut self.master_drive_ui,
                                1.0,
                                5.0,
                                TE_ORANGE,
                                self.telemetry.master_tape_enabled,
                                knob_size * 0.92,
                            ) {
                                let _ = self.cmd_tx.push(TransportCmd::SetMasterDrive(self.master_drive_ui));
                            }
                            if Self::rotary_knob(
                                &mut kcols[1],
                                "GRAIN",
                                &mut self.master_grain_ui,
                                0.0,
                                0.05,
                                TE_ORANGE,
                                self.telemetry.master_tape_enabled,
                                knob_size * 0.92,
                            ) {
                                let _ = self.cmd_tx.push(TransportCmd::SetMasterGrain(self.master_grain_ui));
                            }
                            if Self::rotary_knob(
                                &mut kcols[2],
                                "SPEED",
                                &mut self.master_speed_ui,
                                0.40,
                                1.60,
                                TE_AMBER,
                                self.telemetry.master_tape_enabled,
                                knob_size * 0.92,
                            ) {
                                let _ = self.cmd_tx.push(TransportCmd::SetMasterSpeed(self.master_speed_ui));
                            }
                        });
                    });
                });
            });

            if fx_changed {
                self.track_fx_ui[sel_t] = fx;
                let _ = self.cmd_tx.push(TransportCmd::SetTrackFx(sel_t, fx));
            }
        });
    }

    pub fn draw_shortcuts_console(&mut self, ui: &mut egui::Ui, screen_h: f32) {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), screen_h), Sense::hover());
        let p = ui.painter_at(rect);

        p.rect_filled(rect, 10.0, TE_OLED_BG);
        p.rect_stroke(rect, 10.0, Stroke::new(2.0, TE_PANEL_DARK), egui::StrokeKind::Inside);

        let card_frame = egui::Frame::new()
            .fill(Color32::from_rgb(16, 17, 21))
            .stroke(Stroke::new(1.0, Color32::from_gray(45)))
            .corner_radius(6.0)
            .inner_margin(egui::Margin::same(14));

        ui.scope_builder(egui::UiBuilder::new().max_rect(rect.shrink(16.0)), |ui| {
            ui.columns(2, |cols| {
                cols[0].allocate_ui(Vec2::new(cols[0].available_width(), cols[0].available_height()), |ui| {
                    card_frame.show(ui, |ui| {
                        ui.set_min_height(ui.available_height());
                        ui.label(
                            egui::RichText::new("TRANSPORTE Y CLIPS")
                                .monospace()
                                .size(12.0)
                                .color(TE_CYAN),
                        );
                        ui.separator();
                        ui.add_space(6.0);

                        for (key, desc, col) in [
                            ("SPACE", "PLAY / STOP REPRODUCCIÓN", TE_MINT),
                            ("R", "GRABAR / CREAR CLIP AUTOMÁTICO", TE_ORANGE),
                            ("CTRL + C / V", "COPIAR Y PEGAR CLIP DE AUDIO EN CABEZAL", TE_CYAN),
                            ("ARRASTRAR ↻", "LOOPEAR CLIP DESDE BORDE DERECHO", TE_AMBER),
                            ("BACKSPACE / DEL", "BORRAR CLIP DE AUDIO SELECCIONADO", TE_CORAL),
                            ("1 2 3 4 5 6 7 8 9 0 - =", "ARMAR PISTAS T01 A T12", TE_MINT),
                            ("TAB", "CAMBIAR DE PANTALLA", Color32::WHITE),
                        ] {
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(format!("[ {} ]", key))
                                        .monospace()
                                        .size(10.5)
                                        .color(col),
                                );
                                ui.label(
                                    egui::RichText::new(format!("- {}", desc))
                                        .monospace()
                                        .size(10.0)
                                        .color(Color32::from_gray(210)),
                                );
                            });
                            ui.add_space(4.0);
                        }
                    });
                });

                cols[1].allocate_ui(Vec2::new(cols[1].available_width(), cols[1].available_height()), |ui| {
                    card_frame.show(ui, |ui| {
                        ui.set_min_height(ui.available_height());
                        ui.label(
                            egui::RichText::new("SYNTH, DRUMS Y EDICIÓN")
                                .monospace()
                                .size(12.0)
                                .color(TE_ORANGE),
                        );
                        ui.separator();
                        ui.add_space(6.0);

                        for (key, desc, col) in [
                            ("A S D F G H J K L ;", "TECLAS BLANCAS OMNICHORD", Color32::WHITE),
                            ("W E   T Y U   O P", "TECLAS NEGRAS OMNICHORD", TE_CYAN),
                            ("FLECHA ← / →", "CAMBIAR ACORDE (MAJ / MIN / 7TH)", TE_ORANGE),
                            ("PAT A / B / C / D", "4 BANCOS DE BATERÍA POR CANCIÓN", TE_MINT),
                            ("RACK -> TAPE SPEED", "VARISPEED / PITCH DOWN DE CINTA", TE_AMBER),
                            ("FILE -> PROJECT HUB", "VOLVER AL MENÚ DE INICIO", TE_CYAN),
                        ] {
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(format!("[ {} ]", key))
                                        .monospace()
                                        .size(10.5)
                                        .color(col),
                                );
                                ui.label(
                                    egui::RichText::new(format!("- {}", desc))
                                        .monospace()
                                        .size(10.0)
                                        .color(Color32::from_gray(210)),
                                );
                            });
                            ui.add_space(4.0);
                        }
                    });
                });
            });
        });
    }
}