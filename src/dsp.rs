use crate::types::{flush_denormal, TrackFxSettings};
use std::f32::consts::PI;

pub struct TrackChannelDsp {
    pub settings: TrackFxSettings,
    chip_pre_lp: f32,
    chip_post_lp: f32,
    chip_hold: f32,
    chip_phase: f32,
    delay_buf: Vec<f32>,
    delay_write_idx: usize,
    delay_lp_state: f32,
    comb_bufs: [Vec<f32>; 4],
    comb_idx: [usize; 4],
    comb_lp: [f32; 4],
    allpass_bufs: [Vec<f32>; 2],
    allpass_idx: [usize; 2],
}

impl TrackChannelDsp {
    pub fn new(sr: usize) -> Self {
        let base_combs = [0.0253, 0.0311, 0.0373, 0.0437];
        let comb_bufs = base_combs.map(|t| vec![0.0; ((sr as f32 * t * 2.0) as usize).max(1)]);
        let allpass_bufs = [
            vec![0.0; ((sr as f32 * 0.0051) as usize).max(1)],
            vec![0.0; ((sr as f32 * 0.0017) as usize).max(1)],
        ];

        Self {
            settings: TrackFxSettings::default(),
            chip_pre_lp: 0.0,
            chip_post_lp: 0.0,
            chip_hold: 0.0,
            chip_phase: 0.0,
            delay_buf: vec![0.0; sr * 3],
            delay_write_idx: 0,
            delay_lp_state: 0.0,
            comb_bufs,
            comb_idx: [0; 4],
            comb_lp: [0.0; 4],
            allpass_bufs,
            allpass_idx: [0; 2],
        }
    }

    #[inline(always)]
    pub fn process(&mut self, input: f32, sr: f32, bpm: f32) -> f32 {
        let mut sig = input;

        // 1. MICROCHIP (DAC anti-aliasing + sample-rate fraccional + cuantización 8-bit)
        if self.settings.chip_enabled && self.settings.chip_mix > 0.001 {
            let crush = self.settings.chip_crush.clamp(0.0, 1.0);
            let virtual_sr = 24000.0 * (0.068f32).powf(crush);
            let pre_alpha = ((virtual_sr * 1.4) / sr).clamp(0.06, 0.92);
            self.chip_pre_lp = flush_denormal(self.chip_pre_lp + (sig - self.chip_pre_lp) * pre_alpha);

            self.chip_phase += virtual_sr / sr;
            if self.chip_phase >= 1.0 {
                self.chip_phase -= 1.0;
                let driven = (self.chip_pre_lp * (1.2 + crush * 1.4)).tanh();
                let levels = 32.0 * (0.16f32).powf(crush);
                self.chip_hold = (driven * levels).round() / levels;
            }

            let post_alpha = (0.55 - crush * 0.25).clamp(0.22, 0.65);
            self.chip_post_lp = flush_denormal(self.chip_post_lp + (self.chip_hold - self.chip_post_lp) * post_alpha);

            sig = sig * (1.0 - self.settings.chip_mix) + self.chip_post_lp * self.settings.chip_mix;
        }

        // 2. Delay por pista
        let d_len = self.delay_buf.len();
        let beat_secs = 60.0 / bpm.max(40.0);
        let delay_secs = beat_secs * self.settings.delay_div.beat_multiplier();
        let delay_samples = ((delay_secs * sr) as usize).clamp(1, d_len - 1);

        let read_idx = (self.delay_write_idx + d_len - delay_samples) % d_len;
        let delayed = self.delay_buf[read_idx];
        self.delay_lp_state = flush_denormal(self.delay_lp_state * 0.65 + delayed * 0.35);
        let feed_in = if self.settings.delay_enabled { sig } else { 0.0 };
        self.delay_buf[self.delay_write_idx] =
            flush_denormal((feed_in + self.delay_lp_state * self.settings.delay_fb).tanh());
        self.delay_write_idx = (self.delay_write_idx + 1) % d_len;

        if self.settings.delay_enabled && self.settings.delay_mix > 0.001 {
            sig = sig * (1.0 - self.settings.delay_mix) + self.delay_lp_state * self.settings.delay_mix;
        }

        // 3. Reverb por pista
        if self.settings.reverb_enabled && self.settings.reverb_mix > 0.001 {
            let (decay, damping, size_scale) = self.settings.reverb_type.params();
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

        sig * self.settings.volume
    }
}

pub struct MasterTapeDsp {
    pub enabled: bool,
    pub drive: f32,
    pub grain: f32,
    pub wow_phase: f32,
    pub rng_state: u32,
}

impl MasterTapeDsp {
    pub fn new() -> Self {
        Self {
            enabled: true,
            drive: 1.25,
            grain: 0.0,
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

        let norm = self.drive.tanh().max(0.1);
        let sat_l = (in_l * self.drive).tanh() / norm;
        let sat_r = (in_r * self.drive).tanh() / norm;

        let energy = (in_l.abs() + in_r.abs()) * 0.5;
        let grain = if self.grain > 0.0 && energy > 0.003 {
            self.next_noise() * self.grain * energy * 1.8
        } else {
            0.0
        };

        self.wow_phase += (2.0 * PI * 0.65) / sr;
        if self.wow_phase > 2.0 * PI {
            self.wow_phase -= 2.0 * PI;
        }
        let wow_mod = 1.0 - (self.wow_phase.sin() * 0.0025);

        ((sat_l + grain) * wow_mod, (sat_r + grain) * wow_mod)
    }
}