use crate::drums::{DrumClip, DrumPreset, LoFiAcousticDrums, DRUM_BANKS, DRUM_STEPS, DRUM_VOICES};
use crate::dsp::{MasterTapeDsp, TrackChannelDsp};
use crate::synth::OmnichordSynth;
use crate::types::{
    flush_denormal, projects_dir, AudioClip, DelayDiv, ExportFormat, ReverbType, TrackFxSettings, TransportCmd,
    UiTelemetry, MAX_SAMPLES, MAX_TAPE_SECONDS, MAX_TRACKS, PEAK_BUCKET_SIZE, STRUM_STRINGS, TOTAL_BUCKETS,
    WAVEFORM_BINS,
};
use hound::{SampleFormat, WavSpec, WavWriter};
#[cfg(target_os = "linux")]
use jack::{AudioIn, AudioOut, Client, Control, ProcessHandler, ProcessScope};
use rtrb::{Consumer, Producer};
use std::f32::consts::PI;
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::PathBuf;
use std::process::Command;

pub struct FihhlabEngine {
    #[cfg(target_os = "linux")]
    pub in_port: jack::Port<AudioIn>,
    #[cfg(target_os = "linux")]
    pub out_l: jack::Port<AudioOut>,
    #[cfg(target_os = "linux")]
    pub out_r: jack::Port<AudioOut>,
    pub cmd_rx: Consumer<TransportCmd>,
    pub ui_tx: Producer<UiTelemetry>,
    pub track_count: usize,
    pub current_project_file: Option<String>,
    pub tracks: Vec<Vec<f32>>,
    pub peak_cache: Vec<Vec<f32>>,
    pub audio_clips: Vec<AudioClip>,
    pub next_clip_id: usize,
    pub rec_start_sample: Option<usize>,
    pub track_dsps: [TrackChannelDsp; MAX_TRACKS],
    pub master_tape: MasterTapeDsp,
    pub master_speed: f32,
    pub gate_env: f32,
    pub active_track: usize,
    pub armed_track: Option<usize>,
    pub muted: [bool; MAX_TRACKS],
    pub soloed: [bool; MAX_TRACKS],
    pub pans: [f32; MAX_TRACKS],
    pub synth_focus: bool,
    pub drums_focus: bool,
    pub drums: LoFiAcousticDrums,
    pub drum_slot_presets: [DrumPreset; DRUM_BANKS],
    pub drum_clips: Vec<DrumClip>,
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
    pub bpm: f32,
    pub loop_enabled: bool,
    pub loop_bar_start: usize,
    pub loop_bar_end: usize,
    pub synth: OmnichordSynth,
    pub sample_rate: f32,
    pub dirty: bool,
    pub quit_ready: bool,
    pub telemetry_counter: usize,
    pub pending_banner: Option<String>,
}

