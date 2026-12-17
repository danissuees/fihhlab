use crate::dsp::fast_tanh;
use crate::types::{
    flush_denormal, midi_to_freq, ChordQuality, LfoTarget, SynthEngine, SynthParams,
    SynthSound, SynthWave, STRUM_STRINGS, SYNTH_ENGINE_COUNT,
};
use std::f32::consts::TAU;

pub const MAX_POLY_VOICES: usize = 12;

#[derive(Clone, Copy)]
pub struct PolyVoice {
    pub active: bool,
    pub midi: i32,
    pub key_down: bool,
    pub sustained: bool,
    pub age: u64,
    pub env: f32,
    pub time_sec: f32,
    pub phase_a: f32,
    pub phase_b: f32,
    pub phase_c: f32,
    pub lp_state: f32,
    pub bp_state: f32,
    pub lp2_state: f32,
    pub bp2_state: f32,
    pub current_freq: f32,
    pub last_sample: f32,
}

impl PolyVoice {
    pub const fn empty() -> Self {
        Self {
            active: false,
            midi: 60,
            key_down: false,
            sustained: false,
            age: 0,
            env: 0.0,
            time_sec: 0.0,
            phase_a: 0.0,
            phase_b: 0.0,
            phase_c: 0.0,
            lp_state: 0.0,
            bp_state: 0.0,
            lp2_state: 0.0,
            bp2_state: 0.0,
            current_freq: 261.63,
            last_sample: 0.0,
        }
    }
}

