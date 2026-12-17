use crate::drums::{DrumClip, DrumKitMode, DrumPreset, DRUM_BANKS, DRUM_STEPS, DRUM_VOICES};
use crate::presets::{TrackAmpSettings, TrackRole};
use std::path::PathBuf;
use std::sync::Arc;

pub const MAX_TRACKS: usize = 12;
pub const MAX_TAPE_SECONDS: usize = 360;
pub const MAX_SAMPLES: usize = 48000 * MAX_TAPE_SECONDS;
pub const PEAK_BUCKET_SIZE: usize = 512;
pub const TOTAL_BUCKETS: usize = (MAX_SAMPLES / PEAK_BUCKET_SIZE) + 1;
pub const WAVEFORM_BINS: usize = 600;

pub const PIANO_KEYS_COUNT: usize = 17;
pub const STRUM_STRINGS: usize = 16;

pub fn home_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(profile) = std::env::var("USERPROFILE") {
            if !profile.is_empty() {
                return PathBuf::from(profile);
            }
        }
        if let (Ok(drive), Ok(path)) = (std::env::var("HOMEDRIVE"), std::env::var("HOMEPATH")) {
            let combined = format!("{}{}", drive, path);
            if !combined.is_empty() {
                return PathBuf::from(combined);
            }
        }
        if let Ok(home) = std::env::var("HOME") {
            if !home.is_empty() {
                return PathBuf::from(home);
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        if let Ok(home) = std::env::var("HOME") {
            if !home.is_empty() {
                return PathBuf::from(home);
            }
        }
        if let Ok(profile) = std::env::var("USERPROFILE") {
            if !profile.is_empty() {
                return PathBuf::from(profile);
            }
        }
    }
    PathBuf::from(".")
}

pub fn recovery_file_path() -> PathBuf {
    projects_dir().join(".fihhlab_recovery.fihh")
}

