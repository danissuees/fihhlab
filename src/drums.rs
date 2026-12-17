use crate::types::flush_denormal;
use std::f32::consts::TAU;

pub const DRUM_VOICES: usize = 6;
pub const DRUM_STEPS: usize = 16; // 1 compas de 16 pasos
pub const DRUM_BANKS: usize = 4;  // Patrones A, B, C, D por canción

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrumKitMode {
    Lofi = 0,
    DryAcoustic = 1,
    Vintage70s = 2,
    Arena80s = 3,
    Tr808 = 4,
    Tr909 = 5,
    GaragePunk = 6,
    JazzBrush = 7,
    Industrial = 8,
}

impl DrumKitMode {
    pub const ALL: [DrumKitMode; 9] = [
        DrumKitMode::Lofi,
        DrumKitMode::DryAcoustic,
        DrumKitMode::Vintage70s,
        DrumKitMode::Arena80s,
        DrumKitMode::Tr808,
        DrumKitMode::Tr909,
        DrumKitMode::GaragePunk,
        DrumKitMode::JazzBrush,
        DrumKitMode::Industrial,
    ];

    pub fn label(self) -> &'static str {
        match self {
            DrumKitMode::Lofi => "LO-FI TAPE",
            DrumKitMode::DryAcoustic => "DRY ACOUSTIC",
            DrumKitMode::Vintage70s => "70S FUNK",
            DrumKitMode::Arena80s => "80S ARENA",
            DrumKitMode::Tr808 => "808 ELEC",
            DrumKitMode::Tr909 => "90S HOUSE",
            DrumKitMode::GaragePunk => "GARAGE PUNK",
            DrumKitMode::JazzBrush => "JAZZ BRUSH",
            DrumKitMode::Industrial => "INDUSTRIAL",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            DrumKitMode::Lofi => "LO-FI",
            DrumKitMode::DryAcoustic => "DRY",
            DrumKitMode::Vintage70s => "70S",
            DrumKitMode::Arena80s => "80S",
            DrumKitMode::Tr808 => "808",
            DrumKitMode::Tr909 => "909",
            DrumKitMode::GaragePunk => "GARAG",
            DrumKitMode::JazzBrush => "JAZZ",
            DrumKitMode::Industrial => "INDUS",
        }
    }

    pub fn from_u8(v: u8) -> Self {
        Self::ALL.get(v as usize).copied().unwrap_or(DrumKitMode::Lofi)
    }
}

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
    ShoegazeWall,
    MathRockSync,
    // LO-FI / CHILL
    LofiBoomBap,
    DustyVinyl,
    Chillhop,
    BedroomPop,
    JazzBrushes,
    TapeWobble,
    // ROCK / PUNK
    ClassicRock,
    PopPunk,
    GrungeStoner,
    HardRock,
    BluesShuffle,
    Alt90s,
    // METAL
    HeavyMetal,
    ThrashDbeat,
    MetalBreakdown,
    DoomSludge,
    BlastBeat,
    // GROOVE / ELECTRONIC
    FunkGroove,
    FourOnFloor,
    DiscoOctave,
    ReggaeOneDrop,
    // LATIN / FOLK
    BossaNova,
    NortenoPolka,
    CumbiaClasica,
    CumbiaSonidera,
    CumbiaColombiana,
}

impl DrumPreset {
    pub const ALL: [DrumPreset; 33] = [
        DrumPreset::IndieRock,
        DrumPreset::SurfGarage,
        DrumPreset::PostPunk,
        DrumPreset::MidwestEmo,
        DrumPreset::DreamPop,
        DrumPreset::ShoegazeWall,
        DrumPreset::MathRockSync,
        DrumPreset::LofiBoomBap,
        DrumPreset::DustyVinyl,
        DrumPreset::Chillhop,
        DrumPreset::BedroomPop,
        DrumPreset::JazzBrushes,
        DrumPreset::TapeWobble,
        DrumPreset::ClassicRock,
        DrumPreset::PopPunk,
        DrumPreset::GrungeStoner,
        DrumPreset::HardRock,
        DrumPreset::BluesShuffle,
        DrumPreset::Alt90s,
        DrumPreset::HeavyMetal,
        DrumPreset::ThrashDbeat,
        DrumPreset::MetalBreakdown,
        DrumPreset::DoomSludge,
        DrumPreset::BlastBeat,
        DrumPreset::FunkGroove,
        DrumPreset::FourOnFloor,
        DrumPreset::DiscoOctave,
        DrumPreset::ReggaeOneDrop,
        DrumPreset::BossaNova,
        DrumPreset::NortenoPolka,
        DrumPreset::CumbiaClasica,
        DrumPreset::CumbiaSonidera,
        DrumPreset::CumbiaColombiana,
    ];