#[inline(always)]
fn poly_blep(t: f32, dt: f32) -> f32 {
    if dt <= 0.0 || dt >= 0.49 {
        return 0.0;
    }
    if t < dt {
        let x = t / dt;
        x + x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

#[inline(always)]
fn blep_saw(phase: f32, dt: f32) -> f32 {
    let p = phase.rem_euclid(1.0);
    (2.0 * p - 1.0) - poly_blep(p, dt)
}

#[inline(always)]
fn blep_pulse(phase: f32, pw: f32, dt: f32) -> f32 {
    let p = phase.rem_euclid(1.0);
    let mut y = if p < pw { 1.0 } else { -1.0 };
    y += poly_blep(p, dt);
    y -= poly_blep((p + 1.0 - pw).rem_euclid(1.0), dt);
    // Remove DC offset of asymmetric pulse wave
    y - (2.0 * pw - 1.0)
}

#[inline(always)]
fn nyquist_gain(freq: f32, mult: f32, sample_rate: f32) -> f32 {
    ((sample_rate * 0.44 - freq * mult) / (sample_rate * 0.12)).clamp(0.0, 1.0)
}

#[inline(always)]
fn svf_lowpass(
    input: f32,
    cutoff_norm: f32,
    reso: f32,
    lp: &mut f32,
    bp: &mut f32,
    freq: f32,
    sample_rate: f32,
) -> f32 {
    // Cytomic TPT (Zero-Delay Feedback) SVF with pitch keytracking & unconditional stability
    let keytrack = (freq / 261.63).clamp(0.25, 4.0).powf(0.42);
    let base_hz = 90.0 * (150.0f32).powf(cutoff_norm.clamp(0.0, 1.0));
    let fc = (base_hz * keytrack).clamp(45.0, sample_rate * 0.42);
    let g = (std::f32::consts::PI * fc / sample_rate).tan();
    let r = reso.clamp(0.0, 0.88);
    let k = (2.0 - 1.85 * r).clamp(0.15, 2.0);
    let a1 = 1.0 / (1.0 + g * (g + k));
    let a2 = g * a1;
    let a3 = g * a2;
    let v3 = input - *lp;
    let v1 = a1 * *bp + a2 * v3;
    let v2 = *lp + a2 * *bp + a3 * v3;
    *bp = flush_denormal(2.0 * v1 - *bp);
    *lp = flush_denormal(2.0 * v2 - *lp);
    v2 * (1.0 - r * 0.22)
}

pub struct OmnichordSynth {
    pub engine: SynthEngine,
    pub sound: SynthSound,
    pub root_midi: i32,
    pub quality: ChordQuality,
    pub chord_held: bool,
    pub chord_env: f32,
    pub chord_phases_a: [f32; 4],
    pub chord_phases_b: [f32; 4],
    pub string_envs: [f32; STRUM_STRINGS],
    pub string_phases_a: [f32; STRUM_STRINGS],
    pub string_phases_b: [f32; STRUM_STRINGS],
    pub voices: [PolyVoice; MAX_POLY_VOICES],
    pub sustain_pedal: bool,
    pub voice_counter: u64,
    pub lfo_phase: f32,
    pub volume: f32,
    pub release_speed: f32,
    pub color: f32,
    pub detune: f32,
    pub resonance: f32,
    pub mod_rate: f32,
    pub mod_depth: f32,
    pub attack: f32,
    pub osc_wave: SynthWave,
    pub sub_level: f32,
    pub filter_env_amt: f32,
    pub drive: f32,
    pub lfo_target: LfoTarget,
    pub glide: f32,
    pub mono_mode: bool,
    pub osc2_interval: i8,
    pub filter_24db: bool,
    pub noise_level: f32,
    pub params_bank: [SynthParams; SYNTH_ENGINE_COUNT],
    pub preset_bank: [u8; SYNTH_ENGINE_COUNT],
    pub lp_state: f32,
    rng_state: u32,
    smooth_headroom: f32,
    smooth_vol: f32,
    smooth_color: f32,
    smooth_reso: f32,
    declick_dc: f32,
    chorus_buf: [f32; 2048],
    chorus_idx: usize,
    chorus_lfo: f32,
}

impl OmnichordSynth {
    pub fn new() -> Self {
        let params_bank: [SynthParams; SYNTH_ENGINE_COUNT] =
            std::array::from_fn(|i| SynthEngine::ALL[i].default_params());
        let p0 = params_bank[0];
        Self {
            engine: SynthEngine::Omnichord,
            sound: p0.sound,
            root_midi: 60,
            quality: ChordQuality::Major,
            chord_held: false,
            chord_env: 0.0,
            chord_phases_a: [0.0; 4],
            chord_phases_b: [0.0; 4],
            string_envs: [0.0; STRUM_STRINGS],
            string_phases_a: [0.0; STRUM_STRINGS],
            string_phases_b: [0.0; STRUM_STRINGS],
            voices: [PolyVoice::empty(); MAX_POLY_VOICES],
            sustain_pedal: false,
            voice_counter: 0,
            lfo_phase: 0.0,
            volume: p0.volume,
            release_speed: p0.release_speed,
            color: p0.color,
            detune: p0.detune,
            resonance: p0.resonance,
            mod_rate: p0.mod_rate,
            mod_depth: p0.mod_depth,
            attack: p0.attack,
            osc_wave: p0.osc_wave,
            sub_level: p0.sub_level,
            filter_env_amt: p0.filter_env_amt,
            drive: p0.drive,
            lfo_target: p0.lfo_target,
            glide: p0.glide,
            mono_mode: p0.mono_mode,
            osc2_interval: p0.osc2_interval,
            filter_24db: p0.filter_24db,
            noise_level: p0.noise_level,
            params_bank,
            preset_bank: [0; SYNTH_ENGINE_COUNT],
            lp_state: 0.0,
            rng_state: 0x1234_5678,
            smooth_headroom: 1.0,
            smooth_vol: p0.volume,
            smooth_color: p0.color,
            smooth_reso: p0.resonance,
            declick_dc: 0.0,
            chorus_buf: [0.0; 2048],
            chorus_idx: 0,
            chorus_lfo: 0.0,
        }
    }

    #[inline(always)]
    fn next_noise(&mut self) -> f32 {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng_state = if x == 0 { 0x9E37_79B9 } else { x };
        ((self.rng_state as f32) / (u32::MAX as f32)) * 2.0 - 1.0
    }

    pub fn apply_params(&mut self, p: SynthParams) {
        self.sound = p.sound;
        self.volume = p.volume.clamp(0.0, 1.0);
        self.release_speed = p.release_speed.clamp(0.00003, 0.0015);
        self.color = p.color.clamp(0.0, 1.0);
        self.detune = p.detune.clamp(0.0, 1.0);
        self.resonance = p.resonance.clamp(0.0, 1.0);
        self.mod_rate = p.mod_rate.clamp(0.0, 1.0);
        self.mod_depth = p.mod_depth.clamp(0.0, 1.0);
        self.attack = p.attack.clamp(0.0, 1.0);
        self.osc_wave = p.osc_wave;
        self.sub_level = p.sub_level.clamp(0.0, 1.0);
        self.filter_env_amt = p.filter_env_amt.clamp(0.0, 1.0);
        self.drive = p.drive.clamp(0.0, 1.0);
        self.lfo_target = p.lfo_target;
        self.glide = p.glide.clamp(0.0, 1.0);
        self.mono_mode = p.mono_mode;
        self.osc2_interval = p.osc2_interval;
        self.filter_24db = p.filter_24db;
        self.noise_level = p.noise_level.clamp(0.0, 1.0);
    }

    pub fn save_active_to_bank(&mut self) {
        self.params_bank[self.engine as usize] = SynthParams {
            sound: self.sound,
            volume: self.volume,
            release_speed: self.release_speed,
            color: self.color,
            detune: self.detune,
            resonance: self.resonance,
            mod_rate: self.mod_rate,
            mod_depth: self.mod_depth,
            attack: self.attack,
            osc_wave: self.osc_wave,
            sub_level: self.sub_level,
            filter_env_amt: self.filter_env_amt,
            drive: self.drive,
            lfo_target: self.lfo_target,
            glide: self.glide,
            mono_mode: self.mono_mode,
            osc2_interval: self.osc2_interval,
            filter_24db: self.filter_24db,
            noise_level: self.noise_level,
        };
    }

    pub fn set_engine(&mut self, eng: SynthEngine) {
        if self.engine != eng {
            self.save_active_to_bank();
            self.engine = eng;
            self.apply_params(self.params_bank[eng as usize]);
            self.chord_held = false;
            for v in &mut self.voices {
                v.key_down = false;
                v.sustained = false;
            }
        }
    }

    pub fn note_on(&mut self, midi: i32) {
        self.voice_counter = self.voice_counter.wrapping_add(1);
        let age = self.voice_counter;

        if self.mono_mode && self.engine.uses_modulation() {
            for v in self.voices[1..].iter_mut() {
                v.key_down = false;
                v.sustained = false;
            }
            let v0 = &mut self.voices[0];
            if !v0.active {
                *v0 = PolyVoice::empty();
                v0.current_freq = midi_to_freq(midi);
            }
            v0.active = true;
            v0.midi = midi;
            v0.key_down = true;
            v0.sustained = false;
            v0.age = age;
            v0.time_sec = 0.0;
            return;
        }

        if let Some(v) = self.voices.iter_mut().find(|v| v.active && v.midi == midi) {
            v.key_down = true;
            v.sustained = false;
            v.age = age;
            v.time_sec = 0.0;
            return;
        }

        let slot = self
            .voices
            .iter()
            .position(|v| !v.active)
            .unwrap_or_else(|| {
                self.voices
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, v)| (v.key_down as u8, v.env.to_bits()))
                    .map(|(i, _)| i)
                    .unwrap_or(0)
            });

        if self.voices[slot].active {
            let old = self.voices[slot];
            self.declick_dc += old.last_sample * old.env;
        }

        self.voices[slot] = PolyVoice {
            active: true,
            midi,
            key_down: true,
            sustained: false,
            age,
            env: 0.0,
            time_sec: 0.0,
            phase_a: 0.0,
            phase_b: 0.13,
            phase_c: 0.37,
            lp_state: 0.0,
            bp_state: 0.0,
            lp2_state: 0.0,
            bp2_state: 0.0,
            current_freq: midi_to_freq(midi),
            last_sample: 0.0,
        };
    }

    pub fn note_off(&mut self, midi: i32) {
        for v in &mut self.voices {
            if v.active && v.midi == midi && v.key_down {
                v.key_down = false;
                if self.sustain_pedal {
                    v.sustained = true;
                }
            }
        }
    }

    pub fn set_sustain(&mut self, down: bool) {
        self.sustain_pedal = down;
        if !down {
            for v in &mut self.voices {
                if v.active && !v.key_down {
                    v.sustained = false;
                }
            }
        }
    }

    pub fn all_notes_off(&mut self) {
        self.chord_held = false;
        self.sustain_pedal = false;
        for v in &mut self.voices {
            if v.active {
                v.key_down = false;
                v.sustained = false;
            }
        }
    }

    #[inline(always)]
    pub fn has_active_sound(&self) -> bool {
        if self.chord_held || self.chord_env > 1e-4 {
            return true;
        }
        for v in &self.voices {
            if v.active && (v.key_down || v.sustained || v.env > 1e-4) {
                return true;
            }
        }
        for &se in &self.string_envs {
            if se > 1e-4 {
                return true;
            }
        }
        false
    }

    pub fn apply_track_config(&mut self, engine: SynthEngine, preset_idx: u8, params: SynthParams) {
        self.engine = engine;
        self.preset_bank[engine as usize] = preset_idx;
        self.params_bank[engine as usize] = params;
        self.apply_params(params);
    }

    #[inline(always)]
    fn process_omnichord(&mut self, sample_rate: f32) -> f32 {
        let target_chord = if self.chord_held { 1.0 } else { 0.0 };
        let (atk_c, rel_c) = match self.sound {
            SynthSound::OmniSpacePad => (0.0008, 0.00018),
            SynthSound::OmniMarimba => (0.008, 0.0012),
            SynthSound::OmniChiptune => (0.012, 0.0014),
            _ => (0.003, 0.0004),
        };
        let chord_coeff = if target_chord > self.chord_env { atk_c } else { rel_c };
        self.chord_env = flush_denormal(self.chord_env + (target_chord - self.chord_env) * chord_coeff);

        let intervals = self.quality.intervals();
        let detune_ratio = 1.0 + (self.detune * 0.0085);
        let mut chord_sum = 0.0f32;

        if self.chord_env > 0.0001 {
            for idx in 0..4 {
                let deg = intervals[idx % intervals.len()];
                let octave_shift = if idx == 3 && intervals.len() == 3 { 12 } else { 0 };
                let freq = midi_to_freq(self.root_midi - 12 + deg + octave_shift);

                let inc_c_a = freq / sample_rate;
                let inc_c_b = (freq * detune_ratio) / sample_rate;
                self.chord_phases_a[idx] += inc_c_a;
                if self.chord_phases_a[idx] >= 1.0 {
                    self.chord_phases_a[idx] -= 1.0;
                }

                self.chord_phases_b[idx] += inc_c_b;
                if self.chord_phases_b[idx] >= 1.0 {
                    self.chord_phases_b[idx] -= 1.0;
                }

                let pa = self.chord_phases_a[idx];
                let pb = self.chord_phases_b[idx];
                let osc = match self.sound {
                    SynthSound::OmniOrgan => {
                        (pa * TAU).sin() * 0.45
                            + (pa * 2.0 * TAU).sin() * 0.30
                            + (pa * 3.0 * TAU).sin() * 0.15
                            + (pb * 4.0 * TAU).sin() * 0.10
                    }
                    SynthSound::OmniCelesta => {
                        (pa * TAU).sin() * 0.65 + (pa * 2.0 * TAU).sin() * 0.25 + (pb * 4.0 * TAU).sin() * 0.10
                    }
                    SynthSound::OmniMarimba => {
                        (pa * TAU).sin() * 0.78 + (pb * 4.0 * TAU).sin() * 0.12
                    }
                    SynthSound::OmniBrass => {
                        let s1 = blep_saw(pa, inc_c_a);
                        let s2 = blep_saw(pb, inc_c_b);
                        (s1 * 0.52 + s2 * 0.48) * 0.75
                    }
                    SynthSound::OmniChiptune => {
                        let sq_a = blep_pulse(pa, 0.25, inc_c_a);
                        let sq_b = blep_pulse(pb, 0.50, inc_c_b);
                        (sq_a * 0.52 + sq_b * 0.34) * 0.60
                    }
                    SynthSound::OmniSpacePad => {
                        let s1 = blep_saw(pa, inc_c_a);
                        let s2 = blep_saw(pb, inc_c_b);
                        let tri = 1.0 - 4.0 * (pa - 0.5).abs();
                        (s1 * 0.34 + s2 * 0.34 + tri * 0.34) * 0.76
                    }
                    _ => {
                        let tri_a = 1.0 - 4.0 * (pa - 0.5).abs();
                        let tri_b = 1.0 - 4.0 * (pb - 0.5).abs();
                        let saw = blep_saw(pa, inc_c_a);
                        tri_a * 0.48 + tri_b * 0.34 + saw * 0.18
                    }
                };
                chord_sum += osc * 0.24;
            }
            chord_sum *= self.chord_env;
        }

        let mut harp_sum = 0.0f32;
        for s in 0..STRUM_STRINGS {
            let env = self.string_envs[s];
            if env > 0.0001 {
                let octave = (s / intervals.len()) as i32;
                let deg = intervals[s % intervals.len()];
                let freq = midi_to_freq(self.root_midi + octave * 12 + deg);

                let inc_s_a = freq / sample_rate;
                let inc_s_b = (freq * detune_ratio) / sample_rate;
                self.string_phases_a[s] += inc_s_a;
                if self.string_phases_a[s] >= 1.0 {
                    self.string_phases_a[s] -= 1.0;
                }

                self.string_phases_b[s] += inc_s_b;
                if self.string_phases_b[s] >= 1.0 {
                    self.string_phases_b[s] -= 1.0;
                }

                let pa = self.string_phases_a[s];
                let pb = self.string_phases_b[s];
                let string_sig = match self.sound {
                    SynthSound::OmniCelesta => {
                        let aa3 = nyquist_gain(freq, 3.0, sample_rate);
                        let fm = (pa * TAU + (pa * 3.0 * TAU).sin() * 0.85 * env * aa3).sin();
                        fm * 0.72 + (pb * 2.0 * TAU).sin() * 0.28 * nyquist_gain(freq, 2.0, sample_rate)
                    }
                    SynthSound::OmniMarimba => {
                        (pa * TAU).sin() * 0.72 + (pa * 4.0 * TAU).sin() * (0.28 * env * env * nyquist_gain(freq, 4.0, sample_rate))
                    }
                    SynthSound::OmniChiptune => {
                        blep_pulse(pa, 0.5, inc_s_a) * 0.62
                    }
                    SynthSound::OmniBrass => {
                        (blep_saw(pa, inc_s_a) * 0.55 + blep_saw(pb, inc_s_b) * 0.45) * 0.74
                    }
                    _ => {
                        let bell_a = (pa * TAU).sin() * 0.65 + (1.0 - 4.0 * (pa - 0.5).abs()) * 0.35;
                        let bell_b = (pb * TAU).sin() * 0.65 + (1.0 - 4.0 * (pb - 0.5).abs()) * 0.35;
                        bell_a * 0.6 + bell_b * 0.4
                    }
                };
                harp_sum += string_sig * env * 0.22;

                self.string_envs[s] = flush_denormal(env * (1.0 - self.release_speed));
            }
        }

        let raw = (chord_sum + harp_sum) * self.volume * 1.4;
        let cutoff_alpha = (0.04 + self.color.clamp(0.0, 1.0) * 0.72).clamp(0.04, 0.85);
        self.lp_state = flush_denormal(self.lp_state + cutoff_alpha * (raw - self.lp_state));
        fast_tanh(self.lp_state)
    }

    #[inline(always)]
    fn process_poly(&mut self, sample_rate: f32) -> f32 {
        let sr = sample_rate.max(8000.0);
        let dt = 1.0 / sr;
        let sr_scale = (44100.0 / sr).clamp(0.25, 2.0);
        let smooth_c = (1.0 - (-1.0 / (0.010 * sr)).exp()).clamp(0.0005, 0.2);

        self.smooth_vol = flush_denormal(self.smooth_vol + (self.volume - self.smooth_vol) * smooth_c);
        self.smooth_color = flush_denormal(self.smooth_color + (self.color.clamp(0.0, 1.0) - self.smooth_color) * smooth_c);
        self.smooth_reso = flush_denormal(self.smooth_reso + (self.resonance.clamp(0.0, 1.0) - self.smooth_reso) * smooth_c);

        let lfo_hz = if self.engine.uses_modulation() {
            0.3 + self.mod_rate.clamp(0.0, 1.0) * 11.5
        } else {
            match self.sound {
                SynthSound::HammondB3 => 5.8 + self.detune * 2.5,
                SynthSound::Rhodes => 3.4 + self.detune * 2.2,
                SynthSound::D50Fantasia => 4.2 + self.detune * 1.8,
                SynthSound::Farfisa => 6.2 + self.detune * 2.0,
                SynthSound::CumbiaAccordionReed => 4.8 + self.detune * 1.5,
                SynthSound::VilleraKeytar | SynthSound::CaritaTropical => 5.4 + self.detune * 1.4,
                _ => 2.2,
            }
        };
        self.lfo_phase += lfo_hz * dt;
        if self.lfo_phase >= 1.0 {
            self.lfo_phase -= 1.0;
        }
        let lfo_sin = (self.lfo_phase * TAU).sin();

        let color = self.smooth_color;
        let detune = self.detune.clamp(0.0, 1.0);
        let reso = self.smooth_reso;
        let mod_amt = self.mod_depth.clamp(0.0, 1.0);
        let atk_norm = self.attack.clamp(0.0, 1.0);
        let user_attack_coeff = (0.14 * (0.015f32).powf(atk_norm) * sr_scale).clamp(0.0003, 0.22);

        let rel_norm = ((self.release_speed - 0.00003) / (0.0015 - 0.00003)).clamp(0.0, 1.0);
        let rel_coeff = (0.00004 + rel_norm * 0.0016) * sr_scale;
        let decay_smooth = (0.0025 * sr_scale).clamp(0.0005, 0.02);

        let noise_sample = self.next_noise();
        let mut mix = 0.0f32;
        let mut active_voices = 0usize;

        for v in &mut self.voices {
            if !v.active {
                continue;
            }
            active_voices += 1;
            v.time_sec += dt;

            let held = v.key_down || v.sustained;
            let attack_coeff = if self.engine.uses_modulation() {
                user_attack_coeff
            } else {
                let base_a = match self.sound {
                    SynthSound::GrandPiano
                    | SynthSound::UprightFelt
                    | SynthSound::HonkyTonk
                    | SynthSound::Harpsichord
                    | SynthSound::Celesta
                    | SynthSound::ToyPiano
                    | SynthSound::PreparedPiano
                    | SynthSound::Dx7Ep
                    | SynthSound::Wurlitzer
                    | SynthSound::WurlitzerCrunch
                    | SynthSound::Clavinet
                    | SynthSound::TropiMarimba => 0.10,
                    SynthSound::HammondB3
                    | SynthSound::VoxContinental
                    | SynthSound::Farfisa
                    | SynthSound::ReggaeBubble => 0.16,
                    SynthSound::PipeOrgan => 0.015,
                    SynthSound::PanFlute => 0.022,
                    SynthSound::D50Fantasia => 0.0045,
                    _ => 0.035,
                };
                (base_a * sr_scale).clamp(0.001, 0.25)
            };

            if held {
                let sustain_target = match self.sound {
                    SynthSound::GrandPiano | SynthSound::HonkyTonk => {
                        let decay_rate = 0.45 + ((v.midi - 48).max(0) as f32) * 0.025;
                        (-v.time_sec * decay_rate).exp().max(0.02)
                    }
                    SynthSound::UprightFelt => (-v.time_sec * 0.65).exp().max(0.02),
                    SynthSound::Harpsichord => (-v.time_sec * 2.4).exp().max(0.01),
                    SynthSound::Celesta => (-v.time_sec * 1.4).exp().max(0.015),
                    SynthSound::ToyPiano => (-v.time_sec * 3.8).exp().max(0.005),
                    SynthSound::PreparedPiano => (-v.time_sec * 3.2).exp().max(0.01),
                    SynthSound::Rhodes => (-v.time_sec * 0.52).exp().max(0.05),
                    SynthSound::Wurlitzer | SynthSound::WurlitzerCrunch => (-v.time_sec * 0.72).exp().max(0.04),
                    SynthSound::Clavinet => (-v.time_sec * 2.2).exp().max(0.015),
                    SynthSound::Dx7Ep => (-v.time_sec * 0.65).exp().max(0.04),
                    SynthSound::Op1String => (-v.time_sec * 1.1).exp().max(0.02),
                    SynthSound::Tb303Acid => (-v.time_sec * 2.8).exp().max(0.08),
                    SynthSound::ReggaeBubble => (-v.time_sec * 9.5).exp().max(0.01),
                    SynthSound::TropiMarimba => (-v.time_sec * 4.5).exp().max(0.008),
                    _ => 1.0,
                };
                let coeff = if sustain_target > v.env { attack_coeff } else { decay_smooth };
                v.env = flush_denormal(v.env + (sustain_target - v.env) * coeff);
            } else {
                let r_c = match self.sound {
                    SynthSound::HammondB3
                    | SynthSound::VoxContinental
                    | SynthSound::Farfisa
                    | SynthSound::ReggaeBubble => (rel_coeff * 2.2).clamp(0.0002, 0.02),
                    SynthSound::PipeOrgan => (rel_coeff * 0.65).clamp(0.00004, 0.005),
                    _ => rel_coeff,
                };
                v.env = flush_denormal(v.env * (1.0 - r_c));
                if v.env < 0.00015 {
                    v.active = false;
                    v.env = 0.0;
                    continue;
                }
            }

            let base_midi = if self.engine == SynthEngine::BassLab {
                (v.midi - 12).max(21)
            } else {
                v.midi
            };
            let target_freq = midi_to_freq(base_midi);
            if self.glide > 0.01 && self.engine.uses_modulation() {
                let glide_coeff = (0.04 * (0.015f32).powf(self.glide.clamp(0.0, 1.0))).clamp(0.0002, 0.10);
                v.current_freq += (target_freq - v.current_freq) * glide_coeff;
            } else {
                v.current_freq = target_freq;
            }
            let freq = v.current_freq;
            let pitch_mod = if self.engine.uses_modulation() && self.lfo_target == LfoTarget::Pitch {
                1.0 + lfo_sin * mod_amt * 0.032
            } else if self.engine.uses_modulation() {
                1.0 + lfo_sin * mod_amt * 0.004
            } else {
                1.0
            };
            let inc_a = freq * pitch_mod * dt;
            let detune_mul = match self.sound {
                SynthSound::GrandPiano | SynthSound::UprightFelt => 1.0007 + detune * 0.0022,
                SynthSound::HonkyTonk => 1.0065 + detune * 0.0085,
                SynthSound::Juno106 | SynthSound::Prophet5 | SynthSound::ObXa => 1.002 + detune * 0.0095,
                SynthSound::Minimoog | SynthSound::Op1Cluster => 1.0035 + detune * 0.014,
                SynthSound::BassReese => 1.0055 + detune * 0.018,
                SynthSound::BassWobble => 1.004 + detune * 0.012,
                SynthSound::HammondB3 => 1.0 + lfo_sin * (0.001 + detune * 0.0035),
                SynthSound::PipeOrgan => 1.0012 + detune * 0.0030,
                SynthSound::CumbiaAccordionReed => 1.0055 + detune * 0.0065,
                SynthSound::VilleraKeytar | SynthSound::CumbiaSynthBrass => 1.003 + detune * 0.0085,
                SynthSound::D50Fantasia => 1.0025 + lfo_sin * 0.003,
                _ => 1.0 + detune * 0.0035,
            };

            let osc2_ratio = if self.engine.uses_modulation() && self.osc2_interval != 0 {
                2.0f32.powf(self.osc2_interval as f32 / 12.0)
            } else {
                1.0
            };
            let inc_b = inc_a * detune_mul * osc2_ratio;
            let inc_c = inc_a * 0.5;
            v.phase_a += inc_a;
            if v.phase_a >= 1.0 {
                v.phase_a -= 1.0;
            }
            v.phase_b += inc_b;
            if v.phase_b >= 1.0 {
                v.phase_b -= 1.0;
            }
            v.phase_c += inc_c;
            if v.phase_c >= 1.0 {
                v.phase_c -= 1.0;
            }

            let pa = v.phase_a;
            let pb = v.phase_b;
            let pc = v.phase_c;
            let filter_lfo = if self.lfo_target == LfoTarget::Filter {
                lfo_sin * mod_amt * 0.28
            } else {
                lfo_sin * mod_amt * 0.08
            };
            let filter_env = (-v.time_sec * 6.5).exp() * self.filter_env_amt.clamp(0.0, 1.0) * 0.38;
            let mod_cutoff = (0.04 + color * 0.56 + filter_lfo + filter_env).clamp(0.02, 0.72);
            let sub_lvl = self.sub_level.clamp(0.0, 1.0);
            let pwm_mod = if self.lfo_target == LfoTarget::Pwm {
                0.38 * lfo_sin * (0.2 + mod_amt * 0.8)
            } else {
                0.18 * lfo_sin * mod_amt
            };

            let sample = match self.sound {
                SynthSound::GrandPiano => {
                    // Acoustic Concert Grand: struck steel-string comb + inharmonic stiffness + felt hammer knock + soundboard SVF
                    let key_norm = ((v.midi - 36).clamp(0, 60) as f32) / 60.0;
                    let hammer = (-v.time_sec * (38.0 + key_norm * 24.0)).exp();
                    let string_bright = (-v.time_sec * (1.8 + key_norm * 2.2)).exp();
                    let str_a = blep_saw(pa, inc_a) - 0.55 * blep_saw(pa + 0.125, inc_a);
                    let str_b = blep_saw(pb, inc_b) - 0.55 * blep_saw(pb + 0.125, inc_b);
                    let body = (pa * TAU).sin() * 0.42 + (pb * TAU).sin() * 0.34;
                    let stiff = ((v.time_sec * freq * 2.0025).rem_euclid(1.0) * TAU).sin() * (0.14 * string_bright) * nyquist_gain(freq, 2.0, sr)
                        + ((v.time_sec * freq * 3.007).rem_euclid(1.0) * TAU).sin() * (0.08 * string_bright) * nyquist_gain(freq, 3.0, sr);
                    let hammer_knock = ((pc * TAU).sin() * 0.28 + noise_sample * 0.14) * hammer;
                    let raw_p = (str_a * 0.26 + str_b * 0.24 + body + stiff + hammer_knock) * 0.62;
                    let cutoff = (0.06 + color * 0.24 + string_bright * (0.20 + color * 0.28) + hammer * 0.28).clamp(0.04, 0.86);
                    let soundboard = svf_lowpass(raw_p, cutoff, 0.14, &mut v.lp_state, &mut v.bp_state, freq, sr);
                    fast_tanh(soundboard * 1.12) * 0.88
                }
                SynthSound::UprightFelt => {
                    let hammer = (-v.time_sec * 26.0).exp();
                    let string_bright = (-v.time_sec * 2.4).exp();
                    let str_a = blep_saw(pa, inc_a) - 0.65 * blep_saw(pa + 0.14, inc_a);
                    let str_b = blep_saw(pb, inc_b) - 0.65 * blep_saw(pb + 0.14, inc_b);
                    let body = (pa * TAU).sin() * 0.50 + (pb * TAU).sin() * 0.42;
                    let felt_thump = (pc * TAU).sin() * hammer * 0.24;
                    let raw_u = (str_a * 0.16 + str_b * 0.15 + body + felt_thump) * 0.58;
                    let cutoff = (0.035 + color * 0.14 + string_bright * 0.10 + hammer * 0.12).clamp(0.025, 0.42);
                    let soundboard = svf_lowpass(raw_u, cutoff, 0.10, &mut v.lp_state, &mut v.bp_state, freq, sr);
                    fast_tanh(soundboard * 1.08) * 0.86
                }
                SynthSound::Rhodes => {
                    let tine_env = (-v.time_sec * 18.0).exp();
                    let aa7 = nyquist_gain(freq, 7.0, sample_rate);
                    let aa2 = nyquist_gain(freq, 2.0, sample_rate);
                    let bell_mod = (pa * 7.0 * TAU).sin() * tine_env * (0.35 + color * 0.65) * aa7;
                    let body = (pa * TAU + bell_mod).sin();
                    let warmth = (pa * 2.0 * TAU).sin() * 0.16 * aa2 + (pb * TAU).sin() * 0.20;
                    let trem = 1.0 - detune * 0.28 * (0.5 + 0.5 * lfo_sin);
                    (body * 0.72 + warmth) * trem * 0.58
                }
                SynthSound::Wurlitzer => {
                    let bark_env = (-v.time_sec * 24.0).exp();
                    let aa3 = nyquist_gain(freq, 3.0, sample_rate);
                    let reed = (pa * TAU + (pa * 3.0 * TAU).sin() * (0.28 + bark_env * 0.55) * aa3).sin();
                    let odd = (pa * 3.0 * TAU).sin() * (0.18 + color * 0.16) * aa3;
                    let trem = 1.0 - detune * 0.24 * (0.5 + 0.5 * lfo_sin);
                    fast_tanh((reed * 0.78 + odd) * (1.05 + bark_env * 0.45)) * trem * 0.54
                }
                SynthSound::Clavinet => {
                    let pluck = (-v.time_sec * 35.0).exp();
                    let pw = (0.22 + color * 0.18).clamp(0.10, 0.45);
                    let pulse = blep_pulse(pa, pw, inc_a) * 0.75;
                    let aa4 = nyquist_gain(freq, 4.0, sample_rate);
                    let snap = (pa * 4.0 * TAU).sin() * pluck * 0.40 * aa4;
                    let raw_c = (pulse * 0.62 + (pb * 2.0 * TAU).sin() * 0.32 * nyquist_gain(freq, 2.0, sample_rate) + snap) * 0.58;
                    svf_lowpass(raw_c, (0.18 + color * 0.48 + pluck * 0.2).clamp(0.05, 0.85), 0.35, &mut v.lp_state, &mut v.bp_state, freq, sr)
                }
                SynthSound::HammondB3 => {
                    let click = (-v.time_sec * 110.0).exp() * 0.20 * (pa * 5.0 * TAU).sin() * nyquist_gain(freq, 5.0, sample_rate);
                    let d16 = (pc * TAU).sin() * 0.28;
                    let d8 = (pa * TAU).sin() * 0.44;
                    // Exact 5 1/3' harmonic via 3 * pc (integer multiple of half-rate pc, zero wrap click!)
                    let d5 = (pc * 3.0 * TAU).sin() * (0.16 + color * 0.14) * nyquist_gain(freq, 1.5, sample_rate);
                    let d4 = (pa * 2.0 * TAU).sin() * (0.20 + color * 0.18) * nyquist_gain(freq, 2.0, sample_rate);
                    let d2 = (pa * 4.0 * TAU).sin() * (color * 0.16) * nyquist_gain(freq, 4.0, sample_rate);
                    let leslie = 1.0 + lfo_sin * (0.04 + detune * 0.14);
                    fast_tanh((d16 + d8 + d5 + d4 + d2 + click) * 0.60) * leslie * 0.60
                }
                SynthSound::VoxContinental => {
                    let sq1 = blep_pulse(pa, 0.5, inc_a) * 0.44;
                    let sq2 = blep_pulse((pa * 2.0).rem_euclid(1.0), 0.5, inc_a * 2.0) * 0.30 * nyquist_gain(freq, 2.0, sample_rate);
                    let tri = (1.0 - 4.0 * (pb - 0.5).abs()) * 0.34;
                    let vib = 1.0 + lfo_sin * 0.06;
                    fast_tanh((sq1 + sq2 * (0.4 + color * 0.6) + tri) * 0.78) * vib * 0.52
                }
                SynthSound::Op1Pulse => {
                    let pwm = (0.5 + 0.36 * lfo_sin * (0.25 + mod_amt * 0.75)).clamp(0.08, 0.92);
                    let p1 = blep_pulse(pa, pwm, inc_a) * 0.72;
                    let p2 = blep_pulse(pb, 0.5, inc_b) * 0.42;
                    svf_lowpass((p1 + p2) * 0.42, mod_cutoff, reso, &mut v.lp_state, &mut v.bp_state, freq, sr)
                }
                SynthSound::Op1String => {
                    let pluck = (-v.time_sec * (8.0 + (1.0 - color) * 14.0)).exp();
                    let tri = 1.0 - 4.0 * (pa - 0.5).abs();
                    let saw = blep_saw(pb, inc_b);
                    let body = tri * 0.55 + saw * (0.20 + pluck * 0.42);
                    svf_lowpass(body * 0.58, (0.08 + color * 0.35 + pluck * 0.32).clamp(0.04, 0.85), 0.18, &mut v.lp_state, &mut v.bp_state, freq, sr)
                }
                SynthSound::Op1Cluster => {
                    let s1 = blep_saw(pa, inc_a);
                    let s2 = blep_saw(pb, inc_b);
                    let p5 = (v.time_sec * freq * 1.498).rem_euclid(1.0);
                    let s3 = blep_saw(p5, inc_a * 1.498) * nyquist_gain(freq, 1.5, sample_rate);
                    let s4 = blep_saw(pc, inc_c);
                    let raw_cl = (s1 * 0.32 + s2 * 0.32 + s3 * 0.24 + s4 * 0.20) * 0.52;
                    svf_lowpass(raw_cl, mod_cutoff, reso, &mut v.lp_state, &mut v.bp_state, freq, sr)
                }
                SynthSound::Op1Fm => {
                    let fm_env = (-v.time_sec * 10.0).exp();
                    let aa3 = nyquist_gain(freq, 3.0, sample_rate);
                    let idx = (0.3 + color * 1.3 + mod_amt * 0.8 * (0.5 + 0.5 * lfo_sin)) * (0.4 + 0.6 * fm_env) * aa3;
                    let mod1 = (pa * 3.0 * TAU).sin() * idx;
                    let car = (pa * TAU + mod1).sin() * 0.6 + (pb * 2.0 * TAU).sin() * 0.24 * nyquist_gain(freq, 2.0, sample_rate);
                    svf_lowpass(car * 0.58, (0.14 + color * 0.55).clamp(0.05, 0.85), reso * 0.5, &mut v.lp_state, &mut v.bp_state, freq, sr)
                }
                SynthSound::Op1Digital => {
                    let raw_d = ((pa * TAU).sin()
                        + (pa * 2.0 * TAU).sin() * 0.48 * nyquist_gain(freq, 2.0, sample_rate)
                        + (pb * 3.0 * TAU).sin() * 0.32 * nyquist_gain(freq, 3.0, sample_rate))
                        * 0.42;
                    let steps = (5.0 + (1.0 - reso) * 18.0).round().max(4.0);
                    let crushed = (raw_d * steps).round() / steps;
                    svf_lowpass(crushed, mod_cutoff, reso * 0.6, &mut v.lp_state, &mut v.bp_state, freq, sr)
                }
                SynthSound::Op1Voltage => {
                    let saw = blep_saw(pa, inc_a);
                    let sq = blep_pulse(pb, 0.35, inc_b) * 0.8;
                    let raw_v = fast_tanh((saw * 0.58 + sq * 0.48) * (1.1 + reso * 0.7)) * 0.52;
                    svf_lowpass(raw_v, mod_cutoff, reso, &mut v.lp_state, &mut v.bp_state, freq, sr)
                }
                SynthSound::Minimoog => {
                    let wave_a = match self.osc_wave {
                        SynthWave::Mix => blep_saw(pa, inc_a) * 0.65 + blep_pulse(pa, (0.5 + pwm_mod).clamp(0.1, 0.9), inc_a) * 0.42,
                        SynthWave::Saw => blep_saw(pa, inc_a),
                        SynthWave::Pulse => blep_pulse(pa, (0.45 + pwm_mod).clamp(0.08, 0.92), inc_a) * 0.85,
                        SynthWave::Tri => 1.0 - 4.0 * (pa - 0.5).abs(),
                    };
                    let wave_b = match self.osc_wave {
                        SynthWave::Tri => 1.0 - 4.0 * (pb - 0.5).abs(),
                        SynthWave::Pulse => blep_pulse(pb, 0.5, inc_b) * 0.80,
                        _ => blep_saw(pb, inc_b),
                    };
                    let sq_sub = blep_pulse(pc, 0.5, inc_c) * 0.70;
                    let n_mix = noise_sample * self.noise_level * 0.34;
                    let raw_m = (wave_a * 0.42 + wave_b * 0.42 + sq_sub * sub_lvl * 0.44 + n_mix) * 0.56;
                    let mut filt = svf_lowpass(raw_m, mod_cutoff, reso, &mut v.lp_state, &mut v.bp_state, freq, sr);
                    if self.filter_24db {
                        filt = svf_lowpass(filt, mod_cutoff, reso * 0.45, &mut v.lp2_state, &mut v.bp2_state, freq, sr);
                    }
                    fast_tanh(filt * (0.85 + self.drive.clamp(0.0, 1.0) * 1.15)) * 0.68
                }
                SynthSound::Juno106 => {
                    let saw_a = blep_saw(pa, inc_a);
                    let saw_b = blep_saw(pb, inc_b);
                    let pwm_w = (0.5 + pwm_mod).clamp(0.08, 0.92);
                    let pulse = blep_pulse(pa, pwm_w, inc_a) * 0.75;
                    let sub = blep_pulse(pc, 0.5, inc_c) * 0.52;
                    let n_mix = noise_sample * self.noise_level * 0.30;
                    let raw_j = match self.osc_wave {
                        SynthWave::Saw => (saw_a * 0.5 + saw_b * 0.5 + sub * sub_lvl * 0.36 + n_mix) * 0.60,
                        SynthWave::Pulse => (pulse * 0.74 + sub * sub_lvl * 0.40 + n_mix) * 0.60,
                        SynthWave::Tri => ((1.0 - 4.0 * (pa - 0.5).abs()) * 0.6 + saw_b * 0.3 + sub * sub_lvl * 0.36 + n_mix) * 0.60,
                        SynthWave::Mix => (saw_a * 0.34 + saw_b * 0.34 + pulse * 0.24 + sub * sub_lvl * 0.36 + n_mix) * 0.60,
                    };
                    let mut filt = svf_lowpass(raw_j, mod_cutoff, reso, &mut v.lp_state, &mut v.bp_state, freq, sr);
                    if self.filter_24db {
                        filt = svf_lowpass(filt, mod_cutoff, reso * 0.40, &mut v.lp2_state, &mut v.bp2_state, freq, sr);
                    }
                    fast_tanh(filt * (0.88 + self.drive * 0.55)) * 0.85
                }
                SynthSound::Prophet5 => {
                    let saw_a = blep_saw(pa, inc_a);
                    let saw_b = blep_saw(pb, inc_b);
                    let tri = 1.0 - 4.0 * (pc - 0.5).abs();
                    let brass_env = (-v.time_sec * 7.5).exp() * 0.24;
                    let n_mix = noise_sample * self.noise_level * 0.30;
                    let raw_pr = (saw_a * 0.42 + saw_b * 0.42 + tri * 0.22 + n_mix) * 0.56;
                    let c = (mod_cutoff + brass_env).clamp(0.02, 0.85);
                    let mut filt = svf_lowpass(raw_pr, c, reso, &mut v.lp_state, &mut v.bp_state, freq, sr);
                    if self.filter_24db {
                        filt = svf_lowpass(filt, c, reso * 0.40, &mut v.lp2_state, &mut v.bp2_state, freq, sr);
                    }
                    filt
                }
                SynthSound::ObXa => {
                    let s1 = blep_saw(pa, inc_a);
                    let s2 = blep_saw(pb, inc_b);
                    let s3 = blep_saw(pb + 0.27, inc_b);
                    let sub = blep_saw(pc, inc_c);
                    let n_mix = noise_sample * self.noise_level * 0.35;
                    let raw_ob = (s1 + s2 + s3 + sub * 0.45 + n_mix) * 0.26;
                    let mut filt = svf_lowpass(raw_ob, mod_cutoff, reso * 0.85, &mut v.lp_state, &mut v.bp_state, freq, sr);
                    if self.filter_24db {
                        filt = svf_lowpass(filt, mod_cutoff, reso * 0.38, &mut v.lp2_state, &mut v.bp2_state, freq, sr);
                    }
                    filt
                }
                SynthSound::Dx7Ep => {
                    let fm_env = (-v.time_sec * 12.0).exp();
                    let aa14 = nyquist_gain(freq, 14.0, sample_rate);
                    let idx_14 = (0.32 + color * 0.90) * fm_env * aa14;
                    let idx_1 = 0.25 + color * 0.42;
                    let tine = (pa * TAU + idx_14 * (pa * 14.0 * TAU).sin()).sin();
                    let body = (pb * TAU + idx_1 * (pb * TAU).sin()).sin();
                    (tine * 0.44 + body * 0.52) * 0.58
                }
                SynthSound::Tb303Acid => {
                    let saw = blep_saw(pa, inc_a);
                    let sq = blep_pulse(pa, 0.5, inc_a) * 0.85;
                    let n_mix = noise_sample * self.noise_level * 0.28;
                    let raw_303 = (saw * 0.65 + sq * 0.35 + n_mix) * 0.58;
                    let acid_env = (-v.time_sec * (7.0 + (1.0 - color) * 10.0)).exp() * 0.40;
                    let c = (mod_cutoff * 0.65 + acid_env).clamp(0.02, 0.85);
                    let r = (reso * 0.82 + 0.18).clamp(0.0, 0.86);
                    let mut filt = svf_lowpass(raw_303, c, r, &mut v.lp_state, &mut v.bp_state, freq, sr);
                    if self.filter_24db {
                        filt = svf_lowpass(filt, c, r * 0.42, &mut v.lp2_state, &mut v.bp2_state, freq, sr);
                    }
                    fast_tanh(filt * (1.2 + self.drive.clamp(0.0, 1.0) * 1.1)) * 0.66
                }
                SynthSound::CaritaTropical => {
                    let perc = (-v.time_sec * 28.0).exp();
                    let pv = (pa + lfo_sin * (0.002 + detune * 0.004)).rem_euclid(1.0);
                    let aa3 = nyquist_gain(freq, 3.0, sample_rate);
                    let aa2 = nyquist_gain(freq, 2.0, sample_rate);
                    let aa4 = nyquist_gain(freq, 4.0, sample_rate);
                    let chime = (pv * 3.0 * TAU).sin() * perc * 0.40 * aa3;
                    let body = (pv * TAU).sin() * 0.46
                        + (pv * 2.0 * TAU).sin() * (0.26 + color * 0.18) * aa2
                        + (pb * 4.0 * TAU).sin() * (0.10 + color * 0.12) * aa4;
                    let filt = svf_lowpass(body + chime, (0.16 + color * 0.56).clamp(0.08, 0.88), 0.14, &mut v.lp_state, &mut v.bp_state, freq, sr);
                    fast_tanh(filt * 1.05) * 0.70
                }
                SynthSound::TecnocumbiaPluck => {
                    let pluck_env = (-v.time_sec * 12.0).exp();
                    let aa2 = nyquist_gain(freq, 2.0, sample_rate);
                    let fm = (pa * TAU + (pa * 2.0 * TAU).sin() * (0.35 + pluck_env * 1.0) * aa2).sin();
                    let pw = blep_pulse(pb, 0.28, inc_b) * 0.70;
                    let raw_tp = (fm * 0.62 + pw * 0.38) * (0.20 + 0.80 * pluck_env) * 0.64;
                    svf_lowpass(raw_tp, (0.12 + color * 0.38 + pluck_env * 0.42).clamp(0.06, 0.85), 0.28, &mut v.lp_state, &mut v.bp_state, freq, sr)
                }
                SynthSound::VilleraKeytar => {
                    let pv_a = (pa + lfo_sin * (0.002 + detune * 0.006)).rem_euclid(1.0);
                    let pv_b = (pb + lfo_sin * (0.002 + detune * 0.006)).rem_euclid(1.0);
                    let sq = blep_pulse(pv_a, 0.36, inc_a) * 0.80;
                    let saw = blep_saw(pv_b, inc_b);
                    let sub = (pc * TAU).sin() * 0.22;
                    let punch = (-v.time_sec * 16.0).exp() * 0.30;
                    let raw_vk = (sq * 0.48 + saw * 0.44 + sub) * 0.60;
                    let filt = svf_lowpass(raw_vk, (0.18 + color * 0.52 + punch).clamp(0.06, 0.85), 0.30, &mut v.lp_state, &mut v.bp_state, freq, sr);
                    fast_tanh(filt * 1.15) * 0.70
                }
                SynthSound::D50Fantasia => {
                    let bell_env = (-v.time_sec * 6.5).exp();
                    let aa8 = nyquist_gain(freq, 8.0, sample_rate);
                    let bell = (pa * TAU + 1.3 * bell_env * aa8 * (pa * 8.0 * TAU).sin()).sin() * bell_env * 0.48;
                    let pad = blep_saw(pb, inc_b) * 0.24 + (1.0 - 4.0 * (pa - 0.5).abs()) * 0.28;
                    let pad_lp = svf_lowpass(pad, (0.10 + color * 0.36).clamp(0.04, 0.65), 0.18, &mut v.lp_state, &mut v.bp_state, freq, sr);
                    (bell + pad_lp * 0.62) * 0.68
                }
                SynthSound::M1OrganBass => {
                    let perc = (-v.time_sec * 36.0).exp();
                    let click = (pa * 3.0 * TAU).sin() * perc * 0.38 * nyquist_gain(freq, 3.0, sample_rate);
                    let o8 = (pa * TAU).sin() * 0.46;
                    let o4 = (pa * 2.0 * TAU).sin() * (0.26 + color * 0.20) * nyquist_gain(freq, 2.0, sample_rate);
                    let o_sub = (pc * TAU).sin() * 0.28;
                    fast_tanh((o8 + o4 + o_sub + click) * 0.78) * 0.60
                }
                SynthSound::CumbiaSynthBrass => {
                    let brass_env = (-v.time_sec * 8.5).exp();
                    let scoop = -0.022 * (-v.time_sec * 42.0).exp();
                    let s1 = blep_saw(pa + scoop, inc_a);
                    let s2 = blep_saw(pb + scoop, inc_b);
                    let sub = blep_saw(pc, inc_c);
                    let raw_cb = (s1 * 0.42 + s2 * 0.42 + sub * 0.22) * 0.58;
                    let filt = svf_lowpass(raw_cb, (0.12 + color * 0.40 + brass_env * 0.42).clamp(0.04, 0.85), 0.26, &mut v.lp_state, &mut v.bp_state, freq, sr);
                    fast_tanh(filt * 1.12) * 0.68
                }
                SynthSound::HonkyTonk => {
                    let hammer = (-v.time_sec * 42.0).exp();
                    let bright = (-v.time_sec * 2.2).exp();
                    let str_a = blep_saw(pa, inc_a) - 0.48 * blep_saw(pa + 0.11, inc_a);
                    let str_b = blep_saw(pb, inc_b) - 0.48 * blep_saw(pb + 0.11, inc_b);
                    let tack = (((v.time_sec * freq * 4.02).rem_euclid(1.0) * TAU).sin()) * 0.22 * hammer * nyquist_gain(freq, 4.0, sr);
                    let raw = (str_a * 0.34 + str_b * 0.34 + (pa * TAU).sin() * 0.24 + (pb * TAU).sin() * 0.24 + tack) * 0.62;
                    let cutoff = (0.12 + color * 0.34 + bright * 0.24 + hammer * 0.24).clamp(0.06, 0.88);
                    let filt = svf_lowpass(raw, cutoff, 0.18, &mut v.lp_state, &mut v.bp_state, freq, sr);
                    fast_tanh(filt * 1.12) * 0.82
                }
                SynthSound::Harpsichord => {
                    let pluck = (-v.time_sec * 11.0).exp();
                    let s1 = blep_saw(pa, inc_a);
                    let s2 = blep_saw(pa * 2.0, inc_a * 2.0) * nyquist_gain(freq, 2.0, sr);
                    let raw = s1 * 0.58 + s2 * 0.36;
                    let filt = svf_lowpass(raw, (0.20 + color * 0.48 + pluck * 0.30).clamp(0.08, 0.90), 0.18, &mut v.lp_state, &mut v.bp_state, freq, sr);
                    filt * 0.68
                }
                SynthSound::Celesta => {
                    let chime = (-v.time_sec * 9.0).exp();
                    let aa2 = nyquist_gain(freq, 2.0, sr);
                    let fm = (pa * TAU + (pa * 2.0 * TAU).sin() * (0.45 + chime * 0.65) * aa2).sin();
                    let bell = (pa * TAU).sin() * 0.62 + (pb * 2.0 * TAU).sin() * 0.28 * aa2 + fm * 0.25;
                    svf_lowpass(bell, (0.22 + color * 0.62).clamp(0.08, 0.90), 0.10, &mut v.lp_state, &mut v.bp_state, freq, sr) * 0.78
                }
                SynthSound::ToyPiano => {
                    let ping = (-v.time_sec * 18.0).exp();
                    let fund = (pa * TAU).sin() * 0.55;
                    let tine = ((v.time_sec * freq * 2.76).rem_euclid(1.0) * TAU).sin() * (0.38 * ping + 0.10) * nyquist_gain(freq, 2.8, sr);
                    let hi = ((v.time_sec * freq * 5.40).rem_euclid(1.0) * TAU).sin() * (0.22 * ping) * nyquist_gain(freq, 5.4, sr);
                    fast_tanh((fund + tine + hi) * (1.0 + color * 0.4)) * 0.72
                }
                SynthSound::PreparedPiano => {
                    let thump = (-v.time_sec * 22.0).exp();
                    let body = (pc * TAU).sin() * 0.55 * thump + (pa * TAU).sin() * 0.40;
                    let bolt = ((v.time_sec * freq * 3.17).rem_euclid(1.0) * TAU).sin() * 0.32 * (-v.time_sec * 8.0).exp() * nyquist_gain(freq, 3.2, sr);
                    let filt = svf_lowpass(body + bolt, (0.12 + color * 0.44 + thump * 0.26).clamp(0.04, 0.80), 0.28, &mut v.lp_state, &mut v.bp_state, freq, sr);
                    fast_tanh(filt * 1.2) * 0.76
                }
                SynthSound::PipeOrgan => {
                    let p16 = (pc * TAU).sin() * 0.36;
                    let p8 = (pa * TAU).sin() * 0.40 + (pb * TAU).sin() * 0.22;
                    let p4 = (pa * 2.0 * TAU).sin() * 0.24 * nyquist_gain(freq, 2.0, sample_rate);
                    let p2 = (pa * 4.0 * TAU).sin() * (0.12 + color * 0.18) * nyquist_gain(freq, 4.0, sample_rate);
                    let reed = blep_saw(pa, inc_a) * (0.10 + color * 0.16);
                    let filt = svf_lowpass(p16 + p8 + p4 + p2 + reed, (0.16 + color * 0.58).clamp(0.06, 0.86), 0.12, &mut v.lp_state, &mut v.bp_state, freq, sr);
                    fast_tanh(filt * 1.0) * 0.70
                }
                SynthSound::Farfisa => {
                    let vib_pa = (pa + lfo_sin * 0.008).rem_euclid(1.0);
                    let p1 = blep_pulse(vib_pa, 0.28, inc_a) * 0.75;
                    let p2 = blep_pulse(vib_pa * 2.0, 0.35, inc_a * 2.0) * 0.45 * nyquist_gain(freq, 2.0, sample_rate);
                    let raw = p1 * 0.52 + p2 * 0.34;
                    let filt = svf_lowpass(raw, (0.20 + color * 0.56).clamp(0.08, 0.86), 0.28, &mut v.lp_state, &mut v.bp_state, freq, sr);
                    fast_tanh(filt * 1.05) * 0.62
                }
                SynthSound::ReggaeBubble => {
                    let snap = (-v.time_sec * 18.0).exp();
                    let d8 = (pa * TAU).sin() * 0.52;
                    let d4 = (pa * 2.0 * TAU).sin() * 0.32 * nyquist_gain(freq, 2.0, sample_rate);
                    let perc = (pa * 3.0 * TAU).sin() * 0.40 * snap * nyquist_gain(freq, 3.0, sample_rate);
                    fast_tanh((d8 + d4 + perc) * 1.0) * 0.68
                }
                SynthSound::WurlitzerCrunch => {
                    let bark = (-v.time_sec * 14.0).exp();
                    let aa2 = nyquist_gain(freq, 2.0, sample_rate);
                    let aa3 = nyquist_gain(freq, 3.0, sample_rate);
                    let fund = (pa * TAU).sin() * 0.60;
                    let reed = (pa * 2.0 * TAU).sin() * (0.22 + bark * 0.25) * aa2 + (pa * 3.0 * TAU).sin() * (0.16 * bark) * aa3;
                    let raw = fast_tanh((fund + reed) * (1.5 + color * 1.1));
                    svf_lowpass(raw, (0.18 + color * 0.54).clamp(0.06, 0.84), 0.18, &mut v.lp_state, &mut v.bp_state, freq, sr) * 0.70
                }
                SynthSound::PanFlute => {
                    let breath_env = (-v.time_sec * 16.0).exp();
                    let vib = lfo_sin * 0.005;
                    let pf = (pa + vib).rem_euclid(1.0);
                    let flute = (pf * TAU).sin() * 0.70 + (pf * 3.0 * TAU).sin() * 0.14 * nyquist_gain(freq, 3.0, sample_rate);
                    let raw = flute + noise_sample * (0.03 + breath_env * 0.14);
                    svf_lowpass(raw, (0.16 + color * 0.48).clamp(0.06, 0.80), 0.15, &mut v.lp_state, &mut v.bp_state, freq, sr) * 0.74
                }
                SynthSound::TropiMarimba => {
                    let mallet = (-v.time_sec * 24.0).exp();
                    let fund = (pa * TAU).sin() * 0.74;
                    let wood = (pa * 4.0 * TAU).sin() * (0.32 * mallet) * nyquist_gain(freq, 4.0, sample_rate);
                    let oct = (pa * 2.0 * TAU).sin() * (0.14 * (-v.time_sec * 10.0).exp()) * nyquist_gain(freq, 2.0, sample_rate);
                    fast_tanh((fund + wood + oct) * 1.0) * 0.76
                }
                SynthSound::SonideroSqLead => {
                    let env_f = (-v.time_sec * 9.0).exp() * 0.25;
                    let sq1 = blep_pulse(pa + lfo_sin * 0.004, 0.35, inc_a) * 0.80;
                    let sq2 = blep_pulse(pb, 0.50, inc_b) * 0.48;
                    let raw = (sq1 * 0.56 + sq2 * 0.40) * 0.66;
                    let filt = svf_lowpass(raw, (0.16 + color * 0.48 + env_f).clamp(0.06, 0.82), 0.28, &mut v.lp_state, &mut v.bp_state, freq, sr);
                    fast_tanh(filt * 1.08) * 0.68
                }
                SynthSound::CumbiaAccordionReed => {
                    let s1 = blep_saw(pa, inc_a) * 0.34 + (pa * TAU).sin() * 0.34;
                    let s2 = blep_saw(pb, inc_b) * 0.34 + (pb * TAU).sin() * 0.34;
                    let raw = (s1 + s2) * 0.56;
                    let filt = svf_lowpass(raw, (0.14 + color * 0.42).clamp(0.05, 0.76), 0.16, &mut v.lp_state, &mut v.bp_state, freq, sr);
                    fast_tanh(filt * 1.02) * 0.70
                }
                SynthSound::Bass808 => {
                    // Authentic 808 sub: punchy pitch drop + pure sub + warm harmonic saturation
                    let pitch_drop = (-v.time_sec * 42.0).exp();
                    let click_env = (-v.time_sec * 160.0).exp();
                    let p808 = (pa + pitch_drop * 0.52).rem_euclid(1.0);
                    let sub_sin = (p808 * TAU).sin();
                    let harm2 = (p808 * 2.0 * TAU).sin() * (0.08 + color * 0.24) * nyquist_gain(freq, 2.0, sr);
                    let harm3 = (p808 * 3.0 * TAU).sin() * (0.04 + self.drive * 0.20) * nyquist_gain(freq, 3.0, sr);
                    let punch = (p808 * 4.0 * TAU).sin() * click_env * 0.22;
                    let driven = fast_tanh((sub_sin * 0.88 + harm2 + harm3 + punch) * (1.05 + self.drive * 2.1));
                    let lp = svf_lowpass(driven, (0.14 + color * 0.44 + pitch_drop * 0.18).clamp(0.06, 0.80), 0.14, &mut v.lp_state, &mut v.bp_state, freq, sr);
                    (sub_sin * 0.32 + lp * 0.78) * 0.92
                }
                SynthSound::BassReese => {
                    // Thick detuned dual-saw Reese with phasing movement + solid mono sub
                    let s1 = blep_saw(pa, inc_a);
                    let s2 = blep_saw(pb, inc_b);
                    let s3 = blep_saw((pb + 0.33).rem_euclid(1.0), inc_b * 0.996);
                    let sub = (pc * TAU).sin() * (0.38 + sub_lvl * 0.32);
                    let raw = (s1 * 0.36 + s2 * 0.36 + s3 * 0.24) * 0.62;
                    let cut = (0.08 + color * 0.34 + mod_amt * 0.16 * (0.5 + 0.5 * lfo_sin)).clamp(0.04, 0.76);
                    let mut filt = svf_lowpass(raw, cut, (0.24 + reso * 0.52).clamp(0.1, 0.82), &mut v.lp_state, &mut v.bp_state, freq, sr);
                    filt = svf_lowpass(filt, cut, reso * 0.35, &mut v.lp2_state, &mut v.bp2_state, freq, sr);
                    fast_tanh((filt * 1.15 + sub * 0.55) * (1.0 + self.drive * 1.4)) * 0.82
                }
                SynthSound::BassFm => {
                    // Iconic DX7 LatelyBass / House Donk: snappy 2:1 + 3:1 FM attack + solid sub body
                    let fm_env = (-v.time_sec * (10.0 + (1.0 - color) * 8.0)).exp();
                    let snap = (-v.time_sec * 38.0).exp();
                    let aa2 = nyquist_gain(freq, 2.0, sr);
                    let aa3 = nyquist_gain(freq, 3.0, sr);
                    let idx2 = (0.35 + color * 1.55) * (0.20 + 0.80 * fm_env) * aa2;
                    let idx3 = (0.15 + self.filter_env_amt * 1.1) * snap * aa3;
                    let mod_sig = (pa * 2.0 * TAU).sin() * idx2 + (pa * 3.0 * TAU).sin() * idx3;
                    let car = (pa * TAU + mod_sig).sin();
                    let sub = (pc * TAU).sin() * (0.28 + sub_lvl * 0.24);
                    let raw = car * 0.72 + sub * 0.42;
                    let filt = svf_lowpass(raw, (0.18 + color * 0.50 + fm_env * 0.28).clamp(0.08, 0.88), 0.18, &mut v.lp_state, &mut v.bp_state, freq, sr);
                    fast_tanh(filt * (1.05 + self.drive * 0.8)) * 0.84
                }
                SynthSound::BassPrecision => {
                    // Electric P-Bass / Jazz / Picked Bass: warm fundamental + wood-string harmonics + finger/pick attack
                    let pluck = (-v.time_sec * (7.0 + color * 6.0)).exp();
                    let attack_snap = (-v.time_sec * 65.0).exp();
                    let aa2 = nyquist_gain(freq, 2.0, sr);
                    let aa3 = nyquist_gain(freq, 3.0, sr);
                    let aa4 = nyquist_gain(freq, 4.0, sr);
                    let fund = (pa * TAU).sin() * 0.62;
                    let h2 = (pa * 2.0 * TAU).sin() * (0.28 + 0.16 * pluck) * aa2;
                    let h3 = (pa * 3.0 * TAU).sin() * (0.10 + color * 0.22 * pluck) * aa3;
                    let h4 = (pb * 4.0 * TAU).sin() * (color * 0.16 * pluck) * aa4;
                    let pick_click = (blep_saw(pa, inc_a) * 0.28 + noise_sample * 0.18) * attack_snap * (0.25 + color * 0.75);
                    let body = fund + h2 + h3 + h4 + pick_click;
                    let cut = (0.10 + color * 0.36 + pluck * (0.18 + self.filter_env_amt * 0.32)).clamp(0.05, 0.86);
                    let filt = svf_lowpass(body * 0.78, cut, 0.22, &mut v.lp_state, &mut v.bp_state, freq, sr);
                    fast_tanh(filt * (1.12 + self.drive * 0.9)) * 0.88
                }
                SynthSound::BassSlap => {
                    // Funk Slap & Pop Bass: percussive thumb thump + bright harmonic pop + tight scoop
                    let thumb = (-v.time_sec * 48.0).exp();
                    let pop = (-v.time_sec * 14.0).exp();
                    let aa2 = nyquist_gain(freq, 2.0, sr);
                    let aa3 = nyquist_gain(freq, 3.0, sr);
                    let aa5 = nyquist_gain(freq, 5.0, sr);
                    let fund = (pa * TAU).sin() * 0.56 + (pc * TAU).sin() * 0.24 * sub_lvl;
                    let slap_harm = (pa * 2.0 * TAU).sin() * (0.24 + 0.26 * pop) * aa2
                        + (pa * 3.0 * TAU).sin() * (0.20 * pop) * aa3
                        + (pa * 5.0 * TAU).sin() * (0.24 * thumb * color) * aa5;
                    let clack = (blep_pulse(pa, 0.22, inc_a) * 0.34 + noise_sample * 0.26) * thumb;
                    let raw = (fund + slap_harm + clack) * 0.72;
                    let cut = (0.14 + color * 0.42 + pop * 0.34 + thumb * 0.22).clamp(0.08, 0.92);
                    let filt = svf_lowpass(raw, cut, (0.26 + reso * 0.36).clamp(0.12, 0.78), &mut v.lp_state, &mut v.bp_state, freq, sr);
                    fast_tanh(filt * (1.18 + self.drive * 0.85)) * 0.86
                }
                SynthSound::BassUpright => {
                    // Acoustic Upright / Contrabass: woody body bloom, soft finger thump, natural decay
                    let wood_decay = (-v.time_sec * 3.4).exp();
                    let finger = (-v.time_sec * 32.0).exp();
                    let bloom = 1.0 - (-v.time_sec * 55.0).exp();
                    let aa2 = nyquist_gain(freq, 2.0, sr);
                    let aa3 = nyquist_gain(freq, 3.0, sr);
                    let fund = (pa * TAU).sin() * 0.68 + (pb * TAU).sin() * 0.16;
                    let wood = (pa * 2.0 * TAU).sin() * (0.22 * wood_decay + 0.06) * aa2
                        + (pa * 3.0 * TAU).sin() * (0.12 * finger) * aa3;
                    let thump = (pc * TAU).sin() * 0.22 * finger + noise_sample * 0.05 * finger;
                    let raw = (fund + wood + thump) * bloom * (0.35 + 0.65 * wood_decay);
                    let filt = svf_lowpass(raw, (0.10 + color * 0.26 + finger * 0.16).clamp(0.05, 0.62), 0.18, &mut v.lp_state, &mut v.bp_state, freq, sr);
                    fast_tanh(filt * 1.08) * 0.94
                }
                SynthSound::BassMoogSub => {
                    // Massive Moog Sub Phatty / Funk Rubber: saw + square sub + snappy 24dB ladder filter envelope
                    let snap = (-v.time_sec * (9.0 + (1.0 - color) * 8.0)).exp();
                    let osc1 = match self.osc_wave {
                        SynthWave::Pulse => blep_pulse(pa, 0.42, inc_a),
                        _ => blep_saw(pa, inc_a),
                    };
                    let osc2 = blep_saw(pb, inc_b);
                    let sub = blep_pulse(pc, 0.5, inc_c) * (0.45 + sub_lvl * 0.40);
                    let raw = (osc1 * 0.44 + osc2 * 0.36 + sub) * 0.56;
                    let cut = (0.07 + color * 0.28 + snap * (0.26 + self.filter_env_amt * 0.42)).clamp(0.04, 0.86);
                    let mut filt = svf_lowpass(raw, cut, (0.22 + reso * 0.58).clamp(0.10, 0.84), &mut v.lp_state, &mut v.bp_state, freq, sr);
                    filt = svf_lowpass(filt, cut, reso * 0.40, &mut v.lp2_state, &mut v.bp2_state, freq, sr);
                    fast_tanh(filt * (1.15 + self.drive * 1.25)) * 0.86
                }
                SynthSound::BassWobble => {
                    // Dubstep / Future Bass LFO Wobble: resonant sweeping lowpass + aggressive harmonic grit
                    let s1 = blep_saw(pa, inc_a);
                    let s2 = blep_pulse(pb, 0.32, inc_b);
                    let sub = (pc * TAU).sin() * (0.42 + sub_lvl * 0.30);
                    let lfo_wob = 0.5 + 0.5 * lfo_sin;
                    let cut = (0.06 + color * 0.20 + lfo_wob * (0.24 + mod_amt * 0.46)).clamp(0.04, 0.88);
                    let raw = fast_tanh((s1 * 0.50 + s2 * 0.42) * (1.2 + self.drive * 1.8)) * 0.62;
                    let mut filt = svf_lowpass(raw, cut, (0.42 + reso * 0.44).clamp(0.20, 0.86), &mut v.lp_state, &mut v.bp_state, freq, sr);
                    filt = svf_lowpass(filt, cut, reso * 0.35, &mut v.lp2_state, &mut v.bp2_state, freq, sr);
                    fast_tanh((filt * 1.1 + sub * 0.60) * 1.15) * 0.84
                }
                SynthSound::Omnichord
                | SynthSound::OmniOrgan
                | SynthSound::OmniCelesta
                | SynthSound::OmniMarimba
                | SynthSound::OmniBrass
                | SynthSound::OmniChiptune
                | SynthSound::OmniSpacePad => {
                    // Playable polyphonic Omnichord voices for Piano Roll & MIDI keyboards
                    let s1 = (pa * TAU).sin() * 0.58 + (pa * TAU * 2.0).sin() * 0.24 + (pb * TAU * 3.0).sin() * 0.10;
                    let chime = (pa * TAU * 4.0).sin() * (0.14 * color);
                    let raw = (s1 + chime) * 0.72;
                    svf_lowpass(raw, (0.28 + color * 0.52).clamp(0.10, 0.88), 0.14, &mut v.lp_state, &mut v.bp_state, freq, sr)
                }
            };

            v.last_sample = sample;
            mix += sample * v.env;
        }

        // Smooth voice-stealing de-click decay (~4ms)
        self.declick_dc = flush_denormal(self.declick_dc * (1.0 - 0.006 * sr_scale));
        mix += self.declick_dc;

        // Smooth headroom so adding/releasing voices never pumps or clicks
        let target_hr = 1.0 / (1.0 + (active_voices.saturating_sub(1) as f32) * 0.24);
        self.smooth_headroom = flush_denormal(self.smooth_headroom + (target_hr - self.smooth_headroom) * smooth_c);
        let mut out = mix * self.smooth_headroom * self.smooth_vol * 0.95;

        // Signature BBD Chorus for Juno-106
        if self.sound == SynthSound::Juno106 {
            let len = self.chorus_buf.len();
            self.chorus_buf[self.chorus_idx] = out;
            self.chorus_lfo = (self.chorus_lfo + 0.55 * dt).rem_euclid(1.0);
            let mod_s = (0.0045 + 0.0022 * (self.chorus_lfo * TAU).sin()) * sr;
            let read_pos = (self.chorus_idx as f32 - mod_s).rem_euclid(len as f32);
            let i0 = read_pos as usize % len;
            let i1 = (i0 + 1) % len;
            let frac = read_pos - read_pos.floor();
            let wet = self.chorus_buf[i0] + (self.chorus_buf[i1] - self.chorus_buf[i0]) * frac;
            self.chorus_idx = (self.chorus_idx + 1) % len;
            out = out * 0.68 + wet * 0.42;
        }

        fast_tanh(out * 0.85) * 1.10
    }

    #[inline(always)]
    pub fn process(&mut self, sample_rate: f32) -> f32 {
        if self.engine == SynthEngine::Omnichord {
            let has_poly = self.voices.iter().any(|v| v.active && (v.key_down || v.sustained || v.env > 1e-4));
            let omni = self.process_omnichord(sample_rate);
            if has_poly {
                omni + self.process_poly(sample_rate)
            } else {
                omni
            }
        } else {
            self.process_poly(sample_rate)
        }
    }
}
