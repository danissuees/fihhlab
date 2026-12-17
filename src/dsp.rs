use crate::presets::{AmpModel, CabModel, PedalSlot};
use crate::types::{flush_denormal, TrackFxSettings};
use std::f32::consts::{PI, TAU};

/// Fast rational 1-pole filter coefficient: avoids per-sample `exp()` transcendentals in hot DSP loops.
#[inline(always)]
fn one_pole_alpha(hz: f32, sr: f32) -> f32 {
    let x = TAU * hz / sr;
    x / (1.0 + x)
}

#[inline(always)]
fn one_pole_time_alpha(sec: f32, sr: f32) -> f32 {
    let x = 1.0 / (sec * sr).max(1.0);
    x / (1.0 + x)
}

#[inline(always)]
pub fn fast_tanh(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    if x >= 3.0 {
        1.0
    } else if x <= -3.0 {
        -1.0
    } else {
        let x2 = x * x;
        x * (27.0 + x2) / (27.0 + 9.0 * x2)
    }
}

pub struct TrackChannelDsp {
    pub settings: TrackFxSettings,
    amp_hp_state: f32,
    amp_hp_prev: f32,
    amp_stage_lp: f32,
    amp_lp1: f32,
    amp_lp2: f32,
    amp_tone_lp: f32,
    amp_tone_mid: f32,
    cab_lp1: f32,
    cab_lp2: f32,
    cab_hp: f32,
    cab_hp_prev: f32,
    chip_pre_lp: f32,
    chip_post_lp: f32,
    chip_hold: f32,
    chip_phase: f32,
    chorus_buf: Vec<f32>,
    chorus_write_idx: usize,
    chorus_lfo_phase: f32,
    delay_buf: Vec<f32>,
    delay_write_idx: usize,
    delay_lp_state: f32,
    comb_bufs: [Vec<f32>; 4],
    comb_idx: [usize; 4],
    comb_lp: [f32; 4],
    allpass_bufs: [Vec<f32>; 2],
    allpass_idx: [usize; 2],
    eq_low_lp: f32,
    eq_mid_lp: f32,
    eq_mid_hp_lp: f32,
    eq_high_lp: f32,
    cached_eq_low_db: f32,
    cached_eq_mid_db: f32,
    cached_eq_high_db: f32,
    cached_eq_low_gain: f32,
    cached_eq_mid_gain: f32,
    cached_eq_high_gain: f32,
    // Dedicated Amp Pedalboard DSP state (completely separate from Rack FX)
    pb_pitch_buf: Vec<f32>,
    pb_pitch_write: usize,
    pb_pitch_phase: f32,
    pb_pitch_head_d: [f32; 2],
    pb_pitch_ratio_slew: f32,
    pb_pitch_lp: f32,
    pb_pitch_lp2: f32,
    pb_pitch_body_lp: f32,
    pb_pitch_dc: f32,
    pb_pitch_dc_prev: f32,
    pb_comp_env: f32,
    pb_od_hp: f32,
    pb_od_hp_prev: f32,
    pb_od_lp: f32,
    pb_klon_lp: f32,
    pb_rat_hp: f32,
    pb_rat_hp_prev: f32,
    pb_rat_lp: f32,
    pb_dist_hp: f32,
    pb_dist_hp_prev: f32,
    pb_dist_lp: f32,
    pb_fuzz_hp: f32,
    pb_fuzz_hp_prev: f32,
    pb_fuzz_lp: f32,
    pb_ff_lp: f32,
    pb_phaser_ap: [f32; 4],
    pb_phaser_lfo: f32,
    pb_flanger_buf: Vec<f32>,
    pb_flanger_idx: usize,
    pb_flanger_lfo: f32,
    pb_flanger_fb: f32,
    pb_chorus_buf: Vec<f32>,
    pb_chorus_idx: usize,
    pb_chorus_lfo: f32,
    pb_trem_lfo: f32,
    pb_delay_buf: Vec<f32>,
    pb_delay_idx: usize,
    pb_delay_lp: f32,
    pb_surfy_hp: f32,
    pb_surfy_hp_prev: f32,
    pb_surfy_springs: [Vec<f32>; 3],
    pb_surfy_idx: [usize; 3],
    pb_surfy_lp: [f32; 3],
    pb_surfy_ap: [f32; 4],
    pb_rev_hp: f32,
    pb_rev_hp_prev: f32,
    pb_rev_combs: [Vec<f32>; 4],
    pb_rev_idx: [usize; 4],
    pb_rev_lp: [f32; 4],
    pb_rev_ap: Vec<f32>,
    pb_rev_ap_idx: usize,
}

impl TrackChannelDsp {
    pub fn new(sr: usize) -> Self {
        let base_combs = [0.0253, 0.0311, 0.0373, 0.0437];
        let comb_bufs = base_combs.map(|t| vec![0.0; ((sr as f32 * t * 2.0) as usize).max(1)]);
        let allpass_bufs = [
            vec![0.0; ((sr as f32 * 0.0051) as usize).max(1)],
            vec![0.0; ((sr as f32 * 0.0017) as usize).max(1)],
        ];

        let pb_combs = [0.0231, 0.0297, 0.0361, 0.0419];
        let pb_rev_combs = pb_combs.map(|t| vec![0.0; ((sr as f32 * t * 1.6) as usize).max(1)]);
        let pb_rev_ap = vec![0.0; ((sr as f32 * 0.0047) as usize).max(1)];
        let surfy_times = [0.0337, 0.0413, 0.0491];
        let pb_surfy_springs = surfy_times.map(|t| vec![0.0; ((sr as f32 * t) as usize).max(1)]);

        Self {
            settings: TrackFxSettings::default(),
            amp_hp_state: 0.0,
            amp_hp_prev: 0.0,
            amp_stage_lp: 0.0,
            amp_lp1: 0.0,
            amp_lp2: 0.0,
            amp_tone_lp: 0.0,
            amp_tone_mid: 0.0,
            cab_lp1: 0.0,
            cab_lp2: 0.0,
            cab_hp: 0.0,
            cab_hp_prev: 0.0,
            chip_pre_lp: 0.0,
            chip_post_lp: 0.0,
            chip_hold: 0.0,
            chip_phase: 0.0,
            chorus_buf: vec![0.0; ((sr as f32 * 0.08).max(256.0)) as usize],
            chorus_write_idx: 0,
            chorus_lfo_phase: 0.0,
            delay_buf: vec![0.0; (sr * 3).max(1)],
            delay_write_idx: 0,
            delay_lp_state: 0.0,
            comb_bufs,
            comb_idx: [0; 4],
            comb_lp: [0.0; 4],
            allpass_bufs,
            allpass_idx: [0; 2],
            eq_low_lp: 0.0,
            eq_mid_lp: 0.0,
            eq_mid_hp_lp: 0.0,
            eq_high_lp: 0.0,
            cached_eq_low_db: 0.0,
            cached_eq_mid_db: 0.0,
            cached_eq_high_db: 0.0,
            cached_eq_low_gain: 0.0,
            cached_eq_mid_gain: 0.0,
            cached_eq_high_gain: 0.0,
            pb_pitch_buf: vec![0.0; 8192],
            pb_pitch_write: 0,
            pb_pitch_phase: 0.0,
            pb_pitch_head_d: [128.0, 1024.0],
            pb_pitch_ratio_slew: 1.0,
            pb_pitch_lp: 0.0,
            pb_pitch_lp2: 0.0,
            pb_pitch_body_lp: 0.0,
            pb_pitch_dc: 0.0,
            pb_pitch_dc_prev: 0.0,
            pb_comp_env: 0.0,
            pb_od_hp: 0.0,
            pb_od_hp_prev: 0.0,
            pb_od_lp: 0.0,
            pb_klon_lp: 0.0,
            pb_rat_hp: 0.0,
            pb_rat_hp_prev: 0.0,
            pb_rat_lp: 0.0,
            pb_dist_hp: 0.0,
            pb_dist_hp_prev: 0.0,
            pb_dist_lp: 0.0,
            pb_fuzz_hp: 0.0,
            pb_fuzz_hp_prev: 0.0,
            pb_fuzz_lp: 0.0,
            pb_ff_lp: 0.0,
            pb_phaser_ap: [0.0; 4],
            pb_phaser_lfo: 0.0,
            pb_flanger_buf: vec![0.0; ((sr as f32 * 0.025).max(128.0)) as usize],
            pb_flanger_idx: 0,
            pb_flanger_lfo: 0.0,
            pb_flanger_fb: 0.0,
            pb_chorus_buf: vec![0.0; ((sr as f32 * 0.05).max(256.0)) as usize],
            pb_chorus_idx: 0,
            pb_chorus_lfo: 0.0,
            pb_trem_lfo: 0.0,
            pb_delay_buf: vec![0.0; (sr * 2).max(1)],
            pb_delay_idx: 0,
            pb_delay_lp: 0.0,
            pb_surfy_hp: 0.0,
            pb_surfy_hp_prev: 0.0,
            pb_surfy_springs,
            pb_surfy_idx: [0; 3],
            pb_surfy_lp: [0.0; 3],
            pb_surfy_ap: [0.0; 4],
            pb_rev_hp: 0.0,
            pb_rev_hp_prev: 0.0,
            pb_rev_combs,
            pb_rev_idx: [0; 4],
            pb_rev_lp: [0.0; 4],
            pb_rev_ap,
            pb_rev_ap_idx: 0,
        }
    }

