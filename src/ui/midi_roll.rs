use eframe::egui::{self, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2};
use std::collections::BTreeMap;

use crate::types::*;
use super::orchid::{OrchidBase, OrchidState};
use super::{FihhlabApp, ScreenTab, TE_AMBER, TE_CORAL, TE_CYAN, TE_MINT, TE_OLED_BG, TE_ORANGE, TE_VIOLET, TRACK_COLORS};

const NOTE_NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

struct ChordDef {
    name: &'static str,
    intervals: &'static [i32],
}

const CHORD_DEFS: &[ChordDef] = &[
    ChordDef { name: "MAJ", intervals: &[0, 4, 7] },
    ChordDef { name: "MIN", intervals: &[0, 3, 7] },
    ChordDef { name: "7", intervals: &[0, 4, 7, 10] },
    ChordDef { name: "MAJ7", intervals: &[0, 4, 7, 11] },
    ChordDef { name: "MIN7", intervals: &[0, 3, 7, 10] },
    ChordDef { name: "SUS2", intervals: &[0, 2, 7] },
    ChordDef { name: "SUS4", intervals: &[0, 5, 7] },
    ChordDef { name: "ADD9", intervals: &[0, 4, 7, 14] },
    ChordDef { name: "MIN9", intervals: &[0, 3, 7, 10, 14] },
    ChordDef { name: "MAJ9", intervals: &[0, 4, 7, 11, 14] },
    ChordDef { name: "DIM", intervals: &[0, 3, 6] },
    ChordDef { name: "DIM7", intervals: &[0, 3, 6, 9] },
    ChordDef { name: "AUG", intervals: &[0, 4, 8] },
    ChordDef { name: "6", intervals: &[0, 4, 7, 9] },
    ChordDef { name: "MIN6", intervals: &[0, 3, 7, 9] },
    ChordDef { name: "5", intervals: &[0, 7, 12] },
];

struct ProgressionDef {
    chords: [(i32, &'static str, &'static [i32]); 4],
}

const PROGRESSIONS: &[ProgressionDef] = &[
    ProgressionDef {
        chords: [(0, "", &[0, 4, 7]), (9, "m", &[0, 3, 7]), (2, "m", &[0, 3, 7]), (7, "7", &[0, 4, 7, 10])],
    },
    ProgressionDef {
        chords: [(0, "", &[0, 4, 7]), (7, "", &[0, 4, 7]), (9, "m", &[0, 3, 7]), (5, "", &[0, 4, 7])],
    },
    ProgressionDef {
        chords: [(2, "m7", &[0, 3, 7, 10]), (7, "7", &[0, 4, 7, 10]), (0, "maj7", &[0, 4, 7, 11]), (9, "m7", &[0, 3, 7, 10])],
    },
    ProgressionDef {
        chords: [(2, "m9", &[0, 3, 7, 10, 14]), (7, "7", &[0, 4, 7, 10]), (0, "maj9", &[0, 4, 7, 11, 14]), (9, "7", &[0, 4, 7, 10])],
    },
    ProgressionDef {
        chords: [(0, "m", &[0, 3, 7]), (8, "", &[0, 4, 7]), (3, "", &[0, 4, 7]), (10, "", &[0, 4, 7])],
    },
    ProgressionDef {
        chords: [(0, "m", &[0, 3, 7]), (10, "", &[0, 4, 7]), (8, "", &[0, 4, 7]), (7, "", &[0, 4, 7])],
    },
    ProgressionDef {
        chords: [(0, "maj7", &[0, 4, 7, 11]), (5, "maj7", &[0, 4, 7, 11]), (9, "m7", &[0, 3, 7, 10]), (7, "add9", &[0, 4, 7, 14])],
    },
    ProgressionDef {
        chords: [(5, "m7", &[0, 3, 7, 10]), (10, "7", &[0, 4, 7, 10]), (0, "maj7", &[0, 4, 7, 11]), (9, "7", &[0, 4, 7, 10])],
    },
    ProgressionDef {
        chords: [(0, "maj7", &[0, 4, 7, 11]), (2, "7", &[0, 4, 7, 10]), (2, "m7", &[0, 3, 7, 10]), (7, "7", &[0, 4, 7, 10])],
    },
    ProgressionDef {
        chords: [(0, "m", &[0, 3, 7]), (10, "", &[0, 4, 7]), (8, "", &[0, 4, 7]), (7, "7", &[0, 4, 7, 10])],
    },
];

fn progression_label(prog: &ProgressionDef, key_root: u8) -> String {
    let mut out = String::with_capacity(32);
    for (i, &(off, suf, _)) in prog.chords.iter().enumerate() {
        if i > 0 {
            out.push_str(" - ");
        }
        let n = NOTE_NAMES[((key_root as i32 + off).rem_euclid(12)) as usize];
        out.push_str(n);
        out.push_str(suf);
    }
    out
}

fn build_arp_sequence(pitches: &[u8], mode: u8, octaves: u8) -> Vec<u8> {
    let mut pool: Vec<u8> = Vec::new();
    let mut base = pitches.to_vec();
    base.sort_unstable();
    base.dedup();
    if base.is_empty() {
        return pool;
    }
    for oct in 0..octaves.clamp(1, 2) {
        for &p in &base {
            let shifted = (p as i32 + (oct as i32) * 12).clamp(24, 108) as u8;
            if !pool.contains(&shifted) {
                pool.push(shifted);
            }
        }
    }
    match mode {
        1 => {
            pool.reverse();
            pool
        }
        2 => {
            // Up-Down without duplicating endpoints
            let mut seq = pool.clone();
            if pool.len() > 2 {
                for &p in pool[1..pool.len() - 1].iter().rev() {
                    seq.push(p);
                }
            }
            seq
        }
        3 => {
            // Deterministic musical scramble
            let mut seq = pool.clone();
            let mut rng: u32 = 0x51A7_9E37 ^ (pool[0] as u32).wrapping_mul(2654435761);
            for i in (1..seq.len()).rev() {
                rng ^= rng << 13;
                rng ^= rng >> 17;
                rng ^= rng << 5;
                let j = (rng as usize) % (i + 1);
                seq.swap(i, j);
            }
            seq
        }
        _ => pool,
    }
}

#[inline]
fn is_black_key(midi: u8) -> bool {
    matches!(midi % 12, 1 | 3 | 6 | 8 | 10)
}

fn midi_note_label(midi: u8) -> String {
    let oct = (midi as i32 / 12) - 1;
    format!("{}{}", NOTE_NAMES[(midi % 12) as usize], oct)
}

#[inline]
fn rotate_pc_mask(mask: u16, root: u8) -> u16 {
    let r = (root % 12) as u32;
    ((mask >> r) | (mask << (12 - r))) & 0x0FFF
}

fn match_chord_mask(rel: u16, allow_power: bool) -> Option<&'static str> {
    match rel {
        // 3-note chords
        0b0000_1001_0001 => Some(""),       // 0, 4, 7  (maj)
        0b0000_1000_1001 => Some("m"),      // 0, 3, 7  (min)
        0b0000_1000_0101 => Some("sus2"),   // 0, 2, 7
        0b0000_1010_0001 => Some("sus4"),   // 0, 5, 7
        0b0000_0100_1001 => Some("dim"),    // 0, 3, 6
        0b0001_0001_0001 => Some("aug"),    // 0, 4, 8
        // 4-note chords
        0b1000_1001_0001 => Some("maj7"),   // 0, 4, 7, 11
        0b0100_1000_1001 => Some("m7"),     // 0, 3, 7, 10
        0b0100_1001_0001 => Some("7"),      // 0, 4, 7, 10
        0b0010_0100_1001 => Some("dim7"),   // 0, 3, 6, 9
        0b0100_0100_1001 => Some("m7b5"),   // 0, 3, 6, 10
        0b1000_1000_1001 => Some("mMaj7"),  // 0, 3, 7, 11
        0b0010_1001_0001 => Some("6"),      // 0, 4, 7, 9
        0b0010_1000_1001 => Some("m6"),     // 0, 3, 7, 9
        0b0000_1001_0101 => Some("add9"),   // 0, 2, 4, 7
        0b0000_1000_1101 => Some("madd9"),  // 0, 2, 3, 7
        0b0100_1010_0001 => Some("7sus4"),  // 0, 5, 7, 10
        0b0101_0001_0001 => Some("aug7"),   // 0, 4, 8, 10
        0b1001_0001_0001 => Some("maj7#5"), // 0, 4, 8, 11
        // 5-note chords
        0b1000_1001_0101 => Some("maj9"),   // 0, 2, 4, 7, 11
        0b0100_1000_1101 => Some("m9"),     // 0, 2, 3, 7, 10
        0b0100_1001_0101 => Some("9"),      // 0, 2, 4, 7, 10
        0b0010_1001_0101 => Some("6/9"),    // 0, 2, 4, 7, 9
        0b0010_1000_1101 => Some("m6/9"),   // 0, 2, 3, 7, 9
        0b1000_1011_0001 => Some("maj11"),  // 0, 4, 5, 7, 11
        0b0100_1010_1001 => Some("m11"),    // 0, 3, 5, 7, 10
        0b0100_1011_0001 => Some("11"),     // 0, 4, 5, 7, 10
        // 2-note power chord (root must be bass)
        0b0000_1000_0001 if allow_power => Some("5"), // 0, 7
        _ => None,
    }
}

/// Recognizes a chord from a set of simultaneously sounding MIDI pitches.
/// Returns `None` if the notes do not form a recognized chord.
pub fn detect_chord_name(pitches: &[u8]) -> Option<String> {
    if pitches.len() < 2 {
        return None;
    }
    let mut bass = u8::MAX;
    let mut mask: u16 = 0;
    for &p in pitches {
        if p < bass {
            bass = p;
        }
        mask |= 1u16 << (p % 12);
    }
    let n_pc = mask.count_ones();
    if !(2..=5).contains(&n_pc) {
        return None;
    }
    let bass_pc = bass % 12;

    // 1. Prefer root-position interpretation (bass note as root)
    if let Some(suf) = match_chord_mask(rotate_pc_mask(mask, bass_pc), true) {
        return Some(format!("{}{}", NOTE_NAMES[bass_pc as usize], suf));
    }

    // 2. Check inversions (slash chords) for 3+ distinct pitch classes
    if n_pc >= 3 {
        for r in 0..12u8 {
            if r == bass_pc || (mask & (1u16 << r)) == 0 {
                continue;
            }
            if let Some(suf) = match_chord_mask(rotate_pc_mask(mask, r), false) {
                return Some(format!(
                    "{}{}/{}",
                    NOTE_NAMES[r as usize],
                    suf,
                    NOTE_NAMES[bass_pc as usize]
                ));
            }
        }
    }
    None
}

