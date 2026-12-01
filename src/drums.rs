use crate::types::flush_denormal;
use std::f32::consts::TAU;

pub const DRUM_VOICES: usize = 6;
pub const DRUM_STEPS: usize = 32; // 2 compases de 16 pasos
pub const DRUM_BANKS: usize = 4;  // Patrones A, B, C, D por canción

pub const DRUM_VOICE_NAMES: [&str; DRUM_VOICES] = [
    "KICK",
    "SNARE",
    "CHH",
    "OHH",
    "TOM",
    "RIM",
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrumClip {
    pub track: usize,
    pub start_bar: usize,
    pub length_bars: usize,
    pub pattern_slot: usize, // 0 = A, 1 = B, 2 = C, 3 = D
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DrumPreset {
    // INDIE / ALT
    IndieRock,
    SurfGarage,
    PostPunk,
    MidwestEmo,
    DreamPop,
    // LO-FI / CHILL
    LofiBoomBap,
    DustyVinyl,
    Chillhop,
    BedroomPop,
    // ROCK / PUNK
    ClassicRock,
    PopPunk,
    GrungeStoner,
    HardRock,
    // METAL
    HeavyMetal,
    ThrashDbeat,
    MetalBreakdown,
    // GROOVE / ELECTRONIC
    FunkGroove,
    FourOnFloor,
}

impl DrumPreset {
    pub const ALL: [DrumPreset; 18] = [
        DrumPreset::IndieRock,
        DrumPreset::SurfGarage,
        DrumPreset::PostPunk,
        DrumPreset::MidwestEmo,
        DrumPreset::DreamPop,
        DrumPreset::LofiBoomBap,
        DrumPreset::DustyVinyl,
        DrumPreset::Chillhop,
        DrumPreset::BedroomPop,
        DrumPreset::ClassicRock,
        DrumPreset::PopPunk,
        DrumPreset::GrungeStoner,
        DrumPreset::HardRock,
        DrumPreset::HeavyMetal,
        DrumPreset::ThrashDbeat,
        DrumPreset::MetalBreakdown,
        DrumPreset::FunkGroove,
        DrumPreset::FourOnFloor,
    ];

    pub fn genre(&self) -> &'static str {
        match self {
            DrumPreset::IndieRock
            | DrumPreset::SurfGarage
            | DrumPreset::PostPunk
            | DrumPreset::MidwestEmo
            | DrumPreset::DreamPop => "INDIE",
            DrumPreset::LofiBoomBap
            | DrumPreset::DustyVinyl
            | DrumPreset::Chillhop
            | DrumPreset::BedroomPop => "LO-FI",
            DrumPreset::ClassicRock
            | DrumPreset::PopPunk
            | DrumPreset::GrungeStoner
            | DrumPreset::HardRock => "ROCK",
            DrumPreset::HeavyMetal
            | DrumPreset::ThrashDbeat
            | DrumPreset::MetalBreakdown => "METAL",
            DrumPreset::FunkGroove | DrumPreset::FourOnFloor => "GROOVE",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            DrumPreset::IndieRock => "INDIE ROCK",
            DrumPreset::SurfGarage => "SURF GARAGE",
            DrumPreset::PostPunk => "POST-PUNK",
            DrumPreset::MidwestEmo => "MIDWEST EMO",
            DrumPreset::DreamPop => "DREAM POP",
            DrumPreset::LofiBoomBap => "BOOM BAP",
            DrumPreset::DustyVinyl => "DUSTY VINYL",
            DrumPreset::Chillhop => "CHILLHOP",
            DrumPreset::BedroomPop => "BEDROOM POP",
            DrumPreset::ClassicRock => "CLASSIC ROCK",
            DrumPreset::PopPunk => "POP PUNK",
            DrumPreset::GrungeStoner => "GRUNGE",
            DrumPreset::HardRock => "HARD ROCK",
            DrumPreset::HeavyMetal => "HEAVY METAL",
            DrumPreset::ThrashDbeat => "THRASH / D-BEAT",
            DrumPreset::MetalBreakdown => "BREAKDOWN",
            DrumPreset::FunkGroove => "FUNK GROOVE",
            DrumPreset::FourOnFloor => "4-ON-FLOOR",
        }
    }

    pub fn pattern(&self) -> [[u8; DRUM_STEPS]; DRUM_VOICES] {
        let mut p = [[0u8; DRUM_STEPS]; DRUM_VOICES];
        match self {
            DrumPreset::IndieRock => {
                p[0] = [3,0,0,0, 0,0,2,0, 3,0,0,2, 0,0,0,0,  3,0,0,0, 0,0,2,0, 3,0,2,0, 0,2,0,0];
                p[1] = [0,0,0,0, 3,0,0,1, 0,0,0,0, 3,0,0,0,  0,0,0,0, 3,0,0,1, 0,0,0,0, 3,0,2,1];
                p[2] = [2,0,2,0, 2,0,2,0, 2,0,2,0, 2,0,0,0,  2,0,2,0, 2,0,2,0, 2,0,2,0, 2,0,0,0];
                p[3] = [0,0,0,0, 0,0,0,0, 0,0,0,0, 0,0,2,0,  0,0,0,0, 0,0,0,0, 0,0,0,0, 0,0,2,0];
            }
            DrumPreset::SurfGarage => {
                p[0] = [3,0,2,0, 3,0,2,0, 3,0,2,0, 3,0,0,0,  3,0,2,0, 3,0,2,0, 3,0,2,0, 3,0,2,0];
                p[1] = [0,0,0,0, 3,0,0,0, 0,0,0,0, 3,0,3,3,  0,0,0,0, 3,0,0,0, 0,0,0,0, 3,3,3,0];
                p[2] = [2,2,2,2, 2,2,2,2, 2,2,2,2, 2,2,0,0,  2,2,2,2, 2,2,2,2, 2,2,2,2, 2,0,0,0];
                p[4] = [0,0,0,0, 0,0,0,0, 0,0,0,0, 0,0,2,2,  0,0,0,0, 0,0,0,0, 0,0,0,0, 0,2,2,2];
            }
            DrumPreset::PostPunk => {
                p[0] = [3,0,0,0, 3,0,0,0, 3,0,0,0, 3,0,2,0,  3,0,0,0, 3,0,0,0, 3,0,0,0, 3,0,0,0];
                p[1] = [0,0,0,0, 3,0,0,0, 0,0,0,0, 3,0,0,0,  0,0,0,0, 3,0,0,0, 0,0,2,0, 3,0,2,0];
                p[2] = [3,1,2,1, 3,1,2,1, 3,1,2,1, 3,1,2,1,  3,1,2,1, 3,1,2,1, 3,1,2,1, 3,1,0,0];
                p[3] = [0,0,0,0, 0,0,0,0, 0,0,0,0, 0,0,0,0,  0,0,0,0, 0,0,0,0, 0,0,0,0, 0,0,2,0];
            }
            DrumPreset::MidwestEmo => {
                p[0] = [3,0,0,2, 0,0,0,0, 2,0,3,0, 0,0,0,0,  3,0,0,0, 0,2,0,0, 3,0,0,2, 0,0,0,0];
                p[1] = [0,0,0,0, 3,0,0,1, 0,1,0,0, 3,0,2,0,  0,0,0,0, 3,0,0,0, 0,1,0,0, 3,0,2,1];
                p[2] = [2,0,2,0, 2,0,2,0, 2,0,2,0, 2,0,2,0,  2,0,2,0, 2,0,2,0, 2,0,2,0, 2,0,0,0];
                p[5] = [0,0,2,0, 0,0,0,0, 0,0,0,2, 0,0,0,0,  0,0,2,0, 0,0,0,2, 0,0,0,0, 0,0,2,0];
            }
            DrumPreset::DreamPop => {
                p[0] = [3,0,0,0, 0,0,0,2, 0,0,3,0, 0,0,0,0,  3,0,0,0, 0,0,0,2, 0,0,3,0, 0,2,0,0];
                p[1] = [0,0,0,0, 3,0,0,0, 0,0,0,0, 3,0,0,0,  0,0,0,0, 3,0,0,0, 0,0,0,0, 3,0,0,0];
                p[2] = [1,0,2,0, 1,0,2,0, 1,0,2,0, 1,0,2,0,  1,0,2,0, 1,0,2,0, 1,0,2,0, 1,0,0,0];
                p[3] = [0,0,0,0, 0,0,0,0, 0,0,0,0, 0,0,0,0,  0,0,0,0, 0,0,0,0, 0,0,0,0, 0,0,2,0];
                p[4] = [0,0,0,0, 0,0,0,0, 0,0,0,0, 0,0,2,1,  0,0,0,0, 0,0,0,0, 0,0,0,0, 0,0,1,0];
            }
            DrumPreset::LofiBoomBap => {
                p[0] = [3,0,0,0, 0,0,0,2, 0,0,3,0, 0,2,0,0,  3,0,0,0, 0,0,0,2, 0,2,3,0, 0,0,0,0];
                p[1] = [0,0,0,0, 3,0,0,0, 0,1,0,0, 3,0,0,1,  0,0,0,0, 3,0,0,0, 0,0,0,0, 3,0,1,0];
                p[2] = [2,0,1,0, 2,0,1,0, 2,0,1,0, 2,0,1,0,  2,0,1,0, 2,0,1,0, 2,0,1,0, 2,0,0,0];
                p[5] = [0,0,0,1, 0,0,0,0, 0,0,0,1, 0,0,0,0,  0,0,0,1, 0,0,0,0, 0,0,0,0, 0,0,2,0];
            }
            DrumPreset::DustyVinyl => {
                p[0] = [3,0,0,0, 0,0,0,0, 0,2,3,0, 0,0,0,0,  3,0,0,0, 0,0,0,2, 0,0,3,0, 0,0,0,0];
                p[5] = [0,0,0,0, 3,0,0,0, 0,0,0,0, 3,0,0,0,  0,0,0,0, 3,0,0,0, 0,0,0,0, 3,0,1,0];
                p[2] = [1,0,2,0, 1,0,2,0, 1,0,2,0, 1,0,2,0,  1,0,2,0, 1,0,2,0, 1,0,2,0, 1,0,2,0];
            }
            DrumPreset::Chillhop => {
                p[0] = [3,0,0,2, 0,0,0,0, 0,0,3,0, 0,0,2,0,  3,0,0,0, 0,0,2,0, 0,0,3,0, 0,0,0,0];
                p[1] = [0,0,0,0, 3,0,0,0, 0,0,0,0, 3,0,0,1,  0,0,0,0, 3,0,0,0, 0,1,0,0, 3,0,0,0];
                p[2] = [2,1,2,1, 2,1,2,1, 2,1,2,1, 2,1,2,1,  2,1,2,1, 2,1,2,1, 2,1,2,1, 2,1,0,0];
                p[3] = [0,0,0,0, 0,0,0,0, 0,0,0,0, 0,0,0,0,  0,0,0,0, 0,0,0,0, 0,0,0,0, 0,0,2,0];
            }
            DrumPreset::BedroomPop => {
                p[0] = [3,0,0,0, 0,0,3,0, 0,0,3,0, 0,0,0,0,  3,0,0,0, 0,0,3,0, 0,0,3,0, 0,2,0,0];
                p[5] = [0,0,0,0, 3,0,0,0, 0,0,0,0, 3,0,0,0,  0,0,0,0, 3,0,0,0, 0,0,0,0, 3,0,0,0];
                p[2] = [2,0,2,0, 2,0,2,0, 2,0,2,0, 2,0,2,0,  2,0,2,0, 2,0,2,0, 2,0,2,0, 2,0,2,0];
            }
            DrumPreset::ClassicRock => {
                p[0] = [3,0,0,0, 0,0,0,0, 3,0,3,0, 0,0,0,0,  3,0,0,0, 0,0,0,0, 3,0,3,0, 0,0,0,0];
                p[1] = [0,0,0,0, 3,0,0,0, 0,0,0,0, 3,0,0,0,  0,0,0,0, 3,0,0,0, 0,0,0,0, 3,0,2,2];
                p[2] = [3,0,2,0, 3,0,2,0, 3,0,2,0, 3,0,2,0,  3,0,2,0, 3,0,2,0, 3,0,2,0, 3,0,0,0];
                p[4] = [0,0,0,0, 0,0,0,0, 0,0,0,0, 0,0,0,0,  0,0,0,0, 0,0,0,0, 0,0,0,0, 0,0,2,2];
            }
            DrumPreset::PopPunk => {
                p[0] = [3,0,0,0, 0,0,3,0, 3,0,3,0, 0,0,0,0,  3,0,0,0, 0,0,3,0, 3,0,3,0, 0,0,0,0];
                p[1] = [0,0,0,0, 3,0,0,0, 0,0,0,0, 3,0,0,0,  0,0,0,0, 3,0,0,0, 0,0,0,0, 3,0,3,3];
                p[3] = [3,0,2,0, 3,0,2,0, 3,0,2,0, 3,0,2,0,  3,0,2,0, 3,0,2,0, 3,0,2,0, 3,0,0,0];
            }
            DrumPreset::GrungeStoner => {
                p[0] = [3,0,0,2, 0,0,3,0, 0,0,3,0, 0,0,0,0,  3,0,0,2, 0,0,3,0, 0,2,3,0, 0,0,0,0];
                p[1] = [0,0,0,0, 3,0,0,0, 0,0,0,0, 3,0,0,2,  0,0,0,0, 3,0,0,0, 0,0,0,0, 3,0,2,0];
                p[3] = [3,0,2,0, 3,0,2,0, 3,0,2,0, 3,0,2,0,  3,0,2,0, 3,0,2,0, 3,0,2,0, 3,0,0,0];
                p[4] = [0,0,0,0, 0,0,0,0, 0,0,0,0, 0,0,0,2,  0,0,0,0, 0,0,0,0, 0,0,0,0, 0,0,2,2];
            }
            DrumPreset::HardRock => {
                p[0] = [3,0,2,0, 0,0,0,0, 3,0,3,0, 0,0,0,0,  3,0,2,0, 0,0,0,0, 3,0,3,0, 0,2,0,0];
                p[1] = [0,0,0,0, 3,0,0,0, 0,0,0,0, 3,0,0,0,  0,0,0,0, 3,0,0,0, 0,0,0,0, 3,0,3,0];
                p[2] = [3,0,2,0, 3,0,2,0, 3,0,2,0, 3,0,2,0,  3,0,2,0, 3,0,2,0, 3,0,2,0, 3,0,0,0];
                p[3] = [0,0,0,0, 0,0,0,0, 0,0,0,0, 0,0,0,0,  0,0,0,0, 0,0,0,0, 0,0,0,0, 0,0,3,0];
            }
            DrumPreset::HeavyMetal => {
                p[0] = [3,2,3,2, 3,2,3,2, 3,2,3,2, 3,2,3,2,  3,2,3,2, 3,2,3,2, 3,2,3,2, 3,2,3,2];
                p[1] = [0,0,0,0, 3,0,0,0, 0,0,0,0, 3,0,0,0,  0,0,0,0, 3,0,0,0, 0,0,0,0, 3,0,3,3];
                p[2] = [3,0,2,0, 3,0,2,0, 3,0,2,0, 3,0,2,0,  3,0,2,0, 3,0,2,0, 3,0,2,0, 3,0,0,0];
                p[4] = [0,0,0,0, 0,0,0,0, 0,0,0,0, 0,0,0,0,  0,0,0,0, 0,0,0,0, 0,0,0,0, 0,0,3,3];
            }
            DrumPreset::ThrashDbeat => {
                p[0] = [3,0,0,2, 0,0,3,0, 3,0,0,2, 0,0,3,0,  3,0,0,2, 0,0,3,0, 3,0,0,2, 0,0,0,0];
                p[1] = [0,0,3,0, 0,0,3,0, 0,0,3,0, 0,0,3,0,  0,0,3,0, 0,0,3,0, 0,0,3,0, 3,3,3,3];
                p[3] = [3,0,3,0, 3,0,3,0, 3,0,3,0, 3,0,3,0,  3,0,3,0, 3,0,3,0, 3,0,3,0, 3,0,0,0];
            }
            DrumPreset::MetalBreakdown => {
                p[0] = [3,0,3,0, 0,0,3,3, 0,0,3,0, 0,0,3,0,  3,0,3,0, 0,0,3,3, 0,0,3,0, 3,3,0,0];
                p[1] = [0,0,0,0, 0,0,0,0, 3,0,0,0, 0,0,0,0,  0,0,0,0, 0,0,0,0, 3,0,0,0, 0,0,3,3];
                p[3] = [3,0,0,0, 3,0,0,0, 3,0,0,0, 3,0,0,0,  3,0,0,0, 3,0,0,0, 3,0,0,0, 3,0,0,0];
                p[4] = [0,0,0,0, 0,0,0,0, 0,0,0,0, 0,0,0,0,  0,0,0,0, 0,0,0,0, 0,0,0,0, 0,0,3,3];
            }
            DrumPreset::FunkGroove => {
                p[0] = [3,0,0,0, 0,0,2,0, 0,0,3,2, 0,0,0,0,  3,0,0,0, 0,0,2,0, 0,0,3,0, 0,2,0,0];
                p[1] = [0,0,0,0, 3,0,0,1, 0,1,0,0, 3,0,0,1,  0,0,0,0, 3,0,0,1, 0,1,0,0, 3,0,2,0];
                p[2] = [2,2,2,2, 2,2,2,2, 2,2,2,2, 2,2,0,0,  2,2,2,2, 2,2,2,2, 2,2,2,2, 2,2,0,0];
                p[3] = [0,0,0,0, 0,0,0,0, 0,0,0,0, 0,0,2,0,  0,0,0,0, 0,0,0,0, 0,0,0,0, 0,0,2,0];
            }
            DrumPreset::FourOnFloor => {
                p[0] = [3,0,0,0, 3,0,0,0, 3,0,0,0, 3,0,0,0,  3,0,0,0, 3,0,0,0, 3,0,0,0, 3,0,0,0];
                p[1] = [0,0,0,0, 3,0,0,0, 0,0,0,0, 3,0,0,0,  0,0,0,0, 3,0,0,0, 0,0,0,0, 3,0,0,2];
                p[2] = [1,0,0,0, 1,0,0,0, 1,0,0,0, 1,0,0,0,  1,0,0,0, 1,0,0,0, 1,0,0,0, 1,0,0,0];
                p[3] = [0,0,3,0, 0,0,3,0, 0,0,3,0, 0,0,3,0,  0,0,3,0, 0,0,3,0, 0,0,3,0, 0,0,3,0];
            }
        }
        p
    }
}

pub struct LoFiAcousticDrums {
    pub patterns: [[[u8; DRUM_STEPS]; DRUM_VOICES]; DRUM_BANKS],
    pub active_slot: usize,
    pub lofi_tone: f32,
    pub swing: f32,
    pub volume: f32,

    kick_env: f32,
    kick_phase: f32,
    kick_vel: f32,

    snare_env: f32,
    snare_tone_phase: f32,
    snare_vel: f32,

    chh_env: f32,
    chh_vel: f32,

    ohh_env: f32,
    ohh_vel: f32,

    tom_env: f32,
    tom_phase: f32,
    tom_vel: f32,

    rim_env: f32,
    rim_phase: f32,
    rim_vel: f32,

    rng_state: u32,
    hp_prev_in: f32,
    hp_prev_out: f32,
    lp_state: f32,
}

impl LoFiAcousticDrums {
    pub fn new() -> Self {
        let mut patterns = [[[0u8; DRUM_STEPS]; DRUM_VOICES]; DRUM_BANKS];
        patterns[0] = DrumPreset::IndieRock.pattern();
        patterns[1] = DrumPreset::ClassicRock.pattern();
        patterns[2] = DrumPreset::LofiBoomBap.pattern();
        patterns[3] = DrumPreset::HeavyMetal.pattern();

        Self {
            patterns,
            active_slot: 0,
            lofi_tone: 0.55,
            swing: 0.06,
            volume: 0.85,
            kick_env: 0.0,
            kick_phase: 0.0,
            kick_vel: 0.0,
            snare_env: 0.0,
            snare_tone_phase: 0.0,
            snare_vel: 0.0,
            chh_env: 0.0,
            chh_vel: 0.0,
            ohh_env: 0.0,
            ohh_vel: 0.0,
            tom_env: 0.0,
            tom_phase: 0.0,
            tom_vel: 0.0,
            rim_env: 0.0,
            rim_phase: 0.0,
            rim_vel: 0.0,
            rng_state: 0x1234_5678,
            hp_prev_in: 0.0,
            hp_prev_out: 0.0,
            lp_state: 0.0,
        }
    }

    #[inline(always)]
    fn next_noise(&mut self) -> f32 {
        self.rng_state ^= self.rng_state << 13;
        self.rng_state ^= self.rng_state >> 17;
        self.rng_state ^= self.rng_state << 5;
        ((self.rng_state & 0xFFFF) as f32 / 32768.0) - 1.0
    }

    #[inline(always)]
    pub fn trigger_voice(&mut self, voice: usize, vel_level: u8) {
        if vel_level == 0 {
            return;
        }
        let vel = match vel_level {
            1 => 0.38,
            2 => 0.72,
            _ => 1.0,
        };
        match voice {
            0 => {
                self.kick_env = 1.0;
                self.kick_phase = 0.0;
                self.kick_vel = vel;
            }
            1 => {
                self.snare_env = 1.0;
                self.snare_tone_phase = 0.0;
                self.snare_vel = vel;
            }
            2 => {
                self.chh_env = 1.0;
                self.chh_vel = vel;
                self.ohh_env *= 0.15;
            }
            3 => {
                self.ohh_env = 1.0;
                self.ohh_vel = vel;
            }
            4 => {
                self.tom_env = 1.0;
                self.tom_phase = 0.0;
                self.tom_vel = vel;
            }
            5 => {
                self.rim_env = 1.0;
                self.rim_phase = 0.0;
                self.rim_vel = vel;
            }
            _ => {}
        }
    }

    #[inline(always)]
    pub fn process(&mut self, sample_rate: f32) -> f32 {
        let noise = self.next_noise();
        let hp_noise = 0.90 * (self.hp_prev_out + noise - self.hp_prev_in);
        self.hp_prev_in = noise;
        self.hp_prev_out = hp_noise;

        let mut mix = 0.0f32;

        if self.kick_env > 0.0001 {
            let freq = 46.0 + 105.0 * self.kick_env.powf(3.0);
            self.kick_phase += (freq * TAU) / sample_rate;
            if self.kick_phase > TAU {
                self.kick_phase -= TAU;
            }
            let click = if self.kick_env > 0.92 { noise * 0.25 } else { 0.0 };
            let body = (self.kick_phase.sin() * 1.4).tanh();
            mix += (body + click) * self.kick_env * self.kick_vel * 0.95;
            self.kick_env = flush_denormal(self.kick_env * (1.0 - 11.5 / sample_rate));
        }

        if self.snare_env > 0.0001 {
            let tone_f = 165.0 + 45.0 * self.snare_env;
            self.snare_tone_phase += (tone_f * TAU) / sample_rate;
            if self.snare_tone_phase > TAU {
                self.snare_tone_phase -= TAU;
            }
            let shell = self.snare_tone_phase.sin() * self.snare_env.powf(1.8) * 0.45;
            let wires = hp_noise * self.snare_env.powf(1.1) * 0.65;
            mix += (shell + wires) * self.snare_vel * 0.85;
            self.snare_env = flush_denormal(self.snare_env * (1.0 - 14.0 / sample_rate));
        }

        if self.chh_env > 0.0001 {
            mix += hp_noise * self.chh_env * self.chh_vel * 0.42;
            self.chh_env = flush_denormal(self.chh_env * (1.0 - 42.0 / sample_rate));
        }

        if self.ohh_env > 0.0001 {
            mix += hp_noise * self.ohh_env * self.ohh_vel * 0.44;
            self.ohh_env = flush_denormal(self.ohh_env * (1.0 - 7.5 / sample_rate));
        }

        if self.tom_env > 0.0001 {
            let freq = 88.0 + 42.0 * self.tom_env.powf(2.0);
            self.tom_phase += (freq * TAU) / sample_rate;
            if self.tom_phase > TAU {
                self.tom_phase -= TAU;
            }
            mix += self.tom_phase.sin() * self.tom_env * self.tom_vel * 0.68;
            self.tom_env = flush_denormal(self.tom_env * (1.0 - 10.0 / sample_rate));
        }

        if self.rim_env > 0.0001 {
            self.rim_phase += (430.0 * TAU) / sample_rate;
            if self.rim_phase > TAU {
                self.rim_phase -= TAU;
            }
            let wood = (self.rim_phase.sin() + (self.rim_phase * 2.3).sin() * 0.5) * 0.6;
            mix += (wood + noise * 0.25) * self.rim_env * self.rim_vel * 0.55;
            self.rim_env = flush_denormal(self.rim_env * (1.0 - 38.0 / sample_rate));
        }

        let cutoff = 0.08 + self.lofi_tone * 0.52;
        self.lp_state = flush_denormal(self.lp_state + cutoff * (mix - self.lp_state));
        (self.lp_state * self.volume * 1.15).tanh()
    }
}