pub fn projects_dir() -> PathBuf {
    let home_path = home_dir();
    let base_docs = {
        #[cfg(target_os = "windows")]
        {
            let candidates = [
                home_path.join("Documents"),
                home_path.join("OneDrive").join("Documents"),
                home_path.join("Documentos"),
                home_path.join("OneDrive").join("Documentos"),
            ];
            candidates
                .iter()
                .find(|p| p.join("fihhlab").exists())
                .or_else(|| candidates.iter().find(|p| p.exists()))
                .cloned()
                .unwrap_or_else(|| home_path.join("Documents"))
        }
        #[cfg(not(target_os = "windows"))]
        {
            if home_path.join("Documents").exists() {
                home_path.join("Documents")
            } else if home_path.join("Documentos").exists() {
                home_path.join("Documentos")
            } else {
                home_path.join("Documents")
            }
        }
    };
    let dir = base_docs.join("fihhlab");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn sanitize_filename(raw: &str, fallback: &str) -> String {
    let mut cleaned: String = raw
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            _ => c,
        })
        .collect();
    while cleaned.ends_with('.') || cleaned.ends_with(' ') {
        cleaned.pop();
    }
    cleaned = cleaned.trim().to_string();
    if cleaned.is_empty() {
        return fallback.to_string();
    }
    let stem_upper = cleaned
        .split('.')
        .next()
        .unwrap_or("")
        .to_ascii_uppercase();
    let is_reserved = matches!(
        stem_upper.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    );
    if is_reserved {
        format!("_{}", cleaned)
    } else {
        cleaned
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioClip {
    pub id: usize,
    pub track: usize,
    pub source_start: usize,
    pub source_len: usize,
    pub timeline_start: usize,
    pub repeats: usize,
    pub fade_in_samples: usize,
    pub fade_out_samples: usize,
    pub reversed: bool,
    pub samples: std::sync::Arc<Vec<f32>>,
}

impl AudioClip {
    pub fn cycle_len(&self) -> usize {
        if !self.samples.is_empty() {
            let max_avail = self.samples.len().saturating_sub(self.source_start);
            let len = if self.source_len > 0 {
                self.source_len.min(max_avail)
            } else {
                max_avail
            };
            len.max(1)
        } else {
            self.source_len.max(1)
        }
    }

    pub fn total_len(&self) -> usize {
        self.cycle_len() * self.repeats.max(1)
    }

    pub fn timeline_end(&self) -> usize {
        self.timeline_start + self.total_len()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutoPoint {
    pub sample: usize,
    pub value: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum TrackAutoParam {
    Vol = 0,
    Pan = 1,
    DelayMix = 2,
    ReverbMix = 3,
    ChipCrush = 4,
    VstParam = 5,
}

impl TrackAutoParam {
    pub const ALL: [TrackAutoParam; 6] = [
        TrackAutoParam::Vol,
        TrackAutoParam::Pan,
        TrackAutoParam::DelayMix,
        TrackAutoParam::ReverbMix,
        TrackAutoParam::ChipCrush,
        TrackAutoParam::VstParam,
    ];

    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => TrackAutoParam::Vol,
            1 => TrackAutoParam::Pan,
            2 => TrackAutoParam::DelayMix,
            3 => TrackAutoParam::ReverbMix,
            4 => TrackAutoParam::ChipCrush,
            _ => TrackAutoParam::VstParam,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            TrackAutoParam::Vol => "VOL",
            TrackAutoParam::Pan => "PAN",
            TrackAutoParam::DelayMix => "DLY MIX",
            TrackAutoParam::ReverbMix => "REV MIX",
            TrackAutoParam::ChipCrush => "CRUSH",
            TrackAutoParam::VstParam => "VST",
        }
    }

    pub fn default_norm(&self) -> f32 {
        match self {
            TrackAutoParam::Vol => 1.0 / 1.5,
            TrackAutoParam::Pan => 0.5,
            TrackAutoParam::DelayMix => 0.25,
            TrackAutoParam::ReverbMix => 0.25,
            TrackAutoParam::ChipCrush => 0.45,
            TrackAutoParam::VstParam => 0.5,
        }
    }

    pub fn norm_to_real(&self, norm: f32) -> f32 {
        let n = norm.clamp(0.0, 1.0);
        match self {
            TrackAutoParam::Vol => n * 1.5,
            TrackAutoParam::Pan => n * 2.0 - 1.0,
            TrackAutoParam::DelayMix => n,
            TrackAutoParam::ReverbMix => n,
            TrackAutoParam::ChipCrush => n,
            TrackAutoParam::VstParam => n,
        }
    }

    pub fn format_real(&self, norm: f32) -> String {
        let v = self.norm_to_real(norm);
        match self {
            TrackAutoParam::Vol => format!("{:.2}", v),
            TrackAutoParam::Pan => {
                if v.abs() < 0.04 {
                    "C".to_string()
                } else if v < 0.0 {
                    format!("L{:.0}", v.abs() * 100.0)
                } else {
                    format!("R{:.0}", v * 100.0)
                }
            }
            TrackAutoParam::DelayMix
            | TrackAutoParam::ReverbMix
            | TrackAutoParam::ChipCrush
            | TrackAutoParam::VstParam => {
                format!("{:.0}%", v * 100.0)
            }
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TrackAutomation {
    pub enabled: bool,
    pub vol: Vec<AutoPoint>,
    pub pan: Vec<AutoPoint>,
    pub delay_mix: Vec<AutoPoint>,
    pub reverb_mix: Vec<AutoPoint>,
    pub chip_crush: Vec<AutoPoint>,
    pub vst_param: Vec<AutoPoint>,
    pub vst_slot: u8,
    pub vst_param_idx: u16,
}

impl TrackAutomation {
    pub fn lane(&self, param: TrackAutoParam) -> &Vec<AutoPoint> {
        match param {
            TrackAutoParam::Vol => &self.vol,
            TrackAutoParam::Pan => &self.pan,
            TrackAutoParam::DelayMix => &self.delay_mix,
            TrackAutoParam::ReverbMix => &self.reverb_mix,
            TrackAutoParam::ChipCrush => &self.chip_crush,
            TrackAutoParam::VstParam => &self.vst_param,
        }
    }

    pub fn lane_mut(&mut self, param: TrackAutoParam) -> &mut Vec<AutoPoint> {
        match param {
            TrackAutoParam::Vol => &mut self.vol,
            TrackAutoParam::Pan => &mut self.pan,
            TrackAutoParam::DelayMix => &mut self.delay_mix,
            TrackAutoParam::ReverbMix => &mut self.reverb_mix,
            TrackAutoParam::ChipCrush => &mut self.chip_crush,
            TrackAutoParam::VstParam => &mut self.vst_param,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum MasterAutoParam {
    Speed = 0,
    Drive = 1,
    Grain = 2,
    Gain = 3,
}

impl MasterAutoParam {
    pub const ALL: [MasterAutoParam; 4] = [
        MasterAutoParam::Speed,
        MasterAutoParam::Drive,
        MasterAutoParam::Grain,
        MasterAutoParam::Gain,
    ];

    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => MasterAutoParam::Speed,
            1 => MasterAutoParam::Drive,
            2 => MasterAutoParam::Grain,
            _ => MasterAutoParam::Gain,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            MasterAutoParam::Speed => "SPEED",
            MasterAutoParam::Drive => "DRIVE",
            MasterAutoParam::Grain => "GRAIN",
            MasterAutoParam::Gain => "VOL",
        }
    }

    pub fn default_norm(&self) -> f32 {
        match self {
            MasterAutoParam::Speed => 0.5,
            MasterAutoParam::Drive => (1.25 - 1.0) / 4.0,
            MasterAutoParam::Grain => 0.0,
            MasterAutoParam::Gain => 0.5,
        }
    }

    pub fn norm_to_real(&self, norm: f32) -> f32 {
        let n = norm.clamp(0.0, 1.0);
        match self {
            MasterAutoParam::Speed => 0.40 + n * 1.20,
            MasterAutoParam::Drive => 1.0 + n * 4.0,
            MasterAutoParam::Grain => n * 0.05,
            MasterAutoParam::Gain => n * 2.0,
        }
    }

    pub fn format_real(&self, norm: f32) -> String {
        let v = self.norm_to_real(norm);
        match self {
            MasterAutoParam::Speed => format!("{:.2}x", v),
            MasterAutoParam::Drive => format!("{:.2}", v),
            MasterAutoParam::Grain => format!("{:.3}", v),
            MasterAutoParam::Gain => format!("{:.0}%", v * 100.0),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct MasterAutomation {
    pub enabled: bool,
    pub speed: Vec<AutoPoint>,
    pub drive: Vec<AutoPoint>,
    pub grain: Vec<AutoPoint>,
    pub gain: Vec<AutoPoint>,
}

impl MasterAutomation {
    pub fn lane(&self, param: MasterAutoParam) -> &Vec<AutoPoint> {
        match param {
            MasterAutoParam::Speed => &self.speed,
            MasterAutoParam::Drive => &self.drive,
            MasterAutoParam::Grain => &self.grain,
            MasterAutoParam::Gain => &self.gain,
        }
    }

    pub fn lane_mut(&mut self, param: MasterAutoParam) -> &mut Vec<AutoPoint> {
        match param {
            MasterAutoParam::Speed => &mut self.speed,
            MasterAutoParam::Drive => &mut self.drive,
            MasterAutoParam::Grain => &mut self.grain,
            MasterAutoParam::Gain => &mut self.gain,
        }
    }
}

#[inline(always)]
pub fn eval_automation_lane(points: &[AutoPoint], sample: usize) -> Option<f32> {
    if points.is_empty() {
        return None;
    }
    if points.len() == 1 || sample <= points[0].sample {
        return Some(points[0].value);
    }
    let last = points[points.len() - 1];
    if sample >= last.sample {
        return Some(last.value);
    }
    let idx = points.partition_point(|p| p.sample <= sample);
    let p0 = points[idx.saturating_sub(1)];
    let p1 = points[idx];
    let span = (p1.sample.saturating_sub(p0.sample)).max(1) as f32;
    let frac = (sample.saturating_sub(p0.sample) as f32 / span).clamp(0.0, 1.0);
    Some(p0.value + frac * (p1.value - p0.value))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ExportFormat {
    Wav,
    Mp3,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExportOptions {
    pub stems_mode: bool,
    pub include_fx: bool,
    pub include_eq: bool,
    pub include_auto: bool,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            stems_mode: false,
            include_fx: true,
            include_eq: true,
            include_auto: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SynthCategory {
    Op1,
    Modular,
    Keyboards,
    Cumbia,
}

impl SynthCategory {
    pub const ALL: [SynthCategory; 4] = [
        SynthCategory::Op1,
        SynthCategory::Modular,
        SynthCategory::Keyboards,
        SynthCategory::Cumbia,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            SynthCategory::Op1 => "OMNICHORD & OP-1",
            SynthCategory::Modular => "MODULAR ANALOG SYNTHS",
            SynthCategory::Keyboards => "PIANOS, E.PIANOS & ORGANS",
            SynthCategory::Cumbia => "CUMBIA KEYBOARDS",
        }
    }
}

pub const SYNTH_ENGINE_COUNT: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SynthSound {
    Omnichord,
    Op1Pulse,
    Op1String,
    Op1Cluster,
    Op1Fm,
    Op1Digital,
    Op1Voltage,
    GrandPiano,
    UprightFelt,
    Rhodes,
    Wurlitzer,
    Clavinet,
    HammondB3,
    VoxContinental,
    M1OrganBass,
    CaritaTropical,
    VilleraKeytar,
    D50Fantasia,
    CumbiaSynthBrass,
    TecnocumbiaPluck,
    Minimoog,
    Juno106,
    Prophet5,
    ObXa,
    Dx7Ep,
    Tb303Acid,
    // Omnichord timbres
    OmniOrgan,
    OmniCelesta,
    OmniMarimba,
    OmniBrass,
    OmniChiptune,
    OmniSpacePad,
    // Acoustic & Keyboard variants
    HonkyTonk,
    Harpsichord,
    Celesta,
    ToyPiano,
    PreparedPiano,
    // Organ & E.Piano variants
    PipeOrgan,
    Farfisa,
    ReggaeBubble,
    WurlitzerCrunch,
    // Cumbia variants
    PanFlute,
    TropiMarimba,
    SonideroSqLead,
    CumbiaAccordionReed,
    // Dedicated Bass Lab engines
    Bass808,
    BassReese,
    BassFm,
    BassPrecision,
    BassSlap,
    BassUpright,
    BassMoogSub,
    BassWobble,
}

impl SynthSound {
    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => SynthSound::Omnichord,
            1 => SynthSound::Op1Pulse,
            2 => SynthSound::Op1String,
            3 => SynthSound::Op1Cluster,
            4 => SynthSound::Op1Fm,
            5 => SynthSound::Op1Digital,
            6 => SynthSound::Op1Voltage,
            7 => SynthSound::GrandPiano,
            8 => SynthSound::UprightFelt,
            9 => SynthSound::Rhodes,
            10 => SynthSound::Wurlitzer,
            11 => SynthSound::Clavinet,
            12 => SynthSound::HammondB3,
            13 => SynthSound::VoxContinental,
            14 => SynthSound::M1OrganBass,
            15 => SynthSound::CaritaTropical,
            16 => SynthSound::VilleraKeytar,
            17 => SynthSound::D50Fantasia,
            18 => SynthSound::CumbiaSynthBrass,
            19 => SynthSound::TecnocumbiaPluck,
            20 => SynthSound::Minimoog,
            21 => SynthSound::Juno106,
            22 => SynthSound::Prophet5,
            23 => SynthSound::ObXa,
            24 => SynthSound::Dx7Ep,
            25 => SynthSound::Tb303Acid,
            26 => SynthSound::OmniOrgan,
            27 => SynthSound::OmniCelesta,
            28 => SynthSound::OmniMarimba,
            29 => SynthSound::OmniBrass,
            30 => SynthSound::OmniChiptune,
            31 => SynthSound::OmniSpacePad,
            32 => SynthSound::HonkyTonk,
            33 => SynthSound::Harpsichord,
            34 => SynthSound::Celesta,
            35 => SynthSound::ToyPiano,
            36 => SynthSound::PreparedPiano,
            37 => SynthSound::PipeOrgan,
            38 => SynthSound::Farfisa,
            39 => SynthSound::ReggaeBubble,
            40 => SynthSound::WurlitzerCrunch,
            41 => SynthSound::PanFlute,
            42 => SynthSound::TropiMarimba,
            43 => SynthSound::SonideroSqLead,
            44 => SynthSound::CumbiaAccordionReed,
            45 => SynthSound::Bass808,
            46 => SynthSound::BassReese,
            47 => SynthSound::BassFm,
            48 => SynthSound::BassPrecision,
            49 => SynthSound::BassSlap,
            50 => SynthSound::BassUpright,
            51 => SynthSound::BassMoogSub,
            52 => SynthSound::BassWobble,
            _ => SynthSound::Omnichord,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SynthParams {
    pub sound: SynthSound,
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
    pub osc2_interval: i8, // 0 = UNI, 7 = +5TH, 12 = +OCT, -12 = -OCT
    pub filter_24db: bool, // true = 24dB/oct 4-pole Ladder, false = 12dB/oct 2-pole
    pub noise_level: f32,  // 0.0 .. 1.0 analog noise into VCF
}

impl SynthParams {
    pub const fn new_base(
        sound: SynthSound,
        volume: f32,
        release_speed: f32,
        color: f32,
        detune: f32,
    ) -> Self {
        Self {
            sound,
            volume,
            release_speed,
            color,
            detune,
            resonance: 0.25,
            mod_rate: 0.35,
            mod_depth: 0.20,
            attack: 0.08,
            osc_wave: SynthWave::Mix,
            sub_level: 0.30,
            filter_env_amt: 0.30,
            drive: 0.20,
            lfo_target: LfoTarget::Filter,
            glide: 0.0,
            mono_mode: false,
            osc2_interval: 0,
            filter_24db: false,
            noise_level: 0.0,
        }
    }

    pub const fn new_mod(
        sound: SynthSound,
        volume: f32,
        release_speed: f32,
        color: f32,
        detune: f32,
        resonance: f32,
        mod_rate: f32,
        mod_depth: f32,
        attack: f32,
        osc_wave: SynthWave,
        sub_level: f32,
        filter_env_amt: f32,
        drive: f32,
        lfo_target: LfoTarget,
        glide: f32,
        mono_mode: bool,
    ) -> Self {
        Self {
            sound,
            volume,
            release_speed,
            color,
            detune,
            resonance,
            mod_rate,
            mod_depth,
            attack,
            osc_wave,
            sub_level,
            filter_env_amt,
            drive,
            lfo_target,
            glide,
            mono_mode,
            osc2_interval: 0,
            filter_24db: false,
            noise_level: 0.0,
        }
    }

    pub const fn with_ext(mut self, osc2_interval: i8, filter_24db: bool, noise_level: f32) -> Self {
        self.osc2_interval = osc2_interval;
        self.filter_24db = filter_24db;
        self.noise_level = noise_level;
        self
    }

    pub fn approx_eq(&self, other: &Self) -> bool {
        self.sound == other.sound
            && (self.volume - other.volume).abs() < 0.005
            && (self.release_speed - other.release_speed).abs() < 0.00001
            && (self.color - other.color).abs() < 0.005
            && (self.detune - other.detune).abs() < 0.005
            && (self.resonance - other.resonance).abs() < 0.005
            && (self.mod_rate - other.mod_rate).abs() < 0.005
            && (self.mod_depth - other.mod_depth).abs() < 0.005
            && (self.attack - other.attack).abs() < 0.005
            && self.osc_wave == other.osc_wave
            && (self.sub_level - other.sub_level).abs() < 0.005
            && (self.filter_env_amt - other.filter_env_amt).abs() < 0.005
            && (self.drive - other.drive).abs() < 0.005
            && self.lfo_target == other.lfo_target
            && (self.glide - other.glide).abs() < 0.005
            && self.mono_mode == other.mono_mode
            && self.osc2_interval == other.osc2_interval
            && self.filter_24db == other.filter_24db
            && (self.noise_level - other.noise_level).abs() < 0.005
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SynthPresetDef {
    pub name: &'static str,
    pub params: SynthParams,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SynthUiLayout {
    OmnichordHardware,
    Op1Keys,
    RealPiano,
    ModularSynth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SynthWave {
    Mix,
    Saw,
    Pulse,
    Tri,
}

impl SynthWave {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => SynthWave::Saw,
            2 => SynthWave::Pulse,
            3 => SynthWave::Tri,
            _ => SynthWave::Mix,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            SynthWave::Mix => "MIX",
            SynthWave::Saw => "SAW",
            SynthWave::Pulse => "PLS",
            SynthWave::Tri => "TRI",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LfoTarget {
    Filter,
    Pitch,
    Pwm,
}

impl LfoTarget {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => LfoTarget::Pitch,
            2 => LfoTarget::Pwm,
            _ => LfoTarget::Filter,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            LfoTarget::Filter => "FLT",
            LfoTarget::Pitch => "PIT",
            LfoTarget::Pwm => "PWM",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SynthPreviewStyle {
    Omnichord,
    Op1,
    Piano,
    ModSynth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SynthEngine {
    Omnichord,
    Op1Synth,
    Minimoog,
    Juno106,
    Prophet5,
    Tb303Acid,
    ElectricPiano,
    Organ,
    Cumbia,
    BassLab,
}

impl SynthEngine {
    pub const ALL: [SynthEngine; SYNTH_ENGINE_COUNT] = [
        SynthEngine::Omnichord,
        SynthEngine::Op1Synth,
        SynthEngine::Minimoog,
        SynthEngine::Juno106,
        SynthEngine::Prophet5,
        SynthEngine::Tb303Acid,
        SynthEngine::ElectricPiano,
        SynthEngine::Organ,
        SynthEngine::Cumbia,
        SynthEngine::BassLab,
    ];

    pub fn from_u8(v: u8) -> Self {
        Self::ALL.get(v as usize).copied().unwrap_or(SynthEngine::Omnichord)
    }

    pub fn category(&self) -> SynthCategory {
        match self {
            SynthEngine::Omnichord | SynthEngine::Op1Synth => SynthCategory::Op1,
            SynthEngine::Minimoog
            | SynthEngine::Juno106
            | SynthEngine::Prophet5
            | SynthEngine::Tb303Acid => SynthCategory::Modular,
            SynthEngine::ElectricPiano | SynthEngine::Organ | SynthEngine::BassLab => {
                SynthCategory::Keyboards
            }
            SynthEngine::Cumbia => SynthCategory::Cumbia,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            SynthEngine::Omnichord => "OMNICHORD OM-84",
            SynthEngine::Op1Synth => "OP-1 SYNTH",
            SynthEngine::Minimoog => "MINIMOOG D",
            SynthEngine::Juno106 => "ROLAND JUNO-106",
            SynthEngine::Prophet5 => "PROPHET-5 / OB-Xa",
            SynthEngine::Tb303Acid => "TB-303 ACID",
            SynthEngine::ElectricPiano => "ELECTRIC PIANO",
            SynthEngine::Organ => "VINTAGE ORGAN",
            SynthEngine::Cumbia => "CUMBIA",
            SynthEngine::BassLab => "BASS LAB",
        }
    }

    pub fn subtitle(&self) -> &'static str {
        match self {
            SynthEngine::Omnichord => "CHORD MATRIX + SONICSTRINGS",
            SynthEngine::Op1Synth => "PULSE · STRING · CLUSTER · FM · DIGITAL · VOLTAGE",
            SynthEngine::Minimoog => "3-OSC ANALOG BASS, GLIDE & LEAD",
            SynthEngine::Juno106 => "80S CHORUS DCO POLY, SYNTHWAVE & ARP",
            SynthEngine::Prophet5 => "ANALOG BRASS, STADIUM POLY & SYNC LEAD",
            SynthEngine::Tb303Acid => "RESONANT SQUELCH ACID BASSLINE",
            SynthEngine::ElectricPiano => "RHODES MK1 · WURLITZER · DX7 · CLAVINET",
            SynthEngine::Organ => "HAMMOND B3 · VOX CONTINENTAL · KORG M1",
            SynthEngine::Cumbia => "CARITA TROPICAL · KEYTAR · D-50 · M1 · BRASS",
            SynthEngine::BassLab => "808 · P-BASS · SLAP · UPRIGHT · FM · REESE · MOOG · WOBBLE",
        }
    }

    pub fn uses_strumplate(&self) -> bool {
        matches!(self, SynthEngine::Omnichord)
    }

    pub fn uses_modulation(&self) -> bool {
        matches!(
            self,
            SynthEngine::Op1Synth
                | SynthEngine::Minimoog
                | SynthEngine::Juno106
                | SynthEngine::Prophet5
                | SynthEngine::Tb303Acid
                | SynthEngine::BassLab
        )
    }

    pub fn preview_style(&self) -> SynthPreviewStyle {
        match self {
            SynthEngine::Omnichord => SynthPreviewStyle::Omnichord,
            SynthEngine::Op1Synth => SynthPreviewStyle::Op1,
            SynthEngine::Minimoog
            | SynthEngine::Juno106
            | SynthEngine::Prophet5
            | SynthEngine::Tb303Acid => SynthPreviewStyle::ModSynth,
            _ => SynthPreviewStyle::Piano,
        }
    }

    pub fn ui_layout(&self) -> SynthUiLayout {
        match self {
            SynthEngine::Omnichord => SynthUiLayout::OmnichordHardware,
            SynthEngine::Op1Synth => SynthUiLayout::Op1Keys,
            SynthEngine::Minimoog
            | SynthEngine::Juno106
            | SynthEngine::Prophet5
            | SynthEngine::Tb303Acid => SynthUiLayout::ModularSynth,
            _ => SynthUiLayout::RealPiano,
        }
    }

    pub fn presets(&self) -> &'static [SynthPresetDef] {
        match self {
            SynthEngine::Omnichord => const { &[
                SynthPresetDef { name: "OM-84 CLASSIC HARP", params: SynthParams::new_base(SynthSound::Omnichord, 0.50, 0.00014, 0.58, 0.24) },
                SynthPresetDef { name: "LO-FI TAPE CHORD", params: SynthParams::new_base(SynthSound::Omnichord, 0.48, 0.00024, 0.26, 0.65) },
                SynthPresetDef { name: "SHIMMER CELESTA", params: SynthParams::new_base(SynthSound::OmniCelesta, 0.50, 0.00009, 0.86, 0.36) },
                SynthPresetDef { name: "DRAWBAR CHORD ORGAN", params: SynthParams::new_base(SynthSound::OmniOrgan, 0.52, 0.00016, 0.62, 0.28) },
                SynthPresetDef { name: "WOODEN MARIMBA HARP", params: SynthParams::new_base(SynthSound::OmniMarimba, 0.52, 0.00024, 0.54, 0.16) },
                SynthPresetDef { name: "ANALOG BRASS MATRIX", params: SynthParams::new_base(SynthSound::OmniBrass, 0.48, 0.00012, 0.68, 0.34) },
                SynthPresetDef { name: "8-BIT ARCADE STRUM", params: SynthParams::new_base(SynthSound::OmniChiptune, 0.48, 0.00032, 0.84, 0.12) },
                SynthPresetDef { name: "DREAMY SPACE WASH", params: SynthParams::new_base(SynthSound::OmniSpacePad, 0.48, 0.00006, 0.58, 0.56) },
                SynthPresetDef { name: "BRIGHT JAZZ CHORD", params: SynthParams::new_base(SynthSound::OmniOrgan, 0.50, 0.00030, 0.78, 0.14) },
                SynthPresetDef { name: "CRYSTAL TOY HARP", params: SynthParams::new_base(SynthSound::OmniCelesta, 0.50, 0.00026, 0.92, 0.18) },
            ] },
            SynthEngine::Op1Synth => const { &[
                SynthPresetDef { name: "PULSE (SQUARE PWM)", params: SynthParams::new_mod(SynthSound::Op1Pulse, 0.46, 0.00018, 0.62, 0.28, 0.25, 0.42, 0.50, 0.04, SynthWave::Pulse, 0.30, 0.30, 0.18, LfoTarget::Pwm, 0.0, false) },
                SynthPresetDef { name: "STRING (PLUCK MODEL)", params: SynthParams::new_base(SynthSound::Op1String, 0.54, 0.00016, 0.58, 0.20) },
                SynthPresetDef { name: "CLUSTER (CHORD STACK)", params: SynthParams::new_mod(SynthSound::Op1Cluster, 0.45, 0.00010, 0.55, 0.55, 0.22, 0.30, 0.25, 0.22, SynthWave::Mix, 0.40, 0.25, 0.15, LfoTarget::Filter, 0.0, false) },
                SynthPresetDef { name: "FM (GLASS & BELL)", params: SynthParams::new_mod(SynthSound::Op1Fm, 0.50, 0.00011, 0.68, 0.22, 0.15, 0.32, 0.20, 0.02, SynthWave::Mix, 0.20, 0.20, 0.10, LfoTarget::Filter, 0.0, false) },
                SynthPresetDef { name: "DIGITAL (8-BIT WAVE)", params: SynthParams::new_mod(SynthSound::Op1Digital, 0.48, 0.00022, 0.66, 0.24, 0.45, 0.35, 0.22, 0.02, SynthWave::Mix, 0.25, 0.30, 0.20, LfoTarget::Filter, 0.0, false) },
                SynthPresetDef { name: "VOLTAGE (RAW ANALOG)", params: SynthParams::new_mod(SynthSound::Op1Voltage, 0.46, 0.00020, 0.60, 0.32, 0.42, 0.38, 0.30, 0.02, SynthWave::Saw, 0.40, 0.40, 0.45, LfoTarget::Filter, 0.0, false) },
                SynthPresetDef { name: "CHIPTUNE ARCADE", params: SynthParams::new_mod(SynthSound::Op1Pulse, 0.48, 0.00042, 0.88, 0.08, 0.12, 0.65, 0.18, 0.01, SynthWave::Pulse, 0.10, 0.12, 0.22, LfoTarget::Pwm, 0.0, true) },
                SynthPresetDef { name: "TAPE CELLO BOW", params: SynthParams::new_mod(SynthSound::Op1String, 0.52, 0.00008, 0.40, 0.38, 0.20, 0.22, 0.25, 0.28, SynthWave::Saw, 0.30, 0.15, 0.15, LfoTarget::Pitch, 0.0, false) },
                SynthPresetDef { name: "DRONE SWARM PAD", params: SynthParams::new_mod(SynthSound::Op1Cluster, 0.44, 0.00005, 0.42, 0.82, 0.35, 0.18, 0.45, 0.45, SynthWave::Saw, 0.55, 0.20, 0.25, LfoTarget::Filter, 0.0, false) },
                SynthPresetDef { name: "SUB-ZERO FM BASS", params: SynthParams::new_mod(SynthSound::Op1Fm, 0.54, 0.00028, 0.32, 0.12, 0.28, 0.25, 0.15, 0.01, SynthWave::Tri, 0.78, 0.55, 0.35, LfoTarget::Filter, 0.08, true) },
            ] },
            SynthEngine::Minimoog => const { &[
                SynthPresetDef { name: "THRILLER SUB BASS", params: SynthParams::new_mod(SynthSound::Minimoog, 0.56, 0.00026, 0.30, 0.20, 0.36, 0.24, 0.10, 0.01, SynthWave::Saw, 0.82, 0.58, 0.50, LfoTarget::Filter, 0.06, true).with_ext(-12, true, 0.0) },
                SynthPresetDef { name: "LUCKY MAN LEAD", params: SynthParams::new_mod(SynthSound::Minimoog, 0.50, 0.00018, 0.74, 0.44, 0.42, 0.45, 0.28, 0.02, SynthWave::Saw, 0.45, 0.45, 0.40, LfoTarget::Pitch, 0.34, true).with_ext(0, true, 0.0) },
                SynthPresetDef { name: "NUTTIN BUT G-FUNK WHISTLE", params: SynthParams::new_mod(SynthSound::Minimoog, 0.48, 0.00020, 0.54, 0.15, 0.78, 0.52, 0.32, 0.03, SynthWave::Tri, 0.10, 0.42, 0.30, LfoTarget::Pitch, 0.44, true).with_ext(12, true, 0.0) },
                SynthPresetDef { name: "FLASHLIGHT FUNK WORM", params: SynthParams::new_mod(SynthSound::Minimoog, 0.52, 0.00024, 0.62, 0.30, 0.72, 0.58, 0.42, 0.02, SynthWave::Pulse, 0.35, 0.68, 0.54, LfoTarget::Filter, 0.38, true).with_ext(0, true, 0.04) },
                SynthPresetDef { name: "CHAMELEON FUNK BASS", params: SynthParams::new_mod(SynthSound::Minimoog, 0.52, 0.00032, 0.46, 0.24, 0.65, 0.30, 0.18, 0.01, SynthWave::Pulse, 0.55, 0.78, 0.45, LfoTarget::Filter, 0.12, true).with_ext(-12, true, 0.0) },
                SynthPresetDef { name: "SHINE ON FIFTH LEAD", params: SynthParams::new_mod(SynthSound::Minimoog, 0.50, 0.00014, 0.66, 0.30, 0.40, 0.32, 0.24, 0.05, SynthWave::Saw, 0.35, 0.50, 0.35, LfoTarget::Pitch, 0.22, true).with_ext(7, true, 0.06) },
                SynthPresetDef { name: "AROUND THE WORLD BASS", params: SynthParams::new_mod(SynthSound::Minimoog, 0.52, 0.00030, 0.42, 0.18, 0.84, 0.42, 0.26, 0.01, SynthWave::Saw, 0.50, 0.84, 0.72, LfoTarget::Filter, 0.16, true).with_ext(0, true, 0.0) },
                SynthPresetDef { name: "STARBOY DARK SUB", params: SynthParams::new_mod(SynthSound::Minimoog, 0.54, 0.00016, 0.28, 0.28, 0.24, 0.18, 0.12, 0.04, SynthWave::Tri, 0.88, 0.28, 0.24, LfoTarget::Filter, 0.08, true).with_ext(-12, true, 0.0) },
                SynthPresetDef { name: "OXYGENE SPACE WIND", params: SynthParams::new_mod(SynthSound::Minimoog, 0.48, 0.00010, 0.58, 0.26, 0.86, 0.38, 0.44, 0.12, SynthWave::Pulse, 0.15, 0.78, 0.28, LfoTarget::Filter, 0.26, true).with_ext(12, true, 0.32) },
                SynthPresetDef { name: "TOM SAWYER SWEEP", params: SynthParams::new_mod(SynthSound::Minimoog, 0.50, 0.00016, 0.72, 0.48, 0.58, 0.28, 0.22, 0.06, SynthWave::Saw, 0.55, 0.70, 0.46, LfoTarget::Filter, 0.0, false).with_ext(7, true, 0.10) },
            ] },
            SynthEngine::Juno106 => const { &[
                SynthPresetDef { name: "SWEET DREAMS CHORUS PAD", params: SynthParams::new_mod(SynthSound::Juno106, 0.48, 0.00009, 0.54, 0.54, 0.24, 0.28, 0.32, 0.24, SynthWave::Mix, 0.35, 0.25, 0.18, LfoTarget::Pwm, 0.0, false).with_ext(0, false, 0.04) },
                SynthPresetDef { name: "TAKE ON ME BASS", params: SynthParams::new_mod(SynthSound::Juno106, 0.52, 0.00028, 0.42, 0.30, 0.40, 0.22, 0.15, 0.01, SynthWave::Saw, 0.72, 0.62, 0.36, LfoTarget::Filter, 0.0, false).with_ext(-12, true, 0.0) },
                SynthPresetDef { name: "STRANGER THINGS ARP", params: SynthParams::new_mod(SynthSound::Juno106, 0.50, 0.00028, 0.38, 0.45, 0.48, 0.35, 0.24, 0.01, SynthWave::Pulse, 0.22, 0.76, 0.20, LfoTarget::Filter, 0.0, false).with_ext(0, true, 0.0) },
                SynthPresetDef { name: "BLUE MONDAY PULSE", params: SynthParams::new_mod(SynthSound::Juno106, 0.50, 0.00032, 0.60, 0.22, 0.34, 0.44, 0.28, 0.01, SynthWave::Pulse, 0.60, 0.50, 0.28, LfoTarget::Pwm, 0.0, false).with_ext(-12, false, 0.0) },
                SynthPresetDef { name: "MIDNIGHT CITY POLY", params: SynthParams::new_mod(SynthSound::Juno106, 0.48, 0.00014, 0.76, 0.62, 0.30, 0.25, 0.20, 0.03, SynthWave::Saw, 0.30, 0.48, 0.26, LfoTarget::Filter, 0.0, false).with_ext(12, false, 0.0) },
                SynthPresetDef { name: "NIGHTCALL DREAM STRINGS", params: SynthParams::new_mod(SynthSound::Juno106, 0.46, 0.00006, 0.64, 0.78, 0.28, 0.22, 0.36, 0.38, SynthWave::Saw, 0.25, 0.30, 0.16, LfoTarget::Pwm, 0.0, false).with_ext(0, false, 0.08) },
                SynthPresetDef { name: "BLINDING LIGHTS LEAD", params: SynthParams::new_mod(SynthSound::Juno106, 0.50, 0.00034, 0.78, 0.34, 0.44, 0.38, 0.20, 0.01, SynthWave::Saw, 0.30, 0.68, 0.30, LfoTarget::Filter, 0.0, false).with_ext(12, false, 0.0) },
                SynthPresetDef { name: "LESS I KNOW SUB CHORUS", params: SynthParams::new_mod(SynthSound::Juno106, 0.54, 0.00024, 0.30, 0.38, 0.32, 0.20, 0.14, 0.01, SynthWave::Tri, 0.88, 0.42, 0.34, LfoTarget::Filter, 0.06, true).with_ext(-12, true, 0.0) },
                SynthPresetDef { name: "CHAMBER OF REFLECTION", params: SynthParams::new_mod(SynthSound::Juno106, 0.48, 0.00014, 0.56, 0.74, 0.34, 0.28, 0.48, 0.08, SynthWave::Mix, 0.20, 0.45, 0.16, LfoTarget::Pitch, 0.0, false).with_ext(0, false, 0.06) },
                SynthPresetDef { name: "RESONANCE LO-FI FIFTH", params: SynthParams::new_mod(SynthSound::Juno106, 0.46, 0.00008, 0.42, 0.80, 0.28, 0.18, 0.42, 0.22, SynthWave::Tri, 0.38, 0.28, 0.22, LfoTarget::Pitch, 0.0, false).with_ext(7, false, 0.10) },
            ] },
            SynthEngine::Prophet5 => const { &[
                SynthPresetDef { name: "IN THE AIR BRASS", params: SynthParams::new_mod(SynthSound::Prophet5, 0.50, 0.00014, 0.68, 0.40, 0.28, 0.25, 0.18, 0.08, SynthWave::Saw, 0.30, 0.58, 0.24, LfoTarget::Filter, 0.0, false).with_ext(0, true, 0.0) },
                SynthPresetDef { name: "JUMP STADIUM (OB-Xa)", params: SynthParams::new_mod(SynthSound::ObXa, 0.48, 0.00014, 0.78, 0.60, 0.26, 0.22, 0.16, 0.02, SynthWave::Saw, 0.38, 0.48, 0.28, LfoTarget::Filter, 0.0, false).with_ext(0, false, 0.0) },
                SynthPresetDef { name: "1999 PURPLE POLY", params: SynthParams::new_mod(SynthSound::Prophet5, 0.50, 0.00016, 0.74, 0.48, 0.32, 0.30, 0.22, 0.02, SynthWave::Mix, 0.40, 0.52, 0.30, LfoTarget::Filter, 0.0, false).with_ext(12, false, 0.0) },
                SynthPresetDef { name: "BLADE RUNNER CS PAD", params: SynthParams::new_mod(SynthSound::ObXa, 0.46, 0.00006, 0.42, 0.68, 0.42, 0.18, 0.40, 0.38, SynthWave::Saw, 0.42, 0.30, 0.18, LfoTarget::Filter, 0.0, false).with_ext(0, false, 0.12) },
                SynthPresetDef { name: "CARS SYNC LEAD (MONO)", params: SynthParams::new_mod(SynthSound::Prophet5, 0.48, 0.00020, 0.80, 0.28, 0.56, 0.48, 0.35, 0.01, SynthWave::Pulse, 0.20, 0.62, 0.44, LfoTarget::Pitch, 0.20, true).with_ext(7, true, 0.0) },
                SynthPresetDef { name: "EVERYTHING IN RIGHT PLACE", params: SynthParams::new_mod(SynthSound::Prophet5, 0.48, 0.00009, 0.46, 0.52, 0.24, 0.22, 0.26, 0.14, SynthWave::Mix, 0.45, 0.30, 0.18, LfoTarget::Filter, 0.0, false).with_ext(-12, true, 0.04) },
                SynthPresetDef { name: "FINAL COUNTDOWN BRASS", params: SynthParams::new_mod(SynthSound::ObXa, 0.50, 0.00018, 0.84, 0.56, 0.34, 0.26, 0.16, 0.03, SynthWave::Saw, 0.35, 0.66, 0.32, LfoTarget::Filter, 0.0, false).with_ext(12, false, 0.0) },
                SynthPresetDef { name: "INTERSTELLAR DARK DRONE", params: SynthParams::new_mod(SynthSound::ObXa, 0.48, 0.00005, 0.26, 0.82, 0.38, 0.14, 0.44, 0.48, SynthWave::Saw, 0.68, 0.22, 0.42, LfoTarget::Filter, 0.0, false).with_ext(-12, true, 0.14) },
                SynthPresetDef { name: "AFRICA POLY BRASS", params: SynthParams::new_mod(SynthSound::Prophet5, 0.50, 0.00018, 0.70, 0.34, 0.30, 0.32, 0.22, 0.05, SynthWave::Saw, 0.30, 0.60, 0.26, LfoTarget::Filter, 0.0, false).with_ext(0, false, 0.0) },
                SynthPresetDef { name: "ENJOY THE SILENCE FIFTH", params: SynthParams::new_mod(SynthSound::Prophet5, 0.48, 0.00014, 0.76, 0.48, 0.52, 0.36, 0.30, 0.04, SynthWave::Tri, 0.20, 0.54, 0.20, LfoTarget::Pwm, 0.0, false).with_ext(7, false, 0.05) },
            ] },
            SynthEngine::Tb303Acid => const { &[
                SynthPresetDef { name: "DA FUNK ACID (SAW)", params: SynthParams::new_mod(SynthSound::Tb303Acid, 0.52, 0.00032, 0.42, 0.12, 0.86, 0.35, 0.25, 0.01, SynthWave::Saw, 0.20, 0.78, 0.64, LfoTarget::Filter, 0.14, true).with_ext(0, true, 0.0) },
                SynthPresetDef { name: "ACID TRACKS SQUARE", params: SynthParams::new_mod(SynthSound::Tb303Acid, 0.52, 0.00030, 0.52, 0.10, 0.78, 0.28, 0.18, 0.01, SynthWave::Pulse, 0.25, 0.72, 0.55, LfoTarget::Filter, 0.22, true).with_ext(0, true, 0.0) },
                SynthPresetDef { name: "HIGHER STATE SQUELCH", params: SynthParams::new_mod(SynthSound::Tb303Acid, 0.50, 0.00028, 0.64, 0.16, 0.92, 0.48, 0.36, 0.01, SynthWave::Saw, 0.35, 0.86, 0.84, LfoTarget::Filter, 0.26, true).with_ext(0, true, 0.0) },
                SynthPresetDef { name: "DEEP BERLIN SUB 303", params: SynthParams::new_mod(SynthSound::Tb303Acid, 0.56, 0.00026, 0.22, 0.08, 0.52, 0.20, 0.14, 0.01, SynthWave::Tri, 0.72, 0.60, 0.48, LfoTarget::Filter, 0.08, true).with_ext(-12, true, 0.0) },
                SynthPresetDef { name: "VOODOO RAY LIQUID", params: SynthParams::new_mod(SynthSound::Tb303Acid, 0.50, 0.00026, 0.48, 0.18, 0.94, 0.56, 0.48, 0.01, SynthWave::Saw, 0.15, 0.82, 0.24, LfoTarget::Filter, 0.18, true).with_ext(0, true, 0.0) },
                SynthPresetDef { name: "SMACK MY BITCH SHRIEK", params: SynthParams::new_mod(SynthSound::Tb303Acid, 0.48, 0.00034, 0.76, 0.14, 0.88, 0.40, 0.28, 0.01, SynthWave::Pulse, 0.30, 0.84, 0.96, LfoTarget::Filter, 0.12, true).with_ext(12, true, 0.06) },
                SynthPresetDef { name: "FRENCH HOUSE RUBBER", params: SynthParams::new_mod(SynthSound::Tb303Acid, 0.52, 0.00030, 0.44, 0.14, 0.74, 0.32, 0.22, 0.01, SynthWave::Pulse, 0.45, 0.76, 0.42, LfoTarget::Filter, 0.34, true).with_ext(0, true, 0.0) },
                SynthPresetDef { name: "INSOMNIA ARP 303", params: SynthParams::new_mod(SynthSound::Tb303Acid, 0.52, 0.00046, 0.58, 0.08, 0.82, 0.36, 0.20, 0.01, SynthWave::Saw, 0.10, 0.80, 0.50, LfoTarget::Filter, 0.06, true).with_ext(7, true, 0.0) },
                SynthPresetDef { name: "WAREHOUSE GRIT 303", params: SynthParams::new_mod(SynthSound::Tb303Acid, 0.50, 0.00024, 0.34, 0.22, 0.68, 0.44, 0.34, 0.01, SynthWave::Mix, 0.55, 0.65, 0.92, LfoTarget::Filter, 0.16, true).with_ext(-12, true, 0.08) },
                SynthPresetDef { name: "BUBBLY TRANCE GLIDE", params: SynthParams::new_mod(SynthSound::Tb303Acid, 0.50, 0.00022, 0.50, 0.20, 0.90, 0.68, 0.54, 0.01, SynthWave::Saw, 0.25, 0.74, 0.58, LfoTarget::Filter, 0.42, true).with_ext(0, true, 0.0) },
            ] },
            SynthEngine::ElectricPiano => const { &[
                SynthPresetDef { name: "RIDERS RAIN RHODES", params: SynthParams::new_base(SynthSound::Rhodes, 0.62, 0.00011, 0.50, 0.48) },
                SynthPresetDef { name: "NEO-SOUL SUITCASE 73", params: SynthParams::new_base(SynthSound::Rhodes, 0.62, 0.00008, 0.32, 0.32) },
                SynthPresetDef { name: "LOGICAL WURLITZER 200A", params: SynthParams::new_base(SynthSound::Wurlitzer, 0.60, 0.00015, 0.64, 0.28) },
                SynthPresetDef { name: "DX7 80S CRYSTAL EP", params: SynthParams::new_base(SynthSound::Dx7Ep, 0.58, 0.00012, 0.68, 0.24) },
                SynthPresetDef { name: "SUPERSTITION CLAVINET", params: SynthParams::new_base(SynthSound::Clavinet, 0.62, 0.00034, 0.78, 0.15) },
                SynthPresetDef { name: "CRUNCHY ROCK WURLI", params: SynthParams::new_base(SynthSound::WurlitzerCrunch, 0.60, 0.00018, 0.76, 0.36) },
                SynthPresetDef { name: "FM BELL BALLAD", params: SynthParams::new_base(SynthSound::Dx7Ep, 0.58, 0.00008, 0.46, 0.38) },
                SynthPresetDef { name: "FUNK AUTO-CLAV", params: SynthParams::new_base(SynthSound::Clavinet, 0.62, 0.00038, 0.92, 0.28) },
                SynthPresetDef { name: "LO-FI TAPE RHODES", params: SynthParams::new_base(SynthSound::Rhodes, 0.62, 0.00010, 0.24, 0.68) },
                SynthPresetDef { name: "VINTAGE TINE CHIME", params: SynthParams::new_base(SynthSound::Dx7Ep, 0.58, 0.00022, 0.88, 0.18) },
            ] },
            SynthEngine::Organ => const { &[
                SynthPresetDef { name: "WHITER SHADE B3 (LESLIE)", params: SynthParams::new_base(SynthSound::HammondB3, 0.56, 0.00024, 0.70, 0.54) },
                SynthPresetDef { name: "JAZZ CLUB 888 B3", params: SynthParams::new_base(SynthSound::HammondB3, 0.56, 0.00028, 0.34, 0.26) },
                SynthPresetDef { name: "LIGHT MY FIRE VOX", params: SynthParams::new_base(SynthSound::VoxContinental, 0.54, 0.00026, 0.66, 0.30) },
                SynthPresetDef { name: "SHOW ME LOVE M1 ORGAN", params: SynthParams::new_base(SynthSound::M1OrganBass, 0.64, 0.00030, 0.68, 0.20) },
                SynthPresetDef { name: "CATHEDRAL PIPE ORGAN", params: SynthParams::new_base(SynthSound::PipeOrgan, 0.54, 0.00012, 0.68, 0.34) },
                SynthPresetDef { name: "60S COMBO FARFISA", params: SynthParams::new_base(SynthSound::Farfisa, 0.54, 0.00026, 0.74, 0.36) },
                SynthPresetDef { name: "REGGAE BUBBLE B3", params: SynthParams::new_base(SynthSound::ReggaeBubble, 0.58, 0.00042, 0.56, 0.22) },
                SynthPresetDef { name: "GOSPEL FULL DRAWBAR", params: SynthParams::new_base(SynthSound::HammondB3, 0.56, 0.00022, 0.90, 0.68) },
                SynthPresetDef { name: "DEEP HOUSE M1 BASS", params: SynthParams::new_base(SynthSound::M1OrganBass, 0.66, 0.00034, 0.38, 0.16) },
                SynthPresetDef { name: "GARAGE PSYCHE VOX", params: SynthParams::new_base(SynthSound::VoxContinental, 0.54, 0.00024, 0.88, 0.58) },
            ] },
            SynthEngine::Cumbia => const { &[
                SynthPresetDef { name: "CARITA TROPICAL ORGAN", params: SynthParams::new_base(SynthSound::CaritaTropical, 0.62, 0.00022, 0.72, 0.32) },
                SynthPresetDef { name: "VILLERA KEYTAR LEAD", params: SynthParams::new_base(SynthSound::VilleraKeytar, 0.58, 0.00024, 0.76, 0.38) },
                SynthPresetDef { name: "FANTASIA BELL (D-50)", params: SynthParams::new_base(SynthSound::D50Fantasia, 0.58, 0.00010, 0.74, 0.45) },
                SynthPresetDef { name: "M1 PERCUSSIVE ORGAN", params: SynthParams::new_base(SynthSound::M1OrganBass, 0.64, 0.00030, 0.68, 0.20) },
                SynthPresetDef { name: "SONIDERO SYNTH BRASS", params: SynthParams::new_base(SynthSound::CumbiaSynthBrass, 0.56, 0.00022, 0.78, 0.46) },
                SynthPresetDef { name: "TECNOCUMBIA PLUCK", params: SynthParams::new_base(SynthSound::TecnocumbiaPluck, 0.60, 0.00028, 0.72, 0.28) },
                SynthPresetDef { name: "ANDEAN PAN FLUTE", params: SynthParams::new_base(SynthSound::PanFlute, 0.58, 0.00018, 0.64, 0.34) },
                SynthPresetDef { name: "TROPICAL MARIMBA", params: SynthParams::new_base(SynthSound::TropiMarimba, 0.62, 0.00026, 0.68, 0.24) },
                SynthPresetDef { name: "SONIDERO SQUARE LEAD", params: SynthParams::new_base(SynthSound::SonideroSqLead, 0.56, 0.00024, 0.74, 0.36) },
                SynthPresetDef { name: "MUSETTE CUMBIA REED", params: SynthParams::new_base(SynthSound::CumbiaAccordionReed, 0.56, 0.00020, 0.60, 0.40) },
            ] },
            SynthEngine::BassLab => const { &[
                SynthPresetDef { name: "TRAP 808 SUB", params: SynthParams::new_mod(SynthSound::Bass808, 0.68, 0.00010, 0.24, 0.04, 0.10, 0.15, 0.0, 0.004, SynthWave::Tri, 0.90, 0.20, 0.18, LfoTarget::Filter, 0.04, true) },
                SynthPresetDef { name: "DISTORTED 808 BLOW", params: SynthParams::new_mod(SynthSound::Bass808, 0.64, 0.00012, 0.56, 0.08, 0.22, 0.18, 0.0, 0.003, SynthWave::Tri, 0.85, 0.35, 0.82, LfoTarget::Filter, 0.05, true) },
                SynthPresetDef { name: "GLIDE DRILL 808", params: SynthParams::new_mod(SynthSound::Bass808, 0.66, 0.00011, 0.40, 0.06, 0.18, 0.18, 0.0, 0.004, SynthWave::Tri, 0.88, 0.28, 0.48, LfoTarget::Filter, 0.42, true) },
                SynthPresetDef { name: "MOTOWN P-BASS", params: SynthParams::new_mod(SynthSound::BassPrecision, 0.68, 0.00022, 0.32, 0.10, 0.18, 0.20, 0.0, 0.006, SynthWave::Tri, 0.62, 0.40, 0.22, LfoTarget::Filter, 0.0, false) },
                SynthPresetDef { name: "JAZZ FINGER BASS", params: SynthParams::new_mod(SynthSound::BassPrecision, 0.66, 0.00024, 0.64, 0.14, 0.32, 0.22, 0.0, 0.005, SynthWave::Saw, 0.48, 0.56, 0.28, LfoTarget::Filter, 0.0, false) },
                SynthPresetDef { name: "INDIE PICKED BASS", params: SynthParams::new_mod(SynthSound::BassPrecision, 0.64, 0.00028, 0.82, 0.18, 0.38, 0.25, 0.0, 0.002, SynthWave::Saw, 0.42, 0.74, 0.44, LfoTarget::Filter, 0.0, false) },
                SynthPresetDef { name: "SLAP FUNK BASS", params: SynthParams::new_mod(SynthSound::BassSlap, 0.66, 0.00030, 0.78, 0.12, 0.42, 0.24, 0.0, 0.002, SynthWave::Pulse, 0.55, 0.82, 0.36, LfoTarget::Filter, 0.0, false) },
                SynthPresetDef { name: "THUMB POP GOSPEL", params: SynthParams::new_mod(SynthSound::BassSlap, 0.66, 0.00024, 0.52, 0.10, 0.28, 0.20, 0.0, 0.003, SynthWave::Tri, 0.72, 0.64, 0.24, LfoTarget::Filter, 0.0, false) },
                SynthPresetDef { name: "JAZZ UPRIGHT WOOD", params: SynthParams::new_mod(SynthSound::BassUpright, 0.70, 0.00018, 0.38, 0.14, 0.16, 0.18, 0.0, 0.014, SynthWave::Tri, 0.58, 0.32, 0.12, LfoTarget::Filter, 0.0, false) },
                SynthPresetDef { name: "DX7 LATELY BASS", params: SynthParams::new_mod(SynthSound::BassFm, 0.64, 0.00026, 0.62, 0.10, 0.20, 0.20, 0.0, 0.002, SynthWave::Tri, 0.68, 0.65, 0.24, LfoTarget::Filter, 0.0, false) },
                SynthPresetDef { name: "UK HOUSE DONK FM", params: SynthParams::new_mod(SynthSound::BassFm, 0.64, 0.00038, 0.86, 0.08, 0.30, 0.22, 0.0, 0.001, SynthWave::Pulse, 0.52, 0.84, 0.38, LfoTarget::Filter, 0.0, true) },
                SynthPresetDef { name: "REESE DNB SUB", params: SynthParams::new_mod(SynthSound::BassReese, 0.62, 0.00014, 0.36, 0.58, 0.34, 0.24, 0.22, 0.010, SynthWave::Saw, 0.78, 0.30, 0.36, LfoTarget::Filter, 0.16, true) },
                SynthPresetDef { name: "CYBER REESE GROWL", params: SynthParams::new_mod(SynthSound::BassReese, 0.60, 0.00016, 0.68, 0.76, 0.54, 0.32, 0.34, 0.006, SynthWave::Saw, 0.72, 0.52, 0.78, LfoTarget::Filter, 0.14, true) },
                SynthPresetDef { name: "MOOG SUB PHATTY", params: SynthParams::new_mod(SynthSound::BassMoogSub, 0.64, 0.00024, 0.42, 0.22, 0.46, 0.22, 0.12, 0.004, SynthWave::Saw, 0.86, 0.74, 0.46, LfoTarget::Filter, 0.08, true).with_ext(-12, true, 0.0) },
                SynthPresetDef { name: "FUNK RUBBER SYNTH", params: SynthParams::new_mod(SynthSound::BassMoogSub, 0.62, 0.00030, 0.56, 0.18, 0.76, 0.30, 0.16, 0.003, SynthWave::Pulse, 0.64, 0.88, 0.40, LfoTarget::Filter, 0.18, true).with_ext(0, true, 0.0) },
                SynthPresetDef { name: "DUBSTEP WOBBLE", params: SynthParams::new_mod(SynthSound::BassWobble, 0.62, 0.00022, 0.52, 0.44, 0.74, 0.62, 0.86, 0.004, SynthWave::Saw, 0.76, 0.42, 0.72, LfoTarget::Filter, 0.12, true) },
            ] },
        }
    }

    pub fn default_params(&self) -> SynthParams {
        self.presets()[0].params
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ChordQuality {
    Major,
    Minor,
    Seventh,
}

impl ChordQuality {
    pub fn label(&self) -> &'static str {
        match self {
            ChordQuality::Major => "MAJ",
            ChordQuality::Minor => "MIN",
            ChordQuality::Seventh => "7TH",
        }
    }

    pub fn next(&self) -> Self {
        match self {
            ChordQuality::Major => ChordQuality::Minor,
            ChordQuality::Minor => ChordQuality::Seventh,
            ChordQuality::Seventh => ChordQuality::Major,
        }
    }

    pub fn prev(&self) -> Self {
        match self {
            ChordQuality::Major => ChordQuality::Seventh,
            ChordQuality::Minor => ChordQuality::Major,
            ChordQuality::Seventh => ChordQuality::Minor,
        }
    }

    pub fn intervals(&self) -> &'static [i32] {
        match self {
            ChordQuality::Major => &[0, 4, 7],
            ChordQuality::Minor => &[0, 3, 7],
            ChordQuality::Seventh => &[0, 4, 7, 10],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(u8)]
pub enum DelayDiv {
    Quarter = 0,
    Eighth = 1,
    DottedEighth = 2,
    Sixteenth = 3,
    ThirtySecond = 4,
}

impl DelayDiv {
    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => DelayDiv::Quarter,
            1 => DelayDiv::Eighth,
            2 => DelayDiv::DottedEighth,
            3 => DelayDiv::Sixteenth,
            _ => DelayDiv::ThirtySecond,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            DelayDiv::Quarter => "1/4",
            DelayDiv::Eighth => "1/8",
            DelayDiv::DottedEighth => "1/8D",
            DelayDiv::Sixteenth => "1/16",
            DelayDiv::ThirtySecond => "1/32",
        }
    }

    pub fn beat_multiplier(&self) -> f32 {
        match self {
            DelayDiv::Quarter => 1.0,
            DelayDiv::Eighth => 0.5,
            DelayDiv::DottedEighth => 0.75,
            DelayDiv::Sixteenth => 0.25,
            DelayDiv::ThirtySecond => 0.125,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(u8)]
pub enum ReverbType {
    Room = 0,
    Plate = 1,
    Hall = 2,
    Cavern = 3,
}

impl ReverbType {
    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => ReverbType::Room,
            1 => ReverbType::Plate,
            2 => ReverbType::Hall,
            _ => ReverbType::Cavern,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            ReverbType::Room => "ROOM",
            ReverbType::Plate => "PLATE",
            ReverbType::Hall => "HALL",
            ReverbType::Cavern => "LARGE",
        }
    }

    pub fn params(&self) -> (f32, f32, f32) {
        match self {
            ReverbType::Room => (0.68, 0.45, 0.65),
            ReverbType::Plate => (0.82, 0.15, 0.90),
            ReverbType::Hall => (0.88, 0.30, 1.35),
            ReverbType::Cavern => (0.94, 0.22, 1.85),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackFxSettings {
    pub volume: f32,
    pub eq_low: f32,
    pub eq_mid: f32,
    pub eq_high: f32,
    pub delay_enabled: bool,
    pub delay_preset: usize,
    pub delay_div: DelayDiv,
    pub delay_mix: f32,
    pub delay_fb: f32,
    pub reverb_enabled: bool,
    pub reverb_preset: usize,
    pub reverb_type: ReverbType,
    pub reverb_decay: f32,
    pub reverb_damp: f32,
    pub reverb_mix: f32,
    pub chorus_enabled: bool,
    pub chorus_preset: usize,
    pub chorus_rate: f32,
    pub chorus_depth: f32,
    pub chorus_mix: f32,
    pub chip_enabled: bool,
    pub chip_preset: usize,
    pub chip_crush: f32,
    pub chip_mix: f32,
    pub amp: TrackAmpSettings,
}

impl Default for TrackFxSettings {
    fn default() -> Self {
        Self {
            volume: 1.0,
            eq_low: 0.0,
            eq_mid: 0.0,
            eq_high: 0.0,
            delay_enabled: false,
            delay_preset: 0,
            delay_div: DelayDiv::Eighth,
            delay_mix: 0.25,
            delay_fb: 0.35,
            reverb_enabled: false,
            reverb_preset: 0,
            reverb_type: ReverbType::Plate,
            reverb_decay: 0.82,
            reverb_damp: 0.25,
            reverb_mix: 0.25,
            chorus_enabled: false,
            chorus_preset: 0,
            chorus_rate: 1.4,
            chorus_depth: 0.45,
            chorus_mix: 0.35,
            chip_enabled: false,
            chip_preset: 0,
            chip_crush: 0.45,
            chip_mix: 0.75,
            amp: TrackAmpSettings::default(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct SavedVstSlotState {
    pub track: usize,
    pub slot: usize,
    pub format: u8,
    pub path: String,
    pub enabled: bool,
    pub params: Vec<f32>,
}

pub const MIDI_STEPS_PER_BAR: u16 = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiNote {
    pub pitch: u8,
    pub start_step: u16,
    pub len_steps: u16,
    pub velocity: u8,
}

pub fn default_track_names() -> [String; MAX_TRACKS] {
    std::array::from_fn(|i| format!("TRK {:02}", i + 1))
}

#[derive(Debug, Clone)]
pub struct MidiClip {
    pub id: usize,
    pub name: String,
    pub track: usize,
    pub start_bar: usize,
    pub length_bars: usize,
    pub repeats: usize,
    pub notes: Vec<MidiNote>,
}

impl MidiClip {
    pub fn total_bars(&self) -> usize {
        self.length_bars.max(1) * self.repeats.max(1)
    }

    pub fn total_steps(&self) -> u16 {
        (self.length_bars.clamp(1, 256) as u16) * MIDI_STEPS_PER_BAR
    }
}

#[derive(Debug, Clone)]
pub enum TransportCmd {
    NewProject { track_count: usize },
    Undo,
    Play,
    Stop,
    RecordToggle,
    Rewind,
    Seek(usize),
    StepBars(isize),
    SelectTrack(usize),
    ToggleArm(usize),
    ToggleArmAdd(usize),
    ToggleMute(usize),
    ToggleSolo(usize),
    ToggleSoloAdd(usize),
    SetTrackPan(usize, f32),
    SetTrackFx(usize, TrackFxSettings),
    SetTrackRole(usize, TrackRole),
    SetTrackPresetIdx { track: usize, is_amp: bool, idx: u8 },
    SetSynthFocus(bool),
    SetDrumsFocus(bool),
    SetTunerFocus(bool),
    ToggleMonitor,
    ToggleLoop,
    SetLoopBars(usize, usize),
    ToggleOverdub,
    ToggleMetronome,
    SetMetroVolume(f32),
    SetMetroSound(u8),
    SetCountInBars(u8),
    SetInputGain(f32),
    ToggleCountIn,
    SetBpm(f32),
    SetViewSeconds(f32),
    ToggleMasterTape,
    SetMasterDrive(f32),
    SetMasterGrain(f32),
    SetMasterGain(f32),
    SetMasterSpeed(f32),
    SetChord { root_midi: i32, quality: ChordQuality, held: bool },
    StrumString(usize),
    SetSynthEngine(SynthEngine),
    SynthNoteOn(i32),
    SynthNoteOff(i32),
    SetSynthSustain(bool),
    SetSynthVolume(f32),
    SetSynthRelease(f32),
    SetSynthColor(f32),
    SetSynthDetune(f32),
    SetSynthResonance(f32),
    SetSynthModRate(f32),
    SetSynthModDepth(f32),
    SetSynthAttack(f32),
    SetSynthWave(SynthWave),
    SetSynthSub(f32),
    SetSynthFilterEnv(f32),
    SetSynthDrive(f32),
    SetSynthLfoTarget(LfoTarget),
    SetSynthGlide(f32),
    SetSynthMono(bool),
    SetSynthOsc2Interval(i8),
    SetSynthFilter24db(bool),
    SetSynthNoise(f32),
    SetTrackSynth { track: usize, engine: SynthEngine, preset_idx: u8, params: SynthParams },
    SetSynthParams { engine: SynthEngine, preset_idx: u8, params: SynthParams },
    SetDrumSlot(usize),
    SetDrumStep { voice: usize, step: usize, vel: u8 },
    SetDrumPattern([[u8; DRUM_STEPS]; DRUM_VOICES]),
    SetDrumTone(f32),
    SetDrumSwing(f32),
    SetDrumVolume(f32),
    SetDrumKitMode(DrumKitMode),
    TriggerDrumVoice(usize),
    AddDrumClip(DrumClip),
    MoveDrumClip { index: usize, new_track: usize, new_start_bar: usize },
    ResizeDrumClip { index: usize, new_length_bars: usize },
    RemoveDrumClipAt { track: usize, bar: usize },
    MoveAudioClip { id: usize, new_track: usize, new_start: usize },
    SetAudioClipRepeats { id: usize, repeats: usize },
    TrimAudioClip {
        id: usize,
        new_source_start: usize,
        new_source_len: usize,
        new_timeline_start: usize,
    },
    SplitAudioClip { id: usize, split_sample: usize },
    DuplicateAudioClip { id: usize },
    ToggleAudioClipReverse(usize),
    SetAudioClipFades { id: usize, fade_in: usize, fade_out: usize },
    PasteAudioClip { clip: AudioClip, target_track: usize, target_start: usize },
    DeleteAudioClip(usize),
    ToggleTrackAuto(usize),
    SetTrackAutoLane { track: usize, param: TrackAutoParam, points: Vec<AutoPoint> },
    ClearTrackAutoLane { track: usize, param: TrackAutoParam },
    SetTrackAutoVstTarget { track: usize, slot: usize, param_idx: usize },
    ToggleMasterAuto,
    SetMasterAutoLane { param: MasterAutoParam, points: Vec<AutoPoint> },
    ClearMasterAutoLane { param: MasterAutoParam },
    ImportAudioFile { path: String, target_track: usize, target_start: usize },
    InsertDecodedAudio {
        track: usize,
        start: usize,
        samples: std::sync::Arc<Vec<f32>>,
        name: String,
        detected_bpm: Option<f32>,
    },
    ClearTrack(usize),
    ClearAllTracks,
    ExportAudio { filename: String, format: ExportFormat, options: ExportOptions },
    SetDrumAudition(bool),
    TapeScrub { active: bool, velocity: f32 },
    SetTapeReverse(bool),
    LoadTrackVst {
        track: usize,
        slot: usize,
        plugin: std::sync::Arc<std::sync::Mutex<Option<crate::vst_host::LoadedVst>>>,
    },
    UnloadTrackVst { track: usize, slot: usize },
    ToggleTrackVst { track: usize, slot: usize },
    SetTrackVstParam { track: usize, slot: usize, param_idx: usize, value: f32 },
    SetTrackName { track: usize, name: String },
    CreateMidiClip { track: usize, start_bar: usize, length_bars: usize },
    DuplicateMidiClip { id: usize },
    SetMidiClipNote { clip_id: usize, pitch: u8, start_step: u16, len_steps: u16, velocity: u8 },
    RemoveMidiClipNote { clip_id: usize, pitch: u8, start_step: u16 },
    ResizeMidiClipNote { clip_id: usize, pitch: u8, start_step: u16, len_steps: u16 },
    ReplaceMidiClipNotes { clip_id: usize, notes: Vec<MidiNote> },
    ClearMidiClip { clip_id: usize },
    SetMidiAudition { active: bool, clip_id: usize },
    MidiAuditionNote { track: usize, midi: i32, on: bool },
    MoveMidiClip { id: usize, new_track: usize, new_start_bar: usize },
    ResizeMidiClip { id: usize, new_length_bars: usize },
    SetMidiClipRepeats { id: usize, repeats: usize },
    RemoveMidiClip { id: usize },
    AutoSaveProject,
    SaveRecoverySnapshot,
    LoadRecoverySnapshot,
    SaveProject { path: String, overwrite: bool, quit_after: bool },
    LoadProject { path: String },
}

#[derive(Debug, Clone)]
pub struct UiTelemetry {
    pub track_count: usize,
    pub current_project_file: Option<Arc<str>>,
    pub playhead: usize,
    pub view_seconds: f32,
    pub is_playing: bool,
    pub is_recording: bool,
    pub count_in_enabled: bool,
    pub count_in_beat: u8,
    pub monitor_enabled: bool,
    pub overdub_mode: bool,
    pub metro_enabled: bool,
    pub bpm: f32,
    pub loop_enabled: bool,
    pub loop_start: usize,
    pub loop_end: usize,
    pub active_track: usize,
    pub armed_track: Option<usize>,
    pub armed_tracks: [bool; MAX_TRACKS],
    pub muted: [bool; MAX_TRACKS],
    pub soloed: [bool; MAX_TRACKS],
    pub pans: [f32; MAX_TRACKS],
    pub track_fx: [TrackFxSettings; MAX_TRACKS],
    pub track_roles: [TrackRole; MAX_TRACKS],
    pub track_amp_presets: [u8; MAX_TRACKS],
    pub track_vocal_presets: [u8; MAX_TRACKS],
    pub track_auto: Arc<[TrackAutomation; MAX_TRACKS]>,
    pub master_auto: Arc<MasterAutomation>,
    pub master_tape_enabled: bool,
    pub master_drive: f32,
    pub master_grain: f32,
    pub master_gain: f32,
    pub master_speed: f32,
    pub tape_reverse: bool,
    pub tape_velocity: f32,
    pub tape_scrub_active: bool,
    pub drum_current_step: Option<usize>,
    pub drum_active_slot: usize,
    pub drum_playing_slot: Option<usize>,
    pub drum_audition: bool,
    pub drum_kit_mode: DrumKitMode,
    pub drum_slot_presets: [DrumPreset; DRUM_BANKS],
    pub drum_patterns: [[[u8; DRUM_STEPS]; DRUM_VOICES]; DRUM_BANKS],
    pub drum_clips: Arc<Vec<DrumClip>>,
    pub audio_clips: Arc<Vec<AudioClip>>,
    pub midi_clips: Arc<Vec<MidiClip>>,
    pub midi_audition: bool,
    pub midi_audition_clip_id: Option<usize>,
    pub midi_audition_step: Option<usize>,
    pub last_created_midi_clip_id: Option<usize>,
    pub track_names: Arc<[String; MAX_TRACKS]>,
    pub pending_vst_restore: Option<Arc<Vec<SavedVstSlotState>>>,
    pub dirty: bool,
    pub quit_ready: bool,
    pub input_peak: f32,
    pub master_peak: f32,
    pub master_peak_l: f32,
    pub master_peak_r: f32,
    pub track_peaks: [f32; MAX_TRACKS],
    pub track_peaks_l: [f32; MAX_TRACKS],
    pub track_peaks_r: [f32; MAX_TRACKS],
    pub amp_scope: [f32; 64],
    pub tuner_samples: [f32; 2048],
    pub peaks: [[f32; WAVEFORM_BINS]; MAX_TRACKS],
    pub status_banner: Option<String>,
    pub synth_sync_gen: u64,
    pub synth_engine: SynthEngine,
    pub track_synth_engine: [SynthEngine; MAX_TRACKS],
    pub track_synth_preset: [u8; MAX_TRACKS],
    pub track_synth_params: [SynthParams; MAX_TRACKS],
}

#[inline(always)]
pub fn flush_denormal(x: f32) -> f32 {
    if x.abs() < 1e-12 {
        0.0
    } else {
        x
    }
}

#[inline(always)]
pub fn midi_to_freq(midi: i32) -> f32 {
    440.0 * 2.0f32.powf((midi - 69) as f32 / 12.0)
}