/// Scans a MIDI clip's notes and returns `(start_step, chord_name)` for every recognized chord.
pub fn detect_clip_chords(notes: &[MidiNote], length_bars: usize) -> Vec<(u16, String)> {
    let max_steps = (length_bars.max(1) as u16).saturating_mul(MIDI_STEPS_PER_BAR);
    let mut onsets: Vec<u16> = notes
        .iter()
        .filter(|n| n.start_step < max_steps)
        .map(|n| n.start_step)
        .collect();
    onsets.sort_unstable();
    onsets.dedup();

    let mut result: Vec<(u16, String)> = Vec::new();
    let mut pitches: Vec<u8> = Vec::with_capacity(12);
    let mut prev_had_chord = false;

    for st in onsets {
        pitches.clear();
        let mut fresh_attacks = 0usize;
        for n in notes {
            if n.start_step <= st && st < n.start_step.saturating_add(n.len_steps) {
                pitches.push(n.pitch);
                if n.start_step == st {
                    fresh_attacks += 1;
                }
            }
        }
        if let Some(name) = detect_chord_name(&pitches) {
            let same_as_last = result.last().map(|(_, prev)| prev == &name).unwrap_or(false);
            if !same_as_last || !prev_had_chord || fresh_attacks >= 2 {
                result.push((st, name));
            }
            prev_had_chord = true;
        } else {
            prev_had_chord = false;
        }
    }
    result
}

/// Compact progression summary for clip headers (e.g. `"C - Am - Dm - G7"`).
pub fn format_clip_chords_summary(notes: &[MidiNote], length_bars: usize) -> Option<String> {
    let detected = detect_clip_chords(notes, length_bars);
    if detected.is_empty() {
        return None;
    }
    let mut out = String::new();
    let mut last: Option<&str> = None;
    for (_, name) in &detected {
        if last == Some(name.as_str()) {
            continue;
        }
        if !out.is_empty() {
            out.push_str(" - ");
        }
        out.push_str(name);
        last = Some(name.as_str());
    }
    if out.is_empty() { None } else { Some(out) }
}

fn arpeggiate_notes(source_notes: &[MidiNote], max_steps: usize, rate: u16, mode: u8, octaves: u8) -> Vec<MidiNote> {
    let rate = rate.max(1);
    let mut groups: BTreeMap<u16, (u16, Vec<u8>)> = BTreeMap::new();
    for n in source_notes {
        let entry = groups.entry(n.start_step).or_insert((n.len_steps, Vec::new()));
        entry.0 = entry.0.max(n.len_steps);
        entry.1.push(n.pitch);
    }
    if groups.is_empty() {
        return Vec::new();
    }
    let mut out_notes = Vec::new();
    let starts: Vec<u16> = groups.keys().copied().collect();
    for (gi, &st) in starts.iter().enumerate() {
        let (max_len, ref own_pitches) = groups[&st];
        // Also include any sustained notes from earlier steps that are still sounding at `st`
        let mut pitches = own_pitches.clone();
        for n in source_notes {
            if n.start_step < st && st < n.start_step.saturating_add(n.len_steps) && !pitches.contains(&n.pitch) {
                pitches.push(n.pitch);
            }
        }
        let span = if gi + 1 < starts.len() {
            (starts[gi + 1] - st).min(max_len).max(rate)
        } else {
            max_len.max(rate)
        };
        let seq = build_arp_sequence(&pitches, mode, octaves);
        if !seq.is_empty() {
            let mut cur = st;
            let mut idx = 0usize;
            while cur < st + span && (cur as usize) < max_steps {
                let nlen = rate.min((st + span) - cur).max(1);
                out_notes.push(MidiNote {
                    pitch: seq[idx % seq.len()],
                    start_step: cur,
                    len_steps: nlen,
                    velocity: 108,
                });
                cur += rate;
                idx += 1;
            }
        }
    }
    out_notes
}

impl FihhlabApp {
    fn stop_all_roll_audition(&mut self, track: usize) {
        if let Some(prev) = self.midi_audition_key.take() {
            self.send_cmd(TransportCmd::MidiAuditionNote { track, midi: prev, on: false });
        }
        if !self.midi_audition_chord.is_empty() {
            let notes: Vec<i32> = self.midi_audition_chord.drain(..).collect();
            for m in notes {
                self.send_cmd(TransportCmd::MidiAuditionNote { track, midi: m, on: false });
            }
        }
    }

    fn orchid_quality_short(&self) -> String {
        let full = self.roll_orchid.chord_name(60); // rooted at C
        let suf = full.strip_prefix('C').unwrap_or(&full);
        if suf.is_empty() {
            "MAJ".to_string()
        } else {
            suf.to_uppercase()
        }
    }

    fn roll_orchid_notes(&self, root_midi: i32) -> Vec<i32> {
        let mut notes = self.roll_orchid.build_voicing(root_midi);
        if self.roll_orchid.bass_on {
            let bass = OrchidState::compute_bass_midi(root_midi);
            if !notes.contains(&bass) {
                notes.push(bass);
                notes.sort_unstable();
            }
        }
        notes
    }