    #[inline(always)]
    fn read_chorus_tap(&self, delay_samples: f32) -> f32 {
        let len = self.chorus_buf.len() as f32;
        let d = delay_samples.clamp(1.0, len - 2.0);
        let mut read_pos = self.chorus_write_idx as f32 - d;
        while read_pos < 0.0 {
            read_pos += len;
        }
        let idx0 = (read_pos.floor() as usize) % self.chorus_buf.len();
        let idx1 = (idx0 + 1) % self.chorus_buf.len();
        let frac = read_pos - read_pos.floor();
        self.chorus_buf[idx0] + frac * (self.chorus_buf[idx1] - self.chorus_buf[idx0])
    }

    #[inline(always)]
    pub fn process(&mut self, input: f32, sr: f32, bpm: f32) -> f32 {
        let mut sig = input;

        if self.settings.amp.enabled {
            let amp_cfg = self.settings.amp;
            if amp_cfg.tuner_mute {
                return 0.0;
            }
            let pb = amp_cfg.pedals;

            // === DYNAMIC DAISY-CHAIN SIGNAL PATH (User- & Preset-Reorderable!) ===
            for &slot in pb.active_slice() {
                match slot {
                    PedalSlot::Pitch => {
                        let mask = self.pb_pitch_buf.len() - 1;
                        self.pb_pitch_buf[self.pb_pitch_write] = sig;
                        if pb.pitch_on {
                            let st = PedalSlot::pitch_semitones(pb.pitch_shift);
                            let target_ratio = 2.0f32.powf(st as f32 / 12.0);
                            // Smooth click-free ratio slewing when changing tunings live
                            self.pb_pitch_ratio_slew += (target_ratio - self.pb_pitch_ratio_slew) * 0.015;
                            let ratio = self.pb_pitch_ratio_slew;
                            if st != 0 || (ratio - 1.0).abs() > 0.001 {
                                // Adaptive grain window: longer for tight low baritone fundamentals, shorter for snappy capo/octave-up
                                let win = if ratio < 1.0 {
                                    (sr * 0.042).clamp(768.0, 2400.0)
                                } else {
                                    (sr * 0.026).clamp(512.0, 1600.0)
                                };
                                let rate = (1.0 - ratio).abs().max(0.05) / win;
                                let prev_ph = self.pb_pitch_phase;
                                self.pb_pitch_phase = (self.pb_pitch_phase + rate).rem_euclid(1.0);
                                let ph0 = self.pb_pitch_phase;
                                let ph1 = (ph0 + 0.5).rem_euclid(1.0);

                                // WSOLA phase-locked grain reset: when a head crosses zero weight,
                                // cross-correlate a small lag window against the active head so both
                                // overlapping grains stay in-phase (eliminates chorusy/warbly comb-filtering!)
                                let find_best_delay = |buf: &[f32], widx: usize, ref_delay: f32, base_delay: f32| -> f32 {
                                    let search_max = 180usize;
                                    let ref_i = (widx as isize - ref_delay as isize).rem_euclid(buf.len() as isize) as usize;
                                    let mut best_lag = 0usize;
                                    let mut best_score = f32::NEG_INFINITY;
                                    // Coarse step of 3 samples over 180 samples, 16-sample correlation tap (step 2)
                                    let mut lag = 0usize;
                                    while lag <= search_max {
                                        let cand_i = (widx as isize - (base_delay as isize + lag as isize))
                                            .rem_euclid(buf.len() as isize) as usize;
                                        let mut dot = 0.0f32;
                                        let mut norm_c = 1e-6f32;
                                        for m in 0..16usize {
                                            let off = m * 2;
                                            let a = buf[(ref_i + buf.len() - off) & mask];
                                            let b = buf[(cand_i + buf.len() - off) & mask];
                                            dot += a * b;
                                            norm_c += b * b;
                                        }
                                        let score = dot / norm_c.sqrt();
                                        if score > best_score {
                                            best_score = score;
                                            best_lag = lag;
                                        }
                                        lag += 3;
                                    }
                                    base_delay + best_lag as f32
                                };

                                let base_reset = if ratio < 1.0 { 16.0 } else { win * (ratio - 1.0) + 24.0 };
                                // Head 0 wrapped across 0.0 (w0 == 0)
                                if ph0 < prev_ph {
                                    self.pb_pitch_head_d[0] = find_best_delay(
                                        &self.pb_pitch_buf,
                                        self.pb_pitch_write,
                                        self.pb_pitch_head_d[1],
                                        base_reset,
                                    );
                                }
                                // Head 1 wrapped across 0.5 (w1 == 0)
                                if prev_ph < 0.5 && ph0 >= 0.5 {
                                    self.pb_pitch_head_d[1] = find_best_delay(
                                        &self.pb_pitch_buf,
                                        self.pb_pitch_write,
                                        self.pb_pitch_head_d[0],
                                        base_reset,
                                    );
                                }

                                let max_d = (self.pb_pitch_buf.len() - 8) as f32;
                                let d_step = 1.0 - ratio;
                                self.pb_pitch_head_d[0] = (self.pb_pitch_head_d[0] + d_step).clamp(4.0, max_d);
                                self.pb_pitch_head_d[1] = (self.pb_pitch_head_d[1] + d_step).clamp(4.0, max_d);

                                let read_hermite = |buf: &[f32], widx: usize, delay: f32| -> f32 {
                                    let pos = (widx as f32 - delay).rem_euclid(buf.len() as f32);
                                    let i1 = (pos.floor() as usize) & mask;
                                    let frac = pos - pos.floor();
                                    let y0 = buf[(i1 + mask) & mask];
                                    let y1 = buf[i1];
                                    let y2 = buf[(i1 + 1) & mask];
                                    let y3 = buf[(i1 + 2) & mask];
                                    let c0 = y1;
                                    let c1 = 0.5 * (y2 - y0);
                                    let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
                                    let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
                                    ((c3 * frac + c2) * frac + c1) * frac + c0
                                };
                                let s0 = read_hermite(&self.pb_pitch_buf, self.pb_pitch_write, self.pb_pitch_head_d[0]);
                                let s1 = read_hermite(&self.pb_pitch_buf, self.pb_pitch_write, self.pb_pitch_head_d[1]);
                                let w0 = 0.5 * (1.0 - (TAU * ph0).cos());
                                let w1 = 0.5 * (1.0 - (TAU * ph1).cos());
                                let raw_wet = s0 * w0 + s1 * w1;

                                // Gentle DC block + 2-pole warm anti-aliasing filter + baritone string weight
                                let dc = 0.994 * (self.pb_pitch_dc + raw_wet - self.pb_pitch_dc_prev);
                                self.pb_pitch_dc_prev = raw_wet;
                                self.pb_pitch_dc = flush_denormal(dc);
                                let tone_hz = 1500.0 + pb.pitch_tone.clamp(0.0, 1.0) * 6500.0;
                                let tc = one_pole_alpha(tone_hz, sr).clamp(0.05, 0.92);
                                self.pb_pitch_lp = flush_denormal(self.pb_pitch_lp + tc * (dc - self.pb_pitch_lp));
                                self.pb_pitch_lp2 = flush_denormal(self.pb_pitch_lp2 + tc * (self.pb_pitch_lp - self.pb_pitch_lp2));
                                // Subtle low-mid baritone body warmth when dropping down (-3 ST or lower)
                                let body_a = one_pole_alpha(165.0, sr).clamp(0.005, 0.25);
                                self.pb_pitch_body_lp = flush_denormal(self.pb_pitch_body_lp + body_a * (self.pb_pitch_lp2 - self.pb_pitch_body_lp));
                                let drop_warmth = if st <= -2 { ((-st as f32).min(12.0) / 12.0) * 0.22 } else { 0.0 };
                                let wet_shaped = self.pb_pitch_lp2 + self.pb_pitch_body_lp * drop_warmth;
                                let mix = pb.pitch_mix.clamp(0.0, 1.0);
                                sig = sig * (1.0 - mix) + wet_shaped * mix;
                            }
                        } else {
                            self.pb_pitch_ratio_slew = 1.0;
                        }
                        self.pb_pitch_write = (self.pb_pitch_write + 1) & mask;
                    }
                    PedalSlot::Comp => {
                        if pb.comp_on {
                            let atk_sec = 0.002 + pb.comp_attack.clamp(0.0, 1.0) * 0.032;
                            let atk = one_pole_time_alpha(atk_sec, sr).clamp(0.0005, 0.35);
                            let rel = one_pole_time_alpha(0.120, sr).clamp(0.0002, 0.05);
                            let abs_s = sig.abs();
                            let c = if abs_s > self.pb_comp_env { atk } else { rel };
                            self.pb_comp_env = flush_denormal(self.pb_comp_env + (abs_s - self.pb_comp_env) * c);
                            let thresh = (0.36 - pb.comp_sens.clamp(0.0, 1.0) * 0.26).clamp(0.06, 0.42);
                            let gain_red = if self.pb_comp_env > thresh {
                                thresh / (thresh + (self.pb_comp_env - thresh) * (0.28 + (1.0 - pb.comp_sens) * 0.35))
                            } else {
                                1.0
                            };
                            let makeup = 0.72 + pb.comp_level.clamp(0.0, 1.0) * 0.85;
                            sig = fast_tanh(sig * gain_red * makeup);
                        }
                    }
                    PedalSlot::Klon => {
                        if pb.klon_on {
                            // Klon Centaur: dual-ganged clean/germanium-clipped blend + active treble shelf
                            let kg = pb.klon_gain.clamp(0.0, 1.0);
                            let dirty = fast_tanh(sig * (1.8 + kg * 9.5) + 0.05) - 0.0499;
                            let blended = sig * (1.0 - kg * 0.55) + dirty * (0.28 + kg * 0.65);
                            let lp_a = one_pole_alpha(1800.0, sr).clamp(0.05, 0.80);
                            self.pb_klon_lp = flush_denormal(self.pb_klon_lp + lp_a * (blended - self.pb_klon_lp));
                            let highs = blended - self.pb_klon_lp;
                            let treb = (pb.klon_treble.clamp(0.0, 1.0) - 0.5) * 1.4;
                            let shaped = self.pb_klon_lp + highs * (1.0 + treb);
                            let out_mul = (0.42 + pb.klon_out.clamp(0.0, 1.0) * 0.62) / (1.0 + kg * 0.42);
                            sig = fast_tanh(shaped * out_mul);
                        }
                    }
                    PedalSlot::Overdrive => {
                        if pb.od_on {
                            // Classic Green TS-9: ~720Hz mid-hump pre-HPF + warm asymmetric diode clip + clean blend
                            let hp = 0.935 * (self.pb_od_hp + sig - self.pb_od_hp_prev);
                            self.pb_od_hp_prev = sig;
                            self.pb_od_hp = flush_denormal(hp);
                            let od_d = pb.od_drive.clamp(0.0, 1.0);
                            let drv = 1.4 + od_d * 6.2;
                            let clipped = (fast_tanh(hp * drv + 0.07) - 0.0698) * 0.78 + sig * 0.28;
                            let tc = one_pole_alpha(1200.0 + pb.od_tone.clamp(0.0, 1.0) * 3400.0, sr).clamp(0.05, 0.88);
                            self.pb_od_lp = flush_denormal(self.pb_od_lp + tc * (clipped - self.pb_od_lp));
                            let lvl_mul = 0.42 + pb.od_level.clamp(0.0, 1.0) * 0.90;
                            let out_comp = (0.78 / (1.0 + od_d * 0.42)) * lvl_mul;
                            sig = self.pb_od_lp * out_comp;
                        }
                    }
                    PedalSlot::Rat => {
                        if pb.rat_on {
                            // ProCo RAT 2: LM308 op-amp hard-clipping + authentic reverse FLTR high-cut
                            let hp = 0.975 * (self.pb_rat_hp + sig - self.pb_rat_hp_prev);
                            self.pb_rat_hp_prev = sig;
                            self.pb_rat_hp = flush_denormal(hp);
                            let rd = pb.rat_dist.clamp(0.0, 1.0);
                            let drv = 2.2 + rd * 14.0;
                            let raw_clip = (hp * drv).clamp(-1.35, 1.35);
                            let clipped = fast_tanh(raw_clip * 1.15);
                            // Reverse FILTER knob: higher FLTR = darker/warmer (just like real RAT!)
                            let fltr_hz = 6200.0 - pb.rat_filter.clamp(0.0, 1.0) * 4900.0;
                            let tc = one_pole_alpha(fltr_hz, sr).clamp(0.04, 0.90);
                            self.pb_rat_lp = flush_denormal(self.pb_rat_lp + tc * (clipped - self.pb_rat_lp));
                            let vol_mul = (0.42 + pb.rat_vol.clamp(0.0, 1.0) * 0.85) * (0.48 / (1.0 + rd * 0.35));
                            sig = self.pb_rat_lp * vol_mul;
                        }
                    }
                    PedalSlot::Distortion => {
                        if pb.dist_on {
                            // Classic Orange DS-1: tight 150Hz pre-HPF + crunchy diode clip + smooth tone rolloff
                            let hp = 0.978 * (self.pb_dist_hp + sig - self.pb_dist_hp_prev);
                            self.pb_dist_hp_prev = sig;
                            self.pb_dist_hp = flush_denormal(hp);
                            let dg = pb.dist_gain.clamp(0.0, 1.0);
                            let drv = 2.0 + dg * 10.5;
                            let s1 = fast_tanh(hp * drv + 0.10) - 0.0996;
                            let tc = one_pole_alpha(1350.0 + pb.dist_tone.clamp(0.0, 1.0) * 3400.0, sr).clamp(0.05, 0.88);
                            self.pb_dist_lp = flush_denormal(self.pb_dist_lp + tc * (s1 - self.pb_dist_lp));
                            let lvl_mul = 0.42 + pb.dist_level.clamp(0.0, 1.0) * 0.90;
                            let out_comp = (0.44 / (1.0 + dg * 0.35)) * lvl_mul;
                            sig = self.pb_dist_lp * out_comp;
                        }
                    }
                    PedalSlot::Fuzz => {
                        if pb.fuzz_on {
                            // Big Muff Pi: tight 115Hz pre-HPF + smooth 2-stage wooly fuzz + musical tone stack
                            let hp = 0.984 * (self.pb_fuzz_hp + sig - self.pb_fuzz_hp_prev);
                            self.pb_fuzz_hp_prev = sig;
                            self.pb_fuzz_hp = flush_denormal(hp);
                            let fs = pb.fuzz_sustain.clamp(0.0, 1.0);
                            let sus = 2.4 + fs * 13.0;
                            let s1 = fast_tanh(hp * (sus * 0.55) + 0.11) - 0.1095;
                            let mid_c = one_pole_alpha(3600.0, sr).clamp(0.10, 0.82);
                            self.pb_fuzz_lp = flush_denormal(self.pb_fuzz_lp + mid_c * (s1 - self.pb_fuzz_lp));
                            let s2 = fast_tanh(self.pb_fuzz_lp * (1.65 + fs * 0.85) - 0.08) + 0.0798;
                            let tc = one_pole_alpha(950.0 + pb.fuzz_tone.clamp(0.0, 1.0) * 3200.0, sr).clamp(0.04, 0.86);
                            self.pb_fuzz_lp = flush_denormal(self.pb_fuzz_lp + tc * (s2 - self.pb_fuzz_lp));
                            let lvl_mul = 0.42 + pb.fuzz_level.clamp(0.0, 1.0) * 0.90;
                            let out_comp = (0.29 / (1.0 + fs * 0.38)) * lvl_mul;
                            sig = self.pb_fuzz_lp * out_comp;
                        }
                    }
                    PedalSlot::FuzzFace => {
                        if pb.ff_on {
                            // Dunlop Fuzz Face: 2-transistor asymmetric fuzz with BIAS sag/velcro control
                            let ff = pb.ff_fuzz.clamp(0.0, 1.0);
                            let bias = (pb.ff_bias.clamp(0.0, 1.0) - 0.5) * 0.35;
                            let drv = 2.6 + ff * 15.0;
                            let s1 = fast_tanh(sig * drv + bias) - fast_tanh(bias);
                            let s2 = fast_tanh(s1 * (1.8 + ff * 1.4) - bias * 0.5) + fast_tanh(bias * 0.5);
                            let lp_a = one_pole_alpha(3200.0, sr).clamp(0.08, 0.84);
                            self.pb_ff_lp = flush_denormal(self.pb_ff_lp + lp_a * (s2 - self.pb_ff_lp));
                            let vol_mul = (0.42 + pb.ff_vol.clamp(0.0, 1.0) * 0.85) * (0.34 / (1.0 + ff * 0.35));
                            sig = self.pb_ff_lp * vol_mul;
                        }
                    }
                    PedalSlot::Phaser => {
                        if pb.phaser_on {
                            // MXR Phase 90: exponential 4-stage allpass sweep (syrupy 70s vocal midrange!) + Script/Block resonance
                            let rate_hz = 0.14 + pb.phaser_rate.clamp(0.0, 1.0) * 3.8;
                            self.pb_phaser_lfo = (self.pb_phaser_lfo + rate_hz / sr).rem_euclid(1.0);
                            let sweep = 0.5 + 0.5 * (self.pb_phaser_lfo * TAU).sin();
                            let notch_hz = 190.0 * (13.5f32).powf(sweep);
                            let a = ((1.0 - (PI * notch_hz / sr).tan()) / (1.0 + (PI * notch_hz / sr).tan())).clamp(-0.98, 0.98);
                            let fb = pb.phaser_fb.clamp(0.0, 1.0) * 0.56;
                            let mut y = fast_tanh(sig + self.pb_phaser_ap[3] * fb);
                            for st in &mut self.pb_phaser_ap {
                                let out = a * y + *st;
                                *st = flush_denormal(y - a * out);
                                y = out;
                            }
                            let depth = pb.phaser_depth.clamp(0.0, 1.0) * 0.58;
                            sig = sig * (1.0 - depth * 0.45) + y * depth;
                        }
                    }
                    PedalSlot::AmpHead => {
                        // Input coupling high-pass (tighter pre-EQ before high-gain saturation keeps chords articulate)
                        let hp_coeff = match amp_cfg.amp {
                            AmpModel::BassTube | AmpModel::BassModern => 0.996,
                            AmpModel::TwinClean | AmpModel::JazzChorus | AmpModel::AcousticPreamp => 0.991,
                            AmpModel::VoxChime | AmpModel::TweedDeluxe | AmpModel::BritishCrunch | AmpModel::PlexiLead => 0.986,
                            AmpModel::Peavey5150 | AmpModel::RectoHighGain => 0.978,
                            AmpModel::FuzzFace | AmpModel::OrangeDoom => 0.982,
                            AmpModel::Bypass => 0.994,
                        };
                        let hp = hp_coeff * (self.amp_hp_state + sig - self.amp_hp_prev);
                        self.amp_hp_prev = sig;
                        self.amp_hp_state = flush_denormal(hp);
                        sig = hp;

                        let g = amp_cfg.gain.clamp(0.0, 1.0);
                        let drive_mul = match amp_cfg.amp {
                            AmpModel::Bypass => 1.0,
                            AmpModel::TwinClean => 1.0 + g * 2.0,
                            AmpModel::JazzChorus => 1.0 + g * 1.3,
                            AmpModel::VoxChime => 1.15 + g * 4.4,
                            AmpModel::TweedDeluxe => 1.15 + g * 4.8,
                            AmpModel::BritishCrunch => 1.4 + g * 8.5,
                            AmpModel::PlexiLead => 1.6 + g * 11.0,
                            AmpModel::RectoHighGain => 2.0 + g * 15.5,
                            AmpModel::Peavey5150 => 2.4 + g * 18.0,
                            AmpModel::FuzzFace => 2.6 + g * 20.0,
                            AmpModel::OrangeDoom => 2.0 + g * 16.0,
                            AmpModel::AcousticPreamp => 1.0 + g * 1.25,
                            AmpModel::BassTube => 1.15 + g * 4.5,
                            AmpModel::BassModern => 1.0 + g * 2.2,
                        };

                        let stage_lp_a = one_pole_alpha(4200.0, sr).clamp(0.12, 0.85);
                        sig = match amp_cfg.amp {
                            AmpModel::Bypass => sig,
                            AmpModel::JazzChorus | AmpModel::AcousticPreamp | AmpModel::BassModern => {
                                fast_tanh(sig * drive_mul) * 1.18
                            }
                            AmpModel::TwinClean | AmpModel::TweedDeluxe | AmpModel::BassTube => {
                                let x = sig * drive_mul + 0.05;
                                let comp = 1.05 / (1.0 + g * 0.65);
                                ((fast_tanh(x) - 0.0499) * comp).clamp(-1.0, 1.0)
                            }
                            AmpModel::VoxChime => {
                                let x = sig * drive_mul + 0.04;
                                let c = (fast_tanh(x) - 0.0399) * 0.82;
                                fast_tanh(c * 1.18) * (0.86 / (1.0 + g * 0.55))
                            }
                            AmpModel::BritishCrunch => {
                                let s1 = fast_tanh(sig * (drive_mul * 0.65));
                                self.amp_stage_lp = flush_denormal(self.amp_stage_lp + stage_lp_a * (s1 - self.amp_stage_lp));
                                let s2 = fast_tanh(self.amp_stage_lp * (1.45 + g * 0.8) + 0.07) - 0.0698;
                                s2 * (0.56 / (1.0 + g * 0.55))
                            }
                            AmpModel::PlexiLead => {
                                let s1 = fast_tanh(sig * (drive_mul * 0.55) + 0.06) - 0.0598;
                                self.amp_stage_lp = flush_denormal(self.amp_stage_lp + stage_lp_a * (s1 - self.amp_stage_lp));
                                let s2 = fast_tanh(self.amp_stage_lp * (1.6 + g * 1.1) - 0.04) + 0.0400;
                                s2 * (0.48 / (1.0 + g * 0.55))
                            }
                            AmpModel::RectoHighGain => {
                                let s1 = fast_tanh(sig * (drive_mul * 0.55) + 0.05) - 0.0499;
                                self.amp_stage_lp = flush_denormal(self.amp_stage_lp + stage_lp_a * (s1 - self.amp_stage_lp));
                                let s2 = fast_tanh(self.amp_stage_lp * (1.75 + g * 1.6) - 0.03) + 0.0300;
                                s2 * (0.40 / (1.0 + g * 0.60))
                            }
                            AmpModel::Peavey5150 => {
                                let s1 = fast_tanh(sig * (drive_mul * 0.48) + 0.04) - 0.0399;
                                self.amp_stage_lp = flush_denormal(self.amp_stage_lp + stage_lp_a * (s1 - self.amp_stage_lp));
                                let s2 = fast_tanh(self.amp_stage_lp * (1.85 + g * 1.5) - 0.04) + 0.0399;
                                let s3 = fast_tanh(s2 * 1.35);
                                s3 * (0.38 / (1.0 + g * 0.60))
                            }
                            AmpModel::FuzzFace => {
                                let s1 = fast_tanh(sig * (drive_mul * 0.60) + 0.12) - 0.119;
                                self.amp_stage_lp = flush_denormal(self.amp_stage_lp + stage_lp_a * (s1 - self.amp_stage_lp));
                                let s2 = fast_tanh(self.amp_stage_lp * (1.9 + g * 1.6) - 0.09) + 0.0897;
                                s2 * (0.38 / (1.0 + g * 0.60))
                            }
                            AmpModel::OrangeDoom => {
                                let s1 = fast_tanh(sig * (drive_mul * 0.58) + 0.09) - 0.0897;
                                self.amp_stage_lp = flush_denormal(self.amp_stage_lp + stage_lp_a * (s1 - self.amp_stage_lp));
                                let s2 = fast_tanh(self.amp_stage_lp * (1.75 + g * 1.45));
                                s2 * (0.42 / (1.0 + g * 0.55))
                            }
                        };

                        // 3-band Amp-Voiced Tone Stack + Presence
                        let b_gain = (amp_cfg.bass - 0.5) * 2.0;
                        let m_gain = (amp_cfg.mid - 0.5) * 2.0;
                        let t_gain = (amp_cfg.treble - 0.5) * 2.0 + (amp_cfg.presence - 0.5) * 0.95;

                        let (low_hz, mid_hz) = match amp_cfg.amp {
                            AmpModel::BassTube | AmpModel::BassModern => (140.0, 680.0),
                            AmpModel::TwinClean | AmpModel::JazzChorus | AmpModel::TweedDeluxe => (190.0, 950.0),
                            AmpModel::VoxChime | AmpModel::BritishCrunch | AmpModel::PlexiLead => (240.0, 1280.0),
                            AmpModel::RectoHighGain | AmpModel::Peavey5150 => (210.0, 1180.0),
                            AmpModel::FuzzFace | AmpModel::OrangeDoom => (260.0, 920.0),
                            _ => (220.0, 1100.0),
                        };
                        let lp_a = one_pole_alpha(low_hz, sr).clamp(0.01, 0.55);
                        let mid_a = one_pole_alpha(mid_hz, sr).clamp(0.02, 0.78);
                        self.amp_tone_lp = flush_denormal(self.amp_tone_lp + lp_a * (sig - self.amp_tone_lp));
                        self.amp_tone_mid = flush_denormal(self.amp_tone_mid + mid_a * (sig - self.amp_tone_mid));
                        let lows = self.amp_tone_lp;
                        let mids = self.amp_tone_mid - self.amp_tone_lp;
                        let highs = sig - self.amp_tone_mid;
                        sig = lows * (1.0 + b_gain * 0.58) + mids * (1.0 + m_gain * 0.62) + highs * (1.0 + t_gain * 0.62);

                        // 3-Pole Cabinet Simulator (18dB/oct realistic speaker rolloff + cab resonance BEFORE LPF)
                        let (cab_hp_c, cab_lp_hz, mid_bump) = match amp_cfg.cab {
                            CabModel::Bypass => (0.0, 20000.0, 0.0),
                            CabModel::Cab1x12Open => (0.985, 4200.0, 0.16),
                            CabModel::Cab2x12Twin => (0.988, 4800.0, 0.08),
                            CabModel::Cab2x12Alnico => (0.986, 5100.0, 0.20),
                            CabModel::Cab4x12Vintage => (0.986, 3750.0, 0.24),
                            CabModel::Cab4x12Greenback => (0.987, 3550.0, 0.26),
                            CabModel::Cab4x12Scooped => (0.990, 4200.0, -0.18),
                            CabModel::AcousticBody => (0.991, 9200.0, 0.14),
                            CabModel::Cab8x10Bass => (0.996, 3000.0, 0.16),
                            CabModel::Cab1x15Warm => (0.997, 2200.0, 0.12),
                        };
                        if amp_cfg.cab != CabModel::Bypass {
                            let c_hp = cab_hp_c * (self.cab_hp + sig - self.cab_hp_prev);
                            self.cab_hp_prev = sig;
                            self.cab_hp = flush_denormal(c_hp);

                            let cab_in = c_hp + mids * mid_bump;
                            let lp_c = one_pole_alpha(cab_lp_hz, sr).clamp(0.04, 0.92);
                            self.cab_lp1 = flush_denormal(self.cab_lp1 + lp_c * (cab_in - self.cab_lp1));
                            self.cab_lp2 = flush_denormal(self.cab_lp2 + lp_c * (self.cab_lp1 - self.cab_lp2));
                            self.amp_lp1 = flush_denormal(self.amp_lp1 + lp_c * (self.cab_lp2 - self.amp_lp1));
                            sig = self.amp_lp1;
                        }
                        self.amp_lp2 = flush_denormal(sig);
                        sig = fast_tanh(sig * amp_cfg.master.clamp(0.0, 1.5));
                    }
                    PedalSlot::Flanger => {
                        if pb.flanger_on && !self.pb_flanger_buf.is_empty() {
                            // Boss BF-2 Flanger: short modulated comb delay + metallic jet resonance
                            let len = self.pb_flanger_buf.len();
                            let res = (pb.flanger_res.clamp(0.0, 1.0) * 0.72).clamp(0.0, 0.72);
                            self.pb_flanger_buf[self.pb_flanger_idx] =
                                flush_denormal(fast_tanh(sig + self.pb_flanger_fb * res));
                            let rate = 0.12 + pb.flanger_rate.clamp(0.0, 1.0) * 3.6;
                            self.pb_flanger_lfo = (self.pb_flanger_lfo + rate / sr).rem_euclid(1.0);
                            let lfo = 0.5 + 0.5 * (self.pb_flanger_lfo * TAU).sin();
                            let base_ms = 0.7 + pb.flanger_man.clamp(0.0, 1.0) * 4.2;
                            let d_ms = base_ms + lfo * 3.8;
                            let d_s = (d_ms * 0.001 * sr).clamp(1.0, (len - 2) as f32);
                            let rp = (self.pb_flanger_idx as f32 - d_s).rem_euclid(len as f32);
                            let i0 = rp as usize % len;
                            let i1 = (i0 + 1) % len;
                            let frac = rp - rp.floor();
                            let wet = self.pb_flanger_buf[i0]
                                + (self.pb_flanger_buf[i1] - self.pb_flanger_buf[i0]) * frac;
                            self.pb_flanger_fb = flush_denormal(wet);
                            self.pb_flanger_idx = (self.pb_flanger_idx + 1) % len;
                            sig = sig * 0.76 + wet * 0.52;
                        }
                    }
                    PedalSlot::Chorus => {
                        if pb.chorus_on && !self.pb_chorus_buf.is_empty() {
                            let len = self.pb_chorus_buf.len();
                            self.pb_chorus_buf[self.pb_chorus_idx] = sig;
                            let rate = 0.25 + pb.chorus_rate.clamp(0.0, 1.0) * 3.8;
                            self.pb_chorus_lfo = (self.pb_chorus_lfo + rate / sr).rem_euclid(1.0);
                            let lfo = (self.pb_chorus_lfo * TAU).sin();
                            let depth_ms = 1.2 + pb.chorus_depth.clamp(0.0, 1.0) * 4.5;
                            let d_s = ((7.5 + lfo * depth_ms) * 0.001 * sr).clamp(1.0, (len - 2) as f32);
                            let rp = (self.pb_chorus_idx as f32 - d_s).rem_euclid(len as f32);
                            let i0 = rp as usize % len;
                            let i1 = (i0 + 1) % len;
                            let frac = rp - rp.floor();
                            let wet = self.pb_chorus_buf[i0] + (self.pb_chorus_buf[i1] - self.pb_chorus_buf[i0]) * frac;
                            self.pb_chorus_idx = (self.pb_chorus_idx + 1) % len;
                            let mix = (pb.chorus_mix.clamp(0.0, 1.0) * 0.65).clamp(0.0, 0.65);
                            sig = sig * (1.0 - mix * 0.22) + wet * (mix * 0.78);
                        }
                    }
                    PedalSlot::Tremolo => {
                        if pb.trem_on {
                            let rate = 1.2 + pb.trem_rate.clamp(0.0, 1.0) * 9.5;
                            self.pb_trem_lfo = (self.pb_trem_lfo + rate / sr).rem_euclid(1.0);
                            let raw_sin = (self.pb_trem_lfo * TAU).sin();
                            // TR-2 WAVE knob morphs smoothly from warm sine to choppy square!
                            let w = pb.trem_wave.clamp(0.0, 1.0);
                            let shaped = fast_tanh(raw_sin * (1.0 + w * 9.0)) / fast_tanh(1.0 + w * 9.0);
                            let lfo = 0.5 + 0.5 * shaped;
                            let mod_g = 1.0 - pb.trem_depth.clamp(0.0, 1.0) * 0.80 * lfo;
                            sig *= mod_g;
                        }
                    }
                    PedalSlot::Delay => {
                        if pb.delay_on && !self.pb_delay_buf.is_empty() {
                            let len = self.pb_delay_buf.len();
                            let d_ms = 65.0 + pb.delay_time.clamp(0.0, 1.0) * 580.0;
                            let d_s = ((d_ms * 0.001 * sr) as usize).clamp(1, len - 1);
                            let r_idx = (self.pb_delay_idx + len - d_s) % len;
                            let delayed = self.pb_delay_buf[r_idx];
                            self.pb_delay_lp = flush_denormal(self.pb_delay_lp * 0.62 + delayed * 0.38);
                            let mix = pb.delay_mix.clamp(0.0, 0.90);
                            let fb = (0.08 + pb.delay_fb.clamp(0.0, 1.0) * 0.84).clamp(0.05, 0.92);
                            self.pb_delay_buf[self.pb_delay_idx] = flush_denormal(fast_tanh(sig + self.pb_delay_lp * fb));
                            self.pb_delay_idx = (self.pb_delay_idx + 1) % len;
                            sig = sig * (1.0 - mix * 0.45) + self.pb_delay_lp * (mix * 0.85);
                        }
                    }
                    PedalSlot::SurfyBear => {
                        if pb.surfy_on {
                            // SurfyBear Metal Spring Reverb: FET dwell tank driver + 4-stage spring chirp dispersion + 3 springs!
                            let s_hp = 0.960 * (self.pb_surfy_hp + sig - self.pb_surfy_hp_prev);
                            self.pb_surfy_hp_prev = sig;
                            self.pb_surfy_hp = flush_denormal(s_hp);

                            let dwell = pb.surfy_dwell.clamp(0.0, 1.0);
                            // Authentic surf-tank input saturation creates pick "drip" chirp!
                            let mut tank_in = fast_tanh(s_hp * (1.2 + dwell * 2.8));
                            // 4 cascaded dispersive allpass stages give classic spring boing/chirp
                            let disp_a = 0.62;
                            for st in &mut self.pb_surfy_ap {
                                let y = -disp_a * tank_in + *st;
                                *st = flush_denormal(tank_in + disp_a * y);
                                tank_in = y;
                            }
                            let fb = (0.50 + dwell * 0.40).clamp(0.45, 0.90);
                            let in_scale = (1.0 - fb).max(0.16) * 0.95;
                            let tone_a = (0.38 + pb.surfy_tone.clamp(0.0, 1.0) * 0.52).clamp(0.32, 0.90);
                            let mut wet = 0.0;
                            for c in 0..3 {
                                let buf = &mut self.pb_surfy_springs[c];
                                let idx = self.pb_surfy_idx[c] % buf.len();
                                let out = buf[idx];
                                self.pb_surfy_lp[c] =
                                    flush_denormal(out * tone_a + self.pb_surfy_lp[c] * (1.0 - tone_a));
                                buf[idx] = flush_denormal(fast_tanh(tank_in * in_scale + self.pb_surfy_lp[c] * fb));
                                self.pb_surfy_idx[c] = (idx + 1) % buf.len();
                                wet += out * 0.34;
                            }
                            let mix = pb.surfy_mix.clamp(0.0, 0.90);
                            sig = sig * (1.0 - mix * 0.38) + fast_tanh(wet * 1.55) * (mix * 0.92);
                        }
                    }
                    PedalSlot::Reverb => {
                        if pb.reverb_on {
                            let r_hp = 0.968 * (self.pb_rev_hp + sig - self.pb_rev_hp_prev);
                            self.pb_rev_hp_prev = sig;
                            self.pb_rev_hp = flush_denormal(r_hp);

                            let fb = (0.48 + pb.reverb_decay.clamp(0.0, 1.0) * 0.465).clamp(0.42, 0.945);
                            let in_scale = (1.0 - fb).max(0.14) * 1.08;
                            let tone_a = (0.30 + pb.reverb_tone.clamp(0.0, 1.0) * 0.56).clamp(0.25, 0.88);
                            let mut wet = 0.0;
                            for c in 0..4 {
                                let buf = &mut self.pb_rev_combs[c];
                                let idx = self.pb_rev_idx[c] % buf.len();
                                let out = buf[idx];
                                self.pb_rev_lp[c] = flush_denormal(out * tone_a + self.pb_rev_lp[c] * (1.0 - tone_a));
                                buf[idx] = flush_denormal(fast_tanh(r_hp * in_scale + self.pb_rev_lp[c] * fb));
                                self.pb_rev_idx[c] = (idx + 1) % buf.len();
                                wet += out * 0.25;
                            }
                            if !self.pb_rev_ap.is_empty() {
                                let ap_len = self.pb_rev_ap.len();
                                let ap_i = self.pb_rev_ap_idx % ap_len;
                                let ap_d = self.pb_rev_ap[ap_i];
                                let ap_v = wet + ap_d * 0.5;
                                self.pb_rev_ap[ap_i] = flush_denormal(ap_v);
                                self.pb_rev_ap_idx = (ap_i + 1) % ap_len;
                                wet = ap_d - ap_v * 0.5;
                            }
                            let mix = pb.reverb_mix.clamp(0.0, 0.95);
                            sig = sig * (1.0 - mix * 0.32) + fast_tanh(wet * 1.55) * (mix * 0.92);
                        }
                    }
                }
            }
            sig = fast_tanh(sig * 0.94);
        }

        if self.settings.chip_enabled && self.settings.chip_mix > 0.001 {
            let crush = self.settings.chip_crush.clamp(0.0, 1.0);
            let virtual_sr = 24000.0 * (0.068f32).powf(crush);
            let pre_alpha = ((virtual_sr * 1.4) / sr).clamp(0.06, 0.92);
            self.chip_pre_lp = flush_denormal(self.chip_pre_lp + (sig - self.chip_pre_lp) * pre_alpha);

            self.chip_phase += virtual_sr / sr;
            if self.chip_phase >= 1.0 {
                self.chip_phase -= 1.0;
                let driven = fast_tanh(self.chip_pre_lp * (1.2 + crush * 1.4));
                let levels = 32.0 * (0.16f32).powf(crush);
                self.chip_hold = (driven * levels).round() / levels;
            }

            let post_alpha = (0.55 - crush * 0.25).clamp(0.22, 0.65);
            self.chip_post_lp =
                flush_denormal(self.chip_post_lp + (self.chip_hold - self.chip_post_lp) * post_alpha);

            sig = sig * (1.0 - self.settings.chip_mix) + self.chip_post_lp * self.settings.chip_mix;
        }

        let c_len = self.chorus_buf.len();
        if c_len > 4 {
            let rate = self.settings.chorus_rate.clamp(0.05, 8.0);
            self.chorus_lfo_phase += (rate * TAU) / sr;
            if self.chorus_lfo_phase > TAU {
                self.chorus_lfo_phase -= TAU;
            }

            self.chorus_buf[self.chorus_write_idx] = flush_denormal(sig);

            if self.settings.chorus_enabled && self.settings.chorus_mix > 0.001 {
                let depth = self.settings.chorus_depth.clamp(0.0, 1.0);
                let base_delay_ms = 14.0;
                let mod_ms = 7.5 * depth;

                let lfo_a = self.chorus_lfo_phase.sin();
                let lfo_b = (self.chorus_lfo_phase + PI * 0.5).sin();

                let tap_a = ((base_delay_ms + lfo_a * mod_ms) * 0.001) * sr;
                let tap_b = ((base_delay_ms + 4.0 + lfo_b * mod_ms) * 0.001) * sr;

                let chorus_wet = (self.read_chorus_tap(tap_a) + self.read_chorus_tap(tap_b)) * 0.5;
                sig = sig * (1.0 - self.settings.chorus_mix) + chorus_wet * self.settings.chorus_mix;
            }

            self.chorus_write_idx = (self.chorus_write_idx + 1) % c_len;
        }

        let d_len = self.delay_buf.len();
        let beat_secs = 60.0 / bpm.max(40.0);
        let delay_secs = beat_secs * self.settings.delay_div.beat_multiplier();
        let delay_samples = ((delay_secs * sr) as usize).clamp(1, d_len - 1);

        let read_idx = (self.delay_write_idx + d_len - delay_samples) % d_len;
        let delayed = self.delay_buf[read_idx];
        self.delay_lp_state = flush_denormal(self.delay_lp_state * 0.65 + delayed * 0.35);
        let feed_in = if self.settings.delay_enabled { sig } else { 0.0 };
        self.delay_buf[self.delay_write_idx] =
            flush_denormal(fast_tanh(feed_in + self.delay_lp_state * self.settings.delay_fb));
        self.delay_write_idx = (self.delay_write_idx + 1) % d_len;

        if self.settings.delay_enabled && self.settings.delay_mix > 0.001 {
            sig = sig * (1.0 - self.settings.delay_mix) + self.delay_lp_state * self.settings.delay_mix;
        }

        if self.settings.reverb_enabled && self.settings.reverb_mix > 0.001 {
            let (_, _, size_scale) = self.settings.reverb_type.params();
            let decay = self.settings.reverb_decay.clamp(0.10, 0.97);
            let damping = self.settings.reverb_damp.clamp(0.0, 0.90);
            let base_combs = [0.0253, 0.0311, 0.0373, 0.0437];
            let mut rev_sum = 0.0;

            for c in 0..4 {
                let buf_len = self.comb_bufs[c].len();
                let active_len = ((sr * base_combs[c] * size_scale) as usize).clamp(1, buf_len);
                let idx = self.comb_idx[c] % active_len;
                let out = self.comb_bufs[c][idx];

                self.comb_lp[c] = flush_denormal(out * (1.0 - damping) + self.comb_lp[c] * damping);
                self.comb_bufs[c][idx] = flush_denormal(sig + self.comb_lp[c] * decay);
                self.comb_idx[c] = (idx + 1) % active_len;
                rev_sum += out;
            }
            rev_sum *= 0.24;

            for a in 0..2 {
                let alen = self.allpass_bufs[a].len();
                let aidx = self.allpass_idx[a];
                let buf_out = self.allpass_bufs[a][aidx];
                let new_val = flush_denormal(rev_sum + buf_out * 0.5);
                self.allpass_bufs[a][aidx] = new_val;
                rev_sum = buf_out - new_val * 0.5;
                self.allpass_idx[a] = (aidx + 1) % alen;
            }

            sig = sig * (1.0 - self.settings.reverb_mix) + rev_sum * self.settings.reverb_mix;
        }

        // EQ de 3 bandas por canal (-12.0 a +12.0 dB) — bypass completo si está plano
        let eq_l = self.settings.eq_low;
        let eq_m = self.settings.eq_mid;
        let eq_h = self.settings.eq_high;
        if eq_l.abs() >= 0.05 || eq_m.abs() >= 0.05 || eq_h.abs() >= 0.05 {
            if (eq_l - self.cached_eq_low_db).abs() > 0.001 {
                self.cached_eq_low_db = eq_l;
                self.cached_eq_low_gain = 10.0f32.powf(eq_l.clamp(-12.0, 12.0) / 20.0) - 1.0;
            }
            if (eq_m - self.cached_eq_mid_db).abs() > 0.001 {
                self.cached_eq_mid_db = eq_m;
                self.cached_eq_mid_gain = 10.0f32.powf(eq_m.clamp(-12.0, 12.0) / 20.0) - 1.0;
            }
            if (eq_h - self.cached_eq_high_db).abs() > 0.001 {
                self.cached_eq_high_db = eq_h;
                self.cached_eq_high_gain = 10.0f32.powf(eq_h.clamp(-12.0, 12.0) / 20.0) - 1.0;
            }

            let a_low = (2.0 * PI * 160.0 / sr).clamp(0.001, 0.45);
            self.eq_low_lp = flush_denormal(self.eq_low_lp + (sig - self.eq_low_lp) * a_low);
            let low_band = self.eq_low_lp;

            let a_high = (2.0 * PI * 4500.0 / sr).clamp(0.005, 0.90);
            self.eq_high_lp = flush_denormal(self.eq_high_lp + (sig - self.eq_high_lp) * a_high);
            let high_band = sig - self.eq_high_lp;

            let a_mid_lo = (2.0 * PI * 450.0 / sr).clamp(0.002, 0.60);
            let a_mid_hi = (2.0 * PI * 2600.0 / sr).clamp(0.004, 0.85);
            self.eq_mid_lp = flush_denormal(self.eq_mid_lp + (sig - self.eq_mid_lp) * a_mid_lo);
            self.eq_mid_hp_lp = flush_denormal(self.eq_mid_hp_lp + (sig - self.eq_mid_hp_lp) * a_mid_hi);
            let mid_band = (self.eq_mid_hp_lp - self.eq_mid_lp).clamp(-1.5, 1.5);

            sig = sig
                + low_band * self.cached_eq_low_gain
                + mid_band * self.cached_eq_mid_gain
                + high_band * self.cached_eq_high_gain;
        }
        sig * self.settings.volume
    }
}