impl FihhlabEngine {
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
        let trimmed = raw_path.trim();
        let base = if trimmed.is_empty() { "untitled" } else { trimmed };
        let fname = if base.ends_with(".fihh") {
            base.to_string()
        } else {
            format!("{}.fihh", base)
        };
        projects_dir().join(fname)
    }

    fn reset_session(&mut self, new_track_count: usize) {
        let tc = match new_track_count {
            8 => 8,
            12 => 12,
            _ => 4,
        };
        self.track_count = tc;
        self.current_project_file = None;
        for t in 0..MAX_TRACKS {
            self.tracks[t].fill(0.0);
            self.peak_cache[t].fill(0.0);
            self.muted[t] = false;
            self.soloed[t] = false;
            self.pans[t] = 0.0;
            self.track_dsps[t].settings = TrackFxSettings::default();
        }
        self.audio_clips.clear();
        self.next_clip_id = 0;
        self.rec_start_sample = None;
        self.drum_clips.clear();
        self.drums.active_slot = 0;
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
        self.playhead = 0;
        self.playhead_f64 = 0.0;
        self.master_speed = 1.0;
        self.max_recorded = 0;
        self.loop_bar_start = 0;
        self.loop_bar_end = 0;
        self.loop_enabled = false;
        self.is_playing = false;
        self.is_recording = false;
        self.count_in_samples_left = 0;
        self.dirty = false;
    }

    /// Reconstruye los picos del rango [start_s..end_s) a partir de las muestras reales grabadas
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

    fn push_recorded_clip(
        tracks: &[Vec<f32>],
        armed_track: Option<usize>,
        rec_start_sample: &mut Option<usize>,
        next_clip_id: &mut usize,
        audio_clips: &mut Vec<AudioClip>,
        peak_cache: &mut [Vec<f32>],
        overdub_mode: bool,
        spb: usize,
        end_sample: usize,
    ) {
        if let (Some(rec_t), Some(start_s)) = (armed_track, rec_start_sample.take()) {
            if end_sample > start_s + 128 {
                let beat_len = (spb.max(1) / 4).max(1);
                let raw_len = end_sample - start_s;
                let snapped_len = if raw_len < beat_len {
                    raw_len
                } else {
                    ((raw_len as f32 / beat_len as f32).round().max(1.0) as usize) * beat_len
                };
                let final_len = snapped_len.min(MAX_SAMPLES - start_s);
                let final_end = (start_s + final_len).min(MAX_SAMPLES);

                if !overdub_mode && rec_t < MAX_TRACKS {
                    audio_clips.retain(|c| {
                        if c.track != rec_t {
                            return true;
                        }
                        c.timeline_end() <= start_s || c.timeline_start >= final_end
                    });
                }

                // Asegurar que la onda del clip recién grabado quede siempre visible en peak_cache
                Self::rebuild_peaks_for_range(tracks, peak_cache, rec_t, start_s, final_end);

                let clip = AudioClip {
                    id: *next_clip_id,
                    track: rec_t,
                    source_start: start_s,
                    source_len: final_len,
                    timeline_start: start_s,
                    repeats: 1,
                };
                *next_clip_id += 1;
                audio_clips.push(clip);
            }
        }
    }

    #[inline(always)]
    fn read_track_sample_interp(tracks: &[Vec<f32>], clips: &[AudioClip], track: usize, pos_f: f64) -> f32 {
        let pos0 = (pos_f.floor() as usize).min(MAX_SAMPLES - 1);
        let pos1 = (pos0 + 1).min(MAX_SAMPLES - 1);
        let frac = (pos_f - pos0 as f64) as f32;

        let mut sum = 0.0f32;
        for c in clips {
            if c.track == track && pos0 >= c.timeline_start && pos0 < c.timeline_end() {
                let len = c.source_len.max(1);
                let off0 = (pos0 - c.timeline_start) % len;
                let off1 = (pos1 - c.timeline_start) % len;
                let idx0 = (c.source_start + off0).min(MAX_SAMPLES - 1);
                let idx1 = (c.source_start + off1).min(MAX_SAMPLES - 1);
                let s0 = tracks[track][idx0];
                let s1 = tracks[track][idx1];
                sum += s0 + frac * (s1 - s0);
            }
        }
        sum
    }

    /// Devuelve (track, slot_de_patron, step_0..31) para el compás actual
    #[inline(always)]
    fn calc_active_drum_step(
        sample_pos: usize,
        spb: usize,
        swing: f32,
        drum_clips: &[DrumClip],
        drums_focus: bool,
        active_track: usize,
        active_slot: usize,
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
                let rel_bar = (bar_idx - clip.start_bar) % 2;
                let slot = (clip.pattern_slot as usize) % DRUM_BANKS;
                return Some((clip.track, slot, rel_bar * 16 + step_in_bar));
            }
        }

        if drums_focus {
            let rel_bar = bar_idx % 2;
            return Some((active_track, active_slot % DRUM_BANKS, rel_bar * 16 + step_in_bar));
        }

        None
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
            .map(|cur| cur == display_name)
            .unwrap_or(false);

        if full_path.exists() && !overwrite && !is_same_open_file {
            return Err(format!("EXISTS: {} (USE OVERWRITE)", display_name));
        }

        let file = File::create(&full_path).map_err(|e| format!("ERR: {}", e))?;
        let mut w = BufWriter::new(file);

        w.write_all(b"FIHH0006").map_err(|e| e.to_string())?;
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

        w.write_all(&self.drums.lofi_tone.to_le_bytes()).map_err(|e| e.to_string())?;
        w.write_all(&self.drums.swing.to_le_bytes()).map_err(|e| e.to_string())?;
        w.write_all(&self.drums.volume.to_le_bytes()).map_err(|e| e.to_string())?;
        w.write_all(&(self.drums.active_slot as u8).to_le_bytes()).map_err(|e| e.to_string())?;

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
            w.write_all(&fx.reverb_mix.to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&(fx.chip_enabled as u8).to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&fx.chip_crush.to_le_bytes()).map_err(|e| e.to_string())?;
            w.write_all(&fx.chip_mix.to_le_bytes()).map_err(|e| e.to_string())?;

            for i in 0..sample_count {
                w.write_all(&self.tracks[t][i].to_le_bytes()).map_err(|e| e.to_string())?;
            }
        }

        w.flush().map_err(|e| e.to_string())?;
        self.current_project_file = Some(display_name.clone());
        self.dirty = false;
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
        let is_v6 = &magic == b"FIHH0006";
        let is_v5 = &magic == b"FIHH0005";
        let is_v4 = &magic == b"FIHH0004";
        let is_v3 = &magic == b"FIHH0003";
        if !is_v6 && !is_v5 && !is_v4 && !is_v3 {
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

        let loaded_tracks = if is_v6 || is_v5 {
            (read_u8(&mut r)? as usize).clamp(4, MAX_TRACKS)
        } else {
            4
        };
        self.reset_session(loaded_tracks);

        self.bpm = read_f32(&mut r)?.clamp(40.0, 240.0);
        self.view_seconds = read_f32(&mut r)?.clamp(8.0, 360.0);
        self.loop_enabled = read_u8(&mut r)? != 0;
        self.loop_bar_start = read_u64(&mut r)? as usize;
        self.loop_bar_end = read_u64(&mut r)? as usize;

        self.master_tape.enabled = read_u8(&mut r)? != 0;
        self.master_tape.drive = read_f32(&mut r)?;
        self.master_tape.grain = read_f32(&mut r)?;
        if is_v6 {
            self.master_speed = read_f32(&mut r)?.clamp(0.40, 1.60);
        }

        self.drums.lofi_tone = read_f32(&mut r)?;
        self.drums.swing = read_f32(&mut r)?;
        self.drums.volume = read_f32(&mut r)?;

        if is_v6 {
            self.drums.active_slot = (read_u8(&mut r)? as usize) % DRUM_BANKS;
            for s in 0..DRUM_BANKS {
                for v in 0..DRUM_VOICES {
                    r.read_exact(&mut self.drums.patterns[s][v]).map_err(|e| e.to_string())?;
                }
            }
        } else {
            for v in 0..DRUM_VOICES {
                r.read_exact(&mut self.drums.patterns[0][v]).map_err(|e| e.to_string())?;
            }
        }

        let clip_count = read_u64(&mut r)? as usize;
        for _ in 0..clip_count {
            let track = (read_u64(&mut r)? as usize).min(MAX_TRACKS - 1);
            let start_bar = read_u64(&mut r)? as usize;
            let length_bars = read_u64(&mut r)? as usize;
            let pattern_slot = if is_v6 {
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

        if is_v6 || is_v5 || is_v4 {
            let ac_count = read_u64(&mut r)? as usize;
            for _ in 0..ac_count {
                let id = read_u64(&mut r)? as usize;
                let track = (read_u64(&mut r)? as usize).min(MAX_TRACKS - 1);
                let source_start = read_u64(&mut r)? as usize;
                let source_len = read_u64(&mut r)? as usize;
                let timeline_start = read_u64(&mut r)? as usize;
                let repeats = (read_u64(&mut r)? as usize).max(1);
                self.next_clip_id = self.next_clip_id.max(id + 1);
                self.audio_clips.push(AudioClip {
                    id,
                    track,
                    source_start,
                    source_len,
                    timeline_start,
                    repeats,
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
            fx.reverb_mix = read_f32(&mut r)?;
            fx.chip_enabled = read_u8(&mut r)? != 0;
            fx.chip_crush = read_f32(&mut r)?;
            fx.chip_mix = read_f32(&mut r)?;
            self.track_dsps[t].settings = fx;

            for i in 0..sample_count {
                let val = read_f32(&mut r)?;
                self.tracks[t][i] = val;
                let bucket = i / PEAK_BUCKET_SIZE;
                if val.abs() > self.peak_cache[t][bucket] {
                    self.peak_cache[t][bucket] = val.abs();
                }
            }
        }

        self.max_recorded = sample_count;
        self.current_project_file = Some(display_name.clone());
        self.dirty = false;
        Ok(format!("LOADED: {}", display_name))
    }

    fn export_audio_file(&mut self, base_name: &str, format: ExportFormat) -> String {
        let clean_name = base_name
            .trim()
            .trim_end_matches(".wav")
            .trim_end_matches(".mp3");
        let name = if clean_name.is_empty() { "fihhlab_mix" } else { clean_name };

        let (loop_start, loop_end) = self.loop_sample_bounds();
        let spb = self.samples_per_bar().max(1);
        let max_drum_sample = self
            .drum_clips
            .iter()
            .map(|c| (c.start_bar + c.length_bars) * spb)
            .max()
            .unwrap_or(0);
        let max_audio_clip_sample = self
            .audio_clips
            .iter()
            .map(|c| c.timeline_end())
            .max()
            .unwrap_or(0);

        let (start_sample, end_sample) = if self.loop_enabled && loop_end > loop_start {
            (loop_start, loop_end)
        } else {
            (
                0,
                max_drum_sample
                    .max(max_audio_clip_sample)
                    .max(self.sample_rate as usize),
            )
        };

        let out_dir = projects_dir();
        let wav_path_buf = out_dir.join(format!("{}.wav", name));
        let wav_path = wav_path_buf.to_string_lossy().to_string();

        let spec = WavSpec {
            channels: 2,
            sample_rate: self.sample_rate as u32,
            bits_per_sample: 24,
            sample_format: SampleFormat::Int,
        };

        let sr_usize = self.sample_rate as usize;
        let mut offline_dsps: [TrackChannelDsp; MAX_TRACKS] =
            std::array::from_fn(|_| TrackChannelDsp::new(sr_usize));
        for t in 0..self.track_count {
            offline_dsps[t].settings = self.track_dsps[t].settings;
        }
        let mut offline_master = MasterTapeDsp {
            enabled: self.master_tape.enabled,
            drive: self.master_tape.drive,
            grain: self.master_tape.grain,
            wow_phase: 0.0,
            rng_state: 0x9E37_79B9,
        };
        let mut offline_drums = LoFiAcousticDrums::new();
        offline_drums.patterns = self.drums.patterns;
        offline_drums.active_slot = self.drums.active_slot;
        offline_drums.lofi_tone = self.drums.lofi_tone;
        offline_drums.swing = self.drums.swing;
        offline_drums.volume = self.drums.volume;
        let mut last_off_step: Option<(usize, usize)> = None;

        let speed_step = if self.master_tape.enabled {
            (self.master_speed as f64).clamp(0.4, 1.6)
        } else {
            1.0
        };

        if let Ok(mut writer) = WavWriter::create(&wav_path, spec) {
            let any_solo = self.soloed[..self.track_count].iter().any(|&s| s);
            let mut pos_f = start_sample as f64;
            let end_f = end_sample.min(MAX_SAMPLES) as f64;

            while pos_f < end_f {
                let i = pos_f as usize;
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

                let mut sum_l = 0.0f32;
                let mut sum_r = 0.0f32;
                for t in 0..self.track_count {
                    if any_solo {
                        if !self.soloed[t] {
                            continue;
                        }
                    } else if self.muted[t] {
                        continue;
                    }
                    let extra_drum = if drum_track == Some(t) { drum_sig } else { 0.0 };
                    let track_s = Self::read_track_sample_interp(&self.tracks, &self.audio_clips, t, pos_f);
                    let wet_t = offline_dsps[t].process(track_s + extra_drum, self.sample_rate, self.bpm);
                    let angle = (self.pans[t] + 1.0) * 0.25 * PI;
                    sum_l += wet_t * angle.cos();
                    sum_r += wet_t * angle.sin();
                }
                let (m_l, m_r) = offline_master.process_stereo(sum_l, sum_r, self.sample_rate);
                let l_i32 = ((m_l * 0.85).tanh().clamp(-1.0, 1.0) * 8_388_607.0) as i32;
                let r_i32 = ((m_r * 0.85).tanh().clamp(-1.0, 1.0) * 8_388_607.0) as i32;
                let _ = writer.write_sample(l_i32);
                let _ = writer.write_sample(r_i32);

                pos_f += speed_step;
            }
            let _ = writer.finalize();
        } else {
            return "EXPORT ERROR".to_string();
        }

        match format {
            ExportFormat::Wav => format!("EXPORTED: {}.wav", name),
            ExportFormat::Mp3 => {
                let mp3_path_buf = out_dir.join(format!("{}.mp3", name));
                let mp3_path = mp3_path_buf.to_string_lossy().to_string();
                let status = Command::new("ffmpeg")
                    .args(["-y", "-i", &wav_path, "-b:a", "320k", &mp3_path])
                    .status();
                if let Ok(st) = status {
                    if st.success() {
                        let _ = std::fs::remove_file(&wav_path);
                        return format!("EXPORTED: {}.mp3", name);
                    }
                }
                format!("EXPORTED: {}.wav", name)
            }
        }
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
        while let Ok(cmd) = self.cmd_rx.pop() {
            match cmd {
                TransportCmd::NewProject { track_count } => {
                    self.reset_session(track_count);
                    self.pending_banner = Some(format!("NEW {}-TRACK SESSION", self.track_count));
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
                            &self.tracks,
                            self.armed_track,
                            &mut self.rec_start_sample,
                            &mut self.next_clip_id,
                            &mut self.audio_clips,
                            &mut self.peak_cache,
                            self.overdub_mode,
                            spb,
                            ph,
                        );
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
                }
                TransportCmd::RecordToggle => {
                    if self.is_recording || self.count_in_samples_left > 0 {
                        if self.is_recording {
                            let ph = self.playhead;
                            let spb = self.samples_per_bar();
                            Self::push_recorded_clip(
                                &self.tracks,
                                self.armed_track,
                                &mut self.rec_start_sample,
                                &mut self.next_clip_id,
                                &mut self.audio_clips,
                                &mut self.peak_cache,
                                self.overdub_mode,
                                spb,
                                ph,
                            );
                        }
                        self.is_recording = false;
                        self.is_playing = false;
                        self.count_in_samples_left = 0;
                    } else {
                        if self.armed_track.is_none() {
                            self.armed_track = Some(self.active_track);
                        }
                        let (loop_start, loop_end) = self.loop_sample_bounds();
                        if self.loop_enabled && loop_end > loop_start {
                            self.playhead = loop_start;
                            self.playhead_f64 = loop_start as f64;
                        }
                        if self.count_in_enabled {
                            let spb = ((60.0 / self.bpm.max(40.0)) * self.sample_rate) as usize;
                            self.count_in_samples_left = spb * 4;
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
                            &self.tracks,
                            self.armed_track,
                            &mut self.rec_start_sample,
                            &mut self.next_clip_id,
                            &mut self.audio_clips,
                            &mut self.peak_cache,
                            self.overdub_mode,
                            spb,
                            ph,
                        );
                    }
                    let (loop_start, _) = self.loop_sample_bounds();
                    self.is_playing = false;
                    self.is_recording = false;
                    self.count_in_samples_left = 0;
                    self.last_triggered_drum_step = None;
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
                TransportCmd::SelectTrack(t) if t < self.track_count => {
                    self.active_track = t;
                }
                TransportCmd::ToggleArm(t) if t < self.track_count => {
                    if self.armed_track == Some(t) {
                        self.armed_track = None;
                        self.is_recording = false;
                        self.count_in_samples_left = 0;
                    } else {
                        self.armed_track = Some(t);
                        self.active_track = t;
                    }
                }
                TransportCmd::ToggleMute(t) if t < self.track_count => {
                    self.muted[t] = !self.muted[t];
                    self.dirty = true;
                }
                TransportCmd::ToggleSolo(t) if t < self.track_count => {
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
                TransportCmd::SetSynthFocus(f) => self.synth_focus = f,
                TransportCmd::SetDrumsFocus(f) => self.drums_focus = f,
                TransportCmd::ToggleMonitor => self.monitor_enabled = !self.monitor_enabled,
                TransportCmd::ToggleOverdub => self.overdub_mode = !self.overdub_mode,
                TransportCmd::ToggleMetronome => self.metro_enabled = !self.metro_enabled,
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
                TransportCmd::SetViewSeconds(s) => self.view_seconds = s.clamp(8.0, 360.0),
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
                TransportCmd::SetMasterSpeed(sp) => {
                    self.master_speed = sp.clamp(0.40, 1.60);
                }
                TransportCmd::SetChord { root_midi, quality, held } => {
                    self.synth.root_midi = root_midi;
                    self.synth.quality = quality;
                    self.synth.chord_held = held;
                }
                TransportCmd::StrumString(s) if s < STRUM_STRINGS => {
                    self.synth.string_envs[s] = 1.0;
                }
                TransportCmd::SetSynthVolume(vol) => self.synth.volume = vol.clamp(0.0, 1.0),
                TransportCmd::SetSynthRelease(rel) => self.synth.release_speed = rel.clamp(0.00003, 0.0015),
                TransportCmd::SetSynthColor(c) => self.synth.color = c.clamp(0.0, 1.0),
                TransportCmd::SetSynthDetune(d) => self.synth.detune = d.clamp(0.0, 1.0),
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
                TransportCmd::TriggerDrumVoice(v) if v < DRUM_VOICES => {
                    self.drums.trigger_voice(v, 3);
                }
                TransportCmd::AddDrumClip(clip) => {
                    self.drum_clips.retain(|c| {
                        !(c.track == clip.track
                            && c.start_bar < clip.start_bar + clip.length_bars
                            && clip.start_bar < c.start_bar + c.length_bars)
                    });
                    self.drum_clips.push(clip);
                    self.dirty = true;
                    let slot_let = ['A', 'B', 'C', 'D'][clip.pattern_slot % DRUM_BANKS];
                    self.pending_banner = Some(format!("PAT {} -> TRK {:02}", slot_let, clip.track + 1));
                }
                TransportCmd::RemoveDrumClipAt { track, bar } => {
                    self.drum_clips
                        .retain(|c| !(c.track == track && bar >= c.start_bar && bar < c.start_bar + c.length_bars));
                    self.dirty = true;
                }
                TransportCmd::MoveAudioClip { id, new_track, new_start } => {
                    let max_t = self.track_count.saturating_sub(1);
                    if let Some(c) = self.audio_clips.iter_mut().find(|c| c.id == id) {
                        c.track = new_track.min(max_t);
                        c.timeline_start = new_start.min(MAX_SAMPLES - 1);
                        self.dirty = true;
                    }
                }
                TransportCmd::SetAudioClipRepeats { id, repeats } => {
                    if let Some(c) = self.audio_clips.iter_mut().find(|c| c.id == id) {
                        c.repeats = repeats.clamp(1, 64);
                        self.dirty = true;
                    }
                }
                TransportCmd::PasteAudioClip { mut clip, target_track, target_start } => {
                    let max_t = self.track_count.saturating_sub(1);
                    clip.id = self.next_clip_id;
                    self.next_clip_id += 1;
                    clip.track = target_track.min(max_t);
                    clip.timeline_start = target_start.min(MAX_SAMPLES - 1);
                    self.audio_clips.push(clip);
                    self.dirty = true;
                    self.pending_banner = Some(format!("PASTED CLIP TO TRK {:02}", clip.track + 1));
                }
                TransportCmd::DeleteAudioClip(id) => {
                    if let Some(pos) = self.audio_clips.iter().position(|c| c.id == id) {
                        let removed = self.audio_clips.remove(pos);
                        let still_referenced = self.audio_clips.iter().any(|c| {
                            c.track == removed.track
                                && c.source_start < removed.source_start + removed.source_len
                                && removed.source_start < c.source_start + c.source_len
                        });
                        if !still_referenced && removed.track < MAX_TRACKS {
                            let b0 = (removed.source_start / PEAK_BUCKET_SIZE).min(TOTAL_BUCKETS - 1);
                            let b1 = ((removed.source_start + removed.source_len) / PEAK_BUCKET_SIZE)
                                .min(TOTAL_BUCKETS - 1);
                            for b in b0..=b1 {
                                self.peak_cache[removed.track][b] = 0.0;
                            }
                        }
                        self.dirty = true;
                    }
                }
                TransportCmd::ClearTrack(t) if t < self.track_count => {
                    self.tracks[t].fill(0.0);
                    self.peak_cache[t].fill(0.0);
                    self.drum_clips.retain(|c| c.track != t);
                    self.audio_clips.retain(|c| c.track != t);
                    self.dirty = true;
                }
                TransportCmd::ClearAllTracks => {
                    let tc = self.track_count;
                    self.reset_session(tc);
                }
                TransportCmd::ExportAudio { filename, format } => {
                    let msg = self.export_audio_file(&filename, format);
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
                TransportCmd::LoadProject { path } => match self.load_project_fihh(&path) {
                    Ok(msg) => self.pending_banner = Some(msg),
                    Err(e) => self.pending_banner = Some(e),
                },
                _ => {}
            }
        }

        let (loop_start, loop_end) = self.loop_sample_bounds();
        let spb_bar = self.samples_per_bar();
        let samples_per_beat = ((60.0 / self.bpm.max(40.0)) * self.sample_rate) as usize;
        let click_len = (self.sample_rate * 0.025) as usize;
        let any_solo = self.soloed[..self.track_count].iter().any(|&s| s);

        let effective_speed = if self.master_tape.enabled && !self.is_recording {
            self.master_speed
        } else {
            1.0
        };

        let nframes = out_l.len().min(out_r.len());
        let mut peak = 0.0f32;

        let mut gain_l = [0.0f32; MAX_TRACKS];
        let mut gain_r = [0.0f32; MAX_TRACKS];
        for t in 0..self.track_count {
            let angle = (self.pans[t] + 1.0) * 0.25 * PI;
            gain_l[t] = angle.cos();
            gain_r[t] = angle.sin();
        }

        let mut ui_drum_step = None;

        for i in 0..nframes {
            let in_s = if i < input.len() { input[i] } else { 0.0 };
            let raw_mic = if self.synth_focus || self.drums_focus { 0.0 } else { in_s };
            let target_gate = if raw_mic.abs() > 0.0025 { 1.0 } else { 0.0 };
            let coeff = if target_gate > self.gate_env { 0.03 } else { 0.001 };
            self.gate_env = flush_denormal(self.gate_env + (target_gate - self.gate_env) * coeff);
            let clean_mic = raw_mic * self.gate_env;

            let synth_sig = self.synth.process(self.sample_rate * effective_speed);

            let mut active_drum_track: Option<usize> = None;
            if self.is_playing {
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
            }
            let drum_sig = self.drums.process(self.sample_rate * effective_speed);

            let dry_source = if self.synth_focus {
                synth_sig
            } else if self.drums_focus {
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
            let live_wet = if (!self.synth_focus && !self.drums_focus && self.monitor_enabled)
                || self.is_recording
                || self.count_in_samples_left > 0
                || synth_sig.abs() > 0.0001
            {
                self.track_dsps[mon_track].process(dry_source, self.sample_rate, self.bpm)
            } else {
                0.0
            };

            let mut mix_l = 0.0f32;
            let mut mix_r = 0.0f32;
            let mut metro_click = 0.0f32;

            if self.count_in_samples_left > 0 {
                let total_count_in = samples_per_beat * 4;
                let elapsed = total_count_in.saturating_sub(self.count_in_samples_left);
                if samples_per_beat > 0 {
                    let pos_in_beat = elapsed % samples_per_beat;
                    if pos_in_beat < click_len {
                        let beat_num = (elapsed / samples_per_beat) % 4;
                        let freq = if beat_num == 0 { 1320.0 } else { 880.0 };
                        let env = 1.0 - (pos_in_beat as f32 / click_len as f32);
                        let phase = (pos_in_beat as f32 / self.sample_rate) * 2.0 * PI * freq;
                        metro_click = phase.sin() * env * 0.32;
                    }
                }

                self.count_in_samples_left -= 1;
                if self.count_in_samples_left == 0 {
                    self.rec_start_sample = Some(self.playhead);
                    self.is_recording = true;
                    self.is_playing = true;
                }
            } else if self.is_playing {
                for t in 0..self.track_count {
                    if self.is_recording && !self.overdub_mode && self.armed_track == Some(t) {
                        continue;
                    }
                    if any_solo {
                        if !self.soloed[t] {
                            continue;
                        }
                    } else if self.muted[t] {
                        continue;
                    }
                    let track_drum = if active_drum_track == Some(t) { drum_sig } else { 0.0 };
                    let track_audio =
                        Self::read_track_sample_interp(&self.tracks, &self.audio_clips, t, self.playhead_f64);
                    let processed_t =
                        self.track_dsps[t].process(track_audio + track_drum, self.sample_rate, self.bpm);
                    mix_l += processed_t * gain_l[t];
                    mix_r += processed_t * gain_r[t];
                }

                if self.metro_enabled && samples_per_beat > 0 {
                    let pos_in_beat = self.playhead % samples_per_beat;
                    if pos_in_beat < click_len {
                        let beat_num = (self.playhead / samples_per_beat) % 4;
                        let freq = if beat_num == 0 { 1320.0 } else { 880.0 };
                        let env = 1.0 - (pos_in_beat as f32 / click_len as f32);
                        let phase = (pos_in_beat as f32 / self.sample_rate) * 2.0 * PI * freq;
                        metro_click = phase.sin() * env * 0.25;
                    }
                }

                if self.is_recording {
                    if let Some(rec_t) = self.armed_track {
                        let val = if self.overdub_mode {
                            (self.tracks[rec_t][self.playhead] + dry_source).clamp(-1.0, 1.0)
                        } else {
                            dry_source.clamp(-1.0, 1.0)
                        };
                        self.tracks[rec_t][self.playhead] = val;
                        self.dirty = true;

                        let bucket = self.playhead / PEAK_BUCKET_SIZE;
                        if self.playhead % PEAK_BUCKET_SIZE == 0 && !self.overdub_mode {
                            self.peak_cache[rec_t][bucket] = val.abs();
                        } else if val.abs() > self.peak_cache[rec_t][bucket] {
                            self.peak_cache[rec_t][bucket] = val.abs();
                        }

                        if self.playhead > self.max_recorded {
                            self.max_recorded = self.playhead;
                        }
                    }
                }

                self.playhead_f64 += effective_speed as f64;
                self.playhead = (self.playhead_f64 as usize).min(MAX_SAMPLES - 1);

                let cur_view_samples = (self.view_seconds * self.sample_rate) as usize;
                if self.playhead >= cur_view_samples && self.view_seconds < MAX_TAPE_SECONDS as f32 {
                    self.view_seconds = (self.view_seconds + 16.0).min(MAX_TAPE_SECONDS as f32);
                }

                if self.loop_enabled && loop_end > loop_start && self.playhead >= loop_end {
                    if self.is_recording && !self.overdub_mode {
                        let ph = self.playhead;
                        Self::push_recorded_clip(
                            &self.tracks,
                            self.armed_track,
                            &mut self.rec_start_sample,
                            &mut self.next_clip_id,
                            &mut self.audio_clips,
                            &mut self.peak_cache,
                            self.overdub_mode,
                            spb_bar,
                            ph,
                        );
                        self.playhead = loop_start;
                        self.playhead_f64 = loop_start as f64;
                        self.is_recording = false;
                        self.is_playing = false;
                    } else if self.is_recording && self.overdub_mode {
                        let ph = self.playhead;
                        Self::push_recorded_clip(
                            &self.tracks,
                            self.armed_track,
                            &mut self.rec_start_sample,
                            &mut self.next_clip_id,
                            &mut self.audio_clips,
                            &mut self.peak_cache,
                            true,
                            spb_bar,
                            ph,
                        );
                        self.playhead = loop_start;
                        self.playhead_f64 = loop_start as f64;
                        self.rec_start_sample = Some(loop_start);
                    } else {
                        self.playhead = loop_start;
                        self.playhead_f64 = loop_start as f64;
                    }
                } else if self.playhead >= MAX_SAMPLES - 1 {
                    if self.is_recording {
                        let ph = self.playhead;
                        Self::push_recorded_clip(
                            &self.tracks,
                            self.armed_track,
                            &mut self.rec_start_sample,
                            &mut self.next_clip_id,
                            &mut self.audio_clips,
                            &mut self.peak_cache,
                            self.overdub_mode,
                            spb_bar,
                            ph,
                        );
                    }
                    self.playhead = MAX_SAMPLES - 1;
                    self.playhead_f64 = self.playhead as f64;
                    self.is_playing = false;
                    self.is_recording = false;
                }
            }

            let audition_drum = if !self.is_playing { drum_sig * 0.707 } else { 0.0 };

            let mon_active = (!self.synth_focus && !self.drums_focus && self.monitor_enabled)
                || self.is_recording
                || self.count_in_samples_left > 0
                || synth_sig.abs() > 0.0001;
            let mon_signal = if mon_active { live_wet * 0.707 } else { 0.0 };

            let (master_l, master_r) = self.master_tape.process_stereo(
                mon_signal + mix_l + audition_drum,
                mon_signal + mix_r + audition_drum,
                self.sample_rate,
            );

            out_l[i] = ((master_l + metro_click) * 0.82).tanh();
            out_r[i] = ((master_r + metro_click) * 0.82).tanh();
        }

        self.telemetry_counter += nframes;
        if self.telemetry_counter >= 1024 {
            self.telemetry_counter = 0;
            let mut peaks = [[0.0f32; WAVEFORM_BINS]; MAX_TRACKS];
            let visible_buckets = ((self.view_seconds * self.sample_rate) as usize / PEAK_BUCKET_SIZE).max(1);

            for t in 0..self.track_count {
                for b in 0..WAVEFORM_BINS {
                    let idx = ((b * visible_buckets) / WAVEFORM_BINS).min(TOTAL_BUCKETS - 1);
                    peaks[t][b] = self.peak_cache[t][idx];
                }
            }

            let count_in_beat = if self.count_in_samples_left > 0 && samples_per_beat > 0 {
                let total = samples_per_beat * 4;
                let elapsed = total.saturating_sub(self.count_in_samples_left);
                ((elapsed / samples_per_beat) as u8 + 1).min(4)
            } else {
                0
            };

            let track_fx: [TrackFxSettings; MAX_TRACKS] =
                std::array::from_fn(|t| self.track_dsps[t].settings);

            let _ = self.ui_tx.push(UiTelemetry {
                track_count: self.track_count,
                current_project_file: self.current_project_file.clone(),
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
                muted: self.muted,
                soloed: self.soloed,
                pans: self.pans,
                track_fx,
                master_tape_enabled: self.master_tape.enabled,
                master_drive: self.master_tape.drive,
                master_grain: self.master_tape.grain,
                master_speed: self.master_speed,
                drum_current_step: ui_drum_step,
                drum_active_slot: self.drums.active_slot,
                drum_slot_presets: self.drum_slot_presets,
                drum_clips: self.drum_clips.clone(),
                audio_clips: self.audio_clips.clone(),
                dirty: self.dirty,
                quit_ready: self.quit_ready,
                input_peak: peak,
                peaks,
                status_banner: self.pending_banner.take(),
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