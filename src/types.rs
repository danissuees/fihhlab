use crate::drums::{DrumClip, DrumPreset, DRUM_BANKS, DRUM_STEPS, DRUM_VOICES};
use std::path::PathBuf;

pub const MAX_TRACKS: usize = 12;
pub const MAX_TAPE_SECONDS: usize = 360;
pub const MAX_SAMPLES: usize = 48000 * MAX_TAPE_SECONDS;
pub const PEAK_BUCKET_SIZE: usize = 512;
pub const TOTAL_BUCKETS: usize = (MAX_SAMPLES / PEAK_BUCKET_SIZE) + 1;
pub const WAVEFORM_BINS: usize = 600;

pub const PIANO_KEYS_COUNT: usize = 17;
pub const STRUM_STRINGS: usize = 16;

pub fn projects_dir() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    let home_path = PathBuf::from(&home);
    let base_docs = if home_path.join("Documents").exists() {
        home_path.join("Documents")
    } else if home_path.join("Documentos").exists() {
        home_path.join("Documentos")
    } else {
        home_path.join("Documents")
    };
    let dir = base_docs.join("fihhlab");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AudioClip {
    pub id: usize,
    pub track: usize,
    pub source_start: usize,
    pub source_len: usize,
    pub timeline_start: usize,
    pub repeats: usize,
}

impl AudioClip {
    pub fn total_len(&self) -> usize {
        self.source_len * self.repeats.max(1)
    }

    pub fn timeline_end(&self) -> usize {
        self.timeline_start + self.total_len()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ExportFormat {
    Wav,
    Mp3,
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
    pub delay_enabled: bool,
    pub delay_div: DelayDiv,
    pub delay_mix: f32,
    pub delay_fb: f32,
    pub reverb_enabled: bool,
    pub reverb_type: ReverbType,
    pub reverb_mix: f32,
    pub chip_enabled: bool,
    pub chip_crush: f32,
    pub chip_mix: f32,
}

impl Default for TrackFxSettings {
    fn default() -> Self {
        Self {
            volume: 1.0,
            delay_enabled: false,
            delay_div: DelayDiv::Eighth,
            delay_mix: 0.25,
            delay_fb: 0.35,
            reverb_enabled: false,
            reverb_type: ReverbType::Plate,
            reverb_mix: 0.25,
            chip_enabled: false,
            chip_crush: 0.45,
            chip_mix: 0.75,
        }
    }
}

#[derive(Debug, Clone)]
pub enum TransportCmd {
    NewProject { track_count: usize },
    Play,
    Stop,
    RecordToggle,
    Rewind,
    Seek(usize),
    SelectTrack(usize),
    ToggleArm(usize),
    ToggleMute(usize),
    ToggleSolo(usize),
    SetTrackPan(usize, f32),
    SetTrackFx(usize, TrackFxSettings),
    SetSynthFocus(bool),
    SetDrumsFocus(bool),
    ToggleMonitor,
    ToggleLoop,
    SetLoopBars(usize, usize),
    ToggleOverdub,
    ToggleMetronome,
    ToggleCountIn,
    SetBpm(f32),
    SetViewSeconds(f32),
    ToggleMasterTape,
    SetMasterDrive(f32),
    SetMasterGrain(f32),
    SetMasterSpeed(f32),
    SetChord { root_midi: i32, quality: ChordQuality, held: bool },
    StrumString(usize),
    SetSynthVolume(f32),
    SetSynthRelease(f32),
    SetSynthColor(f32),
    SetSynthDetune(f32),
    SetDrumSlot(usize),
    SetDrumStep { voice: usize, step: usize, vel: u8 },
    SetDrumPattern([[u8; DRUM_STEPS]; DRUM_VOICES]),
    SetDrumTone(f32),
    SetDrumSwing(f32),
    SetDrumVolume(f32),
    TriggerDrumVoice(usize),
    AddDrumClip(DrumClip),
    RemoveDrumClipAt { track: usize, bar: usize },
    MoveAudioClip { id: usize, new_track: usize, new_start: usize },
    SetAudioClipRepeats { id: usize, repeats: usize },
    PasteAudioClip { clip: AudioClip, target_track: usize, target_start: usize },
    DeleteAudioClip(usize),
    ClearTrack(usize),
    ClearAllTracks,
    ExportAudio { filename: String, format: ExportFormat },
    SaveProject { path: String, overwrite: bool, quit_after: bool },
    LoadProject { path: String },
}

#[derive(Debug, Clone)]
pub struct UiTelemetry {
    pub track_count: usize,
    pub current_project_file: Option<String>,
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
    pub muted: [bool; MAX_TRACKS],
    pub soloed: [bool; MAX_TRACKS],
    pub pans: [f32; MAX_TRACKS],
    pub track_fx: [TrackFxSettings; MAX_TRACKS],
    pub master_tape_enabled: bool,
    pub master_drive: f32,
    pub master_grain: f32,
    pub master_speed: f32,
    pub drum_current_step: Option<usize>,
    pub drum_active_slot: usize,
    pub drum_slot_presets: [DrumPreset; DRUM_BANKS],
    pub drum_clips: Vec<DrumClip>,
    pub audio_clips: Vec<AudioClip>,
    pub dirty: bool,
    pub quit_ready: bool,
    pub input_peak: f32,
    pub peaks: [[f32; WAVEFORM_BINS]; MAX_TRACKS],
    pub status_banner: Option<String>,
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