    fn draw_roll_orchid_matrix(&mut self, ui: &mut egui::Ui, track: usize, audition_on_click: bool) {
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 3.0);
            let cur_base = self.roll_orchid.effective_base_or_maj();
            let base_hints = ["Q", "W", "E", "T"];
            for (bi, b) in OrchidBase::ALL.iter().enumerate() {
                if self.te_pill_btn(ui, b.label(), cur_base == *b, TE_ORANGE, 38.0, 19.0)
                    .on_hover_text(format!("Key: {}", base_hints[bi]))
                    .clicked()
                {
                    self.roll_orchid.base_locked = Some(*b);
                    changed = true;
                }
            }
            ui.separator();
            let exts: [(&str, &str, bool, usize); 4] = [
                ("6", "Z", self.roll_orchid.ext_6_locked, 0),
                ("7", "X", self.roll_orchid.ext_m7_locked, 1),
                ("MAJ7", "C", self.roll_orchid.ext_maj7_locked, 2),
                ("9", "B", self.roll_orchid.ext_9_locked, 3),
            ];
            for (elbl, hint, on, idx) in exts {
                let w = if elbl.len() >= 4 { 42.0 } else { 30.0 };
                if self.te_pill_btn(ui, elbl, on, TE_CYAN, w, 19.0)
                    .on_hover_text(format!("Key: {}", hint))
                    .clicked()
                {
                    match idx {
                        0 => self.roll_orchid.ext_6_locked = !self.roll_orchid.ext_6_locked,
                        1 => self.roll_orchid.ext_m7_locked = !self.roll_orchid.ext_m7_locked,
                        2 => self.roll_orchid.ext_maj7_locked = !self.roll_orchid.ext_maj7_locked,
                        _ => self.roll_orchid.ext_9_locked = !self.roll_orchid.ext_9_locked,
                    }
                    changed = true;
                }
            }
            if self.te_pill_btn(ui, "CLR", false, TE_CORAL, 32.0, 19.0)
                .on_hover_text("Clear extensions (Key: D)")
                .clicked()
            {
                self.roll_orchid.ext_6_locked = false;
                self.roll_orchid.ext_m7_locked = false;
                self.roll_orchid.ext_maj7_locked = false;
                self.roll_orchid.ext_9_locked = false;
                changed = true;
            }
            ui.separator();
            if self.te_pill_btn(ui, "<", false, TE_AMBER, 20.0, 19.0)
                .on_hover_text("Prev Voicing (Key: Y)")
                .clicked()
            {
                self.roll_orchid.voicing = if self.roll_orchid.voicing == 0 { 8 } else { self.roll_orchid.voicing - 1 };
                changed = true;
            }
            ui.add_sized(
                Vec2::new(50.0, 19.0),
                egui::Label::new(
                    egui::RichText::new(self.roll_orchid.voicing_label())
                        .monospace()
                        .strong()
                        .size(9.0)
                        .color(TE_AMBER),
                ),
            );
            if self.te_pill_btn(ui, ">", false, TE_AMBER, 20.0, 19.0)
                .on_hover_text("Next Voicing (Key: U)")
                .clicked()
            {
                self.roll_orchid.voicing = (self.roll_orchid.voicing + 1) % 9;
                changed = true;
            }
            ui.separator();
            if self.te_pill_btn(ui, "BASS", self.roll_orchid.bass_on, TE_CORAL, 38.0, 19.0)
                .on_hover_text("Include lower-octave root bass note (like Orchid BASS)")
                .clicked()
            {
                self.roll_orchid.bass_on = !self.roll_orchid.bass_on;
                changed = true;
            }
            ui.separator();
            let q_lbl = self.orchid_quality_short();
            ui.label(
                egui::RichText::new(q_lbl)
                    .monospace()
                    .strong()
                    .size(10.0)
                    .color(TE_VIOLET),
            );
        });
        if changed && audition_on_click {
            self.stop_all_roll_audition(track);
            let base_midi = ((self.midi_base_octave + 1) * 12) + self.midi_chord_root as i32;
            for m in self.roll_orchid_notes(base_midi) {
                self.send_cmd(TransportCmd::MidiAuditionNote { track, midi: m, on: true });
                self.midi_audition_chord.push(m);
            }
        }
    }

    pub fn draw_midi_drawer(&mut self, ui: &mut egui::Ui, drawer_h: f32) {
        let th = self.theme();
        let track_count = self.telemetry.track_count.max(1);
        let active_t = self.telemetry.active_track.min(track_count - 1);
        let clips_arc = self.telemetry.midi_clips.clone();

        let active_clip_opt = self
            .selected_midi_clip_id
            .and_then(|id| clips_arc.iter().find(|c| c.id == id))
            .or_else(|| clips_arc.iter().find(|c| c.track == active_t))
            .cloned();

        let t = active_clip_opt
            .as_ref()
            .map(|c| c.track.min(track_count - 1))
            .unwrap_or(active_t);
        let t_col = TRACK_COLORS[t % MAX_TRACKS];

        // Omnichord is a strum-plate instrument; ensure MIDI Roll tracks always use a real polyphonic synth
        let mut cur_eng = self.telemetry.track_synth_engine[t];
        if cur_eng == SynthEngine::Omnichord && active_clip_opt.is_some() {
            cur_eng = SynthEngine::Juno106;
            let p0 = cur_eng.presets().first().map(|p| p.params).unwrap_or_else(|| cur_eng.default_params());
            self.send_cmd(TransportCmd::SetTrackSynth {
                track: t,
                engine: cur_eng,
                preset_idx: 0,
                params: p0,
            });
        }
        let presets = cur_eng.presets();
        let cur_pre_idx = (self.telemetry.track_synth_preset[t] as usize).min(presets.len().saturating_sub(1));
        let cur_pre_name = presets.get(cur_pre_idx).map(|p| p.name).unwrap_or("INIT");
        let track_name = self.telemetry.track_names[t].clone();
        let is_dragging_grid = self.midi_drawing_note.is_some()
            || self.midi_drag_resize.is_some()
            || self.midi_marquee_start.is_some()
            || self.midi_group_move_anchor.is_some();

        egui::Frame::new()
            .fill(th.panel)
            .stroke(Stroke::new(1.5, Color32::from_rgba_unmultiplied(t_col.r(), t_col.g(), t_col.b(), 155)))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(egui::Margin::symmetric(8, 6))
            .show(ui, |ui| {
                ui.set_min_height(drawer_h.max(185.0));
                ui.set_max_height(drawer_h.max(185.0));

                let Some(mc) = active_clip_opt else {
                    ui.horizontal(|ui| {
                        let (led_r, _) = ui.allocate_exact_size(Vec2::new(7.0, 7.0), Sense::hover());
                        ui.painter().circle_filled(led_r.center(), 3.5, t_col);
                        ui.label(egui::RichText::new(&track_name).monospace().strong().size(10.0).color(t_col));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if self.te_pill_btn(ui, "X", false, TE_CORAL, 22.0, 20.0).clicked() {
                                self.show_piano_roll = false;
                            }
                        });
                    });
                    ui.add_space(36.0);
                    ui.vertical_centered(|ui| {
                        if self.te_pill_btn(ui, "ADD MIDI CLIP", true, TE_MINT, 130.0, 26.0).clicked() {
                            let spb = ((60.0 / self.telemetry.bpm.max(40.0)) * 4.0 * self.sample_rate) as usize;
                            let start_bar = if spb > 0 { self.telemetry.playhead / spb } else { 0 };
                            self.send_cmd(TransportCmd::CreateMidiClip {
                                track: active_t,
                                start_bar,
                                length_bars: 4,
                            });
                        }
                    });
                    return;
                };

                let clip_id = mc.id;
                self.selected_midi_clip_id = Some(clip_id);
                let clip_bars = mc.length_bars.clamp(1, 256);
                let total_steps = clip_bars * (MIDI_STEPS_PER_BAR as usize);
                let is_auditioning = self.telemetry.midi_audition && self.telemetry.midi_audition_clip_id == Some(clip_id);

                // Piano Roll Orchid keys (zero conflict with TRACKS 1-0 / R / V):
                // Q W E T = DIM/MIN/MAJ/SUS | Z X C B = 6/7/MAJ7/9 | Y/U = Voicing | D = Clear | O = Toggle panel
                if !self.is_any_modal_open() && !ui.ctx().egui_wants_keyboard_input() {
                    let chords_open = self.midi_show_chords;
                    let (ctrl_next, ctrl_prev, shift_next, shift_prev, shift_up, shift_dn, ctrl_a, esc_pressed, toggle_chords_key, orc_keys) = ui.input(|i| {
                        let c = i.modifiers.ctrl;
                        let s = i.modifiers.shift;
                        let allow_orc = chords_open && !c && !i.modifiers.alt;
                        let ok = if allow_orc {
                            (
                                i.key_pressed(egui::Key::Q),
                                i.key_pressed(egui::Key::W),
                                i.key_pressed(egui::Key::E),
                                i.key_pressed(egui::Key::T),
                                i.key_pressed(egui::Key::Z),
                                i.key_pressed(egui::Key::X),
                                i.key_pressed(egui::Key::C),
                                i.key_pressed(egui::Key::B),
                                i.key_pressed(egui::Key::Y),
                                i.key_pressed(egui::Key::U),
                                i.key_pressed(egui::Key::D),
                            )
                        } else {
                            (false, false, false, false, false, false, false, false, false, false, false)
                        };
                        (
                            c && (i.key_pressed(egui::Key::ArrowRight) || i.key_pressed(egui::Key::ArrowUp)),
                            c && (i.key_pressed(egui::Key::ArrowLeft) || i.key_pressed(egui::Key::ArrowDown)),
                            s && !c && i.key_pressed(egui::Key::ArrowRight),
                            s && !c && i.key_pressed(egui::Key::ArrowLeft),
                            s && !c && i.key_pressed(egui::Key::ArrowUp),
                            s && !c && i.key_pressed(egui::Key::ArrowDown),
                            c && i.key_pressed(egui::Key::A),
                            i.key_pressed(egui::Key::Escape),
                            !c && !s && !i.modifiers.alt && i.key_pressed(egui::Key::O),
                            ok,
                        )
                    });
                    if toggle_chords_key {
                        self.midi_show_chords = !self.midi_show_chords;
                    }
                    if orc_keys.0 {
                        self.roll_orchid.base_locked = Some(OrchidBase::Dim);
                    } else if orc_keys.1 {
                        self.roll_orchid.base_locked = Some(OrchidBase::Min);
                    } else if orc_keys.2 {
                        self.roll_orchid.base_locked = Some(OrchidBase::Maj);
                    } else if orc_keys.3 {
                        self.roll_orchid.base_locked = Some(OrchidBase::Sus);
                    }
                    if orc_keys.4 {
                        self.roll_orchid.ext_6_locked = !self.roll_orchid.ext_6_locked;
                    }
                    if orc_keys.5 {
                        self.roll_orchid.ext_m7_locked = !self.roll_orchid.ext_m7_locked;
                    }
                    if orc_keys.6 {
                        self.roll_orchid.ext_maj7_locked = !self.roll_orchid.ext_maj7_locked;
                    }
                    if orc_keys.7 {
                        self.roll_orchid.ext_9_locked = !self.roll_orchid.ext_9_locked;
                    }
                    if orc_keys.8 {
                        self.roll_orchid.voicing = if self.roll_orchid.voicing == 0 { 8 } else { self.roll_orchid.voicing - 1 };
                    }
                    if orc_keys.9 {
                        self.roll_orchid.voicing = (self.roll_orchid.voicing + 1) % 9;
                    }
                    if orc_keys.10 {
                        self.roll_orchid.ext_6_locked = false;
                        self.roll_orchid.ext_m7_locked = false;
                        self.roll_orchid.ext_maj7_locked = false;
                        self.roll_orchid.ext_9_locked = false;
                    }
                    if ctrl_next {
                        self.roll_orchid.voicing = (self.roll_orchid.voicing + 1) % 9;
                    } else if ctrl_prev {
                        self.roll_orchid.voicing = if self.roll_orchid.voicing == 0 { 8 } else { self.roll_orchid.voicing - 1 };
                    } else if shift_next {
                        self.midi_arp_mode = (self.midi_arp_mode + 1) % 4;
                    } else if shift_prev {
                        self.midi_arp_mode = if self.midi_arp_mode == 0 { 3 } else { self.midi_arp_mode - 1 };
                    } else if shift_up {
                        // Faster arp rate: 1/4 (4) -> 1/8 (2) -> 1/16 (1)
                        self.midi_arp_rate = match self.midi_arp_rate {
                            4 => 2,
                            _ => 1,
                        };
                    } else if shift_dn {
                        // Slower arp rate: 1/16 (1) -> 1/8 (2) -> 1/4 (4)
                        self.midi_arp_rate = match self.midi_arp_rate {
                            1 => 2,
                            _ => 4,
                        };
                    } else if ctrl_a {
                        self.midi_selected_notes = mc.notes.iter().map(|n| (n.pitch, n.start_step)).collect();
                    } else if esc_pressed {
                        if !self.midi_selected_notes.is_empty() {
                            self.midi_selected_notes.clear();
                        } else if self.midi_show_chords {
                            self.midi_show_chords = false;
                        }
                    }
                }

                // Delete selected notes with Delete / Backspace
                if !self.midi_selected_notes.is_empty()
                    && !self.is_any_modal_open()
                    && ui.input(|i| i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace))
                {
                    let to_del: Vec<(u8, u16)> = self.midi_selected_notes.drain(..).collect();
                    for (p, s) in to_del {
                        self.send_cmd(TransportCmd::RemoveMidiClipNote {
                            clip_id,
                            pitch: p,
                            start_step: s,
                        });
                    }
                }

                // ── CLEAN COMPACT HEADER ──
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;

                    let (led_r, _) = ui.allocate_exact_size(Vec2::new(7.0, 7.0), Sense::hover());
                    ui.painter().circle_filled(led_r.center(), 3.5, t_col);
                    ui.label(
                        egui::RichText::new(format!("{} · {}", track_name, mc.name))
                            .monospace()
                            .strong()
                            .size(10.0)
                            .color(t_col),
                    );

                    // Synced instrument badge -> opens SYNTH
                    let short_pre: String = cur_pre_name.chars().take(13).collect();
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new(format!("{} · {}", cur_eng.label(), short_pre))
                                    .monospace()
                                    .size(9.0)
                                    .color(TE_CYAN),
                            )
                            .fill(th.surface)
                            .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(TE_CYAN.r(), TE_CYAN.g(), TE_CYAN.b(), 110)))
                            .corner_radius(4.0)
                            .min_size(Vec2::new(84.0, 20.0)),
                        )
                        .clicked()
                    {
                        self.send_cmd(TransportCmd::SelectTrack(t));
                        self.switch_tab(ScreenTab::Synth);
                    }

                    ui.separator();

                    for &(div, lbl) in &[(4u16, "1/4"), (2, "1/8"), (1, "1/16")] {
                        if self.te_pill_btn(ui, lbl, self.midi_grid_div == div, TE_AMBER, 30.0, 20.0).clicked() {
                            self.midi_grid_div = div;
                        }
                    }

                    ui.separator();

                    if self.te_pill_btn(ui, "-", false, TE_CYAN, 20.0, 20.0).clicked() {
                        self.midi_zoom = (self.midi_zoom / 1.25).clamp(0.4, 4.0);
                    }
                    ui.label(
                        egui::RichText::new(format!("{}%", (self.midi_zoom * 100.0).round() as i32))
                            .monospace()
                            .size(9.0)
                            .color(th.text_muted),
                    );
                    if self.te_pill_btn(ui, "+", false, TE_CYAN, 20.0, 20.0).clicked() {
                        self.midi_zoom = (self.midi_zoom * 1.25).clamp(0.4, 4.0);
                    }

                    ui.separator();

                    let chord_lbl = format!("CHORDS · {}", self.orchid_quality_short());
                    if self.te_pill_btn(ui, &chord_lbl, self.midi_show_chords, TE_VIOLET, 96.0, 20.0)
                        .on_hover_text("Toggle Chords (O) | Q W E T Type | Z X C B Ext | Y/U Voice")
                        .clicked()
                    {
                        self.midi_show_chords = !self.midi_show_chords;
                    }

                    // Right actions
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        if self.te_pill_btn(ui, "X", false, TE_CORAL, 22.0, 20.0).clicked() && !is_dragging_grid {
                            self.stop_all_roll_audition(t);
                            self.show_piano_roll = false;
                            if self.telemetry.midi_audition {
                                self.send_cmd(TransportCmd::SetMidiAudition { active: false, clip_id });
                            }
                        }
                        if self.te_pill_btn(ui, "CLR", false, TE_CORAL, 32.0, 20.0).clicked() {
                            self.midi_selected_notes.clear();
                            self.send_cmd(TransportCmd::ClearMidiClip { clip_id });
                        }
                        if self.te_pill_btn(ui, "+ NEW", false, TE_MINT, 46.0, 20.0).clicked() {
                            self.midi_selected_notes.clear();
                            self.send_cmd(TransportCmd::CreateMidiClip {
                                track: t,
                                start_bar: mc.start_bar + mc.total_bars(),
                                length_bars: 4,
                            });
                        }
                        if self.te_pill_btn(ui, if is_auditioning { "STOP" } else { "PLAY" }, is_auditioning, TE_ORANGE, 44.0, 20.0).clicked() {
                            self.send_cmd(TransportCmd::SetMidiAudition { active: !is_auditioning, clip_id });
                        }
                        if self.te_pill_btn(ui, "+", false, th.text_muted, 20.0, 20.0).clicked() {
                            self.midi_base_octave = (self.midi_base_octave + 1).min(5);
                        }
                        ui.label(egui::RichText::new(format!("C{}", self.midi_base_octave)).monospace().size(9.0).color(th.text_muted));
                        if self.te_pill_btn(ui, "-", false, th.text_muted, 20.0, 20.0).clicked() {
                            self.midi_base_octave = (self.midi_base_octave - 1).max(1);
                        }
                    });
                });

                // ── CHORD / PROG / ARP STRIP (100% English, intuitive) ──
                if self.midi_show_chords {
                    ui.add_space(4.0);
                    egui::Frame::new()
                        .fill(th.surface)
                        .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(TE_VIOLET.r(), TE_VIOLET.g(), TE_VIOLET.b(), 120)))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(egui::Margin::symmetric(6, 4))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                if self.te_pill_btn(ui, "CHORD", self.midi_chord_tab == 0, TE_VIOLET, 52.0, 19.0).clicked() {
                                    self.midi_chord_tab = 0;
                                }
                                if self.te_pill_btn(ui, "PROG", self.midi_chord_tab == 1, TE_AMBER, 48.0, 19.0).clicked() {
                                    self.midi_chord_tab = 1;
                                }
                                if self.te_pill_btn(ui, "ARP", self.midi_chord_tab == 2, TE_MINT, 44.0, 19.0).clicked() {
                                    self.midi_chord_tab = 2;
                                }

                                if self.midi_chord_tab == 0 {
                                    ui.separator();
                                    ui.label(
                                        egui::RichText::new("Q W E T: TYPE · Z X C B: EXT · Y/U: VOICE · CTRL+CLICK: CHORD")
                                            .monospace()
                                            .size(8.5)
                                            .color(th.text_muted),
                                    );
                                } else if self.midi_chord_tab == 1 {
                                    ui.separator();
                                    ui.label(egui::RichText::new("KEY").monospace().size(8.5).color(th.text_muted));
                                    for (ri, &rname) in NOTE_NAMES.iter().enumerate() {
                                        if self.te_pill_btn(ui, rname, self.midi_chord_root as usize == ri, TE_CYAN, 22.0, 19.0).clicked() {
                                            self.midi_chord_root = ri as u8;
                                        }
                                    }
                                } else {
                                    ui.separator();
                                    ui.label(
                                        egui::RichText::new("SHIFT+CLICK: ARP  |  ←/→: MODE  |  ↑/↓: RATE")
                                            .monospace()
                                            .size(8.5)
                                            .color(TE_MINT),
                                    );
                                }
                            });

                            ui.add_space(3.0);

                            if self.midi_chord_tab == 0 {
                                self.draw_roll_orchid_matrix(ui, t, true);
                            } else if self.midi_chord_tab == 1 {
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 3.0);
                                    for prog in PROGRESSIONS {
                                        let lbl = progression_label(prog, self.midi_chord_root);
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    egui::RichText::new(lbl)
                                                        .monospace()
                                                        .size(8.5)
                                                        .color(th.text_primary),
                                                )
                                                .fill(th.surface_alt)
                                                .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(TE_AMBER.r(), TE_AMBER.g(), TE_AMBER.b(), 120)))
                                                .corner_radius(4.0)
                                                .min_size(Vec2::new(10.0, 19.0)),
                                            )
                                            .clicked()
                                        {
                                            let steps_per_chord = ((clip_bars.min(4) as u16) * MIDI_STEPS_PER_BAR / 4).max(4);
                                            let key_base = ((self.midi_base_octave + 1) * 12) + self.midi_chord_root as i32;
                                            let mut new_notes = Vec::new();
                                            for (ci, &(root_off, _, intervals)) in prog.chords.iter().enumerate() {
                                                let st = (ci as u16) * steps_per_chord;
                                                for &iv in intervals {
                                                    let p = (key_base + root_off + iv).clamp(24, 108) as u8;
                                                    new_notes.push(MidiNote {
                                                        pitch: p,
                                                        start_step: st,
                                                        len_steps: steps_per_chord,
                                                        velocity: 108,
                                                    });
                                                }
                                            }
                                            self.midi_selected_notes.clear();
                                            self.send_cmd(TransportCmd::ReplaceMidiClipNotes { clip_id, notes: new_notes });
                                            self.send_cmd(TransportCmd::SetMidiAudition { active: true, clip_id });
                                        }
                                    }
                                });
                            } else {
                                // Orchid-style combinable chord + voicing matrix for ARP (1-4 Type, Q-R Ext, 5/6 Voice)
                                self.draw_roll_orchid_matrix(ui, t, false);
                                ui.add_space(3.0);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    for &(r, lbl) in &[(1u16, "1/16"), (2, "1/8"), (4, "1/4")] {
                                        if self.te_pill_btn(ui, lbl, self.midi_arp_rate == r, TE_CYAN, 32.0, 19.0).clicked() {
                                            self.midi_arp_rate = r;
                                        }
                                    }

                                    ui.separator();

                                    for &(m, lbl) in &[(0u8, "UP"), (1, "DOWN"), (2, "UP-DN"), (3, "RAND")] {
                                        if self.te_pill_btn(ui, lbl, self.midi_arp_mode == m, TE_AMBER, 42.0, 19.0).clicked() {
                                            self.midi_arp_mode = m;
                                        }
                                    }

                                    ui.separator();

                                    for &(oct, lbl) in &[(1u8, "1 OCT"), (2, "2 OCT")] {
                                        if self.te_pill_btn(ui, lbl, self.midi_arp_octaves == oct, TE_VIOLET, 40.0, 19.0).clicked() {
                                            self.midi_arp_octaves = oct;
                                        }
                                    }

                                    ui.separator();

                                    // Convert existing chords in current clip into an arpeggio
                                    if self.te_pill_btn(ui, "ARP CLIP", true, TE_MINT, 64.0, 19.0)
                                        .on_hover_text("Arpeggiate chords in this clip")
                                        .clicked()
                                    {
                                        let out_notes = arpeggiate_notes(
                                            &mc.notes,
                                            total_steps,
                                            self.midi_arp_rate,
                                            self.midi_arp_mode,
                                            self.midi_arp_octaves,
                                        );
                                        if !out_notes.is_empty() {
                                            self.midi_selected_notes.clear();
                                            self.send_cmd(TransportCmd::ReplaceMidiClipNotes { clip_id, notes: out_notes });
                                            self.send_cmd(TransportCmd::SetMidiAudition { active: true, clip_id });
                                        }
                                    }

                                    // Arpeggiate from another MIDI clip in the project
                                    let other_clips: Vec<&MidiClip> = clips_arc
                                        .iter()
                                        .filter(|c| c.id != clip_id && !c.notes.is_empty())
                                        .collect();
                                    if !other_clips.is_empty() {
                                        ui.separator();
                                        let sel_src_id = self
                                            .midi_arp_source_clip
                                            .filter(|id| other_clips.iter().any(|c| c.id == *id))
                                            .unwrap_or(other_clips[0].id);
                                        self.midi_arp_source_clip = Some(sel_src_id);

                                        let sel_clip = other_clips.iter().find(|c| c.id == sel_src_id).copied().unwrap_or(other_clips[0]);
                                        let sel_trk = self.telemetry.track_names.get(sel_clip.track).map(|s| s.as_str()).unwrap_or("TRK");
                                        let sel_lbl = format!("{} · {}", sel_trk, sel_clip.name);

                                        egui::ComboBox::from_id_salt(("midi_arp_src_combo", clip_id))
                                            .width(126.0)
                                            .selected_text(
                                                egui::RichText::new(sel_lbl)
                                                    .monospace()
                                                    .size(8.5)
                                                    .color(TE_CYAN),
                                            )
                                            .show_ui(ui, |ui| {
                                                for oc in &other_clips {
                                                    let tname = self.telemetry.track_names.get(oc.track).map(|s| s.as_str()).unwrap_or("TRK");
                                                    let item_lbl = if let Some(chords) = format_clip_chords_summary(&oc.notes, oc.length_bars) {
                                                        let short_c: String = chords.chars().take(24).collect();
                                                        format!("{} · {} ({})", tname, oc.name, short_c)
                                                    } else {
                                                        format!("{} · {}", tname, oc.name)
                                                    };
                                                    if ui.selectable_label(sel_src_id == oc.id, egui::RichText::new(item_lbl).monospace().size(8.5)).clicked() {
                                                        self.midi_arp_source_clip = Some(oc.id);
                                                    }
                                                }
                                            });

                                        if self.te_pill_btn(ui, "ARP FROM", true, TE_CYAN, 66.0, 19.0)
                                            .on_hover_text("Generate arpeggio in this clip from the selected source clip")
                                            .clicked()
                                        {
                                            if let Some(src) = other_clips.iter().find(|c| c.id == sel_src_id) {
                                                let out_notes = arpeggiate_notes(
                                                    &src.notes,
                                                    total_steps,
                                                    self.midi_arp_rate,
                                                    self.midi_arp_mode,
                                                    self.midi_arp_octaves,
                                                );
                                                if !out_notes.is_empty() {
                                                    self.midi_selected_notes.clear();
                                                    self.send_cmd(TransportCmd::ReplaceMidiClipNotes { clip_id, notes: out_notes });
                                                    self.send_cmd(TransportCmd::SetMidiAudition { active: true, clip_id });
                                                }
                                            }
                                        }
                                    }
                                });
                            }
                        });
                }

                ui.add_space(5.0);

                // ── FULL-CLIP-LENGTH PIANO ROLL WITH PINNED KEYS + ZOOM + MULTI-SELECT ──
                let visible_rows: usize = 24;
                let low_midi: i32 = ((self.midi_base_octave + 1) * 12).clamp(24, 84);
                let high_midi: i32 = low_midi + visible_rows as i32 - 1;

                let avail_w = ui.available_width().max(320.0);
                let avail_h = ui.available_height().max(110.0);
                let ruler_h = 22.0;
                let keys_w = 58.0;
                let view_grid_w = (avail_w - keys_w).max(200.0);
                let scrollbar_pad = if clip_bars > 4 || self.midi_zoom > 1.01 { 12.0 } else { 0.0 };
                let grid_h = (avail_h - ruler_h - scrollbar_pad).max(86.0);
                let row_h = grid_h / visible_rows as f32;

                let base_bar_w = (view_grid_w / 4.0) * self.midi_zoom;
                let content_grid_w = (base_bar_w * clip_bars as f32).max(view_grid_w);
                let step_w = content_grid_w / total_steps as f32;

                let (pointer_down, ctrl_held, shift_held, alt_held) = ui.input(|i| {
                    (
                        i.pointer.primary_down(),
                        i.modifiers.ctrl,
                        i.modifiers.shift,
                        i.modifiers.alt,
                    )
                });

                let mut hovered_midi: Option<u8> = None;
                let outer_rect = ui.allocate_exact_size(Vec2::new(avail_w, avail_h), Sense::hover()).0;
                let keys_col_rect = Rect::from_min_size(outer_rect.min, Vec2::new(keys_w, ruler_h + grid_h));
                let scroll_col_rect = Rect::from_min_size(
                    Pos2::new(outer_rect.min.x + keys_w, outer_rect.min.y),
                    Vec2::new(view_grid_w, avail_h),
                );

                // 1. RIGHT SCROLLABLE GRID
                ui.scope_builder(
                    egui::UiBuilder::new()
                        .max_rect(scroll_col_rect)
                        .layout(egui::Layout::top_down(egui::Align::LEFT)),
                    |ui| {
                        ui.set_clip_rect(scroll_col_rect);
                        egui::ScrollArea::horizontal()
                            .id_salt(("midi_roll_hscroll", clip_id))
                            .max_width(view_grid_w)
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                let (canvas_rect, resp) = ui.allocate_exact_size(
                                    Vec2::new(content_grid_w, ruler_h + grid_h),
                                    Sense::click_and_drag(),
                                );

                                if resp.hovered() {
                                    let scroll_y = ui.input(|i| i.smooth_scroll_delta.y);
                                    if ctrl_held && scroll_y.abs() > 2.0 {
                                        let factor = if scroll_y > 0.0 { 1.12 } else { 1.0 / 1.12 };
                                        self.midi_zoom = (self.midi_zoom * factor).clamp(0.4, 4.0);
                                    } else if !ctrl_held && scroll_y > 16.0 {
                                        self.midi_base_octave = (self.midi_base_octave + 1).min(5);
                                    } else if !ctrl_held && scroll_y < -16.0 {
                                        self.midi_base_octave = (self.midi_base_octave - 1).max(1);
                                    }
                                }

                                let painter = ui.painter_at(canvas_rect);
                                let ruler_rect = Rect::from_min_size(canvas_rect.min, Vec2::new(content_grid_w, ruler_h));
                                let grid_rect = Rect::from_min_size(
                                    Pos2::new(canvas_rect.min.x, canvas_rect.min.y + ruler_h),
                                    Vec2::new(content_grid_w, grid_h),
                                );

                                painter.rect_filled(canvas_rect, CornerRadius::ZERO, TE_OLED_BG);
                                let hover_pos = resp.hover_pos();
                                if let Some(hp) = hover_pos {
                                    if grid_rect.contains(hp) {
                                        let r = ((hp.y - grid_rect.min.y) / row_h).floor().clamp(0.0, (visible_rows - 1) as f32) as i32;
                                        hovered_midi = Some((high_midi - r) as u8);
                                    }
                                }

                                // Bar ruler + alternating bar shading
                                painter.rect_filled(ruler_rect, CornerRadius::ZERO, th.surface_alt);
                                for bar in 0..clip_bars {
                                    let bx0 = grid_rect.min.x + (bar * 16) as f32 * step_w;
                                    let bx1 = grid_rect.min.x + ((bar + 1) * 16) as f32 * step_w;
                                    if bar % 2 == 1 {
                                        let shade = if th.dark {
                                            Color32::from_rgba_unmultiplied(255, 255, 255, 7)
                                        } else {
                                            Color32::from_rgba_unmultiplied(0, 0, 0, 10)
                                        };
                                        painter.rect_filled(
                                            Rect::from_min_max(Pos2::new(bx0, grid_rect.min.y), Pos2::new(bx1, grid_rect.max.y)),
                                            CornerRadius::ZERO,
                                            shade,
                                        );
                                    }
                                    painter.text(
                                        Pos2::new(bx0 + 6.0, ruler_rect.center().y),
                                        egui::Align2::LEFT_CENTER,
                                        format!("{}", mc.start_bar + bar + 1),
                                        FontId::monospace(9.0),
                                        th.text_muted,
                                    );
                                }

                                // Real-time detected chord badges along the ruler
                                let detected_chords = detect_clip_chords(&mc.notes, clip_bars);
                                for (ci, (st, cname)) in detected_chords.iter().enumerate() {
                                    let cx = grid_rect.min.x + (*st as f32) * step_w;
                                    let next_x = detected_chords
                                        .get(ci + 1)
                                        .map(|(nst, _)| grid_rect.min.x + (*nst as f32) * step_w)
                                        .unwrap_or(grid_rect.max.x);
                                    // Offset past bar number when chord starts on a bar boundary
                                    let pad_x = if st % 16 == 0 { 22.0 } else { 4.0 };
                                    let bx = cx + pad_x;
                                    let avail_badge_w = (next_x - bx - 4.0).max(0.0);
                                    let badge_w = (cname.len() as f32 * 6.2 + 10.0).min(avail_badge_w);
                                    if badge_w >= 20.0 {
                                        let badge_rect = Rect::from_min_size(
                                            Pos2::new(bx, ruler_rect.min.y + 3.0),
                                            Vec2::new(badge_w, ruler_h - 6.0),
                                        );
                                        painter.rect_filled(
                                            badge_rect,
                                            CornerRadius::same(3),
                                            Color32::from_rgba_unmultiplied(TE_VIOLET.r(), TE_VIOLET.g(), TE_VIOLET.b(), if th.dark { 58 } else { 42 }),
                                        );
                                        painter.rect_stroke(
                                            badge_rect,
                                            CornerRadius::same(3),
                                            Stroke::new(1.0, Color32::from_rgba_unmultiplied(TE_VIOLET.r(), TE_VIOLET.g(), TE_VIOLET.b(), 155)),
                                            StrokeKind::Inside,
                                        );
                                        let max_chars = ((badge_w - 6.0) / 6.0).floor().max(1.0) as usize;
                                        let disp: String = cname.chars().take(max_chars).collect();
                                        painter.text(
                                            badge_rect.center(),
                                            egui::Align2::CENTER_CENTER,
                                            disp,
                                            FontId::monospace(8.5),
                                            if th.dark { Color32::from_rgb(235, 224, 255) } else { Color32::from_rgb(65, 32, 125) },
                                        );
                                    }
                                }

                                // Horizontal note rows
                                for r in 0..visible_rows {
                                    let midi = (high_midi - r as i32) as u8;
                                    let y0 = grid_rect.min.y + r as f32 * row_h;
                                    let row_rect = Rect::from_min_size(Pos2::new(grid_rect.min.x, y0), Vec2::new(content_grid_w, row_h));
                                    let black = is_black_key(midi);
                                    let is_c = midi % 12 == 0;
                                    let is_f = midi % 12 == 5;
                                    let is_hov = hovered_midi == Some(midi);

                                    let row_bg = if is_hov {
                                        Color32::from_rgba_unmultiplied(t_col.r(), t_col.g(), t_col.b(), if th.dark { 22 } else { 32 })
                                    } else if black {
                                        if th.dark { Color32::from_rgba_unmultiplied(8, 9, 12, 220) } else { Color32::from_rgba_unmultiplied(208, 212, 220, 220) }
                                    } else if th.dark {
                                        Color32::from_rgba_unmultiplied(22, 24, 30, 180)
                                    } else {
                                        Color32::from_rgba_unmultiplied(238, 241, 246, 220)
                                    };
                                    painter.rect_filled(row_rect, CornerRadius::ZERO, row_bg);

                                    let line_col = if is_c {
                                        Color32::from_rgba_unmultiplied(t_col.r(), t_col.g(), t_col.b(), 85)
                                    } else if is_f {
                                        Color32::from_rgba_unmultiplied(120, 130, 145, 50)
                                    } else {
                                        Color32::from_rgba_unmultiplied(80, 88, 100, 26)
                                    };
                                    painter.line_segment(
                                        [Pos2::new(grid_rect.min.x, y0 + row_h), Pos2::new(grid_rect.max.x, y0 + row_h)],
                                        Stroke::new(if is_c { 1.0 } else { 0.5 }, line_col),
                                    );
                                }

                                // Vertical grid lines
                                for st in 0..=total_steps {
                                    let x = grid_rect.min.x + st as f32 * step_w;
                                    let (w, col) = if st % 16 == 0 {
                                        (1.2, Color32::from_rgba_unmultiplied(180, 190, 205, 110))
                                    } else if st % 4 == 0 {
                                        (0.9, Color32::from_rgba_unmultiplied(130, 140, 155, 65))
                                    } else {
                                        (0.45, Color32::from_rgba_unmultiplied(90, 100, 115, 32))
                                    };
                                    painter.line_segment([Pos2::new(x, grid_rect.min.y), Pos2::new(x, grid_rect.max.y)], Stroke::new(w, col));
                                }

                                // Hover ghost preview (Shift = mint arp ghost; Ctrl = violet chord ghost; normal = single note ghost)
                                if !pointer_down && !alt_held {
                                    if let Some(pos) = hover_pos {
                                        if grid_rect.contains(pos) {
                                            let row = ((pos.y - grid_rect.min.y) / row_h).floor().clamp(0.0, (visible_rows - 1) as f32) as i32;
                                            let pitch = (high_midi - row) as u8;
                                            let raw_step = ((pos.x - grid_rect.min.x) / step_w).floor().clamp(0.0, (total_steps - 1) as f32) as u16;
                                            let snap = self.midi_grid_div.max(1);
                                            let snapped = (raw_step / snap) * snap;

                                            if shift_held {
                                                let rate = self.midi_arp_rate.max(1);
                                                let pitches: Vec<u8> = self
                                                    .roll_orchid_notes(pitch as i32)
                                                    .into_iter()
                                                    .map(|m| m.clamp(24, 108) as u8)
                                                    .collect();
                                                let seq = build_arp_sequence(&pitches, self.midi_arp_mode, self.midi_arp_octaves);
                                                if !seq.is_empty() {
                                                    let arp_span: u16 = MIDI_STEPS_PER_BAR; // 1 bar of arpeggio per click
                                                    let mut cur = snapped;
                                                    let mut idx = 0usize;
                                                    while cur < snapped + arp_span && (cur as usize) < total_steps {
                                                        let cp = seq[idx % seq.len()] as i32;
                                                        if cp >= low_midi && cp <= high_midi {
                                                            let crow = (high_midi - cp) as usize;
                                                            let gx0 = grid_rect.min.x + cur as f32 * step_w + 1.0;
                                                            let gw = (rate as f32 * step_w - 2.0).max(4.0);
                                                            let gy0 = grid_rect.min.y + crow as f32 * row_h + 1.0;
                                                            let gr = Rect::from_min_size(Pos2::new(gx0, gy0), Vec2::new(gw, (row_h - 2.0).max(4.0)));
                                                            painter.rect_filled(gr, CornerRadius::same(3), Color32::from_rgba_unmultiplied(TE_MINT.r(), TE_MINT.g(), TE_MINT.b(), 68));
                                                            painter.rect_stroke(gr, CornerRadius::same(3), Stroke::new(1.0, TE_MINT), StrokeKind::Inside);
                                                        }
                                                        cur += rate;
                                                        idx += 1;
                                                    }
                                                }
                                            } else if ctrl_held {
                                                let gw = (self.midi_note_len.max(snap).max(4) as f32 * step_w - 2.0).max(6.0);
                                                let gx0 = grid_rect.min.x + snapped as f32 * step_w + 1.0;
                                                for cp in self.roll_orchid_notes(pitch as i32) {
                                                    if cp >= low_midi && cp <= high_midi {
                                                        let crow = (high_midi - cp) as usize;
                                                        let gy0 = grid_rect.min.y + crow as f32 * row_h + 1.0;
                                                        let gr = Rect::from_min_size(Pos2::new(gx0, gy0), Vec2::new(gw, (row_h - 2.0).max(4.0)));
                                                        painter.rect_filled(gr, CornerRadius::same(4), Color32::from_rgba_unmultiplied(TE_VIOLET.r(), TE_VIOLET.g(), TE_VIOLET.b(), 68));
                                                        painter.rect_stroke(gr, CornerRadius::same(4), Stroke::new(1.0, TE_VIOLET), StrokeKind::Inside);
                                                    }
                                                }
                                            } else {
                                                let occupied = mc.notes.iter().any(|n| n.pitch == pitch && raw_step >= n.start_step && raw_step < n.start_step + n.len_steps);
                                                if !occupied {
                                                    let gx0 = grid_rect.min.x + snapped as f32 * step_w + 1.0;
                                                    let gw = (self.midi_note_len.max(snap) as f32 * step_w - 2.0).max(5.0);
                                                    let gy0 = grid_rect.min.y + row as f32 * row_h + 1.0;
                                                    let gr = Rect::from_min_size(Pos2::new(gx0, gy0), Vec2::new(gw, (row_h - 2.0).max(4.0)));
                                                    painter.rect_filled(gr, CornerRadius::same(4), Color32::from_rgba_unmultiplied(t_col.r(), t_col.g(), t_col.b(), 52));
                                                    painter.rect_stroke(gr, CornerRadius::same(4), Stroke::new(1.0, Color32::from_rgba_unmultiplied(t_col.r(), t_col.g(), t_col.b(), 150)), StrokeKind::Inside);
                                                }
                                            }
                                        }
                                    }
                                }

                                // Draw notes (with bright white border if multi-selected; skip notes past non-destructive trim!)
                                let has_selected = !self.midi_selected_notes.is_empty();
                                let max_step_u16 = total_steps as u16;
                                for n in &mc.notes {
                                    if n.start_step >= max_step_u16 {
                                        continue;
                                    }
                                    let p_i32 = n.pitch as i32;
                                    if p_i32 < low_midi || p_i32 > high_midi {
                                        continue;
                                    }
                                    let row = (high_midi - p_i32) as usize;
                                    let vis_len = n.len_steps.min(max_step_u16 - n.start_step);
                                    let x0 = grid_rect.min.x + n.start_step as f32 * step_w + 1.0;
                                    let nw = (vis_len as f32 * step_w - 2.0).max(6.0);
                                    let y0 = grid_rect.min.y + row as f32 * row_h + 1.0;
                                    let nh = (row_h - 2.0).max(5.0);
                                    let nr = Rect::from_min_size(Pos2::new(x0, y0), Vec2::new(nw, nh));
                                    let is_sel = has_selected && self.midi_selected_notes.contains(&(n.pitch, n.start_step));

                                    painter.rect_filled(nr, CornerRadius::same(4), t_col);
                                    painter.rect_filled(
                                        Rect::from_min_size(Pos2::new(nr.min.x + 1.0, nr.min.y + 1.0), Vec2::new((nw - 2.0).max(1.0), (nh * 0.35).max(1.5))),
                                        CornerRadius { nw: 3, ne: 3, sw: 0, se: 0 },
                                        Color32::from_rgba_unmultiplied(255, 255, 255, if is_sel { 115 } else { 65 }),
                                    );
                                    painter.rect_stroke(
                                        nr,
                                        CornerRadius::same(4),
                                        Stroke::new(if is_sel { 1.8 } else { 1.0 }, if is_sel { Color32::WHITE } else { Color32::from_rgba_unmultiplied(0, 0, 0, 110) }),
                                        StrokeKind::Inside,
                                    );
                                    painter.line_segment(
                                        [Pos2::new(nr.max.x - 3.5, nr.min.y + 2.5), Pos2::new(nr.max.x - 3.5, nr.max.y - 2.5)],
                                        Stroke::new(1.4, Color32::from_rgba_unmultiplied(0, 0, 0, 120)),
                                    );
                                    if nw >= 22.0 && nh >= 9.0 {
                                        painter.text(
                                            Pos2::new(nr.min.x + 4.5, nr.center().y),
                                            egui::Align2::LEFT_CENTER,
                                            midi_note_label(n.pitch),
                                            FontId::monospace(8.0),
                                            Color32::from_rgb(12, 14, 18),
                                        );
                                    }
                                }

                                // Marquee selection box overlay
                                if let Some(m0) = self.midi_marquee_start {
                                    if let Some(m1) = resp.interact_pointer_pos() {
                                        let mrect = Rect::from_two_pos(m0, m1).intersect(grid_rect);
                                        painter.rect_filled(mrect, CornerRadius::same(2), Color32::from_rgba_unmultiplied(TE_CYAN.r(), TE_CYAN.g(), TE_CYAN.b(), 36));
                                        painter.rect_stroke(mrect, CornerRadius::same(2), Stroke::new(1.2, TE_CYAN), StrokeKind::Inside);
                                    }
                                }

                                // REAL Timeline Playhead
                                let live_step: Option<usize> = if is_auditioning {
                                    self.telemetry.midi_audition_step
                                } else if self.telemetry.is_playing {
                                    let spb = ((60.0 / self.telemetry.bpm.max(40.0)) * 4.0 * self.sample_rate) as usize;
                                    if spb >= 16 {
                                        let cur_bar = self.telemetry.playhead / spb;
                                        if cur_bar >= mc.start_bar && cur_bar < mc.start_bar + mc.total_bars() {
                                            let rel_bar = (cur_bar - mc.start_bar) % clip_bars;
                                            let step_in_bar = ((self.telemetry.playhead % spb) * 16) / spb;
                                            Some(rel_bar * 16 + step_in_bar)
                                        } else {
                                            None
                                        }
                                    } else {
                                        None
                                    }
                                } else {
                                    None
                                };
                                if let Some(st) = live_step {
                                    if st < total_steps {
                                        let px = grid_rect.min.x + st as f32 * step_w;
                                        painter.line_segment(
                                            [Pos2::new(px, ruler_rect.min.y), Pos2::new(px, grid_rect.max.y)],
                                            Stroke::new(2.0, TE_ORANGE),
                                        );
                                        painter.circle_filled(Pos2::new(px, ruler_rect.max.y - 3.0), 3.5, TE_ORANGE);
                                    }
                                }

                                // Hover resize cursor
                                if let Some(pos) = hover_pos {
                                    if grid_rect.contains(pos) {
                                        let row = ((pos.y - grid_rect.min.y) / row_h).floor().clamp(0.0, (visible_rows - 1) as f32) as i32;
                                        let pitch = (high_midi - row) as u8;
                                        let raw_step = ((pos.x - grid_rect.min.x) / step_w).floor().clamp(0.0, (total_steps - 1) as f32) as u16;
                                        if let Some(hn) = mc.notes.iter().find(|n| n.pitch == pitch && raw_step >= n.start_step && raw_step < n.start_step + n.len_steps) {
                                            let note_right_x = grid_rect.min.x + (hn.start_step + hn.len_steps) as f32 * step_w;
                                            if (note_right_x - pos.x).abs() <= 9.0 {
                                                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                                            }
                                        }
                                    }
                                }

                                // Right-click -> delete note
                                if resp.secondary_clicked() {
                                    if let Some(pos) = resp.interact_pointer_pos() {
                                        if grid_rect.contains(pos) {
                                            let row = ((pos.y - grid_rect.min.y) / row_h).floor().clamp(0.0, (visible_rows - 1) as f32) as i32;
                                            let pitch = (high_midi - row) as u8;
                                            let raw_step = ((pos.x - grid_rect.min.x) / step_w).floor().clamp(0.0, (total_steps - 1) as f32) as u16;
                                            if let Some(hn) = mc.notes.iter().find(|n| n.pitch == pitch && raw_step >= n.start_step && raw_step < n.start_step + n.len_steps) {
                                                self.midi_selected_notes.retain(|&k| k != (hn.pitch, hn.start_step));
                                                self.send_cmd(TransportCmd::RemoveMidiClipNote {
                                                    clip_id,
                                                    pitch: hn.pitch,
                                                    start_step: hn.start_step,
                                                });
                                            }
                                        }
                                    }
                                }

                                // Left-press on grid
                                let started_on_grid = resp.is_pointer_button_down_on()
                                    && ui.input(|i| i.pointer.primary_pressed());
                                if started_on_grid {
                                    if let Some(pos) = ui.input(|i| i.pointer.press_origin()).or_else(|| resp.interact_pointer_pos()) {
                                        if grid_rect.contains(pos) {
                                            let row = ((pos.y - grid_rect.min.y) / row_h).floor().clamp(0.0, (visible_rows - 1) as f32) as i32;
                                            let pitch = (high_midi - row) as u8;
                                            let raw_step = ((pos.x - grid_rect.min.x) / step_w).floor().clamp(0.0, (total_steps - 1) as f32) as u16;
                                            let snap = self.midi_grid_div.max(1);
                                            let snapped = (raw_step / snap) * snap;
                                            let hit_note = mc.notes.iter().find(|n| n.pitch == pitch && raw_step >= n.start_step && raw_step < n.start_step + n.len_steps);

                                            if alt_held {
                                                if let Some(hn) = hit_note {
                                                    // Alt+Click toggles note in multi-selection
                                                    let key = (hn.pitch, hn.start_step);
                                                    if let Some(idx) = self.midi_selected_notes.iter().position(|&k| k == key) {
                                                        self.midi_selected_notes.remove(idx);
                                                    } else {
                                                        self.midi_selected_notes.push(key);
                                                    }
                                                } else {
                                                    // Alt+Drag starts desktop-style marquee box selection
                                                    self.midi_marquee_start = Some(pos);
                                                }
                                            } else if shift_held {
                                                // Shift+Click on ANY note -> places a 1-bar arpeggio of the active Piano Roll chord + voicing!
                                                let rate = self.midi_arp_rate.max(1);
                                                let pitches: Vec<u8> = self
                                                    .roll_orchid_notes(pitch as i32)
                                                    .into_iter()
                                                    .map(|m| m.clamp(24, 108) as u8)
                                                    .collect();
                                                let seq = build_arp_sequence(&pitches, self.midi_arp_mode, self.midi_arp_octaves);
                                                if !seq.is_empty() {
                                                    self.stop_all_roll_audition(t);
                                                    self.midi_selected_notes.clear();
                                                    let arp_span: u16 = MIDI_STEPS_PER_BAR;
                                                    let mut cur = snapped;
                                                    let mut idx = 0usize;
                                                    while cur < snapped + arp_span && (cur as usize) < total_steps {
                                                        let p = seq[idx % seq.len()];
                                                        let nlen = rate.min((total_steps as u16) - cur).max(1);
                                                        self.send_cmd(TransportCmd::SetMidiClipNote {
                                                            clip_id,
                                                            pitch: p,
                                                            start_step: cur,
                                                            len_steps: nlen,
                                                            velocity: 108,
                                                        });
                                                        self.midi_selected_notes.push((p, cur));
                                                        cur += rate;
                                                        idx += 1;
                                                    }
                                                    self.midi_audition_key = Some(pitch as i32);
                                                    self.send_cmd(TransportCmd::MidiAuditionNote { track: t, midi: pitch as i32, on: true });
                                                }
                                            } else if ctrl_held {
                                                // Ctrl+Click places active Piano Roll CHORD + voicing rooted on clicked note!
                                                let clen = self.midi_note_len.max(snap).max(4);
                                                self.stop_all_roll_audition(t);
                                                self.midi_selected_notes.clear();
                                                for m in self.roll_orchid_notes(pitch as i32) {
                                                    let p = m.clamp(24, 108) as u8;
                                                    self.send_cmd(TransportCmd::SetMidiClipNote {
                                                        clip_id,
                                                        pitch: p,
                                                        start_step: snapped,
                                                        len_steps: clen,
                                                        velocity: 110,
                                                    });
                                                    self.midi_selected_notes.push((p, snapped));
                                                    self.send_cmd(TransportCmd::MidiAuditionNote { track: t, midi: p as i32, on: true });
                                                    self.midi_audition_chord.push(p as i32);
                                                }
                                            } else if let Some(hn) = hit_note {
                                                let note_right_x = grid_rect.min.x + (hn.start_step + hn.len_steps) as f32 * step_w;
                                                let key = (hn.pitch, hn.start_step);
                                                if (note_right_x - pos.x).abs() <= 9.0 {
                                                    if self.midi_selected_notes.contains(&key) && self.midi_selected_notes.len() > 1 {
                                                        self.midi_group_resize_orig = mc
                                                            .notes
                                                            .iter()
                                                            .filter(|n| self.midi_selected_notes.contains(&(n.pitch, n.start_step)))
                                                            .map(|n| (n.pitch, n.start_step, n.len_steps))
                                                            .collect();
                                                        self.midi_group_resize_anchor_end = hn.start_step + hn.len_steps;
                                                    } else {
                                                        self.midi_group_resize_orig.clear();
                                                    }
                                                    self.midi_drag_resize = Some(key);
                                                } else {
                                                    // Dragging body of a selected note moves the entire selection (desktop-style!)
                                                    if !self.midi_selected_notes.contains(&key) {
                                                        self.midi_selected_notes = vec![key];
                                                    }
                                                    self.midi_group_move_orig = mc
                                                        .notes
                                                        .iter()
                                                        .filter(|n| self.midi_selected_notes.contains(&(n.pitch, n.start_step)))
                                                        .copied()
                                                        .collect();
                                                    self.midi_group_move_anchor = Some((pitch, raw_step));
                                                    self.stop_all_roll_audition(t);
                                                    self.midi_audition_key = Some(hn.pitch as i32);
                                                    self.send_cmd(TransportCmd::MidiAuditionNote { track: t, midi: hn.pitch as i32, on: true });
                                                }
                                            } else {
                                                self.midi_selected_notes.clear();
                                                let init_len = self.midi_note_len.max(snap);
                                                self.send_cmd(TransportCmd::SetMidiClipNote {
                                                    clip_id,
                                                    pitch,
                                                    start_step: snapped,
                                                    len_steps: init_len,
                                                    velocity: 112,
                                                });
                                                self.midi_selected_notes = vec![(pitch, snapped)];
                                                self.midi_drawing_note = Some((pitch, snapped));
                                                self.stop_all_roll_audition(t);
                                                self.midi_audition_key = Some(pitch as i32);
                                                self.send_cmd(TransportCmd::MidiAuditionNote { track: t, midi: pitch as i32, on: true });
                                            }
                                        }
                                    }
                                }

                                // Drag interactions (marquee select, group/single resize, or draw/pitch-drag)
                                if resp.dragged() && pointer_down {
                                    if let Some(pos) = resp.interact_pointer_pos() {
                                        if let Some(m0) = self.midi_marquee_start {
                                            let mrect = Rect::from_two_pos(m0, pos).intersect(grid_rect);
                                            let mut sel = Vec::new();
                                            for n in &mc.notes {
                                                let p_i32 = n.pitch as i32;
                                                if p_i32 < low_midi || p_i32 > high_midi {
                                                    continue;
                                                }
                                                let r = (high_midi - p_i32) as usize;
                                                let nr = Rect::from_min_size(
                                                    Pos2::new(grid_rect.min.x + n.start_step as f32 * step_w, grid_rect.min.y + r as f32 * row_h),
                                                    Vec2::new(n.len_steps as f32 * step_w, row_h),
                                                );
                                                if mrect.intersects(nr) {
                                                    sel.push((n.pitch, n.start_step));
                                                }
                                            }
                                            self.midi_selected_notes = sel;
                                        } else if let Some((rpitch, rstart)) = self.midi_drag_resize {
                                            let cur_end = ((pos.x - grid_rect.min.x) / step_w).ceil().clamp(1.0, total_steps as f32) as u16;
                                            if !self.midi_group_resize_orig.is_empty() {
                                                let delta = cur_end as i32 - self.midi_group_resize_anchor_end as i32;
                                                let origs = self.midi_group_resize_orig.clone();
                                                for (gp, gs, glen) in origs {
                                                    let nl = (glen as i32 + delta).max(1) as u16;
                                                    self.send_cmd(TransportCmd::ResizeMidiClipNote {
                                                        clip_id,
                                                        pitch: gp,
                                                        start_step: gs,
                                                        len_steps: nl,
                                                    });
                                                }
                                            } else {
                                                let new_len = cur_end.saturating_sub(rstart).max(1);
                                                self.send_cmd(TransportCmd::ResizeMidiClipNote {
                                                    clip_id,
                                                    pitch: rpitch,
                                                    start_step: rstart,
                                                    len_steps: new_len,
                                                });
                                            }
                                        } else if let Some((anc_pitch, anc_step)) = self.midi_group_move_anchor {
                                            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                                            let row = ((pos.y - grid_rect.min.y) / row_h).floor().clamp(0.0, (visible_rows - 1) as f32) as i32;
                                            let cur_pitch = (high_midi - row) as u8;
                                            let cur_step = ((pos.x - grid_rect.min.x) / step_w).floor().clamp(0.0, (total_steps - 1) as f32) as u16;
                                            let snap = self.midi_grid_div.max(1) as i32;
                                            let dp = cur_pitch as i32 - anc_pitch as i32;
                                            let raw_ds = cur_step as i32 - anc_step as i32;
                                            let ds = (raw_ds / snap) * snap;

                                            // Build moved group cleanly without touching or shortening stationary notes
                                            let stationary: Vec<MidiNote> = mc
                                                .notes
                                                .iter()
                                                .filter(|n| !self.midi_selected_notes.contains(&(n.pitch, n.start_step)))
                                                .copied()
                                                .collect();
                                            let mut moved: Vec<MidiNote> = Vec::with_capacity(self.midi_group_move_orig.len());
                                            let mut valid_move = true;
                                            let max_s_i32 = total_steps as i32;
                                            for orig in &self.midi_group_move_orig {
                                                let np = (orig.pitch as i32 + dp).clamp(24, 108) as u8;
                                                let ns_i32 = orig.start_step as i32 + ds;
                                                if ns_i32 < 0 || ns_i32 + (orig.len_steps as i32) > max_s_i32 {
                                                    valid_move = false;
                                                    break;
                                                }
                                                let ns = ns_i32 as u16;
                                                let ne = ns + orig.len_steps;
                                                // Never overlap or shorten any stationary note
                                                if stationary.iter().any(|st| st.pitch == np && ns < st.start_step + st.len_steps && ne > st.start_step) {
                                                    valid_move = false;
                                                    break;
                                                }
                                                moved.push(MidiNote {
                                                    pitch: np,
                                                    start_step: ns,
                                                    len_steps: orig.len_steps,
                                                    velocity: orig.velocity,
                                                });
                                            }
                                            if valid_move {
                                                let new_keys: Vec<(u8, u16)> = moved.iter().map(|n| (n.pitch, n.start_step)).collect();
                                                if new_keys != self.midi_selected_notes {
                                                    let mut combined = stationary;
                                                    combined.extend_from_slice(&moved);
                                                    self.midi_selected_notes = new_keys;
                                                    self.send_cmd(TransportCmd::ReplaceMidiClipNotes { clip_id, notes: combined });
                                                    if let Some(first) = moved.first() {
                                                        if self.midi_audition_key != Some(first.pitch as i32) {
                                                            self.stop_all_roll_audition(t);
                                                            self.midi_audition_key = Some(first.pitch as i32);
                                                            self.send_cmd(TransportCmd::MidiAuditionNote { track: t, midi: first.pitch as i32, on: true });
                                                        }
                                                    }
                                                }
                                            }
                                        } else if let Some((cur_pitch, cur_start)) = self.midi_drawing_note {
                                            let row = ((pos.y - grid_rect.min.y) / row_h).floor().clamp(0.0, (visible_rows - 1) as f32) as i32;
                                            let new_pitch = (high_midi - row) as u8;
                                            let cur_end = ((pos.x - grid_rect.min.x) / step_w).ceil().clamp(1.0, total_steps as f32) as u16;
                                            let new_len = cur_end.saturating_sub(cur_start).max(self.midi_grid_div.max(1));
                                            if new_pitch != cur_pitch {
                                                self.send_cmd(TransportCmd::RemoveMidiClipNote {
                                                    clip_id,
                                                    pitch: cur_pitch,
                                                    start_step: cur_start,
                                                });
                                                self.send_cmd(TransportCmd::SetMidiClipNote {
                                                    clip_id,
                                                    pitch: new_pitch,
                                                    start_step: cur_start,
                                                    len_steps: new_len,
                                                    velocity: 112,
                                                });
                                                self.midi_drawing_note = Some((new_pitch, cur_start));
                                                self.midi_selected_notes = vec![(new_pitch, cur_start)];
                                                self.stop_all_roll_audition(t);
                                                self.midi_audition_key = Some(new_pitch as i32);
                                                self.send_cmd(TransportCmd::MidiAuditionNote { track: t, midi: new_pitch as i32, on: true });
                                            } else {
                                                self.send_cmd(TransportCmd::ResizeMidiClipNote {
                                                    clip_id,
                                                    pitch: cur_pitch,
                                                    start_step: cur_start,
                                                    len_steps: new_len,
                                                });
                                            }
                                        }
                                    }
                                }
                            });
                    },
                );

                // 2. LEFT PINNED PIANO KEYS
                ui.scope_builder(
                    egui::UiBuilder::new()
                        .max_rect(keys_col_rect)
                        .layout(egui::Layout::top_down(egui::Align::LEFT)),
                    |ui| {
                        let (kr, kresp) = ui.allocate_exact_size(keys_col_rect.size(), Sense::click_and_drag());
                        let kp = ui.painter_at(kr);
                        let corner_rect = Rect::from_min_size(kr.min, Vec2::new(keys_w, ruler_h));
                        let keys_rect = Rect::from_min_size(Pos2::new(kr.min.x, kr.min.y + ruler_h), Vec2::new(keys_w, grid_h));

                        if let Some(hp) = kresp.hover_pos() {
                            if keys_rect.contains(hp) {
                                let r = ((hp.y - keys_rect.min.y) / row_h).floor().clamp(0.0, (visible_rows - 1) as f32) as i32;
                                hovered_midi = Some((high_midi - r) as u8);
                            }
                        }

                        kp.rect_filled(corner_rect, CornerRadius { nw: 6, ne: 0, sw: 0, se: 0 }, th.surface);
                        let corner_txt = hovered_midi
                            .map(midi_note_label)
                            .unwrap_or_else(|| format!("{}B", clip_bars));
                        kp.text(
                            corner_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            corner_txt,
                            FontId::monospace(9.0),
                            if hovered_midi.is_some() { t_col } else { th.text_muted },
                        );

                        for r in 0..visible_rows {
                            let midi = (high_midi - r as i32) as u8;
                            let y0 = keys_rect.min.y + r as f32 * row_h;
                            let key_rect = Rect::from_min_size(Pos2::new(keys_rect.min.x, y0), Vec2::new(keys_w, row_h));
                            let black = is_black_key(midi);
                            let is_c = midi % 12 == 0;
                            let is_hov = hovered_midi == Some(midi);
                            let is_held = self.midi_audition_key == Some(midi as i32)
                                || self.midi_audition_chord.contains(&(midi as i32));

                            let white_base = if is_held {
                                t_col
                            } else if is_hov && !black {
                                Color32::from_rgb(248, 250, 255)
                            } else {
                                Color32::from_rgb(232, 235, 240)
                            };
                            kp.rect_filled(key_rect, CornerRadius::ZERO, white_base);
                            kp.line_segment(
                                [Pos2::new(key_rect.min.x, y0 + row_h), Pos2::new(key_rect.max.x, y0 + row_h)],
                                Stroke::new(0.6, Color32::from_rgb(165, 170, 180)),
                            );
                            if black {
                                let bk_w = keys_w * 0.64;
                                let bk_rect = Rect::from_min_size(Pos2::new(key_rect.min.x, y0 + 0.5), Vec2::new(bk_w, (row_h - 1.0).max(2.0)));
                                let bk_fill = if is_held {
                                    t_col
                                } else if is_hov {
                                    Color32::from_rgb(54, 58, 68)
                                } else {
                                    Color32::from_rgb(24, 26, 32)
                                };
                                kp.rect_filled(bk_rect, CornerRadius { nw: 0, ne: 3, sw: 0, se: 3 }, bk_fill);
                            }
                            if is_c || is_held {
                                kp.text(
                                    Pos2::new(key_rect.max.x - 4.0, key_rect.center().y),
                                    egui::Align2::RIGHT_CENTER,
                                    midi_note_label(midi),
                                    FontId::monospace(8.0),
                                    if is_held { Color32::from_rgb(12, 14, 18) } else { Color32::from_rgb(42, 46, 54) },
                                );
                            }
                        }

                        if (kresp.is_pointer_button_down_on() || kresp.dragged()) && pointer_down {
                            if let Some(pos) = kresp.interact_pointer_pos() {
                                if keys_rect.contains(pos) {
                                    let row = ((pos.y - keys_rect.min.y) / row_h).floor().clamp(0.0, (visible_rows - 1) as f32) as i32;
                                    let midi = high_midi - row;
                                    if self.midi_audition_key != Some(midi) {
                                        self.stop_all_roll_audition(t);
                                        self.midi_audition_key = Some(midi);
                                        self.send_cmd(TransportCmd::MidiAuditionNote { track: t, midi, on: true });
                                    }
                                }
                            }
                        }
                    },
                );

                if !pointer_down {
                    self.midi_drag_resize = None;
                    self.midi_group_resize_orig.clear();
                    self.midi_group_move_orig.clear();
                    self.midi_group_move_anchor = None;
                    self.midi_drawing_note = None;
                    self.midi_marquee_start = None;
                    self.stop_all_roll_audition(t);
                }

                ui.painter().rect_stroke(
                    Rect::from_min_size(outer_rect.min, Vec2::new(avail_w, ruler_h + grid_h)),
                    CornerRadius::same(6),
                    Stroke::new(1.0, th.panel_border),
                    StrokeKind::Inside,
                );
            });
    }
}
