use crate::drums::{DrumClip, DrumKitMode, DrumPreset, LoFiAcousticDrums, DRUM_BANKS, DRUM_STEPS, DRUM_VOICES};
use crate::dsp::{MasterTapeDsp, TrackChannelDsp};
use crate::presets::{AmpModel, CabModel, TrackRole};
use crate::synth::OmnichordSynth;
use crate::types::{
    eval_automation_lane, home_dir, projects_dir, AudioClip, AutoPoint, DelayDiv, ExportFormat,
    ExportOptions, LfoTarget, MasterAutoParam, MasterAutomation, MidiClip, MidiNote, ReverbType,
    SavedVstSlotState, SynthEngine, SynthParams, SynthSound, SynthWave, TrackAutoParam,
    TrackAutomation, TrackFxSettings, TransportCmd, UiTelemetry, MAX_SAMPLES, MAX_TAPE_SECONDS,
    MAX_TRACKS, MIDI_STEPS_PER_BAR, PEAK_BUCKET_SIZE, STRUM_STRINGS, SYNTH_ENGINE_COUNT,
    TOTAL_BUCKETS, WAVEFORM_BINS,
};
use hound::{SampleFormat, WavReader, WavSpec, WavWriter};
#[cfg(target_os = "linux")]
use jack::{AudioIn, AudioOut, Client, Control, ProcessHandler, ProcessScope};
use rtrb::{Consumer, Producer};
use std::f32::consts::PI;
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

#[derive(Clone)]
pub struct UndoSnapshot {
    pub audio_clips: Vec<AudioClip>,
    pub drum_clips: Vec<DrumClip>,
    pub track_auto: [TrackAutomation; MAX_TRACKS],
    pub master_auto: MasterAutomation,
    pub pans: [f32; MAX_TRACKS],
    pub track_roles: [TrackRole; MAX_TRACKS],
    pub track_amp_presets: [u8; MAX_TRACKS],
    pub track_vocal_presets: [u8; MAX_TRACKS],
    pub muted: [bool; MAX_TRACKS],
    pub soloed: [bool; MAX_TRACKS],
}

pub struct FihhlabEngine {
    #[cfg(target_os = "linux")]
    pub in_port: jack::Port<AudioIn>,
    #[cfg(target_os = "linux")]
    pub out_l: jack::Port<AudioOut>,
    #[cfg(target_os = "linux")]
    pub out_r: jack::Port<AudioOut>,
    pub cmd_rx: Consumer<TransportCmd>,
    pub midi_rx: Consumer<crate::midi_io::MidiRtEvent>,
    pub ui_tx: Producer<UiTelemetry>,
    pub track_count: usize,
    pub current_project_file: Option<String>,
    pub tracks: Vec<Vec<f32>>,
    pub peak_cache: Vec<Vec<f32>>,
    pub audio_clips: Vec<AudioClip>,
    pub next_clip_id: usize,
    pub rec_start_sample: Option<usize>,
    pub track_dsps: [TrackChannelDsp; MAX_TRACKS],
    pub track_vsts: [[Option<crate::vst_host::LoadedVst>; crate::vst_host::MAX_VST_SLOTS]; MAX_TRACKS],
    pub vst_track_l: Vec<Vec<f32>>,
    pub vst_track_r: Vec<Vec<f32>>,
    pub track_auto: [TrackAutomation; MAX_TRACKS],
    pub master_auto: MasterAutomation,
    pub undo_stack: Vec<UndoSnapshot>,
    pub master_tape: MasterTapeDsp,
    pub master_gain: f32,
    pub master_speed: f32,
    pub tape_reverse: bool,
    pub tape_scrub_active: bool,
    pub tape_scrub_target: f32,
    pub tape_velocity_slew: f32,
    pub input_gain: f32,
    pub active_track: usize,
    pub armed_track: Option<usize>,
    pub armed_tracks: [bool; MAX_TRACKS],
    pub muted: [bool; MAX_TRACKS],
    pub soloed: [bool; MAX_TRACKS],
    pub pans: [f32; MAX_TRACKS],
    pub track_roles: [TrackRole; MAX_TRACKS],
    pub track_amp_presets: [u8; MAX_TRACKS],
    pub track_vocal_presets: [u8; MAX_TRACKS],
    pub synth_focus: bool,
    pub drums_focus: bool,
    pub tuner_focus: bool,
    pub tuner_ring: Vec<f32>,
    pub tuner_write_idx: usize,
    pub amp_scope_ring: [f32; 64],
    pub amp_scope_idx: usize,
    pub drums: LoFiAcousticDrums,
    pub drum_slot_presets: [DrumPreset; DRUM_BANKS],
    pub drum_clips: Vec<DrumClip>,
    pub drum_audition: bool,
    pub drum_audition_phase: usize,
    pub last_triggered_drum_step: Option<usize>,
    pub playhead: usize,
    pub playhead_f64: f64,
    pub max_recorded: usize,
    pub view_seconds: f32,
    pub is_playing: bool,
    pub is_recording: bool,
    pub count_in_enabled: bool,
    pub count_in_samples_left: usize,
    pub monitor_enabled: bool,
    pub overdub_mode: bool,
    pub metro_enabled: bool,
    pub metro_volume: f32,
    pub metro_sound: u8,
    pub count_in_bars: u8,
    pub bpm: f32,
    pub loop_enabled: bool,
    pub loop_bar_start: usize,
    pub loop_bar_end: usize,
    pub synth: OmnichordSynth,
    pub track_synths: Box<[OmnichordSynth; MAX_TRACKS]>,
    pub synth_track: usize,
    pub track_synth_engine: [SynthEngine; MAX_TRACKS],
    pub track_synth_preset: [u8; MAX_TRACKS],
    pub track_synth_params: [SynthParams; MAX_TRACKS],
    pub synth_sync_gen: u64,
    pub track_names: [String; MAX_TRACKS],
    pub midi_clips: Vec<MidiClip>,
    pub rec_midi_notes: Vec<(usize, usize, u8, usize)>,
    pub next_midi_clip_id: usize,
    pub last_created_midi_clip_id: Option<usize>,
    pub midi_audition: bool,
    pub midi_audition_clip_id: Option<usize>,
    pub midi_audition_phase: usize,
    pub last_midi_audition_step: Option<usize>,
    pub last_midi_play_step: [Option<(usize, usize)>; MAX_TRACKS],
    pub sample_rate: f32,
    pub rec_latency_samples: usize,
    pub dirty: bool,
    pub quit_ready: bool,
    pub telemetry_counter: usize,
    pub cached_ui_peaks: [[f32; WAVEFORM_BINS]; MAX_TRACKS],
    pub cached_peaks_view_s: f32,
    pub peaks_dirty: bool,
    pub cached_audio_clips: Arc<Vec<AudioClip>>,
    pub cached_drum_clips: Arc<Vec<DrumClip>>,
    pub cached_midi_clips: Arc<Vec<MidiClip>>,
    pub cached_track_names: Arc<[String; MAX_TRACKS]>,
    pub cached_track_auto: Arc<[TrackAutomation; MAX_TRACKS]>,
    pub cached_master_auto: Arc<MasterAutomation>,
    pub cached_project_file: Option<Arc<str>>,
    pub pending_vst_restore: Option<Arc<Vec<SavedVstSlotState>>>,
    pub telem_snapshot_dirty: bool,
    pub pending_banner: Option<String>,
    pub export_progress: Arc<AtomicU32>,
    pub export_stage: Arc<AtomicU32>,
}

impl FihhlabEngine {
    pub fn set_sample_rate(&mut self, sr: f32) {
        if sr > 8000.0 && (self.sample_rate - sr).abs() > 1.0 {
            self.sample_rate = sr;
            for dsp in &mut self.track_dsps {
                let saved = dsp.settings;
                *dsp = TrackChannelDsp::new(sr as usize);
                dsp.settings = saved;
            }
        }
    }

    fn push_undo_snapshot(&mut self) {
        let snap = UndoSnapshot {
            audio_clips: self.audio_clips.clone(),
            drum_clips: self.drum_clips.clone(),
            track_auto: self.track_auto.clone(),
            master_auto: self.master_auto.clone(),
            pans: self.pans,
            track_roles: self.track_roles,
            track_amp_presets: self.track_amp_presets,
            track_vocal_presets: self.track_vocal_presets,
            muted: self.muted,
            soloed: self.soloed,
        };
        if let Some(last) = self.undo_stack.last() {
            if last.audio_clips == snap.audio_clips
                && last.drum_clips == snap.drum_clips
                && last.track_auto == snap.track_auto
                && last.master_auto == snap.master_auto
                && last.pans == snap.pans
                && last.muted == snap.muted
                && last.soloed == snap.soloed
            {
                return;
            }
        }
        if self.undo_stack.len() >= 25 {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(snap);
    }

    fn apply_undo(&mut self) -> bool {
        if let Some(snap) = self.undo_stack.pop() {
            self.audio_clips = snap.audio_clips;
            self.drum_clips = snap.drum_clips;
            self.track_auto = snap.track_auto;
            self.master_auto = snap.master_auto;
            self.pans = snap.pans;
            self.muted = snap.muted;
            self.soloed = snap.soloed;
            self.dirty = true;
            true
        } else {
            false
        }
    }

    #[inline(always)]
    fn samples_per_bar(&self) -> usize {
        (((60.0 / self.bpm.max(40.0)) * 4.0) * self.sample_rate).round() as usize
    }

    #[inline(always)]
    fn loop_sample_bounds(&self) -> (usize, usize) {
        let spb = self.samples_per_bar().max(1);
        let start = (self.loop_bar_start * spb).min(MAX_SAMPLES - 1);
        let end = (self.loop_bar_end * spb).min(MAX_SAMPLES - 1);
        (start, end)
    }

    fn resolve_project_path(raw_path: &str) -> PathBuf {
        let raw_trim = raw_path.trim();
        let stripped = if raw_trim.len() >= 5 && raw_trim[raw_trim.len() - 5..].eq_ignore_ascii_case(".fihh") {
            &raw_trim[..raw_trim.len() - 5]
        } else {
            raw_trim
        };
        let safe = crate::types::sanitize_filename(stripped, "untitled");
        projects_dir().join(format!("{}.fihh", safe))
    }

    fn find_free_slot_in_track(&self, track: usize, desired_start: usize, len: usize, ignore_id: Option<usize>) -> usize {
        let max_valid_start = MAX_SAMPLES.saturating_sub(len.max(1));
        let mut candidate = desired_start.min(max_valid_start);

        let mut track_clips: Vec<(usize, usize)> = self
            .audio_clips
            .iter()
            .filter(|c| c.track == track && Some(c.id) != ignore_id)
            .map(|c| (c.timeline_start, c.timeline_end()))
            .collect();
        track_clips.sort_by_key(|&(s, _)| s);

        for (c_start, c_end) in track_clips {
            if candidate + len <= c_start {
                break;
            }
            if candidate < c_end && candidate + len > c_start {
                candidate = c_end.min(max_valid_start);
            }
        }

        candidate.min(max_valid_start)
    }

    fn clamp_move_without_overlap(&self, track: usize, desired_start: usize, len: usize, moving_id: usize) -> usize {
        let max_valid_start = MAX_SAMPLES.saturating_sub(len.max(1));
        let mut candidate = desired_start.min(max_valid_start);

        for c in &self.audio_clips {
            if c.track != track || c.id == moving_id {
                continue;
            }
            let c_start = c.timeline_start;
            let c_end = c.timeline_end();
            if candidate < c_end && candidate + len > c_start {
                let snap_left = c_start.saturating_sub(len);
                let snap_right = c_end.min(max_valid_start);
                let left_valid = snap_left + len <= c_start
                    && !self.audio_clips.iter().any(|o| {
                        o.track == track
                            && o.id != moving_id
                            && snap_left < o.timeline_end()
                            && snap_left + len > o.timeline_start
                    });

                let dist_left = candidate.abs_diff(snap_left);
                let dist_right = candidate.abs_diff(snap_right);

                if left_valid && dist_left <= dist_right {
                    candidate = snap_left;
                } else {
                    candidate = self.find_free_slot_in_track(track, snap_right, len, Some(moving_id));
                }
            }
        }

        candidate.min(max_valid_start)
    }

    fn clamp_bar_clip_move_without_overlap(
        &self,
        track: usize,
        desired_bar: usize,
        len_bars: usize,
        skip_drum_idx: Option<usize>,
        skip_midi_id: Option<usize>,
    ) -> usize {
        let len_bars = len_bars.max(1);
        let mut occupied: Vec<(usize, usize)> = Vec::new();
        for (idx, c) in self.drum_clips.iter().enumerate() {
            if skip_drum_idx == Some(idx) || c.track != track {
                continue;
            }
            occupied.push((c.start_bar, c.start_bar + c.length_bars.max(1)));
        }
        for c in &self.midi_clips {
            if skip_midi_id == Some(c.id) || c.track != track {
                continue;
            }
            occupied.push((c.start_bar, c.start_bar + c.total_bars()));
        }
        occupied.sort_by_key(|&(s, _)| s);

        let overlaps_any = |cand: usize| -> bool {
            occupied.iter().any(|&(s, e)| cand < e && cand + len_bars > s)
        };

        if !overlaps_any(desired_bar) {
            return desired_bar;
        }

        let mut candidate = desired_bar;
        for &(c_start, c_end) in &occupied {
            if candidate < c_end && candidate + len_bars > c_start {
                let snap_left = c_start.saturating_sub(len_bars);
                let snap_right = c_end;
                let left_valid = snap_left + len_bars <= c_start && !overlaps_any(snap_left);

                if left_valid && candidate.abs_diff(snap_left) <= candidate.abs_diff(snap_right) {
                    candidate = snap_left;
                } else {
                    candidate = snap_right;
                    while overlaps_any(candidate) {
                        candidate += 1;
                    }
                }
            }
        }
        candidate
    }

    fn clamp_bar_clip_resize_without_overlap(
        &self,
        track: usize,
        start_bar: usize,
        desired_len: usize,
        skip_drum_idx: Option<usize>,
        skip_midi_id: Option<usize>,
    ) -> usize {
        let mut allowed_len = desired_len.clamp(1, 4096);
        for (idx, c) in self.drum_clips.iter().enumerate() {
            if skip_drum_idx == Some(idx) || c.track != track {
                continue;
            }
            if c.start_bar > start_bar {
                allowed_len = allowed_len.min(c.start_bar - start_bar);
            }
        }
        for c in &self.midi_clips {
            if skip_midi_id == Some(c.id) || c.track != track {
                continue;
            }
            if c.start_bar > start_bar {
                allowed_len = allowed_len.min(c.start_bar - start_bar);
            }
        }
        allowed_len.max(1)
    }

    fn next_free_midi_clip_name(&self) -> String {
        for n in 1..=9999 {
            let candidate = format!("MIDI {:02}", n);
            if !self.midi_clips.iter().any(|c| c.name == candidate) {
                return candidate;
            }
        }
        format!("MIDI {:02}", self.midi_clips.len() + 1)
    }

    fn resolve_midi_target_track(&mut self, requested_track: usize) -> Option<usize> {
        let tc = self.track_count.max(1);
        let req = requested_track.min(tc - 1);
        let target = if self.track_roles[req] == TrackRole::Midi {
            Some(req)
        } else {
            let has_audio = |t: usize| self.audio_clips.iter().any(|c| c.track == t);
            if !has_audio(req) {
                self.track_roles[req] = TrackRole::Midi;
                Some(req)
            } else if let Some(mt) = (0..tc).find(|&i| self.track_roles[i] == TrackRole::Midi) {
                Some(mt)
            } else if let Some(empty_t) = (0..tc).find(|&i| !has_audio(i)) {
                self.track_roles[empty_t] = TrackRole::Midi;
                Some(empty_t)
            } else {
                None
            }
        };
        if let Some(t) = target {
            // Omnichord is a strum-plate instrument; MIDI tracks default to a real polyphonic synth (Juno-106)
            if self.track_synth_engine[t] == SynthEngine::Omnichord {
                let eng = SynthEngine::Juno106;
                let p0 = eng.presets().first().map(|p| p.params).unwrap_or_else(|| eng.default_params());
                self.track_synth_engine[t] = eng;
                self.track_synth_preset[t] = 0;
                self.track_synth_params[t] = p0;
                self.track_synths[t].apply_track_config(eng, 0, p0);
                if self.synth_track == t {
                    self.synth.engine = eng;
                    self.synth.preset_bank[eng as usize] = 0;
                    self.synth.params_bank[eng as usize] = p0;
                    self.synth.apply_params(p0);
                }
                self.synth_sync_gen = self.synth_sync_gen.wrapping_add(1);
            }
        }
        target
    }

    fn reset_session(&mut self, new_track_count: usize) {
        let tc = match new_track_count {
            8 => 8,
            12 => 12,
            _ => 4,
        };
        self.track_count = tc;
        self.current_project_file = None;
        let clear_samples = self.max_recorded.min(MAX_SAMPLES);
        let clear_buckets = (clear_samples / PEAK_BUCKET_SIZE + 2).min(TOTAL_BUCKETS);
        let needs_clear = clear_samples > 0 || !self.audio_clips.is_empty();
        for t in 0..MAX_TRACKS {
            if needs_clear {
                self.tracks[t][..clear_samples].fill(0.0);
                self.peak_cache[t][..clear_buckets].fill(0.0);
            }
            self.muted[t] = false;
            self.soloed[t] = false;
            self.pans[t] = 0.0;
            self.track_roles[t] = TrackRole::Standard;
            self.track_amp_presets[t] = 0;
            self.track_vocal_presets[t] = 0;
            self.track_dsps[t].settings = TrackFxSettings::default();
            self.track_auto[t] = TrackAutomation::default();
            self.track_names[t] = format!("TRK {:02}", t + 1);
            self.track_synths[t] = OmnichordSynth::new();
            self.last_midi_play_step[t] = None;
        }
        self.master_auto = MasterAutomation::default();
        self.undo_stack.clear();
        self.audio_clips.clear();
        self.next_clip_id = 0;
        self.rec_start_sample = None;
        self.drum_clips.clear();
        self.midi_clips.clear();
        self.next_midi_clip_id = 0;
        self.last_created_midi_clip_id = None;
        self.midi_audition = false;
        self.midi_audition_clip_id = None;
        self.midi_audition_phase = 0;
        self.last_midi_audition_step = None;
        self.drums.active_slot = 0;
        self.drums.kit_mode = DrumKitMode::Lofi;
        self.drum_slot_presets = [
            DrumPreset::IndieRock,
            DrumPreset::ClassicRock,
            DrumPreset::LofiBoomBap,
            DrumPreset::HeavyMetal,
        ];
        self.drums.patterns[0] = self.drum_slot_presets[0].pattern();
        self.drums.patterns[1] = self.drum_slot_presets[1].pattern();
        self.drums.patterns[2] = self.drum_slot_presets[2].pattern();
        self.drums.patterns[3] = self.drum_slot_presets[3].pattern();
        self.active_track = 0;
        self.armed_track = None;
        self.armed_tracks = [false; MAX_TRACKS];
        self.playhead = 0;
        self.playhead_f64 = 0.0;
        self.master_gain = 1.45;
        self.master_tape.gain = 1.45;
        self.master_speed = 1.0;
        self.tape_reverse = false;
        self.tape_scrub_active = false;
        self.tape_scrub_target = 0.0;
        self.tape_velocity_slew = 0.0;
        self.max_recorded = 0;
        self.loop_bar_start = 0;
        self.loop_bar_end = 0;
        self.loop_enabled = false;
        self.is_playing = false;
        self.is_recording = false;
        self.count_in_samples_left = 0;
        self.dirty = false;
    }

    fn rebuild_peaks_for_range(tracks: &[Vec<f32>], peak_cache: &mut [Vec<f32>], track: usize, start_s: usize, end_s: usize) {
        if track >= MAX_TRACKS || end_s <= start_s {
            return;
        }
        let s_end = end_s.min(MAX_SAMPLES);
        let b0 = (start_s / PEAK_BUCKET_SIZE).min(TOTAL_BUCKETS - 1);
        let b1 = ((s_end - 1) / PEAK_BUCKET_SIZE).min(TOTAL_BUCKETS - 1);
        for b in b0..=b1 {
            peak_cache[track][b] = 0.0;
        }
        for i in start_s..s_end {
            let amp = tracks[track][i].abs();
            let b = (i / PEAK_BUCKET_SIZE).min(TOTAL_BUCKETS - 1);
            if amp > peak_cache[track][b] {
                peak_cache[track][b] = amp;
            }
        }
    }

    fn record_midi_note_on(&mut self, midi: i32) {
        if !self.is_recording {
            return;
        }
        let pitch = midi.clamp(24, 108) as u8;
        let spb = self.samples_per_bar().max(16);
        let step_samples = (spb / MIDI_STEPS_PER_BAR as usize).max(1);
        let global_step = self.playhead / step_samples;
        let cur_bar = global_step / MIDI_STEPS_PER_BAR as usize;

        for t in 0..self.track_count {
            if !self.armed_tracks[t] || self.track_roles[t] != TrackRole::Midi {
                continue;
            }
            // Reuse existing MIDI clip covering cur_bar, or create a non-overlapping 4-bar clip
            let clip_id = if let Some(existing_id) = self
                .midi_clips
                .iter()
                .find(|c| c.track == t && cur_bar >= c.start_bar && cur_bar < c.start_bar + c.length_bars)
                .map(|c| c.id)
            {
                existing_id
            } else {
                let len = self.clamp_bar_clip_resize_without_overlap(t, cur_bar, 4, None, None);
                let id = self.next_midi_clip_id;
                self.next_midi_clip_id += 1;
                let name = self.next_free_midi_clip_name();
                self.midi_clips.push(MidiClip {
                    id,
                    name,
                    track: t,
                    start_bar: cur_bar,
                    length_bars: len.max(1),
                    repeats: 1,
                    notes: Vec::new(),
                });
                self.last_created_midi_clip_id = Some(id);
                self.telem_snapshot_dirty = true;
                id
            };
            self.rec_midi_notes.retain(|&(rt, rcid, rp, _)| !(rt == t && rcid == clip_id && rp == pitch));
            self.rec_midi_notes.push((t, clip_id, pitch, global_step));
        }
    }

    fn record_midi_note_off(&mut self, midi: i32) {
        if self.rec_midi_notes.is_empty() {
            return;
        }
        let pitch = midi.clamp(24, 108) as u8;
        let spb = self.samples_per_bar().max(16);
        let step_samples = (spb / MIDI_STEPS_PER_BAR as usize).max(1);
        let cur_global_step = self.playhead / step_samples;

        let mut remaining = Vec::with_capacity(self.rec_midi_notes.len());
        let mut changed = false;
        for (t, clip_id, p, start_gs) in self.rec_midi_notes.drain(..) {
            if p == pitch {
                if let Some(mc) = self.midi_clips.iter_mut().find(|c| c.id == clip_id && c.track == t) {
                    let clip_base = mc.start_bar * MIDI_STEPS_PER_BAR as usize;
                    let max_steps = mc.total_steps() as usize;
                    if start_gs >= clip_base && start_gs < clip_base + max_steps {
                        let rel_start = (start_gs - clip_base) as u16;
                        let dur = cur_global_step.saturating_sub(start_gs).max(1);
                        let len_steps = dur.min(max_steps - rel_start as usize).max(1) as u16;
                        if !mc.notes.iter().any(|n| n.pitch == p && n.start_step == rel_start) {
                            mc.notes.push(MidiNote {
                                pitch: p,
                                start_step: rel_start,
                                len_steps,
                                velocity: 108,
                            });
                            changed = true;
                        }
                    }
                }
            } else {
                remaining.push((t, clip_id, p, start_gs));
            }
        }
        self.rec_midi_notes = remaining;
        if changed {
            self.dirty = true;
            self.telem_snapshot_dirty = true;
        }
    }

    fn flush_recorded_midi_notes(&mut self) {
        if self.rec_midi_notes.is_empty() {
            return;
        }
        let spb = self.samples_per_bar().max(16);
        let step_samples = (spb / MIDI_STEPS_PER_BAR as usize).max(1);
        let cur_global_step = self.playhead / step_samples;
        let mut changed = false;
        for (t, clip_id, p, start_gs) in self.rec_midi_notes.drain(..) {
            if let Some(mc) = self.midi_clips.iter_mut().find(|c| c.id == clip_id && c.track == t) {
                let clip_base = mc.start_bar * MIDI_STEPS_PER_BAR as usize;
                let max_steps = mc.total_steps() as usize;
                if start_gs >= clip_base && start_gs < clip_base + max_steps {
                    let rel_start = (start_gs - clip_base) as u16;
                    let dur = cur_global_step.saturating_sub(start_gs).max(1);
                    let len_steps = dur.min(max_steps - rel_start as usize).max(1) as u16;
                    if !mc.notes.iter().any(|n| n.pitch == p && n.start_step == rel_start) {
                        mc.notes.push(MidiNote {
                            pitch: p,
                            start_step: rel_start,
                            len_steps,
                            velocity: 108,
                        });
                        changed = true;
                    }
                }
            }
        }
        if changed {
            self.dirty = true;
            self.telem_snapshot_dirty = true;
        }
    }

    fn push_recorded_clip(
        tracks: &mut [Vec<f32>],
        armed_tracks: [bool; MAX_TRACKS],
        track_roles: &[TrackRole; MAX_TRACKS],
        active_track: usize,
        rec_start_sample: &mut Option<usize>,
        next_clip_id: &mut usize,
        audio_clips: &mut Vec<AudioClip>,
        peak_cache: &mut [Vec<f32>],
        overdub_mode: bool,
        spb: usize,
        end_sample: usize,
    ) {
        if let Some(start_s) = rec_start_sample.take() {
            if end_sample > start_s + 16 {
                let beat_len = (spb.max(1) / 4).max(1);
                let raw_len = end_sample - start_s;
                let snapped_len = if raw_len < beat_len {
                    raw_len
                } else {
                    ((raw_len as f32 / beat_len as f32).round().max(1.0) as usize) * beat_len
                };
                let final_len = snapped_len.min(MAX_SAMPLES - start_s);
                let final_end = (start_s + final_len).min(MAX_SAMPLES);

                let mut targets: Vec<usize> = (0..MAX_TRACKS)
                    .filter(|&t| armed_tracks[t] && t < tracks.len() && track_roles[t] != TrackRole::Midi)
                    .collect();
                if targets.is_empty() {
                    let act = active_track.min(tracks.len().saturating_sub(1));
                    if track_roles[act] != TrackRole::Midi {
                        targets.push(act);
                    }
                }

                for rec_t in targets {
                    let recorded_samples = tracks[rec_t][start_s..final_end].to_vec();
                    tracks[rec_t][start_s..final_end].fill(0.0);

                    if !overdub_mode {
                        audio_clips.retain(|c| {
                            if c.track != rec_t {
                                return true;
                            }
                            c.timeline_end() <= start_s || c.timeline_start >= final_end
                        });
                    }

                    Self::rebuild_peaks_for_range(tracks, peak_cache, rec_t, start_s, final_end);

                    let clip = AudioClip {
                        id: *next_clip_id,
                        track: rec_t,
                        source_start: 0,
                        source_len: recorded_samples.len(),
                        timeline_start: start_s,
                        repeats: 1,
                        fade_in_samples: 0,
                        fade_out_samples: 0,
                        reversed: false,
                        samples: std::sync::Arc::new(recorded_samples),
                    };
                    *next_clip_id += 1;
                    audio_clips.push(clip);
                }
            }
        }
    }

    #[inline(always)]
    fn read_track_sample_interp(tracks: &[Vec<f32>], clips: &[AudioClip], track: usize, pos_f: f64) -> f32 {
        let pos0 = (pos_f.floor() as usize).min(MAX_SAMPLES - 1);
        let frac = (pos_f - pos0 as f64) as f32;

        let mut sum = 0.0f32;
        for c in clips {
            if c.track == track && pos0 >= c.timeline_start && pos0 < c.timeline_end() {
                let len = c.cycle_len();
                let total = c.total_len().max(1);
                let rel_pos = pos0 - c.timeline_start;
                let off0 = rel_pos % len;

                let sample_at = |offset: usize| -> f32 {
                    let mapped = if c.reversed {
                        (len - 1).saturating_sub(offset)
                    } else {
                        offset
                    };
                    if !c.samples.is_empty() {
                        c.samples.get(c.source_start + mapped).copied().unwrap_or(0.0)
                    } else {
                        tracks[track][(c.source_start + mapped).min(MAX_SAMPLES - 1)]
                    }
                };

                // Fast path at integer sample positions (normal 1.0x playback);
                // 4-point cubic Hermite interpolation for silky analog varispeed & tape scrub
                let mut sample = if frac < 1e-5 {
                    sample_at(off0)
                } else {
                    let y0 = sample_at(if off0 == 0 { len - 1 } else { off0 - 1 });
                    let y1 = sample_at(off0);
                    let y2 = sample_at((off0 + 1) % len);
                    let y3 = sample_at((off0 + 2) % len);
                    let c0 = y1;
                    let c1 = 0.5 * (y2 - y0);
                    let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
                    let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
                    ((c3 * frac + c2) * frac + c1) * frac + c0
                };

                if c.fade_in_samples > 0 && rel_pos < c.fade_in_samples {
                    let u = rel_pos as f32 / c.fade_in_samples as f32;
                    sample *= 0.5 * (1.0 - (PI * u).cos());
                }
                if c.fade_out_samples > 0 {
                    let rem = total.saturating_sub(rel_pos);
                    if rem < c.fade_out_samples {
                        let u = rem as f32 / c.fade_out_samples as f32;
                        sample *= 0.5 * (1.0 - (PI * u).cos());
                    }
                }

                sum += sample;
            }
        }
        sum
    }

    #[inline(always)]
    fn apply_track_automation_at(
        auto: &TrackAutomation,
        dsp: &mut TrackChannelDsp,
        pan: &mut f32,
        sample: usize,
    ) {
        if !auto.enabled {
            return;
        }
        if let Some(v) = eval_automation_lane(&auto.vol, sample) {
            dsp.settings.volume = TrackAutoParam::Vol.norm_to_real(v);
        }
        if let Some(p) = eval_automation_lane(&auto.pan, sample) {
            *pan = TrackAutoParam::Pan.norm_to_real(p);
        }
        if let Some(dm) = eval_automation_lane(&auto.delay_mix, sample) {
            let real_dm = TrackAutoParam::DelayMix.norm_to_real(dm);
            dsp.settings.delay_mix = real_dm;
            if real_dm > 0.005 {
                dsp.settings.delay_enabled = true;
            }
        }
        if let Some(rm) = eval_automation_lane(&auto.reverb_mix, sample) {
            let real_rm = TrackAutoParam::ReverbMix.norm_to_real(rm);
            dsp.settings.reverb_mix = real_rm;
            if real_rm > 0.005 {
                dsp.settings.reverb_enabled = true;
            }
        }
        if let Some(cc) = eval_automation_lane(&auto.chip_crush, sample) {
            let real_cc = TrackAutoParam::ChipCrush.norm_to_real(cc);
            dsp.settings.chip_crush = real_cc;
            if real_cc > 0.005 {
                dsp.settings.chip_enabled = true;
            }
        }
    }

    #[inline(always)]
    fn apply_master_automation_at(
        auto: &MasterAutomation,
        tape: &mut MasterTapeDsp,
        speed: &mut f32,
        sample: usize,
    ) {
        if !auto.enabled {
            return;
        }
        if let Some(sp) = eval_automation_lane(&auto.speed, sample) {
            *speed = MasterAutoParam::Speed.norm_to_real(sp);
            tape.enabled = true;
        }
        if let Some(dr) = eval_automation_lane(&auto.drive, sample) {
            tape.drive = MasterAutoParam::Drive.norm_to_real(dr);
            tape.enabled = true;
        }
        if let Some(gr) = eval_automation_lane(&auto.grain, sample) {
            tape.grain = MasterAutoParam::Grain.norm_to_real(gr);
            tape.enabled = true;
        }
        if let Some(gn) = eval_automation_lane(&auto.gain, sample) {
            tape.gain = MasterAutoParam::Gain.norm_to_real(gn);
        }
    }

    #[inline(always)]
    fn calc_active_drum_step(
        sample_pos: usize,
        spb: usize,
        swing: f32,
        drum_clips: &[DrumClip],
        _drums_focus: bool,
        _active_track: usize,
        _active_slot: usize,
    ) -> Option<(usize, usize, usize)> {
        let spb = spb.max(1);
        let bar_idx = sample_pos / spb;
        let pos_in_bar = sample_pos % spb;
        let step_len = (spb / 16).max(1);

        let raw_step = (pos_in_bar / step_len).min(15);
        let step_in_bar = if raw_step % 2 == 1 {
            let swing_offset = (step_len as f32 * swing) as usize;
            let adjusted = pos_in_bar.saturating_sub(swing_offset);
            (adjusted / step_len).min(15)
        } else {
            raw_step
        };

        for clip in drum_clips {
            if bar_idx >= clip.start_bar && bar_idx < clip.start_bar + clip.length_bars {
                let slot = (clip.pattern_slot as usize) % DRUM_BANKS;
                return Some((clip.track, slot, step_in_bar));
            }
        }

        None
    }

    fn read_wav_mono(path: &Path) -> Result<(Vec<f32>, u32), String> {
        let mut reader = WavReader::open(path).map_err(|e| format!("WAV ERR: {}", e))?;
        let spec = reader.spec();
        let ch = spec.channels.max(1) as usize;
        let sr = spec.sample_rate;

        let interleaved: Vec<f32> = match (spec.sample_format, spec.bits_per_sample) {
            (SampleFormat::Float, _) => reader.samples::<f32>().filter_map(Result::ok).collect(),
            (SampleFormat::Int, bits) if bits <= 16 => {
                let scale = (1i64 << (bits.saturating_sub(1))) as f32;
                reader
                    .samples::<i16>()
                    .filter_map(Result::ok)
                    .map(|s| s as f32 / scale)
                    .collect()
            }
            (SampleFormat::Int, bits) => {
                let scale = (1i64 << (bits.saturating_sub(1))) as f32;
                reader
                    .samples::<i32>()
                    .filter_map(Result::ok)
                    .map(|s| s as f32 / scale)
                    .collect()
            }
        };

        let mut mono = Vec::with_capacity(interleaved.len() / ch + 1);
        for frame in interleaved.chunks(ch) {
            let sum: f32 = frame.iter().copied().sum();
            mono.push((sum / frame.len() as f32).clamp(-1.0, 1.0));
        }
        Ok((mono, sr))
    }

    fn detect_audio_bpm(path: &std::path::Path) -> Option<f32> {
        use std::io::Read;
        if let Ok(mut f) = std::fs::File::open(path) {
            let mut buf = vec![0u8; 65536];
            if let Ok(n) = f.read(&mut buf) {
                let data = &buf[..n];

                // 1. WAV RIFF 'acid' chunk (tempo f32 at offset 20..24 of chunk payload)
                if data.len() >= 12 && &data[0..4] == b"RIFF" && &data[8..12] == b"WAVE" {
                    let mut pos = 12usize;
                    while pos + 8 <= data.len() {
                        let id = &data[pos..pos + 4];
                        let sz = u32::from_le_bytes([
                            data[pos + 4],
                            data[pos + 5],
                            data[pos + 6],
                            data[pos + 7],
                        ]) as usize;
                        if id == b"acid" && sz >= 24 && pos + 8 + 24 <= data.len() {
                            let tempo = f32::from_le_bytes([
                                data[pos + 8 + 20],
                                data[pos + 8 + 21],
                                data[pos + 8 + 22],
                                data[pos + 8 + 23],
                            ]);
                            if tempo.is_finite() && (40.0..=240.0).contains(&tempo) {
                                return Some(tempo);
                            }
                        }
                        let step = 8 + sz + (sz & 1);
                        if step == 0 {
                            break;
                        }
                        pos = pos.saturating_add(step);
                    }
                }

                // 2. ID3v2 TBPM frame
                if let Some(pos) = data.windows(4).position(|w| w == b"TBPM") {
                    if pos + 11 < data.len() {
                        let size_be = u32::from_be_bytes([
                            data[pos + 4],
                            data[pos + 5],
                            data[pos + 6],
                            data[pos + 7],
                        ]) as usize;
                        let size_sync = (((data[pos + 4] as usize) & 0x7f) << 21)
                            | (((data[pos + 5] as usize) & 0x7f) << 14)
                            | (((data[pos + 6] as usize) & 0x7f) << 7)
                            | ((data[pos + 7] as usize) & 0x7f);
                        let frame_sz = size_be.min(size_sync).clamp(2, 64);
                        let end = (pos + 10 + frame_sz).min(data.len());
                        if end > pos + 11 {
                            let raw_txt: String = data[pos + 11..end]
                                .iter()
                                .filter(|&&b| b.is_ascii_digit() || b == b'.')
                                .map(|&b| b as char)
                                .collect();
                            if let Ok(bpm) = raw_txt.parse::<f32>() {
                                if bpm.is_finite() && (40.0..=240.0).contains(&bpm) {
                                    return Some(bpm);
                                }
                            }
                        }
                    }
                }
            }
        }

        // 3. Fallback: parse BPM from filename (e.g. "beat_128bpm.wav", "loop 95 bpm.mp3")
        if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
            let low = stem.to_lowercase();
            if let Some(idx) = low.find("bpm") {
                let before = &low[..idx];
                let digits_rev: String = before
                    .chars()
                    .rev()
                    .skip_while(|c| *c == ' ' || *c == '_' || *c == '-')
                    .take_while(|c| c.is_ascii_digit() || *c == '.')
                    .collect();
                let num_str: String = digits_rev.chars().rev().collect();
                if let Ok(bpm) = num_str.parse::<f32>() {
                    if bpm.is_finite() && (40.0..=240.0).contains(&bpm) {
                        return Some(bpm);
                    }
                }
                let after = &low[idx + 3..];
                let num_after: String = after
                    .chars()
                    .skip_while(|c| *c == ' ' || *c == '_' || *c == '-')
                    .take_while(|c| c.is_ascii_digit() || *c == '.')
                    .collect();
                if let Ok(bpm) = num_after.parse::<f32>() {
                    if bpm.is_finite() && (40.0..=240.0).contains(&bpm) {
                        return Some(bpm);
                    }
                }
            }
        }
        None
    }