    pub fn genre(&self) -> &'static str {
        match self {
            DrumPreset::IndieRock
            | DrumPreset::SurfGarage
            | DrumPreset::PostPunk
            | DrumPreset::MidwestEmo
            | DrumPreset::DreamPop
            | DrumPreset::ShoegazeWall
            | DrumPreset::MathRockSync => "INDIE",
            DrumPreset::LofiBoomBap
            | DrumPreset::DustyVinyl
            | DrumPreset::Chillhop
            | DrumPreset::BedroomPop
            | DrumPreset::JazzBrushes
            | DrumPreset::TapeWobble => "LO-FI",
            DrumPreset::ClassicRock
            | DrumPreset::PopPunk
            | DrumPreset::GrungeStoner
            | DrumPreset::HardRock
            | DrumPreset::BluesShuffle
            | DrumPreset::Alt90s => "ROCK",
            DrumPreset::HeavyMetal
            | DrumPreset::ThrashDbeat
            | DrumPreset::MetalBreakdown
            | DrumPreset::DoomSludge
            | DrumPreset::BlastBeat => "METAL",
            DrumPreset::FunkGroove
            | DrumPreset::FourOnFloor
            | DrumPreset::DiscoOctave
            | DrumPreset::ReggaeOneDrop => "GROOVE",
            DrumPreset::BossaNova
            | DrumPreset::NortenoPolka
            | DrumPreset::CumbiaClasica
            | DrumPreset::CumbiaSonidera
            | DrumPreset::CumbiaColombiana => "LATIN / FOLK",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            DrumPreset::IndieRock => "INDIE ROCK",
            DrumPreset::SurfGarage => "SURF GARAGE",
            DrumPreset::PostPunk => "POST-PUNK",
            DrumPreset::MidwestEmo => "MIDWEST EMO",
            DrumPreset::DreamPop => "DREAM POP",
            DrumPreset::ShoegazeWall => "SHOEGAZE WALL",
            DrumPreset::MathRockSync => "MATH SYNC",
            DrumPreset::LofiBoomBap => "BOOM BAP",
            DrumPreset::DustyVinyl => "DUSTY VINYL",
            DrumPreset::Chillhop => "CHILLHOP",
            DrumPreset::BedroomPop => "BEDROOM POP",
            DrumPreset::JazzBrushes => "JAZZ BRUSHES",
            DrumPreset::TapeWobble => "TAPE WOBBLE",
            DrumPreset::ClassicRock => "CLASSIC ROCK",
            DrumPreset::PopPunk => "POP PUNK",
            DrumPreset::GrungeStoner => "GRUNGE",
            DrumPreset::HardRock => "HARD ROCK",
            DrumPreset::BluesShuffle => "BLUES SHUFFLE",
            DrumPreset::Alt90s => "ALT 90S",
            DrumPreset::HeavyMetal => "HEAVY METAL",
            DrumPreset::ThrashDbeat => "THRASH / D-BEAT",
            DrumPreset::MetalBreakdown => "BREAKDOWN",
            DrumPreset::DoomSludge => "DOOM SLUDGE",
            DrumPreset::BlastBeat => "BLAST BEAT",
            DrumPreset::FunkGroove => "FUNK GROOVE",
            DrumPreset::FourOnFloor => "4-ON-FLOOR",
            DrumPreset::DiscoOctave => "DISCO OCTAVE",
            DrumPreset::ReggaeOneDrop => "REGGAE 1-DROP",
            DrumPreset::BossaNova => "BOSSA NOVA",
            DrumPreset::NortenoPolka => "NORTEÑO 2/4",
            DrumPreset::CumbiaClasica => "CLASSIC CUMBIA",
            DrumPreset::CumbiaSonidera => "CUMBIA SONIDERA",
            DrumPreset::CumbiaColombiana => "CUMBIA COLOMBIANA",
        }
    }

    pub fn pattern(&self) -> [[u8; DRUM_STEPS]; DRUM_VOICES] {
        let mut p = [[0u8; DRUM_STEPS]; DRUM_VOICES];
        match self {
            // === INDIE ===
            DrumPreset::IndieRock => {
                p[0] = [3,0,0,0, 0,0,2,0, 3,0,0,2, 0,0,0,0];
                p[1] = [0,0,0,0, 3,0,0,1, 0,0,0,0, 3,0,0,0];
                p[2] = [2,0,2,0, 2,0,2,0, 2,0,2,0, 2,0,0,0];
                p[3] = [0,0,0,0, 0,0,0,0, 0,0,0,0, 0,0,2,0];
            }
            DrumPreset::SurfGarage => {
                p[0] = [3,0,2,0, 3,0,2,0, 3,0,2,0, 3,0,0,0];
                p[1] = [0,0,0,0, 3,0,0,0, 0,0,0,0, 3,0,3,3];
                p[2] = [2,2,2,2, 2,2,2,2, 2,2,2,2, 2,2,0,0];
                p[4] = [0,0,0,0, 0,0,0,0, 0,0,0,0, 0,0,2,2];
            }
            DrumPreset::PostPunk => {
                p[0] = [3,0,0,0, 3,0,0,0, 3,0,0,0, 3,0,2,0];
                p[1] = [0,0,0,0, 3,0,0,0, 0,0,0,0, 3,0,0,0];
                p[2] = [3,1,2,1, 3,1,2,1, 3,1,2,1, 3,1,2,1];
                p[3] = [0,0,0,0, 0,0,0,0, 0,0,0,0, 0,0,0,0];
            }
            DrumPreset::MidwestEmo => {
                p[0] = [3,0,0,2, 0,0,0,0, 2,0,3,0, 0,0,0,0];
                p[1] = [0,0,0,0, 3,0,0,1, 0,1,0,0, 3,0,2,0];
                p[2] = [2,0,2,0, 2,0,2,0, 2,0,2,0, 2,0,2,0];
                p[5] = [0,0,2,0, 0,0,0,0, 0,0,0,2, 0,0,0,0];
            }
            DrumPreset::DreamPop => {
                p[0] = [3,0,0,0, 0,0,0,2, 0,0,3,0, 0,0,0,0];
                p[1] = [0,0,0,0, 3,0,0,0, 0,0,0,0, 3,0,0,0];
                p[2] = [1,0,2,0, 1,0,2,0, 1,0,2,0, 1,0,2,0];
                p[3] = [0,0,0,0, 0,0,0,0, 0,0,0,0, 0,0,0,0];
                p[4] = [0,0,0,0, 0,0,0,0, 0,0,0,0, 0,0,2,1];
            }
            DrumPreset::ShoegazeWall => {
                p[0] = [3,0,0,2, 0,0,3,0, 0,2,3,0, 0,0,2,0];
                p[1] = [0,0,0,0, 3,0,0,0, 0,0,0,0, 3,0,1,0];
                p[3] = [3,0,2,0, 2,0,2,0, 3,0,2,0, 2,0,2,0];
                p[4] = [0,0,0,0, 0,0,0,0, 0,0,0,0, 0,0,0,0];
            }
            DrumPreset::MathRockSync => {
                p[0] = [3,0,0,3, 0,0,2,0, 0,3,0,0, 2,0,0,0];
                p[1] = [0,0,3,0, 0,0,0,1, 3,0,0,0, 0,1,3,0];
                p[2] = [2,0,2,2, 0,2,2,0, 2,2,0,2, 2,0,2,0];
                p[5] = [0,2,0,0, 2,0,0,0, 0,0,2,0, 0,0,0,2];
            }

            // === LO-FI ===
            DrumPreset::LofiBoomBap => {
                p[0] = [3,0,0,0, 0,0,0,2, 0,0,3,0, 0,2,0,0];
                p[1] = [0,0,0,0, 3,0,0,0, 0,1,0,0, 3,0,0,1];
                p[2] = [2,0,1,0, 2,0,1,0, 2,0,1,0, 2,0,1,0];
                p[5] = [0,0,0,1, 0,0,0,0, 0,0,0,1, 0,0,0,0];
            }
            DrumPreset::DustyVinyl => {
                p[0] = [3,0,0,0, 0,0,0,0, 0,2,3,0, 0,0,0,0];
                p[5] = [0,0,0,0, 3,0,0,0, 0,0,0,0, 3,0,0,0];
                p[2] = [1,0,2,0, 1,0,2,0, 1,0,2,0, 1,0,2,0];
            }
            DrumPreset::Chillhop => {
                p[0] = [3,0,0,2, 0,0,0,0, 0,0,3,0, 0,0,2,0];
                p[1] = [0,0,0,0, 3,0,0,0, 0,0,0,0, 3,0,0,1];
                p[2] = [2,1,2,1, 2,1,2,1, 2,1,2,1, 2,1,2,1];
                p[3] = [0,0,0,0, 0,0,0,0, 0,0,0,0, 0,0,0,0];
            }
            DrumPreset::BedroomPop => {
                p[0] = [3,0,0,0, 0,0,3,0, 0,0,3,0, 0,0,0,0];
                p[5] = [0,0,0,0, 3,0,0,0, 0,0,0,0, 3,0,0,0];
                p[2] = [2,0,2,0, 2,0,2,0, 2,0,2,0, 2,0,2,0];
            }
            DrumPreset::JazzBrushes => {
                p[0] = [2,0,0,0, 0,0,2,0, 0,0,2,0, 0,0,0,2];
                p[1] = [0,0,1,0, 2,0,0,1, 0,0,1,0, 2,0,1,0];
                p[2] = [3,0,0,2, 3,0,0,2, 3,0,0,2, 3,0,0,2];
                p[3] = [0,0,0,0, 0,0,0,0, 0,0,0,0, 0,0,0,0];
            }
            DrumPreset::TapeWobble => {
                p[0] = [3,0,0,0, 0,0,0,0, 0,0,2,0, 0,0,0,2];
                p[5] = [0,0,0,0, 3,0,0,0, 0,0,0,0, 3,0,0,0];
                p[2] = [1,0,0,1, 0,0,2,0, 1,0,0,1, 0,0,2,0];
                p[4] = [0,0,0,0, 0,0,0,0, 0,0,0,0, 0,1,0,0];
            }

            // === ROCK ===
            DrumPreset::ClassicRock => {
                p[0] = [3,0,0,0, 0,0,0,0, 3,0,3,0, 0,0,0,0];
                p[1] = [0,0,0,0, 3,0,0,0, 0,0,0,0, 3,0,0,0];
                p[2] = [3,0,2,0, 3,0,2,0, 3,0,2,0, 3,0,2,0];
                p[4] = [0,0,0,0, 0,0,0,0, 0,0,0,0, 0,0,0,0];
            }
            DrumPreset::PopPunk => {
                p[0] = [3,0,0,0, 0,0,3,0, 3,0,3,0, 0,0,0,0];
                p[1] = [0,0,0,0, 3,0,0,0, 0,0,0,0, 3,0,0,0];
                p[3] = [3,0,2,0, 3,0,2,0, 3,0,2,0, 3,0,2,0];
            }
            DrumPreset::GrungeStoner => {
                p[0] = [3,0,0,2, 0,0,3,0, 0,0,3,0, 0,0,0,0];
                p[1] = [0,0,0,0, 3,0,0,0, 0,0,0,0, 3,0,0,2];
                p[3] = [3,0,2,0, 3,0,2,0, 3,0,2,0, 3,0,2,0];
                p[4] = [0,0,0,0, 0,0,0,0, 0,0,0,0, 0,0,0,2];
            }
            DrumPreset::HardRock => {
                p[0] = [3,0,2,0, 0,0,0,0, 3,0,3,0, 0,0,0,0];
                p[1] = [0,0,0,0, 3,0,0,0, 0,0,0,0, 3,0,0,0];
                p[2] = [3,0,2,0, 3,0,2,0, 3,0,2,0, 3,0,2,0];
                p[3] = [0,0,0,0, 0,0,0,0, 0,0,0,0, 0,0,0,0];
            }
            DrumPreset::BluesShuffle => {
                p[0] = [3,0,0,2, 0,0,0,0, 3,0,0,2, 0,0,0,0];
                p[1] = [0,0,0,0, 3,0,0,0, 0,0,0,0, 3,0,0,1];
                p[2] = [3,0,0,2, 3,0,0,2, 3,0,0,2, 3,0,0,2];
            }
            DrumPreset::Alt90s => {
                p[0] = [3,0,0,0, 0,0,2,3, 0,0,3,0, 0,0,0,0];
                p[1] = [0,0,0,0, 3,0,0,0, 0,1,0,0, 3,0,2,0];
                p[2] = [2,0,2,0, 2,0,2,0, 2,0,2,0, 2,0,0,0];
                p[3] = [0,0,0,0, 0,0,0,0, 0,0,0,0, 0,0,2,0];
            }

            // === METAL ===
            DrumPreset::HeavyMetal => {
                p[0] = [3,2,3,2, 3,2,3,2, 3,2,3,2, 3,2,3,2];
                p[1] = [0,0,0,0, 3,0,0,0, 0,0,0,0, 3,0,0,0];
                p[2] = [3,0,2,0, 3,0,2,0, 3,0,2,0, 3,0,2,0];
                p[4] = [0,0,0,0, 0,0,0,0, 0,0,0,0, 0,0,0,0];
            }
            DrumPreset::ThrashDbeat => {
                p[0] = [3,0,0,2, 0,0,3,0, 3,0,0,2, 0,0,3,0];
                p[1] = [0,0,3,0, 0,0,3,0, 0,0,3,0, 0,0,3,0];
                p[3] = [3,0,3,0, 3,0,3,0, 3,0,3,0, 3,0,3,0];
            }
            DrumPreset::MetalBreakdown => {
                p[0] = [3,0,3,0, 0,0,3,3, 0,0,3,0, 0,0,3,0];
                p[1] = [0,0,0,0, 0,0,0,0, 3,0,0,0, 0,0,0,0];
                p[3] = [3,0,0,0, 3,0,0,0, 3,0,0,0, 3,0,0,0];
                p[4] = [0,0,0,0, 0,0,0,0, 0,0,0,0, 0,0,0,0];
            }
            DrumPreset::DoomSludge => {
                p[0] = [3,0,0,0, 0,0,0,0, 3,0,3,0, 0,0,0,0];
                p[1] = [0,0,0,0, 0,0,0,0, 3,0,0,0, 0,0,0,0];
                p[3] = [3,0,0,0, 2,0,0,0, 3,0,0,0, 2,0,0,0];
                p[4] = [0,0,0,0, 0,0,0,0, 0,0,0,0, 0,0,2,3];
            }
            DrumPreset::BlastBeat => {
                p[0] = [3,0,3,0, 3,0,3,0, 3,0,3,0, 3,0,3,0];
                p[1] = [0,3,0,3, 0,3,0,3, 0,3,0,3, 0,3,0,3];
                p[2] = [3,0,3,0, 3,0,3,0, 3,0,3,0, 3,0,3,0];
            }

            // === GROOVE ===
            DrumPreset::FunkGroove => {
                p[0] = [3,0,0,0, 0,0,2,0, 0,0,3,2, 0,0,0,0];
                p[1] = [0,0,0,0, 3,0,0,1, 0,1,0,0, 3,0,0,1];
                p[2] = [2,2,2,2, 2,2,2,2, 2,2,2,2, 2,2,0,0];
                p[3] = [0,0,0,0, 0,0,0,0, 0,0,0,0, 0,0,2,0];
            }
            DrumPreset::FourOnFloor => {
                p[0] = [3,0,0,0, 3,0,0,0, 3,0,0,0, 3,0,0,0];
                p[1] = [0,0,0,0, 3,0,0,0, 0,0,0,0, 3,0,0,0];
                p[2] = [1,0,0,0, 1,0,0,0, 1,0,0,0, 1,0,0,0];
                p[3] = [0,0,3,0, 0,0,3,0, 0,0,3,0, 0,0,3,0];
            }
            DrumPreset::DiscoOctave => {
                p[0] = [3,0,0,0, 3,0,0,0, 3,0,0,0, 3,0,0,0];
                p[1] = [0,0,0,0, 3,0,0,0, 0,0,0,0, 3,0,0,0];
                p[2] = [2,2,0,0, 2,2,0,0, 2,2,0,0, 2,2,0,0];
                p[3] = [0,0,3,0, 0,0,3,0, 0,0,3,0, 0,0,3,0];
            }
            DrumPreset::ReggaeOneDrop => {
                p[0] = [0,0,0,0, 3,0,0,0, 0,0,0,0, 3,0,0,0];
                p[5] = [0,0,0,0, 3,0,0,0, 0,0,0,0, 3,0,1,0];
                p[2] = [2,0,2,0, 2,0,2,0, 2,0,2,0, 2,0,2,0];
                p[3] = [0,0,0,0, 0,0,0,0, 0,0,0,0, 0,0,0,0];
            }

            // === LATIN / FOLK ===
            DrumPreset::BossaNova => {
                p[0] = [3,0,0,2, 3,0,0,2, 3,0,0,2, 3,0,0,2];
                p[5] = [3,0,0,3, 0,0,3,0, 0,0,3,0, 0,3,0,0];
                p[2] = [2,2,2,2, 2,2,2,2, 2,2,2,2, 2,2,2,2];
            }
            DrumPreset::NortenoPolka => {
                p[0] = [3,0,0,0, 0,0,0,0, 3,0,0,0, 0,0,0,0];
                p[1] = [0,0,0,0, 3,0,0,0, 0,0,0,0, 3,0,0,0];
                p[2] = [2,0,3,0, 2,0,3,0, 2,0,3,0, 2,0,3,0];
                p[4] = [0,0,0,0, 0,0,0,0, 0,0,0,0, 0,0,0,0];
            }
            DrumPreset::CumbiaClasica => {
                // Classic Cumbia (Mexicana / Angeles Azules / Sonora Dinamita):
                // Pulsing bombo (1-2-3-4), guiro "TA . ta-ta TA . ta-ta", offbeat slap + conga tumbao (no rock snare!)
                p[0] = [3,0,0,0, 2,0,0,0, 3,0,0,0, 2,0,0,0];
                p[1] = [0,0,0,0, 0,0,0,0, 0,0,0,0, 0,0,0,0];
                p[2] = [3,0,2,2, 3,0,2,2, 3,0,2,2, 3,0,2,2];
                p[3] = [1,0,0,0, 1,0,0,0, 1,0,0,0, 1,0,0,0];
                p[4] = [0,0,0,2, 0,0,2,3, 0,0,0,2, 0,0,2,3];
                p[5] = [0,0,2,0, 0,0,3,0, 0,0,2,0, 0,0,3,0];
            }
            DrumPreset::CumbiaSonidera => {
                // Cumbia Sonidera / Rebajada:
                // Driving 4-on-floor bombo, sharp guiro "TA . ta-ta", quarter campana/rim, deep conga tumbao
                p[0] = [3,0,0,0, 3,0,0,0, 3,0,0,0, 3,0,0,0];
                p[1] = [0,0,0,0, 0,0,0,0, 0,0,0,0, 0,0,2,0];
                p[2] = [3,0,2,3, 3,0,2,3, 3,0,2,3, 3,0,2,3];
                p[3] = [2,0,0,0, 2,0,0,0, 2,0,0,0, 2,0,0,0];
                p[4] = [0,0,2,0, 0,0,2,3, 0,0,2,0, 0,0,2,3];
                p[5] = [3,0,0,0, 2,0,0,0, 3,0,0,0, 2,0,2,0];
            }
            DrumPreset::CumbiaColombiana => {
                // Traditional Colombian Cumbia (Sabanera):
                // Syncopated tambora, guacharaca "TA . ta-ta", steady offbeat llamador (&), alegre conga answer
                p[0] = [3,0,0,2, 0,0,2,0, 3,0,0,2, 0,0,2,0];
                p[1] = [0,0,0,0, 0,0,0,0, 0,0,0,0, 0,0,0,0];
                p[2] = [3,0,2,2, 3,0,2,2, 3,0,2,2, 3,0,2,2];
                p[3] = [1,0,0,0, 1,0,0,0, 1,0,0,0, 1,0,0,0];
                p[4] = [0,0,0,2, 0,0,3,2, 0,0,0,2, 0,0,3,2];
                p[5] = [0,0,3,0, 0,0,3,0, 0,0,3,0, 0,0,3,0];
            }
        }
        p
    }
}

