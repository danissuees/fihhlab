use crate::types::{flush_denormal, midi_to_freq, ChordQuality, STRUM_STRINGS};

pub struct OmnichordSynth {
    pub root_midi: i32,
    pub quality: ChordQuality,
    pub chord_held: bool,
    pub chord_env: f32,
    pub chord_phases_a: [f32; 4],
    pub chord_phases_b: [f32; 4],
    pub string_envs: [f32; STRUM_STRINGS],
    pub string_phases_a: [f32; STRUM_STRINGS],
    pub string_phases_b: [f32; STRUM_STRINGS],
    pub volume: f32,
    pub release_speed: f32,
    pub color: f32,
    pub detune: f32,
    pub lp_state: f32,
}

impl OmnichordSynth {
    pub fn new() -> Self {
        Self {
            root_midi: 60,
            quality: ChordQuality::Major,
            chord_held: false,
            chord_env: 0.0,
            chord_phases_a: [0.0; 4],
            chord_phases_b: [0.0; 4],
            string_envs: [0.0; STRUM_STRINGS],
            string_phases_a: [0.0; STRUM_STRINGS],
            string_phases_b: [0.0; STRUM_STRINGS],
            volume: 0.45,
            release_speed: 0.00014,
            color: 0.55,
            detune: 0.25,
            lp_state: 0.0,
        }
    }

    #[inline(always)]
    pub fn process(&mut self, sample_rate: f32) -> f32 {
        let target_chord = if self.chord_held { 1.0 } else { 0.0 };
        let chord_coeff = if target_chord > self.chord_env { 0.003 } else { 0.0004 };
        self.chord_env = flush_denormal(self.chord_env + (target_chord - self.chord_env) * chord_coeff);

        let intervals = self.quality.intervals();
        let detune_ratio = 1.0 + (self.detune * 0.0085);
        let mut chord_sum = 0.0f32;

        if self.chord_env > 0.0001 {
            for idx in 0..4 {
                let deg = intervals[idx % intervals.len()];
                let octave_shift = if idx == 3 && intervals.len() == 3 { 12 } else { 0 };
                let freq = midi_to_freq(self.root_midi - 12 + deg + octave_shift);

                self.chord_phases_a[idx] += freq / sample_rate;
                if self.chord_phases_a[idx] >= 1.0 {
                    self.chord_phases_a[idx] -= 1.0;
                }

                self.chord_phases_b[idx] += (freq * detune_ratio) / sample_rate;
                if self.chord_phases_b[idx] >= 1.0 {
                    self.chord_phases_b[idx] -= 1.0;
                }

                let pa = self.chord_phases_a[idx];
                let pb = self.chord_phases_b[idx];
                let tri_a = 1.0 - 4.0 * (pa - 0.5).abs();
                let tri_b = 1.0 - 4.0 * (pb - 0.5).abs();
                let saw = 2.0 * pa - 1.0;
                chord_sum += (tri_a * 0.48 + tri_b * 0.34 + saw * 0.18) * 0.24;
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

                self.string_phases_a[s] += freq / sample_rate;
                if self.string_phases_a[s] >= 1.0 {
                    self.string_phases_a[s] -= 1.0;
                }

                self.string_phases_b[s] += (freq * detune_ratio) / sample_rate;
                if self.string_phases_b[s] >= 1.0 {
                    self.string_phases_b[s] -= 1.0;
                }

                let pa = self.string_phases_a[s];
                let pb = self.string_phases_b[s];
                let bell_a = (pa * std::f32::consts::TAU).sin() * 0.65 + (1.0 - 4.0 * (pa - 0.5).abs()) * 0.35;
                let bell_b = (pb * std::f32::consts::TAU).sin() * 0.65 + (1.0 - 4.0 * (pb - 0.5).abs()) * 0.35;
                harp_sum += (bell_a * 0.6 + bell_b * 0.4) * env * 0.22;

                self.string_envs[s] = flush_denormal(env * (1.0 - self.release_speed));
            }
        }

        let raw = (chord_sum + harp_sum) * self.volume * 1.4;
        // Filtro paso-bajo controlado por el encoder COLOR (de cálido tipo cinta a brillante)
        let cutoff_alpha = (0.04 + self.color.clamp(0.0, 1.0) * 0.72).clamp(0.04, 0.85);
        self.lp_state = flush_denormal(self.lp_state + cutoff_alpha * (raw - self.lp_state));
        self.lp_state.tanh()
    }
}