    fn read_symphonia_mono(path: &Path) -> Result<(Vec<f32>, u32), String> {
        use symphonia::core::audio::SampleBuffer;
        use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
        use symphonia::core::errors::Error as SymError;
        use symphonia::core::formats::FormatOptions;
        use symphonia::core::io::MediaSourceStream;
        use symphonia::core::meta::MetadataOptions;
        use symphonia::core::probe::Hint;

        let file = File::open(path).map_err(|_| "FILE OPEN ERROR".to_string())?;
        let mss = MediaSourceStream::new(Box::new(file), Default::default());

        let mut hint = Hint::new();
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            hint.with_extension(ext);
        }

        let probed = symphonia::default::get_probe()
            .format(
                &hint,
                mss,
                &FormatOptions {
                    enable_gapless: true,
                    ..Default::default()
                },
                &MetadataOptions::default(),
            )
            .map_err(|_| "UNSUPPORTED FORMAT".to_string())?;

        let mut format = probed.format;
        let track = format
            .tracks()
            .iter()
            .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            .ok_or_else(|| "NO AUDIO TRACK".to_string())?;

        let track_id = track.id;
        let mut src_sr = track.codec_params.sample_rate.unwrap_or(0);
        let mut decoder = symphonia::default::get_codecs()
            .make(&track.codec_params, &DecoderOptions::default())
            .map_err(|_| "UNSUPPORTED CODEC".to_string())?;

        let mut mono: Vec<f32> = Vec::new();
        if let Some(n_frames) = track.codec_params.n_frames {
            mono.reserve((n_frames as usize).min(MAX_SAMPLES * 2));
        }

        let mut sample_buf: Option<SampleBuffer<f32>> = None;
        let max_src_samples = MAX_SAMPLES * 4;

        loop {
            let packet = match format.next_packet() {
                Ok(p) => p,
                Err(SymError::IoError(ref e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
                    break;
                }
                Err(SymError::ResetRequired) => {
                    decoder.reset();
                    continue;
                }
                Err(_) => break,
            };

            if packet.track_id() != track_id {
                continue;
            }

            let decoded = match decoder.decode(&packet) {
                Ok(d) => d,
                Err(SymError::DecodeError(_)) => continue,
                Err(SymError::IoError(_)) => break,
                Err(_) => break,
            };

            let spec = *decoded.spec();
            if src_sr == 0 {
                src_sr = spec.rate;
            }
            let channels = spec.channels.count().max(1);
            let frames = decoded.frames();
            if frames == 0 {
                continue;
            }

            let need_realloc = match sample_buf {
                Some(ref sb) => sb.capacity() < frames * channels,
                None => true,
            };
            if need_realloc {
                sample_buf = Some(SampleBuffer::<f32>::new(decoded.capacity() as u64, spec));
            }
            if let Some(ref mut sb) = sample_buf {
                sb.copy_interleaved_ref(decoded);
                let data = sb.samples();
                let inv_ch = 1.0 / channels as f32;
                for frame in data.chunks_exact(channels) {
                    let mut sum = 0.0f32;
                    for &s in frame {
                        sum += s;
                    }
                    mono.push((sum * inv_ch).clamp(-1.0, 1.0));
                }
            }

            if mono.len() >= max_src_samples {
                break;
            }
        }

        if mono.is_empty() {
            return Err("EMPTY AUDIO".to_string());
        }
        Ok((mono, if src_sr > 0 { src_sr } else { 44100 }))
    }

    pub fn decode_audio_file_to_mono(
        raw_path: &str,
        target_sr: u32,
    ) -> Result<(Vec<f32>, String, Option<f32>), String> {
        let trimmed = raw_path.trim().trim_matches('"').trim_matches('\'');
        if trimmed.is_empty() {
            return Err("EMPTY PATH".to_string());
        }
        let expanded = if let Some(rest) = trimmed.strip_prefix("~/") {
            home_dir().join(rest)
        } else if let Some(rest) = trimmed.strip_prefix("~\\") {
            home_dir().join(rest)
        } else {
            PathBuf::from(trimmed)
        };

        let path = if expanded.exists() {
            expanded
        } else {
            let in_proj = projects_dir().join(trimmed);
            if in_proj.exists() {
                in_proj
            } else {
                return Err("FILE NOT FOUND".to_string());
            }
        };

        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();

        // 1. Fast native WAV via hound (falls back to Symphonia for ADPCM/compressed WAV)
        // 2. Native pure-Rust Symphonia for MP3/FLAC/OGG/M4A/AAC/ALAC/AIFF/CAF/MKV/WEBM
        // 3. Optional ffmpeg fallback for exotic formats (WMA, Opus, etc.)
        let decoded_res = if ext == "wav" {
            Self::read_wav_mono(&path).or_else(|_| Self::read_symphonia_mono(&path))
        } else {
            Self::read_symphonia_mono(&path)
        };

        let (mut samples, src_sr) = match decoded_res {
            Ok(v) => v,
            Err(sym_err) => {
                let tmp_wav = std::env::temp_dir().join(format!(
                    "fihhlab_imp_{}_{}.wav",
                    std::process::id(),
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_nanos())
                        .unwrap_or(0)
                ));
                let ffmpeg_bin = std::env::current_exe()
                    .ok()
                    .and_then(|p| p.parent().map(|d| d.join(if cfg!(target_os = "windows") { "ffmpeg.exe" } else { "ffmpeg" })))
                    .filter(|p| p.exists())
                    .unwrap_or_else(|| PathBuf::from("ffmpeg"));
                let mut cmd = Command::new(&ffmpeg_bin);
                cmd.arg("-y")
                    .arg("-i")
                    .arg(&path)
                    .arg("-ac")
                    .arg("1")
                    .arg("-ar")
                    .arg(target_sr.max(8000).to_string())
                    .arg(&tmp_wav);
                #[cfg(target_os = "windows")]
                {
                    use std::os::windows::process::CommandExt;
                    cmd.creation_flags(0x08000000);
                }
                let status = cmd.status().map_err(|_| sym_err.clone())?;
                if !status.success() {
                    let _ = std::fs::remove_file(&tmp_wav);
                    return Err(sym_err);
                }
                let res = Self::read_wav_mono(&tmp_wav);
                let _ = std::fs::remove_file(&tmp_wav);
                res?
            }
        };

        if samples.is_empty() {
            return Err("EMPTY AUDIO".to_string());
        }

        if src_sr > 0 && src_sr != target_sr {
            let ratio = src_sr as f64 / target_sr as f64;
            let new_len = ((samples.len() as f64 / ratio).round() as usize).max(1).min(MAX_SAMPLES);
            let mut resampled = Vec::with_capacity(new_len);
            let last = samples.len() - 1;
            for i in 0..new_len {
                let pos = i as f64 * ratio;
                let idx1 = (pos.floor() as usize).min(last);
                let idx0 = idx1.saturating_sub(1);
                let idx2 = (idx1 + 1).min(last);
                let idx3 = (idx1 + 2).min(last);
                let t = (pos - idx1 as f64) as f32;
                let y0 = samples[idx0];
                let y1 = samples[idx1];
                let y2 = samples[idx2];
                let y3 = samples[idx3];
                let c0 = y1;
                let c1 = 0.5 * (y2 - y0);
                let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
                let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
                let s = ((c3 * t + c2) * t + c1) * t + c0;
                resampled.push(s.clamp(-1.0, 1.0));
            }
            samples = resampled;
        }

        if samples.len() > MAX_SAMPLES {
            samples.truncate(MAX_SAMPLES);
        }