pub struct LoFiAcousticDrums {
    pub patterns: [[[u8; DRUM_STEPS]; DRUM_VOICES]; DRUM_BANKS],
    pub active_slot: usize,
    pub kit_mode: DrumKitMode,
    pub lofi_tone: f32,
    pub swing: f32,
    pub volume: f32,

    kick_env: f32,
    kick_click_env: f32,
    kick_phase: f32,
    kick_vel: f32,
    kick_click_lp: f32,

    snare_env: f32,
    snare_body_env: f32,
    snare_crack_env: f32,
    snare_tone_phase: f32,
    snare_tone_phase2: f32,
    snare_vel: f32,
    snare_bp_hp: f32,
    snare_bp_hp_in: f32,
    snare_bp_lp: f32,

    chh_env: f32,
    chh_vel: f32,
    ohh_env: f32,
    ohh_vel: f32,
    cym_phase: [f32; 6],
    hh_hp1: f32,
    hh_hp1_in: f32,
    hh_hp2: f32,
    hh_hp2_in: f32,

    tom_env: f32,
    tom_click_env: f32,
    tom_phase: f32,
    tom_vel: f32,

    rim_env: f32,
    rim_click_env: f32,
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
            kit_mode: DrumKitMode::Lofi,
            lofi_tone: 0.55,
            swing: 0.06,
            volume: 0.85,
            kick_env: 0.0,
            kick_click_env: 0.0,
            kick_phase: 0.0,
            kick_vel: 0.0,
            kick_click_lp: 0.0,
            snare_env: 0.0,
            snare_body_env: 0.0,
            snare_crack_env: 0.0,
            snare_tone_phase: 0.0,
            snare_tone_phase2: 0.0,
            snare_vel: 0.0,
            snare_bp_hp: 0.0,
            snare_bp_hp_in: 0.0,
            snare_bp_lp: 0.0,
            chh_env: 0.0,
            chh_vel: 0.0,
            ohh_env: 0.0,
            ohh_vel: 0.0,
            cym_phase: [0.0; 6],
            hh_hp1: 0.0,
            hh_hp1_in: 0.0,
            hh_hp2: 0.0,
            hh_hp2_in: 0.0,
            tom_env: 0.0,
            tom_click_env: 0.0,
            tom_phase: 0.0,
            tom_vel: 0.0,
            rim_env: 0.0,
            rim_click_env: 0.0,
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
            1 => 0.42,
            2 => 0.74,
            _ => 1.0,
        };
        match voice {
            0 => {
                self.kick_env = 1.0;
                self.kick_click_env = 1.0;
                self.kick_phase = 0.0;
                self.kick_vel = vel;
            }
            1 => {
                self.snare_env = 1.0;
                self.snare_body_env = 1.0;
                self.snare_crack_env = 1.0;
                self.snare_tone_phase = 0.0;
                self.snare_tone_phase2 = 0.0;
                self.snare_vel = vel;
            }
            2 => {
                self.chh_env = 1.0;
                self.chh_vel = vel;
                self.ohh_env *= 0.08;
            }
            3 => {
                self.ohh_env = 1.0;
                self.ohh_vel = vel;
            }
            4 => {
                self.tom_env = 1.0;
                self.tom_click_env = 1.0;
                self.tom_phase = 0.0;
                self.tom_vel = vel;
            }
            5 => {
                self.rim_env = 1.0;
                self.rim_click_env = 1.0;
                self.rim_phase = 0.0;
                self.rim_vel = vel;
            }
            _ => {}
        }
    }

    #[inline(always)]
    pub fn process(&mut self, sample_rate: f32) -> f32 {
        struct KitParams {
            hp_coeff: f32,
            kick_base: f32,
            kick_sweep: f32,
            kick_pow: f32,
            kick_decay: f32,
            kick_click: f32,
            kick_click_decay: f32,
            kick_drive: f32,
            snare_base: f32,
            snare_sweep: f32,
            snare_inharm: f32,
            snare_shell_amt: f32,
            snare_body_decay: f32,
            snare_wire_amt: f32,
            snare_wire_lp: f32,
            snare_crack: f32,
            snare_decay: f32,
            chh_decay: f32,
            chh_metal: f32,
            ohh_decay: f32,
            ohh_metal: f32,
            cym_pitch_scale: f32,
            cym_hp: f32,
            tom_base: f32,
            tom_sweep: f32,
            tom_decay: f32,
            rim_freq: f32,
            rim_ratio: f32,
            rim_decay: f32,
            drive: f32,
            tone_min: f32,
            tone_span: f32,
        }

        let kp = match self.kit_mode {
            DrumKitMode::Lofi => KitParams {
                // Warm dusty vinyl boom-bap kit: pillowy muted kick, warm snappy snare, crisp dusty hat
                hp_coeff: 0.88,
                kick_base: 48.0, kick_sweep: 95.0, kick_pow: 3.4, kick_decay: 13.5, kick_click: 0.22, kick_click_decay: 180.0, kick_drive: 1.35,
                snare_base: 172.0, snare_sweep: 36.0, snare_inharm: 1.56, snare_shell_amt: 0.54, snare_body_decay: 26.0, snare_wire_amt: 0.62, snare_wire_lp: 0.42, snare_crack: 0.26, snare_decay: 15.5,
                chh_decay: 52.0, chh_metal: 0.28, ohh_decay: 9.5, ohh_metal: 0.30, cym_pitch_scale: 0.92, cym_hp: 0.86,
                tom_base: 92.0, tom_sweep: 44.0, tom_decay: 11.5,
                rim_freq: 460.0, rim_ratio: 2.24, rim_decay: 44.0,
                drive: 1.18, tone_min: 0.16, tone_span: 0.56,
            },
            DrumKitMode::DryAcoustic => KitParams {
                // Real dry studio maple kit: felt beater 22" kick, dry woody snare with crisp steel wires,
                // realistic bronze hi-hats (no electronic beep), warm damped maple tom, dry hickory cross-stick
                hp_coeff: 0.93,
                kick_base: 52.0, kick_sweep: 68.0, kick_pow: 5.8, kick_decay: 22.0, kick_click: 0.52, kick_click_decay: 290.0, kick_drive: 1.15,
                snare_base: 185.0, snare_sweep: 28.0, snare_inharm: 1.48, snare_shell_amt: 0.24, snare_body_decay: 48.0, snare_wire_amt: 0.92, snare_wire_lp: 0.72, snare_crack: 0.62, snare_decay: 22.0,
                chh_decay: 78.0, chh_metal: 0.0, ohh_decay: 12.5, ohh_metal: 0.0, cym_pitch_scale: 1.0, cym_hp: 0.93,
                tom_base: 102.0, tom_sweep: 36.0, tom_decay: 16.5,
                rim_freq: 420.0, rim_ratio: 1.72, rim_decay: 145.0,
                drive: 1.06, tone_min: 0.62, tone_span: 0.37,
            },
            DrumKitMode::Vintage70s => KitParams {
                // Tea-towel damped 70s funk studio kit (super tight dry thump, fat dead snare, ultra-tight chh)
                hp_coeff: 0.89,
                kick_base: 54.0, kick_sweep: 85.0, kick_pow: 4.5, kick_decay: 24.0, kick_click: 0.24, kick_click_decay: 220.0, kick_drive: 1.24,
                snare_base: 158.0, snare_sweep: 26.0, snare_inharm: 1.48, snare_shell_amt: 0.64, snare_body_decay: 36.0, snare_wire_amt: 0.54, snare_wire_lp: 0.52, snare_crack: 0.30, snare_decay: 27.0,
                chh_decay: 88.0, chh_metal: 0.36, ohh_decay: 16.0, ohh_metal: 0.38, cym_pitch_scale: 0.98, cym_hp: 0.88,
                tom_base: 94.0, tom_sweep: 46.0, tom_decay: 17.0,
                rim_freq: 520.0, rim_ratio: 2.12, rim_decay: 64.0,
                drive: 1.18, tone_min: 0.34, tone_span: 0.56,
            },
            DrumKitMode::Arena80s => KitParams {
                // Big 80s rock/synthpop kit: deep punchy kick, big gated-tail snare, bright cymbals
                hp_coeff: 0.93,
                kick_base: 46.0, kick_sweep: 155.0, kick_pow: 3.8, kick_decay: 10.5, kick_click: 0.54, kick_click_decay: 210.0, kick_drive: 1.32,
                snare_base: 202.0, snare_sweep: 58.0, snare_inharm: 1.76, snare_shell_amt: 0.48, snare_body_decay: 18.0, snare_wire_amt: 0.94, snare_wire_lp: 0.78, snare_crack: 0.48, snare_decay: 8.4,
                chh_decay: 54.0, chh_metal: 0.48, ohh_decay: 6.2, ohh_metal: 0.52, cym_pitch_scale: 1.14, cym_hp: 0.92,
                tom_base: 96.0, tom_sweep: 82.0, tom_decay: 8.5,
                rim_freq: 710.0, rim_ratio: 2.48, rim_decay: 36.0,
                drive: 1.24, tone_min: 0.52, tone_span: 0.46,
            },
            DrumKitMode::Tr808 => KitParams {
                // Classic TR-808: deep booming sub kick, snappy dual-tone snare, classic 6-osc metallic hats, cowbell/clave rim
                hp_coeff: 0.96,
                kick_base: 41.0, kick_sweep: 118.0, kick_pow: 6.2, kick_decay: 5.4, kick_click: 0.16, kick_click_decay: 320.0, kick_drive: 1.08,
                snare_base: 212.0, snare_sweep: 14.0, snare_inharm: 1.70, snare_shell_amt: 0.52, snare_body_decay: 22.0, snare_wire_amt: 0.86, snare_wire_lp: 0.85, snare_crack: 0.34, snare_decay: 18.0,
                chh_decay: 92.0, chh_metal: 0.72, ohh_decay: 9.2, ohh_metal: 0.76, cym_pitch_scale: 1.00, cym_hp: 0.94,
                tom_base: 112.0, tom_sweep: 52.0, tom_decay: 11.5,
                rim_freq: 800.0, rim_ratio: 1.48, rim_decay: 48.0,
                drive: 1.12, tone_min: 0.56, tone_span: 0.43,
            },
            DrumKitMode::Tr909 => KitParams {
                // Classic TR-909: punchy club kick with sharp click, snappy 909 snare, sizzling metallic hats
                hp_coeff: 0.95,
                kick_base: 50.0, kick_sweep: 185.0, kick_pow: 5.4, kick_decay: 13.5, kick_click: 0.64, kick_click_decay: 290.0, kick_drive: 1.48,
                snare_base: 194.0, snare_sweep: 52.0, snare_inharm: 1.64, snare_shell_amt: 0.52, snare_body_decay: 24.0, snare_wire_amt: 0.88, snare_wire_lp: 0.82, snare_crack: 0.48, snare_decay: 16.5,
                chh_decay: 64.0, chh_metal: 0.60, ohh_decay: 8.5, ohh_metal: 0.64, cym_pitch_scale: 1.16, cym_hp: 0.93,
                tom_base: 106.0, tom_sweep: 90.0, tom_decay: 12.5,
                rim_freq: 760.0, rim_ratio: 2.04, rim_decay: 64.0,
                drive: 1.24, tone_min: 0.56, tone_span: 0.43,
            },
            DrumKitMode::GaragePunk => KitParams {
                // Raw overdriven room-mic garage rock kit
                hp_coeff: 0.90,
                kick_base: 52.0, kick_sweep: 125.0, kick_pow: 3.2, kick_decay: 11.5, kick_click: 0.48, kick_click_decay: 200.0, kick_drive: 1.78,
                snare_base: 182.0, snare_sweep: 56.0, snare_inharm: 1.88, snare_shell_amt: 0.56, snare_body_decay: 20.0, snare_wire_amt: 0.90, snare_wire_lp: 0.70, snare_crack: 0.52, snare_decay: 12.5,
                chh_decay: 40.0, chh_metal: 0.46, ohh_decay: 6.4, ohh_metal: 0.50, cym_pitch_scale: 1.05, cym_hp: 0.89,
                tom_base: 94.0, tom_sweep: 54.0, tom_decay: 9.5,
                rim_freq: 580.0, rim_ratio: 2.45, rim_decay: 38.0,
                drive: 1.52, tone_min: 0.42, tone_span: 0.54,
            },
            DrumKitMode::JazzBrush => KitParams {
                // Warm acoustic jazz kit: feathered 18" bop kick, airy brushed snare swish, dark bronze ride/hat shimmer
                hp_coeff: 0.92,
                kick_base: 58.0, kick_sweep: 58.0, kick_pow: 2.8, kick_decay: 15.5, kick_click: 0.08, kick_click_decay: 160.0, kick_drive: 1.02,
                snare_base: 168.0, snare_sweep: 16.0, snare_inharm: 1.42, snare_shell_amt: 0.24, snare_body_decay: 26.0, snare_wire_amt: 0.76, snare_wire_lp: 0.58, snare_crack: 0.06, snare_decay: 10.5,
                chh_decay: 38.0, chh_metal: 0.40, ohh_decay: 7.2, ohh_metal: 0.44, cym_pitch_scale: 0.90, cym_hp: 0.88,
                tom_base: 116.0, tom_sweep: 34.0, tom_decay: 13.0,
                rim_freq: 500.0, rim_ratio: 2.22, rim_decay: 52.0,
                drive: 0.98, tone_min: 0.44, tone_span: 0.52,
            },
            DrumKitMode::Industrial => KitParams {
                // Heavy distorted metallic smash
                hp_coeff: 0.96,
                kick_base: 43.0, kick_sweep: 170.0, kick_pow: 3.8, kick_decay: 9.5, kick_click: 0.70, kick_click_decay: 240.0, kick_drive: 2.35,
                snare_base: 245.0, snare_sweep: 85.0, snare_inharm: 2.94, snare_shell_amt: 0.62, snare_body_decay: 16.0, snare_wire_amt: 0.85, snare_wire_lp: 0.84, snare_crack: 0.56, snare_decay: 13.0,
                chh_decay: 48.0, chh_metal: 0.70, ohh_decay: 7.2, ohh_metal: 0.74, cym_pitch_scale: 1.28, cym_hp: 0.92,
                tom_base: 78.0, tom_sweep: 72.0, tom_decay: 9.0,
                rim_freq: 920.0, rim_ratio: 3.12, rim_decay: 30.0,
                drive: 1.95, tone_min: 0.48, tone_span: 0.51,
            },
        };

        let is_acoustic = matches!(
            self.kit_mode,
            DrumKitMode::DryAcoustic
                | DrumKitMode::Vintage70s
                | DrumKitMode::JazzBrush
                | DrumKitMode::GaragePunk
                | DrumKitMode::Lofi
        );

        let noise = self.next_noise();
        let hp_noise = kp.hp_coeff * (self.hp_prev_out + noise - self.hp_prev_in);
        self.hp_prev_in = noise;
        self.hp_prev_out = flush_denormal(hp_noise);

        let mut mix = 0.0f32;

        // === KICK ===
        if self.kick_env > 0.0001 {
            let sweep_scale = if is_acoustic { 0.62 } else { 1.0 };
            let freq = kp.kick_base + (kp.kick_sweep * sweep_scale) * self.kick_env.powf(kp.kick_pow);
            self.kick_phase += (freq * TAU) / sample_rate;
            if self.kick_phase > TAU {
                self.kick_phase -= TAU;
            }
            // Acoustic: pure felt-beater-on-head thwack (no tonal sine beep!); Electronic: punchy click
            let raw_beater = if is_acoustic {
                noise * 0.55 + hp_noise * 0.45
            } else {
                hp_noise * 0.65 + (self.kick_phase * 3.2).sin() * 0.45
            };
            let beater_lp_c = if is_acoustic { 0.22 } else { 0.32 };
            self.kick_click_lp = flush_denormal(self.kick_click_lp + beater_lp_c * (raw_beater - self.kick_click_lp));
            let beater = self.kick_click_lp * self.kick_click_env * kp.kick_click;
            let body = if is_acoustic {
                // Warm damped acoustic drumhead thump (fast punch, zero 808 ring)
                (self.kick_phase.sin() * kp.kick_drive).tanh() * self.kick_env.powf(1.25)
            } else {
                ((self.kick_phase.sin() * kp.kick_drive).tanh()
                    + (self.kick_phase * 2.0).sin() * 0.08 * self.kick_env)
                    * self.kick_env
            };
            mix += (body + beater) * self.kick_vel * 0.96;
            self.kick_env = flush_denormal(self.kick_env * (1.0 - kp.kick_decay / sample_rate));
            self.kick_click_env = flush_denormal(self.kick_click_env * (1.0 - kp.kick_click_decay / sample_rate));
        }

        // === SNARE ===
        if self.snare_env > 0.0001 {
            let tone_f = kp.snare_base + kp.snare_sweep * self.snare_body_env.powf(2.4);
            self.snare_tone_phase += (tone_f * TAU) / sample_rate;
            if self.snare_tone_phase > TAU {
                self.snare_tone_phase -= TAU;
            }
            self.snare_tone_phase2 += (tone_f * kp.snare_inharm * TAU) / sample_rate;
            if self.snare_tone_phase2 > TAU {
                self.snare_tone_phase2 -= TAU;
            }
            let shell = if is_acoustic {
                // Subtle damped maple shell thump (no ringing dual-sine electronic beep!)
                let damped = self.snare_tone_phase.sin() * (0.85 + 0.15 * noise);
                damped * self.snare_body_env.powf(1.6) * (kp.snare_shell_amt * 0.55)
            } else {
                (self.snare_tone_phase.sin() * 0.72 + self.snare_tone_phase2.sin() * 0.28)
                    * self.snare_body_env
                    * kp.snare_shell_amt
            };

            // Band-passed steel snare wire rattle (removes muddy lows & harsh ultrasonic fizz)
            let s_hp = 0.82 * (self.snare_bp_hp + noise - self.snare_bp_hp_in);
            self.snare_bp_hp_in = noise;
            self.snare_bp_hp = flush_denormal(s_hp);
            self.snare_bp_lp = flush_denormal(self.snare_bp_lp + kp.snare_wire_lp * (s_hp - self.snare_bp_lp));

            // Crisp 2.5ms wooden drumstick crack transient
            let crack = (self.snare_bp_lp * 0.65 + hp_noise * 0.35) * self.snare_crack_env * kp.snare_crack;
            let wires = self.snare_bp_lp * self.snare_env.powf(1.25) * kp.snare_wire_amt;
            mix += (shell + crack + wires) * self.snare_vel * 0.94;
            self.snare_env = flush_denormal(self.snare_env * (1.0 - kp.snare_decay / sample_rate));
            let body_dec = if is_acoustic { kp.snare_body_decay.max(46.0) } else { kp.snare_body_decay };
            self.snare_body_env = flush_denormal(self.snare_body_env * (1.0 - body_dec / sample_rate));
            self.snare_crack_env = flush_denormal(self.snare_crack_env * (1.0 - 380.0 / sample_rate));
        }

        // === HI-HATS ===
        if self.chh_env > 0.0001 || self.ohh_env > 0.0001 {
            let cym_in = if is_acoustic {
                // Pure acoustic bronze shimmer: filtered air noise (zero 808 square-wave buzz!)
                noise * 0.75 + hp_noise * 0.45
            } else {
                // Classic 6-oscillator inharmonic metallic cluster for 808 / 909 / 80s / Industrial
                const CYM_FREQS: [f32; 6] = [296.0, 441.0, 563.0, 792.0, 1084.0, 1528.0];
                let mut metal_raw = 0.0f32;
                for i in 0..6 {
                    let f = CYM_FREQS[i] * kp.cym_pitch_scale;
                    self.cym_phase[i] += (f * TAU) / sample_rate;
                    if self.cym_phase[i] > TAU {
                        self.cym_phase[i] -= TAU;
                    }
                    metal_raw += if self.cym_phase[i] < std::f32::consts::PI { 0.167 } else { -0.167 };
                }
                metal_raw * 0.65 + noise * 0.55
            };
            let h1 = kp.cym_hp * (self.hh_hp1 + cym_in - self.hh_hp1_in);
            self.hh_hp1_in = cym_in;
            self.hh_hp1 = flush_denormal(h1);
            let h2 = kp.cym_hp * (self.hh_hp2 + h1 - self.hh_hp2_in);
            self.hh_hp2_in = h1;
            self.hh_hp2 = flush_denormal(h2);

            if self.chh_env > 0.0001 {
                let chh_sig = if is_acoustic {
                    h2 * 0.72 + hp_noise * 0.38
                } else {
                    h2 * (0.55 + kp.chh_metal * 0.65) + hp_noise * (0.45 * (1.0 - kp.chh_metal * 0.4))
                };
                mix += chh_sig * self.chh_env.powf(1.45) * self.chh_vel * 0.52;
                self.chh_env = flush_denormal(self.chh_env * (1.0 - kp.chh_decay / sample_rate));
            }
            if self.ohh_env > 0.0001 {
                let ohh_sig = if is_acoustic {
                    h2 * 0.76 + hp_noise * 0.34
                } else {
                    h2 * (0.58 + kp.ohh_metal * 0.68) + hp_noise * (0.42 * (1.0 - kp.ohh_metal * 0.35))
                };
                mix += ohh_sig * self.ohh_env.powf(1.2) * self.ohh_vel * 0.52;
                self.ohh_env = flush_denormal(self.ohh_env * (1.0 - kp.ohh_decay / sample_rate));
            }
        }

        // === TOM / CONGA ===
        if self.tom_env > 0.0001 {
            let sweep_m = if is_acoustic { 0.55 } else { 1.0 };
            let freq = kp.tom_base + (kp.tom_sweep * sweep_m) * self.tom_env.powf(3.0);
            self.tom_phase += (freq * TAU) / sample_rate;
            if self.tom_phase > TAU {
                self.tom_phase -= TAU;
            }
            let stick = (noise * 0.65 + hp_noise * 0.35) * self.tom_click_env * if is_acoustic { 0.42 } else { 0.24 };
            let shell = if is_acoustic {
                // Warm damped acoustic skin thump (no ringing electronic overtone beep)
                (self.tom_phase.sin() * 1.15).tanh() * 0.78
            } else {
                self.tom_phase.sin() * 0.80
                    + (self.tom_phase * 1.59).sin() * 0.22 * self.tom_env
                    + (self.tom_phase * 2.14).sin() * 0.10 * self.tom_click_env
            };
            mix += (shell * 0.72 * self.tom_env.powf(1.2) + stick) * self.tom_vel * 0.78;
            self.tom_env = flush_denormal(self.tom_env * (1.0 - kp.tom_decay / sample_rate));
            self.tom_click_env = flush_denormal(self.tom_click_env * (1.0 - 290.0 / sample_rate));
        }

        // === RIM / CROSS-STICK / CLAVE ===
        if self.rim_env > 0.0001 {
            self.rim_phase += (kp.rim_freq * TAU) / sample_rate;
            if self.rim_phase > TAU {
                self.rim_phase -= TAU;
            }
            if is_acoustic {
                // Real dry hickory cross-stick knock: ultra-short woody snap, ZERO sustained tonal beep!
                let woody = (self.rim_phase.sin() * 0.38) * self.rim_env.powf(2.2);
                let knock = (hp_noise * 0.72 + noise * 0.28) * self.rim_click_env * 0.85;
                mix += (woody + knock) * self.rim_vel * 0.72;
                let r_dec = kp.rim_decay.max(120.0);
                self.rim_env = flush_denormal(self.rim_env * (1.0 - r_dec / sample_rate));
                self.rim_click_env = flush_denormal(self.rim_click_env * (1.0 - 420.0 / sample_rate));
            } else {
                let wood = (self.rim_phase.sin() * 0.65
                    + (self.rim_phase * kp.rim_ratio).sin() * 0.45
                    + (self.rim_phase * 3.18).sin() * 0.20 * self.rim_click_env)
                    * 0.58;
                let snap = hp_noise * self.rim_click_env * 0.42;
                mix += (wood * self.rim_env + snap) * self.rim_vel * 0.68;
                self.rim_env = flush_denormal(self.rim_env * (1.0 - kp.rim_decay / sample_rate));
                self.rim_click_env = flush_denormal(self.rim_click_env * (1.0 - 380.0 / sample_rate));
            }
        }

        let cutoff = (kp.tone_min + self.lofi_tone * kp.tone_span).clamp(0.08, 0.99);
        self.lp_state = flush_denormal(self.lp_state + cutoff * (mix - self.lp_state));
        (self.lp_state * self.volume * kp.drive).tanh()
    }
}