pub struct MasterTapeDsp {
    pub enabled: bool,
    pub drive: f32,
    pub grain: f32,
    pub gain: f32,
    pub wow_phase: f32,
    pub rng_state: u32,
}

impl MasterTapeDsp {
    pub fn new() -> Self {
        Self {
            enabled: true,
            drive: 1.25,
            grain: 0.0,
            gain: 1.45,
            wow_phase: 0.0,
            rng_state: 0x9E37_79B9,
        }
    }

    #[inline(always)]
    fn next_noise(&mut self) -> f32 {
        self.rng_state = self.rng_state.wrapping_mul(1664525).wrapping_add(1013904223);
        ((self.rng_state >> 9) as f32 / (u32::MAX >> 9) as f32) * 2.0 - 1.0
    }

    #[inline(always)]
    pub fn process_stereo(&mut self, in_l: f32, in_r: f32, sr: f32) -> (f32, f32) {
        if !self.enabled {
            return (in_l, in_r);
        }

        let norm = fast_tanh(self.drive).max(0.1);
        let sat_l = fast_tanh(in_l * self.drive) / norm;
        let sat_r = fast_tanh(in_r * self.drive) / norm;

        let energy = (in_l.abs() + in_r.abs()) * 0.5;
        let (grain_l, grain_r) = if self.grain > 0.0 && energy > 0.003 {
            let scale = self.grain * energy * 1.8;
            (self.next_noise() * scale, self.next_noise() * scale)
        } else {
            (0.0, 0.0)
        };

        self.wow_phase += (2.0 * PI * 0.65) / sr;
        if self.wow_phase > 2.0 * PI {
            self.wow_phase -= 2.0 * PI;
        }
        let wow_mod = 1.0 - (self.wow_phase.sin() * 0.0025);

        let g = self.gain.clamp(0.1, 4.0);
        (
            ((sat_l + grain_l) * wow_mod * g).clamp(-2.5, 2.5),
            ((sat_r + grain_r) * wow_mod * g).clamp(-2.5, 2.5),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets::AMP_PRESETS;

    #[test]
    fn all_amp_presets_have_balanced_gain_and_no_reverb_blowup() {
        let sr = 48000usize;
        let sr_f = sr as f32;
        let mut clean_rms = 0.0f32;
        let mut max_rms = 0.0f32;
        let mut max_name = "";
        let mut min_rms = f32::MAX;
        let mut min_name = "";

        for (idx, preset) in AMP_PRESETS.iter().enumerate() {
            let mut dsp = TrackChannelDsp::new(sr);
            preset.apply_to(&mut dsp.settings);

            let mut sum_sq = 0.0f64;
            let mut peak = 0.0f32;
            let n = sr / 2; // 0.5 seconds of realistic guitar chord (E2 + B2 + E3 + G#3)
            for i in 0..n {
                let t = i as f32 / sr_f;
                let env = (-t * 2.5).exp();
                let x = env
                    * 0.12
                    * ((TAU * 164.81 * t).sin()
                        + 0.7 * (TAU * 246.94 * t).sin()
                        + 0.55 * (TAU * 329.63 * t).sin()
                        + 0.4 * (TAU * 415.30 * t).sin());
                let y = dsp.process(x, sr_f, 120.0);
                assert!(y.is_finite(), "Preset {} produced non-finite sample", preset.name);
                peak = peak.max(y.abs());
                sum_sq += (y as f64) * (y as f64);
            }
            let rms = (sum_sq / n as f64).sqrt() as f32;
            if idx == 0 {
                clean_rms = rms;
            }
            if rms > max_rms {
                max_rms = rms;
                max_name = preset.name;
            }
            if rms < min_rms {
                min_rms = rms;
                min_name = preset.name;
            }

            assert!(
                peak <= 1.05,
                "Preset {} peaked too high: {:.3}",
                preset.name,
                peak
            );
            assert!(
                rms >= 0.03 && rms <= 0.50,
                "Preset {} out of balanced RMS range: {:.4} (peak {:.3})",
                preset.name,
                rms,
                peak
            );
        }

        let ratio_db = 20.0 * (max_rms / clean_rms.max(1e-5)).log10();
        assert!(
            ratio_db <= 10.0,
            "Max preset '{}' RMS is {:.1} dB louder than Clean baseline (max={:.4}, clean={:.4}, min '{}'={:.4})",
            max_name,
            ratio_db,
            max_rms,
            clean_rms,
            min_name,
            min_rms
        );
    }
}