        let detected_bpm = Self::detect_audio_bpm(&path);
        let fname = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("AUDIO")
            .to_string();
        Ok((samples, fname, detected_bpm))
    }

    fn insert_decoded_audio_clip(
        &mut self,
        target_track: usize,
        target_start: usize,
        samples: std::sync::Arc<Vec<f32>>,
        fname: &str,
        detected_bpm: Option<f32>,
    ) -> String {
        let mut track = target_track.min(self.track_count.saturating_sub(1));
        // Keep MIDI tracks separate from imported audio clips (WAV/MP3/FLAC/etc.)
        if self.track_roles[track] == TrackRole::Midi {
            if let Some(audio_t) = (0..self.track_count).find(|&i| self.track_roles[i] != TrackRole::Midi) {
                track = audio_t;
            } else {
                self.track_roles[track] = TrackRole::Standard;
            }
        }
        self.push_undo_snapshot();

        let clip_len = samples.len();
        let tl_start = self.find_free_slot_in_track(track, target_start, clip_len, None);
        let clip = AudioClip {
            id: self.next_clip_id,
            track,
            source_start: 0,
            source_len: clip_len,
            timeline_start: tl_start,
            repeats: 1,
            fade_in_samples: 0,
            fade_out_samples: 0,
            reversed: false,
            samples,
        };
        self.next_clip_id += 1;
        self.audio_clips.push(clip);

        let end_used = tl_start + clip_len;
        if end_used > self.max_recorded {
            self.max_recorded = end_used;
        }
        let needed_secs = end_used as f32 / self.sample_rate;
        if needed_secs > self.view_seconds {
            self.view_seconds = (needed_secs + 8.0).min(MAX_TAPE_SECONDS as f32);
        }

        if let Some(bpm) = detected_bpm {
            self.bpm = bpm.clamp(40.0, 240.0);
        }

        self.dirty = true;

        if let Some(bpm) = detected_bpm {
            format!("IMPORTED: {} ({:.0} BPM)", fname, bpm)
        } else {
            format!("IMPORTED: {}", fname)
        }
    }

    fn import_audio_file(&mut self, raw_path: &str, target_track: usize, target_start: usize) -> Result<String, String> {
        let target_sr = self.sample_rate.round() as u32;
        let (samples, fname, detected_bpm) = Self::decode_audio_file_to_mono(raw_path, target_sr)?;
        Ok(self.insert_decoded_audio_clip(
            target_track,
            target_start,
            std::sync::Arc::new(samples),
            &fname,
            detected_bpm,
        ))
    }

    fn write_auto_lane(w: &mut BufWriter<File>, pts: &[AutoPoint]) -> Result<(), String> {
        w.write_all(&(pts.len() as u64).to_le_bytes()).map_err(|e| e.to_string())?;
        for pt in pts {
            w.write_all(&(pt.sample as u64).to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&pt.value.to_le_bytes()).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    fn read_auto_lane(r: &mut BufReader<File>) -> Result<Vec<AutoPoint>, String> {
        let mut b8 = [0u8; 8];
        r.read_exact(&mut b8).map_err(|e| e.to_string())?;
        let count = u64::from_le_bytes(b8) as usize;
        let mut pts = Vec::with_capacity(count.min(4096));
        for _ in 0..count {
            r.read_exact(&mut b8).map_err(|e| e.to_string())?;
            let sample = u64::from_le_bytes(b8) as usize;
            let mut b4 = [0u8; 4];
            r.read_exact(&mut b4).map_err(|e| e.to_string())?;
            let value = f32::from_le_bytes(b4).clamp(0.0, 1.0);
            pts.push(AutoPoint { sample, value });
        }
        Ok(pts)
    }

    fn save_project_fihh(&mut self, raw_path: &str, overwrite: bool) -> Result<String, String> {
        let full_path = Self::resolve_project_path(raw_path);
        let display_name = full_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("proyecto.fihh")
            .to_string();

        let is_same_open_file = self
            .current_project_file
            .as_deref()
            .map(|cur| {
                if cfg!(target_os = "windows") {
                    cur.eq_ignore_ascii_case(&display_name)
                } else {
                    cur == display_name
                }
            })
            .unwrap_or(false);

        if full_path.exists() && !overwrite && !is_same_open_file {
            return Err(format!("EXISTS: {} (USE OVERWRITE)", display_name));
        }

        // Atomic save via temporary file so crashes/power-loss can never corrupt an existing .fihh project
        let tmp_path = full_path.with_extension("fihh.tmp");
        let file = File::create(&tmp_path).map_err(|e| format!("ERR: {}", e))?;
        let mut w = BufWriter::new(file);

        w.write_all(b"FIHH0014").map_err(|e| e.to_string())?;
        w.write_all(&(self.track_count as u8).to_le_bytes()).map_err(|e| e.to_string())?;
        w.write_all(&self.bpm.to_le_bytes()).map_err(|e| e.to_string())?;
        w.write_all(&self.view_seconds.to_le_bytes()).map_err(|e| e.to_string())?;
        w.write_all(&(self.loop_enabled as u8).to_le_bytes()).map_err(|e| e.to_string())?;
        w.write_all(&(self.loop_bar_start as u64).to_le_bytes()).map_err(|e| e.to_string())?;
        w.write_all(&(self.loop_bar_end as u64).to_le_bytes()).map_err(|e| e.to_string())?;

        w.write_all(&(self.master_tape.enabled as u8).to_le_bytes()).map_err(|e| e.to_string())?;
        w.write_all(&self.master_tape.drive.to_le_bytes()).map_err(|e| e.to_string())?;
        w.write_all(&self.master_tape.grain.to_le_bytes()).map_err(|e| e.to_string())?;
        w.write_all(&self.master_speed.to_le_bytes()).map_err(|e| e.to_string())?;

        w.write_all(&(self.master_auto.enabled as u8).to_le_bytes()).map_err(|e| e.to_string())?;
        Self::write_auto_lane(&mut w, &self.master_auto.speed)?;
        Self::write_auto_lane(&mut w, &self.master_auto.drive)?;
        Self::write_auto_lane(&mut w, &self.master_auto.grain)?;

        w.write_all(&self.drums.lofi_tone.to_le_bytes()).map_err(|e| e.to_string())?;
        w.write_all(&self.drums.swing.to_le_bytes()).map_err(|e| e.to_string())?;
        w.write_all(&self.drums.volume.to_le_bytes()).map_err(|e| e.to_string())?;
        w.write_all(&(self.drums.active_slot as u8).to_le_bytes()).map_err(|e| e.to_string())?;
        w.write_all(&(self.drums.kit_mode as u8).to_le_bytes()).map_err(|e| e.to_string())?;

        for s in 0..DRUM_BANKS {
            for v in 0..DRUM_VOICES {
                w.write_all(&self.drums.patterns[s][v]).map_err(|e| e.to_string())?;
            }
        }

        w.write_all(&(self.drum_clips.len() as u64).to_le_bytes()).map_err(|e| e.to_string())?;
        for clip in &self.drum_clips {
            w.write_all(&(clip.track as u64).to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&(clip.start_bar as u64).to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&(clip.length_bars as u64).to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&(clip.pattern_slot as u64).to_le_bytes()).map_err(|e| e.to_string())?;
        }

        w.write_all(&(self.audio_clips.len() as u64).to_le_bytes()).map_err(|e| e.to_string())?;
        for ac in &self.audio_clips {
            w.write_all(&(ac.id as u64).to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&(ac.track as u64).to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&(ac.source_start as u64).to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&(ac.source_len as u64).to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&(ac.timeline_start as u64).to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&(ac.repeats as u64).to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&(ac.fade_in_samples as u64).to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&(ac.fade_out_samples as u64).to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&(ac.reversed as u8).to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&(ac.samples.len() as u64).to_le_bytes()).map_err(|e| e.to_string())?;
            for s in ac.samples.iter() {
                w.write_all(&s.to_le_bytes()).map_err(|e| e.to_string())?;
            }
        }

        let sample_count = self.max_recorded.min(MAX_SAMPLES);
        w.write_all(&(sample_count as u64).to_le_bytes()).map_err(|e| e.to_string())?;

        for t in 0..self.track_count {
            let fx = self.track_dsps[t].settings;
            w.write_all(&(self.muted[t] as u8).to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&(self.soloed[t] as u8).to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&self.pans[t].to_le_bytes()).map_err(|e| e.to_string())?;

            w.write_all(&fx.volume.to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&(fx.delay_enabled as u8).to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&(fx.delay_div as u8).to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&fx.delay_mix.to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&fx.delay_fb.to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&(fx.reverb_enabled as u8).to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&(fx.reverb_type as u8).to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&fx.reverb_decay.to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&fx.reverb_damp.to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&fx.reverb_mix.to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&(fx.chorus_enabled as u8).to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&fx.chorus_rate.to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&fx.chorus_depth.to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&fx.chorus_mix.to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&(fx.chip_enabled as u8).to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&fx.chip_crush.to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&fx.chip_mix.to_le_bytes()).map_err(|e| e.to_string())?;

            w.write_all(&(self.track_roles[t] as u8).to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&fx.eq_low.to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&fx.eq_mid.to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&fx.eq_high.to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&(fx.amp.enabled as u8).to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&(fx.amp.amp as u8).to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&(fx.amp.cab as u8).to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&fx.amp.gain.to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&fx.amp.bass.to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&fx.amp.mid.to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&fx.amp.treble.to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&fx.amp.presence.to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&fx.amp.master.to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&[self.track_amp_presets[t], self.track_vocal_presets[t]]).map_err(|e| e.to_string())?;

            w.write_all(&(self.track_auto[t].enabled as u8).to_le_bytes()).map_err(|e| e.to_string())?;
            Self::write_auto_lane(&mut w, &self.track_auto[t].vol)?;
            Self::write_auto_lane(&mut w, &self.track_auto[t].pan)?;
            Self::write_auto_lane(&mut w, &self.track_auto[t].delay_mix)?;
            Self::write_auto_lane(&mut w, &self.track_auto[t].reverb_mix)?;
            Self::write_auto_lane(&mut w, &self.track_auto[t].chip_crush)?;

            for i in 0..sample_count {
                w.write_all(&self.tracks[t][i].to_le_bytes()).map_err(|e| e.to_string())?;
            }
        }

        self.synth.save_active_to_bank();
        if self.synth_track < MAX_TRACKS {
            self.track_synth_engine[self.synth_track] = self.synth.engine;
            self.track_synth_preset[self.synth_track] =
                self.synth.preset_bank[self.synth.engine as usize];
            self.track_synth_params[self.synth_track] =
                self.synth.params_bank[self.synth.engine as usize];
        }
        w.write_all(b"SYN2").map_err(|e| e.to_string())?;
        w.write_all(&[self.synth_track as u8, MAX_TRACKS as u8])
            .map_err(|e| e.to_string())?;
        for t in 0..MAX_TRACKS {
            let p = self.track_synth_params[t];
            w.write_all(&[
                self.track_synth_engine[t] as u8,
                self.track_synth_preset[t],
                p.sound as u8,
            ])
            .map_err(|e| e.to_string())?;
            w.write_all(&p.volume.to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&p.release_speed.to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&p.color.to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&p.detune.to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&p.resonance.to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&p.mod_rate.to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&p.mod_depth.to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&p.attack.to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&[p.osc_wave as u8]).map_err(|e| e.to_string())?;
            w.write_all(&p.sub_level.to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&p.filter_env_amt.to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&p.drive.to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&[p.lfo_target as u8]).map_err(|e| e.to_string())?;
            w.write_all(&p.glide.to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&[p.mono_mode as u8]).map_err(|e| e.to_string())?;
        }

        // Append PED1 chunk: full modular PedalboardSettings per track + project custom amp presets
        w.write_all(b"PED1").map_err(|e| e.to_string())?;
        w.write_all(&(self.track_count as u8).to_le_bytes()).map_err(|e| e.to_string())?;
        for t in 0..self.track_count {
            let line = crate::presets::CustomAmpPreset {
                name: format!("T{}", t),
                settings: self.track_dsps[t].settings.amp,
            }
            .serialize_line();
            let bytes = line.as_bytes();
            w.write_all(&(bytes.len() as u32).to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(bytes).map_err(|e| e.to_string())?;
        }
        let customs = crate::presets::CustomAmpPreset::load_all();
        w.write_all(&(customs.len() as u32).to_le_bytes()).map_err(|e| e.to_string())?;
        for cp in &customs {
            let line = cp.serialize_line();
            let bytes = line.as_bytes();
            w.write_all(&(bytes.len() as u32).to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(bytes).map_err(|e| e.to_string())?;
        }

        // Append MID3 chunk: unlimited independent MIDI clips with real length + repeats
        w.write_all(b"MID3").map_err(|e| e.to_string())?;
        w.write_all(&(self.midi_clips.len() as u32).to_le_bytes()).map_err(|e| e.to_string())?;
        for mc in &self.midi_clips {
            w.write_all(&(mc.id as u64).to_le_bytes()).map_err(|e| e.to_string())?;
            let nb = mc.name.as_bytes();
            let nl = nb.len().min(64);
            w.write_all(&(nl as u16).to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&nb[..nl]).map_err(|e| e.to_string())?;
            w.write_all(&(mc.track as u64).to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&(mc.start_bar as u64).to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&(mc.length_bars as u64).to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&(mc.repeats.max(1) as u64).to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&(mc.notes.len() as u32).to_le_bytes()).map_err(|e| e.to_string())?;
            for n in &mc.notes {
                w.write_all(&[n.pitch, n.velocity]).map_err(|e| e.to_string())?;
                w.write_all(&n.start_step.to_le_bytes()).map_err(|e| e.to_string())?;
                w.write_all(&n.len_steps.to_le_bytes()).map_err(|e| e.to_string())?;
            }
        }

        // Append TRK1 chunk: custom track names
        w.write_all(b"TRK1").map_err(|e| e.to_string())?;
        w.write_all(&(self.track_count as u8).to_le_bytes()).map_err(|e| e.to_string())?;
        for t in 0..self.track_count {
            let nb = self.track_names[t].as_bytes();
            let l = nb.len().min(48);
            w.write_all(&(l as u16).to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&nb[..l]).map_err(|e| e.to_string())?;
        }

        // Append VST1 chunk: loaded VST3/VST2/CLAP/LADSPA plugin states per track/slot
        w.write_all(b"VST1").map_err(|e| e.to_string())?;
        let mut vst_entries: Vec<(usize, usize, u8, String, bool, Vec<f32>)> = Vec::new();
        for t in 0..self.track_count {
            for s in 0..crate::vst_host::MAX_VST_SLOTS {
                if let Some(ref v) = self.track_vsts[t][s] {
                    let fmt_u8 = match v.processor.format() {
                        crate::vst_host::VstFormat::Vst3 => 0u8,
                        crate::vst_host::VstFormat::Vst2 => 1u8,
                        crate::vst_host::VstFormat::Clap => 2u8,
                        crate::vst_host::VstFormat::Ladspa => 3u8,
                    };
                    let path_s = v.path.to_string_lossy().to_string();
                    let params: Vec<f32> = v.cached_params.iter().map(|p| p.value).collect();
                    vst_entries.push((t, s, fmt_u8, path_s, v.enabled, params));
                }
            }
        }
        w.write_all(&(vst_entries.len() as u32).to_le_bytes()).map_err(|e| e.to_string())?;
        for (t, s, fmt_u8, path_s, enabled, params) in &vst_entries {
            w.write_all(&[*t as u8, *s as u8, *fmt_u8, *enabled as u8]).map_err(|e| e.to_string())?;
            let pb = path_s.as_bytes();
            let pl = pb.len().min(4096);
            w.write_all(&(pl as u32).to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&pb[..pl]).map_err(|e| e.to_string())?;
            let pcnt = params.len().min(512);
            w.write_all(&(pcnt as u32).to_le_bytes()).map_err(|e| e.to_string())?;
            for &pv in &params[..pcnt] {
                w.write_all(&pv.to_le_bytes()).map_err(|e| e.to_string())?;
            }
        }

        // Append SYN3 chunk: extended synth params (osc2_interval, filter_24db, noise_level)
        w.write_all(b"SYN3").map_err(|e| e.to_string())?;
        w.write_all(&[MAX_TRACKS as u8]).map_err(|e| e.to_string())?;
        for t in 0..MAX_TRACKS {
            let p = self.track_synth_params[t];
            w.write_all(&[p.osc2_interval as u8, p.filter_24db as u8])
                .map_err(|e| e.to_string())?;
            w.write_all(&p.noise_level.to_le_bytes())
                .map_err(|e| e.to_string())?;
        }

        // Append EXT1 chunk: master gain, metronome/count-in/overdub, drum bank presets & FX preset indices
        w.write_all(b"EXT1").map_err(|e| e.to_string())?;
        w.write_all(&self.master_tape.gain.to_le_bytes()).map_err(|e| e.to_string())?;
        w.write_all(&self.metro_volume.to_le_bytes()).map_err(|e| e.to_string())?;
        w.write_all(&[
            self.metro_sound,
            self.count_in_bars,
            self.overdub_mode as u8,
            self.active_track as u8,
            DRUM_BANKS as u8,
        ])
        .map_err(|e| e.to_string())?;
        for s in 0..DRUM_BANKS {
            w.write_all(&[self.drum_slot_presets[s] as u8]).map_err(|e| e.to_string())?;
        }
        w.write_all(&[self.track_count as u8]).map_err(|e| e.to_string())?;
        for t in 0..self.track_count {
            let fx = self.track_dsps[t].settings;
            w.write_all(&[
                fx.delay_preset as u8,
                fx.reverb_preset as u8,
                fx.chorus_preset as u8,
                fx.chip_preset as u8,
            ])
            .map_err(|e| e.to_string())?;
        }

        // Append AUT2 chunk: Master Tape Volume automation + per-track VST parameter automation
        w.write_all(b"AUT2").map_err(|e| e.to_string())?;
        Self::write_auto_lane(&mut w, &self.master_auto.gain)?;
        w.write_all(&[self.track_count as u8]).map_err(|e| e.to_string())?;
        for t in 0..self.track_count {
            w.write_all(&[self.track_auto[t].vst_slot]).map_err(|e| e.to_string())?;
            w.write_all(&self.track_auto[t].vst_param_idx.to_le_bytes()).map_err(|e| e.to_string())?;
            Self::write_auto_lane(&mut w, &self.track_auto[t].vst_param)?;
        }

        w.flush().map_err(|e| e.to_string())?;
        if let Ok(inner_file) = w.into_inner() {
            let _ = inner_file.sync_all();
        }
        #[cfg(target_os = "windows")]
        {
            let bak_path = full_path.with_extension("fihh.bak");
            let had_existing = full_path.exists();
            if had_existing {
                let _ = std::fs::remove_file(&bak_path);
                if let Err(e) = std::fs::rename(&full_path, &bak_path) {
                    let _ = std::fs::remove_file(&tmp_path);
                    return Err(format!("ERR: {}", e));
                }
            }
            if let Err(e) = std::fs::rename(&tmp_path, &full_path) {
                if had_existing {
                    let _ = std::fs::rename(&bak_path, &full_path);
                }
                let _ = std::fs::remove_file(&tmp_path);
                return Err(format!("ERR: {}", e));
            }
            if had_existing {
                let _ = std::fs::remove_file(&bak_path);
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            std::fs::rename(&tmp_path, &full_path).map_err(|e| {
                let _ = std::fs::remove_file(&tmp_path);
                format!("ERR: {}", e)
            })?;
        }
        self.current_project_file = Some(display_name.clone());
        self.dirty = false;
        if !display_name.starts_with('.') {
            let _ = std::fs::remove_file(crate::types::recovery_file_path());
        }
        Ok(format!("SAVED: {}", display_name))
    }

    fn load_project_fihh(&mut self, raw_path: &str) -> Result<String, String> {
        let full_path = Self::resolve_project_path(raw_path);
        let display_name = full_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("proyecto.fihh")
            .to_string();

        let file = File::open(&full_path).map_err(|_| format!("NOT FOUND: {}", display_name))?;
        let mut r = BufReader::new(file);

        let mut magic = [0u8; 8];
        r.read_exact(&mut magic).map_err(|e| e.to_string())?;
        let is_v14 = &magic == b"FIHH0014";
        let is_v13 = &magic == b"FIHH0013";
        let is_v12 = &magic == b"FIHH0012";
        let is_v11 = &magic == b"FIHH0011";
        let is_v10 = &magic == b"FIHH0010";
        let is_v9 = &magic == b"FIHH0009";
        let is_v8 = &magic == b"FIHH0008";
        let is_v7 = &magic == b"FIHH0007";
        let is_v6 = &magic == b"FIHH0006";
        let is_v5 = &magic == b"FIHH0005";
        let is_v4 = &magic == b"FIHH0004";
        let is_v3 = &magic == b"FIHH0003";
        if !is_v14 && !is_v13 && !is_v12 && !is_v11 && !is_v10 && !is_v9 && !is_v8 && !is_v7 && !is_v6 && !is_v5 && !is_v4 && !is_v3 {
            return Err("INVALID .FIHH FILE".to_string());
        }

        let read_f32 = |r: &mut BufReader<File>| -> Result<f32, String> {
            let mut b = [0u8; 4];
            r.read_exact(&mut b).map_err(|e| e.to_string())?;
            Ok(f32::from_le_bytes(b))
        };
        let read_u64 = |r: &mut BufReader<File>| -> Result<u64, String> {
            let mut b = [0u8; 8];
            r.read_exact(&mut b).map_err(|e| e.to_string())?;
            Ok(u64::from_le_bytes(b))
        };
        let read_u8 = |r: &mut BufReader<File>| -> Result<u8, String> {
            let mut b = [0u8; 1];
            r.read_exact(&mut b).map_err(|e| e.to_string())?;
            Ok(b[0])
        };

        let loaded_tracks = if is_v14 || is_v13 || is_v12 || is_v11 || is_v10 || is_v9 || is_v8 || is_v7 || is_v6 || is_v5 {
            (read_u8(&mut r)? as usize).clamp(4, MAX_TRACKS)
        } else {
            4
        };
        self.reset_session(loaded_tracks);

        self.bpm = read_f32(&mut r)?.clamp(40.0, 240.0);
        self.view_seconds = read_f32(&mut r)?.clamp(4.0, 360.0);
        self.loop_enabled = read_u8(&mut r)? != 0;
        self.loop_bar_start = read_u64(&mut r)? as usize;
        self.loop_bar_end = read_u64(&mut r)? as usize;

        self.master_tape.enabled = read_u8(&mut r)? != 0;
        self.master_tape.drive = read_f32(&mut r)?;
        self.master_tape.grain = read_f32(&mut r)?;
        if is_v14 || is_v13 || is_v12 || is_v11 || is_v10 || is_v9 || is_v8 || is_v7 || is_v6 {
            self.master_speed = read_f32(&mut r)?.clamp(0.40, 1.60);
        }

        if is_v14 || is_v13 || is_v12 || is_v11 || is_v10 || is_v9 || is_v8 {
            self.master_auto.enabled = read_u8(&mut r)? != 0;
            self.master_auto.speed = Self::read_auto_lane(&mut r)?;
            self.master_auto.drive = Self::read_auto_lane(&mut r)?;
            self.master_auto.grain = Self::read_auto_lane(&mut r)?;
        }

        self.drums.lofi_tone = read_f32(&mut r)?;
        self.drums.swing = read_f32(&mut r)?;
        self.drums.volume = read_f32(&mut r)?;

        if is_v14 || is_v13 || is_v12 || is_v11 {
            self.drums.active_slot = (read_u8(&mut r)? as usize) % DRUM_BANKS;
            if is_v14 {
                self.drums.kit_mode = DrumKitMode::from_u8(read_u8(&mut r)?);
            }
            for s in 0..DRUM_BANKS {
                for v in 0..DRUM_VOICES {
                    r.read_exact(&mut self.drums.patterns[s][v]).map_err(|e| e.to_string())?;
                }
            }
        } else if is_v10 || is_v9 || is_v8 || is_v7 || is_v6 {
            self.drums.active_slot = (read_u8(&mut r)? as usize) % DRUM_BANKS;
            for s in 0..DRUM_BANKS {
                for v in 0..DRUM_VOICES {
                    let mut legacy_pat = [0u8; 32];
                    r.read_exact(&mut legacy_pat).map_err(|e| e.to_string())?;
                    self.drums.patterns[s][v].copy_from_slice(&legacy_pat[..DRUM_STEPS]);
                }
            }
        } else {
            for v in 0..DRUM_VOICES {
                let mut legacy_pat = [0u8; 32];
                r.read_exact(&mut legacy_pat).map_err(|e| e.to_string())?;
                self.drums.patterns[0][v].copy_from_slice(&legacy_pat[..DRUM_STEPS]);
            }
        }

        let clip_count = read_u64(&mut r)? as usize;
        for _ in 0..clip_count {
            let track = (read_u64(&mut r)? as usize).min(MAX_TRACKS - 1);
            let start_bar = read_u64(&mut r)? as usize;
            let length_bars = read_u64(&mut r)? as usize;
            let pattern_slot = if is_v14 || is_v13 || is_v12 || is_v11 || is_v10 || is_v9 || is_v8 || is_v7 || is_v6 {
                (read_u64(&mut r)? as usize) % DRUM_BANKS
            } else {
                0
            };
            self.drum_clips.push(DrumClip {
                track,
                start_bar,
                length_bars,
                pattern_slot,
            });
        }

        if is_v14 || is_v13 || is_v12 || is_v11 || is_v10 || is_v9 || is_v8 || is_v7 || is_v6 || is_v5 || is_v4 {
            let ac_count = read_u64(&mut r)? as usize;
            for _ in 0..ac_count {
                let id = read_u64(&mut r)? as usize;
                let track = (read_u64(&mut r)? as usize).min(MAX_TRACKS - 1);
                let source_start = read_u64(&mut r)? as usize;
                let source_len = read_u64(&mut r)? as usize;
                let timeline_start = read_u64(&mut r)? as usize;
                let repeats = (read_u64(&mut r)? as usize).max(1);
                let fade_in_samples = if is_v14 || is_v13 || is_v12 || is_v11 || is_v10 || is_v9 || is_v8 || is_v7 { read_u64(&mut r)? as usize } else { 0 };
                let fade_out_samples = if is_v14 || is_v13 || is_v12 || is_v11 || is_v10 || is_v9 || is_v8 || is_v7 { read_u64(&mut r)? as usize } else { 0 };
                let reversed = if is_v14 || is_v13 || is_v12 || is_v11 || is_v10 || is_v9 { read_u8(&mut r)? != 0 } else { false };
                let mut clip_samples = Vec::new();
                if is_v14 || is_v13 || is_v12 || is_v11 || is_v10 {
                    let s_len = read_u64(&mut r)? as usize;
                    let keep_len = s_len.min(MAX_SAMPLES);
                    clip_samples.reserve(keep_len);
                    for i in 0..s_len {
                        let sample = read_f32(&mut r)?;
                        if i < keep_len {
                            clip_samples.push(sample);
                        }
                    }
                }
                self.next_clip_id = self.next_clip_id.max(id + 1);
                self.audio_clips.push(AudioClip {
                    id,
                    track,
                    source_start,
                    source_len,
                    timeline_start,
                    repeats,
                    fade_in_samples,
                    fade_out_samples,
                    reversed,
                    samples: std::sync::Arc::new(clip_samples),
                });
            }
        }

        let sample_count = (read_u64(&mut r)? as usize).min(MAX_SAMPLES);

        for t in 0..self.track_count {
            self.muted[t] = read_u8(&mut r)? != 0;
            self.soloed[t] = read_u8(&mut r)? != 0;
            self.pans[t] = read_f32(&mut r)?.clamp(-1.0, 1.0);

            let mut fx = TrackFxSettings::default();
            fx.volume = read_f32(&mut r)?;
            fx.delay_enabled = read_u8(&mut r)? != 0;
            fx.delay_div = DelayDiv::from_u8(read_u8(&mut r)?);
            fx.delay_mix = read_f32(&mut r)?;
            fx.delay_fb = read_f32(&mut r)?;
            fx.reverb_enabled = read_u8(&mut r)? != 0;
            fx.reverb_type = ReverbType::from_u8(read_u8(&mut r)?);
            if is_v14 || is_v13 || is_v12 || is_v11 || is_v10 || is_v9 {
                fx.reverb_decay = read_f32(&mut r)?;
                fx.reverb_damp = read_f32(&mut r)?;
            } else {
                let (d_def, p_def, _) = fx.reverb_type.params();
                fx.reverb_decay = d_def;
                fx.reverb_damp = p_def;
            }
            fx.reverb_mix = read_f32(&mut r)?;
            if is_v14 || is_v13 || is_v12 || is_v11 || is_v10 || is_v9 {
                fx.chorus_enabled = read_u8(&mut r)? != 0;
                fx.chorus_rate = read_f32(&mut r)?;
                fx.chorus_depth = read_f32(&mut r)?;
                fx.chorus_mix = read_f32(&mut r)?;
            }
            fx.chip_enabled = read_u8(&mut r)? != 0;
            fx.chip_crush = read_f32(&mut r)?;
            fx.chip_mix = read_f32(&mut r)?;
            if is_v14 || is_v13 || is_v12 {
                self.track_roles[t] = TrackRole::from_u8(read_u8(&mut r)?);
                fx.eq_low = read_f32(&mut r)?;
                fx.eq_mid = read_f32(&mut r)?;
                fx.eq_high = read_f32(&mut r)?;
                fx.amp.enabled = read_u8(&mut r)? != 0;
                fx.amp.amp = AmpModel::from_u8(read_u8(&mut r)?);
                fx.amp.cab = CabModel::from_u8(read_u8(&mut r)?);
                fx.amp.gain = read_f32(&mut r)?;
                fx.amp.bass = read_f32(&mut r)?;
                fx.amp.mid = read_f32(&mut r)?;
                fx.amp.treble = read_f32(&mut r)?;
                fx.amp.presence = read_f32(&mut r)?;
                fx.amp.master = read_f32(&mut r)?;
                if is_v14 || is_v13 {
                    self.track_amp_presets[t] = read_u8(&mut r)?;
                    self.track_vocal_presets[t] = read_u8(&mut r)?;
                } else {
                    self.track_amp_presets[t] = crate::presets::AMP_PRESETS
                        .iter()
                        .position(|p| p.amp == fx.amp.amp && p.cab == fx.amp.cab)
                        .unwrap_or(0) as u8;
                }
            }
            self.track_dsps[t].settings = fx;

            if is_v14 || is_v13 || is_v12 || is_v11 || is_v10 || is_v9 || is_v8 {
                self.track_auto[t].enabled = read_u8(&mut r)? != 0;
                self.track_auto[t].vol = Self::read_auto_lane(&mut r)?;
                self.track_auto[t].pan = Self::read_auto_lane(&mut r)?;
                self.track_auto[t].delay_mix = Self::read_auto_lane(&mut r)?;
                self.track_auto[t].reverb_mix = Self::read_auto_lane(&mut r)?;
                self.track_auto[t].chip_crush = Self::read_auto_lane(&mut r)?;
            }

            for i in 0..sample_count {
                let val = read_f32(&mut r)?;
                self.tracks[t][i] = val;
                let bucket = i / PEAK_BUCKET_SIZE;
                if val.abs() > self.peak_cache[t][bucket] {
                    self.peak_cache[t][bucket] = val.abs();
                }
            }
        }

        if !is_v14 && !is_v13 && !is_v12 && !is_v11 && !is_v10 {
            for ac in &mut self.audio_clips {
                if ac.samples.is_empty() && ac.track < self.track_count && ac.source_len > 0 {
                    let s0 = ac.source_start.min(MAX_SAMPLES);
                    let s1 = (s0 + ac.source_len).min(MAX_SAMPLES);
                    if s1 > s0 {
                        ac.samples = std::sync::Arc::new(self.tracks[ac.track][s0..s1].to_vec());
                    }
                }
            }
        }

        self.synth = OmnichordSynth::new();
        self.track_synth_engine = [SynthEngine::Omnichord; MAX_TRACKS];
        self.track_synth_preset = [0; MAX_TRACKS];
        self.track_synth_params = [SynthEngine::Omnichord.default_params(); MAX_TRACKS];
        let mut synt_magic = [0u8; 4];
        if r.read_exact(&mut synt_magic).is_ok() && &synt_magic == b"SYN2" {
            if let (Ok(st_u8), Ok(cnt_u8)) = (read_u8(&mut r), read_u8(&mut r)) {
                let cnt = cnt_u8 as usize;
                for t in 0..cnt {
                    if let (
                        Ok(eng_u8),
                        Ok(pre_idx),
                        Ok(snd_u8),
                        Ok(volume),
                        Ok(release_speed),
                        Ok(color),
                        Ok(detune),
                        Ok(resonance),
                        Ok(mod_rate),
                        Ok(mod_depth),
                        Ok(attack),
                        Ok(wave_u8),
                        Ok(sub_level),
                        Ok(filter_env_amt),
                        Ok(drive),
                        Ok(lfo_u8),
                        Ok(glide),
                        Ok(mono_u8),
                    ) = (
                        read_u8(&mut r),
                        read_u8(&mut r),
                        read_u8(&mut r),
                        read_f32(&mut r),
                        read_f32(&mut r),
                        read_f32(&mut r),
                        read_f32(&mut r),
                        read_f32(&mut r),
                        read_f32(&mut r),
                        read_f32(&mut r),
                        read_f32(&mut r),
                        read_u8(&mut r),
                        read_f32(&mut r),
                        read_f32(&mut r),
                        read_f32(&mut r),
                        read_u8(&mut r),
                        read_f32(&mut r),
                        read_u8(&mut r),
                    ) {
                        if t < MAX_TRACKS {
                            self.track_synth_engine[t] = SynthEngine::from_u8(eng_u8);
                            self.track_synth_preset[t] = pre_idx;
                            self.track_synth_params[t] = SynthParams {
                                sound: SynthSound::from_u8(snd_u8),
                                volume,
                                release_speed,
                                color,
                                detune,
                                resonance,
                                mod_rate,
                                mod_depth,
                                attack,
                                osc_wave: SynthWave::from_u8(wave_u8),
                                sub_level,
                                filter_env_amt,
                                drive,
                                lfo_target: LfoTarget::from_u8(lfo_u8),
                                glide,
                                mono_mode: mono_u8 != 0,
                                osc2_interval: 0,
                                filter_24db: false,
                                noise_level: 0.0,
                            };
                        }
                    }
                }
                let act_t = (st_u8 as usize).min(MAX_TRACKS - 1);
                self.synth_track = act_t;
                let act_eng = self.track_synth_engine[act_t];
                let eng_idx = act_eng as usize;
                if eng_idx < SYNTH_ENGINE_COUNT {
                    self.synth.preset_bank[eng_idx] = self.track_synth_preset[act_t];
                    self.synth.params_bank[eng_idx] = self.track_synth_params[act_t];
                }
                self.synth.engine = act_eng;
                self.synth.apply_params(self.track_synth_params[act_t]);
                for t in 0..MAX_TRACKS {
                    self.track_synths[t].apply_track_config(
                        self.track_synth_engine[t],
                        self.track_synth_preset[t],
                        self.track_synth_params[t],
                    );
                }
            }
        }
        self.synth_sync_gen = self.synth_sync_gen.wrapping_add(1);

        // Read optional trailing chunks: PED1, MID1, TRK1, VST1 (any order, 100% backward compatible)
        let read_u16 = |rd: &mut BufReader<File>| -> Result<u16, String> {
            let mut b = [0u8; 2];
            rd.read_exact(&mut b).map_err(|e| e.to_string())?;
            Ok(u16::from_le_bytes(b))
        };
        let read_u32 = |rd: &mut BufReader<File>| -> Result<u32, String> {
            let mut b = [0u8; 4];
            rd.read_exact(&mut b).map_err(|e| e.to_string())?;
            Ok(u32::from_le_bytes(b))
        };
        let mut restored_vsts: Vec<SavedVstSlotState> = Vec::new();
        loop {
            let mut tag = [0u8; 4];
            if r.read_exact(&mut tag).is_err() {
                break;
            }
            match &tag {
                b"PED1" => {
                    if let Ok(tc) = read_u8(&mut r) {
                        for t in 0..(tc as usize) {
                            if let Ok(len) = read_u32(&mut r) {
                                let mut buf = vec![0u8; (len as usize).min(65536)];
                                if r.read_exact(&mut buf).is_ok() && t < self.track_count {
                                    if let Ok(s) = std::str::from_utf8(&buf) {
                                        if let Some(parsed) = crate::presets::CustomAmpPreset::parse_line(s) {
                                            let was_en = self.track_dsps[t].settings.amp.enabled;
                                            self.track_dsps[t].settings.amp = parsed.settings;
                                            self.track_dsps[t].settings.amp.enabled = was_en;
                                        }
                                    }
                                }
                            }
                        }
                    }
                    if let Ok(ccnt) = read_u32(&mut r) {
                        let mut existing = crate::presets::CustomAmpPreset::load_all();
                        let mut added_any = false;
                        for _ in 0..(ccnt as usize).min(256) {
                            if let Ok(len) = read_u32(&mut r) {
                                let mut buf = vec![0u8; (len as usize).min(65536)];
                                if r.read_exact(&mut buf).is_ok() {
                                    if let Ok(s) = std::str::from_utf8(&buf) {
                                        if let Some(cp) = crate::presets::CustomAmpPreset::parse_line(s) {
                                            if !existing.iter().any(|e| e.name == cp.name) {
                                                existing.push(cp);
                                                added_any = true;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        if added_any {
                            crate::presets::CustomAmpPreset::save_all(&existing);
                        }
                    }
                }
                b"MID1" => {
                    // Backward-compatible loader for legacy 8-bank MID1 chunks
                    let mut legacy_pats: Vec<(String, Vec<MidiNote>)> = Vec::new();
                    if let Ok(banks) = read_u8(&mut r) {
                        for b in 0..(banks as usize) {
                            let name_len = read_u16(&mut r).unwrap_or(0) as usize;
                            let mut nb = vec![0u8; name_len.min(64)];
                            let _ = r.read_exact(&mut nb);
                            let _length_bars = read_u8(&mut r).unwrap_or(2).clamp(1, 4);
                            let n_cnt = read_u32(&mut r).unwrap_or(0) as usize;
                            let mut notes = Vec::with_capacity(n_cnt.min(4096));
                            for _ in 0..n_cnt.min(4096) {
                                let pitch = read_u8(&mut r).unwrap_or(60);
                                let velocity = read_u8(&mut r).unwrap_or(100);
                                let start_step = read_u16(&mut r).unwrap_or(0);
                                let len_steps = read_u16(&mut r).unwrap_or(2).max(1);
                                notes.push(MidiNote { pitch, start_step, len_steps, velocity });
                            }
                            let name = String::from_utf8(nb)
                                .ok()
                                .filter(|s| !s.trim().is_empty())
                                .unwrap_or_else(|| format!("MIDI {:02}", b + 1));
                            legacy_pats.push((name, notes));
                        }
                    }
                    let mc_cnt = read_u32(&mut r).unwrap_or(0) as usize;
                    self.midi_clips.clear();
                    for _ in 0..mc_cnt.min(1024) {
                        let id = read_u64(&mut r).unwrap_or(0) as usize;
                        let track = (read_u64(&mut r).unwrap_or(0) as usize).min(MAX_TRACKS - 1);
                        let pattern_slot = read_u64(&mut r).unwrap_or(0) as usize;
                        let start_bar = read_u64(&mut r).unwrap_or(0) as usize;
                        let length_bars = (read_u64(&mut r).unwrap_or(2) as usize).clamp(1, 256);
                        self.next_midi_clip_id = self.next_midi_clip_id.max(id + 1);
                        let (name, notes) = legacy_pats
                            .get(pattern_slot)
                            .cloned()
                            .unwrap_or_else(|| (format!("MIDI {:02}", id + 1), Vec::new()));
                        self.midi_clips.push(MidiClip { id, name, track, start_bar, length_bars, repeats: 1, notes });
                    }
                }
                b"MID2" | b"MID3" => {
                    let has_repeats = &tag == b"MID3";
                    let mc_cnt = read_u32(&mut r).unwrap_or(0) as usize;
                    self.midi_clips.clear();
                    for _ in 0..mc_cnt.min(2048) {
                        let id = read_u64(&mut r).unwrap_or(0) as usize;
                        let nl = read_u16(&mut r).unwrap_or(0) as usize;
                        let mut nb = vec![0u8; nl.min(64)];
                        let _ = r.read_exact(&mut nb);
                        let name = String::from_utf8(nb)
                            .ok()
                            .filter(|s| !s.trim().is_empty())
                            .unwrap_or_else(|| format!("MIDI {:02}", id + 1));
                        let track = (read_u64(&mut r).unwrap_or(0) as usize).min(MAX_TRACKS - 1);
                        let start_bar = read_u64(&mut r).unwrap_or(0) as usize;
                        let length_bars = (read_u64(&mut r).unwrap_or(4) as usize).clamp(1, 256);
                        let repeats = if has_repeats {
                            (read_u64(&mut r).unwrap_or(1) as usize).clamp(1, 4096)
                        } else {
                            1
                        };
                        let n_cnt = read_u32(&mut r).unwrap_or(0) as usize;
                        let mut notes = Vec::with_capacity(n_cnt.min(8192));
                        for _ in 0..n_cnt.min(8192) {
                            let pitch = read_u8(&mut r).unwrap_or(60);
                            let velocity = read_u8(&mut r).unwrap_or(100);
                            let start_step = read_u16(&mut r).unwrap_or(0);
                            let len_steps = read_u16(&mut r).unwrap_or(2).max(1);
                            notes.push(MidiNote { pitch, start_step, len_steps, velocity });
                        }
                        self.next_midi_clip_id = self.next_midi_clip_id.max(id + 1);
                        self.midi_clips.push(MidiClip { id, name, track, start_bar, length_bars, repeats, notes });
                    }
                }
                b"TRK1" => {
                    if let Ok(tc) = read_u8(&mut r) {
                        for t in 0..(tc as usize) {
                            let l = read_u16(&mut r).unwrap_or(0) as usize;
                            let mut nb = vec![0u8; l.min(64)];
                            if r.read_exact(&mut nb).is_ok() && t < MAX_TRACKS {
                                if let Ok(s) = String::from_utf8(nb) {
                                    let trimmed = s.trim();
                                    if !trimmed.is_empty() {
                                        self.track_names[t] = trimmed.to_string();
                                    }
                                }
                            }
                        }
                    }
                }
                b"VST1" => {
                    let cnt = read_u32(&mut r).unwrap_or(0) as usize;
                    for _ in 0..cnt.min(MAX_TRACKS * crate::vst_host::MAX_VST_SLOTS) {
                        let t = read_u8(&mut r).unwrap_or(0) as usize;
                        let s = read_u8(&mut r).unwrap_or(0) as usize;
                        let format = read_u8(&mut r).unwrap_or(0);
                        let enabled = read_u8(&mut r).unwrap_or(1) != 0;
                        let pl = read_u32(&mut r).unwrap_or(0) as usize;
                        let mut pb = vec![0u8; pl.min(4096)];
                        let _ = r.read_exact(&mut pb);
                        let path = String::from_utf8_lossy(&pb).to_string();
                        let pcnt = read_u32(&mut r).unwrap_or(0) as usize;
                        let mut params = Vec::with_capacity(pcnt.min(512));
                        for _ in 0..pcnt.min(512) {
                            params.push(read_f32(&mut r).unwrap_or(0.5));
                        }
                        if t < MAX_TRACKS && s < crate::vst_host::MAX_VST_SLOTS && !path.is_empty() {
                            restored_vsts.push(SavedVstSlotState {
                                track: t,
                                slot: s,
                                format,
                                path,
                                enabled,
                                params,
                            });
                        }
                    }
                }
                b"SYN3" => {
                    if let Ok(cnt_u8) = read_u8(&mut r) {
                        for t in 0..(cnt_u8 as usize) {
                            let osc2_iv = read_u8(&mut r).unwrap_or(0) as i8;
                            let f24 = read_u8(&mut r).unwrap_or(0) != 0;
                            let n_lvl = read_f32(&mut r).unwrap_or(0.0);
                            if t < MAX_TRACKS {
                                self.track_synth_params[t].osc2_interval = osc2_iv;
                                self.track_synth_params[t].filter_24db = f24;
                                self.track_synth_params[t].noise_level = n_lvl;
                                self.track_synths[t].apply_track_config(
                                    self.track_synth_engine[t],
                                    self.track_synth_preset[t],
                                    self.track_synth_params[t],
                                );
                            }
                        }
                        let act_t = self.synth_track.min(MAX_TRACKS - 1);
                        let eng_idx = self.track_synth_engine[act_t] as usize;
                        if eng_idx < SYNTH_ENGINE_COUNT {
                            self.synth.params_bank[eng_idx] = self.track_synth_params[act_t];
                        }
                        self.synth.apply_params(self.track_synth_params[act_t]);
                    }
                }
                b"EXT1" => {
                    if let (Ok(mg), Ok(mv), Ok(ms), Ok(cb), Ok(od), Ok(at), Ok(db)) = (
                        read_f32(&mut r),
                        read_f32(&mut r),
                        read_u8(&mut r),
                        read_u8(&mut r),
                        read_u8(&mut r),
                        read_u8(&mut r),
                        read_u8(&mut r),
                    ) {
                        self.master_tape.gain = mg.clamp(0.0, 2.0);
                        self.metro_volume = mv.clamp(0.0, 2.0);
                        self.metro_sound = ms.min(2);
                        self.count_in_bars = cb.clamp(1, 2);
                        self.overdub_mode = od != 0;
                        self.active_track = (at as usize).min(self.track_count.saturating_sub(1));
                        for s in 0..(db as usize) {
                            let p_u8 = read_u8(&mut r).unwrap_or(0) as usize;
                            if s < DRUM_BANKS {
                                self.drum_slot_presets[s] = DrumPreset::ALL
                                    .get(p_u8)
                                    .copied()
                                    .unwrap_or(DrumPreset::IndieRock);
                            }
                        }
                        if let Ok(tc) = read_u8(&mut r) {
                            for t in 0..(tc as usize) {
                                let dp = read_u8(&mut r).unwrap_or(0) as usize;
                                let rp = read_u8(&mut r).unwrap_or(0) as usize;
                                let cp = read_u8(&mut r).unwrap_or(0) as usize;
                                let bp = read_u8(&mut r).unwrap_or(0) as usize;
                                if t < self.track_count {
                                    self.track_dsps[t].settings.delay_preset = dp;
                                    self.track_dsps[t].settings.reverb_preset = rp;
                                    self.track_dsps[t].settings.chorus_preset = cp;
                                    self.track_dsps[t].settings.chip_preset = bp;
                                }
                            }
                        }
                    }
                }
                b"AUT2" => {
                    if let Ok(mg_lane) = Self::read_auto_lane(&mut r) {
                        self.master_auto.gain = mg_lane;
                    }
                    if let Ok(tc) = read_u8(&mut r) {
                        for t in 0..(tc as usize) {
                            let vs = read_u8(&mut r).unwrap_or(0);
                            let vp = read_u16(&mut r).unwrap_or(0);
                            let lane = Self::read_auto_lane(&mut r).unwrap_or_default();
                            if t < MAX_TRACKS {
                                self.track_auto[t].vst_slot = vs.min((crate::vst_host::MAX_VST_SLOTS - 1) as u8);
                                self.track_auto[t].vst_param_idx = vp;
                                self.track_auto[t].vst_param = lane;
                            }
                        }
                    }
                }
                _ => break,
            }
        }
        if !restored_vsts.is_empty() {
            self.pending_vst_restore = Some(Arc::new(restored_vsts));
        }

        // Legacy project migration: any track containing drum or MIDI clips becomes TrackRole::Midi
        for dc in &self.drum_clips {
            if dc.track < self.track_count {
                self.track_roles[dc.track] = TrackRole::Midi;
            }
        }
        for mc in &self.midi_clips {
            if mc.track < self.track_count {
                self.track_roles[mc.track] = TrackRole::Midi;
            }
        }

        self.max_recorded = sample_count;
        self.current_project_file = Some(display_name.clone());
        self.dirty = false;
        Ok(format!("LOADED: {}", display_name))
    }

    fn render_export_target(
        &self,
        wav_path_buf: &std::path::Path,
        format: ExportFormat,
        stem_track: Option<usize>,
        options: ExportOptions,
        start_sample: usize,
        end_sample: usize,
        progress_base: f32,
        progress_span: f32,
    ) -> Result<(), String> {
        let spec = WavSpec {
            channels: 2,
            sample_rate: self.sample_rate as u32,
            bits_per_sample: 24,
            sample_format: SampleFormat::Int,
        };

        let spb = self.samples_per_bar().max(1);
        let sr_usize = self.sample_rate as usize;
        let mut offline_dsps: [TrackChannelDsp; MAX_TRACKS] =
            std::array::from_fn(|_| TrackChannelDsp::new(sr_usize));
        for t in 0..self.track_count {
            let mut st = self.track_dsps[t].settings;
            if !options.include_eq {
                st.eq_low = 0.0;
                st.eq_mid = 0.0;
                st.eq_high = 0.0;
            }
            if !options.include_fx {
                st.delay_enabled = false;
                st.reverb_enabled = false;
                st.chorus_enabled = false;
                st.chip_enabled = false;
                st.amp.enabled = false;
            }
            offline_dsps[t].settings = st;
        }
        let mut offline_pans = self.pans;
        let mut offline_master = MasterTapeDsp {
            enabled: self.master_tape.enabled && options.include_fx,
            drive: self.master_tape.drive,
            grain: self.master_tape.grain,
            gain: self.master_gain,
            wow_phase: 0.0,
            rng_state: 0x9E37_79B9,
        };
        let mut offline_speed = self.master_speed;

        let mut offline_drums = LoFiAcousticDrums::new();
        offline_drums.patterns = self.drums.patterns;
        offline_drums.active_slot = self.drums.active_slot;
        offline_drums.kit_mode = self.drums.kit_mode;
        offline_drums.lofi_tone = self.drums.lofi_tone;
        offline_drums.swing = self.drums.swing;
        offline_drums.volume = self.drums.volume;
        let mut last_off_step: Option<(usize, usize)> = None;

        let has_any_midi_clips = !self.midi_clips.is_empty();
        let mut offline_synths: Box<[OmnichordSynth; MAX_TRACKS]> = Box::new(std::array::from_fn(|t| {
            let mut s = OmnichordSynth::new();
            s.apply_track_config(
                self.track_synth_engine[t],
                self.track_synth_preset[t],
                self.track_synth_params[t],
            );
            s
        }));
        let mut last_off_midi_step: [Option<usize>; MAX_TRACKS] = [None; MAX_TRACKS];

        let mut wav_writer_opt = if format == ExportFormat::Wav {
            Some(WavWriter::create(wav_path_buf, spec).map_err(|e| format!("EXPORT ERROR: {}", e))?)
        } else {
            None
        };
        let mut mp3_file_opt = if format == ExportFormat::Mp3 {
            let mp3_path_buf = wav_path_buf.with_extension("mp3");
            Some(std::fs::File::create(&mp3_path_buf).map_err(|e| format!("EXPORT ERROR: {}", e))?)
        } else {
            None
        };
        let mut mp3_enc = rusty_mp3::Mp3Encode::new();
        let src_sr_u32 = self.sample_rate.round().max(8000.0) as u32;
        let mp3_sr = match src_sr_u32 {
            32000 => 32000,
            44100 => 44100,
            _ => 48000,
        };
        let mp3_ratio = (mp3_sr as f64) / (self.sample_rate as f64).max(8000.0);
        let mut mp3_resamp_acc: f64 = 0.0;
        let mut mp3_prev_l: f32 = 0.0;
        let mut mp3_prev_r: f32 = 0.0;
        let mp3_header = rusty_mp3::header::FrameHeader {
            version: rusty_mp3::header::MpegVersion::V1,
            crc_protected: false,
            bitrate_kbps: 320,
            sample_rate: mp3_sr,
            padding: false,
            channel_mode: rusty_mp3::frame::ChannelMode::Stereo,
            copyright: false,
            original: true,
            emphasis: 0,
        };
        let mut mp3_l: Vec<f32> = Vec::with_capacity(1152);
        let mut mp3_r: Vec<f32> = Vec::with_capacity(1152);

        {
            let any_solo = self.soloed[..self.track_count].iter().any(|&s| s);
            let mut pos_f = start_sample as f64;
            let end_f = end_sample.min(MAX_SAMPLES) as f64;
            let total_span_f = (end_f - pos_f).max(1.0);
            let mut iter_count = 0usize;

            while pos_f < end_f {
                if iter_count & 4095 == 0 {
                    let frac = ((pos_f - start_sample as f64) / total_span_f) as f32;
                    let pct = ((progress_base + frac.clamp(0.0, 1.0) * progress_span) * 1000.0)
                        .round()
                        .clamp(0.0, 1000.0) as u32;
                    self.export_progress.store(pct, Ordering::Relaxed);
                }
                iter_count += 1;
                let i = pos_f as usize;
                if options.include_auto {
                    Self::apply_master_automation_at(
                        &self.master_auto,
                        &mut offline_master,
                        &mut offline_speed,
                        i,
                    );
                }
                let speed_step = if offline_master.enabled {
                    (offline_speed as f64).clamp(0.4, 1.6)
                } else {
                    1.0
                };

                let drum_info = Self::calc_active_drum_step(
                    i,
                    spb,
                    self.drums.swing,
                    &self.drum_clips,
                    self.drums_focus,
                    self.active_track,
                    self.drums.active_slot,
                );
                let mut drum_track = None;

                if let Some((dt, slot, step_idx)) = drum_info {
                    drum_track = Some(dt);
                    if last_off_step != Some((slot, step_idx)) {
                        for v in 0..DRUM_VOICES {
                            let vel = offline_drums.patterns[slot][v][step_idx];
                            if vel > 0 {
                                offline_drums.trigger_voice(v, vel);
                            }
                        }
                        last_off_step = Some((slot, step_idx));
                    }
                } else {
                    last_off_step = None;
                }
                let drum_sig = offline_drums.process(self.sample_rate * speed_step as f32);

                if has_any_midi_clips && spb >= MIDI_STEPS_PER_BAR as usize {
                    let cur_bar = i / spb;
                    let step_in_bar = ((i % spb) * (MIDI_STEPS_PER_BAR as usize)) / spb;
                    for t in 0..self.track_count {
                        let active_mc = self
                            .midi_clips
                            .iter()
                            .find(|mc| mc.track == t && cur_bar >= mc.start_bar && cur_bar < mc.start_bar + mc.total_bars());
                        if let Some(mc) = active_mc {
                            let rel_bar = (cur_bar - mc.start_bar) % mc.length_bars.max(1);
                            let clip_step = (rel_bar * MIDI_STEPS_PER_BAR as usize) + step_in_bar;
                            let total_u16 = mc.total_steps().max(1);
                            if last_off_midi_step[t] != Some(clip_step) {
                                let step_u16 = clip_step as u16;
                                for n in &mc.notes {
                                    if n.start_step < total_u16 {
                                        let eff_end = (n.start_step + n.len_steps).min(total_u16) % total_u16;
                                        if eff_end == step_u16 {
                                            offline_synths[t].note_off(n.pitch as i32);
                                        }
                                    }
                                }
                                for n in &mc.notes {
                                    if n.start_step < total_u16 && n.start_step == step_u16 {
                                        offline_synths[t].note_on(n.pitch as i32);
                                    }
                                }
                                last_off_midi_step[t] = Some(clip_step);
                            }
                        } else if last_off_midi_step[t].is_some() {
                            offline_synths[t].all_notes_off();
                            last_off_midi_step[t] = None;
                        }
                    }
                }

                let mut sum_l = 0.0f32;
                let mut sum_r = 0.0f32;
                for t in 0..self.track_count {
                    if let Some(st) = stem_track {
                        if t != st {
                            continue;
                        }
                    } else if any_solo {
                        if !self.soloed[t] {
                            continue;
                        }
                    } else if self.muted[t] {
                        continue;
                    }

                    if options.include_auto {
                        Self::apply_track_automation_at(
                            &self.track_auto[t],
                            &mut offline_dsps[t],
                            &mut offline_pans[t],
                            i,
                        );
                        if !options.include_eq {
                            offline_dsps[t].settings.eq_low = 0.0;
                            offline_dsps[t].settings.eq_mid = 0.0;
                            offline_dsps[t].settings.eq_high = 0.0;
                        }
                        if !options.include_fx {
                            offline_dsps[t].settings.delay_enabled = false;
                            offline_dsps[t].settings.reverb_enabled = false;
                            offline_dsps[t].settings.chorus_enabled = false;
                            offline_dsps[t].settings.chip_enabled = false;
                        }
                    }
                    let extra_drum = if drum_track == Some(t) { drum_sig } else { 0.0 };
                    let extra_midi = if has_any_midi_clips && offline_synths[t].has_active_sound() {
                        offline_synths[t].process(self.sample_rate * speed_step as f32)
                    } else {
                        0.0
                    };
                    let track_s =
                        Self::read_track_sample_interp(&self.tracks, &self.audio_clips, t, pos_f);
                    let wet_t =
                        offline_dsps[t].process(track_s + extra_drum + extra_midi, self.sample_rate, self.bpm);
                    let angle = (offline_pans[t] + 1.0) * 0.25 * PI;
                    sum_l += wet_t * angle.cos();
                    sum_r += wet_t * angle.sin();
                }
                let (m_l, m_r) = offline_master.process_stereo(sum_l, sum_r, self.sample_rate);
                let out_s_l = crate::dsp::fast_tanh(m_l * 0.85).clamp(-1.0, 1.0);
                let out_s_r = crate::dsp::fast_tanh(m_r * 0.85).clamp(-1.0, 1.0);

                if let Some(ref mut writer) = wav_writer_opt {
                    writer
                        .write_sample((out_s_l * 8_388_607.0) as i32)
                        .map_err(|e| format!("EXPORT ERROR: {}", e))?;
                    writer
                        .write_sample((out_s_r * 8_388_607.0) as i32)
                        .map_err(|e| format!("EXPORT ERROR: {}", e))?;
                }
                if let Some(ref mut mp3_f) = mp3_file_opt {
                    if (mp3_ratio - 1.0).abs() < 1e-4 {
                        mp3_l.push(out_s_l);
                        mp3_r.push(out_s_r);
                    } else {
                        mp3_resamp_acc += mp3_ratio;
                        while mp3_resamp_acc >= 1.0 {
                            mp3_resamp_acc -= 1.0;
                            let frac = (1.0 - mp3_resamp_acc / mp3_ratio).clamp(0.0, 1.0) as f32;
                            mp3_l.push(mp3_prev_l + (out_s_l - mp3_prev_l) * frac);
                            mp3_r.push(mp3_prev_r + (out_s_r - mp3_prev_r) * frac);
                        }
                        mp3_prev_l = out_s_l;
                        mp3_prev_r = out_s_r;
                    }
                    while mp3_l.len() >= 1152 {
                        use std::io::Write;
                        let chunk_l: Vec<f32> = mp3_l.drain(..1152).collect();
                        let chunk_r: Vec<f32> = mp3_r.drain(..1152).collect();
                        let bytes = mp3_enc
                            .encode_frame(&mp3_header, &[&chunk_l, &chunk_r], None)
                            .map_err(|_| "EXPORT ERROR: MP3 ENCODE".to_string())?;
                        mp3_f
                            .write_all(&bytes)
                            .map_err(|e| format!("EXPORT ERROR: {}", e))?;
                    }
                }

                pos_f += speed_step;
            }
        }
        if let Some(writer) = wav_writer_opt {
            writer
                .finalize()
                .map_err(|e| format!("EXPORT ERROR: {}", e))?;
        }
        if let Some(mut mp3_f) = mp3_file_opt {
            if !mp3_l.is_empty() {
                use std::io::Write;
                mp3_l.resize(1152, 0.0);
                mp3_r.resize(1152, 0.0);
                let bytes = mp3_enc
                    .encode_frame(&mp3_header, &[&mp3_l, &mp3_r], None)
                    .map_err(|_| "EXPORT ERROR: MP3 ENCODE".to_string())?;
                mp3_f
                    .write_all(&bytes)
                    .map_err(|e| format!("EXPORT ERROR: {}", e))?;
            }
            std::io::Write::flush(&mut mp3_f).map_err(|e| format!("EXPORT ERROR: {}", e))?;
        }
        Ok(())
    }

    fn export_audio_file(&mut self, base_name: &str, format: ExportFormat, options: ExportOptions) -> String {
        let raw_trim = base_name.trim();
        let stripped = if raw_trim.len() >= 4
            && (raw_trim[raw_trim.len() - 4..].eq_ignore_ascii_case(".wav")
                || raw_trim[raw_trim.len() - 4..].eq_ignore_ascii_case(".mp3"))
        {
            &raw_trim[..raw_trim.len() - 4]
        } else {
            raw_trim
        };
        let name = crate::types::sanitize_filename(stripped, "fihhlab_mix");

        let (loop_start, loop_end) = self.loop_sample_bounds();
        let spb = self.samples_per_bar().max(1);
        let max_drum_sample = self
            .drum_clips
            .iter()
            .map(|c| (c.start_bar + c.length_bars) * spb)
            .max()
            .unwrap_or(0);
        let max_audio_clip_sample = self.audio_clips.iter().map(|c| c.timeline_end()).max().unwrap_or(0);

        let max_midi_clip_sample = self
            .midi_clips
            .iter()
            .map(|c| (c.start_bar + c.total_bars()) * spb)
            .max()
            .unwrap_or(0);

        let (start_sample, end_sample) = if self.loop_enabled && loop_end > loop_start {
            (loop_start, loop_end)
        } else {
            (0, max_drum_sample.max(max_audio_clip_sample).max(max_midi_clip_sample).max(self.sample_rate as usize))
        };

        let out_dir = projects_dir();

        self.export_progress.store(0, Ordering::Relaxed);
        self.export_stage.store(0, Ordering::Relaxed);

        if options.stems_mode {
            let stems_dir = out_dir.join(format!("{}_stems", name));
            if let Err(e) = std::fs::create_dir_all(&stems_dir) {
                return format!("EXPORT ERROR: {}", e);
            }
            let used_tracks: Vec<usize> = (0..self.track_count)
                .filter(|&t| {
                    self.audio_clips.iter().any(|c| c.track == t)
                        || self.drum_clips.iter().any(|c| c.track == t)
                        || self.midi_clips.iter().any(|c| c.track == t)
                })
                .collect();
            if used_tracks.is_empty() {
                return "NO USED TRACKS FOR STEMS".to_string();
            }
            let total_stems = used_tracks.len() as f32;
            let mut exported = 0usize;
            for (idx, &t) in used_tracks.iter().enumerate() {
                self.export_stage.store((t + 1) as u32, Ordering::Relaxed);
                let stem_wav = stems_dir.join(format!("{}_TRK{:02}.wav", name, t + 1));
                let base = idx as f32 / total_stems;
                let span = 1.0 / total_stems;
                if self
                    .render_export_target(&stem_wav, format, Some(t), options, start_sample, end_sample, base, span)
                    .is_ok()
                {
                    exported += 1;
                }
            }
            self.export_progress.store(1000, Ordering::Relaxed);
            if exported == 0 {
                return "EXPORT ERROR".to_string();
            }
            return format!("EXPORTED {} STEMS -> {}_stems", exported, name);
        }

        let wav_path_buf = out_dir.join(format!("{}.wav", name));
        if self
            .render_export_target(&wav_path_buf, format, None, options, start_sample, end_sample, 0.0, 1.0)
            .is_err()
        {
            return "EXPORT ERROR".to_string();
        }
        self.export_progress.store(1000, Ordering::Relaxed);

        let ext = match format {
            ExportFormat::Mp3 if wav_path_buf.with_extension("mp3").exists() => "mp3",
            _ => "wav",
        };
        format!("EXPORTED: {}.{}", name, ext)
    }

    pub fn process_audio_buffers(
        &mut self,
        input: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
        _has_in: bool,
        _has_out_l: bool,
        _has_out_r: bool,
    ) {
        #[cfg(target_arch = "x86_64")]
        unsafe {
            // Enable hardware Flush-To-Zero (FTZ) + Denormals-Are-Zero (DAZ) on the audio thread
            // to prevent 100x+ x86_64 subnormal float stalls in IIR filters, reverbs, and VST/CLAP plugins.
            let mut mxcsr: u32 = 0;
            std::arch::asm!("stmxcsr [{}]", in(reg) &mut mxcsr, options(nostack, preserves_flags));
            if (mxcsr & 0x8040) != 0x8040 {
                mxcsr |= 0x8040;
                std::arch::asm!("ldmxcsr [{}]", in(reg) &mxcsr, options(nostack, preserves_flags));
            }
        }

        let mut had_cmd = false;
        while let Ok(cmd) = self.cmd_rx.pop() {
            had_cmd = true;
            if !matches!(
                cmd,
                TransportCmd::SetSynthFocus(_)
                    | TransportCmd::SetDrumsFocus(_)
                    | TransportCmd::SetTunerFocus(_)
                    | TransportCmd::TapeScrub { .. }
            ) {
                self.peaks_dirty = true;
            }
            match cmd {
                TransportCmd::NewProject { track_count } => {
                    self.reset_session(track_count);
                    self.pending_banner = Some(format!("NEW {}-TRACK SESSION", self.track_count));
                }
                TransportCmd::Undo => {
                    if self.apply_undo() {
                        self.pending_banner = Some("UNDO".to_string());
                    } else {
                        self.pending_banner = Some("NOTHING TO UNDO".to_string());
                    }
                }
                TransportCmd::Play => {
                    self.count_in_samples_left = 0;
                    self.last_triggered_drum_step = None;
                    self.is_playing = true;
                }
                TransportCmd::Stop => {
                    let (loop_start, _) = self.loop_sample_bounds();
                    if self.is_recording {
                        let ph = self.playhead;
                        let spb = self.samples_per_bar();
                        Self::push_recorded_clip(
                            &mut self.tracks,
                            self.armed_tracks,
                            &self.track_roles,
                            self.active_track,
                            &mut self.rec_start_sample,
                            &mut self.next_clip_id,
                            &mut self.audio_clips,
                            &mut self.peak_cache,
                            self.overdub_mode,
                            spb,
                            ph,
                        );
                        self.flush_recorded_midi_notes();
                    }
                    if !self.is_playing && !self.is_recording && self.count_in_samples_left == 0 {
                        let target = if self.loop_enabled { loop_start } else { 0 };
                        self.playhead = target;
                        self.playhead_f64 = target as f64;
                    }
                    self.is_playing = false;
                    self.is_recording = false;
                    self.count_in_samples_left = 0;
                    self.last_triggered_drum_step = None;
                    self.midi_audition = false;
                    self.last_midi_audition_step = None;
                    for t in 0..MAX_TRACKS {
                        self.track_synths[t].all_notes_off();
                        self.last_midi_play_step[t] = None;
                    }
                }
                TransportCmd::RecordToggle => {
                    if self.is_recording || self.count_in_samples_left > 0 {
                        if self.is_recording {
                            let ph = self.playhead;
                            let spb = self.samples_per_bar();
                            Self::push_recorded_clip(
                                &mut self.tracks,
                                self.armed_tracks,
                                &self.track_roles,
                                self.active_track,
                                &mut self.rec_start_sample,
                                &mut self.next_clip_id,
                                &mut self.audio_clips,
                                &mut self.peak_cache,
                                self.overdub_mode,
                                spb,
                                ph,
                            );
                            self.flush_recorded_midi_notes();
                        }
                        self.is_recording = false;
                        self.is_playing = false;
                        self.count_in_samples_left = 0;
                    } else {
                        self.push_undo_snapshot();
                        let target_t = self.armed_track.unwrap_or(self.active_track).min(self.track_count - 1);
                        if !self.armed_tracks[..self.track_count].iter().any(|&a| a) {
                            self.armed_tracks[target_t] = true;
                        }
                        self.armed_track = (0..self.track_count).find(|&i| self.armed_tracks[i]);
                        self.active_track = target_t;
                        self.pending_banner = Some(format!("REC -> TRK {:02}", target_t + 1));

                        let (loop_start, loop_end) = self.loop_sample_bounds();
                        if self.loop_enabled && loop_end > loop_start {
                            self.playhead = loop_start;
                            self.playhead_f64 = loop_start as f64;
                        }
                        if self.count_in_enabled {
                            let spb = ((60.0 / self.bpm.max(40.0)) * self.sample_rate) as usize;
                            let beats = (self.count_in_bars.clamp(1, 2) as usize) * 4;
                            self.count_in_samples_left = spb * beats;
                            self.is_playing = false;
                            self.is_recording = false;
                        } else {
                            self.rec_start_sample = Some(self.playhead);
                            self.is_recording = true;
                            self.is_playing = true;
                        }
                    }
                }
                TransportCmd::Rewind => {
                    if self.is_recording {
                        let ph = self.playhead;
                        let spb = self.samples_per_bar();
                        Self::push_recorded_clip(
                            &mut self.tracks,
                            self.armed_tracks,
                            &self.track_roles,
                            self.active_track,
                            &mut self.rec_start_sample,
                            &mut self.next_clip_id,
                            &mut self.audio_clips,
                            &mut self.peak_cache,
                            self.overdub_mode,
                            spb,
                            ph,
                        );
                        self.flush_recorded_midi_notes();
                    }
                    let (loop_start, _) = self.loop_sample_bounds();
                    self.is_playing = false;
                    self.is_recording = false;
                    self.count_in_samples_left = 0;
                    self.last_triggered_drum_step = None;
                    self.midi_audition = false;
                    self.last_midi_audition_step = None;
                    for t in 0..MAX_TRACKS {
                        self.track_synths[t].all_notes_off();
                        self.last_midi_play_step[t] = None;
                    }
                    let target = if self.loop_enabled { loop_start } else { 0 };
                    self.playhead = target;
                    self.playhead_f64 = target as f64;
                }
                TransportCmd::Seek(pos) => {
                    let target = pos.min(MAX_SAMPLES - 1);
                    self.playhead = target;
                    self.playhead_f64 = target as f64;
                    self.last_triggered_drum_step = None;
                }
                TransportCmd::StepBars(delta) => {
                    let spb = self.samples_per_bar().max(1);
                    let cur_bar = (self.playhead as isize) / (spb as isize);
                    let target_bar = if delta < 0 && (self.playhead % spb) > (spb / 8) {
                        (cur_bar + delta + 1).max(0) as usize
                    } else {
                        (cur_bar + delta).max(0) as usize
                    };
                    let target_sample = (target_bar * spb).min(MAX_SAMPLES - 1);
                    self.playhead = target_sample;
                    self.playhead_f64 = target_sample as f64;
                    self.last_triggered_drum_step = None;
                }
                TransportCmd::SelectTrack(t) if t < self.track_count => {
                    self.active_track = t;
                    if self.synth_track != t {
                        self.synth.save_active_to_bank();
                        self.track_synth_engine[self.synth_track] = self.synth.engine;
                        self.track_synth_params[self.synth_track] =
                            self.synth.params_bank[self.synth.engine as usize];
                        self.synth_track = t;
                        let next_eng = self.track_synth_engine[t];
                        let next_p = self.track_synth_params[t];
                        self.synth.engine = next_eng;
                        self.synth.params_bank[next_eng as usize] = next_p;
                        self.synth.apply_params(next_p);
                    }
                }
                TransportCmd::ToggleArm(t) if t < self.track_count => {
                    // Logic-style exclusive Record Arm: click arms only this track (or disarms if sole armed)
                    let armed_cnt = self.armed_tracks[..self.track_count].iter().filter(|&&a| a).count();
                    if self.armed_tracks[t] && armed_cnt == 1 {
                        if self.is_recording {
                            let ph = self.playhead;
                            let spb = self.samples_per_bar();
                            Self::push_recorded_clip(
                                &mut self.tracks,
                                self.armed_tracks,
                                &self.track_roles,
                                self.active_track,
                                &mut self.rec_start_sample,
                                &mut self.next_clip_id,
                                &mut self.audio_clips,
                                &mut self.peak_cache,
                                self.overdub_mode,
                                spb,
                                ph,
                            );
                            self.flush_recorded_midi_notes();
                        }
                        self.armed_tracks = [false; MAX_TRACKS];
                        self.armed_track = None;
                        self.is_recording = false;
                        self.count_in_samples_left = 0;
                        self.pending_banner = Some(format!("DISARMED TRK {:02}", t + 1));
                    } else {
                        self.armed_tracks = [false; MAX_TRACKS];
                        self.armed_tracks[t] = true;
                        self.armed_track = Some(t);
                        self.active_track = t;
                        self.pending_banner = Some(format!("ARMED TRK {:02}", t + 1));
                    }
                }
                TransportCmd::ToggleArmAdd(t) if t < self.track_count => {
                    // Ctrl+Click additive multi-track Record Arm (record 2+ tracks simultaneously)
                    self.armed_tracks[t] = !self.armed_tracks[t];
                    let first_armed = (0..self.track_count).find(|&i| self.armed_tracks[i]);
                    if first_armed.is_none() && self.is_recording {
                        let ph = self.playhead;
                        let spb = self.samples_per_bar();
                        let mut prev = [false; MAX_TRACKS];
                        prev[t] = true;
                        Self::push_recorded_clip(
                            &mut self.tracks,
                            prev,
                            &self.track_roles,
                            self.active_track,
                            &mut self.rec_start_sample,
                            &mut self.next_clip_id,
                            &mut self.audio_clips,
                            &mut self.peak_cache,
                            self.overdub_mode,
                            spb,
                            ph,
                        );
                        self.flush_recorded_midi_notes();
                        self.is_recording = false;
                        self.count_in_samples_left = 0;
                    }
                    self.armed_track = first_armed;
                    if self.armed_tracks[t] {
                        self.active_track = t;
                    }
                    let cnt = self.armed_tracks[..self.track_count].iter().filter(|&&a| a).count();
                    self.pending_banner = Some(if cnt == 0 {
                        "DISARMED ALL".to_string()
                    } else if cnt == 1 {
                        format!("ARMED TRK {:02}", first_armed.unwrap_or(t) + 1)
                    } else {
                        format!("ARMED {} TRACKS", cnt)
                    });
                }
                TransportCmd::ToggleMute(t) if t < self.track_count => {
                    self.muted[t] = !self.muted[t];
                    self.dirty = true;
                }
                TransportCmd::ToggleSolo(t) if t < self.track_count => {
                    // Logic-style exclusive Solo: click solos ONLY this track (or clears if sole soloed)
                    let solo_cnt = self.soloed[..self.track_count].iter().filter(|&&s| s).count();
                    if self.soloed[t] && solo_cnt == 1 {
                        self.soloed = [false; MAX_TRACKS];
                    } else {
                        self.soloed = [false; MAX_TRACKS];
                        self.soloed[t] = true;
                    }
                    self.dirty = true;
                }
                TransportCmd::ToggleSoloAdd(t) if t < self.track_count => {
                    // Ctrl+Click additive multi-track Solo
                    self.soloed[t] = !self.soloed[t];
                    self.dirty = true;
                }
                TransportCmd::SetTrackPan(t, p) if t < self.track_count => {
                    self.pans[t] = p.clamp(-1.0, 1.0);
                    self.dirty = true;
                }
                TransportCmd::SetTrackFx(t, fx) if t < self.track_count => {
                    self.track_dsps[t].settings = fx;
                    self.dirty = true;
                }
                TransportCmd::SetTrackRole(t, role) if t < self.track_count => {
                    self.track_roles[t] = role;
                    if role == TrackRole::Instrument && !self.track_dsps[t].settings.amp.enabled {
                        self.track_dsps[t].settings.amp.enabled = true;
                    }
                    self.dirty = true;
                }
                TransportCmd::ToggleTrackAuto(t) if t < self.track_count => {
                    self.push_undo_snapshot();
                    self.track_auto[t].enabled = !self.track_auto[t].enabled;
                    self.dirty = true;
                }
                TransportCmd::SetTrackAutoLane { track, param, mut points } if track < self.track_count => {
                    self.push_undo_snapshot();
                    points.sort_by_key(|p| p.sample);
                    *self.track_auto[track].lane_mut(param) = points;
                    self.track_auto[track].enabled = true;
                    self.dirty = true;
                }
                TransportCmd::ClearTrackAutoLane { track, param } if track < self.track_count => {
                    self.push_undo_snapshot();
                    self.track_auto[track].lane_mut(param).clear();
                    self.dirty = true;
                }
                TransportCmd::SetTrackAutoVstTarget { track, slot, param_idx } if track < self.track_count => {
                    if slot < crate::vst_host::MAX_VST_SLOTS {
                        self.track_auto[track].vst_slot = slot as u8;
                        self.track_auto[track].vst_param_idx = param_idx.min(u16::MAX as usize) as u16;
                        self.dirty = true;
                    }
                }
                TransportCmd::ToggleMasterAuto => {
                    self.push_undo_snapshot();
                    self.master_auto.enabled = !self.master_auto.enabled;
                    self.dirty = true;
                }
                TransportCmd::SetMasterAutoLane { param, mut points } => {
                    self.push_undo_snapshot();
                    points.sort_by_key(|p| p.sample);
                    *self.master_auto.lane_mut(param) = points;
                    self.master_auto.enabled = true;
                    self.dirty = true;
                }
                TransportCmd::ClearMasterAutoLane { param } => {
                    self.push_undo_snapshot();
                    self.master_auto.lane_mut(param).clear();
                    self.dirty = true;
                }
                TransportCmd::SetSynthFocus(f) => self.synth_focus = f,
                TransportCmd::SetTrackPresetIdx { track, is_amp, idx } if track < self.track_count => {
                    if is_amp {
                        self.track_amp_presets[track] = idx;
                    } else {
                        self.track_vocal_presets[track] = idx;
                    }
                    self.dirty = true;
                }
                TransportCmd::SetDrumsFocus(f) => {
                    self.drums_focus = f;
                    if !f && self.drum_audition {
                        self.drum_audition = false;
                        self.last_triggered_drum_step = None;
                    }
                }
                TransportCmd::SetDrumAudition(on) => {
                    if on {
                        self.is_playing = false;
                        self.is_recording = false;
                        self.count_in_samples_left = 0;
                        self.drum_audition = true;
                        self.drum_audition_phase = 0;
                        self.last_triggered_drum_step = None;
                    } else {
                        self.drum_audition = false;
                        self.last_triggered_drum_step = None;
                    }
                }
                TransportCmd::SetTunerFocus(f) => {
                    self.tuner_focus = f;
                    if !f {
                        self.tuner_ring.fill(0.0);
                    }
                }
                TransportCmd::ToggleMonitor => self.monitor_enabled = !self.monitor_enabled,
                TransportCmd::ToggleOverdub => self.overdub_mode = !self.overdub_mode,
                TransportCmd::ToggleMetronome => self.metro_enabled = !self.metro_enabled,
                TransportCmd::SetMetroVolume(v) => self.metro_volume = v.clamp(0.0, 1.5),
                TransportCmd::SetMetroSound(s) => self.metro_sound = s.min(2),
                TransportCmd::SetCountInBars(b) => self.count_in_bars = b.clamp(1, 2),
                TransportCmd::SetInputGain(g) => self.input_gain = g.clamp(0.25, 4.0),
                TransportCmd::ToggleCountIn => self.count_in_enabled = !self.count_in_enabled,
                TransportCmd::SetBpm(b) => {
                    self.bpm = b.clamp(40.0, 240.0);
                    self.dirty = true;
                    let (loop_start, loop_end) = self.loop_sample_bounds();
                    if self.loop_enabled && (self.playhead < loop_start || self.playhead >= loop_end) {
                        self.playhead = loop_start;
                        self.playhead_f64 = loop_start as f64;
                    }
                }
                TransportCmd::SetViewSeconds(s) => self.view_seconds = s.clamp(2.0, 360.0),
                TransportCmd::ToggleLoop => {
                    if !self.loop_enabled {
                        if self.loop_bar_end <= self.loop_bar_start {
                            self.loop_bar_start = 0;
                            self.loop_bar_end = 4;
                        }
                        self.loop_enabled = true;
                        let (loop_start, loop_end) = self.loop_sample_bounds();
                        if self.playhead >= loop_end || self.playhead < loop_start {
                            self.playhead = loop_start;
                            self.playhead_f64 = loop_start as f64;
                        }
                    } else {
                        self.loop_enabled = false;
                    }
                }
                TransportCmd::SetLoopBars(bar_start, bar_end) => {
                    if bar_end > bar_start {
                        self.loop_bar_start = bar_start;
                        self.loop_bar_end = bar_end;
                        self.loop_enabled = true;
                        let (loop_start, loop_end) = self.loop_sample_bounds();
                        if self.playhead < loop_start || self.playhead >= loop_end {
                            self.playhead = loop_start;
                            self.playhead_f64 = loop_start as f64;
                        }
                    }
                }
                TransportCmd::ToggleMasterTape => {
                    self.master_tape.enabled = !self.master_tape.enabled;
                    self.dirty = true;
                }
                TransportCmd::SetMasterDrive(d) => {
                    self.master_tape.drive = d;
                    self.dirty = true;
                }
                TransportCmd::SetMasterGrain(g) => {
                    self.master_tape.grain = g;
                    self.dirty = true;
                }
                TransportCmd::SetMasterGain(g) => {
                    let clamped = g.clamp(0.1, 4.0);
                    self.master_gain = clamped;
                    self.master_tape.gain = clamped;
                    self.dirty = true;
                }
                TransportCmd::SetMasterSpeed(sp) => {
                    self.master_speed = sp.clamp(0.40, 1.60);
                }
                TransportCmd::TapeScrub { active, velocity } => {
                    if !self.is_recording {
                        self.tape_scrub_active = active;
                        self.tape_scrub_target = if active { velocity.clamp(-4.5, 4.5) } else { 0.0 };
                    }
                }
                TransportCmd::SetTapeReverse(rev) => {
                    if !self.is_recording {
                        self.tape_reverse = rev;
                        self.tape_scrub_active = false;
                        self.tape_scrub_target = 0.0;
                        if rev {
                            if !self.is_playing {
                                self.is_playing = true;
                            }
                            if self.playhead == 0 {
                                let spb = self.samples_per_bar();
                                let ls = (self.loop_bar_start * spb).min(MAX_SAMPLES - 1);
                                let le = (self.loop_bar_end * spb).min(MAX_SAMPLES - 1);
                                let target = if self.loop_enabled && le > ls {
                                    le.saturating_sub(1)
                                } else {
                                    self.max_recorded.max(1).min(MAX_SAMPLES - 1)
                                };
                                self.playhead = target;
                                self.playhead_f64 = target as f64;
                            }
                        } else if !self.is_playing {
                            self.is_playing = true;
                        }
                    }
                }
                TransportCmd::SetChord { root_midi, quality, held } => {
                    self.synth.root_midi = root_midi;
                    self.synth.quality = quality;
                    self.synth.chord_held = held;
                }
                TransportCmd::StrumString(s) if s < STRUM_STRINGS => {
                    self.synth.string_envs[s] = 1.0;
                }
                TransportCmd::SetSynthEngine(eng) => self.synth.set_engine(eng),
                TransportCmd::SynthNoteOn(midi) => {
                    self.synth.note_on(midi);
                    self.record_midi_note_on(midi);
                }
                TransportCmd::SynthNoteOff(midi) => {
                    self.synth.note_off(midi);
                    self.record_midi_note_off(midi);
                }
                TransportCmd::SetSynthSustain(down) => self.synth.set_sustain(down),
                TransportCmd::SetTrackSynth {
                    track,
                    engine,
                    preset_idx,
                    params,
                } if track < MAX_TRACKS => {
                    self.track_synth_engine[track] = engine;
                    self.track_synth_preset[track] = preset_idx;
                    self.track_synth_params[track] = params;
                    self.track_synths[track].apply_track_config(engine, preset_idx, params);
                    if track == self.synth_track || track == self.armed_track.unwrap_or(self.active_track) {
                        self.synth_track = track;
                        self.synth.engine = engine;
                        self.synth.preset_bank[engine as usize] = preset_idx;
                        self.synth.params_bank[engine as usize] = params;
                        self.synth.apply_params(params);
                    }
                    self.synth_sync_gen = self.synth_sync_gen.wrapping_add(1);
                }
                TransportCmd::SetSynthParams {
                    engine,
                    preset_idx,
                    params,
                } => {
                    let idx = engine as usize;
                    if idx < SYNTH_ENGINE_COUNT {
                        self.synth.preset_bank[idx] = preset_idx;
                        self.synth.params_bank[idx] = params;
                        if self.synth.engine == engine {
                            self.synth.apply_params(params);
                        }
                        let t = self.synth_track.min(MAX_TRACKS - 1);
                        self.track_synth_engine[t] = engine;
                        self.track_synth_preset[t] = preset_idx;
                        self.track_synth_params[t] = params;
                        self.track_synths[t].apply_track_config(engine, preset_idx, params);
                    }
                }
                TransportCmd::SetSynthVolume(vol) => {
                    self.synth.volume = vol.clamp(0.0, 1.0);
                    self.synth.save_active_to_bank();
                }
                TransportCmd::SetSynthRelease(rel) => {
                    self.synth.release_speed = rel.clamp(0.00003, 0.0015);
                    self.synth.save_active_to_bank();
                }
                TransportCmd::SetSynthColor(c) => {
                    self.synth.color = c.clamp(0.0, 1.0);
                    self.synth.save_active_to_bank();
                }
                TransportCmd::SetSynthDetune(d) => {
                    self.synth.detune = d.clamp(0.0, 1.0);
                    self.synth.save_active_to_bank();
                }
                TransportCmd::SetSynthResonance(r) => {
                    self.synth.resonance = r.clamp(0.0, 1.0);
                    self.synth.save_active_to_bank();
                }
                TransportCmd::SetSynthModRate(r) => {
                    self.synth.mod_rate = r.clamp(0.0, 1.0);
                    self.synth.save_active_to_bank();
                }
                TransportCmd::SetSynthModDepth(d) => {
                    self.synth.mod_depth = d.clamp(0.0, 1.0);
                    self.synth.save_active_to_bank();
                }
                TransportCmd::SetSynthAttack(a) => {
                    self.synth.attack = a.clamp(0.0, 1.0);
                    self.synth.save_active_to_bank();
                }
                TransportCmd::SetSynthWave(w) => {
                    self.synth.osc_wave = w;
                    self.synth.save_active_to_bank();
                }
                TransportCmd::SetSynthSub(s) => {
                    self.synth.sub_level = s.clamp(0.0, 1.0);
                    self.synth.save_active_to_bank();
                }
                TransportCmd::SetSynthFilterEnv(e) => {
                    self.synth.filter_env_amt = e.clamp(0.0, 1.0);
                    self.synth.save_active_to_bank();
                }
                TransportCmd::SetSynthDrive(d) => {
                    self.synth.drive = d.clamp(0.0, 1.0);
                    self.synth.save_active_to_bank();
                }
                TransportCmd::SetSynthLfoTarget(t) => {
                    self.synth.lfo_target = t;
                    self.synth.save_active_to_bank();
                }
                TransportCmd::SetSynthGlide(g) => {
                    self.synth.glide = g.clamp(0.0, 1.0);
                    self.synth.save_active_to_bank();
                }
                TransportCmd::SetSynthMono(m) => {
                    self.synth.mono_mode = m;
                    self.synth.save_active_to_bank();
                }
                TransportCmd::SetSynthOsc2Interval(iv) => {
                    self.synth.osc2_interval = iv;
                    self.synth.save_active_to_bank();
                }
                TransportCmd::SetSynthFilter24db(f24) => {
                    self.synth.filter_24db = f24;
                    self.synth.save_active_to_bank();
                }
                TransportCmd::SetSynthNoise(n) => {
                    self.synth.noise_level = n.clamp(0.0, 1.0);
                    self.synth.save_active_to_bank();
                }
                TransportCmd::SetDrumSlot(slot) => {
                    self.drums.active_slot = slot % DRUM_BANKS;
                }
                TransportCmd::SetDrumStep { voice, step, vel } => {
                    let slot = self.drums.active_slot % DRUM_BANKS;
                    if voice < DRUM_VOICES && step < DRUM_STEPS {
                        self.drums.patterns[slot][voice][step] = vel;
                        self.dirty = true;
                    }
                }
                TransportCmd::SetDrumPattern(pat) => {
                    let slot = self.drums.active_slot % DRUM_BANKS;
                    self.drums.patterns[slot] = pat;
                    self.dirty = true;
                }
                TransportCmd::SetDrumTone(t) => {
                    self.drums.lofi_tone = t.clamp(0.0, 1.0);
                    self.dirty = true;
                }
                TransportCmd::SetDrumSwing(s) => {
                    self.drums.swing = s.clamp(0.0, 0.4);
                    self.dirty = true;
                }
                TransportCmd::SetDrumVolume(v) => {
                    self.drums.volume = v.clamp(0.0, 1.5);
                    self.dirty = true;
                }
                TransportCmd::SetDrumKitMode(mode) => {
                    self.drums.kit_mode = mode;
                    self.dirty = true;
                }
                TransportCmd::TriggerDrumVoice(v) if v < DRUM_VOICES => {
                    self.drums.trigger_voice(v, 3);
                }
                TransportCmd::AddDrumClip(mut clip) => {
                    if let Some(t) = self.resolve_midi_target_track(clip.track) {
                        clip.track = t;
                        clip.length_bars = clip.length_bars.clamp(1, 4096);
                        clip.start_bar = self.clamp_bar_clip_move_without_overlap(
                            t,
                            clip.start_bar,
                            clip.length_bars,
                            None,
                            None,
                        );
                        self.push_undo_snapshot();
                        self.drum_clips.push(clip);
                        let spb = self.samples_per_bar();
                        let end_secs = ((clip.start_bar + clip.length_bars) * spb) as f32 / self.sample_rate;
                        if end_secs > self.view_seconds {
                            self.view_seconds = (end_secs + 8.0).min(MAX_TAPE_SECONDS as f32);
                        }
                        self.dirty = true;
                        let slot_let = ['A', 'B', 'C', 'D'][clip.pattern_slot % DRUM_BANKS];
                        self.pending_banner = Some(format!("PAT {} -> TRK {:02}", slot_let, clip.track + 1));
                    } else {
                        self.pending_banner = Some("TRACK HAS AUDIO — USE A MIDI TRACK".to_string());
                    }
                }
                TransportCmd::MoveDrumClip { index, new_track, new_start_bar } => {
                    let max_t = self.track_count.saturating_sub(1);
                    if index < self.drum_clips.len() {
                        let req_t = new_track.min(max_t);
                        let target_t = if self.track_roles[req_t] == TrackRole::Midi {
                            req_t
                        } else if !self.audio_clips.iter().any(|c| c.track == req_t) {
                            self.track_roles[req_t] = TrackRole::Midi;
                            req_t
                        } else {
                            self.drum_clips[index].track
                        };
                        let len_bars = self.drum_clips[index].length_bars;
                        let valid_bar = self.clamp_bar_clip_move_without_overlap(
                            target_t,
                            new_start_bar,
                            len_bars,
                            Some(index),
                            None,
                        );
                        if self.drum_clips[index].track != target_t || self.drum_clips[index].start_bar != valid_bar {
                            self.push_undo_snapshot();
                            self.drum_clips[index].track = target_t;
                            self.drum_clips[index].start_bar = valid_bar;
                            self.dirty = true;
                        }
                    }
                }
                TransportCmd::ResizeDrumClip { index, new_length_bars } => {
                    if index < self.drum_clips.len() {
                        let track = self.drum_clips[index].track;
                        let start_bar = self.drum_clips[index].start_bar;
                        let allowed_len = self.clamp_bar_clip_resize_without_overlap(
                            track,
                            start_bar,
                            new_length_bars,
                            Some(index),
                            None,
                        );
                        if self.drum_clips[index].length_bars != allowed_len {
                            self.push_undo_snapshot();
                            self.drum_clips[index].length_bars = allowed_len;
                            let spb = self.samples_per_bar();
                            let end_secs = ((start_bar + allowed_len) * spb) as f32 / self.sample_rate;
                            if end_secs > self.view_seconds {
                                self.view_seconds = (end_secs + 8.0).min(MAX_TAPE_SECONDS as f32);
                            }
                            self.dirty = true;
                        }
                    }
                }
                TransportCmd::RemoveDrumClipAt { track, bar } => {
                    self.push_undo_snapshot();
                    self.drum_clips
                        .retain(|c| !(c.track == track && bar >= c.start_bar && bar < c.start_bar + c.length_bars));
                    self.dirty = true;
                }
                TransportCmd::MoveAudioClip { id, new_track, new_start } => {
                    let max_t = self.track_count.saturating_sub(1);
                    if let Some(orig) = self.audio_clips.iter().find(|c| c.id == id).cloned() {
                        let target_t = new_track.min(max_t);
                        let valid_start =
                            self.clamp_move_without_overlap(target_t, new_start, orig.total_len(), id);
                        if orig.track != target_t || orig.timeline_start != valid_start {
                            self.push_undo_snapshot();
                            if let Some(c) = self.audio_clips.iter_mut().find(|c| c.id == id) {
                                c.track = target_t;
                                c.timeline_start = valid_start;
                                self.dirty = true;
                            }
                        }
                    }
                }
                TransportCmd::SetAudioClipRepeats { id, repeats } => {
                    if let Some(orig) = self.audio_clips.iter().find(|c| c.id == id).cloned() {
                        let base_len = orig.cycle_len();
                        let max_by_tape = (MAX_SAMPLES.saturating_sub(orig.timeline_start) / base_len).max(1);
                        let mut allowed_repeats = repeats.clamp(1, 4096).min(max_by_tape);
                        for other in &self.audio_clips {
                            if other.track == orig.track
                                && other.id != orig.id
                                && other.timeline_start >= orig.timeline_start
                            {
                                let max_len = other.timeline_start - orig.timeline_start;
                                let max_rep = (max_len / base_len).max(1);
                                allowed_repeats = allowed_repeats.min(max_rep);
                            }
                        }
                        if orig.repeats != allowed_repeats {
                            self.push_undo_snapshot();
                            if let Some(c) = self.audio_clips.iter_mut().find(|c| c.id == id) {
                                c.repeats = allowed_repeats;
                                let new_total = c.total_len();
                                c.fade_in_samples = c.fade_in_samples.min(new_total / 2);
                                c.fade_out_samples = c.fade_out_samples.min(new_total / 2);
                                self.dirty = true;
                            }
                        }
                    }
                }
                TransportCmd::TrimAudioClip {
                    id,
                    new_source_start,
                    new_source_len,
                    new_timeline_start,
                } => {
                    if let Some(orig) = self.audio_clips.iter().find(|c| c.id == id).cloned() {
                        const MIN_CLIP_LEN: usize = 256;
                        let total_src = if !orig.samples.is_empty() {
                            orig.samples.len()
                        } else {
                            MAX_SAMPLES
                        };
                        let mut src_start = new_source_start.min(total_src.saturating_sub(MIN_CLIP_LEN));
                        let max_src_len = total_src.saturating_sub(src_start).max(1);
                        let mut src_len = new_source_len.clamp(MIN_CLIP_LEN.min(max_src_len), max_src_len);
                        let mut tl_start = new_timeline_start.min(MAX_SAMPLES.saturating_sub(MIN_CLIP_LEN));

                        // Prevent overlapping left neighbor on the same track
                        let mut min_tl = 0usize;
                        for other in &self.audio_clips {
                            if other.track == orig.track
                                && other.id != orig.id
                                && other.timeline_end() <= orig.timeline_start
                            {
                                min_tl = min_tl.max(other.timeline_end());
                            }
                        }
                        if tl_start < min_tl {
                            let shift = min_tl - tl_start;
                            tl_start = min_tl;
                            src_start = (src_start + shift).min(total_src.saturating_sub(MIN_CLIP_LEN));
                            src_len = src_len.saturating_sub(shift).max(MIN_CLIP_LEN.min(total_src.saturating_sub(src_start).max(1)));
                        }

                        // Prevent overlapping right neighbor or exceeding MAX_SAMPLES
                        let mut max_end = MAX_SAMPLES;
                        for other in &self.audio_clips {
                            if other.track == orig.track
                                && other.id != orig.id
                                && other.timeline_start >= orig.timeline_end()
                            {
                                max_end = max_end.min(other.timeline_start);
                            }
                        }
                        let reps = orig.repeats.max(1);
                        let max_allowed_cycle = (max_end.saturating_sub(tl_start) / reps).max(1);
                        src_len = src_len.min(max_allowed_cycle).max(MIN_CLIP_LEN.min(max_allowed_cycle));

                        if orig.source_start != src_start
                            || orig.source_len != src_len
                            || orig.timeline_start != tl_start
                        {
                            self.push_undo_snapshot();
                            if let Some(c) = self.audio_clips.iter_mut().find(|c| c.id == id) {
                                c.source_start = src_start;
                                c.source_len = src_len;
                                c.timeline_start = tl_start;
                                let new_total = c.total_len();
                                c.fade_in_samples = c.fade_in_samples.min(new_total / 2);
                                c.fade_out_samples = c.fade_out_samples.min(new_total / 2);
                                self.dirty = true;
                            }
                        }
                    }
                }
                TransportCmd::SplitAudioClip { id, split_sample } => {
                    if let Some(pos) = self.audio_clips.iter().position(|c| c.id == id) {
                        let orig = self.audio_clips[pos].clone();
                        let total = orig.total_len();
                        let clip_start = orig.timeline_start;
                        let clip_end = clip_start + total;

                        if split_sample <= clip_start + 16 || split_sample + 16 >= clip_end {
                            self.pending_banner = Some("MOVE PLAYHEAD INSIDE CLIP TO SPLIT".to_string());
                        } else {
                            let rel = split_sample - clip_start;
                            let src_len = orig.cycle_len();
                            let src_off = if orig.repeats > 1 {
                                (rel % src_len).clamp(16, src_len.saturating_sub(16))
                            } else {
                                rel.clamp(16, src_len.saturating_sub(16))
                            };

                            if src_off >= 16 && src_len.saturating_sub(src_off) >= 16 {
                                self.push_undo_snapshot();
                                let left_len = src_off;
                                let right_len = src_len - src_off;
                                let right_tl_start = clip_start + (rel / src_len) * src_len + src_off;

                                let (left_samples, right_samples) = if !orig.samples.is_empty() {
                                    let s0 = orig.source_start.min(orig.samples.len());
                                    let s1 = (s0 + src_len).min(orig.samples.len());
                                    if orig.reversed {
                                        let smid = (s0 + (src_len - src_off)).min(s1);
                                        (
                                            orig.samples[smid..s1].to_vec(),
                                            orig.samples[s0..smid].to_vec(),
                                        )
                                    } else {
                                        let smid = (s0 + src_off).min(s1);
                                        (
                                            orig.samples[s0..smid].to_vec(),
                                            orig.samples[smid..s1].to_vec(),
                                        )
                                    }
                                } else {
                                    let s0 = orig.source_start.min(MAX_SAMPLES);
                                    let s1 = (s0 + src_len).min(MAX_SAMPLES);
                                    if orig.reversed {
                                        let smid = (s0 + (src_len - src_off)).min(MAX_SAMPLES);
                                        (
                                            self.tracks[orig.track][smid..s1].to_vec(),
                                            self.tracks[orig.track][s0..smid].to_vec(),
                                        )
                                    } else {
                                        let smid = (s0 + src_off).min(MAX_SAMPLES);
                                        (
                                            self.tracks[orig.track][s0..smid].to_vec(),
                                            self.tracks[orig.track][smid..s1].to_vec(),
                                        )
                                    }
                                };

                                let left = AudioClip {
                                    id: orig.id,
                                    track: orig.track,
                                    source_start: 0,
                                    source_len: left_len,
                                    timeline_start: clip_start,
                                    repeats: 1,
                                    fade_in_samples: orig.fade_in_samples.min(left_len / 2),
                                    fade_out_samples: 0,
                                    reversed: orig.reversed,
                                    samples: std::sync::Arc::new(left_samples),
                                };

                                let right = AudioClip {
                                    id: self.next_clip_id,
                                    track: orig.track,
                                    source_start: 0,
                                    source_len: right_len,
                                    timeline_start: right_tl_start.min(MAX_SAMPLES.saturating_sub(right_len)),
                                    repeats: 1,
                                    fade_in_samples: 0,
                                    fade_out_samples: orig.fade_out_samples.min(right_len / 2),
                                    reversed: orig.reversed,
                                    samples: std::sync::Arc::new(right_samples),
                                };

                                self.next_clip_id += 1;
                                self.audio_clips[pos] = left;
                                self.audio_clips.push(right);
                                self.dirty = true;
                                self.pending_banner = Some("CLIP SPLIT".to_string());
                            } else {
                                self.pending_banner = Some("SPLIT POINT TOO CLOSE TO EDGE".to_string());
                            }
                        }
                    } else {
                        self.pending_banner = Some("SELECT A CLIP FIRST".to_string());
                    }
                }
                TransportCmd::DuplicateAudioClip { id } => {
                    if let Some(orig) = self.audio_clips.iter().find(|c| c.id == id).cloned() {
                        let len = orig.total_len();
                        let mut target_start = orig.timeline_end();
                        let mut track_clips: Vec<(usize, usize)> = self
                            .audio_clips
                            .iter()
                            .filter(|c| c.track == orig.track && c.id != orig.id)
                            .map(|c| (c.timeline_start, c.timeline_end()))
                            .collect();
                        track_clips.sort_by_key(|&(s, _)| s);

                        for (c_start, c_end) in track_clips {
                            if target_start + len <= c_start {
                                break;
                            }
                            if target_start < c_end && target_start + len > c_start {
                                target_start = c_end;
                            }
                        }

                        let max_valid_start = MAX_SAMPLES.saturating_sub(len.max(1));
                        if target_start > max_valid_start {
                            self.pending_banner = Some("NO SPACE AT END OF TAPE".to_string());
                        } else {
                            self.push_undo_snapshot();
                            let new_start = target_start;

                        let dup = AudioClip {
                            id: self.next_clip_id,
                            track: orig.track,
                            source_start: 0,
                            source_len: orig.samples.len().max(orig.source_len),
                            timeline_start: new_start,
                            repeats: orig.repeats,
                            fade_in_samples: orig.fade_in_samples,
                            fade_out_samples: orig.fade_out_samples,
                            reversed: orig.reversed,
                            samples: orig.samples.clone(),
                        };
                        self.next_clip_id += 1;
                        self.audio_clips.push(dup);
                        let needed_secs = (new_start + len) as f32 / self.sample_rate;
                        if needed_secs > self.view_seconds {
                            self.view_seconds = (needed_secs + 8.0).min(MAX_TAPE_SECONDS as f32);
                        }
                        self.dirty = true;
                        self.pending_banner = Some("CLIP DUPLICATED".to_string());
                        }
                    }
                }
                TransportCmd::ToggleAudioClipReverse(id) => {
                    if self.audio_clips.iter().any(|c| c.id == id) {
                        self.push_undo_snapshot();
                        if let Some(c) = self.audio_clips.iter_mut().find(|c| c.id == id) {
                            c.reversed = !c.reversed;
                            let now_rev = c.reversed;
                            self.dirty = true;
                            self.pending_banner = Some(if now_rev {
                                "CLIP REVERSED".to_string()
                            } else {
                                "CLIP FORWARD".to_string()
                            });
                        }
                    }
                }
                TransportCmd::SetAudioClipFades { id, fade_in, fade_out } => {
                    if let Some(c) = self.audio_clips.iter_mut().find(|c| c.id == id) {
                        let max_fade = c.total_len() / 2;
                        let new_fi = fade_in.min(max_fade);
                        let new_fo = fade_out.min(max_fade);
                        if c.fade_in_samples != new_fi || c.fade_out_samples != new_fo {
                            c.fade_in_samples = new_fi;
                            c.fade_out_samples = new_fo;
                            self.dirty = true;
                        }
                    }
                }
                TransportCmd::PasteAudioClip { mut clip, target_track, target_start } => {
                    self.push_undo_snapshot();
                    let max_t = self.track_count.saturating_sub(1);
                    let track = target_track.min(max_t);
                    let valid_start =
                        self.find_free_slot_in_track(track, target_start, clip.total_len(), None);
                    let clip_len = if !clip.samples.is_empty() {
                        clip.samples.len()
                    } else {
                        clip.source_len
                    };
                    clip.id = self.next_clip_id;
                    self.next_clip_id += 1;
                    clip.track = track;
                    clip.source_start = 0;
                    clip.source_len = clip_len;
                    clip.timeline_start = valid_start;
                    self.audio_clips.push(clip);
                    self.dirty = true;
                    self.pending_banner = Some(format!("PASTED CLIP TO TRK {:02}", track + 1));
                }
                TransportCmd::DeleteAudioClip(id) => {
                    if let Some(pos) = self.audio_clips.iter().position(|c| c.id == id) {
                        self.push_undo_snapshot();
                        let removed = self.audio_clips.remove(pos);
                        let still_referenced = self.audio_clips.iter().any(|c| {
                            c.track == removed.track
                                && c.timeline_start < removed.timeline_end()
                                && removed.timeline_start < c.timeline_end()
                        });
                        if !still_referenced && removed.track < MAX_TRACKS {
                            let b0 = (removed.timeline_start / PEAK_BUCKET_SIZE).min(TOTAL_BUCKETS - 1);
                            let b1 = (removed.timeline_end() / PEAK_BUCKET_SIZE)
                                .min(TOTAL_BUCKETS - 1);
                            for b in b0..=b1 {
                                self.peak_cache[removed.track][b] = 0.0;
                            }
                        }
                        self.dirty = true;
                    }
                }
                TransportCmd::ImportAudioFile { path, target_track, target_start } => {
                    match self.import_audio_file(&path, target_track, target_start) {
                        Ok(msg) => self.pending_banner = Some(msg),
                        Err(e) => self.pending_banner = Some(e),
                    }
                }
                TransportCmd::InsertDecodedAudio {
                    track,
                    start,
                    samples,
                    name,
                    detected_bpm,
                } => {
                    let msg = self.insert_decoded_audio_clip(track, start, samples, &name, detected_bpm);
                    self.pending_banner = Some(msg);
                }
                TransportCmd::ClearTrack(t) if t < self.track_count => {
                    self.push_undo_snapshot();
                    if self.is_recording && self.armed_track == Some(t) {
                        self.is_recording = false;
                        self.rec_start_sample = None;
                    }
                    self.tracks[t].fill(0.0);
                    self.peak_cache[t].fill(0.0);
                    self.drum_clips.retain(|c| c.track != t);
                    self.audio_clips.retain(|c| c.track != t);
                    self.track_auto[t] = TrackAutomation::default();
                    self.dirty = true;
                    self.pending_banner = Some(format!("CLEARED TRK {:02}", t + 1));
                }
                TransportCmd::ClearAllTracks => {
                    let tc = self.track_count;
                    self.reset_session(tc);
                }
                TransportCmd::ExportAudio { filename, format, options } => {
                    let msg = self.export_audio_file(&filename, format, options);
                    self.pending_banner = Some(msg);
                }
                TransportCmd::SaveProject { path, overwrite, quit_after } => {
                    match self.save_project_fihh(&path, overwrite) {
                        Ok(msg) => {
                            self.pending_banner = Some(msg);
                            if quit_after {
                                self.quit_ready = true;
                            }
                        }
                        Err(e) => {
                            self.pending_banner = Some(e);
                        }
                    }
                }
                TransportCmd::LoadTrackVst { track, slot, plugin }
                    if track < MAX_TRACKS && slot < crate::vst_host::MAX_VST_SLOTS =>
                {
                    if let Ok(mut guard) = plugin.try_lock() {
                        if let Some(loaded) = guard.take() {
                            self.pending_banner = Some(format!("VST: {}", loaded.processor.name()));
                            self.track_vsts[track][slot] = Some(loaded);
                        }
                    }
                }
                TransportCmd::UnloadTrackVst { track, slot }
                    if track < MAX_TRACKS && slot < crate::vst_host::MAX_VST_SLOTS =>
                {
                    self.track_vsts[track][slot] = None;
                }
                TransportCmd::ToggleTrackVst { track, slot }
                    if track < MAX_TRACKS && slot < crate::vst_host::MAX_VST_SLOTS =>
                {
                    if let Some(v) = &mut self.track_vsts[track][slot] {
                        v.enabled = !v.enabled;
                    }
                }
                TransportCmd::SetTrackVstParam { track, slot, param_idx, value }
                    if track < MAX_TRACKS && slot < crate::vst_host::MAX_VST_SLOTS =>
                {
                    if let Some(v) = &mut self.track_vsts[track][slot] {
                        let clamped = value.clamp(0.0, 1.0);
                        v.processor.set_param(param_idx, clamped);
                        if let Some(p) = v.cached_params.get_mut(param_idx) {
                            p.value = clamped;
                        }
                    }
                }
                TransportCmd::SetTrackName { track, name } if track < MAX_TRACKS => {
                    let clean = name.trim();
                    self.track_names[track] = if clean.is_empty() {
                        format!("TRK {:02}", track + 1)
                    } else {
                        clean.chars().take(24).collect()
                    };
                    self.dirty = true;
                }
                TransportCmd::CreateMidiClip { track, start_bar, length_bars } => {
                    if let Some(t) = self.resolve_midi_target_track(track) {
                        let lb = length_bars.clamp(1, 4096);
                        let valid_bar = self.clamp_bar_clip_move_without_overlap(t, start_bar, lb, None, None);
                        let id = self.next_midi_clip_id;
                        self.next_midi_clip_id += 1;
                        let name = self.next_free_midi_clip_name();
                        self.midi_clips.push(MidiClip {
                            id,
                            name,
                            track: t,
                            start_bar: valid_bar,
                            length_bars: lb,
                            repeats: 1,
                            notes: Vec::new(),
                        });
                        self.last_created_midi_clip_id = Some(id);
                        let spb = self.samples_per_bar();
                        let end_secs = ((valid_bar + lb) * spb) as f32 / self.sample_rate;
                        if end_secs > self.view_seconds {
                            self.view_seconds = (end_secs + 8.0).min(MAX_TAPE_SECONDS as f32);
                        }
                        self.dirty = true;
                    } else {
                        self.pending_banner = Some("TRACK HAS AUDIO — USE A MIDI TRACK".to_string());
                    }
                }
                TransportCmd::DuplicateMidiClip { id } => {
                    if let Some(orig) = self.midi_clips.iter().find(|c| c.id == id).cloned() {
                        let span = orig.total_bars();
                        let valid_bar = self.clamp_bar_clip_move_without_overlap(
                            orig.track,
                            orig.start_bar + span,
                            span,
                            None,
                            None,
                        );
                        let new_id = self.next_midi_clip_id;
                        self.next_midi_clip_id += 1;
                        let new_name = self.next_free_midi_clip_name();
                        let mut dup = orig;
                        dup.id = new_id;
                        dup.name = new_name;
                        dup.start_bar = valid_bar;
                        let end_bar = dup.start_bar + dup.total_bars();
                        self.midi_clips.push(dup);
                        self.last_created_midi_clip_id = Some(new_id);
                        let spb = self.samples_per_bar();
                        let end_secs = (end_bar * spb) as f32 / self.sample_rate;
                        if end_secs > self.view_seconds {
                            self.view_seconds = (end_secs + 8.0).min(MAX_TAPE_SECONDS as f32);
                        }
                        self.dirty = true;
                    }
                }
                TransportCmd::SetMidiClipNote { clip_id, pitch, start_step, len_steps, velocity } => {
                    if let Some(mc) = self.midi_clips.iter_mut().find(|c| c.id == clip_id) {
                        let max_s = mc.total_steps();
                        let clamped_pitch = pitch.clamp(24, 108);
                        if start_step < max_s {
                            // Never shorten or overwrite an existing note at start_step
                            let blocked = mc.notes.iter().any(|n| {
                                n.pitch == clamped_pitch
                                    && n.start_step <= start_step
                                    && n.start_step + n.len_steps > start_step
                            });
                            if !blocked {
                                // Stop cleanly before the next existing note on the same pitch (never cuts it)
                                let next_start = mc
                                    .notes
                                    .iter()
                                    .filter(|n| n.pitch == clamped_pitch && n.start_step > start_step)
                                    .map(|n| n.start_step)
                                    .min()
                                    .unwrap_or(max_s);
                                let avail = next_start.saturating_sub(start_step);
                                if avail > 0 {
                                    let clamped_len = len_steps.max(1).min(avail);
                                    mc.notes.push(MidiNote {
                                        pitch: clamped_pitch,
                                        start_step,
                                        len_steps: clamped_len,
                                        velocity: velocity.max(1),
                                    });
                                    self.dirty = true;
                                }
                            }
                        }
                    }
                }
                TransportCmd::RemoveMidiClipNote { clip_id, pitch, start_step } => {
                    if let Some(mc) = self.midi_clips.iter_mut().find(|c| c.id == clip_id) {
                        let before = mc.notes.len();
                        mc.notes.retain(|n| !(n.pitch == pitch && n.start_step == start_step));
                        if mc.notes.len() != before {
                            self.dirty = true;
                        }
                    }
                }
                TransportCmd::ResizeMidiClipNote { clip_id, pitch, start_step, len_steps } => {
                    if let Some(mc) = self.midi_clips.iter_mut().find(|c| c.id == clip_id) {
                        let max_s = mc.total_steps();
                        let next_start = mc
                            .notes
                            .iter()
                            .filter(|n| n.pitch == pitch && n.start_step > start_step)
                            .map(|n| n.start_step)
                            .min()
                            .unwrap_or(max_s);
                        let max_allowed_len = next_start.saturating_sub(start_step).max(1);
                        if let Some(n) = mc
                            .notes
                            .iter_mut()
                            .find(|n| n.pitch == pitch && n.start_step == start_step)
                        {
                            n.len_steps = len_steps.max(1).min(max_allowed_len);
                            self.dirty = true;
                        }
                    }
                }
                TransportCmd::ReplaceMidiClipNotes { clip_id, notes } => {
                    if let Some(mc) = self.midi_clips.iter_mut().find(|c| c.id == clip_id) {
                        let max_s = mc.total_steps();
                        mc.notes.clear();
                        for mut n in notes {
                            if n.start_step >= max_s {
                                continue;
                            }
                            n.pitch = n.pitch.clamp(24, 108);
                            n.len_steps = n.len_steps.max(1).min(max_s - n.start_step);
                            let new_end = n.start_step + n.len_steps;
                            // Enforce zero overlap on the same pitch
                            mc.notes.retain(|ex| {
                                !(ex.pitch == n.pitch && ex.start_step >= n.start_step && ex.start_step < new_end)
                            });
                            for ex in &mut mc.notes {
                                if ex.pitch == n.pitch
                                    && ex.start_step < n.start_step
                                    && ex.start_step + ex.len_steps > n.start_step
                                {
                                    ex.len_steps = (n.start_step - ex.start_step).max(1);
                                }
                            }
                            mc.notes.push(n);
                        }
                        self.dirty = true;
                    }
                }
                TransportCmd::ClearMidiClip { clip_id } => {
                    if let Some(mc) = self.midi_clips.iter_mut().find(|c| c.id == clip_id) {
                        mc.notes.clear();
                        self.dirty = true;
                    }
                }
                TransportCmd::SetMidiAudition { active, clip_id } => {
                    if active {
                        if let Some(mc) = self.midi_clips.iter().find(|c| c.id == clip_id) {
                            let t = mc.track.min(self.track_count.saturating_sub(1));
                            self.is_playing = false;
                            self.drum_audition = false;
                            self.midi_audition = true;
                            self.midi_audition_clip_id = Some(clip_id);
                            self.midi_audition_phase = 0;
                            self.last_midi_audition_step = None;
                            self.track_synths[t].apply_track_config(
                                self.track_synth_engine[t],
                                self.track_synth_preset[t],
                                self.track_synth_params[t],
                            );
                        }
                    } else {
                        self.midi_audition = false;
                        self.midi_audition_clip_id = None;
                        self.last_midi_audition_step = None;
                        for t in 0..MAX_TRACKS {
                            self.track_synths[t].all_notes_off();
                        }
                    }
                }
                TransportCmd::MidiAuditionNote { track, midi, on } => {
                    let t = track.min(self.track_count.saturating_sub(1));
                    if on {
                        self.track_synths[t].apply_track_config(
                            self.track_synth_engine[t],
                            self.track_synth_preset[t],
                            self.track_synth_params[t],
                        );
                        self.track_synths[t].note_on(midi);
                    } else {
                        self.track_synths[t].note_off(midi);
                    }
                }
                TransportCmd::MoveMidiClip { id, new_track, new_start_bar } => {
                    let max_t = self.track_count.saturating_sub(1);
                    if let Some((cur_track, cur_start, cur_total)) = self.midi_clips.iter().find(|c| c.id == id).map(|c| (c.track, c.start_bar, c.total_bars())) {
                        let req_t = new_track.min(max_t);
                        let target_t = if self.track_roles[req_t] == TrackRole::Midi {
                            req_t
                        } else if !self.audio_clips.iter().any(|c| c.track == req_t) {
                            self.track_roles[req_t] = TrackRole::Midi;
                            req_t
                        } else {
                            cur_track
                        };
                        let valid_bar = self.clamp_bar_clip_move_without_overlap(
                            target_t,
                            new_start_bar,
                            cur_total,
                            None,
                            Some(id),
                        );
                        if cur_track != target_t || cur_start != valid_bar {
                            if let Some(mc) = self.midi_clips.iter_mut().find(|c| c.id == id) {
                                mc.track = target_t;
                                mc.start_bar = valid_bar;
                                self.dirty = true;
                            }
                        }
                    }
                }
                TransportCmd::ResizeMidiClip { id, new_length_bars } => {
                    if let Some((cur_track, cur_start, cur_len, cur_reps)) = self.midi_clips.iter().find(|c| c.id == id).map(|c| (c.track, c.start_bar, c.length_bars, c.repeats.max(1))) {
                        let max_total = self.clamp_bar_clip_resize_without_overlap(
                            cur_track,
                            cur_start,
                            new_length_bars.clamp(1, 256) * cur_reps,
                            None,
                            Some(id),
                        );
                        let allowed_len = (max_total / cur_reps).max(1);
                        if cur_len != allowed_len {
                            if let Some(mc) = self.midi_clips.iter_mut().find(|c| c.id == id) {
                                // Non-destructive resize: keep all notes intact so extending back restores them!
                                mc.length_bars = allowed_len;
                                let total_b = mc.total_bars();
                                let spb = self.samples_per_bar();
                                let end_secs = ((cur_start + total_b) * spb) as f32 / self.sample_rate;
                                if end_secs > self.view_seconds {
                                    self.view_seconds = (end_secs + 8.0).min(MAX_TAPE_SECONDS as f32);
                                }
                                self.dirty = true;
                            }
                        }
                    }
                }
                TransportCmd::SetMidiClipRepeats { id, repeats } => {
                    if let Some((cur_track, cur_start, cur_len, cur_reps)) = self.midi_clips.iter().find(|c| c.id == id).map(|c| (c.track, c.start_bar, c.length_bars.max(1), c.repeats.max(1))) {
                        let desired_reps = repeats.clamp(1, 4096);
                        let max_total = self.clamp_bar_clip_resize_without_overlap(
                            cur_track,
                            cur_start,
                            cur_len * desired_reps,
                            None,
                            Some(id),
                        );
                        let allowed_reps = (max_total / cur_len).clamp(1, 4096);
                        if cur_reps != allowed_reps {
                            if let Some(mc) = self.midi_clips.iter_mut().find(|c| c.id == id) {
                                mc.repeats = allowed_reps;
                                let total_b = mc.total_bars();
                                let spb = self.samples_per_bar();
                                let end_secs = ((cur_start + total_b) * spb) as f32 / self.sample_rate;
                                if end_secs > self.view_seconds {
                                    self.view_seconds = (end_secs + 8.0).min(MAX_TAPE_SECONDS as f32);
                                }
                                self.dirty = true;
                            }
                        }
                    }
                }
                TransportCmd::RemoveMidiClip { id } => {
                    let before = self.midi_clips.len();
                    self.midi_clips.retain(|c| c.id != id);
                    if self.midi_clips.len() != before {
                        for t in 0..MAX_TRACKS {
                            self.track_synths[t].all_notes_off();
                            self.last_midi_play_step[t] = None;
                        }
                        self.dirty = true;
                    }
                }
                TransportCmd::AutoSaveProject => {
                    // Save in-place to the currently open project file only (never creates a separate autosave.fihh)
                    if self.dirty {
                        if let Some(cur_name) = self.current_project_file.clone() {
                            let _ = self.save_project_fihh(&cur_name, true);
                        }
                    }
                }
                TransportCmd::SaveRecoverySnapshot => {
                    if self.dirty {
                        let prev_file = self.current_project_file.clone();
                        let _ = self.save_project_fihh(".fihhlab_recovery.fihh", true);
                        self.current_project_file = prev_file;
                        self.dirty = true;
                    }
                }
                TransportCmd::LoadRecoverySnapshot => {
                    let rec_path = crate::types::recovery_file_path();
                    if rec_path.exists() {
                        match self.load_project_fihh(".fihhlab_recovery.fihh") {
                            Ok(_) => {
                                self.current_project_file = None;
                                self.dirty = true;
                                let _ = std::fs::remove_file(&rec_path);
                                self.pending_banner = Some("SESSION RECOVERED".to_string());
                            }
                            Err(e) => {
                                self.pending_banner = Some(e);
                            }
                        }
                    }
                }
                TransportCmd::LoadProject { path } => match self.load_project_fihh(&path) {
                    Ok(msg) => self.pending_banner = Some(msg),
                    Err(e) => self.pending_banner = Some(e),
                },
                _ => {}
            }
        }
        if had_cmd {
            self.telem_snapshot_dirty = true;
        }

        // Drain lock-free real-time MIDI events (<1ms latency, directly on audio thread)
        while let Ok(mev) = self.midi_rx.pop() {
            use crate::midi_io::{MidiBindTarget, MidiRouting, MidiRtEvent};
            match mev {
                MidiRtEvent::NoteOn { note, vel, routing, pad_idx } => {
                    let use_drums = matches!(routing, MidiRouting::Drums)
                        || (matches!(routing, MidiRouting::Auto) && self.drums_focus);
                    if use_drums {
                        let voice = pad_idx.unwrap_or((note as usize) % DRUM_VOICES);
                        let v = ((vel as u16) * 2).min(255).max(32) as u8;
                        self.drums.trigger_voice(voice, v);
                    } else {
                        self.synth.note_on(note as i32);
                        self.record_midi_note_on(note as i32);
                    }
                }
                MidiRtEvent::NoteOff { note } => {
                    self.synth.note_off(note as i32);
                    self.record_midi_note_off(note as i32);
                }
                MidiRtEvent::Sustain { down } => {
                    self.synth.set_sustain(down);
                }
                MidiRtEvent::Control { target, value_norm, pressed } => match target {
                    MidiBindTarget::Play if pressed => {
                        self.is_playing = true;
                        self.drum_audition = false;
                    }
                    MidiBindTarget::Stop if pressed => {
                        self.flush_recorded_midi_notes();
                        self.is_playing = false;
                        self.is_recording = false;
                        self.count_in_samples_left = 0;
                        self.drum_audition = false;
                    }
                    MidiBindTarget::Record if pressed => {
                        if self.is_recording || self.count_in_samples_left > 0 {
                            self.is_recording = false;
                            self.count_in_samples_left = 0;
                        } else if self.count_in_enabled {
                            let spb = ((60.0 / self.bpm.max(40.0)) * self.sample_rate) as usize;
                            let beats = (self.count_in_bars.clamp(1, 2) as usize) * 4;
                            self.count_in_samples_left = spb * beats;
                        } else {
                            self.rec_start_sample = Some(self.playhead);
                            self.is_recording = true;
                            self.is_playing = true;
                        }
                    }
                    MidiBindTarget::Loop if pressed => {
                        self.loop_enabled = !self.loop_enabled;
                    }
                    MidiBindTarget::Undo if pressed => {
                        if self.apply_undo() {
                            self.telem_snapshot_dirty = true;
                            self.pending_banner = Some("UNDO".to_string());
                        }
                    }
                    MidiBindTarget::MasterVol => {
                        self.master_gain = (value_norm * 2.0).clamp(0.0, 2.0);
                    }
                    MidiBindTarget::TapeDrive => {
                        self.master_tape.drive = (1.0 + value_norm * 7.0).clamp(1.0, 8.0);
                    }
                    MidiBindTarget::TapeSpeed => {
                        self.master_speed = (0.5 + value_norm * 1.0).clamp(0.5, 1.5);
                    }
                    MidiBindTarget::ActiveTrackVol => {
                        let t = self.active_track.min(self.track_count.saturating_sub(1));
                        self.track_dsps[t].settings.volume = (value_norm * 2.0).clamp(0.0, 2.0);
                    }
                    MidiBindTarget::ActiveTrackPan => {
                        let t = self.active_track.min(self.track_count.saturating_sub(1));
                        self.pans[t] = (value_norm * 2.0 - 1.0).clamp(-1.0, 1.0);
                    }
                    MidiBindTarget::SynthCutoff => {
                        self.synth.color = value_norm.clamp(0.02, 1.0);
                    }
                    MidiBindTarget::SynthReso => {
                        self.synth.resonance = (value_norm * 0.92).clamp(0.0, 0.92);
                    }
                    MidiBindTarget::SynthAttack => {
                        self.synth.attack = value_norm.clamp(0.0, 1.0);
                    }
                    MidiBindTarget::SynthRelease => {
                        self.synth.release_speed = value_norm.clamp(0.02, 1.0);
                    }
                    _ => {}
                },
            }
        }

        let (loop_start, loop_end) = self.loop_sample_bounds();
        let spb_bar = self.samples_per_bar();
        let samples_per_beat = ((60.0 / self.bpm.max(40.0)) * self.sample_rate) as usize;
        let click_len = (self.sample_rate * 0.025) as usize;
        let any_solo = self.soloed[..self.track_count].iter().any(|&s| s);

        let nframes = out_l.len().min(out_r.len());
        let mut track_has_audio = [false; MAX_TRACKS];
        let mut pan_gl = [std::f32::consts::FRAC_1_SQRT_2; MAX_TRACKS];
        let mut pan_gr = [std::f32::consts::FRAC_1_SQRT_2; MAX_TRACKS];
        let mut track_has_drum_clip = [false; MAX_TRACKS];
        for dc in &self.drum_clips {
            if dc.track < self.track_count {
                track_has_drum_clip[dc.track] = true;
            }
        }
        for ac in &self.audio_clips {
            if ac.track < self.track_count && ac.source_len > 0 {
                track_has_audio[ac.track] = true;
            }
        }
        for t in 0..self.track_count {
            let angle = (self.pans[t] + 1.0) * 0.25 * PI;
            pan_gl[t] = angle.cos();
            pan_gr[t] = angle.sin();
        }
        let mut track_has_vst = [false; MAX_TRACKS];
        let mut any_vst = false;
        for t in 0..self.track_count {
            let active = self.track_vsts[t]
                .iter()
                .any(|s| s.as_ref().map_or(false, |v| v.enabled));
            track_has_vst[t] = active;
            if active {
                any_vst = true;
                if self.vst_track_l[t].len() < nframes {
                    self.vst_track_l[t].resize(nframes, 0.0);
                    self.vst_track_r[t].resize(nframes, 0.0);
                }
                self.vst_track_l[t][..nframes].fill(0.0);
                self.vst_track_r[t][..nframes].fill(0.0);
            }
        }
        let mut peak = 0.0f32;
        let mut out_peak = 0.0f32;
        let mut out_peak_l = 0.0f32;
        let mut out_peak_r = 0.0f32;
        let mut tr_peaks = [0.0f32; MAX_TRACKS];
        let mut tr_peaks_l = [0.0f32; MAX_TRACKS];
        let mut tr_peaks_r = [0.0f32; MAX_TRACKS];
        let mut ui_drum_step = None;
        let mut ui_drum_playing_slot = None;
        let mut ui_midi_audition_step = None;
        let has_any_midi_clips_rt = !self.midi_clips.is_empty();
        let mut prev_rt_midi_global_step: Option<usize> = None;

        for i in 0..nframes {
            if self.is_playing && (i & 31) == 0 && self.master_auto.enabled {
                Self::apply_master_automation_at(
                    &self.master_auto,
                    &mut self.master_tape,
                    &mut self.master_speed,
                    self.playhead,
                );
            }

            let effective_speed = if self.master_tape.enabled && !self.is_recording {
                self.master_speed
            } else {
                1.0
            };

            let target_vel = if self.is_recording {
                1.0
            } else if self.tape_scrub_active {
                self.tape_scrub_target
            } else if self.is_playing {
                if self.tape_reverse {
                    -effective_speed
                } else {
                    effective_speed
                }
            } else {
                0.0
            };
            if self.is_recording {
                self.tape_velocity_slew = 1.0;
            } else {
                let slew_a = if self.tape_scrub_active { 0.0045 } else { 0.00055 };
                self.tape_velocity_slew += (target_vel - self.tape_velocity_slew) * slew_a;
                if !self.tape_scrub_active && !self.is_playing && self.tape_velocity_slew.abs() < 0.002 {
                    self.tape_velocity_slew = 0.0;
                }
            }
            let tape_moving = self.is_playing || self.tape_scrub_active || self.tape_velocity_slew.abs() > 0.015;
            let tape_vel_amp = if self.is_recording {
                1.0
            } else {
                (self.tape_velocity_slew.abs() / 0.06).clamp(0.0, 1.0)
            };

            let in_raw = if i < input.len() { input[i] } else { 0.0 };
            let in_s = if in_raw.is_finite() { in_raw } else { 0.0 };

            if (!self.synth_focus && !self.drums_focus) && !self.tuner_ring.is_empty() {
                self.tuner_ring[self.tuner_write_idx] = in_s;
                self.tuner_write_idx = (self.tuner_write_idx + 1) % self.tuner_ring.len();
                if self.tuner_focus && in_s.abs() > peak {
                    peak = in_s.abs();
                }
            }

            let clean_mic = if self.synth_focus || self.drums_focus || self.tuner_focus {
                0.0
            } else {
                (in_s * self.input_gain).clamp(-1.0, 1.0)
            };

            let synth_sig = self.synth.process(self.sample_rate * effective_speed);

            let mut active_drum_track: Option<usize> = None;
            if self.is_playing {
                self.drum_audition = false;
                if let Some((dt, slot, step_idx)) = Self::calc_active_drum_step(
                    self.playhead,
                    spb_bar,
                    self.drums.swing,
                    &self.drum_clips,
                    self.drums_focus,
                    self.active_track,
                    self.drums.active_slot,
                ) {
                    active_drum_track = Some(dt);
                    ui_drum_step = Some(step_idx);
                    ui_drum_playing_slot = Some(slot);
                    if self.last_triggered_drum_step != Some(step_idx) {
                        for v in 0..DRUM_VOICES {
                            let vel = self.drums.patterns[slot][v][step_idx];
                            if vel > 0 {
                                self.drums.trigger_voice(v, vel);
                            }
                        }
                        self.last_triggered_drum_step = Some(step_idx);
                    }
                } else {
                    self.last_triggered_drum_step = None;
                }
            } else if self.drum_audition && spb_bar >= DRUM_STEPS {
                let slot = self.drums.active_slot % DRUM_BANKS;
                let step_len = (spb_bar as f32) / (DRUM_STEPS as f32);
                let pos_in_bar = (self.drum_audition_phase % spb_bar) as f32;
                let pair_len = step_len * 2.0;
                let pair_idx = (pos_in_bar / pair_len).floor() as usize;
                let in_pair = pos_in_bar - (pair_idx as f32 * pair_len);
                let split = step_len * (1.0 + self.drums.swing.clamp(0.0, 0.35));
                let step_idx = ((pair_idx * 2) + if in_pair >= split { 1 } else { 0 }).min(DRUM_STEPS - 1);
                ui_drum_step = Some(step_idx);
                ui_drum_playing_slot = Some(slot);
                if self.last_triggered_drum_step != Some(step_idx) {
                    for v in 0..DRUM_VOICES {
                        let vel = self.drums.patterns[slot][v][step_idx];
                        if vel > 0 {
                            self.drums.trigger_voice(v, vel);
                        }
                    }
                    self.last_triggered_drum_step = Some(step_idx);
                }
                self.drum_audition_phase = (self.drum_audition_phase + 1) % spb_bar;
            }
            let drum_sig = self.drums.process(self.sample_rate * effective_speed);

            // Multi-track Real MIDI Clip Sequencer (runs ONLY on 16th-note step transitions — ~6000x faster!)
            if self.is_playing && !self.tape_scrub_active && has_any_midi_clips_rt && spb_bar >= MIDI_STEPS_PER_BAR as usize {
                self.midi_audition = false;
                self.midi_audition_clip_id = None;
                let cur_bar = self.playhead / spb_bar;
                let step_in_bar = ((self.playhead % spb_bar) * (MIDI_STEPS_PER_BAR as usize)) / spb_bar;
                let global_step = cur_bar * (MIDI_STEPS_PER_BAR as usize) + step_in_bar;
                if prev_rt_midi_global_step != Some(global_step) {
                    prev_rt_midi_global_step = Some(global_step);
                    for t in 0..self.track_count {
                        let active_mc = self
                            .midi_clips
                            .iter()
                            .find(|mc| mc.track == t && cur_bar >= mc.start_bar && cur_bar < mc.start_bar + mc.total_bars());
                        if let Some(mc) = active_mc {
                            let rel_bar = (cur_bar - mc.start_bar) % mc.length_bars.max(1);
                            let clip_step = (rel_bar * MIDI_STEPS_PER_BAR as usize) + step_in_bar;
                            let total_u16 = mc.total_steps().max(1);
                            if self.last_midi_play_step[t] != Some((mc.id, clip_step)) {
                                let step_u16 = clip_step as u16;
                                for n in &mc.notes {
                                    if n.start_step < total_u16 {
                                        let eff_end = (n.start_step + n.len_steps).min(total_u16) % total_u16;
                                        if eff_end == step_u16 {
                                            self.track_synths[t].note_off(n.pitch as i32);
                                        }
                                    }
                                }
                                for n in &mc.notes {
                                    if n.start_step < total_u16 && n.start_step == step_u16 {
                                        self.track_synths[t].note_on(n.pitch as i32);
                                    }
                                }
                                self.last_midi_play_step[t] = Some((mc.id, clip_step));
                            }
                        } else if self.last_midi_play_step[t].is_some() {
                            self.track_synths[t].all_notes_off();
                            self.last_midi_play_step[t] = None;
                        }
                    }
                }
            } else if self.midi_audition && spb_bar >= MIDI_STEPS_PER_BAR as usize {
                if let Some(aud_id) = self.midi_audition_clip_id {
                    if let Some(mc) = self.midi_clips.iter().find(|c| c.id == aud_id) {
                        let t = mc.track.min(self.track_count.saturating_sub(1));
                        let total_steps = mc.total_steps().max(1) as usize;
                        let total_samples = (mc.length_bars.clamp(1, 256)) * spb_bar;
                        let clip_step = ((self.midi_audition_phase % total_samples) * total_steps) / total_samples;
                        ui_midi_audition_step = Some(clip_step);
                        if self.last_midi_audition_step != Some(clip_step) {
                            let step_u16 = clip_step as u16;
                            let total_u16 = total_steps as u16;
                            for n in &mc.notes {
                                if n.start_step < total_u16 {
                                    let eff_end = (n.start_step + n.len_steps).min(total_u16) % total_u16;
                                    if eff_end == step_u16 {
                                        self.track_synths[t].note_off(n.pitch as i32);
                                    }
                                }
                            }
                            for n in &mc.notes {
                                if n.start_step < total_u16 && n.start_step == step_u16 {
                                    self.track_synths[t].note_on(n.pitch as i32);
                                }
                            }
                            self.last_midi_audition_step = Some(clip_step);
                        }
                        self.midi_audition_phase = (self.midi_audition_phase + 1) % total_samples;
                    } else {
                        self.midi_audition = false;
                        self.midi_audition_clip_id = None;
                    }
                }
            }

            let dry_source = if self.synth_focus {
                synth_sig
            } else if self.drums_focus || self.tuner_focus {
                0.0
            } else if self.monitor_enabled || self.is_recording || self.count_in_samples_left > 0 {
                clean_mic + synth_sig
            } else {
                synth_sig
            };

            if dry_source.abs() > peak {
                peak = dry_source.abs();
            }

            let mon_track = self.armed_track.unwrap_or(self.active_track).min(self.track_count - 1);
            let live_wet = if (!self.synth_focus && !self.drums_focus && !self.tuner_focus && self.monitor_enabled)
                || self.is_recording
                || self.count_in_samples_left > 0
                || synth_sig.abs() > 0.0001
            {
                let w = self.track_dsps[mon_track].process(dry_source, self.sample_rate, self.bpm);
                let mon_l = (w * pan_gl[mon_track]).abs();
                let mon_r = (w * pan_gr[mon_track]).abs();
                tr_peaks[mon_track] = tr_peaks[mon_track].max(w.abs());
                tr_peaks_l[mon_track] = tr_peaks_l[mon_track].max(mon_l);
                tr_peaks_r[mon_track] = tr_peaks_r[mon_track].max(mon_r);
                w
            } else {
                0.0
            };
            let mut active_scope_sample = live_wet;

            let mut mix_l = 0.0f32;
            let mut mix_r = 0.0f32;
            let mut metro_click = 0.0f32;

            if self.count_in_samples_left > 0 {
                let ci_beats = (self.count_in_bars.clamp(1, 2) as usize) * 4;
                let total_count_in = samples_per_beat * ci_beats;
                let elapsed = total_count_in.saturating_sub(self.count_in_samples_left);
                if samples_per_beat > 0 {
                    let pos_in_beat = elapsed % samples_per_beat;
                    if pos_in_beat < click_len {
                        let beat_num = (elapsed / samples_per_beat) % 4;
                        let t_s = pos_in_beat as f32 / self.sample_rate;
                        let env = (1.0 - (pos_in_beat as f32 / click_len as f32)).powf(2.2);
                        let raw_click = match self.metro_sound {
                            0 => {
                                let f = if beat_num == 0 { 920.0 } else { 640.0 };
                                ((t_s * 2.0 * PI * f).sin() * 0.7 + (t_s * 2.0 * PI * f * 1.48).sin() * 0.3) * env * 0.45
                            }
                            1 => {
                                let env_t = (1.0 - (pos_in_beat as f32 / (click_len as f32 * 0.35))).max(0.0).powf(3.0);
                                let f = if beat_num == 0 { 2400.0 } else { 1650.0 };
                                (t_s * 2.0 * PI * f).sin() * env_t * 0.48
                            }
                            _ => {
                                let freq = if beat_num == 0 { 1320.0 } else { 880.0 };
                                (t_s * 2.0 * PI * freq).sin() * env * 0.36
                            }
                        };
                        metro_click = raw_click * self.metro_volume;
                    }
                }

                self.count_in_samples_left -= 1;
                if self.count_in_samples_left == 0 {
                    self.rec_start_sample = Some(self.playhead);
                    self.is_recording = true;
                    self.is_playing = true;
                }
            } else if tape_moving {
                for t in 0..self.track_count {
                    if self.is_recording && !self.overdub_mode && self.armed_tracks[t] {
                        continue;
                    }
                    if any_solo {
                        if !self.soloed[t] {
                            continue;
                        }
                    } else if self.muted[t] {
                        continue;
                    }

                    let has_drum_now = self.is_playing && !self.tape_scrub_active && active_drum_track == Some(t);
                    let has_midi_sound = self.track_synths[t].has_active_sound();
                    if !track_has_audio[t] && !has_drum_now && !track_has_drum_clip[t] && !has_midi_sound {
                        continue;
                    }

                    if self.track_auto[t].enabled && (i & 31) == 0 {
                        Self::apply_track_automation_at(
                            &self.track_auto[t],
                            &mut self.track_dsps[t],
                            &mut self.pans[t],
                            self.playhead,
                        );
                        let angle = (self.pans[t] + 1.0) * 0.25 * PI;
                        pan_gl[t] = angle.cos();
                        pan_gr[t] = angle.sin();
                    }
                    let (gl, gr) = (pan_gl[t], pan_gr[t]);

                    let track_drum = if has_drum_now { drum_sig } else { 0.0 };
                    let track_midi = if has_midi_sound {
                        self.track_synths[t].process(self.sample_rate * effective_speed)
                    } else {
                        0.0
                    };
                    let track_audio = if track_has_audio[t] {
                        Self::read_track_sample_interp(&self.tracks, &self.audio_clips, t, self.playhead_f64) * tape_vel_amp
                    } else {
                        0.0
                    };
                    let processed_t =
                        self.track_dsps[t].process(track_audio + track_drum + track_midi, self.sample_rate, self.bpm);
                    tr_peaks[t] = tr_peaks[t].max(processed_t.abs());
                    let tl = (processed_t * gl * std::f32::consts::SQRT_2).abs();
                    let tr = (processed_t * gr * std::f32::consts::SQRT_2).abs();
                    tr_peaks_l[t] = tr_peaks_l[t].max(tl);
                    tr_peaks_r[t] = tr_peaks_r[t].max(tr);
                    if t == self.active_track {
                        active_scope_sample += processed_t;
                    }
                    if track_has_vst[t] {
                        // Feed unpanned stereo into VST chain; pan (incl. pan automation) is applied POST-VST!
                        self.vst_track_l[t][i] += processed_t;
                        self.vst_track_r[t][i] += processed_t;
                    } else {
                        mix_l += processed_t * gl;
                        mix_r += processed_t * gr;
                    }
                }

                if self.metro_enabled && self.is_playing && !self.tape_scrub_active && !self.tape_reverse && samples_per_beat > 0 {
                    let pos_in_beat = self.playhead % samples_per_beat;
                    if pos_in_beat < click_len {
                        let beat_num = (self.playhead / samples_per_beat) % 4;
                        let t_s = pos_in_beat as f32 / self.sample_rate;
                        let env = (1.0 - (pos_in_beat as f32 / click_len as f32)).powf(2.2);
                        let raw_click = match self.metro_sound {
                            0 => {
                                let f = if beat_num == 0 { 920.0 } else { 640.0 };
                                ((t_s * 2.0 * PI * f).sin() * 0.7 + (t_s * 2.0 * PI * f * 1.48).sin() * 0.3) * env * 0.38
                            }
                            1 => {
                                let env_t = (1.0 - (pos_in_beat as f32 / (click_len as f32 * 0.35))).max(0.0).powf(3.0);
                                let f = if beat_num == 0 { 2400.0 } else { 1650.0 };
                                (t_s * 2.0 * PI * f).sin() * env_t * 0.42
                            }
                            _ => {
                                let freq = if beat_num == 0 { 1320.0 } else { 880.0 };
                                (t_s * 2.0 * PI * freq).sin() * env * 0.30
                            }
                        };
                        metro_click = raw_click * self.metro_volume;
                    }
                }

                if self.is_recording {
                    // Compensate input/output round-trip latency when recording external audio (mic/guitar)
                    let lat = if !self.synth_focus && !self.drums_focus && !self.tuner_focus {
                        self.rec_latency_samples
                    } else {
                        0
                    };
                    let write_pos = self.playhead.saturating_sub(lat);
                    let bucket = write_pos / PEAK_BUCKET_SIZE;
                    let mut wrote_any = false;
                    for rec_t in 0..self.track_count {
                        if !self.armed_tracks[rec_t] || self.track_roles[rec_t] == TrackRole::Midi {
                            continue;
                        }
                        let val = if self.overdub_mode {
                            (self.tracks[rec_t][write_pos] + dry_source).clamp(-1.0, 1.0)
                        } else {
                            dry_source.clamp(-1.0, 1.0)
                        };
                        self.tracks[rec_t][write_pos] = val;
                        if write_pos % PEAK_BUCKET_SIZE == 0 && !self.overdub_mode {
                            self.peak_cache[rec_t][bucket] = val.abs();
                        } else if val.abs() > self.peak_cache[rec_t][bucket] {
                            self.peak_cache[rec_t][bucket] = val.abs();
                        }
                        wrote_any = true;
                    }
                    if wrote_any {
                        self.dirty = true;
                        if write_pos > self.max_recorded {
                            self.max_recorded = write_pos;
                        }
                        self.peaks_dirty = true;
                    }
                }

                self.playhead_f64 += self.tape_velocity_slew as f64;

                // Backward boundary handling (reverse playback or reverse scrub)
                if self.tape_velocity_slew < 0.0 {
                    if self.loop_enabled && loop_end > loop_start && self.playhead_f64 < loop_start as f64 {
                        self.playhead_f64 = (loop_end.saturating_sub(1)) as f64;
                        self.playhead = self.playhead_f64 as usize;
                    } else if self.playhead_f64 <= 0.0 {
                        self.playhead_f64 = 0.0;
                        self.playhead = 0;
                        if !self.tape_scrub_active && self.tape_reverse {
                            self.is_playing = false;
                            self.tape_velocity_slew = 0.0;
                        }
                    } else {
                        self.playhead = (self.playhead_f64 as usize).min(MAX_SAMPLES - 1);
                    }
                } else {
                    self.playhead = (self.playhead_f64.max(0.0) as usize).min(MAX_SAMPLES - 1);

                    if self.loop_enabled && loop_end > loop_start && self.playhead >= loop_end {
                        if self.is_recording && !self.overdub_mode {
                            let ph = self.playhead;
                            Self::push_recorded_clip(
                                &mut self.tracks,
                                self.armed_tracks,
                                &self.track_roles,
                                self.active_track,
                                &mut self.rec_start_sample,
                                &mut self.next_clip_id,
                                &mut self.audio_clips,
                                &mut self.peak_cache,
                                self.overdub_mode,
                                spb_bar,
                                ph,
                            );
                            self.flush_recorded_midi_notes();
                            self.playhead = loop_start;
                            self.playhead_f64 = loop_start as f64;
                            self.is_recording = false;
                            self.is_playing = false;
                            self.telem_snapshot_dirty = true;
                        } else if self.is_recording && self.overdub_mode {
                            let ph = self.playhead;
                            Self::push_recorded_clip(
                                &mut self.tracks,
                                self.armed_tracks,
                                &self.track_roles,
                                self.active_track,
                                &mut self.rec_start_sample,
                                &mut self.next_clip_id,
                                &mut self.audio_clips,
                                &mut self.peak_cache,
                                true,
                                spb_bar,
                                ph,
                            );
                            self.flush_recorded_midi_notes();
                            self.playhead = loop_start;
                            self.playhead_f64 = loop_start as f64;
                            self.rec_start_sample = Some(loop_start);
                            self.telem_snapshot_dirty = true;
                        } else {
                            self.playhead = loop_start;
                            self.playhead_f64 = loop_start as f64;
                        }
                    } else if self.playhead >= MAX_SAMPLES - 1 {
                        if self.is_recording {
                            let ph = self.playhead;
                            Self::push_recorded_clip(
                                &mut self.tracks,
                                self.armed_tracks,
                                &self.track_roles,
                                self.active_track,
                                &mut self.rec_start_sample,
                                &mut self.next_clip_id,
                                &mut self.audio_clips,
                                &mut self.peak_cache,
                                self.overdub_mode,
                                spb_bar,
                                ph,
                            );
                            self.flush_recorded_midi_notes();
                            self.telem_snapshot_dirty = true;
                        }
                        self.playhead = MAX_SAMPLES - 1;
                        self.playhead_f64 = self.playhead as f64;
                        if !self.tape_scrub_active {
                            self.is_playing = false;
                            self.is_recording = false;
                            self.tape_velocity_slew = 0.0;
                        }
                    }
                }
            }

            if !tape_moving {
                for t in 0..self.track_count {
                    if self.track_synths[t].has_active_sound() {
                        let s = self.track_synths[t].process(self.sample_rate);
                        let processed_t = self.track_dsps[t].process(s, self.sample_rate, self.bpm);
                        let (gl, gr) = (pan_gl[t], pan_gr[t]);
                        tr_peaks[t] = tr_peaks[t].max(processed_t.abs());
                        tr_peaks_l[t] = tr_peaks_l[t].max((processed_t * gl * std::f32::consts::SQRT_2).abs());
                        tr_peaks_r[t] = tr_peaks_r[t].max((processed_t * gr * std::f32::consts::SQRT_2).abs());
                        mix_l += processed_t * gl;
                        mix_r += processed_t * gr;
                    }
                }
            }

            let audition_drum = if !self.is_playing || active_drum_track.is_none() {
                drum_sig * 0.707
            } else {
                0.0
            };

            let mon_active = (!self.synth_focus && !self.drums_focus && !self.tuner_focus && self.monitor_enabled)
                || self.is_recording
                || self.count_in_samples_left > 0
                || synth_sig.abs() > 0.0001;
            let mon_signal = if mon_active { live_wet * 0.707 } else { 0.0 };
            let (mon_direct_l, mon_direct_r) = if mon_active && track_has_vst[mon_track] {
                self.vst_track_l[mon_track][i] += live_wet;
                self.vst_track_r[mon_track][i] += live_wet;
                (0.0, 0.0)
            } else {
                (mon_signal, mon_signal)
            };

            if any_vst {
                // Defer Master Tape & output limiting until block-based VSTs finish below
                out_l[i] = mon_direct_l + mix_l + audition_drum + metro_click;
                out_r[i] = mon_direct_r + mix_r + audition_drum + metro_click;
            } else {
                let (master_l, master_r) = self.master_tape.process_stereo(
                    mon_direct_l + mix_l + audition_drum,
                    mon_direct_r + mix_r + audition_drum,
                    self.sample_rate,
                );

                let safe_l = crate::dsp::fast_tanh((master_l + metro_click) * 0.82);
                let safe_r = crate::dsp::fast_tanh((master_r + metro_click) * 0.82);
                out_l[i] = if safe_l.is_finite() { safe_l.clamp(-1.0, 1.0) } else { 0.0 };
                out_r[i] = if safe_r.is_finite() { safe_r.clamp(-1.0, 1.0) } else { 0.0 };
                out_peak_l = out_peak_l.max(out_l[i].abs());
                out_peak_r = out_peak_r.max(out_r[i].abs());
                out_peak = out_peak.max(out_peak_l.max(out_peak_r));
            }
            if (i & 3) == 0 {
                self.amp_scope_ring[self.amp_scope_idx] = active_scope_sample;
                self.amp_scope_idx = (self.amp_scope_idx + 1) % 64;
            }
        }

        if any_vst {
            for t in 0..self.track_count {
                if !track_has_vst[t] {
                    continue;
                }
                // Apply real-time VST parameter automation for this block
                if self.is_playing && self.track_auto[t].enabled && !self.track_auto[t].vst_param.is_empty() {
                    if let Some(val) = eval_automation_lane(&self.track_auto[t].vst_param, self.playhead) {
                        let s_idx = (self.track_auto[t].vst_slot as usize).min(crate::vst_host::MAX_VST_SLOTS - 1);
                        let p_idx = self.track_auto[t].vst_param_idx as usize;
                        if let Some(vst) = self.track_vsts[t][s_idx].as_mut() {
                            if vst.enabled && p_idx < vst.cached_params.len() {
                                let clamped = val.clamp(0.0, 1.0);
                                if (vst.cached_params[p_idx].value - clamped).abs() > 0.0005 {
                                    vst.processor.set_param(p_idx, clamped);
                                    vst.cached_params[p_idx].value = clamped;
                                }
                            }
                        }
                    }
                }
                for slot in &mut self.track_vsts[t] {
                    if let Some(vst) = slot.as_mut() {
                        if vst.enabled {
                            vst.processor.process_stereo(
                                &mut self.vst_track_l[t][..nframes],
                                &mut self.vst_track_r[t][..nframes],
                            );
                        }
                    }
                }
                // Apply track pan (including automated pan) POST-VST so mono/stereo VSTs never re-center the track!
                let (gl, gr) = (pan_gl[t], pan_gr[t]);
                for i in 0..nframes {
                    let vl = self.vst_track_l[t][i] * gl;
                    let vr = self.vst_track_r[t][i] * gr;
                    tr_peaks_l[t] = tr_peaks_l[t].max((vl * std::f32::consts::SQRT_2).abs());
                    tr_peaks_r[t] = tr_peaks_r[t].max((vr * std::f32::consts::SQRT_2).abs());
                    tr_peaks[t] = tr_peaks[t].max(vl.abs().max(vr.abs()));
                    out_l[i] += vl;
                    out_r[i] += vr;
                }
            }
            for i in 0..nframes {
                let (master_l, master_r) =
                    self.master_tape.process_stereo(out_l[i], out_r[i], self.sample_rate);
                let safe_l = crate::dsp::fast_tanh(master_l * 0.82);
                let safe_r = crate::dsp::fast_tanh(master_r * 0.82);
                out_l[i] = if safe_l.is_finite() { safe_l.clamp(-1.0, 1.0) } else { 0.0 };
                out_r[i] = if safe_r.is_finite() { safe_r.clamp(-1.0, 1.0) } else { 0.0 };
                out_peak_l = out_peak_l.max(out_l[i].abs());
                out_peak_r = out_peak_r.max(out_r[i].abs());
                out_peak = out_peak.max(out_peak_l.max(out_peak_r));
            }
        }

        self.telemetry_counter += nframes;
        let telem_active = self.is_playing
            || self.is_recording
            || self.tape_scrub_active
            || self.monitor_enabled
            || self.tuner_focus
            || self.drum_audition
            || out_peak > 0.002;
        let telem_interval = if telem_active { 1536 } else { 3072 };
        if self.telemetry_counter >= telem_interval {
            self.telemetry_counter = 0;
            if self.ui_tx.is_full() {
                return;
            }

            let mut tuner_samples = [0.0f32; 2048];
            let need_tuner = self.tuner_focus
                || (!self.synth_focus
                    && !self.drums_focus
                    && self.track_dsps[self.active_track.min(MAX_TRACKS - 1)].settings.amp.enabled);
            if need_tuner && self.tuner_ring.len() >= 2048 {
                let ring_len = self.tuner_ring.len();
                for k in 0..2048 {
                    tuner_samples[k] = self.tuner_ring[(self.tuner_write_idx + k) % ring_len];
                }
            }

            if self.peaks_dirty || (self.view_seconds - self.cached_peaks_view_s).abs() > 0.01 {
                let visible_buckets = ((self.view_seconds * self.sample_rate) as usize / PEAK_BUCKET_SIZE).max(1);
                for t in 0..self.track_count {
                    for b in 0..WAVEFORM_BINS {
                        let idx = ((b * visible_buckets) / WAVEFORM_BINS).min(TOTAL_BUCKETS - 1);
                        self.cached_ui_peaks[t][b] = self.peak_cache[t][idx];
                    }
                }
                self.cached_peaks_view_s = self.view_seconds;
                self.peaks_dirty = false;
            }
            let peaks = self.cached_ui_peaks;

            let mut amp_scope = [0.0f32; 64];
            for k in 0..64 {
                amp_scope[k] = self.amp_scope_ring[(self.amp_scope_idx + k) % 64];
            }

            let count_in_beat = if self.count_in_samples_left > 0 && samples_per_beat > 0 {
                let total = samples_per_beat * 4;
                let elapsed = total.saturating_sub(self.count_in_samples_left);
                ((elapsed / samples_per_beat) as u8 + 1).min(4)
            } else {
                0
            };

            if self.telem_snapshot_dirty {
                self.cached_audio_clips = Arc::new(self.audio_clips.clone());
                self.cached_drum_clips = Arc::new(self.drum_clips.clone());
                self.cached_midi_clips = Arc::new(self.midi_clips.clone());
                self.cached_track_names = Arc::new(self.track_names.clone());
                self.cached_track_auto = Arc::new(self.track_auto.clone());
                self.cached_master_auto = Arc::new(self.master_auto.clone());
                self.cached_project_file = self
                    .current_project_file
                    .as_deref()
                    .map(Arc::<str>::from);
                self.telem_snapshot_dirty = false;
            }

            let track_fx: [TrackFxSettings; MAX_TRACKS] =
                std::array::from_fn(|t| self.track_dsps[t].settings);

            let _ = self.ui_tx.push(UiTelemetry {
                track_count: self.track_count,
                current_project_file: self.cached_project_file.clone(),
                playhead: self.playhead,
                view_seconds: self.view_seconds,
                is_playing: self.is_playing,
                is_recording: self.is_recording,
                count_in_enabled: self.count_in_enabled,
                count_in_beat,
                monitor_enabled: self.monitor_enabled,
                overdub_mode: self.overdub_mode,
                metro_enabled: self.metro_enabled,
                bpm: self.bpm,
                loop_enabled: self.loop_enabled,
                loop_start,
                loop_end,
                active_track: self.active_track,
                armed_track: self.armed_track,
                armed_tracks: self.armed_tracks,
                muted: self.muted,
                soloed: self.soloed,
                pans: self.pans,
                track_fx,
                track_roles: self.track_roles,
                track_amp_presets: self.track_amp_presets,
                track_vocal_presets: self.track_vocal_presets,
                track_auto: self.cached_track_auto.clone(),
                master_auto: self.cached_master_auto.clone(),
                master_tape_enabled: self.master_tape.enabled,
                master_drive: self.master_tape.drive,
                master_grain: self.master_tape.grain,
                master_gain: self.master_gain,
                master_speed: self.master_speed,
                tape_reverse: self.tape_reverse,
                tape_velocity: self.tape_velocity_slew,
                tape_scrub_active: self.tape_scrub_active,
                drum_current_step: ui_drum_step,
                drum_active_slot: self.drums.active_slot,
                drum_playing_slot: ui_drum_playing_slot,
                drum_audition: self.drum_audition,
                drum_kit_mode: self.drums.kit_mode,
                drum_slot_presets: self.drum_slot_presets,
                drum_patterns: self.drums.patterns,
                drum_clips: self.cached_drum_clips.clone(),
                audio_clips: self.cached_audio_clips.clone(),
                midi_clips: self.cached_midi_clips.clone(),
                midi_audition: self.midi_audition,
                midi_audition_clip_id: self.midi_audition_clip_id,
                midi_audition_step: ui_midi_audition_step,
                last_created_midi_clip_id: self.last_created_midi_clip_id.take(),
                track_names: self.cached_track_names.clone(),
                pending_vst_restore: self.pending_vst_restore.take(),
                dirty: self.dirty,
                quit_ready: self.quit_ready,
                input_peak: peak,
                master_peak: out_peak,
                master_peak_l: out_peak_l,
                master_peak_r: out_peak_r,
                track_peaks: tr_peaks,
                track_peaks_l: tr_peaks_l,
                track_peaks_r: tr_peaks_r,
                amp_scope,
                tuner_samples,
                peaks,
                status_banner: self.pending_banner.take(),
                synth_sync_gen: self.synth_sync_gen,
                synth_engine: self.synth.engine,
                track_synth_engine: self.track_synth_engine,
                track_synth_preset: self.track_synth_preset,
                track_synth_params: self.track_synth_params,
            });
        }
    }
}

#[cfg(target_os = "linux")]
impl ProcessHandler for FihhlabEngine {
    fn process(&mut self, _: &Client, ps: &ProcessScope) -> Control {
        let in_slice = self.in_port.as_slice(ps);
        let nframes = in_slice.len().min(4096);

        let mut in_buf = [0.0f32; 4096];
        let mut out_l_buf = [0.0f32; 4096];
        let mut out_r_buf = [0.0f32; 4096];

        in_buf[..nframes].copy_from_slice(&in_slice[..nframes]);

        self.process_audio_buffers(
            &in_buf[..nframes],
            &mut out_l_buf[..nframes],
            &mut out_r_buf[..nframes],
            true,
            true,
            true,
        );

        self.out_l.as_mut_slice(ps)[..nframes].copy_from_slice(&out_l_buf[..nframes]);
        self.out_r.as_mut_slice(ps)[..nframes].copy_from_slice(&out_r_buf[..nframes]);

        Control::Continue
    }
}